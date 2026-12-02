//! Zwecke je Basis (op2-ki#8, Mehrbasen 2): statt eines Typs oder einer Rolle hat jede Basis **Zwecke** -- Erz, Platz,
//! Front, Zuflucht --, mehrere zugleich, aus der Lage berechnet und veraenderlich. Gerechnet wird in **Erzwert im
//! Planungshorizont** (PAR horizont, dieselbe Waehrung wie Bauwahl, Kampf und Gruendung); Anteile nur zur Anzeige.
//!
//! | Zweck | woraus | Wert |
//! |---|---|---|
//! | Erz | laufende Routen der Basis, Ertrag je Route wie die Bilanz (gemessen/gelernt, sonst aus dem Weg), Seltenerz doppelt | Foerderung im Horizont |
//! | Platz | Kolonie-Gebaeude der Basis (Wohnen, Labore, Fabriken, Versorgung) | Erz + 2 x Seltenerz ihrer Kosten |
//! | Front | Bedrohung am Ort (Feindarmee in der Naehe, Naehe der Feindbasis) | geschuetzter Wert dahinter x Bedrohung |
//! | Zuflucht | Gefaehrdung der Startbasis gegen die hier (Belagerung; Lava/Blight sieht die Welt nicht) | Kolonie-Wert x Unterschied |
//!
//! Tempo: Erz, Platz, Zuflucht gleitend (~5000 Ticks); Front steigt sofort und klingt langsam ab (~20 000 Ticks).
//! Schutz vor Ausreissern: Front hoechstens der geschuetzte Wert, Zuflucht hoechstens der Kolonie-Wert (gemessene Werte).
//! Mission: ein vorgegebener Zweck (`Basis.zweckVorgabe`) bekommt mindestens ZWECK_MIN_ANTEIL am Basiswert.
//!
//! Die Zwecke wirken **nur als Gewichte** (Personal #10, Verteidigung #11, Aufgabe #12) ueber `basisWert`/`basisAnteil`;
//! die Bauwahl bleibt unberuehrt. Gerechnet je Spur-Takt, spielerweit (sieht alle Einheiten), schreibt nur eigene Felder
//! (`Basis.zweck*`) -- das Spiel aendert sich dadurch nicht. Spur-Zeile `"art":"basis"`.
use super::*;

/// Zwecke (Index in `Basis.zweck`)
pub const ZWECK_ERZ: usize = 0;
pub const ZWECK_PLATZ: usize = 1;
pub const ZWECK_FRONT: usize = 2;
pub const ZWECK_ZUFLUCHT: usize = 3;
pub const ZWECK_NAMEN: [&str; 4] = ["erz", "platz", "front", "zuflucht"];

/// Glaettung von Erz, Platz, Zuflucht (Ticks) und Abklingen der Front (Ticks)
pub const ZWECK_GLAETTUNG: f64 = 5000.0;
pub const FRONT_ABKLINGEN: f64 = 20000.0;
/// Obergrenze der Front als Vielfaches des geschuetzten (gemessenen) Werts -- auch die abklingende Front faellt, wenn die
/// Basis ihre Werte verliert
pub const FRONT_GRENZE: f64 = 1.0;
/// Umkreis (Kacheln), in dem Feind- und eigene Kampfkraft fuer die Bedrohung am Ort zaehlen
pub const BEDROHUNG_UMKREIS: i32 = 40;
/// Grundwiderstand einer Basis (Erzwert), damit ein einzelner Spaeher keine volle Bedrohung ist
pub const BEDROHUNG_GRUND: f64 = 1000.0;
/// Bis zu dieser Entfernung (Kacheln) zaehlt die Naehe einer Feindbasis; ganz nah = halbe Bedrohung
pub const FEINDBASIS_NAEHE: i32 = 80;
/// Mindestanteil eines Zwecks aus dem Missionsbefehl am Basiswert
pub const ZWECK_MIN_ANTEIL: f64 = 0.5;

/// Kolonie-Gebaeude fuer den Zweck Platz
const PLATZ_TYPEN: [i32; 19] = [mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab, mapAdvancedLab,
    mapStructureFactory, mapVehicleFactory, mapConsumerFactory, mapArachnidFactory, mapAgridome, mapMedicalCenter, mapNursery,
    mapUniversity, mapRecreationFacility, mapForum, mapDIRT, mapGORF, mapSpaceport];

