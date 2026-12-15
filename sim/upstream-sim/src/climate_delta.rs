//! Warming signal of the game: pattern per place, global warming of a weather day, and the delta.
//!
//! Interface between the climate layer ([`crate::fair`], [`crate::pgw`]), the historical replay and
//! the weather generator. A weather day of year `h` (from the record, or from a generator that
//! reproduces the record's climate) is turned into a day of the game year `y` by
//!
//! ```text
//! dT    = T_game(y) - T_hist(h)                  [GlobalWarming::warming_for_day]
//! day'  = pattern.apply(day, month, dT)          [ClimatePattern::apply]
//! ```
//!
//! Nothing is pre-computed: the caller applies the delta when it reads a day.
//!
//! # Which temperature is `T_hist`
//!
//! The open question of `docs/modules/climate-layer.md`. Decision: the observed global mean
//! temperature (HadCRUT5, Morice et al. 2021, Journal of Geophysical Research: Atmospheres 126,
//! e2019JD032361) defines `T_hist` of every historical day, smoothed with a trailing mean of
//! `window` years (default 20). FaIR defines only changes after the end of the record: for years
//! after the anchor year `a` (the last observed year) the game series is
//!
//! ```text
//! S(y) = O(y)                      y <= a
//! S(y) = O(a) + F(y) - F(a)        y > a                (F = FaIR surface temperature)
//! ```
//!
//! and `T_game(y)` is the trailing mean of `S`. Reasons: during the replay of the record
//! `T_game(y) = T_hist(y)` exactly, so no delta is applied to observed weather (a FaIR-based `T_hist`
//! would add the model error of the historical run, 0.2 K for 2011-2020 with the central parameters,
//! to every day); the future warming is the model's response to the emissions, which is what the
//! player changes; the anchoring makes FaIR's offset irrelevant. The alternative
//! ([`HistoricalBasis::Fair`]) uses `F` for both and is kept for experiments and for scenarios
//! without an observed record. The trailing mean (rather than a centred one) lets the game compute
//! `T_game` in the year it simulates, without knowing the future; the same lag enters `T_hist`, so the
//! difference `dT` is not biased by it as long as the trend is steady.
//!
//! # Interface for a weather generator
//!
//! A generator of years after the record, calibrated on the record years `a..=b`, produces weather of
//! the climate of those years. Its warming is
//! [`GlobalWarming::warming_vs_reference`]`(game_year, (a, b))`; its days are perturbed with the
//! same [`ClimatePattern::apply`]. A resampled day of record year `h` uses
//! [`GlobalWarming::warming_for_day`].
//!
//! Units: temperature in degrees C or K (differences), precipitation in mm per day, vapour
//! pressure in kPa; sensitivities per K of global warming.

use std::collections::BTreeMap;

use crate::climate::DailyWeather;
use crate::pattern_fit::{PatternEnsemble, Quantity};
use crate::pgw::PgwPattern;

/// Pattern of one place: the PGW pattern plus the change of relative humidity.
#[derive(Clone, Debug, PartialEq)]
pub struct ClimatePattern {
    pub pgw: PgwPattern,
    /// Fractional change of relative humidity per K of global warming, 1 per K. Zero is the constant
    /// relative humidity assumption of [`PgwPattern`]; CMIP6 land values are slightly negative.
    pub relative_humidity_per_k: [f64; 12],
    /// Fractional change of total precipitation per K of global warming, 1 per K: the monthly total
    /// the light and heavy sensitivities of `pgw` must reproduce on the record they are applied to
    /// (see [`ClimatePattern::with_closure`]).
    pub precipitation_total_per_k: [f64; 12],
    /// Fractional change of incoming solar radiation per K of global warming, 1 per K. Zero when
    /// the pattern has no radiation signal (the default).
    pub solar_radiation_per_k: [f64; 12],
    /// Fractional change of wind speed per K of global warming, 1 per K. Zero by default.
    pub wind_per_k: [f64; 12],
}

/// How the vapour pressure of a warmed day follows its temperature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HumidityMode {
    /// Relative humidity follows the pattern (constant relative humidity plus the pattern's change).
    #[default]
    Pattern,
    /// Relative humidity constant, whatever the pattern says.
    ConstantRelativeHumidity,
    /// Vapour pressure unchanged: relative humidity falls with the warming (an upper bound of the
    /// evaporative demand, used to bracket the effect of the humidity assumption).
    FixedVapourPressure,
}

