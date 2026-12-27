//! Passenger travel against the record and the prototype (`docs/research/mobility-model.md`), and its run time.
//!
//! ```text
//! cargo run --release -p upstream-game --example economy2_passengers -- experiments TRANSPORT
//! cargo run --release -p upstream-game --example economy2_passengers -- path TRANSPORT
//! cargo run --release -p upstream-game --example economy2_passengers -- time TRANSPORT
//! cargo run --release -p upstream-game --example economy2_passengers -- history TRANSPORT RECORD
//! cargo run --release -p upstream-game --example economy2_passengers -- counterfactual TRANSPORT RECORD
//! ```
//! TRANSPORT: the folder `transport/` of a package with the tables of `pipeline/passenger_tables.py`. RECORD: a table by year with
//! people and real GDP per head against 2024, and the recorded person-km of car and railway, bn (empty where there is no record).

use std::path::Path;
use std::time::Instant;

use upstream_game::economy2::passengers::condition::Damage;
use upstream_game::economy2::passengers::{Input, Passengers, Report, State, rules};
use upstream_game::economy2::transport::graph::Graph;
use upstream_game::economy2::transport::rules as transport_rules;

type Result<T> = std::result::Result<T, String>;

fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The tables; with `lag` false people know new times and prices at once, as in the prototype.
fn load(dir: &Path, lag: bool) -> Result<Passengers> {
    let common = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions/common");
    let links = transport_rules::parse(&read(&common.join("transport.toml"))?)?;
    let mut r = rules::parse(&read(&common.join("passengers.toml"))?)?;
    if !lag {
        r.demand.adjust_per_year.value = 1.0 - 1e-12;
    }
    let (nodes, lines) = (read(&dir.join("nodes.csv"))?, read(&dir.join("links.csv"))?);
    Passengers::load(dir, &Graph::parse(&nodes, &lines, &links)?, r)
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
            let persons = |_: u32| people;
            let mut km = [0.0; 2];
            for season in 0..4 {
                let n = 4 * i as i32 + season as i32;
                let x = Input {
                    year: of(0) as i32,
                    season,
                    number: n,
                    seed: 1,
                    people: &persons,
                    jobs: &persons,
                    income,
                    gdp: people * income,
                    closed: &[],
                    slow: &[],
                    warming_k: 0.0,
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

/// After-effect of the pandemic: quartiles over the donor countries for 2022, 2023 and 2024 with the train-km elasticities 0.40 and 0.75
/// (`docs/research/klimaticket.md`, section 11.1).
const AFTER: [[[f64; 3]; 3]; 2] = [
    [
        [0.842, 0.862, 0.939],
        [0.897, 0.957, 1.033],
        [0.936, 0.995, 1.024],
    ],
    [
        [0.843, 0.860, 0.953],
        [0.903, 0.943, 1.028],
        [0.930, 0.991, 1.025],
    ],
];
/// Growth of the railway person-km from 2019: Eurostat and the regulator (none for 2022).
const RECORD: [[f64; 2]; 3] = [[0.0, 0.0], [9.9, 9.0], [12.8, 12.0]];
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
            let persons = |_: u32| people;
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
                    jobs: &persons,
                    income,
                    gdp: people * income,
                    closed: &[],
                    slow: &[],
                    warming_k: 0.0,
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
        let middle = play(0.75, FUEL, 1.0, 0.8, lag)?;
        let mut ends = Vec::new();
        for (e, trains) in [0.40, 0.75].into_iter().enumerate() {
            for fuel in [0.1, 0.3] {
                for fare in [0.95, 1.05] {
                    for income in [0.35, 1.0] {
                        ends.push((e, play(trains, fuel, fare, income, lag)?));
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
            let mid = of_all(growth(&middle), AFTER[1][i][1], 1.0, mean);
            let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
            for (e, m) in &ends {
                (least, most) = (least.min(growth(m)), most.max(growth(m)));
                for a in [AFTER[*e][i][0], AFTER[*e][i][2]] {
                    for err in [1.0 - 0.007 * n, 1.0 + 0.007 * n] {
                        for r in &records {
                            let x = of_all(growth(m), a, err, *r);
                            (low, high) = (low.min(x), high.max(x));
                        }
                    }
                }
            }
            println!(
                "{y}: record {:+.1} %; model without tickets {:+.1} % [{:+.1}, {:+.1}]; effect {mid:+.1} % [{low:+.1}, {high:+.1}]; without the after-effect of the pandemic {:+.1} %",
                100.0 * (mean - 1.0),
                100.0 * (growth(&middle) - 1.0),
                100.0 * (least - 1.0),
                100.0 * (most - 1.0),
                of_all(growth(&middle), 1.0, 1.0, mean)
            );
        }
    }
    Ok(())
}

fn time(dir: &Path) -> Result<()> {
    let at = Instant::now();
    let p = load(dir, true)?;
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
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["experiments", dir] => experiments(Path::new(dir)),
        ["path", dir] => path(Path::new(dir)),
        ["time", dir] => time(Path::new(dir)),
        ["counterfactual", dir, record] => counterfactual(Path::new(dir), Path::new(record)),
        ["history", dir, record] => history(Path::new(dir), Path::new(record)),
        _ => Err("usage: economy2_passengers experiments|path|time TRANSPORT, or history|counterfactual TRANSPORT RECORD".into()),
    }
}
