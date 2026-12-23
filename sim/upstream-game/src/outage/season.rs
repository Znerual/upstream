//! One season of the outage model: from the electricity balance and the weather to the outages, the
//! restoration and their consequences.

use std::collections::BTreeMap;

use super::consequence::{EconomyOutage, WaterLevers, WaterOutage, water_loss};
use super::params::{Basis, OutageParams, RegionOutage, Tables};
use super::report::{EventReport, Trigger, report};
use super::restore::{Border, Damage, Node, Profile, Restoration, Situation, Source, restore};
use super::trigger::{Collapse, HourStress, WeatherOutage, collapse, weather_outages};
use crate::power_balance::{BalanceInput, BalanceResult};

/// The country in one season. Hourly series of the nation, MW.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeasonInput {
    /// 0 winter, 1 spring, 2 summer, 3 autumn.
    pub season: usize,
    pub load_mw: Vec<f64>,
    pub run_of_river_mw: Vec<f64>,
    pub wind_mw: Vec<f64>,
    pub pv_mw: Vec<f64>,
    /// Thermal power that can run (all fuels); one value holds for the season.
    pub thermal_mw: Vec<f64>,
    pub stress: Vec<HourStress>,
    /// Filling of the storage plants by hour, 0 to 1 (one value holds for the season).
    pub storage_level: Vec<f64>,
    /// Filling of single water bodies from the water simulation, 0 to 1, by the id of
    /// `blackstart_plants.csv`; the others take `storage_level`.
    pub reservoir_level: BTreeMap<String, f64>,
    /// Weather outages of the season from the hazards; `None`: drawn from the table.
    pub weather: Option<Vec<WeatherOutage>>,
    pub levers: WaterLevers,
}

impl SeasonInput {
    /// From the hourly balance. Needs `keep_hours`.
    pub fn from_balance(
        season: usize,
        p: &OutageParams,
        input: &BalanceInput,
        result: &BalanceResult,
    ) -> Result<Self, String> {
        let hours = result
            .hours
            .as_ref()
            .ok_or("outage: the balance was run without keep_hours")?;
        let limit = p.stress.value.import_share * input.import_capacity_mw;
        let stress = hours
            .import_mw
            .iter()
            .zip(&hours.unserved_mw)
            .map(|(import, unserved)| {
                if *unserved > 0.0 {
                    HourStress::Unserved
                } else if *import >= limit && *import > 0.0 {
                    HourStress::Limit
                } else {
                    HourStress::Normal
                }
            })
            .collect();
        let size = input.storage.energy_mwh + input.pumped.energy_mwh;
        let storage_level = hours
            .storage_level_mwh
            .iter()
            .zip(&hours.pumped_level_mwh)
            .map(|(a, b)| if size > 0.0 { (a + b) / size } else { 0.0 })
            .collect();
        let thermal: f64 = input.thermal.iter().map(|t| t.capacity_mw).sum();
        Ok(Self {
            season,
            load_mw: input.load_mw.clone(),
            run_of_river_mw: input.run_of_river_mw.clone(),
            wind_mw: input.wind_mw.clone(),
            pv_mw: input.pv_mw.clone(),
            thermal_mw: input.must_run_mw.iter().map(|m| m + thermal).collect(),
            stress,
            storage_level,
            ..Default::default()
        })
    }

    /// Takes the thermal power that stands still in the heat, as a share of the national thermal power by
    /// day. The power it would have given in the balance comes from abroad while the border has room, so
    /// the stress of the hours rises.
    pub fn stop_thermal(
        &mut self,
        p: &OutageParams,
        input: &BalanceInput,
        result: &BalanceResult,
        lost: &[f64],
    ) {
        let Some(hours) = &result.hours else { return };
        for h in 0..self.stress.len() {
            let share = lost.get(h / 24).copied().unwrap_or(0.0);
            if share <= 0.0 {
                continue;
            }
            if let Some(mw) = self.thermal_mw.get_mut(h) {
                *mw *= 1.0 - share;
            }
            let import = hours.import_mw[h] + share * hours.thermal_mw[h];
            let stress = if import > input.import_capacity_mw {
                HourStress::Unserved
            } else if import >= p.stress.value.import_share * input.import_capacity_mw {
                HourStress::Limit
            } else {
                HourStress::Normal
            };
            if stress as u8 > self.stress[h] as u8 {
                self.stress[h] = stress;
            }
        }
    }
}

