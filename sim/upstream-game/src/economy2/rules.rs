//! Rules of the economic model: `regions/common/economy2.toml` ([`Rules`]) and the layer of the country
//! `regions/<region>/economy2.toml` ([`CountryRules`]). Every value has a status and a source; nothing is a constant in the code.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::cycle::quarter_index;
use super::tables::StateInfo;

/// How a value is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Status {
    /// Computed from published statistics.
    #[serde(rename = "measured")]
    Measured,
    /// Taken from a cited publication.
    #[serde(rename = "published")]
    Published,
    /// A regression or calibration of this project.
    #[serde(rename = "estimated")]
    Estimated,
    /// Chosen; no evidence.
    /// A range of class C (`docs/design/feature-classes.md`).
    #[serde(rename = "range, untested")]
    Range,
    #[serde(rename = "game design")]
    GameDesign,
}

/// A value with its status and source.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sourced<T> {
    pub value: T,
    pub status: Status,
    pub source: String,
}

impl<T: Copy> Sourced<T> {
    pub fn get(&self) -> T {
        self.value
    }
}

/// Which results of the model the game uses after the record. Off: the figure is computed and reported only.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Couplings {
    /// Cycle, trend source, failures of firms and shocks move GDP and potential output.
    pub gdp: Sourced<bool>,
    /// The shock solver replaces the output gaps of floods and shortages (needs `gdp`).
    pub shocks: Sourced<bool>,
    /// Failures and entry of firms move the output of the cells and GDP (needs `gdp`).
    pub firms: Sourced<bool>,
    pub industrial_water: Sourced<bool>,
    /// The water that industry takes itself follows its output instead of the record's last year (`works.rs`; needs `[works_water]`).
    pub works_water: Sourced<bool>,
    /// The cooling water of power stations follows the steam generation (`works.rs`; needs `[works_water]`).
    pub works_cooling: Sourced<bool>,
    /// The electricity demand of the model replaces that of the energy record's trend in the hourly balance (`energy.rs`);
    /// without that balance it is only reported.
    pub electricity: Sourced<bool>,
    /// The levy of the water fund follows the simulated GDP (needs `gdp`; off: the GDP without this model).
    pub water_fund: Sourced<bool>,
    /// The recurring costs of the water fund follow wages, prices and the age of the networks (`costs.rs`).
    pub water_costs: Sourced<bool>,
    /// The player's own works follow the same prices (`work_costs.rs`; needs `water_costs`).
    pub work_costs: Sourced<bool>,
    /// Prices act on the firms, the interest rate and the confidence of the households.
    pub prices: Sourced<bool>,
    /// The net migration follows the simulated growth.
    pub migration: Sourced<bool>,
    /// The net migration follows the simulated employment instead of GDP (needs `migration`).
    pub employment: Sourced<bool>,
    /// Closed roads, railways and waterways stop deliveries and make them dearer (`transport/effect.rs`; needs the folder `transport/` of the
    /// package).
    pub transport: Sourced<bool>,
    /// Passenger travel on the same lines (`passengers/mod.rs`; needs `transport` and the folder `transport/passengers/` of the package).
    pub passengers: Sourced<bool>,
}

/// Source of the growth of potential output after the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrendSource {
    /// `gdp.csv` of the region as it is.
    GdpSeries,
    /// Potential growth of `trend.csv` (Ageing Report of the European Commission).
    AgeingReport,
}

/// Names of the firms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirmNames {
    Real,
    Generated,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CycleRules {
    pub gap_correction: Sourced<f64>,
    pub crises: Sourced<bool>,
    pub crisis_interval_years: Sourced<f64>,
    /// Quarters of the record that a crisis replays.
    pub crisis_quarters: Sourced<Vec<String>>,
    /// First and last quarter left out of the estimates.
    pub excluded_quarters: Sourced<(String, String)>,
    /// Share of the way back to the level of GDP that the level of a demand component takes in a quarter.
    pub structure_return: Sourced<f64>,
    pub fan_paths: Sourced<usize>,
}

