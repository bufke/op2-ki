//! Platzwahl der Kolonie (Rollen-Umbau Schritt 5, vorher hilfen/platz.rs): wohin ein Gebaeude kommt -- Drehbuch, Bezirke,
//! Bebauungsplan, am Roehrenstutzen, fern. Dazu die Hindernisse mit dem, was die Kolonie freihaelt.
use super::*;

/// Alle eigenen Gebaeude und geplanten Plaetze (hilfen::hindernisseBasis) und dazu, was die Kolonie freihaelt: den
/// reservierten Platz des Raumhafens samt Festungsrand (Missionsmodus) und die reservierten Plaetze des Bebauungsplans.
/// C++: int hindernisse(const Zustand& z, Rechteck* out, int max)  (op2_ki.hpp:764)
pub fn hindernisse(welt: &mut dyn Welt, z: &Zustand, out: &mut [Rechteck], max: i32) -> i32 {
    let mut n = hindernisseBasis(welt, z, out, max);
    // Missionsmodus: reservierter Platz des Raumhafens samt Festungsrand
    if n < max { if let Some(r) = super::super::bezirke::raumhafenReserve(welt, z) { out[n as usize] = r; n += 1; } }
    // Bebauungsplan (Rust): reservierte Plaetze sind fuer andere Gebaeude belegt (ohne Stutzen -- dort steht noch nichts)
    for q in super::super::vorplan::reserviert(z) {
        if n >= max { break; }
        out[n as usize] = Rechteck { x0: q.x0, y0: q.y0, w: q.w, h: q.h, stutzen: false };
        n += 1;
    }
    n
}

thread_local! { static OHNE_PLAN: std::cell::Cell<bool> = std::cell::Cell::new(false); }
/// Aussenposten der Mission: Plaetze ohne den Bebauungsplan der Hauptbasis waehlen (sonst landet die Schmelze daheim)
pub fn ohnePlan(an: bool) { OHNE_PLAN.with(|c| c.set(an)); }
pub fn zuruecksetzen_platzwahl() { OHNE_PLAN.with(|c| c.set(false)); }

/// Bauplatz fuer `typ` waehlen: Drehbuch, Bezirke, Bebauungsplan (grosse Gebaeude), am Roehrenstutzen, fern (PAR platzFern),
/// Plan als Rueckfall. Liefert den Platz-Eintrag in z.plaetze oder -1. Rust 2026-11-18 aufgeteilt (Verhalten gleich).
/// C++: int platzWaehlen(Zustand& z, int typ)  (op2_ki.hpp:882)
pub fn platzWaehlen(welt: &mut dyn Welt, z: &mut Zustand, typ: i32) -> i32 {
    // Drehbuch der Mission: Gebaeude mit befohlenem Ort
    if let Some(i) = super::super::befehl::platzWunsch(welt, z, typ) { return i; }
    let planErlaubt = !OHNE_PLAN.with(|c| c.get());
    // Missionsmodus (PAR bezirke): die Hauptbasis waechst in Bezirken (bezirke.rs); Kern, Tuerme und Minen wie bisher
    if PAR(z.spieler).bezirke >= 0.5 && typ != mapGuardPost && typ != mapCommonOreMine && typ != mapRareOreMine {
        if planErlaubt && typ == mapSpaceport { if let Some(i) = super::super::bezirke::raumhafenPlatz(welt, z, typ) { return i; } }
        if planErlaubt { if let Some(i) = super::super::bezirke::platz(welt, z, typ) { return i; } }
        // Kern (und die zweite Basis): luftig mit kurzen Roehren
        if PAR(z.spieler).kernLuft > 0.0 { if let Some(i) = super::super::bezirke::kernPlatz(welt, z, typ) { return i; } }
    }
    // Bebauungsplan (Rust): grosse Gebaeude zuerst auf ihren reservierten Platz; kleine nehmen weiter den besten
    // Stutzenplatz (kuerzeste Roehre, dicht an der Mitte) und weichen nur auf Planplaetze aus, wenn sonst nichts frei ist.
    let gross = { let g = grundflaeche(welt, typ); g.w * g.h > 6 };
    if planErlaubt && gross && typ != mapCommonOreMine && typ != mapRareOreMine && typ != mapGuardPost {
        if let Some((x0, y0)) = super::super::vorplan::ausPlan(welt, z, typ) {
            let i = platzEintrag(welt, z, typ, x0, y0);
            if i >= 0 { melde(welt, z, "plan", typ, x0, y0, &format!("Platz aus dem Bebauungsplan ({},{})", x0, y0)); }
            return i;
        }
    }
    // static Rechteck hin[160] -> lokaler Puffer
    let mut hin = [Rechteck::default(); 160];
    let nh = hindernisse(welt, z, &mut hin, 160);
    let (mut gefunden, mut bestX, mut bestY, verworfen, grund) = platzAmStutzen(welt, z, typ, &hin, nh);
    // Erweiterung (Rust, PAR.platzFern): kein Platz am Stutzen -> naechster freier Platz im Umkreis; anschluss() legt die Roehre.
    // Enge Basis (mp2_05: Ecke zwischen Klippen) bekam sonst nie Grosslabor und Fahrzeugfabrik.
    if !gefunden && PAR(z.spieler).platzFern > 0.0 && hatStutzen(welt, typ) && typ != mapCommandCenter {
        if let Some((x, y)) = platzFernSuchen(welt, z, typ, &hin, nh) { gefunden = true; bestX = x; bestY = y; }
    }
    if planErlaubt && !gefunden && !gross && super::super::vorplan::an(z) && !super::super::vorplan::ausgesetzt() && typ != mapGuardPost {
        if let Some((x0, y0)) = super::super::vorplan::ausPlan(welt, z, typ) {
            let i = platzEintrag(welt, z, typ, x0, y0);
            if i >= 0 { melde(welt, z, "plan", typ, x0, y0, &format!("Platz aus dem Bebauungsplan ({},{}) -- sonst keiner frei", x0, y0)); }
            return i;
        }
    }
    if planErlaubt && !gefunden && super::super::vorplan::an(z) && !super::super::vorplan::ausgesetzt() {
        // Bebauungsplan: die Reservierungen lenken nur um, sie sperren nie ganz -- ohne sie noch einmal suchen (der Plan
        // stellt sich beim naechsten Durchlauf um das neue Gebaeude herum neu auf).
        super::super::vorplan::aussetzen(true);
        let i = platzWaehlen(welt, z, typ);
        super::super::vorplan::aussetzen(false);
        if i >= 0 { super::super::vorplan::neuPlanen(z); }
        return i;
    }
    if !gefunden {
        if selten(welt, z, 6, 1000) {
            let (bx, by) = (z.bx, z.by);
            melde(welt, z, "fehler", typ, bx, by, &format!("kein Bauplatz mit Anschluss ({} verworfen, zuletzt: {})", verworfen, grund));
        }
        return -1;
    }
    platzEintrag(welt, z, typ, bestX, bestY)
}

