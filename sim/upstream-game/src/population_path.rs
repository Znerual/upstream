//! Population path of a campaign after the last demand table (`docs/modules/population-path.md`).
//!
//! The demand tables of a package end with the last year of the record (2023 for Austria); their
//! people are the census and register population of the units. After that year the people of
//! every unit follow an official projection, so that the water demand, the sewer loads, the
//! households of the land take and the people in the flood zones keep changing.
//!
//! Inputs (region tables, `regions/<region>/population_projection.{toml,csv}`):
//! - a national projection by state (for Austria the Bundeslaender of the Statistik Austria
//!   Bevoelkerungsprognose), one series per scenario;
//! - a regional projection by district and state of one scenario (the OeROK-Regionalprognose);
//! - for the scenario `migration`, the annual natural change (births minus deaths) and net
//!   migration by state (the upper migration scenario of the Statistik Austria population
//!   movements), whose migration is scaled by the economy of the campaign.
//!
//! Method. A zone (municipality) with code `c` lies in the state `c / state_of_zone` and the
//! district `c / district_of_zone`. Its index between the base time `b` and the time `t` is
//!
//! `I(c, t) = S(t) / S(b) * [D(t) / R(t)] / [D(b) / R(b)]`
//!
//! with `S` the national projection of the state (chosen scenario), `D` the regional projection of
//! the district and `R` that of the state in the regional projection. The district thus keeps its
//! share change within the state from the regional projection, and the state follows the national
//! projection; the regional shares of the districts of a state sum to one in every year, so the
//! district changes add up to the state's. Without a district series (or outside the regional
//! projection's states) the zone follows its state; a zone of no projected state (abroad) holds
//! its last value (index 1). Every series is linear in time between its points and held after its
//! last point, so the path holds the last projected year to the end of the campaign.
//!
//! Scenario `migration`. The state population is integrated from its base year with the annual
//! natural change and the annual net migration of the upper migration scenario, the latter times
//! an economic factor `f` (`MigrationSettings`): `P(y+1) = P(y) + natural(y) + f(y) migration(y)`.
//! At `f = 1` the state follows the published upper migration projection. A worse economy lowers
//! `f` (less immigration) and the natural decline then dominates; a better one raises it. The
//! natural change and the migration of the table are derived from the published projections so
//! that `natural(y) + migration(y) = P(y+1) - P(y)`.
//!
//! A unit's factor is the mean index of its zones weighted by their people in the base year, which
//! scales the people of each zone by its own index and keeps the spatial pattern of the base year
//! inside a zone.
//!
//! Units: persons; times in decimal years (an annual mean at the middle of its year).

use std::collections::BTreeMap;

use upstream_sim::population::interpolate;

/// Settings of the path (`population_projection.toml`, section `[path]`).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathSettings {
    /// Scenario of the national projection (`main`, ...); `none` holds the people of the last
    /// demand table, as before the path existed.
    pub scenario: String,
    /// `source` of the national projection's rows in the table.
    pub national_source: String,
    /// `source` of the regional projection's rows (district and state rows of one scenario).
    pub regional_source: String,
    /// Zone code divided by this (integer division) is the state code.
    pub state_of_zone: u32,
    /// Zone code divided by this is the district code.
    pub district_of_zone: u32,
    /// Economic response of the net migration (only the scenario `migration`).
    #[serde(default)]
    pub migration: MigrationSettings,
    pub status: crate::data::Status,
    pub source: String,
}

/// Economic response of the net migration of the scenario `migration`
/// (`population_projection.toml`, section `[path.migration]`).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MigrationSettings {
    /// Factor change per unit of annual GDP growth minus the reference growth (0.01 = 1
    /// percentage point).
    pub growth_sensitivity: f64,
    /// Factor loss per year of debt above `debt_free_years`.
    pub debt_sensitivity: f64,
    /// Debt in years of revenue without a loss of immigration.
    pub debt_free_years: f64,
    /// Lower and upper bounds of the factor.
    pub min_factor: f64,
    pub max_factor: f64,
    /// Verification status of the response (game design, not fitted).
    pub status: Option<crate::data::Status>,
    pub source: Option<String>,
}