/// Gauge undercatch factors of the land column (calibrated `snow_correction`, `rain_correction`, and
/// the temperatures between which precipitation turns from snow to rain). The column multiplies the
/// measured precipitation of a day by `rain_fraction * rain_correction + (1 - rain_fraction) *
/// snow_correction`, so a day that turns from snow to rain through warming would lose
/// `1 - rain_correction / snow_correction` of its water although the true precipitation of the
/// weather system is unchanged. Conserving the true precipitation (the pattern scales the true
/// precipitation, not the gauge value) scales the measured value of the warmed day by the inverse
/// ratio of the factors ([`Undercatch::ratio`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Undercatch {
    pub snow_correction: f64,
    pub rain_correction: f64,
    /// Mean temperature above which all precipitation is rain, degrees C.
    pub t_rain: f64,
    /// Mean temperature below which all precipitation is snow, degrees C.
    pub t_snow: f64,
}

impl Undercatch {
    /// Combined correction factor of a day of mean temperature `t_mean_c`.
    pub fn factor(&self, t_mean_c: f64) -> f64 {
        let rain = if t_mean_c >= self.t_rain {
            1.0
        } else if t_mean_c <= self.t_snow || self.t_rain <= self.t_snow {
            0.0
        } else {
            (t_mean_c - self.t_snow) / (self.t_rain - self.t_snow)
        };
        rain * self.rain_correction + (1.0 - rain) * self.snow_correction
    }

    /// Factor that the measured precipitation of a day at `t_old_c` gets when its temperature
    /// becomes `t_new_c`: `factor(t_old) / factor(t_new)`.
    pub fn ratio(&self, t_old_c: f64, t_new_c: f64) -> f64 {
        self.factor(t_old_c) / self.factor(t_new_c).max(f64::MIN_POSITIVE)
    }
}

/// Baseline share of the heavy-day weighted precipitation `sum w P / sum P` per calendar month for
/// the days `(month 1-12, precipitation mm)`, with the weight `w = min(P / heavy_day_mm, 1)` of
/// [`PgwPattern`]. The share enters the closure of [`ClimatePattern::with_closure`].
pub fn heavy_share_of_record(
    days: impl Iterator<Item = (u8, f64)>,
    heavy_day_mm: f64,
) -> [f64; 12] {
    let mut weighted = [0.0; 12];
    let mut total = [0.0; 12];
    for (month, p) in days {
        let w = if heavy_day_mm > 0.0 {
            (p / heavy_day_mm).clamp(0.0, 1.0)
        } else {
            1.0
        };
        weighted[usize::from(month - 1)] += w * p;
        total[usize::from(month - 1)] += p;
    }
    let mut out = [0.0; 12];
    for m in 0..12 {
        if total[m] > 0.0 {
            out[m] = weighted[m] / total[m];
        }
    }
    out
}

/// What the perturbation of one unit's weather needs: the pattern (closed on the record it is applied
/// to, see [`ClimatePattern::with_closure`]) and the gauge undercatch factors of the land column that
/// conserve the true precipitation when snow turns to rain ([`Undercatch`]).
///
/// This is the single description of the corrected chain: the offline experiments
/// (`upstream-cli climate perturb`) and the game (post-2023 weather, previews of warmed record years)
/// both perturb weather through [`perturb_day`] with these.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitPerturbation {
    pub pattern: ClimatePattern,
    pub undercatch: Option<Undercatch>,
}

impl UnitPerturbation {
    /// The perturbation of a unit: `pattern` closed with the heavy-day share `heavy_share` of the
    /// record it is applied to (see [`heavy_share_of_record`]) when given, and the gauge factors.
    pub fn new(
        pattern: &ClimatePattern,
        heavy_share: Option<&[f64; 12]>,
        undercatch: Option<Undercatch>,
    ) -> Self {
        Self {
            pattern: heavy_share.map_or_else(|| pattern.clone(), |s| pattern.with_closure(s)),
            undercatch,
        }
    }
}

/// Pressure assumed for the daily weather of the perturbation, kPa (the pattern does not use it).
const PERTURBATION_PRESSURE_KPA: f64 = 96.0;

/// Perturbs the weather of one day in place: `values` holds `units x 6` numbers in forcing order
/// (precipitation, t_min, t_max, vapour pressure, solar radiation, wind) of calendar `month` (1-12),
/// `dt_k` is the global warming of the day against the climate it comes from. Every unit goes
/// through [`ClimatePattern::apply_with`] with its own pattern and undercatch; `components` selects
/// the parts of the pattern (its `undercatch` field is ignored, the units carry theirs). One
/// perturbation entry serves all units, otherwise there is one per unit.
pub fn perturb_day(
    values: &mut [f32],
    month: u8,
    dt_k: f64,
    units: &[UnitPerturbation],
    components: &Components,
) {
    if units.is_empty() {
        return;
    }
    for (u, w) in values.chunks_mut(6).enumerate() {
        let unit = &units[u.min(units.len() - 1)];
        let v = |k: usize| f64::from(w[k]);
        let day = DailyWeather {
            precipitation_mm: v(0),
            t_min_c: v(1),
            t_max_c: v(2),
            vapour_pressure_kpa: v(3),
            solar_radiation_mj: v(4),
            wind_2m_ms: v(5),
            pressure_kpa: PERTURBATION_PRESSURE_KPA,
        };
        let components = Components {
            undercatch: unit.undercatch,
            ..*components
        };
        let out = unit.pattern.apply_with(&day, month, dt_k, &components);
        for (k, x) in [
            out.precipitation_mm,
            out.t_min_c,
            out.t_max_c,
            out.vapour_pressure_kpa,
            out.solar_radiation_mj,
            out.wind_2m_ms,
        ]
        .into_iter()
        .enumerate()
        {
            w[k] = x as f32;
        }
    }
}

