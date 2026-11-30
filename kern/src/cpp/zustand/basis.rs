//! Basen als Instanzen (Rollen-Umbau Schritt 6.1, DOKU/basis-instanz.md): alles, was einer Basis gehoert, in einer
//! Struktur `Basis`; ein Spieler hat bis zu MAX_BASEN Basen, die Startbasis ist Basis 0.
//!
//! Die gerade bearbeitete Basis steht in den Feldern des Zustands (`z.bx`, `z.plaetze`, ...) -- so laeuft der
//! Fachcode unveraendert. Basis 0 steht dort immer, ausserhalb der Schleife auch; die anderen liegen in `z.basen[k]` und
//! werden fuer ihren Durchgang in den Zustand getauscht (`fuerJedeBasis`). Spielerweit (nicht je Basis): Lager, Arbeiter
//! und ihre Rangliste (Personal), Forschung, Raumfahrt, Kampf, Feindlage, bekannte Baken.
//! Erzeugt aus den Typen in spieler.rs (Feldliste in dieser Datei pflegen, Tausch und Test folgen ihr).
use super::*;

/// Hoechstens so viele Basen je Spieler (Startbasis eingeschlossen)
pub const MAX_BASEN: usize = 8;

/// Art einer Basis: welche Bereiche auf ihr laufen (Bereichsstufen folgen in 6.4)
pub const BASIS_START: i32 = 0;

/// Alles, was einer Basis gehoert
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Basis {
    /// Art (BASIS_*) und eigene Rolle (0 = die des Spielers, sonst die Nummer wie beim Befehl `rolle`)
    pub art: i32,
    pub rolle: i32,
    // Mitte
    pub bx: i32,
    pub by: i32,
    // Bau: Bausaetze, BuildingGroup, Plaetze, Roehren, Startvorrat, Laden an der Strukturfabrik
    pub naechsterAnschluss: i32,
    pub kitTyp: i32,
    pub kitSeit: i32,
    pub kitGesperrtTyp: [i32; 8],
    pub kitGesperrtBis: [i32; 8],
    pub kitPauseBis: i32,
    pub bau: Gruppe,
    pub bauAn: i32,
    pub plaetze: [Platz; 48],
    pub anzahlPlaetze: i32,
    pub roehren: [Roehre; 48],
    pub anzahlRoehren: i32,
    pub vorratStart: i32,
    pub vorratCv: i32,
    pub vorratPlatz: i32,
    pub vorratSeit: i32,
    pub ladeConvec: i32,
    pub ladeSeit: i32,
    // Fahrzeugfabrik
    pub fzTyp: i32,
    pub fzSeit: i32,
    pub fzPauseBis: i32,
    pub fabrikStill: i32,
    pub fabrikStillW: [i32; 4],
    pub wirtVorrang: i32,
    pub fzVf: Id,
    // Erz: Minen, Schmelzen, Routen, Baken, Miner, Lastwagen
    pub minenId: [i32; 4],
    pub schmelzeId: [i32; 4],
    pub minenGruppe: [Gruppe; 4],
    pub bakeZiel: i32,
    pub bakeMiner: i32,
    pub bakeSeit: i32,
    pub minerSeit: i32,
    pub minerVor: i32,
    pub lkwVorBake: i32,
    pub lkwVor: [i32; 2],
    pub bakenX: [i32; 4],
    pub bakenY: [i32; 4],
    pub anzahlBaken: i32,
    pub sperrBake: [i32; 8],
    pub sperrBis: [i32; 8],
    pub minerWeg: i32,
    pub minenGesehen: i32,
    pub minenBauAn: i32,
    pub minenBau: Gruppe,
    // Seltenerz
    pub seltenMineId: [i32; 2],
    pub seltenSchmelzeId: [i32; 2],
    pub seltenGruppe: [Gruppe; 2],
    pub seltenBake: i32,
    pub seltenBakeSeit: i32,
    pub seltenMiner: i32,
    pub seltenMinerSeit: i32,
    // Garage
    pub garBucht: [i32; 6],
    pub garFrei: [i32; 6],
    pub garDran: i32,
    pub garDranSeit: i32,
    pub garRaus: i32,
    pub garRausSeit: i32,
    pub garZaehl: i32,
}

