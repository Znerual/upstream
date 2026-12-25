//! `upstream-cli licence ...`: makes the signing key and the licence keys of the game
//! (`docs/modules/licence.md`, crate `upstream-licence`).
//!
//! The private key and the ledger of issued keys live outside the repository, in
//! `$XDG_CONFIG_HOME/upstream/` (else `~/.config/upstream/`): `licence-signing.key` (64 hexadecimal
//! digits, readable by the owner only) and `licences.tsv` (id, name, day of issue, last day).

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use upstream_licence::{self as licence, Licence};

/// Days a key lasts when `--days` is not given.
const DEFAULT_DAYS: i64 = 90;
/// Longest name of a holder, in characters (it is shown on one line in the game).
const NAME_MAX: usize = 80;

const USAGE: &str = "usage: upstream-cli licence keygen [--key FILE]
       upstream-cli licence pubkey [--key FILE]
       upstream-cli licence issue --name NAME [--days N] [--id ID] [--key FILE] [--ledger FILE] [--out FILE]
       upstream-cli licence show <KEY or FILE>";

pub fn run(sub: &str, args: &[String]) -> Result<(), String> {
    match sub {
        "keygen" => keygen(&options(args, &["key"])?),
        "pubkey" => {
            let secret = read_secret(&key_path(&options(args, &["key"])?)?)?;
            println!("{}", licence::to_hex(&licence::public_key(&secret)));
            Ok(())
        }
        "issue" => issue(&options(
            args,
            &["name", "days", "id", "key", "ledger", "out"],
        )?),
        "show" => show(args.first().ok_or(USAGE)?),
        _ => Err(USAGE.into()),
    }
}

/// `--name value` pairs; a name outside `allowed` is an error.
fn options(args: &[String], allowed: &[&str]) -> Result<HashMap<String, String>, String> {
    let mut out = HashMap::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let name = arg
            .strip_prefix("--")
            .filter(|n| allowed.contains(n))
            .ok_or_else(|| format!("unknown argument {arg:?}\n{USAGE}"))?;
        let value = it.next().ok_or_else(|| format!("--{name} needs a value"))?;
        out.insert(name.to_string(), value.clone());
    }
    Ok(out)
}

fn config_dir() -> Result<PathBuf, String> {
    let base = match std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?).join(".config"),
    };
    Ok(base.join("upstream"))
}

fn key_path(options: &HashMap<String, String>) -> Result<PathBuf, String> {
    match options.get("key") {
        Some(path) => Ok(path.into()),
        None => Ok(config_dir()?.join("licence-signing.key")),
    }
}

fn read_secret(path: &Path) -> Result<[u8; 32], String> {
    let text = fs::read_to_string(path).map_err(|e| {
        format!(
            "{}: {e} (make one with `upstream-cli licence keygen`)",
            path.display()
        )
    })?;
    licence::from_hex(&text).ok_or_else(|| format!("{}: not 64 hexadecimal digits", path.display()))
}

/// Writes a new private key; never over an existing one, because every issued key would stop
/// matching a build made with the new public key.
fn keygen(options: &HashMap<String, String>) -> Result<(), String> {
    let path = key_path(options)?;
    let mut secret = [0u8; 32];
    fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut secret))
        .map_err(|e| format!("/dev/urandom: {e}"))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut open = fs::OpenOptions::new();
    open.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    let mut file = open.open(&path).map_err(|e| {
        format!(
            "{}: {e} (an existing key is never replaced)",
            path.display()
        )
    })?;
    writeln!(file, "{}", licence::to_hex(&secret)).map_err(|e| e.to_string())?;
    eprintln!(
        "private key written to {} (keep a backup; never commit it)",
        path.display()
    );
    eprintln!("public key, one line for sim/upstream-licence/src/public_keys.txt:");
    println!("{}", licence::to_hex(&licence::public_key(&secret)));
    Ok(())
}

/// Ids of the ledger, in file order.
fn ledger_ids(path: &Path) -> Result<Vec<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text
            .lines()
            .filter_map(|l| l.split('\t').next())
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The next free id `U-0001`, `U-0002`, ... after the highest number in `ids`.
fn next_id(ids: &[String]) -> String {
    let highest = ids
        .iter()
        .filter_map(|id| id.strip_prefix("U-")?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    format!("U-{:04}", highest + 1)
}

/// The name as it goes into the key, or why it cannot.
fn checked_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("--name is empty".into());
    }
    if name.chars().count() > NAME_MAX {
        return Err(format!("--name is longer than {NAME_MAX} characters"));
    }
    if name.chars().any(char::is_control) {
        return Err("--name contains a control character".into());
    }
    Ok(name.to_string())
}

