//! Zoning laws (Flaechenwidmung and the related federal and Land rules, `docs/modules/zoning.md`):
//! what the laws in force give the game adapter, which applies them to the people and assets in
//! the flood zones, the nitrogen surplus of the land around the public intakes and the land take
//! (`sim/upstream-godot/src/actions/zoning.rs`).
//!
//! - flood_zone_ban: the level is the return period `T` of the zone in years (0 = no ban); the
//!   share of the new building that stays out of the zone is the compliance of the law.
//! - groundwater_protection: the effective strictness `q` (0 to 1); the adapter cuts the nitrogen
//!   surplus of the protected farmland by `effect_scale q`.
//! - settlement_boundaries: the effective strictness `q`; the share `q` of the new building land
//!   follows the strict rule of `land_take.rs` (settlement, no flood or protection zones).
//! - land_take_cap: the effective strictness `q`; the land take is capped at `effect_scale (1 -
//!   q)` ha a day (UBA definition) and floodplain works cost `1 - retention.cost_cut q` of their
//!   price (retention areas kept free of building).

use crate::data::{Config, PolicyKind};
use crate::policy::{compliance, effective_by_kind};
use crate::state::CountryState;

/// The zoning laws in force for the next season.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ZoningInputs {
    /// Return period of the flood zone kept free of new building, years (0: no ban).
    pub flood_ban_years: f64,
    /// Share of the new building of that zone that the ban keeps out (its compliance), 0 to 1.
    pub flood_ban_share: f64,
    /// Effective strictness of the groundwater protection zones, 0 to 1.
    pub protection_level: f64,
    /// Cut of the nitrogen surplus on protected farmland at full strictness (`effect_scale`).
    pub protection_cut: f64,
    /// Effective strictness of the settlement boundaries, 0 to 1.
    #[serde(default)]
    pub settlement_level: f64,
    /// Cap on the land take, ha a day (UBA definition); 0 without a cap.
    #[serde(default)]
    pub land_take_cap_ha_day: f64,
    /// Effective strictness of the land-take cap, 0 to 1 (the retention areas).
    #[serde(default)]
    pub retention_level: f64,
}

/// Parameters of the zoning laws (`regions/common/zoning.toml`, optionally completed by the
/// region's `zoning.toml`).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoningConfig {
    pub flood_ban: FloodBanRules,
    pub protection: ProtectionRules,
    pub land_take: LandTakeRules,
    pub retention: RetentionRules,
}

/// The land take after the record and its allocation (`land_take.rs`).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandTakeRules {
    /// Whether the built-up area grows after the last year of the land-cover record (with the
    /// households); without it the land cover stays at the record's last year.
    pub after_record: bool,
    /// New built-up area (CORINE definition) per new household, m2.
    pub built_per_household_m2: f64,
    /// CORINE built-up growth per hectare of land take of the UBA definition (the cap is set in
    /// the UBA definition), 0 to 1.
    pub corine_per_uba: f64,
    /// Mean household size by year, `[year, people]`, linear in between and held outside.
    pub household_size: Vec<[f64; 2]>,
    /// Allocation rule (`land_take::FEATURE_NAMES`), fitted on the record.
    pub rule: [f64; crate::land_take::FEATURES],
    /// Weight on the existing settlement added by the settlement boundaries.
    pub settlement_weight: f64,
    pub status: crate::data::Status,
    pub source: String,
}

impl LandTakeRules {
    /// Household sizes as `(year, people)` points.
    pub fn sizes(&self) -> Vec<(f64, f64)> {
        self.household_size.iter().map(|p| (p[0], p[1])).collect()
    }
}

/// Retention areas kept free of building under the land-take cap.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetentionRules {
    /// Share of the price of floodplain reconnection and polders saved when the retention areas
    /// are kept free (land purchase and compensation for building land), at full strictness.
    pub cost_cut: f64,
    pub status: crate::data::Status,
    pub source: String,
}

/// Where the growth goes that a building ban keeps out of a flood zone.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FloodBanRules {
    /// Share of a unit's people in the banned zone up to which the unit has room for all of the
    /// growth kept out; above it the share `(s - room) / (1 - room)` of that growth moves to the
    /// neighbouring units, 0 to 1.
    pub room_share: f64,
    pub status: crate::data::Status,
    pub source: String,
}

/// The protection zones around the public wells and springs.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProtectionRules {
    /// Groundwater recharge as a share of the precipitation surplus (runoff with the groundwater
    /// drain) of a unit, 0 to 1: the recharge area of an intake is its abstraction over the
    /// recharge.
    pub recharge_share: f64,
    /// Lowest recharge used for the recharge area, mm per year (dry units).
    pub min_recharge_mm: f64,
    /// Seasons over which the abstraction of the intakes is averaged (exponential mean).
    pub abstraction_seasons: f64,
    pub status: crate::data::Status,
    pub source: String,
}

