//! GDScript access to the package check (`UpstreamPackage`): compares the manifest of a package
//! (`package_manifest.rs`) with the files of the checkout at start-up (`frontend/scripts/native.gd`).

use std::path::Path;

use godot::prelude::*;

use crate::package_manifest;

/// Freshness of an exported package against the checkout.
#[derive(GodotClass)]
#[class(base=RefCounted, init)]
struct UpstreamPackage {
    base: Base<RefCounted>,
}

#[godot_api]
impl UpstreamPackage {
    /// Compares the package in `dir` with the checkout at `root` (the repository root). Returns
    /// `stale` (bool), `problems` (strings), `has_manifest` (bool), `catchment_toml` (path relative
    /// to the root, empty when not recorded) and `exporters` (names of the recorded exporters).
    #[func]
    fn check(&self, dir: GString, root: GString) -> VarDictionary {
        let check =
            package_manifest::check(Path::new(&dir.to_string()), Path::new(&root.to_string()));
        let mut out = VarDictionary::new();
        out.set("stale", check.stale());
        out.set("has_manifest", check.has_manifest);
        let strings = |v: &[String]| v.iter().map(GString::from).collect::<PackedStringArray>();
        out.set("problems", &strings(&check.problems));
        out.set(
            "catchment_toml",
            &GString::from(check.catchment_toml.as_deref().unwrap_or("")),
        );
        out.set("exporters", &strings(&check.exporters));
        out
    }
}
