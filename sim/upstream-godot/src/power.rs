//! Hourly wind and solar generation and daily hydropower of a season for the hourly electricity
//! balance (`upstream_game::power_balance::season`), from the weather of the package.
//!
//! Loaded only when the region enables the balance (`regions/<region>/power_balance.toml`). Reads
//! `energy/` of the package: `units-energy.csv` (place of the capacity), `capacity.csv` (capacity at
//! the end of every year), `wind-shape.bin` and `wind-shape.json` (hourly wind of the record,
//! `upstream-cli power shapes`), and the parameters `regions/common/power.toml` with the optional
//! layer `regions/<region>/power.toml`. A package without `energy/` keeps the seasonal balance.

use std::path::Path;

use upstream_game::energy::EnergyConfig;
use upstream_game::power_balance::season::SeasonHours;
use upstream_sim::power::{
    EnergyUnits, PowerModel, PowerParams, SupplyDay, SupplyInput, UnitWeather, WindShapes,
};
use upstream_sim::weather::calendar::days_from_civil;

use crate::calendar::Date;
use crate::hydro::HydroDaily;
use crate::package::{Package, VARIABLES};
use crate::weather_links::WeatherNormals;

/// Installed capacity at the end of the years, MW.
#[derive(Clone, Debug, PartialEq)]
struct Capacity {
    /// (year, wind, PV), sorted by year.
    rows: Vec<(i32, f64, f64)>,
}

impl Capacity {
    fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        let header: Vec<&str> = lines
            .next()
            .ok_or("capacity.csv: empty")?
            .split(',')
            .map(str::trim)
            .collect();
        let column = |name: &str| {
            header
                .iter()
                .position(|h| *h == name)
                .ok_or(format!("capacity.csv: no column {name}"))
        };
        let (y, w, p) = (column("year")?, column("wind_mw")?, column("pv_mw")?);
        let mut rows = lines
            .map(|l| {
                let f: Vec<&str> = l.split(',').map(str::trim).collect();
                let v = |k: usize| -> Result<f64, String> {
                    f.get(k)
                        .and_then(|x| x.parse::<f64>().ok())
                        .filter(|x| x.is_finite() && *x >= 0.0)
                        .ok_or(format!("capacity.csv: bad line {l:?}"))
                };
                Ok((v(y)? as i32, v(w)?, v(p)?))
            })
            .collect::<Result<Vec<_>, String>>()?;
        if rows.is_empty() {
            return Err("capacity.csv: no years".into());
        }
        rows.sort_by_key(|r| r.0);
        Ok(Self { rows })
    }

    /// Capacity (wind, PV) at the time `t` (decimal year), linear between the ends of the years;
    /// none before the first year, that of the last year after it.
    fn at(&self, t: f64) -> (f64, f64) {
        // The end of year y is the time y + 1.
        let k = self.rows.partition_point(|r| f64::from(r.0) + 1.0 <= t);
        if k == 0 {
            return (0.0, 0.0);
        }
        let a = self.rows[k - 1];
        self.rows.get(k).map_or((a.1, a.2), |b| {
            let x = (t - f64::from(a.0) - 1.0) / f64::from(b.0 - a.0);
            (a.1 + x * (b.1 - a.1), a.2 + x * (b.2 - a.2))
        })
    }
}

/// Wind and solar generation of a package.
#[derive(Clone, Debug)]
pub struct Power {
    model: PowerModel,
    units: EnergyUnits,
    shapes: WindShapes,
    capacity: Capacity,
}

impl Power {
    /// `None` when the package has no `energy/`.
    pub fn load(
        package_dir: &Path,
        regions_dir: &Path,
        region: &str,
        units: usize,
    ) -> Result<Option<Self>, String> {
        let dir = package_dir.join("energy");
        if !dir.is_dir() {
            return Ok(None);
        }
        let read =
            |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
        let common = read(&regions_dir.join("common/power.toml"))?;
        let region_file = regions_dir.join(region).join("power.toml");
        let layer = if region_file.exists() {
            read(&region_file)?
        } else {
            String::new()
        };
        let params = PowerParams::from_layers(&[common.as_str(), layer.as_str()])?;
        let meta = serde_json::from_str(&read(&dir.join("wind-shape.json"))?)
            .map_err(|e| format!("wind-shape.json: {e}"))?;
        let bin = dir.join("wind-shape.bin");
        let bytes = std::fs::read(&bin).map_err(|e| format!("{}: {e}", bin.display()))?;
        Ok(Some(Self {
            model: PowerModel::new(params),
            units: EnergyUnits::parse(&read(&dir.join("units-energy.csv"))?, units)?,
            shapes: WindShapes::from_bytes(meta, &bytes)?,
            capacity: Capacity::parse(&read(&dir.join("capacity.csv"))?)?,
        }))
    }

