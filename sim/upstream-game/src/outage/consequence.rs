//! What an outage does to the water supply, the services and the industries.
//!
//! With `u(h)` the share of a state's load without supply `h` hours after the start:
//!
//! - **Water.** Of the load that has been off for `h` hours, the share `(1 - r) F(h)` has no normal
//!   water: `r` are the people whose supplier runs unrestricted for 72 h, `F` is the course of the
//!   failures in time (tanks run empty, emergency sets run out of fuel; 1 at 72 h). Water returns
//!   `water_refill_h` after the electricity.
//! - **Industries.** A sector with ride-through `t` and restart time `g` loses
//!   `d (sum of u(h) from t + g u(t))` hours of output, `d` being the share that needs electricity.
//! - **Cost.** `E c(D)` for the energy `E` not supplied and the mean duration `D`; `c` is the power
//!   law through the published costs of an outage of 1 h and of 48 h.

use super::params::{OutageParams, Sector, Tables};
use super::restore::Course;

/// What the player has built for the water supply, by state. Empty vectors: nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaterLevers {
    /// Share of the people at risk whose works got emergency power.
    pub emergency_power: Vec<f64>,
    /// Hours of elevated storage added.
    pub extra_tank_h: Vec<f64>,
}

/// Loss without supply `h` hours after the start.
fn off(c: &Course, h: usize) -> f64 {
    (1.0 - c.share(h)).max(0.0)
}

/// Value of the failure curve, constant outside.
pub fn failure(p: &OutageParams, hours: f64) -> f64 {
    let c = &p.water_failure_curve.value;
    let k = c.partition_point(|q| q.0 <= hours);
    match (k, c.get(k)) {
        (0, _) => c[0].1,
        (_, None) => c[c.len() - 1].1,
        (_, Some(b)) => {
            let a = c[k - 1];
            a.1 + (b.1 - a.1) * (hours - a.0) / (b.0 - a.0)
        }
    }
}

/// Share of the people of a state without normal water supply, by hour of the event, until all have it
/// again.
pub fn water_loss(
    p: &OutageParams,
    unrestricted_72h: f64,
    emergency_power: f64,
    extra_tank_h: f64,
    course: &Course,
) -> Vec<f64> {
    let at_risk = (1.0 - unrestricted_72h) * (1.0 - emergency_power.clamp(0.0, 1.0));
    let refill = p.water_refill_h.value.ceil() as usize;
    let n = course.load_mw.len();
    let now: Vec<f64> = (0..n)
        .map(|h| {
            let hours = (h as f64 + 1.0 - extra_tank_h).max(0.0);
            off(course, h) * (at_risk * failure(p, hours)).min(1.0)
        })
        .collect();
    let mut out: Vec<f64> = (0..n + refill)
        .map(|h| {
            let from = h.saturating_sub(refill).min(n);
            now[from..n.min(h + 1)]
                .iter()
                .fold(0.0, |a: f64, x| a.max(*x))
        })
        .collect();
    while out.last().is_some_and(|x| *x <= 0.0) {
        out.pop();
    }
    out
}

/// Hours of output that a sector loses in the state.
pub fn lost_hours(s: &Sector, course: &Course) -> f64 {
    let from = s.ride_through_h.ceil() as usize;
    let sum: f64 = (from..course.load_mw.len()).map(|h| off(course, h)).sum();
    s.dependence * (sum + s.restart_h * off(course, from))
}

/// The hours of [`lost_hours`] on their place in time: the restart follows the end of the outage.
fn lost_by_hour(s: &Sector, course: &Course) -> Vec<f64> {
    let (from, n) = (s.ride_through_h.ceil() as usize, course.load_mw.len());
    if from >= n {
        return Vec::new();
    }
    let mut out: Vec<f64> = (0..n)
        .map(|h| {
            if h < from {
                0.0
            } else {
                s.dependence * off(course, h)
            }
        })
        .collect();
    let mut rest = s.restart_h;
    while rest > 0.0 {
        out.push(s.dependence * off(course, from) * rest.min(1.0));
        rest -= 1.0;
    }
    out
}

/// Mean hours without supply of those who lost it.
pub fn mean_duration_h(course: &Course) -> f64 {
    let n = course.load_mw.len();
    let most = (0..n).map(|h| off(course, h)).fold(0.0, f64::max);
    if most <= 0.0 {
        return 0.0;
    }
    (0..n).map(|h| off(course, h)).sum::<f64>() / most
}

/// EUR per kWh not supplied in an outage of the given length.
pub fn cost_eur_kwh(s: &Sector, hours: f64) -> f64 {
    let power = (s.cost_48h / s.cost_1h).ln() / 48f64.ln();
    s.cost_1h * hours.max(1.0).powf(power)
}

/// Water supply of a season: factor on the public supply of every state and day.
///
/// Interface for the water simulation: the public supply of a unit on day `d` runs with
/// `factor(state of the unit, d)`; the state of a unit is the column `state` of `units-energy.csv`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaterOutage {
    pub days: usize,
    /// Codes of the states, in the order of the rows.
    pub states: Vec<String>,
    /// `state * days + day`, 0 to 1, mean of the day.
    pub availability: Vec<f64>,
}