/// Split of the national table over the states (used when the tables of a package are built).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitRules {
    pub location_quotient_exponent: Sourced<f64>,
    pub distance_exponent: Sourced<f64>,
    /// What spreads the trade between the states before the fit to supply and use (`trade.rs`).
    pub trade_prior: Sourced<TradePrior>,
    /// Exponents `[location quotient, distance]` by product or prefix that replace the two above.
    pub exponents: Sourced<BTreeMap<String, (f64, f64)>>,
    /// Products whose trade between the states follows the tonnes by road (`state_road.csv`), with their group of goods.
    pub freight: Sourced<BTreeMap<String, u8>>,
}

/// Prior of the trade between the states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradePrior {
    /// Supply over a power of the distance.
    Gravity,
    /// The shares of `state_trade.csv` of the inputs for the products that it covers, gravity for the others.
    Table,
    /// The radiation model.
    Radiation,
}

impl SplitRules {
    pub fn settings(&self) -> super::split::SplitSettings {
        super::split::SplitSettings {
            delta: self.location_quotient_exponent.get(),
            beta: self.distance_exponent.get(),
        }
    }

    /// The prior of the rules; `table` is the text of `state_trade.csv`, read only for [`TradePrior::Table`].
    pub fn prior(
        &self,
        table: impl FnOnce() -> Result<String, String>,
        codes: &[u32],
    ) -> Result<super::trade::Prior, String> {
        Ok(super::trade::Prior {
            exponents: self.exponents.value.clone(),
            table: match self.trade_prior.value {
                TradePrior::Table => Some(super::trade::Table::parse(&table()?, codes)?),
                _ => None,
            },
            radiation: self.trade_prior.value == TradePrior::Radiation,
            freight: BTreeMap::new(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateRules {
    /// Standard deviation of the yearly growth of a state against the country, percentage points.
    pub growth_deviation: Sourced<f64>,
    /// Share of the deviation of a state's level that disappears in a year.
    pub reversion_per_year: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShockRules {
    pub stock_days: Sourced<f64>,
    /// The stock follows the industry that holds it (`stock_days_by_product`), not `stock_days` for all.
    pub stock_by_product: Sourced<bool>,
    /// Days of stock of the inputs by prefix of the product of the industry ([`by_prefix`]); `stock_days` where none fits.
    pub stock_days_by_product: Sourced<BTreeMap<String, f64>>,
    /// The stock of a manufacturing industry is its stock of materials (`materials_days_by_product`); it goes before
    /// `stock_days_by_product`, and an industry without a figure keeps what the other rules give.
    pub stock_by_materials: Sourced<bool>,
    /// Days that the materials of an industry last, by prefix of its product ([`by_prefix`]).
    pub materials_days_by_product: Sourced<BTreeMap<String, f64>>,
    pub spare_capacity: Sourced<f64>,
    pub import_replacement: Sourced<f64>,
    pub supplier_change_per_week: Sourced<f64>,
    pub supplier_return_per_week: Sourced<f64>,
    pub stock_refill_weeks: Sourced<f64>,
    /// Smallest technical coefficient of a critical input.
    pub critical_share: Sourced<f64>,
    /// An input is critical for an industry only where analysts rate it so (`input_ratings`, at least `critical_rating`); an
    /// industry without ratings keeps the rule of the share alone.
    pub critical_by_rating: Sourced<bool>,
    /// Least rating of a critical input: 1 critical, 0.5 important.
    pub critical_rating: Sourced<f64>,
    /// Rating of the inputs of an industry, both by prefix of the product code: industry, then input. An input without a
    /// rating is not critical.
    pub input_ratings: Sourced<BTreeMap<String, BTreeMap<String, f64>>>,
    /// Share of a missing import that other sources replace (`foreign.rs`).
    pub foreign_replacement: Sourced<f64>,
    /// Section letters of products that can be stored.
    pub storable_sections: Sourced<String>,
    /// Products that cannot be stored although their section can.
    pub not_storable: Sourced<Vec<String>>,
    /// Share of the output that an industry loses without electricity and without water, by prefix of the product code ([`by_prefix`]).
    pub electricity_dependence: Sourced<BTreeMap<String, f64>>,
    pub water_dependence: Sourced<BTreeMap<String, f64>>,
}

/// Value of the longest key that `product` starts with; 0 without one.
pub fn by_prefix(table: &BTreeMap<String, f64>, product: &str) -> f64 {
    by_prefix_ref(table, product).copied().unwrap_or(0.0)
}

/// As [`by_prefix`] for any value.
pub fn by_prefix_ref<'a, T>(table: &'a BTreeMap<String, T>, product: &str) -> Option<&'a T> {
    table
        .iter()
        .filter(|(k, _)| product.starts_with(k.as_str()))
        .max_by_key(|(k, _)| k.len())
        .map(|(_, v)| v)
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FirmRules {
    pub names: Sourced<FirmNames>,
    pub sample_per_group: Sourced<usize>,
    /// Largest share of a named firm in the output of its cell, and of all named firms together.
    pub named_share_cap: Sourced<f64>,
    pub named_total_cap: Sourced<f64>,
    pub equity_threshold: Sourced<f64>,
    pub cash_threshold: Sourced<f64>,
    /// Loadings of equity, cash, bank debt and margin on the common quality of a firm.
    pub quality_loadings: Sourced<[f64; 4]>,
    /// Named firms start with at least the median equity and cash of their section.
    pub named_sound_start: Sourced<bool>,
    pub margin_persistence_year: Sourced<f64>,
    /// Labour cost that adjusts within the quarter, share of sales, and the bounds of the contribution margin.
    pub flexible_labour_share: Sourced<f64>,
    pub contribution_margin_bounds: Sourced<(f64, f64)>,
    pub interest_on_bank_debt: Sourced<f64>,
    pub profit_tax: Sourced<f64>,
    pub payout_share: Sourced<f64>,
    /// Share of a price rise of electricity that a firm cannot pass on.
    pub energy_cost_kept: Sourced<f64>,
    /// Share of the output of a failed firm that competitors take over in the same quarter, and the share of the remaining
    /// gap that closes in every later quarter.
    pub takeover_share: Sourced<f64>,
    pub recovery_per_quarter: Sourced<f64>,
    /// Birth rate: points per point of yearly GDP growth, and per point of the profit margin of the group.
    pub entry_per_growth: Sourced<f64>,
    pub entry_per_margin: Sourced<f64>,
    /// Output of a new firm over the mean of the group.
    pub entrant_size: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterRules {
    /// Weight of the products in the industrial water demand per unit of output; products not named have none.
    pub product_weights: Sourced<BTreeMap<String, f64>>,
    /// First trend of the water per unit of output by product, percent a year; products not named have `trend_others`.
    pub trend: Sourced<BTreeMap<String, f64>>,
    pub trend_others: Sourced<f64>,
    /// Standard deviation of the first trend between campaigns, percent a year, the same draw for all products.
    pub trend_spread: Sourced<f64>,
    /// Trend that the first one fades to, percent a year, and the years after which half of the difference is gone.
    pub long_run_trend: Sourced<f64>,
    pub half_life_years: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobRules {
    /// Employment per output in the long run (elasticity), and the share of the way taken in a quarter.
    pub elasticity: Sourced<f64>,
    pub adjustment_per_quarter: Sourced<f64>,
}

/// Prices (`prices.rs`). Lists run over the lags in quarters, the newest first.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceRules {
    /// Producer price on the unit cost, by prefix of the product code.
    pub pass_through: Sourced<BTreeMap<String, Vec<f64>>>,
    /// Consumer prices of food on producer and import prices of food, and the share of imports in them.
    pub food: Sourced<Vec<f64>>,
    pub food_import_share: Sourced<f64>,
    /// Consumer prices of energy on the electricity price and on the import prices of energy.
    pub energy_on_electricity: Sourced<Vec<f64>>,
    pub energy_on_imports: Sourced<Vec<f64>>,
    /// Consumer prices of goods on the import prices of goods.
    pub goods: Sourced<Vec<f64>>,
    /// Prices of services and wages on the mean inflation of the past year.
    pub services_on_consumer_prices: Sourced<f64>,
    pub wage_indexation: Sourced<f64>,
    /// Import prices of energy: persistence of the change and return of the level; goods: on those of energy, return.
    pub energy_persistence: Sourced<f64>,
    pub energy_return: Sourced<f64>,
    pub goods_on_energy: Sourced<Vec<f64>>,
    pub goods_return: Sourced<f64>,
    /// Points of the interest rate a quarter per percent a quarter of inflation.
    pub interest_on_inflation: Sourced<f64>,
    /// Tens of points of the confidence of the households per percent a quarter of inflation.
    pub confidence_on_inflation: Sourced<f64>,
    /// Percent of the consumption per percent of the real wage.
    pub consumption_on_real_wage: Sourced<f64>,
    /// Share of the cost not covered by prices that disappears in a quarter by other savings or prices.
    pub squeeze_return: Sourced<f64>,
}

/// Shares of the running cost of water utilities; the rest is electricity.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunningShares {
    pub staff: f64,
    pub contractors: f64,
    pub materials: f64,
}

/// Cost of the public networks (`costs.rs`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterCostRules {
    pub running_shares: Sourced<RunningShares>,
    /// Percent of the real wage per percent of potential output per head.
    pub wage_on_productivity: Sourced<f64>,
    /// Percent of the real price of construction per percent of the real wage.
    pub construction_on_wage: Sourced<f64>,
    /// Trend of the real price of goods, percent a year.
    pub materials_trend: Sourced<f64>,
    /// Fall of the running cost that the prices do not explain, percent a year.
    pub efficiency: Sourced<f64>,
    /// Share of staff in the cost of administration, gauges and research; the rest is materials.
    pub office_staff_share: Sourced<f64>,
    /// Mean life of water mains and of sewers, years, and its standard deviation as a share of it.
    pub supply_life_years: Sourced<f64>,
    pub sewer_life_years: Sourced<f64>,
    pub life_spread: Sourced<f64>,
}

/// What the works of the player are made of, by the id of `projects.toml`; a work without an entry has the share 0.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkCostRules {
    /// Share of machines and equipment in the cost of building; the rest is building work.
    pub equipment_share: BTreeMap<String, Sourced<f64>>,
    /// Share of electricity in the cost of operation, without maintenance.
    pub electricity_share: BTreeMap<String, Sourced<f64>>,
}

/// `regions/common/economy2.toml`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub couplings: Couplings,
    pub trend_source: Sourced<TrendSource>,
    pub cycle: CycleRules,
    pub split: SplitRules,
    pub states: StateRules,
    pub shocks: ShockRules,
    pub prices: PriceRules,
    pub firms: FirmRules,
    pub water: WaterRules,
    #[serde(default)]
    pub works_water: Option<super::works::WorksWaterRules>,
    pub jobs: JobRules,
    pub water_costs: WaterCostRules,
    pub work_costs: WorkCostRules,
    pub foreign: super::foreign::ForeignRules,
    pub chains: super::chains::ChainRules,
}

/// Firm demography of a section.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionRules {
    /// Insolvencies per year in normal times, percent of the firms.
    pub insolvency_rate: f64,
    /// Births per year, percent of the firms.
    pub birth_rate: f64,
    /// Share of missing equity and cash that owners and banks restore in a quarter.
    pub refill: f64,
}

/// People on the public water supply and on the sewers in a year, million.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct NetworkRow(pub i32, pub f64, pub f64);

/// Parts of generated firm names.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameParts {
    pub first: Vec<String>,
    pub second: Vec<String>,
    /// Word for the business by section letter, and for the sections without one.
    pub words: BTreeMap<String, String>,
    pub other_word: String,
    pub legal_form: String,
}

