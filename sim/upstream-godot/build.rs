//! Embeds a fingerprint of the Rust sources the library is built from.
//!
//! The front end computes the same fingerprint from the checkout at start-up
//! (`frontend/scripts/native.gd`). When they differ, `frontend/bin/` holds a library built from
//! other sources (typically after a merge or checkout without `frontend/build.sh`), and the
//! game says so instead of failing on a missing class or method.
//!
//! Fingerprint: SHA-256 (hex) of the lines `<path>:<sha256 of file>\n`, one per `Cargo.toml`
//! and per file under `src/` of the crates in `CRATES`, sorted by path; paths are relative to
//! `sim/` and use `/`.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Crates whose sources end up in the GDExtension library.
const CRATES: [&str; 3] = ["upstream-godot", "upstream-sim", "upstream-game"];

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else {
            out.push(path);
        }
    }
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
        println!(
            "cargo:rerun-if-changed={}",
            krate.join("Cargo.toml").display()
        );
        println!("cargo:rerun-if-changed={}", krate.join("src").display());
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
}
