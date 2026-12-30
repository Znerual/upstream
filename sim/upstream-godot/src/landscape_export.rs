//! Writes the landscape and supply inputs of a catchment into the game package.
//!
//! The package gets a folder `landscape/` with one sub-folder per component that the
//! catchment has (a component the catchment lacks is simply absent, nothing is region
//! specific), and the manifest `landscape/landscape.json` listing the components:
//!
//! | Component | Files | Source in the catchment folder |
//! |---|---|---|
//! | `landcover` | `shares.csv` (year, unit, class, share), `landcover.toml` (class table), `co2.csv` | `landcover/units-<n>/shares.csv`, the class table and CO2 series passed as arguments |
//! | `moisture` | `links.csv` (the UTrack links between the cells that hold units), `unit_cells.csv` (only with `landcover`) | `landcover/units-<n>/moisture/` |
//! | `waterbodies` | `waterbodies.csv` (region table with construction years), optional `diversions.csv` (transfer tunnels into the bodies) | `waterbodies/waterbodies.csv`, `supply/diversions.csv` |
//! | `hydropower` | `plants.csv` (plant table with units, `upstream_sim::hydropower::Plant`) | `hydropower/plants.csv` |
//! | `ecology` | `barriers.csv` (unit, impassable, passable, river_km: the barrier survey) | `ecology/barriers.csv` |
//! | `wetlands` | `wetlands.csv` (unit, share: present extent), `wetlands.toml` (store parameters), optional `potential.csv` (unit, share: restoration potential, the upper bound of restoring) | `wetlands/units-<n>/` tables and parameter file passed as arguments |
//! | `glaciers` | `glacier-bands.csv`, `glaciers.json`, optional `ice-albedo.csv` (late-summer bare-ice albedo per outline and year, display only) | `glaciers/units-<n>/`, `albedo/ice-albedo.csv` |
//! | `boundaries` | `boundaries.csv` and the series it names | `boundaries/boundaries.csv` |
//! | `quality` | `landuse-units.csv`, `plants.csv`, `surplus.csv`, optional `nitrogen-units.csv`, `deposition-units.csv`, `redox-units.csv`, `roads-units.csv` and `industry.csv`, `quality-common.toml`, `quality-region.toml` | `loads/` and the tables passed as arguments |
//! | `irrigation` | `class_areas.csv` (unit, class, ha), `crops.toml`, `irrigation.toml` | `irrigation/crops.bin` with the unit labels and the tables passed as arguments |
//! | `sediment` | `units.csv` (unit, group, share, kls, klsd, k, channel_slope, lithology_factor), `sediment.toml`, optional `boundaries.csv` (sediment ratings of the boundary inflows) | `sediment/units-<n>/` (`upstream-cli sediment prepare`) and the table passed as argument |
//!
//! Every table is parsed with the loader the game uses before it is copied, so a bad file
//! fails here and not in the game.

use std::fs;
use std::path::{Path, PathBuf};

use upstream_sim::{
    boundary, glacier_layer,
    landcover::{ClassTable, history::ShareHistory},
    moisture::{MoistureLinks, UnitCells},
    sediment::{SedimentParams, parse_units},
    water_use::irrigation::{RegionIrrigation, unit_class_area_ha},
    waterbodies::Record,
    wetland::{WetlandParams, parse_shares},
};

use crate::{package::Table, package_manifest};

