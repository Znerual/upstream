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
        tell("campaign", real.advance(g).unwrap());
        for (name, c, g) in &mut runs {
            tell(name, c.advance(g).unwrap());
        }
    }
}
