//! Ships the flood record with a game package: `<out>/cache/flood_record.bin`.
//!
//! Usage: export_flood_cache --out DIR --regions DIR --region NAME
//!
//! Loads the package with its player actions as the game does (`Campaign::load_with_progress`)
//! on the CPU path (`compute::force_cpu`) with `flood_cache::ship_to_package` switched on, so the simulated annual maxima of the record
//! are written into the package instead of the user cache (`upstream_godot::flood_cache`). A
//! package whose shipped record already has the current key is left as it is. The last step of
//! `pipeline/build_region.py --steps display`, after every other file of the package is written
//! (the key covers the size and modification time of every package file outside `cache/`).

use std::path::Path;

const USAGE: &str = "usage: export_flood_cache --out DIR --regions DIR --region NAME";

fn main() {
    let (mut out, mut regions, mut region) = (None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next();
        match (flag.as_str(), value) {
            ("--out", Some(v)) => out = Some(v),
            ("--regions", Some(v)) => regions = Some(v),
            ("--region", Some(v)) => region = Some(v),
            _ => {
                eprintln!("{USAGE}");
                std::process::exit(2);
            }
        }
    }
    let (Some(out), Some(regions), Some(region)) = (out, regions, region) else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    let dir = Path::new(&out);
    upstream_godot::flood_cache::ship_to_package(true);
    // The shipped record is the CPU path's: on a machine with a graphics card the setting `auto`
    // would compute the GPU path's record into the user cache and ship nothing.
    upstream_godot::compute::force_cpu();
    let progress = upstream_godot::load_progress::Progress::none();
    match upstream_godot::actions::Campaign::load_with_progress(
        dir,
        Path::new(&regions),
        &region,
        1,
        &progress,
    ) {
        Ok(_) => {
            let file = upstream_godot::flood_cache::path(dir);
            // The usual water of the units comes from the same run (`explain/normals.rs`).
            if file.exists() && file.with_file_name("season_normals.bin").exists() {
                println!("flood record shipped in {}", file.display());
            } else {
                eprintln!(
                    "export_flood_cache: no flood record was written to {}",
                    file.display()
                );
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("export_flood_cache: {e}");
            std::process::exit(1);
        }
    }
}
