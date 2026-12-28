//! Command-line support for soil erosion and sediment (`docs/modules/sediment.md`).
//!
//! - `upstream-cli sediment prepare --dem PREFIX --units DIR --landcover PREFIX --map CSV
//!   --classes TOML --soil DIR --params TOML --out DIR [--rasters 1]` computes on the terrain grid
//!   the soil erodibility K (EPIC equation from the SoilGrids sand, silt, clay and organic carbon of
//!   `pipeline/soilgrids_rasters.py`, weighted 1:2 over 0-5 and 5-15 cm, reduced by the coarse
//!   fragments), the topographic factor LS, the connectivity index with its delivery ratio (cover
//!   factor of the land-cover map as weight), and writes `units.csv` (unit, group, share, kls,
//!   klsd, k; the row `all` is the mean over the unit's land cells) that the sediment layer reads.
//!   `--rasters 1` also writes `k.f32`, `ls.f32` and `sdr.f32` on the grid.
//! - `upstream-cli basin ... --sediment DIR [--sediment-params TOML] [--sediment-out DIR]`:
//!   attaches the layer ([`Settings`]) and writes the yearly budget and the daily outlet load.

use std::collections::BTreeMap;
use std::fs;

use upstream_sim::basin::Basin;
use upstream_sim::landcover::{ClassTable, CodeMap};
use upstream_sim::sediment::{
    SedimentLayer, SedimentParams, fit_rating, parse_boundary_ratings, parse_units, rusle,
    terrain::{self as st, Flow, TerrainSettings},
};
use upstream_sim::terrain::Grid;

use crate::Options;
use crate::landcover_cmd::{read_codes, read_labels};

const DEFAULT_PARAMS: &str = "regions/common/sediment.toml";

/// Upper bound of a reach gradient, m/m: a reach-average torrent gradient (estimate); short
/// headwater reaches of a coarse grid otherwise reach the hillslope gradient.
const MAX_CHANNEL_SLOPE: f64 = 0.1;
/// Lower bound of a reach gradient, m/m (flat reaches of the terrain grid).
const MIN_CHANNEL_SLOPE: f64 = 1e-4;

pub fn run(args: &[String]) -> Result<(), String> {
    let (sub, rest) = args.split_first().ok_or("sediment needs a step: prepare")?;
    let options = Options::parse(rest)?;
    match sub.as_str() {
        "prepare" => prepare(&options),
        "erosivity" => erosivity(&options),
        "rating" => rating(&options),
        other => Err(format!("unknown sediment step {other:?}")),
    }
}

/// A float32 raster with its JSON header.
struct Raster {
    rows: usize,
    cols: usize,
    cell_m: f64,
    data: Vec<f64>,
}

fn read_header(prefix: &str) -> Result<serde_json::Value, String> {
    let text =
        fs::read_to_string(format!("{prefix}.json")).map_err(|e| format!("{prefix}.json: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{prefix}.json: {e}"))
}

fn read_raster(prefix: &str) -> Result<Raster, String> {
    let h = read_header(prefix)?;
    let rows = h["rows"].as_u64().ok_or("raster header: rows")? as usize;
    let cols = h["cols"].as_u64().ok_or("raster header: cols")? as usize;
    let cell_m = h["transform"][1]
        .as_f64()
        .ok_or("raster header: transform")?
        .abs();
    let data: Vec<f64> = crate::read_f32(&format!("{prefix}.bin"))?
        .into_iter()
        .map(f64::from)
        .collect();
    if data.len() != rows * cols {
        return Err(format!("{prefix}.bin: size does not match the header"));
    }
    Ok(Raster {
        rows,
        cols,
        cell_m,
        data,
    })
}

/// Terrain settings from `[terrain]` of the sediment table.
fn terrain_settings(text: &str) -> Result<TerrainSettings, String> {
    let root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let mut s = TerrainSettings::default();
    if let Some(t) = root.get("terrain").and_then(toml::Value::as_table) {
        let num = |k: &str, slot: &mut f64| {
            if let Some(v) = t
                .get(k)
                .and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64)))
            {
                *slot = v;
            }
        };
        num("max_slope_length_m", &mut s.max_slope_length_m);
        num("channel_area_km2", &mut s.channel_area_m2);
        if t.contains_key("channel_area_km2") {
            s.channel_area_m2 *= 1e6;
        }
        num("min_gradient", &mut s.min_gradient);
        num("max_gradient", &mut s.max_gradient);
        num("min_weight", &mut s.min_weight);
        num("sdr_max", &mut s.sdr_max);
        num("ic0", &mut s.ic0);
        num("k", &mut s.k);
    }
    Ok(s)
}

/// Group of every land-cover code: the map's target with the largest weight, read as a class
/// (its group) or as a group name.
fn code_groups(map: &CodeMap, classes: &ClassTable) -> BTreeMap<u32, String> {
    map.targets
        .iter()
        .filter_map(|(code, list)| {
            let (target, _) = list.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
            let group = classes
                .classes
                .iter()
                .find(|c| &c.name == target)
                .map_or(target.clone(), |c| c.group.clone());
            Some((*code, group))
        })
        .collect()
}

