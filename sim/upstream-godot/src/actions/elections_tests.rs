//! Elections of real parties in the campaign of the game: when they start, what the player reads in both languages, the free play.

use super::tests::campaign;
use super::*;
use upstream_game::modes::{Phase, RunSetup, RunState};
use upstream_game::politics::{PLAYER, Role};
use upstream_game::voters::coupling::{self, OWN};
use upstream_game::voters::founding::Choice;
use upstream_language::german::german_catalogue;

/// A campaign from 2000 on the voter model with the player's party `party`.
fn run(party: Choice) -> (Campaign, Game) {
    let (mut c, g) = campaign();
    c.cfg.voters.as_mut().unwrap().country.coupling.elections = true;
    c.set_run_state(RunState::new(RunSetup {
        end_year: 2007,
        party,
        ..RunSetup::default()
    }));
    c.begin_politics();
    c.begin_elections().unwrap();
    (c, g)
}

fn split() -> Choice {
    Choice::Split {
        origin: "chr".into(),
        name: "Klares Wasser".into(),
    }
}

/// The parts of `text` that stay English.
fn english(c: &Campaign, text: &str) -> Vec<(String, String)> {
    let mut german = german_catalogue();
    let names = c.election_names();
    german.add_names(names.iter().map(String::as_str));
    german.translate(text);
    german.take_misses().into_iter().collect()
}

#[test]
fn elections_of_real_parties_need_the_switch_and_camps() {
    let held = |switch: Option<bool>, setup: RunSetup| {
        let (mut c, _) = campaign();
        if let Some(on) = switch {
            c.cfg.voters.as_mut().unwrap().country.coupling.elections = on;
        }
        c.set_run_state(RunState::new(setup));
        c.begin_politics();
        c.begin_elections().unwrap();
        (c.state.politics.enabled, c.elections().is_some())
    };
    let setup = || RunSetup {
        end_year: 2007,
        ..RunSetup::default()
    };
    let simple = RunSetup {
        simple_elections: true,
        ..setup()
    };
    assert_eq!(held(None, setup()), (true, false), "off in the tables");
    assert_eq!(held(Some(true), setup()), (true, true), "real parties");
    assert_eq!(held(Some(false), setup()), (true, false), "camps, one draw");
    assert_eq!(held(Some(true), simple), (false, false), "simple elections");
    assert_eq!(
        held(Some(true), RunSetup::default()),
        (false, false),
        "free play"
    );

    let (mut c, _) = run(Choice::Government);
    assert!(c.elections().is_some());
    c.set_run_state(RunState::new(RunSetup {
        party: Choice::Party("nobody".into()),
        ..RunSetup::default()
    }));
    assert!(c.begin_elections().is_err());
}

#[test]
fn the_window_shows_the_parties_with_the_players_name() {
    for (party, role) in [
        (Choice::Government, None),
        (split(), Some(Role::Opposition)),
    ] {
        let (c, _) = run(party);
        let p = c.politics_view().unwrap();
        assert!(role.is_none_or(|r| r == p.role));
        assert!([165, 183].contains(&p.seats));
        assert_eq!(p.camps.iter().map(|x| x.seats).sum::<u32>(), p.seats);
        let own = p.camps.iter().find(|x| x.id == PLAYER).unwrap();
        assert!(own.name.ends_with(" (your party)"), "{}", own.name);
        assert!(p.camps.iter().all(|x| !x.name.is_empty()));
        assert_eq!(english(&c, &own.name), []);
    }
}

#[test]
fn every_message_of_an_election_is_german() {
    let (mut c, mut g) = run(split());
    let founded = c.founding_text();
    assert!(founded.contains("Klares Wasser"), "{founded}");
    assert_eq!(english(&c, &founded), []);
    let mut kinds = [false; 3];
    for _ in 0..26 {
        let messages = c.advance(&mut g).unwrap().messages.clone();
        for m in messages.iter().filter(|m| m.kind == "politics") {
            for (i, start) in ["National Council", "State election", "Election of the"]
                .iter()
                .enumerate()
            {
                kinds[i] |= m.text.starts_with(start);
            }
            assert_eq!(english(&c, &m.text), [], "{}", m.text);
        }
    }
    assert_eq!(kinds, [true; 3]);
    assert!(coupling::outlook(&c.cfg, &c.state).is_some());
}

#[test]
fn a_president_is_named_only_as_the_record_goes_on() {
    let (mut c, mut g) = run(Choice::Government);
    while c.elections().unwrap().1.presidents.is_empty() {
        c.advance(&mut g).unwrap();
    }
    let mut h = c.elections().unwrap().1.presidents[0].clone();
    h.name = None;
    for (sitting, camp) in [(true, 0), (false, 0), (false, OWN - 1), (false, OWN)] {
        for second in [None, Some(0.52)] {
            h.entries[0].sitting = sitting;
            h.entries[0].camp = camp;
            h.entries[0].second = second;
            let text = c.president_text(&h);
            assert_eq!(english(&c, &text), [], "{text}");
        }
    }
}

