use super::*;

fn german(entries: &[(&str, &str)]) -> Catalogue {
    let mut c = Catalogue::default();
    for (en, de) in entries {
        c.add(en, de).unwrap();
    }
    c.finish();
    c
}

#[test]
fn exact_texts_keep_the_case_of_the_source() {
    let c = german(&[("Law", "Recht"), ("measured", "gemessen"), ("GDP", "BIP")]);
    assert_eq!(c.translate("Law"), "Recht");
    assert_eq!(c.translate("Measured"), "Gemessen");
    assert_eq!(c.translate("MEASURED"), "GEMESSEN");
    assert_eq!(c.translate("GDP"), "BIP");
    assert!(c.take_misses().is_empty());
}

#[test]
fn placeholders_of_rust_scripts_and_tables_are_filled_in_any_order() {
    let c = german(&[
        (
            "Wells +{capacity_m3d:.0} m3/day at unit {unit}",
            "Brunnen in Einheit {2}: +{1} m³/Tag",
        ),
        ("%d of %.1f km2", "{1} von {2} km²"),
        ("The river at {place}", "Der Fluss bei {1}"),
        ("%.0f %% delivered", "{1} % geliefert"),
    ]);
    assert_eq!(
        c.translate("Wells +12,500 m³/day at unit 7"),
        "Brunnen in Einheit 7: +12.500 m³/Tag"
    );
    assert_eq!(c.translate("3 of 1,234.5 km²"), "3 von 1.234,5 km²");
    assert_eq!(
        c.translate("The river at Göstling"),
        "Der Fluss bei Göstling"
    );
    assert_eq!(c.translate("97 % delivered"), "97 % geliefert");
}

#[test]
fn a_sentence_of_a_longer_entry_is_found_alone() {
    let c = german(&[(
        "The dam of unit {} is full. It holds {:.1} m3. Nothing more fits.",
        "Die Talsperre von Teilgebiet {1} ist voll. Sie fasst {2} m³. Mehr passt nicht hinein.",
    )]);
    assert_eq!(
        c.translate("The dam of unit 3 is full."),
        "Die Talsperre von Teilgebiet 3 ist voll."
    );
    assert_eq!(c.translate("It holds 1.5 m3"), "Sie fasst 1,5 m³");
    assert_eq!(
        c.translate("Nothing more fits."),
        "Mehr passt nicht hinein."
    );
}

#[test]
fn figure_and_bracket_of_an_entry_are_found_alone() {
    let c = german(&[
        (
            "{} people in {} (census)",
            "{1} Menschen im Jahr {2} (Volkszählung)",
        ),
        ("(census)", "(Zählung)"),
    ]);
    assert_eq!(
        c.translate("1,183 people in 1951"),
        "1.183 Menschen im Jahr 1951"
    );
    assert_eq!(c.translate("(census)"), "(Zählung)");
}

#[test]
fn a_list_is_not_taken_for_a_name() {
    let c = german(&[
        ("Speaks for it: %s.", "Dafür spricht: {1}."),
        ("good relations", "gute Beziehungen"),
        ("{name} trusts you", "Vertrauen von {1}"),
        (
            "what the treaty gives {name}",
            "was das Abkommen {1} bringt",
        ),
        ("Germany", "Deutschland"),
    ]);
    assert_eq!(
        c.translate("Speaks for it: what the treaty gives Germany, good relations."),
        "Dafür spricht: was das Abkommen Deutschland bringt, gute Beziehungen."
    );
    assert_eq!(
        c.translate("Speaks for it: good relations, Germany trusts you."),
        "Dafür spricht: gute Beziehungen, Vertrauen von Deutschland."
    );
}

#[test]
fn a_bracket_without_words_is_no_entry() {
    let c = german(&[
        ("%s%s (%s to %s) %s", "{1}{2} ({3} bis {4}) {5}"),
        ("to", "Ziel"),
    ]);
    assert_eq!(c.translate("Laptop"), "Laptop");
}

#[test]
fn the_figures_of_the_top_bar() {
    let c = german(&[
        (
            "%s  |  Political capital %.0f  |  Stations %d",
            "{1}  |  Politisches Kapital {2}  |  Messstellen {3}",
        ),
        ("{n} political capital", "{1#} politisches Kapital"),
        ("Political capital %.0f", "Politisches Kapital {1}"),
        ("Stations %d", "Messstellen {1}"),
        ("Reserve %s", "Rücklage {1}"),
        ("In coalition", "In einer Koalition"),
    ]);
    assert_eq!(
        c.translate("Reserve 7.04  |  Political capital 38  |  Stations 0  |  In coalition"),
        "Rücklage 7,04  |  Politisches Kapital 38  |  Messstellen 0  |  In einer Koalition"
    );
    assert_eq!(
        c.translate("14 political capital"),
        "14 politisches Kapital"
    );
}

