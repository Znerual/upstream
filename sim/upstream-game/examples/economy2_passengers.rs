//! Passenger travel against the record and the prototype (`docs/research/mobility-model.md`), and its run time.
//!
//! ```text
//! cargo run --release -p upstream-game --example economy2_passengers -- experiments TRANSPORT
//! cargo run --release -p upstream-game --example economy2_passengers -- path|prediction TRANSPORT
//! cargo run --release -p upstream-game --example economy2_passengers -- time TRANSPORT
//! cargo run --release -p upstream-game --example economy2_passengers -- history TRANSPORT RECORD
//! cargo run --release -p upstream-game --example economy2_passengers -- counterfactual|tickets|trains|next|holders TRANSPORT RECORD
//! ```
//! TRANSPORT: the folder `transport/` of a package with the tables of `pipeline/passenger_tables.py`. RECORD: a table by year with
//! people and real GDP per head against 2024, and the recorded person-km of car and railway, bn (empty where there is no record).
//! The file `states.csv` beside RECORD holds people and jobs by year and state against 2024; without it all states have the people of the country.

use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

use upstream_game::economy2::passengers::condition::Damage;
use upstream_game::economy2::passengers::rules::PassengerRules;
use upstream_game::economy2::passengers::tickets::TicketReport;
use upstream_game::economy2::passengers::{Input, Passengers, Report, State, rules};
use upstream_game::economy2::transport::graph::Graph;
use upstream_game::economy2::transport::rules as transport_rules;

type Result<T> = std::result::Result<T, String>;

fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The tables; with `lag` false people know new times and prices at once, as in the prototype.
fn load(dir: &Path, lag: bool) -> Result<Passengers> {
    load_with(dir, lag, &|_| ())
}

