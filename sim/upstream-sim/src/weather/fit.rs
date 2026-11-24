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

use crate::calibrate::Rng;

use super::calendar::{days_from_civil, decimal_year, month_position, year_fraction};
use super::generator::{GenerateOptions, Generator};
use super::numeric::{
    HARMONICS, clip_to_correlation, empirical_level, gauss_legendre, gpd_fit_pwm, harmonic_basis,
    norm_cdf, norm_inv, norm_pdf, quantile_sorted, solve_linear, tetrachoric,
};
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
    /// Shrinkage of the cross-correlation towards the block average.
    pub shrink: f64,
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
            shrink: 0.05,
            tau_short_days: 20.0,
            tau_long_days: 730.0,
            class_lag_weight: 0.5,
            calibrate_years: 120,
            seed: 1,
            verbose: false,
        }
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
        for d in 0..nd {
            for unit in 0..u {
                x[(d * u + unit) * VARS + v] -= (slope * (tdec[d] - reference)) as f32;
            }
        }
    }
    // Smooth seasonal cycle of the other variables (annual harmonics, least squares per unit and
    // variable); the quantile tables then describe deviations from it.
    let basis: Vec<[f64; HARMONICS]> = (0..nd)
        .map(|d| harmonic_basis(year_fraction(first_day + d as i64)))
        .collect();
    for unit in 0..u {
        for k in 0..OTHER {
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
            let coef = solve_linear(&ata, &atb, HARMONICS);
            let base = (unit * OTHER + k) * HARMONICS;
            p.seasonal_mean[base..base + HARMONICS].copy_from_slice(&coef);
        }
    }
    let raw_x = x.clone();
    for d in 0..nd {
        for unit in 0..u {
            for k in 0..OTHER {
                let base = (unit * OTHER + k) * HARMONICS;
                let mu: f64 = (0..HARMONICS)
                    .map(|a| p.seasonal_mean[base + a] * basis[d][a])
                    .sum();
                x[(d * u + unit) * VARS + k + 1] -= mu as f32;
            }
        }
    }
    let xv = |d: usize, unit: usize, v: usize| x[(d * u + unit) * VARS + v];

    // 2a. Precipitation tables.
    say("precipitation tables");
    let mut sorted_amounts: Vec<Vec<f32>> = vec![Vec::new(); u * 12];
    let mut thr50 = vec![0.0f32; u * 12];
    let mut thr85 = vec![0.0f32; u * 12];
    for m in 0..12 {
        for unit in 0..u {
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
            let row = unit * 12 + m;
            p.p_dry[row] = dry;
            for k in 0..P_LEVELS {
                p.p_amount[row * P_LEVELS + k] =
                    quantile_sorted(&amounts, k as f64 * P_STEP).max(w0);
            }
            // Monotone by construction of the quantile function; make strictly non-decreasing.
            for k in 1..P_LEVELS {
                let prev = p.p_amount[row * P_LEVELS + k - 1];
                if p.p_amount[row * P_LEVELS + k] < prev {
                    p.p_amount[row * P_LEVELS + k] = prev;
                }
            }
            let thr = p.p_amount[row * P_LEVELS + P_LEVELS - 1];
            let mut excess: Vec<f64> = amounts
                .iter()
                .map(|&v| f64::from(v) - thr)
                .filter(|&e| e > 0.0)
                .collect();
            let (sigma, xi) = gpd_fit_pwm(&mut excess, 0.0, 0.35);
            p.p_tail[row * 2] = sigma;
            p.p_tail[row * 2 + 1] = xi;
            thr50[row] = p.p_amount[row * P_LEVELS + 20] as f32;
            thr85[row] = p.p_amount[row * P_LEVELS + 34] as f32;
            sorted_amounts[row] = amounts;
        }
    }
    let max_precip = (0..nd * u).map(|i| src[i * VARS]).fold(0.0f32, f32::max);
    p.precip_max_mm = 1.5 * f64::from(max_precip);

    // Latent precipitation score of every training day: [day][unit].
    let mut z_precip = vec![0.0f32; nd * u];
    for d in 0..nd {
        let m = mon[d];
        for unit in 0..u {
            let row = unit * 12 + m;
            let v = xv(d, unit, 0);
            let dry = p.p_dry[row];
            z_precip[d * u + unit] = if f64::from(v) < w0 {
                let t = norm_inv(dry);
                (-norm_pdf(t) / norm_cdf(t).max(1e-12)) as f32
            } else {
                let q = empirical_level(&sorted_amounts[row], v);
                norm_inv(dry + q * (1.0 - dry)) as f32
            };
        }
    }

    // 2b. Latent correlation and persistence of precipitation.
    say("precipitation correlation");
    let rule = gauss_legendre(24);
    for m in 0..12 {
        let n = win[m].len() as f64;
        let t: Vec<f64> = (0..u)
            .map(|unit| norm_inv(p.p_dry[unit * 12 + m]))
            .collect();
        let dry_flags: Vec<Vec<bool>> = win[m]
            .iter()
            .map(|&d| (0..u).map(|unit| f64::from(xv(d, unit, 0)) < w0).collect())
            .collect();
        let mut r = vec![0.0; u * u];
        for i in 0..u {
            r[i * u + i] = 1.0;
            for j in i + 1..u {
                let both = dry_flags.iter().filter(|f| f[i] && f[j]).count() as f64 / n;
                let rho = tetrachoric(t[i], t[j], both, &rule);
                r[i * u + j] = rho;
                r[j * u + i] = rho;
            }
        }
        let r = if u > 1 {
            clip_to_correlation(&r, u, 1e-4)
        } else {
            r
        };
        p.p_corr[m * u * u..(m + 1) * u * u].copy_from_slice(&r);
        // Lag 1.
        let mut phi = 0.0;
        for unit in 0..u {
            let (mut both, mut cnt) = (0usize, 0usize);
            for &d in &win[m] {
                if d + 1 < nd {
                    cnt += 1;
                    if f64::from(xv(d, unit, 0)) < w0 && f64::from(xv(d + 1, unit, 0)) < w0 {
                        both += 1;
                    }
                }
            }
            phi += tetrachoric(t[unit], t[unit], both as f64 / cnt.max(1) as f64, &rule);
        }
        p.p_phi[m] = (phi / u as f64).clamp(0.0, 0.95);
    }

    // 2c. Amount field: correlation of the normal scores of wet-day amounts between units.
    say("amount correlation");
    let mut n_score = vec![f32::NAN; nd * u];
    for d in 0..nd {
        let m = mon[d];
        for unit in 0..u {
            let v = xv(d, unit, 0);
            if f64::from(v) >= w0 {
                n_score[d * u + unit] =
                    norm_inv(empirical_level(&sorted_amounts[unit * 12 + m], v)) as f32;
            }
        }
    }
    for m in 0..12 {
        let mut r = vec![0.0; u * u];
        for i in 0..u {
            r[i * u + i] = 1.0;
        }
        let mut fallback = (0.0, 0usize);
        let mut pending = Vec::new();
        for i in 0..u {
            for j in i + 1..u {
                let (mut sab, mut saa, mut sbb, mut cnt) = (0.0, 0.0, 0.0, 0usize);
                for &d in &win[m] {
                    let (a, b) = (n_score[d * u + i], n_score[d * u + j]);
                    if a.is_finite() && b.is_finite() {
                        let (a, b) = (f64::from(a), f64::from(b));
                        sab += a * b;
                        saa += a * a;
                        sbb += b * b;
                        cnt += 1;
                    }
                }
                if cnt >= 30 {
                    let c = (sab / (saa * sbb).sqrt().max(1e-12)).clamp(-0.999, 0.999);
                    r[i * u + j] = c;
                    r[j * u + i] = c;
                    fallback.0 += c;
                    fallback.1 += 1;
                } else {
                    pending.push((i, j));
                }
            }
        }
        let fill = if fallback.1 > 0 {
            fallback.0 / fallback.1 as f64
        } else {
            0.5
        };
        for (i, j) in pending {
            r[i * u + j] = fill;
            r[j * u + i] = fill;
        }
        let r = if u > 1 {
            clip_to_correlation(&r, u, 1e-4)
        } else {
            r
        };
        p.amount_corr[m * u * u..(m + 1) * u * u].copy_from_slice(&r);
        let (mut num, mut den) = (0.0, 0.0);
        for &d in &win[m] {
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

    // 3a. Weather classes from the basin-mean precipitation, per month window.
    let basin_p: Vec<f64> = (0..nd)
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
    let class_of_day = |d: usize, m: usize| -> usize {
        let v = basin_p[d];
        if v < p.class_dry_mm {
            0
        } else {
            1 + (0..cuts.len())
                .filter(|&k| v >= p.class_thr[m * cuts.len() + k])
                .count()
        }
    };

    // 3b. Other variables: tables and normal scores.
    say("tables of the other variables");
    let z_levels: Vec<f64> = Z_LEVELS.to_vec();
    let mut e = vec![0.0f32; nd * VARS * u];
    for d in 0..nd {
        for unit in 0..u {
            e[(d * VARS) * u + unit] = z_precip[d * u + unit];
        }
    }
    for m in 0..12 {
        let month_days: Vec<usize> = (0..nd).filter(|&d| mon[d] == m).collect();
        let win_class: Vec<usize> = win[m].iter().map(|&d| class_of_day(d, m)).collect();
        for unit in 0..u {
            for k in 0..OTHER {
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
                for c in 0..CLASSES {
                    let sample = if cells[c].len() >= MIN_CELL {
                        &cells[c]
                    } else {
                        &all
                    };
                    let base = p.table_index(unit, k, m, c);
                    for (i, &lvl) in z_levels.iter().enumerate() {
                        p.other_table[base + i] = quantile_sorted(sample, lvl);
                    }
                    for i in 1..Z_N {
                        if p.other_table[base + i] < p.other_table[base + i - 1] {
                            p.other_table[base + i] = p.other_table[base + i - 1];
                        }
                    }
                }
                for &d in &month_days {
                    let val = xv(d, unit, v);
                    let c = class_of_day(d, m);
                    let sample = if cells[c].len() >= MIN_CELL {
                        &cells[c]
                    } else {
                        &all
                    };
                    e[(d * VARS + v) * u + unit] = norm_inv(empirical_level(sample, val)) as f32;
                }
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
                days.iter()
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
                p.other_delta[(m * OTHER + k) * CLASSES + c] = opt.class_lag_weight * coef[1 + c];
                p.other_gamma[(m * OTHER + k) * CLASSES + c] = if c > 0 {
                    opt.class_lag_weight * coef[CLASSES + c]
                } else {
                    0.0
                };
            }
        }
        // Loadings and standardised residuals.
        let mut resid: Vec<Vec<f64>> = Vec::with_capacity(n);
        for k in 0..OTHER {
            for unit in 0..u {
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
                p.other_beta[(m * OTHER + k) * u + unit] = beta;
                let s = (1.0 - beta * beta).sqrt();
                resid.push(
                    col.iter()
                        .zip(&bfac[k])
                        .map(|(x, b)| (x - mu - beta * b) / s)
                        .collect(),
                );
            }
        }
        let mut cov = vec![0.0; n * n];
        for i in 0..n {
            for j in i..n {
                let c: f64 = resid[i]
                    .iter()
                    .zip(&resid[j])
                    .map(|(a, b)| a * b)
                    .sum::<f64>()
                    / nn;
                cov[i * n + j] = c;
                cov[j * n + i] = c;
            }
        }
        let sdv: Vec<f64> = (0..n).map(|i| cov[i * n + i].max(1e-12).sqrt()).collect();
        let mut corr: Vec<f64> = (0..n * n)
            .map(|ij| cov[ij] / (sdv[ij / n] * sdv[ij % n]))
            .collect();
        let mut block = [[0.0; OTHER]; OTHER];
        for ka in 0..OTHER {
            for kb in 0..OTHER {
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
                block[ka][kb] = sum / cnt.max(1) as f64;
            }
        }
        for i in 0..n {
            for j in 0..n {
                corr[i * n + j] = if i == j {
                    1.0
                } else {
                    (1.0 - opt.shrink) * corr[i * n + j] + opt.shrink * block[i / u][j / u]
                };
            }
        }
        p.other_ceps[m * n * n..(m + 1) * n * n].copy_from_slice(&corr);
        for k in 0..OTHER {
            let (mut num, mut den) = (0.0, 0.0);
            for i in 0..days.len() - 1 {
                if days[i + 1] == days[i] + 1 {
                    for unit in 0..u {
                        num += resid[k * u + unit][i] * resid[k * u + unit][i + 1];
                        den += resid[k * u + unit][i].powi(2);
                    }
                }
            }
            p.other_phi_eps[m * OTHER + k] = (num / den.max(1e-12)).clamp(0.0, 0.98);
        }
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
                .map(|d| {
                    (0..u)
                        .map(|unit| f64::from(e[(d * VARS + v) * u + unit]))
                        .sum::<f64>()
                        / u as f64
                })
                .collect()
        })
        .collect();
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

    // 4b. Slow amplitudes by simulation.
    if opt.calibrate_years > 0 {
        say("calibrating the slow components");
        let obs_annual: Vec<f64> = (0..VARS)
            .map(|v| {
                sd(
                    &period_table(first_day, &basin_mean(&raw_x, u, VARS, v, None), v == 0)
                        .annual_values(),
                )
            })
            .collect();
        calibrate_slow(&mut p, &obs_annual, opt);
        say("calibrating the amount coupling");
        let target = mean_site_correlation(&x, u, 0);
        calibrate_coupling(&mut p, target, opt);
        say("done");
    }
    p.check_sizes()?;
    Ok(p)
}

