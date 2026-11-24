//! Trained parameters of the weather generator and their text format.
//!
//! Everything that depends on a region lives here as numbers: nothing in the code names a
//! place. A parameter set is produced by [`crate::weather::fit::fit`] from the region's forcing
//! package and stored in `data/processed/<catchment>/weather/params.txt`.
//!
//! Variable order is the forcing package order: precipitation, t_min, t_max, vapour pressure,
//! solar radiation, wind (see [`VARIABLES`]). Index 0 is precipitation; "other" variables are
//! indices 1 to 5 and are stored with index `v - 1`.

use std::borrow::Cow;
use std::collections::BTreeMap;

pub use super::numeric::HARMONICS;

/// Variables of the forcing package, in storage order.
pub const VARIABLES: [&str; 6] = [
    "precipitation_mm",
    "t_min_c",
    "t_max_c",
    "vapour_pressure_kpa",
    "solar_radiation_mj",
    "wind_2m_ms",
];
pub const VARS: usize = 6;
/// Variables other than precipitation.
pub const OTHER: usize = 5;
/// Probability levels of the precipitation amount table: `k * P_STEP` for `k = 0..P_LEVELS`
/// (0 to 0.95); above the last level a generalised Pareto tail takes over.
pub const P_LEVELS: usize = 39;
pub const P_STEP: f64 = 0.025;
/// Weather classes of a day that condition the other variables, from the basin-mean precipitation:
/// dry, and five wet classes cut at the 25th, 50th, 75th and 90th percentile of the wet basin-mean days.
pub const CLASSES: usize = 6;
/// Probability levels of the quantile tables of the other variables.
pub const Z_LEVELS: [f64; 17] = [
    0.001, 0.01, 0.025, 0.05, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 0.975, 0.99, 0.999,
];
pub const Z_N: usize = Z_LEVELS.len();
/// The correlation matrices (`units^2` or `(5 units)^2` per month): the generator needs only
/// their factors, so the compact form leaves them out.
pub const MATRIX_FIELDS: [&str; 3] = ["p_corr", "other_ceps", "amount_corr"];
/// Variables whose linear trend is removed in training (t_min, t_max, vapour pressure).
pub const DETREND: [bool; VARS] = [false, true, true, true, false, false];

