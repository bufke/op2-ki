//! ERZEUGT von werkzeug/basiswelt_erzeugen.py aus dem Trait `Welt` -- nicht von Hand aendern.
//!
//! BasisWelt (Basen als Instanzen, Schritt 6.2, DOKU/basis-instanz.md): die Welt aus Sicht einer Basis. Jede Methode
//! geht an die echte Welt; nur die Aufzaehler der eigenen Einheiten (PlayerBuildingEnum, PlayerUnitEnum, PlayerVehicleEnum) laufen
//! durch die Sicht. Lager, Arbeiter, Forschung, Karte und raeumliche Aufzaehler bleiben spielerweit.
#![allow(non_snake_case)]
use super::*;

/// Welche Einheiten eine Basis sieht
#[derive(Clone, Copy, Debug)]
pub enum Sicht {
    /// alle (nur eine Basis, oder `ohneSicht`)
    Alles,
    /// nur die Einheiten der Basis k nach der Zuordnung (zweitbasis::Zuordnung, `basisVon`); andere Spieler unveraendert.
    /// Schritt 6.3/6.4: eingeschaltet, sobald der Spieler mehr als eine Basis hat -- jede Basis fuehrt ihre Bereiche selbst.
    Basis(usize, super::zweitbasis::Zuordnung),
}

pub struct BasisWelt<'a> {
    pub innen: &'a mut dyn Welt,
    pub art: Sicht,
}

