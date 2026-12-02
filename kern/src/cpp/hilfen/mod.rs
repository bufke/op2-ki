//! Hilfen fuer alle Bereiche: Grundflaechen, Namen, Meldungen (melde/selten), Lage erheben, Karte, Plaetze, Kampfwerte, Turmnetz.
//! C++-KI op2_ki.hpp Zeilen 375-1205, uebertragen nach Rust (siehe UEBERSETZUNG.md).
use super::*;

mod karte;
mod platz;
mod kraft;
pub use karte::*;
pub use platz::*;
pub use kraft::*;

/// C++: Groesse grundflaeche(int typ)  (op2_ki.hpp:377)
pub fn grundflaeche(welt: &mut dyn Welt, typ: i32) -> Groesse {
    let (w, h) = match typ {
        mapCommandCenter => (3, 2),
        mapStructureFactory => (4, 3),
        mapVehicleFactory => (4, 3),
        mapTokamak => (2, 2),
        mapMHDGenerator => (2, 2),
        mapSolarPowerArray => (3, 2),
        mapCommonOreSmelter => (4, 3),
        mapRareOreSmelter => (4, 3),
        mapCommonOreMine => (2, 1),
        mapRareOreMine => (2, 1),
        mapCommonStorage => (1, 2),
        mapRareStorage => (1, 2),
        mapAgridome => (3, 2),
        mapResidence => (2, 2),
        mapReinforcedResidence => (3, 2),
        mapAdvancedResidence => (3, 3),
        mapBasicLab => (2, 2),
        mapStandardLab => (3, 2),
        mapAdvancedLab => (3, 3),
        mapMedicalCenter => (2, 2),
        mapNursery => (2, 2),
        mapUniversity => (2, 2),
        mapRecreationFacility => (2, 2),
        mapForum => (2, 2),
        mapDIRT => (3, 2),
        mapGarage => (3, 2),
        mapConsumerFactory => (3, 3),
        mapGuardPost => (1, 1),
        mapLightTower => (1, 1),
        mapGORF => (3, 2),
        mapRobotCommand => (2, 2),
        mapObservatory => (2, 2),
        mapMeteorDefense => (2, 2),
        mapTradeCenter => (2, 2),
        mapSpaceport => (5, 4),
        _ => (2, 2),
    };
    Groesse { w, h }
}

/// C++: const char* name(int typ)  (op2_ki.hpp:418)
pub fn name(welt: &mut dyn Welt, typ: i32) -> &'static str {
    match typ {
        mapCommandCenter => "CommandCenter", mapStructureFactory => "StructureFactory",
        mapVehicleFactory => "VehicleFactory", mapTokamak => "Tokamak",
        mapMHDGenerator => "MHDGenerator", mapSolarPowerArray => "SolarPowerArray",
        mapCommonOreSmelter => "CommonOreSmelter", mapRareOreSmelter => "RareOreSmelter",
        mapCommonOreMine => "CommonOreMine", mapRareOreMine => "RareOreMine",
        mapCommonStorage => "CommonStorage", mapRareStorage => "RareStorage",
        mapAgridome => "Agridome", mapResidence => "Residence",
        mapReinforcedResidence => "ReinforcedResidence", mapAdvancedResidence => "AdvancedResidence",
        mapBasicLab => "BasicLab", mapStandardLab => "StandardLab",
        mapAdvancedLab => "AdvancedLab", mapMedicalCenter => "MedicalCenter",
        mapNursery => "Nursery", mapUniversity => "University",
        mapRecreationFacility => "RecreationFacility", mapForum => "Forum",
        mapDIRT => "DIRT", mapGarage => "Garage",
        mapConsumerFactory => "ConsumerFactory", mapGuardPost => "GuardPost",
        mapLightTower => "LightTower", mapGORF => "GORF",
        mapRobotCommand => "RobotCommand", mapObservatory => "Observatory",
        mapMeteorDefense => "MeteorDefense", mapTradeCenter => "TradeCenter",
        mapConVec => "ConVec", mapCargoTruck => "CargoTruck",
        mapRoboMiner => "RoboMiner", mapRoboSurveyor => "RoboSurveyor",
        mapRoboDozer => "RoboDozer", mapEarthworker => "Earthworker",
        mapScout => "Scout", mapRepairVehicle => "RepairVehicle",
        mapEvacuationTransport => "EvacuationTransport",
        mapLynx => "Lynx", mapPanther => "Panther",
        mapTiger => "Tiger", mapMiningBeacon => "MiningBeacon",
        mapSpaceport => "Spaceport", mapSULV => "SULV",
        mapEDWARDSatellite => "EDWARDSatellite", mapArachnidFactory => "ArachnidFactory",
        mapSpider => "Spider", mapScorpion => "Scorpion",
        mapEMPMissile => "EMPMissile",
        mapLaser => "Laser", mapMicrowave => "Microwave", mapRailGun => "RailGun",
        mapEMP => "EMP", mapRPG => "RPG", mapAcidCloud => "AcidCloud",
        mapESG => "ESG", mapThorsHammer => "ThorsHammer", mapStickyfoam => "Stickyfoam",
        mapStarflare => "Starflare", mapSupernova => "Supernova", mapEnergyCannon => "EnergyCannon",
        mapNone => "-",
        _ => "?",
    }
}

