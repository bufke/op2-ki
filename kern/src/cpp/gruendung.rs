//! Gruendungsplaner (op2-ki#7, Mehrbasen 1, PAR gruendung): wann, wo und aus welchem Anlass die KI eine neue Basis gruendet.
//! Keine festen Regeln -- je Kandidat (Ort + Anlass) Nutzwert im Planungshorizont gegen Kosten und Risiko, gerechnet in
//! **Erzwert im Horizont** (wie Bauwahl, Kampf und Zwecke, zwecke.rs). Der Anlass wird der erste Zweck der Basis (op2-ki#8).
//!
//! Je Kandidat:
//! - **Nutzwert** (Anlass Erz): Mehrertrag gegenueber Lastwagen von daheim (Rechnung wie bisher `zweitbasis::bakenfeld`,
//!   Seltenerz doppelt, nach Balken), mal Anteil der Arbeiter, die fuer die Basis frei sind, mal dem Anteil des Horizonts,
//!   der nach der Verzoegerung durch offene Bauplaetze daheim noch bleibt.
//! - **Kosten:** Gruendung und Betrieb (Kommandozentrale, Schmelze, Tuerme, Fabriken, Lastwagen, Robo-Miner).
//! - **Risiko:** Verlustchance x (Kosten + Nutzwert) x `gpRisiko`. Verlustchance aus der Bedrohung am Ort (Feindarmee im
//!   Umkreis gegen die eigene Kraft dort, Naehe der Feindbasis -- zwecke::bedrohungAn) und der sichtbaren Feindarmee,
//!   gewichtet mit der Lage zwischen uns und dem Feind (Wegabstaende aus der Gelaendeanalyse).
//! - **Entscheidung:** (Nutzwert - Risiko) / Kosten gegen die beste andere Verwendung des Erzes: `zbNutzen` (Ertrag deckt die
//!   Kosten), erhoeht um den Kampfwert je Erz, solange die Armee unter ihrem Soll ist (Mangel x (1 + Bedrohung daheim)).
//!   Gegruendet wird nur, wenn das Lager die Gruendung (Kommandozentrale + Schmelze) bezahlt, nach Abzug laufender Gruendungen.
//!
//! Die Sperren aus `zweitbasis::bereit()` (Armee-Anteil, Bedrohung, Feindarmee, offene Plaetze, Erzueberschuss, Erz,
//! Arbeiter) und die feste Zahl `zbAnzahl` gelten mit dem Planer nicht mehr; Obergrenze ist `gpAnzahl` (Tests) bzw.
//! MAX_BASEN. Takt alle 2000 Ticks je freiem Platz, dazu sofort bei Ereignissen (Basis verloren, Bakenfeld frei; `ereignis`).
//! Ein Missionsbefehl `basis=` (befehl.rs) geht vor. Mit PAR `gpAnlaesse` (op2-ki#23) dazu die Anlaesse Platzmangel (Bauwuensche
//! daheim scheitern an "kein Bauplatz"), Ausweichen (Zuflucht vor einer Belagerung) und Front/Vorposten (Engstelle zwischen
//! Feind und uns) -- siehe DOKU/gruendung.md, Stufen 2+3.
use std::cell::RefCell;

use super::gelaende::Gelaende;
use super::zweitbasis::{zb, MAX_ZB};
use super::*;

/// Takt des Planers je freiem Platz (Ticks)
pub const TAKT: i32 = 2000;
/// Gelaendeanalyse (Wegabstaende eigen/Feind) so lange wiederverwenden (Ticks), solange Basis und Feindbasis gleich bleiben
const GELAENDE_GUELTIG: i32 = 20000;
/// Bauzeit je offenem Bauplatz daheim (Ticks): so lange verzoegert er die Gruendung (ConVecs, Strukturfabrik belegt)
const BAU_VERZUG: f64 = 1500.0;
/// So lange belegt eine laufende Gruendung ConVecs und Baugruppe, bis ihre Kommandozentrale steht (Ticks; gemessen auf den
/// grossen Karten ~8000-11000): eine weitere Gruendung beginnt erst danach zu foerdern
const GRUENDUNG_VERZUG: f64 = 10000.0;

/// Anlaesse (= erster Zweck der Basis, zwecke.rs)
pub const ANLASS_ERZ: usize = super::zwecke::ZWECK_ERZ;
pub const ANLASS_PLATZ: usize = super::zwecke::ZWECK_PLATZ;
pub const ANLASS_FRONT: usize = super::zwecke::ZWECK_FRONT;
pub const ANLASS_ZUFLUCHT: usize = super::zwecke::ZWECK_ZUFLUCHT;

/// Stau daheim (Anlass Platzmangel, op2-ki#23): so lange (Ticks) ohne neues Scheitern gilt er als vorbei
pub const STAU_ENDE: i32 = 10000;
/// Ein Stau, der so lange (Ticks) anhaelt, gilt als dauerhaft (daheim wird kein Gebaeude abgerissen; frueher zaehlt er anteilig)
const STAU_NORM: f64 = 5000.0;
/// Gleitende Gefaehrdung der Startbasis (Belagerung statt eines einzelnen Ueberfalls): Zeitkonstante (Ticks)
const BELAGERUNG_GLAETTUNG: f64 = 10000.0;
/// Kandidaten-Orte fuer Kolonie-Basen (Platz, Zuflucht): Raster (Kacheln), Umkreis der Flaechenzaehlung, volle Flaeche
const ORT_RASTER: i32 = 6;
const FLAECHE_R: i32 = 9;
const FLAECHE_VOLL: f64 = 200.0;
/// So weit (Wegkacheln) liegen Kandidaten fuer Kolonie-Basen hoechstens von daheim (Belieferung mit Bausaetzen)
const ORT_WEIT: i32 = 120;
/// So weit (Kacheln) hinter dem Pass (zur eigenen Basis hin) liegt die Mitte eines Vorpostens
const FRONT_HINTER: f64 = 6.0;

