//! River ice jams, debris flows and avalanches in the season loop (roadmap item 22,
//! `docs/modules/hazards.md`): the triggers of the simulation (`upstream_sim::hazards`, stepped
//! by `Game`) damage the supply works of a unit with a drawn chance, which the protection works
//! of the player lower; the repair goes to the budget, the player's projects of the unit lose
//! condition. The record of the triggers per unit warns about a site.

use std::collections::BTreeMap;
use std::path::Path;

use upstream_sim::hazards::{HazardKind, HazardParams};

use super::{Action, Campaign};
use crate::game::SeasonReport;

/// Damage rules (`[damage]` of `regions/common/hazards.toml`).
#[derive(Clone, Debug, PartialEq)]
pub struct DamageRules {
    pub hit_probability: BTreeMap<String, f64>,
    pub repair_meur: BTreeMap<String, f64>,
    pub condition_loss: f64,
    pub protection_cut: f64,
}

/// A damaging hazard of the campaign.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HazardHit {
    pub year: i32,
    pub month: u32,
    pub unit: usize,
    pub kind: HazardKind,
    pub magnitude: f64,
    pub repair_meur: f64,
}

/// Hazards of a campaign.
#[derive(Clone, Debug)]
pub struct HazardGame {
    pub rules: DamageRules,
    /// Triggers per unit since the start: ice jams, debris flows, avalanches.
    pub triggers: Vec<[u32; 3]>,
    /// Units with finished protection works.
    pub protected: Vec<bool>,
    pub hits: Vec<HazardHit>,
    /// Seasons played (for the trigger rates).
    pub seasons: u32,
    /// Every trigger on the player's units, and per season (its first day) the ice-cover days
    /// and the thickest ice of every unit (the record of the campaign for the charts and the
    /// validation).
    pub events: Vec<(crate::calendar::Date, upstream_sim::hazards::HazardEvent)>,
    pub ice: Vec<(crate::calendar::Date, Vec<u32>, Vec<f64>)>,
}

