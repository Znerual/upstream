//! The generator: day-by-day multi-site, multi-variable weather from trained parameters.
//!
//! # Model
//!
//! Every variable `v` at every unit `u` has a latent standard normal value, built from a slow
//! basin-wide part and a fast unit-specific part:
//!
//! ```text
//! x[v,u](t) = alpha[v] * S[v](t) + g[v] * f[v,u](t),      g = sqrt(1 - alpha^2)
//! S[v]      = sqrt(1 - beta[v]) * S1[v] + sqrt(beta[v]) * S2[v]
//! S1, S2    : Ornstein-Uhlenbeck processes (daily AR(1), e-folding time tau_short, tau_long),
//!             correlated between the six variables by slow_corr
//! f         : daily vector AR(1) with spatial and cross-variable correlation
//! ```
//!
//! - Precipitation (v = 0): `z = x[0,u]` is the latent field of a censored Gaussian model, the
//!   multi-site occurrence-and-amount scheme of Bardossy and Plate (1992, Water Resources
//!   Research 28, 1247-1259) and Wilks (1998, Journal of Hydrology 210, 178-191). A unit is wet
//!   when `Phi(z) > p_dry(u, month)`. The amount is the quantile of the unit's wet-day amount
//!   distribution at level `Phi(n)`, with the amount score `n = c zeta + sqrt(1 - c^2) omega`:
//!   `zeta = Phi^-1((Phi(z) - p_dry) / (1 - p_dry))` is the exceedance of the occurrence field
//!   (so widespread wet days are heavier) and `omega` an independent spatially correlated
//!   field, because amounts are less coherent between units than occurrence. The amount
//!   distribution is a tabulated body to the 95th percentile and a generalised Pareto tail above
//!   it (Hosking and Wallis 1987).
//! - The other five variables (t_min, t_max, vapour pressure, solar radiation, wind) follow the
//!   multivariate AR(1) approach of Richardson (1981, Water Resources Research 17, 182-190) and
//!   Wilks (1999, Agricultural and Forest Meteorology 96, 85-101): standardised anomalies with
//!   lag-1 persistence and lag-0 cross-correlation between variables and sites. The score of a
//!   unit is `e = beta B + sqrt(1 - beta^2) eps`: a basin-mean factor `B` per variable (persistent,
//!   correlated between variables) plus a local residual `eps` (spatially correlated, less
//!   persistent), so the large-scale anomaly persists for days while neighbouring units differ by
//!   little. Their marginals are conditioned on the weather class of the day (dry, light, moderate,
//!   heavy by basin-mean precipitation), so wet days are cooler with less radiation and more
//!   humidity, and the quantile mapping (Gaussian copula) keeps the non-Gaussian shapes and the
//!   bounds of solar radiation. In the slow/fast split the slow part acts on `B` only.
//! - The slow part gives the generator its low-frequency variability: weather regimes of weeks
//!   (`tau_short`) and anomalies of years (`tau_long`), so that monthly and annual totals vary as
//!   observed and multi-year droughts occur. Slow parts of different variables are correlated.
//!   This follows the idea of modulating a daily generator by a slow state (Katz and Parlange 1993,
//!   Water Resources Research 29, 2335-2344; Hansen and Mavromatis 2001, Journal of Hydrology 250,
//!   87-105; Wilks and Wilby 1999, Progress in Physical Geography 23, 329-357).
//!
//! The parameters hold the total correlations. The fast-part correlations and persistences
//! follow by removing the slow part (see [`Generator::new`]).
//!
//! # Interfaces
//!
//! - [`WeatherState`]: everything needed to continue; clonable; built from the last observed days
//!   with [`WeatherState::from_history`].
//! - [`Generator::generate_season`]: one meteorological season, deterministic in
//!   `(seed, year, season, state)`.
//! - [`ClimateChange`]: warming signal, applied after generation.
//! - [`MonthConditioning`]: monthly large-scale anomalies from an external model.
//!
//! Units: precipitation mm per day, temperature degrees C, vapour pressure kPa, solar radiation
//! MJ per m2 and day, wind at 2 m in m/s (the forcing package units).

use crate::calibrate::Rng;
use crate::climate::DailyWeather;
use crate::pet::saturation_vapour_pressure;

