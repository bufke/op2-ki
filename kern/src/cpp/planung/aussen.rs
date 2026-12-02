//! Aussenposten: gefaehrdet?, Wachen dort (PAR aussenWache: aussenSchwach), Turm fehlt.
use super::*;
use super::super::*;
use super::{SCAN_TAKT, WERTUNG_TICK, WERT_WT, WERT_LYNX, MAX_WT, AUSSEN_R, B_KOLONIE, B_ZIEL, B_WIRTSCHAFT, B_VERTEIDIGUNG, B_ANZAHL, BEREICH, TECH_SELTENERZ, GEBAEUDE, snp, ix};

/// C++: bool aussenGefaehrdet(const Zustand& z, int i)  (op2_ki.hpp:1439)
pub fn aussenGefaehrdet(welt: &mut dyn Welt, z: &Zustand, i: i32) -> bool {

    let i = i as usize;
    if z.aussenId[i] == 0 || z.bedrohung == 0 { return false; }
    if z.aussenAngriff[i] != 0 && welt.Tick() - z.aussenAngriff[i] < 10000 { return true; }
    z.feindGeb != 0 && abstand2(welt, z.aussenX[i], z.aussenY[i], z.feindX, z.feindY) < abstand2(welt, z.bx, z.by, z.feindX, z.feindY)
}

/// C++: int aussenFahrzeuge(const Zustand& z, int i)  (op2_ki.hpp:1444)
pub fn aussenFahrzeuge(welt: &mut dyn Welt, z: &Zustand, i: i32) -> i32 {
    if !aussenGefaehrdet(welt, z, i) { return 0; }
    let iu = i as usize;
    if PAR(z.spieler).aussenWache >= 0.5 {
        let n = aussenSchwach(welt, z, i);
        return if z.aussenAngriff[iu] != 0 && welt.Tick() - z.aussenAngriff[iu] < 10000 { n.max(2) } else { n };
    }
    if z.aussenAngriff[iu] != 0 && welt.Tick() - z.aussenAngriff[iu] < 10000 { return 2; }
    if z.bedrohung >= 50 { 1 } else { 0 }
}

/// C++: int aussenTurmFehlt(const Zustand& z)  (op2_ki.hpp:1449)
pub fn aussenTurmFehlt(welt: &mut dyn Welt, z: &Zustand) -> i32 {
    for i in 0..6 {
        if aussenGefaehrdet(welt, z, i) && tuermeBei(welt, z, z.aussenX[i as usize], z.aussenY[i as usize], 6) == 0 { return i; }
    }
    -1
}


