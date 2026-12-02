//! Missionsmodus (Nutzer 2026-11-22, DOKU/missionsmodus.md): neben dem Mehrspieler-Modus (alles wie bisher) gibt die Mission
//! Schwierigkeit, Rolle und eigene Angriffe vor. Die Mission setzt sie ueber Befehle (spaeter Bruecke/Codegen-Editor), Tests
//! ueber die Parameter missionsModus, stufe, rolle, eigeneAngriffe. `anwenden` rechnet Stufe und Rolle auf den geladenen
//! Parametersatz (die Basis bleibt erhalten, ein Wechsel rechnet neu). Schwierigkeit ohne Boni: nur Verhalten.
use super::*;
use std::cell::RefCell;

pub const LEICHT: i32 = 0;
pub const MITTEL: i32 = 1;
pub const SCHWER: i32 = 2;

pub const ROLLE_KEINE: i32 = 0;
pub const ROLLE_AGGRESSIV: i32 = 1;
pub const ROLLE_DEFENSIV: i32 = 2;
pub const ROLLE_KOLONIE: i32 = 3;

/// Angriffsauftrag der Mission (Trigger "starte Angriff"): Ziel Feindbasis (ort None) oder ein Ort, Staerke als Faktor
#[derive(Clone, Copy, Default)]
pub struct Auftrag { pub ort: Option<(i32, i32)>, pub staerke: f64, pub seit: i32 }

/// Aussenposten-Auftrag der Mission: Ort, Groesse (1 Mine, 2 gesichert, 3 Basis, 4 unabhaengige Basis), Baken (leer = die im
/// Umkreis von 8 Kacheln), Zweck (Befehl basis=, op2-ki#7 Stufe 4; None = die KI entscheidet), Auftragsnummer N (1, 2, ...
/// in der Reihenfolge der Auftraege, fuer status 200+N)
#[derive(Clone, Debug, Default)]
pub struct Posten { pub x: i32, pub y: i32, pub groesse: i32, pub baken: Vec<(i32, i32)>, pub zweck: Option<usize>, pub auftrag: i32 }

/// Befehle der Mission (None = nicht gesetzt, dann gilt der Parameter)
#[derive(Clone, Copy, Default)]
pub struct Befehle { pub mission: Option<bool>, pub stufe: Option<i32>, pub rolle: Option<i32>, pub angriffe: Option<bool> }

/// Verhaltensmerkmale (Rollen-Umbau Schritt 1, DOKU/bereiche.md): was Missionsmodus und Rolle im Fachcode anders machen,
/// an EINER Stelle gesetzt (`anwenden`). Der Fachcode fragt nur `vh(z).merkmal`, nie `mission(z)` oder `rolle(z)`.
/// Spaeter setzt sie die Rolle (Trait), eine Rollen-Datei kann sie einzeln schalten.
#[derive(Clone, Copy, Default, Debug)]
pub struct Verhalten {
    /// jede Basis verwaltet Wache, Fabrik, ConVecs, Lastwagen, Seltenerz-Mine und Reparatur selbst (Missionsmodus)
    pub basenGetrennt: bool,
    /// Zweitbasen nur auf Befehl der Mission (Aussenposten-Auftrag), nie von selbst (Missionsmodus)
    pub postenNurAufBefehl: bool,
    /// Mauern an den Zugaengen statt Mauerstuecken an jedem Turm, eine Kachel Abstand Mauer-Turm (Missionsmodus)
    pub mauernAnZugaengen: bool,
    /// offene Roehren nach Wartezeit freigeben und neu planen (Missionsmodus)
    pub roehrenPflege: bool,
    /// volle Platzliste: alte Plaetze wiederverwenden (Missionsmodus)
    pub plaetzeWiederverwenden: bool,
    /// ferne Bauplaetze bekommen ihre Fahrzeit als Geduld dazu (Missionsmodus)
    pub ferneBauGeduld: bool,
    /// Fahrzeugfabrik geht vor, wenn die Armee unter einem Viertel des Solls liegt (Missionsmodus)
    pub armeeNotRang: bool,
    /// Kolonie-Ausbau: Freizeit-Forschung erlaubt, Freizeit/Forum/Wohnmodule vorn in der Kolonie-Forschung (Missionsmodus)
    pub kolonieAusbau: bool,
    /// Kampf nach Befehlen: ohne erlaubte eigene Angriffe haelt die Truppe, EMP-Rakete nur mit Auftrag (Missionsmodus)
    pub befehlsKampf: bool,
    /// ein zweiter Vermesser erkundet die Baken der Umgebung (Rolle Kolonie)
    pub erkunder: bool,
}

