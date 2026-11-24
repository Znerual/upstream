//! Times the pair statistics of one month window of a forcing package on the CPU (reference,
//! one thread; rayon) and on GPU adapters, and reports the difference to the CPU f64 result.
//!
//! `cargo run --release -p upstream-gpu --example pair_kernels -- FORCING_DIR [--month M]
//!  [--threads 8] [--adapters nvidia,intel] [--skip-serial]`
//!
//! Inputs as in the fit: dry flags (precipitation < 0.1 mm) and wet-day amount scores of the
//! training years 1961 to the end, window +-20 days around the middle of the month. The scores
//! of the five other variables are simplified (rank scores within the window, minus the basin
//! factor), with the same shape (`days x 5 units`) and distribution as the fit's residuals.

use std::time::Instant;

use rayon::prelude::*;
use upstream_gpu::{AdapterChoice, GpuOptions, GpuPairs};
use upstream_sim::weather::calendar::{month_position, parse_date};
use upstream_sim::weather::numeric::{empirical_level, norm_inv};
use upstream_sim::weather::pairs::{CpuPairs, PairStatistics};
use upstream_sim::weather::params::{OTHER, VARS};

fn arg<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn secs(t: Instant) -> f64 {
    t.elapsed().as_secs_f64()
}

/// Largest difference of the correlations `c_ij / sqrt(c_ii c_jj)` of two cross-product matrices.
fn corr_diff(a: &[f64], b: &[f64], n: usize) -> f64 {
    (0..n)
        .into_par_iter()
        .map(|i| {
            let mut w = 0.0f64;
            for j in 0..n {
                let ca = a[i * n + j] / (a[i * n + i] * a[j * n + j]).sqrt();
                let cb = b[i * n + j] / (b[i * n + i] * b[j * n + j]).sqrt();
                w = w.max((ca - cb).abs());
            }
            w
        })
        .reduce(|| 0.0, f64::max)
}

fn max_diff(a: &[f64], b: &[f64]) -> f64 {
    a.par_iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .reduce(|| 0.0, f64::max)
}

/// Same arithmetic as `CpuPairs::cross_products` (each sum in day order, f64), rows in parallel,
/// four columns at a time for instruction-level parallelism: bit-identical to the reference.
fn cross_rayon_tiled(x: &[f64], days: usize, s: usize) -> Vec<f64> {
    let cols: Vec<Vec<f64>> = (0..s)
        .into_par_iter()
        .map(|i| (0..days).map(|d| x[d * s + i]).collect())
        .collect();
    let mut out = vec![0.0; s * s];
    out.par_chunks_mut(s).enumerate().for_each(|(i, row)| {
        let a = &cols[i];
        let mut j = i;
        while j + 4 <= s {
            let (b0, b1, b2, b3) = (&cols[j], &cols[j + 1], &cols[j + 2], &cols[j + 3]);
            let mut acc = [0.0f64; 4];
            for d in 0..days {
                let v = a[d];
                acc[0] += v * b0[d];
                acc[1] += v * b1[d];
                acc[2] += v * b2[d];
                acc[3] += v * b3[d];
            }
            row[j..j + 4].copy_from_slice(&acc);
            j += 4;
        }
        while j < s {
            row[j] = a.iter().zip(&cols[j]).map(|(p, q)| p * q).sum();
            j += 1;
        }
    });
    for i in 0..s {
        for j in 0..i {
            out[i * s + j] = out[j * s + i];
        }
    }
    out
}

/// The reference loops of `CpuPairs`, rows in parallel (bit-identical).
fn cross_rayon_plain(x: &[f64], days: usize, s: usize) -> Vec<f64> {
    let cols: Vec<Vec<f64>> = (0..s)
        .into_par_iter()
        .map(|i| (0..days).map(|d| x[d * s + i]).collect())
        .collect();
    let mut out = vec![0.0; s * s];
    out.par_chunks_mut(s).enumerate().for_each(|(i, row)| {
        for j in i..s {
            row[j] = cols[i].iter().zip(&cols[j]).map(|(p, q)| p * q).sum();
        }
    });
    for i in 0..s {
        for j in 0..i {
            out[i * s + j] = out[j * s + i];
        }
    }
    out
}

fn tetra_rayon(t: &[f64], joint: &[u32], days: usize) -> Vec<f64> {
    let s = t.len();
    let rule = upstream_sim::weather::numeric::gauss_legendre(24);
    let mut r = vec![0.0; s * s];
    r.par_chunks_mut(s).enumerate().for_each(|(i, row)| {
        row[i] = 1.0;
        for j in i + 1..s {
            row[j] = upstream_sim::weather::numeric::tetrachoric(
                t[i],
                t[j],
                f64::from(joint[i * s + j]) / days as f64,
                &rule,
            );
        }
    });
    for i in 0..s {
        for j in 0..i {
            r[i * s + j] = r[j * s + i];
        }
    }
    r
}