/// Electricity of a season for the economy: availability by state and day, and the capacity that the
/// sectors lose.
///
/// Interface for the shock solver of the economic model (`economy2/shock.rs`, `Baseline::season`): its
/// argument `closed[state * n + product]` is [`EconomyOutage::closed_cells`] for the products and states
/// of its table. Losses carried over by missing deliveries are the solver's part: `closed` holds the
/// direct loss only. [`EconomyOutage::weekly`] serves a solver that wants the 13 weeks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EconomyOutage {
    pub days: usize,
    /// Codes of the states, in the order of the rows.
    pub states: Vec<String>,
    /// Share of the load served, `state * days + day`, 0 to 1.
    pub availability: Vec<f64>,
    /// Sectors of `outage_sectors.csv`, and the share of their output of the season that is lost
    /// directly, `state * sectors + sector`.
    pub sectors: Vec<String>,
    pub closed: Vec<f64>,
    /// Share of the mining and manufacturing of a state that stands still, `state * days + day`: the same
    /// lost hours as in `closed`, put on their days, branches weighted by their electricity.
    pub industry: Vec<f64>,
}

impl WaterOutage {
    pub fn undisturbed(states: Vec<String>, days: usize) -> Self {
        Self {
            days,
            availability: vec![1.0; states.len() * days],
            states,
        }
    }

    pub fn factor(&self, state: usize, day: usize) -> f64 {
        self.availability[state * self.days + day]
    }

    /// Takes the loss of one event that starts at `hour` of the season.
    pub(super) fn take(&mut self, state: usize, hour: usize, loss: &[f64]) {
        take_days(
            &mut self.availability[state * self.days..(state + 1) * self.days],
            hour,
            loss.iter().copied(),
        );
    }
}

fn take_days(days: &mut [f64], hour: usize, loss: impl Iterator<Item = f64>) {
    for (h, x) in loss.enumerate() {
        if let Some(d) = days.get_mut((hour + h) / 24) {
            *d = (*d - x / 24.0).max(0.0);
        }
    }
}

impl EconomyOutage {
    pub fn undisturbed(t: &Tables, days: usize) -> Self {
        Self {
            days,
            states: t.states.iter().map(|s| s.code.clone()).collect(),
            availability: vec![1.0; t.states.len() * days],
            sectors: t.sectors.iter().map(|s| s.id.clone()).collect(),
            closed: vec![0.0; t.states.len() * t.sectors.len()],
            industry: vec![0.0; t.states.len() * days],
        }
    }

    pub(super) fn take(&mut self, t: &Tables, state: usize, hour: usize, course: &Course) {
        take_days(
            &mut self.availability[state * self.days..(state + 1) * self.days],
            hour,
            (0..course.load_mw.len()).map(|h| off(course, h)),
        );
        let n = t.sectors.len();
        for (k, s) in t.sectors.iter().enumerate() {
            let c = &mut self.closed[state * n + k];
            *c = (*c + lost_hours(s, course) / (24.0 * self.days as f64)).min(1.0);
        }
        let share = &t.states[state].sector_share;
        let weight = |k: usize| {
            if t.sectors[k].is_industry() {
                share[k]
            } else {
                0.0
            }
        };
        let all: f64 = (0..n).map(weight).sum();
        let days = &mut self.industry[state * self.days..(state + 1) * self.days];
        for (k, s) in t
            .sectors
            .iter()
            .enumerate()
            .filter(|(k, _)| weight(*k) > 0.0)
        {
            for (h, lost) in lost_by_hour(s, course).into_iter().enumerate() {
                if let Some(d) = days.get_mut((hour + h) / 24) {
                    *d = (*d + lost * weight(k) / all / 24.0).min(1.0);
                }
            }
        }
    }

    /// Share of the load served, and of the industry that stands still, on a day.
    pub fn on_day(&self, state: usize, day: usize) -> (f64, f64) {
        let k = state * self.days + day;
        (self.availability[k], self.industry[k])
    }

    /// Mean availability of every whole or started week.
    pub fn weekly(&self, state: usize) -> Vec<f64> {
        self.availability[state * self.days..(state + 1) * self.days]
            .chunks(7)
            .map(|w| w.iter().sum::<f64>() / w.len() as f64)
            .collect()
    }

    /// Share of the capacity lost by cell `state * products + product`, for the states (codes) and
    /// products of the caller. A product without a sector and an unknown state lose nothing.
    pub fn closed_cells(&self, t: &Tables, states: &[String], products: &[String]) -> Vec<f64> {
        let sector: Vec<Option<usize>> = products.iter().map(|p| t.sector_of(p)).collect();
        states
            .iter()
            .flat_map(|code| {
                let row = self.states.iter().position(|s| s == code);
                sector.iter().map(move |k| match (row, k) {
                    (Some(s), Some(k)) => self.closed[s * self.sectors.len() + k],
                    _ => 0.0,
                })
            })
            .collect()
    }
}
