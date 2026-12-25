//! Prior of the trade between the states before it is fitted to supply and use (`docs/modules/economy.md`, section 2a).
//!
//! [`split`](super::split::split) estimates the self-supply of a state by the location quotient of Flegg and spreads the rest by a
//! gravity prior. A [`Prior`] changes that by product: other exponents (fitted to a published table), the shares of a published
//! table of flows between the states ([`Table`]), or the radiation model of Simini, Gonzalez, Maritan and Barabasi (2012, "A universal
//! model for mobility and migration patterns", Nature 484, eq. 2), which has no free parameter:
//!
//! `T_rs = T_r * m_r n_s / ((m_r + s_rs) (m_r + n_s + s_rs))`
//!
//! with the masses `m`, `n` of origin and destination and the mass `s_rs` nearer to the origin than the destination. The masses are
//! the uses of the product here. In every case the iterative fit to the supply and the use of every state follows.
//!
//! Heavy goods of low value go from the producer to the user in one trip, so the tonnes between the states ([`tonnes`]) replace every
//! other prior for them. The fit to supply and use keeps the cross ratios of a table and only scales its rows and columns: the value per tonne of a
//! state does not matter, a difference of it between near and far buyers does (`docs/research/transport.md`, section 14).

use std::collections::BTreeMap;

use super::csv::Csv;
use super::rules;
use super::split::{National, Split, SplitSettings, distance};

/// Flows between the states by group of products, from a published table. `flows[r * m + s]`: from state `r` to state `s`, any
/// unit; only the shares of the origins in the purchases of a state are used.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// Section letters of a group (`"BDE"`) and its flows.
    pub groups: Vec<(String, Vec<f64>)>,
}

impl Table {
    /// Reads `products,from,to,meur` with the state codes in `codes`.
    pub fn parse(text: &str, codes: &[u32]) -> Result<Self, String> {
        let t = Csv::parse("state_trade.csv", text)?;
        let (g, from, to, v) = (
            t.column("products")?,
            t.numbers("from")?,
            t.numbers("to")?,
            t.numbers("meur")?,
        );
        let m = codes.len();
        let state = |code: f64| {
            codes
                .iter()
                .position(|c| f64::from(*c) == code)
                .ok_or(format!("state_trade.csv: unknown state {code}"))
        };
        let mut groups: Vec<(String, Vec<f64>)> = Vec::new();
        for r in 0..t.len() {
            let name = t.text(r, g);
            let k = groups.iter().position(|x| x.0 == name).unwrap_or_else(|| {
                groups.push((name.to_string(), vec![0.0; m * m]));
                groups.len() - 1
            });
            groups[k].1[state(from[r])? * m + state(to[r])?] += v[r];
        }
        Ok(Self { groups })
    }

    /// Group of a product, by its section letter.
    pub fn group(&self, product: &str) -> Option<usize> {
        let letter = product.chars().next()?;
        self.groups.iter().position(|g| g.0.contains(letter))
    }
}

/// Tonnes between the states (`group,from,to,kt`) for the products of `groups`, as `[r * m + s]` from `r` to `s`.
pub fn tonnes(
    text: &str,
    codes: &[u32],
    groups: &BTreeMap<String, u8>,
) -> Result<BTreeMap<String, Vec<f64>>, String> {
    let t = Csv::parse("state_road.csv", text)?;
    let (g, from, to, kt) = (
        t.numbers("group")?,
        t.numbers("from")?,
        t.numbers("to")?,
        t.numbers("kt")?,
    );
    let m = codes.len();
    let state = |code: f64| {
        codes
            .iter()
            .position(|c| f64::from(*c) == code)
            .ok_or(format!("state_road.csv: unknown state {code}"))
    };
    let mut out = BTreeMap::new();
    for (product, group) in groups {
        let mut flows = vec![0.0; m * m];
        for r in (0..t.len()).filter(|r| g[*r] == f64::from(*group)) {
            flows[state(from[r])? * m + state(to[r])?] += kt[r];
        }
        if flows.iter().sum::<f64>() <= 0.0 {
            return Err(format!("state_road.csv: no tonnes of group {group}"));
        }
        out.insert(product.clone(), flows);
    }
    Ok(out)
}

/// What replaces the gravity prior of a product.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prior {
    /// Exponents of the location quotient and of the distance by product or prefix of it; others keep those of the settings.
    pub exponents: BTreeMap<String, (f64, f64)>,
    /// Published flows: the products of its groups take its shares, self-supply included.
    pub table: Option<Table>,
    /// The radiation model spreads what a state does not supply itself.
    pub radiation: bool,
    /// Tonnes between the states by product ([`tonnes`]); they go before the table and the radiation model.
    pub freight: BTreeMap<String, Vec<f64>>,
}

impl Prior {
    /// Exponents `(delta, beta)` of a product.
    pub fn exponents(&self, product: &str, s: &SplitSettings) -> (f64, f64) {
        rules::by_prefix_ref(&self.exponents, product)
            .copied()
            .unwrap_or((s.delta, s.beta))
    }