fn prepare(options: &Options) -> Result<(), String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("sediment prepare needs --{k}"))
    };
    let started = std::time::Instant::now();
    let dem = read_raster(&need("dem")?)?;
    let n = dem.data.len();
    let units_dir = need("units")?;
    let labels = read_labels(&units_dir)?;
    if labels.len() != n {
        return Err("unit labels do not match the terrain grid".into());
    }
    let units = labels
        .iter()
        .filter(|&&l| l != usize::MAX)
        .max()
        .map_or(0, |m| m + 1);
    let codes = read_codes(&format!("{}.bin", need("landcover")?))?;
    if codes.len() != n {
        return Err("land-cover raster does not match the terrain grid".into());
    }
    let map_path = need("map")?;
    let map =
        CodeMap::parse(&fs::read_to_string(&map_path).map_err(|e| format!("{map_path}: {e}"))?)?;
    let classes_path = need("classes")?;
    let classes = ClassTable::parse(
        &fs::read_to_string(&classes_path).map_err(|e| format!("{classes_path}: {e}"))?,
    )?;
    let params_path = options
        .0
        .get("params")
        .map_or(DEFAULT_PARAMS, String::as_str);
    let params_text = fs::read_to_string(params_path).map_err(|e| format!("{params_path}: {e}"))?;
    let params = SedimentParams::from_toml(&params_text)?;
    let settings = terrain_settings(&params_text)?;
    let group_of = code_groups(&map, &classes);
    let mut group_names: Vec<String> = group_of.values().cloned().collect();
    group_names.sort();
    group_names.dedup();
    // Land groups only: water and ice carry no soil.
    let land_groups: Vec<String> = group_names
        .iter()
        .filter(|g| classes.classes.iter().any(|c| &c.group == *g && c.land))
        .cloned()
        .collect();
    let group_index: BTreeMap<&str, usize> = land_groups
        .iter()
        .enumerate()
        .map(|(i, g)| (g.as_str(), i))
        .collect();
    let cell_group: Vec<usize> = codes
        .iter()
        .map(|c| {
            group_of
                .get(&u32::from(*c))
                .and_then(|g| group_index.get(g.as_str()).copied())
                .unwrap_or(usize::MAX)
        })
        .collect();
    let weight: Vec<f64> = cell_group
        .iter()
        .map(|&g| {
            if g == usize::MAX {
                0.0
            } else {
                params.cover.get(&land_groups[g]).copied().unwrap_or(0.0)
            }
        })
        .collect();
    // Soil erodibility per cell.
    let soil = need("soil")?;
    let layer = |prop: &str| -> Result<Vec<f64>, String> {
        let a = read_raster(&format!("{soil}/{prop}_0-5cm"))?;
        let b = read_raster(&format!("{soil}/{prop}_5-15cm"))?;
        if a.data.len() != n || b.data.len() != n {
            return Err(format!("{soil}/{prop}: does not match the terrain grid"));
        }
        Ok(a.data
            .iter()
            .zip(&b.data)
            .map(|(x, y)| (x + 2.0 * y) / 3.0)
            .collect())
    };
    let (sand, silt, clay, soc, cfvo) = (
        layer("sand")?,
        layer("silt")?,
        layer("clay")?,
        layer("soc")?,
        layer("cfvo")?,
    );
    let mut k: Vec<f64> = (0..n)
        .map(|i| {
            // SoilGrids mapped units: g/kg (texture) and cm3/dm3 (coarse fragments) are per mille,
            // soil organic carbon in dg/kg is per ten thousand.
            let total = sand[i] + silt[i] + clay[i];
            if total.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) || !soc[i].is_finite() {
                return f64::NAN;
            }
            let pct = |x: f64| 100.0 * x / total;
            rusle::epic_k(pct(sand[i]), pct(silt[i]), pct(clay[i]), soc[i] / 100.0)
                * rusle::stone_factor(cfvo[i].max(0.0) / 10.0)
        })
        .collect();
    let valid: Vec<f64> = k.iter().copied().filter(|x| x.is_finite()).collect();
    let k_fill = if valid.is_empty() {
        0.03
    } else {
        valid.iter().sum::<f64>() / valid.len() as f64
    };
    let filled = k.iter().filter(|x| !x.is_finite()).count();
    for x in &mut k {
        if !x.is_finite() {
            *x = k_fill;
        }
    }
    let grid = Grid::new(dem.rows, dem.cols, dem.data.clone());
    let slope = st::gradient(&grid, dem.cell_m);
    let flow = Flow::new(&grid);
    let ls = st::ls_factor(&flow, &slope, dem.cell_m, &settings);
    let ic = st::connectivity(&flow, &slope, &weight, dem.cell_m, &settings);
    let sdr: Vec<f64> = ic
        .iter()
        .map(|&x| {
            if x.is_finite() {
                rusle::sdr_from_ic(x, settings.sdr_max, settings.ic0, settings.k)
            } else {
                f64::NAN
            }
        })
        .collect();
    let label32: Vec<u32> = labels
        .iter()
        .map(|&l| if l == usize::MAX { u32::MAX } else { l as u32 })
        .collect();
    let per = st::aggregate(
        &label32,
        &cell_group,
        &k,
        &ls,
        &sdr,
        units,
        land_groups.len(),
    );
    // Mean K of the land cells per unit.
    let mut k_sum = vec![0.0; units];
    let mut k_cells = vec![0.0f64; units];
    for i in 0..n {
        let u = labels[i];
        if u < units && cell_group[i] != usize::MAX && ls[i].is_finite() && sdr[i].is_finite() {
            k_sum[u] += k[i];
            k_cells[u] += 1.0;
        }
    }
    // Main channel of every unit: its length and gradient (the `reach_length_km` of `units.csv`
    // runs from the outlet down to the next one, through another unit). The unit outlets lie on
    // the river-conditioned directions of `d8.bin` where the units have them.
    let d8 = format!("{units_dir}/d8.bin");
    let conditioned = if std::path::Path::new(&d8).exists() {
        let dirs = fs::read(&d8).map_err(|e| format!("{d8}: {e}"))?;
        if dirs.len() != n {
            return Err(format!("{d8} does not match the unit label grid"));
        }
        Some(Flow::from_directions(Grid::new(dem.rows, dem.cols, dirs)))
    } else {
        None
    };
    let channel = st::main_channels(
        conditioned.as_ref().unwrap_or(&flow),
        &grid,
        &label32,
        &outlet_cells(&units_dir, units, dem.cols)?,
        dem.cell_m,
        settings.channel_area_m2,
    );
    let slope: Vec<f64> = channel
        .iter()
        .map(|c| c.1.clamp(MIN_CHANNEL_SLOPE, MAX_CHANNEL_SLOPE))
        .collect();
    let rock = lithology_factors(options, &labels, units)?;
    // Run-of-river impoundments per unit (`--impoundments CSV`: unit,impounded_km,impoundments
    // and optional published_km,published_m3;
    // pipeline/impoundments_units.py from the NGP 2021 survey).
    let mut impounded = vec![[0.0; 4]; units];
    if let Some(path) = options.0.get("impoundments") {
        for row in read_table(path)? {
            let u = crate::field(&row, "unit")? as usize;
            if u < units {
                // Published volumes are optional.
                let optional = |name: &str| crate::field(&row, name).unwrap_or(0.0);
                impounded[u] = [
                    crate::field(&row, "impounded_km")?,
                    crate::field(&row, "impoundments")?,
                    optional("published_km"),
                    optional("published_m3"),
                ];
            }
        }
    }
    // Streams and the field banks along them (riparian strips, docs/modules/land-levers.md).
    let field: Vec<bool> = cell_group
        .iter()
        .map(|&g| g != usize::MAX && params.buffer_groups.contains(&land_groups[g]))
        .collect();
    let banks = st::stream_banks(
        &flow,
        &label32,
        &field,
        units,
        dem.cell_m,
        settings.channel_area_m2,
    );
    let out = need("out")?;
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    if let Some(text) = boundary_table(options, units)? {
        fs::write(format!("{out}/boundaries.csv"), text).map_err(|e| e.to_string())?;
    }
    let mut csv = String::from(
        "unit,group,share,kls,klsd,k,channel_slope,lithology_factor,stream_km,field_bank_share,impounded_km,impoundments,published_km,published_m3\n",
    );
    let mut means = (0.0, 0.0, 0.0, 0.0);
    for u in 0..units {
        let cells: f64 = per[u].iter().map(|g| g.cells).sum();
        if cells <= 0.0 {
            continue;
        }
        let kls: f64 = per[u].iter().map(|g| g.kls_sum).sum::<f64>() / cells;
        let klsd: f64 = per[u].iter().map(|g| g.klsd_sum).sum::<f64>() / cells;
        let km = k_sum[u] / k_cells[u].max(1.0);
        csv.push_str(&format!(
            "{u},all,1,{kls:.6},{klsd:.6},{km:.5},{:.5},{:.3},{:.3},{:.4},{:.3},{},{:.3},{:.0}\n",
            slope[u],
            rock[u],
            banks[u].0,
            banks[u].1,
            impounded[u][0],
            impounded[u][1],
            impounded[u][2],
            impounded[u][3],
        ));
        means.0 += kls * cells;
        means.1 += klsd * cells;
        means.2 += km * cells;
        means.3 += cells;
        for (g, f) in land_groups.iter().zip(&per[u]) {
            if f.cells > 0.0 {
                csv.push_str(&format!(
                    "{u},{g},{:.5},{:.6},{:.6},{km:.5},{:.5},{:.3},{:.3},{:.4},{:.3},{},{:.3},{:.0}\n",
                    f.cells / cells,
                    f.kls(),
                    f.klsd(),
                    slope[u],
                    rock[u],
                    banks[u].0,
                    banks[u].1,
                    impounded[u][0],
                    impounded[u][1],
                    impounded[u][2],
                    impounded[u][3],
                ));
            }
        }
    }
    fs::write(format!("{out}/units.csv"), csv).map_err(|e| e.to_string())?;
    let mean_ls = {
        let v: Vec<f64> = ls.iter().copied().filter(|x| x.is_finite()).collect();
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    let mean_sdr = {
        let v: Vec<f64> = sdr.iter().copied().filter(|x| x.is_finite()).collect();
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    println!(
        "sediment prepare: {} units, {} land groups; grid mean LS {mean_ls:.2}, SDR {mean_sdr:.3}, K {k_fill:.4} ({filled} cells without soil data took it); land means K LS {:.4}, K LS SDR {:.5}, K {:.4}; {:.1} s",
        units,
        land_groups.len(),
        means.0 / means.3.max(1.0),
        means.1 / means.3.max(1.0),
        means.2 / means.3.max(1.0),
        started.elapsed().as_secs_f64()
    );
    if options.get("rasters", 0u8)? == 1 {
        let header = read_header(&need("dem")?)?;
        for (name, values) in [("k", &k), ("ls", &ls), ("sdr", &sdr)] {
            let bytes: Vec<u8> = values
                .iter()
                .flat_map(|v| (*v as f32).to_le_bytes())
                .collect();
            fs::write(format!("{out}/{name}.f32"), bytes).map_err(|e| e.to_string())?;
            fs::write(format!("{out}/{name}.json"), header.to_string())
                .map_err(|e| e.to_string())?;
        }
    }
    println!("wrote {out}/units.csv");
    Ok(())
}

/// `upstream-cli sediment erosivity --forcing DIR --units DIR --years Y0-Y1 [--owner ISO]
/// [--params TOML] [--target-summer R]`: area-weighted mean rainfall erosivity of the units (all, or
/// those of one owner in `owners.csv`) per year and from May to October, from the daily
/// precipitation of a forcing package (rain on days with a mean temperature above 0 degrees C), with
/// the factor on the scale `a` that would give `--target-summer`.
fn erosivity(options: &Options) -> Result<(), String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("sediment erosivity needs --{k}"))
    };
    let package = need("forcing")?;
    let units_dir = need("units")?;
    let dates: Vec<String> = fs::read_to_string(format!("{package}/dates.txt"))
        .map_err(|e| format!("{package}/dates.txt: {e}"))?
        .lines()
        .map(str::to_string)
        .collect();
    let rows = crate::read_csv(&format!("{units_dir}/units.csv"))?;
    let area: Vec<f64> = rows
        .iter()
        .map(|r| crate::field(r, "area_km2"))
        .collect::<Result<_, _>>()?;
    let n = area.len();
    let keep: Vec<bool> = match options.0.get("owner") {
        None => vec![true; n],
        Some(iso) => {
            let owners = crate::read_csv(&format!("{units_dir}/owners.csv"))?;
            let mut keep = vec![false; n];
            for r in owners {
                let u: usize = crate::field(&r, "unit")? as usize;
                if u < n && r.get("owner").is_some_and(|o| o == iso) {
                    keep[u] = true;
                }
            }
            keep
        }
    };
    let values = crate::read_f32(&format!("{package}/forcing.bin"))?;
    let vars = crate::forcing_cmd::VARIABLES.len();
    if values.len() != dates.len() * n * vars {
        return Err("forcing package size does not match dates and units".into());
    }
    let params_path = options
        .0
        .get("params")
        .map_or(DEFAULT_PARAMS, String::as_str);
    let params = SedimentParams::from_toml(
        &fs::read_to_string(params_path).map_err(|e| format!("{params_path}: {e}"))?,
    )?;
    let (y0, y1) = options.years("years", (1995, 2015))?;
    let total_area: f64 = (0..n).filter(|&u| keep[u]).map(|u| area[u]).sum();
    let (mut annual, mut summer) = (0.0, 0.0);
    let mut by_year: BTreeMap<i32, f64> = BTreeMap::new();
    for (d, date) in dates.iter().enumerate() {
        let year = crate::year_of(date);
        if year < y0 || year > y1 {
            continue;
        }
        let doy = crate::day_of_year(date)?;
        let month: u32 = date[5..7].parse().unwrap_or(0);
        for u in (0..n).filter(|&u| keep[u]) {
            let v = |k: usize| f64::from(values[(d * n + u) * vars + k]);
            let t = 0.5 * (v(1) + v(2));
            let rain = if t > 0.0 { v(0) } else { 0.0 };
            let r = rusle::daily_erosivity(rain, doy, &params.erosivity) * area[u] / total_area;
            annual += r;
            *by_year.entry(year).or_default() += r;
            if (5..=10).contains(&month) {
                summer += r;
            }
        }
    }
    let years = f64::from(y1 - y0 + 1);
    for (y, r) in &by_year {
        println!("{y}: {r:.0}");
    }
    println!(
        "{} units, {total_area:.0} km2, {y0}-{y1}: mean annual R {:.0}, May-October {:.0} MJ mm ha-1 h-1",
        keep.iter().filter(|k| **k).count(),
        annual / years,
        summer / years
    );
    if let Some(target) = options.0.get("target-summer") {
        let t: f64 = target.parse().map_err(|_| "bad --target-summer")?;
        println!(
            "scale on a for a May-October mean of {t}: {:.3}",
            t / (summer / years)
        );
    }
    Ok(())
}