/// Which parts of a pattern are applied. Used by experiments that attribute a response to
/// temperature, precipitation, humidity, radiation and wind; the game uses [`Components::ALL`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Components {
    pub temperature: bool,
    pub precipitation: bool,
    pub humidity: HumidityMode,
    pub radiation: bool,
    pub wind: bool,
    /// Keep the true precipitation when warming turns snow into rain (see [`Undercatch`]).
    pub undercatch: Option<Undercatch>,
}

impl Components {
    /// Everything the pattern holds.
    pub const ALL: Components = Components {
        temperature: true,
        precipitation: true,
        humidity: HumidityMode::Pattern,
        radiation: true,
        wind: true,
        undercatch: None,
    };
}

/// Deltas of one calendar month for a warming `dT` (see [`climate_delta`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClimateDelta {
    pub t_min_k: f64,
    pub t_max_k: f64,
    /// Fractional change of precipitation on light days.
    pub precipitation_light: f64,
    /// Fractional change of precipitation on heavy days.
    pub precipitation_heavy: f64,
    /// Fractional change of relative humidity.
    pub relative_humidity: f64,
}

/// The deltas for `month` (1-12) and warming `warming_k`: the display values of the observation
/// and preview module. Linear in `warming_k`.
pub fn climate_delta(pattern: &ClimatePattern, month: u8, warming_k: f64) -> ClimateDelta {
    let d = pattern.pgw.monthly_delta(month, warming_k);
    ClimateDelta {
        t_min_k: d.t_min_k,
        t_max_k: d.t_max_k,
        precipitation_light: d.precipitation_light,
        precipitation_heavy: d.precipitation_heavy,
        relative_humidity: pattern.relative_humidity_per_k[usize::from(month - 1)] * warming_k,
    }
}

impl ClimatePattern {
    /// A pattern that changes nothing.
    pub fn none() -> Self {
        Self {
            pgw: PgwPattern::none(),
            relative_humidity_per_k: [0.0; 12],
            precipitation_total_per_k: [0.0; 12],
            solar_radiation_per_k: [0.0; 12],
            wind_per_k: [0.0; 12],
        }
    }

    /// The pattern with the light-day sensitivity closed on a given record: with the baseline
    /// heavy-day share `f` of the record's precipitation (see [`heavy_share_of_record`]) the light
    /// sensitivity is `(s_total - f s_heavy) / (1 - f)`, so that applying the pattern to the days of
    /// that record changes every month's total by `s_total` per K. The fitted light sensitivity of
    /// the ensemble closes on the share of the climate models, whose wet-day statistics (many light
    /// days, few heavy ones) differ from the record's; applying it to the record changed the
    /// totals by about 2.5 times the fitted annual change (Ybbs record, `docs/validation.md`).
    pub fn with_closure(&self, heavy_share: &[f64; 12]) -> Self {
        let mut p = self.clone();
        for (m, &share) in heavy_share.iter().enumerate() {
            let f = share.clamp(0.0, 0.95);
            p.pgw.precipitation_per_k[m] = (self.precipitation_total_per_k[m]
                - f * self.pgw.heavy_precipitation_per_k[m])
                / (1.0 - f);
        }
        p
    }

    /// The pattern with every month's precipitation sensitivity replaced by the mean over the
    /// twelve months (light days, heavy days): the annual change without its seasonal shape. Used
    /// to separate the effect of seasonal precipitation shifts from the annual change.
    pub fn with_flat_precipitation(&self) -> Self {
        let mut p = self.clone();
        let mean = |a: &[f64; 12]| a.iter().sum::<f64>() / 12.0;
        p.pgw.precipitation_per_k = [mean(&self.pgw.precipitation_per_k); 12];
        p.pgw.heavy_precipitation_per_k = [mean(&self.pgw.heavy_precipitation_per_k); 12];
        p
    }

