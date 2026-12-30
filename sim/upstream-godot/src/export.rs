//! Export of the game package of the distributed basin model.
//!
//! Reads the catchment directory of the offline pipeline (`pipeline/build_region.py`:
//! unit catchments, the forcing package, terrain, latitude and lithology rasters, the
//! observed discharge) and writes the compact package that [`crate::package`] loads. The
//! numerical steps are here, in Rust, on the library's aggregation functions:
//!
//! - unit forcing: the forcing package of `upstream-cli forcing` (six variables per unit
//!   and day, already aggregated to the units) is copied unchanged;
//! - unit mean elevation and latitude: [`upstream_sim::forcing::unit_mean`] of the terrain
//!   and latitude rasters over the 25 m cells of every unit;
//! - unit karst share: [`upstream_sim::forcing::unit_class_mean`] of the lithology raster
//!   with the region's lithology-to-karst table ([`upstream_sim::karst::KarstShareTable`]);
//! - unit label raster for the map: the unit label of the 25 m cells is resampled to the
//!   display grid of `terrain.json` by majority vote per display cell.
//!
//! Nothing here depends on the region: the catchment directory and the karst table are
//! arguments.

use std::{collections::BTreeMap, fs, path::Path};

use upstream_sim::{forcing, karst::KarstShareTable};

use crate::{
    calendar::Date,
    geology,
    package::{self, Manifest, NO_UNIT, Table},
    package_manifest,
};

/// Placement of a regular raster in a projected coordinate system (upper-left corner).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridGeometry {
    pub rows: usize,
    pub cols: usize,
    /// x of the upper-left corner, m.
    pub origin_x: f64,
    /// y of the upper-left corner, m (rows run to decreasing y).
    pub origin_y: f64,
    /// Cell edge length, m.
    pub cell_m: f64,
}

/// Karst share of every unit from the lithology raster.
///
/// `class[cell]` is the lithology class of every fine cell (same grid as `labels`) and
/// `classes` the header's map from class index (as text) to class name; the share of a
/// class is looked up by name in the region's `table`. Cells outside the classes count
/// as non-karst, units without classified cells get 0.
pub fn karst_shares(
    labels: &[usize],
    class: &[u8],
    classes: &serde_json::Value,
    table: &KarstShareTable,
    units: usize,
) -> Result<Vec<f64>, String> {
    if labels.len() != class.len() {
        return Err("lithology raster does not match the unit label grid".into());
    }
    let classes = classes
        .as_object()
        .ok_or("lithology header has no classes")?;
    let mut value = vec![0.0; 255];
    for (index, name) in classes {
        let i: usize = index
            .parse()
            .map_err(|_| format!("bad lithology class index {index:?}"))?;
        if i >= value.len() {
            return Err(format!("lithology class index {i} out of range"));
        }
        value[i] = table.share(name.as_str().unwrap_or(""));
    }
    Ok(forcing::unit_class_mean(labels, class, &value, units))
}

