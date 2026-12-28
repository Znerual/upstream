//! Interest groups: approval driven by outcomes and policy stances, with inertia and an exact
//! decomposition of every change for the game's "why" panel.
//!
//! Per season and group, with approval `a`, target `T = baseline + sum_i c_i` and inertia `k`:
//! `a' = a + k (T - a)`. The change splits into `k c_i` for every driver, policy stance and
//! event shock, `k (baseline - a)` (reversion to the baseline), and a clamp residual when the
//! result would leave 0 to 100. The parts sum to `a' - a` exactly. The country's mean approval
//! uses the weights `share * influence`; its change is decomposed the same way.
//!
//! Driver unit values (see [`driver_value`]): unserved shares are 0 to 1; health is the excess
//! relative risk (rr - 1, floored at -0.5, capped at 3); ecology is the ecology index minus
//! 0.5; prosperity is annual GDP growth minus trend growth; debt is max(0, debt / annual
//! revenue - 1) capped at 5; condition is the mean asset condition minus 0.7.

use crate::data::{Config, Driver};
use crate::state::GroupState;
use crate::summary::SeasonSummary;
use upstream_sim::water_use::allocate::Sector;

/// Cause of an approval change.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Cause {
    Driver(Driver),
    Policy(String),
    Event(String),
    Reversion,
    Clamp,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Contribution {
    pub cause: Cause,
    pub points: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GroupChange {
    pub id: String,
    pub before: f64,
    pub after: f64,
    pub contributions: Vec<Contribution>,
}

/// The "why" of one season's approval change.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ApprovalChange {
    pub groups: Vec<GroupChange>,
    pub mean_before: f64,
    pub mean_after: f64,
    /// Contribution of each cause to the change of the mean approval, largest magnitude first.
    pub country: Vec<Contribution>,
}

impl ApprovalChange {
    /// Sum of the contributions to the country's mean approval.
    pub fn country_sum(&self) -> f64 {
        self.country.iter().map(|c| c.points).sum()
    }
}

/// Inputs for the drivers that do not come from the simulation summary.
#[derive(Clone, Copy, Debug)]
pub struct DriverCtx {
    pub growth_dev: f64,
    pub debt_burden: f64,
    pub mean_condition: f64,
    /// Electricity price index and net import share of the season (`energy.rs`; 1 and 0
    /// without the energy system).
    pub energy_price: f64,
    pub import_share: f64,
    /// Consumer food price index and farm income index of the last harvest year (`food.rs`; 1
    /// without the food system).
    pub food_price: f64,
    pub farm_income: f64,
}

/// A policy stance: group, policy id, target points.
pub type StanceTerm = (String, String, f64);

/// A one-off shock to the target: label, group (None = all groups), points.
#[derive(Clone, Debug, PartialEq)]
pub struct Shock {
    pub label: String,
    pub group: Option<String>,
    pub points: f64,
}

/// Unit value of a driver in the given season.
pub fn driver_value(d: Driver, s: &SeasonSummary, ctx: &DriverCtx) -> f64 {
    match d {
        Driver::ShortageHousehold => s.shortage_frac(Sector::Household),
        Driver::ShortageRural => s.rural_shortage_frac(),
        Driver::ShortageFarm => s.shortage_frac_of(&[Sector::Agriculture, Sector::Livestock]),
        Driver::ShortageIndustry => s.producer_shortage(&[Sector::Industry, Sector::Energy]),
        Driver::Health => (s.health.relative_risk - 1.0).clamp(-0.5, 3.0),
        Driver::Ecology => s.ecology_index - 0.5,
        Driver::Prosperity => ctx.growth_dev,
        Driver::Debt => ctx.debt_burden,
        Driver::Condition => ctx.mean_condition - 0.7,
        Driver::EnergyPrice => (ctx.energy_price - 1.0).clamp(0.0, 3.0),
        Driver::RiverStress => s.energy.river_stress.clamp(0.0, 1.0),
        Driver::HydroLoss => s.energy.hydro_loss_share.clamp(0.0, 1.0),
        Driver::ImportShare => ctx.import_share.clamp(0.0, 1.0),
        Driver::FoodPrice => (ctx.food_price - 1.0).clamp(0.0, 2.0),
        Driver::FarmIncome => (ctx.farm_income - 1.0).clamp(-1.0, 1.0),
    }
}

/// Mean approval weighted by share times influence.
pub fn mean_approval(cfg: &Config, groups: &[GroupState]) -> f64 {
    let (mut num, mut den) = (0.0, 0.0);
    for g in groups {
        let w = g.share * cfg.group(&g.id).map_or(1.0, |d| d.influence);
        num += w * g.approval;
        den += w;
    }
    if den > 0.0 { num / den } else { 50.0 }
}

