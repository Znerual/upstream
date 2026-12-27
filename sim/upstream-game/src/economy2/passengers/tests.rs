//! Passenger travel in a small country: three towns on a line, a road and a railway between each two.

use super::network::{CLASS_MAIN, CLASS_OTHER, Line};
use super::rules::{self, PassengerRules};
use super::*;

pub(super) const RULES: &str = include_str!("../../../../../regions/common/passengers.toml");

pub(super) fn some_rules() -> PassengerRules {
    rules::parse(RULES).unwrap()
}

fn line(id: &str, mode: usize, a: usize, b: usize, km: f64, hours: f64) -> Line {
    Line {
        id: id.into(),
        mode,
        a,
        b,
        km,
        hours,
        own: if mode == ROAD { 30_000.0 } else { 40.0 },
        heavy: if mode == ROAD { 3_000.0 } else { 30.0 },
        counted: true,
        capacity: if mode == ROAD { 80_000.0 } else { 145.0 },
        class: if mode == RAIL {
            network::CLASS_RAIL
        } else {
            CLASS_MAIN
        },
        abroad: false,
        tunnel_km: 0.0,
        opens: None,
        link: None,
    }
}

/// Lines 0 and 1: roads; 2 and 3: railways; 4: a detour by road between the first two towns; 5: a fast railway that opens in 2026.
fn country() -> Passengers {
    country_with(some_rules(), None)
}

pub(super) fn country_with(rules: PassengerRules, tickets: Option<Tickets>) -> Passengers {
    small_country(rules, tickets, None)
}

pub(super) fn small_country(
    rules: PassengerRules,
    tickets: Option<Tickets>,
    states: Option<StateTickets>,
) -> Passengers {
    let mut lines = vec![
        line("road:0-1", ROAD, 0, 1, 80.0, 0.9),
        line("road:1-2", ROAD, 1, 2, 120.0, 1.2),
        line("rail:0-1", RAIL, 0, 1, 80.0, 1.0),
        line("rail:1-2", RAIL, 1, 2, 120.0, 1.5),
        line("road:0-1:pass", ROAD, 0, 1, 110.0, 1.9),
        line("rail:1-2:new", RAIL, 1, 2, 110.0, 0.7),
    ];
    lines[4].own = 2_000.0;
    lines[4].class = CLASS_OTHER;
    lines[5].opens = Some((2026, 0));
    for (i, l) in lines.iter_mut().enumerate().take(5) {
        l.link = Some(i + 10);
    }
    let rows = vec![
        ((0, 0), 0, [50_000.0, 0.0, 20_000.0], [8.0, 0.0, 5.0]),
        ((0, 1), 0, [4_000.0, 1_500.0, 300.0], [80.0; 3]),
        ((0, 1), 1, [6_000.0, 700.0, 300.0], [80.0; 3]),
        ((1, 2), 1, [3_000.0, 400.0, 100.0], [120.0; 3]),
        ((0, 2), 2, [2_000.0, 900.0, 0.0], [200.0; 3]),
    ];
    Passengers::with_state_tickets(
        rules,
        Network::new(3, lines).unwrap(),
        Matrix::new(rows),
        vec![(2010.0, [1.2, 1.1, 0.8]), (2024.0, [1.0; 3])],
        vec![1, 1, 2],
        tickets,
        states,
    )
    .unwrap()
}

fn one(_: u32) -> f64 {
    1.0
}

pub(super) fn input<'a>(year: i32, season: u32) -> Input<'a> {
    Input {
        year,
        season,
        number: (year - 2024) * 4 + season as i32,
        seed: 5,
        people: &one,
        jobs: &one,
        income: 1.0,
        gdp: 1.0,
        closed: &[],
        slow: &[],
        warming_k: 0.0,
        ticket: None,
        state_ticket: &|_| None,
    }
}

pub(super) fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9 * (1.0 + b.abs())
}

