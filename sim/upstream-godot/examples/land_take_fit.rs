//! Fits the allocation of new building land (`upstream_game::land_take`) on the CORINE growth of
//! the built-up area of one period of the record and checks it on the other: the validation of
//! `docs/modules/zoning.md`, section 6.
//!
//! Usage: `land_take_fit PACKAGE [OWNER]` (a package with `landscape/landcover/shares.csv`, the
//! demand tables, `units.csv`, `owners.csv` and the flood exposure table; `OWNER` defaults to
//! AUT). Prints the national growth per period, the fitted rule of each period, and the checks of
//! each rule on the other period against two benchmarks (growth by area, growth by built-up
//! area).
use std::collections::HashMap;
use std::path::Path;

use upstream_game::land_take::{self, FEATURE_NAMES, FEATURES, UnitLand};

fn read(path: &Path) -> Vec<HashMap<String, String>> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut lines = text.lines();
    let head: Vec<String> = lines
        .next()
        .expect("header")
        .split(',')
        .map(str::to_string)
        .collect();
    lines
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            head.iter()
                .cloned()
                .zip(l.split(',').map(str::to_string))
                .collect()
        })
        .collect()
}

fn num(r: &HashMap<String, String>, k: &str) -> f64 {
    r[k].parse().unwrap_or_else(|_| panic!("{k}: {}", r[k]))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = Path::new(args.get(1).expect("package dir"));
    let owner = args.get(2).map_or("AUT", String::as_str);
    let units = read(&dir.join("units.csv"));
    let n = units.len();
    let owners = read(&dir.join("owners.csv"));
    let mut eligible = vec![false; n];
    for r in &owners {
        let u: usize = r["unit"].parse().expect("unit");
        if r["owner"] == owner && u < n {
            eligible[u] = true;
        }
    }
    let area: Vec<f64> = units.iter().map(|r| num(r, "area_km2")).collect();
    let relief: Vec<f64> = units
        .iter()
        .map(|r| {
            (num(r, "mean_elevation_m") - num(r, "outlet_elevation_m")).max(0.0)
                / 1000.0
                / num(r, "area_km2").sqrt().max(1e-6)
        })
        .collect();
    // Built-up share per year and unit.
    let mut built: HashMap<i32, Vec<f64>> = HashMap::new();
    for r in read(&dir.join("landscape/landcover/shares.csv")) {
        if r["class"] != "built" {
            continue;
        }
        let y: i32 = r["year"].parse().expect("year");
        let u: usize = r["unit"].parse().expect("unit");
        built.entry(y).or_insert_with(|| vec![0.0; n])[u] = num(&r, "share");
    }
    let people_of = |year: i32| -> Vec<f64> {
        let mut out = vec![0.0; n];
        for r in read(&dir.join(format!("demand/demand-{year}.csv"))) {
            let u: usize = r["unit"].parse().expect("unit");
            if u < n {
                out[u] = num(&r, "population");
            }
        }
        out
    };
    let (p1991, p2011) = (people_of(1991), people_of(2011));
    let people_at = |year: f64| -> Vec<f64> {
        let t = ((year - 1991.0) / 20.0).clamp(0.0, 1.0);
        p1991
            .iter()
            .zip(&p2011)
            .map(|(a, b)| a + t * (b - a))
            .collect()
    };
    // Share of the people in the 100-year zone: the maps, else the national share.
    let mut flood = vec![0.106; n];
    let exposure = dir.join("flood/exposure.csv");
    if exposure.exists() {
        let mut mapped = vec![false; n];
        for r in read(&exposure) {
            let u: usize = r["unit"].parse().expect("unit");
            if u < n {
                mapped[u] = true;
                if (num(&r, "return_years") - 100.0).abs() < 1e-9 {
                    flood[u] = num(&r, "people_share");
                }
            }
        }
        // A mapped unit without a 100-year row has no people in that zone.
        for u in 0..n {
            if mapped[u] && !read_has_100(&exposure, u) {
                flood[u] = 0.0;
            }
        }
    }
    let state = |year: i32| -> Vec<UnitLand> {
        let b = &built[&year];
        let p = people_at(f64::from(year));
        (0..n)
            .map(|u| UnitLand {
                area_km2: area[u],
                built_km2: b[u] * area[u],
                people: p[u],
                relief: relief[u],
                flood_share: flood[u],
            })
            .collect()
    };
    let growth = |a: i32, b: i32| -> Vec<f64> {
        (0..n)
            .map(|u| (built[&b][u] - built[&a][u]) * area[u])
            .collect()
    };
    let periods = [(1990, 2006), (2006, 2018)];
    println!("national built-up area of the units of {owner}, km2:");
    for y in [1950, 1970, 1990, 2000, 2006, 2012, 2018, 2023] {
        let total: f64 = (0..n)
            .filter(|u| eligible[*u])
            .map(|u| built[&y][u] * area[u])
            .sum();
        println!("  {y}: {total:.1}");
    }
    let mut rules = Vec::new();
    for &(a, b) in &periods {
        let g = growth(a, b);
        let pos: f64 = (0..n).filter(|u| eligible[*u]).map(|u| g[u].max(0.0)).sum();
        let net: f64 = (0..n).filter(|u| eligible[*u]).map(|u| g[u]).sum();
        let beta = land_take::fit(&state(a), &g, &eligible);
        println!(
            "fit {a}-{b}: growth {net:.1} km2 net, {pos:.1} km2 in growing units ({:.2} ha a day); rule {}",
            pos * 100.0 / (f64::from(b - a) * 365.25),
            FEATURE_NAMES
                .iter()
                .zip(&beta)
                .map(|(n, b)| format!("{n} {b:.3}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        rules.push(beta);
    }
    let bench: [(&str, [f64; FEATURES]); 2] = [
        ("by area", [0.0; FEATURES]),
        ("by built-up area", [1.0, 0.0, 0.0, 0.0]),
    ];
    for (i, &(a, b)) in periods.iter().enumerate() {
        let other = periods[1 - i];
        let units = state(a);
        let g = growth(a, b);
        let mut rows: Vec<(String, [f64; FEATURES])> = vec![
            (format!("rule fitted {}-{}", other.0, other.1), rules[1 - i]),
            (format!("rule fitted {a}-{b} (in sample)"), rules[i]),
        ];
        rows.extend(bench.iter().map(|(n, r)| (n.to_string(), *r)));
        for (name, beta) in rows {
            let c = land_take::check(&land_take::shares(&units, &beta, &eligible), &g, &eligible);
            println!(
                "check on {a}-{b}, {name}: R2 {:.3}, correlation {:.3}, top tenth of units holds {:.1} % of the growth",
                c.r2,
                c.correlation,
                100.0 * c.top_tenth
            );
        }
    }
}

/// Whether the exposure table has a 100-year row for `unit`.
fn read_has_100(path: &Path, unit: usize) -> bool {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .skip(1)
        .any(|l| {
            let mut f = l.split(',');
            f.next().and_then(|u| u.parse::<usize>().ok()) == Some(unit)
                && f.next().and_then(|t| t.parse::<f64>().ok()) == Some(100.0)
        })
}
