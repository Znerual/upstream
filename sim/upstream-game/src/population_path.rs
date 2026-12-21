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
//! - a regional projection by district and state of one scenario (the OeROK-Regionalprognose).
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
    pub status: crate::data::Status,
    pub source: String,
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
            settings,
        };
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
            if !(pop > 0.0 && pop.is_finite() && time.is_finite()) {
                return Err(err(i + 1, "population must be positive"));
            }
            let target = match (f[c_src], f[c_level]) {
                (s, "state")
                    if s == path.settings.national_source
                        && f[c_scen] == path.settings.scenario =>
                {
                    &mut path.states
                }
                (s, "state") if s == path.settings.regional_source => &mut path.regional_states,
                (s, "district") if s == path.settings.regional_source => &mut path.districts,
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
        Ok(Some(path))
    }

    /// Index of the zone with code `zone` at time `t` relative to the base time `base` (module
    /// documentation); 1 for a zone of no projected state.
    pub fn zone_index(&self, zone: u32, base: f64, t: f64) -> f64 {
        let state = zone / self.settings.state_of_zone;
        let Some(s) = self.states.get(&state) else {
            return 1.0;
        };
        let national = ratio(s, base, t);
        let district = zone / self.settings.district_of_zone;
        match (
            self.districts.get(&district),
            self.regional_states.get(&state),
        ) {
            (Some(d), Some(r)) => national * ratio(d, base, t) / ratio(r, base, t),
            _ => national,
        }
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

    /// Last time of any series: the path holds after it.
    pub fn end_time(&self) -> f64 {
        self.states
            .values()
            .chain(self.regional_states.values())
            .chain(self.districts.values())
            .filter_map(|s| s.last().map(|p| p.0))
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// Unit factors for the years `first_year..=last` (`last` the first whole year at or after
    /// [`PopulationPath::end_time`]), each at the middle of its year, relative to the middle of
    /// `first_year`: the first row is all ones.
    pub fn yearly_factors(
        &self,
        zones: &[UnitZone],
        units: usize,
        first_year: i32,
    ) -> Vec<Vec<f64>> {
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
}
