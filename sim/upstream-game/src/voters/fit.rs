//! Estimation of the voter model on the record, and the prediction of recorded elections (protocol in
//! `docs/modules/politics-voters.md`, section 7). The game does not call this module; `examples/voters_check.rs` does.

use super::model::{self, Inputs, JUDGED, N, Params, Shares};
use super::rules::{Election, Prior, Voters};
use crate::economy2::estimate::least_squares;

/// A recorded election with the inputs of the model.
#[derive(Clone, Debug)]
pub struct Case {
    pub area: usize,
    pub date: (i32, u32),
    pub last: Shares,
    pub result: Shares,
    pub inputs: Inputs,
    /// Change of the families abroad in points (share), for the naive rule.
    pub abroad: Shares,
    pub turnout: Option<(f64, f64)>,
}

/// The first National Council election of the fit: before it the third camp was not admitted.
const FIRST: i32 = 1953;

/// The cases of the nation (`area == 0`) from [`FIRST`] on, or of the states from the second recorded election on.
pub fn cases(v: &Voters, states: bool) -> Vec<Case> {
    let mut out = Vec::new();
    for area in 0..v.areas.len() {
        if (area != 0) != states {
            continue;
        }
        let all: Vec<&Election> = v.elections.iter().filter(|e| e.area == area).collect();
        for k in (1..all.len()).filter(|k| states || all[*k].date.0 >= FIRST) {
            out.push(case(v, &all[..k], all[k].date, Some(all[k])));
        }
    }
    out.sort_by_key(|c| (c.date, c.area));
    out
}

/// An election at `date` after the elections `past` of its area.
pub fn case(v: &Voters, past: &[&Election], date: (i32, u32), result: Option<&Election>) -> Case {
    let last = past[past.len() - 1];
    let area = last.area;
    let (a, b) = (v.tide_at(last.date), v.tide_at(date));
    Case {
        area,
        date,
        last: last.shares,
        result: result.map_or(last.shares, |e| e.shares),
        inputs: Inputs {
            own: v.government(area, date),
            federal: v.government(0, date),
            economy: v.economy_at(date),
            partner_weight: v.rules.partner_weight.get(),
            asylum: v.asylum_change(last.date, date),
            tide: std::array::from_fn(|i| {
                if a[i] > 0.0 {
                    model::ln(b[i]) - model::ln(a[i])
                } else {
                    0.0
                }
            }),
            nation: if area == 0 {
                [0.0; N]
            } else {
                nation_change(v, last.date, date)
            },
            distance: distance(past),
        },
        abroad: std::array::from_fn(|i| b[i] - a[i]),
        turnout: result.and_then(|e| Some((last.turnout?, e.turnout?))),
    }
}

/// Logarithm of the mean of the last four elections less that of the last one.
pub fn distance(past: &[&Election]) -> Shares {
    let recent = &past[past.len().saturating_sub(4)..];
    std::array::from_fn(|i| {
        let mean = recent.iter().map(|e| e.shares[i]).sum::<f64>() / recent.len() as f64;
        model::ln(mean) - model::ln(past[past.len() - 1].shares[i])
    })
}

/// Change of the logarithm of the national shares between the last National Council elections before two dates.
fn nation_change(v: &Voters, from: (i32, u32), to: (i32, u32)) -> Shares {
    let at = |date| {
        v.elections
            .iter()
            .rfind(|e| e.area == 0 && e.date < date)
            .map(|e| e.shares)
    };
    match (at(from), at(to)) {
        (Some(a), Some(b)) => std::array::from_fn(|i| model::ln(b[i]) - model::ln(a[i])),
        _ => [0.0; N],
    }
}

pub fn predict(p: &Params, c: &Case) -> Shares {
    model::apply(&c.last, &model::effects(p, &c.inputs, 1.0))
}

