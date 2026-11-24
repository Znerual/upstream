//! Pair statistics of the weather-generator fit behind one interface, so that the fit can run
//! them on the CPU (this module, the reference) or on a GPU (crate `upstream-gpu`).
//!
//! These are the stages whose cost grows with the square of the number of units (and, for the
//! cross products of the other variables, with the square of five times the units): for the
//! 1,216-unit country network about 740,000 unit pairs and 18.5 million variable-unit pairs per
//! calendar month. All inputs are one month window, stored `days x series` row-major (row = day).
//!
//! The CPU implementation keeps the arithmetic of the original fit loops: f64 accumulation in
//! ascending day order, so its results are bit-identical to them.

use super::numeric::{gauss_legendre, tetrachoric};

/// Sums over the days on which both values of a pair are finite (`series x series`, row-major).
#[derive(Clone, Debug, PartialEq)]
pub struct MaskedMoments {
    pub series: usize,
    /// `sum a_i a_j`.
    pub cross: Vec<f64>,
    /// `[i][j]`: `sum a_i^2` over the days on which `a_j` is also finite (not symmetric).
    pub square: Vec<f64>,
    /// Number of days on which both are finite.
    pub count: Vec<u32>,
}

/// The pair statistics of one month window.
pub trait PairStatistics: Sync {
    /// Short description (implementation and device) for logs.
    fn describe(&self) -> String;

    /// `[i][j]`: number of days on which `flags[d][i]` and `flags[d][j]` are both true
    /// (`series x series`, symmetric; the diagonal counts the days of each series).
    fn joint_counts(&self, flags: &[bool], days: usize, series: usize) -> Result<Vec<u32>, String>;

    /// Moments for Pearson correlations of series with missing values (NaN = missing).
    fn masked_moments(
        &self,
        values: &[f32],
        days: usize,
        series: usize,
    ) -> Result<MaskedMoments, String>;

    /// `[i][j] = sum_d x[d][i] x[d][j]` (`series x series`, symmetric).
    fn cross_products(&self, x: &[f64], days: usize, series: usize) -> Result<Vec<f64>, String>;

    /// Tetrachoric correlation of every pair: the correlation of a standard bivariate normal
    /// pair with `P(X <= t_i, Y <= t_j) = joint[i][j] / days` (see [`tetrachoric`]). Returns a
    /// symmetric `series x series` matrix with unit diagonal.
    fn tetrachoric_matrix(
        &self,
        thresholds: &[f64],
        joint: &[u32],
        days: usize,
    ) -> Result<Vec<f64>, String>;
}

/// Number of Gauss-Legendre nodes of the bivariate normal probability used by the fit.
pub const TETRACHORIC_NODES: usize = 24;

fn check_len(len: usize, days: usize, series: usize) -> Result<(), String> {
    if len != days * series {
        return Err(format!(
            "pair statistics: {len} values for {days} days x {series} series"
        ));
    }
    Ok(())
}

/// Reference implementation on the CPU, single-threaded.
#[derive(Clone, Copy, Debug, Default)]
pub struct CpuPairs;

impl PairStatistics for CpuPairs {
    fn describe(&self) -> String {
        "CPU (f64, single thread)".into()
    }

    fn joint_counts(&self, flags: &[bool], days: usize, series: usize) -> Result<Vec<u32>, String> {
        check_len(flags.len(), days, series)?;
        let s = series;
        let mut out = vec![0u32; s * s];
        for row in flags.chunks_exact(s) {
            for i in 0..s {
                if !row[i] {
                    continue;
                }
                let line = &mut out[i * s..(i + 1) * s];
                for j in i..s {
                    line[j] += u32::from(row[j]);
                }
            }
        }
        for i in 0..s {
            for j in 0..i {
                out[i * s + j] = out[j * s + i];
            }
        }
        Ok(out)
    }

    fn masked_moments(
        &self,
        values: &[f32],
        days: usize,
        series: usize,
    ) -> Result<MaskedMoments, String> {
        check_len(values.len(), days, series)?;
        let s = series;
        let mut cross = vec![0.0; s * s];
        let mut square = vec![0.0; s * s];
        let mut count = vec![0u32; s * s];
        for i in 0..s {
            for j in i..s {
                let (mut sab, mut saa, mut sbb, mut cnt) = (0.0, 0.0, 0.0, 0u32);
                for row in values.chunks_exact(s) {
                    let (a, b) = (row[i], row[j]);
                    if a.is_finite() && b.is_finite() {
                        let (a, b) = (f64::from(a), f64::from(b));
                        sab += a * b;
                        saa += a * a;
                        sbb += b * b;
                        cnt += 1;
                    }
                }
                cross[i * s + j] = sab;
                cross[j * s + i] = sab;
                square[i * s + j] = saa;
                square[j * s + i] = sbb;
                count[i * s + j] = cnt;
                count[j * s + i] = cnt;
            }
        }
        Ok(MaskedMoments {
            series: s,
            cross,
            square,
            count,
        })
    }