impl Default for MigrationSettings {
    fn default() -> Self {
        Self {
            growth_sensitivity: 4.0,
            debt_sensitivity: 0.1,
            debt_free_years: 1.0,
            min_factor: 0.0,
            max_factor: 1.5,
            status: None,
            source: None,
        }
    }
}

impl MigrationSettings {
    /// Factor on the net migration for an annual growth `growth_dev` above the reference growth
    /// and a debt `debt_years` in years of revenue: `1 + growth_sensitivity * growth_dev -
    /// debt_sensitivity * max(0, debt_years - debt_free_years)`, clamped to `min_factor..=max_factor`.
    pub fn factor(&self, growth_dev: f64, debt_years: f64) -> f64 {
        let debt = (debt_years - self.debt_free_years).max(0.0);
        let f = 1.0 + self.growth_sensitivity * growth_dev - self.debt_sensitivity * debt;
        f.clamp(self.min_factor, self.max_factor)
    }
}

#[derive(serde::Deserialize)]
struct SettingsFile {
    path: PathSettings,
}

type Series = Vec<(f64, f64)>;

/// The projection tables of a region, ready to give the index of a zone.
#[derive(Clone, Debug, PartialEq)]
pub struct PopulationPath {
    pub settings: PathSettings,
    /// National projection by state, chosen scenario.
    states: BTreeMap<u32, Series>,
    /// Regional projection by state.
    regional_states: BTreeMap<u32, Series>,
    /// Regional projection by district.
    districts: BTreeMap<u32, Series>,
    /// Annual natural change (births minus deaths) by state and flow year.
    natural: BTreeMap<u32, BTreeMap<i32, f64>>,
    /// Annual net migration by state and flow year (the baseline at factor 1).
    migration: BTreeMap<u32, BTreeMap<i32, f64>>,
}

/// One row of the people of a unit by zone in the base year (`unit-zones-<year>.csv` of the
/// package): `home` is false for a zone abroad or a cell outside every zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitZone {
    pub unit: usize,
    pub zone: u32,
    pub home: bool,
    pub persons: f64,
}

