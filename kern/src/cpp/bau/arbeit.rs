//! Personal: Arbeiter-Rangliste (arbeitErheben), Stilllegen/Einschalten (arbeit), Leerlauf, gesperrte Bausaetze.
use super::*;
use super::super::*;
use super::{GEBAEUDE, TECH_RAUMFAHRT, B_ZIEL};

/// Vorhaben der letzten Bauwahl (g_vorhaben[sp][0..g_nVorhaben[sp]]) und g_vorhabenTick[sp].
pub(super) fn vorhabenListe(sp: usize) -> (i32, Vec<Anspruch>) {
    let tick = g_vorhabenTick.with(|v| v.borrow()[sp]);
    let n = g_nVorhaben.with(|v| v.borrow()[sp]).max(0) as usize;
    let liste = g_vorhaben.with(|v| v.borrow()[sp][..n.min(MAX_VORHABEN)].to_vec());
    (tick, liste)
}

/// Personal ueber alle Basen (op2-ki#10, Plan 01.12.): Prioritaet eines Gebaeudes = rang(typ) x Gewicht seiner Basis
/// (zwecke::personalGewicht, Startbasis 1). Basis eines Gebaeudes = die Kommandozentrale, an deren Roehrennetz es haengt
/// (netzBasen), sonst die naechste Basis am Ort (im Bau, Bausaetze, ausserhalb des Netzes). Mit nur einer Basis (alle
/// Gewichte 1) bleibt jeder Rang, wie er ist.
pub(super) struct BasisRang { netz: Option<Vec<i8>>, g: [f64; MAX_BASEN], gleich: bool }

impl BasisRang {
    /// `netz`: Netz je Basis (netzBasen), falls schon gerechnet; sonst rechnet `neu` es nur, wenn ein Gewicht nicht 1 ist
    pub fn neu(welt: &mut dyn Welt, z: &Zustand, netz: Option<Vec<i8>>) -> BasisRang {
        let s = PAR(z.spieler).personalSpanne;
        let mut g = [1.0f64; MAX_BASEN];
        for k in 0..anzahlBasen(z) { g[k] = super::super::zwecke::personalGewicht(z, k, s); }
        let gleich = g.iter().all(|&x| x == 1.0);
        let netz = if netz.is_none() && !gleich { Some(netzBasen(welt, z)) } else { netz };
        BasisRang { netz, g, gleich }
    }
    /// Basis an der Editor-Kachel (x, y)
    fn basisAn(z: &Zustand, x: i32, y: i32) -> usize { super::super::zwecke::naechsteBasis(z, x, y) }
    /// Basis des Gebaeudes u: Netz seiner Flaeche, sonst die naechste am Ort
    pub fn basis(&self, welt: &mut dyn Welt, z: &Zustand, u: Id) -> usize {
        let typ = welt.GetType(u);
        let lo = welt.Location(u);
        let (ex, ey) = (edX(welt, z, lo), edY(welt, z, lo));
        if let Some(n) = &self.netz {
            let r = rechteckUm(welt, typ, ex, ey);
            if let Some(k) = netzBasisVon(z, n, &r) { return k.min(MAX_BASEN - 1); }
        }
        Self::basisAn(z, ex, ey)
    }
    /// Gewicht der Basis k
    pub fn gewicht(&self, k: usize) -> f64 { self.g[k.min(MAX_BASEN - 1)] }
    fn mal(r: i32, g: f64) -> i32 { if g == 1.0 { r } else { (r as f64 * g).round() as i32 } }
    /// Rang r (des Typs) fuer das Gebaeude u
    pub fn rang(&self, welt: &mut dyn Welt, z: &Zustand, u: Id, r: i32) -> i32 {
        if self.gleich { return r; }
        let k = self.basis(welt, z, u);
        Self::mal(r, self.gewicht(k))
    }
    /// Rang r fuer einen Bau an der Editor-Kachel (x, y) (Bausatz unterwegs, Platz)
    pub fn rangAn(&self, z: &Zustand, x: i32, y: i32, r: i32) -> i32 {
        if self.gleich { return r; }
        Self::mal(r, self.gewicht(Self::basisAn(z, x, y)))
    }
    /// Liegt das fertige Gebaeude ausserhalb jedes Netzes (bekommt nie Personal)? Nur mit Netz.
    pub fn ausserhalb(&self, welt: &mut dyn Welt, z: &Zustand, u: Id, typ: i32) -> bool {
        match &self.netz {
            Some(n) if hatStutzen(welt, typ) && typ != mapCommandCenter => {
                let lo = welt.Location(u);
                let (ex, ey) = (edX(welt, z, lo), edY(welt, z, lo));
                let r = rechteckUm(welt, typ, ex, ey);
                netzBasisVon(z, n, &r).is_none()
            }
            _ => false,
        }
    }
}

