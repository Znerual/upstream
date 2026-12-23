//! Prices: from the costs of the industries to consumer prices, wages, the interest rate and the confidence of the households
//! (`docs/modules/economy.md`, section 5a).
//!
//! All values are deviations from normal inflation, 100 x log. The core is the price side of the input-output table (Leontief): the
//! unit cost of product `j` changes with the prices of its inputs, wages and imports in proportion to their shares of the output,
//!
//! `o_j = (sum_(i != j) a_ij dp_i + l_j dw + m_j,energy de + m_j,goods dg + m_j,services ds) / (1 - a_jj)`,
//!
//! and the price follows over three quarters, `dp_j(t) = sum_k b_k o_j(t - k)`. The weights `b` are estimated by group of
//! products; their sum is the long-run pass-through. Consumer prices follow producer and import prices, wages follow consumer prices
//! of the past year (indexation, in Austria known as the Benya formula), services follow consumer prices.
//!
//! Drivers: the electricity price of the game and import prices, drawn from the quarter of the record that also gives the shocks
//! of the business cycle.

use std::collections::BTreeMap;

use super::rules::{PriceRules, by_prefix_ref};

/// Cost structure of the products (`prices.csv` of a package), shares of the output.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Costs {
    pub labour: Vec<f64>,
    pub import_energy: Vec<f64>,
    pub import_goods: Vec<f64>,
    pub import_services: Vec<f64>,
    /// Weights of food, energy, goods and services in the consumer price index.
    pub consumer: [f64; 4],
    /// Changes of the import prices of energy and of goods that the past does not explain, by quarter of the record.
    pub shocks: Vec<(i32, [f64; 2])>,
}

pub const CONSUMER_GROUPS: [&str; 4] = ["food", "energy", "goods", "services"];

/// Products whose imports are energy.
pub fn is_energy(product: &str) -> bool {
    matches!(product, "B" | "C19" | "D")
}

/// Goods: agriculture to water supply, and construction. The rest are services.
pub fn is_service(product: &str) -> bool {
    !product.starts_with(['A', 'B', 'C', 'D', 'E', 'F'])
}

/// Price levels against normal inflation, and the changes of the last quarters (newest first).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PriceState {
    /// Producer prices by product.
    pub producer: Vec<f64>,
    /// Cost changes of the last two quarters by product.
    cost: Vec<[f64; 2]>,
    pub import_energy: f64,
    pub import_goods: f64,
    pub electricity: f64,
    pub consumer: f64,
    pub wage: f64,
    /// Fall of the real wage in the quarter.
    loss: f64,
    /// Cost that the prices do not cover yet, percent of the output, by product.
    pub squeeze: Vec<f64>,
    /// Changes: import energy, import goods, electricity, food at the producer, consumer prices.
    past: [Vec<f64>; 5],
}

const ENERGY: usize = 0;
const GOODS: usize = 1;
const ELECTRICITY: usize = 2;
const FOOD: usize = 3;
const CONSUMER: usize = 4;
/// Quarters kept of the changes.
const KEEP: usize = 6;

/// What moves the prices in a quarter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drivers {
    /// Level of the electricity price against the reference, 100 x log.
    pub electricity: f64,
    /// Unexplained changes of the import prices of energy and goods.
    pub shocks: [f64; 2],
}

fn lagged(weights: &[f64], past: &[f64]) -> f64 {
    weights.iter().zip(past).map(|(w, x)| w * x).sum()
}

fn push(past: &mut Vec<f64>, x: f64) {
    past.insert(0, x);
    past.truncate(KEEP);
}

impl PriceState {
    /// Mean change of the consumer prices of four quarters, the newest `lag` quarters ago, percent a quarter.
    pub fn inflation(&self, lag: usize) -> f64 {
        let p = &self.past[CONSUMER];
        (lag..lag + 4).filter_map(|k| p.get(k)).sum::<f64>() / 4.0
    }

    /// Fall of the real wage in the last quarter, 100 x log.
    pub fn real_wage_loss(&self) -> f64 {
        self.loss
    }

    /// Real wage against its trend, 100 x log.
    pub fn real_wage(&self) -> f64 {
        self.wage - self.consumer
    }
}

