//! Provenance of a game package: `<package>/manifest.json`.
//!
//! A package copies region tables and processed inputs at export time, so a package exported before
//! a fix keeps the old behaviour (it happened twice: an outbreak every winter from an old quality
//! table, then a configuration without `[scenario]`). Every exporter therefore records what it read
//! and wrote, and the game compares the record with the checkout at start-up
//! (`frontend/scripts/native.gd`).
//!
//! Layout (format 1):
//!
//! ```json
//! { "format": 1,
//!   "catchment_toml": "regions/austria/catchments/ybbs-opponitz.toml",
//!   "exporters": {
//!     "export_climate": {
//!       "code":    { "sim/upstream-godot/src/climate_export.rs": "<sha256>", ... },
//!       "inputs":  { "regions/common/climate_game.toml": "<sha256>",
//!                    "data/processed/x/weather/params.txt": null, ... },
//!       "outputs": { "climate/config.toml": "<sha256>", ... } } } }
//! ```
//!
//! - `code`: SHA-256 of the source files that decide what the exporter writes (list and hashes
//!   from `build.rs`, the idea of the library fingerprint).
//! - `inputs`: every file the exporter read outside the package (region tables, `regions/common`
//!   tables, processed inputs), with its SHA-256; `null` for an optional file that was absent at
//!   export time (it makes the package stale when it appears).
//! - `outputs`: every file the exporter wrote, relative to the package.
//!
//! Source paths are relative to the repository root when they lie under it (the checkout the
//! exporter was built in), else absolute; the check resolves them against the checkout of the
//! game. `catchment_toml` (written by `pipeline/build_region.py`, step `display`, with its own
//! section `display` for the display terrain) names the configuration the package is re-exported
//! from.
//!
//! Recording: the export modules read and write through [`read`], [`read_to_string`] and
//! [`write`] (or call [`note_input`], [`note_absent`] for a probe), which note the path in a
//! per-thread list; the exporter binary calls [`start`] first and [`Recording::finish`] after a
//! successful export.

use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs, io,
    path::{Component, Path, PathBuf},
};

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

/// File name of the manifest in the package.
pub const FILE: &str = "manifest.json";
/// Format version.
pub const FORMAT: u64 = 1;

/// Package files that the current exporters always write, by manifest section. A section that
/// does not list one was written by an exporter from before that file existed, so the package is
/// stale even though every file it does record still matches (the borders of the map,
/// `borders.json`, came to the display step after the first packages).
pub const EXPECTED_OUTPUTS: [(&str, &str); 1] = [("display", crate::borders::FILE)];

include!(concat!(env!("OUT_DIR"), "/export_code.rs"));

#[derive(Default)]
struct Notes {
    /// Absolute path read (true) or probed and absent (false).
    inputs: BTreeMap<PathBuf, bool>,
    outputs: Vec<PathBuf>,
}

thread_local! {
    static NOTES: RefCell<Notes> = RefCell::new(Notes::default());
}

/// Absolute path without `.` and `..` components; symbolic links are kept (the repository's
/// `data/` may be a link into another checkout, and the path through the link is the one that
/// is relative to the root).
pub fn normalize(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut out = PathBuf::new();
    for c in absolute.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Repository root of the checkout the exporters were built in.
pub fn build_root() -> PathBuf {
    normalize(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")))
}

/// Notes `path` as an input that was read.
pub fn note_input(path: &Path) {
    let path = normalize(path);
    NOTES.with(|n| {
        n.borrow_mut().inputs.insert(path, true);
    });
}

/// Notes `path` as an optional input that was looked for and is absent; the package becomes stale
/// when it appears. Does nothing when the file exists (a present file that was not taken, such as
/// a lower-priority table, does not matter).
pub fn note_absent(path: &Path) {
    if path.exists() {
        return;
    }
    let path = normalize(path);
    NOTES.with(|n| {
        n.borrow_mut().inputs.entry(path).or_insert(false);
    });
}

/// [`fs::read`] that notes the file as an input.
pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let bytes = fs::read(path.as_ref())?;
    note_input(path.as_ref());
    Ok(bytes)
}

/// [`fs::read_to_string`] that notes the file as an input.
pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    let text = fs::read_to_string(path.as_ref())?;
    note_input(path.as_ref());
    Ok(text)
}

