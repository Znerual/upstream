//! Pattern scaling coefficients from CMIP6 model runs: local monthly change per K of global warming.
//!
//! Offline derivation of the regional input of [`crate::climate_delta`]. For each climate model
//! the local monthly climate (daily minimum and maximum temperature, relative humidity,
//! precipitation split into light and heavy days) is regressed on the model's global mean
//! temperature, pooled over its scenarios; the models then give the multi-model mean and spread.
//! The method is pattern scaling (Santer et al. 1990; Mitchell 2003, Climatic Change 60,
//! 217-242), applied per calendar month as in Tebaldi and Arblaster (2014, Climatic Change 122,
//! 459-471) and the ISIMIP3b trend-preserving bias adjustment of the input (Lange 2019,
//! Geoscientific Model Development 12, 3055-3070).
//!
//! # Method
//!
//! Inputs per model and scenario: the box mean of the daily series ([`DailyBox`]) and the annual
//! global mean temperature. Per year `y` and calendar month `m`, with the baseline period `B`:
//!
//! ```text
//! q(y, m)     monthly mean of a field (t_min, t_max, relative humidity, vapour pressure), monthly
//!             mean daily precipitation, or the mean of the three heaviest days of the month
//! P_h         the `heavy_quantile` (default 0.95) of the wet-day precipitation (>= 1 mm) of the
//!             baseline period, all months pooled, one threshold per model
//! x(y)        G(y) - mean_B G         (G = global mean temperature, K)
//! d(y, m)     q(y, m) - mean_B q(., m)                      (temperature, K)
//!             (q(y, m) - mean_B q(., m)) / mean_B q(., m)   (humidity, vapour pressure, precipitation)
//! ```
//!
//! `x` and `d` are smoothed with a centred running mean of `2 h + 1` years (default 21), which
//! removes most internal variability (ENSO, NAO) from a single run. The slope is the least-squares
//! fit through the origin pooled over the scenarios of a model, `slope = sum(x d) / sum(x x)` over
//! the years of each run from `fit_from` (the historical years are counted once, in the first
//! run). Its standard error `sqrt(sum((d - slope x)^2) / (n - 1) / sum(x x))` assumes independent
//! years and is therefore too small (smoothed series are autocorrelated); it is reported only as
//! a diagnostic. The pattern is the mean of the models' slopes, the spread their standard
//! deviation (n - 1), minimum and maximum.
//!
//! Precipitation closure. The application ([`crate::pgw::PgwPattern`]) scales every day by
//! `1 + dT ((1 - w) s + w s_x)` with the weight `w = min(P / P_h, 1)`, a per-day intensity change.
//! The heavy-day sensitivity `s_x` is therefore the fractional change per K of the heavy-day
//! intensity, the mean of the three largest daily totals of the month (about 10 % of the days;
//! [`HEAVY_DAYS_PER_MONTH`]). The total change `s_tot` of the monthly mean is fitted as well, and the
//! light-day sensitivity follows by closure, `s = (s_tot - f s_x) / (1 - f)` with `f` the baseline share of the
//! weighted precipitation `sum w P / sum P`, so that applying the pattern to the baseline days
//! reproduces the model's total change of the month. Changes in the number of wet days are not
//! separated: they are part of `s`. `P_h` is the 95th percentile of the baseline wet-day
//! (at least 1 mm) precipitation of the model, one value per model.
//!
//! Units: temperature in degrees C or K, relative humidity in percent, vapour pressure in kPa,
//! precipitation in mm per day, sensitivities per K of global warming.

use std::collections::BTreeMap;

use crate::pet::saturation_vapour_pressure;

/// Fitted quantities, in the order of [`Quantity::ALL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Quantity {
    /// Daily minimum temperature, K per K.
    TMin,
    /// Daily maximum temperature, K per K.
    TMax,
    /// Relative humidity, fractional change per K.
    RelativeHumidity,
    /// Actual vapour pressure, fractional change per K.
    VapourPressure,
    /// Total precipitation, fractional change per K.
    Precipitation,
    /// Precipitation on light days, fractional change per K, by closure with the total.
    PrecipitationLight,
    /// Intensity of the heaviest days of the month, fractional change per K.
    PrecipitationHeavy,
    /// Incoming solar radiation at the surface, fractional change per K (zero where the data has
    /// no radiation).
    SolarRadiation,
    /// Near-surface wind speed, fractional change per K (zero where the data has no wind).
    Wind,
}

impl Quantity {
    pub const ALL: [Quantity; 9] = [
        Quantity::TMin,
        Quantity::TMax,
        Quantity::RelativeHumidity,
        Quantity::VapourPressure,
        Quantity::Precipitation,
        Quantity::PrecipitationLight,
        Quantity::PrecipitationHeavy,
        Quantity::SolarRadiation,
        Quantity::Wind,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Quantity::TMin => "t_min",
            Quantity::TMax => "t_max",
            Quantity::RelativeHumidity => "relative_humidity",
            Quantity::VapourPressure => "vapour_pressure",
            Quantity::Precipitation => "precipitation",
            Quantity::PrecipitationLight => "precipitation_light",
            Quantity::PrecipitationHeavy => "precipitation_heavy",
            Quantity::SolarRadiation => "solar_radiation",
            Quantity::Wind => "wind",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.name() == name)
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|&q| q == self).unwrap()
    }

    fn absolute(self) -> bool {
        matches!(self, Quantity::TMin | Quantity::TMax)
    }
}