/// Zwecke der Basis k (Erzwert im Horizont) mit dem Zuschlag aus der Missionsvorgabe
pub fn zwecke(z: &Zustand, k: usize) -> [f64; 4] {
    if k >= anzahlBasen(z) { return [0.0; 4]; }
    let b = &z.basen[k]; let mut w = b.zweck;
    if b.zweckVorgabe > 0 { w[(b.zweckVorgabe as usize - 1).min(3)] += b.zweckMin; }
    w
}

/// Wert der Basis k (Summe der Zwecke, Erzwert im Horizont)
pub fn basisWert(z: &Zustand, k: usize) -> f64 { zwecke(z, k).iter().sum() }

/// Anteil der Basis k am Gesamtwert aller Basen des Spielers (0..1; ohne Wert gleich verteilt)
pub fn basisAnteil(z: &Zustand, k: usize) -> f64 {
    let n = anzahlBasen(z);
    if k >= n { return 0.0; }
    let g: f64 = (0..n).map(|j| basisWert(z, j)).sum();
    if g > 0.0 { basisWert(z, k) / g } else { 1.0 / n as f64 }
}

/// Gewicht der Basis k fuers Personal (op2-ki#10, Plan 01.12.): ihr Wert gegen den Wert der Startbasis, begrenzt auf
/// 1 +- `spanne` (Startbasis = Massstab, Gewicht 1: Bauwahl, Lage und Ausbildung rechnen weiter mit den Raengen der Startbasis,
/// die Reihenfolge der Gebaeude aller Basen ist dieselbe wie mit Gewichten um den Mittelwert). Nur eine Basis: 1. Ein
/// Basis ohne gemessenen Wert (neu, Schmelze laeuft noch nicht): 1. Ein Missionsbefehl (befohlene Basis) gilt mindestens so viel wie die Startbasis (Mindestgewicht 1) -- editor#7: sonst legte
/// die Rangliste die Strukturfabrik der befohlenen Basis immer wieder still.
pub fn personalGewicht(z: &Zustand, k: usize, spanne: f64) -> f64 {
    let n = anzahlBasen(z);
    if k == 0 || n <= 1 || k >= n || spanne <= 0.0 { return 1.0; }
    let (w0, wk) = (basisWert(z, 0), basisWert(z, k));
    // noch ohne gemessenen Wert (in Gruendung, oder Schmelze/Mine laufen noch nicht -- der Erz-Zweck kommt erst aus laufenden
    // Routen): neutral 1. Sonst legte die Rangliste die Schmelze einer neuen Basis still, und sie bekam nie einen Wert.
    let mut g = if z.basen[k].gruendung != 1 || wk <= 0.0 { 1.0 }
        else if w0 > 0.0 { (wk / w0).clamp(1.0 - spanne, 1.0 + spanne) } else { 1.0 + spanne };
    if befohlen(z, k) { g = g.max(1.0); }
    g
}

/// Ist die Basis k ein befohlener Aussenposten der Mission (Auftrag N, modus::setzePosten)?
fn befohlen(z: &Zustand, k: usize) -> bool {
    let b = &z.basen[k];
    b.art == BASIS_POSTEN && b.zweit > 0 && (b.zweit as usize) <= super::zweitbasis::MAX_ZB
        && super::zweitbasis::zb(z.spieler, b.zweit as usize - 1).auftrag > 0
}

/// Anteile der Zwecke am Wert der Basis k (0..1)
pub fn zweckAnteile(z: &Zustand, k: usize) -> [f64; 4] {
    let w = basisWert(z, k);
    let (mut a, v) = ([0.0; 4], zwecke(z, k));
    if w > 0.0 { for i in 0..4 { a[i] = v[i] / w; } }
    a
}

/// Zweck aus dem Missionsbefehl vorgeben (Mindestgewicht); `zweck` = ZWECK_* oder None
pub fn zweckVorgeben(z: &mut Zustand, k: usize, zweck: Option<usize>) {
    if k < MAX_BASEN { z.basen[k].zweckVorgabe = zweck.map(|i| i as i32 + 1).unwrap_or(0); }
}

