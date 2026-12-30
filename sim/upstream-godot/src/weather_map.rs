//! Weather on the map (`docs/modules/weather-map.md`): the weather of the season being played, per
//! unit and day, and the display fields the season playback of the front end draws
//! (`frontend/scripts/weather.gd`, `frontend/shaders/weather.gdshaderinc`). Display only: nothing
//! here feeds back into the simulation.
//!
//! What is drawn and where it comes from:
//!
//! - **Rain and snowfall**: the package weather of every unit and day (`forcing.f32`, mm a day),
//!   split into rain and snow with the unit's own linear partition between `t_snow` and `t_rain`
//!   (the land model's rule, [`upstream_sim::land`]) on the day's mean temperature; the snowfall
//!   carries the model's gauge-undercatch correction (`snow_correction`), so rain and snow add up
//!   to the precipitation the model takes in. On the days the
//!   playback slows down the hours come from the random cascade of the hourly step
//!   ([`upstream_sim::subdaily`]) where a unit runs it, else the day's rain is spread evenly.
//! - **Cloud cover**: from the day's solar radiation with the Angstrom formula (FAO-56, eq. 35,
//!   Allen et al. 1998): relative sunshine `n/N = (Rs / Ra - a_s) / b_s`, cloud `= 1 - n/N`; a day
//!   with precipitation counts at least `rain_cloud_min` cloudy.
//! - **Wind speed**: the daily wind at 2 m of the package weather (m/s).
//! - **Wind direction**: not in the package weather. A display field ([`wind_from_deg`]): the
//!   prevailing direction of `weather_map.toml`, veered by the day's change of the basin-mean
//!   temperature and a slow wobble. It is the same over the whole map on a day.
//!
//! The front end draws smooth fields, not unit patches: [`Raster`] averages the unit values over
//! blocks of display cells (about half a unit across), fills the blocks outside every unit from the
//! nearest covered block and smooths once with a 3 x 3 binomial filter.

use upstream_sim::{basin::BasinDay, pet};

use crate::{
    calendar::Date,
    package::{NO_UNIT, Package, VARIABLES},
};

/// Display rules (`regions/common/weather_map.toml`).
pub const SETTINGS_TEXT: &str = include_str!("../../../regions/common/weather_map.toml");

/// Display rules of the weather layer; see `weather_map.toml` for the meaning and sources.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Prevailing wind direction, degrees clockwise from north, the direction the wind comes from.
    pub prevailing_from_deg: f64,
    /// Largest veer from the prevailing direction, degrees, at a day-to-day change of
    /// `veer_per_k` kelvin.
    pub veer_deg: f64,
    pub veer_per_k: f64,
    /// Amplitude (degrees) and correlation length (days) of the slow wobble.
    pub wobble_deg: f64,
    pub wobble_days: f64,
    /// Displacement of the fields while the playback blends two days, km a day.
    pub drift_km_per_day: f64,
    /// Angstrom coefficients a_s and b_s.
    pub angstrom_a: f64,
    pub angstrom_b: f64,
    /// A day with at least `rain_cloud_mm` of precipitation is at least `rain_cloud_min` cloudy.
    pub rain_cloud_mm: f64,
    pub rain_cloud_min: f64,
    /// Heavy rain of one unit that slows the playback down, mm a day, and the most slow days a
    /// season.
    pub storm_mm_day: f64,
    pub slow_days_max: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self::from_toml(SETTINGS_TEXT).expect("regions/common/weather_map.toml is valid")
    }
}

impl Settings {
    /// Reads the settings; every key is required.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let get = |section: &str, key: &str| -> Result<f64, String> {
            let v = root
                .get(section)
                .and_then(|s| s.get(key))
                .ok_or_else(|| format!("weather_map.toml: [{section}] {key} is missing"))?;
            v.as_float()
                .or_else(|| v.as_integer().map(|i| i as f64))
                .ok_or_else(|| format!("weather_map.toml: [{section}] {key} is not a number"))
        };
        Ok(Self {
            prevailing_from_deg: get("wind", "prevailing_from_deg")?,
            veer_deg: get("wind", "veer_deg")?,
            veer_per_k: get("wind", "veer_per_k")?,
            wobble_deg: get("wind", "wobble_deg")?,
            wobble_days: get("wind", "wobble_days")?,
            drift_km_per_day: get("wind", "drift_km_per_day")?,
            angstrom_a: get("cloud", "angstrom_a")?,
            angstrom_b: get("cloud", "angstrom_b")?,
            rain_cloud_mm: get("cloud", "rain_cloud_mm")?,
            rain_cloud_min: get("cloud", "rain_cloud_min")?,
            storm_mm_day: get("storm", "storm_mm_day")?,
            slow_days_max: get("storm", "slow_days_max")?.max(0.0) as usize,
        })
    }
}