/// Resamples the unit labels of the fine grid to the display grid by majority vote.
///
/// Only display cells with `inside[cell]` get a unit; ties go to the lowest unit index.
/// An inside cell without any labelled fine cell takes the most frequent unit among its
/// neighbours (repeated up to three times); it stays [`NO_UNIT`] if none is found.
/// The display cell size must be a whole multiple of the fine cell size and the display
/// origin must lie on the fine grid.
pub fn display_labels(
    labels: &[usize],
    units: usize,
    fine: &GridGeometry,
    display: &GridGeometry,
    inside: &[bool],
) -> Result<Vec<u16>, String> {
    if units >= usize::from(NO_UNIT) {
        return Err("too many units for a u16 raster".into());
    }
    if labels.len() != fine.rows * fine.cols || inside.len() != display.rows * display.cols {
        return Err("raster sizes do not match their geometry".into());
    }
    let integral = |v: f64| (v - v.round()).abs() < 1e-6;
    let factor = display.cell_m / fine.cell_m;
    let col0 = (display.origin_x - fine.origin_x) / fine.cell_m;
    let row0 = (fine.origin_y - display.origin_y) / fine.cell_m;
    if !(integral(factor) && integral(col0) && integral(row0) && factor >= 1.0) {
        return Err("display grid is not aligned with the label grid".into());
    }
    let (factor, col0, row0) = (
        factor.round() as i64,
        col0.round() as i64,
        row0.round() as i64,
    );
    let (w, h) = (display.cols, display.rows);
    let mut out = vec![NO_UNIT; w * h];
    for j in 0..h {
        for i in 0..w {
            if !inside[j * w + i] {
                continue;
            }
            let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
            for fj in 0..factor {
                for fi in 0..factor {
                    let (r, c) = (row0 + j as i64 * factor + fj, col0 + i as i64 * factor + fi);
                    if r < 0 || c < 0 || r >= fine.rows as i64 || c >= fine.cols as i64 {
                        continue;
                    }
                    let l = labels[r as usize * fine.cols + c as usize];
                    if l < units {
                        *counts.entry(l).or_default() += 1;
                    }
                }
            }
            // BTreeMap iterates by unit index; max_by_key keeps the last maximum, so
            // reverse to let the lowest index win ties.
            if let Some((&unit, _)) = counts.iter().rev().max_by_key(|(_, n)| **n) {
                out[j * w + i] = unit as u16;
            }
        }
    }
    for _ in 0..3 {
        let snapshot = out.clone();
        for j in 0..h {
            for i in 0..w {
                if !inside[j * w + i] || snapshot[j * w + i] != NO_UNIT {
                    continue;
                }
                let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
                for (di, dj) in [
                    (-1, -1),
                    (0, -1),
                    (1, -1),
                    (-1, 0),
                    (1, 0),
                    (-1, 1),
                    (0, 1),
                    (1, 1),
                ] {
                    let (ni, nj) = (i as i64 + di, j as i64 + dj);
                    if ni >= 0 && nj >= 0 && (ni as usize) < w && (nj as usize) < h {
                        let u = snapshot[nj as usize * w + ni as usize];
                        if u != NO_UNIT {
                            *counts.entry(u).or_default() += 1;
                        }
                    }
                }
                if let Some((&unit, _)) = counts.iter().rev().max_by_key(|(_, n)| **n) {
                    out[j * w + i] = unit;
                }
            }
        }
    }
    Ok(out)
}

/// Options of [`export`].
pub struct Options {
    /// Catchment directory of the pipeline: contains `units-<n>/` (with `forcing/`),
    /// `grid/` (terrain, latitude, lithology rasters) and `discharge.csv`.
    pub catchment: String,
    /// Region's lithology-to-karst table (CSV `class,karst_share`); without it all karst
    /// shares are zero.
    pub karst_table: Option<String>,
    /// Region's lithology-to-aquifer table (CSV `class,log10_conductivity_ms,specific_yield`,
    /// see `regions/austria/lithology_aquifer.csv`); without it the geology files carry no
    /// aquifer properties.
    pub aquifer_table: Option<String>,
    /// Region's percolation table per lithology class (CSV `class,percolation_mm_day`,
    /// `upstream_sim::land::PercolationTable`); with it `unit_attributes.csv` carries every unit's
    /// share in the listed classes and their weighted percolation capacity.
    pub percolation_table: Option<String>,
    /// Factor on the precipitation corrections per unit (CSV `unit,factor`,
    /// `pipeline/precipitation_factors.py`): column `precipitation_factor` of the attributes.
    pub precipitation_factors: Option<String>,
    /// Height bands of the units for snow and rain (CSV `unit,share,temperature_k,precipitation`,
    /// `pipeline/height_bands.py`): copied to `height_bands.csv`.
    pub height_bands: Option<String>,
    /// Unit resolution, the `n` of `units-<n>` (200 for 5 km, 40 for 1 km units).
    pub units: u32,
    /// Package directory; must already hold the display terrain (`terrain.json`, `band.u8`).
    pub out: String,
    /// Parameter file of the package when it is not the calibration output in `units-<n>/` (a
    /// calibration kept in its own folder, `[calibration] package_params` of the catchment).
    pub params: Option<String>,
}

