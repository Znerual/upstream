//! Hydropower in the game: the plants of the package stepped on the simulated daily outflow of
//! their units, the player's plants and laws, and the national hydropower that the energy system
//! of the society crate needs (`upstream_game::energy`, `docs/modules/hydropower.md`).
//!
//! Two fleets run side by side every season (`upstream_sim::hydropower::Fleet`): the game's
//! (the package's plants, the plants the player built, the residual-flow law and the peaking
//! limit in force) and the reference (the package's plants without the laws). The difference is
//! the player's effect: the hydropower the laws cost, the peak energy the limit moved, the output
//! of the new plants. The flows are the same for both, so the weather never counts as a lever.
//!
//! National hydropower: a country package holds the plants of the country; the plants it does
//! not list one by one (small hydropower) come from the national seasonal series of the country
//! run (`regions/<region>/hydropower_national.csv`, the `seasonal.csv` of the validation run). A
//! catchment package stands for the country like everywhere in the game: the rest of the country
//! is the national series less the package's own plants. After the record the series continues
//! with the mean of its last 20 years for the season. The residual-flow law cuts the rest by the
//! share the strict law cost the country in the validation run (`[game] rest_loss_at_strict`).

use std::path::Path;

use upstream_sim::hydropower::{Fleet, Operation, Plant, PlantDefaults, PlantKind, ResidualRule};

use crate::calendar::Date;

/// Game rules of hydropower (`[residual_flow]`, `[peaking]` and `[game]` of
/// `regions/common/hydropower.toml`).
#[derive(Clone, Debug, PartialEq)]
pub struct HydroRules {
    /// Residual-flow rule of the strict law (level 1); level 0 is no residual flow.
    pub residual_strict: ResidualRule,
    /// Peak-to-base ratio that counts as "no limit" (level 0 of the peaking law); level 1 is the
    /// ratio of good status.
    pub ratio_none: f64,
    /// Mean annual low flow over the mean flow where the package gives none.
    pub low_flow_ratio: f64,
    /// Share of the rest of the country's hydropower the strict residual-flow law costs.
    pub rest_loss_at_strict: f64,
    /// Value of a unit of peak energy moved to the base hours, relative to a lost unit.
    pub peak_value_weight: f64,
}

impl HydroRules {
    fn parse(layers: &[&str]) -> Result<Self, String> {
        let d = upstream_sim::waterbodies::Defaults::from_layers(layers)?;
        Ok(Self {
            residual_strict: ResidualRule {
                mean_fraction: d.number("residual_flow.mean_fraction")?,
                low_fraction: d.number("residual_flow.low_fraction")?,
                dynamic_share: d.number("residual_flow.dynamic_share")?,
            },
            ratio_none: d.number("peaking.ratio_none")?,
            low_flow_ratio: d.number("game.low_flow_ratio")?,
            rest_loss_at_strict: d.number("game.rest_loss_at_strict")?,
            peak_value_weight: d.number("game.peak_value_weight")?,
        })
    }

    /// Operation of the plants at the effective levels of the two laws (0 to 1): the residual
    /// rule blends from none to the strict rule, the ratio limit falls geometrically from
    /// `ratio_none` to the ratio of good status.
    pub fn operation(&self, residual_level: f64, peaking_level: f64, ratio_good: f64) -> Operation {
        let r = peaking_level.clamp(0.0, 1.0);
        Operation {
            residual: ResidualRule::default().blend(&self.residual_strict, residual_level),
            peaking_limit: (r > 1e-9).then(|| {
                (self.ratio_none.ln() + r * (ratio_good.ln() - self.ratio_none.ln())).exp()
            }),
        }
    }
}

/// One row of the national seasonal series.
#[derive(Clone, Copy, Debug, PartialEq)]
struct NationalRow {
    year: i32,
    season: usize,
    total_gwh: f64,
    small_gwh: f64,
}