/// Weather of one unit on one day as the map draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UnitDay {
    /// Rain and snowfall, mm a day (they add up to the day's precipitation).
    pub rain_mm: f32,
    pub snow_mm: f32,
    /// Cloud cover, 0 (clear) to 1 (overcast).
    pub cloud: f32,
    /// Wind speed at 2 m, m/s.
    pub wind_ms: f32,
}

/// Share of the precipitation that falls as snow at the mean temperature `t_c` (degrees C): 1 at
/// or below `t_snow`, 0 at or above `t_rain`, linear between (the partition of the land model).
pub fn snow_share(t_c: f64, t_snow: f64, t_rain: f64) -> f64 {
    if t_c <= t_snow {
        1.0
    } else if t_c >= t_rain {
        0.0
    } else {
        (t_rain - t_c) / (t_rain - t_snow)
    }
}

/// Cloud cover (0 to 1) from the solar radiation `rs_mj` and the extraterrestrial radiation
/// `ra_mj` of the day (MJ m-2 a day) by the Angstrom formula, at least `rain_cloud_min` on a day
/// with `precip_mm` of at least `rain_cloud_mm`. Without radiation (polar night, a missing
/// value) the cover is 0.5, or the rain floor.
pub fn cloud_cover(rs_mj: f64, ra_mj: f64, precip_mm: f64, s: &Settings) -> f64 {
    let cloud = if ra_mj > 0.5 && rs_mj.is_finite() && s.angstrom_b > 0.0 {
        let sunshine = (rs_mj / ra_mj - s.angstrom_a) / s.angstrom_b;
        1.0 - sunshine.clamp(0.0, 1.0)
    } else {
        0.5
    };
    if precip_mm >= s.rain_cloud_mm {
        cloud.max(s.rain_cloud_min)
    } else {
        cloud
    }
}