/// Outlet cell of every unit (`outlet_row`, `outlet_col` of `units.csv`).
fn outlet_cells(units_dir: &str, units: usize, cols: usize) -> Result<Vec<Option<usize>>, String> {
    let mut out = vec![None; units];
    for r in crate::read_csv(&format!("{units_dir}/units.csv"))? {
        let u = crate::field(&r, "unit")? as usize;
        if u < units {
            let (row, col) = (
                crate::field(&r, "outlet_row")? as usize,
                crate::field(&r, "outlet_col")? as usize,
            );
            out[u] = Some(row * cols + col);
        }
    }
    Ok(out)
}

/// Reads a region table: `#` comment lines, a header, fields that may be quoted with commas inside.
fn read_table(path: &str) -> Result<Vec<BTreeMap<String, String>>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let split = |line: &str| -> Vec<String> {
        let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
        for ch in line.chars() {
            match ch {
                '"' => quoted = !quoted,
                ',' if !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
                c => cur.push(c),
            }
        }
        out.push(cur.trim().to_string());
        out
    };
    let mut lines = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'));
    let header = split(lines.next().ok_or(format!("{path}: empty"))?);
    Ok(lines
        .map(|l| header.iter().cloned().zip(split(l)).collect())
        .collect())
}

/// Sediment supply factor of every unit's rocks (`--lithology PREFIX --lithology-table CSV`): the
/// mean over the unit's cells of the factor of their lithology class (`class,factor`, the class
/// names of the raster header; classes not listed and cells without a class count 1, the global
/// mean of the BQART lithology factor). Without the options every unit gets 1.
///
/// A more detailed map can refine it (`--lithology-detail PREFIX --lithology-detail-table CSV`,
/// same raster and table formats): a cell whose detailed class is listed in the detail table takes
/// that factor instead (for example dolomite and limestone where the base map has one class of
/// carbonate rock; docs/modules/sediment.md).
fn lithology_factors(
    options: &Options,
    labels: &[usize],
    units: usize,
) -> Result<Vec<f64>, String> {
    let (Some(prefix), Some(table)) =
        (options.0.get("lithology"), options.0.get("lithology-table"))
    else {
        return Ok(vec![1.0; units]);
    };
    let (base, factor) = class_factors(prefix, table, labels.len(), Some(1.0))?;
    let detail = match (
        options.0.get("lithology-detail"),
        options.0.get("lithology-detail-table"),
    ) {
        (Some(p), Some(t)) => Some(class_factors(p, t, labels.len(), None)?),
        (None, None) => None,
        _ => return Err("--lithology-detail needs --lithology-detail-table".into()),
    };
    let (mut sum, mut cells) = (vec![0.0; units], vec![0.0; units]);
    for (k, (l, b)) in labels.iter().zip(&base).enumerate() {
        if *l < units {
            let refined = detail.as_ref().and_then(|(bytes, f)| f[bytes[k] as usize]);
            sum[*l] += refined.unwrap_or(factor[*b as usize].unwrap_or(1.0));
            cells[*l] += 1.0;
        }
    }
    Ok((0..units)
        .map(|u| {
            if cells[u] > 0.0 {
                sum[u] / cells[u]
            } else {
                1.0
            }
        })
        .collect())
}

