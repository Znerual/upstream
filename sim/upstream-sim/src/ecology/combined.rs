//! Combined pressure index of a surveyed reach: what several pressures add up to, where each alone
//! would leave the reach in a better class.
//!
//! The index is the linear predictor of a proportional-odds regression (McCullagh 1980, Journal of
//! the Royal Statistical Society B 42, 109-142) of the reported ecological status on the surveyed
//! pressures. The class follows from four limits on the index ([`Class::from_pressure`]). No weight is
//! negative: a pressure never improves the status. `pipeline/ecology_pressure_fit.py` fits the weights on
//! the training half of the water bodies (`regions/common/ecology.toml`, `[combined]`;
//! docs/modules/ecology.md).

use super::{Class, Survey, Thresholds, survey_continuity};
use crate::waterbodies::Defaults;

/// Names of the terms (the keys of `[combined]`), in the order of [`Survey::pressures`].
pub const TERMS: [&str; 10] = [
    "barriers",
    "impounded",
    "residual_good",
    "residual_moderate",
    "residual_bad",
    "peaking",
    "urban",
    "arable",
    "straight",
    "built",
];

/// Weights of the terms and upper index limits of high, good, moderate and poor.
#[derive(Clone, Debug, PartialEq)]
pub struct CombinedPressures {
    pub weights: [f64; 10],
    pub limits: [f64; 4],
}

impl CombinedPressures {
    pub fn read(d: &Defaults, limits: [f64; 4]) -> Result<Self, String> {
        let mut weights = [0.0; 10];
        for (w, name) in weights.iter_mut().zip(TERMS) {
            *w = d.number(&format!("combined.{name}"))?;
            if *w < 0.0 {
                return Err(format!("combined.{name} must not be negative"));
            }
        }
        if limits.windows(2).any(|w| w[0] > w[1]) {
            return Err("combined.limits must not fall".into());
        }
        Ok(Self { weights, limits })
    }

    /// Index and class of a surveyed reach with `fish_passes` of the player. `None` without a surveyed
    /// river.
    pub fn score(&self, s: &Survey, fish_passes: usize, t: &Thresholds) -> Option<(Class, f64)> {
        if s.river_km <= 0.0 {
            return None;
        }
        let index = self.parts(s, fish_passes, t).iter().sum();
        Some((Class::from_pressure(index, &self.limits), index))
    }

    /// What every term ([`TERMS`]) adds to the index.
    pub fn parts(&self, s: &Survey, fish_passes: usize, t: &Thresholds) -> [f64; 10] {
        let mut parts = s.pressures(fish_passes, t);
        for (p, w) in parts.iter_mut().zip(self.weights) {
            *p *= w;
        }
        parts
    }
}

