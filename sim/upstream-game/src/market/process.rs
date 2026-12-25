//! The index of the listed shares: a value that follows the profits, times a valuation that returns slowly to its mean
//! (`docs/modules/market.md`, section 2). In log points (100 x natural logarithm), one step a quarter:
//!
//! `return_t = profit_t + m_t - m_(t-1)`,
//! `m_t = phi m_(t-1) + g e_(growth, t) + c e_(confidence, t) + s_t u_q`.
//!
//! `e` are the surprises of the euro area, that is the shocks that the business cycle drew in the quarter; `u_q` is the part of
//! the record's return that they do not explain, in the same quarter `q` of the record that the cycle drew, so that shares and
//! economy keep their connection. `s_t` is the size of the regime (calm or stress, mean square 1; 1 in a crisis, whose quarters
//! hold their own size). The decomposition of a price into profits and a discount follows Campbell and Shiller (1988), the two
//! regimes Hamilton and Lin (1996); the reaction to surprises alone is the choice of this project after its held-out test.

use std::collections::BTreeMap;

use super::rules::{CountryRules, RecordRow, Rules};
use crate::economy2::cycle::{AREA_CONFIDENCE, AREA_GDP, Cycle, CycleState, SHOCKS, Shock};
use crate::rng;

/// What a quarter of the record adds, log points: to the index, and to the financial shares over the others.
type Rest = (f64, f64);

/// Fixed numbers of the process.
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub on_growth: f64,
    pub on_confidence: f64,
    pub profit_on_growth: [f64; 2],
    pub persistence: f64,
    /// Factor on the unexplained part in calm times and in stress.
    pub size: [f64; 2],
    pub start: f64,
    pub end: f64,
    pub weight_financials: f64,
    pub extra_beta: f64,
    pub relative_persistence: f64,
    pub rest: BTreeMap<i32, Rest>,
}

/// What persists of the index between quarters.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Level {
    pub valuation: f64,
    /// Financial shares over the others against the start.
    pub relative: f64,
    pub stress: bool,
}

/// What a quarter brings.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct News {
    /// Growth of the profits.
    pub profit: f64,
    /// Surprises of growth and confidence of the euro area.
    pub surprise: (f64, f64),
    /// Quarter of the record that the cycle drew.
    pub quarter: Option<i32>,
    pub crisis: bool,
}

/// The change of the index and its parts, log points.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Move {
    pub total: f64,
    pub profits: f64,
    /// Return of the valuation to its mean.
    pub reversion: f64,
    pub surprises: f64,
    pub unexplained: f64,
    /// Change of the financial shares over the others.
    pub relative: f64,
}

/// Weighted mean of zero over the normal quarters and the crises, as [`Cycle::prepare`] does it for the shocks.
fn centre(rest: &mut BTreeMap<i32, Rest>, cycle: &Cycle) {
    let (normal, crisis) = &cycle.quarters;
    let p = cycle.crisis_chance;
    for part in 0..2 {
        let get = |r: &Rest| if part == 0 { r.0 } else { r.1 };
        let known: Vec<f64> = normal.iter().filter_map(|q| rest.get(q).map(get)).collect();
        if known.is_empty() {
            continue;
        }
        let mean = known.iter().sum::<f64>() / known.len() as f64;
        let event: f64 = crisis
            .iter()
            .filter_map(|q| rest.get(q).map(|r| get(r) - mean))
            .sum();
        let shift = if p > 0.0 { p * event / (1.0 - p) } else { 0.0 };
        for (q, r) in rest.iter_mut() {
            let x = if part == 0 { &mut r.0 } else { &mut r.1 };
            *x -= mean + if crisis.contains(q) { 0.0 } else { shift };
        }
    }
}

