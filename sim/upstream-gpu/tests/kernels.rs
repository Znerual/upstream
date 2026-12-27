//! The GPU kernels against the CPU implementation (`upstream_sim::weather::pairs`), and a whole
//! fit with the GPU pair stages against the CPU fit within the tolerance of `compare`. Every test
//! runs on each hardware adapter that is present (NVIDIA, AMD, Intel) and passes without running
//! anything when there is none, so the suite also passes on machines and CI runners without a GPU.

use upstream_gpu::compare::{compare_params, report};
use upstream_gpu::{AdapterChoice, GpuOptions, GpuPairs};
use upstream_sim::calibrate::Rng;
use upstream_sim::weather::calendar::days_from_civil;
use upstream_sim::weather::fit::{FitOptions, TrainingData, fit, fit_with};
use upstream_sim::weather::numeric::{gauss_legendre, norm_inv};
use upstream_sim::weather::pairs::{self, CpuPairs, PairStatistics};
use upstream_sim::weather::params::VARS;

fn gpus(options: GpuOptions) -> Vec<GpuPairs> {
    [
        AdapterChoice::Nvidia,
        AdapterChoice::Amd,
        AdapterChoice::Intel,
    ]
    .iter()
    .filter_map(|c| GpuPairs::new(c, options).ok())
    .collect()
}

/// `units x days` correlated normal scores (one common factor), one row per unit as in the fit.
fn scores(units: usize, days: usize, seed: u64) -> Vec<f64> {
    let mut rng = Rng::new(seed);
    let load: Vec<f64> = (0..units)
        .map(|i| 0.3 + 0.6 * (i as f64 / units as f64))
        .collect();
    let common: Vec<f64> = (0..days).map(|_| rng.normal()).collect();
    let mut x = vec![0.0; units * days];
    for i in 0..units {
        for d in 0..days {
            x[i * days + d] = load[i] * common[d] + (1.0 - load[i] * load[i]).sqrt() * rng.normal();
        }
    }
    x
}

#[test]
fn joint_counts_are_exact() {
    // Sizes that are not multiples of the 64 x 64 blocks or of the 64-day words.
    let (units, days) = (203, 2_581);
    let x = scores(units, days, 1);
    let bits = pairs::pack_flags(units, days, |u, d| x[u * days + d] < 0.4);
    let cpu = CpuPairs.joint_counts(&bits, units, pairs::words(days));
    for g in gpus(GpuOptions::default()) {
        assert_eq!(
            g.joint_counts(&bits, units, pairs::words(days)),
            cpu,
            "{}",
            g.describe()
        );
    }
}

#[test]
fn cross_products_match_the_cpu_and_are_deterministic() {
    let (n, len) = (203, 2_581);
    let x = scores(n, len, 2);
    let mut cpu = vec![0.0; n * n];
    CpuPairs.cross_products(&x, n, len, &mut cpu);
    for g in gpus(GpuOptions::default()) {
        let (mut a, mut b) = (vec![0.0; n * n], vec![0.0; n * n]);
        g.cross_products(&x, n, len, &mut a);
        g.cross_products(&x, n, len, &mut b);
        assert_eq!(a, b, "{} not deterministic", g.describe());
        // Relative to the scale of the sums (the number of days): inputs rounded to f32.
        let worst = a
            .iter()
            .zip(&cpu)
            .map(|(p, q)| (p - q).abs() / len as f64)
            .fold(0.0, f64::max);
        assert!(worst < 1e-6, "{}: {worst:e}", g.describe());
    }
}

#[test]
fn masked_correlation_matches_the_cpu() {
    let (units, days) = (130, 1_300);
    let x = scores(units, days, 3);
    let v: Vec<f32> = x
        .iter()
        .enumerate()
        .map(|(k, &v)| {
            if (k * 7919) % 5 == 0 {
                f32::NAN
            } else {
                v as f32
            }
        })
        .collect();
    // A unit with almost no values: its pairs fall below the minimum count (NaN).
    let mut v = v;
    for d in 20..days {
        v[7 * days + d] = f32::NAN;
    }
    let cpu = CpuPairs.masked_correlation(&v, units, days, 30);
    for g in gpus(GpuOptions::default()) {
        let r = g.masked_correlation(&v, units, days, 30);
        let mut worst = 0.0f64;
        for (a, b) in r.iter().zip(&cpu) {
            assert_eq!(a.is_nan(), b.is_nan(), "{}", g.describe());
            if !a.is_nan() {
                worst = worst.max((a - b).abs());
            }
        }
        assert!(worst < 2e-6, "{}: {worst:e}", g.describe());
    }
}