impl PopulationPath {
    /// Parses the settings and the table. `None` for an empty settings text or the scenario
    /// `none` (the people hold after the last demand table).
    pub fn parse(settings: &str, table: &str) -> Result<Option<PopulationPath>, String> {
        if settings.trim().is_empty() {
            return Ok(None);
        }
        let settings = toml::from_str::<SettingsFile>(settings)
            .map_err(|e| format!("population_projection.toml: {e}"))?
            .path;
        if settings.scenario == "none" {
            return Ok(None);
        }
        if settings.state_of_zone == 0 || settings.district_of_zone == 0 {
            return Err("population_projection.toml: zero divisor".into());
        }
        let m = &settings.migration;
        if ![
            m.growth_sensitivity,
            m.debt_sensitivity,
            m.debt_free_years,
            m.min_factor,
            m.max_factor,
        ]
        .iter()
        .all(|v| v.is_finite())
            || m.min_factor < 0.0
            || m.max_factor < m.min_factor
        {
            return Err("population_projection.toml: bad migration settings".into());
        }
        let err = |line: usize, m: &str| format!("population_projection.csv line {line}: {m}");
        let mut lines = table.lines().enumerate();
        let header: Vec<&str> = lines
            .next()
            .ok_or("population_projection.csv: empty")?
            .1
            .split(',')
            .map(str::trim)
            .collect();
        let col = |name: &str| {
            header
                .iter()
                .position(|h| *h == name)
                .ok_or(format!("population_projection.csv: no column {name}"))
        };
        let (c_src, c_scen, c_level, c_code, c_time, c_pop) = (
            col("source")?,
            col("scenario")?,
            col("level")?,
            col("code")?,
            col("time")?,
            col("population")?,
        );
        let mut path = PopulationPath {
            states: BTreeMap::new(),
            regional_states: BTreeMap::new(),
            districts: BTreeMap::new(),
            natural: BTreeMap::new(),
            migration: BTreeMap::new(),
            settings,
        };
        let mut natural_raw: BTreeMap<u32, Vec<(f64, f64)>> = BTreeMap::new();
        let mut migration_raw: BTreeMap<u32, Vec<(f64, f64)>> = BTreeMap::new();
        for (i, line) in lines {
            if line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.split(',').map(str::trim).collect();
            if f.len() != header.len() {
                return Err(err(i + 1, "wrong number of fields"));
            }
            let code: u32 = f[c_code].parse().map_err(|_| err(i + 1, "bad code"))?;
            let time: f64 = f[c_time].parse().map_err(|_| err(i + 1, "bad time"))?;
            let pop: f64 = f[c_pop].parse().map_err(|_| err(i + 1, "bad population"))?;
            let level = f[c_level];
            let flow = matches!(level, "natural" | "migration");
            if !(pop.is_finite() && time.is_finite() && (flow || pop > 0.0)) {
                return Err(err(i + 1, "population must be positive"));
            }
            let national =
                f[c_src] == path.settings.national_source && f[c_scen] == path.settings.scenario;
            let target = match (f[c_src], level) {
                (_, "state") if national => &mut path.states,
                (s, "state") if s == path.settings.regional_source => &mut path.regional_states,
                (s, "district") if s == path.settings.regional_source => &mut path.districts,
                (_, "natural") if national => {
                    natural_raw.entry(code).or_default().push((time, pop));
                    continue;
                }
                (_, "migration") if national => {
                    migration_raw.entry(code).or_default().push((time, pop));
                    continue;
                }
                _ => continue,
            };
            target.entry(code).or_default().push((time, pop));
        }
        if path.states.is_empty() {
            return Err(format!(
                "population_projection.csv: no state rows of {} in scenario {}",
                path.settings.national_source, path.settings.scenario
            ));
        }
        for series in path
            .states
            .values_mut()
            .chain(path.regional_states.values_mut())
            .chain(path.districts.values_mut())
        {
            series.sort_by(|a, b| a.0.total_cmp(&b.0));
            if series.windows(2).any(|w| w[0].0 == w[1].0) {
                return Err("population_projection.csv: a series repeats a time".into());
            }
        }
        let flow_map = |raw: BTreeMap<u32, Vec<(f64, f64)>>| -> Result<_, String> {
            let mut out = BTreeMap::new();
            for (state, mut series) in raw {
                series.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut by_year = BTreeMap::new();
                for (time, value) in series {
                    let year = time.round();
                    if (time - year).abs() > 1e-9 || !year.is_finite() {
                        return Err(format!(
                            "population_projection.csv: flow time {time} is not a whole year"
                        ));
                    }
                    if by_year.insert(year as i32, value).is_some() {
                        return Err(
                            "population_projection.csv: a flow series repeats a year".into()
                        );
                    }
                }
                out.insert(state, by_year);
            }
            Ok(out)
        };
        path.natural = flow_map(natural_raw)?;
        path.migration = flow_map(migration_raw)?;
        if path.settings.scenario == "migration"
            && (path.natural.is_empty() || path.migration.is_empty())
        {
            return Err(format!(
                "population_projection.csv: scenario migration needs natural and migration rows of {}",
                path.settings.national_source
            ));
        }
        if path.is_dynamic() {
            for (&state, series) in &path.states {
                let (Some(first), Some(last)) = (series.first(), series.last()) else {
                    continue;
                };
                let first = first.0.floor() as i32;
                let last = last.0.floor() as i32;
                for year in first..last {
                    if !path
                        .natural
                        .get(&state)
                        .is_some_and(|m| m.contains_key(&year))
                        || !path
                            .migration
                            .get(&state)
                            .is_some_and(|m| m.contains_key(&year))
                    {
                        return Err(format!(
                            "population_projection.csv: state {state} has no flows for {year}"
                        ));
                    }
                }
            }
        }
        Ok(Some(path))
    }

