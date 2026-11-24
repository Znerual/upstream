//! Land cover and vegetation: class parameters, sub-grid tiles, composition of class shares
//! from datasets, and the land-use change operation. See `docs/modules/landcover.md`.
//!
//! - [`params`]: per-class table (`regions/common/landcover.toml`) and dataset code maps.
//! - [`tile`]: phenology, Kc, canopy interception, impervious runoff, CO2 effect, tile step.
//! - [`layer`]: [`LandCover`], the layer a [`crate::basin::Basin`] runs instead of its single
//!   land column per unit, with land-use change that conserves stores.
//! - [`history`]: class shares per unit and year from present, survey and reconstruction layers.
//! - [`local_climate`]: local temperature offsets of land-cover change (forest, settlements, cleared land).
//!
//! The moisture-recycling feedback is in [`crate::moisture`].

#[cfg(test)]
mod basin_tests;
pub mod history;
pub mod layer;
pub mod local_climate;
pub mod params;
pub mod tile;

pub use layer::{LANDCOVER_BOUNDS, LandCover, LandCoverParams};
pub use params::{ClassParams, ClassTable, CodeMap};
