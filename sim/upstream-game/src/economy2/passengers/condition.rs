//! Condition of the lines, faults of the track, and what maintenance and repair cost.
//!
//! - **Condition** `c`, 1 new to 0 worn out: with the share `m` of the need paid it changes by `(m - 1) / life` a year.
//! - **Faults** (broken and buckled rails) are drawn; their mean number follows the condition, the season and the warming of the climate. Which
//!   line breaks, and the number of a single year, are not predictions.
//! - **Snow, heat and cold** that slow a line come from the freight model (`transport/winter.rs`).
//! - **Repair.** Only the railway after floods, and railway and motorway after debris flows. A flooded road is paid in the flood damage class
//!   `roads` of the game with its share of the disaster fund; it must not appear here.
//!
//! All costs are reported. No budget of the game pays them yet.

use serde::{Deserialize, Serialize};

use super::network::{CLASS_MAIN, CLASS_RAIL, Line};
use super::rules::PassengerRules;
use crate::rng;

/// Shares of the closures that are shorter than the points of `faults.hours`.
const LENGTH_AT: [f64; 7] = [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0];

/// A broken or buckled rail.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fault {
    pub line: u16,
    pub buckle: bool,
    /// Day of the season and hours that the line is closed.
    pub day: f64,
    pub hours: f64,
}

/// Factor of the condition on the number of faults: a power of the part of the life that is used up, against that of the start.
pub fn wear(condition: f64, class: usize, r: &PassengerRules) -> f64 {
    let c = &r.condition;
    let used = |x: f64| (1.0 - x).max(0.01);
    (used(condition) / used(c.start.value[class])).powf(c.faults.get())
}

/// Length of a closure with the share `p` of all closures below it: straight between the points of the record on a logarithmic scale.
fn length(p: f64, hours: &[f64; 7]) -> f64 {
    let i = (1..6).find(|i| p < LENGTH_AT[*i]).unwrap_or(6);
    let (low, high) = (LENGTH_AT[i - 1], LENGTH_AT[i]);
    hours[i - 1] * (hours[i] / hours[i - 1]).powf((p - low) / (high - low))
}

/// Faults of a season; every draw depends only on the seed, the line and the season of the campaign.
pub fn faults(
    lines: &[Line],
    condition: &[f64],
    seed: u64,
    number: i32,
    season: u32,
    warming_k: f64,
    r: &PassengerRules,
) -> Vec<Fault> {
    let f = &r.faults;
    let s = season as usize % 4;
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.class != CLASS_RAIL || l.abroad || condition[i] <= 0.0 {
            continue;
        }
        let worn = wear(condition[i], l.class, r);
        // The track in a tunnel is spared from both.
        let km = (l.km - l.tunnel_km).max(0.0) * worn;
        for (buckle, mean) in [
            (
                false,
                km * f.breaks.value[s] * (1.0 + f.breaks_per_k.get()).powf(-warming_k),
            ),
            (
                true,
                km * f.buckles.value[s] * (1.0 + f.buckles_per_k.get()).powf(warming_k),
            ),
        ] {
            let mut state = seed
                ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ ((number as u64) << 20)
                ^ (u64::from(buckle) << 60);
            // Waiting times of a Poisson process.
            let mut at = -(1.0 - rng::next_f64(&mut state)).ln();
            while at < mean {
                let hours = length(rng::next_f64(&mut state), &f.hours.value);
                out.push(Fault {
                    line: i as u16,
                    buckle,
                    day: at / mean * f64::from(super::SEASON_DAYS),
                    hours,
                });
                at -= (1.0 - rng::next_f64(&mut state)).ln();
            }
        }
    }
    out
}

/// Money of the lines in a season, million EUR in prices of 2024. Nothing pays it yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Money {
    /// Maintenance that the lines need and that is paid, by class: railway, motorway and expressway, other road.
    pub need: [f64; 3],
    pub paid: [f64; 3],
    /// What it would cost to make all lines new.
    pub backlog: [f64; 3],
    pub repair_flood: f64,
    pub repair_debris: f64,
    pub repair_faults: f64,
}

/// What damaged a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Damage {
    Flood,
    Debris,
    /// Closed without damage to the line (snow, avalanche danger).
    None,
}

/// Repair cost of a closure of `days`, million EUR; 0 for a flooded road, which the flood damage of the game holds.
pub fn repair(class: usize, damage: Damage, days: f64, r: &PassengerRules) -> f64 {
    match (damage, class) {
        (Damage::Flood, CLASS_RAIL) => r.repair.rail_flood_meur_day.get() * days,
        (Damage::Debris, CLASS_RAIL | CLASS_MAIN) => r.repair.debris_meur_day.get() * days,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_length_of_a_closure_goes_through_the_points_of_the_record() {
        let hours = [0.1, 0.3, 1.0, 2.6, 7.8, 16.1, 100.0];
        for (p, h) in LENGTH_AT.iter().zip(hours) {
            assert!((length(*p, &hours) / h - 1.0).abs() < 1e-12, "{p}");
        }
        let between = length(0.375, &hours);
        assert!((between / (1.0f64 * 2.6).sqrt() - 1.0).abs() < 1e-12);
    }
}