/// Rust (PAR schwachstelle, Nutzer 2026-11-17): Schwachstellen vorhersehen -- dieselbe Rechnung wie beim eigenen Angriff
/// (kampf.rs Zermuerben), aus Sicht des Gegners. Ein Aussenposten ist gefaehrdet, wenn er fuer den Gegner lohnender ist als
/// die eigene Basis (Wert / eigene Abwehr dort; Abwehr = Tuerme in 7 Kacheln + eigene Kampffahrzeuge nach Entfernung, voll bis
/// 10, nichts ab 40 Kacheln) und die Feindarmee dort mehr ausrichten kann als die Abwehr. Liefert die Wachen (Lynx), die ihn
/// wieder unter die Basis druecken, hoechstens ein Drittel der eigenen Armee; 0 = nicht gefaehrdet.
pub fn aussenSchwach(welt: &mut dyn Welt, z: &Zustand, i: i32) -> i32 {
    let iu = i as usize;
    if z.aussenId[iu] == 0 || z.feindArmee <= 0 { return 0; }
    let sp = z.spieler;
    let mut eigene: Vec<(i32, i32, i32)> = Vec::new();
    for u in welt.PlayerVehicleEnum(sp) {
        if !welt.IsLive(u) { continue; }
        let w = kampfWert(welt, u); if w <= 0 { continue; }
        let lo = welt.Location(u); eigene.push((edX(welt, z, lo), edY(welt, z, lo), w));
    }
    let mut tuerme: Vec<(i32, i32, i32)> = Vec::new();
    for g in welt.PlayerBuildingEnum(sp, mapGuardPost) {
        if !welt.IsLive(g) { continue; }
        let lo = welt.Location(g); let w = kampfWert(welt, g); tuerme.push((edX(welt, z, lo), edY(welt, z, lo), w));
    }
    let abwehr = |welt: &mut dyn Welt, x: i32, y: i32| -> f64 {
        let mut a = 0.0;
        for &(tx, ty, w) in tuerme.iter() { if abstand2(welt, tx, ty, x, y) <= 7 * 7 { a += w as f64; } }
        for &(ex, ey, w) in eigene.iter() {
            let d = (abstand2(welt, ex, ey, x, y) as f64).sqrt();
            a += w as f64 * (1.0 - (d - 10.0) / 30.0).clamp(0.0, 1.0);
        }
        a
    };
    let aus: Id = z.aussenId[iu];
    if !welt.IsLive(aus) { return 0; }
    let typAus = welt.GetType(aus);
    let wOut = super::kampf::schwachZielWert(welt, typAus, sp) as f64;
    let wBasis = super::kampf::schwachZielWert(welt, mapCommandCenter, sp) as f64;
    let (ax, ay) = (z.aussenX[iu], z.aussenY[iu]);
    let aOut = abwehr(welt, ax, ay);
    let aBasis = abwehr(welt, z.bx, z.by);
    if wOut / (1.0 + aOut) <= wBasis / (1.0 + aBasis) || (z.feindArmee as f64) <= aOut { return 0; }
    let noetig = wOut * (1.0 + aBasis) / wBasis - 1.0 - aOut;
    let mehr = ((noetig / WERT_LYNX as f64).ceil() as i32).max(1);
    let grenze = (z.eigeneMobil / WERT_LYNX / 3).max(1);
    mehr.min(grenze)
}


/// Umkreis (Kacheln) um die Mitte einer Basis: Tuerme darin zaehlen zu ihrer Abwehr
pub const BASIS_WACHE_UMKREIS: i32 = 16;

/// Kommt die Basis k fuer eine Wache in Frage? Gegruendete automatische Zweitbasis oder der stehende Aussenposten der Mission
/// (zweitbasis::postenSteht; Plan 01.12.: dieselbe Rechnung fuer alle Basen). Die eigene Wache des Postens aus seiner Fabrik
/// (zweitbasis::postenSchritt) zaehlt dort als Abwehr; Fahrzeuge aus der Wache kommen nur dazu, wenn er dann noch schwaecher ist.
pub fn basisWachbar(z: &Zustand, k: usize) -> bool {
    if k == 0 || k >= anzahlBasen(z) { return false; }
    let b = &z.basen[k];
    (b.gruendung == 1 && b.art == BASIS_ZWEIT) || (b.art == BASIS_POSTEN && super::super::zweitbasis::postenSteht(z.spieler, b.zweit))
}

