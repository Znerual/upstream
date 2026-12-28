//! Danger level of a region from boosted trees (`docs/research/avalanche.md`, sections 37 and 38).
//!
//! Three forests give the chance of level 2, 3 and 4 or more; the level is the highest whose chance reaches its limit. They read quantities of the
//! region that need the weather of 30 days, and four of them averaged over the regions around. The bulletins of several services stand behind the
//! fit, and the law knows the service, because the same snow gets other levels from another one; a region plays with its own service.
//!
//! Until a bare summer day was seen ([`Levels::ready`]) the memory is not whole, and the ordered law of [`super::danger`] gives the level. The level is a
//! simulation, not a bulletin.

use std::collections::BTreeMap;

use rayon::prelude::*;

use super::danger::RegionMeans;
use super::events::{FEATURES, Forest, ForestTable, Past, features, place};
use super::release::Gumbel;
use super::{Region, fast};

/// Room for the averages and the service beside the quantities of a region.
const SPACE: usize = 8;

/// The fitted law, as `pipeline/avalanche_level.py` wrote it.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelLaw {
    pub features: Vec<String>,
    /// Quantities averaged over the regions around, and the distance of the average, km.
    pub near: Vec<String>,
    pub near_km: f64,
    pub services: Vec<String>,
    /// Chances of level 2, 3 and 4 or more from which a day has it.
    pub cuts: [f64; 3],
    pub forests: [ForestTable; 3],
}

/// `[level]` of the `avalanche.toml` of a region.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelParams {
    /// File of the [`LevelLaw`] beside it.
    pub law: String,
    pub service: String,
    /// File beside it with the centres of the regions, km: name to x and y. A region without one has nothing around it.
    pub centres: String,
}

/// The law for the regions of a map. The caller keeps the memory.
#[derive(Clone, Debug)]
pub struct Levels {
    forests: [(f64, Forest); 3],
    cuts: [f64; 3],
    /// Half-width of the band of chances around the limit of level 3 that is shown as "2 to 3".
    band: f64,
    /// Places of the averaged quantities in the features.
    near: Vec<usize>,
    /// Weights of all regions around every region.
    around: Vec<Vec<f64>>,
    service: f64,
}

/// Weights of all regions around every region: normal in the distance, times the release terrain. A region without a centre stands alone.
fn around(centres: &[Option<[f64; 2]>], km2: &[f64], near_km: f64) -> Vec<Vec<f64>> {
    let of = |k: usize| {
        let weight = centres.iter().zip(km2).enumerate().map(|(n, (b, km2))| {
            let near = match (centres[k], b) {
                (Some(a), Some(b)) => {
                    let d = (a[0] - b[0]).hypot(a[1] - b[1]) / near_km;
                    fast::exp(-0.5 * d * d)
                }
                _ => f64::from(u8::from(k == n)),
            };
            near * km2.max(1e-9)
        });
        let weight: Vec<f64> = weight.collect();
        let sum: f64 = weight.iter().sum();
        weight.iter().map(|w| w / sum).collect()
    };
    (0..centres.len()).map(of).collect()
}

impl Levels {
    pub fn new(
        law: &LevelLaw,
        params: &LevelParams,
        centres: &BTreeMap<String, [f64; 2]>,
        regions: &[Region],
        band: f64,
    ) -> Result<Self, String> {
        let own = law.features.iter().map(|n| place(n));
        let mut names: Vec<usize> = own.collect::<Result<_, _>>()?;
        let near = law.near.iter().map(|n| place(n));
        let near: Vec<usize> = near.collect::<Result<_, _>>()?;
        // The averages and the service follow after the quantities of the region.
        names.extend(FEATURES.len()..=FEATURES.len() + near.len());
        let mut forests: [(f64, Forest); 3] = Default::default();
        for ((base, forest), table) in forests.iter_mut().zip(&law.forests) {
            *base = table.base;
            for tree in &table.trees {
                forest.add(tree, &names)?;
            }
        }
        let service = law.services.iter().position(|s| *s == params.service);
        let service = service.ok_or(format!("level: unknown service {}", params.service))? as f64;
        let places: Vec<Option<[f64; 2]>> = regions
            .iter()
            .map(|r| centres.get(&r.id).copied())
            .collect();
        if near.len() >= SPACE {
            return Err("level: too many averages".into());
        }
        if !(0.0..1.0).contains(&band) || law.near_km.is_nan() || law.near_km <= 0.0 {
            return Err("level: the band or the distance is wrong".into());
        }
        let km2: Vec<f64> = regions.iter().map(|r| r.km2).collect();
        Ok(Self {
            around: around(&places, &km2, law.near_km),
            forests,
            cuts: law.cuts,
            band,
            near,
            service,
        })
    }