/// Smooth noise of `t` in -1..1: values at whole numbers from a hash, cubic in between.
fn smooth_noise(t: f64) -> f64 {
    fn at(i: i64) -> f64 {
        let mut z = (i as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
    let i = t.floor();
    let f = t - i;
    let u = f * f * (3.0 - 2.0 * f);
    let i = i as i64;
    at(i) + (at(i + 1) - at(i)) * u
}

/// Days from a fixed origin to `date` (a continuous day count for the wobble).
fn day_number(date: Date) -> f64 {
    f64::from(date.year) * 365.2425 + f64::from(date.day_of_year())
}

/// Display wind direction of a day, degrees clockwise from north that the wind comes from: the
/// prevailing direction, veered towards the north (a fall of the basin-mean temperature from the
/// day before, `dt_k` < 0) or the south (a rise) by up to `veer_deg`, plus the slow wobble.
pub fn wind_from_deg(dt_k: f64, date: Date, s: &Settings) -> f64 {
    let veer = if s.veer_per_k > 0.0 {
        (-dt_k / s.veer_per_k).clamp(-1.0, 1.0) * s.veer_deg
    } else {
        0.0
    };
    let wobble = s.wobble_deg * smooth_noise(day_number(date) / s.wobble_days.max(0.1));
    (s.prevailing_from_deg + veer + wobble).rem_euclid(360.0)
}

/// Unit vector the wind blows towards in map coordinates (x east, z south) for a direction it
/// comes from (`from_deg`, clockwise from north).
pub fn towards(from_deg: f64) -> [f64; 2] {
    let a = from_deg.to_radians();
    [-a.sin(), a.cos()]
}

/// Area-weighted basin means of a day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BasinWeather {
    /// Rain and snowfall, mm; cloud cover 0 to 1; wind m/s.
    pub rain_mm: f64,
    pub snow_mm: f64,
    pub cloud: f64,
    pub wind_ms: f64,
    /// Largest precipitation of a unit that day, mm.
    pub max_mm: f64,
}

/// The weather of the season being played (or last played).
#[derive(Clone, Debug, Default)]
pub struct SeasonWeather {
    pub settings: Settings,
    /// Date of every day.
    pub dates: Vec<Date>,
    /// Weather of every unit, per day.
    pub units: Vec<Vec<UnitDay>>,
    /// Precipitation of every hour, mm, per day and unit, where the unit ran the hourly step.
    pub hours: Vec<Vec<Option<[f32; 24]>>>,
    /// Area-weighted basin-mean temperature of every day and of the day before the season, degrees C.
    pub mean_temp_c: Vec<f64>,
    pub temp_before_c: f64,
}

/// Area-weighted mean of the daily mean temperature over the units on day index `day`.
fn mean_temperature(package: &Package, day: usize) -> f64 {
    let n = package.units();
    let values = &package.forcing[day * n * VARIABLES..(day + 1) * n * VARIABLES];
    let (mut sum, mut area) = (0.0, 0.0);
    for (u, r) in package.reaches.iter().enumerate() {
        let t = 0.5 * (f64::from(values[u * VARIABLES + 1]) + f64::from(values[u * VARIABLES + 2]));
        if t.is_finite() {
            sum += t * r.area_km2;
            area += r.area_km2;
        }
    }
    if area > 0.0 { sum / area } else { 0.0 }
}

impl SeasonWeather {
    /// Starts a new season whose first day has index `first_day` in the package.
    pub fn begin(&mut self, package: &Package, first_day: usize) {
        self.dates.clear();
        self.units.clear();
        self.hours.clear();
        self.mean_temp_c.clear();
        self.temp_before_c = mean_temperature(package, first_day.saturating_sub(1));
    }

    /// Records day index `day` of the package with the model's day `d` (its hours).
    pub fn record_day(&mut self, package: &Package, day: usize, d: &BasinDay) {
        let n = package.units();
        let values = &package.forcing[day * n * VARIABLES..(day + 1) * n * VARIABLES];
        let date = package.dates[day];
        let sun = pet::SunDay::new(date.day_of_year());
        let mut row = Vec::with_capacity(n);
        for u in 0..n {
            let v = |k: usize| f64::from(values[u * VARIABLES + k]);
            let p = if v(0).is_finite() { v(0).max(0.0) } else { 0.0 };
            // With the factor of the regional water balance, which the model's rain carries too.
            let p = p * package.precipitation_factor.as_ref().map_or(1.0, |f| f[u]);
            let t = 0.5 * (v(1) + v(2));
            let (params, _, _) = package.unit_params(u);
            // Snowfall with the model's gauge-undercatch correction, as the land step takes it.
            let share = if t.is_finite() {
                snow_share(t, params.land.t_snow, params.land.t_rain)
            } else {
                0.0
            };
            let snow = p * share * params.land.snow_correction;
            let p = p * (1.0 - share) + snow;
            let ra = pet::radiation_on(package.latitude_deg[u], &sun);
            let wind = if v(5).is_finite() { v(5).max(0.0) } else { 0.0 };
            row.push(UnitDay {
                rain_mm: (p - snow) as f32,
                snow_mm: snow as f32,
                cloud: cloud_cover(v(4), ra, p, &self.settings) as f32,
                wind_ms: wind as f32,
            });
        }
        let hours = (0..n)
            .map(|u| {
                d.subdaily
                    .get(u)
                    .and_then(|h| h.as_ref())
                    .map(|h| h.rain_mm.map(|x| x.max(0.0) as f32))
            })
            .collect();
        self.dates.push(date);
        self.units.push(row);
        self.hours.push(hours);
        self.mean_temp_c.push(mean_temperature(package, day));
    }

    /// Days recorded.
    pub fn days(&self) -> usize {
        self.dates.len()
    }

    /// Basin means of day `day`, weighted by the unit areas `area_km2`.
    pub fn basin_day(&self, day: usize, area_km2: &[f64]) -> BasinWeather {
        let mut b = BasinWeather::default();
        let mut total = 0.0;
        for (x, &a) in self.units[day].iter().zip(area_km2) {
            b.rain_mm += a * f64::from(x.rain_mm);
            b.snow_mm += a * f64::from(x.snow_mm);
            b.cloud += a * f64::from(x.cloud);
            b.wind_ms += a * f64::from(x.wind_ms);
            b.max_mm = b.max_mm.max(f64::from(x.rain_mm + x.snow_mm));
            total += a;
        }
        if total > 0.0 {
            b.rain_mm /= total;
            b.snow_mm /= total;
            b.cloud /= total;
            b.wind_ms /= total;
        }
        b
    }

    /// Display wind direction of every day (see [`wind_from_deg`]), degrees it comes from.
    pub fn wind_from(&self) -> Vec<f64> {
        let mut before = self.temp_before_c;
        self.dates
            .iter()
            .zip(&self.mean_temp_c)
            .map(|(&date, &t)| {
                let from = wind_from_deg(t - before, date, &self.settings);
                before = t;
                from
            })
            .collect()
    }

    /// Rain of every hour of day `day` per unit, mm: the cascade's hours of the unit times its rain
    /// share of the day where it ran the hourly step, else the day's rain spread evenly.
    pub fn hour_rain(&self, day: usize) -> Vec<[f32; 24]> {
        self.units[day]
            .iter()
            .zip(&self.hours[day])
            .map(|(x, h)| {
                let total = x.rain_mm + x.snow_mm;
                match h {
                    Some(h) if total > 0.0 => h.map(|v| v * x.rain_mm / total),
                    _ => [x.rain_mm / 24.0; 24],
                }
            })
            .collect()
    }
}

/// A happening the playback marks on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Day index in the season and hour of the day (`None`: no hour known).
    pub day: usize,
    pub hour: Option<usize>,
    pub unit: usize,
    /// `flash_flood`, or a hazard id (`debris_flow`, `avalanche`, `ice_jam`).
    pub kind: String,
    /// Specific peak of a flash flood (m3/s per km2 of upstream area), the hazard's magnitude
    /// otherwise (ice cm, rain or snow mm).
    pub magnitude: f64,
}

