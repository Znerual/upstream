//! Economy of the country and its cycle: 64 products in the federal states, demand driven by confidence and the euro area, supply
//! shocks, firms with balance sheets (`docs/modules/economy.md`).
//!
//! **When it runs.** In every new run of a region whose `economy2.toml` enables it, unless the player switched it off
//! (`modes::RunSetup::economy`) or the package has no folder `economy/`. Without it nothing of the game changes. In the years of the record and of the official forecast it runs as a shadow: it is computed and
//! reported, the game keeps the GDP series. From the first year of the projection of `gdp.csv` on, the couplings of the rules
//! table apply, each with its own switch.
//!
//! Order of a season ([`step`]): business cycle ([`cycle`]), levels of the demand components, output of the cells, deviations
//! of the states, losses of closed capacity ([`shock`]), firms ([`firms`]), employment, water and electricity. [`apply`] then
//! puts the results on the GDP step of `economy.rs`.
//!
//! The path of a campaign is one of many: it depends on the seed of the campaign, and [`Model::fan`] shows the spread. In the
//! backtest the model does not beat an autoregression (`docs/modules/economy.md`, section 7), so no single path is a forecast.

pub mod causes;
pub mod chain_view;
pub mod chains;
pub mod costs;
pub mod csv;
pub mod cycle;
pub mod effect;
pub mod estimate;
pub mod firms;
pub mod foreign;
pub mod longrun;
pub mod partners;
pub mod passengers;
pub mod price_fit;
pub mod prices;
pub mod regional;
pub mod rules;
pub mod shock;
pub mod split;
pub mod tables;
#[cfg(test)]
pub(crate) mod tests;
pub mod trade;
pub mod trade_view;
pub mod transport;
pub mod view;
pub mod water;
pub mod work_costs;
pub mod works;

use std::path::Path;
use std::sync::Arc;

use crate::data::{Config, PolicyDef, PolicyKind};
use crate::economy::EconomyStep;
use crate::mandatory::FloodDamage;
use crate::rng;
use crate::state::{CountryState, SEASONS_PER_YEAR};
use crate::summary::SeasonSummary;
use cycle::{Cycle, CycleState, GAP, GDP};
use firms::{Conditions, FirmState, Firms};
use passengers::Passengers;
use passengers::Weather;
use passengers::condition::Damage;
use passengers::holders_only::{self, HoldersOnly};
use passengers::rules::PassengerRules;
use passengers::state_tickets::StateTickets;
use passengers::tickets::{Step, Tickets};
use prices::{Drivers, PriceState, Prices};
use rules::{CountryRules, FirmNames, NameParts, Rules, TrendSource};
use shock::{Baseline, CAUSES, Disturbance, INPUT, Loss, Outage, ShockState, WEEKS};
use tables::Tables;
use transport::Transport;
use transport::closures::{Cause, ClosureState};
use transport::effect::{Effect, TransportReport};
use transport::rules::TransportRules;
use upstream_sim::water_use::allocate::Sector;

/// Mixed into the seed of the campaign, so that the model draws from a stream of its own.
const STREAM: u64 = 0x45C0_4011_2026_1223;

/// Last year of the table of the renewal; its value holds after it.
const LAST_YEAR: i32 = 2150;

/// The rules, once read; the tables follow with the package.
#[derive(Clone, Debug)]
pub struct Economy2 {
    pub rules: Rules,
    pub country: CountryRules,
    /// Need for renewal of the public networks by year, also used without the model.
    pub renewal: costs::Renewal,
    /// Rules of the transport links (`transport.toml`); read only with the coupling `transport`.
    pub transport: Option<TransportRules>,
    /// Renewal works on the main roads (`transport_works.toml` of the region), shown only; `None` without them or with their switch off.
    pub works: Option<transport::works::WorksRules>,
    /// Rules of the passenger travel (`passengers.toml`); read only with the couplings `transport` and `passengers`.
    pub passengers: Option<PassengerRules>,
    /// The same rules for the tickets without the travel (`holders.enabled`); `None` with the coupling `passengers`.
    pub holders: Option<PassengerRules>,
    /// `None` until a package with `economy/` is loaded, and always when the region or the run does not want the model.
    pub model: Option<Arc<Model>>,
}

/// What keeps the model out of a run that asked for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// The package has no folder `economy/` (a small catchment, an older package).
    NoTables,
    /// The tables of the package do not fit the rules.
    Unreadable,
    /// The model runs, but the package has no folder `transport/`: closed roads and railways do not act on it.
    NoTransport,
}

impl Missing {
    /// One sentence for the player.
    pub fn text(&self) -> &'static str {
        match self {
            Self::NoTables => {
                "This map has no tables of the economy, so this game runs without the economic model."
            }
            Self::Unreadable => {
                "The economy tables of this map cannot be read, so this game runs without the economic model."
            }
            Self::NoTransport => {
                "This map has no tables of roads, railways and rivers for freight, so closed lines cost the economy nothing in this game."
            }
        }
    }
}

/// Rules, tables and everything derived from them once.
#[derive(Debug)]
pub struct Model {
    pub rules: Rules,
    pub tables: Tables,
    pub cycle: Cycle,
    pub firms: Firms,
    pub baseline: Baseline,
    /// `None` for a package without `prices.csv`.
    pub prices: Option<Prices>,
    names: NameParts,
    /// Irrigated share of the farming of every state.
    irrigated: Vec<f64>,
    /// Value added of every cell embodied in a component of final demand, share of the country's value added.
    embodied: [Vec<f64>; 5],
    /// Share of a cell in the value added.
    pub weight: Vec<f64>,
    /// Weight of a cell in industrial water and in electricity use; the rest of the electricity follows consumption.
    water: Vec<f64>,
    electricity: Vec<f64>,
    electricity_homes: f64,
    /// The firm network of the last seed (`chains.rs`).
    network: chains::Cache,
    /// `None` without the coupling `transport` and for a package without the folder `transport/`.
    pub transport: Option<Effect>,
    /// `None` without the coupling `passengers` and for a package without the folder `transport/passengers/`.
    pub passengers: Option<Passengers>,
    /// The flat-rate tickets without the travel; `None` with the coupling `passengers`, without `holders.enabled`, and for a package without their
    /// record.
    pub holders: Option<HoldersOnly>,
}

/// The flat-rate tickets of a game, with or without the travel of persons.
#[derive(Clone, Copy, Debug)]
pub struct TicketModel<'a> {
    pub rules: &'a PassengerRules,
    pub tickets: &'a Tickets,
    pub states: Option<&'a StateTickets>,
}

impl<'a> TicketModel<'a> {
    /// The recorded prices behind a law on a ticket; `None` for any other law.
    pub fn record(&self, def: &PolicyDef) -> Option<&'a [Step]> {
        match def.kind {
            PolicyKind::NationalTicket => Some(&self.tickets.record),
            PolicyKind::StateTicket => {
                let area = self
                    .states?
                    .areas
                    .iter()
                    .find(|a| Some(a.state) == def.state);
                area.map(|a| a.record.as_slice())
            }
            _ => None,
        }
    }
}

fn one() -> f64 {
    1.0
}

/// What persists between seasons (`CountryState::economy2`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct State {
    rng: u64,
    pub cycle: CycleState,
    /// Levels of consumption, investment, government, exports and the rest against their trends, percent.
    pub levels: [f64; 5],
    /// Euro-area GDP against its trend, percent.
    pub area_level: f64,
    /// Output of the groups of trade partners against the euro area, percent, in the order of `Tables::partners`.
    #[serde(default)]
    pub partners: Vec<f64>,
    /// The couplings apply (projection years).
    pub active: bool,
    /// Part of the gap at the start of the projection that the official forecast already contains, percent.
    offset: f64,
    /// Potential output against the GDP series, logarithm.
    trend: f64,
    /// Deviation of the states, logarithm.
    pub states: Vec<f64>,
    /// Year of the record whose differences between the states apply in this year (index of `Tables::state_shocks`).
    #[serde(default)]
    state_year: Option<usize>,
    shock: Option<ShockState>,
    #[serde(default)]
    pub prices: PriceState,
    pub firms: FirmState,
    /// Employment of the cells against its trend, share.
    pub jobs: Vec<f64>,
    /// Industrial output with its water intensity against the start of the projection.
    pub water_factor: f64,
    /// Own water of industry and of power stations if it followed output and generation, against the start ([`works`]).
    #[serde(default = "works_start")]
    pub works_shadow: works::Factors,
    /// The cooling water follows the generation. Campaigns saved before the link existed keep `false`.
    #[serde(default)]
    works_cooling: bool,
    /// Place of the campaign in the spread of the water trends (standard normal).
    #[serde(default)]
    water_luck: f64,
    /// Seed of the choices that only name somebody.
    #[serde(default)]
    names_seed: u64,
    /// Electricity demand of the hourly balance in the next season against that of the energy record's trend.
    #[serde(default = "one")]
    pub electricity_factor: f64,
    #[serde(default)]
    pub costs: costs::CostState,
    /// Failed firms that the network follows (`chains.rs`).
    #[serde(default)]
    pub chains: chains::ChainState,
    /// Seeded closures of imports (`foreign.rs`).
    #[serde(default)]
    pub foreign: foreign::EventState,
    /// Closed transport links (`transport/closures.rs`); absent from the save without them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<ClosureState>,
    /// Passenger travel (`passengers/mod.rs`); absent from the save without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passengers: Option<passengers::State>,
    /// Holders of the tickets in a game without the travel; absent from the save without them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holders: Option<holders_only::State>,
    /// Factors contained in the GDP and the potential of the last season.
    applied_gdp: f64,
    applied_potential: f64,
    /// Logarithm of the GDP factor and employment deviation of the last five seasons, oldest first.
    recent: Vec<(f64, f64)>,
}