const NQ: usize = Quantity::ALL.len();

/// Daily series of one climate model and scenario, averaged over the cells of the box.
#[derive(Clone, Debug, Default)]
pub struct DailyBox {
    pub year: Vec<i32>,
    /// Calendar month, 1-12.
    pub month: Vec<u8>,
    pub t_min_c: Vec<f64>,
    pub t_max_c: Vec<f64>,
    pub relative_humidity_percent: Vec<f64>,
    pub precipitation_mm: Vec<f64>,
}

impl DailyBox {
    pub fn len(&self) -> usize {
        self.year.len()
    }

    pub fn is_empty(&self) -> bool {
        self.year.is_empty()
    }

    pub fn push(&mut self, year: i32, month: u8, t_min: f64, t_max: f64, rh: f64, precip: f64) {
        self.year.push(year);
        self.month.push(month);
        self.t_min_c.push(t_min);
        self.t_max_c.push(t_max);
        self.relative_humidity_percent.push(rh);
        self.precipitation_mm.push(precip);
    }
}

/// Quantile `q` (0 to 1, linear interpolation) of the wet-day precipitation (at least `wet_mm`)
/// in the years `base.0..=base.1`; `None` without wet days.
pub fn heavy_threshold(days: &DailyBox, base: (i32, i32), wet_mm: f64, q: f64) -> Option<f64> {
    let mut wet: Vec<f64> = (0..days.len())
        .filter(|&i| {
            (base.0..=base.1).contains(&days.year[i]) && days.precipitation_mm[i] >= wet_mm
        })
        .map(|i| days.precipitation_mm[i])
        .collect();
    if wet.is_empty() {
        return None;
    }
    wet.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pos = q.clamp(0.0, 1.0) * (wet.len() - 1) as f64;
    let (lo, hi) = (pos.floor() as usize, pos.ceil() as usize);
    Some(wet[lo] + (wet[hi] - wet[lo]) * (pos - lo as f64))
}

/// Monthly statistics of one year, in the order of [`Quantity::ALL`]. The slots of the two
/// precipitation quantities hold intermediate values: slot 5 the weighted heavy mass
/// `mean(w(P) P)` and slot 6 the heavy-day intensity (see [`monthly_fields`]).
type MonthFields = [f64; NQ];

/// Number of days per month that define the heavy-day intensity (about 10 % of the days).
pub const HEAVY_DAYS_PER_MONTH: usize = 3;

/// Monthly fields of every year of `days` (years with all twelve months only):
///
/// - temperatures and relative humidity: monthly means; vapour pressure: monthly mean of
///   `RH / 100 * e_s(mean)`;
/// - precipitation: monthly mean daily rate, mm per day;
/// - heavy-day intensity: the mean of the [`HEAVY_DAYS_PER_MONTH`] largest daily totals of the month;
/// - heavy mass: the monthly mean of `w(P) P` with the weight `w = min(P / heavy_mm, 1)` of
///   [`crate::pgw::PgwPattern`], the share of the precipitation that the heavy-day rate of the
///   application acts on.
pub fn monthly_fields(days: &DailyBox, heavy_mm: f64) -> BTreeMap<i32, [MonthFields; 12]> {
    let mut acc: BTreeMap<(i32, u8), (MonthFields, Vec<f64>)> = BTreeMap::new();
    for i in 0..days.len() {
        let (tn, tx, rh, p) = (
            days.t_min_c[i],
            days.t_max_c[i],
            days.relative_humidity_percent[i],
            days.precipitation_mm[i],
        );
        let es = 0.5 * (saturation_vapour_pressure(tn) + saturation_vapour_pressure(tx));
        let ea = rh / 100.0 * es;
        let e = acc.entry((days.year[i], days.month[i])).or_default();
        let w = if heavy_mm > 0.0 {
            (p / heavy_mm).clamp(0.0, 1.0)
        } else {
            1.0
        };
        for (slot, v) in
            e.0.iter_mut()
                .zip([tn, tx, rh, ea, p, w * p, 0.0, 0.0, 0.0])
        {
            *slot += v;
        }
        e.1.push(p);
    }
    let mut out: BTreeMap<i32, [MonthFields; 12]> = BTreeMap::new();
    let mut count: BTreeMap<i32, usize> = BTreeMap::new();
    for ((year, month), (sum, mut values)) in acc {
        let n = values.len() as f64;
        values.sort_by(|a, b| b.partial_cmp(a).unwrap());
        let top = &values[..HEAVY_DAYS_PER_MONTH.min(values.len())];
        let months = out.entry(year).or_insert([[0.0; NQ]; 12]);
        let cell = &mut months[usize::from(month - 1)];
        for (slot, v) in cell.iter_mut().zip(sum) {
            *slot = v / n;
        }
        cell[6] = top.iter().sum::<f64>() / top.len() as f64;
        *count.entry(year).or_default() += 1;
    }
    out.retain(|y, _| count[y] == 12);
    out
}

