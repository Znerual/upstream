//! Settlements and industrial sites of the map, written into the game package.
//!
//! Python only converts the formats (`pipeline/export_population.py`,
//! `pipeline/industry_download.py`); the selection, clustering and sizing is here.
//!
//! **Settlements** (`landscape/settlements.csv`). The gridded population (25 m cells, one
//! raster per epoch, `population/ghsl-<epoch>.bin`) is summed to blocks (`block_m`). Blocks
//! holding at least `min_block_persons` in any epoch are settlement cores; cores closer than
//! `gap_blocks` blocks are joined (8-neighbour connected components). A settlement is one
//! component. Its population in a campaign year is the sum over its blocks of the population
//! grid as `upstream-cli demand` computes it for that year: the epoch blend of the grids times
//! the factor `observed / grid total` of the municipality, so the settlements follow the
//! municipal censuses and the grid pattern exactly as the demand tables do (the pattern of the
//! earliest epoch before it). The years are those of `demand/demand-<year>.csv` of the package.
//! The water use of a settlement is its population times the public withdrawal per person of
//! its unit from that table. The centre is the population-weighted centroid of the newest
//! epoch, the footprint an ellipse (semi-axes 2 sigma of the block positions). The name is
//! that of the municipality holding most of it; several settlements of one municipality share
//! the name and the code, and the map names only the largest (`sites::mark_main`).
//!
//! **Industry** (`landscape/industry.csv`) from the candidate list of
//! `industry_download.py`: `factory` rows (survey polygons, merged over survey years when
//! closer than `merge_m`; a site first seen in survey `s` stands from the middle between the
//! previous survey and `s`, one not seen in the last survey ends in the middle after its last
//! one) and `plant` rows (wastewater plants). Sites outside the unit network
//! are dropped. The size class 1 to 3 follows the polygon area or the persons served. A site
//! discharges if a river lies within `river_reach_cells` of it; the
//! discharge point is the nearest point of the river polylines.
//!
//! **Reported releases.** Candidate factories with source `eprtr` are the facilities of the EEA
//! Industrial Reporting database (IED and E-PRTR) that report direct releases to water. Each
//! joins the nearest CORINE polygon site within `eprtr_match_m` (the site keeps the polygon
//! position, area and survey years and takes source `eprtr`, the name of its largest facility
//! and the reported load) or, if none is near, stands alone without survey years. The load
//! columns of `industry.csv` (`bod_kg`, `n_kg`, `p_kg`, `cl_kg`, kg per year) are those of the
//! latest reporting year of the register (`quality::industry::facility_loads`; carried-over
//! values are marked `estimated`), `load` of a factory is the population equivalent of the
//! reported load, and the size class is the larger of the area class and the load class on the
//! thresholds of the plants. The quality model reads the same facilities with their whole
//! series (`quality::industry`, the loads table of the package).

use std::{collections::HashMap, fs, path::Path};

use toml::Table as Toml;
use upstream_sim::{
    population,
    quality::{
        industry::{self as releases, FacilityLoad, Release},
        loads::Emission,
    },
};

use crate::{
    package::{NO_UNIT, Table},
    package_manifest,
    terrain::Terrain,
};

/// Parameters of `regions/common/sites.toml`.
#[derive(Clone, Debug)]
pub struct SiteParams {
    pub block_m: f64,
    pub min_block_persons: f64,
    pub gap_blocks: i64,
    pub min_population: f64,
    /// Leave out settlements outside every municipality of the population tables (abroad, in a
    /// country package whose domain reaches over the border); `settlements.only_named`, default
    /// false.
    pub only_named: bool,
    pub merge_m: f64,
    pub eprtr_match_m: f64,
    pub factory_size_area_ha: [f64; 2],
    pub plant_size_persons: [f64; 2],
    pub river_reach_cells: f64,
}

impl SiteParams {
    pub fn parse(text: &str) -> Result<Self, String> {
        let t: Toml = text.parse().map_err(|e| format!("sites.toml: {e}"))?;
        let num = |section: &str, key: &str| -> Result<f64, String> {
            t.get(section)
                .and_then(|s| s.get(key))
                .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
                .ok_or_else(|| format!("sites.toml: {section}.{key} missing"))
        };
        let pair = |section: &str, key: &str| -> Result<[f64; 2], String> {
            let a = t
                .get(section)
                .and_then(|s| s.get(key))
                .and_then(|v| v.as_array())
                .ok_or_else(|| format!("sites.toml: {section}.{key} missing"))?;
            let get = |i: usize| {
                a.get(i)
                    .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64)))
                    .ok_or_else(|| format!("sites.toml: {section}.{key} needs two numbers"))
            };
            Ok([get(0)?, get(1)?])
        };
        Ok(Self {
            block_m: num("settlements", "block_m")?,
            min_block_persons: num("settlements", "min_block_persons")?,
            gap_blocks: num("settlements", "gap_blocks")? as i64,
            min_population: num("settlements", "min_population")?,
            only_named: t
                .get("settlements")
                .and_then(|s| s.get("only_named"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            merge_m: num("industry", "merge_m")?,
            eprtr_match_m: num("industry", "eprtr_match_m")?,
            factory_size_area_ha: pair("industry", "factory_size_area_ha")?,
            plant_size_persons: pair("industry", "plant_size_persons")?,
            river_reach_cells: num("industry", "river_reach_cells")?,
        })
    }
}

fn read_text(path: &Path) -> Result<String, String> {
    package_manifest::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_f32(path: &Path) -> Result<Vec<f32>, String> {
    let bytes = package_manifest::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect())
}

/// Header of the display terrain: origin of the upper-left corner and cell size.
struct Display {
    origin: [f64; 2],
    cell_m: f64,
}