/// One plant over one season.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlantSeason {
    pub energy_mwh: f64,
    /// Mean turbine flow and mean flow left in the river at the intake, m3/s.
    pub turbine_m3s: f64,
    pub residual_m3s: f64,
    /// Mean peak-to-base ratio below the plant (1 for run-of-river plants).
    pub peak_ratio: f64,
    /// Days in poor state: residual flow below a tenth of the mean flow (diversions) or a
    /// peak-to-base ratio above the poor threshold (storage).
    pub poor_days: usize,
    pub days: usize,
    /// Mean turbine flow in the peak hours and in the other hours, m3/s.
    pub peak_m3s: f64,
    pub base_m3s: f64,
    /// Daily flow left in the river at the intake of a diversion (empty for other plants), m3/s:
    /// the residual-flow element of the ecology model.
    pub residual_daily: Vec<f64>,
}

/// The season's hydropower.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HydroSeason {
    pub year: i32,
    pub season: usize,
    /// Per plant of the game's fleet (package plants first, then the player's).
    pub plants: Vec<PlantSeason>,
    /// National generation with the player's levers and of the reference, GWh.
    pub national_gwh: f64,
    pub national_ref_gwh: f64,
    /// Parts: the package's plants (national share), small hydropower and the rest of the
    /// country, GWh.
    pub package_gwh: f64,
    pub small_gwh: f64,
    pub rest_gwh: f64,
    /// Output of the player's plants (national share), GWh.
    pub player_gwh: f64,
    /// Share of the affected plant-days in poor state (own plants), 0 to 1.
    pub river_stress: f64,
    /// Share of the generation the laws cost, with the moved peak energy weighted.
    pub loss_share: f64,
    /// Peak energy the limit moved to the base hours, GWh.
    pub peak_shift_gwh: f64,
    /// Plant-days of diversions with at least a tenth of the mean flow, and all of them (own
    /// plants; added to the ecology index of the season).
    pub ecology_good: usize,
    pub ecology_total: usize,
}

/// National hydropower of the last season by day, MWh, with the player's levers and of the reference:
/// run of river (with small plants and the rest of the country) and release of the storage plants.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HydroDaily {
    pub river_mwh: Vec<f64>,
    pub river_ref_mwh: Vec<f64>,
    pub storage_mwh: Vec<f64>,
    pub storage_ref_mwh: Vec<f64>,
}

/// Adds `mwh` to the days in proportion to `days`, evenly without any generation there.
fn spread(days: &mut [f64], mwh: f64) {
    let total: f64 = days.iter().sum();
    let n = days.len() as f64;
    for d in days {
        *d += if total > 0.0 {
            mwh * *d / total
        } else {
            mwh / n
        };
    }
}

/// Hydropower of a campaign.
#[derive(Clone, Debug)]
pub struct Hydro {
    pub defaults: PlantDefaults,
    pub rules: HydroRules,
    /// Mean outflow of every unit that the plants are sized against, m3/s.
    mean_m3s: Vec<f64>,
    national: Vec<NationalRow>,
    /// The package holds the plants of the whole country (no rest of the country).
    country: bool,
    fleet: Fleet,
    reference: Fleet,
    /// Plants of the package (the first ones of `fleet`).
    historic: usize,
    /// Plant index of every plant the player built, by project uid.
    pub player: Vec<(u32, usize)>,
    /// Whether the plant lies on one of the player's units.
    own: Vec<bool>,
    /// Share of every plant's capacity the player built (1 for a new plant, the added share for
    /// an upgrade, 0 for the package's plants).
    player_share: Vec<f64>,
    pub last: Option<HydroSeason>,
    /// Days of the season just played (not saved: the energy step of the same turn reads them).
    pub daily: HydroDaily,
    /// Every season played (for the charts).
    pub history: Vec<HydroSeason>,
}

fn read_optional(path: &Path) -> Result<String, String> {
    if path.exists() {
        std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
    } else {
        Ok(String::new())
    }
}

