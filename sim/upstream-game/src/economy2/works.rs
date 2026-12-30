//! Own water of industry and power stations as it follows output and thermal generation. The link of industry failed two tests
//! (`docs/research/industrial-water.md`, `water-demand-round-2.md`), so `couplings.works_water` is off and its factor is a shadow
//! that the interface names. The link of the power stations passed the second one (`couplings.works_cooling`).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::rules::Sourced;
use crate::data::Config;
use crate::state::CountryState;

/// `[works_water]` of the rules; a region gives it under `[replace.works_water]`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksWaterRules {
    /// Own supply by product in the last year of the record, million m3; `others`: the other products of mining and manufacturing.
    pub volumes: Sourced<BTreeMap<String, f64>>,
    /// Percent more water for one percent more output.
    pub elasticity: Sourced<f64>,
    /// Trend of the water at the same output, percent a year.
    pub trend: Sourced<f64>,
    /// Water of a combined cycle per MWh over that of a steam unit.
    pub combined_cycle: Sourced<f64>,
    /// Percent more cooling water for one percent more steam generation.
    pub generation_elasticity: Sourced<f64>,
}

/// Factors on the water of industry and of power stations against the last year of the record.
pub type Factors = [f64; 2];

/// Factor of the industry: `products` holds the output of the country against the start by product, `years` the time since then.
pub fn industry(rules: &WorksWaterRules, products: &[(String, f64)], years: f64) -> f64 {
    let v = &rules.volumes.value;
    let total: f64 = v.values().sum();
    if total <= 0.0 {
        return 1.0;
    }
    let others: Vec<f64> = products
        .iter()
        .filter(|(p, _)| p.starts_with(['B', 'C']) && !v.contains_key(p))
        .map(|p| p.1)
        .collect();
    let rest = if others.is_empty() {
        1.0
    } else {
        others.iter().sum::<f64>() / others.len() as f64
    };
    let e = rules.elasticity.get();
    let sum: f64 = v
        .iter()
        .map(|(p, volume)| {
            let x = products.iter().find(|q| q.0 == *p).map_or(rest, |q| q.1);
            volume * x.max(0.0).powf(e)
        })
        .sum();
    sum / total * (rules.trend.get() / 100.0 * years).exp()
}

/// Factor of the power stations: the generation ratio to the power `generation_elasticity`. The ratio is thermal generation of the last four seasons over that of the last year of the energy record, a
/// MWh from gas counted as a combined cycle. 1 until four seasons are known.
pub fn energy(rules: &WorksWaterRules, cfg: &Config, st: &CountryState) -> f64 {
    let Some(e) = cfg.energy.as_ref() else {
        return 1.0;
    };
    let gas = rules.combined_cycle.get();
    let last = st.energy.recent(4);
    let base = e.last_record_fuels();
    let before = base.hard_coal + base.lignite + base.oil + gas * base.gas;
    if last.len() < 4 || before <= 0.0 {
        return 1.0;
    }
    let now: f64 = last
        .iter()
        .map(|m| m.thermal_gwh * (1.0 - m.fuels.gas + gas * m.fuels.gas))
        .sum();
    (now / before).powf(rules.generation_elasticity.get())
}