/// `regions/<region>/economy2.toml`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountryRules {
    /// Switch of the whole model.
    pub enabled: bool,
    /// The synthetic firm network as one switch: `chains.enabled`, `chains.share_by_link` and `chains.slow_links` on.
    #[serde(default)]
    pub firm_network: bool,
    /// Rules of the common table that the country replaces (same layout, any part of it).
    #[serde(default)]
    pub replace: toml::Table,
    /// Year of the accounts behind the tables of industries, states, trade and firms; earlier years show no figures of them.
    pub structure_year: Sourced<i32>,
    pub sections: Sourced<BTreeMap<String, SectionRules>>,
    /// Growth of the public networks, for their age; without it the renewal keeps its share.
    #[serde(default)]
    pub networks: Option<Sourced<Vec<NetworkRow>>>,
    /// Irrigated share of the farming by code of the state: what a shortage of irrigation water can close.
    pub irrigated_farming: Sourced<BTreeMap<String, f64>>,
    pub names: NameParts,
}

impl CountryRules {
    /// [`Self::irrigated_farming`] in the order of the states.
    pub fn irrigated(&self, states: &[StateInfo]) -> Result<Vec<f64>, String> {
        states
            .iter()
            .map(|s| {
                self.irrigated_farming
                    .value
                    .get(&s.code.to_string())
                    .copied()
                    .filter(|x| (0.0..=1.0).contains(x))
                    .ok_or(format!(
                        "economy2.toml: irrigated_farming needs a share from 0 to 1 for {} ({})",
                        s.name, s.code
                    ))
            })
            .collect()
    }
}

