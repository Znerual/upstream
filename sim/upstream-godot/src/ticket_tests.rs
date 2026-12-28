//! The outlook of a price in a small country: two towns, a road and a railway.

use upstream_game::economy2::csv::Csv;
use upstream_game::economy2::passengers::{
    demand::Matrix,
    network::{CLASS_MAIN, CLASS_RAIL, Line, Network, RAIL, ROAD},
    rules::{self, PassengerRules},
    state_tickets::StateTickets,
    tickets::Tickets,
};

use super::*;

const RULES: &str = include_str!("../../../regions/common/passengers.toml");
const RECORD: &str = include_str!("../../../regions/austria/passengers/tickets.csv");
const STATES: &str = include_str!("../../../regions/austria/passengers/state_tickets.csv");
const PASSES: &str = include_str!("../../../regions/austria/passengers/state_passes.csv");
const COUNTS: &str = include_str!("../../../regions/austria/passengers/holders.csv");
const HISTORY: &str = include_str!("../../../regions/austria/passengers/history.csv");

fn line(id: &str, mode: usize) -> Line {
    let road = mode == ROAD;
    Line {
        id: id.into(),
        mode,
        a: 0,
        b: 1,
        km: 80.0,
        hours: 1.0,
        own: if road { 30_000.0 } else { 40.0 },
        heavy: if road { 3_000.0 } else { 30.0 },
        counted: true,
        capacity: if road { 80_000.0 } else { 145.0 },
        class: if road { CLASS_MAIN } else { CLASS_RAIL },
        abroad: false,
        tunnel_km: 0.0,
        opens: None,
        link: None,
    }
}

fn country(tickets: bool) -> Passengers {
    with_states(tickets, false)
}

/// Both towns lie in state 1.
fn with_states(tickets: bool, states: bool) -> Passengers {
    let mut rules: PassengerRules = rules::parse(RULES).unwrap();
    rules.tickets.enabled = tickets;
    rules.state_tickets.enabled = states;
    let history = Csv::parse("history", HISTORY).unwrap();
    let read = |name: &str| {
        Ok(match name {
            "state_passes.csv" => PASSES,
            "state_tickets.csv" => STATES,
            "holders.csv" => COUNTS,
            _ => RECORD,
        }
        .to_string())
    };
    let t = Tickets::parse(&rules.tickets, read, &history).unwrap();
    let lines = vec![line("road:a-b", ROAD), line("rail:a-b", RAIL)];
    // 18,700 of 28,000 seats a day are taken in the base year: crowded, not full.
    let rows = vec![
        ((0, 1), 0, [20_000.0, 11_000.0, 300.0], [80.0; 3]),
        ((0, 1), 2, [16_000.0, 7_700.0, 300.0], [80.0; 3]),
    ];
    let s = StateTickets::parse(&rules, t.as_ref(), read);
    Passengers::with_state_tickets(
        rules,
        Network::new(2, lines).unwrap(),
        Matrix::new(rows),
        vec![(2010.0, [1.0; 3]), (2024.0, [1.0; 3])],
        vec![1, 1],
        t,
        s.unwrap(),
    )
    .unwrap()
}

fn from(season: u32) -> Input<'static> {
    Input {
        year: 2027,
        season,
        number: 40,
        seed: 1,
        people: &|_| 1.0,
        jobs: &|_| 1.0,
        income: 1.0,
        gdp: 1.0,
        closed: &[],
        slow: &[],
        warming_k: 0.0,
        ticket: Some(900.0),
        state_ticket: &|_| Some(400.0),
    }
}

/// A state after a year with a ticket.
fn played(p: &Passengers) -> State {
    let mut s = State::default();
    for season in 0..4 {
        p.season(&mut s, &from(season));
    }
    s
}

#[test]
fn an_outlook_gives_ranges_from_zero_and_leaves_the_state_alone() {
    let p = country(true);
    let s = played(&p);
    let before = s.clone();
    let at = |price| {
        let x = Input {
            ticket: price,
            ..from(2)
        };
        outlook(&p, &s, &x, Which::National).unwrap()
    };
    let (same, cheap, none) = (at(Some(900.0)), at(Some(200.0)), at(None));
    assert_eq!(s, before);
    // A cheaper ticket: more holders, a higher upper end, more fares lost, fuller trains, and no evidence below the lowest recorded price (885 EUR).
    assert!(cheap.holders[0] > same.holders[0] && same.holders[0] > 0.0);
    assert!(cheap.rail_gained[1] > same.rail_gained[1] && cheap.lost_fares > same.lost_fares);
    assert!(
        cheap.beyond_evidence
            && !same.beyond_evidence
            && !at(Some(885.0)).beyond_evidence
            && at(Some(884.0)).beyond_evidence
    );
    for o in [same, cheap] {
        for r in [o.rail_gained, o.car_avoided, o.rail_percent, o.car_percent] {
            assert!(r[0] == 0.0 && r[1] > 0.0, "{r:?}");
        }
        assert!(o.compensation > o.lost_fares && o.revenue > 0.0 && o.sales > 0.0);
    }
    assert_eq!((same.crowded, same.full), (1, 0));
    // A year after the repeal nothing is left of the ticket; the trains are counted all the same.
    let nothing = Outlook {
        crowded: none.crowded,
        ..Outlook::default()
    };
    assert!(none == nothing && none.crowded <= same.crowded);
    // The count agrees with that of the season's report.
    let mut now = s.clone();
    let report = p.season(&mut now, &from(0)).tickets.unwrap();
    let crowded = seats_taken(&p, &now).iter().filter(|l| l.0 > 0.6).count();
    assert_eq!(crowded as u32, report.crowded);
    // An outlook of the same price goes on from the campaign itself.
    assert_eq!(same, at(Some(900.0)));
}