// Zelltypen (siehe mapview/celltypes.py)
/// C++: bool zelleBebaubar(int c)  (op2_ki.hpp:458)
pub fn zelleBebaubar(welt: &mut dyn Welt, c: i32) -> bool { c == 0 || c == 2 || c == 3 || c == 4 || c == 5 || c == 7 || c == 21 }

/// C++: bool zelleRoehre(int c)  (op2_ki.hpp:459)
pub fn zelleRoehre(welt: &mut dyn Welt, c: i32) -> bool { c >= 26 && c <= 31 }

/// C++: bool zelleBefahrbar(int c)  (op2_ki.hpp:460)
pub fn zelleBefahrbar(welt: &mut dyn Welt, c: i32) -> bool { zelleBebaubar(welt, c) || c == 22 || zelleRoehre(welt, c) }

/// C++: int eigeneKostenT(const Zustand& z, const tb::Tech& t)  (op2_ki.hpp:463)
pub fn eigeneKostenT(welt: &mut dyn Welt, z: &Zustand, t: &tb::Tech) -> i32 { if welt.IsEden(z.spieler) { t.eden } else { t.ply } }

/// C++: void hinweis(const Zustand& z, const char* wo)  (op2_ki.hpp:465)
/// Wegmarke fuer das Crash-Log (op2::crash::g_hinweis) -- weggelassen (UEBERSETZUNG.md), leerer Aufruf.
pub fn hinweis(welt: &mut dyn Welt, z: &Zustand, wo: &str) { profil::marke(wo); }

/// Zeitmessung je KI-Abschnitt (nur Rust, nicht Teil der C++-KI): an mit OP2KI_PROFIL=1. Jede hinweis-Marke schliesst den
/// vorigen Abschnitt; "ende" schliesst ohne neuen. bericht() liefert die Summen.
pub mod profil {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    thread_local! {
        static AN: bool = std::env::var("OP2KI_PROFIL").is_ok_and(|v| v == "1");
        static OFFEN: RefCell<Option<(Instant, String)>> = const { RefCell::new(None) };
        static SUMME: RefCell<HashMap<String, (Duration, u64)>> = RefCell::new(HashMap::new());
    }
    pub fn an() -> bool { AN.with(|a| *a) }
    pub fn marke(wo: &str) {
        if !an() { return; }
        let jetzt = Instant::now();
        OFFEN.with(|o| {
            let mut o = o.borrow_mut();
            if let Some((t0, name)) = o.take() {
                SUMME.with(|s| { let mut s = s.borrow_mut(); let e = s.entry(name).or_default(); e.0 += jetzt - t0; e.1 += 1; });
            }
            if wo != "ende" { *o = Some((jetzt, wo.to_string())); }
        });
    }
    /// (Abschnitt, Gesamtzeit, Aufrufe), absteigend nach Zeit.
    pub fn bericht() -> Vec<(String, Duration, u64)> {
        let mut v: Vec<_> = SUMME.with(|s| s.borrow().iter().map(|(k, v)| (k.clone(), v.0, v.1)).collect());
        v.sort_by(|a, b| b.1.cmp(&a.1)); v
    }
}

// Techs fuer das Raumfahrtziel / techs for the space goal
pub const TECH_RAUMFAHRT: i32 = 5405;   // Space Program: Spaceport, SULV, EDWARD
pub const TECH_SELTENERZ: i32 = 5110;   // Rare Ore Processing: Seltenerz-Mine, -Schmelze, -Lager

