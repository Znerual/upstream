//! What each knowledge node gives the player, for the research window.
//!
//! The knowledge tree (`regions/common/knowledge_tree.toml`) lists per node the station types and
//! feature tags it unlocks and the preview bands it narrows; the view table
//! (`regions/common/views.toml`) lists per view level the nodes and station types it needs. This
//! module joins the two into player-facing lines per node, so the research window can say what a
//! node unlocks without its own copy of the rules:
//!
//! - `station`: a station type the node allows to build (name from `stations.toml`);
//! - `view`: a map view level that needs the node (other nodes and stations it also needs are
//!   named), and the view levels that need a station type the node unlocks;
//! - `feature`: a feature tag with a text in `[features]` of the tree (tags without one are
//!   placeholders for later modules and are left out);
//! - `band`: the preview band the node narrows, with the width factor.

use crate::views::ViewTable;
use crate::views::table::{Level, View};
use upstream_sim::observe::knowledge::{KnowledgeTree, Node};
use upstream_sim::observe::stations::StationTypes;

/// One line of what a node unlocks.
#[derive(Clone, Debug, PartialEq)]
pub struct Unlock {
    /// `station`, `view`, `feature` or `band`.
    pub kind: &'static str,
    /// The whole line, with what else it needs.
    pub text: String,
    /// Short form for compact lists: station name, view name, feature text, or "rain to 80 %".
    pub subject: String,
    /// View level (0 for the other kinds).
    pub level: u8,
}

/// Research-window information of one node.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeInfo {
    pub id: String,
    /// Player-facing name of the node's tier.
    pub tier_name: String,
    pub unlocks: Vec<Unlock>,
}

/// The unlock lines of every node, in tree order.
pub fn node_infos(tree: &KnowledgeTree, types: &StationTypes, views: &ViewTable) -> Vec<NodeInfo> {
    tree.nodes
        .iter()
        .map(|n| NodeInfo {
            id: n.id.clone(),
            tier_name: tree.tier_name(n.tier),
            unlocks: unlocks(n, tree, types, views),
        })
        .collect()
}

pub(crate) fn station_name(types: &StationTypes, id: &str) -> String {
    types
        .types
        .get(id)
        .map_or_else(|| id.replace('_', " "), |t| t.name.clone())
}

fn node_name(tree: &KnowledgeTree, id: &str) -> String {
    tree.node(id)
        .map_or_else(|| id.to_string(), |n| n.name.clone())
}

/// "Snow view, level 2 of 3: Snow-pack estimate".
fn level_title(view: &View, level: &Level) -> String {
    let max = view
        .levels
        .iter()
        .map(|l| l.level)
        .max()
        .unwrap_or(level.level);
    format!(
        "{} view, level {} of {}: {}",
        view.name, level.level, max, level.name
    )
}

/// What a view level needs besides `node` (and besides the stations of `stations`, which the
/// node itself unlocks): "also needs A and B; one of C, D; a stream gauge in the network".
fn other_needs(
    level: &Level,
    node: &str,
    stations: &[String],
    tree: &KnowledgeTree,
    types: &StationTypes,
) -> Vec<String> {
    let mut parts = Vec::new();
    let others: Vec<String> = level
        .nodes
        .iter()
        .filter(|n| *n != node)
        .map(|n| node_name(tree, n))
        .collect();
    if !others.is_empty() {
        parts.push(format!("also needs {}", others.join(" and ")));
    }
    if !level.nodes_any.is_empty() && !level.nodes_any.iter().any(|n| n == node) {
        let any: Vec<String> = level.nodes_any.iter().map(|n| node_name(tree, n)).collect();
        parts.push(format!("needs one of {}", any.join(", ")));
    }
    if !level.stations_any.is_empty() && !level.stations_any.iter().any(|s| stations.contains(s)) {
        let names: Vec<String> = level
            .stations_any
            .iter()
            .map(|s| station_name(types, s).to_lowercase())
            .collect();
        parts.push(format!("a {} in the network", names.join(" or ")));
    }
    parts
}