/// Trained parameters. Vector layouts are given per field.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherParams {
    pub units: usize,
    /// Decimal year at which the generated climate is anchored: the end of the training period,
    /// with the observed trend removed from `t_min`, `t_max` and vapour pressure.
    pub reference_year: f64,
    /// Wet-day threshold, mm per day.
    pub wet_threshold_mm: f64,
    /// Observed linear trend per year of the basin mean, removed in training (zero if not
    /// detrended), per variable in the unit of the variable.
    pub trend_per_year: [f64; VARS],
    /// E-folding time of the short slow component (weather regimes), days.
    pub tau_short_days: f64,
    /// E-folding time of the long slow component (multi-year anomalies), days.
    pub tau_long_days: f64,
    /// Smallest daily temperature range kept, K.
    pub min_dtr_k: f64,
    /// Cap on a daily precipitation amount, mm.
    pub precip_max_mm: f64,
    /// Dry-day probability `[unit][month]`.
    pub p_dry: Vec<f64>,
    /// Wet-day amount quantiles `[unit][month][P_LEVELS]`, mm.
    pub p_amount: Vec<f64>,
    /// Generalised Pareto tail `[unit][month][sigma, xi]` above level 0.95.
    pub p_tail: Vec<f64>,
    /// Latent correlation of precipitation between units `[month][unit][unit]` (total, including
    /// the slow component).
    pub p_corr: Vec<f64>,
    /// Lag-1 autocorrelation of the latent precipitation field `[month]` (total).
    pub p_phi: Vec<f64>,
    /// Smooth seasonal mean of the other variables, annual harmonics
    /// `[unit][other][HARMONICS]` (see `numeric::harmonic_basis`); the tables hold deviations from it.
    pub seasonal_mean: Vec<f64>,
    /// Quantile tables of the deviations of the other variables `[unit][other][month][class][Z_N]`.
    pub other_table: Vec<f64>,
    /// Loading of each unit's score on the basin-mean factor of its variable `[month][other][unit]`.
    pub other_beta: Vec<f64>,
    /// Standard deviation of the basin mean of the scores `[month][other]` (normalises the factor).
    pub other_sigma_b: Vec<f64>,
    /// Lag-0 correlation of the basin-mean factors of the five variables `[month][5][5]` (total).
    pub other_cb: Vec<f64>,
    /// Lag-1 autocorrelation of the basin-mean factors `[month][other]` (total).
    pub other_phi_b: Vec<f64>,
    /// Correlation of the residuals (score minus factor part) between variables and units
    /// `[month][(other, unit)][(other, unit)]`.
    pub other_ceps: Vec<f64>,
    /// Lag-1 autocorrelation of the residuals `[month][other]`.
    pub other_phi_eps: Vec<f64>,
    /// Basin-mean precipitation below which a day is in the dry weather class, mm.
    pub class_dry_mm: f64,
    /// Basin-mean precipitation thresholds `[month][CLASSES - 2]` between the wet classes
    /// (25th, 50th, 75th and 90th percentile of the wet basin-mean days), mm.
    pub class_thr: Vec<f64>,
    /// Effect of the previous day's class on the basin factor of each variable
    /// `[month][other][CLASSES]` (the cool air mass that outlasts a wet day), in score units.
    pub other_delta: Vec<f64>,
    /// Effect of today's class on the basin factor, holding yesterday's class fixed
    /// `[month][other][CLASSES]` (class 0 is the reference and zero).
    pub other_gamma: Vec<f64>,
    /// Ratio of the innovation standard deviation of the basin factors to that of a plain AR(1)
    /// `[month][other]`.
    pub other_resid_scale: Vec<f64>,
    /// Latent correlation of wet-day amount scores between units `[month][unit][unit]`.
    pub amount_corr: Vec<f64>,
    /// Lag-1 autocorrelation of the amount field `[month]`.
    pub amount_phi: Vec<f64>,
    /// Weight of the occurrence field in the amount score (1: amount tied to the occurrence field).
    pub amount_coupling: f64,
    /// Correlation of the slow components of the six variables `[6][6]`.
    pub slow_corr: Vec<f64>,
    /// Amplitude of the slow component in the latent field of each variable (0 to 1).
    pub alpha: [f64; VARS],
    /// Share of the slow variance that sits in the long component, per variable.
    pub beta: [f64; VARS],
    /// Standard deviation of 30-day means of the latent field of each variable.
    pub mean_std_30: [f64; VARS],
    /// Standard deviation of 365-day means of the latent field of each variable.
    pub mean_std_365: [f64; VARS],
    /// Basin-mean climatology `[variable][month]`: monthly mean (precipitation: monthly total, mm).
    pub clim_mean: Vec<f64>,
    /// Standard deviation across years of the monthly basin mean (precipitation: total) `[variable][month]`.
    pub clim_sd: Vec<f64>,
}