use super::calendar::{
    Season, civil_from_days, decimal_year, month_blend, month_of, year_fraction,
};
use super::change::{ClimateChange, MonthConditioning};
use super::numeric::{
    cholesky_jittered, gpd_excess, gpd_survival, harmonic_basis, lower_mul, norm_cdf, norm_inv,
    norm_pdf,
};
use super::params::{
    CLASSES, HARMONICS, OTHER, P_LEVELS, P_STEP, VARS, WeatherParams, Z_LEVELS, Z_N,
};

/// Index of solar radiation among the other variables: bounded on both sides by its table.
const RADIATION: usize = 3;
/// Level of the precipitation table where the generalised Pareto tail starts.
const TAIL_START: f64 = (P_LEVELS - 1) as f64 * P_STEP;

fn z_levels() -> [f64; Z_N] {
    let mut z = [0.0; Z_N];
    for (k, l) in Z_LEVELS.iter().enumerate() {
        z[k] = norm_inv(*l);
    }
    z
}

/// Evaluates a blended quantile table `tab` (values at the normal scores `zl`) at score `e`;
/// linear between levels and extrapolated beyond with the slope of the outer body.
pub(crate) fn table_value(tab: &[f64; Z_N], zl: &[f64; Z_N], e: f64, bounded: bool) -> f64 {
    let e = e.clamp(-5.5, 5.5);
    if e <= zl[0] {
        if bounded {
            return tab[0];
        }
        let slope = (tab[8] - tab[1]) / (zl[8] - zl[1]);
        return tab[0] + slope.max(0.0) * (e - zl[0]);
    }
    if e >= zl[Z_N - 1] {
        if bounded {
            return tab[Z_N - 1];
        }
        let slope = (tab[15] - tab[8]) / (zl[15] - zl[8]);
        return tab[Z_N - 1] + slope.max(0.0) * (e - zl[Z_N - 1]);
    }
    let k = zl.partition_point(|&z| z <= e) - 1;
    let f = (e - zl[k]) / (zl[k + 1] - zl[k]);
    tab[k] + f * (tab[k + 1] - tab[k])
}

/// Inverse of [`table_value`]: the normal score of value `x`.
pub(crate) fn table_score(tab: &[f64; Z_N], zl: &[f64; Z_N], x: f64, bounded: bool) -> f64 {
    if x <= tab[0] {
        if bounded {
            return zl[0];
        }
        let slope = (tab[8] - tab[1]) / (zl[8] - zl[1]);
        return if slope > 1e-9 {
            zl[0] + (x - tab[0]) / slope
        } else {
            zl[0]
        }
        .max(-5.5);
    }
    if x >= tab[Z_N - 1] {
        if bounded {
            return zl[Z_N - 1];
        }
        let slope = (tab[15] - tab[8]) / (zl[15] - zl[8]);
        return if slope > 1e-9 {
            zl[Z_N - 1] + (x - tab[Z_N - 1]) / slope
        } else {
            zl[Z_N - 1]
        }
        .min(5.5);
    }
    // First and last segment that bracket x: the midpoint when the table is flat there.
    let k_hi = tab.partition_point(|&v| v < x); // first index with tab >= x
    let k_lo = tab.partition_point(|&v| v <= x); // first index with tab > x
    if k_lo > k_hi {
        // x equals tab[k_hi..k_lo]: a flat part; take the middle score.
        return 0.5 * (zl[k_hi] + zl[k_lo - 1]);
    }
    let k = k_hi - 1;
    let f = (x - tab[k]) / (tab[k + 1] - tab[k]);
    zl[k] + f * (zl[k + 1] - zl[k])
}

/// State of the generator between days.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherState {
    /// First day that has not been generated yet (days since 1970-01-01).
    pub next_day: i64,
    /// Short slow component per variable.
    pub slow_short: [f64; VARS],
    /// Long slow component per variable.
    pub slow_long: [f64; VARS],
    /// Fast latent precipitation (occurrence) field per unit.
    pub fast_precip: Vec<f64>,
    /// Independent part of the amount score per unit.
    pub fast_amount: Vec<f64>,
    /// Fast basin-mean factor of each other variable.
    pub fast_factor: [f64; OTHER],
    /// Local residual of the other variables, index `other * units + unit`.
    pub fast_resid: Vec<f64>,
    /// Weather class of the last generated day.
    pub last_class: usize,
}

/// Options of a generation call.
#[derive(Clone, Copy, Debug, Default)]
pub struct GenerateOptions<'a> {
    pub climate: Option<&'a ClimateChange>,
    pub conditioning: &'a [MonthConditioning],
}

