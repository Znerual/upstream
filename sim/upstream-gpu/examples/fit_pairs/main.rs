//! Fits the weather generator with the pair statistics on the CPU reference or on a GPU and
//! compares the fitted parameters with `upstream_sim::weather::fit::fit` (the unchanged fit).
//!
//! `cargo run --release -p upstream-gpu --example fit_pairs -- FORCING_DIR [--stride K]
//!  [--units N] [--backend cpu|auto|nvidia|amd|intel|INDEX] [--tetrachoric-cpu] [--plain]
//!  [--calibrate-years N] [--reference] [--repeat]`
//!
//! `--stride K --units N` takes every K-th unit, at most N (a cut-out of a large package);
//! `--reference` also runs the unchanged fit and prints the largest difference per parameter;
//! `--repeat` runs the chosen backend twice and checks that the parameters are bit-identical;
//! `--save FILE` writes all parameters at f64 (little endian, in `fields` order) and
//! `--compare-with FILE` compares with such a file (for example a saved CPU reference).

mod harness;

use std::time::Instant;

use upstream_gpu::{AdapterChoice, GpuOptions, GpuPairs};
use upstream_sim::weather::calendar::parse_date;
use upstream_sim::weather::fit::{FitOptions, TrainingData};
use upstream_sim::weather::pairs::{CpuPairs, PairStatistics};
use upstream_sim::weather::params::{VARS, WeatherParams};

fn arg<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn fields(p: &WeatherParams) -> Vec<(&'static str, Vec<f64>)> {
    vec![
        ("trend_per_year", p.trend_per_year.to_vec()),
        ("min_dtr_k", vec![p.min_dtr_k]),
        ("p_dry", p.p_dry.clone()),
        ("p_amount", p.p_amount.clone()),
        ("p_tail", p.p_tail.clone()),
        ("p_corr", p.p_corr.clone()),
        ("p_phi", p.p_phi.clone()),
        ("seasonal_mean", p.seasonal_mean.clone()),
        ("other_table", p.other_table.clone()),
        ("other_beta", p.other_beta.clone()),
        ("other_sigma_b", p.other_sigma_b.clone()),
        ("other_cb", p.other_cb.clone()),
        ("other_phi_b", p.other_phi_b.clone()),
        ("other_ceps", p.other_ceps.clone()),
        ("other_phi_eps", p.other_phi_eps.clone()),
        ("class_thr", p.class_thr.clone()),
        ("other_delta", p.other_delta.clone()),
        ("other_gamma", p.other_gamma.clone()),
        ("other_resid_scale", p.other_resid_scale.clone()),
        ("amount_corr", p.amount_corr.clone()),
        ("amount_phi", p.amount_phi.clone()),
        ("amount_coupling", vec![p.amount_coupling]),
        ("slow_corr", p.slow_corr.clone()),
        ("alpha", p.alpha.to_vec()),
        ("beta", p.beta.to_vec()),
        ("mean_std_30", p.mean_std_30.to_vec()),
        ("mean_std_365", p.mean_std_365.to_vec()),
        ("clim_mean", p.clim_mean.clone()),
        ("clim_sd", p.clim_sd.clone()),
    ]
}

fn save(p: &WeatherParams, path: &str) -> Result<(), String> {
    let bytes: Vec<u8> = fields(p)
        .iter()
        .flat_map(|(_, v)| v.iter().flat_map(|x| x.to_le_bytes()))
        .collect();
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

fn compare_file(p: &WeatherParams, path: &str) -> Result<f64, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut all = bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|b| f64::from_le_bytes(*b));
    let mine = fields(p);
    let other: Vec<(&'static str, Vec<f64>)> = mine
        .iter()
        .map(|(n, v)| (*n, all.by_ref().take(v.len()).collect()))
        .collect();
    Ok(compare_fields(other, mine))
}

fn compare(a: &WeatherParams, b: &WeatherParams) -> f64 {
    compare_fields(fields(a), fields(b))
}

