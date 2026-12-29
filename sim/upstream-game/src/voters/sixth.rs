//! Sixth round of the voter model (`docs/modules/politics-voters.md`, section 24): a chance that keeps the mean on the scale of shares,
//! entries and exits by family, and the pull to the level of the family of [`super::fifth`]. The game does not call this module;
//! `examples/voters_entry.rs` does.

use super::entry::{self, Families, Free, Rule};
use super::fifth::{Back, Fifth};
use super::fit::minimum;
use super::fourth::after;
use super::model::Shares;
use super::panel::{Case, Form, SIX, Spread};
use super::rules::Prior;

const FREE: Prior = [0.0, 100.0];
const SLOPE: Prior = [0.0, 1.0];
/// Prior deviations of the constants of a family: logit, and logarithm of the size.
const FAMILY: [f64; 2] = [1.0, 0.5];
/// Which slopes are free, as the fourth round chose.
const SLOPES: Free = Free {
    enter_volatility: false,
    exit_volatility: true,
    decade: true,
    young: true,
};
/// Horizons of K8, years.
pub const HORIZONS: [f64; 3] = [25.0, 50.0, 75.0];

/// One of the twelve candidates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub on_shares: bool,
    pub by_family: bool,
    pub back: f64,
}

pub fn candidates() -> Vec<Candidate> {
    let mut out = Vec::new();
    for on_shares in [false, true] {
        for by_family in [false, true] {
            for back in [0.0, 0.05, 0.10] {
                out.push(Candidate {
                    on_shares,
                    by_family,
                    back,
                });
            }
        }
    }
    out
}

/// A fitted candidate.
#[derive(Clone, Debug, PartialEq)]
pub struct Sixth {
    pub causes: Fifth,
    pub rule: Rule,
}

/// Constants, slopes and families of one part of the rule.
fn part(
    f: &dyn Fn(&[f64]) -> Vec<f64>,
    slopes: &[Prior],
    family: f64,
    by_family: bool,
) -> (Vec<f64>, [f64; SIX]) {
    let mut prior = slopes.to_vec();
    prior.extend([[0.0, if by_family { family } else { 0.0 }]; SIX]);
    let a = minimum(f, &prior);
    let n = slopes.len();
    (a[..n].to_vec(), std::array::from_fn(|i| a[n + i]))
}

/// Entries, sizes and exits, as [`entry::fit`], with the constants of the families when `by_family`.
fn fit_rule(start: &Rule, by_family: bool, usual: f64, cases: &[&Case]) -> Rule {
    let rows: Vec<_> = cases
        .iter()
        .flat_map(|c| {
            let v = entry::volatility(c.past, usual);
            let camps = entry::camps(c).into_iter().take(SIX).enumerate();
            camps.map(move |(i, k)| (i, k, v, c.result[i]))
        })
        .collect();
    let events = |a: &[f64], stands: bool| -> Vec<f64> {
        rows.iter()
            .filter(|x| (x.1.last > 0.0) == stands)
            .map(|(i, c, v, result)| {
                let mut t = *start;
                let own = [a[0] + a[4 + i], a[1], a[2], a[3]];
                (t.enter, t.exit) = (own, own);
                if stands {
                    entry::root(t.exits(c, *v), *result <= 0.0)
                } else {
                    entry::root(t.enters(c, *v), *result > 0.0)
                }
            })
            .collect()
    };
    let slope = |on: bool| if on { SLOPE } else { [0.0; 2] };
    let prior = |on| [FREE, SLOPE, SLOPE, slope(on)];
    let [logit, log] = FAMILY;
    let (enter, by_enter) = part(
        &|a: &[f64]| events(a, false),
        &prior(SLOPES.enter_volatility),
        logit,
        by_family,
    );
    let (exit, by_exit) = part(
        &|a: &[f64]| events(a, true),
        &prior(SLOPES.exit_volatility),
        logit,
        by_family,
    );
    let sizes = |a: &[f64]| -> Vec<f64> {
        rows.iter()
            .filter(|x| x.1.last <= 0.0 && x.3 > 0.0)
            .map(|(i, c, _, result)| {
                let mut t = *start;
                t.size = [a[0] + a[3 + i], a[1], a[2]];
                result.ln() - t.size(c)
            })
            .collect()
    };
    let (size, by_size) = part(&sizes, &[FREE, SLOPE, SLOPE], log, by_family);
    let e = sizes(&[&size[..], &by_size[..]].concat());
    Rule {
        enter: std::array::from_fn(|k| enter[k]),
        exit: std::array::from_fn(|k| exit[k]),
        size: std::array::from_fn(|k| size[k]),
        families: Families {
            enter: by_enter,
            size: by_size,
            exit: by_exit,
        },
        size_deviation: (e.iter().map(|e| e * e).sum::<f64>() / (e.len() as f64 - 3.0).max(1.0))
            .sqrt(),
        ..*start
    }
}