/// What [`export`] wrote.
#[derive(Debug)]
pub struct Summary {
    pub manifest: Manifest,
    pub bytes: u64,
    /// Display cells inside the catchment that got no unit.
    pub unlabelled_cells: usize,
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    package_manifest::read(path).map_err(|e| format!("cannot read {path}: {e}"))
}

fn read_text(path: &str) -> Result<String, String> {
    package_manifest::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))
}

fn write(dir: &str, name: &str, bytes: impl AsRef<[u8]>) -> Result<(), String> {
    let path = Path::new(dir).join(name);
    package_manifest::write(&path, bytes)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn f32_raster(path: &str, cells: usize, what: &str) -> Result<Vec<f32>, String> {
    let values = package::f32s_from_bytes(&read(path)?).map_err(|e| format!("{path}: {e}"))?;
    if values.len() != cells {
        return Err(format!("{what} does not match the unit label grid"));
    }
    Ok(values)
}

fn u32s(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect()
}

fn geometry_of(header: &serde_json::Value) -> Result<GridGeometry, String> {
    let bad = || "bad raster header".to_string();
    let t = header["transform"].as_array().ok_or_else(bad)?;
    Ok(GridGeometry {
        rows: header["rows"].as_u64().ok_or_else(bad)? as usize,
        cols: header["cols"].as_u64().ok_or_else(bad)? as usize,
        origin_x: t.first().and_then(|v| v.as_f64()).ok_or_else(bad)?,
        origin_y: t.get(3).and_then(|v| v.as_f64()).ok_or_else(bad)?,
        cell_m: t.get(1).and_then(|v| v.as_f64()).ok_or_else(bad)?,
    })
}

/// Grids shared by the geology export.
struct GeologyInput<'a> {
    labels: &'a [usize],
    fine: &'a GridGeometry,
    display: &'a GridGeometry,
    inside: &'a [bool],
    units: usize,
}

/// Writes `geology.json` (class table), `lithology.u8` (class per display cell, 255 for
/// none) and `unit_geology.csv` (dominant class and mean aquifer values per unit) from
/// `grid/lithology.bin` and `.json` of the catchment. Returns false when the catchment has
/// no lithology raster.
fn write_geology(options: &Options, g: &GeologyInput) -> Result<bool, String> {
    let grid = format!("{}/grid", options.catchment);
    let (bin, json) = (
        format!("{grid}/lithology.bin"),
        format!("{grid}/lithology.json"),
    );
    if !Path::new(&bin).exists() || !Path::new(&json).exists() {
        package_manifest::note_absent(Path::new(&bin));
        return Ok(false);
    }
    let header: serde_json::Value =
        serde_json::from_str(&read_text(&json)?).map_err(|e| format!("lithology.json: {e}"))?;
    let class = read(&bin)?;
    if class.len() != g.labels.len() {
        return Err("lithology raster does not match the unit label grid".into());
    }
    let karst = options
        .karst_table
        .as_ref()
        .map(|p| KarstShareTable::parse(&read_text(p)?))
        .transpose()?;
    let aquifer = options
        .aquifer_table
        .as_ref()
        .map(|p| upstream_sim::groundwater::AquiferClassTable::parse(&read_text(p)?))
        .transpose()?;
    let classes = geology::class_table(&header["classes"], karst.as_ref(), aquifer.as_ref())?;
    let display_class = geology::resample_classes(&class, g.fine, g.display, g.inside)?;
    let rows = geology::unit_geology(g.labels, &class, &classes, g.units);
    write(
        &options.out,
        "geology.json",
        serde_json::to_string_pretty(&classes).map_err(|e| e.to_string())?,
    )?;
    write(&options.out, "lithology.u8", &display_class)?;
    write(
        &options.out,
        "unit_geology.csv",
        geology::unit_geology_csv(&rows),
    )?;
    Ok(true)
}