fn load_with(dir: &Path, lag: bool, set: &dyn Fn(&mut PassengerRules)) -> Result<Passengers> {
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

/// People and jobs by year and state against the base year, once read ([`read_states`]).
static STATES: OnceLock<HashMap<(i32, u32), [f64; 2]>> = OnceLock::new();

/// Reads `states.csv` beside the record, where there is one.
fn read_states(record: &Path) -> Result<()> {
    let path = record.with_file_name("states.csv");
    if !path.exists() {
        return Ok(());
    }
    let mut table = HashMap::new();
    for l in read(&path)?.lines().skip(1) {
        let v: Vec<f64> = l.split(',').filter_map(|x| x.parse().ok()).collect();
        let [year, state, people, jobs] = v[..] else {
            return Err(format!("states.csv: {l:?}"));
        };
        table.insert((year as i32, state as u32), [people, jobs]);
    }
    STATES
        .set(table)
        .map_err(|_| "states.csv read twice".into())
}

/// People (0) or jobs (1) of a state in a year; `all`: people of the country, for states without a row.
fn in_state(year: i32, state: u32, what: usize, all: f64) -> f64 {
    let row = STATES.get().and_then(|t| t.get(&(year, state)));
    row.map_or(all, |r| r[what])
}

struct Year {
    year: i32,
    people: f64,
    income: f64,
}

/// People and real GDP per head against 2024 (Eurostat demo_gind and nama_10_pc).
const YEARS: [Year; 9] = [
    Year {
        year: 2012,
        people: 0.9185,
        income: 0.9569,
    },
    Year {
        year: 2013,
        people: 0.9239,
        income: 0.9488,
    },
    Year {
        year: 2014,
        people: 0.9312,
        income: 0.9485,
    },
    Year {
        year: 2015,
        people: 0.9417,
        income: 0.9513,
    },
    Year {
        year: 2016,
        people: 0.9519,
        income: 0.9592,
    },
    Year {
        year: 2019,
        people: 0.9675,
        income: 1.0071,
    },
    Year {
        year: 2023,
        people: 0.9950,
        income: 1.0081,
    },
    Year {
        year: 2024,
        people: 1.0,
        income: 1.0,
    },
    Year {
        year: 2026,
        people: 1.0031,
        income: 1.0038,
    },
];

/// Seasons `0..seasons` of one year over and over, the last report and the state.
fn run(
    p: &Passengers,
    y: &Year,
    seasons: i32,
    closed: &[(usize, Damage, f64, f64)],
) -> (Report, State) {
    let mut s = State::default();
    let mut r = Report::default();
    let people = |_: u32| y.people;
    for n in 0..seasons {
        r = p.season(
            &mut s,
            &Input {
                year: y.year,
                season: n as u32 % 4,
                number: n,
                seed: 1,
                people: &people,
                jobs: &people,
                income: y.income,
                gdp: y.people * y.income,
                closed,
                slow: &[],
                warming_k: 0.0,
                ticket: None,
                state_ticket: &|_| None,
            },
        );
    }
    (r, s)
}

fn experiments(dir: &Path) -> Result<()> {
    let p = load(dir, false)?;
    let year = |y: i32| YEARS.iter().find(|x| x.year == y).unwrap();
    // The state after some rounds of ways and loaded times.
    let settled = |p: &Passengers, y: i32| run(p, year(y), 24, &[]);
    let at = |p: &Passengers, id: &str| {
        let lines = &p.network.lines;
        lines
            .iter()
            .position(|l| l.id == id)
            .ok_or(format!("no line {id}"))
    };
    let base = settled(&p, 2024).0;
    println!(
        "base year, bn person-km a year: car {:.1}, railway {:.1}, other {:.1}",
        4.0 * base.km[0] * 365.0 / 364.0,
        4.0 * base.km[1] * 365.0 / 364.0,
        4.0 * base.km[2] * 365.0 / 364.0
    );

    let i = at(&p, "road:LAN-BLU")?;
    let before = settled(&p, 2024).1.load[i];
    let mut longer = load(dir, false)?;
    longer.network.lines[i].hours += 0.25;
    let after = settled(&longer, 2024).1.load[i];
    let share = p.base_load[i] / before;
    println!(
        "E1 Arlberg tunnel closed: {:+.1} % of all persons (record -17.9 points); the matrix holds {:.0} % of them and loses {:+.1} % (prototype -15.9)",
        100.0 * (after / before - 1.0),
        100.0 * share,
        100.0 * (after / before - 1.0) / share
    );

    let car = |y| settled(&p, y).0.km[0];
    let first = car(2012);
    for y in [2014, 2016] {
        let record = if y == 2014 { 3.3 } else { 8.5 };
        println!(
            "E2 car-km {y} against 2012: {:+.1} % (record {record:+.1})",
            100.0 * (car(y) / first - 1.0)
        );
    }
    let rail = |y| settled(&p, y).0.km[1];
    // The tables are interpolated between the middles of the years, so an autumn holds a part of the next year.
    let whole = |y: i32| -> Result<f64> {
        let mut p = load(dir, false)?;
        p.history.retain(|h| h.0 == f64::from(y));
        Ok(settled(&p, y).0.km[1])
    };
    println!(
        "E3 railway-km 2023 against 2019: whole years {:+.1} %, autumn to autumn {:+.1} % (record +9.0, prototype +11.2); failed when it was tested (klimaticket.md, section 9)",
        100.0 * (whole(2023)? / whole(2019)? - 1.0),
        100.0 * (rail(2023) / rail(2019) - 1.0)
    );

    let k = at(&p, "rail:WOB-GRZ:koralm")?;
    println!(
        "E4 Koralm railway, passengers a day after full adjustment: {:.0} (record 7,000, later 10,000; prototype 16,900)",
        settled(&p, 2026).1.load[k]
    );
    // As the game plays it: the way of 2025 known, then the seasons after the opening.
    let p = load(dir, true)?;
    let (mut s, people) = (run(&p, year(2024), 4, &[]).1, |_: u32| 1.0);
    print!("   with the delay of the game, by season after the opening:");
    for n in 0..12 {
        let x = Input {
            year: 2026 + n / 4,
            season: n as u32 % 4,
            number: 8 + n,
            seed: 1,
            people: &people,
            jobs: &people,
            income: 1.0,
            gdp: 1.0,
            closed: &[],
            slow: &[],
            warming_k: 0.0,
            ticket: None,
            state_ticket: &|_| None,
        };
        p.season(&mut s, &x);
        print!(" {:.0}", s.load[k]);
    }
    println!();
    Ok(())
}

/// A calm path to 2100 with the people constant and income growing by 1 % a year.
fn path(dir: &Path) -> Result<()> {
    let p = load(dir, true)?;
    let (mut s, one) = (State::default(), |_: u32| 1.0);
    println!(
        "year  car railway other bn km  cars bn km  congestion M h  fullest road, railway  goods trains without path  condition"
    );
    for n in 0..4 * 77 {
        let year = 2024 + n / 4;
        let income = 1.01f64.powf(f64::from(n) / 4.0);
        let x = Input {
            year,
            season: n as u32 % 4,
            number: n,
            seed: 1,
            people: &one,
            jobs: &one,
            income,
            gdp: income,
            closed: &[],
            slow: &[],
            warming_k: 0.0,
            ticket: None,
            state_ticket: &|_| None,
        };
        let r = p.season(&mut s, &x);
        if n % 40 == 0 {
            let [road, rail] = &r.fullest;
            println!(
                "{year} {:6.1} {:5.1} {:5.1} {:8.1} {:8.2}  {} {:.2}  {} {:.2}  {:.1}  {:?}",
                4.0 * r.km[0],
                4.0 * r.km[1],
                4.0 * r.km[2],
                4.0 * r.vehicle_km,
                r.congestion_hours,
                road.0,
                road.1,
                rail.0,
                rail.1,
                r.freight_without_path,
                r.condition.map(|c| (100.0 * c).round() / 100.0)
            );
        }
    }
    Ok(())
}

/// Travel with the recorded people, income, prices and trains, all together and with one term alone, against the recorded person-km.
fn history(dir: &Path, record: &Path) -> Result<()> {
    let text = read(record)?;
    let number = |x: &str| x.parse::<f64>().ok();
    let rows: Vec<Vec<Option<f64>>> = text
        .lines()
        .skip(1)
        .map(|l| l.split(',').map(number).collect())
        .collect();
    let play = |terms: [bool; 6]| -> Result<Vec<[f64; 2]>> {
        let mut p = load(dir, true)?;
        for h in &mut p.history {
            for k in (0..3).filter(|k| !terms[2 + k]) {
                h.1[k] = 1.0;
            }
        }
        if !terms[5] {
            p.network.lines.iter_mut().for_each(|l| l.opens = None);
        }
        let mut s = State::default();
        let mut out = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let of = |k: usize| row[k].unwrap_or(1.0);
            let people = if terms[0] { of(1) } else { 1.0 };
            let income = if terms[1] { of(2) } else { 1.0 };
            let year = of(0) as i32;
            let by = |state: u32, what: usize| match terms[0] {
                true => in_state(year, state, what, people),
                false => 1.0,
            };
            let (persons, jobs) = (|s: u32| by(s, 0), |s: u32| by(s, 1));
            let mut km = [0.0; 2];
            for season in 0..4 {
                let n = 4 * i as i32 + season as i32;
                let x = Input {
                    year,
                    season,
                    number: n,
                    seed: 1,
                    people: &persons,
                    jobs: &jobs,
                    income,
                    gdp: people * income,
                    closed: &[],
                    slow: &[],
                    warming_k: 0.0,
                    ticket: None,
                    state_ticket: &|_| None,
                };
                let r = p.season(&mut s, &x);
                (0..2).for_each(|m| km[m] += r.km[m] * 365.0 / 364.0);
            }
            out.push(km);
        }
        Ok(out)
    };
    let all = play([true; 6])?;
    println!("year  car: model record  railway: model record");
    for (row, m) in rows.iter().zip(&all) {
        let show = |x: Option<f64>| x.map_or("     -".into(), |x| format!("{x:6.1}"));
        println!(
            "{:.0} {:6.1} {}   {:6.1} {}",
            row[0].unwrap_or(0.0),
            m[0],
            show(row[4]),
            m[1],
            show(row[5])
        );
    }
    let at = |y: i32| rows.iter().position(|r| r[0] == Some(f64::from(y)));
    let spans = [
        (0, 1996, 2007),
        (0, 2012, 2017),
        (0, 2017, 2024),
        (1, 2004, 2007),
        (1, 2008, 2015),
        (1, 2015, 2019),
        (1, 2019, 2024),
    ];
    let growth = |x: &[[f64; 2]], m: usize, a: i32, b: i32| {
        100.0 * (x[at(b).unwrap()][m] / x[at(a).unwrap()][m] - 1.0)
    };
    print!("growth, %              ");
    spans
        .iter()
        .for_each(|(m, a, b)| print!(" {} {a}-{b}", ["car", "rail"][*m]));
    println!();
    print!("record                 ");
    for (m, a, b) in spans {
        let of = |y: i32| rows[at(y).unwrap()][4 + m].unwrap();
        print!(" {:13.1}", 100.0 * (of(b) / of(a) - 1.0));
    }
    println!();
    let names = [
        "people",
        "income",
        "fuel price",
        "fares",
        "trains",
        "opened lines",
    ];
    let line = |name: &str, x: &[[f64; 2]]| {
        print!("{name:23}");
        spans
            .iter()
            .for_each(|(m, a, b)| print!(" {:13.1}", growth(x, *m, *a, *b)));
        println!();
    };
    line("model", &all);
    for (k, name) in names.iter().enumerate() {
        line(
            &format!("  only {name}"),
            &play(std::array::from_fn(|i| i == k))?,
        );
    }
    Ok(())
}