impl Hydro {
    /// Reads the plants of the package (`landscape/hydropower/plants.csv`, optional), the defaults
    /// (`regions/common/hydropower.toml` and `regions/<region>/hydropower_defaults.toml`) and the
    /// national series (`regions/<region>/hydropower_national.csv`, optional). `mean_m3s` is the
    /// mean outflow of every unit, `own` the player's units, `country` whether the package holds
    /// the whole country. `None` without the common defaults.
    pub fn load(
        package_dir: &Path,
        regions_dir: &Path,
        region: &str,
        mean_m3s: &[f64],
        own: &[bool],
        country: bool,
    ) -> Result<Option<Self>, String> {
        let common = read_optional(&regions_dir.join("common/hydropower.toml"))?;
        if common.trim().is_empty() {
            return Ok(None);
        }
        let region_layer =
            read_optional(&regions_dir.join(region).join("hydropower_defaults.toml"))?;
        let layers = [common.as_str(), region_layer.as_str()];
        let plants_text = read_optional(&package_dir.join("landscape/hydropower/plants.csv"))?;
        let mut plants = if plants_text.trim().is_empty() {
            Vec::new()
        } else {
            Plant::parse_table(&plants_text)?
        };
        // A plant linked to a reservoir turbines its outflow; where the package has no such
        // reservoir (a package exported without the water bodies) it keeps its own store.
        let bodies = read_optional(&package_dir.join("landscape/waterbodies/waterbodies.csv"))?;
        let reservoirs: Vec<usize> = if bodies.trim().is_empty() {
            Vec::new()
        } else {
            upstream_sim::waterbodies::Record::parse_table(&bodies)?
                .iter()
                .filter(|r| r.kind == upstream_sim::waterbodies::Kind::Reservoir && !r.dropped)
                .map(|r| r.unit)
                .collect()
        };
        unlink_missing(&mut plants, &reservoirs);
        let national = parse_national(&read_optional(
            &regions_dir.join(region).join("hydropower_national.csv"),
        )?)?;
        Self::new(&layers, plants, national, mean_m3s, own, country).map(Some)
    }

    fn new(
        layers: &[&str],
        plants: Vec<Plant>,
        national: Vec<NationalRow>,
        mean_m3s: &[f64],
        own: &[bool],
        country: bool,
    ) -> Result<Self, String> {
        let defaults = PlantDefaults::from_layers(layers)?;
        let rules = HydroRules::parse(layers)?;
        let units = mean_m3s.len();
        if let Some(p) = plants.iter().find(|p| p.unit >= units) {
            return Err(format!("plant {} lies on unit {} of {units}", p.id, p.unit));
        }
        let low: Vec<f64> = mean_m3s.iter().map(|m| m * rules.low_flow_ratio).collect();
        let fleet = Fleet::new(&plants, mean_m3s, &low, &defaults);
        let reference = fleet.clone();
        let own = plants
            .iter()
            .map(|p| own.get(p.unit).copied().unwrap_or(true))
            .collect();
        let player_share = vec![0.0; plants.len()];
        Ok(Self {
            defaults,
            rules,
            mean_m3s: mean_m3s.to_vec(),
            national,
            country,
            historic: plants.len(),
            fleet,
            reference,
            player: Vec::new(),
            own,
            player_share,
            last: None,
            daily: HydroDaily::default(),
            history: Vec::new(),
        })
    }

    /// Moves the own stores of the plants into synthetic reservoirs for the basin (hydropower
    /// storage round): `keep(unit)` true where the unit has no water body yet. Returns the
    /// reservoirs to attach; clears the stores of both fleets.
    pub fn take_own_stores(
        &mut self,
        keep: impl Fn(usize) -> bool + Copy,
    ) -> Vec<upstream_sim::hydropower::SyntheticStore> {
        let out = self.fleet.take_own_stores(&self.defaults, keep);
        let _ = self.reference.take_own_stores(&self.defaults, keep);
        out
    }

    /// Mean outflow of `unit` that the plants are sized against, m3/s.
    pub fn mean_m3s(&self, unit: usize) -> f64 {
        self.mean_m3s.get(unit).copied().unwrap_or(0.0)
    }

    /// Water in the own stores of the game's fleet, m3.
    pub fn own_store_m3(&self) -> f64 {
        self.fleet.store_m3()
    }

    /// The plants of the game's fleet (package plants first, then the player's).
    pub fn plants(&self) -> &[upstream_sim::hydropower::ResolvedPlant] {
        &self.fleet.plants
    }

