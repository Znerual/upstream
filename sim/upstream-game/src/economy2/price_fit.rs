//! Estimates of the price model (`prices.rs`) from the quarterly price record, with the years after `end` held out
//! (`docs/modules/economy.md`, section 5a). The results stand in the rules table; `examples/economy2_prices.rs` prints them.

use std::collections::BTreeMap;

use super::csv::Csv;
use super::cycle::{self, CONSUMERS, GDP, INTEREST};
use super::estimate::{Record, least_squares};
use super::prices::{CONSUMER_GROUPS, Costs, is_energy, is_service};
use super::split::National;

/// Quarterly series, 100 x log, NaN where nothing is published.
#[derive(Clone, Debug, Default)]
pub struct PriceRecord {
    pub first: i32,
    pub last: i32,
    series: BTreeMap<String, Vec<f64>>,
}

impl PriceRecord {
    /// Reads `prices.csv` of the inputs.
    pub fn parse(text: &str) -> Result<Self, String> {
        let t = Csv::parse("prices.csv", text)?;
        let (name, v) = (t.column("series")?, t.numbers("value")?);
        let q = (0..t.len())
            .map(|r| cycle::quarter_index(t.text(r, 0)).ok_or(format!("prices.csv row {}", r + 2)))
            .collect::<Result<Vec<_>, _>>()?;
        let (first, last) = (
            *q.iter().min().ok_or("prices.csv: empty")?,
            *q.iter().max().ok_or("prices.csv: empty")?,
        );
        let mut series: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for r in 0..t.len() {
            series
                .entry(t.text(r, name).into())
                .or_insert_with(|| vec![f64::NAN; (last - first + 1) as usize])
                [(q[r] - first) as usize] = 100.0 * v[r].ln();
        }
        Ok(Self {
            first,
            last,
            series,
        })
    }

    pub fn has(&self, name: &str) -> bool {
        self.series.contains_key(name)
    }

    /// Change over `span` quarters up to `q`.
    pub fn change(&self, name: &str, q: i32, span: i32) -> f64 {
        let at = |q: i32| -> f64 {
            usize::try_from(q - self.first)
                .ok()
                .and_then(|i| self.series.get(name)?.get(i).copied())
                .unwrap_or(f64::NAN)
        };
        at(q) - at(q - span)
    }
}

/// Inputs of every product as shares of its output.
#[derive(Clone, Debug)]
pub struct Shares {
    pub products: Vec<String>,
    pub domestic: Vec<f64>,
    pub imports: Vec<f64>,
    pub labour: Vec<f64>,
}

impl Shares {
    /// From the national table and `io_costs.csv`.
    pub fn new(national: &National, costs: &str, year: i32) -> Result<Self, String> {
        let n = national.products.len();
        let mut out = Self {
            products: national.products.clone(),
            domestic: national.coefficients(),
            imports: vec![0.0; n * n],
            labour: vec![0.0; n],
        };
        let t = Csv::parse("io_costs.csv", costs)?;
        let (y, p, u, v) = (
            t.numbers("year")?,
            t.column("product")?,
            t.column("use")?,
            t.numbers("meur")?,
        );
        let index = |name: &str| national.products.iter().position(|p| p == name);
        for r in (0..t.len()).filter(|r| y[*r] as i32 == year) {
            let j = index(t.text(r, u)).ok_or("io_costs.csv: unknown use")?;
            if national.output[j] <= 0.0 {
                continue;
            }
            let share = v[r] / national.output[j];
            match index(t.text(r, p)) {
                Some(i) => out.imports[i * n + j] = share,
                None => out.labour[j] = share,
            }
        }
        Ok(out)
    }

    fn n(&self) -> usize {
        self.products.len()
    }

    /// Imported inputs of the buyers from the products that `f` selects.
    fn imported(&self, f: impl Fn(&str) -> bool) -> Vec<f64> {
        let n = self.n();
        (0..n)
            .map(|j| {
                (0..n)
                    .filter(|i| f(&self.products[*i]))
                    .map(|i| self.imports[i * n + j])
                    .sum()
            })
            .collect()
    }