    /// The multi-model mean of a fitted ensemble, with the heavy-day rate limited to the
    /// Clausius-Clapeyron rate (see [`PgwPattern::limit_to_clausius_clapeyron`]) only when `limit_cc`.
    pub fn from_ensemble(e: &PatternEnsemble, limit_cc: bool) -> Self {
        let month = |q: Quantity| {
            let mut a = [0.0; 12];
            for (m, slot) in a.iter_mut().enumerate() {
                *slot = e.get(q, m as u8 + 1);
            }
            a
        };
        Self {
            pgw: PgwPattern {
                t_min_per_k: month(Quantity::TMin),
                t_max_per_k: month(Quantity::TMax),
                precipitation_per_k: month(Quantity::PrecipitationLight),
                heavy_precipitation_per_k: month(Quantity::PrecipitationHeavy),
                heavy_day_mm: e.heavy_day_mm,
                limit_to_clausius_clapeyron: limit_cc,
            },
            relative_humidity_per_k: month(Quantity::RelativeHumidity),
            precipitation_total_per_k: month(Quantity::Precipitation),
            solar_radiation_per_k: month(Quantity::SolarRadiation),
            wind_per_k: month(Quantity::Wind),
        }
    }

    /// Applies the warming `warming_k` to a day of `month` (1-12): temperature and precipitation
    /// by [`PgwPattern::apply`] (relative humidity constant), then the relative humidity change
    /// of the pattern scales the vapour pressure, and solar radiation and wind change by their
    /// fractional sensitivities. Zero warming returns the day unchanged.
    pub fn apply(&self, day: &DailyWeather, month: u8, warming_k: f64) -> DailyWeather {
        self.apply_with(day, month, warming_k, &Components::ALL)
    }

    /// Like [`ClimatePattern::apply`] with only the selected `components`. Without `temperature`
    /// the temperatures stay (and a constant-relative-humidity vapour pressure then stays as well);
    /// without `precipitation` precipitation stays.
    pub fn apply_with(
        &self,
        day: &DailyWeather,
        month: u8,
        warming_k: f64,
        components: &Components,
    ) -> DailyWeather {
        let k = usize::from(month - 1);
        let mut pgw = self.pgw.clone();
        if !components.temperature {
            pgw.t_min_per_k = [0.0; 12];
            pgw.t_max_per_k = [0.0; 12];
        }
        if !components.precipitation {
            pgw.precipitation_per_k = [0.0; 12];
            pgw.heavy_precipitation_per_k = [0.0; 12];
        }
        let mut out = pgw.apply(day, month, warming_k);
        match components.humidity {
            HumidityMode::Pattern => {
                let rh = 1.0 + self.relative_humidity_per_k[k] * warming_k;
                out.vapour_pressure_kpa *= rh.max(0.0);
            }
            HumidityMode::ConstantRelativeHumidity => {}
            HumidityMode::FixedVapourPressure => out.vapour_pressure_kpa = day.vapour_pressure_kpa,
        }
        if let Some(u) = &components.undercatch {
            let t_old = 0.5 * (day.t_min_c + day.t_max_c);
            let t_new = 0.5 * (out.t_min_c + out.t_max_c);
            out.precipitation_mm *= u.ratio(t_old, t_new);
        }
        if components.radiation {
            out.solar_radiation_mj *= (1.0 + self.solar_radiation_per_k[k] * warming_k).max(0.0);
        }
        if components.wind {
            out.wind_2m_ms *= (1.0 + self.wind_per_k[k] * warming_k).max(0.0);
        }
        out
    }
}

/// Which series defines the warming of historical days.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HistoricalBasis {
    /// Observed global mean temperature for the record, FaIR for the change after it.
    Observed,
    /// FaIR for both.
    Fair,
}

/// Annual global mean temperature of the game: observed history, FaIR beyond.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct GlobalWarming {
    observed: BTreeMap<i32, f64>,
    fair: BTreeMap<i32, f64>,
    window: usize,
    basis: HistoricalBasis,
}

impl GlobalWarming {
    /// `observed`: annual anomalies by year (K, any baseline); `window`: years of the trailing mean.
    pub fn new(observed: BTreeMap<i32, f64>, window: usize, basis: HistoricalBasis) -> Self {
        assert!(window >= 1, "window must be at least one year");
        Self {
            observed,
            fair: BTreeMap::new(),
            window,
            basis,
        }
    }

