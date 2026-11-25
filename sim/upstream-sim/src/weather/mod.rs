#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]
//! Stochastic weather generator (placeholder header).
pub mod binary;
pub mod calendar;
pub mod change;
pub mod downscale;
pub mod factor;
pub mod fit;
pub mod generator;
pub mod numeric;
pub mod pairs;
pub mod params;
pub mod stats;
#[cfg(test)]
mod tests;
