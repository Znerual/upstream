//! Groups of foreign trade partners: what the record says about their part in the exports, and the output of every group in the game
//! (`docs/modules/economy.md`, section 3b).
//!
//! The quarterly equations know the foreign demand as the output of the euro area only. The groups change nothing in them: the
//! shock of a quarter is drawn from the record, and the groups take the growth that they had against the euro area in the same year. So
//! the demand from abroad, the exports and the groups of a campaign belong together.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::csv::Csv;
use super::estimate::least_squares;

/// The group whose output is a variable of the cycle.
pub const HOME: &str = "euro_area";

/// Growth of the groups by year, percent.
pub type Growth = BTreeMap<i32, BTreeMap<String, f64>>;

pub fn growth(text: &str) -> Result<Growth, String> {
    let t = Csv::parse("partner_growth.csv", text)?;
    let (y, g, x) = (t.numbers("year")?, t.column("group")?, t.numbers("growth")?);
    let mut out = Growth::new();
    for r in 0..t.len() {
        out.entry(y[r] as i32)
            .or_default()
            .insert(t.text(r, g).into(), x[r]);
    }
    Ok(out)
}

/// Exports of goods by group and year, million EUR, all products.
pub fn exports(text: &str) -> Result<Growth, String> {
    let t = Csv::parse("partner_exports.csv", text)?;
    let (y, g, x) = (t.numbers("year")?, t.column("group")?, t.numbers("meur")?);
    let mut out = Growth::new();
    for r in 0..t.len() {
        *out.entry(y[r] as i32)
            .or_default()
            .entry(t.text(r, g).into())
            .or_default() += x[r];
    }
    Ok(out)
}

/// Growth of all partners, weighted by the exports of the year before; `None` without both.
pub fn all_partners(growth: &Growth, exports: &Growth, year: i32) -> Option<f64> {
    let (g, w) = (growth.get(&year)?, exports.get(&(year - 1))?);
    let mut sum = (0.0, 0.0);
    for (group, w) in w {
        sum.0 += w * g.get(group)?;
        sum.1 += w;
    }
    Some(sum.0 / sum.1)
}

/// Line through `(x, y)`: constant, slope, share of the variance.
pub fn line(points: &[(f64, f64)]) -> Option<(f64, f64, f64)> {
    let x: Vec<Vec<f64>> = points.iter().map(|p| vec![1.0, p.0]).collect();
    let y: Vec<f64> = points.iter().map(|p| p.1).collect();
    let b = least_squares(&x, &y)?;
    let mean = y.iter().sum::<f64>() / y.len() as f64;
    let left: f64 = points
        .iter()
        .map(|p| (p.1 - b[0] - b[1] * p.0).powi(2))
        .sum();
    let all: f64 = y.iter().map(|y| (y - mean).powi(2)).sum();
    Some((b[0], b[1], 1.0 - left / all))
}

/// Growth of the groups against the euro area by year, points, without its mean: `partner_growth.csv` of a package.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Groups {
    pub names: Vec<String>,
    pub years: BTreeMap<i32, Vec<f64>>,
}

impl Groups {
    pub fn new(growth: &Growth, years: (i32, i32)) -> Self {
        let rows: Vec<(i32, &BTreeMap<String, f64>)> = growth
            .range(years.0..=years.1)
            .map(|(y, g)| (*y, g))
            .collect();
        // Only years with every group, so that the means belong to the same years.
        let most = rows.iter().map(|r| r.1.len()).max().unwrap_or(0);
        let full: Vec<_> = rows
            .into_iter()
            .filter(|r| r.1.len() == most && r.1.contains_key(HOME))
            .collect();
        let names: Vec<String> = full
            .first()
            .map(|r| r.1.keys().filter(|k| *k != HOME).cloned().collect())
            .unwrap_or_default();
        let mean: Vec<f64> = names
            .iter()
            .map(|n| full.iter().map(|r| r.1[n] - r.1[HOME]).sum::<f64>() / full.len() as f64)
            .collect();
        let years = full
            .iter()
            .map(|(y, g)| {
                let row = names.iter().zip(&mean).map(|(n, m)| g[n] - g[HOME] - m);
                (*y, row.collect())
            })
            .collect();
        Self { names, years }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let t = Csv::parse("partner_growth.csv", text)?;
        let y = t.numbers("year")?;
        let head = text.lines().next().unwrap_or_default();
        let names: Vec<String> = head.split(',').skip(1).map(str::to_string).collect();
        let columns = names
            .iter()
            .map(|n| t.numbers(n))
            .collect::<Result<Vec<_>, _>>()?;
        let years = (0..t.len())
            .map(|r| (y[r] as i32, columns.iter().map(|c| c[r]).collect()))
            .collect();
        Ok(Self { names, years })
    }

