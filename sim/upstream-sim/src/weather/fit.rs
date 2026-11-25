//! Training of the weather generator on a forcing package (`days x units x 6`).
//!
//! Steps (all per calendar-month node with a window of +-`window_days` around the middle of the
//! month, so every parameter is estimated from about 40 days of each training year):
//!
//! 1. Remove the linear trend of the basin mean of `t_min`, `t_max` and vapour pressure, anchoring
//!    the climate at the end of the training period.
//! 2. Precipitation: dry-day probability, wet-day amount quantiles (0 to 95 %) and a generalised
//!    Pareto tail per unit; latent correlation between units from the observed joint dry
//!    probability of each pair (tetrachoric correlation), and lag-1 persistence from the joint dry
//!    probability of consecutive days.
//! 3. Other variables: quantile tables per unit, month and weather class (dry, light, moderate,
//!    heavy wet day); every observation becomes a normal score (empirical rank within its cell);
//!    the scores give the cross-correlation matrix between variables and units and the lag-1
//!    persistence per variable. The covariance is shrunk by 5 % towards the block-average
//!    structure to damp sampling noise (Ledoit and Wolf 2004, Journal of Multivariate Analysis 88,
//!    365-411, in a constant-correlation form).
//! 4. Slow components: correlation of monthly means between the six latent variables, and the
//!    amplitude `alpha` and long-component share `beta` of each variable, found by simulation so
//!    that the standard deviation across years of the monthly means (all 12 months) and of the
//!    annual means match the training period.
//!
//! Units of the input are those of the forcing package.
//!
//! The fit runs on the current rayon thread pool (months, units, unit pairs and matrix rows in
//! parallel; the pair stages are the plain-array functions of [`super::pairs`]). Every value is
//! computed with the operations and summation order of a serial loop, so the parameters are
//! bit-identical for any number of threads ([`WeatherParams::digest`]).

use crate::calibrate::Rng;

use super::calendar::{days_from_civil, decimal_year, month_position, year_fraction};
use super::generator::{GenerateOptions, Generator, ResidualFactor, mix_seed};
use rayon::prelude::*;

use super::numeric::{
    HARMONICS, clip_to_correlation, empirical_level, gauss_legendre, gpd_fit_pwm, harmonic_basis,
    norm_cdf, norm_inv, norm_pdf, quantile_sorted, solve_linear, tetrachoric,
};
use super::pairs;
use super::params::{
    CLASSES, DETREND, OTHER, P_LEVELS, P_STEP, VARS, WeatherParams, Z_LEVELS, Z_N,
};
use super::stats::{basin_mean, mean, period_table, quantile, sd};

/// Training data: `days x units x 6` in forcing package order, consecutive days.
#[derive(Clone, Copy, Debug)]
pub struct TrainingData<'a> {
    pub first_day: i64,
    pub units: usize,
    pub values: &'a [f32],
}

impl TrainingData<'_> {
    pub fn days(&self) -> usize {
        self.values.len() / (self.units * VARS)
    }
}

#[derive(Clone, Debug)]
pub struct FitOptions {
    /// First and last training day (inclusive); clipped to the data.
    pub train_from: i64,
    pub train_to: i64,
    /// Half width of the seasonal window around each month's middle, days.
    pub window_days: f64,
    /// Shrinkage of the residual correlation towards the block average (a nugget on every
    /// element). Only needed where the field has more elements than training days and no unit
    /// positions are given (the sample matrix is then singular): the fit uses at least
    /// [`SINGULAR_SHRINK`] there. 0 otherwise, because the nugget decorrelates neighbouring units.
    pub shrink: f64,
    /// Unit centroids, m (any projected coordinates). With them the residual correlation is
    /// tapered by the Gaspari-Cohn function of the distance ([`gaspari_cohn`]) instead of shrunk.
    pub unit_xy_m: Option<Vec<(f64, f64)>>,
    /// Half-width `c` of the taper, km: correlations vanish beyond `2 c`.
    pub taper_km: f64,
    pub tau_short_days: f64,
    pub tau_long_days: f64,
    /// Weight (0 to 1) of the regression effects of yesterday's and today's weather class on the
    /// basin factors. 1 reproduces the persistence of temperature anomalies best but exaggerates
    /// the cool shift of wet days; 0.5 balances the two.
    pub class_lag_weight: f64,
    /// Length of the simulations used to find the slow amplitudes, years (0 skips the fit).
    pub calibrate_years: usize,
    pub seed: u64,
    pub verbose: bool,
}

impl Default for FitOptions {
    fn default() -> Self {
        Self {
            train_from: i64::MIN,
            train_to: i64::MAX,
            window_days: 20.0,
            shrink: 0.0,
            unit_xy_m: None,
            taper_km: 150.0,
            tau_short_days: 20.0,
            tau_long_days: 730.0,
            class_lag_weight: 0.5,
            calibrate_years: 120,
            seed: 1,
            verbose: false,
        }
    }
}

/// Shrinkage of the residual correlation where the sample matrix is singular and no positions are
/// given (the previous default of every fit).
pub const SINGULAR_SHRINK: f64 = 0.05;

/// Compactly supported correlation function of Gaspari and Cohn (1999, Quarterly Journal of the
/// Royal Meteorological Society 125, 723-757, eq. 4.10): a fifth-order piecewise rational
/// function of `r = d / c` that is 1 at 0, positive definite in three dimensions and exactly 0
/// beyond `2 c`. The element-wise (Schur) product of a sample correlation matrix with it is again
/// positive semi-definite and keeps the correlations of close units (covariance tapering, Furrer
/// and Bengtsson 2007, Journal of Multivariate Analysis 98, 227-255; localisation of
/// Houtekamer and Mitchell 2001, Monthly Weather Review 129, 123-137).
pub fn gaspari_cohn(r: f64) -> f64 {
    let r = r.abs();
    if r >= 2.0 {
        0.0
    } else if r <= 1.0 {
        -0.25 * r.powi(5) + 0.5 * r.powi(4) + 0.625 * r.powi(3) - 5.0 / 3.0 * r * r + 1.0
    } else {
        r.powi(5) / 12.0 - 0.5 * r.powi(4) + 0.625 * r.powi(3) + 5.0 / 3.0 * r * r - 5.0 * r + 4.0
            - 2.0 / (3.0 * r)
    }
}

