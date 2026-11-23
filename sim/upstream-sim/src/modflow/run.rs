//! Running MODFLOW 6 as a subprocess.
//!
//! The executable is the official USGS Linux build (public domain, CC0), downloaded into
//! `.tools/modflow6/mf6` of the repository (see `docs/modules/modflow.md`). [`find_mf6`] looks
//! at the environment variable `MF6_BIN`, then at `.tools/modflow6/mf6` in the current directory
//! and its ancestors. No system installation is used.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Locates the MODFLOW 6 executable, if present.
pub fn find_mf6() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("MF6_BIN") {
        let p = PathBuf::from(p);
        return p.is_file().then_some(p);
    }
    let mut dir = std::env::current_dir().ok()?;
    loop {
        let candidate = dir.join(".tools/modflow6/mf6");
        if candidate.is_file() {
            return Some(candidate);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Outcome of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct RunInfo {
    /// Wall-clock time of the subprocess, s.
    pub seconds: f64,
}

/// Runs `mf6` in `dir` (which holds `mfsim.nam`) and checks for normal termination.
pub fn run(mf6: &Path, dir: &Path) -> Result<RunInfo, String> {
    let started = std::time::Instant::now();
    let output = Command::new(mf6)
        .arg("mfsim.nam")
        .current_dir(dir)
        .output()
        .map_err(|e| format!("cannot start {}: {e}", mf6.display()))?;
    let seconds = started.elapsed().as_secs_f64();
    let listing = std::fs::read_to_string(dir.join("mfsim.lst")).unwrap_or_default();
    if !output.status.success() || !listing.contains("Normal termination of simulation") {
        let tail: Vec<&str> = listing.lines().rev().take(25).collect();
        return Err(format!(
            "MODFLOW 6 failed in {} (status {:?}); stdout tail:\n{}\nlisting tail:\n{}",
            dir.display(),
            output.status.code(),
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .rev()
                .take(15)
                .collect::<Vec<_>>()
                .join("\n"),
            tail.into_iter().rev().collect::<Vec<_>>().join("\n")
        ));
    }
    Ok(RunInfo { seconds })
}