/// A firm that failed in the season. The event is simulated, also for a real name.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FailedFirm {
    pub name: String,
    /// The name is generated, not that of a real firm.
    pub fictional: bool,
    pub product: String,
    pub state: String,
    /// Share of the output of its cell.
    pub share: f64,
}

/// Results of a season, for the turn result and the views.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Report {
    pub quarter: String,
    /// False: shadow of the record, nothing of the game changed.
    pub active: bool,
    /// Output gap of the cycle, percent, and GDP growth of the model in the quarter, percent.
    pub gap: f64,
    pub growth: f64,
    /// Growth of the quarter in the national accounts, percent (record years with quarterly accounts).
    pub record_growth: Option<f64>,
    pub crisis: bool,
    pub industry_confidence: f64,
    pub consumer_confidence: f64,
    /// Against normal times, percentage points.
    pub interest: f64,
    pub unemployment: f64,
    /// Factors on the GDP of the season: all together; the parts of the losses and of the firms.
    pub gdp_factor: f64,
    pub potential_factor: f64,
    pub shock_direct: f64,
    pub shock_loss: f64,
    pub firm_effect: f64,
    /// Prices against normal inflation, percent; `None` without the price model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prices: Option<PriceReport>,
    /// Causes of the losses, only in seasons with some.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub losses: Option<Losses>,
    /// Closed transport links, only in seasons with some.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<TransportReport>,
    /// Passenger travel; absent without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passengers: Option<passengers::Report>,
    /// Holders of the tickets in a game without the travel; absent without them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holders: Option<holders_only::Report>,
    /// Output of every cell against its trend, share (`state * products + product`).
    pub cells: Vec<f64>,
    /// Value added of every state, million EUR a year.
    pub state_value_added: Vec<f64>,
    /// Employed persons by state.
    pub state_jobs: Vec<f64>,
    /// Insolvencies and births by section, percent of the firms a year.
    pub insolvencies: Vec<(char, f64)>,
    pub births: Vec<(char, f64)>,
    pub failed: Vec<FailedFirm>,
    pub water_factor: f64,
    /// Electricity demand of the season, GWh, and its factor against the energy record's trend.
    pub electricity_gwh: f64,
    pub electricity_factor: f64,
    /// Euro-area output against its trend, factor: the revenue index of the companies abroad.
    pub area_factor: f64,
    /// The same for the groups of `Tables::partners`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub partners: Vec<f64>,
    /// Growth above the reference for the approval and for the net migration (projection years).
    pub growth_dev: Option<f64>,
    pub migration_growth_dev: Option<f64>,
    /// GDP that the levy of the water fund is taken from, million EUR a year (projection years).
    pub fund_gdp: Option<f64>,
    /// Cost levels of the water fund (projection years, coupling `water_costs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water_costs: Option<costs::WaterCosts>,
}

impl State {
    /// Seed of the renewal works that the windows show (`transport/works.rs`).
    pub fn works_seed(&self) -> u64 {
        self.names_seed.rotate_left(23)
    }

    /// Draws of the cycle from here on from another stream (a trial run must not show the luck of the campaign).
    /// Transport links that are closed now stay closed as long as they do in the campaign; the next ones are drawn anew.
    pub fn reseed(&mut self, seed: u64) {
        self.rng = seed ^ STREAM;
        // Without the links in the game the next season takes the empty state out again.
        self.transport
            .get_or_insert_default()
            .reseed(seed ^ STREAM.rotate_left(41));
        if let Some(p) = &mut self.passengers {
            p.reseed(seed ^ STREAM.rotate_left(13));
        }
    }
}

/// Prices of a season against a path with normal inflation, percent.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PriceReport {
    /// Consumer price level, and inflation of the last four quarters above normal, percentage points.
    pub consumer: f64,
    pub inflation: f64,
    pub wage: f64,
    pub real_wage: f64,
    /// Import price of energy and mean producer price of goods.
    pub import_energy: f64,
    pub producer: f64,
}

/// The losses of a season by cell and cause (`shock.rs`), million EUR in the size of the
/// economy of the season. Small ones are added up in the rests, so that the
/// sums hold.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Losses {
    pub direct_meur: f64,
    pub total_meur: f64,
    /// Cells (`state * products + product`) by falling loss, with their causes (`shock::FLOOD` and following).
    #[serde(with = "causes::cells")]
    pub cells: Vec<(usize, [f64; CAUSES])>,
    #[serde(with = "causes")]
    pub rest: [f64; CAUSES],
    /// Loss of a cell by missing deliveries of another, `(cell, supplier, million EUR)`, by falling loss.
    pub links: Vec<(usize, usize, f64)>,
    pub rest_links: f64,
    /// Of the missing deliveries, those of a failed firm: `(cell, node of the firm network, million EUR)` (`chains.rs`).
    #[serde(default)]
    pub firms: Vec<(usize, usize, f64)>,
    /// Share of the output of the season that a customer with a link to a failed firm loses: `(node, share)` (`chains.rs`).
    #[serde(default)]
    pub customers: Vec<(usize, f64)>,
    /// Loss of a cell by imports that did not arrive, `(cell, product, million EUR)`, by falling loss (`foreign.rs`). Not
    /// written when empty, so a save without closed imports is that of before the field.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<(usize, usize, f64)>,
}

/// Cells and links that [`Losses`] names, and the least part of the sum of all losses that is worth a name.
const LOSS_CELLS: usize = 200;
const LOSS_LINKS: usize = 400;
const LOSS_SHARE: f64 = 1e-4;

impl Losses {
    /// `None` when nothing is lost. `scale` is the economy of the year over that of the table.
    pub fn new(loss: &Loss, scale: f64) -> Option<Self> {
        let size = |p: &[f64; CAUSES]| p.iter().map(|x| x.abs()).sum::<f64>();
        let all: f64 = loss.parts.iter().map(size).sum();
        if all <= 0.0 {
            return None;
        }
        let mut out = Self {
            direct_meur: loss.direct_meur,
            total_meur: loss.total_meur,
            ..Self::default()
        };
        let mut cells: Vec<_> = loss.parts.iter().copied().enumerate().collect();
        cells.sort_by(|a, b| {
            let sum = |p: &[f64; CAUSES]| p.iter().sum::<f64>();
            sum(&b.1).total_cmp(&sum(&a.1)).then(a.0.cmp(&b.0))
        });
        for (cell, parts) in cells {
            if out.cells.len() < LOSS_CELLS && size(&parts) >= LOSS_SHARE * all {
                out.cells.push((cell, parts));
            } else {
                out.rest.iter_mut().zip(parts).for_each(|(r, p)| *r += p);
            }
        }
        let mut links: Vec<_> = loss.links.iter().map(|((c, s), x)| (*c, *s, *x)).collect();
        links.sort_by(|a, b| b.2.total_cmp(&a.2).then((a.0, a.1).cmp(&(b.0, b.1))));
        for l in links {
            if out.links.len() < LOSS_LINKS && l.2 >= LOSS_SHARE * all {
                out.links.push(l);
            } else {
                out.rest_links += l.2;
            }
        }
        out.firms = loss
            .firms
            .iter()
            .filter(|x| *x.1 >= LOSS_SHARE * all)
            .map(|((c, node), x)| (*c, *node, x * scale))
            .collect();
        out.customers = loss.customers.iter().map(|(k, x)| (*k, *x)).collect();
        out.imports = loss
            .imports
            .iter()
            .filter(|x| *x.1 >= LOSS_SHARE * all)
            .map(|((c, i), x)| (*c, *i, x * scale))
            .collect();
        out.imports
            .sort_by(|a, b| b.2.total_cmp(&a.2).then((a.0, a.1).cmp(&(b.0, b.1))));
        out.imports.truncate(LOSS_LINKS);
        out.direct_meur *= scale;
        out.total_meur *= scale;
        let parts = out.cells.iter_mut().flat_map(|c| c.1.iter_mut());
        parts
            .chain(&mut out.rest)
            .chain(out.links.iter_mut().map(|l| &mut l.2))
            .for_each(|x| *x *= scale);
        out.rest_links *= scale;
        Some(out)
    }