impl Basis {
    /// Leere Basis (alles 0, wie der Zustand selbst angelegt wird)
    pub fn null() -> Basis {
        // Sicher: nur Zahlen und Felder/Strukturen aus Zahlen.
        unsafe { std::mem::zeroed() }
    }
}

impl Zustand {
    /// Basisfelder des Zustands mit denen von `b` tauschen
    pub fn basisTauschen(&mut self, b: &mut Basis) {
        std::mem::swap(&mut self.bx, &mut b.bx);
        std::mem::swap(&mut self.by, &mut b.by);
        std::mem::swap(&mut self.naechsterAnschluss, &mut b.naechsterAnschluss);
        std::mem::swap(&mut self.kitTyp, &mut b.kitTyp);
        std::mem::swap(&mut self.kitSeit, &mut b.kitSeit);
        std::mem::swap(&mut self.kitGesperrtTyp, &mut b.kitGesperrtTyp);
        std::mem::swap(&mut self.kitGesperrtBis, &mut b.kitGesperrtBis);
        std::mem::swap(&mut self.kitPauseBis, &mut b.kitPauseBis);
        std::mem::swap(&mut self.bau, &mut b.bau);
        std::mem::swap(&mut self.bauAn, &mut b.bauAn);
        std::mem::swap(&mut self.plaetze, &mut b.plaetze);
        std::mem::swap(&mut self.anzahlPlaetze, &mut b.anzahlPlaetze);
        std::mem::swap(&mut self.roehren, &mut b.roehren);
        std::mem::swap(&mut self.anzahlRoehren, &mut b.anzahlRoehren);
        std::mem::swap(&mut self.vorratStart, &mut b.vorratStart);
        std::mem::swap(&mut self.vorratCv, &mut b.vorratCv);
        std::mem::swap(&mut self.vorratPlatz, &mut b.vorratPlatz);
        std::mem::swap(&mut self.vorratSeit, &mut b.vorratSeit);
        std::mem::swap(&mut self.ladeConvec, &mut b.ladeConvec);
        std::mem::swap(&mut self.ladeSeit, &mut b.ladeSeit);
        std::mem::swap(&mut self.fzTyp, &mut b.fzTyp);
        std::mem::swap(&mut self.fzSeit, &mut b.fzSeit);
        std::mem::swap(&mut self.fzPauseBis, &mut b.fzPauseBis);
        std::mem::swap(&mut self.fabrikStill, &mut b.fabrikStill);
        std::mem::swap(&mut self.fabrikStillW, &mut b.fabrikStillW);
        std::mem::swap(&mut self.wirtVorrang, &mut b.wirtVorrang);
        std::mem::swap(&mut self.fzVf, &mut b.fzVf);
        std::mem::swap(&mut self.minenId, &mut b.minenId);
        std::mem::swap(&mut self.schmelzeId, &mut b.schmelzeId);
        std::mem::swap(&mut self.minenGruppe, &mut b.minenGruppe);
        std::mem::swap(&mut self.bakeZiel, &mut b.bakeZiel);
        std::mem::swap(&mut self.bakeMiner, &mut b.bakeMiner);
        std::mem::swap(&mut self.bakeSeit, &mut b.bakeSeit);
        std::mem::swap(&mut self.minerSeit, &mut b.minerSeit);
        std::mem::swap(&mut self.minerVor, &mut b.minerVor);
        std::mem::swap(&mut self.lkwVorBake, &mut b.lkwVorBake);
        std::mem::swap(&mut self.lkwVor, &mut b.lkwVor);
        std::mem::swap(&mut self.bakenX, &mut b.bakenX);
        std::mem::swap(&mut self.bakenY, &mut b.bakenY);
        std::mem::swap(&mut self.anzahlBaken, &mut b.anzahlBaken);
        std::mem::swap(&mut self.sperrBake, &mut b.sperrBake);
        std::mem::swap(&mut self.sperrBis, &mut b.sperrBis);
        std::mem::swap(&mut self.minerWeg, &mut b.minerWeg);
        std::mem::swap(&mut self.minenGesehen, &mut b.minenGesehen);
        std::mem::swap(&mut self.minenBauAn, &mut b.minenBauAn);
        std::mem::swap(&mut self.minenBau, &mut b.minenBau);
        std::mem::swap(&mut self.seltenMineId, &mut b.seltenMineId);
        std::mem::swap(&mut self.seltenSchmelzeId, &mut b.seltenSchmelzeId);
        std::mem::swap(&mut self.seltenGruppe, &mut b.seltenGruppe);
        std::mem::swap(&mut self.seltenBake, &mut b.seltenBake);
        std::mem::swap(&mut self.seltenBakeSeit, &mut b.seltenBakeSeit);
        std::mem::swap(&mut self.seltenMiner, &mut b.seltenMiner);
        std::mem::swap(&mut self.seltenMinerSeit, &mut b.seltenMinerSeit);
        std::mem::swap(&mut self.garBucht, &mut b.garBucht);
        std::mem::swap(&mut self.garFrei, &mut b.garFrei);
        std::mem::swap(&mut self.garDran, &mut b.garDran);
        std::mem::swap(&mut self.garDranSeit, &mut b.garDranSeit);
        std::mem::swap(&mut self.garRaus, &mut b.garRaus);
        std::mem::swap(&mut self.garRausSeit, &mut b.garRausSeit);
        std::mem::swap(&mut self.garZaehl, &mut b.garZaehl);
    }
}

