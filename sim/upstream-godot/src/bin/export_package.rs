//! Writes the game package of the distributed basin model into the display terrain
//! package directory. See `frontend/README.md`.
//!
//! Usage: export_package [--processed DIR] [--units 200|40] [--out DIR]
//! Defaults: `data/processed/ybbs`, 200 (5 km units), `data/export/ybbs`.

use upstream_godot::export::{Options, export};

fn main() {
    let mut options = Options {
        processed: "data/processed/ybbs".into(),
        units: 200,
        out: "data/export/ybbs".into(),
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next();
        match (flag.as_str(), value) {
            ("--processed", Some(v)) => options.processed = v,
            ("--out", Some(v)) => options.out = v,
            ("--units", Some(v)) if v.parse::<u32>().is_ok() => options.units = v.parse().unwrap(),
            _ => {
                eprintln!("usage: export_package [--processed DIR] [--units 200|40] [--out DIR]");
                std::process::exit(2);
            }
        }
    }
    match export(&options) {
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
