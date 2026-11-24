//! Times the dense linear algebra of the fit and the generator on the CPU at several sizes
//! (`docs/research/gpu-compute.md`, section 1): `clip_to_correlation` (cyclic Jacobi),
//! `cholesky_jittered` and one year of `lower_mul`.
//!
//! `cargo run --release -p upstream-gpu --example dense_costs -- [CLIP_SIZES] [CHOLESKY_SIZES]`,
//! sizes comma-separated, for example `608,1216 6080` for the country network.
use std::time::Instant;
use upstream_sim::calibrate::Rng;
use upstream_sim::weather::numeric::{cholesky_jittered, clip_to_correlation, lower_mul};
fn corr(n: usize) -> Vec<f64> {
    let mut rng = Rng::new(1);
    let k = 40;
    let f: Vec<f64> = (0..n * k).map(|_| rng.normal()).collect();
    let mut c = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            c[i * n + j] = (0..k).map(|a| f[i * k + a] * f[j * k + a]).sum::<f64>() / k as f64;
        }
    }
    let d: Vec<f64> = (0..n).map(|i| c[i * n + i].sqrt()).collect();
    for i in 0..n {
        for j in 0..n {
            c[i * n + j] /= d[i] * d[j];
            if i == j {
                c[i * n + j] = 1.0;
            }
        }
    }
    c
}
fn main() {
    for n in std::env::args()
        .nth(1)
        .map(|a| {
            a.split(',')
                .map(|v| v.parse().unwrap())
                .collect::<Vec<usize>>()
        })
        .unwrap_or(vec![76, 152, 304])
    {
        let c = corr(n);
        let t = Instant::now();
        let _ = clip_to_correlation(&c, n, 1e-4);
        println!(
            "clip_to_correlation n={n}: {:.3} s",
            t.elapsed().as_secs_f64()
        );
    }
    for n in std::env::args()
        .nth(2)
        .map(|a| {
            a.split(',')
                .map(|v| v.parse().unwrap())
                .collect::<Vec<usize>>()
        })
        .unwrap_or(vec![760, 1520, 3040])
    {
        let c = corr(n);
        let t = Instant::now();
        let l = cholesky_jittered(&c, n);
        println!("cholesky n={n}: {:.3} s", t.elapsed().as_secs_f64());
        let x = vec![0.5; n];
        let mut y = vec![0.0; n];
        let t = Instant::now();
        for _ in 0..365 {
            lower_mul(&l, n, &x, &mut y);
        }
        println!(
            "lower_mul n={n}: {:.4} s per 365 days",
            t.elapsed().as_secs_f64()
        );
    }
}
