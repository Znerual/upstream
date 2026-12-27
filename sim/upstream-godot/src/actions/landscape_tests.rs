//! Tests of the landscape and supply layers in the game loop on the synthetic four-unit
//! package of `tests.rs`: land cover with the history and the player's changes, water bodies
//! from data, boundary factors, the quality chain and the actions that act on it.

use std::path::{Path, PathBuf};

use super::tests::{WATER_USE, demand, package, regions};
use super::*;
use crate::landscape::Landscape;
use upstream_sim::lakes::Waterbody;

const LANDCOVER_TABLE: &str = include_str!("../../../../regions/common/landcover.toml");
const WETLANDS: &str = include_str!("../../../../regions/common/wetlands.toml");
const QUALITY_COMMON: &str = include_str!("../../../../regions/common/quality.toml");
const QUALITY_AUSTRIA: &str = include_str!("../../../../regions/austria/quality.toml");
const CROPS: &str = include_str!("../../../../regions/common/crops.toml");
const IRRIGATION: &str = include_str!("../../../../regions/austria/irrigation.toml");

const CLASSES: [&str; 10] = [
    "forest_conifer",
    "forest_broadleaf",
    "shrub",
    "grass",
    "crop",
    "wetland",
    "built",
    "bare",
    "water",
    "ice",
];

/// Shares of the four units in a year: forest declines and grass grows over the years in
/// unit 0, unit 2 is a farming unit.
fn shares(unit: usize, year: i32) -> [f64; 10] {
    let t = f64::from(year - 2000) * 0.01;
    match unit {
        0 => [
            0.45 - t,
            0.25,
            0.02,
            0.20 + t,
            0.02,
            0.0,
            0.01,
            0.01,
            0.04,
            0.0,
        ],
        1 => [0.40, 0.20, 0.05, 0.25, 0.05, 0.0, 0.02, 0.01, 0.02, 0.0],
        2 => [0.10, 0.10, 0.02, 0.35, 0.35, 0.0, 0.05, 0.01, 0.02, 0.0],
        _ => [0.15, 0.10, 0.02, 0.30, 0.30, 0.0, 0.10, 0.01, 0.02, 0.0],
    }
}

