//! Cache of the flood record: shipped in the package, kept per user when the package does not match.
//!
//! The flood statistics of the player actions come from a run of the hydrology alone over the
//! record (`Game::simulated_annual_maxima`), about 90 % of the load time of a country package.
//! Its result, the annual maxima of the daily outflow of every unit, depends only on the package
//! files, the code of the library, the number of record years and the model attached (the
//! hourly step), so it is computed once and read at later starts.
//!
//! Two places, read in this order:
//!
//! 1. **Shipped:** `<package>/cache/flood_record.bin`. The game only reads it; the pipeline writes
//!    it at the end of the display step (`export_flood_cache`, which loads the package as the game
//!    does with [`ship_to_package`] switched on), so a package comes with its record.
//! 2. **User cache:** `<base>/flood/<package id>.bin`, where `<base>` is `$UPSTREAM_CACHE_DIR`,
//!    else `$XDG_CACHE_HOME/upstream`, else `~/.cache/upstream` (else the system temporary folder),
//!    and the package id is the SHA-256 of the package's canonical path (16 hex digits). When the
//!    shipped file is missing or has another key (another library build, a hand-edited package),
//!    the game computes the record and writes it here, never into the package, so a shipped
//!    package stays as it was exported.
//!
//! The key is the SHA-256 of the library's source fingerprint (`build.rs`: every source file of
//! `upstream-godot`, `upstream-sim` and `upstream-game`), the record years, the model (the hourly
//! step, the region tables of the load by [`tables_fingerprint`]) and the path,
//! size and modification time of every file of the package outside `cache/` and `economy/`. A re-export, a hand
//! edit of a package file or a new library therefore misses both caches and the record is
//! simulated again; a copy of the package that does not keep the modification times misses the
//! shipped file and uses the user cache. A file that cannot be read or written means no cache,
//! never an error.
//!
//! File: the line `upstream flood record 1`, the key (64 hex digits) and a newline, then the
//! number of units (u32), and per unit the number of years (u32) and the maxima (f64), all little
//! endian, so the values come back bit for bit.
//!
//! The same run gives the usual water of every unit (`explain/normals.rs`), kept beside it in
//! `season_normals.bin` with the same key and format; both are needed to skip the run.
//!
//! The record is deterministic (two computations agree bit for bit; a fresh record of a package
//! equals its shipped file) and comes from the CPU whatever the path of the previews, so the shipped
//! file serves every machine.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

const HEADER: &str = "upstream flood record 1\n";
const DIR: &str = "cache";
/// Optional folder of the economic model (`upstream_game::economy2`).
const ECONOMY: &str = "economy";
/// Optional folder of the transport links (`upstream_game::economy2::transport`).
const TRANSPORT: &str = "transport";
const FILE: &str = "flood_record.bin";
/// The usual water of the units from the same run ([`crate::explain::normals`]), same key and format:
/// the rows of [`crate::explain::normals::Normals::to_rows`] in the place of the maxima.
const NORMALS: &str = "season_normals.bin";

/// Whether a computed record is written into the package (the pipeline's `export_flood_cache`)
/// instead of the user cache (the game).
static SHIP: AtomicBool = AtomicBool::new(false);

/// Switches where [`store`] writes: `true` into the package (the pipeline only), `false` into the
/// user cache (the default, the game).
pub fn ship_to_package(on: bool) {
    SHIP.store(on, Ordering::SeqCst);
}

/// Path of the shipped cache file of the package in `dir`.
pub fn path(dir: &Path) -> PathBuf {
    dir.join(DIR).join(FILE)
}