thread_local! { static VERHALTEN: RefCell<[Verhalten; 8]> = RefCell::new(Default::default()); }

/// Wirksame Verhaltensmerkmale des Spielers (gesetzt von `anwenden`)
pub fn vh(z: &Zustand) -> Verhalten { VERHALTEN.with(|v| v.borrow()[(z.spieler & 7) as usize]) }

thread_local! {
    static BEFEHL: RefCell<[Befehle; 8]> = RefCell::new(Default::default());
    static AUFTRAG: RefCell<[Option<Auftrag>; 8]> = RefCell::new(Default::default());
    static TEST_GESETZT: RefCell<[bool; 8]> = RefCell::new(Default::default());
    /// Kampfwert, den der offene Auftrag braucht (die Sollzahlen der Sammelgruppe richten sich danach)
    static NOETIG: RefCell<[i32; 8]> = RefCell::new(Default::default());
    /// noch nicht begonnene Aussenposten-Auftraege
    static POSTEN: RefCell<[Vec<Posten>; 8]> = RefCell::new(Default::default());
    static TEST_POSTEN: RefCell<[bool; 8]> = RefCell::new(Default::default());
    /// befohlene Basen (op2-ki#7 Stufe 4): Zahl der bisherigen Auftraege und die verworfenen (kein Platz frei)
    static AUFTRAEGE: RefCell<[(i32, Vec<i32>); 8]> = RefCell::new(Default::default());
    /// letzter Tick, an dem Feinde die Kolonie bedrohten (Gegenstoss der Rolle defensiv)
    static DROHUNG: RefCell<[(i32, i32); 8]> = RefCell::new(Default::default());   // (Tick, Hoechstwert) der letzten Bedrohung
    /// Welle (Tick), fuer die der Gegenstoss schon lief
    static GENUTZT: RefCell<[i32; 8]> = RefCell::new(Default::default());
    /// geladener Parametersatz vor Stufe und Rolle
    static BASIS: RefCell<[Option<crate::cpp::zustand::Parameter>; 8]> = RefCell::new(Default::default());
}

fn sp(z: &Zustand) -> usize { (z.spieler & 7) as usize }

/// Neue Partie im selben Thread: alle Spieler (globale::zuruecksetzen)
pub fn zuruecksetzen_modus() {
    KIGA.with(|k| *k.borrow_mut() = Default::default());
    VERHALTEN.with(|v| *v.borrow_mut() = Default::default());
    BEFEHL.with(|b| *b.borrow_mut() = Default::default()); BASIS.with(|b| *b.borrow_mut() = Default::default());
    AUFTRAG.with(|a| *a.borrow_mut() = Default::default()); TEST_GESETZT.with(|g| *g.borrow_mut() = Default::default());
    NOETIG.with(|n| *n.borrow_mut() = Default::default());
    POSTEN.with(|p| *p.borrow_mut() = Default::default()); TEST_POSTEN.with(|g| *g.borrow_mut() = Default::default());
    AUFTRAEGE.with(|a| *a.borrow_mut() = Default::default());
    DROHUNG.with(|d| *d.borrow_mut() = Default::default()); GENUTZT.with(|g| *g.borrow_mut() = Default::default());
}

