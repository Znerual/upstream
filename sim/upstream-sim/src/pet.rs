//! Potential evapotranspiration.
//!
//! v0 uses the Hargreaves-Samani equation, which needs only daily minimum and maximum
//! temperature. Gridded Austrian observations provide these from 1961 onward. A
//! Penman-Monteith version follows once radiation, humidity and wind forcing are in the
//! pipeline. Equations and constants follow FAO Irrigation and Drainage Paper 56
//! (Allen et al. 1998), chapter 3 (equations 21 to 25) and chapter 4 (equation 52).

use std::f64::consts::PI;

/// Solar constant in MJ m-2 min-1 (FAO-56, eq. 21).
const SOLAR_CONSTANT: f64 = 0.0820;

/// Conversion from MJ m-2 day-1 to mm day-1 of evaporated water (FAO-56, eq. 20).
const MJ_TO_MM: f64 = 0.408;

/// Extraterrestrial radiation for daily periods, in MJ m-2 day-1 (FAO-56, eq. 21).
///
/// `latitude_deg` is positive north. `day_of_year` runs from 1 to 365 or 366.
pub fn extraterrestrial_radiation(latitude_deg: f64, day_of_year: u32) -> f64 {
    let phi = latitude_deg.to_radians();
    let j = f64::from(day_of_year);
    let inverse_distance = 1.0 + 0.033 * (2.0 * PI / 365.0 * j).cos();
    let declination = 0.409 * (2.0 * PI / 365.0 * j - 1.39).sin();
    // Clamp handles polar day and night, where the acos argument leaves [-1, 1].
    let sunset_hour_angle = (-phi.tan() * declination.tan()).clamp(-1.0, 1.0).acos();
    24.0 * 60.0 / PI
        * SOLAR_CONSTANT
        * inverse_distance
        * (sunset_hour_angle * phi.sin() * declination.sin()
            + phi.cos() * declination.cos() * sunset_hour_angle.sin())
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

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn hargreaves_never_returns_negative_values() {
        assert_eq!(hargreaves(-30.0, -25.0, 47.0, 15), 0.0);
    }
}
