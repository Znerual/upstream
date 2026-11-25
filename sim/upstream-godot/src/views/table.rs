//! The view table (`regions/common/views.toml`) and level resolution.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use upstream_sim::observe::{
    Quantity,
    knowledge::KnowledgeTree,
    stations::{Measurand, StationTypes},
};

/// Where the values of a level come from.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// What one sees from the ground; no numbers.
    #[default]
    Visible,
    /// Data of the region (geology).
    Static,
    /// A statement about the whole basin.
    Qualitative,
    /// Measured readings, estimated elsewhere from the observation.
    Stations,
    /// Measured where stations stand, a model estimate (with the uncertainty of the owned
    /// knowledge) elsewhere.
    Model,
}

/// Spatial resolution of a level.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    /// One statement for the basin.
    Basin,
    /// One value per unit catchment.
    #[default]
    Unit,
    /// One value per display cell.
    Display,
}

/// One detail level of a view.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Level {
    pub level: u8,
    pub name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub source: Source,
    #[serde(default)]
    pub resolution: Resolution,
    /// All of these knowledge nodes must be owned.
    #[serde(default)]
    pub nodes: Vec<String>,
    /// At least one of these must be owned (empty: no constraint).
    #[serde(default)]
    pub nodes_any: Vec<String>,
    /// At least one station of these types must stand in the network (empty: none needed).
    #[serde(default)]
    pub stations_any: Vec<String>,
    /// Extra factor on the model uncertainty.
    #[serde(default = "one")]
    pub sigma_factor: f64,
}

fn one() -> f64 {
    1.0
}

/// One view of the map.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct View {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// `observe` measurand whose readings the view shows.
    pub measurand: Option<String>,
    /// Band quantity of the knowledge tree for model levels.
    pub quantity: Option<String>,
    #[serde(default)]
    pub transform: Transform,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub range: Option<[f64; 2]>,
    /// Linear views only: the top of the colour range (and of the legend) rises to a round
    /// value above the highest unit value shown when the data exceed `range`.
    #[serde(default)]
    pub range_follows_data: bool,
    #[serde(default)]
    pub scale: Scale,
    #[serde(default)]
    pub ramp: Vec<String>,
    #[serde(default)]
    pub categorical: bool,
    #[serde(default)]
    pub prior_rel_sigma: f64,
    #[serde(default)]
    pub prior_abs_sigma: f64,
    pub interpolate: Option<String>,
    #[serde(default, rename = "level")]
    pub levels: Vec<Level>,
}

/// Transformation of the reading before display.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Transform {
    #[default]
    None,
    /// Unit mean ground elevation minus the reading (groundwater head to depth).
    DepthBelowGround,
}

/// Legend scale.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scale {
    #[default]
    Linear,
    Log,
}

/// A station of a development preset.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PresetStation {
    #[serde(rename = "type")]
    pub type_id: String,
    pub at: String,
}

/// A development preset: nodes granted and stations placed.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Preset {
    #[serde(default)]
    pub nodes: Vec<String>,
    #[serde(default)]
    pub stations: Vec<PresetStation>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct Dev {
    #[serde(default)]
    preset: BTreeMap<String, Preset>,
}

/// The views of the game.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ViewTable {
    #[serde(rename = "view")]
    pub views: Vec<View>,
    #[serde(default)]
    dev: Dev,
}

/// Result of resolving a view against the player's knowledge.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelStatus {
    /// Level in force, 0 if locked.
    pub level: u8,
    /// Highest level the table defines.
    pub max_level: u8,
    /// What is missing for the next level (or for level 1 when locked); empty at the top.
    pub needs: String,
}

/// The default table of `regions/common/views.toml`.
const DEFAULT_TABLE: &str = include_str!("../../../../regions/common/views.toml");

impl ViewTable {
    /// The embedded default table.
    pub fn default_table() -> Self {
        Self::from_toml(DEFAULT_TABLE).expect("regions/common/views.toml is valid")
    }