/// Class raster `prefix` (`.bin` u8 and `.json` with `classes`) and the factor of every class code
/// from `table` (`class,factor`); codes of classes not in the table get `unlisted`.
fn class_factors(
    prefix: &str,
    table: &str,
    cells: usize,
    unlisted: Option<f64>,
) -> Result<(Vec<u8>, [Option<f64>; 256]), String> {
    let header = read_header(prefix)?;
    let classes = header["classes"]
        .as_object()
        .ok_or(format!("{prefix}: no classes"))?;
    let mut by_name: BTreeMap<String, f64> = BTreeMap::new();
    for row in read_table(table)? {
        let name = row.get("class").cloned().unwrap_or_default();
        by_name.insert(name, crate::field(&row, "factor")?);
    }
    let mut factor = [unlisted; 256];
    for (code, name) in classes {
        if let (Ok(c), Some(n)) = (code.parse::<usize>(), name.as_str())
            && c < 256
            && let Some(f) = by_name.get(n)
        {
            factor[c] = Some(*f);
        }
    }
    let bytes = fs::read(format!("{prefix}.bin")).map_err(|e| format!("{prefix}.bin: {e}"))?;
    if bytes.len() != cells {
        return Err(format!("{prefix}: raster does not match the terrain grid"));
    }
    Ok((bytes, factor))
}

