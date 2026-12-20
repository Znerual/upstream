//! Tests of the zoning laws (`zoning.rs`): the bookkeeping of the building ban, the recharge
//! areas of the intakes, and the laws in the season loop of the synthetic four-unit package.

use super::tests::campaign_with;
use super::zoning::*;
use super::*;
use upstream_game::flood_maps::FloodMaps;
use upstream_game::zoning::{ZoningConfig, ZoningInputs};

fn rules() -> ZoningConfig {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions/common/zoning.toml"),
    )
    .unwrap();
    ZoningConfig::parse(&text).unwrap().unwrap()
}

/// Zone shares of a unit: 3 % at 30 years, 10 % at 100, 20 % at 300 (linear in between is
/// enough for the bookkeeping).
fn share(t: f64) -> f64 {
    if t <= 30.0 {
        0.03 * t / 30.0
    } else if t <= 100.0 {
        0.03 + 0.07 * (t - 30.0) / 70.0
    } else {
        (0.10 + 0.10 * (t - 100.0) / 200.0).min(0.2)
    }
}

fn ban(years: f64, share: f64) -> ZoningInputs {
    ZoningInputs {
        flood_ban_years: years,
        flood_ban_share: share,
        ..ZoningInputs::default()
    }
}

#[test]
fn without_a_ban_every_factor_stays_one() {
    let r = rules();
    let mut s = ZoningState::default();
    let n = vec![vec![1], vec![0]];
    for p in [100.0, 120.0, 150.0, 90.0] {
        s.step_ban(
            &r,
            &ZoningInputs::default(),
            &[p, 50.0],
            |_, t| share(t),
            &n,
            |_| true,
        );
    }
    assert!(!s.active());
    for t in [10.0, 30.0, 100.0, 300.0] {
        assert_eq!(s.zone_factor(0, t, 90.0, share), 1.0);
    }
    let mut rows = vec![super::tests::row(90.0), super::tests::row(50.0)];
    let before = rows.clone();
    s.adjust_rows(&mut rows);
    assert_eq!(rows, before);
}

/// A full ban on the 100-year zone from 100 people on: the zone keeps its 10 people while the
/// unit grows to 150; the smaller zone of 30 years keeps its 3; the larger zone of 300 years
/// takes its part of the growth that built outside the banned zone.
#[test]
fn a_ban_keeps_the_growth_out_of_its_zone() {
    let r = rules();
    let mut s = ZoningState::default();
    let n = vec![vec![], vec![]];
    s.step_ban(
        &r,
        &ban(100.0, 1.0),
        &[100.0, 10.0],
        |_, t| share(t),
        &n,
        |_| true,
    );
    s.step_ban(
        &r,
        &ban(100.0, 1.0),
        &[150.0, 10.0],
        |_, t| share(t),
        &n,
        |_| true,
    );
    let zone = |t: f64| share(t) * 150.0 * s.zone_factor(0, t, 150.0, share);
    assert!((zone(100.0) - 10.0).abs() < 1e-9, "{}", zone(100.0));
    assert!((zone(30.0) - 3.0).abs() < 1e-9, "{}", zone(30.0));
    // 300 years: 20 % of 150 = 30 without the ban; the 5 kept stay in the unit and 1/9 of the
    // land outside the 100-year zone lies in the 300-year zone: 30 - 5 + 5 / 9.
    assert!(
        (zone(300.0) - (25.0 + 5.0 / 9.0)).abs() < 1e-9,
        "{}",
        zone(300.0)
    );
    // Nobody moves: the unit has room (10 % in the zone).
    assert_eq!(s.left(0), 0.0);
    assert_eq!(s.people(0, 150.0), 150.0);
    // Half compliance keeps half of the growth out.
    let mut h = ZoningState::default();
    h.step_ban(
        &r,
        &ban(100.0, 0.5),
        &[100.0, 10.0],
        |_, t| share(t),
        &n,
        |_| true,
    );
    h.step_ban(
        &r,
        &ban(100.0, 0.5),
        &[150.0, 10.0],
        |_, t| share(t),
        &n,
        |_| true,
    );
    let half = 15.0 * h.zone_factor(0, 100.0, 150.0, share);
    assert!((half - 12.5).abs() < 1e-9, "{half}");
}

