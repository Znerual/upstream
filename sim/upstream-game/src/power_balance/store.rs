//! One energy store against the supply curve of the season (module documentation of
//! [`super`], "Storage").

use super::{PumpedStorage, Reservoirs, Supply};

/// Calls of the supply curve per search are bounded by this many steps.
const SEARCH_STEPS: usize = 60;

pub(crate) struct Store {
    turbine: f64,
    pump: f64,
    size: f64,
    pub(crate) start: f64,
    end: f64,
    eta_out: f64,
    eta_in: f64,
    /// MWh per hour.
    inflow: Vec<f64>,
    /// MW generated and taken in, MWh at the end of the hour.
    pub(crate) output: Vec<f64>,
    pub(crate) intake: Vec<f64>,
    pub(crate) level: Vec<f64>,
    pub(crate) spilled: f64,
}

/// Hours `[from, to)` with fixed levels at both ends and a first bracket of the value of the store.
struct Part {
    from: usize,
    to: usize,
    level_from: f64,
    level_to: f64,
    low: f64,
    high: f64,
}

impl Store {
    pub(crate) fn reservoirs(s: &Reservoirs, inflow: Vec<f64>) -> Self {
        Self::new(
            [s.power_mw, 0.0],
            [s.energy_mwh, s.start_mwh, s.end_mwh.unwrap_or(s.start_mwh)],
            [1.0, 1.0],
            inflow,
        )
    }

    pub(crate) fn pumped(s: &PumpedStorage, hours: usize) -> Self {
        let eta = if s.energy_mwh > 0.0 {
            [s.turbine_efficiency, s.pump_efficiency]
        } else {
            [1.0, 1.0]
        };
        Self::new(
            [s.turbine_mw, s.pump_mw],
            [s.energy_mwh, s.start_mwh, s.end_mwh.unwrap_or(s.start_mwh)],
            eta,
            vec![0.0; hours],
        )
    }

    fn new(power: [f64; 2], energy: [f64; 3], eta: [f64; 2], inflow: Vec<f64>) -> Self {
        let n = inflow.len();
        Self {
            turbine: power[0],
            pump: power[1],
            size: energy[0],
            start: energy[1],
            end: energy[2].clamp(0.0, energy[0]),
            eta_out: eta[0],
            eta_in: eta[1],
            inflow,
            output: vec![0.0; n],
            intake: vec![0.0; n],
            level: vec![0.0; n],
            spilled: 0.0,
        }
    }

    pub(crate) fn idle(&self) -> bool {
        self.size <= 0.0 || (self.turbine <= 0.0 && self.pump <= 0.0)
    }

    /// Net output, MW.
    pub(crate) fn net(&self, h: usize) -> f64 {
        self.output[h] - self.intake[h]
    }

    /// Generation and intake in hour `h` when the stored energy is worth `value`.
    #[inline]
    fn act(&self, g: &Supply, open: &[f64], h: usize, value: f64) -> (f64, f64) {
        let out = value / self.eta_out;
        // Water of the value of lost load is kept.
        let d = if self.turbine > 0.0 && out < g.lost_load {
            (open[h] - g.at(h, out)).clamp(0.0, self.turbine)
        } else {
            0.0
        };
        // Pumping never takes power that a consumer lacks.
        let c = if self.pump > 0.0 {
            (g.at(h, (value * self.eta_in).min(g.top)) - open[h]).clamp(0.0, self.pump)
        } else {
            0.0
        };
        (d, c)
    }

    /// Change of the level by the operation over `[from, to)`, without the inflow.
    fn change(&self, g: &Supply, open: &[f64], from: usize, to: usize, value: f64) -> f64 {
        let (mut d, mut c) = (0.0, 0.0);
        for h in from..to {
            let (a, b) = self.act(g, open, h, value);
            d += a;
            c += b;
        }
        self.eta_in * c - d / self.eta_out
    }

