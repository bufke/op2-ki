//! Plaetze pruefen: Hindernisse (ohne Kolonie-Reservierungen), platzFrei, Explosionsabstand. Die Platzwahl liegt in
//! planung/platzwahl.rs (Kolonie).
use super::*;
use super::super::*;

// Wegefeld je Spieler und Basis (Basis = z.aktiveBasis)
thread_local! { static WEGE: std::cell::RefCell<[[Option<(i32, i32, std::rc::Rc<Vec<i32>>)>; MAX_BASEN]; 8]> = std::cell::RefCell::new(Default::default()); }
pub fn zuruecksetzen_wege() { WEGE.with(|w| *w.borrow_mut() = Default::default()); }

/// Wegabstand (8 Nachbarn, Gelaende) von der eigenen Basismitte, je Spieler alle 2000 Ticks neu; -1 = nicht erreichbar
fn wegFeld(welt: &mut dyn Welt, z: &Zustand) -> std::rc::Rc<Vec<i32>> {
    let sp = (z.spieler & 7) as usize; let bn = basisNr(z); let t = welt.Tick();
    if let Some(f) = WEGE.with(|w| w.borrow()[sp][bn].as_ref().filter(|e| t >= e.0 && t - e.0 < 2000 && e.1 == z.bx * 1024 + z.by).map(|e| e.2.clone())) { return f; }
    let r = super::super::routen::raster(welt, z);
    let (b, h) = (r.b, r.h);
    let mut d = vec![-1i32; (b * h) as usize];
    let mut q = std::collections::VecDeque::new();
    for dy in -2..=2 { for dx in -2..=2 {
        let (x, y) = (z.bx + dx, z.by + dy);
        if x < 0 || y < 0 || x >= b || y >= h { continue; }
        let i = (y * b + x) as usize; if d[i] < 0 { d[i] = 0; q.push_back((x, y)); }
    } }
    while let Some((x, y)) = q.pop_front() {
        let dv = d[(y * b + x) as usize];
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= b || ny >= h { continue; }
            let j = (ny * b + nx) as usize;
            if d[j] >= 0 || !r.frei[j] { continue; }
            if dx != 0 && dy != 0 && !r.frei[(y * b + nx) as usize] && !r.frei[(ny * b + x) as usize] { continue; }
            d[j] = dv + 1; q.push_back((nx, ny));
        }
    }
    let f = std::rc::Rc::new(d);
    WEGE.with(|w| w.borrow_mut()[sp][bn] = Some((t, z.bx * 1024 + z.by, f.clone())));
    f
}

/// Wegabstand (Kacheln, 8 Nachbarn) von der Basismitte zur Kachel; -1 = nicht erreichbar
pub fn wegAbstand(welt: &mut dyn Welt, z: &Zustand, x: i32, y: i32) -> i32 {
    let f = wegFeld(welt, z);
    let b = z.breite.clamp(1, 512);
    if x < 0 || y < 0 || x >= b || y >= z.hoehe { return -1; }
    f.get((y * b + x) as usize).copied().unwrap_or(-1)
}

// Gebaeude eines Typs: fertig + geplant/im Bau
/// C++: int geplant(const Zustand& z, int typ)  (op2_ki.hpp:725)
pub fn geplant(welt: &mut dyn Welt, z: &Zustand, typ: i32) -> i32 {
    let mut n = 0;
    for i in 0..z.anzahlPlaetze as usize {
        if z.plaetze[i].typ as i32 == typ && (z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT) { n += 1; }
    }
    n
}

// Bauplatz: jedes Gebaeude bringt zwei Roehrenstuecke mit (rechts, unten, Mitte der Seite im 1 Kachel breiten Rand;
// ausser Kraftwerken und Minen). Gebaeude stehen genau 1 Kachel auseinander, Stutzen trifft die Seite des anderen.