/// A valley unit with 80 % of its people in the zone has no room: (0.8 - 0.5) / 0.5 = 60 % of
/// the kept growth moves to its neighbours by their people; the total stays.
#[test]
fn a_unit_without_room_sends_part_of_the_growth_to_its_neighbours() {
    let r = rules();
    assert_eq!(r.flood_ban.room_share, 0.5);
    let valley = |u: usize, t: f64| {
        if u == 0 {
            0.8 * (t / 100.0).min(1.0)
        } else {
            share(t)
        }
    };
    let n = vec![vec![1, 2], vec![0], vec![0]];
    let mut s = ZoningState::default();
    s.step_ban(
        &r,
        &ban(100.0, 1.0),
        &[100.0, 300.0, 100.0],
        valley,
        &n,
        |_| true,
    );
    s.step_ban(
        &r,
        &ban(100.0, 1.0),
        &[150.0, 300.0, 100.0],
        valley,
        &n,
        |_| true,
    );
    // Kept: 0.8 x 50 = 40; left: 24, 18 to unit 1 and 6 to unit 2.
    assert!((s.left(0) - 24.0).abs() < 1e-9);
    assert!((s.people(1, 300.0) - 318.0).abs() < 1e-9);
    assert!((s.people(2, 100.0) - 106.0).abs() < 1e-9);
    let total: f64 = [(0, 150.0), (1, 300.0), (2, 100.0)]
        .iter()
        .map(|(u, p)| s.people(*u, *p))
        .sum();
    assert!((total - 550.0).abs() < 1e-9);
    // The rows follow: households and services move, industry stays.
    let mut rows = vec![
        super::tests::row(150.0),
        super::tests::row(300.0),
        super::tests::row(100.0),
    ];
    let industry = rows[0].industry_public;
    s.adjust_rows(&mut rows);
    assert!((rows[0].population - 126.0).abs() < 1e-9);
    assert!((rows[0].household_public - 0.12 * 126.0).abs() < 1e-9);
    assert_eq!(rows[0].industry_public, industry);
    let people: f64 = rows.iter().map(|r| r.population).sum();
    assert!((people - 550.0).abs() < 1e-9);
    // The zone of the valley keeps its 80 people; the neighbours' zones take none of the movers.
    let z0 = 0.8 * 150.0 * s.zone_factor(0, 100.0, 150.0, |t| valley(0, t));
    assert!((z0 - 80.0).abs() < 1e-9, "{z0}");
    assert_eq!(s.zone_factor(1, 100.0, 300.0, share), 1.0);
}

#[test]
fn falling_people_shrink_what_the_ban_kept() {
    let r = rules();
    let n = vec![vec![]];
    let mut s = ZoningState::default();
    s.step_ban(&r, &ban(30.0, 1.0), &[100.0], |_, t| share(t), &n, |_| true);
    s.step_ban(&r, &ban(30.0, 1.0), &[200.0], |_, t| share(t), &n, |_| true);
    let kept = s.kept[0][0].people;
    assert!((kept - 3.0).abs() < 1e-9);
    s.step_ban(
        &r,
        &ZoningInputs::default(),
        &[100.0],
        |_, t| share(t),
        &n,
        |_| true,
    );
    assert!((s.kept[0][0].people - 1.5).abs() < 1e-9);
    // Repealed: new growth enters the zone again, the kept stay out.
    s.step_ban(
        &r,
        &ZoningInputs::default(),
        &[200.0],
        |_, t| share(t),
        &n,
        |_| true,
    );
    assert!((s.kept[0][0].people - 1.5).abs() < 1e-9);
}

#[test]
fn units_abroad_ignore_the_ban() {
    let r = rules();
    let n = vec![vec![1], vec![0]];
    let mut s = ZoningState::default();
    let own = |u: usize| u == 0;
    s.step_ban(
        &r,
        &ban(100.0, 1.0),
        &[100.0, 100.0],
        |_, t| share(t),
        &n,
        own,
    );
    s.step_ban(
        &r,
        &ban(100.0, 1.0),
        &[150.0, 150.0],
        |_, t| share(t),
        &n,
        own,
    );
    assert!(s.zone_factor(0, 100.0, 150.0, share) < 1.0);
    assert_eq!(s.zone_factor(1, 100.0, 150.0, share), 1.0);
}

/// 1 Mm3 a year over 150 mm of recharge needs 6.7 km2 (abstraction / recharge).
#[test]
fn the_recharge_area_is_the_abstraction_over_the_recharge() {
    let r = rules();
    let m3d = 1.0e6 / 365.25;
    let share = recharge_area_share(&r, m3d, 300.0, 100.0);
    assert!((share - 0.0667).abs() < 1e-3, "{share}");
    // A dry unit counts at least the lowest recharge; a large abstraction protects the unit.
    assert!((recharge_area_share(&r, m3d, 0.0, 100.0) - 0.2).abs() < 1e-9);
    assert_eq!(recharge_area_share(&r, 1.0e6, 300.0, 10.0), 1.0);
    assert_eq!(recharge_area_share(&r, 0.0, 300.0, 10.0), 0.0);
}

