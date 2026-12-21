//! Exchanges between surface stores and groundwater (`docs/modules/groundwater.md`).
//!
//! The model's groundwater exchanges are configured in `regions/common/groundwater.toml`
//! (`[exchanges]`): the share of glacier runoff that recharges the aquifer cell of its unit
//! instead of entering the reach directly. The remainder enters the reach as before. The water
//! is transferred inside the day's balance, so the basin water balance closes unchanged.
//!
//! Glacier runoff (rain through the pack, snow melt, ice melt) skips the soil and the karst
//! stores; the share `g` goes to the unit's aquifer cell (or the lower zone without an aquifer)
//! as recharge, the share `1 - g` to the reach. `g = 0` is the model without the exchange.

/// Exchange parameters (`[exchanges]` of `regions/common/groundwater.toml`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ExchangeParams {
    /// Share of glacier runoff that recharges the aquifer cell of its unit, 0..1.
    pub glacier_runoff_aquifer_share: f64,
    /// Share of karst spring discharge that recharges the aquifer cell of its unit, 0..1.
    pub karst_spring_aquifer_share: f64,
    /// Hydraulic conductivity of the wetland bottom, m/s (0: wetland-groundwater exchange off).
    pub wetland_bottom_conductivity_ms: f64,
    /// Thickness of the wetland bottom layer, m (> 0).
    pub wetland_bottom_thickness_m: f64,
}

impl Default for ExchangeParams {
    fn default() -> Self {
        Self {
            glacier_runoff_aquifer_share: 0.0,
            karst_spring_aquifer_share: 0.0,
            wetland_bottom_conductivity_ms: 0.0,
            wetland_bottom_thickness_m: 1.0,
        }
    }
}

impl ExchangeParams {
    /// Reads `[exchanges] glacier_runoff_aquifer_share` of a groundwater table; missing keys
    /// keep their defaults.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let value: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| format!("groundwater table: {e}"))?;
        let d = Self::default();
        let t = value.get("exchanges");
        let num = |k: &str, default: f64| -> Result<f64, String> {
            match t.and_then(|t| t.get(k)) {
                None => Ok(default),
                Some(v) => v
                    .as_float()
                    .or_else(|| v.as_integer().map(|i| i as f64))
                    .ok_or(format!("exchanges.{k} is not a number")),
            }
        };
        let p = Self {
            glacier_runoff_aquifer_share: num(
                "glacier_runoff_aquifer_share",
                d.glacier_runoff_aquifer_share,
            )?,
            karst_spring_aquifer_share: num(
                "karst_spring_aquifer_share",
                d.karst_spring_aquifer_share,
            )?,
            wetland_bottom_conductivity_ms: num(
                "wetland_bottom_conductivity_ms",
                d.wetland_bottom_conductivity_ms,
            )?,
            wetland_bottom_thickness_m: num(
                "wetland_bottom_thickness_m",
                d.wetland_bottom_thickness_m,
            )?,
        };
        if !(0.0..=1.0).contains(&p.glacier_runoff_aquifer_share) {
            return Err("exchanges.glacier_runoff_aquifer_share must lie in 0..1".into());
        }
        if !(0.0..=1.0).contains(&p.karst_spring_aquifer_share) {
            return Err("exchanges.karst_spring_aquifer_share must lie in 0..1".into());
        }
        if p.wetland_bottom_conductivity_ms < 0.0 || p.wetland_bottom_thickness_m <= 0.0 {
            return Err("exchanges: wetland conductivity must be >= 0 and thickness > 0".into());
        }
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exchange_table_reads_the_share_and_rejects_out_of_range() {
        let p =
            ExchangeParams::from_toml("[exchanges]\nglacier_runoff_aquifer_share = 0.2\n").unwrap();
        assert!((p.glacier_runoff_aquifer_share - 0.2).abs() < 1e-12);
        assert_eq!(
            ExchangeParams::from_toml("")
                .unwrap()
                .glacier_runoff_aquifer_share,
            0.0
        );
        assert!(
            ExchangeParams::from_toml("[exchanges]\nglacier_runoff_aquifer_share = 1.5\n").is_err()
        );
        let k =
            ExchangeParams::from_toml("[exchanges]\nkarst_spring_aquifer_share = 0.3\n").unwrap();
        assert!((k.karst_spring_aquifer_share - 0.3).abs() < 1e-12);
        let w = ExchangeParams::from_toml(
            "[exchanges]\nwetland_bottom_conductivity_ms = 1e-5\nwetland_bottom_thickness_m = 2\n",
        )
        .unwrap();
        assert!((w.wetland_bottom_conductivity_ms - 1e-5).abs() < 1e-15);
        assert!((w.wetland_bottom_thickness_m - 2.0).abs() < 1e-12);
    }
}