fn merge(base: &mut toml::Table, layer: &toml::Table) {
    for (k, v) in layer {
        match (base.get_mut(k), v) {
            // A sourced value is replaced as a whole.
            (Some(toml::Value::Table(b)), toml::Value::Table(l)) if !l.contains_key("value") => {
                merge(b, l);
            }
            _ => {
                base.insert(k.clone(), v.clone());
            }
        }
    }
}

/// Reads both tables; `None` when the region has none. The common rules hold the replacements of the country.
pub fn parse(common: &str, region: &str) -> Result<Option<(Rules, CountryRules)>, String> {
    if common.trim().is_empty() || region.trim().is_empty() {
        return Ok(None);
    }
    let country: CountryRules =
        toml::from_str(region).map_err(|e| format!("economy2.toml of the region: {e}"))?;
    let mut table: toml::Table =
        toml::from_str(common).map_err(|e| format!("economy2.toml: {e}"))?;
    merge(&mut table, &country.replace);
    no_empty_source("", &table)?;
    let mut rules: Rules = table
        .try_into()
        .map_err(|e| format!("economy2.toml: {e}"))?;
    if country.firm_network {
        let c = &mut rules.chains;
        for switch in [
            &mut c.enabled,
            &mut c.share_by_link,
            &mut c.slow_links,
            &mut c.capacity_bound,
        ] {
            switch.value = true;
        }
    }
    if country.sections.source.trim().is_empty() {
        return Err("economy2.toml: sections without a source".into());
    }
    if country.irrigated_farming.source.trim().is_empty() {
        return Err("economy2.toml: irrigated_farming without a source".into());
    }
    check(&rules)?;
    if let Some(n) = &country.networks
        && (n.source.trim().is_empty()
            || n.value.is_empty()
            || n.value.windows(2).any(|w| w[0].0 >= w[1].0)
            || n.value.iter().any(|r| r.1 < 0.0 || r.2 < 0.0))
    {
        return Err("economy2.toml: networks need a source and rows by rising year".into());
    }
    Ok(Some((rules, country)))
}