/// Update the approval of all groups in place and return the decomposition.
pub fn update_approvals(
    cfg: &Config,
    groups: &mut [GroupState],
    summary: &SeasonSummary,
    ctx: &DriverCtx,
    stances: &[StanceTerm],
    shocks: &[Shock],
) -> ApprovalChange {
    let mean_before = mean_approval(cfg, groups);
    let mut changes = Vec::new();
    for g in groups.iter_mut() {
        let def = cfg.group(&g.id).expect("group in config");
        let before = g.approval;
        let k = def.inertia;
        let mut contributions = Vec::new();
        for dw in &def.drivers {
            let v = driver_value(dw.driver, summary, ctx);
            contributions.push(Contribution {
                cause: Cause::Driver(dw.driver),
                points: k * dw.weight * v,
            });
        }
        for (grp, pid, pts) in stances {
            if *grp == g.id {
                contributions.push(Contribution {
                    cause: Cause::Policy(pid.clone()),
                    points: k * pts,
                });
            }
        }
        for sh in shocks {
            if sh.group.as_deref().is_none_or(|x| x == g.id) {
                contributions.push(Contribution {
                    cause: Cause::Event(sh.label.clone()),
                    points: k * sh.points,
                });
            }
        }
        contributions.push(Contribution {
            cause: Cause::Reversion,
            points: k * (def.baseline - before),
        });
        let raw = before + contributions.iter().map(|c| c.points).sum::<f64>();
        let after = raw.clamp(0.0, 100.0);
        if (after - raw).abs() > 0.0 {
            contributions.push(Contribution {
                cause: Cause::Clamp,
                points: after - raw,
            });
        }
        g.approval = after;
        changes.push(GroupChange {
            id: g.id.clone(),
            before,
            after,
            contributions,
        });
    }
    let mean_after = mean_approval(cfg, groups);
    // Country decomposition with the same weights as the mean.
    let weights: Vec<f64> = groups
        .iter()
        .map(|g| g.share * cfg.group(&g.id).map_or(1.0, |d| d.influence))
        .collect();
    let den: f64 = weights.iter().sum();
    let mut country: Vec<Contribution> = Vec::new();
    for (gc, w) in changes.iter().zip(&weights) {
        for c in &gc.contributions {
            let pts = if den > 0.0 { w / den * c.points } else { 0.0 };
            match country.iter_mut().find(|x| x.cause == c.cause) {
                Some(x) => x.points += pts,
                None => country.push(Contribution {
                    cause: c.cause.clone(),
                    points: pts,
                }),
            }
        }
    }
    country.sort_by(|a, b| b.points.abs().total_cmp(&a.points.abs()));
    ApprovalChange {
        groups: changes,
        mean_before,
        mean_after,
        country,
    }
}

/// Seasons-of-delay multiplier from low approval: 1 at or above the threshold, growing linearly
/// with the shortfall share `(threshold - mean) / threshold`.
pub fn delay_multiplier(cfg: &Config, mean: f64) -> f64 {
    let a = &cfg.rules.approval;
    1.0 + a.delay_slope * ((a.low_threshold - mean) / a.low_threshold).max(0.0)
}

/// Enforcement cost multiplier from low approval.
pub fn enforcement_cost_multiplier(cfg: &Config, mean: f64) -> f64 {
    let a = &cfg.rules.approval;
    1.0 + a.enforcement_slope * ((a.low_threshold - mean) / a.low_threshold).max(0.0)
}