    /// The series of the package days `from..to`, with the hydropower of the same days.
    pub fn season(
        &self,
        e: &EnergyConfig,
        package: &Package,
        normals: &WeatherNormals,
        (from, to): (usize, usize),
        hydro: &HydroDaily,
    ) -> Result<SeasonHours, String> {
        if from >= to || to > package.dates.len() {
            return Err("the weather of the season is not in the package".into());
        }
        let units = package.units();
        let day =
            |d: Date| days_from_civil(i64::from(d.year), i64::from(d.month), i64::from(d.day));
        let days: Vec<SupplyDay> = package.dates[from..to]
            .iter()
            .map(|d| SupplyDay {
                date: day(*d),
                recorded: self.shapes.day(day(*d)).is_some(),
            })
            .collect();
        let weather: Vec<UnitWeather> = package.forcing
            [from * units * VARIABLES..to * units * VARIABLES]
            .as_chunks::<VARIABLES>()
            .0
            .iter()
            .map(|v| UnitWeather {
                wind_2m_ms: f64::from(v[5]),
                radiation_mj: f64::from(v[4]),
                t_mean_c: 0.5 * (f64::from(v[1]) + f64::from(v[2])),
            })
            .collect();
        // Capacity in the middle of the season; after the table that of its last year. What comes
        // on top is the player's: the programme and the parks.
        let start = package.dates[from];
        let t = f64::from(start.year) + (f64::from(start.day_of_year()) + 45.0) / 365.25;
        let (wind_capacity_mw, pv_capacity_mw) = self.capacity.at(t);
        let supply = self.model.supply(&SupplyInput {
            units: &self.units,
            shapes: &self.shapes,
            wind_capacity_mw,
            pv_capacity_mw,
            days: &days,
            weather: &weather,
        })?;
        let last = e.history.last().map_or(i32::MAX, |h| h.year);
        let fleet_growth = if start.season_year() > last {
            let (wind, pv) = self.capacity.at(f64::from(last) + 0.5);
            let part = |mw: &[f64], then: f64, now: f64| {
                let sum: f64 = mw.iter().sum();
                (sum, if now > 0.0 { sum * then / now } else { 0.0 })
            };
            let w = part(&supply.wind_mw, wind, wind_capacity_mw);
            let p = part(&supply.pv_mw, pv, pv_capacity_mw);
            if w.1 + p.1 > 0.0 {
                (w.0 + p.0) / (w.1 + p.1)
            } else {
                1.0
            }
        } else {
            1.0
        };
        Ok(SeasonHours {
            fleet_growth,
            first_day: days[0].date,
            temperatures_c: (from..to).map(|d| normals.temp(package, d)).collect(),
            wind_mw: supply.wind_mw,
            pv_mw: supply.pv_mw,
            river_mwh: hydro.river_mwh.clone(),
            river_ref_mwh: hydro.river_ref_mwh.clone(),
            storage_mwh: hydro.storage_mwh.clone(),
            storage_ref_mwh: hydro.storage_ref_mwh.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_is_linear_between_the_ends_of_the_years() {
        let c =
            Capacity::parse("year,wind_mw,pv_mw,source\n2001,300,30,x\n2000,100,10,x\n").unwrap();
        assert_eq!(c.at(2000.5), (0.0, 0.0));
        assert_eq!(c.at(2001.0), (100.0, 10.0));
        assert_eq!(c.at(2001.5), (200.0, 20.0));
        assert_eq!(c.at(2002.0), (300.0, 30.0));
        assert_eq!(c.at(2050.0), (300.0, 30.0));
        assert!(Capacity::parse("year,wind_mw\n2000,1\n").is_err());
        assert!(Capacity::parse("year,wind_mw,pv_mw\n2000,-1,2\n").is_err());
    }
}