/// Tables of the region that the exporter copies (all optional).
#[derive(Clone, Debug, Default)]
pub struct Tables {
    pub landcover_table: Option<PathBuf>,
    pub co2_series: Option<PathBuf>,
    pub quality_common: Option<PathBuf>,
    pub quality_region: Option<PathBuf>,
    pub irrigation_crops: Option<PathBuf>,
    pub irrigation_region: Option<PathBuf>,
    /// Wetland share table (`unit,share`) and parameter file of the wetland layer.
    pub wetland_shares: Option<PathBuf>,
    pub wetland_params: Option<PathBuf>,
    /// Restoration potential per unit (`unit,share`), the upper bound of the restore order.
    pub wetland_potential: Option<PathBuf>,
    /// Peat soils per unit (`unit,share`, GLWD v2 peatland classes).
    pub wetland_peat: Option<PathBuf>,
    /// Glacier band table of the start geometry (`glaciers/inventory-<year>/units-<n>/`), when the
    /// calibration starts from a dated inventory; default `glaciers/units-<n>/glacier-bands.csv`.
    pub glacier_bands: Option<PathBuf>,
    /// Parameter table of the sediment layer (`regions/common/sediment.toml`).
    pub sediment_params: Option<PathBuf>,
}

fn read(path: &Path) -> Result<String, String> {
    package_manifest::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    package_manifest::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Whether the optional input `path` exists; an absent one is noted, so that the package counts as
/// stale when it appears.
fn present(path: &Path) -> bool {
    package_manifest::note_absent(path);
    path.exists()
}

/// Copies the landscape inputs of `catchment` (units of `units_n`) into `<out>/landscape/`.
/// Returns the names of the components written.
pub fn export_landscape(
    catchment: &Path,
    units_n: u32,
    tables: &Tables,
    out: &Path,
) -> Result<Vec<String>, String> {
    let units = Table::parse(
        &read(&catchment.join(format!("units-{units_n}/units.csv")))?,
        "units.csv",
    )?
    .len();
    let root = out.join("landscape");
    if root.exists() {
        fs::remove_dir_all(&root).map_err(|e| e.to_string())?;
    }
    let mut parts: Vec<String> = Vec::new();

    // Land cover.
    let shares = catchment.join(format!("landcover/units-{units_n}/shares.csv"));
    if let (true, Some(table)) = (present(&shares), &tables.landcover_table) {
        let text = read(&shares)?;
        let history = ShareHistory::from_csv(&text)?;
        let class_table = read(table)?;
        let classes = ClassTable::parse(&class_table)?;
        for name in classes.land_names() {
            if !history.classes.iter().any(|c| c == name) {
                return Err(format!("shares file has no class {name:?}"));
            }
        }
        if history.shares[0].len() != units {
            return Err("land-cover shares do not match the number of units".into());
        }
        let dir = root.join("landcover");
        write(&dir.join("shares.csv"), &text)?;
        write(&dir.join("landcover.toml"), &class_table)?;
        if let Some(co2) = &tables.co2_series {
            write(&dir.join("co2.csv"), &read(co2)?)?;
        }
        parts.push("landcover".into());
        // Moisture-recycling links of the units (pipeline step `moisture`), for the land-use
        // feedback on precipitation (roadmap item 13); parsed as the game does.
        let moisture = catchment.join(format!("landcover/units-{units_n}/moisture"));
        if present(&moisture.join("links.csv")) && present(&moisture.join("unit_cells.csv")) {
            let links_text = read(&moisture.join("links.csv"))?;
            let cells_text = read(&moisture.join("unit_cells.csv"))?;
            // The game changes the rain of its units only: the package keeps the links between the
            // cells that hold units (a country's links to every target cell are tens of MB).
            let cells: std::collections::BTreeSet<(String, String)> = cells_text
                .lines()
                .skip(1)
                .filter_map(|l| {
                    let f: Vec<&str> = l.split(',').map(str::trim).collect();
                    (f.len() == 4).then(|| (f[1].to_string(), f[2].to_string()))
                })
                .collect();
            let mut kept = String::from("month,src_lat,src_lon,tgt_lat,tgt_lon,fraction\n");
            for line in links_text.lines().skip(1) {
                let f: Vec<&str> = line.split(',').map(str::trim).collect();
                if f.len() == 6
                    && cells.contains(&(f[1].to_string(), f[2].to_string()))
                    && cells.contains(&(f[3].to_string(), f[4].to_string()))
                {
                    kept.push_str(line);
                    kept.push('\n');
                }
            }
            let links = MoistureLinks::parse(&kept, 1.0)?;
            UnitCells::parse(&cells_text, &links, units)?;
            let dir = root.join("moisture");
            write(&dir.join("links.csv"), &kept)?;
            write(&dir.join("unit_cells.csv"), &cells_text)?;
            parts.push("moisture".into());
        }
    }

    // Water bodies.
    let bodies = catchment.join("waterbodies/waterbodies.csv");
    if present(&bodies) {
        let text = read(&bodies)?;
        let records = Record::parse_table(&text)?;
        if records.iter().any(|r| r.unit >= units) {
            return Err("a water body lies in a unit that does not exist".into());
        }
        if records.iter().any(|r| !r.dropped) {
            write(&root.join("waterbodies/waterbodies.csv"), &text)?;
            parts.push("waterbodies".into());
            // Transfer tunnels into the water bodies (`supply/diversions.csv`, optional).
            let tunnels = catchment.join("supply/diversions.csv");
            if present(&tunnels) {
                let text = read(&tunnels)?;
                upstream_sim::diversion::Diversion::parse_table(&text, units)?;
                write(&root.join("waterbodies/diversions.csv"), &text)?;
            }
        }
    }

    // Hydropower plants (`hydro.rs`): the plants snapped to the units by `upstream-cli hydropower`.
    let plants = catchment.join("hydropower/plants.csv");
    if present(&plants) {
        let text = read(&plants)?;
        let list = upstream_sim::hydropower::Plant::parse_table(&text)?;
        if list.iter().any(|p| p.unit >= units) {
            return Err("a hydropower plant lies in a unit that does not exist".into());
        }
        if !list.is_empty() {
            write(&root.join("hydropower/plants.csv"), &text)?;
            parts.push("hydropower".into());
        }
    }

    // Hydromorphological survey of the ecology model (`ecology_game.rs`): the reaches and the
    // transverse structures per unit (`pipeline/ecology_reaches.py`).
    let reaches = catchment.join("ecology/reaches.csv");
    let barriers = catchment.join("ecology/barriers.csv");
    if present(&reaches) && present(&barriers) {
        let (r, b) = (read(&reaches)?, read(&barriers)?);
        let rows = crate::ecology_game::parse_survey(&r, &b)?;
        if rows.iter().any(|(u, _)| *u >= units) {
            return Err("a survey row names a unit that does not exist".into());
        }
        if !rows.is_empty() {
            write(&root.join("ecology/reaches.csv"), &r)?;
            write(&root.join("ecology/barriers.csv"), &b)?;
            parts.push("ecology".into());
        }
    }

    // Wetlands.
    if let (Some(shares), Some(params)) = (&tables.wetland_shares, &tables.wetland_params) {
        let text = read(shares)?;
        let parsed = parse_shares(&text, units)?;
        let params_text = read(params)?;
        WetlandParams::from_toml(&params_text)?;
        let potential = match &tables.wetland_potential {
            Some(path) => {
                let text = read(path)?;
                let parsed = parse_shares(&text, units)?;
                Some((text, parsed))
            }
            None => None,
        };
        // A catchment with any wetland area, present or restorable, gets the layer; with no
        // present area the store holds nothing until the player restores.
        let any_potential = potential
            .as_ref()
            .is_some_and(|(_, p)| p.iter().any(|s| *s > 0.0));
        if parsed.iter().any(|s| *s > 0.0) || any_potential {
            let dir = root.join("wetlands");
            write(&dir.join("wetlands.csv"), &text)?;
            write(&dir.join("wetlands.toml"), &params_text)?;
            if let Some((text, _)) = &potential {
                write(&dir.join("potential.csv"), text)?;
            }
            // Peat soils (GLWD v2 peatland classes).
            if let Some(peat) = &tables.wetland_peat
                && present(peat)
            {
                let ptext = read(peat)?;
                parse_shares(&ptext, units)?;
                write(&dir.join("peat.csv"), &ptext)?;
            }
            parts.push("wetlands".into());
        }
    }

    // Soil erosion and sediment: the static factors of the units and the parameter table.
    let factors = catchment.join(format!("sediment/units-{units_n}/units.csv"));
    if let Some(params_path) = &tables.sediment_params
        && present(&factors)
    {
        let text = read(&factors)?;
        let units = text
            .lines()
            .skip(1)
            .filter_map(|l| l.split(',').next()?.trim().parse::<usize>().ok())
            .max()
            .map_or(0, |m| m + 1);
        parse_units(&text, units)?;
        let params_text = read(params_path)?;
        SedimentParams::from_toml(&params_text)?;
        let dir = root.join("sediment");
        write(&dir.join("units.csv"), &text)?;
        write(&dir.join("sediment.toml"), &params_text)?;
        // Sediment ratings of the boundary inflows (country packages).
        let ratings = catchment.join(format!("sediment/units-{units_n}/boundaries.csv"));
        if present(&ratings) {
            let rtext = read(&ratings)?;
            upstream_sim::sediment::parse_boundary_ratings(&rtext, units)?;
            write(&dir.join("boundaries.csv"), &rtext)?;
        }
        parts.push("sediment".into());
    }

    // Glaciers.
    let bands = tables
        .glacier_bands
        .clone()
        .unwrap_or_else(|| catchment.join(format!("glaciers/units-{units_n}/glacier-bands.csv")));
    if present(&bands) {
        let text = read(&bands)?;
        let rows = glacier_layer::parse_band_rows(&text)?;
        if !rows.is_empty() {
            let dir = root.join("glaciers");
            write(&dir.join("glacier-bands.csv"), &text)?;
            let meta = bands.with_file_name("glaciers.json");
            write(
                &dir.join("glaciers.json"),
                &package_manifest::read_to_string(&meta).unwrap_or_else(|_| "{}".into()),
            )?;
            // Observed bare-ice albedo (`upstream-cli glacier albedo`), for the glacier view.
            let albedo = catchment.join("albedo/ice-albedo.csv");
            if albedo.exists() {
                let text = read(&albedo)?;
                upstream_sim::glacier_albedo::IceAlbedoSeries::parse(
                    &text,
                    "all",
                    upstream_sim::glacier_albedo::Before::First,
                )?;
                write(&dir.join("ice-albedo.csv"), &text)?;
            }
            parts.push("glaciers".into());
        }
    }

    // Boundary inflows.
    let table = catchment.join("boundaries/boundaries.csv");
    if present(&table) {
        let text = read(&table)?;
        let rows = boundary::parse_table(&text)?;
        let base = table.parent().map(Path::to_path_buf).unwrap_or_default();
        let dir = root.join("boundaries");
        let mut rewritten = String::from("name,kind,reach,neighbour,series\n");
        for r in &rows {
            if r.reach >= units {
                return Err(format!(
                    "boundary {} enters a unit that does not exist",
                    r.name
                ));
            }
            let mut series = r.series.clone();
            if series != "live" && series.parse::<f64>().is_err() {
                let source = Path::new(&series);
                let source = if source.is_absolute() {
                    source.to_path_buf()
                } else {
                    base.join(source)
                };
                let name = format!(
                    "{}-{}",
                    r.name,
                    source
                        .file_name()
                        .map_or(String::new(), |n| n.to_string_lossy().into())
                );
                write(&dir.join(&name), &read(&source)?)?;
                series = name;
            }
            rewritten.push_str(&format!(
                "{},{},{},{},{}\n",
                r.name,
                match r.kind {
                    boundary::BoundaryKind::Observed => "observed",
                    boundary::BoundaryKind::Neighbour => "neighbour",
                    boundary::BoundaryKind::Scenario => "scenario",
                },
                r.reach,
                r.neighbour.clone().unwrap_or_default(),
                series
            ));
        }
        write(&dir.join("boundaries.csv"), &rewritten)?;
        parts.push("boundaries".into());
    }

    // Quality inputs.
    let loads = catchment.join("loads");
    if let (true, Some(common)) = (present(&loads.join("plants.csv")), &tables.quality_common) {
        let dir = root.join("quality");
        for name in ["landuse-units.csv", "plants.csv", "surplus.csv"] {
            write(&dir.join(name), &read(&loads.join(name))?)?;
        }
        for optional in [
            "nitrogen-units.csv",
            "deposition-units.csv",
            "redox-units.csv",
            "roads-units.csv",
            "industry.csv",
        ] {
            let path = loads.join(optional);
            if present(&path) {
                write(&dir.join(optional), &read(&path)?)?;
            }
        }
        write(&dir.join("quality-common.toml"), &read(common)?)?;
        if let Some(region) = &tables.quality_region {
            write(&dir.join("quality-region.toml"), &read(region)?)?;
        }
        parts.push("quality".into());
    }

    // Irrigation fields.
    let crops = catchment.join("irrigation/crops");
    if let (true, Some(crop_table), Some(region)) = (
        present(&crops.with_extension("bin")),
        &tables.irrigation_crops,
        &tables.irrigation_region,
    ) {
        let (crop_text, region_text) = (read(crop_table)?, read(region)?);
        RegionIrrigation::parse(&crop_text, &region_text)?;
        let header: serde_json::Value = serde_json::from_str(&read(&crops.with_extension("json"))?)
            .map_err(|e| e.to_string())?;
        let class_names: Vec<(usize, String)> = header["classes"]
            .as_object()
            .ok_or("crop raster header has no classes")?
            .iter()
            .filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?.to_string())))
            .collect();
        let classes = class_names.iter().map(|c| c.0).max().map_or(0, |m| m + 1);
        let class: Vec<u8> =
            package_manifest::read(crops.with_extension("bin")).map_err(|e| e.to_string())?;
        let labels: Vec<usize> =
            package_manifest::read(catchment.join(format!("units-{units_n}/labels.bin")))
                .map_err(|e| e.to_string())?
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| match u32::from_le_bytes(*b) {
                    u32::MAX => usize::MAX,
                    l => l as usize,
                })
                .collect();
        if labels.len() != class.len() {
            return Err("crop raster does not match the unit labels".into());
        }
        let cell_m = header["transform"][1]
            .as_f64()
            .ok_or("crop raster header has no cell size")?;
        let area = unit_class_area_ha(&labels, &class, classes, units, cell_m * cell_m / 1e4);
        let mut text = String::from("unit,class,area_ha\n");
        for (u, row) in area.iter().enumerate() {
            for (c, name) in &class_names {
                if row[*c] > 0.0 {
                    text.push_str(&format!("{u},{name},{:.3}\n", row[*c]));
                }
            }
        }
        let dir = root.join("irrigation");
        write(&dir.join("class_areas.csv"), &text)?;
        write(&dir.join("crops.toml"), &crop_text)?;
        write(&dir.join("irrigation.toml"), &region_text)?;
        // Irrigated share by district (pipeline/irrigation_districts.py), where the region has it.
        let scale = catchment.join("irrigation/unit_scale.csv");
        if present(&scale) {
            write(&dir.join("unit_scale.csv"), &read(&scale)?)?;
        }
        // Sub-regions of the limits by groundwater level, read by `export_well_limits`.
        let zones = catchment
            .join("irrigation")
            .join(crate::landscape::LEVEL_ZONES);
        if present(&zones) {
            write(&dir.join(crate::landscape::LEVEL_ZONES), &read(&zones)?)?;
        }
        parts.push("irrigation".into());
    }

    write(
        &root.join("landscape.json"),
        &serde_json::json!({ "units": units, "components": parts }).to_string(),
    )?;
    Ok(parts)
}
