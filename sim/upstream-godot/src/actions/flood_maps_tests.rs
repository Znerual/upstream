//! Tests of the flood maps in the game loop (`flood_maps.rs`) on the synthetic four-unit package.

use super::tests::campaign_with;
use super::*;
use upstream_game::flood_maps::FloodMaps;
use upstream_game::summary::FloodFrequency;

/// The outlet unit 3 floods 0.8 km2 with a tenth of its people at 100 years.
const TABLE: &str = "unit,return_years,area_km2,depth_m,people_share,damage_m2_residential,damage_m2_agriculture\n\
    3,10,0.2,0.5,0.02,20000,100000\n3,100,0.8,1.2,0.10,150000,400000\n3,500,1.2,1.8,0.15,250000,600000\n";

/// Campaign with the maps valuing the damage (`map_damage`), the flood statistics of the outlet
/// placed below its first-season peak (as in `costs.rs`) and the table above as the package's
/// flood maps.
fn maps_campaign() -> (Campaign, Game, FloodFrequency) {
    let (mut c, mut g) = campaign_with(1.0, true);
    // The maps value the damage here (the switch itself: `the_units_own_protection_and_the_damage_switch`).
    c.cfg.rules.flood.map_damage = true;
    let first = c.advance(&mut g).unwrap().clone();
    let peak = first
        .report
        .daily_unit_outflow_m3s
        .iter()
        .map(|d| d[3])
        .fold(0.0, f64::max);
    assert!(peak > 0.0);
    let gev = FloodFrequency {
        loc: 0.3 * peak,
        scale: 0.1 * peak,
        shape: 0.0,
    };
    c.flood_stats[3] = Some(gev);
    c.set_flood_maps(Some(FloodMaps::parse(TABLE, c.units).unwrap()));
    (c, g, gev)
}

#[test]
fn the_seasons_value_their_floods_on_the_maps() {
    let (mut c, mut g, _) = maps_campaign();
    let (mut repair, mut mapped) = (0.0, 0);
    for _ in 0..8 {
        let out = c.advance(&mut g).unwrap();
        repair += out.turn.budget.flood_repair;
        mapped += out
            .summary
            .costs
            .floods
            .iter()
            .filter(|s| s.mapped.is_some())
            .count();
        for d in &out.turn.floods {
            assert!(d.people <= 0.15 * out.summary.costs.floods[0].people + 1e-6);
        }
    }
    assert!(mapped > 0, "the sites carry the footprint of the maps");
    assert!(repair > 0.0, "the synthetic river floods the mapped zone");
}

/// Levees protect the people of the mapped 100-year zone: a 60-year flood leaves the unit dry
/// behind them, a 300-year flood overtops them and floods its whole footprint.
#[test]
fn levees_keep_the_mapped_zone_dry_up_to_the_design_flood() {
    let (mut c, mut g, gev) = maps_campaign();
    let rows = c.demand_now(&g);
    let k = c.scale(&rows);
    let units = c.units;
    let cfg = c.config().clone();
    let damage = |c: &Campaign, years: f64| -> f64 {
        let mut peaks = vec![0.0; units];
        peaks[3] = gev.quantile(years);
        c.flood_sites(&rows, &peaks, k, 2000)
            .iter()
            .map(|s| upstream_game::mandatory::flood_damage(&cfg, s, 300_000.0).damage_meur)
            .sum()
    };
    assert_eq!(damage(&c, 20.0), 0.0, "below the base protection");
    let (open60, open300) = (damage(&c, 60.0), damage(&c, 300.0));
    assert!(open60 > 0.0 && open300 > open60, "{open60} {open300}");
    let zone = c.flood_zone_people(&rows, 3);
    assert!((zone - rows[3].population * 0.10).abs() < 1e-6 * zone.max(1.0));
    let a = Action::FloodProtection {
        unit: 3,
        persons: 0.0,
    };
    c.quote(&g, &a).unwrap();
    c.plan(&g, a).unwrap();
    for _ in 0..4 {
        c.advance(&mut g).unwrap();
    }
    // The levees age from the first season on: the uncovered rest floods as before.
    let cover = c.flood_protection_cover(&rows)[3];
    assert!(cover > 0.99, "{cover}");
    let behind = damage(&c, 60.0);
    assert!(
        (behind - (1.0 - cover) * open60).abs() < 1e-9 * open60,
        "levees hold a 60-year flood: {behind} of {open60}"
    );
    let over = damage(&c, 300.0);
    assert!((over - open300).abs() < 1e-9 * open300, "{over} {open300}");
}