// Eine Entscheidung mit Begruendung. `was`: bau, kit, fahrzeug, forschung, mine, roehre, warte, fehler, info
/// C++: void melde(const Zustand& z, const char* was, int typ, int x, int y, const char* fmt, ...)  (op2_ki.hpp:551)
pub fn melde(welt: &mut dyn Welt, z: &Zustand, was: &str, typ: i32, x: i32, y: i32, text: &str) {
    // char warum[400] + vsnprintf: hoechstens 399 Zeichen
    let mut ende = text.len().min(399);
    while !text.is_char_boundary(ende) { ende -= 1; }
    let warum = &text[..ende];
    let mut p = Puffer::default();
    p.f(&format!("{{\"t\":{},\"art\":\"entscheid\",\"p\":{},\"was\":", welt.Tick(), z.spieler));
    p.str(was);
    p.f(",\"typ\":"); p.str(name(welt, typ));
    p.f(&format!(",\"x\":{},\"y\":{},\"warum\":", x, y));
    p.str(warum);
    p.roh("}");
    p.schreiben(welt);
}

// Wiederkehrende Meldung hoechstens alle `abstand` Ticks (z.B. "warte auf Erz")
/// C++: bool selten(Zustand& z, int kanal, int abstand)  (op2_ki.hpp:567)
pub fn selten(welt: &mut dyn Welt, z: &mut Zustand, kanal: i32, abstand: i32) -> bool {
    let t = welt.Tick();
    if kanal < 0 || kanal >= 32 { return true; }
    let k = kanal as usize;
    if z.meldungenSeit[k] != 0 && t - z.meldungenSeit[k] < abstand { return false; }
    z.meldungenSeit[k] = t;
    true
}

// Alle Gebaeudetypen, die die KI zaehlt (PlayerBuildingEnum braucht einen Typ).
pub const GEBAEUDE: [i32; 38] = [
    mapCommandCenter, mapStructureFactory, mapVehicleFactory, mapTokamak, mapMHDGenerator, mapSolarPowerArray,
    mapCommonOreSmelter, mapRareOreSmelter, mapCommonOreMine, mapRareOreMine, mapCommonStorage, mapRareStorage,
    mapAgridome, mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab,
    mapAdvancedLab, mapMedicalCenter, mapNursery, mapUniversity, mapRecreationFacility, mapForum, mapDIRT,
    mapGarage, mapConsumerFactory, mapGuardPost, mapLightTower, mapGORF, mapRobotCommand, mapObservatory,
    mapMeteorDefense, mapTradeCenter, mapArachnidFactory, mapSpaceport, mapGeothermalPlant, mapMagmaWell,
];

// enum Mittel (M_ARB..M_SELTEN), struct Anspruch, MAX_ANSPR, MAX_VORHABEN, g_vorhaben: stehen in zustand.rs / globale.rs.

// Summe der Ansprueche auf ein Mittel mit mindestens diesem Rang. Das eigene Vorhaben (gleicher Typ) zaehlt nicht mit.
/// C++: int beansprucht(const Lage& l, int m, int abRang, int ohneVorhaben = -1)  (op2_ki.hpp:627)
pub fn beansprucht(welt: &mut dyn Welt, l: &Lage, m: i32, abRang: i32, ohneVorhaben: i32) -> i32 {
    let mut s = 0;
    for i in 0..l.nAnspr as usize {
        let a = &l.anspr[i];
        if a.rang < abRang || (a.vorhaben && a.typ == ohneVorhaben) { continue; }
        s += a.menge[m as usize];
    }
    s
}

// Hoechster Rang, der ein Mittel beansprucht (-1 = keiner).
/// C++: int hoechsterAnspruch(const Lage& l, int m)  (op2_ki.hpp:637)
pub fn hoechsterAnspruch(welt: &mut dyn Welt, l: &Lage, m: i32) -> i32 {
    let mut r = -1;
    for i in 0..l.nAnspr as usize {
        if l.anspr[i].menge[m as usize] > 0 && l.anspr[i].rang > r { r = l.anspr[i].rang; }
    }
    r
}

