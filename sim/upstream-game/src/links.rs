//! Links of the society layer to the physical simulation (`docs/modules/society.md`, "Links to the
//! simulation"): the household water demand answers the season's air temperature and the shortages
//! of the seasons before, and flood damage and chronic shortages lower the potential output for
//! some years. The electricity demand answers the degree days in `energy.rs`, the domestic food
//! price the national yield anomaly in `food.rs`. Every link has its section in
//! `regions/common/rules.toml` (or `energy.toml`, `food.toml`); without the section it is off.
//!
//! Units: temperatures degrees C, anomalies K, shares 0 to 1, money million EUR at 2020 prices,
//! time in seasons (4 a year) unless a name says years.
//!
//! # Heat (`[water_weather]`)
//!
//! The household demand of a season is multiplied by `1 + b_s (T - T_n,s)`, clamped to
//! `1 +- max_change`, with `T` the household-weighted mean air temperature of the season's days,
//! `T_n,s` the mean of the same season over the normal period of the record and `b_s` the
//! response per kelvin of season `s` (winter, spring, summer, autumn). The adapter applies it when the
//! weather of the season is known, before the days are simulated ([`heat_factor`]).
//!
//! # Use restrictions (`[water_restrictions]`)
//!
//! After a season in which the share `x` of the household demand went unserved because the water
//! was not there (dry sources, the low-flow rule, a source shared out; not missing capacity,
//! `mandatory::is_drought`), the utilities restrict outdoor use: the saving of the next season is
//! at least `S = cut * min(1, x / full_shortage)`. Of the saving, `persistent_share` stays as
//! habit and replaced appliances and fades with `persistent_years`, the rest comes back within
//! `rebound_years` (both as the time to 95 %). The household demand multiplier of the next season
//! is the price and building-code multiplier times `1 - S_temporary - S_persistent`
//! ([`step_restrictions`], [`conservation`]).
//!
//! # Lasting losses of output (`[capital_loss]`)
//!
//! Flood damage destroys capital; the uninsured part (`uninsured_share`) is rebuilt over
//! `reconstruction_years` (time to repair 95 %, exponential), and until then it produces nothing:
//! the potential output is lower by `L / K_Y` with `L` the capital still missing and `K_Y` the
//! capital-output ratio (the lost capital has the average productivity of capital, Hallegatte and
//! Vogt-Schilb 2019). While the historic GDP series observes the year the floods are already in it
//! and add nothing (as for world events, `world_events::output_loss`). A shortage output gap above
//! `shortage_threshold` leaves `shortage_scar_share` of its excess per season as a loss of
//! potential output that fades over `shortage_recovery_years` (time to 95 %). It also starts only
//! after the observed years: the series holds the real losses, and the shortages the game
//! simulates in the record (also without a player, from the model's own stress) would otherwise
//! lower the replayed GDP of every record year; the season's output gap of a shortage still acts
//! there ([`step_capital`], [`potential_factor`]).

use serde::Deserialize;

use crate::data::{Config, Status};
use crate::state::{CountryState, SEASONS_PER_YEAR};
use crate::summary::SeasonSummary;
use upstream_sim::water_use::allocate::Sector;

/// Natural log of 20: an exponential decay reaches 5 % after `ln 20` e-folding times.
const LN_20: f64 = 2.995_732_273_553_991;

/// Years per season.
const DT_YEARS: f64 = 1.0 / SEASONS_PER_YEAR as f64;

/// `[water_weather]` of `rules.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterWeatherRules {
    /// Change of the household demand per kelvin of the season's mean air temperature above its
    /// normal, share per K, by season (winter, spring, summer, autumn).
    pub per_k: [f64; 4],
    /// Largest change either way, share.
    pub max_change: f64,
    /// Years of the normal period (inclusive); the record's part of it is used.
    pub normal_first_year: i32,
    pub normal_last_year: i32,
    pub status: Status,
    pub source: String,
}

