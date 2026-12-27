//! Read-only views for the tab "Trade" of the Economy window (`docs/modules/economy.md`, section 8b), next to `chain_view.rs`:
//! deliveries of the states from and to the groups of partners abroad, and the suppliers and buyers of an industry. All values
//! are those of the undisturbed year of the table, million EUR a year. Nothing here changes a state or draws a random number.

use super::Model;

/// Weeks of a year in the flows of the table.
const YEAR: f64 = 52.0;

/// Who sells to or buys from an industry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Partner {
    /// An industry of a state, `state * products + product`.
    Cell(usize),
    /// A product and a group of partners abroad, in the order of [`Model::partner_groups`]; `None`: no split by group.
    Abroad(usize, Option<usize>),
    /// Households, investors and the public sector of a state.
    Final(usize),
}

/// A supplier or a buyer of an industry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trade {
    pub partner: Partner,
    /// Million EUR a year.
    pub meur: f64,
    /// For a supplier: the industry stops without this product.
    pub critical: bool,
}

fn sorted(mut list: Vec<Trade>) -> Vec<Trade> {
    list.retain(|t| t.meur > 0.0);
    // The order of the table decides between equal ones.
    list.sort_by(|a, b| b.meur.total_cmp(&a.meur));
    list
}

impl Model {
    /// Imports that the industries of a state use, `[group * states + state]`, and exports, `[state * groups + group]`, for the
    /// products of a section or for all; both empty in a package without the foreign tables. The imports of final demand are in
    /// no table of the package.
    pub fn foreign_flows(&self, section: Option<char>) -> (Vec<f64>, Vec<f64>) {
        let Some(f) = &self.tables.foreign else {
            return (Vec::new(), Vec::new());
        };
        let (n, m, k) = (self.n(), self.m(), f.groups.len());
        let b = &self.baseline;
        let (mut imports, mut exports) = (vec![0.0; k * m], vec![0.0; m * k]);
        for (i, p) in self.tables.products.iter().enumerate() {
            if section.is_some_and(|c| !p.starts_with(c)) {
                continue;
            }
            for s in 0..m {
                let used: f64 = (0..n)
                    .map(|j| f.imports[i * n + j] * b.output[s * n + j])
                    .sum();
                for g in 0..k {
                    imports[g * m + s] += YEAR * used * f.import_share[i * k + g];
                    exports[s * k + g] += YEAR * b.exports[s * n + i] * f.export_share[i * k + g];
                }
            }
        }
        (imports, exports)
    }

    /// Where the industry `product` of a state (`None`: of all states) buys its inputs, the largest supplier first.
    pub fn suppliers_of(&self, state: Option<usize>, product: usize) -> Vec<Trade> {
        let (n, m) = (self.n(), self.m());
        let b = &self.baseline;
        let foreign = self.tables.foreign.as_ref();
        let k = foreign.map_or(0, |f| f.groups.len());
        // By product: the cells of the states, then the groups abroad.
        let mut home = vec![0.0; n * m];
        let mut abroad = vec![0.0; n * k];
        let mut critical = vec![false; n];
        for s in (0..m).filter(|s| state.is_none_or(|x| x == *s)) {
            let output = YEAR * b.output[s * n + product];
            for (i, a, stops) in &b.inputs[product] {
                critical[*i] = *stops;
                for r in 0..m {
                    home[r * n + i] += a * output * b.trade[(i * m + r) * m + s];
                }
            }
            for i in 0..n {
                for g in 0..k {
                    let f = foreign.expect("groups");
                    abroad[i * k + g] +=
                        f.imports[i * n + product] * output * f.import_share[i * k + g];
                }
            }
        }
        let cells = home.iter().enumerate().map(|(c, x)| Trade {
            partner: Partner::Cell(c),
            meur: *x,
            critical: critical[c % n],
        });
        let groups = abroad.iter().enumerate().map(|(c, x)| Trade {
            partner: Partner::Abroad(c / k, Some(c % k)),
            meur: *x,
            critical: b.foreign.as_ref().is_some_and(|f| {
                f.1[product]
                    .iter()
                    .any(|(i, _, stops)| *i == c / k && *stops)
            }),
        });
        sorted(cells.chain(groups).collect())
    }

