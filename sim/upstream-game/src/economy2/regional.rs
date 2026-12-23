//! What the record of the federal states explains of their growth against the country, and the rest that stays random
//! (`docs/modules/economy.md`, section 4a).
//!
//! Growth of a state minus growth of the country = structure + rest. The structure is what the state would gain if each of its
//! groups of sections grew as in the country, `sum_k (w_ks - w_k) g_k` with the shares `w` of the year before. The model makes this part itself,
//! because every cell follows the demand for its product; the rests of the record are the random part of the game.

use std::collections::BTreeMap;

use super::csv::Csv;
use super::price_fit::Row;

/// Value added by group of sections: `(year, state, sections)`, state 0 is the country, sections `total` are all.
pub struct StateRecord {
    now: BTreeMap<(i32, u32, String), f64>,
    nights: BTreeMap<(i32, u32), f64>,
    sections: Vec<String>,
    pub states: Vec<u32>,
    pub years: (i32, i32),
}

/// Sections of tourism, trade and transport.
const TOURISM: &str = "GHI";

impl StateRecord {
    /// From `state_growth.csv` and `state_nights.csv` of the inputs.
    pub fn parse(growth: &str, nights: &str) -> Result<Self, String> {
        let t = Csv::parse("state_growth.csv", growth)?;
        let (y, s, k, v) = (
            t.numbers("year")?,
            t.numbers("state")?,
            t.column("sections")?,
            t.numbers("now")?,
        );
        let mut now = BTreeMap::new();
        let (mut sections, mut states) = (Vec::new(), Vec::new());
        for r in 0..t.len() {
            let name = t.text(r, k).to_string();
            if name != "total" && !sections.contains(&name) {
                sections.push(name.clone());
            }
            if s[r] > 0.0 && !states.contains(&(s[r] as u32)) {
                states.push(s[r] as u32);
            }
            now.insert((y[r] as i32, s[r] as u32, name), v[r]);
        }
        states.sort_unstable();
        let t = Csv::parse("state_nights.csv", nights)?;
        let (ny, ns, n) = (
            t.numbers("year")?,
            t.numbers("state")?,
            t.numbers("nights")?,
        );
        let year = |f: fn(f64, f64) -> f64, start: f64| y.iter().copied().fold(start, f) as i32;
        Ok(Self {
            now,
            nights: (0..t.len())
                .map(|r| ((ny[r] as i32, ns[r] as u32), n[r]))
                .collect(),
            sections,
            states,
            years: (year(f64::min, f64::INFINITY) + 1, year(f64::max, 0.0)),
        })
    }

    fn value(&self, year: i32, state: u32, sections: &str) -> f64 {
        self.now
            .get(&(year, state, sections.to_string()))
            .copied()
            .unwrap_or(f64::NAN)
    }

    fn growth(&self, year: i32, state: u32, sections: &str) -> f64 {
        100.0 * (self.value(year, state, sections) / self.value(year - 1, state, sections)).ln()
    }

    fn share(&self, year: i32, state: u32, sections: &str) -> f64 {
        self.value(year, state, sections) / self.value(year, state, "total")
    }

    /// Growth of a state minus that of the country, points.
    pub fn deviation(&self, year: i32, state: u32) -> f64 {
        self.growth(year, state, "total") - self.growth(year, 0, "total")
    }

    pub fn structure(&self, year: i32, state: u32) -> f64 {
        self.sections
            .iter()
            .map(|k| {
                (self.share(year - 1, state, k) - self.share(year - 1, 0, k))
                    * self.growth(year, 0, k)
            })
            .sum()
    }

    /// Growth of the nights in tourist accommodation times the share of trade, transport and tourism, against the mean of the states.
    pub fn tourism(&self, year: i32, state: u32) -> f64 {
        let one = |s: u32| {
            let n = |y: i32| self.nights.get(&(y, s)).copied().unwrap_or(f64::NAN);
            self.share(year - 1, s, TOURISM) * 100.0 * (n(year) / n(year - 1)).ln()
        };
        let mean = self.states.iter().map(|s| one(*s)).sum::<f64>() / self.states.len() as f64;
        one(state) - mean
    }

    /// Rows for `price_fit::Fit`: structure and, on request, tourism. A year counts as four quarters.
    pub fn rows(&self, years: &[i32], tourism: bool) -> Vec<Row> {
        years
            .iter()
            .flat_map(|y| {
                self.states
                    .iter()
                    .enumerate()
                    .map(move |(k, s)| (*y, k, *s))
            })
            .map(|(y, k, s)| {
                let mut x = vec![self.structure(y, s)];
                if tourism {
                    x.push(self.tourism(y, s));
                }
                (k, 4 * y, x, self.deviation(y, s))
            })
            .collect()
    }

    /// The part of a year that the structure does not explain, by state, points; the mean over the years is taken out.
    pub fn rests(&self, years: &[i32]) -> Vec<(i32, Vec<f64>)> {
        let mut out: Vec<(i32, Vec<f64>)> = years
            .iter()
            .map(|y| {
                let v = self
                    .states
                    .iter()
                    .map(|s| self.deviation(*y, *s) - self.structure(*y, *s));
                (*y, v.collect())
            })
            .collect();
        for k in 0..self.states.len() {
            let mean = out.iter().map(|r| r.1[k]).sum::<f64>() / out.len().max(1) as f64;
            out.iter_mut().for_each(|r| r.1[k] -= mean);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two states, two groups of sections; tourism grows by 10 %, farming not at all, in both states.
    fn record(extra: f64) -> StateRecord {
        let mut t = String::from("year,state,sections,now,volume\n");
        let mut n = String::from("year,state,nights\n");
        for y in 0..3 {
            let g = 1.1_f64.powi(y);
            let e = extra.powi(y);
            let rows = [(1, 80.0 * g * e, 20.0 * e), (2, 30.0 * g, 70.0)];
            let sum = |k: usize| rows.iter().map(|r| [r.1, r.2][k]).sum::<f64>();
            for (s, a, b) in rows.into_iter().chain([(0, sum(0), sum(1))]) {
                t += &format!(
                    "{0},{s},GHI,{a},\n{0},{s},A,{b},\n{0},{s},total,{1},\n",
                    2000 + y,
                    a + b
                );
            }
            n += &format!("{0},1,{1}\n{0},2,{1}\n", 2000 + y, 100.0 * g);
        }
        StateRecord::parse(&t, &n).expect("record")
    }

    #[test]
    fn structure_explains_states_whose_industries_grow_as_in_the_country() {
        let r = record(1.0);
        assert_eq!((r.states.clone(), r.years), (vec![1, 2], (2001, 2002)));
        assert!(r.deviation(2001, 1) > 2.0 && r.deviation(2001, 2) < -2.0);
        for s in [1, 2] {
            assert!((r.structure(2001, s) - r.deviation(2001, s)).abs() < 0.15);
        }
        // Tourism counts by its share: state 1 has more of it.
        assert!(r.tourism(2001, 1) > 0.0 && (r.tourism(2001, 1) + r.tourism(2001, 2)).abs() < 1e-9);
        // Growth of its own is a rest, and the rests have no mean.
        let own = record(1.02);
        assert!(own.deviation(2001, 1) - own.structure(2001, 1) > 0.5);
        let rests = own.rests(&[2001, 2002]);
        assert!((rests[0].1[0] + rests[1].1[0]).abs() < 1e-9);
    }
}