/// Sediment ratings of the boundary inflows (`--boundaries TABLE --boundary-ratings CSV`): the
/// region table `name,a_mg_l,b,q_mean_m3s,source` (an empty `q_mean_m3s` takes the mean of the
/// inflow's discharge series named in the boundary table) joined by name to the reaches of the
/// boundary table. Returns the `boundaries.csv` of the layer, `None` without the options.
fn boundary_table(options: &Options, units: usize) -> Result<Option<String>, String> {
    let (Some(table), Some(ratings)) = (
        options.0.get("boundaries"),
        options.0.get("boundary-ratings"),
    ) else {
        return Ok(None);
    };
    let base = std::path::Path::new(table)
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let mut reach_of: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for row in crate::read_csv(table)? {
        let name = row.get("name").cloned().unwrap_or_default();
        let reach = crate::field(&row, "reach")? as usize;
        let series = row.get("series").cloned().unwrap_or_default();
        reach_of.insert(name, (reach, series));
    }
    let mut text = String::from("name,reach,a_mg_l,b,q_mean_m3s,source\n");
    for row in read_table(ratings)? {
        let name = row.get("name").cloned().unwrap_or_default();
        let Some((reach, series)) = reach_of.get(&name) else {
            println!("sediment boundaries: {name} is not a boundary inflow of the model, skipped");
            continue;
        };
        if *reach >= units {
            return Err(format!(
                "sediment boundaries: {name} reach {reach} not in the basin"
            ));
        }
        let q_mean = match row.get("q_mean_m3s").filter(|v| !v.trim().is_empty()) {
            Some(v) => v
                .trim()
                .parse::<f64>()
                .map_err(|_| format!("{name}: bad q_mean_m3s"))?,
            None => {
                let path = base.join(series);
                let rows = crate::read_csv(&path.to_string_lossy())?;
                let q: Vec<f64> = rows
                    .iter()
                    .filter_map(|r| r.get("q_m3s").and_then(|v| v.parse::<f64>().ok()))
                    .filter(|q| q.is_finite())
                    .collect();
                q.iter().sum::<f64>() / q.len().max(1) as f64
            }
        };
        text.push_str(&format!(
            "{name},{reach},{:.4},{:.4},{q_mean:.3},{}\n",
            crate::field(&row, "a_mg_l")?,
            crate::field(&row, "b")?,
            row.get("source")
                .cloned()
                .unwrap_or_default()
                .replace(',', ";")
        ));
    }
    parse_boundary_ratings(&text, units)?;
    Ok(Some(text))
}

