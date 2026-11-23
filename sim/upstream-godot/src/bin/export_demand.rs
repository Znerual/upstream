//! Adds the water demand tables to a game package.
//!
//! Records its inputs and outputs in `<out>/manifest.json` (`upstream_godot::package_manifest`).
//!
//! Usage: export_demand --catchment DIR --water-use TOML --out DIR [--units 200|40]
//!
//! `DIR` of `--catchment` is the catchment directory of `pipeline/build_region.py` whose
//! `population/units-<n>/` holds the `demand-<year>.csv` tables of `upstream-cli demand`;
//! `--water-use` is the region's water-use table (`regions/<region>/water_use.toml`); `--out`
//! is the package directory written by `export_package`. Writes `demand/` and `water_use.toml`.

use std::path::Path;

const USAGE: &str =
    "usage: export_demand --catchment DIR --water-use TOML --out DIR [--units 200|40]";

fn main() {
    let (mut catchment, mut water_use, mut out, mut units) = (None, None, None, 200u32);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next();
        match (flag.as_str(), value) {
            ("--catchment", Some(v)) => catchment = Some(v),
            ("--water-use", Some(v)) => water_use = Some(v),
            ("--out", Some(v)) => out = Some(v),
            ("--units", Some(v)) if v.parse::<u32>().is_ok() => units = v.parse().unwrap(),
            _ => {
                eprintln!("{USAGE}");
                std::process::exit(2);
            }
        }
    }
    let (Some(catchment), Some(water_use), Some(out)) = (catchment, water_use, out) else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    let recording = upstream_godot::package_manifest::start("export_demand");
    match upstream_godot::water::export_demand(
        Path::new(&catchment),
        units,
        Path::new(&water_use),
        Path::new(&out),
    )
    .and_then(|years| {
        recording.finish(Path::new(&out))?;
        Ok(years)
    }) {
        Ok(years) => println!("wrote demand tables for {years:?} to {out}/demand"),
        Err(e) => {
            eprintln!("export_demand: {e}");
            std::process::exit(1);
        }
    }
}
