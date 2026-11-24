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
    sites_history::{self, BuiltHistory},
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
    /// Back-cast of the settlement pattern before the first population epoch (optional keys of
    /// `[settlements]`, `sites_history`): pseudo-area (km2) of the regional built-up ratio in the
    /// ratio of a settlement (`history_prior_km2`, default 4), margin around the blocks of a
    /// settlement in which its built-up area is counted (`history_margin_m`, default 1000) and the
    /// smallest extent ratio (`history_min_ratio`, default 0.1).
    pub history_prior_km2: f64,
    pub history_margin_m: f64,
    pub history_min_ratio: f64,
    /// A site of the region's industrial history table belongs to the nearest land-cover polygon
    /// site within this distance, m (`[industry] history_match_m`, default 1500: the position of a
    /// works in the table is its gate or main building, large premises reach farther).
    pub history_match_m: f64,
    /// Wastewater plants serving fewer persons are not drawn (`[industry] min_plant_persons`,
    /// default 0: all).
    pub min_plant_persons: f64,
    /// GeoNames feature codes of places that never name a settlement abroad
    /// (`settlements.places_skip`, default: sections, historical, abandoned and destroyed places).
    pub places_skip: Vec<String>,
    /// A settlement abroad without a place inside its blocks takes the most populous place within
    /// this distance of its centre, m (`settlements.place_radius_m`, default 3000).
    pub place_radius_m: f64,
    /// Industrial sites abroad from the non-residential built-up surface (`[industry_abroad]`);
    /// `None` without the section.
    pub abroad: Option<AbroadIndustry>,
}

/// Selection of the industrial sites abroad (`[industry_abroad]` of the sites table): blocks
/// outside every municipality of the population tables whose non-residential built-up surface
/// (`population/nres-<epoch>.bin`) covers at least `min_share` of the block and that hold at most
/// `max_persons_per_m2` residents per m2 of it (industrial and commercial estates, not town
/// centres); 8-neighbour components of at least `min_area_ha` in an epoch are sites.
#[derive(Clone, Debug, PartialEq)]
pub struct AbroadIndustry {
    pub min_share: f64,
    pub max_persons_per_m2: f64,
    pub min_area_ha: f64,
    /// The site is named after the most populous place within this distance, m (else the
    /// nearest place).
    pub name_radius_m: f64,
}

/// Feature codes of `settlements.places_skip` when the table does not set them (GeoNames:
/// section of a place, historical, abandoned, destroyed, religious centre).
const PLACES_SKIP: [&str; 5] = ["PPLX", "PPLH", "PPLQ", "PPLW", "PPLCH"];

/// The municipalities of the population tables (`population/zones.csv`): code, name and whether
/// the municipality lies abroad (column `country`, the ISO 3166 alpha-3 code of a neighbour's
/// municipality; empty or missing for the region's own). Municipalities abroad scale the
/// population to their census like the own ones, but they name no settlement or factory (the
/// towns abroad take the names of `places.csv`) and their blocks count as abroad for the
/// industrial estates.
struct Zones {
    codes: Vec<u32>,
    names: Vec<String>,
    abroad: Vec<bool>,
}

impl Zones {
    fn read(pop_dir: &Path) -> Result<Self, String> {
        let text = read_text(&pop_dir.join("zones.csv"))?;
        let t = Table::parse(&text, "zones.csv")?;
        let (code_col, name_col) = (t.column("code")?, t.column("name")?);
        let country = t.column("country").ok();
        Ok(Self {
            codes: (0..t.len())
                .map(|r| t.cell(r, code_col).parse().unwrap_or(0))
                .collect(),
            names: (0..t.len())
                .map(|r| t.cell(r, name_col).to_string())
                .collect(),
            abroad: (0..t.len())
                .map(|r| country.is_some_and(|c| !t.cell(r, c).is_empty()))
                .collect(),
        })
    }

    fn index_of(&self) -> HashMap<u32, usize> {
        self.codes
            .iter()
            .enumerate()
            .map(|(i, &c)| (c, i))
            .collect()
    }

    /// True for a zone index of a municipality abroad and for blocks in no municipality.
    fn is_abroad(&self, zone: usize) -> bool {
        self.abroad.get(zone).copied().unwrap_or(true)
    }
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
            history_prior_km2: num("settlements", "history_prior_km2").unwrap_or(4.0),
            history_margin_m: num("settlements", "history_margin_m").unwrap_or(1000.0),
            history_min_ratio: num("settlements", "history_min_ratio").unwrap_or(0.1),
            history_match_m: num("industry", "history_match_m").unwrap_or(1500.0),
            min_plant_persons: num("industry", "min_plant_persons").unwrap_or(0.0),
            places_skip: t
                .get("settlements")
                .and_then(|s| s.get("places_skip"))
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_else(|| PLACES_SKIP.iter().map(|s| s.to_string()).collect()),
            place_radius_m: num("settlements", "place_radius_m").unwrap_or(3000.0),
            abroad: match t.get("industry_abroad") {
                None => None,
                Some(_) => Some(AbroadIndustry {
                    min_share: num("industry_abroad", "min_share")?,
                    max_persons_per_m2: num("industry_abroad", "max_persons_per_m2")?,
                    min_area_ha: num("industry_abroad", "min_area_ha")?,
                    name_radius_m: num("industry_abroad", "name_radius_m")?,
                }),
            },
        })
    }
}

/// A populated place of `population/places.csv` (GeoNames, `pipeline/sites_abroad.py`).
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub id: u32,
    pub name: String,
    /// ISO 3166 alpha-2 code.
    pub country: String,
    pub population: f64,
    /// Position in the metric CRS of the population grid.
    pub x: f64,
    pub y: f64,
}

/// The places of `<pop_dir>/places.csv` without the feature codes of `skip`; none without the
/// file.
fn read_places(pop_dir: &Path, skip: &[String]) -> Result<Vec<Place>, String> {
    let path = pop_dir.join("places.csv");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = read_text(&path)?;
    let t = Table::parse(&text, "places.csv")?;
    let (c_name, c_country, c_feature) = (
        t.column("name")?,
        t.column("country")?,
        t.column("feature")?,
    );
    let mut out = Vec::new();
    for r in 0..t.len() {
        if skip.iter().any(|s| s == t.cell(r, c_feature)) {
            continue;
        }
        out.push(Place {
            id: t.number(r, "id")? as u32,
            name: t.cell(r, c_name).to_string(),
            country: t.cell(r, c_country).to_string(),
            population: t.number(r, "population")?,
            x: t.number(r, "x")?,
            y: t.number(r, "y")?,
        });
    }
    Ok(out)
}

/// The most populous of `places` within `radius` m of `p` (ties: the nearer one).
fn largest_place_near(places: &[Place], p: [f64; 2], radius: f64) -> Option<&Place> {
    places
        .iter()
        .map(|q| (q, (q.x - p[0]).hypot(q.y - p[1])))
        .filter(|(_, d)| *d <= radius)
        .max_by(|a, b| {
            a.0.population
                .total_cmp(&b.0.population)
                .then(b.1.total_cmp(&a.1))
        })
        .map(|(q, _)| q)
}