/// Am Stutzen eines vorhandenen/geplanten Gebaeudes (immer 1 Kachel Abstand); Kommandozentrale nah an der Mitte,
/// Kraftwerke im Ring um die Mitte (Tokamak feindabgewandt). Liefert (gefunden, x, y, verworfen, letzter Grund).
pub fn platzAmStutzen(welt: &mut dyn Welt, z: &mut Zustand, typ: i32, hin: &[Rechteck; 160], nh: i32) -> (bool, i32, i32, i32, &'static str) {
    let g = grundflaeche(welt, typ);
    let mut grund: &'static str = "";
    let mut verworfen = 0;
    let mut bestX = 0; let mut bestY = 0;
    let mut besteWertung: i32 = 1 << 30;
    let mut gefunden = false;
    {
        let zr: &Zustand = &*z;
        let mut pruefen = |welt: &mut dyn Welt, x0: i32, y0: i32, mut wertung: i32| {
            if wertung >= besteWertung { return; }
            if !platzFrei(welt, zr, x0, y0, g.w, g.h, hin, nh, &mut grund) { verworfen += 1; return; }
            wertung += explosionsStrafe(welt, zr, typ, x0, y0, g.w, g.h);
            if wertung >= besteWertung { return; }
            besteWertung = wertung; bestX = x0; bestY = y0; gefunden = true;
        };
        let (mx, my) = (zr.bx, zr.by);
        // Kraftwerke auf die feindabgewandte Seite
        let (mut fux, mut fuy) = (0.0f64, 0.0f64);
        let hinten = typ == mapTokamak && zr.feindGemeldet != 0;
        if hinten { feindRichtung(welt, zr, mx, my, &mut fux, &mut fuy); }
        if !hatStutzen(welt, typ) || typ == mapCommandCenter {
            // Kommandozentrale: so nah wie moeglich an die Basismitte. Kraftwerke: Ring um die Mitte.
            for dy in -12..=12 {
                for dx in -12..=12 {
                    let (x0, y0) = (mx + dx - g.w / 2, my + dy - g.h / 2);
                    let d2 = dx * dx + dy * dy;
                    let mut w: i32;
                    if typ == mapCommandCenter { w = d2; }
                    else { let d = if d2 > 0 { d2 } else { 0 }; w = (d - 49) * (d - 49) / 8 + d / 4; }  // Ring um ~7
                    if hinten { w += (40.0 * (dx as f64 * fux + dy as f64 * fuy)) as i32; }             // zum Feind hin teurer
                    pruefen(welt, x0, y0, w);
                }
            }
        } else {
            // Gebaeude mit Anschluss: an einen Stutzen eines vorhandenen/geplanten Gebaeudes, oder mit dem
            // eigenen Stutzen an dessen Seite -- immer genau 1 Kachel Abstand.
            let wert = |welt: &mut dyn Welt, x0: i32, y0: i32, ausrichtung: i32| -> i32 {
                let (cx, cy) = (x0 + g.w / 2, y0 + g.h / 2);
                abstand2(welt, cx, cy, mx, my) * 4 + ausrichtung
            };
            for i in 0..nh as usize {
                let a = hin[i];
                if !a.stutzen { continue; }
                let (acx, acy) = (a.x0 + a.w / 2, a.y0 + a.h / 2);
                // rechts von A (A's rechter Stutzen trifft unsere linke Seite)
                for y0 in (acy - g.h + 1)..=acy {
                    let v = wert(welt, a.x0 + a.w + 1, y0, (y0 - a.y0).abs());
                    pruefen(welt, a.x0 + a.w + 1, y0, v);
                }
                // unter A (A's unterer Stutzen trifft unsere Oberseite)
                for x0 in (acx - g.w + 1)..=acx {
                    let v = wert(welt, x0, a.y0 + a.h + 1, (x0 - a.x0).abs());
                    pruefen(welt, x0, a.y0 + a.h + 1, v);
                }
                // links von A (unser rechter Stutzen trifft A's linke Seite)
                for y0 in (a.y0 - g.h / 2)..=(a.y0 + a.h - 1 - g.h / 2) {
                    let v = wert(welt, a.x0 - 1 - g.w, y0, (y0 - a.y0).abs());
                    pruefen(welt, a.x0 - 1 - g.w, y0, v);
                }
                // ueber A (unser unterer Stutzen trifft A's Oberseite)
                for x0 in (a.x0 - g.w / 2)..=(a.x0 + a.w - 1 - g.w / 2) {
                    let v = wert(welt, x0, a.y0 - 1 - g.h, (x0 - a.x0).abs());
                    pruefen(welt, x0, a.y0 - 1 - g.h, v);
                }
            }
        }
    }
    (gefunden, bestX, bestY, verworfen, grund)
}

