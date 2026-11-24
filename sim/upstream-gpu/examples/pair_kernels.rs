//! Times the pair statistics of one month window of a forcing package on the CPU
//! (`upstream_sim::weather::pairs`, rayon) and on GPU adapters, and reports the largest difference
//! to the CPU result (`docs/research/gpu-compute.md`, section 4).
//!
//! `cargo run --release -p upstream-gpu --example pair_kernels -- FORCING_DIR [--month M]
//!  [--threads 8] [--adapters nvidia,intel]`
//!
//! Inputs as in the fit: dry flags (precipitation < 0.1 mm) and wet-day amount scores of the
//! years 1961 to the end, window +-20 days around the middle of the month. The scores of the five
//! other variables are simplified (rank scores within the window, minus the basin factor), with
//! the same shape (`5 units x days`) and distribution as the fit's residuals.

use std::time::Instant;

use rayon::prelude::*;
use upstream_gpu::{AdapterChoice, GpuOptions, GpuPairs};
use upstream_sim::weather::calendar::{month_position, parse_date};
use upstream_sim::weather::numeric::{empirical_level, gauss_legendre, norm_inv};
use upstream_sim::weather::pairs::{self, CpuPairs, PairStatistics};
use upstream_sim::weather::params::{OTHER, VARS};

/// Joint counts, tetrachoric matrix, amount correlation and cross products of one implementation.
type Results = (Vec<u32>, Vec<f64>, Vec<f64>, Vec<f64>);

fn arg<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn timed<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let t = Instant::now();
    let r = f();
    (r, t.elapsed().as_secs_f64())
}

fn max_diff(a: &[f64], b: &[f64]) -> f64 {
    a.par_iter()
        .zip(b)
        .filter(|(x, y)| !(x.is_nan() && y.is_nan()))
        .map(|(x, y)| (x - y).abs())
        .reduce(|| 0.0, f64::max)
}