impl HazardGame {
    /// Reads `regions/common/hazards.toml`; `None` without it.
    pub fn load(regions_dir: &Path, units: usize) -> Result<Option<(HazardParams, Self)>, String> {
        let path = regions_dir.join("common/hazards.toml");
        if !path.exists() {
            return Ok(None);
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let params = HazardParams::from_toml(&text)?;
        let doc: toml::Value = toml::from_str(&text).map_err(|e| format!("hazards.toml: {e}"))?;
        let d = doc.get("damage").ok_or("hazards.toml: no [damage]")?;
        let table = |k: &str| -> Result<BTreeMap<String, f64>, String> {
            d.get(k)
                .and_then(|v| v.as_table())
                .ok_or(format!("hazards.toml: damage.{k}"))?
                .iter()
                .map(|(n, v)| {
                    v.as_float()
                        .or(v.as_integer().map(|i| i as f64))
                        .map(|x| (n.clone(), x))
                        .ok_or(format!("hazards.toml: damage.{k}.{n}"))
                })
                .collect()
        };
        let num = |k: &str| -> Result<f64, String> {
            d.get(k)
                .and_then(|v| v.as_float())
                .ok_or(format!("hazards.toml: damage.{k}"))
        };
        let rules = DamageRules {
            hit_probability: table("hit_probability")?,
            repair_meur: table("repair_meur")?,
            condition_loss: num("condition_loss")?,
            protection_cut: num("protection_cut")?,
        };
        Ok(Some((
            params,
            Self {
                rules,
                triggers: vec![[0; 3]; units],
                protected: vec![false; units],
                hits: Vec::new(),
                seasons: 0,
                events: Vec::new(),
                ice: Vec::new(),
            },
        )))
    }

    /// Triggers of a unit per decade of the seasons played: ice jams, debris flows, avalanches.
    pub fn per_decade(&self, unit: usize) -> [f64; 3] {
        let years = (f64::from(self.seasons) / 4.0).max(0.25);
        self.triggers
            .get(unit)
            .map_or([0.0; 3], |t| t.map(|n| 10.0 * f64::from(n) / years))
    }
}

fn kind_index(k: HazardKind) -> usize {
    match k {
        HazardKind::IceJam => 0,
        HazardKind::DebrisFlow => 1,
        HazardKind::Avalanche => 2,
    }
}

/// Uniform number in [0, 1) from the campaign seed, the day, the unit and the kind (the draw does
/// not move the society's generator).
fn draw(seed: u64, year: i32, month: u32, day: u32, unit: usize, kind: usize) -> f64 {
    let mut s = seed
        ^ (year as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (u64::from(month) * 31 + u64::from(day)).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ (unit as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ (kind as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    upstream_game::rng::next_f64(&mut s)
}

impl Campaign {
    /// Marks the units whose protection works are finished.
    pub(super) fn sync_protection(&mut self) {
        let done: Vec<usize> = self
            .state
            .projects
            .iter()
            .filter(|p| p.phase == upstream_game::state::ProjectPhase::Operating)
            .filter_map(|p| match self.meta.get(&p.uid).map(|m| &m.action) {
                Some(Action::HazardProtection { unit }) => Some(*unit),
                _ => None,
            })
            .collect();
        if let Some(h) = self.hazards.as_mut() {
            for u in done {
                if let Some(p) = h.protected.get_mut(u) {
                    *p = true;
                }
            }
        }
    }

    /// The damage of the season's hazard triggers on the player's units with public supply
    /// works: drawn hits, their repair (for the budget) and the condition the player's projects of
    /// the unit lose.
    pub(super) fn hazard_damage(
        &mut self,
        report: &SeasonReport,
        connected: &[f64],
    ) -> Vec<upstream_game::summary::HazardDamage> {
        let seed = self.state.rng;
        let Some(h) = self.hazards.as_mut() else {
            return Vec::new();
        };
        h.seasons += 1;
        h.ice.push((
            report.start,
            report.unit_ice_days.clone(),
            report.unit_ice_max_cm.clone(),
        ));
        let mut out = Vec::new();
        let mut hit_units: Vec<usize> = Vec::new();
        for (date, e) in &report.hazards {
            if e.unit >= h.triggers.len() || !self.owners.is_own(e.unit) {
                continue;
            }
            let k = kind_index(e.kind);
            h.triggers[e.unit][k] += 1;
            h.events.push((*date, *e));
            if connected.get(e.unit).copied().unwrap_or(0.0) <= 0.0 {
                continue;
            }
            let id = e.kind.id();
            let mut p = h.rules.hit_probability.get(id).copied().unwrap_or(0.0);
            if h.protected[e.unit] && e.kind != HazardKind::IceJam {
                p *= 1.0 - h.rules.protection_cut;
            }
            if draw(seed, date.year, date.month, date.day, e.unit, k) >= p {
                continue;
            }
            let repair = h.rules.repair_meur.get(id).copied().unwrap_or(0.0);
            h.hits.push(HazardHit {
                year: date.year,
                month: date.month,
                unit: e.unit,
                kind: e.kind,
                magnitude: e.magnitude,
                repair_meur: repair,
            });
            out.push(upstream_game::summary::HazardDamage {
                kind: id.to_string(),
                unit: e.unit,
                repair_meur: repair,
            });
            hit_units.push(e.unit);
        }
        // The player's projects of a hit unit lose condition (repairs follow with maintenance).
        let loss = h.rules.condition_loss;
        for p in self.state.projects.iter_mut() {
            let unit = self.meta.get(&p.uid).and_then(|m| m.action.site_unit());
            if unit.is_some_and(|u| hit_units.contains(&u)) {
                p.condition = (p.condition - loss).max(0.0);
            }
        }
        out
    }

    /// A warning for a build site with hazard triggers in the seasons played.
    pub(super) fn hazard_warning(&self, unit: usize) -> Option<String> {
        let h = self.hazards.as_ref()?;
        let r = h.per_decade(unit);
        if r.iter().all(|x| *x < 0.05) {
            return None;
        }
        let names = ["ice jams", "debris flows", "avalanches"];
        let parts: Vec<String> = r
            .iter()
            .zip(names)
            .filter(|(x, _)| **x >= 0.05)
            .map(|(x, n)| format!("{n} {x:.1}"))
            .collect();
        Some(format!(
            "Hazard site: {} triggers per decade so far{}",
            parts.join(", "),
            if h.protected.get(unit).copied().unwrap_or(false) {
                " (protection works in place)"
            } else {
                "; protection works cut the damage of debris flows and avalanches"
            }
        ))
    }

    /// Quote text of the protection works.
    pub(super) fn quote_hazard_protection(&self, unit: usize) -> Result<String, String> {
        let h = self
            .hazards
            .as_ref()
            .ok_or("this region has no hazard table")?;
        if h.protected.get(unit).copied().unwrap_or(false)
            || self
                .committed()
                .iter()
                .any(|a| matches!(a, Action::HazardProtection { unit: u } if *u == unit))
        {
            return Err("this unit has protection works already".into());
        }
        let r = h.per_decade(unit);
        Ok(format!(
            "Check dams, retention basins and snow bridges above the supply works of unit {unit}: debris flows and avalanches damage them {:.0} % less often (so far {:.1} debris flows and {:.1} avalanches per decade there)",
            100.0 * h.rules.protection_cut,
            r[1],
            r[2]
        ))
    }
}

upstream_sim::snapshot! { HazardGame {
    saved {
        triggers: Vec<[u32; 3]>,
        protected: Vec<bool>,
        hits: Vec<HazardHit>,
        seasons: u32,
        events: Vec<(crate::calendar::Date, upstream_sim::hazards::HazardEvent)>,
        ice: Vec<(crate::calendar::Date, Vec<u32>, Vec<f64>)>,
    }
    fixed { rules }
} }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_loads_and_the_draw_is_uniform() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
        let (p, h) = HazardGame::load(&root, 3).unwrap().unwrap();
        assert!(p.stefan_cm > 0.0);
        assert!(h.rules.hit_probability["debris_flow"] > 0.0);
        assert!(h.rules.protection_cut > 0.0 && h.rules.protection_cut < 1.0);
        let n = 20000;
        let below = (0..n)
            .filter(|i| {
                draw(
                    7,
                    2000 + i / 365,
                    1 + (*i % 12) as u32,
                    1 + (*i % 28) as u32,
                    *i as usize % 50,
                    1,
                ) < 0.1
            })
            .count() as f64
            / n as f64;
        assert!((below - 0.1).abs() < 0.01, "{below}");
    }
}