    /// Causes of all cells together.
    pub fn causes(&self) -> [f64; CAUSES] {
        let mut sum = self.rest;
        for (_, p) in &self.cells {
            sum.iter_mut().zip(p).for_each(|(s, x)| *s += x);
        }
        sum
    }

    /// Suppliers whose missing deliveries cost the cell most, and what they do not explain.
    pub fn suppliers(&self, cell: usize) -> (Vec<(usize, f64)>, f64) {
        let list: Vec<(usize, f64)> = self
            .links
            .iter()
            .filter(|l| l.0 == cell)
            .map(|l| (l.1, l.2))
            .collect();
        let whole = self
            .cells
            .iter()
            .find(|c| c.0 == cell)
            .map_or(0.0, |c| c.1[INPUT]);
        let rest = whole - list.iter().map(|l| l.1).sum::<f64>();
        (list, rest)
    }
}

/// One year of the fan: quantiles of GDP over its trend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FanYear {
    pub year: i32,
    pub p05: f64,
    pub p25: f64,
    pub p50: f64,
    pub p75: f64,
    pub p95: f64,
}

/// Paths of the cycle for the fan: gap by quarter.
pub type Paths = Vec<Vec<f64>>;

impl Economy2 {
    /// Reads the rules of the common tables and of the region; `None` without them.
    pub fn parse(common: &str, region: &str) -> Result<Option<Self>, String> {
        Ok(rules::parse(common, region)?.map(|(rules, country)| {
            let renewal = country
                .networks
                .as_ref()
                .map_or_else(costs::Renewal::default, |n| {
                    costs::Renewal::new(&n.value, &rules.water_costs, LAST_YEAR)
                });
            Self {
                rules,
                country,
                renewal,
                transport: None,
                works: None,
                passengers: None,
                holders: None,
                model: None,
            }
        }))
    }

    /// Reads the rules of the transport links when the coupling `transport` is on (empty text = none).
    pub fn with_transport(mut self, common: &str) -> Result<Self, String> {
        if self.rules.couplings.transport.get() && !common.is_empty() {
            self.transport = Some(transport::rules::parse(common)?);
        }
        Ok(self)
    }

    /// Reads the rules of the renewal works on the main roads of a region when the coupling `transport` is on (empty text = none).
    pub fn with_works(mut self, region: &str) -> Result<Self, String> {
        if self.transport.is_some() {
            self.works = transport::works::parse(region)?;
        }
        Ok(self)
    }

    /// Reads the rules of the passenger travel when the couplings `transport` and `passengers` are on, else those of the tickets alone (empty
    /// text = none).
    pub fn with_passengers(mut self, common: &str) -> Result<Self, String> {
        if self.transport.is_some() && self.rules.couplings.passengers.get() && !common.is_empty() {
            self.passengers = Some(passengers::rules::parse(common)?);
        } else if !common.is_empty() {
            let rules = passengers::rules::parse(common)?;
            self.holders = rules.holders.enabled.then_some(rules);
        }
        Ok(self)
    }

    /// Loads the tables of a package when the region enables the model, with those of the transport links when their coupling is
    /// on. Gives the reason when the package has none; tables that do not fit are an error.
    pub fn attach(&mut self, package_dir: &Path) -> Result<Option<Missing>, String> {
        self.model = None;
        let dir = package_dir.join("economy");
        if !self.country.enabled {
            return Ok(None);
        }
        if !dir.is_dir() {
            return Ok(Some(Missing::NoTables));
        }
        let mut model = Tables::load(&dir)
            .and_then(|t| Model::new(&self.rules, &self.country, t))
            .map_err(|e| format!("economy: {e}"))?;
        let links = package_dir.join("transport");
        let mut missing = None;
        if let Some(rules) = &self.transport {
            if links.is_dir() {
                Transport::load(&links, rules.clone())
                    .and_then(|t| model.join_transport(t))
                    .map_err(|e| format!("transport: {e}"))?;
                // A package without these tables plays without passenger travel.
                if let (Some(rules), Some(t)) = (&self.passengers, &model.transport)
                    && links.join("passengers").is_dir()
                {
                    let p = Passengers::load(&links, &t.transport.graph, rules.clone())?;
                    model.passengers = Some(p);
                }
            } else {
                missing = Some(Missing::NoTransport);
            }
        }
        if let Some(rules) = &self.holders {
            model.holders =
                HoldersOnly::load(&links, rules).map_err(|e| format!("transport: {e}"))?;
        }
        self.model = Some(Arc::new(model));
        Ok(missing)
    }
}

/// The model of a game that runs it.
pub fn model(cfg: &Config) -> Option<&Arc<Model>> {
    cfg.economy2.as_ref()?.model.as_ref()
}

fn blend(level: f64, target: f64, share: f64) -> f64 {
    level + share * (target - level)
}

