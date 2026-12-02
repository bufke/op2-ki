//! Bauwahl je Basis aus ihrer Lage (op2-ki#21, Mehrbasen 2b): statt fester Baulisten je Art (frueher `zweitAuftrag` der
//! automatischen Zweitbasis und `postenSchritt`/POSTEN_LEBEN des Aussenpostens) sammelt jede Basis ausser der Startbasis ihre
//! Bedarfe als Kandidaten mit Nutzen (Rang wie planung::rang, aus ihrer Lage angepasst) und baut den wichtigsten, den das Erz
//! nach der Rangliste ueber alle Basen erlaubt (zweitbasis::zweitErz). Die Startbasis waehlt weiter mit planung::bauWahl.
//!
//! Welche Bedarfe je Basis und welche spielerweit gedeckt werden, sagt PAR `bedarfJeBasis` (Nutzerentscheid 01.12.):
//! - Modus A (0, Standard) "Kolonie spielerweit": Wohnraum, Nahrung, Labore/Forschung, Moral (Krankenhaus, Uni, Freizeit),
//!   Raumfahrt deckt der Spieler als Ganzes (die Startbasis waehlt mit der spielerweiten Lage); gebaut wird dort, wo der Zweck
//!   Platz (zwecke.rs) am hoechsten ist -- ist das eine andere Basis, bekommt sie den Bau als Auftrag (`Basis.auftragTyp`).
//!   Je Basis: Schmelzen/Minen, Tuerme, Garage, Strom (nur selbststaendige Basen mit eigener Strukturfabrik, op2-ki#9),
//!   Fahrzeug- und Strukturfabrik (Bauweise).
//! - Modus B (1) "alles je Basis": dazu deckt jede Basis Wohnraum, Nahrung und Moral fuer ihre Leute selbst. OP2 fuehrt die
//!   Bevoelkerung spielerweit; die Leute einer Basis werden aus den Arbeitern und Wissenschaftlern geschaetzt, die ihre
//!   Gebaeude brauchen (`leuteDerBasis`).
use super::*;
fn ix(t: i32) -> usize { (t.max(0) as usize).min(127) }

/// Was ein Kandidat aufzeichnet
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Was {
    /// Gebaeude im Umkreis der Basis (zweitbasis::basisBei)
    Bei,
    /// Wachturm zum Feind hin (zweitbasis::turmBei)
    Turm,
    /// Wachturm am Zugang ihres Gebiets (mauer::zugangTurmBei), Ort
    Zugang(i32, i32),
    /// Strukturfabrik per Konvoi in Etappen statt ueber die geteilte Gruppe (op2-ki#25, zweitbasis::lieferSchritt)
    Konvoi,
}

/// Ein Bedarf der Basis: Typ, Nutzen (Rang, groesser = wichtiger), Erz fuer die Rechnung der Bauweise (Bauvolumen), Text
#[derive(Clone, Debug)]
pub struct Kandidat { pub typ: i32, pub nutzen: f64, pub erz: f64, pub was: Was, pub text: String }

impl Kandidat {
    pub fn neu(typ: i32, nutzen: f64, erz: f64, was: Was, text: impl Into<String>) -> Kandidat { Kandidat { typ, nutzen, erz, was, text: text.into() } }
}

/// Wichtigste zuerst; bei gleichem Nutzen bleibt die Reihenfolge des Einsammelns
pub fn ordnen(k: &mut Vec<Kandidat>) { k.sort_by(|a, b| b.nutzen.partial_cmp(&a.nutzen).unwrap_or(std::cmp::Ordering::Equal)); }

/// Modus B "alles je Basis" (PAR bedarfJeBasis)?
pub fn modusB(z: &Zustand) -> bool { PAR(z.spieler).bedarfJeBasis >= 0.5 }

/// Bedarf, den im Modus A der Spieler als Ganzes deckt (Kolonie: Wohnraum, Nahrung, Labore, Moral, Raumfahrt)
pub fn spielerweit(typ: i32) -> bool {
    matches!(typ, mapResidence | mapReinforcedResidence | mapAdvancedResidence | mapAgridome | mapBasicLab | mapStandardLab | mapAdvancedLab
        | mapMedicalCenter | mapUniversity | mapNursery | mapRecreationFacility | mapForum | mapDIRT | mapGORF | mapSpaceport)
}

/// Bedarf, den im Modus B jede Basis fuer ihre Leute selbst deckt (Wohnraum, Nahrung, Moral ohne Uni/Kindergarten/Labore)
pub fn lebenJeBasis(typ: i32) -> bool {
    matches!(typ, mapResidence | mapReinforcedResidence | mapAdvancedResidence | mapAgridome | mapMedicalCenter | mapRecreationFacility | mapDIRT)
}

/// Wohnarten (gezaehlt wird jede)
pub const WOHNEN: [i32; 3] = [mapResidence, mapReinforcedResidence, mapAdvancedResidence];