/// After-effect of the pandemic for 2022, 2023 and 2024: quartiles over the donor countries against their median, which `history.csv` holds
/// (`docs/research/klimaticket.md`, section 16.5).
const AFTER: [[f64; 2]; 3] = [
    [0.801 / 0.847, 0.927 / 0.847],
    [0.883 / 0.909, 0.947 / 0.909],
    [0.918 / 0.940, 0.976 / 0.940],
];
/// Elasticity of railway travel to the train-km with its interval (the same section).
const TRAINS: [f64; 3] = [0.525, 0.37, 0.68];
/// Growth of the railway person-km from 2019: Eurostat (all railways) and the regulator (none for 2022).
const RECORD: [[f64; 2]; 3] = [[0.0, 0.0], [8.9, 9.0], [12.0, 12.0]];
/// Elasticity of car-km to the fuel price and part of the train-km elasticity that comes from waiting, both of the model.
const FUEL: f64 = 0.23;
const WAITING: f64 = 0.08;

/// The effect of the tickets as the record over a run without them, with the bounds of the protocol (section 10.3).
fn counterfactual(dir: &Path, record: &Path) -> Result<()> {
    let text = read(record)?;
    let rows: Vec<Vec<Option<f64>>> = text
        .lines()
        .skip(1)
        .map(|l| l.split(',').map(|x| x.parse().ok()).collect())
        .collect();
    let of = |y: i32, k: usize| {
        let row = rows.iter().find(|r| r[0] == Some(f64::from(y)));
        row.and_then(|r| r[k])
            .ok_or(format!("no value for {y} in the record"))
    };
    // Railway person-km by year from 1996 with the delay of the game, or settled.
    let play = |trains: f64, fuel: f64, fare: f64, income: f64, lag: bool| -> Result<Vec<f64>> {
        let mut p = load(dir, true)?;
        p.rules.demand.service.value = trains - WAITING;
        p.rules.demand.income.value[2] = income;
        let ordinary = p.history.iter().find(|h| h.0 == 2021.0).ok_or("no 2021")?.1[1];
        for h in &mut p.history {
            h.1[0] = h.1[0].powf(fuel / FUEL);
            if h.0 > 2021.0 {
                h.1[1] = ordinary * fare;
            }
        }
        if !lag {
            p.rules.demand.adjust_per_year.value = 1.0 - 1e-12;
        }
        let mut out = Vec::new();
        let mut s = State::default();
        let years: Vec<i32> = if lag {
            (1996..=2024).collect()
        } else {
            vec![2019, 2022, 2023, 2024]
        };
        for (i, y) in years.into_iter().enumerate() {
            let (people, income) = (of(y, 1)?, of(y, 2)?);
            let persons = |s: u32| in_state(y, s, 0, people);
            let jobs = |s: u32| in_state(y, s, 1, people);
            // Settled: the values of this year alone.
            let all = p.history.clone();
            p.history.retain(|h| lag || h.0 == f64::from(y));
            let mut km = 0.0;
            for n in 0..if lag { 4 } else { 24 } {
                let x = Input {
                    year: y,
                    season: n % 4,
                    number: 24 * i as i32 + n as i32,
                    seed: 1,
                    people: &persons,
                    jobs: &jobs,
                    income,
                    gdp: people * income,
                    closed: &[],
                    slow: &[],
                    warming_k: 0.0,
                    ticket: None,
                    state_ticket: &|_| None,
                };
                let r = p.season(&mut s, &x);
                km += if lag || n >= 20 { r.km[1] } else { 0.0 };
            }
            p.history = all;
            if [2019, 2022, 2023, 2024].contains(&y) {
                out.push(km);
            }
        }
        Ok(out)
    };
    let eurostat = |y: i32| Ok::<f64, String>(of(y, 5)? / of(2019, 5)?);
    for lag in [true, false] {
        println!(
            "{}",
            if lag {
                "with the delay of the game"
            } else {
                "settled"
            }
        );
        let middle = play(TRAINS[0], FUEL, 1.0, 0.8, lag)?;
        let mut ends = Vec::new();
        for trains in [TRAINS[1], TRAINS[2]] {
            for fuel in [0.1, 0.3] {
                for fare in [0.95, 1.05] {
                    for income in [0.35, 1.0] {
                        ends.push(play(trains, fuel, fare, income, lag)?);
                    }
                }
            }
        }
        for (i, y) in [2022, 2023, 2024].into_iter().enumerate() {
            let n = f64::from(y - 2019);
            let records: Vec<f64> = match i {
                0 => vec![eurostat(y)?],
                _ => RECORD[i].iter().map(|x| 1.0 + x / 100.0).collect(),
            };
            let mean = records.iter().sum::<f64>() / records.len() as f64;
            let growth = |m: &[f64]| m[i + 1] / m[0];
            let of_all = |g: f64, a: f64, err: f64, r: f64| 100.0 * (r / (g * a * err) - 1.0);
            let mid = of_all(growth(&middle), 1.0, 1.0, mean);
            let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
            for m in &ends {
                (least, most) = (least.min(growth(m)), most.max(growth(m)));
                for a in AFTER[i] {
                    for err in [1.0 - 0.007 * n, 1.0 + 0.007 * n] {
                        for r in &records {
                            let x = of_all(growth(m), a, err, *r);
                            (low, high) = (low.min(x), high.max(x));
                        }
                    }
                }
            }
            println!(
                "{y}: record {:+.1} %; model without tickets {:+.1} % [{:+.1}, {:+.1}]; effect {mid:+.1} % [{low:+.1}, {high:+.1}]",
                100.0 * (mean - 1.0),
                100.0 * (growth(&middle) - 1.0),
                100.0 * (least - 1.0),
                100.0 * (most - 1.0)
            );
        }
    }
    Ok(())
}

