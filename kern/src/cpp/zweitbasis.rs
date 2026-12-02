//! Erweiterung der Rust-Fassung (nicht in der C++-KI), zuschaltbar mit PAR.zweitbasis: eine zweite Basis an einem
//! entfernten Bakenfeld -- Kommandozentrale und Schmelze (ueber die BuildingGroup der KI), dann Wachtuerme, Fahrzeugfabrik
//! und auf Wunsch eine Strukturfabrik; die Mine baut ein Robo-Miner, die Erzroute legt erz() an (naechste Mine zur Schmelze).
//! Ob es sich lohnt, entscheidet der Ertrag im Planungshorizont gegen die Kosten -- keine feste Regel.
//! Second base at a distant beacon field, decided by yield over the horizon against cost and risk.
use std::cell::RefCell;

use super::gelaende::Gelaende;
use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Zb {
    /// 0 pruefen, 1 Kommandozentrale und Schmelze aufgezeichnet, 2 Kommandozentrale steht (Tuerme, Fabriken, Mine)
    pub phase: i32,
    pub x: i32,
    pub y: i32,
    pub bake: Id,
    pub seit: i32,
    pub naechste: i32,
    pub tuerme: i32,
    pub fabrik: i32,
    pub struktur: i32,
    pub minerSeit: i32,
    /// Missionsmodus: Aussenposten per Befehl (Groesse 1-3; 0 = automatische Zweitbasis) und seine Baken
    pub groesse: i32,
    pub baken: [Id; 6],
    pub nb: usize,
    /// letzte Meldung "wartet auf Erz" (Tick)
    pub gemeldet: i32,
    /// Groesse 4 (unabhaengige Basis): eigene BuildingGroup und ihre Einheiten (Strukturfabrik, Fahrzeugfabrik, ConVecs,
    /// Earthworker, Robo-Miner), letzter Earthworker-Auftrag
    pub gruppe: Id,
    pub sf: Id,
    pub vf: Id,
    pub cv: [Id; 2],
    pub ew: Id,
    pub ewSeit: i32,
    pub rm: Id,
    pub lkwSeit: i32,
    /// Platz des gerade gebauten Gebaeudes (oben links, -1 = keiner), Index der Zweitbasis, letzter Bausatz-Auftrag
    pub px: i32,
    pub py: i32,
    pub k: usize,
    pub kitSeit: [i32; 2],
    /// eigene Fahrzeuge der Basis, daheim neu gebaut: hoechste Einheitennummer beim Auftrag (0 = keiner offen)
    pub cvWarte: [i32; 2],
    pub ewWarte: i32,
    /// Tuerme in der Basis (zusaetzlich zu denen an den Zugaengen)
    pub innen: i32,
    /// ihre Spinne (Reparatur; Plymouth, PAR spinnen)
    pub spinne: Id,
    /// Erz, auf das ihr naechster Bau wartet (vorgemerkt: Vorrang vor der Hauptbasis), Tick der Meldung
    pub bedarf: i32,
    pub bedarfSeit: i32,
    /// eigene Wache (FightGroup) aus der eigenen Fahrzeugfabrik, letzter Auftrag
    pub wache: Gruppe,
    pub wacheSeit: i32,
    /// Groesse 4: ihr Eintrag in `z.basen` (Basen als Instanzen, 0 = keiner) und der naechste Schritt ihrer Bauliste
    pub nr: usize,
    pub bauNaechste: i32,
    /// befohlene Basis: Auftragsnummer N der Mission (modus::setzePosten, status 200+N; 0 = keine)
    pub auftrag: i32,
    /// Bauweise (op2-ki#9): letzte Entscheidung "selbststaendig lohnt" (0 = noch keine, 1 = beliefert, 2 = selbststaendig)
    pub selbst: i32,
    /// letzter Kraftwerk-Auftrag der selbststaendigen Basis (Tick)
    pub kraftSeit: i32,
    /// Robo-Miner fuer ihre Mine bestellt (Tick des Auftrags/Wunschs, 0 = keiner): der danach neue gehoert ihr
    /// (Zuordnung::bestellt), die Startbasis nimmt ihn nicht fuer eigene Baken (op2-ki#9 Stufe 2)
    pub rmWarte: i32,
    /// Kommandozentrale der stehenden Basis verloren (op2-ki#12): Tick, an dem der Verlust bemerkt wurde (0 = keiner); bleibt
    /// bis die neue Kommandozentrale steht oder die Basis aufgegeben ist
    pub verlust: i32,
    /// Risiko auf dem Weg (op2-ki#25): so oft brach der Wachhund der geteilten Gruppe einen Auftrag dieser Basis ab (der
    /// Bausatz kam nicht an) -- geht in die Rechnung der Bauweise (bauweiseRechnen)
    pub abbrueche: i32,
    /// Strukturfabrik per Konvoi in Etappen (op2-ki#25, lieferSchritt): 0 keiner, 1 Bausatz laden (ConVec 2), 2 Konvoi faehrt,
    /// 3 am Ort bauen; Tick des Beginns
    pub liefer: i32,
    pub lieferSeit: i32,
}

/// Umkreis (Kacheln) einer unabhaengigen Basis: was sie selbst baut und zaehlt
pub const BASIS_UMKREIS: i32 = 30;
/// Ihr Gebiet bis zum Rand (gebietAuto: Zugaenge bis 16 Kacheln hinter der Bebauung): Einheiten darin gehoeren ihr
/// (Zuordnung::gebiet), Mauern darin baut ihre Gruppe (gruppeAm)
pub const GEBIET_UMKREIS: i32 = BASIS_UMKREIS + 16;

/// Die BuildingGroup fuer einen Auftrag bei (x, y): die Gruppe der Basis, in deren Gebiet er liegt (unabhaengige zweite Basis
/// ab Phase 1), sonst die der Startbasis -- gleich welche Basis gerade im Zustand steht. Nur noch fuer Auftraege, die eine Basis
/// fuer eine andere aufzeichnet (Mauern an den Zugaengen aller Basen, mauer.rs) und die Gruendung; sonst baut jede Basis
/// mit ihrer eigenen Gruppe (z.bau).
/// Die automatische Zweitbasis mit eigener Gruppe (zweitGruppe, op2-ki#15 Teil 5) bekommt die Auftraege, die naeher an ihr als
/// an der Startbasis liegen (Umkreis BASIS_UMKREIS, wie Zuordnung::naechsteZweit); mit geteilter Gruppe ist es ohnehin die der
/// Startbasis.
pub fn gruppeAm(z: &Zustand, x: i32, y: i32) -> Id {
    for k in 0..MAX_ZB {
        let s = zb(z.spieler, k);
        let r = GEBIET_UMKREIS;
        // beliefert (op2-ki#9 Stufe 4, keine eigene Gruppe): die Gruppe der Startbasis baut fuer sie (unten)
        if s.groesse == 4 && s.gruppe != 0 && s.phase >= 1 && (x - s.x).pow(2) + (y - s.y).pow(2) <= r * r {
            let g = if s.nr > 0 { basisGruppe(z, s.nr) } else { s.gruppe };
            if g != 0 { return g; }
        }
    }
    let a0 = basisNr(z);
    let (sx, sy) = if a0 == 0 { (z.bx, z.by) } else { (z.basen[a0].bx, z.basen[a0].by) };
    let d0 = (x - sx).pow(2) + (y - sy).pow(2);
    let mut best: Option<(i32, Id)> = None;
    for k in 0..MAX_ZB {
        let s = zb(z.spieler, k);
        if s.groesse != 0 || s.gruppe == 0 || s.nr == 0 || s.nr >= MAX_BASEN { continue; }
        let d = (x - s.x).pow(2) + (y - s.y).pow(2);
        if d > BASIS_UMKREIS * BASIS_UMKREIS || d >= d0 || best.is_some_and(|(b, _)| b <= d) { continue; }
        let g = basisGruppe(z, s.nr);
        if g != 0 { best = Some((d, g)); }
    }
    best.map(|(_, g)| g).unwrap_or_else(|| basisGruppe(z, 0))
}

/// Zuordnung Einheit -> Basis (Basen als Instanzen, Schritt 6.3, DOKU/basis-instanz.md): Basis 0 ist die Startbasis,
/// die unabhaengige zweite Basis k (Missionsmodus, Aussenposten Groesse 4) hat ihren Eintrag `nr` in `z.basen`. Eine Momentaufnahme der Zweitbasen
/// eines Spielers; daraus lesen die Sicht einer Basis (basiswelt.rs, `Sicht::Basis`) und die spielerweiten Bereiche
/// (Lage, Personal, Kampf), wem eine Einheit gehoert. Automatische Zweitbasen (Groesse 0) laufen noch ueber die Bereiche
/// der Startbasis und gehoeren ihr (bis 6.4).
#[derive(Clone, Copy, Debug, Default)]
pub struct Zuordnung {
    pub spieler: i32,
    /// Versatz Engine -> Editor-Kacheln (wie edX/edY)
    ux: i32,
    uy: i32,
    /// Mitte der Startbasis (Editor-Kacheln)
    sx: i32,
    sy: i32,
    posten: [Option<Posten>; MAX_ZB],
}

/// Hoechstens so viele Lastwagen je Zweitbasis in der Zuordnung (ihre Erz- und Seltenerz-Routen)
const ZWEIT_LKW: usize = 24;

#[derive(Clone, Copy, Debug, Default)]
struct Posten {
    x: i32,
    y: i32,
    /// ab dem Konvoi (Phase 2): was im Umkreis steht, gehoert ihr
    gebiet: bool,
    /// eigene Einheiten: Strukturfabrik, Fahrzeugfabrik, Earthworker, Robo-Miner, Spinne, zwei ConVecs
    eigene: [Id; 7],
    /// bestellt, noch nicht zugeordnet: Auftrag offen fuer ConVec 1/2, Earthworker (neu ist, was nicht im Bestand beim
    /// Auftrag war, `bestandNeu`)
    cvWarte: [bool; 2],
    ewWarte: bool,
    /// Robo-Miner bestellt (automatische Zweitbasis, Zb::rmWarte)
    rmWarte: bool,
    k: usize,
    /// ihr Eintrag in z.basen
    nr: usize,
    /// automatische Zweitbasis (BASIS_ZWEIT, PAR zbInstanz): ihr gehoeren die Gebaeude, die naeher an ihr als an der Startbasis
    /// stehen (BASIS_UMKREIS), und die Lastwagen ihrer Routen (`lkw`, mitLkw); alle anderen Fahrzeuge bleiben bei der Startbasis
    zweit: bool,
    lkw: [Id; ZWEIT_LKW],
    /// Aussenposten der Mission beliefert (op2-ki#9 Stufe 4, keine eigene Gruppe): ConVecs und Earthworker in ihrem Gebiet
    /// gehoeren der Startbasis (deren Gruppe baut fuer sie), ausser ihren eigenen
    geteilt: bool,
}

impl Zuordnung {
    /// Momentaufnahme fuer den Spieler von `z`
    pub fn von(z: &Zustand) -> Zuordnung {
        let a0 = basisNr(z);
        let (sx, sy) = if a0 == 0 { (z.bx, z.by) } else { (z.basen[a0].bx, z.basen[a0].by) };
        let mut a = Zuordnung { spieler: z.spieler, ux: z.ux, uy: z.uy, sx, sy, ..Zuordnung::default() };
        for k in 0..MAX_ZB {
            let s = zb(z.spieler, k);
            if s.nr == 0 || s.nr >= MAX_BASEN { continue; }
            if s.groesse == 0 {
                let b = &z.basen[s.nr];
                if s.phase >= 1 && b.art == BASIS_ZWEIT && b.gruendung == 1 {
                    // mit eigener Gruppe (zweitGruppe): ihre Strukturfabrik, ihr ConVec und Earthworker, auch bestellte
                    let eg = s.gruppe != 0;
                    a.posten[k] = Some(Posten { x: s.x, y: s.y, k, nr: s.nr, zweit: true,
                        // dazu der Robo-Miner, den sie an ihre Bake geschickt hat (sonst lenkte die Startbasis ihn auf eine eigene
                        // Mine um, op2-ki#9 gross_2 Seed 2)
                        // ConVec 2: der Konvoi mit dem Bausatz ihrer Strukturfabrik (op2-ki#25, lieferSchritt)
                        eigene: if eg { [s.sf, 0, s.ew, s.rm, 0, s.cv[0], s.cv[1]] } else { [0, 0, 0, s.rm, 0, 0, s.cv[1]] },
                        cvWarte: [eg && s.cv[0] == 0 && s.cvWarte[0] > 0, s.liefer > 0 && s.cv[1] == 0 && s.cvWarte[1] > 0],
                        ewWarte: eg && s.ew == 0 && s.ewWarte > 0,
                        rmWarte: s.rmWarte > 0,
                        ..Posten::default() });
                }
                continue;
            }
            if s.groesse != 4 { continue; }
            a.posten[k] = Some(Posten {
                x: s.x, y: s.y, gebiet: s.phase >= 2,
                eigene: [s.sf, s.vf, s.ew, s.rm, s.spinne, s.cv[0], s.cv[1]],
                cvWarte: [0, 1].map(|j| s.cv[j] == 0 && s.cvWarte[j] > 0),
                ewWarte: s.ew == 0 && s.ewWarte > 0,
                geteilt: s.gruppe == 0,
                k, nr: s.nr, ..Posten::default()
            });
        }
        a
    }
    /// Dazu die Lastwagen der Routen jeder automatischen Zweitbasis (ihre Erz- und Seltenerz-Gruppen)
    pub fn mitLkw(mut self, welt: &dyn Welt, z: &Zustand) -> Zuordnung {
        let a0 = basisNr(z);
        for p in self.posten.iter_mut().flatten() {
            if !p.zweit { continue; }
            let (mi, mg, si, sg) = if p.nr == a0 { (z.minenId, z.minenGruppe, z.seltenMineId, z.seltenGruppe) }
                else { let b = &z.basen[p.nr]; (b.minenId, b.minenGruppe, b.seltenMineId, b.seltenGruppe) };
            let mut n = 0;
            let gruppen: Vec<Gruppe> = (0..4).filter(|&i| mi[i] != 0).map(|i| mg[i]).chain((0..2).filter(|&i| si[i] != 0).map(|i| sg[i])).collect();
            for g in gruppen { for u in welt.GroupEnumerator(g) { if n < ZWEIT_LKW && u != 0 && !p.lkw[..n].contains(&u) { p.lkw[n] = u; n += 1; } } }
        }
        self
    }
    fn alle(&self) -> impl Iterator<Item = (usize, &Posten)> { self.posten.iter().enumerate().filter_map(|(k, p)| p.as_ref().map(|p| (k, p))) }
    /// Zweitbasis, der die Einheit ausdruecklich gehoert (ihre eigenen Einheiten; bei der automatischen Zweitbasis die
    /// Lastwagen ihrer Routen)
    pub fn eigen(&self, u: Id) -> Option<usize> {
        if u == 0 { return None; }
        self.alle().find(|(_, p)| p.eigene.contains(&u) || (p.zweit && p.lkw.contains(&u))).map(|(k, _)| k)
    }
    /// Zweitbasis, fuer die die Einheit (Typ `ty`) bestellt ist, aber noch nicht zugeordnet
    pub fn bestellt(&self, ty: i32, u: Id) -> Option<usize> {
        let sp = self.spieler;
        self.alle().find(|(_, p)| (ty == mapConVec && (0..2).any(|j| p.cvWarte[j] && bestandNeu(sp, p.k, j, u)))
            || (ty == mapEarthworker && p.ewWarte && bestandNeu(sp, p.k, 2, u))
            || (ty == mapRoboMiner && p.rmWarte && bestandNeu(sp, p.k, 3, u))).map(|(k, _)| k)
    }
    /// Zweitbasis, in deren Gebiet (GEBIET_UMKREIS) die Editor-Kachel liegt (Aussenposten ab dem Konvoi)
    pub fn gebiet(&self, x: i32, y: i32) -> Option<usize> {
        self.alle().find(|(_, p)| p.gebiet && (x - p.x).pow(2) + (y - p.y).pow(2) <= GEBIET_UMKREIS * GEBIET_UMKREIS).map(|(k, _)| k)
    }
    /// Automatische Zweitbasis, der ein Gebaeude an der Editor-Kachel gehoert: die naechste im Umkreis BASIS_UMKREIS, wenn sie
    /// naeher liegt als die Startbasis
    pub fn naechsteZweit(&self, x: i32, y: i32) -> Option<usize> {
        let d0 = (x - self.sx).pow(2) + (y - self.sy).pow(2);
        self.alle().filter(|(_, p)| p.zweit).map(|(k, p)| (k, (x - p.x).pow(2) + (y - p.y).pow(2)))
            .filter(|&(_, d)| d <= BASIS_UMKREIS * BASIS_UMKREIS && d < d0).min_by_key(|&(_, d)| d).map(|(k, _)| k)
    }
    /// Die Basis der Einheit (Eintrag in z.basen): 0 = Startbasis, sonst die zweite Basis, der sie gehoert (eigene, bestellte,
    /// dann die in ihrem Gebiet; Gebaeude der automatischen Zweitbasis nach der naechsten Mitte)
    pub fn basisVon(&self, welt: &dyn Welt, u: Id) -> usize {
        if self.posten.iter().all(|p| p.is_none()) { return 0; }
        let k = self.eigen(u).or_else(|| self.bestellt(welt.GetType(u), u)).or_else(|| {
            let lo = welt.Location(u);
            let (x, y) = (lo.x - self.ux, lo.y - self.uy);
            let ty = welt.GetType(u);
            let bauer = ty == mapConVec || ty == mapEarthworker;
            self.gebiet(x, y).filter(|&k| !(bauer && self.posten[k].map_or(false, |p| p.geteilt))).or_else(|| if welt.IsBuilding(u) { self.naechsteZweit(x, y) } else { None })
        });
        k.and_then(|k| self.posten[k].map(|p| p.nr)).unwrap_or(0)
    }
}

/// Gehoert die Einheit nicht der Startbasis (Zuordnung::basisVon)? Fuer die spielerweiten Bereiche, die alle Einheiten sehen
/// (Lage, Personal, Kampf): die Fabriken einer zweiten Basis bauen nur fuer sie, ihre Gebaeude legt die Rangliste nicht still,
/// ihre Wache nimmt die Kampffuehrung nicht als Streuner auf. Die Bereiche je Basis brauchen das nicht: sie sehen nur ihre
/// Einheiten (basiswelt.rs). Bestellte ConVecs/Earthworker nimmt keine andere Gruppe auf -- Einheiten aus einer Gruppe zu
/// holen liess das Original abstuerzen (0x42A13F im Gruppenbefehl).
/// Die automatische Zweitbasis (BASIS_ZWEIT) zaehlt hier nicht: ihre Fahrzeugfabrik baut wie bisher fuer alle (Lage, Fabrikgruppe),
/// ihre Gebaeude stehen in derselben Rangliste wie die der Startbasis.
pub fn nichtStart(welt: &dyn Welt, z: &Zustand, u: Id) -> bool {
    let k = Zuordnung::von(z).basisVon(welt, u);
    k != 0 && z.basen[k.min(MAX_BASEN - 1)].art == BASIS_POSTEN
}

/// Baut die automatische Zweitbasis `zweit` (Platz + 1, Basis.zweit) mit eigener BuildingGroup (zweitGruppe)?
pub fn eigeneGruppe(sp: i32, zweit: i32) -> bool {
    zweit > 0 && (zweit as usize) <= MAX_ZB && { let s = zb(sp, (zweit - 1) as usize); s.groesse == 0 && s.gruppe != 0 }
}

/// Gehoert die Einheit einer unabhaengigen Basis? Dann nimmt die Hauptbasis sie nicht in ihre Gruppe und nutzt sie nicht.
pub fn gehoertBasis(z: &Zustand, u: Id) -> bool {
    Zuordnung::von(z).eigen(u).is_some()
}

/// Hoechstzahl Zweitbasen je Spieler: MAX_BASEN ohne die Startbasis (Gruendungsplaner, PAR gpAnzahl wird darauf begrenzt)
pub const MAX_ZB: usize = 7;
/// Ohne Gruendungsplaner (PAR gruendung = 0) wie bisher hoechstens 4 (PAR zbAnzahl wird darauf begrenzt)
pub const MAX_ZB_ALT: usize = 4;

thread_local! {
    pub static ZB: RefCell<[[Zb; MAX_ZB]; 8]> = RefCell::new([[Zb::default(); MAX_ZB]; 8]);
    /// Bakenfelder ohne Platz fuer die Kommandozentrale: (Bake, gesperrt bis Tick) je Spieler
    static SPERRE: RefCell<[Vec<(Id, i32)>; 8]> = RefCell::new(Default::default());
    /// Fahrzeuge des Spielers beim Auftrag fuer ConVec 1, ConVec 2, Earthworker, Robo-Miner einer Zweitbasis (je Spieler und Platz)
    static BESTAND: RefCell<[[[Vec<Id>; 4]; MAX_ZB]; 8]> = RefCell::new(Default::default());
    /// Aufgegebene Basen (op2-ki#12): Mitte je Spieler -- ihre Gebaeude sind stillgelegt und werden nicht wieder eingeschaltet,
    /// bis wieder eine eigene Kommandozentrale in ihrem Gebiet steht
    static AUFGEGEBEN: RefCell<[Vec<(i32, i32)>; 8]> = RefCell::new(Default::default());
}
pub fn zuruecksetzen_zweitbasis() { super::gruendung::zuruecksetzen_gruendung(); ZB.with(|z| *z.borrow_mut() = [[Zb::default(); MAX_ZB]; 8]); SPERRE.with(|s| *s.borrow_mut() = Default::default()); BESTAND.with(|b| *b.borrow_mut() = Default::default()); KONVOI.with(|k| *k.borrow_mut() = Default::default()); AUFGEGEBEN.with(|a| *a.borrow_mut() = Default::default()); SELTEN_BEFEHL.with(|b| *b.borrow_mut() = [(0, 0); 8]); }

/// Bestand beim Auftrag merken (j: 0/1 ConVec, 2 Earthworker). Neu bestellt ist, was danach auftaucht -- nicht "hoehere
/// Einheitennummer": die Sim vergibt freie Nummern neu (cm03 mit Testposten: der bestellte ConVec bekam Nummer 18, die
/// Hauptbasis nahm ihn, der Aussenposten bestellte 300 000 Ticks lang neue).
fn bestandMerken(welt: &mut dyn Welt, sp: i32, k: usize, j: usize) {
    // alle Fahrzeuge des Spielers, auch wenn eine Basis mit ihrer Sicht bestellt (zweitGruppe)
    let v = super::basiswelt::ohneSicht(|| welt.PlayerVehicleEnum(sp));
    BESTAND.with(|b| b.borrow_mut()[(sp & 7) as usize][k][j] = v);
}
/// Gab es die Einheit beim Auftrag j der Zweitbasis k noch nicht?
fn bestandNeu(sp: i32, k: usize, j: usize, u: Id) -> bool { BESTAND.with(|b| !b.borrow()[(sp & 7) as usize][k][j].contains(&u)) }
pub fn zb(sp: i32, k: usize) -> Zb { ZB.with(|z| z.borrow()[(sp & 7) as usize][k]) }
fn setze(sp: i32, k: usize, v: Zb) { ZB.with(|z| z.borrow_mut()[(sp & 7) as usize][k] = v); }

/// Gehoert der ConVec zum Konvoi der Strukturfabrik einer Basis (op2-ki#25, lieferSchritt) -- als ihr ConVec 2 oder dafuer
/// bestellt (neu seit dem Auftrag)? Dann nimmt ihn keine BuildingGroup auf.
pub fn liefertKonvoi(sp: i32, u: Id) -> bool {
    if u == 0 { return false; }
    ZB.with(|z| z.borrow()[(sp & 7) as usize].iter().any(|s| s.liefer > 0 && (s.cv[1] == u || (s.cv[1] == 0 && s.cvWarte[1] > 0 && bestandNeu(sp, s.k.min(MAX_ZB - 1), 1, u)))))
}

/// Der Wachhund der geteilten Gruppe hat einen Auftrag der Basis `nr` (Eintrag in z.basen) abgebrochen (bau::bauGruppe):
/// mitzaehlen als Risiko auf dem Weg (op2-ki#25)
pub fn abbruchMerken(sp: i32, nr: usize) {
    if nr == 0 { return; }
    ZB.with(|z| { for s in z.borrow_mut()[(sp & 7) as usize].iter_mut() { if s.nr == nr && s.phase >= 1 { s.abbrueche += 1; } } });
}

/// Gebaeude ueber die BuildingGroup an der Zweitbasis aufzeichnen: Platz mit den Regeln von platzWaehlen, aber um (sx, sy).
fn aufzeichnenBei(welt: &mut dyn Welt, z: &mut Zustand, typ: i32, sx: i32, sy: i32, warum: &str) -> bool {
    aufzeichnenIm(welt, z, typ, sx, sy, warum, None)
}

