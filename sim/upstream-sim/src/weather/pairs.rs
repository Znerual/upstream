//! Pair statistics of the weather-generator fit: the stages whose cost grows with the square of
//! the number of units (or of units times variables).
//!
//! Every function takes plain arrays (unit by day, row-major) and returns plain per-pair
//! matrices, so that another implementation (for example a GPU kernel) can replace any one of
//! them. Each output entry is computed from its own inputs only, with every sum taken in day
//! order, so the results do not depend on the number of threads and equal those of the plain
//! double loops they replace bit for bit.
//!
//! [`PairStatistics`] puts these stages behind one interface: [`CpuPairs`] runs the functions of
//! this module, and the crate `upstream-gpu` runs them as GPU kernels (f32 with compensated sums;
//! results within about 1e-6 of these, see `docs/research/gpu-compute.md`).

use rayon::prelude::*;

use super::numeric::tetrachoric;

/// Packs per-unit day flags into bit sets: `units` rows of `words(days)` 64-bit words, bit `t % 64`
/// of word `t / 64` of row `unit` is `flag(unit, t)`.
pub fn pack_flags(
    units: usize,
    days: usize,
    flag: impl Fn(usize, usize) -> bool + Sync,
) -> Vec<u64> {
    let w = words(days);
    let mut bits = vec![0u64; units * w];
    bits.par_chunks_mut(w.max(1))
        .enumerate()
        .for_each(|(unit, row)| {
            for t in 0..days {
                if flag(unit, t) {
                    row[t / 64] |= 1 << (t % 64);
                }
            }
        });
    bits
}

/// Number of 64-bit words of a bit set of `days` flags.
pub fn words(days: usize) -> usize {
    days.div_ceil(64)
}

/// Number of days on which both units of a pair have their flag set (for example both dry), from
/// the bit sets of [`pack_flags`]: `units x units`, symmetric, the diagonal holds each unit's own
/// count.
pub fn joint_counts(bits: &[u64], units: usize, words: usize) -> Vec<u32> {
    let mut out = vec![0u32; units * units];
    out.par_chunks_mut(units.max(1))
        .enumerate()
        .for_each(|(i, row)| {
            let a = &bits[i * words..(i + 1) * words];
            for (j, cell) in row.iter_mut().enumerate() {
                let b = &bits[j * words..(j + 1) * words];
                *cell = a.iter().zip(b).map(|(x, y)| (x & y).count_ones()).sum();
            }
        });
    out
}

/// Latent (tetrachoric) correlation of every pair of units from the joint probability `p_both`
/// (`units x units`) that both latent values are below their thresholds `t` (`units`); the
/// diagonal is one. `rule` is the Gauss-Legendre rule of the bivariate normal probability.
pub fn tetrachoric_matrix(
    t: &[f64],
    p_both: &[f64],
    units: usize,
    rule: &(Vec<f64>, Vec<f64>),
) -> Vec<f64> {
    let mut r = vec![0.0; units * units];
    // Upper triangle by rows in parallel, then mirrored.
    r.par_chunks_mut(units.max(1))
        .enumerate()
        .for_each(|(i, row)| {
            row[i] = 1.0;
            for j in i + 1..units {
                row[j] = tetrachoric(t[i], t[j], p_both[i * units + j], rule);
            }
        });
    mirror_upper(&mut r, units);
    r
}

