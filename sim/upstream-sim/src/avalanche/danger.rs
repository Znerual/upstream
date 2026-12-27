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
//!
//! A level 2 or 3 whose score lies near the limit between them can be shown as "2 to 3" ([`Law::between`]). The half-width of this band is set so that a
//! fixed share of days is marked, and was tested on a winter never used before (section 27 of the research). It changes no level.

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
    /// Half-width of the band around the limit between the levels 2 and 3; 0: no band.
    band: f64,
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
            band: 0.0,
        })
    }

    /// The law with a band of this half-width around the limit between the levels 2 and 3. It must end before the neighbouring limits, so that a day
    /// in it is at level 2 or 3 unless the law of the highest level says otherwise.
    pub fn with_band(mut self, half_width: f64) -> Result<Self, String> {
        let Some(&limit) = self.cuts.get(1) else {
            return Err("a band needs a limit between the levels 2 and 3".into());
        };
        let near = |c: &f64| *c != limit && (c - limit).abs() <= half_width;
        if half_width.is_nan() || half_width < 0.0 || self.cuts.iter().any(near) {
            return Err("the band must end before the next limit".into());
        }
        self.band = half_width;
        Ok(self)
    }

    /// Whether a day with this [`Law::score`] and [`Law::level`] is to be shown as "2 to 3".
    pub fn between(&self, score: f64, level: u8) -> bool {
        (level == 2 || level == 3) && (score - self.cuts[1]).abs() < self.band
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
    /// Liquid share on the wettest aspect.
    pub wet_worst: f64,
    /// Logarithm of the critical crack length in m: mean over the aspects and the shortest.
    pub crack: f64,
    pub crack_worst: f64,
    /// Ice above the weakest faceted layer, mm.
    pub weak_load: f64,
    /// Share of the slopes near failure: from 0 at half to 1 at the whole of the strength, by the weight of the slab and with a skier.
    pub natural_share: f64,
    pub skier_share: f64,
    /// Temperature of the air, degrees C.
    pub air_c: f64,
}

impl RegionMeans {
    /// Number of fields.
    pub const N: usize = 18;

    /// The fields in their order, for fits.
    pub fn values(&self) -> [f64; Self::N] {
        [
            self.new_snow,
            self.rain,
            self.drift,
            self.natural_mean,
            self.natural_worst,
            self.skier_mean,
            self.skier_worst,
            self.persistent,
            self.natural_exp,
            self.wet,
            self.depth,
            self.wet_worst,
            self.crack,
            self.crack_worst,
            self.weak_load,
            self.natural_share,
            self.skier_share,
            self.air_c,
        ]
    }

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
            m.wet_worst += w * p.wet_worst;
            m.crack += w * p.crack;
            m.crack_worst += w * p.crack_worst;
            m.weak_load += w * p.weak_load;
            m.natural_share += w * p.natural_share;
            m.skier_share += w * p.skier_share;
            m.air_c += w * p.air_c;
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
    fn days_near_the_limit_between_two_and_three_are_marked() {
        let f: BTreeMap<String, [f64; 3]> = FEATURES
            .iter()
            .map(|n| (n.to_string(), [0.0, 1.0, 0.0]))
            .collect();
        let law = Law::new(&f, &[-2.0, 0.0], None).unwrap();
        assert!(!law.between(0.0, 3));
        let law = law.with_band(0.5).unwrap();
        let none = [0.0; FEATURES.len()];
        let marked = |s: f64| (law.level(s, &none), law.between(s, law.level(s, &none)));
        assert_eq!(
            [-2.5, -0.5, -0.4, 0.0, 0.4, 0.5].map(marked),
            [
                (1, false),
                (2, false),
                (2, true),
                (3, true),
                (3, true),
                (3, false)
            ]
        );
        // The law of the highest level decides first.
        assert!(!law.between(0.1, 4));
        for wrong in [2.0, -0.1, f64::NAN] {
            assert!(law.clone().with_band(wrong).is_err());
        }
        assert!(Law::new(&f, &[0.0], None).unwrap().with_band(0.1).is_err());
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
