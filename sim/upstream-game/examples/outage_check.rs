//! Checks of the outage model against records, and its cost.
//!
//! ```text
//! cargo run --release -p upstream-game --example outage_check -- <repo> <region> fit
//! cargo run --release -p upstream-game --example outage_check -- <repo> <region> replay
//! cargo run --release -p upstream-game --example outage_check -- <repo> <region> portugal
//! cargo run --release -p upstream-game --example outage_check -- <repo> <region> frequency
//! cargo run --release -p upstream-game --example outage_check -- <repo> <region> cases
//! cargo run --release -p upstream-game --example outage_check -- <repo> <region> time
//! ```
//!
//! `fit` scans the pick-up rate on Italy 2003, `replay` compares both recorded blackouts, `portugal`
//! asks what holds the second one back, `frequency`
//! draws 20,000 years against the outage statistics, `cases` runs nationwide blackouts with different boundary
//! conditions, and `time` measures the cost per season.

use std::path::Path;
use std::time::Instant;

use upstream_game::outage::params::PlantKind;
use upstream_game::outage::replay::{IBERIA_2025, ITALY_2003, Replay};
use upstream_game::outage::report::Trigger;
use upstream_game::outage::trigger::{Cause, Collapse, HourStress, collapse_probability};
use upstream_game::outage::{OutageModel, OutageParams, RegionOutage, SeasonInput, Tables};

const DAYS: usize = 91;
const RUNS: u64 = 200;

/// A plain winter season of 73 TWh a year: the load of a day, half the thermal plants, some wind.
fn season(season: usize, stressed_hours: usize, unserved_hours: usize) -> SeasonInput {
    let n = DAYS * 24;
    let day = |h: usize| {
        1.0 - 0.18
            * (((h % 24) as f64 - 14.0) / 24.0 * std::f64::consts::TAU)
                .cos()
                .abs()
    };
    let mut stress = vec![HourStress::Normal; n];
    stress[1000..1000 + stressed_hours].fill(HourStress::Limit);
    stress[500..500 + unserved_hours].fill(HourStress::Unserved);
    SeasonInput {
        season,
        load_mw: (0..n).map(|h| 9400.0 * day(h)).collect(),
        run_of_river_mw: vec![2000.0],
        wind_mw: vec![800.0],
        pv_mw: vec![200.0],
        thermal_mw: vec![4000.0],
        stress,
        storage_level: vec![0.5],
        ..Default::default()
    }
}