/// Ergebnis des Planers: Ort (Bakenfeld), Bake, Anlass und die Rechnung als Text
pub struct Wahl { pub x: i32, pub y: i32, pub bake: Id, pub anlass: usize, pub text: String }

/// Ein Kandidat mit seiner Rechnung (Erzwert im Horizont)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kandidat {
    pub x: i32, pub y: i32, pub bake: Id, pub anlass: usize,
    pub nutzwert: f64, pub kosten: f64, pub verlust: f64, pub risiko: f64,
}
impl Kandidat {
    /// Netto-Nutzen je Erz Kosten
    pub fn jeErz(&self) -> f64 { (self.nutzwert - self.risiko) / self.kosten.max(1.0) }
}

/// Verlustchance (0..1) einer Basis am Ort: Bedrohung dort, dazu die Feindarmee (Anteil an beiden Armeen) nach der Lage
/// zwischen uns und dem Feind (Weg zu uns / Weg zu beiden; Feind nicht erreichbar: 0)
pub fn verlustChance(ort: f64, feindArmee: f64, eigeneArmee: f64, d_eigen: i32, d_feind: i32) -> f64 {
    let ueber = feindArmee.max(0.0) / (feindArmee.max(0.0) + eigeneArmee.max(0.0) + 1.0);
    let lage = if d_feind < 0 { 0.0 } else { d_eigen.max(0) as f64 / (d_eigen.max(0) + d_feind.max(0)).max(1) as f64 };
    (1.0 - (1.0 - ort.clamp(0.0, 1.0)) * (1.0 - ueber * lage)).clamp(0.0, 1.0)
}

/// Beste andere Verwendung des Erzes, als Schwelle fuer den Netto-Nutzen je Erz: `zbNutzen`, erhoeht um den Kampfwert je
/// Erz, solange die Armee unter ihrem Soll ist (Soll 0 = kein Mangel; Bedrohung daheim 0..100)
pub fn schwelle(zbNutzen: f64, eigeneArmee: i32, sollArmee: i32, bedrohung: i32) -> f64 {
    let mangel = if sollArmee > 0 { (1.0 - eigeneArmee as f64 / sollArmee as f64).clamp(0.0, 1.0) } else { 0.0 };
    zbNutzen * (1.0 + mangel * (1.0 + bedrohung.clamp(0, 100) as f64 / 100.0))
}

/// Gelaende-Zwischenspeicher je Spieler: (Tick, Basismitte, Feindbasis, Wegabstaende eigen/Feind)
/// und (nur mit gpAnlaesse) bebaubare Kacheln und Engstellen
struct Geo { t: i32, mitte: (i32, i32), feind: (i32, i32), d_eigen: Vec<i32>, d_feind: Vec<i32>, bebaubar: Vec<bool>, eng: Vec<Eng> }
thread_local! { static GEO: RefCell<[Option<Geo>; 8]> = RefCell::new(Default::default()); }
/// Engstelle fuer den Anlass Front (gelaende.rs): Abstand von daheim (Wegkacheln), Mitte des groessten Passes, Richtung zum
/// Feind, Anteil des groessten Passes am ganzen Querschnitt (mehrere Paesse: ein Vorposten deckt nur seinen)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eng { pub abstand: i32, pub mitte: (i32, i32), pub zum_feind: (f64, f64), pub anteil: f64 }
/// Ereignis-Takt je Spieler: (naechste Pruefung, Kommandozentralen, freie Baken) der letzten Pruefung
thread_local! { static EREIGNIS: RefCell<[Option<(i32, i32, i32)>; 8]> = RefCell::new(Default::default()); }
/// Stau daheim je Spieler (Anlass Platzmangel): seit, zuletzt gescheitert, gescheiterte Bauwuensche (Typ, Erzwert)
#[derive(Clone, Default)]
struct Stau { seit: i32, letzte: i32, wuensche: Vec<(i32, f64)>, gemeldet: bool }
thread_local! { static STAU: RefCell<[Option<Stau>; 8]> = RefCell::new(Default::default()); }
/// Nach dem Ereignis Platzmangel die Rechnung des Planers einmal ungedrosselt in die Spur (je Spieler)
thread_local! { static MELDEN: RefCell<[bool; 8]> = RefCell::new([false; 8]); }
/// Soll die naechste Rechnung des Planers ungedrosselt gemeldet werden? (setzt zurueck)
pub fn meldenNachEreignis(sp: i32) -> bool { MELDEN.with(|m| std::mem::replace(&mut m.borrow_mut()[(sp & 7) as usize], false)) }
/// Gleitende Gefaehrdung der Startbasis je Spieler: (letzter Tick, Wert 0..1)
thread_local! { static BELAG: RefCell<[(i32, f64); 8]> = RefCell::new([(0, 0.0); 8]); }
/// Gesperrte Kandidaten-Orte ohne Bake (kein Platz fuer die Kommandozentrale): (x, y, bis)
thread_local! { static ORT_SPERRE: RefCell<[Vec<(i32, i32, i32)>; 8]> = RefCell::new(Default::default()); }
pub fn zuruecksetzen_gruendung() {
    GEO.with(|g| *g.borrow_mut() = Default::default()); EREIGNIS.with(|e| *e.borrow_mut() = Default::default());
    STAU.with(|s| *s.borrow_mut() = Default::default()); BELAG.with(|b| *b.borrow_mut() = [(0, 0.0); 8]);
    ORT_SPERRE.with(|o| *o.borrow_mut() = Default::default()); MELDEN.with(|m| *m.borrow_mut() = [false; 8]);
}

