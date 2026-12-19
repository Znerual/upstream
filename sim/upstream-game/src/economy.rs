//! Economy proxy and the season budget.
//!
//! Output. Potential GDP follows the region's historic real GDP series (`gdp.rs`) or, without one,
//! grows at the trend rate; capital lost to floods and the scars of chronic shortages lower it for
//! some years (`links.rs`). The output gap is
//! `sum_s gdp_share_s * sensitivity_s * unserved_share_s` (sectors whose water is short produce
//! less) plus the GDP hit of sanctions and the output effects of historic world events
//! (`world_events.rs`, a boom makes it negative down to -0.1); actual output closes `gap_smoothing` of the distance to
//! `potential * (1 - gap)` each season, so it recovers when the shortage ends.
//!
//! Budget (million EUR per season). The running cost of the network and of projects is scaled by
//! the price effects of historic world events (oil crises). Revenue: the water fund levy (`tax level * GDP / 4`) plus
//! tariff receipts (`price ratio * reference tariff * delivered household and industry volume`),
//! both reduced by corruption through the effective level, plus what the national disaster fund
//! pays of the flood and hazard repair (from the country's `disaster_fund_year`). Costs: the mandatory recurring costs
//! of `mandatory.rs` (running cost of the network, grants to municipalities, outbreak response,
//! water administration and hydrographic service, research staff, flood repair, drought
//! response), project operation, maintenance and construction, enforcement, research, one-off
//! administration of new laws, side payments to neighbours, and interest on debt
//! (`max(debt, 0) * rate / 4`). `debt_after = debt_before - balance`, so the budget always closes.

use crate::data::{Config, PolicyKind};
use crate::mandatory;
use crate::policy;
use crate::state::{CountryState, SEASONS_PER_YEAR};
use crate::summary::SeasonSummary;
use upstream_sim::water_use::allocate::Sector;

/// Output gap from the shortages of the season (0 to 1).
pub fn output_gap(cfg: &Config, s: &SeasonSummary) -> f64 {
    let share = cfg.sector_gdp_share();
    let sens = cfg.sector_sensitivity();
    Sector::ALL
        .iter()
        .map(|sec| share[*sec as usize] * sens[*sec as usize] * s.shortage_frac(*sec))
        .sum::<f64>()
        .clamp(0.0, 1.0)
}

/// Calendar time (years) of the middle of the season `st` is about to resolve.
fn season_time(st: &CountryState) -> f64 {
    f64::from(st.year()) + (f64::from(st.season_of_year()) + 0.5) / f64::from(SEASONS_PER_YEAR)
}

/// Potential output of the season without the lasting losses of `links.rs`: the region's
/// historic series when it has one (`gdp.rs`), else the previous potential (before those losses)
/// grown by the trend of `rules.toml`.
pub fn potential_at_season(cfg: &Config, st: &CountryState) -> f64 {
    match &cfg.gdp {
        Some(g) => g.at(season_time(st)),
        None => {
            st.potential_gdp_meur_year / st.links.potential_factor.max(1e-9)
                * (1.0 + cfg.rules.economy.trend_growth_annual)
                    .powf(1.0 / f64::from(SEASONS_PER_YEAR))
        }
    }
}

/// Potential output of the season before the lasting losses and the factor of those losses
/// (capital lost to floods, scars of chronic shortages; `links.rs`).
pub fn potential_parts(cfg: &Config, st: &CountryState) -> (f64, f64) {
    let base = potential_at_season(cfg, st);
    (base, crate::links::potential_factor(cfg, st, base))
}

/// Growth of potential output that counts as normal in the season, per year: the series' own
/// smooth growth, or the trend of `rules.toml`. The prosperity driver is growth minus this.
pub fn reference_growth(cfg: &Config, st: &CountryState) -> f64 {
    cfg.gdp
        .as_ref()
        .map_or(cfg.rules.economy.trend_growth_annual, |g| {
            g.trend_growth(st.year())
        })
}

/// Result of the GDP step.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EconomyStep {
    pub gdp_meur_year: f64,
    pub potential_meur_year: f64,
    /// Output gap from shortages, 0 to 1.
    pub gap: f64,
    /// Share of GDP lost to sanctions.
    pub sanction_hit: f64,
    /// Annualised growth of output over the season.
    pub growth_annual: f64,
}

