//! Electricity of the federal states over the last four seasons and net flow over every border of the country
//! by season (`docs/modules/power.md`, section 7). Figures to look at: nothing here acts on the game, and nothing is
//! saved, because everything follows from the mix of the seasons (`energy::SeasonMix`).
//!
//! # States
//!
//! Only for the years of the record (`power_states.csv`): the share of every state in the year's consumption
//! and in the generation of every source times the country's figure of the game. The plants and parks the player
//! built count in their own state and not in the shares. A rule for the years after the record failed its test, so
//! those years have no figures by state.
//!
//! The consumption is that of the country with the losses of pumped storage: generation plus exchange. So generation
//! less consumption of the states adds up to the net export of the country.
//!
//! # Borders
//!
//! `F_b = Y_b / 4 + c_b,q + g_b (M - Y / 4)`: `Y_b` net import over the border in the year of the record
//! (`power_borders.csv`; after it that of the last year), `Y` their sum, `M` net import of the country in the season,
//! `c` a pattern of the seasons (sum 0 over the seasons and over the borders), `g` the response of the borders (sum 1).
//! So the borders add up to `M`. No figures before the first year of the record.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::energy::SeasonMix;

/// Quarters of a year.
const Q: f64 = 4.0;

/// One border of the country (`power_regions.toml`, constants of `pipeline/power_regions.py fit`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Border {
    pub code: String,
    pub name: String,
    /// Change of the net import over the border for each GWh of the country's.
    pub response: f64,
    /// Net import above a quarter of the year in winter, spring, summer and autumn, GWh.
    pub season_gwh: [f64; 4],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    enabled: bool,
    states: Vec<String>,
    borders: Vec<Border>,
    #[serde(rename = "status")]
    _status: String,
    source: String,
}

/// Consumption and generation by source of a state, GWh.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StateBalance {
    pub demand: f64,
    pub hydro: f64,
    pub wind_solar: f64,
    pub thermal: f64,
    /// Biomass, waste and the gases of the steelworks.
    pub other: f64,
}

impl StateBalance {
    /// Generation less consumption, GWh.
    pub fn surplus(&self) -> f64 {
        self.hydro + self.wind_solar + self.thermal + self.other - self.demand
    }
}

/// A season as the module needs it.
#[derive(Clone, Debug)]
pub struct Season<'a> {
    pub mix: &'a SeasonMix,
    /// Generation of the season that the mix does not name (`EnergyConfig::unnamed_gwh`), GWh.
    pub unnamed_gwh: f64,
    /// Output of the hydropower plants and of the wind and solar parks the player built, by state, GWh.
    pub player_hydro_gwh: Vec<f64>,
    pub player_parks_gwh: Vec<f64>,
}

impl Season<'_> {
    /// Net import of the country without the unnamed generation, which the seasonal mix counts as import, GWh.
    pub fn net_import_gwh(&self) -> f64 {
        if self.mix.hourly.is_some() {
            self.mix.net_imports_gwh
        } else {
            self.mix.net_imports_gwh - self.unnamed_gwh
        }
    }
}

/// Why there are no figures by state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// Fewer than four seasons have been played.
    Seasons,
    /// A season lies before or after the years of the record.
    Before,
    After,
}

/// The tables of the region.
#[derive(Clone, Debug)]
pub struct PowerRegions {
    pub states: Vec<String>,
    pub borders: Vec<Border>,
    /// Shares of the states by year: consumption, hydropower, wind and sun, thermal plants, other.
    shares: BTreeMap<i32, [Vec<f64>; 5]>,
    /// Net import over every border by year, GWh.
    trade: BTreeMap<i32, Vec<f64>>,
}

/// Header and rows of a table with comment lines.
fn rows<'a>(text: &'a str, name: &str) -> Result<(Vec<&'a str>, Vec<Vec<f64>>), String> {
    let mut lines = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let header: Vec<&str> = lines
        .next()
        .ok_or(format!("{name}: empty"))?
        .split(',')
        .map(str::trim)
        .collect();
    let list = lines
        .map(|l| {
            let v: Result<Vec<f64>, _> = l.split(',').map(|x| x.trim().parse::<f64>()).collect();
            v.ok()
                .filter(|v| v.len() == header.len() && v.iter().all(|x| x.is_finite()))
                .ok_or(format!("{name}: bad line {l:?}"))
        })
        .collect::<Result<_, _>>()?;
    Ok((header, list))
}

