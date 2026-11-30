//! Kampfplanung der Rolle Pluenderer (rollen.rs, Probe fuer eigene Bereichsmethoden): statt die Feindbasis zu stuermen,
//! ueberfaellt die Truppe die am schwaechsten bewachte Wirtschaft -- Minen und Schmelzen --, mit kleineren Gruppen und
//! oefter. Die Truppenfuehrung bleibt die des Standards. Gibt es kein Wirtschaftsziel mehr, oder kam lange kein Ueberfall
//! zustande, plant der Standard (damit die Partie zu Ende geht und die Truppe nicht ewig wartet).
use super::*;
use super::fuehrung::Truppenlage;

const WIRTSCHAFT: [i32; 4] = [mapCommonOreMine, mapRareOreMine, mapCommonOreSmelter, mapRareOreSmelter];

/// Lohnendstes Wirtschaftsziel: (Gebaeude, oertliche Abwehr, Wert). Abwehr = Tuerme in 7 Kacheln + feindliche
/// Kampffahrzeuge nach Entfernung (bis 10 Kacheln voll, ab 40 nichts); Wertung = Wert / Abwehr / Weg.
fn wirtschaftsziel(welt: &mut dyn Welt, z: &Zustand) -> Option<(Id, i32, i32)> {
    let mut feindFz: Vec<(i32, i32, i32)> = Vec::new();
    for q in 0..welt.NoPlayers() {
        if q == z.spieler || welt.IsAlliedTo(z.spieler, q) { continue; }
        for u in welt.PlayerVehicleEnum(q) {
            if !welt.IsLive(u) { continue; }
            let w = kampfWert(welt, u);
            if w <= 0 { continue; }
            let lo = welt.Location(u);
            feindFz.push((edX(welt, z, lo), edY(welt, z, lo), w));
        }
    }
    let mut best: Option<(Id, i32, i32)> = None;
    let mut bestWertung = -1.0f64;
    for p in 0..welt.NoPlayers() {
        if p == z.spieler || welt.IsAlliedTo(z.spieler, p) { continue; }
        let mut tuerme: Vec<(i32, i32, i32)> = Vec::new();
        for g in welt.PlayerBuildingEnum(p, mapGuardPost) {
            if !welt.IsLive(g) { continue; }
            let gl = welt.Location(g);
            let w = kampfWert(welt, g);
            tuerme.push((edX(welt, z, gl), edY(welt, z, gl), w));
        }
        for &ty in WIRTSCHAFT.iter() {
            for b in welt.PlayerBuildingEnum(p, ty) {
                if !welt.IsLive(b) { continue; }
                let lo = welt.Location(b);
                let (bx, by) = (edX(welt, z, lo), edY(welt, z, lo));
                let mut abwehr = 0;
                for &(gx, gy, w) in tuerme.iter() { if abstand2(welt, gx, gy, bx, by) <= 7 * 7 { abwehr += w; } }
                for &(fx, fy, w) in feindFz.iter() {
                    let d = (abstand2(welt, fx, fy, bx, by) as f64).sqrt();
                    abwehr += (w as f64 * (1.0 - (d - 10.0) / 30.0).clamp(0.0, 1.0)) as i32;
                }
                let wert = schwachZielWert(welt, ty, p);
                let weg = (abstand2(welt, bx, by, z.bx, z.by) as f64).sqrt();
                let wertung = wert as f64 / (1.0 + abwehr as f64) / (1.0 + weg / 60.0);
                if wertung > bestWertung { bestWertung = wertung; best = Some((b, abwehr, wert)); }
            }
        }
    }
    best
}

/// Kampfplanung des Pluenderers
pub fn pluendern(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, t: i32, tl: &mut Truppenlage) {
    if !matches!(tl, Truppenlage::Frei { .. }) { return super::fuehrung::kampfplanung(welt, z, l, t, tl); }
    // Auftrag der Mission, keine Wirtschaft mehr oder lange kein Angriff (mindestens 20 000 Ticks): wie der Standard
    let ziel = wirtschaftsziel(welt, z);
    let lange = t - z.letzterAngriffStart > (3 * z.zermuerbAbstand).max(20000);
    if ziel.is_none() || lange || super::super::modus::auftrag(welt, z).is_some() {
        return super::fuehrung::kampfplanung(welt, z, l, t, tl);
    }
    if !super::super::modus::eigeneAngriffe(z, t) { return; }
    let (Some((ziel, abwehr, wert)), Truppenlage::Frei { soll, b, .. }) = (ziel, tl) else { return };
    let (mut sw, ueber, gesamt) = super::zermuerben::truppeBemessen(welt, z);
    let mut ns = b.ns;
    // kleinere Gruppen als der Standard (die halbe Sammelgruppe, mindestens 3), doppelt so oft, mit der verlangten
    // Ueberlegenheit gegen die oertliche Abwehr
    let klein = (soll.sammelZiel / 2).max(3);
    let ueberlegen = gesamt as f64 >= abwehr as f64 * PAR(z.spieler).ueberlegenheit;
    if z.feindUnterwegs == 0 && gesamt > 0 && (ns >= klein || ueber > 0) && ueberlegen
        && t - z.letzterAngriffStart > z.zermuerbAbstand / 2 {
        let st = welt.GetType(ziel);
        let nm = name(welt, st);
        let text = text160(format!("Pluendern: Ueberfall auf {} (oertliche Abwehr {}, Wert {}, Truppe {})", nm, abwehr, wert, gesamt));
        super::start::losschlagen(welt, z, l, t, soll.fz, ueber, &mut sw, &mut ns, 2, ziel, &text);
    }
}