#[test]
fn the_base_year_gives_back_the_record() {
    let p = country();
    let mut s = State::default();
    let r = p.season(&mut s, &input(2025, 0));
    let trips: f64 = p.matrix.cells.iter().map(|c| c.trips[CAR]).sum();
    assert!(close(r.trips[CAR], trips * 91.0 / 1e6), "{r:?}");
    assert!(r.reach.iter().all(|x| close(x.1, 1.0)));
    for (felt, l) in s.felt.iter().zip(&p.network.lines).take(5) {
        assert!(close(*felt, l.hours));
    }
    assert_eq!(s.felt[5], 0.0);
    assert_eq!(
        (r.closure_hours, r.lost, r.cost_meur > 0.0),
        (0.0, 0.0, r.fault_hours > 0.0)
    );
}

#[test]
fn people_income_fuel_and_trains_move_the_trips_the_right_way() {
    let p = country();
    let run = |f: &dyn Fn(&mut Input)| {
        let mut x = input(2025, 0);
        f(&mut x);
        p.season(&mut State::default(), &x)
    };
    let base = run(&|_| ());
    let more = run(&|x| {
        x.people = &|_| 1.1;
        x.jobs = &|_| 1.1;
    });
    // Dense traffic takes a little of the 10 %.
    assert!((1.09..1.1001).contains(&(more.trips[CAR] / base.trips[CAR])));
    assert!(more.congestion_hours > 1.1 * base.congestion_hours);
    assert!(run(&|x| x.income = 1.2).km[CAR] > base.km[CAR]);
    // 2010: dear fuel, dear fares and few trains.
    let old = run(&|x| x.year = 2010);
    assert!(old.km[CAR] < base.km[CAR] && old.km[TRAIN] < base.km[TRAIN]);
    // Above the limit more income changes nothing.
    assert_eq!(run(&|x| x.income = 2.0), run(&|x| x.income = 3.0));
}

#[test]
fn a_new_line_wins_its_riders_over_the_years_and_shows_in_the_reach() {
    let p = country();
    let mut s = State::default();
    let mut rail = Vec::new();
    let mut reach = Vec::new();
    for n in 0..48 {
        let r = p.season(&mut s, &input(2025 + n / 4, n as u32 % 4));
        rail.push(r.trips[TRAIN]);
        reach.push(r.reach[1].1);
    }
    assert!(close(rail[3], rail[0]));
    let (first, last) = (rail[4] / rail[3] - 1.0, rail[47] / rail[3] - 1.0);
    assert!(last > 0.1 && first < last / 2.0, "{first} {last}");
    assert!(reach[47] > reach[0]);
    assert_eq!(s.load[5] > 0.0, s.load[3] < 1e-9);
}

/// Two towns with roads to each other and to a third; the recorded railway trips of the first pair ride on lines that the network lacks.
#[test]
fn railway_trips_without_a_way_in_the_network_do_not_multiply_with_a_new_line() {
    let build = |detour: bool| {
        let mut lines = vec![
            line("road:0-1", ROAD, 0, 1, 80.0, 0.9),
            line("road:1-2", ROAD, 1, 2, 120.0, 1.2),
            line("rail:1-2", RAIL, 1, 2, 120.0, 1.5),
            line("rail:0-1:new", RAIL, 0, 1, 80.0, 0.5),
        ];
        lines[3].opens = Some((2026, 0));
        if detour {
            lines.push(line("rail:0-2", RAIL, 0, 2, 300.0, 4.0));
        }
        let rows = vec![
            ((0, 1), 0, [4_000.0, 800.0, 200.0], [80.0; 3]),
            ((1, 2), 0, [3_000.0, 600.0, 100.0], [120.0; 3]),
        ];
        Passengers::new(
            some_rules(),
            Network::new(3, lines).unwrap(),
            Matrix::new(rows),
            vec![(2024.0, [1.0; 3])],
            vec![1, 1, 2],
        )
        .unwrap()
    };
    for detour in [false, true] {
        let mut p = build(detour);
        let c = p.matrix.cells[0];
        // The trips stay, as other public transport, but for the few that would take the detour.
        assert!(close(c.trips.iter().sum::<f64>(), 5_000.0) && c.trips[CAR] == 4_000.0);
        assert!(if detour {
            (1.0..200.0).contains(&c.trips[TRAIN])
        } else {
            c.trips[TRAIN] == 0.0
        });
        assert_eq!(p.matrix.cells[1].trips, [3_000.0, 600.0, 100.0]);
        p.rules.demand.adjust_per_year.value = 1.0 - 1e-12;
        let mut s = State::default();
        for n in 0..16 {
            p.season(&mut s, &input(2025 + n / 4, n as u32 % 4));
        }
        // The share of the new line follows from the cost, whatever way there was before: 0.2 for a car trip on the other pair.
        assert!((800.0..2_000.0).contains(&s.load[3]), "{}", s.load[3]);
    }
}