/// Simulates `years` years with the given parameters and returns, per variable, the ratio of
/// simulated to observed variance of the monthly means (average over the 12 months) and of the
/// annual means.
fn variance_ratios(
    params: &WeatherParams,
    obs_annual_sd: &[f64],
    years: usize,
    seed: u64,
    verbose: bool,
) -> (Vec<f64>, Vec<f64>) {
    let t0 = std::time::Instant::now();
    let gen_ = Generator::new(params.clone());
    let t1 = std::time::Instant::now();
    let start = days_from_civil(2001, 1, 1);
    let mut rng = Rng::new(seed);
    let mut state = gen_.stationary_state(start, &mut rng);
    let end = days_from_civil(2001 + years as i64, 1, 1);
    let out = gen_.generate_until(&mut state, end, seed, 7, &GenerateOptions::default());
    if verbose {
        eprintln!(
            "fit:   probe: generator setup {:.2} s, {years} years generated in {:.2} s",
            (t1 - t0).as_secs_f64(),
            t1.elapsed().as_secs_f64()
        );
    }
    let u = params.units;
    let mut monthly = Vec::new();
    let mut annual = Vec::new();
    for v in 0..VARS {
        let series = basin_mean(&out.values, u, VARS, v, None);
        let t = period_table(start, &series, v == 0);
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

fn calibrate_slow(p: &mut WeatherParams, obs_annual_sd: &[f64], opt: &FitOptions) {
    let years = opt.calibrate_years;
    let seed = opt.seed;
    // Solve a linear relation ratio(x) = c0 + c1 x for ratio = 1 from two evaluations.
    let solve = |x1: f64, r1: f64, x2: f64, r2: f64, lo: f64, hi: f64| -> f64 {
        if (r2 - r1).abs() < 1e-9 {
            return x1.clamp(lo, hi);
        }
        (x1 + (1.0 - r1) * (x2 - x1) / (r2 - r1)).clamp(lo, hi)
    };
    let set = |p: &mut WeatherParams, a2: &[f64; VARS], beta: &[f64; VARS]| {
        for v in 0..VARS {
            p.alpha[v] = a2[v].sqrt();
            p.beta[v] = beta[v];
        }
    };
    let mut a2 = [0.0; VARS];
    let mut beta = [0.3; VARS];
    // Stage 1: slow variance share from the monthly means.
    let probe = |p: &mut WeatherParams, a2: &[f64; VARS], beta: &[f64; VARS]| {
        set(p, a2, beta);
        variance_ratios(p, obs_annual_sd, years, seed, opt.verbose)
    };
    let (m1, _) = probe(p, &[0.0; VARS], &beta);
    let (m2, _) = probe(p, &[0.2; VARS], &beta);
    for v in 0..VARS {
        a2[v] = solve(0.0, m1[v], 0.2, m2[v], 0.0, 0.9);
    }
    // Stage 2: long-component share from the annual means.
    let (_, y1) = probe(p, &a2, &[0.0; VARS]);
    let (_, y2) = probe(p, &a2, &[0.6; VARS]);
    for v in 0..VARS {
        beta[v] = solve(0.0, y1[v], 0.6, y2[v], 0.0, 0.95);
    }
    // Stage 3: refine the share with the long component in place.
    let (m3, _) = probe(p, &a2, &beta);
    let bump: [f64; VARS] = std::array::from_fn(|v| (a2[v] + 0.1).min(0.9));
    let (m4, _) = probe(p, &bump, &beta);
    for v in 0..VARS {
        a2[v] = solve(a2[v], m3[v], bump[v], m4[v], 0.0, 0.9);
    }
    set(p, &a2, &beta);
    if opt.verbose {
        let (m, y) = variance_ratios(p, obs_annual_sd, years, seed, false);
        eprintln!(
            "fit: alpha^2 {a2:.3?}\nfit: beta {beta:.3?}\nfit: variance ratio sim/obs monthly {m:.2?} annual {y:.2?}"
        );
    }
}

/// Mean Pearson correlation of the daily values of variable `v` between pairs of units (every
/// third unit, to bound the cost).
pub fn mean_site_correlation(values: &[f32], units: usize, v: usize) -> f64 {
    let days = values.len() / (units * VARS);
    let step = (units / 12).max(1);
    let cols: Vec<Vec<f64>> = (0..units)
        .step_by(step)
        .map(|u| {
            (0..days)
                .map(|d| f64::from(values[(d * units + u) * VARS + v]))
                .collect()
        })
        .collect();
    let (mut sum, mut n) = (0.0, 0usize);
    for i in 0..cols.len() {
        for j in i + 1..cols.len() {
            sum += super::stats::correlation(&cols[i], &cols[j]);
            n += 1;
        }
    }
    sum / n.max(1) as f64
}

/// Bisection on the weight of the occurrence field in the amount score so that the simulated mean
/// inter-unit correlation of daily precipitation matches the observed one (monotone: more weight,
/// more coherent amounts).
fn calibrate_coupling(p: &mut WeatherParams, target: f64, opt: &FitOptions) {
    if p.units < 2 {
        return;
    }
    let years = (opt.calibrate_years / 2).max(20);
    let start = days_from_civil(2001, 1, 1);
    let end = days_from_civil(2001 + years as i64, 1, 1);
    let corr_at = |p: &mut WeatherParams, c: f64| -> f64 {
        p.amount_coupling = c;
        let t0 = std::time::Instant::now();
        let g = Generator::new(p.clone());
        let t1 = std::time::Instant::now();
        let mut rng = Rng::new(opt.seed ^ 0x55);
        let mut state = g.stationary_state(start, &mut rng);
        let out = g.generate_until(&mut state, end, opt.seed, 11, &GenerateOptions::default());
        if opt.verbose {
            eprintln!(
                "fit:   coupling probe: generator setup {:.2} s, {years} years generated in {:.2} s",
                (t1 - t0).as_secs_f64(),
                t1.elapsed().as_secs_f64()
            );
        }
        mean_site_correlation(&out.values, p.units, 0)
    };
    let (mut lo, mut hi) = (0.1, 1.0);
    if corr_at(p, hi) <= target {
        p.amount_coupling = hi;
        return;
    }
    if corr_at(p, lo) >= target {
        p.amount_coupling = lo;
        return;
    }
    for _ in 0..7 {
        let mid = 0.5 * (lo + hi);
        if corr_at(p, mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    p.amount_coupling = 0.5 * (lo + hi);
    if opt.verbose {
        eprintln!(
            "fit: amount coupling {:.2} (target mean site correlation {target:.3})",
            p.amount_coupling
        );
    }
}
