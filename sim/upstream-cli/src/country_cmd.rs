//! `upstream-cli country <step> ...`: the country model (`docs/modules/country.md`, stage 3).
//!
//! - `network <grid_prefix> --country <mask_prefix> --cuts <cuts.csv> [--factor 50] --out <dir>`:
//!   terrain analysis of the country grid, the model domain (country plus foreign cells draining
//!   into it, minus everything above the cut points, `upstream_sim::country::domain`) and the unit
//!   catchments. `cuts.csv` has `name,row,col,snap,target_km2,radius` (`snap` is `area`: the cell
//!   whose upstream area matches `target_km2`, or `min`: the nearest cell with at least
//!   `target_km2`). Writes the usual units folder (`units.csv`, `links.csv`, `labels.bin`), plus
//!   `cuts.csv` (`name,reach,row,col,snapped_km2`: the unit that receives each cut's inflow) and
//!   `country.csv` (`unit,country_share,owner,centroid_row,centroid_col`; `owner` is the code, from the
//!   `owners` list of the mask header, of the country holding most of the unit's cells, read from the
//!   mask's owner grid when the header names one), `upstream_km2.bin` (float32 upstream
//!   area of every cell) and `d8.bin` (D8 direction codes of `upstream_sim::terrain`).
//! - `links <units_dir> --dem <grid_prefix> [--divide-m 25]`: the aquifer links of the units without those
//!   across groundwater divides (`country_links.rs`).
//! - `boundaries --cuts <csv> --dates <dates.txt> --out <dir>`: the cut inflow series and the
//!   standard boundary table (`country_model.rs`).
//! - `regionalise <units_dir> --forcing <pkg> --latitude-raster <lat.bin> --lithology <prefix>
//!   --karst-table <csv> --donors <donors.csv> [--length-km 100] [--years 1961-2023]
//!   [--basin-params <donor>] [--method similarity|proximity] --out <csv>`: the donor of every unit and the parameter zones of the
//!   units folder (`country_model.rs`).
//! - `run <units_dir> --forcing <pkg> --latitude-raster ... --lithology ... --karst-table ...
//!   [--aquifer-table <csv>] --donors <donors.csv> --unit-donors <csv> [--boundaries <csv>]
//!   --gauges <csv> [--periods 1963-1992,1993-2023] [--area-tolerance 0.2] --out <dir>`: the
//!   country model against the gauges (`validation.csv`). With `--hydropower <plants.csv>
//!   --hydropower-defaults <toml,...> --hydropower-out <dir> [--residual mean,low,dynamic]
//!   [--peaking-limit R]` the plants run on the daily outflow of their units after the run
//!   (`hydropower_cmd::Recorder`: national generation per year and per plant). With
//!   `--reservoir-storage <csv>` the mean storage of every reservoir by calendar month from 1993
//!   (a check of the seasonal operation).
//!   With `--hourly <rain_cascade.toml>` the hourly step of the game runs in every unit (the seed
//!   of its rain `--hourly-seed N`, default the game's; the units' centroids place them in the
//!   storm field of the table), and
//!   `--peaks-out CSV` then writes the annual flood peaks at the gauges (`country_peaks.rs`).
//!   `--local-store-exponent M` lets the velocity of the local stores follow their flow, `--height-bands CSV`
//!   (`unit,share,temperature_k,precipitation`, `pipeline/height_bands.py`) gives the units bands for snow and rain,
//!   `--late-ground CSV` (`unit,share,capacity_mm,shape,drainage_days,degree_day_factor`, `pipeline/late_ground.py`) ground whose storage
//!   spills late.
//!   `--unit-flow-out CSV` writes the mean water balance of every unit (`unit_flow.rs`),
//!   `--unit-days-out DIR` the daily rain, melt, runoff and outflow of every unit (`unit_days.rs`).
//! - `calibrate <units_dir> --zone <name> --cal-gauges <hzb,...> --params <start file> --out <dir>
//!   [--calibrate N] [--seed S] [--bounds name=lo:hi,...]` and the options of `run`: a parameter
//!   zone calibrated inside the country model (`country_zone.rs`).
//! - `glaciers <units_dir> <options of run> [--history-out CSV]`: the glaciers of `run` alone, their start state
//!   and the precipitation factor per glacier (`country_glaciers.rs`).

