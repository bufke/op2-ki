//! Rohstoffe: Erzbaken, Minen, Erzrouten mit Lastwagen, Seltenerz, Fahrzeugproduktion.
//! C++-KI op2_ki.hpp Zeilen 3229-3949, uebertragen nach Rust (siehe UEBERSETZUNG.md).
use super::*;

mod baken;
mod routen;
mod selten;
mod fahrzeuge;
pub use baken::*;
pub use routen::*;
pub use selten::*;
pub use fahrzeuge::*;

const TECH_SELTENERZ: i32 = 5110; // FREMD aus Zeile 522
const WERT_LYNX: i32 = 5; // FREMD aus Zeile 982
// FREMD aus Zeile 577
const GEBAEUDE: &[i32] = &[
    mapCommandCenter, mapStructureFactory, mapVehicleFactory, mapTokamak, mapMHDGenerator, mapSolarPowerArray,
    mapCommonOreSmelter, mapRareOreSmelter, mapCommonOreMine, mapRareOreMine, mapCommonStorage, mapRareStorage,
    mapAgridome, mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab,
    mapAdvancedLab, mapMedicalCenter, mapNursery, mapUniversity, mapRecreationFacility, mapForum, mapDIRT,
    mapGarage, mapConsumerFactory, mapGuardPost, mapLightTower, mapGORF, mapRobotCommand, mapObservatory,
    mapMeteorDefense, mapTradeCenter, mapArachnidFactory, mapSpaceport, mapGeothermalPlant, mapMagmaWell,
];

/// Eine Gruppe fasst hoechstens 32 Einheiten (C++: constexpr int GRUPPE_MAX).
pub const GRUPPE_MAX: i32 = 32;

#[inline]
fn ix(t: i32) -> usize { t as usize }

/// Editor-Koordinaten einer Engine-Location (edX, edY), vorab berechnet (Borrow von welt).
fn exy(welt: &mut dyn Welt, z: &Zustand, l: Loc) -> (i32, i32) {
    let x = edX(welt, z, l);
    let y = edY(welt, z, l);
    (x, y)
}

// C++ `static char t[140]` in fahrzeugWahl (snprintf kuerzt auf 139 Zeichen). Frueher ein Thread-Puffer als &'static str
// (unsound: der naechste Aufruf ueberschrieb den Text). Jetzt ein eigener String, weiter auf 139 Byte gekuerzt (an einer
// Zeichengrenze), damit die Meldungen gleich bleiben. Reported-by: Bufke (GitHub fefi-byte/op2-ki#2).
fn gekuerzterText(mut s: String) -> String {
    if s.len() > 139 {
        let mut n = 139;
        while !s.is_char_boundary(n) { n -= 1; }
        s.truncate(n);
    }
    s
}
