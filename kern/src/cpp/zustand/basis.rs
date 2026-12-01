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

/// Art einer Basis: welche Bereiche auf ihr laufen und wie weit (`stufen`)
pub const BASIS_START: i32 = 0;
/// Aussenposten der Mission Groesse 4 (unabhaengige zweite Basis, zweitbasis.rs): eigene BuildingGroup, Bauplaetze,
/// Erzrouten, Reparatur und Roehren; was er baut, sagt seine eigene Bauliste (zweitbasis::postenBau)
pub const BASIS_POSTEN: i32 = 1;
/// Automatische Zweitbasis (Mehrspieler, PAR zweitbasis, Groesse 0) mit PAR zbInstanz: eigene Mitte, Plaetze, Bauliste
/// (zweitbasis::zweitBau), Erzrouten und Roehren; ohne eigene Strukturfabrik baut sie mit der BuildingGroup der Startbasis
/// (geteilte Gruppe, `geteilt`). Ihr gehoeren die Gebaeude, die naeher an ihr als an der Startbasis stehen, und die
/// Lastwagen ihrer Routen; die anderen Fahrzeuge (ConVecs, Earthworker, Kampffahrzeuge) bleiben bei der Startbasis.
pub const BASIS_ZWEIT: i32 = 2;

/// Wie weit ein Bereich auf einer Basis laeuft
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stufe {
    /// laeuft nicht
    Aus,
    /// nur halten, was die Basis hat (Bau: Plaetze und Gruppe nachfuehren, Neues nur aus der Bauliste ihrer Art;
    /// Erz: nur die Routen; Roehren: nur Anschluesse)
    Halten,
    /// wie die Startbasis
    Voll,
}

/// Bereichsstufen einer Basis (Reihenfolge wie im Takt)
#[derive(Clone, Copy, Debug)]
pub struct Stufen { pub bau: Stufe, pub fahrzeuge: Stufe, pub reparatur: Stufe, pub erz: Stufe, pub verteidigung: Stufe, pub kolonie: Stufe, pub roehren: Stufe, pub sonderbauten: Stufe }

impl Stufen {
    pub const VOLL: Stufen = Stufen { bau: Stufe::Voll, fahrzeuge: Stufe::Voll, reparatur: Stufe::Voll, erz: Stufe::Voll, verteidigung: Stufe::Voll, kolonie: Stufe::Voll, roehren: Stufe::Voll, sonderbauten: Stufe::Voll };
    pub const AUS: Stufen = Stufen { bau: Stufe::Aus, fahrzeuge: Stufe::Aus, reparatur: Stufe::Aus, erz: Stufe::Aus, verteidigung: Stufe::Aus, kolonie: Stufe::Aus, roehren: Stufe::Aus, sonderbauten: Stufe::Aus };
}

/// Bereichsstufen je Art. Aussenposten: Fahrzeuge baut er ueber seine Bauliste (Robo-Miner, Lastwagen, Wache), Mauern an
/// seinen Zugaengen plant noch die Startbasis (mauer.rs, ein Gebiet je Basismitte), keinen Bebauungsplan, keine Sonderbauten.
pub fn stufen(art: i32) -> Stufen {
    match art {
        BASIS_POSTEN => Stufen { bau: Stufe::Halten, fahrzeuge: Stufe::Aus, reparatur: Stufe::Voll, erz: Stufe::Halten, verteidigung: Stufe::Aus,
            kolonie: Stufe::Aus, roehren: Stufe::Halten, sonderbauten: Stufe::Aus },
        // Zweitbasis: Fahrzeuge baut die Startbasis (ihre Fahrzeugfabrik bleibt in deren Lage und Fabrikgruppe); Reparatur aus:
        // ConVecs und Spinnen bleiben daheim, die Startbasis repariert ihre Gebaeude mit (garage::gebaeudeSchaeden)
        BASIS_ZWEIT => Stufen { bau: Stufe::Halten, fahrzeuge: Stufe::Aus, reparatur: Stufe::Aus, erz: Stufe::Halten, verteidigung: Stufe::Aus,
            kolonie: Stufe::Aus, roehren: Stufe::Halten, sonderbauten: Stufe::Aus },
        _ => Stufen::VOLL,
    }
}

