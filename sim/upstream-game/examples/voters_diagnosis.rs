//! Why the frozen voter model gained too little (`docs/modules/politics-voters.md`, section 15.8). Descriptive: it fits nothing.
//!
//! `cargo run --release -p upstream-game --example voters_diagnosis -- <regions/common> <panel folder> <table.csv> [year]`
//!
//! Prints, for the elections after `year`, the error by election and by camp, the error with each group of effects left out, and how
//! often 25 elections drawn by country would pass the threshold of 0.97.

use std::path::Path;

use upstream_game::rng;
use upstream_game::voters::model::{CAMPS, Shares};
use upstream_game::voters::panel::{self, Case, Frozen, GROUPS, SIX};

type Failure = Box<dyn std::error::Error>;
const SAMPLES: usize = 10_000;

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [common, folder, name, rest @ ..] = args.as_slice() else {
        return Err("voters_diagnosis <common> <panel> <table.csv> [year]".into());
    };
    let from: f64 = rest.first().map_or(Ok(0.0), |y| y.parse())?;
    let m: Frozen = toml::from_str(&std::fs::read_to_string(
        Path::new(common).join("voters_panel.toml"),
    )?)?;
    let all = panel::read(&std::fs::read_to_string(Path::new(folder).join(name))?)?;
    let cases: Vec<Case> = all
        .into_iter()
        .filter(|c| c.year > from && c.country != "AUT")
        .collect();
    let predict = |a: &[f64]| -> Vec<Shares> {
        let one = |c: &Case| panel::predict(&m.form, a, m.volatility, c);
        cases.iter().map(one).collect()
    };
    let p = predict(&m.effects);
    let last: Vec<Shares> = cases.iter().map(|c| c.last).collect();
    let abroad: Vec<Shares> = cases.iter().map(panel::abroad).collect();
    let naive = panel::mean_error(&last, &cases).min(panel::mean_error(&abroad, &cases));
    let ratio = |p: &[Shares]| panel::mean_error(p, &cases) / naive;
    println!("{} elections, ratio {:.4}", cases.len(), ratio(&p));

    if cases.len() <= 40 {
        println!("\nelection      model   last  abroad  gain on last");
        for (k, c) in cases.iter().enumerate() {
            let e = [&p[k], &last[k], &abroad[k]].map(|p| panel::error(p, c));
            let gain = e[1] - e[0];
            println!(
                "{} {:.1}  {:6.2} {:6.2} {:6.2}  {gain:+.2}",
                c.country, c.year, e[0], e[1], e[2]
            );
        }
    }

    println!("\ncamp   mean change: real, model; mean error: model, last; right sign");
    for i in 0..SIX {
        let mine: Vec<usize> = (0..cases.len())
            .filter(|k| cases[*k].last[i] > 0.0)
            .collect();
        let mean = |f: &dyn Fn(usize) -> f64| {
            100.0 * mine.iter().map(|k| f(*k)).sum::<f64>() / mine.len() as f64
        };
        let change = |k: usize| cases[k].result[i] - cases[k].last[i];
        let step = |k: usize| p[k][i] - cases[k].last[i];
        println!(
            "{}  {:+.2} {:+.2}  {:.2} {:.2}  {:.0} % of {}",
            CAMPS[i],
            mean(&change),
            mean(&step),
            mean(&|k| (p[k][i] - cases[k].result[i]).abs()),
            mean(&|k| change(k).abs()),
            mean(&|k| f64::from(u8::from(change(k) * step(k) > 0.0))),
            mine.len()
        );
    }

    println!("\nratio with a group left out");
    for (group, (name, members)) in GROUPS.iter().enumerate() {
        if m.form.groups[group] {
            let mut a = m.effects;
            for &j in *members {
                a[j] = 0.0;
            }
            println!("{name}: {:.4}", ratio(&predict(&a)));
        }
    }

    let mut countries: Vec<&str> = cases.iter().map(|c| c.country.as_str()).collect();
    countries.sort_unstable();
    countries.dedup();
    let e: Vec<[f64; 3]> = (0..cases.len())
        .map(|k| [&p[k], &last[k], &abroad[k]].map(|p| panel::error(p, &cases[k])))
        .collect();
    println!("\nshare of samples that pass 0.97, by number of elections");
    for size in [25, 50, 100, 200] {
        let mut state = 2029;
        let passed = (0..SAMPLES)
            .filter(|_| {
                let mut sum = [0.0; 3];
                for _ in 0..size {
                    let pick = (rng::next_f64(&mut state) * countries.len() as f64) as usize;
                    let own: Vec<usize> = (0..cases.len())
                        .filter(|k| cases[*k].country == countries[pick])
                        .collect();
                    let k = own[(rng::next_f64(&mut state) * own.len() as f64) as usize];
                    for (s, e) in sum.iter_mut().zip(e[k]) {
                        *s += e;
                    }
                }
                sum[0] <= 0.97 * sum[1].min(sum[2])
            })
            .count();
        println!("{size}: {:.1} %", 100.0 * passed as f64 / SAMPLES as f64);
    }
    Ok(())
}