fn issue(options: &HashMap<String, String>) -> Result<(), String> {
    let name = checked_name(options.get("name").ok_or(USAGE)?)?;
    let days = match options.get("days") {
        Some(text) => text
            .parse::<i64>()
            .ok()
            .filter(|d| (1..=36_500).contains(d))
            .ok_or_else(|| format!("bad --days {text:?} (1 to 36500)"))?,
        None => DEFAULT_DAYS,
    };
    let secret = read_secret(&key_path(options)?)?;
    let ledger = match options.get("ledger") {
        Some(path) => PathBuf::from(path),
        None => config_dir()?.join("licences.tsv"),
    };
    let ids = ledger_ids(&ledger)?;
    let id = match options.get("id") {
        Some(id) if ids.contains(id) => return Err(format!("id {id} is already in the ledger")),
        Some(id) if id.is_empty() || id.contains(char::is_whitespace) => {
            return Err(format!("bad --id {id:?}"));
        }
        Some(id) => id.clone(),
        None => next_id(&ids),
    };
    let today = licence::today();
    let entry = Licence {
        id,
        name,
        issued: licence::days_to_date(today),
        // The day of issue counts: 90 days end on day 89 after it.
        expires: licence::days_to_date(today + days - 1),
        machine: None,
    };
    let key = licence::sign(&entry, &secret);
    // The ledger first: a key that left the house is always on record.
    if let Some(dir) = ledger.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&ledger)
        .and_then(|mut f| {
            writeln!(
                f,
                "{}\t{}\t{}\t{}",
                entry.id, entry.name, entry.issued, entry.expires
            )
        })
        .map_err(|e| format!("{}: {e}", ledger.display()))?;
    eprintln!(
        "{} for {}, {} to {} (ledger: {})",
        entry.id,
        entry.name,
        entry.issued,
        entry.expires,
        ledger.display()
    );
    match options.get("out") {
        Some(path) => fs::write(path, format!("{key}\n")).map_err(|e| format!("{path}: {e}")),
        None => {
            println!("{key}");
            Ok(())
        }
    }
}

/// Checks a key (the text, or a file that holds it) against the public keys of this build.
fn show(key_or_file: &str) -> Result<(), String> {
    let text = fs::read_to_string(key_or_file).unwrap_or_else(|_| key_or_file.to_string());
    match licence::verify(&text, licence::today()) {
        Ok(l) => {
            println!(
                "valid: {} for {}, {} to {}",
                l.id, l.name, l.issued, l.expires
            );
            Ok(())
        }
        Err(problem) => Err(format!("refused: {problem}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_count_on_from_the_highest_number() {
        assert_eq!(next_id(&[]), "U-0001");
        let ids = ["U-0001", "press-1", "U-0012", "U-0003"].map(String::from);
        assert_eq!(next_id(&ids), "U-0013");
    }

    #[test]
    fn names_are_trimmed_and_checked() {
        assert_eq!(checked_name("  Anna Example "), Ok("Anna Example".into()));
        assert!(checked_name("  ").is_err());
        assert!(checked_name("a\tb").is_err());
        assert!(checked_name(&"x".repeat(NAME_MAX + 1)).is_err());
        assert!(checked_name(&"ä".repeat(NAME_MAX)).is_ok());
    }

    #[test]
    fn issue_writes_a_key_that_its_public_key_accepts_and_a_ledger_line() {
        let dir =
            std::env::temp_dir().join(format!("upstream-licence-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
        let opt = |pairs: &[(&str, String)]| -> HashMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect()
        };
        keygen(&opt(&[("key", path("k"))])).unwrap();
        assert!(
            keygen(&opt(&[("key", path("k"))])).is_err(),
            "never replaced"
        );
        let secret = read_secret(Path::new(&path("k"))).unwrap();
        for name in ["Anna Example", "Bert Beispiel"] {
            issue(&opt(&[
                ("name", name.into()),
                ("days", "90".into()),
                ("key", path("k")),
                ("ledger", path("ledger.tsv")),
                ("out", path("out.key")),
            ]))
            .unwrap();
        }
        let key = fs::read_to_string(path("out.key")).unwrap();
        let today = licence::today();
        let keys = [licence::public_key(&secret)];
        let l = licence::verify_with(&key, &keys, &[], today + 89).unwrap();
        assert_eq!(
            (l.id.as_str(), l.name.as_str()),
            ("U-0002", "Bert Beispiel")
        );
        assert!(licence::verify_with(&key, &keys, &[], today + 90).is_err());
        let ledger = fs::read_to_string(path("ledger.tsv")).unwrap();
        assert_eq!(ledger.lines().count(), 2);
        assert!(ledger.starts_with("U-0001\tAnna Example\t"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