/// Days on which the playback slows down to show the hours: days with a flash flood (largest
/// first), then with a debris flow, then the wettest day when a unit got at least `storm_mm_day`; at
/// most `slow_days_max`, in order.
pub fn slow_days(events: &[Event], max_mm: &[f64], s: &Settings) -> Vec<usize> {
    let mut storms: Vec<&Event> = events
        .iter()
        .filter(|e| e.kind == "flash_flood" || e.kind == "debris_flow")
        .collect();
    // Flash floods first (by their specific peak), then debris flows (by the day's rain).
    storms.sort_by(|a, b| {
        (a.kind != "flash_flood")
            .cmp(&(b.kind != "flash_flood"))
            .then(b.magnitude.total_cmp(&a.magnitude))
    });
    let mut days: Vec<usize> = Vec::new();
    for e in storms {
        if days.len() < s.slow_days_max && !days.contains(&e.day) {
            days.push(e.day);
        }
    }
    let wettest = max_mm
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .filter(|(_, m)| **m >= s.storm_mm_day);
    if let Some((day, _)) = wettest
        && days.len() < s.slow_days_max
        && !days.contains(&day)
    {
        days.push(day);
    }
    days.sort_unstable();
    days
}

/// Smooth display field over the display grid: blocks of `texel_cells` x `texel_cells` display
/// cells.
#[derive(Clone, Debug)]
pub struct Raster {
    pub width: usize,
    pub height: usize,
    /// Display cells per block side.
    pub texel_cells: usize,
    /// Units of every block with their share of its unit cells.
    cover: Vec<Vec<(u32, f32)>>,
    /// Block that an empty block takes its value from (itself when covered).
    source: Vec<u32>,
}

