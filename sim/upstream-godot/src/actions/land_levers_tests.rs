//! Tests of the land levers in the game loop (`land_levers.rs`) on the synthetic four-unit
//! package with land cover, quality, wetlands with peat and the sediment layer.

use super::landscape_tests::{Fixture, campaign_with_package};
use super::tests::package;
use super::*;

fn levers_campaign(f: &Fixture) -> (Campaign, Game) {
    campaign_with_package(f, 1.0, package(8))
}

#[test]
fn buffer_strips_reach_sediment_quality_and_shade() {
    let f = Fixture::new(
        "levers-strips",
        &[
            "landcover",
            "quality",
            "sediment",
            "wetlands",
            "wetland-peat",
        ],
    );
    let (mut c, mut g) = levers_campaign(&f);
    assert!(c.strip_ha(&g, 1) > 0.5);
    let order = Action::BufferStrip {
        unit: 1,
        units: 0.0,
    };
    let q = c.quote(&g, &order).unwrap();
    assert!(
        q.effect.contains("strips") && q.running_meur_year > 0.0,
        "{q:?}"
    );
    c.plan(&g, order).unwrap();
    assert!(
        c.quote(
            &g,
            &Action::BufferStrip {
                unit: 1,
                units: 0.0
            }
        )
        .unwrap_err()
        .contains("already")
    );
    let mut worst = 0.0f64;
    for _ in 0..4 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
    }
    assert!(worst < 1e-3, "balance error {worst} mm");
    let l = *c.levers_of(1).unwrap();
    assert!(l.buffered > 0.99 && l.retention[0] > 0.8 && l.retention[1] > 0.7);
    assert!(l.shade_k > 0.5 && l.shade_k <= 1.5);
    let basin = g.basin();
    assert!(basin.sediment.as_ref().unwrap().buffer_trap[1] > 0.8);
    assert_eq!(basin.sediment.as_ref().unwrap().buffer_trap[0], 0.0);
    assert!(basin.quality.as_ref().unwrap().shade_k[1] > 0.5);
    // The strips count as the riparian zone of the ecology and in the approval.
    assert!(
        c.flood_land_shocks(&g)
            .iter()
            .any(|s| s.label == "buffer strips" && s.points > 0.0)
    );
    let rows = crate::land_levers_view::extra_rows(&g, "nitrate", 1);
    assert!(
        rows.iter()
            .any(|r| r.0 == "Buffer strips" && r.1.contains("hold back"))
    );
}

#[test]
fn drainage_ban_lets_drains_fail_and_refuses_wetland_drainage() {
    let f = Fixture::new("levers-drains", &["landcover", "quality", "wetlands"]);
    let (mut c, mut g) = levers_campaign(&f);
    let start = c.drained[2];
    let path = LandscapeRules::shared().drainage.at(2000.5);
    assert!((start - path).abs() < 0.01, "{start} vs {path}");
    assert!(g.basin().drainage[2] > 0.0 && g.basin().drain_capture > 0.0);
    c.plan_policy("drainage_ban", 1.0, None).unwrap();
    let mut worst = 0.0f64;
    for _ in 0..16 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
    }
    assert!(worst < 1e-3, "balance error {worst} mm");
    let now = c.drained[2];
    // Slowly: drains fail over their service life (30 years), not at once.
    assert!(now < start && now > 0.5 * start, "{now} vs {start}");
    // Draining a wetland is refused while the ban is in force.
    let drain = Action::Wetland {
        unit: 2,
        share: 0.0,
        units: 0.0,
    };
    let err = c.quote(&g, &drain).unwrap_err();
    assert!(err.contains("drainage ban"), "{err}");
}