    /// Parses a table; the caller validates it against the tree and station types with
    /// [`ViewTable::validate`].
    pub fn from_toml(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("views table: {e}"))
    }

    pub fn view(&self, id: &str) -> Option<&View> {
        self.views.iter().find(|v| v.id == id)
    }

    /// Development preset by name.
    pub fn preset(&self, name: &str) -> Option<&Preset> {
        self.dev.preset.get(name)
    }

    /// Checks ids, ordering and measurands against the knowledge tree and the station
    /// types.
    pub fn validate(&self, tree: &KnowledgeTree, types: &StationTypes) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for v in &self.views {
            if !seen.insert(&v.id) {
                return Err(format!("duplicate view '{}'", v.id));
            }
            if let Some(m) = &v.measurand {
                Measurand::parse(m).map_err(|e| format!("view '{}': {e}", v.id))?;
            }
            if let Some(q) = &v.quantity {
                Quantity::parse(q).map_err(|e| format!("view '{}': {e}", v.id))?;
            }
            if v.levels.is_empty() {
                return Err(format!("view '{}' has no level", v.id));
            }
            let mut previous = 0;
            for l in &v.levels {
                if l.level != previous + 1 {
                    return Err(format!(
                        "view '{}': levels must run 1, 2, ... (found {} after {previous})",
                        v.id, l.level
                    ));
                }
                previous = l.level;
                for n in l.nodes.iter().chain(&l.nodes_any) {
                    if tree.node(n).is_none() {
                        return Err(format!("view '{}': unknown node '{n}'", v.id));
                    }
                }
                for s in &l.stations_any {
                    if types.get(s).is_none() {
                        return Err(format!("view '{}': unknown station type '{s}'", v.id));
                    }
                }
                if l.source == Source::Stations && v.measurand.is_none() {
                    return Err(format!("view '{}': station level without measurand", v.id));
                }
                if l.source == Source::Model && (v.measurand.is_none() || v.quantity.is_none()) {
                    return Err(format!(
                        "view '{}': model level needs measurand and quantity",
                        v.id
                    ));
                }
            }
        }
        for (name, p) in &self.dev.preset {
            for n in &p.nodes {
                if tree.node(n).is_none() {
                    return Err(format!("preset '{name}': unknown node '{n}'"));
                }
            }
            for s in &p.stations {
                if types.get(&s.type_id).is_none() {
                    return Err(format!(
                        "preset '{name}': unknown station type '{}'",
                        s.type_id
                    ));
                }
            }
        }
        Ok(())
    }
}

impl Level {
    /// Whether the owned nodes and the stations of the network meet the level.
    /// `station_types` are the type ids of the stations that stand in the network.
    pub fn met(&self, owned: &BTreeSet<String>, station_types: &BTreeSet<String>) -> bool {
        self.nodes.iter().all(|n| owned.contains(n))
            && (self.nodes_any.is_empty() || self.nodes_any.iter().any(|n| owned.contains(n)))
            && (self.stations_any.is_empty()
                || self.stations_any.iter().any(|s| station_types.contains(s)))
    }

    /// Text of what is missing ("needs: ..."), empty when the level is met. Names come from
    /// the knowledge tree and the station types.
    pub fn missing(
        &self,
        owned: &BTreeSet<String>,
        station_types: &BTreeSet<String>,
        tree: &KnowledgeTree,
        types: &StationTypes,
    ) -> String {
        let mut parts: Vec<String> = Vec::new();
        for n in self.nodes.iter().filter(|n| !owned.contains(*n)) {
            parts.push(tree.node(n).map_or(n.clone(), |x| x.name.clone()));
        }
        if !self.nodes_any.is_empty() && !self.nodes_any.iter().any(|n| owned.contains(n)) {
            let names: Vec<String> = self
                .nodes_any
                .iter()
                .map(|n| tree.node(n).map_or(n.clone(), |x| x.name.clone()))
                .collect();
            parts.push(names.join(" or "));
        }
        if !self.stations_any.is_empty()
            && !self.stations_any.iter().any(|s| station_types.contains(s))
        {
            let names: Vec<String> = self
                .stations_any
                .iter()
                .map(|s| types.get(s).map_or(s.clone(), |x| x.name.clone()))
                .collect();
            parts.push(format!("a station: {}", names.join(" or ")));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("needs: {}", parts.join(", "))
        }
    }
}

impl View {
    /// The level in force: the highest whose requirements are met.
    pub fn resolve(
        &self,
        owned: &BTreeSet<String>,
        station_types: &BTreeSet<String>,
        tree: &KnowledgeTree,
        types: &StationTypes,
    ) -> LevelStatus {
        let level = self
            .levels
            .iter()
            .rev()
            .find(|l| l.met(owned, station_types))
            .map_or(0, |l| l.level);
        let max_level = self.levels.last().map_or(0, |l| l.level);
        let needs = self
            .levels
            .iter()
            .find(|l| l.level == level + 1)
            .map(|l| l.missing(owned, station_types, tree, types))
            .unwrap_or_default();
        LevelStatus {
            level,
            max_level,
            needs,
        }
    }

    /// The definition of a level in force (`None` when locked).
    pub fn level_def(&self, level: u8) -> Option<&Level> {
        self.levels.iter().find(|l| l.level == level)
    }

    pub fn measurand_parsed(&self) -> Option<Measurand> {
        self.measurand
            .as_deref()
            .and_then(|m| Measurand::parse(m).ok())
    }

