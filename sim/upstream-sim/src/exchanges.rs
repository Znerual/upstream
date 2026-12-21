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
}

impl Default for ExchangeParams {
    fn default() -> Self {
        Self {
            glacier_runoff_aquifer_share: 0.0,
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
        };
        if !(0.0..=1.0).contains(&p.glacier_runoff_aquifer_share) {
            return Err("exchanges.glacier_runoff_aquifer_share must lie in 0..1".into());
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
    }
}
