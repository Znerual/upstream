//! New lists and the election of the Federal President: small records, so the rules are simple.

use super::fit;
use super::model::{N, Shares};
use super::rules::{Candidate, ListRules, NewList, President, Prior, Voters};

/// The threshold of the National Council, percent.
pub const ENTRY: f64 = 4.0;

/// Distribution function of the normal distribution (Abramowitz and Stegun 26.2.17, error below 1e-7).
pub fn normal(z: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.231_641_9 * z.abs());
    let poly = t
        * (0.319_381_530
            + t * (-0.356_563_782
                + t * (1.781_477_937 + t * (-1.821_255_978 + t * 1.330_274_429))));
    let tail = (-0.5 * z * z).exp() / (2.0 * std::f64::consts::PI).sqrt() * poly;
    if z > 0.0 { 1.0 - tail } else { tail }
}

impl ListRules {
    pub fn mean(&self, kind: &str) -> f64 {
        match kind {
            "deputies" => self.deputies,
            "known" => self.known,
            _ => self.other,
        }
    }

    /// Chance to pass `percent` at the first election.
    pub fn chance(&self, kind: &str, percent: f64) -> f64 {
        1.0 - normal((percent.ln() - self.mean(kind)) / self.deviation)
    }

    /// Quantile of the first result, percent; `z` of the normal distribution.
    pub fn at(&self, kind: &str, z: f64) -> f64 {
        (self.mean(kind) + z * self.deviation).exp()
    }
}

/// Means by kind and the common deviation of the logarithm of the first results.
pub fn fit_lists(lists: &[&NewList]) -> ListRules {
    let mean = |kind: &str| {
        let v: Vec<f64> = lists
            .iter()
            .filter(|l| l.kind == kind)
            .map(|l| l.share.ln())
            .collect();
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    let mut r = ListRules {
        deputies: mean("deputies"),
        known: mean("known"),
        other: mean("other"),
        deviation: 0.0,
    };
    let sum: f64 = lists
        .iter()
        .map(|l| (l.share.ln() - r.mean(&l.kind)).powi(2))
        .sum();
    r.deviation = (sum / (lists.len() as f64 - 3.0)).sqrt();
    r
}

/// A first round: camp and incumbency of the candidates, shares, and the national shares before.
#[derive(Clone, Debug)]
pub struct Round {
    pub year: i32,
    pub names: Vec<String>,
    pub candidates: Vec<(usize, bool)>,
    pub shares: Vec<f64>,
    pub nation: Shares,
}

/// The recorded first rounds; a candidate who won the election before is the sitting President.
pub fn rounds(v: &Voters) -> Vec<Round> {
    let mut years: Vec<i32> = v.candidates.iter().map(|c| c.year).collect();
    years.dedup();
    let mut winner = String::new();
    years
        .iter()
        .map(|y| {
            let all: Vec<&Candidate> = v.candidates.iter().filter(|c| c.year == *y).collect();
            let sum: f64 = all.iter().map(|c| c.first).sum();
            let nation = v
                .elections
                .iter()
                .rfind(|e| e.area == 0 && e.date.0 < *y)
                .map_or([1.0 / N as f64; N], |e| e.shares);
            let round = Round {
                year: *y,
                names: all.iter().map(|c| c.name.clone()).collect(),
                candidates: all.iter().map(|c| (c.camp, c.name == winner)).collect(),
                shares: all.iter().map(|c| c.first / sum).collect(),
                nation,
            };
            let first = |a: &&&Candidate, b: &&&Candidate| {
                (a.second, a.first)
                    .partial_cmp(&(b.second, b.first))
                    .expect("votes are numbers")
            };
            winner = all
                .iter()
                .max_by(first)
                .map_or(String::new(), |c| c.name.clone());
            round
        })
        .collect()
}

/// Expected shares of the first round.
pub fn first_round(p: &President, candidates: &[(usize, bool)], nation: &Shares) -> Vec<f64> {
    let w: Vec<f64> = candidates
        .iter()
        .map(|(camp, sitting)| {
            let bonus = if *sitting { p.incumbent } else { 0.0 };
            (p.camp * nation[*camp].max(0.01).ln() + bonus).exp()
        })
        .collect();
    let all: f64 = w.iter().sum();
    w.iter().map(|x| x / all).collect()
}

/// Estimated effects, and `sigma` from the errors with each election left out.
pub fn fit_president(rounds: &[Round], prior: &President<Prior>, error: f64) -> (President, f64) {
    let run = |set: &[Round]| {
        let f = |a: &[f64]| {
            let p = President {
                camp: a[0],
                incumbent: a[1],
            };
            set.iter()
                .flat_map(|r| {
                    let now = first_round(&p, &r.candidates, &r.nation);
                    let pairs = now.into_iter().zip(r.shares.clone());
                    pairs.map(|(a, b)| 100.0 * (a - b) / error)
                })
                .collect()
        };
        let a = fit::minimum(&f, &[prior.camp, prior.incumbent]);
        President {
            camp: a[0],
            incumbent: a[1],
        }
    };
    let (mut sum, mut n) = (0.0, 0.0);
    for k in 0..rounds.len() {
        let mut others = rounds.to_vec();
        let r = others.remove(k);
        let now = first_round(&run(&others), &r.candidates, &r.nation);
        for (a, b) in now.iter().zip(&r.shares) {
            let p = a.clamp(0.01, 0.99);
            sum += (a - b).powi(2) / (p * (1.0 - p));
            n += 1.0;
        }
    }
    (run(rounds), (sum / n).sqrt())
}