#[test]
fn tetrachoric_on_the_gpu_is_close_and_on_the_cpu_exact() {
    let (units, days) = (150, 2_581);
    let x = scores(units, days, 4);
    let bits = pairs::pack_flags(units, days, |u, d| x[u * days + d] < 0.3);
    let joint = pairs::joint_counts(&bits, units, pairs::words(days));
    let p_both: Vec<f64> = joint.iter().map(|&c| f64::from(c) / days as f64).collect();
    let t: Vec<f64> = (0..units)
        .map(|i| norm_inv(p_both[i * units + i]))
        .collect();
    let rule = gauss_legendre(24);
    let cpu = CpuPairs.tetrachoric_matrix(&t, &p_both, units, &rule);
    for g in gpus(GpuOptions::default()) {
        let r = g.tetrachoric_matrix(&t, &p_both, units, &rule);
        assert_eq!(r, g.tetrachoric_matrix(&t, &p_both, units, &rule));
        let worst = r
            .iter()
            .zip(&cpu)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(worst < 2e-6, "{}: {worst:e}", g.describe());
    }
    let exact = GpuOptions {
        tetrachoric_on_gpu: false,
        ..Default::default()
    };
    for g in gpus(exact) {
        assert_eq!(g.tetrachoric_matrix(&t, &p_both, units, &rule), cpu);
    }
}

/// Synthetic region: `units` units, `years` years from 2000, six variables with a seasonal cycle,
/// a common weather signal and local noise.
fn region(units: usize, years: i64, seed: u64) -> (i64, Vec<f32>) {
    let first = days_from_civil(2000, 1, 1);
    let days = (days_from_civil(2000 + years, 1, 1) - first) as usize;
    let mut rng = Rng::new(seed);
    let mut v = vec![0.0f32; days * units * VARS];
    let mut common = [0.0f64; VARS];
    for d in 0..days {
        let season = (std::f64::consts::TAU * d as f64 / 365.25).cos();
        for c in common.iter_mut() {
            *c = 0.7 * *c + rng.normal();
        }
        for u in 0..units {
            let local: [f64; VARS] = std::array::from_fn(|k| common[k] + 0.8 * rng.normal());
            let base = (d * units + u) * VARS;
            let wet = local[0] + 0.3 * season > 0.4;
            v[base] = if wet {
                (2.0 * local[0].abs() + 0.2) as f32
            } else {
                0.0
            };
            v[base + 1] = (2.0 - 8.0 * season + 2.0 * local[1]) as f32;
            v[base + 2] = (v[base + 1] as f64 + 8.0 + local[2].abs()) as f32;
            v[base + 3] = (0.9 - 0.4 * season + 0.1 * local[3]).max(0.1) as f32;
            v[base + 4] = (12.0 - 8.0 * season + 2.0 * local[4]).max(0.5) as f32;
            v[base + 5] = (2.0 + 0.5 * local[5]).max(0.1) as f32;
        }
    }
    (first, v)
}

#[test]
#[ignore = "slow tier"]
fn a_fit_with_the_gpu_pair_stages_is_within_the_tolerance_of_the_cpu_fit() {
    let gpus = gpus(GpuOptions::default());
    if gpus.is_empty() {
        return;
    }
    let units = 24;
    let (first_day, values) = region(units, 6, 11);
    let data = TrainingData {
        first_day,
        units,
        values: &values,
    };
    let opt = FitOptions {
        calibrate_years: 20,
        ..Default::default()
    };
    let cpu = fit(&data, &opt).unwrap();
    for g in &gpus {
        let a = fit_with(&data, &opt, g).unwrap();
        let (text, ok) = report(&compare_params(&cpu, &a).unwrap(), false);
        assert!(ok, "{}:\n{text}", g.describe());
        let b = fit_with(&data, &opt, g).unwrap();
        assert_eq!(a.digest(), b.digest(), "{} not deterministic", g.describe());
    }
}
