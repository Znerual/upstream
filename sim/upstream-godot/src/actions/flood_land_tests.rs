//! Tests of the floodplain, polder, storm-water and soil orders in the game loop
//! (`flood_land.rs`) on the synthetic four-unit package with land cover and the quality chain.

use super::landscape_tests::{Fixture, campaign_with_package};
use super::tests::package;
use super::*;
use upstream_game::summary::Gumbel;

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
        c.flood_stats[u] = Some(Gumbel {
            loc: 0.3 * peak,
            scale: 0.1 * peak,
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
