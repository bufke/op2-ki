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
//! Ein Missionsbefehl `basis=` (befehl.rs) geht vor. Weitere Anlaesse (Platzmangel, Front, Ausweichen) folgen (DOKU/gruendung.md).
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
struct Geo { t: i32, mitte: (i32, i32), feind: (i32, i32), d_eigen: Vec<i32>, d_feind: Vec<i32> }
thread_local! { static GEO: RefCell<[Option<Geo>; 8]> = RefCell::new(Default::default()); }
/// Ereignis-Takt je Spieler: (naechste Pruefung, Kommandozentralen, freie Baken) der letzten Pruefung
thread_local! { static EREIGNIS: RefCell<[Option<(i32, i32, i32)>; 8]> = RefCell::new(Default::default()); }
pub fn zuruecksetzen_gruendung() { GEO.with(|g| *g.borrow_mut() = Default::default()); EREIGNIS.with(|e| *e.borrow_mut() = Default::default()); }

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
    None
}

fn gelaende(welt: &mut dyn Welt, z: &Zustand, feind: (i32, i32)) -> (Vec<i32>, Vec<i32>) {
    let i = (z.spieler & 7) as usize; let t = welt.Tick();
    if let Some(g) = GEO.with(|g| g.borrow()[i].as_ref().filter(|g| g.mitte == (z.bx, z.by) && g.feind == feind && t - g.t < GELAENDE_GUELTIG)
        .map(|g| (g.d_eigen.clone(), g.d_feind.clone()))) { return g; }
    let (b, h) = (z.breite, z.hoehe);
    let mut zellen = vec![0i32; (b * h) as usize];
    for y in 0..h { for x in 0..b { let lo = engine(welt, z, x, y); zellen[(y * b + x) as usize] = welt.GetCellType(lo); } }
    let g = Gelaende::neu(&zellen, b, h, (z.bx, z.by), feind, 0.4, 1, 0, 0);
    GEO.with(|x| x.borrow_mut()[i] = Some(Geo { t, mitte: (z.bx, z.by), feind, d_eigen: g.d_eigen.clone(), d_feind: g.d_feind.clone() }));
    (g.d_eigen, g.d_feind)
}

/// Kosten einer Basis am Bakenfeld (Gruendung und Betrieb, Erz)
pub fn kostenErz(welt: &mut dyn Welt, z: &Zustand) -> i32 {
    let p = PAR(z.spieler);
    welt.GetOreCost(mapCommandCenter, z.spieler) + welt.GetOreCost(mapCommonOreSmelter, z.spieler)
        + (p.zbTuerme as i32) * (welt.GetOreCost(mapGuardPost, z.spieler) + 450)
        + if p.zbFabrik > 0.0 { welt.GetOreCost(mapVehicleFactory, z.spieler) } else { 0 }
        + if p.zbStruktur > 0.0 { welt.GetOreCost(mapStructureFactory, z.spieler) } else { 0 }
        + 2 * welt.GetOreCost(mapCargoTruck, z.spieler) + welt.GetOreCost(mapRoboMiner, z.spieler)
}

/// Laufende Gruendungen des Planers (Kommandozentrale aufgezeichnet, steht noch nicht)
fn laufendeGruendungen(z: &Zustand) -> i32 {
    (0..MAX_ZB).filter(|&j| { let q = zb(z.spieler, j); q.groesse == 0 && q.phase == 1 }).count() as i32
}

/// Kandidaten fuer den Anlass Erz: freie Bakenfelder (nicht gesperrt, nicht am Feld einer bestehenden Zweitbasis, mindestens
/// zbMinWeg Wegkacheln von daheim -- naeher holen die Lastwagen von daheim)
fn kandidatenErz(welt: &mut dyn Welt, z: &Zustand, l: &Lage) -> Vec<Kandidat> {
    let p = PAR(z.spieler);
    let Some(feind) = super::erweiterung::feindBasis(welt, z) else { return Vec::new() };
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
    // Risiko je Kandidat
    let orte: Vec<(i32, i32)> = v.iter().map(|k| (k.x, k.y)).collect();
    let ort = super::zwecke::bedrohungAn(welt, z, &orte);
    for (k, o) in v.iter_mut().zip(ort) {
        let i = (k.y * b + k.x) as usize;
        k.verlust = verlustChance(o, z.feindArmee as f64, z.eigeneArmee as f64, d_eigen[i], d_feind[i]);
        k.risiko = p.gpRisiko.max(0.0) * k.verlust * (k.kosten + k.nutzwert);
    }
    v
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
    if v.is_empty() { return Err("kein freies Bakenfeld".into()); }
    v.sort_by(|a, b| b.jeErz().partial_cmp(&a.jeErz()).unwrap_or(std::cmp::Ordering::Equal));
    let k = v[0];
    let s = schwelle(p.zbNutzen, z.eigeneArmee, z.sollArmee, z.bedrohung);
    let rechnung = format!("Bakenfeld {},{}: Nutzwert {:.0}, Kosten {:.0}, Verlustchance {:.0} %, Risiko {:.0} -> {:.2} je Erz, Schwelle {:.2} (Armee {}/{}, Bedrohung {})",
        k.x, k.y, k.nutzwert, k.kosten, 100.0 * k.verlust, k.risiko, k.jeErz(), s, z.eigeneArmee, z.sollArmee, z.bedrohung);
    if k.jeErz() < s { return Err(format!("lohnt nicht: {}", rechnung)); }
    // bezahlbar? Lager minus laufende Gruendungen (Kommandozentrale + Schmelze noch nicht stehend)
    let cc = welt.GetOreCost(mapCommandCenter, z.spieler) + welt.GetOreCost(mapCommonOreSmelter, z.spieler);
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
}