/// The price model of a country.
#[derive(Clone, Debug)]
pub struct Prices {
    /// Domestic coefficients `a[supplier * n + buyer]`.
    coefficients: Vec<f64>,
    pub costs: Costs,
    /// Pass-through of every product by lag; empty: the price follows another rule.
    weights: Vec<Vec<f64>>,
    kind: Vec<Kind>,
    food: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Costs passed on.
    Costs,
    /// Farm and mining products: the world market, here the import prices of goods and energy.
    WorldGoods,
    WorldEnergy,
    /// Electricity price of the game.
    Electricity,
    /// Follows consumer prices.
    Indexed,
}

impl Prices {
    pub fn new(products: &[String], coefficients: &[f64], costs: Costs, r: &PriceRules) -> Self {
        let kind = |p: &String| match p.as_str() {
            "D" => Kind::Electricity,
            "B" | "C19" => Kind::WorldEnergy,
            p if p.starts_with('A') => Kind::WorldGoods,
            p if is_service(p) => Kind::Indexed,
            _ => Kind::Costs,
        };
        Self {
            coefficients: coefficients.to_vec(),
            costs,
            weights: products
                .iter()
                .map(|p| {
                    by_prefix_ref(&r.pass_through.value, p)
                        .cloned()
                        .unwrap_or_default()
                })
                .collect(),
            kind: products.iter().map(kind).collect(),
            food: products.iter().position(|p| p == "C10-12"),
        }
    }

    /// Shocks of a quarter of the record; none for a quarter without data.
    pub fn shocks(&self, quarter: Option<i32>) -> [f64; 2] {
        quarter
            .and_then(|q| self.costs.shocks.iter().find(|s| s.0 == q))
            .map_or([0.0; 2], |s| s.1)
    }

    /// One quarter.
    pub fn step(&self, s: &mut PriceState, d: &Drivers, r: &PriceRules) {
        let energy = lagged(&[r.energy_persistence.get()], &s.past[ENERGY])
            - r.energy_return.get() * s.import_energy
            + d.shocks[0];
        push(&mut s.past[ENERGY], energy);
        let goods = lagged(&r.goods_on_energy.value, &s.past[ENERGY])
            - r.goods_return.get() * s.import_goods
            + d.shocks[1];
        self.step_given(s, energy, goods, d.electricity, r);
    }

    /// One quarter with given changes of the import prices (the newest change of energy is already in the state).
    fn step_given(
        &self,
        s: &mut PriceState,
        energy: f64,
        goods: f64,
        electricity: f64,
        r: &PriceRules,
    ) {
        let n = self.kind.len();
        s.producer.resize(n, 0.0);
        s.squeeze.resize(n, 0.0);
        s.cost.resize(n, [0.0; 2]);
        push(&mut s.past[GOODS], goods);
        let current = electricity - s.electricity;
        push(&mut s.past[ELECTRICITY], current);
        s.import_energy += energy;
        s.import_goods += goods;
        s.electricity = electricity;
        let wage = r.wage_indexation.get() * s.inflation(1);
        let services = r.services_on_consumer_prices.get() * s.inflation(1);
        s.wage += wage;
        // Prices of the quarter depend on each other through the inputs of the same quarter.
        let c = &self.costs;
        let (mut dp, mut cost) = (vec![0.0; n], vec![0.0; n]);
        for _ in 0..200 {
            let mut change = 0.0;
            for j in 0..n {
                let own = self.coefficients[j * n + j];
                let inputs: f64 = (0..n)
                    .filter(|i| *i != j)
                    .map(|i| self.coefficients[i * n + j] * dp[i])
                    .sum();
                cost[j] = (inputs
                    + c.labour[j] * wage
                    + c.import_energy[j] * energy
                    + c.import_goods[j] * goods
                    + c.import_services[j] * services)
                    / (1.0 - own).max(0.05);
                let next = match self.kind[j] {
                    Kind::Costs => {
                        let w = &self.weights[j];
                        w.first().map_or(0.0, |w| w * cost[j])
                            + lagged(w.get(1..).unwrap_or(&[]), &s.cost[j])
                    }
                    Kind::WorldGoods => goods,
                    Kind::WorldEnergy => energy,
                    Kind::Electricity => current,
                    Kind::Indexed => services,
                };
                change += (next - dp[j]).abs();
                dp[j] = next;
            }
            if change < 1e-9 {
                break;
            }
        }
        for j in 0..n {
            s.producer[j] += dp[j];
            s.cost[j] = [cost[j], s.cost[j][0]];
            // World-market products earn what the price brings; for the others the uncovered cost is lost margin.
            s.squeeze[j] = if matches!(self.kind[j], Kind::Costs | Kind::Indexed) {
                (1.0 - r.squeeze_return.get()) * s.squeeze[j] + cost[j] - dp[j]
            } else {
                0.0
            };
        }
        let share = r.food_import_share.get();
        let food = self.food.map_or(0.0, |f| dp[f]) * (1.0 - share) + share * goods;
        push(&mut s.past[FOOD], food);
        let groups = [
            lagged(&r.food.value, &s.past[FOOD]),
            lagged(&r.energy_on_electricity.value, &s.past[ELECTRICITY])
                + lagged(&r.energy_on_imports.value, &s.past[ENERGY]),
            lagged(&r.goods.value, &s.past[GOODS]),
            services,
        ];
        let all: f64 = c.consumer.iter().sum::<f64>().max(1e-9);
        let consumer = groups
            .iter()
            .zip(c.consumer)
            .map(|(x, w)| x * w / all)
            .sum();
        push(&mut s.past[CONSUMER], consumer);
        s.consumer += consumer;
        s.loss = consumer - wage;
    }

