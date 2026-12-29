//! Fourth round of the voter model (`docs/modules/politics-voters.md`, section 15.9): the form of the second round with a closed list of
//! additions, and long runs. The game does not call this module; `examples/voters_entry.rs` does.

use serde::Deserialize;

use super::entry::{self, Rule};
use super::fit::minimum;
use super::model::{N, Shares, THIRD};
use super::panel::{self, BEND, Case, EFFECTS, ERROR, Form, GROUPS, HALVES, PRIORS, SIX};
use super::rules::Prior;

/// The effects of the second round, then: pull of a small camp, families abroad for the third camp, a camp that is new.
pub const ALL: usize = EFFECTS + 3;
const PULL: usize = 0;
const TIDE: usize = 6;
const NEW: Prior = [0.0, 0.1];
/// Last share below which a camp is small.
const SMALL: f64 = 0.05;
/// Elections in a row up to which a camp is new.
const YOUNG: u32 = 2;
/// Year of the last election of the fitting set.
const TODAY: f64 = 2026.8;

/// Additions to the form.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extra {
    pub small: bool,
    pub third: bool,
    pub new: bool,
    /// Half-life of the weight of an election in the fit, years; none when absent.
    pub years: Option<f64>,
}

/// The frozen model of the round (`regions/common/voters_fourth.toml`).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fourth {
    pub volatility: f64,
    pub effects: [f64; ALL],
    pub form: Form,
    pub extra: Extra,
    pub rule: Rule,
}

pub fn predict(form: &Form, extra: &Extra, a: &[f64], usual: f64, c: &Case) -> Shares {
    let base = panel::effects(form, &a[..EFFECTS], usual, c);
    let mut own: [f64; EFFECTS] = std::array::from_fn(|k| a[k]);
    (own[PULL], own[TIDE]) = (a[EFFECTS], a[EFFECTS + 1]);
    let own = panel::effects(form, &own, usual, c);
    let mut p: Shares = std::array::from_fn(|i| {
        let mut sum: f64 = base.iter().map(|g| g[i]).sum();
        // The places of the pull and of the families abroad in the groups.
        if extra.small && c.last[i] < SMALL {
            sum += own[0][i] - base[0][i];
        }
        if extra.third && i == THIRD {
            sum += own[3][i] - base[3][i];
        }
        if extra.new && i < SIX && (1..=YOUNG).contains(&c.stood[i]) {
            sum += a[EFFECTS + 2];
        }
        c.last[i] * sum.exp()
    });
    let all: f64 = p.iter().sum();
    p.iter_mut().for_each(|v| *v /= all);
    p
}

/// As [`panel::fit`], with the additions and the weight by age.
pub fn fit(form: &Form, extra: &Extra, usual: f64, cases: &[&Case]) -> Vec<f64> {
    let mut prior = [[0.0; 2]; ALL];
    for (on, (_, members)) in form.groups.iter().zip(GROUPS) {
        if *on {
            members.iter().for_each(|k| prior[*k] = PRIORS[*k]);
        }
    }
    if extra.small {
        prior[EFFECTS] = PRIORS[PULL];
    }
    if extra.third {
        prior[EFFECTS + 1] = PRIORS[TIDE];
    }
    if extra.new {
        prior[EFFECTS + 2] = NEW;
    }
    let f = |a: &[f64]| {
        cases
            .iter()
            .flat_map(|c| {
                let now = predict(form, extra, a, usual, c);
                let weight = extra
                    .years
                    .map_or(1.0, |y| 0.5f64.powf((TODAY - c.year) / y));
                (0..N).map(move |i| {
                    let r = 100.0 * (now[i] - c.result[i]);
                    let bent = 2.0 * BEND * BEND * ((1.0 + (r / BEND).powi(2)).sqrt() - 1.0);
                    r.signum() * (weight * bent).sqrt() / ERROR
                })
            })
            .collect()
    };
    minimum(&f, &prior)
}