/// Generated weather of a stretch of days.
#[derive(Clone, Debug, PartialEq)]
pub struct Generated {
    pub first_day: i64,
    pub days: usize,
    pub units: usize,
    /// `days x units x 6` in forcing package order.
    pub values: Vec<f32>,
}

/// A generator derived from trained parameters.
#[derive(Clone, Debug)]
pub struct Generator {
    pub params: WeatherParams,
    l_slow: Vec<f64>,
    phi_short: f64,
    phi_long: f64,
    g: [f64; VARS],
    phi_p: [f64; 12],
    l_p: Vec<Vec<f64>>,
    phi_a: [f64; 12],
    l_a: Vec<Vec<f64>>,
    phi_bf: Vec<[f64; OTHER]>,
    l_b: Vec<Vec<f64>>,
    phi_eps: Vec<[f64; OTHER]>,
    l_eps: Vec<Vec<f64>>,
    zl: [f64; Z_N],
}

/// `a * (1 - phi_i phi_j)` for a correlation matrix whose index `i` belongs to variable `var(i)`.
fn innovation_matrix(corr: &[f64], n: usize, phi: impl Fn(usize) -> f64) -> Vec<f64> {
    let mut sigma = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            sigma[i * n + j] = corr[i * n + j] * (1.0 - phi(i) * phi(j));
        }
    }
    for i in 0..n {
        for j in 0..i {
            let s = 0.5 * (sigma[i * n + j] + sigma[j * n + i]);
            sigma[i * n + j] = s;
            sigma[j * n + i] = s;
        }
    }
    sigma
}