/// C++: void arbeitErheben(const Zustand& z, Lage& l)  (op2_ki.hpp:2266)
pub fn arbeitErheben(welt: &mut dyn Welt, z: &Zustand, l: &mut Lage) {
    let br = BasisRang::neu(welt, z, None);
    for &t in GEBAEUDE.iter() {
        let liste = welt.PlayerBuildingEnum(z.spieler, t);
        let r0 = rang(welt, z, l, t);
        let arb = welt.GetWorkersRequired(t, z.spieler);
        let wiss = welt.GetScientistsRequired(t, z.spieler);
        if arb <= 0 && wiss <= 0 { continue; }
        for u in liste {
            let r = br.rang(welt, z, u, r0);
            // Im Bau: braucht sein Personal, sobald es steht (Anspruch). Under construction: claims its staff.
            if welt.GetCurAction(u) == moObjWait {
                let rn = rangNeu(welt, z, l, t, l.geb[t as usize] - 1);
                let rn = br.rang(welt, z, u, rn);
                anspruchDazu(welt, l, t, rn, arb, wiss, 0, 0, false);
                continue;
            }
            if welt.GetCurAction(u) != moDone || welt.IsBusy(u) { continue; } // im Bau, stillgelegt oder arbeitet
            if arb > 0 && !welt.HasWorkers(u) {
                l.arbFehlt += arb;
                if t < 128 { l.unbesetzt[t as usize] += 1; }
                anspruchDazu(welt, l, t, r, arb, 0, 0, 0, false);
                continue;
            }
            if wiss > 0 && !welt.HasScientists(u) {
                l.wissFehlt += wiss;
                if t < 128 { l.unbesetzt[t as usize] += 1; }
                anspruchDazu(welt, l, t, r, 0, wiss, 0, 0, false);
                continue;
            }
            if arb > 0 {
                for i in 0..=10 { if r < i * 10 { l.arbStilllegbar[i as usize] += arb; } }
            }
        }
    }
    // Bausaetze unterwegs zum Bauplatz (schon bezahlt): Personal. Kits on the way: their staff.
    for i in 0..z.anzahlPlaetze as usize {
        let q = z.plaetze[i];
        if q.zustand != P_FAHRT && q.zustand != P_BAUT { continue; }
        let typ = q.typ as i32;
        let rn = rangNeu(welt, z, l, typ, l.geb[typ as usize]);
        let rn = br.rangAn(z, q.x0 as i32, q.y0 as i32, rn);
        let a = welt.GetWorkersRequired(typ, z.spieler);
        let w = welt.GetScientistsRequired(typ, z.spieler);
        anspruchDazu(welt, l, typ, rn, a, w, 0, 0, false);
    }
    // (Bausaetze zu Plaetzen anderer Basen mit eigener Bauliste meldeten hier probeweise auch ihr Personal an -- im Pruefstand
    // weniger Erz, 858 -> 837 je 1000 Ticks, weil Wissenschaftler frueher gebunden waren; nicht uebernommen, op2-ki#10)
    // Vorhaben der letzten Bauwahl und Weck-Wunsch (Fahrzeugfabrik, Strukturfabrik). Plans and wake wishes.
    let sp = (z.spieler & 7) as usize;
    {
        let (vt, liste) = vorhabenListe(sp);
        if welt.Tick() - vt < 6000 {
            for a in liste.iter() {
                anspruchDazu(welt, l, a.typ, a.rang, a.menge[M_ARB], a.menge[M_WISS], a.menge[M_ERZ], a.menge[M_SELTEN], true);
            }
        }
    }
    if let Some((n, r)) = super::super::anmeldung::arbeiterWunsch(welt, z) {
        anspruchDazu(welt, l, -2, r, n, 0, 0, 0, false);
    }
    // Erwartete erste Fahrzeugfabrik: Arbeiter und Erz, sobald der Weg zum Lynx begonnen hat (sonst bildete die Uni die Arbeiter
    // aus, bevor die Bauwahl die Fabrik ueberhaupt pruefte -- Eden 2026-11-09: Uni 20 Ticks nach Forschungsbeginn, Fabrik erst 18000).
    // Expected first vehicle factory: its workers and ore are claimed as soon as the way to the Lynx has begun.
    if fabrikErwartet(welt, z, l) {
        let mut schon = false;
        let (vt, liste) = vorhabenListe(sp);
        if welt.Tick() - vt < 6000 { for a in liste.iter() { if a.typ == mapVehicleFactory { schon = true; } } }
        if !schon {
            let rg = rang(welt, z, l, mapVehicleFactory);
            let arb = welt.GetWorkersRequired(mapVehicleFactory, z.spieler);
            let erz = welt.GetOreCost(mapVehicleFactory, z.spieler);
            let sel = welt.GetRareOreCost(mapVehicleFactory, z.spieler);
            anspruchDazu(welt, l, mapVehicleFactory, rg, arb, 0, erz, sel, true);
        }
    }
    // Erwartete Seltenerz-Schmelze: Arbeiter und Erz; solange das Erz fehlt, warten neue Kampffahrzeuge (Fabrikgruppe haelt ihr Soll).
    // Expected rare-ore smelter: its workers and ore; while ore is short, new combat vehicles wait.
    if seltenErwartet(welt, z, l) {
        let mut schon = false;
        let (vt, liste) = vorhabenListe(sp);
        if welt.Tick() - vt < 6000 { for a in liste.iter() { if a.typ == mapRareOreSmelter { schon = true; } } }
        if !schon {
            let rg = rang(welt, z, l, mapRareOreSmelter);
            let arb = welt.GetWorkersRequired(mapRareOreSmelter, z.spieler);
            let erz = welt.GetOreCost(mapRareOreSmelter, z.spieler);
            let sel = welt.GetRareOreCost(mapRareOreSmelter, z.spieler);
            anspruchDazu(welt, l, mapRareOreSmelter, rg, arb, 0, erz, sel, true);
        }
        l.seltenSpart = l.erz < welt.GetOreCost(mapRareOreSmelter, z.spieler);
    }
    // Neues Modell: lohnende Erzschmelze -- Arbeiter und Erz vormerken; solange das Erz fehlt, warten neue Kampffahrzeuge.
    if PAR(z.spieler).erzAusbau >= 0.5 {
        let bl = super::planung::bilanz(welt, z, l);
        let ew = super::planung::erzWahl(welt, z, l, &bl);
        if ew.typ == mapCommonOreSmelter && ew.nutzen >= PAR(z.spieler).schmelzeNutzen {
            let rg = rang(welt, z, l, mapCommonOreSmelter);
            let arb = welt.GetWorkersRequired(mapCommonOreSmelter, z.spieler);
            let erz = welt.GetOreCost(mapCommonOreSmelter, z.spieler);
            anspruchDazu(welt, l, mapCommonOreSmelter, rg, arb, 0, erz, 0, true);
            l.erzSpart = l.erz < erz;
        }
    }
    // Bauwuensche der Zweitbasen (Erz-Rangliste ueber alle Basen, op2-ki#9 Stufe 3)
    super::super::anmeldung::erzWuenscheEintragen(welt, z, l);
    // vormerkungen liest nur l.geb (nicht die Ausgabefelder): Kopie der Lage als Eingabe
    let kopie = l.clone();
    let (mut ve, mut vs, mut vf) = (l.vorErz, l.vorSelten, l.vorFuer);
    vormerkungen(welt, z, &kopie, &mut ve, &mut vs, &mut vf);
    l.vorErz = ve; l.vorSelten = vs; l.vorFuer = vf;
    // Missionsmodus: ein befohlener Aussenposten hat Vorrang -- seine Kosten sind vorgemerkt (Verteidigung unter Druck darf
    // trotzdem darauf zugreifen, bauwahl waehle)
    // Nie mehr vormerken, als das Lager neben dem teuersten Kolonie-Bau fasst (op2-ki#24): 10 600 vorgemerkt bei erzMax 10 000
    // hielten den Kindergarten dauerhaft fest (editor#7, cm03 im Original). Der Rest zaehlt nur fuer den Lager-Wunsch.
    if let Some(k) = super::super::zweitbasis::postenWartet(welt, z, l) {
        let mut v = k;
        if l.erzMax > 0 {
            let reserve = [mapNursery, mapUniversity, mapResidence, mapMedicalCenter, mapAgridome].iter().map(|&t| welt.GetOreCost(t, z.spieler)).max().unwrap_or(0);
            v = k.min((l.erzMax - reserve - l.vorErz).max(0));
            l.vorUeber += k - v;
        }
        super::super::anmeldung::erzVormerken(l, v, "Aussenposten der Mission", false);
    }
    // Missionsmodus: offene Roehren vormerken -- die BuildingGroup baut eine Roehre nur mit Erz, und ohne Roehre bekam die
    // Fahrzeugfabrik kein Personal (keine Lastwagen, kein Erz: cm03 stand 200 000 Ticks still)
    if PAR(z.spieler).roehrenVorrang > 0.0 {
        let n = (0..z.anzahlRoehren.max(0) as usize).filter(|&i| z.roehren[i].zustand == 1).count() as i32;
        if n > 0 { let k = n * welt.GetOreCost(mapTube, z.spieler).max(1); super::super::anmeldung::erzVormerken(l, k, "offene Roehren", true); }
    }
}