fn grown(r: Rule, spread: Spread, g: [f64; 3]) -> Rule {
    Rule {
        decade: g[1],
        young: g[2],
        spread: Spread {
            deviation: g[0],
            ..spread
        },
        ..r
    }
}

/// The level of the families for a case, without the elections of the named country.
pub type LevelOf<'a> = &'a dyn Fn(&Case, &str) -> [f64; SIX];

/// The candidate fitted on all cases, and for every case the forecast and the rule fitted on the other countries.
pub fn fit(
    q: Candidate,
    form: &Form,
    spread: Spread,
    cases: &[Case],
) -> (Sixth, Vec<Shares>, Vec<Rule>, Vec<f64>) {
    fit_with(q, form, spread, cases, None)
}

/// [`fit`] with a level that differs between the cases; then the field `level` of the causes is zero.
pub fn fit_with(
    q: Candidate,
    form: &Form,
    spread: Spread,
    cases: &[Case],
    level: Option<LevelOf>,
) -> (Sixth, Vec<Shares>, Vec<Rule>, Vec<f64>) {
    let causes = |cases: &[&Case], leave: &str| match level {
        None => Fifth::fit(form, Back::Fixed(q.back), cases),
        Some(of) => {
            let levels: Vec<_> = cases.iter().map(|c| of(c, leave)).collect();
            Fifth::fit_at(form, Back::Fixed(q.back), cases, &levels)
        }
    };
    let start = Rule {
        centred: true,
        on_shares: q.on_shares,
        ..Rule::default()
    };
    let mut countries: Vec<&str> = cases.iter().map(|c| c.country.as_str()).collect();
    countries.dedup();
    let (mut p, mut rules, mut usual) = (Vec::new(), Vec::new(), Vec::new());
    for country in &countries {
        let others: Vec<&Case> = cases.iter().filter(|c| c.country != *country).collect();
        let m = causes(&others, country);
        let r = fit_rule(&start, q.by_family, m.volatility, &others);
        for c in cases.iter().filter(|c| c.country == *country) {
            p.push(match level {
                None => m.predict(form, c),
                Some(of) => m.predict_at(form, c, &of(c, country)),
            });
            rules.push(r);
            usual.push(m.volatility);
        }
    }
    let mut first = 0;
    for country in &countries {
        let g = entry::fit_growth(SLOPES, &p, cases, country);
        let n = cases.iter().filter(|c| c.country == *country).count();
        for r in &mut rules[first..first + n] {
            *r = grown(*r, spread, g);
        }
        first += n;
    }
    let all: Vec<&Case> = cases.iter().collect();
    let causes = causes(&all, "");
    let rule = fit_rule(&start, q.by_family, causes.volatility, &all);
    let rule = grown(rule, spread, entry::fit_growth(SLOPES, &p, cases, ""));
    (Sixth { causes, rule }, p, rules, usual)
}

/// Mean CRPS of every election over the six camps, points.
pub fn crps(p: &[Shares], rules: &[Rule], usual: &[f64], cases: &[Case], draws: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(cases.len());
    let mut first = 0;
    for k in 0..cases.len() {
        if cases[first].country != cases[k].country {
            first = k;
        }
        if k + 1 < cases.len() && cases[k + 1].country == cases[k].country {
            continue;
        }
        let d = entry::deviations(&rules[first], &p[first..=k], &cases[first..=k]);
        for j in first..=k {
            let c = &cases[j];
            let x = entry::chances(&rules[j], usual[j], c);
            let all = entry::draws(&p[j], &x, &rules[j], d[j - first], draws, 6000 + j as u64);
            let score = |i: usize| score(&all[i], c.result[i]);
            out.push(100.0 * (0..SIX).map(score).sum::<f64>() / SIX as f64);
        }
    }
    out
}

