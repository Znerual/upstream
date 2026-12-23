//! Fits the losses by storms and wet snow of the outage model to the customer minutes of the exceptional
//! events of the record, and checks them on the years left out (`docs/modules/outage.md`).
//!
//! Usage: `outage_weather_fit PACKAGE REGIONS REGION DEMAND STATISTICS`
//!
//! PACKAGE needs `energy/`; DEMAND is a table of `demand/` of the package (people by unit); STATISTICS is
//! `outage_statistics.csv`. Prints the shares fitted on the odd and on the even years with the correlation
//! and the mean of the other half, then the minutes of the model with the shares of the table, with its
//! limits and its seeded spread.

use std::path::Path;

use upstream_game::outage::weather::{STORM, WET_SNOW, WeatherDays, simulated_outages};
use upstream_game::outage::{OutageModel, OutageParams, RegionOutage, Tables};
use upstream_godot::outages::Outages;
use upstream_godot::package::Package;
use upstream_godot::power::Power;

const SEEDS: u64 = 200;

/// Column `value` of a CSV table by the number in column `key`; empty fields left out.
fn column(text: &str, key: &str, value: &str) -> Vec<(usize, f64)> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    let head: Vec<&str> = lines.next().expect("a header").split(',').collect();
    let at = |name: &str| head.iter().position(|h| *h == name).expect("the column");
    let (k, v) = (at(key), at(value));
    lines
        .filter_map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            Some((f[k].parse().ok()?, f[v].parse().ok()?))
        })
        .collect()
}

/// Least squares with coefficients that are not negative.
fn fit(rows: &[(f64, f64, f64)]) -> (f64, f64) {
    let s = |f: fn(&(f64, f64, f64)) -> f64| rows.iter().map(f).sum::<f64>();
    let (aa, bb, ab) = (s(|r| r.0 * r.0), s(|r| r.1 * r.1), s(|r| r.0 * r.1));
    let (ay, by) = (s(|r| r.0 * r.2), s(|r| r.1 * r.2));
    let det = aa * bb - ab * ab;
    let (a, b) = ((ay * bb - by * ab) / det, (by * aa - ay * ab) / det);
    match (a >= 0.0, b >= 0.0) {
        (true, true) => (a, b),
        (true, false) => (ay / aa, 0.0),
        _ => (0.0, by / bb),
    }
}

