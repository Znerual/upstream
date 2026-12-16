//! Combined pressure indices of a surveyed reach: what several pressures add up to, where each alone
//! would leave the reach in a better class.
//!
//! The status of a river water body is the worse of two components (WFD Annex V): the one for
//! hydromorphology, assessed on the fish and the bed animals, and the one for organic and nutrient
//! pollution, assessed on algae, plants and bed animals. Each has its index: the linear predictor of
//! a proportional-odds regression (McCullagh 1980, Journal of the Royal Statistical Society B 42,
//! 109-142) of that component on the surveyed pressures, the pollution index on the cropland and the
//! built-up land of the whole catchment above the reach. The class follows from four limits on the
//! index ([`Class::from_pressure`]), the probability of each class from the cut points of the
//! regression. No weight is negative: a pressure never improves the status.
//! `pipeline/ecology_pressure_fit.py` fits the weights on the training half of the water bodies
//! (`regions/common/ecology.toml`, `[combined]`; docs/modules/ecology.md).

use super::{Class, Survey, Thresholds, survey_continuity};
use crate::waterbodies::Defaults;

/// Number of terms.
pub const COUNT: usize = 12;

/// Names of the terms (the keys of the `[combined]` tables), in the order of [`Survey::pressures`].
pub const TERMS: [&str; COUNT] = [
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
    "cropland_upstream",
    "built_upstream",
];

/// One index: the weights of the terms, the cut points of the regression (P(class <= k) is the
/// logistic function of `cuts[k]` less the index) and the upper index limits of high, good, moderate
/// and poor.
#[derive(Clone, Debug, PartialEq)]
pub struct PressureIndex {
    pub weights: [f64; COUNT],
    pub cuts: [f64; 4],
    pub limits: [f64; 4],
}

impl PressureIndex {
    /// Reads the table `name`.
    fn read(d: &Defaults, name: &str) -> Result<Self, String> {
        let mut weights = [0.0; COUNT];
        for (w, term) in weights.iter_mut().zip(TERMS) {
            *w = d.number(&format!("{name}.{term}"))?;
            if *w < 0.0 {
                return Err(format!("{name}.{term} must not be negative"));
            }
        }
        let four = |key: &str| -> Result<[f64; 4], String> {
            let v = super::four_numbers(d, &format!("{name}.{key}"))?;
            if v.windows(2).any(|w| w[0] > w[1]) {
                return Err(format!("{name}.{key} must not fall"));
            }
            Ok(v)
        };
        Ok(Self {
            weights,
            cuts: four("cuts")?,
            limits: four("limits")?,
        })
    }

    /// What every term ([`TERMS`]) adds to the index.
    fn parts(&self, pressures: &[f64; COUNT]) -> [f64; COUNT] {
        std::array::from_fn(|i| self.weights[i] * pressures[i])
    }

    fn score(&self, pressures: &[f64; COUNT]) -> (Class, f64) {
        let index = self.parts(pressures).iter().sum();
        (Class::from_pressure(index, &self.limits), index)
    }

    /// Probability that the component is in class k or better, k = high, good, moderate, poor.
    fn at_most(&self, pressures: &[f64; COUNT]) -> [f64; 4] {
        let index: f64 = self.parts(pressures).iter().sum();
        self.cuts.map(|c| 1.0 / (1.0 + (index - c).exp()))
    }
}

/// The two indices of the status.
#[derive(Clone, Debug, PartialEq)]
pub struct CombinedPressures {
    pub habitat: PressureIndex,
    pub pollution: PressureIndex,
}

impl CombinedPressures {
    pub fn read(d: &Defaults) -> Result<Self, String> {
        Ok(Self {
            habitat: PressureIndex::read(d, "combined.habitat")?,
            pollution: PressureIndex::read(d, "combined.pollution")?,
        })
    }

    /// Habitat index and class of a surveyed reach with `fish_passes` of the player. `None` without a
    /// surveyed river.
    pub fn habitat(&self, s: &Survey, fish_passes: usize, t: &Thresholds) -> Option<(Class, f64)> {
        (s.river_km > 0.0).then(|| self.habitat.score(&s.pressures(fish_passes, t)))
    }

    /// Pollution index and class. `None` without the land cover of the catchment.
    pub fn pollution(&self, s: &Survey, t: &Thresholds) -> Option<(Class, f64)> {
        (s.river_km > 0.0 && s.catchment_km > 0.0).then(|| self.pollution.score(&s.pressures(0, t)))
    }