/// Wachen je Basis (op2-ki#11, Plan 01.12.): dieselbe Schwachstellen-Rechnung wie beim Aussenposten (aussenSchwach), fuer
/// die Basen. Attraktivitaet fuer den Gegner = Wert / (1 + Abwehr dort). Wert = Basiswert (zwecke::basisWert, Erzwert im
/// Horizont) + die Kommandozentrale als Ziel (schwachZielWert; eine frisch gegruendete Basis hat noch keinen gemessenen
/// Wert, ihr Verlust kostet aber die Gruendung -- Pruefstand trupp:8: die Kommandozentrale fiel nach ~600 Ticks, bevor
/// irgendetwas kam). Abwehr = Tuerme im Umkreis BASIS_WACHE_UMKREIS + eigene Kampffahrzeuge nach Entfernung (voll bis 10,
/// nichts ab 40 Kacheln) -- ohne die Fahrzeuge der Wache und der Basis-Wachen, die hier verteilt werden (sonst schwankte die
/// Verteilung mit jedem Umzug). Die Wache steht an der Startbasis; Fahrzeug fuer Fahrzeug geht an die Basis mit der hoechsten
/// Attraktivitaet, solange diese ueber der der Startbasis liegt und die Feindarmee dort mehr ausrichten kann als die Abwehr.
/// Hoechstens ein Drittel der eigenen Armee (wie aussenSchwach), mindestens ein Fahrzeug bleibt daheim.
/// Ergebnis: Fahrzeuge je Basis (Index = Basis, 0 = Startbasis bleibt 0).
pub fn basisWachen(welt: &mut dyn Welt, z: &Zustand) -> [i32; MAX_BASEN] {
    let mut aus = [0i32; MAX_BASEN];
    let n = anzahlBasen(z);
    if n <= 1 || z.feindArmee <= 0 || z.wacheAn == 0 { return aus; }
    let sp = z.spieler;
    let kand: Vec<usize> = (1..n).filter(|&k| basisWachbar(z, k)).collect();
    if kand.is_empty() { return aus; }
    // Pool: Wache + Basis-Wachen (die Gruppen der Basen kennt die Kampffuehrung)
    let mut pool: Vec<Id> = Vec::new();
    for g in std::iter::once(z.wache).chain(super::super::kampf::basisWacheGruppen(sp).into_iter()) {
        for v in welt.GroupEnumerator(g) { if welt.IsLive(v) && kaempfer(welt, v) && !pool.contains(&v) { pool.push(v); } }
    }
    if pool.len() < 2 { return aus; }
    let mut vSum = 0i64; for &v in &pool { vSum += kampfWert(welt, v) as i64; }
    let v = (vSum as f64 / pool.len() as f64).max(1.0);
    let mut eigene: Vec<(i32, i32, i32)> = Vec::new();
    for u in welt.PlayerVehicleEnum(sp) {
        if !welt.IsLive(u) || pool.contains(&u) { continue; }
        let w = kampfWert(welt, u); if w <= 0 { continue; }
        let lo = welt.Location(u); eigene.push((edX(welt, z, lo), edY(welt, z, lo), w));
    }
    let mut tuerme: Vec<(i32, i32, i32)> = Vec::new();
    for g in welt.PlayerBuildingEnum(sp, mapGuardPost) {
        if !welt.IsLive(g) { continue; }
        let lo = welt.Location(g); let w = kampfWert(welt, g); tuerme.push((edX(welt, z, lo), edY(welt, z, lo), w));
    }
    let abwehr = |welt: &mut dyn Welt, x: i32, y: i32| -> f64 {
        let mut a = 0.0;
        for &(tx, ty, w) in tuerme.iter() { if abstand2(welt, tx, ty, x, y) <= BASIS_WACHE_UMKREIS * BASIS_WACHE_UMKREIS { a += w as f64; } }
        for &(ex, ey, w) in eigene.iter() {
            let d = (abstand2(welt, ex, ey, x, y) as f64).sqrt();
            a += w as f64 * (1.0 - (d - 10.0) / 30.0).clamp(0.0, 1.0);
        }
        a
    };
    let cc = super::kampf::schwachZielWert(welt, mapCommandCenter, sp) as f64;
    let w0 = super::super::zwecke::basisWert(z, 0) + cc;
    let a0 = abwehr(welt, z.bx, z.by) + v * pool.len() as f64;
    let mut ziele: Vec<(usize, f64, f64)> = Vec::new();   // (Basis, Wert, Abwehr)
    for &k in &kand {
        let wk = super::super::zwecke::basisWert(z, k) + cc;
        let ak = abwehr(welt, z.basen[k].bx, z.basen[k].by);
        ziele.push((k, wk, ak));
    }
    let grenze = ((z.eigeneMobil / WERT_LYNX / 3).max(1) as usize).min(pool.len() - 1);
    let n = wachenVerteilen(w0, a0, &ziele.iter().map(|&(_, w, a)| (w, a)).collect::<Vec<_>>(), v, grenze, z.feindArmee as f64);
    for (i, &(k, _, _)) in ziele.iter().enumerate() { aus[k] = n[i]; }
    aus
}

