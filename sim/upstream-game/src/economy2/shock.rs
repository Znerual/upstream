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

use super::rules::ShockRules;

/// Weeks of a season.
pub const WEEKS: usize = 13;

/// The undisturbed week of a regional table.
#[derive(Clone, Debug)]
pub struct Baseline {
    n: usize,
    m: usize,
    /// Coefficients `a[i * n + j]` above zero by using industry: `(supplier, value, critical)`.
    inputs: Vec<Vec<(usize, f64, bool)>>,
    /// Weekly output, final demand of the state's buyers and exports by cell (`state * n + product`).
    output: Vec<f64>,
    home: Vec<f64>,
    exports: Vec<f64>,
    value_added: Vec<f64>,
    trade: Vec<f64>,
    storable: Vec<bool>,
}

/// Stocks and trade shares while a disturbance lasts.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShockState {
    /// Stock (goods) or last delivery (services) of every input of every cell, in the order of `Baseline::inputs`, relative to
    /// the use of an undisturbed week.
    store: Vec<f64>,
    trade: Vec<f64>,
    /// Output of the last week by cell over the undisturbed one.
    activity: Vec<f64>,
    /// Direct and total loss since the disturbance began, million EUR of value added.
    pub direct_meur: f64,
    pub total_meur: f64,
}

/// Losses of a season.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loss {
    /// Value added lost over that of the undisturbed season, by cell (negative: a gain from redirected orders).
    pub cells: Vec<f64>,
    pub direct_meur: f64,
    pub total_meur: f64,
    /// The cap of the total loss took effect.
    pub capped: bool,
}

impl Baseline {
    /// `coefficients[i * n + j]`, cells by `state * n + product`, `trade[(i * m + r) * m + s]`, flows a year.
    pub fn new(
        coefficients: &[f64],
        output: &[f64],
        home: &[f64],
        exports: &[f64],
        value_added: &[f64],
        trade: &[f64],
        products: &[String],
        rules: &ShockRules,
    ) -> Self {
        let n = products.len();
        let m = output.len() / n;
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
        let inputs = (0..n)
            .map(|j| {
                (0..n)
                    .filter(|i| coefficients[i * n + j] > 0.0)
                    .map(|i| {
                        let a = coefficients[i * n + j];
                        (i, a, goods[i] && a > rules.critical_share.value)
                    })
                    .collect()
            })
            .collect();
        let week = |v: &[f64]| v.iter().map(|x| x / 52.0).collect::<Vec<f64>>();
        Self {
            n,
            m,
            inputs,
            output: week(output),
            home: week(home),
            exports: week(exports),
            value_added: week(value_added),
            trade: trade.to_vec(),
            storable,
        }
    }

    /// Value added of an undisturbed season, million EUR.
    pub fn season_value_added(&self) -> f64 {
        WEEKS as f64 * self.value_added.iter().sum::<f64>()
    }

    fn undisturbed(&self, rules: &ShockRules) -> ShockState {
        let days = rules.stock_days.value / 7.0;
        let spare = 1.0 + rules.spare_capacity.value;
        ShockState {
            store: (0..self.m)
                .flat_map(|_| self.inputs.iter().flatten())
                .map(|(i, ..)| if self.storable[*i] { days } else { spare })
                .collect(),
            trade: self.trade.clone(),
            activity: vec![1.0; self.n * self.m],
            direct_meur: 0.0,
            total_meur: 0.0,
        }
    }

