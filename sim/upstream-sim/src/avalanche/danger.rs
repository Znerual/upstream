//! Danger level of a region: an ordered logistic law on the snow and the stability of its slopes.
//!
//! `score = sum(weight (x - mean) / sd)`; the level is one more than the number of limits that the score reaches. The law is fitted offline to
//! the levels of a warning service (`docs/research/avalanche.md`) and read from the region's table. The level is a simulation, not a bulletin.
//!
//! The law knows how deep the snow was before the last snowfall: deep snow smooths the ground, and the areas from which slabs release grow with
//! the depth (Veitinger and Sovilla 2016, Nat. Hazards Earth Syst. Sci. 16, 1953). The same new snow is less dangerous on thin early snow.
//!
//! The highest level may have a logistic law of its own on the same features ([`Extreme`]), a partial proportional odds model (Peterson and Harrell
//! 1990, J. R. Stat. Soc. C 39, 205): what separates it from the level below need not be what separates the lower levels.

use std::collections::BTreeMap;

/// Features of the law, in the order in which [`RegionSnow::features`] gives them.
pub const FEATURES: [&str; 21] = [
    "new_snow_1d",
    "new_snow_3d",
    "new_snow_3d_root",
    "season_sin",
    "season_cos",
    "natural_mean",
    "natural_worst",
    "skier_mean",
    "skier_worst",
    "persistent",
    "wet",
    "wetting",
    "depth",
    "natural_worst_exp",
    "rain_root",
    "drift_1d_root",
    "drift_3d_root",
    "old_depth_log",
    "snow_today_root",
    "snow_yesterday_root",
    "snow_day_before_root",
];

/// Least depth in the logarithm of the old snow, m.
const LEAST_DEPTH_M: f64 = 0.1;

/// A law of its own for the highest level: limit of its score and weights of the features, with the means and deviations of the first law.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extreme {
    pub limit: f64,
    pub weights: BTreeMap<String, f64>,
}

/// The fitted law.
#[derive(Clone, Debug, PartialEq)]
pub struct Law {
    /// Mean, standard deviation and weight of every feature.
    pub terms: [[f64; 3]; FEATURES.len()],
    /// Limits of the score between the levels, rising; without the one to the highest level when that has a law of its own.
    pub cuts: Vec<f64>,
    /// Limit and weights of the highest level.
    pub extreme: Option<(f64, [f64; FEATURES.len()])>,
}

impl Law {
    /// The law from the tables `features` (name to mean, deviation, weight), `cuts` and `extreme`.
    pub fn new(
        features: &BTreeMap<String, [f64; 3]>,
        cuts: &[f64],
        extreme: Option<&Extreme>,
    ) -> Result<Self, String> {
        let named = extreme.iter().flat_map(|e| e.weights.keys());
        if let Some(name) = features
            .keys()
            .chain(named)
            .find(|k| !FEATURES.contains(&k.as_str()))
        {
            return Err(format!("unknown feature {name}"));
        }
        let mut terms = [[0.0; 3]; FEATURES.len()];
        for (term, name) in terms.iter_mut().zip(FEATURES) {
            *term = *features
                .get(name)
                .ok_or(format!("feature {name} is missing"))?;
            if term[1] <= 0.0 {
                return Err(format!("feature {name}: the deviation must be positive"));
            }
        }
        if cuts.is_empty() || cuts.windows(2).any(|w| w[0] >= w[1]) {
            return Err("cuts must rise".into());
        }
        let extreme = extreme
            .map(|e| {
                let mut weights = [0.0; FEATURES.len()];
                for (weight, name) in weights.iter_mut().zip(FEATURES) {
                    *weight = *e
                        .weights
                        .get(name)
                        .ok_or(format!("feature {name} is missing for the highest level"))?;
                }
                Ok::<_, String>((e.limit, weights))
            })
            .transpose()?;
        Ok(Self {
            terms,
            cuts: cuts.to_vec(),
            extreme,
        })
    }

