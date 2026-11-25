//! Adds the landscape and supply inputs (land cover, water bodies, glaciers, boundary inflows,
//! quality loads, irrigation fields) to a game package.
//!
//! Records its inputs and outputs in `<out>/manifest.json` (`upstream_godot::package_manifest`).
//!
//! Usage: export_landscape --catchment DIR --out DIR [--units 200|40] [--landcover-table TOML]
//! [--co2 CSV] [--quality-common TOML] [--quality-region TOML] [--irrigation-crops TOML]
//! [--irrigation-region TOML] [--wetlands CSV --wetland-params TOML [--wetland-potential CSV]] [--sediment-params TOML]
//!
//! `--catchment` is the catchment directory of `pipeline/build_region.py`, `--out` the package
//! directory written by `export_package`. Components the catchment lacks are skipped; see
//! `upstream_godot::landscape_export` for the layout of `<out>/landscape/`.

use std::path::{Path, PathBuf};

use upstream_godot::landscape_export::{Tables, export_landscape};

const USAGE: &str = "usage: export_landscape --catchment DIR --out DIR [--units 200|40] \
[--landcover-table TOML] [--co2 CSV] [--quality-common TOML] [--quality-region TOML] \
[--irrigation-crops TOML] [--irrigation-region TOML] [--wetlands CSV --wetland-params TOML \
[--wetland-potential CSV] [--wetland-peat CSV]] [--glacier-bands CSV] [--sediment-params TOML]";

fn main() {
    let (mut catchment, mut out, mut units) = (None, None, 200u32);
    let mut tables = Tables::default();
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let Some(value) = args.next() else {
            eprintln!("{USAGE}");
            std::process::exit(2);
        };
        let path = PathBuf::from(&value);
        match flag.as_str() {
            "--catchment" => catchment = Some(path),
            "--out" => out = Some(path),
            "--units" if value.parse::<u32>().is_ok() => units = value.parse().unwrap(),
            "--landcover-table" => tables.landcover_table = Some(path),
            "--co2" => tables.co2_series = Some(path),
            "--quality-common" => tables.quality_common = Some(path),
            "--quality-region" => tables.quality_region = Some(path),
            "--irrigation-crops" => tables.irrigation_crops = Some(path),
            "--irrigation-region" => tables.irrigation_region = Some(path),
            "--wetlands" => tables.wetland_shares = Some(path),
            "--wetland-params" => tables.wetland_params = Some(path),
            "--wetland-potential" => tables.wetland_potential = Some(path),
            "--wetland-peat" => tables.wetland_peat = Some(path),
            "--glacier-bands" => tables.glacier_bands = Some(path),
            "--sediment-params" => tables.sediment_params = Some(path),
            _ => {
                eprintln!("{USAGE}");
                std::process::exit(2);
            }
        }
    }
    let (Some(catchment), Some(out)) = (catchment, out) else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    let recording = upstream_godot::package_manifest::start("export_landscape");
    match export_landscape(Path::new(&catchment), units, &tables, Path::new(&out)).and_then(
        |parts| {
            recording.finish(&out)?;
            Ok(parts)
        },
    ) {
        Ok(parts) => println!(
            "wrote landscape components {parts:?} to {}/landscape",
            out.display()
        ),
        Err(e) => {
            eprintln!("export_landscape: {e}");
            std::process::exit(1);
        }
    }
}
