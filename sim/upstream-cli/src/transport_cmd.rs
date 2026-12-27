//! `upstream-cli transport build <inputs> <out> --region <regions/x> --common <regions/common> --cells <economy/cells.csv>`: the
//! tables of the transport links for the folder `transport/` of a package (`docs/research/transport.md`). `inputs` is written by
//! `pipeline/transport_tables.py`; `--cells` is the output by state and product of the economic tables.
//!
//! `upstream-cli transport states <inputs> <file> --region <regions/x> --common <regions/common>`: the tonnes by road between the states
//! (`state_road.csv`), which the economic tables take before the transport links exist.

use std::path::Path;

use upstream_game::economy2::transport::build::{Settings, Statistics, freight, state_tonnes};
use upstream_game::economy2::transport::{Transport, graph::Graph, rules, write_flows};

use crate::Options;

const USAGE: &str = "transport build|states <inputs> <out> --region DIR --common DIR [--cells CSV]";

fn text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn run(step: &str, rest: &[String]) -> Result<(), String> {
    let ("build" | "states", [inputs, out, options @ ..]) = (step, rest) else {
        return Err(USAGE.into());
    };
    let o = Options::parse(options)?;
    let option = |name: &str| o.0.get(name).ok_or(format!("{USAGE}: --{name} is missing"));
    let table = |dir: &str| text(&Path::new(dir).join("transport.toml"));
    let rules = rules::parse(&table(option("common")?)?)?;
    let settings = Settings::parse(&table(option("region")?)?)?;
    let input = |name: &str| text(&Path::new(inputs).join(name));
    let links = settings.links(&input("links.csv")?, &rules)?;
    let nodes = input("nodes.csv")?;
    let graph = Graph::parse(&nodes, &links, &rules)?;
    if step == "states" {
        let statistics = Statistics::parse(input, "state,product,output_meur\n")?;
        let table = state_tonnes(&graph, &settings, &statistics, &rules)?;
        return std::fs::write(out, table).map_err(|e| format!("{out}: {e}"));
    }
    let statistics = Statistics::parse(input, &text(Path::new(option("cells")?))?)?;
    let (flows, fit) = freight(&graph, &settings, &statistics, &rules)?;
    let out = Path::new(out);
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (name, content) in [
        ("nodes.csv", nodes),
        ("links.csv", links),
        ("link_units.csv", input("link_units.csv")?),
        ("flows.csv", write_flows(&graph, &flows)),
    ] {
        let p = out.join(name);
        std::fs::write(&p, content).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    println!(
        "group, b km, share of the tonnes above 50 and 150 km in the statistics and in the model"
    );
    for (group, b, record, model) in &fit.road_groups {
        println!(
            "{group:>3} {b:>5} {:.2} {:.2} | {:.2} {:.2}",
            record[0], record[1], model[0], model[1]
        );
    }
    println!(
        "road over the border: b {} km, {:.0} million tkm at home; railway at home: b {} km, mean {:.0} km; known railway transit {:.0} %; \
         left out {:.0} kt",
        fit.border.0,
        fit.border.1,
        fit.rail.0,
        fit.rail.1,
        100.0 * fit.rail_transit_known,
        fit.dropped_kt
    );
    // Reads the result once, so that a bad table fails here and not in the game.
    let t = Transport::load(out, rules)?;
    println!(
        "{} nodes, {} links, {} flows, {} pairs",
        t.graph.nodes.len(),
        t.graph.links.len(),
        t.flows.len(),
        t.routes.pairs.len()
    );
    Ok(())
}
