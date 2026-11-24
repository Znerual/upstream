//! Unlockable map views: what the player sees on the map, and how much of it.
//!
//! Without research and monitoring the map shows the land and little else. Every view (soil
//! moisture, snow, rivers, groundwater, geology, lakes, springs, water quality) has detail
//! levels that grow with the knowledge nodes the player owns and the stations placed in the
//! monitoring network. The values on the map come from the observation model
//! ([`upstream_sim::observe`]): measured readings with their uncertainty, estimates flagged
//! as such, never the true state; model levels add the uncertainty of the owned knowledge
//! ([`upstream_sim::observe::knowledge::KnowledgeTree::band_width`]).
//!
//! Modules:
//!
//! - [`table`]: the view table as data (`regions/common/views.toml`) and the resolution of
//!   the detail level from owned nodes and stations;
//! - [`appearance`]: mapping of value, relative uncertainty and source kind to what the
//!   shader draws (desaturation, hatching);
//! - [`frame`]: the values of one view for one season (per unit and per display cell);
//! - [`lakes`]: water surfaces from the reference area of the model's water bodies;
//! - [`ice`]: glacier ice on the display grid (the highest cells of each glacier unit), drawn on
//!   the plain terrain like snow cover, since ice is visible from the ground.
//!
//! The state of the player (owned nodes, monitoring network, last observation) is
//! [`crate::knowledge_state::Knowledge`], held by the game.

pub mod appearance;
pub mod frame;
pub mod ice;
pub mod lakes;
pub mod table;

pub use frame::{DisplayGrid, Frame, FrameInput, Inspection, build_frame, inspect};
pub use table::{Level, LevelStatus, Resolution, Source, View, ViewTable};
