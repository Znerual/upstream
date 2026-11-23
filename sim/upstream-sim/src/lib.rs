//! Upstream simulation core.
//!
//! Engine-independent: no rendering, no game logic. The game front end and the
//! command-line tools call into this crate.
//!
//! Modules in v0:
//! - [`pet`]: potential evapotranspiration.
//! - [`land`]: daily land column (snow, soil moisture, runoff response).

pub mod land;
pub mod pet;
