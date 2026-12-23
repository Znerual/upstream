//! The business cycle: euro-area growth and confidence, confidence at home, the demand components and GDP, one step a quarter
//! (`docs/modules/economy.md`, section 3).
//!
//! All values are deviations from the means of the record, growth in percent a quarter (100 x log difference), survey balances
//! in tens of points, interest and unemployment in points. In the order of [`EQUATIONS`]:
//!
//! `x_t = sum_j b_j z_(j, t - lag_j) + e_t`,
//! `gdp_t = sum_k w_k component_(k, t) + e_(gdp, t)`, `gap_t = gap_(t-1) + gdp_t`.
//!
//! The shocks `e` of a quarter are the residuals of one drawn quarter of the record, all equations together, so that their
//! correlation is kept. A crisis replays the residuals of the crisis quarters of the record in their order.

use crate::rng;

/// Variables of the cycle.
pub const AREA_GDP: usize = 0;
pub const AREA_CONFIDENCE: usize = 1;
pub const EXPORTS: usize = 2;
pub const INDUSTRY: usize = 3;
pub const CONSUMERS: usize = 4;
pub const CONSUMPTION: usize = 5;
pub const INVESTMENT: usize = 6;
pub const GOVERNMENT: usize = 7;
pub const GDP: usize = 8;
pub const GAP: usize = 9;
pub const INTEREST: usize = 10;
pub const UNEMPLOYMENT: usize = 11;
pub const VARIABLES: usize = 12;

pub const NAMES: [&str; VARIABLES] = [
    "area_gdp",
    "area_confidence",
    "exports",
    "industry_confidence",
    "consumer_confidence",
    "consumption",
    "investment",
    "government",
    "gdp",
    "gap",
    "interest",
    "unemployment",
];

/// Values of all variables in a quarter.
pub type Quarter = [f64; VARIABLES];
/// Shocks of the eight equations before GDP and of GDP itself.
pub const SHOCKS: usize = 9;
pub type Shock = [f64; SHOCKS];

/// Regressor: variable and lag (0 only for variables computed earlier in the quarter).
pub type Term = (usize, usize);

/// The equations in the order of a step: dependent variable and regressors. The last two follow the cycle and have no
/// influence on it.
pub const EQUATIONS: [(usize, &[Term]); 10] = [
    (AREA_GDP, &[(AREA_GDP, 1), (AREA_CONFIDENCE, 1)]),
    (AREA_CONFIDENCE, &[(AREA_CONFIDENCE, 1), (AREA_GDP, 0)]),
    (EXPORTS, &[(AREA_GDP, 0), (EXPORTS, 1)]),
    (INDUSTRY, &[(INDUSTRY, 1), (AREA_GDP, 0), (GDP, 1)]),
    (CONSUMERS, &[(CONSUMERS, 1), (GDP, 1)]),
    (CONSUMPTION, &[(CONSUMPTION, 1), (CONSUMERS, 1), (GAP, 1)]),
    (
        INVESTMENT,
        &[(INVESTMENT, 1), (INDUSTRY, 1), (GDP, 1), (GAP, 1)],
    ),
    (GOVERNMENT, &[(GOVERNMENT, 1)]),
    (INTEREST, &[(INTEREST, 1), (AREA_CONFIDENCE, 0)]),
    (UNEMPLOYMENT, &[(UNEMPLOYMENT, 1), (GDP, 0)]),
];

/// Index of a quarter: `year * 4 + quarter - 1`.
pub fn quarter_index(text: &str) -> Option<i32> {
    let (y, q) = text.split_once('Q')?;
    let q: i32 = q.parse().ok().filter(|q| (1..=4).contains(q))?;
    Some(y.parse::<i32>().ok()? * 4 + q - 1)
}

pub fn quarter_name(index: i32) -> String {
    format!("{}Q{}", index.div_euclid(4), index.rem_euclid(4) + 1)
}

/// A coefficient of an equation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coefficient {
    pub variable: usize,
    pub lag: usize,
    pub value: f64,
}

/// The process with its shocks.
#[derive(Clone, Debug, PartialEq)]
pub struct Cycle {
    /// By equation, in the order of [`EQUATIONS`].
    pub equations: Vec<(usize, Vec<Coefficient>)>,
    /// GDP growth per percent of growth of consumption, investment, government and exports.
    pub weights: [f64; 4],
    /// Residuals of the normal quarters, their mean adjusted (see [`Cycle::prepare`]).
    pub pool: Vec<Shock>,
    /// Residuals of the crisis quarters in their order; empty: no crises.
    pub crisis: Vec<Shock>,
    /// Chance of a crisis in a quarter without one.
    pub crisis_chance: f64,
    /// Quarters of the record behind `pool` and `crisis`.
    pub quarters: (Vec<i32>, Vec<i32>),
}

/// The process of a game step between two quarters.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CycleState {
    pub now: Quarter,
    /// Crisis quarters still to come.
    pub crisis_left: u32,
}

impl Default for CycleState {
    fn default() -> Self {
        Self {
            now: [0.0; VARIABLES],
            crisis_left: 0,
        }
    }
}

