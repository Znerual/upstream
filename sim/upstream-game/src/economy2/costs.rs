//! Real cost of running and renewing the public water networks after the record (`docs/modules/economy.md`, section 5b).
//!
//! The money of the game has the prices of 2020, so a cost level here is a price over the price of GDP: 1 in the last year before
//! the projection. Every part of a cost follows its own driver:
//!
//! - staff: wages, `exp(wage_on_productivity * p + real wage of the price model)`, `p` = growth of potential output per head since then;
//! - building: `exp(construction_on_wage * wage_on_productivity * p + price of construction in the price model)`;
//! - materials: `exp(materials_trend * years + price of goods in the price model)`;
//! - electricity is not here: `energy::network_energy_meur` charges it at the price of the energy model.
//!
//! Operation is the mean of staff, contractors (building) and materials by their shares, less the gain in efficiency of the
//! utilities. Renewal follows the age of the networks ([`renewal_need`]).

use crate::data::Config;
use crate::state::CountryState;

use super::prices::{PriceState, is_service};
use super::rules::{NetworkRow, WaterCostRules};

/// Cost levels of a season against the last year before the projection, factors.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WaterCosts {
    pub labour: f64,
    pub construction: f64,
    pub materials: f64,
    /// Running cost of networks and waterworks per km, m3 and m3/day, without electricity.
    pub operation: f64,
    /// Administration, gauges and research: staff and materials.
    pub offices: f64,
}

/// What persists between seasons.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CostState {
    /// Growth of potential output per head since the start of the projection, logarithm.
    productivity: f64,
    years: f64,
    /// Prices of the price model at that start: wages, construction, goods, percent.
    base: Option<[f64; 3]>,
    pub now: Option<WaterCosts>,
    /// Levels in the first season of every year, for the comparison of years.
    #[serde(default)]
    pub history: Vec<CostYear>,
}

/// Levels of a year against the prices of 2020.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CostYear {
    pub year: i32,
    pub building: f64,
    pub operation: f64,
}

/// Mean of the cost levels of staff, contractors and materials by their shares (any sum).
pub fn running_level(shares: [f64; 3], levels: [f64; 3]) -> f64 {
    let sum: f64 = shares.iter().sum();
    shares.iter().zip(levels).map(|(s, l)| s * l).sum::<f64>() / sum.max(1e-12)
}

/// Share of the pipes laid in a year that reach the end of their life at the age `age`, years: normal distribution of the life with
/// mean `life` and standard deviation `spread * life`.
fn due(age: f64, life: f64, spread: f64) -> f64 {
    let sd = (spread * life).max(0.5);
    // Logistic form of the normal distribution, maximum error 0.01.
    let below = |a: f64| 1.0 / (1.0 + (-(a - life) / sd * 1.702).exp());
    // The first year holds the shorter lives too, so that every pipe is renewed.
    let from = if age <= 1.0 { 0.0 } else { below(age - 0.5) };
    below(age + 0.5) - from
}

/// Share of a network that is due for renewal in every year from the first row of `table` to `last`. The network grows with the
/// connected people of `table` (column `network`, 0 supply and 1 sewers) and never shrinks; every length laid is renewed once at the
/// end of its life, and again after another life.
pub fn renewal_need(
    table: &[NetworkRow],
    network: usize,
    life: f64,
    spread: f64,
    last: i32,
) -> Vec<(i32, f64)> {
    let Some(first) = table.first() else {
        return Vec::new();
    };
    let people = |year: i32| {
        let i = table.partition_point(|r| r.0 <= year).clamp(1, table.len()) - 1;
        let value = |r: &NetworkRow| [r.1, r.2][network];
        match table.get(i + 1) {
            Some(b) => {
                let a = &table[i];
                value(a) + (value(b) - value(a)) * f64::from(year - a.0) / f64::from(b.0 - a.0)
            }
            None => value(&table[i]),
        }
    };
    let mut laid: Vec<f64> = Vec::new();
    let mut size = 0.0_f64;
    (first.0..=last)
        .map(|year| {
            let now = people(year).max(size);
            let n = laid.len();
            let renewed: f64 = laid
                .iter()
                .enumerate()
                .map(|(i, x)| x * due((n - i) as f64, life, spread))
                .sum();
            laid.push(now - size + renewed);
            size = now;
            (year, if size > 0.0 { renewed / size } else { 0.0 })
        })
        .collect()
}

