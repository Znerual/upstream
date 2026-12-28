//! Economy proxy and the season budget.
//!
//! Output. Potential GDP follows the region's historic real GDP series (`gdp.rs`) or, without one,
//! grows at the trend rate; after the observed and forecast years a population/labour factor and
//! a public water-capital factor multiply it, and capital lost to floods and the scars of chronic
//! shortages lower it for some years (`links.rs`). The output gap is
//! `sum_s gdp_share_s * water_share_s * sensitivity_s * unserved_share_s` (sectors whose water is short produce
//! less; `water_share` is the part of a sector that depends on its water, of farming the irrigated part) plus the GDP hit of sanctions and the output effects of historic world events
//! (`world_events.rs`, a boom makes it negative down to -0.1); actual output closes `gap_smoothing` of the distance to
//! `potential * (1 - gap)` each season, so it recovers when the shortage ends.
//!
//! Budget (million EUR per season). The budget is the national water fund's, not the whole state
//! budget (decision 2026-12-21, `docs/modules/society.md`). The running cost of the network and of projects is scaled by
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

/// State of the economic links kept in the country (`CountryState::economy`), saved with the
/// campaign.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EconomyState {
    /// Factor on potential GDP from the population/labour link (1 = no deviation from the
    /// population growth the GDP trend embeds).
    pub population_factor: f64,
    /// Last calendar year for which the population growth was taken.
    pub last_population_year: i32,
    /// Population of that year, persons.
    pub last_population: f64,
    /// Public water infrastructure stock, million EUR at 2020 prices.
    pub water_capital_meur: f64,
    /// Stock at the start of the active projection link (0 before it), million EUR.
    pub capital_reference_meur: f64,
    /// Factor on potential GDP from the public water capital stock (1 = reference stock).
    pub public_capital_factor: f64,
    /// Whether the initial stock has been set from the first season.
    pub capital_initialized: bool,
    /// Product of the two factors contained in `CountryState::potential_gdp_meur_year`, that is
    /// in the potential of the last season. Without a GDP series the next season removes exactly
    /// this product before it applies the new factors.
    pub applied_factor: f64,
}

impl EconomyState {
    /// Product of the population and public-capital factors of the season.
    pub fn factor(&self) -> f64 {
        self.population_factor * self.public_capital_factor
    }
}

impl Default for EconomyState {
    fn default() -> Self {
        Self {
            population_factor: 1.0,
            last_population_year: i32::MIN,
            last_population: 0.0,
            water_capital_meur: 0.0,
            capital_reference_meur: 0.0,
            public_capital_factor: 1.0,
            capital_initialized: false,
            applied_factor: 1.0,
        }
    }
}

/// Output gap from the shortages of the season (0 to 1).
pub fn output_gap(cfg: &Config, s: &SeasonSummary) -> f64 {
    let share = cfg.sector_gdp_share();
    let wet = cfg.sector_water_share();
    let sens = cfg.sector_sensitivity();
    Sector::ALL
        .iter()
        .map(|sec| {
            let i = *sec as usize;
            share[i] * wet[i] * sens[i] * s.producer_shortage(&[*sec])
        })
        .sum::<f64>()
        .clamp(0.0, 1.0)
}

/// Calendar time (years) of the middle of the season `st` is about to resolve.
fn season_time(st: &CountryState) -> f64 {
    f64::from(st.year()) + (f64::from(st.season_of_year()) + 0.5) / f64::from(SEASONS_PER_YEAR)
}

/// Potential output of the season before the population, public-capital and lasting-loss
/// factors: the region's historic series when it has one (`gdp.rs`), else the previous potential
/// before those factors grown by the trend of `rules.toml`.
pub fn potential_at_season(cfg: &Config, st: &CountryState) -> f64 {
    match &cfg.gdp {
        Some(g) => g.at(season_time(st)),
        None => {
            let factors = (st.links.potential_factor * st.economy.applied_factor).max(1e-9);
            st.potential_gdp_meur_year / factors
                * (1.0 + cfg.rules.economy.trend_growth_annual)
                    .powf(1.0 / f64::from(SEASONS_PER_YEAR))
        }
    }
}