    /// The table of a package, with the weights of the consumer price index and the shocks of the import prices.
    pub fn costs(&self, consumer: [f64; 4], shocks: Vec<(i32, [f64; 2])>) -> Costs {
        Costs {
            labour: self.labour.clone(),
            import_energy: self.imported(is_energy),
            import_goods: self.imported(|p| !is_energy(p) && !is_service(p)),
            import_services: self.imported(is_service),
            consumer,
            shocks,
        }
    }
}

/// Reads `consumer_weights.csv`.
pub fn consumer_weights(text: &str) -> Result<[f64; 4], String> {
    let t = Csv::parse("consumer_weights.csv", text)?;
    let (g, w) = (t.column("group")?, t.numbers("weight")?);
    let mut out = [0.0; 4];
    for (k, name) in CONSUMER_GROUPS.iter().enumerate() {
        let r = (0..t.len()).find(|r| t.text(*r, g) == *name);
        out[k] = w[r.ok_or(format!("consumer_weights.csv: no {name}"))?];
    }
    Ok(out)
}

/// A row of a regression: series, quarter, regressors, dependent variable.
pub type Row = (usize, i32, Vec<f64>, f64);

/// Least squares with a mean per series and season.
#[derive(Clone, Debug)]
pub struct Fit {
    pub b: Vec<f64>,
    /// Standard errors robust to correlation between the series and over four quarters (Driscoll and Kraay 1998).
    pub error: Vec<f64>,
    /// Error of the sum of the coefficients.
    pub sum_error: f64,
    pub rows: usize,
    pub r2: f64,
    means: BTreeMap<(usize, i32), (Vec<f64>, f64)>,
}

/// Lags of the covariance between quarters.
const LAGS: i32 = 4;

impl Fit {
    pub fn new(rows: &[Row]) -> Option<Self> {
        let rows: Vec<&Row> = rows
            .iter()
            .filter(|r| r.3.is_finite() && r.2.iter().all(|x| x.is_finite()))
            .collect();
        let k = rows.first()?.2.len();
        let mut means: BTreeMap<(usize, i32), (Vec<f64>, f64)> = BTreeMap::new();
        let mut count: BTreeMap<(usize, i32), f64> = BTreeMap::new();
        for r in &rows {
            let key = (r.0, r.1.rem_euclid(4));
            let m = means.entry(key).or_insert_with(|| (vec![0.0; k], 0.0));
            m.0.iter_mut().zip(&r.2).for_each(|(m, x)| *m += x);
            m.1 += r.3;
            *count.entry(key).or_default() += 1.0;
        }
        for (key, m) in &mut means {
            let c = count[key];
            m.0.iter_mut().for_each(|x| *x /= c);
            m.1 /= c;
        }
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        for r in &rows {
            let m = &means[&(r.0, r.1.rem_euclid(4))];
            xs.push(
                r.2.iter()
                    .zip(&m.0)
                    .map(|(x, m)| x - m)
                    .collect::<Vec<f64>>(),
            );
            ys.push(r.3 - m.1);
        }
        let b = least_squares(&xs, &ys)?;
        // Scores by quarter.
        let mut score: BTreeMap<i32, Vec<f64>> = BTreeMap::new();
        let mut left = 0.0;
        for ((r, x), y) in rows.iter().zip(&xs).zip(&ys) {
            let e = y - x.iter().zip(&b).map(|(x, b)| x * b).sum::<f64>();
            left += e * e;
            let s = score.entry(r.1).or_insert_with(|| vec![0.0; k]);
            s.iter_mut().zip(x).for_each(|(s, x)| *s += x * e);
        }
        let mut meat = vec![vec![0.0; k]; k];
        for (q, s) in &score {
            for lag in 0..=LAGS {
                let Some(o) = score.get(&(q - lag)) else {
                    continue;
                };
                let w = 1.0 - f64::from(lag) / f64::from(LAGS + 1);
                for i in 0..k {
                    for j in 0..k {
                        meat[i][j] += if lag == 0 {
                            s[i] * o[j]
                        } else {
                            w * (s[i] * o[j] + o[i] * s[j])
                        };
                    }
                }
            }
        }
        // Columns of the inverse of X'X.
        let inverse: Vec<Vec<f64>> = (0..k)
            .map(|c| {
                let square: Vec<Vec<f64>> = (0..k)
                    .map(|i| {
                        (0..k)
                            .map(|j| xs.iter().map(|x| x[i] * x[j]).sum())
                            .collect()
                    })
                    .collect();
                let unit: Vec<f64> = (0..k).map(|i| f64::from(u8::from(i == c))).collect();
                solve(square, unit)
            })
            .collect::<Option<_>>()?;
        let variance = |u: &[f64]| -> f64 {
            let v: Vec<f64> = (0..k)
                .map(|i| (0..k).map(|j| inverse[j][i] * u[j]).sum())
                .collect();
            (0..k)
                .flat_map(|i| (0..k).map(move |j| (i, j)))
                .map(|(i, j)| v[i] * meat[i][j] * v[j])
                .sum()
        };
        let unit = |c: usize| -> Vec<f64> { (0..k).map(|i| f64::from(u8::from(i == c))).collect() };
        Some(Self {
            error: (0..k).map(|c| variance(&unit(c)).max(0.0).sqrt()).collect(),
            sum_error: variance(&vec![1.0; k]).max(0.0).sqrt(),
            rows: rows.len(),
            r2: 1.0 - left / ys.iter().map(|y| y * y).sum::<f64>(),
            b,
            means,
        })
    }