impl Display {
    fn read(dir: &Path) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(&read_text(&dir.join("terrain.json"))?)
            .map_err(|e| format!("terrain.json: {e}"))?;
        let f = |k: &str| v[k].as_f64().ok_or_else(|| format!("terrain.json: no {k}"));
        Ok(Self {
            origin: [f("origin_x")?, f("origin_y")?],
            cell_m: f("cell_m")?,
        })
    }

    /// Display cell coordinates (x east, z south) of a metric position.
    fn cell(&self, x: f64, y: f64) -> [f64; 2] {
        [
            (x - self.origin[0]) / self.cell_m,
            (self.origin[1] - y) / self.cell_m,
        ]
    }
}

fn unit_at(terrain: &Terrain, p: [f64; 2]) -> Option<u16> {
    if p[0] < 0.0 || p[1] < 0.0 {
        return None;
    }
    let (i, j) = (p[0] as usize, p[1] as usize);
    if i >= terrain.width || j >= terrain.height {
        return None;
    }
    match terrain.unit[j * terrain.width + i] {
        NO_UNIT => None,
        u => Some(u),
    }
}

/// Years of the demand tables of a package, sorted.
fn demand_years(out: &Path) -> Vec<i32> {
    let mut years: Vec<i32> = fs::read_dir(out.join("demand"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.strip_prefix("demand-")?
                .strip_suffix(".csv")?
                .parse()
                .ok()
        })
        .collect();
    years.sort_unstable();
    years
}

/// One settlement before the final selection.
struct Cluster {
    blocks: Vec<usize>,
    core: Vec<usize>,
}

/// Connected components (8-neighbour) of the blocks of `core` dilated by `gap` blocks.
/// Returns for every component its dilated blocks and its core blocks.
fn components(core: &[bool], bw: usize, bh: usize, gap: i64) -> Vec<Cluster> {
    let mut dilated = vec![false; core.len()];
    for k in (0..core.len()).filter(|&k| core[k]) {
        let (x, y) = ((k % bw) as i64, (k / bw) as i64);
        for dy in -gap..=gap {
            for dx in -gap..=gap {
                let (u, v) = (x + dx, y + dy);
                if u >= 0 && v >= 0 && (u as usize) < bw && (v as usize) < bh {
                    dilated[v as usize * bw + u as usize] = true;
                }
            }
        }
    }
    let mut seen = vec![false; core.len()];
    let mut out = Vec::new();
    for start in (0..core.len()).filter(|&k| dilated[k]) {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let (mut stack, mut blocks) = (vec![start], Vec::new());
        while let Some(k) = stack.pop() {
            blocks.push(k);
            let (x, y) = ((k % bw) as i64, (k / bw) as i64);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (u, v) = (x + dx, y + dy);
                    if u < 0 || v < 0 || u as usize >= bw || v as usize >= bh {
                        continue;
                    }
                    let n = v as usize * bw + u as usize;
                    if dilated[n] && !seen[n] {
                        seen[n] = true;
                        stack.push(n);
                    }
                }
            }
        }
        let core_blocks = blocks.iter().copied().filter(|&k| core[k]).collect();
        out.push(Cluster {
            blocks,
            core: core_blocks,
        });
    }
    out
}

/// Sums a 25 m raster to blocks of `f` x `f` cells (NaN and negative values count as 0).
fn block_sum(values: &[f32], rows: usize, cols: usize, f: usize) -> (Vec<f64>, usize, usize) {
    let (bw, bh) = (cols / f, rows / f);
    let mut sum = vec![0.0; bw * bh];
    for y in 0..bh * f {
        for x in 0..bw * f {
            let v = values[y * cols + x];
            if v.is_finite() && v > 0.0 {
                sum[(y / f) * bw + x / f] += f64::from(v);
            }
        }
    }
    (sum, bw, bh)
}

/// A settlement of the output table.
#[derive(Clone, Debug)]
pub struct SettlementRow {
    pub name: String,
    pub code: u32,
    pub unit: u16,
    pub x: f64,
    pub z: f64,
    pub major: f64,
    pub minor: f64,
    pub angle_deg: f64,
    pub population: Vec<f64>,
    pub demand_m3d: Vec<f64>,
}

