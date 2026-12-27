//! Foreign links by partner and product against the record (`docs/modules/economy.md`, section 3c):
//!
//! `cargo run --release -p upstream-game --example economy2_foreign -- <regions/x> <regions/common> <inputs> <package dir>`
//!
//! 1. The dependence on imports by product and group of partners.
//! 2. A published reference: the stop of Russian gas in the study of the Complexity Science Hub (Pichler, Hurt, Reisch, Stangl and
//!    Thurner 2022, "Austria without Russian natural gas?", table 1): direct shocks to industry of 1.1 and 5.6 % of gross output
//!    become 1.9 and 9.1 % after two months.
//! 3. The output of the manufacturing divisions in the recorded episodes: demand passed through the table (what the model does
//!    today) against the same with imports that do not arrive. The size of a closure is not estimated; three sizes are shown.

use std::collections::BTreeMap;
use std::path::Path;

use upstream_game::economy2::csv::Csv;
use upstream_game::economy2::foreign::{Closure, Foreign};
use upstream_game::economy2::rules;
use upstream_game::economy2::shock::{Baseline, Disturbance};
use upstream_game::economy2::split::SplitSettings;
use upstream_game::economy2::tables::{self, Tables};

type Failure = Box<dyn std::error::Error>;

/// Output lost by product over `seasons` with the disturbance in each, share of the output of the product, and all products
/// together: `(by product, total, direct)` in shares of the gross output.
fn losses(
    t: &Tables,
    base: &Baseline,
    r: &rules::Rules,
    d: &Disturbance,
    seasons: usize,
) -> (Vec<f64>, f64, f64) {
    let (n, m) = (t.products.len(), t.states.len());
    let x = &t.cells.output;
    let all: f64 = x.iter().sum();
    let mut state = None;
    let mut by = vec![0.0; n];
    for _ in 0..seasons {
        let l = base.season(&mut state, d, &r.shocks);
        for c in 0..n * m {
            by[c % n] += l.cells[c] * x[c] / seasons as f64;
        }
    }
    let total: f64 = by.iter().sum::<f64>() / all;
    let direct: f64 = (0..n * m).map(|c| d.flood[c] * x[c]).sum::<f64>() / all;
    for (i, b) in by.iter_mut().enumerate() {
        let sum: f64 = (0..m).map(|s| x[s * n + i]).sum();
        *b = if sum > 0.0 { *b / sum } else { 0.0 };
    }
    (by, total, direct)
}

