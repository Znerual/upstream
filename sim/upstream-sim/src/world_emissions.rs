//! World emissions bookkeeping and the yearly climate run.
//!
//! The game sums the emissions of the world each year and advances [`crate::fair::Fair`] by one
//! year. The world total is a scenario baseline (a table of annual emissions, for example an SSP
//! pathway, an input) plus the deviations of named sources, the player's country and AI countries:
//!
//! ```text
//! E_gas(y) = B_gas(y) (1 + sum_s share_s weight_s (index_s(y) - 1))        gas = CO2, CH4, N2O
//! ```
//!
//! `share_s` is the source's share of the world baseline emissions, `index_s(y)` its emissions
//! relative to that baseline at the campaign start (1 = unchanged, the `emissions_index` of the
//! season summary), `weight_s` an optional game amplification (1 = realistic). A small country
//! cannot move the global climate: with a realistic share of 0.2 % even a complete phase-out
//! changes the global temperature in 2100 by about 0.005 K, so a game that wants the player's decisions
//! to matter sets `weight > 1` (or models the world's reaction to the pledge through AI countries); the
//! default for the player is 1. The aggregated forcing of aerosols, ozone and other gases
//! (`other_erf_wm2`) is taken from the baseline unchanged.
//!
//! # Time convention
//!
//! Year `y` is simulated once, `advance` runs the emissions of the next unsimulated year and
//! stores the temperature of the end of year `y` as the global temperature of `y` (the convention
//! of the validation runs against RCMIP). Changes of an index made for year `y` act from `y` on;
//! simulated years are never recomputed (design 5.1). Years before the campaign start run on the
//! baseline alone: the history is fixed.
//!
//! # How the game feeds it
//!
//! 1. At campaign start: `ClimateEngine::new(params, ledger, start_year)` runs the history to
//!    `start_year - 1`.
//! 2. At the end of each game year, per source: `ledger.set_index(source, year, index)` with the
//!    year's emissions index (the player: `SeasonSummary::emissions_index` averaged over the four
//!    seasons; AI countries: their model's index, for example following the pledges of the last
//!    summit). A pledge (`Pledge::target_index`) only becomes an emission change through the
//!    seasons that follow it, so a summit has no immediate effect on the climate.
//! 3. `engine.advance()` once per game year, then `engine.fill(&mut global_warming)` to update the
//!    warming signal of [`crate::climate_delta`].
//! 4. Previews: [`ClimateEngine::preview`] runs a copy to a horizon with a hypothetical ledger.
//!
//! Units: GtCO2, Mt CH4, Mt N2O per year; temperature in K relative to 1850-1900 when the history
//! covers 1850-1900, else relative to the start of the run.

use std::collections::BTreeMap;

use crate::fair::{Emissions, Fair, GlobalState, Params};

/// Annual world emissions of a scenario (history and projection), the baseline of the ledger.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ScenarioTable {
    rows: BTreeMap<i32, Emissions>,
    /// Optional column `aerosol_erf_wm2`: the aerosol part of `other_erf_wm2`, W m-2, which
    /// [`ScenarioTable::with_aerosol_scale`] can scale (the climate response fit of the game).
    aerosol: BTreeMap<i32, f64>,
}

impl ScenarioTable {
    /// Repeats the last year's values up to `year`.
    fn hold_until(&mut self, year: i32) {
        let last = self.last_year();
        let (row, aerosol) = (
            self.rows.get(&last).copied(),
            self.aerosol.get(&last).copied(),
        );
        for y in last + 1..=year {
            if let Some(r) = row {
                self.rows.insert(y, r);
            }
            if let Some(a) = aerosol {
                self.aerosol.insert(y, a);
            }
        }
    }

