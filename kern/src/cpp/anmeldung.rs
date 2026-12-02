//! Anmeldungen knapper Mittel zwischen den Bereichen (Rollen-Umbau Schritt 4, DOKU/bereiche.md). Ein Bereich, der Arbeiter,
//! die Fahrzeugfabrik oder Erz braucht, meldet es hier an; nur dieses Modul schreibt die Wunschfelder des Zustands. Die
//! Rangliste der Ansprueche selbst (Lage, `anspruchDazu`/`beansprucht`) und die Vormerkungen der Bauwahl bleiben, wo sie sind.
use super::*;

/// So lange (Ticks) gilt ein Arbeiterwunsch
pub const WUNSCH_GILT: i32 = 1000;

// ---- Arbeiter --------------------------------------------------------------------------------------------------------
/// Arbeiter fuer ein Gebaeude wuenschen, das sonst nicht laeuft (Fahrzeugfabrik, Strukturfabrik + Bau, geparktes Gebaeude).
/// Die Arbeiter-Rangliste (bau/arbeit.rs) legt dafuer Unwichtigeres still. Ein neuer Wunsch ersetzt den alten.
pub fn arbeiterWuenschen(welt: &mut dyn Welt, z: &mut Zustand, arbeiter: i32, rang: i32) {
    z.wunschArbeiter = arbeiter; z.wunschRang = rang; z.wunschSeit = welt.Tick();
}
/// Wunsch erfuellt (das Gebaeude laeuft wieder)
pub fn arbeiterWunschErledigt(z: &mut Zustand) { z.wunschArbeiter = 0; }
/// Offener Wunsch: (Arbeiter, Rang), solange er juenger als WUNSCH_GILT ist
pub fn arbeiterWunsch(welt: &mut dyn Welt, z: &Zustand) -> Option<(i32, i32)> {
    if z.wunschArbeiter > 0 && welt.Tick() - z.wunschSeit < WUNSCH_GILT { Some((z.wunschArbeiter, z.wunschRang)) } else { None }
}
/// Neue Partie im selben Thread: alle Spieler (globale::zuruecksetzen)
pub fn zuruecksetzen_anmeldung() { FZ_WUNSCH.with(|w| *w.borrow_mut() = [(0, 0, 0, 0); 8]); ERZ_WUNSCH.with(|w| *w.borrow_mut() = [[(0, 0, 0, 0, 0); MAX_BASEN]; 8]); ERZ_MELDUNG.with(|m| *m.borrow_mut() = [[0; MAX_BASEN]; 8]); }
/// Neues Spiel
pub fn zuruecksetzen(z: &mut Zustand) {
    z.wunschArbeiter = 0; z.wunschRang = 0; z.wunschSeit = 0;
    FZ_WUNSCH.with(|w| w.borrow_mut()[(z.spieler & 7) as usize] = (0, 0, 0, 0));
}

