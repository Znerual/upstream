//! Mixing volume of the groundwater quality (`docs/modules/quality.md`, "Mixing volume of the
//! aquifer cells").
//!
//! The nitrate and the dissolved solids of an aquifer cell mix in a volume of their own: the
//! unit's area outside karst times an effective mixing depth times an effective porosity of
//! the rock type of the unit (`groundwater.mixing_depth_m_<type>` and
//! `groundwater.mixing_porosity_<type>` of the quality table, types as for the
//! denitrification, [`RedoxType`]). The water that enters and leaves the cell (recharge,
//! drain, pumping, lateral flow) still comes from the hydrology; only the storage that the
//! calibration of the discharge does not identify (specific yield times thickness) no longer
//! sets the concentration. A type without both entries keeps the saturated volume of the
//! hydrology.

use upstream_sim::quality::coupling::mixing_volume_m3;

use super::{RedoxType, SupplyQuality};

/// Environment hook of the fit (`docs/validation/`, entry of 2026-12-21): mixing depths in m
/// by type key that replace the table's, e.g. `"molasse=30,flysch=10"`.
const DEPTH_OVERRIDE: &str = "UPSTREAM_MIXING_DEPTHS";

impl SupplyQuality {
    /// Water depth that mixes in the aquifer cell of every unit, m (mixing depth times
    /// porosity of its rock type; 0 where the table has no values for the type). Empty
    /// without geology or without any mixing entry in the table.
    pub fn mixing_water_m(&self) -> Vec<f64> {
        let overrides: Vec<(String, f64)> = std::env::var(DEPTH_OVERRIDE)
            .unwrap_or_default()
            .split(',')
            .filter_map(|kv| {
                let (k, v) = kv.split_once('=')?;
                Some((k.trim().to_string(), v.trim().parse().ok()?))
            })
            .collect();
        let water = |t: RedoxType| -> Option<f64> {
            let depth = overrides
                .iter()
                .find(|(k, _)| k == t.key())
                .map(|x| x.1)
                .or_else(|| {
                    self.table
                        .num(&format!("groundwater.mixing_depth_m_{}", t.key()))
                })?;
            let porosity = self
                .table
                .num(&format!("groundwater.mixing_porosity_{}", t.key()))?;
            Some(depth.max(0.0) * porosity.clamp(0.0, 1.0))
        };
        if self.redox.is_empty() {
            return Vec::new();
        }
        let by_type: Vec<(RedoxType, Option<f64>)> =
            RedoxType::ALL.iter().map(|&t| (t, water(t))).collect();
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
    /// shares; empty as [`Self::mixing_water_m`].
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
