//! Prices of the player's own works (`docs/modules/economy.md`, section 5c).
//!
//! `regions/common/projects.toml` holds the costs at the prices of 2020. After the record, and only with the economic model on and
//! its coupling `work_costs`, they follow the same drivers as the recurring costs of the water fund ([`super::costs`]):
//!
//! * building: `(1 - e) * construction + e * materials`, `e` the share of machines and equipment in the cost of the work;
//! * operation: `(1 - k) * operation + k * electricity`, `k` the share of electricity in the running cost and `electricity` the
//!   price index of the energy model;
//! * maintenance: `operation` (staff, contractors and materials).
//!
//! A work under construction pays the prices of each season. All levels are real: the money of the game is that of 2020.

use super::costs::{WaterCosts, water_costs};
use super::rules::WorkCostRules;
use crate::data::Config;
use crate::state::CountryState;

/// Cost of a kind of work against the prices of 2020 (1: the same).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkPrice {
    pub building: f64,
    pub operation: f64,
    pub maintenance: f64,
}

impl WorkPrice {
    /// The prices of 2020.
    pub const BASE: Self = Self {
        building: 1.0,
        operation: 1.0,
        maintenance: 1.0,
    };
}

/// Price levels of the last season with the shares that turn them into the price of a work.
#[derive(Clone, Copy, Debug)]
pub struct WorkPrices<'a> {
    pub rules: &'a WorkCostRules,
    pub now: WaterCosts,
    /// Price index of electricity (1: the reference price of the energy model).
    pub electricity: f64,
}

impl<'a> WorkPrices<'a> {
    /// `None` (the prices of 2020) without the model, in the record and with the coupling off.
    pub fn new(cfg: &'a Config, st: &CountryState) -> Option<Self> {
        let rules = &super::model(cfg)?.rules;
        if !rules.couplings.work_costs.get() {
            return None;
        }
        Some(Self {
            rules: &rules.work_costs,
            now: water_costs(cfg, st)?,
            electricity: st.energy.last().map_or(1.0, |m| m.price_index),
        })
    }

    /// Share of machines and equipment in the cost of building `project`, and of electricity in its running cost.
    pub fn shares(&self, project: &str) -> [f64; 2] {
        [&self.rules.equipment_share, &self.rules.electricity_share]
            .map(|t| t.get(project).map_or(0.0, |s| s.get()))
    }

    pub fn of(&self, project: &str) -> WorkPrice {
        let [equipment, electricity] = self.shares(project);
        let n = &self.now;
        WorkPrice {
            building: (1.0 - equipment) * n.construction + equipment * n.materials,
            operation: (1.0 - electricity) * n.operation + electricity * self.electricity,
            maintenance: n.operation,
        }
    }
}

/// Price of the kind of work `project` this season.
pub fn work_price(cfg: &Config, st: &CountryState, project: &str) -> WorkPrice {
    WorkPrices::new(cfg, st).map_or(WorkPrice::BASE, |p| p.of(project))
}