#[test]
fn a_package_without_the_table_keeps_the_power_law() {
    let dir = std::env::temp_dir().join(format!("upstream-flood-maps-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("flood")).unwrap();
    assert_eq!(flood_maps::load(&dir, 4).unwrap(), None);
    std::fs::write(dir.join(flood_maps::FILE), TABLE).unwrap();
    let maps = flood_maps::load(&dir, 4).unwrap().unwrap();
    assert_eq!(maps.units[3].len(), 3);
    assert!(flood_maps::load(&dir, 3).is_err(), "unit 3 of 3 units");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Units without rows lie on streams below the mapped size: their floods keep the power law
/// (national flood-zone shares), the mapped outlet uses the maps.
#[test]
fn units_off_the_maps_keep_the_power_law() {
    let (c, g, gev) = maps_campaign();
    let rows = c.demand_now(&g);
    let k = c.scale(&rows);
    let mut peaks = vec![0.0; c.units];
    peaks[3] = gev.quantile(60.0);
    let sites = c.flood_sites(&rows, &peaks, k, 2000);
    let outlet = sites.iter().find(|s| s.unit == 3).unwrap();
    assert!(outlet.mapped.is_some());
    assert!(
        sites
            .iter()
            .filter(|s| s.unit != 3)
            .all(|s| s.mapped.is_none())
    );
    let design = c.config().rules.flood.design_return_years;
    assert_eq!(
        c.flood_zone_share(0, design),
        upstream_game::mandatory::exposure_share(c.config(), design)
    );
    assert!((c.flood_zone_share(3, design) - 0.10).abs() < 1e-9);
}

/// The unit's own standard replaces the country's base on the maps and follows its years; with
/// `map_damage = false` the maps give only the flood-zone people and the power law values the
/// damage.
#[test]
fn the_units_own_protection_and_the_damage_switch() {
    let (mut c, g, gev) = maps_campaign();
    let rows = c.demand_now(&g);
    let k = c.scale(&rows);
    let cfg = c.config().clone();
    let mut maps = c.flood_maps().unwrap().clone();
    maps.read_protection("unit,from_year,years,source\n3,0,300,state\n3,2012,1000,dam\n")
        .unwrap();
    c.set_flood_maps(Some(maps));
    let damage = |c: &Campaign, years: f64, year: i32| -> f64 {
        let mut peaks = vec![0.0; c.units];
        peaks[3] = gev.quantile(years);
        c.flood_sites(&rows, &peaks, k, year)
            .iter()
            .map(|s| upstream_game::mandatory::flood_damage(&cfg, s, 300_000.0).damage_meur)
            .sum()
    };
    assert_eq!(damage(&c, 200.0, 2000), 0.0, "below the unit's 300 years");
    assert!(damage(&c, 500.0, 2000) > 0.0, "above them");
    assert_eq!(
        damage(&c, 500.0, 2013),
        0.0,
        "the dam of 2012 holds 1000 years"
    );
    let mut off = c.config().clone();
    off.rules.flood.map_damage = false;
    c.cfg = off;
    let mut peaks = vec![0.0; c.units];
    peaks[3] = gev.quantile(500.0);
    let sites = c.flood_sites(&rows, &peaks, k, 2000);
    assert!(
        sites.iter().all(|s| s.mapped.is_none()),
        "the power law values the damage"
    );
    assert!(
        (c.flood_zone_share(3, 100.0) - 0.10).abs() < 1e-9,
        "the maps still give the zone"
    );
}