    /// Chances of level 2, 3 and 4 or more in every region; the day enters the memory `past`.
    pub(super) fn chances(
        &self,
        day_of_year: u32,
        means: &[RegionMeans],
        past: &mut [Past],
    ) -> Vec<[f64; 3]> {
        // No return period is among the quantities.
        let none = [Gumbel {
            location: 0.0,
            scale: 1.0,
        }; 3];
        let rows: Vec<[f64; FEATURES.len()]> = means
            .iter()
            .zip(past)
            .map(|(m, past)| {
                past.add(m);
                features(day_of_year, m, past, &none)
            })
            .collect();
        rows.par_iter()
            .zip(&self.around)
            .with_min_len(35)
            .map(|(row, around)| {
                let mut x = [0.0; FEATURES.len() + SPACE];
                x[..FEATURES.len()].copy_from_slice(row);
                for (to, from) in self.near.iter().enumerate() {
                    let sum = around.iter().zip(&rows).map(|(w, r)| w * r[*from]);
                    x[FEATURES.len() + to] = sum.sum();
                }
                x[FEATURES.len() + self.near.len()] = self.service;
                let chance = |(base, forest): &(f64, Forest)| {
                    1.0 / (1.0 + fast::exp(-(base + forest.grow(&x)).clamp(-30.0, 30.0)))
                };
                self.forests.each_ref().map(chance)
            })
            .collect()
    }

    /// Level from the chances, and whether it is shown as "2 to 3".
    pub fn level(&self, chance: [f64; 3]) -> (u8, bool) {
        let [two, three, four] = [0, 1, 2].map(|k| chance[k] >= self.cuts[k]);
        if four {
            return (4, false);
        }
        let level = 1 + u8::from(two) + u8::from(three);
        let near = (chance[1] - self.cuts[1]).abs() < self.band;
        (level, near && (level == 2 || level == 3))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn law() -> LevelLaw {
        // Level 2 from 10 mm in three days on, level 3 from 20 mm around, level 4 with another service only.
        let forest = |feature: f64, limit: f64| ForestTable {
            base: 0.0,
            trees: vec![vec![vec![feature, limit, 1.0, 2.0], vec![-3.0], vec![3.0]]],
        };
        LevelLaw {
            features: vec!["snow_3d".into()],
            near: vec!["snow_3d".into()],
            near_km: 10.0,
            services: vec!["a".into(), "b".into()],
            cuts: [0.6, 0.5, 0.5],
            forests: [forest(0.0, 10.0), forest(1.0, 20.0), forest(2.0, 0.5)],
        }
    }

    fn levels(service: &str, band: f64) -> Result<Levels, String> {
        let region = |id: &str| Region {
            id: id.into(),
            cells: Vec::new(),
            km2: 1.0,
        };
        let params = LevelParams {
            law: String::new(),
            service: service.into(),
            centres: String::new(),
        };
        let centres = [("A", 0.0), ("B", 0.0), ("C", 500.0)].map(|(n, x)| (n.into(), [x, 0.0]));
        let regions = ["A", "B", "C"].map(region);
        Levels::new(&law(), &params, &centres.into(), &regions, band)
    }

    #[test]
    fn the_level_follows_the_region_its_surroundings_and_the_service() {
        let snow = |mm: [f64; 3]| {
            mm.map(|new_snow| RegionMeans {
                new_snow,
                ..RegionMeans::default()
            })
        };
        let of = |l: &Levels, mm| {
            let mut past = [Past::default(); 3];
            let chances = l.chances(1, &snow(mm), &mut past);
            chances.iter().map(|c| l.level(*c).0).collect::<Vec<_>>()
        };
        let a = levels("a", 0.0).unwrap();
        // A and B lie together, so B shares the mean of 30 mm; it stays below level 2 and level 3 still counts one.
        assert_eq!(of(&a, [60.0, 0.0, 15.0]), [3, 2, 2]);
        assert_eq!(of(&a, [0.0, 0.0, 5.0]), [1, 1, 1]);
        assert_eq!(of(&levels("b", 0.0).unwrap(), [0.0; 3]), [4, 4, 4]);
        assert!(levels("c", 0.0).unwrap_err().contains("service"));
        // Without its centre a region stands alone, here with 60 mm of its own for level 3 and none from A for B.
        let mut alone = a.clone();
        assert!(alone.around[0][1] > 0.4 && alone.around[0][2] < 1e-9);
        alone.around = around(
            &[None, Some([0.0; 2]), Some([9.0, 0.0])],
            &[2.0, 1.0, 1.0],
            10.0,
        );
        assert_eq!(alone.around[0], [1.0, 0.0, 0.0]);
        assert_eq!(of(&alone, [60.0, 0.0, 0.0]), [3, 1, 1]);
        // Three days of snow count.
        let mut past = [Past::default(); 3];
        for day in 1..=3 {
            let c = a.chances(day, &snow([0.0, 0.0, 7.0]), &mut past);
            assert_eq!(a.level(c[2]).0, [1, 2, 3][day as usize - 1], "day {day}");
        }
    }

    #[test]
    fn the_band_marks_days_near_level_3_only() {
        let l = levels("a", 0.1).unwrap();
        assert_eq!(l.level([0.9, 0.45, 0.0]), (2, true));
        assert_eq!(l.level([0.9, 0.55, 0.0]), (3, true));
        assert_eq!(l.level([0.9, 0.35, 0.0]), (2, false));
        assert_eq!(l.level([0.5, 0.45, 0.0]), (1, false));
        assert_eq!(l.level([0.9, 0.55, 0.7]), (4, false));
    }
}
