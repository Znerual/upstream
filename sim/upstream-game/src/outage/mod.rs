//! Large outages of the electricity grid, restoration with black-start capable plants, and what they
//! do to water supply and the economy (`docs/modules/outage.md`). Opt-in
//! (`regions/<region>/outage.toml`, off) and not wired into the turn.
//!
//! One season:
//!
//! 1. [`trigger`]: weather outages by state and collapses of the grid, drawn with a seed;
//! 2. [`restore`]: hour by hour, islands start at black-start plants and live borders and grow along
//!    the ties between the states;
//! 3. [`consequence`]: hours without supply of water, services and industries;
//! 4. [`report`]: what was affected and why, as data. Its parts add up to the unserved energy.
//!
//! [`OutageModel::season`] runs all four. For the economy it hands out [`EconomyOutage`], for the
//! water supply [`WaterOutage`].
//!
//! Power in MW, energy in MWh, time in hours from the start of the event unless stated. A state is
//! an index into [`params::Tables::states`].

pub mod consequence;
pub mod params;
pub mod replay;
pub mod report;
pub mod restore;
mod season;
pub mod trigger;

#[cfg(test)]
mod tests;

pub use consequence::{EconomyOutage, WaterOutage};
pub use params::{OutageParams, RegionOutage, Tables};
pub use report::EventReport;
pub use season::{EventOutcome, OutageModel, SeasonInput, SeasonOutage};
