//! Sub-daily hydrology in the game (roadmap item 18, `docs/modules/subdaily.md`): the hourly
//! step nested in the daily model for the small catchments and the towns with storm-water
//! basins ([`upstream_sim::subdaily`]). This file attaches the layer, records the highest hourly
//! peak of every nested unit per season, and gives the season messages (flash floods), the
//! inspector rows of the Rivers view and the data of its hydrograph chart.

use std::path::Path;

use upstream_sim::basin::BasinDay;
use upstream_sim::channel::reach_slopes;
use upstream_sim::quickflow::QuickPaths;
use upstream_sim::rain_cascade::CascadeParams;
use upstream_sim::subdaily::{SubdailyLayer, catchment_lag_hours, network_streams};

use crate::calendar::Date;
use crate::game::Game;

/// Settings of the nesting (`regions/common/subdaily.toml`).
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Units with at most this upstream area run the hourly step, km2.
    pub nest_upstream_km2: f64,
    /// A flash flood: an hourly peak of at least this specific discharge, m3/s per km2 of
    /// upstream area, and at least `flash_ratio` times the day's mean flow.
    pub flash_specific_m3s_km2: f64,
    pub flash_ratio: f64,
    /// A flash flood follows rain: at least this much in the wettest hour of the day, mm, and
    /// the peak not before the first such hour.
    pub flash_rain_mm_h: f64,
    /// Surface runoff and upper-zone quick flow with their own time constants, passed down the
    /// network by the hour (`upstream_sim::quickflow`); off: one reservoir per unit.
    pub quick_paths: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            nest_upstream_km2: 150.0,
            flash_specific_m3s_km2: 0.5,
            flash_ratio: 1.5,
            flash_rain_mm_h: 2.0,
            quick_paths: false,
        }
    }
}

impl Settings {
    fn from_toml(text: &str) -> Result<Self, String> {
        let root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let mut s = Self::default();
        let get = |k: &str| -> Option<f64> {
            let v = root.get(k)?;
            let v = v.as_table().and_then(|t| t.get("value")).unwrap_or(v);
            v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
        };
        if let Some(v) = get("nest_upstream_km2") {
            s.nest_upstream_km2 = v;
        }
        if let Some(v) = get("flash_specific_m3s_km2") {
            s.flash_specific_m3s_km2 = v;
        }
        if let Some(v) = get("flash_ratio") {
            s.flash_ratio = v;
        }
        if let Some(v) = get("flash_rain_mm_h") {
            s.flash_rain_mm_h = v;
        }
        if let Some(v) = get("quick_paths") {
            s.quick_paths = v > 0.5;
        }
        Ok(s)
    }
}

/// The highest hourly peak of a nested unit in a season.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FlashPeak {
    pub date: Date,
    /// Instantaneous peak and the day's mean outflow, m3/s.
    pub peak_m3s: f64,
    pub daily_m3s: f64,
    /// Flow at the unit outlet in each hour of that day, m3/s, and the rain of each hour, mm.
    pub hours_m3s: [f64; 24],
    pub rain_mm: [f64; 24],
    /// Storm-water basins of the unit that day: inflow and throttled outflow, m3/s per hour.
    pub storm_in_m3s: [f64; 24],
    pub storm_out_m3s: [f64; 24],
}

/// Peaks of the nested units: the season being played and the past seasons.
#[derive(Clone, Debug, Default)]
pub struct FlashRecord {
    pub settings: Settings,
    /// Upstream area of every unit, km2.
    pub upstream_km2: Vec<f64>,
    /// The highest peak of every nested unit in the season being played or last played.
    pub season: Vec<Option<FlashPeak>>,
    /// Per season played: (decimal year of its start, highest peak per unit, NaN if not nested).
    pub history: Vec<(f64, Vec<f64>)>,
    /// Highest hourly urban inflow and throttled outflow of the basins per unit in the season,
    /// m3/s.
    pub storm_peaks: Vec<(f64, f64)>,
}

impl FlashRecord {
    /// A new season.
    pub fn begin_season(&mut self, units: usize) {
        self.season = vec![None; units];
        self.storm_peaks = vec![(0.0, 0.0); units];
    }

