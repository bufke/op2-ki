#!/usr/bin/env python3
"""basiswelt_erzeugen.py: erzeugt kern/src/cpp/basiswelt.rs aus dem Trait `Welt` (kern/src/cpp/welt.rs).

Die BasisWelt (Schritt 6.2, DOKU/basis-instanz.md) reicht jede Methode an die echte Welt weiter; nur die Aufzaehler der
eigenen Einheiten (PlayerBuildingEnum, PlayerVehicleEnum, PlayerUnitEnum) laufen durch die Sicht der Basis. Nach jeder
Aenderung am Trait neu erzeugen:  python3 werkzeug/basiswelt_erzeugen.py   (aus dem Repo-Wurzelordner)."""
import re
from pathlib import Path

WURZEL = Path(__file__).resolve().parent.parent
QUELLE = WURZEL / "kern/src/cpp/welt.rs"
ZIEL = WURZEL / "kern/src/cpp/basiswelt.rs"
GEFILTERT = {"PlayerBuildingEnum", "PlayerVehicleEnum", "PlayerUnitEnum"}


def teile(params: str) -> list[str]:
    """Parameterliste an den Kommas der obersten Ebene trennen."""
    out, tiefe, cur = [], 0, ""
    for ch in params:
        if ch in "<([": tiefe += 1
        elif ch in ">)]": tiefe -= 1
        if ch == "," and tiefe == 0:
            out.append(cur.strip()); cur = ""
        else:
            cur += ch
    if cur.strip(): out.append(cur.strip())
    return out


s = QUELLE.read_text()
a = s.index("pub trait Welt {")
e = s.index("\n}\n", a)
koerper = s[a:e]
methoden = []
for zeile in koerper.split("\n"):
    m = re.match(r"\s*fn (\w+)\((.*?)\)(\s*->\s*[^{;]+)?\s*(;|\{.*\})\s*$", zeile)
    if not m: continue
    name, params, rueck = m.group(1), m.group(2), (m.group(3) or "").strip()
    ps = teile(params)
    selbst, rest = ps[0], ps[1:]
    namen = [p.split(":")[0].strip().lstrip("_") for p in rest]
    sig = ", ".join([selbst] + [p.split(":", 1)[0].strip().lstrip("_") + ": " + p.split(":", 1)[1].strip() for p in rest])
    aufruf = f"self.innen.{name}({', '.join(namen)})"
    if name in GEFILTERT:
        p = namen[0]
        rumpf = f"{{ let v = {aufruf}; self.sicht({p}, v) }}"
    else:
        rumpf = f"{{ {aufruf} }}"
    methoden.append(f"    fn {name}({sig}){(' ' + rueck) if rueck else ''} {rumpf}")
anzahl = len(re.findall(r"^\s*fn \w+\(", koerper, re.M))
assert len(methoden) == anzahl, (len(methoden), anzahl)

ZIEL.write_text(f'''//! ERZEUGT von werkzeug/basiswelt_erzeugen.py aus dem Trait `Welt` -- nicht von Hand aendern.
//!
//! BasisWelt (Basen als Instanzen, Schritt 6.2, DOKU/basis-instanz.md): die Welt aus Sicht einer Basis. Jede Methode
//! geht an die echte Welt; nur die Aufzaehler der eigenen Einheiten ({", ".join(sorted(GEFILTERT))}) laufen
//! durch die Sicht. Lager, Arbeiter, Forschung, Karte und raeumliche Aufzaehler bleiben spielerweit.
#![allow(non_snake_case)]
use super::*;

/// Welche Einheiten eine Basis sieht
#[derive(Clone, Copy, Debug)]
pub enum Sicht {{
    /// alle (Schritt 6.2: so wie bisher)
    Alles,
    /// nur die Einheiten der Basis k nach der Zuordnung (zweitbasis::Zuordnung); andere Spieler unveraendert.
    /// Schritt 6.3: vorhanden, noch nicht eingeschaltet -- die Bereiche der Startbasis fuehren die Erzrouten, Reparatur und
    /// Bauplaetze der Zweitbasen noch mit; scharf erst, wenn jede Basis ihre Bereiche selbst laeuft (6.4).
    Basis(usize, super::zweitbasis::Zuordnung),
}}

pub struct BasisWelt<'a> {{
    pub innen: &'a mut dyn Welt,
    pub art: Sicht,
}}

impl<'a> BasisWelt<'a> {{
    pub fn neu(innen: &'a mut dyn Welt, art: Sicht) -> Self {{ BasisWelt {{ innen, art }} }}
    /// Einheiten des Spielers `p`, die die Basis sieht
    fn sicht(&self, p: i32, v: Vec<Id>) -> Vec<Id> {{
        match self.art {{
            Sicht::Alles => v,
            Sicht::Basis(k, a) => if p != a.spieler {{ v }} else {{ v.into_iter().filter(|&u| a.basisVon(&*self.innen, u) == k).collect() }},
        }}
    }}
}}

/// Wie zustand::fuerJedeBasis; dazu sieht jede Basis die Welt durch ihre BasisWelt
pub fn fuerJedeBasisIn(welt: &mut dyn Welt, z: &mut Zustand, mut f: impl FnMut(&mut dyn Welt, &mut Zustand, usize)) {{
    fuerJedeBasis(z, |z, k| {{
        let mut bw = BasisWelt::neu(&mut *welt, Sicht::Alles);
        f(&mut bw, z, k);
    }});
}}

impl<'a> Welt for BasisWelt<'a> {{
{chr(10).join(methoden)}
}}
''')
print(f"{ZIEL.relative_to(WURZEL)}: {len(methoden)} Methoden, gefiltert: {', '.join(sorted(GEFILTERT))}")
