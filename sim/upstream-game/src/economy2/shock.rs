//! Losses of a season with closed capacity, after Hallegatte (2014, model ARIO with stocks) and Pichler et al. (2022, "Forecasting
//! the propagation of pandemic shocks with a dynamic input-output model", Journal of Economic Dynamics and Control 144;
//! arXiv 2102.09608): weekly steps of orders, production and deliveries on the cells of the regional table.
//!
//! In a week, with the weekly flows of the undisturbed year `x0`, coefficients `a`, trade shares `t` and stocks `s`
//! (`docs/modules/economy.md`, section 5):
//!
//! 1. order of product `i` by the industries of a state: `a x0 + (s_target - s) / refill` (Pichler eq. 2);
//! 2. output: the least of capacity, demand and the output that every critical input allows (eq. 5, 7, 12); services are used
//!    in the week in which they are delivered, goods come from the stock; other inputs do not bind;
//! 3. deliveries: every buyer gets the same share of its order (proportional rationing, eq. 13 to 15), imports replace a part
//!    of what is missing;
//! 4. stocks: plus deliveries, minus use (eq. 16), never negative;
//! 5. buyers move orders away from suppliers that deliver less, and slowly back after the loss of capacity.
//!
//! Output is relative to the undisturbed year, so growth does not enter.
//!
//! **Causes** ([`Loss::parts`], [`Loss::links`]). What a cell loses in a week is its closed capacity (by flood, water shortage, and
//! outages of electricity and water, in proportion to each closure) and, beyond that, the consequence of the constraint that binds:
//! a missing input, given to the suppliers of the scarcest one by what they failed to deliver ([`ShockState`] remembers it over
//! the refill time of the stocks), or missing orders. The parts add up to the loss.
//!
//! **Outages** ([`Outage`]). Electricity and water cannot be stored: an industry loses `dependence x missing share` of its capacity in
//! the week. The missing deliveries of the grid itself are no input shortage on top of that.
//!
//! **Closed transport links** ([`Carriage`]). A share of the deliveries between two states or from abroad does not arrive while the lines are
//! closed. The part of a missing input that this explains has the cause [`TRANSPORT`]; what suppliers did not produce stays
//! [`INPUT`]. The cost of detours is added after the season ([`Loss::charge`]).

use std::collections::BTreeMap;

use super::foreign::{Closure, Foreign};
use super::rules::{self, ShockRules};
use super::split::EXPORTS;
use super::tables::Tables;

/// Weeks of a season.
pub const WEEKS: usize = 13;

/// Causes of a loss, the index of [`Loss::parts`]: closed by a flood, by a shortage of water, by an outage of electricity, by an outage of
/// the water supply; missing inputs; missing orders (negative: orders gained from others); missing imports; closed by the failure or
/// closure of a single firm (`chains.rs`); interrupted transport (`transport/effect.rs`). A save holds the causes by this index, and a new one goes to
/// the end (`causes.rs`).
pub const CAUSES: usize = 9;
pub const FLOOD: usize = 0;
pub const SHORTAGE: usize = 1;
pub const ELECTRICITY: usize = 2;
pub const WATER: usize = 3;
pub const INPUT: usize = 4;
pub const ORDERS: usize = 5;
pub const FOREIGN: usize = 6;
pub const FIRM: usize = 7;
pub const TRANSPORT: usize = 8;

/// What closes capacity in a season, shares of the capacity of every cell (`state * products + product`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Disturbance {
    pub flood: Vec<f64>,
    pub shortage: Vec<f64>,
    pub outage: Option<Outage>,
    /// Imports that do not arrive and demand from abroad that is missing (`foreign.rs`); needs the foreign tables of the package.
    pub foreign: Option<Closure>,
    /// Deliveries that closed transport links stop.
    pub transport: Option<Carriage>,
}

/// What arrives of the deliveries in a season with closed transport links.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carriage {
    /// Index in `open` by week; `None`: everything arrives.
    pub weeks: [Option<usize>; WEEKS],
    pub open: Vec<Open>,
}

