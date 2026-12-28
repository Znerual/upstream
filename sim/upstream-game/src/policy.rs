//! Policies and laws: enactment with political capital, delay and repeal; enforcement and
//! compliance; group stances; and the explicit mapping from the laws in force to the inputs of
//! the simulation ([`SimInputs`]).
//!
//! Level semantics. Numeric policies have a level between `min` and `max`; `default` means "not
//! in force". Allocation has a choice. A law in force is applied at its *effective level*
//! `default + compliance * (level - default)` with
//! `compliance = (1 - corruption) * (floor + (1 - floor) * enforcement)`. Allocation is applied
//! when compliance is at least 0.5 and otherwise falls back to the default rule.
//!
//! Mappings (each is a tested function):
//! - allocation choice to `upstream_sim::water_use::allocate::Law::model` ([`law_from_state`]);
//! - env_flow level to `EnvFlow::FractionOfMean` (Tennant 1976 fractions);
//! - pumping_quota strictness `q` to `Law::enforce_permits` and permit scale `1 - effect_scale q`;
//! - tariff price ratio `r` to demand multiplier `r^e` per sector ([`demand_multiplier`],
//!   constant elasticity `e` from the elasticity rules), with the building code cutting
//!   household demand by `effect_scale * q`;
//! - fertiliser_limit and road_salt_limit strictness `q` to load multipliers `1 - effect_scale q`;
//! - residual_flow and peaking_limit effective levels to `SimInputs::residual_flow_level` and
//!   `peaking_limit_level` (the game maps them to the plants' operation, `hydro.rs`); the
//!   carbon price and the renewables programme act through the energy mix (`energy.rs`), which
//!   gives `SimInputs::energy_emissions`.

use crate::data::{Config, PerSector, PolicyDef, PolicyKind, Stance};
use crate::economy2::passengers::tickets;
use crate::groups::{StanceTerm, delay_multiplier};
use crate::projects::CapacityTotals;
use crate::state::{CountryState, Pending, PolicyState};
use upstream_sim::water_use::allocate::{EnvFlow, Law, Model, Sector};

/// Normalised position of `level` for stance weights: -1 at `min`, 0 at `default`, +1 at `max`.
pub fn norm(def: &PolicyDef, level: f64) -> f64 {
    if level >= def.default {
        if def.max > def.default {
            (level - def.default) / (def.max - def.default)
        } else {
            0.0
        }
    } else if def.default > def.min {
        (level - def.default) / (def.default - def.min)
    } else {
        0.0
    }
}

fn stance_list<'a>(sup: &'a [Stance], opp: &'a [Stance]) -> impl Iterator<Item = (&'a str, f64)> {
    sup.iter()
        .map(|s| (s.group.as_str(), s.weight))
        .chain(opp.iter().map(|s| (s.group.as_str(), -s.weight)))
}

/// Stance points of every group towards the law in force of policy `def` at (`level`, `choice`).
pub fn stance_points(def: &PolicyDef, level: f64, choice: Option<&str>) -> Vec<(String, f64)> {
    if def.kind == PolicyKind::Allocation {
        let Some(ch) = choice.and_then(|c| def.choices.iter().find(|x| x.id == c)) else {
            return Vec::new();
        };
        if Some(ch.id.as_str()) == def.default_choice.as_deref() {
            return Vec::new();
        }
        stance_list(&ch.supporters, &ch.opponents)
            .map(|(g, w)| (g.to_string(), w))
            .collect()
    } else {
        let n = norm(def, level);
        stance_list(&def.supporters, &def.opponents)
            .map(|(g, w)| (g.to_string(), w * n))
            .collect()
    }
}

/// All stance terms of the laws in force (for the approval update).
pub fn stances(cfg: &Config, st: &CountryState) -> Vec<StanceTerm> {
    let mut out = Vec::new();
    for ps in &st.policies {
        let Some(def) = cfg.policy(&ps.id).filter(|def| def.approval) else {
            continue;
        };
        for (g, pts) in stance_points(def, ps.level, ps.choice.as_deref()) {
            if pts != 0.0 {
                out.push((g, ps.id.clone(), pts));
            }
        }
    }
    out
}

/// Compliance with a law, 0 to 1.
pub fn compliance(def: &PolicyDef, enforcement: f64, corruption: f64) -> f64 {
    ((1.0 - corruption)
        * (def.compliance_floor + (1.0 - def.compliance_floor) * enforcement.clamp(0.0, 1.0)))
    .clamp(0.0, 1.0)
}

