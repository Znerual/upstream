//! The briefing of a season: observation plus the knowledge-scaled preview.
//!
//! The adapter runs the ensemble only when [`preview_enabled`] says so, then calls
//! [`build`], which narrows every raw model band by the combined band width of the owned
//! knowledge nodes ([`KnowledgeTree::band_width`], floor 0.15).

use super::Quantity;
use super::ensemble::{Band, Ensemble, Target};
use super::knowledge::KnowledgeTree;
use super::observation::{Observation, Qualitative};
use std::collections::BTreeSet;

/// Preview of one target over the forecast seasons.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewLine {
    pub target: Target,
    pub quantity: Quantity,
    /// Band width multiplier from the knowledge tree.
    pub width_multiplier: f64,
    /// Model spread of the ensemble, per season ahead.
    pub raw: Vec<Band>,
    /// The band shown to the player: `raw` scaled by `width_multiplier`.
    pub shown: Vec<Band>,
}

/// Everything the front end shows at the start of a season turn.
#[derive(Clone, Debug, PartialEq)]
pub struct Briefing {
    pub season: u64,
    pub year: i32,
    /// Measured values, gaps and flagged estimates.
    pub observation: Observation,
    /// Qualitative statement; set only without any station.
    pub statement: Option<Qualitative>,
    /// Preview bands; empty until the knowledge tree provides a forecast.
    pub preview: Vec<PreviewLine>,
    /// Station types the player may build now.
    pub buildable_stations: BTreeSet<String>,
}

/// Whether the knowledge tree allows a numeric preview (the operational hydrological model,
/// node 13, unlocks `feature:preview_ensemble`).
pub fn preview_enabled(tree: &KnowledgeTree, owned: &BTreeSet<String>) -> bool {
    tree.unlocks(owned).contains("feature:preview_ensemble")
}

/// Assembles the briefing. `ensemble` is ignored when the preview is not enabled.
pub fn build(
    observation: Observation,
    ensemble: Option<&Ensemble>,
    tree: &KnowledgeTree,
    owned: &BTreeSet<String>,
    year: i32,
    basin_area_km2: f64,
) -> Briefing {
    let preview = match ensemble {
        Some(e) if preview_enabled(tree, owned) => e
            .targets
            .iter()
            .zip(&e.bands)
            .map(|(&target, raw)| {
                let quantity = target.quantity();
                let m = tree.band_width(quantity, owned, basin_area_km2);
                PreviewLine {
                    target,
                    quantity,
                    width_multiplier: m,
                    raw: raw.clone(),
                    shown: raw.iter().map(|b| b.scaled(m)).collect(),
                }
            })
            .collect(),
        _ => Vec::new(),
    };
    Briefing {
        season: observation.season,
        year,
        statement: observation.qualitative,
        observation,
        preview,
        buildable_stations: tree.station_types(owned),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observe::ensemble::{EnsembleConfig, run, tests::history, tests::tree_basin};
    use crate::observe::observation::ObserveConfig;
    use crate::observe::stations::{Network, StationTypes};
    use crate::observe::truth::SeasonTruth;

    fn owned(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn shown_band_width_shrinks_monotonically_with_knowledge() {
        let tree = KnowledgeTree::default_tree();
        let basin = tree_basin(6);
        let h = history(6, 6);
        let e = run(
            &basin,
            &h,
            &[Target::Discharge(5)],
            &EnsembleConfig::new(30, 1, 91, 5),
        )
        .unwrap();
        let obs = Network::new(StationTypes::default_table())
            .observe(&SeasonTruth::default(), &ObserveConfig::new(1, 0));
        // Knowledge levels in the order a player would reach them.
        let steps = [
            vec![
                "anecdote",
                "stream_gauges",
                "lake_gauges",
                "nmhs",
                "rating_curves",
                "hydrological_model",
            ],
            vec![
                "anecdote",
                "stream_gauges",
                "lake_gauges",
                "nmhs",
                "rating_curves",
                "hydrological_model",
                "weather_stations",
                "wmo_exchange",
                "radiosonde",
                "nwp_ensemble",
                "flood_forecasting",
            ],
        ];
        let mut last = f64::MAX;
        for ids in steps {
            let b = build(obs.clone(), Some(&e), &tree, &owned(&ids), 2020, 100.0);
            let line = &b.preview[0];
            let w = line.shown[0].width90();
            assert!(w < last, "{w} !< {last}");
            assert!((w - line.raw[0].width90() * line.width_multiplier).abs() < 1e-9);
            last = w;
        }
        assert!(last > 0.0);
    }

    #[test]
    fn tier_zero_has_a_statement_and_no_preview() {
        let tree = KnowledgeTree::default_tree();
        let basin = tree_basin(4);
        let e = run(
            &basin,
            &history(4, 3),
            &[Target::BasinStorage],
            &EnsembleConfig::new(5, 1, 91, 1),
        )
        .unwrap();
        let mut net = Network::new(StationTypes::default_table());
        let obs = net.observe(&SeasonTruth::default(), &ObserveConfig::new(1, 0));
        let b = build(obs, Some(&e), &tree, &owned(&["anecdote"]), 1850, 100.0);
        assert!(b.statement.is_some() && b.preview.is_empty());
        assert!(b.buildable_stations.is_empty());
        assert!(!preview_enabled(
            &tree,
            &owned(&["anecdote", "rain_gauges"])
        ));
    }
}