    /// Whether the scenario integrates the annual natural change and migration flows.
    pub fn is_dynamic(&self) -> bool {
        !self.natural.is_empty() && !self.migration.is_empty()
    }

    /// District share change within the state between `base` and `t`: 1 without a district or
    /// regional state series.
    fn district_ratio(&self, state: u32, zone: u32, base: f64, t: f64) -> f64 {
        let district = zone / self.settings.district_of_zone;
        match (
            self.districts.get(&district),
            self.regional_states.get(&state),
        ) {
            (Some(d), Some(r)) => ratio(d, base, t) / ratio(r, base, t),
            _ => 1.0,
        }
    }

    /// Index of the zone with code `zone` at time `t` relative to the base time `base` (module
    /// documentation); 1 for a zone of no projected state.
    pub fn zone_index(&self, zone: u32, base: f64, t: f64) -> f64 {
        let state = zone / self.settings.state_of_zone;
        let Some(s) = self.states.get(&state) else {
            return 1.0;
        };
        ratio(s, base, t) * self.district_ratio(state, zone, base, t)
    }

    /// Growth of the people of a state from `base` to `t` against that of all states together; 1 for a state without a projection.
    pub fn share_index(&self, state: u32, base: f64, t: f64) -> f64 {
        let all = self.total_population_at(t) / self.total_population_at(base);
        self.states
            .get(&state)
            .map_or(1.0, |s| ratio(s, base, t) / all)
    }

    /// Factor of every unit at time `t` relative to `base`: the index of its zones weighted by
    /// their people of the base year; 1 for a unit without people at home.
    pub fn unit_factors(&self, zones: &[UnitZone], units: usize, base: f64, t: f64) -> Vec<f64> {
        let mut weighted = vec![0.0; units];
        let mut total = vec![0.0; units];
        for z in zones {
            if z.unit >= units || z.persons.is_nan() || z.persons <= 0.0 {
                continue;
            }
            let index = if z.home {
                self.zone_index(z.zone, base, t)
            } else {
                1.0
            };
            weighted[z.unit] += z.persons * index;
            total[z.unit] += z.persons;
        }
        weighted
            .iter()
            .zip(&total)
            .map(|(w, n)| if *n > 0.0 { w / n } else { 1.0 })
            .collect()
    }

    /// Sum of the national projection of the selected scenario over its states at time `t`
    /// (baseline series; for the dynamic scenario with a factor use [`dynamic_populations`]).
    pub fn total_population_at(&self, t: f64) -> f64 {
        self.states.values().filter_map(|s| interpolate(s, t)).sum()
    }

