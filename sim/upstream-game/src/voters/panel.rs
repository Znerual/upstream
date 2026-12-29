//! Second round of the voter model: one structure for the parliamentary elections of many countries, its choice, range and test
//! (`docs/modules/politics-voters.md`, section 12). The game does not call this module; `examples/voters_panel.rs` does.

use serde::Deserialize;

use super::fit::minimum;
use super::model::{self, CAMPS, FLOOR, N, Shares, THIRD, chance_deviation};
use super::normal;
use super::rules::Prior;
use crate::economy2::csv::Csv;
use crate::economy2::estimate::quantile;

/// The camps in the error of an election: all but the small lists.
pub const SIX: usize = N - 1;
const GREEN: usize = 3;
/// Half-lives of the own mean, in elections.
pub const HALVES: [f64; 4] = [1.0, 2.0, 4.0, 8.0];
pub const EFFECTS: usize = 10;
pub const NAMES: [&str; EFFECTS] = [
    "pull",
    "head",
    "partner",
    "growth",
    "unemployment",
    "inflation",
    "tide",
    "immigration",
    "environment",
    "asylum",
];
/// Priors of section 12, in the order of [`NAMES`].
pub(super) const PRIORS: [Prior; EFFECTS] = [
    [0.2, 0.2],
    [-0.05, 0.05],
    [-0.05, 0.05],
    [0.0175, 0.0175],
    [-0.03, 0.03],
    [-0.01, 0.01],
    [0.5, 0.5],
    [0.1, 0.1],
    [0.1, 0.1],
    [0.15, 0.15],
];
/// Groups of causes and the effects in them.
pub const GROUPS: [(&str, &[usize]); 7] = [
    ("pull", &[0]),
    ("incumbency", &[1, 2]),
    ("economy", &[3, 4, 5]),
    ("tide", &[6]),
    ("migration", &[7]),
    ("environment", &[8]),
    ("asylum", &[9]),
];
/// Bend of the loss and deviation of the errors in the likelihood, points.
pub(super) const BEND: f64 = 3.0;
pub(super) const ERROR: f64 = 3.0;
/// Weight of the usual volatility in that of a country, values.
const VOLATILITY_WEIGHT: f64 = 10.0;

/// Which causes the model has, and in which form.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Form {
    /// By [`GROUPS`].
    pub groups: [bool; 7],
    /// Index into [`HALVES`].
    pub half: usize,
    pub pull_in_points: bool,
    pub tide_in_points: bool,
    /// Incumbency in proportion to the past volatility of the country.
    pub scaled: bool,
}

/// Range of the chance: weight of the prior deviation (values), half-life of the errors (elections), degrees of freedom; the last two
/// are infinite for "none" and "normal".
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spread {
    pub deviation: f64,
    pub weight: f64,
    pub half: f64,
    pub freedom: f64,
}

/// The frozen model.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frozen {
    pub form: Form,
    pub effects: [f64; EFFECTS],
    /// Usual volatility: deviation of the last result in units of `sqrt(p (1 - p))`.
    pub volatility: f64,
    /// Effects in state elections ([`super::regions::NAMES`]) and the prior deviation of their chance.
    pub states: [f64; 4],
    pub states_deviation: f64,
    pub spread: Spread,
}

/// An election with what the model knows before it.
#[derive(Clone, Debug)]
pub struct Case {
    pub group: String,
    pub country: String,
    pub year: f64,
    pub last: Shares,
    pub result: Shares,
    pub head: Shares,
    pub partner: Shares,
    pub economy: [f64; 3],
    /// Families abroad at the last election and now.
    pub tide: [Shares; 2],
    /// Changes of the logarithms of immigration, environment and asylum applications.
    pub issues: [f64; 3],
    /// Own mean by [`HALVES`].
    pub mean: [Shares; 4],
    /// Part of four years since the last election.
    pub term: f64,
    /// Sum of the squares and number of the earlier changes in units of `p (1 - p)`.
    pub past: (f64, f64),
    /// Elections in a row at which a camp has stood, the last one included; 0 when it had no votes there.
    pub stood: [u32; N],
    /// Year of the first election of the country in the table.
    pub since: f64,
}