    /// Adds a plant the player built (project `uid`) on `unit`: a run-of-river plant of
    /// `capacity_mw` whose design flow follows the unit's mean flow, or, for an upgrade, more
    /// capacity and design flow on the largest plant of the unit.
    pub fn add_player_plant(
        &mut self,
        uid: u32,
        unit: usize,
        capacity_mw: f64,
        upgrade: bool,
        own: bool,
    ) {
        let mean_m3s = self.mean_m3s(unit);
        if upgrade
            && let Some(i) = (0..self.fleet.plants.len())
                .filter(|&i| self.fleet.plants[i].plant.unit == unit)
                .max_by(|&a, &b| {
                    self.fleet.plants[a]
                        .plant
                        .capacity_mw
                        .total_cmp(&self.fleet.plants[b].plant.capacity_mw)
                })
        {
            let p = &mut self.fleet.plants[i];
            let old = p.plant.capacity_mw.max(1e-9);
            let new = old + capacity_mw;
            p.plant.capacity_mw = new;
            p.design_flow_m3s *= new / old;
            let built = self.player_share[i] * old + capacity_mw;
            self.player_share[i] = (built / new).min(1.0);
            self.player.push((uid, i));
            return;
        }
        let plant = Plant {
            id: format!("player-{uid}"),
            name: format!("New plant {uid}"),
            kind: PlantKind::RunOfRiver,
            river: String::new(),
            source: "player".into(),
            unit,
            inflow_share: 1.0,
            year: None,
            capacity_mw,
            head_m: None,
            design_flow_m3s: None,
            efficiency: None,
            diversion: true,
            waterbody: false,
            storage_m3: 0.0,
            pump_mw: 0.0,
            storage_mwh: 0.0,
            reported_gwh: None,
            full_load_hours: None,
            national_share: 1.0,
            intake_unit: None,
            catchment_km2: None,
        };
        let r = plant.resolve(
            mean_m3s,
            mean_m3s * self.rules.low_flow_ratio,
            &self.defaults,
        );
        self.fleet.push(r, &self.defaults);
        self.own.push(own);
        self.player_share.push(1.0);
        self.player.push((uid, self.fleet.plants.len() - 1));
    }

    /// Takes a plant or an upgrade the player built (project `uid`) out of the fleet again: a new
    /// plant no longer operates (its place stays, the others keep theirs), an upgraded one returns
    /// to its earlier capacity and design flow.
    pub fn remove_player_plant(&mut self, uid: u32, capacity_mw: f64, upgrade: bool) {
        let Some(k) = self.player.iter().position(|(u, _)| *u == uid) else {
            return;
        };
        let i = self.player.remove(k).1;
        let p = &mut self.fleet.plants[i];
        let now = p.plant.capacity_mw;
        let old = now - capacity_mw;
        if upgrade && old > 1e-6 {
            p.plant.capacity_mw = old;
            p.design_flow_m3s *= old / now;
            let built = (self.player_share[i] * now - capacity_mw).max(0.0);
            self.player_share[i] = (built / old).min(1.0);
        } else {
            p.plant.year = Some(i32::MAX);
            p.plant.capacity_mw = 0.0;
        }
    }

    /// Output of the plants the player built in the season `s`, by unit, GWh (national share). An upgraded plant counts with the
    /// share the player added; the sum is `HydroSeason::player_gwh`.
    pub fn player_output(&self, s: &HydroSeason) -> Vec<(usize, f64)> {
        let mut out: Vec<(usize, f64)> = self
            .fleet
            .plants
            .iter()
            .zip(&s.plants)
            .zip(&self.player_share)
            .filter(|(_, built)| **built > 0.0)
            .map(|((p, x), built)| {
                (
                    p.plant.unit,
                    x.energy_mwh * built * p.plant.national_share / 1000.0,
                )
            })
            .collect();
        // The share is that of today: a plant upgraded since then is brought back to the sum of the season.
        let sum: f64 = out.iter().map(|x| x.1).sum();
        if sum > 0.0 {
            out.iter_mut().for_each(|x| x.1 *= s.player_gwh / sum);
        }
        out
    }

    fn national_at(&self, year: i32, season: usize) -> (f64, f64) {
        if let Some(r) = self
            .national
            .iter()
            .find(|r| r.year == year && r.season == season)
        {
            return (r.total_gwh, r.small_gwh);
        }
        let last = self.national.iter().map(|r| r.year).max().unwrap_or(year);
        let rows: Vec<&NationalRow> = self
            .national
            .iter()
            .filter(|r| r.season == season && r.year > last - 20)
            .collect();
        if rows.is_empty() {
            return (0.0, 0.0);
        }
        let n = rows.len() as f64;
        (
            rows.iter().map(|r| r.total_gwh).sum::<f64>() / n,
            rows.iter().map(|r| r.small_gwh).sum::<f64>() / n,
        )
    }

