//! Times loading a package, playing seasons and a preview (baseline for the GPU core).
//!
//! Usage: season_bench <package dir> [seasons] [members]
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
    let action = Action::Wells {
        unit,
        capacity_m3d: 1000.0,
    };
    let t = Instant::now();
    let p = c.preview(&g, &action);
    println!(
        "preview: {:.2} s {:?}",
        t.elapsed().as_secs_f64(),
        p.as_ref().err()
    );
    if let Ok(p) = &p {
        let mut h: u64 = 0xcbf29ce484222325;
        for s in &p.series {
            for b in s.with.iter().chain(&s.without) {
                for v in [b.p05, b.p25, b.p50, b.p75, b.p95] {
                    h = (h ^ v.to_bits()).wrapping_mul(0x100000001b3);
                }
            }
        }
        println!("preview hash {h:016x}");
    }
}
