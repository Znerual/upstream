//! Feedbacks of the ice surface on its own melt that a constant degree-day factor leaves out.
//!
//! Three factors on the degree-day factor of the bare ice, all off by default ([`IceFeedback`]):
//!
//! - **Darkening with sustained loss** (`darkening`): a band whose five-year balance is negative loses its
//!   firn and concentrates dust and debris at the surface (Oerlemans, Giesen and van den Broeke 2009,
//!   J. Glaciol. 55(192), 729-736: the summer albedo on the tongue of the Vadret da Morteratsch fell from
//!   0.32 to 0.15):
//!   `1 + darkening * min(1, loss / DARKENING_FULL_MM)`.
//! - **Darkening within the season** (`season`): the longer the ice is bare, the darker it gets:
//!   `1 + season * min(1, ice melt of the year / SEASON_FULL_MM)`.
//! - **Recoupling to the warm surroundings** (`recoupling`): a large glacier cools the air above it; the
//!   cooling fades as it shrinks and breaks up (Shaw et al. 2025, Nat. Clim. Change 15, 1212-1218: 0.83 K
//!   over the ice per K of the surroundings today, recoupling with the retreat). The power law is this
//!   project's form, not theirs: `(area / area at the survey)^-recoupling`, at most [`RECOUPLING_MAX`].
//!
//! The first and the third change at the year end and are kept per band
//! ([`crate::glacier::GlacierBand::ice_feedback`]). Not adopted: on the Austrian glaciers they do not improve the
//! calibration glaciers (`docs/modules/snow-glacier.md`, "Feedbacks of the ice surface"). They are reached through
//! [`crate::glacier::GlacierParams::feedback`] and `country glaciers --variants`; no parameter file sets them, and
//! the GPU path of the glaciers does not know them ([`crate::glacier_batch::supported`]).

/// Mean annual loss of five years (mm w.e.) from which the surface is fully darkened.
pub const DARKENING_FULL_MM: f64 = 2000.0;
/// Ice melt of one season (mm w.e.) from which the surface is fully darkened.
pub const SEASON_FULL_MM: f64 = 3000.0;
/// Upper limit of the recoupling factor: the cooling is gone, 1 / 0.73 (Shaw et al. 2026, EGU26-11494: the air
/// over the ice warms by 0.73 K per K of the surroundings).
pub const RECOUPLING_MAX: f64 = 1.0 / 0.73;

/// Strength of the feedbacks; 0: off.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IceFeedback {
    pub darkening: f64,
    pub season: f64,
    pub recoupling: f64,
}

impl IceFeedback {
    /// Factor of a band for the next year from its mean balance of the last years (mm w.e. per year) and
    /// the share of the outline's surveyed area that is left.
    pub fn year_factor(&self, mean_balance_mm: f64, area_left: f64) -> f64 {
        let dark = 1.0 + self.darkening * (-mean_balance_mm / DARKENING_FULL_MM).clamp(0.0, 1.0);
        let coupled = if self.recoupling > 0.0 && area_left > 0.0 {
            area_left
                .min(1.0)
                .powf(-self.recoupling)
                .min(RECOUPLING_MAX)
        } else {
            1.0
        };
        dark * coupled
    }

    /// Factor within the season after `ice_melt_year_mm` of ice melt.
    pub fn season_factor(&self, ice_melt_year_mm: f64) -> f64 {
        1.0 + self.season * (ice_melt_year_mm / SEASON_FULL_MM).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_feedback_is_one_and_every_feedback_only_raises_the_melt() {
        let off = IceFeedback::default();
        assert_eq!(off.year_factor(-3000.0, 0.2), 1.0);
        assert_eq!(off.season_factor(5000.0), 1.0);
        let f = IceFeedback {
            darkening: 0.2,
            season: 0.3,
            recoupling: 0.1,
        };
        assert_eq!(f.year_factor(500.0, 1.0), 1.0);
        assert!((f.year_factor(-1000.0, 1.0) - 1.1).abs() < 1e-12);
        assert!((f.year_factor(-9000.0, 1.0) - 1.2).abs() < 1e-12);
        assert!((f.year_factor(0.0, 0.5) - 2f64.powf(0.1)).abs() < 1e-12);
        assert_eq!(f.year_factor(0.0, 1e-9), RECOUPLING_MAX);
        assert!((f.season_factor(1500.0) - 1.15).abs() < 1e-12);
    }
}
