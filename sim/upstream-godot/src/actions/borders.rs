//! The rivers that cross the border, on maps whose units belong to several countries
//! ([`crate::ownership`]): what the neighbours' treaties are measured with, and what a neighbour's
//! behaviour does to the water.
//!
//! # Network
//!
//! An [`Entry`] is a foreign unit that drains into a unit of the player, an [`Exit`] a unit of the
//! player that drains into a foreign unit or out of the map. A river that leaves the map belongs to
//! the nearest neighbour that lies downstream or shares rivers (`Dependency`), because the map does
//! not say more. A map without foreign units has neither: there no treaty about the rivers can act
//! and none is offered (`super::diplomacy`).
//!
//! # Observation of a season ([`Campaign::border_observations`])
//!
//! Season mean flow against the natural reference (no water use, no reservoirs). Water that only
//! passes through a country is not its doing: what is missing where a river enters a country is
//! added to what it passes on. The pollution index is the larger of the flow-weighted nitrate and
//! phosphorus concentration over their limits (`[border]` of `rules.toml`).
//!
//! # What a neighbour does
//!
//! Its border-flow factor `f` (`diplomacy::border_flow_factors`) holds back the share `1 - f` of
//! the rivers at its entries (`upstream_sim::border_diversion`); rivers that come from outside the
//! map straight into a unit of the player carry the factor themselves. A neighbour that keeps a
//! pollution limit spares fertiliser and cleans its sewage one level better in its units
//! (`diplomacy::border_surplus_factors`).

use upstream_game::{data::Dependency, summary::BorderObs};
use upstream_sim::{border_diversion::BorderDiversion, observe::stations::Measurand};

use super::*;
use crate::package::Package;

/// A river that enters the player's country from the unit `from` of `neighbour` into `to`.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub from: usize,
    pub to: usize,
    pub neighbour: String,
    /// The exit the water reaches when it leaves the country again.
    exit: Option<usize>,
}

/// A river that leaves the player's country from `unit` towards `neighbour`.
#[derive(Clone, Debug, PartialEq)]
pub struct Exit {
    pub unit: usize,
    pub neighbour: String,
    /// The entry where the water comes back.
    entry: Option<usize>,
}

/// The border crossings of a map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Borders {
    pub entries: Vec<Entry>,
    pub exits: Vec<Exit>,
}

impl Borders {
    pub fn new(
        package: &Package,
        owners: &Ownership,
        centroids: Option<&[(f64, f64)]>,
        cfg: &Config,
    ) -> Self {
        let n = package.units();
        if !owners.has_foreign() {
            return Self::default();
        }
        let down = |u: usize| package.reaches[u].downstream;
        let receives = |id: &str| {
            cfg.neighbour(id)
                .is_some_and(|d| d.dependency != Dependency::Upstream)
        };
        // Nearest neighbour that receives rivers, for a river that leaves the map.
        let nearest = |u: usize| -> Option<String> {
            let c = centroids?;
            let at = *c.get(u)?;
            (0..n)
                .filter_map(|v| {
                    let id = owners.neighbour(v).filter(|id| receives(id))?;
                    let d = (c[v].0 - at.0).hypot(c[v].1 - at.1);
                    Some((d, id))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id)| id.to_string())
        };
        let mut out = Self::default();
        for u in 0..n {
            match (owners.neighbour(u), down(u)) {
                (Some(id), Some(d)) if owners.is_own(d) => out.entries.push(Entry {
                    from: u,
                    to: d,
                    neighbour: id.to_string(),
                    exit: None,
                }),
                (None, Some(d)) => {
                    if let Some(id) = owners.neighbour(d) {
                        out.exits.push(Exit {
                            unit: u,
                            neighbour: id.to_string(),
                            entry: None,
                        });
                    }
                }
                (None, None) => {
                    if let Some(id) = nearest(u) {
                        out.exits.push(Exit {
                            unit: u,
                            neighbour: id,
                            entry: None,
                        });
                    }
                }
                _ => {}
            }
        }
        // Follow the water through each country to the next crossing.
        for i in 0..out.entries.len() {
            let mut u = out.entries[i].to;
            while let Some(d) = down(u).filter(|d| owners.is_own(*d)) {
                u = d;
            }
            out.entries[i].exit = out.exits.iter().position(|x| x.unit == u);
        }
        for i in 0..out.exits.len() {
            let Some(mut u) = down(out.exits[i].unit) else {
                continue;
            };
            // A river can pass several neighbours; only the one it enters first owes its water.
            let owner = owners.neighbour(u);
            while let Some(d) = down(u).filter(|d| owners.neighbour(*d) == owner) {
                u = d;
            }
            out.exits[i].entry = out.entries.iter().position(|e| e.from == u);
        }
        out
    }