/// `upstream-cli sediment rating --load CSV[,CSV] --discharge CSV[,CSV] [--years Y0-Y1]`: fits the
/// rating `C = a (Q / Q_mean)^b` (mg/L) of daily suspended loads (t, `date,<value>`) against daily
/// discharge (m3/s); a second file after a comma is subtracted (a cut point between two gauges:
/// the load and discharge of the downstream gauge minus those of the tributary).
fn rating(options: &Options) -> Result<(), String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("sediment rating needs --{k}"))
    };
    let (y0, y1) = options.years("years", (2008, 2023))?;
    let series = |list: &str| -> Result<BTreeMap<String, f64>, String> {
        let mut out: BTreeMap<String, f64> = BTreeMap::new();
        for (k, path) in list.split(',').enumerate() {
            let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            let sign = if k == 0 { 1.0 } else { -1.0 };
            let mut seen: BTreeMap<String, f64> = BTreeMap::new();
            for line in text.lines().skip(1) {
                let mut f = line.split(',');
                if let (Some(d), Some(v)) = (f.next(), f.next())
                    && let Ok(v) = v.trim().parse::<f64>()
                {
                    seen.insert(d.trim().to_string(), v);
                }
            }
            if k == 0 {
                out = seen;
            } else {
                out = out
                    .into_iter()
                    .filter_map(|(d, v)| seen.get(&d).map(|w| (d, v + sign * w)))
                    .collect();
            }
        }
        Ok(out)
    };
    let load = series(&need("load")?)?;
    let q = series(&need("discharge")?)?;
    let (mut l, mut d) = (Vec::new(), Vec::new());
    for (date, v) in &load {
        let year: i32 = date.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0);
        if year < y0 || year > y1 {
            continue;
        }
        if let Some(qv) = q.get(date) {
            l.push(*v);
            d.push(*qv);
        }
    }
    let (r, n) = fit_rating(&l, &d).ok_or("too few days with load and discharge")?;
    let obs: f64 = l.iter().filter(|x| x.is_finite() && **x > 0.0).sum::<f64>();
    let fit: f64 = l
        .iter()
        .zip(&d)
        .filter(|(x, q)| x.is_finite() && **x > 0.0 && **q > 0.0)
        .map(|(_, q)| r.ssc_mg_l(*q) * q * 86_400.0 * 1e-6)
        .sum();
    println!(
        "rating {y0}-{y1}: a {:.3} mg/L, b {:.4}, q_mean {:.2} m3/s on {n} days; load of the rating {:.0} t against {:.0} t observed",
        r.a_mg_l, r.b, r.q_mean_m3s, fit, obs
    );
    Ok(())
}

/// Sediment layer settings of a basin run.
#[derive(Clone)]
pub struct Settings {
    units_text: String,
    boundaries_text: Option<String>,
    pub params: SedimentParams,
}

impl Settings {
    /// Reads `--sediment DIR` (its `units.csv`) and `--sediment-params`; `None` without
    /// `--sediment`.
    pub fn load(options: &Options) -> Result<Option<Self>, String> {
        let Some(dir) = options.0.get("sediment") else {
            return Ok(None);
        };
        let path = format!("{dir}/units.csv");
        let units_text = fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
        let boundaries_text = fs::read_to_string(format!("{dir}/boundaries.csv")).ok();
        let params_path = options
            .0
            .get("sediment-params")
            .map_or(DEFAULT_PARAMS, String::as_str);
        let params = SedimentParams::from_toml(
            &fs::read_to_string(params_path).map_err(|e| format!("{params_path}: {e}"))?,
        )
        .map_err(|e| format!("{params_path}: {e}"))?;
        println!("sediment: factors from {path}, parameters from {params_path}");
        Ok(Some(Self {
            units_text,
            boundaries_text,
            params,
        }))
    }

    /// Attaches the layer to a basin.
    pub fn attach(&self, mut basin: Basin) -> Result<Basin, String> {
        self.attach_to(&mut basin)?;
        Ok(basin)
    }

    /// Attaches the layer to a basin in place.
    pub fn attach_to(&self, basin: &mut Basin) -> Result<(), String> {
        let units = parse_units(&self.units_text, basin.columns.len())?;
        let mut layer = SedimentLayer::new(self.params.clone(), units, &basin.river);
        if let Some(text) = &self.boundaries_text {
            layer.boundary = parse_boundary_ratings(text, basin.columns.len())?;
        }
        basin.set_sediment(layer);
        Ok(())
    }
}

/// Yearly sums of a run.
#[derive(Clone, Debug, Default)]
struct Year {
    days: u32,
    erosivity_ha: f64,
    land_ha: f64,
    eroded_t: f64,
    delivered_t: f64,
    outlet_t: f64,
    lake_t: f64,
    reservoir_m3: f64,
}

/// Collects the daily sediment results of a basin run and writes the tables of
/// `--sediment-out DIR`: `years.csv` (basin sums per year), `units.csv` (mean annual soil loss and
/// sediment yield per unit), `groups.csv` (mean annual soil loss per land-cover group) and
/// `outlet.csv` (daily discharge, suspended sediment and load at the outlet).
pub struct Recorder {
    outlet: usize,
    years: BTreeMap<i32, Year>,
    unit_eroded: Vec<f64>,
    unit_delivered: Vec<f64>,
    unit_erosivity: Vec<f64>,
    /// Sediment leaving each reach, t (summed over the recorded days).
    unit_outflow: Vec<f64>,
    /// Settled in the lake or reservoir of every unit over the recorded days, t.
    unit_settled: Vec<f64>,
    groups: BTreeMap<String, (f64, f64, f64)>,
    daily: String,
    days: usize,
    first_year: i32,
    /// Units counted in the group and basin sums (`None`: all).
    mask: Option<Vec<bool>>,
    /// Budget of the layer at the first recorded day.
    start: Option<upstream_sim::sediment::Budget>,
}

impl Recorder {
    /// Counts only the units where `mask` is true in the group and basin sums (the player's
    /// country in a model with foreign headwaters).
    pub fn with_mask(mut self, mask: Vec<bool>) -> Self {
        self.mask = Some(mask);
        self
    }

    fn counted(&self, u: usize) -> bool {
        self.mask
            .as_ref()
            .is_none_or(|m| m.get(u).copied().unwrap_or(false))
    }

    /// Records from `first_year` on (earlier days are the warm-up).
    pub fn new(units: usize, outlet: usize, first_year: i32) -> Self {
        Self {
            outlet,
            years: BTreeMap::new(),
            unit_eroded: vec![0.0; units],
            unit_delivered: vec![0.0; units],
            unit_erosivity: vec![0.0; units],
            unit_outflow: vec![0.0; units],
            unit_settled: vec![0.0; units],
            groups: BTreeMap::new(),
            daily: String::from("date,q_m3s,ssc_mg_l,load_t\n"),
            days: 0,
            first_year,
            mask: None,
            start: None,
            sites: Default::default(),
        }
    }