/// C++: void anspruchDazu(Lage& l, int typ, int rang, int arb, int wiss, int erz, int selten, bool vorhaben = false)  (op2_ki.hpp:642)
pub fn anspruchDazu(welt: &mut dyn Welt, l: &mut Lage, typ: i32, rang: i32, arb: i32, wiss: i32, erz: i32, selten: i32, vorhaben: bool) {
    if l.nAnspr >= MAX_ANSPR as i32 || (arb <= 0 && wiss <= 0 && erz <= 0 && selten <= 0) { return; }
    let a = &mut l.anspr[l.nAnspr as usize];
    l.nAnspr += 1;
    a.typ = typ; a.rang = rang; a.vorhaben = vorhaben;
    a.menge[M_ARB] = if arb > 0 { arb } else { 0 };
    a.menge[M_WISS] = if wiss > 0 { wiss } else { 0 };
    a.menge[M_ERZ] = if erz > 0 { erz } else { 0 };
    a.menge[M_SELTEN] = if selten > 0 { selten } else { 0 };
}

/// C++: void erhebe(const Zustand& z, Lage& l)  (op2_ki.hpp:649)
pub fn erhebe(welt: &mut dyn Welt, z: &Zustand, l: &mut Lage) {
    l.geb = [0; 128];
    l.fz = [0; 128];
    l.kitsImSpiel = [0; 128];
    l.imBau = [0; 128];
    l.cc = 0; l.sf = 0; l.vf = 0; l.vfAnzahl = 0; l.vfLaeuft = 0; l.kitsFabrik = 0; l.nAnspr = 0; l.seltenSpart = false; l.erzSpart = false;
    let p = z.spieler;
    for &t in GEBAEUDE.iter() {
        for u in welt.PlayerBuildingEnum(p, t) {
            if t >= 0 && t < 128 { l.geb[t as usize] += 1; }
            if t >= 0 && t < 128 && welt.GetCurAction(u) == moObjWait { l.imBau[t as usize] += 1; }   // im Bau (Lauf 13 gemessen: Aktion 6)
            if t == mapCommandCenter && l.cc == 0 { l.cc = u; }
            if t == mapStructureFactory {
                if l.sf == 0 && !super::zweitbasis::nichtStart(&*welt, z, u) { l.sf = u; }
                for bay in 0..6 {
                    let k = welt.GetFactoryCargo(u, bay);
                    if k > 0 && k < 128 { l.kitsImSpiel[k as usize] += 1; l.kitsFabrik += 1; }
                }
            }
            // Missionsmodus: die Fahrzeugfabrik einer unabhaengigen zweiten Basis baut nur fuer sie
            // (auch bevor die Basis sie als ihre eintraegt: im Umkreis der Basis -- sonst rutschte sie kurz in die Liste der
            // Hauptbasis, in deren Fabrikgruppe, und die Hauptfabrik wurde als "weitere" stillgelegt)
            let fremd = t == mapVehicleFactory && super::zweitbasis::nichtStart(&*welt, z, u);
            if t == mapVehicleFactory && l.vf == 0 && !fremd { l.vf = u; }
            if t == mapVehicleFactory && l.vfAnzahl < MAX_VF as i32 && !fremd { l.vfs[l.vfAnzahl as usize] = u; l.vfAnzahl += 1; }
            if t == mapVehicleFactory && welt.HasPower(u) && welt.HasWorkers(u) { l.vfLaeuft += 1; }
        }
    }
    {
        for u in welt.PlayerVehicleEnum(p) {
            let t = welt.GetType(u);
            if t >= 0 && t < 128 { l.fz[t as usize] += 1; }
            if t == mapConVec {
                let k = welt.GetCargo(u);
                if k > 0 && k < 128 { l.kitsImSpiel[k as usize] += 1; }
            }
        }
    }
    l.erz = welt.Ore(p);
    l.erzMax = welt.GetMaxOre(p);
    l.nahrung = welt.FoodStored(p);
    l.nahrungNetto = welt.GetNetFoodProduction(p);
    l.stromFrei = welt.GetAmountPowerAvailable(p);
    l.menschen = welt.Kids(p) + welt.Workers(p) + welt.Scientists(p);
    l.wohnraum = welt.GetTotalResidenceCapacity(p);
    l.wiss = welt.GetNumAvailableScientists(p);
    l.selten = welt.RareOre(p);
    l.seltenMax = welt.GetMaxRareOre(p);
    l.arbFrei = welt.GetNumAvailableWorkers(p);
    l.wissFrei = welt.GetNumAvailableScientists(p);
    l.arbStilllegbar = [0; 11];
    l.vorErz = 0; l.vorSelten = 0; l.vorFuer = "-"; l.vorUeber = 0;
    l.arbFehlt = 0; l.wissFehlt = 0;
    l.unbesetzt = [0; 128];
    l.medKap = welt.GetTotalMedCenterCapacity(p);
    l.freizeitKap = welt.GetTotalRecreationFacilityCapacity(p);
    l.forumKap = welt.GetTotalForumCapacity(p);
    // DIRT-Abdeckung und GORF selbst erheben (keine HFL-Abfrage): angeschlossen = alle Gebaeude ausser Tuermen, Minen, Kraftwerken
    {
        let mut dirt = 0; let mut angeschlossen = 0; l.gorfLaeuft = 0;
        for &t in GEBAEUDE.iter() {
            for u in welt.PlayerBuildingEnum(p, t) {
                if !welt.IsLive(u) { continue; }
                let laeuft = welt.HasPower(u) && (welt.HasWorkers(u) || welt.GetWorkersRequired(t, p) == 0);
                if t == mapDIRT && laeuft { dirt += 1; }
                if t == mapGORF && laeuft { l.gorfLaeuft = 1; }
                if t != mapGuardPost && t != mapCommonOreMine && t != mapRareOreMine && t != mapTokamak && t != mapLightTower && t != mapMagmaWell { angeschlossen += 1; }
            }
        }
        l.angeschlossen = angeschlossen;
        l.dirtAbdeckung = if angeschlossen > 0 { if dirt * 10 * 100 / angeschlossen > 100 { 100 } else { dirt * 10 * 100 / angeschlossen } } else { 100 };
    }
}

