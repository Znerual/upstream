//! The tickets of the states in the small country of [`super::tests`], and their laws.

use super::demand::MOST_AREAS;
use super::holders::{Basis, Counts, middle};
use super::state_tickets::{Area, Row, StateTicketRules, StateTickets};
use super::tests::{RULES, close, input, small_country, some_rules};
use super::tickets::{TicketRules, Tickets, default_law};
use super::*;
use crate::data::{Config, PolicyKind, test_config};
use crate::state::PolicyState;

const PASSES: &str = include_str!("../../../../../regions/austria/passengers/state_passes.csv");
const TABLE: &str = include_str!("../../../../../regions/austria/passengers/state_tickets.csv");
const COUNTS: &str = include_str!("../../../../../regions/austria/passengers/holders.csv");
const LAWS: &str = include_str!("../../../../../regions/austria/state_tickets.toml");

fn constant(share: f64) -> Counts {
    Counts::new(vec![(2024.0, share)]).unwrap()
}

fn table(name: &str) -> Result<String, String> {
    Ok(match name {
        "state_passes.csv" => PASSES,
        "holders.csv" => COUNTS,
        _ => TABLE,
    }
    .to_string())
}

fn national() -> Tickets {
    Tickets {
        rules: TicketRules {
            enabled: true,
            ..some_rules().tickets
        },
        record: vec![(2022, 0, 900.0)],
        counts: [constant(0.035), constant(0.05)],
        fares: vec![(2010.0, 1.0), (2024.0, 1.0)],
    }
}

fn own_rules() -> StateTicketRules {
    StateTicketRules {
        enabled: true,
        ..some_rules().state_tickets
    }
}

/// Two states: the first with an old pass, the second without one.
fn small() -> Passengers {
    small_with(national())
}

fn small_with(national: Tickets) -> Passengers {
    let rows = vec![
        Row {
            state: 1,
            people: 1000.0,
            tickets: 300.0,
            old: None,
            before: Some(500.0),
            record: vec![(2012, 2, 400.0), (2022, 0, 300.0)],
            counts: constant(0.364),
            public: 0.3,
        },
        Row {
            state: 2,
            people: 500.0,
            tickets: 20.0,
            old: None,
            before: None,
            record: vec![(2022, 1, 350.0)],
            counts: constant(0.0485),
            public: 0.1,
        },
    ];
    let states = StateTickets::new(&own_rules(), &national, 2024, rows).unwrap();
    small_country(some_rules(), Some(national), Some(states))
}

type Law<'a> = &'a dyn Fn(i32, u32) -> Option<f64>;

/// Reports from winter 2025 on; laws by season and state.
fn play(
    p: &Passengers,
    seasons: i32,
    ticket: &dyn Fn(i32) -> Option<f64>,
    law: Law,
) -> Vec<Report> {
    let mut s = State::default();
    let mut one = |n: i32| {
        let own = |state: u32| law(n, state);
        let mut x = input(2025 + n / 4, n as u32 % 4);
        x.ticket = ticket(n);
        x.state_ticket = &own;
        p.season(&mut s, &x)
    };
    (0..seasons).map(&mut one).collect()
}

fn recorded(_: i32, state: u32) -> Option<f64> {
    Some(if state == 1 { 300.0 } else { 350.0 })
}

/// Railway and other public transport.
fn public(r: &Report) -> f64 {
    r.km[TRAIN] + r.km[TRANSIT]
}

#[test]
fn the_base_year_holds_the_recorded_tickets() {
    let p = small();
    let r = play(&p, 4, &|_| Some(900.0), &recorded);
    for m in [CAR, TRAIN, TRANSIT] {
        let base: f64 = p.matrix.cells.iter().map(|c| c.trips[m]).sum::<f64>() * 91.0 / 1e6;
        let x: Vec<f64> = r.iter().map(|r| r.trips[m] / base - 1.0).collect();
        assert!(x.iter().all(|x| x.abs() < 1e-3), "{m}: {x:?}");
    }
    let t = &r[3].state_tickets[0];
    assert!((t.holders / 300.0 - 1.0).abs() < 1e-3 && t.basis == Basis::After);
    // Only cells with both ends in one state are marked.
    let marked: Vec<_> = p.matrix.cells.iter().map(|c| c.area).collect();
    assert_eq!(marked, [Some(0), Some(0), Some(0), None, None]);
}