/// Leute einer Basis (Modus B): Arbeiter und Wissenschaftler, die ihre stehenden Gebaeude im Umkreis `r` um (x, y) brauchen.
/// OP2 fuehrt die Bevoelkerung spielerweit; mehr als die Kolonie hat, kann eine Basis nicht haben.
pub fn leuteDerBasis(welt: &mut dyn Welt, z: &Zustand, l: &Lage, x: i32, y: i32, r: i32) -> i32 {
    let sp = z.spieler;
    let mut n = 0;
    for &typ in GEBAEUDE.iter() {
        let je = welt.GetWorkersRequired(typ, sp) + welt.GetScientistsRequired(typ, sp);
        if je <= 0 { continue; }
        for u in welt.PlayerBuildingEnum(sp, typ) {
            let lo = welt.Location(u);
            if (edX(welt, z, lo) - x).pow(2) + (edY(welt, z, lo) - y).pow(2) <= r * r { n += je; }
        }
    }
    n.min(l.menschen.max(0))
}

/// Gebaeude einer Sorte im Umkreis `r` um (x, y) (Wohnen: alle Wohnarten)
pub fn zahlBei(welt: &mut dyn Welt, z: &Zustand, typ0: i32, x: i32, y: i32, r: i32) -> i32 {
    let arten: &[i32] = if WOHNEN.contains(&typ0) { &WOHNEN } else { std::slice::from_ref(&typ0) };
    let mut n = 0;
    for &a in arten {
        for u in welt.PlayerBuildingEnum(z.spieler, a) {
            let lo = welt.Location(u);
            if (edX(welt, z, lo) - x).pow(2) + (edY(welt, z, lo) - y).pow(2) <= r * r { n += 1; }
        }
    }
    n
}

/// Leben einer Basis im Modus B: was ihren `leute` fehlt -- Wohnraum, Nahrung, Medizin, Freizeit, DIRT. Kapazitaeten je
/// Gebaeude aus der spielerweiten Lage (Mittel je stehendem Gebaeude), mindestens die Grundwerte des Spiels.
/// `zahl(typ)` = Gebaeude der Sorte an der Basis (stehend oder aufgezeichnet).
pub fn lebenKandidaten(welt: &mut dyn Welt, z: &Zustand, l: &Lage, leute: i32, zahl: &mut dyn FnMut(&mut dyn Welt, i32) -> i32) -> Vec<Kandidat> {
    let mut k = Vec::new();
    if leute <= 0 || standardVolk(welt, l) { return k; }
    let sp = z.spieler;
    let kosten = |welt: &mut dyn Welt, t: i32| welt.GetOreCost(t, sp) as f64;
    let je = |kap: i32, n: i32, min: i32| if n > 0 { (kap / n).max(min) } else { min };
    let haeuser = WOHNEN.iter().map(|&t| l.geb[ix(t)]).sum::<i32>();
    let wohnArt = super::planung::wohnTyp(welt, z, l);
    let wohnen = zahl(welt, mapResidence) * je(l.wohnraum, haeuser, 25);
    if leute + 10 > wohnen && kitMoeglich(welt, z, wohnArt) {
        k.push(Kandidat::neu(wohnArt, 72.0, kosten(welt, wohnArt), Was::Bei, format!("Wohnraum fuer ihre Leute ({} auf {} Plaetzen)", leute, wohnen)));
    }
    // Nahrung: eine Agrarkuppel ernaehrt im Mittel so viele, wie die Kolonie je Kuppel hat (mindestens 40)
    let kuppeln = zahl(welt, mapAgridome);
    let jeKuppel = je(l.menschen.max(0), l.geb[ix(mapAgridome)], 40);
    if leute > kuppeln * jeKuppel && kitMoeglich(welt, z, mapAgridome) {
        k.push(Kandidat::neu(mapAgridome, if kuppeln == 0 { 85.0 } else { 70.0 }, kosten(welt, mapAgridome), Was::Bei, format!("Nahrung fuer ihre Leute ({} auf {} Kuppeln)", leute, kuppeln)));
    }
    let med = zahl(welt, mapMedicalCenter);
    if leute >= 20 && leute > med * je(l.medKap, l.geb[ix(mapMedicalCenter)], 50) && kitMoeglich(welt, z, mapMedicalCenter) {
        k.push(Kandidat::neu(mapMedicalCenter, 70.0, kosten(welt, mapMedicalCenter), Was::Bei, format!("Medizin fuer ihre Leute ({})", leute)));
    }
    let frz = zahl(welt, mapRecreationFacility);
    if leute >= 30 && leute > frz * je(l.freizeitKap, l.geb[ix(mapRecreationFacility)], 50) && kitMoeglich(welt, z, mapRecreationFacility) {
        k.push(Kandidat::neu(mapRecreationFacility, 68.0, kosten(welt, mapRecreationFacility), Was::Bei, format!("Freizeit fuer ihre Leute ({})", leute)));
    }
    let td = techFuer(welt, mapDIRT);
    if hatTech(welt, z, td) && zahl(welt, mapDIRT) == 0 && leute >= 20 && kitMoeglich(welt, z, mapDIRT) {
        k.push(Kandidat::neu(mapDIRT, 60.0, kosten(welt, mapDIRT), Was::Bei, "DIRT fuer ihre Gebaeude"));
    }
    k
}