/// Anlaesse Platzmangel, Ausweichen und Front (op2-ki#23, PAR gpAnlaesse, nur mit dem Planer)?
pub fn anlaesse(sp: i32) -> bool { let p = PAR(sp); p.gruendung >= 0.5 && p.gpAnlaesse >= 0.5 }

/// Ein Bauwunsch der Startbasis scheiterte an "kein Bauplatz" (bau/gruppe.rs): in den Stau eintragen (Anlass Platzmangel)
pub fn platzMangel(welt: &mut dyn Welt, z: &Zustand, typ: i32) {
    if !anlaesse(z.spieler) { return; }
    let t = welt.Tick(); let i = (z.spieler & 7) as usize;
    let wert = (welt.GetOreCost(typ, z.spieler) + 2 * welt.GetRareOreCost(typ, z.spieler)) as f64;
    STAU.with(|s| {
        let mut s = s.borrow_mut();
        if s[i].as_ref().map_or(true, |st| t - st.letzte > STAU_ENDE) { s[i] = Some(Stau { seit: t, letzte: t, wuensche: Vec::new(), gemeldet: false }); }
        let st = s[i].as_mut().unwrap();
        st.letzte = t;
        if let Some(w) = st.wuensche.iter_mut().find(|w| w.0 == typ) { w.1 = w.1.max(wert); } else { st.wuensche.push((typ, wert)); }
    });
}

/// Laufender Stau daheim: (Dauer in Ticks vom ersten bis zum letzten Scheitern, Erzwert der gescheiterten Bauwuensche, je Typ
/// einmal) oder None. Die Dauer waechst nur, solange daheim weiter Bauten scheitern -- nimmt eine andere Basis sie auf
/// (basiswahl::ortFuerKolonie), steht sie still.
pub fn stau(sp: i32, t: i32) -> Option<(i32, f64)> {
    STAU.with(|s| s.borrow()[(sp & 7) as usize].as_ref().filter(|st| t - st.letzte <= STAU_ENDE)
        .map(|st| (st.letzte - st.seit, st.wuensche.iter().map(|w| w.1).sum())))
}

/// Gefaehrdung der Startbasis (zwecke.rs, je Spur-Takt) gleitend mitfuehren: Belagerung statt eines einzelnen Ueberfalls
pub fn belagerungMessen(sp: i32, t: i32, bedrohung: f64) {
    BELAG.with(|b| {
        let mut b = b.borrow_mut(); let e = &mut b[(sp & 7) as usize];
        let a = if e.0 == 0 { 1.0 } else { ((t - e.0).max(0) as f64 / BELAGERUNG_GLAETTUNG).min(1.0) };
        e.1 += a * (bedrohung.clamp(0.0, 1.0) - e.1); e.0 = t.max(1);
    });
}
/// Gleitende Gefaehrdung der Startbasis (0..1)
pub fn belagerung(sp: i32) -> f64 { BELAG.with(|b| b.borrow()[(sp & 7) as usize].1) }

/// Kandidaten-Ort ohne Bake sperren (kein Platz fuer die Kommandozentrale)
pub fn ortSperren(sp: i32, x: i32, y: i32, bis: i32) { ORT_SPERRE.with(|o| o.borrow_mut()[(sp & 7) as usize].push((x, y, bis))); }
fn ortGesperrt(sp: i32, x: i32, y: i32, t: i32) -> bool {
    ORT_SPERRE.with(|o| o.borrow()[(sp & 7) as usize].iter().any(|&(a, b, bis)| bis > t && (a - x).pow(2) + (b - y).pow(2) <= ORT_RASTER * ORT_RASTER))
}

/// So oft (Ticks) prueft der Planer auf Ereignisse
pub const EREIGNIS_TAKT: i32 = 200;

/// Ereignis-Takt (Plan op2-ki#7: "selten, plus sofort bei Ereignissen"): Some(Grund), wenn seit der letzten Pruefung eine
/// Kommandozentrale verloren ging (Basis verloren, op2-ki#12) oder ein Bakenfeld frei wurde (Mine zerstoert, Bake neu) -- dann
/// rechnet der Planer gleich statt erst nach TAKT. Platzmangel und Ausweichen kommen mit ihren Anlaessen (Stufe 2).
pub fn ereignis(welt: &mut dyn Welt, z: &Zustand) -> Option<String> {
    let i = (z.spieler & 7) as usize; let t = welt.Tick();
    let alt = EREIGNIS.with(|e| e.borrow()[i]);
    if alt.is_some_and(|a| t < a.0) { return None; }
    let cc = welt.PlayerBuildingEnum(z.spieler, mapCommandCenter).into_iter().filter(|&u| welt.IsLive(u)).count() as i32;
    let bis = welt.hoechsteEinheit();
    let mut frei = 0;
    for id in 1..=bis.max(0) {
        if !welt.IsLive(id) || welt.GetType(id) != mapMiningBeacon { continue; }
        let lo = welt.Location(id);
        if !mineAuf(welt, lo) { frei += 1; }
    }
    EREIGNIS.with(|e| e.borrow_mut()[i] = Some((t + EREIGNIS_TAKT, cc, frei)));
    let (_, cc0, frei0) = alt?;
    if cc < cc0 { return Some(format!("Kommandozentrale verloren ({} -> {})", cc0, cc)); }
    if frei > frei0 { return Some(format!("Bakenfeld frei geworden ({} -> {} freie Baken)", frei0, frei)); }
    // Platzmangel daheim (op2-ki#23): seit der letzten Pruefung hat ein Stau begonnen
    // (gemeldet, sobald er STAU_NORM anhaelt -- vorher zaehlt er nur anteilig)
    if let Some((dauer, wert)) = stau(z.spieler, t) {
        let neu = dauer as f64 >= STAU_NORM && STAU.with(|s| s.borrow_mut()[i].as_mut().is_some_and(|st| !std::mem::replace(&mut st.gemeldet, true)));
        if neu { MELDEN.with(|m| m.borrow_mut()[i] = true); return Some(format!("Platzmangel daheim seit {} Ticks (Bauwuensche {:.0} Erz)", dauer, wert)); }
    }
    None
}