    pub fn sum(&self) -> f64 {
        self.b.iter().sum()
    }

    /// Mean of the dependent variable of a series in a season of the estimate.
    pub fn mean(&self, series: usize, q: i32) -> f64 {
        self.means
            .get(&(series, q.rem_euclid(4)))
            .map_or(f64::NAN, |m| m.1)
    }

    pub fn predict(&self, r: &Row) -> f64 {
        self.means
            .get(&(r.0, r.1.rem_euclid(4)))
            .map_or(f64::NAN, |(x, y)| {
                y + r
                    .2
                    .iter()
                    .zip(x)
                    .zip(&self.b)
                    .map(|((v, m), b)| b * (v - m))
                    .sum::<f64>()
            })
    }

    /// Root mean square error on other rows: this fit, and the mean of the estimate as forecast.
    pub fn outside(&self, rows: &[Row]) -> (f64, f64, usize) {
        let e: Vec<(f64, f64)> = rows
            .iter()
            .map(|r| (r.3 - self.predict(r), r.3 - self.mean(r.0, r.1)))
            .filter(|e| e.0.is_finite() && e.1.is_finite())
            .collect();
        let n = e.len().max(1) as f64;
        (
            (e.iter().map(|x| x.0 * x.0).sum::<f64>() / n).sqrt(),
            (e.iter().map(|x| x.1 * x.1).sum::<f64>() / n).sqrt(),
            e.len(),
        )
    }
}

fn solve(square: Vec<Vec<f64>>, right: Vec<f64>) -> Option<Vec<f64>> {
    // The normal equations of a square system give the same solution, but square its condition; the systems here are small and
    // well conditioned after the means are taken out.
    least_squares(&square, &right)
}

/// Price model on the record.
pub struct PriceData<'a> {
    pub record: &'a PriceRecord,
    pub shares: &'a Shares,
}

/// Groups of the pass-through: name, products.
pub const GROUPS: [(&str, &[&str]); 3] = [
    ("food", &["C10-12"]),
    ("materials", &["C16", "C17", "C20", "C22", "C23", "C24"]),
    (
        "finished",
        &[
            "C13-15", "C18", "C21", "C25", "C26", "C27", "C28", "C29", "C30", "C31_32", "C33",
        ],
    ),
];

