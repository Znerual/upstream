//! Foreign links by partner and product (`docs/modules/economy.md`, section 3c): imports of every product per unit of output of the
//! using industry, and the shares of the groups of trade partners in the imports and exports of a product.
//!
//! The imported flows are those of the symmetric input-output table (Eurostat `naio_10_cp1700`, imports), the shares come from the
//! trade in goods that the country reports by partner (Comext), as means of the last years. Services have no partner split in these data
//! and take the shares of all goods together.
//!
//! A [`Closure`] is the disturbance from abroad: a share of the imports of a product from a group that does not arrive, and a share of
//! the demand of a group that is missing. `shock.rs` takes both.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::csv::Csv;
use super::rules::Sourced;
use super::split::National;
use crate::rng;

/// Rules of the foreign links (`[foreign]` of `economy2.toml`).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForeignRules {
    /// Years of trade by partner whose mean gives the shares of the groups.
    pub share_years: Sourced<i32>,
    /// Seeded closures of imports in the years after the record.
    pub events: Sourced<bool>,
    /// Mean wait between two of them, years (a constant chance per quarter).
    pub event_interval_years: Sourced<f64>,
    /// Share of the imports of the drawn product from the drawn group that does not arrive in the season.
    pub event_share: Sourced<f64>,
    /// Seasons that a closure lasts.
    pub event_seasons: Sourced<u8>,
}

/// A seeded closure of imports under way, and the stream it is drawn from.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EventState {
    seed: u64,
    pub product: usize,
    pub group: usize,
    /// Seasons left; 0: nothing is closed.
    pub seasons: u8,
}

const STREAM: u64 = 0x666f_7265_6967_6e31;

impl EventState {
    /// One season of the seeded closures: a constant chance to start one while none is under way. The product is drawn by the
    /// value of its imports that industries use, among the goods, the group by its share in these imports. `output` is that of
    /// the products. The stream is its own, so that the draws change nothing else.
    pub fn step(
        &mut self,
        f: &Foreign,
        r: &ForeignRules,
        goods: &[bool],
        output: &[f64],
        seed: u64,
    ) -> Option<Closure> {
        if self.seed == 0 {
            self.seed = (seed ^ STREAM) | 1;
        }
        let (n, k) = (output.len(), f.groups.len());
        let u = rng::next_f64(&mut self.seed);
        if self.seasons == 0 && u < 1.0 / (4.0 * r.event_interval_years.get().max(0.25)) {
            let value: Vec<f64> = (0..n)
                .map(|i| {
                    if goods[i] {
                        (0..n).map(|j| f.imports[i * n + j] * output[j]).sum()
                    } else {
                        0.0
                    }
                })
                .collect();
            let pick = |weights: &[f64], u: f64| {
                let mut left = u * weights.iter().sum::<f64>();
                weights
                    .iter()
                    .position(|w| {
                        left -= w;
                        left < 0.0
                    })
                    .unwrap_or(weights.len() - 1)
            };
            self.product = pick(&value, rng::next_f64(&mut self.seed));
            let shares = &f.import_share[self.product * k..(self.product + 1) * k];
            self.group = pick(shares, rng::next_f64(&mut self.seed));
            self.seasons = r.event_seasons.get();
        }
        if self.seasons == 0 {
            return None;
        }
        self.seasons -= 1;
        let mut c = Closure {
            imports: vec![0.0; n * k],
            demand: Vec::new(),
        };
        c.imports[self.product * k + self.group] = r.event_share.get();
        Some(c)
    }
}

/// Foreign links of a country.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foreign {
    /// Groups of partners, in the order of the shares.
    pub groups: Vec<String>,
    /// `imports[i * n + j]`: imports of product `i` per unit of output of industry `j`.
    pub imports: Vec<f64>,
    /// `import_share[i * groups + k]`: share of group `k` in the imports of product `i`; the shares of a product add up to 1.
    pub import_share: Vec<f64>,
    /// The same for the exports.
    pub export_share: Vec<f64>,
}

/// What is disturbed abroad in a season, shares 0 to 1.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Closure {
    /// `imports[product * groups + group]`: share of the imports of the product from the group that does not arrive.
    pub imports: Vec<f64>,
    /// `demand[group]`: share of the export demand of the group that is missing.
    pub demand: Vec<f64>,
}

impl Closure {
    pub fn is_active(&self) -> bool {
        self.imports.iter().chain(&self.demand).any(|x| *x > 0.0)
    }
}