/// Lage je Basis (Basen als Instanzen, op2-ki#15): hat der Spieler eine automatische Zweitbasis als Eintrag in `z.basen`
/// (BASIS_ZWEIT, PAR zbInstanz), zaehlt jede Basis in den Bereichen je Basis (Bau, Fahrzeuge, Reparatur, Erz, Kolonie, Roehren)
/// nur ihre eigenen Gebaeude (`geb`, `imBau` durch ihre BasisWelt). Sonst zaehlte die Startbasis z. B. die Seltenerz-Schmelze
/// der Zweitbasis mit, baute keine eigene und legte ihre Seltenerz-Mine an deren Bake (mp2_11 Seed 2). Spielerweit bleiben
/// Lager, Arbeiter, Fahrzeuge, Bausaetze und die Fahrzeugfabriken (die der Zweitbasis baut fuer alle, Lage der Startbasis).
/// None = keine getrennte Lage (nur eine Basis oder nur Aussenposten): die spielerweite gilt.
pub fn lageJeBasis(welt: &mut dyn Welt, z: &Zustand, l: &Lage) -> Option<Lage> {
    if !(1..anzahlBasen(z)).any(|j| z.basen[j].art == BASIS_ZWEIT && z.basen[j].gruendung == 1) { return None; }
    let mut lb = l.clone();
    lb.geb = [0; 128]; lb.imBau = [0; 128];
    for &t in GEBAEUDE.iter() {
        if t < 0 || t >= 128 { continue; }
        if t == mapVehicleFactory { lb.geb[t as usize] = l.geb[t as usize]; lb.imBau[t as usize] = l.imBau[t as usize]; continue; }
        for u in welt.PlayerBuildingEnum(z.spieler, t) {
            lb.geb[t as usize] += 1;
            if welt.GetCurAction(u) == moObjWait { lb.imBau[t as usize] += 1; }
        }
    }
    // Seltenerz-Minen: die der Basis mit der naechsten Seltenerz-Schmelze (op2-ki#29, erz::seltenMinenDerBasis), nicht die in
    // ihrem Gebiet -- sonst zaehlte die Startbasis die Mine im Gebiet einer belieferten Basis nicht und baute immer neue
    {
        let t = mapRareOreMine as usize;
        let m = super::erz::seltenMinenDerBasis(welt, z.spieler);
        lb.geb[t] = m.len() as i32;
        lb.imBau[t] = m.iter().filter(|&&u| welt.GetCurAction(u) == moObjWait).count() as i32;
    }
    // Bedarfe je Basis (op2-ki#21, PAR bedarfJeBasis): im Modus A deckt der Spieler die Kolonie als Ganzes -- fuer ihre Typen
    // gelten die spielerweiten Zahlen, dazu die offenen Plaetze der anderen Basen (Auftraege der Startbasis dort)
    if !super::basiswahl::modusB(z) {
        for t in 0..128i32 {
            if !super::basiswahl::spielerweit(t) { continue; }
            lb.geb[t as usize] = l.geb[t as usize];
            lb.imBau[t as usize] = l.imBau[t as usize] + offenAndere(z, t);
        }
    } else if basisNr(z) == 0 {
        // Modus B: die Startbasis deckt Wohnraum, Nahrung und Moral nur fuer ihre eigenen Leute (die anderen Basen fuer ihre)
        let mut leute = 0;
        for k in 1..anzahlBasen(z) {
            let b = &z.basen[k];
            if b.gruendung != 1 { continue; }
            let (bx, by) = super::zustand::basisMitte(z, k);
            leute += super::basiswahl::leuteDerBasis(welt, z, l, bx, by, super::zweitbasis::BASIS_UMKREIS);
        }
        lb.menschen = (l.menschen - leute).max(0);
        // Kapazitaeten der eigenen Gebaeude: Anteil der eigenen an allen (die Lage zaehlt sie spielerweit)
        let anteil = |eigen: i32, alle: i32, kap: i32| if alle > 0 { kap * eigen.min(alle) / alle } else { kap };
        let w0: i32 = super::basiswahl::WOHNEN.iter().map(|&t| lb.geb[t as usize]).sum();
        let wa: i32 = super::basiswahl::WOHNEN.iter().map(|&t| l.geb[t as usize]).sum();
        lb.wohnraum = anteil(w0, wa, l.wohnraum);
        lb.medKap = anteil(lb.geb[mapMedicalCenter as usize], l.geb[mapMedicalCenter as usize], l.medKap);
        lb.freizeitKap = anteil(lb.geb[mapRecreationFacility as usize], l.geb[mapRecreationFacility as usize], l.freizeitKap);
    }
    Some(lb)
}