impl PowerRegions {
    /// Parses `power_regions.toml`, `power_states.csv` and `power_borders.csv` of the region; `None` without the first or
    /// when it is switched off.
    pub fn parse(toml_text: &str, states: &str, borders: &str) -> Result<Option<Self>, String> {
        if toml_text.trim().is_empty() {
            return Ok(None);
        }
        let t: Table = toml::from_str(toml_text).map_err(|e| format!("power_regions.toml: {e}"))?;
        if !t.enabled {
            return Ok(None);
        }
        if t.source.trim().is_empty() {
            return Err("power_regions.toml: empty source".into());
        }
        let near = |x: f64, y: f64, tolerance: f64| (x - y).abs() <= tolerance;
        if !near(t.borders.iter().map(|b| b.response).sum(), 1.0, 1e-4)
            || t.borders
                .iter()
                .any(|b| !near(b.season_gwh.iter().sum(), 0.0, 0.1))
            || (0..4).any(|q| !near(t.borders.iter().map(|b| b.season_gwh[q]).sum(), 0.0, 0.1))
        {
            return Err("power_regions.toml: the borders do not add up".into());
        }
        let n = t.states.len();
        let (header, list) = rows(states, "power_states.csv")?;
        if header
            != [
                "year",
                "state",
                "use",
                "hydro",
                "wind_solar",
                "fossil",
                "other",
            ]
        {
            return Err("power_states.csv: unexpected columns".into());
        }
        let mut sums: BTreeMap<i32, [Vec<f64>; 5]> = BTreeMap::new();
        for r in &list {
            let state = r[1] as usize;
            if state == 0 || state > n || r[2..].iter().any(|x| *x < 0.0) {
                return Err(format!("power_states.csv: bad row {r:?}"));
            }
            let year = sums
                .entry(r[0] as i32)
                .or_insert_with(|| std::array::from_fn(|_| vec![0.0; n]));
            for (column, x) in year.iter_mut().zip(&r[2..]) {
                column[state - 1] = *x;
            }
        }
        for column in sums.values_mut().flatten() {
            let total: f64 = column.iter().sum();
            if total <= 0.0 {
                return Err("power_states.csv: a source without generation".into());
            }
            column.iter_mut().for_each(|x| *x /= total);
        }
        let (header, list) = rows(borders, "power_borders.csv")?;
        let at: Vec<usize> = t
            .borders
            .iter()
            .map(|b| {
                header
                    .iter()
                    .position(|h| *h == b.code)
                    .ok_or(format!("power_borders.csv: no column {}", b.code))
            })
            .collect::<Result<_, _>>()?;
        let trade: BTreeMap<i32, Vec<f64>> = list
            .iter()
            .map(|r| (r[0] as i32, at.iter().map(|&i| r[i]).collect()))
            .collect();
        if sums.is_empty() || trade.is_empty() {
            return Err("power_states.csv or power_borders.csv: no years".into());
        }
        Ok(Some(Self {
            states: t.states,
            borders: t.borders,
            shares: sums,
            trade,
        }))
    }

    /// Last year of the record of the borders.
    pub fn last_border_year(&self) -> i32 {
        *self.trade.keys().next_back().expect("not empty")
    }

    /// First and last year with figures by state, and first year with figures by border.
    pub fn years(&self) -> (i32, i32, i32) {
        let end = |k: Option<&i32>| *k.expect("not empty");
        (
            end(self.shares.keys().next()),
            end(self.shares.keys().next_back()),
            end(self.trade.keys().next()),
        )
    }