// ---- Fahrzeugfabrik --------------------------------------------------------------------------------------------------
/// Truppenfuehrung: Wache, Sammelgruppe oder Reserve unter Soll -- die Fabrikgruppe soll Kampffahrzeuge bauen
pub fn kampfBedarfMelden(z: &mut Zustand, an: bool) { z.gruppenBedarf = if an { 1 } else { 0 }; }
/// Braucht der Kampf Fahrzeuge aus der Fabrik?
pub fn kampfBedarf(z: &Zustand) -> bool { z.gruppenBedarf != 0 }
/// Die zweite Basis wartet auf ConVecs aus der Fabrik der Hauptbasis (nur mit getrennten Basen)
pub fn zweitbasisWartet(z: &Zustand) -> bool { super::modus::vh(z).basenGetrennt && super::zweitbasis::wartetAufFahrzeug(z) }
/// Wer die Fahrzeugfabrik gerade braucht (sie darf dann nicht stillgelegt werden)
#[derive(Clone, Copy)]
pub struct FabrikWuensche { pub kampf: bool, pub zweitbasis: bool, pub befehl: bool }
pub fn fabrikWuensche(welt: &mut dyn Welt, z: &Zustand) -> FabrikWuensche {
    FabrikWuensche { kampf: kampfBedarf(z), zweitbasis: zweitbasisWartet(z), befehl: super::befehl::fahrzeugeOffen(welt, z) }
}
thread_local! {
    /// Wirtschaftsfahrzeug, das eine Basis ohne bereite Fabrik in der Naehe braucht (automatische Zweitbasis: Lastwagen,
    /// Robo-Miner, ConVec, Earthworker): (Typ, Tick, Ziel x, Ziel y in Editor-Kacheln) je Spieler
    static FZ_WUNSCH: std::cell::RefCell<[(i32, i32, i32, i32); 8]> = const { std::cell::RefCell::new([(0, 0, 0, 0); 8]) };
}
/// Eine Basis ohne freie naechste Fabrik wuenscht ein Wirtschaftsfahrzeug fuer ihre Mitte (zx, zy); die Fahrzeugwahl der
/// Startbasis baut es (fahrzeugWahl) in der Fabrik mit der kuerzesten Lieferzeit dorthin (fabrikFuer), die Basis nimmt es
/// dann als freies. Gilt WUNSCH_GILT Ticks, die Basis erneuert ihn, solange er offen ist.
pub fn fahrzeugWuenschen(welt: &mut dyn Welt, z: &Zustand, typ: i32, zx: i32, zy: i32) {
    let t = welt.Tick();
    FZ_WUNSCH.with(|w| w.borrow_mut()[(z.spieler & 7) as usize] = (typ, t, zx, zy));
}
/// Die Fahrzeugwahl hat ein Fahrzeug dieses Typs in Auftrag gegeben: ein offener Wunsch nach diesem Typ ist erfuellt
/// (op2-ki#9; vorher galt er weiter, bis die Basis ein freies Fahrzeug fand -- die Startbasis baute fuer eine Mine der
/// Zweitbasis 4 Robo-Miner in ~1400 Ticks, op2-ki#22)
pub fn fahrzeugWunschErfuellt(z: &Zustand, typ: i32) {
    FZ_WUNSCH.with(|w| { let mut w = w.borrow_mut(); let i = (z.spieler & 7) as usize; if w[i].0 == typ { w[i] = (0, 0, 0, 0); } });
}
/// Offener Fahrzeugwunsch einer anderen Basis (Typ)
pub fn fahrzeugWunsch(welt: &mut dyn Welt, z: &Zustand) -> Option<i32> {
    fahrzeugWunschZiel(welt, z).map(|(typ, _, _)| typ)
}
/// Offener Fahrzeugwunsch mit Ziel: (Typ, x, y in Editor-Kacheln)
pub fn fahrzeugWunschZiel(welt: &mut dyn Welt, z: &Zustand) -> Option<(i32, i32, i32)> {
    let (typ, seit, x, y) = FZ_WUNSCH.with(|w| w.borrow()[(z.spieler & 7) as usize]);
    if typ > 0 && welt.Tick() - seit < WUNSCH_GILT { Some((typ, x, y)) } else { None }
}

// ---- Fahrzeugfabrik-Pool (op2-ki#9 Stufe 2, Plan 01.12.) ---------------------------------------------------------------
/// Lieferzeit (Ticks) eines Fahrzeugs aus einer Fabrik: Warteschlange (Rest des laufenden Auftrags) + Fahrweg zur Zielbasis
/// (Luftlinie x 1,3 fuer Umwege, ConVec-Tempo)
pub fn lieferzeit(warte: f64, wegKacheln: f64) -> f64 { warte.max(0.0) + wegKacheln * 1.3 * super::zweitbasis::CV_TICKS_JE_KACHEL }