// Rust-Erweiterung (neues Modell): Erz, das beim Stilllegen von u verfaellt. Die Engine zaehlt nur laufende Schmelzen und
// Lager zur Lagergroesse (colony 0x472xxx: max = laufende Schmelzen x Lager + laufende Tanks x Lager) und kappt den Vorrat
// darauf -- eine stillgelegte einzige Schmelze loescht den ganzen Vorrat. Anteil je laufendem Lagergebaeude gleich verteilt.
pub fn erzVerlustBeiStill(welt: &mut dyn Welt, z: &Zustand, l: &Lage, u: Id) -> i32 {
    let typ = welt.GetType(u);
    let (gruppe, vorrat, max): (&[i32], i32, i32) = match typ {
        t if t == mapCommonOreSmelter || t == mapCommonStorage => (&[mapCommonOreSmelter, mapCommonStorage], l.erz, l.erzMax),
        t if t == mapRareOreSmelter || t == mapRareStorage => (&[mapRareOreSmelter, mapRareStorage], l.selten, l.seltenMax),
        _ => return 0,
    };
    let mut n = 0;
    for &gt in gruppe.iter() {
        for v in welt.PlayerBuildingEnum(z.spieler, gt) {
            if welt.IsLive(v) && welt.GetCurAction(v) == moDone && !welt.IsBusy(v) && welt.HasPower(v) && welt.HasWorkers(v) { n += 1; }
        }
    }
    if n == 0 { return 0; }
    let rest = max - max / n;
    if vorrat > rest { vorrat - rest } else { 0 }
}

