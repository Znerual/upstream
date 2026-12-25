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
    observation::{MissingReason, Observation, ObserveConfig, Reading, ReadingKind},
    stations::{Location, Measurand, Network, StationTypes},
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

/// What a planned station would tell about one quantity. Uncertainties are one sigma, relative to the value or, for temperatures
/// and the groundwater level, in the unit of the quantity ([`relative`]). The values themselves are not in it: who wants them has
/// to build the station.
#[derive(Clone, Debug, PartialEq)]
pub struct StationGain {
    pub measurand: Measurand,
    /// At the place of the station, or the middle one of all places of a wide-area product: today, `None` when nothing is known,
    /// and with the station, `None` when it cannot measure there.
    pub now: Option<f64>,
    pub with: Option<f64>,
    pub missing: Option<MissingReason>,
    /// The quantity was zero there in this season: a share of it says nothing.
    pub none: bool,
    /// Other places that get a first value, and those whose value becomes clearly more certain.
    pub first_values: usize,
    pub better: usize,
}

/// Whether the uncertainty of a quantity is given as a share of its value.
pub fn relative(m: Measurand) -> bool {
    !matches!(
        m,
        Measurand::Temperature | Measurand::WaterTemperature | Measurand::GroundwaterHead
    )
}

fn uncertainty(r: &Reading) -> Option<f64> {
    let value = r.value?;
    if !relative(r.measurand) {
        return Some(r.sigma);
    }
    (value.abs() > 0.0).then(|| r.sigma / value.abs())
}

/// Seasons a satellite may need for its next pass at most.
const LONGEST_WAIT: u64 = 16;
/// A value counts as more certain when its uncertainty falls below this share of the present one.
const CLEARLY: f64 = 0.9;