impl Survey {
    /// Terms of the index: the common logarithm of one plus the weighted impassable barriers per km of
    /// fish river ([`survey_continuity`]), and as shares of the river length (0..1) the impounded
    /// reaches, the residual-flow reaches in good, in moderate or poor and in bad class, the
    /// hydropeaking reaches, the artificial and the farmed corridor, the straightened reaches and
    /// the reaches with built banks or bed (classes 3 to 5 of the regional survey).
    pub fn pressures(&self, fish_passes: usize, t: &Thresholds) -> [f64; 10] {
        let share = |a: f64, b: f64| {
            if b > 0.0 {
                (a / b).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let river = self.river_km;
        let barriers = survey_continuity(self, fish_passes, t).map_or(0.0, |c| c.1);
        let [good, moderate, poor, bad] = self.residual_km;
        [
            (1.0 + barriers).log10(),
            share(self.impounded_km, river),
            share(good, river),
            share(moderate + poor, river),
            share(bad, river),
            share(self.peaking_km.iter().sum(), river),
            share(self.urban_km, self.corridor_km),
            share(self.arable_km, self.corridor_km),
            share(self.straight_km, self.sinuosity_km),
            share(self.morph_km[2..].iter().sum(), river),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::TERMS;

    fn thresholds() -> Thresholds {
        Thresholds::from_layers(&[include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../regions/common/ecology.toml"
        ))])
        .unwrap()
    }

    /// A lowland river of 10 km with two barriers, some farmed corridor and a short impoundment.
    fn river() -> Survey {
        Survey {
            river_km: 10.0,
            fish_km: 10.0,
            fish_region: 60,
            barriers: vec![(60, 2, 1)],
            corridor_km: 10.0,
            arable_km: 3.0,
            impounded_km: 0.4,
            ..Survey::default()
        }
    }

    #[test]
    fn a_river_without_pressures_is_high_and_every_pressure_raises_the_index() {
        let t = thresholds();
        let c = t.combined.as_ref().unwrap();
        let free = Survey {
            barriers: vec![],
            arable_km: 0.0,
            impounded_km: 0.0,
            ..river()
        };
        assert_eq!(c.score(&free, 0, &t), Some((Class::High, 0.0)));
        assert_eq!(c.score(&Survey::default(), 0, &t), None);
        let x = river().pressures(0, &t);
        assert!((x[0] - 1.2f64.log10()).abs() < 1e-12);
        assert!((x[1] - 0.04).abs() < 1e-12 && (x[7] - 0.3).abs() < 1e-12);
        let index = c.score(&river(), 0, &t).unwrap().1;
        let expected = c.weights[0] * x[0] + c.weights[1] * x[1] + c.weights[7] * x[7];
        assert!((index - expected).abs() < 1e-12);
        assert_eq!(TERMS.len(), c.weights.len());
        assert!(c.weights.iter().all(|w| *w >= 0.0));
    }

    /// The index decides for the surveyed pressures; the simulated elements can still set a worse
    /// class; without a `[combined]` table the single pressures decide.
    #[test]
    fn the_index_takes_the_place_of_the_single_surveyed_pressures() {
        let mut t = thresholds();
        let input = ReachInput {
            survey: Some(Survey {
                arable_km: 0.0,
                impounded_km: 1.0,
                residual_km: [0.0, 0.0, 0.0, 1.5],
                barriers: vec![],
                ..river()
            }),
            ..ReachInput::default()
        };
        let s = score(&input, &t);
        let (combined, _) = t
            .combined
            .as_ref()
            .unwrap()
            .score(input.survey.as_ref().unwrap(), 0, &t)
            .unwrap();
        assert_eq!(s.limiting().unwrap().0, Element::Combined);
        assert_eq!(s.class(), combined);
        assert!(s.elements.iter().any(|e| e.0 == Element::Impoundment));
        assert!(s.elements.iter().all(|e| e.0 != Element::ResidualFlow));
        let peaking = ReachInput {
            peak_ratio: Some(20.0),
            ..input.clone()
        };
        let s = score(&peaking, &t);
        assert_eq!(s.limiting().unwrap().0, Element::Hydropeaking);
        assert_eq!(combine(&[s.clone(), s], &t).class(), Class::Bad);
        t.combined = None;
        let s = score(&input, &t);
        assert_eq!(s.class(), Class::Bad);
        assert_eq!(s.limiting().unwrap().0, Element::ResidualFlow);
    }

    #[test]
    fn pressures_add_up_and_a_fish_pass_takes_its_barrier_out() {
        let t = thresholds();
        let c = t.combined.as_ref().unwrap();
        let (many, many_index) = c.score(&river(), 0, &t).unwrap();
        for single in [
            Survey {
                arable_km: 0.0,
                impounded_km: 0.0,
                ..river()
            },
            Survey {
                barriers: vec![],
                impounded_km: 0.0,
                ..river()
            },
        ] {
            let (class, index) = c.score(&single, 0, &t).unwrap();
            assert!(index < many_index && class <= many);
        }
        let opened = c.score(&river(), 2, &t).unwrap().1;
        assert!((many_index - opened - c.weights[0] * 1.2f64.log10()).abs() < 1e-12);
    }
}