/// Mitte der Basis k (Startbasis aus dem Zustand, ausserhalb der Basis-Schleife)
fn mitte(z: &Zustand, k: usize) -> (i32, i32) { if k == 0 { (z.bx, z.by) } else { (z.basen[k].bx, z.basen[k].by) } }

/// Naechste Basis zu (x, y): Gebaeude gehoeren der naechsten Basis in ihrem Gebiet, sonst der Startbasis
pub fn naechsteBasis(z: &Zustand, x: i32, y: i32) -> usize {
    let (mut best, mut bd) = (0usize, i32::MAX);
    for k in 0..anzahlBasen(z) {
        let (mx, my) = mitte(z, k);
        let d = (x - mx).pow(2) + (y - my).pow(2);
        // ein ruhender Eintrag der automatischen Zweitbasis (aufgegeben, op2-ki#12, oder Gruendung abgebrochen) besitzt nichts
        if k > 0 && z.basen[k].art == BASIS_ZWEIT && z.basen[k].gruendung == 0 { continue; }
        if d < bd && (k == 0 || d <= super::zweitbasis::GEBIET_UMKREIS.pow(2)) { best = k; bd = d; }
    }
    best
}

/// Erzwert einer Einheit (Erz + 2 x Seltenerz, beim Fahrzeug mit Waffe)
fn erzwert(welt: &mut dyn Welt, u: Id) -> f64 {
    let p = welt.OwnerID(u); let t = welt.GetType(u);
    let mut w = (welt.GetOreCost(t, p) + 2 * welt.GetRareOreCost(t, p)) as f64;
    if welt.IsVehicle(u) || t == mapGuardPost {
        let wf = welt.GetWeapon(u);
        if wf > 0 && wf < 128 { w += (welt.GetOreCost(wf, p) + 2 * welt.GetRareOreCost(wf, p)) as f64; }
    }
    w.max(1.0)
}

fn kampfTyp(t: i32) -> bool { t == mapLynx || t == mapPanther || t == mapTiger || t == mapScorpion }

/// Momentaufnahme der Feindlage fuer die Bedrohung: Kampffahrzeuge (x, y, Erzwert) und Feindbasen (x, y)
struct Feindbild { armee: Vec<(i32, i32, f64)>, basen: Vec<(i32, i32)> }

fn feindbild(welt: &mut dyn Welt, z: &Zustand) -> Feindbild {
    let mut f = Feindbild { armee: Vec::new(), basen: Vec::new() };
    for p in 0..welt.NoPlayers() {
        if p == z.spieler || welt.IsAlliedTo(z.spieler, p) { continue; }
        for u in welt.PlayerVehicleEnum(p) {
            if !welt.IsLive(u) || !kampfTyp(welt.GetType(u)) { continue; }
            let lo = welt.Location(u); let w = erzwert(welt, u);
            f.armee.push((edX(welt, z, lo), edY(welt, z, lo), w));
        }
        for typ in [mapCommandCenter, mapStructureFactory, mapVehicleFactory] {
            for u in welt.PlayerBuildingEnum(p, typ) {
                if welt.IsLive(u) { let lo = welt.Location(u); f.basen.push((edX(welt, z, lo), edY(welt, z, lo))); }
            }
        }
    }
    f
}

/// Gewichtete Summe (Naehe 1 - d/R) von Werten im Umkreis R um (x, y)
fn nahSumme(pts: &[(i32, i32, f64)], x: i32, y: i32) -> f64 {
    let r = BEDROHUNG_UMKREIS as f64;
    pts.iter().map(|&(px, py, w)| { let d = (((px - x).pow(2) + (py - y).pow(2)) as f64).sqrt(); if d < r { w * (1.0 - d / r) } else { 0.0 } }).sum()
}

