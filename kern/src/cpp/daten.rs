//! Datensammler fuer ein eigenes Netz (Nutzer 2026-11-29: "die ganze Logik mit drin -- Kolonie, Forschung, Bau,
//! Kampf, Gefecht"). Mit OP2KI_DATEN=<ordner> schreibt jede KI ihre Lage als Zahlenreihe und jede Entscheidung als
//! JSON-Zeile nach <ordner>/daten_<prozess>_p<n>.jsonl (eine Datei je Partie und Spieler):
//!   kopf     einmal: die Namen der Lage-Merkmale (Reihenfolge von "x")
//!   lage     je Spur-Takt: Lage "x"
//!   bau      ein Gebaeude wird aufgezeichnet: typ, bereich, x
//!   forschung  ein Labor beginnt ein Thema: tech (Tabellenindex), lab (Typ), wiss, x
//!   fahrzeug   eine Fahrzeugfabrik baut: typ, waffe, quelle, x
//!   raum     der Spaceport stellt her oder startet: typ, start, x
//!   kandidaten / mission  Missionswahl: alle Kandidaten mit Bewertung / die gestartete Mission, x
//!   gefecht  eine Einheit im Nahkampf: alle Moeglichkeiten (Merkmale des Gefechtsnetzes), die gewaehlte, Absicht
//! Nur beobachten: liest ueber die Welt, aendert keinen Zustand der KI und zieht keinen Zufall.
//! OP2KI_DATEN_GEFECHT=<n>: Gefechtsentscheidungen nur in jedem n-ten Missionstakt (Standard 5, 1 = alle).
//!
//! Data collector for an own net: the AI's situation as numbers and every decision as a JSON line. Observe only.
use std::cell::RefCell;
use std::io::Write;

use super::*;

/// Gebaeude und Fahrzeuge, deren Anzahl in die Lage eingeht (Reihenfolge fest).
const GEB: [i32; 35] = [
    mapCommandCenter, mapStructureFactory, mapVehicleFactory, mapTokamak, mapMHDGenerator, mapSolarPowerArray,
    mapCommonOreSmelter, mapRareOreSmelter, mapCommonOreMine, mapRareOreMine, mapCommonStorage, mapRareStorage,
    mapAgridome, mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab, mapAdvancedLab,
    mapMedicalCenter, mapNursery, mapUniversity, mapRecreationFacility, mapForum, mapDIRT, mapGarage, mapConsumerFactory,
    mapGuardPost, mapLightTower, mapGORF, mapRobotCommand, mapObservatory, mapMeteorDefense, mapTradeCenter, mapSpaceport,
];
const FZ: [i32; 15] = [
    mapConVec, mapCargoTruck, mapRoboMiner, mapRoboSurveyor, mapRoboDozer, mapEarthworker, mapRepairVehicle, mapScout,
    mapEvacuationTransport, mapLynx, mapPanther, mapTiger, mapSpider, mapScorpion, mapGeoCon,
];

struct Stand {
    ordner: Option<String>,
    gefechtJeder: i32,
    dateien: [Option<std::fs::File>; 8],
    kopf: [bool; 8],
    absicht: [[i32; 6]; 8],
}

thread_local! {
    static STAND: RefCell<Option<Stand>> = RefCell::new(None);
}

fn mitStand<R>(f: impl FnOnce(&mut Stand) -> R) -> R {
    STAND.with(|s| {
        let mut s = s.borrow_mut();
        let st = s.get_or_insert_with(|| Stand {
            ordner: std::env::var("OP2KI_DATEN").ok().filter(|o| !o.is_empty()),
            gefechtJeder: std::env::var("OP2KI_DATEN_GEFECHT").ok().and_then(|v| v.parse().ok()).unwrap_or(5).max(1),
            dateien: Default::default(),
            kopf: [false; 8],
            absicht: [[0; 6]; 8],
        });
        f(st)
    })
}

/// Sammelt der Datensammler? (eine Umgebungsvariable, einmal gelesen)
pub fn an() -> bool { mitStand(|s| s.ordner.is_some()) }

/// Neue Partie: Dateien schliessen, Kopf neu schreiben (die Dateien werden dann fortgesetzt, nicht ueberschrieben).
pub fn zuruecksetzen() { STAND.with(|s| *s.borrow_mut() = None); }

fn zeile(sp: i32, text: &str) {
    mitStand(|s| {
        let Some(o) = s.ordner.clone() else { return };
        let i = (sp & 7) as usize;
        if s.dateien[i].is_none() {
            s.dateien[i] = std::fs::OpenOptions::new().create(true).append(true)
                .open(std::path::Path::new(&o).join(format!("daten_{}_p{}.jsonl", std::process::id(), sp))).ok();
        }
        if let Some(f) = s.dateien[i].as_mut() {
            // eine Zeile in einem Schreibzugriff (ungepuffert: auch ohne geordnetes Ende vollstaendig)
            let _ = f.write_all(format!("{}\n", text).as_bytes());
        }
    });
}

