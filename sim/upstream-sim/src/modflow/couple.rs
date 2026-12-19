//! Coupling of MODFLOW 6 runs with the basin model's fast aquifer (offline: `upstream-cli
//! modflow`; the game does not run it, see `docs/modules/modflow.md` for the measurement).
//!
//! The season model (daily basin run, [`crate::basin`]) gives, per unit catchment, recharge
//! (mm/day), river discharge (m3/s) and pumping (m3/s). [`Coupler::run`] aggregates
//! the forcing into stress periods (months), maps the unit values onto the valley cells
//! (recharge by area, river stage from discharge by hydraulic geometry, pumping spread over the
//! unit's cells), runs MODFLOW 6 and returns heads and flows per period and unit. The heads at
//! the end of the run are the starting heads of the next year, so consecutive years form one
//! continuous simulation (checked in the tests against a single long run).
//!
//! [`Assimilator`] feeds the result back to the fast aquifer (the scheme once planned for the
//! game's background slot; it did not improve held-out heads or low flows):
//!
//! - head correction: the fast head of a unit moves by `relax x valley share x (MODFLOW anomaly -
//!   fast anomaly)`, anomalies measured against slow references (the valley model and the fast
//!   cell have different datums and scales, only the dynamics are transferred);
//! - drain correction: the fast drain conductance is scaled by `1 + relax x valley share x
//!   (r - 1)`, where `r` is the yearly MODFLOW discharge (river exchange plus edge drains) over
//!   the valley share of the fast cell's discharge, limited to a ratio range; iterated yearly
//!   this converges to the ratio where both agree.
//!
//! The head correction changes the stored volume of the fast aquifer; [`Correction::apply`]
//! returns that volume so the caller can book it (it is an assimilation increment, not a
//! physical flux). Parameters are in `regions/common/modflow.toml`.

use std::path::PathBuf;

use super::grid::Valley;
use super::input::{DAY_S, Period, RiverBc, river_cells};
use super::model::{self, Simulation};
use super::output::NO_HEAD;
use super::run::RunInfo;
use super::settings::Settings;
use crate::groundwater::Aquifer;

/// Forcing of one stress period for all units.
#[derive(Clone, Debug, PartialEq)]
pub struct PeriodForcing {
    /// Length, days.
    pub days: f64,
    /// Recharge into the aquifer, mm/day over the unit, per unit.
    pub recharge_mm_d: Vec<f64>,
    /// River discharge at the unit outlet, m3/s, per unit.
    pub river_q_m3s: Vec<f64>,
    /// Pumping from the unit's aquifer, m3/s, per unit.
    pub pumping_m3s: Vec<f64>,
}

/// Aggregates daily values (`[day][unit]`) into stress periods of `period_days` consecutive
/// days each (means over the days).
pub fn aggregate_periods(
    period_days: &[usize],
    recharge_mm: &[Vec<f64>],
    river_q_m3s: &[Vec<f64>],
    pumping_m3s: &[Vec<f64>],
) -> Vec<PeriodForcing> {
    let mean = |series: &[Vec<f64>], from: usize, to: usize| -> Vec<f64> {
        let units = series.first().map_or(0, Vec::len);
        (0..units)
            .map(|u| series[from..to].iter().map(|d| d[u]).sum::<f64>() / (to - from) as f64)
            .collect()
    };
    let mut at = 0;
    period_days
        .iter()
        .map(|&len| {
            let (from, to) = (at, at + len);
            at = to;
            PeriodForcing {
                days: len as f64,
                recharge_mm_d: mean(recharge_mm, from, to),
                river_q_m3s: mean(river_q_m3s, from, to),
                pumping_m3s: mean(pumping_m3s, from, to),
            }
        })
        .collect()
}

/// Timings of one coupled run, seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timings {
    pub write_and_run: f64,
    pub mf6: f64,
}

/// Result of a coupled run, per stress period.
#[derive(Clone, Debug)]
pub struct RunResult {
    /// Mean head of the time steps of each period, per node (m; dry cells at the base); use
    /// [`RunResult::head`] to read a grid cell.
    pub heads: Vec<Vec<f64>>,
    node_of: std::sync::Arc<Vec<u32>>,
    /// Area-weighted mean head of the active cells of every unit, per period (NaN without cells).
    pub unit_head_m: Vec<Vec<f64>>,
    /// Water leaving the aquifer to rivers (RIV, negative when the river loses) per period and
    /// unit, m3.
    pub river_discharge_m3: Vec<Vec<f64>>,
    /// Water leaving through the edge drains per period and unit, m3.
    pub drain_discharge_m3: Vec<Vec<f64>>,
    /// Recharge entering the valley per period and unit, m3.
    pub recharge_m3: Vec<Vec<f64>>,
    /// Water pumped per period and unit, m3.
    pub pumped_m3: Vec<Vec<f64>>,
    /// Largest percent discrepancy of the volumetric budget.
    pub budget_error_percent: f64,
    pub timings: Timings,
}

