//! `upstream-cli country run ... --peaks-out CSV`: the annual maxima of the hourly and of the daily
//! flow at every gauge, with the hourly quick-flow paths the game runs
//! (`docs/modules/subdaily.md`, section 2.1). The paths leave the daily flows as they are, so one
//! country run scores the daily discharge and the flood peaks of a parameter set together, without
//! a game package. `pipeline/compare_peaks.py` compares the table with the eHYD maxima.
//!
//! Columns: `hzb,unit,year,hourly_m3s,daily_m3s` (the annual maxima, which may fall on different
//! days) and, for the day of the hourly maximum, its date, the day's mean flow, the unit's rain and
//! wettest hour (mm), its surface runoff, the infiltration excess in it and its upper-zone quick
//! flow (mm over the unit).

use std::collections::BTreeMap;

use upstream_sim::basin::{Basin, BasinDay, UnitGeometry};
use upstream_sim::channel::reach_slopes;
use upstream_sim::quickflow::QuickPaths;
use upstream_sim::subdaily::catchment_lag_hours;

/// Maxima of one gauge in one year.
#[derive(Clone, Debug, Default)]
struct Year {
    hourly_m3s: f64,
    daily_m3s: f64,
    /// The day of the hourly maximum.
    date: String,
    mean_m3s: f64,
    rain_mm: f64,
    wettest_hour_mm: f64,
    surface_mm: f64,
    excess_mm: f64,
    upper_mm: f64,
}

pub(crate) struct Recorder {
    path: String,
    /// Per gauge, by year.
    years: Vec<BTreeMap<i32, Year>>,
}

impl Recorder {
    /// Attaches the quick-flow paths to the hourly step of `basin` (which needs `--hourly`).
    pub(crate) fn attach(
        path: &str,
        basin: &mut Basin,
        geometry: &[UnitGeometry],
    ) -> Result<Self, String> {
        let outlets: Vec<f64> = geometry.iter().map(|g| g.outlet_elevation_m).collect();
        let lags = (basin.river.reaches.iter().zip(geometry))
            .map(|(r, g)| {
                catchment_lag_hours(r.area_km2, g.mean_elevation_m - g.outlet_elevation_m)
            })
            .collect();
        let slopes = reach_slopes(&basin.river.reaches, &outlets);
        let layer = basin
            .subdaily
            .as_mut()
            .ok_or("--peaks-out needs --hourly")?;
        layer.record_hours = true;
        let areas = basin.river.reaches.iter().map(|r| r.area_km2);
        layer.quick = Some(QuickPaths::new(lags, slopes).with_areal_rain(areas));
        Ok(Self {
            path: path.to_string(),
            years: Vec::new(),
        })
    }

    /// Records the day `d` at the gauge units `watched`.
    pub(crate) fn day(&mut self, date: &str, watched: &[usize], d: &BasinDay) {
        self.years.resize(watched.len(), BTreeMap::new());
        let year = crate::year_of(date);
        for (years, &u) in self.years.iter_mut().zip(watched) {
            let y = years.entry(year).or_default();
            y.daily_m3s = y.daily_m3s.max(d.outflow[u]);
            let Some(Some(h)) = d.subdaily.get(u) else {
                continue;
            };
            if h.peak_m3s <= y.hourly_m3s {
                continue;
            }
            y.hourly_m3s = h.peak_m3s;
            y.date = date.to_string();
            y.mean_m3s = h.daily_m3s;
            y.rain_mm = h.rain_mm.iter().sum();
            y.wettest_hour_mm = h.rain_mm.iter().copied().fold(0.0, f64::max);
            if let Some(q) = d.quick.get(u) {
                y.surface_mm = q.surface_mm;
                y.excess_mm = q.excess_mm;
                y.upper_mm = q.upper_mm;
            }
        }
    }

    /// Writes the table; `gauges` are the number and the unit of every gauge.
    pub(crate) fn write(&self, gauges: &[(&str, usize)]) -> Result<(), String> {
        let mut text = String::from(
            "hzb,unit,year,hourly_m3s,daily_m3s,date,mean_m3s,rain_mm,wettest_hour_mm,surface_mm,excess_mm,upper_mm\n",
        );
        for ((hzb, unit), years) in gauges.iter().zip(&self.years) {
            for (year, y) in years {
                text.push_str(&format!(
                    "{hzb},{unit},{year},{:.3},{:.3},{},{:.3},{:.2},{:.2},{:.3},{:.3},{:.3}\n",
                    y.hourly_m3s,
                    y.daily_m3s,
                    y.date,
                    y.mean_m3s,
                    y.rain_mm,
                    y.wettest_hour_mm,
                    y.surface_mm,
                    y.excess_mm,
                    y.upper_mm
                ));
            }
        }
        std::fs::write(&self.path, text).map_err(|e| format!("{}: {e}", self.path))
    }
}
