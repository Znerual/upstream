//! Tests of the voter model with the tables of the repository.

use super::*;
use crate::data::test_config;
use crate::economy2::tests::{config, play, projection};
use crate::turn::TurnResult;

fn with_voters() -> Config {
    let mut cfg = config(|_| ());
    cfg.voters = test_config().voters;
    cfg.voters.as_mut().expect("voters.toml").country.enabled = true;
    cfg
}

fn total(parts: &Effects, camp: usize) -> f64 {
    parts.iter().map(|r| r[camp]).sum()
}

#[test]
fn off_by_default() {
    let cfg = test_config();
    assert!(cfg.voters.is_some() && active(&cfg).is_none());
    let r = play(&config(|_| ()), &projection(&cfg, 3), 1).remove(0);
    assert!(r.voters.is_none() && r.state.voters.is_none());
}

/// The shadow changes nothing: neither the country nor its streams of random numbers.
#[test]
fn the_campaign_is_the_same_with_the_voters() {
    let (on, off) = (with_voters(), config(|_| ()));
    let st = projection(&on, 5);
    for (a, b) in play(&on, &st, 24).iter().zip(&play(&off, &st, 24)) {
        assert!(a.voters.is_some());
        let mut state = a.state.clone();
        state.voters = None;
        assert_eq!(state, b.state);
        assert_eq!((&a.economy2, &a.economy), (&b.economy2, &b.economy));
        assert_eq!(a.sim_inputs, b.sim_inputs);
    }
}

#[test]
fn a_saved_state_continues_the_path_and_another_seed_gives_another() {
    let cfg = with_voters();
    let long = play(&cfg, &projection(&cfg, 7), 28);
    for (a, b) in play(&cfg, &long[9].state, 18).iter().zip(&long[10..]) {
        assert_eq!((&a.state, &a.voters), (&b.state, &b.voters));
    }
    let bytes = rmp_serde::to_vec_named(&long[9].state).expect("save");
    let loaded: CountryState = rmp_serde::from_slice(&bytes).expect("load");
    assert_eq!(loaded.voters, long[9].state.voters);
    let other = play(&cfg, &projection(&cfg, 8), 28);
    assert_ne!(long[27].voters, other[27].voters);
}

/// Parts add up to the change of every camp and to zero over the camps; shares add up to one.
#[test]
fn the_parts_of_a_move_are_exact() {
    let cfg = with_voters();
    let runs: Vec<TurnResult> = play(&cfg, &projection(&cfg, 7), 28);
    let mut held = 0;
    for r in runs.iter().filter_map(|r| r.voters.as_ref()) {
        for s in &r.support {
            assert!((s.shares.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            assert!(s.parts.iter().all(|c| c.iter().sum::<f64>().abs() < 1e-12));
        }
        for h in &r.held {
            held += 1;
            assert!((h.result.iter().sum::<f64>() - 1.0).abs() < 1e-9);
            assert!((0.2..1.0).contains(&h.turnout));
            assert_eq!(
                h.seats.iter().sum::<u32>(),
                cfg.voters.as_ref().expect("on").areas[h.area].seats
            );
            for i in 0..N {
                assert!((total(&h.parts, i) - (h.result[i] - h.before[i])).abs() < 1e-9);
            }
        }
    }
    assert!(held >= 9, "{held} elections in seven years");
}

/// With all causes at zero nothing moves.
#[test]
fn without_a_cause_nothing_moves() {
    let last = [0.3, 0.3, 0.2, 0.1, 0.06, 0.0, 0.04];
    let x = [[0.0; N]; model::CAUSES];
    let now = model::apply(&last, &x);
    assert!((0..N).all(|i| (now[i] - last[i]).abs() < 1e-15));
    assert_eq!(model::parts(&last, &x), x);
}

#[test]
fn parts_with_large_effects_and_an_empty_camp() {
    let last = [0.3, 0.3, 0.2, 0.1, 0.06, 0.0, 0.04];
    let mut x = [[0.0; N]; model::CAUSES];
    x[0] = [-0.5, 0.2, 0.0, 1.0, 0.0, 3.0, -2.0];
    x[6] = [0.1, -0.7, 0.9, 0.0, 0.3, 0.0, 0.0];
    let (now, parts) = (model::apply(&last, &x), model::parts(&last, &x));
    for i in 0..N {
        assert!((total(&parts, i) - (now[i] - last[i])).abs() < 1e-12);
    }
    assert_eq!(now[5], 0.0);
}

/// National Council 2019 and 2024: votes of the lists with 4 percent, and all valid votes (Ministry of the Interior).
#[test]
fn seats_of_two_real_elections() {
    let real = [
        (
            4_777_246.0,
            [1_789_417.0, 1_011_868.0, 772_666.0, 664_055.0, 387_124.0],
            [71, 40, 31, 26, 15],
        ),
        (
            4_882_888.0,
            [1_408_512.0, 1_282_734.0, 1_032_233.0, 446_379.0, 402_109.0],
            [57, 51, 41, 18, 16],
        ),
    ];
    for (valid, votes, seats) in real {
        let all: f64 = votes.iter().sum();
        assert_eq!(model::seats(&votes, 183, 0.04 * valid / all), seats);
    }
    // The threshold keeps a list out.
    assert_eq!(model::seats(&[96.1, 3.9], 183, 0.04), [183, 0]);
}

#[test]
fn a_recorded_election_has_its_recorded_result() {
    let cfg = test_config();
    let v = cfg.voters.as_ref().expect("voters.toml");
    let s = v.start(2020 * 4, 1).expect("record");
    let e = v
        .elections
        .iter()
        .rfind(|e| e.area == 0 && e.date.0 == 2019);
    assert_eq!(s.tracks[0].base, e.expect("2019").shares);
    assert_eq!((s.tracks[0].last, s.tracks[0].next), (8078, 8098));
}

#[test]
fn states_and_groups_add_up() {
    let cfg = test_config();
    let v = cfg.voters.as_ref().expect("voters.toml");
    let nation = [0.25, 0.25, 0.25, 0.1, 0.09, 0.02, 0.04];
    let rows = v.by_state(&nation);
    let votes: f64 = v.by_state.iter().map(|r| r.1).sum();
    for (i, share) in nation.iter().enumerate() {
        let sum: f64 = v
            .by_state
            .iter()
            .zip(&rows)
            .map(|(a, b)| a.1 * b.1[i])
            .sum();
        assert!((sum / votes - share).abs() < 1e-6);
    }
    assert_eq!(rows.len(), 9);
    // The capital is one municipality.
    assert_eq!(v.by_group(9, &nation).len(), 1);
    assert_eq!(v.by_group(3, &nation).len(), 3);
}

/// The fan holds the expected order and reads the campaign without changing it.
#[test]
fn the_fan_is_ordered() {
    let cfg = with_voters();
    let v = active(&cfg).expect("on");
    let st = play(&cfg, &projection(&cfg, 7), 2)
        .pop()
        .expect("season")
        .state;
    let s = st.voters.as_ref().expect("on");
    let now = st.start_year * PER + st.season as i32;
    let fan = v.fan(s, 0, now);
    assert_eq!(fan, v.fan(s, 0, now));
    for r in fan {
        assert!(r.p10 <= r.p25 && r.p25 <= r.p50 && r.p50 <= r.p75 && r.p75 <= r.p90);
    }
}