/// Basis fuer einen spielerweiten Bau (Modus A): die gegruendete Basis mit dem hoechsten Zweck Platz, wenn er hoeher ist als
/// der der Startbasis und sie eine BuildingGroup hat (eigene oder die geteilte). None = die Startbasis baut selbst.
///
/// Mit den Anlaessen des Gruendungsplaners (op2-ki#23, PAR gpAnlaesse): zaehlt zum Platz einer Basis ihr Zweck Zuflucht (die
/// Kolonie weicht vor einer Belagerung dorthin aus), und solange daheim Bauwuensche an "kein Bauplatz" scheitern (Stau), bekommt
/// eine andere Basis den Bau auch mit weniger Platz als die Startbasis (daheim geht er ja nicht): zuerst eine aus dem Anlass
/// Platzmangel, sonst die mit dem meisten Platz -- so waechst auch eine Bergbau-Basis zur Kolonie (Plan op2-ki#7).
pub fn ortFuerKolonie(z: &Zustand, t: i32) -> Option<usize> {
    let n = anzahlBasen(z);
    if n < 2 || basisNr(z) != 0 { return None; }
    let an = super::gruendung::anlaesse(z.spieler);
    let platz = |k: usize| z.basen[k].zweck[super::zwecke::ZWECK_PLATZ] + if an && k > 0 { z.basen[k].zweck[super::zwecke::ZWECK_ZUFLUCHT] } else { 0.0 };
    // die Startbasis steht im Zustand; ihre Zwecke liegen (nicht getauscht) in z.basen[0]
    let mut best = None; let mut wert = platz(0);
    if an && super::gruendung::stau(z.spieler, t).is_some() { wert = f64::NEG_INFINITY; }
    let wert0 = wert;
    for k in 1..n {
        let b = &z.basen[k];
        if b.gruendung != 1 || b.zweit <= 0 { continue; }
        // Kommandozentrale verloren (op2-ki#12): ihre Bauliste ruht bis zum Neubau -- der Auftrag bliebe liegen
        if (b.zweit as usize) <= super::zweitbasis::MAX_ZB && super::zweitbasis::zb(z.spieler, (b.zweit - 1) as usize).verlust > 0 { continue; }
        // im Stau: eine Basis aus dem Anlass Platzmangel zuerst, sonst die mit dem meisten Platz
        let w = platz(k) + if wert0 == f64::NEG_INFINITY && b.anlass == super::gruendung::ANLASS_PLATZ as i32 + 1 { 1e12 } else { 0.0 };
        if w > wert { wert = w; best = Some(k); }
    }
    best
}

/// Wie lange ein Auftrag fuer einen spielerweiten Bau an einer anderen Basis gilt (Ticks), bis die Startbasis wieder selbst baut
pub const AUFTRAG_GILT: i32 = 8000;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modus_a_teilt_die_bedarfe() {
        for t in [mapResidence, mapAgridome, mapStandardLab, mapMedicalCenter, mapUniversity, mapRecreationFacility, mapSpaceport] { assert!(spielerweit(t), "{t}"); }
        for t in [mapCommonOreSmelter, mapRareOreSmelter, mapGuardPost, mapGarage, mapTokamak, mapVehicleFactory, mapStructureFactory] { assert!(!spielerweit(t), "{t}"); }
        // Modus B: Wohnen, Nahrung, Moral je Basis; Uni, Kindergarten, Labore, Raumfahrt bleiben spielerweit
        for t in [mapResidence, mapAgridome, mapMedicalCenter, mapRecreationFacility] { assert!(lebenJeBasis(t)); }
        for t in [mapUniversity, mapNursery, mapStandardLab, mapSpaceport] { assert!(!lebenJeBasis(t)); }
    }
    #[test]
    fn ordnen_nach_nutzen() {
        let mut k = vec![Kandidat::neu(1, 70.0, 0.0, Was::Bei, "a"), Kandidat::neu(2, 95.0, 0.0, Was::Bei, "b"), Kandidat::neu(3, 70.0, 0.0, Was::Turm, "c")];
        ordnen(&mut k);
        assert_eq!(k.iter().map(|c| c.typ).collect::<Vec<_>>(), vec![2, 1, 3]);
    }
    #[test]
    fn kolonie_an_der_basis_mit_dem_meisten_platz() {
        let mut z = Zustand::null();
        z.basen[0].zweck[super::super::zwecke::ZWECK_PLATZ] = 5000.0;
        let k = neueBasis(&mut z, BASIS_ZWEIT, 50, 50, 1).unwrap();
        z.basen[k].gruendung = 1;
        z.basen[k].zweck[super::super::zwecke::ZWECK_PLATZ] = 3000.0;
        assert_eq!(ortFuerKolonie(&z, 0), None);
        z.basen[k].zweck[super::super::zwecke::ZWECK_PLATZ] = 6000.0;
        assert_eq!(ortFuerKolonie(&z, 0), Some(k));
        z.basen[k].gruendung = 0;
        assert_eq!(ortFuerKolonie(&z, 0), None, "in Gruendung nicht");
    }
}