#[test]
fn the_intakes_average_over_the_seasons() {
    let mut s = ZoningState::default();
    s.step_intakes(&[100.0, 0.0], 4.0);
    assert_eq!(s.intake_m3d, vec![100.0, 0.0]);
    s.step_intakes(&[200.0, 40.0], 4.0);
    assert_eq!(s.intake_m3d, vec![125.0, 10.0]);
}

/// The flood maps of the synthetic outlet unit 3: 10 % of its people in the 100-year zone.
const TABLE: &str = "unit,return_years,area_km2,depth_m,people_share,damage_m2_residential\n\
    3,10,0.2,0.5,0.02,20000\n3,100,0.8,1.2,0.10,150000\n3,500,1.2,1.8,0.15,250000\n";

/// The two campaigns of the season-loop tests: the demand grows tenfold from 2000 to 2004 in
/// both; `ban` enacts a full building ban on the 100-year zone in the first season, in force
/// from the second (no delay, full enforcement).
fn ban_campaign(ban: bool) -> (Campaign, Game) {
    let (mut c, mut g) = campaign_with(10.0, true);
    c.set_flood_maps(Some(FloodMaps::parse(TABLE, c.units).unwrap()));
    for p in &mut c.cfg.policies {
        if p.id == "flood_zone_ban" {
            p.delay_seasons = 0;
            p.compliance_floor = 1.0;
        }
    }
    if ban {
        c.plan_policy("flood_zone_ban", 100.0, None).unwrap();
    }
    c.advance(&mut g).unwrap();
    (c, g)
}

/// Over four years of growth the ban keeps the 100-year zone of the outlet at its people of
/// the first season; the levee quote, the analysis share and the flood damage of the same peak
/// follow, and the people of the units are the record's (the outlet has room).
#[test]
fn a_flood_zone_ban_lowers_the_zone_people_and_the_flood_damage() {
    let (mut free, mut gf) = ban_campaign(false);
    let (mut banned, mut gb) = ban_campaign(true);
    assert_eq!(banned.inputs().zoning.flood_ban_years, 100.0);
    for _ in 0..15 {
        free.advance(&mut gf).unwrap();
        banned.advance(&mut gb).unwrap();
    }
    let (rf, rb) = (free.demand_now(&gf), banned.demand_now(&gb));
    let pf: Vec<f64> = rf.iter().map(|r| r.population).collect();
    let pb: Vec<f64> = rb.iter().map(|r| r.population).collect();
    assert_eq!(pf[3], pb[3], "the outlet has room: {pf:?} {pb:?}");
    let (zf, zb) = (
        free.flood_zone_people(&rf, 3),
        banned.flood_zone_people(&rb, 3),
    );
    assert!((zf - 0.10 * rf[3].population).abs() < 1e-6, "{zf}");
    // Ten times the people in 2004: the banned zone holds about its people of early 2000.
    assert!(zb < 0.2 * zf && zb > 0.05 * zf, "{zb} vs {zf}");
    assert!(banned.flood_zone_share(3, 100.0) < free.flood_zone_share(3, 100.0));
    // The same peak floods fewer people and less property (power law and maps).
    let gev = upstream_game::summary::FloodFrequency {
        loc: 10.0,
        scale: 3.0,
        shape: 0.0,
    };
    free.flood_stats[3] = Some(gev);
    banned.flood_stats[3] = Some(gev);
    let mut peaks = vec![0.0; free.units];
    peaks[3] = gev.quantile(80.0);
    let cfg = free.config().clone();
    let damage = |c: &Campaign, rows: &[DemandRow]| -> (f64, f64) {
        c.flood_sites(rows, &peaks, 1.0, 2004)
            .iter()
            .map(|s| upstream_game::mandatory::flood_damage(&cfg, s, 300_000.0))
            .fold((0.0, 0.0), |a, d| (a.0 + d.damage_meur, a.1 + d.people))
    };
    let (df, db) = (damage(&free, &rf), damage(&banned, &rb));
    assert!(df.0 > 0.0 && db.0 < 0.2 * df.0, "{df:?} {db:?}");
    assert!(db.1 < 0.2 * df.1, "{df:?} {db:?}");
    free.cfg.rules.flood.map_damage = true;
    banned.cfg.rules.flood.map_damage = true;
    let (mf, mb) = (damage(&free, &rf), damage(&banned, &rb));
    assert!(mf.0 > 0.0 && mb.0 < 0.2 * mf.0, "{mf:?} {mb:?}");
    // The law is national: the town of unit 2 (off the maps: the national shares) too.
    assert!(banned.flood_zone_share(2, 100.0) < 0.2 * free.flood_zone_share(2, 100.0));
}

