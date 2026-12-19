//! MODFLOW 6 valley-aquifer model, an offline reference tool for the fast aquifer
//! (`docs/modules/modflow.md`; not coupled to the game).
pub mod couple;
pub mod grid;
pub mod input;
pub mod model;
pub mod output;
pub mod run;
pub mod settings;

#[cfg(test)]
mod tests;