/// `[water_restrictions]` of `rules.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterRestrictionRules {
    /// Cut of the household demand under full restrictions, share.
    pub cut: f64,
    /// Unserved share of the household demand (water not there) that brings full restrictions.
    pub full_shortage: f64,
    /// Share of the saving that persists after the restrictions end.
    pub persistent_share: f64,
    /// Time in which the rest comes back (95 %), years.
    pub rebound_years: f64,
    /// Time in which the persistent part fades (95 %), years.
    pub persistent_years: f64,
    pub status: Status,
    pub source: String,
}

/// `[capital_loss]` of `rules.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalLossRules {
    /// Share of the direct flood damage that no insurance pays.
    pub uninsured_share: f64,
    /// Net capital stock over GDP, years.
    pub capital_output_ratio: f64,
    /// Time to rebuild 95 % of the destroyed capital, years.
    pub reconstruction_years: f64,
    /// Share of the shortage output gap above the threshold that becomes lost potential output,
    /// per season.
    pub shortage_scar_share: f64,
    /// Shortage output gap below which nothing lasts, share of GDP.
    pub shortage_threshold: f64,
    /// Time in which the lost potential comes back (95 %), years.
    pub shortage_recovery_years: f64,
    pub status: Status,
    pub source: String,
}

/// What the links carry from season to season (`CountryState::links`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LinksState {
    /// Saving of the household demand by use restrictions that comes back, share.
    pub saving_temporary: f64,
    /// Saving that stays as habit and appliances, share.
    pub saving_persistent: f64,
    /// Uninsured capital destroyed by floods and not yet rebuilt, million EUR.
    pub lost_capital_meur: f64,
    /// Potential output lost to chronic shortages, share.
    pub shortage_scar: f64,
    /// Factor on the potential output of the last season (1 = none lost).
    pub potential_factor: f64,
}

impl Default for LinksState {
    fn default() -> Self {
        Self {
            saving_temporary: 0.0,
            saving_persistent: 0.0,
            lost_capital_meur: 0.0,
            shortage_scar: 0.0,
            potential_factor: 1.0,
        }
    }
}

/// Factor of an exponential decay over one season that leaves 5 % after `years`.
fn season_decay(years: f64) -> f64 {
    if years > 0.0 {
        (-DT_YEARS * LN_20 / years).exp()
    } else {
        0.0
    }
}

/// Factor on the household demand of a season whose household-weighted mean air temperature is
/// `anomaly_k` above its normal; `season_in_year` 0 winter to 3 autumn. 1 without the rules.
pub fn heat_factor(cfg: &Config, season_in_year: usize, anomaly_k: f64) -> f64 {
    cfg.rules
        .water_weather
        .as_ref()
        .map_or(1.0, |r| heat_factor_with(r, season_in_year, anomaly_k))
}

/// [`heat_factor`] with the rules at hand.
pub fn heat_factor_with(r: &WaterWeatherRules, season_in_year: usize, anomaly_k: f64) -> f64 {
    let b = r.per_k[season_in_year.min(3)];
    let m = r.max_change.max(0.0);
    1.0 + (b * anomaly_k).clamp(-m, m)
}

/// Unserved share of the player's household demand of the season because the water was not there
/// (`mandatory::is_drought`), 0 to 1.
pub fn drought_household_share(s: &SeasonSummary) -> f64 {
    let requested = s.requested_m3[Sector::Household as usize];
    if requested <= 0.0 {
        return 0.0;
    }
    let lost: f64 = s
        .reasons
        .iter()
        .filter(|r| r.sector == Sector::Household && crate::mandatory::is_drought(r.kind))
        .map(|r| r.shortage_m3.max(0.0))
        .sum();
    (lost / requested).clamp(0.0, 1.0)
}