/// Year, people and income against 2024.
type Inputs = Vec<(i32, f64, f64)>;
/// Price of the ticket by year and season.
type Law<'a> = &'a dyn Fn(i32, u32) -> Option<f64>;

/// Reports of the seasons of these years; the last inputs hold after their end.
fn drive(p: &Passengers, inputs: &Inputs, span: (i32, i32), law: Law) -> Vec<Vec<Report>> {
    drive_with(p, inputs, span, law, false)
}

/// [`drive`], and with `states` the recorded tickets of the states too.
fn drive_with(
    p: &Passengers,
    inputs: &Inputs,
    (from, to): (i32, i32),
    law: Law,
    states: bool,
) -> Vec<Vec<Report>> {
    let mut s = State::default();
    let year = |year: i32| {
        let row = inputs.iter().rev().find(|r| r.0 <= year);
        let (at, people, income) = *row.unwrap_or(&inputs[0]);
        let persons = move |s: u32| in_state(at, s, 0, people);
        let jobs = move |s: u32| in_state(at, s, 1, people);
        let mut season = |season: u32| {
            let x = Input {
                year,
                season,
                number: 4 * (year - from) + season as i32,
                seed: 1,
                people: &persons,
                jobs: &jobs,
                income,
                gdp: people * income,
                closed: &[],
                slow: &[],
                warming_k: 0.0,
                ticket: law(year, season),
                state_ticket: &|code| {
                    let all = p.state_tickets.as_ref().filter(|_| states)?;
                    let area = all.areas.iter().find(|a| a.state == code)?;
                    area.recorded(year, season)
                },
            };
            p.season(&mut s, &x)
        };
        (0..4).map(&mut season).collect()
    };
    (from..=to).map(year).collect()
}

