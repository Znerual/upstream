//! Plays a passive campaign with the danger levels of the avalanche model as the regions folder sets them, and writes what they cost and
//! show: `docs/research/avalanche.md`, section 19.
//!
//! Usage: avalanche_campaign PACKAGE REGIONS END_YEAR SEED OUT.csv [FROM]
//!
//! Prints the avalanches that can damage works and the damages. One line per season: date, seconds, and the region days at the levels 1 to 4 and with the problems new snow, wind slab, old snow and wet snow,
//! with the means of snow depth, m, air temperature, degrees C, and rain, mm a day; for all regions, and for those whose release terrain lies in the
//! mean below and above 2,000 m. With `FROM` it also starts a second model from the snow store of the units on every 1 December and 1 March from that year on, as
//! an older save does, and prints how fast its levels come back to those of the campaign.

use std::fmt::Write;
use std::path::Path;
use std::time::Instant;

use upstream_godot::actions::Campaign;
use upstream_godot::avalanche_game::day_of;
use upstream_godot::game::{Game, SeasonReport};
use upstream_godot::package::VARIABLES;
use upstream_sim::avalanche::{Avalanches, Weather};
use upstream_sim::hazards::HazardKind;

const SPLIT_M: f64 = 2000.0;

/// Avalanches on the player's units that can damage works, the damages and their repair, by periods of 25 years.
fn print_damages(c: &Campaign) {
    let Some(h) = &c.hazards else { return };
    let mut periods = std::collections::BTreeMap::<i32, (u32, u32, f64)>::new();
    let of = |year: i32| (year - 1950).div_euclid(25) * 25 + 1950;
    for (date, _) in h
        .events
        .iter()
        .filter(|(_, e)| e.kind == HazardKind::Avalanche)
    {
        periods.entry(of(date.year)).or_default().0 += 1;
    }
    for hit in h.hits.iter().filter(|h| h.kind == HazardKind::Avalanche) {
        let p = periods.entry(of(hit.year)).or_default();
        (p.1, p.2) = (p.1 + 1, p.2 + hit.repair_meur);
    }
    for (from, (days, hits, cost)) in periods {
        println!("damage from {from}: {days} triggers, {hits} damages, {cost:.1} million EUR");
    }
}

/// The model as a save without it, in a year of generated weather, starts it before the coming season.
fn resume(g: &Game) -> Option<Avalanches> {
    let mut model = g.avalanches()?.clone();
    let swe: Vec<f64> = g.basin().columns.iter().map(|c| c.snow).collect();
    model.lay_snow(&swe, model.last()?);
    Some(model)
}

/// Levels of such a model against those of the campaign, by week of the season: region days, the same level, sum of the differences, problems
/// at level 2 and above, the same problem.
#[derive(Default)]
struct Weeks([[f64; 5]; 13]);

impl Weeks {
    fn add(&mut self, mut model: Avalanches, g: &Game, report: &SeasonReport) {
        let truth = report.avalanches.as_ref().expect("the model runs");
        let package = g.package();
        let n = package.units() * VARIABLES;
        let first = package.dates.partition_point(|d| *d < report.start);
        let range = first..first + report.days;
        let days: Vec<_> = package.dates[range.clone()]
            .iter()
            .map(|d| day_of(*d))
            .collect();
        let weather: Vec<Weather> = range
            .map(|d| Weather {
                values: &package.forcing[d * n..(d + 1) * n],
                wind: None,
            })
            .collect();
        model.run(&days, &weather, |k, day| {
            let Some(w) = self.0.get_mut(k / 7) else {
                return;
            };
            for (r, own) in day.regions.iter().enumerate() {
                let (Some(level), Some(b)) = (own.level, truth.reason(r, k)) else {
                    continue;
                };
                let other = truth.levels[k][r];
                w[0] += 1.0;
                w[1] += f64::from(u8::from(level == other));
                w[2] += f64::from(level) - f64::from(other);
                if level > 1 && other > 1 {
                    w[3] += 1.0;
                    w[4] += f64::from(u8::from(own.behind.problem == b.problem));
                }
            }
        });
    }