/// Political capital gained per season at mean approval `mean` and credibility.
pub fn capital_gain(cfg: &Config, mean: f64, credibility: f64) -> f64 {
    let c = &cfg.rules.capital;
    c.base_gain
        * ((mean - c.neutral_approval) / c.span).clamp(0.0, c.max_factor)
        * (0.5 + credibility / 200.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;
    use crate::state::CountryState;

    fn ctx() -> DriverCtx {
        DriverCtx {
            growth_dev: 0.0,
            debt_burden: 0.0,
            mean_condition: 0.7,
            energy_price: 1.0,
            import_share: 0.0,
            food_price: 1.0,
            farm_income: 1.0,
        }
    }

    fn run(
        cfg: &Config,
        st: &mut CountryState,
        s: &SeasonSummary,
        stances: &[StanceTerm],
    ) -> ApprovalChange {
        update_approvals(cfg, &mut st.groups, s, &ctx(), stances, &[])
    }

    #[test]
    fn calm_season_stays_near_baseline_and_in_range() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        let s = SeasonSummary::calm(7.0e6);
        for _ in 0..40 {
            run(&cfg, &mut st, &s, &[]);
        }
        for g in &st.groups {
            assert!((0.0..=100.0).contains(&g.approval));
            let base = cfg.group(&g.id).unwrap().baseline;
            // The calm summary has ecology 0.8 (above 0.5) so groups sit above baseline by
            // at most their ecology weight.
            assert!((g.approval - base).abs() < 30.0, "{} {}", g.id, g.approval);
        }
    }

    #[test]
    fn household_shortage_lowers_household_approval_monotonically() {
        let cfg = test_config();
        let mut last = f64::INFINITY;
        for short in [0.0, 0.1, 0.3, 0.6] {
            let mut st = CountryState::new(&cfg, 1);
            let mut s = SeasonSummary::calm(7.0e6);
            s.delivered_m3[Sector::Household as usize] =
                s.requested_m3[Sector::Household as usize] * (1.0 - short);
            for _ in 0..6 {
                run(&cfg, &mut st, &s, &[]);
            }
            let a = st.group("households").unwrap().approval;
            assert!(a < last);
            last = a;
        }
    }

    #[test]
    fn disease_and_ecology_move_the_right_groups() {
        let cfg = test_config();
        let base = {
            let mut st = CountryState::new(&cfg, 1);
            for _ in 0..5 {
                run(&cfg, &mut st, &SeasonSummary::calm(7.0e6), &[]);
            }
            st
        };
        let mut sick = SeasonSummary::calm(7.0e6);
        sick.health.relative_risk = 2.5;
        let mut dead_river = SeasonSummary::calm(7.0e6);
        dead_river.ecology_index = 0.1;
        let (mut a, mut b) = (base.clone(), base.clone());
        for _ in 0..5 {
            run(&cfg, &mut a, &sick, &[]);
            run(&cfg, &mut b, &dead_river, &[]);
        }
        assert!(
            a.group("households").unwrap().approval < base.group("households").unwrap().approval
        );
        assert!(
            b.group("environmentalists").unwrap().approval
                < base.group("environmentalists").unwrap().approval - 5.0
        );
    }

    #[test]
    fn inertia_limits_the_step() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        let mut s = SeasonSummary::calm(7.0e6);
        s.delivered_m3[Sector::Household as usize] = 0.0;
        let before = st.group("households").unwrap().approval;
        run(&cfg, &mut st, &s, &[]);
        let after = st.group("households").unwrap().approval;
        let k = cfg.group("households").unwrap().inertia;
        // Full shortage pulls the target down by the weight (90); one season closes only k of it.
        assert!(before - after <= k * 100.0 + 1e-9);
        assert!(after > before - 90.0);
    }

    #[test]
    fn decomposition_sums_exactly_per_group_and_for_the_country() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        let mut s = SeasonSummary::calm(7.0e6);
        s.delivered_m3[Sector::Agriculture as usize] = 3.0e7;
        s.health.relative_risk = 1.8;
        let stances = vec![
            ("farmers".to_string(), "pumping_quota".to_string(), -30.0),
            (
                "environmentalists".to_string(),
                "pumping_quota".to_string(),
                20.0,
            ),
        ];
        let shocks = vec![Shock {
            label: "sanction".into(),
            group: Some("industry".into()),
            points: -400.0,
        }];
        for _ in 0..8 {
            let ch = update_approvals(&cfg, &mut st.groups, &s, &ctx(), &stances, &shocks);
            for g in &ch.groups {
                let sum: f64 = g.contributions.iter().map(|c| c.points).sum();
                assert!((g.before + sum - g.after).abs() < 1e-9, "{}", g.id);
            }
            assert!((ch.mean_before + ch.country_sum() - ch.mean_after).abs() < 1e-9);
        }
        // The huge shock drives industry to 0, so a clamp entry must have appeared.
        assert_eq!(st.group("industry").unwrap().approval, 0.0);
    }

    #[test]
    fn low_approval_delays_laws_and_raises_enforcement_cost() {
        let cfg = test_config();
        assert_eq!(delay_multiplier(&cfg, 60.0), 1.0);
        assert!(delay_multiplier(&cfg, 20.0) > delay_multiplier(&cfg, 35.0));
        assert!(enforcement_cost_multiplier(&cfg, 20.0) > 1.5);
        assert!(capital_gain(&cfg, 70.0, 70.0) > capital_gain(&cfg, 40.0, 70.0));
        assert_eq!(capital_gain(&cfg, 20.0, 70.0), 0.0);
    }
}