    /// Who buys the output of the industry `product` of a state (`None`: of all states), the largest buyer first.
    pub fn buyers_of(&self, state: Option<usize>, product: usize) -> Vec<Trade> {
        let (n, m) = (self.n(), self.m());
        let b = &self.baseline;
        let foreign = self.tables.foreign.as_ref();
        let mut cells = vec![0.0; n * m];
        let mut households = vec![0.0; m];
        let mut exported = 0.0;
        for r in (0..m).filter(|r| state.is_none_or(|x| x == *r)) {
            exported += YEAR * b.exports[r * n + product];
            for s in 0..m {
                let share = YEAR * b.trade[(product * m + r) * m + s];
                households[s] += share * b.home[s * n + product];
                for j in 0..n {
                    // The coefficients of an industry are a short list of its inputs.
                    if let Some((_, a, _)) = b.inputs[j].iter().find(|x| x.0 == product) {
                        cells[s * n + j] += share * a * b.output[s * n + j];
                    }
                }
            }
        }
        let trade = |partner: Partner, meur: f64| Trade {
            partner,
            meur,
            critical: false,
        };
        let mut out: Vec<Trade> = cells
            .iter()
            .enumerate()
            .map(|(c, x)| trade(Partner::Cell(c), *x))
            .collect();
        let of_states = households.iter().enumerate();
        out.extend(of_states.map(|(s, x)| trade(Partner::Final(s), *x)));
        match foreign {
            Some(f) => {
                let k = f.groups.len();
                out.extend((0..k).map(|g| {
                    trade(
                        Partner::Abroad(product, Some(g)),
                        exported * f.export_share[product * k + g],
                    )
                }));
            }
            None => out.push(trade(Partner::Abroad(product, None), exported)),
        }
        sorted(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::config;
    use super::super::{foreign, model};
    use super::*;

    /// The small country with two groups of partners; every industry uses imported food products.
    fn with_partners() -> Model {
        let cfg = config(|_| ());
        let e = cfg.economy2.as_ref().expect("economy2.toml");
        let mut tables = e.model.as_ref().expect("model").tables.clone();
        let n = tables.products.len();
        let mut imports = vec![0.0; n * n];
        imports[n..2 * n].iter_mut().for_each(|x| *x = 0.05);
        tables.foreign = Some(foreign::Foreign {
            groups: vec!["near".into(), "far".into()],
            imports,
            import_share: [0.6, 0.4].repeat(n),
            export_share: [0.7, 0.3].repeat(n),
        });
        Model::new(&e.rules, &e.country, tables).expect("model")
    }

    fn sum(list: &[Trade], keep: impl Fn(&Partner) -> bool) -> f64 {
        list.iter()
            .filter(|t| keep(&t.partner))
            .map(|t| t.meur)
            .sum()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6 * a.abs().max(b.abs()).max(1.0)
    }

    #[test]
    fn the_buyers_of_an_industry_take_its_output() {
        let m = with_partners();
        let (n, states) = (m.n(), m.m());
        for i in 0..n {
            let mut all = 0.0;
            for r in 0..states {
                let buyers = m.buyers_of(Some(r), i);
                assert!(buyers.windows(2).all(|w| w[0].meur >= w[1].meur));
                let sold = sum(&buyers, |_| true);
                let output = YEAR * m.baseline.output[r * n + i];
                assert!((sold - output).abs() < 1e-3 * output.max(1.0), "{i} {r}");
                all += sold;
            }
            assert!(close(all, sum(&m.buyers_of(None, i), |_| true)));
        }
    }

    #[test]
    fn suppliers_and_buyers_are_the_two_ends_of_a_delivery() {
        let m = with_partners();
        let n = m.n();
        for a in 0..n * m.m() {
            for t in m.suppliers_of(Some(a / n), a % n) {
                let Partner::Cell(b) = t.partner else {
                    continue;
                };
                let back = m.buyers_of(Some(b / n), b % n);
                let same = back.iter().find(|x| x.partner == Partner::Cell(a));
                assert!(close(same.expect("the buyer").meur, t.meur));
            }
        }
    }

    #[test]
    fn the_flows_abroad_add_up_over_the_industries_and_sections() {
        let m = with_partners();
        let (n, states) = (m.n(), m.m());
        let (imports, exports) = m.foreign_flows(None);
        for s in 0..states {
            for g in 0..2 {
                let from = |list: &[Trade]| {
                    sum(
                        list,
                        |p| matches!(p, Partner::Abroad(_, Some(x)) if *x == g),
                    )
                };
                let bought: f64 = (0..n).map(|j| from(&m.suppliers_of(Some(s), j))).sum();
                let sold: f64 = (0..n).map(|i| from(&m.buyers_of(Some(s), i))).sum();
                assert!(bought > 0.0 && close(bought, imports[g * states + s]));
                assert!(sold > 0.0 && close(sold, exports[s * 2 + g]));
            }
        }
        let mut parts = 0.0;
        for c in m.product_sections() {
            let (a, b) = m.foreign_flows(Some(c));
            parts += a.iter().chain(&b).sum::<f64>();
        }
        assert!(close(parts, imports.iter().chain(&exports).sum()));
    }

    #[test]
    fn a_package_without_foreign_tables_names_no_group() {
        let cfg = config(|_| ());
        let m = model(&cfg).expect("model");
        assert_eq!(m.foreign_flows(None), (Vec::new(), Vec::new()));
        let abroad = |t: &Trade| matches!(t.partner, Partner::Abroad(..));
        assert!(!m.suppliers_of(None, 1).iter().any(abroad));
        let groups: Vec<Partner> = m
            .buyers_of(None, 1)
            .iter()
            .filter(|t| abroad(t))
            .map(|t| t.partner)
            .collect();
        assert_eq!(groups, vec![Partner::Abroad(1, None)]);
    }
}