/// Reine Rechnung von basisWachen: Startbasis (Wert w0, Abwehr a0 mit der ganzen Wache), Ziele (Wert, Abwehr ohne Wache),
/// Fahrzeug fuer Fahrzeug (Wert v) an das attraktivste Ziel, solange es attraktiver ist als die Startbasis und die Feindarmee
/// dort mehr ausrichten kann als die Abwehr; hoechstens `grenze` Fahrzeuge. Ergebnis: Fahrzeuge je Ziel.
pub fn wachenVerteilen(w0: f64, mut a0: f64, ziele: &[(f64, f64)], v: f64, grenze: usize, feindArmee: f64) -> Vec<i32> {
    let mut a: Vec<f64> = ziele.iter().map(|z| z.1).collect();
    let mut n = vec![0i32; ziele.len()];
    for _ in 0..grenze {
        let attr0 = w0 / (1.0 + a0);
        let mut best: Option<(usize, f64)> = None;
        for (i, &(wk, _)) in ziele.iter().enumerate() {
            if feindArmee <= a[i] { continue; }
            let attr = wk / (1.0 + a[i]);
            if attr > attr0 && best.map_or(true, |b| attr > b.1) { best = Some((i, attr)); }
        }
        let Some((i, _)) = best else { break };
        a[i] += v; a0 -= v; n[i] += 1;
    }
    n
}

/// Umkreis (Kacheln) um die Mitte einer Basis, in dem Feindfahrzeuge als Angriff auf sie zaehlen (op2-ki#11 Stufe 3)
pub const ANGRIFF_UMKREIS: i32 = 20;
/// Zeit (Ticks x Lynx), bis ein Feindtrupp eine Basis ohne Abwehr nimmt: Pruefstand trupp:8 -- 8 Laser-Lynx nehmen die
/// Kommandozentrale einer Zweitbasis in ~600 Ticks. Mit Feindwert f faellt sie nach FALL_LYNX_TICKS x WERT_LYNX / f.
pub const FALL_LYNX_TICKS: f64 = 4800.0;
/// Fahrweg eines Kampffahrzeugs je Kachel Luftlinie (Ticks; Schaetzung, Umweg x 1,3 wie bei den ConVecs schon drin)
pub const KAMPF_TICKS_JE_KACHEL: f64 = 20.0;

/// Reine Rechnung der Hilfe bei Angriff (op2-ki#11 Stufe 3, Plan 01.12.): lohnt es, `helfer` (Kampfwert `helferKw`, Erzwert
/// `helferErz`) zur angegriffenen Basis zu schicken? Nutzen = geretteter Wert: Wert der Basis x Anteil, der bei Ankunft noch
/// steht (1 - Fahrzeit / Fallzeit) x Siegchance (eigene Kraft dort / alle Kraft dort). Kosten = Risiko fuer die Helfer
/// (Erzwert x Feind / alle Kraft dort) + was daheim offen bleibt (`offen`, Erzwert). Ohne Uebermacht des Feindes keine Hilfe.
pub fn hilfeLohnt(wert: f64, feind: f64, abwehr: f64, helferKw: f64, helferErz: f64, fahrt: f64, fall: f64, offen: f64) -> (bool, f64, f64) {
    if feind <= abwehr || helferKw <= 0.0 { return (false, 0.0, 0.0); }
    let rett = (1.0 - fahrt / fall.max(1.0)).clamp(0.0, 1.0);
    let alle = feind + abwehr + helferKw;
    let nutzen = wert * rett * (abwehr + helferKw) / alle;
    let kosten = helferErz * feind / alle + offen;
    (nutzen > kosten, nutzen, kosten)
}