impl Model {
    pub fn new(rules: &Rules, country: &CountryRules, tables: Tables) -> Result<Self, String> {
        let crisis: Vec<i32> = rules
            .cycle
            .crisis_quarters
            .value
            .iter()
            .filter_map(|q| cycle::quarter_index(q))
            .collect();
        let mut process = Cycle::prepare(
            tables.equations.clone(),
            tables.weights,
            &tables.residuals,
            &crisis,
            rules.crisis_chance(),
        )?;
        process.set_gap_correction(rules.cycle.gap_correction.get());
        let n = tables.products.len();
        let c = &tables.cells;
        let total: f64 = c.value_added.iter().sum();
        let embodied = std::array::from_fn(|k| {
            let x = tables.required_output(&tables.demand_on_cells(k));
            x.iter()
                .enumerate()
                .map(|(i, x)| {
                    if c.output[i] > 0.0 {
                        x * c.value_added[i] / c.output[i] / total
                    } else {
                        0.0
                    }
                })
                .collect::<Vec<f64>>()
        });
        let power = tables.products.iter().position(|p| p == "D");
        let electricity_share = |j: usize| power.map_or(0.0, |d| tables.coefficients[d * n + j]);
        let energy: Vec<f64> = (0..n).map(electricity_share).collect();
        let homes = power.map_or(0.0, |d| {
            (0..tables.states.len())
                .map(|s| c.demand[split::CONSUMPTION][s * n + d])
                .sum::<f64>()
        });
        let mut electricity: Vec<f64> = c
            .output
            .iter()
            .enumerate()
            .map(|(i, x)| x * energy[i % n])
            .collect();
        let used = homes + electricity.iter().sum::<f64>();
        electricity.iter_mut().for_each(|x| *x /= used.max(1e-12));
        let mut water: Vec<f64> = c
            .output
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let w = rules
                    .water
                    .product_weights
                    .value
                    .get(&tables.products[i % n]);
                x * w.copied().unwrap_or(0.0)
            })
            .collect();
        let used_water: f64 = water.iter().sum();
        water.iter_mut().for_each(|x| *x /= used_water.max(1e-12));
        Ok(Self {
            firms: Firms::new(
                &tables.products,
                &c.output,
                &c.value_added,
                &tables.firms,
                &tables.ratios,
                &country.sections.value,
                &energy,
                &rules.firms,
            ),
            baseline: Baseline::new(&tables, &rules.shocks),
            network: chains::Cache::default(),
            transport: None,
            passengers: None,
            holders: None,
            prices: tables
                .prices
                .clone()
                .map(|c| Prices::new(&tables.products, &tables.coefficients, c, &rules.prices)),
            embodied,
            weight: c.value_added.iter().map(|v| v / total).collect(),
            water,
            electricity,
            electricity_homes: homes / used.max(1e-12),
            cycle: process,
            names: country.names.clone(),
            irrigated: country.irrigated(&tables.states)?,
            rules: rules.clone(),
            tables,
        })
    }

    /// Joins the transport links of the package to the industries and states.
    pub fn join_transport(&mut self, t: Transport) -> Result<(), String> {
        let codes: Vec<u32> = self.tables.states.iter().map(|s| s.code).collect();
        self.transport = Some(Effect::new(
            t,
            &self.baseline,
            &self.tables.products,
            &codes,
        )?);
        Ok(())
    }

    fn n(&self) -> usize {
        self.tables.products.len()
    }

    fn m(&self) -> usize {
        self.tables.states.len()
    }

    /// Value added of the cells for levels of the demand components (percent against trend), as shares of the undisturbed
    /// value added of the country: demand passes through the regional Leontief inverse, which is linear in it.
    pub fn propagate(&self, levels: &[f64; 5]) -> Vec<f64> {
        let factor = levels.map(|l| (l / 100.0).exp());
        (0..self.weight.len())
            .map(|c| (0..5).map(|k| factor[k] * self.embodied[k][c]).sum())
            .collect()
    }

    /// Share of the output gap that the correction of consumption and investment closes in a quarter.
    fn gap_return(&self) -> f64 {
        let w = &self.cycle.weights;
        self.rules.cycle.gap_correction.get() * (w[0] + w[1])
    }

    /// State of a new campaign.
    pub fn start(&self, seed: u64) -> State {
        let mut rng = seed ^ STREAM;
        rng::next_u64(&mut rng);
        let firm_seed = rng::next_u64(&mut rng);
        let mut luck_seed = firm_seed ^ STREAM.rotate_left(29);
        let (u, v) = (
            1.0 - rng::next_f64(&mut luck_seed),
            rng::next_f64(&mut luck_seed),
        );
        State {
            rng,
            foreign: foreign::EventState::default(),
            transport: None,
            passengers: None,
            holders: None,
            chains: chains::ChainState::default(),
            cycle: CycleState::default(),
            levels: [0.0; 5],
            area_level: 0.0,
            partners: Vec::new(),
            active: false,
            offset: 0.0,
            trend: 0.0,
            states: vec![0.0; self.m()],
            state_year: None,
            shock: None,
            firms: self.firms.start(firm_seed, &self.rules.firms),
            jobs: vec![0.0; self.weight.len()],
            water_factor: 1.0,
            works_shadow: works_start(),
            works_cooling: true,
            water_luck: (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos(),
            names_seed: firm_seed.rotate_left(7),
            electricity_factor: 1.0,
            prices: PriceState::default(),
            costs: costs::CostState::default(),
            applied_gdp: 1.0,
            applied_potential: 1.0,
            recent: Vec::new(),
        }
    }

    /// The quarter of the record with this index, as deviations.
    fn recorded(&self, quarter: i32) -> Option<&cycle::Quarter> {
        let (first, _) = self.tables.record.first()?;
        let i = usize::try_from(quarter - first).ok()?;
        self.tables
            .record
            .get(i)
            .filter(|r| r.0 == quarter)
            .map(|r| &r.1)
    }

    fn record_end(&self) -> i32 {
        self.tables.record.last().map_or(i32::MIN, |r| r.0)
    }

    /// Moves the cycle by one quarter: with the euro area of the record up to its end (nothing is drawn), then with shocks.
    /// The prices follow with the import prices of the same quarter; `electricity` is the price over the reference.
    fn step_cycle(&self, s: &mut State, quarter: i32, electricity: f64) {
        let r = &self.rules.prices;
        let on = self.prices.is_some() && self.rules.couplings.prices.get();
        let end = self.record_end();
        if quarter > end {
            if s.cycle.now == [0.0; cycle::VARIABLES]
                && let Some(last) = self.recorded(end)
            {
                // A campaign that starts after the record begins with its last quarter.
                s.cycle.now = *last;
            }
            let mut extra = [0.0; cycle::SHOCKS];
            if on {
                extra[cycle::CONSUMERS] = r.confidence_on_inflation.get() * s.prices.inflation(0);
                extra[cycle::CONSUMPTION] =
                    -r.consumption_on_real_wage.get() * s.prices.real_wage_loss();
            }
            let drawn = self.cycle.step(&mut s.cycle, &mut s.rng, &extra);
            self.step_partners(s, drawn);
            self.step_prices(s, drawn, electricity);
            if on {
                s.cycle.now[cycle::INTEREST] +=
                    r.interest_on_inflation.get() * s.prices.inflation(0);
            }
        } else if let Some(r) = self.recorded(quarter) {
            let area = (r[cycle::AREA_GDP], r[cycle::AREA_CONFIDENCE]);
            let none = [0.0; cycle::SHOCKS];
            s.cycle.now = self.cycle.advance_given(&s.cycle.now, &none, Some(area));
            self.step_partners(s, Some(quarter));
            self.step_prices(s, Some(quarter), electricity);
        }
    }

    fn step_partners(&self, s: &mut State, quarter: Option<i32>) {
        let back = self.rules.cycle.structure_return.get();
        self.tables.partners.step(&mut s.partners, quarter, back);
    }

    /// Output of a group of partners in this season over its trend, factor; the euro area itself without a table of the group.
    pub fn partner_factor(&self, r: &Report, group: Option<&str>) -> f64 {
        let names = &self.tables.partners.names;
        let k = group.and_then(|g| names.iter().position(|n| n == g));
        k.and_then(|k| r.partners.get(k))
            .copied()
            .unwrap_or(r.area_factor)
    }

    fn step_prices(&self, s: &mut State, quarter: Option<i32>, electricity: f64) {
        if let Some(p) = &self.prices {
            let drivers = Drivers {
                electricity: 100.0 * electricity.max(0.01).ln(),
                shocks: p.shocks(quarter),
            };
            p.step(&mut s.prices, &drivers, &self.rules.prices);
        }
    }

    /// Adds the growth of the quarter to the levels of the components. A component returns slowly to the level of GDP, so
    /// that the structure of the table stays.
    fn step_levels(&self, s: &mut State) {
        let x = &s.cycle.now;
        let back = self.rules.cycle.structure_return.get();
        let growth = [
            x[cycle::CONSUMPTION],
            x[cycle::INVESTMENT],
            x[cycle::GOVERNMENT],
            x[cycle::EXPORTS],
        ];
        for (l, g) in s.levels.iter_mut().zip(growth) {
            *l = blend(*l + g, x[GAP], back);
        }
        s.levels[split::OTHER] = x[GAP];
        s.area_level = (s.area_level + x[cycle::AREA_GDP]) * (1.0 - back);
    }

    /// Zero-sum random growth of the states: the part of a drawn year of the record that their structure does not explain, all states
    /// together; without that table normal draws of the same spread for all.
    fn step_states(&self, s: &mut State, new_year: bool) {
        let r = &self.rules.states;
        // The deviations of a year add up from four quarters.
        let sd = r.growth_deviation.get() / 100.0 / f64::from(SEASONS_PER_YEAR).sqrt();
        let keep = 1.0 - r.reversion_per_year.get() / f64::from(SEASONS_PER_YEAR);
        let n = self.n();
        let size: Vec<f64> = (0..self.m())
            .map(|k| self.weight[k * n..(k + 1) * n].iter().sum())
            .collect();
        let table = &self.tables.state_shocks;
        if !table.is_empty() && (new_year || s.state_year.is_none()) {
            let k = (rng::next_f64(&mut s.rng) * table.len() as f64) as usize;
            s.state_year = Some(k.min(table.len() - 1));
        }
        if let Some(row) = s.state_year.and_then(|k| table.get(k)) {
            for (x, e) in s.states.iter_mut().zip(&row.1) {
                *x = keep * *x + e / 100.0 / f64::from(SEASONS_PER_YEAR);
            }
        }
        for x in s.states.iter_mut().filter(|_| table.is_empty()) {
            let (u, v) = (1.0 - rng::next_f64(&mut s.rng), rng::next_f64(&mut s.rng));
            let z = (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos();
            *x = keep * *x + sd * z;
        }
        let mean: f64 = s.states.iter().zip(&size).map(|(x, w)| x * w).sum();
        s.states.iter_mut().for_each(|x| *x -= mean);
    }

    /// Share of the capacity of every cell that floods, shortages of water and large outages close in the season: the output
    /// losses of `mandatory::flood_effects` and `economy::output_gap` at the state and the industries they hit, and
    /// `SeasonSummary::power_closed`.
    pub fn closed_capacity(
        &self,
        cfg: &Config,
        s: &SeasonSummary,
        floods: &[FloodDamage],
        gdp_meur_year: f64,
    ) -> Disturbance {
        let (n, m) = (self.n(), self.m());
        let mut flood = vec![0.0; n * m];
        let mut shortage = flood.clone();
        // Floods: damage of a unit goes to the states of its workplaces.
        let mut damage = vec![0.0; m];
        for f in floods {
            let rows: Vec<&(usize, usize, f64)> =
                self.tables.units.iter().filter(|u| u.0 == f.unit).collect();
            let total: f64 = rows.iter().map(|r| r.2).sum();
            if total > 0.0 {
                rows.iter()
                    .for_each(|r| damage[r.1] += f.damage_meur * r.2 / total);
            } else {
                (0..m).for_each(|k| damage[k] += f.damage_meur * self.state_weight(k));
            }
        }
        for (k, d) in damage.iter().enumerate() {
            let gdp = self.state_weight(k) * gdp_meur_year.max(1.0);
            let loss = (cfg.rules.flood.output_loss_per_damage * d.max(0.0) / gdp).min(0.95);
            flood[k * n..(k + 1) * n].iter_mut().for_each(|c| *c = loss);
        }
        // Shortages: unserved share of the state where the adapter gives it, else of the country.
        let sensitivity = cfg.sector_sensitivity();
        let mut volume = vec![[(0.0, 0.0); 5]; m];
        for u in &s.unit_supply {
            let rows: Vec<&(usize, usize, f64)> =
                self.tables.units.iter().filter(|r| r.0 == u.unit).collect();
            let total: f64 = rows.iter().map(|r| r.2).sum();
            for r in rows {
                for (k, v) in volume[r.1].iter_mut().enumerate() {
                    let w = if total > 0.0 { r.2 / total } else { 0.0 };
                    v.0 += w * u.requested_m3[k];
                    v.1 += w * u.delivered_m3[k];
                }
            }
        }
        // The same for the works with their own water (industry, power stations).
        let mut works = vec![[(0.0, 0.0); 2]; m];
        for u in &s.works {
            let rows: Vec<&(usize, usize, f64)> =
                self.tables.units.iter().filter(|r| r.0 == u.unit).collect();
            let total: f64 = rows.iter().map(|r| r.2).sum();
            for r in rows.iter().filter(|_| total > 0.0) {
                for (k, v) in works[r.1].iter_mut().enumerate() {
                    v.0 += r.2 / total * u.requested_m3[k];
                    v.1 += r.2 / total * u.delivered_m3[k];
                }
            }
        }
        for st in 0..m {
            for i in 0..n {
                let Some(sector) = water_sector(&self.tables.products[i]) else {
                    continue;
                };
                let (asked, got) = volume[st][sector as usize];
                let unserved = if asked > s.rounding_m3() {
                    (1.0 - got / asked).clamp(0.0, 1.0)
                } else if asked > 0.0 {
                    0.0
                } else {
                    s.shortage_frac(sector)
                };
                // A plant that lacks either the water of the town or its own stands still.
                let own = match sector {
                    Sector::Industry => works[st][0],
                    Sector::Energy => works[st][1],
                    _ => (0.0, 0.0),
                };
                let unserved =
                    crate::summary::either(unserved, crate::summary::unserved_share(own.0, own.1));
                shortage[st * n + i] = self.water_share(&sensitivity, st, sector) * unserved;
            }
        }
        Disturbance {
            flood,
            shortage,
            // Large outages, computed by state and product (`outage::EconomyOutage`).
            outage: (!s.power_closed.is_empty()).then(|| Outage {
                electricity: s.power_served.clone(),
                closed: Some(s.power_closed.clone()),
                ..Outage::default()
            }),
            foreign: None,
            transport: None,
        }
    }

    /// Share of a state in the value added.
    pub fn state_weight(&self, state: usize) -> f64 {
        let n = self.n();
        self.weight[state * n..(state + 1) * n].iter().sum()
    }

    /// The firm network of a campaign: that of a seed which stays the same in all its seasons.
    pub fn network_of(&self, s: &State) -> Arc<chains::Network> {
        self.network(s.names_seed)
    }

    /// The firm network of a seed (`chains.rs`): the named firms first, then synthetic ones.
    pub fn network(&self, seed: u64) -> Arc<chains::Network> {
        self.network.get(seed, || {
            let n = self.n();
            let named: Vec<(usize, f64)> = self
                .tables
                .firms
                .iter()
                .zip(&self.firms.named_share)
                .map(|(f, share)| (f.state * n + f.product, *share))
                .collect();
            chains::Network::new(
                &self.baseline,
                &named,
                &self.tables.sizes,
                &self.rules.chains,
                seed,
            )
        })
    }

    /// Name of a node of the firm network, and whether it is generated; synthetic firms always are.
    pub fn node_name(&self, net: &chains::Network, node: usize) -> (String, bool) {
        let x = &net.nodes[node];
        match x.named {
            Some(firm) => self.firm_name(firm, 0),
            None => {
                let section = &self.tables.products[x.cell % self.n()][..1];
                let seed = STREAM.rotate_left(29) ^ node as u64;
                (firms::generated_name(seed, section, &self.names), true)
            }
        }
    }

    /// Name of a named firm after `generation` successors, and whether it is generated.
    pub fn firm_name(&self, firm: usize, generation: u16) -> (String, bool) {
        let f = &self.tables.firms[firm];
        if generation == 0 && self.rules.firms.names.value == FirmNames::Real {
            return (f.name.clone(), false);
        }
        let section = &self.tables.products[f.product][..1];
        let seed = (firm as u64) << 16 | u64::from(generation);
        (firms::generated_name(seed, section, &self.names), true)
    }

    /// Company that builds work `uid` of the player, and whether the name is generated: drawn by the number of public awards, the same for
    /// the whole campaign. The choice has no effect on cost or time.
    pub fn builder(&self, s: &State, uid: u32) -> Option<(String, bool)> {
        let table = &self.tables.builders;
        let mut seed = s.names_seed ^ u64::from(uid).rotate_left(32) ^ STREAM;
        rng::next_u64(&mut seed);
        let mut left = rng::next_f64(&mut seed) * table.iter().map(|b| b.1).sum::<f64>();
        let k = table
            .iter()
            .position(|b| {
                left -= b.1;
                left < 0.0
            })
            .or(table.len().checked_sub(1))?;
        if self.rules.firms.names.value == FirmNames::Real {
            return Some((table[k].0.clone(), false));
        }
        Some((firms::generated_name(k as u64, "F", &self.names), true))
    }

    /// Paths of the gap of the cycle from `from` on, percent.
    pub fn paths(&self, from: &CycleState, paths: usize, quarters: usize, seed: u64) -> Paths {
        (0..paths)
            .map(|p| {
                let mut s = *from;
                let mut rng = seed ^ STREAM.rotate_left(17) ^ p as u64;
                rng::next_u64(&mut rng);
                (0..quarters)
                    .map(|_| {
                        self.cycle.step(&mut s, &mut rng, &[0.0; cycle::SHOCKS]);
                        s.now[GAP]
                    })
                    .collect()
            })
            .collect()
    }

    /// The fan of a campaign: quantiles of the yearly GDP over its trend, from the first full year at or after quarter `next`,
    /// over the number of paths of the rules. `projection` is the first quarter whose GDP the model sets; before it the factor
    /// is 1. Losses and firms are not part of it. It draws nothing from the campaign.
    pub fn fan(&self, s: &State, next: i32, projection: i32, years: usize) -> Vec<FanYear> {
        let end = self.record_end();
        // In the years of the record the paths start at its end.
        let (from, next) = match self.recorded(end) {
            Some(last) if next <= end => (
                CycleState {
                    now: *last,
                    crisis_left: 0,
                },
                end + 1,
            ),
            _ => (s.cycle, next),
        };
        let per = SEASONS_PER_YEAR as i32;
        let start = next + (per - next.rem_euclid(per)) % per;
        let quarters = (start - next) as usize + years * per as usize;
        let paths = self.paths(&from, self.rules.cycle.fan_paths.get(), quarters, s.rng);
        let keep = 1.0 - self.gap_return();
        let factor = |p: &[f64], q: i32| -> f64 {
            let at = (q - next) as usize;
            let offset = if s.active {
                s.offset * keep.powi(at as i32)
            } else if q < projection {
                p[at]
            } else {
                p[(projection - next).max(0) as usize] * keep.powi(q - projection.max(next))
            };
            ((p[at] - offset) / 100.0).exp()
        };
        (0..years as i32)
            .map(|y| {
                let first = start + y * per;
                let mut v: Vec<f64> = paths
                    .iter()
                    .map(|p| {
                        (first..first + per).map(|q| factor(p, q)).sum::<f64>() / f64::from(per)
                    })
                    .collect();
                v.sort_by(f64::total_cmp);
                let q = |p| estimate::quantile(&v, p);
                FanYear {
                    year: first / per,
                    p05: q(0.05),
                    p25: q(0.25),
                    p50: q(0.5),
                    p75: q(0.75),
                    p95: q(0.95),
                }
            })
            .collect()
    }
}

/// Water-use sector whose supply an industry depends on: farms, power stations, manufacturing and mining, and for the services the
/// public supply of the households. `None`: forests, which nobody supplies with water.
fn water_sector(product: &str) -> Option<Sector> {
    if product == "A02" {
        return None;
    }
    Some(match product.chars().next() {
        Some('A') => Sector::Agriculture,
        Some('D') => Sector::Energy,
        Some('B' | 'C' | 'E') => Sector::Industry,
        _ => Sector::Household,
    })
}

impl Tables {
    /// Final demand of a component on the cells that supply it (buyers of a state buy by its trade shares).
    pub fn demand_on_cells(&self, k: usize) -> Vec<f64> {
        let (n, m) = (self.products.len(), self.states.len());
        let d = &self.cells.demand[k];
        if k == split::EXPORTS {
            return d.clone();
        }
        let mut out = vec![0.0; n * m];
        for i in 0..n {
            for r in 0..m {
                out[r * n + i] = (0..m)
                    .map(|s| self.cells.trade[(i * m + r) * m + s] * d[s * n + i])
                    .sum();
            }
        }
        out
    }

    /// Final demand of the buyers of every state without exports.
    pub fn home_demand(&self) -> Vec<f64> {
        let d = &self.cells.demand;
        (0..d[0].len())
            .map(|c| {
                [
                    split::CONSUMPTION,
                    split::INVESTMENT,
                    split::GOVERNMENT,
                    split::OTHER,
                ]
                .iter()
                .map(|k| d[*k][c])
                .sum()
            })
            .collect()
    }

    /// Output of the cells that a demand on the cells needs, through all suppliers: the regional Leontief inverse as a power
    /// series.
    pub fn required_output(&self, demand: &[f64]) -> Vec<f64> {
        let (n, m) = (self.products.len(), self.states.len());
        let mut x = demand.to_vec();
        let scale = demand.iter().map(|d| d.abs()).sum::<f64>().max(1e-300);
        for _ in 0..500 {
            let mut need = vec![0.0; n * m];
            for s in 0..m {
                for i in 0..n {
                    let row = &self.coefficients[i * n..(i + 1) * n];
                    need[s * n + i] = row
                        .iter()
                        .zip(&x[s * n..(s + 1) * n])
                        .map(|(a, x)| a * x)
                        .sum();
                }
            }
            let mut next = demand.to_vec();
            for i in 0..n {
                for r in 0..m {
                    next[r * n + i] += (0..m)
                        .map(|s| self.cells.trade[(i * m + r) * m + s] * need[s * n + i])
                        .sum::<f64>();
                }
            }
            let change: f64 = next.iter().zip(&x).map(|(a, b)| (a - b).abs()).sum();
            x = next;
            if change < 1e-10 * scale {
                break;
            }
        }
        x
    }
}

/// One season of the model: changes `st.economy2` and gives the report. `None` when the game does not run the model. Before
/// the GDP step of the season; [`apply`] follows it.
pub fn step(
    cfg: &Config,
    st: &mut CountryState,
    summary: &SeasonSummary,
    floods: &[FloodDamage],
    electricity_price: f64,
) -> Option<Report> {
    let Some(model) = model(cfg).cloned() else {
        // A save of a game with the model goes on without it: its factors leave the GDP once.
        take_out(st);
        st.economy2 = None;
        return None;
    };
    let mut s = st
        .economy2
        .take()
        .unwrap_or_else(|| Box::new(model.start(st.rng)));
    let r = &model.rules;
    let (n, m) = (model.n(), model.m());
    let quarter = st.year() * SEASONS_PER_YEAR as i32 + st.season_of_year() as i32;
    let known = quarter <= model.record_end();
    let in_crisis = s.cycle.crisis_left > 0;
    model.step_cycle(&mut s, quarter, electricity_price);
    if quarter == model.record_end()
        && let Some(last) = model.recorded(quarter)
    {
        // The years after the record start from what the surveys and accounts say, not from the shadow.
        s.cycle.now = *last;
    }
    let active = cfg
        .gdp
        .as_ref()
        .is_none_or(|g| st.year() >= g.projection_start_year());
    if active && !s.active {
        s.active = true;
        s.offset = s.cycle.now[GAP];
        s.recent.clear();
    }
    model.step_levels(&mut s);
    if !known {
        model.step_states(&mut s, st.season_of_year() == 0);
    }
    let now = s.cycle.now;
    let gap = now[GAP] - s.offset;
    s.offset *= 1.0 - model.gap_return();

    // Output of the cells against the trend: demand, state, losses, failures.
    let mut value = model.propagate(&s.levels);
    for (c, v) in value.iter_mut().enumerate() {
        *v *= s.states[c / n].exp();
    }
    let scale = (now[GAP] / 100.0).exp() / value.iter().sum::<f64>();
    let mut closed = model.closed_capacity(cfg, summary, floods, st.gdp_meur_year);
    if let (Some(f), true) = (&model.tables.foreign, r.foreign.events.get() && s.active) {
        let (goods, output) = model.baseline.goods_and_output();
        closed.foreign = s.foreign.step(f, &r.foreign, &goods, &output, s.names_seed);
    }
    let size = st.gdp_meur_year * WEEKS as f64 / 52.0 / model.baseline.season_value_added();
    let crowding = (model.passengers.as_ref()).map(|p| p.crowding(s.passengers.as_ref()));
    let lines = model.transport.as_ref().map(|t| {
        let crowding = crowding.as_ref().map(|c| c as transport::effect::Crowding);
        let state = s
            .transport
            .get_or_insert_with(|| ClosureState::new(s.names_seed ^ STREAM.rotate_left(41)));
        t.season(state, st.season as i32, &summary.transport, size, crowding)
    });
    if lines.is_none() {
        s.transport = None;
    }
    let travel = model.travel(cfg, st, &mut s, summary, lines.as_ref());
    let holders = model.holders.as_ref().map(|m| {
        let state = s.holders.get_or_insert_default();
        holders_only::play(m, cfg, st, state)
    });
    if holders.is_none() {
        s.holders = None;
    }
    let mut lines = lines.unwrap_or_default();
    closed.transport = lines.carriage.take();
    let mut loss = if r.chains.enabled.get() {
        let net = model.network_of(&s);
        let most = r.chains.firms_at_once.get();
        let mut chain = std::mem::take(&mut s.chains);
        let loss = chain.season(
            &net,
            &model.baseline,
            &mut s.shock,
            &closed,
            &r.shocks,
            most,
        );
        s.chains = chain;
        loss
    } else {
        model.baseline.season(&mut s.shock, &closed, &r.shocks)
    };
    loss.charge(&lines.extra, &model.baseline);
    let demand: Vec<f64> = value
        .iter()
        .zip(&model.weight)
        .zip(&loss.cells)
        .map(|((v, w), l)| {
            if *w > 0.0 {
                v * scale / w * (1.0 - l)
            } else {
                1.0
            }
        })
        .collect();
    let past = |s: &State, k: usize| -> (f64, f64) {
        s.recent
            .len()
            .checked_sub(k)
            .and_then(|i| s.recent.get(i))
            .copied()
            .unwrap_or_default()
    };
    let growth_year = 100.0 * (gap / 100.0 - past(&s, SEASONS_PER_YEAR as usize).0);
    let priced = model.prices.is_some() && r.couplings.prices.get();
    let conditions: Vec<Conditions> = model
        .firms
        .groups
        .iter()
        .map(|g| {
            let total: f64 = g.cells.iter().map(|c| c.1).sum();
            Conditions {
                demand: g.cells.iter().map(|(c, x)| x * demand[*c]).sum::<f64>() / total - 1.0,
                interest: now[cycle::INTEREST],
                electricity: if priced { 0.0 } else { electricity_price - 1.0 },
                squeeze: if priced {
                    g.cells
                        .iter()
                        .map(|(c, x)| x * s.prices.squeeze.get(c % n).unwrap_or(&0.0))
                        .sum::<f64>()
                        / total
                } else {
                    0.0
                },
                growth: growth_year,
            }
        })
        .collect();
    // Without the capacity bound every failed firm loses what no competitor takes over at once. With it a failed named firm is
    // continued or closed as a whole: the firm layer counts all of a closed one and nothing of a continued one, and the solver
    // follows the closed one.
    let bound = r.chains.enabled.get() && r.chains.capacity_bound.get();
    let lost = 1.0 - r.firms.takeover_share.get();
    let seed = s.names_seed;
    let whole =
        move |firm: usize, generation: u16| chains::liquidated(seed, firm, generation, lost);
    let q = model.firms.step_with(
        &mut s.firms,
        &conditions,
        s.active,
        &r.firms,
        bound.then_some(&whole as &dyn Fn(usize, u16) -> bool),
    );
    if r.chains.enabled.get() {
        let failed: Vec<usize> = q
            .failures
            .iter()
            .filter(|f| !bound || whole(f.named, f.generation))
            .map(|f| f.named)
            .collect();
        s.chains.step(
            &failed,
            if bound { 1.0 } else { lost },
            r.firms.recovery_per_quarter.get(),
            r.chains.least_closure.get(),
        );
    }
    let mut cells = demand;
    for (g, c) in model.firms.groups.iter().zip(&s.firms.capacity) {
        g.cells.iter().for_each(|(cell, _)| cells[*cell] *= 1.0 + c);
    }
    let weighted = |v: &[f64]| -> f64 { v.iter().zip(&model.weight).map(|(x, w)| x * w).sum() };
    let shock_loss = weighted(&loss.cells);
    let firm_effect: f64 = model
        .firms
        .groups
        .iter()
        .zip(&s.firms.capacity)
        .map(|(g, c)| c * g.cells.iter().map(|(i, _)| model.weight[*i]).sum::<f64>())
        .sum();

    // Employment follows output with a delay.
    let j = &r.jobs;
    for (job, x) in s.jobs.iter_mut().zip(&cells) {
        let target = j.elasticity.get() * (x - 1.0);
        *job = blend(*job, target, j.adjustment_per_quarter.get());
    }

    // Trend of potential output.
    let series_growth = cfg.gdp.as_ref().map_or(0.0, |g| {
        let t = f64::from(st.year()) + (f64::from(st.season_of_year()) + 0.5) / 4.0;
        (g.at(t + 0.125) / g.at(t - 0.125)).ln()
    });
    if s.active && r.trend_source.value == TrendSource::AgeingReport {
        let (_, potential, people) = model.trend(st.year());
        let e = &cfg.rules.economy;
        // The report contains the fall of the population that the population link of `economy.rs` applies again: the
        // link's reference growth is replaced by the population growth of the report.
        let link = e.population_elasticity
            * (e.reference_population_growth_annual.ln_1p() - (people / 100.0).ln_1p());
        s.trend += (potential / 100.0 + link) / 4.0 - series_growth;
    }

    // Cost of the public networks.
    if s.active {
        let (_, potential, people) = model.trend(st.year());
        s.costs.step(
            &r.water_costs,
            potential - people,
            priced.then_some((&s.prices, model.tables.products.as_slice())),
            st.year(),
        );
    }

    // Industrial water and electricity.
    let since_start = |s: &State| {
        let start = cfg
            .gdp
            .as_ref()
            .map_or(st.start_year, |g| g.projection_start_year());
        let years = f64::from(st.year() - start) + f64::from(st.season_of_year()) / 4.0;
        let level = cfg.gdp.as_ref().map_or(1.0, |g| {
            let at = f64::from(start);
            g.at(at + years) / g.at(at)
        });
        (level * s.trend.exp(), years)
    };
    if s.active {
        let (level, years) = since_start(&s);
        let intensity: Vec<f64> = model
            .tables
            .products
            .iter()
            .map(|p| water::intensity(&r.water, p, years, s.water_luck))
            .collect();
        let use_now: f64 = cells
            .iter()
            .zip(&model.water)
            .enumerate()
            .map(|(c, (x, w))| x * w * intensity[c % intensity.len()])
            .sum();
        s.water_factor = if r.couplings.industrial_water.get() {
            level * use_now
        } else {
            1.0
        };
    }
    if s.active
        && let Some(rules) = r.works_water.as_ref()
    {
        let (level, years) = since_start(&s);
        let (n, output) = (model.tables.products.len(), &model.tables.cells.output);
        let by_product: Vec<(String, f64)> = model
            .tables
            .products
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let list = || (i..cells.len()).step_by(n);
                let base: f64 = list().map(|c| output[c]).sum();
                let now: f64 = list().map(|c| output[c] * cells[c]).sum();
                (base > 0.0).then(|| (p.clone(), level * now / base))
            })
            .collect();
        s.works_shadow = [
            works::industry(rules, &by_product, years),
            works::energy(rules, cfg, st),
        ];
    }
    let homes = (s.levels[split::CONSUMPTION] / 100.0).exp() * model.electricity_homes;
    let electricity_factor = homes
        + cells
            .iter()
            .zip(&model.electricity)
            .map(|(x, w)| x * w)
            .sum::<f64>();
    // The energy step ran before, with the factor of the last season when the hourly balance took it: that factor leaves
    // the consumption again.
    let demand_gwh = st.energy.last().map_or(0.0, |mix| {
        mix.demand_gwh
            / if mix.hourly.is_some() {
                s.electricity_factor
            } else {
                1.0
            }
    });
    s.electricity_factor = if s.active && r.couplings.electricity.get() {
        electricity_factor
    } else {
        1.0
    };

    let failed = q
        .failures
        .iter()
        .map(|f| {
            let firm = &model.tables.firms[f.named];
            let (name, fictional) = model.firm_name(f.named, f.generation);
            FailedFirm {
                name,
                fictional,
                product: model.tables.products[firm.product].clone(),
                state: model.tables.states[firm.state].name.clone(),
                share: f.share,
            }
        })
        .collect();
    let mut by_section: Vec<(char, f64, f64, f64)> = Vec::new();
    for (k, g) in model.firms.groups.iter().enumerate() {
        let size: f64 = g.cells.iter().map(|c| c.1).sum();
        let births = model.firms.birth_rate(k) + r.firms.entry_per_growth.get() * growth_year;
        match by_section.iter_mut().find(|e| e.0 == g.section) {
            Some(e) => {
                e.1 += size;
                e.2 += size * q.rate[k];
                e.3 += size * births;
            }
            None => by_section.push((g.section, size, size * q.rate[k], size * births)),
        }
    }
    let by_reach = match (&model.passengers, &travel) {
        (Some(p), Some(t)) if s.active && p.rules.productivity.enabled => t.productivity,
        _ => 1.0,
    };
    let part = |on: bool, x: f64| if on { x } else { 0.0 };
    let use_shocks = r.couplings.shocks.get();
    let mut report = Report {
        quarter: cycle::quarter_name(quarter),
        active: s.active,
        gap,
        growth: now[GDP] + model.tables.mean_growth,
        record_growth: model
            .recorded(quarter)
            .map(|x| x[GDP] + model.tables.mean_growth),
        crisis: in_crisis || s.cycle.crisis_left > 0,
        industry_confidence: now[cycle::INDUSTRY],
        consumer_confidence: now[cycle::CONSUMERS],
        interest: now[cycle::INTEREST],
        unemployment: now[cycle::UNEMPLOYMENT],
        gdp_factor: (gap / 100.0).exp()
            * (1.0 - part(use_shocks, shock_loss))
            * (1.0 + part(r.couplings.firms.get(), firm_effect)),
        potential_factor: s.trend.exp() * by_reach,
        shock_direct: loss.direct_meur / model.baseline.season_value_added(),
        shock_loss,
        firm_effect,
        prices: model.prices.as_ref().map(|_| {
            let p = &s.prices;
            let goods = |c: &usize| !prices::is_service(&model.tables.products[c % n]);
            let list: Vec<usize> = (0..model.weight.len()).filter(goods).collect();
            let all: f64 = list.iter().map(|c| model.weight[*c]).sum();
            PriceReport {
                consumer: p.consumer,
                inflation: 4.0 * p.inflation(0),
                wage: p.wage,
                real_wage: p.real_wage(),
                import_energy: p.import_energy,
                producer: list
                    .iter()
                    .map(|c| model.weight[*c] * p.producer.get(c % n).unwrap_or(&0.0))
                    .sum::<f64>()
                    / all.max(1e-12),
            }
        }),
        losses: Losses::new(&loss, size),
        transport: lines.report,
        passengers: travel,
        holders,
        cells,
        state_value_added: Vec::new(),
        state_jobs: Vec::new(),
        insolvencies: by_section.iter().map(|e| (e.0, e.2 / e.1)).collect(),
        births: by_section.iter().map(|e| (e.0, e.3 / e.1)).collect(),
        failed,
        water_factor: s.water_factor,
        electricity_gwh: demand_gwh * electricity_factor,
        electricity_factor,
        area_factor: (s.area_level / 100.0).exp(),
        partners: s
            .partners
            .iter()
            .map(|x| ((s.area_level + x) / 100.0).exp())
            .collect(),
        growth_dev: None,
        migration_growth_dev: None,
        fund_gdp: None,
        water_costs: None,
    };
    report.state_jobs = (0..m)
        .map(|k| {
            (k * n..(k + 1) * n)
                .map(|c| model.tables.persons[c] * (1.0 + s.jobs[c]))
                .sum()
        })
        .collect();
    st.economy2 = Some(s);
    report.water_costs = costs::water_costs(cfg, st);
    Some(report)
}