impl Process {
    /// `residuals` are those of the cycle by quarter; quarters without a record of shares add nothing beyond the surprises.
    pub fn new(
        rules: &Rules,
        country: &CountryRules,
        record: &[RecordRow],
        residuals: &[(i32, Shock)],
        cycle: &Cycle,
    ) -> Self {
        let p = &rules.process;
        let (start, end) = (p.stress_start.get(), p.stress_end.get());
        let (on_growth, on_confidence) = (
            p.return_on_growth_surprise.get(),
            p.return_on_confidence_surprise.get(),
        );
        let extra = rules.sectors.extra_beta.get();
        let mut rest: BTreeMap<i32, Rest> = record
            .iter()
            .filter_map(|r| {
                let e = &residuals.iter().find(|e| e.0 == r.quarter)?.1;
                let explained = on_growth * e[AREA_GDP] + on_confidence * e[AREA_CONFIDENCE];
                Some((
                    r.quarter,
                    (r.total - explained, r.relative - extra * r.total),
                ))
            })
            .collect();
        centre(&mut rest, cycle);
        // Mean square 1 over calm and stress.
        let ratio = p.stress_deviation.get() / p.calm_deviation.get();
        let share = start / (start + end);
        let calm = 1.0 / (1.0 - share + share * ratio * ratio).sqrt();
        Self {
            on_growth,
            on_confidence,
            profit_on_growth: p.profit_on_growth.get(),
            persistence: p.valuation_persistence.get(),
            size: [calm, calm * ratio],
            start,
            end,
            weight_financials: country.weight_financials.get(),
            extra_beta: extra,
            relative_persistence: rules.sectors.persistence.get(),
            rest,
        }
    }

    /// One quarter; draws one number.
    pub fn step(&self, s: &mut Level, news: &News, seed: &mut u64) -> Move {
        let u = rng::next_f64(seed);
        s.stress = news.crisis
            || if s.stress {
                u >= self.end
            } else {
                u < self.start
            };
        let size = if news.crisis {
            1.0
        } else {
            self.size[usize::from(s.stress)]
        };
        let (rest, own) = news
            .quarter
            .and_then(|q| self.rest.get(&q))
            .copied()
            .unwrap_or_default();
        let reversion = (self.persistence - 1.0) * s.valuation;
        let surprises = self.on_growth * news.surprise.0 + self.on_confidence * news.surprise.1;
        let unexplained = size * rest;
        let change = reversion + surprises + unexplained;
        s.valuation += change;
        let relative =
            (self.relative_persistence - 1.0) * s.relative + self.extra_beta * change + size * own;
        s.relative += relative;
        Move {
            total: news.profit + change,
            profits: news.profit,
            reversion,
            surprises,
            unexplained,
            relative,
        }
    }

    /// Change of the financial and of the other shares in a move: their weighted mean is the index.
    pub fn sectors(&self, m: &Move) -> [f64; 2] {
        let w = self.weight_financials;
        [m.total + (1.0 - w) * m.relative, m.total - w * m.relative]
    }

    /// Growth of the profits for deviations of the output from its trend, log points: now, one and two quarters before.
    pub fn profit(&self, deviation: [f64; 3]) -> f64 {
        let [a, b] = self.profit_on_growth;
        a * (deviation[0] - deviation[1]) + b * (deviation[1] - deviation[2])
    }
}

/// The surprises of the euro area in the quarter that led from `last` to `now`, and the quarter of the record whose shocks were
/// drawn with whether it belongs to a crisis. They are read back from the values, so that the cycle need not hand them over:
/// nothing else enters its two equations of the euro area.
pub fn drawn(
    cycle: &Cycle,
    last: &CycleState,
    now: &CycleState,
) -> ((f64, f64), Option<(i32, bool)>) {
    // The second equation takes the growth of the same quarter, with its shock.
    let mut e = [0.0; SHOCKS];
    e[0] = now.now[AREA_GDP] - cycle.advance(&last.now, &e)[AREA_GDP];
    e[1] = now.now[AREA_CONFIDENCE] - cycle.advance(&last.now, &e)[AREA_CONFIDENCE];
    let surprise = (e[0], e[1]);
    let (normal, crisis) = &cycle.quarters;
    // A crisis counts its quarters down.
    if last.crisis_left > 0 || now.crisis_left > 0 {
        let k = crisis.len().checked_sub(1 + now.crisis_left as usize);
        return (surprise, k.map(|k| (crisis[k], true)));
    }
    let rows = |q: &[i32], s: &[Shock], event: bool| {
        let distance = |s: &Shock| (s[0] - e[0]).abs().max((s[1] - e[1]).abs());
        let each = q.iter().zip(s).map(|(q, s)| (distance(s), *q, event));
        each.min_by(|a, b| a.0.total_cmp(&b.0))
    };
    let best = [
        rows(normal, &cycle.pool, false),
        rows(crisis, &cycle.crisis, true),
    ];
    let best = best.into_iter().flatten().find(|b| b.0 < 1e-6);
    (surprise, best.map(|b| (b.1, b.2)))
}
