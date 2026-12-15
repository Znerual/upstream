//! The land phase on the GPU against the CPU on a package: plays it passively for some years with
//! both and compares the daily outflow of every unit, the outlet discharge against the gauge record
//! (KGE), the water balance of every season (`SeasonReport::balance_error_mm`) and, with a second
//! GPU run, the determinism. The game runs its seasons on the CPU; here the GPU engine of the
//! previews is attached to the game's basin, which checks it over decades.
//!
//! Usage: path_compare <package dir> <years> [out csv]
//!
//! `UPSTREAM_GPU_MODEL=cpu` (the default here) draws the hours of the rain on the CPU, so that the
//! difference is the precision of the GPU land phase alone; `UPSTREAM_GPU_MODEL=gpu` draws them on
//! the GPU as the previews do.
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use upstream_godot::actions::Campaign;
use upstream_sim::land_batch::{LandEngine, LandHandle};
use upstream_sim::metrics::kge;

struct Run {
    /// Daily outflow of every unit, m3/s.
    daily: Vec<Vec<f64>>,
    outlet: Vec<f64>,
    observed: Vec<f64>,
    /// Per season: balance error, precipitation, discharge, mm; and the start year.
    seasons: Vec<(i32, f64, f64, f64)>,
    season_s: Vec<f64>,
    label: String,
}

fn play(dir: &Path, compute: &str, years: i32, gpu_model_cpu: bool) -> Run {
    // SAFETY: single-threaded at this point; the variable is read by the load below.
    unsafe {
        std::env::set_var("UPSTREAM_COMPUTE", compute);
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut c, mut g) = Campaign::load(dir, &root.join("regions"), "austria", 1).unwrap();
    if let Some(engine) = g.compute.engine.clone() {
        let mut handle = LandHandle::new(engine as Arc<dyn LandEngine>);
        handle.engine_hours = !gpu_model_cpu;
        g.basin_mut().land_engine = Some(handle);
    }
    let label = g.compute.label();
    let start = g.current_date().map_or(0, |d| d.year);
    let mut run = Run {
        daily: Vec::new(),
        outlet: Vec::new(),
        observed: Vec::new(),
        seasons: Vec::new(),
        season_s: Vec::new(),
        label,
    };
    while let Some(d) = g.current_date() {
        if d.year >= start + years {
            break;
        }
        let t = Instant::now();
        let Ok(out) = c.advance(&mut g) else { break };
        run.season_s.push(t.elapsed().as_secs_f64());
        let r = &out.report;
        run.seasons.push((
            r.start.year,
            r.balance_error_mm(),
            r.precipitation_mm,
            r.discharge_mm,
        ));
        run.daily.extend(r.daily_unit_outflow_m3s.iter().cloned());
        run.outlet.extend(r.daily_discharge_m3s.iter().copied());
        run.observed.extend(r.daily_observed_m3s.iter().copied());
    }
    run
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = Path::new(&args[1]);
    let years: i32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10);
    let gpu_model_cpu = std::env::var("UPSTREAM_GPU_MODEL").map_or(true, |v| v != "gpu");
    let cpu = play(dir, "cpu", years, false);
    let gpu = play(dir, "gpu", years, gpu_model_cpu);
    // PATH_COMPARE_REPEAT=0 skips the second GPU run (the determinism check).
    let repeat = std::env::var("PATH_COMPARE_REPEAT").map_or(true, |v| v != "0");
    let again = repeat.then(|| play(dir, "gpu", years, gpu_model_cpu));
    println!(
        "{}: {} days; {} against {} (GPU model: {})",
        dir.display(),
        cpu.daily.len(),
        gpu.label,
        cpu.label,
        if gpu_model_cpu {
            "hours from the CPU"
        } else {
            "hours from the GPU"
        }
    );
    // Daily outflow of every unit: largest difference relative to the unit's largest flow.
    let units = cpu.daily.first().map_or(0, Vec::len);
    let mut peak = vec![1e-9f64; units];
    for d in &cpu.daily {
        for (p, q) in peak.iter_mut().zip(d) {
            *p = p.max(q.abs());
        }
    }
    let (mut worst, mut worst_unit, mut sum_rel, mut n_rel) = (0.0f64, 0, 0.0, 0usize);
    for (a, b) in cpu.daily.iter().zip(&gpu.daily) {
        for (u, (x, y)) in a.iter().zip(b).enumerate() {
            let r = (x - y).abs() / peak[u];
            if r > worst {
                worst = r;
                worst_unit = u;
            }
            sum_rel += r;
            n_rel += 1;
        }
    }
    println!(
        "daily outflow, all units: largest difference {worst:.2e} of the unit's peak (unit {worst_unit}), mean {:.2e}",
        sum_rel / n_rel.max(1) as f64
    );
    let k_cpu = kge(&cpu.outlet, &cpu.observed);
    let k_gpu = kge(&gpu.outlet, &gpu.observed);
    println!(
        "outlet KGE against the gauge: CPU {:.5}, GPU {:.5}, difference {:.2e} (r {:.5}/{:.5}, alpha {:.5}/{:.5}, beta {:.5}/{:.5})",
        k_cpu.kge,
        k_gpu.kge,
        k_gpu.kge - k_cpu.kge,
        k_cpu.r,
        k_gpu.r,
        k_cpu.alpha,
        k_gpu.alpha,
        k_cpu.beta,
        k_gpu.beta
    );
    let max_abs = |v: &[(i32, f64, f64, f64)]| v.iter().fold(0.0f64, |a, s| a.max(s.1.abs()));
    let mean_p = cpu.seasons.iter().map(|s| s.2).sum::<f64>() / cpu.seasons.len().max(1) as f64;
    println!(
        "season water balance: largest error CPU {:.2e} mm, GPU {:.2e} mm (mean season precipitation {mean_p:.0} mm); seasons {}",
        max_abs(&cpu.seasons),
        max_abs(&gpu.seasons),
        cpu.seasons.len()
    );
    let mut dq = 0.0f64;
    for (a, b) in cpu.seasons.iter().zip(&gpu.seasons) {
        dq = dq.max((a.3 - b.3).abs() / a.3.abs().max(1e-9));
    }
    println!("season outlet discharge: largest relative difference {dq:.2e}");
    if let Some(again) = &again {
        let same = gpu.daily == again.daily && gpu.seasons == again.seasons;
        println!(
            "GPU run to run: {}",
            if same { "identical" } else { "DIFFERENT" }
        );
    }
    let mean_s = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    println!(
        "mean season time: CPU {:.3} s, GPU {:.3} s",
        mean_s(&cpu.season_s),
        mean_s(&gpu.season_s)
    );
    if let Some(out) = args.get(3) {
        let mut csv = String::from(
            "year,season,balance_cpu_mm,balance_gpu_mm,discharge_cpu_mm,discharge_gpu_mm,precipitation_mm\n",
        );
        for (k, (a, b)) in cpu.seasons.iter().zip(&gpu.seasons).enumerate() {
            csv.push_str(&format!(
                "{},{},{:.3e},{:.3e},{:.4},{:.4},{:.2}\n",
                a.0,
                k % 4,
                a.1,
                b.1,
                a.3,
                b.3,
                a.2
            ));
        }
        std::fs::write(out, csv).unwrap();
    }
}