impl Model {
    /// The flat-rate tickets of the game, whether or not it runs the travel of persons.
    pub fn tickets(&self) -> Option<TicketModel<'_>> {
        if let Some(m) = &self.holders {
            return Some(TicketModel {
                rules: &m.rules,
                tickets: &m.tickets,
                states: m.states.as_ref(),
            });
        }
        let p = self.passengers.as_ref()?;
        Some(TicketModel {
            rules: &p.rules,
            tickets: p.tickets.as_ref()?,
            states: p.state_tickets.as_ref(),
        })
    }

    /// Passenger travel of the season, after the closures of the lines are known.
    fn travel(
        &self,
        cfg: &Config,
        st: &CountryState,
        s: &mut State,
        summary: &SeasonSummary,
        freight: Option<&transport::effect::Season>,
    ) -> Option<passengers::Report> {
        let Some(p) = &self.passengers else {
            s.passengers = None;
            return None;
        };
        let d = &p.rules.demand;
        let base = f64::from(d.base_year.get()) + 0.5;
        let now = f64::from(st.year()) + (f64::from(st.season_of_year()) + 0.5) / 4.0;
        let nation = st.population / d.base_people.get();
        let people = |code: u32| {
            let path = cfg.population.as_ref();
            nation * path.map_or(1.0, |x| x.share_index(code, base, now))
        };
        let (n, m) = (self.n(), self.m());
        // Employed persons of a state against the people there.
        let work: Vec<(u32, f64)> = (0..m)
            .map(|k| {
                let cells = k * n..(k + 1) * n;
                let persons = &self.tables.persons;
                let all: f64 = persons[cells.clone()].iter().sum();
                let more: f64 = cells.map(|c| persons[c] * s.jobs[c]).sum();
                (self.tables.states[k].code, 1.0 + more / all.max(1e-9))
            })
            .collect();
        let jobs = |code: u32| {
            let own = work.iter().find(|w| w.0 == code);
            people(code) * own.map_or(1.0, |w| w.1)
        };
        let gdp = cfg
            .gdp
            .as_ref()
            .map_or(1.0, |g| st.gdp_meur_year / g.at(base));
        let season = st.season as i32;
        let start = f64::from(season * passengers::SEASON_DAYS);
        let closed: Vec<_> = s
            .transport
            .iter()
            .flat_map(|t| &t.closures)
            .map(|c| {
                let damage = match c.cause {
                    Cause::Flood => Damage::Flood,
                    Cause::DebrisFlow => Damage::Debris,
                    _ => Damage::None,
                };
                (usize::from(c.link), damage, c.from - start, c.until - start)
            })
            .collect();
        // The freight has cut the snow, heat and cold into one time for each line, with the denser traffic on what is left of it.
        let slow: Vec<_> = freight
            .and_then(|f| f.report.as_ref())
            .iter()
            .flat_map(|r| &r.slowed)
            .map(|x| passengers::Slow {
                link: usize::from(x.link),
                weather: match x.cause {
                    Cause::Snow => Weather::Snow,
                    Cause::Heat => Weather::Heat,
                    _ => Weather::Other,
                },
                days: x.days,
                speed: x.speed,
                capacity: x.capacity,
            })
            .collect();
        let mut state = s.passengers.take().unwrap_or_default();
        let mut report = p.season(
            &mut state,
            &passengers::Input {
                year: st.year(),
                season: st.season_of_year(),
                number: season,
                seed: s.names_seed ^ STREAM.rotate_left(13),
                people: &people,
                jobs: &jobs,
                income: gdp / nation,
                gdp,
                closed: &closed,
                slow: &slow,
                warming_k: summary.line_warming_k,
                ticket: passengers::tickets::in_force(cfg, st),
                state_ticket: &|state| passengers::state_tickets::in_force(cfg, st, state),
            },
        );
        if s.active {
            let weight = |code: u32| {
                let states = self.tables.states.iter();
                let k = states.enumerate().find(|x| x.1.code == code);
                k.map_or(0.0, |(k, _)| self.weight[k * n..(k + 1) * n].iter().sum())
            };
            p.output(&mut state, &mut report, &weight);
        }
        s.passengers = Some(state);
        Some(report)
    }

    /// Growth of potential output and of the population in the outlook, percent a year; the last year holds after it.
    fn trend(&self, year: i32) -> (i32, f64, f64) {
        let t = &self.tables.trend;
        let i = t.partition_point(|r| r.0 <= year).max(1) - 1;
        t.get(i).copied().unwrap_or((year, 0.0, 0.0))
    }
}

