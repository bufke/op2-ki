//! Rollen (Rollen-Umbau Schritt 2, DOKU/bereiche.md): eine Rolle ist ein Typ, der den Trait `Rolle` erfuellt. Jede
//! Bereichsmethode hat als Standard den bisherigen Code; eine Rolle ueberschreibt nur, was sie anders macht -- ganz
//! (eigene Methode) oder ueber Werte und Verhaltensmerkmale. Der Takt (ablauf/schritt.rs) ruft die Bereiche nur noch
//! ueber die aktive Rolle auf, in unveraenderter Reihenfolge. Lage, Buchfuehrung und die Befehle der Mission bleiben im Takt.
//!
//! Neue Rolle: Typ anlegen, `impl Rolle`, in `nach` eintragen (Nummer = Befehl/Parameter `rolle`).
use super::*;
use super::modus::Verhalten;
use super::zustand::Parameter;

pub trait Rolle {
    /// Name fuer Meldungen und die Spur
    fn name(&self) -> &'static str;

    // ---- Profil -------------------------------------------------------------------------------------------------
    /// Werte auf den Parametersatz (nach der Stufe, vor dem Missionsmodus)
    fn werte(&self, _q: &mut Parameter) {}
    /// Verhaltensmerkmale (nach dem Missionsmodus)
    fn verhalten(&self, _v: &mut Verhalten) {}
    /// Darf die KI von sich aus angreifen? (ausser Befehl, Parameter eigeneAngriffe und Schonfrist)
    fn eigeneAngriffe(&self, _z: &Zustand, _t: i32) -> bool { true }
    /// Gegenstoss nach einer abgewehrten Welle?
    fn gegenstoss(&self) -> bool { false }