/// The tests T1 and T2 of the national ticket (`docs/research/klimaticket.md`, sections 6 and 10.7).
fn tickets(dir: &Path, record: &Path) -> Result<()> {
    let text = read(record)?;
    let number = |l: &str, k: usize| l.split(',').nth(k).and_then(|x| x.parse::<f64>().ok());
    let inputs: Inputs = text
        .lines()
        .skip(1)
        .filter_map(|l| Some((number(l, 0)? as i32, number(l, 1)?, number(l, 2)?)))
        .collect();
    let on = |r: &mut PassengerRules| r.tickets.enabled = true;
    let p = load_with(dir, true, &on)?;
    let t = p.tickets.as_ref().ok_or("no ticket")?.clone();
    let law = |y: i32, s: u32| t.recorded(y, s);
    let never = |_: i32, _: u32| None;
    // Bn person-km of a year by mode, and holders in its mean, thousand.
    let km = |y: &[Report], m: usize| y.iter().map(|r| r.km[m]).sum::<f64>();
    let of = |y: &[Report], f: &dyn Fn(&TicketReport) -> f64| -> f64 {
        y.iter()
            .filter_map(|r| r.tickets.as_ref())
            .map(f)
            .sum::<f64>()
    };
    let holders = |y: &[Report]| of(y, &|t| t.holders[0] + t.holders[1]) / 4.0;
    let percent = |a: f64, b: f64| 100.0 * (a / b - 1.0);
    let verdict = |ok: bool| if ok { "passed" } else { "FAILED" };

    let settled = load_with(dir, false, &on)?;
    let one = vec![(2024, 1.0, 1.0)];
    let fixed = t.recorded(2024, 0);
    let (with, without) = (
        drive(&settled, &one, (2024, 2030), &|_, _| fixed),
        drive(&settled, &one, (2024, 2030), &never),
    );
    let last = |x: &[Vec<Report>], m| km(&x[6], m);
    let effect = percent(last(&with, 1), last(&without, 1));
    println!(
        "effect of the ticket of 2024, settled: railway {effect:+.2} %, car {:+.2} %, other {:+.2} %",
        percent(last(&with, 0), last(&without, 0)),
        percent(last(&with, 2), last(&without, 2))
    );
    let r = &t.rules;
    println!(
        "inside the range {:?} of the record: {}",
        r.effect.value,
        verdict(100.0 * r.effect.value[0] <= effect && effect <= 100.0 * r.effect.value[1])
    );

    let base = drive(&load(dir, true)?, &one, (2024, 2024), &never);
    let same = drive(&p, &one, (2024, 2024), &law);
    let off = [0, 1, 2].map(|m| percent(km(&same[0], m), km(&base[0], m)));
    println!(
        "T1a 2024 with the ticket against the base year, car railway other: {off:+.3?} % (0.1): {}",
        verdict(off.iter().all(|x| x.abs() <= 0.1))
    );
    let game = drive(&p, &inputs, (2023, 2028), &law);
    let growth = percent(km(&game[1], 1), km(&game[0], 1));
    println!(
        "T1b railway 2023 to 2024: {growth:+.1} % (record +2.8, within 2 points): {}",
        verdict((growth - 2.8).abs() <= 2.0)
    );
    let near = |x: f64, y: f64, part: f64| (x / y - 1.0).abs() <= part;
    let own = holders(&game[0]);
    println!(
        "T1c holders 2023: {own:.1} thousand (232.4, 15 %): {}",
        verdict(near(own, 232.4, 0.15))
    );
    let rail = of(&game[0], &|t| t.km[0]);
    println!(
        "    their railway km 2023: {rail:.2} bn (2.76, 20 %): {}",
        verdict(near(rail, 2.76, 0.2))
    );
    let level = r.prices.get();
    let new = 100.0 * (1.0 - of(&game[0], &|t| t.lost_fares) / of(&game[0], &|t| t.compensation));
    println!(
        "    part of the holders' km that is new, 2023: {new:.0} % (survey 30, 20 to 40): {}",
        verdict((20.0..=40.0).contains(&new))
    );
    let expense = of(&game[1], &|t| t.compensation + t.sales) * level;
    let revenue = of(&game[1], &|t| t.revenue) * level;
    println!(
        "    expense 2024: {expense:.0} MEUR (426, 20 %): {}; revenue {revenue:.0} MEUR (244, 20 %): {}; ordinary fares lost {:.0} MEUR",
        verdict(near(expense, 426.0, 0.2)),
        verdict(near(revenue, 244.0, 0.2)),
        of(&game[1], &|t| t.lost_fares) * level
    );
    let long = drive(&p, &inputs, (1996, 2024), &law);
    let at = |y: i32| &long[(y - 1996) as usize];
    for (i, y) in [(1, 2023), (2, 2024)] {
        let g = km(at(y), 1) / km(at(2019), 1);
        let (low, high) = (percent(g * AFTER[i][0], 1.0), percent(g * AFTER[i][1], 1.0));
        let [x, z] = RECORD[i];
        println!(
            "T1d railway 2019 to {y}: {:+.1} % [{low:+.1}, {high:+.1}] (record {z:+.1} to {x:+.1}, inside and the middle within 5 points): {}",
            percent(g, 1.0),
            verdict(low <= z && x <= high && (percent(g, 1.0) - 0.5 * (x + z)).abs() <= 5.0)
        );
    }

    let repealed = drive(&p, &inputs, (2023, 2028), &|y, s| {
        law(y, s).filter(|_| y < 2024)
    });
    let price = t.recorded(2028, 0);
    let (a, b) = (
        drive(&settled, &one, (2028, 2028), &|_, _| price),
        drive(&settled, &one, (2028, 2028), &never),
    );
    let own = percent(km(&a[0], 1), km(&b[0], 1));
    let lost = percent(km(&game[5], 1), km(&repealed[5], 1));
    println!(
        "T2a kept against repealed in 2024, railway of 2028: {lost:+.2} % (the settled effect at this price {own:+.2}, within 1 point; range {:?}): {}",
        r.effect.value,
        verdict(
            (lost - own).abs() <= 1.0
                && lost >= 100.0 * r.effect.value[0]
                && lost <= 100.0 * r.effect.value[1]
        )
    );
    let back = drive(&p, &inputs, (2020, 2035), &|y, s| {
        law(y, s).filter(|_| y < 2025)
    });
    let none = drive(&p, &inputs, (2020, 2035), &never);
    let rest = percent(km(&back[15], 1), km(&none[15], 1));
    println!(
        "T2b introduced and repealed in 2025 against never, railway of 2035: {rest:+.3} % (0.5): {}",
        verdict(rest.abs() <= 0.5)
    );
    let price = Some(r.price.get());
    let from = |start: i32| {
        drive(&p, &one, (2012, 2028), &move |y, _| {
            price.filter(|_| y >= start)
        })
    };
    let (early, late) = (from(2016), from(2022));
    let curve = |x: &[Vec<Report>], start: i32| -> Vec<f64> {
        (start..start + 6)
            .map(|y| holders(&x[(y - 2012) as usize]))
            .collect()
    };
    let (x, y) = (curve(&early, 2016), curve(&late, 2022));
    println!(
        "T2c holders by year after an introduction in 2016 {x:.1?} and in 2022 {y:.1?}: {}",
        verdict(x.iter().zip(&y).all(|(a, b)| near(*a, *b, 1e-9)))
    );
    let earlier = curve(&from(2013), 2013);
    println!(
        "    since round 5 the second one follows its count; two introductions before the record, 2013 and 2016: {}",
        verdict(earlier.iter().zip(&x).all(|(a, b)| near(*a, *b, 1e-9)))
    );
    let mut last = [f64::INFINITY; 2];
    let mut good = true;
    print!("T2d price: holders, thousand; railway with the ticket against none, settled:");
    for eur in (0..=2500).step_by(125) {
        let x = drive(&settled, &one, (2024, 2027), &|_, _| Some(f64::from(eur)));
        let now = [holders(&x[3]), km(&x[3], 1)];
        let r = x[3][3].tickets.as_ref().unwrap();
        good &= now
            .iter()
            .zip(last)
            .all(|(a, b)| a.is_finite() && *a <= b + 1e-9)
            && r.holders.iter().all(|h| *h >= 0.0);
        last = now;
        if eur % 250 == 0 {
            print!(
                " {eur}: {:.0} {:+.1} %;",
                now[0],
                percent(now[1], last_of(&without))
            );
        }
    }
    println!(" {}", verdict(good));
    let mut gains = Vec::new();
    for more in [1.0, 1.5] {
        let mut p = load_with(dir, false, &on)?;
        for h in &mut p.history {
            h.1[2] *= more;
        }
        let run = |eur: Option<f64>| drive(&p, &one, (2024, 2027), &|_, _| eur);
        let (x, y) = (run(Some(100.0)), run(None));
        let t = x[3][3].tickets.clone().unwrap();
        gains.push(percent(km(&x[3], 1), km(&y[3], 1)));
        println!(
            "T2e ticket of 100 EUR with {more} times the trains: railway {:+.3} %, lines above 60 % of their seats {}, full {}",
            gains.last().unwrap(),
            t.crowded,
            t.full
        );
    }
    println!(
        "T2e fewer gained without more trains: {}",
        verdict(gains[0] < gains[1])
    );
    Ok(())
}

