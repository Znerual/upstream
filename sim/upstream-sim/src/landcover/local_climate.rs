//! Local biophysical temperature effect of land cover (roadmap item 13, `docs/modules/landcover.md`,
//! "Land use and weather").
//!
//! A change of the land surface changes the near-surface air temperature where it happens, through
//! evapotranspiration, roughness and albedo: in the temperate zone a forest is cooler than open land by
//! day in summer and about neutral or slightly warmer at night and in winter, and a settlement is warmer
//! than its rural surroundings (urban heat island). The effect is given per land-cover group as an offset
//! of the daily minimum and maximum air temperature relative to open land (the groups without an entry,
//! crop and grass, are the reference), in January and in July; the months between follow a cosine:
//!
//! ```text
//! dT(month) = T_jan + (T_jul - T_jan) * (1 - cos(2 pi (month - 1) / 12)) / 2
//! ```
//!
//! A unit's offset is the share-weighted change of its land classes against a reference mix:
//! `dT = sum_c (s_now[c] - s_ref[c]) dT_group(c)`. The game takes the historical land cover of the year
//! as the reference, so only the player's departure from history acts: the recorded weather already
//! contains the effect of the land cover of its time (history plus divergence, `docs/design.md` 5.1).
//! The values and their sources are in the `[local_climate]` tables of `regions/common/landcover.toml`.
//! The offset changes the forcing temperature of the unit, which drives evapotranspiration (reference
//! evapotranspiration recomputed from the warmer or cooler day) and degree-day snowmelt.
//!
//! Units: K, shares 0 to 1.

use super::params::ClassParams;

/// Temperature offsets of one group relative to open land, K: `[January, July]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroupOffset {
    pub t_min: [f64; 2],
    pub t_max: [f64; 2],
}

/// Weight of July in a calendar month (0 in January, 1 in July).
pub fn july_weight(month: u32) -> f64 {
    let m = f64::from(month.clamp(1, 12) - 1);
    0.5 * (1.0 - (2.0 * std::f64::consts::PI * m / 12.0).cos())
}

impl GroupOffset {
    /// `(dt_min, dt_max)` in a calendar month, K.
    pub fn at(&self, month: u32) -> (f64, f64) {
        let w = july_weight(month);
        (
            self.t_min[0] + w * (self.t_min[1] - self.t_min[0]),
            self.t_max[0] + w * (self.t_max[1] - self.t_max[0]),
        )
    }
}

/// Offsets of every land class (in the order of the land-cover layer's classes).
#[derive(Clone, Debug, PartialEq)]
pub struct LocalClimate {
    pub by_class: Vec<GroupOffset>,
}

impl LocalClimate {
    /// Reads the `[local_climate.<group>]` tables (`t_min_jan`, `t_min_jul`, `t_max_jan`, `t_max_jul`,
    /// K; missing keys and groups are 0) of a land-cover class table for the classes `classes`.
    pub fn parse(text: &str, classes: &[ClassParams]) -> Result<Self, String> {
        let root: toml::Table =
            toml::from_str(text).map_err(|e| format!("landcover table: {e}"))?;
        let section = root.get("local_climate").and_then(toml::Value::as_table);
        let num = |t: &toml::Table, k: &str| -> Result<f64, String> {
            match t.get(k) {
                None => Ok(0.0),
                Some(v) => v
                    .as_float()
                    .or_else(|| v.as_integer().map(|i| i as f64))
                    .ok_or(format!("local_climate: {k} is not a number")),
            }
        };
        let mut by_class = Vec::with_capacity(classes.len());
        for c in classes {
            let offset = match section
                .and_then(|s| s.get(&c.group))
                .and_then(toml::Value::as_table)
            {
                Some(t) => GroupOffset {
                    t_min: [num(t, "t_min_jan")?, num(t, "t_min_jul")?],
                    t_max: [num(t, "t_max_jan")?, num(t, "t_max_jul")?],
                },
                None => GroupOffset::default(),
            };
            by_class.push(offset);
        }
        Ok(Self { by_class })
    }