/// Minimum of the squared residuals of `f` plus the distance from the prior, by Gauss-Newton with numeric derivatives.
pub fn minimum(f: &dyn Fn(&[f64]) -> Vec<f64>, prior: &[Prior]) -> Vec<f64> {
    let free: Vec<usize> = (0..prior.len()).filter(|k| prior[*k][1] > 0.0).collect();
    let mut at: Vec<f64> = prior.iter().map(|p| p[0]).collect();
    for _ in 0..60 {
        let base = f(&at);
        let step = 1e-5;
        let columns: Vec<Vec<f64>> = free
            .iter()
            .map(|k| {
                let mut moved = at.clone();
                moved[*k] += step;
                f(&moved)
                    .iter()
                    .zip(&base)
                    .map(|(a, b)| (a - b) / step)
                    .collect()
            })
            .collect();
        let mut x: Vec<Vec<f64>> = (0..base.len())
            .map(|r| columns.iter().map(|c| c[r]).collect())
            .collect();
        let mut y: Vec<f64> = base.iter().map(|b| -b).collect();
        for (j, k) in free.iter().enumerate() {
            let mut row = vec![0.0; free.len()];
            row[j] = 1.0 / prior[*k][1];
            x.push(row);
            y.push((prior[*k][0] - at[*k]) / prior[*k][1]);
        }
        let Some(d) = least_squares(&x, &y) else {
            break;
        };
        // Half the step until the sum falls.
        let cost = |at: &[f64]| {
            let far = |k: &usize| ((at[*k] - prior[*k][0]) / prior[*k][1]).powi(2);
            f(at).iter().map(|r| r * r).sum::<f64>() + free.iter().map(far).sum::<f64>()
        };
        let before = cost(&at);
        let mut size = 1.0;
        let next = loop {
            let mut next = at.clone();
            for (k, d) in free.iter().zip(&d) {
                next[*k] += size * d;
            }
            if cost(&next) <= before || size < 1e-6 {
                break next;
            }
            size *= 0.5;
        };
        let done = before - cost(&next) < 1e-10 * before;
        at = next;
        if done {
            break;
        }
    }
    at
}

/// Estimated effects on `cases`; `error` is the deviation of the errors in points.
pub fn fit(cases: &[Case], prior: &Params<Prior>, error: f64) -> Params {
    let f = |a: &[f64]| {
        let p = Params::from_array(std::array::from_fn(|k| a[k]));
        cases
            .iter()
            .flat_map(|c| {
                let now = predict(&p, c);
                (0..N).map(move |i| 100.0 * (now[i] - c.result[i]) / error)
            })
            .collect()
    };
    let a = minimum(&f, &prior.to_array());
    Params::from_array(std::array::from_fn(|k| a[k]))
}

/// `sigma` of the chance from the errors with each election left out, over the judged camps that stood before.
pub fn sigma(cases: &[Case], prior: &Params<Prior>, error: f64) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for k in 0..cases.len() {
        let mut others = cases.to_vec();
        let c = others.remove(k);
        let now = predict(&fit(&others, prior, error), &c);
        for i in (0..JUDGED).filter(|i| c.last[*i] > 0.0) {
            let p = now[i].clamp(0.01, 0.99);
            sum += (now[i] - c.result[i]).powi(2) / (p * (1.0 - p));
            n += 1.0;
        }
    }
    (sum / n).sqrt()
}

/// Mean absolute error of the judged camps, points.
pub fn error(p: &Shares, result: &Shares) -> f64 {
    100.0 * (0..JUDGED).map(|i| (p[i] - result[i]).abs()).sum::<f64>() / JUDGED as f64
}

/// The naive rule of the family abroad: the last result plus its change in points, scaled to one.
pub fn naive_abroad(c: &Case) -> Shares {
    let mut p: Shares = std::array::from_fn(|i| {
        if c.last[i] > 0.0 {
            (c.last[i] + c.abroad[i]).max(0.0)
        } else {
            0.0
        }
    });
    let all: f64 = p.iter().sum();
    p.iter_mut().for_each(|v| *v /= all);
    p
}

pub fn logit(p: f64) -> f64 {
    (p / (1.0 - p)).ln()
}

/// Half of the mean change of the logit of the turnout, and the deviation of the changes.
pub fn turnout(cases: &[Case]) -> (f64, f64) {
    let d: Vec<f64> = cases
        .iter()
        .filter_map(|c| c.turnout.map(|(a, b)| logit(b) - logit(a)))
        .collect();
    let n = d.len() as f64;
    let mean = d.iter().sum::<f64>() / n;
    let deviation = (d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    (0.5 * mean, deviation)
}