#[test]
fn the_free_play_has_no_elections_of_parties() {
    let (mut c, mut g) = run(split());
    while c.run().state.phase != Phase::Ended {
        c.advance(&mut g).unwrap();
    }
    assert!(c.elections().is_some());
    c.continue_free_play(&mut g).unwrap();
    assert!(c.elections().is_none() && c.politics_view().is_none());
}

/// Out of office the orders for the water are refused and the government builds; every text on it is German.
#[test]
fn the_government_runs_the_water_when_the_player_is_out() {
    let (mut c, mut g) = run(split());
    assert!(!c.in_office());
    let order = Action::BufferStrip {
        unit: 0,
        units: 0.0,
    };
    let refused = c.plan(&g, order.clone()).unwrap_err();
    assert!(refused.contains("does not run the water"), "{refused}");
    assert_eq!(english(&c, &refused), []);
    assert!(c.plan_research(&g, "none").is_err());
    c.plan_maintenance_level(0.3);
    let mut built = 0;
    let mut told = false;
    for _ in 0..8 {
        let out = c.in_office();
        let messages = c.advance(&mut g).unwrap().messages.clone();
        built += c.elections().unwrap().1.office.works.len();
        told |= messages
            .iter()
            .any(|m| m.text.starts_with("The government ("));
        for m in messages
            .iter()
            .filter(|m| ["politics", "law"].contains(&m.kind.as_str()))
        {
            assert_eq!(english(&c, &m.text), [], "{}", m.text);
        }
        assert!(!out && c.state.maintenance_level == 1.0);
        let v = c.office_view().unwrap();
        for text in [
            &v.holder,
            &v.since,
            &v.handover,
            &v.when,
            &v.campaign.refused,
        ] {
            assert_eq!(english(&c, text), [], "{text}");
        }
        for w in &v.works {
            assert_eq!(english(&c, &w.name), []);
            assert!(!w.reason.is_empty(), "{}", w.name);
            assert_eq!(english(&c, &w.reason), []);
        }
    }
    assert!(built > 0 && told);
    // No second plant for a town whose first is under construction.
    let mut plants = std::collections::BTreeMap::new();
    for p in c.projects().iter().filter(|p| p.kind == "treatment_plant") {
        let unit = p.label.split(" at unit ").nth(1).unwrap().to_string();
        *plants.entry(unit).or_insert(0) += 1;
    }
    assert!(plants.values().all(|n| *n == 1), "{plants:?}");
    // A proposal: how each party would vote.
    let m = c.quote_motion("env_flow", 0.3, None).unwrap().unwrap();
    let blocks = c.block_views(m.vote.as_ref().unwrap());
    assert!(!blocks.is_empty() && blocks.iter().all(|b| !b.name.is_empty()));
    // Back in office the player has the orders again; what was planned falls with the answer.
    c.state.politics.role = Role::Coalition;
    assert!(c.in_office());
    // The government may have built the strip meanwhile; the order is not refused for the office.
    if let Err(e) = c.plan(&g, order) {
        assert!(!e.contains("does not run the water"), "{e}");
    }
    c.plan_maintenance_level(0.3);
    assert_eq!(c.maintenance_level(), 0.3);
}

#[test]
fn every_text_on_a_change_of_office_is_german() {
    let (c, _) = run(split());
    let mut events = super::language_tests::samples(&c.cfg);
    for debt_meur in [120.0, -30.0] {
        events.push(Event::Administration {
            player: false,
            holder: "chr".into(),
            camps: vec!["soc".into(), "chr".into()],
            debt_meur,
            building: 7,
        });
    }
    let mut seen = 0;
    for e in &events {
        if let Some(text) = c.office_text(e) {
            assert_eq!(english(&c, &text), [], "{text}");
            seen += 1;
        }
    }
    assert!(seen > 10, "{seen}");
    let ids = c.office_news(&events);
    assert_eq!(ids.len(), 4);
    let page = news::FrontPage {
        year: 1987,
        season: crate::calendar::Season::Spring,
        ids: ids.clone(),
    };
    for id in &ids {
        let s = c.office_story(id, &page).unwrap();
        assert_eq!(Some(&s.headline), c.office_headline(id).as_ref());
        for text in [&s.headline, &s.deck, &s.story, &s.label, &s.source]
            .into_iter()
            .chain(&s.effects)
        {
            assert_eq!(english(&c, text), [], "{text}");
        }
    }
}

/// With one draw for the elections the player keeps the administration, as before.
#[test]
fn one_draw_leaves_the_player_in_office() {
    let (mut c, _) = campaign();
    c.set_run_state(RunState::new(RunSetup::default()));
    c.begin_politics();
    c.state.politics.role = Role::Opposition;
    c.state.opposition_since = Some(0);
    assert!(c.state.elections.is_none() && c.in_office() && c.office_view().is_none());
}
