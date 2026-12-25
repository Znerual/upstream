//! Regional split of a national input-output table: products by state (`docs/modules/economy.md`, section 2).
//!
//! 1. Value added by product and state: the local employment by industry spreads the national value added of a product over the
//!    states, then iterative proportional fitting (RAS) meets the national value added of every product and the regional
//!    accounts of every group of sections.
//! 2. Output of a cell: the national output of the product times the state's share of the value added, so a product has the
//!    same technical coefficients in every state.
//! 3. Final demand by state: consumption follows household income, government the value added of the public sections,
//!    investment the regional investment, stocks the output; exports leave the state that produces them.
//! 4. Trade between the states: self-supply by the location quotients of Flegg (FLQ; Flegg and Tohmo 2013, `lambda =
//!    log2(1 + size)^delta`), the rest by a gravity prior (supply over distance), then RAS to the supply and the use of
//!    every state.

/// Final-demand components of the model, in this order everywhere.
pub const COMPONENTS: [&str; 5] = [
    "consumption",
    "investment",
    "government",
    "exports",
    "other",
];
pub const CONSUMPTION: usize = 0;
pub const INVESTMENT: usize = 1;
pub const GOVERNMENT: usize = 2;
pub const EXPORTS: usize = 3;
pub const OTHER: usize = 4;

/// Component of a final use of `io.csv`.
pub fn component(name: &str) -> Option<usize> {
    Some(match name {
        "households" | "npish" => CONSUMPTION,
        "investment" => INVESTMENT,
        "government" => GOVERNMENT,
        "exports" => EXPORTS,
        "stocks" | "valuables" => OTHER,
        _ => return None,
    })
}

/// A national table of domestic flows, million EUR a year.
#[derive(Clone, Debug)]
pub struct National {
    pub products: Vec<String>,
    /// `flows[i * n + j]`: product `i` used by industry `j`.
    pub flows: Vec<f64>,
    /// `demand[k][i]`: final demand for product `i` by component.
    pub demand: [Vec<f64>; 5],
    pub output: Vec<f64>,
    pub value_added: Vec<f64>,
}

impl National {
    pub fn n(&self) -> usize {
        self.products.len()
    }

    /// Domestic technical coefficients `flows / output` of the using industry.
    pub fn coefficients(&self) -> Vec<f64> {
        let n = self.n();
        let mut a = vec![0.0; n * n];
        for i in 0..n {
            for j in 0..n {
                if self.output[j] > 0.0 {
                    a[i * n + j] = self.flows[i * n + j] / self.output[j];
                }
            }
        }
        a
    }

    /// Largest difference between the output of a product and the sum of its uses, million EUR.
    pub fn imbalance(&self) -> f64 {
        let n = self.n();
        (0..n)
            .map(|i| {
                let inter: f64 = self.flows[i * n..(i + 1) * n].iter().sum();
                let fin: f64 = self.demand.iter().map(|d| d[i]).sum();
                (inter + fin - self.output[i]).abs()
            })
            .fold(0.0, f64::max)
    }

    /// Value added per unit of output by product.
    pub fn value_added_share(&self) -> Vec<f64> {
        self.output
            .iter()
            .zip(&self.value_added)
            .map(|(x, v)| if *x > 0.0 { v / x } else { 0.0 })
            .collect()
    }

    /// Output of every product that a final demand for domestic products needs, directly and through suppliers: the Leontief
    /// inverse times `demand`, by its power series (the column sums of the coefficients are below one).
    pub fn required_output(&self, demand: &[f64]) -> Vec<f64> {
        let (n, a) = (self.n(), self.coefficients());
        let mut x = demand.to_vec();
        for _ in 0..500 {
            let next: Vec<f64> = (0..n)
                .map(|i| demand[i] + (0..n).map(|j| a[i * n + j] * x[j]).sum::<f64>())
                .collect();
            let change = next.iter().zip(&x).map(|(p, q)| (p - q).abs()).sum::<f64>();
            x = next;
            if change < 1e-10 * demand.iter().sum::<f64>().abs().max(1e-300) {
                break;
            }
        }
        x
    }

    /// Share of value added that each of consumption, investment, government and exports embodies (they add up to 1; stocks
    /// and valuables are left out).
    pub fn weights(&self) -> [f64; 4] {
        let va = self.value_added_share();
        let mut w = [0.0; 4];
        for (k, w) in w.iter_mut().enumerate() {
            let x = self.required_output(&self.demand[k]);
            *w = x.iter().zip(&va).map(|(x, v)| x * v).sum();
        }
        let total: f64 = w.iter().sum();
        w.map(|x| x / total)
    }
}

