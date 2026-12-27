//! The tests of the state tickets that need no unseen figure (`docs/research/klimaticket.md`, section 12.4: S3 and S5 to S10).
//!
//! ```text
//! cargo run --release -p upstream-game --example economy2_state_tickets -- TRANSPORT [SPREAD]
//! ```
//! TRANSPORT: the folder `transport/` of a package with the tables of `pipeline/passenger_tables.py`. SPREAD replaces the fitted spread.

use std::path::Path;

use upstream_game::economy2::passengers::rules::{self, PassengerRules};
use upstream_game::economy2::passengers::state_tickets::{Area, StateTicketReport};
use upstream_game::economy2::passengers::{Input, Passengers, Report, State};
use upstream_game::economy2::transport::graph::Graph;
use upstream_game::economy2::transport::rules as transport_rules;

type Result<T> = std::result::Result<T, String>;
/// Price of a state (code) by year and season.
type Laws<'a> = &'a dyn Fn(&Area, i32, u32) -> Option<f64>;

fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn load(dir: &Path, lag: bool, set: &dyn Fn(&mut PassengerRules)) -> Result<Passengers> {
    let common = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions/common");
    let links = transport_rules::parse(&read(&common.join("transport.toml"))?)?;
    let mut r = rules::parse(&read(&common.join("passengers.toml"))?)?;
    if !lag {
        r.demand.adjust_per_year.value = 1.0 - 1e-12;
    }
    set(&mut r);
    let (nodes, lines) = (read(&dir.join("nodes.csv"))?, read(&dir.join("links.csv"))?);
    Passengers::load(dir, &Graph::parse(&nodes, &lines, &links)?, r)
}

/// Seasons of these years at the people and income of the base year.
fn drive(
    p: &Passengers,
    (from, to): (i32, i32),
    national: &dyn Fn(i32, u32) -> Option<f64>,
    laws: Laws,
) -> Vec<Vec<Report>> {
    let areas: &[Area] = p.state_tickets.as_ref().map_or(&[], |t| &t.areas);
    let mut s = State::default();
    let mut season = |year: i32, season: u32| {
        let law = |code: u32| {
            let area = areas.iter().find(|a| a.state == code);
            area.and_then(|a| laws(a, year, season))
        };
        let x = Input {
            year,
            season,
            number: 4 * (year - from) + season as i32,
            seed: 1,
            people: &|_| 1.0,
            jobs: &|_| 1.0,
            income: 1.0,
            gdp: 1.0,
            closed: &[],
            slow: &[],
            warming_k: 0.0,
            ticket: national(year, season),
            state_ticket: &law,
        };
        p.season(&mut s, &x)
    };
    (from..=to)
        .map(|y| (0..4).map(|n| season(y, n)).collect())
        .collect()
}

fn verdict(ok: bool) -> &'static str {
    if ok { "passed" } else { "FAILED" }
}

