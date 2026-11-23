//! Pseudo-global-warming (PGW) deltas applied to a historical day of weather.
//!
//! A historical day (reanalysis or gridded observations) keeps its weather sequence; the
//! climate change since that day is added as a smooth delta that scales with global warming.
//! The method is pseudo-global warming (Schär et al. 1996, Tellus A 48, 29-44; Kimura and
//! Kitoh 2007; Prein et al. 2017, Reviews of Geophysics 55, 2017RG000563) reduced to the
//! surface variables a hydrological model needs, with pattern scaling for the regional
//! amplitude (Santer et al. 1990; Mitchell 2003, Climatic Change 60, 217-242): the local
//! change is the global mean warming `dT` (from [`crate::fair`]) times a pattern that is
//! constant in time and varies with calendar month and place.
//!
//! # Equations
//!
//! For a day in calendar month `m` and global warming `dT` (K) between the day's historical
//! year and the target year:
//!
//! ```text
//! T_min' = T_min + p_min(m) dT,    T_max' = T_max + p_max(m) dT          (pattern scaling)
//! P' = P * max(0, 1 + dT (s(m) + w(P) (s_x(m) - s(m))))                  (precipitation)
//! w(P) = min(P / P_heavy, 1)                                             (heavy-day weight)
//! e_a' = e_a * e_s'(mean) / e_s(mean)                                    (constant relative humidity)
//! ```
//!
//! - `s(m)` is the fractional change of precipitation per K of global warming. It applies in full
//!   to light days (hydrological sensitivity, about 2-3 % per K in AR6 WGI chapter 8, with regional
//!   patterns of both signs).
//! - `s_x(m)` is the fractional change per K of the heaviest days, `w(P)` blends from `s` to `s_x`
//!   with the day's precipitation. The heavy-day rate is optionally limited to the
//!   Clausius-Clapeyron rate at the day's mean temperature,
//!   `d ln e_s / dT = 17.27 * 237.3 / (T + 237.3)^2` (derivative of the FAO-56 eq. 11 used in
//!   [`crate::pet`], 6.7 % per K at 15 degrees C). AR6 WGI chapter 8 finds heavy precipitation
//!   intensifying at about 7 % per K.
//! - Relative humidity is `RH = e_a / e_s(mean)` with `e_s(mean) = (e_s(T_max) + e_s(T_min)) / 2`
//!   (FAO-56 eqs. 12 and 19). It is held constant, which is the standard PGW assumption for
//!   surface relative humidity over land (a documented simplification, since GCMs show a small
//!   decrease of land relative humidity).
//! - Solar radiation, wind and pressure are unchanged. Precipitation totals are not renormalised
//!   after the heavy-day weighting, so the monthly mean change is at least `s(m) dT` when `s_x >= s`.
//!
//! The patterns are inputs (later from CMIP6 regressions of local monthly change on global mean
//! temperature, per unit catchment or cell). [`PgwPattern::uniform_land_amplification`] is only a
//! placeholder.
//!
//! Units: temperature in degrees C, precipitation in mm per day, warming in K, vapour pressure in kPa.

use crate::climate::DailyWeather;
use crate::pet::saturation_vapour_pressure;

/// Pattern of one place: monthly sensitivities to global mean warming (index 0 = January).
#[derive(Clone, Debug, PartialEq)]
pub struct PgwPattern {
    /// Local change of daily minimum temperature per K of global warming, K per K.
    pub t_min_per_k: [f64; 12],
    /// Local change of daily maximum temperature per K of global warming, K per K.
    pub t_max_per_k: [f64; 12],
    /// Fractional change of precipitation per K of global warming on light days, 1 per K.
    pub precipitation_per_k: [f64; 12],
    /// Fractional change per K on the heaviest days, 1 per K.
    pub heavy_precipitation_per_k: [f64; 12],
    /// Daily precipitation from which a day counts fully as heavy, mm per day.
    pub heavy_day_mm: f64,
    /// Limit the heavy-day rate to the Clausius-Clapeyron rate at the day's mean temperature.
    pub limit_to_clausius_clapeyron: bool,
}

/// The deltas of one calendar month for a given global warming.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonthlyDelta {
    pub t_min_k: f64,
    pub t_max_k: f64,
    /// Fractional precipitation change on light days (1 + this is the factor).
    pub precipitation_light: f64,
    /// Fractional precipitation change on heavy days.
    pub precipitation_heavy: f64,
}

/// Fractional increase of saturation vapour pressure per K at `t_c` (Clausius-Clapeyron rate),
/// 1 per K. Derivative of [`saturation_vapour_pressure`].
pub fn clausius_clapeyron_rate(t_c: f64) -> f64 {
    17.27 * 237.3 / (t_c + 237.3).powi(2)
}

