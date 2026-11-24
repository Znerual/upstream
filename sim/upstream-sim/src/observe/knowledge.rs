//! The knowledge tree as data (`regions/common/knowledge_tree.toml`).
//!
//! Nodes have prerequisites, a real-world earliest year, a cost, a build time, unlocks and
//! band multipliers per [`Quantity`]. The combined band width of a quantity is the product
//! of the multipliers of all owned nodes, never below the floor (0.15 in the research file,
//! `docs/research/knowledge-tree.md` section 5): no knowledge level is perfect.

use super::{Quantity, Status, get_num, get_str, get_strs, get_tables};
use std::collections::{BTreeMap, BTreeSet};

/// Effect of a node on the preview band of one quantity.
#[derive(Clone, Debug, PartialEq)]
pub struct BandEffect {
    pub quantity: Quantity,
    /// Width multiplier (below 1 narrows the band).
    pub multiplier: f64,
    /// The effect applies only to basins of at least this area, km2 (0 = always).
    pub min_area_km2: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    /// Number in docs/research/knowledge-tree.md.
    pub number: u32,
    pub name: String,
    pub tier: u32,
    /// All of these are required.
    pub prereq: Vec<String>,
    /// At least one of these is required (empty: no constraint).
    pub prereq_any: Vec<String>,
    /// First real year of the technology; the node is not available before.
    pub earliest_year: i32,
    /// Budget units (one unit is a season of a small ministry's discretionary budget).
    pub cost_units: f64,
    /// Seasons from start of research or construction until the node works.
    pub build_turns: u32,
    /// `station:<type id>` and `feature:<tag>` strings.
    pub unlocks: Vec<String>,
    pub bands: Vec<BandEffect>,
    pub status: Status,
    pub source: String,
}