    /// Parses a CSV with a header and the columns `year` and one anomaly column (the second).
    pub fn parse_observed(text: &str) -> Result<BTreeMap<i32, f64>, String> {
        let mut out = BTreeMap::new();
        let mut header_seen = false;
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            if !header_seen {
                header_seen = true;
                continue;
            }
            let mut f = line.split(',');
            let year = f.next().and_then(|v| v.trim().parse().ok());
            let value = f.next().and_then(|v| v.trim().parse().ok());
            match (year, value) {
                (Some(y), Some(v)) => out.insert(y, v),
                _ => return Err(format!("bad temperature series line {}", i + 1)),
            };
        }
        Ok(out)
    }

    /// The last observed year `a`.
    pub fn anchor_year(&self) -> i32 {
        *self
            .observed
            .keys()
            .next_back()
            .expect("empty observed series")
    }

    /// Records the FaIR surface temperature `value` (K, one baseline for all years) of `year`.
    /// The game calls this once per simulated year, in order; a later call replaces a year (a
    /// preview or a changed decision).
    pub fn set_fair(&mut self, year: i32, value: f64) {
        self.fair.insert(year, value);
    }

    /// Last year with a FaIR value.
    pub fn last_fair_year(&self) -> Option<i32> {
        self.fair.keys().next_back().copied()
    }

    /// The annual series `S` (see the module documentation) at `year`, if defined.
    fn series(&self, year: i32) -> Option<f64> {
        let a = self.anchor_year();
        match self.basis {
            HistoricalBasis::Fair => self.fair.get(&year).copied(),
            HistoricalBasis::Observed if year <= a => self.observed.get(&year).copied(),
            HistoricalBasis::Observed => {
                Some(self.observed[&a] + self.fair.get(&year)? - self.fair.get(&a)?)
            }
        }
    }

    fn trailing_mean(&self, year: i32, f: impl Fn(i32) -> Option<f64>) -> Option<f64> {
        let first = year - self.window as i32 + 1;
        let v: Vec<f64> = (first..=year).filter_map(&f).collect();
        // The first years of a series have shorter windows; a gap inside is an error.
        let defined_from = (first..=year).find(|&y| f(y).is_some())?;
        (v.len() as i32 == year - defined_from + 1 && f(year).is_some())
            .then(|| v.iter().sum::<f64>() / v.len() as f64)
    }

    /// Smoothed global temperature that defines the climate of the historical year `year`.
    /// Years after the record return the value of the anchor year.
    pub fn historical_k(&self, year: i32) -> Option<f64> {
        let a = self.anchor_year();
        let y = year.min(a);
        match self.basis {
            HistoricalBasis::Observed => self.trailing_mean(y, |k| self.observed.get(&k).copied()),
            HistoricalBasis::Fair => self.trailing_mean(y, |k| self.fair.get(&k).copied()),
        }
    }

    /// Smoothed global temperature of the game in `year` (record years: the history).
    pub fn game_k(&self, year: i32) -> Option<f64> {
        self.trailing_mean(year, |k| self.series(k))
    }

    /// `T_game(game_year) - T_hist(weather_year)`, K; `None` if a series does not reach the year.
    pub fn warming_for_day(&self, weather_year: i32, game_year: i32) -> Option<f64> {
        Some(self.game_k(game_year)? - self.historical_k(weather_year)?)
    }

    /// Mean historical temperature of the record years `first..=last`, K: the climate state of a
    /// weather generator calibrated on those years.
    pub fn reference_k(&self, first: i32, last: i32) -> Option<f64> {
        let v: Option<Vec<f64>> = (first..=last).map(|y| self.historical_k(y)).collect();
        let v = v?;
        (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
    }

    /// Warming of a generated day of `game_year` against the generator's reference years.
    pub fn warming_vs_reference(&self, game_year: i32, reference: (i32, i32)) -> Option<f64> {
        Some(self.game_k(game_year)? - self.reference_k(reference.0, reference.1)?)
    }
}

/// The day a game year sees: the historical day of `weather_year` in calendar `month` (1-12) warmed to
/// the climate of `game_year`. This is the function the game calls when it reads a day; the cost is
/// a few operations, nothing is cached or pre-computed. `None` if the global temperature series do not
/// reach `game_year` or `weather_year`.
pub fn warmed_day(
    day: &DailyWeather,
    weather_year: i32,
    month: u8,
    game_year: i32,
    pattern: &ClimatePattern,
    warming: &GlobalWarming,
) -> Option<DailyWeather> {
    let dt = warming.warming_for_day(weather_year, game_year)?;
    Some(pattern.apply(day, month, dt))
}

/// Patterns per unit with a default (`*`), the region data read from `patterns.csv`.
#[derive(Clone, Debug, Default)]
pub struct PatternTable {
    by_unit: BTreeMap<String, PatternEnsemble>,
}

impl PatternTable {
    pub fn parse(text: &str) -> Result<Self, String> {
        Ok(Self {
            by_unit: crate::pattern_fit::parse_table(text)?,
        })
    }

    /// Ensemble of `unit` (index as text) or of the default entry `*`.
    pub fn ensemble(&self, unit: &str) -> Option<&PatternEnsemble> {
        self.by_unit.get(unit).or_else(|| self.by_unit.get("*"))
    }