/// Potential output of the season after the population and public-capital links but before the
/// lasting losses of `links.rs`, and the factor of those losses (capital lost to floods, scars
/// of chronic shortages; `links.rs`). The population and public-capital links apply after the
/// observed and forecast years of the GDP series (from the campaign start without a series).
pub fn potential_parts(cfg: &Config, st: &CountryState) -> (f64, f64) {
    let base = potential_at_season(cfg, st);
    let with_links = base * st.economy.factor();
    (
        with_links,
        crate::links::potential_factor(cfg, st, with_links),
    )
}

/// Advances the population/labour link once per calendar year: the factor is multiplied by
/// `((population / previous population) / (1 + reference_population_growth_annual)) ^
/// population_elasticity` from the projection start year of the GDP series (or from the
/// campaign start without a series). Years the GDP series observes or forecasts do not change
/// the factor, so the historic and official forecast output stays unchanged.
pub fn step_population_link(cfg: &Config, st: &mut CountryState) {
    let year = st.year();
    if st.economy.last_population_year == year {
        return;
    }
    let active = cfg
        .gdp
        .as_ref()
        .is_none_or(|g| year >= g.projection_start_year());
    if active && st.economy.last_population > 0.0 && st.population > 0.0 {
        let e = &cfg.rules.economy;
        let ratio = st.population / st.economy.last_population;
        let reference = 1.0 + e.reference_population_growth_annual;
        let factor = (ratio / reference).powf(e.population_elasticity);
        st.economy.population_factor = (st.economy.population_factor * factor).clamp(0.25, 4.0);
    }
    st.economy.last_population_year = year;
    st.economy.last_population = st.population;
}

