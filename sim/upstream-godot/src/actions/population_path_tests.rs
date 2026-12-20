//! The population path after the last demand table (`crate::population_path`) in the season loop.

use super::tests::campaign_with;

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
