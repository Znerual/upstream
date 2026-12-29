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

/// Two countries of the second round: a table without inputs, and one election with every cause.
const PANEL: &str = "group,country,date,soc,chr,nat,eco,lib,com,other,\
head_soc,head_chr,head_nat,head_eco,head_lib,head_com,head_other,\
partner_soc,partner_chr,partner_nat,partner_eco,partner_lib,partner_com,partner_other,\
growth,unemployment,inflation,tide_soc,tide_chr,tide_nat,tide_eco,tide_lib,tide_com,immigration,environment,asylum
x,AAA,2000-01-01,40,40,10,10,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,,,,30,30,5,5,10,10,,,
x,AAA,2004-01-01,30,50,10,10,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,,,,30,30,5,5,10,10,,,
x,AAA,2008-01-01,35,45,10,10,0,0,0,0,1,0,0,0,0,0,0,0,0.5,0,0,0,0,1,2,5,30,30,10,5,10,10,,,
x,BBB,2000-01-01,40,40,10,10,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,,,,30,30,5,5,10,10,,,
";

#[test]
fn a_case_of_the_panel_reads_only_earlier_elections() {
    let cases = panel::read(PANEL).expect("table");
    assert_eq!(cases.len(), 1);
    let c = &cases[0];
    assert_eq!((c.last[0], c.result[0]), (0.3, 0.35));
    // The last election counts twice as much as the one before it at a half-life of one election.
    assert!((c.mean[0][0] - (0.3 + 0.5 * 0.4) / 1.5).abs() < 1e-12);
    // Inflation above 2 percent; the change of the first two elections is the past volatility of four camps.
    assert_eq!((c.economy, c.past.1), ([1.0, 2.0, 3.0], 4.0));
}

#[test]
fn the_second_model_moves_each_cause_in_its_direction() {
    let c = &panel::read(PANEL).expect("table")[0];
    let mut form = panel::Form {
        groups: [true; 7],
        half: 0,
        pull_in_points: true,
        tide_in_points: false,
        scaled: false,
    };
    let still = panel::predict(&form, &[0.0; panel::EFFECTS], 0.1, c);
    assert!((0..N).all(|i| (still[i] - c.last[i]).abs() < 1e-12));
    let only = |form: &panel::Form, k: usize, value: f64| {
        let mut a = [0.0; panel::EFFECTS];
        a[k] = value;
        panel::predict(form, &a, 0.1, c)
    };
    assert!(only(&form, 0, 0.2)[0] > c.last[0]);
    assert!(only(&form, 1, -0.1)[1] < c.last[1]);
    assert!(only(&form, 2, -0.1)[2] < c.last[2]);
    assert!(only(&form, 4, -0.1)[1] < c.last[1]);
    assert!(only(&form, 6, 0.5)[2] > c.last[2]);
    form.pull_in_points = false;
    assert!(only(&form, 0, 0.2)[0] > c.last[0]);
}

/// The frozen values of the second round are read, and the range widens after large errors in the country.
#[test]
fn the_frozen_second_model_is_read() {
    let m: panel::Frozen =
        toml::from_str(include_str!("../../../../regions/common/voters_panel.toml"))
            .expect("table");
    assert_eq!(m.effects[7..], [0.0; 3]);
    let c = panel::read(PANEL).expect("table").remove(0);
    let d = panel::deviations(&m.spread, &[c.last, c.last], &[c.clone(), c.clone()]);
    assert!((d[0] - m.spread.deviation).abs() < 1e-12 && d[1] < d[0]);
    let q = panel::range(&c.last, d[0], m.spread.freedom, &[0.1, 0.9], 500, 1);
    assert!(q[0][0] < c.last[0] && c.last[0] < q[0][1]);
    // A camp without votes has no range: the reason why the test of the range failed.
    assert_eq!(q[4], [0.0, 0.0]);
}

/// Without the pull to the level the fifth form is that of the second round; with it a camp moves towards its level.
#[test]
fn the_fifth_form_pulls_a_camp_to_the_level_of_its_family() {
    let m: panel::Frozen =
        toml::from_str(include_str!("../../../../regions/common/voters_panel.toml")).unwrap();
    let last = [0.40, 0.30, 0.10, 0.02, 0.10, 0.06, 0.02];
    let c = panel::Case {
        group: String::new(),
        country: "X".into(),
        year: 2020.0,
        last,
        result: last,
        head: [0.0; N],
        partner: [0.0; N],
        economy: [0.0; 3],
        issues: [0.0; 3],
        tide: [last; 2],
        mean: [last; 4],
        term: 1.0,
        past: (0.0, 0.0),
        stood: [5; N],
        since: 1950.0,
    };
    let mut fifth = fifth::Fifth {
        volatility: m.volatility,
        effects: m.effects,
        back: 0.0,
        level: [0.30, 0.37, 0.11, 0.06, 0.17, 0.09],
    };
    let without = fifth.predict(&m.form, &c);
    let second = panel::predict(&m.form, &m.effects, m.volatility, &c);
    (0..N).for_each(|i| assert!((without[i] - second[i]).abs() < 1e-12));
    fifth.back = 0.1;
    let with = fifth.predict(&m.form, &c);
    assert!(with[0] < without[0] && with[1] > without[1] && with[3] > without[3]);
}

#[test]
fn the_fourth_model_is_read_and_its_additions_act_where_they_should() {
    let m: fourth::Fourth = toml::from_str(include_str!(
        "../../../../regions/common/voters_fourth.toml"
    ))
    .expect("frozen table");
    let c = panel::read(PANEL).expect("table").remove(0);
    let mut a = m.effects;
    let base = panel::predict(&m.form, &a[..panel::EFFECTS], m.volatility, &c);
    let none = fourth::Extra::default();
    assert_eq!(fourth::predict(&m.form, &none, &a, m.volatility, &c), base);
    // A loss of a new camp helps the camps that are old.
    a[panel::EFFECTS + 2] = -0.5;
    let mut young = c.clone();
    young.stood = [9; model::N];
    young.stood[0] = 1;
    let extra = fourth::Extra { new: true, ..none };
    let p = fourth::predict(&m.form, &extra, &a, m.volatility, &young);
    assert!(p[0] < base[0] && p[1] > base[1]);
}

#[test]
fn the_centred_chance_keeps_the_mean_of_a_small_camp() {
    let p = [0.02, 0.98];
    let still = entry::Chances {
        enter: vec![0.0; 2],
        size: vec![0.0; 2],
        exit: vec![0.0; 2],
    };
    let mean = |centred: bool| {
        let r = entry::Rule {
            centred,
            spread: panel::Spread {
                freedom: f64::INFINITY,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut rng = 7;
        let n = 20_000;
        let sum: f64 = (0..n)
            .map(|_| entry::draw(&p, &still, &r, 0.12, &mut rng)[0])
            .sum();
        sum / f64::from(n)
    };
    assert!((mean(true) - 0.02).abs() < 0.001, "{}", mean(true));
    assert!(mean(false) > 0.024, "{}", mean(false));
}
