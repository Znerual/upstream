//! The national ticket in the small country of [`super::tests`], and its rules against the sales they were fitted to.

use super::tests::{RULES, close, country_with, input, some_rules};
use super::tickets::{Holders, Step, TicketRules, Tickets, default_law, mixed};
use super::*;
use crate::data::{PolicyDef, test_config};
use crate::state::PolicyState;

const TABLE: &str = include_str!("../../../../../regions/austria/passengers/tickets.csv");
const HISTORY: &str = include_str!("../../../../../regions/austria/passengers/history.csv");

fn rules() -> TicketRules {
    TicketRules {
        enabled: true,
        ..some_rules().tickets
    }
}

fn austria() -> Tickets {
    let history = Csv::parse("history", HISTORY).unwrap();
    let t = Tickets::parse(&rules(), || Ok(TABLE.into()), &history);
    t.unwrap().unwrap()
}

/// The recorded ticket at one price from winter 2022 on.
fn tickets(record: Vec<Step>) -> Tickets {
    Tickets {
        rules: rules(),
        record,
        fares: vec![(2010.0, 1.0), (2024.0, 1.0)],
    }
}

fn small() -> Passengers {
    country_with(some_rules(), Some(tickets(vec![(2022, 0, 900.0)])))
}

/// Reports of these seasons from 2025 on (before the middle of 2024 the prices of the table still move) with a price by season.
fn play(p: &Passengers, seasons: i32, price: &dyn Fn(i32) -> Option<f64>) -> Vec<Report> {
    let mut s = State::default();
    let one = |n: i32| {
        let mut x = input(2025 + n / 4, n as u32 % 4);
        x.ticket = price(n);
        p.season(&mut s, &x)
    };
    (0..seasons).map(one).collect()
}

#[test]
fn the_holders_follow_the_sales_they_were_fitted_to() {
    let t = austria();
    let mut h = Holders::default();
    // Thousand paying holders by season from winter 2022 on, at the people of the base year.
    let seasons: Vec<[f64; 2]> = (0..18)
        .map(|n: i32| {
            h.season(&t.rules, t.recorded(2022 + n / 4, n as u32 % 4), n);
            std::array::from_fn(|k| h.share(k) * t.rules.adults.value[k] * 9177.982)
        })
        .collect();
    let mean = |from: usize| {
        let sum = |k: usize| seasons[from..from + 4].iter().map(|x| x[k]).sum::<f64>();
        [sum(0) / 4.0, sum(1) / 4.0]
    };
    // Means of 2022 and 2023, ends of 2023 and 2024, and summer of 2025 (docs/research/klimaticket.md, sections 12 and 14.7).
    let record = [
        (mean(0), [96.265, 74.142]),
        (mean(4), [133.929, 98.476]),
        (seasons[7], [142.945, 109.12]),
        (seasons[11], [169.78, 125.14]),
        (seasons[14], [174.913, 131.275]),
    ];
    for (x, y) in record {
        assert!(
            x.iter().zip(y).all(|(a, b)| (a / b - 1.0).abs() < 0.06),
            "{x:?} {y:?}"
        );
    }
}

#[test]
fn a_ticket_builds_up_and_is_gone_a_year_after_its_repeal() {
    let r = rules();
    let mut h = Holders::default();
    let mut share = |price: Option<f64>, n: i32| {
        h.season(&r, price, n);
        h.share(0)
    };
    assert_eq!(share(None, 6), 0.0);
    let up: Vec<f64> = (7..40).map(|n| share(Some(910.8), n)).collect();
    // The part that moves over in the first season, then a part of the gap in every season.
    let (long, first, join) = (r.holders.value[0], r.first.get(), r.join.get());
    assert!(up.is_sorted() && close(up[0], first * long));
    assert!(
        up.iter()
            .zip(1..)
            .all(|(x, n)| close(long - x, long * (1.0 - first) * (1.0 - join).powi(n - 1)))
    );
    // A price 10 % higher: in every season a quarter of the holders decides again, so a quarter of those too many leaves.
    let dear: Vec<f64> = (40..50).map(|n| share(Some(1001.9), n)).collect();
    let end = r.wanted(0, 1001.9);
    assert!((end / long - 0.946).abs() < 0.003);
    for (x, n) in dear.iter().zip(1..) {
        let left = (up[32] - end) * 0.75f64.powi(n);
        assert!(
            (x - end - left).abs() < 0.05 * (up[32] - end),
            "{n}: {x} {end}"
        );
    }
    let gone: Vec<f64> = (50..54).map(|n| share(None, n)).collect();
    assert!(gone[2] > 0.0 && gone.is_sorted_by(|a, b| a > b));
    assert_eq!(gone[3], 0.0);
    // Free, very dear and nothing: always a share.
    for price in [0.0, 0.5, 2500.0, 1e9] {
        let mut h = Holders::default();
        (0..9).for_each(|n| h.season(&r, Some(price), n));
        assert!((0.0..=1.0).contains(&h.share(0)) && h.share(1).is_finite());
    }
}

