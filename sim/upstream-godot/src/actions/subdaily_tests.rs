//! Sub-daily hydrology in the game (`subdaily_game.rs`): flash-flood peaks of small catchments
//! against the observed instantaneous peaks (eHYD), on the exported Ybbs at Greimpersdorf.

use super::*;

/// Annual maxima 2006-2019 of the daily outflow and of the hourly peak of `units`, and the
/// seconds the run took; `nested` false removes the hourly step.
fn peak_run(
    dir: &std::path::Path,
    units: &[usize],
    nested: bool,
) -> (Vec<Vec<f64>>, Vec<Vec<f64>>, f64, f64) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut c, mut g) = Campaign::load(dir, &root.join("regions"), "austria", 1).unwrap();
    if !nested {
        g.basin_mut().subdaily = None;
    }
    let t0 = std::time::Instant::now();
    let years: Vec<i32> = (2006..=2019).collect();
    let mut daily = vec![vec![0.0f64; years.len()]; units.len()];
    let mut hourly = vec![vec![0.0f64; years.len()]; units.len()];
    let mut runoff = 0.0;
    loop {
        c.state.status = GameStatus::Running;
        if g.current_date().is_none() {
            break;
        }
        let out = c.advance(&mut g).unwrap();
        if out.year > 2019 {
            break;
        }
        if out.year < 2006 {
            continue;
        }
        let y = (out.year - 2006) as usize;
        runoff += out.report.discharge_mm;
        for (k, &u) in units.iter().enumerate() {
            for d in &out.report.daily_unit_outflow_m3s {
                daily[k][y] = daily[k][y].max(d[u]);
            }
            if let Some(Some(p)) = g.subdaily.season.get(u) {
                hourly[k][y] = hourly[k][y].max(p.peak_m3s);
            }
        }
    }
    (daily, hourly, t0.elapsed().as_secs_f64(), runoff)
}

#[test]
#[ignore = "plays the Ybbs at Greimpersdorf to 2019 twice (minutes)"]
fn measure_flash_flood_peaks_against_ehyd() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("data/export/ybbs-greimpersdorf");
    if !dir.exists() {
        return;
    }
    // Ois at Lunz am See (HZB 209551, 117.9 km2) in unit 21 (114.1 km2 upstream), Kleine Ybbs at
    // Ybbsitz (HZB 209130, 98.5 km2) in unit 15 (107.6 km2); mean annual maxima 2006-2019 of the
    // monthly maxima of the instantaneous flow and of the daily means (eHYD, CC BY 4.0).
    // Last number: median of the yearly ratios of the two maxima.
    let gauges = [
        ("Ois at Lunz am See", 21usize, 96.2, 61.5, 1.62),
        ("Kleine Ybbs at Ybbsitz", 15, 67.5, 34.2, 1.92),
    ];
    let units: Vec<usize> = gauges.iter().map(|g| g.1).collect();
    let (daily, hourly, secs, runoff) = peak_run(&dir, &units, true);
    let (daily0, _, secs0, runoff0) = peak_run(&dir, &units, false);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    for (k, (name, u, obs_inst, obs_daily, obs_ratio)) in gauges.iter().enumerate() {
        let ratios: Vec<f64> = hourly[k]
            .iter()
            .zip(&daily[k])
            .map(|(h, d)| h / d.max(1e-9))
            .collect();
        let mut sorted = ratios.clone();
        sorted.sort_by(f64::total_cmp);
        println!(
            "{name} (unit {u}): mean annual max 2006-2019, hourly peak {:.1} m3/s (observed instantaneous {obs_inst}), daily {:.1} (without nesting {:.1}; observed {obs_daily}); median yearly ratio hourly / daily {:.2} (observed {obs_ratio})",
            mean(&hourly[k]),
            mean(&daily[k]),
            mean(&daily0[k]),
            sorted[sorted.len() / 2],
        );
        assert!(mean(&hourly[k]) > mean(&daily[k]));
    }
    println!(
        "outlet runoff 2006-2019: {runoff:.0} mm with nesting, {runoff0:.0} mm without; run {secs:.1} s with, {secs0:.1} s without"
    );
}
