//! Society, politics and diplomacy rules of Upstream (roadmap module 10).
//!
//! Engine-independent game rules on top of `upstream-sim`: country budget and economy,
//! interest groups with approval, laws with delay and enforcement, infrastructure projects,
//! neighbour diplomacy, and the turn resolution that turns a season's simulation summary and the
//! player's decisions into the next country state, events and a "why" decomposition.
//! See `docs/modules/society.md`.

pub mod data;
pub mod diplomacy;
pub mod economy;
pub mod economy2;
pub mod energy;
pub mod epidemic;
pub mod flood_maps;
pub mod food;
pub mod gdp;
pub mod groups;
pub mod land_take;
pub mod links;
pub mod mandatory;
pub mod market;
pub mod modes;
pub mod news;
pub mod opposition;
pub mod outage;
pub mod policy;
pub mod policy_text;
pub mod politics;
pub mod population_path;
pub mod power_balance;
pub mod power_regions;
pub mod projects;
pub mod rng;
pub mod state;
pub mod summary;
pub mod turn;
pub mod voters;
pub mod world_events;
pub mod zoning;

pub use data::Config;
pub use state::CountryState;
pub use summary::SeasonSummary;
pub use turn::{Decisions, TurnResult, resolve_turn, resolve_turn_with};
