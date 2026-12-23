//! What explains the growth of the federal states against the country (docs/modules/economy.md, section 4a).
//!
//!     cargo run --release -p upstream-game --example economy2_states -- data/processed/austria/economy/inputs

use std::path::Path;

use upstream_game::economy2::{price_fit::Fit, regional::StateRecord};

fn main() -> Result<(), String> {
    let inputs = std::env::args()
        .nth(1)
        .ok_or("usage: economy2_states INPUTS")?;
    let read = |name: &str| {
        std::fs::read_to_string(Path::new(&inputs).join(name)).map_err(|e| format!("{name}: {e}"))
    };
    let r = StateRecord::parse(&read("state_growth.csv")?, &read("state_nights.csv")?)?;
    let sd = |v: &[f64]| (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
    for (name, without) in [
        ("without 2020 to 2022", 2020..=2022),
        ("without 2020 and 2021", 2020..=2021),
    ] {
        println!("## {name}");
        let years: Vec<i32> = (r.years.0..=r.years.1)
            .filter(|y| !without.contains(y))
            .collect();
        let (early, late): (Vec<i32>, Vec<i32>) = years.iter().partition(|y| **y < 2016);
        for tourism in [false, true] {
            for (span, y) in [("to 2015", &early), ("all years", &years)] {
                let f = Fit::new(&r.rows(y, tourism)).ok_or("not identified")?;
                let b: Vec<String> =
                    f.b.iter()
                        .zip(&f.error)
                        .map(|(b, e)| format!("{b:.2} ({e:.2})"))
                        .collect();
                println!(
                    "structure{}, {span}: {}, R2 {:.2}, n {}",
                    if tourism { ", tourism" } else { "" },
                    b.join(", "),
                    f.r2,
                    f.rows
                );
                if span == "to 2015" {
                    let (model, _, n) = f.outside(&r.rows(&late, tourism));
                    let zero: Vec<f64> = r.rows(&late, false).iter().map(|x| x.3).collect();
                    let one: Vec<f64> = r.rows(&late, false).iter().map(|x| x.3 - x.2[0]).collect();
                    println!(
                        "    2016 to 2024, error: this {model:.2}, no difference {:.2}, structure with weight 1 {:.2} ({n})",
                        sd(&zero),
                        sd(&one)
                    );
                }
            }
        }
        let rests = r.rests(&years);
        let all: Vec<f64> = rests.iter().flat_map(|x| x.1.clone()).collect();
        let raw: Vec<f64> = r.rows(&years, false).iter().map(|x| x.3).collect();
        println!(
            "standard deviation: difference {:.2}, rest {:.2}",
            sd(&raw),
            sd(&all)
        );
        let pairs: Vec<(f64, f64)> = rests
            .windows(2)
            .filter(|w| w[1].0 == w[0].0 + 1)
            .flat_map(|w| {
                w[0].1
                    .iter()
                    .copied()
                    .zip(w[1].1.iter().copied())
                    .collect::<Vec<_>>()
            })
            .collect();
        let c = pairs.iter().map(|p| p.0 * p.1).sum::<f64>()
            / (pairs.iter().map(|p| p.0 * p.0).sum::<f64>()
                * pairs.iter().map(|p| p.1 * p.1).sum::<f64>())
            .sqrt();
        println!("correlation with the year before {c:.2}");
        for (k, s) in r.states.iter().enumerate() {
            let v: Vec<f64> = rests.iter().map(|x| x.1[k]).collect();
            println!("state {s}: rest {:.2}", sd(&v));
        }
    }
    let ends: Vec<f64> = r
        .states
        .iter()
        .map(|s| {
            (r.years.0..=r.years.1)
                .map(|y| r.deviation(y, *s) - r.structure(y, *s))
                .sum()
        })
        .collect();
    println!(
        "rests added up over {} to {} by state: {:.1?}, standard deviation {:.1}",
        r.years.0,
        r.years.1,
        ends,
        sd(&ends)
    );
    Ok(())
}
