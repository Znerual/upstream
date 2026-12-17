//! Tests of river restoration in the game loop (`restoration.rs`) on the synthetic four-unit
//! package with a river survey written for the test.

use super::landscape_tests::{Fixture, campaign_with_package};
use super::save_tests::pack;
use super::tests::package;
use super::*;
use crate::save;
use upstream_sim::ecology::{Element, Survey};

/// A small upland river: half of it straight, 2 km of built banks, a tenth of the corridor in town,
/// a piped kilometre, 1 km above a weir, fields on half of the corridor.
fn survey() -> Survey {
    Survey {
        fish_region: 30,
        river_km: 10.0,
        fish_km: 10.0,
        impounded_km: 1.0,
        sinuosity_km: 10.0,
        straight_km: 5.0,
        corridor_km: 10.0,
        urban_km: 1.0,
        arable_km: 5.0,
        morph_km: [4.0, 2.0, 1.0, 1.0, 1.0],
        ..Survey::default()
    }
}

/// Campaign with the survey on every unit and a record long enough for the river to follow.
fn river_campaign(f: &Fixture) -> (Campaign, Game) {
    let (mut c, mut g) = campaign_with_package(f, 1.0, package(13));
    g.attach_natural_reference();
    let regions = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let mut ecology = crate::ecology_game::EcologyGame::load(f.path(), &regions, "austria", 4)
        .unwrap()
        .unwrap();
    ecology.survey = vec![Some(survey()); 4];
    c.ecology = Some(ecology);
    (c, g)
}

fn order(unit: usize, km: f64) -> Action {
    Action::RiverRestoration {
        unit,
        km,
        units: 0.0,
    }
}

fn habitat(c: &Campaign, unit: usize) -> f64 {
    let e = c.ecology.as_ref().unwrap();
    e.status[unit]
        .elements
        .iter()
        .find(|x| x.0 == Element::Combined)
        .unwrap()
        .1
}

#[test]
fn an_order_is_priced_by_river_and_town_and_bounded_by_the_room() {
    let f = Fixture::new("restore-quote", &["landcover"]);
    let (mut c, mut g) = river_campaign(&f);
    c.advance(&mut g).unwrap();
    let rules = c.scape.rules.restoration.clone();
    // Straight 0.5, built 0.2, town 0.1: 8 km altered, nine tenths of it free-flowing.
    let all = rules.max_share * 0.9 * 8.0;
    assert!((c.restoration_km(1).1 - all).abs() < 1e-9);
    assert_eq!(format!("{:.1}", c.restoration_km(1).0), "0.0");
    let q = c.quote(&g, &order(1, 4.0)).unwrap();
    let size = rules.size_of(30);
    let price = 4.0 * (size.town_meur_per_km / 8.0 + 7.0 * size.open_meur_per_km / 8.0);
    assert!((q.capex_meur - price).abs() < 1e-6, "{q:?}");
    assert!(
        q.effect.contains("Status of the main river") && q.effect.contains("miss good status"),
        "{}",
        q.effect
    );
    assert!(q.effect.contains("Farmers"), "{}", q.effect);
    let err = |a: &Action, c: &Campaign, g: &Game| c.quote(g, a).unwrap_err();
    assert!(err(&order(1, all + 0.1), &c, &g).contains("at most"));
    assert!(err(&order(1, 0.1), &c, &g).contains("at least"));
    // What is ordered counts; zero asks for the rest, after which nothing is left.
    c.plan(&g, order(1, 4.0)).unwrap();
    c.plan(&g, order(1, 0.0)).unwrap();
    assert!(err(&order(1, 0.0), &c, &g).contains("restored or ordered"));
    c.ecology.as_mut().unwrap().survey[2] = None;
    assert!(err(&order(2, 1.0), &c, &g).contains("no river survey"));
    c.ecology.as_mut().unwrap().survey[2] = Some(Survey {
        straight_km: 0.0,
        urban_km: 0.0,
        morph_km: [9.0, 0.0, 0.0, 0.0, 1.0],
        ..survey()
    });
    assert!(err(&order(2, 0.0), &c, &g).contains("almost no"));
}

#[test]
fn the_river_follows_over_the_years_and_falls_back_after_the_removal() {
    let f = Fixture::new("restore-follow", &["landcover"]);
    let (mut c, mut g) = river_campaign(&f);
    c.advance(&mut g).unwrap();
    let before = habitat(&c, 1);
    c.plan(&g, order(1, 0.0)).unwrap();
    let build = c.cfg.project("river_restoration").unwrap().build_seasons as usize;
    let mut path = Vec::new();
    for _ in 0..build + 32 {
        c.advance(&mut g).unwrap();
        c.state.status = GameStatus::Running;
        path.push(habitat(&c, 1));
    }
    // Nothing changes while the diggers work; then the pressures fall, slowly, and stop.
    assert!((path[build - 2] - before).abs() < 1e-9, "{path:?}");
    let half = path[build + 11];
    let end = *path.last().unwrap();
    assert!(end < half && half < before, "{before} {half} {end}");
    assert!((end - path[build + 28]).abs() < 0.02 * (before - end));
    // Units without works stay as they were.
    assert!((habitat(&c, 2) - before).abs() < 1e-9);
    assert!(
        c.restoration_shocks()
            .iter()
            .any(|s| s.group.as_deref() == Some("environmentalists") && s.points > 0.0)
    );
    let fact = &c.reach_facts(&g)[1];
    assert!(fact.restored_km > 5.0 && fact.followed_km > 0.9 * fact.restored_km);
    assert!(fact.survey.as_ref().unwrap().straight_km < 5.0);

    // A save keeps the work and its age.
    let bytes = pack(&c, &g).encode().unwrap();
    let (_, saved) = save::decode(&bytes).unwrap();
    let (mut c2, mut g2) = river_campaign(&f);
    saved.restore(&mut c2, &mut g2).unwrap();
    assert_eq!(c2.river_works(), c.river_works());

    let uid = c
        .state
        .projects
        .iter()
        .find(|p| p.def == "river_restoration")
        .unwrap()
        .uid;
    let q = c.removal_quote(&g, uid).unwrap();
    assert!(q.consequences.iter().any(|t| t.contains("banks of")));
    c.plan_removal(&g, uid).unwrap();
    for _ in 0..5 {
        c.advance(&mut g).unwrap();
        c.state.status = GameStatus::Running;
    }
    assert!((habitat(&c, 1) - before).abs() < 1e-9);
    assert!(c.restoration_shocks().is_empty());
}

#[test]
fn land_given_back_counts_as_unfarmed_corridor() {
    let f = Fixture::new("restore-land", &["landcover"]);
    let (c, _) = river_campaign(&f);
    let rules = &c.scape.rules.restoration;
    let p = rules.params(rules.response_share);
    let mut s = survey();
    let works = super::restoration::RiverWorks {
        floodplain_ha: 40.0,
        land_ha: 10.0,
        strips: 1.0,
        ..Default::default()
    };
    c.apply_river_works(&mut s, &works, &p);
    let strip = 2.0 * c.scape.levers.buffer_width_m / p.corridor_width_m;
    let expected = 5.0 * (1.0 - p.response_share * (0.25 + strip));
    assert!((s.arable_km - expected).abs() < 1e-9);
    assert_eq!(s.straight_km, 5.0);
}
