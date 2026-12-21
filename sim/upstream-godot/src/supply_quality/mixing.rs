//! Mixing volume of the groundwater quality (`docs/modules/quality.md`, "Mixing volume of the
//! aquifer cells"), an opt-in tool: off unless the quality table sets
//! `groundwater.mixing_volume` to 1 (or the environment sets `UPSTREAM_MIXING_VOLUME=1`).
//!
//! When on, the nitrate and the dissolved solids of an aquifer cell mix in a volume of their
//! own: the unit's area outside karst times an effective mixing depth times an effective
//! porosity of the rock type of the unit (`groundwater.mixing_depth_m_<type>` and
//! `groundwater.mixing_porosity_<type>` of the quality table, types as for the
//! denitrification, [`RedoxType`]). The water that enters and leaves the cell (recharge,
//! drain, pumping, lateral flow) still comes from the hydrology; only the storage that the
//! calibration of the discharge does not identify (specific yield times thickness) no longer
//! sets the concentration. A type without both entries keeps the saturated volume of the
//! hydrology. When off (the default) every cell keeps the saturated volume of the hydrology,
//! as before the tool. The refit of 2026-12-21 (validation entry 2026-12-21-01) did not meet
//! its rule, so Austria keeps it off.

use upstream_sim::quality::coupling::mixing_volume_m3;

use super::{RedoxType, SupplyQuality, Tables};

/// Switch of the quality table: 1 turns the mixing volume on, 0 or no entry leaves it off.
const SWITCH: &str = "groundwater.mixing_volume";
/// Environment switch for experiments: `1` turns the tool on, `0` off, whatever the table.
const SWITCH_ENV: &str = "UPSTREAM_MIXING_VOLUME";
/// Environment hook of the fit (validation entry 2026-12-21-01): mixing depths in m by type
/// key that replace the table's, e.g. `"molasse=30,flysch=10"`.
const DEPTH_OVERRIDE: &str = "UPSTREAM_MIXING_DEPTHS";

/// Whether the table (or the environment) turns the mixing volume on.
fn enabled(table: &Tables) -> bool {
    match std::env::var(SWITCH_ENV).ok().as_deref().map(str::trim) {
        Some("1") => true,
        Some("0") => false,
        _ => table.num(SWITCH).unwrap_or(0.0) > 0.0,
    }
}

/// Mixing water depth of every rock type, m (depth times porosity; `None` where the table has
/// not both values), with `overrides` of the depth by type key.
fn water_by_type(table: &Tables, overrides: &[(String, f64)]) -> Vec<(RedoxType, Option<f64>)> {
    let water = |t: RedoxType| -> Option<f64> {
        let depth = overrides
            .iter()
            .find(|(k, _)| k == t.key())
            .map(|x| x.1)
            .or_else(|| table.num(&format!("groundwater.mixing_depth_m_{}", t.key())))?;
        let porosity = table.num(&format!("groundwater.mixing_porosity_{}", t.key()))?;
        Some(depth.max(0.0) * porosity.clamp(0.0, 1.0))
    };
    RedoxType::ALL.iter().map(|&t| (t, water(t))).collect()
}

impl SupplyQuality {
    /// Water depth that mixes in the aquifer cell of every unit, m (mixing depth times
    /// porosity of its rock type; 0 where the table has no values for the type). Empty when
    /// the tool is off, without geology or without any mixing entry in the table.
    pub fn mixing_water_m(&self) -> Vec<f64> {
        if self.redox.is_empty() || !enabled(&self.table) {
            return Vec::new();
        }
        let overrides: Vec<(String, f64)> = std::env::var(DEPTH_OVERRIDE)
            .unwrap_or_default()
            .split(',')
            .filter_map(|kv| {
                let (k, v) = kv.split_once('=')?;
                Some((k.trim().to_string(), v.trim().parse().ok()?))
            })
            .collect();
        let by_type = water_by_type(&self.table, &overrides);
        if by_type.iter().all(|(_, w)| w.is_none()) {
            return Vec::new();
        }
        self.redox
            .iter()
            .map(|r| {
                by_type
                    .iter()
                    .find(|(t, _)| t == r)
                    .and_then(|x| x.1)
                    .unwrap_or(0.0)
            })
            .collect()
    }

    /// Mixing volume of the aquifer cell of every unit, m3, from the unit areas (km2) and karst
    /// shares; empty as [`Self::mixing_water_m`] (the cells then keep the hydrology's volume).
    pub fn mixing_volumes_m3(&self, area_km2: &[f64], karst_share: &[f64]) -> Vec<f64> {
        let water = self.mixing_water_m();
        if water.len() != area_km2.len() {
            return Vec::new();
        }
        water
            .iter()
            .enumerate()
            .map(|(u, w)| {
                mixing_volume_m3(
                    area_km2[u] * 1e6,
                    karst_share.get(u).copied().unwrap_or(0.0),
                    *w,
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMON: &str = include_str!("../../../../regions/common/quality.toml");
    const AUSTRIA: &str = include_str!("../../../../regions/austria/quality.toml");

    /// Austria's table leaves the tool off (the cells keep the hydrology's volume, as before);
    /// switched on, it gives the fitted Molasse water of 16 m x 0.05 and the literature values.
    #[test]
    fn the_mixing_volume_is_off_unless_the_table_turns_it_on() {
        if std::env::var(SWITCH_ENV).is_ok() {
            return;
        }
        let off = Tables::parse(COMMON, Some(AUSTRIA)).unwrap();
        assert!(!enabled(&off));
        let on_text = AUSTRIA.replace(
            "[groundwater.mixing_volume]\nvalue = 0",
            "[groundwater.mixing_volume]\nvalue = 1",
        );
        assert_ne!(on_text, AUSTRIA, "the table names the switch");
        let on = Tables::parse(COMMON, Some(&on_text)).unwrap();
        assert!(enabled(&on));
        let water = water_by_type(&on, &[]);
        let get = |t: RedoxType| water.iter().find(|x| x.0 == t).and_then(|x| x.1).unwrap();
        assert!((get(RedoxType::Molasse) - 0.8).abs() < 1e-12);
        assert!((get(RedoxType::Quaternary) - 1.5).abs() < 1e-12);
        let deeper = water_by_type(&on, &[("molasse".to_string(), 40.0)]);
        let m = deeper.iter().find(|x| x.0 == RedoxType::Molasse).unwrap().1;
        assert!((m.unwrap() - 2.0).abs() < 1e-12);
    }
}