/// Neues Spiel: Befehle vergessen
pub fn zuruecksetzen(z: &Zustand) {
    KIGA.with(|k| k.borrow_mut()[sp(z)] = None);
    VERHALTEN.with(|v| v.borrow_mut()[sp(z)] = Verhalten::default());
    BEFEHL.with(|b| b.borrow_mut()[sp(z)] = Befehle::default()); BASIS.with(|b| b.borrow_mut()[sp(z)] = None);
    AUFTRAG.with(|a| a.borrow_mut()[sp(z)] = None); TEST_GESETZT.with(|g| g.borrow_mut()[sp(z)] = false);
    POSTEN.with(|p| p.borrow_mut()[sp(z)].clear()); TEST_POSTEN.with(|g| g.borrow_mut()[sp(z)] = false);
    AUFTRAEGE.with(|a| a.borrow_mut()[sp(z)] = Default::default());
}

/// Trigger der Mission: Angriff mit dieser Staerke (Faktor auf die verlangte Ueberlegenheit der Stufe) auf die Feindbasis
/// (ort None) oder das Feindgebaeude naechst dem Ort. Die KI baut die Truppe, sammelt sie und schickt sie los.
pub fn setzeAngriff(welt: &mut dyn Welt, z: &mut Zustand, ort: Option<(i32, i32)>, staerke: f64) {
    let t = welt.Tick();
    AUFTRAG.with(|a| a.borrow_mut()[sp(z)] = Some(Auftrag { ort, staerke: staerke.max(0.1), seit: t }));
    let wo = match ort { Some((x, y)) => format!("Ziel bei {},{}", x, y), None => "Ziel Feindbasis".to_string() };
    melde(welt, z, "modus", mapNone, z.bx, z.by, &format!("Mission: Angriff befohlen ({}, Staerke {:.1}) -- Truppe wird gebaut", wo, staerke));
}

/// Offener Angriffsauftrag (PAR testAngriff/testStaerke loest im Simulator einmal einen aus)
pub fn auftrag(welt: &mut dyn Welt, z: &mut Zustand) -> Option<Auftrag> {
    let i = sp(z);
    let ta = PAR(z.spieler).testAngriff;
    if ta > 0.0 && welt.Tick() as f64 >= ta && !TEST_GESETZT.with(|g| g.borrow()[i]) {
        TEST_GESETZT.with(|g| g.borrow_mut()[i] = true);
        let st = PAR(z.spieler).testStaerke;
        setzeAngriff(welt, z, None, if st > 0.0 { st } else { 1.0 });
    }
    AUFTRAG.with(|a| a.borrow()[i])
}

/// Trigger der Mission: Aussenposten (zweite Basis) an diesem Ort, mit dieser Groesse und optional diesen Baken
pub fn setzeAussenposten(welt: &mut dyn Welt, z: &mut Zustand, x: i32, y: i32, groesse: i32, baken: &[(i32, i32)]) {
    setzePosten(welt, z, x, y, groesse, baken, Some(super::zwecke::ZWECK_ERZ));
}

/// Befohlene Basis (Befehl basis=, op2-ki#7 Stufe 4) bzw. Aussenposten: Auftrag N anlegen (N = Zahl der bisherigen Auftraege
/// + 1, Rueckgabe). Jede befohlene Basis ist eine volle Basis (intern Groesse 4), was sie baut, waehlt sie aus ihrer Lage
/// (op2-ki#21, basiswahl.rs); eine Groesse 1-3 alter Missionen (aussenposten=x,y,groesse) wird gelesen und ignoriert.
/// Der Zweck (None = die KI entscheidet) wird ihr erster Zweck.
pub fn setzePosten(welt: &mut dyn Welt, z: &mut Zustand, x: i32, y: i32, groesse: i32, baken: &[(i32, i32)], zweck: Option<usize>) -> i32 {
    let n = AUFTRAEGE.with(|a| { let mut a = a.borrow_mut(); a[sp(z)].0 += 1; a[sp(z)].0 });
    POSTEN.with(|p| p.borrow_mut()[sp(z)].push(Posten { x, y, groesse: 4, baken: baken.to_vec(), zweck, auftrag: n }));
    let alt = if (1..4).contains(&groesse) { format!(", Groesse {} ignoriert", groesse) } else { String::new() };
    melde(welt, z, "modus", mapCommandCenter, x, y, &format!("Mission: Aussenposten bei {},{} befohlen ({} Baken vorgegeben{})", x, y, baken.len(), alt));
    n
}

