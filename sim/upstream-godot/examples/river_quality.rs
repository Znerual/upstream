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
//! - `gw_n_mg_l` nitrate-nitrogen of the groundwater at the end of the seasons: the karst store in karst
//!   units, the aquifer cell elsewhere (empty: the cell is dry and has no mixing volume); input of `pipeline/quality_groundwater_at.py`
//! - `leaching_kg_ha` nitrogen leached to the groundwater per hectare of the unit and year, `area_km2`,
//!   `karst_share`; `interflow_share` share of the leached nitrogen that leaves with the interflow,
//!   `crop_surplus`, `grass_surplus` nitrogen surplus of the fields, kg per hectare, `surplus_mm` precipitation surplus, mm a year
//! - `recharge_mm` recharge of the aquifer cell in the spin-up, mm a year over the unit (empty without leaching),
//!   `mixing_years` the volume of the cell's quality box over that recharge, years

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
    // `UPSTREAM_REGIONS=DIR` reads the region tables from `DIR` (a variant of a switch).
    let regions = std::env::var("UPSTREAM_REGIONS").map_or_else(
        |_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions"),
        std::path::PathBuf::from,
    );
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
    // Leaching of the spin-up, with which the seepage concentration (`carrier_cell_mg_l`) was set.
    let spin_up_leaching: Vec<f64> = g
        .basin()
        .quality
        .as_ref()
        .and_then(|q| q.groundwater.as_ref())
        .map_or_else(Vec::new, |s| s.leaching_n_g_day.clone());
    // Sums over the seasons: flow, nitrogen, nitrogen on the last day, phosphorus.
    let mut sums = vec![[0.0f64; 4]; units];
    // Groundwater: concentration and seasons with water, leaching.
    let mut ground = vec![[0.0f64; 3]; units];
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
        let layer = g.basin().quality.as_ref().expect("the quality layer");
        let stores = layer.groundwater.as_ref().expect("the groundwater stores");
        for (u, s) in ground.iter_mut().enumerate() {
            let w = &layer.gw_water[u];
            let c = if w.karst_share > 0.5 {
                Some(stores.karst_concentration(u, w.karst_volume).0)
            } else if stores.cell_has_water(u, w.cell_volume) {
                Some(stores.cell_concentration(u, w.cell_volume).0)
            } else {
                None
            };
            if let Some(c) = c {
                s[0] += c;
                s[1] += 1.0;
            }
            s[2] += stores.leaching_n_g_day[u];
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
        "unit,downstream,upstream_km2,flow_m3s,n_mg_l,n_end_mg_l,p_mg_l,temp_max_c,cropland_ha,grassland_ha,plant_people,gw_n_mg_l,leaching_kg_ha,area_km2,karst_share,interflow_share,crop_surplus,grass_surplus,surplus_mm,recharge_mm,mixing_years\n",
    );
    let n = seasons.max(1) as f64;
    let layer = g.basin().quality.as_ref().expect("the quality layer");
    let stores = layer.groundwater.as_ref().expect("the groundwater stores");
    for (u, s) in sums.iter().enumerate() {
        let source = quality.unit_sources(u).cloned().unwrap_or_default();
        let [crop_n, grass_n] = source.n_surplus_kg_ha(quality.source_params());
        let people: f64 = source.plants.iter().map(|p| p.people).sum();
        let temp = hottest.values().map(|v| v[u]).sum::<f64>() / hottest.len().max(1) as f64;
        let down = river.reaches[u]
            .downstream
            .map_or(String::new(), |d| d.to_string());
        let [gw, wet, leached] = ground[u];
        let gw = if wet > 0.0 {
            format!("{:.3}", gw / wet)
        } else {
            String::new()
        };
        let area = river.reaches[u].area_km2;
        let leached = leached / n * 365.0 / 1000.0 / (area * 100.0);
        // Recharge of the aquifer cell in the spin-up (its leaching over the seepage concentration)
        // and the residence time of the cell's quality box at that recharge.
        let share = g.package().karst_share[u];
        let carrier = stores.carrier_cell_mg_l.get(u).copied().unwrap_or(f64::NAN);
        let recharge_m3 =
            spin_up_leaching.get(u).copied().unwrap_or(0.0) * (1.0 - share) / carrier * 365.0;
        let (recharge, years) = if recharge_m3.is_finite() && recharge_m3 > 0.0 {
            let volume = stores.cell_box_volume(u, layer.gw_water[u].cell_volume);
            (
                format!("{:.0}", recharge_m3 / (area * 1000.0)),
                format!("{:.2}", volume / recharge_m3),
            )
        } else {
            (String::new(), String::new())
        };
        writeln!(
            text,
            "{u},{down},{:.1},{:.4},{:.3},{:.3},{:.4},{temp:.2},{:.0},{:.0},{:.0},{gw},{leached:.2},{area:.2},{:.3},{:.3},{crop_n:.1},{grass_n:.1},{:.0},{recharge},{years}",
            upstream[u],
            s[0] / n,
            s[1] / n,
            s[2] / n,
            s[3] / n,
            source.cropland_ha,
            source.grassland_ha,
            people * source.plant_scale,
            g.package().karst_share[u],
            source.interflow_leaching_share,
            quality.surplus_mean_mm().get(u).copied().unwrap_or(0.0)
        )
        .expect("writes to a string");
    }
    std::fs::write(out, text).expect("writes the table");
    println!("{units} units, {seasons} seasons from {from} to {to} in {out}");
}