/// Shares of the groups by product from rows `year,product,group,meur`, mean of the years from `first` on; products without
/// rows take the shares of all products together.
fn shares(
    name: &str,
    text: &str,
    products: &[String],
    groups: &[String],
    first: i32,
) -> Result<Vec<f64>, String> {
    let t = Csv::parse(name, text)?;
    let (y, p, g, v) = (
        t.numbers("year")?,
        t.column("product")?,
        t.column("group")?,
        t.numbers("meur")?,
    );
    let k = groups.len();
    let mut out = vec![0.0; products.len() * k];
    let mut all = vec![0.0; k];
    for r in (0..t.len()).filter(|r| y[*r] as i32 >= first) {
        let group = groups
            .iter()
            .position(|x| x == t.text(r, g))
            .ok_or(format!("{name}: unknown group {}", t.text(r, g)))?;
        all[group] += v[r];
        if let Some(i) = products.iter().position(|x| x == t.text(r, p)) {
            out[i * k + group] += v[r];
        }
    }
    let total: f64 = all.iter().sum();
    if total <= 0.0 {
        return Err(format!("{name}: no rows from {first} on"));
    }
    for row in out.chunks_mut(k) {
        let sum: f64 = row.iter().sum();
        for (x, a) in row.iter_mut().zip(&all) {
            *x = if sum > 0.0 { *x / sum } else { a / total };
        }
    }
    Ok(out)
}

impl Foreign {
    /// From the inputs of a country: `io_imports.csv` (`product,use,meur` of the year of the table), `partner_imports.csv` and
    /// `partner_exports.csv` (`year,product,group,meur`); the shares are means of the `years` last years of the imports.
    pub fn build(
        t: &National,
        io_imports: &str,
        partner_imports: &str,
        partner_exports: &str,
        years: i32,
    ) -> Result<Self, String> {
        let n = t.n();
        let csv = Csv::parse("io_imports.csv", io_imports)?;
        let (p, u, v) = (
            csv.column("product")?,
            csv.column("use")?,
            csv.numbers("meur")?,
        );
        let index = |name: &str| t.products.iter().position(|x| x == name);
        let mut imports = vec![0.0; n * n];
        for (r, value) in v.iter().enumerate() {
            // Final uses of imports are no input of an industry.
            if let (Some(i), Some(j)) = (index(csv.text(r, p)), index(csv.text(r, u)))
                && t.output[j] > 0.0
            {
                imports[i * n + j] += value.max(0.0) / t.output[j];
            }
        }
        let rows = Csv::parse("partner_imports.csv", partner_imports)?;
        let (g, y) = (rows.column("group")?, rows.numbers("year")?);
        let groups: Vec<String> = (0..rows.len())
            .map(|r| rows.text(r, g).to_string())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let last = y.iter().fold(i32::MIN, |a, b| a.max(*b as i32));
        let first = last - years + 1;
        Ok(Self {
            import_share: shares(
                "partner_imports.csv",
                partner_imports,
                &t.products,
                &groups,
                first,
            )?,
            export_share: shares(
                "partner_exports.csv",
                partner_exports,
                &t.products,
                &groups,
                first,
            )?,
            groups,
            imports,
        })
    }

    fn n(&self) -> usize {
        self.import_share.len() / self.groups.len().max(1)
    }

    /// The two tables of a package: `import_coefficients.csv` and `partner_shares.csv`.
    pub fn write(&self, products: &[String]) -> (String, String) {
        let (n, k) = (products.len(), self.groups.len());
        let mut a = String::from("supplier,buyer,coefficient\n");
        for i in 0..n {
            for j in 0..n {
                if self.imports[i * n + j] > 0.0 {
                    // Writing to a string cannot fail.
                    let _ = writeln!(
                        a,
                        "{},{},{:.9}",
                        products[i],
                        products[j],
                        self.imports[i * n + j]
                    );
                }
            }
        }
        let mut b = String::from("product,group,imports,exports\n");
        for (i, p) in products.iter().enumerate() {
            for (g, name) in self.groups.iter().enumerate() {
                let _ = writeln!(
                    b,
                    "{p},{name},{:.6},{:.6}",
                    self.import_share[i * k + g],
                    self.export_share[i * k + g]
                );
            }
        }
        (a, b)
    }