    /// The path of the consumer prices and wages with given changes `(energy, goods, electricity)` of the import prices and the
    /// electricity price: the check against the record.
    pub fn path(&self, changes: &[[f64; 3]], r: &PriceRules) -> Vec<PriceState> {
        let mut s = PriceState::default();
        let mut electricity = 0.0;
        changes
            .iter()
            .map(|[e, g, el]| {
                electricity += el;
                push(&mut s.past[ENERGY], *e);
                self.step_given(&mut s, *e, *g, electricity, r);
                s.clone()
            })
            .collect()
    }
}

/// The table `prices.csv` of a package: `kind,name,value...`.
pub fn read(text: &str, products: &[String]) -> Result<Costs, String> {
    let n = products.len();
    let mut out = Costs {
        labour: vec![0.0; n],
        import_energy: vec![0.0; n],
        import_goods: vec![0.0; n],
        import_services: vec![0.0; n],
        ..Costs::default()
    };
    let bad = |line: usize| format!("prices.csv line {}: cannot read it", line + 1);
    for (l, line) in text.lines().enumerate().skip(1).filter(|l| !l.1.is_empty()) {
        let f: Vec<&str> = line.split(',').collect();
        let v: Vec<f64> = f
            .iter()
            .skip(2)
            .filter(|x| !x.is_empty())
            .map(|x| x.parse().map_err(|_| bad(l)))
            .collect::<Result<_, _>>()?;
        let name = f.get(1).copied().unwrap_or("");
        match (f[0], v.as_slice()) {
            ("cost", [labour, energy, goods, services]) => {
                let j = products.iter().position(|p| p == name).ok_or(bad(l))?;
                (out.labour[j], out.import_energy[j]) = (*labour, *energy);
                (out.import_goods[j], out.import_services[j]) = (*goods, *services);
            }
            ("consumer", [w]) => {
                let k = CONSUMER_GROUPS
                    .iter()
                    .position(|g| *g == name)
                    .ok_or(bad(l))?;
                out.consumer[k] = *w;
            }
            ("shock", [e, g]) => out
                .shocks
                .push((super::cycle::quarter_index(name).ok_or(bad(l))?, [*e, *g])),
            _ => return Err(bad(l)),
        }
    }
    Ok(out)
}

/// The text of `prices.csv`.
pub fn write(c: &Costs, products: &[String]) -> String {
    let mut t = String::from("kind,name,labour,import_energy,import_goods,import_services\n");
    for (j, p) in products.iter().enumerate() {
        t += &format!(
            "cost,{p},{:.6},{:.6},{:.6},{:.6}\n",
            c.labour[j], c.import_energy[j], c.import_goods[j], c.import_services[j]
        );
    }
    for (g, w) in CONSUMER_GROUPS.iter().zip(c.consumer) {
        t += &format!("consumer,{g},{w:.2},,,\n");
    }
    for (q, [e, g]) in &c.shocks {
        t += &format!("shock,{},{e:.4},{g:.4},,\n", super::cycle::quarter_name(*q));
    }
    t
}

/// Pass-through by lag of a group of products, keys are prefixes of the product codes.
pub type PassThrough = BTreeMap<String, Vec<f64>>;