    /// Steps both fleets over the season's days (`daily_unit_outflow_m3s` from `start`) and
    /// returns the season's hydropower; `residual_level` and `peaking_level` are the effective
    /// levels of the two laws.
    pub fn step_season(
        &mut self,
        year: i32,
        season: usize,
        start: Date,
        daily_unit_outflow_m3s: &[Vec<f64>],
        residual_level: f64,
        peaking_level: f64,
    ) -> HydroSeason {
        let op = self
            .rules
            .operation(residual_level, peaking_level, self.defaults.ratio_good);
        let none = Operation::default();
        let n = self.fleet.plants.len();
        let mut plants = vec![PlantSeason::default(); n];
        let (mut e_hist, mut e_ref, mut peak_game, mut peak_ref) = (0.0, 0.0, 0.0, 0.0);
        let (mut package, mut package_ref, mut player) = (0.0, 0.0, 0.0);
        let (mut poor, mut affected, mut good, mut total) = (0usize, 0usize, 0usize, 0usize);
        let mut daily = HydroDaily::default();
        let mut date = start;
        for flows in daily_unit_outflow_m3s {
            // Run of river and storage, with the levers and of the reference, MWh.
            let mut day = [[0.0f64; 2]; 2];
            let doy = date.day_of_year();
            let game = self.fleet.step(date.year, doy, flows, &op);
            let reference = self.reference.step(date.year, doy, flows, &none);
            for (i, d) in game.plants.iter().enumerate() {
                let p = &self.fleet.plants[i];
                if !p.plant.operating(date.year) {
                    continue;
                }
                let share = p.plant.national_share;
                let ps = &mut plants[i];
                ps.energy_mwh += d.energy_mwh;
                ps.turbine_m3s += d.turbine_m3s;
                ps.residual_m3s += d.residual_m3s;
                ps.peak_ratio += d.peak_ratio.min(1e3);
                ps.peak_m3s += d.peak_m3s;
                ps.base_m3s += d.base_m3s;
                ps.days += 1;
                if p.plant.diversion && p.plant.kind == PlantKind::RunOfRiver {
                    ps.residual_daily.push(d.residual_m3s);
                }
                package += d.energy_mwh * share / 1000.0;
                let store = usize::from(p.plant.kind.stores());
                day[0][store] += d.energy_mwh * share;
                let built = self.player_share.get(i).copied().unwrap_or(0.0);
                player += d.energy_mwh * built * share / 1000.0;
                let diversion = p.plant.diversion && p.plant.kind == PlantKind::RunOfRiver;
                let poor_day = if diversion {
                    d.residual_m3s < 0.1 * p.mean_flow_m3s
                } else if p.plant.kind.stores() {
                    d.peak_ratio > self.defaults.ratio_poor
                } else {
                    false
                };
                if poor_day {
                    ps.poor_days += 1;
                }
                if self.own.get(i).copied().unwrap_or(true) && (diversion || p.plant.kind.stores())
                {
                    affected += 1;
                    poor += usize::from(poor_day);
                    if diversion {
                        total += 1;
                        good += usize::from(!poor_day);
                    }
                }
                if i < self.historic && i < reference.plants.len() {
                    let r = &reference.plants[i];
                    e_hist += d.energy_mwh * (1.0 - built);
                    e_ref += r.energy_mwh;
                    peak_game += d.energy_mwh * d.peak_share;
                    peak_ref += r.energy_mwh * r.peak_share;
                    package_ref += r.energy_mwh * share / 1000.0;
                    day[1][store] += r.energy_mwh * share;
                }
            }
            daily.river_mwh.push(day[0][0]);
            daily.storage_mwh.push(day[0][1]);
            daily.river_ref_mwh.push(day[1][0]);
            daily.storage_ref_mwh.push(day[1][1]);
            date = date.next_day();
        }
        for ps in &mut plants {
            if ps.days > 0 {
                let d = ps.days as f64;
                ps.turbine_m3s /= d;
                ps.residual_m3s /= d;
                ps.peak_ratio /= d;
                ps.peak_m3s /= d;
                ps.base_m3s /= d;
            } else {
                ps.peak_ratio = 1.0;
            }
        }
        let (national_total, small) = self.national_at(year, season);
        let law_cut = 1.0 - self.rules.rest_loss_at_strict * residual_level.clamp(0.0, 1.0);
        let (rest_ref, small_part) = if self.country {
            (0.0, small)
        } else {
            ((national_total - package_ref).max(0.0), 0.0)
        };
        let rest = rest_ref * law_cut;
        let small_gwh = small_part * law_cut;
        spread(&mut daily.river_mwh, (rest + small_gwh) * 1000.0);
        spread(&mut daily.river_ref_mwh, (rest_ref + small_part) * 1000.0);
        self.daily = daily;
        let peak_shift = ((peak_ref - peak_game) / 1000.0).max(0.0);
        let loss = if e_ref > 0.0 {
            ((1.0 - e_hist / e_ref) + self.rules.peak_value_weight * peak_shift * 1000.0 / e_ref)
                .max(0.0)
        } else {
            0.0
        };
        let s = HydroSeason {
            year,
            season,
            plants,
            national_gwh: package + small_gwh + rest,
            national_ref_gwh: package_ref + small_part + rest_ref,
            package_gwh: package,
            small_gwh,
            rest_gwh: rest,
            player_gwh: player,
            river_stress: if affected > 0 {
                poor as f64 / affected as f64
            } else {
                0.0
            },
            loss_share: loss.min(1.0),
            peak_shift_gwh: peak_shift,
            ecology_good: good,
            ecology_total: total,
        };
        self.last = Some(s.clone());
        self.history.push(s.clone());
        s
    }
}