    pub fn day(&mut self, date: &str, basin: &Basin, d: &upstream_sim::basin::BasinDay) {
        let (Some(s), Some(layer)) = (&d.sediment, &basin.sediment) else {
            return;
        };
        let year: i32 = date[..4].parse().unwrap_or(0);
        if year < self.first_year {
            return;
        }
        if self.start.is_none() {
            // The budget after the first recorded day (the sums start one day late).
            self.start = Some(layer.budget);
        }
        self.days += 1;
        self.years.entry(year).or_default().days += 1;
        let land_ha: Vec<f64> = basin
            .river
            .reaches
            .iter()
            .enumerate()
            .map(|(u, r)| r.area_km2 * 100.0 * basin.land_fraction(u))
            .collect();
        let counted: Vec<bool> = (0..s.eroded_t.len()).map(|u| self.counted(u)).collect();
        let y = self.years.entry(year).or_default();
        for u in 0..s.eroded_t.len() {
            if !counted[u] {
                continue;
            }
            y.erosivity_ha += s.erosivity[u] * land_ha[u];
            y.land_ha += land_ha[u];
            y.eroded_t += s.eroded_t[u];
            y.delivered_t += s.delivered_t[u];
            y.lake_t += s.lake_deposit_t[u];
            self.unit_eroded[u] += s.eroded_t[u];
            self.unit_delivered[u] += s.delivered_t[u];
            self.unit_erosivity[u] += s.erosivity[u];
            if s.erosivity[u] > 0.0 {
                let c = basin.compaction.get(u).copied().unwrap_or(0.0);
                for (g, share, loss, _) in layer.group_loss_t_ha(
                    u,
                    s.erosivity[u],
                    c,
                    basin.compaction_reference,
                    basin.landcover.as_ref(),
                ) {
                    let e = self.groups.entry(g).or_default();
                    e.1 += loss * share * land_ha[u];
                }
            }
        }
        y.outlet_t += s.outflow_t[self.outlet];
        for (sum, t) in self.unit_settled.iter_mut().zip(&s.lake_deposit_t) {
            *sum += t;
        }
        for (sum, t) in self.unit_outflow.iter_mut().zip(&s.outflow_t) {
            *sum += t;
        }
        y.reservoir_m3 = layer.budget.reservoir_fill_m3;
        self.daily.push_str(&format!(
            "{date},{:.3},{:.2},{:.3}\n",
            d.outflow[self.outlet], s.ssc_mg_l[self.outlet], s.outflow_t[self.outlet]
        ));
    }

    /// Group areas (ha) from the land-cover state at the end of the run.
    fn group_areas(&mut self, basin: &Basin) {
        let Some(layer) = &basin.sediment else { return };
        for u in 0..basin.columns.len() {
            if !self.counted(u) {
                continue;
            }
            let land_ha = basin.river.reaches[u].area_km2 * 100.0 * basin.land_fraction(u);
            for (g, share, _, _) in
                layer.group_loss_t_ha(u, 0.0, 0.0, 0.0, basin.landcover.as_ref())
            {
                self.groups.entry(g).or_default().0 += share * land_ha;
            }
        }
    }

    pub fn write(mut self, dir: &str, basin: &Basin) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        self.group_areas(basin);
        let years = self.days as f64 / 365.25;
        let mut text = String::from(
            "year,days,erosivity_mj_mm_ha_h,soil_loss_t_ha,eroded_t,delivered_t,outlet_t,lake_deposit_t,reservoir_fill_m3\n",
        );
        for (year, y) in &self.years {
            let per_ha = |x: f64| x / (y.land_ha / f64::from(y.days)).max(1e-9);
            text.push_str(&format!(
                "{year},{},{:.1},{:.3},{:.0},{:.0},{:.0},{:.0},{:.0}\n",
                y.days,
                per_ha(y.erosivity_ha),
                per_ha(y.eroded_t),
                y.eroded_t,
                y.delivered_t,
                y.outlet_t,
                y.lake_t,
                y.reservoir_m3
            ));
        }
        fs::write(format!("{dir}/years.csv"), text).map_err(|e| e.to_string())?;
        let mut text = String::from(
            "unit,area_km2,erosivity_mj_mm_ha_h_yr,soil_loss_t_ha_yr,yield_t_km2_yr,outflow_t_yr,outlet,settled_t_yr,pool_m3,pool_filled_m3\n",
        );
        // Fillable volume of the run-of-river impoundments at the end and what deposits hold.
        let pools: Vec<(f64, f64)> = match &basin.sediment {
            Some(l) => (0..basin.river.reaches.len())
                .map(|u| {
                    let q = l.mean_flow_m3d[u] / 86_400.0;
                    (
                        upstream_sim::sediment::impounded_volume_m3(&l.units[u], q).1,
                        l.impounded_fill_m3[u],
                    )
                })
                .collect(),
            None => vec![(0.0, 0.0); basin.river.reaches.len()],
        };
        for (u, r) in basin.river.reaches.iter().enumerate() {
            let land_ha = r.area_km2 * 100.0 * basin.land_fraction(u);
            text.push_str(&format!(
                "{u},{:.2},{:.1},{:.3},{:.2},{:.0},{},{:.0},{:.0},{:.0}\n",
                r.area_km2,
                self.unit_erosivity[u] / years.max(1e-9),
                self.unit_eroded[u] / land_ha.max(1e-9) / years.max(1e-9),
                self.unit_delivered[u] / r.area_km2.max(1e-9) / years.max(1e-9),
                self.unit_outflow[u] / years.max(1e-9),
                u8::from(r.downstream.is_none()),
                self.unit_settled[u] / years.max(1e-9),
                pools[u].0,
                pools[u].1
            ));
        }
        fs::write(format!("{dir}/units.csv"), text).map_err(|e| e.to_string())?;
        let mut text = String::from("group,area_ha,soil_loss_t_ha_yr\n");
        for (g, (area, loss, _)) in &self.groups {
            text.push_str(&format!(
                "{g},{area:.0},{:.3}\n",
                loss / area.max(1e-9) / years.max(1e-9)
            ));
        }
        fs::write(format!("{dir}/groups.csv"), text).map_err(|e| e.to_string())?;
        fs::write(format!("{dir}/outlet.csv"), &self.daily).map_err(|e| e.to_string())?;
        let end = basin
            .sediment
            .as_ref()
            .map(|s| s.budget)
            .unwrap_or_default();
        let s0 = self.start.unwrap_or_default();
        let b = upstream_sim::sediment::Budget {
            eroded: end.eroded - s0.eroded,
            delivered: end.delivered - s0.delivered,
            karst_retained: end.karst_retained - s0.karst_retained,
            wetland_trapped: end.wetland_trapped - s0.wetland_trapped,
            exported: end.exported - s0.exported,
            lake_deposit: end.lake_deposit - s0.lake_deposit,
            impounded: end.impounded - s0.impounded,
            ..end
        };
        println!(
            "sediment ({years:.1} years recorded): eroded {:.0} t/yr, delivered to the reaches {:.0} t/yr (karst {:.0}, wetlands {:.0}), outlet {:.0} t/yr, lakes {:.0} t/yr, run-of-river impoundments {:.0} t/yr; wrote {dir}",
            b.eroded / years.max(1e-9),
            b.delivered / years.max(1e-9),
            b.karst_retained / years.max(1e-9),
            b.wetland_trapped / years.max(1e-9),
            b.exported / years.max(1e-9),
            b.lake_deposit / years.max(1e-9),
            b.impounded / years.max(1e-9)
        );
        Ok(())
    }
}