/// The nearest of `places` to `p`.
fn nearest_place(places: &[Place], p: [f64; 2]) -> Option<&Place> {
    places.iter().min_by(|a, b| {
        (a.x - p[0])
            .hypot(a.y - p[1])
            .total_cmp(&(b.x - p[0]).hypot(b.y - p[1]))
    })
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
    /// Drawn extent at the campaign years: the footprint semi-axes are scaled by this factor
    /// (square root of the built blocks of the year over the most of any year), 1 when the
    /// settlement is largest.
    pub extent: Vec<f64>,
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
    settlements_with_history(catchment, display, terrain, years, params, None)
}

/// Smallest drawn extent of a settlement (factor of its footprint semi-axes).
const MIN_EXTENT: f64 = 0.15;

/// [`settlements`] with the back-cast of the pattern before the first population epoch from a
/// historical built-up extent (module documentation of [`crate::sites_history`]): in a year
/// before the first epoch every settlement keeps its densest blocks of the first epoch in
/// proportion to its extent ratio (`population::core_weights`), the persons of the dropped blocks
/// leave the zone total of the pattern, so the census population of the municipality is spread
/// over the kept blocks. Blocks outside every settlement keep their value.
pub fn settlements_with_history(
    catchment: &Path,
    display: &Path,
    terrain: &Terrain,
    years: &[i32],
    params: &SiteParams,
    history: Option<&BuiltHistory>,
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
    let zones = Zones::read(&pop_dir)?;
    let (codes, names) = (&zones.codes, &zones.names);
    let index_of = zones.index_of();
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

    // Centre of a block, metric.
    let pos = |k: usize| {
        [
            tf[0] + ((k % bw) as f64 + 0.5) * block_m,
            tf[3] + ((k / bw) as f64 + 0.5) * tf[5] * block_m / tf[1],
        ]
    };

    // Extent ratios of the settlements before the first epoch (back-cast), at the history years.
    let first_epoch = f64::from(*epochs.first().ok_or("no population epochs")?);
    let (history_years, history_ratios) = match history {
        Some(h) => {
            let margin = params.history_margin_m + block_m / 2.0;
            let boxes: Vec<[f64; 4]> = clusters
                .iter()
                .map(|c| {
                    let mut b = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
                    for &k in &c.blocks {
                        let p = pos(k);
                        b = [
                            b[0].min(p[0]),
                            b[1].max(p[0]),
                            b[2].min(p[1]),
                            b[3].max(p[1]),
                        ];
                    }
                    [b[0] - margin, b[1] + margin, b[2] - margin, b[3] + margin]
                })
                .collect();
            let (y, _, per) = h.ratios(
                &boxes,
                epochs[0] as i32,
                params.history_prior_km2 * 1e6,
                params.history_min_ratio,
            );
            (y, per)
        }
        None => (Vec::new(), vec![Vec::new(); clusters.len()]),
    };

    // Block populations per year (the demand method, with the back-cast before the first epoch)
    // and the built blocks of every settlement (blocks of at least `min_block_persons` in the
    // pattern of the year, weighted by the kept share).
    let epoch_years: Vec<f64> = epochs.iter().map(|&e| f64::from(e)).collect();
    let mut year_blocks: Vec<Vec<f64>> = Vec::with_capacity(years.len());
    let mut year_built: Vec<Vec<f64>> = Vec::with_capacity(years.len());
    for &y in years {
        let t = f64::from(y) + 0.5;
        let blend = population::epoch_blend(&epoch_years, t);
        let full_total: Vec<f64> = epoch_total
            .iter()
            .map(|e| blend.apply(e[blend.lower], e[blend.upper]))
            .collect();
        let mut raw_total = full_total.clone();
        let mut keep: Vec<f64> = Vec::new();
        if t < first_epoch && !history_years.is_empty() {
            keep = vec![1.0; bw * bh];
            for (c, ratios) in clusters.iter().zip(&history_ratios) {
                let ratio = sites_history::ratio_at(&history_years, ratios, first_epoch, t);
                let density: Vec<f64> = c.blocks.iter().map(|&k| grids[0][k]).collect();
                for (&k, w) in c
                    .blocks
                    .iter()
                    .zip(population::core_weights(&density, ratio))
                {
                    keep[k] = w;
                }
            }
            // The persons of the dropped blocks leave the zone total of the pattern.
            for k in 0..bw * bh {
                if let Some(total) = raw_total.get_mut(block_zone[k]) {
                    *total -= grids[0][k] * (1.0 - keep[k]);
                }
            }
        }
        let kept = |k: usize| keep.get(k).copied().unwrap_or(1.0);
        let factor: Vec<f64> = codes
            .iter()
            .enumerate()
            .map(|(z, c)| {
                // Without observations the municipality keeps its grid total, spread over the
                // kept blocks.
                let target = series
                    .get(c)
                    .and_then(|s| population::interpolate(s, t))
                    .unwrap_or(full_total[z]);
                if raw_total[z] > 0.0 {
                    target / raw_total[z]
                } else {
                    0.0
                }
            })
            .collect();
        let full = |k: usize| blend.apply(grids[blend.lower][k], grids[blend.upper][k]);
        let raw = |k: usize| full(k) * kept(k);
        let mut blocks: Vec<f64> = (0..bw * bh)
            .map(|k| raw(k) * factor.get(block_zone[k]).copied().unwrap_or(1.0))
            .collect();
        // Blocks outside every municipality of the tables have no census to spread: the settlement
        // keeps the persons of its part abroad and concentrates them in the kept blocks, as the
        // demand tables keep the pattern of the first epoch.
        if !keep.is_empty() {
            for c in &clusters {
                let abroad = || {
                    c.blocks
                        .iter()
                        .copied()
                        .filter(|&k| block_zone[k] >= codes.len())
                };
                let (all, kept_sum): (f64, f64) =
                    abroad().fold((0.0, 0.0), |a, k| (a.0 + full(k), a.1 + raw(k)));
                if kept_sum > 0.0 {
                    for k in abroad() {
                        blocks[k] *= all / kept_sum;
                    }
                }
            }
        }
        year_blocks.push(blocks);
        year_built.push(
            clusters
                .iter()
                .map(|c| {
                    c.blocks
                        .iter()
                        .filter(|&&k| {
                            blend.apply(grids[blend.lower][k], grids[blend.upper][k])
                                >= params.min_block_persons
                        })
                        .map(|&k| kept(k))
                        .sum()
                })
                .collect(),
        );
    }

    // Places that name the settlements abroad: the most populous place inside the blocks of a
    // settlement, else the most populous within `place_radius_m` of its centre.
    let places = read_places(&pop_dir, &params.places_skip)?;
    let mut place_in: Vec<Option<usize>> = vec![None; clusters.len()];
    if !places.is_empty() {
        let mut cluster_of = vec![usize::MAX; bw * bh];
        for (ci, c) in clusters.iter().enumerate() {
            for &k in &c.blocks {
                cluster_of[k] = ci;
            }
        }
        for (pi, q) in places.iter().enumerate() {
            let (col, row) = (
                ((q.x - tf[0]) / block_m).floor(),
                ((q.y - tf[3]) / (tf[5] * f as f64)).floor(),
            );
            if col < 0.0 || row < 0.0 || col as usize >= bw || row as usize >= bh {
                continue;
            }
            let ci = cluster_of[row as usize * bw + col as usize];
            if ci == usize::MAX {
                continue;
            }
            let better = place_in[ci].is_none_or(|b: usize| {
                q.population > places[b].population
                    || (q.population == places[b].population && q.id < places[b].id)
            });
            if better {
                place_in[ci] = Some(pi);
            }
        }
    }

    let newest = grids.last().ok_or("no population epochs")?;
    let mut out = Vec::new();
    for (ci, c) in clusters.iter().enumerate() {
        let population: Vec<f64> = year_blocks
            .iter()
            .map(|b| c.blocks.iter().map(|&k| b[k]).sum())
            .collect();
        if population.iter().all(|&p| p < params.min_population) {
            continue;
        }
        let built: Vec<f64> = year_built.iter().map(|b| b[ci]).collect();
        let most = built.iter().copied().fold(0.0, f64::max);
        let extent = built
            .iter()
            .map(|&b| {
                if most > 0.0 {
                    (b / most).sqrt().clamp(MIN_EXTENT, 1.0)
                } else {
                    1.0
                }
            })
            .collect();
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
        // Municipality with the largest share of the core; the part abroad (in no municipality or
        // in municipalities abroad) counts as one competitor.
        let mut share: HashMap<usize, f64> = HashMap::new();
        for &k in &c.core {
            let z = block_zone[k];
            let key = if zones.is_abroad(z) { usize::MAX } else { z };
            *share.entry(key).or_default() += newest[k] + 1e-6;
        }
        let zone = share
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|a| a.0)
            .unwrap_or(usize::MAX);
        let place = place_in[ci]
            .map(|pi| &places[pi])
            .or_else(|| largest_place_near(&places, centre, params.place_radius_m));
        let (name, code) = if zone < names.len() {
            (names[zone].clone(), codes[zone])
        } else if let Some(q) = place {
            // Abroad: named after the place; its GeoNames id groups the settlements of one name.
            (q.name.clone(), q.id)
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
            extent,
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
    /// Sector of a dated works of the region's history table (steel, paper, mine, power, ...);
    /// empty otherwise.
    pub sector: String,
    /// Size class steps `(from year, class)` of a dated works; empty: `size` in every year.
    pub sizes: Vec<(i32, u8)>,
    /// Reference of the dates (URLs of the history table, separated by " | ").
    pub reference: String,
    /// Kind of the dates `year_from`, `year_to`: "record" (history table), "survey" (between
    /// land-cover surveys), "estimated" (plants dated by the national treatment share), empty
    /// when the site has no dates.
    pub dates: String,
}

/// A works of the region's industrial history table (candidate rows with an `opened` year).
#[derive(Clone, Debug)]
struct HistoryRecord {
    id: String,
    name: String,
    sector: String,
    opened: i32,
    closed: Option<i32>,
    size: u8,
    sizes: Vec<(i32, u8)>,
    reference: String,
    /// Matching distance of this record, m (the table's `match_m`; default `history_match_m`;
    /// 0: never joins a polygon, for mines and other works outside the polygon class).
    match_m: Option<f64>,
    x: f64,
    y: f64,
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
    industry_with_history(
        candidates, display, terrain, zone_names, params, reported, None,
    )
}

/// [`industry`] with the history of the sites (`docs/modules/sites.md`, History):
/// - candidate `factory` rows with an `opened` year (the region's industrial history table,
///   `industry_download.py --history`) join the nearest land-cover polygon site within
///   `history_match_m` (the site keeps the polygon position and area and takes the name, sector,
///   years and size steps of the record) or stand alone at their own position;
/// - candidate `plant-date` rows (first operation years of wastewater plants from the region
///   table) date the nearest plant within the curve's `match_m`; the other plants are dated by
///   the national treatment share `plants` ([`sites_history::PlantCurve::date`]) and marked
///   estimated. Without a curve they stand from the start, as before.
#[allow(clippy::too_many_arguments)]
pub fn industry_with_history(
    candidates: &Path,
    display: &Path,
    terrain: &Terrain,
    zone_names: &dyn Fn(f64, f64) -> Option<String>,
    params: &SiteParams,
    reported: &[Release],
    plants: Option<&sites_history::PlantCurve>,
) -> Result<Vec<IndustryRow>, String> {
    let disp = Display::read(display)?;
    let text = read_text(candidates)?;
    let t = Table::parse(&text, "industry candidates")?;
    let col = |n: &str| t.column(n);
    let (c_id, c_kind, c_src, c_name) = (col("id")?, col("kind")?, col("source")?, col("name")?);
    // Optional columns of the dated records (absent in older candidate lists).
    let opt = |r: usize, n: &str| -> String {
        t.column(n)
            .ok()
            .map(|c| t.cell(r, c).to_string())
            .unwrap_or_default()
    };
    let opened = |r: usize| opt(r, "opened").parse::<i32>().ok().filter(|&y| y > 0);
    let surveys: Vec<i32> = {
        let mut y: Vec<i32> = (0..t.len())
            .filter(|&r| {
                t.cell(r, c_kind) == "factory" && t.cell(r, c_src) != "eprtr" && opened(r).is_none()
            })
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
        /// The works of the history table this site is.
        history: Option<HistoryRecord>,
    }
    let ref_year = releases::latest_year(reported);
    let loads: HashMap<String, FacilityLoad> = releases::facility_loads(reported, ref_year)
        .into_iter()
        .map(|f| (facility_site_id(&f.facility), f))
        .collect();
    let mut register: Vec<(String, String, f64, f64)> = Vec::new();
    let mut records: Vec<HistoryRecord> = Vec::new();
    let mut plant_dates: Vec<([f64; 2], i32)> = Vec::new();
    // Plants: candidate row, site, discharge, unit, persons served.
    #[allow(clippy::type_complexity)]
    let mut plant_rows: Vec<(usize, [f64; 2], Option<([f64; 2], u16)>, u16, f64)> = Vec::new();
    let mut unseen_plants: Vec<f64> = Vec::new();
    let mut groups: Vec<Group> = Vec::new();
    for r in 0..t.len() {
        let (x, y) = (t.number(r, "x")?, t.number(r, "y")?);
        match t.cell(r, c_kind) {
            "plant-date" => {
                if let Some(year) = opened(r) {
                    plant_dates.push(([x, y], year));
                }
            }
            "factory" if opened(r).is_some() => {
                let sizes = sites_history::parse_sizes(&opt(r, "sizes"))
                    .map_err(|e| format!("industry candidates {}: {e}", t.cell(r, c_id)))?;
                let size = opt(r, "size").parse::<u8>().unwrap_or(1).clamp(1, 3);
                records.push(HistoryRecord {
                    id: t.cell(r, c_id).to_string(),
                    name: t.cell(r, c_name).to_string(),
                    sector: opt(r, "sector"),
                    opened: opened(r).unwrap_or(0),
                    closed: opt(r, "closed").parse::<i32>().ok().filter(|&y| y > 0),
                    size,
                    sizes,
                    reference: opt(r, "ref"),
                    match_m: opt(r, "match_m").parse::<f64>().ok(),
                    x,
                    y,
                });
            }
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
                        history: None,
                    });
                }
            }
            // Plants of the country outside the grid: only their persons count in the national
            // ranking of the plant dating.
            "plant-ref" => unseen_plants.push(t.number(r, "load")?),
            "plant" => {
                let load = t.number(r, "load")?;
                if load < params.min_plant_persons {
                    unseen_plants.push(load);
                    continue;
                }
                let site = disp.cell(x, y);
                let outflow = nearest_river_point(terrain, site)
                    .filter(|b| b.1 <= reach)
                    .and_then(|b| unit_at(terrain, b.0).map(|u| (b.0, u)));
                let unit = unit_at(terrain, site).or(outflow.map(|o| o.1));
                let Some(unit) = unit else {
                    unseen_plants.push(load);
                    continue;
                };
                plant_rows.push((r, [x, y], outflow, unit, load));
            }
            other => return Err(format!("industry candidates: unknown kind {other:?}")),
        }
    }
    // Plants: the recorded first year of the nearest dated plant within the curve's distance, the
    // others along the national treatment share.
    if !plant_rows.is_empty() {
        let match_m = plants.map_or(3000.0, |c| c.match_m);
        let mut known: Vec<Option<i32>> = vec![None; plant_rows.len()];
        // Each dated plant goes to its nearest plant (one each).
        for (p, year) in &plant_dates {
            let best = plant_rows
                .iter()
                .enumerate()
                .filter(|(i, _)| known[*i].is_none())
                .map(|(i, row)| (i, (row.1[0] - p[0]).hypot(row.1[1] - p[1])))
                .filter(|(_, dist)| *dist <= match_m)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = best {
                known[i] = Some(*year);
            }
        }
        // The ranking runs over every plant of the list (the country's, with the plants that are
        // not drawn), so a plant gets the same year in every package.
        let mut persons: Vec<f64> = plant_rows.iter().map(|p| p.4).collect();
        persons.extend(&unseen_plants);
        known.resize(persons.len(), None);
        let dated: Vec<(i32, bool)> = match plants {
            Some(curve) => curve.date(&persons, &known),
            None => known.iter().map(|k| (k.unwrap_or(0), false)).collect(),
        };
        for ((r, p, outflow, unit, load), (year, estimated)) in plant_rows.into_iter().zip(dated) {
            let site = disp.cell(p[0], p[1]);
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
                year_from: year,
                year_to: 0,
                outflow,
                reported: None,
                sector: String::new(),
                sizes: Vec::new(),
                reference: String::new(),
                dates: match (year, estimated) {
                    (0, _) => String::new(),
                    (_, true) => "estimated".into(),
                    (_, false) => "record".into(),
                },
            });
        }
    }
    // Works of the history table join land-cover polygon sites within their matching distance
    // (`match_m` of the record, else `history_match_m`; the position of a works in the table is
    // often its town), closest pairs first, one works per site and one site per works (so two
    // neighbouring works do not both reach for the same polygon); the polygon keeps its position
    // and area. The others stand alone at their own position.
    records.sort_by(|a, b| a.id.cmp(&b.id));
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (ri, rec) in records.iter().enumerate() {
        let reach = rec.match_m.unwrap_or(params.history_match_m);
        for (gi, g) in groups.iter().enumerate() {
            let d = (g.x - rec.x).hypot(g.y - rec.y);
            if !g.standalone && d <= reach {
                pairs.push((d, ri, gi));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut placed: Vec<Option<usize>> = vec![None; records.len()];
    let mut taken = vec![false; groups.len()];
    for (_, ri, gi) in pairs {
        if placed[ri].is_none() && !taken[gi] {
            placed[ri] = Some(gi);
            taken[gi] = true;
        }
    }
    for (rec, place) in records.into_iter().zip(placed) {
        match place {
            Some(gi) => groups[gi].history = Some(rec),
            None => groups.push(Group {
                x: rec.x,
                y: rec.y,
                area: 0.0,
                first: 0,
                last: 0,
                id: rec.id.clone(),
                source: "history".into(),
                facilities: Vec::new(),
                standalone: true,
                history: Some(rec),
            }),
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
                history: None,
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
        let mut size = 1
            + u8::from(ha >= params.factory_size_area_ha[0] || pe >= params.plant_size_persons[0])
            + u8::from(ha >= params.factory_size_area_ha[1] || pe >= params.plant_size_persons[1]);
        let before = surveys.iter().rev().find(|&&s| s < g.first);
        let after = surveys.iter().find(|&&s| s > g.last);
        let year_from = if g.standalone || Some(g.first) == first_survey {
            0
        } else {
            before.map_or(0, |&b| (b + g.first) / 2)
        };
        let mut year_to = if g.standalone || Some(g.last) == last_survey {
            0
        } else {
            after.map_or(0, |&a| (g.last + a) / 2)
        };
        let mut year_from = year_from;
        let mut dates = if year_from != 0 || year_to != 0 {
            "survey".to_string()
        } else {
            String::new()
        };
        let (mut sector, mut sizes, mut reference) = (String::new(), Vec::new(), String::new());
        if let Some(rec) = &g.history {
            // The record wins over the surveys: a works can stand on a polygon that is mapped
            // before it opened or after it closed (another firm on the premises).
            year_from = rec.opened;
            year_to = rec.closed.unwrap_or(0);
            dates = "record".into();
            size = rec.sizes.iter().map(|s| s.1).fold(rec.size, u8::max);
            sector = rec.sector.clone();
            sizes = rec.sizes.clone();
            reference = rec.reference.clone();
        }
        let place = zone_names(g.x, g.y).unwrap_or_default();
        let biggest = g.facilities.iter().max_by(|a, b| {
            let (pa, pb) = (
                a.1.population_equivalent(&emission),
                b.1.population_equivalent(&emission),
            );
            pa.total_cmp(&pb).then_with(|| b.0.cmp(&a.0))
        });
        let name = match biggest {
            _ if g.history.is_some() => g
                .history
                .as_ref()
                .map(|h| h.name.clone())
                .unwrap_or_default(),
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
            source: if !g.facilities.is_empty() {
                "eprtr".into()
            } else if g.history.is_some() {
                "history".into()
            } else {
                g.source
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
            sector,
            sizes,
            reference,
            dates,
        });
    }
    rows.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.id.cmp(&b.id)));
    Ok(rows)
}

/// Industrial sites abroad (`[industry_abroad]`, docs/modules/sites.md, "Sites abroad"): the
/// non-residential built-up surface of the GHSL epochs (`population/nres-<epoch>.bin`, m2 per
/// grid cell, with `nres.json`) summed to blocks of `block_m`; blocks outside every municipality
/// of the population tables with at least `min_share` of their area non-residential and at most
/// `max_persons_per_m2` residents per m2 of it are cores; the 8-neighbour components of the cores
/// of all epochs are candidate sites. A site stands in the epochs whose cores in it cover at
/// least `min_area_ha`: from the middle between the epoch before and its first epoch (from the
/// start when that is the first epoch) to the middle after its last one (to the end when that is
/// the last). Position: the surface-weighted centre of its cores in its last epoch; area: theirs;
/// name: "Industrial area near" the most populous place within `name_radius_m` (else the nearest
/// place). Empty without the files.
pub fn industry_abroad(
    catchment: &Path,
    display: &Path,
    terrain: &Terrain,
    params: &SiteParams,
) -> Result<Vec<IndustryRow>, String> {
    let Some(ab) = &params.abroad else {
        return Ok(Vec::new());
    };
    let pop_dir = catchment.join("population");
    if !pop_dir.join("nres.json").exists() {
        return Ok(Vec::new());
    }
    let disp = Display::read(display)?;
    let header: serde_json::Value =
        serde_json::from_str(&read_text(&pop_dir.join("population.json"))?)
            .map_err(|e| format!("population.json: {e}"))?;
    let nres: serde_json::Value = serde_json::from_str(&read_text(&pop_dir.join("nres.json"))?)
        .map_err(|e| format!("nres.json: {e}"))?;
    let rows = header["rows"].as_u64().ok_or("population.json: rows")? as usize;
    let cols = header["cols"].as_u64().ok_or("population.json: cols")? as usize;
    let tf: Vec<f64> = header["transform"]
        .as_array()
        .ok_or("population.json: transform")?
        .iter()
        .filter_map(|v| v.as_f64())
        .collect();
    if tf.len() != 6
        || nres["rows"].as_u64() != Some(rows as u64)
        || nres["cols"].as_u64() != Some(cols as u64)
    {
        return Err("nres.json and the population grid differ".into());
    }
    let pop_epochs: Vec<u32> = header["epochs"]
        .as_array()
        .ok_or("population.json: epochs")?
        .iter()
        .filter_map(|e| e.as_u64().map(|v| v as u32))
        .collect();
    let epochs: Vec<u32> = nres["epochs"]
        .as_array()
        .ok_or("nres.json: epochs")?
        .iter()
        .filter_map(|e| e.as_u64().map(|v| v as u32))
        .collect();
    if epochs.is_empty() || pop_epochs.is_empty() {
        return Ok(Vec::new());
    }
    let f = (params.block_m / tf[1]).round().max(1.0) as usize;
    let block_m = tf[1] * f as f64;
    let block_m2 = block_m * block_m;
    let block_ha = block_m2 / 1e4;

    // Blocks abroad: the cell at the centre of the block lies in no municipality of the tables or in
    // a municipality abroad.
    let zones = Zones::read(&pop_dir)?;
    let index_of = zones.index_of();
    let zone_raw =
        package_manifest::read(pop_dir.join("zones.bin")).map_err(|e| format!("zones.bin: {e}"))?;
    let zone_cells: Vec<u32> = zone_raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    if zone_cells.len() != rows * cols {
        return Err("zones.bin and the population grid differ in size".into());
    }
    let (bw, bh) = (cols / f, rows / f);
    let abroad: Vec<bool> = (0..bw * bh)
        .map(|k| {
            let (x, y) = ((k % bw) * f + f / 2, (k / bw) * f + f / 2);
            index_of
                .get(&zone_cells[y * cols + x])
                .is_none_or(|&z| zones.is_abroad(z))
        })
        .collect();

    // Cores per epoch; the residents of the population epoch nearest to it.
    let mut cores: Vec<Vec<bool>> = Vec::new();
    let mut surfaces: Vec<Vec<f64>> = Vec::new();
    for &e in &epochs {
        let (surface, _, _) = block_sum(
            &read_f32(&pop_dir.join(format!("nres-{e}.bin")))?,
            rows,
            cols,
            f,
        );
        let pe = *pop_epochs
            .iter()
            .min_by_key(|&&p| (i64::from(p) - i64::from(e)).abs())
            .unwrap_or(&e);
        let (people, _, _) = block_sum(
            &read_f32(&pop_dir.join(format!("ghsl-{pe}.bin")))?,
            rows,
            cols,
            f,
        );
        cores.push(
            (0..bw * bh)
                .map(|k| {
                    abroad[k]
                        && surface[k] >= ab.min_share * block_m2
                        && people[k] <= ab.max_persons_per_m2 * surface[k]
                })
                .collect(),
        );
        surfaces.push(surface);
    }
    let union: Vec<bool> = (0..bw * bh).map(|k| cores.iter().any(|c| c[k])).collect();
    let places = read_places(&pop_dir, &params.places_skip)?;
    let pos = |k: usize| {
        [
            tf[0] + ((k % bw) as f64 + 0.5) * block_m,
            tf[3] + ((k / bw) as f64 + 0.5) * tf[5] * f as f64,
        ]
    };
    let reach = params.river_reach_cells;
    let mut out = Vec::new();
    for c in components(&union, bw, bh, 0) {
        let area: Vec<f64> = cores
            .iter()
            .map(|core| c.blocks.iter().filter(|&&k| core[k]).count() as f64 * block_ha)
            .collect();
        let present: Vec<usize> = (0..epochs.len())
            .filter(|&e| area[e] >= ab.min_area_ha)
            .collect();
        let (Some(&first), Some(&last)) = (present.first(), present.last()) else {
            continue;
        };
        let (mut w, mut sx, mut sy) = (0.0, 0.0, 0.0);
        for &k in c.blocks.iter().filter(|&&k| cores[last][k]) {
            let (p, v) = (pos(k), surfaces[last][k]);
            w += v;
            sx += v * p[0];
            sy += v * p[1];
        }
        if w <= 0.0 {
            continue;
        }
        let centre = [sx / w, sy / w];
        let site = disp.cell(centre[0], centre[1]);
        let Some(unit) = unit_at(terrain, site) else {
            continue;
        };
        let outflow = nearest_river_point(terrain, site)
            .filter(|b| b.1 <= reach)
            .and_then(|b| unit_at(terrain, b.0).map(|u| (b.0, u)));
        let ha = area[last];
        let size = 1
            + u8::from(ha >= params.factory_size_area_ha[0])
            + u8::from(ha >= params.factory_size_area_ha[1]);
        let year_from = if first == 0 {
            0
        } else {
            ((epochs[first - 1] + epochs[first]) / 2) as i32
        };
        let year_to = if last + 1 == epochs.len() {
            0
        } else {
            ((epochs[last] + epochs[last + 1]) / 2) as i32
        };
        let place = largest_place_near(&places, centre, ab.name_radius_m)
            .or_else(|| nearest_place(&places, centre));
        out.push(IndustryRow {
            id: format!("nres-{}", out.len()),
            kind: "factory".into(),
            source: "ghsl-nres".into(),
            name: place.map_or_else(
                || "Industrial area".to_string(),
                |q| format!("Industrial area near {}", q.name),
            ),
            unit,
            x: site[0],
            z: site[1],
            size,
            area_ha: ha,
            load: 0.0,
            year_from,
            year_to,
            outflow,
            reported: None,
            sector: String::new(),
            sizes: Vec::new(),
            reference: String::new(),
            dates: if year_from != 0 || year_to != 0 {
                "built".into()
            } else {
                String::new()
            },
        });
    }
    Ok(out)
}

fn settlements_csv(rows: &[SettlementRow], years: &[i32]) -> String {
    let mut s = String::from("id,name,municipality,unit,x,z,major_cells,minor_cells,angle_deg");
    for y in years {
        s.push_str(&format!(",pop_{y}"));
    }
    for y in years {
        s.push_str(&format!(",demand_{y}"));
    }
    for y in years {
        s.push_str(&format!(",ext_{y}"));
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
        for e in &r.extent {
            s.push_str(&format!(",{e:.3}"));
        }
        s.push('\n');
    }
    s
}

fn industry_csv(rows: &[IndustryRow]) -> String {
    let mut s = String::from(
        "id,kind,source,name,unit,x,z,size,area_ha,load,year_from,year_to,out_x,out_z,out_unit,bod_kg,n_kg,p_kg,cl_kg,load_year,estimated,sector,sizes,dates,ref\n",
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
            "{},{},{},{},{},{:.3},{:.3},{},{:.1},{:.0},{},{},{ox},{oz},{ou},{rep},{},{},{},{}\n",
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
            r.year_to,
            r.sector.replace(',', " "),
            sites_history::format_sizes(&r.sizes),
            r.dates,
            r.reference.replace(',', " ")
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
    export_sites_with_history(
        catchment,
        out,
        params_file,
        candidates,
        reported_releases,
        None,
        None,
    )
}

/// [`export_sites`] with the history inputs: `built` is a land-cover manifest whose `history`
/// list holds the built-up reconstruction for the back-cast of the settlements
/// ([`settlements_with_history`]), `site_history` the region's history table with the national
/// treatment share that dates the wastewater plants ([`industry_with_history`]).
pub fn export_sites_with_history(
    catchment: &Path,
    out: &Path,
    params_file: &Path,
    candidates: Option<&Path>,
    reported_releases: Option<&Path>,
    built: Option<&Path>,
    site_history: Option<&Path>,
) -> Result<(usize, usize), String> {
    let params = SiteParams::parse(&read_text(params_file)?)?;
    let terrain = Terrain::load(out)?;
    let mut years = demand_years(out);
    if years.is_empty() {
        years = vec![1951, 1971, 1991, 2011, 2023];
    }
    // The built-up history is read up to the first population epoch.
    let first_epoch = serde_json::from_str::<serde_json::Value>(&read_text(
        &catchment.join("population/population.json"),
    )?)
    .ok()
    .and_then(|h| {
        h["epochs"]
            .as_array()?
            .iter()
            .filter_map(|e| e.as_i64())
            .min()
    })
    .unwrap_or(i64::from(i32::MAX)) as i32;
    let history = built
        .map(|b| BuiltHistory::load(b, first_epoch))
        .transpose()?;
    let rows =
        settlements_with_history(catchment, out, &terrain, &years, &params, history.as_ref())?;
    let curve = site_history
        .map(|p| sites_history::PlantCurve::parse(&read_text(p)?))
        .transpose()?;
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
        // Only the region's own municipalities name factories.
        let zones = Zones::read(&pop_dir)?;
        let by_code: HashMap<u32, String> = (0..zones.codes.len())
            .filter(|&z| !zones.is_abroad(z))
            .map(|z| (zones.codes[z], zones.names[z].clone()))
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
        let mut sites = industry_with_history(
            candidates,
            out,
            &terrain,
            &lookup,
            &params,
            &reported,
            curve.as_ref(),
        )?;
        sites.extend(industry_abroad(catchment, out, &terrain, &params)?);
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
        // The country table draws industry abroad; the catchment table does not.
        assert!(country.abroad.is_some() && params().abroad.is_none());
        assert!(country.places_skip.contains(&"PPLX".to_string()));
    }

    /// The town fixture moved abroad: every cell outside the municipalities of the tables, a
    /// place list with the town's name inside its core, a larger section of a place (skipped)
    /// and a far town.
    fn abroad_fixture(name: &str, places: bool) -> (std::path::PathBuf, Terrain) {
        let (dir, t) = town_fixture(name);
        let pop = dir.join("population");
        fs::write(
            pop.join("zones.bin"),
            (0..400)
                .flat_map(|_| 0u32.to_le_bytes())
                .collect::<Vec<u8>>(),
        )
        .unwrap();
        if places {
            fs::write(
                pop.join("places.csv"),
                "id,name,country,feature,population,x,y\n\
                 4242,Grenzstadt,XX,PPL,900,1850.0,49150.0\n\
                 4243,Big section,XX,PPLX,5000,1900.0,49100.0\n\
                 4244,Faraway,XX,PPLA,90000,30000.0,20000.0\n",
            )
            .unwrap();
        }
        (dir, t)
    }

    #[test]
    fn a_town_abroad_is_named_by_its_place_and_keeps_the_grid_population() {
        let (dir, t) = abroad_fixture("abroad-town", true);
        let mut p = params();
        p.only_named = true;
        p.history_prior_km2 = 0.0;
        p.history_min_ratio = 0.05;
        let years = [1951, 1975, 2020];
        let history = BuiltHistory::load(&dir.join("history/history.json"), 1975).unwrap();
        for h in [None, Some(&history)] {
            let towns = settlements_with_history(&dir, &dir, &t, &years, &p, h).unwrap();
            assert_eq!(towns.len(), 1);
            let town = &towns[0];
            assert_eq!((town.name.as_str(), town.code), ("Grenzstadt", 4242));
            // No census abroad: the grid of the epochs at mid-year (1951 takes the 1975
            // pattern), as in the demand tables; the back-cast moves people into the core and
            // keeps the total.
            let mid_1975 = 1220.0 + 1260.0 * 0.5 / 45.0;
            for (got, want) in town.population.iter().zip([1220.0, mid_1975, 2480.0]) {
                assert!((got - want).abs() < 1e-6, "{:?}", town.population);
            }
            if h.is_some() {
                assert!(town.extent[0] < 0.6 * town.extent[1], "{:?}", town.extent);
            }
        }
        // Without a place name, a town abroad is not drawn by the country table.
        let (dir, t) = abroad_fixture("abroad-unnamed", false);
        assert!(settlements(&dir, &dir, &t, &years, &p).unwrap().is_empty());
        p.only_named = false;
        let towns = settlements(&dir, &dir, &t, &years, &p).unwrap();
        assert_eq!(towns[0].name, "Settlement");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_town_in_a_municipality_abroad_follows_its_census_and_is_named_by_its_place() {
        // The town fixture with its municipality marked as a neighbour's (column `country`).
        let (dir, t) = town_fixture("abroad-census");
        let pop = dir.join("population");
        fs::write(pop.join("zones.csv"), "code,name,country\n7,Testtown,XXX\n").unwrap();
        fs::write(
            pop.join("places.csv"),
            "id,name,country,feature,population,x,y\n4242,Grenzstadt,XX,PPL,900,1850.0,49150.0\n",
        )
        .unwrap();
        let mut p = params();
        p.only_named = true;
        p.history_prior_km2 = 0.0;
        p.history_min_ratio = 0.05;
        let years = [1951, 1975, 2020];
        let history = BuiltHistory::load(&dir.join("history/history.json"), 1975).unwrap();
        // The census at mid-year: 1,000 (1951) to 1,220 (1975) to 2,720 (2020, held after).
        let census = [
            1000.0 + 220.0 * 0.5 / 24.0,
            1220.0 + 1500.0 * 0.5 / 45.0,
            2720.0,
        ];
        for h in [None, Some(&history)] {
            let towns = settlements_with_history(&dir, &dir, &t, &years, &p, h).unwrap();
            assert_eq!(towns.len(), 1);
            assert_eq!(
                (towns[0].name.as_str(), towns[0].code),
                ("Grenzstadt", 4242)
            );
            for (got, want) in towns[0].population.iter().zip(census) {
                assert!((got - want).abs() < 1e-6, "{:?}", towns[0].population);
            }
        }
        // Its blocks count as abroad for the estates (none here: no surface file), and it names
        // no factory; a municipality abroad without observations keeps its grid total, also
        // with the back-cast (the dropped persons are spread over the kept blocks).
        fs::write(pop.join("zone_population.csv"), "code,year,population\n").unwrap();
        let towns = settlements_with_history(&dir, &dir, &t, &years, &p, Some(&history)).unwrap();
        assert!(
            (towns[0].population[0] - 1220.0).abs() < 1e-6,
            "{:?}",
            towns[0].population
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn industrial_estates_abroad_come_from_the_non_residential_surface() {
        let (dir, t) = abroad_fixture("abroad-works", true);
        let pop = dir.join("population");
        // An estate of 6 x 6 cells of 100 m (36 ha) with 30 % non-residential surface from the
        // second epoch, east of the town, where nobody lives; one built cell in the town centre.
        let surface = |estate: bool| -> Vec<u8> {
            let mut v = vec![0.0f32; 400];
            if estate {
                for r in 0..6 {
                    for c in 14..20 {
                        v[r * 20 + c] = 3000.0;
                    }
                }
            }
            v[8 * 20 + 8] = 9000.0;
            v.iter().flat_map(|x| x.to_le_bytes()).collect()
        };
        fs::write(pop.join("nres-1975.bin"), surface(false)).unwrap();
        fs::write(pop.join("nres-2020.bin"), surface(true)).unwrap();
        fs::write(
            pop.join("nres.json"),
            r#"{"rows": 20, "cols": 20, "transform": [1000.0, 100.0, 0.0, 50000.0, 0.0, -100.0], "epochs": [1975, 2020]}"#,
        )
        .unwrap();
        let mut p = params();
        p.abroad = Some(AbroadIndustry {
            min_share: 0.15,
            max_persons_per_m2: 0.02,
            min_area_ha: 30.0,
            name_radius_m: 5000.0,
        });
        let sites = industry_abroad(&dir, &dir, &t, &p).unwrap();
        assert_eq!(sites.len(), 1, "{sites:?}");
        let s = &sites[0];
        assert_eq!(s.name, "Industrial area near Grenzstadt");
        assert_eq!(
            (s.source.as_str(), s.kind.as_str()),
            ("ghsl-nres", "factory")
        );
        assert!((s.area_ha - 36.0).abs() < 1e-9);
        assert_eq!(s.size, 2);
        // First seen in the second epoch: from the middle between the epochs, to the end.
        assert_eq!(
            (s.year_from, s.year_to, s.dates.as_str()),
            (1997, 0, "built")
        );
        // Centre of the estate: cells 14..20 east, 0..6 south of the grid origin.
        let want = Display::read(&dir)
            .unwrap()
            .cell(1000.0 + 1700.0, 50000.0 - 300.0);
        assert!((s.x - want[0]).abs() < 1e-9 && (s.z - want[1]).abs() < 1e-9);
        // Inside a municipality abroad of the tables (census scaling only): the same estate.
        fs::write(
            pop.join("zones.bin"),
            (0..400)
                .flat_map(|_| 7u32.to_le_bytes())
                .collect::<Vec<u8>>(),
        )
        .unwrap();
        fs::write(pop.join("zones.csv"), "code,name,country\n7,Testtown,XXX\n").unwrap();
        assert_eq!(industry_abroad(&dir, &dir, &t, &p).unwrap().len(), 1);
        // Inside a municipality of the region (the country's own CORINE sites cover it): none.
        fs::write(pop.join("zones.csv"), "code,name,country\n7,Testtown,\n").unwrap();
        assert!(industry_abroad(&dir, &dir, &t, &p).unwrap().is_empty());
        // Without the section: none.
        p.abroad = None;
        assert!(industry_abroad(&dir, &dir, &t, &p).unwrap().is_empty());
        fs::remove_dir_all(&dir).ok();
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

    /// A catchment directory with a 20 x 20 population grid of 100 m blocks in one municipality:
    /// a dense core (50 persons per block in 1975) inside a thin suburb ring (5 per block),
    /// censuses 1951 to 2020, and a built-up history whose urban area grows from 1 to 4 cells.
    fn town_fixture(name: &str) -> (std::path::PathBuf, Terrain) {
        let (dir, t) = fixture(name);
        let pop = dir.join("population");
        fs::create_dir_all(&pop).unwrap();
        // Grid origin at the display origin (1000, 50000), 100 m cells, 20 x 20.
        fs::write(
            pop.join("population.json"),
            r#"{"rows": 20, "cols": 20, "transform": [1000.0, 100.0, 0.0, 50000.0, 0.0, -100.0], "epochs": [1975, 2020]}"#,
        )
        .unwrap();
        let grid = |core: f32, ring: f32| -> Vec<u8> {
            let mut v = vec![0.0f32; 400];
            for r in 4..14 {
                for c in 4..14 {
                    v[r * 20 + c] = if (7..11).contains(&r) && (7..11).contains(&c) {
                        core
                    } else {
                        ring
                    };
                }
            }
            v.iter().flat_map(|x| x.to_le_bytes()).collect()
        };
        fs::write(pop.join("ghsl-1975.bin"), grid(50.0, 5.0)).unwrap();
        fs::write(pop.join("ghsl-2020.bin"), grid(50.0, 20.0)).unwrap();
        fs::write(
            pop.join("zones.bin"),
            (0..400)
                .flat_map(|_| 7u32.to_le_bytes())
                .collect::<Vec<u8>>(),
        )
        .unwrap();
        fs::write(pop.join("zones.csv"), "code,name\n7,Testtown\n").unwrap();
        fs::write(
            pop.join("zone_population.csv"),
            "code,year,population\n7,1951,1000\n7,1975,1220\n7,2020,2720\n",
        )
        .unwrap();
        // 16 core blocks of 50 and 84 ring blocks of 5 (1975) or 20 (2020).
        fs::write(
            pop.join("zone_epoch_totals.csv"),
            "code,epoch,ghsl_persons\n7,1975,1220\n7,2020,2480\n",
        )
        .unwrap();
        // Built-up history: one urban cell in 1950, four in 1975, on a 100 m raster.
        let hist = dir.join("history");
        fs::create_dir_all(&hist).unwrap();
        fs::write(
            hist.join("map.csv"),
            "code,name,class,weight\n11,Urban,built,1\n",
        )
        .unwrap();
        for (year, cells) in [(1950, 1usize), (1975, 4)] {
            let mut codes = vec![22u16; 400];
            for k in 0..cells {
                codes[(8 + k / 2) * 20 + 8 + k % 2] = 11;
            }
            fs::write(
                hist.join(format!("h-{year}.bin")),
                codes
                    .iter()
                    .flat_map(|c| c.to_le_bytes())
                    .collect::<Vec<u8>>(),
            )
            .unwrap();
            fs::write(
                hist.join(format!("h-{year}.json")),
                r#"{"rows": 20, "cols": 20, "transform": [1000.0, 100.0, 0.0, 50000.0, 0.0, -100.0]}"#,
            )
            .unwrap();
        }
        fs::write(
            hist.join("history.json"),
            r#"{"history": [{"year": 1950, "raster": "h-1950", "map": "map.csv"}, {"year": 1975, "raster": "h-1975", "map": "map.csv"}]}"#,
        )
        .unwrap();
        (dir, t)
    }

    #[test]
    fn back_cast_shrinks_the_town_to_its_core_and_keeps_the_census() {
        let (dir, t) = town_fixture("backcast");
        let mut p = params();
        p.history_prior_km2 = 0.0;
        p.history_min_ratio = 0.05;
        let years = [1951, 1975, 2020];
        let plain = settlements(&dir, &dir, &t, &years, &p).unwrap();
        let history = BuiltHistory::load(&dir.join("history/history.json"), 1975).unwrap();
        let back = settlements_with_history(&dir, &dir, &t, &years, &p, Some(&history)).unwrap();
        assert_eq!((plain.len(), back.len()), (1, 1));
        let (a, b) = (&plain[0], &back[0]);
        // The census population of the municipality is the same with and without the back-cast.
        for (x, y) in a.population.iter().zip(&b.population) {
            assert!((x - y).abs() < 1e-6, "{x} {y}");
        }
        // Census at 1951.5, between 1951 and 1975.
        assert!((b.population[0] - (1000.0 + 220.0 * 0.5 / 24.0)).abs() < 1e-6);
        // Without history the 1951 town has the 1975 extent; with it about the core only: the
        // ratio at 1951.5 is 0.25 + 0.75 * 1.5 / 25 = 0.295 of the 100 populated blocks.
        assert!((a.extent[0] - a.extent[1]).abs() < 1e-12);
        assert!(b.extent[0] < 0.6 * b.extent[1], "{:?}", b.extent);
        assert!((b.extent[1] - a.extent[1]).abs() < 1e-12);
        assert_eq!(b.extent[2], 1.0, "largest in the last year");
        // The table carries the extent and the loader reads it back.
        fs::create_dir_all(dir.join("landscape")).unwrap();
        fs::write(
            dir.join("landscape/settlements.csv"),
            settlements_csv(&back, &years),
        )
        .unwrap();
        let loaded = crate::sites::Sites::load(&dir).unwrap();
        let e = loaded.settlements[0].extent_at(&loaded.years, 1951);
        assert!((e - b.extent[0]).abs() < 1e-3);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn history_records_merge_with_polygons_and_plants_get_dates() {
        let (dir, t) = fixture("history");
        let (poly, gate, alone) = (at(20.0, 12.0), at(22.0, 12.0), at(30.0, 30.0));
        let (w1, w2, w3) = (at(25.0, 11.0), at(5.0, 11.0), at(35.0, 11.0));
        // Polygon p (80 ha) of every survey; record VOE 500 m away (opened 1938, size 2 then 3);
        // record MIN far from any polygon (closed 1978); three plants, one dated by the table.
        let csv = format!(
            "id,kind,source,year,name,x,y,area_m2,load,opened,closed,size,sizes,sector,ref\n\
             p0,factory,corine-121,1990,,{},{},800000,0,,,,,,\n\
             p1,factory,corine-121,2018,,{},{},800000,0,,,,,,\n\
             voe,factory,history,0,Steel works,{},{},0,0,1938,,3,1938:2;1960:3,steel,https://example.org/a\n\
             min,factory,history,0,Coal mine,{},{},0,0,1920,1978,2,,mine,https://example.org/b\n\
             w1,plant,hydrowaste,0,Big,{},{},0,90000,,,,,,\n\
             w2,plant,hydrowaste,0,Small,{},{},0,1000,,,,,,\n\
             w3,plant,hydrowaste,0,Mid,{},{},0,9000,,,,,,\n\
             d1,plant-date,plant-history,0,Mid,{},{},0,0,1971,,,,,\n",
            poly.0,
            poly.1,
            poly.0,
            poly.1,
            gate.0,
            gate.1,
            alone.0,
            alone.1,
            w1.0,
            w1.1,
            w2.0,
            w2.1,
            w3.0,
            w3.1,
            w3.0 + 200.0,
            w3.1
        );
        let file = dir.join("candidates.csv");
        fs::write(&file, csv).unwrap();
        let curve = sites_history::PlantCurve {
            points: vec![(1960.0, 0.0), (2000.0, 1.0)],
            match_m: 1000.0,
        };
        let rows = industry_with_history(
            &file,
            &dir,
            &t,
            &|_, _| Some("Testtown".into()),
            &params(),
            &[],
            Some(&curve),
        )
        .unwrap();
        let site = |id: &str| rows.iter().find(|r| r.id == id).unwrap();
        assert_eq!(rows.iter().filter(|r| r.kind == "factory").count(), 2);
        let works = site("p0");
        assert_eq!(works.name, "Steel works");
        assert_eq!(works.source, "history");
        assert_eq!((works.year_from, works.year_to), (1938, 0));
        assert_eq!(works.dates, "record");
        assert_eq!(works.sizes, vec![(1938, 2), (1960, 3)]);
        assert_eq!((works.size, works.sector.as_str()), (3, "steel"));
        let mine = site("min");
        assert_eq!(
            (mine.year_from, mine.year_to, mine.area_ha),
            (1920, 1978, 0.0)
        );
        // Plants: Mid has its recorded year; Big (90 % of the persons) is dated first.
        let (big, small, mid) = (site("w1"), site("w2"), site("w3"));
        assert_eq!((mid.year_from, mid.dates.as_str()), (1971, "record"));
        assert_eq!(big.dates, "estimated");
        assert!(big.year_from < small.year_from, "{big:?} {small:?}");
        assert_eq!(small.year_from, 1993);
        // The table carries everything to the loader.
        fs::create_dir_all(dir.join("landscape")).unwrap();
        fs::write(dir.join("landscape/industry.csv"), industry_csv(&rows)).unwrap();
        let loaded = crate::sites::Sites::load(&dir).unwrap();
        let l = loaded.industry.iter().find(|i| i.id == "p0").unwrap();
        assert_eq!(l.size_at(1950), 2);
        assert_eq!(l.size_at(1990), 3);
        assert_eq!(l.reference, "https://example.org/a");
        let m = loaded.industry.iter().find(|i| i.id == "min").unwrap();
        assert_eq!(m.state(1980), crate::sites::SiteState::Derelict);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_closest_works_gets_a_contested_polygon() {
        let (dir, t) = fixture("contest");
        // Polygon p; works a ("a" sorts first) 700 m away, works b 350 m away: b takes p.
        let (p, a, b) = (at(20.0, 20.0), at(22.8, 20.0), at(21.4, 20.0));
        let csv = format!(
            "id,kind,source,year,name,x,y,area_m2,load,opened,closed,size,sizes,sector,ref,match_m\n\
             p0,factory,corine-121,2018,,{},{},9000000,0,,,,,,,\n\
             a,factory,history,0,Works A,{},{},0,0,1939,,3,,chemicals,,2500\n\
             b,factory,history,0,Works B,{},{},0,0,1941,,3,,steel,,2500\n",
            p.0, p.1, a.0, a.1, b.0, b.1
        );
        let file = dir.join("c.csv");
        fs::write(&file, csv).unwrap();
        let rows =
            industry_with_history(&file, &dir, &t, &|_, _| None, &params(), &[], None).unwrap();
        assert_eq!(rows.iter().find(|r| r.id == "p0").unwrap().name, "Works B");
        let alone = rows.iter().find(|r| r.id == "a").unwrap();
        assert_eq!((alone.name.as_str(), alone.area_ha), ("Works A", 0.0));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn plants_are_ranked_with_the_plants_outside_the_grid() {
        let (dir, t) = fixture("plantref");
        let w = at(25.0, 11.0);
        // The plant serves 1,000 persons; a plant outside the grid serves 99,000: the plant is the
        // second of two (share 3/4) and takes 1990.
        let csv = format!(
            "id,kind,source,year,name,x,y,area_m2,load\n\
             w1,plant,hydrowaste,0,Small,{},{},0,1000\n\
             r1,plant-ref,hydrowaste,0,,0,0,0,99000\n",
            w.0, w.1
        );
        let file = dir.join("c.csv");
        fs::write(&file, csv).unwrap();
        let curve = sites_history::PlantCurve {
            points: vec![(1960.0, 0.0), (2000.0, 1.0)],
            match_m: 1000.0,
        };
        let rows =
            industry_with_history(&file, &dir, &t, &|_, _| None, &params(), &[], Some(&curve))
                .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].year_from, 1990);
        let alone = industry_with_history(
            &file.with_file_name("none.csv"),
            &dir,
            &t,
            &|_, _| None,
            &params(),
            &[],
            Some(&curve),
        );
        assert!(alone.is_err(), "a missing list is an error");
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