fn blackout(m: &OutageModel, neighbours: bool) -> Trigger {
    let mut dark_abroad: Vec<String> = m.tables.borders.iter().map(|b| b.1.clone()).collect();
    if neighbours {
        dark_abroad.clear();
    }
    Trigger::Collapse(Collapse {
        cause: Cause::External,
        hour: 1002,
        first: 0,
        dark: vec![true; m.tables.states.len()],
        neighbours_dark: dark_abroad,
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, repo, region, mode] = &args[..] else {
        panic!("usage: outage_check <repo> <region> fit|replay|portugal|frequency|cases|time");
    };
    let regions = Path::new(repo).join("regions");
    let read = |f: &str| std::fs::read_to_string(regions.join(f)).expect("table");
    let params = OutageParams::parse(&read("common/outage.toml")).expect("outage.toml");
    let country = RegionOutage::parse(&read(&format!("{region}/outage.toml"))).expect("region");
    let tables = Tables::load(&regions, region, &params).expect("tables");
    let model = OutageModel::new(params, country, tables);
    let italy = Replay::parse(ITALY_2003).expect("Italy");
    let iberia = Replay::parse(IBERIA_2025).expect("Iberia");

    match mode.as_str() {
        "fit" => {
            for k in 5..=20 {
                let mut p = model.params.clone();
                p.pickup_share_per_h.value = k as f64 / 100.0;
                let runs = italy.run(&p, RUNS);
                let c = italy.measured[0].compare(&runs);
                let rms =
                    (c.iter().map(|q| (q.2 - q.1).powi(2)).sum::<f64>() / c.len() as f64).sqrt();
                println!("{:.2}: {} rms {rms:.3}", k as f64 / 100.0, line(&c));
            }
        }
        "replay" => {
            for r in [&italy, &iberia] {
                let runs = r.run(&model.params, RUNS);
                println!("{}", r.name);
                for m in &r.measured {
                    println!(
                        "  {} (hour: recorded / model): {}",
                        m.what,
                        line(&m.compare(&runs))
                    );
                    let gwh = runs
                        .iter()
                        .map(|x| {
                            m.nodes
                                .iter()
                                .map(|n| x.states[*n].unserved_mwh())
                                .sum::<f64>()
                        })
                        .sum::<f64>()
                        / runs.len() as f64
                        / 1e3;
                    println!("  not supplied {gwh:.0} GWh, recorded {:?}", m.unserved_gwh);
                }
            }
        }
        "portugal" => {
            // The recorded hours at which the two islands of Portugal stood for good (16:13 and 17:26), as
            // boundary condition: what is left is not a matter of failed starts.
            let mut p = model.params.clone();
            let wait = |h: f64| h - p.preparation_h.value;
            let (hydro, gas) = (wait(3.67), wait(4.88));
            p.start_h.value.insert(PlantKind::Storage, hydro);
            p.start_h.value.insert(PlantKind::Gas, gas);
            p.start_success.value.values_mut().for_each(|x| *x = 1.0);
            let m = &iberia.measured[1];
            println!("recorded starts: {}", line(&m.compare(&iberia.run(&p, 1))));
            // Without the plants that need voltage inside the islands.
            let f = &mut p.follower.value;
            f.storage.restart_h = 6.05 - 3.67;
            f.thermal.restart_h = 6.05 - 3.67;
            println!(
                "and no other plant before the connection: {}",
                line(&m.compare(&iberia.run(&p, 1)))
            );
        }
        "frequency" => {
            let years = 20_000;
            let (mut seed, mut weather, mut collapses, mut national) = (1u64, 0.0, 0usize, 0usize);
            let (mut weather_events, mut minutes, mut hours) = (0usize, 0.0, Vec::new());
            for _ in 0..years {
                for s in 0..4 {
                    let input = season(s, 0, 0);
                    let mean = input.load_mw.iter().sum::<f64>() / input.load_mw.len() as f64;
                    for e in model.season(&input, &mut seed).events {
                        let m = e.report.unserved_mwh / mean * 60.0;
                        match &e.report.trigger {
                            Trigger::Weather(_) => {
                                weather += m;
                                weather_events += 1;
                            }
                            Trigger::Collapse(c) => {
                                minutes += m;
                                collapses += 1;
                                national += usize::from(c.dark.iter().all(|d| *d));
                                hours.push(e.course.hours_to(0.99));
                            }
                        }
                    }
                }
            }
            let y = years as f64;
            hours.sort_unstable();
            println!(
                "weather: {:.2} events and {:.1} customer minutes a year",
                weather_events as f64 / y,
                weather / y
            );
            println!(
                "collapses: one in {:.0} years, {:.0} % of them nationwide, {:.1} customer minutes a year; 99 % back after {} h (median), {} h (90 %)",
                y / collapses as f64,
                100.0 * national as f64 / collapses as f64,
                minutes / y,
                hours[hours.len() / 2],
                hours[hours.len() * 9 / 10]
            );
            for (a, b) in [(0, 0), (100, 0), (500, 0), (500, 10), (500, 50)] {
                let p = collapse_probability(&model.params, &season(0, a, b).stress);
                println!(
                    "season with {a} h at the import limit and {b} h of shortage: {:.2} %",
                    100.0 * p
                );
            }
        }
        "cases" => {
            for (name, neighbours, level, rule) in [
                ("neighbours live, reservoirs half full", true, 0.5, false),
                ("neighbours dark, reservoirs half full", false, 0.5, false),
                (
                    "neighbours dark, half full, with rule plants",
                    false,
                    0.5,
                    true,
                ),
                ("neighbours dark, reservoirs at 1 %", false, 0.01, false),
                ("neighbours dark, reservoirs empty", false, 0.0, false),
            ] {
                let mut m = model.clone();
                m.region.use_rule_plants = rule;
                let mut input = season(0, 0, 0);
                input.storage_level = vec![level];
                let runs: Vec<_> = (0..RUNS)
                    .map(|k| m.event(&input, blackout(&m, neighbours), &mut { k }))
                    .collect();
                let mean = |f: &dyn Fn(&upstream_game::outage::EventOutcome) -> f64| {
                    runs.iter().map(f).sum::<f64>() / runs.len() as f64
                };
                let to = |x: f64| mean(&|e| e.course.hours_to(x) as f64);
                println!(
                    "{name}: 25/50/99 % after {:.1}/{:.1}/{:.1} h, {:.0} GWh, {:.0} MEUR, complete {:.0} %",
                    to(0.25),
                    to(0.5),
                    to(0.99),
                    mean(&|e| e.report.unserved_mwh / 1e3),
                    mean(&|e| e.report.cost_meur),
                    100.0 * mean(&|e| f64::from(u8::from(e.report.complete)))
                );
                for (s, state) in m.tables.states.iter().enumerate() {
                    let voltage = mean(&|e| {
                        e.report
                            .states
                            .iter()
                            .find(|x| x.state == s)
                            .and_then(|x| x.voltage.as_ref())
                            .map_or(168.0, |v| v.0 as f64)
                    });
                    let back = mean(&|e| {
                        e.report
                            .states
                            .iter()
                            .find(|x| x.state == s)
                            .and_then(|x| x.restored_h)
                            .map_or(168.0, |v| v as f64)
                    });
                    let water = mean(&|e| {
                        e.report
                            .water
                            .iter()
                            .find(|x| x.state == s)
                            .map_or(0.0, |w| w.worst_share)
                    });
                    println!(
                        "    {:18} voltage {voltage:5.1} h, restored {back:5.1} h, without water at worst {:4.1} %",
                        state.name,
                        100.0 * water
                    );
                }
            }
        }
        "time" => {
            let input = season(0, 0, 0);
            let quiet = SeasonInput {
                weather: Some(Vec::new()),
                ..input.clone()
            };
            let measure = |f: &mut dyn FnMut(u64)| {
                let t = Instant::now();
                (0..200).for_each(&mut *f);
                t.elapsed().as_secs_f64() * 1e3 / 200.0
            };
            println!(
                "season without an event {:.4} ms",
                measure(&mut |k| {
                    std::hint::black_box(model.season(&quiet, &mut { k }));
                })
            );
            println!(
                "season with drawn weather {:.4} ms",
                measure(&mut |k| {
                    std::hint::black_box(model.season(&input, &mut { k }));
                })
            );
            println!(
                "nationwide blackout, neighbours dark {:.4} ms",
                measure(&mut |k| {
                    std::hint::black_box(model.event(&input, blackout(&model, false), &mut { k }));
                })
            );
            let mut empty = input.clone();
            empty.storage_level = vec![0.0];
            println!(
                "the same with empty reservoirs {:.4} ms",
                measure(&mut |k| {
                    std::hint::black_box(model.event(&empty, blackout(&model, false), &mut { k }));
                })
            );
        }
        other => panic!("unknown mode {other}"),
    }
}

fn line(c: &[(f64, f64, f64)]) -> String {
    c.iter()
        .map(|(h, a, b)| {
            if *a <= 1.0 {
                format!("{h}: {a:.2} / {b:.2}")
            } else {
                format!("{h}: {a:.0} / {b:.0}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}