/// Settlements of a catchment: see the module documentation. `terrain` is the display
/// terrain of the package, `years` the campaign years.
pub fn settlements(
    catchment: &Path,
    display: &Path,
    terrain: &Terrain,
    years: &[i32],
    params: &SiteParams,
) -> Result<Vec<SettlementRow>, String> {
    let disp = Display::read(display)?;
    let pop_dir = catchment.join("population");
    let header: serde_json::Value =
        serde_json::from_str(&read_text(&pop_dir.join("population.json"))?)
            .map_err(|e| format!("population.json: {e}"))?;
    let rows = header["rows"].as_u64().ok_or("population.json: rows")? as usize;
    let cols = header["cols"].as_u64().ok_or("population.json: cols")? as usize;
    let tf: Vec<f64> = header["transform"]
        .as_array()
        .ok_or("population.json: transform")?
        .iter()
        .filter_map(|v| v.as_f64())
        .collect();
    if tf.len() != 6 {
        return Err("population.json: transform needs six numbers".into());
    }
    let epochs: Vec<u32> = header["epochs"]
        .as_array()
        .ok_or("population.json: epochs")?
        .iter()
        .filter_map(|e| e.as_u64().map(|v| v as u32))
        .collect();
    let f = (params.block_m / tf[1]).round().max(1.0) as usize;
    let block_m = tf[1] * f as f64;

    // Municipalities.
    let zones_text = read_text(&pop_dir.join("zones.csv"))?;
    let zone_table = Table::parse(&zones_text, "zones.csv")?;
    let (code_col, name_col) = (zone_table.column("code")?, zone_table.column("name")?);
    let codes: Vec<u32> = (0..zone_table.len())
        .map(|r| zone_table.cell(r, code_col).parse().unwrap_or(0))
        .collect();
    let names: Vec<String> = (0..zone_table.len())
        .map(|r| zone_table.cell(r, name_col).to_string())
        .collect();
    let index_of: HashMap<u32, usize> = codes.iter().enumerate().map(|(i, &c)| (c, i)).collect();
    let zone_cells: Vec<usize> = package_manifest::read(pop_dir.join("zones.bin"))
        .map_err(|e| format!("zones.bin: {e}"))?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| {
            index_of
                .get(&u32::from_le_bytes(*b))
                .copied()
                .unwrap_or(usize::MAX)
        })
        .collect();
    if zone_cells.len() != rows * cols {
        return Err("zones.bin and the population grid differ in size".into());
    }

    // Epoch grids summed to blocks, and the core mask over all epochs.
    let mut grids = Vec::new();
    let (mut bw, mut bh) = (0, 0);
    for e in &epochs {
        let raw = read_f32(&pop_dir.join(format!("ghsl-{e}.bin")))?;
        if raw.len() != rows * cols {
            return Err(format!("ghsl-{e}.bin has the wrong size"));
        }
        let (blocks, w, h) = block_sum(&raw, rows, cols, f);
        (bw, bh) = (w, h);
        grids.push(blocks);
    }
    let core: Vec<bool> = (0..bw * bh)
        .map(|k| grids.iter().any(|g| g[k] >= params.min_block_persons))
        .collect();
    let clusters = components(&core, bw, bh, params.gap_blocks);

    // Zone of every block (the 25 m cell at its centre).
    let block_zone: Vec<usize> = (0..bw * bh)
        .map(|k| {
            let (x, y) = ((k % bw) * f + f / 2, (k / bw) * f + f / 2);
            zone_cells[y * cols + x]
        })
        .collect();

    // Observed municipal series and epoch totals, as in `upstream-cli demand`.
    let mut series: HashMap<u32, Vec<(f64, f64)>> = HashMap::new();
    let pop_text = read_text(&pop_dir.join("zone_population.csv"))?;
    let pop_table = Table::parse(&pop_text, "zone_population.csv")?;
    for r in 0..pop_table.len() {
        let code = pop_table.number(r, "code")? as u32;
        series.entry(code).or_default().push((
            pop_table.number(r, "year")?,
            pop_table.number(r, "population")?,
        ));
    }
    for s in series.values_mut() {
        s.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let totals_text = read_text(&pop_dir.join("zone_epoch_totals.csv"))?;
    let totals = Table::parse(&totals_text, "zone_epoch_totals.csv")?;
    let mut epoch_total = vec![vec![0.0; epochs.len()]; codes.len()];
    for r in 0..totals.len() {
        let code = totals.number(r, "code")? as u32;
        let epoch = totals.number(r, "epoch")? as u32;
        if let (Some(&z), Some(e)) = (index_of.get(&code), epochs.iter().position(|&x| x == epoch))
        {
            epoch_total[z][e] = totals.number(r, "ghsl_persons")?;
        }
    }

    // Per-unit public withdrawal per person, per year.
    let units = terrain
        .unit
        .iter()
        .filter(|&&u| u != NO_UNIT)
        .map(|&u| usize::from(u) + 1)
        .max()
        .unwrap_or(0);
    let mut per_head: Vec<Vec<f64>> = Vec::new();
    for y in years {
        let path = display.join(format!("demand/demand-{y}.csv"));
        let mut v = vec![0.0; units];
        if let Ok(text) = fs::read_to_string(&path) {
            let t = Table::parse(&text, "demand")?;
            for r in 0..t.len() {
                let unit = t.number(r, "unit")? as usize;
                let p = t.number(r, "population")?;
                if p > 0.0 && unit < units {
                    v[unit] = t.number(r, "public_withdrawal_m3d")? / p;
                }
            }
        }
        per_head.push(v);
    }

    // Block populations per year (the demand method).
    let epoch_years: Vec<f64> = epochs.iter().map(|&e| f64::from(e)).collect();
    let year_blocks: Vec<Vec<f64>> = years
        .iter()
        .map(|&y| {
            let t = f64::from(y) + 0.5;
            let blend = population::epoch_blend(&epoch_years, t);
            let raw_total: Vec<f64> = epoch_total
                .iter()
                .map(|e| blend.apply(e[blend.lower], e[blend.upper]))
                .collect();
            let factor: Vec<f64> = codes
                .iter()
                .enumerate()
                .map(|(z, c)| {
                    let target = series
                        .get(c)
                        .and_then(|s| population::interpolate(s, t))
                        .unwrap_or(raw_total[z]);
                    if raw_total[z] > 0.0 {
                        target / raw_total[z]
                    } else {
                        0.0
                    }
                })
                .collect();
            (0..bw * bh)
                .map(|k| {
                    let v = blend.apply(grids[blend.lower][k], grids[blend.upper][k]);
                    v * factor.get(block_zone[k]).copied().unwrap_or(1.0)
                })
                .collect()
        })
        .collect();

    let newest = grids.last().ok_or("no population epochs")?;
    let mut out = Vec::new();
    for c in &clusters {
        let population: Vec<f64> = year_blocks
            .iter()
            .map(|b| c.blocks.iter().map(|&k| b[k]).sum())
            .collect();
        if population.iter().all(|&p| p < params.min_population) {
            continue;
        }
        // Centre: population-weighted centroid of the newest epoch; shape: block positions.
        let pos = |k: usize| {
            [
                tf[0] + ((k % bw) as f64 + 0.5) * block_m,
                tf[3] + ((k / bw) as f64 + 0.5) * tf[5] * block_m / tf[1],
            ]
        };
        let weight: f64 = c.blocks.iter().map(|&k| newest[k]).sum();
        let centre = if weight > 0.0 {
            let mut s = [0.0, 0.0];
            for &k in &c.blocks {
                let p = pos(k);
                s[0] += p[0] * newest[k];
                s[1] += p[1] * newest[k];
            }
            [s[0] / weight, s[1] / weight]
        } else {
            pos(c.blocks[0])
        };
        let n = c.core.len() as f64;
        let mean = c.core.iter().fold([0.0, 0.0], |a, &k| {
            let p = pos(k);
            [a[0] + p[0] / n, a[1] + p[1] / n]
        });
        let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
        for &k in &c.core {
            let p = pos(k);
            let (dx, dy) = (p[0] - mean[0], p[1] - mean[1]);
            sxx += dx * dx / n;
            syy += dy * dy / n;
            sxy += dx * dy / n;
        }
        // A block is a square of side block_m: add its own variance.
        let own = block_m * block_m / 12.0;
        let (sxx, syy) = (sxx + own, syy + own);
        let half = (sxx + syy) / 2.0;
        let diff = ((sxx - syy) / 2.0).hypot(sxy);
        let major = 2.0 * (half + diff).sqrt() / disp.cell_m;
        let minor = 2.0 * (half - diff).max(own).sqrt() / disp.cell_m;
        // Metric y points north, display z south: the angle is measured in display cells.
        let angle = 0.5 * (-2.0 * sxy).atan2(sxx - syy);
        let at = disp.cell(centre[0], centre[1]);
        let Some(unit) = unit_at(terrain, at) else {
            continue;
        };
        // Municipality with the largest share of the core.
        let mut share: HashMap<usize, f64> = HashMap::new();
        for &k in &c.core {
            *share.entry(block_zone[k]).or_default() += newest[k] + 1e-6;
        }
        let zone = share
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|a| a.0)
            .unwrap_or(usize::MAX);
        let (name, code) = if zone < names.len() {
            (names[zone].clone(), codes[zone])
        } else if params.only_named {
            continue;
        } else {
            (String::from("Settlement"), 0)
        };
        let demand_m3d = population
            .iter()
            .enumerate()
            .map(|(i, &p)| p * per_head[i].get(usize::from(unit)).copied().unwrap_or(0.0))
            .collect();
        out.push(SettlementRow {
            name,
            code,
            unit,
            x: at[0],
            z: at[1],
            major,
            minor,
            angle_deg: angle.to_degrees(),
            population,
            demand_m3d,
        });
    }
    out.sort_by(|a, b| {
        let last = |r: &SettlementRow| r.population.last().copied().unwrap_or(0.0);
        last(b).total_cmp(&last(a))
    });
    Ok(out)
}