impl RunResult {
    /// Mean head of `period` in grid cell `cell` (NaN for inactive cells).
    pub fn head(&self, period: usize, cell: usize) -> f64 {
        match self.node_of[cell] {
            u32::MAX => f64::NAN,
            k => self.heads[period][k as usize],
        }
    }
}

/// MODFLOW 6 valley model with state, run year by year.
pub struct Coupler {
    pub valley: Valley,
    pub settings: Settings,
    mf6: PathBuf,
    workdir: PathBuf,
    units: usize,
    unit_cells: Vec<Vec<usize>>,
    river_cells: Vec<usize>,
    reference_q_m3s: Vec<f64>,
    node_of: std::sync::Arc<Vec<u32>>,
    /// Heads of every grid cell at the end of the last run.
    pub head: Vec<f64>,
}

impl Coupler {
    /// `valley` holds the table values of conductivity and specific yield; the calibration
    /// scales of `settings` are applied here. `reference_q_m3s` is the long-term mean discharge
    /// of every unit: the DEM water surface of a river cell is the stage at this discharge.
    pub fn new(
        mut valley: Valley,
        settings: Settings,
        mf6: PathBuf,
        workdir: PathBuf,
        units: usize,
        reference_q_m3s: Vec<f64>,
    ) -> Self {
        for k in &mut valley.conductivity_ms {
            *k *= settings.conductivity_scale;
        }
        for sy in &mut valley.specific_yield {
            *sy = (*sy * settings.specific_yield_scale).clamp(0.001, 0.5);
        }
        let unit_cells = valley.cells_by_unit(units);
        let river_cells = river_cells(&valley);
        let mut node_of = vec![u32::MAX; valley.active.len()];
        for (k, c) in valley.active_cells().into_iter().enumerate() {
            node_of[c] = k as u32;
        }
        let head = (0..valley.active.len())
            .map(|i| {
                if valley.active[i] {
                    valley.base_level_m[i] + 0.5 * (valley.top_m[i] - valley.base_level_m[i])
                } else {
                    0.0
                }
            })
            .collect();
        Self {
            valley,
            settings,
            mf6,
            workdir,
            units,
            unit_cells,
            river_cells,
            reference_q_m3s,
            node_of: std::sync::Arc::new(node_of),
            head,
        }
    }

    /// Fraction of every unit's area that the valley model covers.
    pub fn valley_share(&self, unit_area_m2: &[f64]) -> Vec<f64> {
        let a = self.valley.cell_area_m2();
        (0..self.units)
            .map(|u| (self.unit_cells[u].len() as f64 * a / unit_area_m2[u]).min(1.0))
            .collect()
    }

    /// Stress-period input for the forcing of one period.
    pub fn period(&self, f: &PeriodForcing) -> Period {
        let v = &self.valley;
        let s = &self.settings;
        let n = v.active.len();
        let mut recharge = vec![0.0; n];
        for i in v.active_cells() {
            let u = v.unit[i];
            if u < self.units {
                recharge[i] = (f.recharge_mm_d[u].max(0.0) / 1000.0) * s.recharge_factor;
            }
        }
        let rivers = self
            .river_cells
            .iter()
            .map(|&i| {
                let u = v.unit[i].min(self.units - 1);
                let q = f.river_q_m3s[u];
                let depth_ref = s.depth_m(self.reference_q_m3s[u]);
                let level = v.river_level_m[i];
                let bottom = (level - depth_ref).max(v.bottom_m[i] + 0.1);
                let stage = (level + s.depth_m(q) - depth_ref).max(bottom + 0.01);
                let k_bed = s.bed_conductivity_ms * DAY_S;
                RiverBc {
                    stage_m: stage,
                    conductance_m2d: k_bed * v.river_length_m[i] * s.width_m(q) / s.bed_thickness_m,
                    bottom_m: bottom,
                }
            })
            .collect();
        let mut wells = Vec::new();
        for u in 0..self.units {
            let cells = &self.unit_cells[u];
            if cells.is_empty() || f.pumping_m3s[u] <= 0.0 {
                continue;
            }
            let each = f.pumping_m3s[u] * DAY_S / cells.len() as f64;
            wells.extend(cells.iter().map(|&c| (c, each)));
        }
        Period {
            days: f.days,
            recharge_m_d: recharge,
            rivers,
            wells,
        }
    }