impl ZoningConfig {
    /// Parses the common table; an empty text gives `None` (the zoning laws act with no effect).
    pub fn parse(common: &str) -> Result<Option<Self>, String> {
        if common.trim().is_empty() {
            return Ok(None);
        }
        let c: ZoningConfig = toml::from_str(common).map_err(|e| format!("zoning.toml: {e}"))?;
        let mut errs = Vec::new();
        if !(0.0..1.0).contains(&c.flood_ban.room_share) {
            errs.push("flood_ban.room_share must lie in [0, 1)".to_string());
        }
        if !(c.protection.recharge_share > 0.0 && c.protection.recharge_share <= 1.0) {
            errs.push("protection.recharge_share must lie in (0, 1]".to_string());
        }
        let lt = &c.land_take;
        if !(lt.corine_per_uba > 0.0 && lt.corine_per_uba <= 1.0) {
            errs.push("land_take.corine_per_uba must lie in (0, 1]".to_string());
        }
        if lt.built_per_household_m2 < 0.0 {
            errs.push("land_take.built_per_household_m2 must not be negative".to_string());
        }
        if lt.household_size.is_empty()
            || lt.household_size.iter().any(|p| p[1] <= 0.0)
            || lt.household_size.windows(2).any(|w| w[1][0] <= w[0][0])
        {
            errs.push("land_take.household_size needs rising years and sizes above 0".to_string());
        }
        if !(0.0..1.0).contains(&c.retention.cost_cut) {
            errs.push("retention.cost_cut must lie in [0, 1)".to_string());
        }
        for (n, s) in [
            ("flood_ban", &c.flood_ban.source),
            ("protection", &c.protection.source),
            ("land_take", &c.land_take.source),
            ("retention", &c.retention.source),
        ] {
            if s.trim().is_empty() {
                errs.push(format!("zoning.toml {n}: empty source"));
            }
        }
        if errs.is_empty() {
            Ok(Some(c))
        } else {
            Err(errs.join("; "))
        }
    }
}

/// The legal level and the compliance of the law of `kind` (`None` when it is not in force).
fn level_and_compliance(cfg: &Config, st: &CountryState, kind: PolicyKind) -> Option<(f64, f64)> {
    let def = cfg.policies.iter().find(|d| d.kind == kind)?;
    let ps = st.policy(&def.id)?;
    if (ps.level - def.default).abs() < 1e-12 {
        return None;
    }
    Some((
        ps.level,
        compliance(def, ps.enforcement, cfg.country.country.corruption),
    ))
}

/// The zoning laws in force (explicit mapping, see the module docs).
pub fn inputs(cfg: &Config, st: &CountryState) -> ZoningInputs {
    let (years, share) =
        level_and_compliance(cfg, st, PolicyKind::FloodZoneBan).unwrap_or((0.0, 0.0));
    let protection_cut = cfg
        .policies
        .iter()
        .find(|d| d.kind == PolicyKind::GroundwaterProtection)
        .map_or(0.0, |d| d.effect_scale);
    let cap = effective_by_kind(cfg, st, PolicyKind::LandTakeCap).clamp(0.0, 1.0);
    let cap_scale = cfg
        .policies
        .iter()
        .find(|d| d.kind == PolicyKind::LandTakeCap)
        .map_or(0.0, |d| d.effect_scale);
    ZoningInputs {
        flood_ban_years: years.max(0.0),
        flood_ban_share: share.clamp(0.0, 1.0),
        protection_level: effective_by_kind(cfg, st, PolicyKind::GroundwaterProtection)
            .clamp(0.0, 1.0),
        protection_cut,
        settlement_level: effective_by_kind(cfg, st, PolicyKind::SettlementBoundaries)
            .clamp(0.0, 1.0),
        land_take_cap_ha_day: if cap > 0.0 {
            cap_scale * (1.0 - cap)
        } else {
            0.0
        },
        retention_level: cap,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;
    use crate::policy::enact;

    #[test]
    fn no_zoning_law_gives_neutral_inputs() {
        let cfg = test_config();
        let s = CountryState::new(&cfg, 1);
        assert_eq!(inputs(&cfg, &s).flood_ban_years, 0.0);
        assert_eq!(inputs(&cfg, &s).protection_level, 0.0);
    }

    #[test]
    fn the_ban_names_its_zone_and_its_compliance_after_the_delay() {
        let cfg = test_config();
        let mut s = CountryState::new(&cfg, 1);
        s.political_capital = 100.0;
        enact(&cfg, &mut s, "flood_zone_ban", 100.0, None).unwrap();
        // Pending: nothing in force yet.
        assert_eq!(inputs(&cfg, &s).flood_ban_years, 0.0);
        for _ in 0..20 {
            crate::policy::advance_pending(&mut s);
        }
        let z = inputs(&cfg, &s);
        assert_eq!(z.flood_ban_years, 100.0);
        let def = cfg.policy("flood_zone_ban").unwrap();
        assert!(z.flood_ban_share >= def.compliance_floor - 1e-9 && z.flood_ban_share <= 1.0);
    }

    /// The cap of the law at the federal target (2.5 ha a day) is loosened by the compliance.
    #[test]
    fn the_cap_follows_the_strictness_and_the_compliance() {
        let cfg = test_config();
        let mut s = CountryState::new(&cfg, 1);
        assert_eq!(inputs(&cfg, &s).land_take_cap_ha_day, 0.0);
        s.political_capital = 100.0;
        let def = cfg.policy("land_take_cap").unwrap();
        let q = 1.0 - 2.5 / def.effect_scale;
        enact(&cfg, &mut s, "land_take_cap", q, None).unwrap();
        for _ in 0..20 {
            crate::policy::advance_pending(&mut s);
        }
        let z = inputs(&cfg, &s);
        assert!(z.land_take_cap_ha_day >= 2.5 - 1e-9, "{z:?}");
        assert!(z.land_take_cap_ha_day < def.effect_scale, "{z:?}");
        assert!(z.retention_level > 0.0 && z.retention_level <= q);
        // The level text names the cap of the law.
        let text = crate::policy_text::level_value(
            def,
            q,
            &crate::policy_text::TextContext {
                tariff_ref_eur_m3: 1.0,
                gdp_meur_year: 1.0,
            },
        );
        assert_eq!(text, "2.5 ha");
    }
}