/// Shares of the deliveries that arrive.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Open {
    /// Of product `i` from state `r` to state `s`: `(i * states + r) * states + s`.
    pub home: Vec<f64>,
    /// Of the imports by buying state and product, `state * products + product`.
    pub imports: Vec<f64>,
}

impl Carriage {
    fn at(&self, week: usize) -> Option<&Open> {
        self.open.get(self.weeks[week]?)
    }

    /// The same shares for states that are parts of others: `parent` gives the state of every new one.
    pub(super) fn split(&self, parent: &[usize], n: usize, m: usize) -> Self {
        let new = parent.len();
        let open = self.open.iter().map(|o| Open {
            home: (0..n * new * new)
                .map(|k| {
                    let (i, r, s) = (k / (new * new), parent[k / new % new], parent[k % new]);
                    o.home[(i * m + r) * m + s]
                })
                .collect(),
            imports: (0..new * n)
                .map(|c| o.imports[parent[c / n] * n + c % n])
                .collect(),
        });
        Self {
            weeks: self.weeks,
            open: open.collect(),
        }
    }
}

/// Outage of supplies that nobody can store, by state and week (`state * WEEKS + week`), share of the demand served, 0 to 1; an empty
/// list means full supply.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Outage {
    pub electricity: Vec<f64>,
    pub water: Vec<f64>,
    /// Share of the output of the season that every cell loses directly by the outage of electricity, when the caller knows it (with
    /// hours without loss and the time to start again); it replaces `dependence x missing share` and is spread over the weeks
    /// like the missing electricity.
    pub closed: Option<Vec<f64>>,
}

impl Disturbance {
    /// Capacity closed by floods alone, for all weeks alike.
    pub fn flood(closed: Vec<f64>) -> Self {
        Self {
            shortage: vec![0.0; closed.len()],
            flood: closed,
            ..Self::default()
        }
    }

    /// Closed share of a cell without the outages.
    pub fn closed(&self, cell: usize) -> f64 {
        1.0 - (1.0 - self.flood[cell]) * (1.0 - self.shortage[cell])
    }
}

impl Outage {
    /// Missing share of a supply in a state and week.
    fn missing(served: &[f64], state: usize, week: usize) -> f64 {
        1.0 - served
            .get(state * WEEKS + week)
            .copied()
            .unwrap_or(1.0)
            .clamp(0.0, 1.0)
    }

    /// Capacity of a cell closed in a week by the outage of electricity.
    fn by_electricity(&self, state: usize, cell: usize, week: usize, dependence: f64) -> f64 {
        let missing = Self::missing(&self.electricity, state, week);
        let Some(closed) = self.closed.as_ref() else {
            return dependence * missing;
        };
        let all: f64 = (0..WEEKS)
            .map(|w| Self::missing(&self.electricity, state, w))
            .sum();
        let share = if all > 0.0 {
            missing / all
        } else {
            1.0 / WEEKS as f64
        };
        (closed[cell] * WEEKS as f64 * share).clamp(0.0, 1.0)
    }
}

/// The undisturbed week of a regional table.
#[derive(Clone, Debug)]
pub struct Baseline {
    pub(super) n: usize,
    pub(super) m: usize,
    /// Coefficients `a[i * n + j]` above zero by using industry: `(supplier, value, critical)`.
    pub(super) inputs: Vec<Vec<(usize, f64, bool)>>,
    /// Weekly output, final demand of the state's buyers and exports by cell (`state * n + product`).
    pub(super) output: Vec<f64>,
    pub(super) home: Vec<f64>,
    pub(super) exports: Vec<f64>,
    pub(super) value_added: Vec<f64>,
    pub(super) trade: Vec<f64>,
    pub(super) storable: Vec<bool>,
    /// Dependence of every product on electricity and on water, share of the output lost without it.
    pub(super) dependence: [Vec<f64>; 2],
    /// Products that carry electricity and water.
    pub(super) carriers: [Option<usize>; 2],
    /// Foreign links and the imported inputs above zero by using industry, `(product, coefficient, critical)`; `None` in a package
    /// without them.
    pub(super) foreign: Option<Abroad>,
    /// Buyers that change suppliers at a speed of their own, `(product, buying state, share per week)`: the customers of a
    /// failed firm on the table of the firm network. Empty on the table of the states.
    pub(super) change: Vec<(usize, usize, f64)>,
    /// Stock of the inputs that the industry of every product holds, weeks of use; empty: `shocks.stock_days` for all.
    pub(super) stock: Vec<f64>,
}

