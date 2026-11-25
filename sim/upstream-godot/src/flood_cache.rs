//! Cache of the flood record in the package directory.
//!
//! The flood statistics of the player actions come from a run of the hydrology alone over the
//! record (`Game::simulated_annual_maxima`), about 90 % of the load time of a country package.
//! Its result, the annual maxima of the daily outflow of every unit, depends only on the package
//! files, the code of the library and the number of record years, so it is written once to
//! `<package>/cache/flood_record.bin` and read at later starts.
//!
//! The key is the SHA-256 of the library's source fingerprint (`build.rs`: every source file of
//! `upstream-godot`, `upstream-sim` and `upstream-game`), the record years and the path, size and
//! modification time of every file of the package outside `cache/`. A re-export, a hand edit of a
//! package file or a new library therefore misses the cache and the record is simulated again; a
//! file that cannot be read or written means no cache, never an error.
//!
//! File: the line `upstream flood record 1`, the key (64 hex digits) and a newline, then the
//! number of units (u32), and per unit the number of years (u32) and the maxima (f64), all little
//! endian, so the values come back bit for bit.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

const HEADER: &str = "upstream flood record 1\n";
const DIR: &str = "cache";
const FILE: &str = "flood_record.bin";

/// Path of the cache file of the package in `dir`.
pub fn path(dir: &Path) -> PathBuf {
    dir.join(DIR).join(FILE)
}

/// Every file under `dir` outside `cache/` (relative path with `/`, size, modification time in
/// ns since 1970), sorted by path.
fn files(dir: &Path) -> Option<Vec<(String, u64, u128)>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).ok()? {
            let entry = entry.ok()?;
            let p = entry.path();
            let rel = p
                .strip_prefix(dir)
                .ok()?
                .to_string_lossy()
                .replace('\\', "/");
            if rel == DIR {
                continue;
            }
            let meta = fs::metadata(&p).ok()?;
            if meta.is_dir() {
                stack.push(p);
            } else {
                let mtime = meta
                    .modified()
                    .ok()?
                    .duration_since(UNIX_EPOCH)
                    .ok()?
                    .as_nanos();
                out.push((rel, meta.len(), mtime));
            }
        }
    }
    out.sort();
    Some(out)
}

/// Key of the flood record of the package in `dir` for `record_years` (`None` when the package
/// cannot be listed); `model` describes what the run attaches beyond the package (the hourly
/// step and its tables), so that a changed region table gives a new record.
pub fn key(dir: &Path, record_years: usize, model: &str) -> Option<String> {
    let mut h = Sha256::new();
    h.update(env!("UPSTREAM_SOURCE_FINGERPRINT").as_bytes());
    h.update(format!("\nrecord_years {record_years}\n").as_bytes());
    h.update(model.as_bytes());
    for (rel, size, mtime) in files(dir)? {
        h.update(format!("{rel}\t{size}\t{mtime}\n").as_bytes());
    }
    Some(
        h.finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
    )
}

/// The cached maxima (`[unit][year]`) if the cache file exists and has `key`.
pub fn read(dir: &Path, key: &str) -> Option<Vec<Vec<f64>>> {
    let bytes = fs::read(path(dir)).ok()?;
    let head = format!("{HEADER}{key}\n");
    let mut rest = bytes.strip_prefix(head.as_bytes())?;
    let u32_of = |rest: &mut &[u8]| -> Option<u32> {
        let (a, b) = rest.split_at_checked(4)?;
        *rest = b;
        Some(u32::from_le_bytes(a.try_into().ok()?))
    };
    let units = u32_of(&mut rest)? as usize;
    let mut out = Vec::with_capacity(units);
    for _ in 0..units {
        let n = u32_of(&mut rest)? as usize;
        let (vals, b) = rest.split_at_checked(n * 8)?;
        rest = b;
        out.push(
            vals.as_chunks::<8>()
                .0
                .iter()
                .map(|c| f64::from_le_bytes(*c))
                .collect(),
        );
    }
    rest.is_empty().then_some(out)
}

/// Writes the maxima with `key` (through a temporary file, so that a reader never sees half a
/// file and two games writing at once leave one whole file).
pub fn write(dir: &Path, key: &str, maxima: &[Vec<f64>]) -> Result<(), String> {
    let mut bytes = format!("{HEADER}{key}\n").into_bytes();
    let count = |n: usize| u32::try_from(n).map_err(|_| "too many values".to_string());
    bytes.extend(count(maxima.len())?.to_le_bytes());
    for m in maxima {
        bytes.extend(count(m.len())?.to_le_bytes());
        for v in m {
            bytes.extend(v.to_le_bytes());
        }
    }
    let target = path(dir);
    let folder = target.parent().ok_or("no cache folder")?;
    fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let tmp = folder.join(format!("{FILE}.{}.tmp", std::process::id()));
    fs::write(&tmp, &bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, &target).map_err(|e| format!("{}: {e}", target.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "upstream-flood-cache-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("landscape")).unwrap();
        fs::write(dir.join("params.txt"), "a = 1\n").unwrap();
        fs::write(dir.join("landscape/landscape.json"), "{}").unwrap();
        dir
    }

    #[test]
    fn the_cache_returns_the_maxima_bit_for_bit_under_its_key() {
        let dir = package("roundtrip");
        let maxima = vec![vec![1.5, f64::MIN_POSITIVE, 1e300], vec![], vec![0.1 + 0.2]];
        let k = key(&dir, 80, "daily").unwrap();
        assert!(read(&dir, &k).is_none());
        write(&dir, &k, &maxima).unwrap();
        let back = read(&dir, &k).unwrap();
        assert_eq!(back.len(), 3);
        for (a, b) in back.iter().flatten().zip(maxima.iter().flatten()) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        // The cache folder itself does not change the key.
        assert_eq!(key(&dir, 80, "daily").unwrap(), k);
        // Another record length, another model (the hourly step) or a changed package file misses.
        assert_ne!(key(&dir, 40, "daily").unwrap(), k);
        assert_ne!(key(&dir, 80, "hourly").unwrap(), k);
        fs::write(dir.join("params.txt"), "a = 2, longer\n").unwrap();
        let changed = key(&dir, 80, "daily").unwrap();
        assert_ne!(changed, k);
        assert!(read(&dir, &changed).is_none());
        // A truncated file is not read.
        let bytes = fs::read(path(&dir)).unwrap();
        fs::write(path(&dir), &bytes[..bytes.len() - 3]).unwrap();
        assert!(read(&dir, &k).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
