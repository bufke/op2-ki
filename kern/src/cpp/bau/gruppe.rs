//! BuildingGroup: Bauauftraege an die ConVecs (bauGruppe), Roehrenauftraege (roehren).
use super::*;
use super::super::*;
use super::{GEBAEUDE, TECH_RAUMFAHRT, B_ZIEL};

/// C++: void bauGruppe(Zustand& z, const Lage& l)  (op2_ki.hpp:2892)
pub fn bauGruppe(welt: &mut dyn Welt, z: &mut Zustand, l: &Lage) {
    let p = z.spieler;
    let t = welt.Tick();
    // Warteplatz der Gruppe: unter der Basis, frei von Gebaeuden und Erzwegen; alle 2000 Ticks neu pruefen (die Basis waechst).
    // Der gemerkte Platz (g_platz) gilt der Startbasis; eine andere Basis legt ihre Gruppe nur an.
    let start = basisNr(z) == 0;
    // Zweitbasis ohne eigene Strukturfabrik (geteilte Gruppe): die Gruppe der Startbasis; die legt sie an und loest sie auf
    let geteilt = geteilt(z);
    if geteilt && !geteiltUebernehmen(z) { return; }
    if z.bauAn == 0 || (start && t % 2000 < TAKT) {
        let mut rx = z.bx;
        let mut ry = z.by + 9;
        freierWarteplatz(welt, z, &mut rx, &mut ry, 2, false);
        let gp = g_platz.with(|v| v.borrow()[(p & 7) as usize][3]);
        let ruhe = Rect::new(engine(welt, z, rx - 3, ry - 1), engine(welt, z, rx + 3, ry + 2));
        if z.bauAn == 0 {
            z.bau = welt.CreateBuildingGroup(p);
            welt.SetRect(z.bau, ruhe);
            // Soll der Gruppe: ohne angemeldeten Earthworker baut sie keine Roehren (Lauf 7)
            welt.SetTargCount(z.bau, mapEarthworker, mapNone, 1);
            z.bauAn = 1;
            melde(welt, z, "info", mapStructureFactory, rx, ry, &format!("BuildingGroup angelegt (Warteplatz {},{}, frei von Gebaeuden und Erzwegen)", rx, ry));
        } else if gp[0] != rx || gp[1] != ry {
            welt.SetRect(z.bau, ruhe);
            melde(welt, z, "info", mapStructureFactory, rx, ry, &format!("Warteplatz der BuildingGroup verlegt nach {},{} (alter Platz belegt)", rx, ry));
        }
        if start { g_platz.with(|v| { v.borrow_mut()[(p & 7) as usize][3] = [rx, ry]; }); }
    }
    // Einheiten aufnehmen: fertige, ruhige Strukturfabriken und alle ConVecs -- die der Basis (mit mehreren Basen sieht jede nur
    // ihre Einheiten, basiswelt.rs; fuer eine zweite Basis bestellte nimmt keine andere auf)
    for u in welt.PlayerBuildingEnum(p, mapStructureFactory) {
        // geteilte Gruppe: ihre eigene Strukturfabrik kommt nicht in die Gruppe der Startbasis, sondern in ihre eigene
        // (zweitbasis::zweitGruppe) -- Einheiten aus einer Gruppe holen liess das Original abstuerzen
        if geteilt { continue; }
        if bereit(welt, u) && !inGruppe(welt, z.bau, u) {
            welt.TakeUnit(z.bau, u);
            let lo = welt.Location(u);
            let (x, y) = (edX(welt, z, lo), edY(welt, z, lo));
            melde(welt, z, "info", mapStructureFactory, x, y, &format!("Strukturfabrik {} in die BuildingGroup", u));
        }
    }
    let mut getragen = [0i32; 128];
    for u in welt.PlayerVehicleEnum(p) {
        if z.vorratCv > 0 && u == z.vorratCv { continue; }   // baut die Startbausaetze daneben   // Missionsmodus: Einheit der zweiten Basis
        if welt.GetType(u) == mapEarthworker && !inGruppe(welt, z.bau, u) { welt.TakeUnit(z.bau, u); continue; } // baut die Roehren
        if welt.GetType(u) != mapConVec { continue; }
        // der Konvoi mit dem Bausatz einer Strukturfabrik (op2-ki#25): nicht in die Gruppe -- sonst baute sie ihn hier auf
        // ("Bausatz liegt schon auf einem ConVec"), und aus einer Gruppe holen liess das Original abstuerzen
        if super::super::zweitbasis::liefertKonvoi(p, u) { continue; }
        if !inGruppe(welt, z.bau, u) { welt.TakeUnit(z.bau, u); }
        let k = welt.GetCargo(u);
        // Nur ruhige ConVecs zaehlen: waehrend des Baus traegt der ConVec den Bausatz noch.
        if k > 0 && k < 128 && k != mapNone && !welt.IsBusy(u) && welt.GetCurAction(u) == moDone { getragen[k as usize] += 1; }
    }
    // Aufgezeichnete Plaetze nachfuehren
    let mut offen = 0;
    for i in 0..z.anzahlPlaetze as usize {
        let q = z.plaetze[i];
        if q.zustand != P_FAHRT && q.zustand != P_BAUT { continue; }
        if stehtDa(welt, z, &q) {
            z.plaetze[i].zustand = P_STEHT; z.plaetze[i].seit = t;
            melde(welt, z, "fertig", q.typ as i32, q.x0 as i32, q.y0 as i32, "Gebaeude steht (im Bau oder fertig)");
            continue;
        }
        if z.vorratPlatz == i as i32 + 1 { continue; }   // baut der Vorrat-ConVec
        offen += 1;
        if t - q.seit > GEDULD_GRUPPE && selten(welt, z, 1, 3000) {
            melde(welt, z, "warte", q.typ as i32, q.x0 as i32, q.y0 as i32,
                  &format!("BuildingGroup baut seit {} Ticks noch nicht (Erz {}, Seltenerz {}, Strukturfabrik {})",
                           t - q.seit, l.erz, l.selten, if l.sf != 0 { "da" } else { "fehlt" }));
        }
    }
    // die Auftraege der Zweitbasen in derselben Gruppe zaehlen mit (die Gruppe baut nacheinander)
    let fremdOffen = geteiltOffen(z, -1);
    offen += fremdOffen;
    // PAR bauAbbruch (2026-11-20): ein aufgezeichneter Bau, der nach so vielen Ticks noch nicht steht, sperrt die Gruppe fuer
    // alles andere (mp4_08: ein Wachturm 33000 Ticks, Medical Center und Schmelze kamen nie). Die Welt kennt kein Loeschen
    // einzelner Auftraege: Platz sperren, BuildingGroup aufloesen und neu anlegen, die anderen offenen Plaetze freigeben.
    let ab = 8000;   // bauAbbruch fest
    if ab > 0 && offen > 0 && !geteilt {
        let mut haengt: Option<usize> = None;
        for i in 0..z.anzahlPlaetze as usize {
            let q = z.plaetze[i];
            // Missionsmodus: ferne Plaetze (Aussenposten) bekommen Fahrzeit dazu -- die ConVecs holen jeden Bausatz daheim
            // (ml4_05: Seltenerz-Schmelze 40 Kacheln weg, Bausatz erst nach 7400 Ticks unterwegs)
            let geduld = if super::super::modus::vh(z).ferneBauGeduld {
                let d = ((((q.x0 as i32 - z.bx).pow(2) + (q.y0 as i32 - z.by).pow(2)) as f64).sqrt() - 15.0).max(0.0);
                ab + (d * 150.0) as i32
            } else { ab };
            if (q.zustand == P_FAHRT || q.zustand == P_BAUT) && t - q.seit > geduld { haengt = Some(i); break; }
        }
        // ein haengender Auftrag einer Zweitbasis in derselben Gruppe sperrt sie ebenso: Platz dort sperren, Gruppe neu
        if haengt.is_none() && fremdOffen > 0 {
            // ihre Plaetze liegen fern: Fahrzeit dazu (die ConVecs holen jeden Bausatz daheim), wie ferneBauGeduld im Missionsmodus
            let (bx, by) = (z.bx, z.by);
            let geduld = |x0: i32, y0: i32| ab + (((((x0 - bx).pow(2) + (y0 - by).pow(2)) as f64).sqrt() - 15.0).max(0.0) * 150.0) as i32;
            if let Some((j, i, typ, x0, y0)) = geteiltHaengt(z, t, geduld) {
                for k in 0..z.anzahlPlaetze as usize { if z.plaetze[k].zustand == P_FAHRT || z.plaetze[k].zustand == P_BAUT { z.plaetze[k].zustand = P_FREI; } }
                geteiltAufloesen(z, Some((j, i)));
                // Risiko auf dem Weg (op2-ki#25): die Basis merkt sich den Abbruch fuer die Rechnung ihrer Bauweise
                super::super::zweitbasis::abbruchMerken(p, j);
                let g = z.bau; welt.Destroy(g); z.bauAn = 0;
                if super::super::modus::vh(z).roehrenPflege {
                    for i in 0..z.anzahlRoehren.max(0) as usize { if z.roehren[i].zustand == 1 { z.roehren[i].zustand = 2; } }
                }
                melde(welt, z, "diagnose", typ, x0, y0, &format!("Bauauftrag der Zweitbasis {} abgebrochen nach mehr als {} Ticks ohne Fortschritt (Geduld nach Entfernung) -- Platz gesperrt, BuildingGroup neu", j, geduld(x0, y0)));
                return;
            }
        }
        if let Some(i) = haengt {
            let q = z.plaetze[i];
            for j in 0..z.anzahlPlaetze as usize {
                if z.plaetze[j].zustand == P_FAHRT || z.plaetze[j].zustand == P_BAUT { z.plaetze[j].zustand = if j == i { P_GESPERRT } else { P_FREI }; }
            }
            geteiltAufloesen(z, None);
            let g = z.bau; welt.Destroy(g); z.bauAn = 0;
            // Missionsmodus: mit der Gruppe sind auch ihre Roehrenauftraege weg -- offen gefuehrte Roehren freigeben, sonst
            // wartete anschluss fuer immer auf sie (cm03: 6 Kacheln 130 000 Ticks, die Fahrzeugfabrik blieb ohne Personal).
            // Im Mehrspieler-Modus (noch) nicht, damit er gleich bleibt.
            if super::super::modus::vh(z).roehrenPflege {
                for i in 0..z.anzahlRoehren.max(0) as usize { if z.roehren[i].zustand == 1 { z.roehren[i].zustand = 2; } }
            }
            melde(welt, z, "diagnose", q.typ as i32, q.x0 as i32, q.y0 as i32,
                  &format!("Bauauftrag abgebrochen nach {} Ticks ohne Fortschritt -- Platz gesperrt, BuildingGroup neu", t - q.seit));
            return;
        }
    }
    // Bausaetze, die ConVecs schon tragen (Startausruestung), sofort aufzeichnen
    // (Kommandozentrale zuerst: an ihr haengen die Anschlussplaetze aller anderen)
    for j in 0..128i32 {
        let k = if j == 0 { mapCommandCenter } else if j == mapCommandCenter { 0 } else { j };
        if k <= 0 { continue; }
        while getragen[k as usize] > geplant(welt, z, k) + geteiltOffen(z, k) {
            // Stufe Halten (Aussenposten): ohne Bebauungsplan und Bezirke, wie seine Bauliste (zweitbasis::postenBei)
            let halten = stufenAktiv(z).bau == Stufe::Halten;
            if halten { super::super::planung::ohnePlan(true); }
            let ok = bauAufzeichnen(welt, z, k, "Bausatz liegt schon auf einem ConVec");
            if halten { super::super::planung::ohnePlan(false); }
            if !ok { getragen[k as usize] = 0; break; }
            offen += 1;
        }
    }
    // Neues Gebaeude erst, wenn weniger als PAR bauGleichzeitig offen sind (Standard 1: erst wenn nichts mehr offen ist),
    // ein ConVec dafuer frei ist und eine Strukturfabrik in der Gruppe arbeitet. Gemessen 2026-11-19 mit 2: die
    // BuildingGroup baut die Liste trotzdem nacheinander ab, der zweite Bau wartete 6000-9000 Ticks und band sein Erz;
    // Sparring 2/9 statt 4/9 -- der Engpass sind die Arbeiter, nicht die Zahl der Auftraege
    // Stufe Halten (Aussenposten): Neues nur aus der Bauliste ihrer Art
    if stufenAktiv(z).bau == Stufe::Halten {
        if istZweit(z) { super::super::zweitbasis::zweitBau(welt, z, l); } else { super::super::zweitbasis::postenBau(welt, z, l); }
        return;
    }
    let gleichzeitig = 1;   // bauGleichzeitig fest
    if offen >= gleichzeitig || l.sf == 0 || !inGruppe(welt, z.bau, l.sf) { return; }
    if offen > 0 && offen >= welt.PlayerVehicleEnum(p).into_iter().filter(|&u| welt.GetType(u) == mapConVec && welt.IsLive(u)).count() as i32 { return; }
    // Erz der schon offenen Bauten (noch nicht bezahlt) zaehlt mit
    let mut offenErz = 0;
    for i in 0..z.anzahlPlaetze as usize {
        let q = z.plaetze[i];
        if q.zustand == P_FAHRT || q.zustand == P_BAUT { offenErz += welt.GetOreCost(q.typ as i32, p); }
    }
    let w = bauWahl(welt, z, l);
    if w.typ != mapNone && w.typ != mapCommandCenter && istGeparkt(welt, z, l.sf) {
        // Nur wecken, wenn der Bau auch mit den Arbeitern geht, die die Fabrik selbst wieder braucht -- sonst pendelt sie.
        // Wake only if the build still works once the factory takes its own workers back.
        let sfArb = welt.GetWorkersRequired(mapStructureFactory, p);
        let bauArb = welt.GetWorkersRequired(w.typ, p);
        if l.arbFrei - sfArb >= bauArb || standardVolk(welt, l) {
            leerlaufWecken(welt, z, l.sf, &w.warum); // Leerlauf vorbei: erst einschalten, naechster Schritt baut
            return;
        }
        // Arbeiter-Wunsch: Fabrik + Bau zusammen; die Rangliste legt dafuer Unwichtigeres still
        let r = rang(welt, z, l, w.typ) + if w.bereich == B_ZIEL { 10 } else { 0 };
        super::super::anmeldung::arbeiterWuenschen(welt, z, sfArb + bauArb, r);
        if selten(welt, z, 24, 3000) {
            let wn = name(welt, w.typ);
            melde(welt, z, "warte", w.typ, z.bx, z.by, &format!("Strukturfabrik bleibt still: {} braucht Arbeiter, die die Fabrik selbst bindet", wn));
        }
        return;
    }
    if w.typ == mapNone || w.typ == mapCommandCenter {
        if !w.warum.is_empty() && selten(welt, z, 0, 1500) { melde(welt, z, "warte", mapNone, z.bx, z.by, &format!("{}", w.warum)); }
        return;
    }
    // Bedarfe je Basis (op2-ki#21, Modus A): ein spielerweiter Bau kommt an die Basis mit dem hoechsten Zweck Platz -- ist das
    // eine andere, bekommt sie ihn als Auftrag (ihre Bauwahl, zweitbasis::basisWahl); die Startbasis wartet, solange er gilt
    if basisNr(z) == 0 && !super::super::basiswahl::modusB(z) && super::super::basiswahl::spielerweit(w.typ) {
        // derselbe Bau ist an einer anderen Basis schon aufgezeichnet (ihr Auftrag): erst wenn er steht, wieder waehlen
        if super::super::hilfen::offenAndere(z, w.typ) > 0 { return; }
        let t = welt.Tick();
        if let Some(k) = super::super::basiswahl::ortFuerKolonie(z, t) {
            let b = &mut z.basen[k];
            if b.auftragTyp == 0 || t - b.auftragSeit > super::super::basiswahl::AUFTRAG_GILT {
                b.auftragTyp = w.typ; b.auftragSeit = t;
                let (bx, by) = (b.bx, b.by);
                melde(welt, z, "bau", w.typ, bx, by, &format!("Auftrag an Basis {} (hoechster Zweck Platz): {}", k, w.warum));
            }
            if z.basen[k].auftragTyp == w.typ { return; }
        }
    }
    // Notfaelle kommen ohne Kostenpruefung aus bauWahl -- hier nachholen (nicht leistbar = warten)
    let kosten = welt.GetOreCost(w.typ, p);
    let kostenSelten = welt.GetRareOreCost(w.typ, p);
    if offen > 0 && kosten + offenErz > l.erz { return; }   // zweiter Bau nur, wenn das Erz fuer alle offenen reicht
    if kosten > l.erz || kostenSelten > l.selten {
        if selten(welt, z, 0, 1500) {
            melde(welt, z, "warte", w.typ, z.bx, z.by, &format!("Erz {}/{}, Seltenerz {}/{} ({})", l.erz, kosten, l.selten, kostenSelten, w.warum));
        }
        return;
    }
    if bauAufzeichnen(welt, z, w.typ, &w.warum) {
        z.letzterBau = welt.Tick();
        daten::bau(welt, z, l, w.typ, w.bereich);   // Datensammler, nur beobachten
    } else if basisNr(z) == 0 && super::super::basiswahl::spielerweit(w.typ) && !(vorratAktiv(z) && !bausatzMoeglich(welt, z, w.typ)) {
        // kein Bauplatz daheim fuer einen Kolonie-Bau: Stau fuer den Gruendungsplaner (Anlass Platzmangel, op2-ki#23; nur gemerkt)
        super::super::gruendung::platzMangel(welt, z, w.typ);
    }
}

// ---------------------------------------------------------------------------------------------------
// Roehren / tubes: der Earthworker arbeitet die Auftragsliste ab

/// C++: bool roehreFertig(const Zustand& z, const Roehre& r)  (op2_ki.hpp:2999)
pub fn roehreFertig(welt: &mut dyn Welt, z: &Zustand, r: &Roehre) -> bool {
    for y in r.y1 as i32..=r.y2 as i32 {
        for x in r.x1 as i32..=r.x2 as i32 {
            let c = zelle(welt, z, x, y);
            if !zelleRoehre(welt, c) { return false; }
        }
    }
    true
}

