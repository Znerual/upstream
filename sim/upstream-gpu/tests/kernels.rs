//! The GPU kernels against the CPU reference. Every test runs on each hardware adapter that is
//! present (NVIDIA, AMD, Intel) and passes without running anything when there is none, so the
//! suite also passes on machines and CI runners without a GPU.

use upstream_gpu::{AdapterChoice, GpuOptions, GpuPairs};
use upstream_sim::calibrate::Rng;
use upstream_sim::weather::pairs::{CpuPairs, PairStatistics};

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

/// `days x series` correlated normal scores (one common factor), as the fit's scores.
fn scores(days: usize, series: usize, seed: u64) -> Vec<f64> {
    let mut rng = Rng::new(seed);
    let load: Vec<f64> = (0..series)
        .map(|i| 0.3 + 0.6 * (i as f64 / series as f64))
        .collect();
    let mut x = vec![0.0; days * series];
    for d in 0..days {
        let common = rng.normal();
        for i in 0..series {
            x[d * series + i] = load[i] * common + (1.0 - load[i] * load[i]).sqrt() * rng.normal();
        }
    }
    x
}

fn max_rel(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs() / x.abs().max(y.abs()).max(1.0))
        .fold(0.0, f64::max)
}

#[test]
fn joint_counts_are_exact() {
    // Sizes that are not multiples of the 64 x 64 blocks or the 32-day words.
    let (days, s) = (2_581, 203);
    let x = scores(days, s, 1);
    let flags: Vec<bool> = x.iter().map(|&v| v < 0.4).collect();
    let cpu = CpuPairs.joint_counts(&flags, days, s).unwrap();
    for g in gpus(GpuOptions::default()) {
        assert_eq!(
            g.joint_counts(&flags, days, s).unwrap(),
            cpu,
            "{}",
            g.describe()
        );
    }
}

#[test]
fn cross_products_match_the_cpu_to_single_precision_and_are_deterministic() {
    let (days, s) = (2_581, 203);
    let x = scores(days, s, 2);
    let cpu = CpuPairs.cross_products(&x, days, s).unwrap();
    for g in gpus(GpuOptions::default()) {
        let a = g.cross_products(&x, days, s).unwrap();
        let b = g.cross_products(&x, days, s).unwrap();
        assert_eq!(a, b, "{} not deterministic", g.describe());
        // Relative to the scale of the sums (days): the inputs are rounded to f32 (6e-8).
        let err = max_rel(&a, &cpu) / 1.0;
        let scale = days as f64;
        let worst = a
            .iter()
            .zip(&cpu)
            .map(|(p, q)| (p - q).abs() / scale)
            .fold(0.0, f64::max);
        assert!(worst < 1e-6, "{}: {worst:e} ({err:e})", g.describe());
    }
}

#[test]
fn masked_moments_match_the_cpu() {
    let (days, s) = (1_300, 130);
    let x = scores(days, s, 3);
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
    let cpu = CpuPairs.masked_moments(&v, days, s).unwrap();
    for g in gpus(GpuOptions::default()) {
        let m = g.masked_moments(&v, days, s).unwrap();
        assert_eq!(m.count, cpu.count, "{}", g.describe());
        for (a, b) in [(&m.cross, &cpu.cross), (&m.square, &cpu.square)] {
            let worst = a
                .iter()
                .zip(b)
                .map(|(p, q)| (p - q).abs() / days as f64)
                .fold(0.0, f64::max);
            assert!(worst < 1e-6, "{}: {worst:e}", g.describe());
        }
    }
}

#[test]
fn tetrachoric_on_the_gpu_is_close_and_on_the_cpu_exact() {
    let (days, s) = (2_581, 150);
    let x = scores(days, s, 4);
    let flags: Vec<bool> = x.iter().map(|&v| v < 0.3).collect();
    let joint = CpuPairs.joint_counts(&flags, days, s).unwrap();
    let t: Vec<f64> = (0..s)
        .map(|i| {
            let p = f64::from(joint[i * s + i]) / days as f64;
            upstream_sim::weather::numeric::norm_inv(p)
        })
        .collect();
    let cpu = CpuPairs.tetrachoric_matrix(&t, &joint, days).unwrap();
    for g in gpus(GpuOptions::default()) {
        let r = g.tetrachoric_matrix(&t, &joint, days).unwrap();
        assert_eq!(r, g.tetrachoric_matrix(&t, &joint, days).unwrap());
        let worst = r
            .iter()
            .zip(&cpu)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(worst < 2e-5, "{}: {worst:e}", g.describe());
    }
    let exact = GpuOptions {
        tetrachoric_on_gpu: false,
        ..Default::default()
    };
    for g in gpus(exact) {
        assert_eq!(g.tetrachoric_matrix(&t, &joint, days).unwrap(), cpu);
    }
}