/// One outage with its hourly course.
#[derive(Clone, Debug, PartialEq)]
pub struct EventOutcome {
    pub report: EventReport,
    pub course: Restoration,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SeasonOutage {
    pub events: Vec<EventOutcome>,
    pub economy: EconomyOutage,
    pub water: WaterOutage,
}

#[derive(Clone, Debug)]
pub struct OutageModel {
    pub params: OutageParams,
    pub region: RegionOutage,
    pub tables: Tables,
}

/// Longest part of a season handed to an event, h.
fn from_hour(v: &[f64], hour: usize, hours: usize, share: f64) -> Profile {
    match v.len() {
        0 => Profile::constant(0.0),
        1 => Profile::constant(v[0] * share),
        n => {
            // After the season the last day repeats.
            Profile(
                (hour..hour + hours)
                    .map(|h| {
                        let k = if h < n {
                            h
                        } else {
                            n - n.min(24) + (h - n) % n.min(24)
                        };
                        v[k] * share
                    })
                    .collect(),
            )
        }
    }
}

fn value_at(v: &[f64], hour: usize) -> f64 {
    v.get(hour).or(v.last()).copied().unwrap_or(1.0)
}

impl OutageModel {
    pub fn new(params: OutageParams, region: RegionOutage, tables: Tables) -> Self {
        Self {
            params,
            region,
            tables,
        }
    }