/// One month of a model's box-mean monthly output (the larger ensemble of CMIP6 table Amon, which
/// has no daily resolution): the fields [`monthly_fields`] gives from daily data, without the
/// precipitation split.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonthlyRecord {
    pub year: i32,
    /// Calendar month, 1-12.
    pub month: u8,
    /// Global mean near-surface temperature of the month, K.
    pub global_k: f64,
    pub t_min_c: f64,
    pub t_max_c: f64,
    pub relative_humidity_percent: f64,
    /// Mean daily precipitation, mm per day.
    pub precipitation_mm: f64,
    /// Incoming solar radiation and wind speed (any unit); NaN where the model has none.
    pub solar_radiation: f64,
    pub wind: f64,
}

/// A [`ModelRun`] from monthly records: years with all twelve months only, the annual global mean
/// temperature as the mean of its months. The precipitation split slots (weighted mass, heavy-day
/// intensity) stay zero, so the closure of [`fit_model`] gives the light-day sensitivity the value of
/// the total.
pub fn monthly_run(records: &[MonthlyRecord], fit_from: i32) -> ModelRun {
    let mut fields: BTreeMap<i32, [MonthFields; 12]> = BTreeMap::new();
    let mut count: BTreeMap<i32, usize> = BTreeMap::new();
    let mut global: BTreeMap<i32, f64> = BTreeMap::new();
    for r in records {
        let es =
            0.5 * (saturation_vapour_pressure(r.t_min_c) + saturation_vapour_pressure(r.t_max_c));
        let cell = &mut fields.entry(r.year).or_insert([[0.0; NQ]; 12])[usize::from(r.month - 1)];
        cell[Quantity::TMin.index()] = r.t_min_c;
        cell[Quantity::TMax.index()] = r.t_max_c;
        cell[Quantity::RelativeHumidity.index()] = r.relative_humidity_percent;
        cell[Quantity::VapourPressure.index()] = r.relative_humidity_percent / 100.0 * es;
        cell[Quantity::Precipitation.index()] = r.precipitation_mm;
        cell[Quantity::SolarRadiation.index()] = if r.solar_radiation.is_finite() {
            r.solar_radiation
        } else {
            0.0
        };
        cell[Quantity::Wind.index()] = if r.wind.is_finite() { r.wind } else { 0.0 };
        *count.entry(r.year).or_default() += 1;
        *global.entry(r.year).or_default() += r.global_k / 12.0;
    }
    fields.retain(|y, _| count[y] == 12);
    global.retain(|y, _| count[y] == 12);
    ModelRun {
        global_k: global,
        fields,
        fit_from,
    }
}

/// One model run (history spliced to one scenario): global mean temperature and monthly fields by year.
#[derive(Clone, Debug)]
pub struct ModelRun {
    /// Annual global mean surface temperature (K or degrees C: only differences are used).
    pub global_k: BTreeMap<i32, f64>,
    pub fields: BTreeMap<i32, [MonthFields; 12]>,
    /// First year this run contributes to the fit (later years of the same model reuse the history).
    pub fit_from: i32,
}

/// Fitted sensitivities of one model.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelPattern {
    /// `slope[quantity][month]`, per K of global warming.
    pub slope: [[f64; 12]; NQ],
    /// Standard error of the slopes (diagnostic only, see the module documentation).
    pub standard_error: [[f64; 12]; NQ],
    pub heavy_threshold_mm: f64,
    /// Range of the smoothed global warming used in the fit, K.
    pub warming_range_k: (f64, f64),
    /// Number of years in the fit.
    pub years: usize,
}

impl ModelPattern {
    /// The mean of several fits (for example the regional models driven by one global model, so
    /// that a driver with many regional runs does not weigh more than one with a single run).
    /// Slopes and standard errors are averaged; the warming range spans the members.
    pub fn average(models: &[ModelPattern]) -> Option<ModelPattern> {
        let n = models.len() as f64;
        let first = models.first()?;
        let mut out = first.clone();
        out.slope = [[0.0; 12]; NQ];
        out.standard_error = [[0.0; 12]; NQ];
        out.heavy_threshold_mm = 0.0;
        out.warming_range_k = (f64::INFINITY, f64::NEG_INFINITY);
        out.years = 0;
        for m in models {
            for q in 0..NQ {
                for k in 0..12 {
                    out.slope[q][k] += m.slope[q][k] / n;
                    out.standard_error[q][k] += m.standard_error[q][k] / n;
                }
            }
            out.heavy_threshold_mm += m.heavy_threshold_mm / n;
            out.warming_range_k.0 = out.warming_range_k.0.min(m.warming_range_k.0);
            out.warming_range_k.1 = out.warming_range_k.1.max(m.warming_range_k.1);
            out.years += m.years;
        }
        Some(out)
    }
}

/// Centred running mean with half-width `h`; years without a full window are dropped.
fn smooth(series: &BTreeMap<i32, f64>, h: i32) -> BTreeMap<i32, f64> {
    series
        .keys()
        .filter_map(|&y| {
            let w: Vec<f64> = (y - h..=y + h)
                .filter_map(|k| series.get(&k).copied())
                .collect();
            (w.len() == (2 * h + 1) as usize).then(|| (y, w.iter().sum::<f64>() / w.len() as f64))
        })
        .collect()
}