impl Raster {
    /// Blocks about half the mean unit across, at most `max_side` blocks along the longer side of
    /// the `width` x `height` display grid with the unit of every cell (`unit`, [`NO_UNIT`]
    /// outside); units at or above `units` are ignored.
    pub fn new(width: usize, height: usize, unit: &[u16], units: usize, max_side: usize) -> Self {
        assert_eq!(unit.len(), width * height, "one unit per display cell");
        let covered = unit
            .iter()
            .filter(|&&u| u != NO_UNIT && usize::from(u) < units)
            .count();
        let mean_cells = covered as f64 / units.max(1) as f64;
        let by_unit = ((mean_cells.sqrt() / 2.0).round() as usize).max(1);
        let by_side = width.max(height).div_ceil(max_side.max(1));
        let k = by_unit.max(by_side).max(1);
        let (w, h) = (width.div_ceil(k), height.div_ceil(k));
        let mut cover: Vec<Vec<(u32, f32)>> = vec![Vec::new(); w * h];
        for (i, &u) in unit.iter().enumerate() {
            if u == NO_UNIT || usize::from(u) >= units {
                continue;
            }
            let t = (i / width / k) * w + (i % width) / k;
            match cover[t].iter_mut().find(|(v, _)| *v == u32::from(u)) {
                Some(entry) => entry.1 += 1.0,
                None => cover[t].push((u32::from(u), 1.0)),
            }
        }
        for c in &mut cover {
            let total: f32 = c.iter().map(|x| x.1).sum();
            for x in c.iter_mut() {
                x.1 /= total;
            }
        }
        // Nearest covered block of every empty one (breadth-first from all covered blocks).
        let mut source: Vec<u32> = vec![u32::MAX; w * h];
        let mut queue = std::collections::VecDeque::new();
        for (t, c) in cover.iter().enumerate() {
            if !c.is_empty() {
                source[t] = t as u32;
                queue.push_back(t);
            }
        }
        while let Some(t) = queue.pop_front() {
            let (x, y) = (t % w, t / w);
            let mut visit = |n: usize| {
                if source[n] == u32::MAX {
                    source[n] = source[t];
                    queue.push_back(n);
                }
            };
            if x > 0 {
                visit(t - 1);
            }
            if x + 1 < w {
                visit(t + 1);
            }
            if y > 0 {
                visit(t - w);
            }
            if y + 1 < h {
                visit(t + w);
            }
        }
        for (t, s) in source.iter_mut().enumerate() {
            if *s == u32::MAX {
                *s = t as u32;
            }
        }
        Self {
            width: w,
            height: h,
            texel_cells: k,
            cover,
            source,
        }
    }

    /// The field of one value per unit: block means, empty blocks from the nearest covered block,
    /// smoothed with a 3 x 3 binomial filter (edges clamped). Non-finite values count as 0.
    pub fn field(&self, values: &[f32]) -> Vec<f32> {
        let mean: Vec<f32> = self
            .cover
            .iter()
            .map(|c| {
                c.iter()
                    .map(|&(u, share)| {
                        let v = values.get(u as usize).copied().unwrap_or(0.0);
                        if v.is_finite() { v * share } else { 0.0 }
                    })
                    .sum()
            })
            .collect();
        let filled: Vec<f32> = self.source.iter().map(|&s| mean[s as usize]).collect();
        let (w, h) = (self.width, self.height);
        let at = |x: isize, y: isize| -> f32 {
            let x = x.clamp(0, w as isize - 1) as usize;
            let y = y.clamp(0, h as isize - 1) as usize;
            filled[y * w + x]
        };
        let mut out = vec![0.0; w * h];
        for y in 0..h as isize {
            for x in 0..w as isize {
                let mut sum = 0.0;
                for (dy, wy) in [(-1, 1.0), (0, 2.0), (1, 1.0)] {
                    for (dx, wx) in [(-1, 1.0), (0, 2.0), (1, 1.0)] {
                        sum += wy * wx * at(x + dx, y + dy);
                    }
                }
                out[y as usize * w + x as usize] = sum / 16.0;
            }
        }
        out
    }
}