/// Wie aufzeichnenBei, aber nur ein Platz hoechstens `umkreis` Kacheln von (sx, sy): sonst wird er gesperrt und nichts
/// aufgezeichnet (die Zweitbasis bekam ihre Schmelze sonst an einem Stutzen daheim, mp4_05 Seed 1)
fn aufzeichnenIm(welt: &mut dyn Welt, z: &mut Zustand, typ: i32, sx: i32, sy: i32, warum: &str, umkreis: Option<i32>) -> bool {
    let (bx, by) = (z.bx, z.by);
    z.bx = sx; z.by = sy;
    let i = platzWaehlen(welt, z, typ);
    z.bx = bx; z.by = by;
    if i < 0 { return false; }
    let iu = i as usize;
    let g = grundflaeche(welt, typ);
    let (px0, py0) = (z.plaetze[iu].x0 as i32, z.plaetze[iu].y0 as i32);
    if let Some(r) = umkreis {
        let (cx, cy) = (px0 + g.w / 2, py0 + g.h / 2);
        if (cx - sx).pow(2) + (cy - sy).pow(2) > r * r {
            z.plaetze[iu].zustand = P_GESPERRT;
            melde(welt, z, "warte", typ, cx, cy, &format!("Zweitbasis: Platz {},{} liegt nicht an ihr (Mitte {},{}) -- nicht aufgezeichnet", cx, cy, sx, sy));
            return false;
        }
    }
    let ort = engine(welt, z, px0 + g.w / 2, py0 + g.h / 2);
    welt.RecordBuilding(gruppeAm(z, px0, py0), ort, typ, mapNone);
    let t = welt.Tick();
    { let p = &mut z.plaetze[iu]; p.zustand = P_FAHRT; p.seit = t; p.convec = 0; }
    melde(welt, z, "bau", typ, px0, py0, &format!("Zweitbasis: {} (Platz {}x{}, Mitte {},{})", warum, g.w, g.h, px0 + g.w / 2, py0 + g.h / 2));
    true
}

/// Gebaeude einer Basis (Aussenposten der Mission, automatische Zweitbasis) in ihren Plaetzen: wie aufzeichnenBei, aber ohne
/// den Bebauungsplan der Startbasis -- grosse Gebaeude (Schmelze, Fahrzeugfabrik) nahm platzWaehlen sonst aus dem Plan daheim
/// (ml4_05: Schmelze des Postens bei 34,120 statt am Posten; mp4_05 Seed 1). Nur im Umkreis BASIS_UMKREIS (op2-ki#9 Stufe 4):
/// ein Platz weiter weg zaehlte nicht als offen (nahOffen), die Bauliste zeichnete alle 400 Ticks neu auf (cm03 beliefert:
/// Fahrzeugfabrik 106-mal, zuletzt bei der Startbasis)
fn basisBei(welt: &mut dyn Welt, z: &mut Zustand, typ: i32, sx: i32, sy: i32, warum: &str) -> bool {
    super::planung::ohnePlan(true);
    let ok = aufzeichnenIm(welt, z, typ, sx, sy, warum, Some(BASIS_UMKREIS));
    super::planung::ohnePlan(false);
    ok
}
fn postenBei(welt: &mut dyn Welt, z: &mut Zustand, typ: i32, sx: i32, sy: i32, warum: &str) -> bool { basisBei(welt, z, typ, sx, sy, warum) }
fn zweitBei(welt: &mut dyn Welt, z: &mut Zustand, typ: i32, sx: i32, sy: i32, warum: &str) -> bool { basisBei(welt, z, typ, sx, sy, warum) }

/// Wachturm der Zweitbasis: zum Feind hin, 4-7 Kacheln vor der Mitte, Linie quer, freies Schussfeld.
fn turmBei(welt: &mut dyn Welt, z: &mut Zustand, sx: i32, sy: i32) -> bool {
    let mut hin = [Rechteck::default(); 160];
    let nh = hindernisse(welt, z, &mut hin, 160);
    let (mut ux, mut uy) = (0.0f64, 0.0f64);
    feindRichtung(welt, z, sx, sy, &mut ux, &mut uy);
    const VERSATZ: [i32; 7] = [0, 1, -1, 2, -2, 3, -3];
    for r in 4..=7 {
        for v in VERSATZ {
            let x = (sx as f64 + ux * r as f64 - uy * v as f64 * 2.0 + 0.5) as i32;
            let y = (sy as f64 + uy * r as f64 + ux * v as f64 * 2.0 + 0.5) as i32;
            let mut g: &'static str = "";
            if !platzFrei(welt, z, x, y, 1, 1, &hin, nh, &mut g) || !schussfeldFrei(welt, z, &hin, nh, x, y, ux, uy) { continue; }
            let i = platzEintrag(welt, z, mapGuardPost, x, y);
            if i < 0 { return false; }
            let ort = engine(welt, z, x, y);
            let waffe = eigeneWaffe(welt, z);
            welt.RecordBuilding(gruppeAm(z, x, y), ort, mapGuardPost, waffe);
            // Missionsmodus: keine Mauerstuecke an jedem Turm -- die Mauern kommen an die Zugaenge (mauer.rs)
            if !super::modus::vh(z).mauernAnZugaengen { mauerNeben(welt, z, x, y); }
            let t = welt.Tick();
            { let p = &mut z.plaetze[i as usize]; p.zustand = P_FAHRT; p.seit = t; p.convec = 0; }
            melde(welt, z, "bau", mapGuardPost, x, y, "Zweitbasis: Wachturm zum Feind hin");
            return true;
        }
    }
    false
}

/// Ertrag einer Bake gegen eine volle 3-Balken-Erzbake (nach Balken, Seltenerz doppelt)
pub fn bakeErtrag(welt: &mut dyn Welt, z: &Zustand, b: Id) -> f64 {
    let mut bb = b;
    let balken = bakenBalken(welt, z, &mut bb, None);      // 1..3 (unvermessen: 2)
    let f = match balken { 3 => 1.0, 2 => 0.8, _ => 0.6 };
    if welt.GetOreType(b) == 1 { 2.0 * f } else { f }
}

/// Ist die Bake fuer eine Gruendung gesperrt (kein Platz fuer die Kommandozentrale, 20000 Ticks)?
pub fn gesperrt(sp: i32, bake: Id, t: i32) -> bool { SPERRE.with(|s| s.borrow()[(sp & 7) as usize].iter().any(|&(bk, bis)| bk == bake && bis > t)) }

/// Bestes Bakenfeld fuer eine Zweitbasis: (Nutzen, x, y, Bake). Nutzen = Mehrertrag im Horizont / Kosten.
fn bakenfeld(welt: &mut dyn Welt, z: &Zustand, l: &Lage) -> Option<(f64, i32, i32, Id)> {
    let p = PAR(z.spieler);
    let feind = super::erweiterung::feindBasis(welt, z)?;
    let (b, h) = (z.breite, z.hoehe);
    let mut zellen = vec![0i32; (b * h) as usize];
    for y in 0..h { for x in 0..b { let lo = engine(welt, z, x, y); zellen[(y * b + x) as usize] = welt.GetCellType(lo); } }
    let g = Gelaende::neu(&zellen, b, h, (z.bx, z.by), feind, 0.4, 1, 0, 0);
    // Baken: ueber alle Einheitennummern wie bakeSuchen
    let bis = welt.hoechsteEinheit();
    let mut baken: Vec<(Id, i32, i32)> = Vec::new();
    for id in 1..=bis.max(0) {
        if !welt.IsLive(id) || welt.GetType(id) != mapMiningBeacon { continue; }
        let lo = welt.Location(id);
        if mineAuf(welt, lo) { continue; }
        baken.push((id, edX(welt, z, lo), edY(welt, z, lo)));
    }
    for &(gx, gy) in &[(z.bx, z.by)] { let _ = (gx, gy); }
    let selten_ok = hatTech(welt, z, TECH_SELTENERZ);
    let kosten = welt.GetOreCost(mapCommandCenter, z.spieler) + welt.GetOreCost(mapCommonOreSmelter, z.spieler)
        + (p.zbTuerme as i32) * (welt.GetOreCost(mapGuardPost, z.spieler) + 450)
        + if p.zbFabrik > 0.0 { welt.GetOreCost(mapVehicleFactory, z.spieler) } else { 0 }
        + if p.zbStruktur > 0.0 { welt.GetOreCost(mapStructureFactory, z.spieler) } else { 0 }
        + 2 * welt.GetOreCost(mapCargoTruck, z.spieler) + welt.GetOreCost(mapRoboMiner, z.spieler);
    let mut best: Option<(f64, i32, i32, Id)> = None;
    for &(id, x, y) in &baken {
        if welt.GetOreType(id) == 1 && !selten_ok { continue; }
        let t = welt.Tick();
        if SPERRE.with(|sp| sp.borrow()[(z.spieler & 7) as usize].iter().any(|&(bk, bis)| bk == id && bis > t)) { continue; }
        // Feld einer bestehenden Zweitbasis: tabu
        if (0..MAX_ZB).any(|k| { let s = zb(z.spieler, k); s.phase > 0 && (s.x - x).pow(2) + (s.y - y).pow(2) <= 12 * 12 }) { continue; }
        let i = (y * b + x) as usize;
        let (de, df) = (g.d_eigen[i], g.d_feind[i]);
        if de < 0 || (de as f64) < p.zbMinWeg { continue; }
        if df >= 0 && (df as f64) < p.zbFeindAbstand * de as f64 { continue; }
        // Ertrag: eine gesaettigte Route (1400 je 1000 Ticks) je Bake im Feld (hoechstens 2), gewichtet nach Balken/Erzart,
        // gegen das, was dieselbe Bake von der Hauptbasis aus braechte (lange Lastwagenfahrt, lastwagenFuerAbstand).
        let mut ertrag = 0.0; let mut n = 0;
        for &(id2, x2, y2) in &baken {
            if n >= 2 || (x2 - x).abs() > 8 || (y2 - y).abs() > 8 { continue; }
            if welt.GetOreType(id2) == 1 && !selten_ok { continue; }
            let d = g.d_eigen[(y2 * b + x2) as usize].max(1) as f64;
            let jeLkwFern = 500.0 * 1000.0 / (300.0 + 60.0 * d);
            let fern = (jeLkwFern * 2.0).min(1400.0);            // zwei Lastwagen von daheim
            ertrag += (1400.0 - fern).max(0.0) * bakeErtrag(welt, z, id2);
            n += 1;
        }
        let nutzen = ertrag * p.horizont / 1000.0 / kosten.max(1) as f64;
        if best.is_none_or(|bb| nutzen > bb.0) { best = Some((nutzen, x, y, id)); }
    }
    let _ = l;
    best
}

/// Ein Schritt der Zweitbasen (aus ki::schritt, nach der Bau-Wahl): laufende weiterfuehren, eine neue beginnen, solange
/// weniger als zbAnzahl stehen und die Lage es erlaubt.
pub fn schritt(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
    let p = PAR(z.spieler);
    // Missionsmodus (Nutzer 2026-11-22): die zweite Basis kommt per Trigger an einen vorgegebenen Ort; die automatische
    // Zweitbasis ist dort aus
    if let Some(po) = super::modus::postenNehmen(welt, z) { postenBeginnen(welt, z, &po); }
    // Gruendungsplaner (op2-ki#7): auch im Missionsmodus (ein Befehl geht vor, gruendung=0 oder zweitbasis=0 schaltet ab);
    // keine feste Zahl, gpAnzahl ist nur Obergrenze fuer Tests
    let planer = p.gruendung >= 0.5;
    let auto = p.zweitbasis > 0.0 && (planer || !super::modus::vh(z).postenNurAufBefehl);
    let anzahl = if planer { (p.gpAnzahl.max(0.0) as usize).min(MAX_ZB) } else { (p.zbAnzahl.max(0.0) as usize).min(MAX_ZB_ALT) };
    let aktiv = (0..MAX_ZB).filter(|&k| zb(z.spieler, k).phase > 0 || zb(z.spieler, k).groesse > 0).count();
    for k in 0..MAX_ZB {
        let s = zb(z.spieler, k);
        if s.phase > 0 || s.groesse > 0 { platzSchritt(welt, z, l, k); }
    }
    if auto && aktiv < anzahl {
        if let Some(k) = (0..MAX_ZB).find(|&k| zb(z.spieler, k).phase == 0 && zb(z.spieler, k).groesse == 0) {
            // Ereignis-Takt des Planers (op2-ki#7 Stufe 4): Basis verloren, Bakenfeld frei geworden -> gleich pruefen statt nach TAKT
            if planer {
                if let Some(e) = super::gruendung::ereignis(welt, z) {
                    let mut s = zb(z.spieler, k);
                    if s.naechste > welt.Tick() {
                        s.naechste = welt.Tick(); setze(z.spieler, k, s);
                        melde(welt, z, "zweitbasis", mapCommandCenter, z.bx, z.by, &format!("Gruendungsplaner: {} -- gleich pruefen", e));
                    }
                }
            }
            platzSchritt(welt, z, l, k);
        }
    }
}

/// Steht die Basis auf Platz s (Kommandozentrale fertig im Umkreis)?
fn ccSteht(welt: &mut dyn Welt, z: &Zustand, s: &Zb) -> bool { nahFertig(welt, z, s, mapCommandCenter).is_some() }

/// Rueckmeldung zur befohlenen Basis N (status 200+N, op2-ki#7 Stufe 4): 0 kein solcher Befehl, 1 unterwegs (angenommen,
/// Gruendung laeuft), 2 steht (unabhaengige Basis: selbststaendig, Kommandozentrale steht; kleiner Aussenposten:
/// Kommandozentrale steht), 3 verloren (stand schon, Kommandozentrale zerstoert), 4 verworfen (kein Platz frei)
pub fn befohleneBasis(welt: &mut dyn Welt, z: &Zustand, n: i32) -> i32 {
    if n <= 0 { return 0; }
    if let Some(st) = super::modus::postenStand(z, n) { return st; }
    let Some(s) = (0..MAX_ZB).map(|k| zb(z.spieler, k)).find(|s| s.groesse > 0 && s.auftrag == n) else { return 0 };
    let fertig = if s.groesse == 4 { 5 } else { 2 };
    if s.phase < fertig { 1 } else if ccSteht(welt, z, &s) { 2 } else { 3 }
}

/// Befohlene unabhaengige Basen, die stehen (status 10: selbststaendig und Kommandozentrale steht)
pub fn befohleneStehen(welt: &mut dyn Welt, z: &Zustand) -> i32 {
    (0..MAX_ZB).map(|k| zb(z.spieler, k)).filter(|s| s.groesse == 4 && s.phase >= 5).filter(|s| ccSteht(welt, z, s)).count() as i32
}

/// Zahl der stehenden Basen mit Startbasis (status 11): fertige Kommandozentralen, naeher als BASIS_UMKREIS beieinander zaehlen
/// als eine Basis
pub fn basenZahl(welt: &mut dyn Welt, z: &Zustand) -> i32 {
    let mut orte: Vec<(i32, i32)> = Vec::new();
    for u in welt.PlayerBuildingEnum(z.spieler, mapCommandCenter) {
        if !welt.IsLive(u) || welt.GetCurAction(u) == moObjWait { continue; }
        let lo = welt.Location(u); let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
        if !orte.iter().any(|&(a, b)| (a - x).pow(2) + (b - y).pow(2) <= BASIS_UMKREIS * BASIS_UMKREIS) { orte.push((x, y)); }
    }
    orte.len() as i32
}

/// Aussenposten-Auftrag der Mission beginnen: Kommandozentrale und Schmelze am Ort aufzeichnen, Baken zuordnen (vorgegebene:
/// die Bake hoechstens 3 Kacheln vom Punkt; keine vorgegeben: alle im Umkreis von 8 Kacheln)
fn postenBeginnen(welt: &mut dyn Welt, z: &mut Zustand, po: &super::modus::Posten) {
    let Some(k) = (0..MAX_ZB).find(|&k| zb(z.spieler, k).phase == 0 && zb(z.spieler, k).groesse == 0) else {
        super::modus::postenVerworfen(z, po.auftrag);
        melde(welt, z, "zweitbasis", mapCommandCenter, po.x, po.y, "Aussenposten: alle Plaetze belegt -- Auftrag verworfen"); return;
    };
    let mut baken = [0 as Id; 6]; let mut nb = 0usize;
    let bis = hoechsteEinheit(welt);
    let mut alle: Vec<(Id, i32, i32)> = Vec::new();
    for id in 1..=bis {
        let u: Id = id;
        if !welt.IsLive(u) || welt.GetType(u) != mapMiningBeacon { continue; }
        let lo = welt.Location(u); alle.push((u, edX(welt, z, lo), edY(welt, z, lo)));
    }
    if po.baken.is_empty() {
        for &(u, x, y) in alle.iter() { if nb < 6 && (x - po.x).pow(2) + (y - po.y).pow(2) <= 64 { baken[nb] = u; nb += 1; } }
    } else {
        for &(bx, by) in po.baken.iter() {
            if let Some(&(u, _, _)) = alle.iter().filter(|b| (b.1 - bx).abs() <= 3 && (b.2 - by).abs() <= 3).min_by_key(|b| (b.1 - bx).pow(2) + (b.2 - by).pow(2)) {
                if nb < 6 { baken[nb] = u; nb += 1; }
            } else { melde(welt, z, "zweitbasis", mapMiningBeacon, bx, by, "Aussenposten: keine Bake an diesem Punkt"); }
        }
    }
    // Phase 0 mit Groesse: der Platz ist dem Auftrag reserviert; aufgezeichnet wird, sobald das Erz fuer Kommandozentrale und
    // Schmelze da ist (sonst entsteht der Bausatz nicht, und der Wachhund bricht den Auftrag nach bauAbbruch ab)
    let t = welt.Tick();
    let mut s = Zb { phase: 0, x: po.x, y: po.y, bake: baken[0], seit: t, naechste: t, groesse: po.groesse, baken, nb, k, px: -1, py: -1, auftrag: po.auftrag, ..Zb::default() };
    // Groesse 4: eine Basis wie jede andere (Basen als Instanzen, Schritt 6.4) -- ihr Eintrag in z.basen gleich jetzt: ab hier
    // gehoeren ihr ihre bestellten Fahrzeuge und alles in ihrem Gebiet (Zuordnung), ihre Bereiche laufen ab der Selbststaendigkeit
    if po.groesse == 4 {
        let Some(nr) = neueBasis(z, BASIS_POSTEN, po.x, po.y, k as i32 + 1) else {
            super::modus::postenVerworfen(z, po.auftrag);
            melde(welt, z, "zweitbasis", mapCommandCenter, po.x, po.y, "Aussenposten: keine Basis mehr frei -- Auftrag verworfen"); return;
        };
        s.nr = nr;
        // Zweck aus dem Missionsbefehl (op2-ki#8): basis=x,y,zweck gibt ihn vor (Mindestgewicht), ohne Zweck entscheidet die KI;
        // ein Aussenposten alter Art (aussenposten=) steht an einem Bakenfeld -> Erz
        super::zwecke::zweckVorgeben(z, nr, po.zweck);
    }
    setze(z.spieler, k, s);
    melde(welt, z, "zweitbasis", mapCommandCenter, po.x, po.y, &format!("Aussenposten {} der Mission angenommen bei {},{} (Groesse {}, {} Baken)", k + 1, po.x, po.y, po.groesse, nb));
}

/// Befohlene Basen nacheinander (op2-ki#24): ein Posten in Phase 0 ist erst am Zug, wenn kein anderer mehr Erz fuer seine
/// Bausaetze bindet (Phase 1) und kein frueherer Befehl noch wartet. Gleichzeitig vorgemerkt waren zwei Befehle 10 600 Erz bei
/// einem Lager von 10 000 (editor#7, cm03 im Original): der Kindergarten wartete dauerhaft, die Kolonie schrumpfte.
pub fn postenAmZug(sp: i32, k: usize) -> bool {
    (0..MAX_ZB).filter(|&j| j != k).map(|j| (j, zb(sp, j))).all(|(j, o)| o.groesse <= 0 || !(o.phase == 1 || (o.phase == 0 && j < k)))
}

/// Missionsmodus, Vorrang des Aussenpostens (Nutzer 2026-11-22): wartet ein befohlener Posten auf sein Erz, die Kosten
/// (Kommandozentrale + Schmelze) -- sie werden vorgemerkt, und neue Kampffahrzeuge warten ohne akute Bedrohung
/// Auch nach dem Aufzeichnen (Phase 1), bis die Bausaetze bezahlt sind: sonst nahm die Armee das Erz, die Strukturfabrik
/// konnte den Bausatz nicht bauen und der Wachhund brach ab (ml4_05: Erz 247 nach 6000 Ticks).
pub fn postenWartet(welt: &mut dyn Welt, z: &Zustand, l: &Lage) -> Option<i32> {
    let mut summe = 0;
    for k in 0..MAX_ZB {
        let s = zb(z.spieler, k);
        if s.groesse == 4 {
            let cc = welt.GetOreCost(mapCommandCenter, z.spieler);
            // beliefert (op2-ki#9 Stufe 4): ohne Strukturfabrik im Konvoi
            let sf = if s.selbst == 1 { 0 } else { welt.GetOreCost(mapStructureFactory, z.spieler) };
            match s.phase {
                // ohne Seltenerz fuer die ConVecs wartet er (op2-ki#26) -- dann haelt er kein Erz fest
                0 => if postenAmZug(z.spieler, k) && l.selten >= convecSelten(welt, z.spieler, &s) { summe += cc + sf },
                1 => summe += sf + if l.kitsImSpiel[mapCommandCenter as usize] == 0 && !nahDa(welt, z, &s, mapCommandCenter) { cc } else { 0 },
                2 => if l.kitsImSpiel[mapStructureFactory as usize] == 0 && !nahDa(welt, z, &s, mapStructureFactory) { summe += sf },
                // selbststaendig (Nutzer 2026-11-22: "die Basis stand lange ohne etwas zu machen -- Erzmangel, das haette ich gern
                // als Vorrang"): was ihr naechster Bau braucht, bleibt der Hauptbasis vorenthalten (frisch gemeldet, 3000 Ticks)
                _ => if s.bedarf > 0 && (welt.Tick() - s.bedarfSeit) < PAR(z.spieler).zbVorrang as i32 { summe += s.bedarf },
            }
            continue;
        }
        if s.groesse <= 0 || s.phase > 1 { continue; }
        let schmelze = if s.nb > 0 && welt.GetOreType(s.baken[0]) == 1 && kitMoeglich(welt, z, mapRareOreSmelter) { mapRareOreSmelter } else { mapCommonOreSmelter };
        if s.phase == 0 {
            if !postenAmZug(z.spieler, k) { continue; }
            summe += welt.GetOreCost(mapCommandCenter, z.spieler) + if s.nb > 0 { welt.GetOreCost(schmelze, z.spieler) } else { 0 };
            continue;
        }
        let nah = |welt: &mut dyn Welt, typ: i32| welt.PlayerBuildingEnum(z.spieler, typ).into_iter().any(|u| {
            let lo = welt.Location(u); (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) <= 144 });
        if l.kitsImSpiel[mapCommandCenter as usize] == 0 && !nah(welt, mapCommandCenter) { summe += welt.GetOreCost(mapCommandCenter, z.spieler); }
        if s.nb > 0 && l.kitsImSpiel[schmelze as usize] == 0 && !nah(welt, schmelze) { summe += welt.GetOreCost(schmelze, z.spieler); }
    }
    if summe > 0 { Some(summe) } else { None }
}

/// Bereit fuer eine neue Zweitbasis? None = ja, sonst der Grund. Die Hauptbasis steht (Fahrzeugfabrik, Armee hat ihr
/// Soll, kein Bauplatz offen), Erz ist uebrig und genug Arbeiter sind frei (Nutzer 2026-11-19).
fn bereit(welt: &mut dyn Welt, z: &Zustand, l: &Lage) -> Option<String> {
    let p = PAR(z.spieler);
    let mut g: Vec<String> = Vec::new();
    if l.geb[mapCommonOreSmelter as usize] < 1 || l.geb[mapCommonOreMine as usize] < 1 { g.push("daheim fehlt Mine oder Schmelze".into()); }
    if l.vf == 0 { g.push("noch keine Fahrzeugfabrik".into()); }
    if z.sollArmee <= 0 || (z.eigeneArmee as f64) < p.zbArmee * z.sollArmee as f64 { g.push(format!("Armee {} unter {:.0} % ihres Solls {}", z.eigeneArmee, p.zbArmee * 100.0, z.sollArmee)); }
    if z.bedrohung as f64 >= p.zbBedrohung || z.feindArmee as f64 > p.zbFeind * z.eigeneArmee as f64 { g.push(format!("Bedrohung {}, Feindarmee {} gegen eigene {}", z.bedrohung, z.feindArmee, z.eigeneArmee)); }
    let offen = (0..z.anzahlPlaetze.max(0) as usize).filter(|&i| z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT).count();
    if offen as f64 > p.zbOffen { g.push(format!("{} Bauplaetze daheim noch offen", offen)); }
    let kosten = (welt.GetOreCost(mapCommandCenter, z.spieler) + welt.GetOreCost(mapCommonOreSmelter, z.spieler)) as f64;
    if p.zbUeberschuss >= 0.5 && z.erzUeberschuss == 0 { g.push("kein Erzueberschuss".into()); }
    if (l.erz as f64) < p.zbErz * kosten { g.push(format!("Erz {} unter {:.0}", l.erz, p.zbErz * kosten)); }
    let arbeiter = welt.GetWorkersRequired(mapCommandCenter, z.spieler) + welt.GetWorkersRequired(mapCommonOreSmelter, z.spieler)
        + if p.zbFabrik > 0.0 { welt.GetWorkersRequired(mapVehicleFactory, z.spieler) } else { 0 };
    if (l.arbFrei as f64) < p.zbArbeiter * arbeiter as f64 { g.push(format!("nur {} von {:.0} Arbeitern frei", l.arbFrei, p.zbArbeiter * arbeiter as f64)); }
    if g.is_empty() { None } else { Some(g.join("; ")) }
}