/// GDP step of the season; `extra_gap` is a further share of output lost in the season (flood
/// damage, `mandatory::flood_effects`).
pub fn step_economy(
    cfg: &Config,
    st: &CountryState,
    s: &SeasonSummary,
    extra_gap: f64,
) -> EconomyStep {
    let e = &cfg.rules.economy;
    let (base, factor) = potential_parts(cfg, st);
    let potential = base * factor;
    let gap = output_gap(cfg, s);
    let hit: f64 = st
        .sanctions
        .iter()
        .map(|x| x.gdp_hit)
        .sum::<f64>()
        .clamp(0.0, 0.9);
    // The gap moves towards its target by `gap_smoothing` per season; GDP is potential less gap.
    let old_gap = (1.0 - st.gdp_meur_year / st.potential_gdp_meur_year).clamp(-0.1, 1.0);
    // Historic events (recessions, booms) shift the target gap while they last.
    let events = crate::world_events::output_loss(cfg, st);
    let target_gap = (gap + hit + events + extra_gap.max(0.0)).clamp(-0.1, 1.0);
    let new_gap = old_gap + e.gap_smoothing * (target_gap - old_gap);
    let gdp = potential * (1.0 - new_gap);
    EconomyStep {
        gdp_meur_year: gdp,
        potential_meur_year: potential,
        gap,
        sanction_hit: hit,
        growth_annual: (gdp / st.gdp_meur_year).powi(SEASONS_PER_YEAR as i32) - 1.0,
    }
}

/// Spending that is decided elsewhere in the turn and enters the budget.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spending {
    pub construction_meur: f64,
    pub project_opex_meur: f64,
    pub maintenance_meur: f64,
    pub research_meur: f64,
    pub admin_meur: f64,
    pub side_payments_meur: f64,
    /// Grants paid to municipalities this season (`mandatory::step_grants`).
    pub grants_meur: f64,
    /// The water fund's share of the season's flood damage (`mandatory::floods`).
    pub flood_repair_meur: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BudgetReport {
    pub tax_revenue: f64,
    pub tariff_revenue: f64,
    /// Running cost of the public supply network.
    pub network_opex: f64,
    /// Operation of the municipal waterworks (capacity added since the start).
    pub works_opex: f64,
    /// Grants to municipal supply and sewer schemes.
    pub grants: f64,
    /// Outbreak response (not health care).
    pub outbreak_response: f64,
    /// Water administration and hydrographic service.
    pub administration: f64,
    /// Staff and operation of the owned research nodes.
    pub research_staff: f64,
    /// Repair of flood damage (the water fund's share).
    pub flood_repair: f64,
    /// Emergency supply and repairs in droughts.
    pub drought_response: f64,
    pub project_opex: f64,
    pub maintenance: f64,
    pub construction: f64,
    pub enforcement: f64,
    pub research: f64,
    pub admin: f64,
    pub side_payments: f64,
    pub interest: f64,
    /// Sales of the electricity of the plants the player built, the fund's share (`energy.rs`).
    pub electricity_sales: f64,
    /// Market premiums of the renewables programme, the fund's share.
    pub renewables_programme: f64,
    /// Part of `network_opex` from the electricity price above the reference (carbon price).
    pub network_energy: f64,
    /// Food levers: crop-choice premiums, irrigation programme, domestic sourcing, food
    /// reserve (`food.rs`).
    pub food_programmes: f64,
    /// Repair of the supply works after river ice jams, debris flows and avalanches.
    pub hazard_repair: f64,
    /// Revenue: what the national disaster fund (Austria: Katastrophenfonds, financed by its
    /// own share of the income and corporate tax) pays of the season's flood and hazard repair,
    /// from the country's `disaster_fund_year` on.
    pub disaster_fund: f64,
    pub debt_before: f64,
    pub debt_after: f64,
}

impl BudgetReport {
    pub fn revenue(&self) -> f64 {
        self.tax_revenue + self.tariff_revenue + self.electricity_sales + self.disaster_fund
    }
    /// The mandatory recurring costs (`mandatory.rs`).
    pub fn mandatory(&self) -> f64 {
        self.network_opex
            + self.works_opex
            + self.grants
            + self.outbreak_response
            + self.administration
            + self.research_staff
            + self.flood_repair
            + self.drought_response
    }
    pub fn cost(&self) -> f64 {
        self.mandatory()
            + self.project_opex
            + self.maintenance
            + self.construction
            + self.enforcement
            + self.research
            + self.admin
            + self.side_payments
            + self.interest
            + self.renewables_programme
            + self.food_programmes
            + self.hazard_repair
    }
    /// Revenue minus cost; positive repays debt.
    pub fn balance(&self) -> f64 {
        self.revenue() - self.cost()
    }
}