    pub fn score(&self, features: &[f64; FEATURES.len()]) -> f64 {
        self.terms
            .iter()
            .zip(features)
            .map(|([mean, sd, weight], x)| weight * (x - mean) / sd)
            .sum()
    }

    /// Level from 1 of a day with these features and their [`Law::score`].
    pub fn level(&self, score: f64, features: &[f64; FEATURES.len()]) -> u8 {
        let highest = self.extreme.is_some_and(|(limit, weights)| {
            let terms = self.terms.iter().zip(features).zip(weights);
            let own: f64 = terms
                .map(|(([mean, sd, _], x), w)| w * (x - mean) / sd)
                .sum();
            own >= limit
        });
        if highest {
            return self.cuts.len() as u8 + 2;
        }
        1 + self.cuts.iter().filter(|c| score >= **c).count() as u8
    }
}

/// Means over the slopes of a region on one day, weighted with their release terrain.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RegionMeans {
    /// New snow, rain and drifted snow on the most loaded aspect, mm.
    pub new_snow: f64,
    pub rain: f64,
    pub drift: f64,
    /// Logarithms of the stability ratios: mean over the aspects and the worst aspect.
    pub natural_mean: f64,
    pub natural_worst: f64,
    pub skier_mean: f64,
    pub skier_worst: f64,
    pub persistent: f64,
    /// Mean of `exp(min(natural_worst, 1.5))`.
    pub natural_exp: f64,
    /// Liquid share of the volume and depth in m.
    pub wet: f64,
    pub depth: f64,
}

impl RegionMeans {
    /// Sum of weighted parts.
    pub fn mix<'a>(parts: impl Iterator<Item = (f64, &'a Self)>) -> Self {
        let mut m = Self::default();
        for (w, p) in parts {
            m.new_snow += w * p.new_snow;
            m.rain += w * p.rain;
            m.drift += w * p.drift;
            m.natural_mean += w * p.natural_mean;
            m.natural_worst += w * p.natural_worst;
            m.skier_mean += w * p.skier_mean;
            m.skier_worst += w * p.skier_worst;
            m.persistent += w * p.persistent;
            m.natural_exp += w * p.natural_exp;
            m.wet += w * p.wet;
            m.depth += w * p.depth;
        }
        m
    }
}

/// What the law remembers of a region: snow and drift of the two days before and the depth of the three days before, the oldest
/// first, and the wetness of the day before.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RegionSnow {
    new_snow: [f64; 2],
    drift: [f64; 2],
    wet: f64,
    /// Missing in saves from before the law read it: then the snow counts as thin for three days.
    #[serde(default)]
    depth: [f64; 3],
}

impl RegionSnow {
    /// Snowfall of the two days before, mm.
    pub fn earlier_snow(&self) -> f64 {
        self.new_snow.iter().sum()
    }

    /// Drifted snow of the two days before, mm.
    pub fn earlier_drift(&self) -> f64 {
        self.drift.iter().sum()
    }

