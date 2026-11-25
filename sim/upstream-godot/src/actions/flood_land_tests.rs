//! Tests of the floodplain, polder, storm-water and soil orders in the game loop
//! (`flood_land.rs`) on the synthetic four-unit package with land cover and the quality chain.

use super::landscape_tests::{Fixture, campaign_with_package};
use super::tests::package;
use super::*;
use upstream_game::summary::FloodFrequency;

/// Campaign on the synthetic package with land cover and quality, optionally with the layered
/// soil; the flood statistics of every unit are placed below the first season's peaks so that the
/// synthetic rivers flood (as in `costs.rs`).
fn flood_campaign(f: &Fixture, layered: bool) -> (Campaign, Game) {
    let mut pack = package(8);
    if layered {
        pack.params.land.layers = Some(upstream_sim::soil::SoilLayers {
            infiltration_capacity_mm: 40.0,
            ..upstream_sim::soil::SoilLayers::default()
        });
    }
    let (mut c, mut g) = campaign_with_package(f, 1.0, pack);
    // The synthetic brooks are tiny: widen the restorable strip so that orders above the
    // minimum fit.
    c.scape.rules.floodplain.width_per_sqrt_flow = 200.0;
    let first = c.advance(&mut g).unwrap().clone();
    for u in 0..4 {
        let peak = first
            .report
            .daily_unit_outflow_m3s
            .iter()
            .map(|d| d[u])
            .fold(0.0, f64::max);
        c.flood_stats[u] = Some(FloodFrequency {
            loc: 0.3 * peak,
            scale: 0.1 * peak,
            shape: 0.0,
        });
    }
    (c, g)
}

/// Plays `seasons` after `setup`; returns the flood repair paid, the highest daily flow of
/// `unit`, the aquifer recharge of `unit` (mm) and the worst balance error (mm).
fn play(
    f: &Fixture,
    unit: usize,
    seasons: usize,
    setup: impl Fn(&mut Campaign, &Game),
) -> (f64, f64, f64, f64) {
    let (mut c, mut g) = flood_campaign(f, false);
    setup(&mut c, &g);
    let (mut repair, mut highest, mut recharge, mut worst) = (0.0, 0.0f64, 0.0, 0.0f64);
    for _ in 0..seasons {
        let before = g.basin().aquifer.as_ref().map(|a| a.head[unit]);
        let out = c.advance(&mut g).unwrap();
        repair += out.turn.budget.flood_repair;
        worst = worst.max(out.report.balance_error_mm().abs());
        for d in &out.report.daily_unit_outflow_m3s {
            highest = highest.max(d[unit]);
        }
        let _ = before;
    }
    if let Some(a) = g.basin().aquifer.as_ref() {
        recharge = a.head[unit];
    }
    (repair, highest, recharge, worst)
}

/// A reconnected floodplain and a polder on the headwater: after their build time the peaks of
/// the unit fall, the water fund repairs less, the aquifer below gains, the water balance closes.
#[test]
fn floodplain_and_polder_lower_peaks_and_flood_repair() {
    let f = Fixture::new("floodplain", &["landcover", "quality"]);
    let (open_repair, open_peak, open_head, _) = play(&f, 0, 14, |_, _| {});
    let order = |c: &mut Campaign, g: &Game| {
        let potential = c.floodplain_potential_ha(g, 0).unwrap();
        assert!(potential > 10.0, "potential {potential} ha");
        let plain = Action::Floodplain {
            unit: 0,
            hectares: 0.6 * potential,
            polder: false,
        };
        let q = c.quote(g, &plain).unwrap();
        assert!(
            q.capex_meur > 0.0 && q.effect.contains("Reconnects"),
            "{q:?}"
        );
        assert!(q.effect.contains("Environmental groups"), "{}", q.effect);
        c.plan(g, plain).unwrap();
        let polder = Action::Floodplain {
            unit: 0,
            hectares: 0.4 * potential - 0.01,
            polder: true,
        };
        let q = c.quote(g, &polder).unwrap();
        assert!(q.effect.contains("polder"), "{}", q.effect);
        c.plan(g, polder).unwrap();
    };
    let (repair, peak, head, worst) = play(&f, 0, 14, order);
    assert!(worst < 1e-3, "balance error {worst} mm");
    assert!(open_repair > 0.0, "the synthetic river must flood");
    assert!(peak < 0.97 * open_peak, "peak {peak} vs {open_peak}");
    assert!(repair < open_repair, "repair {repair} vs {open_repair}");
    assert!(head > open_head, "aquifer head {head} vs {open_head}");
}