/// Fits the sensitivities of one model from its scenario runs. `base` is the baseline period
/// (inclusive years), `half_width` the half-width of the smoothing window in years.
pub fn fit_model(
    runs: &[ModelRun],
    base: (i32, i32),
    half_width: i32,
    heavy_threshold_mm: f64,
) -> Result<ModelPattern, String> {
    let mut sxy = [[0.0f64; 12]; NQ];
    let mut syy = [[0.0f64; 12]; NQ];
    let mut sxx = 0.0;
    let mut n = 0usize;
    let mut heavy_share = [0.0f64; 12];
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for run in runs {
        let base_years = base.0..=base.1;
        let g_base = mean_over(&run.global_k, &base_years)
            .ok_or("baseline years missing in a global temperature series")?;
        let g = smooth(&run.global_k, half_width);
        // Baseline means and smoothed series per quantity and month.
        let mut base_mean = [[0.0f64; 12]; NQ];
        let mut series: Vec<Vec<BTreeMap<i32, f64>>> = vec![vec![BTreeMap::new(); 12]; NQ];
        for q in 0..NQ {
            for m in 0..12 {
                let s: BTreeMap<i32, f64> = run.fields.iter().map(|(&y, f)| (y, f[m][q])).collect();
                base_mean[q][m] = mean_over(&s, &base_years).ok_or("baseline years missing")?;
                series[q][m] = smooth(&s, half_width);
            }
        }
        for (m, share) in heavy_share.iter_mut().enumerate() {
            // Heavy mass over total precipitation of the baseline period (the same in all runs).
            *share = base_mean[5][m] / base_mean[Quantity::Precipitation.index()][m].max(1e-12);
        }
        for (&y, &gs) in &g {
            if y < run.fit_from {
                continue;
            }
            let x = gs - g_base;
            n += 1;
            sxx += x * x;
            lo = lo.min(x);
            hi = hi.max(x);
            for q in 0..NQ {
                for m in 0..12 {
                    let Some(&v) = series[q][m].get(&y) else {
                        continue;
                    };
                    let d = if Quantity::ALL[q].absolute() {
                        v - base_mean[q][m]
                    } else if base_mean[q][m] > 0.0 {
                        (v - base_mean[q][m]) / base_mean[q][m]
                    } else {
                        0.0
                    };
                    sxy[q][m] += x * d;
                    syy[q][m] += d * d;
                }
            }
        }
    }
    if n < 3 || sxx <= 0.0 {
        return Err("no global warming signal in the fitted years".into());
    }
    let mut slope = [[0.0; 12]; NQ];
    let mut se = [[0.0; 12]; NQ];
    for q in 0..NQ {
        for m in 0..12 {
            slope[q][m] = sxy[q][m] / sxx;
            let rss = (syy[q][m] - slope[q][m] * sxy[q][m]).max(0.0);
            se[q][m] = (rss / (n as f64 - 1.0) / sxx).sqrt();
        }
    }
    // Light-day sensitivity by closure: applying `s` to the weight-free part and the heavy-day
    // sensitivity `s_x` to the heavy part must give the model's total precipitation change,
    // `s_tot = (1 - f) s + f s_x`, with `f` the baseline share of the heavy mass.
    let (pt, pl, ph) = (
        Quantity::Precipitation.index(),
        Quantity::PrecipitationLight.index(),
        Quantity::PrecipitationHeavy.index(),
    );
    for m in 0..12 {
        let f = heavy_share[m].clamp(0.0, 0.95);
        slope[pl][m] = (slope[pt][m] - f * slope[ph][m]) / (1.0 - f);
        se[pl][m] = se[pt][m] / (1.0 - f);
    }
    Ok(ModelPattern {
        slope,
        standard_error: se,
        heavy_threshold_mm,
        warming_range_k: (lo, hi),
        years: n,
    })
}

fn mean_over(series: &BTreeMap<i32, f64>, years: &std::ops::RangeInclusive<i32>) -> Option<f64> {
    let v: Vec<f64> = series.range(years.clone()).map(|(_, &x)| x).collect();
    (v.len() == (years.end() - years.start() + 1) as usize)
        .then(|| v.iter().sum::<f64>() / v.len() as f64)
}

/// Multi-model pattern of one place: mean and spread of the model slopes.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternEnsemble {
    pub mean: [[f64; 12]; NQ],
    /// Sample standard deviation across models (n - 1).
    pub sd: [[f64; 12]; NQ],
    pub min: [[f64; 12]; NQ],
    pub max: [[f64; 12]; NQ],
    /// Mean heavy-day threshold, mm per day.
    pub heavy_day_mm: f64,
    pub models: usize,
}

