//! Hourly wind of every state and record day, and the analogue days for generated weather.
//!
//! `wind-shape.bin` holds two blocks of unsigned bytes: first `days x states x 24` codes of the
//! hourly wind speed over the mean speed of the day ([`SHAPE_CODES_PER_UNIT`] codes per unit), then
//! `days x states` codes of the mean wind at 2 m of the day ([`MEAN_CODES_PER_MS`] codes per
//! m/s), by which an analogue day is chosen. `wind-shape.json` is [`ShapeMeta`]. The hours are
//! those of the day in standard time; the mean is that of the day of the daily forcing (UTC), so that
//! the daily wind of the forcing times the shape gives back the hours of the reanalysis.

use super::{PowerParams, day_of_year};
use crate::weather::calendar::parse_date;

/// Hours of a day.
pub const HOURS: usize = 24;

/// Codes per unit of the hourly factor: steps of 1/64, up to 3.98.
pub const SHAPE_CODES_PER_UNIT: f64 = 64.0;

/// Codes per m/s of the daily mean wind at 2 m: steps of 0.05 m/s, up to 12.75 m/s.
pub const MEAN_CODES_PER_MS: f64 = 20.0;

/// A state of the shape file.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShapeState {
    pub code: String,
    /// Centre of the solar capacity of the state, degrees north and east.
    pub latitude_deg: f64,
    pub longitude_deg: f64,
}

/// Description of the shape file.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShapeMeta {
    /// First day, `YYYY-MM-DD`; the days are consecutive.
    pub first_date: String,
    pub days: usize,
    /// Standard time of the hours minus UTC, hours.
    pub utc_offset_h: f64,
    pub states: Vec<ShapeState>,
    /// Origin and terms of the data.
    pub source: String,
}

/// Hourly wind shapes of the record.
#[derive(Clone, Debug, PartialEq)]
pub struct WindShapes {
    meta: ShapeMeta,
    first_day: i64,
    /// Day of the year (1 to 366) of every day.
    day_of_year: Vec<u32>,
    shape: Vec<u8>,
    mean: Vec<u8>,
}

/// Byte of `value` at `per_unit` codes per unit; values beyond the range take the last code.
fn encode(value: f64, per_unit: f64) -> u8 {
    (value * per_unit).round().clamp(0.0, 255.0) as u8
}

impl WindShapes {
    /// Reads the content of `wind-shape.bin` with its description.
    pub fn from_bytes(meta: ShapeMeta, bytes: &[u8]) -> Result<Self, String> {
        let first_day = parse_date(&meta.first_date)?;
        let cells = meta.days * meta.states.len();
        if cells == 0 || bytes.len() != cells * (HOURS + 1) {
            return Err(format!(
                "wind shapes: {} bytes, expected {} days x {} states x {}",
                bytes.len(),
                meta.days,
                meta.states.len(),
                HOURS + 1
            ));
        }
        let (shape, mean) = bytes.split_at(cells * HOURS);
        Ok(Self {
            first_day,
            day_of_year: (0..meta.days as i64)
                .map(|d| day_of_year(first_day + d))
                .collect(),
            shape: shape.to_vec(),
            mean: mean.to_vec(),
            meta,
        })
    }

    /// Content of `wind-shape.bin`.
    pub fn to_bytes(&self) -> Vec<u8> {
        [self.shape.as_slice(), self.mean.as_slice()].concat()
    }