/// Bedrohung am Ort (0..1) und naechste Feindstellung
fn bedrohung(f: &Feindbild, eigen: &[(i32, i32, f64)], x: i32, y: i32) -> (f64, Option<(i32, i32)>) {
    let fa = nahSumme(&f.armee, x, y);
    let ea = nahSumme(eigen, x, y);
    let armee = fa / (fa + ea + BEDROHUNG_GRUND);
    let naechste = f.basen.iter().copied().min_by_key(|&(bx, by)| (bx - x).pow(2) + (by - y).pow(2));
    let ort = naechste.map(|(bx, by)| {
        let d = (((bx - x).pow(2) + (by - y).pow(2)) as f64).sqrt();
        0.5 * (1.0 - d / FEINDBASIS_NAEHE as f64).clamp(0.0, 1.0)
    }).unwrap_or(0.0);
    // Richtung des Feindes: naechste Feindbasis, sonst der naechste Feindtrupp
    let wo = naechste.or_else(|| f.armee.iter().min_by_key(|&&(ax, ay, _)| (ax - x).pow(2) + (ay - y).pow(2)).map(|&(ax, ay, _)| (ax, ay)));
    (armee.max(ort).clamp(0.0, 1.0), wo)
}

/// Bedrohung (0..1) an beliebigen Orten wie fuer die Zwecke (Feindarmee im Umkreis gegen die eigene Kraft dort, Naehe der
/// Feindbasis) -- fuer den Gruendungsplaner (op2-ki#7): Verlustchance einer Basis an einem Kandidaten-Ort
pub fn bedrohungAn(welt: &mut dyn Welt, z: &Zustand, orte: &[(i32, i32)]) -> Vec<f64> {
    let p = z.spieler;
    let mut eigen: Vec<(i32, i32, f64)> = Vec::new();
    for u in welt.PlayerVehicleEnum(p) {
        if welt.IsLive(u) && kampfTyp(welt.GetType(u)) { let lo = welt.Location(u); let w = erzwert(welt, u); eigen.push((edX(welt, z, lo), edY(welt, z, lo), w)); }
    }
    for u in welt.PlayerBuildingEnum(p, mapGuardPost) {
        if welt.IsLive(u) { let lo = welt.Location(u); let w = erzwert(welt, u); eigen.push((edX(welt, z, lo), edY(welt, z, lo), w)); }
    }
    let fb = feindbild(welt, z);
    orte.iter().map(|&(x, y)| bedrohung(&fb, &eigen, x, y).0).collect()
}

/// Liegt Basis a (Mitte) zwischen Basis b und dem Feind (Engstelle): a naeher am Feind als b, a naeher an b als der Feind,
/// und der Weg b -> Feind fuehrt grob ueber a (Winkel unter ~45 Grad)
fn liegtDavor(a: (i32, i32), b: (i32, i32), feind: (i32, i32)) -> bool {
    let d2 = |p: (i32, i32), q: (i32, i32)| ((p.0 - q.0).pow(2) + (p.1 - q.1).pow(2)) as f64;
    if d2(a, feind) >= d2(b, feind) || d2(a, b) >= d2(b, feind) { return false; }
    let (ux, uy) = ((a.0 - b.0) as f64, (a.1 - b.1) as f64);
    let (vx, vy) = ((feind.0 - b.0) as f64, (feind.1 - b.1) as f64);
    let n = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
    n > 0.0 && (ux * vx + uy * vy) / n > 0.7
}