#[test]
fn restoring_wetland_on_peat_lowers_its_emissions_and_nitrate() {
    let f = Fixture::new(
        "levers-peat",
        &[
            "landcover",
            "quality",
            "wetlands",
            "wetland-potential",
            "wetland-peat",
        ],
    );
    let (mut c, mut g) = levers_campaign(&f);
    let before = *c.levers_of(2).unwrap();
    assert!(before.peat.drained_grassland_ha + before.peat.drained_cropland_ha > 1.0);
    assert!(before.peat_t_co2e > 0.0 && before.peat_n_kg > 0.0);
    let order = Action::Wetland {
        unit: 2,
        share: 0.12,
        units: 0.0,
    };
    let q = c.quote(&g, &order).unwrap();
    assert!(q.effect.contains("peat"), "{}", q.effect);
    c.plan(&g, order).unwrap();
    for _ in 0..4 {
        c.advance(&mut g).unwrap();
    }
    let after = *c.levers_of(2).unwrap();
    assert!(after.peat.rewetted_ha > 0.0);
    // The change against the land of the start enters the country's emissions.
    assert_eq!(before.peat_change_t_co2e, 0.0);
    assert!(after.peat_change_t_co2e < 0.0);
    assert!((after.peat_change_t_co2e - (after.peat_t_co2e - before.peat_t_co2e)).abs() < 1e-6);
    if c.owners.is_own(2) {
        assert!(c.peat_change_t() < 0.0);
    }
    assert!(after.peat_t_co2e < before.peat_t_co2e);
    assert!(after.peat_n_kg < before.peat_n_kg);
    assert!(crate::land_levers_view::peat_history(&g, 2).len() >= 4);
    let rows = crate::land_levers_view::extra_rows(&g, "wetlands", 2);
    assert!(rows.iter().any(|r| r.0 == "Peat emissions"));
}

/// Figures of one measurement run.
#[derive(Debug, Default)]
struct LeverRun {
    nitrate_n: f64,
    phosphorus: f64,
    sediment_t: f64,
    peak_m3s: f64,
    good_share: f64,
    water_temp_max: f64,
    peat_t_co2e: f64,
    seasons: usize,
}

/// Plays `seasons` on an exported package after `setup` and measures from season `from` on: the
/// outlet's season-mean nitrate-N and phosphorus, the sediment leaving the outlet (t a year), the
/// mean annual peak flow at the outlet, the share of the player's river reaches in good or high
/// ecological status at the end, the warmest season-maximum water temperature of the farmland
/// reaches, and the national peat emissions.
fn lever_run(
    dir: &std::path::Path,
    seasons: usize,
    from: usize,
    setup: impl Fn(&mut Campaign, &Game),
) -> LeverRun {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut c, mut g) = Campaign::load(dir, &root.join("regions"), "austria", 1).unwrap();
    setup(&mut c, &g);
    let outlet = g.package().outlet;
    let mut run = LeverRun {
        water_temp_max: f64::NEG_INFINITY,
        ..LeverRun::default()
    };
    let (mut year, mut ymax, mut peaks) = (0, 0.0f64, Vec::new());
    let exported = |g: &Game| {
        g.basin()
            .sediment
            .as_ref()
            .map_or(0.0, |s| s.budget.exported)
    };
    let mut sed0 = 0.0;
    for s in 0..seasons {
        let out = c.advance(&mut g).unwrap().clone();
        assert!(out.report.balance_error_mm().abs() < 1e-3);
        if s + 1 == from {
            sed0 = exported(&g);
        }
        if s < from {
            continue;
        }
        if out.year != year {
            if year != 0 {
                peaks.push(ymax);
            }
            year = out.year;
            ymax = 0.0;
        }
        for d in &out.report.daily_unit_outflow_m3s {
            ymax = ymax.max(d[outlet]);
        }
        // Warmest water at the end of a season over the farmland reaches (end of August in summer).
        if let Some(t) = g.last_truth() {
            let farm = |u: usize| {
                g.facts
                    .levers
                    .get(u)
                    .is_some_and(|l| l.retention[0] > 0.0 || c.strip_ha(&g, u) > 0.5)
            };
            for (u, x) in t.concentration.iter().enumerate() {
                if farm(u) {
                    run.water_temp_max = run.water_temp_max.max(x.temp_c);
                }
            }
        }
        run.nitrate_n += out
            .report
            .unit_nitrate_n_mg_l
            .get(outlet)
            .copied()
            .unwrap_or(0.0);
        run.phosphorus += out
            .report
            .unit_phosphorus_mg_l
            .get(outlet)
            .copied()
            .unwrap_or(0.0);
        run.seasons += 1;
    }
    let n = run.seasons.max(1) as f64;
    run.nitrate_n /= n;
    run.phosphorus /= n;
    run.sediment_t = (exported(&g) - sed0) / (n / 4.0);
    run.peak_m3s = peaks.iter().sum::<f64>() / peaks.len().max(1) as f64;
    let classes: Vec<u8> = g.facts.ecology.iter().filter_map(|r| r.class).collect();
    run.good_share =
        classes.iter().filter(|&&k| k <= 2).count() as f64 / classes.len().max(1) as f64;
    run.peat_t_co2e = c.peat_emissions_t();

    run
}