/// Hilfe fuer angegriffene Basen (op2-ki#11 Stufe 3): je gegruendeter Zweitbasis (basisWachbar) der Feind im Umkreis
/// ANGRIFF_UMKREIS gegen die Abwehr dort (Tuerme + eigene Fahrzeuge in BASIS_WACHE_UMKREIS). Bei Uebermacht so viele Fahrzeuge
/// aus Wache und Basis-Wachen, dass die Abwehr den Feind um ein Fuenftel uebertrifft (hoechstens die Wache ohne eines), wenn hilfeLohnt:
/// Wert wie bei den Wachen (Basiswert + Kommandozentrale), Fahrzeit von der Wache, offen daheim = Wert der Startbasis x
/// Bedrohung dort x Anteil der Helfer an der Wache. Ergebnis: Fahrzeuge je Basis und je Basis eine Begruendung (leer = kein Angriff).
/// `sammel`: Fahrzeuge der Sammelgruppe, die ebenfalls helfen duerfen (Plan 01.12.: Hilfe aus Wache, Sammelgruppe,
/// Angriffstruppe) -- sie stehen hinter der Wache im Pool, die Kampffuehrung nimmt zuerst aus der Wache.
pub fn basisHilfe(welt: &mut dyn Welt, z: &Zustand, wx: i32, wy: i32, sammel: &[Id]) -> ([i32; MAX_BASEN], Vec<String>) {
    let mut aus = [0i32; MAX_BASEN];
    let mut warum = vec![String::new(); MAX_BASEN];
    let n = anzahlBasen(z);
    if n <= 1 || z.wacheAn == 0 { return (aus, warum); }
    let sp = z.spieler;
    let kand: Vec<usize> = (1..n).filter(|&k| basisWachbar(z, k)).collect();
    if kand.is_empty() { return (aus, warum); }
    let feinde = feindFahrzeuge(welt, z);
    if feinde.is_empty() { return (aus, warum); }
    // Pool wie bei basisWachen: Wache + Basis-Wachen (die Helfer zaehlen nicht als Abwehr dort, sonst pendelten sie heim,
    // sobald sie angekommen sind)
    let mut wache: Vec<Id> = Vec::new();
    for g in std::iter::once(z.wache).chain(super::super::kampf::basisWacheGruppen(sp).into_iter()) {
        for v in welt.GroupEnumerator(g) { if welt.IsLive(v) && kaempfer(welt, v) && !wache.contains(&v) { wache.push(v); } }
    }
    for &v in sammel { if welt.IsLive(v) && kaempfer(welt, v) && !wache.contains(&v) { wache.push(v); } }
    let eigene = eigeneAbwehr(welt, z, &wache);
    if wache.len() < 2 { return (aus, warum); }
    let mut wKw = 0.0; let mut wErz = 0.0;
    for &v in &wache {
        wKw += kampfWert(welt, v) as f64;
        let (t, wf) = (welt.GetType(v), welt.GetWeapon(v));
        wErz += (welt.GetOreCost(t, sp) + if wf > 0 && wf < 128 { welt.GetOreCost(wf, sp) } else { 0 }) as f64;
    }
    let (vKw, vErz) = (wKw / wache.len() as f64, wErz / wache.len() as f64);
    let cc = super::kampf::schwachZielWert(welt, mapCommandCenter, sp) as f64;
    let offen0 = (super::super::zwecke::basisWert(z, 0) + cc) * z.basen[0].bedrohung.clamp(0.0, 1.0);
    let mut frei = wache.len() - 1;
    for &k in &kand {
        let (bx, by) = (z.basen[k].bx, z.basen[k].by);
        let feind: f64 = feinde.iter().filter(|&&(x, y, _)| (x - bx).pow(2) + (y - by).pow(2) <= ANGRIFF_UMKREIS * ANGRIFF_UMKREIS).map(|e| e.2 as f64).sum();
        if feind <= 0.0 { continue; }
        let abwehr: f64 = eigene.iter().filter(|&&(x, y, _)| (x - bx).pow(2) + (y - by).pow(2) <= BASIS_WACHE_UMKREIS * BASIS_WACHE_UMKREIS).map(|e| e.2 as f64).sum();
        if feind <= abwehr { continue; }
        let m = (((feind * 1.2 - abwehr) / vKw.max(1.0)).ceil() as usize).max(1).min(frei);
        if m == 0 { warum[k] = format!("Basis {} angegriffen (Feind {:.0}, Abwehr {:.0}) -- keine Fahrzeuge frei", k, feind, abwehr.max(0.0)); continue; }
        let wert = super::super::zwecke::basisWert(z, k) + cc;
        let fahrt = (((bx - wx).pow(2) + (by - wy).pow(2)) as f64).sqrt() * 1.3 * KAMPF_TICKS_JE_KACHEL;
        let fall = FALL_LYNX_TICKS * WERT_LYNX as f64 / feind;
        let offen = offen0 * m as f64 / wache.len() as f64;
        let (ja, nutzen, kosten) = hilfeLohnt(wert, feind, abwehr, m as f64 * vKw, m as f64 * vErz, fahrt, fall, offen);
        warum[k] = format!("Basis {} angegriffen (Feind {:.0}, Abwehr {:.0}): Hilfe {} Fahrzeug(e) {} -- gerettet {:.0} {} Kosten {:.0} (Fahrt {:.0}, faellt in ~{:.0} Ticks)",
            k, feind, abwehr.max(0.0), m, if ja { "lohnt" } else { "lohnt nicht" }, nutzen, if ja { ">" } else { "<=" }, kosten, fahrt, fall);
        if ja { aus[k] = m as i32; frei -= m; }
    }
    (aus, warum)
}