impl PatternEnsemble {
    pub fn combine(models: &[ModelPattern]) -> Option<Self> {
        let n = models.len();
        if n == 0 {
            return None;
        }
        let mut out = Self {
            mean: [[0.0; 12]; NQ],
            sd: [[0.0; 12]; NQ],
            min: [[f64::INFINITY; 12]; NQ],
            max: [[f64::NEG_INFINITY; 12]; NQ],
            heavy_day_mm: models.iter().map(|m| m.heavy_threshold_mm).sum::<f64>() / n as f64,
            models: n,
        };
        for q in 0..NQ {
            for m in 0..12 {
                let v: Vec<f64> = models.iter().map(|p| p.slope[q][m]).collect();
                let mean = v.iter().sum::<f64>() / n as f64;
                out.mean[q][m] = mean;
                out.sd[q][m] = if n > 1 {
                    (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n as f64 - 1.0)).sqrt()
                } else {
                    0.0
                };
                out.min[q][m] = v.iter().cloned().fold(f64::INFINITY, f64::min);
                out.max[q][m] = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            }
        }
        Some(out)
    }

    /// This (daily-resolution) ensemble with the quantities that the monthly ensemble `monthly` has
    /// more models for: temperatures, humidity, vapour pressure, total precipitation, solar radiation
    /// and wind are taken from `monthly` (mean and spread). The precipitation split keeps what the
    /// daily models say about the difference between heavy and light days: the heavy and light
    /// sensitivities are shifted by the same amount as the total, `s' = s + (s_tot_monthly - s_tot)`,
    /// so `s_heavy - s_light` stays that of the daily models (the intensification is the more robust
    /// signal, the total change the circulation-dependent one). The models count and the heavy-day
    /// threshold stay with the daily ensemble.
    pub fn with_monthly(&self, monthly: &PatternEnsemble) -> PatternEnsemble {
        self.with_quantities(
            monthly,
            &[
                Quantity::TMin,
                Quantity::TMax,
                Quantity::RelativeHumidity,
                Quantity::VapourPressure,
                Quantity::Precipitation,
                Quantity::SolarRadiation,
                Quantity::Wind,
            ],
        )
    }

    /// This ensemble with only the total precipitation sensitivity taken from `regional` (for example
    /// regional climate model runs, where the global models' summer drying is a known bias of the
    /// coarse grid): temperatures, humidity, radiation and wind stay as they are. The heavy and light
    /// sensitivities are shifted by the change of the total as in [`PatternEnsemble::with_monthly`], so
    /// the intensification (heavy minus light) of this ensemble is kept. The model count is that of
    /// `self`: the number of models of `regional` is the caller's to report.
    pub fn with_regional_precipitation(&self, regional: &PatternEnsemble) -> PatternEnsemble {
        let mut out = self.with_quantities(regional, &[Quantity::Precipitation]);
        out.models = self.models;
        out
    }

    /// Takes the listed quantities (mean and spread) from `other` and moves the heavy and light
    /// precipitation sensitivities by the change of the total, when the total is among them.
    fn with_quantities(&self, other: &PatternEnsemble, take: &[Quantity]) -> PatternEnsemble {
        let mut out = self.clone();
        for &q in take {
            let i = q.index();
            out.mean[i] = other.mean[i];
            out.sd[i] = other.sd[i];
            out.min[i] = other.min[i];
            out.max[i] = other.max[i];
        }
        if take.contains(&Quantity::Precipitation) {
            let pt = Quantity::Precipitation.index();
            for m in 0..12 {
                let shift = other.mean[pt][m] - self.mean[pt][m];
                for q in [Quantity::PrecipitationLight, Quantity::PrecipitationHeavy] {
                    let i = q.index();
                    out.mean[i][m] += shift;
                    out.min[i][m] += shift;
                    out.max[i][m] += shift;
                }
            }
        }
        out.models = other.models;
        out
    }

    /// Mean sensitivity of `q` in `month` (1-12).
    pub fn get(&self, q: Quantity, month: u8) -> f64 {
        self.mean[q.index()][usize::from(month - 1)]
    }

    /// Spread (standard deviation across models) of `q` in `month` (1-12).
    pub fn spread(&self, q: Quantity, month: u8) -> f64 {
        self.sd[q.index()][usize::from(month - 1)]
    }
}

/// Header of the pattern table.
pub const TABLE_HEADER: &str = "unit,month,quantity,mean,sd,min,max,models";

/// Writes patterns per unit (`*` = every unit without its own entry) as CSV: one row per unit,
/// quantity and month; month 0 and quantity `heavy_day_mm` hold the threshold.
pub fn write_table(patterns: &BTreeMap<String, PatternEnsemble>) -> String {
    let mut out = format!("{TABLE_HEADER}\n");
    for (unit, p) in patterns {
        out.push_str(&format!(
            "{unit},0,heavy_day_mm,{:.4},0,{:.4},{:.4},{}\n",
            p.heavy_day_mm, p.heavy_day_mm, p.heavy_day_mm, p.models
        ));
        for (qi, q) in Quantity::ALL.iter().enumerate() {
            for m in 0..12 {
                out.push_str(&format!(
                    "{unit},{},{},{:.6},{:.6},{:.6},{:.6},{}\n",
                    m + 1,
                    q.name(),
                    p.mean[qi][m],
                    p.sd[qi][m],
                    p.min[qi][m],
                    p.max[qi][m],
                    p.models
                ));
            }
        }
    }
    out
}