/// Smallest number of samples of a (month, class) cell before the class-free sample is used.
const MIN_CELL: usize = 40;

fn circular_distance(a: f64, b: f64) -> f64 {
    let d = (a - b).abs();
    d.min(12.0 - d)
}

/// Fits the generator parameters.
pub fn fit(data: &TrainingData<'_>, opt: &FitOptions) -> Result<WeatherParams, String> {
    fit_with(data, opt, &pairs::CpuPairs)
}

/// [`fit`] with the pair stages (co-occurrence, tetrachoric and amount correlations, residual
/// cross products) computed by `pair_stats`, for example on a GPU (crate `upstream-gpu`).
/// With [`pairs::CpuPairs`] the result equals [`fit`] bit for bit.
pub fn fit_with(
    data: &TrainingData<'_>,
    opt: &FitOptions,
    pair_stats: &dyn pairs::PairStatistics,
) -> Result<WeatherParams, String> {
    let u = data.units;
    if u == 0 || !data.values.len().is_multiple_of(u * VARS) {
        return Err("training data size does not match units x 6".into());
    }
    let total = data.days();
    let a = opt.train_from.saturating_sub(data.first_day).max(0) as usize;
    let b = if opt.train_to == i64::MAX {
        total
    } else {
        (((opt.train_to - data.first_day) + 1).max(0) as usize).min(total)
    };
    if b <= a || b - a < 3 * 365 {
        return Err("training period shorter than three years".into());
    }
    let nd = b - a;
    let first_day = data.first_day + a as i64;
    let src = &data.values[a * u * VARS..b * u * VARS];
    let w0 = 0.1;
    let started = std::time::Instant::now();
    let say = |msg: &str| {
        if opt.verbose {
            eprintln!("fit: [{:8.1} s] {msg}", started.elapsed().as_secs_f64());
        }
    };
    say(&format!("pair statistics: {}", pair_stats.describe()));

    // Calendar of the training days.
    let pos: Vec<f64> = (0..nd)
        .map(|d| month_position(first_day + d as i64))
        .collect();
    let mon: Vec<usize> = pos.iter().map(|p| p.floor() as usize).collect();
    let tdec: Vec<f64> = (0..nd)
        .map(|d| decimal_year(first_day + d as i64))
        .collect();
    let window = opt.window_days / (365.25 / 12.0);
    let win: Vec<Vec<usize>> = (0..12)
        .map(|m| {
            (0..nd)
                .filter(|&d| circular_distance(pos[d], m as f64 + 0.5) <= window)
                .collect()
        })
        .collect();

    let mut p = WeatherParams::zeros(u);
    p.wet_threshold_mm = w0;
    p.tau_short_days = opt.tau_short_days;
    p.tau_long_days = opt.tau_long_days;

    // 1. Trend removal at the basin mean, per variable.
    say("trend and seasonal cycle");
    let mut x: Vec<f32> = src.to_vec();
    let reference = tdec[nd - 1] + 0.5 / 365.25;
    p.reference_year = reference;
    for v in 1..VARS {
        if !DETREND[v] {
            continue;
        }
        let bm = basin_mean(src, u, VARS, v, None);
        let mut month_sum = [0.0; 12];
        let mut month_n = [0usize; 12];
        for d in 0..nd {
            month_sum[mon[d]] += bm[d];
            month_n[mon[d]] += 1;
        }
        let anomalies: Vec<f64> = (0..nd)
            .map(|d| bm[d] - month_sum[mon[d]] / month_n[mon[d]] as f64)
            .collect();
        let tm = mean(&tdec);
        let (mut sxy, mut sxx) = (0.0, 0.0);
        for d in 0..nd {
            sxy += (tdec[d] - tm) * anomalies[d];
            sxx += (tdec[d] - tm).powi(2);
        }
        let slope = sxy / sxx;
        p.trend_per_year[v] = slope;
        x.par_chunks_mut(u * VARS).enumerate().for_each(|(d, row)| {
            let shift = (slope * (tdec[d] - reference)) as f32;
            for unit in 0..u {
                row[unit * VARS + v] -= shift;
            }
        });
    }
    // Smooth seasonal cycle of the other variables (annual harmonics, least squares per unit and
    // variable); the quantile tables then describe deviations from it.
    let basis: Vec<[f64; HARMONICS]> = (0..nd)
        .map(|d| harmonic_basis(year_fraction(first_day + d as i64)))
        .collect();
    let coefs: Vec<Vec<f64>> = (0..u * OTHER)
        .into_par_iter()
        .map(|uk| {
            let (unit, k) = (uk / OTHER, uk % OTHER);
            let mut ata = vec![0.0; HARMONICS * HARMONICS];
            let mut atb = vec![0.0; HARMONICS];
            for d in 0..nd {
                let y = f64::from(x[(d * u + unit) * VARS + k + 1]);
                for a in 0..HARMONICS {
                    atb[a] += basis[d][a] * y;
                    for b in 0..HARMONICS {
                        ata[a * HARMONICS + b] += basis[d][a] * basis[d][b];
                    }
                }
            }
            solve_linear(&ata, &atb, HARMONICS)
        })
        .collect();
    for (uk, coef) in coefs.iter().enumerate() {
        let base = uk * HARMONICS;
        p.seasonal_mean[base..base + HARMONICS].copy_from_slice(coef);
    }
    let raw_x = x.clone();
    x.par_chunks_mut(u * VARS).enumerate().for_each(|(d, row)| {
        for unit in 0..u {
            for k in 0..OTHER {
                let base = (unit * OTHER + k) * HARMONICS;
                let mu: f64 = (0..HARMONICS)
                    .map(|a| p.seasonal_mean[base + a] * basis[d][a])
                    .sum();
                row[unit * VARS + k + 1] -= mu as f32;
            }
        }
    });
    let xv = |d: usize, unit: usize, v: usize| x[(d * u + unit) * VARS + v];

    // 2a. Precipitation tables, one (unit, month) row per task.
    say("precipitation tables");
    struct PrecipRow {
        dry: f64,
        amount: Vec<f64>,
        tail: (f64, f64),
        sorted: Vec<f32>,
    }
    let rows: Vec<PrecipRow> = (0..u * 12)
        .into_par_iter()
        .map(|row| {
            let (unit, m) = (row / 12, row % 12);
            let mut amounts: Vec<f32> = win[m]
                .iter()
                .map(|&d| xv(d, unit, 0))
                .filter(|&v| f64::from(v) >= w0)
                .collect();
            let n_wet = amounts.len();
            let dry = (1.0 - n_wet as f64 / win[m].len() as f64).clamp(0.005, 0.995);
            while amounts.len() < 20 {
                amounts.push(w0 as f32);
            }
            amounts.sort_by(f32::total_cmp);
            let mut amount: Vec<f64> = (0..P_LEVELS)
                .map(|k| quantile_sorted(&amounts, k as f64 * P_STEP).max(w0))
                .collect();
            // Monotone by construction of the quantile function; make strictly non-decreasing.
            for k in 1..P_LEVELS {
                if amount[k] < amount[k - 1] {
                    amount[k] = amount[k - 1];
                }
            }
            let thr = amount[P_LEVELS - 1];
            let mut excess: Vec<f64> = amounts
                .iter()
                .map(|&v| f64::from(v) - thr)
                .filter(|&e| e > 0.0)
                .collect();
            let tail = gpd_fit_pwm(&mut excess, 0.0, 0.35);
            PrecipRow {
                dry,
                amount,
                tail,
                sorted: amounts,
            }
        })
        .collect();
    let mut sorted_amounts: Vec<Vec<f32>> = Vec::with_capacity(u * 12);
    for (row, r) in rows.into_iter().enumerate() {
        p.p_dry[row] = r.dry;
        p.p_amount[row * P_LEVELS..(row + 1) * P_LEVELS].copy_from_slice(&r.amount);
        p.p_tail[row * 2] = r.tail.0;
        p.p_tail[row * 2 + 1] = r.tail.1;
        sorted_amounts.push(r.sorted);
    }
    let max_precip = (0..nd * u).map(|i| src[i * VARS]).fold(0.0f32, f32::max);
    p.precip_max_mm = 1.5 * f64::from(max_precip);

    // Latent precipitation score of every training day: [day][unit].
    let mut z_precip = vec![0.0f32; nd * u];
    z_precip
        .par_chunks_mut(u)
        .enumerate()
        .for_each(|(d, scores)| {
            let m = mon[d];
            for (unit, z) in scores.iter_mut().enumerate() {
                let row = unit * 12 + m;
                let v = xv(d, unit, 0);
                let dry = p.p_dry[row];
                *z = if f64::from(v) < w0 {
                    let t = norm_inv(dry);
                    (-norm_pdf(t) / norm_cdf(t).max(1e-12)) as f32
                } else {
                    let q = empirical_level(&sorted_amounts[row], v);
                    norm_inv(dry + q * (1.0 - dry)) as f32
                };
            }
        });

    // 2b. Latent correlation and persistence of precipitation.
    say("precipitation correlation");
    let rule = gauss_legendre(24);
    let mut p_corr_raw: Vec<Vec<f64>> = Vec::with_capacity(12);
    for m in 0..12 {
        let days = &win[m];
        let n = days.len() as f64;
        let t: Vec<f64> = (0..u)
            .map(|unit| norm_inv(p.p_dry[unit * 12 + m]))
            .collect();
        let dry = pairs::pack_flags(u, days.len(), |unit, i| {
            f64::from(xv(days[i], unit, 0)) < w0
        });
        let counts = pair_stats.joint_counts(&dry, u, pairs::words(days.len()));
        let p_both: Vec<f64> = counts.iter().map(|&c| f64::from(c) / n).collect();
        p_corr_raw.push(pair_stats.tetrachoric_matrix(&t, &p_both, u, &rule));
        // Lag 1.
        let per_unit: Vec<f64> = (0..u)
            .into_par_iter()
            .map(|unit| {
                let (mut both, mut cnt) = (0usize, 0usize);
                for &d in days {
                    if d + 1 < nd {
                        cnt += 1;
                        if f64::from(xv(d, unit, 0)) < w0 && f64::from(xv(d + 1, unit, 0)) < w0 {
                            both += 1;
                        }
                    }
                }
                tetrachoric(t[unit], t[unit], both as f64 / cnt.max(1) as f64, &rule)
            })
            .collect();
        let mut phi = 0.0;
        for v in per_unit {
            phi += v;
        }
        p.p_phi[m] = (phi / u as f64).clamp(0.0, 0.95);
    }

    // 2c. Amount field: correlation of the normal scores of wet-day amounts between units.
    say("amount correlation");
    let mut n_score = vec![f32::NAN; nd * u];
    n_score
        .par_chunks_mut(u)
        .enumerate()
        .for_each(|(d, scores)| {
            let m = mon[d];
            for (unit, score) in scores.iter_mut().enumerate() {
                let v = xv(d, unit, 0);
                if f64::from(v) >= w0 {
                    *score = norm_inv(empirical_level(&sorted_amounts[unit * 12 + m], v)) as f32;
                }
            }
        });
    let mut amount_corr_raw: Vec<Vec<f64>> = Vec::with_capacity(12);
    for m in 0..12 {
        let days = &win[m];
        // Scores of the window, unit by day.
        let mut cols = vec![0.0f32; u * days.len()];
        cols.par_chunks_mut(days.len().max(1))
            .enumerate()
            .for_each(|(unit, col)| {
                for (c, &d) in col.iter_mut().zip(days) {
                    *c = n_score[d * u + unit];
                }
            });
        let mut r = pair_stats.masked_correlation(&cols, u, days.len(), 30);
        // Pairs with too few common wet days get the mean of the others (in pair order).
        let mut fallback = (0.0, 0usize);
        for i in 0..u {
            for j in i + 1..u {
                let c = r[i * u + j];
                if !c.is_nan() {
                    fallback.0 += c;
                    fallback.1 += 1;
                }
            }
        }
        let fill = if fallback.1 > 0 {
            fallback.0 / fallback.1 as f64
        } else {
            0.5
        };
        for c in r.iter_mut() {
            if c.is_nan() {
                *c = fill;
            }
        }
        amount_corr_raw.push(r);
        let (mut num, mut den) = (0.0, 0.0);
        for &d in days {
            if d + 1 < nd {
                for unit in 0..u {
                    let (a, b) = (n_score[d * u + unit], n_score[(d + 1) * u + unit]);
                    if a.is_finite() && b.is_finite() {
                        num += f64::from(a) * f64::from(b);
                        den += f64::from(a) * f64::from(a);
                    }
                }
            }
        }
        p.amount_phi[m] = (num / den.max(1e-12)).clamp(0.0, 0.95);
    }
    p.amount_coupling = 0.8;
    // Nearest valid correlation matrices of both fields, one month and field per task (the
    // eigen-decomposition is serial). They run alongside stages 3 and 4a, which do not use them.
    say("eigenvalue clipping of the precipitation correlations, alongside the next stages");
    let clip_all = move || -> Vec<Vec<f64>> {
        p_corr_raw
            .into_par_iter()
            .chain(amount_corr_raw)
            .map(|r| {
                if u > 1 {
                    clip_to_correlation(&r, u, 1e-4)
                } else {
                    r
                }
            })
            .collect()
    };
    let (clipped, (basin_p, score_series, residual)) = rayon::join(clip_all, || {
        // 3a. Weather classes from the basin-mean precipitation, per month window.
        let basin_p: Vec<f64> = (0..nd)
            .into_par_iter()
            .map(|d| (0..u).map(|unit| f64::from(xv(d, unit, 0))).sum::<f64>() / u as f64)
            .collect();
        p.class_dry_mm = 0.2;
        let cuts = [0.25, 0.5, 0.75, 0.9];
        for m in 0..12 {
            let wet: Vec<f64> = win[m]
                .iter()
                .map(|&d| basin_p[d])
                .filter(|&v| v >= p.class_dry_mm)
                .collect();
            for (k, &q) in cuts.iter().enumerate() {
                p.class_thr[m * cuts.len() + k] = quantile(&wet, q);
            }
        }
        let class_dry_mm = p.class_dry_mm;
        let class_thr = p.class_thr.clone();
        let class_of_day = |d: usize, m: usize| -> usize {
            let v = basin_p[d];
            if v < class_dry_mm {
                0
            } else {
                1 + (0..cuts.len())
                    .filter(|&k| v >= class_thr[m * cuts.len() + k])
                    .count()
            }
        };

        // 3b. Other variables: tables and normal scores, one (unit, variable) per task.
        say("tables of the other variables");
        let z_levels: Vec<f64> = Z_LEVELS.to_vec();
        let mut e = vec![0.0f32; nd * VARS * u];
        e.par_chunks_mut(VARS * u)
            .enumerate()
            .for_each(|(d, row)| row[..u].copy_from_slice(&z_precip[d * u..(d + 1) * u]));
        drop(z_precip);
        for m in 0..12 {
            let month_days: Vec<usize> = (0..nd).filter(|&d| mon[d] == m).collect();
            let win_class: Vec<usize> = win[m].iter().map(|&d| class_of_day(d, m)).collect();
            let month_class: Vec<usize> = month_days.iter().map(|&d| class_of_day(d, m)).collect();
            // Per (unit, variable): the tables of the six classes and the scores of the month's days.
            let cells_out: Vec<(Vec<f64>, Vec<f32>)> = (0..u * OTHER)
                .into_par_iter()
                .map(|uk| {
                    let (unit, k) = (uk / OTHER, uk % OTHER);
                    let v = k + 1;
                    let mut cells: Vec<Vec<f32>> = vec![Vec::new(); CLASSES];
                    let mut all: Vec<f32> = Vec::with_capacity(win[m].len());
                    for (i, &d) in win[m].iter().enumerate() {
                        let val = xv(d, unit, v);
                        cells[win_class[i]].push(val);
                        all.push(val);
                    }
                    all.sort_by(f32::total_cmp);
                    for c in cells.iter_mut() {
                        c.sort_by(f32::total_cmp);
                    }
                    let mut tables = vec![0.0; CLASSES * Z_N];
                    for c in 0..CLASSES {
                        let sample = if cells[c].len() >= MIN_CELL {
                            &cells[c]
                        } else {
                            &all
                        };
                        let tab = &mut tables[c * Z_N..(c + 1) * Z_N];
                        for (i, &lvl) in z_levels.iter().enumerate() {
                            tab[i] = quantile_sorted(sample, lvl);
                        }
                        for i in 1..Z_N {
                            if tab[i] < tab[i - 1] {
                                tab[i] = tab[i - 1];
                            }
                        }
                    }
                    let scores: Vec<f32> = month_days
                        .iter()
                        .zip(&month_class)
                        .map(|(&d, &c)| {
                            let sample = if cells[c].len() >= MIN_CELL {
                                &cells[c]
                            } else {
                                &all
                            };
                            norm_inv(empirical_level(sample, xv(d, unit, v))) as f32
                        })
                        .collect();
                    (tables, scores)
                })
                .collect();
            for (uk, (tables, scores)) in cells_out.iter().enumerate() {
                let (unit, k) = (uk / OTHER, uk % OTHER);
                for c in 0..CLASSES {
                    let base = p.table_index(unit, k, m, c);
                    p.other_table[base..base + Z_N]
                        .copy_from_slice(&tables[c * Z_N..(c + 1) * Z_N]);
                }
                for (&d, &score) in month_days.iter().zip(scores) {
                    e[(d * VARS + k + 1) * u + unit] = score;
                }
            }
        }

        // 3c. Factor structure of the scores: basin-mean factor per variable, local residuals.
        say("factors and residuals");
        let n = OTHER * u;
        for m in 0..12 {
            let days = &win[m];
            let nn = days.len() as f64;
            // Basin-mean factor of each variable.
            let mut bfac: Vec<Vec<f64>> = (0..OTHER)
                .map(|k| {
                    days.par_iter()
                        .map(|&d| {
                            (0..u)
                                .map(|unit| f64::from(e[(d * VARS + k + 1) * u + unit]))
                                .sum::<f64>()
                                / u as f64
                        })
                        .collect()
                })
                .collect();
            for (k, col) in bfac.iter_mut().enumerate() {
                let mu = mean(col);
                col.iter_mut().for_each(|v| *v -= mu);
                let sdv = (col.iter().map(|v| v * v).sum::<f64>() / nn)
                    .sqrt()
                    .max(1e-6);
                p.other_sigma_b[m * OTHER + k] = sdv;
                col.iter_mut().for_each(|v| *v /= sdv);
            }
            let mut cb = vec![0.0; OTHER * OTHER];
            for a in 0..OTHER {
                for b in 0..OTHER {
                    cb[a * OTHER + b] = bfac[a]
                        .iter()
                        .zip(&bfac[b])
                        .map(|(x, y)| x * y)
                        .sum::<f64>()
                        / nn;
                }
            }
            let cb = clip_to_correlation(&cb, OTHER, 1e-4);
            p.other_cb[m * OTHER * OTHER..(m + 1) * OTHER * OTHER].copy_from_slice(&cb);
            // Persistence of the basin factors: regression of today's factor on yesterday's factor
            // on yesterday's weather class and on today's, so that the lag effect is not confounded with
            // the class effect that the tables already carry.
            for k in 0..OTHER {
                // phi, one effect per class of yesterday, and an effect per wet class of today
                let dim = 1 + CLASSES + (CLASSES - 1);
                let mut ata = vec![0.0; dim * dim];
                let mut atb = vec![0.0; dim];
                let mut rows = Vec::new();
                for i in 0..days.len() - 1 {
                    if days[i + 1] == days[i] + 1 {
                        let mut x = vec![0.0; dim];
                        x[0] = bfac[k][i];
                        x[1 + class_of_day(days[i], m)] = 1.0;
                        let today = class_of_day(days[i + 1], m);
                        if today > 0 {
                            x[CLASSES + today] = 1.0;
                        }
                        for a in 0..dim {
                            atb[a] += x[a] * bfac[k][i + 1];
                            for b in 0..dim {
                                ata[a * dim + b] += x[a] * x[b];
                            }
                        }
                        rows.push((x, bfac[k][i + 1]));
                    }
                }
                for a in 0..dim {
                    ata[a * dim + a] += 1e-6 * rows.len() as f64; // ridge for empty classes
                }
                let coef = super::numeric::solve_linear(&ata, &atb, dim);
                let phi = coef[0].clamp(0.0, 0.98);
                let mut rss = 0.0;
                for (x, y) in &rows {
                    let pred: f64 = (0..dim).map(|a| coef[a] * x[a]).sum();
                    rss += (y - pred).powi(2);
                }
                let res_var = rss / rows.len().max(1) as f64;
                p.other_phi_b[m * OTHER + k] = phi;
                p.other_resid_scale[m * OTHER + k] = (res_var / (1.0 - phi * phi).max(0.05))
                    .sqrt()
                    .clamp(0.2, 1.2);
                for c in 0..CLASSES {
                    p.other_delta[(m * OTHER + k) * CLASSES + c] =
                        opt.class_lag_weight * coef[1 + c];
                    p.other_gamma[(m * OTHER + k) * CLASSES + c] = if c > 0 {
                        opt.class_lag_weight * coef[CLASSES + c]
                    } else {
                        0.0
                    };
                }
            }
            // Loadings and standardised residuals, `n x days` (row `k * u + unit`).
            let len = days.len();
            let mut resid = vec![0.0; n * len];
            let betas: Vec<f64> = resid
                .par_chunks_mut(len.max(1))
                .enumerate()
                .map(|(row, out)| {
                    let (k, unit) = (row / u, row % u);
                    let col: Vec<f64> = days
                        .iter()
                        .map(|&d| f64::from(e[(d * VARS + k + 1) * u + unit]))
                        .collect();
                    let mu = mean(&col);
                    // Unit variance, so that loading and residual share are consistent.
                    let col: Vec<f64> = {
                        let sdv = (col.iter().map(|v| (v - mu).powi(2)).sum::<f64>() / nn)
                            .sqrt()
                            .max(1e-6);
                        col.iter().map(|v| mu + (v - mu) / sdv).collect()
                    };
                    let beta = (col
                        .iter()
                        .zip(&bfac[k])
                        .map(|(x, b)| (x - mu) * b)
                        .sum::<f64>()
                        / nn)
                        .clamp(-0.9995, 0.9995);
                    let s = (1.0 - beta * beta).sqrt();
                    for ((o, x), b) in out.iter_mut().zip(&col).zip(&bfac[k]) {
                        *o = (x - mu - beta * b) / s;
                    }
                    beta
                })
                .collect();
            for (row, &beta) in betas.iter().enumerate() {
                let (k, unit) = (row / u, row % u);
                p.other_beta[(m * OTHER + k) * u + unit] = beta;
            }
            // Correlation of the residuals, written in place into the parameters.
            let corr = &mut p.other_ceps[m * n * n..(m + 1) * n * n];
            pair_stats.cross_products(&resid, n, len, corr);
            corr.par_iter_mut().for_each(|c| *c /= nn);
            let sdv: Vec<f64> = (0..n).map(|i| corr[i * n + i].max(1e-12).sqrt()).collect();
            corr.par_chunks_mut(n).enumerate().for_each(|(i, row)| {
                for (j, c) in row.iter_mut().enumerate() {
                    *c /= sdv[i] * sdv[j];
                }
            });
            // Block averages per pair of variables (each summed in index order).
            let block: Vec<f64> = (0..OTHER * OTHER)
                .into_par_iter()
                .map(|kk| {
                    let (ka, kb) = (kk / OTHER, kk % OTHER);
                    let (mut sum, mut cnt) = (0.0, 0usize);
                    for i in 0..u {
                        for j in 0..u {
                            if ka == kb && i == j {
                                continue;
                            }
                            sum += corr[(ka * u + i) * n + kb * u + j];
                            cnt += 1;
                        }
                    }
                    sum / cnt.max(1) as f64
                })
                .collect();
            // Regularisation: the taper where positions are known, else the shrinkage (at least
            // SINGULAR_SHRINK where the sample matrix is singular).
            let taper = opt.unit_xy_m.as_ref().filter(|xy| xy.len() == u);
            let shrink = if taper.is_none() && n >= len {
                opt.shrink.max(SINGULAR_SHRINK)
            } else {
                opt.shrink
            };
            let c_m = opt.taper_km.max(1.0) * 1000.0;
            corr.par_chunks_mut(n).enumerate().for_each(|(i, row)| {
                for (j, c) in row.iter_mut().enumerate() {
                    *c = if i == j {
                        1.0
                    } else {
                        let t = taper.map_or(1.0, |xy| {
                            let (a, b) = (xy[i % u], xy[j % u]);
                            gaspari_cohn(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt() / c_m)
                        });
                        (1.0 - shrink) * *c * t + shrink * block[(i / u) * OTHER + j / u]
                    };
                }
            });
            let phis: Vec<f64> = (0..OTHER)
                .into_par_iter()
                .map(|k| {
                    let (mut num, mut den) = (0.0, 0.0);
                    for i in 0..len - 1 {
                        if days[i + 1] == days[i] + 1 {
                            for unit in 0..u {
                                let r = &resid[(k * u + unit) * len..(k * u + unit + 1) * len];
                                num += r[i] * r[i + 1];
                                den += r[i].powi(2);
                            }
                        }
                    }
                    (num / den.max(1e-12)).clamp(0.0, 0.98)
                })
                .collect();
            p.other_phi_eps[m * OTHER..(m + 1) * OTHER].copy_from_slice(&phis);
        }

        // 4a. Monthly climatology of the basin mean, and block statistics of the scores.
        say("slow statistics");
        for v in 0..VARS {
            let series = basin_mean(&raw_x, u, VARS, v, None);
            let table = period_table(first_day, &series, v == 0);
            for m in 0..12 {
                p.clim_mean[v * 12 + m] = table.month_means()[m];
                p.clim_sd[v * 12 + m] = table.month_sds()[m];
            }
        }
        let score_series: Vec<Vec<f64>> = (0..VARS)
            .map(|v| {
                (0..nd)
                    .into_par_iter()
                    .map(|d| {
                        (0..u)
                            .map(|unit| f64::from(e[(d * VARS + v) * u + unit]))
                            .sum::<f64>()
                            / u as f64
                    })
                    .collect()
            })
            .collect();
        drop(e);
        // The generator's factor of the residual field needs only the residual correlation, so
        // it is computed here too, while the clipping may still run.
        let residual = (opt.calibrate_years > 0).then(|| {
            say("factor of the residual field");
            ResidualFactor::new(&p)
        });
        (basin_p, score_series, residual)
    });
    say("precipitation correlations clipped");
    for (k, r) in clipped.iter().enumerate() {
        let m = k % 12;
        let target = if k < 12 {
            &mut p.p_corr
        } else {
            &mut p.amount_corr
        };
        target[m * u * u..(m + 1) * u * u].copy_from_slice(r);
    }
    drop(clipped);
    // Calendar-month means of the scores, standardised per month across years.
    let tables: Vec<_> = score_series
        .iter()
        .map(|s| period_table(first_day, s, false))
        .collect();
    let years = tables[0].monthly.len();
    let mut blocks: Vec<[f64; VARS]> = Vec::new();
    let sds: Vec<[f64; 12]> = tables.iter().map(|t| t.month_sds()).collect();
    let means: Vec<[f64; 12]> = tables.iter().map(|t| t.month_means()).collect();
    for y in 0..years {
        for m in 0..12 {
            if tables.iter().all(|t| t.monthly[y][m].is_finite()) {
                blocks.push(std::array::from_fn(|v| {
                    (tables[v].monthly[y][m] - means[v][m]) / sds[v][m].max(1e-9)
                }));
            }
        }
    }
    let mut sc = vec![0.0; VARS * VARS];
    for a in 0..VARS {
        for b in 0..VARS {
            let xa: Vec<f64> = blocks.iter().map(|r| r[a]).collect();
            let xb: Vec<f64> = blocks.iter().map(|r| r[b]).collect();
            sc[a * VARS + b] = if a == b {
                1.0
            } else {
                super::stats::correlation(&xa, &xb)
            };
        }
    }
    p.slow_corr = clip_to_correlation(&sc, VARS, 1e-3);
    for v in 0..VARS {
        let block_std = |len: usize| -> f64 {
            let means: Vec<f64> = score_series[v]
                .chunks_exact(len)
                .map(|c| c.iter().sum::<f64>() / len as f64)
                .collect();
            sd(&means)
        };
        p.mean_std_30[v] = block_std(30).max(0.05);
        p.mean_std_365[v] = if nd >= 3 * 365 {
            block_std(365).max(0.02)
        } else {
            1.0
        };
    }
    let mut dtr: Vec<f64> = Vec::new();
    for d in (0..nd).step_by(3) {
        for unit in 0..u {
            dtr.push(f64::from(
                raw_x[(d * u + unit) * VARS + 2] - raw_x[(d * u + unit) * VARS + 1],
            ));
        }
    }
    p.min_dtr_k = quantile(&dtr, 0.005).max(0.1);

    // 4b. Slow amplitudes by simulation. The targets come from the training data, which is
    // dropped before the simulations (it is large for a large region).
    if opt.calibrate_years > 0 {
        let obs_annual: Vec<f64> = (0..VARS)
            .map(|v| {
                sd(
                    &period_table(first_day, &basin_mean(&raw_x, u, VARS, v, None), v == 0)
                        .annual_values(),
                )
            })
            .collect();
        let target = mean_site_correlation(&x, u, 0);
        drop((x, raw_x, n_score, basin_p, sorted_amounts));
        say("calibrating the slow components");
        let residual = residual.expect("computed when calibrating");
        let mut generator = Generator::with_residual_factor(p, residual);
        // The residual correlation (the largest field, (5 units)^2 per month) is only needed for
        // its factor, which the generator holds; it is set aside while the calibration copies the
        // generator for concurrent probes.
        let ceps = std::mem::take(&mut generator.params.other_ceps);
        calibrate_slow(&mut generator, &obs_annual, opt);
        say("calibrating the amount coupling");
        let snapshot = generator.clone();
        rayon::join(
            || {
                if opt.verbose {
                    let (m, y) = variance_ratios(
                        &snapshot,
                        &obs_annual,
                        opt.calibrate_years,
                        opt.seed,
                        false,
                    );
                    eprintln!("fit: variance ratio sim/obs monthly {m:.2?} annual {y:.2?}");
                }
            },
            || calibrate_coupling(&mut generator, target, opt),
        );
        drop(snapshot);
        say("done");
        generator.params.other_ceps = ceps;
        p = generator.into_params();
    }
    p.check_sizes()?;
    Ok(p)
}

