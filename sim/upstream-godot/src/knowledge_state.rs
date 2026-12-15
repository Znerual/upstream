//! What the player knows and has built for observation: the owned knowledge nodes, the
//! monitoring network and the observation of the last season.
//!
//! [`Knowledge`] is held by the game ([`crate::game::Game::knowledge`]) and is the interface
//! for the player-actions side: research purchases call [`Knowledge::grant_node`], monitoring
//! buildings call [`Knowledge::add_station`] (or `network.set_type` and `network.maintain`
//! through the public field). The map views ([`crate::views`]) read it. After every
//! simulated season the game calls [`Knowledge::observe`] with the season's true state; the
//! true state itself is not kept here.
//!
//! The tree and station tables are the region-independent defaults of
//! `regions/common/`; [`Knowledge::with_tables`] takes others.

use std::collections::BTreeSet;

use upstream_sim::observe::{
    knowledge::KnowledgeTree,
    observation::{Observation, ObserveConfig},
    stations::{Location, Network, StationTypes},
    truth::SeasonTruth,
};

use crate::views::table::Preset;

/// Node every player starts with: tier 0, anecdote and expert opinion.
pub const START_NODE: &str = "anecdote";

/// Run seed when none is given.
pub const DEFAULT_SEED: u64 = 1;

/// Owned nodes, monitoring network and last observation.
#[derive(Clone, Debug)]
pub struct Knowledge {
    pub tree: KnowledgeTree,
    owned: BTreeSet<String>,
    pub network: Network,
    /// Seed of the run; every random draw of the observation derives from it.
    pub seed: u64,
    /// Number of seasons observed so far (the season index of the next observation).
    pub season: u64,
    /// Observation of the last simulated season, `None` before the first.
    pub observation: Option<Observation>,
}

impl Knowledge {
    /// Default tables, the start node, an empty network.
    pub fn new(seed: u64) -> Self {
        Self::with_tables(
            KnowledgeTree::default_tree(),
            StationTypes::default_table(),
            seed,
        )
    }

    pub fn with_tables(tree: KnowledgeTree, types: StationTypes, seed: u64) -> Self {
        let mut k = Self {
            tree,
            owned: BTreeSet::new(),
            network: Network::new(types),
            seed,
            season: 0,
            observation: None,
        };
        if k.tree.node(START_NODE).is_some() {
            k.owned.insert(START_NODE.to_string());
        }
        k
    }

    /// Adds a node to the owned set without checking prerequisites, year or cost (the
    /// research queue does that with `KnowledgeTree::can_start`). Errors on an unknown id.
    pub fn grant_node(&mut self, id: &str) -> Result<(), String> {
        if self.tree.node(id).is_none() {
            return Err(format!("unknown knowledge node '{id}'"));
        }
        self.owned.insert(id.to_string());
        Ok(())
    }

    /// Ids of the owned nodes, sorted.
    pub fn owned_nodes(&self) -> Vec<String> {
        self.owned.iter().cloned().collect()
    }

    /// The owned set, for `KnowledgeTree` calls such as `band_width` and `can_start`.
    pub fn owned(&self) -> &BTreeSet<String> {
        &self.owned
    }

    pub fn owns(&self, id: &str) -> bool {
        self.owned.contains(id)
    }

    /// Station types the owned nodes unlock.
    pub fn unlocked_station_types(&self) -> BTreeSet<String> {
        self.tree.station_types(&self.owned)
    }

    /// Adds a station and returns its id. The type must be unlocked by an owned node.
    /// Wide-area types stand at `Location::Basin`, others at a unit.
    pub fn add_station(
        &mut self,
        type_id: &str,
        location: Location,
        reference: Option<f64>,
    ) -> Result<usize, String> {
        if !self.unlocked_station_types().contains(type_id) {
            return Err(format!(
                "station type '{type_id}' is not unlocked by the owned knowledge nodes"
            ));
        }
        self.network.add(type_id, location, reference)
    }

    /// Station type ids that stand in the network.
    pub fn station_types_present(&self) -> BTreeSet<String> {
        self.network
            .stations
            .iter()
            .map(|s| s.type_id.clone())
            .collect()
    }

    /// Observes a simulated season: stores the observation and ages the network.
    pub fn observe(&mut self, truth: &SeasonTruth) {
        let cfg = ObserveConfig::new(self.seed, self.season);
        self.observation = Some(self.network.observe(truth, &cfg));
        self.season += 1;
    }