    /// Features of a day; the day becomes the day before.
    pub fn features(&mut self, day_of_year: u32, m: &RegionMeans) -> [f64; FEATURES.len()] {
        let angle = std::f64::consts::TAU * f64::from(day_of_year) / 365.0;
        let three = (m.new_snow + self.earlier_snow()) / 40.0;
        let drift = m.drift + self.drift.iter().sum::<f64>();
        let wetting = (m.wet - self.wet).max(0.0) * 50.0;
        let old_depth = self.depth[0].max(LEAST_DEPTH_M).ln();
        let [before, yesterday] = self.new_snow;
        self.depth = [self.depth[1], self.depth[2], m.depth];
        self.new_snow = [self.new_snow[1], m.new_snow];
        self.drift = [self.drift[1], m.drift];
        self.wet = m.wet;
        [
            m.new_snow / 20.0,
            three,
            three.sqrt(),
            angle.sin(),
            angle.cos(),
            m.natural_mean,
            m.natural_worst,
            m.skier_mean,
            m.skier_worst,
            m.persistent,
            m.wet,
            wetting,
            m.depth,
            m.natural_exp,
            (m.rain / 10.0).sqrt(),
            (m.drift / 10.0).sqrt(),
            (drift / 20.0).sqrt(),
            old_depth,
            (m.new_snow / 20.0).sqrt(),
            (yesterday / 20.0).sqrt(),
            (before / 20.0).sqrt(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_follow_the_limits_and_a_law_must_be_complete() {
        let mut f: BTreeMap<String, [f64; 3]> = FEATURES
            .iter()
            .map(|n| (n.to_string(), [0.0, 1.0, 0.0]))
            .collect();
        f.insert("new_snow_1d".into(), [1.0, 2.0, 4.0]);
        let law = Law::new(&f, &[-1.0, 0.5, 3.0], None).unwrap();
        let score = |mm: f64| {
            law.score(&RegionSnow::default().features(
                1,
                &RegionMeans {
                    new_snow: mm,
                    ..Default::default()
                },
            ))
        };
        assert_eq!(score(20.0), 0.0);
        assert_eq!(score(60.0), 4.0);
        let none = [0.0; FEATURES.len()];
        assert_eq!(
            [-2.0, -1.0, 0.0, 3.0].map(|s| law.level(s, &none)),
            [1, 2, 2, 4]
        );
        assert!(Law::new(&f, &[1.0, 0.0], None).is_err());
        f.remove("wet");
        assert!(Law::new(&f, &[0.0], None).unwrap_err().contains("wet"));
    }

    #[test]
    fn the_highest_level_can_have_a_law_of_its_own() {
        let f: BTreeMap<String, [f64; 3]> = FEATURES
            .iter()
            .map(|n| (n.to_string(), [1.0, 2.0, 0.0]))
            .collect();
        let mut own = Extreme {
            limit: 1.5,
            weights: FEATURES.iter().map(|n| (n.to_string(), 0.0)).collect(),
        };
        own.weights.insert("depth".into(), 3.0);
        let law = Law::new(&f, &[-1.0, 0.5], Some(&own)).unwrap();
        let mut x = [0.0; FEATURES.len()];
        x[12] = 1.9;
        assert_eq!([-2.0, 0.0, 9.0].map(|s| law.level(s, &x)), [1, 2, 3]);
        x[12] = 2.0;
        assert_eq!([-2.0, 9.0].map(|s| law.level(s, &x)), [4, 4]);
        own.weights.remove("rain_root");
        assert!(
            Law::new(&f, &[0.0], Some(&own))
                .unwrap_err()
                .contains("rain_root")
        );
    }

    #[test]
    fn remembers_three_days() {
        let mut r = RegionSnow::default();
        let day = |mm: f64| RegionMeans {
            new_snow: mm,
            drift: mm / 2.0,
            wet: mm / 1000.0,
            ..Default::default()
        };
        r.features(1, &day(10.0));
        r.features(2, &day(20.0));
        let f = r.features(3, &day(30.0));
        assert!(
            (f[1] - 1.5).abs() < 1e-12
                && (f[16] - 1.5_f64.sqrt()).abs() < 1e-12
                && (f[11] - 0.5).abs() < 1e-12
        );
        let roots = [1.5_f64, 1.0, 0.5].map(f64::sqrt);
        assert!(
            f[18..]
                .iter()
                .zip(roots)
                .all(|(a, b)| (a - b).abs() < 1e-12)
        );
        assert!((r.features(4, &day(0.0))[1] - 1.25).abs() < 1e-12);
    }

    #[test]
    fn old_snow_is_the_depth_of_three_days_before() {
        let mut r = RegionSnow::default();
        let mut old = |m: f64| {
            r.features(
                1,
                &RegionMeans {
                    depth: m,
                    ..Default::default()
                },
            )[17]
        };
        let thin = LEAST_DEPTH_M.ln();
        assert_eq!([old(0.05), old(2.0), old(3.0)], [thin; 3]);
        assert_eq!(
            [old(4.0), old(4.0), old(4.0)],
            [thin, 2.0_f64.ln(), 3.0_f64.ln()]
        );
    }
}