/// Erweiterung (Rust, PAR platzFern): kein Platz am Stutzen -> naechster freier Platz im Umkreis; anschluss() legt die
/// Roehre. Neues Modell: jeder Platz traegt die Laenge seines Anschlusses ans Netz.
pub(super) fn platzFernSuchen(welt: &mut dyn Welt, z: &mut Zustand, typ: i32, hin: &[Rechteck; 160], nh: i32) -> Option<(i32, i32)> {
    let g = grundflaeche(welt, typ);
    let r = PAR(z.spieler).platzFern as i32;
    let (mx, my) = (z.bx, z.by);
    let mut best = (1i32 << 30, 0, 0);
    // Die Roehre kostet Zeit (der Earthworker legt sie Kachel fuer Kachel) -- jeder Platz traegt die Laenge seines
    // Anschlusses ans Netz, nicht nur den Abstand zur Mitte.
    let abst = super::bau::netzAbstand(welt, z, hin, nh);
    let kachel = PAR(z.spieler).roehreKachel;
    let bb = if z.breite < 256 { z.breite } else { 256 };
    for dy in -r..=r { for dx in -r..=r {
        let d2 = dx * dx + dy * dy;
        if d2 > r * r || d2 >= best.0 { continue; }
        let (x0, y0) = (mx + dx - g.w / 2, my + dy - g.h / 2);
        let a = &abst;
        // kuerzester Anschluss ueber eine Seitenkachel der Grundflaeche
        let rr = Rechteck { x0, y0, w: g.w, h: g.h, stutzen: true };
        let mut m = i32::MAX;
        for y in (y0 - 1)..=(y0 + g.h) { for x in (x0 - 1)..=(x0 + g.w) {
            if x < 0 || y < 0 || x >= bb || y * bb + x >= a.len() as i32 { continue; }
            if !super::bau::anGrundflaeche(welt, &rr, x, y) { continue; }
            let v = a[(y * bb + x) as usize];
            if v >= 0 && v < m { m = v; }
        } }
        if m == i32::MAX { continue; } // vom Netz aus nicht zu erreichen
        let vorab = d2 + (m as f64 * kachel) as i32;
        if vorab >= best.0 { continue; }
        let mut gr: &'static str = "";
        if !platzFrei(welt, z, x0, y0, g.w, g.h, hin, nh, &mut gr) { continue; }
        let w = vorab + explosionsStrafe(welt, z, typ, x0, y0, g.w, g.h);
        if w < best.0 { best = (w, x0, y0); }
    } }
    if best.0 < (1 << 30) {
        let (bestX, bestY) = (best.1, best.2);
            melde(welt, z, "bau", typ, bestX, bestY, &format!("kein Platz am Roehrenstutzen -- Platz {},{} ohne Anschluss, die Roehre folgt", bestX, bestY));
        return Some((bestX, bestY));
    }
    None
}