    /// Balance of every state over `seasons` (the last four), GWh.
    pub fn states_of(&self, seasons: &[Season]) -> Result<Vec<StateBalance>, Missing> {
        if seasons.len() < 4 {
            return Err(Missing::Seasons);
        }
        let (first, last, _) = self.years();
        let mut out = vec![StateBalance::default(); self.states.len()];
        for s in seasons {
            let m = s.mix;
            let Some([demand, hydro, wind_solar, thermal, other]) = self.shares.get(&m.year) else {
                return Err(if m.year < first {
                    Missing::Before
                } else {
                    debug_assert!(m.year > last, "a gap in power_states.csv");
                    Missing::After
                });
            };
            let own = |list: &[f64], k: usize| list.get(k).copied().unwrap_or(0.0);
            let built = |list: &[f64]| list.iter().sum::<f64>();
            let country_hydro = m.hydro_gwh - built(&s.player_hydro_gwh);
            let country_sun = m.wind_solar_gwh - built(&s.player_parks_gwh);
            let rest = m.biomass_gwh + s.unnamed_gwh;
            let used = m.hydro_gwh + m.wind_solar_gwh + m.thermal_gwh + rest + s.net_import_gwh();
            for (k, x) in out.iter_mut().enumerate() {
                x.demand += demand[k] * used;
                x.hydro += hydro[k] * country_hydro + own(&s.player_hydro_gwh, k);
                x.wind_solar += wind_solar[k] * country_sun + own(&s.player_parks_gwh, k);
                x.thermal += thermal[k] * m.thermal_gwh;
                x.other += other[k] * rest;
            }
        }
        Ok(out)
    }