impl WeatherParams {
    /// Empty parameter set of the right sizes for `units`.
    pub fn zeros(units: usize) -> Self {
        let n = OTHER * units;
        Self {
            units,
            reference_year: 2000.0,
            wet_threshold_mm: 0.1,
            trend_per_year: [0.0; VARS],
            tau_short_days: 20.0,
            tau_long_days: 730.0,
            min_dtr_k: 0.5,
            precip_max_mm: 500.0,
            p_dry: vec![0.4; units * 12],
            p_amount: vec![1.0; units * 12 * P_LEVELS],
            p_tail: vec![1.0; units * 12 * 2],
            p_corr: vec![0.0; 12 * units * units],
            p_phi: vec![0.0; 12],
            seasonal_mean: vec![0.0; units * OTHER * HARMONICS],
            other_table: vec![0.0; units * OTHER * 12 * CLASSES * Z_N],
            other_beta: vec![0.9; 12 * OTHER * units],
            other_sigma_b: vec![1.0; 12 * OTHER],
            other_cb: vec![0.0; 12 * OTHER * OTHER],
            other_phi_b: vec![0.0; 12 * OTHER],
            other_ceps: vec![0.0; 12 * n * n],
            other_phi_eps: vec![0.0; 12 * OTHER],
            class_dry_mm: 0.2,
            class_thr: vec![2.0; 12 * (CLASSES - 2)],
            other_delta: vec![0.0; 12 * OTHER * CLASSES],
            other_gamma: vec![0.0; 12 * OTHER * CLASSES],
            other_resid_scale: vec![1.0; 12 * OTHER],
            amount_corr: vec![0.0; 12 * units * units],
            amount_phi: vec![0.0; 12],
            amount_coupling: 1.0,
            slow_corr: (0..VARS * VARS)
                .map(|i| if i / VARS == i % VARS { 1.0 } else { 0.0 })
                .collect(),
            alpha: [0.0; VARS],
            beta: [0.0; VARS],
            mean_std_30: [1.0; VARS],
            mean_std_365: [1.0; VARS],
            clim_mean: vec![0.0; VARS * 12],
            clim_sd: vec![1.0; VARS * 12],
        }
    }

    /// Index of a precipitation table row `(unit, month)`.
    pub fn row(&self, unit: usize, month: usize) -> usize {
        unit * 12 + month
    }

    /// Start of the quantile table of other variable `other` (0-4) for `(unit, month, class)`.
    pub fn table_index(&self, unit: usize, other: usize, month: usize, class: usize) -> usize {
        (((unit * OTHER + other) * 12 + month) * CLASSES + class) * Z_N
    }

    /// Every field with its name, in text-file order, vectors borrowed (no copy of the large
    /// correlation matrices).
    pub fn fields(&self) -> Vec<(&'static str, Cow<'_, [f64]>)> {
        vec![
            ("units", Cow::Owned(vec![self.units as f64])),
            ("reference_year", Cow::Owned(vec![self.reference_year])),
            ("wet_threshold_mm", Cow::Owned(vec![self.wet_threshold_mm])),
            ("trend_per_year", Cow::Borrowed(&self.trend_per_year[..])),
            ("tau_short_days", Cow::Owned(vec![self.tau_short_days])),
            ("tau_long_days", Cow::Owned(vec![self.tau_long_days])),
            ("min_dtr_k", Cow::Owned(vec![self.min_dtr_k])),
            ("precip_max_mm", Cow::Owned(vec![self.precip_max_mm])),
            ("p_dry", Cow::Borrowed(&self.p_dry[..])),
            ("p_amount", Cow::Borrowed(&self.p_amount[..])),
            ("p_tail", Cow::Borrowed(&self.p_tail[..])),
            ("p_corr", Cow::Borrowed(&self.p_corr[..])),
            ("p_phi", Cow::Borrowed(&self.p_phi[..])),
            ("seasonal_mean", Cow::Borrowed(&self.seasonal_mean[..])),
            ("other_table", Cow::Borrowed(&self.other_table[..])),
            ("other_beta", Cow::Borrowed(&self.other_beta[..])),
            ("other_sigma_b", Cow::Borrowed(&self.other_sigma_b[..])),
            ("other_cb", Cow::Borrowed(&self.other_cb[..])),
            ("other_phi_b", Cow::Borrowed(&self.other_phi_b[..])),
            ("other_ceps", Cow::Borrowed(&self.other_ceps[..])),
            ("other_phi_eps", Cow::Borrowed(&self.other_phi_eps[..])),
            ("class_dry_mm", Cow::Owned(vec![self.class_dry_mm])),
            ("class_thr", Cow::Borrowed(&self.class_thr[..])),
            ("other_delta", Cow::Borrowed(&self.other_delta[..])),
            ("other_gamma", Cow::Borrowed(&self.other_gamma[..])),
            (
                "other_resid_scale",
                Cow::Borrowed(&self.other_resid_scale[..]),
            ),
            ("amount_corr", Cow::Borrowed(&self.amount_corr[..])),
            ("amount_phi", Cow::Borrowed(&self.amount_phi[..])),
            ("amount_coupling", Cow::Owned(vec![self.amount_coupling])),
            ("slow_corr", Cow::Borrowed(&self.slow_corr[..])),
            ("alpha", Cow::Borrowed(&self.alpha[..])),
            ("beta", Cow::Borrowed(&self.beta[..])),
            ("mean_std_30", Cow::Borrowed(&self.mean_std_30[..])),
            ("mean_std_365", Cow::Borrowed(&self.mean_std_365[..])),
            ("clim_mean", Cow::Borrowed(&self.clim_mean[..])),
            ("clim_sd", Cow::Borrowed(&self.clim_sd[..])),
        ]
    }