/// Close the season's budget. `gdp_meur_year` is the season's output.
pub fn close_budget(
    cfg: &Config,
    st: &CountryState,
    s: &SeasonSummary,
    gdp_meur_year: f64,
    spending: Spending,
    approval_mult: f64,
) -> BudgetReport {
    let corruption = cfg.country.country.corruption;
    let q = f64::from(SEASONS_PER_YEAR);
    let tax_level = policy::effective_by_kind(cfg, st, PolicyKind::Tax);
    let ratio = policy::tariff_ratio(cfg, st);
    let tariff =
        ratio * cfg.country.country.tariff_ref_eur_m3 * s.billed_m3() / 1.0e6 * (1.0 - corruption);
    let interest = st.debt_meur.max(0.0) * cfg.rules.budget.interest_rate_annual / q;
    // Energy and material prices of historic events (oil crises).
    let running = crate::world_events::running_cost_factor(cfg, st);
    let network_energy = crate::energy::network_energy_meur(cfg, st, s);
    let (sales, programme) = st
        .energy
        .last()
        .map_or((0.0, 0.0), |m| (m.sales_meur, m.programme_meur));
    let mut r = BudgetReport {
        tax_revenue: tax_level * gdp_meur_year / q,
        tariff_revenue: tariff,
        network_opex: mandatory::network_opex_meur(cfg, s) * running + network_energy,
        works_opex: mandatory::works_opex_meur(cfg, s) * running,
        grants: spending.grants_meur,
        outbreak_response: mandatory::outbreak_response_meur(cfg, s),
        administration: mandatory::administration(cfg, st, s).total(),
        research_staff: mandatory::research_staff_meur(cfg, s),
        flood_repair: spending.flood_repair_meur,
        drought_response: mandatory::drought_response_meur(cfg, s),
        project_opex: spending.project_opex_meur * running,
        maintenance: spending.maintenance_meur,
        construction: spending.construction_meur,
        enforcement: policy::enforcement_cost_meur(cfg, st, approval_mult),
        research: spending.research_meur,
        admin: spending.admin_meur,
        side_payments: spending.side_payments_meur,
        interest,
        electricity_sales: sales,
        renewables_programme: programme,
        network_energy,
        food_programmes: crate::food::programme_meur(st),
        hazard_repair: s.costs.hazards.iter().map(|h| h.repair_meur).sum(),
        disaster_fund: 0.0,
        debt_before: st.debt_meur,
        debt_after: 0.0,
    };
    // Flood and hazard damage is repaired from the national disaster fund, not from the water
    // fund's levy and tariffs (Austria: Katastrophenfondsgesetz, docs/modules/society.md).
    if cfg
        .country
        .country
        .disaster_fund_year
        .is_some_and(|y| st.year() >= y)
    {
        r.disaster_fund = r.flood_repair + r.hazard_repair;
    }
    r.debt_after = r.debt_before - r.balance();
    r
}