fn gelaende(welt: &mut dyn Welt, z: &Zustand, feind: (i32, i32)) -> (Vec<i32>, Vec<i32>) { let g = geo(welt, z, feind); (g.0, g.1) }

/// Gelaende (zwischengespeichert): Wegabstaende eigen/Feind, bebaubare Kacheln und Engstellen (beide nur mit gpAnlaesse)
fn geo(welt: &mut dyn Welt, z: &Zustand, feind: (i32, i32)) -> (Vec<i32>, Vec<i32>, Vec<bool>, Vec<Eng>) {
    let i = (z.spieler & 7) as usize; let t = welt.Tick();
    if let Some(g) = GEO.with(|g| g.borrow()[i].as_ref().filter(|g| g.mitte == (z.bx, z.by) && g.feind == feind && t - g.t < GELAENDE_GUELTIG)
        .map(|g| (g.d_eigen.clone(), g.d_feind.clone(), g.bebaubar.clone(), g.eng.clone()))) { return g; }
    let (b, h) = (z.breite, z.hoehe);
    let mut zellen = vec![0i32; (b * h) as usize];
    for y in 0..h { for x in 0..b { let lo = engine(welt, z, x, y); zellen[(y * b + x) as usize] = welt.GetCellType(lo); } }
    let mit = anlaesse(z.spieler);
    // Engstellen (Anlass Front): ausserhalb der Startbasis bis vor die Feindbasis (Breite hoechstens engBreite wie die Engstellen
    // der Verteidigung)
    let (rmin, rmax, breit) = if mit { (super::zweitbasis::BASIS_UMKREIS, z.breite.max(z.hoehe) * 2, PAR(z.spieler).engBreite.max(1.0) as i32) } else { (1, 0, 0) };
    let g = Gelaende::neu(&zellen, b, h, (z.bx, z.by), feind, 0.4, rmin, rmax, breit);
    let bebaubar: Vec<bool> = if mit { zellen.iter().map(|&c| zelleBebaubar(welt, c)).collect() } else { Vec::new() };
    // (ganzer Weg ausserhalb beider Basen; feindnahe Engstellen wertet das Risiko ab)
    let eng: Vec<Eng> = g.engstellen.iter().filter(|e| e.abstand + super::zweitbasis::BASIS_UMKREIS <= g.weg).filter_map(|e| {
        let p = e.paesse.first()?;
        Some(Eng { abstand: e.abstand, mitte: p.mitte, zum_feind: p.zum_feind, anteil: p.kacheln.len() as f64 / e.breite.max(1) as f64 })
    }).collect();
    if mit && feind != (z.bx, z.by) {
        let txt: Vec<String> = eng.iter().map(|e| format!("{},{} (Abstand {}, Pass {:.0} %)", e.mitte.0, e.mitte.1, e.abstand, 100.0 * e.anteil)).collect();
        melde(welt, z, "zweitbasis", mapNone, z.bx, z.by, &format!("Gruendungsplaner: Engstellen fuer Vorposten (Weg zum Feind {}): {}", g.weg, if txt.is_empty() { "keine".to_string() } else { txt.join("; ") }));
    }
    GEO.with(|x| x.borrow_mut()[i] = Some(Geo { t, mitte: (z.bx, z.by), feind, d_eigen: g.d_eigen.clone(), d_feind: g.d_feind.clone(), bebaubar: bebaubar.clone(), eng: eng.clone() }));
    (g.d_eigen, g.d_feind, bebaubar, eng)
}

/// Belegte Kacheln (Gebaeude aller Spieler samt 1 Kachel Rand) als Raster
fn belegt(welt: &mut dyn Welt, z: &Zustand) -> Vec<bool> {
    let (b, h) = (z.breite, z.hoehe);
    let mut v = vec![false; (b * h).max(0) as usize];
    for p in 0..welt.NoPlayers() {
        for &typ in GEBAEUDE.iter() {
            let g = grundflaeche(welt, typ);
            for u in welt.PlayerBuildingEnum(p, typ) {
                if !welt.IsLive(u) { continue; }
                let lo = welt.Location(u); let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
                for yy in (y - g.h / 2 - 1)..=(y + g.h / 2 + 1) { for xx in (x - g.w / 2 - 1)..=(x + g.w / 2 + 1) {
                    if xx >= 0 && yy >= 0 && xx < b && yy < h { v[(yy * b + xx) as usize] = true; }
                } }
            }
        }
    }
    v
}

/// Freie bebaubare Kacheln im Umkreis r um (x, y)
pub fn flaeche(bebaubar: &[bool], belegt: &[bool], b: i32, h: i32, x: i32, y: i32, r: i32) -> i32 {
    let mut n = 0;
    for yy in (y - r).max(0)..=(y + r).min(h - 1) { for xx in (x - r).max(0)..=(x + r).min(b - 1) {
        if (xx - x).pow(2) + (yy - y).pow(2) > r * r { continue; }
        let i = (yy * b + xx) as usize;
        if bebaubar.get(i).copied().unwrap_or(false) && !belegt.get(i).copied().unwrap_or(true) { n += 1; }
    } }
    n
}