#[test]
fn nobody_counts_twice() {
    let p = small();
    let states = p.state_tickets.as_ref().unwrap();
    let adults: f64 = national().rules.adults.value.iter().sum();
    let long = 80;
    let with = play(&p, long, &|_| Some(900.0), &recorded);
    let alone = play(&p, long, &|_| None, &recorded);
    for (k, a) in states.areas.iter().enumerate() {
        let (x, y) = (
            &with.last().unwrap().state_tickets[k],
            &alone.last().unwrap().state_tickets[k],
        );
        assert!(x.national > 0.0 && y.national == 0.0);
        // The count is that of the people without the national ticket, whose holders are spread evenly over those who may hold a ticket: without
        // it this part of them takes the ticket of the state.
        let part = x.national / (a.reached * a.people * adults);
        assert!((x.holders / (y.holders * (1.0 - part)) - 1.0).abs() < 1e-3);
        assert!(x.holders + x.national <= a.reached * a.people * adults);
        assert!(x.basis == Basis::After && y.basis == Basis::Response);
    }
    // A free national ticket that spreads over a state full of its own tickets: never more holders than adults.
    let free = play(&p, 24, &|n| (n > 7).then_some(0.0), &|_, _| Some(1.0));
    for r in &free {
        for (a, t) in states.areas.iter().zip(&r.state_tickets) {
            assert!(t.holders >= 0.0 && t.holders + t.national <= a.people * adults * (1.0 + 1e-9));
        }
    }
    assert!(free[23].state_tickets[0].holders < free[7].state_tickets[0].holders);
}

#[test]
fn a_repeal_takes_travellers_out_and_brings_the_old_pass_back() {
    let p = small();
    let kept = play(&p, 60, &|_| None, &recorded);
    let repealed = play(&p, 60, &|_| None, &|n, s| {
        recorded(n, s).filter(|_| n < 6 || s != 1)
    });
    let never = play(&p, 60, &|_| None, &|n, s| recorded(n, s).filter(|_| s != 1));
    assert_eq!(kept[5], repealed[5]);
    assert!(public(&repealed[12]) < public(&kept[12]) && repealed[12].km[CAR] > kept[12].km[CAR]);
    assert!((public(&repealed[59]) / public(&never[59]) - 1.0).abs() < 1e-4);
    let t = &repealed[59].state_tickets[0];
    assert!(t.price.is_none() && t.before == Some(500.0) && t.holders > 0.0);
    // The other state does not notice.
    assert_eq!(
        kept[59].state_tickets[1].holders,
        repealed[59].state_tickets[1].holders
    );
    let t = &kept[59].state_tickets[0];
    assert!(t.public_gained[0] == 0.0 && t.public_gained[1] > 0.0 && t.car_avoided[1] > 0.0);
    assert!(t.revenue > 0.0 && t.compensation > t.lost_fares && t.lost_fares > 0.0);
    // A state without an old pass has no tickets before its law.
    let none = play(&p, 4, &|_| None, &|_, _| None);
    assert_eq!(none[3].state_tickets[1].holders, 0.0);
    assert_eq!(none[3].state_tickets[1].revenue, 0.0);
}

#[test]
fn too_many_holders_after_several_prices_leave() {
    let p = small();
    let price = |n: i32| Some(200.0 + 20.0 * f64::from(n.min(12)));
    let r = play(&p, 60, &|_| None, &|n, _| price(n));
    let settled = play(&p, 100, &|_| None, &|_, _| price(59));
    for (a, b) in r[59].state_tickets.iter().zip(&settled[99].state_tickets) {
        assert!((a.holders / b.holders - 1.0).abs() < 1e-3);
    }
}

#[test]
fn the_state_tickets_are_a_cause_of_their_own_and_survive_a_save() {
    let p = small();
    let mut s = State::default();
    let run = |s: &mut State, n: i32| {
        let law = |state: u32| recorded(n, state).filter(|_| n < 5);
        let mut x = input(2025 + n / 4, n as u32 % 4);
        x.ticket = Some(900.0);
        x.state_ticket = &law;
        p.season(s, &x)
    };
    (0..8).for_each(|n| {
        run(&mut s, n);
    });
    let c = p.change(&s, 2026, 3).unwrap();
    assert!(c.state_tickets[TRANSIT] < 0.0 && c.state_tickets[CAR] > 0.0);
    let mut b: State = rmp_serde::from_slice(&rmp_serde::to_vec_named(&s).unwrap()).unwrap();
    assert_eq!(s, b);
    (8..14).for_each(|n| assert_eq!(run(&mut s, n), run(&mut b, n)));
}