/// Effective level of a numeric law after compliance.
pub fn effective_level(def: &PolicyDef, ps: &PolicyState, corruption: f64) -> f64 {
    def.default + compliance(def, ps.enforcement, corruption) * (ps.level - def.default)
}

/// Effective level of the numeric policy of a given kind (the default when none is defined).
pub fn effective_by_kind(cfg: &Config, st: &CountryState, kind: PolicyKind) -> f64 {
    let corruption = cfg.country.country.corruption;
    cfg.policies
        .iter()
        .find(|d| d.kind == kind)
        .and_then(|d| {
            st.policy(&d.id)
                .map(|ps| effective_level(d, ps, corruption))
        })
        .unwrap_or(0.0)
}

/// Legal (not compliance-adjusted) level of the policy of a kind.
pub fn legal_by_kind(cfg: &Config, st: &CountryState, kind: PolicyKind) -> f64 {
    cfg.policies
        .iter()
        .find(|d| d.kind == kind)
        .and_then(|d| st.policy(&d.id).map(|ps| ps.level))
        .unwrap_or(0.0)
}

/// Political capital needed to enact `level`/`choice`: the base cost times an opposition
/// surcharge `1 + sum_g share_g * max(0, -stance_g) / scale * (1 + (100 - approval_g) / 100)`.
pub fn enact_capital_cost(
    cfg: &Config,
    st: &CountryState,
    def: &PolicyDef,
    level: f64,
    choice: Option<&str>,
) -> f64 {
    let scale = cfg.rules.capital.surcharge_scale;
    let mut s = 0.0;
    for (g, pts) in stance_points(def, level, choice) {
        if pts < 0.0
            && let Some(gs) = st.group(&g)
        {
            s += gs.share * (-pts) / scale * (1.0 + (100.0 - gs.approval) / 100.0);
        }
    }
    def.capital_cost
        * (1.0 + s)
        * crate::world_events::law_capital_factor(cfg, st, &def.id)
        * crate::politics::law_capital_factor(cfg, st, &def.id, level, choice)
}

/// Whether `level`/`choice` is a valid change of the law `ps`.
pub fn check_change(
    def: &PolicyDef,
    ps: &PolicyState,
    level: f64,
    choice: Option<&str>,
) -> Result<(), String> {
    let same = if def.kind == PolicyKind::Allocation {
        let c = choice.ok_or("allocation needs a choice")?;
        if !def.choices.iter().any(|x| x.id == c) {
            return Err(format!("unknown choice {c}"));
        }
        ps.choice.as_deref() == Some(c)
    } else {
        if !(def.min..=def.max).contains(&level) {
            return Err(format!("level {level} outside [{}, {}]", def.min, def.max));
        }
        (ps.level - level).abs() < 1e-12
    };
    if same && ps.pending.is_none() {
        return Err("no change".into());
    }
    Ok(())
}

/// Seasons until a law of `def` passed now enters into force (longer at low approval).
pub fn law_delay(cfg: &Config, st: &CountryState, def: &PolicyDef) -> u32 {
    (f64::from(def.delay_seasons) * delay_multiplier(cfg, st.mean_approval(cfg))).ceil() as u32
}

/// Outcome of a successful law change.
#[derive(Clone, Debug, PartialEq)]
pub struct Enacted {
    pub capital_spent: f64,
    pub money_meur: f64,
    pub delay_seasons: u32,
}

/// Enact a law (or amend one): costs capital and money, enters into force after the delay.
pub fn enact(
    cfg: &Config,
    st: &mut CountryState,
    id: &str,
    level: f64,
    choice: Option<&str>,
) -> Result<Enacted, String> {
    let def = cfg
        .policy(id)
        .ok_or_else(|| format!("unknown policy {id}"))?;
    let idx = st
        .policies
        .iter()
        .position(|p| p.id == id)
        .ok_or("no state for policy")?;
    check_change(def, &st.policies[idx], level, choice)?;
    if let Some(why) = tickets::refused(cfg, st, def) {
        return Err(why.into());
    }
    let (level, choice) = if def.kind == PolicyKind::Allocation {
        (0.0, choice.map(str::to_string))
    } else {
        (level, None)
    };
    let cost = enact_capital_cost(cfg, st, def, level, choice.as_deref());
    if st.political_capital < cost {
        return Err(format!(
            "not enough political capital ({:.1} needed, {:.1} available)",
            cost, st.political_capital
        ));
    }
    st.political_capital -= cost;
    let delay = law_delay(cfg, st, def);
    let ps = &mut st.policies[idx];
    if delay == 0 {
        ps.level = level;
        if choice.is_some() {
            ps.choice = choice;
        }
        ps.pending = None;
    } else {
        ps.pending = Some(Pending {
            level,
            choice,
            seasons_left: delay,
        });
    }
    Ok(Enacted {
        capital_spent: cost,
        money_meur: def.money_cost_meur,
        delay_seasons: delay,
    })
}

