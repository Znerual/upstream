//! State elections in the second round of the voter model (`docs/modules/politics-voters.md`, section 12): the last result, a pull to the
//! own mean, the change of the nation in points, the governor and the parties of the federal government.

use super::fit::minimum;
use super::model::{self, FLOOR, JUDGED, N, Shares};
use super::panel::{HALVES, Spread};
use super::rules::{Election, Prior, Voters};

pub const NAMES: [&str; 4] = ["pull", "nation", "governor", "federal"];
const PRIORS: [Prior; 4] = [[0.2, 0.2], [0.5, 0.3], [0.02, 0.04], [-0.04, 0.04]];
const BEND: f64 = 3.0;
const ERROR: f64 = 3.0;

/// A state election with what is known before it.
#[derive(Clone, Debug)]
pub struct Case {
    pub area: usize,
    pub date: (i32, u32),
    pub last: Shares,
    pub result: Shares,
    pub mean: Shares,
    /// Change of the national shares between the National Council elections before the last and before this election.
    pub nation: Shares,
    pub governor: usize,
    pub federal: Vec<usize>,
    pub term: f64,
}

/// The election at `date` after `past`; without a result the last one stands for it.
pub fn case(
    v: &Voters,
    past: &[&Election],
    date: (i32, u32),
    half: usize,
    result: Option<&Election>,
) -> Case {
    let last = past[past.len() - 1];
    let mut mean = [0.0; N];
    let mut all = 0.0;
    for (age, e) in past.iter().rev().enumerate() {
        let w = 0.5f64.powf(age as f64 / HALVES[half]);
        all += w;
        (0..N).for_each(|i| mean[i] += w * e.shares[i]);
    }
    let nation = |date| {
        let e = v.elections.iter().rfind(|e| e.area == 0 && e.date < date);
        e.map(|e| e.shares)
    };
    let federal = v.government(0, date);
    let years =
        f64::from(date.0 - last.date.0) + (f64::from(date.1) - f64::from(last.date.1)) / 12.0;
    Case {
        area: last.area,
        date,
        last: last.shares,
        result: result.map_or(last.shares, |e| e.shares),
        mean: mean.map(|x| x / all),
        nation: match (nation(last.date), nation(date)) {
            (Some(a), Some(b)) => std::array::from_fn(|i| b[i] - a[i]),
            _ => [0.0; N],
        },
        governor: v.government(last.area, date).head,
        federal: std::iter::once(federal.head)
            .chain(federal.partners)
            .collect(),
        term: (years / 4.0).clamp(0.0, 1.0),
    }
}

/// All state elections of the record from the second one on.
pub fn cases(v: &Voters, half: usize) -> Vec<Case> {
    let mut out = Vec::new();
    for area in 1..v.areas.len() {
        let all: Vec<&Election> = v.elections.iter().filter(|e| e.area == area).collect();
        out.extend((1..all.len()).map(|k| case(v, &all[..k], all[k].date, half, Some(all[k]))));
    }
    out
}

pub fn effects(a: &[f64], c: &Case) -> Shares {
    std::array::from_fn(|i| {
        let p = c.last[i].max(FLOOR);
        let moved = a[0] * c.term * (c.mean[i] - c.last[i]) + a[1] * c.nation[i];
        let mut x = ((p + moved).max(0.1 * p) / p).ln();
        if c.governor == i {
            x += a[2] * c.term;
        }
        if c.federal.contains(&i) {
            x += a[3] * c.term;
        }
        x
    })
}

pub fn predict(a: &[f64], c: &Case) -> Shares {
    let mut x = [[0.0; N]; model::CAUSES];
    x[0] = effects(a, c);
    model::apply(&c.last, &x)
}

pub fn fit(cases: &[&Case]) -> Vec<f64> {
    let f = |a: &[f64]| {
        cases
            .iter()
            .flat_map(|c| {
                let now = predict(a, c);
                (0..N).map(move |i| {
                    let r = 100.0 * (now[i] - c.result[i]);
                    let bent = 2.0 * BEND * BEND * ((1.0 + (r / BEND).powi(2)).sqrt() - 1.0);
                    r.signum() * bent.sqrt() / ERROR
                })
            })
            .collect()
    };
    minimum(&f, &PRIORS)
}

/// Predictions with each state left out.
pub fn left_out(cases: &[Case]) -> Vec<Shares> {
    cases
        .iter()
        .map(|c| c.area)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .flat_map(|area| {
            let others: Vec<&Case> = cases.iter().filter(|c| c.area != area).collect();
            let a = fit(&others);
            let mine: Vec<Shares> = cases
                .iter()
                .filter(|c| c.area == area)
                .map(|c| predict(&a, c))
                .collect();
            mine
        })
        .collect()
}

fn unit(error: f64, p: f64) -> f64 {
    let p = p.clamp(0.01, 0.99);
    error * error / (p * (1.0 - p))
}

/// Deviation of the errors of the judged camps that stood before.
pub fn deviation(p: &[Shares], cases: &[Case]) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for (p, c) in p.iter().zip(cases) {
        for i in (0..JUDGED).filter(|i| c.last[*i] > 0.0) {
            sum += unit(p[i] - c.result[i], p[i]);
            n += 1.0;
        }
    }
    (sum / n).sqrt()
}

/// Deviation of the chance at an election after the errors `past` of the same state, oldest first.
pub fn chance(s: &Spread, past: &[(Shares, &Case)]) -> f64 {
    let keep = 0.5f64.powf(1.0 / s.half);
    let (mut sum, mut n) = (0.0, 0.0);
    for (p, c) in past {
        (sum, n) = (keep * sum, keep * n);
        for i in (0..JUDGED).filter(|i| c.last[*i] > 0.0) {
            sum += unit(p[i] - c.result[i], p[i]);
            n += 1.0;
        }
    }
    ((s.weight * s.deviation.powi(2) + sum) / (s.weight + n)).sqrt()
}
