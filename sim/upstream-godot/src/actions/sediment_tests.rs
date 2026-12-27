//! Bound on the suspended sediment of every unit in a campaign on the exported country package.

use super::*;

/// Highest season mean of suspended sediment that a unit may show, mg/l. Rivers of the Alps carry a few thousand in the
/// mean of a glacier-melt season and more only in a flood; 10,000 for a whole season is not water with sediment any more
/// but a sign of mass that stays while its water leaves (estimate; docs/validation, entry 2026-12-26-10).
const BOUND_MG_L: f64 = 10_000.0;

/// Plays the country from 1950 with a small reservoir at every river from which a canal or tunnel takes water: there the
/// sediment once stayed behind in the reservoir, up to 47,563 mg/l in a season mean.
#[test]
#[ignore = "slow tier"]
fn no_unit_turns_to_mud_in_a_campaign() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("data/export/austria");
    if !dir.exists() {
        println!("no package {}: not tested", dir.display());
        return;
    }
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    let mut from: Vec<usize> = g.basin().river.diversions.iter().map(|d| d.from).collect();
    from.retain(|&u| g.basin().river.waterbodies[u].is_none());
    assert!(!from.is_empty(), "the package has canals from the start");
    for &u in &from {
        let body = crate::water::new_reservoir(1e5, c.mean_outflow_m3s(u), &c.params.reservoir);
        g.basin_mut().set_waterbody(u, body);
    }
    for _ in 0..4 {
        let out = c.advance(&mut g).unwrap();
        let landscape = g.landscape.as_ref().expect("the package has a landscape");
        let record = landscape.sediment_history.last().expect("a season");
        for (u, &ssc) in record.ssc_mean_mg_l.iter().enumerate() {
            assert!(
                (-1e-6..BOUND_MG_L).contains(&ssc),
                "unit {u}: {ssc} mg/l in the mean of season {} of {}",
                out.season.code(),
                out.year
            );
        }
    }
    let record = g
        .landscape
        .as_ref()
        .and_then(|l| l.sediment_history.last())
        .unwrap();
    println!(
        "highest at the end {:.0} mg/l",
        record.ssc_mean_mg_l.iter().copied().fold(0.0, f64::max)
    );
}