/// Namen der Lage-Merkmale, gleiche Reihenfolge wie merkmale() (stehen einmal in der Kopfzeile).
pub fn namen(welt: &mut dyn Welt) -> Vec<String> {
    let mut n: Vec<String> = [
        "tick", "eden", "erz", "erzMax", "selten", "seltenMax", "nahrung", "nahrungNetto",
        "stromErzeugt", "stromVerbraucht", "stromFrei", "kinder", "arbeiter", "wiss", "menschen", "wohnraum", "moral",
        "arbFrei", "wissFrei", "arbFehlt", "wissFehlt", "medKap", "freizeitKap", "forumKap",
        "dirtAbdeckung", "gorfLaeuft", "angeschlossen", "vorErz", "vorSelten", "kitsFabrik",
        "seltenSpart", "erzSpart", "vfAnzahl", "vfLaeuft", "ziel", "zielErreicht", "raumSchritt", "satelliten",
        "bedrohung", "feindArmee", "feindNah", "feindGeb", "feindFabriken", "feindWT", "feindBestWert",
        "feindBestTyp", "feindBestWaffe", "feindAbstand", "angriffWunsch", "missionenAktiv",
    ].iter().map(|s| s.to_string()).collect();
    for &t in GEB.iter() { n.push(format!("geb:{}", name(welt, t))); }
    for &t in GEB.iter() { n.push(format!("imBau:{}", name(welt, t))); }
    for &t in FZ.iter() { n.push(format!("fz:{}", name(welt, t))); }
    for t in super::tb::TECH.iter() { n.push(format!("tech:{}", t.id)); }
    n
}

/// Lage als Zahlenreihe (Rohwerte; das Normieren macht das Training). Reihenfolge wie namen().
pub fn merkmale(welt: &mut dyn Welt, z: &Zustand, l: &Lage) -> Vec<i32> {
    let p = z.spieler;
    let mut v: Vec<i32> = Vec::with_capacity(260);
    let fd = if z.feindX > 0 || z.feindY > 0 { (((z.feindX - z.bx).pow(2) + (z.feindY - z.by).pow(2)) as f64).sqrt() as i32 } else { -1 };
    v.extend_from_slice(&[
        welt.Tick(), welt.IsEden(p) as i32, l.erz, l.erzMax, l.selten, l.seltenMax, l.nahrung, l.nahrungNetto,
        welt.GetAmountPowerGenerated(p), welt.GetAmountPowerConsumed(p), l.stromFrei,
        welt.Kids(p), welt.Workers(p), welt.Scientists(p), l.menschen, l.wohnraum, welt.MoraleLevel(p),
        l.arbFrei, l.wissFrei, l.arbFehlt, l.wissFehlt, l.medKap, l.freizeitKap, l.forumKap,
        l.dirtAbdeckung, l.gorfLaeuft, l.angeschlossen, l.vorErz, l.vorSelten, l.kitsFabrik,
        l.seltenSpart as i32, l.erzSpart as i32, l.vfAnzahl, l.vfLaeuft,
        z.ziel, (z.zielErreicht > 0) as i32, z.raumSchritt, welt.GetSatelliteCount(p, mapEDWARDSatellite),
        z.bedrohung, z.feindArmee, z.feindNah, z.feindGeb, z.feindFabriken, z.feindWT, z.feindBestWert,
        z.feindBestTyp, z.feindBestWaffe, fd, z.angriffWunsch, (0..8).filter(|&i| z.missArt[i] != 0).count() as i32,
    ]);
    for &t in GEB.iter() { v.push(l.geb[(t & 127) as usize]); }
    for &t in GEB.iter() { v.push(l.imBau[(t & 127) as usize]); }
    for &t in FZ.iter() { v.push(l.fz[(t & 127) as usize]); }
    for t in super::tb::TECH.iter() { v.push(super::forschung::hatTechId(welt, z, t.id) as i32); }
    v
}