/// What is known of the states.
#[derive(Clone, Debug)]
pub struct Regions {
    /// Latitude and longitude of the centre of every state, degrees.
    pub position: Vec<(f64, f64)>,
    pub income: Vec<f64>,
    pub investment: Vec<f64>,
    /// Groups of sections: their letters and the value added by state.
    pub sectors: Vec<(String, Vec<f64>)>,
    /// `persons[i]`: employed persons of product `i` by state; `None` where no local statistics exist.
    pub persons: Vec<Option<Vec<f64>>>,
}

impl Regions {
    pub fn m(&self) -> usize {
        self.position.len()
    }

    /// Group of sections of a product (by its section letter).
    pub fn sector_of(&self, product: &str) -> Option<usize> {
        self.sectors
            .iter()
            .position(|(letters, _)| product.chars().next().is_some_and(|c| letters.contains(c)))
    }
}

pub use super::trade::Prior;

/// Settings of the split.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitSettings {
    /// Exponent of the location quotients: larger means less self-supply is assumed away for large states.
    pub delta: f64,
    /// Exponent of the distance in the gravity prior.
    pub beta: f64,
}

/// The national table by state. Cell index: `state * n + product`.
#[derive(Clone, Debug)]
pub struct Split {
    pub output: Vec<f64>,
    pub value_added: Vec<f64>,
    /// `demand[k][state * n + product]`: final demand of the buyers in the state, for exports of the producing state.
    pub demand: [Vec<f64>; 5],
    /// `trade[(i * m + r) * m + s]`: share of the domestic supply of product `i` in state `s` that comes from state `r`.
    pub trade: Vec<f64>,
}

fn normal(v: &[f64]) -> Vec<f64> {
    let t: f64 = v.iter().sum();
    v.iter().map(|x| x / t).collect()
}

/// Distance between two positions, km (plane approximation).
pub(super) fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    let mid = f64::midpoint(a.0, b.0).to_radians();
    let (dy, dx) = (a.0 - b.0, (a.1 - b.1) * mid.cos());
    111.0 * (dy * dy + dx * dx).sqrt()
}

/// Splits the national table over the states (module documentation).
pub fn split(t: &National, r: &Regions, s: &SplitSettings) -> Result<Split, String> {
    split_with(t, r, s, &Prior::default())
}