/// Simulates `years` years with the generator and returns, per variable, the ratio of simulated
/// to observed variance of the monthly means (average over the 12 months) and of the annual
/// means. Only the basin means are kept while generating.
fn variance_ratios(
    gen_: &Generator,
    obs_annual_sd: &[f64],
    years: usize,
    seed: u64,
    verbose: bool,
) -> (Vec<f64>, Vec<f64>) {
    let t0 = std::time::Instant::now();
    let params = &gen_.params;
    let u = params.units;
    let start = days_from_civil(2001, 1, 1);
    let mut rng = Rng::new(seed);
    let mut state = gen_.stationary_state(start, &mut rng);
    let end = days_from_civil(2001 + years as i64, 1, 1);
    let mut series: Vec<Vec<f64>> = (0..VARS)
        .map(|_| Vec::with_capacity((end - start) as usize))
        .collect();
    let mut stream = Rng::new(mix_seed(seed, 7));
    gen_.generate_with(
        &mut state,
        end,
        &mut stream,
        &GenerateOptions::default(),
        |block| {
            for (v, s) in series.iter_mut().enumerate() {
                s.extend(basin_mean(block, u, VARS, v, None));
            }
        },
    );
    if verbose {
        eprintln!(
            "fit:   probe: {years} years generated in {:.2} s",
            t0.elapsed().as_secs_f64()
        );
    }
    let mut monthly = Vec::new();
    let mut annual = Vec::new();
    for (v, series) in series.iter().enumerate() {
        let t = period_table(start, series, v == 0);
        let sds = t.month_sds();
        let r_m = (0..12)
            .map(|m| (sds[m] / params.clim_sd[v * 12 + m].max(1e-9)).powi(2))
            .sum::<f64>()
            / 12.0;
        monthly.push(r_m);
        annual.push((sd(&t.annual_values()) / obs_annual_sd[v].max(1e-9)).powi(2));
    }
    (monthly, annual)
}