    /// What every term ([`TERMS`]) adds to the index that decides: the pollution index where its class
    /// is the worse one.
    pub fn parts(&self, s: &Survey, fish_passes: usize, t: &Thresholds) -> [f64; COUNT] {
        let pressures = s.pressures(fish_passes, t);
        let polluted =
            self.pollution(s, t).map(|p| p.0) > self.habitat(s, fish_passes, t).map(|h| h.0);
        if polluted {
            self.pollution.parts(&pressures)
        } else {
            self.habitat.parts(&pressures)
        }
    }

    /// Probability of each status class (high to bad) given the surveyed pressures alone: both
    /// components in class k or better, taken as independent given the pressures. The classes of the
    /// map follow from limits set for the best agreement, so the class shown need not be the most
    /// likely one.
    pub fn probabilities(
        &self,
        s: &Survey,
        fish_passes: usize,
        t: &Thresholds,
    ) -> Option<[f64; 5]> {
        self.habitat(s, fish_passes, t)?;
        let pressures = s.pressures(fish_passes, t);
        let mut upto = self.habitat.at_most(&pressures);
        if s.catchment_km > 0.0 {
            for (a, b) in upto.iter_mut().zip(self.pollution.at_most(&pressures)) {
                *a *= b;
            }
        }
        Some(std::array::from_fn(|k| {
            let above = if k < 4 { upto[k] } else { 1.0 };
            above - if k > 0 { upto[k - 1] } else { 0.0 }
        }))
    }
}

impl Survey {
    /// Terms of the index: the common logarithm of one plus the weighted impassable barriers per km of
    /// fish river ([`survey_continuity`]), and as shares of the river length (0..1) the impounded
    /// reaches, the residual-flow reaches in good, in moderate or poor and in bad class, the
    /// hydropeaking reaches, the artificial and the farmed corridor, the straightened reaches and
    /// the reaches with built banks or bed (classes 3 to 5 of the regional survey), and the cropland
    /// and the built-up share of the catchment above the reach.
    pub fn pressures(&self, fish_passes: usize, t: &Thresholds) -> [f64; COUNT] {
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
            share(self.cropland_upstream_km, self.catchment_km),
            share(self.built_upstream_km, self.catchment_km),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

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
        assert_eq!(c.habitat(&free, 0, &t), Some((Class::High, 0.0)));
        assert_eq!(c.habitat(&Survey::default(), 0, &t), None);
        let x = river().pressures(0, &t);
        assert!((x[0] - 1.2f64.log10()).abs() < 1e-12);
        assert!((x[1] - 0.04).abs() < 1e-12 && (x[7] - 0.3).abs() < 1e-12);
        let index = c.habitat(&river(), 0, &t).unwrap().1;
        let expected =
            c.habitat.weights[0] * x[0] + c.habitat.weights[1] * x[1] + c.habitat.weights[7] * x[7];
        assert!((index - expected).abs() < 1e-12);
        for part in [&c.habitat, &c.pollution] {
            assert!(part.weights.iter().all(|w| *w >= 0.0));
        }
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
            .habitat(input.survey.as_ref().unwrap(), 0, &t)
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
        let (many, many_index) = c.habitat(&river(), 0, &t).unwrap();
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
            let (class, index) = c.habitat(&single, 0, &t).unwrap();
            assert!(index < many_index && class <= many);
        }
        let opened = c.habitat(&river(), 2, &t).unwrap().1;
        assert!((many_index - opened - c.habitat.weights[0] * 1.2f64.log10()).abs() < 1e-12);
    }

    /// The land of the catchment sets its own class; without it the element is absent. The
    /// probabilities of the classes add up to one and shift to the worse classes with the pressure.
    #[test]
    fn the_catchment_pollutes_and_the_probabilities_follow() {
        let t = thresholds();
        let c = t.combined.as_ref().unwrap();
        assert_eq!(c.pollution(&river(), &t), None);
        let farmed = |share: f64| Survey {
            catchment_km: 10.0,
            cropland_upstream_km: 10.0 * share,
            barriers: vec![],
            ..river()
        };
        let (clean, dirty) = (farmed(0.0), farmed(0.9));
        assert!(c.pollution(&dirty, &t).unwrap().0 > c.pollution(&clean, &t).unwrap().0);
        let s = score(
            &ReachInput {
                survey: Some(dirty.clone()),
                ..ReachInput::default()
            },
            &t,
        );
        assert!(s.deciding().any(|e| e.0 == Element::Pollution));
        let fails = |s: &Survey| {
            let p = c.probabilities(s, 0, &t).unwrap();
            assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            assert!(p.iter().all(|p| *p >= 0.0));
            p[2..].iter().sum::<f64>()
        };
        assert!(fails(&dirty) > fails(&clean));
        assert_eq!(c.probabilities(&Survey::default(), 0, &t), None);
    }
}