    fn cross_products(&self, x: &[f64], days: usize, series: usize) -> Result<Vec<f64>, String> {
        check_len(x.len(), days, series)?;
        let s = series;
        // Column copies so that each dot product runs over contiguous memory, in day order.
        let cols: Vec<Vec<f64>> = (0..s)
            .map(|i| x.iter().skip(i).step_by(s).copied().collect())
            .collect();
        let mut out = vec![0.0; s * s];
        for i in 0..s {
            for j in i..s {
                let c: f64 = cols[i].iter().zip(&cols[j]).map(|(a, b)| a * b).sum();
                out[i * s + j] = c;
                out[j * s + i] = c;
            }
        }
        Ok(out)
    }

    fn tetrachoric_matrix(
        &self,
        thresholds: &[f64],
        joint: &[u32],
        days: usize,
    ) -> Result<Vec<f64>, String> {
        let s = thresholds.len();
        check_len(joint.len(), s, s)?;
        let rule = gauss_legendre(TETRACHORIC_NODES);
        let n = days as f64;
        let mut r = vec![0.0; s * s];
        for i in 0..s {
            r[i * s + i] = 1.0;
            for j in i + 1..s {
                let rho = tetrachoric(
                    thresholds[i],
                    thresholds[j],
                    f64::from(joint[i * s + j]) / n,
                    &rule,
                );
                r[i * s + j] = rho;
                r[j * s + i] = rho;
            }
        }
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calibrate::Rng;
    use crate::weather::numeric::bivariate_normal_cdf;

    fn sample(days: usize, series: usize, seed: u64) -> Vec<f64> {
        let mut rng = Rng::new(seed);
        let mut x = vec![0.0; days * series];
        for d in 0..days {
            let common = rng.normal();
            for i in 0..series {
                x[d * series + i] = 0.7 * common + 0.7 * rng.normal();
            }
        }
        x
    }

    #[test]
    fn joint_counts_match_a_direct_count() {
        let (days, s) = (97, 7);
        let x = sample(days, s, 3);
        let flags: Vec<bool> = x.iter().map(|&v| v < 0.2).collect();
        let c = CpuPairs.joint_counts(&flags, days, s).unwrap();
        for i in 0..s {
            for j in 0..s {
                let direct = (0..days)
                    .filter(|&d| flags[d * s + i] && flags[d * s + j])
                    .count() as u32;
                assert_eq!(c[i * s + j], direct);
            }
        }
    }

    #[test]
    fn masked_moments_skip_missing_days() {
        let (days, s) = (50, 4);
        let mut v: Vec<f32> = sample(days, s, 5).iter().map(|&x| x as f32).collect();
        for d in (0..days).step_by(3) {
            v[d * s + 1] = f32::NAN;
        }
        let m = CpuPairs.masked_moments(&v, days, s).unwrap();
        let both: Vec<usize> = (0..days)
            .filter(|&d| v[d * s].is_finite() && v[d * s + 1].is_finite())
            .collect();
        assert_eq!(m.count[1], both.len() as u32);
        let saa: f64 = both.iter().map(|&d| f64::from(v[d * s]).powi(2)).sum();
        let sbb: f64 = both.iter().map(|&d| f64::from(v[d * s + 1]).powi(2)).sum();
        assert_eq!(m.square[1], saa);
        assert_eq!(m.square[s], sbb);
        assert_eq!(m.cross[1], m.cross[s]);
    }

    #[test]
    fn cross_products_are_symmetric_and_match_the_definition() {
        let (days, s) = (64, 5);
        let x = sample(days, s, 9);
        let c = CpuPairs.cross_products(&x, days, s).unwrap();
        let direct: f64 = (0..days).map(|d| x[d * s + 1] * x[d * s + 3]).sum();
        assert_eq!(c[s + 3], direct);
        assert_eq!(c[3 * s + 1], direct);
    }

    #[test]
    fn tetrachoric_matrix_recovers_a_known_correlation() {
        // Joint counts that correspond exactly to rho = 0.6 at thresholds -0.2 and 0.3.
        let rule = gauss_legendre(TETRACHORIC_NODES);
        let days = 1_000_000;
        let t = [-0.2, 0.3];
        let p = bivariate_normal_cdf(t[0], t[1], 0.6, &rule);
        let joint = [0, (p * days as f64).round() as u32, 0, 0];
        let r = CpuPairs.tetrachoric_matrix(&t, &joint, days).unwrap();
        assert!((r[1] - 0.6).abs() < 1e-5, "{}", r[1]);
        assert_eq!(r[1], r[2]);
        assert_eq!(r[0], 1.0);
    }
}