impl PgwPattern {
    /// Placeholder pattern: the same in every month and place. Land warms 1.45 times the global
    /// mean (1.59 K over land against 1.09 K globally for 2011-2020 relative to 1850-1900, AR6 WGI
    /// SPM A.1.2), precipitation changes 2 % per K on light days (AR6 WGI chapter 8 very likely
    /// 1-3 % per K for the global mean) and 7 % per K on heavy days (Clausius-Clapeyron).
    /// Replace with patterns fitted to CMIP6 for real use.
    pub fn uniform_land_amplification() -> Self {
        Self {
            t_min_per_k: [1.45; 12],
            t_max_per_k: [1.45; 12],
            precipitation_per_k: [0.02; 12],
            heavy_precipitation_per_k: [0.07; 12],
            heavy_day_mm: 20.0,
            limit_to_clausius_clapeyron: true,
        }
    }

    /// A pattern that changes nothing, whatever the warming.
    pub fn none() -> Self {
        Self {
            t_min_per_k: [0.0; 12],
            t_max_per_k: [0.0; 12],
            precipitation_per_k: [0.0; 12],
            heavy_precipitation_per_k: [0.0; 12],
            heavy_day_mm: 20.0,
            limit_to_clausius_clapeyron: false,
        }
    }

    /// Monthly deltas for `month` (1-12) and global warming `global_warming_k`.
    pub fn monthly_delta(&self, month: u8, global_warming_k: f64) -> MonthlyDelta {
        let k = usize::from(month - 1);
        MonthlyDelta {
            t_min_k: self.t_min_per_k[k] * global_warming_k,
            t_max_k: self.t_max_per_k[k] * global_warming_k,
            precipitation_light: self.precipitation_per_k[k] * global_warming_k,
            precipitation_heavy: self.heavy_precipitation_per_k[k] * global_warming_k,
        }
    }