/// What a repeal did.
#[derive(Clone, Debug, PartialEq)]
pub enum Repealed {
    /// A pending change was cancelled (free).
    Cancelled,
    /// A law in force was repealed: capital spent and credibility lost.
    Law {
        capital_spent: f64,
        credibility_lost: f64,
    },
}

/// Repeal a law in force (immediate, with a credibility penalty) or cancel a pending change.
pub fn repeal(cfg: &Config, st: &mut CountryState, id: &str) -> Result<Repealed, String> {
    let def = cfg
        .policy(id)
        .ok_or_else(|| format!("unknown policy {id}"))?;
    let idx = st
        .policies
        .iter()
        .position(|p| p.id == id)
        .ok_or("no state for policy")?;
    let in_force = st.policies[idx].in_force(def);
    if !in_force {
        return if st.policies[idx].pending.take().is_some() {
            Ok(Repealed::Cancelled)
        } else {
            Err("policy is not in force".into())
        };
    }
    let c = &cfg.rules.capital;
    let cost = def.capital_cost
        * c.repeal_capital_factor
        * crate::politics::law_capital_factor(
            cfg,
            st,
            id,
            def.default,
            def.default_choice.as_deref(),
        );
    if st.political_capital < cost {
        return Err(format!(
            "not enough political capital for repeal ({cost:.1} needed)"
        ));
    }
    st.political_capital -= cost;
    let lost = c.repeal_credibility_penalty.min(st.credibility);
    st.credibility -= lost;
    let ps = &mut st.policies[idx];
    ps.level = def.default;
    ps.choice = def.default_choice.clone();
    ps.pending = None;
    Ok(Repealed::Law {
        capital_spent: cost,
        credibility_lost: lost,
    })
}

/// Set the enforcement effort of a policy (0 to 1).
pub fn set_enforcement(st: &mut CountryState, id: &str, level: f64) -> Result<(), String> {
    let ps = st
        .policies
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("unknown policy {id}"))?;
    ps.enforcement = level.clamp(0.0, 1.0);
    Ok(())
}

/// Count pending changes down; those reaching zero enter into force. Returns their ids.
pub fn advance_pending(st: &mut CountryState) -> Vec<String> {
    let mut done = Vec::new();
    for ps in &mut st.policies {
        if let Some(p) = &mut ps.pending {
            p.seasons_left = p.seasons_left.saturating_sub(1);
            if p.seasons_left == 0 {
                let p = ps.pending.take().expect("pending");
                ps.level = p.level;
                if p.choice.is_some() {
                    ps.choice = p.choice;
                }
                done.push(ps.id.clone());
            }
        }
    }
    done
}

/// Enforcement cost this season of all laws in force, million EUR. Scaled by the population
/// relative to the reference population and by the low-approval multiplier.
pub fn enforcement_cost_meur(cfg: &Config, st: &CountryState, approval_mult: f64) -> f64 {
    let scale = st.population / cfg.rules.budget.reference_population;
    st.policies
        .iter()
        .filter_map(|ps| {
            let def = cfg.policy(&ps.id)?;
            ps.in_force(def)
                .then_some(def.enforcement_cost_meur * ps.enforcement * scale * approval_mult)
        })
        .sum()
}

/// Constant-elasticity demand multiplier `ratio^elasticity` (ratio floored at 0.05).
pub fn demand_multiplier(price_ratio: f64, elasticity: f64) -> f64 {
    price_ratio.max(0.05).powf(elasticity)
}