/// Stocks and trade shares while a disturbance lasts.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShockState {
    /// Stock (goods) or last delivery (services) of every input of every cell, in the order of `Baseline::inputs`, relative to
    /// the use of an undisturbed week.
    pub(super) store: Vec<f64>,
    pub(super) trade: Vec<f64>,
    /// Output of the last week by cell over the undisturbed one.
    pub(super) activity: Vec<f64>,
    /// Share of its orders of product `i` that state `s` did not get from state `r`, summed over the weeks a stock remembers (services:
    /// the last week), `(i * m + r) * m + s`: the cause of a missing input.
    #[serde(default)]
    pub(super) missed: Vec<f64>,
    /// Stocks of the imported inputs of every cell, in the order of the imported inputs, weeks of use; empty while no import was
    /// closed.
    #[serde(default)]
    pub(super) imported: Vec<f64>,
    /// The part of `missed` that closed transport links stopped, and the missing share of the imports of every state and product
    /// that they and closures abroad stopped (`[transport, abroad]`, `state * products + product`), remembered like `missed`. Empty,
    /// and absent from a save, while no link was closed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) blocked: Vec<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) late: Vec<[f64; 2]>,
    /// Direct and total loss since the disturbance began, million EUR of value added.
    pub direct_meur: f64,
    pub total_meur: f64,
}

/// Foreign links, the imported inputs of every industry as `(product, coefficient, critical)`, and the share replaced.
type Abroad = (Foreign, Vec<Vec<(usize, f64, bool)>>, f64);

/// Losses of a season.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loss {
    /// Value added lost over that of the undisturbed season, by cell (negative: a gain from redirected orders).
    pub cells: Vec<f64>,
    pub direct_meur: f64,
    pub total_meur: f64,
    /// Loss of every cell by cause, million EUR of value added; the causes of a cell add up to its loss.
    pub parts: Vec<[f64; CAUSES]>,
    /// The part [`INPUT`] by `(cell, supplying cell)`, million EUR.
    pub links: BTreeMap<(usize, usize), f64>,
    /// The part [`FOREIGN`] by `(cell, imported product)`, million EUR.
    pub imports: BTreeMap<(usize, usize), f64>,
    /// Of the part [`INPUT`], what a failed firm did not deliver, by `(cell, node of the network)`, million EUR (`chains.rs`).
    pub firms: BTreeMap<(usize, usize), f64>,
    /// Share of the output of the season that a customer with a link to a failed firm loses, by node (`chains.rs`).
    pub customers: BTreeMap<usize, f64>,
}

impl Loss {
    /// Adds the cost of detours to the loss of the cells that pay it, million EUR of the table by cell: it lowers their value added, at most
    /// to nothing.
    pub fn charge(&mut self, extra: &[f64], base: &Baseline) {
        for (c, meur) in extra.iter().enumerate().filter(|x| *x.1 > 0.0) {
            let season = WEEKS as f64 * base.value_added[c];
            let meur = meur.min(season * (1.0 - self.cells[c]).max(0.0));
            if meur > 0.0 {
                self.cells[c] += meur / season;
                self.parts[c][TRANSPORT] += meur;
                self.total_meur += meur;
            }
        }
    }
}