/// Finds the slow amplitudes (`alpha^2`) and long shares (`beta`) by simulation. The generator is
/// built once; each probe only re-derives the parts that depend on the slow components
/// ([`Generator::set_slow`]), which gives the same generator as building it anew. The two probes
/// of each stage are independent and run concurrently.
fn calibrate_slow(generator: &mut Generator, obs_annual_sd: &[f64], opt: &FitOptions) {
    let years = opt.calibrate_years;
    let seed = opt.seed;
    // Solve a linear relation ratio(x) = c0 + c1 x for ratio = 1 from two evaluations.
    let solve = |x1: f64, r1: f64, x2: f64, r2: f64, lo: f64, hi: f64| -> f64 {
        if (r2 - r1).abs() < 1e-9 {
            return x1.clamp(lo, hi);
        }
        (x1 + (1.0 - r1) * (x2 - x1) / (r2 - r1)).clamp(lo, hi)
    };
    let set = |g: &mut Generator, a2: &[f64; VARS], beta: &[f64; VARS]| {
        g.set_slow(std::array::from_fn(|v| a2[v].sqrt()), *beta);
    };
    type Ratios = (Vec<f64>, Vec<f64>);
    let probe_pair = |g: &Generator,
                      first: (&[f64; VARS], &[f64; VARS]),
                      second: (&[f64; VARS], &[f64; VARS])|
     -> (Ratios, Ratios) {
        let (mut g1, mut g2) = (g.clone(), g.clone());
        set(&mut g1, first.0, first.1);
        set(&mut g2, second.0, second.1);
        rayon::join(
            || variance_ratios(&g1, obs_annual_sd, years, seed, opt.verbose),
            || variance_ratios(&g2, obs_annual_sd, years, seed, opt.verbose),
        )
    };
    let mut a2 = [0.0; VARS];
    let mut beta = [0.3; VARS];
    // Stage 1: slow variance share from the monthly means.
    let ((m1, _), (m2, _)) = probe_pair(generator, (&[0.0; VARS], &beta), (&[0.2; VARS], &beta));
    for v in 0..VARS {
        a2[v] = solve(0.0, m1[v], 0.2, m2[v], 0.0, 0.9);
    }
    // Stage 2: long-component share from the annual means.
    let ((_, y1), (_, y2)) = probe_pair(generator, (&a2, &[0.0; VARS]), (&a2, &[0.6; VARS]));
    for v in 0..VARS {
        beta[v] = solve(0.0, y1[v], 0.6, y2[v], 0.0, 0.95);
    }
    // Stage 3: refine the share with the long component in place.
    let bump: [f64; VARS] = std::array::from_fn(|v| (a2[v] + 0.1).min(0.9));
    let ((m3, _), (m4, _)) = probe_pair(generator, (&a2, &beta), (&bump, &beta));
    for v in 0..VARS {
        a2[v] = solve(a2[v], m3[v], bump[v], m4[v], 0.0, 0.9);
    }
    set(generator, &a2, &beta);
    if opt.verbose {
        eprintln!("fit: alpha^2 {a2:.3?}\nfit: beta {beta:.3?}");
    }
}