// Arbeiter-Rangliste / worker ranking (alle 200 Ticks, eine Aenderung je Runde):
// - Ein wichtiges Gebaeude steht fertig, aber ohne Arbeiter -> das unwichtigste laufende stilllegen (DoIdle).
// - Sonst, wenn Arbeiter frei sind -> das wichtigste stillgelegte wieder einschalten (DoUnIdle).
// Idle the least important running building for a more important unstaffed one; unidle when workers free up.
/// C++: void arbeit(Zustand& z, const Lage& l)  (op2_ki.hpp:2328)
/// Wer im Personalvergleich fehlt bzw. Opfer waere: wichtigstes fertiges Gebaeude ohne Arbeiter (fehlt) bzw. ohne
/// Wissenschaftler (fehltWiss), unwichtigstes laufendes mit Arbeitern (opfer), samt Rang
pub(super) struct Personal { fehlt: Id, opfer: Id, fehltWiss: Id, rFehlt: i32, rOpfer: i32 }

/// C++: void arbeit(Zustand& z, const Lage& l). Je 200 Ticks hoechstens eine Massnahme. Rust 2026-11-18 aufgeteilt (Verhalten gleich).
pub fn arbeit(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
    let t = welt.Tick();
    if t < z.naechsteArbeit || standardVolk(welt, l) { return; }
    z.naechsteArbeit = t + 200;
    let sp = z.spieler;
    parkListeBereinigen(welt, z);
    if kigaBremse(welt, z, l) { return; }
    if haengendeWecken(welt, z, l, sp) { return; }   // Rang x Gewicht dort mit eigenem BasisRang (selten gebraucht)
    // Strommangel: ein wichtiges Gebaeude steht ohne Strom, ein unwichtigeres laeuft -> das unwichtigere abschalten.
    // Power shortage: idle a lesser consumer.
    // Neues Modell: Anschluss aus dem Roehrennetz; ein Gebaeude ausserhalb bekommt nie Personal (Arbeiter nur im Netz einer
    // Kommandozentrale), Stilllegen fuer es waere reiner Verlust. Lager, deren Stilllegen Erz vernichtet, sind keine Opfer.
    let nb = netzBasen(welt, z);
    let br = BasisRang::neu(welt, z, Some(nb));
    if stromUmverteilen(welt, z, l, sp, &br) { return; }
    let Personal { fehlt, opfer, fehltWiss, rFehlt, rOpfer } = personalErheben(welt, z, l, sp, &br);
    if wissFuerGebaeude(welt, z, sp, fehlt, fehltWiss) { return; }
    // Arbeiter-Wunsch (z.B. Fahrzeugfabrik fuer den Seltenerz-Miner) wie ein fehlendes Gebaeude behandeln
    let wunsch = super::super::anmeldung::arbeiterWunsch(welt, z).is_some_and(|(n, _)| l.arbFrei < n);
    if wunschStilllegen(welt, z, fehlt, wunsch, opfer, rOpfer) { return; }
    if wissAlsArbeiter(welt, z, l, sp, fehlt) { return; }
    if fuerFehlendesStilllegen(welt, z, fehlt, opfer, rFehlt, rOpfer) { return; }
    if fehlt != 0 || wunsch || l.arbFrei <= 0 || z.anzahlGeparkt == 0 { return; }
    geparktesWecken(welt, z, l, sp, &br);
}

/// PAR kigaBremse (Missionsmodus; Nutzer 2026-11-22: "Bei Ueberschuss einfach Kindergarten abschalten"): leben mehr als 95 %
/// so viele Menschen wie Wohnraum da ist oder sinkt die Nahrung, werden die Kindergaerten stillgelegt (geparkt, Grund 3);
/// unter 85 % und ohne Nahrungsverlust wieder ein. Vorher wuchs die Bevoelkerung ueber Wohnraum und Nahrung hinaus und
/// verhungerte (cm03: 1745 Menschen bei 1400 Wohnplaetzen, Nahrung -440).
pub(super) fn kigaBremse(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) -> bool {
    if PAR(z.spieler).kigaBremse < 0.5 { return false; }
    // erst, wenn die Basis steht (mindestens 100 Wohnplaetze): am Anfang gibt es keinen Wohnraum, und ohne Kindergarten waechst
    // keine Generation nach -- die Kolonie starb aus
    // Nutzer 2026-11-22: "Sobald mehr als 20 Arbeiter frei sind, soll der Kindergarten ausgestellt werden, und erst wieder
    // angehen, wenn die freien Arbeiter unter 15 fallen." Dazu bleibt er aus, solange mehr Menschen als Wohnplaetze da sind
    // oder die Nahrung sinkt und knapp wird (sonst Hungersnot).
    let (m, w) = (l.menschen, l.wohnraum);
    let eng = m >= w || (l.nahrungNetto < 0 && l.nahrung < m * 20);
    let (aus, an) = super::super::modus::kigaSchwellen(z);   // Parameter kigaAus/kigaAn, im Editor per Befehl einstellbar
    let ueber = w >= 100 && (l.arbFrei > aus || eng);
    let unter = w < 100 || (l.arbFrei < an && !eng);
    if ueber && (z.anzahlGeparkt as usize) < 16 {
        if let Some(u) = welt.PlayerBuildingEnum(z.spieler, mapNursery).into_iter().find(|&u| welt.GetCurAction(u) == moDone && !welt.IsBusy(u)) {
            welt.DoIdle(u);
            let n = z.anzahlGeparkt as usize; z.geparkt[n] = u; z.geparktGrund[n] = 3; z.anzahlGeparkt += 1;
            let lo = welt.Location(u); let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
            melde(welt, z, "arbeit", mapNursery, x, y, &format!("Kindergarten stillgelegt: {} Arbeiter frei, {} Menschen bei {} Wohnplaetzen, Nahrung netto {}", l.arbFrei, m, w, l.nahrungNetto));
            return true;
        }
    }
    if unter {
        if let Some(i) = (0..z.anzahlGeparkt as usize).find(|&i| z.geparktGrund[i] == 3) {
            let u = z.geparkt[i];
            welt.DoUnIdle(u);
            let n = z.anzahlGeparkt as usize - 1;
            z.geparkt[i] = z.geparkt[n]; z.geparktGrund[i] = z.geparktGrund[n]; z.anzahlGeparkt -= 1;
            let lo = welt.Location(u); let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
            melde(welt, z, "arbeit", mapNursery, x, y, &format!("Kindergarten wieder ein: {} Arbeiter frei, {} Menschen bei {} Wohnplaetzen", l.arbFrei, m, w));
            return true;
        }
    }
    false
}