/// Zweitbasis am Ort (mx, my) mit Bake gruenden: Eintrag in z.basen (zbInstanz) oder Kommandozentrale + Schmelze ueber die
/// Gruppe der Startbasis aufzeichnen; ohne Platz fuer die Kommandozentrale das Feld 20000 Ticks sperren
fn gruendenAm(welt: &mut dyn Welt, z: &mut Zustand, s: &mut Zb, k: usize, mx: i32, my: i32, bake: Id, t: i32) {
    let p = PAR(z.spieler);
    if p.zbInstanz >= 0.5 {
        if zweitGruenden(welt, z, s, k, mx, my, bake) {
            s.phase = 1; s.x = mx; s.y = my; s.bake = bake; s.seit = t;
        } else {
            SPERRE.with(|sp| sp.borrow_mut()[(z.spieler & 7) as usize].push((bake, t + 20000)));
            melde(welt, z, "zweitbasis", mapCommandCenter, mx, my, &format!("Zweitbasis: kein Platz fuer die Kommandozentrale bei {},{} -- Feld 20000 Ticks gesperrt", mx, my));
        }
    } else if aufzeichnenBei(welt, z, mapCommandCenter, mx, my, "Kommandozentrale") {
        aufzeichnenBei(welt, z, mapCommonOreSmelter, mx, my, "Schmelze");
        s.phase = 1; s.x = mx; s.y = my; s.bake = bake; s.seit = t;
    } else {
        // kein Platz fuer die Kommandozentrale: dieses Feld eine Weile meiden
        SPERRE.with(|sp| sp.borrow_mut()[(z.spieler & 7) as usize].push((bake, t + 20000)));
        melde(welt, z, "zweitbasis", mapCommandCenter, mx, my, &format!("Zweitbasis: kein Platz fuer die Kommandozentrale bei {},{} -- Feld 20000 Ticks gesperrt", mx, my));
    }
}

