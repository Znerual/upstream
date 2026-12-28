//! Electricity of the federal states and over the borders of the country for the Energy window
//! (`upstream_game::power_regions`, `docs/modules/power.md`, section 7), worked out from the seasons played when the
//! window asks. Only for a package that holds the whole country. Nothing of it acts on the game or is saved.

use std::path::Path;

use godot::prelude::*;
use upstream_game::power_regions::{Missing, PowerRegions, Season, StateBalance};

use crate::actions::Campaign;
use crate::actions_api::UpstreamActions;

/// The tables of the region and the state of every unit of the package.
#[derive(Clone, Debug)]
pub struct RegionPower {
    pub tables: PowerRegions,
    /// State (index into `tables.states`) of every unit; `None` abroad and in a package without the states of its units.
    pub unit_states: Vec<Option<usize>>,
}

/// The state with most persons of every unit; `None` for a unit without one ([`RegionPower::state_of`] then looks downstream).
/// Columns of `economy/unit_states.csv`: unit, state (from 1), persons, ...
fn unit_states(text: &str, downstream: &[Option<usize>], states: usize) -> Vec<Option<usize>> {
    let mut most: Vec<Option<(f64, usize)>> = vec![None; downstream.len()];
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        let (Some(Ok(unit)), Some(Ok(state)), Some(Ok(persons))) = (
            f.first().map(|x| x.parse::<usize>()),
            f.get(1).map(|x| x.parse::<usize>()),
            f.get(2).map(|x| x.parse::<f64>()),
        ) else {
            continue;
        };
        if unit < most.len()
            && (1..=states).contains(&state)
            && most[unit].is_none_or(|(p, _)| persons >= p)
        {
            most[unit] = Some((persons, state - 1));
        }
    }
    most.into_iter().map(|m| m.map(|(_, s)| s)).collect()
}