/// Zahl der bisherigen Auftraege (status 12)
pub fn postenAuftraege(z: &Zustand) -> i32 { AUFTRAEGE.with(|a| a.borrow()[sp(z)].0) }

/// Auftrag N verworfen (kein Platz frei): fuer status 200+N
pub fn postenVerworfen(z: &Zustand, n: i32) { AUFTRAEGE.with(|a| a.borrow_mut()[sp(z)].1.push(n)); }

/// Stand des Auftrags N, soweit modus ihn kennt: Some(1) noch nicht begonnen, Some(4) verworfen, None sonst (dann
/// zweitbasis::befohleneBasis)
pub fn postenStand(z: &Zustand, n: i32) -> Option<i32> {
    if POSTEN.with(|p| p.borrow()[sp(z)].iter().any(|q| q.auftrag == n)) { return Some(1); }
    if AUFTRAEGE.with(|a| a.borrow()[sp(z)].1.contains(&n)) { return Some(4); }
    None
}

/// Naechster offener Aussenposten-Auftrag (wird damit entnommen); PAR testPosten loest im Simulator einmal einen aus
pub fn postenNehmen(welt: &mut dyn Welt, z: &mut Zustand) -> Option<Posten> {
    let i = sp(z); let pm = PAR(z.spieler);
    if pm.testPosten > 0.0 && welt.Tick() as f64 >= pm.testPosten && !TEST_POSTEN.with(|g| g.borrow()[i]) {
        TEST_POSTEN.with(|g| g.borrow_mut()[i] = true);
        let baken: Vec<(i32, i32)> = if pm.testBakeX > 0.0 { vec![(pm.testBakeX as i32, pm.testBakeY as i32)] } else { Vec::new() };
        setzeAussenposten(welt, z, pm.testPostenX as i32, pm.testPostenY as i32, pm.testPostenGroesse as i32, &baken);
    }
    POSTEN.with(|p| { let mut p = p.borrow_mut(); if p[i].is_empty() { None } else { Some(p[i].remove(0)) } })
}

pub fn auftragErledigt(z: &Zustand) { AUFTRAG.with(|a| a.borrow_mut()[sp(z)] = None); NOETIG.with(|n| n.borrow_mut()[sp(z)] = 0); }
pub fn setzeNoetig(z: &Zustand, kw: i32) { NOETIG.with(|n| n.borrow_mut()[sp(z)] = kw); }
/// Kampfwert fuer den offenen Auftrag (0 = keiner)
pub fn noetig(z: &Zustand) -> i32 { NOETIG.with(|n| n.borrow()[sp(z)]) }

pub fn mission(z: &Zustand) -> bool {
    BEFEHL.with(|b| b.borrow()[sp(z)].mission).unwrap_or_else(|| basis(z).missionsModus >= 0.5)
}

fn basis(z: &Zustand) -> crate::cpp::zustand::Parameter { BASIS.with(|b| b.borrow()[sp(z)]).unwrap_or_else(|| PAR(z.spieler)) }