/// Ein Schritt fuer die Zweitbasis auf Platz k
fn platzSchritt(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, k: usize) {
    let p = PAR(z.spieler);
    let t = welt.Tick();
    let mut s = zb(z.spieler, k);
    // Strukturfabrik per Konvoi (op2-ki#25): beim Laden kurz takten (der fertige Bausatz wird gleich umgeladen), sonst mit
    // dem Schritt der Basis
    if s.liefer > 0 && (s.liefer == 1 || t >= s.naechste) {
        if s.nr > 0 && s.verlust == 0 && ((s.groesse == 0 && s.phase >= 2) || (s.groesse == 4 && s.phase >= 5)) { lieferSchritt(welt, z, l, &mut s); }
        else { s.liefer = 0; s.cv[1] = 0; s.cvWarte[1] = 0; }
        setze(z.spieler, k, s);
    }
    if t < s.naechste { return; }
    s.naechste = t + 400;
    if s.groesse == 4 { let s2 = basisSchritt(welt, z, l, s); setze(z.spieler, k, s2); return; }
    match s.phase {
        0 if p.gruendung >= 0.5 => {
            s.naechste = t + super::gruendung::TAKT;
            match super::gruendung::planen(welt, z, l) {
                Err(grund) => {
                    let s1 = selten(welt, z, 28, 20000);
                    if s1 || super::gruendung::meldenNachEreignis(z.spieler) { melde(welt, z, "zweitbasis", mapCommandCenter, z.bx, z.by, &format!("Zweitbasis {} wartet: {}", k + 1, grund)); }
                }
                Ok(w) => {
                    super::gruendung::meldenNachEreignis(z.spieler);
                    let (x, y, bake) = (w.x, w.y, w.bake);
                    let d = (((z.bx - x).pow(2) + (z.by - y).pow(2)) as f64).sqrt().max(1.0);
                    // am Bakenfeld 5 Kacheln zur eigenen Basis hin (die Mine braucht ihren Platz); ohne Bake (Platz, Zuflucht, Front,
                    // op2-ki#23) genau am Ort
                    let (mx, my) = if bake == 0 { (x, y) } else { ((x as f64 + (z.bx - x) as f64 / d * 5.0) as i32, (y as f64 + (z.by - y) as f64 / d * 5.0) as i32) };
                    melde(welt, z, "zweitbasis", mapCommandCenter, mx, my, &format!("Zweitbasis {} gegruendet -- {}", k + 1, w.text));
                    // ohne den Bebauungsplan der Startbasis (wie postenBei): sonst nahm platzWaehlen die Kommandozentrale aus dem
                    // Plan daheim und fand nach einem abgebrochenen Auftrag keinen Platz mehr (gross_1 Seed 1 ab Tick 128 823)
                    super::planung::ohnePlan(true);
                    gruendenAm(welt, z, &mut s, k, mx, my, bake, t);
                    super::planung::ohnePlan(false);
                    // ohne Bake: den Ort sperren, wenn die Kommandozentrale dort keinen Platz fand (die Sperre der Baken greift nicht)
                    if bake == 0 && s.phase == 0 { super::gruendung::ortSperren(z.spieler, mx, my, t + 20000); }
                    // der Anlass ist der erste Zweck der Basis (op2-ki#8); als Eintrag in z.basen merken
                    if s.phase == 1 && s.nr > 0 && s.nr < MAX_BASEN { z.basen[s.nr].anlass = w.anlass as i32 + 1; }
                }
            }
        }
        0 => {
            if let Some(grund) = bereit(welt, z, l) {
                if selten(welt, z, 28, 20000) { melde(welt, z, "zweitbasis", mapCommandCenter, z.bx, z.by, &format!("Zweitbasis {} wartet: {}", k + 1, grund)); }
                setze(z.spieler, k, s); return;
            }
            s.naechste = t + 2000;
            if let Some((nutzen, x, y, bake)) = bakenfeld(welt, z, l) {
                if nutzen >= p.zbNutzen {
                    // Mitte der Zweitbasis: 4 Kacheln neben der Bake, zur eigenen Basis hin (die Mine braucht ihren Platz)
                    let d = (((z.bx - x).pow(2) + (z.by - y).pow(2)) as f64).sqrt().max(1.0);
                    let (mx, my) = ((x as f64 + (z.bx - x) as f64 / d * 5.0) as i32, (y as f64 + (z.by - y) as f64 / d * 5.0) as i32);
                    melde(welt, z, "zweitbasis", mapCommandCenter, mx, my, &format!("Zweitbasis {} bei Bake {},{} (Nutzen {:.2} >= {:.2})", k + 1, x, y, nutzen, p.zbNutzen));
                    gruendenAm(welt, z, &mut s, k, mx, my, bake, t);
                } else if selten(welt, z, 31, 20000) {
                    melde(welt, z, "zweitbasis", mapNone, x, y, &format!("Zweitbasis lohnt nicht: bestes Bakenfeld {},{} Nutzen {:.2} < {:.2}", x, y, nutzen, p.zbNutzen));
                }
            }
        }
        1 => {
            // warten, bis die Kommandozentrale steht; nach langer Zeit ohne Erfolg wieder pruefen
            let mut cc = false;
            let mut imBau = false;
            // Neubau nach Verlust (op2-ki#12): der alte Platz ist oft noch belegt (Truemmer), die neue Kommandozentrale steht
            // einige Kacheln daneben (gesehen 6-7) -- im Umkreis NEUBAU_UMKREIS suchen
            let r2 = if s.verlust > 0 { NEUBAU_UMKREIS * NEUBAU_UMKREIS } else { 36 };
            for u in welt.PlayerBuildingEnum(z.spieler, mapCommandCenter) {
                let lo = welt.Location(u); let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
                if (x - s.x).pow(2) + (y - s.y).pow(2) <= r2 { if welt.GetCurAction(u) != moObjWait { cc = true; } else { imBau = true; } }
            }
            // Basen als Instanzen: ihr Platz liegt in ihren eigenen Plaetzen
            let zweitOffen = s.groesse == 0 && s.nr > 0 && s.nr < MAX_BASEN && {
                let b = &z.basen[s.nr];
                (0..b.anzahlPlaetze.max(0) as usize).any(|i| b.plaetze[i].typ as i32 == mapCommandCenter && (b.plaetze[i].zustand == P_FAHRT || b.plaetze[i].zustand == P_BAUT))
            };
            if cc {
                s.phase = 2; melde(welt, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Kommandozentrale der Zweitbasis steht");
                // op2-ki#12: Neubau fertig; eine aufgegebene Basis an diesem Ort bekommt ihre Gebaeude zurueck
                s.verlust = 0; aufgegebenFrei(welt, z, s.x, s.y);
            }
            else if s.groesse == 0 && s.nr > 0 && s.verlust > 0 && ((!zweitOffen && !imBau && t - s.seit > 1000) || t - s.seit > 30000) {
                // Neubau der Kommandozentrale abgebrochen (Wachhund der geteilten Gruppe) oder nach 30 000 Ticks nicht da
                // (op2-ki#12): neu rechnen und neu aufzeichnen (verlustSchritt); ist der Verlust schon NEUBAU_GEDULD Ticks her,
                // die Basis aufgeben
                if t - s.verlust > NEUBAU_GEDULD { aufgeben(welt, z, k, &mut s, "Neubau der Kommandozentrale kam nicht zustande"); }
                else { s.phase = 2; melde(welt, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweitbasis: Neubau der Kommandozentrale abgebrochen -- neu pruefen"); }
            }
            else if s.groesse == 0 && s.nr > 0 && !zweitOffen && !imBau && t - s.seit > 1000 {
                // Auftrag abgebrochen (Wachhund der geteilten Gruppe): neu pruefen statt 30 000 Ticks zu warten
                s.phase = 0;
                if s.nr < MAX_BASEN { z.basen[s.nr].gruendung = 0; z.basen[s.nr].anzahlPlaetze = 0; }
                melde(welt, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweitbasis: Bauauftrag der Kommandozentrale abgebrochen -- neu pruefen");
            }
            else if t - s.seit > 30000 {
                s.phase = 0;
                // ihr Eintrag in z.basen ruht (keine Bereiche, keine Einheiten), bis sie neu gegruendet wird
                if s.nr > 0 && s.nr < MAX_BASEN { z.basen[s.nr].gruendung = 0; z.basen[s.nr].anzahlPlaetze = 0; }
                melde(welt, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweitbasis kam nicht zustande -- neu pruefen");
            }
        }
        // Basen als Instanzen (PAR zbInstanz): ihre Bauliste laeuft in der Basis-Schleife (zweitBau); hier nur der Verlust der
        // Kommandozentrale (op2-ki#12: Neubau nach Nutzen oder Aufgabe)
        _ if s.groesse == 0 && s.nr > 0 => { verlustSchritt(welt, z, l, k, &mut s); }
        _ => {
            // Zweitbasis alter Art (zbInstanz=0, ohne Eintrag in z.basen): Tuerme, Fabriken, Mine -- je Schritt hoechstens ein
            // neuer Auftrag. (Aussenposten der Mission kleinerer Groesse gibt es seit op2-ki#21 nicht mehr.)
            let (soll_tuerme, mit_fabrik, mit_struktur) = (p.zbTuerme, p.zbFabrik > 0.0, p.zbStruktur > 0.0);
            if (s.tuerme as f64) < soll_tuerme && l.erz >= 700 {
                if turmBei(welt, z, s.x, s.y) { s.tuerme += 1; setze(z.spieler, k, s); return; }
            }
            if mit_fabrik && s.fabrik == 0 && kitMoeglich(welt, z, mapVehicleFactory) && l.erz >= welt.GetOreCost(mapVehicleFactory, z.spieler) {
                if aufzeichnenBei(welt, z, mapVehicleFactory, s.x, s.y, "Fahrzeugfabrik") { s.fabrik = 1; setze(z.spieler, k, s); return; }
            }
            if mit_struktur && s.struktur == 0 && l.erz >= welt.GetOreCost(mapStructureFactory, z.spieler) {
                if aufzeichnenBei(welt, z, mapStructureFactory, s.x, s.y, "Strukturfabrik") { s.struktur = 1; setze(z.spieler, k, s); return; }
            }
            // Mine: freier Robo-Miner an die Bake, sonst einen in einer Fahrzeugfabrik bauen lassen
            let bl = welt.Location(s.bake);
            if s.bake != 0 && welt.IsLive(s.bake) && !mineAuf(welt, bl) {
                let typ = if welt.GetOreType(s.bake) == 1 { mapRareOreMine } else { mapCommonOreMine };
                let miner = welt.PlayerVehicleEnum(z.spieler).into_iter().find(|&u| welt.GetType(u) == mapRoboMiner && !welt.IsBusy(u) && welt.GetCurAction(u) == moDone);
                if let Some(m) = miner {
                    if t - s.minerSeit > 3000 {
                        let ecke = super::erz::minenEcke(welt, z, bl); welt.DoBuild(m, typ, ecke);
                        s.minerSeit = t;
                        let (bx2, by2) = (edX(welt, z, bl), edY(welt, z, bl));
                        melde(welt, z, "zweitbasis", typ, bx2, by2, &format!("Robo-Miner {} baut die Mine der Zweitbasis", m));
                    }
                } else if t - s.minerSeit > 3000 && bezahlbar(welt, z.spieler, l, mapRoboMiner) {
                    let vf = l.vfs.iter().copied().take(l.vfAnzahl.max(0) as usize).find(|&v| v != 0 && !welt.IsBusy(v) && welt.HasPower(v) && welt.HasWorkers(v));
                    if let Some(v) = vf {
                        welt.DoProduce(v, mapRoboMiner, mapNone);
                        s.minerSeit = t;
                        melde(welt, z, "zweitbasis", mapRoboMiner, s.x, s.y, "Robo-Miner fuer die Zweitbasis in Auftrag");
                    }
                }
            }
        }
    }
    setze(z.spieler, k, s);
}

/// Umkreis (Kacheln) um die Mitte, in dem nach einem Verlust die neue Kommandozentrale als Neubau zaehlt (op2-ki#12)
const NEUBAU_UMKREIS: i32 = 12;
/// So lange (Ticks nach dem Verlust) versucht die Basis den Neubau nach Abbruechen erneut, dann gibt sie auf (op2-ki#12)
const NEUBAU_GEDULD: i32 = 30000;

/// Neubau der Kommandozentrale nach Nutzen (op2-ki#12, Plan 01.12.), reine Rechnung in Erzwert im Horizont: Restwert der
/// Basis = `ertrag` (Basiswert aus den Zwecken, op2-ki#8) + `gebaeude` (Erzwert der stehenden Gebaeude ohne Kommandozentrale:
/// ohne sie stehen sie still, an anderer Stelle muessten sie neu gebaut werden). Kosten = Kommandozentrale `cc` + Fahrt (der
/// Ertrag fehlt, bis der Bausatz da ist: ertrag x fahrt / horizont). Risiko = Verlustchance am Ort x (Kosten + Restwert), wie
/// im Gruendungsplaner. Neubau, wenn der Restwert groesser ist als Kosten + Risiko. Ergebnis: (lohnt, Restwert, Kosten + Risiko).
pub fn neubauLohnt(ertrag: f64, gebaeude: f64, cc: f64, fahrt: f64, horizont: f64, chance: f64) -> (bool, f64, f64) {
    let rest = ertrag.max(0.0) + gebaeude.max(0.0);
    let kosten = cc + ertrag.max(0.0) * (fahrt / horizont.max(1.0)).clamp(0.0, 1.0);
    let risiko = chance.clamp(0.0, 1.0) * (kosten + rest);
    (rest > kosten + risiko, rest, kosten + risiko)
}

/// Gebaeude der Basis `nr` (ohne Kommandozentrale): die ihr nach zwecke::naechsteBasis gehoeren (naechste Basis im Gebiet)
fn basisGebaeude(welt: &mut dyn Welt, z: &Zustand, nr: usize) -> Vec<Id> {
    let mut aus = Vec::new();
    for &typ in GEBAEUDE.iter() {
        if typ == mapCommandCenter { continue; }
        for u in welt.PlayerBuildingEnum(z.spieler, typ) {
            if !welt.IsLive(u) { continue; }
            let lo = welt.Location(u);
            if super::zwecke::naechsteBasis(z, edX(welt, z, lo), edY(welt, z, lo)) == nr { aus.push(u); }
        }
    }
    aus
}

/// Verlust der Kommandozentrale einer stehenden automatischen Zweitbasis (op2-ki#12, Plan 01.12.; laeuft mit der Startbasis
/// im Zustand, Phase 2). Steht keine Kommandozentrale mehr an ihrer Mitte: Neubau, wenn der Restwert Kosten + Risiko
/// uebersteigt (neubauLohnt; ein Missionsbefehl -- befohlene Basis -- baut immer neu), sonst aufgeben. Der Bausatz kommt in
/// die gemeinsame Erz-Rangliste (zweitErz) und wird ueber die Gruppe der Startbasis gebaut: eine eigene Strukturfabrik der
/// Basis haengt ohne Kommandozentrale an keinem Netz und kann nichts bauen.
fn verlustSchritt(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, k: usize, s: &mut Zb) {
    let t = welt.Tick();
    let nr = s.nr;
    if nr >= anzahlBasen(z) || z.basen[nr].art != BASIS_ZWEIT || z.basen[nr].gruendung != 1 { return; }
    let r2 = if s.verlust > 0 { NEUBAU_UMKREIS * NEUBAU_UMKREIS } else { 36 };
    let da = welt.PlayerBuildingEnum(z.spieler, mapCommandCenter).into_iter().any(|u| { let lo = welt.Location(u);
        welt.IsLive(u) && (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) <= r2 });
    if da { s.verlust = 0; return; }
    let p = PAR(z.spieler);
    let sp = z.spieler;
    if s.verlust == 0 { s.verlust = t; }
    // Restwert, Kosten, Risiko
    let ertrag = super::zwecke::basisWert(z, nr);
    let geb = basisGebaeude(welt, z, nr);
    let mut gebaeude = 0.0;
    for &u in &geb {
        let ty = welt.GetType(u);
        gebaeude += (welt.GetOreCost(ty, sp) + 2 * welt.GetRareOreCost(ty, sp)) as f64;
        if ty == mapGuardPost { let wf = welt.GetWeapon(u); if wf > 0 && wf < 128 { gebaeude += welt.GetOreCost(wf, sp) as f64; } }
    }
    let cc = welt.GetOreCost(mapCommandCenter, sp) as f64;
    let fahrt = ((((s.x - z.bx).pow(2) + (s.y - z.by).pow(2)) as f64).sqrt()) * 1.3 * CV_TICKS_JE_KACHEL;
    let (feind, abwehr) = super::planung::kraefteAm(welt, z, s.x, s.y);
    let bedrohung = z.basen[nr].bedrohung.clamp(0.0, 1.0);
    let chance = 1.0 - (1.0 - bedrohung) * (1.0 - feind / (feind + abwehr + 1.0));
    let (lohnt, rest, kosten) = neubauLohnt(ertrag, gebaeude, cc, fahrt, p.horizont, chance);
    let befohlen = s.auftrag > 0;
    let text = format!("Restwert {:.0} (Ertrag {:.0} + {} Gebaeude {:.0}) {} Kosten + Risiko {:.0} (Kommandozentrale {:.0}, Fahrt {:.0} Ticks, Verlustchance {:.0} %: Feind {:.0}, Abwehr {:.0}, Bedrohung {:.2}){}",
        rest, ertrag, geb.len(), gebaeude, if lohnt { ">" } else { "<=" }, kosten, cc, fahrt, chance * 100.0, feind, abwehr, bedrohung,
        if befohlen && !lohnt { " -- Befehl der Mission: trotzdem neu" } else { "" });
    if !lohnt && !befohlen {
        aufgeben(welt, z, k, s, &format!("Neubau lohnt nicht: {}", text));
        return;
    }
    // Neubau: der Bausatz wartet in der gemeinsamen Erz-Rangliste
    if !kitMoeglich(welt, z, mapCommandCenter) || !zweitErz(welt, z, l, s, mapCommandCenter, 0) {
        if t - s.gemeldet > 4000 {
            s.gemeldet = t;
            melde(welt, z, "zweitbasis", mapCommandCenter, s.x, s.y, &format!("Zweitbasis {}: Kommandozentrale verloren, Neubau lohnt -- wartet auf Erz ({})", k + 1, text));
        }
        return;
    }
    ccNeubau(welt, z, k, s, &text);
}

/// Neue Kommandozentrale fuer die Basis (op2-ki#12): eigene Gruppe aufloesen (ihre Strukturfabrik haengt an keinem Netz mehr;
/// ConVec und Earthworker werden frei), dann wie bei der Gruendung mit der Gruppe der Startbasis aufzeichnen (Phase 1; steht
/// sie, geht es in Phase 2 weiter, bricht der Auftrag ab, wird die Basis aufgegeben). Kein Platz: aufgeben.
fn ccNeubau(welt: &mut dyn Welt, z: &mut Zustand, k: usize, s: &mut Zb, text: &str) {
    let nr = s.nr;
    let (g0, an0) = (z.bau, z.bauAn);
    let (x, y) = (s.x, s.y);
    if s.gruppe != 0 {
        mitBasis(z, nr, |z| {
            if z.bauAn != 0 { let g = z.bau; welt.Destroy(g); }
            for i in 0..z.anzahlPlaetze.max(0) as usize { if z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT { z.plaetze[i].zustand = P_FREI; } }
            z.bau = g0; z.bauAn = an0;
        });
        s.gruppe = 0; s.sf = 0; s.cv = [0; 2]; s.ew = 0; s.cvWarte = [0; 2]; s.ewWarte = 0; s.selbst = 0;
    } else {
        // offene Auftraege der Basis in der geteilten Gruppe (die Gruppe baut der Reihe nach): verwerfen, damit die
        // Kommandozentrale zuerst kommt
        let offen = { let b = &z.basen[nr]; (0..b.anzahlPlaetze.max(0) as usize).any(|i| b.plaetze[i].zustand == P_FAHRT || b.plaetze[i].zustand == P_BAUT) };
        if offen && basisNr(z) == 0 && z.bauAn != 0 { geteiltVerwerfen(welt, z); }
        z.basen[nr].bau = z.bau; z.basen[nr].bauAn = z.bauAn;
        if z.bauAn == 0 { return; }   // die Startbasis legt im naechsten Schritt eine neue Gruppe an, dann aufzeichnen
    }
    super::planung::ohnePlan(true);
    let ok = mitBasis(z, nr, |z| {
        let mut bw = super::basiswelt::BasisWelt::neu(&mut *welt, super::basiswelt::Sicht::Basis(nr, Zuordnung::von(z)));
        zweitBei(&mut bw, z, mapCommandCenter, x, y, "Kommandozentrale (Neubau)")
    });
    super::planung::ohnePlan(false);
    if !ok {
        aufgeben(welt, z, k, s, &format!("kein Platz fuer die neue Kommandozentrale ({})", text));
        return;
    }
    s.phase = 1; s.seit = welt.Tick();
    melde(welt, z, "zweitbasis", mapCommandCenter, x, y, &format!("Zweitbasis {}: Kommandozentrale verloren -- Neubau: {}", k + 1, text));
}

/// Basis aufgeben (op2-ki#12, Plan 01.12.: nur nach Verlust der Kommandozentrale, wenn der Neubau nicht lohnt). Fahrzeuge
/// werden frei und gehen dorthin, wo sie gebraucht werden: Lastwagen ihrer Routen und Robo-Miner nimmt die naechste Basis,
/// die einen braucht (lkwKandidaten, Erz-Bereiche), ConVec und Earthworker der eigenen Gruppe die Startbasis, die Basis-Wache
/// geht in die Wache zurueck (basisWachbar). Gebaeude bleiben stehen und werden stillgelegt (Personal und Strom frei, keine
/// Selbstzerstoerung); sie werden nicht wieder eingeschaltet, bis wieder eine eigene Kommandozentrale in ihrem Gebiet steht
/// (aufgegebenStill). Der Eintrag ruht (Plaetze, Routen, Gruppe, Zwecke leer); offene Auftraege in der geteilten Gruppe
/// verwirft die Startbasis mit der Gruppe, Bausaetze auf ConVecs zeichnet sie fuer sich auf. Der Platz wird bei der naechsten
/// Gruendung wiederverwendet; der Gruendungsplaner bewertet den Ort ohne Gedaechtnis wie jeden anderen.
fn aufgeben(welt: &mut dyn Welt, z: &mut Zustand, k: usize, s: &mut Zb, warum: &str) {
    let nr = s.nr;
    let sp = z.spieler;
    let geb = basisGebaeude(welt, z, nr);
    let eigene = s.gruppe != 0;
    let mut lkw = 0;
    let offenGeteilt = mitBasis(z, nr, |z| {
        let mut offen = false;
        for i in 0..z.anzahlPlaetze.max(0) as usize {
            if z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT { offen = true; z.plaetze[i].zustand = P_FREI; }
        }
        if eigene && z.bauAn != 0 { let g = z.bau; welt.Destroy(g); }
        z.bauAn = 0; z.anzahlPlaetze = 0;
        for i in 0..MAX_MINEN {
            if z.minenId[i] == 0 { continue; }
            for v in welt.GroupEnumerator(z.minenGruppe[i]) { if welt.IsLive(v) && welt.GetType(v) == mapCargoTruck { welt.RemoveUnit(z.minenGruppe[i], v); lkw += 1; } }
            z.minenId[i] = 0; z.schmelzeId[i] = 0;
        }
        for i in 0..2 {
            if z.seltenMineId[i] == 0 { continue; }
            for v in welt.GroupEnumerator(z.seltenGruppe[i]) { if welt.IsLive(v) && welt.GetType(v) == mapCargoTruck { welt.RemoveUnit(z.seltenGruppe[i], v); lkw += 1; } }
            z.seltenMineId[i] = 0; z.seltenSchmelzeId[i] = 0;
        }
        offen && !eigene
    });
    // offene Auftraege in der geteilten Gruppe: die Gruppe der Startbasis verwerfen (wie beim Haengen, bau/gruppe.rs) -- sonst
    // brachte ein ConVec den Bausatz noch an die aufgegebene Basis
    if offenGeteilt && basisNr(z) == 0 && z.bauAn != 0 { geteiltVerwerfen(welt, z); }
    // Gebaeude stilllegen: alle fertigen, die Strom oder Personal brauchen, ausser Tuermen (sie halten das Gebiet); aus den
    // Listen der Rangliste und der Fabriken nehmen (sonst schaltete die Startbasis sie wieder ein)
    let mut still = 0;
    for &u in &geb {
        let ty = welt.GetType(u);
        if ty == mapGuardPost || welt.GetCurAction(u) == moObjWait { continue; }
        if welt.GetPowerRequired(ty, sp) <= 0 && welt.GetWorkersRequired(ty, sp) <= 0 && welt.GetScientistsRequired(ty, sp) <= 0 { continue; }
        welt.DoIdle(u); still += 1;
        let mut i = 0;
        while i < z.anzahlGeparkt.max(0) as usize {
            if z.geparkt[i] == u { let n = z.anzahlGeparkt as usize - 1; z.geparkt[i] = z.geparkt[n]; z.geparktGrund[i] = z.geparktGrund[n]; z.anzahlGeparkt -= 1; } else { i += 1; }
        }
        if z.fabrikStill == u { z.fabrikStill = 0; }
        for j in 0..z.fabrikStillW.len() { if z.fabrikStillW[j] == u { z.fabrikStillW[j] = 0; } }
    }
    AUFGEGEBEN.with(|a| { let v = &mut a.borrow_mut()[(sp & 7) as usize]; if !v.contains(&(s.x, s.y)) { v.push((s.x, s.y)); } });
    // der Eintrag ruht, bis er bei der naechsten Gruendung wiederverwendet wird
    { let b = &mut z.basen[nr]; b.gruendung = 0; b.anzahlPlaetze = 0; b.bauAn = 0; b.zweck = [0.0; 4]; b.zweckSeit = 0; b.zweckMin = 0.0; }
    let rm = s.rm;
    s.phase = 0; s.verlust = 0; s.naechste = welt.Tick();
    s.gruppe = 0; s.sf = 0; s.cv = [0; 2]; s.ew = 0; s.cvWarte = [0; 2]; s.ewWarte = 0; s.rm = 0; s.rmWarte = 0;
    s.tuerme = 0; s.fabrik = 0; s.struktur = 0; s.selbst = 0; s.kraftSeit = 0; s.bedarf = 0;
    melde(welt, z, "zweitbasis", mapCommandCenter, s.x, s.y, &format!("Zweitbasis {} aufgegeben: {} -- {} Gebaeude stillgelegt, {} Lastwagen{}{} frei{}",
        k + 1, warum, still, lkw, if eigene { ", ConVec/Earthworker" } else { "" }, if rm != 0 { ", Robo-Miner" } else { "" },
        if offenGeteilt { "; offene Auftraege verworfen" } else { "" }));
}

/// Die geteilte Gruppe der Startbasis verwerfen (Startbasis im Zustand; wie beim Haengen, bau/gruppe.rs): offene Plaetze aller
/// Mitbauer frei, Gruppe zerstoert -- die Startbasis legt im naechsten Schritt eine neue an, Bausaetze auf ConVecs zeichnet sie
/// neu auf (op2-ki#12)
fn geteiltVerwerfen(welt: &mut dyn Welt, z: &mut Zustand) {
    for i in 0..z.anzahlPlaetze.max(0) as usize { if z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT { z.plaetze[i].zustand = P_FREI; } }
    geteiltAufloesen(z, None);
    let g = z.bau; welt.Destroy(g); z.bauAn = 0;
    if super::modus::vh(z).roehrenPflege {
        for i in 0..z.anzahlRoehren.max(0) as usize { if z.roehren[i].zustand == 1 { z.roehren[i].zustand = 2; } }
    }
    melde(welt, z, "zweitbasis", mapCommandCenter, z.bx, z.by, "Geteilte BuildingGroup verworfen (offene Auftraege einer Basis ohne Kommandozentrale) -- neu");
}

/// Ist das Gebaeude `u` stillgelegt, weil seine Basis aufgegeben ist (op2-ki#12)? Liegt es im Gebiet einer aufgegebenen Basis
/// und steht dort keine eigene Kommandozentrale, bleibt es aus (haengendeWecken schaltet es nicht wieder ein).
pub fn aufgegebenStill(welt: &mut dyn Welt, z: &Zustand, u: Id) -> bool {
    let liste = AUFGEGEBEN.with(|a| a.borrow()[(z.spieler & 7) as usize].clone());
    if liste.is_empty() { return false; }
    let lo = welt.Location(u);
    let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
    let g2 = GEBIET_UMKREIS * GEBIET_UMKREIS;
    let Some(&(ax, ay)) = liste.iter().find(|&&(ax, ay)| (x - ax).pow(2) + (y - ay).pow(2) <= g2) else { return false; };
    !super::basiswelt::ohneSicht(|| welt.PlayerBuildingEnum(z.spieler, mapCommandCenter)).into_iter().any(|c| {
        let cl = welt.Location(c);
        welt.IsLive(c) && welt.GetCurAction(c) != moObjWait && (edX(welt, z, cl) - ax).pow(2) + (edY(welt, z, cl) - ay).pow(2) <= g2 })
}

/// Eine neue Kommandozentrale steht bei (x, y): aufgegebene Basen in ihrem Gebiet sind wieder belebt -- ihre Gebaeude gehoeren
/// der neuen Basis (Zuordnung nach der naechsten Mitte), die Rangliste schaltet sie nach Personal wieder ein (haengendeWecken)
fn aufgegebenFrei(welt: &mut dyn Welt, z: &mut Zustand, x: i32, y: i32) {
    let g2 = GEBIET_UMKREIS * GEBIET_UMKREIS;
    let mut frei = 0;
    AUFGEGEBEN.with(|a| { let v = &mut a.borrow_mut()[(z.spieler & 7) as usize]; let n = v.len();
        v.retain(|&(ax, ay)| (x - ax).pow(2) + (y - ay).pow(2) > g2); frei = n - v.len(); });
    if frei > 0 { melde(welt, z, "zweitbasis", mapCommandCenter, x, y, "Kommandozentrale steht wieder: Gebaeude der aufgegebenen Basis gehoeren ihr, werden nach Personal eingeschaltet"); }
}

/// Automatische Zweitbasis als Eintrag in `z.basen` gruenden (PAR zbInstanz, Basen als Instanzen): Art BASIS_ZWEIT, Mitte (mx, my),
/// Gruppe der Startbasis (geteilt); Kommandozentrale und Schmelze kommen in ihre eigenen Plaetze, ohne den Bebauungsplan der
/// Startbasis (frueher nahm platzWaehlen die Schmelze oft aus dem Plan daheim: mp4_05 Seed 1, Schmelze 45 Kacheln von der
/// Zweitbasis). false = kein Platz fuer die Kommandozentrale.
fn zweitGruenden(welt: &mut dyn Welt, z: &mut Zustand, s: &mut Zb, k: usize, mx: i32, my: i32, bake: Id) -> bool {
    let nr = if s.nr > 0 { s.nr } else {
        match neueBasis(z, BASIS_ZWEIT, mx, my, k as i32 + 1) { Some(n) => n, None => {
            melde(welt, z, "zweitbasis", mapCommandCenter, mx, my, "Zweitbasis: keine Basis mehr frei"); return false; } }
    };
    let mut b = Basis::null();
    b.art = BASIS_ZWEIT; b.bx = mx; b.by = my; b.zweit = k as i32 + 1; b.minerWeg = 1; b.gruendung = 1;
    b.bau = z.bau; b.bauAn = z.bauAn;
    z.basen[nr] = b;
    s.nr = nr; s.tuerme = 0; s.fabrik = 0; s.struktur = 0; s.selbst = 0; s.kraftSeit = 0; s.abbrueche = 0; s.liefer = 0;
    s.gruppe = 0; s.sf = 0; s.cv = [0; 2]; s.ew = 0; s.cvWarte = [0; 2]; s.ewWarte = 0;
    // die Plaetze waehlt sie schon mit ihrer Sicht; die Schmelze erst, wenn die Kommandozentrale steht (zweitBau): die Gruppe
    // baut nacheinander, und die wartende Schmelze brach der Wachhund ab (wie beim Aussenposten der Mission)
    let vorher = *s;
    setze(z.spieler, k, Zb { phase: 1, x: mx, y: my, bake, ..*s });
    let ok = mitBasis(z, nr, |z| {
        let mut bw = super::basiswelt::BasisWelt::neu(&mut *welt, super::basiswelt::Sicht::Basis(nr, Zuordnung::von(z)));
        zweitBei(&mut bw, z, mapCommandCenter, mx, my, "Kommandozentrale")
    });
    setze(z.spieler, k, vorher);
    if !ok { z.basen[nr].gruendung = 0; z.basen[nr].anzahlPlaetze = 0; }
    ok
}

/// Bauliste der automatischen Zweitbasis (Basis-Art BASIS_ZWEIT, Bereich Bau auf Stufe Halten, PAR zbInstanz): laeuft in der
/// Basis-Schleife mit ihr im Zustand (z.bx = ihre Mitte, z.plaetze = ihre Plaetze, z.bau = die Gruppe der Startbasis) und sieht
/// ihre Gebaeude. Was fehlt, aus ihrer Lage: Schmelze, Wachtuerme (zbTuerme), Fahrzeugfabrik (zbFabrik), Strukturfabrik
/// (zbStruktur), Mine an ihrer Bake. Je 400 Ticks hoechstens ein Auftrag (wie zuvor in platzSchritt).
pub fn zweitBau(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
    let nr = basisNr(z);
    let zw = z.basen[nr].zweit;
    if nr == 0 || zw <= 0 { return; }
    let k = (zw - 1) as usize;
    let mut s = zb(z.spieler, k);
    let t = welt.Tick();
    if s.groesse != 0 || s.nr != nr || s.phase < 2 || t < s.bauNaechste { return; }
    // Kommandozentrale verloren (op2-ki#12): die Bauliste ruht bis zum Neubau -- sonst stand ein neuer Turm in der geteilten
    // Gruppe vor der Kommandozentrale und hielt sie auf, bis der Wachhund beide abbrach
    if s.verlust > 0 { return; }
    s.bauNaechste = t + 400;
    let vorher = s.gruppe;
    let s = zweitGruppe(welt, z, l, s);
    // eigene Gruppe eben aufgeloest (Strukturfabrik verloren): z.bau zeigt noch auf die zerstoerte Gruppe -- erst im naechsten
    // Schritt bauen, dann mit der Gruppe der Startbasis (bauGruppe -> geteiltUebernehmen). Sonst landete der Neubau in der
    // zerstoerten Gruppe und hing, bis die Startbasis ihn abbrach (op2-ki#20, Eingriff zweitSF).
    if vorher != 0 && s.gruppe == 0 { setze(z.spieler, k, s); return; }
    let s2 = zweitSchritt(welt, z, l, s);
    setze(z.spieler, k, s2);
}

/// Eigene BuildingGroup der automatischen Zweitbasis (op2-ki#15 Teil 3, wie beim Aussenposten): sobald ihre eigene
/// Strukturfabrik und Fahrzeugfabrik fertig stehen und kein Auftrag offen ist, legt sie eine eigene Gruppe an (Warteplatz
/// unter ihrer Mitte) und nimmt die Strukturfabrik hinein; ihr ConVec und ihr Earthworker kommen neu aus ihrer Fabrik
/// (bestellt, die Startbasis nimmt sie nicht -- ConVecs aus einer Gruppe holen liess das Original abstuerzen). Faellt ihre
/// Strukturfabrik weg, loest sie die Gruppe auf, gibt ConVec und Earthworker frei (die Startbasis nimmt sie auf) und baut
/// wieder mit der Gruppe der Startbasis (geteilt).
fn zweitGruppe(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, mut s: Zb) -> Zb {
    let t = welt.Tick();
    let sp = z.spieler;
    if s.gruppe == 0 {
        if nahOffen(z, &s, 0) { return s; }
        let Some(sf) = nahFertig(welt, z, &s, mapStructureFactory) else { return s; };
        // ihre Fahrzeugfabrik muss stehen, aber nicht frei sein: stillgelegt (keine Arbeiter, "keine neuen Fahrzeuge noetig")
        // bekam sie frueher nie eine eigene Gruppe (op2-ki#9, gross_4 Seed 1); ConVec und Earthworker kommen dann per Wunsch
        if !super::bau::bereit(welt, sf) || nahFertig(welt, z, &s, mapVehicleFactory).is_none() { return s; }
        let g = welt.CreateBuildingGroup(sp);
        let (mut rx, mut ry) = (s.x, s.y + 6);
        freierWarteplatz(welt, z, &mut rx, &mut ry, 2, false);
        let (a, b) = (engine(welt, z, rx - 3, ry - 1), engine(welt, z, rx + 3, ry + 2));
        welt.SetRect(g, Rect::new(a, b));
        welt.SetTargCount(g, mapEarthworker, mapNone, 1);
        welt.TakeUnit(g, sf);
        z.bau = g; z.bauAn = 1;
        let mit = mitgebracht(welt, &s);
        s.gruppe = g; s.sf = sf; s.cv = [mit, 0]; s.ew = 0; s.cvWarte = [0; 2]; s.ewWarte = 0;
        if mit != 0 { welt.TakeUnit(g, mit); }
        melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("Zweitbasis: eigene BuildingGroup mit Strukturfabrik {} (Warteplatz {},{})", sf, rx, ry));
        return s;
    }
    if s.sf == 0 || !welt.IsLive(s.sf) || welt.GetType(s.sf) != mapStructureFactory {
        // Strukturfabrik verloren: zurueck in die geteilte Gruppe; offene Plaetze frei (die Gruppe ist weg)
        if z.bauAn != 0 { let g = z.bau; welt.Destroy(g); }
        z.bauAn = 0;
        for i in 0..z.anzahlPlaetze.max(0) as usize { if z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT { z.plaetze[i].zustand = P_FREI; } }
        s.gruppe = 0; s.sf = 0; s.cv = [0; 2]; s.ew = 0; s.cvWarte = [0; 2]; s.ewWarte = 0; s.selbst = 0;
        melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, "Zweitbasis: Strukturfabrik verloren -- eigene BuildingGroup aufgeloest, baut wieder mit der Gruppe der Startbasis");
        return s;
    }
    s.gruppe = z.bau;   // nach einem Abbruch legt bauGruppe eine neue an
    // ConVec und Earthworker: der eigene, sonst der bestellte (neu seit dem Auftrag), sonst in ihrer Fabrik bestellen
    for (j, typ) in [(0usize, mapConVec), (2usize, mapEarthworker)] {
        let (u, warte, seit) = if j == 0 { (s.cv[0], s.cvWarte[0], s.kitSeit[0]) } else { (s.ew, s.ewWarte, s.ewSeit) };
        if u != 0 && welt.IsLive(u) && welt.GetType(u) == typ { continue; }
        let neu = if warte > 0 { welt.PlayerVehicleEnum(sp).into_iter().find(|&v| welt.GetType(v) == typ && bestandNeu(sp, s.k, j, v)) } else { None };
        if let Some(v) = neu {
            if j == 0 { s.cv[0] = v; s.cvWarte[0] = 0; } else { s.ew = v; s.ewWarte = 0; }
            if !inGruppe(welt, z.bau, v) { welt.TakeUnit(z.bau, v); }
            melde(welt, z, "zweitbasis", typ, s.x, s.y, &format!("{} {} gehoert der Zweitbasis", if j == 0 { "ConVec" } else { "Earthworker" }, v));
            continue;
        }
        if j == 0 { s.cv[0] = 0; } else { s.ew = 0; }
        if (warte == 0 || t - seit > 8000) && fahrzeugErz(welt, z, l, &s, typ) {
            let w = hoechsteEinheit(welt).max(1);
            bestandMerken(welt, sp, s.k, j);
            let wo = match zweitFabrik(welt, z, &s, typ) {
                Some(v) => { welt.DoProduce(v, typ, mapNone); "der naechsten Fabrik" }
                // die naechste Fabrik ist belegt oder keine laeuft: Wunsch an die Fahrzeugwahl (baut nach dem laufenden Auftrag
                // oder weckt eine Fabrik, erfuellt mit dem Auftrag)
                None => { super::anmeldung::fahrzeugWuenschen(welt, z, typ, s.x, s.y); "Wunsch an die Fahrzeugwahl" }
            };
            if j == 0 { s.cvWarte[0] = w; s.kitSeit[0] = t; } else { s.ewWarte = w; s.ewSeit = t; }
            melde(welt, z, "zweitbasis", typ, s.x, s.y, &format!("{} fuer die eigene Gruppe der Zweitbasis in Auftrag ({})", if j == 0 { "ConVec" } else { "Earthworker" }, wo));
            return s;
        }
        // Wunsch offen halten, bis das Fahrzeug da ist (er gilt WUNSCH_GILT Ticks und erlischt mit dem Auftrag)
        if warte > 0 && t - seit < 3000 && zweitFabrik(welt, z, &s, typ).is_none() && super::anmeldung::fahrzeugWunsch(welt, z).is_none() {
            super::anmeldung::fahrzeugWuenschen(welt, z, typ, s.x, s.y);
        }
    }
    s
}

/// Erz-Rangliste ueber alle Basen (op2-ki#9 Stufe 3, Plan 01.12.): reicht das Erz fuer den Bau `typ` (Erz `erz`, 0 = Kosten
/// des Typs) der Zweitbasis nach allen Anspruechen der Basen mit mindestens ihrem Rang? Rang = Rang des Gebaeudes (wie die
/// Startbasis, planung::rang) x Gewicht aus dem Basiswert (op2-ki#8): Anteil der Basis am Wert aller Basen x Zahl der Basen,
/// begrenzt auf 0,8..1,2 -- eine wertvolle Basis geht bei gleichem Gebaeude vor, kein fester Vorrang der Startbasis. Ein
/// Missionsbefehl (befohlene Basis) geht vor (Rang 100). Reicht es nicht, meldet sie den Bau als Anspruch an
/// (anmeldung::erzWuenschen): die Startbasis haelt dann ihr Erz fuer unwichtigere Bauten zurueck.
fn zweitErz(welt: &mut dyn Welt, z: &Zustand, l: &Lage, s: &Zb, typ: i32, erz: i32) -> bool {
    let r = super::planung::rang(welt, z, l, typ);
    erzNachRang(welt, z, l, s, typ, erz, r)
}

/// Fahrzeugbestellung der Basis ueber die Erz-Rangliste (op2-ki#25): wie zweitErz, Rang = Rang des Gebaeudes, dem das
/// Fahrzeug dient (planung::fahrzeugRang); bisher reichte das Lager (`bezahlbar`). Fehlt Seltenerz, meldet es den Bedarf.
fn fahrzeugErz(welt: &mut dyn Welt, z: &Zustand, l: &Lage, s: &Zb, typ: i32) -> bool {
    let sel = welt.GetRareOreCost(typ, z.spieler);
    if sel > 0 && l.selten < sel { seltenFehlt(z.spieler, welt.Tick(), sel); return false; }
    match super::planung::fahrzeugRang(welt, z, l, typ) {
        Some(r) => erzNachRang(welt, z, l, s, typ, 0, r),
        None => bezahlbar(welt, z.spieler, l, typ),
    }
}

/// Die Rechnung von zweitErz mit dem Rang `rangRoh` (vor dem Gewicht der Basis)
fn erzNachRang(welt: &mut dyn Welt, z: &Zustand, l: &Lage, s: &Zb, typ: i32, erz: i32, rangRoh: i32) -> bool {
    let sp = z.spieler;
    let erz = if erz > 0 { erz } else { welt.GetOreCost(typ, sp) };
    let sel = welt.GetRareOreCost(typ, sp);
    let n = anzahlBasen(z);
    let gewicht = if n > 1 && s.nr < n { (super::zwecke::basisAnteil(z, s.nr) * n as f64).clamp(0.8, 1.2) } else { 1.0 };
    let rang = if s.auftrag > 0 { 100 } else { (rangRoh as f64 * gewicht).round() as i32 };
    let ohne = super::anmeldung::erzWunschTyp(s.nr);
    let frei = l.erz - beansprucht(welt, l, M_ERZ as i32, rang, ohne);
    let freiSel = l.selten - beansprucht(welt, l, M_SELTEN as i32, rang, ohne);
    if erz <= frei && (sel <= 0 || sel <= freiSel) { super::anmeldung::erzWunschErledigt(z, s.nr, typ); return true; }
    super::anmeldung::erzWuenschen(welt, z, s.nr, typ, rang, erz, sel);
    // Meldung nur, wenn das Erz ohne die Rangliste reichte, und hoechstens alle 4000 Ticks je Basis
    if l.erz >= erz && super::anmeldung::erzWunschMelden(welt, z, s.nr) {
        melde(welt, z, "warte", typ, s.x, s.y, &format!("Zweitbasis: Erz {} frei nach Anspruechen ab Rang {} (Gewicht {:.2}), Bau braucht {} -- angemeldet", frei, rang, gewicht, erz));
    }
    false
}

/// Wachtuerme der Zweitbasis: stehende im Umkreis und aufgezeichnete
fn zweitTuerme(welt: &mut dyn Welt, z: &Zustand, s: &Zb) -> i32 {
    welt.PlayerBuildingEnum(z.spieler, mapGuardPost).into_iter().filter(|&u| { let lo = welt.Location(u);
        (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) <= BASIS_UMKREIS * BASIS_UMKREIS }).count() as i32
        + (0..z.anzahlPlaetze.max(0) as usize).filter(|&i| z.plaetze[i].typ as i32 == mapGuardPost && (z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT)).count() as i32
}

/// Fehlt der Zweitbasis ein Turm? Eigenes Turmsoll je Basis (op2-ki#11 Stufe 2, planung::basisTurmSoll: Anteil am Armee-Soll
/// nach Wert und Bedrohung der Basis gegen die Startbasis, Hoechstzahl wie daheim; beliefert, also ohne eigene Gruppe,
/// hoechstens 2). Mindestens ein Turm. Gezaehlt: Kampfwert der fertigen Tuerme im Umkreis + offene Plaetze mit WERT_WT.
/// PAR zbTuerme < 0: alter Weg (feste Zahl |zbTuerme|).
fn zweitTurmFehlt(welt: &mut dyn Welt, z: &Zustand, l: &Lage, s: &Zb, tuerme: i32) -> bool {
    let p = PAR(z.spieler);
    if p.zbTuerme < 0.0 { return (tuerme as f64) < -p.zbTuerme; }
    let (soll, hoechst) = super::planung::basisTurmSoll(welt, z, l, s.nr, s.gruppe == 0);
    if tuerme >= hoechst { return false; }
    if tuerme < 1 { return true; }
    let mut wert = 0.0;
    for u in welt.PlayerBuildingEnum(z.spieler, mapGuardPost) {
        let lo = welt.Location(u);
        if !welt.IsLive(u) || welt.GetCurAction(u) == moObjWait || (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) > BASIS_UMKREIS * BASIS_UMKREIS { continue; }
        wert += kampfWert(welt, u) as f64;
    }
    wert += (0..z.anzahlPlaetze.max(0) as usize).filter(|&i| z.plaetze[i].typ as i32 == mapGuardPost && (z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT)).count() as f64 * WERT_WT as f64;
    wert < soll
}

fn zweitSchritt(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, s: Zb) -> Zb {
    // ohne Schmelze (keine steht und keine ist aufgezeichnet) noch keine Mine und keine Lastwagen
    let ohneSchmelze = ![mapCommonOreSmelter, mapRareOreSmelter].iter().any(|&st| nahDa(welt, z, &s, st) || nahOffen(z, &s, st));
    // ein Bau nach dem anderen (die geteilte Gruppe baut nacheinander; aufgezeichnete Plaetze warteten sonst hinter den
    // anderen, bis der Wachhund sie abbrach und die Gruppe der Startbasis neu anlegte)
    let mut s = s;
    if !nahOffen(z, &s, 0) {
        match basisWahl(welt, z, l, s, false) {
            (s2, Wahl::Gebaut) => return s2,
            (s2, _) => s = s2,
        }
    }
    if ohneSchmelze { return s; }
    zweitFahrzeuge(welt, z, l, s)
}

/// Ergebnis der Bauwahl je Basis
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wahl { Nichts, Gebaut, Wartet }

/// Bauwahl je Basis aus ihrer Lage (op2-ki#21, basiswahl.rs) fuer die automatische Zweitbasis und den Aussenposten der
/// Mission -- statt der Baulisten je Art. Sie sammelt ihre Bedarfe als Kandidaten mit Nutzen und zeichnet den wichtigsten auf,
/// den das Erz nach der Rangliste ueber alle Basen erlaubt (zweitErz); reicht es nicht, wartet sie darauf (angemeldet).
/// Je Basis (beide Modi): Schmelze an ihrer Bake, Kraftwerk (nur selbststaendig), Struktur- und Fahrzeugfabrik (Bauweise,
/// op2-ki#9), Wachtuerme zum Feind hin und an den Zugaengen, Garage, Spinnenfabrik (PAR spinnen); im Modus B dazu ihr Leben
/// (Wohnraum, Nahrung, Moral fuer ihre Leute); im Modus A spielerweite Bauten nur als Auftrag der Startbasis (`auftragTyp`).
/// `eigeneFahrzeuge`: die Basis baut Robo-Miner, Lastwagen und Wache in ihrer eigenen Fabrik (Aussenposten).
fn basisWahl(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, mut s: Zb, eigeneFahrzeuge: bool) -> (Zb, Wahl) {
    use super::basiswahl::{Kandidat, Was, ordnen};
    let p = PAR(z.spieler);
    let sp = z.spieler;
    let t = welt.Tick();
    let kosten = |welt: &mut dyn Welt, typ: i32| welt.GetOreCost(typ, sp) as f64;
    let wer = if s.groesse == 4 { "Zweite Basis der Mission" } else { "Zweitbasis" };
    let mut k: Vec<Kandidat> = Vec::new();
    // Schmelze an ihrer Bake (Seltenerz-Bake: Seltenerz-Schmelze, sobald erforscht); ohne lebende Bake keine
    let bake = s.baken[..s.nb.min(6)].iter().copied().find(|&b| welt.IsLive(b)).or(Some(s.bake).filter(|&b| b != 0 && welt.IsLive(b)));
    if let Some(b) = bake {
        let st = if welt.GetOreType(b) == 1 { mapRareOreSmelter } else { mapCommonOreSmelter };
        if !nahDa(welt, z, &s, st) && !nahOffen(z, &s, st) {
            if kitMoeglich(welt, z, st) { k.push(Kandidat::neu(st, 92.0, kosten(welt, st), Was::Bei, if st == mapRareOreSmelter { "Seltenerz-Schmelze an ihrer Bake" } else { "Schmelze an ihrer Bake" })); }
            else if t - s.gemeldet >= 6000 { s.gemeldet = t; melde(welt, z, "zweitbasis", st, s.x, s.y, &format!("{} wartet auf die Forschung fuer die Seltenerz-Schmelze", wer)); }
        }
    }
    // Wachturm zum Feind hin nach dem Turmsoll je Basis (op2-ki#11, zweitTurmFehlt: Anteil am Armee-Soll nach Wert und
    // Bedrohung; beliefert hoechstens 2 -- Nutzerentscheid op2-ki#21); einer je Schritt, stehende und aufgezeichnete zaehlen
    let tuerme = zweitTuerme(welt, z, &s);
    if zweitTurmFehlt(welt, z, l, &s, tuerme) { k.push(Kandidat::neu(mapGuardPost, 88.0, kosten(welt, mapGuardPost) + 450.0, Was::Turm, "Wachturm zum Feind hin")); }
    // Wachturm am Zugang in ihrem Bereich (ihre Gruppe baut ihn: gruppeAm; mit PAR gebietAuto ihr ganzes Gebiet)
    if l.erz >= 700 && (s.gruppe != 0 || (s.groesse == 4 && p.gebietAuto >= 0.5)) {
        let r = if p.gebietAuto >= 0.5 { GEBIET_UMKREIS } else { BASIS_UMKREIS };
        if let Some((x, y)) = super::mauer::zugangTurmBei(welt, z, s.x, s.y, r) {
            if gruppeAm(z, x, y) == z.bau { k.push(Kandidat::neu(mapGuardPost, 87.0, kosten(welt, mapGuardPost) + 450.0, Was::Zugang(x, y), "Wachturm am Zugang in ihrem Bereich")); }
        }
    }
    // Garage: wenn die Ersparnis an den beschaedigten Kampffahrzeugen an ihr die Baukosten erreicht (wie die Startbasis)
    if !nahDa(welt, z, &s, mapGarage) && !nahOffen(z, &s, mapGarage) && kitMoeglich(welt, z, mapGarage) {
        let mut ersparnis = 0.0f64;
        for v in super::basiswelt::ohneSicht(|| welt.PlayerVehicleEnum(sp)) {
            if !welt.IsLive(v) || !kaempfer(welt, v) || welt.GetType(v) == mapScorpion { continue; }
            let lo = welt.Location(v);
            if (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) > BASIS_UMKREIS * BASIS_UMKREIS { continue; }
            let (ct, wt) = (welt.GetType(v), welt.GetWeapon(v));
            let hp = welt.GetHitPoints(ct, sp);
            if hp > 0 { ersparnis += 0.5 * (welt.GetOreCost(ct, sp) + welt.GetOreCost(wt, sp)) as f64 * welt.GetDamage(v) as f64 / hp as f64; }
        }
        if ersparnis >= kosten(welt, mapGarage) { k.push(Kandidat::neu(mapGarage, 65.0, kosten(welt, mapGarage), Was::Bei, format!("Garage -- beschaedigte Fahrzeuge an ihr, Ersparnis {} Erz", ersparnis as i32))); }
    }
    // Spinnenfabrik (Missionsmodus, Plymouth, PAR spinnen): sie baut ihre Spinne selbst (Reparatur je Basis)
    if p.spinnen >= 0.5 && !welt.IsEden(sp) && !nahDa(welt, z, &s, mapArachnidFactory) && !nahOffen(z, &s, mapArachnidFactory) && kitMoeglich(welt, z, mapArachnidFactory) {
        k.push(Kandidat::neu(mapArachnidFactory, 55.0, kosten(welt, mapArachnidFactory), Was::Bei, "Spinnenfabrik"));
    }
    // Leben: Modus B je Basis fuer ihre Leute; Modus A nur ein Auftrag der Startbasis (spielerweiter Bau, hier der meiste Platz)
    if super::basiswahl::modusB(z) {
        let leute = super::basiswahl::leuteDerBasis(welt, z, l, s.x, s.y, BASIS_UMKREIS);
        let (sx, sy) = (s.x, s.y);
        let offen: Vec<i32> = (0..z.anzahlPlaetze.max(0) as usize).filter(|&i| z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT).map(|i| z.plaetze[i].typ as i32).collect();
        let zz: &Zustand = z;
        let mut zahl = |welt: &mut dyn Welt, typ: i32| super::basiswahl::zahlBei(welt, zz, typ, sx, sy, BASIS_UMKREIS)
            + offen.iter().filter(|&&o| o == typ || (super::basiswahl::WOHNEN.contains(&typ) && super::basiswahl::WOHNEN.contains(&o))).count() as i32;
        k.extend(super::basiswahl::lebenKandidaten(welt, zz, l, leute, &mut zahl));
    }
    let nr = s.nr.min(MAX_BASEN - 1);
    if s.nr > 0 && z.basen[nr].auftragTyp != 0 {
        let at = z.basen[nr].auftragTyp;
        if t - z.basen[nr].auftragSeit > super::basiswahl::AUFTRAG_GILT { z.basen[nr].auftragTyp = 0; }
        else if !nahOffen(z, &s, at) { let r = super::planung::rang(welt, z, l, at) as f64; k.push(Kandidat::neu(at, r, kosten(welt, at), Was::Bei, "Auftrag der Startbasis (spielerweit, hier der meiste Platz)")); }
    }
    // Fahrzeugfabrik (PAR zbFabrik)
    let vfFehlt = p.zbFabrik > 0.0 && !nahDa(welt, z, &s, mapVehicleFactory) && !nahOffen(z, &s, mapVehicleFactory);
    // Bauweise (op2-ki#9): Bauvolumen = was sie gerade braucht (in Rangfolge), ohne Kraftwerk und Strukturfabrik
    ordnen(&mut k);
    let mut vol: Vec<f64> = k.iter().map(|c| c.erz).collect();
    if vfFehlt { vol.push(kosten(welt, mapVehicleFactory)); }
    let selbst = bauweise(welt, z, &mut s, vol, wer);
    if vfFehlt { k.push(Kandidat::neu(mapVehicleFactory, if selbst || eigeneFahrzeuge { 91.0 } else { 70.0 }, kosten(welt, mapVehicleFactory), Was::Bei, "Fahrzeugfabrik")); }
    if selbst && s.gruppe == 0 && s.liefer == 0 && !nahDa(welt, z, &s, mapStructureFactory) && !nahOffen(z, &s, mapStructureFactory) {
        // Risiko auf dem Weg (op2-ki#25): brach der Wachhund schon Auftraege dieser Basis ab, kommt ihre Strukturfabrik per
        // Konvoi in Etappen (eigener ConVec, Bausatz daheim geladen, wie die Gruendung des Aussenpostens) statt ueber die
        // geteilte Gruppe, deren ConVecs den Weg nicht schafften -- vor allem anderen (Nutzen 96): jeder andere Bau ginge ueber
        // eben diesen Weg (cm03 Posten 60,200: die Fahrzeugfabrik mit Nutzen 91 kam zuerst und brach immer wieder ab)
        if s.abbrueche > 0 { k.push(Kandidat::neu(mapStructureFactory, 96.0, kosten(welt, mapStructureFactory), Was::Konvoi, format!("Strukturfabrik (selbststaendig, per Konvoi: {} Abbrueche auf dem Weg)", s.abbrueche))); }
        else { k.push(Kandidat::neu(mapStructureFactory, 90.0, kosten(welt, mapStructureFactory), Was::Bei, "Strukturfabrik (selbststaendig)")); }
    }
    // Kraftwerk: nur selbststaendig mit eigener Gruppe (Strom ist spielerweit; beliefert traegt die Startbasis ihren Bedarf)
    if s.gruppe != 0 {
        if let Some((bedarf, eigen)) = kraftwerkFehlt(welt, z, &s) {
            k.push(Kandidat::neu(mapTokamak, 95.0, kosten(welt, mapTokamak), Was::Bei, format!("Kraftwerk (selbststaendig, Bedarf {} > eigener Strom {})", bedarf, eigen)));
        }
    }
    ordnen(&mut k);
    for c in k {
        if !kitMoeglich(welt, z, c.typ) { continue; }
        let erz = if c.typ == mapGuardPost { 700 } else { 0 };
        if !zweitErz(welt, z, l, &s, c.typ, erz) {
            s.bedarf = if erz > 0 { erz } else { welt.GetOreCost(c.typ, sp) }; s.bedarfSeit = t;
            if t - s.gemeldet >= 6000 { s.gemeldet = t; melde(welt, z, "zweitbasis", c.typ, s.x, s.y, &format!("{} wartet auf Erz fuer {}: {} von {}", wer, c.text, l.erz, s.bedarf)); }
            return (s, Wahl::Wartet);
        }
        let ok = match c.was {
            Was::Bei => basisBei(welt, z, c.typ, s.x, s.y, &format!("{} ({}, Nutzen {:.0})", c.text, wer, c.nutzen)),
            Was::Konvoi => {
                // der Konvoi laeuft im Schritt der Startbasis (platzSchritt -> lieferSchritt): dort steht ihre Strukturfabrik
                s.liefer = 1; s.lieferSeit = t; s.cv[1] = 0; s.cvWarte[1] = 0;
                melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("{}: {} (Nutzen {:.0})", wer, c.text, c.nutzen));
                true
            }
            Was::Turm => turmBei(welt, z, s.x, s.y),
            Was::Zugang(x, y) => {
                let i = platzEintrag(welt, z, mapGuardPost, x, y);
                if i >= 0 {
                    let ort = engine(welt, z, x, y);
                    let waffe = eigeneWaffe(welt, z);
                    welt.RecordBuilding(z.bau, ort, mapGuardPost, waffe);
                    { let q = &mut z.plaetze[i as usize]; q.zustand = P_FAHRT; q.seit = t; q.convec = 0; }
                    melde(welt, z, "bau", mapGuardPost, x, y, &format!("{}: Wachturm am Zugang in ihrem Bereich", wer));
                }
                i >= 0
            }
        };
        // kein Platz fuer das Gebaeude (aufzeichnenIm sperrt ihn): im naechsten Schritt wieder dieser Bedarf an einem anderen
        // Platz, nicht der naechstwichtigere (sonst kam der Turm vor die Schmelze, ml2_11 Seed 2); ein Turm ohne Platz: weiter
        if !ok { if c.was == Was::Bei { return (s, Wahl::Wartet); } continue; }
        match c.typ {
            mapVehicleFactory => s.fabrik = 1,
            mapStructureFactory => s.struktur = 1,
            mapGuardPost => s.tuerme += 1,
            mapTokamak => { s.selbst = 2; s.kraftSeit = t; }
            _ => {}
        }
        if s.nr > 0 && z.basen[nr].auftragTyp == c.typ { z.basen[nr].auftragTyp = 0; }
        return (s, Wahl::Gebaut);
    }
    (s, Wahl::Nichts)
}

/// Fahrweg eines ConVecs je Kachel (Ticks; wie die Lastwagen-Rechnung von gruendung.rs: 300 + 60 je Kachel hin und zurueck)
pub const CV_TICKS_JE_KACHEL: f64 = 30.0;
/// Strom eines Kraftwerks (Tokamak), mit dem die selbststaendige Basis ihren Bedarf deckt
const KRAFTWERK_STROM: i32 = 1000;

/// Lieferkosten (Erzwert im Horizont) der belieferten Bauweise: jeder Bau kommt als Bausatz von daheim; er steht eine
/// Fahrt (`fahrt` Ticks) spaeter, und die ConVecs daheim bringen einen nach dem anderen (je Bausatz hin und zurueck, auf
/// `convecs` verteilt). Ein Bau ist im Horizont seine Kosten wert (wie Bauwahl): Verzug d kostet erz x d / horizont.
pub fn lieferKosten(erz: &[f64], fahrt: f64, convecs: f64, horizont: f64) -> f64 {
    let runde = 2.0 * fahrt / convecs.max(1.0);
    erz.iter().enumerate().map(|(i, &e)| e * (fahrt + i as f64 * runde) / horizont.max(1.0)).sum()
}

/// Risiko auf dem Weg (op2-ki#25), Erzwert im Horizont wie `lieferKosten`: jeder abgebrochene Auftrag der Basis (`abbrueche`,
/// Wachhund der geteilten Gruppe) kostete die Geduld des Wachhunds (8000 Ticks + 150 je Kachel Luftlinie `luft` ueber 15). Je
/// stehendem Gebaeude (`gebaut`, mindestens 1) so viele Abbrueche -> so viel Verzug je kuenftigem Bau, zusaetzlich zur Fahrt.
/// Ergebnis: (Mehrkosten gegenueber `lieferKosten` ohne Verzug, Verzug je Bau in Ticks). Ohne Abbruch (0, 0).
pub fn wegRisiko(erz: &[f64], abbrueche: i32, gebaut: i32, luft: f64, fahrt: f64, convecs: f64, horizont: f64) -> (f64, f64) {
    if abbrueche <= 0 || erz.is_empty() { return (0.0, 0.0); }
    let geduld = 8000.0 + (luft - 15.0).max(0.0) * 150.0;
    let verzug = geduld * abbrueche as f64 / gebaut.max(1) as f64;
    (lieferKosten(erz, fahrt + verzug, convecs, horizont) - lieferKosten(erz, fahrt, convecs, horizont), verzug)
}

/// Bauweise der Basis (op2-ki#9, Plan 01.12.): selbststaendig (eigene Strukturfabrik, ConVec, Earthworker, Kraftwerk),
/// sobald Fahrzeit der ConVecs x anstehendes Bauvolumen `vol` (Lieferkosten) + Risiko der Bausaetze auf dem Weg die Kosten
/// der Selbststaendigkeit uebersteigt; sonst beliefert die Startbasis. Das Bauvolumen kommt aus ihrer Bauwahl (op2-ki#21).
/// PAR zbStruktur: 0 = nie, 1 = nach dieser Rechnung, 2 = immer. Steht ihre Strukturfabrik schon oder ist sie aufgezeichnet:
/// true. Einmal selbststaendig (`s.selbst` 2) bleibt sie es, bis ihre Strukturfabrik verloren geht (sonst kippte die Rechnung
/// nach der Fahrzeugfabrik zurueck, gross_3 Seed 1).
fn bauweise(welt: &mut dyn Welt, z: &mut Zustand, s: &mut Zb, vol: Vec<f64>, wer: &str) -> bool {
    let p = PAR(z.spieler);
    if p.zbStruktur < 0.5 { s.selbst = 1; return false; }
    if p.zbStruktur >= 1.5 || s.selbst == 2 || nahDa(welt, z, s, mapStructureFactory) || nahOffen(z, s, mapStructureFactory) { return true; }
    bauweiseRechnen(welt, z, s, vol, wer)
}

/// Bauweise des Aussenpostens der Mission bei der Gruendung (Groesse 4, op2-ki#9 Stufe 4): dieselbe Rechnung wie danach in
/// seiner Bauwahl (basisWahl), mit dem Bauvolumen, das er gleich braucht: Schmelze, Fahrzeugfabrik, Tuerme, im Modus B
/// (PAR bedarfJeBasis) dazu Nahrung, Wohnen und Medizin fuer seine Leute. Selbststaendig bringt der Konvoi die
/// Strukturfabrik gleich mit.
fn postenLohnt(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, s: &mut Zb) -> bool {
    let p = PAR(z.spieler);
    let sp = z.spieler;
    if p.zbStruktur < 0.5 { s.selbst = 1; return false; }
    if p.zbStruktur >= 1.5 || s.selbst == 2 || nahDa(welt, z, s, mapStructureFactory) { s.selbst = 2; return true; }
    let kosten = |welt: &mut dyn Welt, typ: i32| welt.GetOreCost(typ, sp) as f64;
    let mut erz: Vec<f64> = Vec::new();
    if s.nb > 0 && ![mapCommonOreSmelter, mapRareOreSmelter].iter().any(|&t| nahDa(welt, z, s, t)) { erz.push(kosten(welt, mapCommonOreSmelter)); }
    let tuerme = super::basiswahl::zahlBei(welt, z, mapGuardPost, s.x, s.y, BASIS_UMKREIS);
    for _ in tuerme..(p.zbTuerme as i32) { erz.push(kosten(welt, mapGuardPost) + 450.0); }
    if !nahDa(welt, z, s, mapVehicleFactory) { erz.push(kosten(welt, mapVehicleFactory)); }
    if super::basiswahl::modusB(z) {
        for typ in [mapAgridome, super::planung::wohnTyp(welt, z, l), mapMedicalCenter] {
            if kitMoeglich(welt, z, typ) && super::basiswahl::zahlBei(welt, z, typ, s.x, s.y, BASIS_UMKREIS) == 0 { erz.push(kosten(welt, typ)); }
        }
    }
    bauweiseRechnen(welt, z, s, erz, "Zweite Basis der Mission")
}

/// Die Rechnung der Bauweise (op2-ki#9), fuer die automatische Zweitbasis und den Aussenposten der Mission: `erz` ist ihr
/// anstehendes Bauvolumen in Bau-Reihenfolge; dazu der erwartete Wiederaufbau. Lieferkosten + Risiko > Kosten der
/// Selbststaendigkeit: true. Merkt die Entscheidung in `s.selbst` (1 beliefert, 2 selbststaendig) und meldet jeden Wechsel.
fn bauweiseRechnen(welt: &mut dyn Welt, z: &mut Zustand, s: &mut Zb, mut erz: Vec<f64>, wer: &str) -> bool {
    let p = PAR(z.spieler);
    let sp = z.spieler;
    let kosten = |welt: &mut dyn Welt, typ: i32| welt.GetOreCost(typ, sp) as f64;
    let bedrohung = if s.nr > 0 && s.nr < MAX_BASEN { z.basen[s.nr].bedrohung.clamp(0.0, 1.0) } else { 0.0 };
    let mut stehend = 0.0; let mut bedarf = 0; let mut gebaut = 0;
    for &typ in super::hilfen::GEBAEUDE.iter() {
        let n = welt.PlayerBuildingEnum(sp, typ).into_iter().filter(|&u| { let lo = welt.Location(u);
            (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) <= BASIS_UMKREIS * BASIS_UMKREIS }).count();
        if n > 0 { stehend += n as f64 * kosten(welt, typ); bedarf += n as i32 * welt.GetPowerRequired(typ, sp); gebaut += n as i32; }
    }
    if bedrohung > 0.0 { erz.push(bedrohung * stehend); }
    // Fahrt von daheim (Luftlinie x 1,3 fuer Umwege), ConVecs des Spielers
    // Mitte der Startbasis: in der Basis-Schleife liegen ihre Felder in z.basen[aktive Basis] (basisTauschen), sonst in z;
    // z.basen[0] wird nie gefuellt (bis op2-ki#9 Stufe 4 rechnete die Fahrt darum ab der Kartenecke 0,0)
    let a = basisNr(z);
    let (hx, hy) = if a == 0 { (z.bx, z.by) } else { (z.basen[a].bx, z.basen[a].by) };
    let luft = (((s.x - hx).pow(2) + (s.y - hy).pow(2)) as f64).sqrt();
    let weg = luft * 1.3;
    let fahrt = weg * CV_TICKS_JE_KACHEL;
    let convecs = super::basiswelt::ohneSicht(|| welt.PlayerVehicleEnum(sp)).into_iter().filter(|&u| welt.GetType(u) == mapConVec).count() as f64;
    let liefer = lieferKosten(&erz, fahrt, convecs, p.horizont);
    // Risiko auf dem Weg (op2-ki#25): abgebrochene Auftraege dieser Basis (der Bausatz kam ueber weite oder verwinkelte Wege
    // nicht an) -- jeder Bau wartet im Mittel so viele vergebliche Versuche, wie bisher je stehendem Gebaeude abgebrochen wurden,
    // je die Geduld des Wachhunds lang (bau::bauGruppe: 8000 + 150 je Kachel ueber 15)
    let (wegRisiko, verzug) = wegRisiko(&erz, s.abbrueche, gebaut, luft, fahrt, convecs, p.horizont);
    let summe: f64 = erz.iter().sum();
    let risiko = p.gpRisiko.max(0.0) * bedrohung * summe;
    // Kosten der Selbststaendigkeit: Strukturfabrik, ConVec, Earthworker, ein Kraftwerk fuer ihren Bedarf (mit Strukturfabrik)
    let strom = bedarf + welt.GetPowerRequired(mapStructureFactory, sp);
    let selbst = kosten(welt, mapStructureFactory) + kosten(welt, mapConVec) + kosten(welt, mapEarthworker)
        + if strom > 0 { kosten(welt, mapTokamak) } else { 0.0 }
        + p.gpRisiko.max(0.0) * bedrohung * kosten(welt, mapStructureFactory);
    let lohnt = liefer + risiko + wegRisiko > selbst;
    let neu = if lohnt { 2 } else { 1 };
    if s.selbst != neu {
        s.selbst = neu;
        let weg = if s.abbrueche > 0 { format!(" + Weg-Risiko {:.0} ({} Abbrueche bei {} Gebaeuden, Verzug {:.0} Ticks je Bau)", wegRisiko, s.abbrueche, gebaut, verzug) } else { String::new() };
        melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("{}: {} -- Lieferkosten {:.0} (Bauvolumen {:.0} Erz in {} Bauten, Fahrt {:.0} Ticks, {} ConVecs) + Risiko {:.0}{} {} Selbststaendig {:.0}",
            wer, if lohnt { "selbststaendig" } else { "beliefert" }, liefer, summe, erz.len(), fahrt, convecs, risiko, weg, if lohnt { ">" } else { "<=" }, selbst));
    }
    lohnt
}

/// Kraftwerk der selbststaendigen Basis (eigene Gruppe, Plan op2-ki#9 Strom): deckt sie ihren Strombedarf nicht mit ihren
/// eigenen Kraftwerken, fehlt eins -- (Bedarf, eigener Strom). Belieferte Basen bauen keins (Strom ist spielerweit, die
/// Startbasis traegt ihren Bedarf); verliert sie die Strukturfabrik, bleibt ihr Kraftwerk.
fn kraftwerkFehlt(welt: &mut dyn Welt, z: &Zustand, s: &Zb) -> Option<(i32, i32)> {
    let sp = z.spieler;
    if nahOffen(z, s, mapTokamak) || !kitMoeglich(welt, z, mapTokamak) { return None; }
    // erst mit ihrem ConVec: ohne ihn brach der Wachhund das Kraftwerk jedes Mal nach 8000 Ticks ab (12 grosse Partien)
    if !s.cv.iter().any(|&u| u != 0 && welt.IsLive(u)) { return None; }
    // nach einem Auftrag, der nicht zum Kraftwerk fuehrte (abgebrochen: Strukturfabrik ohne Personal, ConVec verloren), 20 000
    // Ticks warten statt alle 8000 neu (gross_2 Seed 2: 9 Abbrueche hintereinander)
    if s.kraftSeit != 0 && welt.Tick() - s.kraftSeit < 20000 { return None; }
    let r2 = BASIS_UMKREIS * BASIS_UMKREIS;
    let mut bedarf = 0; let mut eigen = 0;
    for &typ in super::hilfen::GEBAEUDE.iter() {
        for u in welt.PlayerBuildingEnum(sp, typ) {
            let lo = welt.Location(u);
            if (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) > r2 { continue; }
            bedarf += welt.GetPowerRequired(typ, sp);
            if matches!(typ, mapTokamak | mapMHDGenerator | mapSolarPowerArray | mapGeothermalPlant) { eigen += KRAFTWERK_STROM; }
        }
    }
    if bedarf <= eigen { None } else { Some((bedarf, eigen)) }
}

/// Mine und Lastwagen der Zweitbasis (Fahrzeuge des Spielers, keine Bauauftraege)
fn zweitFahrzeuge(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, mut s: Zb) -> Zb {
    let sp = z.spieler;
    let t = welt.Tick();
    // Mine: ein freier Robo-Miner des Spielers an ihre Bake (sie hat keine eigenen Fahrzeuge), sonst einen bauen lassen
    let bl = welt.Location(s.bake);
    // der zuletzt geschickte Robo-Miner ist noch unterwegs (weite Wege: frueher schickte sie nach 3000 Ticks den naechsten,
    // gross_1 Seed 1 zwei an dieselbe Bake, op2-ki#9)
    let unterwegs = s.rm != 0 && welt.IsLive(s.rm) && welt.GetType(s.rm) == mapRoboMiner && t - s.minerSeit < 20000
        && (welt.IsBusy(s.rm) || welt.GetCurAction(s.rm) != moDone);
    if s.bake != 0 && welt.IsLive(s.bake) && !mineAuf(welt, bl) && t - s.minerSeit > 3000 && !unterwegs {
        let typ = if welt.GetOreType(s.bake) == 1 { mapRareOreMine } else { mapCommonOreMine };
        let alle = super::basiswelt::ohneSicht(|| welt.PlayerVehicleEnum(sp));
        let frei = |welt: &mut dyn Welt, u: Id| welt.GetType(u) == mapRoboMiner && !welt.IsBusy(u) && welt.GetCurAction(u) == moDone;
        // zuerst der fuer sie bestellte (neu seit dem Auftrag), sonst ein freier, den keine andere Basis bestellt hat
        let bestellt = if s.rmWarte > 0 { alle.iter().copied().find(|&u| frei(welt, u) && bestandNeu(sp, s.k, 3, u)) } else { None };
        let za = Zuordnung::von(z);
        let miner = bestellt.or_else(|| alle.iter().copied().find(|&u| frei(welt, u) && za.eigen(u).is_none() && za.bestellt(mapRoboMiner, u).is_none()));
        if let Some(m) = miner {
            let ecke = super::erz::minenEcke(welt, z, bl); welt.DoBuild(m, typ, ecke);
            s.minerSeit = t; s.rm = m; s.rmWarte = 0;
            let (bx2, by2) = (edX(welt, z, bl), edY(welt, z, bl));
            melde(welt, z, "zweitbasis", typ, bx2, by2, &format!("Robo-Miner {} baut die Mine der Zweitbasis", m));
        } else if fahrzeugErz(welt, z, l, &s, mapRoboMiner) {
            // nach dem Auftrag gehoert der naechste neue Robo-Miner ihr (Zuordnung::bestellt), hoechstens 20 000 Ticks lang
            if s.rmWarte == 0 || t - s.rmWarte > 20000 { bestandMerken(welt, sp, s.k, 3); s.rmWarte = t; }
            match zweitFabrik(welt, z, &s, mapRoboMiner) {
                Some(v) => {
                    welt.DoProduce(v, mapRoboMiner, mapNone);
                    s.minerSeit = t;
                    melde(welt, z, "zweitbasis", mapRoboMiner, s.x, s.y, "Robo-Miner fuer die Zweitbasis in Auftrag (naechste Fabrik)");
                }
                // Wunsch an die Startbasis; danach warten wie nach einem eigenen Auftrag (der Wunsch erlischt mit dem Auftrag)
                None => { super::anmeldung::fahrzeugWuenschen(welt, z, mapRoboMiner, s.x, s.y); s.minerSeit = t; }
            }
        }
    }
    // Lastwagen fuer ihre Routen: fehlt einer und ist keiner frei, einen bauen lassen (in ihrer Fabrik, sonst in einer der
    // Startbasis) -- die Startbasis zaehlt die Routen aller Basen nur grob (Engpass), Seltenerz-Routen gar nicht
    if l.erz >= welt.GetOreCost(mapCargoTruck, sp) {
        let mut fehlt = 0;
        for i in 0..MAX_MINEN { if z.minenId[i] != 0 && z.schmelzeId[i] != 0 { fehlt += (super::erz::lastwagenSoll(welt, z, i as i32) - welt.TotalUnitCount(z.minenGruppe[i])).max(0); } }
        for i in 0..2 { if z.seltenMineId[i] != 0 && z.seltenSchmelzeId[i] != 0 { fehlt += (2 - welt.TotalUnitCount(z.seltenGruppe[i])).max(0); } }
        if fehlt > 0 {
            let frei = super::erz::lkwKandidaten(welt, z, sp).into_iter().any(|u| welt.IsLive(u) && !welt.IsBusy(u) && !super::erz::lastwagenVergeben(welt, z, u));
            // op2-ki#27: auch das Seltenerz (mit Tech 5317 kostet er 100) -- fehlt es, meldet bezahlbar den Bedarf
            if !frei && fahrzeugErz(welt, z, l, &s, mapCargoTruck) {
                match zweitFabrik(welt, z, &s, mapCargoTruck) {
                    Some(v) if t - s.lkwSeit > 2000 => {
                        welt.DoProduce(v, mapCargoTruck, mapNone); s.lkwSeit = t;
                        melde(welt, z, "zweitbasis", mapCargoTruck, s.x, s.y, &format!("Lastwagen fuer die Routen der Zweitbasis in Auftrag ({} fehlen)", fehlt));
                    }
                    Some(_) => {}
                    None if t - s.lkwSeit > 2000 => { super::anmeldung::fahrzeugWuenschen(welt, z, mapCargoTruck, s.x, s.y); s.lkwSeit = t; }
                    None => {}
                }
            }
        }
    }
    s
}

/// Fabrik mit der kuerzesten Lieferzeit zu ihr (gemeinsamer Pool, anmeldung::fabrikFuer, op2-ki#9 Stufe 2), wenn sie gerade
/// frei ist -- sonst baut die Startbasis auf Wunsch (anmeldung::fahrzeugWuenschen) in derselben Fabrik nach deren Auftrag.
/// Vorher nahm sie irgendeine freie Fabrik des Spielers, auch die am anderen Ende der Karte.
fn zweitFabrik(welt: &mut dyn Welt, z: &Zustand, s: &Zb, typ: i32) -> Option<Id> {
    match super::anmeldung::fabrikFuer(welt, z, typ, s.x, s.y) { Some((v, true)) => Some(v), _ => None }
}

/// Steht (oder entsteht) ein Gebaeude der Sorte im Umkreis der Basis?
fn nahDa(welt: &mut dyn Welt, z: &Zustand, s: &Zb, typ: i32) -> bool {
    welt.PlayerBuildingEnum(z.spieler, typ).into_iter().any(|u| { let lo = welt.Location(u); (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) <= BASIS_UMKREIS * BASIS_UMKREIS })
}
/// Fertiges Gebaeude der Sorte im Umkreis (nicht im Bau): seine Nummer
fn nahFertig(welt: &mut dyn Welt, z: &Zustand, s: &Zb, typ: i32) -> Option<Id> {
    welt.PlayerBuildingEnum(z.spieler, typ).into_iter().find(|&u| { let lo = welt.Location(u);
        (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) <= BASIS_UMKREIS * BASIS_UMKREIS && welt.GetCurAction(u) != moObjWait })
}
/// Aufgezeichneter, noch nicht stehender Platz der Sorte im Umkreis (typ 0: irgendeiner)
fn nahOffen(z: &Zustand, s: &Zb, typ: i32) -> bool {
    (0..z.anzahlPlaetze.max(0) as usize).any(|i| { let q = z.plaetze[i];
        (typ == 0 || q.typ as i32 == typ) && (q.zustand == P_FAHRT || q.zustand == P_BAUT) && (q.x0 as i32 - s.x).pow(2) + (q.y0 as i32 - s.y).pow(2) <= BASIS_UMKREIS * BASIS_UMKREIS })
}

/// Einheit aus der Gruppe der Hauptbasis in die der zweiten Basis holen
fn holen(welt: &mut dyn Welt, z: &Zustand, s: &Zb, u: Id) {
    if z.bauAn != 0 && inGruppe(welt, z.bau, u) { welt.RemoveUnit(z.bau, u); }
    let g = if s.nr > 0 { basisGruppe(z, s.nr) } else { s.gruppe };
    if g != 0 { welt.TakeUnit(g, u); }
}

/// Earthworker der zweiten Basis: einen freien holen (die Hauptbasis behaelt einen), sonst daheim einen bauen lassen
fn earthworkerPflegen(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, s: &mut Zb) {
    let t = welt.Tick();
    if s.ew != 0 && welt.IsLive(s.ew) && welt.GetType(s.ew) == mapEarthworker { return; }
    s.ew = 0;
    // der eigens gebaute (Nummer hoeher als beim Auftrag, in keiner Gruppe der Hauptbasis)
    if s.ewWarte > 0 {
        let neu = welt.PlayerVehicleEnum(z.spieler).into_iter().find(|&u| welt.GetType(u) == mapEarthworker && bestandNeu(z.spieler, s.k, 2, u) && !gehoertBasis(z, u)
            && !(z.bauAn != 0 && inGruppe(welt, z.bau, u)));
        if let Some(u) = neu {
            s.ew = u; s.ewWarte = 0;
            if s.phase >= 5 { holen(welt, z, s, u); }
            melde(welt, z, "zweitbasis", mapEarthworker, s.x, s.y, &format!("Earthworker {} gehoert der zweiten Basis", u));
            return;
        }
    }
    if (s.ewWarte == 0 || t - s.ewSeit > 8000) && fahrzeugErz(welt, z, l, s, mapEarthworker) {
        // Fabrik mit der kuerzesten Lieferzeit zu ihr, wenn frei (op2-ki#9 Stufe 2; vorher die erste freie daheim)
        let vf = match super::anmeldung::fabrikFuer(welt, z, mapEarthworker, s.x, s.y) { Some((v, true)) => Some(v), _ => None };
        if let Some(v) = vf {
            s.ewWarte = hoechsteEinheit(welt).max(1); bestandMerken(welt, z.spieler, s.k, 2);
            welt.DoProduce(v, mapEarthworker, mapNone); s.ewSeit = t;
            melde(welt, z, "zweitbasis", mapEarthworker, s.x, s.y, "Earthworker fuer die zweite Basis in Auftrag");
        }
    }
}

/// Missionsmodus, unabhaengige zweite Basis (Groesse 4, Nutzer 2026-11-22): Kommandozentrale und Strukturfabrik kommen als
/// Bausaetze von daheim, dazu ein Earthworker. Danach baut die Basis mit eigener BuildingGroup (ihre Strukturfabrik, zwei
/// ConVecs, der Earthworker) selbst: Kraftwerk, Schmelze, Fahrzeugfabrik, Mine mit Lastwagen, Tuerme; Roehren und
/// Zugangsmauern in ihrem Umkreis gehen ueber gruppeAm an sie. Phasen: 0 warten, 1 Kommandozentrale unterwegs,
/// 2 Strukturfabrik unterwegs, 3 selbststaendig.
fn basisSchritt(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, mut s: Zb) -> Zb {
    let t = welt.Tick();
    let p = z.spieler;
    let warte = |welt: &mut dyn Welt, z: &mut Zustand, s: &mut Zb, txt: String| {
        if t - s.gemeldet >= 6000 { s.gemeldet = t; melde(welt, z, "zweitbasis", mapCommandCenter, s.x, s.y, &txt); }
    };
    // Earthworker: beliefert baut der der Startbasis ihre Roehren (Plan op2-ki#9), selbststaendig hat sie einen eigenen
    if s.phase >= 1 && s.gruppe != 0 { earthworkerPflegen(welt, z, l, &mut s); }
    match s.phase {
        0 => {
            if angriffLaeuft(welt, z) { warte(welt, z, &mut s, format!("Zweite Basis wartet: Angriff auf die Basis (Bedrohung {})", z.bedrohung)); return s; }
            if !postenAmZug(p, s.k) { warte(welt, z, &mut s, "Zweite Basis wartet: ein frueherer Befehl wird zuerst gegruendet (nacheinander, op2-ki#24)".into()); return s; }
            // Bauweise (op2-ki#9 Stufe 4): einmal bei der Gruendung entscheiden -- selbststaendig bringt der Konvoi die
            // Strukturfabrik gleich mit (Variante 2), beliefert nur die Kommandozentrale
            if s.selbst == 0 { postenLohnt(welt, z, l, &mut s); }
            let beliefert = s.selbst == 1;
            let kosten = welt.GetOreCost(mapCommandCenter, p) + if beliefert { 0 } else { welt.GetOreCost(mapStructureFactory, p) };
            if l.erz < kosten { warte(welt, z, &mut s, format!("Zweite Basis wartet auf Erz: {} von {}", l.erz, kosten)); return s; }
            // op2-ki#26: die ConVecs fuer die Bausaetze kosten (mit Tech 5317) Seltenerz -- ohne es kaeme keiner
            let sel = convecSelten(welt, p, &s);
            if l.selten < sel { seltenFehlt(p, t, sel); warte(welt, z, &mut s, format!("Zweite Basis wartet auf Seltenerz: die ConVecs fuer die Bausaetze kosten {}, vorhanden {}", sel, l.selten)); return s; }
            if beliefert {
                s.phase = 1; s.seit = t;
                melde(welt, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweite Basis (beliefert): Bausatz der Kommandozentrale in Auftrag (Erz vorgemerkt); den Rest liefert die Startbasis");
                return s;
            }
            if s.gruppe == 0 {
                // die eigene Gruppe gleich anlegen (Auftraege im Umkreis gehen ab jetzt an sie); ihre Einheiten kommen erst am
                // Ort hinein -- die Wegsuche des Spiels findet ueber so weite Strecken keinen Weg, der Konvoi faehrt in Etappen
                let g = welt.CreateBuildingGroup(p);
                let (mut rx, mut ry) = (s.x, s.y + 6);
                freierWarteplatz(welt, z, &mut rx, &mut ry, 2, false);
                let (a, b) = (engine(welt, z, rx - 3, ry - 1), engine(welt, z, rx + 3, ry + 2));
                welt.SetRect(g, Rect::new(a, b));
                welt.SetTargCount(g, mapEarthworker, mapNone, 1);
                s.gruppe = g;
                if s.nr > 0 { z.basen[s.nr].bau = g; z.basen[s.nr].bauAn = 1; }
            }
            s.phase = 1; s.seit = t;
            melde(welt, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweite Basis: Bausaetze fuer Kommandozentrale und Strukturfabrik in Auftrag (Erz vorgemerkt)");
        }
        1 => {
            // beide Bausaetze laden: Kommandozentrale in ConVec 1, Strukturfabrik in ConVec 2
            // nacheinander (eine Strukturfabrik, ein Dock): erst die Kommandozentrale, dann die Strukturfabrik; beim Laden kurz
            // takten, damit der fertige Bausatz gleich umgeladen wird
            s.naechste = t + 40;
            let a = kitLaden(welt, z, l, &mut s, 0, mapCommandCenter);
            let b = a && (s.selbst == 1 || kitLaden(welt, z, l, &mut s, 1, mapStructureFactory));
            if a && b {
                s.phase = 2; s.seit = t;
                melde(welt, z, "zweitbasis", mapConVec, s.x, s.y, &format!("Zweite Basis: Konvoi faehrt los (ConVecs {} und {}, Earthworker {})", s.cv[0], s.cv[1], s.ew));
            }
        }
        2 => {
            let mut fz: Vec<Id> = vec![s.cv[0]];
            if s.cv[1] != 0 { fz.push(s.cv[1]); }
            if s.ew != 0 { fz.push(s.ew); }
            if konvoi(welt, z, s.k, 0, &fz, (s.x, s.y + 3)) {
                melde(welt, z, "zweitbasis", mapConVec, s.x, s.y, &format!("Zweite Basis: Konvoi angekommen nach {} Ticks", t - s.seit));
                s.phase = 3; s.seit = t;
            }
        }
        3 | 4 => {
            // am Ort bauen: erst die Kommandozentrale, dann die Strukturfabrik (sie braucht den Anschluss)
            let (typ, c) = if s.phase == 3 { (mapCommandCenter, s.cv[0]) } else { (mapStructureFactory, s.cv[1]) };
            if let Some(u) = nahFertig(welt, z, &s, typ) {
                melde(welt, z, "zweitbasis", typ, s.x, s.y, &format!("Zweite Basis: {} steht", bauName(typ)));
                if typ == mapStructureFactory { s.sf = u; }
                s.phase += 1; s.seit = t; s.px = -1;
                if s.phase == 4 && s.selbst == 1 {
                    // beliefert: keine Strukturfabrik; ihr ConVec geht an die Startbasis zurueck (deren Gruppe nimmt ihn auf),
                    // ihre Bauliste laeuft ab jetzt mit der Gruppe der Startbasis (geteilt, wie die Zweitbasis)
                    s.phase = 5; s.cv = [0; 2]; s.cvWarte = [0; 2];
                    if s.nr > 0 { z.basen[s.nr].bau = z.bau; z.basen[s.nr].bauAn = z.bauAn; z.basen[s.nr].gruendung = 1; }
                    s.bauNaechste = t;
                    melde(welt, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweite Basis beliefert: baut mit der Gruppe der Startbasis, bis sich eine eigene Strukturfabrik lohnt");
                    return s;
                }
                if s.phase == 5 {
                    // selbststaendig: Strukturfabrik, ConVecs und Earthworker in die eigene Gruppe; ab jetzt laufen ihre Bereiche
                    // (Bau mit ihrer Bauliste, Erzrouten, Reparatur, Roehren) in der Basis-Schleife
                    let units = [s.sf, s.cv[0], s.cv[1], s.ew];
                    for &u in units.iter() { if u != 0 && welt.IsLive(u) { holen(welt, z, &s, u); } }
                    if s.nr > 0 { z.basen[s.nr].gruendung = 1; }
                    s.bauNaechste = t;
                    melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("Zweite Basis selbststaendig: eigene BuildingGroup mit Strukturfabrik {}, ConVecs {} und {}, Earthworker {}", s.sf, s.cv[0], s.cv[1], s.ew));
                }
                return s;
            }
            if nahDa(welt, z, &s, typ) { return s; }   // im Bau
            if c == 0 || !welt.IsLive(c) || welt.GetCargo(c) != typ {
                // Bausatz verloren (ConVec zerstoert): neu
                s.phase = 1; s.seit = t;
                melde(welt, z, "zweitbasis", typ, s.x, s.y, &format!("Zweite Basis: Bausatz {} verloren -- neu", bauName(typ)));
                return s;
            }
            if s.px < 0 || t - s.seit > 3000 {
                let Some((qx, qy)) = amOrtBauen(welt, z, &s, typ, c) else { warte(welt, z, &mut s, format!("Zweite Basis: kein Platz fuer {}", bauName(typ))); return s; };
                s.px = qx; s.py = qy; s.seit = t;
            }
        }
        // selbststaendig: ihre Bereiche laufen in der Basis-Schleife (postenBau als Bauliste)
        _ => {}
    }
    s
}

/// Bausatz `typ` auf ConVec `c` am Ort der Basis bauen (Gruendung des Aussenpostens, Konvoi der Strukturfabrik op2-ki#25):
/// Platz am Ort (ohne den Bebauungsplan der Hauptbasis) in den Bauplaetzen der Basis -- ein frueherer Platz `s.px/s.py` ohne
/// Erfolg wird gesperrt --, dann der Bau an der Ecke rechts unten. Ergebnis: der Platz (oben links) oder None (kein Platz).
fn amOrtBauen(welt: &mut dyn Welt, z: &mut Zustand, s: &Zb, typ: i32, c: Id) -> Option<(i32, i32)> {
    let t = welt.Tick();
    let (px, py) = (s.px, s.py);
    let (sx, sy) = (s.x, s.y);
    let platz = mitBasis(z, s.nr, |z| {
        if px >= 0 { // erster Versuch ohne Erfolg: Platz freigeben, anderer Platz
            if let Some(q) = (0..z.anzahlPlaetze.max(0) as usize).find(|&i| z.plaetze[i].x0 as i32 == px && z.plaetze[i].y0 as i32 == py && z.plaetze[i].typ as i32 == typ) { z.plaetze[q].zustand = P_GESPERRT; }
        }
        let (bx, by) = (z.bx, z.by);
        super::planung::ohnePlan(true);
        z.bx = sx; z.by = sy;
        let i = platzWaehlen(welt, z, typ);
        z.bx = bx; z.by = by;
        super::planung::ohnePlan(false);
        if i < 0 { return None; }
        let iu = i as usize;
        // nur in ihrem Umkreis (op2-ki#27, cAuto26Selten: die Strukturfabrik von Posten 2 kam an einen Stutzen von
        // Posten 1, 41 Kacheln weiter -- der Bausatz war weg, die Basis bestellte ihn endlos neu)
        let (qx, qy) = (z.plaetze[iu].x0 as i32, z.plaetze[iu].y0 as i32);
        if (qx - sx).pow(2) + (qy - sy).pow(2) > BASIS_UMKREIS * BASIS_UMKREIS { z.plaetze[iu].zustand = P_GESPERRT; return None; }
        z.plaetze[iu].zustand = P_FAHRT; z.plaetze[iu].seit = t;
        Some((z.plaetze[iu].x0 as i32, z.plaetze[iu].y0 as i32))
    });
    let (qx, qy) = platz?;
    let g = grundflaeche(welt, typ);
    let ecke = engine(welt, z, qx + g.w, qy + g.h);
    welt.DoBuild(c, typ, ecke);
    melde(welt, z, "bau", typ, qx, qy, &format!("Zweite Basis: ConVec {} baut {} (Platz {}x{} bei {},{})", c, bauName(typ), g.w, g.h, qx, qy));
    Some((qx, qy))
}

/// ConVec, der die Strukturfabrik per Konvoi gebracht hat (op2-ki#25): gehoert ab der eigenen Gruppe als ihr ConVec dazu
fn mitgebracht(welt: &mut dyn Welt, s: &Zb) -> Id {
    let c = s.cv[1];
    if s.liefer == 0 && c != 0 && welt.IsLive(c) && welt.GetType(c) == mapConVec { c } else { 0 }
}

/// Wie lange (Ticks) der Konvoi der Strukturfabrik hoechstens braucht, bevor die Basis neu rechnet (op2-ki#25)
const LIEFER_GEDULD: i32 = 60000;

/// Strukturfabrik der selbststaendigen Basis per Konvoi in Etappen (op2-ki#25): laeuft im Schritt der Startbasis (platzSchritt,
/// dort steht die Strukturfabrik, die den Bausatz baut). Wie die Gruendung des Aussenpostens: eigener ConVec (2) holt den
/// Bausatz daheim (kitLaden), faehrt in Etappen entlang der Route (konvoi), baut am Ort (amOrtBauen). Steht sie, uebernimmt
/// die Basis sie mit dem ConVec in ihre eigene Gruppe (zweitGruppe bzw. postenSchritt). Bausatz unterwegs verloren: neu laden;
/// nach LIEFER_GEDULD Ticks ohne Erfolg: aufgeben (zaehlt als Abbruch, die Basis rechnet die Bauweise neu).
fn lieferSchritt(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, s: &mut Zb) {
    let t = welt.Tick();
    if nahFertig(welt, z, s, mapStructureFactory).is_some() {
        melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("Strukturfabrik per Konvoi steht nach {} Ticks", t - s.lieferSeit));
        s.liefer = 0; s.px = -1; return;
    }
    if t - s.lieferSeit > LIEFER_GEDULD {
        melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("Strukturfabrik per Konvoi kam nach {} Ticks nicht an -- neu rechnen", t - s.lieferSeit));
        s.liefer = 0; s.px = -1; s.cv[1] = 0; s.cvWarte[1] = 0; s.abbrueche += 1;
        // die Rechnung der Bauweise neu (sonst haftet "selbststaendig" bis die Strukturfabrik steht)
        if s.gruppe == 0 { s.selbst = 0; }
        return;
    }
    let c = s.cv[1];
    let traegt = c != 0 && welt.IsLive(c) && welt.GetCargo(c) == mapStructureFactory;
    match s.liefer {
        1 => {
            if kitLaden(welt, z, l, s, 1, mapStructureFactory) {
                s.liefer = 2;
                melde(welt, z, "zweitbasis", mapConVec, s.x, s.y, &format!("Strukturfabrik per Konvoi: ConVec {} faehrt los", s.cv[1]));
            }
        }
        2 => {
            if !traegt { s.liefer = 1; melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, "Strukturfabrik per Konvoi: Bausatz verloren -- neu"); return; }
            if konvoi(welt, z, s.k, 1, &[c], (s.x, s.y + 3)) {
                melde(welt, z, "zweitbasis", mapConVec, s.x, s.y, &format!("Strukturfabrik per Konvoi: angekommen nach {} Ticks", t - s.lieferSeit));
                s.liefer = 3; s.px = -1;
            }
        }
        _ => {
            if nahDa(welt, z, s, mapStructureFactory) { return; }   // im Bau
            if !traegt { s.liefer = 1; s.px = -1; melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, "Strukturfabrik per Konvoi: Bausatz verloren -- neu"); return; }
            if s.px < 0 || t - s.kitSeit[1] > 3000 {
                match amOrtBauen(welt, z, s, mapStructureFactory, c) {
                    Some((qx, qy)) => { s.px = qx; s.py = qy; s.kitSeit[1] = t; }
                    None => { if t - s.gemeldet >= 6000 { s.gemeldet = t; melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, "Strukturfabrik per Konvoi: kein Platz am Ort"); } }
                }
            }
        }
    }
}