/// Advances the savings of the use restrictions by the season `s` just played. Returns the
/// saving of the next season when the season brought new or tighter restrictions.
pub fn step_restrictions(cfg: &Config, st: &mut CountryState, s: &SeasonSummary) -> Option<f64> {
    let Some(r) = &cfg.rules.water_restrictions else {
        return None;
    };
    let l = &mut st.links;
    l.saving_temporary *= season_decay(r.rebound_years);
    l.saving_persistent *= season_decay(r.persistent_years);
    let x = drought_household_share(s);
    let full = if r.full_shortage > 0.0 {
        (x / r.full_shortage).min(1.0)
    } else {
        0.0
    };
    let target = r.cut.clamp(0.0, 1.0) * full;
    if target > l.saving_temporary + l.saving_persistent {
        let p = r.persistent_share.clamp(0.0, 1.0);
        l.saving_persistent = l.saving_persistent.max(p * target);
        l.saving_temporary = target - l.saving_persistent;
        return Some(target);
    }
    None
}

/// Saving of the household demand by restrictions now in force and their after-effect, share.
pub fn conservation(st: &CountryState) -> f64 {
    (st.links.saving_temporary + st.links.saving_persistent).clamp(0.0, 0.9)
}

/// The demand multipliers by sector with the saving of the restrictions on the household demand.
pub fn with_conservation(
    mult: crate::data::PerSector,
    st: &CountryState,
) -> crate::data::PerSector {
    let mut out = mult;
    out[Sector::Household as usize] *= 1.0 - conservation(st);
    out
}

/// Advances the capital lost to floods and the output lost to chronic shortages by one season:
/// `flood_damage_meur` is the season's direct flood damage, `shortage_gap` the output gap of its
/// shortages (`economy::output_gap`). Returns the capital the season's floods destroyed, million
/// EUR (uninsured, outside the observed years).
pub fn step_capital(
    cfg: &Config,
    st: &mut CountryState,
    flood_damage_meur: f64,
    shortage_gap: f64,
) -> f64 {
    let Some(r) = &cfg.rules.capital_loss else {
        return 0.0;
    };
    let observed = cfg.gdp.as_ref().is_some_and(|g| g.is_observed(st.year()));
    let l = &mut st.links;
    l.lost_capital_meur *= season_decay(r.reconstruction_years);
    let added = if observed {
        0.0
    } else {
        r.uninsured_share.clamp(0.0, 1.0) * flood_damage_meur.max(0.0)
    };
    l.lost_capital_meur += added;
    l.shortage_scar *= season_decay(r.shortage_recovery_years);
    if !observed {
        l.shortage_scar +=
            r.shortage_scar_share.max(0.0) * (shortage_gap - r.shortage_threshold).max(0.0);
    }
    added
}

/// Share of the potential output `base_meur_year` that the capital `meur` produces (the output
/// lost while it is missing), 0 without the rules.
pub fn output_share_of_capital(cfg: &Config, meur: f64, base_meur_year: f64) -> f64 {
    match &cfg.rules.capital_loss {
        Some(r) if r.capital_output_ratio > 0.0 && base_meur_year > 0.0 => {
            meur / r.capital_output_ratio / base_meur_year
        }
        _ => 0.0,
    }
}