/// Target demand multiplier per sector from the price ratio and the building code's effective
/// strictness.
pub fn target_demand_multiplier(
    cfg: &Config,
    price_ratio: f64,
    building_strictness: f64,
) -> PerSector {
    let e = cfg.elasticity();
    let code_cut = cfg
        .policies
        .iter()
        .find(|d| d.kind == PolicyKind::BuildingCode)
        .map_or(0.0, |d| d.effect_scale);
    let mut out = [1.0; 5];
    for (i, o) in out.iter_mut().enumerate() {
        *o = demand_multiplier(price_ratio, e[i]);
    }
    out[Sector::Household as usize] *= 1.0 - code_cut * building_strictness;
    out
}

/// The law of the simulation from the policies in force: model, permit enforcement, environmental flow.
pub fn law_from_state(cfg: &Config, st: &CountryState) -> Law {
    let corruption = cfg.country.country.corruption;
    let mut model = Model::Proportional;
    if let Some(def) = cfg
        .policies
        .iter()
        .find(|d| d.kind == PolicyKind::Allocation)
        && let Some(ps) = st.policy(&def.id)
        && compliance(def, ps.enforcement, corruption) >= 0.5
        && let Some(ch) = ps
            .choice
            .as_deref()
            .and_then(|c| def.choices.iter().find(|x| x.id == c))
    {
        model = match ch.model.as_str() {
            "priority" => Model::SectorPriority(
                ch.priority
                    .iter()
                    .filter_map(|s| crate::data::parse_sector(s))
                    .collect(),
            ),
            "seniority" => Model::Seniority,
            _ => Model::Proportional,
        };
    }
    let env = effective_by_kind(cfg, st, PolicyKind::EnvFlow);
    let quota = effective_by_kind(cfg, st, PolicyKind::PumpingQuota);
    Law {
        model,
        enforce_permits: quota > 1e-9,
        env_flow: if env > 1e-9 {
            EnvFlow::FractionOfMean(env.min(1.0))
        } else {
            EnvFlow::Off
        },
    }
}

/// Everything the simulation needs from the society module for the next season.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SimInputs {
    pub law: Law,
    /// Factor on permit volumes (pumping quota), 1 = unchanged.
    pub permit_scale: f64,
    /// Factor on the demand of each sector (indexed by `Sector as usize`).
    pub demand_multiplier: PerSector,
    pub fertiliser_surplus_multiplier: f64,
    pub road_salt_multiplier: f64,
    /// Power-sector change of the country's emissions from the energy mix of the last four
    /// seasons and the carbon price (`energy::emissions`); the adapter turns it into the factor
    /// on the country's path of the climate layer.
    pub energy_emissions: crate::energy::EnergyEmissions,
    /// Hydropower laws for the plants: effective level (0 to 1) of the residual-flow law and of
    /// the peaking limit.
    pub residual_flow_level: f64,
    pub peaking_limit_level: f64,
    /// Food levers for the field model: effective level (0 to 1) of the crop-choice and the
    /// irrigation programme (`food.rs`).
    pub crop_choice_level: f64,
    pub irrigation_programme_level: f64,
    /// Share of the farms that keep the limits on irrigation by the groundwater level in the whole
    /// country (`upstream_sim::water_use::level_rule`).
    #[serde(default)]
    pub well_level_rule_level: f64,
    /// Factors on the own water of industry and of power stations (`economy2::works_factors`); no tariff acts on it.
    #[serde(default = "no_change")]
    pub works_multiplier: [f64; 2],
    /// Real price relative to the reference tariff.
    pub tariff_ratio: f64,
    /// Infrastructure capacities after condition (build, decay).
    pub capacity: CapacityTotals,
    /// Factor on the natural flow the neighbour passes to the country, by neighbour id.
    pub border_flow_factor: Vec<(String, f64)>,
    /// Factor on the nitrogen surplus of the fields of a neighbour that keeps a pollution limit
    /// (`diplomacy::border_surplus_factors`); neighbours without one are left out.
    #[serde(default)]
    pub border_surplus_factor: Vec<(String, f64)>,
    /// Factor on the exposure to waterborne pathogens (public-health law: boil-water notices,
    /// hygiene promotion), 1 = no law.
    pub public_health_multiplier: f64,
    /// Infected persons entering the country in the next season (cholera introduction).
    pub cholera_imports: f64,
    /// Factor on the compaction of the fields (soil-protection law), 1 = no law.
    pub compaction_multiplier: f64,
    /// Factor on the target drained share of the farmland (drainage ban), 1 = no law.
    pub drainage_multiplier: f64,
    /// Zoning laws: the building ban in flood zones and the groundwater protection zones
    /// (`zoning.rs`); neutral without them.
    #[serde(default)]
    pub zoning: crate::zoning::ZoningInputs,
}