/// Growth of the railway in the recorded years by the elasticity to the train-km: input of the fit of `service` (section 15.3).
fn trains(dir: &Path, record: &Path) -> Result<()> {
    let text = read(record)?;
    let number = |l: &str, k: usize| l.split(',').nth(k).and_then(|x| x.parse::<f64>().ok());
    let inputs: Inputs = text
        .lines()
        .skip(1)
        .filter_map(|l| Some((number(l, 0)? as i32, number(l, 1)?, number(l, 2)?)))
        .collect();
    for i in 0..=12 {
        let e = 0.2 + 0.1 * f64::from(i);
        let p = load_with(dir, true, &|r: &mut PassengerRules| {
            r.demand.service.value = e - WAITING;
        })?;
        let x = drive(&p, &inputs, (1996, 2024), &|_, _| None);
        let km = |y: i32| x[(y - 1996) as usize].iter().map(|r| r.km[1]).sum::<f64>();
        let g = |a: i32, b: i32| km(b) / km(a);
        println!(
            "{e:.1} {:.4} {:.4} {:.4} {:.4}",
            g(2004, 2007),
            g(2008, 2015),
            g(2015, 2019),
            g(2019, 2024)
        );
    }
    Ok(())
}

/// Railway travel of the holders of the national ticket in 2022 to 2024 with trial constants (daily `c`, long `c`, long part without a gain): km a
/// holder, long share, new share. Input of the fit of section 15.3. The parts come from runs in which only one market has holders.
fn holders(dir: &Path, record: &Path, trial: [f64; 3]) -> Result<()> {
    let text = read(record)?;
    let number = |l: &str, k: usize| l.split(',').nth(k).and_then(|x| x.parse::<f64>().ok());
    let inputs: Inputs = text
        .lines()
        .skip(1)
        .filter_map(|l| Some((number(l, 0)? as i32, number(l, 1)?, number(l, 2)?)))
        .collect();
    let with = |km: [f64; 2]| {
        load_with(dir, true, &move |r: &mut PassengerRules| {
            r.tickets.enabled = true;
            r.tickets.km.value = km;
            r.tickets.switched.value[1] = trial[2];
        })
    };
    let run = |p: &Passengers, law: bool| {
        let t = p.tickets.clone().unwrap();
        drive(p, &inputs, (2019, 2024), &|y, s| {
            t.recorded(y, s).filter(|_| law)
        })
    };
    let (both, long) = (with([trial[0], trial[1]])?, with([-9.0, trial[1]])?);
    let (x, none, only) = (run(&both, true), run(&both, false), run(&long, true));
    for y in [3, 4, 5] {
        let of = |x: &[Vec<Report>], f: &dyn Fn(&TicketReport) -> f64| {
            let t = x[y].iter().filter_map(|r| r.tickets.as_ref());
            t.map(f).sum::<f64>()
        };
        let rail = |x: &[Vec<Report>]| x[y].iter().map(|r| r.km[1]).sum::<f64>();
        let (own, far) = (of(&x, &|t| t.km[0]), of(&only, &|t| t.km[0]));
        let people = of(&x, &|t| t.holders[0] + t.holders[1]) / 4.0;
        println!(
            "{} {:.1} {:.5} {:.5} {:.5} {:.5}",
            2019 + y,
            people,
            own * 1e6 / people,
            far / own,
            (rail(&x) - rail(&none)) / own,
            rail(&x) / rail(&none) - 1.0
        );
    }
    Ok(())
}