    // ---- Bereiche des Takts (Reihenfolge wie in schritt) --------------------------------------------------------
    /// Gefechtsfuehrung, jeder AIProc-Aufruf (vor dem Takt)
    fn gefecht(&self, welt: &mut dyn Welt, z: &mut Zustand) { super::gefecht::fuehren(welt, z); }
    /// Bau: Bausaetze, Bauauftraege der BuildingGroup
    /// Stufe Halten (Aussenposten): nur die Gruppe, ihre Plaetze und die Bauliste der Basis, keine Startbausaetze
    fn bau(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
        let voll = stufenAktiv(z).bau == Stufe::Voll;
        if voll { super::bau::vorratPruefen(welt, z); }   // Bausaetze zu Spielbeginn? vor dem ersten Bauauftrag
        hinweis(welt, z, "ki::bauGruppe"); bauGruppe(welt, z, l);
        if voll { hinweis(welt, z, "ki::vorrat"); super::bau::vorratAufbauen(welt, z); }   // Bausaetze, die schon in den Buchten liegen
    }
    /// Personal: Arbeiter-Rangliste, Leerlauf
    fn personal(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, t: i32) {
        hinweis(welt, z, "ki::arbeit"); arbeit(welt, z, l);            // Arbeiter-Rangliste: stilllegen / einschalten
        if t % 200 < TAKT { hinweis(welt, z, "ki::leerlauf"); leerlauf(welt, z, l); }   // untaetige Gebaeude bei Personalmangel stilllegen
    }
    /// Fahrzeugfabrik: was gebaut wird
    fn fahrzeuge(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) { hinweis(welt, z, "ki::fahrzeuge"); fahrzeuge(welt, z, l); }
    /// Kampf: Rahmen (Takt, Stufe), Truppenfuehrung, Kampfplanung, Kamera, EMP-Rakete
    fn kampf(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
        hinweis(welt, z, "ki::kampfFuehrung");
        if let Some(t) = super::kampf::kampfBeginn(welt, z) {
            let mut tl = self.truppe(welt, z, l, t);
            self.kampfplanung(welt, z, l, t, &mut tl);
            super::kampf::kampfEnde(z);
        }
        super::kampf::kamera(welt, z);
        hinweis(welt, z, "ki::empRakete"); empRaketeBauen(welt, z, l);     // Plymouth: EMP-Rakete im Raumhafen
    }
    /// Truppenfuehrung: Gruppen, Sollzahlen, Reserve, Geleit, Rueckzug, laufenden Angriff fortfuehren
    fn truppe(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, t: i32) -> super::kampf::Truppenlage {
        super::kampf::truppenfuehrung(welt, z, l, t)
    }
    /// Kampfplanung: Missionen oder neuer Angriff (Auftrag, Basisangriff, Zermuerben)
    fn kampfplanung(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, t: i32, tl: &mut super::kampf::Truppenlage) {
        super::kampf::kampfplanung(welt, z, l, t, tl);
    }
    /// Reparatur: Garage, Gebaeude
    fn reparatur(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
        hinweis(welt, z, "ki::garage"); garageAblauf(welt, z, l);
        hinweis(welt, z, "ki::reparatur"); reparatur(welt, z, l);          // beschaedigte Gebaeude reparieren
    }
    /// Erz: Seltenerz, Minen, Routen, Lastwagen
    /// Stufe Halten (Aussenposten): nur die Routen, seine Mine baut seine Bauliste
    fn erz(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
        if stufenAktiv(z).erz == Stufe::Halten { hinweis(welt, z, "ki::erzRouten"); super::erz::nurRouten(welt, z, l); return; }
        hinweis(welt, z, "ki::seltenErz"); seltenErz(welt, z, l);          // vor erz(): reserviert den Robo-Miner fuer Seltenerz
        hinweis(welt, z, "ki::erz"); erz(welt, z, l);
    }
    /// Zweite Basis
    fn zweitbasis(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) { super::zweitbasis::schritt(welt, z, l); }
    /// Verteidigung: Mauern an Paessen und Zugaengen
    fn verteidigung(&self, welt: &mut dyn Welt, z: &mut Zustand) {
        super::erweiterung::passMauern(welt, z);
        if !super::befehl::drehbuch(z) { super::mauer::zugangSchritt(welt, z); }   // nur mit PAR.zugangMauer
    }
    /// Kolonie: Bebauungsplan
    fn kolonie(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) { hinweis(welt, z, "ki::vorplan"); super::vorplan::planen(welt, z, l); }
    /// Roehren: Anschluss ueber die BuildingGroup, Roehrenachsen der Bezirke
    fn roehren(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
        hinweis(welt, z, "ki::anschluss"); anschluss(welt, z, l);
        if stufenAktiv(z).roehren == Stufe::Voll { super::bezirke::roehrenSchritt(welt, z); }   // Missionsmodus (PAR bezirke); Aussenposten: nur Anschluesse
    }
    /// Sonderbauten: Raumhafen-Festung, Spinnen je Basis (Missionsmodus)
    fn sonderbauten(&self, welt: &mut dyn Welt, z: &mut Zustand) {
        if !super::befehl::drehbuch(z) { super::bezirke::festungSchritt(welt, z); }
        // Spinnen fuer alle Basen verteilen: sieht alle Spinnen und Spinnenfabriken des Spielers
        if !super::befehl::drehbuch(z) { super::basiswelt::ohneSicht(|| super::zweitbasis::spinnenSchritt(welt, z)); }
    }
    /// Forschung: Vorhersage, Laborbedarf, Selbstpruefung, Themen, Ausbildung, Wissenschaftler
    fn forschung(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
        hinweis(welt, z, "ki::vorhersageMelden"); vorhersageMelden(welt, z, l);   // Techbaum-Vorhersage in die Spur (alle 10000 Ticks)
        hinweis(welt, z, "ki::laborBedarf"); laborBedarf(welt, z, l);        // fehlt der Forschung ein Labor? (alle 1000 Ticks)
        hinweis(welt, z, "ki::selbstpruefung"); selbstpruefung(welt, z, l);   // Widersprueche erkennen (alle 2000 Ticks)
        hinweis(welt, z, "ki::forschung"); forschung(welt, z, l);
        hinweis(welt, z, "ki::ausbildung"); ausbildung(welt, z, l);        // Uni: Wissenschaftler ausbilden
        hinweis(welt, z, "ki::wissenschaftlerVerteilen"); wissenschaftlerVerteilen(welt, z, l);   // laufende Forschungen
    }
    /// Raumfahrt: EDWARD, Solarsatellit
    fn raumfahrt(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
        hinweis(welt, z, "ki::raumfahrt"); raumfahrt(welt, z, l); solarSatellit(welt, z, l);
    }
}

