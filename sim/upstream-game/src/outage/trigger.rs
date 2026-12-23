//! What sets off an outage: weather damage by state, and collapses of the grid.
//!
//! A collapse starts in the interconnected system at a small hourly rate. The rate of an hour is
//! multiplied when imports run at their limit and again when load is unserved, so a season with
//! scarce power is a season at risk. From its first state a collapse passes each tie with a fixed
//! chance (branching process). Weather outages come from the table by season, or from the events
//! that the caller hands in; a very large one can grow into a collapse.

use super::params::{OutageParams, WeatherKind};
use crate::rng::next_f64;

/// Stress of the grid in every hour of a season.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HourStress {
    Normal,
    /// Imports at the limit.
    Limit,
    /// Load without supply.
    Unserved,
}

/// A weather event that breaks lines or substations.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WeatherOutage {
    /// Kind, a key of [`OutageParams::weather`].
    pub kind: String,
    pub state: usize,
    /// Hour of the season.
    pub hour: usize,
    /// Share of the state's load that loses supply.
    pub share: f64,
    pub repair_h: f64,
    /// What the weather was: highest hourly wind over the high quantile of the place, wet snow in mm, return period of the flood in years; 0 for
    /// an event drawn from the table.
    pub measure: f64,
}

/// Why the grid collapsed.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Cause {
    /// A disturbance of the interconnected system in an hour without stress.
    External,
    /// The hour had imports at the limit: hours at the limit in the season.
    ImportLimit { hours: usize },
    /// The hour had unserved load: hours of it in the season.
    Shortage { hours: usize },
    /// A weather outage grew.
    Weather(WeatherOutage),
}

/// A collapse of the grid in some or all states.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Collapse {
    pub cause: Cause,
    pub hour: usize,
    /// State in which it began.
    pub first: usize,
    pub dark: Vec<bool>,
    /// Neighbouring countries that are dark as well.
    pub neighbours_dark: Vec<String>,
}

const HOURS_PER_YEAR: f64 = 8766.0;

/// Share lost by one event: density `x^-exponent` between the bounds.
fn size(w: &WeatherKind, u: f64) -> f64 {
    let k = 1.0 - w.exponent;
    let (a, b) = (w.share_min.powf(k), w.share_max.powf(k));
    (a + u * (b - a)).powf(1.0 / k)
}

/// Weather outages of a season drawn from the table, in the order of the hours.
pub fn weather_outages(
    p: &OutageParams,
    season: usize,
    hours: usize,
    states: usize,
    seed: &mut u64,
) -> Vec<WeatherOutage> {
    let mut out = Vec::new();
    for (kind, w) in &p.weather {
        let w = &w.value;
        for state in 0..states {
            // Poisson number of events.
            let mut left = w.events_per_state_season[season % 4];
            loop {
                left += (1.0 - next_f64(seed)).ln();
                if left < 0.0 {
                    break;
                }
                out.push(WeatherOutage {
                    kind: kind.clone(),
                    state,
                    hour: (next_f64(seed) * hours as f64) as usize,
                    share: size(w, next_f64(seed)),
                    repair_h: w.repair_h,
                    measure: 0.0,
                });
            }
        }
    }
    out.sort_by_key(|e| e.hour);
    out
}

/// Chance of a collapse in one hour.
pub fn hourly_rate(p: &OutageParams, stress: HourStress) -> f64 {
    let factor = match stress {
        HourStress::Normal => 1.0,
        HourStress::Limit => p.stress.value.factor_at_limit,
        HourStress::Unserved => p.stress.value.factor_unserved,
    };
    p.external_rate_per_year.value / HOURS_PER_YEAR * factor
}

/// Chance of at least one collapse without weather in the season.
pub fn collapse_probability(p: &OutageParams, stress: &[HourStress]) -> f64 {
    let sum: f64 = stress.iter().map(|s| hourly_rate(p, *s)).sum();
    1.0 - (-sum).exp()
}

/// First collapse of the season, if there is one. `load_share` weighs the state in which a collapse
/// starts, `neighbours` lists the countries with a border.
pub fn collapse(
    p: &OutageParams,
    stress: &[HourStress],
    weather: &[WeatherOutage],
    load_share: &[f64],
    ties: &[(usize, usize, f64)],
    neighbours: &[String],
    seed: &mut u64,
) -> Option<Collapse> {
    // Fixed number of draws before the event, so that a season without one costs next to nothing.
    let (u, place) = (next_f64(seed), next_f64(seed));
    let mut left = -(1.0 - u).ln();
    let count = |k: HourStress| stress.iter().filter(|s| **s == k).count();
    let mut found = None;
    for (h, s) in stress.iter().enumerate() {
        left -= hourly_rate(p, *s);
        if left < 0.0 {
            let cause = match s {
                HourStress::Normal => Cause::External,
                HourStress::Limit => Cause::ImportLimit {
                    hours: count(HourStress::Limit),
                },
                HourStress::Unserved => Cause::Shortage {
                    hours: count(HourStress::Unserved),
                },
            };
            let mut x = place * load_share.iter().sum::<f64>();
            let first = load_share
                .iter()
                .position(|l| {
                    x -= l;
                    x < 0.0
                })
                .unwrap_or(0);
            found = Some((cause, h, first));
            break;
        }
    }
    for w in weather {
        let grows = next_f64(seed) < p.escalation_at_full_loss.value * w.share;
        if grows && found.as_ref().is_none_or(|f| w.hour < f.1) {
            found = Some((Cause::Weather(w.clone()), w.hour, w.state));
        }
    }
    let (cause, hour, first) = found?;
    let mut dark = vec![false; load_share.len()];
    dark[first] = true;
    let mut tried = vec![false; ties.len()];
    while let Some(k) = (0..ties.len()).find(|k| !tried[*k] && dark[ties[*k].0] != dark[ties[*k].1])
    {
        tried[k] = true;
        if next_f64(seed) < p.spread_probability.value {
            dark[ties[k].0] = true;
            dark[ties[k].1] = true;
        }
    }
    let external = !matches!(cause, Cause::Weather(_));
    let neighbours_dark = neighbours
        .iter()
        .filter(|_| external && next_f64(seed) < p.neighbour_affected_probability.value)
        .cloned()
        .collect();
    Some(Collapse {
        cause,
        hour,
        first,
        dark,
        neighbours_dark,
    })
}
