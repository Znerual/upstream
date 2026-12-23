//! Do the trade partners explain the exports better than the euro area (docs/modules/economy.md, section 3b)?
//!
//!     cargo run --release -p upstream-game --example economy2_partners -- data/processed/austria/economy/inputs

use std::path::Path;

use upstream_game::economy2::{
    csv::Csv,
    partners::{self, HOME, line},
    price_fit::{Fit, Row},
};

/// Years outside the estimates: the pandemic and the return from it.
const LEFT_OUT: std::ops::RangeInclusive<i32> = 2020..=2022;
const LAST_ESTIMATE: i32 = 2014;

fn main() -> Result<(), String> {
    let inputs = std::env::args()
        .nth(1)
        .ok_or("usage: economy2_partners INPUTS")?;
    let read = |name: &str| {
        std::fs::read_to_string(Path::new(&inputs).join(name)).map_err(|e| format!("{name}: {e}"))
    };
    let growth = partners::growth(&read("partner_growth.csv")?)?;
    let goods = read("partner_exports.csv")?;
    let exports = partners::exports(&goods)?;
    // Real exports of goods and services by year.
    let t = Csv::parse("quarterly.csv", &read("quarterly.csv")?)?;
    let (quarter, x) = (t.column("quarter")?, t.numbers("exports")?);
    let mut year = std::collections::BTreeMap::<i32, (f64, u32)>::new();
    for (r, x) in x.iter().enumerate() {
        let y: i32 = t.text(r, quarter)[..4].parse().map_err(|_| "quarter")?;
        let e = year.entry(y).or_default();
        *e = (e.0 + x, e.1 + 1);
    }
    let real = |y: i32| {
        let full = |y: i32| year.get(&y).filter(|v| v.1 == 4).map(|v| v.0);
        Some(100.0 * (full(y)? / full(y - 1)?).ln())
    };
    println!("## Growth of real exports, on the growth of ...");
    let years: Vec<i32> = (2003..=2025).filter(|y| !LEFT_OUT.contains(y)).collect();
    for name in ["the euro area", "all partners"] {
        let points = |keep: &dyn Fn(i32) -> bool| -> Vec<(f64, f64)> {
            years
                .iter()
                .filter(|y| keep(**y))
                .filter_map(|y| {
                    let g = if name == "all partners" {
                        partners::all_partners(&growth, &exports, *y)?
                    } else {
                        *growth.get(y)?.get(HOME)?
                    };
                    Some((g, real(*y)?))
                })
                .collect()
        };
        let (_, slope, r2) = line(&points(&|_| true)).ok_or("line")?;
        let (a, b, _) = line(&points(&|y| y <= LAST_ESTIMATE)).ok_or("line")?;
        let test = points(&|y| y > LAST_ESTIMATE);
        let error = test
            .iter()
            .map(|p| (p.1 - a - b * p.0).powi(2))
            .sum::<f64>()
            / test.len() as f64;
        println!(
            "{name}: slope {slope:.2}, R2 {r2:.2}, {} years; estimated to {LAST_ESTIMATE}, error in the {} years after it {:.2} points",
            points(&|_| true).len(),
            test.len(),
            error.sqrt()
        );
    }
    // Exports by product, group and year.
    let t = Csv::parse("partner_exports.csv", &goods)?;
    let (y, p, g, m) = (
        t.numbers("year")?,
        t.column("product")?,
        t.column("group")?,
        t.numbers("meur")?,
    );
    let mut table =
        std::collections::BTreeMap::<(String, String), std::collections::BTreeMap<i32, f64>>::new();
    for r in 0..t.len() {
        table
            .entry((t.text(r, p).into(), t.text(r, g).into()))
            .or_default()
            .insert(y[r] as i32, m[r]);
    }
    println!(
        "## Growth of the exports of a product to a group on the growth of the group, against the other pairs of the year"
    );
    let mut all: Vec<Row> = Vec::new();
    for (k, ((_, group), v)) in table.iter().enumerate() {
        for y in &years {
            // Pairs above 50 million EUR; changes above 40 % are single orders or changes of the classification.
            let (Some(a), Some(b)) = (v.get(y), v.get(&(y - 1)).filter(|b| **b > 50.0)) else {
                continue;
            };
            let Some(x) = growth.get(y).and_then(|g| g.get(group)) else {
                continue;
            };
            all.push((
                k,
                4 * y,
                vec![*x],
                (100.0 * (a / b).ln()).clamp(-40.0, 40.0),
            ));
        }
    }
    // The mean of every year is taken out.
    let centred = |rows: &[Row]| -> Vec<Row> {
        rows.iter()
            .map(|r| {
                let same: Vec<&Row> = rows.iter().filter(|o| o.1 == r.1).collect();
                let n = same.len() as f64;
                (
                    r.0,
                    r.1,
                    vec![r.2[0] - same.iter().map(|o| o.2[0]).sum::<f64>() / n],
                    r.3 - same.iter().map(|o| o.3).sum::<f64>() / n,
                )
            })
            .collect()
    };
    let all = centred(&all);
    let (early, late): (Vec<Row>, Vec<Row>) =
        all.iter().cloned().partition(|r| r.1 <= 4 * LAST_ESTIMATE);
    for (name, rows) in [
        ("all years", &all),
        ("to 2014", &early),
        ("after 2014", &late),
    ] {
        let f = Fit::new(rows).ok_or("not identified")?;
        println!(
            "{name}: {:.2} ({:.2}), R2 {:.3}, n {}",
            f.b[0], f.error[0], f.r2, f.rows
        );
    }
    let b = Fit::new(&early).ok_or("not identified")?.b[0];
    let rms = |b: f64| {
        (late.iter().map(|r| (r.3 - b * r.2[0]).powi(2)).sum::<f64>() / late.len() as f64).sqrt()
    };
    println!(
        "error after 2014: with the slope to 2014 {:.2}, without {:.2} points",
        rms(b),
        rms(0.0)
    );
    Ok(())
}
