use super::*;
use crate::data::test_config;
use crate::state::CountryState;
use crate::turn::{Decisions, resolve_turn};

const SCENARIO: &str = r#"
[[scenario]]
id = "dry"
title = "Dry"
start_year = 2001
end_year = 2002
briefing = "Dry."
task = "Supply."
status = "estimated"
[[scenario.objective]]
id = "summer"
text = "Deliver {target} in every summer"
quantity = "delivered_share"
statistic = "min"
seasons = ["JJA"]
at_least = true
[[scenario.package]]
id = "map"
target = { summer = 0.9 }
measured = "test"
[[scenario.source]]
text = "t"
url = "https://example.org"
"#;

fn tables() -> ModeTables {
    ModeTables::from_strs(include_str!("../../../regions/common/modes.toml"), SCENARIO).unwrap()
}

fn summary(delivered: f64) -> SeasonSummary {
    let mut s = SeasonSummary::calm(7.0e6);
    s.served_share = 0.9;
    s.ecology_index = 0.6;
    s.health.safe_share = 0.95;
    s.requested_m3 = [100.0; 5];
    s.delivered_m3 = [100.0 * delivered; 5];
    s
}

const CODES: [&str; 4] = ["MAM", "JJA", "SON", "DJF"];

/// Plays seasons from spring of `start` with the delivered share per season index until the run
/// stops, at most `max` seasons.
fn play(
    run: &mut RunState,
    start: i32,
    max: usize,
    delivered: &dyn Fn(usize) -> f64,
) -> (CountryState, Vec<Event>) {
    let (cfg, t) = (test_config(), tables());
    let mut st = CountryState::new(&cfg, 3);
    // Elections are drawn: out of the way of the rules under test.
    st.next_election_season = 10_000;
    let year = |i: usize| start + (i as i32 + 1) / 4;
    let mut events = Vec::new();
    for i in 0..max {
        let s = summary(delivered(i));
        let d = Decisions {
            no_loss: run.no_loss(),
            ..Decisions::default()
        };
        let mut turn = resolve_turn(&cfg, &st, &s, &d);
        run.record(
            &t,
            "map",
            &mut turn,
            &SeasonFacts {
                year: year(i),
                season: CODES[i % 4],
                next_year: year(i + 1),
                summary: &s,
                in_opposition: false,
                glacier_km2: 0.0,
                cause_label: &|c| format!("{c:?}"),
            },
        );
        st = turn.state;
        events = turn.events;
        if st.status != GameStatus::Running {
            break;
        }
    }
    (st, events)
}

fn campaign(end_year: i32) -> RunState {
    RunState::new(RunSetup {
        end_year,
        ..RunSetup::default()
    })
}

#[test]
fn the_shipped_tables_are_valid() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let t = ModeTables::load(&root.join("common"), &root.join("austria")).unwrap();
    assert!(t.rules.campaign.iter().any(|c| c.end_year == 2100));
    let cfg = test_config();
    for sc in &t.scenarios {
        for law in &sc.start.law {
            assert!(cfg.policy(&law.id).is_some(), "{}: {}", sc.id, law.id);
        }
    }
}

#[test]
fn bad_tables_are_rejected() {
    let modes = include_str!("../../../regions/common/modes.toml");
    let no_target = SCENARIO.replace("target = { summer = 0.9 }", "target = {}");
    let e = ModeTables::from_strs(modes, &no_target).unwrap_err();
    assert!(e.contains("lacks summer"), "{e}");
    let no_source = SCENARIO.replace("https://example.org", "");
    assert!(ModeTables::from_strs(modes, &no_source).is_err());
    let weights = modes.replacen("weight_debt = ", "weight_debt = 1", 1);
    let e = ModeTables::from_strs(&weights, "").unwrap_err();
    assert!(e.contains("add up"), "{e}");
}

#[test]
fn a_campaign_is_completed_after_the_autumn_of_its_last_year() {
    let mut run = campaign(1951);
    let (st, events) = play(&mut run, 1950, 100, &|_| 1.0);
    assert_eq!(st.status, GameStatus::Completed);
    // Spring 1950 to autumn 1951.
    assert_eq!(run.samples.len(), 7);
    assert!(events.contains(&Event::RunCompleted { year: 1951 }));
    let end = run.end.as_ref().unwrap();
    assert_eq!((end.year, end.season.as_str()), (1951, "SON"));
    assert!(end.lost.is_empty() && !end.grade.is_empty() && !end.won);
    assert_eq!(run.phase, Phase::Ended);
    // A further turn changes nothing.
    let r = resolve_turn(&test_config(), &st, &summary(1.0), &Decisions::default());
    assert_eq!(r.state, st);
    assert!(r.events.is_empty());
}

