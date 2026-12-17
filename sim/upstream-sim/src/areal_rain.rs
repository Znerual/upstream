//! Areal reduction of the hourly rain of a unit (`docs/modules/subdaily.md`, section 2.1).
//!
//! The rain cascade ([`crate::rain_cascade`]) is fitted on station records, so its hours are those of
//! a point. The mean rain over an area is less concentrated: a burst does not cover all of it at
//! once. The areal reduction factor of the Flood Studies Report (NERC 1975), in the form
//! `phi = 1 - 0.048 A^(0.36 - 0.01 ln A) / d^0.35` (Koutsoyiannis and Xanthopoulos 1999, Engineering
//! Hydrology, National Technical University of Athens; `A` in km2, duration `d` in hours), gives the
//! areal over the point maximum. The daily rain of a unit is already its areal mean, so the hours are
//! reduced by the factor of one hour over that of a day. The water taken from an hour moves to the
//! hours beside it: the day's rain is kept.

/// Areal reduction factor of the maximum rain over `hours` on `area_km2`, 0.25 to 1.
pub fn areal_reduction(area_km2: f64, hours: f64) -> f64 {
    let a = area_km2.max(1.0);
    (1.0 - 0.048 * a.powf(0.36 - 0.01 * a.ln()) / hours.max(0.1).powf(0.35)).clamp(0.25, 1.0)
}

/// Share of an hour's rain that moves to each of the two hours beside it, so that a burst of one
/// hour is reduced to `areal_reduction(A, 1 h) / areal_reduction(A, 24 h)`.
pub fn spread_share(area_km2: f64) -> f64 {
    0.5 * (1.0 - areal_reduction(area_km2, 1.0) / areal_reduction(area_km2, 24.0))
}

/// The hours `rain` with the share `w` of each moved to either neighbour; at the ends of the day it stays.
pub fn areal_hours(rain: &[f64; 24], w: f64) -> [f64; 24] {
    let mut out = rain.map(|r| (1.0 - 2.0 * w) * r);
    for (h, r) in rain.iter().enumerate() {
        out[h.saturating_sub(1)] += w * r;
        out[(h + 1).min(23)] += w * r;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference values of the Flood Studies Report, as listed in table 4 of Bell (1976), The areal
    /// reduction factor in rainfall frequency estimation, Institute of Hydrology Report 35: km2, hours, factor.
    #[test]
    fn the_factor_follows_the_flood_studies_report() {
        for (area, hours, factor) in [
            (20.0, 1.0, 0.88),
            (100.0, 1.0, 0.79),
            (100.0, 2.0, 0.84),
            (1000.0, 24.0, 0.89),
        ] {
            let f: f64 = areal_reduction(area, hours);
            assert!((f - factor).abs() < 0.015, "{area} km2, {hours} h: {f}");
        }
        assert!(areal_reduction(25.0, 1.0) > areal_reduction(100.0, 1.0));
        assert!(spread_share(0.0) < spread_share(100.0));
    }

    #[test]
    fn the_hours_keep_the_day_and_a_burst_is_reduced() {
        let w = spread_share(100.0);
        for hour in [0, 11, 23] {
            let mut rain = [0.5; 24];
            rain[hour] = 20.0;
            let out = areal_hours(&rain, w);
            assert!((out.iter().sum::<f64>() - 31.5).abs() < 1e-12);
            assert!(out.iter().all(|r| *r >= 0.0) && out[hour] < 20.0);
        }
        let mut burst = [0.0; 24];
        burst[11] = 10.0;
        let expected = 10.0 * areal_reduction(100.0, 1.0) / areal_reduction(100.0, 24.0);
        assert!((areal_hours(&burst, w)[11] - expected).abs() < 1e-12);
        assert_eq!(areal_hours(&burst, 0.0), burst);
    }
}