/// Share due for renewal of both networks by year.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Renewal(Vec<(i32, [f64; 2])>);

impl Renewal {
    pub fn new(table: &[NetworkRow], r: &WaterCostRules, last: i32) -> Self {
        let need = |k: usize, life: f64| renewal_need(table, k, life, r.life_spread.get(), last);
        let (a, b) = (
            need(0, r.supply_life_years.get()),
            need(1, r.sewer_life_years.get()),
        );
        Self(a.iter().zip(&b).map(|(a, b)| (a.0, [a.1, b.1])).collect())
    }

    /// Shares due in `year`; 0 without a table.
    fn at(&self, year: i32) -> [f64; 2] {
        let i = self.0.partition_point(|r| r.0 <= year).max(1) - 1;
        self.0.get(i).map_or([0.0; 2], |r| r.1)
    }
}

/// Shares of the supply network and of the sewers that are renewed in `year`, with and without the economic model: the need by age,
/// but at least the share of `[grants]`, because the surveys of the planned investment lie above the need by age (old pipes were left
/// in use).
pub fn renewal_share(cfg: &Config, year: i32) -> [f64; 2] {
    let least = cfg.rules.grants.renewal_share_year;
    cfg.economy2
        .as_ref()
        .map_or([least; 2], |e| e.renewal.at(year).map(|x| x.max(least)))
}

/// Prices of the price model over consumer prices: wages, construction, goods, percent.
fn deviations(p: &PriceState, products: &[String]) -> [f64; 3] {
    let mean = |keep: &dyn Fn(&str) -> bool| {
        let v: Vec<f64> = products
            .iter()
            .zip(&p.producer)
            .filter(|(q, _)| keep(q))
            .map(|(_, x)| *x)
            .collect();
        if v.is_empty() {
            p.consumer
        } else {
            v.iter().sum::<f64>() / v.len() as f64
        }
    };
    [
        p.real_wage(),
        mean(&|q| q.starts_with('F')) - p.consumer,
        // What utilities buy: manufactured goods without food and fuels.
        mean(&|q| !is_service(q) && q.starts_with('C') && q != "C10-12" && q != "C19") - p.consumer,
    ]
}

impl CostState {
    /// Level of the building price from the output per head alone, without the swings of the price model.
    pub fn building_trend(&self, r: &WaterCostRules) -> f64 {
        (r.construction_on_wage.get() * r.wage_on_productivity.get() * self.productivity).exp()
    }

    /// Moves the cost levels by a season. `growth` is the growth of potential output per head, percent a year; `prices` is `None`
    /// without the price model; `year` is the year of the season.
    pub(super) fn step(
        &mut self,
        r: &WaterCostRules,
        growth: f64,
        prices: Option<(&PriceState, &[String])>,
        year: i32,
    ) {
        let now = prices.map_or([0.0; 3], |(p, names)| deviations(p, names));
        let base = *self.base.get_or_insert(now);
        self.years += 0.25;
        self.productivity += growth / 400.0;
        let price = |k: usize| (now[k] - base[k]) / 100.0;
        let wage = r.wage_on_productivity.get() * self.productivity;
        let labour = (wage + price(0)).exp();
        let construction = (r.construction_on_wage.get() * wage + price(1)).exp();
        let materials = (r.materials_trend.get() / 100.0 * self.years + price(2)).exp();
        let shares = &r.running_shares.value;
        let running = running_level(
            [shares.staff, shares.contractors, shares.materials],
            [labour, construction, materials],
        );
        let staff = r.office_staff_share.get();
        let now = WaterCosts {
            labour,
            construction,
            materials,
            operation: running * (-r.efficiency.get() / 100.0 * self.years).exp(),
            offices: staff * labour + (1.0 - staff) * materials,
        };
        self.now = Some(now);
        if self.history.last().is_none_or(|y| y.year < year) {
            self.history.push(CostYear {
                year,
                building: now.construction,
                operation: now.operation,
            });
        }
    }
}

/// Cost levels of the last season; `None` (the costs keep the prices of 2020) without the model, in the record and with the
/// coupling off.
pub fn water_costs(cfg: &Config, st: &CountryState) -> Option<WaterCosts> {
    let on = super::model(cfg)?.rules.couplings.water_costs.get();
    st.economy2.as_ref().filter(|s| on && s.active)?.costs.now
}
