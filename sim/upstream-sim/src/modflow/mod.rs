//! MODFLOW 6 valley-aquifer model for the background compute slot (`docs/modules/modflow.md`).
pub mod couple;
pub mod grid;
pub mod input;
pub mod model;
pub mod output;
pub mod run;
pub mod settings;

#[cfg(test)]
mod tests;
