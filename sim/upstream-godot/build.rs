//! Embeds a fingerprint of the Rust sources the library is built from.
//!
//! The front end computes the same fingerprint from the checkout at start-up
//! (`frontend/scripts/native.gd`). When they differ, `frontend/bin/` holds a library built from
//! other sources (typically after a merge or checkout without `frontend/build.sh`), and the
//! game says so instead of failing on a missing class or method.
//!
//! Fingerprint: SHA-256 (hex) of the lines `<path>:<sha256 of file>\n`, one per `Cargo.toml`
//! and per file under `src/` of the crates in `CRATES`, sorted by path; paths are relative to
//! `sim/` and use `/`. Files that only tests compile (`tests.rs`, `*_tests.rs`) are left out: they do not
//! change the library, and a change in them needs no new one.
//!
//! It also writes `export_code.rs` into `OUT_DIR`: per package exporter the SHA-256 of the source
//! files that decide what it writes (`EXPORTERS`). The exporters copy them into the package
//! manifest (`src/package_manifest.rs`), and the game compares them with the checkout, so a
//! package written by older exporter code counts as stale.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Crates whose sources end up in the GDExtension library.
const CRATES: [&str; 5] = [
    "upstream-godot",
    "upstream-sim",
    "upstream-game",
    "upstream-language",
    "upstream-licence",
];

/// Source files (relative to `sim/`) that decide what each exporter binary writes into a package:
/// the binary, its export module and the manifest module. Library functions of `upstream-sim` that
/// the export modules call are not listed (a change there that alters an export needs a re-export
/// by hand), except the emissions tables, which only the climate export uses.
const EXPORTERS: [(&str, &[&str]); 5] = [
    (
        "export_package",
        &[
            "upstream-godot/src/bin/export_package.rs",
            "upstream-godot/src/export.rs",
            "upstream-godot/src/geology.rs",
            "upstream-godot/src/package_manifest.rs",
        ],
    ),
    (
        "export_demand",
        &[
            "upstream-godot/src/bin/export_demand.rs",
            "upstream-godot/src/water.rs",
            "upstream-godot/src/population_path.rs",
            "upstream-godot/src/package_manifest.rs",
        ],
    ),
    (
        "export_climate",
        &[
            "upstream-godot/src/bin/export_climate.rs",
            "upstream-godot/src/climate_export.rs",
            "upstream-sim/src/emissions_data.rs",
            "upstream-godot/src/package_manifest.rs",
        ],
    ),
    (
        "export_landscape",
        &[
            "upstream-godot/src/bin/export_landscape.rs",
            "upstream-godot/src/landscape_export.rs",
            "upstream-godot/src/package_manifest.rs",
        ],
    ),
    (
        "export_sites",
        &[
            "upstream-godot/src/bin/export_sites.rs",
            "upstream-godot/src/sites_export.rs",
            "upstream-godot/src/package_manifest.rs",
        ],
    ),
];

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if !tests_only(&path) {
            out.push(path);
        }
    }
}

/// A file of tests by its name, as in `native.gd` (`test_files_are_left_out_of_the_library` in `src/lib.rs`).
fn tests_only(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n == "tests.rs" || n.ends_with("_tests.rs"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let sim = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate lies in sim/");
    let mut files = Vec::new();
    for name in CRATES {
        let krate = sim.join(name);
        files.push(krate.join("Cargo.toml"));
        collect(&krate.join("src"), &mut files);
    }
    // File by file: a folder would count the tests too. A new file comes with a change of the file that names it.
    for path in &files {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let mut lines: Vec<String> = files
        .iter()
        .map(|path| {
            let relative = path.strip_prefix(sim).expect("under sim/");
            let relative = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let bytes = std::fs::read(path).expect("readable source file");
            format!("{relative}:{}\n", hex(&Sha256::digest(&bytes)))
        })
        .collect();
    lines.sort();
    let fingerprint = hex(&Sha256::digest(lines.concat().as_bytes()));
    println!("cargo:rustc-env=UPSTREAM_SOURCE_FINGERPRINT={fingerprint}");

    let mut code = String::from(
        "/// Exporter name and its source files (path from the repository root, SHA-256).\n",
    );
    code.push_str("pub const EXPORT_CODE: &[(&str, &[(&str, &str)])] = &[\n");
    for (exporter, files) in EXPORTERS {
        code.push_str(&format!("    (\"{exporter}\", &[\n"));
        for file in files {
            let bytes = std::fs::read(sim.join(file)).expect("exporter source file");
            code.push_str(&format!(
                "        (\"sim/{file}\", \"{}\"),\n",
                hex(&Sha256::digest(&bytes))
            ));
        }
        code.push_str("    ]),\n");
    }
    code.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(out.join("export_code.rs"), code).expect("writable OUT_DIR");
}
