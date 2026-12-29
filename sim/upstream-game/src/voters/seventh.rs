//! Seventh round of the voter model (`docs/modules/politics-voters.md`, section 25): the level of a family follows the recent elections of
//! the other countries and stands still after the record. The game does not call this module; `examples/voters_entry.rs` does.

use super::fifth::Fifth;
use super::model::{CAMPS, Shares};
use super::panel::{self, Case, Form, SIX};
use super::sixth;
use crate::economy2::csv::Csv;

/// An election of the table: country, year, shares of the six camps.
type Election = (String, f64, [f64; SIX]);

/// All elections of the table, the first two of each country included.
pub fn elections(text: &str) -> Result<Vec<Election>, String> {
    let t = Csv::parse("panel.csv", text)?;
    let (country, date) = (t.column("country")?, t.column("date")?);
    (0..t.len())
        .map(|r| {
            let mut p = [0.0; SIX];
            for (p, c) in p.iter_mut().zip(CAMPS) {
                *p = t.number(r, t.column(c)?)? / 100.0;
            }
            Ok((t.text(r, country).into(), panel::year(t.text(r, date))?, p))
        })
        .collect()
}

/// How the level of a family is measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// Years after which an election counts half.
    pub half: f64,
    /// Whether only elections count at which the camp stood; else a missing camp counts as zero.
    pub standing: bool,
}

impl Level {
    /// Level before the year `at`, without the countries of `except`; `None` for a camp without an election that counts.
    pub fn at(&self, all: &[Election], at: f64, except: [&str; 2]) -> [Option<f64>; SIX] {
        let mut sum = [[0.0; 2]; SIX];
        for (country, year, p) in all {
            if *year >= at || except.contains(&country.as_str()) {
                continue;
            }
            let w = 0.5f64.powf((at - year) / self.half);
            for (s, p) in sum.iter_mut().zip(p) {
                if *p > 0.0 || !self.standing {
                    s[0] += w * p;
                    s[1] += w;
                }
            }
        }
        sum.map(|[s, n]| (n > 0.0).then(|| s / n))
    }
}

/// The level of a case; a camp without one keeps its last share, so nothing pulls it.
pub fn or_last(level: &[Option<f64>; SIX], c: &Case) -> [f64; SIX] {
    std::array::from_fn(|i| level[i].unwrap_or(c.last[i]))
}

/// End of the record, from which on the level stands still.
pub fn end(all: &[Election]) -> f64 {
    all.iter().map(|e| e.1).fold(0.0, f64::max) + 0.01
}

pub fn candidates() -> Vec<(Level, f64)> {
    let mut out = Vec::new();
    for standing in [true, false] {
        for half in [10.0, 20.0, 40.0] {
            for back in [0.05, 0.10, 0.15] {
                out.push((Level { half, standing }, back));
            }
        }
    }
    out
}

/// The form that round six left: lognormal chance with its mean kept, constants by family.
pub fn form(back: f64) -> sixth::Candidate {
    sixth::Candidate {
        on_shares: false,
        by_family: true,
        back,
    }
}

/// A fitted model with the path of the level seen from one country.
#[derive(Clone, Debug)]
pub struct Moving {
    pub causes: Fifth,
    /// Level from a year on, one entry a year to the end of the record.
    pub path: Vec<(f64, [Option<f64>; SIX])>,
}

impl Moving {
    pub fn new(causes: Fifth, level: Level, all: &[Election], country: &str) -> Self {
        let end = end(all);
        let years = (1946..end as i32 + 1).map(f64::from).chain([end]);
        let path = years.map(|y| (y, level.at(all, y, [country, ""])));
        Self {
            path: path.collect(),
            causes,
        }
    }

    pub fn predict(&self, form: &Form, c: &Case) -> Shares {
        let now = self.path.iter().rev().find(|p| p.0 <= c.year);
        let level = &now.unwrap_or(&self.path[0]).1;
        self.causes.predict_at(form, c, &or_last(level, c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_level_knows_only_earlier_elections_of_the_others() {
        let e = |c: &str, y: f64, p: f64| (c.to_string(), y, [p, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let all = [
            e("A", 1950.0, 0.4),
            e("B", 1960.0, 0.2),
            e("B", 1970.0, 0.0),
        ];
        let stood = Level {
            half: 10.0,
            standing: true,
        };
        let both = stood.at(&all, 1960.5, ["", ""])[0].unwrap();
        assert!(both > 0.2 && both < 0.3, "{both}");
        assert_eq!(stood.at(&all, 1960.0, ["", ""])[0], Some(0.4));
        assert_eq!(stood.at(&all, 1960.5, ["A", ""])[0], Some(0.2));
        assert_eq!(stood.at(&all, 1950.0, ["", ""])[0], None);
        // A missing camp counts as zero or not at all.
        assert_eq!(stood.at(&all, 1980.0, ["A", ""])[0], Some(0.2));
        let every = Level {
            standing: false,
            ..stood
        };
        assert!(every.at(&all, 1980.0, ["A", ""])[0].unwrap() < 0.1);
    }
}