    /// The grid at an hour of the season with the given states and neighbours dark.
    pub fn situation(
        &self,
        input: &SeasonInput,
        hour: usize,
        dark: Vec<bool>,
        neighbours_dark: &[String],
        damage: Vec<Damage>,
    ) -> Situation {
        let (p, t, region) = (&self.params, &self.tables, &self.region);
        let horizon = p.horizon_h.value as usize;
        let level = value_at(&input.storage_level, hour).clamp(0.0, 1.0);
        let sources: Vec<Source> = t
            .plants
            .iter()
            .filter(|b| b.basis != Basis::Rule || region.use_rule_plants)
            .map(|b| {
                let filled = input
                    .reservoir_level
                    .get(&b.reservoir)
                    .copied()
                    .unwrap_or(level);
                let full = b.energy_mwh.unwrap_or(b.mw * p.unknown_storage_h.value);
                Source {
                    id: b.id.clone(),
                    state: b.state,
                    kind: b.kind,
                    mw: b.mw,
                    energy_mwh: if b.kind.has_storage() {
                        full * filled
                    } else {
                        f64::INFINITY
                    },
                }
            })
            .collect();
        let black: f64 = sources
            .iter()
            .filter(|s| s.kind.has_storage())
            .map(|s| s.mw)
            .sum();
        let others = (region.storage_mw.value - black).max(0.0);
        let others_mwh =
            region.storage_mwh.value * level * others / region.storage_mw.value.max(1.0);
        let rating: f64 = t.borders.iter().map(|b| b.2).sum();
        let series = |v: &[f64], share: f64| from_hour(v, hour, horizon, share);
        let nodes = t
            .states
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let wind = series(&input.wind_mw, s.wind_share);
                let pv = series(&input.pv_mw, s.pv_share);
                let n = wind.0.len().max(pv.0.len());
                Node {
                    load_mw: series(&input.load_mw, s.load_share),
                    run_of_river_mw: series(&input.run_of_river_mw, s.hydro_share),
                    variable_mw: Profile((0..n).map(|h| wind.at(h) + pv.at(h)).collect()),
                    thermal_mw: series(&input.thermal_mw, s.thermal_share),
                    storage_mw: others * s.hydro_share,
                    storage_mwh: others_mwh * s.hydro_share,
                    borders: t
                        .borders
                        .iter()
                        .filter(|b| b.0 == k)
                        .map(|(_, to, mva)| Border {
                            neighbour: to.clone(),
                            mw: (region.import_capacity_mw.value * mva / rating)
                                .min(mva * p.line_factor.value),
                            live_from_h: if neighbours_dark.contains(to) {
                                p.neighbour_back_h.value
                            } else {
                                0.0
                            },
                        })
                        .collect(),
                }
            })
            .collect();
        Situation {
            nodes,
            ties: t
                .ties
                .iter()
                .map(|(a, b, mva)| (*a, *b, mva * p.line_factor.value))
                .collect(),
            sources,
            dark,
            damage,
        }
    }

    /// Restoration, consequences and report of one event.
    pub fn event(&self, input: &SeasonInput, trigger: Trigger, seed: &mut u64) -> EventOutcome {
        let n = self.tables.states.len();
        let damage = |w: &WeatherOutage| Damage {
            state: w.state,
            share: w.share,
            repair_h: w.repair_h,
        };
        let (hour, sit) = match &trigger {
            Trigger::Weather(w) => (
                w.hour,
                self.situation(input, w.hour, vec![false; n], &[], vec![damage(w)]),
            ),
            Trigger::Collapse(c) => {
                let broken = match &c.cause {
                    super::trigger::Cause::Weather(w) => vec![damage(w)],
                    _ => Vec::new(),
                };
                let sit = self.situation(input, c.hour, c.dark.clone(), &c.neighbours_dark, broken);
                (c.hour, sit)
            }
        };
        let course = restore(&self.params, &sit, seed);
        let levers = |s: usize| lever(&input.levers, s);
        let report = report(
            &self.params,
            &self.tables,
            trigger,
            hour,
            &sit,
            &course,
            levers,
        );
        EventOutcome { report, course }
    }

    /// Outages of a season. The result depends on the input and the seed only.
    pub fn season(&self, input: &SeasonInput, seed: &mut u64) -> SeasonOutage {
        let t = &self.tables;
        let hours = input.load_mw.len();
        let days = hours.div_ceil(24);
        let codes: Vec<String> = t.states.iter().map(|s| s.code.clone()).collect();
        let weather = match &input.weather {
            Some(w) => w.clone(),
            None => weather_outages(&self.params, input.season, hours, t.states.len(), seed),
        };
        let shares: Vec<f64> = t.states.iter().map(|s| s.load_share).collect();
        let mut neighbours: Vec<String> = t.borders.iter().map(|b| b.1.clone()).collect();
        neighbours.sort();
        neighbours.dedup();
        let big: Option<Collapse> = collapse(
            &self.params,
            &input.stress,
            &weather,
            &shares,
            &t.ties,
            &neighbours,
            seed,
        );
        let mut triggers: Vec<Trigger> = weather
            .into_iter()
            .filter(|w| {
                // The weather outage that grew is part of the collapse.
                !matches!(&big, Some(Collapse { cause: super::trigger::Cause::Weather(x), .. }) if x == w)
            })
            .map(Trigger::Weather)
            .collect();
        triggers.extend(big.map(Trigger::Collapse));

        let mut out = SeasonOutage {
            events: Vec::new(),
            economy: EconomyOutage::undisturbed(t, days),
            water: WaterOutage::undisturbed(codes, days),
        };
        for trigger in triggers {
            let e = self.event(input, trigger, seed);
            for (s, c) in e.course.states.iter().enumerate() {
                out.economy.take(t, s, e.report.hour, c);
                let (power, tank) = lever(&input.levers, s);
                let loss = water_loss(&self.params, t.states[s].water_72h, power, tank, c);
                out.water.take(s, e.report.hour, &loss);
            }
            out.events.push(e);
        }
        out.events.sort_by_key(|e| e.report.hour);
        out
    }
}

fn lever(l: &WaterLevers, state: usize) -> (f64, f64) {
    let at = |v: &[f64]| v.get(state).copied().unwrap_or(0.0);
    (at(&l.emergency_power), at(&l.extra_tank_h))
}