/// A temporary package directory with a `landscape/` folder of the chosen components.
pub(super) struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    pub(super) fn new(name: &str, components: &[&str]) -> Self {
        let dir =
            std::env::temp_dir().join(format!("upstream-landscape-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("landscape");
        let write = |rel: &str, text: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "landscape.json",
            &serde_json::json!({ "units": 4, "components": components }).to_string(),
        );
        if components.contains(&"landcover") {
            let mut text = String::from("year,unit,class,share\n");
            for y in 1995..=2010 {
                for u in 0..4 {
                    for (c, name) in CLASSES.iter().enumerate() {
                        text.push_str(&format!("{y},{u},{name},{:.6}\n", shares(u, y)[c]));
                    }
                }
            }
            write("landcover/shares.csv", &text);
            write("landcover/landcover.toml", LANDCOVER_TABLE);
            write("landcover/co2.csv", "year,ppm\n1995,360\n2010,390\n");
        }
        if components.contains(&"wetlands") {
            write(
                "wetlands/wetlands.csv",
                "unit,share,wetland_km2,source\n1,0.06,0,x\n2,0.08,0,x\n",
            );
            write("wetlands/wetlands.toml", WETLANDS);
            if components.contains(&"wetland-potential") {
                // Restoration potential: unit 0 has none, unit 2 can reach 12 percent.
                write(
                    "wetlands/potential.csv",
                    "unit,share,wetland_km2,source\n1,0.10,0,x\n2,0.12,0,x\n3,0.05,0,x\n",
                );
            }
        }
        if components.contains(&"wetland-peat") {
            // Peat soils: units 2 and 3 hold 20 percent peat (unit 2 has 8 percent wetland).
            write(
                "wetlands/peat.csv",
                "unit,share,wetland_km2,source\n2,0.20,0,x\n3,0.20,0,x\n",
            );
        }
        if components.contains(&"sediment") {
            let mut text = String::from(
                "unit,group,share,kls,klsd,k,channel_slope,lithology_factor,stream_km,field_bank_share\n",
            );
            for u in 0..4 {
                text.push_str(&format!("{u},all,1,0.1,0.005,0.03,0.01,1,5,0.6\n"));
                text.push_str(&format!("{u},crop,0.5,0.1,0.005,0.03,0.01,1,5,0.6\n"));
                text.push_str(&format!("{u},forest,0.5,0.1,0.005,0.03,0.01,1,5,0.6\n"));
            }
            write("sediment/units.csv", &text);
            write(
                "sediment/sediment.toml",
                include_str!("../../../../regions/common/sediment.toml"),
            );
        }
        if components.contains(&"waterbodies") {
            let header = upstream_sim::waterbodies::Record::header();
            let rule = "0.9;0.9;0.9;0.9;0.9;0.9;0.9;0.9;0.9;0.9;0.9;0.9";
            let lake = format!(
                "lake1,Test lake,lake,none,test,1,0,10,,150000,900000,6,2,6,2,1.8,0,0,0,0,{},0,1,1,0",
                "1;1;1;1;1;1;1;1;1;1;1;1"
            );
            let dam = format!(
                "dam1,Test dam,reservoir,supply,test,2,0,6,2003,100000,800000,12,1.5,0,0,0,50000,0.02,1.5,0.005,{rule},5,1,0.7,0"
            );
            write(
                "waterbodies/waterbodies.csv",
                &format!("{header}\n{lake}\n{dam}\n"),
            );
        }
        if components.contains(&"glaciers") {
            write(
                "glaciers/glacier-bands.csv",
                "unit,glacier,elevation_m,area_km2,outline_area_km2\n0,g1,3300,0.3,0.7\n0,g1,3400,0.25,0.7\n0,g1,3500,0.15,0.7\n",
            );
            write(
                "glaciers/glaciers.json",
                "{\"hydrological_year_start\": \"10-01\"}",
            );
            write(
                "glaciers/ice-albedo.csv",
                "glacier,year,albedo,scenes\ng1,1990,0.25,2\ng1,2000,0.25,3\nall,1990,0.3,5\n",
            );
        }
        if components.contains(&"boundaries") {
            write(
                "boundaries/boundaries.csv",
                "name,kind,reach,neighbour,series\nfrom-germany,scenario,0,germany,0.8\n",
            );
        }
        if components.contains(&"quality") {
            write(
                "quality/landuse-units.csv",
                "unit,area_ha,tree_ha,shrub_ha,grass_ha,crop_ha,built_ha,bare_ha,snow_ha,water_ha,wetland_ha\n\
                 0,1200,700,20,350,50,20,10,0,50,0\n1,800,450,40,250,40,20,0,0,0,0\n\
                 2,600,120,10,200,230,30,10,0,0,0\n3,500,100,10,150,150,80,10,0,0,0\n",
            );
            write(
                "quality/plants.csv",
                "unit,name,pop_served,discharge_m3d,level,design_cap,status\n\
                 0,Plant A,250,50,secondary,300,x\n2,Plant B,4000,800,primary,5000,x\n3,Plant C,100,20,secondary,200,x\n",
            );
            let mut surplus = String::from("year,n_kg_ha,p_kg_ha,uaa_kha\n");
            for y in 1995..=2020 {
                surplus.push_str(&format!("{y},40,3,3000\n"));
            }
            write("quality/surplus.csv", &surplus);
            write("quality/quality-common.toml", QUALITY_COMMON);
            write("quality/quality-region.toml", QUALITY_AUSTRIA);
        }
        if components.contains(&"irrigation") {
            write(
                "irrigation/class_areas.csv",
                "unit,class,area_ha\n2,FELDGEMÜSE EINKULTURIG,300\n",
            );
            write("irrigation/crops.toml", CROPS);
            write("irrigation/irrigation.toml", IRRIGATION);
        }
        Self { dir }
    }

    pub(super) fn path(&self) -> &Path {
        &self.dir
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn campaign_with_landscape(fixture: &Fixture, growth: f64) -> (Campaign, Game) {
    campaign_with_package(fixture, growth, package(8))
}

pub(super) fn campaign_with_package(
    fixture: &Fixture,
    growth: f64,
    pack: crate::package::Package,
) -> (Campaign, Game) {
    let mut cfg = Config::load(&regions().join("common"), &regions().join("austria")).unwrap();
    for p in &mut cfg.projects {
        p.build_seasons = p.build_seasons.min(2);
    }
    let params =
        ActionParams::from_toml(include_str!("../../../../regions/common/actions.toml")).unwrap();
    let landscape = Landscape::load(fixture.path(), &pack).unwrap();
    assert!(landscape.is_some(), "the fixture has a landscape");
    Campaign::new_with_landscape(
        pack,
        cfg,
        params,
        demand(growth),
        WATER_USE,
        vec![(0.0, 0.0), (6.0, 0.0), (0.0, 8.0), (3.0, 4.0)],
        11,
        landscape,
    )
    .unwrap()
}

const ALL: [&str; 5] = [
    "landcover",
    "waterbodies",
    "boundaries",
    "quality",
    "irrigation",
];

fn outlet_concentration(g: &Game) -> upstream_sim::quality::river::ReachConcentration {
    g.basin().concentrations()[g.package().outlet]
}

#[test]
fn the_landscape_attaches_every_component_of_the_package() {
    let f = Fixture::new("attach", &ALL);
    let (_, g) = campaign_with_landscape(&f, 1.0);
    let ls = g.landscape.as_ref().unwrap();
    assert_eq!(ls.components().len(), 5);
    assert!(ls.has_landcover());
    let b = g.basin();
    assert!(b.landcover.is_some() && b.quality.is_some() && b.boundary.is_some());
    assert!(
        b.quality.as_ref().unwrap().supply.is_some(),
        "the drinking-water chain needs the water system"
    );
    // The lake exists from the start (no construction year), the dam does not yet.
    assert!(matches!(b.river.waterbodies[1], Some(Waterbody::Lake(_))));
    assert!(b.river.waterbodies[2].is_none());
    assert!(
        b.quality.as_ref().unwrap().lakes[1].is_some(),
        "the lake has a quality box"
    );
}

#[test]
fn a_package_without_landscape_runs_as_before() {
    let dir = std::env::temp_dir().join("upstream-no-landscape");
    assert!(Landscape::load(&dir, &package(1)).unwrap().is_none());
}

#[test]
fn the_land_cover_history_is_followed_year_by_year() {
    let f = Fixture::new("history", &["landcover"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    let forest = |g: &Game| {
        g.basin()
            .landcover
            .as_ref()
            .unwrap()
            .group_share(0, "forest")
    };
    let start = forest(&g);
    for _ in 0..12 {
        c.advance(&mut g).unwrap();
    }
    // Three years later unit 0 has lost three points of conifer forest.
    assert!(
        (start - forest(&g) - 0.03).abs() < 0.011,
        "{start} -> {}",
        forest(&g)
    );
    // The stomatal effect counts from the CO2 of the weather: the record replayed in its own years
    // has no rise, so the layer sits at the class table's reference (as calibrated), while the
    // displayed concentration follows the series of the package.
    let ppm = g.basin().landcover.as_ref().unwrap().co2_ppm;
    assert_eq!(ppm, 300.0);
    let shown = g.landscape.as_ref().unwrap().co2_ppm(2001).unwrap();
    assert!((360.0..=390.0).contains(&shown) && shown > 360.0, "{shown}");
}

#[test]
fn a_dam_appears_in_its_construction_year_and_the_balance_stays_closed() {
    let f = Fixture::new("dam", &["waterbodies"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    let mut worst: f64 = 0.0;
    let mut year_seen = None;
    for _ in 0..16 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
        if year_seen.is_none() && g.basin().river.waterbodies[2].is_some() {
            year_seen = Some(out.year);
        }
    }
    assert_eq!(year_seen, Some(2003), "the dam of 2003 is placed in 2003");
    assert!(worst < 1e-3, "balance error {worst} mm");
}

#[test]
fn a_reservoir_of_the_player_works_next_to_the_data_lake() {
    let f = Fixture::new("reservoir", &["waterbodies", "quality", "landcover"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    c.advance(&mut g).unwrap();
    c.plan(
        &g,
        Action::Reservoir {
            unit: 0,
            capacity_m3: 1.5e6,
        },
    )
    .unwrap();
    let mut worst: f64 = 0.0;
    for _ in 0..8 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
    }
    assert!(matches!(
        g.basin().river.waterbodies[0],
        Some(Waterbody::Reservoir(_))
    ));
    assert!(matches!(
        g.basin().river.waterbodies[1],
        Some(Waterbody::Lake(_))
    ));
    assert!(worst < 1e-3, "balance error {worst} mm");
    // The new reservoir has a quality box too.
    assert!(g.basin().quality.as_ref().unwrap().lakes[0].is_some());
}

#[test]
fn land_use_change_conserves_every_store() {
    let f = Fixture::new("conserve", &["landcover"]);
    let (_, mut g) = campaign_with_landscape(&f, 1.0);
    let before = g.storage_mm();
    let mut ls = g.landscape.take().unwrap();
    // Forest to town in unit 2: the pervious area shrinks and water is released to the river.
    let targets = vec![("forest".to_string(), 0.05), ("built".to_string(), 0.45)];
    let shares = ls.shares_for_targets(g.basin(), 2, &targets).unwrap();
    let released = ls.change_land_use(g.basin_mut(), 2, &shares);
    g.landscape = Some(ls);
    assert!(released >= 0.0);
    assert!(
        (g.storage_mm() - before).abs() < 1e-9,
        "storage {before} -> {}",
        g.storage_mm()
    );
    let built = g
        .basin()
        .landcover
        .as_ref()
        .unwrap()
        .group_share(2, "built");
    assert!((built - 0.45).abs() < 1e-9, "{built}");
}

#[test]
fn a_land_use_order_goes_through_the_budget_and_acts_after_its_delay() {
    let f = Fixture::new("order", &["landcover", "quality"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    let crop0 = g.basin().landcover.as_ref().unwrap().group_share(2, "crop");
    let action = Action::LandUse {
        unit: 2,
        targets: vec![("crop".to_string(), 0.1), ("forest".to_string(), 0.4)],
        units: 0.0,
    };
    let quote = c.quote(&g, &action).unwrap();
    assert!(
        quote.capex_meur > 0.0 && quote.build_seasons >= 1,
        "{quote:?}"
    );
    assert!(quote.effect.contains("Converts"), "{}", quote.effect);
    c.plan(&g, action).unwrap();
    let mut worst: f64 = 0.0;
    let mut paid = 0.0;
    for _ in 0..4 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
        paid += out.turn.budget.construction;
    }
    assert!(paid > 0.0, "the programme was paid for");
    let crop1 = g.basin().landcover.as_ref().unwrap().group_share(2, "crop");
    assert!(crop1 < crop0 - 0.2, "cropland {crop0} -> {crop1}");
    assert!(g.landscape.as_ref().unwrap().player_changed(2));
    assert!(worst < 1e-3, "balance error {worst} mm");
    // Too large an order is refused with the reason.
    let big = Action::LandUse {
        unit: 3,
        targets: vec![("forest".to_string(), 0.99)],
        units: 0.0,
    };
    assert!(c.quote(&g, &big).unwrap_err().contains("at most"));
}

/// The levers of the layered soil in the game (docs/modules/soil.md): fields turned into
/// forest by a land-use change let more of a storm infiltrate, a compacted surface sheds more as
/// fast runoff; the package without the layered soil ignores compaction.
#[test]
fn land_use_and_compaction_change_the_infiltration_of_the_layered_soil() {
    let f = Fixture::new("layered", &["landcover"]);
    let storm = |layered: bool, forest: Option<f64>, compaction: f64| {
        let mut pack = package(8);
        if layered {
            pack.params.land.layers = Some(upstream_sim::soil::SoilLayers {
                infiltration_capacity_mm: 60.0,
                ..upstream_sim::soil::SoilLayers::default()
            });
        }
        let (_, mut g) = campaign_with_package(&f, 1.0, pack);
        if let Some(share) = forest {
            let mut ls = g.landscape.take().unwrap();
            let targets = vec![("forest".to_string(), share), ("crop".to_string(), 0.05)];
            let shares = ls.shares_for_targets(g.basin(), 2, &targets).unwrap();
            ls.change_land_use(g.basin_mut(), 2, &shares);
            g.landscape = Some(ls);
        }
        g.basin_mut().set_compaction(2, compaction);
        let day = upstream_sim::land::Forcing {
            precipitation: 50.0,
            temperature: 18.0,
            pet: 2.0,
        };
        g.basin_mut().step(&[day; 4]).runoff
    };
    let fields = storm(true, None, 0.0);
    let forest = storm(true, Some(0.6), 0.0);
    let compacted = storm(true, None, 0.8);
    assert!(forest < fields - 0.05, "forest {forest}, fields {fields}");
    assert!(
        compacted > fields + 0.2,
        "compacted {compacted}, fields {fields}"
    );
    assert_eq!(storm(false, None, 0.0), storm(false, None, 0.8));
}

#[test]
fn the_players_land_use_survives_the_history() {
    let f = Fixture::new("trend", &["landcover"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    let mut ls = g.landscape.take().unwrap();
    let targets = vec![("built".to_string(), 0.5)];
    let shares = ls.shares_for_targets(g.basin(), 1, &targets).unwrap();
    ls.change_land_use(g.basin_mut(), 1, &shares);
    g.landscape = Some(ls);
    for _ in 0..12 {
        c.advance(&mut g).unwrap();
    }
    let built = g
        .basin()
        .landcover
        .as_ref()
        .unwrap()
        .group_share(1, "built");
    assert!(built > 0.45, "the history did not undo the town: {built}");
}

#[test]
fn quality_values_come_from_the_chain() {
    let f = Fixture::new("quality", &["quality", "landcover"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    for _ in 0..4 {
        c.advance(&mut g).unwrap();
    }
    let conc = outlet_concentration(&g);
    assert!(conc.temp_c > 0.0 && conc.temp_c < 25.0, "{conc:?}");
    assert!(
        conc.n > 0.0 && conc.tds > 0.0 && conc.fc_per_100ml >= 0.0,
        "{conc:?}"
    );
    let truth = g.last_truth().unwrap();
    assert_eq!(
        truth.concentration.len(),
        4,
        "the observation sees the quality"
    );
    assert!(!c.scape.nodes.is_empty());
    let n = &c.scape.nodes[2];
    assert!(n.days > 0 && n.cases >= 0.0 && n.nitrate_mean >= 0.0);
}

#[test]
fn the_health_outcome_of_the_chain_reaches_the_society_summary() {
    let f = Fixture::new("health", &["quality"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    let out = c.advance(&mut g).unwrap();
    assert!(out.safe_share > 0.0 && out.safe_share <= 1.0);
    let cases: f64 = c.scape.nodes.iter().map(|n| n.cases).sum();
    assert!(cases > 0.0, "baseline diarrhoea exists");
}

#[test]
fn a_wastewater_upgrade_lowers_the_nutrient_load_in_the_river() {
    let f = Fixture::new("wastewater", &["quality"]);
    let run = |upgrade: bool| {
        let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
        if upgrade {
            let a = Action::Wastewater {
                unit: 2,
                level: "advanced".into(),
                units: 0.0,
            };
            let q = c.quote(&g, &a).unwrap();
            assert!(q.capex_meur > 0.0, "{q:?}");
            c.plan(&g, a).unwrap();
        }
        let mut p = 0.0;
        for k in 0..8 {
            c.advance(&mut g).unwrap();
            if k >= 4 {
                p += outlet_concentration(&g).p;
            }
        }
        (
            p,
            g.landscape
                .as_ref()
                .unwrap()
                .quality
                .as_ref()
                .unwrap()
                .plant_summary(2)
                .unwrap()
                .1,
        )
    };
    let (base, level0) = run(false);
    let (better, level1) = run(true);
    assert_ne!(level0, level1, "the plant was upgraded");
    assert!(better < base, "phosphorus {base} -> {better}");
    // Upgrading again to the same level is refused.
    let (c, g) = campaign_with_landscape(&f, 1.0);
    let same = Action::Wastewater {
        unit: 0,
        level: "primary".into(),
        units: 0.0,
    };
    assert!(c.quote(&g, &same).is_err());
}

#[test]
fn a_fertiliser_law_lowers_the_diffuse_nitrogen_load() {
    let f = Fixture::new("fertiliser", &["quality", "landcover"]);
    let load = |multiplier: f64| {
        let (_, mut g) = campaign_with_landscape(&f, 1.0);
        g.landscape
            .as_mut()
            .unwrap()
            .quality
            .as_mut()
            .unwrap()
            .set_policy_multipliers(multiplier, 1.0);
        g.advance_season().unwrap();
        // Nitrogen mass the farm unit puts into the river on the last day, g.
        g.basin().quality.as_ref().unwrap().loads[2].n_g
    };
    let full = load(1.0);
    let half = load(0.5);
    assert!(half < full, "{full} -> {half}");
}

#[test]
fn a_treatment_train_cleans_the_tap_water_of_the_unit() {
    let f = Fixture::new("train", &["quality"]);
    let tap = |train: Option<&str>| {
        let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
        if let Some(t) = train {
            let a = Action::Treatment {
                unit: 2,
                capacity_m3d: 10_000.0,
                train: t.into(),
            };
            let q = c.quote(&g, &a).unwrap();
            assert!(q.effect.contains("Capacity"), "{}", q.effect);
            c.plan(&g, a).unwrap();
        }
        let mut bacteria = 0.0;
        let mut cost = 0.0;
        for k in 0..6 {
            c.advance(&mut g).unwrap();
            if k >= 3 {
                bacteria += c.scape.nodes[2].bacteria_mean;
                cost += c.scape.nodes[2].cost_usd;
            }
        }
        (bacteria, cost)
    };
    let (none, cost0) = tap(None);
    let (membrane, cost1) = tap(Some("membrane"));
    assert!(membrane <= none, "tap bacteria {none} -> {membrane}");
    assert!(
        cost1 >= cost0,
        "a train has a running cost: {cost0} -> {cost1}"
    );
    // An unknown train is refused.
    let (c, g) = campaign_with_landscape(&f, 1.0);
    let bad = Action::Treatment {
        unit: 2,
        capacity_m3d: 1000.0,
        train: "magic".into(),
    };
    assert!(c.quote(&g, &bad).is_err());
}

#[test]
fn border_factors_reach_the_boundary_inflows() {
    let f = Fixture::new("border", &["boundaries"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    let factor = |g: &Game| g.basin().boundary.as_ref().unwrap().inflows[0].factor;
    assert!((factor(&g) - 1.0).abs() < 1e-12);
    let mut ls = g.landscape.take().unwrap();
    ls.set_border_factors(g.basin_mut(), &[("germany".into(), 0.5)], |_| true);
    g.landscape = Some(ls);
    assert!((factor(&g) - 0.5).abs() < 1e-12);
    let out = c.advance(&mut g).unwrap();
    assert!(out.report.balance_error_mm().abs() < 1e-3);
}

#[test]
fn the_quality_chain_does_not_change_the_water_balance() {
    let f = Fixture::new("noquality", &["landcover", "quality"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    let mut worst: f64 = 0.0;
    for _ in 0..8 {
        worst = worst.max(c.advance(&mut g).unwrap().report.balance_error_mm().abs());
    }
    assert!(worst < 1e-3, "balance error {worst} mm");
}

#[test]
fn irrigation_fields_ask_for_water_through_the_water_system() {
    let ag = |components: &[&str]| {
        let f = Fixture::new("irrigation", components);
        let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
        let ha = g.landscape.as_ref().unwrap().irrigated_ha();
        let mut requested = 0.0;
        let mut worst: f64 = 0.0;
        for _ in 0..8 {
            let out = c.advance(&mut g).unwrap();
            worst = worst.max(out.report.balance_error_mm().abs());
            requested += out
                .supply
                .sector(upstream_sim::water_use::allocate::Sector::Agriculture)
                .map_or(0.0, |s| s.requested_m3);
        }
        assert!(worst < 1e-3, "balance error {worst} mm");
        (ha, requested)
    };
    let (ha0, without) = ag(&["quality"]);
    let (ha1, with) = ag(&["irrigation"]);
    assert_eq!(ha0, 0.0);
    assert!(ha1 > 10.0, "{ha1} ha irrigated");
    assert!(with > without, "irrigation demand {without} -> {with} m3");
}

/// The table of the districts sets the irrigated area of a unit, and the farms draw from their own
/// wells, outside the public network and its losses.
#[test]
fn irrigation_follows_its_district_and_the_wells_of_the_farms() {
    let f = Fixture::new("districts", &["irrigation"]);
    std::fs::write(
        f.path().join("landscape/irrigation/unit_scale.csv"),
        "unit,scale\n2,0.5\n",
    )
    .unwrap();
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    let year = g.current_date().unwrap().season_year();
    // 300 ha of vegetables, irrigated share 0.9.
    let full = 300.0 * 0.9 * 0.5;
    let built = |year: i32| {
        let table = upstream_sim::water_use::irrigation::RegionIrrigation::parse(CROPS, IRRIGATION)
            .unwrap();
        full * table.area_share(year)
    };
    for _ in 0..4 {
        c.advance(&mut g).unwrap();
        assert!(!g.basin().water.as_ref().unwrap().nodes[2].demands[3].public);
    }
    let l = g.landscape.as_mut().unwrap();
    for y in [year, 1950, 1977, 2020] {
        l.set_field_levers(y, 0.0, 0.0);
        assert!((l.irrigated_ha() - built(y)).abs() < 1e-6, "{y}");
    }
    // The programme raises the area of its year.
    l.set_field_levers(1950, 0.0, 1.0);
    assert!((l.irrigated_ha() - 2.0 * built(1950)).abs() < 1e-6);
}

#[test]
fn glaciers_run_in_the_season_loop_with_their_year_end() {
    let f = Fixture::new("glaciers", &["glaciers"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    assert!(g.landscape.as_ref().unwrap().has_glaciers());
    let ice0 = g.landscape.as_ref().unwrap().glacier_units(g.basin());
    assert_eq!(ice0.len(), 1);
    let mut worst: f64 = 0.0;
    let mut year_ends = 0;
    for _ in 0..16 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
        year_ends += 1;
    }
    assert!(year_ends > 0);
    let ice1 = g.landscape.as_ref().unwrap().glacier_units(g.basin());
    assert!(
        ice1[0].1 <= ice0[0].1 + 1e-12,
        "the glacier area {} -> {}",
        ice0[0].1,
        ice1[0].1
    );
    assert!(worst < 1e-3, "balance error {worst} mm");
}

#[test]
fn radiation_glaciers_take_the_package_weather_every_day() {
    // Parameter file of the radiation model with the snow radiation melt and the slope thickness
    // (the fixture's band table has no terrain columns, so no terrain factor).
    let run = |params: Option<&str>| {
        let f = Fixture::new(
            if params.is_some() {
                "glaciers-radiation"
            } else {
                "glaciers-index"
            },
            &["glaciers"],
        );
        if let Some(text) = params {
            std::fs::write(f.path().join("params.txt"), text).unwrap();
        }
        let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
        let layer = g.basin().glaciers.as_ref().unwrap();
        assert_eq!(layer.use_weather, params.is_some());
        assert_eq!(layer.has_climatology(), params.is_some());
        // The landscape hands the day's package weather to the radiation layer before each day.
        let mut basin = g.basin().clone();
        let forcing = g.package().forcing(0);
        let mut landscape = g.landscape.take().unwrap();
        landscape.before_day(&mut basin, g.package(), 0, &forcing);
        g.landscape = Some(landscape);
        assert_eq!(
            basin.glaciers.as_ref().unwrap().has_day_weather(),
            params.is_some()
        );
        let volume0 = g.basin().glaciers.as_ref().unwrap().ice_volume_km3();
        let mut worst: f64 = 0.0;
        for _ in 0..16 {
            let out = c.advance(&mut g).unwrap();
            worst = worst.max(out.report.balance_error_mm().abs());
        }
        assert!(worst < 1e-3, "balance error {worst} mm");
        let layer = g.basin().glaciers.as_ref().unwrap();
        assert!(!layer.has_day_weather(), "weather left over after the day");
        (volume0, layer.ice_volume_km3())
    };
    let radiation = run(Some(
        "glacier_radiation = 1\nglacier_firn = 1\nglacier_snow_radiation = 1\n\
         glacier_thickness_slope = 0\nglacier_ice_albedo = 0.23\nice_temp_factor = 2.0\n\
         ice_shortwave_factor = 2.5\nglacier_precip_gradient = 0.0002\n",
    ));
    let index = run(None);
    assert!(
        radiation.1 < radiation.0,
        "radiation: no ice lost {radiation:?}"
    );
    assert!(
        radiation.1 != index.1,
        "the radiation layer must differ from the degree-day one"
    );
}

#[test]
fn the_seniority_law_runs_the_river_aware_allocation_and_the_water_balance_closes() {
    use upstream_sim::water_use::allocate::Model;
    let f = Fixture::new("seniority", &["landcover", "quality"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 6.0);
    assert!(g.basin().water.as_ref().unwrap().river_aware);
    c.plan_policy("allocation", 0.0, Some("seniority")).unwrap();
    let mut worst: f64 = 0.0;
    for _ in 0..16 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
    }
    assert_eq!(c.inputs().law.model, Model::Seniority);
    assert_eq!(
        g.basin().water.as_ref().unwrap().law.model,
        Model::Seniority
    );
    assert!(worst < 1e-3, "balance error {worst} mm");
}

#[test]
fn the_land_cover_view_has_a_class_for_every_cell_and_the_glacier_view_names_the_ice() {
    use crate::views::{DisplayGrid, ViewTable};
    let f = Fixture::new("views", &["landcover", "glaciers"]);
    let (_, g) = campaign_with_landscape(&f, 1.0);
    // Eight by eight cells, units in four quadrants, rising ground.
    let unit: Vec<u16> = (0..64)
        .map(|i| 2 * (i / 32) as u16 + ((i % 8) / 4) as u16)
        .collect();
    let elevation: Vec<f32> = (0..64).map(|i| i as f32 * 10.0).collect();
    let grid = DisplayGrid::new(8, 8, unit, elevation, 4);
    let table = ViewTable::default_table();
    let lc = crate::landscape_views::build(table.view("landcover").unwrap(), 1, &g, &grid, None)
        .unwrap();
    assert!(lc.legend.classes.len() >= 4, "{:?}", lc.legend.classes);
    assert!(
        lc.cells.iter().all(|c| c[3] == 1.0 && c[2] == 5.0),
        "every cell is map data"
    );
    let ice =
        crate::landscape_views::build(table.view("glaciers").unwrap(), 1, &g, &grid, None).unwrap();
    assert!(ice.unit_value[0] > 0.0, "{:?}", ice.unit_value);
    assert!(ice.unit_value[1].is_nan());
    assert!(ice.statement.contains("glacier"), "{}", ice.statement);
    // The inspector rows come from the data.
    let rows = crate::landscape_views::extra_rows(&g, "landcover", 1, 2, None);
    assert!(rows.iter().any(|r| r.0 == "forest" || r.0 == "grass"));
    let rows = crate::landscape_views::extra_rows(&g, "glaciers", 2, 0, None);
    assert!(rows.iter().any(|r| r.0 == "Ice volume"));
    assert!(!rows.iter().any(|r| r.0 == "Bare-ice albedo"));
    // Level 3 (glacier darkening): the observed bare-ice albedo of the outline.
    let dark =
        crate::landscape_views::build(table.view("glaciers").unwrap(), 3, &g, &grid, None).unwrap();
    assert!(
        (dark.unit_value[0] - 0.25).abs() < 1e-12,
        "{:?}",
        dark.unit_value
    );
    assert!(dark.unit_value[1].is_nan());
    assert!(dark.statement.contains("albedo"), "{}", dark.statement);
    let rows = crate::landscape_views::extra_rows(&g, "glaciers", 3, 0, None);
    assert!(rows.iter().any(|r| r.0 == "Bare-ice albedo"), "{rows:?}");
}

#[test]
fn a_wetland_order_drains_after_its_delay_and_conserves_water() {
    let f = Fixture::new("wetland-drain", &["landcover", "wetlands"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    assert!(g.landscape.as_ref().unwrap().has_wetlands());
    let now = g.basin().wetland_share(2);
    assert!((now - 0.08).abs() < 1e-12);
    // The land-cover tiles do not carry the wetland group any more.
    assert!(
        g.basin()
            .landcover
            .as_ref()
            .unwrap()
            .group_share(2, "wetland")
            < 1e-12
    );
    let action = Action::Wetland {
        unit: 2,
        share: 0.02,
        units: 0.0,
    };
    let quote = c.quote(&g, &action).unwrap();
    assert!(quote.capex_meur > 0.0, "{quote:?}");
    assert!(quote.effect.contains("Drains"), "{}", quote.effect);
    // Restoring costs more per hectare than draining.
    let restore = c
        .quote(
            &g,
            &Action::Wetland {
                unit: 2,
                share: 0.14,
                units: 0.0,
            },
        )
        .unwrap();
    assert!(restore.effect.contains("Restores"));
    assert!(restore.capex_meur > quote.capex_meur);
    c.plan(&g, action).unwrap();
    let mut worst: f64 = 0.0;
    for _ in 0..4 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
    }
    assert!((g.basin().wetland_share(2) - 0.02).abs() < 1e-12);
    assert!(worst < 1e-3, "balance error {worst} mm");
    // The history of later years does not bring the wetland tiles back.
    assert!(
        g.basin()
            .landcover
            .as_ref()
            .unwrap()
            .group_share(2, "wetland")
            < 1e-12
    );
}

#[test]
fn a_wetland_order_needs_a_wetland_layer_and_a_land_use_order_refuses_the_wetland_group() {
    let f = Fixture::new("wetland-none", &["landcover"]);
    let (c, g) = campaign_with_landscape(&f, 1.0);
    let action = Action::Wetland {
        unit: 2,
        share: 0.05,
        units: 0.0,
    };
    assert!(
        c.quote(&g, &action)
            .unwrap_err()
            .contains("no wetland data")
    );
    let f = Fixture::new("wetland-landuse", &["landcover", "wetlands"]);
    let (c, g) = campaign_with_landscape(&f, 1.0);
    let order = Action::LandUse {
        unit: 2,
        targets: vec![("wetland".to_string(), 0.1)],
        units: 0.0,
    };
    assert!(c.quote(&g, &order).unwrap_err().contains("own order"));
    // Too large a change is refused with the reason.
    let big = Action::Wetland {
        unit: 2,
        share: 0.0,
        units: 0.0,
    };
    assert!(c.quote(&g, &big).is_ok());
    let too_much = Action::Wetland {
        unit: 1,
        share: 0.25,
        units: 0.0,
    };
    assert!(c.quote(&g, &too_much).unwrap_err().contains("at most"));
}

#[test]
fn restoring_is_bounded_by_the_potential_moves_the_groups_and_sends_a_message() {
    let f = Fixture::new(
        "wetland-potential",
        &["landcover", "wetlands", "wetland-potential"],
    );
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    let restore = |unit: usize, share: f64| Action::Wetland {
        unit,
        share,
        units: 0.0,
    };
    assert_eq!(c.scape.wetland_bounds(&g, 2), Some((0.08, 0.12)));
    // Above the potential of the unit: refused with the reason; a unit without potential
    // cannot be restored, only kept.
    let err = c.quote(&g, &restore(2, 0.15)).unwrap_err();
    assert!(err.contains("restoration potential"), "{err}");
    assert!(c.quote(&g, &restore(0, 0.02)).is_err());
    let quote = c.quote(&g, &restore(2, 0.12)).unwrap();
    assert!(quote.effect.contains("Restores"), "{}", quote.effect);
    assert!(
        quote.effect.contains("Environmental groups +"),
        "{}",
        quote.effect
    );
    assert!(quote.effect.contains("Farmers -"), "{}", quote.effect);
    // No change yet: no standing approval shift.
    assert!(c.scape.wetland_shocks(&g).is_empty());
    c.plan(&g, restore(2, 0.12)).unwrap();
    let mut messages = Vec::new();
    for _ in 0..5 {
        let out = c.advance(&mut g).unwrap();
        messages.extend(out.messages.clone());
    }
    assert!((g.basin().wetland_share(2) - 0.12).abs() < 1e-12);
    let m = messages
        .iter()
        .find(|m| m.kind == "wetland")
        .expect("a wetland message");
    assert!(
        m.text.starts_with("Wetland restored in unit 2"),
        "{}",
        m.text
    );
    // The restored area shifts the groups: farmers lose, environmental groups gain, in
    // proportion to the restored share of the basin.
    let net = c.scape.wetland_net_percent(&g, None);
    let area: f64 = g.package().reaches.iter().map(|r| r.area_km2).sum();
    let expected = 100.0 * 0.04 * g.package().reaches[2].area_km2 / area;
    assert!((net - expected).abs() < 1e-9, "{net} {expected}");
    let shocks = c.scape.wetland_shocks(&g);
    let points = |id: &str| {
        shocks
            .iter()
            .find(|s| s.group.as_deref() == Some(id))
            .unwrap()
            .points
    };
    assert!(points("farmers") < 0.0 && points("environmentalists") > 0.0);
    assert!((points("environmentalists") - 8.0 * net).abs() < 1e-9);
    // The next season's "why" names the cause.
    c.advance(&mut g).unwrap();
    let why = c.why().unwrap();
    let env = why
        .groups
        .iter()
        .find(|x| x.id == "environmentalists")
        .unwrap();
    assert!(env.contributions.iter().any(|x| matches!(
        &x.cause,
        upstream_game::groups::Cause::Event(e) if e == "wetlands restored"
    )));
}

#[test]
fn the_wetland_preview_applies_the_order_and_shows_the_unit_flows() {
    let f = Fixture::new("wetland-preview", &["landcover", "wetlands"]);
    let (mut c, g) = campaign_with_landscape(&f, 1.0);
    let p = c
        .preview(
            &g,
            &Action::Wetland {
                unit: 2,
                share: 0.0,
                units: 0.0,
            },
        )
        .unwrap();
    let peak = p
        .series
        .iter()
        .find(|s| s.label.starts_with("Highest daily flow, unit 2"))
        .expect("a peak-flow series");
    assert!(
        p.series
            .iter()
            .any(|s| s.label.starts_with("Lowest daily flow"))
    );
    // Same weather with and without: draining changes the flows of the unit.
    let differs = peak
        .with
        .iter()
        .zip(&peak.without)
        .any(|(a, b)| (a.p50 - b.p50).abs() > 1e-9);
    assert!(differs, "{peak:?}");
}

#[test]
fn the_wetland_view_reveals_potential_and_storage_with_knowledge() {
    use crate::views::{DisplayGrid, ViewTable};
    let f = Fixture::new(
        "wetland-view",
        &["landcover", "wetlands", "wetland-potential"],
    );
    let (_, mut g) = campaign_with_landscape(&f, 1.0);
    let unit: Vec<u16> = (0..64)
        .map(|i| 2 * (i / 32) as u16 + ((i % 8) / 4) as u16)
        .collect();
    let elevation: Vec<f32> = (0..64).map(|i| i as f32 * 10.0).collect();
    let grid = DisplayGrid::new(8, 8, unit, elevation, 4);
    let table = ViewTable::default_table();
    let view = table.view("wetlands").expect("the wetlands view");
    let classes = |level: u8| {
        crate::wetland_views::build(view, level, &g, &grid)
            .unwrap()
            .legend
            .classes
            .iter()
            .map(|c| c.0.clone())
            .collect::<Vec<_>>()
    };
    // Level 1: the mapped wetlands only.
    let one = classes(1);
    assert!(one.contains(&"Wetland".to_string()), "{one:?}");
    assert!(!one.iter().any(|c| c.starts_with("Restorable")));
    // Level 2: the restoration potential appears.
    assert!(classes(2).iter().any(|c| c.starts_with("Restorable")));
    // Level 3: the wetland cells show their storage state.
    assert!(classes(3).iter().any(|c| c.starts_with("Wetland, ")));
    let frame = crate::wetland_views::build(view, 1, &g, &grid).unwrap();
    assert!((frame.unit_value[2] - 8.0).abs() < 1e-9);
    assert!(frame.statement.contains("km2"), "{}", frame.statement);
    let rows = crate::wetland_views::extra_rows(&g, "wetlands", 1, 2);
    assert!(rows.iter().any(|r| r.0 == "Wetland now"), "{rows:?}");
    assert!(!rows.iter().any(|r| r.0 == "Restorable"));
    let rows = crate::wetland_views::extra_rows(&g, "wetlands", 3, 2);
    assert!(rows.iter().any(|r| r.0 == "Restorable"));
    assert!(rows.iter().any(|r| r.0 == "Stored water"), "{rows:?}");
    // The level follows the knowledge tree.
    let level = |g: &Game| {
        let k = &g.knowledge;
        view.resolve(
            k.owned(),
            &k.station_types_present(),
            &k.tree,
            &k.network.types,
        )
        .level
    };
    assert_eq!(level(&g), 1);
    g.knowledge.grant_node("nmhs").unwrap();
    assert_eq!(level(&g), 2);
    g.knowledge.grant_node("hydrological_model").unwrap();
    assert_eq!(level(&g), 3);
    // Other views get no wetland rows.
    assert!(crate::wetland_views::extra_rows(&g, "landcover", 1, 2).is_empty());
}

/// The wetland layer of a real package against the same package without it: same seed, no
/// player action, the daily outlet discharge of every season. Needs two exported packages,
/// `UPSTREAM_DATA` with the wetland layer and `UPSTREAM_DATA_CONTROL` without; run with
/// `UPSTREAM_DEV_KEEP_OFFICE=1 cargo test --release -p upstream-godot real_wetland -- --include-ignored --nocapture`.
#[test]
#[ignore = "needs two exported game packages"]
fn real_wetland_layer_keeps_the_discharge_of_the_package() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = |var: &str| std::path::PathBuf::from(std::env::var(var).expect(var));
    let seasons: usize = std::env::var("UPSTREAM_SEASONS_CHECK")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(120);
    let mut runs = Vec::new();
    for var in ["UPSTREAM_DATA", "UPSTREAM_DATA_CONTROL"] {
        let (mut c, mut g) =
            Campaign::load(&path(var), &root.join("regions"), "austria", 1).unwrap();
        let mut daily = Vec::new();
        let mut season_mm = Vec::new();
        for _ in 0..seasons {
            if c.state().status != GameStatus::Running {
                break;
            }
            let out = c.advance(&mut g).unwrap();
            daily.extend(out.report.daily_discharge_m3s.iter().copied());
            season_mm.push(out.report.discharge_mm);
        }
        println!(
            "{var}: wetland layer {}, {} seasons",
            g.basin().wetlands.is_some(),
            season_mm.len()
        );
        runs.push((daily, season_mm));
    }
    let (a, b) = (&runs[0], &runs[1]);
    let n = a.0.len().min(b.0.len());
    let mean_b = b.0[..n].iter().sum::<f64>() / n as f64;
    let max_abs = (0..n).map(|i| (a.0[i] - b.0[i]).abs()).fold(0.0, f64::max);
    let total = |x: &[f64]| x[..n].iter().sum::<f64>();
    let worst_season =
        a.1.iter()
            .zip(&b.1)
            .map(|(x, y)| (x - y).abs() / y.max(1e-9))
            .fold(0.0, f64::max);
    let annual_max = |x: &[f64]| {
        x[..n]
            .chunks(365)
            .map(|c| c.iter().copied().fold(0.0, f64::max))
            .sum::<f64>()
    };
    println!(
        "days {n}: mean {mean_b:.3} m3/s, volume difference {:+.4} %, largest daily difference {max_abs:.4} m3/s, largest season difference {:.4} %, sum of yearly maxima {:+.4} %",
        100.0 * (total(&a.0) / total(&b.0) - 1.0),
        100.0 * worst_season,
        100.0 * (annual_max(&a.0) / annual_max(&b.0) - 1.0)
    );
    assert!(
        worst_season < 0.01,
        "season discharge differs by {worst_season}"
    );
}

#[test]
fn the_tap_water_row_shows_only_what_a_laboratory_in_the_unit_measures() {
    use upstream_sim::observe::stations::Location;
    let f = Fixture::new("tap", &["quality"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    c.advance(&mut g).unwrap();
    let tap = |g: &Game, unit: usize| {
        crate::landscape_views::extra_rows(g, "nitrate", 1, unit, None)
            .into_iter()
            .find(|r| r.0 == "Tap water")
            .map(|r| r.1)
    };
    let truth = g.landscape.as_ref().unwrap().last_nodes[2].nitrate_mean;
    let text = tap(&g, 2).expect("the unit has a public supply");
    assert!(text.starts_with("not measured"), "{text}");
    assert!(!text.contains(&format!("{truth:.1}")), "{text}");
    // A laboratory in another unit does not measure this one.
    g.knowledge.grant_node("water_quality_lab").unwrap();
    g.knowledge
        .add_station("water_quality_lab", Location::Unit(0), None)
        .unwrap();
    assert!(tap(&g, 2).unwrap().starts_with("not measured"));
    // One in the unit does, with the error of its station type.
    let id = g
        .knowledge
        .add_station("water_quality_lab", Location::Unit(2), None)
        .unwrap();
    let text = tap(&g, 2).unwrap();
    assert!(
        text.contains(&format!("measured by station {id}")),
        "{text}"
    );
    assert!(text.contains("+-") && text.contains("samples"), "{text}");
    // A failed laboratory measures nothing.
    g.knowledge.network.stations[id].failed = true;
    assert!(tap(&g, 2).unwrap().contains("out of service"));
}

#[test]
fn the_water_use_view_adds_the_wells_as_an_estimate() {
    use crate::sites::{SELF_SUPPLY_REL_SIGMA, Settlement, Sites};
    use crate::views::{DisplayGrid, ViewTable, appearance::Kind, frame::Legend};
    let f = Fixture::new("wateruse", &["landcover"]);
    let (_, g) = campaign_with_landscape(&f, 1.0);
    let year = g.current_date().map_or(2000, |d| d.year);
    let town = |unit: usize, own: f64| Settlement {
        name: format!("Town {unit}"),
        main: true,
        unit,
        population: vec![500.0],
        demand_m3d: vec![40.0],
        self_supply_m3d: vec![own],
        connected_share: vec![0.8],
        household_l_day: vec![100.0],
        ..Settlement::default()
    };
    let sites = Sites {
        years: vec![year],
        settlements: vec![town(0, 10.0), town(1, 0.0)],
        industry: Vec::new(),
    };
    let unit: Vec<u16> = (0..64).map(|i| ((i % 8) / 4) as u16).collect();
    let grid = DisplayGrid::new(8, 8, unit, vec![0.0; 64], 4);
    let table = ViewTable::default_table();
    let frame =
        crate::landscape_views::build(table.view("water_use").unwrap(), 1, &g, &grid, Some(&sites))
            .unwrap();
    // Unit 0: 40 public plus 10 from wells, an estimate; unit 1 public supply only.
    assert_eq!(frame.unit_value[0], 50.0);
    assert_eq!(frame.unit_kind[0], Kind::Estimated);
    assert!((frame.unit_sigma[0] - SELF_SUPPLY_REL_SIGMA * 10.0).abs() < 1e-9);
    assert_eq!(frame.unit_value[1], 40.0);
    assert_eq!(frame.unit_kind[1], Kind::Static);
    let hatch = |u: u16| frame.cells[grid.unit.iter().position(|&x| x == u).unwrap()][1];
    assert!(hatch(0) > 0.0 && hatch(1) == 0.0);
    assert!(frame.statement.contains("wells"), "{}", frame.statement);
    assert_ne!(frame.legend.key, Legend::default().key);
    let rows = crate::landscape_views::extra_rows(&g, "water_use", 1, 0, Some(&sites));
    assert!(rows[0].1.contains("wells about 10"), "{rows:?}");
}

/// The fertiliser and road-salt laws, the connection lead of the grants and the public-health
/// law and care level are the player's rules: in a unit abroad (unit 2, the farm unit) the
/// quality chain keeps the sources and the measures of no law; the player's farm unit 3 follows
/// them.
#[test]
fn the_rules_of_the_quality_chain_skip_foreign_units() {
    let f = Fixture::new("foreign-rules", &["quality", "landcover"]);
    let cfg = Config::load(&regions().join("common"), &regions().join("austria")).unwrap();
    let neighbour = cfg.country.neighbour[0].id.clone();
    let owned = || {
        let mut pack = package(8);
        pack.owners = Some(crate::package::Owners {
            country: vec!["A".into(), "A".into(), "B".into(), "A".into()],
            neighbour: vec![None, None, Some(neighbour.clone()), None],
        });
        pack
    };
    let run = |laws: bool| {
        let (mut c, mut g) = campaign_with_package(&f, 1.0, owned());
        if laws {
            c.inputs.fertiliser_surplus_multiplier = 0.5;
            c.inputs.road_salt_multiplier = 0.5;
            c.inputs.public_health_multiplier = 0.3;
            c.state.grants.lead_years = 20.0;
        }
        c.advance(&mut g).unwrap();
        let basin = g.basin();
        let loads: Vec<f64> = basin
            .quality
            .as_ref()
            .unwrap()
            .loads
            .iter()
            .map(|l| l.n_g)
            .collect();
        let supply = basin.quality.as_ref().unwrap().supply.as_ref().unwrap();
        let measures = (supply.measures_of(2), supply.measures_of(3));
        let q = g.landscape.as_ref().unwrap().quality.as_ref().unwrap();
        let sources = (
            q.unit_sources(2).unwrap().clone(),
            q.unit_sources(3).unwrap().clone(),
        );
        if laws {
            // The inspector says the law does not reach the unit abroad.
            let row = |u| {
                crate::landscape_views::law_rows(&g, "nitrate", u)[0]
                    .1
                    .clone()
            };
            assert!(row(2).contains("not under your laws"), "{}", row(2));
            assert!(row(3).contains("cut by"), "{}", row(3));
        }
        (loads, measures, sources)
    };
    let (loads0, _, (foreign0, own0)) = run(false);
    let (loads1, (m_foreign, m_own), (foreign1, own1)) = run(true);
    // Abroad: the sources and loads of no law.
    assert_eq!(foreign1, foreign0);
    assert_eq!(loads1[2], loads0[2]);
    assert_eq!(m_foreign.exposure_multiplier, 1.0);
    assert_eq!(m_foreign.care_level, cfg.rules.cholera.care_base);
    // At home: half the fertiliser surplus and salted roads, the law's exposure.
    assert_eq!(own1.n_surplus_multiplier, 0.5);
    assert!((own1.salted_road_km - 0.5 * own0.salted_road_km).abs() < 1e-9);
    assert!(own1.sewer_connection >= own0.sewer_connection);
    assert!(loads1[3] < loads0[3], "{} -> {}", loads0[3], loads1[3]);
    assert!((m_own.exposure_multiplier - 0.3).abs() < 1e-12);
}

/// The fertiliser and road-salt laws through the game: the quote names the approval shifts and
/// the enforcement cost, the laws come into force after their delay, the quality chain gets the
/// multipliers and the inspector rows of the nitrate and water-quality views say so.
#[test]
fn fertiliser_and_road_salt_laws_reach_the_loads_and_the_inspector() {
    let f = Fixture::new("land-laws", &["quality", "landcover"]);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    let rows = |g: &Game, view: &str| crate::landscape_views::law_rows(g, view, 2);
    assert!(rows(&g, "nitrate")[0].1.contains("no law in force"));
    assert!(rows(&g, "quality")[0].1.contains("no law in force"));
    let (approval, enforcement) = c.policy_effects("fertiliser_limit", 1.0, None);
    let points = |name: &str| approval.iter().find(|a| a.0 == name).map(|a| a.1);
    assert!(points("Farmers").is_some_and(|p| p < -30.0), "{approval:?}");
    assert!(points("Environmental groups").is_some_and(|p| p > 30.0));
    assert!(enforcement > 0.0);
    // Repealing towards the level in force changes nothing.
    assert!(c.policy_effects("fertiliser_limit", 0.0, None).0.is_empty());
    // Enough political capital for both laws in one turn.
    c.state.political_capital = 100.0;
    c.plan_policy("fertiliser_limit", 1.0, None).unwrap();
    c.plan_policy("road_salt_limit", 1.0, None).unwrap();
    let views = c.policy_views();
    assert!(views.iter().filter(|p| p.planned).count() == 2);
    for _ in 0..6 {
        c.advance(&mut g).unwrap();
    }
    let (fert, salt) = g
        .landscape
        .as_ref()
        .unwrap()
        .quality
        .as_ref()
        .unwrap()
        .law_multipliers();
    assert!(fert < 0.9 && salt < 0.9, "{fert} {salt}");
    let n = rows(&g, "nitrate");
    assert!(
        n[0].0 == "Fertiliser limit" && n[0].1.contains("cut by"),
        "{n:?}"
    );
    assert!(rows(&g, "quality")[0].1.contains("cut by"));
    assert!(rows(&g, "bacteria").is_empty());
}

/// Moisture links of the synthetic package: units 0 and 2 lie in cell A, units 1 and 3 in cell B downwind;
/// in every month 10 % of A's evaporation rains out in A, 30 % in B and 20 % beyond the units.
fn write_moisture(f: &Fixture) {
    let dir = f.path().join("landscape/moisture");
    std::fs::create_dir_all(&dir).unwrap();
    let mut links = String::from("month,src_lat,src_lon,tgt_lat,tgt_lon,fraction\n");
    for m in 1..=12 {
        links.push_str(&format!(
            "{m},47.5,14.5,47.5,14.5,0.1\n{m},47.5,14.5,47.5,15.5,0.3\n"
        ));
        links.push_str(&format!(
            "{m},47.5,14.5,47.5,16.5,0.2\n{m},47.5,15.5,47.5,16.5,0.4\n"
        ));
    }
    std::fs::write(dir.join("links.csv"), links).unwrap();
    std::fs::write(
        dir.join("unit_cells.csv"),
        "unit,lat,lon,weight\n0,47.5,14.5,1\n1,47.5,15.5,1\n2,47.5,14.5,1\n3,47.5,15.5,1\n",
    )
    .unwrap();
}

/// Roadmap item 13: paving over most of a farming unit lowers its evapotranspiration, so less moisture
/// rains out downwind (the downwind unit gets less precipitation, within the budget of the tracked
/// evaporation change times the response 0.5), and warms the unit (urban heat island, night more than
/// day). Without a change the forcing is the package's and the season is the same as without the links.
#[test]
fn land_use_changes_the_weather_locally_and_downwind() {
    let f = Fixture::new("landweather", &["landcover", "moisture"]);
    write_moisture(&f);
    let plain = Fixture::new("landweather-plain", &["landcover"]);
    let (mut c0, mut g0) = campaign_with_landscape(&plain, 1.0);
    let (mut c, mut g) = campaign_with_landscape(&f, 1.0);
    assert!(
        g.landscape
            .as_ref()
            .unwrap()
            .components()
            .contains(&"moisture".to_string())
    );
    // No change yet: identical seasons with and without the moisture links.
    let a = c0.advance(&mut g0).unwrap().report.precipitation_mm;
    let b = c.advance(&mut g).unwrap().report.precipitation_mm;
    assert_eq!(a, b);
    assert_eq!(
        g.landscape
            .as_ref()
            .unwrap()
            .last_land_weather()
            .d_precip_m3,
        0.0
    );
    // Town over 80 % of unit 2.
    let mut ls = g.landscape.take().unwrap();
    let targets = vec![("built".to_string(), 0.8)];
    let shares = ls.shares_for_targets(g.basin(), 2, &targets).unwrap();
    ls.change_land_use(g.basin_mut(), 2, &shares);
    g.landscape = Some(ls);
    let mut worst: f64 = 0.0;
    let mut summer = None;
    for _ in 0..8 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
        if out.season.code() == "JJA" {
            summer = Some(g.landscape.as_ref().unwrap().last_land_weather().clone());
        }
    }
    assert!(worst < 1e-3, "balance error {worst} mm");
    let w = summer.expect("a summer was played");
    assert!(w.d_et_m3 < 0.0, "less evapotranspiration: {}", w.d_et_m3);
    assert!(w.d_precip_m3 < 0.0, "less rain: {}", w.d_precip_m3);
    assert!(
        w.unit_precip_mm[1] < 0.0 && w.unit_precip_mm[3] < 0.0,
        "downwind units"
    );
    // Band: no response at the low end, twice the central change at the high end.
    assert_eq!(w.d_precip_low_m3, 0.0);
    assert!((w.d_precip_high_m3 - 2.0 * w.d_precip_m3).abs() < 1e-6 * w.d_precip_m3.abs());
    // Budget: the rain change of the units is at most the response (0.5) times the evaporation change
    // tracked to them (60 % of cell A's evaporation is tracked, 40 % of it to the units' cells).
    assert!(w.d_precip_m3.abs() <= 0.5 * w.d_et_m3.abs() + 1e-6);
    // Local climate: the town is warmer (0.65 K for a whole unit; here 80 % minus the old town share).
    let t = w.unit_temp_k[2] / w.days as f64;
    assert!(t > 0.3 && t < 0.65, "unit 2 warmer by {t} K");
    assert!(
        w.unit_temp_k[0].abs() < 1e-12,
        "unchanged units keep their temperature"
    );
}

/// A basin without glaciers and without dated water bodies follows the calendar as well: its own
/// clock has 365 days and would run one day ahead after every leap year.
#[test]
fn a_basin_without_glaciers_follows_the_calendar_through_a_leap_year() {
    for layers in [&["landcover"][..], &[]] {
        let fixture = Fixture::new("leap-year-plain", layers);
        let (mut c, mut g) = campaign_with_package(&fixture, 1.0, super::tests::package(8));
        for season in 0..20 {
            c.advance(&mut g).unwrap();
            c.state.status = GameStatus::Running;
            let next = crate::landscape::calendar_day(g.current_date().unwrap());
            assert_eq!(g.calendar_days().0, next, "{layers:?}, season {season}");
        }
    }
}

/// The natural reference of the ecology takes its calendar from the model after the landscape set
/// the day from the date: 29 February keeps the number of the day before, which the reference must
/// follow.
#[test]
fn the_natural_reference_follows_the_calendar_through_a_leap_year() {
    let fixture = Fixture::new("leap-year", &["landcover", "glaciers"]);
    let (mut c, mut g) = campaign_with_package(&fixture, 1.0, super::tests::package(8));
    g.attach_natural_reference();
    for season in 0..20 {
        c.advance(&mut g).unwrap();
        c.state.status = GameStatus::Running;
        let (model, natural) = g.calendar_days();
        assert_eq!(natural, Some(model), "season {season}");
    }
}