impl Baseline {
    pub fn new(t: &Tables, rules: &ShockRules) -> Self {
        let (products, coefficients, c) = (&t.products, &t.coefficients, &t.cells);
        let (n, m) = (products.len(), t.states.len());
        let storable: Vec<bool> = products
            .iter()
            .map(|p| {
                p.chars()
                    .next()
                    .is_some_and(|c| rules.storable_sections.value.contains(c))
                    && !rules.not_storable.value.contains(p)
            })
            .collect();
        // Critical: goods and energy above a share of cost; services do not stop production within a season.
        let goods: Vec<bool> = products
            .iter()
            .zip(&storable)
            .map(|(p, s)| *s || rules.not_storable.value.contains(p))
            .collect();
        // With the ratings an input stops an industry only where it is rated so; an industry without ratings keeps the share.
        let rated: Vec<bool> = (0..n * n)
            .map(|k| {
                let (i, j) = (k / n, k % n);
                if !rules.critical_by_rating.value {
                    return true;
                }
                let Some(of) = rules::by_prefix_ref(&rules.input_ratings.value, &products[j])
                else {
                    return true;
                };
                rules::by_prefix(of, &products[i]) >= rules.critical_rating.value
            })
            .collect();
        let critical = |i: usize, j: usize, a: f64| {
            goods[i] && a > rules.critical_share.value && rated[i * n + j]
        };
        let inputs = (0..n)
            .map(|j| {
                (0..n)
                    .filter(|i| coefficients[i * n + j] > 0.0)
                    .map(|i| {
                        let a = coefficients[i * n + j];
                        (i, a, critical(i, j, a))
                    })
                    .collect()
            })
            .collect();
        let week = |v: &[f64]| v.iter().map(|x| x / 52.0).collect::<Vec<f64>>();
        Self {
            n,
            m,
            inputs,
            output: week(&c.output),
            home: week(&t.home_demand()),
            exports: week(&c.demand[EXPORTS]),
            value_added: week(&c.value_added),
            trade: c.trade.clone(),
            storable,
            change: Vec::new(),
            stock: if rules.stock_by_product.value || rules.stock_by_materials.value {
                let all = rules.stock_days.value;
                let of = |on: bool, table: &BTreeMap<String, f64>, p: &str| {
                    on.then(|| rules::by_prefix_ref(table, p).copied())
                        .flatten()
                };
                // The solver steps in weeks and an industry makes at most what its stock holds at the start of a week, so a
                // stock below a week would stop it with every delivery on time: it counts as one week.
                products
                    .iter()
                    .map(|p| {
                        let materials = of(
                            rules.stock_by_materials.value,
                            &rules.materials_days_by_product.value,
                            p,
                        );
                        let own = of(
                            rules.stock_by_product.value,
                            &rules.stock_days_by_product.value,
                            p,
                        );
                        (materials.or(own).unwrap_or(all) / 7.0).max(1.0)
                    })
                    .collect()
            } else {
                Vec::new()
            },
            dependence: [&rules.electricity_dependence, &rules.water_dependence].map(|d| {
                products
                    .iter()
                    .map(|p| rules::by_prefix(&d.value, p))
                    .collect()
            }),
            carriers: ["D", "E36"].map(|c| products.iter().position(|p| p == c)),
            foreign: t.foreign.as_ref().map(|f| {
                let list = (0..n)
                    .map(|j| {
                        (0..n)
                            .filter(|i| f.imports[i * n + j] > 0.0)
                            .map(|i| {
                                let a = f.imports[i * n + j];
                                (i, a, critical(i, j, a))
                            })
                            .collect()
                    })
                    .collect();
                (f.clone(), list, rules.foreign_replacement.value)
            }),
        }
    }

    /// Some industry stops without the import of this product.
    pub fn import_is_critical(&self, product: usize) -> bool {
        self.foreign.as_ref().is_some_and(|f| {
            f.1.iter()
                .flatten()
                .any(|(i, _, critical)| *i == product && *critical)
        })
    }

    /// Which products are goods, and the output of every product in a week.
    pub fn goods_and_output(&self) -> (Vec<bool>, Vec<f64>) {
        let output = (0..self.n)
            .map(|i| (0..self.m).map(|s| self.output[s * self.n + i]).sum())
            .collect();
        (self.storable.clone(), output)
    }

    /// Value added of an undisturbed season, million EUR.
    pub fn season_value_added(&self) -> f64 {
        WEEKS as f64 * self.value_added.iter().sum::<f64>()
    }