fn counts_rayon(flags: &[bool], days: usize, s: usize) -> Vec<u32> {
    // Bit-packed rows per series and popcount; exact.
    let words = days.div_ceil(64);
    let bits: Vec<Vec<u64>> = (0..s)
        .into_par_iter()
        .map(|i| {
            let mut b = vec![0u64; words];
            for d in 0..days {
                if flags[d * s + i] {
                    b[d / 64] |= 1 << (d % 64);
                }
            }
            b
        })
        .collect();
    let mut out = vec![0u32; s * s];
    out.par_chunks_mut(s).enumerate().for_each(|(i, row)| {
        for j in 0..s {
            row[j] = bits[i]
                .iter()
                .zip(&bits[j])
                .map(|(a, b)| (a & b).count_ones())
                .sum();
        }
    });
    out
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.first().ok_or("usage: pair_kernels FORCING_DIR")?;
    let month: usize = arg(&args, "--month", 0);
    let threads: usize = arg(&args, "--threads", 8);
    let serial = !args.iter().any(|a| a == "--skip-serial");
    let adapters: String = arg(&args, "--adapters", "nvidia,intel".to_string());
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global()
        .map_err(|e| e.to_string())?;

    let meta = std::fs::read_to_string(format!("{dir}/forcing.json")).map_err(|e| e.to_string())?;
    let units: usize = meta
        .split("\"units\":")
        .nth(1)
        .and_then(|r| r.split([',', '\n']).next())
        .and_then(|v| v.trim().parse().ok())
        .ok_or("units")?;
    let dates = std::fs::read_to_string(format!("{dir}/dates.txt")).map_err(|e| e.to_string())?;
    let first_day = parse_date(dates.lines().next().ok_or("dates")?)?;
    let t_load = Instant::now();
    let bytes = std::fs::read(format!("{dir}/forcing.bin")).map_err(|e| e.to_string())?;
    let values: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    drop(bytes);
    let nd = values.len() / (units * VARS);
    println!(
        "read {} MB in {:.2} s",
        values.len() * 4 / 1_000_000,
        secs(t_load)
    );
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
    let u = units;
    let x = |d: usize, unit: usize, v: usize| values[(d * u + unit) * VARS + v];
    println!("{u} units, month {month}: window of {w} days");

    // Precipitation inputs.
    let flags: Vec<bool> = days
        .iter()
        .flat_map(|&d| (0..u).map(move |i| f64::from(x(d, i, 0)) < 0.1))
        .collect();
    let mut t = vec![0.0; u];
    let mut scores = vec![f32::NAN; w * u];
    for i in 0..u {
        let mut wet: Vec<f32> = days
            .iter()
            .map(|&d| x(d, i, 0))
            .filter(|&v| f64::from(v) >= 0.1)
            .collect();
        let dry = (1.0 - wet.len() as f64 / w as f64).clamp(0.005, 0.995);
        t[i] = norm_inv(dry);
        while wet.len() < 20 {
            wet.push(0.1);
        }
        wet.sort_by(f32::total_cmp);
        for (k, &d) in days.iter().enumerate() {
            let v = x(d, i, 0);
            if f64::from(v) >= 0.1 {
                scores[k * u + i] = norm_inv(empirical_level(&wet, v)) as f32;
            }
        }
    }
    // Residual scores of the five other variables: `w x 5u`.
    let n = OTHER * u;
    let mut resid = vec![0.0f64; w * n];
    for k in 0..OTHER {
        let mut cols: Vec<Vec<f64>> = (0..u)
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
        for (i, col) in cols.iter_mut().enumerate() {
            let beta = col
                .iter()
                .zip(&factor)
                .map(|(a, f)| a * f / fs)
                .sum::<f64>()
                / w as f64;
            let beta = beta.clamp(-0.9995, 0.9995);
            let s = (1.0 - beta * beta).sqrt();
            for d in 0..w {
                resid[d * n + k * u + i] = (col[d] - beta * factor[d] / fs) / s;
            }
        }
    }
    println!("inputs ready ({:.1} s since start)", secs(t_load));

    let mut gpus: Vec<GpuPairs> = Vec::new();
    for name in adapters.split(',').filter(|s| !s.is_empty()) {
        let choice: AdapterChoice = name.parse()?;
        let t0 = Instant::now();
        match GpuPairs::new(&choice, GpuOptions::default()) {
            Ok(g) => {
                println!(
                    "{}: device and pipelines in {:.2} s",
                    g.adapter_name(),
                    secs(t0)
                );
                gpus.push(g);
            }
            Err(e) => println!("{name}: {e}"),
        }
    }

    println!("\n| stage | implementation | wall time s | max difference to CPU f64 |");
    println!("|---|---|---:|---:|");
    // Joint dry counts.
    let t0 = Instant::now();
    let joint = CpuPairs.joint_counts(&flags, w, u)?;
    println!(
        "| dry co-occurrence {u}x{u} | CPU 1 thread | {:.3} | reference |",
        secs(t0)
    );
    let t0 = Instant::now();
    let c = counts_rayon(&flags, w, u);
    println!(
        "| dry co-occurrence | CPU rayon {threads}, bit-packed popcount | {:.3} | {} |",
        secs(t0),
        if c == joint { "exact" } else { "DIFFERS" }
    );
    for g in &gpus {
        let t0 = Instant::now();
        let c = g.joint_counts(&flags, w, u)?;
        println!(
            "| dry co-occurrence | GPU {} | {:.3} | {} |",
            g.adapter_name(),
            secs(t0),
            if c == joint { "exact" } else { "DIFFERS" }
        );
    }
    // Tetrachoric.
    let t0 = Instant::now();
    let tr = tetra_rayon(&t, &joint, w);
    let rayon_s = secs(t0);
    if serial {
        let t0 = Instant::now();
        let r = CpuPairs.tetrachoric_matrix(&t, &joint, w)?;
        println!(
            "| tetrachoric {} pairs | CPU 1 thread | {:.3} | reference |",
            u * (u - 1) / 2,
            secs(t0)
        );
        assert_eq!(r, tr);
    }
    println!("| tetrachoric | CPU rayon {threads} | {rayon_s:.3} | 0 (bit-identical) |");
    for g in &gpus {
        let t0 = Instant::now();
        let r = g.tetrachoric_matrix(&t, &joint, w)?;
        println!(
            "| tetrachoric | GPU {} f32 | {:.3} | {:.2e} |",
            g.adapter_name(),
            secs(t0),
            max_diff(&r, &tr)
        );
        // Where the f32 root finding loses accuracy: largest difference per band of |rho|.
        let bands = [0.0, 0.5, 0.8, 0.9, 0.95, 0.98, 0.99, 0.995, 1.0];
        let mut worst = vec![(0.0f64, 0usize); bands.len() - 1];
        for (a, b) in r.iter().zip(&tr) {
            let k = bands
                .iter()
                .rposition(|&e| b.abs() >= e)
                .unwrap_or(0)
                .min(bands.len() - 2);
            worst[k].0 = worst[k].0.max((a - b).abs());
            worst[k].1 += 1;
        }
        for k in 0..bands.len() - 1 {
            println!(
                "    |rho| {:.3}-{:.3}: {:>8} entries, max difference {:.2e}",
                bands[k],
                bands[k + 1],
                worst[k].1,
                worst[k].0
            );
        }
    }
    // Amount moments.
    let reference = if serial {
        let t0 = Instant::now();
        let m = CpuPairs.masked_moments(&scores, w, u)?;
        println!(
            "| amount moments {u}x{u} | CPU 1 thread | {:.3} | reference |",
            secs(t0)
        );
        Some(m)
    } else {
        None
    };
    for g in &gpus {
        let t0 = Instant::now();
        let m = g.masked_moments(&scores, w, u)?;
        let el = secs(t0);
        let diff = reference.as_ref().map_or(f64::NAN, |r| {
            // Correlation as in the fit: sab / sqrt(saa sbb).
            let mut worst = 0.0f64;
            for i in 0..u {
                for j in i + 1..u {
                    let c = |mm: &upstream_sim::weather::pairs::MaskedMoments| {
                        mm.cross[i * u + j] / (mm.square[i * u + j] * mm.square[j * u + i]).sqrt()
                    };
                    worst = worst.max((c(&m) - c(r)).abs());
                }
            }
            assert_eq!(m.count, r.count);
            worst
        });
        println!(
            "| amount moments | GPU {} | {el:.3} | {diff:.2e} (correlation) |",
            g.adapter_name()
        );
    }
    // Residual cross products.
    let t0 = Instant::now();
    let tiled = cross_rayon_tiled(&resid, w, n);
    println!(
        "| residual cross products {n}x{n} | CPU rayon {threads}, 4 columns per pass | {:.3} | 0 (bit-identical) |",
        secs(t0)
    );
    let t0 = Instant::now();
    let plain = cross_rayon_plain(&resid, w, n);
    println!(
        "| residual cross products | CPU rayon {threads}, reference loop | {:.3} | {} |",
        secs(t0),
        if plain == tiled {
            "0 (bit-identical)"
        } else {
            "DIFFERS"
        }
    );
    drop(plain);
    if serial {
        let t0 = Instant::now();
        let r = CpuPairs.cross_products(&resid, w, n)?;
        println!(
            "| residual cross products | CPU 1 thread | {:.3} | reference |",
            secs(t0)
        );
        assert_eq!(r, tiled);
    }
    for g in gpus.iter_mut() {
        for kahan in [true, false] {
            g.options.kahan = kahan;
            let t0 = Instant::now();
            let c = g.cross_products(&resid, w, n)?;
            let el = secs(t0);
            let t1 = Instant::now();
            let again = g.cross_products(&resid, w, n)?;
            let el2 = secs(t1);
            println!(
                "| residual cross products | GPU {} f32{} | {el:.3} (repeat {el2:.3}) | {:.2e} (correlation), {} |",
                g.adapter_name(),
                if kahan { " Kahan" } else { " plain" },
                corr_diff(&c, &tiled, n),
                if again == c {
                    "deterministic"
                } else {
                    "NOT deterministic"
                }
            );
        }
        g.options.kahan = true;
    }
    Ok(())
}