    fn print(&self, name: &str) {
        for (k, w) in self.0.iter().enumerate().filter(|(_, w)| w[0] > 0.0) {
            println!(
                "resumed on {name}, week {}: same level {:.3}, mean difference {:+.3}, same problem {:.3}",
                k + 1,
                w[1] / w[0],
                w[2] / w[0],
                w[4] / w[3].max(1.0)
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, package, regions, end, seed, out, late @ ..] = &args[..] else {
        panic!("usage: avalanche_campaign PACKAGE REGIONS END_YEAR SEED OUT.csv [FROM]");
    };
    let end: i32 = end.parse().expect("END_YEAR");
    let late: Vec<i32> = late.iter().map(|y| y.parse().expect("FROM")).collect();
    let (package, regions) = (Path::new(package), Path::new(regions));
    let (mut c, mut g) =
        Campaign::load(package, regions, "austria", seed.parse().expect("SEED")).expect("load");
    let height: Vec<f64> = g.avalanches().map_or(Vec::new(), |m| {
        let mean = |r: &upstream_sim::avalanche::Region| {
            r.cells
                .iter()
                .map(|(c, w)| w * m.cells()[*c].height_m)
                .sum()
        };
        m.regions().iter().map(mean).collect()
    });
    let mut text = String::from("start,seconds");
    for part in ["all", "low", "high"] {
        for x in [
            "l1", "l2", "l3", "l4", "new", "slab", "old", "wet", "depth_m", "air_c", "rain_mm",
        ] {
            write!(text, ",{part}_{x}").unwrap();
        }
    }
    text.push('\n');
    let mut weeks = [Weeks::default(), Weeks::default()];
    let whole = Instant::now();
    while let Some(start) = g.current_date().filter(|d| d.year < end) {
        let resumed = (late.first().is_some_and(|y| start.year >= *y)
            && matches!(start.month, 12 | 3))
        .then(|| resume(&g))
        .flatten();
        let t = Instant::now();
        c.advance(&mut g).expect("season");
        write!(text, "{start},{:.4}", t.elapsed().as_secs_f64()).unwrap();
        let report = &c.last().expect("a season").report;
        if let Some(model) = resumed {
            weeks[usize::from(start.month == 3)].add(model, &g, report);
        }
        for part in 0..3 {
            let mut counts = [0u32; 8];
            let (mut sums, mut n) = ([0.0; 3], 0);
            if let Some(a) = &report.avalanches {
                for (day, levels) in a.levels.iter().enumerate() {
                    for (r, level) in levels.iter().enumerate() {
                        if *level == 0 || part > 0 && (height[r] > SPLIT_M) != (part == 2) {
                            continue;
                        }
                        let b = a.reason(r, day).expect("a reason");
                        counts[usize::from(*level) - 1] += 1;
                        if let Some(k) = (b.problem as usize).checked_sub(1) {
                            counts[4 + k] += 1;
                        }
                        for (sum, x) in sums.iter_mut().zip([b.depth_m, b.air_c, b.rain]) {
                            *sum += x;
                        }
                        n += 1;
                    }
                }
            }
            for x in counts {
                write!(text, ",{x}").unwrap();
            }
            for sum in sums {
                write!(text, ",{:.3}", sum / f64::from(n.max(1))).unwrap();
            }
        }
        text.push('\n');
        std::fs::write(out, &text).expect("the table");
    }
    println!(
        "{} units, {} regions ({} high), {:.1} s",
        g.package().units(),
        height.len(),
        height.iter().filter(|h| **h > SPLIT_M).count(),
        whole.elapsed().as_secs_f64()
    );
    print_damages(&c);
    for (name, w) in ["1 December", "1 March"].iter().zip(&weeks) {
        w.print(name);
    }
}