    /// Stock of the inputs of the industry of every product, weeks of use.
    pub(super) fn stocks(&self, rules: &ShockRules) -> Vec<f64> {
        let days = (rules.stock_days.value / 7.0).max(1.0);
        (0..self.n)
            .map(|j| self.stock.get(j).copied().unwrap_or(days))
            .collect()
    }

    pub(super) fn undisturbed(&self, rules: &ShockRules) -> ShockState {
        let stock = self.stocks(rules);
        let spare = 1.0 + rules.spare_capacity.value;
        ShockState {
            store: (0..self.m)
                .flat_map(|_| self.inputs.iter().enumerate())
                .flat_map(|(j, list)| list.iter().map(move |x| (j, x.0)))
                .map(|(j, i)| if self.storable[i] { stock[j] } else { spare })
                .collect(),
            trade: self.trade.clone(),
            activity: vec![1.0; self.n * self.m],
            missed: vec![0.0; self.trade.len()],
            imported: Vec::new(),
            blocked: Vec::new(),
            late: Vec::new(),
            direct_meur: 0.0,
            total_meur: 0.0,
        }
    }

    /// Closed capacity of every cell in a week by cause ([`FLOOD`] to [`WATER`]) and in total.
    fn closed(&self, d: &Disturbance, week: usize) -> Vec<([f64; 4], f64)> {
        (0..self.n * self.m)
            .map(|cell| {
                let (st, i) = (cell / self.n, cell % self.n);
                let (e, w) = d.outage.as_ref().map_or((0.0, 0.0), |o| {
                    let [electricity, water] = &self.dependence;
                    (
                        o.by_electricity(st, cell, week, electricity[i]),
                        water[i] * Outage::missing(&o.water, st, week),
                    )
                });
                let total = 1.0 - (1.0 - d.closed(cell)) * (1.0 - e) * (1.0 - w);
                let total = if e == 0.0 && w == 0.0 {
                    d.closed(cell)
                } else {
                    total
                };
                (
                    [d.flood[cell], d.shortage[cell], e, w],
                    total.clamp(0.0, 1.0),
                )
            })
            .collect()
    }