/// Kosten einer Basis am Bakenfeld (Gruendung und Betrieb, Erz)
pub fn kostenErz(welt: &mut dyn Welt, z: &Zustand) -> i32 {
    let p = PAR(z.spieler);
    welt.GetOreCost(mapCommandCenter, z.spieler) + welt.GetOreCost(mapCommonOreSmelter, z.spieler)
        + (p.zbTuerme as i32) * (welt.GetOreCost(mapGuardPost, z.spieler) + 450)
        + if p.zbFabrik > 0.0 { welt.GetOreCost(mapVehicleFactory, z.spieler) } else { 0 }
        // Strukturfabrik nur im alten Weg (zbStruktur=2); nach Nutzen (op2-ki#9) baut sie sie erst, wenn sie die Lieferungen
        // von daheim aufwiegt -- dann zahlt sie sich selbst
        + if p.zbStruktur >= 1.5 { welt.GetOreCost(mapStructureFactory, z.spieler) } else { 0 }
        + 2 * welt.GetOreCost(mapCargoTruck, z.spieler) + welt.GetOreCost(mapRoboMiner, z.spieler)
}

/// Kosten einer Basis ohne Bake (Anlaesse Platz, Zuflucht, Front): Kommandozentrale und ihre Tuerme
pub fn kostenOhneBake(welt: &mut dyn Welt, z: &Zustand) -> i32 {
    let p = PAR(z.spieler);
    welt.GetOreCost(mapCommandCenter, z.spieler) + (p.zbTuerme as i32) * (welt.GetOreCost(mapGuardPost, z.spieler) + 450)
}

/// Nutzwert Platzmangel (Erzwert im Horizont): Wert der Bauwuensche, die daheim an "kein Bauplatz" scheitern, x Dauer des
/// Staus (ab STAU_NORM dauerhaft, vorher anteilig) x Anteil der vollen Flaeche am Ort
pub fn nutzwertPlatz(wunschWert: f64, dauer: i32, flaeche: i32) -> f64 {
    wunschWert.max(0.0) * (dauer.max(0) as f64 / STAU_NORM).min(1.0) * (flaeche.max(0) as f64 / FLAECHE_VOLL).min(1.0)
}

/// Nutzwert Ausweichen (Zuflucht): Kolonie-Wert daheim x (Gefaehrdung daheim, gleitend - Gefaehrdung am Ort), dazu der
/// Platz am Ort (eine Zuflucht ohne Bauflaeche nimmt nichts auf)
pub fn nutzwertZuflucht(kolonie: f64, belagerung: f64, ort: f64, flaeche: i32) -> f64 {
    kolonie.max(0.0) * (belagerung - ort).max(0.0) * (flaeche.max(0) as f64 / FLAECHE_VOLL).min(1.0)
}

/// Nutzwert Front/Vorposten: geschuetzter Wert hinter der Engstelle x Bedrohung (gleitend daheim oder am Pass, das
/// Groessere) x Anteil des Passes am Querschnitt (mehrere Paesse: der Vorposten deckt nur seinen)
pub fn nutzwertFront(geschuetzt: f64, bedrohung: f64, anteil: f64) -> f64 {
    geschuetzt.max(0.0) * bedrohung.clamp(0.0, 1.0) * anteil.clamp(0.0, 1.0)
}