    /// Changes the prior `k[r * m + s]` of a product (flows from `r` to `s`, own supply on the diagonal) that the gravity model made.
    pub fn replace(
        &self,
        product: &str,
        position: &[(f64, f64)],
        supply: &[f64],
        demand: &[f64],
        k: &mut [f64],
    ) {
        let m = supply.len();
        let published = || {
            let t = self.table.as_ref()?;
            t.group(product).map(|g| &t.groups[g].1)
        };
        if let Some(flows) = self.freight.get(product).or_else(published) {
            for s in 0..m {
                let sum: f64 = (0..m).map(|r| flows[r * m + s]).sum();
                if sum > 0.0 {
                    for r in 0..m {
                        k[r * m + s] = (flows[r * m + s] / sum * demand[s]).max(1e-12);
                    }
                }
            }
        } else if self.radiation {
            let mut out = vec![0.0; m * m];
            for r in 0..m {
                for s in (0..m).filter(|s| *s != r) {
                    let d = distance(position[r], position[s]);
                    let between: f64 = (0..m)
                        .filter(|o| *o != r && *o != s && distance(position[r], position[*o]) < d)
                        .map(|o| demand[o])
                        .sum();
                    let (a, b) = (demand[r], demand[s]);
                    out[r * m + s] = supply[r] * a * b / ((a + between) * (a + b + between));
                }
            }
            for s in 0..m {
                let rest: f64 = (0..m).filter(|r| *r != s).map(|r| k[r * m + s]).sum();
                let sum: f64 = (0..m).map(|r| out[r * m + s]).sum();
                if sum > 0.0 {
                    for r in (0..m).filter(|r| *r != s) {
                        k[r * m + s] = (out[r * m + s] / sum * rest).max(1e-12);
                    }
                }
            }
        }
    }
}

impl Split {
    /// Domestic deliveries of product `i` from state `r` to state `s`, million EUR a year: the trade share times the domestic
    /// supply that the buyers of `s` take (intermediate use and final demand without exports, scaled to the supply).
    pub fn flows(&self, t: &National, i: usize) -> Vec<f64> {
        let n = t.n();
        let m = self.output.len() / n;
        let a = t.coefficients();
        let mut used: Vec<f64> = (0..m)
            .map(|s| {
                let inter: f64 = (0..n).map(|j| a[i * n + j] * self.output[s * n + j]).sum();
                let home: f64 = [0, 1, 2, 4]
                    .iter()
                    .map(|k| self.demand[*k][s * n + i])
                    .sum();
                (inter + home).max(0.0)
            })
            .collect();
        let supply: f64 = (0..m)
            .map(|r| (self.output[r * n + i] - self.demand[3][r * n + i]).max(0.0))
            .sum();
        let all: f64 = used.iter().sum();
        if all > 0.0 {
            used.iter_mut().for_each(|x| *x *= supply / all);
        }
        let mut out = vec![0.0; m * m];
        for r in 0..m {
            for s in 0..m {
                out[r * m + s] = self.trade[(i * m + r) * m + s] * used[s];
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_gives_its_shares_and_radiation_prefers_the_near() {
        let t = Table::parse(
            "products,from,to,meur\nC,1,1,6\nC,2,1,3\nC,3,1,1\nC,2,2,5\nBDE,1,1,1\n",
            &[1, 2, 3],
        )
        .expect("table");
        assert_eq!(t.group("C24"), Some(0));
        assert_eq!(t.group("D"), Some(1));
        assert_eq!(t.group("F"), None);
        let position = [(48.0, 14.0), (48.0, 15.0), (48.0, 17.0)];
        let (supply, demand) = ([10.0, 10.0, 10.0], [20.0, 5.0, 5.0]);
        let mut k = vec![1.0; 9];
        let p = Prior {
            table: Some(t),
            ..Prior::default()
        };
        p.replace("C24", &position, &supply, &demand, &mut k);
        // Purchases of the first state by the shares of the table; a state without a column keeps the prior.
        assert!(
            (k[0] - 12.0).abs() < 1e-12 && (k[3] - 6.0).abs() < 1e-12 && (k[6] - 2.0).abs() < 1e-12
        );
        assert!((k[2] - 1.0).abs() < 1e-12);
        p.replace("F", &position, &supply, &demand, &mut k);
        assert!((k[0] - 12.0).abs() < 1e-12);
        // Tonnes go before the table, for their products only.
        let text = "group,from,to,kt\n3,1,1,90\n3,2,1,10\n3,2,2,5\n3,3,3,5\n9,1,1,1\n";
        let groups = BTreeMap::from([("C24".to_string(), 3)]);
        let p = Prior {
            freight: tonnes(text, &[1, 2, 3], &groups).expect("tonnes"),
            ..p
        };
        p.replace("C24", &position, &supply, &demand, &mut k);
        assert!((k[0] - 18.0).abs() < 1e-12 && (k[3] - 2.0).abs() < 1e-12);
        p.replace("C25", &position, &supply, &demand, &mut k);
        assert!((k[0] - 12.0).abs() < 1e-12);
        let none = BTreeMap::from([("C24".to_string(), 4)]);
        assert!(tonnes(text, &[1, 2, 3], &none).is_err());
        assert!(tonnes(text, &[1, 2], &groups).is_err());
        let mut k = vec![1.0; 9];
        let p = Prior {
            radiation: true,
            ..Prior::default()
        };
        p.replace("F", &position, &supply, &demand, &mut k);
        // The own supply stays, the rest keeps its sum, and the near origin sends more than the far one.
        assert!((k[0] - 1.0).abs() < 1e-12 && (k[3] + k[6] - 2.0).abs() < 1e-12);
        assert!(k[3] > k[6]);
        let s = SplitSettings {
            delta: 0.3,
            beta: 1.0,
        };
        let p = Prior {
            exponents: BTreeMap::from([("C".to_string(), (0.1, 2.0))]),
            ..Prior::default()
        };
        assert_eq!(p.exponents("C24", &s), (0.1, 2.0));
        assert_eq!(p.exponents("F", &s), (0.3, 1.0));
    }
}