    /// Text form: a header line, then for each field a line `name count` and a line of values
    /// (single-precision shortest round-trip). Order-independent on reading.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        let _ = self.write_text(&mut out);
        out
    }

    /// Writes the text form of [`Self::to_text`] to `out` number by number, without a string per
    /// number, so that the parameters of a large region do not need many times their size in
    /// memory while they are written.
    pub fn write_text<W: std::fmt::Write>(&self, out: &mut W) -> std::fmt::Result {
        out.write_str("upstream-weather-params 1\n")?;
        for (name, values) in self.fields() {
            writeln!(out, "{name} {}", values.len())?;
            for (i, &v) in values.iter().enumerate() {
                if i > 0 {
                    out.write_char(' ')?;
                }
                write!(out, "{}", v as f32)?;
            }
            out.write_char('\n')?;
        }
        Ok(())
    }

    /// 64-bit FNV-1a digest of every field name and every value at full (double) precision.
    /// Two fits with the same digest produced bit-identical parameters; the text file keeps only
    /// single precision, so this is the stricter check.
    pub fn digest(&self) -> u64 {
        const PRIME: u64 = 0x0000_0100_0000_01b3;
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for (name, values) in self.fields() {
            for b in name.bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(PRIME);
            }
            h = (h ^ values.len() as u64).wrapping_mul(PRIME);
            for v in values.iter() {
                h = (h ^ v.to_bits()).wrapping_mul(PRIME);
            }
        }
        h
    }

    pub fn from_text(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        if lines.next() != Some("upstream-weather-params 1") {
            return Err("not a weather parameter file (header)".into());
        }
        let mut map: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        while let Some(head) = lines.next() {
            if head.trim().is_empty() {
                continue;
            }
            let (name, count) = head
                .split_once(' ')
                .ok_or_else(|| format!("bad field line {head:?}"))?;
            let count: usize = count
                .parse()
                .map_err(|_| format!("bad count in {head:?}"))?;
            let body = lines.next().ok_or(format!("field {name} has no values"))?;
            let values: Vec<f64> = body
                .split_ascii_whitespace()
                .map(|v| {
                    v.parse::<f64>()
                        .map_err(|_| format!("bad number in {name}"))
                })
                .collect::<Result<_, _>>()?;
            if values.len() != count {
                return Err(format!(
                    "field {name}: {} values, expected {count}",
                    values.len()
                ));
            }
            map.insert(name.to_string(), values);
        }
        Self::from_fields(&map, false)
    }

    /// Parameters from named fields (as [`Self::fields`] lists them). With `matrices_optional`,
    /// the correlation matrices [`MATRIX_FIELDS`] may be missing and stay empty: the compact
    /// generator form stores their factors instead (`weather::binary`).
    pub fn from_fields(
        map: &BTreeMap<String, Vec<f64>>,
        matrices_optional: bool,
    ) -> Result<Self, String> {
        let get = |name: &str| match map.get(name) {
            Some(v) => Ok(v.clone()),
            None if matrices_optional && MATRIX_FIELDS.contains(&name) => Ok(Vec::new()),
            None => Err(format!("missing field {name}")),
        };
        let arr = |name: &str| -> Result<[f64; VARS], String> {
            get(name)?
                .try_into()
                .map_err(|_| format!("field {name} must have {VARS} values"))
        };
        let scalar = |name: &str| get(name).map(|v| v[0]);
        let units = scalar("units")? as usize;
        let mut p = Self::zeros(0);
        p.units = units;
        p.reference_year = scalar("reference_year")?;
        p.wet_threshold_mm = scalar("wet_threshold_mm")?;
        p.trend_per_year = arr("trend_per_year")?;
        p.tau_short_days = scalar("tau_short_days")?;
        p.tau_long_days = scalar("tau_long_days")?;
        p.min_dtr_k = scalar("min_dtr_k")?;
        p.precip_max_mm = scalar("precip_max_mm")?;
        p.p_dry = get("p_dry")?;
        p.p_amount = get("p_amount")?;
        p.p_tail = get("p_tail")?;
        p.p_corr = get("p_corr")?;
        p.p_phi = get("p_phi")?;
        p.seasonal_mean = get("seasonal_mean")?;
        p.other_table = get("other_table")?;
        p.other_beta = get("other_beta")?;
        p.other_sigma_b = get("other_sigma_b")?;
        p.other_cb = get("other_cb")?;
        p.other_phi_b = get("other_phi_b")?;
        p.other_ceps = get("other_ceps")?;
        p.other_phi_eps = get("other_phi_eps")?;
        p.class_dry_mm = scalar("class_dry_mm")?;
        p.class_thr = get("class_thr")?;
        p.other_delta = get("other_delta")?;
        p.other_gamma = get("other_gamma")?;
        p.other_resid_scale = get("other_resid_scale")?;
        p.amount_corr = get("amount_corr")?;
        p.amount_phi = get("amount_phi")?;
        p.amount_coupling = scalar("amount_coupling")?;
        p.slow_corr = get("slow_corr")?;
        p.alpha = arr("alpha")?;
        p.beta = arr("beta")?;
        p.mean_std_30 = arr("mean_std_30")?;
        p.mean_std_365 = arr("mean_std_365")?;
        p.clim_mean = get("clim_mean")?;
        p.clim_sd = get("clim_sd")?;
        p.check_sizes()?;
        Ok(p)
    }

    /// Verifies the vector lengths against `units`.
    pub fn check_sizes(&self) -> Result<(), String> {
        // `zeros` of a large region allocates the matrices only lazily (zeroed pages).
        let reference = Self::zeros(self.units);
        for ((name, a), (_, b)) in self.fields().iter().zip(reference.fields().iter()) {
            if a.is_empty() && MATRIX_FIELDS.contains(name) {
                continue;
            }
            if a.len() != b.len() {
                return Err(format!(
                    "field {name}: {} values, expected {}",
                    a.len(),
                    b.len()
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trip_keeps_values_to_single_precision() {
        let mut p = WeatherParams::zeros(3);
        p.reference_year = 2023.99;
        p.alpha[2] = 0.37;
        p.p_dry[4] = 0.4321;
        p.other_table[17] = -12.5;
        let q = WeatherParams::from_text(&p.to_text()).unwrap();
        assert_eq!(q.units, 3);
        assert!((q.reference_year - 2023.99).abs() < 1e-3);
        assert!((q.alpha[2] - 0.37).abs() < 1e-6);
        assert!((q.p_dry[4] - 0.4321).abs() < 1e-6);
        assert_eq!(q.other_table[17], -12.5);
        assert!(WeatherParams::from_text("nonsense").is_err());
        let truncated = p.to_text().replace("alpha 6", "alpha 5");
        assert!(WeatherParams::from_text(&truncated).is_err());
    }
}
