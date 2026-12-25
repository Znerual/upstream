//! Times the preview "with and without a work" (`actions/trial.rs`) on a package and prints what it finds.
//!
//! Usage: trial_bench <package dir> <seasons before> [courses] [region tables]
//!
//! For every kind of work the first unit that takes one (`BENCH_UNIT`: that unit).
use std::path::Path;
use std::time::Instant;
use upstream_godot::actions::{Action, Campaign, trial::Watch};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = Path::new(&args[1]);
    let seasons: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let courses: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let regions = args.get(4).map_or(root, |r| r.into());
    let (mut c, mut g) = Campaign::load(dir, &regions, "austria", 1).unwrap();
    for _ in 0..seasons {
        c.advance(&mut g).unwrap();
    }
    let one: Option<usize> = std::env::var("BENCH_UNIT")
        .ok()
        .and_then(|v| v.parse().ok());
    let units: Vec<usize> = one.map_or_else(|| (0..c.units()).collect(), |u| vec![u]);
    let kinds: [fn(usize) -> Action; 6] = [
        |unit| Action::Wells {
            unit,
            capacity_m3d: 5000.0,
        },
        |unit| Action::Reservoir {
            unit,
            capacity_m3: 2.0e7,
        },
        |unit| Action::FloodProtection { unit, persons: 0.0 },
        |unit| Action::Floodplain {
            unit,
            hectares: 50.0,
            polder: true,
        },
        |unit| Action::Treatment {
            unit,
            capacity_m3d: 5000.0,
            train: String::new(),
        },
        |unit| Action::FishPass {
            unit,
            barriers: 0.0,
        },
    ];
    if std::env::var("BENCH_SAME").is_ok() {
        same_weather(&c, &mut g);
        return;
    }
    println!("resident before the trials {:.0} MB", resident_mb());
    if std::env::var("BENCH_MEMORY").is_ok() {
        memory(&c, &g);
    }
    for kind in kinds {
        let Some(action) = units
            .iter()
            .map(|u| kind(*u))
            .find(|a| c.quote(&g, a).is_ok())
        else {
            println!(
                "no place for {}: {:?}",
                kind(0).project_id(),
                c.quote(&g, &kind(units[0])).err()
            );
            continue;
        };
        let t = Instant::now();
        let trial = c.trial(&g, &action, courses).unwrap();
        // As on a machine with little free memory.
        let trial = if std::env::var("BENCH_SMALL").is_ok() {
            trial.with_memory(0)
        } else {
            trial
        };
        let prepared = t.elapsed().as_secs_f64();
        let mut first = None;
        let out = trial.play(&Watch::default(), |_| {
            first.get_or_insert_with(|| t.elapsed().as_secs_f64());
        });
        println!(
            "{}: copies {prepared:.3} s, first course {:.2} s, all {:.2} s",
            action.label(),
            first.unwrap_or(f64::NAN),
            t.elapsed().as_secs_f64()
        );
        println!("  resident after it {:.0} MB", resident_mb());
        match out {
            Ok(o) => {
                println!(
                    "  {:?} {} seasons {} courses flood {:?}",
                    o.from, o.seasons, o.courses, o.design_flood
                );
                for r in &o.rows {
                    println!(
                        "  {}{} {:?}: {:.4?} | {:.4?}",
                        if r.purpose { "* " } else { "" },
                        r.quantity.id(),
                        r.place,
                        r.without,
                        r.with
                    );
                }
            }
            Err(e) => println!("  {e}"),
        }
    }
    if let Some(line) = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|t| t.lines().find(|l| l.starts_with("VmHWM")).map(String::from))
    {
        println!("peak memory {line}");
    }
}

/// Resident memory of the process now, MB.
fn resident_mb() -> f64 {
    let text = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    let pages: f64 = text
        .split(' ')
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    pages * 4096.0 / 1.0e6
}

/// What the copies of a trial hold.
fn memory(c: &Campaign, g: &upstream_godot::game::Game) {
    use upstream_godot::game::fork::Parts;
    let s = g.stretches(4)[0];
    for (quality, natural) in [(false, false), (true, false), (true, true)] {
        let before = resident_mb();
        let f = g.fork(s, 4, Parts { quality, natural }).unwrap();
        println!(
            "copy of the game, quality {quality}, natural {natural}: {:.0} MB",
            resident_mb() - before
        );
        drop(f);
    }
    let before = resident_mb();
    let f: Vec<Campaign> = (0..4).map(|_| c.clone()).collect();
    println!(
        "copy of the campaign: {:.0} MB",
        (resident_mb() - before) / 4.0
    );
    drop(f);
    let before = resident_mb();
    let f: Vec<_> = (0..4).map(|_| g.basin().clone()).collect();
    println!(
        "copy of the basin: {:.0} MB",
        (resident_mb() - before) / 4.0
    );
    drop(f);
}

/// Plays four seasons of the campaign and of copies with the same days, complete and without the quality chain.
fn same_weather(c: &Campaign, g: &mut upstream_godot::game::Game) {
    use upstream_godot::game::fork::{Parts, Stretch};
    let now = g.current_date().unwrap();
    let first = g.package().dates.iter().position(|d| *d == now).unwrap();
    let own = Stretch {
        first,
        year: now.year,
    };
    let parts = |quality| Parts {
        quality,
        natural: false,
    };
    let mut runs = vec![
        (
            "complete copy",
            c.clone(),
            g.fork(own, 4, parts(true)).unwrap(),
        ),
        (
            "without quality",
            c.clone(),
            g.fork(own, 4, parts(false)).unwrap(),
        ),
    ];
    let mut real = c.clone();
    let tell = |name: &str, o: &upstream_godot::actions::SeasonOutcome| {
        let flow: f64 = o.report.daily_unit_outflow_m3s.iter().flatten().sum();
        println!(
            "{name:16} {:?} {}: delivered {:.4} %, sum of the flows {flow:.4}, damage {:.5}",
            o.season,
            o.year,
            100.0 * o.summary.delivered_m3.iter().sum::<f64>()
                / o.summary.requested_m3.iter().sum::<f64>(),
            o.turn.floods.iter().map(|f| f.damage_meur).sum::<f64>()
        );
    };
    for _ in 0..4 {
        let own = real.advance(g).unwrap().clone();
        tell("campaign", &own);
        for (name, c, g) in &mut runs {
            let o = c.advance(g).unwrap();
            tell(name, o);
            // Days and units whose flow is not the same bit for bit, the first of them and the largest difference.
            let (mut days, mut first, mut most) = (0, None, 0.0f64);
            for (d, (x, y)) in own
                .report
                .daily_unit_outflow_m3s
                .iter()
                .zip(&o.report.daily_unit_outflow_m3s)
                .enumerate()
            {
                for (u, (x, y)) in x.iter().zip(y).enumerate() {
                    if x.to_bits() != y.to_bits() {
                        days += 1;
                        first.get_or_insert((d, u, *x, *y));
                        most = most.max((x - y).abs());
                    }
                }
            }
            println!(
                "                 other bits: {days}, first (day, unit) {first:?}, largest difference {most:e} m3/s"
            );
        }
    }
}