/// Kraefte am Ort (x, y) (op2-ki#12, Risiko beim Neubau einer Kommandozentrale): Feind-Kampfwert im Umkreis ANGRIFF_UMKREIS
/// und eigene Abwehr (Kampffahrzeuge, fertige Tuerme) im Umkreis BASIS_WACHE_UMKREIS -- wie in basisHilfe
pub fn kraefteAm(welt: &mut dyn Welt, z: &Zustand, x: i32, y: i32) -> (f64, f64) {
    let feind: f64 = feindFahrzeuge(welt, z).iter().filter(|&&(fx, fy, _)| (fx - x).pow(2) + (fy - y).pow(2) <= ANGRIFF_UMKREIS * ANGRIFF_UMKREIS).map(|e| e.2 as f64).sum();
    let abwehr: f64 = eigeneAbwehr(welt, z, &[]).iter().filter(|&&(ex, ey, _)| (ex - x).pow(2) + (ey - y).pow(2) <= BASIS_WACHE_UMKREIS * BASIS_WACHE_UMKREIS).map(|e| e.2 as f64).sum();
    (feind, abwehr)
}

/// Kampffahrzeuge der Feinde: (x, y, Kampfwert)
fn feindFahrzeuge(welt: &mut dyn Welt, z: &Zustand) -> Vec<(i32, i32, i32)> {
    let sp = z.spieler;
    let mut feinde: Vec<(i32, i32, i32)> = Vec::new();
    for p in 0..welt.NoPlayers() {
        if p == sp || welt.IsAlliedTo(sp, p) { continue; }
        for u in welt.PlayerVehicleEnum(p) {
            if !welt.IsLive(u) { continue; }
            let w = kampfWert(welt, u); if w <= 0 { continue; }
            let lo = welt.Location(u); feinde.push((edX(welt, z, lo), edY(welt, z, lo), w));
        }
    }
    feinde
}

/// Eigene Abwehr (x, y, Kampfwert): Kampffahrzeuge ausser `ohne` (den moeglichen Helfern) und fertige Tuerme
fn eigeneAbwehr(welt: &mut dyn Welt, z: &Zustand, ohne: &[Id]) -> Vec<(i32, i32, i32)> {
    let sp = z.spieler;
    let mut eigene: Vec<(i32, i32, i32)> = Vec::new();
    for u in welt.PlayerVehicleEnum(sp) {
        if !welt.IsLive(u) || ohne.contains(&u) { continue; }
        let w = kampfWert(welt, u); if w <= 0 { continue; }
        let lo = welt.Location(u); eigene.push((edX(welt, z, lo), edY(welt, z, lo), w));
    }
    for g in welt.PlayerBuildingEnum(sp, mapGuardPost) {
        if !welt.IsLive(g) || welt.GetCurAction(g) == moObjWait { continue; }
        let lo = welt.Location(g); let w = kampfWert(welt, g); eigene.push((edX(welt, z, lo), edY(welt, z, lo), w));
    }
    eigene
}