/// Plants linked to a reservoir that the package lacks get their own store back (full-load
/// hours of the defaults, `Plant::resolve`).
fn unlink_missing(plants: &mut [Plant], reservoir_units: &[usize]) {
    for p in plants.iter_mut().filter(|p| p.waterbody) {
        if !reservoir_units.contains(&p.intake()) {
            p.waterbody = false;
            p.intake_unit = None;
            p.inflow_share = p.inflow_share.clamp(1e-6, 1.0);
        }
    }
}

fn parse_national(text: &str) -> Result<Vec<NationalRow>, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(header) = lines.next() else {
        return Ok(Vec::new());
    };
    let h: Vec<&str> = header.split(',').map(str::trim).collect();
    let col = |n: &str| {
        h.iter()
            .position(|x| *x == n)
            .ok_or(format!("hydropower_national.csv: no column {n}"))
    };
    let (y, s, t, sm) = (
        col("year")?,
        col("season")?,
        col("total_gwh")?,
        col("small_hydro_gwh")?,
    );
    lines
        .map(|l| {
            let f: Vec<&str> = l.split(',').map(str::trim).collect();
            let v = |i: usize| -> Result<f64, String> {
                f.get(i)
                    .and_then(|x| x.parse().ok())
                    .ok_or(format!("hydropower_national.csv: bad line {l:?}"))
            };
            Ok(NationalRow {
                year: v(y)? as i32,
                season: v(s)? as usize,
                total_gwh: v(t)?,
                small_gwh: v(sm)?,
            })
        })
        .collect()
}

upstream_sim::snapshot! { Hydro {
    saved {
        #[serde(default)] mean_m3s: Vec<f64>,
        fleet: Fleet,
        reference: Fleet,
        player: Vec<(u32, usize)>,
        player_share: Vec<f64>,
        last: Option<HydroSeason>,
        history: Vec<HydroSeason>,
    }
    fixed { defaults, rules, national, country, historic, own }
    runtime { daily }
} }

#[cfg(test)]
mod tests {
    use super::*;