/// [`fs::write`] that notes the file as an output.
pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    fs::write(path.as_ref(), bytes)?;
    let path = normalize(path.as_ref());
    NOTES.with(|n| n.borrow_mut().outputs.push(path));
    Ok(())
}

/// Hex SHA-256 of a file.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut hasher = Sha256::new();
    let mut file = fs::File::open(path)?;
    io::copy(&mut file, &mut hasher)?;
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `path` relative to `root` with `/`, or the absolute path when it is not under `root`.
fn relative_to(path: &Path, root: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(relative) => slashed(relative),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

/// A relative path with `/` as separator.
fn slashed(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// An export in progress: [`start`] clears the notes of this thread.
#[must_use = "call finish after a successful export"]
pub struct Recording {
    exporter: String,
}

/// Starts recording the files read and written by `exporter` (one of the names in
/// [`EXPORT_CODE`]) on this thread.
pub fn start(exporter: &str) -> Recording {
    NOTES.with(|n| *n.borrow_mut() = Notes::default());
    Recording {
        exporter: exporter.to_string(),
    }
}

impl Recording {
    /// Writes the section of the exporter into `<out>/manifest.json` (merged with the sections of
    /// the other exporters), with sources relative to the build root.
    pub fn finish(self, out: &Path) -> Result<(), String> {
        self.finish_with_root(out, &build_root())
    }

    /// [`Recording::finish`] with sources relative to `root`.
    pub fn finish_with_root(self, out: &Path, root: &Path) -> Result<(), String> {
        let notes = NOTES.with(|n| std::mem::take(&mut *n.borrow_mut()));
        let package = normalize(out);
        let root = normalize(root);
        let code = EXPORT_CODE
            .iter()
            .find(|(name, _)| *name == self.exporter)
            .map(|(_, files)| {
                files
                    .iter()
                    .map(|(path, sha)| ((*path).to_string(), Value::from(*sha)))
                    .collect::<Map<_, _>>()
            })
            .ok_or_else(|| format!("unknown exporter {:?}", self.exporter))?;
        let mut inputs = Map::new();
        for (path, read) in &notes.inputs {
            // Files of the package itself (written by an earlier exporter) are covered by its section.
            if path.starts_with(&package) {
                continue;
            }
            let sha = if *read && path.is_file() {
                Value::from(sha256_file(path).map_err(|e| format!("{}: {e}", path.display()))?)
            } else {
                Value::Null
            };
            inputs.insert(relative_to(path, &root), sha);
        }
        let mut outputs = Map::new();
        for path in &notes.outputs {
            let Ok(inside) = path.strip_prefix(&package) else {
                continue;
            };
            let sha = sha256_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
            outputs.insert(slashed(inside), Value::from(sha));
        }
        let section = json!({ "code": code, "inputs": inputs, "outputs": outputs });
        merge_section(out, &self.exporter, section)
    }
}

/// Sets `exporters.<name>` of `<out>/manifest.json` to `section`, keeping the other sections.
pub fn merge_section(out: &Path, name: &str, section: Value) -> Result<(), String> {
    let file = out.join(FILE);
    let mut manifest: Value = match fs::read_to_string(&file) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?,
        Err(_) => json!({ "format": FORMAT, "exporters": {} }),
    };
    let exporters = manifest
        .as_object_mut()
        .ok_or("manifest.json is not an object")?
        .entry("exporters")
        .or_insert_with(|| json!({}));
    exporters
        .as_object_mut()
        .ok_or("manifest.json: exporters is not an object")?
        .insert(name.to_string(), section);
    let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    fs::write(&file, text + "\n").map_err(|e| format!("cannot write {}: {e}", file.display()))
}

/// Result of [`check`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Check {
    /// The package has a readable manifest.
    pub has_manifest: bool,
    /// Why the package does not match the checkout; empty when it does.
    pub problems: Vec<String>,
    /// Catchment configuration of the package (relative to the root), if recorded.
    pub catchment_toml: Option<String>,
    /// Exporters recorded in the manifest.
    pub exporters: Vec<String>,
}