/// Folder of the user cache: `$UPSTREAM_CACHE_DIR`, else `$XDG_CACHE_HOME/upstream`, else
/// `~/.cache/upstream`, else `<temp>/upstream-cache`.
pub(crate) fn user_base() -> PathBuf {
    // Tests never write into the user's cache: a folder of the test thread, else of the process.
    #[cfg(test)]
    {
        return tests::TEST_BASE
            .with(|b| b.borrow().clone())
            .unwrap_or_else(|| {
                std::env::temp_dir().join(format!("upstream-test-cache-{}", std::process::id()))
            });
    }
    #[allow(unreachable_code)]
    let set = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(dir) = set("UPSTREAM_CACHE_DIR") {
        return dir;
    }
    if let Some(dir) = set("XDG_CACHE_HOME") {
        return dir.join("upstream");
    }
    if let Some(home) = set("HOME") {
        return home.join(".cache").join("upstream");
    }
    std::env::temp_dir().join("upstream-cache")
}

/// Path of the user cache file of the package in `dir`, keyed by its canonical path.
pub fn user_path(dir: &Path) -> PathBuf {
    user_base()
        .join("flood")
        .join(format!("{}.bin", package_id(dir)))
}

/// The id of the package in `dir` in the user cache: 16 hex digits of the SHA-256 of its
/// canonical path.
pub fn package_id(dir: &Path) -> String {
    let canonical = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    Sha256::digest(canonical.to_string_lossy().as_bytes())
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The cached maxima of the package in `dir` under `key`: the shipped file first, then the user
/// cache. With `UPSTREAM_IGNORE_SHIPPED_CACHE` set (the loading check, which times a load that
/// simulates the record without touching the package), only the user cache is read.
pub fn load(dir: &Path, key: &str) -> Option<Vec<Vec<f64>>> {
    let ignore_shipped =
        std::env::var_os("UPSTREAM_IGNORE_SHIPPED_CACHE").is_some_and(|v| !v.is_empty());
    let shipped = if ignore_shipped {
        None
    } else {
        read_file(&path(dir), key)
    };
    shipped.or_else(|| read_file(&user_path(dir), key))
}

/// The cached rows of the usual water of the units, from the places of [`load`].
pub fn load_normals(dir: &Path, key: &str) -> Option<Vec<Vec<f64>>> {
    let ignore_shipped =
        std::env::var_os("UPSTREAM_IGNORE_SHIPPED_CACHE").is_some_and(|v| !v.is_empty());
    let shipped = path(dir).with_file_name(NORMALS);
    (!ignore_shipped)
        .then(|| read_file(&shipped, key))
        .flatten()
        .or_else(|| read_file(&user_path(dir).with_extension(NORMALS), key))
}

/// Stores the rows of the usual water where [`store`] puts the maxima.
pub fn store_normals(dir: &Path, key: &str, rows: &[Vec<f64>]) -> Result<PathBuf, String> {
    let target = if SHIP.load(Ordering::SeqCst) {
        path(dir).with_file_name(NORMALS)
    } else {
        user_path(dir).with_extension(NORMALS)
    };
    write_file(&target, key, rows)?;
    Ok(target)
}

/// Stores computed maxima of the package in `dir`: in the user cache, or in the package while
/// [`ship_to_package`] is on. Returns the file written.
pub fn store(dir: &Path, key: &str, maxima: &[Vec<f64>]) -> Result<PathBuf, String> {
    let target = if SHIP.load(Ordering::SeqCst) {
        path(dir)
    } else {
        user_path(dir)
    };
    write_file(&target, key, maxima)?;
    Ok(target)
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
            // The tables of the economic model, the transport links and the avalanches cannot change the water of the record.
            if [DIR, ECONOMY, TRANSPORT, crate::avalanche_game::FOLDER].contains(&rel.as_str()) {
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

/// Region tables that cannot change the hydrology of the record (score, grades, scenario texts and targets,
/// the political camps, the voters and their record, the advisors, the texts of the explanations, the economic model, the transport links, the share market, the simulated news, the hourly electricity balance, the electricity of the states and over the borders and large outages, the avalanches, the sandbox collapse of the Atlantic circulation):
/// left out of the key, so that a new scenario does not cost a new record.
const NOT_HYDROLOGY: [&str; 38] = [
    "avalanche.toml",
    "avalanche_display.toml",
    "outage.toml",
    "outage_sectors.csv",
    "outage_services.csv",
    "outage_states.csv",
    "outage_water.csv",
    "blackstart_plants.csv",
    "grid_ties.csv",
    "power_balance.toml",
    "power_parks.toml",
    "power_regions.toml",
    "power_states.csv",
    "power_borders.csv",
    "economy2.toml",
    "economy_tables.toml",
    "transport.toml",
    "transport_works.toml",
    "market.toml",
    "market_record.csv",
    "news.toml",
    "modes.toml",
    "politics.toml",
    "scenarios.toml",
    "advisors.toml",
    "explain.toml",
    "feature_classes.toml",
    "amoc.toml",
    "amoc_pattern.csv",
    "voters.toml",
    "politics/elections.csv",
    "politics/nation_state.csv",
    "politics/settlement.csv",
    "politics/governments.csv",
    "politics/drivers.csv",
    "politics/tide.csv",
    "politics/president.csv",
    "politics/new_lists.csv",
];

/// SHA-256 (hex) of every file under `regions_dir/common` and `regions_dir/<region>` (relative
/// path and content, sorted by path): the region tables a load reads before the flood record (the
/// water use of `actions.toml`, the hourly step's tables and the rest), so that an edited table
/// gives a new key even when the package and the library are unchanged. Empty when neither
/// folder can be listed.
pub fn tables_fingerprint(regions_dir: &Path, region: &str) -> String {
    let mut lines = Vec::new();
    for sub in ["common", region] {
        let root = regions_dir.join(sub);
        let mut stack = vec![root.clone()];
        while let Some(d) = stack.pop() {
            let Ok(entries) = fs::read_dir(&d) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if NOT_HYDROLOGY.iter().any(|n| p.ends_with(n)) {
                    continue;
                } else if let Ok(bytes) = fs::read(&p) {
                    let rel = p.strip_prefix(regions_dir).unwrap_or(&p);
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    let sum: String = Sha256::digest(&bytes)
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect();
                    lines.push(format!("{rel}:{sum}\n"));
                }
            }
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    lines.sort();
    Sha256::digest(lines.concat().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The cached maxima (`[unit][year]`) if the cache file exists and has `key`.
fn read_file(file: &Path, key: &str) -> Option<Vec<Vec<f64>>> {
    let bytes = fs::read(file).ok()?;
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

/// Writes the maxima with `key` to `target` (through a temporary file, so that a reader never
/// sees half a file and two games writing at once leave one whole file).
fn write_file(target: &Path, key: &str, maxima: &[Vec<f64>]) -> Result<(), String> {
    let mut bytes = format!("{HEADER}{key}\n").into_bytes();
    let count = |n: usize| u32::try_from(n).map_err(|_| "too many values".to_string());
    bytes.extend(count(maxima.len())?.to_le_bytes());
    for m in maxima {
        bytes.extend(count(m.len())?.to_le_bytes());
        for v in m {
            bytes.extend(v.to_le_bytes());
        }
    }
    let folder = target.parent().ok_or("no cache folder")?;
    fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let tmp = folder.join(format!("{FILE}.{}.tmp", std::process::id()));
    fs::write(&tmp, &bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, target).map_err(|e| format!("{}: {e}", target.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::Mutex;

    thread_local! {
        /// User cache folder of the test on this thread (`user_base`).
        pub(super) static TEST_BASE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    }

    /// The ship switch is process-wide: the tests that use it run one at a time.
    static SHIP_LOCK: Mutex<()> = Mutex::new(());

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
    fn an_edited_region_table_changes_the_tables_fingerprint() {
        let dir = package("tables");
        fs::create_dir_all(dir.join("common")).unwrap();
        fs::create_dir_all(dir.join("austria")).unwrap();
        fs::create_dir_all(dir.join("other")).unwrap();
        fs::write(dir.join("common/actions.toml"), "a = 1\n").unwrap();
        fs::write(dir.join("austria/region.toml"), "b = 1\n").unwrap();
        let first = tables_fingerprint(&dir, "austria");
        assert_eq!(first.len(), 64);
        assert_eq!(first, tables_fingerprint(&dir, "austria"));
        // Another region's tables do not count; an edit of the same size does.
        fs::write(dir.join("other/region.toml"), "c = 1\n").unwrap();
        assert_eq!(first, tables_fingerprint(&dir, "austria"));
        fs::write(dir.join("common/actions.toml"), "a = 2\n").unwrap();
        assert_ne!(first, tables_fingerprint(&dir, "austria"));
        let _ = fs::remove_dir_all(&dir);
    }

    /// A user cache folder of its own for a test.
    fn user_cache(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("upstream-user-cache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        TEST_BASE.with(|b| *b.borrow_mut() = Some(dir.clone()));
        dir
    }

    #[test]
    fn the_cache_returns_the_maxima_bit_for_bit_under_its_key() {
        let users = user_cache("roundtrip");
        let dir = package("roundtrip");
        let maxima = vec![vec![1.5, f64::MIN_POSITIVE, 1e300], vec![], vec![0.1 + 0.2]];
        let k = key(&dir, 80, "daily").unwrap();
        assert!(load(&dir, &k).is_none());
        let written = store(&dir, &k, &maxima).unwrap();
        let back = load(&dir, &k).unwrap();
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
        assert!(load(&dir, &changed).is_none());
        // A truncated file is not read.
        let bytes = fs::read(&written).unwrap();
        fs::write(&written, &bytes[..bytes.len() - 3]).unwrap();
        assert!(load(&dir, &k).is_none());
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&users);
    }

    /// The game reads a matching shipped cache and never writes into the package: a miss goes
    /// to the user cache, keyed by the package; the pipeline (ship on) writes the shipped file.
    #[test]
    fn the_game_reads_the_shipped_cache_and_writes_only_the_user_cache() {
        let _guard = SHIP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let users = user_cache("paths");
        let dir = package("paths");
        let other = package("paths-other");
        let k = key(&dir, 80, "daily").unwrap();
        let shipped = vec![vec![1.0, 2.0]];
        // The pipeline ships the record into the package.
        ship_to_package(true);
        assert_eq!(store(&dir, &k, &shipped).unwrap(), path(&dir));
        ship_to_package(false);
        assert_eq!(load(&dir, &k).unwrap(), shipped);
        assert!(
            !user_path(&dir).exists(),
            "a matching shipped cache needs no user cache"
        );
        // Another library build (another key): the game computes and stores in the user cache;
        // the shipped file is left as it was.
        let before = fs::read(path(&dir)).unwrap();
        let k2 = key(&dir, 80, "hourly").unwrap();
        assert!(load(&dir, &k2).is_none());
        let computed = vec![vec![3.0, 4.0]];
        let written = store(&dir, &k2, &computed).unwrap();
        assert_eq!(written, user_path(&dir));
        assert!(written.starts_with(&users));
        assert_eq!(
            fs::read(path(&dir)).unwrap(),
            before,
            "the package was modified"
        );
        // The next start reads the user cache; the shipped key still reads the shipped file.
        assert_eq!(load(&dir, &k2).unwrap(), computed);
        assert_eq!(load(&dir, &k).unwrap(), shipped);
        // The user cache is per package.
        assert_ne!(user_path(&dir), user_path(&other));
        assert!(load(&other, &key(&other, 80, "hourly").unwrap()).is_none());
        // A package that cannot be written (read-only folder) still gets its user cache.
        let mut perms = fs::metadata(&dir).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&dir, perms.clone()).unwrap();
        let k3 = key(&dir, 40, "daily").unwrap();
        assert_eq!(store(&dir, &k3, &computed).unwrap(), user_path(&dir));
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        fs::set_permissions(&dir, perms).unwrap();
        for d in [&dir, &other, &users] {
            let _ = fs::remove_dir_all(d);
        }
    }
}