/// Compares the simulated daily suspended load of every placed gauge with its observed series
/// (t per day) on the days both have, from `first_year` on, and writes `sediment-gauges.csv`:
/// mean annual load observed and simulated (t/yr), their ratio, the specific yields (t/km2/yr) and
/// the correlation of the logarithms of the daily loads.
pub fn compare_gauges(
    gauges: &[crate::country_model::Gauge],
    sim: &[Vec<f64>],
    dates: &[String],
    unit_area_km2: &[f64],
    first_year: i32,
    path: &str,
) -> Result<(), String> {
    let mut text = String::from(
        "hzb,name,river,unit,area_km2,unit_area_km2,days,obs_t_yr,sim_t_yr,ratio,obs_t_km2_yr,sim_t_km2_yr,log_r\n",
    );
    let mut ratios = Vec::new();
    for (g, s) in gauges.iter().zip(sim) {
        let pairs: Vec<(f64, f64)> = (0..dates.len())
            .filter(|&d| crate::year_of(&dates[d]) >= first_year)
            .filter_map(|d| {
                let o = *g.observed.get(d)?;
                (o.is_finite() && o >= 0.0).then_some((o, s[d]))
            })
            .collect();
        if pairs.len() < 365 {
            continue;
        }
        let years = pairs.len() as f64 / 365.25;
        let obs: f64 = pairs.iter().map(|p| p.0).sum::<f64>() / years;
        let sm: f64 = pairs.iter().map(|p| p.1).sum::<f64>() / years;
        let logs: Vec<(f64, f64)> = pairs
            .iter()
            .filter(|p| p.0 > 0.0 && p.1 > 0.0)
            .map(|p| (p.0.ln(), p.1.ln()))
            .collect();
        let r = correlation(&logs);
        let ua = unit_area_km2[g.unit];
        ratios.push(sm / obs.max(1e-9));
        text.push_str(&format!(
            "{},{},{},{},{:.1},{:.1},{},{:.0},{:.0},{:.3},{:.1},{:.1},{:.3}\n",
            g.hzb,
            g.name.replace(',', " "),
            g.river.replace(',', " "),
            g.unit,
            g.area_km2,
            ua,
            pairs.len(),
            obs,
            sm,
            sm / obs.max(1e-9),
            obs / g.area_km2,
            sm / ua,
            r
        ));
    }
    fs::write(path, text).map_err(|e| e.to_string())?;
    ratios.sort_by(f64::total_cmp);
    let q = |p: f64| {
        ratios
            .get(((ratios.len() as f64 - 1.0) * p).round() as usize)
            .copied()
            .unwrap_or(f64::NAN)
    };
    println!(
        "sediment gauges: {} compared; ratio simulated/observed median {:.2}, quartiles {:.2} / {:.2}, within a factor 2: {}",
        ratios.len(),
        q(0.5),
        q(0.25),
        q(0.75),
        ratios.iter().filter(|&&r| (0.5..=2.0).contains(&r)).count()
    );
    Ok(())
}

fn correlation(pairs: &[(f64, f64)]) -> f64 {
    let n = pairs.len() as f64;
    if n < 3.0 {
        return f64::NAN;
    }
    let (mx, my) = (
        pairs.iter().map(|p| p.0).sum::<f64>() / n,
        pairs.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (x, y) in pairs {
        sxy += (x - mx) * (y - my);
        sxx += (x - mx).powi(2);
        syy += (y - my).powi(2);
    }
    sxy / (sxx * syy).sqrt().max(1e-12)
}
