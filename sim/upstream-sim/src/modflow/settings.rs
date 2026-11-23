//! Settings of the MODFLOW 6 valley-aquifer model, read from TOML.
//!
//! Defaults live in `regions/common/modflow.toml`, not in code: [`Settings::from_tables`]
//! takes the common table first and then any number of override tables (a catchment's
//! `[modflow]` table) and fails when a key is missing after merging.

/// Parameters of the valley-aquifer model (units in the module documentation and in
/// `regions/common/modflow.toml`).
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub cell_m: f64,
    pub valley_stream_km2: f64,
    pub hand_max_m: f64,
    pub slope_max: f64,
    pub channel_km2: f64,
    pub buffer_m: f64,
    pub min_component_cells: usize,
    pub base_below_channel_m: f64,
    pub max_thickness_m: f64,
    pub min_thickness_m: f64,
    pub edge_drain_distance_m: f64,
    pub edge_drain_height_m: f64,
    pub edge_drain_scale: f64,
    pub surface_drain_thickness_m: f64,
    pub depth_coef: f64,
    pub depth_exp: f64,
    pub width_coef: f64,
    pub width_exp: f64,
    pub bed_conductivity_ms: f64,
    pub bed_thickness_m: f64,
    pub conductivity_scale: f64,
    pub specific_yield_scale: f64,
    pub recharge_factor: f64,
    pub specific_storage: f64,
    pub steps_per_period: usize,
    pub head_closure_m: f64,
    pub flow_closure_m3d: f64,
    pub coupling_relax_head: f64,
    pub coupling_relax_drain: f64,
    pub drain_ratio_min: f64,
    pub drain_ratio_max: f64,
    pub reference_years: f64,
    pub coupling_min_valley_share: f64,
}

impl Settings {
    /// Parses TOML documents with a `[modflow]` table each; later documents override earlier
    /// ones key by key. Every key must be present in the merged result.
    pub fn from_tables(documents: &[&str]) -> Result<Self, String> {
        let mut merged = toml::Table::new();
        for text in documents {
            let doc: toml::Table = text.parse().map_err(|e| format!("modflow settings: {e}"))?;
            if let Some(table) = doc.get("modflow").and_then(toml::Value::as_table) {
                for (k, v) in table {
                    merged.insert(k.clone(), v.clone());
                }
            }
        }
        let num = |key: &str| -> Result<f64, String> {
            let v = merged
                .get(key)
                .ok_or_else(|| format!("modflow settings: missing '{key}'"))?;
            v.as_float()
                .or_else(|| v.as_integer().map(|i| i as f64))
                .ok_or_else(|| format!("modflow settings: '{key}' must be a number"))
        };
        let positive = |key: &str| -> Result<f64, String> {
            let v = num(key)?;
            if v > 0.0 {
                Ok(v)
            } else {
                Err(format!("modflow settings: '{key}' must be positive"))
            }
        };
        Ok(Self {
            cell_m: positive("cell_m")?,
            valley_stream_km2: positive("valley_stream_km2")?,
            hand_max_m: positive("hand_max_m")?,
            slope_max: positive("slope_max")?,
            channel_km2: positive("channel_km2")?,
            buffer_m: num("buffer_m")?.max(0.0),
            min_component_cells: num("min_component_cells")?.max(1.0) as usize,
            base_below_channel_m: num("base_below_channel_m")?,
            max_thickness_m: positive("max_thickness_m")?,
            min_thickness_m: positive("min_thickness_m")?,
            edge_drain_distance_m: positive("edge_drain_distance_m")?,
            edge_drain_height_m: num("edge_drain_height_m")?,
            edge_drain_scale: num("edge_drain_scale")?.max(0.0),
            surface_drain_thickness_m: positive("surface_drain_thickness_m")?,
            depth_coef: positive("depth_coef")?,
            depth_exp: num("depth_exp")?,
            width_coef: positive("width_coef")?,
            width_exp: num("width_exp")?,
            bed_conductivity_ms: positive("bed_conductivity_ms")?,
            bed_thickness_m: positive("bed_thickness_m")?,
            conductivity_scale: positive("conductivity_scale")?,
            specific_yield_scale: positive("specific_yield_scale")?,
            recharge_factor: num("recharge_factor")?.max(0.0),
            specific_storage: positive("specific_storage")?,
            steps_per_period: num("steps_per_period")?.max(1.0) as usize,
            head_closure_m: positive("head_closure_m")?,
            flow_closure_m3d: positive("flow_closure_m3d")?,
            coupling_relax_head: num("coupling_relax_head")?.clamp(0.0, 1.0),
            coupling_relax_drain: num("coupling_relax_drain")?.clamp(0.0, 1.0),
            drain_ratio_min: positive("drain_ratio_min")?,
            drain_ratio_max: positive("drain_ratio_max")?,
            reference_years: positive("reference_years")?,
            coupling_min_valley_share: num("coupling_min_valley_share")?.max(0.0),
        })
    }

    /// River depth, m, at discharge `q_m3s` (hydraulic geometry).
    pub fn depth_m(&self, q_m3s: f64) -> f64 {
        self.depth_coef * q_m3s.max(1e-3).powf(self.depth_exp)
    }

    /// River width, m, at discharge `q_m3s` (hydraulic geometry).
    pub fn width_m(&self, q_m3s: f64) -> f64 {
        self.width_coef * q_m3s.max(1e-3).powf(self.width_exp)
    }
}

/// The common defaults of the repository, for tests and tools that run without a region.
pub const COMMON_DEFAULTS: &str = include_str!("../../../../regions/common/modflow.toml");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_defaults_parse_and_overrides_win() {
        let s = Settings::from_tables(&[COMMON_DEFAULTS]).unwrap();
        assert_eq!(s.cell_m, 100.0);
        let o = Settings::from_tables(&[COMMON_DEFAULTS, "[modflow]\ncell_m = 250\n"]).unwrap();
        assert_eq!(o.cell_m, 250.0);
        assert!(Settings::from_tables(&["[modflow]\ncell_m = 1\n"]).is_err());
    }

    #[test]
    fn hydraulic_geometry_grows_with_discharge() {
        let s = Settings::from_tables(&[COMMON_DEFAULTS]).unwrap();
        assert!(s.depth_m(100.0) > s.depth_m(10.0));
        assert!(s.width_m(100.0) > s.width_m(10.0));
    }
}