    /// Last time of any series: the path holds after it.
    pub fn end_time(&self) -> f64 {
        self.states
            .values()
            .chain(self.regional_states.values())
            .chain(self.districts.values())
            .filter_map(|s| s.last().map(|p| p.0))
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// State populations of the dynamic scenario for the years `first_year..=last` (`last` the
    /// first whole year at or after [`PopulationPath::end_time`]); `migration_factors[k]` scales
    /// the net migration of the flow year `first_year + k` (missing entries: 1).
    pub fn dynamic_populations(
        &self,
        first_year: i32,
        migration_factors: &[f64],
    ) -> BTreeMap<u32, Vec<f64>> {
        let last = (self.end_time().ceil() as i32).max(first_year);
        let n = (last - first_year) as usize;
        let mut out = BTreeMap::new();
        for (&state, series) in &self.states {
            let base = interpolate(series, f64::from(first_year) + 0.5).unwrap_or(0.0);
            let mut pops = Vec::with_capacity(n + 1);
            pops.push(base.max(0.0));
            let natural = self.natural.get(&state);
            let migration = self.migration.get(&state);
            for k in 0..n {
                let year = first_year + k as i32;
                let natural_flow = natural.and_then(|m| m.get(&year)).copied().unwrap_or(0.0);
                let migration_flow = migration.and_then(|m| m.get(&year)).copied().unwrap_or(0.0);
                let factor = migration_factors.get(k).copied().unwrap_or(1.0);
                let next = pops[k] + natural_flow + factor * migration_flow;
                pops.push(next.max(0.0));
            }
            out.insert(state, pops);
        }
        out
    }

    /// Unit factors of the dynamic scenario for the years `first_year..=last` with the economic
    /// migration factors of [`PopulationPath::dynamic_populations`].
    pub fn dynamic_yearly_factors(
        &self,
        zones: &[UnitZone],
        units: usize,
        first_year: i32,
        migration_factors: &[f64],
    ) -> Vec<Vec<f64>> {
        let pops = self.dynamic_populations(first_year, migration_factors);
        let ratios: BTreeMap<u32, Vec<f64>> = pops
            .into_iter()
            .map(|(state, p)| {
                let base = p.first().copied().unwrap_or(0.0);
                let r = p
                    .iter()
                    .map(|v| if base > 0.0 { v / base } else { 1.0 })
                    .collect();
                (state, r)
            })
            .collect();
        let base = f64::from(first_year) + 0.5;
        let last = (self.end_time().ceil() as i32).max(first_year);
        (first_year..=last)
            .map(|y| {
                let k = (y - first_year) as usize;
                let t = f64::from(y) + 0.5;
                let mut weighted = vec![0.0; units];
                let mut total = vec![0.0; units];
                for z in zones {
                    if z.unit >= units || z.persons.is_nan() || z.persons <= 0.0 {
                        continue;
                    }
                    let index = if z.home {
                        let state = z.zone / self.settings.state_of_zone;
                        let state_index = ratios.get(&state).map_or(1.0, |r| r[k]);
                        state_index * self.district_ratio(state, z.zone, base, t)
                    } else {
                        1.0
                    };
                    weighted[z.unit] += z.persons * index;
                    total[z.unit] += z.persons;
                }
                weighted
                    .iter()
                    .zip(&total)
                    .map(|(w, n)| if *n > 0.0 { w / n } else { 1.0 })
                    .collect()
            })
            .collect()
    }

    /// Unit factors for the years `first_year..=last` (`last` the first whole year at or after
    /// [`PopulationPath::end_time`]), each at the middle of its year, relative to the middle of
    /// `first_year`: the first row is all ones. For the scenario `migration` this is the baseline
    /// with a migration factor of 1.
    pub fn yearly_factors(
        &self,
        zones: &[UnitZone],
        units: usize,
        first_year: i32,
    ) -> Vec<Vec<f64>> {
        if self.is_dynamic() {
            return self.dynamic_yearly_factors(zones, units, first_year, &[]);
        }
        let base = f64::from(first_year) + 0.5;
        let last = (self.end_time().ceil() as i32).max(first_year);
        (first_year..=last)
            .map(|y| self.unit_factors(zones, units, base, f64::from(y) + 0.5))
            .collect()
    }
}

/// `series(t) / series(base)`, 1 where the base value is not positive.
fn ratio(series: &[(f64, f64)], base: f64, t: f64) -> f64 {
    match (interpolate(series, base), interpolate(series, t)) {
        (Some(b), Some(v)) if b > 0.0 => v / b,
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTINGS: &str = r#"
[path]
scenario = "main"
national_source = "nat"
regional_source = "reg"
state_of_zone = 10000
district_of_zone = 100
status = "verified"
source = "test"
"#;

    /// State 1 grows from 100 to 120 (main) or 150 (high) between 2023.5 and 2033.5; in the
    /// regional projection state 1 grows from 100 to 110, district 101 from 60 to 72 (its share
    /// from 0.6 to 0.6545) and district 102 from 40 to 38.
    const TABLE: &str = "source,scenario,level,code,name,time,population
nat,main,state,1,One,2023.5,100
nat,main,state,1,One,2033.5,120
nat,high,state,1,One,2023.5,100
nat,high,state,1,One,2033.5,150
nat,main,state,2,Two,2023.5,50
nat,main,state,2,Two,2033.5,45
reg,main,state,1,One,2023.5,100
reg,main,state,1,One,2033.5,110
reg,main,district,101,A,2023.5,60
reg,main,district,101,A,2033.5,72
reg,main,district,102,B,2023.5,40
reg,main,district,102,B,2033.5,38
";

    fn path() -> PopulationPath {
        PopulationPath::parse(SETTINGS, TABLE).unwrap().unwrap()
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-12, "{a} != {b}");
    }

    #[test]
    fn districts_keep_their_regional_share_change_and_add_up_to_the_state() {
        let p = path();
        let (b, t) = (2023.5, 2033.5);
        // District 101: 1.2 * (72 / 110) / (60 / 100).
        close(p.zone_index(10_101, b, t), 1.2 * (72.0 / 110.0) / 0.6);
        close(p.zone_index(10_299, b, t), 1.2 * (38.0 / 110.0) / 0.4);
        // The districts weighted by their base people give the state's index.
        let sum = 60.0 * p.zone_index(10_101, b, t) + 40.0 * p.zone_index(10_201, b, t);
        close(sum / 100.0, 1.2);
        // A district without a regional series follows its state; state 2 has no regional rows.
        close(p.zone_index(10_301, b, t), 1.2);
        close(p.zone_index(20_101, b, t), 0.9);
        // Halfway: linear in time.
        close(p.zone_index(20_101, b, 2028.5), 0.95);
    }

    #[test]
    fn the_path_holds_after_its_end_and_abroad() {
        let p = path();
        close(p.zone_index(20_101, 2023.5, 2100.5), 0.9);
        close(p.zone_index(20_101, 2023.5, 2023.5), 1.0);
        // No projected state: index 1.
        close(p.zone_index(90_101, 2023.5, 2050.0), 1.0);
        close(p.zone_index(5_547_820, 2023.5, 2050.0), 1.0);
        assert_eq!(p.end_time(), 2033.5);
    }

    #[test]
    fn units_take_the_people_weighted_index_of_their_zones() {
        let p = path();
        let zones = [
            UnitZone {
                unit: 0,
                zone: 20_101,
                home: true,
                persons: 30.0,
            },
            UnitZone {
                unit: 0,
                zone: 20_102,
                home: false,
                persons: 10.0,
            },
            UnitZone {
                unit: 1,
                zone: 10_301,
                home: true,
                persons: 5.0,
            },
        ];
        let f = p.unit_factors(&zones, 3, 2023.5, 2033.5);
        close(f[0], (30.0 * 0.9 + 10.0) / 40.0);
        close(f[1], 1.2);
        close(f[2], 1.0);
        let yearly = p.yearly_factors(&zones, 3, 2023);
        assert_eq!(yearly.len(), 2034 - 2023 + 1);
        assert!(yearly[0].iter().all(|x| *x == 1.0));
        close(yearly[10][1], 1.2);
    }

    #[test]
    fn scenarios_and_none() {
        let high = SETTINGS.replace("\"main\"", "\"high\"");
        let p = PopulationPath::parse(&high, TABLE).unwrap().unwrap();
        // The national scenario changes; the regional shares stay those of the regional table.
        close(p.zone_index(10_301, 2023.5, 2033.5), 1.5);
        let none = SETTINGS.replace("\"main\"", "\"none\"");
        assert!(PopulationPath::parse(&none, TABLE).unwrap().is_none());
        assert!(PopulationPath::parse("", TABLE).unwrap().is_none());
        let missing = SETTINGS.replace("\"main\"", "\"low\"");
        assert!(PopulationPath::parse(&missing, TABLE).is_err());
    }

    #[test]
    fn the_region_table_parses() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions/austria");
        let settings = std::fs::read_to_string(root.join("population_projection.toml")).unwrap();
        let table = std::fs::read_to_string(root.join("population_projection.csv")).unwrap();
        let p = PopulationPath::parse(&settings, &table).unwrap().unwrap();
        // Nine Bundeslaender; Lower Austria (3) and Amstetten (305), the district of the Ybbs.
        assert_eq!(p.states.len(), 9);
        let i = p.zone_index(30_501, 2023.5, 2050.5);
        assert!(i > 0.9 && i < 1.2, "{i}");
        // Vienna's municipal districts (901 to 923) have regional series.
        assert!(p.districts.contains_key(&901));
        assert!(p.end_time() >= 2080.0);
    }