    /// Steady-state spin-up with the long-term mean forcing; sets the starting heads.
    pub fn spin_up(&mut self, mean: &PeriodForcing) -> Result<RunInfo, String> {
        let period = self.period(mean);
        let sim = model::simulate(
            &self.mf6,
            &self.workdir,
            &self.valley,
            &self.settings,
            &self.head,
            true,
            &[period],
        )?;
        self.head = clean_heads(&self.valley, &sim.layout.nodes, sim.final_heads());
        Ok(sim.info)
    }

    /// Runs the periods in order, starting from the heads of the previous run, and keeps the
    /// final heads for the next call.
    pub fn run(&mut self, forcing: &[PeriodForcing]) -> Result<RunResult, String> {
        let started = std::time::Instant::now();
        let periods: Vec<Period> = forcing.iter().map(|f| self.period(f)).collect();
        let sim = model::simulate(
            &self.mf6,
            &self.workdir,
            &self.valley,
            &self.settings,
            &self.head,
            false,
            &periods,
        )?;
        let total = started.elapsed().as_secs_f64();
        let result = self.summarise(&sim, forcing.len(), total);
        self.head = clean_heads(&self.valley, &sim.layout.nodes, sim.final_heads());
        Ok(result)
    }

    fn summarise(&self, sim: &Simulation, periods: usize, total_s: f64) -> RunResult {
        let v = &self.valley;
        // Mean heads per period and node.
        let nn = sim.layout.nodes.len();
        let mut heads = vec![vec![0.0; nn]; periods];
        let mut count = vec![0usize; periods];
        for r in &sim.heads {
            let k = (r.kper - 1) as usize;
            let clean = clean_node_heads(v, &sim.layout.nodes, &r.heads);
            for (a, b) in heads[k].iter_mut().zip(&clean) {
                *a += b;
            }
            count[k] += 1;
        }
        for (h, c) in heads.iter_mut().zip(&count) {
            for x in h.iter_mut() {
                *x /= (*c).max(1) as f64;
            }
        }
        let unit_head_m = heads
            .iter()
            .map(|h| {
                (0..self.units)
                    .map(|u| {
                        let cells = &self.unit_cells[u];
                        if cells.is_empty() {
                            f64::NAN
                        } else {
                            cells
                                .iter()
                                .map(|&c| h[self.node_of[c] as usize])
                                .sum::<f64>()
                                / cells.len() as f64
                        }
                    })
                    .collect()
            })
            .collect();
        // Flows per period and unit, integrated over the steps.
        let mut river = vec![vec![0.0; self.units]; periods];
        let mut drain = vec![vec![0.0; self.units]; periods];
        let mut recharge = vec![vec![0.0; self.units]; periods];
        let mut pumped = vec![vec![0.0; self.units]; periods];
        for r in &sim.budget {
            let k = (r.kper - 1) as usize;
            let (target, sign): (&mut Vec<Vec<f64>>, f64) = match r.term.as_str() {
                "RIV" => (&mut river, -1.0),
                "DRN" => (&mut drain, -1.0),
                "RCHA" | "RCH" => (&mut recharge, 1.0),
                "WEL" => (&mut pumped, -1.0),
                _ => continue,
            };
            let mut add = |cell: usize, q: f64| {
                let u = v.unit[cell];
                if u < self.units {
                    target[k][u] += sign * q * r.delt_days;
                }
            };
            match &r.data {
                super::output::BudgetData::List(list) => {
                    for &(node, q) in list {
                        add(sim.layout.nodes[node - 1], q);
                    }
                }
                super::output::BudgetData::Array(a) => {
                    for (&cell, &q) in sim.layout.nodes.iter().zip(a) {
                        if q != 0.0 {
                            add(cell, q);
                        }
                    }
                }
            }
        }
        RunResult {
            heads,
            node_of: self.node_of.clone(),
            unit_head_m,
            river_discharge_m3: river,
            drain_discharge_m3: drain,
            recharge_m3: recharge,
            pumped_m3: pumped,
            budget_error_percent: sim.budget_error_percent,
            timings: Timings {
                write_and_run: total_s,
                mf6: sim.info.seconds,
            },
        }
    }
}

/// Node heads with the "no head" marker replaced by the aquifer base (dry cells).
fn clean_node_heads(valley: &Valley, nodes: &[usize], heads: &[f64]) -> Vec<f64> {
    heads
        .iter()
        .zip(nodes)
        .map(|(&h, &cell)| {
            if h >= 0.99 * NO_HEAD || !h.is_finite() {
                valley.bottom_m[cell]
            } else {
                h
            }
        })
        .collect()
}