/// Die bisherige KI ohne Rolle
pub struct Standard;
impl Rolle for Standard { fn name(&self) -> &'static str { "keine" } }

/// Rolle aggressiv: verlangt weniger Ueberlegenheit, zermuerbt doppelt so oft, weniger Tuerme
pub struct Angreifer;
impl Rolle for Angreifer {
    fn name(&self) -> &'static str { "aggressiv" }
    fn werte(&self, q: &mut Parameter) {
        q.ueberlegenheit *= 0.85; q.ueberlegMin = q.ueberlegMin.min(0.85); q.zermuerbAbstand *= 0.5; q.turmAnteil *= 0.6;
        q.angriffMarge = q.angriffMarge.min(-0.05);   // Zermuerben auch bei leicht negativer Bilanz
        q.gpRisiko *= 0.6;                             // Gruendungsplaner (op2-ki#7): mutig
    }
}

/// Rolle defensiv: Tuerme an den Paessen und Wache am Pass; greift nur als Gegenstoss nach einer abgewehrten Welle an
pub struct Verteidiger;
impl Rolle for Verteidiger {
    fn name(&self) -> &'static str { "defensiv" }
    // der Turmanteil bleibt, damit fuer den Gegenstoss Fahrzeuge da sind
    // Gruendungsplaner (op2-ki#7): vorsichtig
    fn werte(&self, q: &mut Parameter) { if q.gelaende <= 0.0 { q.gelaende = 1.0; } q.engTuerme = q.engTuerme.max(4.0); q.gpRisiko *= 1.5; }
    fn eigeneAngriffe(&self, z: &Zustand, t: i32) -> bool { super::modus::gegenstoss(z, t) }
    fn gegenstoss(&self) -> bool { true }
}

/// Rolle Kolonie: Ausbau statt Angriff -- Zweitbasen frueher und bis zu zwei, ein zweiter Vermesser erkundet die Baken
pub struct Kolonist;
impl Rolle for Kolonist {
    fn name(&self) -> &'static str { "Kolonie" }
    // halbe Armee genuegt, kein Erzueberschuss noetig, daheim duerfen noch zwei Plaetze offen sein
    fn werte(&self, q: &mut Parameter) {
        q.zweitbasis = q.zweitbasis.max(1.0); q.zbArmee = q.zbArmee.min(0.5); q.zbAnzahl = q.zbAnzahl.max(2.0);
        q.zbUeberschuss = 0.0; q.zbOffen = q.zbOffen.max(2.0); q.zbErz *= 0.5;
        // Gruendungsplaner (op2-ki#7): vorsichtig im Ort (Risiko 1,5), aber Ausbau zaehlt mehr als die Armee (Schwelle 0,75)
        q.gpRisiko *= 1.5; if q.gruendung >= 0.5 { q.zbNutzen *= 0.75; }
    }
    fn verhalten(&self, v: &mut Verhalten) { v.erkunder = true; }
    fn eigeneAngriffe(&self, _z: &Zustand, _t: i32) -> bool { false }
}

/// Rolle Pluenderer (Nr. 4, Probe fuer eine eigene Bereichsmethode): eigene Kampfplanung -- Ueberfaelle auf die am
/// schwaechsten bewachten Minen und Schmelzen mit kleineren Gruppen statt Basisangriff (kampf/pluendern.rs)
pub struct Pluenderer;
impl Rolle for Pluenderer {
    fn name(&self) -> &'static str { "Pluenderer" }
    fn kampfplanung(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, t: i32, tl: &mut super::kampf::Truppenlage) {
        super::kampf::pluendern(welt, z, l, t, tl);
    }
    /// Raubzug: nach dem zerstoerten Ziel das naechste Wirtschaftsziel oder heim, dann die Truppenfuehrung des Standards
    fn truppe(&self, welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, t: i32) -> super::kampf::Truppenlage {
        super::kampf::zugFortsetzen(welt, z);
        super::kampf::truppenfuehrung(welt, z, l, t)
    }
}

/// Rolle nach Nummer (Befehl/Parameter `rolle`): 1 aggressiv, 2 defensiv, 3 Kolonie, 4 Pluenderer, sonst die Standardrolle
pub fn nach(nr: i32) -> &'static dyn Rolle {
    match nr {
        super::modus::ROLLE_AGGRESSIV => &Angreifer,
        super::modus::ROLLE_DEFENSIV => &Verteidiger,
        super::modus::ROLLE_KOLONIE => &Kolonist,
        4 => &Pluenderer,
        _ => &Standard,
    }
}

/// Aktive Rolle des Spielers
pub fn aktiv(z: &Zustand) -> &'static dyn Rolle { nach(super::modus::rolle(z)) }