/// Fahrzeugfabriken des gemeinsamen Pools: alle laufenden (Strom, Arbeiter, fertig gebaut) des Spielers, ausser denen einer
/// unabhaengigen Basis des Missionsmodus (die baut nur fuer sich, Stufe 4)
pub fn poolFabriken(welt: &mut dyn Welt, z: &Zustand) -> Vec<Id> {
    let sp = z.spieler;
    let alle = super::basiswelt::ohneSicht(|| welt.PlayerBuildingEnum(sp, mapVehicleFactory));
    alle.into_iter().filter(|&v| welt.IsLive(v) && welt.GetCurAction(v) != moObjWait && welt.HasPower(v) && welt.HasWorkers(v)
        && !super::zweitbasis::nichtStart(&*welt, z, v)).collect()
}

/// Die Fabrik des Pools mit der kuerzesten Lieferzeit fuer ein Fahrzeug `typ` an die Editor-Kachel (zx, zy); dazu, ob sie
/// gerade frei ist. Eine belegte Fabrik wartet den Rest ihres Auftrags (bekannt beim Auftrag der Startbasis, sonst die
/// halbe Bauzeit des Typs). None: keine Fabrik laeuft.
pub fn fabrikFuer(welt: &mut dyn Welt, z: &Zustand, typ: i32, zx: i32, zy: i32) -> Option<(Id, bool)> {
    let t = welt.Tick();
    let sp = z.spieler;
    let mut best: Option<(f64, Id, bool)> = None;
    for v in poolFabriken(welt, z) {
        let frei = !welt.IsBusy(v) && welt.GetCurAction(v) == moDone;
        let warte = if frei { 0.0 } else if z.fzTyp != 0 && z.fzVf == v {
            (welt.GetBuildTime(z.fzTyp, sp) * 4 - (t - z.fzSeit)) as f64
        } else { (welt.GetBuildTime(typ, sp) * 2) as f64 };
        let lo = welt.Location(v);
        let (vx, vy) = (edX(welt, z, lo), edY(welt, z, lo));
        let weg = (((vx - zx).pow(2) + (vy - zy).pow(2)) as f64).sqrt();
        let lz = lieferzeit(warte, weg);
        if best.map_or(true, |(b, _, _)| lz < b) { best = Some((lz, v, frei)); }
    }
    best.map(|(_, v, frei)| (v, frei))
}

/// Ein Kampffahrzeug ist dazugekommen oder in Auftrag (fuer die Selbstpruefung)
pub fn kampfFzGesehen(z: &mut Zustand, t: i32) { z.letztesKampfFz = t; }