#[test]
fn a_closed_line_costs_time_trips_and_moves_people_to_the_other_mode() {
    let p = country();
    let season = |closed: &[(usize, Damage, f64, f64)]| {
        let mut x = input(2025, 0);
        x.closed = closed;
        p.season(&mut State::default(), &x)
    };
    let open = season(&[]);
    let road = season(&[(10, Damage::Debris, -5.0, 20.0)]);
    assert!(road.lost > 0.0 && road.switched > 0.0 && road.closure_hours > 0.0);
    assert!(road.cost_meur > open.cost_meur);
    // Twenty days of the season; the debris is paid here.
    assert!(close(road.money.repair_debris, 20.0 * 0.2));
    // Without another railway its riders change to the car or stay at home; the flood of the railway is paid here.
    let rail = season(&[(12, Damage::Flood, 0.0, 200.0)]);
    assert!(rail.lost > 0.0 && rail.switched > 0.0);
    assert!(close(rail.money.repair_flood, 91.0 * 0.4));
    // A flooded road is paid by the flood damage of the game, a link that the tables do not know changes nothing.
    assert_eq!(
        season(&[(10, Damage::Flood, 0.0, 20.0)]).money.repair_flood,
        0.0
    );
    assert_eq!(season(&[(99, Damage::Flood, 0.0, 20.0)]), open);
    // Twice the time costs twice as much.
    let half = season(&[(10, Damage::None, 0.0, 10.0)]).closure_hours;
    assert!(close(
        season(&[(10, Damage::None, 0.0, 20.0)]).closure_hours,
        2.0 * half
    ));
}

#[test]
fn slow_lines_cost_time_but_no_trips() {
    let p = country();
    let mut x = input(2025, 0);
    let base = p.season(&mut State::default(), &x);
    let on = |link, weather, capacity| Slow {
        link,
        weather,
        days: 10.0,
        speed: 0.5,
        capacity,
    };
    let slow = [on(10, Weather::Snow, 0.9)];
    x.slow = &slow;
    let r = p.season(&mut State::default(), &x);
    let hours = 30_000.0 * p.persons_in_a_car() * 0.9 * 10.0 / 1e6;
    assert!(
        (r.slow_hours / hours - 1.0).abs() < 1e-9,
        "{} {hours}",
        r.slow_hours
    );
    assert_eq!((r.trips, r.lost), (base.trips, 0.0));
    // A passenger train loses its own part of the time in the weather that its record has, and what a goods train loses in other weather.
    let w = &p.rules.weather;
    let loss = |w: Slow| p.longer(RAIL, &w);
    assert!(close(loss(on(12, Weather::Snow, 0.98)), w.snow.get()));
    assert!(close(loss(on(12, Weather::Heat, 0.98)), w.heat.get()));
    assert_eq!(loss(on(12, Weather::Snow, 0.95)), 1.0);
    assert_eq!(loss(on(12, Weather::Other, 0.98)), 1.0);
    // The freight learns from the traffic of the last season what less capacity does; an unknown link costs nothing.
    let mut state = State::default();
    let before = p.crowding(None)(10, 0.5);
    p.season(&mut state, &input(2025, 0));
    let c = p.crowding(Some(&state));
    assert!(c(10, 0.5) > 1.0 && c(10, 0.25) > c(10, 0.5) && close(c(10, 1.0), 1.0));
    assert!((c(10, 0.5) / before - 1.0).abs() < 0.05);
    assert_eq!(c(99, 0.5), 1.0);
}