    /// Runs one season with the disturbance `d`. `state` carries stocks and orders from
    /// the season before; it is dropped when nothing is disturbed any more.
    pub fn season(
        &self,
        state: &mut Option<ShockState>,
        d: &Disturbance,
        rules: &ShockRules,
    ) -> Loss {
        let (n, m) = (self.n, self.m);
        let mut loss = Loss {
            cells: vec![0.0; n * m],
            parts: vec![[0.0; CAUSES]; n * m],
            ..Loss::default()
        };
        // Without an outage every week is alike.
        let weeks: Vec<Vec<([f64; 4], f64)>> = (0..if d.outage.is_some() { WEEKS } else { 1 })
            .map(|w| self.closed(d, w))
            .collect();
        let direct_season: f64 = weeks
            .iter()
            .flat_map(|w| w.iter().zip(&self.value_added))
            .map(|((_, c), v)| (WEEKS / weeks.len()) as f64 * c * v)
            .sum();
        // From abroad: share of the imports of every product that arrives, and of the export demand that remains.
        let abroad =
            self.foreign
                .as_ref()
                .zip(d.foreign.as_ref())
                .and_then(|((f, _, replacement), c)| {
                    c.is_active()
                        .then(|| (f.arriving(c, *replacement), f.ordering(c)))
                });
        let carriage = d
            .transport
            .as_ref()
            .filter(|c| c.weeks.iter().any(Option::is_some));
        let stopped = |f: &dyn Fn(&Open) -> &Vec<f64>| {
            carriage.is_some_and(|c| c.open.iter().any(|o| f(o).iter().any(|x| *x < 1.0)))
        };
        if direct_season <= 0.0 && state.is_none() && abroad.is_none() && carriage.is_none() {
            return loss;
        }
        let mut s = state.take().unwrap_or_else(|| self.undisturbed(rules));
        s.direct_meur += direct_season;
        // A save from before the causes were kept.
        s.missed.resize(self.trade.len(), 0.0);
        if carriage.is_some() {
            s.blocked.resize(self.trade.len(), 0.0);
            s.late.resize(n * m, [0.0; 2]);
        }
        let stock = self.stocks(rules);
        let imported = self.foreign.as_ref().map(|f| &f.1);
        // The stock of every imported input, in the order of `ShockState::imported`.
        let full = |list: &Vec<Vec<(usize, f64, bool)>>| -> Vec<f64> {
            (0..m)
                .flat_map(|_| list.iter().enumerate())
                .flat_map(|(j, l)| l.iter().map(move |_| j))
                .map(|j| stock[j])
                .collect()
        };
        let from_abroad = abroad.is_some() || stopped(&|o| &o.imports);
        if let (Some(list), true) = (imported, from_abroad && s.imported.is_empty()) {
            s.imported = full(list);
        }
        let foreign_stocks = imported.filter(|_| !s.imported.is_empty());
        let (spare, refill) = (
            1.0 + rules.spare_capacity.value,
            rules.stock_refill_weeks.value,
        );
        for week in 0..WEEKS {
            let closed = &weeks[week % weeks.len()];
            let open = carriage.and_then(|c| c.at(week));
            // 1. Orders of product i in state st, relative parts summed over the industries.
            let mut wanted = vec![0.0; n * m];
            let mut k = 0;
            for st in 0..m {
                for (j, list) in self.inputs.iter().enumerate() {
                    let x0 = self.output[st * n + j];
                    for (i, a, _) in list {
                        let more = if self.storable[*i] {
                            (stock[j] - s.store[k]) / refill
                        } else {
                            0.0
                        };
                        wanted[st * n + i] += a * x0 * (1.0 + more).max(0.0);
                        k += 1;
                    }
                }
            }
            let mut demand = self.exports.clone();
            if let Some((_, ordering)) = &abroad {
                for (c, x) in demand.iter_mut().enumerate() {
                    *x *= ordering[c % n];
                }
            }
            for i in 0..n {
                for r in 0..m {
                    for st in 0..m {
                        demand[r * n + i] += s.trade[(i * m + r) * m + st]
                            * (wanted[st * n + i] + self.home[st * n + i]);
                    }
                }
            }
            // 2. Output.
            let mut k = 0;
            let mut kf = 0;
            let mut fill = vec![1.0; n * m];
            for st in 0..m {
                for (j, list) in self.inputs.iter().enumerate() {
                    let cell = st * n + j;
                    let x0 = self.output[cell];
                    let mut limit = f64::INFINITY;
                    let mut scarce = 0;
                    for (i, _, critical) in list {
                        if *critical && s.store[k] < limit {
                            (limit, scarce) = (s.store[k], *i);
                        }
                        k += 1;
                    }
                    // An imported input that is scarcer than every domestic one.
                    let mut from_abroad = None;
                    if let Some(lists) = foreign_stocks {
                        for (i, _, critical) in &lists[j] {
                            if *critical && s.imported[kf] < limit {
                                limit = s.imported[kf];
                                from_abroad = Some(*i);
                            }
                            kf += 1;
                        }
                    }
                    let (causes, c) = &closed[cell];
                    let c = *c;
                    let capacity = x0 * if c > 0.0 { 1.0 - c } else { spare };
                    let x = capacity.min(demand[cell]).min(limit * x0).max(0.0);
                    s.activity[cell] = if x0 > 0.0 { x / x0 } else { 1.0 };
                    if demand[cell] > 1e-12 {
                        // What the grid does not deliver in an outage is already the closed capacity of its users.
                        let cut = match self.carriers.iter().position(|p| *p == Some(j)) {
                            Some(k) => causes[ELECTRICITY + k],
                            None => 0.0,
                        };
                        let asked = demand[cell] * (1.0 - cut);
                        fill[cell] = if x < asked { x / asked } else { 1.0 };
                    }
                    let lost = (1.0 - s.activity[cell]) * self.value_added[cell];
                    loss.cells[cell] += lost;
                    // Causes.
                    let direct = if x0 > 0.0 {
                        c * self.value_added[cell]
                    } else {
                        0.0
                    };
                    let sum: f64 = causes.iter().sum();
                    let parts = &mut loss.parts[cell];
                    if sum > 0.0 {
                        for (p, share) in parts.iter_mut().zip(causes) {
                            *p += direct * share / sum;
                        }
                    }
                    let more = lost - direct;
                    if let (true, Some(i)) = (
                        more > 0.0 && limit * x0 <= demand[cell].min(capacity),
                        from_abroad,
                    ) {
                        let [late, closed] = s.late.get(st * n + i).copied().unwrap_or_default();
                        let more = if late > 0.0 {
                            let part = more * late / (late + closed);
                            parts[TRANSPORT] += part;
                            more - part
                        } else {
                            more
                        };
                        if more > 0.0 {
                            parts[FOREIGN] += more;
                            *loss.imports.entry((cell, i)).or_default() += more;
                        }
                    } else if more > 0.0 && limit * x0 <= demand[cell].min(capacity) {
                        let at = |r: usize| (scarce * m + r) * m + st;
                        let blocked = |r: usize| s.blocked.get(at(r)).copied().unwrap_or(0.0);
                        let missed: f64 = (0..m).map(|r| s.missed[at(r)]).sum();
                        let stopped: f64 = (0..m).map(blocked).sum();
                        if stopped > 0.0 {
                            let part = more * (stopped / missed).min(1.0);
                            parts[TRANSPORT] += part;
                            parts[INPUT] += more - part;
                        } else {
                            parts[INPUT] += more;
                        }
                        for r in 0..m {
                            let share = if missed > 0.0 {
                                (s.missed[at(r)] - blocked(r)).max(0.0) / missed
                            } else {
                                s.trade[at(r)]
                            };
                            if share > 0.0 {
                                *loss.links.entry((cell, r * n + scarce)).or_default() +=
                                    more * share;
                            }
                        }
                    } else {
                        parts[ORDERS] += more;
                    }
                }
            }
            // 3. Deliveries, 4. stocks.
            let mut got = vec![0.0; n * m];
            for i in 0..n {
                for st in 0..m {
                    // What a supplier of state r delivers, over what is ordered from it.
                    let sent = |at: usize, r: usize| match open {
                        Some(o) => fill[r * n + i] * o.home[at],
                        None => fill[r * n + i],
                    };
                    let g: f64 = (0..m)
                        .map(|r| {
                            let at = (i * m + r) * m + st;
                            s.trade[at] * sent(at, r)
                        })
                        .sum();
                    got[st * n + i] = g + (1.0 - g).max(0.0) * rules.import_replacement.value;
                    let kept = if self.storable[i] {
                        1.0 - 1.0 / refill
                    } else {
                        0.0
                    };
                    for r in 0..m {
                        let at = (i * m + r) * m + st;
                        s.missed[at] = kept * s.missed[at] + s.trade[at] * (1.0 - sent(at, r));
                        if let Some(b) = s.blocked.get_mut(at) {
                            *b = kept * *b + s.trade[at] * (fill[r * n + i] - sent(at, r));
                        }
                    }
                }
            }
            let mut k = 0;
            for st in 0..m {
                for (j, list) in self.inputs.iter().enumerate() {
                    let used = s.activity[st * n + j];
                    for (i, ..) in list {
                        let g = got[st * n + i];
                        s.store[k] = if self.storable[*i] {
                            let order = (1.0 + (stock[j] - s.store[k]) / refill).max(0.0);
                            (s.store[k] + order * g - used).max(0.0)
                        } else {
                            // Used in the week in which it comes. Users save as much of it as a producer can do more: a shortage below
                            // the spare capacity stops nothing. Without this margin the rounding of the tables would grow in
                            // the electricity that power stations use themselves.
                            g * spare
                        };
                        k += 1;
                    }
                }
            }
            for (c, x) in s.late.iter_mut().enumerate() {
                let g = abroad.as_ref().map_or(1.0, |a| a.0[c % n]);
                let lines = open.map_or(1.0, |o| o.imports[c]);
                let kept = 1.0 - 1.0 / refill;
                *x = [kept * x[0] + g * (1.0 - lines), kept * x[1] + 1.0 - g];
            }
            // Stocks of the imported inputs: what arrives, minus use.
            if let Some(lists) = foreign_stocks {
                let mut kf = 0;
                for st in 0..m {
                    for (j, list) in lists.iter().enumerate() {
                        let used = s.activity[st * n + j];
                        for (i, ..) in list {
                            let g = abroad.as_ref().map_or(1.0, |a| a.0[*i])
                                * open.map_or(1.0, |o| o.imports[st * n + i]);
                            // What is closed abroad cannot be ordered: the arrivals are at most the open share of the normal flow.
                            let order = (1.0 + (stock[j] - s.imported[kf]) / refill).max(0.0);
                            let arrives = if g < 1.0 { order.min(g) } else { order };
                            s.imported[kf] = (s.imported[kf] + arrives - used).max(0.0);
                            kf += 1;
                        }
                    }
                }
            }
            // 5. Suppliers.
            let change = rules.supplier_change_per_week.value;
            let back = rules.supplier_return_per_week.value;
            for i in 0..n {
                for st in 0..m {
                    let at = |r: usize| (i * m + r) * m + st;
                    let sent = |r: usize| match open {
                        Some(o) => fill[r * n + i] * o.home[at(r)],
                        None => fill[r * n + i],
                    };
                    let mut sum = 0.0;
                    let change = self
                        .change
                        .iter()
                        .find(|x| x.0 == i && x.1 == st)
                        .map_or(change, |x| x.2);
                    for r in 0..m {
                        let t = &mut s.trade[at(r)];
                        *t *= 1.0 + change * (sent(r) - 1.0);
                        sum += *t;
                    }
                    (0..m).for_each(|r| s.trade[at(r)] /= sum.max(1e-12));
                    // Buyers return to a supplier as far as it delivers, and leave those above their normal share for it. A loss
                    // elsewhere does not hold them up.
                    let short = |r: usize, trade: &[f64]| self.trade[at(r)] - trade[at(r)];
                    let (mut missing, mut returned) = (0.0, 0.0);
                    for r in 0..m {
                        let d = short(r, &s.trade).max(0.0);
                        missing += d;
                        returned += d * sent(r);
                    }
                    if missing <= 0.0 {
                        continue;
                    }
                    for r in 0..m {
                        let d = short(r, &s.trade);
                        let part = if d > 0.0 { sent(r) } else { returned / missing };
                        s.trade[at(r)] += back * d * part;
                    }
                }
            }
        }
        loss.direct_meur = direct_season;
        loss.total_meur = loss.cells.iter().sum();
        s.total_meur += loss.total_meur;
        for (l, v) in loss.cells.iter_mut().zip(&self.value_added) {
            *l = if *v > 0.0 {
                *l / (WEEKS as f64 * v)
            } else {
                0.0
            };
        }
        let calm = s.activity.iter().all(|a| (a - 1.0).abs() < 1e-3)
            && s.trade
                .iter()
                .zip(&self.trade)
                .all(|(a, b)| (a - b).abs() < 0.01);
        // The stocks of imports are full again: they are no longer followed.
        if !from_abroad
            && imported.is_some_and(|list| {
                s.imported
                    .iter()
                    .zip(full(list))
                    .all(|(x, days)| (x - days).abs() < 1e-3 * days)
            })
        {
            s.imported.clear();
        }
        // Nothing of a closed line is left in the stocks.
        if carriage.is_none()
            && s.blocked.iter().all(|x| *x < 1e-6)
            && s.late.iter().all(|x| x[0] < 1e-6)
        {
            s.blocked = Vec::new();
            s.late = Vec::new();
        }
        if direct_season > 0.0
            || !calm
            || abroad.is_some()
            || carriage.is_some()
            || !s.imported.is_empty()
        {
            *state = Some(s);
        }
        loss
    }

    /// Smallest stock of a state, for the tests.
    #[cfg(test)]
    pub fn least_stock(state: &ShockState) -> f64 {
        state.store.iter().copied().fold(f64::INFINITY, f64::min)
    }
}