/// Bauliste des selbststaendigen Aussenpostens (Basis-Art BASIS_POSTEN, Bereich Bau auf Stufe Halten): laeuft in der
/// Basis-Schleife mit der Basis im Zustand (z.bx = ihre Mitte, z.bau = ihre Gruppe, z.plaetze = ihre Plaetze) und sieht nur
/// ihre Einheiten. Kraftwerk, Schmelze, Fahrzeugfabrik, Mine (Robo-Miner) und Lastwagen, Wache, Tuerme, dann ihr Leben.
/// Je 400 Ticks ein Schritt, hoechstens ein Auftrag, und erst wenn keiner offen ist (die Gruppe baut nacheinander).
pub fn postenBau(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
    let nr = basisNr(z);
    let zw = z.basen[nr].zweit;
    if nr == 0 || zw <= 0 { return; }
    let k = (zw - 1) as usize;
    let mut s = zb(z.spieler, k);
    let t = welt.Tick();
    if s.groesse != 4 || s.phase < 5 || t < s.bauNaechste { return; }
    s.bauNaechste = t + 400;
    // die Gruppe der Basis (nach einem Abbruch legt bauGruppe eine neue an); beliefert (gruppe 0) baut sie mit der der Startbasis
    if s.gruppe != 0 { s.gruppe = z.bau; }
    let s2 = postenSchritt(welt, z, l, s);
    setze(z.spieler, k, s2);
}

