//! Features of class B (a record without a model) and C (a range that no test has confirmed), and the older rules that rest on fewer than
//! five cases (E) or failed a test (F), for the marks beside their figures
//! (`frontend/scripts/class_mark.gd`). The table is `regions/common/feature_classes.toml`, the rule `docs/design/feature-classes.md`.
//! Nothing here acts on the game.

use std::collections::BTreeSet;

use godot::prelude::*;
use serde::Deserialize;

/// Least number of independent cases for a feature of class C that acts on the game (`docs/design/feature-classes.md`, section 4).
pub const LEAST_CASES: u32 = 5;

/// Class of a feature with a mark. Features of class A passed a test and have none.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Class {
    /// A record without a model behind it.
    B,
    /// A range from comparable cases, not confirmed by a test.
    C,
    /// An estimate from fewer than five cases: only for the rules of `OLDER_RULES`.
    E,
    /// A rule that failed its test and acts all the same: only for the rules of `OLDER_RULES`.
    F,
}

/// The rules that were in the game on 2026-12-28 without the cases of class C or with a failed test, less the three that have left it
/// since (debris flows and deep snow on the lines to class C; the response to hot days, replaced by a tested law). The list is closed: a rule leaves it when it reaches another class, and no new
/// feature may enter (`docs/design/feature-classes.md`, section 15).
pub const OLDER_RULES: [&str; 6] = [
    "flood_closures",
    "firm_links",
    "works_damage",
    "event_effects",
    "flood_damage",
    "economy_path",
];

/// One entry of the table; the fields are explained at its head.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Feature {
    pub id: String,
    pub class: Class,
    pub name: String,
    pub what: String,
    pub source: String,
    pub acts: bool,
    #[serde(default)]
    pub years: String,
    #[serde(default)]
    pub cases: u32,
    #[serde(default)]
    pub cases_are: String,
    pub range: Option<[f64; 2]>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub draw: String,
    /// Kinds E and F: what the estimate rests on, or which test failed. Class C, if there is one: what a test has shown so far.
    #[serde(default)]
    pub because: String,
    pub doc: String,
    pub entry: String,
    pub views: Vec<String>,
    #[serde(default)]
    pub pending: String,
}

impl Feature {
    fn check(&self) -> Result<(), &'static str> {
        let empty = |texts: &[&String]| texts.iter().any(|t| t.trim().is_empty());
        if empty(&[&self.id, &self.name, &self.what, &self.source]) {
            return Err("a text is missing");
        }
        if self.views.is_empty() == self.pending.is_empty() {
            return Err("needs either views or a pending branch");
        }
        let older = matches!(self.class, Class::E | Class::F);
        let says = !self.because.trim().is_empty();
        if older && !says || self.class == Class::B && says {
            return Err("kinds E and F must say what they rest on, and class B does not");
        }
        if older {
            if !OLDER_RULES.contains(&self.id.as_str()) {
                return Err("no new feature may enter as an estimate or with a failed test");
            }
            if !self.acts {
                return Err("kinds E and F are for rules that act");
            }
            if self.range.is_some() || !self.years.is_empty() {
                return Err("kinds E and F have neither a range nor years");
            }
        }
        match self.class {
            Class::E if self.cases >= LEAST_CASES => {
                return Err("five cases or more are class C");
            }
            Class::E | Class::F => {}
            Class::B => {
                if self.years.is_empty() {
                    return Err("class B needs the years of its record");
                }
                if self.cases > 0 || self.range.is_some() {
                    return Err("class B has no range");
                }
            }
            Class::C => {
                if self.acts && self.cases < LEAST_CASES {
                    return Err("class C acts on fewer than five cases");
                }
                if empty(&[&self.cases_are, &self.unit, &self.draw]) {
                    return Err("class C needs its cases, unit and draw");
                }
                if !self.range.is_some_and(|[low, high]| low < high) {
                    return Err("class C needs a range");
                }
            }
        }
        Ok(())
    }
}

/// Reads the table; an entry that breaks a rule of the classes is an error.
pub fn parse(text: &str) -> Result<Vec<Feature>, String> {
    #[derive(Deserialize)]
    struct File {
        feature: Vec<Feature>,
    }
    let list = toml::from_str::<File>(text)
        .map_err(|e| format!("feature_classes.toml: {e}"))?
        .feature;
    let mut ids = BTreeSet::new();
    for f in &list {
        f.check()
            .map_err(|e| format!("feature_classes.toml: {}: {e}", f.id))?;
        if !ids.insert(&f.id) {
            return Err(format!("feature_classes.toml: {} stands twice", f.id));
        }
    }
    Ok(list)
}

/// The table of the repository.
pub fn table() -> Vec<Feature> {
    parse(include_str!("../../../regions/common/feature_classes.toml"))
        .expect("regions/common/feature_classes.toml is valid")
}

/// The features with a mark for the marks of the frontend.
#[derive(GodotClass)]
#[class(base=RefCounted, init)]
struct UpstreamFeatures {
    base: Base<RefCounted>,
}