/// Zwecke aller Basen neu rechnen (je Spur-Takt, ausserhalb der Basis-Schleife, Startbasis im Zustand)
pub fn zweckeRechnen(welt: &mut dyn Welt, z: &mut Zustand) {
    if z.aktiveBasis != 0 { return; }
    let t = welt.Tick();
    let n = anzahlBasen(z);
    let p = z.spieler;
    let horizont = PAR(p).horizont / 1000.0;
    // Erz: Ertrag der laufenden Routen der Basis (Startbasis im Zustand, die anderen in z.basen) wie die Bilanz (planung/lage.rs):
    // je Route der gemessene Zufluss je Route oder der gelernte Ertrag, mindestens die Schaetzung aus dem Weg Mine -> Schmelze.
    // (zuflussErz ist netto -- Ausgaben abgezogen -- und taugt allein nicht als Foerderung.) Seltenerz zaehlt doppelt.
    let mut routen: Vec<Vec<(Id, Id)>> = vec![Vec::new(); n]; let mut selten: Vec<Vec<(Id, Id)>> = vec![Vec::new(); n];
    for k in 0..n {
        let (mi, si, smi, ssi) = if k == 0 { (z.minenId, z.schmelzeId, z.seltenMineId, z.seltenSchmelzeId) }
            else { let b = &z.basen[k]; (b.minenId, b.schmelzeId, b.seltenMineId, b.seltenSchmelzeId) };
        for i in 0..mi.len() { if mi[i] != 0 && si[i] != 0 && welt.IsLive(mi[i]) && welt.IsLive(si[i]) { routen[k].push((mi[i], si[i])); } }
        for i in 0..smi.len() { if smi[i] != 0 && ssi[i] != 0 && welt.IsLive(smi[i]) && welt.IsLive(ssi[i]) { selten[k].push((smi[i], ssi[i])); } }
    }
    let (re, rs) = (routen.iter().map(|r| r.len()).sum::<usize>(), selten.iter().map(|r| r.len()).sum::<usize>());
    let gemessenJe = if re > 0 { z.zuflussErz / re as f64 } else { 0.0 };
    let jeRoute = |welt: &mut dyn Welt, (m, s): (Id, Id)| {
        let (ml, sl) = (welt.Location(m), welt.Location(s));
        let d = (((ml.x - sl.x).pow(2) + (ml.y - sl.y).pow(2)) as f64).sqrt();
        let geschaetzt = (2.0 * 500.0 * 1000.0 / (300.0 + 60.0 * d)).min(1400.0);
        gemessenJe.max(z.erzJeRouteGelernt).max(geschaetzt)
    };
    let mut erz = [0.0f64; MAX_BASEN];
    for k in 0..n {
        let mut e = 0.0;
        for &r in &routen[k] { e += jeRoute(welt, r); }
        for &r in &selten[k] { e += 2.0 * if z.zuflussSelten > 0.0 && rs > 0 { z.zuflussSelten / rs as f64 } else { jeRoute(welt, r) / 2.0 }; }
        erz[k] = e * horizont;
    }
    // Platz: Kolonie-Gebaeude je Basis; dazu eigene Kampfkraft (Fahrzeuge, Wachtuerme) fuer die Bedrohung
    let mut platz = [0.0f64; MAX_BASEN];
    for typ in PLATZ_TYPEN {
        for u in welt.PlayerBuildingEnum(p, typ) {
            if !welt.IsLive(u) { continue; }
            let lo = welt.Location(u); let k = naechsteBasis(z, edX(welt, z, lo), edY(welt, z, lo));
            platz[k] += erzwert(welt, u);
        }
    }
    let mut eigen: Vec<(i32, i32, f64)> = Vec::new();
    for u in welt.PlayerVehicleEnum(p) {
        if welt.IsLive(u) && kampfTyp(welt.GetType(u)) { let lo = welt.Location(u); let w = erzwert(welt, u); eigen.push((edX(welt, z, lo), edY(welt, z, lo), w)); }
    }
    for u in welt.PlayerBuildingEnum(p, mapGuardPost) {
        if welt.IsLive(u) { let lo = welt.Location(u); let w = erzwert(welt, u); eigen.push((edX(welt, z, lo), edY(welt, z, lo), w)); }
    }
    let fb = feindbild(welt, z);
    // Glaetten (erste Messung: direkt)
    let a = (SPUR_TAKT as f64 / ZWECK_GLAETTUNG).min(1.0);
    let ab = 1.0 - (SPUR_TAKT as f64 / FRONT_ABKLINGEN).min(1.0);
    let glatt = |alt: f64, neu: f64, erst: bool| if erst { neu } else { alt + a * (neu - alt) };
    for k in 0..n {
        let erst = z.basen[k].zweckSeit == 0;
        let b = &mut z.basen[k];
        b.zweck[ZWECK_ERZ] = glatt(b.zweck[ZWECK_ERZ], erz[k], erst);
        b.zweck[ZWECK_PLATZ] = glatt(b.zweck[ZWECK_PLATZ], platz[k], erst);
    }
    // gemessener Wert je Basis (Erz + Platz): Grundlage und Obergrenze fuer Front und Zuflucht
    let gemessen: Vec<f64> = (0..n).map(|k| z.basen[k].zweck[ZWECK_ERZ] + z.basen[k].zweck[ZWECK_PLATZ]).collect();
    let mitten: Vec<(i32, i32)> = (0..n).map(|k| mitte(z, k)).collect();
    let bed: Vec<(f64, Option<(i32, i32)>)> = mitten.iter().map(|&(x, y)| bedrohung(&fb, &eigen, x, y)).collect();
    // Gefaehrdung der Startbasis gleitend fuer den Gruendungsplaner (Anlaesse Ausweichen/Front, op2-ki#23; nur gemerkt)
    super::gruendung::belagerungMessen(p, t, bed[0].0);
    for k in 0..n {
        // Front: was die Basis schuetzt (sich selbst + Basen, vor denen sie zum Feind hin liegt) x Bedrohung, hoechstens der
        // geschuetzte Wert
        let mut geschuetzt = gemessen[k];
        if let Some(feind) = bed[k].1 {
            for j in 0..n { if j != k && liegtDavor(mitten[k], mitten[j], feind) { geschuetzt += gemessen[j]; } }
        }
        let front = (geschuetzt * bed[k].0).min(geschuetzt);
        // Zuflucht: Kolonie-Wert der Startbasis x (Gefaehrdung daheim - hier), hoechstens der Kolonie-Wert
        let kolonie = z.basen[0].zweck[ZWECK_PLATZ];
        // (nur gegruendete Basen: ein Eintrag ohne Kommandozentrale ist noch keine Zuflucht)
        let zuflucht = if k == 0 || z.basen[k].gruendung == 0 { 0.0 } else { (kolonie * (bed[0].0 - bed[k].0).max(0.0)).min(kolonie) };
        let erst = z.basen[k].zweckSeit == 0;
        let b = &mut z.basen[k];
        b.zweck[ZWECK_FRONT] = if erst { front } else { front.max(b.zweck[ZWECK_FRONT] * ab).min(FRONT_GRENZE * geschuetzt) };
        b.zweck[ZWECK_ZUFLUCHT] = glatt(b.zweck[ZWECK_ZUFLUCHT], zuflucht, erst);
        b.bedrohung = bed[k].0;
        // Missionsvorgabe: Mindestanteil am Basiswert
        if b.zweckVorgabe > 0 {
            let i = (b.zweckVorgabe as usize - 1).min(3);
            let rest: f64 = (0..4).filter(|&j| j != i).map(|j| b.zweck[j]).sum();
            let min = rest * ZWECK_MIN_ANTEIL / (1.0 - ZWECK_MIN_ANTEIL);
            b.zweckMin = (min - b.zweck[i]).max(0.0);
        } else { b.zweckMin = 0.0; }
        if b.zweckSeit == 0 { b.zweckSeit = t.max(1); }
    }
}