/// Offene Plaetze (aufgezeichnet, noch nicht stehend) des Typs an den anderen Basen als der gerade bearbeiteten (op2-ki#21)
pub fn offenAndere(z: &Zustand, typ: i32) -> i32 {
    let a = basisNr(z);
    let mut n = 0;
    for k in 0..anzahlBasen(z) {
        if k == a { continue; }
        // die Felder von Basis k: Basis 0 liegt waehrend des Durchgangs einer anderen in z.basen[a]
        let b = if k == 0 { &z.basen[a] } else { &z.basen[k] };
        for i in 0..b.anzahlPlaetze.max(0) as usize {
            let q = b.plaetze[i];
            if q.typ as i32 == typ && (q.zustand == P_FAHRT || q.zustand == P_BAUT) { n += 1; }
        }
    }
    n
}

/// Befehlsprotokoll (nur Rust, Diagnose): mit OP2KI_BEFEHLE=<Datei> haengt jeder Fahrbefehl "Tick Befehl Einheit x y" an.
/// Im Original (Wine) als Windows-Pfad angeben (Z:\...).
pub fn befehl_log(t: i32, was: &str, u: i32, x: i32, y: i32) {
    use std::io::Write;
    thread_local! {
        static DATEI: std::cell::RefCell<Option<std::fs::File>> = std::cell::RefCell::new(
            std::env::var("OP2KI_BEFEHLE").ok().and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()));
    }
    DATEI.with(|d| if let Some(f) = d.borrow_mut().as_mut() { let _ = writeln!(f, "{t} {was} {u} {x} {y}"); });
}

/// Wie befehl_log, beliebige Argumente: "Tick Name a b c...".
pub fn befehl_log2(t: i32, was: &str, a: &[i32]) {
    let mut s = String::new();
    for v in a { s.push(' '); s.push_str(&v.to_string()); }
    befehl_log_zeile(&format!("{t} {was}{s}"));
}
pub fn befehl_log_zeile(z: &str) {
    use std::io::Write;
    thread_local! {
        static DATEI: std::cell::RefCell<Option<std::fs::File>> = std::cell::RefCell::new(
            std::env::var("OP2KI_BEFEHLE").ok().and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()));
    }
    DATEI.with(|d| if let Some(f) = d.borrow_mut().as_mut() { let _ = writeln!(f, "{z}"); });
}