/// Writes the package into `options.out`.
pub fn export(options: &Options) -> Result<Summary, String> {
    let (p, out) = (options.catchment.as_str(), options.out.as_str());
    let units_dir = format!("{p}/units-{}", options.units);
    let forcing_dir = format!("{units_dir}/forcing");
    let grid = format!("{p}/grid");

    let units_text = read_text(&format!("{units_dir}/units.csv"))?;
    let (_, _, outlet) = package::parse_units(&units_text)?;
    let units = Table::parse(&units_text, "units.csv")?.len();
    let links_text = read_text(&format!("{units_dir}/links.csv"))?;
    package::parse_links(&links_text, units)?;
    // A glacier calibration (`calibrate` with a band table) writes the glacier parameters too.
    let params_text = match &options.params {
        Some(path) => read_text(path)?,
        None => {
            let params_file = [
                "params-basin-karst-glacier.txt",
                "params-basin-karst.txt",
                "params-basin-gw.txt",
                "params-basin.txt",
            ]
            .into_iter()
            .find(|f| {
                let path = format!("{units_dir}/{f}");
                // A preferred file that is absent now makes the package stale when it appears.
                package_manifest::note_absent(Path::new(&path));
                Path::new(&path).exists()
            })
            .ok_or(
                "no parameter file params-basin-karst.txt, params-basin-gw.txt or params-basin.txt",
            )?;
            read_text(&format!("{units_dir}/{params_file}"))?
        }
    };
    package::parse_params(&params_text)?;
    // Parameter zones of a country model (`zones.csv`, `unit_zones.csv`, the zone files they name),
    // checked and copied unchanged.
    let zone_text = |name: &str| read_text(&format!("{units_dir}/{name}"));
    let zones = package::parse_zones(
        &zone_text,
        &|name| Path::new(&format!("{units_dir}/{name}")).exists(),
        units,
    )?;

    // Owner of every unit (a country package with foreign stretches, `pipeline/country_mask.py`),
    // checked and copied unchanged; absent for a catchment package (every unit is the player's).
    let owners_path = format!("{units_dir}/owners.csv");
    package_manifest::note_absent(Path::new(&owners_path));
    let owners_text = if Path::new(&owners_path).exists() {
        let text = read_text(&owners_path)?;
        package::parse_owners(&text, units)?;
        Some(text)
    } else {
        None
    };

    // Forcing package, copied unchanged.
    let dates_text = read_text(&format!("{forcing_dir}/dates.txt"))?;
    let dates = package::parse_dates(&dates_text)?;
    let forcing_bytes = read(&format!("{forcing_dir}/forcing.bin"))?;
    let variables: serde_json::Value =
        serde_json::from_str(&read_text(&format!("{forcing_dir}/forcing.json"))?)
            .map_err(|e| format!("forcing.json: {e}"))?;
    let listed = variables["variables"].as_array().map_or(0, Vec::len);
    if listed != package::VARIABLES {
        return Err(format!(
            "forcing.json lists {listed} variables, expected {}",
            package::VARIABLES
        ));
    }
    if forcing_bytes.len() != dates.len() * units * package::VARIABLES * 4 {
        return Err("forcing.bin does not match dates.txt and units.csv".into());
    }

    // Unit attributes from the rasters on the label grid.
    let labels: Vec<usize> = u32s(&read(&format!("{units_dir}/labels.bin"))?)
        .into_iter()
        .map(|l| {
            if l == u32::MAX {
                usize::MAX
            } else {
                l as usize
            }
        })
        .collect();
    let elevation = forcing::unit_mean(
        &labels,
        &f32_raster(&format!("{grid}/dem.bin"), labels.len(), "terrain raster")?,
        units,
    );
    let latitude = forcing::unit_mean(
        &labels,
        &f32_raster(
            &format!("{grid}/dem_lat.bin"),
            labels.len(),
            "latitude raster",
        )?,
        units,
    );
    if let Some(k) = elevation
        .iter()
        .chain(&latitude)
        .position(|v| !v.is_finite())
    {
        return Err(format!(
            "unit {} has no terrain or latitude cell",
            k % units
        ));
    }
    let karst = match &options.karst_table {
        Some(table_path) => {
            let header: serde_json::Value =
                serde_json::from_str(&read_text(&format!("{grid}/lithology.json"))?)
                    .map_err(|e| format!("lithology.json: {e}"))?;
            let class = read(&format!("{grid}/lithology.bin"))?;
            let table = KarstShareTable::parse(&read_text(table_path)?)?;
            karst_shares(&labels, &class, &header["classes"], &table, units)?
        }
        None => vec![0.0; units],
    };
    // Percolation of the listed lithology classes (`upstream_sim::land::blended_percolation`).
    let percolation = match &options.percolation_table {
        Some(table_path) => {
            let header: serde_json::Value =
                serde_json::from_str(&read_text(&format!("{grid}/lithology.json"))?)
                    .map_err(|e| format!("lithology.json: {e}"))?;
            let class = read(&format!("{grid}/lithology.bin"))?;
            if class.len() != labels.len() {
                return Err("lithology raster does not match the unit label grid".into());
            }
            let table = upstream_sim::land::PercolationTable::parse(&read_text(table_path)?)?;
            let (mut listed, mut value) = (vec![0.0; 255], vec![0.0; 255]);
            for (k, name) in header["classes"]
                .as_object()
                .ok_or("lithology.json has no classes")?
            {
                let i: usize = k.parse().map_err(|_| "bad class index")?;
                if let (true, Some(p)) = (i < 255, table.get(name.as_str().unwrap_or(""))) {
                    listed[i] = 1.0;
                    value[i] = p;
                }
            }
            Some((
                forcing::unit_class_mean(&labels, &class, &listed, units),
                forcing::unit_class_mean(&labels, &class, &value, units),
            ))
        }
        None => None,
    };
    let precipitation_factor = match &options.precipitation_factors {
        Some(path) => {
            let table = Table::parse(&read_text(path)?, path)?;
            let mut factor = vec![f64::NAN; units];
            for k in 0..table.len() {
                let u = table.number(k, "unit")? as usize;
                *factor
                    .get_mut(u)
                    .ok_or(format!("{path}: unit {u} out of range"))? =
                    table.number(k, "factor")?;
            }
            if factor.iter().any(|f| f.is_nan()) {
                return Err(format!("{path} does not cover every unit"));
            }
            Some(factor)
        }
        None => None,
    };
    let height_bands = match &options.height_bands {
        Some(path) => {
            let text = read_text(path)?;
            upstream_sim::land::parse_height_bands(&text, units)
                .map_err(|e| format!("{path}: {e}"))?;
            Some(text)
        }
        None => None,
    };
    let mut attributes = String::from("unit,elevation_m,latitude_deg,karst_share");
    if percolation.is_some() {
        attributes.push_str(",percolation_share,percolation_mm_day");
    }
    if precipitation_factor.is_some() {
        attributes.push_str(",precipitation_factor");
    }
    attributes.push('\n');
    for u in 0..units {
        attributes.push_str(&format!(
            "{u},{:.3},{:.6},{:.6}",
            elevation[u], latitude[u], karst[u]
        ));
        if let Some((share, value)) = &percolation {
            attributes.push_str(&format!(",{:.6},{:.6}", share[u], value[u]));
        }
        if let Some(factor) = &precipitation_factor {
            attributes.push_str(&format!(",{:.4}", factor[u]));
        }
        attributes.push('\n');
    }

    // Observed discharge on the forcing dates.
    let discharge = Table::parse(&read_text(&format!("{p}/discharge.csv"))?, "discharge.csv")?;
    let (cd, cq) = (discharge.column("date")?, discharge.column("q_m3s")?);
    let mut observed: BTreeMap<Date, f32> = BTreeMap::new();
    for row in 0..discharge.len() {
        let date = Date::parse(discharge.cell(row, cd))?;
        if let Ok(v) = discharge.cell(row, cq).parse::<f32>()
            && v.is_finite()
        {
            observed.insert(date, v);
        }
    }
    let discharge_m3s: Vec<f32> = dates
        .iter()
        .map(|d| observed.get(d).copied().unwrap_or(f32::NAN))
        .collect();

    // Unit raster on the display grid.
    let fine_header: serde_json::Value =
        serde_json::from_str(&read_text(&format!("{units_dir}/labels.json"))?)
            .map_err(|e| format!("labels.json: {e}"))?;
    let fine = geometry_of(&fine_header)?;
    let terrain: serde_json::Value =
        serde_json::from_str(&read_text(&format!("{out}/terrain.json"))?)
            .map_err(|e| format!("terrain.json: {e}"))?;
    let num = |k: &str| {
        terrain[k]
            .as_f64()
            .ok_or(format!("terrain.json: {k} missing"))
    };
    let display = GridGeometry {
        rows: num("height")? as usize,
        cols: num("width")? as usize,
        origin_x: num("origin_x")?,
        origin_y: num("origin_y")?,
        cell_m: num("cell_m")?,
    };
    let band = read(&format!("{out}/band.u8"))?;
    let inside: Vec<bool> = band.iter().map(|&b| b != crate::terrain::OUTSIDE).collect();
    let raster = display_labels(&labels, units, &fine, &display, &inside)?;
    let unlabelled_cells = raster
        .iter()
        .zip(&inside)
        .filter(|(u, i)| **i && **u == NO_UNIT)
        .count();

    // Geology files (lithology per display cell and per unit) when the catchment has a
    // lithology raster.
    let geology_written = write_geology(
        options,
        &GeologyInput {
            labels: &labels,
            fine: &fine,
            display: &display,
            inside: &inside,
            units,
        },
    )?;

    let manifest = Manifest {
        units,
        outlet_unit: outlet,
        days: dates.len(),
        first_date: dates[0].to_string(),
        last_date: dates[dates.len() - 1].to_string(),
        source_units: format!("{p}/units-{}", options.units),
    };
    write(
        out,
        "basin.json",
        serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?,
    )?;
    write(out, "units.csv", &units_text)?;
    write(out, "links.csv", &links_text)?;
    write(out, "params.txt", &params_text)?;
    let mut zone_files = Vec::new();
    if zones.is_some() {
        let table = Table::parse(&zone_text("zones.csv")?, "zones.csv")?;
        let column = table.column("params")?;
        for k in 0..table.len() {
            let name = table.cell(k, column).to_string();
            if let Some(parent) = Path::new(out).join(&name).parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            write(out, &name, zone_text(&name)?)?;
            zone_files.push(name);
        }
        write(out, "zones.csv", zone_text("zones.csv")?)?;
        write(out, "unit_zones.csv", zone_text("unit_zones.csv")?)?;
    }
    if let Some(text) = &owners_text {
        write(out, "owners.csv", text)?;
    }
    let bands_file = Path::new(out).join("height_bands.csv");
    match &height_bands {
        Some(text) => write(out, "height_bands.csv", text)?,
        // An export without the bands takes away those of an earlier one.
        None if bands_file.exists() => fs::remove_file(&bands_file).map_err(|e| e.to_string())?,
        None => {}
    }
    write(out, "dates.txt", &dates_text)?;
    write(out, "forcing.f32", &forcing_bytes)?;
    write(out, "unit_attributes.csv", &attributes)?;
    write(
        out,
        "discharge_m3s.f32",
        package::f32s_to_bytes(&discharge_m3s),
    )?;
    write(
        out,
        "unit.u16",
        raster
            .iter()
            .flat_map(|u| u.to_le_bytes())
            .collect::<Vec<u8>>(),
    )?;
    let mut files = vec![
        "basin.json",
        "units.csv",
        "links.csv",
        "params.txt",
        "dates.txt",
        "forcing.f32",
        "unit_attributes.csv",
        "discharge_m3s.f32",
        "unit.u16",
    ];
    if geology_written {
        files.extend(["geology.json", "lithology.u8", "unit_geology.csv"]);
    }
    if height_bands.is_some() {
        files.push("height_bands.csv");
    }
    if owners_text.is_some() {
        files.push("owners.csv");
    }
    if zones.is_some() {
        files.extend(["zones.csv", "unit_zones.csv"]);
        files.extend(zone_files.iter().map(String::as_str));
    }
    let bytes = files
        .iter()
        .filter_map(|f| fs::metadata(Path::new(out).join(f)).ok())
        .map(|m| m.len())
        .sum();
    Ok(Summary {
        manifest,
        bytes,
        unlabelled_cells,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn karst_share_is_the_class_mean_per_unit() {
        // Unit 0: two cells of class 0 (limestone, 1.0), two of class 1 (clastic, 0.0);
        // unit 1: one cell of class 2 (mixed, 0.5) and one nodata cell; one cell outside.
        let labels = [0, 0, 0, 0, 1, 1, usize::MAX];
        let class = [0u8, 0, 1, 1, 2, 255, 0];
        let classes = serde_json::json!({"0": "limestone", "1": "clastic rock", "2": "mixed"});
        let table =
            KarstShareTable::parse("class,karst_share\nlimestone,1.0\nmixed,0.5\nclastic rock,0\n")
                .unwrap();
        let shares = karst_shares(&labels, &class, &classes, &table, 3).unwrap();
        assert!((shares[0] - 0.5).abs() < 1e-12);
        assert!((shares[1] - 0.5).abs() < 1e-12);
        assert_eq!(shares[2], 0.0, "no cells");
        assert!(karst_shares(&labels, &class[..3], &classes, &table, 3).is_err());
    }

    fn geometry(rows: usize, cols: usize, x: f64, y: f64, cell: f64) -> GridGeometry {
        GridGeometry {
            rows,
            cols,
            origin_x: x,
            origin_y: y,
            cell_m: cell,
        }
    }

    #[test]
    fn display_labels_vote_by_majority_with_offset() {
        // Fine grid 4 x 6 (25 m); display cells of 50 m start one fine column in.
        // Display cell (0,0) covers fine rows 0-1, cols 1-2; cell (1,0) covers cols 3-4.
        let mut labels = vec![0usize; 24];
        for r in 0..4 {
            for c in 3..6 {
                labels[r * 6 + c] = 1;
            }
        }
        labels[6 + 1] = 1; // minority inside display cell (0,0)
        let fine = geometry(4, 6, 1000.0, 2000.0, 25.0);
        let display = geometry(2, 2, 1025.0, 2000.0, 50.0);
        let inside = [true, true, true, false];
        let out = display_labels(&labels, 2, &fine, &display, &inside).unwrap();
        assert_eq!(out[0], 0);
        assert_eq!(out[1], 1);
        assert_eq!(out[2], 0);
        assert_eq!(out[3], NO_UNIT);
    }

    #[test]
    fn display_labels_fill_unlabelled_inside_cells_from_neighbours() {
        let mut labels = vec![0usize; 16];
        for l in labels.iter_mut().take(8).skip(4) {
            *l = usize::MAX; // second fine row unlabelled
        }
        for r in 2..4 {
            for c in 0..4 {
                labels[r * 4 + c] = 1;
            }
        }
        // Fine rows 0-1 -> display row 0: one labelled row of unit 0 remains; blank it.
        for l in labels.iter_mut().take(4) {
            *l = usize::MAX;
        }
        let fine = geometry(4, 4, 0.0, 100.0, 25.0);
        let display = geometry(2, 2, 0.0, 100.0, 50.0);
        let out = display_labels(&labels, 2, &fine, &display, &[true; 4]).unwrap();
        assert_eq!(out[2], 1);
        assert_eq!(out[3], 1);
        assert_eq!(out[0], 1, "filled from the labelled neighbours");
    }

    #[test]
    fn display_labels_reject_misaligned_grids() {
        let fine = geometry(4, 4, 0.0, 100.0, 25.0);
        let display = geometry(2, 2, 10.0, 100.0, 50.0);
        assert!(display_labels(&[0; 16], 1, &fine, &display, &[true; 4]).is_err());
    }

    /// Compares the exported package with the computation of the command line tool
    /// (`upstream-cli basin`: `unit_mean` of the latitude raster, `unit_class_mean` of the
    /// lithology raster with the region's table, elevation from `units.csv`) for the first
    /// units. Needs `UPSTREAM_CATCHMENT` (catchment directory), `UPSTREAM_UNITS` (the `n` of
    /// `units-<n>`, default 200), `UPSTREAM_KARST_TABLE` and `UPSTREAM_DATA` (the exported
    /// package); skipped when they are not set.
    #[test]
    fn exported_attributes_match_the_cli_computation() {
        let (Ok(catchment), Ok(table_path), Ok(data)) = (
            std::env::var("UPSTREAM_CATCHMENT"),
            std::env::var("UPSTREAM_KARST_TABLE"),
            std::env::var("UPSTREAM_DATA"),
        ) else {
            eprintln!("skipped: UPSTREAM_CATCHMENT, UPSTREAM_KARST_TABLE or UPSTREAM_DATA not set");
            return;
        };
        let n = std::env::var("UPSTREAM_UNITS").unwrap_or_else(|_| "200".into());
        let units_dir = format!("{catchment}/units-{n}");
        let package = package::Package::load(Path::new(&data)).unwrap();
        let units = package.units();
        let labels: Vec<usize> = u32s(&fs::read(format!("{units_dir}/labels.bin")).unwrap())
            .into_iter()
            .map(|l| {
                if l == u32::MAX {
                    usize::MAX
                } else {
                    l as usize
                }
            })
            .collect();
        // Sizes.
        assert_eq!(package.elevation_m.len(), units);
        assert_eq!(package.latitude_deg.len(), units);
        assert_eq!(package.karst_share.len(), units);
        assert_eq!(
            package.forcing.len(),
            package.dates.len() * units * package::VARIABLES
        );
        let source = package::f32s_from_bytes(
            &fs::read(format!("{units_dir}/forcing/forcing.bin")).unwrap(),
        )
        .unwrap();
        assert!(
            package.forcing == source,
            "forcing is copied without change"
        );
        // Latitude as the CLI computes it (`--latitude-raster`).
        let lat =
            package::f32s_from_bytes(&fs::read(format!("{catchment}/grid/dem_lat.bin")).unwrap())
                .unwrap();
        let expected_lat = forcing::unit_mean(&labels, &lat, units);
        // Karst share as the CLI computes it (`--lithology`, `--karst-table`).
        let header: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(format!("{catchment}/grid/lithology.json")).unwrap(),
        )
        .unwrap();
        let class = fs::read(format!("{catchment}/grid/lithology.bin")).unwrap();
        let table = KarstShareTable::parse(&fs::read_to_string(table_path).unwrap()).unwrap();
        let mut value = vec![0.0; 255];
        for (k, name) in header["classes"].as_object().unwrap() {
            value[k.parse::<usize>().unwrap()] = table.share(name.as_str().unwrap());
        }
        let expected_karst = forcing::unit_class_mean(&labels, &class, &value, units);
        // Elevation: the CLI takes it from units.csv.
        let units_table = Table::parse(
            &fs::read_to_string(format!("{units_dir}/units.csv")).unwrap(),
            "units.csv",
        )
        .unwrap();
        for u in 0..units.min(5) {
            assert!(
                (package.latitude_deg[u] - expected_lat[u]).abs() < 1e-5,
                "latitude {u}"
            );
            assert!(
                (package.karst_share[u] - expected_karst[u]).abs() < 1e-5,
                "karst {u}"
            );
            let elevation = units_table.number(u, "mean_elevation_m").unwrap();
            assert!(
                (package.elevation_m[u] - elevation).abs() < 0.5,
                "elevation {u}: {} against {elevation}",
                package.elevation_m[u]
            );
        }
    }
}
