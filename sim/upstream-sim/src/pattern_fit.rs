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
//! q(y, m)     monthly mean of a field (t_min, t_max, relative humidity, vapour pressure) or
//!             monthly mean daily precipitation, total, on light days (< P_h) and on heavy days (>= P_h)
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
//! Heavy-day sensitivity: precipitation on days at or above the fixed baseline threshold `P_h`,
//! as a fraction of its baseline mean, per K. It contains changes in intensity and in frequency
//! of heavy days. Light-day sensitivity: the same for the days below `P_h`. Wet-day frequency of
//! the light days is not separated.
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
    /// Precipitation on days below the heavy-day threshold, fractional change per K.
    PrecipitationLight,
    /// Precipitation on days at or above the heavy-day threshold, fractional change per K.
    PrecipitationHeavy,
}

impl Quantity {
    pub const ALL: [Quantity; 7] = [
        Quantity::TMin,
        Quantity::TMax,
        Quantity::RelativeHumidity,
        Quantity::VapourPressure,
        Quantity::Precipitation,
        Quantity::PrecipitationLight,
        Quantity::PrecipitationHeavy,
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

/// Monthly statistics of one year: the fitted quantities as monthly means.
type MonthFields = [f64; NQ];

/// Monthly fields of every year of `days` (years with all twelve months only), for the heavy-day
/// threshold `heavy_mm`. Precipitation is the monthly mean daily rate, mm per day, so that light
/// plus heavy equals total.
pub fn monthly_fields(days: &DailyBox, heavy_mm: f64) -> BTreeMap<i32, [MonthFields; 12]> {
    let mut acc: BTreeMap<(i32, u8), (MonthFields, usize)> = BTreeMap::new();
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
        let (light, heavy) = if p >= heavy_mm { (0.0, p) } else { (p, 0.0) };
        for (slot, v) in e.0.iter_mut().zip([tn, tx, rh, ea, p, light, heavy]) {
            *slot += v;
        }
        e.1 += 1;
    }
    let mut out: BTreeMap<i32, [MonthFields; 12]> = BTreeMap::new();
    let mut count: BTreeMap<i32, usize> = BTreeMap::new();
    for ((year, month), (sum, n)) in acc {
        let months = out.entry(year).or_insert([[0.0; NQ]; 12]);
        for (slot, s) in months[usize::from(month - 1)].iter_mut().zip(sum) {
            *slot = s / n as f64;
        }
        *count.entry(year).or_default() += 1;
    }
    out.retain(|y, _| count[y] == 12);
    out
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
                for day in 0..4 {
                    let heavy = day == 3;
                    let base_p = if heavy { 30.0 } else { 2.0 + f64::from(day) };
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
            assert!((m.slope[Quantity::PrecipitationLight.index()][month] - k.light).abs() < 1e-9);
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
    fn light_plus_heavy_precipitation_is_the_total() {
        let g = |y: i32| 0.02 * f64::from(y - 1950);
        let d = synthetic(1950..=1960, g, &sens());
        for months in monthly_fields(&d, 10.0).values() {
            for f in months {
                let (total, light, heavy) = (f[4], f[5], f[6]);
                assert!((total - (light + heavy)).abs() < 1e-12);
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
}