/// Liste bereinigen: zerstoerte oder schon wieder laufende Gebaeude entfernen
pub(super) fn parkListeBereinigen(welt: &mut dyn Welt, z: &mut Zustand) {
    let mut k = 0usize;
    for i in 0..z.anzahlGeparkt as usize {
        let u: Id = z.geparkt[i];
        if welt.IsLive(u) && welt.IsBusy(u) && welt.GetCurAction(u) == moDone {
            z.geparktGrund[k] = z.geparktGrund[i]; z.geparkt[k] = z.geparkt[i]; k += 1;
        }
    }
    z.anzahlGeparkt = k as i32;
}

/// Haengende Stilllegungen: ein Gebaeude steht stillgelegt da, ohne dass die KI es geparkt hat. Erneut einschalten.
/// Stuck idle: re-issue DoUnIdle for buildings idle without being parked by the AI.
pub(super) fn haengendeWecken(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, sp: i32) -> bool {
    for &typ in GEBAEUDE.iter() {
        // Nur Gebaeude, die Strom UND Personal brauchen. Only buildings needing power and staff.
        if welt.GetPowerRequired(typ, sp) <= 0 || (welt.GetWorkersRequired(typ, sp) <= 0 && welt.GetScientistsRequired(typ, sp) <= 0) { continue; }
        for u in welt.PlayerBuildingEnum(sp, typ) {
            if welt.GetCurAction(u) != moDone || !welt.IsBusy(u) || welt.HasPower(u) || welt.HasWorkers(u) { continue; }
            if u == z.fabrikStill { continue; }
            let mut weitereStill = false;
            for i in 0..MAX_VF { if z.fabrikStillW[i] == u { weitereStill = true; } }
            if weitereStill { continue; }
            let mut geparktHier = false;
            for i in 0..z.anzahlGeparkt as usize { if z.geparkt[i] == u { geparktHier = true; } }
            if geparktHier { continue; }
            // Basis aufgegeben (op2-ki#12): stillgelegt lassen, bis dort wieder eine Kommandozentrale steht
            if super::super::zweitbasis::aufgegebenStill(welt, z, u) { continue; }
            let r0 = rang(welt, z, l, typ);
            let br = BasisRang::neu(welt, z, None);
            let rr = br.rang(welt, z, u, r0);
            if l.arbFrei - beansprucht(welt, l, M_ARB as i32, rr + 1, -1) < welt.GetWorkersRequired(typ, sp) { continue; } // DoUnIdle wirkt nur mit genug Arbeitern
            welt.DoUnIdle(u);
            let lo = welt.Location(u);
            let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
            melde(welt, z, "arbeit", typ, x, y, "hing stillgelegt (nicht geparkt) -- erneut eingeschaltet");
            return true;
        }
    }
    false
}

/// Strommangel: ein wichtiges Gebaeude steht ohne Strom, ein unwichtigeres laeuft -> das unwichtigere abschalten
pub(super) fn stromUmverteilen(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, sp: i32, br: &BasisRang) -> bool {
    if z.anzahlGeparkt < 16 {
        let (mut ohne, mut weg): (Id, Id) = (0, 0);
        let (mut rOhne, mut rWeg) = (-1, 1000);
        for &typ in GEBAEUDE.iter() {
            if welt.GetPowerRequired(typ, sp) <= 0 || typ == mapCommandCenter { continue; }
            let r0 = rang(welt, z, l, typ);
            for u in welt.PlayerBuildingEnum(sp, typ) {
                if !welt.IsLive(u) || welt.GetCurAction(u) != moDone || welt.IsBusy(u) { continue; }
                let r = br.rang(welt, z, u, r0);
                if !welt.HasPower(u) { if r > rOhne { rOhne = r; ohne = u; } }
                else if r < rWeg && typ != mapGuardPost && !(erzVerlustBeiStill(welt, z, l, u) > 0) { rWeg = r; weg = u; } // Tuerme halten die Kolonie, sie bleiben an
            }
        }
        if ohne != 0 && weg != 0 && rWeg + 5 < rOhne {
            welt.DoIdle(weg);
            let n = z.anzahlGeparkt as usize;
            z.geparktGrund[n] = 0;
            z.geparkt[n] = weg; z.anzahlGeparkt += 1;
            let wt = welt.GetType(weg);
            let lo = welt.Location(weg);
            let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
            let ot = welt.GetType(ohne);
            let on = name(welt, ot);
            melde(welt, z, "arbeit", wt, x, y, &format!("stillgelegt (Rang {}) -- Strom fuer {} (Rang {})", rWeg, on, rOhne));
            return true;
        }
    }
    false
}