/// Predictions of every case by the model fitted on the other countries.
pub fn left_out(form: &Form, extra: &Extra, cases: &[Case]) -> Vec<Shares> {
    let mut countries: Vec<&str> = cases.iter().map(|c| c.country.as_str()).collect();
    countries.dedup();
    let mut out = Vec::with_capacity(cases.len());
    for country in countries {
        let others: Vec<&Case> = cases.iter().filter(|c| c.country != country).collect();
        let usual = panel::volatility(&others);
        let a = fit(form, extra, usual, &others);
        let mine = cases.iter().filter(|c| c.country == country);
        out.extend(mine.map(|c| predict(form, extra, &a, usual, c)));
    }
    out
}

/// Mean shares of the six camps by decade, lowest and highest.
pub fn decades(cases: &[Case]) -> [[f64; 2]; SIX] {
    let mut out = [[f64::INFINITY, 0.0]; SIX];
    for d in 195..=202 {
        let mine: Vec<&Case> = cases
            .iter()
            .filter(|c| (c.year / 10.0) as i32 == d)
            .collect();
        for (i, [low, high]) in out.iter_mut().enumerate() {
            let m = mine.iter().map(|c| c.result[i]).sum::<f64>() / mine.len().max(1) as f64;
            (*low, *high) = (low.min(m), high.max(m));
        }
    }
    out
}

/// The case after `c` with the result `now`: the largest camp governs alone, nothing changes in the economy and abroad. `count` is the
/// number of elections in the own mean of `c`.
pub(super) fn after(c: &Case, now: Shares, count: usize) -> Case {
    let mut next = c.clone();
    for (m, h) in next.mean.iter_mut().zip(HALVES) {
        let keep = 0.5f64.powf(1.0 / h);
        let all = (1.0 - keep.powi(count as i32)) / (1.0 - keep);
        for (m, p) in m.iter_mut().zip(&now) {
            *m = (*m * all * keep + p) / (all * keep + 1.0);
        }
    }
    for (n, p) in next.stood.iter_mut().zip(&now) {
        *n = if *p > 0.0 { *n + 1 } else { 0 };
    }
    let first = (0..SIX).fold(0, |b, i| if now[i] > now[b] { i } else { b });
    next.last = now;
    next.head = std::array::from_fn(|i| f64::from(u8::from(i == first)));
    next.partner = [0.0; N];
    next.economy = [0.0; 3];
    next.issues = [0.0; 3];
    next.tide[0] = next.tide[1];
    next.term = 1.0;
    next
}

/// Mean shares over all countries after `elections` elections in a row from the last one of each country, `draws` runs of each.
/// Simulated errors do not feed the deviation, as in the game.
pub fn long(m: &Fourth, cases: &[Case], elections: usize, draws: usize) -> Shares {
    let model = |c: &Case| predict(&m.form, &m.extra, &m.effects, m.volatility, c);
    long_by(&model, &m.rule, m.volatility, cases, elections, draws)
}

/// [`long`] with any forecast.
pub fn long_by(
    model: &dyn Fn(&Case) -> Shares,
    rule: &Rule,
    usual: f64,
    cases: &[Case],
    elections: usize,
    draws: usize,
) -> Shares {
    let p: Vec<Shares> = cases.iter().map(model).collect();
    let mut sum = [0.0; N];
    let mut runs = 0.0;
    let mut rng = 2030;
    let mut first = 0;
    for k in 0..cases.len() {
        if cases[first].country != cases[k].country {
            first = k;
        }
        if k + 1 < cases.len() && cases[k + 1].country == cases[k].country {
            continue;
        }
        let last = &cases[k];
        let mut past = (0.0, 0.0);
        for (p, c) in p[first..=k].iter().zip(&cases[first..=k]) {
            let g = rule.growth(c.year, c.since);
            entry::gather(&rule.spread, g, &mut past, entry::errors(p, c));
        }
        let growth = rule.growth(last.year, last.since);
        let deviation = entry::deviation(&rule.spread, growth, past);
        for _ in 0..draws {
            // The own mean of the last case holds the elections before it.
            let mut count = k - first + 2;
            let mut c = after(last, last.result, count);
            for _ in 0..elections {
                let p = model(&c);
                let x = entry::chances(rule, usual, &c);
                let now = entry::draw(&p, &x, rule, deviation, &mut rng);
                count += 1;
                c = after(&c, std::array::from_fn(|i| now[i]), count);
            }
            (0..N).for_each(|i| sum[i] += c.last[i]);
            runs += 1.0;
        }
    }
    sum.map(|s| s / runs)
}