impl RegionPower {
    /// `None` when the region has no tables or switches them off.
    pub fn load(
        package_dir: &Path,
        regions_dir: &Path,
        region: &str,
        downstream: &[Option<usize>],
    ) -> Result<Option<Self>, String> {
        let read = |p: std::path::PathBuf| match std::fs::read_to_string(&p) {
            Ok(text) => Ok(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(format!("{}: {e}", p.display())),
        };
        let dir = regions_dir.join(region);
        let Some(tables) = PowerRegions::parse(
            &read(dir.join("power_regions.toml"))?,
            &read(dir.join("power_states.csv"))?,
            &read(dir.join("power_borders.csv"))?,
        )?
        else {
            return Ok(None);
        };
        let text = read(package_dir.join("economy/unit_states.csv"))?;
        let unit_states = unit_states(&text, downstream, tables.states.len());
        Ok(Some(Self {
            tables,
            unit_states,
        }))
    }

    /// State of `unit`, or of the next unit downstream that has one (a unit at the border without inhabitants of the country).
    fn state_of(&self, mut unit: usize, downstream: &[Option<usize>]) -> Option<usize> {
        for _ in 0..self.unit_states.len() {
            if let Some(s) = *self.unit_states.get(unit)? {
                return Some(s);
            }
            unit = (*downstream.get(unit)?)?;
        }
        None
    }
}

/// Figures of the window.
pub struct Figures {
    pub states: Result<Vec<StateBalance>, Missing>,
    /// Net import over every border by season played, the last four, oldest first, GWh; `None` before the record.
    pub borders: Vec<Option<Vec<f64>>>,
}

impl Campaign {
    /// Electricity by state over the last four seasons and by border and season; `None` without the tables or a season.
    pub fn power_regions(&self) -> Option<Figures> {
        let r = self.region_power()?;
        let energy = self.config().energy.as_ref()?;
        let history = self.energy_history();
        let n = r.tables.states.len();
        let mut parks = vec![0.0; n];
        let running = self.parks();
        for p in &running {
            if let Some(s) = r.state_of(p.unit, self.downstream()) {
                parks[s] += p.mw;
            }
        }
        let park_mw: f64 = parks.iter().sum();
        let seasons: Vec<Season> = history[history.len().saturating_sub(4)..]
            .iter()
            .map(|mix| {
                let mut hydro = vec![0.0; n];
                if let Some(h) = &self.hydro
                    && let Some(s) = h
                        .history
                        .iter()
                        .rev()
                        .find(|s| s.year == mix.year && s.season == mix.season_in_year)
                {
                    for (unit, gwh) in h.player_output(s) {
                        if let Some(k) = r.state_of(unit, self.downstream()) {
                            hydro[k] += gwh;
                        }
                    }
                }
                let sold = mix
                    .hourly
                    .as_ref()
                    .map_or(0.0, |h| h.park_wind_gwh + h.park_pv_gwh);
                Season {
                    mix,
                    unnamed_gwh: energy.unnamed_gwh(self.config(), mix.year),
                    player_hydro_gwh: hydro,
                    player_parks_gwh: parks
                        .iter()
                        .map(|mw| {
                            if park_mw > 0.0 {
                                sold * mw / park_mw
                            } else {
                                0.0
                            }
                        })
                        .collect(),
                }
            })
            .collect();
        if seasons.is_empty() {
            return None;
        }
        Some(Figures {
            states: r.tables.states_of(&seasons),
            borders: seasons.iter().map(|s| r.tables.borders_of(s)).collect(),
        })
    }
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Electricity by federal state and border (`frontend/scripts/energy_regions.gd`): `available`; `year` of the last season; `states`, a list of `name`, GWh
    /// of `demand`, `hydro`, `wind_solar`, `thermal`, `other` and `surplus` over the last four seasons, or empty with the reason
    /// `states_missing` ("seasons", "before", "after"); `first_year`, `last_year` of the record by state, `first_border_year` and `last_border_year`;
    /// `borders`, a list of `name`, `season` and `year` (net import over the last season and the last four, GWh; the list is
    /// empty before the record, `year` is missing before four seasons).
    #[func]
    fn power_regions(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let found = self
            .campaign
            .as_ref()
            .and_then(|c| Some((c.region_power()?, c.power_regions()?)));
        let Some((r, f)) = found else {
            d.set("available", false);
            return d;
        };
        d.set("available", true);
        let year = (self.campaign.as_ref())
            .and_then(|c| c.energy_history().last())
            .map_or(0, |mix| mix.year);
        d.set("year", i64::from(year));
        let (first, last, border) = r.tables.years();
        d.set("first_year", i64::from(first));
        d.set("last_year", i64::from(last));
        d.set("first_border_year", i64::from(border));
        d.set("last_border_year", i64::from(r.tables.last_border_year()));
        let mut states: Array<VarDictionary> = Array::new();
        match &f.states {
            Ok(list) => {
                for (name, s) in r.tables.states.iter().zip(list) {
                    let mut x = VarDictionary::new();
                    x.set("name", &GString::from(name.as_str()));
                    x.set("demand", s.demand);
                    x.set("hydro", s.hydro);
                    x.set("wind_solar", s.wind_solar);
                    x.set("thermal", s.thermal);
                    x.set("other", s.other);
                    x.set("surplus", s.surplus());
                    states.push(&x);
                }
            }
            Err(why) => d.set(
                "states_missing",
                match why {
                    Missing::Seasons => "seasons",
                    Missing::Before => "before",
                    Missing::After => "after",
                },
            ),
        }
        d.set("states", &states);
        let mut borders: Array<VarDictionary> = Array::new();
        if let Some(Some(now)) = f.borders.last() {
            for (k, b) in r.tables.borders.iter().enumerate() {
                let mut x = VarDictionary::new();
                x.set("name", &GString::from(b.name.as_str()));
                x.set("season", now[k]);
                if f.borders.len() == 4 && f.borders.iter().all(Option::is_some) {
                    x.set(
                        "year",
                        f.borders.iter().flatten().map(|v| v[k]).sum::<f64>(),
                    );
                }
                borders.push(&x);
            }
        }
        d.set("borders", &borders);
        d
    }

    /// The federal state (index into `power_regions` `states`) of every unit of the map, -1 without one.
    #[func]
    fn power_unit_states(&self) -> PackedInt32Array {
        self.campaign
            .as_ref()
            .and_then(Campaign::region_power)
            .map(|r| {
                r.unit_states
                    .iter()
                    .map(|s| s.map_or(-1, |s| s as i32))
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_take_the_state_with_most_persons_or_the_one_downstream() {
        let down = [Some(1), Some(2), None, Some(0)];
        let text = "unit,state,persons,workplaces\n1,3,10.0,1\n1,4,12.0,1\n2,9,5.0,2\n7,1,1.0,1\n2,12,50.0,1\n";
        let s = unit_states(text, &down, 9);
        assert_eq!(s, [None, Some(3), Some(8), None]);
        let r = RegionPower {
            tables: PowerRegions::parse(
                include_str!("../../../regions/austria/power_regions.toml"),
                include_str!("../../../regions/austria/power_states.csv"),
                include_str!("../../../regions/austria/power_borders.csv"),
            )
            .unwrap()
            .unwrap(),
            unit_states: s,
        };
        assert_eq!(r.state_of(3, &down), Some(3));
        assert_eq!(r.state_of(2, &down), Some(8));
        assert_eq!(r.state_of(9, &down), None);
    }
}