#[test]
fn floodplain_orders_are_bounded_by_the_restorable_floodplain() {
    let f = Fixture::new("plain-bounds", &["landcover", "quality"]);
    let (mut c, g) = flood_campaign(&f, false);
    let potential = c.floodplain_potential_ha(&g, 3).unwrap();
    let too_big = Action::Floodplain {
        unit: 3,
        hectares: potential + 1.0,
        polder: false,
    };
    assert!(c.quote(&g, &too_big).unwrap_err().contains("restorable"));
    let tiny = Action::Floodplain {
        unit: 3,
        hectares: 1.0,
        polder: false,
    };
    assert!(c.quote(&g, &tiny).unwrap_err().contains("at least"));
    c.plan(
        &g,
        Action::Floodplain {
            unit: 3,
            hectares: potential - 4.0,
            polder: false,
        },
    )
    .unwrap();
    // The ordered hectares count against a polder on the same land.
    let polder = Action::Floodplain {
        unit: 3,
        hectares: 10.0,
        polder: true,
    };
    assert!(c.quote(&g, &polder).unwrap_err().contains("left"));
    // Without flood statistics there is no floodplain to reconnect.
    c.flood_stats[1] = None;
    let none = Action::Floodplain {
        unit: 1,
        hectares: 10.0,
        polder: false,
    };
    assert!(c.quote(&g, &none).unwrap_err().contains("flood record"));
}

/// Storm-water orders: limits and reasons, the retention basin and the disconnected roofs reach
/// the basin, the overflow factor reaches the quality chain, the balance stays closed.
#[test]
fn storm_water_orders_reach_the_basin_and_the_overflows() {
    let f = Fixture::new("storm", &["landcover", "quality"]);
    let (mut c, mut g) = flood_campaign(&f, true);
    let unit = 3;
    assert!(c.sealed_ha(&g, unit) > 1.0);
    let order = |measure: &str, share: f64| Action::StormWater {
        unit,
        measure: measure.into(),
        share,
        units: 0.0,
    };
    assert!(
        c.quote(&g, &order("retention", 0.5))
            .unwrap_err()
            .contains("at most")
    );
    assert!(
        c.quote(&g, &order("pumps", 0.1))
            .unwrap_err()
            .contains("unknown")
    );
    // Unit 1 has no wastewater plant: nothing to separate.
    let sep1 = Action::StormWater {
        unit: 1,
        measure: "separation".into(),
        share: 0.2,
        units: 0.0,
    };
    assert!(
        c.quote(&g, &sep1)
            .unwrap_err()
            .contains("no wastewater plant")
    );
    for m in ["retention", "unsealing", "separation"] {
        let q = c.quote(&g, &order(m, 0.25)).unwrap();
        assert!(q.capex_meur > 0.0, "{m}: {q:?}");
        c.plan(&g, order(m, 0.25)).unwrap();
    }
    // Unsealing is capped below the whole sealed area.
    c.plan(&g, order("unsealing", 0.25)).unwrap();
    assert!(
        c.quote(&g, &order("unsealing", 0.25))
            .unwrap_err()
            .contains("at most")
    );
    let mut worst = 0.0f64;
    for _ in 0..6 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
    }
    assert!(worst < 1e-3, "balance error {worst} mm");
    let w = c.works(None)[unit];
    assert!(
        w.retention > 0.2 && w.unsealing > 0.45 && w.separation > 0.2,
        "{w:?}"
    );
    let basin = g.basin();
    let sb = basin.storm_basins[unit]
        .as_ref()
        .expect("a retention basin");
    // The sealed area follows the land-cover history, so the basin of the last season is close
    // to, not equal to, the size for today's sealed area.
    let expect = w.retention * c.sealed_ha(&g, unit) * 200.0;
    assert!(
        (sb.capacity_m3 - expect).abs() < 0.1 * expect,
        "{} vs {expect}",
        sb.capacity_m3
    );
    // Set at the start of the last season; the condition of the works decayed a little since.
    assert!((basin.landcover.as_ref().unwrap().disconnected(unit) - w.unsealing).abs() < 1e-2);
    // The overflow factor: retention cuts half its share, disconnection and separation all of
    // theirs.
    let factor = c.overflow_factor(&w);
    let want = (1.0 - 0.5 * w.retention) * (1.0 - w.unsealing) * (1.0 - w.separation);
    assert!((factor - want).abs() < 1e-12 && factor < 0.35, "{factor}");
    assert!(c.soil_text(&g, unit).contains("retention"));
}