fn no_change() -> [f64; 2] {
    [1.0; 2]
}

fn strict_mult(cfg: &Config, st: &CountryState, kind: PolicyKind) -> f64 {
    let scale = cfg
        .policies
        .iter()
        .find(|d| d.kind == kind)
        .map_or(0.0, |d| d.effect_scale);
    (1.0 - scale * effective_by_kind(cfg, st, kind)).max(0.0)
}

/// Assemble the simulation inputs from the state (explicit mapping, see the module docs).
pub fn sim_inputs(cfg: &Config, st: &CountryState) -> SimInputs {
    SimInputs {
        law: law_from_state(cfg, st),
        permit_scale: strict_mult(cfg, st, PolicyKind::PumpingQuota),
        // Use restrictions after shortages cut the household demand on top (`links.rs`).
        // The industrial demand follows the output of the economic model (`economy2`).
        demand_multiplier: crate::economy2::with_output(
            crate::links::with_conservation(st.demand_mult, st),
            st,
        ),
        fertiliser_surplus_multiplier: strict_mult(cfg, st, PolicyKind::FertiliserLimit),
        road_salt_multiplier: strict_mult(cfg, st, PolicyKind::RoadSaltLimit),
        energy_emissions: crate::energy::emissions(cfg, st),
        residual_flow_level: effective_by_kind(cfg, st, PolicyKind::ResidualFlow).clamp(0.0, 1.0),
        peaking_limit_level: effective_by_kind(cfg, st, PolicyKind::PeakingLimit).clamp(0.0, 1.0),
        crop_choice_level: effective_by_kind(cfg, st, PolicyKind::CropChoice).clamp(0.0, 1.0),
        irrigation_programme_level: effective_by_kind(cfg, st, PolicyKind::IrrigationProgramme)
            .clamp(0.0, 1.0),
        well_level_rule_level: effective_by_kind(cfg, st, PolicyKind::WellLevelRule)
            .clamp(0.0, 1.0),
        works_multiplier: crate::economy2::works_factors(cfg, st),
        tariff_ratio: tariff_ratio(cfg, st),
        capacity: crate::projects::capacity_totals(cfg, st),
        border_flow_factor: crate::diplomacy::border_flow_factors(cfg, st),
        border_surplus_factor: crate::diplomacy::border_surplus_factors(cfg, st),
        public_health_multiplier: strict_mult(cfg, st, PolicyKind::PublicHealth),
        cholera_imports: st.epidemic.imports_next,
        compaction_multiplier: strict_mult(cfg, st, PolicyKind::SoilProtection),
        drainage_multiplier: strict_mult(cfg, st, PolicyKind::DrainageBan),
        zoning: crate::zoning::inputs(cfg, st),
    }
}