use std::fs;

use upstream_sim::{country, terrain};

use crate::{Options, RawGrid, read_csv};

pub fn run(step: &str, rest: &[String]) -> Result<(), String> {
    match step {
        "network" => {
            let (prefix, options) = rest
                .split_first()
                .ok_or("country network needs <grid_prefix>")?;
            network(prefix, &Options::parse(options)?)
        }
        "boundaries" => crate::country_model::boundaries(&Options::parse(rest)?),
        "calibrate" => {
            let (units, options) = rest
                .split_first()
                .ok_or("country calibrate needs <units_dir>")?;
            crate::country_zone::calibrate(units, &Options::parse(options)?)
        }
        "glaciers" => {
            let (units, options) = rest
                .split_first()
                .ok_or("country glaciers needs <units_dir>")?;
            crate::country_glaciers::run(units, &Options::parse(options)?)
        }
        "links" => {
            let (units, options) = rest
                .split_first()
                .ok_or("country links needs <units_dir>")?;
            crate::country_links::run(units, &Options::parse(options)?)
        }
        "regionalise" | "run" => {
            let (units, options) = rest
                .split_first()
                .ok_or(format!("country {step} needs <units_dir>"))?;
            let options = Options::parse(options)?;
            if step == "run" {
                crate::country_model::run_model(units, &options)
            } else {
                crate::country_model::regionalise(units, &options)
            }
        }
        other => Err(format!("unknown country step {other:?}")),
    }
}

struct Cut {
    name: String,
    cell: usize,
}

