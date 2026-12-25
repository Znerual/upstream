//! The German catalogues of the front end, for tests.

use crate::Catalogue;

/// The entries of the German catalogues as they stand in the files.
pub fn german_entries() -> Vec<(String, String)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../frontend/lang/de/");
    let mut out = Vec::new();
    for name in ["patterns", "scripts", "rules", "simulation"] {
        let po = std::fs::read_to_string(format!("{folder}{name}.po")).unwrap();
        let field = |line: &str, key: &str| -> Option<String> {
            let quoted = line.strip_prefix(key)?.trim();
            let quoted = quoted.strip_prefix('"')?.strip_suffix('"')?;
            Some(quoted.replace("\\n", "\n").replace("\\\"", "\""))
        };
        let mut id = String::new();
        for line in po.lines() {
            if let Some(text) = field(line, "msgid ") {
                id = text;
            } else if let Some(text) = field(line, "msgstr ")
                && !id.is_empty()
            {
                out.push((id.clone(), text));
            }
        }
    }
    out
}

/// The German catalogue of the game, without the names of places.
pub fn german_catalogue() -> Catalogue {
    let mut c = Catalogue::default();
    for (source, target) in german_entries() {
        c.add(&source, &target).unwrap();
    }
    c.finish();
    c
}