    /// Keeps the day's hours where they beat the season's peak.
    pub fn record_day(&mut self, d: &BasinDay, date: Date) {
        for (u, h) in d.subdaily.iter().enumerate() {
            let Some(h) = h else { continue };
            if let Some(sp) = self.storm_peaks.get_mut(u) {
                let max = |a: &[f64; 24]| a.iter().copied().fold(0.0, f64::max);
                sp.0 = sp.0.max(max(&h.storm_in_m3s));
                sp.1 = sp.1.max(max(&h.storm_out_m3s));
            }
            let Some(slot) = self.season.get_mut(u) else {
                continue;
            };
            if slot.as_ref().is_some_and(|p| p.peak_m3s >= h.peak_m3s) {
                continue;
            }
            *slot = Some(FlashPeak {
                date,
                peak_m3s: h.peak_m3s,
                daily_m3s: h.daily_m3s,
                hours_m3s: h.flow_m3s,
                rain_mm: h.rain_mm,
                storm_in_m3s: h.storm_in_m3s,
                storm_out_m3s: h.storm_out_m3s,
            });
        }
    }

    /// Closes the season that started at `t` (decimal year).
    pub fn end_season(&mut self, t: f64) {
        let peaks = self
            .season
            .iter()
            .map(|p| p.as_ref().map_or(f64::NAN, |p| p.peak_m3s))
            .collect();
        self.history.push((t, peaks));
    }

    /// Whether the season's peak of `unit` is a flash flood.
    pub fn is_flash(&self, unit: usize) -> bool {
        let (Some(Some(p)), Some(a)) = (self.season.get(unit), self.upstream_km2.get(unit)) else {
            return false;
        };
        let peak_hour = p
            .hours_m3s
            .iter()
            .enumerate()
            .max_by(|x, y| x.1.total_cmp(y.1))
            .map_or(0, |x| x.0);
        let first_wet = p
            .rain_mm
            .iter()
            .position(|r| *r >= self.settings.flash_rain_mm_h);
        p.peak_m3s >= self.settings.flash_specific_m3s_km2 * a
            && p.peak_m3s >= self.settings.flash_ratio * p.daily_m3s.max(1e-9)
            && first_wet.is_some_and(|h| peak_hour >= h)
    }
}

/// Attaches the hourly step to the game when the region has a cascade table
/// (`regions/<region>/rain_cascade.toml`) and the nesting settings (`regions/common/
/// subdaily.toml`): the units with at most `nest_upstream_km2` of upstream area are nested; the
/// lag of each from Giandotti's time of concentration over a flow path after Hack's law;
/// `positions_km` the units' centroids in the projected coordinates of the package (km, x towards
/// the east), their places in the moving storm field of the cascade (empty, for a package without
/// `origin_x` and `origin_y` in `terrain.json`: the shared storms of `storm_km2`, with a warning
/// on stderr).
pub fn attach(
    game: &mut Game,
    regions_dir: &Path,
    region: &str,
    positions_km: &[(f64, f64)],
) -> Result<(), String> {
    let (Ok(cascade), Ok(settings)) = (
        std::fs::read_to_string(regions_dir.join(region).join("rain_cascade.toml")),
        std::fs::read_to_string(regions_dir.join("common").join("subdaily.toml")),
    ) else {
        return Ok(());
    };
    let cascade = CascadeParams::from_toml(&cascade)?;
    let settings = Settings::from_toml(&settings)?;
    let package = game.package();
    let n = package.reaches.len();
    let mut upstream = vec![0.0; n];
    for (u, r) in package.reaches.iter().enumerate() {
        let mut v = Some(u);
        while let Some(k) = v {
            upstream[k] += r.area_km2;
            v = package.reaches[k].downstream;
        }
    }
    let nested: Vec<bool> = upstream
        .iter()
        .map(|a| *a <= settings.nest_upstream_km2)
        .collect();
    let basin = game.basin();
    let lag: Vec<f64> = (0..n)
        .map(|u| {
            let g = &package.geometry[u];
            let height_m = g.mean_elevation_m - g.outlet_elevation_m;
            // The daily model releases the quick flow from the upper zone with the storage
            // coefficient k0 (days); on the hour it passes that store, then the channel to the
            // outlet: one linear reservoir with the sum of both (mean residence times of
            // reservoirs in series add).
            let k0 = basin
                .unit_land
                .as_ref()
                .and_then(|v| v.get(u))
                .unwrap_or(&basin.params.land)
                .k0;
            catchment_lag_hours(upstream[u], height_m) + 24.0 * k0.max(0.0)
        })
        .collect();
    let mut layer = SubdailyLayer::new(cascade, nested, lag, 0x5EED_0018);
    layer.streams = network_streams(&layer.cascade, &basin.river.reaches);
    layer.set_positions(positions_km.to_vec());
    if settings.quick_paths {
        // Inside the unit: overland flow and the streams of its own area. The rivers of the
        // units upstream are routed reach by reach.
        let package = game.package();
        let lag = (0..n)
            .map(|u| {
                let g = &package.geometry[u];
                catchment_lag_hours(
                    package.reaches[u].area_km2,
                    g.mean_elevation_m - g.outlet_elevation_m,
                )
            })
            .collect();
        let outlets: Vec<f64> = (package.geometry.iter())
            .map(|g| g.outlet_elevation_m)
            .collect();
        let slopes = reach_slopes(&package.reaches, &outlets);
        let areas = package.reaches.iter().map(|r| r.area_km2);
        layer.quick = Some(QuickPaths::new(lag, slopes).with_areal_rain(areas));
    }
    game.basin_mut().subdaily = Some(layer);
    game.subdaily = FlashRecord {
        settings,
        upstream_km2: upstream,
        ..FlashRecord::default()
    };
    Ok(())
}