fn postenSchritt(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, mut s: Zb) -> Zb {
    let t = welt.Tick();
    let p = z.spieler;
    let warte = |welt: &mut dyn Welt, z: &mut Zustand, s: &mut Zb, txt: String| {
        if t - s.gemeldet >= 6000 { s.gemeldet = t; melde(welt, z, "zweitbasis", mapCommandCenter, s.x, s.y, &txt); }
    };
    // Einheiten nachfuehren
    if s.sf != 0 && !welt.IsLive(s.sf) { s.sf = 0; }
    if s.sf == 0 { if let Some(sf) = nahFertig(welt, z, &s, mapStructureFactory) { s.sf = sf; } }   // die Gruppe der Basis nimmt sie auf (bauGruppe)
    if s.vf != 0 && !welt.IsLive(s.vf) { s.vf = 0; }
    if s.vf == 0 { if let Some(vf) = nahFertig(welt, z, &s, mapVehicleFactory) { s.vf = vf; } }
    // die Hauptbasis hatte sie stillgelegt, bevor sie hierher gehoerte (Mission cm03: kein Robo-Miner, keine Mine)
    if s.vf != 0 && t % 2000 < 400 && welt.GetCurAction(s.vf) == moDone && !welt.IsBusy(s.vf) && !welt.HasWorkers(s.vf) { welt.DoUnIdle(s.vf); }
    for i in 0..2 { if s.cv[i] != 0 && !welt.IsLive(s.cv[i]) { s.cv[i] = 0; } }
    // Bauweise (op2-ki#9 Stufe 4): Strukturfabrik verloren -- eigene Gruppe aufloesen, wieder beliefert (wie die Zweitbasis,
    // zweitGruppe); bisher stand die Basis dann ohne Strukturfabrik in ihrer leeren Gruppe
    if s.gruppe != 0 && s.sf == 0 && !nahDa(welt, z, &s, mapStructureFactory) {
        if z.bauAn != 0 { let g = z.bau; welt.Destroy(g); }
        z.bauAn = 0;
        for i in 0..z.anzahlPlaetze.max(0) as usize { if z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT { z.plaetze[i].zustand = P_FREI; } }
        s.gruppe = 0; s.selbst = 1; s.cv = [0; 2]; s.ew = 0; s.cvWarte = [0; 2]; s.ewWarte = 0;
        melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, "Zweite Basis: Strukturfabrik verloren -- eigene BuildingGroup aufgeloest, wieder beliefert von der Startbasis");
        return s;
    }
    // beliefert: steht ihre Strukturfabrik (von der Startbasis geliefert), wird sie selbststaendig -- eigene Gruppe mit ihr
    if s.gruppe == 0 && !nahOffen(z, &s, 0) {
        if let Some(sf) = nahFertig(welt, z, &s, mapStructureFactory).filter(|&sf| super::bau::bereit(welt, sf)) {
            let g = welt.CreateBuildingGroup(p);
            let (mut rx, mut ry) = (s.x, s.y + 6);
            freierWarteplatz(welt, z, &mut rx, &mut ry, 2, false);
            let (a, b) = (engine(welt, z, rx - 3, ry - 1), engine(welt, z, rx + 3, ry + 2));
            welt.SetRect(g, Rect::new(a, b));
            welt.SetTargCount(g, mapEarthworker, mapNone, 1);
            welt.TakeUnit(g, sf);
            z.bau = g; z.bauAn = 1;
            let mit = mitgebracht(welt, &s);
            s.gruppe = g; s.sf = sf; s.selbst = 2; s.cv = [mit, 0]; s.ew = 0; s.cvWarte = [0; 2]; s.ewWarte = 0;
            if mit != 0 { welt.TakeUnit(g, mit); }
            melde(welt, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("Zweite Basis selbststaendig: eigene BuildingGroup mit Strukturfabrik {} (Warteplatz {},{})", sf, rx, ry));
            return s;
        }
    }
    // selbststaendig ohne ConVec (der Konvoi brachte zwei; spaeter selbststaendig oder beide verloren): einen bestellen
    if s.gruppe != 0 && postenConVec(welt, z, l, &mut s) { return s; }
    // Zustand alle 6000 Ticks in die Spur
    if t % 6000 < 400 {
        let b = s.baken[..s.nb].first().copied().unwrap_or(0);
        let bl = welt.Location(b); let (bx, by) = (edX(welt, z, bl), edY(welt, z, bl));
        let (m, tk) = (mineAuf(welt, bl), nahDa(welt, z, &s, mapTokamak));
        let ot = welt.GetOreType(b);
        melde(welt, z, "zweitbasis", mapNone, s.x, s.y, &format!("Zweite Basis Stand: Bake {} bei {},{} Sorte {} Mine {} | Tokamak {} | Fabrik {} Miner {} | offen {}", b, bx, by, ot, m, tk, s.vf, s.rm, nahOffen(z, &s, 0)));
    }
    // je Schritt hoechstens ein Auftrag, und erst wenn keiner offen ist (die Gruppe baut nacheinander)
    if nahOffen(z, &s, 0) { return s; }
    // Bauwahl je Basis aus ihrer Lage (op2-ki#21): Kraftwerk, Schmelze, Struktur-/Fahrzeugfabrik, Tuerme, Garage, Spinnenfabrik,
    // im Modus B ihr Leben -- statt der festen Bauliste; wartet sie auf Erz fuer den wichtigsten Bedarf, in diesem Schritt nichts sonst
    let (s2, w) = basisWahl(welt, z, l, s, PAR(p).zbWache > 0.0);
    s = s2;
    if w != Wahl::Nichts { return s; }
    let bake = s.baken[..s.nb].iter().copied().find(|&b| welt.IsLive(b));
    // Mine: Robo-Miner aus der eigenen Fabrik an die Bake
    if let Some(b) = bake {
        let bl = welt.Location(b);
        let st = if welt.GetOreType(b) == 1 { mapRareOreSmelter } else { mapCommonOreSmelter };
        let schmelzeDa = nahFertig(welt, z, &s, st).is_some();
        if schmelzeDa && !mineAuf(welt, bl) {
            let typ = if welt.GetOreType(b) == 1 { mapRareOreMine } else { mapCommonOreMine };
            if s.rm != 0 && (!welt.IsLive(s.rm) || welt.GetType(s.rm) != mapRoboMiner) { s.rm = 0; }
            if s.rm == 0 {
                // ein neuer Robo-Miner an der eigenen Fabrik
                s.rm = welt.PlayerVehicleEnum(p).into_iter().find(|&u| welt.GetType(u) == mapRoboMiner && !welt.IsBusy(u) && welt.GetCurAction(u) == moDone && !gehoertBasis(z, u) && {
                    let lo = welt.Location(u); (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) <= BASIS_UMKREIS * BASIS_UMKREIS }).unwrap_or(0);
            }
            if s.rm != 0 {
                if t - s.minerSeit > 3000 && !welt.IsBusy(s.rm) {
                    let ecke = super::erz::minenEcke(welt, z, bl); welt.DoBuild(s.rm, typ, ecke); s.minerSeit = t;
                    let (mx, my) = (edX(welt, z, bl), edY(welt, z, bl));
                    melde(welt, z, "zweitbasis", typ, mx, my, &format!("Robo-Miner {} baut die Mine der zweiten Basis", s.rm));
                }
            } else if s.vf != 0 && !welt.IsBusy(s.vf) && t - s.minerSeit > 3000 && fahrzeugErz(welt, z, l, &s, mapRoboMiner) {
                welt.DoProduce(s.vf, mapRoboMiner, mapNone); s.minerSeit = t;
                melde(welt, z, "zweitbasis", mapRoboMiner, s.x, s.y, "Robo-Miner in der Fabrik der zweiten Basis");
            }
            return s;
        }
        // Lastwagen: zwei aus der eigenen Fabrik, sobald die Mine steht
        let eigene = [mapCommonOreMine, mapRareOreMine].iter().any(|&mt| welt.PlayerBuildingEnum(p, mt).into_iter().any(|m| { let ml = welt.Location(m); ml.x == bl.x && ml.y == bl.y }));
        if mineAuf(welt, bl) && !eigene { warte(welt, z, &mut s, "Zweite Basis: auf ihrer Bake steht eine fremde Mine".into()); }
        if eigene && s.vf != 0 && !welt.IsBusy(s.vf) && t - s.lkwSeit > 2000 {
            let n = welt.PlayerVehicleEnum(p).into_iter().filter(|&u| welt.GetType(u) == mapCargoTruck && {
                let lo = welt.Location(u); (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) <= BASIS_UMKREIS * BASIS_UMKREIS }).count();
            if n < 2 && fahrzeugErz(welt, z, l, &s, mapCargoTruck) {
                welt.DoProduce(s.vf, mapCargoTruck, mapNone); s.lkwSeit = t;
                melde(welt, z, "zweitbasis", mapCargoTruck, s.x, s.y, &format!("Lastwagen {} in der Fabrik der zweiten Basis", n + 1));
                return s;
            }
        }
    }
    // Wache (Nutzer 2026-11-22: "die 2. Basis hatte keinerlei Fahrzeuge zur Verteidigung"): eigene Kampffahrzeuge aus der
    // eigenen Fabrik, bestes Fahrgestell und Waffe wie die Hauptbasis (aufstieg), vier -- sechs unter Bedrohung
    if PAR(p).zbWache > 0.0 && s.vf != 0 && welt.IsLive(s.vf) && nahFertig(welt, z, &s, mapVehicleFactory).is_some() {
        if s.wache == 0 {
            s.wache = welt.CreateFightGroup(p);
            let r = 6;
            let (a, b) = (engine(welt, z, s.x - r, s.y - r), engine(welt, z, s.x + r, s.y + r));
            welt.SetRect(s.wache, Rect::new(a, b));
            welt.DoGuardRect(s.wache);
        }
        let mut drin: Vec<Id> = welt.GroupEnumerator(s.wache).into_iter().filter(|&u| welt.IsLive(u)).collect();
        drin.dedup();
        // neue Kampffahrzeuge an der Basis ohne Gruppe aufnehmen
        for u in welt.PlayerVehicleEnum(p) {
            if drin.contains(&u) || !welt.IsLive(u) || !kaempfer(welt, u) || welt.GetCurAction(u) != moDone { continue; }
            let lo = welt.Location(u);
            if (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) > 144 { continue; }
            if [z.wache, z.sammel, z.angriff, z.angriff2, z.eingreif].iter().any(|&g| g != 0 && inGruppeG(welt, g, u)) { continue; }
            welt.TakeUnit(s.wache, u); drin.push(u);
            let ut = welt.GetType(u);
            melde(welt, z, "zweitbasis", ut, s.x, s.y, &format!("Wache der zweiten Basis: Fahrzeug {} ({} von ihr)", u, drin.len()));
        }
        let soll = (if z.bedrohung >= 50 { PAR(p).zbWacheDruck } else { PAR(p).zbWache }).max(0.0) as usize;
        if drin.len() < soll && !welt.IsBusy(s.vf) && welt.GetCurAction(s.vf) == moDone && t - s.wacheSeit > 1500 {
            let fz = { let f = fahrgestellWahl(welt, z, l.selten); if f == 0 { mapLynx } else { f } };
            let fs = welt.GetRareOreCost(fz, p);
            let w = waffeWahl(welt, z, fz, l.selten - fs);
            let k = welt.GetOreCost(fz, p) + welt.GetOreCost(w, p);
            if einheitErforscht(welt, z, fz) && l.erz >= k {
                welt.DoProduce(s.vf, fz, w); s.wacheSeit = t;
                let (nf, nw) = (name(welt, fz), name(welt, w));
                melde(welt, z, "zweitbasis", fz, s.x, s.y, &format!("Wache der zweiten Basis: {} mit {} in Auftrag ({} von {})", nf, nw, drin.len() + 1, soll));
                return s;
            } else if l.erz < k { s.bedarf = k; s.bedarfSeit = t; }
        }
    }
    s
}

