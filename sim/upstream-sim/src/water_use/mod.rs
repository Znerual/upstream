//! Human water use: sectoral demand and allocation under a water law (roadmap module 4).
//!
//! The module is a pair of pure functions and no state:
//! - [`demand`]: demand per unit and day by sector (households, industry, energy cooling,
//!   irrigation, livestock), with the consumptive fraction of each.
//! - [`river_call`]: prior appropriation along a river (calls of downstream senior rights).
//! - [`allocate`]: given what every supply source can give today and what every demand node
//!   asks, apply the player's [`Law`] and return withdrawals per source, deliveries,
//!   shortages with a reason trace, and return flows.
//! - [`totals`]: the same allocation for the members of an ensemble, without the record of the
//!   claims.
//! - [`works`]: industry and power stations with their own intakes and wells, served after the towns and farms.
//!
//! Units: volumes in m3 and rates in m3/day, depths in mm, populations in persons, areas in
//! ha unless a field says otherwise. Nothing in here is tied to a place; every population,
//! per-capita value, crop area and capacity is an input.
//!
//! See `docs/modules/water-use.md` for how `basin.rs` should call it each day.

pub mod allocate;
pub mod crop;
pub mod demand;
pub mod irrigation;
pub mod level_rule;
pub mod river_call;
pub mod shared_cell;
pub mod small_supply;
pub mod totals;
pub mod works;

pub use allocate::{
    Allocation, ClaimResult, EnvFlow, Law, Link, Model, Node, NodeDemand, ReturnFlow, ReturnKind,
    ReturnTarget, Sector, ShortageReason, Source, SourceKind, allocate,
};