    /// Multi-model mean pattern of `unit` (or of the default entry).
    pub fn pattern(&self, unit: &str, limit_cc: bool) -> Option<ClimatePattern> {
        self.ensemble(unit)
            .map(|e| ClimatePattern::from_ensemble(e, limit_cc))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed() -> BTreeMap<i32, f64> {
        // 0.01 K per year with a 0.1 K alternating wiggle.
        (1950..=2020)
            .map(|y| {
                (
                    y,
                    0.01 * f64::from(y - 1950) + if y % 2 == 0 { 0.05 } else { -0.05 },
                )
            })
            .collect()
    }

    fn day() -> DailyWeather {
        DailyWeather {
            precipitation_mm: 10.0,
            t_min_c: 6.0,
            t_max_c: 17.0,
            vapour_pressure_kpa: 0.9,
            solar_radiation_mj: 14.0,
            wind_2m_ms: 2.5,
            pressure_kpa: 96.0,
        }
    }

    #[test]
    fn replaying_the_record_applies_no_delta() {
        let mut g = GlobalWarming::new(observed(), 20, HistoricalBasis::Observed);
        // FaIR years of the record are irrelevant to T_game for years up to the anchor.
        for y in 1900..=2020 {
            g.set_fair(y, 0.02 * f64::from(y - 1900));
        }
        for y in [1975, 1999, 2020] {
            assert_eq!(g.warming_for_day(y, y).unwrap(), 0.0);
        }
        let pattern = ClimatePattern::from_ensemble_for_test();
        assert_eq!(pattern.apply(&day(), 4, 0.0), day());
    }

    #[test]
    fn future_warming_follows_fair_differences_from_the_anchor() {
        let mut g = GlobalWarming::new(observed(), 1, HistoricalBasis::Observed);
        for y in 2000..=2040 {
            // FaIR runs 0.3 K cooler than observed in the record: irrelevant for the delta.
            g.set_fair(
                y,
                0.01 * f64::from(y - 1950) - 0.3
                    + if y > 2020 {
                        0.03 * f64::from(y - 2020)
                    } else {
                        0.0
                    },
            );
        }
        let dt = g.warming_for_day(1990, 2040).unwrap();
        let expected = (observed()[&2020] + (0.01 * 90.0 - 0.3 + 0.6) - (0.01 * 70.0 - 0.3))
            - observed()[&1990];
        assert!((dt - expected).abs() < 1e-12, "{dt} vs {expected}");
        // Reference of a generator calibrated on 1991-2020, window 1.
        let r = g.reference_k(1991, 2020).unwrap();
        let mean: f64 = (1991..=2020).map(|y| observed()[&y]).sum::<f64>() / 30.0;
        assert!((r - mean).abs() < 1e-12);
        assert!(g.warming_vs_reference(2040, (1991, 2020)).unwrap() > 0.5);
    }

    #[test]
    fn smoothing_removes_the_wiggle_and_gaps_are_none() {
        let g = GlobalWarming::new(observed(), 20, HistoricalBasis::Observed);
        // Trailing mean of a 0.01 K per year trend over 20 years lags by 0.095 K; the wiggle cancels.
        let t = g.historical_k(2000).unwrap();
        assert!((t - (0.01 * (50.0 - 9.5))).abs() < 1e-12, "{t}");
        // Years after the record use the anchor; no FaIR values: the game series is undefined there.
        assert_eq!(g.historical_k(2030), g.historical_k(2020));
        assert!(g.game_k(2030).is_none());
        // Short windows at the start of the series are allowed (mean of the available years).
        assert!(g.historical_k(1955).is_some());
    }

    #[test]
    fn warmed_day_reads_the_game_year() {
        let mut g = GlobalWarming::new(observed(), 1, HistoricalBasis::Observed);
        for y in 2015..=2060 {
            g.set_fair(y, 0.03 * f64::from(y - 2015));
        }
        let p = ClimatePattern::from_ensemble_for_test();
        // Replay of the record: unchanged. Future year: warmer, and equal to apply with the dT.
        assert_eq!(warmed_day(&day(), 1990, 7, 1990, &p, &g).unwrap(), day());
        let w = warmed_day(&day(), 1990, 7, 2050, &p, &g).unwrap();
        let dt = g.warming_for_day(1990, 2050).unwrap();
        assert!(dt > 1.0 && w == p.apply(&day(), 7, dt));
        assert!(warmed_day(&day(), 1990, 7, 2070, &p, &g).is_none());
    }

    #[test]
    fn fair_basis_uses_fair_for_both() {
        let mut g = GlobalWarming::new(observed(), 1, HistoricalBasis::Fair);
        for y in 1950..=2040 {
            g.set_fair(y, 0.02 * f64::from(y - 1950));
        }
        assert!((g.warming_for_day(1990, 2040).unwrap() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn delta_is_linear_and_matches_apply() {
        let p = ClimatePattern::from_ensemble_for_test();
        let d1 = climate_delta(&p, 7, 1.0);
        let d2 = climate_delta(&p, 7, 2.0);
        assert!((d2.t_max_k - 2.0 * d1.t_max_k).abs() < 1e-12);
        assert!((d2.relative_humidity - 2.0 * d1.relative_humidity).abs() < 1e-12);
        let w = p.apply(&day(), 7, 2.0);
        assert!((w.t_max_c - (17.0 + d2.t_max_k)).abs() < 1e-12);
        // Relative humidity changes by the pattern: constant-RH vapour pressure times (1 + rh dT).
        let pgw = p.pgw.apply(&day(), 7, 2.0);
        assert!(
            (w.vapour_pressure_kpa / pgw.vapour_pressure_kpa - (1.0 + d2.relative_humidity)).abs()
                < 1e-12
        );
    }

    impl ClimatePattern {
        fn from_ensemble_for_test() -> Self {
            let mut p = PgwPattern::none();
            p.t_min_per_k = [1.3; 12];
            p.t_max_per_k = [1.6; 12];
            p.precipitation_per_k = [0.01; 12];
            p.heavy_precipitation_per_k = [0.06; 12];
            Self {
                pgw: p,
                relative_humidity_per_k: [-0.005; 12],
                precipitation_total_per_k: [0.02; 12],
                solar_radiation_per_k: [0.0; 12],
                wind_per_k: [0.0; 12],
            }
        }
    }

    /// A deterministic record of wet days: (month, precipitation) with light and heavy days.
    fn record() -> Vec<(u8, f64)> {
        let mut v = Vec::new();
        for month in 1..=12u8 {
            for k in 0..30 {
                let p = match k % 6 {
                    0 => 0.0,
                    1 => 0.4,
                    2 => 2.0,
                    3 => 6.0,
                    4 => 14.0,
                    _ => 32.0 + f64::from(month),
                };
                v.push((month, p));
            }
        }
        v
    }

    #[test]
    fn closure_on_the_record_reproduces_the_total_change() {
        let base = ClimatePattern::from_ensemble_for_test();
        let heavy_mm = 15.0;
        let mut pattern = base.clone();
        pattern.pgw.heavy_day_mm = heavy_mm;
        pattern.precipitation_total_per_k = [0.03; 12];
        pattern.pgw.heavy_precipitation_per_k = [0.07; 12];
        let share = heavy_share_of_record(record().into_iter(), heavy_mm);
        assert!(share.iter().all(|&f| f > 0.3 && f < 0.95));
        let closed = pattern.with_closure(&share);
        let (mut before, mut after) = (0.0, 0.0);
        for &(month, p) in &record() {
            let day = DailyWeather {
                precipitation_mm: p,
                ..day()
            };
            before += p;
            after += closed.apply(&day, month, 1.0).precipitation_mm;
        }
        // Every month, hence the year, changes by the fitted total (3 % per K).
        assert!(
            (after / before - 1.03).abs() < 1e-9,
            "{}",
            after / before - 1.0
        );
        // The fitted light sensitivity (1 % per K) applied to this record is not consistent with
        // the total of 3 % per K: it changes the total by another amount.
        let (mut open_after, mut open_before) = (0.0, 0.0);
        for &(month, p) in &record() {
            let day = DailyWeather {
                precipitation_mm: p,
                ..day()
            };
            open_before += p;
            open_after += pattern.apply(&day, month, 1.0).precipitation_mm;
        }
        assert!((open_after / open_before - 1.03).abs() > 0.005);
    }

    #[test]
    fn undercatch_conserves_true_precipitation_when_snow_turns_to_rain() {
        let u = Undercatch {
            snow_correction: 1.5,
            rain_correction: 1.1,
            t_rain: 2.0,
            t_snow: -1.0,
        };
        // Snow day, warmed to rain: the measured value shrinks by the factor ratio.
        assert!((u.factor(-3.0) - 1.5).abs() < 1e-12);
        assert!((u.factor(5.0) - 1.1).abs() < 1e-12);
        assert!((u.ratio(-3.0, 5.0) - 1.5 / 1.1).abs() < 1e-12);
        let mut p = PgwPattern::none();
        p.t_min_per_k = [4.0; 12];
        p.t_max_per_k = [4.0; 12];
        let pattern = ClimatePattern {
            pgw: p,
            ..ClimatePattern::none()
        };
        let cold = DailyWeather {
            t_min_c: -4.0,
            t_max_c: -2.0,
            precipitation_mm: 10.0,
            ..day()
        };
        let comps = Components {
            undercatch: Some(u),
            ..Components::ALL
        };
        let warm = pattern.apply_with(&cold, 1, 2.0, &comps);
        let true_before = 10.0 * u.factor(-3.0);
        let true_after = warm.precipitation_mm * u.factor(0.5 * (warm.t_min_c + warm.t_max_c));
        assert!((true_before - true_after).abs() < 1e-9);
        // Without the option the column would lose water.
        let plain = pattern.apply(&cold, 1, 2.0);
        assert!(plain.precipitation_mm * u.factor(5.0) < true_before);
        // No temperature change, no change.
        let same = pattern.apply_with(&cold, 1, 0.0, &comps);
        assert_eq!(same, cold);
    }

    #[test]
    fn components_select_what_changes() {
        let p = ClimatePattern::from_ensemble_for_test();
        let d = day();
        let t_only = Components {
            precipitation: false,
            humidity: HumidityMode::ConstantRelativeHumidity,
            ..Components::ALL
        };
        let w = p.apply_with(&d, 7, 2.0, &t_only);
        assert_eq!(w.precipitation_mm, d.precipitation_mm);
        assert!(w.t_max_c > d.t_max_c);
        let rh = |x: &DailyWeather| {
            x.vapour_pressure_kpa
                / (0.5
                    * (crate::pet::saturation_vapour_pressure(x.t_min_c)
                        + crate::pet::saturation_vapour_pressure(x.t_max_c)))
        };
        assert!((rh(&w) - rh(&d)).abs() < 1e-12);
        let p_only = Components {
            temperature: false,
            humidity: HumidityMode::ConstantRelativeHumidity,
            ..Components::ALL
        };
        let w = p.apply_with(&d, 7, 2.0, &p_only);
        assert_eq!((w.t_min_c, w.t_max_c), (d.t_min_c, d.t_max_c));
        assert_eq!(w.vapour_pressure_kpa, d.vapour_pressure_kpa);
        assert_ne!(w.precipitation_mm, d.precipitation_mm);
        let fixed = Components {
            humidity: HumidityMode::FixedVapourPressure,
            ..Components::ALL
        };
        assert_eq!(
            p.apply_with(&d, 7, 2.0, &fixed).vapour_pressure_kpa,
            d.vapour_pressure_kpa
        );
        // Radiation and wind follow their fractional sensitivities.
        let mut q = p.clone();
        q.solar_radiation_per_k = [0.02; 12];
        q.wind_per_k = [-0.01; 12];
        let w = q.apply(&d, 7, 2.0);
        assert!((w.solar_radiation_mj / d.solar_radiation_mj - 1.04).abs() < 1e-12);
        assert!((w.wind_2m_ms / d.wind_2m_ms - 0.98).abs() < 1e-12);
    }

    #[test]
    fn flat_precipitation_removes_the_seasonal_shape() {
        let mut p = ClimatePattern::from_ensemble_for_test();
        p.pgw.precipitation_per_k[0] = 0.12;
        p.pgw.precipitation_per_k[6] = -0.12;
        let f = p.with_flat_precipitation();
        assert!(
            f.pgw
                .precipitation_per_k
                .iter()
                .all(|&x| (x - f.pgw.precipitation_per_k[0]).abs() < 1e-15)
        );
        let mean = p.pgw.precipitation_per_k.iter().sum::<f64>() / 12.0;
        assert!((f.pgw.precipitation_per_k[3] - mean).abs() < 1e-15);
    }

    #[test]
    fn parse_observed_series() {
        let m = GlobalWarming::parse_observed("year,anomaly\n1850,-0.1\n1851,0.2\n").unwrap();
        assert_eq!(m[&1851], 0.2);
        assert!(GlobalWarming::parse_observed("year,a\nx,1\n").is_err());
    }

    #[test]
    fn perturb_day_is_apply_with_per_unit() {
        let pattern = ClimatePattern::from_ensemble_for_test();
        let undercatch = Undercatch {
            snow_correction: 1.4,
            rain_correction: 1.1,
            t_rain: 2.0,
            t_snow: -2.0,
        };
        let units = [
            UnitPerturbation::new(&pattern, None, None),
            UnitPerturbation::new(&pattern, Some(&[0.3; 12]), Some(undercatch)),
        ];
        let d = day();
        let mut values = Vec::new();
        for _ in 0..2 {
            values.extend(
                [
                    d.precipitation_mm,
                    d.t_min_c,
                    d.t_max_c,
                    d.vapour_pressure_kpa,
                ]
                .map(|v| v as f32),
            );
            values.extend([d.solar_radiation_mj, d.wind_2m_ms].map(|v| v as f32));
        }
        perturb_day(&mut values, 4, 2.0, &units, &Components::ALL);
        let plain = pattern.apply(&d, 4, 2.0);
        assert_eq!(values[1], plain.t_min_c as f32);
        // The second unit is closed and conserves the true precipitation: a different amount.
        let closed = units[1].pattern.apply_with(
            &d,
            4,
            2.0,
            &Components {
                undercatch: Some(undercatch),
                ..Components::ALL
            },
        );
        assert_eq!(values[6], closed.precipitation_mm as f32);
        assert_ne!(values[0], values[6]);
        // One entry serves every unit.
        let mut one = values.clone();
        perturb_day(&mut one, 4, 0.0, &units[..1], &Components::ALL);
        assert_eq!(one, values);
    }
}