    /// Whether a river enters from `neighbour`, and whether one leaves to it.
    pub fn with(&self, neighbour: &str) -> (bool, bool) {
        (
            self.entries.iter().any(|e| e.neighbour == neighbour),
            self.exits.iter().any(|e| e.neighbour == neighbour),
        )
    }

    /// Per neighbour with a river across the border: flow and pollution of the season. `flow` and
    /// `natural` are the season mean outflows of every unit, m3/s; `index` the pollution index of a
    /// flow-weighted mean over `(unit, flow)`.
    fn observe(
        &self,
        flow: &[f64],
        natural: &[f64],
        index: impl Fn(&[usize]) -> f64,
    ) -> Vec<BorderObs> {
        let missing = |u: usize| (natural[u] - flow[u]).max(0.0);
        let mut ids: Vec<&String> = self
            .entries
            .iter()
            .map(|e| &e.neighbour)
            .chain(self.exits.iter().map(|e| &e.neighbour))
            .collect();
        ids.sort();
        ids.dedup();
        ids.into_iter()
            .map(|id| {
                let entries: Vec<(usize, &Entry)> = self
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.neighbour == *id)
                    .collect();
                let exits: Vec<(usize, &Exit)> = self
                    .exits
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.neighbour == *id)
                    .collect();
                // What was already missing where the water entered the country that passes it on.
                let before_in: f64 = self
                    .exits
                    .iter()
                    .filter(|x| x.entry.is_some_and(|i| self.entries[i].neighbour == *id))
                    .map(|x| missing(x.unit))
                    .sum();
                let before_out: f64 = self
                    .entries
                    .iter()
                    .filter(|e| e.exit.is_some_and(|i| self.exits[i].neighbour == *id))
                    .map(|e| missing(e.from))
                    .sum();
                let from: Vec<usize> = entries.iter().map(|(_, e)| e.from).collect();
                let out: Vec<usize> = exits.iter().map(|(_, x)| x.unit).collect();
                let sum = |v: &[f64], at: &[usize]| at.iter().map(|u| v[*u]).sum::<f64>();
                BorderObs {
                    neighbour: id.clone(),
                    flow_in_m3s: sum(flow, &from) + before_in,
                    natural_in_m3s: sum(natural, &from),
                    flow_out_m3s: sum(flow, &out) + before_out,
                    natural_out_m3s: sum(natural, &out),
                    pollution_in: index(&from),
                    pollution_out: index(&out),
                    joint_release_share: 1.0,
                    flow_measured: false,
                    quality_measured: false,
                }
            })
            .collect()
    }

    /// Share of the flow each unit holds back under the neighbours' border-flow `factors`.
    fn held_back(&self, units: usize, factors: &[(String, f64)]) -> Vec<f64> {
        let mut share = vec![0.0; units];
        for e in &self.entries {
            if let Some((_, f)) = factors.iter().find(|(id, _)| *id == e.neighbour) {
                share[e.from] = (1.0 - f).clamp(0.0, 1.0);
            }
        }
        share
    }
}

fn season_means(days: &[Vec<f64>], units: usize) -> Vec<f64> {
    let mut m = vec![0.0; units];
    for day in days {
        for (m, q) in m.iter_mut().zip(day) {
            *m += q / days.len() as f64;
        }
    }
    m
}

impl Campaign {
    /// The border crossings of the map.
    pub fn borders(&self, package: &Package) -> Borders {
        Borders::new(
            package,
            &self.owners,
            (!self.centroids_km.is_empty()).then_some(self.centroids_km.as_slice()),
            &self.cfg,
        )
    }