/// Wichtigstes fertiges Gebaeude ohne Arbeiter (bzw. ohne Wissenschaftler) und unwichtigstes laufendes mit Arbeitern
pub(super) fn personalErheben(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, sp: i32, br: &BasisRang) -> Personal {
    let (mut fehlt, mut opfer, mut fehltWiss): (Id, Id, Id) = (0, 0, 0);
    let (mut rFehlt, mut rOpfer, mut rFehltWiss) = (-1, 1000, -1);
    for &typ in GEBAEUDE.iter() {
        let arbN = welt.GetWorkersRequired(typ, sp);
        let wissN = welt.GetScientistsRequired(typ, sp);
        if arbN <= 0 && wissN <= 0 { continue; }
        let r0 = rang(welt, z, l, typ);
        for u in welt.PlayerBuildingEnum(sp, typ) {
            if welt.GetCurAction(u) != moDone || welt.IsBusy(u) { continue; } // im Bau, stillgelegt oder arbeitet
            let ausserhalb = br.ausserhalb(welt, z, u, typ);
            // Rang x Gewicht der Basis (op2-ki#10): ersetzt den Sonderweg der zweiten Basis (+30 und nie stilllegen, aus cm03)
            let r = br.rang(welt, z, u, r0);
            if arbN > 0 && !welt.HasWorkers(u) { if r > rFehlt && !ausserhalb { rFehlt = r; fehlt = u; } }
            else if wissN > 0 && !welt.HasScientists(u) { if r > rFehltWiss && !ausserhalb { rFehltWiss = r; fehltWiss = u; } }
            else if arbN > 0 && r < rOpfer && typ != mapCommandCenter && !(erzVerlustBeiStill(welt, z, l, u) > 0) { rOpfer = r; opfer = u; }
        }
    }
    Personal { fehlt, opfer, fehltWiss, rFehlt, rOpfer }
}

/// Gebaeude ohne Wissenschaftler: die unwichtigste laufende Forschung gibt welche ab (Personal geht vor Forschung)
pub(super) fn wissFuerGebaeude(welt: &mut dyn Welt, z: &mut Zustand, sp: i32, fehlt: Id, fehltWiss: Id) -> bool {
    if fehltWiss != 0 && fehlt == 0 {
        let mut quelle: Id = 0;
        let (mut gQ, mut aQ) = (99, 0);
        let labTypen = [mapBasicLab, mapStandardLab, mapAdvancedLab];
        for &lt in labTypen.iter() {
            for lab in welt.PlayerBuildingEnum(sp, lt) {
                if !welt.IsLive(lab) { continue; } // gerade zerstoert
                let th = welt.GetLabCurrentTopic(lab);
                let anz = welt.GetLabScientistCount(lab);
                if th <= 0 || anz <= 1 { continue; }
                let i2 = if th < welt.GetTechCount() { th } else { techIndex(welt, th) };
                let g = if i2 >= 0 { let id = super::forschung::techInfo(welt, i2).id; themaGruppe(welt, id) } else { 0 };
                if g < gQ || (g == gQ && anz > aQ) { gQ = g; aQ = anz; quelle = lab; }
            }
        }
        if quelle != 0 {
            let ft = welt.GetType(fehltWiss);
            let mut ab = welt.GetScientistsRequired(ft, sp);
            if ab > aQ - 1 { ab = aQ - 1; }
            welt.SetLabScientistCount(quelle, aQ - ab);
            welt.RecalculateValues(sp);
            let lo = welt.Location(fehltWiss);
            let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
            melde(welt, z, "arbeit", ft, x, y, &format!("ohne Wissenschaftler -- Forschung im Labor gibt {} ab (Personal vor Forschung)", ab));
            return true;
        }
    }
    false
}

/// Fuer Wuensche (z.B. Fahrzeugfabrik fuer den Seltenerz-Miner) nur Unwichtiges stilllegen (Rang < 50)
pub(super) fn wunschStilllegen(welt: &mut dyn Welt, z: &mut Zustand, fehlt: Id, wunsch: bool, opfer: Id, rOpfer: i32) -> bool {
    if fehlt == 0 && wunsch && opfer != 0 && rOpfer < 50 && rOpfer + 5 < z.wunschRang && z.anzahlGeparkt < 16 {
        welt.DoIdle(opfer);
        let n = z.anzahlGeparkt as usize;
        z.geparktGrund[n] = 0;
        z.geparkt[n] = opfer; z.anzahlGeparkt += 1;
        let ot = welt.GetType(opfer);
        let lo = welt.Location(opfer);
        let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
        melde(welt, z, "arbeit", ot, x, y,
              &format!("stillgelegt (Rang {}), Arbeiter fuer einen Wunsch (Rang {}, {} Arbeiter)", rOpfer, z.wunschRang, z.wunschArbeiter));
        return true;
    }
    false
}