    /// Development setup: grants the nodes of a preset and places its stations. `units` is
    /// the unit count and `outlet` the outlet unit. Returns the ids of the new stations.
    pub fn apply_preset(
        &mut self,
        preset: &Preset,
        units: usize,
        outlet: usize,
    ) -> Result<Vec<usize>, String> {
        for n in &preset.nodes {
            self.grant_node(n)?;
        }
        let mut ids = Vec::new();
        for s in &preset.stations {
            let wide = self
                .network
                .types
                .get(&s.type_id)
                .ok_or_else(|| format!("unknown station type '{}'", s.type_id))?
                .wide_area;
            if wide {
                ids.push(self.add_station(&s.type_id, Location::Basin, None)?);
                continue;
            }
            for u in placement(&s.at, units, outlet)? {
                ids.push(self.add_station(&s.type_id, Location::Unit(u), None)?);
            }
        }
        Ok(ids)
    }
}

/// Units of a preset placement: `outlet`, `basin` (no unit), or `spread:N`, N units spread
/// evenly over the unit list (never the outlet twice).
pub fn placement(at: &str, units: usize, outlet: usize) -> Result<Vec<usize>, String> {
    match at {
        "outlet" => Ok(vec![outlet]),
        "basin" => Ok(Vec::new()),
        _ => {
            let n: usize = at
                .strip_prefix("spread:")
                .and_then(|n| n.parse().ok())
                .ok_or_else(|| format!("bad placement '{at}'"))?;
            let n = n.min(units);
            let mut out: Vec<usize> = (0..n).map(|k| (2 * k + 1) * units / (2 * n)).collect();
            out.dedup();
            Ok(out)
        }
    }
}

upstream_sim::snapshot! { Knowledge {
    saved {
        owned: BTreeSet<String>,
        seed: u64,
        season: u64,
        observation: Option<Observation>,
    }
    nested { network: Network }
    fixed { tree }
} }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::table::ViewTable;

    #[test]
    fn starts_with_the_anecdote_node_and_no_stations() {
        let k = Knowledge::new(7);
        assert_eq!(k.owned_nodes(), vec!["anecdote".to_string()]);
        assert!(k.network.is_empty());
        assert!(k.observation.is_none());
    }

    #[test]
    fn stations_need_an_unlocking_node() {
        let mut k = Knowledge::new(1);
        assert!(
            k.add_station("groundwater_well", Location::Unit(2), None)
                .is_err()
        );
        assert!(k.grant_node("no_such_node").is_err());
        k.grant_node("groundwater_wells").unwrap();
        let id = k
            .add_station("groundwater_well", Location::Unit(2), None)
            .unwrap();
        assert_eq!(id, 0);
        assert!(k.station_types_present().contains("groundwater_well"));
        // Wide-area types stand at the basin.
        k.grant_node("soil_moisture_satellite").unwrap();
        assert!(
            k.add_station("soil_moisture_satellite", Location::Unit(0), None)
                .is_err()
        );
        assert!(
            k.add_station("soil_moisture_satellite", Location::Basin, None)
                .is_ok()
        );
    }

    #[test]
    fn placements_are_spread_and_deterministic() {
        assert_eq!(placement("outlet", 23, 0).unwrap(), vec![0]);
        assert_eq!(placement("basin", 23, 0).unwrap(), Vec::<usize>::new());
        assert_eq!(placement("spread:3", 24, 0).unwrap(), vec![4, 12, 20]);
        assert_eq!(placement("spread:99", 3, 0).unwrap().len(), 3);
        assert!(placement("somewhere", 3, 0).is_err());
    }

    #[test]
    fn presets_grant_nodes_and_place_stations() {
        let table = ViewTable::default_table();
        let mut k = Knowledge::new(1);
        let ids = k
            .apply_preset(table.preset("groundwater_full").unwrap(), 23, 0)
            .unwrap();
        assert_eq!(ids.len(), 3);
        assert!(k.owns("pumping_tests") && k.owns("hydrological_model"));
        assert_eq!(k.network.stations.len(), 3);
        let all = table.preset("all").unwrap();
        k.apply_preset(all, 23, 0).unwrap();
        assert!(
            k.station_types_present()
                .contains("soil_moisture_satellite")
        );
    }
}