impl Generator {
    /// Derives the fast-part constants from the total correlations by removing the slow part.
    ///
    /// For the basin factors of variables `a`, `b`: `C_total = c_ab alpha_a alpha_b + g_a g_b C_fast`
    /// with `c_ab` the slow correlation, and the lag-1 autocorrelation
    /// `phi_total = alpha^2 phi_slow + g^2 phi_fast`. The innovation covariance of an AR(1) with
    /// persistence `phi_i` and stationary correlation `C` is `C_ij (1 - phi_i phi_j)`. Matrices that
    /// are not positive definite after the subtraction get a small diagonal jitter.
    pub fn new(params: WeatherParams) -> Self {
        let u = params.units;
        let n = OTHER * u;
        let phi_short = (-1.0 / params.tau_short_days).exp();
        let phi_long = (-1.0 / params.tau_long_days).exp();
        let l_slow = cholesky_jittered(&params.slow_corr, VARS);
        let g: [f64; VARS] =
            std::array::from_fn(|v| (1.0 - params.alpha[v].powi(2)).max(1e-6).sqrt());
        let slow_lag = |v: usize| (1.0 - params.beta[v]) * phi_short + params.beta[v] * phi_long;
        let slow_cov = |a: usize, b: usize| {
            params.slow_corr[a * VARS + b]
                * (((1.0 - params.beta[a]) * (1.0 - params.beta[b])).sqrt()
                    + (params.beta[a] * params.beta[b]).sqrt())
        };

        let mut phi_p = [0.0; 12];
        let mut phi_a = [0.0; 12];
        let (mut l_p, mut l_a, mut l_b, mut l_eps) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut phi_bf, mut phi_eps) = (Vec::new(), Vec::new());
        for m in 0..12 {
            // Precipitation occurrence field.
            let a2 = params.alpha[0].powi(2) * slow_cov(0, 0);
            phi_p[m] = ((params.p_phi[m] - params.alpha[0].powi(2) * slow_lag(0)) / g[0].powi(2))
                .clamp(0.0, 0.98);
            let src = &params.p_corr[m * u * u..(m + 1) * u * u];
            let mut r: Vec<f64> = src.iter().map(|c| (c - a2) / g[0].powi(2)).collect();
            for i in 0..u {
                r[i * u + i] = 1.0;
            }
            l_p.push(cholesky_jittered(&r, u));
            // Amount field.
            phi_a[m] = params.amount_phi[m].clamp(0.0, 0.98);
            l_a.push(cholesky_jittered(
                &params.amount_corr[m * u * u..(m + 1) * u * u],
                u,
            ));
            // Basin factors of the other variables.
            let phi_tot = &params.other_phi_b[m * OTHER..(m + 1) * OTHER];
            let ph: [f64; OTHER] = std::array::from_fn(|k| {
                ((phi_tot[k] - params.alpha[k + 1].powi(2) * slow_lag(k + 1)) / g[k + 1].powi(2))
                    .clamp(0.0, 0.98)
            });
            let cb = &params.other_cb[m * OTHER * OTHER..(m + 1) * OTHER * OTHER];
            let mut cf = vec![0.0; OTHER * OTHER];
            for a in 0..OTHER {
                for b in 0..OTHER {
                    cf[a * OTHER + b] = if a == b {
                        1.0
                    } else {
                        ((cb[a * OTHER + b]
                            - params.alpha[a + 1] * params.alpha[b + 1] * slow_cov(a + 1, b + 1))
                            / (g[a + 1] * g[b + 1]))
                            .clamp(-0.999, 0.999)
                    };
                }
            }
            l_b.push(cholesky_jittered(
                &innovation_matrix(&cf, OTHER, |i| ph[i]),
                OTHER,
            ));
            phi_bf.push(ph);
            // Local residuals.
            let pe: [f64; OTHER] =
                std::array::from_fn(|k| params.other_phi_eps[m * OTHER + k].clamp(0.0, 0.98));
            let ce = &params.other_ceps[m * n * n..(m + 1) * n * n];
            l_eps.push(cholesky_jittered(
                &innovation_matrix(ce, n, |i| pe[i / u]),
                n,
            ));
            phi_eps.push(pe);
        }
        Self {
            params,
            l_slow,
            phi_short,
            phi_long,
            g,
            phi_p,
            l_p,
            phi_a,
            l_a,
            phi_bf,
            l_b,
            phi_eps,
            l_eps,
            zl: z_levels(),
        }
    }

    pub fn units(&self) -> usize {
        self.params.units
    }

    /// Converts a monthly anomaly of the basin mean into a conditioning score: kelvin or
    /// physical units for variables 1-5, mm of monthly total for precipitation (variable 0).
    pub fn anomaly_to_score(&self, variable: usize, month: u8, anomaly: f64) -> f64 {
        anomaly / self.params.clim_sd[variable * 12 + usize::from(month - 1)].max(1e-9)
    }

    fn precip_quantile(&self, u: usize, blend: (usize, usize, f64), q: f64) -> f64 {
        let (m0, m1, w) = blend;
        let at = |m: usize| -> f64 {
            let row = self.params.row(u, m);
            let tab = &self.params.p_amount[row * P_LEVELS..(row + 1) * P_LEVELS];
            if q < TAIL_START {
                let pos = q / P_STEP;
                let k = (pos.floor() as usize).min(P_LEVELS - 2);
                let f = pos - k as f64;
                tab[k] * (1.0 - f) + tab[k + 1] * f
            } else {
                let sigma = self.params.p_tail[row * 2];
                let xi = self.params.p_tail[row * 2 + 1];
                tab[P_LEVELS - 1] + gpd_excess(sigma, xi, (1.0 - q) / (1.0 - TAIL_START))
            }
        };
        ((1.0 - w) * at(m0) + w * at(m1)).min(self.params.precip_max_mm)
    }

    fn dry_probability(&self, u: usize, blend: (usize, usize, f64), wet_change: f64) -> f64 {
        let (m0, m1, w) = blend;
        let p = (1.0 - w) * self.params.p_dry[u * 12 + m0] + w * self.params.p_dry[u * 12 + m1];
        if wet_change == 0.0 {
            p
        } else {
            (1.0 - (1.0 - p) * (1.0 + wet_change).max(0.0)).clamp(0.01, 0.99)
        }
    }

    /// Weather class of a day from the basin-mean precipitation.
    fn class_of(&self, blend: (usize, usize, f64), basin_mean_mm: f64) -> usize {
        let (m0, m1, w) = blend;
        if basin_mean_mm < self.params.class_dry_mm {
            return 0;
        }
        let n = CLASSES - 2;
        let thr = |k: usize| {
            (1.0 - w) * self.params.class_thr[m0 * n + k] + w * self.params.class_thr[m1 * n + k]
        };
        1 + (0..n).filter(|&k| basin_mean_mm >= thr(k)).count()
    }

    fn other_table_blend(
        &self,
        u: usize,
        k: usize,
        blend: (usize, usize, f64),
        class: usize,
    ) -> [f64; Z_N] {
        let (m0, m1, w) = blend;
        let a = self.params.table_index(u, k, m0, class);
        let b = self.params.table_index(u, k, m1, class);
        std::array::from_fn(|i| {
            (1.0 - w) * self.params.other_table[a + i] + w * self.params.other_table[b + i]
        })
    }

    /// Smooth seasonal mean of other variable `k` at `unit` for a basis vector of the day.
    fn seasonal(&self, unit: usize, k: usize, basis: &[f64; HARMONICS]) -> f64 {
        let base = (unit * OTHER + k) * HARMONICS;
        (0..HARMONICS)
            .map(|a| self.params.seasonal_mean[base + a] * basis[a])
            .sum()
    }

    fn loading(&self, blend: (usize, usize, f64), k: usize, unit: usize) -> f64 {
        let (m0, m1, w) = blend;
        let u = self.units();
        let at = |m: usize| self.params.other_beta[(m * OTHER + k) * u + unit];
        (1.0 - w) * at(m0) + w * at(m1)
    }

    /// A state drawn approximately from the stationary distribution of the fast and slow parts.
    pub fn stationary_state(&self, next_day: i64, rng: &mut Rng) -> WeatherState {
        let u = self.units();
        let n = OTHER * u;
        let m = super::calendar::month_of(next_day);
        let slow = |rng: &mut Rng| {
            let z: [f64; VARS] = std::array::from_fn(|_| rng.normal());
            let mut c = [0.0; VARS];
            lower_mul(&self.l_slow, VARS, &z, &mut c);
            c
        };
        let slow_short = slow(rng);
        let slow_long = slow(rng);
        let mut draw = |l: &[f64], n: usize, phi: &dyn Fn(usize) -> f64| {
            let eps: Vec<f64> = (0..n).map(|_| rng.normal()).collect();
            let mut y = vec![0.0; n];
            lower_mul(l, n, &eps, &mut y);
            for (i, v) in y.iter_mut().enumerate() {
                *v /= (1.0 - phi(i).powi(2)).sqrt();
            }
            y
        };
        let fast_precip = draw(&self.l_p[m], u, &|_| 0.0);
        let fast_amount = draw(&self.l_a[m], u, &|_| 0.0);
        let fb = draw(&self.l_b[m], OTHER, &|i| self.phi_bf[m][i]);
        let fast_resid = draw(&self.l_eps[m], n, &|i| self.phi_eps[m][i / u]);
        WeatherState {
            next_day,
            slow_short,
            slow_long,
            fast_precip,
            fast_amount,
            fast_factor: std::array::from_fn(|k| fb[k]),
            fast_resid,
            last_class: 1,
        }
    }

    /// Builds the state at the end of an observed history: the last days of a forcing package
    /// (`days x units x 6`, the days ending the day before `next_day`) are converted to latent
    /// values with the trained tables, the slow parts start from the standardised means of the
    /// last 30 and 365 days (shrunk by `shrink`) and the fast parts from the last day's
    /// residuals. The trend removed in training is removed from the history first.
    pub fn from_history(
        &self,
        next_day: i64,
        values: &[f32],
        shrink: f64,
    ) -> Result<WeatherState, String> {
        let u = self.units();
        let per_day = u * VARS;
        if values.is_empty() || !values.len().is_multiple_of(per_day) {
            return Err("history size does not match the units".into());
        }
        let days = values.len() / per_day;
        let first = next_day - days as i64;
        // Latent values of every history day: [day][variable][unit]; variable 0 is the
        // precipitation score, the others are normal scores of the class-conditional tables.
        let mut latent = vec![0.0; days * VARS * u];
        for d in 0..days {
            let day = first + d as i64;
            let blend = month_blend(day);
            let t_years = decimal_year(day) - self.params.reference_year;
            let basis = harmonic_basis(year_fraction(day));
            let bm: f64 = (0..u)
                .map(|unit| f64::from(values[d * per_day + unit * VARS]))
                .sum::<f64>()
                / u as f64;
            let class = self.class_of(blend, bm);
            let lat = &mut latent[d * VARS * u..(d + 1) * VARS * u];
            for unit in 0..u {
                let x = |v: usize| f64::from(values[d * per_day + unit * VARS + v]);
                let p_dry = self.dry_probability(unit, blend, 0.0);
                lat[unit] = if x(0) < self.params.wet_threshold_mm {
                    let t = norm_inv(p_dry);
                    -norm_pdf(t) / norm_cdf(t).max(1e-12)
                } else {
                    norm_inv(p_dry + self.precip_level(unit, blend, x(0)) * (1.0 - p_dry))
                };
                for k in 0..OTHER {
                    let v = k + 1;
                    let mut val = x(v) - self.seasonal(unit, k, &basis);
                    if super::params::DETREND[v] {
                        val -= self.params.trend_per_year[v] * t_years;
                    }
                    let tab = self.other_table_blend(unit, k, blend, class);
                    lat[v * u + unit] = table_score(&tab, &self.zl, val, k == RADIATION);
                }
            }
        }
        let mean_over = |v: usize, n: usize| -> f64 {
            let n = n.min(days);
            let mut s = 0.0;
            for d in days - n..days {
                for unit in 0..u {
                    s += latent[(d * VARS + v) * u + unit];
                }
            }
            s / (n * u) as f64
        };
        let slow = |len: usize, scale: &[f64; VARS]| -> [f64; VARS] {
            std::array::from_fn(|v| {
                (shrink * mean_over(v, len) / scale[v].max(1e-6)).clamp(-2.5, 2.5)
            })
        };
        let slow_short = slow(30, &self.params.mean_std_30);
        let slow_long = slow(365, &self.params.mean_std_365);
        let last = days - 1;
        let blend = month_blend(next_day - 1);
        let m = month_of(next_day - 1);
        let s_of = |v: usize| {
            self.params.alpha[v]
                * ((1.0 - self.params.beta[v]).sqrt() * slow_short[v]
                    + self.params.beta[v].sqrt() * slow_long[v])
        };
        let fast_precip = (0..u)
            .map(|i| ((latent[last * VARS * u + i] - s_of(0)) / self.g[0]).clamp(-4.0, 4.0))
            .collect();
        let mut fast_factor = [0.0; OTHER];
        let mut fast_resid = vec![0.0; OTHER * u];
        for k in 0..OTHER {
            let mean_e = (0..u)
                .map(|i| latent[(last * VARS + k + 1) * u + i])
                .sum::<f64>()
                / u as f64;
            let b_total =
                (mean_e / self.params.other_sigma_b[m * OTHER + k].max(1e-6)).clamp(-4.0, 4.0);
            fast_factor[k] = ((b_total - s_of(k + 1)) / self.g[k + 1]).clamp(-4.0, 4.0);
            for i in 0..u {
                let beta = self.loading(blend, k, i);
                let s = (1.0 - beta * beta).max(1e-4).sqrt();
                fast_resid[k * u + i] =
                    ((latent[(last * VARS + k + 1) * u + i] - beta * b_total) / s).clamp(-4.0, 4.0);
            }
        }
        Ok(WeatherState {
            next_day,
            slow_short,
            slow_long,
            fast_precip,
            fast_amount: vec![0.0; u],
            fast_factor,
            fast_resid,
            last_class: self.class_of(
                blend,
                (0..u)
                    .map(|i| f64::from(values[last * per_day + i * VARS]))
                    .sum::<f64>()
                    / u as f64,
            ),
        })
    }

    /// Non-exceedance level of a wet-day amount (inverse of `precip_quantile`).
    fn precip_level(&self, u: usize, blend: (usize, usize, f64), x: f64) -> f64 {
        let (m0, m1, w) = blend;
        let mut tab = [0.0; P_LEVELS];
        let (mut sigma, mut xi) = (0.0, 0.0);
        for m in [m0, m1] {
            let wt = if m == m0 { 1.0 - w } else { w };
            let row = self.params.row(u, m);
            for (k, t) in tab.iter_mut().enumerate() {
                *t += wt * self.params.p_amount[row * P_LEVELS + k];
            }
            sigma += wt * self.params.p_tail[row * 2];
            xi += wt * self.params.p_tail[row * 2 + 1];
        }
        let top = tab[P_LEVELS - 1];
        if x >= top {
            let s = gpd_survival(sigma, xi, x - top);
            return (1.0 - s * (1.0 - TAIL_START)).min(1.0 - 1e-9);
        }
        let k = tab.partition_point(|&v| v < x);
        if k == 0 {
            return 0.0;
        }
        let f = (x - tab[k - 1]) / (tab[k] - tab[k - 1]).max(1e-12);
        ((k - 1) as f64 + f) * P_STEP
    }

    /// Advances the state by one day and writes `units x 6` values to `out`.
    pub fn step(
        &self,
        state: &mut WeatherState,
        rng: &mut Rng,
        opts: &GenerateOptions<'_>,
        out: &mut [f32],
    ) {
        let u = self.units();
        let n = OTHER * u;
        let day = state.next_day;
        let blend = month_blend(day);
        let (_, month1, _) = civil_from_days(day);
        let m = (month1 - 1) as usize;
        let params = &self.params;

        // Slow parts.
        for (phi, comp) in [
            (self.phi_short, &mut state.slow_short),
            (self.phi_long, &mut state.slow_long),
        ] {
            let z: [f64; VARS] = std::array::from_fn(|_| rng.normal());
            let mut c = [0.0; VARS];
            lower_mul(&self.l_slow, VARS, &z, &mut c);
            let amp = (1.0 - phi * phi).sqrt();
            for v in 0..VARS {
                comp[v] = phi * comp[v] + amp * c[v];
            }
        }
        let cond = MonthConditioning::lookup(opts.conditioning, day);
        let mut g = self.g;
        let mut s = [0.0; VARS];
        for v in 0..VARS {
            let own = params.alpha[v]
                * ((1.0 - params.beta[v]).sqrt() * state.slow_short[v]
                    + params.beta[v].sqrt() * state.slow_long[v]);
            s[v] = match cond.and_then(|c| c[v]) {
                Some(score) => {
                    let x = (score * params.mean_std_30[v]).clamp(-0.95, 0.95);
                    g[v] = (1.0 - x * x).max(0.05).sqrt();
                    x
                }
                None => own,
            };
        }

        // Fast fields: occurrence, amount, basin factors, local residuals.
        let ar1 = |field: &mut [f64], l: &[f64], phi: &dyn Fn(usize) -> f64, rng: &mut Rng| {
            let len = field.len();
            let eps: Vec<f64> = (0..len).map(|_| rng.normal()).collect();
            let mut inn = vec![0.0; len];
            lower_mul(l, len, &eps, &mut inn);
            for i in 0..len {
                field[i] = phi(i) * field[i] + inn[i];
            }
        };
        // The occurrence and amount fields hold the correlation factor of the stationary field,
        // so their innovations are scaled by sqrt(1 - phi^2).
        for (field, l, phi) in [
            (&mut state.fast_precip, &self.l_p[m], self.phi_p[m]),
            (&mut state.fast_amount, &self.l_a[m], self.phi_a[m]),
        ] {
            let amp = (1.0 - phi * phi).sqrt();
            let len = field.len();
            let eps: Vec<f64> = (0..len).map(|_| rng.normal()).collect();
            let mut inn = vec![0.0; len];
            lower_mul(l, len, &eps, &mut inn);
            for i in 0..len {
                field[i] = phi * field[i] + amp * inn[i];
            }
        }
        ar1(
            &mut state.fast_resid,
            &self.l_eps[m],
            &|i| self.phi_eps[m][i / u],
            rng,
        );
        debug_assert_eq!(state.fast_resid.len(), n);

        let (warming, pgw_wet) = match opts.climate {
            Some(c) => (
                c.warming_at(day),
                c.wet_day_change_per_k[m] * c.warming_at(day),
            ),
            None => (0.0, 0.0),
        };
        // Precipitation of every unit.
        let c = params.amount_coupling;
        let mut precip = vec![0.0; u];
        for unit in 0..u {
            let z = s[0] + g[0] * state.fast_precip[unit];
            let pz = norm_cdf(z);
            let p_dry = self.dry_probability(unit, blend, pgw_wet);
            if pz > p_dry {
                let q = ((pz - p_dry) / (1.0 - p_dry)).clamp(1e-9, 1.0 - 1e-9);
                let n_score =
                    c * norm_inv(q) + (1.0 - c * c).max(0.0).sqrt() * state.fast_amount[unit];
                let q2 = norm_cdf(n_score).clamp(0.0, 1.0 - 1e-12);
                precip[unit] = self
                    .precip_quantile(unit, blend, q2)
                    .max(params.wet_threshold_mm);
            }
        }
        let basin_mean = precip.iter().sum::<f64>() / u as f64;
        let class = self.class_of(blend, basin_mean);

        {
            // Basin factors: AR(1) with the effect of yesterday's and today's weather class.
            let eps: Vec<f64> = (0..OTHER).map(|_| rng.normal()).collect();
            let mut inn = vec![0.0; OTHER];
            lower_mul(&self.l_b[m], OTHER, &eps, &mut inn);
            for k in 0..OTHER {
                let ix = (m * OTHER + k) * CLASSES;
                let delta = (params.other_delta[ix + state.last_class]
                    + params.other_gamma[ix + class])
                    / self.g[k + 1];
                state.fast_factor[k] = self.phi_bf[m][k] * state.fast_factor[k]
                    + delta
                    + params.other_resid_scale[m * OTHER + k] * inn[k];
            }
        }

        let basis = harmonic_basis(year_fraction(day));
        for unit in 0..u {
            let mut vals = [0.0; OTHER];
            for k in 0..OTHER {
                let b = s[k + 1] + g[k + 1] * state.fast_factor[k];
                let beta = self.loading(blend, k, unit);
                let e =
                    beta * b + (1.0 - beta * beta).max(0.0).sqrt() * state.fast_resid[k * u + unit];
                let tab = self.other_table_blend(unit, k, blend, class);
                vals[k] =
                    table_value(&tab, &self.zl, e, k == RADIATION) + self.seasonal(unit, k, &basis);
            }
            let [mut t_min, mut t_max, mut ea, mut rs, mut wind] = vals;
            if t_max - t_min < params.min_dtr_k {
                let mid = 0.5 * (t_max + t_min);
                t_min = mid - 0.5 * params.min_dtr_k;
                t_max = mid + 0.5 * params.min_dtr_k;
            }
            let es = 0.5 * (saturation_vapour_pressure(t_min) + saturation_vapour_pressure(t_max));
            ea = ea.clamp(0.02, es);
            rs = rs.max(0.05);
            wind = wind.max(0.1);
            let mut w = DailyWeather {
                precipitation_mm: precip[unit],
                t_min_c: t_min,
                t_max_c: t_max,
                vapour_pressure_kpa: ea,
                solar_radiation_mj: rs,
                wind_2m_ms: wind,
                pressure_kpa: 0.0,
            };
            if let Some(cc) = opts.climate
                && warming != 0.0
            {
                w = cc.pattern(unit).apply(&w, month1 as u8, warming);
            }
            let o = &mut out[unit * VARS..(unit + 1) * VARS];
            o[0] = w.precipitation_mm as f32;
            o[1] = w.t_min_c as f32;
            o[2] = w.t_max_c as f32;
            o[3] = w.vapour_pressure_kpa as f32;
            o[4] = w.solar_radiation_mj as f32;
            o[5] = w.wind_2m_ms as f32;
        }
        state.last_class = class;
        state.next_day += 1;
    }

    /// Generates the days from `state.next_day` up to (excluding) `end_day` with a random stream
    /// derived from `(seed, stream)`.
    pub fn generate_until(
        &self,
        state: &mut WeatherState,
        end_day: i64,
        seed: u64,
        stream: u64,
        opts: &GenerateOptions<'_>,
    ) -> Generated {
        let first_day = state.next_day;
        let days = (end_day - first_day).max(0) as usize;
        let u = self.units();
        let mut rng = Rng::new(mix_seed(seed, stream));
        let mut values = vec![0.0f32; days * u * VARS];
        for d in 0..days {
            self.step(
                state,
                &mut rng,
                opts,
                &mut values[d * u * VARS..(d + 1) * u * VARS],
            );
        }
        Generated {
            first_day,
            days,
            units: u,
            values,
        }
    }

    /// Generates one meteorological season. The result depends only on `seed`, the season and
    /// the state passed in, so a season shown once can always be regenerated identically and
    /// previews can run on a clone of the state. If the state is already inside the season (the
    /// first season after the record), only the remaining days are generated.
    pub fn generate_season(
        &self,
        state: &mut WeatherState,
        year: i64,
        season: Season,
        seed: u64,
        opts: &GenerateOptions<'_>,
    ) -> Result<Generated, String> {
        let (start, end) = season.days(year);
        if state.next_day < start {
            return Err(format!(
                "state is at day {}, season starts at day {start}",
                state.next_day
            ));
        }
        if state.next_day >= end {
            return Err("the season has already been generated".into());
        }
        Ok(self.generate_until(
            state,
            end,
            seed,
            year as u64 * 4 + season.index() as u64,
            opts,
        ))
    }
}

/// Mixes a seed and a stream index into a generator seed (SplitMix64 finaliser).
pub fn mix_seed(seed: u64, stream: u64) -> u64 {
    let mut z = seed ^ stream.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
