//! Times loading a package, playing seasons and previews (baseline for the GPU core), with a hash
//! of the results and the peak memory.
//!
//! Usage: season_bench <package dir> [seasons] [previews]
//!
//! The previews are of wells of growing capacity in one unit (`BENCH_UNIT`, default 0; on a country
//! package it must be a unit of the player), so the first one of the list is the first preview of
//! the season and the others are later ones with nothing changed but the action.
use std::path::Path;
use std::time::Instant;
use upstream_godot::actions::{Action, Campaign};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = Path::new(&args[1]);
    let seasons: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let t = Instant::now();
    let (mut c, mut g) = Campaign::load(dir, &root.join("regions"), "austria", 1).unwrap();
    println!(
        "load {:.1} s, units {}",
        t.elapsed().as_secs_f64(),
        g.package().units()
    );
    println!(
        "{}: {} preview members ({}); probe {:?}",
        g.compute.label(),
        if g.compute.is_gpu() {
            g.compute.members
        } else {
            c.params().preview.members
        },
        g.compute.reason,
        g.compute.probe
    );
    for s in 0..seasons {
        let t = Instant::now();
        let out = c.advance(&mut g).unwrap();
        let mut h: u64 = 0xcbf29ce484222325;
        for d in &out.report.daily_unit_outflow_m3s {
            for q in d {
                h = (h ^ q.to_bits()).wrapping_mul(0x100000001b3);
            }
        }
        println!(
            "season {s}: {:.2} s, outlet {:.6} mm, storage {:.6} mm, hash {h:016x}",
            t.elapsed().as_secs_f64(),
            out.report.discharge_mm,
            out.report.storage_end_mm
        );
    }
    let unit: usize = std::env::var("BENCH_UNIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let previews: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    for k in 0..previews {
        let action = Action::Wells {
            unit,
            capacity_m3d: 1000.0 * (k + 1) as f64,
        };
        let t = Instant::now();
        let p = c.preview(&g, &action);
        let s = t.elapsed().as_secs_f64();
        match p {
            Ok(p) => {
                let mut h: u64 = 0xcbf29ce484222325;
                for s in &p.series {
                    for b in s.with.iter().chain(&s.without) {
                        for v in [b.p05, b.p25, b.p50, b.p75, b.p95] {
                            h = (h ^ v.to_bits()).wrapping_mul(0x100000001b3);
                        }
                    }
                }
                println!("preview {k}: {s:.2} s, hash {h:016x}");
            }
            Err(e) => println!("preview {k}: {e}"),
        }
    }
    if let Some(line) = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|t| t.lines().find(|l| l.starts_with("VmHWM")).map(String::from))
    {
        println!("peak memory {line}");
    }
}