/// Debt in years of revenue, floored so that a missing revenue does not divide by zero.
pub fn debt_in_years_of_revenue(report: &BudgetReport) -> f64 {
    let annual = (report.revenue() * f64::from(SEASONS_PER_YEAR)).max(1e-9);
    report.debt_after / annual
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;

    #[test]
    fn no_shortage_no_gap_and_growth_near_trend() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let s = SeasonSummary::calm(7e6);
        let e = step_economy(&cfg, &st, &s, 0.0);
        assert_eq!(e.gap, 0.0);
        // Historic series (Austria): growth of the series itself, 1950 to 1955 about 6 % a year.
        assert!(cfg.gdp.is_some());
        assert!(
            (e.growth_annual - reference_growth(&cfg, &st)).abs() < 0.03,
            "{} vs {}",
            e.growth_annual,
            reference_growth(&cfg, &st)
        );
        assert!(e.growth_annual > 0.04);
        // Without a series: the trend of rules.toml.
        let mut plain = cfg.clone();
        plain.gdp = None;
        let st = CountryState::new(&plain, 1);
        let e = step_economy(&plain, &st, &s, 0.0);
        assert!((e.growth_annual - plain.rules.economy.trend_growth_annual).abs() < 0.005);
    }

    #[test]
    fn the_series_sets_the_start_level_and_the_country_value_agrees() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let g = cfg.gdp.as_ref().unwrap();
        assert!((st.gdp_meur_year / g.at(1949.875) - 1.0).abs() < 1e-12);
        // society.toml keeps the 1950 level of the series as its fallback value.
        assert!((cfg.country.country.gdp_meur_year / g.year_value(1950) - 1.0).abs() < 0.05);
        assert_eq!(g.first_year(), cfg.country.country.start_year);
        assert!(g.last_year() >= 2100);
    }

    #[test]
    fn shortages_cut_output_by_sector_weight_and_recover() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        let mut s = SeasonSummary::calm(7e6);
        s.delivered_m3[Sector::Industry as usize] = 0.5e8;
        let mut agri = SeasonSummary::calm(7e6);
        agri.delivered_m3[Sector::Agriculture as usize] = 0.5e8;
        let gi = output_gap(&cfg, &s);
        let ga = output_gap(&cfg, &agri);
        // 0.30 * 0.5 * 0.5 vs 0.10 * 0.7 * 0.5
        assert!((gi - 0.075).abs() < 1e-12 && (ga - 0.035).abs() < 1e-12);
        let base = st.gdp_meur_year;
        for _ in 0..4 {
            let e = step_economy(&cfg, &st, &s, 0.0);
            st.gdp_meur_year = e.gdp_meur_year;
            st.potential_gdp_meur_year = e.potential_meur_year;
        }
        assert!(st.gdp_meur_year < st.potential_gdp_meur_year * 0.96);
        assert!(st.gdp_meur_year < base * 1.02);
        let calm = SeasonSummary::calm(7e6);
        for _ in 0..40 {
            let e = step_economy(&cfg, &st, &calm, 0.0);
            st.gdp_meur_year = e.gdp_meur_year;
            st.potential_gdp_meur_year = e.potential_meur_year;
        }
        assert!(st.gdp_meur_year > st.potential_gdp_meur_year * 0.995);
    }

    /// The disaster fund pays the flood repair from its year on; before, the water fund does.
    #[test]
    fn the_disaster_fund_pays_flood_repair_from_its_year() {
        let mut cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let s = SeasonSummary::calm(7e6);
        let calm = close_budget(&cfg, &st, &s, st.gdp_meur_year, Spending::default(), 1.0);
        let sp = Spending {
            flood_repair_meur: 50.0,
            ..Spending::default()
        };
        cfg.country.country.disaster_fund_year = Some(st.year() + 1);
        let before = close_budget(&cfg, &st, &s, st.gdp_meur_year, sp, 1.0);
        assert_eq!(before.disaster_fund, 0.0);
        assert!((before.balance() - (calm.balance() - 50.0)).abs() < 1e-9);
        cfg.country.country.disaster_fund_year = Some(st.year());
        let after = close_budget(&cfg, &st, &s, st.gdp_meur_year, sp, 1.0);
        assert!((after.disaster_fund - 50.0).abs() < 1e-12);
        assert!((after.balance() - calm.balance()).abs() < 1e-9);
    }

    #[test]
    fn budget_closes_for_any_spending() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.debt_meur = 500.0;
        let s = SeasonSummary::calm(7e6);
        let sp = Spending {
            construction_meur: 30.0,
            project_opex_meur: 2.0,
            maintenance_meur: 1.5,
            research_meur: 4.0,
            admin_meur: 0.7,
            side_payments_meur: 3.0,
            ..Spending::default()
        };
        let r = close_budget(&cfg, &st, &s, st.gdp_meur_year, sp, 1.3);
        assert!((r.debt_after - (r.debt_before - (r.revenue() - r.cost()))).abs() < 1e-9);
        assert!(r.interest > 0.0 && r.revenue() > 0.0);
        // Spending more raises debt by exactly that amount.
        let sp2 = Spending {
            research_meur: sp.research_meur + 10.0,
            ..sp
        };
        let r2 = close_budget(&cfg, &st, &s, st.gdp_meur_year, sp2, 1.3);
        assert!((r2.debt_after - r.debt_after - 10.0).abs() < 1e-9);
        // Higher tariffs bring more revenue.
        let mut st3 = st.clone();
        st3.policies
            .iter_mut()
            .find(|p| p.id == "tariff")
            .unwrap()
            .level = 2.0;
        let r3 = close_budget(&cfg, &st3, &s, st.gdp_meur_year, sp, 1.3);
        assert!(r3.tariff_revenue > r.tariff_revenue * 1.9);
    }

    #[test]
    fn reserves_earn_no_interest() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.debt_meur = -100.0;
        let r = close_budget(
            &cfg,
            &st,
            &SeasonSummary::calm(7e6),
            st.gdp_meur_year,
            Spending::default(),
            1.0,
        );
        assert_eq!(r.interest, 0.0);
        assert!(debt_in_years_of_revenue(&r).is_finite());
    }
}