/// An industrial site of the output table.
#[derive(Clone, Debug)]
pub struct IndustryRow {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub name: String,
    pub unit: u16,
    pub x: f64,
    pub z: f64,
    pub size: u8,
    pub area_ha: f64,
    pub load: f64,
    /// First and last campaign year the site stands (0: no limit).
    pub year_from: i32,
    pub year_to: i32,
    /// Discharge point in cells and its unit, if the site discharges into a river.
    pub outflow: Option<([f64; 2], u16)>,
    /// Reported direct releases to water (factories of the industrial reporting register).
    pub reported: Option<Reported>,
}

/// Reported direct releases to water of a site in the latest reporting year of the register
/// (`quality::industry`): oxygen demand as BOD, nitrogen, phosphorus and chloride, kg per year.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reported {
    pub kg: [f64; 4],
    pub year: i32,
    /// The value of that year is carried over from earlier reports (back-cast rules).
    pub estimated: bool,
}

/// Site id of a facility of the release table; `industry_download.py` writes the same id.
pub fn facility_site_id(facility: &str) -> String {
    format!("eprtr-{}", facility.replace(',', " "))
}

/// Nearest point of the river polylines to `p` (cells) and its distance.
pub fn nearest_river_point(terrain: &Terrain, p: [f64; 2]) -> Option<([f64; 2], f64)> {
    let mut best: Option<([f64; 2], f64)> = None;
    for river in &terrain.rivers {
        for w in river.windows(2) {
            let a = [f64::from(w[0].0), f64::from(w[0].1)];
            let b = [f64::from(w[1].0), f64::from(w[1].1)];
            let d = [b[0] - a[0], b[1] - a[1]];
            let len2 = d[0] * d[0] + d[1] * d[1];
            let t = if len2 > 0.0 {
                (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let q = [a[0] + t * d[0], a[1] + t * d[1]];
            let dist = (q[0] - p[0]).hypot(q[1] - p[1]);
            if best.is_none_or(|b| dist < b.1) {
                best = Some((q, dist));
            }
        }
    }
    best
}

/// Industrial sites from the candidate list (see the module documentation).
pub fn industry(
    candidates: &Path,
    display: &Path,
    terrain: &Terrain,
    zone_names: &dyn Fn(f64, f64) -> Option<String>,
    params: &SiteParams,
    reported: &[Release],
) -> Result<Vec<IndustryRow>, String> {
    let disp = Display::read(display)?;
    let text = read_text(candidates)?;
    let t = Table::parse(&text, "industry candidates")?;
    let col = |n: &str| t.column(n);
    let (c_id, c_kind, c_src, c_name) = (col("id")?, col("kind")?, col("source")?, col("name")?);
    let surveys: Vec<i32> = {
        let mut y: Vec<i32> = (0..t.len())
            .filter(|&r| t.cell(r, c_kind) == "factory" && t.cell(r, c_src) != "eprtr")
            .filter_map(|r| t.number(r, "year").ok().map(|v| v as i32))
            .collect();
        y.sort_unstable();
        y.dedup();
        y
    };
    let reach = params.river_reach_cells;
    let mut rows: Vec<IndustryRow> = Vec::new();
    // Factories: group polygons by position over the survey years.
    struct Group {
        x: f64,
        y: f64,
        area: f64,
        first: i32,
        last: i32,
        id: String,
        source: String,
        /// Facilities of the industrial reporting register belonging to the site.
        facilities: Vec<(String, FacilityLoad)>,
        /// A register facility without a land-cover polygon (no survey years, no area).
        standalone: bool,
    }
    let ref_year = releases::latest_year(reported);
    let loads: HashMap<String, FacilityLoad> = releases::facility_loads(reported, ref_year)
        .into_iter()
        .map(|f| (facility_site_id(&f.facility), f))
        .collect();
    let mut register: Vec<(String, String, f64, f64)> = Vec::new();
    let mut groups: Vec<Group> = Vec::new();
    for r in 0..t.len() {
        let (x, y) = (t.number(r, "x")?, t.number(r, "y")?);
        match t.cell(r, c_kind) {
            "factory" if t.cell(r, c_src) == "eprtr" => register.push((
                t.cell(r, c_id).to_string(),
                t.cell(r, c_name).to_string(),
                x,
                y,
            )),
            "factory" => {
                let year = t.number(r, "year")? as i32;
                let area = t.number(r, "area_m2")?;
                if let Some(g) = groups
                    .iter_mut()
                    .find(|g| (g.x - x).hypot(g.y - y) <= params.merge_m)
                {
                    g.first = g.first.min(year);
                    if year >= g.last {
                        (g.last, g.area, g.x, g.y) = (year, area, x, y);
                    }
                } else {
                    groups.push(Group {
                        x,
                        y,
                        area,
                        first: year,
                        last: year,
                        id: t.cell(r, c_id).to_string(),
                        source: t.cell(r, c_src).to_string(),
                        facilities: Vec::new(),
                        standalone: false,
                    });
                }
            }
            "plant" => {
                let load = t.number(r, "load")?;
                let site = disp.cell(x, y);
                let outflow = nearest_river_point(terrain, site)
                    .filter(|b| b.1 <= reach)
                    .and_then(|b| unit_at(terrain, b.0).map(|u| (b.0, u)));
                let unit = unit_at(terrain, site).or(outflow.map(|o| o.1));
                let Some(unit) = unit else { continue };
                let size = 1
                    + u8::from(load >= params.plant_size_persons[0])
                    + u8::from(load >= params.plant_size_persons[1]);
                rows.push(IndustryRow {
                    id: t.cell(r, c_id).to_string(),
                    kind: "plant".into(),
                    source: t.cell(r, c_src).to_string(),
                    name: t.cell(r, c_name).to_string(),
                    unit,
                    x: site[0],
                    z: site[1],
                    size,
                    area_ha: 0.0,
                    load,
                    year_from: 0,
                    year_to: 0,
                    outflow,
                    reported: None,
                });
            }
            other => return Err(format!("industry candidates: unknown kind {other:?}")),
        }
    }
    // Register facilities join the nearest land-cover polygon site within `eprtr_match_m`
    // (the polygon keeps its position, area and survey years); the others stand alone.
    register.sort_by(|a, b| a.0.cmp(&b.0));
    for (id, name, x, y) in register {
        let load = loads.get(&id).cloned().unwrap_or_else(|| FacilityLoad {
            facility: name.clone(),
            unit: 0,
            loads: Default::default(),
            kg_yr: [0.0; 4],
            estimated: false,
        });
        let near = groups
            .iter_mut()
            .filter(|g| !g.standalone && (g.x - x).hypot(g.y - y) <= params.eprtr_match_m)
            .min_by(|a, b| {
                (a.x - x)
                    .hypot(a.y - y)
                    .total_cmp(&(b.x - x).hypot(b.y - y))
            });
        match near {
            Some(g) => g.facilities.push((name, load)),
            None => groups.push(Group {
                x,
                y,
                area: 0.0,
                first: 0,
                last: 0,
                id,
                source: "eprtr".into(),
                facilities: vec![(name, load)],
                standalone: true,
            }),
        }
    }
    let emission = Emission::default();
    let (first_survey, last_survey) = (surveys.first().copied(), surveys.last().copied());
    for g in groups {
        let site = disp.cell(g.x, g.y);
        let outflow = nearest_river_point(terrain, site)
            .filter(|b| b.1 <= reach)
            .and_then(|b| unit_at(terrain, b.0).map(|u| (b.0, u)));
        let Some(unit) = unit_at(terrain, site) else {
            continue;
        };
        let ha = g.area / 1e4;
        // Size from the polygon area and from the reported load, as population equivalents on
        // the thresholds of the plants; the larger class counts.
        let pe: f64 = g
            .facilities
            .iter()
            .map(|(_, f)| f.population_equivalent(&emission))
            .fold(0.0, |a, b| a + b);
        let size = 1
            + u8::from(ha >= params.factory_size_area_ha[0] || pe >= params.plant_size_persons[0])
            + u8::from(ha >= params.factory_size_area_ha[1] || pe >= params.plant_size_persons[1]);
        let before = surveys.iter().rev().find(|&&s| s < g.first);
        let after = surveys.iter().find(|&&s| s > g.last);
        let year_from = if g.standalone || Some(g.first) == first_survey {
            0
        } else {
            before.map_or(0, |&b| (b + g.first) / 2)
        };
        let year_to = if g.standalone || Some(g.last) == last_survey {
            0
        } else {
            after.map_or(0, |&a| (g.last + a) / 2)
        };
        let place = zone_names(g.x, g.y).unwrap_or_default();
        let biggest = g.facilities.iter().max_by(|a, b| {
            let (pa, pb) = (
                a.1.population_equivalent(&emission),
                b.1.population_equivalent(&emission),
            );
            pa.total_cmp(&pb).then_with(|| b.0.cmp(&a.0))
        });
        let name = match biggest {
            Some((n, _)) if !n.is_empty() => n.clone(),
            Some(_) => "Industrial facility".into(),
            None if place.is_empty() => "Industrial area".into(),
            None => format!("Industrial area near {place}"),
        };
        let reported = (!g.facilities.is_empty()).then(|| {
            let mut kg = [0.0; 4];
            for (_, f) in &g.facilities {
                for (k, v) in kg.iter_mut().zip(f.kg_yr) {
                    *k += v;
                }
            }
            Reported {
                kg,
                year: ref_year,
                estimated: g.facilities.iter().any(|(_, f)| f.estimated),
            }
        });
        rows.push(IndustryRow {
            id: g.id,
            kind: "factory".into(),
            source: if g.facilities.is_empty() {
                g.source
            } else {
                "eprtr".into()
            },
            name,
            unit,
            x: site[0],
            z: site[1],
            size,
            area_ha: ha,
            load: pe,
            year_from,
            year_to,
            outflow,
            reported,
        });
    }
    rows.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.id.cmp(&b.id)));
    Ok(rows)
}