/// Whether the shock solver replaces the output gaps of floods and shortages in this season.
pub fn replaces_gaps(cfg: &Config, st: &CountryState) -> bool {
    st.economy2.as_ref().is_some_and(|s| s.active)
        && model(cfg).is_some_and(|m| m.rules.couplings.gdp.get() && m.rules.couplings.shocks.get())
}

/// Takes the factors of the last season out of the GDP and the potential, so that the GDP step sees the economy without this
/// model. Exact (nothing changes) while the model is off or a shadow.
pub fn take_out(st: &mut CountryState) {
    if let Some(s) = st.economy2.as_ref().filter(|s| s.active) {
        st.gdp_meur_year /= s.applied_gdp * s.applied_potential;
        st.potential_gdp_meur_year /= s.applied_potential;
    }
}

/// Puts the results of the season on the GDP step `plain`, which was made without them. `before` is the GDP of the last season
/// with everything in it, `reference` the growth that counts as normal, per year.
pub fn apply(
    cfg: &Config,
    st: &mut CountryState,
    plain: EconomyStep,
    before: f64,
    reference: f64,
    report: &mut Report,
) -> EconomyStep {
    let Some(model) = model(cfg).cloned() else {
        return plain;
    };
    let Some(s) = st.economy2.as_mut() else {
        return plain;
    };
    let c = &model.rules.couplings;
    let mut out = plain;
    if !c.gdp.get() {
        (report.gdp_factor, report.potential_factor) = (1.0, 1.0);
    }
    if s.active {
        s.applied_gdp = report.gdp_factor;
        s.applied_potential = report.potential_factor;
        out.potential_meur_year = plain.potential_meur_year * report.potential_factor;
        out.gdp_meur_year = plain.gdp_meur_year * report.potential_factor * report.gdp_factor;
        out.growth_annual = (out.gdp_meur_year / before).powi(SEASONS_PER_YEAR as i32) - 1.0;
        out.gdp_per_head_eur *= report.potential_factor * report.gdp_factor;
        if replaces(c) {
            out.gap = report.shock_loss.max(0.0);
        }
        let jobs: f64 = s
            .jobs
            .iter()
            .zip(&model.tables.persons)
            .map(|(x, p)| x * p)
            .sum::<f64>()
            / model.tables.persons.iter().sum::<f64>();
        // Growth against the reference over the last four seasons: a single season of the cycle, annualised, says little.
        let now = (report.gdp_factor.ln(), jobs);
        let year_ago = s
            .recent
            .len()
            .checked_sub(SEASONS_PER_YEAR as usize)
            .map_or((0.0, 0.0), |i| s.recent[i]);
        let base = plain.growth_annual - reference;
        let by_gdp = base + now.0 - year_ago.0;
        let by_jobs = base + (now.1 - year_ago.1) / model.rules.jobs.elasticity.get().max(0.05);
        report.growth_dev = Some(by_gdp);
        report.migration_growth_dev = Some(match (c.migration.get(), c.employment.get()) {
            (false, _) => base,
            (true, false) => by_gdp,
            (true, true) => by_jobs,
        });
        report.fund_gdp = Some(if c.water_fund.get() {
            out.gdp_meur_year
        } else {
            plain.gdp_meur_year
        });
        s.recent.push(now);
        if s.recent.len() > SEASONS_PER_YEAR as usize {
            s.recent.remove(0);
        }
    }
    let n = model.tables.products.len();
    let total: f64 = report
        .cells
        .iter()
        .zip(&model.weight)
        .map(|(x, w)| x * w)
        .sum();
    let level = out.gdp_meur_year / total;
    report.state_value_added = (0..model.tables.states.len())
        .map(|k| {
            (k * n..(k + 1) * n)
                .map(|c| report.cells[c] * model.weight[c])
                .sum::<f64>()
                * level
        })
        .collect();
    out
}