/// Rust (PAR wissArbeit, Nutzer 2026-11-17): fehlen einem Gebaeude Arbeiter, gibt die unwichtigste laufende Forschung
/// Wissenschaftler ab -- die Engine setzt freie Wissenschaftler selbst als Arbeiter ein. Erst danach wird stillgelegt.
pub(super) fn wissAlsArbeiter(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, sp: i32, fehlt: Id) -> bool {
    if fehlt != 0 {
        let ft = welt.GetType(fehlt);
        let brauche = welt.GetWorkersRequired(ft, sp) - l.arbFrei.max(0) - l.wissFrei.max(0);
        if brauche > 0 {
            let mut quelle: Id = 0;
            let (mut gQ, mut aQ) = (99, 0);
            for &lt in [mapBasicLab, mapStandardLab, mapAdvancedLab].iter() {
                for lab in welt.PlayerBuildingEnum(sp, lt) {
                    if !welt.IsLive(lab) { continue; }
                    let th = welt.GetLabCurrentTopic(lab);
                    let anz = welt.GetLabScientistCount(lab);
                    if th <= 0 || anz <= 1 { continue; }
                    let i2 = if th < welt.GetTechCount() { th } else { techIndex(welt, th) };
                    let g = if i2 >= 0 { let id = super::forschung::techInfo(welt, i2).id; themaGruppe(welt, id) } else { 0 };
                    if g < gQ || (g == gQ && anz > aQ) { gQ = g; aQ = anz; quelle = lab; }
                }
            }
            if quelle != 0 {
                let ab = brauche.min(aQ - 1);
                welt.SetLabScientistCount(quelle, aQ - ab);
                welt.RecalculateValues(sp);
                let lo = welt.Location(fehlt);
                let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
                melde(welt, z, "arbeit", ft, x, y, &format!("ohne Arbeiter -- Forschung gibt {} Wissenschaftler ab, die als Arbeiter einspringen (statt Stilllegen)", ab));
                return true;
            }
        }
    }
    false
}

/// Fuer ein wichtigeres Gebaeude ohne Arbeiter das unwichtigste laufende stilllegen
pub(super) fn fuerFehlendesStilllegen(welt: &mut dyn Welt, z: &mut Zustand, fehlt: Id, opfer: Id, rFehlt: i32, rOpfer: i32) -> bool {
    if fehlt != 0 && opfer != 0 && rOpfer + 5 < rFehlt && z.anzahlGeparkt < 16 {
        welt.DoIdle(opfer);
        let n = z.anzahlGeparkt as usize;
        z.geparktGrund[n] = 0;
        z.geparkt[n] = opfer; z.anzahlGeparkt += 1;
        let ot = welt.GetType(opfer);
        let lo = welt.Location(opfer);
        let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
        let ft = welt.GetType(fehlt);
        let fname = name(welt, ft);
        melde(welt, z, "arbeit", ot, x, y, &format!("stillgelegt (Rang {}), Arbeiter fuer {} (Rang {})", rOpfer, fname, rFehlt));
        return true;
    }
    false
}

/// Wichtigstes stillgelegtes, das mit den freien Arbeitern laufen kann, wieder einschalten
pub(super) fn geparktesWecken(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage, sp: i32, br: &BasisRang) {
    let (mut beste, mut rBeste) = (-1i32, -1);
    for i in 0..z.anzahlGeparkt as usize {
        if z.geparktGrund[i] != 0 { continue; } // Leerlauf: weckt der zustaendige Bereich
        let u: Id = z.geparkt[i];
        let ut = welt.GetType(u);
        let r0 = rang(welt, z, l, ut);
        let r = br.rang(welt, z, u, r0);
        if welt.GetPowerRequired(ut, sp) > l.stromFrei { continue; } // erst, wenn Strom da ist
        let frei = l.arbFrei - beansprucht(welt, l, M_ARB as i32, r + 1, -1);
        if welt.GetWorkersRequired(ut, sp) <= frei && r > rBeste { rBeste = r; beste = i as i32; }
    }
    if beste < 0 { return; }
    let b = beste as usize;
    let u: Id = z.geparkt[b];
    welt.DoUnIdle(u);
    let ut = welt.GetType(u);
    let lo = welt.Location(u);
    let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
    melde(welt, z, "arbeit", ut, x, y, &format!("wieder eingeschaltet (Rang {}, {} Arbeiter frei)", rBeste, l.arbFrei));
    z.anzahlGeparkt -= 1;
    let n = z.anzahlGeparkt as usize;
    z.geparkt[b] = z.geparkt[n]; z.geparktGrund[b] = z.geparktGrund[n];
}

/// C++: bool istGeparkt(const Zustand& z, int id)  (op2_ki.hpp:2479)
pub fn istGeparkt(welt: &mut dyn Welt, z: &Zustand, id: i32) -> bool {
    for i in 0..z.anzahlGeparkt as usize { if z.geparkt[i] == id { return true; } }
    false
}

/// C++: void leerlaufWecken(Zustand& z, int id, const char* warum)  (op2_ki.hpp:2484)
pub fn leerlaufWecken(welt: &mut dyn Welt, z: &mut Zustand, id: i32, warum: &str) {
    for i in 0..z.anzahlGeparkt as usize {
        if z.geparkt[i] != id { continue; }
        let u: Id = id;
        let ut = welt.GetType(u);
        let braucht = welt.GetWorkersRequired(ut, z.spieler);
        if welt.GetNumAvailableWorkers(z.spieler) < braucht {
            // DoUnIdle wirkt nur mit genug freien Arbeitern -> Wunsch an die Rangliste, geparkt lassen
            super::super::anmeldung::arbeiterWuenschen(welt, z, braucht, 70);
            return;
        }
        welt.DoUnIdle(u);
        let ut2 = welt.GetType(u);
        let lo = welt.Location(u);
        let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
        melde(welt, z, "arbeit", ut2, x, y, &format!("wieder eingeschaltet: {}", warum));
        // Leerlauf-Zaehler zuruecksetzen (sonst gilt es sofort wieder als "seit langem untaetig")
        for j in 0..z.anzahlLeer as usize {
            if z.leerId[j] == id {
                z.anzahlLeer -= 1;
                let n = z.anzahlLeer as usize;
                z.leerId[j] = z.leerId[n]; z.leerSeit[j] = z.leerSeit[n];
                break;
            }
        }
        z.anzahlGeparkt -= 1;
        let n = z.anzahlGeparkt as usize;
        z.geparkt[i] = z.geparkt[n]; z.geparktGrund[i] = z.geparktGrund[n];
        return;
    }
}