/// Alles, was einer Basis gehoert
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Basis {
    /// Art (BASIS_*): nur noch der Gruendungsweg (Startbasis, Aussenposten der Mission, automatische Zweitbasis). Eine Rolle je
    /// Basis gibt es nicht (op2-ki#8): die Persoenlichkeit gilt spielerweit, die Basis hat Zwecke.
    pub art: i32,
    /// Zwecke (op2-ki#8, zwecke.rs): Wert je Zweck (Erz, Platz, Front, Zuflucht) in Erzwert im Planungshorizont, Zuschlag aus
    /// der Missionsvorgabe (nicht in `zweck`, `zwecke::zwecke` rechnet ihn dazu), Bedrohung am Ort (0..1), erste Messung (Tick, 0 = noch nie), vorgegebener Zweck
    /// aus dem Missionsbefehl (ZWECK_* + 1, 0 = keiner). Nicht getauscht: liegen fuer alle Basen in `z.basen[k]`.
    pub zweck: [f64; 4],
    pub zweckMin: f64,
    pub bedrohung: f64,
    pub zweckSeit: i32,
    pub zweckVorgabe: i32,
    /// Anlass der Gruendung durch den Gruendungsplaner (op2-ki#7, gruendung.rs): ihr erster Zweck (ZWECK_* + 1, 0 = keiner)
    pub anlass: i32,
    /// Gruendung: 0 = noch in Gruendung (ihre Bereiche laufen nicht, die Gruendung fuehrt zweitbasis.rs), 1 = selbststaendig;
    /// `zweit` = Platz der Zweitbasis + 1, die sie gegruendet hat (0 = keine)
    pub gruendung: i32,
    pub zweit: i32,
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

/// Bereichsstufen der gerade bearbeiteten Basis: Startbasis voll, eine Basis in Gruendung aus, sonst nach ihrer Art
pub fn stufenAktiv(z: &Zustand) -> Stufen {
    let k = basisNr(z);
    if k == 0 { return Stufen::VOLL; }
    let b = &z.basen[k];
    if b.gruendung == 0 { Stufen::AUS } else { stufen(b.art) }
}

/// Neue Basis anlegen (Art, Mitte, Platz der Zweitbasis + 1). Nur ausserhalb der Basis-Schleife (Startbasis im Zustand).
/// None = Liste voll.
pub fn neueBasis(z: &mut Zustand, art: i32, x: i32, y: i32, zweit: i32) -> Option<usize> {
    let k = anzahlBasen(z);
    if k >= MAX_BASEN || z.aktiveBasis != 0 { return None; }
    let mut b = Basis::null();
    b.art = art; b.bx = x; b.by = y; b.zweit = zweit; b.minerWeg = 1;
    z.basen[k] = b;
    z.anzahlBasen = k as i32 + 1;
    Some(k)
}

/// `f` mit Basis k im Zustand (ausserhalb der Basis-Schleife, Startbasis im Zustand), danach zurueck
pub fn mitBasis<R>(z: &mut Zustand, k: usize, f: impl FnOnce(&mut Zustand) -> R) -> R {
    if k == 0 || k >= anzahlBasen(z) || z.aktiveBasis != 0 { return f(z); }
    let mut b = z.basen[k]; z.basisTauschen(&mut b); z.basen[k] = b;
    z.aktiveBasis = k as i32;
    let r = f(z);
    z.aktiveBasis = 0;
    let mut b = z.basen[k]; z.basisTauschen(&mut b); z.basen[k] = b;
    r
}

/// BuildingGroup der Basis k, gleich ob sie gerade im Zustand steht oder nicht
pub fn basisGruppe(z: &Zustand, k: usize) -> Gruppe {
    let a = basisNr(z);
    if k == a { z.bau } else if k == 0 { z.basen[a].bau } else { z.basen[k.min(MAX_BASEN - 1)].bau }
}

/// Die Felder der Basis j, gleich ob sie gerade im Zustand steht (dann `None`) oder in `z.basen` liegt
fn basisFelder(z: &mut Zustand, j: usize) -> Option<&mut Basis> {
    let a = basisNr(z);
    if j == a { None } else if j == 0 { Some(&mut z.basen[a]) } else { Some(&mut z.basen[j.min(MAX_BASEN - 1)]) }
}

/// Baut die gerade bearbeitete Basis mit der BuildingGroup der Startbasis (Zweitbasis ohne eigene Strukturfabrik)?
/// Sobald sie eine eigene Strukturfabrik hat, baut sie mit ihrer eigenen Gruppe (zweitbasis::zweitGruppe, op2-ki#15 Teil 3).
pub fn geteilt(z: &Zustand) -> bool {
    let k = basisNr(z);
    k != 0 && z.basen[k].art == BASIS_ZWEIT && !super::super::zweitbasis::eigeneGruppe(z.spieler, z.basen[k].zweit)
}

/// Ist die gerade bearbeitete Basis eine automatische Zweitbasis (BASIS_ZWEIT, mit geteilter oder eigener Gruppe)? Sie baut
/// keine eigenen Lastwagen fuer ihre Routen ausser in ihrer Fabrik und nimmt freie des Spielers (erz::lkwKandidaten).
pub fn istZweit(z: &Zustand) -> bool {
    let k = basisNr(z);
    k != 0 && z.basen[k].art == BASIS_ZWEIT
}

/// Die anderen Basen, die dieselbe BuildingGroup wie die gerade bearbeitete nutzen (fuer die Startbasis: die Zweitbasen
/// mit geteilter Gruppe)
fn mitbauer(z: &Zustand) -> Vec<usize> {
    if basisNr(z) != 0 || z.bauAn == 0 { return Vec::new(); }
    (1..anzahlBasen(z)).filter(|&j| z.basen[j].art == BASIS_ZWEIT && z.basen[j].bauAn != 0 && z.basen[j].bau == z.bau).collect()
}

/// Offene Plaetze (aufgezeichnet, noch nicht stehend) der Mitbauer in der geteilten Gruppe: alle (typ < 0) oder einer Sorte.
/// Die Gruppe baut nacheinander, also zaehlen sie fuer die Startbasis mit (wie frueher in ihren eigenen Plaetzen).
pub fn geteiltOffen(z: &Zustand, typ: i32) -> i32 {
    let mut n = 0;
    for j in mitbauer(z) {
        let b = &z.basen[j];
        for i in 0..b.anzahlPlaetze.max(0) as usize {
            let q = b.plaetze[i];
            if (typ < 0 || q.typ as i32 == typ) && (q.zustand == P_FAHRT || q.zustand == P_BAUT) { n += 1; }
        }
    }
    n
}

/// Haengt ein offener Platz eines Mitbauers? (Basis, Platz, seit) des ersten, der laenger als `geduld(x0, y0)` offen ist
pub fn geteiltHaengt(z: &Zustand, t: i32, geduld: impl Fn(i32, i32) -> i32) -> Option<(usize, usize, i32, i32, i32)> {
    for j in mitbauer(z) {
        let b = &z.basen[j];
        for i in 0..b.anzahlPlaetze.max(0) as usize {
            let q = b.plaetze[i];
            if (q.zustand == P_FAHRT || q.zustand == P_BAUT) && t - q.seit > geduld(q.x0 as i32, q.y0 as i32) { return Some((j, i, q.typ as i32, q.x0 as i32, q.y0 as i32)); }
        }
    }
    None
}

/// Die geteilte Gruppe wird aufgeloest: offene Plaetze der Mitbauer freigeben (der haengende, falls angegeben, gesperrt),
/// ihre Gruppe vergessen (sie uebernehmen die neue der Startbasis)
pub fn geteiltAufloesen(z: &mut Zustand, haengt: Option<(usize, usize)>) {
    for j in mitbauer(z) {
        let b = &mut z.basen[j];
        for i in 0..b.anzahlPlaetze.max(0) as usize {
            if b.plaetze[i].zustand == P_FAHRT || b.plaetze[i].zustand == P_BAUT { b.plaetze[i].zustand = if haengt == Some((j, i)) { P_GESPERRT } else { P_FREI }; }
        }
        b.bauAn = 0;
    }
}

/// Zweitbasis mit geteilter Gruppe: die aktuelle Gruppe der Startbasis uebernehmen. false = die Startbasis hat (gerade) keine.
pub fn geteiltUebernehmen(z: &mut Zustand) -> bool {
    if !geteilt(z) { return true; }
    let (g, an) = match basisFelder(z, 0) { Some(b) => (b.bau, b.bauAn), None => (z.bau, z.bauAn) };
    z.bau = g; z.bauAn = an;
    an != 0
}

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
    fn geteilte_gruppe() {
        let mut z = Zustand::null();
        z.bau = 77; z.bauAn = 1; z.anzahlPlaetze = 1; z.plaetze[0].typ = 5; z.plaetze[0].zustand = P_FAHRT;
        let k = neueBasis(&mut z, BASIS_ZWEIT, 50, 50, 1).unwrap();
        z.basen[k].bau = 77; z.basen[k].bauAn = 1; z.basen[k].gruendung = 1;
        z.basen[k].anzahlPlaetze = 3;
        z.basen[k].plaetze[0].typ = 9; z.basen[k].plaetze[0].zustand = P_FAHRT;
        z.basen[k].plaetze[1].typ = 9; z.basen[k].plaetze[1].zustand = P_STEHT;
        z.basen[k].plaetze[2].typ = 4; z.basen[k].plaetze[2].zustand = P_BAUT;
        // die Startbasis zaehlt die offenen Plaetze der Zweitbasis in ihrer Gruppe mit
        assert_eq!(geteiltOffen(&z, -1), 2);
        assert_eq!(geteiltOffen(&z, 9), 1);
        z.basen[k].plaetze[0].seit = 0; z.basen[k].plaetze[2].seit = 900;
        assert_eq!(geteiltHaengt(&z, 1000, |_, _| 500), Some((k, 0, 9, 0, 0)));
        assert_eq!(geteiltHaengt(&z, 1000, |_, _| 2000), None);
        // in der Basis-Schleife uebernimmt die Zweitbasis die Gruppe der Startbasis
        z.bau = 78;
        let mut gesehen = Vec::new();
        fuerJedeBasis(&mut z, |z, j| { if j > 0 { gesehen.push((geteilt(z), geteiltUebernehmen(z), z.bau)); } });
        assert_eq!(gesehen, vec![(true, true, 78)]);
        assert_eq!(geteiltOffen(&z, -1), 2);
        // Gruppe aufgeloest: offene Plaetze frei (der haengende gesperrt), die Zweitbasis ohne Gruppe
        geteiltAufloesen(&mut z, Some((k, 0)));
        assert_eq!((z.basen[k].plaetze[0].zustand, z.basen[k].plaetze[1].zustand, z.basen[k].plaetze[2].zustand, z.basen[k].bauAn), (P_GESPERRT, P_STEHT, P_FREI, 0));
        assert_eq!(geteiltOffen(&z, -1), 0);
        assert_eq!(z.plaetze[0].zustand, P_FAHRT, "die eigenen Plaetze gibt bauGruppe selbst frei");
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