#[test]
fn the_least_capacity_tells_the_tested_weather_apart() {
    // The classes of the freight model: snow from 30 cm has no record of passenger trains, all other snow and all heat has one.
    let text = include_str!("../../../../../regions/common/transport.toml");
    let winter = super::super::transport::rules::parse(text).unwrap().winter;
    let least = some_rules().weather.tested.get();
    for c in &winter.rail {
        assert_eq!(c.capacity >= least, c.from < 30.0, "{}", c.from);
    }
    assert!(winter.heat.iter().all(|c| c.capacity >= least));
}

#[test]
fn a_line_blocked_for_hours_costs_waiting_and_no_trips() {
    let p = country();
    let mut x = input(2025, 0);
    let closed = [(10, Damage::None, 3.0, 3.25)];
    x.closed = &closed;
    let mut s = State::default();
    let r = p.season(&mut s, &x);
    // Six hours, of which nobody waits more than 1.5.
    let hours = s.load[0] / 24.0 * 1.5 * (6.0 - 0.75) / 1e6;
    assert!(close(r.closure_hours, hours) && r.lost == 0.0);
}

#[test]
fn lines_wear_without_money_and_then_break_more() {
    let mut p = country();
    let mut s = State::default();
    p.season(&mut s, &input(2025, 0));
    assert!(close(s.condition[2], 0.73) && s.condition[5] == 0.0);
    p.rules.condition.paid.value = [0.7, 1.0, 1.0];
    let mut last = Report::default();
    for n in 0..40 {
        last = p.season(&mut s, &input(2025 + n / 4, n as u32 % 4));
    }
    // Ten years at 70 % of the need: 10 * 0.3 / 35.
    assert!((s.condition[2] - (0.73 - 3.0 / 35.0)).abs() < 1e-9);
    assert!(close(s.condition[0], 0.8));
    // The new line was new in 2026.
    assert!(s.condition[5] > 0.9);
    assert!(close(last.money.paid[0] / last.money.need[0], 0.7));
    let r = &p.rules;
    assert!(condition::wear(0.5, 0, r) > condition::wear(0.73, 0, r));
    assert!(close(condition::wear(0.46, 0, r), 2f64.powf(0.32)));
    assert!(condition::wear(1.0, 0, r) > 0.0);

    // Mean number of faults: 200 km of railway at the start value.
    let lines = &p.network.lines;
    let count = |condition: f64, season: u32, warming: f64, buckle: bool| {
        let c = vec![condition; lines.len()];
        let one = |n| condition::faults(lines, &c, 9, n, season, warming, r);
        let all = (0..4000).flat_map(one).filter(|f| f.buckle == buckle);
        all.count() as f64 / 4000.0
    };
    let summer = count(0.73, 2, 0.0, true);
    assert!((summer / (310.0 * 0.0075) - 1.0).abs() < 0.05, "{summer}");
    assert!((count(0.73, 2, 2.0, true) / summer - 1.38 * 1.38).abs() < 0.1);
    assert!((count(0.46, 2, 0.0, true) / summer - 2f64.powf(0.32)).abs() < 0.08);
    assert_eq!(count(0.73, 0, 0.0, true), 0.0);
}

#[test]
fn nobody_waits_longer_for_a_broken_rail_than_it_takes_to_find_another_way() {
    let p = country();
    let mut s = State::default();
    let mut seen = [0; 2];
    for n in 0..200 {
        let mut x = input(2025, 2);
        x.number = n;
        let r = p.season(&mut s, &x);
        seen = [seen[0] + r.faults[0], seen[1] + r.faults[1]];
        let most = 1.5 * f64::from(r.faults[0] + r.faults[1]);
        let persons = s.load[2].max(s.load[3]).max(s.load[5]);
        // The longest closure of the record has 100 hours.
        assert!(r.fault_hours <= most * persons * 100.0 / 24.0 / 1e6);
        assert!(close(r.money.repair_faults, most / 1.5 * 0.0025));
    }
    assert!(seen[1] > 50, "{seen:?}");
}

