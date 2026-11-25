//! Times the preview ensembles of a package on the CPU path (`ensemble::run`) and on the GPU path
//! (`ensemble::run_batched`) for several member counts: wall time of a preview of four seasons
//! (one ensemble; the game runs two, with and without the action) and the cost per member-day.
//!
//! Usage: ensemble_bench <package dir> [members,members,...] [seasons]
//! Environment: `UPSTREAM_COMPUTE=gpu` for the GPU path (the hourly step on every unit), threads
//! from the process affinity (`taskset`).
use std::path::Path;
use std::time::Instant;

use upstream_godot::actions::Campaign;
use upstream_sim::observe::ensemble::{self, EnsembleConfig, Target};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = Path::new(&args[1]);
    let counts: Vec<usize> = args
        .get(2)
        .map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_else(|| vec![24, 48, 96, 200]);
    let seasons: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let t = Instant::now();
    let (_c, g) = Campaign::load(dir, &root.join("regions"), "austria", 1).unwrap();
    println!(
        "{}: {} units, loaded in {:.1} s; {}",
        dir.display(),
        g.package().units(),
        t.elapsed().as_secs_f64(),
        g.compute.label()
    );
    let n = g.package().dates.len();
    let history: Vec<_> = (0..(n / 365).min(10))
        .map(|y| g.package().forcing_days(y * 365..(y + 1) * 365))
        .collect();
    let mut basin = g.basin().clone();
    basin.quality = None;
    let targets = [Target::Discharge(g.package().outlet), Target::BasinStorage];
    for &m in &counts {
        let cfg = EnsembleConfig::new(m, seasons, 91, 7);
        let t = Instant::now();
        let e = match &g.compute.engine {
            Some(engine) => {
                ensemble::run_batched(&basin, &history, &targets, &cfg, engine.as_ref(), true)
            }
            None => ensemble::run(&basin, &history, &targets, &cfg),
        }
        .unwrap();
        let s = t.elapsed().as_secs_f64();
        println!(
            "{m} members x {seasons} seasons: {s:.2} s, {:.3} ms per member-day; outlet p50 of the last season {:.3} m3/s",
            1000.0 * s / (m * seasons * 91) as f64,
            e.bands[0][seasons - 1].p50
        );
    }
}