/// Price ratio in force (compliance-adjusted collection is handled in the budget).
pub fn tariff_ratio(cfg: &Config, st: &CountryState) -> f64 {
    cfg.policies
        .iter()
        .find(|d| d.kind == PolicyKind::Tariff)
        .and_then(|d| st.policy(&d.id).map(|p| p.level))
        .unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;

    fn st() -> (Config, CountryState) {
        let cfg = test_config();
        let mut s = CountryState::new(&cfg, 3);
        s.political_capital = 100.0;
        (cfg, s)
    }

    #[test]
    fn norm_is_piecewise() {
        let (cfg, _) = st();
        let t = cfg.policy("tariff").unwrap();
        assert_eq!(norm(t, 1.0), 0.0);
        assert_eq!(norm(t, 3.0), 1.0);
        assert_eq!(norm(t, 0.5), -1.0);
    }

    #[test]
    fn law_enters_into_force_after_the_delay() {
        let (cfg, mut s) = st();
        let e = enact(&cfg, &mut s, "env_flow", 0.3, None).unwrap();
        assert_eq!(e.delay_seasons, 4); // approval at baseline mean is above the threshold
        assert!(
            !s.policy("env_flow")
                .unwrap()
                .in_force(cfg.policy("env_flow").unwrap())
        );
        assert_eq!(law_from_state(&cfg, &s).env_flow, EnvFlow::Off);
        for _ in 0..3 {
            assert!(advance_pending(&mut s).is_empty());
        }
        assert_eq!(advance_pending(&mut s), vec!["env_flow".to_string()]);
        assert!(
            s.policy("env_flow")
                .unwrap()
                .in_force(cfg.policy("env_flow").unwrap())
        );
    }

    #[test]
    fn low_approval_stretches_the_delay() {
        let (cfg, mut s) = st();
        for g in &mut s.groups {
            g.approval = 15.0;
        }
        let e = enact(&cfg, &mut s, "env_flow", 0.3, None).unwrap();
        assert!(e.delay_seasons > 4);
    }

    #[test]
    fn enforcement_and_corruption_reduce_effective_level() {
        let (cfg, mut s) = st();
        enact(&cfg, &mut s, "env_flow", 0.3, None).unwrap();
        for _ in 0..4 {
            advance_pending(&mut s);
        }
        let def = cfg.policy("env_flow").unwrap();
        set_enforcement(&mut s, "env_flow", 0.0).unwrap();
        let lo = effective_level(def, s.policy("env_flow").unwrap(), 0.08);
        set_enforcement(&mut s, "env_flow", 1.0).unwrap();
        let hi = effective_level(def, s.policy("env_flow").unwrap(), 0.08);
        let hi_clean = effective_level(def, s.policy("env_flow").unwrap(), 0.0);
        assert!(lo < hi && hi < hi_clean);
        assert!((hi_clean - 0.3).abs() < 1e-12);
        assert!((lo - 0.4 * 0.92 * 0.3).abs() < 1e-12);
        // The law handed to the simulation follows the effective level.
        match law_from_state(&cfg, &s).env_flow {
            EnvFlow::FractionOfMean(f) => assert!((f - hi).abs() < 1e-12),
            other => panic!("{other:?}"),
        }
        // Enforcement costs money, more at low approval.
        let c1 = enforcement_cost_meur(&cfg, &s, 1.0);
        let c2 = enforcement_cost_meur(&cfg, &s, 2.0);
        assert!(c1 > 0.0 && (c2 - 2.0 * c1).abs() < 1e-12);
        set_enforcement(&mut s, "env_flow", 0.0).unwrap();
        assert_eq!(enforcement_cost_meur(&cfg, &s, 1.0), 0.0);
    }

    #[test]
    fn capital_gates_enactment_and_opposition_raises_the_price() {
        let (cfg, mut s) = st();
        let def = cfg.policy("pumping_quota").unwrap();
        let base = enact_capital_cost(&cfg, &s, def, 1.0, None);
        assert!(base > def.capital_cost);
        // Angry opponents cost more than content ones.
        for g in &mut s.groups {
            g.approval = 90.0;
        }
        let content = enact_capital_cost(&cfg, &s, def, 1.0, None);
        for g in &mut s.groups {
            g.approval = 10.0;
        }
        let angry = enact_capital_cost(&cfg, &s, def, 1.0, None);
        assert!(angry > content);
        s.political_capital = 1.0;
        let err = enact(&cfg, &mut s, "pumping_quota", 1.0, None).unwrap_err();
        assert!(err.contains("political capital"));
        assert!(s.policy("pumping_quota").unwrap().pending.is_none());
    }

    #[test]
    fn repeal_costs_credibility_and_capital() {
        let (cfg, mut s) = st();
        enact(&cfg, &mut s, "env_flow", 0.2, None).unwrap();
        for _ in 0..4 {
            advance_pending(&mut s);
        }
        let (cap, cred) = (s.political_capital, s.credibility);
        match repeal(&cfg, &mut s, "env_flow").unwrap() {
            Repealed::Law {
                capital_spent,
                credibility_lost,
            } => {
                assert!(capital_spent > 0.0 && credibility_lost > 0.0);
            }
            r => panic!("{r:?}"),
        }
        assert!(s.political_capital < cap && s.credibility < cred);
        assert!(
            !s.policy("env_flow")
                .unwrap()
                .in_force(cfg.policy("env_flow").unwrap())
        );
        assert!(repeal(&cfg, &mut s, "env_flow").is_err());
        // A pending change can be cancelled for free.
        enact(&cfg, &mut s, "env_flow", 0.2, None).unwrap();
        let cred2 = s.credibility;
        assert_eq!(
            repeal(&cfg, &mut s, "env_flow").unwrap(),
            Repealed::Cancelled
        );
        assert_eq!(s.credibility, cred2);
    }

    #[test]
    fn allocation_choice_maps_to_the_sim_law() {
        let (cfg, mut s) = st();
        assert_eq!(law_from_state(&cfg, &s).model, Model::Proportional);
        enact(&cfg, &mut s, "allocation", 0.0, Some("household_first")).unwrap();
        for _ in 0..4 {
            advance_pending(&mut s);
        }
        set_enforcement(&mut s, "allocation", 1.0).unwrap();
        match law_from_state(&cfg, &s).model {
            Model::SectorPriority(o) => assert_eq!(o[0], Sector::Household),
            m => panic!("{m:?}"),
        }
        // Without enforcement the rule is not followed.
        set_enforcement(&mut s, "allocation", 0.0).unwrap();
        assert_eq!(law_from_state(&cfg, &s).model, Model::Proportional);
        assert!(enact(&cfg, &mut s, "allocation", 0.0, Some("nope")).is_err());
    }

    #[test]
    fn pumping_quota_maps_to_permits() {
        let (cfg, mut s) = st();
        assert!(!law_from_state(&cfg, &s).enforce_permits);
        assert_eq!(sim_inputs(&cfg, &s).permit_scale, 1.0);
        enact(&cfg, &mut s, "pumping_quota", 1.0, None).unwrap();
        for _ in 0..4 {
            advance_pending(&mut s);
        }
        set_enforcement(&mut s, "pumping_quota", 1.0).unwrap();
        let si = sim_inputs(&cfg, &s);
        assert!(si.law.enforce_permits);
        assert!((si.permit_scale - (1.0 - 0.6 * 0.92)).abs() < 1e-12);
    }

    #[test]
    fn hydropower_laws_map_to_their_levels() {
        let (cfg, mut s) = st();
        let si = sim_inputs(&cfg, &s);
        assert_eq!((si.residual_flow_level, si.peaking_limit_level), (0.0, 0.0));
        enact(&cfg, &mut s, "residual_flow", 1.0, None).unwrap();
        enact(&cfg, &mut s, "peaking_limit", 0.5, None).unwrap();
        for _ in 0..12 {
            advance_pending(&mut s);
        }
        set_enforcement(&mut s, "residual_flow", 1.0).unwrap();
        set_enforcement(&mut s, "peaking_limit", 1.0).unwrap();
        let si = sim_inputs(&cfg, &s);
        let q = effective_by_kind(&cfg, &s, PolicyKind::ResidualFlow);
        assert!(q > 0.5 && (si.residual_flow_level - q).abs() < 1e-12);
        assert!(si.peaking_limit_level > 0.25 && si.peaking_limit_level <= 0.5);
    }

    #[test]
    fn elasticity_mapping_matches_the_formula() {
        assert!((demand_multiplier(2.0, -0.4) - 2f64.powf(-0.4)).abs() < 1e-15);
        assert!((demand_multiplier(1.0, -0.4) - 1.0).abs() < 1e-15);
        let (cfg, _) = st();
        let m = target_demand_multiplier(&cfg, 2.0, 0.0);
        assert!(m[Sector::Household as usize] < 1.0 && m[Sector::Household as usize] > 0.7);
        // A dearer tariff cuts household demand more than agricultural demand.
        assert!(m[Sector::Household as usize] < m[Sector::Agriculture as usize]);
        // The building code cuts only household demand.
        let c = target_demand_multiplier(&cfg, 1.0, 1.0);
        assert!((c[Sector::Household as usize] - 0.85).abs() < 1e-12);
        assert_eq!(c[Sector::Industry as usize], 1.0);
    }

    #[test]
    fn stances_follow_the_level() {
        let (cfg, mut s) = st();
        assert!(stances(&cfg, &s).is_empty());
        enact(&cfg, &mut s, "pumping_quota", 1.0, None).unwrap();
        for _ in 0..4 {
            advance_pending(&mut s);
        }
        let v = stances(&cfg, &s);
        let farm = v.iter().find(|(g, _, _)| g == "farmers").unwrap().2;
        let env = v
            .iter()
            .find(|(g, _, _)| g == "environmentalists")
            .unwrap()
            .2;
        assert!(farm < 0.0 && env > 0.0);
    }

    #[test]
    fn invalid_levels_are_rejected() {
        let (cfg, mut s) = st();
        assert!(enact(&cfg, &mut s, "env_flow", 0.9, None).is_err());
        assert!(enact(&cfg, &mut s, "env_flow", 0.0, None).is_err()); // no change
        assert!(enact(&cfg, &mut s, "nonsense", 0.0, None).is_err());
    }
}