    /// Parses a CSV with a header row containing the columns `year`, `co2_gtco2`, `ch4_mt`,
    /// `n2o_mt` and `other_erf_wm2`, and optionally `aerosol_erf_wm2` (other columns and `#`
    /// comment lines are ignored).
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut columns: Option<[usize; 5]> = None;
        let mut aerosol_column = None;
        let mut aerosol = BTreeMap::new();
        let mut rows = BTreeMap::new();
        for (i, line) in text.lines().enumerate() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split(',').map(str::trim).collect();
            let Some(cols) = columns else {
                let find = |name: &str| {
                    fields
                        .iter()
                        .position(|f| *f == name)
                        .ok_or_else(|| format!("scenario table has no column {name:?}"))
                };
                aerosol_column = fields.iter().position(|f| *f == "aerosol_erf_wm2");
                columns = Some([
                    find("year")?,
                    find("co2_gtco2")?,
                    find("ch4_mt")?,
                    find("n2o_mt")?,
                    find("other_erf_wm2")?,
                ]);
                continue;
            };
            let num = |k: usize| {
                fields
                    .get(cols[k])
                    .and_then(|v| v.parse::<f64>().ok())
                    .ok_or_else(|| format!("scenario table line {}: bad value", i + 1))
            };
            if let Some(c) = aerosol_column {
                let v = fields
                    .get(c)
                    .and_then(|v| v.parse::<f64>().ok())
                    .ok_or_else(|| format!("scenario table line {}: bad aerosol value", i + 1))?;
                aerosol.insert(num(0)? as i32, v);
            }
            rows.insert(
                num(0)? as i32,
                Emissions {
                    co2_gtco2: num(1)?,
                    ch4_mt: num(2)?,
                    n2o_mt: num(3)?,
                    other_erf_wm2: num(4)?,
                },
            );
        }
        if rows.is_empty() {
            return Err("empty scenario table".into());
        }
        Ok(Self { rows, aerosol })
    }

    /// The table with the aerosol forcing multiplied by `scale`: `other_erf` changes by
    /// `(scale - 1) * aerosol`. A table without the aerosol column is returned unchanged.
    pub fn with_aerosol_scale(&self, scale: f64) -> Self {
        let mut t = self.clone();
        for (y, a) in &self.aerosol {
            if let Some(e) = t.rows.get_mut(y) {
                e.other_erf_wm2 += (scale - 1.0) * a;
            }
        }
        t
    }

    pub fn get(&self, year: i32) -> Option<Emissions> {
        self.rows.get(&year).copied()
    }

    pub fn first_year(&self) -> i32 {
        *self.rows.keys().next().unwrap()
    }

    pub fn last_year(&self) -> i32 {
        *self.rows.keys().next_back().unwrap()
    }
}

/// A source of emission changes: the player's country or an AI country.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EmissionSource {
    pub id: String,
    /// Share of the world baseline emissions, 0 to 1.
    pub share: f64,
    /// Game amplification of the deviation, 1 = realistic.
    pub weight: f64,
}

/// World emissions per year: baseline plus the deviations of the sources.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct EmissionsLedger {
    baseline: ScenarioTable,
    sources: Vec<EmissionSource>,
    /// `index[(source, year)]`; missing entries mean 1 (baseline).
    index: BTreeMap<(usize, i32), f64>,
}

impl EmissionsLedger {
    pub fn new(baseline: ScenarioTable) -> Self {
        Self {
            baseline,
            sources: Vec::new(),
            index: BTreeMap::new(),
        }
    }

    /// Adds a source and returns its handle. Panics if the shares exceed 1 in total.
    pub fn add_source(&mut self, id: &str, share: f64, weight: f64) -> usize {
        assert!(
            (0.0..=1.0).contains(&share),
            "share must be between 0 and 1"
        );
        self.sources.push(EmissionSource {
            id: id.to_string(),
            share,
            weight,
        });
        let total: f64 = self.sources.iter().map(|s| s.share).sum();
        assert!(
            total <= 1.0 + 1e-9,
            "emission shares exceed the world total"
        );
        self.sources.len() - 1
    }

    pub fn source(&self, handle: usize) -> &EmissionSource {
        &self.sources[handle]
    }

    /// Emissions of `source` in `year` relative to its baseline, from the campaign start on.
    /// Indices below zero are not allowed (negative emissions of a source are not modelled).
    pub fn set_index(&mut self, source: usize, year: i32, index: f64) {
        assert!(source < self.sources.len(), "unknown source");
        self.index.insert((source, year), index.max(0.0));
    }

    pub fn index(&self, source: usize, year: i32) -> f64 {
        self.index.get(&(source, year)).copied().unwrap_or(1.0)
    }

    /// Extends the baseline to `year`: the years after its last one repeat its last values
    /// (constant emissions, an assumption for a run that goes on after the scenario).
    pub fn hold_baseline_until(&mut self, year: i32) {
        self.baseline.hold_until(year);
    }

    /// World emissions of `year`; `None` outside the baseline table.
    pub fn total(&self, year: i32) -> Option<Emissions> {
        let b = self.baseline.get(year)?;
        let factor = 1.0
            + self
                .sources
                .iter()
                .enumerate()
                .map(|(i, s)| s.share * s.weight * (self.index(i, year) - 1.0))
                .sum::<f64>();
        Some(Emissions {
            co2_gtco2: b.co2_gtco2 * factor,
            ch4_mt: b.ch4_mt * factor,
            n2o_mt: b.n2o_mt * factor,
            other_erf_wm2: b.other_erf_wm2,
        })
    }

    pub fn baseline(&self) -> &ScenarioTable {
        &self.baseline
    }
}

/// Parameters of `params` with the equilibrium climate sensitivity set to `ecs_k` (the surface
/// feedback `k_1` is scaled; the transient response changes accordingly). For difficulty levels
/// and the spread of a climate preview.
pub fn params_with_ecs(params: &Params, ecs_k: f64) -> Params {
    let mut p = params.clone();
    p.energy_balance.heat_transfer[0] = p.forcing_2co2() / ecs_k;
    p
}