/// Why a node cannot be started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocked {
    UnknownNode,
    AlreadyOwned,
    /// The technology does not exist yet in the game year.
    TooEarly {
        earliest_year: i32,
    },
    MissingPrerequisite(String),
    /// None of the alternative prerequisites is owned.
    MissingAnyOf(Vec<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct KnowledgeTree {
    pub nodes: Vec<Node>,
    /// Lower bound of every combined band width.
    pub band_floor: f64,
    /// Player-facing name of every tier, by tier number (`[tree] tier_names`; may be shorter
    /// than the number of tiers).
    pub tier_names: Vec<String>,
    /// Player-facing description of the feature tags the game implements (`[features]`, keyed
    /// by the tag without the `feature:` prefix). Tags without an entry are design placeholders
    /// and are not shown to the player.
    pub features: BTreeMap<String, String>,
    index: BTreeMap<String, usize>,
}

impl KnowledgeTree {
    /// The default tree, `regions/common/knowledge_tree.toml`.
    pub fn default_tree() -> Self {
        Self::from_toml(include_str!(
            "../../../../regions/common/knowledge_tree.toml"
        ))
        .expect("regions/common/knowledge_tree.toml is valid")
    }

    pub fn from_toml(text: &str) -> Result<Self, String> {
        let doc: toml::Table = text.parse().map_err(|e| format!("knowledge tree: {e}"))?;
        let head = doc.get("tree").and_then(toml::Value::as_table);
        let band_floor = head.map_or(Ok(0.15), |t| get_num(t, "band_floor", 0.15))?;
        let tier_names = head.map_or(Ok(Vec::new()), |t| get_strs(t, "tier_names"))?;
        let mut features = BTreeMap::new();
        if let Some(t) = doc.get("features") {
            let t = t.as_table().ok_or("'features' must be a table")?;
            for (tag, text) in t {
                let text = text
                    .as_str()
                    .ok_or_else(|| format!("feature '{tag}': text must be a string"))?;
                features.insert(tag.clone(), text.to_string());
            }
        }
        let mut nodes = Vec::new();
        for t in get_tables(&doc, "node")? {
            let id = get_str(t, "id")?.to_string();
            let ctx = |e: String| format!("node '{id}': {e}");
            let mut bands = Vec::new();
            for b in get_tables(t, "band").map_err(ctx)? {
                let multiplier = get_num(b, "multiplier", f64::NAN).map_err(ctx)?;
                if !(multiplier > 0.0 && multiplier <= 1.5) {
                    return Err(ctx(format!("band multiplier {multiplier} out of range")));
                }
                bands.push(BandEffect {
                    quantity: Quantity::parse(get_str(b, "quantity").map_err(ctx)?).map_err(ctx)?,
                    multiplier,
                    min_area_km2: get_num(b, "min_area_km2", 0.0).map_err(ctx)?,
                });
            }
            nodes.push(Node {
                number: get_num(t, "number", f64::NAN).map_err(ctx)? as u32,
                name: get_str(t, "name").map_err(ctx)?.to_string(),
                tier: get_num(t, "tier", 0.0).map_err(ctx)? as u32,
                prereq: get_strs(t, "prereq").map_err(ctx)?,
                prereq_any: get_strs(t, "prereq_any").map_err(ctx)?,
                earliest_year: get_num(t, "earliest_year", f64::NAN).map_err(ctx)? as i32,
                cost_units: get_num(t, "cost_units", 0.0).map_err(ctx)?,
                build_turns: get_num(t, "build_turns", 0.0).map_err(ctx)? as u32,
                unlocks: get_strs(t, "unlocks").map_err(ctx)?,
                bands,
                status: Status::parse(get_str(t, "status").map_err(ctx)?).map_err(ctx)?,
                source: get_str(t, "source").map_err(ctx)?.to_string(),
                id,
            });
        }
        let mut index = BTreeMap::new();
        for (i, n) in nodes.iter().enumerate() {
            if index.insert(n.id.clone(), i).is_some() {
                return Err(format!("duplicate node '{}'", n.id));
            }
        }
        for n in &nodes {
            for p in n.prereq.iter().chain(&n.prereq_any) {
                if !index.contains_key(p) {
                    return Err(format!("node '{}': unknown prerequisite '{p}'", n.id));
                }
            }
        }
        let tree = Self {
            nodes,
            band_floor,
            tier_names,
            features,
            index,
        };
        tree.check_acyclic()?;
        Ok(tree)
    }

    fn check_acyclic(&self) -> Result<(), String> {
        let mut done: BTreeSet<&str> = BTreeSet::new();
        loop {
            let before = done.len();
            for n in &self.nodes {
                if !done.contains(n.id.as_str())
                    && n.prereq
                        .iter()
                        .chain(&n.prereq_any)
                        .all(|p| done.contains(p.as_str()))
                {
                    done.insert(&n.id);
                }
            }
            if done.len() == self.nodes.len() {
                return Ok(());
            }
            if done.len() == before {
                return Err("prerequisites contain a cycle".into());
            }
        }
    }

    /// Player-facing name of a tier ("Tier N" when the table names none).
    pub fn tier_name(&self, tier: u32) -> String {
        self.tier_names
            .get(tier as usize)
            .cloned()
            .unwrap_or_else(|| format!("Tier {tier}"))
    }

    /// Player-facing text of an unlock string `feature:<tag>`; `None` for other unlocks and
    /// for tags without a description.
    pub fn feature_text(&self, unlock: &str) -> Option<&str> {
        let tag = unlock.strip_prefix("feature:")?;
        self.features.get(tag).map(String::as_str)
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.index.get(id).map(|&i| &self.nodes[i])
    }

    /// Whether `id` may be started in `year` with the nodes in `owned`.
    pub fn can_start(&self, id: &str, year: i32, owned: &BTreeSet<String>) -> Result<(), Blocked> {
        let n = self.node(id).ok_or(Blocked::UnknownNode)?;
        if owned.contains(id) {
            return Err(Blocked::AlreadyOwned);
        }
        if year < n.earliest_year {
            return Err(Blocked::TooEarly {
                earliest_year: n.earliest_year,
            });
        }
        if let Some(p) = n.prereq.iter().find(|p| !owned.contains(*p)) {
            return Err(Blocked::MissingPrerequisite(p.clone()));
        }
        if !n.prereq_any.is_empty() && !n.prereq_any.iter().any(|p| owned.contains(p)) {
            return Err(Blocked::MissingAnyOf(n.prereq_any.clone()));
        }
        Ok(())
    }

    /// Nodes that can be started now.
    pub fn available(&self, year: i32, owned: &BTreeSet<String>) -> Vec<&Node> {
        self.nodes
            .iter()
            .filter(|n| self.can_start(&n.id, year, owned).is_ok())
            .collect()
    }

    /// All unlock strings of the owned nodes.
    pub fn unlocks(&self, owned: &BTreeSet<String>) -> BTreeSet<String> {
        owned
            .iter()
            .filter_map(|id| self.node(id))
            .flat_map(|n| n.unlocks.iter().cloned())
            .collect()
    }

    /// Station type ids the owned nodes allow to build.
    pub fn station_types(&self, owned: &BTreeSet<String>) -> BTreeSet<String> {
        self.unlocks(owned)
            .iter()
            .filter_map(|u| u.strip_prefix("station:").map(str::to_string))
            .collect()
    }

    /// Whether the briefing shows numbers: any owned node above tier 0.
    pub fn shows_numbers(&self, owned: &BTreeSet<String>) -> bool {
        owned
            .iter()
            .filter_map(|id| self.node(id))
            .any(|n| n.tier >= 1)
    }

    /// Combined band width multiplier of `quantity`: the product of the multipliers of the
    /// owned nodes (those with an area limit only for basins of `basin_area_km2` or more),
    /// not below the floor.
    pub fn band_width(
        &self,
        quantity: Quantity,
        owned: &BTreeSet<String>,
        basin_area_km2: f64,
    ) -> f64 {
        let product: f64 = owned
            .iter()
            .filter_map(|id| self.node(id))
            .flat_map(|n| &n.bands)
            .filter(|b| b.quantity == quantity && basin_area_km2 >= b.min_area_km2)
            .map(|b| b.multiplier)
            .product();
        product.max(self.band_floor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn default_tree_loads_with_33_nodes() {
        let t = KnowledgeTree::default_tree();
        assert_eq!(t.nodes.len(), 33);
        assert_eq!(t.band_floor, 0.15);
        for n in &t.nodes {
            assert!(!n.source.is_empty());
            for u in &n.unlocks {
                if let Some(s) = u.strip_prefix("station:") {
                    assert!(
                        crate::observe::stations::StationTypes::default_table()
                            .get(s)
                            .is_some(),
                        "{} unlocks unknown station {s}",
                        n.id
                    );
                }
            }
        }
        // Every station type is unlocked by some node.
        let all = owned(&t.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>());
        let unlocked = t.station_types(&all);
        for id in crate::observe::stations::StationTypes::default_table()
            .types
            .keys()
        {
            assert!(unlocked.contains(id), "{id} never unlocked");
        }
    }

    #[test]
    fn prerequisites_and_year_gating() {
        let t = KnowledgeTree::default_tree();
        let o = owned(&["anecdote"]);
        assert_eq!(
            t.can_start("stream_gauges", 1800, &o),
            Err(Blocked::TooEarly {
                earliest_year: 1889
            })
        );
        assert_eq!(t.can_start("stream_gauges", 1900, &o), Ok(()));
        assert_eq!(
            t.can_start("rating_curves", 1950, &o),
            Err(Blocked::MissingPrerequisite("stream_gauges".into()))
        );
        // GRACE needs wells or surface-water mapping, and the year 2002.
        let o = owned(&["anecdote", "groundwater_wells"]);
        assert_eq!(
            t.can_start("grace", 1999, &o),
            Err(Blocked::TooEarly {
                earliest_year: 2002
            })
        );
        assert_eq!(t.can_start("grace", 2005, &o), Ok(()));
        assert!(matches!(
            t.can_start("grace", 2005, &owned(&["anecdote"])),
            Err(Blocked::MissingAnyOf(_))
        ));
        assert_eq!(
            t.can_start("anecdote", 2000, &owned(&["anecdote"])),
            Err(Blocked::AlreadyOwned)
        );
        let avail: Vec<&str> = t
            .available(1870, &owned(&["anecdote"]))
            .iter()
            .map(|n| n.id.as_str())
            .collect();
        assert!(avail.contains(&"rain_gauges") && avail.contains(&"lake_gauges"));
        assert!(!avail.contains(&"stream_gauges") && !avail.contains(&"anecdote"));
    }

    #[test]
    fn prerequisites_precede_year_in_the_default_tree() {
        // A node must not be earlier than the earliest year of what it builds on, except
        // for the tier-0 start.
        let t = KnowledgeTree::default_tree();
        for n in &t.nodes {
            for p in &n.prereq {
                let pn = t.node(p).unwrap();
                assert!(
                    n.earliest_year + 5 >= pn.earliest_year || pn.tier == 0,
                    "{} ({}) before prerequisite {} ({})",
                    n.id,
                    n.earliest_year,
                    pn.id,
                    pn.earliest_year
                );
            }
        }
    }

    #[test]
    fn band_width_is_a_product_with_floor_and_area_limit() {
        let t = KnowledgeTree::default_tree();
        let w = |ids: &[&str], q, area| t.band_width(q, &owned(ids), area);
        assert_eq!(w(&["anecdote"], Quantity::Flow, 100.0), 1.0);
        assert!((w(&["stream_gauges"], Quantity::Flow, 100.0) - 0.5).abs() < 1e-12);
        assert!(
            (w(&["stream_gauges", "rating_curves"], Quantity::Flow, 100.0) - 0.3).abs() < 1e-12
        );
        // GRACE only helps basins of at least 150000 km2.
        assert_eq!(w(&["grace"], Quantity::Groundwater, 100.0), 1.0);
        assert!((w(&["grace"], Quantity::Groundwater, 200_000.0) - 0.7).abs() < 1e-12);
        // Everything owned hits the floor.
        let all: Vec<&str> = t.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(w(&all, Quantity::Flow, 100.0), 0.15);
    }

    #[test]
    fn band_width_never_increases_when_nodes_are_added() {
        let t = KnowledgeTree::default_tree();
        let mut have = BTreeSet::new();
        let mut prev = [1.0f64; 10];
        let quantities = [
            Quantity::Rain,
            Quantity::Temperature,
            Quantity::Flow,
            Quantity::Storage,
            Quantity::Groundwater,
            Quantity::Evaporation,
            Quantity::Quality,
            Quantity::SoilMoisture,
            Quantity::Flood,
            Quantity::Shortage,
        ];
        for n in &t.nodes {
            have.insert(n.id.clone());
            for (k, q) in quantities.iter().enumerate() {
                let w = t.band_width(*q, &have, 1000.0);
                assert!(w <= prev[k] + 1e-12);
                prev[k] = w;
            }
        }
    }

    #[test]
    fn invalid_tables_are_rejected() {
        let bad = r#"
[[node]]
id = "a"
number = 1
name = "A"
tier = 1
prereq = ["b"]
earliest_year = 1900
status = "estimated"
source = "x"
[[node]]
id = "b"
number = 2
name = "B"
tier = 1
prereq = ["a"]
earliest_year = 1900
status = "estimated"
source = "x"
"#;
        assert!(KnowledgeTree::from_toml(bad).unwrap_err().contains("cycle"));
        let unknown = bad.replace("[\"b\"]", "[\"zzz\"]");
        assert!(KnowledgeTree::from_toml(&unknown).is_err());
    }

    #[test]
    fn numbers_start_with_tier_one() {
        let t = KnowledgeTree::default_tree();
        assert!(!t.shows_numbers(&owned(&["anecdote"])));
        assert!(t.shows_numbers(&owned(&["anecdote", "rain_gauges"])));
    }
}
