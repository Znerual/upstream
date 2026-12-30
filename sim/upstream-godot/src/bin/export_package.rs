//! Writes the game package of the distributed basin model into the display terrain
//! package directory. See `frontend/README.md`.
//!
//! Records its inputs and outputs in `<out>/manifest.json` (`upstream_godot::package_manifest`).
//!
//! Usage: export_package --catchment DIR --out DIR [--karst-table CSV] [--aquifer-table CSV] [--percolation-table CSV] [--precipitation-factors CSV] [--height-bands CSV] [--units 200|40] [--params FILE]
//!
//! `DIR` of `--catchment` is a catchment directory of `pipeline/build_region.py`; the
//! karst table is the region's lithology-to-karst table. The units default to 200. `--params`
//! takes the parameter file from elsewhere than the catchment's `units-<n>/`.

use upstream_godot::export::{Options, export};

const USAGE: &str = "usage: export_package --catchment DIR --out DIR [--karst-table CSV] [--aquifer-table CSV] [--percolation-table CSV] [--precipitation-factors CSV] [--height-bands CSV] [--units 200|40] [--params FILE]";

fn main() {
    let (mut catchment, mut out, mut karst_table, mut aquifer_table, mut units) =
        (None, None, None, None, 200);
    let mut params = None;
    let mut percolation_table = None;
    let mut precipitation_factors = None;
    let mut height_bands = None;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next();
        match (flag.as_str(), value) {
            ("--catchment", Some(v)) => catchment = Some(v),
            ("--out", Some(v)) => out = Some(v),
            ("--karst-table", Some(v)) => karst_table = Some(v),
            ("--aquifer-table", Some(v)) => aquifer_table = Some(v),
            ("--percolation-table", Some(v)) => percolation_table = Some(v),
            ("--precipitation-factors", Some(v)) => precipitation_factors = Some(v),
            ("--height-bands", Some(v)) => height_bands = Some(v),
            ("--params", Some(v)) => params = Some(v),
            ("--units", Some(v)) if v.parse::<u32>().is_ok() => units = v.parse().unwrap(),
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
    let options = Options {
        catchment,
        karst_table,
        aquifer_table,
        percolation_table,
        precipitation_factors,
        height_bands,
        units,
        out,
        params,
    };
    let recording = upstream_godot::package_manifest::start("export_package");
    match export(&options).and_then(|s| {
        recording.finish(std::path::Path::new(&options.out))?;
        Ok(s)
    }) {
        Ok(s) => println!(
            "wrote package to {}: {} units, outlet unit {}, {} days {}..{}, {:.2} MB, {} inside display cells without a unit",
            options.out,
            s.manifest.units,
            s.manifest.outlet_unit,
            s.manifest.days,
            s.manifest.first_date,
            s.manifest.last_date,
            s.bytes as f64 / 1e6,
            s.unlabelled_cells
        ),
        Err(message) => {
            eprintln!("error: {message}");
            std::process::exit(1);
        }
    }
}