/// The yearly climate run of the game.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ClimateEngine {
    fair: Fair,
    ledger: EmissionsLedger,
    next_year: i32,
    states: BTreeMap<i32, GlobalState>,
    offset_k: f64,
}

impl ClimateEngine {
    /// Runs the baseline from its first year to `start_year - 1` (the fixed history).
    pub fn new(params: Params, ledger: EmissionsLedger, start_year: i32) -> Result<Self, String> {
        let first = ledger.baseline().first_year();
        let mut engine = Self {
            fair: Fair::new(params),
            ledger,
            next_year: first,
            states: BTreeMap::new(),
            offset_k: 0.0,
        };
        while engine.next_year < start_year {
            engine.advance()?;
        }
        // Reference period of AR6: mean of 1850-1900 if the history covers it.
        let ref_years: Vec<f64> = (1850..=1900)
            .filter_map(|y| engine.states.get(&y).map(|s| s.temperature_k))
            .collect();
        if ref_years.len() == 51 {
            engine.offset_k = ref_years.iter().sum::<f64>() / 51.0;
        }
        Ok(engine)
    }

    /// The next year to be simulated.
    pub fn next_year(&self) -> i32 {
        self.next_year
    }

    pub fn ledger(&self) -> &EmissionsLedger {
        &self.ledger
    }

    pub fn ledger_mut(&mut self) -> &mut EmissionsLedger {
        &mut self.ledger
    }

    /// Simulates the next year with the ledger's emissions and returns its state.
    pub fn advance(&mut self) -> Result<GlobalState, String> {
        let year = self.next_year;
        let e = self
            .ledger
            .total(year)
            .ok_or_else(|| format!("no baseline emissions for {year}"))?;
        let state = self.fair.step_year(&e);
        self.states.insert(year, state);
        self.next_year += 1;
        Ok(state)
    }

    /// State at the end of a simulated `year`.
    pub fn state(&self, year: i32) -> Option<&GlobalState> {
        self.states.get(&year)
    }

    /// Global mean temperature of a simulated `year`, K above 1850-1900 (see the module docs).
    pub fn temperature_k(&self, year: i32) -> Option<f64> {
        self.states
            .get(&year)
            .map(|s| s.temperature_k - self.offset_k)
    }

    /// Copies the temperature of every simulated year into the warming signal of the game.
    pub fn fill(&self, warming: &mut crate::climate_delta::GlobalWarming) {
        for &y in self.states.keys() {
            warming.set_fair(y, self.temperature_k(y).unwrap());
        }
    }