/// Nummer der gerade bearbeiteten Basis (Index fuer Speicher je Basis, z. B. Bebauungsplan, Wegefeld, Bezirke)
pub fn basisNr(z: &Zustand) -> usize { (z.aktiveBasis.max(0) as usize).min(MAX_BASEN - 1) }

/// Anzahl der Basen (mindestens die Startbasis)
pub fn anzahlBasen(z: &Zustand) -> usize { (z.anzahlBasen.max(1) as usize).min(MAX_BASEN) }

/// `f` fuer jede Basis, mit ihr im Zustand: Basis 0 wie sie ist, die anderen hinein- und wieder hinausgetauscht.
/// `z.aktiveBasis` sagt dem Fachcode, welche gerade dran ist.
pub fn fuerJedeBasis(z: &mut Zustand, mut f: impl FnMut(&mut Zustand, usize)) {
    for k in 0..anzahlBasen(z) {
        if k > 0 { let mut b = z.basen[k]; z.basisTauschen(&mut b); z.basen[k] = b; }
        z.aktiveBasis = k as i32;
        f(z, k);
        z.aktiveBasis = 0;
        if k > 0 { let mut b = z.basen[k]; z.basisTauschen(&mut b); z.basen[k] = b; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bytes(z: &Zustand) -> Vec<u8> {
        unsafe { std::slice::from_raw_parts(z as *const Zustand as *const u8, std::mem::size_of::<Zustand>()).to_vec() }
    }
    #[test]
    fn tauschen_hin_und_zurueck() {
        let mut z = Zustand::null();
        z.bx = 10; z.by = 20; z.anzahlPlaetze = 3; z.plaetze[2].typ = 7; z.garZaehl = 5; z.minenId[1] = 99;
        z.anzahlBasen = 2;
        z.basen[1].bx = 100; z.basen[1].anzahlPlaetze = 1; z.basen[1].seltenMiner = 42;
        let vorher = bytes(&z);
        let mut gesehen = Vec::new();
        fuerJedeBasis(&mut z, |z, k| { gesehen.push((k, z.bx, z.anzahlPlaetze, z.seltenMiner, z.aktiveBasis)); });
        assert_eq!(gesehen, vec![(0, 10, 3, 0, 0), (1, 100, 1, 42, 1)]);
        assert_eq!(bytes(&z), vorher, "nach der Schleife steht alles wieder wie vorher");
    }
    #[test]
    fn eine_basis_aendert_nichts() {
        let mut z = Zustand::null();
        z.bx = 7;
        let vorher = bytes(&z);
        let mut n = 0;
        fuerJedeBasis(&mut z, |z, k| { n += 1; assert_eq!((k, z.bx), (0, 7)); });
        assert_eq!(n, 1);
        assert_eq!(bytes(&z), vorher);
    }
}