pub(super) fn year(date: &str) -> Result<f64, String> {
    let p: Vec<f64> = date.split('-').filter_map(|x| x.parse().ok()).collect();
    match p[..] {
        [y, m, d] => Ok(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.0),
        _ => Err(format!("panel.csv: bad date {date}")),
    }
}

/// Square of an error in units of `p (1 - p)`.
pub fn unit(error: f64, p: f64) -> f64 {
    let p = p.clamp(0.01, 0.99);
    error * error / (p * (1.0 - p))
}

/// Cases of a table of `pipeline/politics_panel.py`: from the third election of a country on.
pub fn read(text: &str) -> Result<Vec<Case>, String> {
    let t = Csv::parse("panel.csv", text)?;
    let columns = |prefix: &str, n: usize| -> Result<Vec<usize>, String> {
        CAMPS[..n]
            .iter()
            .map(|c| t.column(&format!("{prefix}{c}")))
            .collect()
    };
    let (share, head, partner, tide) = (
        columns("", N)?,
        columns("head_", N)?,
        columns("partner_", N)?,
        columns("tide_", SIX)?,
    );
    let named = |names: [&str; 3]| -> Result<Vec<usize>, String> {
        names.iter().map(|n| t.column(n)).collect()
    };
    let economy = named(["growth", "unemployment", "inflation"])?;
    let issues = named(["immigration", "environment", "asylum"])?;
    let (group, country, date) = (t.column("group")?, t.column("country")?, t.column("date")?);
    let shares = |r: usize, c: &[usize], scale: f64| -> Result<Shares, String> {
        let mut p = [0.0; N];
        for (i, k) in c.iter().enumerate() {
            p[i] = t.number(r, *k)? / scale;
        }
        Ok(p)
    };
    let mut out: Vec<Case> = Vec::new();
    let mut first = 0;
    let mut past = (0.0, 0.0);
    let mut stood = [0; N];
    for r in 0..t.len() {
        if r == 0 || t.text(r, country) != t.text(r - 1, country) {
            first = r;
            past = (0.0, 0.0);
            stood = [0; N];
            continue;
        }
        let (last, result) = (shares(r - 1, &share, 100.0)?, shares(r, &share, 100.0)?);
        for (n, p) in stood.iter_mut().zip(&last) {
            *n = if *p > 0.0 { *n + 1 } else { 0 };
        }
        if r >= first + 2 {
            let mut mean = [[0.0; N]; 4];
            for (m, h) in mean.iter_mut().zip(HALVES) {
                let mut all = 0.0;
                for k in first..r {
                    let w = 0.5f64.powf((r - 1 - k) as f64 / h);
                    let p = shares(k, &share, 100.0)?;
                    all += w;
                    (0..N).for_each(|i| m[i] += w * p[i]);
                }
                m.iter_mut().for_each(|x| *x /= all);
            }
            let mut e = [0.0; 3];
            for (x, k) in e.iter_mut().zip(&economy) {
                *x = t.maybe(r, *k)?.unwrap_or(0.0);
            }
            // Only inflation above 2 percent.
            e[2] = (e[2] - 2.0).max(0.0);
            let mut change = [0.0; 3];
            for (x, k) in change.iter_mut().zip(&issues) {
                if let (Some(a), Some(b)) = (t.maybe(r - 1, *k)?, t.maybe(r, *k)?) {
                    *x = (b.max(1.0) / a.max(1.0)).ln();
                }
            }
            let (from, to) = (year(t.text(r - 1, date))?, year(t.text(r, date))?);
            out.push(Case {
                group: t.text(r, group).into(),
                country: t.text(r, country).into(),
                year: to,
                last,
                result,
                head: shares(r, &head, 1.0)?,
                partner: shares(r, &partner, 1.0)?,
                economy: e,
                tide: [shares(r - 1, &tide, 100.0)?, shares(r, &tide, 100.0)?],
                issues: change,
                mean,
                term: ((to - from) / 4.0).clamp(0.0, 1.0),
                past,
                stood,
                since: year(t.text(first, date))?,
            });
        }
        for i in (0..SIX).filter(|i| last[*i] > 0.0) {
            past.0 += unit(result[i] - last[i], last[i]);
            past.1 += 1.0;
        }
    }
    Ok(out)
}

