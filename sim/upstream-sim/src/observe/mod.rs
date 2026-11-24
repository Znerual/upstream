//! Observation model and forecast ensembles: what the player gets to see.
//!
//! The true simulation state is hidden (docs/design.md, section 3.4). This module turns the
//! true state of a season into the briefing of that season:
//!
//! - [`stations`]: station types as data (`regions/common/stations.toml`), the error model of
//!   every measured quantity and the monitoring [`stations::Network`] of the player.
//! - [`truth`]: [`truth::SeasonRecorder`] condenses the daily [`crate::basin::BasinDay`]
//!   results and the final [`crate::basin::Basin`] state of one season into a
//!   [`truth::SeasonTruth`].
//! - [`observation`]: [`stations::Network::observe`] produces measured values with errors,
//!   missing data and flagged estimates for unobserved places; without stations only a
//!   qualitative statement ([`observation::Qualitative`]).
//! - [`knowledge`]: the knowledge tree as data (`regions/common/knowledge_tree.toml`), year
//!   gating, unlocks and the combined band width per quantity.
//! - [`ensemble`]: preview ensembles of cloned basins with perturbed weather, parameters and
//!   initial state; percentile bands, scaled by the knowledge level.
//! - [`briefing`]: puts the observation and the preview of one season together.
//!
//! Everything is deterministic for a seed: random streams are derived from the seed, the
//! season, the station and the quantity, never from call order. Error sizes and their sources
//! are documented in `regions/common/stations.toml` and `docs/modules/observe.md`.
//!
//! Index convention: unit `i`, reach `i` and aquifer cell `i` coincide
//! ([`crate::basin::Basin::with_aquifer`]).

pub mod briefing;
pub mod ensemble;
pub mod knowledge;
pub mod observation;
pub mod stations;
pub mod truth;

use crate::calibrate::Rng;

/// Verification status of a constant, as in `docs/verification.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Value found in a named primary source.
    Verified,
    /// A secondary summary agrees, primary text not read.
    Partial,
    /// Game value or inferred, to be checked before release.
    Estimated,
}

impl Status {
    pub(crate) fn parse(s: &str) -> Result<Self, String> {
        match s {
            "verified" => Ok(Self::Verified),
            "partial" => Ok(Self::Partial),
            "estimated" => Ok(Self::Estimated),
            other => Err(format!("unknown status '{other}'")),
        }
    }
}

/// Quantities for which the preview has an uncertainty band.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Quantity {
    Rain,
    Temperature,
    Flow,
    Storage,
    Groundwater,
    Evaporation,
    Quality,
    SoilMoisture,
    Flood,
    Shortage,
}

impl Quantity {
    pub fn parse(s: &str) -> Result<Self, String> {
        Ok(match s {
            "rain" => Self::Rain,
            "temperature" => Self::Temperature,
            "flow" => Self::Flow,
            "storage" => Self::Storage,
            "groundwater" => Self::Groundwater,
            "evaporation" => Self::Evaporation,
            "quality" => Self::Quality,
            "soil_moisture" => Self::SoilMoisture,
            "flood" => Self::Flood,
            "shortage" => Self::Shortage,
            other => return Err(format!("unknown quantity '{other}'")),
        })
    }

    /// Player-facing name (lower case) for panels.
    pub fn label(self) -> &'static str {
        match self {
            Self::Rain => "rain",
            Self::Temperature => "temperature",
            Self::Flow => "river flow",
            Self::Storage => "stored water",
            Self::Groundwater => "groundwater",
            Self::Evaporation => "evaporation",
            Self::Quality => "water quality",
            Self::SoilMoisture => "soil moisture",
            Self::Flood => "flood risk",
            Self::Shortage => "shortage risk",
        }
    }
}

/// Derives an independent random stream from a seed and a few integers (season, station,
/// channel, ...), so results do not depend on the order of calls.
pub(crate) fn stream(seed: u64, parts: &[u64]) -> Rng {
    let mut rng = Rng::new(seed);
    for &p in parts {
        rng = Rng::new(rng.next_u64() ^ p.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(17));
    }
    // Discard the first output: it is correlated with the last mixed-in part.
    rng.next_u64();
    rng
}

/// Reads a TOML number given as float or integer.
pub(crate) fn num(v: &toml::Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

pub(crate) fn get_num(t: &toml::Table, key: &str, default: f64) -> Result<f64, String> {
    match t.get(key) {
        None => Ok(default),
        Some(v) => num(v).ok_or_else(|| format!("'{key}' must be a number")),
    }
}

pub(crate) fn get_str<'a>(t: &'a toml::Table, key: &str) -> Result<&'a str, String> {
    t.get(key)
        .and_then(toml::Value::as_str)
        .ok_or_else(|| format!("missing string '{key}'"))
}

pub(crate) fn get_strs(t: &toml::Table, key: &str) -> Result<Vec<String>, String> {
    match t.get(key) {
        None => Ok(Vec::new()),
        Some(v) => v
            .as_array()
            .ok_or_else(|| format!("'{key}' must be an array"))?
            .iter()
            .map(|x| {
                x.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("'{key}' must hold strings"))
            })
            .collect(),
    }
}

pub(crate) fn get_tables<'a>(
    t: &'a toml::Table,
    key: &str,
) -> Result<Vec<&'a toml::Table>, String> {
    match t.get(key) {
        None => Ok(Vec::new()),
        Some(v) => v
            .as_array()
            .ok_or_else(|| format!("'{key}' must be an array of tables"))?
            .iter()
            .map(|x| {
                x.as_table()
                    .ok_or_else(|| format!("'{key}' must hold tables"))
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_are_deterministic_and_distinct() {
        let a = stream(1, &[2, 3]).next_u64();
        assert_eq!(a, stream(1, &[2, 3]).next_u64());
        assert_ne!(a, stream(1, &[3, 2]).next_u64());
        assert_ne!(a, stream(2, &[2, 3]).next_u64());
    }
}