/// Rust-Erweiterung (neues Modell): Gebaeude im Aufbau? Das Original meldet zur AIProc-Zeit dafuer Aktion 0 (= moDone,
/// gemessen an Mine und Grosslabor), der Rohbau sieht also aus wie ein fertiges, beschaedigtes Gebaeude. Erkennbar am
/// eigenen ConVec mit laufendem Baubefehl an der Bauecke unten rechts der Grundflaeche (Sim: Grosslabor 149..151 x 75..77,
/// ConVec auf 152,78), eine Kachel Spiel -- ein ConVec am Nachbargebaeude steht dort nicht (1 Kachel Abstand).
pub fn imAufbau(welt: &mut dyn Welt, z: &Zustand, b: Id, typ: i32) -> bool {
    let lo = welt.Location(b);
    let (bx, by) = (edX(welt, z, lo), edY(welt, z, lo));
    let r = rechteckUm(welt, typ, bx, by);
    let (ex, ey) = (r.x0 + r.w, r.y0 + r.h);
    for u in welt.PlayerVehicleEnum(z.spieler) {
        if welt.GetType(u) != mapConVec || !welt.IsBusy(u) || welt.GetLastCommand(u) != ctMoBuild { continue; }
        let l = welt.Location(u);
        let (ux, uy) = (edX(welt, z, l), edY(welt, z, l));
        if (ux - ex).abs() <= 1 && (uy - ey).abs() <= 1 { return true; }
    }
    false
}

thread_local! {
    /// angeschlossene Wachtuerme je Spieler: (Tick der Rechnung, Turm-Ids)
    static TURMNETZ: std::cell::RefCell<std::collections::HashMap<i32, (i32, Vec<Id>)>> = std::cell::RefCell::new(std::collections::HashMap::new());
}
pub fn zuruecksetzen_turmnetz() { TURMNETZ.with(|t| t.borrow_mut().clear()); }

/// Rust: haengt der Wachturm `u` im Roehrennetz einer Kommandozentrale seines Besitzers? Flutfuellung in Engine-Kacheln
/// von den Zentralen ueber Roehrenkacheln und Gebaeudeflaechen (4 Nachbarn), je Spieler alle 100 Ticks neu.
pub fn turmAngeschlossen(welt: &mut dyn Welt, u: Id) -> bool {
    let p = welt.OwnerID(u); let t = welt.Tick();
    if let Some(ja) = TURMNETZ.with(|m| m.borrow().get(&p).filter(|e| t - e.0 < 100).map(|e| e.1.contains(&u))) { return ja; }
    use std::collections::{HashMap, HashSet};
    let mut flaeche: HashMap<(i32, i32), bool> = HashMap::new();   // Kachel -> gehoert zu einer Zentrale
    let mut tuerme: Vec<(Id, i32, i32)> = Vec::new();
    for &typ in GEBAEUDE.iter() {
        for b in welt.PlayerBuildingEnum(p, typ) {
            if !welt.IsLive(b) { continue; }
            let l = welt.Location(b);
            if typ == mapGuardPost { tuerme.push((b, l.x, l.y)); }
            let r = rechteckUm(welt, typ, l.x, l.y);
            for y in r.y0..r.y0 + r.h { for x in r.x0..r.x0 + r.w { let e = flaeche.entry((x, y)).or_insert(false); if typ == mapCommandCenter { *e = true; } } }
        }
    }
    let mut netz: HashSet<(i32, i32)> = flaeche.iter().filter(|e| *e.1).map(|e| *e.0).collect();
    let mut q: Vec<(i32, i32)> = netz.iter().cloned().collect();
    let mut k = 0;
    while k < q.len() && netz.len() < 40000 {
        let (x, y) = q[k]; k += 1;
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (x + dx, y + dy);
            if netz.contains(&n) { continue; }
            let c = welt.GetCellType(Loc::new(n.0, n.1));
            if flaeche.contains_key(&n) || zelleRoehre(welt, c) { netz.insert(n); q.push(n); }
        }
    }
    let an: Vec<Id> = tuerme.iter().filter(|&&(_, x, y)| netz.contains(&(x, y))).map(|e| e.0).collect();
    let ja = an.contains(&u);
    TURMNETZ.with(|m| m.borrow_mut().insert(p, (t, an)));
    ja
}