/// Wirksame Stufe: Befehl, sonst Parameter stufe (0-2); im Missionsmodus ohne beides die Schwierigkeit des Spiels;
/// im Mehrspieler-Modus ohne beides schwer (= die bisherige KI)
pub fn stufe(welt: &mut dyn Welt, z: &Zustand) -> i32 {
    if let Some(s) = BEFEHL.with(|b| b.borrow()[sp(z)].stufe) { return s.clamp(0, 2); }
    let p = basis(z).stufe;
    if p >= 0.0 { return (p as i32).clamp(0, 2); }
    if mission(z) { let s = welt.Schwierigkeit(z.spieler); if s >= 0 { return s.clamp(0, 2); } }
    SCHWER
}

pub fn rolle(z: &Zustand) -> i32 { BEFEHL.with(|b| b.borrow()[sp(z)].rolle).unwrap_or(basis(z).rolle as i32) }

/// Je Kampftakt: Bedrohung der Kolonie merken (fuer den Gegenstoss)
pub fn drohungMerken(z: &Zustand, t: i32) {
    DROHUNG.with(|d| {
        let mut d = d.borrow_mut(); let e = &mut d[sp(z)];
        // neue Welle (alte laenger als 6000 Ticks her) oder hoeherer Wert: Hoechstwert und Zeit merken
        if z.feindDrohung > 0 && (t - e.0 > 6000 || z.feindDrohung >= e.1) { *e = (t, z.feindDrohung); }
    });
}

/// Gegenstoss (Rolle defensiv): ein Angriff auf die Kolonie ist abgewehrt (keine Bedrohung mehr) und liegt hoechstens
/// 6000 Ticks zurueck -- dann darf die KI selbst angreifen (mit den normalen Schwellen)
pub fn gegenstoss(z: &Zustand, t: i32) -> bool {
    // abgewehrt: die Bedrohung ist auf hoechstens ein Viertel ihres Hoechstwerts gefallen (ganz 0 wird sie selten)
    let (d, spitze) = DROHUNG.with(|d| d.borrow()[sp(z)]);
    d > 0 && spitze > 0 && z.feindDrohung * 4 <= spitze && t - d <= 6000
}

/// Rolle defensiv: Gegenstoss faellig (abgewehrte Welle, fuer die noch keiner lief)?
pub fn gegenstossFaellig(z: &Zustand, t: i32) -> bool {
    crate::cpp::rollen::aktiv(z).gegenstoss() && gegenstoss(z, t) && GENUTZT.with(|g| g.borrow()[sp(z)]) != DROHUNG.with(|d| d.borrow()[sp(z)].0)
}
pub fn gegenstossGenutzt(z: &Zustand) { let w = DROHUNG.with(|d| d.borrow()[sp(z)].0); GENUTZT.with(|g| g.borrow_mut()[sp(z)] = w); }

/// Gilt die Kampffuehrung in diesem Durchgang? Stufe mittel jeder zweite, leicht jeder dritte (langsamere Reaktion).
pub fn kampfTakt(welt: &mut dyn Welt, z: &Zustand, t: i32, scan: i32) -> bool {
    match stufe(welt, z) { LEICHT => (t / scan) % 3 == 0, MITTEL => (t / scan) % 2 == 0, _ => true }
}

/// Darf die KI jetzt selbst einen Angriff beginnen? (Befehl/Parameter eigeneAngriffe, Rolle, Schonfrist der Stufe)
pub fn eigeneAngriffe(z: &Zustand, t: i32) -> bool {
    let an = BEFEHL.with(|b| b.borrow()[sp(z)].angriffe).unwrap_or_else(|| {
        let r = rolle(z);
        basis(z).eigeneAngriffe >= 0.5 && crate::cpp::rollen::nach(r).eigeneAngriffe(z, t)
    });
    an && (t as f64) >= PAR(z.spieler).schonfrist
}