impl PriceData<'_> {
    /// Change of the price of a domestic supply: its own series, else the import price, else the consumer price of services.
    fn home(&self, p: &str, q: i32) -> f64 {
        let own = format!("price:{p}");
        if self.record.has(&own) {
            self.record.change(&own, q, 1)
        } else {
            self.away(p, q)
        }
    }

    fn away(&self, p: &str, q: i32) -> f64 {
        // Farm, forest and fish products have no price series here: the import price of food.
        let name = if p.starts_with('A') { "C10-12" } else { p };
        let (own, home) = (format!("import:{name}"), format!("price:{name}"));
        if self.record.has(&own) {
            self.record.change(&own, q, 1)
        } else if self.record.has(&home) {
            self.record.change(&home, q, 1)
        } else {
            self.record.change("hicp:services", q, 1)
        }
    }

    /// Mean quarterly wage growth of the past year: the index is noisy from quarter to quarter.
    fn wage(&self, q: i32) -> f64 {
        self.record.change("wage", q, 4) / 4.0
    }

    /// Change of the unit cost of product `j` without its own price.
    pub fn cost(&self, j: usize, q: i32) -> f64 {
        self.cost_with(j, q, &|_| None)
    }

    /// As [`Self::cost`] with some domestic prices given.
    fn cost_with(&self, j: usize, q: i32, given: &dyn Fn(usize) -> Option<f64>) -> f64 {
        let (s, n) = (self.shares, self.shares.n());
        let mut sum = s.labour[j] * self.wage(q);
        for (i, p) in s.products.iter().enumerate() {
            let (a, m) = (s.domestic[i * n + j], s.imports[i * n + j]);
            if a > 0.0 && i != j {
                sum += a * given(i).unwrap_or_else(|| self.home(p, q));
            }
            if m > 0.0 {
                sum += m * self.away(p, q);
            }
        }
        sum / (1.0 - s.domestic[j * n + j])
    }

    pub fn product(&self, name: &str) -> Option<usize> {
        self.shares.products.iter().position(|p| p == name)
    }

    /// Rows of a group: price change on the cost changes of three quarters.
    pub fn rows(&self, products: &[&str], from: i32, to: i32) -> Vec<Row> {
        let mut out = Vec::new();
        for j in products.iter().filter_map(|p| self.product(p)) {
            let p = format!("price:{}", self.shares.products[j]);
            for q in from..=to {
                let x = (0..3).map(|k| self.cost(j, q - k)).collect();
                out.push((j, q, x, self.record.change(&p, q, 1)));
            }
        }
        out
    }

    /// Cumulated error of the producer prices from `from` to `to`, simulated from import prices, wages, services and energy with
    /// the pass-through `b(product)`: root mean squares of the model, of the mean of the estimate and of an autoregression.
    pub fn simulate(
        &self,
        fits: &[(&[&str], Vec<f64>)],
        est: (i32, i32),
        from: i32,
        to: i32,
    ) -> [f64; 3] {
        let made: Vec<(usize, &Vec<f64>)> = fits
            .iter()
            .flat_map(|(l, b)| l.iter().map(move |p| (p, b)))
            .filter_map(|(p, b)| self.product(p).map(|j| (j, b)))
            .collect();
        let actual = |j: usize, q: i32| {
            self.record
                .change(&format!("price:{}", self.shares.products[j]), q, 1)
        };
        let mean = |f: &dyn Fn(i32) -> f64, season: i32| -> f64 {
            let v: Vec<f64> = (est.0..=est.1)
                .filter(|q| q.rem_euclid(4) == season)
                .map(f)
                .filter(|x| x.is_finite())
                .collect();
            v.iter().sum::<f64>() / v.len() as f64
        };
        let mut state: BTreeMap<(usize, i32), f64> = BTreeMap::new();
        let mut cost: BTreeMap<(usize, i32), f64> = BTreeMap::new();
        for (j, _) in &made {
            for q in from - 3..from {
                cost.insert((*j, q), self.cost(*j, q));
            }
        }
        let normal: BTreeMap<(usize, i32), f64> = made
            .iter()
            .flat_map(|(j, b)| (0..4).map(move |s| (*j, *b, s)))
            .map(|(j, b, s)| {
                let f = |q: i32| {
                    actual(j, q)
                        - (0..3)
                            .map(|k| b[k as usize] * self.cost(j, q - k))
                            .sum::<f64>()
                };
                ((j, s), mean(&f, s))
            })
            .collect();
        for q in from..=to {
            made.iter().for_each(|(j, _)| {
                state.insert((*j, q), 0.0);
            });
            for _ in 0..60 {
                for (j, b) in &made {
                    let c = self.cost_with(*j, q, &|i| state.get(&(i, q)).copied());
                    cost.insert((*j, q), c);
                    let x: f64 = (0..3).map(|k| b[k as usize] * cost[&(*j, q - k)]).sum();
                    state.insert((*j, q), normal[&(*j, q.rem_euclid(4))] + x);
                }
            }
        }
        let mut sums = [0.0; 3];
        let mut count = 0.0;
        for (j, _) in &made {
            let pairs: (Vec<Vec<f64>>, Vec<f64>) = (est.0 + 1..=est.1)
                .map(|q| (vec![1.0, actual(*j, q - 1)], actual(*j, q)))
                .filter(|(x, y)| x[1].is_finite() && y.is_finite())
                .unzip();
            let Some(ar) = least_squares(&pairs.0, &pairs.1) else {
                continue;
            };
            let (mut e, mut last) = ([0.0; 3], actual(*j, from - 1));
            for q in from..=to {
                let y = actual(*j, q);
                last = ar[0] + ar[1] * last;
                e[0] += state[&(*j, q)] - y;
                e[1] += mean(&|q| actual(*j, q), q.rem_euclid(4)) - y;
                e[2] += last - y;
                if e.iter().all(|x| x.is_finite()) {
                    sums.iter_mut().zip(e).for_each(|(s, e)| *s += e * e);
                    count += 1.0;
                }
            }
        }
        sums.map(|s| (s / f64::max(count, 1.0)).sqrt())
    }

    /// Weighted change of import prices: energy or goods, weights: all imports of the industries.
    pub fn imports(&self, energy: bool, q: i32) -> f64 {
        let (s, n) = (self.shares, self.shares.n());
        let (mut sum, mut weight) = (0.0, 0.0);
        for (i, p) in s.products.iter().enumerate() {
            // Without the products that have no import price of their own.
            if is_service(p)
                || is_energy(p) != energy
                || !self.record.has(&format!("import:{p}"))
                || p == "D"
            {
                continue;
            }
            let (w, x) = (
                s.imports[i * n..(i + 1) * n].iter().sum::<f64>(),
                self.away(p, q),
            );
            // Some series begin later: the others stand for them.
            if x.is_finite() {
                sum += w * x;
                weight += w;
            }
        }
        sum / weight
    }

    /// Rows of the consumer price groups and of the wages, by name.
    pub fn consumer_rows(&self, what: &str, from: i32, to: i32, food_import: f64) -> Vec<Row> {
        let r = self.record;
        let inflation = |q: i32| r.change("hicp:all", q, 4) / 4.0;
        (from..=to)
            .map(|q| {
                let lags =
                    |n: i32, f: &dyn Fn(i32) -> f64| (0..n).map(|k| f(q - k)).collect::<Vec<_>>();
                let (x, y) = match what {
                    "food" => (
                        lags(3, &|q| {
                            (1.0 - food_import) * r.change("price:C10-12", q, 1)
                                + food_import * r.change("import:C10-12", q, 1)
                        }),
                        r.change("hicp:food", q, 1),
                    ),
                    "energy" => {
                        let mut x = lags(3, &|q| r.change("price:D", q, 1));
                        x.extend(lags(2, &|q| self.imports(true, q)));
                        (x, r.change("hicp:energy", q, 1))
                    }
                    "goods" => (
                        lags(5, &|q| self.imports(false, q)),
                        r.change("hicp:goods", q, 1),
                    ),
                    // Changes over a year on the inflation of a year, one and two quarters earlier.
                    "services" => (
                        vec![inflation(q - 2)],
                        r.change("hicp:services", q, 4) / 4.0,
                    ),
                    _ => (
                        vec![(0..4).map(|k| inflation(q - 2 - k)).sum::<f64>() / 4.0],
                        r.change("wage", q, 4) / 4.0,
                    ),
                };
                (0, q, x, y)
            })
            .collect()
    }

    /// Import price of energy against that of goods: change on the level before and the change before; goods on energy.
    pub fn driver_rows(&self, energy: bool, from: i32, to: i32) -> Vec<Row> {
        let mut level = 0.0;
        let mut out = Vec::new();
        for q in from..=to {
            let (e, g) = (self.imports(true, q), self.imports(false, q));
            if !(e.is_finite() && g.is_finite()) {
                continue;
            }
            let before = level;
            if energy {
                out.push((0, q, vec![before, self.imports(true, q - 1)], e));
                level += e;
            } else {
                let x = (0..3).map(|k| self.imports(true, q - k));
                out.push((0, q, std::iter::once(before).chain(x).collect(), g));
                level += g;
            }
        }
        out
    }

    /// Residuals of the import prices with given rules, without their mean: the shocks of a package.
    pub fn shocks(&self, r: &super::rules::PriceRules, from: i32, to: i32) -> Vec<(i32, [f64; 2])> {
        let mean = |energy: bool| {
            let v: Vec<f64> = (from..=to)
                .map(|q| self.imports(energy, q))
                .filter(|x| x.is_finite())
                .collect();
            v.iter().sum::<f64>() / v.len() as f64
        };
        let (me, mg) = (mean(true), mean(false));
        let mut out: Vec<(i32, [f64; 2])> = Vec::new();
        for q in from..=to {
            let e = |q: i32| self.imports(true, q) - me;
            let shock = e(q) - r.energy_persistence.get() * e(q - 1);
            let moved: f64 = r
                .goods_on_energy
                .value
                .iter()
                .zip(0..)
                .map(|(b, k)| b * e(q - k))
                .sum();
            out.push((q, [shock, self.imports(false, q) - mg - moved]));
        }
        out.retain(|(_, s)| s.iter().all(|x| x.is_finite()));
        let n = out.len().max(1) as f64;
        for k in 0..2 {
            let m = out.iter().map(|s| s.1[k]).sum::<f64>() / n;
            out.iter_mut().for_each(|s| s.1[k] -= m);
        }
        out
    }
}

/// Rows for the interest rate and the confidence of the households: the equation of the cycle with inflation added.
pub fn macro_rows(
    record: &Record,
    prices: &PriceRecord,
    variable: usize,
    from: i32,
    to: i32,
) -> Vec<Row> {
    (from..=to)
        .filter(|q| !record.is_excluded(*q) && !record.is_excluded(*q - 1))
        .filter_map(|q| {
            let (now, before) = (record.at(q)?, record.at(q - 1)?);
            let (name, lag) = if variable == INTEREST {
                ("area_hicp", 0)
            } else {
                ("hicp:all", 1)
            };
            let inflation = prices.change(name, q - lag, 4) / 4.0;
            let other = if variable == INTEREST {
                now[cycle::AREA_CONFIDENCE]
            } else {
                before[GDP]
            };
            Some((
                0,
                q - q.rem_euclid(4),
                vec![before[variable], other, inflation],
                now[variable],
            ))
        })
        .collect()
}

pub const MACRO: [usize; 2] = [INTEREST, CONSUMERS];