/// Factor on the potential output `base_meur_year` from the capital still missing and the scar of
/// the shortages, 0.5 to 1 (1 without the rules).
pub fn potential_factor(cfg: &Config, st: &CountryState, base_meur_year: f64) -> f64 {
    let Some(r) = &cfg.rules.capital_loss else {
        return 1.0;
    };
    let capital = if r.capital_output_ratio > 0.0 && base_meur_year > 0.0 {
        st.links.lost_capital_meur / r.capital_output_ratio / base_meur_year
    } else {
        0.0
    };
    (1.0 - capital - st.links.shortage_scar).clamp(0.5, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;
    use crate::summary::{ReasonKind, ReasonVolume};

    fn dry(share: f64) -> SeasonSummary {
        let mut s = SeasonSummary::calm(7e6);
        let h = Sector::Household as usize;
        let lost = share * s.requested_m3[h];
        s.delivered_m3[h] -= lost;
        s.reasons.push(ReasonVolume {
            sector: Sector::Household,
            kind: ReasonKind::SourceDry,
            shortage_m3: lost,
        });
        s
    }

    /// A hot summer raises the household demand by the response per kelvin, a cool one lowers it,
    /// winter does not answer, and the change is capped.
    #[test]
    fn heat_raises_the_household_demand_in_summer() {
        let cfg = test_config();
        let r = cfg.rules.water_weather.as_ref().expect("rules");
        let hot = heat_factor(&cfg, 2, 2.0);
        assert!((hot - (1.0 + 2.0 * r.per_k[2])).abs() < 1e-12);
        assert!(hot > 1.0 && hot < 1.1, "{hot}");
        assert!(heat_factor(&cfg, 2, -2.0) < 1.0);
        assert_eq!(heat_factor(&cfg, 0, 3.0), 1.0 + 3.0 * r.per_k[0]);
        assert!((heat_factor(&cfg, 2, 40.0) - (1.0 + r.max_change)).abs() < 1e-12);
        assert_eq!(heat_factor(&cfg, 2, 0.0), 1.0);
        let mut off = cfg.clone();
        off.rules.water_weather = None;
        assert_eq!(heat_factor(&off, 2, 2.0), 1.0);
    }

    /// A drought season brings restrictions that cut the household demand by `cut` at full
    /// shortage; afterwards the temporary part comes back within the rebound time and the
    /// persistent part stays longer, so that some saving is left years later.
    #[test]
    fn restrictions_cut_demand_and_part_of_the_saving_persists() {
        let cfg = test_config();
        let r = cfg.rules.water_restrictions.clone().expect("rules");
        let mut st = CountryState::new(&cfg, 1);
        step_restrictions(&cfg, &mut st, &SeasonSummary::calm(7e6));
        assert_eq!(conservation(&st), 0.0);
        step_restrictions(&cfg, &mut st, &dry(r.full_shortage));
        assert!((conservation(&st) - r.cut).abs() < 1e-12);
        assert!((st.links.saving_persistent - r.persistent_share * r.cut).abs() < 1e-12);
        let m = with_conservation([1.0; 5], &st);
        assert!((m[Sector::Household as usize] - (1.0 - r.cut)).abs() < 1e-12);
        assert_eq!(m[Sector::Industry as usize], 1.0);
        // Half the full shortage: half the cut, never less than what is already saved.
        let mut half = CountryState::new(&cfg, 1);
        step_restrictions(&cfg, &mut half, &dry(0.5 * r.full_shortage));
        assert!((conservation(&half) - 0.5 * r.cut).abs() < 1e-12);
        // After the rebound time the temporary part is down to 5 %, the persistent part is still
        // most of its value.
        let seasons = (r.rebound_years * 4.0).round() as usize;
        for _ in 0..seasons {
            step_restrictions(&cfg, &mut st, &SeasonSummary::calm(7e6));
        }
        let temp0 = (1.0 - r.persistent_share) * r.cut;
        assert!((st.links.saving_temporary / temp0 - 0.05).abs() < 0.01);
        assert!(st.links.saving_persistent > 0.7 * r.persistent_share * r.cut);
        // A long time later the saving is gone.
        for _ in 0..(r.persistent_years * 4.0) as usize {
            step_restrictions(&cfg, &mut st, &SeasonSummary::calm(7e6));
        }
        assert!(conservation(&st) < 0.05 * r.cut);
        // A shortage of capacity (no water missing at the source) brings no restrictions.
        let mut cap = SeasonSummary::calm(7e6);
        cap.delivered_m3[Sector::Household as usize] *= 0.5;
        cap.reasons.push(ReasonVolume {
            sector: Sector::Household,
            kind: ReasonKind::LinkCapacity,
            shortage_m3: 0.5e8,
        });
        assert_eq!(drought_household_share(&cap), 0.0);
    }

    /// Uninsured flood damage after the observed years lowers the potential output by the lost
    /// capital over the capital-output ratio and comes back with reconstruction; inside the
    /// observed years it adds nothing (the series holds the floods of the record).
    #[test]
    fn flood_damage_lowers_potential_until_rebuilt() {
        let cfg = test_config();
        let r = cfg.rules.capital_loss.clone().expect("rules");
        let g = cfg.gdp.as_ref().expect("series");
        let mut st = CountryState::new(&cfg, 1);
        step_capital(&cfg, &mut st, 10_000.0, 0.0);
        assert!(g.is_observed(st.year()));
        assert_eq!(st.links.lost_capital_meur, 0.0);
        // A year after the observed series.
        let year = (g.first_year()..=g.last_year())
            .find(|y| !g.is_observed(*y))
            .expect("projection years");
        st.season = ((year - st.start_year) as u32) * SEASONS_PER_YEAR;
        step_capital(&cfg, &mut st, 10_000.0, 0.0);
        assert!((st.links.lost_capital_meur - r.uninsured_share * 10_000.0).abs() < 1e-9);
        let base = 500_000.0;
        let f = potential_factor(&cfg, &st, base);
        let want = 1.0 - r.uninsured_share * 10_000.0 / r.capital_output_ratio / base;
        assert!((f - want).abs() < 1e-12, "{f} vs {want}");
        // Repeated floods add up; after the reconstruction time 5 % of one is left.
        let one = st.links.lost_capital_meur;
        step_capital(&cfg, &mut st, 10_000.0, 0.0);
        assert!(st.links.lost_capital_meur > 1.5 * one);
        let mut calm = st.clone();
        calm.links.lost_capital_meur = one;
        for _ in 0..(r.reconstruction_years * 4.0).round() as usize {
            step_capital(&cfg, &mut calm, 0.0, 0.0);
        }
        assert!((calm.links.lost_capital_meur / one - 0.05).abs() < 0.01);
    }

    /// A shortage gap above the threshold leaves a scar on the potential output that fades; a
    /// small gap or a year the GDP series observes leaves none.
    #[test]
    fn chronic_shortage_scars_potential_output() {
        let cfg = test_config();
        let r = cfg.rules.capital_loss.clone().expect("rules");
        let g = cfg.gdp.as_ref().expect("series");
        let mut st = CountryState::new(&cfg, 1);
        // While the series observes the year it holds the real losses: no scar.
        assert!(g.is_observed(st.year()));
        step_capital(&cfg, &mut st, 0.0, 0.5);
        assert_eq!(st.links.shortage_scar, 0.0);
        let year = (g.first_year()..=g.last_year())
            .find(|y| !g.is_observed(*y))
            .expect("projection years");
        st.season = ((year - st.start_year) as u32) * SEASONS_PER_YEAR;
        step_capital(&cfg, &mut st, 0.0, 0.5 * r.shortage_threshold);
        assert_eq!(st.links.shortage_scar, 0.0);
        for _ in 0..8 {
            step_capital(&cfg, &mut st, 0.0, r.shortage_threshold + 0.02);
        }
        let scar = st.links.shortage_scar;
        assert!(scar > 0.0 && scar < 0.02, "{scar}");
        assert!((potential_factor(&cfg, &st, 400_000.0) - (1.0 - scar)).abs() < 1e-12);
        for _ in 0..(r.shortage_recovery_years * 4.0).round() as usize {
            step_capital(&cfg, &mut st, 0.0, 0.0);
        }
        assert!((st.links.shortage_scar / scar - 0.05).abs() < 0.01);
        let mut off = cfg.clone();
        off.rules.capital_loss = None;
        let mut st = CountryState::new(&off, 1);
        step_capital(&off, &mut st, 1e6, 0.5);
        assert_eq!(potential_factor(&off, &st, 400_000.0), 1.0);
    }
}