/// The compaction of the fields follows the path of the rules, a soil-protection law and a
/// soil-care programme pull it down slowly, and the layered soil sheds less of a storm; a
/// package without the layered soil gets the order with the note that nothing changes.
#[test]
fn soil_law_and_soil_care_lower_the_compaction_slowly() {
    let f = Fixture::new("soil", &["landcover", "quality"]);
    let (mut c, mut g) = flood_campaign(&f, true);
    let start = c.field_compaction()[2];
    let path = LandscapeRules::shared().compaction.at(2000.5);
    assert!((start - path).abs() < 0.02, "{start} vs {path}");
    assert!(g.basin().compaction_reference > 0.0);
    let care = Action::SoilCare {
        unit: 2,
        units: 0.0,
    };
    let q = c.quote(&g, &care).unwrap();
    assert!(
        q.effect.contains("wheel lanes") && q.running_meur_year > 0.0,
        "{q:?}"
    );
    assert!(q.effect.contains("Farmers"), "{}", q.effect);
    c.plan(&g, care).unwrap();
    assert!(
        c.quote(
            &g,
            &Action::SoilCare {
                unit: 2,
                units: 0.0
            }
        )
        .unwrap_err()
        .contains("already")
    );
    c.plan_policy("soil_protection", 1.0, None).unwrap();
    let mut worst = 0.0f64;
    for _ in 0..12 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
    }
    assert!(worst < 1e-3, "balance error {worst} mm");
    let (cared, lawful) = (c.field_compaction()[2], c.field_compaction()[3]);
    assert!(
        lawful < start,
        "the law lowers the compaction: {lawful} vs {start}"
    );
    assert!(
        cared < lawful - 0.02,
        "soil care adds to it: {cared} vs {lawful}"
    );
    // Slowly: after three years still above the target of the law and the programme.
    let target = path * (1.0 - 0.4) * (1.0 - 0.6);
    assert!(cared > target + 0.01, "{cared} vs target {target}");
    assert!((g.basin().compaction(2) - cared).abs() < 1e-12);
    assert!(c.soil_text(&g, 2).contains("compacted"));
    assert!(
        c.flood_land_shocks(&g)
            .iter()
            .any(|s| s.group.as_deref() == Some("farmers") && s.points > 0.0)
    );

    // Single-store soil: the order goes through, with the reason why nothing changes.
    let f2 = Fixture::new("soil-bucket", &["landcover"]);
    let (c2, g2) = flood_campaign(&f2, false);
    let q = c2
        .quote(
            &g2,
            &Action::SoilCare {
                unit: 2,
                units: 0.0,
            },
        )
        .unwrap();
    assert!(q.effect.contains("No effect"), "{}", q.effect);
    assert!(!q.warnings.is_empty());
    assert!(c2.soil_text(&g2, 2).contains("no effect"));
}