/// Kandidaten fuer die Anlaesse Platzmangel, Ausweichen und Front (op2-ki#23, PAR gpAnlaesse). Platz und Zuflucht: grosse
/// freie Bauflaechen (Raster ORT_RASTER, Flaeche im Umkreis FLAECHE_R), erreichbar, abseits der bestehenden Basen; Front:
/// Engstellen zwischen Feind und uns (gelaende.rs), die Mitte FRONT_HINTER Kacheln hinter dem Pass. Ohne Anlass (kein Stau,
/// keine Gefaehrdung) gibt es keine Kandidaten -- die teure Flaechensuche laeuft nur dann.
/// `feind` = Feindbasis; None (keine mehr): nur Platzmangel, Wege von daheim.
fn kandidatenAnlaesse(welt: &mut dyn Welt, z: &Zustand, feind: Option<(i32, i32)>) -> Vec<Kandidat> {
    let mut v: Vec<Kandidat> = Vec::new();
    if !anlaesse(z.spieler) { return v; }
    let sp = z.spieler; let t = welt.Tick();
    let ohneFeind = feind.is_none();
    let feind = feind.unwrap_or((z.bx, z.by));
    let stau = stau(sp, t);
    let belag = belagerung(sp);
    let kolonie = z.basen[0].zweck[super::zwecke::ZWECK_PLATZ];
    // je Anlass Platz/Zuflucht eine Basis: steht oder entsteht schon eine, bringt eine weitere fuer denselben Stau bzw. dieselbe
    // Gefaehrdung nichts mehr (die Kolonie waechst dort weiter, auch an ihren Roehrenstutzen)
    let hat = |a: usize| (0..MAX_ZB).map(|k| zb(sp, k)).any(|s| s.phase > 0 && s.nr > 0 && s.nr < MAX_BASEN && z.basen[s.nr].anlass == a as i32 + 1);
    let platzMoeglich = stau.is_some_and(|s| s.1 > 0.0) && !hat(ANLASS_PLATZ);
    let zufluchtMoeglich = !ohneFeind && belag > 0.0 && kolonie > 0.0 && !hat(ANLASS_ZUFLUCHT);
    let (d_eigen, _d_feind, bebaubar, eng) = geo(welt, z, feind);
    let (b, h) = (z.breite, z.hoehe);
    let kosten = kostenOhneBake(welt, z) as f64;
    // Mitten der bestehenden Basen (Startbasis und Plaetze des Planers): neue Kolonie-Basen nicht in ihr Gebiet
    let mut mitten: Vec<(i32, i32)> = vec![(z.bx, z.by)];
    for k in 0..MAX_ZB { let s = zb(sp, k); if s.phase > 0 || s.groesse > 0 { mitten.push((s.x, s.y)); } }
    let abseits = |x: i32, y: i32| mitten.iter().all(|&(a, c)| (a - x).pow(2) + (c - y).pow(2) > (super::zweitbasis::BASIS_UMKREIS + 10).pow(2));
    if (platzMoeglich || zufluchtMoeglich) && !bebaubar.is_empty() {
        let bel = belegt(welt, z);
        let mut orte: Vec<(i32, i32, i32)> = Vec::new();
        let mut y = ORT_RASTER / 2;
        while y < h {
            let mut x = ORT_RASTER / 2;
            while x < b {
                let de = d_eigen[(y * b + x) as usize];
                if de > 0 && de <= ORT_WEIT && abseits(x, y) && !ortGesperrt(sp, x, y, t) {
                    let f = flaeche(&bebaubar, &bel, b, h, x, y, FLAECHE_R);
                    if f > 0 { orte.push((x, y, f)); }
                }
                x += ORT_RASTER;
            }
            y += ORT_RASTER;
        }
        let bed: Vec<f64> = { let o: Vec<(i32, i32)> = orte.iter().map(|o| (o.0, o.1)).collect(); super::zwecke::bedrohungAn(welt, z, &o) };
        for (&(x, y, f), &o) in orte.iter().zip(bed.iter()) {
            if let Some((dauer, wert)) = stau.filter(|_| platzMoeglich) {
                let n = nutzwertPlatz(wert, dauer, f);
                if n > 0.0 { v.push(Kandidat { x, y, bake: 0, anlass: ANLASS_PLATZ, nutzwert: n, kosten, verlust: 0.0, risiko: 0.0 }); }
            }
            if zufluchtMoeglich {
                let n = nutzwertZuflucht(kolonie, belag, o, f);
                if n > 0.0 { v.push(Kandidat { x, y, bake: 0, anlass: ANLASS_ZUFLUCHT, nutzwert: n, kosten, verlust: 0.0, risiko: 0.0 }); }
            }
        }
    }
    // Front: geschuetzt ist die Startbasis (gemessener Wert: Erz + Platz) und jede Basis, die naeher an daheim liegt als der Pass
    if !eng.is_empty() && !ohneFeind {
        let gem = |k: usize| z.basen[k].zweck[super::zwecke::ZWECK_ERZ] + z.basen[k].zweck[super::zwecke::ZWECK_PLATZ];
        let mitteE: Vec<(i32, i32)> = eng.iter().map(|e| e.mitte).collect();
        let bedPass = super::zwecke::bedrohungAn(welt, z, &mitteE);
        for (e, &o) in eng.iter().zip(bedPass.iter()) {
            let (x, y) = ((e.mitte.0 as f64 - e.zum_feind.0 * FRONT_HINTER).round() as i32, (e.mitte.1 as f64 - e.zum_feind.1 * FRONT_HINTER).round() as i32);
            if x < 0 || y < 0 || x >= b || y >= h || !abseits(x, y) || ortGesperrt(sp, x, y, t) { continue; }
            let mut geschuetzt = gem(0);
            for k in 1..anzahlBasen(z) {
                let (bx, by) = (z.basen[k].bx, z.basen[k].by);
                if bx < 0 || by < 0 || bx >= b || by >= h || z.basen[k].gruendung != 1 { continue; }
                let d = d_eigen[(by * b + bx) as usize];
                if d >= 0 && d < e.abstand { geschuetzt += gem(k); }
            }
            let n = nutzwertFront(geschuetzt, belag.max(o), e.anteil);
            if n > 0.0 { v.push(Kandidat { x, y, bake: 0, anlass: ANLASS_FRONT, nutzwert: n, kosten, verlust: 0.0, risiko: 0.0 }); }
        }
    }
    v
}

/// Laufende Gruendungen des Planers (Kommandozentrale aufgezeichnet, steht noch nicht)
fn laufendeGruendungen(z: &Zustand) -> i32 {
    (0..MAX_ZB).filter(|&j| { let q = zb(z.spieler, j); q.groesse == 0 && q.phase == 1 }).count() as i32
}