impl Cycle {
    /// Builds the process from residuals by quarter. `crisis` names the quarters of the crisis; with a chance above zero they
    /// leave the pool of the normal quarters and come back as an event. The mean of the pool is set so that the expected
    /// shock of a quarter, crises included, is zero: a crisis then changes the distribution, not the trend.
    pub fn prepare(
        equations: Vec<(usize, Vec<Coefficient>)>,
        weights: [f64; 4],
        residuals: &[(i32, Shock)],
        crisis: &[i32],
        crisis_chance: f64,
    ) -> Result<Self, String> {
        let on = crisis_chance > 0.0 && !crisis.is_empty();
        let mut event = Vec::new();
        if on {
            for q in crisis {
                let row = residuals.iter().find(|(i, _)| i == q);
                event.push(
                    row.ok_or(format!("no residuals for {}", quarter_name(*q)))?
                        .1,
                );
            }
        }
        let (quarters, mut pool): (Vec<i32>, Vec<Shock>) = residuals
            .iter()
            .filter(|(q, _)| !(on && crisis.contains(q)))
            .copied()
            .unzip();
        if pool.is_empty() {
            return Err("no residuals of the business cycle".into());
        }
        // Of the quarters in which a draw happens a share p starts a crisis, whose shocks add up to S over its quarters; the
        // others have the mean shock of the pool: (1 - p) mean + p S = 0.
        for k in 0..SHOCKS {
            let mean = pool.iter().map(|r| r[k]).sum::<f64>() / pool.len() as f64;
            let event_sum: f64 = event.iter().map(|r| r[k]).sum();
            let target = if on {
                -crisis_chance * event_sum / (1.0 - crisis_chance)
            } else {
                0.0
            };
            pool.iter_mut().for_each(|r| r[k] += target - mean);
        }
        Ok(Self {
            equations,
            weights,
            pool,
            crisis: event,
            crisis_chance: if on { crisis_chance } else { 0.0 },
            quarters: (quarters, if on { crisis.to_vec() } else { Vec::new() }),
        })
    }

    /// Values of the next quarter after `last` with the shocks `e` (without shocks to interest and unemployment).
    pub fn advance(&self, last: &Quarter, e: &Shock) -> Quarter {
        self.advance_given(last, e, None)
    }

    /// As [`Cycle::advance`]; `area` fixes growth and confidence of the euro area (the shadow run on the record).
    pub fn advance_given(&self, last: &Quarter, e: &Shock, area: Option<(f64, f64)>) -> Quarter {
        let mut now = [0.0; VARIABLES];
        for (k, (y, terms)) in self.equations.iter().enumerate() {
            if *y == INTEREST {
                // GDP closes after the demand components.
                self.close(last, &mut now, e[SHOCKS - 1]);
            }
            now[*y] = terms
                .iter()
                .map(|t| {
                    t.value
                        * if t.lag == 0 {
                            now[t.variable]
                        } else {
                            last[t.variable]
                        }
                })
                .sum::<f64>()
                + e.get(k).filter(|_| k < SHOCKS - 1).copied().unwrap_or(0.0);
            if let Some((growth, confidence)) = area {
                match *y {
                    AREA_GDP => now[AREA_GDP] = growth,
                    AREA_CONFIDENCE => now[AREA_CONFIDENCE] = confidence,
                    _ => {}
                }
            }
        }
        now
    }

    fn close(&self, last: &Quarter, now: &mut Quarter, e: f64) {
        let w = &self.weights;
        now[GDP] = w[0] * now[CONSUMPTION]
            + w[1] * now[INVESTMENT]
            + w[2] * now[GOVERNMENT]
            + w[3] * now[EXPORTS]
            + e;
        now[GAP] = last[GAP] + now[GDP];
    }

    /// One quarter with drawn shocks and `extra` on top of them. Gives the quarter of the record whose shocks were drawn.
    pub fn step(&self, state: &mut CycleState, seed: &mut u64, extra: &Shock) -> Option<i32> {
        let (normal, crisis) = &self.quarters;
        let (mut shock, quarter) = if state.crisis_left > 0 {
            let k = self.crisis.len().saturating_sub(state.crisis_left as usize);
            state.crisis_left -= 1;
            (
                self.crisis.get(k).copied().unwrap_or([0.0; SHOCKS]),
                crisis.get(k),
            )
        } else {
            // Both draws happen in every quarter, so that the switch of the crises changes no other draw.
            let start = rng::next_f64(seed) < self.crisis_chance;
            let row = (rng::next_f64(seed) * self.pool.len() as f64) as usize;
            if start {
                state.crisis_left = self.crisis.len() as u32 - 1;
                (self.crisis[0], crisis.first())
            } else {
                let row = row.min(self.pool.len() - 1);
                (self.pool[row], normal.get(row))
            }
        };
        shock.iter_mut().zip(extra).for_each(|(s, x)| *s += x);
        state.now = self.advance(&state.now, &shock);
        quarter.copied()
    }

    /// Sets the correction towards the trend: consumption and investment close this share of the output gap in a quarter.
    pub fn set_gap_correction(&mut self, share: f64) {
        for (y, terms) in &mut self.equations {
            if *y == CONSUMPTION || *y == INVESTMENT {
                for t in terms.iter_mut().filter(|t| t.variable == GAP) {
                    t.value = -share;
                }
            }
        }
    }
}
