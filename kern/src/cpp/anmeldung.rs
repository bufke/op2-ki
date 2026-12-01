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
pub fn zuruecksetzen_anmeldung() { FZ_WUNSCH.with(|w| *w.borrow_mut() = [(0, 0); 8]); }
/// Neues Spiel
pub fn zuruecksetzen(z: &mut Zustand) {
    z.wunschArbeiter = 0; z.wunschRang = 0; z.wunschSeit = 0;
    FZ_WUNSCH.with(|w| w.borrow_mut()[(z.spieler & 7) as usize] = (0, 0));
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
    /// Wirtschaftsfahrzeug, das eine Basis ohne eigene Fabrik braucht (automatische Zweitbasis: Lastwagen, Robo-Miner): (Typ, Tick) je Spieler
    static FZ_WUNSCH: std::cell::RefCell<[(i32, i32); 8]> = const { std::cell::RefCell::new([(0, 0); 8]) };
}
/// Eine Basis ohne bereite eigene Fabrik wuenscht ein Wirtschaftsfahrzeug; die Fahrzeugwahl der Startbasis baut es
/// (fahrzeugWahl), die Basis nimmt es dann als freies. Gilt WUNSCH_GILT Ticks, die Basis erneuert ihn, solange er offen ist.
pub fn fahrzeugWuenschen(welt: &mut dyn Welt, z: &Zustand, typ: i32) {
    let t = welt.Tick();
    FZ_WUNSCH.with(|w| w.borrow_mut()[(z.spieler & 7) as usize] = (typ, t));
}
/// Offener Fahrzeugwunsch einer anderen Basis (Typ)
pub fn fahrzeugWunsch(welt: &mut dyn Welt, z: &Zustand) -> Option<i32> {
    let (typ, seit) = FZ_WUNSCH.with(|w| w.borrow()[(z.spieler & 7) as usize]);
    if typ > 0 && welt.Tick() - seit < WUNSCH_GILT { Some(typ) } else { None }
}
/// Ein Kampffahrzeug ist dazugekommen oder in Auftrag (fuer die Selbstpruefung)
pub fn kampfFzGesehen(z: &mut Zustand, t: i32) { z.letztesKampfFz = t; }

// ---- Erz -------------------------------------------------------------------------------------------------------------
/// Erz fuer etwas vormerken, das Vorrang vor neuen Bauten hat (Aussenposten der Mission, offene Roehren).
/// `nurWennLeer`: den Grund nur setzen, wenn noch keiner eingetragen ist.
pub fn erzVormerken(l: &mut Lage, erz: i32, wofuer: &'static str, nurWennLeer: bool) {
    l.vorErz += erz;
    if !nurWennLeer || l.vorFuer.is_empty() { l.vorFuer = wofuer; }
}