fn unlocks(n: &Node, tree: &KnowledgeTree, types: &StationTypes, views: &ViewTable) -> Vec<Unlock> {
    let mut out = Vec::new();
    let stations: Vec<String> = n
        .unlocks
        .iter()
        .filter_map(|u| u.strip_prefix("station:"))
        .map(str::to_string)
        .collect();
    for s in &stations {
        out.push(Unlock {
            kind: "station",
            text: format!("Station type: {}", station_name(types, s)),
            subject: station_name(types, s),
            level: 0,
        });
    }
    for v in &views.views {
        for l in &v.levels {
            let by_node = l.nodes.contains(&n.id) || l.nodes_any.contains(&n.id);
            let by_station = l.stations_any.iter().any(|s| stations.contains(s));
            if !by_node && !by_station {
                continue;
            }
            let mut text = level_title(v, l);
            let mut needs = other_needs(l, &n.id, &stations, tree, types);
            if by_station && !by_node {
                needs.insert(0, "once a station stands".to_string());
            }
            if !needs.is_empty() {
                text.push_str(&format!(" ({})", needs.join("; ")));
            }
            out.push(Unlock {
                kind: "view",
                text,
                subject: v.name.clone(),
                level: l.level,
            });
        }
    }
    for u in &n.unlocks {
        if let Some(text) = tree.feature_text(u) {
            out.push(Unlock {
                kind: "feature",
                text: text.to_string(),
                subject: text.to_string(),
                level: 0,
            });
        }
    }
    for b in &n.bands {
        let mut text = format!(
            "Narrows the {} band of previews to {:.0} %",
            b.quantity.label(),
            100.0 * b.multiplier
        );
        if b.min_area_km2 > 0.0 {
            text.push_str(&format!(
                " (only for basins of at least {:.0} km2)",
                b.min_area_km2
            ));
        }
        out.push(Unlock {
            kind: "band",
            text,
            subject: format!("{} to {:.0} %", b.quantity.label(), 100.0 * b.multiplier),
            level: 0,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn infos() -> Vec<NodeInfo> {
        node_infos(
            &KnowledgeTree::default_tree(),
            &StationTypes::default_table(),
            &ViewTable::default_table(),
        )
    }

    fn of<'a>(all: &'a [NodeInfo], id: &str) -> &'a NodeInfo {
        all.iter().find(|i| i.id == id).expect("node exists")
    }

    #[test]
    fn every_node_has_a_tier_name_and_tree_order() {
        let tree = KnowledgeTree::default_tree();
        let all = infos();
        assert_eq!(all.len(), tree.nodes.len());
        for (info, node) in all.iter().zip(&tree.nodes) {
            assert_eq!(info.id, node.id);
            assert!(!info.tier_name.is_empty());
            assert!(
                !info.tier_name.starts_with("Tier "),
                "tier {} unnamed",
                node.tier
            );
        }
    }

    #[test]
    fn stream_gauges_unlock_stations_and_the_gauged_river_level() {
        let all = infos();
        let g = of(&all, "stream_gauges");
        assert!(g.unlocks.iter().any(|u| u.kind == "station"));
        // Rivers level 2 needs a stream gauge station, which this node unlocks.
        assert!(
            g.unlocks
                .iter()
                .any(|u| u.kind == "view" && u.text.starts_with("Rivers and flow view, level 2")),
            "{:?}",
            g.unlocks
        );
    }

    #[test]
    fn view_levels_name_the_other_requirements() {
        let all = infos();
        let rain = of(&all, "rain_gauges");
        let snow = rain
            .unlocks
            .iter()
            .find(|u| u.text.starts_with("Snow view, level 2"))
            .expect("snow level 2 needs rain gauges");
        assert!(
            snow.text.contains("also needs Weather stations"),
            "{}",
            snow.text
        );
    }

    #[test]
    fn features_without_text_are_left_out_and_bands_are_listed() {
        let all = infos();
        let health = of(&all, "health_surveillance");
        assert!(health.unlocks.iter().any(|u| u.kind == "feature"));
        let model = of(&all, "hydrological_model");
        // Its feature tags have no player text yet; its bands are listed.
        assert!(model.unlocks.iter().all(|u| u.kind != "feature"));
        assert!(model.unlocks.iter().any(|u| u.kind == "band"));
        // Every node except the starting one offers the player something.
        for info in &all {
            if info.id != "anecdote" {
                assert!(!info.unlocks.is_empty(), "{} unlocks nothing", info.id);
            }
        }
    }
}