/// Usual volatility of a set of elections.
pub fn volatility(cases: &[&Case]) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for c in cases {
        for i in (0..SIX).filter(|i| c.last[*i] > 0.0) {
            sum += unit(c.result[i] - c.last[i], c.last[i]);
            n += 1.0;
        }
    }
    (sum / n).sqrt()
}

/// Effect of a change of `d` points on a share.
pub(super) fn points(share: f64, d: f64) -> f64 {
    let p = share.max(FLOOR);
    ((p + d).max(0.1 * p) / p).ln()
}

/// Effects by group of causes and camp.
pub fn effects(form: &Form, a: &[f64], usual: f64, c: &Case) -> [Shares; 7] {
    let mut x = [[0.0; N]; 7];
    let mean = &c.mean[form.half];
    let scale = if form.scaled {
        ((VOLATILITY_WEIGHT * usual * usual + c.past.0) / (VOLATILITY_WEIGHT + c.past.1)).sqrt()
            / usual
    } else {
        1.0
    };
    let economy = a[3] * c.economy[0] + a[4] * c.economy[1] + a[5] * c.economy[2];
    for i in 0..N {
        let p = c.last[i];
        x[0][i] = if form.pull_in_points {
            points(p, a[0] * c.term * (mean[i] - p))
        } else {
            a[0] * c.term * (model::ln(mean[i]) - model::ln(p))
        };
        x[1][i] = scale * c.term * (a[1] * c.head[i] + a[2] * c.partner[i]);
        x[2][i] = economy * (c.head[i] + 0.5 * c.partner[i]);
        let [then, now] = [c.tide[0][i], c.tide[1][i]];
        x[3][i] = if form.tide_in_points {
            points(p, a[6] * (now - then))
        } else if then > 0.0 {
            a[6] * (model::ln(now) - model::ln(then))
        } else {
            0.0
        };
    }
    let free = 1.0 - (c.head[THIRD] + c.partner[THIRD]).min(1.0);
    x[4][THIRD] = a[7] * c.issues[0] * free;
    x[5][GREEN] = a[8] * c.issues[1];
    x[6][THIRD] = a[9] * c.issues[2] * free;
    x
}

pub fn predict(form: &Form, a: &[f64], usual: f64, c: &Case) -> Shares {
    let x = effects(form, a, usual, c);
    let mut p: Shares =
        std::array::from_fn(|i| c.last[i] * x.iter().map(|g| g[i]).sum::<f64>().exp());
    let all: f64 = p.iter().sum();
    p.iter_mut().for_each(|v| *v /= all);
    p
}

/// The naive rule of the families abroad: the last result plus their change in points, scaled to one.
pub fn abroad(c: &Case) -> Shares {
    let mut p: Shares = std::array::from_fn(|i| {
        if c.last[i] > 0.0 {
            (c.last[i] + c.tide[1][i] - c.tide[0][i]).max(0.0)
        } else {
            0.0
        }
    });
    let all: f64 = p.iter().sum();
    p.iter_mut().for_each(|v| *v /= all);
    p
}

/// The camps that had votes before or have them now.
pub fn counted(c: &Case) -> impl Iterator<Item = usize> + '_ {
    (0..SIX).filter(|i| c.last[*i] > 0.0 || c.result[*i] > 0.0)
}

/// Mean absolute error of an election, points.
pub fn error(p: &Shares, c: &Case) -> f64 {
    let n = counted(c).count() as f64;
    100.0 * counted(c).map(|i| (p[i] - c.result[i]).abs()).sum::<f64>() / n
}