impl Check {
    pub fn stale(&self) -> bool {
        !self.problems.is_empty()
    }
}

fn resolve(path: &str, root: &Path) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        root.join(p)
    }
}

/// Compares the manifest of `package` with the files of the checkout at `root`: every code file and
/// input must have the recorded hash (an input recorded as absent must still be absent), and every
/// output must be in the package unchanged.
pub fn check(package: &Path, root: &Path) -> Check {
    let mut result = Check::default();
    let file = package.join(FILE);
    let manifest: Value = match fs::read_to_string(&file) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                result.problems.push(format!("{FILE} cannot be read: {e}"));
                return result;
            }
        },
        Err(_) => {
            result.problems.push(format!(
                "the package has no {FILE} (exported before the manifest existed)"
            ));
            return result;
        }
    };
    result.has_manifest = true;
    result.catchment_toml = manifest["catchment_toml"].as_str().map(str::to_string);
    if manifest["format"].as_u64() != Some(FORMAT) {
        result.problems.push(format!(
            "{FILE} has format {}, not {FORMAT}",
            manifest["format"]
        ));
        return result;
    }
    let Some(exporters) = manifest["exporters"].as_object() else {
        result.problems.push(format!("{FILE} lists no exporters"));
        return result;
    };
    for (name, section) in exporters {
        result.exporters.push(name.clone());
        for (_, file) in EXPECTED_OUTPUTS.iter().filter(|(s, _)| s == name) {
            if section["outputs"].get(*file).is_none() {
                result.problems.push(format!(
                    "{file}: not written by this exporter version ({name}; exported before the file existed)"
                ));
            }
        }
        for (kind, base) in [("code", root), ("inputs", root), ("outputs", package)] {
            let Some(entries) = section[kind].as_object() else {
                continue;
            };
            for (path, recorded) in entries {
                let actual = resolve(path, base);
                let present = actual.is_file();
                let problem = match (recorded.as_str(), present) {
                    (None, false) => None,
                    (None, true) => Some("appeared after the export"),
                    (Some(_), false) if kind == "outputs" => Some("missing from the package"),
                    (Some(_), false) => Some("missing in the checkout"),
                    (Some(sha), true) => match sha256_file(&actual) {
                        Ok(now) if now == sha => None,
                        Ok(_) if kind == "outputs" => Some("changed in the package"),
                        Ok(_) => Some("changed since the export"),
                        Err(_) => Some("unreadable"),
                    },
                };
                if let Some(problem) = problem {
                    let what = if kind == "code" { "exporter code " } else { "" };
                    result
                        .problems
                        .push(format!("{what}{path}: {problem} ({name})"));
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("upstream-manifest-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A fake checkout with a region table, a processed input and a package exported from them.
    fn exported(name: &str) -> (PathBuf, PathBuf) {
        let root = temp(name);
        fs::create_dir_all(root.join("regions/common")).unwrap();
        fs::create_dir_all(root.join("data/processed/c")).unwrap();
        fs::create_dir_all(root.join("data/export/c")).unwrap();
        // Code entries of the exporter, as in the checkout.
        for (_, files) in EXPORT_CODE.iter().filter(|(n, _)| *n == "export_climate") {
            for (path, _) in *files {
                let source = build_root().join(path);
                let target = root.join(path);
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::copy(source, target).unwrap();
            }
        }
        fs::write(root.join("regions/common/table.toml"), "a = 1\n").unwrap();
        fs::write(root.join("data/processed/c/input.bin"), [1u8, 2, 3]).unwrap();
        let package = root.join("data/export/c");
        let recording = start("export_climate");
        let text = read_to_string(root.join("regions/common/table.toml")).unwrap();
        read(root.join("data/processed/c/input.bin")).unwrap();
        note_absent(&root.join("data/processed/c/optional.txt"));
        fs::create_dir_all(package.join("climate")).unwrap();
        write(package.join("climate/config.toml"), &text).unwrap();
        recording.finish_with_root(&package, &root).unwrap();
        (root, package)
    }

    #[test]
    fn a_fresh_export_matches_the_checkout() {
        let (root, package) = exported("fresh");
        let check = check(&package, &root);
        assert!(check.has_manifest);
        assert_eq!(check.problems, Vec::<String>::new());
        assert_eq!(check.exporters, vec!["export_climate".to_string()]);
        let manifest: Value =
            serde_json::from_str(&fs::read_to_string(package.join(FILE)).unwrap()).unwrap();
        let section = &manifest["exporters"]["export_climate"];
        assert!(section["inputs"]["regions/common/table.toml"].is_string());
        assert!(section["inputs"]["data/processed/c/optional.txt"].is_null());
        assert!(section["outputs"]["climate/config.toml"].is_string());
        assert!(section["code"]["sim/upstream-godot/src/climate_export.rs"].is_string());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_changed_region_table_makes_the_package_stale() {
        let (root, package) = exported("table");
        fs::write(root.join("regions/common/table.toml"), "a = 2\n").unwrap();
        let check = check(&package, &root);
        assert_eq!(
            check.problems,
            vec!["regions/common/table.toml: changed since the export (export_climate)"]
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn new_optional_inputs_missing_outputs_and_code_changes_are_found() {
        let (root, package) = exported("all");
        fs::write(root.join("data/processed/c/optional.txt"), "now here").unwrap();
        fs::remove_file(package.join("climate/config.toml")).unwrap();
        let code = root.join("sim/upstream-godot/src/climate_export.rs");
        fs::write(&code, "// edited\n").unwrap();
        fs::remove_file(root.join("data/processed/c/input.bin")).unwrap();
        let problems = check(&package, &root).problems;
        assert_eq!(problems.len(), 4, "{problems:?}");
        let all = problems.join("\n");
        assert!(all.contains("optional.txt: appeared after the export"));
        assert!(all.contains("climate/config.toml: missing from the package"));
        assert!(all.contains("exporter code sim/upstream-godot/src/climate_export.rs: changed"));
        assert!(all.contains("input.bin: missing in the checkout"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_package_without_manifest_is_stale() {
        let dir = temp("none");
        let check = check(&dir, &dir);
        assert!(!check.has_manifest);
        assert!(check.stale());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sections_of_several_exporters_are_merged() {
        let (root, package) = exported("merge");
        let recording = start("export_sites");
        write(package.join("sites.csv"), "x\n").unwrap();
        recording.finish_with_root(&package, &root).unwrap();
        let check = check(&package, &root);
        assert_eq!(check.exporters, vec!["export_climate", "export_sites"]);
        // The code of export_sites in the fake checkout is absent, so it is reported, and only it.
        assert!(check.problems.iter().all(|p| p.contains("(export_sites)")));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_display_section_without_the_borders_is_stale() {
        let (root, package) = exported("borders");
        let section = json!({ "code": {}, "inputs": {}, "outputs": {} });
        merge_section(&package, "display", section).unwrap();
        let problems = check(&package, &root).problems;
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("borders.json: not written"));
        fs::write(package.join("borders.json"), "{}").unwrap();
        let sha = sha256_file(&package.join("borders.json")).unwrap();
        let section = json!({ "code": {}, "inputs": {}, "outputs": { "borders.json": sha } });
        merge_section(&package, "display", section).unwrap();
        assert_eq!(check(&package, &root).problems, Vec::<String>::new());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn paths_are_relative_to_the_root_or_absolute() {
        let root = Path::new("/a/b");
        assert_eq!(relative_to(Path::new("/a/b/c/d.csv"), root), "c/d.csv");
        assert_eq!(relative_to(Path::new("/x/y.csv"), root), "/x/y.csv");
        assert_eq!(normalize(Path::new("/a/./b/../c")), PathBuf::from("/a/c"));
    }
}
