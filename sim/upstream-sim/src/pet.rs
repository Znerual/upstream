//! Potential (reference) evapotranspiration.
//!
//! Two methods, both from FAO Irrigation and Drainage Paper 56 (Allen et al. 1998):
//! - [`penman_monteith`]: the FAO-56 reference equation (eq. 6) for a grass surface,
//!   from temperature, humidity, solar radiation and wind. This is the standard method.
//! - [`hargreaves`]: Hargreaves-Samani (eq. 52), from temperature only. Fallback when
//!   humidity, radiation or wind are missing; it overestimates in humid climates.

use std::f64::consts::PI;

/// Solar constant in MJ m-2 min-1 (FAO-56, eq. 21).
const SOLAR_CONSTANT: f64 = 0.0820;

/// Conversion from MJ m-2 day-1 to mm day-1 of evaporated water (FAO-56, eq. 20).
const MJ_TO_MM: f64 = 0.408;

/// Extraterrestrial radiation for daily periods, in MJ m-2 day-1 (FAO-56, eq. 21).
///
/// `latitude_deg` is positive north. `day_of_year` runs from 1 to 365 or 366.
pub fn extraterrestrial_radiation(latitude_deg: f64, day_of_year: u32) -> f64 {
    Latitude::new(latitude_deg).radiation(&SunDay::new(day_of_year))
}

/// [`extraterrestrial_radiation`] with the terms of the day at hand.
pub fn radiation_on(latitude_deg: f64, day: &SunDay) -> f64 {
    Latitude::new(latitude_deg).radiation(day)
}

/// The terms of [`extraterrestrial_radiation`] that depend only on the day of the year.
#[derive(Clone, Copy, Debug)]
pub struct SunDay {
    inverse_distance: f64,
    sin: f64,
    cos: f64,
    tan: f64,
}

impl SunDay {
    pub fn new(day_of_year: u32) -> Self {
        let j = f64::from(day_of_year);
        let inverse_distance = 1.0 + 0.033 * (2.0 * PI / 365.0 * j).cos();
        let declination = 0.409 * (2.0 * PI / 365.0 * j - 1.39).sin();
        Self {
            inverse_distance,
            sin: declination.sin(),
            cos: declination.cos(),
            tan: declination.tan(),
        }
    }
}

/// The terms of [`extraterrestrial_radiation`] that depend only on the latitude.
#[derive(Clone, Copy, Debug)]
struct Latitude {
    sin: f64,
    cos: f64,
    tan: f64,
}

impl Latitude {
    fn new(latitude_deg: f64) -> Self {
        let phi = latitude_deg.to_radians();
        Self {
            sin: phi.sin(),
            cos: phi.cos(),
            tan: phi.tan(),
        }
    }

    fn radiation(&self, day: &SunDay) -> f64 {
        // Clamp handles polar day and night, where the acos argument leaves [-1, 1].
        let sunset_hour_angle = (-self.tan * day.tan).clamp(-1.0, 1.0).acos();
        24.0 * 60.0 / PI
            * SOLAR_CONSTANT
            * day.inverse_distance
            * (sunset_hour_angle * self.sin * day.sin
                + self.cos * day.cos * sunset_hour_angle.sin())
    }
}

/// The terms of [`penman_monteith`] that depend only on the place, for many days at the same place.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    latitude_deg: f64,
    elevation_m: f64,
    latitude: Latitude,
    /// [`pressure_from_elevation`], kPa.
    pub pressure_kpa: f64,
}

impl Site {
    pub fn new(latitude_deg: f64, elevation_m: f64) -> Self {
        Self {
            latitude_deg,
            elevation_m,
            latitude: Latitude::new(latitude_deg),
            pressure_kpa: pressure_from_elevation(elevation_m),
        }
    }

    /// Whether this is the site at exactly this latitude and elevation.
    pub fn is_at(&self, latitude_deg: f64, elevation_m: f64) -> bool {
        self.latitude_deg.to_bits() == latitude_deg.to_bits()
            && self.elevation_m.to_bits() == elevation_m.to_bits()
    }
}

/// Hargreaves-Samani reference evapotranspiration in mm day-1 (FAO-56, eq. 52).
///
/// Returns zero instead of a negative value on very cold days.
pub fn hargreaves(t_min_c: f64, t_max_c: f64, latitude_deg: f64, day_of_year: u32) -> f64 {
    let t_mean = 0.5 * (t_min_c + t_max_c);
    let range = (t_max_c - t_min_c).max(0.0);
    let ra_mm = MJ_TO_MM * extraterrestrial_radiation(latitude_deg, day_of_year);
    (0.0023 * ra_mm * (t_mean + 17.8) * range.sqrt()).max(0.0)
}