#[test]
fn a_sign_before_a_number_does_not_cut_it() {
    let c = german(&[
        ("%s%s this season", "{1}{2} in dieser Jahreszeit"),
        ("%s M EUR", "{1} Mio. EUR"),
    ]);
    assert_eq!(
        c.translate("+1.53 M EUR this season"),
        "+1,53 Mio. EUR in dieser Jahreszeit"
    );
}

#[test]
fn a_message_without_its_full_stop() {
    let c = german(&[
        (
            "Wells in unit {u} are full (maximum {:.0}).",
            "Die Brunnen von Teilgebiet {1} sind voll (höchstens {2}).",
        ),
        ("%s; and %d more.", "{1}; und {2} weitere."),
    ]);
    assert_eq!(
        c.translate("Wells in unit 3 are full (maximum 5); and 2 more."),
        "Die Brunnen von Teilgebiet 3 sind voll (höchstens 5); und 2 weitere."
    );
}

#[test]
fn dates_are_written_the_german_way() {
    assert_eq!(german_numbers("(1950-03-01, 2.5 mm)"), "(1.3.1950, 2,5 mm)");
    assert_eq!(german_numbers("2026-12-16-04"), "2026-12-16-04");
}

#[test]
fn a_context_has_its_own_entry() {
    let c = german(&[("High", "Hoch"), ("ecology:High", "Sehr gut")]);
    assert_eq!(c.translate("High"), "Hoch");
    assert_eq!(c.in_context("ecology", "High").as_deref(), Some("Sehr gut"));
    assert_eq!(c.in_context("ecology", "Low"), None);
}

#[test]
fn inserts_are_translated_in_turn() {
    let c = german(&[
        ("Law in force: {}.", "Gesetz in Kraft: {1}."),
        ("Residual flow", "Restwasser"),
        ("Research finished: {name}.", "Forschung beendet: {1}."),
        (" You can now build: {}.", " Neu im Bau: {1}."),
        ("Rain gauge", "Niederschlagsmesser"),
        ("Stream gauge", "Pegel"),
    ]);
    assert_eq!(
        c.translate("Law in force: Residual flow."),
        "Gesetz in Kraft: Restwasser."
    );
    assert_eq!(
        c.translate("Research finished: Rain gauge. You can now build: Stream gauge, Rain gauge."),
        "Forschung beendet: Niederschlagsmesser. Neu im Bau: Pegel, Niederschlagsmesser."
    );
    assert!(c.take_misses().is_empty());
}

#[test]
fn the_reading_with_the_fewest_untranslated_letters_wins() {
    let mut c = german(&[
        ("{} at {}", "{1} bei {2}"),
        (
            "Fish passes at {n:.0} barriers",
            "Fischaufstiege an {1} Querbauwerken",
        ),
        ("Wells", "Brunnen"),
    ]);
    c.add_names(["St. Georgen at Reith"]);
    assert_eq!(
        c.translate("Fish passes at 3 barriers"),
        "Fischaufstiege an 3 Querbauwerken"
    );
    assert_eq!(
        c.translate("Wells at St. Georgen at Reith"),
        "Brunnen bei St. Georgen at Reith"
    );
    assert!(c.take_misses().is_empty());
}

#[test]
fn number_placeholders_take_numbers_only() {
    let c = german(&[("{:.0} in {}", "{1} im {2}"), ("summer", "Sommer")]);
    assert_eq!(c.translate("12 in summer"), "12 im Sommer");
    assert_eq!(c.translate("Anna in summer"), "Anna in summer");
    assert_eq!(c.take_misses().len(), 1);
}

#[test]
fn plurals_and_choices() {
    let c = german(&[
        (
            "{} broke the treaty in {} season{}.",
            "{1} brach den Vertrag in {2} {2|Saison|Saisonen}.",
        ),
        (
            "Election {} today",
            "Wahl heute {1|won=gewonnen|lost=verloren}",
        ),
    ]);
    assert_eq!(
        c.translate("Ungarn broke the treaty in 1 season."),
        "Ungarn brach den Vertrag in 1 Saison."
    );
    assert_eq!(
        c.translate("Ungarn broke the treaty in 12 seasons."),
        "Ungarn brach den Vertrag in 12 Saisonen."
    );
    assert_eq!(c.translate("Election lost today"), "Wahl heute verloren");
}

#[test]
fn numbers_take_the_german_form() {
    for (en, de) in [
        ("1,234.5", "1.234,5"),
        ("-0.3 %", "-0,3 %"),
        ("1,234,567", "1.234.567"),
        ("0.5-1.5 m", "0,5-1,5 m"),
        ("SSP1-2.6", "SSP1-2.6"),
        ("2003", "2003"),
        ("12.", "12."),
        ("v4.7.2", "v4.7.2"),
        ("(2.5", "(2,5"),
    ] {
        assert_eq!(german_numbers(en), de);
    }
}