    fn layers() -> String {
        std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../regions/common/hydropower.toml"
        ))
        .unwrap()
    }

    fn plant(kind: PlantKind, unit: usize) -> Plant {
        Plant {
            id: format!("p{unit}"),
            name: "Test".into(),
            kind,
            river: String::new(),
            source: "test".into(),
            unit,
            inflow_share: 1.0,
            year: None,
            capacity_mw: 20.0,
            head_m: Some(30.0),
            design_flow_m3s: None,
            efficiency: None,
            diversion: true,
            waterbody: false,
            storage_m3: 0.0,
            pump_mw: 0.0,
            storage_mwh: 0.0,
            reported_gwh: None,
            full_load_hours: None,
            national_share: 1.0,
            intake_unit: None,
            catchment_km2: None,
        }
    }

    fn start() -> Date {
        Date {
            year: 2001,
            month: 6,
            day: 1,
        }
    }

    #[test]
    fn the_laws_cost_generation_and_ease_the_rivers() {
        let l = layers();
        let national = vec![NationalRow {
            year: 2001,
            season: 2,
            total_gwh: 10_000.0,
            small_gwh: 1_000.0,
        }];
        let plants = vec![plant(PlantKind::RunOfRiver, 0), {
            let mut p = plant(PlantKind::Storage, 1);
            p.head_m = Some(600.0);
            p
        }];
        let mut h =
            Hydro::new(&[&l], plants, national, &[60.0, 20.0], &[true, true], false).unwrap();
        // A dry summer: 92 days at a low flow.
        let days: Vec<Vec<f64>> = (0..92).map(|d| vec![8.0 + 0.05 * d as f64, 6.0]).collect();
        let free = h.clone().step_season(2001, 2, start(), &days, 0.0, 0.0);
        let strict = h.step_season(2001, 2, start(), &days, 1.0, 1.0);
        assert!(strict.package_gwh < free.package_gwh);
        assert!(strict.loss_share > 0.0 && free.loss_share.abs() < 1e-12);
        assert!(strict.river_stress < free.river_stress);
        assert!(strict.ecology_good >= free.ecology_good);
        assert!(strict.peak_shift_gwh > 0.0 && free.peak_shift_gwh == 0.0);
        // The rest of the country follows the national series, cut by the strict law.
        let rules = &h.rules;
        assert!((free.rest_gwh - (10_000.0 - free.package_gwh)).abs() < 1e-6);
        assert!(strict.rest_gwh < free.rest_gwh * (1.0 - 0.5 * rules.rest_loss_at_strict));
        assert_eq!(free.national_gwh, free.national_ref_gwh);
    }

    #[test]
    fn a_new_plant_adds_output_for_the_player() {
        let l = layers();
        let mut h = Hydro::new(&[&l], Vec::new(), Vec::new(), &[100.0], &[true], true).unwrap();
        let days: Vec<Vec<f64>> = (0..92).map(|_| vec![100.0]).collect();
        let before = h.clone().step_season(2030, 2, start(), &days, 0.0, 0.0);
        assert_eq!(before.national_gwh, 0.0);
        h.add_player_plant(7, 0, 30.0, false, true);
        let after = h.step_season(2030, 2, start(), &days, 0.0, 0.0);
        assert!(after.player_gwh > 0.0);
        assert!((after.player_gwh - after.national_gwh).abs() < 1e-9);
        assert_eq!(after.national_ref_gwh, 0.0);
        // At the mean flow, below the design flow, the plant runs below its capacity.
        assert!(after.player_gwh < 30.0 * 24.0 * 92.0 / 1000.0);
    }

    #[test]
    fn plants_without_their_reservoir_keep_an_own_store() {
        let mut p = plant(PlantKind::Storage, 2);
        p.waterbody = true;
        p.intake_unit = Some(5);
        let mut list = vec![p.clone(), p];
        list[1].intake_unit = Some(7);
        unlink_missing(&mut list, &[5]);
        assert!(list[0].waterbody && list[0].intake_unit == Some(5));
        assert!(!list[1].waterbody && list[1].intake_unit.is_none());
    }

    #[test]
    fn peaking_levels_map_from_none_to_good_status() {
        let l = layers();
        let r = HydroRules::parse(&[&l]).unwrap();
        assert_eq!(r.operation(0.0, 0.0, 3.0).peaking_limit, None);
        let full = r.operation(0.0, 1.0, 3.0).peaking_limit.unwrap();
        assert!((full - 3.0).abs() < 1e-9);
        let half = r.operation(0.0, 0.5, 3.0).peaking_limit.unwrap();
        assert!(half > 3.0 && half < r.ratio_none);
        let res = r.operation(0.5, 0.0, 3.0).residual;
        assert!((res.low_fraction - 0.5 * r.residual_strict.low_fraction).abs() < 1e-12);
    }
}