/// Parses [`write_table`] output.
pub fn parse_table(text: &str) -> Result<BTreeMap<String, PatternEnsemble>, String> {
    let mut out: BTreeMap<String, PatternEnsemble> = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        if i == 0 {
            if line.trim() != TABLE_HEADER {
                return Err(format!("pattern table header must be {TABLE_HEADER:?}"));
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split(',').collect();
        if f.len() != 8 {
            return Err(format!("pattern table line {}: expected 8 fields", i + 1));
        }
        let num = |k: usize| {
            f[k].trim()
                .parse::<f64>()
                .map_err(|_| format!("pattern table line {}: bad number {:?}", i + 1, f[k]))
        };
        let month: usize = f[1]
            .trim()
            .parse()
            .map_err(|_| format!("line {}: bad month", i + 1))?;
        let entry = out
            .entry(f[0].trim().to_string())
            .or_insert(PatternEnsemble {
                mean: [[0.0; 12]; NQ],
                sd: [[0.0; 12]; NQ],
                min: [[0.0; 12]; NQ],
                max: [[0.0; 12]; NQ],
                heavy_day_mm: 0.0,
                models: 0,
            });
        entry.models = num(7)? as usize;
        if f[2].trim() == "heavy_day_mm" {
            entry.heavy_day_mm = num(3)?;
            continue;
        }
        let q = Quantity::from_name(f[2].trim())
            .ok_or_else(|| format!("pattern table line {}: unknown quantity {:?}", i + 1, f[2]))?
            .index();
        if !(1..=12).contains(&month) {
            return Err(format!("pattern table line {}: month out of range", i + 1));
        }
        entry.mean[q][month - 1] = num(3)?;
        entry.sd[q][month - 1] = num(4)?;
        entry.min[q][month - 1] = num(5)?;
        entry.max[q][month - 1] = num(6)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic daily box with a linear trend: t_min, t_max, constant RH, precipitation with a
    /// light and a heavy day per month, scaled by known sensitivities per K of `g(year)`.
    fn synthetic(
        years: std::ops::RangeInclusive<i32>,
        g: impl Fn(i32) -> f64,
        k: &Sens,
    ) -> DailyBox {
        let mut d = DailyBox::default();
        for y in years {
            let x = g(y);
            for month in 1..=12u8 {
                let seasonal = f64::from(month);
                for day in 0..6 {
                    let heavy = day >= 3;
                    let base_p = if heavy { 30.0 } else { 2.0 + f64::from(day) }; // 2, 3, 4 and 3 x 30 mm
                    let rate = if heavy { k.heavy } else { k.light };
                    d.push(
                        y,
                        month,
                        2.0 + seasonal + k.t_min * x,
                        8.0 + seasonal + k.t_max * x + f64::from(day),
                        70.0 * (1.0 + k.rh * x),
                        base_p * (1.0 + rate * x),
                    );
                }
            }
        }
        d
    }

    struct Sens {
        t_min: f64,
        t_max: f64,
        rh: f64,
        light: f64,
        heavy: f64,
    }

    fn sens() -> Sens {
        Sens {
            t_min: 1.2,
            t_max: 1.5,
            rh: -0.004,
            light: -0.02,
            heavy: 0.07,
        }
    }

    fn run_from(d: &DailyBox, g: impl Fn(i32) -> f64, fit_from: i32, thr: f64) -> ModelRun {
        let fields = monthly_fields(d, thr);
        let global_k = fields.keys().map(|&y| (y, g(y))).collect();
        ModelRun {
            global_k,
            fields,
            fit_from,
        }
    }

    #[test]
    fn recovers_known_sensitivities_from_a_linear_trend() {
        let g = |y: i32| 0.02 * (f64::from(y) - 1999.5); // zero mean over the baseline
        let k = sens();
        let d = synthetic(1950..=2100, g, &k);
        let thr = 10.0; // between the 5 mm light day and the 30 mm heavy day, fixed in the baseline
        let run = run_from(&d, g, 1960, thr);
        let m = fit_model(&[run], (1985, 2014), 10, thr).unwrap();
        for month in 0..12 {
            assert!((m.slope[Quantity::TMin.index()][month] - k.t_min).abs() < 1e-9);
            assert!((m.slope[Quantity::TMax.index()][month] - k.t_max).abs() < 1e-9);
            assert!((m.slope[Quantity::RelativeHumidity.index()][month] - k.rh).abs() < 1e-9);
            // Closure: s = (s_tot - f s_x) / (1 - f); with P_h = 10 mm the weights of the 2, 3, 4 mm
            // days are 0.2, 0.3, 0.4, so sum(wP) = 2.9 + 90 of 99 mm and s_tot = (9 L + 90 H) / 99.
            let light = (9.0 * k.light - 2.9 * k.heavy) / 6.1;
            assert!((m.slope[Quantity::PrecipitationLight.index()][month] - light).abs() < 1e-3);
            let total = (9.0 * k.light + 90.0 * k.heavy) / 99.0;
            assert!((m.slope[Quantity::Precipitation.index()][month] - total).abs() < 1e-9);
            assert!((m.slope[Quantity::PrecipitationHeavy.index()][month] - k.heavy).abs() < 1e-9);
            assert!(m.standard_error[0][month] < 1e-6);
        }
        assert!(m.warming_range_k.1 > 1.7);
    }

    #[test]
    fn vapour_pressure_follows_clausius_clapeyron_at_constant_humidity() {
        // With constant relative humidity the fitted vapour pressure sensitivity per K of global
        // warming is the Clausius-Clapeyron rate (6-7 % per K at mid-latitude temperatures) times
        // the local warming per K of global warming (1.2-1.5 here): 7-11 % per K.
        let k = Sens { rh: 0.0, ..sens() };
        let g = |y: i32| 0.015 * (f64::from(y) - 1999.5);
        let d = synthetic(1950..=2100, g, &k);
        let m = fit_model(&[run_from(&d, g, 1960, 10.0)], (1985, 2014), 10, 10.0).unwrap();
        for month in 0..12 {
            let s = m.slope[Quantity::VapourPressure.index()][month];
            assert!((0.07..0.115).contains(&s), "month {} slope {s}", month + 1);
        }
        // The CC rate falls with temperature: winter above summer.
        assert!(m.slope[3][0] > m.slope[3][6]);
    }

    #[test]
    fn heavy_fields_are_the_top_days_and_the_weighted_mass() {
        let g = |y: i32| 0.02 * f64::from(y - 1950);
        let d = synthetic(1950..=1960, g, &sens());
        for (&y, months) in &monthly_fields(&d, 10.0) {
            let x = g(y);
            for f in months {
                let (total, mass, top) = (f[4], f[5], f[6]);
                assert!(mass <= total + 1e-12 && mass > 0.9 * total);
                assert!((top - 30.0 * (1.0 + sens().heavy * x)).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn heavy_threshold_is_the_wet_day_quantile() {
        let mut d = DailyBox::default();
        for p in [0.0, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0] {
            d.push(2000, 1, 0.0, 5.0, 80.0, p);
        }
        // Wet days (>= 1 mm): 1, 2, 3, 4, 5. Median 3, 0.9 quantile 4.6.
        assert!((heavy_threshold(&d, (2000, 2000), 1.0, 0.5).unwrap() - 3.0).abs() < 1e-12);
        assert!((heavy_threshold(&d, (2000, 2000), 1.0, 0.9).unwrap() - 4.6).abs() < 1e-12);
        assert!(heavy_threshold(&d, (1990, 1999), 1.0, 0.5).is_none());
    }

    #[test]
    fn pooled_scenarios_count_history_once_and_agree() {
        let k = sens();
        let slow = |y: i32| 0.01 * f64::from(y - 1950);
        let fast = |y: i32| {
            if y < 2015 {
                slow(y)
            } else {
                slow(2014) + 0.04 * f64::from(y - 2014)
            }
        };
        let d_a = synthetic(1950..=2100, slow, &k);
        let d_b = synthetic(1950..=2100, fast, &k);
        let runs = [
            run_from(&d_a, slow, 1960, 10.0),
            run_from(&d_b, fast, 2015, 10.0),
        ];
        let m = fit_model(&runs, (1985, 2014), 10, 10.0).unwrap();
        assert!((m.slope[0][3] - k.t_min).abs() < 1e-9);
        // History years of the second run are not counted again: 1960..=2090 plus 2015..=2090.
        assert_eq!(m.years, (2090 - 1960 + 1) + (2090 - 2015 + 1));
    }

    #[test]
    fn no_signal_is_an_error() {
        let g = |_y: i32| 0.0;
        let d = synthetic(1950..=2100, g, &sens());
        assert!(fit_model(&[run_from(&d, g, 1960, 10.0)], (1985, 2014), 10, 10.0).is_err());
    }

    #[test]
    fn ensemble_mean_spread_and_table_roundtrip() {
        let mk = |a: f64| {
            let mut slope = [[0.0; 12]; NQ];
            slope[0] = [a; 12];
            ModelPattern {
                slope,
                standard_error: [[0.0; 12]; NQ],
                heavy_threshold_mm: 10.0 + a,
                warming_range_k: (0.0, 3.0),
                years: 100,
            }
        };
        let e = PatternEnsemble::combine(&[mk(1.0), mk(2.0), mk(3.0)]).unwrap();
        assert!((e.get(Quantity::TMin, 5) - 2.0).abs() < 1e-12);
        assert!((e.spread(Quantity::TMin, 5) - 1.0).abs() < 1e-12); // sd of 1, 2, 3 (n - 1)
        assert_eq!((e.min[0][0], e.max[0][0]), (1.0, 3.0));
        assert!((e.heavy_day_mm - 12.0).abs() < 1e-12);
        let mut table = BTreeMap::new();
        table.insert("*".to_string(), e.clone());
        let parsed = parse_table(&write_table(&table)).unwrap();
        let back = &parsed["*"];
        assert_eq!(back.models, 3);
        assert!((back.mean[0][7] - 2.0).abs() < 1e-5 && (back.heavy_day_mm - 12.0).abs() < 1e-3);
        assert!(parse_table("bad header\n").is_err());
    }

    fn records(trend_p: f64) -> Vec<MonthlyRecord> {
        let mut v = Vec::new();
        for year in 1950..=2100 {
            let g = 0.03 * f64::from(year - 1950);
            for month in 1..=12u8 {
                v.push(MonthlyRecord {
                    year,
                    month,
                    global_k: 14.0 + g,
                    t_min_c: 2.0 + 1.2 * g,
                    t_max_c: 10.0 + 1.5 * g,
                    relative_humidity_percent: 80.0,
                    precipitation_mm: 3.0 * (1.0 + trend_p * g),
                    solar_radiation: 10.0 * (1.0 + 0.01 * g),
                    wind: f64::NAN,
                });
            }
        }
        v
    }

    #[test]
    fn monthly_fit_recovers_known_sensitivities() {
        let run = monthly_run(&records(0.04), 0);
        let p = fit_model(&[run], (1985, 2014), 10, 0.0).unwrap();
        for m in 0..12 {
            assert!((p.slope[Quantity::TMax.index()][m] - 1.5).abs() < 1e-6);
            assert!(
                (p.slope[Quantity::Precipitation.index()][m] - 0.04 / (1.0 + 0.04 * 0.03 * 35.0))
                    .abs()
                    < 5e-3
            );
            assert!((p.slope[Quantity::SolarRadiation.index()][m] - 0.01).abs() < 2e-3);
            assert_eq!(p.slope[Quantity::Wind.index()][m], 0.0);
            // Without a precipitation split the light sensitivity is the total.
            assert!(
                (p.slope[Quantity::PrecipitationLight.index()][m]
                    - p.slope[Quantity::Precipitation.index()][m])
                    .abs()
                    < 1e-12
            );
        }
    }

    #[test]
    fn monthly_totals_shift_the_split_and_keep_its_difference() {
        let daily_model =
            fit_model(&[monthly_run(&records(0.01), 0)], (1985, 2014), 10, 15.0).unwrap();
        let mut daily = PatternEnsemble::combine(&[daily_model]).unwrap();
        for m in 0..12 {
            daily.mean[Quantity::PrecipitationHeavy.index()][m] = 0.07;
            daily.mean[Quantity::PrecipitationLight.index()][m] = 0.0;
        }
        let big = PatternEnsemble::combine(&[
            fit_model(&[monthly_run(&records(0.03), 0)], (1985, 2014), 10, 0.0).unwrap(),
            fit_model(&[monthly_run(&records(0.05), 0)], (1985, 2014), 10, 0.0).unwrap(),
        ])
        .unwrap();
        let merged = daily.with_monthly(&big);
        assert_eq!(merged.models, 2);
        for m in 1..=12u8 {
            let diff = merged.get(Quantity::PrecipitationHeavy, m)
                - merged.get(Quantity::PrecipitationLight, m);
            assert!((diff - 0.07).abs() < 1e-12);
            assert_eq!(
                merged.get(Quantity::Precipitation, m),
                big.get(Quantity::Precipitation, m)
            );
            assert_eq!(merged.get(Quantity::TMax, m), big.get(Quantity::TMax, m));
        }
    }

    #[test]
    fn regional_precipitation_replaces_only_the_total() {
        let mk = |trend: f64, thr: f64| {
            fit_model(&[monthly_run(&records(trend), 0)], (1985, 2014), 10, thr).unwrap()
        };
        let mut base = PatternEnsemble::combine(&[mk(0.01, 15.0), mk(0.02, 15.0)]).unwrap();
        for m in 0..12 {
            base.mean[Quantity::PrecipitationHeavy.index()][m] = 0.07;
            base.mean[Quantity::PrecipitationLight.index()][m] = -0.01;
        }
        let regional = PatternEnsemble::combine(&[mk(0.04, 0.0)]).unwrap();
        let merged = base.with_regional_precipitation(&regional);
        assert_eq!(merged.models, base.models);
        for m in 1..=12u8 {
            assert_eq!(
                merged.get(Quantity::Precipitation, m),
                regional.get(Quantity::Precipitation, m)
            );
            // Everything else stays with the base ensemble.
            for q in [
                Quantity::TMin,
                Quantity::TMax,
                Quantity::RelativeHumidity,
                Quantity::SolarRadiation,
            ] {
                assert_eq!(merged.get(q, m), base.get(q, m));
            }
            let diff = merged.get(Quantity::PrecipitationHeavy, m)
                - merged.get(Quantity::PrecipitationLight, m);
            assert!((diff - 0.08).abs() < 1e-12);
        }
    }

    #[test]
    fn model_average_is_the_mean_of_slopes() {
        let mk = |trend: f64| {
            fit_model(&[monthly_run(&records(trend), 0)], (1985, 2014), 10, 0.0).unwrap()
        };
        let (a, b) = (mk(0.02), mk(0.06));
        let avg = ModelPattern::average(&[a.clone(), b.clone()]).unwrap();
        let pt = Quantity::Precipitation.index();
        for m in 0..12 {
            assert!((avg.slope[pt][m] - 0.5 * (a.slope[pt][m] + b.slope[pt][m])).abs() < 1e-12);
        }
        assert!(ModelPattern::average(&[]).is_none());
    }
}