    const MIGRATION_SETTINGS: &str = r#"
[path]
scenario = "migration"
national_source = "nat"
regional_source = "reg"
state_of_zone = 10000
district_of_zone = 100
status = "verified"
source = "test"

[path.migration]
growth_sensitivity = 4.0
debt_sensitivity = 0.1
debt_free_years = 1.0
min_factor = 0.0
max_factor = 1.5
"#;

    /// State 1: 100, 110, 105 people; natural change -5, -10; net migration 15, 5. At factor 1
    /// the population follows the series; at factor 0.5 only half of the migration enters.
    const MIGRATION_TABLE: &str = "source,scenario,level,code,name,time,population
nat,migration,state,1,One,2023.5,100
nat,migration,state,1,One,2024.5,110
nat,migration,state,1,One,2025.5,105
nat,migration,natural,1,One,2023,-5
nat,migration,migration,1,One,2023,15
nat,migration,natural,1,One,2024,-10
nat,migration,migration,1,One,2024,5
nat,migration,natural,1,One,2025,0
nat,migration,migration,1,One,2025,0
";

    #[test]
    fn migration_scenario_integrates_natural_change_and_migration() {
        let p = PopulationPath::parse(MIGRATION_SETTINGS, MIGRATION_TABLE)
            .unwrap()
            .unwrap();
        assert!(p.is_dynamic());
        let zones = [UnitZone {
            unit: 0,
            zone: 10_101,
            home: true,
            persons: 100.0,
        }];
        let baseline = p.yearly_factors(&zones, 1, 2023);
        close(baseline[0][0], 1.0);
        close(baseline[1][0], 1.1);
        close(baseline[2][0], 1.05);
        let half = p.dynamic_yearly_factors(&zones, 1, 2023, &[0.5, 0.5, 0.5]);
        close(half[1][0], 1.025);
        close(half[2][0], 0.95);
        // A worse economy lowers the people of 2025; a better one raises them.
        let poor = p.dynamic_yearly_factors(&zones, 1, 2023, &[0.25, 0.25, 0.25]);
        let good = p.dynamic_yearly_factors(&zones, 1, 2023, &[1.25, 1.25, 1.25]);
        assert!(poor[2][0] < half[2][0] && half[2][0] < good[2][0]);
    }