/// Weighted root mean square error (points of the logarithm times 100) and correlation of `(model, record, weight)`.
fn fit(pairs: &[(f64, f64, f64)]) -> (f64, f64) {
    let w: f64 = pairs.iter().map(|p| p.2).sum();
    let mean = |k: usize| pairs.iter().map(|p| p.2 * [p.0, p.1][k]).sum::<f64>() / w;
    let (a, b) = (mean(0), mean(1));
    let cov: f64 = pairs.iter().map(|p| p.2 * (p.0 - a) * (p.1 - b)).sum();
    let va: f64 = pairs.iter().map(|p| p.2 * (p.0 - a).powi(2)).sum();
    let vb: f64 = pairs.iter().map(|p| p.2 * (p.1 - b).powi(2)).sum();
    let e: f64 = pairs.iter().map(|p| p.2 * (p.0 - p.1).powi(2)).sum::<f64>() / w;
    (100.0 * e.sqrt(), cov / (va * vb).sqrt())
}

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [region, common, inputs, package] = args.as_slice() else {
        return Err("economy2_foreign <region> <common> <inputs> <package dir>".into());
    };
    let (inputs, package) = (Path::new(inputs), Path::new(package));
    let read = |dir: &Path, name: &str| std::fs::read_to_string(dir.join(name));
    let (r, _) = rules::parse(
        &read(Path::new(common), "economy2.toml")?,
        &read(Path::new(region), "economy2.toml")?,
    )?
    .ok_or("no economy2.toml")?;
    let t = Tables::load(&package.join("economy"))?;
    let f: Foreign = t.foreign.clone().ok_or("package without foreign tables")?;
    let (n, m, k) = (t.products.len(), t.states.len(), f.groups.len());
    let x: Vec<f64> = (0..n)
        .map(|i| (0..m).map(|s| t.cells.output[s * n + i]).sum())
        .collect();
    let va: Vec<f64> = (0..n)
        .map(|i| (0..m).map(|s| t.cells.value_added[s * n + i]).sum())
        .collect();

    // 1. Dependence.
    println!(
        "## Imported inputs by product: million EUR, share of all inputs of the product (domestic and imported), shares of the groups {:?}",
        f.groups
    );
    let mut rows: Vec<(usize, f64, f64)> = (0..n)
        .map(|i| {
            let imported: f64 = (0..n).map(|j| f.imports[i * n + j] * x[j]).sum();
            let home: f64 = (0..n).map(|j| t.coefficients[i * n + j] * x[j]).sum();
            (i, imported, imported / (imported + home).max(1e-9))
        })
        .collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (i, imported, share) in rows.iter().take(14) {
        let groups: Vec<String> = (0..k)
            .map(|g| format!("{:.0}", 100.0 * f.import_share[i * k + g]))
            .collect();
        println!(
            "{:<7} {imported:7.0}  {:3.0} %  {}",
            t.products[*i],
            100.0 * share,
            groups.join(" ")
        );
    }
    let all_imports: f64 = rows.iter().map(|r| r.1).sum();
    let all_inputs: f64 = (0..n * n).map(|c| t.coefficients[c] * x[c % n]).sum();
    println!("all imported inputs {all_imports:.0}, domestic inputs {all_inputs:.0}");
    println!("## Largest imported inputs of an industry, percent of its output");
    let mut pairs: Vec<(usize, usize, f64)> = (0..n * n)
        .filter(|c| c / n != c % n)
        .map(|c| (c / n, c % n, f.imports[c]))
        .collect();
    pairs.sort_by(|a, b| b.2.total_cmp(&a.2));
    let line: Vec<String> = pairs
        .iter()
        .take(12)
        .map(|(i, j, a)| format!("{} in {} {:.1}", t.products[*i], t.products[*j], 100.0 * a))
        .collect();
    println!("{}", line.join("; "));
    println!("## Exports by product, shares of the groups, percent");
    let mut ex: Vec<(usize, f64)> = (0..n)
        .map(|i| (i, (0..m).map(|s| t.cells.demand[3][s * n + i]).sum()))
        .collect();
    ex.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (i, value) in ex
        .iter()
        .filter(|e| t.products[e.0].starts_with('C'))
        .take(8)
    {
        let groups: Vec<String> = (0..k)
            .map(|g| format!("{:.0}", 100.0 * f.export_share[i * k + g]))
            .collect();
        println!("{:<7} {value:7.0}  {}", t.products[*i], groups.join(" "));
    }

    println!("## Exports of the states by group of partners, percent of the output of the state");
    for st in 0..m {
        let out: f64 = t.cells.output[st * n..(st + 1) * n].iter().sum();
        let by: Vec<String> = (0..k)
            .map(|g| {
                let v: f64 = (0..n)
                    .map(|i| t.cells.demand[3][st * n + i] * f.export_share[i * k + g])
                    .sum();
                format!("{:.1}", 100.0 * v / out)
            })
            .collect();
        println!("{:<18} {}", t.states[st].name, by.join(" "));
    }

    // 2. The published gas stop: a closure of mining, manufacturing, water and construction with the direct shock of the study.
    let base = Baseline::new(&t, &r.shocks);
    println!(
        "## Direct shock to industry as in the gas study (1.1 and 5.6 % of gross output), one season; the study: 1.9 and 9.1 % after two months"
    );
    let industry = |i: usize| {
        let p = &t.products[i];
        p.starts_with('B') || p.starts_with('C') || p.starts_with('E') || p.starts_with('F')
    };
    let hit: f64 = (0..n).filter(|i| industry(*i)).map(|i| x[i]).sum();
    let total: f64 = x.iter().sum();
    for direct in [0.011, 0.056] {
        let c = direct * total / hit;
        let closed: Vec<f64> = (0..n * m)
            .map(|c2| if industry(c2 % n) { c } else { 0.0 })
            .collect();
        let (_, lost, d) = losses(&t, &base, &r, &Disturbance::flood(closed), 1);
        println!(
            "closed {:.1} % of the industries: direct {:.2} %, total {:.2} % of gross output, ratio {:.2} (study {:.2})",
            100.0 * c,
            100.0 * d,
            100.0 * lost,
            lost / d,
            if direct < 0.02 { 1.9 / 1.1 } else { 9.1 / 5.6 }
        );
    }
    // The same direct shock on the industries that use most gas (paper, chemicals, glass and cement, metals).
    let heavy = |i: usize| ["C17", "C20", "C23", "C24"].contains(&t.products[i].as_str());
    let hit: f64 = (0..n).filter(|i| heavy(*i)).map(|i| x[i]).sum();
    for direct in [0.011, 0.056] {
        let c = direct * total / hit;
        let closed: Vec<f64> = (0..n * m)
            .map(|c2| if heavy(c2 % n) { c } else { 0.0 })
            .collect();
        let (_, lost, d) = losses(&t, &base, &r, &Disturbance::flood(closed), 1);
        println!(
            "closed {:.1} % of paper, chemicals, minerals and metals: direct {:.2} %, total {:.2} %, ratio {:.2}",
            100.0 * c,
            100.0 * d,
            100.0 * lost,
            lost / d
        );
    }
    // The same as missing imports of mining products (crude oil, gas, ores) from every group.
    let none = vec![0.0; n * m];
    let close = |prefix: &str, groups: &[&str], share: f64| -> Closure {
        let mut c = Closure {
            imports: vec![0.0; n * k],
            demand: vec![0.0; k],
        };
        for g in 0..k {
            if groups.is_empty() || groups.contains(&f.groups[g].as_str()) {
                let one = f.close(&t.products, &[prefix], &f.groups[g], share);
                c.imports
                    .iter_mut()
                    .zip(one.imports)
                    .for_each(|(a, b)| *a += b);
            }
        }
        c
    };
    let abroad = |c: Closure| Disturbance {
        foreign: Some(c),
        ..Disturbance::flood(none.clone())
    };
    println!(
        "## Imports of mining products (B) that do not arrive, four seasons: loss of gross output, percent, and the industries hit most"
    );
    for share in [0.1, 0.2, 0.3, 0.5] {
        let (by, lost, _) = losses(&t, &base, &r, &abroad(close("B", &[], share)), 4);
        let mut most: Vec<(usize, f64)> = by.iter().copied().enumerate().collect();
        most.sort_by(|a, b| b.1.total_cmp(&a.1));
        let names: Vec<String> = most
            .iter()
            .take(6)
            .map(|(i, l)| format!("{} {:.1}", t.products[*i], 100.0 * l))
            .collect();
        println!(
            "{:.0} % closed: {:.2} %; {}",
            100.0 * share,
            100.0 * lost,
            names.join(", ")
        );
    }

    // 3. Episodes.
    let s = SplitSettings {
        delta: r.split.location_quotient_exponent.get(),
        beta: r.split.distance_exponent.get(),
    };
    let b = tables::build(inputs, 2022, &s, &r)?;
    let q = Csv::parse("quarterly.csv", &read(inputs, "quarterly.csv")?)?;
    let quarter = q.column("quarter")?;
    let series: Vec<Vec<f64>> = ["consumption", "investment", "government", "exports", "gdp"]
        .iter()
        .map(|c| q.numbers(c))
        .collect::<Result<_, _>>()?;
    let year_sum = |c: usize, year: i32| -> f64 {
        (0..q.len())
            .filter(|row| q.text(*row, quarter).starts_with(&year.to_string()))
            .map(|row| series[c][row])
            .sum()
    };
    let o = Csv::parse("industry_output.csv", &read(inputs, "industry_output.csv")?)?;
    let (oq, op, ov) = (
        o.column("quarter")?,
        o.column("product")?,
        o.numbers("index")?,
    );
    let mut index: BTreeMap<(String, i32), (f64, f64)> = BTreeMap::new();
    for (row, value) in ov.iter().enumerate() {
        let year: i32 = o.text(row, oq)[..4].parse()?;
        let e = index
            .entry((o.text(row, op).to_string(), year))
            .or_default();
        *e = (e.0 + value, e.1 + 1.0);
    }
    let level = |p: &str, year: i32| {
        index
            .get(&(p.to_string(), year))
            .filter(|e| e.1 == 4.0)
            .map(|e| e.0 / 4.0)
    };
    let nat = &b.national;
    let required: Vec<Vec<f64>> = (0..5)
        .map(|c| nat.required_output(&nat.demand[c]))
        .collect();
    type Case<'a> = (&'a str, i32, i32, &'a str, Vec<&'a str>, &'a str);
    let cases: [Case; 3] = [
        ("financial crisis", 2008, 2009, "", vec![], ""),
        (
            "supply bottlenecks",
            2019,
            2021,
            "C26",
            vec!["east_asia"],
            "C29",
        ),
        ("gas", 2021, 2023, "B", vec![], "C20"),
    ];
    println!(
        "## Output of the manufacturing divisions, logarithmic change times 100: record against demand through the table, and with missing imports"
    );
    for (name, from, to, product, groups, watch) in cases {
        let growth: Vec<f64> = (0..5)
            .map(|c| year_sum(c, to) / year_sum(c, from) - 1.0)
            .collect();
        // Stocks and valuables move with GDP.
        let demand: Vec<f64> = (0..n)
            .map(|i| {
                let dx: f64 = (0..5).map(|c| required[c][i] * growth[c]).sum();
                (1.0 + dx / nat.output[i].max(1e-9)).max(0.01).ln()
            })
            .collect();
        let list: Vec<usize> = (0..n)
            .filter(|i| t.products[*i].starts_with('C') && level(&t.products[*i], from).is_some())
            .collect();
        let record: Vec<f64> = list
            .iter()
            .map(|i| {
                let p = &t.products[*i];
                (level(p, to).unwrap_or(1.0) / level(p, from).unwrap_or(1.0)).ln()
            })
            .collect();
        let mean = |v: &dyn Fn(usize) -> f64| -> f64 {
            list.iter()
                .enumerate()
                .map(|(k2, i)| va[*i] * v(k2))
                .sum::<f64>()
                / list.iter().map(|i| va[*i]).sum::<f64>()
        };
        let rec_mean = mean(&|k2| record[k2]);
        println!(
            "{name}, {from} to {to}: demand growth {:?}; manufacturing recorded {:.1}, demand model {:.1}",
            growth
                .iter()
                .map(|g| format!("{:.1}", 100.0 * g))
                .collect::<Vec<_>>(),
            100.0 * rec_mean,
            100.0 * mean(&|k2| demand[list[k2]])
        );
        let judge = |label: &str, lost: Option<&Vec<f64>>| {
            let model = |i: usize| demand[i] + lost.map_or(0.0, |l| (1.0 - l[i]).max(0.01).ln());
            let pairs: Vec<(f64, f64, f64)> = list
                .iter()
                .enumerate()
                .map(|(k2, i)| (model(*i), record[k2], va[*i]))
                .collect();
            let e = fit(&pairs);
            // The pattern alone: both without their means.
            let (am, bm) = (mean(&|k2| model(list[k2])), rec_mean);
            let centred: Vec<(f64, f64, f64)> =
                pairs.iter().map(|p| (p.0 - am, p.1 - bm, p.2)).collect();
            let w = list.iter().position(|i| t.products[*i] == watch);
            println!(
                "  {label:<34} error {:5.1}, without the means {:5.1}, r {:5.2}{}",
                e.0,
                fit(&centred).0,
                e.1,
                w.map_or(String::new(), |k2| format!(
                    "; {watch}: model {:.1}, record {:.1}",
                    100.0 * model(list[k2]),
                    100.0 * record[k2]
                ))
            );
        };
        judge("demand through the table", None);
        if !product.is_empty() {
            for share in if product == "B" {
                [0.1, 0.2, 0.3]
            } else {
                [0.3, 0.5, 0.8]
            } {
                let (by, ..) = losses(&t, &base, &r, &abroad(close(product, &groups, share)), 4);
                judge(
                    &format!(
                        "and {:.0} % of the imports of {product} missing",
                        100.0 * share
                    ),
                    Some(&by),
                );
            }
        }
        let rows: Vec<String> = list
            .iter()
            .enumerate()
            .map(|(k2, i)| {
                format!(
                    "{} {:.0}/{:.0}",
                    t.products[*i],
                    100.0 * record[k2],
                    100.0 * demand[*i]
                )
            })
            .collect();
        println!("  record/demand model: {}", rows.join(" "));
    }
    Ok(())
}