/// Railway of 2025 against 2024 and of 2026 against 2025 (prediction, section 16.7) with the recorded inputs and tickets of the country and the states (test R1 of section 15.4).
fn next(dir: &Path, record: &Path) -> Result<()> {
    let text = read(record)?;
    let number = |l: &str, k: usize| l.split(',').nth(k).and_then(|x| x.parse::<f64>().ok());
    let inputs: Inputs = text
        .lines()
        .skip(1)
        .filter_map(|l| Some((number(l, 0)? as i32, number(l, 1)?, number(l, 2)?)))
        .collect();
    let p = load_with(dir, true, &|r: &mut PassengerRules| {
        r.tickets.enabled = true;
        r.state_tickets.enabled = true;
    })?;
    let t = p.tickets.clone().ok_or("no ticket")?;
    for (name, law, states) in [
        ("all tickets", true, true),
        ("national ticket", true, false),
        ("no ticket", false, false),
    ] {
        let x = drive_with(
            &p,
            &inputs,
            (2011, 2026),
            &|y, s| t.recorded(y, s).filter(|_| law),
            states,
        );
        let km = |y: i32| x[(y - 2011) as usize].iter().map(|r| r.km[1]).sum::<f64>();
        println!(
            "{name}: railway 2025 against 2024 {:+.2} %, 2026 against 2025 {:+.2} %",
            100.0 * (km(2025) / km(2024) - 1.0),
            100.0 * (km(2026) / km(2025) - 1.0)
        );
    }
    Ok(())
}