    /// Two values around the change `need` and the weight of the lower one. The change rises with
    /// the value; outside the reachable range both are the nearest end.
    fn search(&self, g: &Supply, open: &[f64], part: &Part, need: f64) -> (f64, f64, f64) {
        let f = |v: f64| self.change(g, open, part.from, part.to, v) - need;
        let tolerance = 1e-9 * self.size + 1e-7;
        let (mut lo, mut hi) = (part.low, part.high);
        // The bracket is a guess from the enclosing part; widen it on the side where it fails.
        let mut f_lo = f(lo);
        if f_lo >= 0.0 && lo > 0.0 {
            (hi, lo) = (lo, 0.0);
            f_lo = f(lo);
        }
        if f_lo >= 0.0 {
            return (lo, lo, 1.0);
        }
        let mut f_hi = f(hi);
        let most = g.lost_load / self.eta_in;
        if f_hi <= 0.0 && hi < most {
            (lo, f_lo) = (hi, f_hi);
            hi = most;
            f_hi = f(hi);
        }
        if f_hi <= 0.0 {
            return (hi, hi, 1.0);
        }
        // Between the dearest offer and lost load nothing changes: decide on which side it lies.
        let top = g.top / self.eta_in;
        if lo < top && top < hi {
            let f_top = f(top);
            if f_top >= 0.0 {
                (hi, f_hi) = (top, f_top);
            } else {
                (lo, f_lo) = (top, f_top);
            }
        }
        // Regula falsi with the Illinois rule; the change is piecewise linear in the value.
        let mut side = 0;
        let (mut w_lo, mut w_hi) = (f_lo, f_hi);
        for step in 0..SEARCH_STEPS {
            if hi - lo < 1e-7 || lo >= top {
                break;
            }
            let v = if step % 8 == 7 {
                0.5 * (lo + hi)
            } else {
                (lo * w_hi - hi * w_lo) / (w_hi - w_lo)
            };
            if v <= lo || v >= hi {
                break;
            }
            let y = f(v);
            if y.abs() <= tolerance {
                return (v, v, 1.0);
            }
            if y < 0.0 {
                (lo, f_lo, w_lo) = (v, y, y);
                if side == -1 {
                    w_hi *= 0.5;
                }
                side = -1;
            } else {
                (hi, f_hi, w_hi) = (v, y, y);
                if side == 1 {
                    w_lo *= 0.5;
                }
                side = 1;
            }
        }
        // Both values are optimal for the same price (up to the width of the bracket): mix them.
        (lo, hi, f_hi / (f_hi - f_lo))
    }

    /// Best operation for the open need `open` (the load that the other sources and stores leave).
    pub(crate) fn solve(&mut self, g: &Supply, open: &[f64]) {
        if self.idle() {
            return;
        }
        let tolerance = 1e-7 * self.size + 1e-5;
        let most = g.lost_load / self.eta_in;
        let mut parts = vec![Part {
            from: 0,
            to: open.len(),
            level_from: self.start,
            level_to: self.end,
            low: 0.0,
            high: most,
        }];
        while let Some(part) = parts.pop() {
            let inflow: f64 = self.inflow[part.from..part.to].iter().sum();
            let need = part.level_to - part.level_from - inflow;
            let (lo, hi, w) = self.search(g, open, &part, need);
            // Water that is worth nothing may spill. When the level later falls too low, the water
            // is worth nothing only up to the last hour with a spill: split there.
            let spill = hi <= 0.0;
            let (mut last_spill, mut split_spill) = (None, None);
            let mut level = part.level_from;
            let (mut worst, mut at, mut bound) = (tolerance, 0, 0.0);
            for h in part.from..part.to {
                let (mut d, mut c) = self.act(g, open, h, lo);
                if hi > lo {
                    let (d2, c2) = self.act(g, open, h, hi);
                    d = w * d + (1.0 - w) * d2;
                    c = w * c + (1.0 - w) * c2;
                }
                self.output[h] = d;
                self.intake[h] = c;
                level += self.inflow[h] + self.eta_in * c - d / self.eta_out;
                if spill && level > self.size {
                    level = self.size;
                    last_spill = Some(h);
                }
                let floor = if h + 1 < part.to { 0.0 } else { part.level_to };
                if last_spill.is_some() && floor - level > tolerance {
                    split_spill = last_spill;
                }
                if h + 1 < part.to {
                    if level - self.size > worst {
                        (worst, at, bound) = (level - self.size, h, self.size);
                    } else if -level > worst {
                        (worst, at, bound) = (-level, h, 0.0);
                    }
                }
            }
            if let Some(t) = split_spill {
                (worst, at, bound) = (f64::INFINITY, t, self.size);
            }
            if worst > tolerance {
                // Too full before `at`: the energy is worth less there and more after it.
                let full = bound > 0.0;
                let (before, after) = if full {
                    ((part.low, hi), (lo, part.high))
                } else {
                    ((lo, part.high), (part.low, hi))
                };
                parts.push(Part {
                    from: part.from,
                    to: at + 1,
                    level_from: part.level_from,
                    level_to: bound,
                    low: before.0,
                    high: before.1,
                });
                parts.push(Part {
                    from: at + 1,
                    to: part.to,
                    level_from: bound,
                    level_to: part.level_to,
                    low: after.0,
                    high: after.1,
                });
            }
        }
    }

    /// Runs the levels forward, cuts what rounding or an unreachable final level leaves outside the
    /// bounds, and spills the inflow that does not fit.
    pub(crate) fn keep_bounds(&mut self) {
        let mut level = self.start;
        self.spilled = 0.0;
        for h in 0..self.output.len() {
            let held = level + self.inflow[h];
            self.output[h] =
                self.output[h].min((held + self.eta_in * self.intake[h]).max(0.0) * self.eta_out);
            let after = held - self.output[h] / self.eta_out;
            self.intake[h] = self.intake[h].min((self.size - after).max(0.0) / self.eta_in);
            level = after + self.eta_in * self.intake[h];
            if level > self.size {
                self.spilled += level - self.size;
                level = self.size;
            }
            level = level.max(0.0);
            self.level[h] = level;
        }
    }
}