/// Laufender Angriff (op2-ki#11, Plan 01.12.: "Ein laufender Angriff bricht nur ab, wenn sich das lohnt"): lohnt es, die
/// Angriffstruppe `truppe` zur angegriffenen Basis umzulenken? Dieselbe Rechnung wie basisHilfe (hilfeLohnt) mit der ganzen
/// Truppe als Helfer, Fahrzeit von ihrer Mitte; was offen bleibt, ist der Ertrag des Angriffs: Erzwert der Truppe x gelernte
/// Quote der Angriffsart (zerstoert / verloren, z.angriffQuote). Die Abwehr dort zaehlt Wache, Basis-Wachen und Tuerme mit --
/// hilft die Wache schon genug, bricht nichts ab. Ergebnis, wenn es sich lohnt: (Basis, Fahrzeit + Fallzeit in Ticks, Begruendung).
pub fn angriffUmlenken(welt: &mut dyn Welt, z: &Zustand, truppe: &[Id]) -> Option<(usize, i32, String)> {
    let n = anzahlBasen(z);
    if n <= 1 { return None; }
    let sp = z.spieler;
    let kand: Vec<usize> = (1..n).filter(|&k| basisWachbar(z, k)).collect();
    let truppe: Vec<Id> = truppe.iter().copied().filter(|&v| welt.IsLive(v) && kaempfer(welt, v)).collect();
    if kand.is_empty() || truppe.is_empty() { return None; }
    let feinde = feindFahrzeuge(welt, z);
    if feinde.is_empty() { return None; }
    let eigene = eigeneAbwehr(welt, z, &truppe);
    let (mut kw, mut erz, mut mx, mut my) = (0.0f64, 0.0f64, 0i64, 0i64);
    for &v in &truppe {
        kw += kampfWert(welt, v) as f64;
        let (t, wf) = (welt.GetType(v), welt.GetWeapon(v));
        erz += (welt.GetOreCost(t, sp) + if wf > 0 && wf < 128 { welt.GetOreCost(wf, sp) } else { 0 }) as f64;
        let lo = welt.Location(v); mx += edX(welt, z, lo) as i64; my += edY(welt, z, lo) as i64;
    }
    let (mx, my) = ((mx / truppe.len() as i64) as i32, (my / truppe.len() as i64) as i32);
    let quote = z.angriffQuote[z.angriffArt.clamp(0, 2) as usize].clamp(0.0, 5.0);
    let offen = erz * quote;
    let cc = super::kampf::schwachZielWert(welt, mapCommandCenter, sp) as f64;
    for &k in &kand {
        let (bx, by) = (z.basen[k].bx, z.basen[k].by);
        let feind: f64 = feinde.iter().filter(|&&(x, y, _)| (x - bx).pow(2) + (y - by).pow(2) <= ANGRIFF_UMKREIS * ANGRIFF_UMKREIS).map(|e| e.2 as f64).sum();
        if feind <= 0.0 { continue; }
        let abwehr: f64 = eigene.iter().filter(|&&(x, y, _)| (x - bx).pow(2) + (y - by).pow(2) <= BASIS_WACHE_UMKREIS * BASIS_WACHE_UMKREIS).map(|e| e.2 as f64).sum();
        if feind <= abwehr { continue; }
        let wert = super::super::zwecke::basisWert(z, k) + cc;
        let fahrt = (((bx - mx).pow(2) + (by - my).pow(2)) as f64).sqrt() * 1.3 * KAMPF_TICKS_JE_KACHEL;
        let fall = FALL_LYNX_TICKS * WERT_LYNX as f64 / feind;
        let (ja, nutzen, kosten) = hilfeLohnt(wert, feind, abwehr, kw, erz, fahrt, fall, offen);
        if ja {
            return Some((k, (fahrt + fall) as i32, format!("Basis {} angegriffen (Feind {:.0}, Abwehr {:.0}): Angriffstruppe ({} Fahrzeuge) kehrt um -- gerettet {:.0} > Kosten {:.0} (Ertrag des Angriffs {:.0}, Fahrt {:.0}, faellt in ~{:.0} Ticks)",
                k, feind, abwehr.max(0.0), truppe.len(), nutzen, kosten, offen, fahrt, fall)));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::wachenVerteilen;
    #[test]
    fn wachen_je_basis() {
        // op2-ki#11: Startbasis Wert 1000 mit 10 Fahrzeugen (Wert 100) -- eine wertvolle ungeschuetzte Zweitbasis bekommt
        // Fahrzeuge, bis sie nicht mehr attraktiver ist als die Startbasis
        let n = wachenVerteilen(1000.0, 1000.0, &[(1000.0, 0.0)], 100.0, 9, 5000.0);
        assert_eq!(n, vec![5]);
        // wertlose Basis: nichts; Grenze greift; Feind zu schwach fuer die Abwehr dort: nichts
        assert_eq!(wachenVerteilen(1000.0, 1000.0, &[(50.0, 0.0)], 100.0, 9, 5000.0), vec![1]);
        assert_eq!(wachenVerteilen(1000.0, 1000.0, &[(1000.0, 0.0)], 100.0, 2, 5000.0), vec![2]);
        assert_eq!(wachenVerteilen(1000.0, 1000.0, &[(1000.0, 600.0)], 100.0, 9, 500.0), vec![0]);
        // zwei Basen: die wertvollere zuerst, beide bekommen etwas
        let n = wachenVerteilen(1000.0, 1000.0, &[(2000.0, 0.0), (500.0, 0.0)], 100.0, 9, 5000.0);
        assert!(n[0] > n[1] && n[1] >= 1, "{n:?}");
    }
    #[test]
    fn hilfe_bei_angriff() {
        use super::hilfeLohnt;
        // wertvolle Basis, Hilfe nah: lohnt; zu weit (faellt vor der Ankunft): nicht; keine Uebermacht: nicht;
        // wertlose Basis gegen teure Helfer: nicht
        assert!(hilfeLohnt(5000.0, 40.0, 0.0, 50.0, 2000.0, 1000.0, 3000.0, 0.0).0);
        assert!(!hilfeLohnt(5000.0, 40.0, 0.0, 50.0, 2000.0, 4000.0, 3000.0, 0.0).0);
        assert!(!hilfeLohnt(5000.0, 40.0, 50.0, 50.0, 2000.0, 1000.0, 3000.0, 0.0).0);
        assert!(!hilfeLohnt(500.0, 40.0, 0.0, 50.0, 2000.0, 1000.0, 3000.0, 0.0).0);
        // was daheim offen bleibt, zaehlt mit
        assert!(!hilfeLohnt(5000.0, 40.0, 0.0, 50.0, 2000.0, 1000.0, 3000.0, 5000.0).0);        // laufender Angriff (angriffUmlenken): der Ertrag des Angriffs steht als offen -- ein ertragreicher Angriff (Quote 2 auf
        // 2000 Erz) bricht fuer eine Basis mit Wert 5000 nicht ab, ein ertragloser (Quote 0,2) schon
        assert!(!hilfeLohnt(5000.0, 40.0, 0.0, 80.0, 2000.0, 1000.0, 3000.0, 2000.0 * 2.0).0);
        assert!(hilfeLohnt(5000.0, 40.0, 0.0, 80.0, 2000.0, 1000.0, 3000.0, 2000.0 * 0.2).0);
    }
    #[test]
    fn turmsoll_je_basis() {
        // op2-ki#11 Stufe 2: Gewicht des Turmsolls gegen die Startbasis -- gleich wertvoll und bedroht: 1; halber Wert: 0,5;
        // bedrohter als daheim: mehr, aber hoechstens 1; wertlos: 0
        use super::super::bauwahl::turmGewicht;
        assert!((turmGewicht(1000.0, 0.5, 1000.0, 0.5) - 1.0).abs() < 1e-9);
        assert!((turmGewicht(1000.0, 0.5, 500.0, 0.5) - 0.5).abs() < 1e-9);
        let g = turmGewicht(1000.0, 0.0, 500.0, 1.0);
        assert!((g - 1.0).abs() < 1e-9, "{g}");
        assert!(turmGewicht(1000.0, 0.5, 500.0, 0.0) < 0.5);
        assert_eq!(turmGewicht(1000.0, 0.5, 0.0, 1.0), 0.0);
    }
}