fn percent(a: f64, b: f64) -> f64 {
    100.0 * (a / b - 1.0)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, spread) = match &args[..] {
        [dir] => (Path::new(dir), None),
        [dir, s] => (
            Path::new(dir),
            Some(s.parse::<f64>().map_err(|e| e.to_string())?),
        ),
        _ => return Err("usage: economy2_state_tickets TRANSPORT [SPREAD]".into()),
    };
    let on = |r: &mut PassengerRules| {
        r.tickets.enabled = true;
        r.state_tickets.enabled = true;
        if let Some(s) = spread {
            r.state_tickets.spread.value = s;
        }
    };
    let p = load(dir, true, &on)?;
    let fast = load(dir, false, &on)?;
    let off = load(dir, true, &|_| ())?;
    let states = p.state_tickets.as_ref().ok_or("no state tickets")?;
    let t = p.tickets.as_ref().ok_or("no national ticket")?;
    let s = states.rules.spread.get();
    let adults: f64 = t.rules.adults.value.iter().sum();
    let national = |y: i32, n: u32| t.recorded(y, n);
    let none = |_: i32, _: u32| None;
    let recorded = |a: &Area, y: i32, n: u32| a.recorded(y, n);
    let never = |_: &Area, _: i32, _: u32| None;
    let of = |r: &Report, code: u32| -> StateTicketReport {
        let row = r.state_tickets.iter().find(|x| x.state == code);
        row.expect("a row for the state").clone()
    };
    let km = |y: &[Report], m: usize| y.iter().map(|r| r.km[m]).sum::<f64>();
    println!("spread {s}");

    // S3: the state with the first recorded law, from 27.55 to 46.63 % of the adults, without a national ticket.
    let first = states.areas.iter().min_by_key(|a| a.record[0].0).unwrap();
    let after = first.price_for(s, 0.4663);
    let before = after * 0.2941f64.exp();
    let at = first.recorded(2024, 3);
    let one = |eur: f64| {
        let law = move |a: &Area, _: i32, _: u32| {
            if a.state == first.state {
                Some(eur)
            } else {
                a.before
            }
        };
        let x = drive(&fast, (2024, 2029), &none, &law);
        x[5].iter().map(|r| r.trips[2]).sum::<f64>()
    };
    let inside = fast.matrix.cells.iter().filter(|c| {
        let (a, b) = fast.matrix.pairs[c.pair];
        a == b && c.area.map(|i| states.areas[usize::from(i)].state) == Some(first.state)
    });
    let base: f64 = inside.map(|c| c.trips[2]).sum::<f64>() * 364.0 / 1e6;
    let (low, high, now) = (one(before), one(after), one(at.unwrap()));
    let gain = 100.0 * (high - low) / (base - (now - low));
    println!(
        "S3 state {}: price {before:.0} to {after:.0} EUR, passengers {gain:+.2} % (record -2.4 to +5.6): {}",
        first.state,
        verdict((-2.4..=5.6).contains(&gain))
    );

    let x = drive(&p, (2024, 2024), &national, &recorded);
    let y = drive(&off, (2024, 2024), &none, &never);
    let d = [0, 1, 2].map(|m| percent(km(&x[0], m), km(&y[0], m)));
    println!(
        "S5 year 2024 against the base year, car railway other: {d:+.3?} % (0.1): {}",
        verdict(d.iter().all(|x| x.abs() <= 0.1))
    );

    let mut good = true;
    let game = drive(&p, (2012, 2040), &national, &recorded);
    for (i, a) in game.iter().enumerate() {
        for area in &states.areas {
            for (n, report) in a.iter().enumerate() {
                let x = of(report, area.state);
                let people = area.people * adults;
                let all = x.holders + x.national;
                good &= all <= people * (1.0 + 1e-9);
                if x.national < area.reached * people {
                    // Who has the national ticket needs no other: of the rest as many want the one of the state as without it.
                    let law = area.wanted(s, area.recorded(2012 + i as i32, n as u32));
                    if i == 28 {
                        let both = x.national * law / area.reached;
                        good &= all <= (people * law + x.national - both) * (1.0 + 1e-3);
                    }
                }
            }
        }
    }
    println!(
        "S6 no double counting, 2012 to 2040, all states: {}",
        verdict(good)
    );

    let mut line = String::new();
    let mut good = true;
    for area in &states.areas {
        let price = area.recorded(2024, 3);
        let kept = |a: &Area, _: i32, _: u32| (a.state == area.state).then_some(price).flatten();
        let short = |a: &Area, y: i32, _: u32| {
            (a.state == area.state && y < 2027)
                .then_some(price)
                .flatten()
        };
        let run = |law: Laws| drive(&p, (2024, 2037), &none, law);
        let (a, b, c) = (run(&kept), run(&short), run(&never));
        let public = |x: &[Vec<Report>], y: usize| km(&x[y], 1) + km(&x[y], 2);
        let gain = public(&a, 13) - public(&c, 13);
        let rest = percent(public(&b, 13), public(&c, 13));
        let falls = public(&b, 4) < public(&a, 4);
        good &= falls && gain > 0.0 && rest.abs() <= 0.5;
        line += &format!(" {}: {gain:+.3} bn, rest {rest:+.4} %;", area.state);
    }
    println!(
        "S7 law kept against none, public transport of the country in 2037, and ten years after a repeal:{line} {}",
        verdict(good)
    );

    let mut good = true;
    for area in &states.areas {
        let price = area.recorded(2024, 3);
        let from = |start: i32| {
            let law = move |a: &Area, y: i32, _: u32| {
                (a.state == area.state && y >= start)
                    .then_some(price)
                    .flatten()
            };
            let x = drive(&p, (2010, 2028), &none, &law);
            let own = |y: i32| of(&x[(y - 2010) as usize][3], area.state).holders;
            (start..start + 6).map(own).collect::<Vec<_>>()
        };
        let (a, b) = (from(2014), from(2022));
        good &= a.iter().zip(&b).all(|(a, b)| (a / b - 1.0).abs() < 1e-9);
    }
    println!(
        "S8 a law of 2014 and one of 2022 have the same curve: {}",
        verdict(good)
    );

    let mut good = true;
    let mut last = [f64::INFINITY; 2];
    print!("S9 price in all states: holders, thousand; public transport against no law, settled:");
    let without = drive(&fast, (2024, 2027), &none, &never);
    for eur in (0..=2500).step_by(125) {
        let x = drive(&fast, (2024, 2027), &none, &|_, _, _| Some(f64::from(eur)));
        let r = &x[3][3];
        let holders: f64 = r.state_tickets.iter().map(|t| t.holders).sum();
        let public = km(&x[3], 1) + km(&x[3], 2);
        let now = [holders, public];
        good &= now
            .iter()
            .zip(last)
            .all(|(a, b)| a.is_finite() && *a <= b + 1e-9);
        last = now;
        if eur % 250 == 0 {
            let other = km(&without[3], 1) + km(&without[3], 2);
            print!(" {eur}: {holders:.0} {:+.1} %;", percent(public, other));
        }
    }
    println!(" {}", verdict(good));

    // S10: tickets at the end of the years (3707/AB and 6816/AB), all of them seen before; people of the base year.
    let known = [
        ([1, 3].as_slice(), 56.615, 85.557),
        (&[2], 10.566, 16.902),
        (&[4], 35.691, 42.522),
        (&[5], 54.792, 64.583),
        (&[6], 83.278, 100.838),
        (&[7], 115.728, 128.977),
        (&[8], 78.765, 83.203),
        (&[9], 793.644, 867.182),
    ];
    let mut misses = 0;
    for (codes, y23, y25) in known {
        let own = |year: usize| {
            let r = &game[year - 2012][3];
            codes.iter().map(|c| of(r, *c).holders).sum::<f64>()
        };
        let d = [percent(own(2023), y23), percent(own(2025), y25)];
        misses += d.iter().filter(|x| x.abs() > 15.0).count();
        println!(
            "S10 state {codes:?}: end of 2023 {:.1} ({:+.1} %), end of 2024 {:.1}, end of 2025 {:.1} ({:+.1} %)",
            own(2023),
            d[0],
            own(2024),
            own(2025),
            d[1]
        );
    }
    println!("S10 within 15 %: {misses} misses: {}", verdict(misses == 0));

    println!("report of 2024, the year, at prices of 2020:");
    let year = &game[12];
    for area in &states.areas {
        let sum = |f: &dyn Fn(&StateTicketReport) -> f64| -> f64 {
            year.iter().map(|r| f(&of(r, area.state))).sum()
        };
        println!(
            "  state {}: revenue {:.1}, lost fares {:.1}, compensation {:.1} MEUR; public transport {:.3} to {:.3} bn, car {:.3} to {:.3} bn",
            area.state,
            sum(&|t| t.revenue),
            sum(&|t| t.lost_fares),
            sum(&|t| t.compensation),
            sum(&|t| t.public_gained[0]),
            sum(&|t| t.public_gained[1]),
            sum(&|t| t.car_avoided[0]),
            sum(&|t| t.car_avoided[1])
        );
    }
    Ok(())
}