/// Stefan-Boltzmann constant in MJ K-4 m-2 day-1 (FAO-56, eq. 39).
const STEFAN_BOLTZMANN: f64 = 4.903e-9;

/// Saturation vapour pressure over water in kPa at `t_c` degrees C (FAO-56, eq. 11).
pub fn saturation_vapour_pressure(t_c: f64) -> f64 {
    0.6108 * (17.27 * t_c / (t_c + 237.3)).exp()
}

/// Atmospheric pressure in kPa at `elevation_m` from the standard atmosphere (FAO-56, eq. 7).
pub fn pressure_from_elevation(elevation_m: f64) -> f64 {
    101.3 * ((293.0 - 0.0065 * elevation_m) / 293.0).powf(5.26)
}

/// Wind speed at 2 m from wind speed measured at `height_m` (FAO-56, eq. 47).
pub fn wind_at_2m(speed_ms: f64, height_m: f64) -> f64 {
    speed_ms * 4.87 / (67.8 * height_m - 5.42).ln()
}

/// Reference CO2 concentration of the FAO-56 surface resistance (70 s m-1), ppm. Yang et al. 2019
/// (Nature Climate Change 9, 44-48) write the resistance term as a function of the departure from
/// 300 ppm.
pub const CO2_REFERENCE_PPM: f64 = 300.0;

/// Slope of the surface-resistance term of the Penman-Monteith denominator per ppm CO2 (Yang et al.
/// 2019, as printed in eq. 2 of the HESS Discussions version hess-2019-701): the wind coefficient
/// `0.34` becomes `0.34 + 2.4e-4 (C - 300)`.
pub const CO2_SLOPE_PER_PPM: f64 = 2.4e-4;

/// Ratio of FAO-56 reference evapotranspiration at CO2 concentration `ppm` to the value at
/// `reference_ppm` (Yang et al. 2019): stomata close and the surface resistance of the reference
/// crop rises with CO2. The FAO-56 numerator (eq. 6) does not contain the resistance, so only the
/// denominator changes,
/// `(D + g (1 + 0.34 u)) / (D + g (1 + u (0.34 + slope (C - C0))))`, with the slope `D` of the
/// saturation vapour pressure curve (eq. 13), the psychrometric constant `g` (eq. 8) and the wind
/// `u` at 2 m. `t_mean_c` in degrees C, `pressure_kpa` in kPa, `wind_2m_ms` in m s-1. Below 1 for
/// `ppm > reference_ppm`, clamped to 0.5 to 1.5.
pub fn co2_resistance_ratio(
    t_mean_c: f64,
    pressure_kpa: f64,
    wind_2m_ms: f64,
    ppm: f64,
    reference_ppm: f64,
    slope_per_ppm: f64,
) -> f64 {
    Resistance::new(t_mean_c, pressure_kpa, wind_2m_ms).co2_ratio(ppm, reference_ppm, slope_per_ppm)
}

/// The terms of [`co2_resistance_ratio`] that do not depend on the CO2 concentration.
#[derive(Clone, Copy, Debug)]
pub struct Resistance {
    gamma: f64,
    delta: f64,
    u: f64,
}

impl Resistance {
    pub fn new(t_mean_c: f64, pressure_kpa: f64, wind_2m_ms: f64) -> Self {
        Self {
            gamma: 0.000665 * pressure_kpa,
            delta: 4098.0 * saturation_vapour_pressure(t_mean_c) / (t_mean_c + 237.3).powi(2),
            u: wind_2m_ms.max(0.0),
        }
    }

    /// [`co2_resistance_ratio`] at `ppm`.
    pub fn co2_ratio(&self, ppm: f64, reference_ppm: f64, slope_per_ppm: f64) -> f64 {
        let Self { gamma, delta, u } = *self;
        let base = delta + gamma * (1.0 + 0.34 * u);
        let now = delta + gamma * (1.0 + u * (0.34 + slope_per_ppm * (ppm - reference_ppm)));
        (base / now).clamp(0.5, 1.5)
    }
}