/// Flash floods of the last season, per unit.
pub fn season_messages(game: &Game) -> Vec<(usize, String)> {
    let r = &game.subdaily;
    (0..r.season.len())
        .filter(|&u| r.is_flash(u))
        .filter_map(|u| {
            let p = r.season[u].as_ref()?;
            let hour = p
                .hours_m3s
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map_or(0, |x| x.0);
            Some((
                u,
                format!(
                    "Flash flood in unit {u} on {}: the stream rose to {:.0} m3/s around {hour}:00, {:.1} times the day's mean, after {:.0} mm of rain in the wettest hour.",
                    p.date,
                    p.peak_m3s,
                    p.peak_m3s / p.daily_m3s.max(1e-9),
                    p.rain_mm.iter().copied().fold(0.0, f64::max)
                ),
            ))
        })
        .collect()
}

/// Inspector rows of the Rivers view for a nested unit.
pub fn extra_rows(game: &Game, view_id: &str, unit: usize) -> Vec<(String, String)> {
    if view_id != "rivers" {
        return Vec::new();
    }
    let r = &game.subdaily;
    let Some(Some(p)) = r.season.get(unit) else {
        return Vec::new();
    };
    let mut rows = vec![(
        "Hourly peak".into(),
        format!(
            "{:.1} m3/s on {} ({:.1} times the day's mean of {:.1} m3/s){}",
            p.peak_m3s,
            p.date,
            p.peak_m3s / p.daily_m3s.max(1e-9),
            p.daily_m3s,
            if r.is_flash(unit) {
                ": a flash flood"
            } else {
                ""
            }
        ),
    )];
    if let Some((inflow, outflow)) = r.storm_peaks.get(unit).filter(|s| s.0 > 0.0) {
        rows.push((
            "Storm-water basins".into(),
            format!(
                "the throttle held the town's hourly runoff of up to {inflow:.2} m3/s to {outflow:.2} m3/s"
            ),
        ));
    }
    rows
}

upstream_sim::snapshot! { FlashRecord {
    saved {
        season: Vec<Option<FlashPeak>>,
        history: Vec<(f64, Vec<f64>)>,
        storm_peaks: Vec<(f64, f64)>,
    }
    fixed { settings, upstream_km2 }
} }

#[cfg(test)]
mod tests {
    use super::*;

    fn record(rain_mm: [f64; 24], hours_m3s: [f64; 24]) -> FlashRecord {
        let peak = hours_m3s.iter().copied().fold(0.0, f64::max);
        FlashRecord {
            settings: Settings::default(),
            upstream_km2: vec![10.0],
            season: vec![Some(FlashPeak {
                date: Date {
                    year: 1950,
                    month: 3,
                    day: 19,
                },
                peak_m3s: peak,
                daily_m3s: 2.0,
                hours_m3s,
                rain_mm,
                storm_in_m3s: [0.0; 24],
                storm_out_m3s: [0.0; 24],
            })],
            ..FlashRecord::default()
        }
    }

    /// A rise after a burst of rain is a flash flood; the same hours without rain (yesterday's
    /// recession, snowmelt) or before the first wet hour are not.
    #[test]
    fn flash_floods_follow_rain() {
        let mut flow = [1.0; 24];
        flow[14] = 20.0;
        let mut rain = [0.0; 24];
        rain[13] = 12.0;
        assert!(record(rain, flow).is_flash(0));
        assert!(!record([0.0; 24], flow).is_flash(0));
        let mut drizzle = [0.0; 24];
        drizzle[13] = 0.1;
        assert!(!record(drizzle, flow).is_flash(0));
        let mut late = [0.0; 24];
        late[20] = 12.0;
        assert!(!record(late, flow).is_flash(0));
    }
}
