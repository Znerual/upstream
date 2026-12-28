//! Transport links of the economy: a graph of road, railway and waterway corridors, the freight on it, and the closures by floods, debris
//! flows and snow (`docs/research/transport.md`, sections 9 to 11).
//!
//! The graph has one node per region of the freight statistics, junctions, border points and a few places abroad. The tonnes come from
//! published statistics and a gravity model ([`build`]), not from the trade between the states of the regional table. Routes are chosen by cost with a random
//! term ([`graph`]), closed links make them longer ([`routes`]), and [`closures`] says which links are closed on which days.
//!
//! **Limits.** Corridor totals agree with the record within about 30 %; tonnes on small passes do not and must not be shown as facts. The
//! closures have a realistic frequency; whether a given storm closed a given line is not predicted. There is no congestion.
//!
//! **Opt-in.** A game uses it only with the coupling `transport` of `economy2.toml` and with the folder `transport/` in the package.
//! [`effect`] then gives the solver of the losses the deliveries that do not arrive and the cost of the detours; [`view`] is for the
//! windows.

pub mod build;
pub mod closures;
pub mod detour_view;
pub mod effect;
pub mod graph;
pub mod routes;
pub mod rules;
#[cfg(test)]
mod tests;
pub mod view;
pub mod winter;
pub mod works;

use std::path::Path;

use super::csv::Csv;
use closures::Exposure;
use graph::{Flow, Graph, Layer};
use rules::TransportRules;

/// Tables of a package and the routes without closures.
#[derive(Debug)]
pub struct Transport {
    pub rules: TransportRules,
    pub graph: Graph,
    pub flows: Vec<Flow>,
    pub exposure: Exposure,
    pub routes: routes::Routes,
}

fn read(dir: &Path, name: &str) -> Result<String, String> {
    let p = dir.join(name);
    std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
}

/// Writes the flows of [`build::freight`]; thousand t a year with one digit more than the least flow.
pub fn write_flows(graph: &Graph, flows: &[Flow]) -> String {
    let mut out = String::from("layer,group,from,to,kt\n");
    for f in flows {
        out += &format!(
            "{},{},{},{},{:.3}\n",
            f.layer.id(),
            f.group,
            graph.nodes[f.from].id,
            graph.nodes[f.to].id,
            f.kt
        );
    }
    out
}

pub fn parse_flows(graph: &Graph, text: &str) -> Result<Vec<Flow>, String> {
    let t = Csv::parse("flows.csv", text)?;
    let (layer, from, to) = (t.column("layer")?, t.column("from")?, t.column("to")?);
    let (group, kt) = (t.numbers("group")?, t.numbers("kt")?);
    (0..t.len())
        .map(|r| {
            Ok(Flow {
                layer: Layer::parse(t.text(r, layer))?,
                group: group[r] as u8,
                from: graph.node(t.text(r, from))?,
                to: graph.node(t.text(r, to))?,
                kt: kt[r],
            })
        })
        .collect()
}

impl Transport {
    /// Reads the folder `transport/` of a package.
    pub fn load(dir: &Path, rules: TransportRules) -> Result<Self, String> {
        let graph = Graph::parse(&read(dir, "nodes.csv")?, &read(dir, "links.csv")?, &rules)?;
        let flows = parse_flows(&graph, &read(dir, "flows.csv")?)?;
        let exposure = Exposure::parse(&graph, &read(dir, "link_units.csv")?, &rules)?;
        let routes = routes::Routes::new(&graph, &flows);
        Ok(Self {
            rules,
            graph,
            flows,
            exposure,
            routes,
        })
    }
}