#[test]
fn without_the_switch_the_save_has_no_field() {
    let p = small_country(some_rules(), Some(national()), None);
    let mut s = State::default();
    let mut x = input(2025, 0);
    x.ticket = Some(900.0);
    x.state_ticket = &|_| Some(0.0);
    let r = p.season(&mut s, &x);
    let bytes = rmp_serde::to_vec_named(&s).unwrap();
    let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
    assert!(r.state_tickets.is_empty() && has(b"free") && !has(b"areas") && !has(b"state_tickets"));
}

#[test]
fn the_tables_of_the_region_give_the_tickets_of_the_base_year() {
    let mut rules = some_rules();
    rules.state_tickets.enabled = true;
    let t = StateTickets::parse(&rules, Some(&national()), table);
    let t = t.unwrap().unwrap();
    assert!(t.areas.len() == 9 && t.areas.len() <= MOST_AREAS);
    let at = |code: u32| -> &Area { t.areas.iter().find(|a| a.state == code).unwrap() };
    assert_eq!(at(9).recorded(2012, 1), None);
    assert_eq!(at(9).recorded(2020, 0), Some(365.0));
    // The counted passes for a route stand before the law; two states have no count.
    assert!(at(2).before.is_none() && close(at(2).wanted(0.5, None), at(2).old.unwrap()));
    assert!(at(1).old.is_none() && at(1).wanted(0.5, None) == 0.0);
    let price = at(7).price_for(0.5, 0.2);
    assert!(close(at(7).wanted(0.5, Some(price)), 0.2));
    // Off: the tables are not read.
    let off = StateTickets::parse(&some_rules(), Some(&national()), |_| Err("read".into()));
    assert_eq!(off, Ok(None));
}

fn config(states: bool) -> Config {
    let text = |on: bool, name: &str, t: &str| {
        let from = format!("[{name}]\nenabled = false");
        assert!(t.contains(&from));
        t.replacen(&from, &format!("[{name}]\nenabled = {on}"), 1)
    };
    let rules = text(states, "state_tickets", &text(true, "tickets", RULES));
    let common = include_str!("../../../../../regions/common/economy2.toml");
    let common = common.replacen(
        "passengers = { value = false",
        "passengers = { value = true",
        1,
    );
    let region = include_str!("../../../../../regions/austria/economy2.toml");
    let links = include_str!("../../../../../regions/common/transport.toml");
    let cfg = test_config().with_economy2(&common, region).unwrap();
    let cfg = cfg.with_transport(links).unwrap().with_passengers(&rules);
    cfg.unwrap().with_state_tickets(LAWS).unwrap()
}

#[test]
fn every_state_has_a_law_and_only_with_the_switch() {
    let laws = |c: &Config| {
        let own = c
            .policies
            .iter()
            .filter(|p| p.kind == PolicyKind::StateTicket);
        own.map(|p| p.state.unwrap()).collect::<Vec<_>>()
    };
    let on = config(true);
    let mut codes = laws(&on);
    codes.sort_unstable();
    assert_eq!(codes, (1..=9).collect::<Vec<_>>());
    assert!(laws(&config(false)).is_empty() && config(false).policy("national_ticket").is_some());
    // Only the ticket of the city has rural people against it.
    let rural = on.policies.iter().filter(|p| {
        p.kind == PolicyKind::StateTicket && p.supporters.iter().any(|s| s.group == "rural")
    });
    assert_eq!(rural.map(|p| p.state).collect::<Vec<_>>(), [Some(9)]);
    let bad = LAWS.replacen("state = 9\n", "", 1);
    assert!(test_config().with_state_tickets(&bad).is_err());
}

/// No budget of the game pays a ticket, so a free one pleases nobody and the water fund has no staff for it; the groups still take sides when the law is made.
#[test]
fn a_ticket_moves_neither_the_approval_nor_the_water_fund() {
    let cfg = config(true);
    let mut st = crate::state::CountryState::new(&cfg, 1);
    let before = crate::policy::stances(&cfg, &st);
    let staffed = crate::mandatory::laws_in_force(&cfg, &st);
    let mut free = 0;
    for ps in &mut st.policies {
        let def = cfg.policy(&ps.id).unwrap();
        if def.kind.is_ticket() {
            ps.level = 0.0;
            free += 1;
            assert!(!crate::policy::stance_points(def, 0.0, None).is_empty());
        } else {
            assert!(def.approval, "{}", def.id);
        }
    }
    assert_eq!(free, 10);
    assert_eq!(crate::policy::stances(&cfg, &st), before);
    assert_eq!(crate::mandatory::laws_in_force(&cfg, &st), staffed);
}

