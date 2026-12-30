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

use std::sync::Arc;

use rayon::prelude::*;

use crate::calibrate::Rng;
use crate::climate::DailyWeather;
use crate::pet::saturation_vapour_pressure;

use super::calendar::{
    Season, civil_from_days, decimal_year, month_blend, month_of, year_fraction,
};
use super::change::{ClimateChange, MonthConditioning};
use super::factor::FieldFactor;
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
pub(crate) fn table_value(
    tab: impl Fn(usize) -> f64,
    zl: &[f64; Z_N],
    e: f64,
    bounded: bool,
) -> f64 {
    let e = e.clamp(-5.5, 5.5);
    if e <= zl[0] {
        if bounded {
            return tab(0);
        }
        let slope = (tab(8) - tab(1)) / (zl[8] - zl[1]);
        return tab(0) + slope.max(0.0) * (e - zl[0]);
    }
    if e >= zl[Z_N - 1] {
        if bounded {
            return tab(Z_N - 1);
        }
        let slope = (tab(15) - tab(8)) / (zl[15] - zl[8]);
        return tab(Z_N - 1) + slope.max(0.0) * (e - zl[Z_N - 1]);
    }
    let k = zl.partition_point(|&z| z <= e) - 1;
    let f = (e - zl[k]) / (zl[k + 1] - zl[k]);
    tab(k) + f * (tab(k + 1) - tab(k))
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
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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

/// Persistence and innovation factor of the local residual field of the other variables, per
/// month: the largest part of a generator (`(5 units)^2` per month) and independent of the slow
/// amplitudes.
#[derive(Clone, Debug)]
pub struct ResidualFactor {
    phi_eps: Vec<[f64; OTHER]>,
    l_eps: Arc<Vec<FieldFactor>>,
}

impl ResidualFactor {
    /// Factorises the residual field of `params` (`other_ceps`, `other_phi_eps`). Months run one
    /// after the other (each factorisation is parallel inside), which bounds the memory to one
    /// month of temporaries.
    pub fn new(params: &WeatherParams) -> Self {
        let u = params.units;
        let n = OTHER * u;
        let mut phi_eps = Vec::with_capacity(12);
        let mut l_eps = Vec::with_capacity(12);
        for m in 0..12 {
            let pe: [f64; OTHER] =
                std::array::from_fn(|k| params.other_phi_eps[m * OTHER + k].clamp(0.0, 0.98));
            let ce = &params.other_ceps[m * n * n..(m + 1) * n * n];
            l_eps.push(FieldFactor::Cholesky {
                n,
                l: cholesky_jittered(&innovation_matrix(ce, n, |i| pe[i / u]), n),
            });
            phi_eps.push(pe);
        }
        Self {
            phi_eps,
            l_eps: Arc::new(l_eps),
        }
    }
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
    l_p: Vec<FieldFactor>,
    phi_a: [f64; 12],
    l_a: Arc<Vec<FieldFactor>>,
    phi_bf: Vec<[f64; OTHER]>,
    l_b: Vec<Vec<f64>>,
    phi_eps: Vec<[f64; OTHER]>,
    l_eps: Arc<Vec<FieldFactor>>,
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
        let residual = ResidualFactor::new(&params);
        Self::with_residual_factor(params, residual)
    }

    /// [`Generator::new`] with the factor of the residual field computed beforehand (by
    /// [`ResidualFactor::new`] from the same parameters); the fit computes it while other work
    /// runs.
    pub fn with_residual_factor(params: WeatherParams, residual: ResidualFactor) -> Self {
        let u = params.units;
        let phi_short = (-1.0 / params.tau_short_days).exp();
        let phi_long = (-1.0 / params.tau_long_days).exp();
        // The amount field does not depend on the slow amplitudes either.
        let mut phi_a = [0.0; 12];
        let mut l_a = Vec::with_capacity(12);
        for m in 0..12 {
            phi_a[m] = params.amount_phi[m].clamp(0.0, 0.98);
            l_a.push(FieldFactor::Cholesky {
                n: u,
                l: cholesky_jittered(&params.amount_corr[m * u * u..(m + 1) * u * u], u),
            });
        }
        let ResidualFactor { phi_eps, l_eps } = residual;
        let mut generator = Self {
            params,
            l_slow: Vec::new(),
            phi_short,
            phi_long,
            g: [1.0; VARS],
            phi_p: [0.0; 12],
            l_p: Vec::new(),
            phi_a,
            l_a: Arc::new(l_a),
            phi_bf: Vec::new(),
            l_b: Vec::new(),
            phi_eps,
            l_eps,
            zl: z_levels(),
        };
        generator.derive_slow_parts();
        generator
    }

    /// A generator from its stored factors (the compact form, `weather::binary`): `params`
    /// without the correlation matrices, and the occurrence, amount and residual factors of the
    /// twelve months. The occurrence factors already contain the removal of the slow part, so
    /// [`Self::set_slow`] is not available for such a generator.
    pub fn from_factors(
        params: WeatherParams,
        l_p: Vec<FieldFactor>,
        l_a: Vec<FieldFactor>,
        l_eps: Vec<FieldFactor>,
    ) -> Result<Self, String> {
        let u = params.units;
        for (name, f, n) in [
            ("occurrence", &l_p, u),
            ("amount", &l_a, u),
            ("residual", &l_eps, OTHER * u),
        ] {
            if f.len() != 12 {
                return Err(format!("{name} field: {} months, expected 12", f.len()));
            }
            if f.iter()
                .any(|x| x.n() != n || x.extra_deviates() != f[0].extra_deviates())
            {
                return Err(format!(
                    "{name} field: every month needs {n} elements and the same form"
                ));
            }
        }
        if !params.p_corr.is_empty() {
            return Err("from_factors expects parameters without the correlation matrices".into());
        }
        let phi_a: [f64; 12] = std::array::from_fn(|m| params.amount_phi[m].clamp(0.0, 0.98));
        let phi_eps: Vec<[f64; OTHER]> = (0..12)
            .map(|m| std::array::from_fn(|k| params.other_phi_eps[m * OTHER + k].clamp(0.0, 0.98)))
            .collect();
        let mut generator = Self {
            phi_short: (-1.0 / params.tau_short_days).exp(),
            phi_long: (-1.0 / params.tau_long_days).exp(),
            params,
            l_slow: Vec::new(),
            g: [1.0; VARS],
            phi_p: [0.0; 12],
            l_p,
            phi_a,
            l_a: Arc::new(l_a),
            phi_bf: Vec::new(),
            l_b: Vec::new(),
            phi_eps,
            l_eps: Arc::new(l_eps),
            zl: z_levels(),
        };
        generator.derive_slow_parts();
        Ok(generator)
    }

    /// The occurrence, amount and residual factors of the twelve months.
    pub fn factors(&self) -> (&[FieldFactor], &[FieldFactor], &[FieldFactor]) {
        (&self.l_p, &self.l_a, &self.l_eps)
    }

    /// Replaces the residual factors by their low-rank form with `rank` components and a nugget
    /// ([`FieldFactor::low_rank`]). Returns the share of the residual variance carried by the
    /// components, per month.
    pub fn compact_residual(&mut self, rank: usize, seed: u64) -> Vec<f64> {
        let (factors, shares): (Vec<FieldFactor>, Vec<f64>) = self
            .l_eps
            .iter()
            .enumerate()
            .map(|(m, f)| f.low_rank(rank, mix_seed(seed, m as u64)))
            .unzip();
        self.l_eps = Arc::new(factors);
        shares
    }

    /// Replaces the residual factors by their nearest-neighbour form with at most `m`
    /// neighbours per element ([`FieldFactor::sparse`]).
    pub fn compact_residual_sparse(&mut self, m: usize) {
        let factors: Vec<FieldFactor> = self.l_eps.iter().map(|f| f.sparse(m)).collect();
        self.l_eps = Arc::new(factors);
    }

    /// Drops the correlation matrices from the parameters (after the factors are built they
    /// are not needed for generating, and they are the largest part of a large region).
    pub fn drop_matrices(&mut self) {
        if self.params.p_corr.is_empty() {
            return;
        }
        self.params.p_corr = Vec::new();
        self.params.amount_corr = Vec::new();
        self.params.other_ceps = Vec::new();
    }

    /// Sets the slow amplitudes `alpha` and long shares `beta` and re-derives the parts of the
    /// generator that depend on them. The result equals `Generator::new` of the changed
    /// parameters, but the factor of the residual field (the expensive part, independent of
    /// the slow components) is kept; the fit tries many amplitudes with one generator.
    pub fn set_slow(&mut self, alpha: [f64; VARS], beta: [f64; VARS]) {
        assert!(
            !self.params.p_corr.is_empty(),
            "set_slow needs the occurrence correlations (not kept by the compact form)"
        );
        self.params.alpha = alpha;
        self.params.beta = beta;
        self.derive_slow_parts();
    }

    /// Sets the weight of the occurrence field in the amount score (read at every step; no
    /// factor depends on it).
    pub fn set_amount_coupling(&mut self, coupling: f64) {
        self.params.amount_coupling = coupling;
    }

    /// The parameters, giving up the generator.
    pub fn into_params(self) -> WeatherParams {
        self.params
    }

    /// The parts that depend on the slow amplitudes and shares: the slow correlation factor, the
    /// fast share `g` of every variable, the occurrence field and the basin factors.
    fn derive_slow_parts(&mut self) {
        let params = &self.params;
        let u = params.units;
        let (phi_short, phi_long) = (self.phi_short, self.phi_long);
        let l_slow = cholesky_jittered(&params.slow_corr, VARS);
        let g: [f64; VARS] =
            std::array::from_fn(|v| (1.0 - params.alpha[v].powi(2)).max(1e-6).sqrt());
        let slow_lag = |v: usize| (1.0 - params.beta[v]) * phi_short + params.beta[v] * phi_long;
        let slow_cov = |a: usize, b: usize| {
            params.slow_corr[a * VARS + b]
                * (((1.0 - params.beta[a]) * (1.0 - params.beta[b])).sqrt()
                    + (params.beta[a] * params.beta[b]).sqrt())
        };
        // A generator read from its compact form keeps its stored occurrence factors (the
        // correlations they came from are not stored).
        let keep_l_p = params.p_corr.is_empty() && self.l_p.len() == 12;
        type Month = (f64, Option<FieldFactor>, [f64; OTHER], Vec<f64>);
        let months: Vec<Month> = (0..12)
            .map(|m| {
                // Precipitation occurrence field.
                let a2 = params.alpha[0].powi(2) * slow_cov(0, 0);
                let phi_p = ((params.p_phi[m] - params.alpha[0].powi(2) * slow_lag(0))
                    / g[0].powi(2))
                .clamp(0.0, 0.98);
                let l_p = (!keep_l_p).then(|| {
                    let src = &params.p_corr[m * u * u..(m + 1) * u * u];
                    let mut r: Vec<f64> = src.iter().map(|c| (c - a2) / g[0].powi(2)).collect();
                    for i in 0..u {
                        r[i * u + i] = 1.0;
                    }
                    FieldFactor::Cholesky {
                        n: u,
                        l: cholesky_jittered(&r, u),
                    }
                });
                // Basin factors of the other variables.
                let phi_tot = &params.other_phi_b[m * OTHER..(m + 1) * OTHER];
                let ph: [f64; OTHER] = std::array::from_fn(|k| {
                    ((phi_tot[k] - params.alpha[k + 1].powi(2) * slow_lag(k + 1))
                        / g[k + 1].powi(2))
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
                                - params.alpha[a + 1]
                                    * params.alpha[b + 1]
                                    * slow_cov(a + 1, b + 1))
                                / (g[a + 1] * g[b + 1]))
                                .clamp(-0.999, 0.999)
                        };
                    }
                }
                let l_b = cholesky_jittered(&innovation_matrix(&cf, OTHER, |i| ph[i]), OTHER);
                (phi_p, l_p, ph, l_b)
            })
            .collect();
        self.l_slow = l_slow;
        self.g = g;
        if !keep_l_p {
            self.l_p.clear();
        }
        self.phi_bf.clear();
        self.l_b.clear();
        for (m, (phi_p, l_p, ph, l_b)) in months.into_iter().enumerate() {
            self.phi_p[m] = phi_p;
            if let Some(l_p) = l_p {
                self.l_p.push(l_p);
            }
            self.phi_bf.push(ph);
            self.l_b.push(l_b);
        }
    }

    pub fn units(&self) -> usize {
        self.params.units
    }

    /// Extra deviates per day of the occurrence, amount and residual fields (the same in every
    /// month; zero for the Cholesky form).
    fn field_extra_deviates(&self) -> [usize; 3] {
        [
            self.l_p[0].extra_deviates(),
            self.l_a[0].extra_deviates(),
            self.l_eps[0].extra_deviates(),
        ]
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
    ) -> impl Fn(usize) -> f64 {
        let (m0, m1, w) = blend;
        let row = |month: usize| -> &[f64; Z_N] {
            let at = self.params.table_index(u, k, month, class);
            (self.params.other_table[at..].first_chunk()).expect("a full row")
        };
        let (a, b) = (row(m0), row(m1));
        move |i| (1.0 - w) * a[i] + w * b[i]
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
        let mut field = 0u64;
        let mut draw = |f: &FieldFactor, phi: &dyn Fn(usize) -> f64| {
            let eps: Vec<f64> = (0..f.n()).map(|_| rng.normal()).collect();
            field += 1;
            let mut extra = rng.skipped(field << EXTRA_STREAM_SHIFT);
            let x: Vec<f64> = (0..f.extra_deviates()).map(|_| extra.normal()).collect();
            let mut y = vec![0.0; f.n()];
            f.apply(&eps, &x, &mut y);
            for (i, v) in y.iter_mut().enumerate() {
                *v /= (1.0 - phi(i).powi(2)).sqrt();
            }
            y
        };
        let fast_precip = draw(&self.l_p[m], &|_| 0.0);
        let fast_amount = draw(&self.l_a[m], &|_| 0.0);
        let basin = FieldFactor::Cholesky {
            n: OTHER,
            l: self.l_b[m].clone(),
        };
        let fb = draw(&basin, &|i| self.phi_bf[m][i]);
        let fast_resid = draw(&self.l_eps[m], &|i| self.phi_eps[m][i / u]);
        debug_assert_eq!(fast_resid.len(), n);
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
                    lat[v * u + unit] =
                        table_score(&std::array::from_fn(tab), &self.zl, val, k == RADIATION);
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
        let mut noise = DayNoise::new(self);
        noise.draw(rng, 1);
        noise.innovations(self, month_index(state.next_day));
        self.apply_block(state, &mut noise, opts, out);
    }

    /// Advances the state over the days of `noise` (all in one calendar month, deviates drawn and
    /// innovations computed) and writes `days x units x 6` values to `out`.
    ///
    /// The arithmetic of every value is that of a day-by-day loop; only the order of the work
    /// changes, so that large regions need few synchronisations: the slow parts per day, then the
    /// occurrence and amount fields and the precipitation per unit over all days of the block,
    /// the residual field per element over all days, the basin factors per day (they need the
    /// basin-mean precipitation), and finally the other variables per day and unit.
    fn apply_block(
        &self,
        state: &mut WeatherState,
        noise: &mut DayNoise,
        opts: &GenerateOptions<'_>,
        out: &mut [f32],
    ) {
        let u = self.units();
        let n = OTHER * u;
        let len = noise.days;
        let params = &self.params;
        let parallel = u >= PARALLEL_UNITS;
        let m = month_index(state.next_day);

        // Calendar and slow parts, day by day.
        struct Day {
            blend: (usize, usize, f64),
            month1: i64,
            s: [f64; VARS],
            g: [f64; VARS],
            warming: f64,
            pgw_wet: f64,
            basis: [f64; HARMONICS],
            class: usize,
            factor: [f64; OTHER],
        }
        let mut days: Vec<Day> = Vec::with_capacity(len);
        for b in 0..len {
            let day = state.next_day + b as i64;
            let (_, month1, _) = civil_from_days(day);
            debug_assert_eq!((month1 - 1) as usize, m);
            for (z, (phi, comp)) in noise.slow[b].iter().zip([
                (self.phi_short, &mut state.slow_short),
                (self.phi_long, &mut state.slow_long),
            ]) {
                let mut c = [0.0; VARS];
                lower_mul(&self.l_slow, VARS, z, &mut c);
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
            let (warming, pgw_wet) = match opts.climate {
                Some(c) => (
                    c.warming_at(day),
                    c.wet_day_change_per_k[m] * c.warming_at(day),
                ),
                None => (0.0, 0.0),
            };
            days.push(Day {
                blend: month_blend(day),
                month1,
                s,
                g,
                warming,
                pgw_wet,
                basis: harmonic_basis(year_fraction(day)),
                class: 0,
                factor: [0.0; OTHER],
            });
        }

        // Occurrence and amount fields (AR(1) whose innovations are scaled by sqrt(1 - phi^2),
        // because the fields hold the correlation factor of the stationary field) and the
        // precipitation of every unit, unit by unit over the days: `precip[unit * len + b]`.
        let (phi_p, phi_a) = (self.phi_p[m], self.phi_a[m]);
        let (amp_p, amp_a) = ((1.0 - phi_p * phi_p).sqrt(), (1.0 - phi_a * phi_a).sqrt());
        let c = params.amount_coupling;
        let mut precip = vec![0.0; u * len];
        let precip_unit = |unit: usize,
                           fp: &mut f64,
                           fa: &mut f64,
                           inn_p: &[f64],
                           inn_a: &[f64],
                           out: &mut [f64]| {
            for (b, day) in days.iter().enumerate() {
                *fp = phi_p * *fp + amp_p * inn_p[b];
                *fa = phi_a * *fa + amp_a * inn_a[b];
                let z = day.s[0] + day.g[0] * *fp;
                let pz = norm_cdf(z);
                let p_dry = self.dry_probability(unit, day.blend, day.pgw_wet);
                out[b] = if pz > p_dry {
                    let q = ((pz - p_dry) / (1.0 - p_dry)).clamp(1e-9, 1.0 - 1e-9);
                    let n_score = c * norm_inv(q) + (1.0 - c * c).max(0.0).sqrt() * *fa;
                    let q2 = norm_cdf(n_score).clamp(0.0, 1.0 - 1e-12);
                    self.precip_quantile(unit, day.blend, q2)
                        .max(params.wet_threshold_mm)
                } else {
                    0.0
                };
            }
        };
        // Residual field, element by element over the days; afterwards `inn_r[i * len + b]` holds
        // the field on day `b`.
        let phi_eps = self.phi_eps[m];
        let resid_element = |i: usize, f: &mut f64, inn: &mut [f64]| {
            for v in inn.iter_mut() {
                *f = phi_eps[i / u] * *f + *v;
                *v = *f;
            }
        };
        if parallel {
            state
                .fast_precip
                .par_iter_mut()
                .zip(state.fast_amount.par_iter_mut())
                .zip(noise.inn_p.par_chunks(len))
                .zip(noise.inn_a.par_chunks(len))
                .zip(precip.par_chunks_mut(len))
                .enumerate()
                .for_each(|(unit, ((((fp, fa), ip), ia), out))| {
                    precip_unit(unit, fp, fa, ip, ia, out)
                });
            state
                .fast_resid
                .par_iter_mut()
                .zip(noise.inn_r.par_chunks_mut(len))
                .enumerate()
                .for_each(|(i, (f, inn))| resid_element(i, f, inn));
        } else {
            for unit in 0..u {
                precip_unit(
                    unit,
                    &mut state.fast_precip[unit],
                    &mut state.fast_amount[unit],
                    &noise.inn_p[unit * len..(unit + 1) * len],
                    &noise.inn_a[unit * len..(unit + 1) * len],
                    &mut precip[unit * len..(unit + 1) * len],
                );
            }
            for (i, f) in state.fast_resid.iter_mut().enumerate() {
                resid_element(i, f, &mut noise.inn_r[i * len..(i + 1) * len]);
            }
        }
        debug_assert_eq!(state.fast_resid.len(), n);

        // Weather class and basin factors, day by day: AR(1) with the effect of yesterday's and
        // today's weather class.
        for (b, day) in days.iter_mut().enumerate() {
            let basin_mean = (0..u).map(|unit| precip[unit * len + b]).sum::<f64>() / u as f64;
            let class = self.class_of(day.blend, basin_mean);
            let mut inn = [0.0; OTHER];
            lower_mul(&self.l_b[m], OTHER, &noise.basin[b], &mut inn);
            for k in 0..OTHER {
                let ix = (m * OTHER + k) * CLASSES;
                let delta = (params.other_delta[ix + state.last_class]
                    + params.other_gamma[ix + class])
                    / self.g[k + 1];
                state.fast_factor[k] = self.phi_bf[m][k] * state.fast_factor[k]
                    + delta
                    + params.other_resid_scale[m * OTHER + k] * inn[k];
            }
            day.class = class;
            day.factor = state.fast_factor;
            state.last_class = class;
        }

        // The other variables of every unit and day.
        let resid = &noise.inn_r;
        let write_unit = |b: usize, unit: usize, o: &mut [f32; VARS]| {
            let day = &days[b];
            let mut vals = [0.0; OTHER];
            for k in 0..OTHER {
                let fb = day.s[k + 1] + day.g[k + 1] * day.factor[k];
                let beta = self.loading(day.blend, k, unit);
                let e = beta * fb
                    + (1.0 - beta * beta).max(0.0).sqrt() * resid[(k * u + unit) * len + b];
                let tab = self.other_table_blend(unit, k, day.blend, day.class);
                vals[k] = table_value(tab, &self.zl, e, k == RADIATION)
                    + self.seasonal(unit, k, &day.basis);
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
                precipitation_mm: precip[unit * len + b],
                t_min_c: t_min,
                t_max_c: t_max,
                vapour_pressure_kpa: ea,
                solar_radiation_mj: rs,
                wind_2m_ms: wind,
                pressure_kpa: 0.0,
            };
            if let Some(cc) = opts.climate
                && day.warming != 0.0
            {
                w = cc.pattern(unit).apply(&w, day.month1 as u8, day.warming);
            }
            o[0] = w.precipitation_mm as f32;
            o[1] = w.t_min_c as f32;
            o[2] = w.t_max_c as f32;
            o[3] = w.vapour_pressure_kpa as f32;
            o[4] = w.solar_radiation_mj as f32;
            o[5] = w.wind_2m_ms as f32;
        };
        if parallel {
            out.par_chunks_mut(u * VARS)
                .enumerate()
                .for_each(|(b, row)| {
                    row.par_chunks_mut(UNIT_CHUNK * VARS)
                        .enumerate()
                        .for_each(|(chunk, cells)| {
                            for (i, o) in cells.as_chunks_mut::<VARS>().0.iter_mut().enumerate() {
                                write_unit(b, chunk * UNIT_CHUNK + i, o);
                            }
                        });
                });
        } else {
            for (b, row) in out.chunks_mut(u * VARS).enumerate() {
                for (unit, o) in row.as_chunks_mut::<VARS>().0.iter_mut().enumerate() {
                    write_unit(b, unit, o);
                }
            }
        }
        state.next_day += len as i64;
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
        let mut values = Vec::with_capacity(days * u * VARS);
        self.generate_with(state, end_day, &mut rng, opts, |block| {
            values.extend_from_slice(block)
        });
        Generated {
            first_day,
            days,
            units: u,
            values,
        }
    }

    /// Generates the days from `state.next_day` up to (excluding) `end_day` with the random
    /// stream `rng` and hands them to `sink` block by block (`days x units x 6`, consecutive),
    /// without keeping them: long simulations of large regions need little memory.
    ///
    /// Days are generated in blocks inside one calendar month: the deviates of the whole block
    /// are drawn first, in the order `step` draws them, and the innovations of the block are one
    /// product with each month's factor (read once per block instead of once per day). The
    /// result is identical to calling `step` day by day.
    pub fn generate_with(
        &self,
        state: &mut WeatherState,
        end_day: i64,
        rng: &mut Rng,
        opts: &GenerateOptions<'_>,
        mut sink: impl FnMut(&[f32]),
    ) {
        let days = (end_day - state.next_day).max(0) as usize;
        let u = self.units();
        let mut noise = DayNoise::new(self);
        let mut block = Vec::new();
        let mut d = 0;
        while d < days {
            let m = month_index(state.next_day);
            let mut len = 1;
            while d + len < days
                && len < NOISE_BLOCK_DAYS
                && month_index(state.next_day + len as i64) == m
            {
                len += 1;
            }
            noise.draw(rng, len);
            noise.innovations(self, m);
            block.resize(len * u * VARS, 0.0);
            self.apply_block(state, &mut noise, opts, &mut block);
            sink(&block);
            d += len;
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

/// Number of units from which the per-unit work of a day runs in parallel, and the units per task.
const PARALLEL_UNITS: usize = 128;
const UNIT_CHUNK: usize = 32;

/// Largest number of days whose deviates are drawn together in `generate_until`.
const NOISE_BLOCK_DAYS: usize = 32;

/// The extra deviates of low-rank fields start `(field + 1) << EXTRA_STREAM_SHIFT` draws after
/// the main stream's position (far beyond any simulation's own draws).
const EXTRA_STREAM_SHIFT: u32 = 58;

/// Calendar month (0-11) of a day, which selects the monthly factors.
fn month_index(day: i64) -> usize {
    let (_, month1, _) = civil_from_days(day);
    (month1 - 1) as usize
}

/// Standard normal deviates of a block of days, in the order of one day's draws (slow short and
/// long components, occurrence field, amount field, local residuals, basin factors), and the
/// innovations of the three large fields computed from them.
struct DayNoise {
    units: usize,
    /// Extra deviates per day of the occurrence, amount and residual fields (low-rank forms).
    extra: [usize; 3],
    days: usize,
    slow: Vec<[[f64; VARS]; 2]>,
    eps_p: Vec<f64>,
    eps_a: Vec<f64>,
    eps_r: Vec<f64>,
    /// Extra deviates of the three fields, each from its own stream.
    extra_eps: [Vec<f64>; 3],
    basin: Vec<[f64; OTHER]>,
    inn_p: Vec<f64>,
    inn_a: Vec<f64>,
    inn_r: Vec<f64>,
}

impl DayNoise {
    fn new(generator: &Generator) -> Self {
        Self {
            units: generator.units(),
            extra: generator.field_extra_deviates(),
            days: 0,
            slow: Vec::new(),
            eps_p: Vec::new(),
            eps_a: Vec::new(),
            eps_r: Vec::new(),
            extra_eps: [Vec::new(), Vec::new(), Vec::new()],
            basin: Vec::new(),
            inn_p: Vec::new(),
            inn_a: Vec::new(),
            inn_r: Vec::new(),
        }
    }

    /// Draws the deviates of `days` days. Each day's deviates come from its own position in the
    /// stream ([`Rng::skipped`]), so days can be drawn in parallel; the numbers are those of one
    /// sequential stream, and `rng` ends after the last of them. The extra deviates of low-rank
    /// fields come from positions far beyond (field `f` at `(f + 1) << EXTRA_STREAM_SHIFT` draws
    /// after the block start), so the main stream is the same for every storage form.
    fn draw(&mut self, rng: &mut Rng, days: usize) {
        let u = self.units;
        let (dp, da, dr) = (u, u, OTHER * u);
        // Calls of `next_u64` per day: two per normal deviate.
        let per_day = 2 * (2 * VARS + dp + da + dr + OTHER);
        for (f, (buf, &k)) in self.extra_eps.iter_mut().zip(&self.extra).enumerate() {
            buf.resize(days * k, 0.0);
            if k == 0 {
                continue;
            }
            let start = rng.skipped(((f + 1) as u64) << EXTRA_STREAM_SHIFT);
            let fill = |(b, out): (usize, &mut [f64])| {
                let mut g = start.skipped((b * 2 * k) as u64);
                out.iter_mut().for_each(|v| *v = g.normal());
            };
            if u >= PARALLEL_UNITS {
                buf.par_chunks_mut(k).enumerate().for_each(fill);
            } else {
                buf.chunks_mut(k).enumerate().for_each(fill);
            }
        }
        self.days = days;
        self.slow.resize(days, [[0.0; VARS]; 2]);
        self.basin.resize(days, [0.0; OTHER]);
        self.eps_p.resize(days * dp, 0.0);
        self.eps_a.resize(days * da, 0.0);
        self.eps_r.resize(days * dr, 0.0);
        let base = rng.clone();
        let fill = |b: usize,
                    slow: &mut [[f64; VARS]; 2],
                    p: &mut [f64],
                    a: &mut [f64],
                    r: &mut [f64],
                    basin: &mut [f64; OTHER]| {
            let mut g = base.skipped((b * per_day) as u64);
            for half in slow.iter_mut() {
                for z in half.iter_mut() {
                    *z = g.normal();
                }
            }
            for buf in [p, a, r] {
                for v in buf.iter_mut() {
                    *v = g.normal();
                }
            }
            for z in basin.iter_mut() {
                *z = g.normal();
            }
        };
        let (slow, basin) = (&mut self.slow[..days], &mut self.basin[..days]);
        let (eps_p, eps_a, eps_r) = (&mut self.eps_p, &mut self.eps_a, &mut self.eps_r);
        if u >= PARALLEL_UNITS {
            slow.par_iter_mut()
                .zip(basin.par_iter_mut())
                .zip(eps_p.par_chunks_mut(dp))
                .zip(eps_a.par_chunks_mut(da))
                .zip(eps_r.par_chunks_mut(dr))
                .enumerate()
                .for_each(|(b, ((((sl, bs), p), a), r))| fill(b, sl, p, a, r, bs));
        } else {
            for b in 0..days {
                fill(
                    b,
                    &mut slow[b],
                    &mut eps_p[b * dp..(b + 1) * dp],
                    &mut eps_a[b * da..(b + 1) * da],
                    &mut eps_r[b * dr..(b + 1) * dr],
                    &mut basin[b],
                );
            }
        }
        *rng = base.skipped((days * per_day) as u64);
    }

    /// Innovations of the occurrence, amount and residual fields with the factors of month `m`,
    /// element-major (`inn[i * days + b]`, the days of one element together).
    fn innovations(&mut self, generator: &Generator, m: usize) {
        let u = self.units;
        let n = OTHER * u;
        self.inn_p.resize(self.days * u, 0.0);
        self.inn_a.resize(self.days * u, 0.0);
        self.inn_r.resize(self.days * n, 0.0);
        let [xp, xa, xr] = &self.extra_eps;
        generator.l_p[m].apply_many_t(&self.eps_p, xp, &mut self.inn_p);
        generator.l_a[m].apply_many_t(&self.eps_a, xa, &mut self.inn_a);
        generator.l_eps[m].apply_many_t(&self.eps_r, xr, &mut self.inn_r);
    }
}

/// Mixes a seed and a stream index into a generator seed (SplitMix64 finaliser).
pub fn mix_seed(seed: u64, stream: u64) -> u64 {
    let mut z = seed ^ stream.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