fn network(prefix: &str, options: &Options) -> Result<(), String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("country network needs --{k}"))
    };
    let raw = RawGrid::read(prefix)?;
    let dem = raw.f32_grid()?;
    let cell_km2 = raw.cell_size().powi(2) / 1e6;
    let mask = RawGrid::read(&need("country")?)?;
    if mask.bytes.len() != dem.data.len() {
        return Err("country mask does not match the terrain grid".into());
    }
    let country: Vec<bool> = mask.bytes.iter().map(|&b| b == 1).collect();
    let factor: usize = options.get("factor", 50)?;
    let out = need("out")?;

    let started = std::time::Instant::now();
    let filled = terrain::fill_depressions(&dem);
    let dirs = terrain::flow_directions(&filled);
    let acc = terrain::accumulation(&dirs);
    println!(
        "terrain analysis of {} x {} cells in {:.1} s",
        dem.rows,
        dem.cols,
        started.elapsed().as_secs_f64()
    );

    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let area: Vec<u8> = acc
        .data
        .iter()
        .flat_map(|&a| ((a * cell_km2) as f32).to_le_bytes())
        .collect();
    fs::write(format!("{out}/upstream_km2.bin"), area).map_err(|e| e.to_string())?;
    fs::write(format!("{out}/d8.bin"), &dirs.data).map_err(|e| e.to_string())?;

    let mut cuts = Vec::new();
    for row in read_csv(&need("cuts")?)? {
        let get = |k: &str| row.get(k).cloned().ok_or(format!("cuts.csv: missing {k}"));
        let name = get("name")?;
        let (r, c): (usize, usize) = (
            get("row")?.parse().map_err(|_| "bad row")?,
            get("col")?.parse().map_err(|_| "bad col")?,
        );
        let target: f64 = get("target_km2")?.parse().map_err(|_| "bad target_km2")?;
        let radius: usize = get("radius")?.parse().map_err(|_| "bad radius")?;
        if r >= dem.rows || c >= dem.cols {
            return Err(format!("cut {name} lies outside the grid"));
        }
        let cell = match get("snap")?.as_str() {
            "area" => terrain::snap_outlet(&acc, r, c, radius, target / cell_km2),
            "min" => country::snap_to_river(&acc, r, c, radius, target / cell_km2).ok_or({
                let largest = (r.saturating_sub(radius)..=(r + radius).min(dem.rows - 1))
                    .flat_map(|rr| {
                        (c.saturating_sub(radius)..=(c + radius).min(dem.cols - 1))
                            .map(move |cc| (rr, cc))
                    })
                    .map(|(rr, cc)| acc.data[acc.index(rr, cc)] * cell_km2)
                    .fold(0.0, f64::max);
                format!(
                    "cut {name}: no river of {target} km2 within {radius} cells (largest {largest:.0} km2)"
                )
            })?,
            other => return Err(format!("cut {name}: unknown snap {other:?}")),
        };
        let (sr, sc) = dem.row_col(cell);
        println!(
            "cut {name}: snapped {:.0} m to a cell with {:.1} km2 upstream on the grid (target {target} km2)",
            (sr as f64 - r as f64).hypot(sc as f64 - c as f64) * raw.cell_size(),
            acc.data[cell] * cell_km2
        );
        cuts.push(Cut { name, cell });
    }
    let cells: Vec<usize> = cuts.iter().map(|c| c.cell).collect();
    let domain = country::domain(&dirs, &country, &cells);
    let mut net = terrain::unit_catchments(&dirs, &acc, factor, factor * factor / 4, &domain);
    // The unit that receives each cut's inflow: the one holding the first domain cell below it.
    let mut receiving = Vec::new();
    for cut in &cuts {
        let mut entry = terrain::downstream(&dirs, cut.cell);
        while let Some(e) = entry
            && net.label[e] == usize::MAX
        {
            entry = terrain::downstream(&dirs, e);
        }
        let unit = entry.map(|e| net.label[e]).ok_or(format!(
            "cut {}: its water never enters the model",
            cut.name
        ))?;
        receiving.push(unit);
    }
    // Country cells above a cut (a border river above the cut point) drain into the cut: their unit
    // joins the reach that receives the cut's inflow, so their water and the player's actions there
    // reach the river below. The observed series at the cut holds this water too; the double count
    // is the area above the cut, reported here.
    let cell_of_cut: std::collections::HashMap<usize, usize> =
        cuts.iter().enumerate().map(|(k, c)| (c.cell, k)).collect();
    for k in 0..net.units.len() {
        if net.units[k].downstream.is_some() {
            continue;
        }
        if let Some(&c) = terrain::downstream(&dirs, net.units[k].outlet)
            .and_then(|below| cell_of_cut.get(&below))
        {
            net.units[k].downstream = Some(receiving[c]);
            println!(
                "unit {k} ({:.1} km2 of its own) drains into cut {}: joined to unit {}",
                net.units[k].cells as f64 * cell_km2,
                cuts[c].name,
                receiving[c]
            );
        }
    }
    let units = net.units.len();
    let inside = domain.iter().filter(|&&d| d).count() as f64 * cell_km2;
    let in_country = domain
        .iter()
        .zip(&country)
        .filter(|(d, c)| **d && **c)
        .count() as f64
        * cell_km2;
    let country_total = country.iter().filter(|&&c| c).count() as f64 * cell_km2;
    println!(
        "domain {inside:.0} km2: {in_country:.0} of {country_total:.0} km2 of the country, {:.0} km2 abroad; {units} units of {factor} x {factor} cells ({:.1} km)",
        inside - in_country,
        factor as f64 * raw.cell_size() / 1000.0
    );

    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut elevation_sum = vec![0.0; units];
    for (i, &l) in net.label.iter().enumerate() {
        if l != usize::MAX {
            elevation_sum[l] += dem.data[i];
        }
    }
    let mut csv = String::from(
        "unit,downstream,cells,area_km2,upstream_km2,reach_length_km,mean_elevation_m,outlet_row,outlet_col,outlet_elevation_m\n",
    );
    let mut outlets = Vec::new();
    for (k, u) in net.units.iter().enumerate() {
        let (r, c) = dem.row_col(u.outlet);
        if u.downstream.is_none() {
            outlets.push((u.upstream_cells * cell_km2, k, r, c));
        }
        csv.push_str(&format!(
            "{k},{},{},{:.4},{:.4},{:.4},{:.1},{r},{c},{:.1}\n",
            u.downstream.map_or(-1, |d| d as i64),
            u.cells,
            u.cells as f64 * cell_km2,
            u.upstream_cells * cell_km2,
            u.reach_length * raw.cell_size() / 1000.0,
            elevation_sum[k] / u.cells.max(1) as f64,
            dem.data[u.outlet]
        ));
    }
    fs::write(format!("{out}/units.csv"), csv).map_err(|e| e.to_string())?;
    outlets.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!(
        "{} outlets; largest: {}",
        outlets.len(),
        outlets
            .iter()
            .take(12)
            .map(|(a, k, r, c)| format!("unit {k} ({a:.0} km2, row {r} col {c})"))
            .collect::<Vec<_>>()
            .join(", ")
    );

    let mut links = String::from("a,b,width_m,distance_m\n");
    for l in terrain::unit_links(&net.label, dem.rows, dem.cols, units) {
        links.push_str(&format!(
            "{},{},{:.1},{:.1}\n",
            l.a,
            l.b,
            l.shared_edges as f64 * raw.cell_size(),
            l.distance * raw.cell_size()
        ));
    }
    fs::write(format!("{out}/links.csv"), links).map_err(|e| e.to_string())?;
    let labels: Vec<u8> = net
        .label
        .iter()
        .flat_map(|&l| (if l == usize::MAX { u32::MAX } else { l as u32 }).to_le_bytes())
        .collect();
    fs::write(format!("{out}/labels.bin"), labels).map_err(|e| e.to_string())?;
    let mut header = raw.header.clone();
    header["dtype"] = "<u4".into();
    header["nodata"] = u32::MAX.into();
    fs::write(format!("{out}/labels.json"), header.to_string()).map_err(|e| e.to_string())?;

    let mut text = String::from("name,reach,row,col,snapped_km2\n");
    for (cut, unit) in cuts.iter().zip(&receiving) {
        let (r, c) = dem.row_col(cut.cell);
        text.push_str(&format!(
            "{},{unit},{r},{c},{:.2}\n",
            cut.name,
            acc.data[cut.cell] * cell_km2
        ));
    }
    fs::write(format!("{out}/cuts.csv"), text).map_err(|e| e.to_string())?;

    let shares = country::unit_shares(&net.label, &country, units);
    let centroids = terrain::unit_centroids(&net.label, dem.cols, units);
    let owners = unit_owner_codes(&mask, &need("country")?, &net.label, units)?;
    let mut text = String::from("unit,country_share,owner,centroid_row,centroid_col\n");
    for (k, (s, (r, c))) in shares.iter().zip(&centroids).enumerate() {
        text.push_str(&format!("{k},{s:.4},{},{r:.1},{c:.1}\n", owners[k]));
    }
    fs::write(format!("{out}/country.csv"), text).map_err(|e| e.to_string())?;
    let governed = shares.iter().filter(|&&s| s >= 0.5).count();
    let mut by_owner = std::collections::BTreeMap::<&str, usize>::new();
    for o in &owners {
        *by_owner.entry(o.as_str()).or_default() += 1;
    }
    println!(
        "{governed} units mostly in the country, {} mostly abroad; units by owner: {}; wrote {out}",
        units - governed,
        by_owner
            .iter()
            .map(|(o, n)| format!("{} {n}", if o.is_empty() { "none" } else { o }))
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok(())
}

/// Owner (country code of the mask header's `owners` list) of every unit, from the owner grid the
/// mask header names (`owner_grid`, uint8 indices into `owners`); empty codes without one.
fn unit_owner_codes(
    mask: &RawGrid,
    mask_prefix: &str,
    label: &[usize],
    units: usize,
) -> Result<Vec<String>, String> {
    let (Some(list), Some(file)) = (
        mask.header["owners"].as_array(),
        mask.header["owner_grid"].as_str(),
    ) else {
        return Ok(vec![String::new(); units]);
    };
    let codes: Vec<String> = list
        .iter()
        .map(|v| v.as_str().unwrap_or_default().to_string())
        .collect();
    let dir = std::path::Path::new(mask_prefix)
        .parent()
        .unwrap_or(std::path::Path::new("."));
    let grid = fs::read(dir.join(file)).map_err(|e| format!("{file}: {e}"))?;
    if grid.len() != label.len() {
        return Err(format!("{file} does not match the terrain grid"));
    }
    country::unit_owners(label, &grid, units)
        .into_iter()
        .map(|k| {
            codes
                .get(k as usize)
                .cloned()
                .ok_or(format!("{file}: owner index {k} beyond the owners list"))
        })
        .collect()
}