#[test]
fn texts_in_capitals_and_lists() {
    let c = german(&[
        ("Map view", "Kartenansicht"),
        ("detail %d of %d", "Stufe {1} von {2}"),
        ("near %s", "nahe {1}"),
        ("Towns", "Orte"),
    ]);
    assert_eq!(
        c.translate("MAP VIEW · DETAIL 2 OF 4"),
        "KARTENANSICHT · STUFE 2 VON 4"
    );
    assert_eq!(
        c.translate("Towns (near Lunz), 12.5 km"),
        "Orte (nahe Lunz), 12,5 km"
    );
}

#[test]
fn untranslated_text_is_reported_once() {
    let c = german(&[("Law", "Recht")]);
    assert_eq!(c.translate("Law: something new"), "Recht: something new");
    assert_eq!(c.take_misses().len(), 1);
    assert!(c.take_misses().is_empty());
}

#[test]
fn faults_of_an_entry_are_named() {
    let mut c = Catalogue::default();
    assert!(c.add("{} wells", "{2} Brunnen").is_err());
    assert!(c.add("{} wells", "{x} Brunnen").is_err());
    assert!(c.add("{} wells", "{1 Brunnen").is_err());
    assert!(c.add("{} wells", "{1} Brunnen").is_ok());
}

/// The entries of the German catalogues as they stand in the files.
pub(crate) fn german_entries() -> Vec<(String, String)> {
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
pub(crate) fn german_catalogue() -> Catalogue {
    let mut c = Catalogue::default();
    for (source, target) in german_entries() {
        c.add(&source, &target).unwrap();
    }
    c.finish();
    c
}

/// A headline or an item of a list has lost its full stop; an insert with a number of its own is still read
/// ("about a 61-year flood" in "Flood at unit 713: ... overtopped the protection").
#[test]
fn an_insert_with_a_number_in_a_message_without_its_full_stop() {
    let c = german_catalogue();
    assert_eq!(
        c.translate(
            "Flood at unit 713: about a 61-year flood overtopped the protection. Damage 5 million EUR across the region; the water fund pays 1 million EUR for repairs; and 12 more in All messages below."
        ),
        "Hochwasser in Teilgebiet 713: etwa ein 61-jährliches Hochwasser überströmte den Schutz. Schaden in der Region 5 Mio. EUR; der Wasserfonds zahlt 1 Mio. EUR für Reparaturen; und 12 weitere unten in „Alle Meldungen“."
    );
    assert!(c.take_misses().is_empty());
}

/// Every sentence of the catalogues with inserts, a number or a text with a number of its own in each, is read in full in
/// the forms of the season report: as it is, without its full stop, and as the first of many messages.
#[test]
fn every_sentence_is_read_in_the_forms_of_the_report() {
    let mut c = german_catalogue();
    let mut faults = Vec::new();
    for (source, target) in german_entries() {
        let (fixed, kinds) = parse_source(&plain(&source));
        // A sentence with words of its own; a few letters fit too many other entries.
        if kinds.is_empty()
            || !source.ends_with('.')
            || source.contains('\n')
            || letters(&fixed.concat()) < 12
        {
            continue;
        }
        let mut text = fixed[0].clone();
        for (i, kind) in kinds.iter().enumerate() {
            let mark = format!("{{{}", i + 1);
            let option = target
                .split_once(&format!("{mark}|"))
                .and_then(|(_, rest)| rest.split_once('}'))
                .and_then(|(options, _)| options.split_once('='))
                .map(|(key, _)| key);
            // The ending of a plural ("season{}") does not stand in the German sentence.
            let ending = !target.contains(&mark);
            text += match (option, kind) {
                (Some(key), _) => key,
                _ if ending => "",
                (None, Kind::Text)
                    if !target.contains(&format!("{mark}#"))
                        && !target.contains(&format!("{mark}|")) =>
                {
                    "about a 61-year flood"
                }
                _ => "12",
            };
            text += &fixed[i + 1];
        }
        let bare = text.trim_end_matches('.');
        for shown in [
            text.clone(),
            bare.to_string(),
            format!("{bare}; and 12 more in All messages below."),
        ] {
            // Without the parts that an earlier text left behind: in the game it may be the first.
            c.add_names([]);
            c.translate(&shown);
            faults.extend(
                c.take_misses()
                    .into_iter()
                    .map(|(part, out)| format!("{part}  =>  {out}")),
            );
        }
    }
    assert!(
        faults.is_empty(),
        "{} texts stay English:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

/// The texts of the file UPSTREAM_TEXTS through the German catalogue, with the time they take:
/// `UPSTREAM_TEXTS=texts.txt cargo test --release -p upstream-godot --lib reads_a_file -- --ignored --nocapture`.
#[test]
#[ignore]
fn reads_a_file() {
    let c = german_catalogue();
    let texts = std::fs::read_to_string(std::env::var("UPSTREAM_TEXTS").unwrap()).unwrap();
    for text in texts.lines() {
        let start = std::time::Instant::now();
        let out = c.translate(&text.replace("\\n", "\n"));
        let time = start.elapsed().as_secs_f64() * 1e3;
        println!("{time:6.2} ms  {text}  =>  {out}");
        for (part, out) in c.take_misses() {
            println!("MISS {part}  =>  {out}");
        }
    }
}
