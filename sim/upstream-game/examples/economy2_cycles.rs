//! Tests of long cycles and of the waits between crises on the Maddison Project Database, and of the distance between the peaks of the
//! model (docs/modules/economy.md, section 3a).
//!
//!     cargo run --release -p upstream-game --example economy2_cycles -- regions/austria regions/common data/processed/austria/economy/inputs PACKAGE

use std::path::Path;

use upstream_game::economy2::{
    Economy2, Model, cycle,
    estimate::{Record, quantile},
    longrun as lr,
};

const COUNTRIES: [&str; 16] = [
    "AUT", "DEU", "ITA", "CHE", "FRA", "GBR", "NLD", "BEL", "DNK", "SWE", "NOR", "FIN", "ESP",
    "USA", "CAN", "AUS",
];
const BANDS: [(&str, (f64, f64)); 5] = [
    ("Kitchin 3-5", (3.0, 5.0)),
    ("Juglar 7-11", (7.0, 11.0)),
    ("Kuznets 15-25", (15.0, 25.0)),
    ("financial 15-20", (15.0, 20.0)),
    ("Kondratiev 40-60", (40.0, 60.0)),
];

/// The world wars with the years of recovery that follow them.
fn peace(y: i32) -> bool {
    !(1914..=1921).contains(&y) && !(1939..=1951).contains(&y)
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [region, common, inputs, package] = a.as_slice() else {
        return Err("usage: economy2_cycles REGION COMMON INPUTS PACKAGE".into());
    };
    let text = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let panel = lr::parse(&text(&Path::new(inputs).join("long_gdp.csv"))?)?;
    let bands: Vec<(f64, f64)> = BANDS.iter().map(|b| b.1).collect();
    println!(
        "## Power against red noise: mean share of the variance (probability of the null), 2,000 panels"
    );
    for (name, years, list) in [
        (
            "16 countries 1871-2019 without the wars",
            (1871, 2019),
            &COUNTRIES[..],
        ),
        ("16 countries 1871-1913", (1871, 1913), &COUNTRIES[..]),
        ("16 countries 1952-2019", (1952, 2019), &COUNTRIES[..]),
        (
            "Austria 1871-2019 without the wars",
            (1871, 2019),
            &COUNTRIES[..1],
        ),
        ("Austria 1952-2019", (1952, 2019), &COUNTRIES[..1]),
    ] {
        let g: Vec<Vec<f64>> = list
            .iter()
            .map(|c| lr::growth(&panel[*c], years, &peace))
            .collect();
        let span = f64::from(years.1 - years.0 + 1);
        let r = lr::red_noise_test(&g, &bands, 2000, 7);
        let row: Vec<String> = BANDS
            .iter()
            .zip(&r)
            // A wave needs two periods in the record.
            .filter(|(b, _)| 2.0 * b.1.0 <= span)
            .map(|(b, (p, null))| format!("{} {:.3} ({null:.3})", b.0, p))
            .collect();
        println!("{name}: {}", row.join("; "));
    }
    println!(
        "## Forecasts of the mean growth 1971-2019, error of the autoregression and with the best wave of the band"
    );
    for (name, band) in BANDS {
        for horizon in [1, 3, 5] {
            let (mut plain, mut with) = (Vec::new(), Vec::new());
            for c in COUNTRIES {
                let g = lr::growth(&panel[c], (1871, 2019), &peace);
                for (a, b) in lr::wave_forecast(&g, band, 99, horizon) {
                    plain.push(a);
                    with.push(b);
                }
            }
            let rms = |v: &[f64]| (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
            println!(
                "{name}, {horizon} years: {:.2} and {:.2} points",
                rms(&plain),
                rms(&with)
            );
        }
    }
    println!("## Waits between crises (falls of GDP per head), years; shape 1: constant hazard");
    for (years, name) in [
        ((1870, 1913), "1870-1913"),
        ((1951, 2019), "1951-2019"),
        ((1951, 2022), "1951-2022"),
    ] {
        for depth in [2.0, 3.0, 4.0] {
            let by: Vec<(usize, Vec<(f64, bool)>)> = COUNTRIES
                .iter()
                .map(|c| {
                    let e = lr::crises(&panel[*c], years, depth);
                    (e.len(), lr::waits(&e, years.1))
                })
                .collect();
            let events: usize = by.iter().map(|b| b.0).sum();
            let rate = f64::from(years.1 - years.0) * COUNTRIES.len() as f64 / events.max(1) as f64;
            let all: Vec<(f64, bool)> = by.iter().flat_map(|b| b.1.clone()).collect();
            let Some(w) = lr::weibull(&all) else {
                println!(
                    "{name}, {depth} %: {events} crises, one in {rate:.0} years; too few waits"
                );
                continue;
            };
            // Countries drawn with replacement.
            let mut seed = 11_u64;
            let mut shapes: Vec<f64> = (0..1000)
                .filter_map(|_| {
                    let v: Vec<(f64, bool)> = (0..by.len())
                        .flat_map(|_| {
                            let k = (upstream_game::rng::next_f64(&mut seed) * by.len() as f64)
                                as usize;
                            by[k.min(by.len() - 1)].1.clone()
                        })
                        .collect();
                    lr::weibull(&v).map(|w| w.shape)
                })
                .collect();
            shapes.sort_by(f64::total_cmp);
            println!(
                "{name}, {depth} %: {events} crises, one in {rate:.1} years; {} waits, shape {:.2} ({:.2} to {:.2}), scale {:.1}, gain over a constant hazard {:.1}; constant: mean {:.1}",
                all.len(),
                w.shape,
                quantile(&shapes, 0.025),
                quantile(&shapes, 0.975),
                w.scale,
                w.gain,
                w.constant
            );
        }
    }
    for depth in [1.0, 2.0, 3.0] {
        println!(
            "Austria 1951-2022, {depth} %: {:?}",
            lr::crises(&panel["AUT"], (1951, 2022), depth)
        );
    }
    println!("## Distance between the peaks of the gap, years");
    let mut e = Economy2::parse(
        &text(&Path::new(common).join("economy2.toml"))?,
        &text(&Path::new(region).join("economy2.toml"))?,
    )?
    .ok_or("no rules")?;
    let record = Record::parse(
        &text(&Path::new(inputs).join("quarterly.csv"))?,
        e.rules.excluded(),
    )?;
    e.country.enabled = true;
    e.attach(Path::new(package))?;
    let model = e.model.clone().ok_or("no economy/ in the package")?;
    // The same measure for both: deviation from a straight line over the window.
    let detrend = |v: &[f64]| -> Vec<f64> {
        let n = v.len() as f64;
        let (mt, mv) = ((n - 1.0) / 2.0, v.iter().sum::<f64>() / n);
        let b = v
            .iter()
            .enumerate()
            .map(|(t, x)| (t as f64 - mt) * (x - mv))
            .sum::<f64>()
            / (0..v.len()).map(|t| (t as f64 - mt).powi(2)).sum::<f64>();
        v.iter()
            .enumerate()
            .map(|(t, x)| x - mv - b * (t as f64 - mt))
            .collect()
    };
    let mean = |d: &[usize]| d.iter().sum::<usize>() as f64 / d.len().max(1) as f64 / 4.0;
    let q = |t: &str| cycle::quarter_index(t).expect("quarter");
    let last = (q("2019Q4") - record.first) as usize;
    let real = detrend(&record.log_gdp[..=last]);
    for half in [4, 6, 8] {
        let d = lr::peak_distances(&real, half);
        let start = cycle::CycleState::default();
        let mut sim: Vec<f64> = model
            .paths(&start, 2000, real.len() + 40, 3)
            .iter()
            .map(|p| lr::peak_distances(&detrend(&p[40..]), half))
            .filter(|d| !d.is_empty())
            .map(|d| mean(&d))
            .collect();
        sim.sort_by(f64::total_cmp);
        let below = sim.iter().filter(|x| **x <= mean(&d)).count() as f64 / sim.len() as f64;
        println!(
            "window of {half} quarters: record {:.1} ({} distances), model {:.1} ({:.1} to {:.1}), share of the paths at or below the record {below:.2}",
            mean(&d),
            d.len(),
            quantile(&sim, 0.5),
            quantile(&sim, 0.05),
            quantile(&sim, 0.95)
        );
    }
    println!(
        "## Falls of GDP per head in the model by the interval between crises, one in ... years"
    );
    let recent = (1981, 2019);
    let (mut sum, mut count) = (0.0, 0.0);
    for c in COUNTRIES {
        for g in lr::growth(&panel[c], recent, &peace)
            .iter()
            .filter(|g| g.is_finite())
        {
            sum += g;
            count += 1.0;
        }
    }
    let growth: f64 = sum / count;
    for depth in [2.0, 3.0, 4.0] {
        for (years, name) in [(recent, "1981-2019"), ((1981, 2022), "1981-2022")] {
            let n: usize = COUNTRIES
                .iter()
                .map(|c| lr::crises(&panel[*c], years, depth).len())
                .sum();
            println!(
                "record {name}, 16 countries, {depth} %: {n} crises, one in {:.0} years",
                f64::from(years.1 - years.0) * COUNTRIES.len() as f64 / n.max(1) as f64
            );
        }
    }
    for interval in [1e9, 60.0, 45.0, 32.0, 15.0] {
        let mut rules = model.rules.clone();
        rules.cycle.crisis_interval_years.value = interval;
        let m = Model::new(&rules, &e.country, model.tables.clone())?;
        let paths = m.paths(&cycle::CycleState::default(), 2000, 4 * 60, 5);
        let mut found = [0_usize; 3];
        for p in &paths {
            // Yearly levels with the mean growth of the 16 countries.
            let levels: std::collections::BTreeMap<i32, f64> = p
                .chunks(4)
                .zip(0..)
                .map(|(q, y)| (y, q.iter().sum::<f64>() / 4.0 + growth * f64::from(y)))
                .collect();
            for (f, d) in found.iter_mut().zip([2.0, 3.0, 4.0]) {
                *f += lr::crises(&levels, (0, 59), d).len();
            }
        }
        let every = found.map(|f| 59.0 * paths.len() as f64 / f.max(1) as f64);
        println!(
            "crisis every {interval:.0} years, growth {growth:.2} %: 2 % one in {:.0}, 3 % one in {:.0}, 4 % one in {:.0} years",
            every[0], every[1], every[2]
        );
    }
    Ok(())
}
