//! Upstream simulation core.
//!
//! Engine-independent: no rendering, no game logic. The game front end and the
//! command-line tools call into this crate.
//!
//! Modules in v0:
//! - [`pet`]: potential evapotranspiration.
//! - [`land`]: daily land column (snow, soil moisture, runoff response).
//! - [`catchment`]: elevation bands, each running a land column.
//! - [`metrics`]: goodness-of-fit measures against observations.
//! - [`calibrate`]: Dynamically Dimensioned Search for parameter calibration.
//! - [`terrain`]: depression filling, flow directions, catchments, unit catchments.

pub mod calibrate;
pub mod catchment;
pub mod land;
pub mod metrics;
pub mod pet;
pub mod terrain;