#[test]
fn output_follows_the_reach_only_weakly_and_from_its_first_season() {
    let p = country();
    let mut s = State::default();
    let mut r = Report {
        reach: vec![(1, 1.0), (2, 1.1)],
        ..Report::default()
    };
    let weight = |c: u32| if c == 1 { 0.75 } else { 0.25 };
    p.output(&mut s, &mut r, &weight);
    assert_eq!(r.productivity, 1.0);
    r.reach[1].1 = 1.21;
    p.output(&mut s, &mut r, &weight);
    assert!(close(
        r.productivity,
        1.0 + 0.25 * (1.1f64.powf(0.01) - 1.0)
    ));
}

#[test]
fn sets_of_closed_lines_hold_every_day_once() {
    let list = network::sets(&[(3, 0.0, 10.0), (1, 5.0, 20.0), (3, 8.0, 12.0)], 9);
    assert_eq!(list, [(vec![1], 8.0), (vec![1, 3], 7.0), (vec![3], 5.0)]);
    assert_eq!(network::sets(&[(3, 0.0, 10.0), (1, 5.0, 20.0)], 1).len(), 1);
}

#[test]
fn a_season_is_the_same_twice_and_a_state_survives_a_save() {
    let p = country();
    let closed = [(12, Damage::Flood, 3.0, 50.0)];
    let run = |s: &mut State, n: i32| {
        let mut x = input(2025 + n / 4, n as u32 % 4);
        x.closed = &closed;
        p.season(s, &x)
    };
    let mut a = State::default();
    (0..6).for_each(|n| {
        run(&mut a, n);
    });
    let text = rmp_serde::to_vec_named(&a).unwrap();
    let mut b: State = rmp_serde::from_slice(&text).unwrap();
    assert_eq!(a, b);
    for n in 6..12 {
        assert_eq!(run(&mut a, n), run(&mut b, n));
    }
    assert_eq!(a, b);
    // Another stream changes the faults and nothing else.
    b.reseed(77);
    let (x, y) = (run(&mut a, 12), run(&mut b, 12));
    assert_eq!((x.trips, x.closure_hours), (y.trips, y.closure_hours));
}

#[test]
fn bad_rules_are_refused() {
    let bad = |from: &str, to: &str| {
        assert!(RULES.contains(from));
        rules::parse(&RULES.replacen(from, to, 1)).unwrap_err()
    };
    assert!(bad("rounds = { value = 3", "rounds = { value = 0").contains("rounds"));
    assert!(
        bad(
            "hours = { value = [0.1, 0.3,",
            "hours = { value = [30.0, 0.3,"
        )
        .contains("hours")
    );
    assert!(bad("[supply]", "[supplies]").contains("passengers.toml"));
}

#[test]
fn the_change_against_the_year_before_has_all_its_causes() {
    let mut p = country();
    p.history = vec![(2025.0, [1.0; 3]), (2027.0, [1.3, 1.1, 1.2])];
    let mut s = State::default();
    assert!(p.lines_view(&s).is_empty());
    let mut last = Vec::new();
    for n in 0..8 {
        let more = 1.0 + 0.01 * f64::from(n);
        let people = |_: u32| more;
        let mut x = input(2025 + n / 4, n as u32 % 4);
        (x.people, x.jobs, x.income) = (&people, &people, more);
        assert_eq!(p.change(&s, x.year, x.season).is_some(), n > 4);
        last.push(p.season(&mut s, &x));
    }
    let c = p.change(&s, 2026, 3).unwrap();
    assert_eq!((c.now, c.before), (last[7].km, last[3].km));
    assert_eq!(
        (c.trips_now, c.trips_before),
        (last[7].trips, last[3].trips)
    );
    let parts = [c.people_and_jobs, c.income, c.prices, c.trains, c.lines];
    for m in 0..3 {
        let sum: f64 = parts.iter().map(|x| x[m]).sum();
        assert!(close(c.before[m] + sum, c.now[m]));
        assert!(c.people_and_jobs[m] > 0.0 && c.income[m] > 0.0);
    }
    // Dearer fuel, and more trains.
    assert!(c.prices[CAR] < 0.0 && c.trains[TRAIN] > 0.0);

    let v = p.lines_view(&s);
    assert_eq!(v.len(), p.network.lines.len());
    let l = v[0];
    assert!(l.open && l.share > 0.0 && l.persons == s.load[0]);
    assert!(l.condition > 0.0 && l.hours > 0.0);
}