#[test]
fn a_ride_without_a_fare_weighs_as_two_groups_of_travellers() {
    let e = 1.6;
    assert_eq!(mixed(60.0, 20.0, 0.0, e), 80.0);
    assert!(close(mixed(60.0, 20.0, 1.0, e), 60.0));
    let weight = 0.7 * 80f64.powf(-e) + 0.3 * 60f64.powf(-e);
    assert!(close(mixed(60.0, 20.0, 0.3, e).powf(-e), weight));
}

#[test]
fn the_base_year_holds_the_recorded_ticket_and_a_repeal_takes_travellers_out() {
    let p = small();
    let kept = play(&p, 48, &|_| Some(900.0));
    let base: f64 = p.matrix.cells.iter().map(|c| c.trips[TRAIN]).sum::<f64>() * 91.0 / 1e6;
    // Holders who stand still since 2022 give back the base year; with the slow build-up they still grow a little.
    let mut at_once = tickets(vec![(2022, 0, 900.0)]);
    (at_once.rules.first.value, at_once.rules.join.value) = (1.0, 1.0);
    let still = play(&country_with(some_rules(), Some(at_once)), 4, &|_| {
        Some(900.0)
    });
    assert!(
        still
            .iter()
            .all(|r| (r.trips[TRAIN] / base - 1.0).abs() < 1e-3)
    );
    assert!(kept[..4].iter().map(|r| r.trips[TRAIN]).is_sorted());
    assert!((0.0..5e-3).contains(&(kept[0].trips[TRAIN] / base - 1.0)));
    let repealed = play(&p, 48, &|n| (n < 4).then_some(900.0));
    let never = play(&p, 48, &|_| None);
    assert_eq!(kept[3], repealed[3]);
    let rail = |r: &[Report], n: usize| r[n].km[TRAIN];
    // Against a country without the ticket: a railway opens in 2026 and moves all runs.
    let gained = |r: &[Report], n: usize| rail(r, n) / rail(&never, n) - 1.0;
    assert!(gained(&repealed, 5) < gained(&kept, 5));
    assert!(gained(&repealed, 20) > 0.0 && gained(&repealed, 20) < gained(&repealed, 5));
    assert!((rail(&repealed, 47) / rail(&never, 47) - 1.0).abs() < 1e-3);
    assert!(kept[47].km[CAR] < never[47].km[CAR]);
    // The report: holders, money, and a range from zero.
    let t = kept[47].tickets.as_ref().unwrap();
    assert!(t.holders[0] > t.holders[1] && t.revenue > 0.0 && t.compensation > t.lost_fares);
    assert!(t.rail_gained[0] == 0.0 && t.rail_gained[1] > 0.0 && t.car_avoided[1] > 0.0);
    assert!(!t.beyond_evidence && never[0].tickets.is_none() && repealed[47].tickets.is_none());
    // After a repeal the money ends with the last tickets, though the travel falls more slowly.
    let paid = |n: usize| repealed[n].tickets.as_ref().map(|t| t.compensation);
    assert!(paid(6) < paid(5) && paid(6) > Some(0.0) && paid(7).is_none());
    let cheap = play(&p, 8, &|_| Some(200.0));
    let t = cheap[7].tickets.as_ref().unwrap();
    assert!(t.beyond_evidence && cheap[7].km[TRAIN] > kept[7].km[TRAIN]);
}

#[test]
fn the_ticket_is_a_cause_of_its_own_and_survives_a_save() {
    let p = small();
    let mut s = State::default();
    let run = |s: &mut State, n: i32| {
        let mut x = input(2025 + n / 4, n as u32 % 4);
        x.ticket = (n < 5).then_some(900.0);
        p.season(s, &x)
    };
    (0..8).for_each(|n| {
        run(&mut s, n);
    });
    let c = p.change(&s, 2026, 3).unwrap();
    assert!(c.tickets[TRAIN] < 0.0 && c.tickets[CAR] > 0.0 && close(c.prices[TRAIN], 0.0));
    let mut b: State = rmp_serde::from_slice(&rmp_serde::to_vec_named(&s).unwrap()).unwrap();
    assert_eq!(s, b);
    (8..14).for_each(|n| assert_eq!(run(&mut s, n), run(&mut b, n)));
    assert_eq!(s, b);
}

