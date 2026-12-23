//! Large outages in the game: the outage model of `upstream_game::outage` with the weather of the package
//! (`docs/modules/outage.md`).
//!
//! Loaded only when the region enables both the outages (`regions/<region>/outage.toml`) and the hourly
//! electricity balance, and the package has `energy/`. Holds nothing that changes in the game.

use std::path::Path;

use upstream_game::outage::weather::{
    DayIndex, WeatherDays, quantile, storm_index, wet_snow_index, wet_snow_mm,
};
use upstream_game::outage::{OutageModel, OutageParams, RegionOutage, Tables};

use crate::package::{Package, VARIABLES};
use crate::power::Power;
use crate::power_parks::unit_weather;

/// Outages of a campaign.
#[derive(Clone, Debug)]
pub struct Outages {
    pub model: OutageModel,
    /// `(unit, state of the outage tables, state of the energy table)` of the units of the country.
    units: Vec<(usize, usize, usize)>,
    /// High quantile of the highest hourly wind of the day, m/s at 2 m, by row of `units`.
    storm_wind: Vec<f64>,
}

/// Highest value and its hour.
fn peak(hours: &[f64]) -> (f64, usize) {
    hours
        .iter()
        .enumerate()
        .fold((0.0, 0), |a, (h, x)| if *x > a.0 { (*x, h) } else { a })
}

impl Outages {
    /// `None` when the region does not enable outages. Call it before a save is put back: a loaded save
    /// writes offsets into the weather of its days.
    pub fn load(
        regions_dir: &Path,
        region: &str,
        power: &Power,
        package: &Package,
    ) -> Result<Option<Self>, String> {
        let file = regions_dir.join(region).join("outage.toml");
        if !file.exists() {
            return Ok(None);
        }
        let read =
            |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
        let country = RegionOutage::parse(&read(&file)?)?;
        if !country.enabled {
            return Ok(None);
        }
        let params = OutageParams::parse(&read(&regions_dir.join("common/outage.toml"))?)?;
        let tables = Tables::load(regions_dir, region, &params)?;
        Self::new(OutageModel::new(params, country, tables), power, package).map(Some)
    }

    pub fn new(model: OutageModel, power: &Power, package: &Package) -> Result<Self, String> {
        let e = power.energy_units();
        let state_of: Vec<usize> = e
            .states
            .iter()
            .map(|code| {
                model
                    .tables
                    .states
                    .iter()
                    .position(|s| s.code == *code)
                    .ok_or(format!("outage: no state {code:?} in outage_states.csv"))
            })
            .collect::<Result<_, _>>()?;
        let units: Vec<(usize, usize, usize)> = e
            .unit
            .iter()
            .zip(&e.state)
            .map(|(u, s)| (*u, state_of[*s], *s))
            .collect();
        let w = model.params.storm.value;
        let mut days: Vec<Vec<f32>> = vec![Vec::new(); units.len()];
        for year in w.first_year..=w.last_year {
            let from = package.dates.partition_point(|d| d.year < year);
            let to = package.dates.partition_point(|d| d.year <= year);
            if from == to || !(from..to).all(|d| power.recorded(package, d)) {
                continue;
            }
            for (d, shape) in power.hourly_wind(package, (from, to))?.iter().enumerate() {
                let top: Vec<f64> = shape.iter().map(|h| peak(h).0).collect();
                for (row, (unit, _, s)) in days.iter_mut().zip(&units) {
                    row.push((unit_weather(package, from + d, *unit).wind_2m_ms * top[*s]) as f32);
                }
            }
        }
        if days.first().is_none_or(Vec::is_empty) {
            return Err("outage: the package has no wind record in the years of [storm]".into());
        }
        let storm_wind = days.iter_mut().map(|d| quantile(d, w.quantile)).collect();
        Ok(Self {
            model,
            units,
            storm_wind,
        })
    }

    /// Units of the country with the index of their state in the outage tables.
    pub fn states(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.units.iter().map(|(u, s, _)| (*u, *s))
    }

    /// Sum of `value(unit)` by state.
    pub fn by_state(&self, value: impl Fn(usize) -> f64) -> Vec<f64> {
        let mut out = vec![0.0; self.model.tables.states.len()];
        for (u, s) in self.states() {
            out[s] += value(u);
        }
        out
    }

    /// Storm and wet snow of the package days `from..to` for the people of the units.
    pub fn weather_days(
        &self,
        power: &Power,
        package: &Package,
        (from, to): (usize, usize),
        people: impl Fn(usize) -> f64,
    ) -> Result<WeatherDays, String> {
        let p = &self.model.params;
        let total = self.by_state(&people);
        let mut out = WeatherDays::new(to - from, total.len());
        let snow = |d: usize, unit: usize| {
            let rain = f64::from(package.forcing[(d * package.units() + unit) * VARIABLES]);
            wet_snow_mm(
                &p.wet_snow.value,
                rain,
                unit_weather(package, d, unit).t_mean_c,
            )
        };
        for (k, shape) in power.hourly_wind(package, (from, to))?.iter().enumerate() {
            let d = from + k;
            let top: Vec<(f64, usize)> = shape.iter().map(|h| peak(h)).collect();
            for ((unit, state, s), reference) in self.units.iter().zip(&self.storm_wind) {
                let weight = people(*unit) / total[*state].max(1e-9);
                if weight <= 0.0 {
                    continue;
                }
                let (factor, hour) = top[*s];
                let v = factor * unit_weather(package, d, *unit).wind_2m_ms;
                let storm = DayIndex {
                    index: storm_index(p, v, *reference),
                    measure: v / reference.max(1e-9),
                    hour,
                };
                let mm = snow(d, *unit) + d.checked_sub(1).map_or(0.0, |y| snow(y, *unit));
                let wet = DayIndex {
                    index: wet_snow_index(&p.wet_snow.value, mm),
                    measure: mm,
                    hour: 12,
                };
                out.add(k, *state, weight, storm, wet);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_peak_is_the_first_highest_hour() {
        assert_eq!(peak(&[1.0, 3.0, 2.0, 3.0]), (3.0, 1));
        assert_eq!(peak(&[]), (0.0, 0));
    }
}