fn liste(v: &[i32]) -> String { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

/// Lage-Merkmale als JSON-Feld "x"; schreibt beim ersten Mal die Kopfzeile mit den Namen.
fn x(welt: &mut dyn Welt, z: &Zustand, l: &Lage) -> String {
    let sp = z.spieler;
    let i = (sp & 7) as usize;
    if mitStand(|s| !s.kopf[i]) {
        let namen = namen(welt).iter().map(|s| format!("\"{}\"", s)).collect::<Vec<_>>().join(",");
        zeile(sp, &format!("{{\"art\":\"kopf\",\"p\":{},\"version\":1,\"namen\":[{}]}}", sp, namen));
        mitStand(|s| s.kopf[i] = true);
    }
    format!("\"x\":[{}]", liste(&merkmale(welt, z, l)))
}

// ------------------------------------------------------------------------------------------------ Eintraege

/// Lage je Spur-Takt (Zeitreihe fuer das Bewertungsnetz).
pub fn lage(welt: &mut dyn Welt, z: &Zustand, l: &Lage) {
    if !an() { return; }
    let xs = x(welt, z, l);
    zeile(z.spieler, &format!("{{\"t\":{},\"art\":\"lage\",{}}}", welt.Tick(), xs));
}

/// Ein Gebaeude wurde aufgezeichnet.
pub fn bau(welt: &mut dyn Welt, z: &Zustand, l: &Lage, typ: i32, bereich: i32) {
    if !an() { return; }
    let xs = x(welt, z, l);
    zeile(z.spieler, &format!("{{\"t\":{},\"art\":\"bau\",\"typ\":{},\"bereich\":{},{}}}", welt.Tick(), typ, bereich, xs));
}

/// Ein Labor beginnt ein Thema (tech = Tabellenindex wie DoResearch, lab = Labortyp).
pub fn forschung(welt: &mut dyn Welt, z: &Zustand, l: &Lage, tech: i32, lab: i32, wiss: i32) {
    if !an() { return; }
    let xs = x(welt, z, l);
    zeile(z.spieler, &format!("{{\"t\":{},\"art\":\"forschung\",\"tech\":{},\"lab\":{},\"wiss\":{},{}}}", welt.Tick(), tech, lab, wiss, xs));
}

/// Eine Fahrzeugfabrik baut (quelle: "ki", "befehl").
pub fn fahrzeug(welt: &mut dyn Welt, z: &Zustand, l: &Lage, typ: i32, waffe: i32, quelle: &str) {
    if !an() { return; }
    let xs = x(welt, z, l);
    zeile(z.spieler, &format!("{{\"t\":{},\"art\":\"fahrzeug\",\"typ\":{},\"waffe\":{},\"quelle\":\"{}\",{}}}", welt.Tick(), typ, waffe, quelle, xs));
}

/// Spaceport: herstellen (start 0) oder starten (start 1).
pub fn raum(welt: &mut dyn Welt, z: &Zustand, l: Option<&Lage>, typ: i32, start: bool) {
    if !an() { return; }
    let xs = match l { Some(l) => format!(",{}", x(welt, z, l)), None => String::new() };
    zeile(z.spieler, &format!("{{\"t\":{},\"art\":\"raum\",\"typ\":{},\"start\":{}{}}}", welt.Tick(), typ, start as i32, xs));
}

/// Missionswahl: alle Kandidaten (art, x, y, wert, verlust, netto, soll).
pub fn kandidaten(welt: &mut dyn Welt, z: &Zustand, l: &Lage, ks: &[(i32, i32, i32, f64, f64, f64, i32)]) {
    if !an() || ks.is_empty() { return; }
    let xs = x(welt, z, l);
    let k = ks.iter().map(|k| format!("[{},{},{},{:.1},{:.1},{:.1},{}]", k.0, k.1, k.2, k.3, k.4, k.5, k.6))
        .collect::<Vec<_>>().join(",");
    zeile(z.spieler, &format!("{{\"t\":{},\"art\":\"kandidaten\",\"k\":[{}],{}}}", welt.Tick(), k, xs));
}

/// Eine Mission wurde gestartet.
pub fn mission(welt: &mut dyn Welt, z: &Zustand, art: i32, x: i32, y: i32, soll: i32, n: i32, kw: i32) {
    if !an() { return; }
    zeile(z.spieler, &format!("{{\"t\":{},\"art\":\"mission\",\"missionsart\":{},\"mx\":{},\"my\":{},\"soll\":{},\"n\":{},\"kw\":{}}}",
        welt.Tick(), art, x, y, soll, n, kw));
}

/// Absicht fuer die Gefechtsdaten (je Missionstakt aus dem Zustand): missionsModus, angriffWunsch, Bedrohung,
/// aktive Missionen, Art der ersten aktiven Mission, Rolle.
pub fn absichtSetzen(z: &Zustand) {
    if !an() { return; }
    let erste = (0..8).find(|&i| z.missArt[i] != 0).map(|i| z.missArt[i]).unwrap_or(0);
    let a = [super::modus::mission(z) as i32, z.angriffWunsch, z.bedrohung, (0..8).filter(|&i| z.missArt[i] != 0).count() as i32,
             erste, PAR(z.spieler).rolle as i32];
    mitStand(|s| s.absicht[(z.spieler & 7) as usize] = a);
}

/// Sammelt das Gefecht in diesem Takt? (nur jeder n-te Missionstakt)
pub fn gefechtAn(t: i32) -> bool { mitStand(|s| s.ordner.is_some() && (t / 4) % s.gefechtJeder == 0) }

/// Eine Einheit im Nahkampf: alle Moeglichkeiten (art 1 Angriff, 2 Feld; Merkmale), die gewaehlte (Index).
pub fn gefecht(sp: i32, t: i32, einheit: Id, typ: i32, waffe: i32, optionen: &[(i32, [f32; super::gefecht_netz::M])], wahl: usize) {
    let a = mitStand(|s| s.absicht[(sp & 7) as usize]);
    let o = optionen.iter().map(|(art, m)| format!("[{},{}]", art, m.iter().map(|v| format!("{:.3}", v)).collect::<Vec<_>>().join(",")))
        .collect::<Vec<_>>().join(",");
    zeile(sp, &format!("{{\"t\":{},\"art\":\"gefecht\",\"u\":{},\"typ\":{},\"waffe\":{},\"absicht\":[{}],\"wahl\":{},\"o\":[{}]}}",
        t, einheit, typ, waffe, liste(&a), wahl, o));
}
