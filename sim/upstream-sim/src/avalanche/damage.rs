//! Days on which avalanches can damage the works of a unit, consistent with the danger level that the player sees: a snowfall of three days, as the
//! rule of `crate::hazards`, on a day with a high level in the warning region of the unit, and release terrain in the unit instead of a mean height.
//! Chosen and tested against dated avalanches in `docs/research/avalanche.md`, sections 20 and 21.

use super::{Avalanches, WEATHER};
use crate::hazards::HazardParams;

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamageParams {
    /// Least danger level of the region.
    pub least_level: u8,
    /// Least release terrain of the unit, km2.
    pub least_release_km2: f64,
}

/// The rule and the snowfall that it remembers.
#[derive(Clone, Debug)]
pub struct DamageTrigger {
    least_level: u8,
    snow_3d_mm: f64,
    snow_below_c: f64,
    /// Warning region of the units with enough release terrain.
    regions: Vec<Option<usize>>,
    /// Snowfall of every unit on the last three days, mm; empty again after a trigger.
    snow: Vec<[f64; 3]>,
}

crate::snapshot! { DamageTrigger {
    saved { snow: Vec<[f64; 3]> }
    fixed { least_level, snow_3d_mm, snow_below_c, regions }
} }

impl DamageTrigger {
    /// The rule for the terrain of `model`; the snowfall and its limit are those of `[avalanche]` in `hazards`.
    pub fn new(
        params: &DamageParams,
        hazards: &HazardParams,
        model: &Avalanches,
        units: usize,
    ) -> Self {
        let mut km2 = vec![0.0; units];
        for c in model.cells() {
            km2[c.unit] += c.release_km2.iter().sum::<f64>();
        }
        let regions = model.unit_regions(units).into_iter().zip(km2);
        Self {
            least_level: params.least_level,
            snow_3d_mm: hazards.avalanche_snow_3d_mm,
            snow_below_c: hazards.snow_below_c,
            regions: regions
                .map(|(r, a)| r.filter(|_| a >= params.least_release_km2))
                .collect(),
            snow: vec![[0.0; 3]; units],
        }
    }

    /// One day: `weather` of the units as [`super::Weather::values`], `levels` of the regions (0: none). Units with a trigger and their snowfall of three
    /// days, mm.
    pub fn step(&mut self, weather: &[f32], levels: &[u8]) -> Vec<(usize, f64)> {
        let mut out = Vec::new();
        let days = weather.as_chunks::<WEATHER>().0;
        for (u, ((snow, region), day)) in self
            .snow
            .iter_mut()
            .zip(&self.regions)
            .zip(days)
            .enumerate()
        {
            let [mm, low, high] = [day[0], day[1], day[2]].map(f64::from);
            let new = if 0.5 * (low + high) < self.snow_below_c {
                mm
            } else {
                0.0
            };
            *snow = [snow[1], snow[2], new];
            let sum: f64 = snow.iter().sum();
            let level = region.map_or(0, |r| levels[r]);
            if new > 0.0 && sum >= self.snow_3d_mm && level >= self.least_level {
                out.push((u, sum));
                *snow = [0.0; 3];
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_snow_level_and_terrain() {
        let new = || DamageTrigger {
            least_level: 3,
            snow_3d_mm: 50.0,
            snow_below_c: 1.0,
            regions: vec![Some(0), None, Some(1)],
            snow: vec![[0.0; 3]; 3],
        };
        let day = |mm: f32, c: f32| -> Vec<f32> {
            (0..3)
                .flat_map(|_| {
                    let mut v = [0.0; WEATHER];
                    (v[0], v[1], v[2]) = (mm, c - 2.0, c + 2.0);
                    v
                })
                .collect()
        };
        let mut t = new();
        assert!(t.step(&day(30.0, -5.0), &[3, 2]).is_empty());
        // The second unit has no terrain, the region of the third a low level; its sum waits for the level.
        assert_eq!(t.step(&day(25.0, -5.0), &[3, 2]), [(0, 55.0)]);
        assert_eq!(t.step(&day(1.0, -5.0), &[4, 4]), [(2, 56.0)]);
        let mut rain = new();
        assert!(rain.step(&day(90.0, 4.0), &[4, 4]).is_empty());
        // No trigger on a dry day after the storm.
        let mut dry = new();
        dry.step(&day(90.0, -5.0), &[2, 2]);
        assert!(dry.step(&day(0.0, -5.0), &[4, 4]).is_empty());
    }
}