/// Previews apply the order as if finished: a floodplain lowers the highest daily flow of its
/// unit in the preview ensemble; the soil law previews through its inputs.
#[test]
fn previews_of_the_new_orders_show_the_unit_flows() {
    let f = Fixture::new("plain-preview", &["landcover", "quality"]);
    let (mut c, g) = flood_campaign(&f, true);
    let potential = c.floodplain_potential_ha(&g, 0).unwrap();
    let p = c
        .preview(
            &g,
            &Action::Floodplain {
                unit: 0,
                hectares: potential,
                polder: false,
            },
        )
        .unwrap();
    let peak = p
        .series
        .iter()
        .find(|s| s.label.starts_with("Highest daily flow"))
        .expect("peak series");
    let with: f64 = peak.with.iter().map(|b| b.p50).sum();
    let without: f64 = peak.without.iter().map(|b| b.p50).sum();
    assert!(with < without, "{with} vs {without}");
    assert!(c.preview_policy(&g, "soil_protection", 1.0, None).is_ok());
    assert!(
        c.preview(
            &g,
            &Action::StormWater {
                unit: 3,
                measure: "unsealing".into(),
                share: 0.2,
                units: 0.0
            }
        )
        .is_ok()
    );
}

/// Season figures of one campaign run for the measurement below.
#[derive(Debug, Default)]
struct Run {
    /// Annual maximum daily flow at the outlet and at the watched unit, m3/s, per year.
    outlet_max: Vec<f64>,
    unit_max: Vec<f64>,
    outlet_mean_m3s: f64,
    flood_repair_meur: f64,
    recharge_mm: f64,
    fast_runoff_mm: f64,
    seasons: usize,
}

/// Plays `seasons` of the package in `dir` after `setup`, from the season `from` on recording
/// the outlet and `unit` flows, the flood repair and the recharge.
fn measure_run(
    dir: &std::path::Path,
    seasons: usize,
    from: usize,
    unit: usize,
    setup: impl Fn(&mut Campaign, &Game),
) -> Run {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut c, mut g) = Campaign::load(dir, &root.join("regions"), "austria", 1).unwrap();
    setup(&mut c, &g);
    let mut run = Run::default();
    let (mut year, mut ymax, mut umax) = (0, 0.0f64, 0.0f64);
    let mut days = 0usize;
    for s in 0..seasons {
        let out = c.advance(&mut g).unwrap();
        assert!(out.report.balance_error_mm().abs() < 1e-3);
        if s < from {
            continue;
        }
        if out.year != year {
            if year != 0 {
                run.outlet_max.push(ymax);
                run.unit_max.push(umax);
            }
            year = out.year;
            ymax = 0.0;
            umax = 0.0;
        }
        for d in &out.report.daily_unit_outflow_m3s {
            ymax = ymax.max(d[g.package().outlet]);
            umax = umax.max(d[unit]);
        }
        run.outlet_mean_m3s += out.report.daily_discharge_m3s.iter().sum::<f64>();
        days += out.report.days;
        run.flood_repair_meur += out.turn.budget.flood_repair;
        run.recharge_mm += out.report.recharge_mm;
        run.seasons += 1;
    }
    run.outlet_mean_m3s /= days.max(1) as f64;
    let _ = &mut run.fast_runoff_mm;
    run
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

