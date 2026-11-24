//! Adds the settlements and industrial sites of the map to a game package.
//!
//! Records its inputs and outputs in `<out>/manifest.json` (`upstream_godot::package_manifest`).
//!
//! Usage: export_sites --catchment DIR --out DIR --params TOML [--industry CSV] [--eprtr CSV]
//!          [--built JSON] [--site-history TOML]
//!
//! `--catchment` is the catchment directory of `pipeline/build_region.py` (with `population/`),
//! `--out` the package directory (the display terrain and the demand tables must be in it),
//! `--params` the display parameters (`regions/common/sites.toml`), `--industry` the candidate
//! list of `pipeline/industry_download.py`, `--eprtr` the region table of industrial releases to
//! water (`pipeline/eprtr_convert.py`), `--built` a land-cover manifest whose `history` list holds
//! the built-up reconstruction for the back-cast of the settlements before the first population
//! epoch, `--site-history` the region's site history table (`regions/<region>/site_history.toml`,
//! the national treatment share that dates the wastewater plants). Writes
//! `<out>/landscape/settlements.csv` and `industry.csv`; see `upstream_godot::sites_export` and
//! `upstream_godot::sites_history`.

use std::path::{Path, PathBuf};

const USAGE: &str = "usage: export_sites --catchment DIR --out DIR --params TOML [--industry CSV] \
                     [--eprtr CSV] [--built JSON] [--site-history TOML]";

fn main() {
    let (mut catchment, mut out, mut params, mut industry, mut eprtr) =
        (None, None, None, None, None);
    let (mut built, mut history) = (None, None);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let Some(value) = args.next() else {
            eprintln!("{USAGE}");
            std::process::exit(2);
        };
        let path = PathBuf::from(value);
        match flag.as_str() {
            "--catchment" => catchment = Some(path),
            "--out" => out = Some(path),
            "--params" => params = Some(path),
            "--industry" => industry = Some(path),
            "--eprtr" => eprtr = Some(path),
            "--built" => built = Some(path),
            "--site-history" => history = Some(path),
            _ => {
                eprintln!("{USAGE}");
                std::process::exit(2);
            }
        }
    }
    let (Some(catchment), Some(out), Some(params)) = (catchment, out, params) else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    let recording = upstream_godot::package_manifest::start("export_sites");
    match upstream_godot::sites_export::export_sites_with_history(
        Path::new(&catchment),
        Path::new(&out),
        Path::new(&params),
        industry.as_deref(),
        eprtr.as_deref(),
        built.as_deref(),
        history.as_deref(),
    )
    .and_then(|counts| {
        recording.finish(&out)?;
        Ok(counts)
    }) {
        Ok((s, i)) => println!(
            "wrote {s} settlements and {i} industrial sites to {}/landscape",
            out.display()
        ),
        Err(e) => {
            eprintln!("export_sites: {e}");
            std::process::exit(1);
        }
    }
}