    /// Net import over every border in the season, GWh; `None` before the record.
    pub fn borders_of(&self, s: &Season) -> Option<Vec<f64>> {
        let (_, year) = self.trade.range(..=s.mix.year).next_back()?;
        let extra = s.net_import_gwh() - year.iter().sum::<f64>() / Q;
        let q = s.mix.season_in_year.min(3);
        Some(
            self.borders
                .iter()
                .zip(year)
                .map(|(b, y)| y / Q + b.season_gwh[q] + b.response * extra)
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/../../regions/austria/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    fn tables() -> PowerRegions {
        PowerRegions::parse(
            &read("power_regions.toml"),
            &read("power_states.csv"),
            &read("power_borders.csv"),
        )
        .unwrap()
        .expect("switched on")
    }

    fn mix(year: i32, season: usize) -> SeasonMix {
        SeasonMix {
            year,
            season_in_year: season,
            demand_gwh: 18_000.0,
            hydro_gwh: 9_000.0,
            wind_solar_gwh: 1_500.0,
            biomass_gwh: 1_200.0,
            thermal_gwh: 3_000.0,
            net_imports_gwh: 3_300.0,
            ..SeasonMix::default()
        }
    }

    fn season(m: &SeasonMix) -> Season<'_> {
        Season {
            mix: m,
            unnamed_gwh: 400.0,
            player_hydro_gwh: vec![0.0; 9],
            player_parks_gwh: vec![0.0; 9],
        }
    }

    #[test]
    fn states_and_borders_add_up_to_the_country() {
        let t = tables();
        let mixes: Vec<SeasonMix> = (0..4).map(|q| mix(2015, q)).collect();
        let seasons: Vec<Season> = mixes.iter().map(season).collect();
        let states = t.states_of(&seasons).unwrap();
        let sum = |f: fn(&StateBalance) -> f64| states.iter().map(f).sum::<f64>();
        assert!((sum(|s| s.hydro) - 36_000.0).abs() < 1e-6);
        assert!((sum(|s| s.demand) - 72_000.0).abs() < 1e-6);
        assert!((sum(|s| s.other) - 6_400.0).abs() < 1e-6);
        // The surplus of the states is the net export of the country.
        assert!((sum(StateBalance::surplus) + 4.0 * 2_900.0).abs() < 1e-6);
        for s in &seasons {
            let b = t.borders_of(s).unwrap();
            // The patterns are rounded to 0.01 GWh in the table.
            assert!((b.iter().sum::<f64>() - 2_900.0).abs() < 0.1);
        }
        assert!(
            states
                .iter()
                .all(|s| s.demand > 0.0 && s.hydro >= 0.0 && s.thermal >= 0.0)
        );
    }

    /// The year of the record comes back when the game gives the recorded figures of the country.
    #[test]
    fn the_record_comes_back() {
        let t = tables();
        let vienna = t.states.iter().position(|s| s == "Wien").unwrap();
        // Statistik Austria, 2015: consumption 71,926 GWh, of it Vienna 9,490; thermal 11,481 and 3,696.
        let mixes: Vec<SeasonMix> = (0..4)
            .map(|q| SeasonMix {
                hydro_gwh: 37_160.0 / 4.0,
                wind_solar_gwh: 5_777.0 / 4.0,
                biomass_gwh: 7_449.0 / 4.0 - 400.0,
                thermal_gwh: 11_481.0 / 4.0,
                net_imports_gwh: 10_059.0 / 4.0 + 400.0,
                ..mix(2015, q)
            })
            .collect();
        let seasons: Vec<Season> = mixes.iter().map(season).collect();
        let states = t.states_of(&seasons).unwrap();
        assert!((states[vienna].demand - 9_490.0).abs() < 5.0);
        assert!((states[vienna].thermal - 3_696.0).abs() < 5.0);
        // Eurostat, 2015: net import from Germany 12,895 GWh; the four seasons give the year again.
        let germany = t.borders.iter().position(|b| b.code == "DE").unwrap();
        let year: f64 = seasons
            .iter()
            .map(|s| t.borders_of(s).unwrap()[germany])
            .sum();
        assert!((year - 12_895.0).abs() < 10.0, "{year}");
    }

    #[test]
    fn the_plants_of_the_player_count_in_their_state() {
        let t = tables();
        let base: Vec<SeasonMix> = (0..4).map(|q| mix(2015, q)).collect();
        let more: Vec<SeasonMix> = base
            .iter()
            .map(|m| SeasonMix {
                hydro_gwh: m.hydro_gwh + 100.0,
                net_imports_gwh: m.net_imports_gwh - 100.0,
                ..m.clone()
            })
            .collect();
        let before: Vec<Season> = base.iter().map(season).collect();
        let after: Vec<Season> = more
            .iter()
            .map(|m| {
                let mut s = season(m);
                s.player_hydro_gwh[4] = 100.0;
                s
            })
            .collect();
        let (a, b) = (t.states_of(&before).unwrap(), t.states_of(&after).unwrap());
        for (k, (a, b)) in a.iter().zip(&b).enumerate() {
            let more = if k == 4 { 400.0 } else { 0.0 };
            assert!((b.hydro - a.hydro - more).abs() < 1e-6);
            assert!((b.demand - a.demand).abs() < 1e-6);
        }
        // Less import comes over every border by its response.
        let (a, b) = (
            t.borders_of(&before[0]).unwrap(),
            t.borders_of(&after[0]).unwrap(),
        );
        for ((a, b), border) in a.iter().zip(&b).zip(&t.borders) {
            assert!((a - b - 100.0 * border.response).abs() < 1e-6);
        }
    }

    #[test]
    fn no_figures_outside_the_record() {
        let t = tables();
        let (first, last, borders) = t.years();
        let of = |year: i32| {
            let mixes: Vec<SeasonMix> = (0..4).map(|q| mix(year, q)).collect();
            let seasons: Vec<Season> = mixes.iter().map(season).collect();
            (
                t.states_of(&seasons).err(),
                t.states_of(&seasons[..3]).err(),
                t.borders_of(&seasons[0]).is_some(),
            )
        };
        assert_eq!(
            of(first - 1),
            (Some(Missing::Before), Some(Missing::Seasons), true)
        );
        assert_eq!(of(last).0, None);
        assert_eq!(of(last + 1).0, Some(Missing::After));
        assert!(of(2040).2, "the borders go on after the record");
        assert!(!of(borders - 1).2);
    }

    #[test]
    fn switched_off_or_broken_tables() {
        let text = read("power_regions.toml");
        let (s, b) = (read("power_states.csv"), read("power_borders.csv"));
        assert!(PowerRegions::parse("", &s, &b).unwrap().is_none());
        let off = text.replace("enabled = true", "enabled = false");
        assert!(PowerRegions::parse(&off, &s, &b).unwrap().is_none());
        let wrong = text.replace("response = 0.4", "response = 0.5");
        assert!(PowerRegions::parse(&wrong, &s, &b).is_err());
        assert!(PowerRegions::parse(&text, "year,state\n2005,1\n", &b).is_err());
    }
}
