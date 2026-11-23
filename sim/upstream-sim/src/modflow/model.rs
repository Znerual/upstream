//! One MODFLOW 6 run from start to finish: write the input, run, read the output.

use std::path::Path;

use super::grid::Valley;
use super::input::{self, Layout, Period};
use super::output::{self, BudgetRecord, HeadRecord};
use super::run::{self, RunInfo};
use super::settings::Settings;

/// Result of one run.
#[derive(Clone, Debug)]
pub struct Simulation {
    pub layout: Layout,
    /// Heads of every saved step in time order, one value per node of `layout.nodes`.
    pub heads: Vec<HeadRecord>,
    pub budget: Vec<BudgetRecord>,
    pub info: RunInfo,
    /// Largest percent discrepancy of the volumetric budget in the listing file.
    pub budget_error_percent: f64,
}

/// Writes the model into `dir`, runs `mf6` and reads heads and budgets.
pub fn simulate(
    mf6: &Path,
    dir: &Path,
    valley: &Valley,
    settings: &Settings,
    start_head: &[f64],
    steady_first: bool,
    periods: &[Period],
) -> Result<Simulation, String> {
    let layout = input::write_model(dir, valley, settings, start_head, steady_first, periods)?;
    let info = run::run(mf6, dir)?;
    let heads = output::read_heads(&dir.join("model.hds"), layout.nodes.len(), 1)?;
    let budget = output::read_budget(&dir.join("model.cbc"))?;
    let budget_error_percent = output::max_budget_discrepancy_percent(&dir.join("mfsim.lst"))?;
    // The binary results are in memory now; do not leave them on disk.
    let _ = std::fs::remove_file(dir.join("model.hds"));
    let _ = std::fs::remove_file(dir.join("model.cbc"));
    let expected: usize = layout.steps.iter().sum();
    if heads.len() != expected {
        return Err(format!(
            "expected {expected} head records, found {}",
            heads.len()
        ));
    }
    Ok(Simulation {
        layout,
        heads,
        budget,
        info,
        budget_error_percent,
    })
}

impl Simulation {
    /// Heads at the end of the last time step.
    pub fn final_heads(&self) -> &[f64] {
        &self.heads[self.heads.len() - 1].heads
    }

    /// Volume, m3, of a list budget term summed over all steps (flow times step length),
    /// positive into the aquifer, per grid cell (`n` cells of the structured grid).
    pub fn list_volume_m3(&self, term: &str, n: usize) -> Vec<f64> {
        let mut v = vec![0.0; n];
        for r in self.budget.iter().filter(|r| r.term == term) {
            if let output::BudgetData::List(list) = &r.data {
                for &(node, q) in list {
                    v[self.layout.nodes[node - 1]] += q * r.delt_days;
                }
            }
        }
        v
    }

    /// Volume, m3, of an array budget term summed over all steps, positive into the aquifer,
    /// per grid cell.
    pub fn array_volume_m3(&self, term: &str, n: usize) -> Vec<f64> {
        let mut v = vec![0.0; n];
        for r in self.budget.iter().filter(|r| r.term == term) {
            if let output::BudgetData::Array(a) = &r.data {
                for (&cell, q) in self.layout.nodes.iter().zip(a) {
                    v[cell] += q * r.delt_days;
                }
            }
        }
        v
    }
}