    pub fn quantity_parsed(&self) -> Option<Quantity> {
        self.quantity
            .as_deref()
            .and_then(|m| Quantity::parse(m).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    fn fixtures() -> (ViewTable, KnowledgeTree, StationTypes) {
        (
            ViewTable::default_table(),
            KnowledgeTree::default_tree(),
            StationTypes::default_table(),
        )
    }

    #[test]
    fn default_table_is_valid() {
        let (table, tree, types) = fixtures();
        table.validate(&tree, &types).unwrap();
        for id in [
            "terrain",
            "rivers",
            "snow",
            "soil",
            "geology",
            "groundwater",
            "lakes",
            "springs",
            "quality",
        ] {
            assert!(table.view(id).is_some(), "view {id}");
        }
        assert!(table.preset("groundwater_full").is_some());
    }

    #[test]
    fn invalid_tables_are_rejected() {
        let (table, tree, types) = fixtures();
        let mut bad = table.clone();
        bad.views[1].levels[0].nodes = vec!["no_such_node".into()];
        assert!(bad.validate(&tree, &types).is_err());
        let mut bad = table.clone();
        bad.views[1].levels[1].stations_any = vec!["no_such_station".into()];
        assert!(bad.validate(&tree, &types).is_err());
        let mut bad = table.clone();
        bad.views[1].levels[1].level = 5;
        assert!(bad.validate(&tree, &types).is_err());
        let mut bad = table;
        bad.views[1].measurand = Some("bogus".into());
        assert!(bad.validate(&tree, &types).is_err());
    }

    #[test]
    fn groundwater_levels_follow_nodes_and_stations() {
        let (table, tree, types) = fixtures();
        let gw = table.view("groundwater").unwrap();
        let none = BTreeSet::new();
        // The qualitative statement needs nothing.
        let s = gw.resolve(&none, &none, &tree, &types);
        assert_eq!((s.level, s.max_level), (1, 4));
        assert!(
            s.needs.contains("Groundwater monitoring wells"),
            "{}",
            s.needs
        );
        // The node without a well in the network is not enough.
        let s = gw.resolve(&owned(&["groundwater_wells"]), &none, &tree, &types);
        assert_eq!(s.level, 1);
        assert!(
            s.needs.contains("Groundwater monitoring well"),
            "{}",
            s.needs
        );
        // Node and well: level 2.
        let wells = owned(&["groundwater_well"]);
        let s = gw.resolve(&owned(&["groundwater_wells"]), &wells, &tree, &types);
        assert_eq!(s.level, 2);
        assert!(s.needs.contains("Hydrological model"), "{}", s.needs);
        // The model node alone gives the unit field, with or without wells.
        let s = gw.resolve(&owned(&["hydrological_model"]), &none, &tree, &types);
        assert_eq!(s.level, 3);
        // Fine resolution needs the characterisation nodes and a well.
        let full = owned(&["hydrological_model", "pumping_tests", "geophysics"]);
        assert_eq!(gw.resolve(&full, &none, &tree, &types).level, 3);
        let s = gw.resolve(&full, &wells, &tree, &types);
        assert_eq!((s.level, s.needs.as_str()), (4, ""));
    }

    #[test]
    fn locked_views_say_what_is_needed() {
        let (table, tree, types) = fixtures();
        let none = BTreeSet::new();
        let geology = table.view("geology").unwrap();
        let s = geology.resolve(&none, &none, &tree, &types);
        assert_eq!(s.level, 0);
        assert_eq!(s.needs, "needs: National hydromet service");
        let soil = table.view("soil").unwrap();
        let s = soil.resolve(&none, &none, &tree, &types);
        assert_eq!(s.level, 0);
        assert!(s.needs.starts_with("needs: a station: "), "{}", s.needs);
        // Lakes are visible without anything.
        assert_eq!(
            table
                .view("lakes")
                .unwrap()
                .resolve(&none, &none, &tree, &types)
                .level,
            1
        );
        assert_eq!(
            table
                .view("terrain")
                .unwrap()
                .resolve(&none, &none, &tree, &types)
                .level,
            1
        );
    }

    #[test]
    fn lakes_values_need_a_gauge_or_altimetry() {
        let (table, tree, types) = fixtures();
        let lakes = table.view("lakes").unwrap();
        let none = BTreeSet::new();
        assert_eq!(
            lakes
                .resolve(&none, &owned(&["lake_level_gauge"]), &tree, &types)
                .level,
            2
        );
        assert_eq!(
            lakes
                .resolve(&none, &owned(&["swot_satellite"]), &tree, &types)
                .level,
            2
        );
        assert_eq!(
            lakes
                .resolve(&none, &owned(&["rain_gauge"]), &tree, &types)
                .level,
            1
        );
    }
}