/// C++: bool hatStutzen(int typ)  (op2_ki.hpp:747)
pub fn hatStutzen(welt: &mut dyn Welt, typ: i32) -> bool {
    match typ {
        mapTokamak | mapMHDGenerator | mapSolarPowerArray | mapGeothermalPlant
        | mapCommonOreMine | mapRareOreMine | mapMagmaWell
        | mapGuardPost | mapLightTower => false,
        _ => true,
    }
}

/// C++: Rechteck rechteckUm(int typ, int cx, int cy)  (op2_ki.hpp:758)
pub fn rechteckUm(welt: &mut dyn Welt, typ: i32, cx: i32, cy: i32) -> Rechteck {        // aus der Mitte (Location)
    let g = grundflaeche(welt, typ);
    Rechteck { x0: cx - g.w / 2, y0: cy - g.h / 2, w: g.w, h: g.h, stutzen: hatStutzen(welt, typ) }
}

/// Alle eigenen Gebaeude und geplanten Plaetze (gesperrte Plaetze als Hindernis ohne Stutzen). Was die Kolonie zusaetzlich
/// freihaelt (Bebauungsplan, Raumhafen), ergaenzt planung::hindernisse.
pub fn hindernisseBasis(welt: &mut dyn Welt, z: &Zustand, out: &mut [Rechteck], max: i32) -> i32 {
    let mut n: i32 = 0;
    // alle Gebaeude des Spielers, auch die anderer Basen (die Sicht der Basis haelt sie sonst fuer frei)
    for &t in GEBAEUDE.iter() {
        let alle = super::super::basiswelt::ohneSicht(|| welt.PlayerBuildingEnum(z.spieler, t));
        for u in alle {
            if n >= max { break; }
            let l = welt.Location(u);
            let (ex, ey) = (edX(welt, z, l), edY(welt, z, l));
            out[n as usize] = rechteckUm(welt, t, ex, ey);
            n += 1;
        }
    }
    let mut i = 0;
    while i < z.anzahlPlaetze && n < max {
        let q = &z.plaetze[i as usize];
        i += 1;
        if q.zustand == P_FREI { continue; }
        let g = grundflaeche(welt, q.typ as i32);
        let st = q.zustand != P_GESPERRT && hatStutzen(welt, q.typ as i32);
        out[n as usize] = Rechteck { x0: q.x0 as i32, y0: q.y0 as i32, w: g.w, h: g.h, stutzen: st };
        n += 1;
    }
    n
}