/// Measurement on an exported package (`UPSTREAM_DATA`, default Greimpersdorf): the same weather
/// with and without floodplain, storm-water and soil orders, and with the compaction path held at
/// the calibration reference. Prints the figures of `docs/validation.md`. Run with
/// `UPSTREAM_DEV_KEEP_OFFICE=1 cargo test --release -p upstream-godot measure_flood_land --
/// --include-ignored --nocapture` (`UPSTREAM_SEASONS_CHECK` seasons, default 160).
#[test]
#[ignore = "needs the exported game package"]
fn measure_flood_land_on_the_package() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/ybbs-greimpersdorf"));
    let seasons: usize = std::env::var("UPSTREAM_SEASONS_CHECK")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(160);
    let from = 16; // after the build times
    // Units: the river with the most restorable floodplain, the towns, the fields.
    let (probe, pg) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    let units = probe.units();
    let own: Vec<usize> = (0..units).filter(|u| probe.owners.is_own(*u)).collect();
    let by = |f: &dyn Fn(usize) -> f64| {
        let mut v: Vec<(usize, f64)> = own.iter().map(|&u| (u, f(u))).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    };
    let plains = by(&|u| probe.floodplain_potential_ha(&pg, u).unwrap_or(0.0));
    let towns = by(&|u| probe.sealed_ha(&pg, u));
    let fields = by(&|u| probe.farmland_ha(&pg, u));
    let watch = plains[0].0;
    println!(
        "package {}: {units} units; floodplain potential (unit, ha) {:?}",
        dir.display(),
        &plains[..plains.len().min(5)]
    );
    println!("sealed (unit, ha) {:?}", &towns[..towns.len().min(5)]);
    println!("farmland (unit, ha) {:?}", &fields[..fields.len().min(5)]);
    let total =
        |v: &[(usize, f64)], min: f64| v.iter().filter(|x| x.1 >= min).map(|x| x.1).sum::<f64>();
    let area_km2: f64 = own.iter().map(|&u| pg.package().reaches[u].area_km2).sum();
    println!(
        "own area {area_km2:.0} km2; restorable floodplain {:.0} ha ({:.2} % of the area), polder volume at 3 m {:.1} Mm3; sealed {:.0} ha (a quarter treated per measure); farmland {:.0} ha",
        total(&plains, 5.0),
        total(&plains, 5.0) / area_km2,
        total(&plains, 10.0) * 3.0e4 / 1e6,
        total(&towns, 1.0),
        total(&fields, 10.0)
    );
    drop((probe, pg));

    let base = measure_run(&dir, seasons, from, watch, |_, _| {});
    // Price of the orders of each scenario (sum of the quotes at the start).
    let price = |orders: &dyn Fn(&Campaign, &Game) -> Vec<Action>| {
        let (c, g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
        let (mut capex, mut running) = (0.0, 0.0);
        for a in orders(&c, &g) {
            if let Ok(q) = c.quote(&g, &a) {
                capex += q.capex_meur;
                running += q.running_meur_year;
            }
        }
        (capex, running)
    };
    let p_plain = price(&|_, _| {
        plains
            .iter()
            .filter(|x| x.1 >= 5.0)
            .map(|&(unit, hectares)| Action::Floodplain {
                unit,
                hectares,
                polder: false,
            })
            .collect()
    });
    let p_polder = price(&|_, _| {
        plains
            .iter()
            .filter(|x| x.1 >= 10.0)
            .map(|&(unit, hectares)| Action::Floodplain {
                unit,
                hectares,
                polder: true,
            })
            .collect()
    });
    let p_soil = price(&|_, _| {
        fields
            .iter()
            .filter(|x| x.1 >= 10.0)
            .map(|&(unit, _)| Action::SoilCare { unit, units: 0.0 })
            .collect()
    });
    println!(
        "prices (capex, running per year, M EUR): floodplain {p_plain:.1?}, polder {p_polder:.1?}, soil care {p_soil:.2?}"
    );
    // Floodplains: every own unit's whole restorable floodplain reconnected.
    let plain = measure_run(&dir, seasons, from, watch, |c, g| {
        for (u, ha) in &plains {
            if *ha >= 5.0 {
                c.plan(
                    g,
                    Action::Floodplain {
                        unit: *u,
                        hectares: *ha,
                        polder: false,
                    },
                )
                .unwrap();
            }
        }
    });
    // Polders on the same land instead.
    let polder = measure_run(&dir, seasons, from, watch, |c, g| {
        for (u, ha) in &plains {
            if *ha >= 10.0 {
                c.plan(
                    g,
                    Action::Floodplain {
                        unit: *u,
                        hectares: *ha,
                        polder: true,
                    },
                )
                .unwrap();
            }
        }
    });
    // Storm water: retention, disconnection and separation for a quarter of every town's sealed
    // area (where the unit allows it).
    let storm = measure_run(&dir, seasons, from, watch, |c, g| {
        for (u, ha) in &towns {
            if *ha < 1.0 {
                continue;
            }
            for m in ["retention", "unsealing", "separation"] {
                let _ = c.plan(
                    g,
                    Action::StormWater {
                        unit: *u,
                        measure: m.into(),
                        share: 0.25,
                        units: 0.0,
                    },
                );
            }
        }
    });
    // Soil: the strict law and a programme on every unit with fields.
    let soil = measure_run(&dir, seasons, from, watch, |c, g| {
        c.plan_policy("soil_protection", 1.0, None).unwrap();
        for (u, ha) in &fields {
            if *ha >= 10.0 {
                c.plan(
                    g,
                    Action::SoilCare {
                        unit: *u,
                        units: 0.0,
                    },
                )
                .unwrap();
            }
        }
    });
    // No compaction path: the fields stay at the calibration reference.
    let flat = measure_run(&dir, seasons, from, watch, |c, _| {
        let r = c.scape.rules.compaction.reference();
        c.scape.rules.compaction.path = vec![[1900.0, r]];
    });
    let line = |name: &str, r: &Run| {
        println!(
            "{name:>10}: outlet annual max {:.1} m3/s (largest {:.1}), unit {watch} annual max {:.2} m3/s, outlet mean {:.3} m3/s, flood repair {:.1} M EUR, recharge {:.1} mm over {} seasons",
            mean(&r.outlet_max),
            r.outlet_max.iter().cloned().fold(0.0, f64::max),
            mean(&r.unit_max),
            r.outlet_mean_m3s,
            r.flood_repair_meur,
            r.recharge_mm,
            r.seasons
        );
    };
    for (n, r) in [
        ("base", &base),
        ("floodplain", &plain),
        ("polder", &polder),
        ("storm", &storm),
        ("soil", &soil),
        ("no path", &flat),
    ] {
        line(n, r);
    }
    let pct = |a: f64, b: f64| 100.0 * (a - b) / b;
    println!(
        "changes against base: floodplain outlet max {:+.1} %, unit max {:+.1} %, repair {:+.1} %; polder outlet max {:+.1} %, unit max {:+.1} %, repair {:+.1} %; storm outlet max {:+.2} %; soil outlet max {:+.2} %; no path outlet max {:+.2} %",
        pct(mean(&plain.outlet_max), mean(&base.outlet_max)),
        pct(mean(&plain.unit_max), mean(&base.unit_max)),
        pct(plain.flood_repair_meur, base.flood_repair_meur),
        pct(mean(&polder.outlet_max), mean(&base.outlet_max)),
        pct(mean(&polder.unit_max), mean(&base.unit_max)),
        pct(polder.flood_repair_meur, base.flood_repair_meur),
        pct(mean(&storm.outlet_max), mean(&base.outlet_max)),
        pct(mean(&soil.outlet_max), mean(&base.outlet_max)),
        pct(mean(&flat.outlet_max), mean(&base.outlet_max)),
    );
}