    /// Temperature path of a copy of the run from the next year to `until` (inclusive) under
    /// `ledger` (a hypothetical ledger: it needs the same baseline); the run itself is unchanged.
    pub fn preview(&self, ledger: &EmissionsLedger, until: i32) -> Result<Vec<(i32, f64)>, String> {
        let mut fair = self.fair.clone();
        let mut out = Vec::new();
        for year in self.next_year..=until {
            let e = ledger
                .total(year)
                .ok_or_else(|| format!("no baseline emissions for {year}"))?;
            out.push((year, fair.step_year(&e).temperature_k - self.offset_k));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rcmip() -> ScenarioTable {
        ScenarioTable::parse(include_str!(
            "../tests/data/rcmip_v5_1_0_world_1750_2100.csv"
        ))
        .unwrap()
    }

    #[test]
    fn parses_the_bundled_scenario() {
        let t = rcmip();
        assert_eq!((t.first_year(), t.last_year()), (1750, 2100));
        assert!((t.get(2019).unwrap().co2_gtco2 - 40.0).abs() < 5.0);
        assert!(ScenarioTable::parse("year,co2\n1,2\n").is_err());
    }

    #[test]
    fn ledger_sums_baseline_and_deviations() {
        let mut ledger = EmissionsLedger::new(rcmip());
        let a = ledger.add_source("home", 0.25, 1.0);
        let b = ledger.add_source("other", 0.5, 2.0);
        let base = ledger.baseline().get(2030).unwrap();
        // Unset indices: baseline.
        assert_eq!(ledger.total(2030).unwrap(), base);
        ledger.set_index(a, 2030, 0.0); // home phases out completely
        ledger.set_index(b, 2030, 1.1); // other grows 10 %, game weight 2
        let t = ledger.total(2030).unwrap();
        let factor = 1.0 - 0.25 + 0.5 * 2.0 * 0.1;
        assert!((t.co2_gtco2 - base.co2_gtco2 * factor).abs() < 1e-9);
        assert!((t.ch4_mt - base.ch4_mt * factor).abs() < 1e-9);
        assert_eq!(t.other_erf_wm2, base.other_erf_wm2);
        assert!(ledger.total(2101).is_none());
    }

    #[test]
    fn engine_matches_the_fair_run_on_the_baseline() {
        // History to 2019, then the baseline: same temperatures as stepping Fair directly.
        let ledger = EmissionsLedger::new(rcmip());
        let mut engine = ClimateEngine::new(Params::default(), ledger.clone(), 2020).unwrap();
        let mut direct = Fair::default();
        let mut direct_states = BTreeMap::new();
        for y in 1750..=2060 {
            direct_states.insert(y, direct.step_year(&ledger.total(y).unwrap()));
        }
        assert_eq!(engine.next_year(), 2020);
        for _ in 2020..=2060 {
            engine.advance().unwrap();
        }
        for y in [1900, 2019, 2040, 2060] {
            assert!(
                (engine.state(y).unwrap().temperature_k - direct_states[&y].temperature_k).abs()
                    < 1e-12
            );
        }
        // Anomalies are relative to 1850-1900.
        let base: f64 = (1850..=1900)
            .map(|y| direct_states[&y].temperature_k)
            .sum::<f64>()
            / 51.0;
        assert!(
            (engine.temperature_k(2060).unwrap() - (direct_states[&2060].temperature_k - base))
                .abs()
                < 1e-12
        );
    }

    #[test]
    fn emission_cuts_lower_later_temperature_and_history_is_fixed() {
        let mut ledger = EmissionsLedger::new(rcmip());
        let world = ledger.add_source("world", 1.0, 1.0);
        let engine = ClimateEngine::new(Params::default(), ledger.clone(), 2025).unwrap();
        let t2024 = engine.temperature_k(2024).unwrap();
        for y in 2025..=2100 {
            ledger.set_index(world, y, 0.5);
        }
        let base = engine.preview(engine.ledger(), 2100).unwrap();
        let cut = engine.preview(&ledger, 2100).unwrap();
        let (b, c) = (base.last().unwrap().1, cut.last().unwrap().1);
        println!("2100 warming: baseline {b:.2} K, emissions halved from 2025 {c:.2} K");
        assert!(c < b - 0.3, "halved emissions give {c} against {b}");
        // The preview does not change the run, and the past stays.
        assert_eq!(engine.temperature_k(2024).unwrap(), t2024);
        assert_eq!(engine.next_year(), 2025);
        // Cutting acts only from the first changed year.
        assert!((cut[0].1 - base[0].1).abs() < 0.05);
    }

    #[test]
    fn ecs_variant_has_the_requested_sensitivity() {
        let p = params_with_ecs(&Params::default(), 4.5);
        assert!((p.ecs() - 4.5).abs() < 1e-9);
        let q = params_with_ecs(&Params::default(), 2.5);
        assert!(q.tcr() < p.tcr());
    }

    #[test]
    fn small_country_has_a_small_effect() {
        let mut ledger = EmissionsLedger::new(rcmip());
        let home = ledger.add_source("home", 0.002, 1.0);
        let engine = ClimateEngine::new(Params::default(), ledger.clone(), 2025).unwrap();
        for y in 2025..=2100 {
            ledger.set_index(home, y, 0.0);
        }
        let b = engine
            .preview(engine.ledger(), 2100)
            .unwrap()
            .last()
            .unwrap()
            .1;
        let c = engine.preview(&ledger, 2100).unwrap().last().unwrap().1;
        println!(
            "2100: complete phase-out of a 0.2 % source changes warming by {:.4} K",
            b - c
        );
        assert!(b - c > 0.0 && b - c < 0.02);
    }

    #[test]
    fn aerosol_scale_changes_only_the_aerosol_part_of_the_other_forcing() {
        let text = "year,co2_gtco2,ch4_mt,n2o_mt,other_erf_wm2,aerosol_erf_wm2\n2000,30,300,8,-0.5,-1.0\n2001,31,301,8,-0.6,-1.2\n";
        let t = ScenarioTable::parse(text).unwrap();
        let half = t.with_aerosol_scale(0.5);
        assert!((half.get(2000).unwrap().other_erf_wm2 - 0.0).abs() < 1e-12);
        assert!((half.get(2001).unwrap().other_erf_wm2 - 0.0).abs() < 1e-12);
        assert_eq!(half.get(2000).unwrap().co2_gtco2, 30.0);
        let same = t.with_aerosol_scale(1.0);
        assert_eq!(same.get(2001), t.get(2001));
        // A table without the column is unchanged.
        let plain =
            ScenarioTable::parse("year,co2_gtco2,ch4_mt,n2o_mt,other_erf_wm2\n2000,1,1,1,-0.5\n")
                .unwrap();
        assert_eq!(plain.with_aerosol_scale(0.1).get(2000), plain.get(2000));
    }
}