#[test]
fn without_the_switch_the_price_does_nothing_and_the_save_has_no_field() {
    let p = country_with(some_rules(), None);
    let run = |price: Option<f64>| {
        let mut s = State::default();
        let mut x = input(2025, 0);
        x.ticket = price;
        (p.season(&mut s, &x), rmp_serde::to_vec_named(&s).unwrap())
    };
    let (a, b) = (run(None), run(Some(0.0)));
    assert_eq!(a, b);
    let has = |name: &[u8]| a.1.windows(name.len()).any(|w| w == name);
    assert!(!has(b"tickets") && !has(b"free") && has(b"fuel"));
    let off = Tickets::parse(
        &some_rules().tickets,
        || Err("read".into()),
        &Csv::parse("h", HISTORY).unwrap(),
    );
    assert_eq!(off, Ok(None));
}

fn law() -> (PolicyDef, PolicyState) {
    let text = include_str!("../../../../../regions/common/passengers.toml");
    let on = text.replacen("[tickets]\nenabled = false", "[tickets]\nenabled = true", 1);
    assert!(test_config().policy("national_ticket").is_none());
    let common = include_str!("../../../../../regions/common/economy2.toml");
    let common = common.replacen(
        "passengers = { value = false",
        "passengers = { value = true",
        1,
    );
    let region = include_str!("../../../../../regions/austria/economy2.toml");
    let links = include_str!("../../../../../regions/common/transport.toml");
    let cfg = test_config().with_economy2(&common, region).unwrap();
    let cfg = cfg
        .with_transport(links)
        .unwrap()
        .with_passengers(&on)
        .unwrap();
    let def = cfg.policy("national_ticket").unwrap().clone();
    let state = PolicyState::new(&def);
    (def, state)
}

#[test]
fn the_record_is_the_default_of_the_law_and_the_player_can_leave_it() {
    let t = tickets(vec![(2022, 0, 980.0), (2023, 0, 910.0), (2025, 3, 1010.0)]);
    let (def, new) = law();
    let step = |law: &mut PolicyState, time, start| default_law(&t.record, law, &def, time, start);
    let mut a = new.clone();
    assert!(!step(&mut a, (2021, 3), false) && !a.in_force(&def));
    assert!(step(&mut a, (2022, 0), false));
    assert_eq!(a.level, 980.0);
    assert!(!step(&mut a, (2023, 0), false));
    assert_eq!(a.level, 910.0);
    // A price of the player stays, and so does a repeal.
    a.level = 500.0;
    step(&mut a, (2025, 3), false);
    assert_eq!(a.level, 500.0);
    a.level = def.default;
    assert!(!step(&mut a, (2025, 3), false) && !a.in_force(&def));
    // A game that begins after the introduction has the ticket; one passed earlier keeps its price at the recorded date.
    let mut b = new.clone();
    assert!(step(&mut b, (2024, 1), true));
    assert_eq!(b.level, 910.0);
    let mut c = PolicyState {
        level: 700.0,
        ..new
    };
    assert!(!step(&mut c, (2022, 0), false));
    assert_eq!(c.level, 700.0);
}

#[test]
fn bad_ticket_rules_are_refused() {
    let bad = |from: &str, to: &str| {
        assert!(RULES.contains(from), "{from}");
        super::rules::parse(&RULES.replacen(from, to, 1)).unwrap_err()
    };
    assert!(bad("spread = { value = 2.99", "spread = { value = 0.0").contains("spread"));
    assert!(
        bad(
            "effect = { value = [0.0, 0.18]",
            "effect = { value = [0.3, 0.18]"
        )
        .contains("effect")
    );
}

#[test]
fn no_recorded_price_of_the_national_ticket_lies_outside_the_evidence() {
    let t = austria();
    let from = t.evidence_from();
    assert_eq!(from, 885.0);
    for year in 2022..=2035 {
        for season in 0..4 {
            assert!(t.recorded(year, season).is_none_or(|p| p >= from));
        }
    }
    let p = country_with(some_rules(), Some(t.clone()));
    let marked = |price: f64| {
        let r = play(&p, 1, &|_| Some(price));
        r[0].tickets.as_ref().unwrap().beyond_evidence
    };
    assert!(t.record.iter().all(|s| !marked(s.2)));
    assert!(marked(from - 1.0));
}
