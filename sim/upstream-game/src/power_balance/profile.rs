//! Hourly load, the heat demand behind the heat-led plants and the neighbours' price.
//!
//! Load of clock hour `k` of day `d`: `L = E w(d) s(season, day type, k)`, with the day weight
//! `w = t + a HDD + b CDD` (`t` the load of the day type against a working day), degree days after
//! Eurostat as in `energy.rs`, the profile `s` with mean 1, and `E` so that the season adds up to its
//! consumption.

use upstream_sim::weather::calendar::{Season, civil_from_days, days_from_civil};

use super::params::{Holidays, LoadShape, PriceShape};

/// Load class of a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayType {
    Workday,
    Saturday,
    Sunday,
}

/// One day of the load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadDay {
    pub season: Season,
    pub day_type: DayType,
    /// The clock is one hour ahead of the winter time.
    pub summer_time: bool,
    pub mean_temperature_c: f64,
}

/// Heating degrees of a day (Eurostat `nrg_chdd`), K.
pub fn heating_degrees(t: f64) -> f64 {
    if t <= 15.0 { 18.0 - t } else { 0.0 }
}

/// Cooling degrees of a day (Eurostat `nrg_chdd`), K.
pub fn cooling_degrees(t: f64) -> f64 {
    if t >= 24.0 { t - 21.0 } else { 0.0 }
}

/// Easter Sunday (Gregorian computus after Meeus 1991, "Astronomical Algorithms", chapter 8), as
/// days since 1970-01-01.
fn easter(year: i64) -> i64 {
    let a = year % 19;
    let (b, c) = (year / 100, year % 100);
    let (d, e) = (b / 4, b % 4);
    let g = (b - (b + 8) / 25 + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let (i, k) = (c / 4, c % 4);
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    days_from_civil(year, n / 31, n % 31 + 1)
}

/// Day of the week, Monday 0 (1970-01-01 was a Thursday).
pub fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

fn last_sunday(year: i64, month: i64) -> i64 {
    let last = days_from_civil(year, month, 31);
    last - (weekday(last) + 1) % 7
}

/// Load days from `first_day` (days since 1970-01-01) with their mean temperatures.
pub fn load_days(first_day: i64, temperatures_c: &[f64], holidays: &Holidays) -> Vec<LoadDay> {
    (first_day..)
        .zip(temperatures_c)
        .map(|(day, &mean_temperature_c)| {
            let (y, m, d) = civil_from_days(day);
            let day_type = if weekday(day) == 6
                || holidays.fixed.contains(&(m, d))
                || holidays.easter.contains(&(day - easter(y)))
            {
                DayType::Sunday
            } else if weekday(day) == 5 || holidays.half_days.contains(&(m, d)) {
                DayType::Saturday
            } else {
                DayType::Workday
            };
            LoadDay {
                season: Season::of_day(day).0,
                day_type,
                summer_time: y >= holidays.summer_time_from
                    && (last_sunday(y, 3)..last_sunday(y, 10)).contains(&day),
                mean_temperature_c,
            }
        })
        .collect()
}

/// Weight of a day's load against a working day without heating or cooling.
pub fn day_weight(shape: &LoadShape, day: &LoadDay) -> f64 {
    let t = match day.day_type {
        DayType::Workday => 1.0,
        DayType::Saturday => shape.saturday,
        DayType::Sunday => shape.sunday,
    };
    t + shape.heating_per_k * heating_degrees(day.mean_temperature_c)
        + shape.cooling_per_k * cooling_degrees(day.mean_temperature_c)
}

/// Hourly load (MW, winter time) of a season with the consumption `consumption_mwh`.
pub fn hourly_load(shape: &LoadShape, consumption_mwh: f64, days: &[LoadDay]) -> Vec<f64> {
    let mut load = Vec::with_capacity(days.len() * 24);
    for (i, day) in days.iter().enumerate() {
        for h in 0..24 {
            let clock = h + usize::from(day.summer_time);
            // The last hour of a summer day already belongs to the next one by the clock.
            let d = days.get(i + clock / 24).unwrap_or(day);
            let s = &shape.hours[d.season.index()][d.day_type as usize];
            load.push(day_weight(shape, d) * s[clock % 24]);
        }
    }
    let sum: f64 = load.iter().sum();
    if sum > 0.0 {
        load.iter_mut().for_each(|x| *x *= consumption_mwh / sum);
    }
    load
}

/// Heat demand of each day against the mean of a normal year: a constant part `base_share` (hot
/// water and processes), the rest with the heating degree days.
pub fn heat_factor(temperatures_c: &[f64], base_share: f64, normal_degree_days: f64) -> Vec<f64> {
    let normal = (normal_degree_days / 365.25).max(1e-9);
    temperatures_c
        .iter()
        .map(|&t| base_share + (1.0 - base_share) * heating_degrees(t) / normal)
        .collect()
}

/// Price of the neighbours by hour around the mean price of the season: the same calm, dark and cold
/// or windy and sunny weather lies over the neighbours, so their price follows the country's own load,
/// wind and PV, each relative to its mean of the season.
pub fn foreign_price(
    shape: &PriceShape,
    mean_eur_mwh: f64,
    load_mw: &[f64],
    wind_mw: &[f64],
    pv_mw: &[f64],
) -> Vec<f64> {
    let relative = |v: &[f64]| {
        let m = v.iter().sum::<f64>() / v.len().max(1) as f64;
        move |x: f64| if m > 0.0 { x / m - 1.0 } else { 0.0 }
    };
    let (l, w, s) = (relative(load_mw), relative(wind_mw), relative(pv_mw));
    load_mw
        .iter()
        .zip(wind_mw)
        .zip(pv_mw)
        .map(|((&a, &b), &c)| {
            let f = 1.0 + shape.load * l(a) + shape.wind * w(b) + shape.pv * s(c);
            mean_eur_mwh * f.clamp(shape.min, shape.max)
        })
        .collect()
}