/// Measurement on an exported package (`UPSTREAM_DATA`, default Greimpersdorf): runoff of one
/// summer storm (60 mm in a day on a dry soil after the first summer seasons) on the unit with
/// the most farmland, with the field compaction of 1950, of the calibration reference, of 2020,
/// and of 2020 under the strict soil law and a soil-care programme. Prints the figures of
/// `docs/validation.md`. Run with `cargo test --release -p upstream-godot measure_compaction_storm
/// -- --include-ignored --nocapture`.
#[test]
#[ignore = "needs the exported game package"]
fn measure_compaction_storm_on_the_package() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/ybbs-greimpersdorf"));
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    let units = c.units();
    let farm = (0..units)
        .max_by(|a, b| c.farmland_ha(&g, *a).total_cmp(&c.farmland_ha(&g, *b)))
        .unwrap();
    // Play into the first summer (1950: spring, summer).
    for _ in 0..2 {
        c.advance(&mut g).unwrap();
    }
    let rules = LandscapeRules::shared();
    let path = |y: f64| rules.compaction.at(y);
    let reference = rules.compaction.reference();
    let law = rules.compaction.path.last().unwrap()[1]
        * (1.0 - 0.4)
        * (1.0 - rules.soil_care.compaction_cut);
    let storm = |compaction: f64| {
        let mut b = g.basin().clone();
        b.quality = None;
        b.water = None;
        for u in 0..units {
            b.set_compaction(u, compaction);
        }
        let day = upstream_sim::land::Forcing {
            precipitation: 60.0,
            temperature: 20.0,
            pet: 4.0,
        };
        let d = b.step(&vec![day; units]);
        (d.unit_runoff_mm[farm], d.runoff)
    };
    let shares = g.basin().landcover.as_ref().map(|lc| {
        (
            lc.group_share(farm, "crop"),
            lc.group_share(farm, "grass"),
            lc.group_share(farm, "forest"),
        )
    });
    println!(
        "unit {farm}: {:.0} ha farmland, crop/grass/forest shares {shares:?}, layered soil {}",
        c.farmland_ha(&g, farm),
        g.basin().has_layered_soil(farm)
    );
    for (name, comp) in [
        ("1950", path(1950.5)),
        ("reference", reference),
        ("2020", path(2020.5)),
        ("2020 with law and programme", law),
    ] {
        let (unit, basin) = storm(comp);
        println!(
            "{name:>28}: compaction {comp:.3}, runoff of the storm day unit {unit:.2} mm, basin {basin:.2} mm"
        );
    }
}