/// C++: bool ueberlappt(int ax, int ay, int aw, int ah, int bx, int by, int bw, int bh)  (op2_ki.hpp:783)
pub fn ueberlappt(welt: &mut dyn Welt, ax: i32, ay: i32, aw: i32, ah: i32, bx: i32, by: i32, bw: i32, bh: i32) -> bool {
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

// Grundflaeche bebaubar, Rand befahrbar, keine Bake/kein Wrack, nichts Geplantes im Weg,
// kein Roehrenstutzen unter der Grundflaeche.
/// C++: bool platzFrei(const Zustand& z, int x0, int y0, int w, int h, const Rechteck* hin, int nh, const char** grund)  (op2_ki.hpp:789)
pub fn platzFrei(welt: &mut dyn Welt, z: &Zustand, x0: i32, y0: i32, w: i32, h: i32, hin: &[Rechteck], nh: i32, grund: &mut &'static str) -> bool {
    // Rust: aufgezeichnete, noch nicht gebaute Mauern samt Rand und Tore freihalten (sonst raeumt der Bau die Mauer ab)
    if super::super::mauer::geplantIn(z, x0 - 1, y0 - 1, w + 2, h + 2) { *grund = "Mauer geplant"; return false; }
    if super::super::mauer::torIn(z, x0, y0, w, h) { *grund = "Tor"; return false; }
    platzFreiOhneMauer(welt, z, x0, y0, w, h, hin, nh, grund)
}

/// platzFrei ohne die Pruefung auf geplante Mauern (fuer Mauerkacheln selbst: sie duerfen aneinander liegen)
pub fn platzFreiOhneMauer(welt: &mut dyn Welt, z: &Zustand, x0: i32, y0: i32, w: i32, h: i32, hin: &[Rechteck], nh: i32, grund: &mut &'static str) -> bool {
    if !aufKarte(welt, z, x0 - 1, y0 - 1, 2) || !aufKarte(welt, z, x0 + w, y0 + h, 2) { *grund = "Kartenrand"; return false; }
    // Baken freihalten: Grundflaeche der Mine (2x1, Bake rechts) samt Rand
    for i in 0..z.kbN as usize {
        if ueberlappt(welt, x0 - 1, y0 - 1, w + 2, h + 2, z.kbX[i] as i32 - 2, z.kbY[i] as i32 - 1, 4, 3) { *grund = "Bake"; return false; }
    }
    for i in 0..nh as usize {
        let r = &hin[i];
        // Abstand mindestens 1 Kachel: der Rand des einen darf die Grundflaeche des anderen nicht beruehren
        if ueberlappt(welt, x0 - 1, y0 - 1, w + 2, h + 2, r.x0, r.y0, r.w, r.h) { *grund = "Gebaeude/Plan"; return false; }
        if r.stutzen {
            let (sx, sy) = (r.x0 + r.w, r.y0 + r.h / 2);        // rechter Stutzen
            let (ux, uy) = (r.x0 + r.w / 2, r.y0 + r.h);        // unterer Stutzen
            if ueberlappt(welt, x0, y0, w, h, sx, sy, 1, 1) || ueberlappt(welt, x0, y0, w, h, ux, uy, 1, 1) {
                *grund = "Roehrenstutzen"; return false;
            }
        }
    }
    for y in (y0 - 1)..=(y0 + h) {
        for x in (x0 - 1)..=(x0 + w) {
            let c = zelle(welt, z, x, y);
            let innen = x >= x0 && x < x0 + w && y >= y0 && y < y0 + h;
            if if innen { !zelleBebaubar(welt, c) } else { !zelleBefahrbar(welt, c) } {
                *grund = if innen { "Untergrund" } else { "Rand" }; return false;
            }
        }
    }
    let rr = Rect::new(engine(welt, z, x0 - 1, y0 - 1), engine(welt, z, x0 + w, y0 + h));
    for u2 in welt.InRectEnumerator(rr) {
        if welt.IsVehicle(u2) {
            // Fahrende Fahrzeuge sind gleich weg; ein stehendes in der Grundflaeche blockiert den Bau.
            let l = welt.Location(u2);
            let (vx, vy) = (edX(welt, z, l), edY(welt, z, l));
            if vx >= x0 && vx < x0 + w && vy >= y0 && vy < y0 + h && welt.GetCurAction(u2) == moDone && welt.GetType(u2) != mapConVec {
                *grund = "Fahrzeug steht im Weg"; return false;
            }
            continue;
        }
        *grund = if welt.IsBuilding(u2) { "Gebaeude" } else { "Bake/Wrack" };
        return false;
    }
    true
}

// Neuen Eintrag in z.plaetze anlegen (freigewordene wiederverwenden). -1 = voll.
/// C++: int platzEintrag(Zustand& z, int typ, int x0, int y0)  (op2_ki.hpp:833)
pub fn platzEintrag(welt: &mut dyn Welt, z: &mut Zustand, typ: i32, x0: i32, y0: i32) -> i32 {
    let mut k: i32 = -1;
    for i in 0..z.anzahlPlaetze as usize {
        if z.plaetze[i].zustand == P_FREI && z.plaetze[i].convec == 0 { k = i as i32; break; }
    }
    // Missionsmodus: Liste voll -- den aeltesten Eintrag eines stehenden Gebaeudes wiederverwenden (das Gebaeude selbst zaehlt in
    // hindernisse ueber das Spiel), sonst einen seit 30000 Ticks gesperrten Platz. Vorher blieben stehende und gesperrte Plaetze
    // fuer immer belegt: nach 48 Plaetzen baute die KI nichts mehr (cm03 ab Tick ~245 000, Hungersnot). Im Mehrspieler-Modus
    // (noch) nicht, damit er gleich bleibt.
    if k < 0 && z.anzahlPlaetze >= MAX_PLAETZE as i32 && super::super::modus::vh(z).plaetzeWiederverwenden {
        let t = welt.Tick();
        let n = z.anzahlPlaetze as usize;
        k = (0..n).filter(|&i| z.plaetze[i].zustand == P_STEHT).min_by_key(|&i| z.plaetze[i].seit).map(|i| i as i32)
            .or_else(|| (0..n).filter(|&i| z.plaetze[i].zustand == P_GESPERRT && t - z.plaetze[i].seit > 30000).min_by_key(|&i| z.plaetze[i].seit).map(|i| i as i32))
            .unwrap_or(-1);
    }
    if k < 0 {
        if z.anzahlPlaetze >= MAX_PLAETZE as i32 { return -1; }
        k = z.anzahlPlaetze;
        z.anzahlPlaetze += 1;
    }
    let t = welt.Tick();
    let p = &mut z.plaetze[k as usize];
    p.x0 = x0 as i16; p.y0 = y0 as i16; p.typ = typ as i16; p.zustand = P_FREI;
    p.convec = 0; p.seit = t; p.versuche = 0; p.raster = -1;
    k
}

// Tokamak und Grosslabor explodieren mit Flaechenschaden: moeglichst 3 Felder Luft zu anderen Gebaeuden. Strafe je
// fehlendem Feld; als Wertung, nicht als Verbot.
/// C++: int explosionsStrafe(const Zustand& z, int typ, int x0, int y0, int w, int h)  (op2_ki.hpp:850)
pub fn explosionsStrafe(welt: &mut dyn Welt, z: &Zustand, typ: i32, x0: i32, y0: i32, w: i32, h: i32) -> i32 {
    let selbst = typ == mapTokamak || typ == mapAdvancedLab;
    let mut strafe = 0;
    let luecke = |bx: i32, by: i32, bw: i32, bh: i32| -> i32 {
        let gr = |a: i32, b: i32| if a > b { a } else { b };
        let dx = gr(0, gr(bx - (x0 + w), x0 - (bx + bw)));
        let dy = gr(0, gr(by - (y0 + h), y0 - (by + bh)));
        gr(dx, dy)
    };
    for &t in GEBAEUDE.iter() {
        if t == mapGuardPost { continue; }
        let expl = t == mapTokamak || t == mapAdvancedLab;
        if !selbst && !expl { continue; }
        for u in welt.PlayerBuildingEnum(z.spieler, t) {
            if !welt.IsLive(u) { continue; }
            let (lx, ly) = (welt.Location(u), welt.Location(u));
            let (ex, ey) = (edX(welt, z, lx), edY(welt, z, ly));
            let r = rechteckUm(welt, t, ex, ey);
            let lu = luecke(r.x0, r.y0, r.w, r.h);
            if lu < 3 { strafe += (3 - lu) * 300; }
        }
    }
    for i in 0..z.anzahlPlaetze as usize {
        let q = &z.plaetze[i];
        if q.zustand == P_FREI || q.typ as i32 == mapGuardPost { continue; }
        if !selbst && q.typ as i32 != mapTokamak && q.typ as i32 != mapAdvancedLab { continue; }
        let g = grundflaeche(welt, q.typ as i32);
        let lu = luecke(q.x0 as i32, q.y0 as i32, g.w, g.h);
        if lu < 3 { strafe += (3 - lu) * 300; }
    }
    strafe
}
