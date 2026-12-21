//! The population path after the last demand table (`crate::population_path`) in the season loop.

use super::tests::campaign_with;
use upstream_game::population_path::{PopulationPath, UnitZone};

const MIGRATION_SETTINGS: &str = r#"
[path]
scenario = "migration"
national_source = "nat"
regional_source = "reg"
state_of_zone = 10000
district_of_zone = 100
status = "verified"
source = "test"

[path.migration]
growth_sensitivity = 4.0
debt_sensitivity = 0.1
debt_free_years = 1.0
min_factor = 0.0
max_factor = 1.5
"#;

/// State 1: 100 people in 2004 and 120 in 2008; natural change -1 a year, net migration 6 a
/// year. The flow of 2004 is the one applied in the first season of 2005.
const MIGRATION_TABLE: &str = "source,scenario,level,code,name,time,population
nat,migration,state,1,One,2004.5,100
nat,migration,state,1,One,2008.5,120
nat,migration,natural,1,One,2004,-1
nat,migration,migration,1,One,2004,6
nat,migration,natural,1,One,2005,-1
nat,migration,migration,1,One,2005,6
nat,migration,natural,1,One,2006,-1
nat,migration,migration,1,One,2006,6
nat,migration,natural,1,One,2007,-1
nat,migration,migration,1,One,2007,6
";

fn dynamic_campaign() -> (super::Campaign, crate::game::Game) {
    let (mut c, g) = campaign_with(2.0, true);
    let path = PopulationPath::parse(MIGRATION_SETTINGS, MIGRATION_TABLE)
        .unwrap()
        .unwrap();
    c.cfg.population = Some(path);
    c.population_zones = (0..4)
        .map(|unit| UnitZone {
            unit,
            zone: 10_101,
            home: true,
            persons: 100.0,
        })
        .collect();
    c.rebuild_population_path().unwrap();
    (c, g)
}

fn people(c: &super::Campaign, g: &crate::game::Game) -> f64 {
    c.demand_now(g).iter().map(|r| r.population).sum()
}

/// The economic factor of the last simulated year scales the net migration of the path: a
/// growth shortfall lowers the people of the next year, a boom raises them, and trend keeps
/// the published projection.
#[test]
fn the_economy_scales_the_migration_of_the_next_year() {
    let mut arms = Vec::new();
    for deviation in [-0.05, 0.0, 0.05] {
        let (mut c, mut g) = dynamic_campaign();
        while g.current_date().unwrap().season_year() < 2005 {
            c.advance(&mut g).unwrap();
        }
        let reference = upstream_game::economy::reference_growth(&c.cfg, &c.state);
        let last = c.last.as_mut().unwrap();
        last.turn.economy.growth_annual = reference + deviation;
        last.turn.budget.debt_after = 0.0;
        c.advance(&mut g).unwrap();
        arms.push((deviation, people(&c, &g)));
    }
    let base = arms[1].1;
    assert!(
        (arms[0].1 / base - (99.0 + 4.8) / (99.0 + 6.0)).abs() < 1e-9,
        "{arms:?}"
    );
    assert!(
        (arms[2].1 / base - (99.0 + 7.2) / (99.0 + 6.0)).abs() < 1e-9,
        "{arms:?}"
    );
    assert!(arms[0].1 < base && base < arms[2].1);
}

/// Seasons up to the last year of the demand table (2004 here, 2023 in the packages) are the same
/// with and without a path; after it the people and the demand follow the path.
#[test]
fn the_record_years_replay_with_the_population_path() {
    let (mut a, mut ga) = campaign_with(2.0, true);
    let (mut b, mut gb) = campaign_with(2.0, true);
    // Every unit grows by an eighth of its people a year after 2004.
    let path = (0..5)
        .map(|k| vec![1.0 + 0.125 * f64::from(k); 4])
        .collect();
    b.demand.set_people_path(path).unwrap();
    let (mut record, mut after) = (0, 0);
    let people = |c: &super::Campaign, g: &crate::game::Game| -> f64 {
        c.demand_now(g).iter().map(|r| r.population).sum()
    };
    while let Some(year) = ga.current_date().map(|d| d.season_year()) {
        let (pa, pb) = (people(&a, &ga), people(&b, &gb));
        let (Ok(x), Ok(y)) = (a.advance(&mut ga), b.advance(&mut gb)) else {
            break;
        };
        let (x, y) = (x.clone(), y.clone());
        if year <= 2004 {
            assert_eq!(pa, pb);
            assert_eq!(
                x.report.daily_unit_outflow_m3s,
                y.report.daily_unit_outflow_m3s
            );
            assert_eq!(x.summary, y.summary, "{year}");
            record += 1;
        } else {
            // A catchment package scales its national figures to the country's people; the
            // units' people follow the path.
            let k = 1.0 + 0.125 * f64::from(year - 2004).min(4.0);
            assert!((pb / pa - k).abs() < 1e-9, "{year}: {pb} against {pa}");
            assert_ne!(
                x.report.daily_unit_outflow_m3s,
                y.report.daily_unit_outflow_m3s
            );
            after += 1;
        }
    }
    assert!(
        record >= 8 && after >= 4,
        "{record} record and {after} later seasons"
    );
}

/// A save keeps the migration factors of the dynamic path and rebuilds the demand path on load
/// from the package's zones.
#[test]
fn a_saved_dynamic_path_keeps_its_migration_factors() {
    let (mut c, mut g) = dynamic_campaign();
    while g.current_date().unwrap().season_year() < 2005 {
        c.advance(&mut g).unwrap();
    }
    let reference = upstream_game::economy::reference_growth(&c.cfg, &c.state);
    let last = c.last.as_mut().unwrap();
    last.turn.economy.growth_annual = reference - 0.05;
    last.turn.budget.debt_after = 0.0;
    c.advance(&mut g).unwrap();
    let bytes = crate::save::pack(&c, &g, &crate::save::Origin::default(), "test", "Test", "")
        .unwrap()
        .encode()
        .unwrap();
    let (_, saved) = crate::save::decode(&bytes).unwrap();
    let (mut c2, mut g2) = dynamic_campaign();
    saved.restore(&mut c2, &mut g2).unwrap();
    assert_eq!(
        c.population.migration_factors,
        c2.population.migration_factors
    );
    assert_eq!(c.demand_now(&g), c2.demand_now(&g2));
    for _ in 0..4 {
        let a = c.advance(&mut g).unwrap().clone();
        let b = c2.advance(&mut g2).unwrap().clone();
        assert_eq!(a.summary, b.summary);
    }
}