/// Without a zoning law a campaign plays exactly as one without the zoning tables.
#[test]
fn without_a_zoning_law_the_seasons_are_unchanged() {
    let (mut a, mut ga) = campaign_with(10.0, true);
    let (mut b, mut gb) = campaign_with(10.0, true);
    b.cfg.zoning = None;
    for _ in 0..6 {
        let x = a.advance(&mut ga).unwrap().clone();
        let y = b.advance(&mut gb).unwrap().clone();
        assert_eq!(
            x.report.daily_unit_outflow_m3s,
            y.report.daily_unit_outflow_m3s
        );
        assert_eq!(x.summary, y.summary);
    }
    assert_eq!(a.demand_now(&ga), b.demand_now(&gb));
}

/// Two landscape campaigns, one with full groundwater protection zones from the first season (no
/// delay, full compliance).
fn protection_campaigns() -> [(Campaign, Game); 2] {
    use super::landscape_tests::{Fixture, campaign_with_package};
    let f = Fixture::new("zoning-protection", &["quality", "landcover"]);
    [false, true].map(|law| {
        let (mut c, mut g) = campaign_with_package(&f, 1.0, super::tests::package(8));
        for p in &mut c.cfg.policies {
            if p.id == "groundwater_protection" {
                p.delay_seasons = 0;
                p.compliance_floor = 1.0;
            }
        }
        if law {
            c.state.political_capital = 100.0;
            c.plan_policy("groundwater_protection", 1.0, None).unwrap();
        }
        c.advance(&mut g).unwrap();
        (c, g)
    })
}

/// Protection zones cut the nitrogen surplus of the units with public wells and springs by
/// their recharge-area share times the cut of the law, and the leaching into their aquifer
/// with it; units without public intakes keep their surplus.
#[test]
fn protection_zones_cut_the_leaching_over_the_intakes() {
    let [(mut free, mut gf), (mut law, mut gl)] = protection_campaigns();
    for _ in 0..8 {
        free.advance(&mut gf).unwrap();
        law.advance(&mut gl).unwrap();
    }
    let intake = &law.zoning_state().intake_m3d;
    assert!(intake.iter().any(|x| *x > 0.0), "public intakes {intake:?}");
    let shares = law.protection_zone_shares(&gl);
    let cut = law.inputs().zoning.protection_level * law.inputs().zoning.protection_cut;
    // 0.4 at full compliance; corruption takes its share.
    assert!(cut > 0.3 && cut <= 0.4, "{cut}");
    let q = |g: &Game| {
        g.landscape
            .as_ref()
            .unwrap()
            .quality
            .as_ref()
            .unwrap()
            .clone()
    };
    let (qf, ql) = (q(&gf), q(&gl));
    let leach = |g: &Game, u: usize| {
        g.basin()
            .quality
            .as_ref()
            .unwrap()
            .groundwater
            .as_ref()
            .unwrap()
            .leaching_n_g_day[u]
    };
    let mut cut_units = 0;
    for (u, share) in shares.iter().copied().enumerate() {
        let (mf, ml) = (
            qf.unit_sources(u).unwrap().n_surplus_multiplier,
            ql.unit_sources(u).unwrap().n_surplus_multiplier,
        );
        // The factor of the season played (set from the intakes before it).
        let zones = ql.protection_multipliers()[u];
        assert!((ml - mf * zones).abs() < 1e-12, "unit {u}: {ml} vs {mf}");
        assert!(
            (zones - (1.0 - cut * share)).abs() < 0.01,
            "unit {u}: {zones}"
        );
        if share > 0.0 && leach(&gf, u) > 0.0 {
            assert!(leach(&gl, u) < leach(&gf, u), "unit {u}");
            cut_units += 1;
        } else {
            assert_eq!(leach(&gl, u), leach(&gf, u), "unit {u}");
        }
    }
    assert!(cut_units > 0, "shares {shares:?}");
    // The nitrate view names the zones; the free campaign has no row.
    law.publish_facts(&mut gl);
    free.publish_facts(&mut gf);
    let u = (0..law.units).find(|u| shares[*u] > 0.0).unwrap();
    let rows = crate::landscape_views::law_rows(&gl, "nitrate", u);
    assert!(
        rows.iter()
            .any(|r| r.0 == "Protection zones" && r.1.contains("recharge area")),
        "{rows:?}"
    );
    assert!(
        !crate::landscape_views::law_rows(&gf, "nitrate", u)
            .iter()
            .any(|r| r.0 == "Protection zones")
    );
    // Approval: farmers lose, the water utilities gain.
    let (approval, enforcement) = free.policy_effects("groundwater_protection", 1.0, None);
    let points = |name: &str| approval.iter().find(|a| a.0 == name).map(|a| a.1);
    assert!(points("Farmers").is_some_and(|p| p < 0.0), "{approval:?}");
    assert!(enforcement > 0.0);
}