fn settlements_csv(rows: &[SettlementRow], years: &[i32]) -> String {
    let mut s = String::from("id,name,municipality,unit,x,z,major_cells,minor_cells,angle_deg");
    for y in years {
        s.push_str(&format!(",pop_{y}"));
    }
    for y in years {
        s.push_str(&format!(",demand_{y}"));
    }
    s.push('\n');
    for (i, r) in rows.iter().enumerate() {
        s.push_str(&format!(
            "{i},{},{},{},{:.3},{:.3},{:.3},{:.3},{:.1}",
            r.name.replace(',', " "),
            r.code,
            r.unit,
            r.x,
            r.z,
            r.major,
            r.minor,
            r.angle_deg
        ));
        for p in &r.population {
            s.push_str(&format!(",{p:.1}"));
        }
        for d in &r.demand_m3d {
            s.push_str(&format!(",{d:.2}"));
        }
        s.push('\n');
    }
    s
}

fn industry_csv(rows: &[IndustryRow]) -> String {
    let mut s = String::from(
        "id,kind,source,name,unit,x,z,size,area_ha,load,year_from,year_to,out_x,out_z,out_unit,bod_kg,n_kg,p_kg,cl_kg,load_year,estimated\n",
    );
    for r in rows {
        let (ox, oz, ou) = match r.outflow {
            Some((p, u)) => (
                format!("{:.3}", p[0]),
                format!("{:.3}", p[1]),
                u.to_string(),
            ),
            None => (String::new(), String::new(), String::new()),
        };
        let rep = match &r.reported {
            Some(p) => format!(
                "{:.0},{:.0},{:.0},{:.0},{},{}",
                p.kg[0],
                p.kg[1],
                p.kg[2],
                p.kg[3],
                p.year,
                u8::from(p.estimated)
            ),
            None => ",,,,,".into(),
        };
        s.push_str(&format!(
            "{},{},{},{},{},{:.3},{:.3},{},{:.1},{:.0},{},{},{ox},{oz},{ou},{rep}\n",
            r.id,
            r.kind,
            r.source,
            r.name.replace(',', " "),
            r.unit,
            r.x,
            r.z,
            r.size,
            r.area_ha,
            r.load,
            r.year_from,
            r.year_to
        ));
    }
    s
}