fn no_empty_source(path: &str, t: &toml::Table) -> Result<(), String> {
    for (k, v) in t {
        if let toml::Value::Table(t) = v {
            if t.contains_key("value")
                && t.get("source")
                    .and_then(|s| s.as_str())
                    .is_none_or(|s| s.trim().is_empty())
            {
                return Err(format!("economy2.toml: {path}{k} without a source"));
            }
            no_empty_source(&format!("{path}{k}."), t)?;
        }
    }
    Ok(())
}

fn check(r: &Rules) -> Result<(), String> {
    let bad = |what: &str| Err(format!("economy2.toml: bad value of {what}"));
    let share = |x: f64| (0.0..=1.0).contains(&x);
    let (c, s, f) = (&r.cycle, &r.shocks, &r.firms);
    for (name, x) in [
        ("cycle.gap_correction", c.gap_correction.value),
        ("cycle.structure_return", c.structure_return.value),
        (
            "states.reversion_per_year",
            r.states.reversion_per_year.value,
        ),
        ("shocks.spare_capacity", s.spare_capacity.value),
        ("shocks.import_replacement", s.import_replacement.value),
        ("shocks.foreign_replacement", s.foreign_replacement.value),
        ("foreign.event_share", r.foreign.event_share.value),
        ("chains.supplier_share", r.chains.supplier_share.value),
        ("chains.cell_cap", r.chains.cell_cap.value),
        ("chains.least_closure", r.chains.least_closure.value),
        ("chains.share_alpha", r.chains.share_alpha.value),
        ("chains.share_beta", r.chains.share_beta.value),
        (
            "chains.link_change_per_week",
            r.chains.link_change_per_week.value,
        ),
        (
            "shocks.supplier_change_per_week",
            s.supplier_change_per_week.value,
        ),
        (
            "shocks.supplier_return_per_week",
            s.supplier_return_per_week.value,
        ),
        ("firms.named_share_cap", f.named_share_cap.value),
        ("firms.named_total_cap", f.named_total_cap.value),
        (
            "firms.margin_persistence_year",
            f.margin_persistence_year.value,
        ),
        ("firms.payout_share", f.payout_share.value),
        ("firms.profit_tax", f.profit_tax.value),
        ("firms.energy_cost_kept", f.energy_cost_kept.value),
        ("firms.takeover_share", f.takeover_share.value),
        ("firms.recovery_per_quarter", f.recovery_per_quarter.value),
        (
            "jobs.adjustment_per_quarter",
            r.jobs.adjustment_per_quarter.value,
        ),
    ] {
        if !share(x) {
            return bad(name);
        }
    }
    if c.crisis_interval_years.value <= 0.25 {
        return bad("cycle.crisis_interval_years");
    }
    if c.crisis_quarters
        .value
        .iter()
        .any(|q| quarter_index(q).is_none())
    {
        return bad("cycle.crisis_quarters");
    }
    if quarter_index(&c.excluded_quarters.value.0).is_none()
        || quarter_index(&c.excluded_quarters.value.1).is_none()
    {
        return bad("cycle.excluded_quarters");
    }
    if s.stock_days.value < 0.0
        || s.stock_refill_weeks.value < 1.0
        || s.stock_days_by_product.value.values().any(|x| *x < 0.0)
        || s.materials_days_by_product.value.values().any(|x| *x < 0.0)
        || !(0.0..=1.0).contains(&s.critical_rating.value)
        || s.critical_rating.value == 0.0
        || s.input_ratings
            .value
            .values()
            .flat_map(BTreeMap::values)
            .any(|x| !(0.0..=1.0).contains(x))
    {
        return bad("shocks");
    }
    if [&s.electricity_dependence, &s.water_dependence]
        .iter()
        .any(|d| d.value.values().any(|x| !(0.0..=1.0).contains(x)))
    {
        return bad("shocks.dependence");
    }
    let w = &r.work_costs;
    if [&w.equipment_share, &w.electricity_share]
        .iter()
        .any(|t| t.values().any(|x| !share(x.value)))
    {
        return bad("work_costs");
    }
    let p = &r.prices;
    if p.pass_through.value.values().any(|w| w.len() > 3)
        || [&p.food, &p.energy_on_electricity, &p.energy_on_imports, &p.goods, &p.goods_on_energy]
            .iter()
            .any(|w| w.value.len() > 6)
        || [&p.energy_return, &p.goods_return, &p.squeeze_return, &p.food_import_share]
            .iter()
            .any(|x| !share(x.value))
        || !(0.0..1.0).contains(&p.energy_persistence.value)
        // Wages and services that follow consumer prices more than one to one have no stable inflation.
        || !(0.0..=1.0).contains(&p.wage_indexation.value)
        || !(0.0..1.0).contains(&p.services_on_consumer_prices.value)
    {
        return bad("prices");
    }
    if s.spare_capacity.value < 0.01 && !s.not_storable.value.is_empty() {
        // Without a margin the rounding of the tables grows in the inputs that cannot be stored (`shock.rs`).
        return bad("shocks.spare_capacity");
    }
    let w = &r.water_costs;
    let shares = &w.running_shares.value;
    if [
        shares.staff,
        shares.contractors,
        shares.materials,
        w.office_staff_share.value,
        w.life_spread.value,
    ]
    .iter()
    .any(|x| !share(*x))
        || shares.staff + shares.contractors + shares.materials <= 0.0
        || w.supply_life_years.value < 5.0
        || w.sewer_life_years.value < 5.0
    {
        return bad("water_costs");
    }
    if f.quality_loadings.value.iter().any(|x| x.abs() > 1.0) || f.sample_per_group.value == 0 {
        return bad("firms");
    }
    Ok(())
}

impl Rules {
    /// Excluded quarters as indices.
    pub fn excluded(&self) -> (i32, i32) {
        let q = &self.cycle.excluded_quarters.value;
        (
            quarter_index(&q.0).unwrap_or(0),
            quarter_index(&q.1).unwrap_or(-1),
        )
    }

    /// Chance of a crisis in a quarter; 0 with the crises off.
    pub fn crisis_chance(&self) -> f64 {
        if self.cycle.crises.value {
            0.25 / self.cycle.crisis_interval_years.value
        } else {
            0.0
        }
    }
}
