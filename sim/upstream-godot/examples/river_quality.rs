//! Plays a package without player action and writes the river quality of every unit: the input of
//! `pipeline/quality_compare.py`, which compares it with the monitoring stations.
//!
//! Usage: `UPSTREAM_DEV_KEEP_OFFICE=1 river_quality PACKAGE START FROM TO OUT.csv`
//! The run starts in the year START (a year of the record; 0: its first year); the columns are means over
//! the seasons of the years FROM to TO:
//! - `flow_m3s` outflow of the reach, `upstream_km2` catchment at the outlet
//! - `n_mg_l`, `p_mg_l` flow-weighted season means of nitrate-nitrogen and total phosphorus, averaged
//!   over the seasons; `n_end_mg_l` nitrate-nitrogen on the last day of the seasons (a sample on a
//!   fixed date, as the stations take them)
//! - `temp_max_c` highest daily water temperature of the year, averaged over the years
//! - `cropland_ha`, `grassland_ha`, `plant_people` sources of the unit; `downstream` its outlet unit

use std::fmt::Write as _;
use std::path::Path;

use upstream_game::modes::RunSetup;
use upstream_godot::{actions::Campaign, load_progress::Progress};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, package, start, from, to, out] = args.as_slice() else {
        panic!("usage: river_quality PACKAGE START FROM TO OUT.csv");
    };
    let year = |s: &String| s.parse::<i32>().expect("a year");
    let (start, from, to) = (year(start), year(from), year(to));
    let regions = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let setup = RunSetup {
        start_year: (start > 0).then_some(start),
        end_year: to + 1,
        ..RunSetup::default()
    };
    let (mut c, mut g) = Campaign::load_run(
        Path::new(package),
        &regions,
        "austria",
        1,
        &setup,
        &Progress::none(),
    )
    .expect("the package loads");
    let units = c.units();
    // Sums over the seasons: flow, nitrogen, nitrogen on the last day, phosphorus.
    let mut sums = vec![[0.0f64; 4]; units];
    let mut seasons = 0usize;
    let mut hottest = std::collections::BTreeMap::<i32, Vec<f64>>::new();
    loop {
        let o = c.advance(&mut g).expect("the season plays");
        let year = o.year;
        if year > to {
            break;
        }
        if year < from {
            continue;
        }
        seasons += 1;
        let r = &o.report;
        let warm = hottest
            .entry(year)
            .or_insert_with(|| vec![f64::NEG_INFINITY; units]);
        let end = &g.last_truth().expect("a season was played").concentration;
        for u in 0..units {
            let s = &mut sums[u];
            s[0] += r.unit_outflow_m3s[u];
            s[1] += r.unit_nitrate_n_mg_l[u];
            s[2] += end[u].n;
            s[3] += r.unit_phosphorus_mg_l[u];
            warm[u] = warm[u].max(r.unit_temp_max_c[u]);
        }
    }
    let quality = g
        .landscape
        .as_ref()
        .and_then(|l| l.quality.as_ref())
        .expect("the package has the quality chain");
    let river = &g.basin().river;
    let mut upstream: Vec<f64> = river.reaches.iter().map(|r| r.area_km2).collect();
    for &u in river.order() {
        if let Some(d) = river.reaches[u].downstream {
            upstream[d] += upstream[u];
        }
    }
    let mut text = String::from(
        "unit,downstream,upstream_km2,flow_m3s,n_mg_l,n_end_mg_l,p_mg_l,temp_max_c,cropland_ha,grassland_ha,plant_people\n",
    );
    let n = seasons.max(1) as f64;
    for (u, s) in sums.iter().enumerate() {
        let source = quality.unit_sources(u).cloned().unwrap_or_default();
        let people: f64 = source.plants.iter().map(|p| p.people).sum();
        let temp = hottest.values().map(|v| v[u]).sum::<f64>() / hottest.len().max(1) as f64;
        let down = river.reaches[u]
            .downstream
            .map_or(String::new(), |d| d.to_string());
        writeln!(
            text,
            "{u},{down},{:.1},{:.4},{:.3},{:.3},{:.4},{temp:.2},{:.0},{:.0},{:.0}",
            upstream[u],
            s[0] / n,
            s[1] / n,
            s[2] / n,
            s[3] / n,
            source.cropland_ha,
            source.grassland_ha,
            people * source.plant_scale
        )
        .expect("writes to a string");
    }
    std::fs::write(out, text).expect("writes the table");
    println!("{units} units, {seasons} seasons from {from} to {to} in {out}");
}
