//! Kampfplanung der Rolle Pluenderer (rollen.rs, Probe fuer eigene Bereichsmethoden): statt die Feindbasis zu stuermen,
//! ueberfaellt die Truppe die am schwaechsten bewachte Wirtschaft -- Minen und Schmelzen --, mit kleineren Gruppen und
//! oefter. Die Truppenfuehrung bleibt die des Standards. Gibt es kein Wirtschaftsziel mehr, oder kam lange kein Ueberfall
//! zustande, plant der Standard (damit die Partie zu Ende geht und die Truppe nicht ewig wartet).
//!
//! Raubzug (zugFortsetzen, vor der Truppenfuehrung): ist das Ziel zerstoert, waehlt die Truppe aus der Lage das naechste
//! Wirtschaftsziel von ihrem Standort aus, wenn sie dort noch ueberlegen ist; sonst kehrt sie heim, statt (wie der
//! Standard nach einem Zielangriff) in die Feindbasis weiterzuziehen und dort aufgerieben zu werden.
use super::*;
use super::fuehrung::Truppenlage;

const WIRTSCHAFT: [i32; 4] = [mapCommonOreMine, mapRareOreMine, mapCommonOreSmelter, mapRareOreSmelter];

/// Abstand des Punkts (px, py) von der Strecke (ax, ay)-(bx, by) in Kacheln
fn wegAbstand(px: i32, py: i32, ax: i32, ay: i32, bx: i32, by: i32) -> f64 {
    let (dx, dy) = ((bx - ax) as f64, (by - ay) as f64);
    let l2 = dx * dx + dy * dy;
    let s = if l2 > 0.0 { (((px - ax) as f64 * dx + (py - ay) as f64 * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let (qx, qy) = (ax as f64 + s * dx - px as f64, ay as f64 + s * dy - py as f64);
    (qx * qx + qy * qy).sqrt()
}

/// Lohnendstes Wirtschaftsziel von (vonX, vonY) aus: (Gebaeude, Abwehr, Wert, Weg). Abwehr = alles, was die Truppe auf
/// dem Weg und am Ziel treffen kann: Tuerme in 7 Kacheln der Strecke + feindliche Kampffahrzeuge nach ihrer Entfernung
/// von der Strecke (bis 40 Kacheln voll, ab 100 nichts -- die bewegliche Armee kommt zum Ueberfall, solange er dauert).
/// Wertung = Wert / Abwehr / Weg.
/// `staerke` > 0: nur Ziele, gegen deren Abwehr diese Staerke die verlangte Ueberlegenheit hat.
fn wirtschaftsziel(welt: &mut dyn Welt, z: &Zustand, vonX: i32, vonY: i32, staerke: i32) -> Option<(Id, i32, i32, i32)> {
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
    let mut best: Option<(Id, i32, i32, i32)> = None;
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
                // Abwehr auf dem ganzen Weg (gerade Linie vom Ausgangspunkt zum Ziel), nicht nur am Ziel: liegt die Mine
                // hinter der Feindbasis, trifft die Truppe unterwegs auf deren Tuerme und Armee
                let mut abwehr = 0;
                for &(gx, gy, w) in tuerme.iter() { if wegAbstand(gx, gy, vonX, vonY, bx, by) <= 7.0 { abwehr += w; } }
                for &(fx, fy, w) in feindFz.iter() {
                    let d = wegAbstand(fx, fy, vonX, vonY, bx, by);
                    abwehr += (w as f64 * (1.0 - (d - 40.0) / 60.0).clamp(0.0, 1.0)) as i32;
                }
                if staerke > 0 && (staerke as f64) < abwehr as f64 * PAR(z.spieler).ueberlegenheit { continue; }
                let wert = schwachZielWert(welt, ty, p);
                let weg = (abstand2(welt, bx, by, vonX, vonY) as f64).sqrt();
                let wertung = wert as f64 / (1.0 + abwehr as f64) / (1.0 + weg / 60.0);
                if wertung > bestWertung { bestWertung = wertung; best = Some((b, abwehr, wert, weg as i32)); }
            }
        }
    }
    best
}

/// Kampfplanung des Pluenderers
pub fn pluendern(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, t: i32, tl: &mut Truppenlage) {
    if !matches!(tl, Truppenlage::Frei { .. }) { return super::fuehrung::kampfplanung(welt, z, l, t, tl); }
    // Auftrag der Mission, keine Wirtschaft mehr oder lange kein Angriff (mindestens 20 000 Ticks): wie der Standard
    let ziel = wirtschaftsziel(welt, z, z.bx, z.by, 0);
    let lange = t - z.letzterAngriffStart > (3 * z.zermuerbAbstand).max(20000);
    if ziel.is_none() || lange || super::super::modus::auftrag(welt, z).is_some() {
        return super::fuehrung::kampfplanung(welt, z, l, t, tl);
    }
    if !super::super::modus::eigeneAngriffe(z, t) { return; }
    let Some((ziel, abwehr, wert, _)) = ziel else { return };
    let (mut sw, ueber, gesamt) = super::zermuerben::truppeBemessen(welt, z);
    let Truppenlage::Frei { soll, b, .. } = tl else { return };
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
        if z.kampfModus != 0 { z.pluenderZiel = ziel; }
    }
}

/// Raubzug fortsetzen (vor der Truppenfuehrung des Takts): Ziel zerstoert -> naechstes Wirtschaftsziel vom Standort
/// der Truppe aus, wenn sie dort ueberlegen ist, sonst heim (Abbruch ueber z.pluenderHeim in der Truppenfuehrung).
pub fn zugFortsetzen(welt: &mut dyn Welt, z: &mut Zustand) {
    if z.pluenderZiel == 0 { return; }
    if z.kampfModus == 0 { z.pluenderZiel = 0; z.pluenderHeim = 0; return; }
    if z.kampfModus != 2 { return; }   // Aufmarsch: das Ziel steht
    let ziel: Id = z.pluenderZiel;
    if welt.IsLive(ziel) && welt.OwnerID(ziel) != z.spieler { return; }
    // Ziel erledigt: Staerke und Standort der Truppe
    let (mut mx, mut my, mut k) = (0, 0, 0);
    for v in AngriffEnum(welt, z) { if welt.IsLive(v) && welt.IsVehicle(v) { let lo = welt.Location(v); mx += edX(welt, z, lo); my += edY(welt, z, lo); k += 1; } }
    if k == 0 { z.pluenderZiel = 0; return; }
    let (mx, my) = (mx / k, my / k);
    let mut n = 0; let staerke = angriffWert(welt, z, &mut n);
    match wirtschaftsziel(welt, z, mx, my, staerke) {
        Some((neu, abwehr, wert, weg)) => {
            z.pluenderZiel = neu; z.angriffWunsch = neu;
            let nt = welt.GetType(neu); let nm = name(welt, nt);
            let lo = welt.Location(neu); let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
            melde(welt, z, "kampf", mapLynx, x, y, &text160(format!("Pluendern: Ziel zerstoert, weiter zu {} ({} Kacheln, oertliche Abwehr {}, Wert {}, Truppe {})", nm, weg, abwehr, wert, staerke)));
        }
        None => { z.pluenderZiel = 0; z.pluenderHeim = 1; }
    }
}