/// Advances the public water-capital stock by one season: `investment_meur` is the season's
/// water investment (player project construction plus municipal eligible investment), the stock
/// decays by `depreciation_annual`. From the projection start year of the GDP series (or from
/// the campaign start without a series) the potential output is multiplied by
/// `(stock / stock at the start of the projection) ^ elasticity`.
pub fn step_water_capital(
    cfg: &Config,
    st: &mut CountryState,
    summary: &SeasonSummary,
    investment_meur: f64,
) {
    let r = &cfg.rules.water_capital;
    if !st.economy.capital_initialized {
        let connected = if summary.costs.supply_connected > 0.0 {
            summary.costs.supply_connected
        } else {
            st.population
        };
        st.economy.water_capital_meur =
            (connected.max(0.0) * r.initial_eur_per_person / 1.0e6).max(0.0);
        st.economy.capital_initialized = true;
    }
    let active = cfg
        .gdp
        .as_ref()
        .is_none_or(|g| st.year() >= g.projection_start_year());
    if active && st.economy.capital_reference_meur <= 0.0 {
        st.economy.capital_reference_meur = st.economy.water_capital_meur;
    }
    let decay = (1.0 - r.depreciation_annual / f64::from(SEASONS_PER_YEAR)).clamp(0.0, 1.0);
    st.economy.water_capital_meur =
        (st.economy.water_capital_meur * decay + investment_meur.max(0.0)).max(0.0);
    if active && st.economy.capital_reference_meur > 0.0 {
        st.economy.public_capital_factor = (st.economy.water_capital_meur
            / st.economy.capital_reference_meur)
            .powf(r.elasticity)
            .clamp(0.5, 1.5);
    } else {
        st.economy.public_capital_factor = 1.0;
    }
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

fn one() -> f64 {
    1.0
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
    /// Real GDP per head of the country's people, EUR at 2020 prices (0 without people).
    #[serde(default)]
    pub gdp_per_head_eur: f64,
    /// Factor on potential output from the population/labour link.
    #[serde(default = "one")]
    pub population_factor: f64,
    /// Factor on potential output from the public water capital stock.
    #[serde(default = "one")]
    pub public_capital_factor: f64,
}

/// GDP step of the season; `extra_gap` is a further share of output lost in the season (flood
/// damage, `mandatory::flood_effects`).
pub fn step_economy(
    cfg: &Config,
    st: &CountryState,
    s: &SeasonSummary,
    extra_gap: f64,
) -> EconomyStep {
    step_economy_with_gap(cfg, st, output_gap(cfg, s), extra_gap)
}

/// As [`step_economy`] with the output gap of the shortages given (`economy2` computes the losses itself and gives 0).
pub fn step_economy_with_gap(
    cfg: &Config,
    st: &CountryState,
    gap: f64,
    extra_gap: f64,
) -> EconomyStep {
    let e = &cfg.rules.economy;
    let (base, factor) = potential_parts(cfg, st);
    let potential = base * factor;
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
        gdp_per_head_eur: if st.population > 0.0 {
            gdp * 1.0e6 / st.population
        } else {
            0.0
        },
        population_factor: st.economy.population_factor,
        public_capital_factor: st.economy.public_capital_factor,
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
    // Cost levels of the economic model; 1 without it.
    let levels = crate::economy2::costs::water_costs(cfg, st);
    let (operation, offices) = levels.map_or((1.0, 1.0), |c| (c.operation, c.offices));
    let network = mandatory::network_opex_meur(cfg, st, s, operation);
    let mut r = BudgetReport {
        tax_revenue: tax_level * gdp_meur_year / q,
        tariff_revenue: tariff,
        network_opex: network * running + network_energy,
        works_opex: mandatory::works_opex_meur(cfg, s) * running * operation,
        grants: spending.grants_meur,
        outbreak_response: mandatory::outbreak_response_meur(cfg, s) * operation,
        administration: mandatory::administration(cfg, st, s).total() * offices,
        research_staff: mandatory::research_staff_meur(cfg, s) * offices,
        flood_repair: spending.flood_repair_meur,
        drought_response: mandatory::drought_response_meur(cfg, s) * operation,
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
        // 0.30 * 0.5 * 0.5 vs 0.009 * 0.023 (irrigated part) * 0.7 * 0.5
        assert!((gi - 0.075).abs() < 1e-12 && (ga - 7.245e-5).abs() < 1e-12);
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

    fn at_year(st: &mut CountryState, year: i32) {
        st.season = ((year - st.start_year) as u32) * SEASONS_PER_YEAR;
    }

    /// The population/labour link moves potential output only after the observed and forecast
    /// years: faster people growth raises it, slower growth lowers it, and GDP per head follows.
    #[test]
    fn population_link_follows_people_after_the_gdp_projection() {
        let cfg = test_config();
        let g = cfg.gdp.as_ref().expect("series");
        let start = g.projection_start_year();
        // Before the projection the factor stays 1 even when population jumps.
        let mut early = CountryState::new(&cfg, 1);
        at_year(&mut early, start - 1);
        early.economy.last_population_year = start - 2;
        early.economy.last_population = 100.0;
        early.population = 110.0;
        step_population_link(&cfg, &mut early);
        assert_eq!(early.economy.population_factor, 1.0);
        // In the projection year a 2 % population growth against the 0.6 % reference raises the
        // factor by (1.02 / 1.006)^0.5.
        let mut st = CountryState::new(&cfg, 1);
        at_year(&mut st, start);
        st.economy.last_population_year = start - 1;
        st.economy.last_population = 100.0;
        st.population = 102.0;
        step_population_link(&cfg, &mut st);
        let want = (1.02_f64 / 1.006).powf(cfg.rules.economy.population_elasticity);
        assert!((st.economy.population_factor - want).abs() < 1e-12);
        // The same year is not applied twice.
        st.population = 110.0;
        step_population_link(&cfg, &mut st);
        assert!((st.economy.population_factor - want).abs() < 1e-12);
        // The factor multiplies the potential; a shrinking population lowers it.
        let (base, factor) = potential_parts(&cfg, &st);
        let series = g.at(season_time(&st));
        assert!((base - series * want).abs() < 1e-9);
        assert_eq!(factor, 1.0);
        let mut shrink = st.clone();
        shrink.economy.population_factor = 0.8;
        let (base_shrink, _) = potential_parts(&cfg, &shrink);
        assert!(base_shrink < base * 0.81 && base_shrink > base * 0.79);
        // GDP per head is reported from GDP and the people.
        let s = SeasonSummary::calm(7e6);
        st.population = 7e6;
        let e = step_economy(&cfg, &st, &s, 0.0);
        assert!((e.gdp_per_head_eur - e.gdp_meur_year * 1.0e6 / 7e6).abs() < 1e-6);
        assert!((e.population_factor - want).abs() < 1e-12);
    }

    /// The public water-capital stock starts at the replacement value of the connected network,
    /// decays, grows with investment, and raises potential output after the projection start.
    #[test]
    fn water_capital_investment_raises_potential_after_the_projection() {
        let mut cfg = test_config();
        cfg.rules.water_capital.elasticity = 0.1;
        let g = cfg.gdp.as_ref().expect("series");
        let start = g.projection_start_year();
        let mut st = CountryState::new(&cfg, 1);
        at_year(&mut st, start - 1);
        let mut s = SeasonSummary::calm(7e6);
        s.costs.supply_connected = 3.0e6;
        step_water_capital(&cfg, &mut st, &s, 1000.0);
        let initial = 3.0e6 * cfg.rules.water_capital.initial_eur_per_person / 1.0e6;
        assert!((st.economy.water_capital_meur - (initial * 0.995 + 1000.0)).abs() < 1e-9);
        // Before the projection the factor stays 1.
        assert_eq!(st.economy.public_capital_factor, 1.0);
        // First projection year: the reference is the stock before this season's investment.
        let before = st.economy.water_capital_meur;
        at_year(&mut st, start);
        step_water_capital(&cfg, &mut st, &s, 1000.0);
        assert!((st.economy.capital_reference_meur - before).abs() < 1e-9);
        let want =
            (st.economy.water_capital_meur / before).powf(cfg.rules.water_capital.elasticity);
        assert!((st.economy.public_capital_factor - want).abs() < 1e-12);
        assert!(want > 1.0);
        // Without investment the stock decays and the factor falls.
        let mut idle = st.clone();
        at_year(&mut idle, start + 1);
        step_water_capital(&cfg, &mut idle, &s, 0.0);
        assert!(idle.economy.public_capital_factor < st.economy.public_capital_factor);
        // The factor multiplies the potential.
        let (base, _) = potential_parts(&cfg, &st);
        assert!((base - g.at(season_time(&st)) * want).abs() < 1e-9);
        // With the tables as they are the stock is counted and returns nothing of its own: works act through the floods and
        // shortages they avoid (`docs/research/work-economy.md`, section 8.1).
        let shipped = test_config();
        step_water_capital(&shipped, &mut st, &s, 1000.0);
        assert!(st.economy.water_capital_meur > before);
        assert_eq!(st.economy.public_capital_factor, 1.0);
    }

    /// The water of farming is irrigation. All of it missing stops the irrigated part of about 1 % of the output: less than the
    /// record lost with all crops in the drought of 2003 (0.119 % of GDP), and too little to last.
    #[test]
    fn missing_irrigation_is_no_loss_of_all_farming() {
        let cfg = test_config();
        let mut dry = SeasonSummary::calm(7e6);
        dry.delivered_m3[Sector::Agriculture as usize] = 0.0;
        let gap = output_gap(&cfg, &dry);
        assert!(gap > 0.0 && gap < 0.00119, "{gap}");
        let mut st = CountryState::new(&cfg, 1);
        at_year(&mut st, cfg.gdp.as_ref().unwrap().projection_start_year());
        crate::links::step_capital(&cfg, &mut st, 0.0, gap);
        assert_eq!(st.links.shortage_scar, 0.0);
    }

    /// Stress test of the sector sensitivities: the full-shortage output gap is bounded by the
    /// weighted sector shares, scales with the sensitivities, and a doubled stress still clamps
    /// the target gap.
    #[test]
    fn sector_sensitivity_stress_sweep_is_bounded() {
        let cfg = test_config();
        let mut full = SeasonSummary::calm(7e6);
        for &s in &Sector::ALL {
            full.delivered_m3[s as usize] = 0.0;
        }
        let base = output_gap(&cfg, &full);
        assert!((base - 0.255_144_9).abs() < 1e-12, "{base}");
        for scale in [0.5, 1.0, 2.0] {
            let mut c = cfg.clone();
            c.rules.economy.sensitivity_household *= scale;
            c.rules.economy.sensitivity_livestock *= scale;
            c.rules.economy.sensitivity_industry *= scale;
            c.rules.economy.sensitivity_energy *= scale;
            c.rules.economy.sensitivity_agriculture *= scale;
            let gap = output_gap(&c, &full);
            assert!((gap - base * scale).abs() < 1e-12, "{scale}: {gap}");
            assert!(gap > 0.0 && gap <= 1.0);
        }
        // Half the shortage gives half the gap; the step with an extra flood gap stays bounded.
        let mut half = full.clone();
        for &s in &Sector::ALL {
            half.delivered_m3[s as usize] = 0.5 * half.requested_m3[s as usize];
        }
        assert!((output_gap(&cfg, &half) - 0.5 * base).abs() < 1e-12);
        let st = CountryState::new(&cfg, 1);
        let e = step_economy(&cfg, &st, &full, 0.9);
        assert!(e.gdp_meur_year >= 0.0 && e.potential_meur_year > 0.0);
    }
}