    /// What happened at the borders in the season of `report`, for the treaties. Empty on a map
    /// without foreign units.
    pub(super) fn border_observations(&self, game: &Game, report: &SeasonReport) -> Vec<BorderObs> {
        let borders = self.borders(game.package());
        if borders.entries.is_empty() && borders.exits.is_empty() {
            return Vec::new();
        }
        let flow = season_means(&report.daily_unit_outflow_m3s, self.units);
        // Without the natural reference nothing can be called missing.
        let natural = if report.daily_natural_outflow_m3s.is_empty() {
            flow.clone()
        } else {
            season_means(&report.daily_natural_outflow_m3s, self.units)
        };
        let r = &self.cfg.rules.border;
        let index = |units: &[usize]| {
            let mean = |c: &[f64]| {
                let q: f64 = units.iter().map(|u| flow[*u]).sum();
                if c.is_empty() || q <= 0.0 {
                    return 0.0;
                }
                units.iter().map(|u| c[*u] * flow[*u]).sum::<f64>() / q
            };
            (mean(&report.unit_nitrate_n_mg_l) / r.nitrate_limit_mg_n_l)
                .max(mean(&report.unit_phosphorus_mg_l) / r.phosphorus_limit_mg_l)
        };
        let mut all = borders.observe(&flow, &natural, index);
        for o in &mut all {
            let at = |m: &[Measurand]| {
                borders
                    .entries
                    .iter()
                    .filter(|e| e.neighbour == o.neighbour)
                    .any(|e| Self::measures(game, &[e.from, e.to], m))
            };
            o.flow_measured = at(&[Measurand::Discharge]);
            o.quality_measured = at(&[Measurand::Nitrogen, Measurand::Phosphorus]);
        }
        all
    }

    /// Whether a working station at one of `units` measures one of `measurands`.
    fn measures(game: &Game, units: &[usize], measurands: &[Measurand]) -> bool {
        let net = &game.knowledge.network;
        net.open().any(|s| {
            !s.failed
                && matches!(s.location, Location::Unit(u) if units.contains(&u))
                && net
                    .types
                    .get(&s.type_id)
                    .is_some_and(|t| t.channels.iter().any(|c| measurands.contains(&c.measurand)))
        })
    }

    /// Hands the neighbours' behaviour to the basin for the coming season.
    pub(super) fn prepare_borders(&self, game: &mut Game) {
        if !self.owners.has_foreign() {
            return;
        }
        let borders = self.borders(game.package());
        let share = borders.held_back(self.units, &self.inputs.border_flow_factor);
        let basin = game.basin_mut();
        let before = basin.border_diversion.take();
        basin.border_diversion =
            BorderDiversion::new(share).map(|d| d.continued_from(before.as_ref()));
        let surplus: Vec<f64> = (0..self.units)
            .map(|u| {
                self.owners
                    .neighbour(u)
                    .and_then(|id| {
                        self.inputs
                            .border_surplus_factor
                            .iter()
                            .find(|(n, _)| n == id)
                    })
                    .map_or(1.0, |(_, f)| *f)
            })
            .collect();
        if let Some(q) = game.landscape.as_mut().and_then(|l| l.quality.as_mut()) {
            q.set_foreign_surplus(&surplus);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Own 0 -> foreign 1 -> own 2 -> out of the map; foreign 3 -> own 2.
    fn borders() -> Borders {
        Borders {
            entries: vec![
                Entry {
                    from: 1,
                    to: 2,
                    neighbour: "a".into(),
                    exit: Some(1),
                },
                Entry {
                    from: 3,
                    to: 2,
                    neighbour: "b".into(),
                    exit: Some(1),
                },
            ],
            exits: vec![
                Exit {
                    unit: 0,
                    neighbour: "a".into(),
                    entry: Some(0),
                },
                Exit {
                    unit: 2,
                    neighbour: "c".into(),
                    entry: None,
                },
            ],
        }
    }

    #[test]
    fn a_country_answers_for_its_own_water_only() {
        let natural = [10.0, 20.0, 50.0, 10.0];
        // The player takes 4 in unit 0, "a" takes 2 more, "b" nothing, the player 5 in unit 2.
        let flow = [6.0, 14.0, 39.0, 10.0];
        let o = borders().observe(&flow, &natural, |u| u.len() as f64);
        let get = |id: &str| o.iter().find(|o| o.neighbour == id).unwrap();
        assert_eq!(
            (get("a").flow_in_m3s, get("a").natural_in_m3s),
            (18.0, 20.0)
        );
        assert_eq!(
            (get("a").flow_out_m3s, get("a").natural_out_m3s),
            (6.0, 10.0)
        );
        assert_eq!(
            (get("b").flow_in_m3s, get("b").natural_in_m3s),
            (10.0, 10.0)
        );
        assert_eq!(get("c").flow_out_m3s, 39.0 + 6.0);
        assert_eq!(get("c").pollution_out, 1.0);
    }

    #[test]
    fn a_neighbour_holds_back_at_its_entries() {
        let s = borders().held_back(4, &[("a".into(), 0.8), ("c".into(), 0.5)]);
        assert!((s[1] - 0.2).abs() < 1e-12 && s[0] == 0.0 && s[2] == 0.0 && s[3] == 0.0);
    }
}