/// As [`split`], with the prior of the trade between the states of `p` (`trade.rs`).
pub fn split_with(
    t: &National,
    r: &Regions,
    s: &SplitSettings,
    p: &Prior,
) -> Result<Split, String> {
    let (n, m) = (t.n(), r.m());
    let sector: Vec<usize> = t
        .products
        .iter()
        .map(|p| {
            r.sector_of(p)
                .ok_or(format!("product {p} in no group of sections"))
        })
        .collect::<Result<_, _>>()?;
    // 1. Value added by product and state.
    let mut va: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            let by = r.persons[i]
                .as_ref()
                .filter(|p| p.iter().sum::<f64>() > 0.0)
                .unwrap_or(&r.sectors[sector[i]].1);
            normal(by).iter().map(|x| x * t.value_added[i]).collect()
        })
        .collect();
    for _ in 0..200 {
        for (k, (_, accounts)) in r.sectors.iter().enumerate() {
            let members: Vec<usize> = (0..n).filter(|i| sector[*i] == k).collect();
            let national: f64 = members.iter().map(|i| t.value_added[*i]).sum();
            let share = normal(accounts);
            for (st, share) in share.iter().enumerate() {
                let now: f64 = members.iter().map(|i| va[*i][st]).sum();
                if now > 0.0 {
                    let f = share * national / now;
                    for i in &members {
                        va[*i][st] *= f;
                    }
                }
            }
        }
        for (i, row) in va.iter_mut().enumerate() {
            let now: f64 = row.iter().sum();
            if now > 0.0 {
                let f = t.value_added[i] / now;
                row.iter_mut().for_each(|x| *x *= f);
            }
        }
    }
    let share: Vec<Vec<f64>> = va
        .iter()
        .map(|row| {
            if row.iter().sum::<f64>() > 0.0 {
                normal(row)
            } else {
                vec![0.0; m]
            }
        })
        .collect();
    let mut out = Split {
        output: vec![0.0; n * m],
        value_added: vec![0.0; n * m],
        demand: std::array::from_fn(|_| vec![0.0; n * m]),
        trade: vec![0.0; n * m * m],
    };
    for i in 0..n {
        for st in 0..m {
            out.output[st * n + i] = t.output[i] * share[i][st];
            out.value_added[st * n + i] = va[i][st];
        }
    }
    let size: Vec<f64> = (0..m)
        .map(|st| out.output[st * n..(st + 1) * n].iter().sum())
        .collect();
    // 3. Final demand.
    let public = t
        .products
        .iter()
        .position(|p| p == "O")
        .map_or(0, |i| sector[i]);
    let keys: [Vec<f64>; 5] = [
        normal(&r.income),
        normal(&r.investment),
        normal(&r.sectors[public].1),
        vec![0.0; m],
        normal(&size),
    ];
    for (k, key) in keys.iter().enumerate() {
        for (i, own) in share.iter().enumerate() {
            for st in 0..m {
                let by = if k == EXPORTS { own[st] } else { key[st] };
                out.demand[k][st * n + i] = t.demand[k][i] * by;
            }
        }
    }
    // 4. Trade between the states.
    let a = t.coefficients();
    let gva: Vec<f64> = (0..m)
        .map(|st| r.sectors.iter().map(|(_, v)| v[st]).sum())
        .collect();
    let size_share = normal(&gva);
    let total: f64 = size.iter().sum();
    let quotient = |i: usize, st: usize| share[i][st] / (size[st] / total);
    for i in 0..n {
        let (delta, beta) = p.exponents(&t.products[i], s);
        let lambda: Vec<f64> = size_share
            .iter()
            .map(|x| (1.0 + x).log2().powf(delta))
            .collect();
        let use_of = |j: usize, st: usize| a[i * n + j] * out.output[st * n + j];
        let home = |st: usize| -> f64 {
            [CONSUMPTION, INVESTMENT, GOVERNMENT, OTHER]
                .iter()
                .map(|k| out.demand[*k][st * n + i])
                .sum()
        };
        let mut supply: Vec<f64> = (0..m)
            .map(|st| out.output[st * n + i] - out.demand[EXPORTS][st * n + i])
            .collect();
        if supply.iter().sum::<f64>() <= 1e-9 {
            // Nothing of the product stays in the country: every state would buy from itself.
            for st in 0..m {
                out.trade[(i * m + st) * m + st] = 1.0;
            }
            continue;
        }
        supply.iter_mut().for_each(|x| *x = x.max(1e-9));
        let mut demand: Vec<f64> = (0..m)
            .map(|st| ((0..n).map(|j| use_of(j, st)).sum::<f64>() + home(st)).max(1e-9))
            .collect();
        let scale = supply.iter().sum::<f64>() / demand.iter().sum::<f64>();
        demand.iter_mut().for_each(|x| *x *= scale);
        let mut k = vec![0.0; m * m];
        for st in 0..m {
            // Location quotient of the supplier against every buying industry (cross-industry), its own for itself and for
            // the final demand.
            let own_quotient = quotient(i, st);
            let (mut covered, mut all) = (0.0, 0.0);
            for j in 0..n {
                let buyer = quotient(j, st);
                let q = if j == i {
                    own_quotient
                } else if buyer > 0.0 {
                    own_quotient / buyer
                } else {
                    1.0
                };
                covered += (q * lambda[st]).min(1.0) * use_of(j, st);
                all += use_of(j, st);
            }
            covered += (own_quotient * lambda[st]).min(1.0) * home(st);
            all += home(st);
            let own = covered / all.max(1e-12);
            let pull: Vec<f64> = (0..m)
                .map(|o| {
                    if o == st {
                        0.0
                    } else {
                        supply[o]
                            / distance(r.position[o], r.position[st])
                                .max(30.0)
                                .powf(beta)
                    }
                })
                .collect();
            let sum: f64 = pull.iter().sum();
            for o in 0..m {
                k[o * m + st] = if o == st {
                    own * demand[st]
                } else {
                    (1.0 - own) * pull[o] / sum * demand[st]
                }
                .max(1e-12);
            }
        }
        p.replace(&t.products[i], &r.position, &supply, &demand, &mut k);
        for _ in 0..500 {
            for o in 0..m {
                let f = supply[o] / k[o * m..(o + 1) * m].iter().sum::<f64>();
                k[o * m..(o + 1) * m].iter_mut().for_each(|x| *x *= f);
            }
            for st in 0..m {
                let f = demand[st] / (0..m).map(|o| k[o * m + st]).sum::<f64>();
                (0..m).for_each(|o| k[o * m + st] *= f);
            }
        }
        for st in 0..m {
            let sum: f64 = (0..m).map(|o| k[o * m + st]).sum();
            for o in 0..m {
                out.trade[(i * m + o) * m + st] = k[o * m + st] / sum;
            }
        }
    }
    Ok(out)
}