/// ConVec der selbststaendigen zweiten Basis: hat sie keinen (mehr), den bestellten (neu seit dem Auftrag) aufnehmen, sonst in
/// ihrer Fabrik bauen oder per Wunsch an die Fahrzeugwahl (Fabrik-Pool der Startbasis). true = in diesem Schritt gehandelt.
fn postenConVec(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, s: &mut Zb) -> bool {
    let t = welt.Tick();
    let sp = z.spieler;
    if s.cv.iter().any(|&u| u != 0 && welt.IsLive(u) && welt.GetType(u) == mapConVec) { return false; }
    if s.cvWarte[0] > 0 {
        if let Some(v) = welt.PlayerVehicleEnum(sp).into_iter().find(|&v| welt.GetType(v) == mapConVec && bestandNeu(sp, s.k, 0, v)) {
            s.cv[0] = v; s.cvWarte[0] = 0;
            if !inGruppe(welt, z.bau, v) { welt.TakeUnit(z.bau, v); }
            melde(welt, z, "zweitbasis", mapConVec, s.x, s.y, &format!("ConVec {} gehoert der zweiten Basis", v));
            return true;
        }
    }
    if (s.cvWarte[0] == 0 || t - s.kitSeit[0] > 8000) && fahrzeugErz(welt, z, l, s, mapConVec) {
        s.cvWarte[0] = hoechsteEinheit(welt).max(1); bestandMerken(welt, sp, s.k, 0); s.kitSeit[0] = t;
        let wo = if s.vf != 0 && welt.IsLive(s.vf) && !welt.IsBusy(s.vf) && welt.GetCurAction(s.vf) == moDone && welt.HasWorkers(s.vf) {
            welt.DoProduce(s.vf, mapConVec, mapNone); "eigene Fabrik"
        } else { super::anmeldung::fahrzeugWuenschen(welt, z, mapConVec, s.x, s.y); "Wunsch an die Fahrzeugwahl" };
        melde(welt, z, "zweitbasis", mapConVec, s.x, s.y, &format!("ConVec fuer die zweite Basis in Auftrag ({})", wo));
        return true;
    }
    false
}

/// Steht der Aussenposten der Mission `zweit` (Platz + 1, Basis.zweit) als eigene Basis -- Groesse 4, selbststaendig (ab Phase
/// 5)? Dann bekommt er Wachen und Hilfe bei Angriff nach derselben Rechnung wie die Zweitbasen (op2-ki#11, planung::basisWachbar).
pub fn postenSteht(sp: i32, zweit: i32) -> bool {
    zweit > 0 && (zweit as usize) <= MAX_ZB && { let s = zb(sp, (zweit - 1) as usize); s.groesse == 4 && s.phase >= 5 }
}

/// Beliefert die Startbasis den Aussenposten der Mission `zweit` (Platz + 1, Basis.zweit) -- Groesse 4 ohne eigene Gruppe?
pub fn postenGeteilt(sp: i32, zweit: i32) -> bool {
    zweit > 0 && (zweit as usize) <= MAX_ZB && { let s = zb(sp, (zweit - 1) as usize); s.groesse == 4 && s.gruppe == 0 }
}

/// Laeuft gerade ein Angriff auf die Basis (Feind in den letzten 6000 Ticks im Umkreis)? Die Bedrohung allein reicht nicht:
/// eine groessere Feindarmee irgendwo hebt sie dauerhaft auf 65 (cm03: der Posten wartete 100 000 Ticks).
fn angriffLaeuft(welt: &mut dyn Welt, z: &Zustand) -> bool { z.letzterAngriff != 0 && welt.Tick() - z.letzterAngriff < 6000 }

/// Konvoi der zweiten Basis: Etappen (Kacheln) je Weg, naechster Punkt, seit wann
#[derive(Clone, Default)]
struct Konvoi { punkte: Vec<(i32, i32)>, i: usize, seit: i32, ziel: (i32, i32), zuletzt: Vec<(Id, i32, i32)> }
/// Seltenerz, das ein Befehl oder die Zweitbasis gerade braucht und nicht hat (op2-ki#27): (Tick der letzten Meldung, Menge)
/// je Spieler. Die Startbasis baut dann die Seltenerz-Versorgung (Schmelze, Mine) mit hohem Rang (planung::seltenErwartet, rang).
thread_local! { static SELTEN_BEFEHL: RefCell<[(i32, i32); 8]> = RefCell::new([(0, 0); 8]); }
/// so lange gilt eine Meldung (Ticks); jeder abgelehnte Auftrag erneuert sie
const SELTEN_BEFEHL_GILT: i32 = 20000;
fn seltenFehlt(sp: i32, t: i32, menge: i32) {
    let t = t.max(1);
    SELTEN_BEFEHL.with(|b| { let e = &mut b.borrow_mut()[(sp & 7) as usize]; let m = if e.0 == t { e.1.max(menge) } else { menge }; *e = (t, m); });
}
/// Seltenerz, das ein Missionsbefehl oder die Zweitbasis in den letzten SELTEN_BEFEHL_GILT Ticks brauchte und nicht hatte
/// (0 = keins). Nur fuer die Startbasis: sie hat die Fahrzeugfabrik, die die Auftraege baut; eine zweite Schmelze im Posten
/// braeuchte erst einen ConVec, der selbst Seltenerz kostet.
pub fn seltenFuerBefehl(welt: &mut dyn Welt, z: &Zustand) -> i32 {
    if basisNr(z) != 0 { return 0; }
    let t = welt.Tick();
    SELTEN_BEFEHL.with(|b| { let e = b.borrow()[(z.spieler & 7) as usize]; if e.0 > 0 && t - e.0 < SELTEN_BEFEHL_GILT { e.1 } else { 0 } })
}

thread_local! { static KONVOI: RefCell<[[[Option<Konvoi>; 2]; MAX_ZB]; 8]> = RefCell::new(Default::default()); }

/// Fahrzeuge in Etappen von 10 Kacheln zum Ziel (die Wegsuche des Spiels scheitert auf weite Strecken mit Felsen dazwischen;
/// cm03: der ConVec mit dem Bausatz stand 35 000 Ticks still). true = das erste ist angekommen.
fn konvoi(welt: &mut dyn Welt, z: &mut Zustand, k: usize, w: usize, fz: &[Id], ziel: (i32, i32)) -> bool {
    let t = welt.Tick();
    let sp = (z.spieler & 7) as usize;
    let lebend: Vec<Id> = fz.iter().copied().filter(|&u| u != 0 && welt.IsLive(u)).collect();
    let Some(&erster) = lebend.first() else { return false; };
    let lo = welt.Location(erster);
    let pos = (edX(welt, z, lo), edY(welt, z, lo));
    if (pos.0 - ziel.0).pow(2) + (pos.1 - ziel.1).pow(2) <= 9 { KONVOI.with(|m| m.borrow_mut()[sp][k][w] = None); return true; }
    let alt = KONVOI.with(|m| m.borrow()[sp][k][w].clone());
    let mut m = match alt {
        Some(m) if m.ziel == ziel => m,
        _ => {
            let rs = super::routen::routen(welt, z, pos, ziel);
            let mut punkte: Vec<(i32, i32)> = Vec::new();
            if let Some(r) = rs.first() { let mut j = 10; while j + 5 < r.weg.len() { punkte.push(r.weg[j]); j += 10; } }
            punkte.push(ziel);
            melde(welt, z, "zweitbasis", mapConVec, ziel.0, ziel.1, &format!("Konvoi zur zweiten Basis: {} Etappen von {},{}", punkte.len(), pos.0, pos.1));
            let m = Konvoi { punkte, i: 0, seit: t - 10000, ziel, zuletzt: Vec::new() };
            m
        }
    };
    let p = m.punkte[m.i.min(m.punkte.len() - 1)];
    let nah = |welt: &mut dyn Welt, z: &Zustand, u: Id, q: (i32, i32), r: i32| { let lo = welt.Location(u); (edX(welt, z, lo) - q.0).pow(2) + (edY(welt, z, lo) - q.1).pow(2) <= r * r };
    // weiter, wenn alle am Etappenpunkt sind (oder die Frist um ist); sonst stehengebliebene neu schicken
    let alle = lebend.iter().all(|&u| nah(welt, z, u, p, 3));
    if (alle || t - m.seit > 1500) && m.i + 1 < m.punkte.len() && t - m.seit > 200 {
        m.i += 1; m.seit = t;
        let q = m.punkte[m.i];
        for &u in &lebend { let l = engine(welt, z, q.0, q.1); welt.DoMove(u, l); }
    } else {
        let q = m.punkte[m.i];
        for &u in &lebend {
            // ruhig oder seit dem letzten Schritt nicht bewegt (ein Andock- oder Warteauftrag haengt): neu schicken
            let lo = welt.Location(u); let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
            let steht = m.zuletzt.iter().any(|e| e.0 == u && e.1 == x && e.2 == y);
            if (welt.GetCurAction(u) == moDone || steht) && !nah(welt, z, u, q, 3) { let l = engine(welt, z, q.0, q.1); welt.DoMove(u, l); }
        }
        if t - m.seit > 10000 { m.seit = t; }
    }
    m.zuletzt = lebend.iter().map(|&u| { let lo = welt.Location(u); (u, edX(welt, z, lo), edY(welt, z, lo)) }).collect();
    KONVOI.with(|x| x.borrow_mut()[sp][k][w] = Some(m));
    false
}