    /// Runs one season: `closed[cell]` is the share of the capacity that is lost in it. `state` carries stocks and orders from
    /// the season before; it is dropped when nothing is disturbed any more.
    pub fn season(
        &self,
        state: &mut Option<ShockState>,
        closed: &[f64],
        rules: &ShockRules,
    ) -> Loss {
        let (n, m) = (self.n, self.m);
        let direct_season: f64 = closed
            .iter()
            .zip(&self.value_added)
            .map(|(c, v)| WEEKS as f64 * c.clamp(0.0, 1.0) * v)
            .sum();
        let mut loss = Loss {
            cells: vec![0.0; n * m],
            ..Loss::default()
        };
        if direct_season <= 0.0 && state.is_none() {
            return loss;
        }
        let mut s = state.take().unwrap_or_else(|| self.undisturbed(rules));
        s.direct_meur += direct_season;
        let days = rules.stock_days.value / 7.0;
        let (spare, refill) = (
            1.0 + rules.spare_capacity.value,
            rules.stock_refill_weeks.value,
        );
        for _ in 0..WEEKS {
            // 1. Orders of product i in state st, relative parts summed over the industries.
            let mut wanted = vec![0.0; n * m];
            let mut k = 0;
            for st in 0..m {
                for (j, list) in self.inputs.iter().enumerate() {
                    let x0 = self.output[st * n + j];
                    for (i, a, _) in list {
                        let more = if self.storable[*i] {
                            (days - s.store[k]) / refill
                        } else {
                            0.0
                        };
                        wanted[st * n + i] += a * x0 * (1.0 + more).max(0.0);
                        k += 1;
                    }
                }
            }
            let mut demand = self.exports.clone();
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
            let mut fill = vec![1.0; n * m];
            for st in 0..m {
                for (j, list) in self.inputs.iter().enumerate() {
                    let cell = st * n + j;
                    let x0 = self.output[cell];
                    let mut limit = f64::INFINITY;
                    for (_, _, critical) in list {
                        if *critical {
                            limit = limit.min(s.store[k]);
                        }
                        k += 1;
                    }
                    let c = closed[cell].clamp(0.0, 1.0);
                    let capacity = x0 * if c > 0.0 { 1.0 - c } else { spare };
                    let x = capacity.min(demand[cell]).min(limit * x0).max(0.0);
                    s.activity[cell] = if x0 > 0.0 { x / x0 } else { 1.0 };
                    if demand[cell] > 1e-12 {
                        fill[cell] = (x / demand[cell]).min(1.0);
                    }
                    loss.cells[cell] += (1.0 - s.activity[cell]) * self.value_added[cell];
                }
            }
            // 3. Deliveries, 4. stocks.
            let mut got = vec![0.0; n * m];
            for i in 0..n {
                for st in 0..m {
                    let g: f64 = (0..m)
                        .map(|r| s.trade[(i * m + r) * m + st] * fill[r * n + i])
                        .sum();
                    got[st * n + i] = g + (1.0 - g).max(0.0) * rules.import_replacement.value;
                }
            }
            let mut k = 0;
            for st in 0..m {
                for (j, list) in self.inputs.iter().enumerate() {
                    let used = s.activity[st * n + j];
                    for (i, ..) in list {
                        let g = got[st * n + i];
                        s.store[k] = if self.storable[*i] {
                            let order = (1.0 + (days - s.store[k]) / refill).max(0.0);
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
            // 5. Suppliers.
            let change = rules.supplier_change_per_week.value;
            let back = if direct_season > 0.0 {
                0.0
            } else {
                rules.supplier_return_per_week.value
            };
            for i in 0..n {
                for st in 0..m {
                    let mut sum = 0.0;
                    for r in 0..m {
                        let t = &mut s.trade[(i * m + r) * m + st];
                        *t *= 1.0 + change * (fill[r * n + i] - 1.0);
                        sum += *t;
                    }
                    for r in 0..m {
                        let at = (i * m + r) * m + st;
                        let t = s.trade[at] / sum.max(1e-12);
                        s.trade[at] = t + back * (self.trade[at] - t);
                    }
                }
            }
        }
        // The cap holds for the whole disturbance.
        let room = rules.loss_cap.value * s.direct_meur - s.total_meur;
        let total: f64 = loss.cells.iter().sum();
        if total > room {
            let f = (room / total).max(0.0);
            loss.cells.iter_mut().for_each(|x| *x *= f);
            loss.capped = true;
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
        if direct_season > 0.0 || !calm {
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