// ---- Erz -------------------------------------------------------------------------------------------------------------
thread_local! {
    /// Bauwunsch je Basis (op2-ki#9 Stufe 3): (Typ, Rang, Erz, Seltenerz, Tick) je Spieler und Basis-Eintrag
    static ERZ_WUNSCH: std::cell::RefCell<[[(i32, i32, i32, i32, i32); MAX_BASEN]; 8]> = const { std::cell::RefCell::new([[(0, 0, 0, 0, 0); MAX_BASEN]; 8]) };
}
/// Anspruchs-Typ eines Bauwunschs der Basis `nr` in der Rangliste (negativ: kein Gebaeudetyp; `beansprucht(.., ohneVorhaben)`
/// laesst damit genau den eigenen Wunsch aus)
pub fn erzWunschTyp(nr: usize) -> i32 { -100 - nr as i32 }
/// Erz-Rangliste ueber alle Basen (op2-ki#9 Stufe 3, Plan 01.12.): eine Basis ohne eigene Bauwahl (Zweitbasis) meldet ihren
/// naechsten Bau mit Rang (Nutzen, Basiswert als Gewicht) an; die Startbasis traegt ihn in ihre Ansprueche ein
/// (`erzWuenscheEintragen`), so halten wichtigere Bauwuensche jeder Basis ihr Erz gegen unwichtigere jeder anderen.
pub fn erzWuenschen(welt: &mut dyn Welt, z: &Zustand, nr: usize, typ: i32, rang: i32, erz: i32, selten: i32) {
    if nr == 0 || nr >= MAX_BASEN { return; }
    let t = welt.Tick();
    // je Basis ein Wunsch: im selben Schritt bleibt der wichtigste (sonst ersetzte die Fahrzeugfabrik den Turm davor)
    ERZ_WUNSCH.with(|w| { let mut w = w.borrow_mut(); let e = &mut w[(z.spieler & 7) as usize][nr];
        if !(e.0 > 0 && e.4 == t && e.1 >= rang) { *e = (typ, rang, erz, selten, t); } });
}
thread_local! {
    /// letzte Meldung "angemeldet" je Spieler und Basis (Tick)
    static ERZ_MELDUNG: std::cell::RefCell<[[i32; MAX_BASEN]; 8]> = const { std::cell::RefCell::new([[0; MAX_BASEN]; 8]) };
}
/// Darf die Basis `nr` ihren Bauwunsch melden (hoechstens alle 4000 Ticks)?
pub fn erzWunschMelden(welt: &mut dyn Welt, z: &Zustand, nr: usize) -> bool {
    if nr >= MAX_BASEN { return false; }
    let t = welt.Tick();
    ERZ_MELDUNG.with(|m| { let mut m = m.borrow_mut(); let e = &mut m[(z.spieler & 7) as usize][nr];
        if *e != 0 && t - *e < 4000 { false } else { *e = t; true } })
}
/// Offener Bauwunsch der Basis `nr` (Typ)
pub fn erzWunsch(welt: &mut dyn Welt, z: &Zustand, nr: usize) -> Option<i32> {
    if nr >= MAX_BASEN { return None; }
    let (typ, _, _, _, seit) = ERZ_WUNSCH.with(|w| w.borrow()[(z.spieler & 7) as usize][nr]);
    if typ > 0 && welt.Tick() - seit < WUNSCH_GILT { Some(typ) } else { None }
}
/// Das Erz fuer den Bau `typ` reicht: ein Wunsch der Basis `nr` nach diesem Typ ist erledigt
pub fn erzWunschErledigt(z: &Zustand, nr: usize, typ: i32) {
    if nr >= MAX_BASEN { return; }
    ERZ_WUNSCH.with(|w| { let mut w = w.borrow_mut(); let e = &mut w[(z.spieler & 7) as usize][nr]; if e.0 == typ { *e = (0, 0, 0, 0, 0); } });
}
/// Offene Bauwuensche der Zweitbasen (juenger als WUNSCH_GILT) als Ansprueche in die Lage (arbeitErheben, Startbasis)
pub fn erzWuenscheEintragen(welt: &mut dyn Welt, z: &Zustand, l: &mut Lage) {
    let t = welt.Tick();
    let alle = ERZ_WUNSCH.with(|w| w.borrow()[(z.spieler & 7) as usize]);
    for (nr, &(typ, rang, erz, selten, seit)) in alle.iter().enumerate() {
        if typ <= 0 || t - seit >= WUNSCH_GILT { continue; }
        anspruchDazu(welt, l, erzWunschTyp(nr), rang, 0, 0, erz, selten, true);
    }
}
/// Erz fuer etwas vormerken, das Vorrang vor neuen Bauten hat (Aussenposten der Mission, offene Roehren).
/// `nurWennLeer`: den Grund nur setzen, wenn noch keiner eingetragen ist.
pub fn erzVormerken(l: &mut Lage, erz: i32, wofuer: &'static str, nurWennLeer: bool) {
    l.vorErz += erz;
    if !nurWennLeer || l.vorFuer.is_empty() { l.vorFuer = wofuer; }
}

#[cfg(test)]
mod tests {
    use super::lieferzeit;
    #[test]
    fn lieferzeit_des_fabrik_pools() {
        // freie Fabrik weit weg gegen belegte nah: die nahe gewinnt, solange ihr Rest kuerzer ist als der Umweg
        let weit = lieferzeit(0.0, 80.0);
        let nah = lieferzeit(1200.0, 10.0);
        assert!(nah < weit, "{} {}", nah, weit);
        assert!(lieferzeit(5000.0, 10.0) > weit);
        assert_eq!(lieferzeit(-100.0, 0.0), 0.0);
    }
}
