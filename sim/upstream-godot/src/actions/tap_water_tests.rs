//! Drinking-water nitrate on the exported Ybbs packages against the groundwater monitoring
//! (`docs/modules/quality.md`; validation entry "Tap-water nitrate and lateral aquifer
//! transport"). Ignored: needs `data/export/ybbs-*`.

use super::*;

/// Plays a package to the end of `to_year` and returns per unit the mean tap-water nitrate of
/// the seasons from `from_year` on, mg NO3/L (NaN where no water is supplied), and the area-
/// weighted aquifer nitrate of the cells outside karst at the end, mg NO3/L.
fn tap_water_run(dir: &std::path::Path, from_year: i32, to_year: i32) -> (Vec<f64>, f64, f64) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut c, mut g) = Campaign::load(dir, &root.join("regions"), "austria", 1).unwrap();
    let n = c.units;
    let (mut sum, mut count) = (vec![0.0; n], vec![0.0; n]);
    let outlet = g.package().outlet;
    let (mut river, mut seasons) = (0.0, 0.0f64);
    loop {
        // The measurement plays on when the player loses office or money.
        c.state.status = GameStatus::Running;
        if g.current_date().is_none() {
            break;
        }
        let out = c.advance(&mut g).unwrap();
        let year = out.year;
        if year > to_year {
            break;
        }
        if year < from_year {
            continue;
        }
        river += out
            .report
            .unit_nitrate_n_mg_l
            .get(outlet)
            .copied()
            .unwrap_or(0.0);
        seasons += 1.0;
        let ls = g.landscape.as_ref().unwrap();
        for u in 0..n {
            if let Some(s) = ls.last_nodes.get(u).filter(|s| s.days > 0) {
                sum[u] += s.nitrate_mean;
                count[u] += 1.0;
            }
        }
    }
    let b = g.basin();
    let (mut mass, mut area) = (0.0, 0.0);
    if let (Some(a), Some(q)) = (b.aquifer.as_ref(), b.quality.as_ref()) {
        let gq = q.groundwater.as_ref().unwrap();
        for (u, cell) in a.cells.iter().enumerate() {
            let w = &q.gw_water[u];
            if w.karst_share > 0.5 || w.cell_volume < 1.0e5 {
                continue;
            }
            let (c_n, _) = gq.cell_concentration(u, w.cell_volume);
            mass += upstream_sim::quality::aquifer::nitrate_n_to_no3(c_n) * cell.area_m2;
            area += cell.area_m2;
        }
    }
    let tap = sum
        .iter()
        .zip(&count)
        .map(|(s, k)| if *k > 0.0 { s / k } else { f64::NAN })
        .collect();
    let river_no3 = upstream_sim::quality::aquifer::nitrate_n_to_no3(river / seasons.max(1.0));
    (tap, mass / area.max(1.0), river_no3)
}

#[test]
#[ignore = "plays both Ybbs packages to 2019 (minutes)"]
fn measure_tap_water_nitrate_on_the_packages() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in ["ybbs-greimpersdorf", "ybbs-opponitz"] {
        let dir = root.join("data/export").join(name);
        if !dir.exists() {
            continue;
        }
        let (tap, aquifer, river) = tap_water_run(&dir, 2015, 2019);
        let valid: Vec<f64> = tap.iter().copied().filter(|x| x.is_finite()).collect();
        let mut sorted = valid.clone();
        sorted.sort_by(f64::total_cmp);
        println!(
            "{name}: tap nitrate 2015-2019, {} units: median {:.1}, max {:.1} mg NO3/L; aquifer cells outside karst {aquifer:.1}, outlet river {river:.2} mg NO3/L",
            valid.len(),
            sorted.get(sorted.len() / 2).copied().unwrap_or(f64::NAN),
            sorted.last().copied().unwrap_or(f64::NAN),
        );
        for (u, t) in tap.iter().enumerate() {
            println!("  unit {u:2}: {t:5.1}");
        }
        // GZUEV groundwater bodies 2015-2019 (BML Nitratbericht 2024, Zusatzband, groundwater
        // body table): NOe Alpenvorland 27.0 mg/L (highest annual mean 31.1), Ybbstal / Ybbser
        // Scheibe 26.9 (35.5), Flyschzone 8.1 (9.9), Noerdliche Kalkalpen 4.5 (5.9). No unit may
        // come near the bug's 150 to 250 mg/L; the lowland units stay within twice the highest
        // monitored mean (the model is about 1.5 times high there, docs/modules/quality.md).
        assert!(sorted.last().copied().unwrap_or(0.0) < 2.0 * 35.5);
        assert!(sorted[sorted.len() / 2] < 10.0);
    }
}