pub fn setzeMission(welt: &mut dyn Welt, z: &mut Zustand, an: bool) { BEFEHL.with(|b| b.borrow_mut()[sp(z)].mission = Some(an)); anwenden(welt, z); }
pub fn setzeStufe(welt: &mut dyn Welt, z: &mut Zustand, s: i32) { BEFEHL.with(|b| b.borrow_mut()[sp(z)].stufe = Some(s)); anwenden(welt, z); }
pub fn setzeRolle(welt: &mut dyn Welt, z: &mut Zustand, r: i32) { BEFEHL.with(|b| b.borrow_mut()[sp(z)].rolle = Some(r)); anwenden(welt, z); }
pub fn setzeAngriffe(welt: &mut dyn Welt, z: &mut Zustand, an: bool) {
    BEFEHL.with(|b| b.borrow_mut()[sp(z)].angriffe = Some(an));
    melde(welt, z, "modus", mapNone, z.bx, z.by, &format!("Mission: eigene Angriffe {}", if an { "an" } else { "aus" }));
}

/// Befehl der Mission (befehl.rs): eine Stellschraube waehrend des Spiels aendern -- im geladenen Satz (vor Stufe und
/// Rolle), dann neu anwenden. false = Name unbekannt.
pub fn parameterAendern(welt: &mut dyn Welt, z: &mut Zustand, name: &str, wert: f64) -> bool {
    let i = sp(z);
    let mut q = basis(z);
    let ok = match crate::cpp::ablauf::feld(&mut q, name) { Some(f) => { *f = wert; true } None => false };
    if ok { BASIS.with(|b| b.borrow_mut()[i] = Some(q)); anwenden(welt, z); }
    ok
}

thread_local! {
    /// Befehl der Mission: Kindergarten-Schwellen (aus ueber, wieder an unter -- freie Arbeiter)
    static KIGA: RefCell<[Option<(i32, i32)>; 8]> = RefCell::new(Default::default());
}

/// Mission (Codegen-Editor, Nutzer 2026-11-22: "Die Schwelle soll anpassbar sein im Game Editor"): Kindergarten aus, sobald
/// mehr als `aus` Arbeiter frei sind, wieder an unter `an`
pub fn setzeKigaSchwellen(welt: &mut dyn Welt, z: &mut Zustand, aus: i32, an: i32) {
    KIGA.with(|k| k.borrow_mut()[sp(z)] = Some((aus, an.min(aus))));
    melde(welt, z, "modus", mapNursery, z.bx, z.by, &format!("Mission: Kindergarten aus ueber {} freien Arbeitern, wieder an unter {}", aus, an.min(aus)));
}

/// Wirksame Kindergarten-Schwellen: Befehl der Mission, sonst die Parameter kigaAus / kigaAn
pub fn kigaSchwellen(z: &Zustand) -> (i32, i32) {
    KIGA.with(|k| k.borrow()[sp(z)]).unwrap_or_else(|| { let p = PAR(z.spieler); (p.kigaAus as i32, p.kigaAn as i32) })
}