/// The outlook of the ticket of a state: its own figures, and nobody counts twice when the national ticket gets cheaper.
#[test]
fn a_state_has_an_outlook_of_its_own() {
    let p = with_states(true, true);
    let s = played(&p);
    let at = |national: f64, price: Option<f64>, ticket| {
        let x = Input {
            ticket: Some(national),
            state_ticket: &|code| if code == 1 { price } else { None },
            ..from(2)
        };
        outlook(&p, &s, &x, ticket).unwrap()
    };
    let own = Which::State(1);
    let (dear, cheap, none) = (
        at(900.0, Some(500.0), own),
        at(900.0, Some(200.0), own),
        at(900.0, None, own),
    );
    assert!(cheap.holders[0] > dear.holders[0] && dear.holders[0] > 0.0);
    assert!(cheap.beyond_evidence && !dear.beyond_evidence);
    assert!(cheap.rail_gained[0] == 0.0 && cheap.rail_gained[1] > dear.rail_gained[1]);
    assert!(cheap.car_avoided[1] > dear.car_avoided[1] && cheap.lost_fares > dear.lost_fares);
    // State 1 had no pass before its law: the last holders are gone after a year, while people keep a part of their habits for longer.
    assert_eq!(none.holders, [0.0; 2]);
    assert!(none.rail_gained[1] < dear.rail_gained[1]);
    // The holders of the national ticket need none of the state.
    let national = at(200.0, Some(500.0), own);
    assert!(national.others > dear.others && national.holders[0] < dear.holders[0]);
    // The national ticket knows the holders of all states.
    let whole = at(900.0, Some(500.0), Which::National);
    assert!(whole.holders[0] > 0.0 && whole.others >= dear.holders[0]);
}

/// The factor that the campaign draws for a ticket before its record shows in no outlook: both ends are the same for every seed.
#[test]
fn the_outlook_of_a_ticket_without_a_record_is_a_range() {
    let p = country(true);
    let ends = |seed: u64| {
        let x = Input {
            year: 2015,
            seed,
            ticket: None,
            ..from(0)
        };
        let mut s = State::default();
        p.season(&mut s, &x);
        let now = Input {
            ticket: Some(900.0),
            ..x
        };
        let o = outlook(&p, &s, &now, Which::National).unwrap();
        assert_eq!(o.basis, Basis::Range);
        let holders: f64 = o.holders.iter().sum();
        (holders, o.spread.unwrap().map(|f| f * holders))
    };
    let ((a, [low, high]), (b, [least, most])) = (ends(1), ends(2));
    assert!(a != b && low < a && a < high);
    assert!((low / least - 1.0).abs() < 0.02 && (high / most - 1.0).abs() < 0.02);
    assert!((high / low - 4.0).abs() < 1e-6);
    assert_eq!(
        outlook(&p, &played(&p), &from(0), Which::National)
            .unwrap()
            .spread,
        None
    );
}

#[test]
fn the_percent_stands_against_the_travel_without_the_ticket() {
    let rules = country(true).tickets.unwrap().rules;
    // At the effect of the model for 2024 the range is that of the record, 0 to 18 %.
    let without = 10.0;
    let own = rules.model_effect.get() * without;
    let scale = rules.effect.value.map(|e| e / rules.model_effect.get());
    let [low, high] = percent(scale.map(|x| x * own), without + own, 1.0, &rules);
    assert!(low == 0.0 && (high - 18.0).abs() < 1e-9, "{high}");
    // Travel avoided: the travel with the ticket is the smaller one.
    let [_, high] = percent([0.0, scale[1] * 0.1], 9.9, -1.0, &rules);
    assert!((high - 100.0 * scale[1] * 0.1 / 10.0).abs() < 1e-9);
    assert_eq!(percent([0.0; 2], 0.0, 1.0, &rules), [0.0; 2]);
}

#[test]
fn without_the_switch_there_is_no_outlook() {
    let p = country(false);
    for ticket in [Which::National, Which::State(1)] {
        assert_eq!(outlook(&p, &played(&p), &from(0), ticket), None);
    }
}

/// The record stands behind a ticket until the player passes a law; the last law that acts counts.
#[test]
fn a_decision_of_the_player_dates_the_ticket() {
    use upstream_game::modes::DecisionRecord;
    let (mut c, _) = crate::actions::tests::campaign_with_fixed_intakes(10.0);
    assert_eq!(passed(&c, "national_ticket", &[]), None);
    let recorded = passed(&c, "national_ticket", &[(2022, 0, 900.0)]).unwrap();
    assert_eq!((recorded.own, recorded.year), (false, 2021));
    let mut state = c.run().state.clone();
    for (year, in_effect) in [(2025, "MAM 2026"), (2027, "DJF 2029"), (2030, "")] {
        state.decisions.push(DecisionRecord {
            year,
            season: "MAM".into(),
            kind: "law".into(),
            id: "national_ticket".into(),
            text: String::new(),
            cost_meur: 0.0,
            uid: 0,
            in_effect: in_effect.into(),
            predictions: Vec::new(),
            outcomes: Vec::new(),
        });
    }
    c.set_run_state(state);
    let wanted = Passed {
        own: true,
        year: 2027,
        since: (2029, 0),
    };
    assert_eq!(passed(&c, "national_ticket", &[]), Some(wanted));
}
