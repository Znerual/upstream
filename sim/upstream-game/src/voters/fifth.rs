//! Fifth round of the voter model (`docs/modules/politics-voters.md`, section 23): the form of the fourth round and a pull of a standing
//! camp to the usual level of its family. The game does not call this module; `examples/voters_entry.rs` does.

use super::fit::minimum;
use super::model::{N, Shares};
use super::panel::{self, BEND, Case, EFFECTS, ERROR, Form, GROUPS, PRIORS, SIX, points};
use super::rules::Prior;

const BACK: Prior = [0.0, 0.1];

/// Strength of the new pull: fitted, or fixed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Back {
    Fitted,
    Fixed(f64),
}

/// Effects of the second round and the pull to the level.
#[derive(Clone, Debug, PartialEq)]
pub struct Fifth {
    pub volatility: f64,
    pub effects: [f64; EFFECTS],
    pub back: f64,
    pub level: [f64; SIX],
}

/// Mean share of each camp over the elections at which it stood.
pub fn level(cases: &[&Case]) -> [f64; SIX] {
    std::array::from_fn(|i| {
        let mine = cases.iter().map(|c| c.result[i]).filter(|x| *x > 0.0);
        let (sum, n) = mine.fold((0.0, 0.0), |(s, n), x| (s + x, n + 1.0));
        if n > 0.0 { sum / n } else { 0.0 }
    })
}

fn forecast(form: &Form, a: &[f64], level: &[f64; SIX], usual: f64, c: &Case) -> Shares {
    let x = panel::effects(form, &a[..EFFECTS], usual, c);
    let mut p: Shares = std::array::from_fn(|i| {
        let mut sum: f64 = x.iter().map(|g| g[i]).sum();
        if i < SIX {
            sum += points(c.last[i], a[EFFECTS] * c.term * (level[i] - c.last[i]));
        }
        c.last[i] * sum.exp()
    });
    let all: f64 = p.iter().sum();
    p.iter_mut().for_each(|v| *v /= all);
    p
}

impl Fifth {
    pub fn predict(&self, form: &Form, c: &Case) -> Shares {
        self.predict_at(form, c, &self.level)
    }

    /// The forecast with another level of the families.
    pub fn predict_at(&self, form: &Form, c: &Case, level: &[f64; SIX]) -> Shares {
        let mut a = self.effects.to_vec();
        a.push(self.back);
        forecast(form, &a, level, self.volatility, c)
    }

    /// As [`panel::fit`], with the pull to the level.
    pub fn fit(form: &Form, back: Back, cases: &[&Case]) -> Self {
        let level = level(cases);
        Self {
            level,
            ..Self::fit_at(form, back, cases, &vec![level; cases.len()])
        }
    }

    /// The fit with a level for every case; the field `level` stays zero.
    pub fn fit_at(form: &Form, back: Back, cases: &[&Case], levels: &[[f64; SIX]]) -> Self {
        let volatility = panel::volatility(cases);
        let mut prior = [[0.0; 2]; EFFECTS + 1];
        for (on, (_, members)) in form.groups.iter().zip(GROUPS) {
            if *on {
                members.iter().for_each(|k| prior[*k] = PRIORS[*k]);
            }
        }
        // A prior without deviation keeps its value.
        prior[EFFECTS] = match back {
            Back::Fitted => BACK,
            Back::Fixed(b) => [b, 0.0],
        };
        let f = |a: &[f64]| {
            cases
                .iter()
                .zip(levels)
                .flat_map(|(c, level)| {
                    let now = forecast(form, a, level, volatility, c);
                    (0..N).map(move |i| {
                        let r = 100.0 * (now[i] - c.result[i]);
                        let bent = 2.0 * BEND * BEND * ((1.0 + (r / BEND).powi(2)).sqrt() - 1.0);
                        r.signum() * bent.sqrt() / ERROR
                    })
                })
                .collect()
        };
        let a = minimum(&f, &prior);
        Self {
            volatility,
            effects: std::array::from_fn(|k| a[k]),
            back: a[EFFECTS],
            level: [0.0; SIX],
        }
    }
}

/// Predictions of every case by the model fitted on the other countries.
pub fn left_out(form: &Form, back: Back, cases: &[Case]) -> Vec<Shares> {
    let mut countries: Vec<&str> = cases.iter().map(|c| c.country.as_str()).collect();
    countries.dedup();
    let mut out = Vec::with_capacity(cases.len());
    for country in countries {
        let others: Vec<&Case> = cases.iter().filter(|c| c.country != country).collect();
        let m = Fifth::fit(form, back, &others);
        let mine = cases.iter().filter(|c| c.country == country);
        out.extend(mine.map(|c| m.predict(form, c)));
    }
    out
}