/// Largest difference of the correlations `c_ij / sqrt(c_ii c_jj)` of two cross-product matrices.
fn corr_diff(a: &[f64], b: &[f64], n: usize) -> f64 {
    (0..n)
        .into_par_iter()
        .map(|i| {
            (0..n)
                .map(|j| {
                    let ca = a[i * n + j] / (a[i * n + i] * a[j * n + j]).sqrt();
                    let cb = b[i * n + j] / (b[i * n + i] * b[j * n + j]).sqrt();
                    (ca - cb).abs()
                })
                .fold(0.0, f64::max)
        })
        .reduce(|| 0.0, f64::max)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.first().ok_or("usage: pair_kernels FORCING_DIR")?;
    let month: usize = arg(&args, "--month", 0);
    let threads: usize = arg(&args, "--threads", 8);
    let adapters: String = arg(&args, "--adapters", "nvidia,intel".to_string());
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global()
        .map_err(|e| e.to_string())?;

    let meta = std::fs::read_to_string(format!("{dir}/forcing.json")).map_err(|e| e.to_string())?;
    let u: usize = meta
        .split("\"units\":")
        .nth(1)
        .and_then(|r| r.split([',', '\n']).next())
        .and_then(|v| v.trim().parse().ok())
        .ok_or("units")?;
    let dates = std::fs::read_to_string(format!("{dir}/dates.txt")).map_err(|e| e.to_string())?;
    let first_day = parse_date(dates.lines().next().ok_or("dates")?)?;
    let bytes = std::fs::read(format!("{dir}/forcing.bin")).map_err(|e| e.to_string())?;
    let values: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    drop(bytes);
    let nd = values.len() / (u * VARS);
    let from = parse_date("1961-01-01")? - first_day;
    let window = 20.0 / (365.25 / 12.0);
    let days: Vec<usize> = (from.max(0) as usize..nd)
        .filter(|&d| {
            let p = month_position(first_day + d as i64);
            let dd = (p - (month as f64 + 0.5)).abs();
            dd.min(12.0 - dd) <= window
        })
        .collect();
    let w = days.len();
    let x = |d: usize, unit: usize, v: usize| values[(d * u + unit) * VARS + v];
    println!("{u} units, month {month}: window of {w} days, CPU with {threads} threads");

    // Precipitation inputs, one row per unit.
    let dry = pairs::pack_flags(u, w, |i, k| f64::from(x(days[k], i, 0)) < 0.1);
    let mut t = vec![0.0; u];
    let mut scores = vec![f32::NAN; u * w];
    for i in 0..u {
        let mut wet: Vec<f32> = days
            .iter()
            .map(|&d| x(d, i, 0))
            .filter(|&v| f64::from(v) >= 0.1)
            .collect();
        t[i] = norm_inv((1.0 - wet.len() as f64 / w as f64).clamp(0.005, 0.995));
        while wet.len() < 20 {
            wet.push(0.1);
        }
        wet.sort_by(f32::total_cmp);
        for (k, &d) in days.iter().enumerate() {
            let v = x(d, i, 0);
            if f64::from(v) >= 0.1 {
                scores[i * w + k] = norm_inv(empirical_level(&wet, v)) as f32;
            }
        }
    }
    // Residual scores of the five other variables, `5u x days`.
    let n = OTHER * u;
    let mut resid = vec![0.0f64; n * w];
    for k in 0..OTHER {
        let cols: Vec<Vec<f64>> = (0..u)
            .into_par_iter()
            .map(|i| {
                let col: Vec<f32> = days.iter().map(|&d| x(d, i, k + 1)).collect();
                let mut sorted = col.clone();
                sorted.sort_by(f32::total_cmp);
                col.iter()
                    .map(|&v| norm_inv(empirical_level(&sorted, v)))
                    .collect()
            })
            .collect();
        let factor: Vec<f64> = (0..w)
            .map(|d| cols.iter().map(|c| c[d]).sum::<f64>() / u as f64)
            .collect();
        let fs = (factor.iter().map(|f| f * f).sum::<f64>() / w as f64).sqrt();
        for (i, col) in cols.iter().enumerate() {
            let beta = (col
                .iter()
                .zip(&factor)
                .map(|(a, f)| a * f / fs)
                .sum::<f64>()
                / w as f64)
                .clamp(-0.9995, 0.9995);
            let s = (1.0 - beta * beta).sqrt();
            for d in 0..w {
                resid[(k * u + i) * w + d] = (col[d] - beta * factor[d] / fs) / s;
            }
        }
    }

    let mut impls: Vec<(String, Box<dyn PairStatistics>)> =
        vec![(format!("CPU rayon {threads}"), Box::new(CpuPairs))];
    for name in adapters.split(',').filter(|s| !s.is_empty()) {
        let (g, s) =
            timed(|| GpuPairs::new(&name.parse::<AdapterChoice>()?, GpuOptions::default()));
        match g {
            Ok(g) => {
                println!("{}: device and pipelines in {s:.2} s", g.adapter_name());
                impls.push((format!("GPU {}", g.adapter_name()), Box::new(g)));
            }
            Err(e) => println!("{name}: {e}"),
        }
    }
    let rule = gauss_legendre(24);
    println!(
        "\n| stage | implementation | wall time s | max difference to CPU |\n|---|---|---:|---:|"
    );
    let mut reference: Option<Results> = None;
    for (label, imp) in &impls {
        let (counts, s1) = timed(|| imp.joint_counts(&dry, u, pairs::words(w)));
        let p_both: Vec<f64> = counts.iter().map(|&c| f64::from(c) / w as f64).collect();
        let (tetra, s2) = timed(|| imp.tetrachoric_matrix(&t, &p_both, u, &rule));
        let (amount, s3) = timed(|| imp.masked_correlation(&scores, u, w, 30));
        let mut cross = vec![0.0; n * n];
        let ((), s4) = timed(|| imp.cross_products(&resid, n, w, &mut cross));
        let d = |k: usize| match &reference {
            None => "reference".to_string(),
            Some(r) => match k {
                0 => {
                    if r.0 == counts {
                        "exact".into()
                    } else {
                        "DIFFERS".into()
                    }
                }
                1 => format!("{:.2e}", max_diff(&r.1, &tetra)),
                2 => format!("{:.2e}", max_diff(&r.2, &amount)),
                _ => format!("{:.2e} (correlation)", corr_diff(&r.3, &cross, n)),
            },
        };
        println!(
            "| dry co-occurrence {u} x {u} | {label} | {s1:.3} | {} |",
            d(0)
        );
        println!("| tetrachoric | {label} | {s2:.3} | {} |", d(1));
        println!("| amount correlation | {label} | {s3:.3} | {} |", d(2));
        println!(
            "| residual cross products {n} x {n} | {label} | {s4:.3} | {} |",
            d(3)
        );
        println!("| sum | {label} | {:.3} | |", s1 + s2 + s3 + s4);
        if reference.is_none() {
            reference = Some((counts, tetra, amount, cross));
        }
    }
    Ok(())
}