/// C++: void leerlauf(Zustand& z, const Lage& l)  (op2_ki.hpp:2505)
pub fn leerlauf(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
    if standardVolk(welt, l) { return; }
    let t = welt.Tick();
    let mangel = l.arbFrei <= 0 || l.arbFehlt > 0 || l.wissFehlt > 0;
    // Untaetige Gebaeude erfassen
    let mut ids = [0i32; 16];
    let mut seit = [0i32; 16];
    let mut n = 0usize;
    let typen = [mapBasicLab, mapStandardLab, mapAdvancedLab, mapStructureFactory, mapSpaceport];
    for &typ in typen.iter() {
        for u in welt.PlayerBuildingEnum(z.spieler, typ) {
            if welt.GetCurAction(u) != moDone || welt.IsBusy(u) || istGeparkt(welt, z, u) { continue; } // arbeitet / im Bau / geparkt
            // Mit bekanntem Feind bleibt die Strukturfabrik an: Tuerme und Schmelzen muessen sofort nachgebaut werden koennen
            if typ == mapStructureFactory && z.bedrohung > 0 { continue; }
            if typ == mapStructureFactory {
                let mut offen = false;
                for i in 0..z.anzahlPlaetze as usize { if z.plaetze[i].zustand == P_FAHRT || z.plaetze[i].zustand == P_BAUT { offen = true; } }
                let mut kits = false;
                for bay in 0..6 { let k = welt.GetFactoryCargo(u, bay); if k > 0 && k != mapNone { kits = true; } }
                if offen || kits { continue; }
            }
            if super::super::zweitbasis::nichtStart(&*welt, z, u) { continue; }   // Strukturfabrik der zweiten Basis
            // ein befohlener Posten wartet auf Bausaetze aus ihr (op2-ki#26)
            if typ == mapStructureFactory && super::super::zweitbasis::brauchtBausatz(z) { continue; }
            if typ == mapSpaceport && z.ziel == 1 && z.zielErreicht == 0 && hatTech(welt, z, TECH_RAUMFAHRT) { continue; } // gleich gebraucht
            if typ == mapSpaceport && !welt.IsEden(z.spieler) && hatTech(welt, z, 12201) { continue; } // baut EMP-Raketen
            if (typ == mapBasicLab || typ == mapStandardLab || typ == mapAdvancedLab) && welt.GetLabCurrentTopic(u) > 0 { continue; }
            // Ein Labor, das die Forschung braucht, ist nicht "untaetig" -- es wartet auf Wissenschaftler
            if (typ == mapStandardLab || typ == mapAdvancedLab) && z.laborNutzen[if typ == mapAdvancedLab { 3 } else { 2 }] > 0 { continue; }
            // merke(u)
            if n < 16 {
                let mut s0 = t;
                for i in 0..z.anzahlLeer as usize { if z.leerId[i] == u { s0 = z.leerSeit[i]; } }
                ids[n] = u; seit[n] = s0; n += 1;
            }
        }
    }
    for i in 0..n { z.leerId[i] = ids[i]; z.leerSeit[i] = seit[i]; }
    z.anzahlLeer = n as i32;
    if !mangel || z.anzahlGeparkt >= 16 { return; }
    for i in 0..n {
        if t - seit[i] < LEERLAUF_TICKS { continue; }
        let u: Id = ids[i];
        welt.DoIdle(u);
        let g = z.anzahlGeparkt as usize;
        z.geparktGrund[g] = 1;
        z.geparkt[g] = u; z.anzahlGeparkt += 1;
        let ut = welt.GetType(u);
        let lo = welt.Location(u);
        let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
        melde(welt, z, "arbeit", ut, x, y, &format!("Leerlauf seit {} Ticks bei Personalmangel -- stillgelegt", t - seit[i]));
        return; // eins je Runde
    }
}

/// C++: bool kitGesperrt(const Zustand& z, int typ)  (op2_ki.hpp:2556)
pub fn kitGesperrt(welt: &mut dyn Welt, z: &Zustand, typ: i32) -> bool {
    let t = welt.Tick();
    for i in 0..8 { if z.kitGesperrtTyp[i] == typ && z.kitGesperrtBis[i] > t { return true; } }
    false
}

/// C++: void kitSperren(Zustand& z, int typ, int dauer)  (op2_ki.hpp:2561)
pub fn kitSperren(welt: &mut dyn Welt, z: &mut Zustand, typ: i32, dauer: i32) {
    let mut frei = 0usize;
    for i in 0..8 { if z.kitGesperrtBis[i] < z.kitGesperrtBis[frei] { frei = i; } }
    z.kitGesperrtTyp[frei] = typ;
    z.kitGesperrtBis[frei] = welt.Tick() + dauer;
}