/// Mean Pearson correlation of the daily values of variable `v` between pairs of units (every
/// third unit, to bound the cost).
pub fn mean_site_correlation(values: &[f32], units: usize, v: usize) -> f64 {
    let mut cols = site_columns(units);
    collect_site_columns(&mut cols, values, units, v);
    mean_pair_correlation(&cols)
}

/// Units whose daily values enter [`mean_site_correlation`], with empty columns.
fn site_columns(units: usize) -> Vec<(usize, Vec<f64>)> {
    let step = (units / 12).max(1);
    (0..units).step_by(step).map(|u| (u, Vec::new())).collect()
}

/// Appends the days of `values` (`days x units x 6`) to the columns of [`site_columns`].
fn collect_site_columns(cols: &mut [(usize, Vec<f64>)], values: &[f32], units: usize, v: usize) {
    let days = values.len() / (units * VARS);
    for (u, col) in cols.iter_mut() {
        col.extend((0..days).map(|d| f64::from(values[(d * units + *u) * VARS + v])));
    }
}

fn mean_pair_correlation(cols: &[(usize, Vec<f64>)]) -> f64 {
    let (mut sum, mut n) = (0.0, 0usize);
    for i in 0..cols.len() {
        for j in i + 1..cols.len() {
            sum += super::stats::correlation(&cols[i].1, &cols[j].1);
            n += 1;
        }
    }
    sum / n.max(1) as f64
}