    /// Applies the warming `global_warming_k` (K, relative to the weather day's own climate) to
    /// a day of `month` (1-12); see the module documentation for the equations.
    pub fn apply(&self, day: &DailyWeather, month: u8, global_warming_k: f64) -> DailyWeather {
        let k = usize::from(month - 1);
        let t_min = day.t_min_c + self.t_min_per_k[k] * global_warming_k;
        let t_max = day.t_max_c + self.t_max_per_k[k] * global_warming_k;

        let t_mean = 0.5 * (day.t_min_c + day.t_max_c);
        let light = self.precipitation_per_k[k];
        let mut heavy = self.heavy_precipitation_per_k[k];
        if self.limit_to_clausius_clapeyron {
            heavy = heavy.min(clausius_clapeyron_rate(t_mean));
        }
        let weight = if self.heavy_day_mm > 0.0 {
            (day.precipitation_mm / self.heavy_day_mm).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let rate = light + weight * (heavy - light);
        let precipitation = day.precipitation_mm * (1.0 + global_warming_k * rate).max(0.0);

        // Constant relative humidity (FAO-56 eq. 19 with the mean saturation vapour pressure).
        let es_old = mean_saturation_vapour_pressure(day.t_min_c, day.t_max_c);
        let es_new = mean_saturation_vapour_pressure(t_min, t_max);
        let vapour_pressure = if es_old > 0.0 {
            day.vapour_pressure_kpa * es_new / es_old
        } else {
            day.vapour_pressure_kpa
        };

        DailyWeather {
            precipitation_mm: precipitation,
            t_min_c: t_min,
            t_max_c: t_max,
            vapour_pressure_kpa: vapour_pressure,
            ..*day
        }
    }
}

/// Global warming between a weather day's historical year and a target year, K, from a global
/// temperature series (anomalies, one per year, same baseline). Smoothing the series with a mean
/// over several years is up to the caller.
pub fn warming_between(
    global_temperature_k: &[f64],
    historical_index: usize,
    target_index: usize,
) -> f64 {
    global_temperature_k[target_index] - global_temperature_k[historical_index]
}

fn mean_saturation_vapour_pressure(t_min_c: f64, t_max_c: f64) -> f64 {
    0.5 * (saturation_vapour_pressure(t_min_c) + saturation_vapour_pressure(t_max_c))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn relative_humidity(w: &DailyWeather) -> f64 {
        w.vapour_pressure_kpa / mean_saturation_vapour_pressure(w.t_min_c, w.t_max_c)
    }

    #[test]
    fn zero_warming_leaves_weather_unchanged() {
        let p = PgwPattern::uniform_land_amplification();
        for month in 1..=12 {
            assert_eq!(p.apply(&day(), month, 0.0), day());
        }
        let none = PgwPattern::none();
        assert_eq!(none.apply(&day(), 5, 3.0).t_max_c, day().t_max_c);
        assert_eq!(
            none.apply(&day(), 5, 3.0).precipitation_mm,
            day().precipitation_mm
        );
    }

    #[test]
    fn relative_humidity_is_preserved() {
        let p = PgwPattern::uniform_land_amplification();
        let d = day();
        for dt in [0.5, 1.0, 2.0, 4.0] {
            let w = p.apply(&d, 7, dt);
            assert!((relative_humidity(&w) - relative_humidity(&d)).abs() < 1e-12);
            assert!(w.vapour_pressure_kpa > d.vapour_pressure_kpa);
        }
        // Cooling lowers vapour pressure with the same relative humidity.
        let w = p.apply(&d, 7, -1.0);
        assert!((relative_humidity(&w) - relative_humidity(&d)).abs() < 1e-12);
        assert!(w.vapour_pressure_kpa < d.vapour_pressure_kpa);
    }

    #[test]
    fn temperature_follows_the_pattern_and_other_variables_stay() {
        let mut p = PgwPattern::none();
        p.t_min_per_k = [1.2; 12];
        p.t_max_per_k = [1.6; 12];
        p.t_max_per_k[6] = 2.0; // July
        let w = p.apply(&day(), 7, 2.0);
        assert!((w.t_min_c - (6.0 + 2.4)).abs() < 1e-12);
        assert!((w.t_max_c - (17.0 + 4.0)).abs() < 1e-12);
        assert_eq!(w.solar_radiation_mj, 14.0);
        assert_eq!(w.wind_2m_ms, 2.5);
        assert_eq!(w.pressure_kpa, 96.0);
        let delta = p.monthly_delta(7, 2.0);
        assert!((delta.t_max_k - 4.0).abs() < 1e-12);
    }

    #[test]
    fn precipitation_scaling_light_heavy_and_clausius_clapeyron() {
        let mut p = PgwPattern::uniform_land_amplification();
        // A dry-ish light day gets the mean rate, a heavy day the extreme rate.
        let light = DailyWeather {
            precipitation_mm: 0.0,
            ..day()
        };
        assert_eq!(p.apply(&light, 1, 2.0).precipitation_mm, 0.0);
        let drizzle = DailyWeather {
            precipitation_mm: 0.2,
            ..day()
        };
        let f_light = p.apply(&drizzle, 1, 2.0).precipitation_mm / 0.2;
        let cc_light = clausius_clapeyron_rate(0.5 * (drizzle.t_min_c + drizzle.t_max_c));
        assert!(
            (f_light - (1.0 + 2.0 * (0.02 + 0.01 * (0.07_f64.min(cc_light) - 0.02)))).abs() < 1e-9
        );
        let storm = DailyWeather {
            precipitation_mm: 60.0,
            ..day()
        };
        let f_heavy = p.apply(&storm, 1, 2.0).precipitation_mm / 60.0;
        let cc = clausius_clapeyron_rate(0.5 * (storm.t_min_c + storm.t_max_c));
        assert!((f_heavy - (1.0 + 2.0 * 0.07_f64.min(cc))).abs() < 1e-12);
        // Super-CC rates are capped when requested.
        p.heavy_precipitation_per_k = [0.14; 12];
        let capped = p.apply(&storm, 1, 1.0).precipitation_mm / 60.0;
        assert!((capped - (1.0 + cc)).abs() < 1e-12);
        p.limit_to_clausius_clapeyron = false;
        let uncapped = p.apply(&storm, 1, 1.0).precipitation_mm / 60.0;
        assert!((uncapped - 1.14).abs() < 1e-12);
        // Strong drying cannot make precipitation negative.
        p.precipitation_per_k = [-0.4; 12];
        p.heavy_precipitation_per_k = [-0.4; 12];
        assert_eq!(p.apply(&storm, 1, 10.0).precipitation_mm, 0.0);
    }

    #[test]
    fn clausius_clapeyron_rate_matches_the_vapour_pressure_curve() {
        // Finite-difference derivative of the FAO-56 curve; about 6.5-7 % per K near 15 C.
        for t in [-5.0, 5.0, 15.0, 30.0] {
            let h = 1e-4;
            let numeric = (saturation_vapour_pressure(t + h).ln()
                - saturation_vapour_pressure(t - h).ln())
                / (2.0 * h);
            assert!((numeric - clausius_clapeyron_rate(t)).abs() < 1e-8);
        }
        assert!((clausius_clapeyron_rate(15.0) - 0.0654).abs() < 0.002);
    }

    #[test]
    fn warming_between_years() {
        let series = [0.0, 0.1, 0.3, 0.7];
        assert!((warming_between(&series, 1, 3) - 0.6).abs() < 1e-12);
    }
}