/// Stufe und Rolle auf den geladenen Parametersatz rechnen (nach parameterLaden und bei jedem Wechsel)
pub fn anwenden(welt: &mut dyn Welt, z: &mut Zustand) {
    let i = sp(z);
    if BASIS.with(|b| b.borrow()[i].is_none()) { let p = PAR(z.spieler); BASIS.with(|b| b.borrow_mut()[i] = Some(p)); }
    let mut q = basis(z);
    let s = stufe(welt, z);
    let r = rolle(z);
    // Schwierigkeit: schwer = die bisherige KI. Leichter heisst: mehr Ueberlegenheit verlangt, kleinere Wellen, spaeter der
    // erste Angriff, einfachere Gefechtsfuehrung, weniger Ausbau der Fabriken -- nie Boni.
    match s {
        LEICHT => {
            q.ueberlegenheit *= 1.6; q.welle = if q.welle >= 1.0 { q.welle.min(8.0) } else { 8.0 };
            q.schonfrist = q.schonfrist.max(40000.0); q.gefecht = 0.0; q.fabrikErz = 0.0; q.zermuerbAbstand *= 2.0;
        }
        MITTEL => {
            q.ueberlegenheit *= 1.3; q.welle = if q.welle >= 1.0 { q.welle.min(16.0) } else { 16.0 };
            q.schonfrist = q.schonfrist.max(20000.0); if q.gefecht >= 1.5 { q.gefecht = 1.0; } q.zermuerbAbstand *= 1.5;
        }
        _ => {}
    }
    // Rolle (rollen.rs): ihre Werte auf den Satz
    let rolle = crate::cpp::rollen::nach(r);
    rolle.werte(&mut q);
    // Missionsmodus (Nutzer 2026-11-22): Minen nur nahe einer Basis (35 Kacheln), eine je Sorte; Mauern an den Zugaengen
    // aus dem Gelaende (Fels zu Fels, mit Tor) statt Stuecken an jedem Turm
    if mission(z) {
        if q.minenUmkreis == 0.0 { q.minenUmkreis = 35.0; }
        if q.minenJeSorte == 0.0 { q.minenJeSorte = 1.0; }
        if q.zugangMauer == 0.0 { q.zugangMauer = 1.0; }
        if q.wacheVorBasis == 0.0 { q.wacheVorBasis = 1.0; }
        if q.wachePatrouille == 0.0 { q.wachePatrouille = 1.0; }
        // Bezirke statt des dichten Bebauungsplans
        if q.bezirke == 0.0 { q.bezirke = 1.0; }
        if q.bezirke >= 0.5 { q.vorplan = 0.0; }
        if q.gebietAuto == 0.0 { q.gebietAuto = 1.0; }
        // kernLuft (luftiger Kern) bleibt aus: im Original blieben einzelne seiner Roehrenkacheln dauerhaft unbebaut, dahinter
        // stand jeder Ausbau still (cm03 ab ~195 000; im Simulator nicht nachzustellen). Mit kernLuft=1 einschaltbar.
        if q.roehrenVorrang == 0.0 { q.roehrenVorrang = 1.0; }
        if q.roehreAnNetz == 0.0 { q.roehreAnNetz = 1.0; }
        if q.kigaBremse == 0.0 { q.kigaBremse = 1.0; }
        if q.raumhafen == 0.0 { q.raumhafen = 1.0; }
        if q.spinnen == 0.0 { q.spinnen = 1.0; }
        if q.aufstieg == 0.0 { q.aufstieg = 1.0; }
        if q.mhd == 0.0 { q.mhd = 1.0; }
        if q.solar == 0.0 { q.solar = 1.0; }
    }
    // Verhaltensmerkmale: hier und nur hier aus Modus und Rolle
    let m = mission(z);
    let v = Verhalten { basenGetrennt: m, postenNurAufBefehl: m, mauernAnZugaengen: m, roehrenPflege: m, plaetzeWiederverwenden: m,
                        ferneBauGeduld: m, armeeNotRang: m, kolonieAusbau: m, befehlsKampf: m, erkunder: false };
    let mut v = v; rolle.verhalten(&mut v);
    VERHALTEN.with(|x| x.borrow_mut()[i] = v);
    crate::cpp::globale::par.with(|p| p.borrow_mut()[i] = q);
    // Mehrspieler ohne Vorgaben: keine Meldung (die Spur bleibt gleich wie vor dem Missionsmodus)
    if !mission(z) && s == SCHWER && r == ROLLE_KEINE && BEFEHL.with(|b| b.borrow()[i].angriffe).is_none() && q.eigeneAngriffe >= 0.5 && q.schonfrist <= 0.0 { return; }
    let sn = ["leicht", "mittel", "schwer"][s as usize];
    let rn = rolle.name();
    melde(welt, z, "modus", mapNone, z.bx, z.by, &format!("{}: Stufe {}, Rolle {}, eigene Angriffe {}",
          if mission(z) { "Missionsmodus" } else { "Mehrspieler" }, sn, rn, if eigeneAngriffe(z, i32::MAX) { "an" } else { "aus" }));
}