/// CRPS of sorted draws against a value.
fn score(sorted: &[f64], value: f64) -> f64 {
    let n = sorted.len() as f64;
    let error = sorted.iter().map(|x| (x - value).abs()).sum::<f64>() / n;
    // Half of the mean distance between two different draws.
    let weigh = |(k, x): (usize, &f64)| (2.0 * k as f64 - n + 1.0) * x;
    let spread = sorted.iter().enumerate().map(weigh).sum::<f64>() / (n * (n - 1.0));
    error - spread
}

/// Runs of K8 from the last result of every country: country, draw, horizon, camp, share at the start and at the end.
pub fn change(
    m: &Sixth,
    form: &Form,
    cases: &[Case],
    draws: usize,
) -> Vec<(String, usize, f64, usize, f64, f64)> {
    change_by(m, &|c, _| m.causes.predict(form, c), cases, draws)
}

/// [`change`] with any forecast; its second argument says whether the election comes after the record.
pub fn change_by(
    m: &Sixth,
    model: &dyn Fn(&Case, bool) -> Shares,
    cases: &[Case],
    draws: usize,
) -> Vec<(String, usize, f64, usize, f64, f64)> {
    let mut out = Vec::new();
    let mut rng = 2060;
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
        for c in &cases[first..=k] {
            let e = entry::errors(&model(c, false), c);
            entry::gather(&m.rule.spread, m.rule.growth(c.year, c.since), &mut past, e);
        }
        let growth = m.rule.growth(last.year, last.since);
        let deviation = entry::deviation(&m.rule.spread, growth, past);
        // The first case of a country is its third election.
        let interval = (last.year - last.since) / (k - first + 2) as f64;
        let ends = HORIZONS.map(|h| (h / interval).round() as usize);
        for draw in 0..draws {
            let mut count = k - first + 2;
            let mut c = after(last, last.result, count);
            for step in 1..=ends[2] {
                c.term = (interval / 4.0).min(1.0);
                let p = model(&c, true);
                let x = entry::chances(&m.rule, m.causes.volatility, &c);
                let now = entry::draw(&p, &x, &m.rule, deviation, &mut rng);
                count += 1;
                c = after(&c, std::array::from_fn(|i| now[i]), count);
                for (h, _) in HORIZONS.iter().zip(ends).filter(|(_, e)| *e == step) {
                    for i in 0..SIX {
                        let country = last.country.clone();
                        out.push((country, draw, *h, i, last.result[i], c.last[i]));
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voters::entry::{Chances, draw};

    /// The chance on the scale of shares keeps every mean, through exits as well, and has the deviation asked for.
    #[test]
    fn the_chance_on_shares_keeps_the_means() {
        let p = [0.35, 0.25, 0.15, 0.03, 0.12, 0.08, 0.02];
        let r = Rule {
            on_shares: true,
            spread: Spread {
                deviation: 0.15,
                weight: 1.0,
                half: 1.0,
                freedom: f64::INFINITY,
            },
            ..Rule::default()
        };
        let mean = |exit: f64| {
            let mut x = Chances {
                enter: vec![0.0; 7],
                size: vec![0.0; 7],
                exit: vec![0.0; 7],
            };
            x.exit[3] = exit;
            let (mut rng, mut sum, mut square) = (4, [0.0; 7], 0.0);
            for _ in 0..40_000 {
                let d = draw(&p, &x, &r, 0.15, &mut rng);
                (0..7).for_each(|i| sum[i] += d[i] / 40_000.0);
                square += (d[0] - p[0]).powi(2) / 40_000.0;
            }
            (sum, square.sqrt())
        };
        let (without, deviation) = mean(0.0);
        for (m, p) in without.iter().zip(p) {
            assert!((m - p).abs() < 0.002, "{m} {p}");
        }
        assert!((deviation - 0.15 * (0.35f64 * 0.65).sqrt()).abs() < 0.002);
        let (with, _) = mean(0.3);
        for (m, p) in with.iter().zip(p) {
            assert!((m - p).abs() < 0.002, "{m} {p}");
        }
    }

    #[test]
    fn the_score_of_a_certain_forecast_is_its_error() {
        assert!((score(&[0.2, 0.2, 0.2], 0.3) - 0.1).abs() < 1e-12);
        assert!(score(&[0.1, 0.2, 0.3], 0.2) < score(&[0.2, 0.3, 0.4], 0.2));
    }
}