/// Daily weather for the Penman-Monteith equation.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DailyWeather {
    /// Daily minimum and maximum air temperature, degrees C.
    pub t_min_c: f64,
    pub t_max_c: f64,
    /// Actual vapour pressure, kPa.
    pub vapour_pressure_kpa: f64,
    /// Incoming shortwave (solar) radiation, MJ m-2 day-1.
    pub solar_radiation_mj: f64,
    /// Wind speed at 2 m height, m s-1.
    pub wind_2m_ms: f64,
    /// Elevation of the surface, m above sea level.
    pub elevation_m: f64,
}

/// FAO-56 Penman-Monteith reference evapotranspiration for grass in mm day-1 (eq. 6),
/// with soil heat flux neglected for daily steps (eq. 42).
///
/// The actual vapour pressure is capped at the mean saturation vapour pressure, so a
/// humidity value taken from a lower and warmer grid cell cannot produce a negative
/// vapour pressure deficit. Returns zero instead of negative values (dew).
pub fn penman_monteith(w: &DailyWeather, latitude_deg: f64, day_of_year: u32) -> f64 {
    penman_monteith_at(
        w,
        &Site::new(latitude_deg, w.elevation_m),
        &SunDay::new(day_of_year),
    )
}

/// [`penman_monteith`] with the terms of the place (of the elevation of `w`) and of the day at hand.
pub fn penman_monteith_at(w: &DailyWeather, site: &Site, day: &SunDay) -> f64 {
    let t_mean = 0.5 * (w.t_min_c + w.t_max_c);
    let gamma = 0.000665 * site.pressure_kpa; // eq. 8
    let es = 0.5 * (saturation_vapour_pressure(w.t_min_c) + saturation_vapour_pressure(w.t_max_c));
    let ea = w.vapour_pressure_kpa.clamp(0.0, es);
    let delta = 4098.0 * saturation_vapour_pressure(t_mean) / (t_mean + 237.3).powi(2); // eq. 13

    let ra = site.latitude.radiation(day);
    let rso = (0.75 + 2e-5 * w.elevation_m) * ra; // eq. 37
    let rs = w.solar_radiation_mj.max(0.0);
    let rns = (1.0 - 0.23) * rs; // eq. 38, grass albedo 0.23
    let relative_shortwave = if rso > 0.0 { (rs / rso).min(1.0) } else { 0.5 };
    let tk4 = 0.5 * ((w.t_max_c + 273.16).powi(4) + (w.t_min_c + 273.16).powi(4));
    let rnl =
        STEFAN_BOLTZMANN * tk4 * (0.34 - 0.14 * ea.sqrt()) * (1.35 * relative_shortwave - 0.35); // eq. 39
    let rn = rns - rnl;

    let u2 = w.wind_2m_ms.max(0.0);
    let numerator = 0.408 * delta * rn + gamma * 900.0 / (t_mean + 273.0) * u2 * (es - ea);
    (numerator / (delta + gamma * (1.0 + 0.34 * u2))).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The radiation written out for one place and day gives the bits of the version with stored terms.
    #[test]
    fn stored_terms_do_not_change_a_bit_of_the_radiation() {
        for step in 0..180 {
            let latitude = -90.0 + 1.003 * f64::from(step);
            for doy in 1..=366u32 {
                let phi = latitude.to_radians();
                let j = f64::from(doy);
                let inverse_distance = 1.0 + 0.033 * (2.0 * PI / 365.0 * j).cos();
                let declination = 0.409 * (2.0 * PI / 365.0 * j - 1.39).sin();
                let ws = (-phi.tan() * declination.tan()).clamp(-1.0, 1.0).acos();
                let direct = 24.0 * 60.0 / PI
                    * SOLAR_CONSTANT
                    * inverse_distance
                    * (ws * phi.sin() * declination.sin()
                        + phi.cos() * declination.cos() * ws.sin());
                let stored = extraterrestrial_radiation(latitude, doy);
                assert_eq!(stored.to_bits(), direct.to_bits());
            }
        }
    }

    /// FAO-56, example 8: 20 degrees south on 3 September gives Ra = 32.2 MJ m-2 day-1.
    #[test]
    fn extraterrestrial_radiation_matches_fao56_example_8() {
        let ra = extraterrestrial_radiation(-20.0, 246);
        assert!((ra - 32.2).abs() < 0.1, "Ra = {ra}");
    }

    /// Polar night must give zero radiation, not NaN.
    #[test]
    fn extraterrestrial_radiation_is_zero_in_polar_night() {
        let ra = extraterrestrial_radiation(80.0, 355);
        assert!(ra.abs() < 1e-9, "Ra = {ra}");
    }

    #[test]
    fn hargreaves_is_plausible_for_vienna_in_july() {
        // Vienna, mid-July, 17 to 28 degrees C: expect roughly 4 to 6 mm per day.
        let et0 = hargreaves(17.0, 28.0, 48.2, 196);
        assert!((4.0..6.0).contains(&et0), "ET0 = {et0}");
    }

    /// FAO-56, example 18 (Brussels, 6 July): ET0 = 3.9 mm per day. Inputs from the
    /// example: ea = 1.409 kPa from RHmax 84 % and RHmin 63 %, Rs = 22.07 MJ m-2 day-1
    /// from 9.25 hours of sunshine, wind 10 m/s at 10 m.
    #[test]
    fn penman_monteith_matches_fao56_example_18() {
        let u2 = wind_at_2m(10.0 / 3.6, 10.0);
        assert!((u2 - 2.078).abs() < 0.01, "u2 = {u2}");
        let weather = DailyWeather {
            t_min_c: 12.3,
            t_max_c: 21.5,
            vapour_pressure_kpa: 1.409,
            solar_radiation_mj: 22.07,
            wind_2m_ms: u2,
            elevation_m: 100.0,
        };
        let et0 = penman_monteith(&weather, 50.8, 187);
        assert!((et0 - 3.9).abs() < 0.05, "ET0 = {et0}");
    }

    #[test]
    fn saturation_vapour_pressure_matches_fao56_table() {
        // FAO-56, annex 2, table 2.3: 1.228 kPa at 10 C, 4.243 kPa at 30 C.
        assert!((saturation_vapour_pressure(10.0) - 1.228).abs() < 0.001);
        assert!((saturation_vapour_pressure(30.0) - 4.243).abs() < 0.001);
    }

    #[test]
    fn penman_monteith_is_small_in_winter_and_never_negative() {
        let weather = DailyWeather {
            t_min_c: -12.0,
            t_max_c: -6.0,
            vapour_pressure_kpa: 0.4,
            solar_radiation_mj: 3.0,
            wind_2m_ms: 1.0,
            elevation_m: 1500.0,
        };
        let et0 = penman_monteith(&weather, 47.8, 15);
        assert!((0.0..0.8).contains(&et0), "ET0 = {et0}");
    }

    /// Hand calculation of the Yang et al. (2019) ratio at 15 degrees C, 101.3 kPa, u = 2 m/s, 600 ppm:
    /// D = 0.1098 kPa/K, g = 0.0674 kPa/K, base = D + g (1 + 0.68) = 0.2230, now = base + g u 0.072 =
    /// 0.2327, ratio 0.958 (4 % less evapotranspiration at twice the reference concentration).
    #[test]
    fn co2_ratio_matches_a_hand_calculation_and_is_monotone() {
        let r = co2_resistance_ratio(
            15.0,
            101.3,
            2.0,
            600.0,
            CO2_REFERENCE_PPM,
            CO2_SLOPE_PER_PPM,
        );
        let delta = 4098.0 * saturation_vapour_pressure(15.0) / (15.0f64 + 237.3).powi(2);
        let g = 0.000665 * 101.3;
        let want = (delta + g * 1.68) / (delta + g * (1.0 + 2.0 * (0.34 + 2.4e-4 * 300.0)));
        assert!((r - want).abs() < 1e-12);
        assert!((0.95..0.97).contains(&r), "ratio {r}");
        assert_eq!(
            co2_resistance_ratio(
                15.0,
                101.3,
                2.0,
                300.0,
                CO2_REFERENCE_PPM,
                CO2_SLOPE_PER_PPM
            ),
            1.0
        );
        let low = co2_resistance_ratio(15.0, 101.3, 2.0, 800.0, 300.0, CO2_SLOPE_PER_PPM);
        assert!(low < r);
        // No wind, no surface-resistance effect in the denominator.
        assert!(
            (co2_resistance_ratio(15.0, 101.3, 0.0, 800.0, 300.0, CO2_SLOPE_PER_PPM) - 1.0).abs()
                < 1e-12
        );
    }

    #[test]
    fn hargreaves_never_returns_negative_values() {
        assert_eq!(hargreaves(-30.0, -25.0, 47.0, 15), 0.0);
    }
}
