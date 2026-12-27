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
    let (mut c, _) = campaign();
    c.set_run_state(RunState::new(RunSetup::default()));
    c.begin_politics();
    c.begin_elections().unwrap();
    let v = c.cfg.voters.as_ref().unwrap();
    assert_eq!(c.state.elections.is_some(), v.country.coupling.elections);

    let (mut c, _) = campaign();
    c.cfg.voters.as_mut().unwrap().country.coupling.elections = true;
    c.set_run_state(RunState::new(RunSetup {
        simple_elections: true,
        ..RunSetup::default()
    }));
    c.begin_politics();
    c.begin_elections().unwrap();
    assert!(c.elections().is_none(), "simple elections keep one draw");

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