/// Kandidaten fuer den Anlass Erz: freie Bakenfelder (nicht gesperrt, nicht am Feld einer bestehenden Zweitbasis, mindestens
/// zbMinWeg Wegkacheln von daheim -- naeher holen die Lastwagen von daheim)
fn kandidatenErz(welt: &mut dyn Welt, z: &Zustand, l: &Lage) -> Vec<Kandidat> {
    let p = PAR(z.spieler);
    let Some(feind) = super::erweiterung::feindBasis(welt, z) else {
        // keine Feindbasis (mehr): Platzmangel braucht keinen Feind (op2-ki#23) -- Wege dann nur von daheim
        if !anlaesse(z.spieler) { return Vec::new(); }
        let mut v = kandidatenAnlaesse(welt, z, None);
        let (d_eigen, _) = gelaende(welt, z, (z.bx, z.by));
        risikoRechnen(welt, z, &mut v, &d_eigen, &vec![-1; d_eigen.len()]);
        return v;
    };
    let (d_eigen, d_feind) = gelaende(welt, z, feind);
    let b = z.breite;
    let bis = welt.hoechsteEinheit();
    let mut baken: Vec<(Id, i32, i32)> = Vec::new();
    for id in 1..=bis.max(0) {
        if !welt.IsLive(id) || welt.GetType(id) != mapMiningBeacon { continue; }
        let lo = welt.Location(id);
        if mineAuf(welt, lo) { continue; }
        baken.push((id, edX(welt, z, lo), edY(welt, z, lo)));
    }
    let selten_ok = hatTech(welt, z, TECH_SELTENERZ);
    let kosten = kostenErz(welt, z) as f64;
    // Arbeiter: ohne Arbeiter foerdert die Basis nicht -- Ertrag nach dem Anteil, der frei ist
    let arbeiter = welt.GetWorkersRequired(mapCommandCenter, z.spieler) + welt.GetWorkersRequired(mapCommonOreSmelter, z.spieler)
        + if p.zbFabrik > 0.0 { welt.GetWorkersRequired(mapVehicleFactory, z.spieler) } else { 0 };
    let fArb = if arbeiter > 0 { (l.arbFrei.max(0) as f64 / arbeiter as f64).min(1.0) } else { 1.0 };
    // offene Bauplaetze daheim und laufende Gruendungen (gleiche ConVecs und Baugruppe) verzoegern die Gruendung: der Ertrag
    // dieser Zeit fehlt im Horizont
    let offen = (0..z.anzahlPlaetze.max(0) as usize).filter(|&i| z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT).count();
    let fZeit = (1.0 - (offen as f64 * BAU_VERZUG + laufendeGruendungen(z) as f64 * GRUENDUNG_VERZUG) / p.horizont.max(1.0)).max(0.0);
    let t = welt.Tick();
    let mut v: Vec<Kandidat> = Vec::new();
    for &(id, x, y) in &baken {
        if welt.GetOreType(id) == 1 && !selten_ok { continue; }
        if super::zweitbasis::gesperrt(z.spieler, id, t) { continue; }
        if (0..MAX_ZB).any(|k| { let s = zb(z.spieler, k); s.phase > 0 && (s.x - x).pow(2) + (s.y - y).pow(2) <= 12 * 12 }) { continue; }
        let i = (y * b + x) as usize;
        let de = d_eigen[i];
        if de < 0 || (de as f64) < p.zbMinWeg { continue; }
        // Ertrag wie bisher (zweitbasis::bakenfeld): je Bake im Feld (hoechstens 2) eine gesaettigte Route gegen das, was die
        // Lastwagen von daheim braechten
        let mut ertrag = 0.0; let mut n = 0;
        for &(id2, x2, y2) in &baken {
            if n >= 2 || (x2 - x).abs() > 8 || (y2 - y).abs() > 8 { continue; }
            if welt.GetOreType(id2) == 1 && !selten_ok { continue; }
            let d = d_eigen[(y2 * b + x2) as usize].max(1) as f64;
            let fern = (500.0 * 1000.0 / (300.0 + 60.0 * d) * 2.0).min(1400.0);
            ertrag += (1400.0 - fern).max(0.0) * super::zweitbasis::bakeErtrag(welt, z, id2);
            n += 1;
        }
        let nutzwert = ertrag * p.horizont / 1000.0 * fArb * fZeit;
        v.push(Kandidat { x, y, bake: id, anlass: ANLASS_ERZ, nutzwert, kosten, verlust: 0.0, risiko: 0.0 });
    }
    // Anlaesse Platzmangel, Ausweichen, Front (op2-ki#23): dieselbe Verzoegerung durch offene Bauplaetze und laufende Gruendungen
    for mut k in kandidatenAnlaesse(welt, z, Some(feind)) { k.nutzwert *= fZeit; v.push(k); }
    risikoRechnen(welt, z, &mut v, &d_eigen, &d_feind);
    v
}

/// Risiko je Kandidat: Verlustchance (Bedrohung am Ort, Feindarmee nach der Lage) x (Kosten + Nutzwert) x gpRisiko
fn risikoRechnen(welt: &mut dyn Welt, z: &Zustand, v: &mut [Kandidat], d_eigen: &[i32], d_feind: &[i32]) {
    let p = PAR(z.spieler); let b = z.breite;
    let orte: Vec<(i32, i32)> = v.iter().map(|k| (k.x, k.y)).collect();
    let ort = super::zwecke::bedrohungAn(welt, z, &orte);
    for (k, o) in v.iter_mut().zip(ort) {
        let i = (k.y * b + k.x) as usize;
        k.verlust = verlustChance(o, z.feindArmee as f64, z.eigeneArmee as f64, d_eigen[i], d_feind[i]);
        k.risiko = p.gpRisiko.max(0.0) * k.verlust * (k.kosten + k.nutzwert);
    }
}