/// Pearson-type correlation without centring of every pair of units over the days on which both
/// scores are finite: `sum ab / sqrt(sum aa * sum bb)`, clamped to +-0.999. `scores` is
/// `units x days` (NaN where a unit has no score). Pairs with fewer than `min_count` common days
/// get NaN; the diagonal is one.
pub fn masked_correlation(scores: &[f32], units: usize, days: usize, min_count: usize) -> Vec<f64> {
    let mut r = vec![0.0; units * units];
    r.par_chunks_mut(units.max(1))
        .enumerate()
        .for_each(|(i, row)| {
            row[i] = 1.0;
            let a_col = &scores[i * days..(i + 1) * days];
            for j in i + 1..units {
                let b_col = &scores[j * days..(j + 1) * days];
                let (mut sab, mut saa, mut sbb, mut cnt) = (0.0, 0.0, 0.0, 0usize);
                for (&a, &b) in a_col.iter().zip(b_col) {
                    if a.is_finite() && b.is_finite() {
                        let (a, b) = (f64::from(a), f64::from(b));
                        sab += a * b;
                        saa += a * a;
                        sbb += b * b;
                        cnt += 1;
                    }
                }
                row[j] = if cnt >= min_count {
                    (sab / (saa * sbb).sqrt().max(1e-12)).clamp(-0.999, 0.999)
                } else {
                    f64::NAN
                };
            }
        });
    mirror_upper(&mut r, units);
    r
}

/// Cross products of every pair of rows: `out[i][j] = sum_t rows[i][t] rows[j][t]` for `n` rows of
/// length `len` (`out` is `n x n`, symmetric). Each sum runs over `t` in order, as
/// `iter().map(..).sum()` does; tiles of 4 x 4 pairs share the loads of their rows.
pub fn cross_products(rows: &[f64], n: usize, len: usize, out: &mut [f64]) {
    assert_eq!(out.len(), n * n);
    assert_eq!(rows.len(), n * len);
    let start: f64 = std::iter::empty::<f64>().sum();
    const T: usize = 4;
    out.par_chunks_mut(T * n)
        .enumerate()
        .for_each(|(block, out_rows)| {
            let i0 = block * T;
            let ni = out_rows.len() / n;
            let mut j0 = i0;
            while j0 < n {
                let nj = (n - j0).min(T);
                let mut acc = [[start; T]; T];
                if ni == T && nj == T {
                    let r: [&[f64]; T] =
                        std::array::from_fn(|a| &rows[(i0 + a) * len..(i0 + a + 1) * len]);
                    let c: [&[f64]; T] =
                        std::array::from_fn(|b| &rows[(j0 + b) * len..(j0 + b + 1) * len]);
                    for t in 0..len {
                        let x: [f64; T] = std::array::from_fn(|a| r[a][t]);
                        let y: [f64; T] = std::array::from_fn(|b| c[b][t]);
                        for a in 0..T {
                            for b in 0..T {
                                acc[a][b] += x[a] * y[b];
                            }
                        }
                    }
                } else {
                    for a in 0..ni {
                        let ra = &rows[(i0 + a) * len..(i0 + a + 1) * len];
                        for b in 0..nj {
                            let rb = &rows[(j0 + b) * len..(j0 + b + 1) * len];
                            acc[a][b] = ra.iter().zip(rb).map(|(x, y)| x * y).sum();
                        }
                    }
                }
                for a in 0..ni {
                    for b in 0..nj {
                        if j0 + b >= i0 + a {
                            out_rows[a * n + j0 + b] = acc[a][b];
                        }
                    }
                }
                j0 += nj;
            }
        });
    mirror_upper(out, n);
}

/// The pair stages of the fit, with the arguments and results of the functions of this module.
pub trait PairStatistics: Sync {
    /// Short description (implementation and device) for logs.
    fn describe(&self) -> String;
    /// See [`joint_counts`].
    fn joint_counts(&self, bits: &[u64], units: usize, words: usize) -> Vec<u32>;
    /// See [`tetrachoric_matrix`].
    fn tetrachoric_matrix(
        &self,
        t: &[f64],
        p_both: &[f64],
        units: usize,
        rule: &(Vec<f64>, Vec<f64>),
    ) -> Vec<f64>;
    /// See [`masked_correlation`].
    fn masked_correlation(
        &self,
        scores: &[f32],
        units: usize,
        days: usize,
        min_count: usize,
    ) -> Vec<f64>;
    /// See [`cross_products`].
    fn cross_products(&self, rows: &[f64], n: usize, len: usize, out: &mut [f64]);
}

