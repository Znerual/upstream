//! Climate change applied to the generated weather, and external large-scale conditioning.
//!
//! The generator describes the climate of its reference year (the end of the training period).
//! [`ClimateChange`] shifts it for a later year by the warming signal of the climate layer:
//! temperature, humidity and precipitation intensity through [`crate::pgw::PgwPattern`]
//! (pattern scaling of local monthly change on global mean warming, Mitchell 2003;
//! pseudo-global-warming, Schaer et al. 1996; heavy-day intensification at up to the
//! Clausius-Clapeyron rate, AR6 WGI chapter 8), and the wet-day frequency through a monthly
//! fractional change per K, applied by moving the occurrence threshold of the latent
//! precipitation field (so spatial and temporal structure are kept).
//!
//! [`MonthConditioning`] lets an external model (an ML atmosphere emulator, a seasonal outlook,
//! a scenario script) set the large-scale anomaly of a month; see
//! [`crate::weather::generator`] for how it enters.

use crate::pgw::PgwPattern;

use super::calendar::{civil_from_days, decimal_year};

/// Warming signal and its local pattern.
#[derive(Clone, Debug)]
pub struct ClimateChange {
    /// One pattern shared by all units, or one per unit.
    pub patterns: Vec<PgwPattern>,
    /// Global mean warming relative to the generator's reference year, K, as
    /// `(decimal year, K)` points, linear in between and constant outside. The climate layer
    /// supplies it (smoothed global mean temperature of the game year minus that of the reference).
    pub warming_k: Vec<(f64, f64)>,
    /// Fractional change of the wet-day frequency per K of global warming, by month (January = 0).
    pub wet_day_change_per_k: [f64; 12],
}

impl ClimateChange {
    /// No change at all.
    pub fn none() -> Self {
        Self {
            patterns: vec![PgwPattern::none()],
            warming_k: vec![(0.0, 0.0)],
            wet_day_change_per_k: [0.0; 12],
        }
    }

    /// A constant warming of `dt` K from now on with the given pattern for every unit.
    pub fn constant(pattern: PgwPattern, dt: f64) -> Self {
        Self {
            patterns: vec![pattern],
            warming_k: vec![(0.0, dt)],
            wet_day_change_per_k: [0.0; 12],
        }
    }

    /// Global warming relative to the reference year on `day`, K.
    pub fn warming_at(&self, day: i64) -> f64 {
        let t = decimal_year(day);
        let pts = &self.warming_k;
        match pts.as_slice() {
            [] => 0.0,
            [(_, v)] => *v,
            _ => {
                if t <= pts[0].0 {
                    return pts[0].1;
                }
                for w in pts.windows(2) {
                    if t <= w[1].0 {
                        let f = (t - w[0].0) / (w[1].0 - w[0].0).max(1e-9);
                        return w[0].1 + f * (w[1].1 - w[0].1);
                    }
                }
                pts[pts.len() - 1].1
            }
        }
    }

    /// Pattern of a unit.
    pub fn pattern(&self, unit: usize) -> &PgwPattern {
        if self.patterns.len() == 1 {
            &self.patterns[0]
        } else {
            &self.patterns[unit.min(self.patterns.len() - 1)]
        }
    }
}

/// Large-scale anomaly of one calendar month, in units of the standard deviation across years of
/// the monthly basin mean (a z-score), for each variable in forcing order (precipitation first).
/// `None` leaves the variable to the generator's own slow state.
///
/// A precipitation score of +1 means a month about one standard deviation wetter than normal.
/// An emulator's monthly anomaly `x` (K for temperatures, mm for precipitation totals) becomes
/// a score with [`crate::weather::generator::Generator::anomaly_to_score`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonthConditioning {
    pub year: i64,
    /// Month 1-12.
    pub month: u8,
    pub score: [Option<f64>; 6],
}

impl MonthConditioning {
    pub fn lookup(list: &[MonthConditioning], day: i64) -> Option<[Option<f64>; 6]> {
        if list.is_empty() {
            return None;
        }
        let (y, m, _) = civil_from_days(day);
        list.iter()
            .find(|c| c.year == y && i64::from(c.month) == m)
            .map(|c| c.score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::calendar::days_from_civil;

    #[test]
    fn warming_schedule_interpolates_and_holds_outside() {
        let c = ClimateChange {
            warming_k: vec![(2030.0, 0.0), (2040.0, 1.0)],
            ..ClimateChange::none()
        };
        assert_eq!(c.warming_at(days_from_civil(2020, 1, 1)), 0.0);
        assert!((c.warming_at(days_from_civil(2035, 1, 1)) - 0.5).abs() < 0.01);
        assert_eq!(c.warming_at(days_from_civil(2060, 1, 1)), 1.0);
    }

    #[test]
    fn conditioning_is_found_by_year_and_month() {
        let list = [MonthConditioning {
            year: 2031,
            month: 7,
            score: [Some(1.0), None, None, None, None, None],
        }];
        assert!(MonthConditioning::lookup(&list, days_from_civil(2031, 7, 15)).is_some());
        assert!(MonthConditioning::lookup(&list, days_from_civil(2031, 8, 1)).is_none());
        assert!(MonthConditioning::lookup(&[], days_from_civil(2031, 7, 15)).is_none());
    }
}
