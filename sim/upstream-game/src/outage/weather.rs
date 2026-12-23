//! Outages from the simulated weather: storms, wet snow and floods by state and day, and the loss of
//! thermal plants in heat with low rivers.
//!
//! - **Storm.** The loss of a unit follows the excess of the highest hourly wind of the day over a high
//!   quantile of the place, `(v / v98 - 1)^3`: the form of the storm loss index of Klawa and Ulbrich
//!   (2003, Natural Hazards and Earth System Sciences 3), which takes what stands at a place as built
//!   for the winds of that place.
//! - **Wet snow.** Precipitation of two days counts by how close the day is to the temperature at which
//!   snow is wet and sticks to wires; the load over a threshold breaks lines and trees.
//! - **Flood.** The adapter hands in the share of the people behind stations that stand in water.
//!
//! The index of a state and day is the mean over its people. It times the calibrated share is the
//! expected loss; a seeded factor with mean 1 spreads it.

use super::params::{OutageParams, WetSnow};
use super::trigger::WeatherOutage;
use crate::rng::next_f64;

/// Ids of the kinds in [`OutageParams::weather`].
pub const STORM: &str = "storm";
pub const WET_SNOW: &str = "wet_snow";
pub const FLOOD: &str = "flood";

/// Index of one kind in one state and day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DayIndex {
    pub index: f64,
    /// Greatest value in the state that made it: highest hourly wind over the high quantile of the place,
    /// wet snow in mm.
    pub measure: f64,
    /// Hour of the day.
    pub hour: usize,
}

/// Weather indices of a season by state, `day * states + state`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeatherDays {
    pub states: usize,
    pub storm: Vec<DayIndex>,
    pub wet_snow: Vec<DayIndex>,
}

/// Stations of a state in the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloodHit {
    pub state: usize,
    /// Day of the season with the peak.
    pub day: usize,
    /// Share of the people of the state without supply.
    pub share: f64,
    /// Return period of the largest flood, years.
    pub return_years: f64,
}

/// Loss index of the highest hourly wind `v` where `reference` is the high quantile of the place.
pub fn storm_index(p: &OutageParams, v: f64, reference: f64) -> f64 {
    if reference > 0.0 {
        (v / reference - 1.0).max(0.0).powf(p.storm.value.exponent)
    } else {
        0.0
    }
}

/// Part of a day's precipitation that falls as wet snow, mm: all of it in the middle between the two
/// temperatures of the rule, none outside.
pub fn wet_snow_mm(w: &WetSnow, precipitation_mm: f64, t_mean_c: f64) -> f64 {
    let half = 0.5 * (w.warm_c - w.cold_c);
    let off = (t_mean_c - 0.5 * (w.warm_c + w.cold_c)).abs() / half;
    precipitation_mm.max(0.0) * (1.0 - off).max(0.0)
}

/// Loss index of the wet snow of two days, mm.
pub fn wet_snow_index(w: &WetSnow, two_days_mm: f64) -> f64 {
    (two_days_mm / w.threshold_mm - 1.0)
        .max(0.0)
        .powf(w.exponent)
}

/// Value below which the share `q` of `values` lies (0 for none). Reorders the values.
pub fn quantile(values: &mut [f32], q: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let k = ((values.len() - 1) as f64 * q).round() as usize;
    let (_, x, _) = values.select_nth_unstable_by(k, f32::total_cmp);
    f64::from(*x)
}

impl WeatherDays {
    pub fn new(days: usize, states: usize) -> Self {
        Self {
            states,
            storm: vec![DayIndex::default(); days * states],
            wet_snow: vec![DayIndex::default(); days * states],
        }
    }

    /// Adds a unit that holds the share `weight` of the people of its state.
    pub fn add(&mut self, day: usize, state: usize, weight: f64, storm: DayIndex, snow: DayIndex) {
        let k = day * self.states + state;
        for (into, x) in [(&mut self.storm[k], storm), (&mut self.wet_snow[k], snow)] {
            into.index += weight * x.index;
            if x.measure > into.measure {
                (into.measure, into.hour) = (x.measure, x.hour);
            }
        }
    }

    /// Expected share of the load of a state that is lost by a kind on a day, before the spread.
    pub fn expected(&self, p: &OutageParams, kind: &str, day: usize, state: usize) -> f64 {
        let k = day * self.states + state;
        match kind {
            STORM => p.storm.value.share * self.storm[k].index,
            WET_SNOW => p.wet_snow.value.share * self.wet_snow[k].index,
            _ => 0.0,
        }
    }
}

/// Factor with mean 1 and the standard deviation `sigma` of its logarithm.
fn spread(sigma: f64, seed: &mut u64) -> f64 {
    let (u, v) = (1.0 - next_f64(seed), next_f64(seed));
    let normal = (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos();
    (sigma * normal - 0.5 * sigma * sigma).exp()
}

/// Weather outages of a season, in the order of the hours. The result depends on the weather and the
/// seed only.
pub fn simulated_outages(
    p: &OutageParams,
    weather: &WeatherDays,
    floods: &[FloodHit],
    seed: &mut u64,
) -> Vec<WeatherOutage> {
    let limits = p.weather_share.value;
    let repair = |kind: &str| p.weather.get(kind).map_or(0.0, |w| w.value.repair_h);
    let mut out = Vec::new();
    let mut add = |kind: &str, state, hour, expected: f64, measure, seed: &mut u64| {
        if expected <= 0.0 {
            return;
        }
        let share = (expected * spread(p.weather_spread.value, seed)).min(limits.most);
        let repair_h = repair(kind);
        if share >= limits.least && repair_h > 0.0 {
            out.push(WeatherOutage {
                kind: kind.to_string(),
                state,
                hour,
                share,
                repair_h,
                measure,
            });
        }
    };
    let days = weather.storm.len() / weather.states.max(1);
    for day in 0..days {
        for state in 0..weather.states {
            let k = day * weather.states + state;
            for (kind, x) in [(STORM, &weather.storm[k]), (WET_SNOW, &weather.wet_snow[k])] {
                let expected = weather.expected(p, kind, day, state);
                add(kind, state, day * 24 + x.hour, expected, x.measure, seed);
            }
        }
    }
    for f in floods {
        add(
            FLOOD,
            f.state,
            f.day * 24 + 12,
            f.share,
            f.return_years,
            seed,
        );
    }
    out.sort_by_key(|w| w.hour);
    out
}

/// Share of the thermal power of a state that stands still on a day: river-cooled plants stop when the
/// river is too warm and low.
pub fn heat_loss(p: &OutageParams, water_c: f64, flow_over_mean: f64) -> f64 {
    let h = p.heat.value;
    if water_c >= h.water_c && flow_over_mean <= h.flow_share {
        h.loss_share
    } else {
        0.0
    }
}