#[test]
fn a_loss_in_the_last_season_stays_a_loss_and_has_no_grade() {
    let (cfg, t) = (test_config(), tables());
    let mut run = campaign(1950);
    let mut st = CountryState::new(&cfg, 1);
    let mut s = summary(1.0);
    s.capital.requested_m3 = 100.0;
    s.capital.water_shortage_m3 = 90.0;
    s.capital.reserve_m3 = 0.0;
    st.season = 2;
    let mut turn = resolve_turn(&cfg, &st, &s, &Decisions::default());
    run.record(
        &t,
        "map",
        &mut turn,
        &SeasonFacts {
            year: 1950,
            season: "SON",
            next_year: 1951,
            summary: &s,
            in_opposition: false,
            glacier_km2: 0.0,
            cause_label: &|_| String::new(),
        },
    );
    assert_eq!(turn.state.status, GameStatus::Lost(LoseReason::DayZero));
    let end = run.end.as_ref().unwrap();
    assert_eq!(end.lost, "day_zero");
    assert!(end.grade.is_empty() && !end.won);
    assert!(run.continue_free_play().is_err());
}

#[test]
fn a_scenario_is_won_only_when_its_objectives_are_met() {
    let setup = RunSetup {
        mode: Mode::Scenario,
        scenario: "dry".into(),
        start_year: Some(2001),
        end_year: 2002,
        ..RunSetup::default()
    };
    let mut good = RunState::new(setup.clone());
    // Shortages outside the summer do not count.
    play(&mut good, 2001, 100, &|i| {
        if i % 4 == 1 { 0.95 } else { 0.5 }
    });
    let end = good.end.unwrap();
    assert!(end.won, "{:?}", end.objectives);
    assert!(end.grade.is_empty());
    assert!(end.objectives[0].text.contains("90.0 %"));
    let mut bad = RunState::new(setup);
    play(&mut bad, 2001, 100, &|i| if i == 5 { 0.8 } else { 1.0 });
    let end = bad.end.unwrap();
    assert!(!end.won);
    assert_eq!(end.objectives[0].value, Some(0.8));
}

#[test]
fn the_sandbox_cannot_be_lost_and_has_no_end_or_score() {
    let cfg = test_config();
    let mut st = CountryState::new(&cfg, 1);
    let mut s = summary(0.1);
    s.capital.requested_m3 = 100.0;
    s.capital.water_shortage_m3 = 100.0;
    s.capital.reserve_m3 = 0.0;
    s.health.deaths = 1.0e6;
    let d = Decisions {
        no_loss: true,
        ..Decisions::default()
    };
    let lost = resolve_turn(&cfg, &st, &s, &Decisions::default());
    assert_eq!(lost.state.status, GameStatus::Lost(LoseReason::DayZero));
    for _ in 0..40 {
        st = resolve_turn(&cfg, &st, &s, &d).state;
        assert_eq!(st.status, GameStatus::Running);
    }
    let mut run = RunState::new(RunSetup {
        mode: Mode::Sandbox,
        end_year: 1950,
        ..RunSetup::default()
    });
    assert!(run.no_loss() && !run.scored());
    let (st, _) = play(&mut run, 1950, 12, &|_| 1.0);
    assert_eq!(st.status, GameStatus::Running);
    assert!(run.end.is_none());
}

#[test]
fn free_play_goes_on_without_loss_and_record() {
    let mut run = campaign(1950);
    assert!(run.continue_free_play().is_err());
    play(&mut run, 1950, 100, &|_| 1.0);
    let (n, end) = (run.samples.len(), run.end.clone());
    run.continue_free_play().unwrap();
    assert!(run.no_loss());
    play(&mut run, 1951, 8, &|_| 0.0);
    assert_eq!(run.samples.len(), n);
    assert_eq!(run.end, end);
}

#[test]
fn the_score_rises_with_every_component() {
    let r = tables().rules.scoring;
    let base = ScoreSample {
        safe_share: 0.95,
        ecology: 0.6,
        debt_meur: 500.0,
        gdp_meur_year: 100_000.0,
        standing: 50.0,
        ..ScoreSample::default()
    };
    let p = |f: &dyn Fn(&mut ScoreSample)| {
        let mut s = base.clone();
        f(&mut s);
        score(&r, &[s]).points
    };
    let b = p(&|_| {});
    assert!(b > 0.0 && b < 100.0);
    assert!(p(&|s| s.safe_share = 0.99) > b);
    assert!(p(&|s| s.ecology = 0.7) > b);
    assert!(p(&|s| s.debt_meur = 0.0) > b);
    assert!(p(&|s| s.standing = 80.0) > b);
    assert_eq!(score(&r, &[]).points, 0.0);
}

#[test]
fn hidden_violations_are_counted_for_the_debrief() {
    let (cfg, t) = (test_config(), tables());
    let mut run = campaign(2000);
    let s = summary(1.0);
    for year in [1950, 1951] {
        let st = CountryState::new(&cfg, 1);
        let mut turn = resolve_turn(&cfg, &st, &s, &Decisions::default());
        turn.hidden_violations = vec![("n".into(), "t".into())];
        run.record(
            &t,
            "map",
            &mut turn,
            &SeasonFacts {
                year,
                season: "MAM",
                next_year: year,
                summary: &s,
                in_opposition: false,
                glacier_km2: 0.0,
                cause_label: &|_| String::new(),
            },
        );
    }
    assert_eq!(run.violations.len(), 1);
    let v = &run.violations[0];
    assert_eq!((v.first_year, v.last_year, v.seasons), (1950, 1951, 2));
}