#[test]
fn every_law_comes_with_its_record() {
    let cfg = config(true);
    let mut rules = some_rules();
    rules.state_tickets.enabled = true;
    let t = StateTickets::parse(&rules, Some(&national()), table);
    for a in &t.unwrap().unwrap().areas {
        let mut own = cfg.policies.iter().filter(|p| p.state == Some(a.state));
        let def = own.next().unwrap();
        let mut law = PolicyState::new(def);
        for n in 0..80 {
            let time = (2010 + n / 4, n as u32 % 4);
            let comes = default_law(&a.record, &mut law, def, time, false);
            assert_eq!(comes, (a.record[0].0, a.record[0].1) == time);
            let price = a.recorded(time.0, time.1);
            assert_eq!(
                law.in_force(def).then_some(law.level),
                price,
                "{}: {time:?}",
                def.id
            );
        }
    }
}

#[test]
fn bad_rules_are_refused() {
    let bad = |from: &str, to: &str| {
        assert!(RULES.contains(from), "{from}");
        super::rules::parse(&RULES.replacen(from, to, 1)).unwrap_err()
    };
    let on = "[state_tickets]\nenabled = true";
    assert!(bad("[state_tickets]\nenabled = false", on).contains("tickets.enabled"));
    assert!(bad("spread = { value = 0.453", "spread = { value = 0.0").contains("spread"));
    let p = StateTickets::new(
        &own_rules(),
        &national(),
        2024,
        vec![Row {
            state: 1,
            people: 10.0,
            tickets: 20.0,
            old: None,
            before: None,
            record: vec![],
            counts: constant(0.1),
            public: 0.1,
        }],
    );
    assert!(p.is_err());
}

#[test]
fn a_ticket_of_a_state_follows_its_count_and_an_earlier_one_is_drawn() {
    let mut rules = some_rules();
    (rules.tickets.enabled, rules.state_tickets.enabled) = (true, true);
    let states = StateTickets::parse(&rules, Some(&national()), table);
    let states = states.unwrap().unwrap();
    let p = small_country(some_rules(), Some(national()), Some(states));
    let states = p.state_tickets.as_ref().unwrap();
    let run = |law: &dyn Fn(i32, u32, &Area) -> Option<f64>| {
        let mut s = State::default();
        let mut one = |n: i32| {
            let time = (2010 + n / 4, n as u32 % 4);
            let own = |state: u32| {
                let a = states.areas.iter().find(|a| a.state == state).unwrap();
                law(time.0, time.1, a)
            };
            let mut x = input(time.0, time.1);
            x.ticket = p.tickets.as_ref().unwrap().recorded(time.0, time.1);
            x.state_ticket = &own;
            p.season(&mut s, &x).state_tickets
        };
        (0..80).map(&mut one).collect::<Vec<_>>()
    };
    let adults: f64 = national().rules.adults.value.iter().sum();
    let record = run(&|y, s, a| a.recorded(y, s));
    for (n, r) in (0..).zip(&record) {
        let (year, season) = (2010 + n / 4, n as u32 % 4);
        for (a, t) in states.areas.iter().zip(r) {
            let time = middle(year, season);
            if a.recorded(year, season).is_some() && time < a.counts.end() {
                let share = t.holders / (a.people * adults);
                assert!(
                    (share - a.counts.at(time)).abs() < 1e-9,
                    "{year} {}",
                    a.state
                );
                assert_eq!(t.basis, Basis::Record);
            }
        }
    }
    let early = run(&|y, s, a| a.recorded(y, s).or(Some(400.0)));
    for (a, t) in states.areas.iter().zip(&early[7]) {
        let [low, high] = t.range.unwrap();
        assert!(t.basis == Basis::Range && low <= t.holders && t.holders <= high);
        assert!(
            high <= a.reached.max(0.0) * a.people * adults * 1.001,
            "{}",
            a.state
        );
    }
}

#[test]
fn no_recorded_price_of_a_state_ticket_lies_outside_the_evidence() {
    let mut rules = some_rules();
    rules.state_tickets.enabled = true;
    let t = StateTickets::parse(&rules, Some(&national()), table);
    let t = t.unwrap().unwrap();
    let from = t.evidence_from();
    // Vienna in 2025.
    assert_eq!(from, 284.8);
    for a in &t.areas {
        for year in 2012..=2035 {
            for season in 0..4 {
                assert!(a.recorded(year, season).is_none_or(|p| p >= from));
            }
        }
    }
    let p = small();
    let from = p.state_tickets.as_ref().unwrap().evidence_from();
    let marked = |price: f64| {
        let r = play(&p, 1, &|_| Some(900.0), &|_, _| Some(price));
        r[0].state_tickets.iter().all(|t| t.beyond_evidence)
    };
    assert!(!marked(from) && marked(from - 1.0));
}