upstream_sim::snapshot! { SeasonWeather {
    saved {
        dates: Vec<Date>,
        units: Vec<Vec<UnitDay>>,
        hours: Vec<Vec<Option<[f32; 24]>>>,
        mean_temp_c: Vec<f64>,
        temp_before_c: f64,
    }
    fixed { settings }
} }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_of_the_table_parse() {
        let s = Settings::default();
        assert_eq!(s.prevailing_from_deg, 270.0);
        assert!(s.slow_days_max > 0 && s.storm_mm_day > 0.0);
        assert!(Settings::from_toml("[wind]\nveer_deg = 1\n").is_err());
    }

    #[test]
    fn snow_share_follows_the_linear_partition() {
        assert_eq!(snow_share(-5.0, -1.0, 2.0), 1.0);
        assert_eq!(snow_share(3.0, -1.0, 2.0), 0.0);
        assert!((snow_share(0.5, -1.0, 2.0) - 0.5).abs() < 1e-12);
    }

    /// FAO-56 eq. 35 with its default coefficients: Rs = 0.75 Ra on a clear day (n = N) and
    /// Rs = 0.25 Ra on an overcast one (n = 0).
    #[test]
    fn cloud_cover_from_the_angstrom_formula() {
        let s = Settings::default();
        assert!((cloud_cover(0.75 * 30.0, 30.0, 0.0, &s) - 0.0).abs() < 1e-12);
        assert!((cloud_cover(0.25 * 30.0, 30.0, 0.0, &s) - 1.0).abs() < 1e-12);
        assert!((cloud_cover(0.5 * 30.0, 30.0, 0.0, &s) - 0.5).abs() < 1e-12);
        // Rain falls from clouds.
        assert_eq!(cloud_cover(0.75 * 30.0, 30.0, 5.0, &s), s.rain_cloud_min);
        assert_eq!(cloud_cover(f64::NAN, 30.0, 0.0, &s), 0.5);
    }

    #[test]
    fn wind_veers_with_the_temperature_change() {
        let s = Settings {
            wobble_deg: 0.0,
            ..Settings::default()
        };
        let date = Date::new(1960, 5, 1);
        assert!((wind_from_deg(0.0, date, &s) - 270.0).abs() < 1e-9);
        // A cold front: from the north-west; a warm day: from the south-west.
        assert!((wind_from_deg(-6.0, date, &s) - 315.0).abs() < 1e-9);
        assert!((wind_from_deg(1.5, date, &s) - 247.5).abs() < 1e-9);
        // A west wind blows east; a north wind south (map z points south).
        let east = towards(270.0);
        assert!((east[0] - 1.0).abs() < 1e-12 && east[1].abs() < 1e-12);
        let south = towards(0.0);
        assert!(south[0].abs() < 1e-12 && (south[1] - 1.0).abs() < 1e-12);
        // The wobble stays within its amplitude and is continuous from day to day.
        let w = Settings::default();
        let mut last = wind_from_deg(0.0, date, &w);
        let mut d = date;
        for _ in 0..200 {
            d = d.next_day();
            let x = wind_from_deg(0.0, d, &w);
            assert!((x - 270.0).abs() <= w.wobble_deg + 1e-9);
            assert!((x - last).abs() <= w.wobble_deg + 1e-9, "the wobble jumps");
            last = x;
        }
    }

    #[test]
    fn slow_days_take_storms_first() {
        let s = Settings {
            slow_days_max: 2,
            ..Settings::default()
        };
        let ev = |day, kind: &str, magnitude| Event {
            day,
            hour: None,
            unit: 0,
            kind: kind.into(),
            magnitude,
        };
        let events = vec![
            ev(30, "flash_flood", 5.0),
            ev(10, "flash_flood", 9.0),
            ev(12, "ice_jam", 40.0),
            ev(10, "debris_flow", 60.0),
        ];
        let mut max_mm = vec![0.0; 90];
        max_mm[50] = 80.0;
        // Two days at most, flash floods first: the larger on day 10 (with the debris flow), then 30.
        assert_eq!(slow_days(&events, &max_mm, &s), vec![10, 30]);
        let one = Settings {
            slow_days_max: 1,
            ..s.clone()
        };
        assert_eq!(
            slow_days(
                &[ev(5, "debris_flow", 90.0), ev(7, "flash_flood", 0.6)],
                &max_mm,
                &one
            ),
            vec![7]
        );
        // Without events the wettest day, only when it is a storm.
        assert_eq!(slow_days(&[], &max_mm, &s), vec![50]);
        max_mm[50] = 10.0;
        assert!(slow_days(&[], &max_mm, &s).is_empty());
    }

    /// Two units side by side with a margin outside: block means, filled margin, smoothing.
    #[test]
    fn raster_fields_stay_within_the_unit_values_and_fill_the_margin() {
        let (w, h) = (40, 20);
        let mut unit = vec![NO_UNIT; w * h];
        for y in 4..16 {
            for x in 4..36 {
                unit[y * w + x] = if x < 20 { 0 } else { 1 };
            }
        }
        let r = Raster::new(w, h, &unit, 2, 512);
        assert!(r.texel_cells >= 1 && r.width * r.texel_cells >= w);
        // A constant stays constant everywhere, the margin included.
        for v in r.field(&[3.0, 3.0]) {
            assert!((v - 3.0).abs() < 1e-5);
        }
        let f = r.field(&[0.0, 10.0]);
        assert!(f.iter().all(|v| (0.0..=10.0).contains(v)));
        assert!(
            f[0] < 1.0 && f[r.width - 1] > 9.0,
            "the margin takes the nearest unit"
        );
        // The side limit coarsens the blocks.
        let small = Raster::new(w, h, &unit, 2, 4);
        assert!(small.width <= 4 && small.height <= 4);
        // Non-finite values count as nothing.
        assert!(r.field(&[f32::NAN, 0.0]).iter().all(|v| *v == 0.0));
    }
}