/// Bisection on the weight of the occurrence field in the amount score so that the simulated mean
/// inter-unit correlation of daily precipitation matches the observed one (monotone: more weight,
/// more coherent amounts). Both ends are evaluated together, then two halvings at a time (the
/// midpoint and both possible next midpoints concurrently); the result equals the sequential search.
fn calibrate_coupling(generator: &mut Generator, target: f64, opt: &FitOptions) {
    if generator.units() < 2 {
        return;
    }
    let years = (opt.calibrate_years / 2).max(20);
    let start = days_from_civil(2001, 1, 1);
    let end = days_from_civil(2001 + years as i64, 1, 1);
    let base: &Generator = generator;
    let corr_at = |c: f64| -> f64 {
        let mut g = base.clone();
        g.set_amount_coupling(c);
        let t0 = std::time::Instant::now();
        let mut rng = Rng::new(opt.seed ^ 0x55);
        let mut state = g.stationary_state(start, &mut rng);
        let u = g.units();
        let mut cols = site_columns(u);
        let mut stream = Rng::new(mix_seed(opt.seed, 11));
        g.generate_with(
            &mut state,
            end,
            &mut stream,
            &GenerateOptions::default(),
            |block| collect_site_columns(&mut cols, block, u, 0),
        );
        if opt.verbose {
            eprintln!(
                "fit:   coupling probe: {years} years generated in {:.2} s",
                t0.elapsed().as_secs_f64()
            );
        }
        mean_pair_correlation(&cols)
    };
    let evaluate = |cs: &[f64]| -> Vec<f64> { cs.par_iter().map(|&c| corr_at(c)).collect() };
    let (mut lo, mut hi) = (0.1, 1.0);
    // Both ends at once; the first test decides as in a sequential search.
    let ends = evaluate(&[hi, lo]);
    let coupling = if ends[0] <= target {
        hi
    } else if ends[1] >= target {
        lo
    } else {
        // Seven halvings, two at a time: the midpoint and both possible next midpoints are
        // evaluated together (the same points a sequential bisection would visit, computed with
        // the same arithmetic), then the two decisions are taken in order.
        let mut steps = 7;
        while steps > 0 {
            let depth = steps.min(2);
            let mut points = Vec::new();
            bisection_points(lo, hi, depth, &mut points);
            let values = evaluate(&points);
            let at = |c: f64| {
                values[points
                    .iter()
                    .position(|p| p.to_bits() == c.to_bits())
                    .expect("bisection point evaluated")]
            };
            for _ in 0..depth {
                let mid = 0.5 * (lo + hi);
                if at(mid) < target {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            steps -= depth;
        }
        0.5 * (lo + hi)
    };
    generator.set_amount_coupling(coupling);
    if opt.verbose {
        eprintln!(
            "fit: amount coupling {:.2} (target mean site correlation {target:.3})",
            generator.params.amount_coupling
        );
    }
}

/// Midpoints a bisection of `(lo, hi)` can visit in its next `depth` steps.
fn bisection_points(lo: f64, hi: f64, depth: usize, out: &mut Vec<f64>) {
    if depth == 0 {
        return;
    }
    let mid = 0.5 * (lo + hi);
    out.push(mid);
    bisection_points(lo, mid, depth - 1, out);
    bisection_points(mid, hi, depth - 1, out);
}