/// Einen Kandidaten waehlen (Ok) oder den Grund, warum (noch) nicht (Err). Laeuft fuer den naechsten freien Platz der
/// Zweitbasen (zweitbasis::platzSchritt, Phase 0), hoechstens alle TAKT Ticks.
pub fn planen(welt: &mut dyn Welt, z: &Zustand, l: &Lage) -> Result<Wahl, String> {
    let p = PAR(z.spieler);
    // Voraussetzungen (keine Regeln: ohne sie kann die Basis nicht entstehen bzw. nicht foerdern)
    if l.geb[mapCommonOreSmelter as usize] < 1 || l.geb[mapCommonOreMine as usize] < 1 { return Err("daheim fehlt Mine oder Schmelze".into()); }
    if l.vf == 0 { return Err("noch keine Fahrzeugfabrik (Robo-Miner, Lastwagen)".into()); }
    // ein Befehl der Mission geht vor: solange ein befohlener Aussenposten auf sein Erz wartet, gruendet der Planer nicht
    if let Some(e) = super::zweitbasis::postenWartet(welt, z, l) { return Err(format!("Aussenposten der Mission hat Vorrang ({} Erz vorgemerkt)", e)); }
    let mut v = kandidatenErz(welt, z, l);
    if v.is_empty() { return Err(if anlaesse(z.spieler) { "kein freies Bakenfeld, kein anderer Anlass".into() } else { "kein freies Bakenfeld".into() }); }
    v.sort_by(|a, b| b.jeErz().partial_cmp(&a.jeErz()).unwrap_or(std::cmp::Ordering::Equal));
    let k = v[0];
    let s = schwelle(p.zbNutzen, z.eigeneArmee, z.sollArmee, z.bedrohung);
    let ort = if k.anlass == ANLASS_ERZ { "Bakenfeld" } else if k.anlass == ANLASS_FRONT { "Engstelle, Mitte" } else { "Bauflaeche" };
    let rechnung = format!("{} {},{}: Nutzwert {:.0}, Kosten {:.0}, Verlustchance {:.0} %, Risiko {:.0} -> {:.2} je Erz, Schwelle {:.2} (Armee {}/{}, Bedrohung {})",
        ort, k.x, k.y, k.nutzwert, k.kosten, 100.0 * k.verlust, k.risiko, k.jeErz(), s, z.eigeneArmee, z.sollArmee, z.bedrohung);
    if k.jeErz() < s { return Err(format!("lohnt nicht: {}", rechnung)); }
    // bezahlbar? Lager minus laufende Gruendungen (Kommandozentrale + Schmelze noch nicht stehend)
    let cc = welt.GetOreCost(mapCommandCenter, z.spieler) + if k.anlass == ANLASS_ERZ { welt.GetOreCost(mapCommonOreSmelter, z.spieler) } else { 0 };
    let laufend = laufendeGruendungen(z);
    if l.erz - laufend * cc < cc { return Err(format!("Erz {} reicht nicht (Gruendung {}, {} laufend) -- {}", l.erz, cc, laufend, rechnung)); }
    Ok(Wahl { x: k.x, y: k.y, bake: k.bake, anlass: k.anlass, text: format!("Anlass {}: {}", super::zwecke::ZWECK_NAMEN[k.anlass], rechnung) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verlust_und_schwelle() {
        // ohne Feind in der Naehe und ohne Feindarmee: kein Verlust
        assert_eq!(verlustChance(0.0, 0.0, 500.0, 40, 100), 0.0);
        // Feind nicht erreichbar: nur die Bedrohung am Ort
        assert!((verlustChance(0.3, 1000.0, 0.0, 40, -1) - 0.3).abs() < 1e-9);
        // naeher am Feind -> hoeher
        assert!(verlustChance(0.0, 500.0, 500.0, 80, 20) > verlustChance(0.0, 500.0, 500.0, 20, 80));
        // Soll 0 sperrt nicht (gross_1 Seed 1: Armee 507, Soll 0)
        assert_eq!(schwelle(1.0, 507, 0, 0), 1.0);
        // halbe Armee, keine Bedrohung: 1,5; mit voller Bedrohung 2
        assert!((schwelle(1.0, 50, 100, 0) - 1.5).abs() < 1e-9);
        assert!((schwelle(1.0, 50, 100, 100) - 2.0).abs() < 1e-9);
        let k = Kandidat { nutzwert: 3000.0, kosten: 1000.0, risiko: 500.0, ..Default::default() };
        assert!((k.jeErz() - 2.5).abs() < 1e-9);
    }

    #[test]
    fn anlaesse_nutzwerte() {
        // Platzmangel: ohne Stau oder ohne Flaeche nichts; Dauer STAU_NORM zaehlt halb; Flaeche ueber FLAECHE_VOLL nicht mehr
        assert_eq!(nutzwertPlatz(3000.0, 0, 300), 0.0);
        assert_eq!(nutzwertPlatz(3000.0, 8000, 0), 0.0);
        assert!((nutzwertPlatz(3000.0, STAU_NORM as i32 / 2, 400) - 1500.0).abs() < 1e-6);
        assert!((nutzwertPlatz(3000.0, 20000, 400) - 3000.0).abs() < 1e-6);
        assert!(nutzwertPlatz(3000.0, 20000, 100) < nutzwertPlatz(3000.0, 20000, 200));
        // Zuflucht: nur, wenn der Ort sicherer ist als daheim
        assert_eq!(nutzwertZuflucht(10000.0, 0.3, 0.5, 200), 0.0);
        assert!((nutzwertZuflucht(10000.0, 0.6, 0.1, 200) - 5000.0).abs() < 1e-6);
        // Front: geschuetzter Wert x Bedrohung x Anteil des Passes
        assert!((nutzwertFront(20000.0, 0.5, 0.5) - 5000.0).abs() < 1e-6);
        assert_eq!(nutzwertFront(20000.0, 0.0, 1.0), 0.0);
    }

    #[test]
    fn stau_und_belagerung() {
        zuruecksetzen_gruendung();
        assert!(stau(1, 0).is_none());
        // Belagerung gleitet: erste Messung direkt, dann mit BELAGERUNG_GLAETTUNG
        belagerungMessen(1, 100, 0.8);
        assert!((belagerung(1) - 0.8).abs() < 1e-9);
        belagerungMessen(1, 100 + BELAGERUNG_GLAETTUNG as i32 / 10, 0.0);
        assert!((belagerung(1) - 0.72).abs() < 1e-9);
        // Ortssperre im Raster-Umkreis
        ortSperren(1, 50, 50, 1000);
        assert!(ortGesperrt(1, 53, 52, 500));
        assert!(!ortGesperrt(1, 53, 52, 1000));
        assert!(!ortGesperrt(1, 70, 50, 500));
        zuruecksetzen_gruendung();
        assert_eq!(belagerung(1), 0.0);
    }
}