fn compare_fields(a: Vec<(&'static str, Vec<f64>)>, b: Vec<(&'static str, Vec<f64>)>) -> f64 {
    let mut worst = 0.0f64;
    for ((name, x), (_, y)) in a.into_iter().zip(b) {
        let (mut max_abs, mut sum_abs, mut differ) = (0.0f64, 0.0f64, 0usize);
        for (p, q) in x.iter().zip(&y) {
            let d = (p - q).abs();
            if p != q {
                differ += 1;
            }
            max_abs = max_abs.max(d);
            sum_abs += d;
        }
        worst = worst.max(max_abs);
        println!(
            "  {name:18} {:>10} values, {differ:>10} differ, max |diff| {max_abs:.3e}, mean |diff| {:.3e}",
            x.len(),
            sum_abs / x.len().max(1) as f64
        );
    }
    worst
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args
        .first()
        .ok_or("usage: fit_pairs FORCING_DIR [options]")?;
    let meta = std::fs::read_to_string(format!("{dir}/forcing.json")).map_err(|e| e.to_string())?;
    let field = |key: &str| -> Option<String> {
        let at = meta.find(&format!("\"{key}\""))?;
        let rest = &meta[at + key.len() + 2..];
        let rest = rest[rest.find(':')? + 1..].trim_start();
        let end = rest.find([',', '\n', '}'])?;
        Some(rest[..end].trim().trim_matches('"').to_string())
    };
    let all_units: usize = field("units")
        .ok_or("units")?
        .parse()
        .map_err(|_| "units")?;
    let first = std::fs::read_to_string(format!("{dir}/dates.txt")).map_err(|e| e.to_string())?;
    let first_day = parse_date(first.lines().next().ok_or("dates.txt")?)?;
    let bytes = std::fs::read(format!("{dir}/forcing.bin")).map_err(|e| e.to_string())?;
    let stride: usize = arg(&args, "--stride", 1);
    let max_units: usize = arg(&args, "--units", usize::MAX);
    let keep: Vec<usize> = (0..all_units).step_by(stride).take(max_units).collect();
    let u = keep.len();
    let days = bytes.len() / 4 / (all_units * VARS);
    let mut values = Vec::with_capacity(days * u * VARS);
    for d in 0..days {
        for &k in &keep {
            for v in 0..VARS {
                let o = ((d * all_units + k) * VARS + v) * 4;
                values.push(f32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()));
            }
        }
    }
    drop(bytes);
    let train_from = field("gridded_from")
        .and_then(|s| parse_date(&s).ok())
        .unwrap_or(first_day);
    let opt = FitOptions {
        train_from,
        calibrate_years: arg(&args, "--calibrate-years", 120),
        seed: arg(&args, "--seed", 1),
        verbose: args.iter().any(|a| a == "--verbose"),
        ..Default::default()
    };
    let data = TrainingData {
        first_day,
        units: u,
        values: &values,
    };
    println!("{dir}: {u} of {all_units} units (stride {stride}), {days} days");

    let backend: String = arg(&args, "--backend", "cpu".to_string());
    let pairs: Box<dyn PairStatistics> = if backend == "cpu" {
        Box::new(CpuPairs)
    } else {
        let choice: AdapterChoice = backend.parse()?;
        let options = GpuOptions {
            kahan: !args.iter().any(|a| a == "--plain"),
            tetrachoric_on_gpu: !args.iter().any(|a| a == "--tetrachoric-cpu"),
        };
        Box::new(GpuPairs::new(&choice, options)?)
    };
    println!("pair statistics: {}", pairs.describe());

    let run = |label: &str| -> Result<WeatherParams, String> {
        let mut timings = Vec::new();
        let t = Instant::now();
        let p = harness::fit(&data, &opt, pairs.as_ref(), &mut timings)?;
        println!("{label}: {:.2} s", t.elapsed().as_secs_f64());
        // Each entry holds the time since the previous message, i.e. of the stage before it.
        for (k, (_, dt)) in timings.iter().enumerate() {
            let name = if k == 0 {
                "trend and seasonal cycle"
            } else {
                timings[k - 1].0.as_str()
            };
            println!("  stage {name:40} {dt:9.3} s");
        }
        Ok(p)
    };
    let p = run("fit with these pair statistics")?;
    if let Some(path) = args
        .iter()
        .position(|a| a == "--save")
        .and_then(|i| args.get(i + 1))
    {
        save(&p, path)?;
    }
    if let Some(path) = args
        .iter()
        .position(|a| a == "--compare-with")
        .and_then(|i| args.get(i + 1))
    {
        let worst = compare_file(&p, path)?;
        println!("{path} vs this: largest difference {worst:e}");
    }
    if args.iter().any(|a| a == "--repeat") {
        let q = run("repeat")?;
        let worst = compare(&p, &q);
        println!("repeat: largest difference {worst:e} (0 = bit-identical)");
    }
    if args.iter().any(|a| a == "--reference") {
        let t = Instant::now();
        let r = upstream_sim::weather::fit::fit(&data, &opt)?;
        println!(
            "reference fit (unchanged code): {:.2} s",
            t.elapsed().as_secs_f64()
        );
        let worst = compare(&r, &p);
        println!("reference vs this: largest difference {worst:e}");
    }
    Ok(())
}