impl<'a> BasisWelt<'a> {
    pub fn neu(innen: &'a mut dyn Welt, art: Sicht) -> Self { BasisWelt { innen, art } }
    /// Einheiten des Spielers `p`, die die Basis sieht
    fn sicht(&self, p: i32, v: Vec<Id>) -> Vec<Id> {
        if OHNE_SICHT.with(|o| o.get()) { return v; }
        match self.art {
            Sicht::Alles => v,
            Sicht::Basis(k, a) => if p != a.spieler { v } else { v.into_iter().filter(|&u| a.basisVon(&*self.innen, u) == k).collect() },
        }
    }
}

thread_local! { static OHNE_SICHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub fn zuruecksetzen_sicht() { OHNE_SICHT.with(|o| o.set(false)); }

/// `f` sieht alle Einheiten des Spielers, auch in einer BasisWelt: fuer das, was ueber die Basen hinweg gilt (Hindernisse
/// beim Bauplatz, Mauern an den Zugaengen aller Basen, Spinnen je Basis verteilen)
pub fn ohneSicht<R>(f: impl FnOnce() -> R) -> R {
    let vorher = OHNE_SICHT.with(|o| o.replace(true));
    let r = f();
    OHNE_SICHT.with(|o| o.set(vorher));
    r
}

/// Wie zustand::fuerJedeBasis; dazu sieht jede Basis die Welt durch ihre BasisWelt: mit nur einer Basis alles, sonst ihre
/// Einheiten nach der Zuordnung (Momentaufnahme vor der Schleife)
pub fn fuerJedeBasisIn(welt: &mut dyn Welt, z: &mut Zustand, mut f: impl FnMut(&mut dyn Welt, &mut Zustand, usize)) {
    let zuordnung = if anzahlBasen(z) > 1 { Some(super::zweitbasis::Zuordnung::von(z).mitLkw(&*welt, z)) } else { None };
    fuerJedeBasis(z, |z, k| {
        let art = match zuordnung { Some(a) => Sicht::Basis(k, a), None => Sicht::Alles };
        let mut bw = BasisWelt::neu(&mut *welt, art);
        f(&mut bw, z, k);
    });
}

impl<'a> Welt for BasisWelt<'a> {
    fn Tick(&self) -> i32 { self.innen.Tick() }
    fn NoPlayers(&self) -> i32 { self.innen.NoPlayers() }
    fn LocalPlayer(&self) -> i32 { self.innen.LocalPlayer() }
    fn GetRand(&mut self, range: i32) -> i32 { self.innen.GetRand(range) }
    fn FreeMoraleLevel(&mut self, p: i32) { self.innen.FreeMoraleLevel(p) }
    fn MoralStabil(&self) -> bool { self.innen.MoralStabil() }
    fn Schwierigkeit(&self, p: i32) -> i32 { self.innen.Schwierigkeit(p) }
    fn GetCellType(&self, l: Loc) -> i32 { self.innen.GetCellType(l) }
    fn CreateUnit(&mut self, typ: i32, l: Loc, spieler: i32, cargo: i32, rotation: i32) -> Id { self.innen.CreateUnit(typ, l, spieler, cargo, rotation) }
    fn CreateBeacon(&mut self, typ: i32, x: i32, y: i32, ore_type: i32, bar: i32, variant: i32) -> Id { self.innen.CreateBeacon(typ, x, y, ore_type, bar, variant) }
    fn hoechsteEinheit(&self) -> i32 { self.innen.hoechsteEinheit() }
    fn IsLive(&self, u: Id) -> bool { self.innen.IsLive(u) }
    fn GetType(&self, u: Id) -> i32 { self.innen.GetType(u) }
    fn OwnerID(&self, u: Id) -> i32 { self.innen.OwnerID(u) }
    fn IsVehicle(&self, u: Id) -> bool { self.innen.IsVehicle(u) }
    fn IsBuilding(&self, u: Id) -> bool { self.innen.IsBuilding(u) }
    fn IsBusy(&self, u: Id) -> bool { self.innen.IsBusy(u) }
    fn isEMPed(&self, u: Id) -> bool { self.innen.isEMPed(u) }
    fn zeitEMP(&self, u: Id) -> i32 { self.innen.zeitEMP(u) }
    fn zeitSchaum(&self, u: Id) -> i32 { self.innen.zeitSchaum(u) }
    fn Location(&self, u: Id) -> Loc { self.innen.Location(u) }
    fn GetDamage(&self, u: Id) -> i32 { self.innen.GetDamage(u) }
    fn GetWeapon(&self, u: Id) -> i32 { self.innen.GetWeapon(u) }
    fn GetCargo(&self, u: Id) -> i32 { self.innen.GetCargo(u) }
    fn GetConVecCargoTurret(&self, u: Id) -> i32 { self.innen.GetConVecCargoTurret(u) }
    fn GetCurAction(&self, u: Id) -> i32 { self.innen.GetCurAction(u) }
    fn GetLastCommand(&self, u: Id) -> i32 { self.innen.GetLastCommand(u) }
    fn HasPower(&self, u: Id) -> bool { self.innen.HasPower(u) }
    fn HasWorkers(&self, u: Id) -> bool { self.innen.HasWorkers(u) }
    fn HasScientists(&self, u: Id) -> bool { self.innen.HasScientists(u) }
    fn GetLabCurrentTopic(&self, u: Id) -> i32 { self.innen.GetLabCurrentTopic(u) }
    fn GetLabScientistCount(&self, u: Id) -> i32 { self.innen.GetLabScientistCount(u) }
    fn GetFactoryCargo(&self, u: Id, bay: i32) -> i32 { self.innen.GetFactoryCargo(u, bay) }
    fn GetFactoryCargoWeapon(&self, u: Id, bay: i32) -> i32 { self.innen.GetFactoryCargoWeapon(u, bay) }
    fn GetDockLocation(&self, u: Id) -> Loc { self.innen.GetDockLocation(u) }
    fn GetCargoAmount(&self, u: Id) -> i32 { self.innen.GetCargoAmount(u) }
    fn GetCargoType(&self, u: Id) -> i32 { self.innen.GetCargoType(u) }
    fn GetNumTruckLoadsSoFar(&self, u: Id) -> i32 { self.innen.GetNumTruckLoadsSoFar(u) }
    fn GetBarYield(&self, u: Id) -> i32 { self.innen.GetBarYield(u) }
    fn GetOreType(&self, u: Id) -> i32 { self.innen.GetOreType(u) }
    fn GetSurveyedBy(&self, u: Id) -> i32 { self.innen.GetSurveyedBy(u) }
    fn GetWorkersInTraining(&self, u: Id) -> i32 { self.innen.GetWorkersInTraining(u) }
    fn GetLaunchPadCargo(&self, u: Id) -> i32 { self.innen.GetLaunchPadCargo(u) }
    fn SetLabScientistCount(&mut self, u: Id, n: i32) { self.innen.SetLabScientistCount(u, n) }
    fn SetLaunchPadCargo(&mut self, u: Id, typ: i32) { self.innen.SetLaunchPadCargo(u, typ) }
    fn SetFactoryCargo(&mut self, u: Id, bay: i32, typ: i32, cargo: i32) { self.innen.SetFactoryCargo(u, bay, typ, cargo) }
    fn DoMove(&mut self, u: Id, l: Loc) { self.innen.DoMove(u, l) }
    fn DoAttack(&mut self, u: Id, ziel: Id) { self.innen.DoAttack(u, ziel) }
    fn DoBuild(&mut self, u: Id, typ: i32, l: Loc) { self.innen.DoBuild(u, typ, l) }
    fn DoDeployMiner(&mut self, u: Id, l: Loc) { self.innen.DoDeployMiner(u, l) }
    fn DoDock(&mut self, u: Id, l: Loc) { self.innen.DoDock(u, l) }
    fn DoBuildWall(&mut self, u: Id, typ: i32, r: Rect) { self.innen.DoBuildWall(u, typ, r) }
    fn DoProduce(&mut self, u: Id, typ: i32, cargo: i32) { self.innen.DoProduce(u, typ, cargo) }
    fn DoTransferCargo(&mut self, u: Id, bay: i32) { self.innen.DoTransferCargo(u, bay) }
    fn DoResearch(&mut self, u: Id, tech_index: i32, n: i32) { self.innen.DoResearch(u, tech_index, n) }
    fn DoTrainScientists(&mut self, u: Id, n: i32) { self.innen.DoTrainScientists(u, n) }
    fn DoRepair(&mut self, u: Id, ziel: Id) { self.innen.DoRepair(u, ziel) }
    fn DoReprogram(&mut self, u: Id, ziel: Id) { self.innen.DoReprogram(u, ziel) }
    fn DoIdle(&mut self, u: Id) { self.innen.DoIdle(u) }
    fn DoUnIdle(&mut self, u: Id) { self.innen.DoUnIdle(u) }
    fn DoStop(&mut self, u: Id) { self.innen.DoStop(u) }
    fn DoLaunch(&mut self, u: Id, px: i32, py: i32, force: bool) { self.innen.DoLaunch(u, px, py, force) }
    fn DoSelfDestruct(&mut self, u: Id) { self.innen.DoSelfDestruct(u) }
    fn DoPoof(&mut self, u: Id) { self.innen.DoPoof(u) }
    fn PlayerBuildingEnum(&self, p: i32, typ: i32) -> Vec<Id> { let v = self.innen.PlayerBuildingEnum(p, typ); self.sicht(p, v) }
    fn PlayerVehicleEnum(&self, p: i32) -> Vec<Id> { let v = self.innen.PlayerVehicleEnum(p); self.sicht(p, v) }
    fn PlayerUnitEnum(&self, p: i32) -> Vec<Id> { let v = self.innen.PlayerUnitEnum(p); self.sicht(p, v) }
    fn InRectEnumerator(&self, r: Rect) -> Vec<Id> { self.innen.InRectEnumerator(r) }
    fn InRangeEnumerator(&self, l: Loc, r: i32) -> Vec<Id> { self.innen.InRangeEnumerator(l, r) }
    fn LocationEnumerator(&self, l: Loc) -> Vec<Id> { self.innen.LocationEnumerator(l) }
    fn GroupEnumerator(&self, g: Gruppe) -> Vec<Id> { self.innen.GroupEnumerator(g) }
    fn GetHitPoints(&self, typ: i32, p: i32) -> i32 { self.innen.GetHitPoints(typ, p) }
    fn GetArmor(&self, typ: i32, p: i32) -> i32 { self.innen.GetArmor(typ, p) }
    fn GetOreCost(&self, typ: i32, p: i32) -> i32 { self.innen.GetOreCost(typ, p) }
    fn GetRareOreCost(&self, typ: i32, p: i32) -> i32 { self.innen.GetRareOreCost(typ, p) }
    fn GetWorkersRequired(&self, typ: i32, p: i32) -> i32 { self.innen.GetWorkersRequired(typ, p) }
    fn GetScientistsRequired(&self, typ: i32, p: i32) -> i32 { self.innen.GetScientistsRequired(typ, p) }
    fn GetPowerRequired(&self, typ: i32, p: i32) -> i32 { self.innen.GetPowerRequired(typ, p) }
    fn GetWeaponRange(&self, typ: i32, p: i32) -> i32 { self.innen.GetWeaponRange(typ, p) }
    fn GetProductionCapacity(&self, typ: i32, p: i32) -> i32 { self.innen.GetProductionCapacity(typ, p) }
    fn GetReloadTime(&self, typ: i32, p: i32) -> i32 { self.innen.GetReloadTime(typ, p) }
    fn GetPenetrationDamage(&self, typ: i32, p: i32) -> i32 { self.innen.GetPenetrationDamage(typ, p) }
    fn GetConcussionDamage(&self, typ: i32, p: i32) -> i32 { self.innen.GetConcussionDamage(typ, p) }
    fn GetBuildTime(&self, typ: i32, p: i32) -> i32 { self.innen.GetBuildTime(typ, p) }
    fn GetTechCount(&self) -> i32 { self.innen.GetTechCount() }
    fn GetTechInfo(&self, i: i32) -> TechInfo { self.innen.GetTechInfo(i) }
    fn GetPlayerHasTech(&self, i: i32, p: i32) -> bool { self.innen.GetPlayerHasTech(i, p) }
    fn IsEden(&self, p: i32) -> bool { self.innen.IsEden(p) }
    fn Ore(&self, p: i32) -> i32 { self.innen.Ore(p) }
    fn RareOre(&self, p: i32) -> i32 { self.innen.RareOre(p) }
    fn FoodStored(&self, p: i32) -> i32 { self.innen.FoodStored(p) }
    fn Workers(&self, p: i32) -> i32 { self.innen.Workers(p) }
    fn Scientists(&self, p: i32) -> i32 { self.innen.Scientists(p) }
    fn Kids(&self, p: i32) -> i32 { self.innen.Kids(p) }
    fn MoraleLevel(&self, p: i32) -> i32 { self.innen.MoraleLevel(p) }
    fn MoraleRoh(&self, p: i32) -> i32 { self.innen.MoraleRoh(p) }
    fn HasTechnology(&self, p: i32, tech_id: i32) -> bool { self.innen.HasTechnology(p, tech_id) }
    fn SetOre(&mut self, p: i32, n: i32) { self.innen.SetOre(p, n) }
    fn SetRareOre(&mut self, p: i32, n: i32) { self.innen.SetRareOre(p, n) }
    fn CenterViewOn(&mut self, p: i32, x: i32, y: i32) { self.innen.CenterViewOn(p, x, y) }
    fn IsAlliedTo(&self, p: i32, q: i32) -> bool { self.innen.IsAlliedTo(p, q) }
    fn GetMaxOre(&self, p: i32) -> i32 { self.innen.GetMaxOre(p) }
    fn GetMaxRareOre(&self, p: i32) -> i32 { self.innen.GetMaxRareOre(p) }
    fn GetNumAvailableWorkers(&self, p: i32) -> i32 { self.innen.GetNumAvailableWorkers(p) }
    fn GetNumAvailableScientists(&self, p: i32) -> i32 { self.innen.GetNumAvailableScientists(p) }
    fn GetAmountPowerGenerated(&self, p: i32) -> i32 { self.innen.GetAmountPowerGenerated(p) }
    fn GetAmountPowerConsumed(&self, p: i32) -> i32 { self.innen.GetAmountPowerConsumed(p) }
    fn GetAmountPowerAvailable(&self, p: i32) -> i32 { self.innen.GetAmountPowerAvailable(p) }
    fn GetNumIdleBuildings(&self, p: i32) -> i32 { self.innen.GetNumIdleBuildings(p) }
    fn GetNumActiveBuildings(&self, p: i32) -> i32 { self.innen.GetNumActiveBuildings(p) }
    fn GetNumUnpoweredStructures(&self, p: i32) -> i32 { self.innen.GetNumUnpoweredStructures(p) }
    fn GetNumWorkersRequired(&self, p: i32) -> i32 { self.innen.GetNumWorkersRequired(p) }
    fn GetNumScientistsRequired(&self, p: i32) -> i32 { self.innen.GetNumScientistsRequired(p) }
    fn GetNumScientistsAssignedToResearch(&self, p: i32) -> i32 { self.innen.GetNumScientistsAssignedToResearch(p) }
    fn GetNetFoodProduction(&self, p: i32) -> i32 { self.innen.GetNetFoodProduction(p) }
    fn GetTotalResidenceCapacity(&self, p: i32) -> i32 { self.innen.GetTotalResidenceCapacity(p) }
    fn GetTotalMedCenterCapacity(&self, p: i32) -> i32 { self.innen.GetTotalMedCenterCapacity(p) }
    fn GetTotalRecreationFacilityCapacity(&self, p: i32) -> i32 { self.innen.GetTotalRecreationFacilityCapacity(p) }
    fn GetTotalForumCapacity(&self, p: i32) -> i32 { self.innen.GetTotalForumCapacity(p) }
    fn GetSatelliteCount(&self, p: i32, typ: i32) -> i32 { self.innen.GetSatelliteCount(p, typ) }
    fn RecalculateValues(&mut self, p: i32) { self.innen.RecalculateValues(p) }
    fn CreateFightGroup(&mut self, p: i32) -> Gruppe { self.innen.CreateFightGroup(p) }
    fn CreateBuildingGroup(&mut self, p: i32) -> Gruppe { self.innen.CreateBuildingGroup(p) }
    fn CreateMiningGroup(&mut self, p: i32) -> Gruppe { self.innen.CreateMiningGroup(p) }
    fn Destroy(&mut self, g: Gruppe) { self.innen.Destroy(g) }
    fn TakeUnit(&mut self, g: Gruppe, u: Id) { self.innen.TakeUnit(g, u) }
    fn RemoveUnit(&mut self, g: Gruppe, u: Id) { self.innen.RemoveUnit(g, u) }
    fn TakeAllUnits(&mut self, g: Gruppe, quelle: Gruppe) { self.innen.TakeAllUnits(g, quelle) }
    fn TotalUnitCount(&self, g: Gruppe) -> i32 { self.innen.TotalUnitCount(g) }
    fn SetRect(&mut self, g: Gruppe, r: Rect) { self.innen.SetRect(g, r) }
    fn DoGuardRect(&mut self, g: Gruppe) { self.innen.DoGuardRect(g) }
    fn AddGuardedRect(&mut self, g: Gruppe, r: Rect) { self.innen.AddGuardedRect(g, r) }
    fn SetTargCount(&mut self, g: Gruppe, typ: i32, waffe: i32, n: i32) { self.innen.SetTargCount(g, typ, waffe, n) }
    fn ClearTargCount(&mut self, g: Gruppe) { self.innen.ClearTargCount(g) }
    fn RecordBuilding(&mut self, g: Gruppe, l: Loc, typ: i32, waffe: i32) { self.innen.RecordBuilding(g, l, typ, waffe) }
    fn RecordTube(&mut self, g: Gruppe, l: Loc) { self.innen.RecordTube(g, l) }
    fn RecordWall(&mut self, g: Gruppe, l: Loc, typ: i32) { self.innen.RecordWall(g, l, typ) }
    fn RecordVehReinforceGroup(&mut self, g: Gruppe, ziel: Gruppe, prio: i32) { self.innen.RecordVehReinforceGroup(g, ziel, prio) }
    fn Setup(&mut self, g: Gruppe, mine: Loc, schmelze: Loc, r: Rect) { self.innen.Setup(g, mine, schmelze, r) }
    fn kiRaw(&mut self, zeile: &str) { self.innen.kiRaw(zeile) }
    fn logZeile(&mut self, zeile: &str) { self.innen.logZeile(zeile) }
    fn dateiLesen(&self, name: &str) -> Option<String> { self.innen.dateiLesen(name) }
    fn dateiSchreiben(&mut self, name: &str, text: &str) { self.innen.dateiSchreiben(name, text) }
}
