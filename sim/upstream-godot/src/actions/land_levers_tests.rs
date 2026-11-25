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
        &["landcover", "quality", "sediment", "wetlands", "wetland-peat"],
    );
    let (mut c, mut g) = levers_campaign(&f);
    assert!(c.strip_ha(&g, 1) > 0.5);
    let order = Action::BufferStrip {
        unit: 1,
        units: 0.0,
    };
    let q = c.quote(&g, &order).unwrap();
    assert!(q.effect.contains("strips") && q.running_meur_year > 0.0, "{q:?}");
    c.plan(&g, order).unwrap();
    assert!(
        c.quote(&g, &Action::BufferStrip { unit: 1, units: 0.0 })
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
    assert!(rows.iter().any(|r| r.0 == "Buffer strips" && r.1.contains("hold back")));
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
        &["landcover", "quality", "wetlands", "wetland-potential", "wetland-peat"],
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
    assert!(after.peat_t_co2e < before.peat_t_co2e);
    assert!(after.peat_n_kg < before.peat_n_kg);
    assert!(crate::land_levers_view::peat_history(&g, 2).len() >= 4);
    let rows = crate::land_levers_view::extra_rows(&g, "wetlands", 2);
    assert!(rows.iter().any(|r| r.0 == "Peat emissions"));
}