/// The CPU implementation: the functions of this module (rayon, bit-identical for any number of
/// threads). The reference for every other implementation.
#[derive(Clone, Copy, Debug, Default)]
pub struct CpuPairs;

impl PairStatistics for CpuPairs {
    fn describe(&self) -> String {
        format!("CPU (f64, {} threads)", rayon::current_num_threads())
    }

    fn joint_counts(&self, bits: &[u64], units: usize, words: usize) -> Vec<u32> {
        joint_counts(bits, units, words)
    }

    fn tetrachoric_matrix(
        &self,
        t: &[f64],
        p_both: &[f64],
        units: usize,
        rule: &(Vec<f64>, Vec<f64>),
    ) -> Vec<f64> {
        tetrachoric_matrix(t, p_both, units, rule)
    }

    fn masked_correlation(
        &self,
        scores: &[f32],
        units: usize,
        days: usize,
        min_count: usize,
    ) -> Vec<f64> {
        masked_correlation(scores, units, days, min_count)
    }

    fn cross_products(&self, rows: &[f64], n: usize, len: usize, out: &mut [f64]) {
        cross_products(rows, n, len, out);
    }
}

/// Copies the upper triangle of a square `n x n` matrix to the lower one.
fn mirror_upper(m: &mut [f64], n: usize) {
    for i in 1..n {
        let (upper, lower) = m.split_at_mut(i * n);
        for (j, cell) in lower[..i].iter_mut().enumerate() {
            *cell = upper[j * n + i];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calibrate::Rng;
    use crate::weather::numeric::gauss_legendre;

    fn pool(threads: usize) -> rayon::ThreadPool {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
    }

    #[test]
    fn joint_counts_match_a_plain_count() {
        let (units, days) = (9, 200);
        let mut rng = Rng::new(3);
        let flags: Vec<bool> = (0..units * days).map(|_| rng.uniform() < 0.4).collect();
        let bits = pack_flags(units, days, |u, t| flags[u * days + t]);
        let counts = joint_counts(&bits, units, words(days));
        for i in 0..units {
            for j in 0..units {
                let plain = (0..days)
                    .filter(|&t| flags[i * days + t] && flags[j * days + t])
                    .count();
                assert_eq!(counts[i * units + j] as usize, plain);
            }
        }
    }

    #[test]
    fn pair_matrices_do_not_depend_on_the_thread_count() {
        let (units, days) = (23, 300);
        let mut rng = Rng::new(8);
        let scores: Vec<f32> = (0..units * days)
            .map(|_| {
                if rng.uniform() < 0.3 {
                    f32::NAN
                } else {
                    rng.normal() as f32
                }
            })
            .collect();
        let rows: Vec<f64> = (0..units * days).map(|_| rng.normal()).collect();
        let t: Vec<f64> = (0..units).map(|_| 0.3 * rng.normal()).collect();
        let p: Vec<f64> = (0..units * units)
            .map(|_| 0.2 + 0.2 * rng.uniform())
            .collect();
        let rule = gauss_legendre(24);
        let run = |threads: usize| {
            pool(threads).install(|| {
                let mut cp = vec![0.0; units * units];
                cross_products(&rows, units, days, &mut cp);
                (
                    masked_correlation(&scores, units, days, 30),
                    cp,
                    tetrachoric_matrix(&t, &p, units, &rule),
                )
            })
        };
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        let one = run(1);
        // Plain loops as reference for the cross products.
        for i in 0..units {
            for j in 0..units {
                let s: f64 = rows[i * days..(i + 1) * days]
                    .iter()
                    .zip(&rows[j * days..(j + 1) * days])
                    .map(|(a, b)| a * b)
                    .sum();
                assert_eq!(one.1[i * units + j].to_bits(), s.to_bits());
            }
        }
        for threads in [3, 8] {
            let other = run(threads);
            assert_eq!(bits(&one.0), bits(&other.0));
            assert_eq!(bits(&one.1), bits(&other.1));
            assert_eq!(bits(&one.2), bits(&other.2));
        }
    }
}
