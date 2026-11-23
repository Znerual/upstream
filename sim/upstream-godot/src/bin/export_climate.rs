//! Adds the climate files to a game package (after `export_package`). See `frontend/README.md`.
//!
//! Records its inputs and outputs in `<out>/manifest.json` (`upstream_godot::package_manifest`).
//!
//! Usage: export_climate --catchment DIR --out DIR [--regions DIR] --region NAME
//!      [--emissions DIR]
//!
//! `--catchment` is a catchment directory of `pipeline/build_region.py` that has
//! `climate/patterns.csv` (step `climate_patterns`) and, for the weather after the record,
//! `weather/params.txt` (step `weather`); `--regions` defaults to `regions`; `--region` names the folder `regions/<region>/` (required).
//! `--emissions` is the directory of the `emissions` step (default `data/processed/emissions`): the baseline
//! tables `world_<id>.csv` and the country history `country_<ISO3>.csv`, the code in `regions/<region>/region.toml`.

use upstream_godot::climate_export::{Options, export};

const USAGE: &str = "usage: export_climate --catchment DIR --out DIR [--regions DIR] --region NAME [--emissions DIR]";

fn main() {
    let (mut catchment, mut out) = (None, None);
    let (mut regions, mut region) = ("regions".to_string(), None);
    let mut emissions = "data/processed/emissions".to_string();
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next();
        match (flag.as_str(), value) {
            ("--catchment", Some(v)) => catchment = Some(v),
            ("--out", Some(v)) => out = Some(v),
            ("--regions", Some(v)) => regions = v,
            ("--region", Some(v)) => region = Some(v),
            ("--emissions", Some(v)) => emissions = v,
            _ => {
                eprintln!("{USAGE}");
                std::process::exit(2);
            }
        }
    }
    let (Some(catchment), Some(out), Some(region)) = (catchment, out, region) else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    let recording = upstream_godot::package_manifest::start("export_climate");
    let package = std::path::PathBuf::from(&out);
    match export(&Options {
        catchment,
        regions,
        region,
        emissions,
        out,
    })
    .and_then(|line| {
        recording.finish(&package)?;
        Ok(line)
    }) {
        Ok(line) => println!("{line}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