    /// Builds the shapes from hourly wind speeds. `speed[state]` holds the speeds at the full hours
    /// from 00 UTC of the first day of `meta` on (m/s, any height), `to_2m` converts them to 2 m. The
    /// speed of an hour is the mean of the speeds at its start and its end; hours outside the record take
    /// its first or last speed. The offset to UTC must be in whole hours.
    pub fn build(meta: ShapeMeta, speed: &[Vec<f32>], to_2m: f64) -> Result<Self, String> {
        let hours = meta.days * HOURS;
        if speed.len() != meta.states.len() || speed.iter().any(|s| s.len() < hours) {
            return Err("wind shapes: the speeds do not cover the days and states".into());
        }
        if meta.utc_offset_h.fract() != 0.0 {
            return Err("wind shapes: the UTC offset must be in whole hours".into());
        }
        let offset = meta.utc_offset_h as i64;
        let cells = meta.days * meta.states.len();
        let mut bytes = Vec::with_capacity(cells * (HOURS + 1));
        let mut means = Vec::with_capacity(cells);
        for d in 0..meta.days {
            for s in speed {
                let at = |h: i64| f64::from(s[h.clamp(0, s.len() as i64 - 1) as usize]);
                let day = &s[d * HOURS..(d + 1) * HOURS];
                let mean = day.iter().map(|v| f64::from(*v)).sum::<f64>() / HOURS as f64;
                if !mean.is_finite() {
                    return Err(format!("wind shapes: no wind speed on day {d}"));
                }
                means.push(encode(mean * to_2m, MEAN_CODES_PER_MS));
                bytes.extend((0..HOURS as i64).map(|h| {
                    let start = d as i64 * HOURS as i64 + h - offset;
                    let v = 0.5 * (at(start) + at(start + 1));
                    let factor = if mean > 0.0 { v / mean } else { 1.0 };
                    encode(factor, SHAPE_CODES_PER_UNIT)
                }));
            }
        }
        bytes.extend(means);
        Self::from_bytes(meta, &bytes)
    }

    pub fn meta(&self) -> &ShapeMeta {
        &self.meta
    }

    /// Index of the calendar day `date`, when the record holds it.
    pub fn day(&self, date: i64) -> Option<usize> {
        usize::try_from(date - self.first_day)
            .ok()
            .filter(|d| *d < self.meta.days)
    }

    /// Calendar day of the record day `day`.
    pub fn date(&self, day: usize) -> i64 {
        self.first_day + day as i64
    }

    /// The shapes of the first `days` days, for a test of the analogue days on the later ones.
    pub fn first_days(&self, days: usize) -> Self {
        let mut out = self.clone();
        out.meta.days = days.min(self.meta.days);
        let cells = out.meta.days * out.meta.states.len();
        out.day_of_year.truncate(out.meta.days);
        out.shape.truncate(cells * HOURS);
        out.mean.truncate(cells);
        out
    }

    /// Hourly wind speed over the daily mean of the state `state` on the record day `day`.
    pub fn shape(&self, day: usize, state: usize) -> [f64; HOURS] {
        let start = (day * self.meta.states.len() + state) * HOURS;
        std::array::from_fn(|h| f64::from(self.shape[start + h]) / SHAPE_CODES_PER_UNIT)
    }

    /// Mean wind at 2 m of the state `state` on the record day `day`, m/s.
    pub fn mean_2m_ms(&self, day: usize, state: usize) -> f64 {
        f64::from(self.mean[day * self.meta.states.len() + state]) / MEAN_CODES_PER_MS
    }

    /// The record day that lends its hours to a day of generated weather: among the days of all
    /// years at most [`PowerParams::analogue_window_days`] away in the year, the one with the
    /// smallest squared difference of the mean wind of the states on the day before, the day itself and
    /// the day after. `means` holds these three days (m/s at 2 m per state; `None` where unknown),
    /// `importance` the weight of every state (its share in the wind power). The days before and
    /// after count [`PowerParams::analogue_neighbour_weight`]: they tell a rising wind
    /// from a falling one. Of equal days the earliest is taken. `None` when no record day lies in the
    /// window.
    pub fn analogue(
        &self,
        p: &PowerParams,
        day_of_year: u32,
        means: [Option<&[f64]>; 3],
        importance: &[f64],
    ) -> Option<usize> {
        let mut best: Option<(f64, usize)> = None;
        // The first and last record day have no neighbour on one side.
        for day in 1..self.meta.days.saturating_sub(1) {
            let away = f64::from(self.day_of_year[day].abs_diff(day_of_year));
            if away.min(365.25 - away) > p.analogue_window_days {
                continue;
            }
            let mut distance = 0.0;
            for (k, target) in means.iter().enumerate() {
                let Some(target) = target else { continue };
                let weight = if k == 1 {
                    1.0
                } else {
                    p.analogue_neighbour_weight
                };
                for (s, (value, importance)) in target.iter().zip(importance).enumerate() {
                    let difference = value - self.mean_2m_ms(day + k - 1, s);
                    distance += weight * importance * difference * difference;
                }
            }
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, day));
            }
        }
        best.map(|(_, day)| day)
    }
}
