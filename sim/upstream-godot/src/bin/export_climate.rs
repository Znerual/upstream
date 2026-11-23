//! Adds the climate files to a game package (after `export_package`). See `frontend/README.md`.
//!
//! Usage: export_climate --catchment DIR --out DIR [--regions DIR] [--region NAME]
//!
//! `--catchment` is a catchment directory of `pipeline/build_region.py` that has
//! `climate/patterns.csv` (step `climate_patterns`) and, for the weather after the record,
//! `weather/params.txt` (step `weather`); `--regions` defaults to `regions`, `--region` to `austria`.

use upstream_godot::climate_export::{Options, export};

const USAGE: &str =
    "usage: export_climate --catchment DIR --out DIR [--regions DIR] [--region NAME]";

fn main() {
    let (mut catchment, mut out) = (None, None);
    let (mut regions, mut region) = ("regions".to_string(), "austria".to_string());
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next();
        match (flag.as_str(), value) {
            ("--catchment", Some(v)) => catchment = Some(v),
            ("--out", Some(v)) => out = Some(v),
            ("--regions", Some(v)) => regions = v,
            ("--region", Some(v)) => region = v,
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
    match export(&Options {
        catchment,
        regions,
        region,
        out,
    }) {
        Ok(line) => println!("{line}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