fn replaces(c: &rules::Couplings) -> bool {
    c.gdp.get() && c.shocks.get()
}

/// Factor on the electricity demand of the hourly balance (`energy.rs`): the output index of the last season, because the
/// balance runs before this model, which needs its price. 1 without the model, in the shadow and with the coupling off.
pub fn electricity_factor(cfg: &Config, st: &CountryState) -> f64 {
    match (model(cfg), st.economy2.as_ref()) {
        (Some(m), Some(s)) if s.active && m.rules.couplings.electricity.get() => {
            s.electricity_factor
        }
        _ => 1.0,
    }
}

fn works_start() -> works::Factors {
    [1.0; 2]
}

/// Whether the own water of industry and of power stations follows output and generation.
pub fn works_linked(cfg: &Config, st: &CountryState) -> [bool; 2] {
    let (Some(e), Some(s)) = (cfg.economy2.as_ref(), st.economy2.as_ref()) else {
        return [false; 2];
    };
    let c = &e.rules.couplings;
    [
        s.active && c.works_water.get(),
        s.active && c.works_cooling.get() && s.works_cooling,
    ]
}

/// Factors on the own water of industry and power stations: each link while its coupling is on, else 1.
pub fn works_factors(cfg: &Config, st: &CountryState) -> works::Factors {
    let on = works_linked(cfg, st);
    let shadow = (st.economy2.as_ref()).map_or(works_start(), |s| s.works_shadow);
    std::array::from_fn(|k| if on[k] { shadow[k] } else { 1.0 })
}

/// The multipliers of the water demand with the industrial output of the model; unchanged without it.
pub fn with_output(
    mut demand: crate::data::PerSector,
    st: &CountryState,
) -> crate::data::PerSector {
    if let Some(s) = st.economy2.as_ref().filter(|s| s.active) {
        demand[Sector::Industry as usize] *= s.water_factor;
    }
    demand
}