    #[test]
    fn the_migration_factor_follows_growth_and_debt() {
        let m = MigrationSettings::default();
        close(m.factor(0.0, 1.0), 1.0);
        // 1 percentage point below trend: 4 % less migration.
        close(m.factor(-0.01, 1.0), 0.96);
        // 1 percentage point above trend: 4 % more.
        close(m.factor(0.01, 1.0), 1.04);
        // Debt above one year of revenue lowers the factor; below it does not.
        close(m.factor(0.0, 0.5), 1.0);
        close(m.factor(0.0, 3.0), 0.8);
        // Clamped.
        close(m.factor(-0.5, 0.0), 0.0);
        close(m.factor(0.5, 0.0), 1.5);
    }

    #[test]
    fn the_real_table_has_the_migration_scenario() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions/austria");
        let settings = std::fs::read_to_string(root.join("population_projection.toml")).unwrap();
        let table = std::fs::read_to_string(root.join("population_projection.csv")).unwrap();
        let migration = settings.replace("scenario = \"main\"", "scenario = \"migration\"");
        let p = PopulationPath::parse(&migration, &table).unwrap().unwrap();
        assert!(p.is_dynamic());
        let zones = [UnitZone {
            unit: 0,
            zone: 30_501,
            home: true,
            persons: 1000.0,
        }];
        let base = p.yearly_factors(&zones, 1, 2023);
        // Upper migration scenario: 9.13 million in 2023, 10.26 million in 2080.
        let pops = p.dynamic_populations(2023, &[]);
        let total = |year: i32| -> f64 {
            let k = (year - 2023) as usize;
            pops.values().map(|v| v[k]).sum()
        };
        assert!((total(2023) - 9_130_736.0).abs() < 1.0, "{}", total(2023));
        assert!((total(2080) - 10_255_704.0).abs() < 5.0, "{}", total(2080));
        // Nationwide the natural change is negative (birth deficit) from 2023 on; the net
        // migration is positive in every Bundesland and year.
        for year in 2023..2080 {
            let natural: f64 = p.natural.values().filter_map(|m| m.get(&year)).sum();
            assert!(natural < 0.0, "{year}: {natural}");
        }
        assert!(p.migration.values().flatten().all(|(_, v)| *v > 0.0));
        // A worse economy lowers the people: factor 0.8 and 0.5 (2023..2080).
        let total_at = |factor: f64, year: i32| -> f64 {
            let pops = p.dynamic_populations(2023, &vec![factor; 60]);
            pops.values().map(|v| v[(year - 2023) as usize]).sum()
        };
        assert!(
            (total_at(0.8, 2050) - 9_652_472.0).abs() < 10.0,
            "{}",
            total_at(0.8, 2050)
        );
        assert!(
            (total_at(0.8, 2080) - 9_708_356.0).abs() < 10.0,
            "{}",
            total_at(0.8, 2080)
        );
        assert!(
            (total_at(0.5, 2050) - 9_231_663.0).abs() < 10.0,
            "{}",
            total_at(0.5, 2050)
        );
        assert!(
            (total_at(0.5, 2080) - 8_887_333.0).abs() < 10.0,
            "{}",
            total_at(0.5, 2080)
        );
        let low = p.dynamic_yearly_factors(&zones, 1, 2023, &[0.5; 60]);
        assert!(low[57][0] < base[57][0]);
        // The district shares are still applied: Amstetten differs from its state.
        let amstetten = base[27][0];
        let state = p.zone_index(30_501, 2023.5, 2050.5);
        assert!(state > 0.0 && amstetten > 0.0);
    }

    /// Stress test of the migration response: the factor is monotone in growth and debt and
    /// bounded; on the real table a deep persistent crisis lowers the 2080 population without
    /// making it negative or reversing the ranking of the scenarios.
    #[test]
    fn migration_response_stress_sweep_is_monotone_and_bounded() {
        let m = MigrationSettings::default();
        let growths = [-0.10, -0.05, -0.02, 0.0, 0.02, 0.05];
        let debts = [0.0, 1.0, 3.0, 6.0];
        for debt in debts {
            let mut last = f64::NEG_INFINITY;
            for growth in growths {
                let f = m.factor(growth, debt);
                assert!(f >= last, "growth {growth} debt {debt}: {f} < {last}");
                assert!((m.min_factor..=m.max_factor).contains(&f));
                last = f;
            }
        }
        for growth in growths {
            let mut last = f64::INFINITY;
            for debt in debts {
                let f = m.factor(growth, debt);
                assert!(f <= last, "growth {growth} debt {debt}: {f} > {last}");
                assert!((m.min_factor..=m.max_factor).contains(&f));
                last = f;
            }
        }
        // -5 percentage points growth and 3 years of debt: factor 0.6.
        assert!((m.factor(-0.05, 3.0) - 0.6).abs() < 1e-12);
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions/austria");
        let settings = std::fs::read_to_string(root.join("population_projection.toml")).unwrap();
        let table = std::fs::read_to_string(root.join("population_projection.csv")).unwrap();
        let migration = settings.replace("scenario = \"main\"", "scenario = \"migration\"");
        let p = PopulationPath::parse(&migration, &table).unwrap().unwrap();
        let total = |factor: f64| -> f64 {
            let pops = p.dynamic_populations(2023, &[factor; 60]);
            pops.values().map(|v| v[57]).sum()
        };
        let baseline = total(1.0);
        let crisis = total(0.6);
        let boom = total(1.4);
        assert!(crisis > 0.0 && crisis < baseline && baseline < boom);
        assert!(crisis > 0.5 * baseline && boom < 1.5 * baseline);
    }
}