impl Knowledge {
    /// What one more station would add to the observation of the season `truth`. Changes nothing.
    pub fn station_gain(
        &self,
        truth: &SeasonTruth,
        type_id: &str,
        location: Location,
        reference: Option<f64>,
    ) -> Result<Vec<StationGain>, String> {
        let mut old = self.network.clone();
        for t in old.types.types.values_mut() {
            t.failure_prob = 0.0;
        }
        let mut new = old.clone();
        let id = new.add(type_id, location, reference)?;
        let channels: Vec<Measurand> = new
            .types
            .get(type_id)
            .map(|t| t.channels.iter().map(|c| c.measurand).collect())
            .unwrap_or_default();
        let mut season = self.season.saturating_sub(1);
        let last = season + LONGEST_WAIT;
        // The season of the first pass, for products that do not come every season.
        let (before, after) = loop {
            let cfg = ObserveConfig::new(self.seed, season);
            let after = new.clone().observe(truth, &cfg);
            let waits = after.readings.iter().any(|r| {
                r.station == Some(id) && r.kind == ReadingKind::Missing(MissingReason::NoOverpass)
            });
            if !waits || season == last {
                break (old.clone().observe(truth, &cfg), after);
            }
            season += 1;
        };
        let known = |o: &Observation, m: Measurand| {
            let mut best: std::collections::BTreeMap<Option<usize>, f64> = Default::default();
            for r in o.readings.iter().filter(|r| r.measurand == m) {
                let place = match r.location {
                    Location::Unit(i) => Some(i),
                    Location::Basin => None,
                };
                if let Some(u) = uncertainty(r) {
                    let b = best.entry(place).or_insert(u);
                    *b = b.min(u);
                }
            }
            best
        };
        let middle = |mut v: Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v.get(v.len() / 2).copied()
        };
        Ok(channels
            .into_iter()
            .map(|m| {
                let own = |r: &&Reading| r.measurand == m && r.station == Some(id);
                let with = middle(
                    after
                        .readings
                        .iter()
                        .filter(own)
                        .filter_map(uncertainty)
                        .collect(),
                );
                let missing = after
                    .readings
                    .iter()
                    .filter(own)
                    .find_map(|r| match r.kind {
                        ReadingKind::Missing(why) if with.is_none() => Some(why),
                        _ => None,
                    });
                let none =
                    with.is_none() && after.readings.iter().filter(own).any(|r| r.value.is_some());
                let (a, b) = (known(&before, m), known(&after, m));
                let here = match location {
                    Location::Unit(i) => Some(i),
                    Location::Basin => None,
                };
                let now = match location {
                    Location::Unit(i) => a.get(&Some(i)).or_else(|| a.get(&None)).copied(),
                    Location::Basin => middle(a.values().copied().collect()),
                };
                let others = b
                    .iter()
                    .filter(|(place, _)| here.is_none() || **place != here);
                let (mut first_values, mut better) = (0, 0);
                for (place, u) in others {
                    match a.get(place) {
                        None => first_values += 1,
                        Some(old) if *u < CLEARLY * old => better += 1,
                        Some(_) => {}
                    }
                }
                StationGain {
                    measurand: m,
                    now,
                    with,
                    missing,
                    none,
                    first_values,
                    better,
                }
            })
            .collect())
    }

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
        self.network.open().map(|s| s.type_id.clone()).collect()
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

    fn truth() -> SeasonTruth {
        SeasonTruth {
            days: 91,
            discharge_m3s: vec![1.0, 2.5, 3.0, 4.5],
            area_km2: vec![100.0; 4],
            upstream_area_km2: vec![100.0, 200.0, 300.0, 400.0],
            downstream: vec![Some(1), Some(2), Some(3), None],
            waterbody_storage_m3: vec![None, None, Some(5.0e6), None],
            precipitation_mm: vec![300.0; 4],
            temperature_c: vec![8.0; 4],
            ..SeasonTruth::default()
        }
    }

    /// Id of a type at a unit that measures the river flow.
    fn gauge(k: &Knowledge) -> String {
        let measures = |t: &&upstream_sim::observe::stations::StationType| {
            !t.wide_area
                && t.min_area_km2 == 0.0
                && t.channels
                    .iter()
                    .any(|c| c.measurand == Measurand::Discharge)
        };
        k.network
            .types
            .types
            .values()
            .find(measures)
            .unwrap()
            .id
            .clone()
    }

    #[test]
    fn a_station_makes_its_place_certain_and_the_others_less_uncertain() {
        let mut k = Knowledge::new(7);
        let id = gauge(&k);
        let flow = |k: &Knowledge, unit| {
            let all = k
                .station_gain(&truth(), &id, Location::Unit(unit), Some(1.0))
                .unwrap();
            all.into_iter()
                .find(|g| g.measurand == Measurand::Discharge)
                .unwrap()
        };
        let first = flow(&k, 0);
        assert_eq!(
            (first.now, first.first_values, first.better),
            (None, 3, 0),
            "{first:?}"
        );
        assert!(first.with.unwrap() < 0.5);
        k.network.add(&id, Location::Unit(0), Some(1.0)).unwrap();
        let before = format!("{:?}", k.network);
        let second = flow(&k, 3);
        assert!(second.with.unwrap() < second.now.unwrap(), "{second:?}");
        assert_eq!(second.first_values, 0);
        assert_eq!(
            before,
            format!("{:?}", k.network),
            "the network is as it was"
        );
    }

    #[test]
    fn a_lake_gauge_without_a_lake_says_so() {
        let k = Knowledge::new(7);
        let lake = |t: &&upstream_sim::observe::stations::StationType| {
            !t.wide_area
                && t.channels
                    .iter()
                    .any(|c| c.measurand == Measurand::WaterbodyStorage)
        };
        let id = k
            .network
            .types
            .types
            .values()
            .find(lake)
            .unwrap()
            .id
            .clone();
        let at = |unit| {
            k.station_gain(&truth(), &id, Location::Unit(unit), None)
                .unwrap()[0]
                .clone()
        };
        assert_eq!(
            (at(0).with, at(0).missing),
            (None, Some(MissingReason::NotPresent))
        );
        assert!(at(2).with.is_some());
    }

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