    pub fn write(&self) -> String {
        let mut t = format!("year,{}\n", self.names.join(","));
        for (y, row) in &self.years {
            let row: Vec<String> = row.iter().map(|x| format!("{x:.4}")).collect();
            // Writing to a string cannot fail.
            let _ = writeln!(t, "{y},{}", row.join(","));
        }
        t
    }

    /// One quarter: `levels` are the outputs of the groups against the euro area, percent. `quarter` is the drawn quarter of the
    /// record; a share `back` of the difference disappears.
    pub fn step(&self, levels: &mut Vec<f64>, quarter: Option<i32>, back: f64) {
        levels.resize(self.names.len(), 0.0);
        let row = quarter.and_then(|q| self.years.get(&q.div_euclid(4)));
        for (k, l) in levels.iter_mut().enumerate() {
            *l = (*l + row.map_or(0.0, |r| r[k] / 4.0)) * (1.0 - back);
        }
    }
}

/// A large company of the open sources. Its size is published, its future in the game follows the output of its home region.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldCompany {
    pub name: String,
    /// Two-letter code of the country of the head office.
    pub country: String,
    /// Group of the country; `None` without a table of the groups.
    pub group: Option<String>,
    pub product: String,
    pub revenue_meur: f64,
    pub year: i32,
}

/// Companies of `world_companies.csv` with the groups of `country_groups.csv` (may be empty), largest first.
pub fn companies(text: &str, groups: &str) -> Result<Vec<WorldCompany>, String> {
    let mut of = BTreeMap::new();
    if !groups.is_empty() {
        let t = Csv::parse("country_groups.csv", groups)?;
        let (c, g) = (t.column("iso2")?, t.column("group")?);
        of = (0..t.len())
            .map(|r| (t.text(r, c).to_string(), t.text(r, g).to_string()))
            .collect();
    }
    let t = Csv::parse("world_companies.csv", text)?;
    let (n, c, p) = (
        t.column("name")?,
        t.column("country")?,
        t.column("product")?,
    );
    let (x, y) = (t.numbers("revenue_meur")?, t.numbers("year")?);
    let mut out: Vec<WorldCompany> = (0..t.len())
        .map(|r| WorldCompany {
            name: t.text(r, n).into(),
            country: t.text(r, c).into(),
            group: of.get(t.text(r, c)).cloned(),
            product: t.text(r, p).into(),
            revenue_meur: x[r],
            year: y[r] as i32,
        })
        .collect();
    out.sort_by(|a, b| b.revenue_meur.total_cmp(&a.revenue_meur));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROWTH: &str = "year,group,growth\n2001,euro_area,1\n2001,asia,5\n2002,euro_area,3\n2002,asia,5\n2003,euro_area,2\n";

    #[test]
    fn groups_deviate_from_the_euro_area_without_a_mean() {
        let g = growth(GROWTH).expect("growth");
        let t = Groups::new(&g, (2000, 2010));
        assert_eq!(t.names, ["asia"]);
        // The incomplete year is left out.
        assert_eq!(
            t.years,
            BTreeMap::from([(2001, vec![1.0]), (2002, vec![-1.0])])
        );
        assert_eq!(Groups::parse(&t.write()).expect("table"), t);
        let mut level = Vec::new();
        for q in 0..4 {
            t.step(&mut level, Some(4 * 2001 + q), 0.0);
        }
        assert!((level[0] - 1.0).abs() < 1e-12);
        t.step(&mut level, None, 0.5);
        assert!((level[0] - 0.5).abs() < 1e-12);
    }

    #[test]
    fn all_partners_are_weighted_by_the_exports_before() {
        let g = growth(GROWTH).expect("growth");
        let e = exports(
            "year,product,group,meur\n2001,A,euro_area,60\n2001,B,euro_area,15\n2001,A,asia,25\n",
        )
        .expect("exports");
        assert!((all_partners(&g, &e, 2002).expect("year") - 3.5).abs() < 1e-12);
        assert_eq!(all_partners(&g, &e, 2001), None);
        let c = companies(
            "name,country,product,revenue_meur,year\nB,XX,C10,1,2020\nA,JP,C29,5,2021\n",
            "iso2,iso3,group\nJP,JPN,asia\n",
        )
        .expect("companies");
        assert_eq!(
            (c[0].name.as_str(), c[0].group.as_deref()),
            ("A", Some("asia"))
        );
        assert_eq!(c[1].group, None);
        let (a, b, r) = line(&[(0.0, 1.0), (1.0, 3.0), (2.0, 5.0)]).expect("line");
        assert!((a - 1.0).abs() < 1e-9 && (b - 2.0).abs() < 1e-9 && (r - 1.0).abs() < 1e-9);
    }
}