    pub fn parse(coefficients: &str, shares: &str, products: &[String]) -> Result<Self, String> {
        let n = products.len();
        let index = |name: &str, file: &str| {
            products
                .iter()
                .position(|x| x == name)
                .ok_or(format!("{file}: unknown product {name}"))
        };
        let t = Csv::parse("import_coefficients.csv", coefficients)?;
        let (s, b, v) = (
            t.column("supplier")?,
            t.column("buyer")?,
            t.numbers("coefficient")?,
        );
        let mut imports = vec![0.0; n * n];
        for (r, value) in v.iter().enumerate() {
            let i = index(t.text(r, s), "import_coefficients.csv")?;
            let j = index(t.text(r, b), "import_coefficients.csv")?;
            imports[i * n + j] = *value;
        }
        let t = Csv::parse("partner_shares.csv", shares)?;
        let (p, g) = (t.column("product")?, t.column("group")?);
        let (im, ex) = (t.numbers("imports")?, t.numbers("exports")?);
        let mut groups: Vec<String> = Vec::new();
        let mut rows: BTreeMap<(usize, usize), (f64, f64)> = BTreeMap::new();
        for r in 0..t.len() {
            let name = t.text(r, g);
            let k = groups.iter().position(|x| x == name).unwrap_or_else(|| {
                groups.push(name.to_string());
                groups.len() - 1
            });
            rows.insert(
                (index(t.text(r, p), "partner_shares.csv")?, k),
                (im[r], ex[r]),
            );
        }
        let k = groups.len();
        if rows.len() != n * k {
            return Err("partner_shares.csv: not products times groups".into());
        }
        let mut out = Self {
            groups,
            imports,
            import_share: vec![0.0; n * k],
            export_share: vec![0.0; n * k],
        };
        for ((i, g), (a, b)) in rows {
            out.import_share[i * k + g] = a;
            out.export_share[i * k + g] = b;
        }
        Ok(out)
    }

    /// Share of the imports of every product that arrives under a closure, with `replacement` of what is missing found elsewhere.
    pub fn arriving(&self, c: &Closure, replacement: f64) -> Vec<f64> {
        let k = self.groups.len();
        (0..self.n())
            .map(|i| {
                let missing: f64 = (0..k)
                    .map(|g| {
                        self.import_share[i * k + g]
                            * c.imports.get(i * k + g).copied().unwrap_or(0.0)
                    })
                    .sum();
                1.0 - (1.0 - replacement) * missing.clamp(0.0, 1.0)
            })
            .collect()
    }

    /// Share of the export demand for every product that remains under a closure.
    pub fn ordering(&self, c: &Closure) -> Vec<f64> {
        let k = self.groups.len();
        (0..self.n())
            .map(|i| {
                let missing: f64 = (0..k)
                    .map(|g| self.export_share[i * k + g] * c.demand.get(g).copied().unwrap_or(0.0))
                    .sum();
                1.0 - missing.clamp(0.0, 1.0)
            })
            .collect()
    }

    /// A closure of `share` of the imports of the products with one of the `prefixes` from `group`.
    pub fn close(
        &self,
        products: &[String],
        prefixes: &[&str],
        group: &str,
        share: f64,
    ) -> Closure {
        let k = self.groups.len();
        let mut c = Closure {
            imports: vec![0.0; products.len() * k],
            demand: vec![0.0; k],
        };
        if let Some(g) = self.groups.iter().position(|x| x == group) {
            for (i, p) in products.iter().enumerate() {
                if prefixes.iter().any(|x| p.starts_with(x)) {
                    c.imports[i * k + g] = share;
                }
            }
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn national() -> National {
        National {
            products: vec!["B".into(), "C20".into(), "M71".into()],
            flows: vec![0.0; 9],
            demand: std::array::from_fn(|_| vec![0.0; 3]),
            output: vec![10.0, 100.0, 50.0],
            value_added: vec![5.0, 40.0, 30.0],
        }
    }

    #[test]
    fn shares_and_coefficients_survive_their_files() {
        let t = national();
        let f = Foreign::build(
            &t,
            "product,use,meur\nB,C20,20\nB,households,5\nM71,C20,1\n",
            "year,product,group,meur\n2019,B,asia,100\n2021,B,asia,1\n2021,B,europe,3\n2022,C20,europe,4\n",
            "year,product,group,meur\n2022,C20,asia,1\n2022,C20,europe,1\n",
            2,
        )
        .expect("foreign");
        assert_eq!(f.groups, ["asia", "europe"]);
        assert!((f.imports[1] - 0.2).abs() < 1e-12 && (f.imports[2 * 3 + 1] - 0.01).abs() < 1e-12);
        // The old year is left out; services take the shares of all goods.
        assert!((f.import_share[0] - 0.25).abs() < 1e-12);
        assert!((f.import_share[2 * 2] - 0.125).abs() < 1e-12);
        assert!((f.export_share[2] - 0.5).abs() < 1e-12);
        let (a, b) = f.write(&t.products);
        let g = Foreign::parse(&a, &b, &t.products).expect("tables");
        assert_eq!(g.groups, f.groups);
        for (x, y) in f.import_share.iter().zip(&g.import_share) {
            assert!((x - y).abs() < 1e-6);
        }
        let c = f.close(&t.products, &["B"], "europe", 0.8);
        assert!(c.is_active() && !Closure::default().is_active());
        let arrive = f.arriving(&c, 0.25);
        assert!((arrive[0] - (1.0 - 0.75 * 0.75 * 0.8)).abs() < 1e-12 && arrive[1] == 1.0);
        let c = Closure {
            demand: vec![0.0, 0.1],
            ..Closure::default()
        };
        assert!((f.ordering(&c)[1] - 0.95).abs() < 1e-12);
    }
}
