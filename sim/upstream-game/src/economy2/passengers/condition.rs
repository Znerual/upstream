//! Condition of the lines, faults of the track, restrictions by heat and cold, and what maintenance and repair cost.
//!
//! - **Condition** `c`, 1 new to 0 worn out: with the share `m` of the need paid it changes by `(m - 1) / life` a year.
//! - **Faults** (broken and buckled rails) are drawn; their mean number follows the condition, the season and the warming of the climate. Which
//!   line breaks, and the number of a single year, are not predictions.
//! - **Heat and cold** slow the railway on extreme days.
//! - **Repair.** Only the railway after floods, and railway and motorway after debris flows. A flooded road is paid in the flood damage class
//!   `roads` of the game with its share of the disaster fund; it must not appear here.
//!
//! All costs are reported. No budget of the game pays them yet.

use serde::{Deserialize, Serialize};

use super::network::{CLASS_MAIN, CLASS_RAIL, Line};
use super::rules::PassengerRules;
use crate::rng;

/// A day with an extreme temperature in a unit, degrees C; days count from the start of the season.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtremeDay {
    pub day: i32,
    pub unit: u32,
    /// Daily maximum on a hot day, daily minimum on a cold one.
    pub celsius: f64,
}

/// Weather of a season on the lines.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LineWeather {
    pub days: Vec<ExtremeDay>,
    /// Warming of the extremes against the years of the fault record (2004 to 2023), K.
    pub warming_k: f64,
}

impl LineWeather {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Adds the units of a day whose temperature reaches a limit: `mean` by unit, `elevation` the mean height of the units.
    pub fn add(
        &mut self,
        day: i32,
        mean: &[f64],
        elevation: &[f64],
        r: &super::rules::WeatherRules,
    ) {
        let [above, below] = r.day_range.value;
        let (Some(hot), Some(cold)) = (r.heat.value.first(), r.cold.value.first()) else {
            return;
        };
        for (u, (t, m)) in mean.iter().zip(elevation).enumerate() {
            let line = t + if *m > 700.0 {
                0.0065 * r.valley_m.get()
            } else {
                0.0
            };
            // Cold air lies in the valleys, so the minimum gets no correction for the height.
            let celsius = if line + above >= hot[0] {
                line + above
            } else if t - below <= cold[0] {
                t - below
            } else {
                continue;
            };
            self.days.push(ExtremeDay {
                day,
                unit: u as u32,
                celsius,
            });
        }
    }
}

/// A railway that is slower on a day, shares of the usual speed and capacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slow {
    pub line: usize,
    pub hot: bool,
    pub from: f64,
    pub until: f64,
    pub speed: f64,
    pub capacity: f64,
}

/// Limits of the weather by line and day: the shares of the units that a line passes, weighted by km. `units`: line, unit and km.
pub fn weather(units: &[(usize, u32, f64)], w: &LineWeather, r: &PassengerRules) -> Vec<Slow> {
    let mut sums: std::collections::BTreeMap<(usize, i32, bool), [f64; 2]> = Default::default();
    if w.days.is_empty() {
        return Vec::new();
    }
    let mut length: std::collections::BTreeMap<usize, f64> = Default::default();
    let mut of: std::collections::BTreeMap<u32, Vec<(usize, f64)>> = Default::default();
    for (l, u, km) in units {
        *length.entry(*l).or_default() += km;
        of.entry(*u).or_default().push((*l, *km));
    }
    for d in &w.days {
        let hot = d.celsius > 0.0;
        let steps = if hot {
            &r.weather.heat.value
        } else {
            &r.weather.cold.value
        };
        let reached = |s: &&[f64; 3]| {
            if hot {
                d.celsius >= s[0]
            } else {
                d.celsius <= s[0]
            }
        };
        let Some(s) = steps.iter().rev().find(reached) else {
            continue;
        };
        for (l, km) in of.get(&d.unit).into_iter().flatten() {
            let e = sums.entry((*l, d.day, hot)).or_default();
            e[0] += km / length[l] * (1.0 - s[1]);
            e[1] += km / length[l] * (1.0 - s[2]);
        }
    }
    sums.into_iter()
        .map(|((line, day, hot), [speed, capacity])| Slow {
            line,
            hot,
            from: f64::from(day),
            until: f64::from(day + 1),
            speed: 1.0 - speed,
            capacity: 1.0 - capacity,
        })
        .collect()
}

/// A broken or buckled rail.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fault {
    pub line: u16,
    pub buckle: bool,
    /// Day of the season and hours that the line is closed.
    pub day: f64,
    pub hours: f64,
}

/// Factor of the condition on the number and the length of faults.
pub fn wear(condition: f64, class: usize, r: &PassengerRules) -> f64 {
    let c = &r.condition;
    (1.0 + c.faults.get() * (c.start.value[class] - condition)).max(0.5)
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
                let [low, high] = f.hours.value;
                let hours = low * (high / low).powf(rng::next_f64(&mut state)) * worn;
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