/// Prediction for the unseen test U1 to U3 (`docs/research/klimaticket.md`, sections 7, 10.7 and 11.4): holders by season from summer 2025 on and the
/// railway of the first half of 2026 against 2025 at equal people, income and trains, for the fitted spread of the price and its two ends.
fn prediction(dir: &Path) -> Result<()> {
    // Spread; long-run holders at full and reduced price; part that buys at once; part of the gap that joins in a season: fitted together.
    let fits = [
        ("fitted", 2.98949, [0.02826917, 0.03979544], 0.4273880),
        ("low spread", 2.32274, [0.02817851, 0.03967301], 0.4534120),
        ("high spread", 3.04238, [0.02827454, 0.0398027], 0.4259076),
    ];
    let one = vec![(2024, 1.0, 1.0)];
    for (name, spread, holders, join) in fits {
        let p = load_with(dir, true, &|r: &mut PassengerRules| {
            r.tickets.enabled = true;
            r.tickets.spread.value = spread;
            r.tickets.holders.value = holders;
            r.tickets.join.value = join;
        })?;
        let t = p.tickets.as_ref().ok_or("no ticket")?;
        let price = |x: &TicketReport| x.price.unwrap_or(0.0);
        let steps = drive(&p, &one, (2023, 2027), &|y, s| t.recorded(y, s));
        // The same with the real price of summer 2025 held: what the steps alone do.
        let flat = drive(&p, &one, (2023, 2027), &|y, s| {
            t.recorded(y, s).map(|now| {
                if (y, s) < (2025, 3) {
                    now
                } else {
                    t.recorded(2025, 2).unwrap()
                }
            })
        });
        let start = steps[2][2].tickets.clone().ok_or("no report")?;
        println!("{name}: spread {spread}");
        for (y, s) in [
            (2025, 2),
            (2025, 3),
            (2026, 0),
            (2026, 1),
            (2026, 2),
            (2026, 3),
            (2027, 0),
        ] {
            let x = steps[y - 2023][s].tickets.as_ref().ok_or("no report")?;
            let change = |k: usize| 100.0 * (x.holders[k] / start.holders[k] - 1.0);
            println!(
                "  {y} season {s}: price {:.1}; full {:.1} thousand ({:+.2} % against summer 2025), reduced {:.1} ({:+.2} %)",
                price(x),
                x.holders[0],
                change(0),
                x.holders[1],
                change(1)
            );
        }
        let half = |x: &[Vec<Report>], y: usize| x[y - 2023][0].km[1] + x[y - 2023][1].km[1];
        let now = 100.0 * (half(&steps, 2026) / half(&steps, 2025) - 1.0);
        let none = 100.0 * (half(&flat, 2026) / half(&flat, 2025) - 1.0);
        println!(
            "  railway, first half of 2026 against 2025: {now:+.2} %; without the steps from August 2025 {none:+.2} %"
        );
    }
    Ok(())
}

/// Railway person-km of the last year.
fn last_of(x: &[Vec<Report>]) -> f64 {
    x.last().unwrap().iter().map(|r| r.km[1]).sum()
}

fn time(dir: &Path) -> Result<()> {
    let at = Instant::now();
    let p = load(dir, true)?;
    let on = load_with(dir, true, &|r: &mut PassengerRules| {
        r.tickets.enabled = true
    })?;
    println!(
        "load {:.1} ms; {} pairs, {} cells, {} lines",
        at.elapsed().as_secs_f64() * 1e3,
        p.matrix.pairs.len(),
        p.matrix.cells.len(),
        p.network.lines.len()
    );
    let y = &YEARS[7];
    let known: Vec<usize> = p
        .network
        .lines
        .iter()
        .filter(|l| !l.abroad)
        .filter_map(|l| l.link)
        .collect();
    // Closures of a normal season, and of the worst: many lines, each with days of its own.
    for (name, n) in [("no closure", 0), ("4 closures", 4), ("40 closures", 40)] {
        let closed: Vec<_> = (0..n)
            .map(|k| {
                (
                    known[(k * 37) % known.len()],
                    Damage::Debris,
                    k as f64,
                    k as f64 + 9.0,
                )
            })
            .collect();
        run(&p, y, 8, &closed);
        let mut ms: Vec<f64> = (0..200)
            .map(|_| {
                let at = Instant::now();
                run(&p, y, 1, &closed);
                at.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        ms.sort_by(f64::total_cmp);
        println!("{name}: median {:.2} ms, 95 % {:.2} ms", ms[100], ms[190]);
    }
    // Four seasons each, with the national ticket off and on.
    for (name, p) in [("off", &p), ("on", &on)] {
        let recorded = |y, s| p.tickets.as_ref().and_then(|t| t.recorded(y, s));
        let mut ms: Vec<f64> = (0..200)
            .map(|_| {
                let at = Instant::now();
                drive(p, &vec![(2024, 1.0, 1.0)], (2024, 2024), &recorded);
                at.elapsed().as_secs_f64() * 1e3 / 4.0
            })
            .collect();
        ms.sort_by(f64::total_cmp);
        println!(
            "ticket {name}: median {:.2} ms a season, 95 % {:.2} ms",
            ms[100], ms[190]
        );
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(record) = args.get(2) {
        read_states(Path::new(record))?;
    }
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["experiments", dir] => experiments(Path::new(dir)),
        ["path", dir] => path(Path::new(dir)),
        ["time", dir] => time(Path::new(dir)),
        ["prediction", dir] => prediction(Path::new(dir)),
        ["tickets", dir, record] => tickets(Path::new(dir), Path::new(record)),
        ["counterfactual", dir, record] => counterfactual(Path::new(dir), Path::new(record)),
        ["next", dir, record] => next(Path::new(dir), Path::new(record)),
        ["trains", dir, record] => trains(Path::new(dir), Path::new(record)),
        ["holders", dir, record, a, b, c] => {
            let x = [a, b, c].map(|x| x.parse::<f64>().unwrap_or(f64::NAN));
            holders(Path::new(dir), Path::new(record), x)
        }
        ["history", dir, record] => history(Path::new(dir), Path::new(record)),
        _ => Err("usage: economy2_passengers experiments|path|time|prediction TRANSPORT, or history|counterfactual|tickets|trains|next TRANSPORT RECORD, or holders TRANSPORT RECORD C_DAILY C_LONG NO_GAIN_LONG".into()),
    }
}