    /// True when every class has a zero offset (the table has no `[local_climate]` entries).
    pub fn is_zero(&self) -> bool {
        self.by_class.iter().all(|g| *g == GroupOffset::default())
    }

    /// `(dt_min, dt_max)` of a unit in a calendar month, K, for the class shares `now` against the
    /// reference shares `reference` (both over the land classes, each summing to 1).
    pub fn offsets(&self, month: u32, now: &[f64], reference: &[f64]) -> (f64, f64) {
        let (mut lo, mut hi) = (0.0, 0.0);
        for ((g, a), b) in self.by_class.iter().zip(now).zip(reference) {
            let d = a - b;
            if d != 0.0 {
                let (tn, tx) = g.at(month);
                lo += d * tn;
                hi += d * tx;
            }
        }
        (lo, hi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::landcover::ClassTable;

    const TABLE: &str = include_str!("../../../../regions/common/landcover.toml");

    fn climate() -> (LocalClimate, Vec<ClassParams>) {
        let table = ClassTable::parse(TABLE).unwrap();
        let classes: Vec<ClassParams> = table.land_classes().into_iter().cloned().collect();
        (LocalClimate::parse(TABLE, &classes).unwrap(), classes)
    }

    fn shares(classes: &[ClassParams], pairs: &[(&str, f64)]) -> Vec<f64> {
        classes
            .iter()
            .map(|c| pairs.iter().find(|p| p.0 == c.name).map_or(0.0, |p| p.1))
            .collect()
    }

    #[test]
    fn cosine_runs_from_january_to_july() {
        assert!(july_weight(1).abs() < 1e-12);
        assert!((july_weight(7) - 1.0).abs() < 1e-12);
        assert!((july_weight(4) - 0.5).abs() < 1e-12);
        assert!((july_weight(10) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn no_change_no_offset_and_open_land_is_the_reference() {
        let (lc, classes) = climate();
        let s = shares(&classes, &[("crop", 0.6), ("forest_conifer", 0.4)]);
        for m in 1..=12 {
            assert_eq!(lc.offsets(m, &s, &s), (0.0, 0.0));
        }
        // Crop turned into grass: both are open land.
        let grass = shares(&classes, &[("grass", 0.6), ("forest_conifer", 0.4)]);
        assert_eq!(lc.offsets(7, &grass, &s), (0.0, 0.0));
    }

    /// Afforestation of a farming unit warms its nights by the verified 1.7 K of Lee et al. (2011) north of
    /// 45 N (open land 0.85 K cooler in the annual mean, daily maximum almost identical) and leaves the day
    /// maximum; paving it over warms nights and days. A full conversion gives the group offset itself.
    #[test]
    fn forest_warms_nights_and_towns_warm() {
        let (lc, classes) = climate();
        assert!(!lc.is_zero(), "the common table has local-climate entries");
        let farm = shares(&classes, &[("crop", 1.0)]);
        let forest = shares(&classes, &[("forest_broadleaf", 1.0)]);
        let town = shares(&classes, &[("built", 1.0)]);
        for m in [1, 4, 7, 10] {
            let (tn, tx) = lc.offsets(m, &forest, &farm);
            assert!(
                (tn - 1.7).abs() < 1e-12 && tx.abs() < 1e-12,
                "forest month {m}: {tn} {tx}"
            );
            // Mean of the day: the 0.85 K of Lee et al. (2011).
            assert!((0.5 * (tn + tx) - 0.85).abs() < 1e-12);
        }
        for m in 1..=12 {
            let (tn, tx) = lc.offsets(m, &town, &farm);
            assert!(tn > tx && tx > 0.0, "town month {m}: {tn} {tx}");
        }
        let (_, tx_jul) = lc.offsets(7, &town, &farm);
        // Half the unit converted gives half the effect (linear in the shares).
        let half = shares(&classes, &[("crop", 0.5), ("built", 0.5)]);
        let (_, h) = lc.offsets(7, &half, &farm);
        assert!((h - 0.5 * tx_jul).abs() < 1e-12);
        // Reverting the change reverses the sign: clearing a forest cools the nights.
        let (back, _) = lc.offsets(1, &farm, &forest);
        assert!((back + 1.7).abs() < 1e-12);
    }
}