/// Spur-Zeile "basis": je Basis Mitte, Gruendungsstand, Wert, Zwecke (Erzwert) und Anteile in Prozent, Bedrohung am Ort
pub fn spurBasen(welt: &mut dyn Welt, z: &Zustand) {
    let mut p = Puffer::default();
    p.f(&format!("{{\"t\":{},\"art\":\"basis\",\"p\":{},\"basen\":[", welt.Tick(), z.spieler));
    for k in 0..anzahlBasen(z) {
        let b = &z.basen[k]; let (x, y) = mitte(z, k); let an = zweckAnteile(z, k); let v = zwecke(z, k);
        p.f(&format!("{}{{\"nr\":{},\"x\":{},\"y\":{},\"gruendung\":{},\"wert\":{:.0},\"anteil\":{:.0},\"erz\":{:.0},\"platz\":{:.0},\"front\":{:.0},\"zuflucht\":{:.0},\
\"pz\":[{:.0},{:.0},{:.0},{:.0}],\"bedrohung\":{:.2},\"vorgabe\":\"{}\"{}}}",
            if k > 0 { "," } else { "" }, k, x, y, if k == 0 { 1 } else { b.gruendung }, basisWert(z, k), 100.0 * basisAnteil(z, k),
            v[0], v[1], v[2], v[3], 100.0 * an[0], 100.0 * an[1], 100.0 * an[2], 100.0 * an[3], b.bedrohung,
            if b.zweckVorgabe > 0 { ZWECK_NAMEN[(b.zweckVorgabe as usize - 1).min(3)] } else { "" },
            // Anlass der Gruendung (Gruendungsplaner, op2-ki#7) -- nur wenn gesetzt, sonst bleibt die Zeile wie bisher
            if b.anlass > 0 { format!(",\"anlass\":\"{}\"", ZWECK_NAMEN[(b.anlass as usize - 1).min(3)]) } else { String::new() }));
    }
    p.roh("]}");
    p.schreiben(welt);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn engstelle() {
        // Feind rechts bei (100, 0); Basis a bei (50, 0) liegt vor b (0, 0), nicht umgekehrt; seitlich (0, 60) nicht
        assert!(liegtDavor((50, 0), (0, 0), (100, 0)));
        assert!(!liegtDavor((0, 0), (50, 0), (100, 0)));
        assert!(!liegtDavor((0, 60), (0, 0), (100, 0)));
    }
    #[test]
    fn bedrohung_grenzen() {
        let f = Feindbild { armee: vec![(10, 0, 5000.0)], basen: vec![(200, 0)] };
        let (b, wo) = bedrohung(&f, &[], 0, 0);
        assert!(b > 0.5 && b < 1.0, "{b}");
        assert_eq!(wo, Some((200, 0)));
        let (b2, _) = bedrohung(&f, &[(0, 0, 50000.0)], 0, 0);
        assert!(b2 < b, "eigene Kraft senkt die Bedrohung");
        let leer = Feindbild { armee: vec![], basen: vec![] };
        assert_eq!(bedrohung(&leer, &[], 0, 0), (0.0, None));
    }
    #[test]
    fn personal_gewicht_der_basen() {
        // op2-ki#10: Startbasis = 1, andere nach Wert gegen die Startbasis, begrenzt auf 1 +- Spanne; nur eine Basis: 1
        let mut z = Zustand::null();
        z.anzahlBasen = 1;
        assert_eq!(personalGewicht(&z, 0, 0.3), 1.0);
        z.anzahlBasen = 3;
        z.basen[0].zweck = [1000.0, 1000.0, 0.0, 0.0];
        z.basen[1].zweck = [3000.0, 0.0, 0.0, 0.0];
        z.basen[2].zweck = [100.0, 0.0, 0.0, 0.0];
        z.basen[1].gruendung = 1; z.basen[2].gruendung = 1;
        assert_eq!(personalGewicht(&z, 0, 0.3), 1.0);
        assert!((personalGewicht(&z, 1, 0.3) - 1.3).abs() < 1e-9);
        assert!((personalGewicht(&z, 2, 0.3) - 0.7).abs() < 1e-9);
        z.basen[2].zweck = [1800.0, 0.0, 0.0, 0.0];
        assert!((personalGewicht(&z, 2, 0.3) - 0.9).abs() < 1e-9);
        // noch ohne Wert oder in Gruendung: neutral
        z.basen[2].zweck = [0.0; 4];
        assert_eq!(personalGewicht(&z, 2, 0.3), 1.0);
        z.basen[1].gruendung = 0;
        assert_eq!(personalGewicht(&z, 1, 0.3), 1.0);
        z.basen[1].gruendung = 1;
        // Spanne 0: alle gleich
        assert_eq!(personalGewicht(&z, 1, 0.0), 1.0);
    }
    #[test]
    fn anteile_und_vorgabe() {
        let mut z = Zustand::null();
        z.anzahlBasen = 2;
        z.basen[0].zweck = [600.0, 400.0, 0.0, 0.0];
        z.basen[1].zweck = [1000.0, 0.0, 0.0, 0.0];
        assert!((basisAnteil(&z, 1) - 0.5).abs() < 1e-9);
        assert!((zweckAnteile(&z, 0)[ZWECK_ERZ] - 0.6).abs() < 1e-9);
        zweckVorgeben(&mut z, 1, Some(ZWECK_FRONT));
        assert_eq!(z.basen[1].zweckVorgabe, 3);
        // Zuschlag zaehlt im Wert, bleibt aber ausserhalb der geglaetteten Zwecke
        z.basen[1].zweckMin = 1000.0;
        assert_eq!(zwecke(&z, 1), [1000.0, 0.0, 1000.0, 0.0]);
        assert_eq!(z.basen[1].zweck[ZWECK_FRONT], 0.0);
        assert!((zweckAnteile(&z, 1)[ZWECK_FRONT] - 0.5).abs() < 1e-9);
    }
}