/// Heads on the structured grid from node heads (dry cells at the base, inactive cells 0).
pub fn clean_heads(valley: &Valley, nodes: &[usize], heads: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; valley.active.len()];
    for (&h, &cell) in clean_node_heads(valley, nodes, heads).iter().zip(nodes) {
        out[cell] = h;
    }
    out
}

/// Correction of the fast aquifer for every unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Correction {
    /// Head change, m (0 where no correction applies).
    pub head_delta_m: Vec<f64>,
    /// New drain conductance divided by the original one, bounded; 1 where none applies.
    pub drain_factor: Vec<f64>,
}

impl Correction {
    /// Applies the correction to the fast aquifer (one cell per unit); returns the change of
    /// its stored volume in m3 caused by the head correction.
    pub fn apply(&self, aquifer: &mut Aquifer, original_drain_conductance: &[f64]) -> f64 {
        let before = aquifer.storage_m3();
        for (u, cell) in aquifer.cells.iter_mut().enumerate() {
            cell.drain_conductance_m2s = original_drain_conductance[u] * self.drain_factor[u];
            let h = aquifer.head[u] + self.head_delta_m[u];
            aquifer.head[u] = h.clamp(cell.bottom_m, cell.top_m);
        }
        aquifer.storage_m3() - before
    }
}

/// Computes corrections from yearly MODFLOW results and keeps the slow references.
#[derive(Clone, Debug)]
pub struct Assimilator {
    settings: Settings,
    share: Vec<f64>,
    ref_mf: Vec<f64>,
    ref_fast: Vec<f64>,
    factor: Vec<f64>,
    /// Calls of [`Assimilator::update`] per year (1 for yearly runs, 4 for seasonal ones): the
    /// references follow with a window of `reference_years` whatever the period.
    updates_per_year: f64,
}

impl Assimilator {
    /// `share`: valley area over unit area per unit. `mf_head` and `fast_head`: unit heads at
    /// the start (they become the references).
    pub fn new(settings: Settings, share: Vec<f64>, mf_head: &[f64], fast_head: &[f64]) -> Self {
        let n = share.len();
        Self {
            settings,
            share,
            ref_mf: mf_head.to_vec(),
            ref_fast: fast_head.to_vec(),
            factor: vec![1.0; n],
            updates_per_year: 1.0,
        }
    }

    /// Sets how often per year [`Assimilator::update`] is called (default 1).
    pub fn with_updates_per_year(mut self, n: f64) -> Self {
        self.updates_per_year = n.max(1.0);
        self
    }

    /// Correction after a run: `mf_head` the valley model's unit heads at the end of the run,
    /// `mf_discharge_m3` its discharge to rivers and drains over the run per unit, `fast_head` the
    /// fast aquifer's heads, `fast_drain_m3` its drain outflow over the same days per unit.
    pub fn update(
        &mut self,
        mf_head: &[f64],
        mf_discharge_m3: &[f64],
        fast_head: &[f64],
        fast_drain_m3: &[f64],
    ) -> Correction {
        let s = &self.settings;
        let n = self.share.len();
        let mut head_delta = vec![0.0; n];
        let mut factor = vec![1.0; n];
        let alpha = (1.0 / (s.reference_years * self.updates_per_year)).min(1.0);
        for u in 0..n {
            let w = self.share[u];
            if w < s.coupling_min_valley_share || !mf_head[u].is_finite() {
                continue;
            }
            let anomaly_mf = mf_head[u] - self.ref_mf[u];
            let anomaly_fast = fast_head[u] - self.ref_fast[u];
            head_delta[u] = s.coupling_relax_head * w * (anomaly_mf - anomaly_fast);
            if fast_drain_m3[u] > 1.0 {
                let r = (mf_discharge_m3[u] / (w * fast_drain_m3[u]))
                    .clamp(s.drain_ratio_min, s.drain_ratio_max);
                let step = 1.0 + s.coupling_relax_drain * w * (r - 1.0);
                let total = (self.factor[u] * step).clamp(s.drain_ratio_min, s.drain_ratio_max);
                factor[u] = total;
            } else {
                factor[u] = self.factor[u];
            }
            self.ref_mf[u] += alpha * anomaly_mf;
            self.ref_fast[u] += alpha * anomaly_fast;
        }
        self.factor.clone_from(&factor);
        Correction {
            head_delta_m: head_delta,
            drain_factor: factor,
        }
    }
}