/// The Floodplains view: the restorable strip of every unit from the start; once the
/// reconnection works, the reconnected area, its flooded days a year and the habitat indicator
/// (reconnected hectares times flooded days a year) in the frame and the inspector, the
/// flooding and the indicator only at level 2.
#[test]
fn the_floodplains_view_shows_reconnection_flooding_and_the_habitat_indicator() {
    use crate::floodplain_views::{build, extra_rows, unit_floodplain};
    use crate::views::{DisplayGrid, ViewTable};
    let f = Fixture::new("plain-view", &["landcover", "quality"]);
    let (mut c, mut g) = flood_campaign(&f, false);
    // The test replaced the flood statistics after the first season; the game publishes its
    // facts after every season.
    c.publish_facts(&mut g);
    let potential = c.floodplain_potential_ha(&g, 0).unwrap();
    let start = unit_floodplain(&g, 0).unwrap();
    assert_eq!(start.reconnected_ha, 0.0);
    assert!((start.potential_ha - potential).abs() < 1e-9);
    assert!(crate::floodplain_views::available(&g));
    let hectares = 0.6 * potential;
    c.plan(
        &g,
        Action::Floodplain {
            unit: 0,
            hectares,
            polder: false,
        },
    )
    .unwrap();
    for _ in 0..14 {
        c.advance(&mut g).unwrap();
    }
    let now = unit_floodplain(&g, 0).unwrap();
    assert!(
        now.reconnected_ha > 0.9 * hectares && now.reconnected_ha <= hectares + 1e-6,
        "{now:?}"
    );
    assert!((now.restorable_ha() - (potential - now.reconnected_ha)).abs() < 1e-6);
    let per_year = now
        .flooded_per_year
        .expect("several seasons of flooding counted");
    assert!(per_year > 0.0 && per_year < 365.25, "{per_year}");
    let habitat = now.habitat_ha_days().unwrap();
    assert!((habitat - per_year * now.reconnected_ha).abs() < 1e-9);

    let unit: Vec<u16> = (0..64)
        .map(|i| 2 * (i / 32) as u16 + ((i % 8) / 4) as u16)
        .collect();
    let elevation: Vec<f32> = (0..64).map(|i| i as f32 * 10.0).collect();
    let grid = DisplayGrid::new(8, 8, unit, elevation, 4);
    let table = ViewTable::default_table();
    let view = table.view("floodplains").expect("the floodplains view");
    let one = build(view, 1, &g, &grid).unwrap();
    let names = |fr: &crate::views::Frame| {
        fr.legend
            .classes
            .iter()
            .map(|c| c.0.clone())
            .collect::<Vec<_>>()
    };
    assert!(names(&one).contains(&"Reconnected floodplain".to_string()));
    assert!((one.unit_value[0] - now.reconnected_ha).abs() < 1e-9);
    assert!(!one.statement.contains("Habitat indicator"));
    let two = build(view, 2, &g, &grid).unwrap();
    assert!(
        names(&two)
            .iter()
            .any(|n| n.starts_with("Reconnected, flooded")),
        "{:?}",
        names(&two)
    );
    assert!((two.unit_value[0] - habitat).abs() < 1e-9);
    assert!(
        two.statement.contains("not a habitat model"),
        "{}",
        two.statement
    );
    let label = |rows: &[(String, String)], l: &str| rows.iter().any(|r| r.0 == l);
    let rows1 = extra_rows(&g, "floodplains", 1, 0);
    assert!(label(&rows1, "Reconnected") && label(&rows1, "Restorable"));
    assert!(!label(&rows1, "Habitat indicator"));
    let rows2 = extra_rows(&g, "floodplains", 2, 0);
    let text = rows2
        .iter()
        .find(|r| r.0 == "Habitat indicator")
        .map(|r| r.1.clone())
        .unwrap();
    assert!(
        text.contains("ha-days") && text.contains("not a habitat model"),
        "{text}"
    );
    assert!(extra_rows(&g, "wetlands", 2, 0).is_empty());
}