#[godot_api]
impl UpstreamFeatures {
    /// All entries: `id`, `class` ("B", "C", "E", "F"), `name`, `what`, `source`, `acts`, `years` (class B), for class C `cases`,
    /// `cases_are`, `low`, `high`, `unit` and `draw`, and `because` (kinds E and F, and class C where a test has shown a part).
    #[func]
    fn table(&self) -> Array<VarDictionary> {
        table()
            .iter()
            .map(|f| {
                let mut d = VarDictionary::new();
                for (key, text) in [
                    ("id", &f.id),
                    ("name", &f.name),
                    ("what", &f.what),
                    ("source", &f.source),
                    ("years", &f.years),
                    ("cases_are", &f.cases_are),
                    ("unit", &f.unit),
                    ("draw", &f.draw),
                    ("because", &f.because),
                ] {
                    d.set(key, &GString::from(text));
                }
                d.set("class", &GString::from(&format!("{:?}", f.class)));
                d.set("acts", f.acts);
                d.set("cases", i64::from(f.cases));
                if let Some([low, high]) = f.range {
                    d.set("low", low);
                    d.set("high", high);
                }
                d
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: &str = r#"
[[feature]]
id = "x"
class = "C"
name = "X"
what = "What."
source = "Source"
acts = true
cases = 5
cases_are = "places"
range = [1.0, 2.0]
unit = "days"
draw = "Once."
doc = "d"
entry = "e"
views = ["v.gd"]
"#;

    fn error_of(from: &str, to: &str) -> String {
        assert!(C.contains(from));
        parse(&C.replace(from, to)).unwrap_err()
    }

    #[test]
    fn a_range_acts_only_on_five_cases_or_more() {
        assert_eq!(parse(C).unwrap().len(), 1);
        assert!(error_of("cases = 5", "cases = 4").contains("fewer than five"));
        let shown = C
            .replace("cases = 5", "cases = 3")
            .replace("acts = true", "acts = false");
        assert!(parse(&shown).is_ok(), "shown only");
    }

    #[test]
    fn an_entry_that_breaks_a_rule_is_refused() {
        assert!(error_of("[1.0, 2.0]", "[2.0, 2.0]").contains("range"));
        assert!(error_of(r#"draw = "Once.""#, r#"draw = """#).contains("draw"));
        assert!(error_of(r#"views = ["v.gd"]"#, "views = []").contains("views"));
        assert!(error_of(r#"class = "C""#, r#"class = "B""#).contains("years"));
        assert!(error_of("acts = true", "act = true").contains("act"));
        assert!(parse(&format!("{C}{C}")).unwrap_err().contains("twice"));
    }

    #[test]
    fn estimates_and_failed_tests_are_for_the_older_rules_only() {
        let older = r#"
[[feature]]
id = "flood_closures"
class = "E"
name = "X"
what = "What."
source = "Source"
acts = true
cases = 4
because = "Four reports."
doc = "d"
entry = "e"
views = ["v.gd"]
"#;
        let error = |from: &str, to: &str| parse(&older.replace(from, to)).unwrap_err();
        assert_eq!(parse(older).unwrap().len(), 1);
        assert!(parse(&older.replace(r#""E""#, r#""F""#)).is_ok());
        assert!(error("flood_closures", "new_rule").contains("no new feature"));
        assert!(error("cases = 4", "cases = 5").contains("class C"));
        assert!(error("Four reports.", "").contains("rest on"));
        assert!(error("acts = true", "acts = false").contains("act"));
        assert!(error(r#"class = "E""#, r#"class = "B""#).contains("rest on"));
        let partly = C.replace("doc =", "because = \"A part held.\"\ndoc =");
        assert_eq!(parse(&partly).unwrap()[0].because, "A part held.");
    }

    /// Every feature has its mark in the views it names, and its page and validation entry exist.
    #[test]
    fn every_feature_has_a_mark_in_its_views_and_existing_sources() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut marked = BTreeSet::new();
        for f in table() {
            assert!(root.join(&f.doc).is_file(), "{}: {}", f.id, f.doc);
            let entry = root.join("docs/validation").join(&f.entry);
            assert!(entry.is_file(), "{}: {}", f.id, f.entry);
            for view in &f.views {
                let path = root.join("frontend/scripts").join(view);
                let script = std::fs::read_to_string(&path).unwrap_or_default();
                let mark = format!(", \"{}\")", f.id);
                assert!(
                    (script.lines()).any(|l| l.contains("ClassMark.add(") && l.contains(&mark)),
                    "{}: no mark in {view}",
                    f.id
                );
                marked.insert((view.clone(), f.id.clone()));
            }
        }
        // And no view marks a feature that the table does not name there.
        for file in std::fs::read_dir(root.join("frontend/scripts")).unwrap() {
            let path = file.unwrap().path();
            let view = path.file_name().unwrap().to_string_lossy().into_owned();
            if !view.ends_with(".gd") || view.ends_with("_checks.gd") {
                continue;
            }
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                let Some((_, call)) = line.split_once("ClassMark.add(") else {
                    continue;
                };
                if line.trim_start().starts_with('#') {
                    continue;
                }
                // The id is the last string of the call; the label before the mark may be one too.
                let id = call.rsplit('"').nth(1).unwrap_or_default().to_string();
                assert!(
                    marked.contains(&(view.clone(), id.clone())),
                    "{view} marks \"{id}\", which the table does not name there"
                );
            }
        }
    }
}