/// Bausatz fuer die zweite Basis in ConVec j laden: daheim einen ConVec holen, eine Strukturfabrik den Bausatz bauen lassen,
/// andocken und umladen. true = ConVec j traegt ihn.
fn kitLaden(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, s: &mut Zb, j: usize, typ: i32) -> bool {
    let t = welt.Tick();
    let p = z.spieler;
    let mut c = s.cv[j];
    if c != 0 && (!welt.IsLive(c) || welt.GetType(c) != mapConVec) { c = 0; s.cv[j] = 0; }
    if c != 0 && welt.GetCargo(c) == typ { return true; }
    if c == 0 {
        // ein eigens gebauter ConVec (Nummer hoeher als beim Auftrag, nie in der Gruppe der Hauptbasis): ConVecs aus der
        // Gruppe zu holen liess das Original abstuerzen (0x42A13F)
        let andere = s.cv;
        let frei = if s.cvWarte[j] > 0 { welt.PlayerVehicleEnum(p).into_iter().find(|&u| welt.GetType(u) == mapConVec && bestandNeu(p, s.k, j, u) && !gehoertBasis(z, u)
            && !andere.contains(&u) && !(z.bauAn != 0 && inGruppe(welt, z.bau, u))) } else { None };
        let Some(u) = frei else {
            // bestellen (neu, wenn der Auftrag nach 8000 Ticks nichts gebracht hat)
            if (s.cvWarte[j] == 0 || t - s.kitSeit[j] > 8000) && fahrzeugErz(welt, z, l, s, mapConVec) {
                let vf = l.vfs.iter().copied().take(l.vfAnzahl.max(0) as usize).find(|&v| v != 0 && !welt.IsBusy(v) && welt.HasPower(v) && welt.HasWorkers(v));
                if let Some(v) = vf { s.cvWarte[j] = hoechsteEinheit(welt).max(1); bestandMerken(welt, p, s.k, j); welt.DoProduce(v, mapConVec, mapNone); s.kitSeit[j] = t;
                    melde(welt, z, "zweitbasis", mapConVec, s.x, s.y, "ConVec fuer die zweite Basis in Auftrag"); }
            }
            return false;
        };
        s.cvWarte[j] = 0;
        s.cv[j] = u; c = u;
        melde(welt, z, "zweitbasis", mapConVec, s.x, s.y, &format!("ConVec {} holt den Bausatz {} fuer die zweite Basis", u, bauName(typ)));
    }
    // Bausatz in einer Bucht daheim?
    let sfs: Vec<Id> = welt.PlayerBuildingEnum(p, mapStructureFactory).into_iter().filter(|&u| !gehoertBasis(z, u) && welt.GetCurAction(u) != moObjWait).collect();
    let mut bucht: Option<(Id, i32)> = None;
    for &f in &sfs { for b in 0..6 { if welt.GetFactoryCargo(f, b) == typ { bucht = Some((f, b)); } } }
    // einmal je Thread lesen (wie OP2KI_PROFIL/OP2KI_KAMERA), nicht je Schritt -- Bufke, GitHub fefi-byte/op2-ki#2
    thread_local! { static AN: bool = std::env::var("OP2KI_ZB_DIAG").is_ok(); }
    if AN.with(|a| *a) && t % 2000 < 40 {
        let cl = welt.Location(c);
        let d: Vec<String> = sfs.iter().map(|&f| { let dk = welt.GetDockLocation(f); let b: Vec<i32> = (0..6).map(|b| welt.GetFactoryCargo(f, b)).collect(); format!("SF {} dock {},{} busy {} bays {:?}", f, dk.x, dk.y, welt.IsBusy(f), b) }).collect();
        let (ak, la) = (welt.GetCurAction(c), welt.GetCargo(c));
        melde(welt, z, "diagnose", typ, s.x, s.y, &format!("kitLaden {}: ConVec {} bei {},{} Aktion {} Ladung {} | {}", bauName(typ), c, cl.x, cl.y, ak, la, d.join(" | ")));
    }
    if let Some((f, b)) = bucht {
        let dock = welt.GetDockLocation(f);
        let cl = welt.Location(c);
        // einmal umladen und die Andock-Animation abwarten (jeder weitere Befehl startet sie neu -- im 40-Tick-Takt kam
        // der Bausatz nie an)
        if cl.x == dock.x && cl.y == dock.y { if t - s.kitSeit[j] > 500 { welt.DoTransferCargo(f, b); s.kitSeit[j] = t; } }
        else if welt.GetCurAction(c) == moDone || t - s.kitSeit[j] > 3000 { welt.DoDock(c, dock); s.kitSeit[j] = t; }
        return false;
    }
    // sonst bauen lassen -- erst, wenn der eigene ConVec am Dock wartet: sonst nahm ein ConVec der Hauptbasis den fertigen
    // Bausatz aus der Bucht, und daheim entstand eine weitere Strukturfabrik (cm03: der Bausatz wurde viermal gebaut)
    let Some(&f) = sfs.iter().find(|&&f| welt.HasPower(f) && welt.HasWorkers(f)) else {
        // stillgelegt (Leerlauf, Rangliste): wecken -- ohne Arbeiter meldet leerlaufWecken den Wunsch an die Rangliste
        // (op2-ki#26: der ConVec haette sonst ewig am Dock gewartet)
        let geparkt: Vec<Id> = sfs.iter().copied().filter(|&f| super::bau::istGeparkt(welt, z, f)).collect();
        for f in geparkt { super::bau::leerlaufWecken(welt, z, f, &format!("Bausatz {} fuer die zweite Basis", bauName(typ))); }
        return false;
    };
    let dock = welt.GetDockLocation(f);
    let cl = welt.Location(c);
    let amDock = (cl.x - dock.x).abs() <= 1 && (cl.y - dock.y).abs() <= 1;
    if !amDock { if welt.GetCurAction(c) == moDone || t - s.kitSeit[j] > 3000 { welt.DoDock(c, dock); s.kitSeit[j] = t; } return false; }
    if !welt.IsBusy(f) && t - s.kitSeit[j] > 1000 && l.erz >= welt.GetOreCost(typ, p) {
        welt.DoProduce(f, typ, mapNone); s.kitSeit[j] = t;
        melde(welt, z, "zweitbasis", typ, s.x, s.y, &format!("Strukturfabrik {} baut den Bausatz {} fuer die zweite Basis (ConVec {} wartet am Dock)", f, bauName(typ), c));
    }
    false
}

/// Name der Bausaetze der zweiten Basis (fuer Meldungen)
fn bauName(typ: i32) -> &'static str {
    if typ == mapCommandCenter { "Kommandozentrale" } else if typ == mapStructureFactory { "Strukturfabrik" } else { "Gebaeude" }
}

/// Missionsmodus, Plymouth (PAR spinnen): Spinnen aus der Spinnenfabrik der Hauptbasis -- zwei fuer die Hauptbasis, je eine fuer
/// jede selbststaendige zweite Basis; ihre Spinne faehrt in Etappen hinueber (Konvoi-Weg 1) und gehoert dann ihr.
/// Wartet eine zweite Basis auf ConVecs aus der Fahrzeugfabrik (Phase 1)? Dann darf die Fabrik nicht stillgelegt werden
/// (Mission cm03 mit Rolle defensiv: die Fabrik lag still, der Bausatz-Auftrag wartete 300 000 Ticks).
pub fn wartetAufFahrzeug(z: &Zustand) -> bool {
    (0..MAX_ZB).any(|k| { let s = zb(z.spieler, k); s.groesse == 4 && s.phase == 1 && (s.cv[0] == 0 || (s.selbst != 1 && s.cv[1] == 0)) })
}

/// Braucht ein befohlener Posten (Groesse 4) noch Bausaetze aus der Strukturfabrik daheim (Phase 1)? Dann legt der Leerlauf
/// sie nicht still (op2-ki#26: die Fabrik lag still, als der ConVec am Dock auf den Bausatz wartete).
pub fn brauchtBausatz(z: &Zustand) -> bool {
    (0..MAX_ZB).any(|k| { let s = zb(z.spieler, k); s.groesse == 4 && s.phase == 1 })
}

/// Erz UND Seltenerz fuer das Fahrzeug da? (op2-ki#26: nach Tech 5317 "Reinforced Vehicle Construction" kosten ConVec
/// 150 und Lastwagen 100 Seltenerz; ohne es nimmt die Fahrzeugfabrik im Original den Auftrag still nicht an -- der Posten
/// bestellte alle 8000 Ticks einen ConVec, der nie kam). Fehlt nur das Seltenerz, merkt es sich den Bedarf (op2-ki#27).
fn bezahlbar(welt: &mut dyn Welt, p: i32, l: &Lage, typ: i32) -> bool {
    if l.erz < welt.GetOreCost(typ, p) { return false; }
    let sel = welt.GetRareOreCost(typ, p);
    if l.selten < sel { seltenFehlt(p, welt.Tick(), sel); return false; }
    true
}

/// Seltenerz, das die ConVecs eines befohlenen Postens noch kosten (einer beliefert, zwei selbststaendig; nur die noch
/// nicht vorhandenen)
fn convecSelten(welt: &mut dyn Welt, p: i32, s: &Zb) -> i32 {
    let n = if s.selbst == 1 { 1 } else { 2 };
    let fehlt = (0..n).filter(|&j| s.cv[j] == 0).count() as i32;
    fehlt * welt.GetRareOreCost(mapConVec, p)
}

pub fn spinnenSchritt(welt: &mut dyn Welt, z: &mut Zustand) {
    if PAR(z.spieler).spinnen < 0.5 || welt.IsEden(z.spieler) { return; }
    let t = welt.Tick();
    if t % 400 >= TAKT { return; }
    let p = z.spieler;
    let spinnen: Vec<Id> = welt.PlayerVehicleEnum(p).into_iter().filter(|&u| welt.GetType(u) == mapSpider && welt.IsLive(u)).collect();
    let fabriken: Vec<Id> = welt.PlayerBuildingEnum(p, mapArachnidFactory).into_iter()
        .filter(|&f| welt.GetCurAction(f) == moDone && !welt.IsBusy(f) && welt.HasPower(f) && welt.HasWorkers(f)).collect();
    let mut eigeneFabrik: Vec<Id> = Vec::new();   // Spinnenfabriken der zweiten Basen
    let mut ohneFabrik = 0;
    for k in 0..MAX_ZB {
        let mut s = zb(p, k);
        if s.groesse != 4 || s.phase < 5 { continue; }
        if s.spinne != 0 && !spinnen.contains(&s.spinne) { s.spinne = 0; }
        let nahPosten = |welt: &mut dyn Welt, u: Id| { let lo = welt.Location(u); (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) <= BASIS_UMKREIS * BASIS_UMKREIS };
        let alleAF = welt.PlayerBuildingEnum(p, mapArachnidFactory);
        let fab: Vec<Id> = alleAF.into_iter().filter(|&f| nahPosten(welt, f)).collect();
        eigeneFabrik.extend(fab.iter().copied());
        if s.spinne == 0 && !fab.is_empty() {
            // eigene Fabrik: eine neue Spinne an der Basis nehmen, sonst dort bauen
            let neu = spinnen.iter().copied().find(|&u| !gehoertBasis(z, u) && nahPosten(welt, u));
            if let Some(u) = neu { s.spinne = u; melde(welt, z, "reparatur", mapSpider, s.x, s.y, &format!("Spinne {} aus der eigenen Fabrik gehoert der zweiten Basis", u)); }
            else if let Some(&f) = fab.iter().find(|f| fabriken.contains(f)) {
                if welt.Ore(p) >= welt.GetOreCost(mapSpider, p) + 300 {
                    welt.DoProduce(f, mapSpider, mapNone);
                    melde(welt, z, "reparatur", mapSpider, s.x, s.y, "Spinne in Auftrag in der Spinnenfabrik der zweiten Basis");
                }
            }
        } else if s.spinne == 0 {
            ohneFabrik += 1;
            // eine freie Spinne der Hauptbasis, wenn dort danach noch zwei bleiben
            let frei: Vec<Id> = spinnen.iter().copied().filter(|&u| !gehoertBasis(z, u) && !welt.IsBusy(u) && welt.GetCurAction(u) == moDone).collect();
            let daheim = spinnen.iter().filter(|&&u| !gehoertBasis(z, u)).count();
            if daheim >= 3 { if let Some(&u) = frei.first() { s.spinne = u;
                melde(welt, z, "reparatur", mapSpider, s.x, s.y, &format!("Spinne {} faehrt zur zweiten Basis", u)); } }
        }
        if s.spinne != 0 {
            let lo = welt.Location(s.spinne);
            let weit = (edX(welt, z, lo) - s.x).pow(2) + (edY(welt, z, lo) - s.y).pow(2) > 144;
            if weit { konvoi(welt, z, k, 1, &[s.spinne], (s.x, s.y + 2)); }
        }
        setze(p, k, s);
    }
    // nachbauen in der Hauptbasis: zwei daheim, dazu je zweite Basis ohne eigene Fabrik eine
    let daheim = spinnen.iter().filter(|&&u| !gehoertBasis(z, u)).count();
    let soll = 2 + ohneFabrik;
    if daheim >= soll || welt.Ore(p) < welt.GetOreCost(mapSpider, p) + 300 { return; }
    if let Some(&af) = fabriken.iter().find(|f| !eigeneFabrik.contains(f)) {
        welt.DoProduce(af, mapSpider, mapNone);
        let lo = welt.Location(af); let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
        melde(welt, z, "reparatur", mapSpider, x, y, &format!("Spinne in Auftrag ({} von {}: zwei fuer die Hauptbasis, eine je zweite Basis ohne Fabrik)", daheim + 1, soll));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lieferkosten_der_bauweise() {
        // ein Bau, eine Fahrt von 1000 Ticks, Horizont 20000: 5 % seines Werts
        assert!((lieferKosten(&[2000.0], 1000.0, 1.0, 20000.0) - 100.0).abs() < 1e-9);
        // der zweite wartet eine Runde (hin und zurueck) auf den ConVec; mit zwei ConVecs halb so lange
        assert!((lieferKosten(&[1000.0, 1000.0], 1000.0, 1.0, 20000.0) - (50.0 + 150.0)).abs() < 1e-9);
        assert!((lieferKosten(&[1000.0, 1000.0], 1000.0, 2.0, 20000.0) - (50.0 + 100.0)).abs() < 1e-9);
        // weiter weg -> teurer; nichts zu bauen -> nichts
        assert!(lieferKosten(&[1000.0; 4], 3000.0, 2.0, 20000.0) > lieferKosten(&[1000.0; 4], 1000.0, 2.0, 20000.0));
        assert_eq!(lieferKosten(&[], 3000.0, 2.0, 20000.0), 0.0);
    }
    #[test]
    fn weg_risiko_aus_abbruechen() {
        // ohne Abbruch kein Risiko auf dem Weg (die Rechnung bleibt wie vor op2-ki#25)
        assert_eq!(wegRisiko(&[1000.0, 2000.0], 0, 3, 45.0, 1950.0, 3.0, 20000.0), (0.0, 0.0));
        // ein Abbruch bei einem Gebaeude, 45 Kacheln: Geduld 8000 + 30 x 150 = 12 500 Ticks Verzug je Bau
        let (r, v) = wegRisiko(&[2000.0], 1, 1, 45.0, 1000.0, 1.0, 20000.0);
        assert!((v - 12500.0).abs() < 1e-9);
        assert!((r - 2000.0 * 12500.0 / 20000.0).abs() < 1e-9);
        // mehr Gebaeude, die ankamen, verduennen den Abbruch; mehr Abbrueche erhoehen ihn
        assert!(wegRisiko(&[2000.0], 1, 4, 45.0, 1000.0, 1.0, 20000.0).0 < r);
        assert!(wegRisiko(&[2000.0], 3, 1, 45.0, 1000.0, 1.0, 20000.0).0 > r);
    }
    #[test]
    fn neubau_nach_nutzen() {
        // Restwert 10000 + 2300 Gebaeude gegen Kommandozentrale 2800 + Fahrt 5000 Ticks bei Horizont 50000: lohnt ohne Risiko
        let (ja, rest, k) = neubauLohnt(10000.0, 2300.0, 2800.0, 5000.0, 50000.0, 0.0);
        assert!(ja); assert_eq!(rest, 12300.0); assert!((k - 3800.0).abs() < 1e-9);
        // frisch gegruendet, noch nichts gemessen und nichts gebaut: lohnt nicht (der Gruendungsplaner rechnet den Ort neu)
        assert!(!neubauLohnt(0.0, 0.0, 2800.0, 5000.0, 50000.0, 0.0).0);
        // Feind am Ort: Verlustchance 60 % -> 12300 < 3800 + 0,6 x 16100
        assert!(!neubauLohnt(10000.0, 2300.0, 2800.0, 5000.0, 50000.0, 0.6).0);
        // Fahrt laenger als der Horizont: hoechstens der ganze Ertrag
        let (_, _, k2) = neubauLohnt(10000.0, 0.0, 2800.0, 1e9, 50000.0, 0.0);
        assert!((k2 - 12800.0).abs() < 1e-9);
    }

    #[test]
    fn posten_bekommt_wache() {
        // op2-ki#11: der stehende Aussenposten der Mission (Groesse 4, ab Phase 5) kommt in dieselbe Rechnung wie die Zweitbasen,
        // vorher nicht; die Startbasis nie
        use super::super::planung::basisWachbar;
        zuruecksetzen_zweitbasis();
        let mut z = Zustand::null();
        z.spieler = 1; z.bx = 20; z.by = 20;
        let k = neueBasis(&mut z, BASIS_POSTEN, 100, 100, 1).unwrap();
        setze(1, 0, Zb { groesse: 4, phase: 3, x: 100, y: 100, nr: k, ..Zb::default() });
        assert!(!basisWachbar(&z, k), "Posten im Aufbau");
        setze(1, 0, Zb { groesse: 4, phase: 5, x: 100, y: 100, nr: k, ..Zb::default() });
        assert!(basisWachbar(&z, k), "Posten steht");
        assert!(!basisWachbar(&z, 0));
        zuruecksetzen_zweitbasis();
    }
    #[test]
    fn posten_beliefert_mit_der_gruppe_der_startbasis() {
        // op2-ki#9 Stufe 4: Aussenposten der Mission ohne eigene Gruppe baut mit der der Startbasis (geteilt), mit eigener nicht
        zuruecksetzen_zweitbasis();
        let mut z = Zustand::null();
        z.spieler = 1; z.bx = 20; z.by = 20; z.bau = 77; z.bauAn = 1;
        let k = neueBasis(&mut z, BASIS_POSTEN, 100, 100, 1).unwrap();
        z.basen[k].bau = 77; z.basen[k].bauAn = 1; z.basen[k].gruendung = 1;
        setze(1, 0, Zb { groesse: 4, phase: 5, x: 100, y: 100, nr: k, gruppe: 0, selbst: 1, ..Zb::default() });
        assert!(postenGeteilt(1, 1));
        assert_eq!(gruppeAm(&z, 100, 100), 77, "beliefert: Auftraege an ihr gehen an die Gruppe der Startbasis");
        z.bau = 78;
        let mut gesehen = Vec::new();
        fuerJedeBasis(&mut z, |z, j| { if j > 0 { gesehen.push((geteilt(z), geteiltUebernehmen(z), z.bau)); } });
        assert_eq!(gesehen, vec![(true, true, 78)]);
        // selbststaendig: eigene Gruppe 55
        setze(1, 0, Zb { groesse: 4, phase: 5, x: 100, y: 100, nr: k, gruppe: 55, selbst: 2, ..Zb::default() });
        z.basen[k].bau = 55;
        assert!(!postenGeteilt(1, 1));
        assert_eq!(gruppeAm(&z, 100, 100), 55);
        let mut gesehen = Vec::new();
        fuerJedeBasis(&mut z, |z, j| { if j > 0 { gesehen.push((geteilt(z), z.bau)); } });
        assert_eq!(gesehen, vec![(false, 55)]);
        zuruecksetzen_zweitbasis();
    }
    #[test]
    fn zuordnung_der_zweitbasen() {
        zuruecksetzen_zweitbasis();
        let mut z = Zustand::null();
        z.spieler = 1;
        // Groesse 0 (automatische Zweitbasis): gehoert noch der Startbasis
        setze(1, 0, Zb { groesse: 0, phase: 2, x: 10, y: 10, sf: 7, ..Zb::default() });
        // Groesse 4 im Konvoi: eigene Strukturfabrik 8, ConVec 2 bestellt (beim Auftrag gab es 45 und 51 schon nicht/doch)
        setze(1, 2, Zb { groesse: 4, phase: 2, x: 100, y: 100, sf: 8, cv: [9, 0], cvWarte: [40, 50], k: 2, nr: 1, ..Zb::default() });
        BESTAND.with(|b| { b.borrow_mut()[1][2][0] = vec![45]; b.borrow_mut()[1][2][1] = vec![45, 52]; });
        let a = Zuordnung::von(&z);
        assert_eq!(a.eigen(7), None);
        assert_eq!(a.eigen(8), Some(2));
        assert_eq!(a.eigen(9), Some(2));
        assert_eq!(a.eigen(0), None);
        assert_eq!(a.bestellt(mapConVec, 51), Some(2));
        assert_eq!(a.bestellt(mapConVec, 45), None, "ConVec 1 ist schon zugeordnet, sein Auftrag zaehlt nicht mehr");
        assert_eq!(a.bestellt(mapConVec, 52), None, "52 gab es beim Auftrag schon");
        assert_eq!(a.bestellt(mapEarthworker, 51), None);
        assert_eq!(a.gebiet(110, 120), Some(2));
        assert_eq!(a.gebiet(10, 10), None);
        assert!(gehoertBasis(&z, 8) && !gehoertBasis(&z, 7));
        // vor dem Konvoi kein Gebiet
        setze(1, 2, Zb { groesse: 4, phase: 1, x: 100, y: 100, k: 2, nr: 1, ..Zb::default() });
        assert_eq!(Zuordnung::von(&z).gebiet(100, 100), None);
        // ohne Basis-Eintrag (nr 0) zaehlt der Posten nicht
        setze(1, 2, Zb { groesse: 4, phase: 2, x: 100, y: 100, sf: 8, ..Zb::default() });
        assert_eq!(Zuordnung::von(&z).eigen(8), None);
        // andere Spieler sehen nichts davon
        z.spieler = 2;
        assert_eq!(Zuordnung::von(&z).gebiet(100, 100), None);
        zuruecksetzen_zweitbasis();
    }
    #[test]
    fn zuordnung_der_automatischen_zweitbasis() {
        zuruecksetzen_zweitbasis();
        let mut z = Zustand::null();
        z.spieler = 1; z.bx = 10; z.by = 10;
        // ohne Eintrag (zbInstanz aus): gehoert der Startbasis
        setze(1, 0, Zb { groesse: 0, phase: 2, x: 50, y: 10, ..Zb::default() });
        assert_eq!(Zuordnung::von(&z).naechsteZweit(50, 12), None);
        // mit Eintrag Art BASIS_ZWEIT: Gebaeude, die naeher an ihr als an der Startbasis stehen, im Umkreis BASIS_UMKREIS
        let nr = neueBasis(&mut z, BASIS_ZWEIT, 50, 10, 1).unwrap();
        z.basen[nr].gruendung = 1;
        setze(1, 0, Zb { groesse: 0, phase: 2, x: 50, y: 10, nr, ..Zb::default() });
        let a = Zuordnung::von(&z);
        assert_eq!(a.naechsteZweit(50, 12), Some(0));
        assert_eq!(a.naechsteZweit(35, 10), Some(0), "naeher an ihr (15) als an der Startbasis (25)");
        assert_eq!(a.naechsteZweit(25, 10), None, "naeher an der Startbasis");
        assert_eq!(a.naechsteZweit(50, 10 + BASIS_UMKREIS + 1), None, "ausserhalb ihres Umkreises");
        assert_eq!(a.gebiet(50, 10), None, "kein Gebiet fuer alle Einheiten wie beim Aussenposten");
        assert_eq!(a.eigen(7), None);
        // in Gruendung (Eintrag ruht) oder vor der Gruendung (Phase 0): nichts
        z.basen[nr].gruendung = 0;
        assert_eq!(Zuordnung::von(&z).naechsteZweit(50, 12), None);
        z.basen[nr].gruendung = 1;
        setze(1, 0, Zb { groesse: 0, phase: 0, x: 50, y: 10, nr, ..Zb::default() });
        assert_eq!(Zuordnung::von(&z).naechsteZweit(50, 12), None);
        zuruecksetzen_zweitbasis();
    }
}