/// The floodplain strip runs along at least `sqrt(A / pi)` of river: a unit whose reach is one
/// grid cell (a unit at the edge of the domain) keeps a floodplain; a long reach is unchanged.
#[test]
fn the_floodplain_strip_runs_along_at_least_the_radius_of_the_unit() {
    use upstream_sim::river::Reach;
    let edge = Reach {
        downstream: None,
        area_km2: 400.0,
        length_km: 0.2,
    };
    let radius = (400.0 / std::f64::consts::PI).sqrt();
    assert!((flood_land::floodplain_length_km(&edge) - radius).abs() < 1e-12);
    let long = Reach {
        length_km: 30.0,
        ..edge.clone()
    };
    assert_eq!(flood_land::floodplain_length_km(&long), 30.0);
    // Mean annual flood 100 m3/s: width 15 * 10 = 150 m with the rules of landscape.toml.
    let rules = &crate::landscape_actions::LandscapeRules::shared().floodplain;
    let flood = FloodFrequency {
        loc: 100.0 - std::f64::consts::EULER_GAMMA * 10.0,
        scale: 10.0,
        shape: 0.0,
    };
    let ha = flood_land::restorable_floodplain_ha(rules, &flood, &edge);
    let width = rules.width_per_sqrt_flow * 10.0;
    assert!((ha - radius * 1000.0 * width / 1e4).abs() < 1e-6, "{ha}");
    assert!(ha <= rules.max_unit_share * 400.0 * 100.0);
}

/// The flood statistics are the same from the simulated record and from its cache, and a game
/// without player actions gets the restorable floodplain of the campaign.
#[test]
fn the_flood_record_cache_and_the_landscape_only_floodplain_match_the_campaign() {
    let f = Fixture::new("flood-cache", &["landcover"]);
    let (c, g) = super::landscape_tests::campaign_with_package(&f, 1.0, package(8));
    let dir = std::env::temp_dir().join(format!("upstream-flood-record-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("basin.json"), "{}").unwrap();
    let none = crate::load_progress::Progress::none();
    let first = super::costs::unit_flood_statistics(&g, &c.params.flood, Some(&dir), &none);
    // The game writes the record to the user cache, never into the package.
    assert!(crate::flood_cache::user_path(&dir).exists());
    assert!(!crate::flood_cache::path(&dir).exists());
    let second = super::costs::unit_flood_statistics(&g, &c.params.flood, Some(&dir), &none);
    assert_eq!(first, second);
    assert_eq!(first, c.flood_stats);
    let rules = &c.scape.rules.floodplain;
    let all = flood_land::restorable_floodplain_all(&g, &c.params.flood, rules, Some(&dir), &none);
    for (u, ha) in all.iter().enumerate() {
        assert_eq!(
            *ha,
            c.floodplain_potential_ha(&g, u).unwrap_or(0.0),
            "unit {u}"
        );
    }
    // The synthetic brooks lie below the smallest flood of the rules and the record is short;
    // without those floors every unit has statistics (from the cached maxima) and a floodplain.
    let mut brooks = c.params.flood.clone();
    brooks.min_flood_m3s = 0.0;
    brooks.min_record_years = 3;
    let stats = super::costs::unit_flood_statistics(&g, &brooks, Some(&dir), &none);
    let all = flood_land::restorable_floodplain_all(&g, &brooks, rules, Some(&dir), &none);
    for (u, ha) in all.iter().enumerate() {
        let g0 = stats[u].as_ref().expect("statistics of every unit");
        let reach = &g.package().reaches[u];
        assert_eq!(*ha, flood_land::restorable_floodplain_ha(rules, g0, reach));
        assert!(*ha > 0.0, "unit {u}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