/// Correlation and the two means.
fn compare(pairs: &[(f64, f64)]) -> (f64, f64, f64) {
    let n = pairs.len() as f64;
    let mean = |f: fn(&(f64, f64)) -> f64| pairs.iter().map(f).sum::<f64>() / n;
    let (x, y) = (mean(|p| p.0), mean(|p| p.1));
    let sum = |f: &dyn Fn(f64, f64) -> f64| pairs.iter().map(|p| f(p.0 - x, p.1 - y)).sum::<f64>();
    let r = sum(&|a, b| a * b) / (sum(&|a, _| a * a) * sum(&|_, b| b * b)).sqrt();
    (r, x, y)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, package, regions, region, demand, statistics] = &args[..] else {
        panic!("usage: outage_weather_fit PACKAGE REGIONS REGION DEMAND STATISTICS");
    };
    let read = |p: &Path| std::fs::read_to_string(p).expect("a table");
    let (dir, regions) = (Path::new(package), Path::new(regions));
    let package = Package::load(dir).expect("the package");
    let power = Power::load(dir, regions, region, package.units())
        .expect("energy/")
        .expect("a package with energy/");
    let params = OutageParams::parse(&read(&regions.join("common/outage.toml"))).expect("rules");
    let country =
        RegionOutage::parse(&read(&regions.join(region).join("outage.toml"))).expect("region");
    let tables = Tables::load(regions, region, &params).expect("tables");
    let mut people = vec![0.0; package.units()];
    for (u, x) in column(&read(Path::new(demand)), "unit", "population") {
        people[u] = x;
    }
    let start = std::time::Instant::now();
    let outages =
        Outages::new(OutageModel::new(params, country, tables), &power, &package).expect("outages");
    println!("load {:.2} s", start.elapsed().as_secs_f64());
    let p = &outages.model.params;
    let state_people = outages.by_state(|u| people[u]);
    let total: f64 = state_people.iter().sum();
    let minutes = |kind: &str| p.weather[kind].value.repair_h * 60.0;

    // (year, minutes at a share of 1 per index for storm and snow, record).
    let mut rows: Vec<(usize, f64, f64, f64)> = Vec::new();
    let mut weather: Vec<WeatherDays> = Vec::new();
    for (year, record) in column(&read(Path::new(statistics)), "year", "exceptional_min") {
        let from = package.dates.partition_point(|d| (d.year as usize) < year);
        let to = package.dates.partition_point(|d| (d.year as usize) <= year);
        if from == to {
            println!("{year}: no weather in the package");
            continue;
        }
        let w = outages
            .weather_days(&power, &package, (from, to), |u| people[u])
            .expect("weather");
        let sum = |x: &[upstream_game::outage::weather::DayIndex]| -> f64 {
            x.iter()
                .enumerate()
                .map(|(k, d)| d.index * state_people[k % w.states] / total)
                .sum()
        };
        rows.push((
            year,
            sum(&w.storm) * minutes(STORM),
            sum(&w.wet_snow) * minutes(WET_SNOW),
            record,
        ));
        weather.push(w);
    }
    for rest in [1, 0] {
        let half = |r: usize| -> Vec<(f64, f64, f64)> {
            rows.iter()
                .filter(|x| x.0 % 2 == r)
                .map(|x| (x.1, x.2, x.3))
                .collect()
        };
        let (a, b) = fit(&half(rest));
        let test = |r: usize| {
            compare(
                &half(r)
                    .iter()
                    .map(|x| (a * x.0 + b * x.1, x.2))
                    .collect::<Vec<_>>(),
            )
        };
        let (own, other) = (test(rest), test(1 - rest));
        println!(
            "fit on {} years: storm {a:.4}, wet snow {b:.4}; there r {:.2}, {:.1} against {:.1} min; other half r {:.2}, {:.1} against {:.1} min",
            ["even", "odd"][rest],
            own.0,
            own.1,
            own.2,
            other.0,
            other.1,
            other.2
        );
    }

    println!("year,record,storm,wet_snow,events,low,high");
    let mut pairs: [Vec<(f64, f64)>; 2] = Default::default();
    for ((year, _, _, record), w) in rows.iter().zip(&weather) {
        let mut runs: Vec<(f64, f64, usize)> = (0..SEEDS)
            .map(|k| {
                let mut seed = (*year as u64) << 20 | k;
                let mut out = (0.0, 0.0, 0);
                for e in simulated_outages(p, w, &[], &mut seed) {
                    let m = e.share * e.repair_h * 60.0 * state_people[e.state] / total;
                    if e.kind == STORM {
                        out.0 += m;
                    } else {
                        out.1 += m;
                    }
                    out.2 += 1;
                }
                out
            })
            .collect();
        let mean =
            |f: fn(&(f64, f64, usize)) -> f64| runs.iter().map(f).sum::<f64>() / SEEDS as f64;
        let (s, n, e) = (mean(|r| r.0), mean(|r| r.1), mean(|r| r.2 as f64));
        runs.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
        let at = |q: usize| runs[SEEDS as usize * q / 100].0 + runs[SEEDS as usize * q / 100].1;
        println!(
            "{year},{record},{s:.1},{n:.1},{e:.1},{:.1},{:.1}",
            at(5),
            at(95)
        );
        pairs[year % 2].push((s + n, *record));
    }
    for (name, k) in [("odd", 1), ("even", 0)] {
        let (r, x, y) = compare(&pairs[k]);
        println!("model, {name} years: r {r:.2}, {x:.1} against {y:.1} min");
    }
}
