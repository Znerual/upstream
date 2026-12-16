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
