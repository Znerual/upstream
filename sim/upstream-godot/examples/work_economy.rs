//! What a planned work does to the economic model: the preview (`actions/trial.rs`) beside two campaigns that differ by the work
//! alone (`docs/research/work-economy.md`).
//!
//! Usage: work_economy PACKAGE SEASONS [SEED]
//!
//! Plays a campaign from 2023 for SEASONS seasons. `WORK=KIND:UNIT:SIZE` (`wells`, `reservoir`, `levees`, `desalination`; none: no
//! work) is ordered then, and four more seasons are played and printed with all digits; the difference between two such runs is
//! the effect in the campaign (`AFTER=N`: N seasons). `PREVIEW=1` prints the preview of the work instead, `ORDERED=1` as ordered and not
//! as finished, `LUCK=N` with N further chances of the economic model,
//! `COURSES=N` with N courses of the weather and not three. `START=YEAR` starts the campaign earlier,
//! `REGIONS=DIR` reads the region tables from there. `WORK=law:ID:LEVEL` or `WORK=law:ID::CHOICE` is a law.
use std::path::Path;
use std::time::Instant;
use upstream_game::{economy2::effect::Parts, modes::RunSetup};
use upstream_godot::actions::{
    Action, Campaign,
    trial::{Subject, Watch},
};
use upstream_godot::load_progress::Progress;

fn work() -> Option<Subject> {
    let text = std::env::var("WORK").ok()?;
    let mut p = text.split(':');
    let kind = p.next()?;
    if kind == "law" {
        let id = p.next()?.to_string();
        let level = p.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let choice = p.next().map(String::from);
        return Some(Subject::Law { id, level, choice });
    }
    let unit: usize = p.next()?.parse().ok()?;
    let size: f64 = p.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    Some(Subject::Work(match kind {
        "wells" => Action::Wells {
            unit,
            capacity_m3d: size,
        },
        "reservoir" => Action::Reservoir {
            unit,
            capacity_m3: size,
        },
        "levees" => Action::FloodProtection {
            unit,
            persons: size,
        },
        "fishpass" => Action::FishPass {
            unit,
            barriers: size,
        },
        "desalination" => Action::Desalination {
            unit,
            capacity_m3d: size,
        },
        other => panic!("unknown work {other}"),
    }))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seasons: usize = args[2].parse().unwrap();
    let seed: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    let start = std::env::var("START").ok().and_then(|v| v.parse().ok());
    let start = start.unwrap_or(2023);
    let regions = std::env::var("REGIONS").map_or_else(
        |_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions"),
        std::path::PathBuf::from,
    );
    let setup = RunSetup {
        start_year: Some(start),
        end_year: 2100,
        seed,
        ..RunSetup::default()
    };
    let (mut c, mut g) = Campaign::load_run(
        Path::new(&args[1]),
        &regions,
        "austria",
        seed,
        &setup,
        &Progress::none(),
    )
    .unwrap();
    let t = Instant::now();
    for _ in 0..seasons {
        c.advance(&mut g).unwrap();
    }
    eprintln!("{seasons} seasons {:.1} s", t.elapsed().as_secs_f64());
    if std::env::var("LIST").is_ok() {
        let s = &c.last().unwrap().supply;
        let mut v: Vec<(usize, f64, f64)> = (0..c.units())
            .filter_map(|u| {
                s.unit(u)
                    .map(|x| (u, x.requested_m3 - x.delivered_m3, x.requested_m3))
            })
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        for x in v.iter().take(12) {
            println!("missing at unit {}: {:.0} of {:.0} m3", x.0, x.1, x.2);
        }
        let e = &c.state().economy;
        println!(
            "capital {:.1} reference {:.1} factor {:.6}",
            e.water_capital_meur, e.capital_reference_meur, e.public_capital_factor
        );
    }
    let work = work();
    if std::env::var("PREVIEW").is_ok() {
        let work = work.unwrap();
        let lucks: u64 = std::env::var("LUCK")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let courses = std::env::var("COURSES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3);
        for luck in 0..=lucks {
            let t = Instant::now();
            let mut trial = c
                .trial_of(&g, &work, courses)
                .unwrap()
                .with_luck(luck.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            if std::env::var("ORDERED").is_ok() {
                trial = trial.as_ordered();
            }
            let mut shown = Vec::new();
            let o = trial
                .play(&Watch::default(), |_| shown.push(t.elapsed().as_secs_f64()))
                .unwrap();
            println!(
                "luck {luck}: {work:?}: capex {:.2} running {:.3}, first {:.2} s, all {:.2} s",
                o.capex_meur,
                o.running_meur_year,
                shown[0],
                t.elapsed().as_secs_f64()
            );
            for r in &o.rows {
                let d: Vec<f64> = r.with.iter().zip(&r.without).map(|(a, b)| a - b).collect();
                println!(
                    "  {} {:?}: without {:.4?} difference {:.6?}",
                    r.quantity.id(),
                    r.place,
                    r.without,
                    d
                );
            }
            for (k, course) in o.gdp_parts.iter().enumerate() {
                println!("  course {k} mean {:.4?}", Parts::mean(course));
                for p in course {
                    println!("    {p:.4?}");
                }
            }
        }
        return;
    }
    if let Some(w) = &work {
        match w {
            Subject::Work(a) => {
                println!("capex {:.3}", c.quote(&g, a).unwrap().capex_meur);
                c.plan(&g, a.clone()).unwrap();
            }
            Subject::Law { id, level, choice } => {
                c.plan_policy(id, *level, choice.as_deref()).unwrap()
            }
        }
    }
    let after = std::env::var("AFTER")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    for _ in 0..after {
        let o = c.advance(&mut g).unwrap().clone();
        let r = o.turn.economy2.as_ref().unwrap();
        println!(
            "  water asked by sector {:.0?} m3, given {:.0?}, gap of the rule on lasting losses {:.9}",
            o.summary.requested_m3,
            o.summary.delivered_m3,
            upstream_game::economy::output_gap(c.config(), &o.summary)
        );
        println!(
            "{} {:?} active {} gdp {:.6} lost {:.6} firm {:.9} jobs {:.3} capital {:.4} factor {:.9} aftermath {:.9} loss {:.9}",
            o.year,
            o.season,
            r.active,
            c.state().gdp_meur_year,
            r.losses.as_ref().map_or(0.0, |l| l.total_meur),
            r.firm_effect,
            r.state_jobs.iter().sum::<f64>(),
            c.state().economy.water_capital_meur,
            c.state().economy.public_capital_factor,
            c.state().links.potential_factor,
            r.shock_loss
        );
    }
}