/// Estimated effects: pseudo-Huber loss in points and the distance from the priors.
pub fn fit(form: &Form, usual: f64, cases: &[&Case]) -> Vec<f64> {
    let mut prior = [[0.0; 2]; EFFECTS];
    for (on, (_, members)) in form.groups.iter().zip(GROUPS) {
        if *on {
            members.iter().for_each(|k| prior[*k] = PRIORS[*k]);
        }
    }
    let f = |a: &[f64]| {
        cases
            .iter()
            .flat_map(|c| {
                let now = predict(form, a, usual, c);
                (0..N).map(move |i| {
                    let r = 100.0 * (now[i] - c.result[i]);
                    let bent = 2.0 * BEND * BEND * ((1.0 + (r / BEND).powi(2)).sqrt() - 1.0);
                    r.signum() * bent.sqrt() / ERROR
                })
            })
            .collect()
    };
    minimum(&f, &prior)
}

/// Predictions of every case by the model fitted on the other countries.
pub fn left_out(form: &Form, cases: &[Case]) -> Vec<Shares> {
    let mut countries: Vec<&str> = cases.iter().map(|c| c.country.as_str()).collect();
    countries.dedup();
    let mut out = Vec::with_capacity(cases.len());
    for country in countries {
        let others: Vec<&Case> = cases.iter().filter(|c| c.country != country).collect();
        let usual = volatility(&others);
        let a = fit(form, usual, &others);
        let mine = cases.iter().filter(|c| c.country == country);
        out.extend(mine.map(|c| predict(form, &a, usual, c)));
    }
    out
}

pub fn mean_error(p: &[Shares], cases: &[Case]) -> f64 {
    let sum: f64 = p.iter().zip(cases).map(|(p, c)| error(p, c)).sum();
    sum / cases.len() as f64
}

/// Deviation of the errors over the camps that stood before.
pub fn deviation(p: &[Shares], cases: &[Case]) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for (p, c) in p.iter().zip(cases) {
        for i in (0..SIX).filter(|i| c.last[*i] > 0.0) {
            sum += unit(p[i] - c.result[i], p[i]);
            n += 1.0;
        }
    }
    (sum / n).sqrt()
}

/// Deviation of the chance at each election, from the earlier errors in the same country.
pub fn deviations(s: &Spread, p: &[Shares], cases: &[Case]) -> Vec<f64> {
    let mut out = Vec::with_capacity(cases.len());
    let (mut sum, mut n) = (0.0, 0.0);
    for (k, (p, c)) in p.iter().zip(cases).enumerate() {
        if k == 0 || cases[k - 1].country != c.country {
            (sum, n) = (0.0, 0.0);
        }
        out.push(((s.weight * s.deviation.powi(2) + sum) / (s.weight + n)).sqrt());
        let keep = 0.5f64.powf(1.0 / s.half);
        (sum, n) = (keep * sum, keep * n);
        for i in (0..SIX).filter(|i| c.last[*i] > 0.0) {
            sum += unit(p[i] - c.result[i], p[i]);
            n += 1.0;
        }
    }
    out
}

/// A scale with mean square 1 that makes normal numbers Student's with `freedom` degrees of freedom.
pub(super) fn scale(freedom: f64, rng: &mut u64) -> f64 {
    if freedom.is_infinite() {
        return 1.0;
    }
    let chi: f64 = (0..freedom as u32).map(|_| normal(rng).powi(2)).sum();
    ((freedom - 2.0) / chi).sqrt()
}

/// Quantiles of the share of every camp.
pub fn range(
    p: &Shares,
    deviation: f64,
    freedom: f64,
    q: &[f64],
    draws: usize,
    seed: u64,
) -> Vec<Vec<f64>> {
    let mut rng = seed;
    let mut all = vec![Vec::new(); N];
    for _ in 0..draws {
        let w = scale(freedom, &mut rng);
        let mut x: Shares = std::array::from_fn(|i| {
            p[i] * (w * chance_deviation(deviation, p[i]) * normal(&mut rng)).exp()
        });
        let sum: f64 = x.iter().sum();
        x.iter_mut().for_each(|v| *v /= sum);
        (0..N).for_each(|i| all[i].push(x[i]));
    }
    all.iter_mut()
        .map(|x| {
            x.sort_by(f64::total_cmp);
            q.iter().map(|q| quantile(x, *q)).collect()
        })
        .collect()
}