/// Measurement on the exported packages (`UPSTREAM_DATA`, default both Ybbs packages): the same
/// weather with no lever, buffer strips on every unit with streams beside fields, no field drains
/// (the end state of a drainage ban), and every drained peat soil rewetted. Prints the figures of
/// the validation entry. Run with `UPSTREAM_DEV_KEEP_OFFICE=1 cargo test --release -p
/// upstream-godot measure_land_levers -- --include-ignored --nocapture`
/// (`UPSTREAM_SEASONS_CHECK` seasons, default 48).
#[test]
#[ignore = "needs the exported game packages"]
fn measure_land_levers_on_the_packages() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dirs: Vec<std::path::PathBuf> = match std::env::var("UPSTREAM_DATA") {
        Ok(d) => vec![d.into()],
        Err(_) => vec![
            root.join("data/export/ybbs-opponitz"),
            root.join("data/export/ybbs-greimpersdorf"),
        ],
    };
    let seasons: usize = std::env::var("UPSTREAM_SEASONS_CHECK")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(48);
    for dir in dirs {
        let base = lever_run(&dir, seasons, 8, |_, _| {});
        let strips = lever_run(&dir, seasons, 8, |c, g| {
            for u in 0..c.units {
                let _ = c.plan(
                    g,
                    Action::BufferStrip {
                        unit: u,
                        units: 0.0,
                    },
                );
            }
        });
        let undrained = lever_run(&dir, seasons, 8, |c, g| {
            c.scape.rules.drainage.path = vec![[1900.0, 0.0]];
            c.init_land_levers_for_tests(g);
        });
        let peat = lever_run(&dir, seasons, 8, |c, g| {
            for u in 0..c.units {
                let Some(peat_ha) = c.peat_ha(g, u) else {
                    continue;
                };
                let Some(ls) = g.landscape.as_ref() else {
                    continue;
                };
                let area = g.package().reaches[u].area_km2 * 100.0;
                let start = ls.wetland_start(u);
                let share = (start + (peat_ha / area - start).max(0.0)).min(1.0);
                if share > start + 1e-4 {
                    let _ = c.plan(
                        g,
                        Action::Wetland {
                            unit: u,
                            share,
                            units: 0.0,
                        },
                    );
                }
            }
        });
        println!("package {}", dir.display());
        for (name, r) in [
            ("no lever", &base),
            ("buffer strips", &strips),
            ("no field drains", &undrained),
            ("peat rewetted", &peat),
        ] {
            println!(
                "{name:16} nitrate-N {:.3} mg/L, P {:.4} mg/L, sediment {:.0} t/yr, peak {:.1} m3/s, good or high {:.1} %, warmest farmland reach at a season end {:.2} C, peat {:.0} t CO2e/yr ({} seasons)",
                r.nitrate_n,
                r.phosphorus,
                r.sediment_t,
                r.peak_m3s,
                100.0 * r.good_share,
                r.water_temp_max,
                r.peat_t_co2e,
                r.seasons
            );
        }
    }
}