/// Writes `<out>/landscape/settlements.csv` and, with a candidate list, `industry.csv`;
/// `reported_releases` is the region table of industrial releases to water (`eprtr_convert.py`)
/// whose facilities are in the candidate list as source `eprtr`.
/// Returns the numbers of settlements and industrial sites.
pub fn export_sites(
    catchment: &Path,
    out: &Path,
    params_file: &Path,
    candidates: Option<&Path>,
    reported_releases: Option<&Path>,
) -> Result<(usize, usize), String> {
    let params = SiteParams::parse(&read_text(params_file)?)?;
    let terrain = Terrain::load(out)?;
    let mut years = demand_years(out);
    if years.is_empty() {
        years = vec![1951, 1971, 1991, 2011, 2023];
    }
    let rows = settlements(catchment, out, &terrain, &years, &params)?;
    let dir = out.join("landscape");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    package_manifest::write(dir.join("settlements.csv"), settlements_csv(&rows, &years))
        .map_err(|e| e.to_string())?;
    let mut industrial = 0;
    if let Some(candidates) = candidates {
        // Municipality names for the factories, from the zone raster of the population.
        let pop_dir = catchment.join("population");
        let header: serde_json::Value =
            serde_json::from_str(&read_text(&pop_dir.join("population.json"))?)
                .map_err(|e| e.to_string())?;
        let (n_rows, n_cols) = (
            header["rows"].as_u64().unwrap_or(0) as usize,
            header["cols"].as_u64().unwrap_or(0) as usize,
        );
        let tf: Vec<f64> = header["transform"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_f64()).collect())
            .unwrap_or_default();
        let zones_text = read_text(&pop_dir.join("zones.csv"))?;
        let zt = Table::parse(&zones_text, "zones.csv")?;
        let by_code: HashMap<u32, String> = (0..zt.len())
            .filter_map(|r| {
                Some((
                    zt.cell(r, zt.column("code").ok()?).parse().ok()?,
                    zt.cell(r, zt.column("name").ok()?).to_string(),
                ))
            })
            .collect();
        let zone_raw = package_manifest::read(pop_dir.join("zones.bin"))
            .map_err(|e| format!("zones.bin: {e}"))?;
        let lookup = |x: f64, y: f64| -> Option<String> {
            if tf.len() != 6 {
                return None;
            }
            let (c, r) = (
                ((x - tf[0]) / tf[1]).floor() as i64,
                ((y - tf[3]) / tf[5]).floor() as i64,
            );
            if c < 0 || r < 0 || c as usize >= n_cols || r as usize >= n_rows {
                return None;
            }
            let k = (r as usize * n_cols + c as usize) * 4;
            let code = u32::from_le_bytes(zone_raw.get(k..k + 4)?.try_into().ok()?);
            by_code.get(&code).cloned()
        };
        let reported = match reported_releases {
            Some(path) => releases::parse_csv(&read_text(path)?)?,
            None => Vec::new(),
        };
        let sites = industry(candidates, out, &terrain, &lookup, &params, &reported)?;
        industrial = sites.len();
        package_manifest::write(dir.join("industry.csv"), industry_csv(&sites))
            .map_err(|e| e.to_string())?;
    }
    Ok((rows.len(), industrial))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_parameters_parse() {
        let text = include_str!("../../../regions/common/sites.toml");
        let p = SiteParams::parse(text).unwrap();
        assert_eq!(p.gap_blocks, 1);
        assert!(p.factory_size_area_ha[0] < p.factory_size_area_ha[1]);
    }

    #[test]
    fn components_join_across_the_gap_only() {
        // Two cores two blocks apart: joined with gap 1 (halos touch), separate with gap 0.
        let (bw, bh) = (8, 3);
        let mut core = vec![false; bw * bh];
        core[bw + 1] = true;
        core[bw + 3] = true;
        assert_eq!(components(&core, bw, bh, 1).len(), 1);
        assert_eq!(components(&core, bw, bh, 0).len(), 2);
        // Far apart stays separate.
        core[bw + 7] = true;
        assert_eq!(components(&core, bw, bh, 1).len(), 2);
    }

    #[test]
    fn block_sum_keeps_the_total() {
        let values: Vec<f32> = (0..16).map(|i| i as f32).collect();
        let (b, w, h) = block_sum(&values, 4, 4, 2);
        assert_eq!((w, h), (2, 2));
        assert!((b.iter().sum::<f64>() - 120.0).abs() < 1e-9);
    }

    fn params() -> SiteParams {
        SiteParams::parse(include_str!("../../../regions/common/sites.toml")).unwrap()
    }

    #[test]
    fn country_table_draws_only_named_towns() {
        assert!(!params().only_named);
        let country =
            SiteParams::parse(include_str!("../../../regions/common/sites-country.toml")).unwrap();
        assert!(country.only_named);
        assert_eq!(country.block_m, 200.0);
    }

    /// A 40 x 40 terrain with one river along z = 10 and a package header for it.
    fn fixture(name: &str) -> (std::path::PathBuf, Terrain) {
        let dir =
            std::env::temp_dir().join(format!("upstream-sites-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("terrain.json"),
            r#"{"origin_x": 1000.0, "origin_y": 50000.0, "cell_m": 250.0}"#,
        )
        .unwrap();
        let mut t = Terrain::flat_for_tests(40, 40);
        t.rivers = vec![vec![
            crate::terrain::RiverPoint(0.0, 10.0, 5.0),
            crate::terrain::RiverPoint(40.0, 10.0, 5.0),
        ]];
        (dir, t)
    }

    /// Metric position of display cell (x, z) of the fixture.
    fn at(x: f64, z: f64) -> (f64, f64) {
        (1000.0 + x * 250.0, 50000.0 - z * 250.0)
    }

    #[test]
    fn industry_merges_surveys_dates_sites_and_sizes_them() {
        let (dir, t) = fixture("industry");
        let (a, b, far) = (at(20.0, 12.0), at(20.1, 12.1), at(30.0, 30.0));
        // Site a: seen in 2000 and 2006 only (80 ha, 2 cells from the river). Site f: in all four
        // surveys (50 ha), 20 cells from the river. Plant w: 4000 persons, near the river.
        let csv = format!(
            "id,kind,source,year,name,x,y,area_m2,load\n\
             a0,factory,clc,2000,,{},{},800000,0\n\
             a1,factory,clc,2006,,{},{},820000,0\n\
             f0,factory,clc,1990,,{},{},500000,0\n\
             f1,factory,clc,2000,,{},{},500000,0\n\
             f2,factory,clc,2006,,{},{},500000,0\n\
             f3,factory,clc,2012,,{},{},500000,0\n\
             w0,plant,hydrowaste,0,Plant,{},{},0,4000\n",
            a.0,
            a.1,
            b.0,
            b.1,
            far.0,
            far.1,
            far.0,
            far.1,
            far.0,
            far.1,
            far.0,
            far.1,
            at(25.0, 11.0).0,
            at(25.0, 11.0).1
        );
        let file = dir.join("candidates.csv");
        fs::write(&file, csv).unwrap();
        let rows = industry(
            &file,
            &dir,
            &t,
            &|_, _| Some("Testtown".into()),
            &params(),
            &[],
        )
        .unwrap();
        let site = |id: &str| {
            rows.iter()
                .find(|r| r.id == id)
                .unwrap_or_else(|| panic!("{id}"))
        };
        // Polygons within merge_m are one site: a0 and a1.
        assert_eq!(rows.iter().filter(|r| r.kind == "factory").count(), 2);
        let a = site("a0");
        assert_eq!(a.size, 3, "80 ha is the largest class");
        assert_eq!(a.year_from, 1995, "first seen 2000, previous survey 1990");
        assert_eq!(a.year_to, 2009, "last seen 2006, next survey 2012");
        let (out, _) = a.outflow.expect("2 cells from the river");
        assert!((out[1] - 10.0).abs() < 1e-6);
        let f = site("f0");
        assert_eq!((f.year_from, f.year_to, f.size), (0, 0, 2));
        assert!(f.outflow.is_none(), "20 cells from the river");
        assert!(f.name.contains("Testtown"));
        let p = site("w0");
        assert_eq!((p.kind.as_str(), p.size), ("plant", 2));
        assert!(p.outflow.is_some());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sites_outside_the_unit_network_are_dropped() {
        let (dir, mut t) = fixture("outside");
        for u in t.unit.iter_mut().take(40 * 20) {
            *u = NO_UNIT; // the northern half
        }
        let p = at(10.0, 5.0);
        let csv = format!(
            "id,kind,source,year,name,x,y,area_m2,load\nn0,factory,clc,2018,,{},{},500000,0\n",
            p.0, p.1
        );
        let file = dir.join("c.csv");
        fs::write(&file, csv).unwrap();
        let rows = industry(&file, &dir, &t, &|_, _| None, &params(), &[]).unwrap();
        assert!(rows.is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn register_facilities_attach_to_polygons_or_stand_alone_and_reach_the_loader() {
        let (dir, t) = fixture("register");
        let (poly, gate, far) = (at(20.0, 12.0), at(20.5, 12.0), at(30.0, 30.0));
        // Polygon p (30 ha, size class 1 by area); facility E1 at the gate 125 m away reports
        // 20 t N per year (about 5 000 persons equivalent), E2 stands alone and reports metals
        // only (no model pollutant), E3 is a municipal-size nitrogen release outside any polygon.
        let csv = format!(
            "id,kind,source,year,name,x,y,area_m2,load\n\
             p0,factory,corine-121,2018,,{},{},300000,0\n\
             eprtr-E1,factory,eprtr,0,Synthetic Mill,{},{},0,0\n\
             eprtr-E2,factory,eprtr,0,Synthetic Foundry,{},{},0,0\n",
            poly.0, poly.1, gate.0, gate.1, far.0, far.1
        );
        let table = "facility,name,unit,pollutant,year,kg_yr,accidental_kg\n\
             E1,Synthetic Mill,0,tn,2019,20000,0\n\
             E1,Synthetic Mill,0,tn,2021,20000,0\n\
             E2,Synthetic Foundry,0,zn,2021,40,0\n";
        let file = dir.join("c.csv");
        fs::write(&file, csv).unwrap();
        let reported = releases::parse_csv(table).unwrap();
        let rows = industry(
            &file,
            &dir,
            &t,
            &|_, _| Some("Testtown".into()),
            &params(),
            &reported,
        )
        .unwrap();
        assert_eq!(rows.len(), 2, "E1 joins the polygon, E2 stands alone");
        let p = rows.iter().find(|r| r.id == "p0").unwrap();
        assert_eq!(p.source, "eprtr");
        assert_eq!(p.name, "Synthetic Mill");
        assert_eq!(
            p.size, 2,
            "5 000 persons equivalent is above the 2 500 threshold"
        );
        assert!((p.load - 20_000.0 * 1000.0 / 365.0 / 11.0).abs() < 1e-6);
        let rep = p.reported.as_ref().unwrap();
        assert_eq!((rep.year, rep.estimated), (2021, false));
        assert_eq!(rep.kg[1], 20_000.0);
        let e2 = rows.iter().find(|r| r.id == "eprtr-E2").unwrap();
        assert_eq!((e2.year_from, e2.year_to, e2.size, e2.load), (0, 0, 1, 0.0));
        assert_eq!(e2.reported.as_ref().unwrap().kg, [0.0; 4]);
        fs::create_dir_all(dir.join("landscape")).unwrap();
        fs::write(dir.join("landscape/industry.csv"), industry_csv(&rows)).unwrap();
        let loaded = crate::sites::Sites::load(&dir).unwrap();
        let l = loaded.industry.iter().find(|i| i.id == "p0").unwrap();
        assert_eq!(l.reported_kg.unwrap()[1], 20_000.0);
        assert_eq!(l.reported_year, 2021);
        assert!(!l.reported_estimated);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn csv_round_trips_through_the_loader() {
        let (dir, t) = fixture("csv");
        let p = at(20.0, 12.0);
        let file = dir.join("c.csv");
        fs::write(
            &file,
            format!(
                "id,kind,source,year,name,x,y,area_m2,load\nc0,factory,clc,2018,,{},{},500000,0\n",
                p.0, p.1
            ),
        )
        .unwrap();
        let rows = industry(&file, &dir, &t, &|_, _| None, &params(), &[]).unwrap();
        fs::create_dir_all(dir.join("landscape")).unwrap();
        fs::write(dir.join("landscape/industry.csv"), industry_csv(&rows)).unwrap();
        let loaded = crate::sites::Sites::load(&dir).unwrap();
        assert_eq!(loaded.industry.len(), 1);
        assert_eq!(loaded.industry[0].id, "c0");
        assert!(loaded.industry[0].outflow.is_some());
        fs::remove_dir_all(&dir).unwrap();
    }
}
