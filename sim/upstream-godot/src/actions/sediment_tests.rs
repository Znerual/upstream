//! Bound on the suspended sediment of every unit in a campaign on the exported country package.

use super::*;
use std::path::{Path, PathBuf};

/// Highest season mean of suspended sediment that a unit may show, mg/l. Rivers of the Alps carry a few thousand in the
/// mean of a glacier-melt season and more only in a flood; 10,000 for a whole season is not water with sediment any more
/// but a sign of mass that stays while its water leaves (estimate; docs/validation, entry 2026-12-26-10).
const BOUND_MG_L: f64 = 10_000.0;

/// Copy of the region tables `common` and `austria` in a folder of this process, with a flood record of one year instead of 80.
/// The run over the record gives the flood statistics and the usual water (`actions/costs.rs`), which do not reach the sediment, and
/// took 200 of the 215 seconds of the test: the season means of all units are the same bit for bit with either length.
fn regions_with_a_short_flood_record(regions: &Path) -> PathBuf {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let path = entry.unwrap().path();
            let target = to.join(path.file_name().unwrap());
            if path.is_dir() {
                copy(&path, &target);
            } else {
                std::fs::copy(&path, &target).unwrap();
            }
        }
    }
    let dir = std::env::temp_dir().join(format!("upstream-sediment-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for name in ["common", "austria"] {
        copy(&regions.join(name), &dir.join(name));
    }
    let actions = dir.join("common/actions.toml");
    let text = std::fs::read_to_string(&actions).unwrap();
    let line = "\nrecord_years = 80\n";
    assert_eq!(text.matches(line).count(), 1, "{}", actions.display());
    std::fs::write(&actions, text.replace(line, "\nrecord_years = 1\n")).unwrap();
    dir
}

/// Plays the country from 1950 with a small reservoir at every river from which a canal or tunnel takes water: there the
/// sediment once stayed behind in the reservoir, up to 47,563 mg/l in a season mean. Without the repair the first season fails
/// (18,539 mg/l in unit 599), so four seasons are enough for this fault; growth over decades needs the long campaign of
/// docs/validation, entry 2026-12-26-10.
#[test]
#[ignore = "slow tier"]
fn no_unit_turns_to_mud_in_a_campaign() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("data/export/austria");
    if !dir.exists() {
        println!("no package {}: not tested", dir.display());
        return;
    }
    let regions = regions_with_a_short_flood_record(&root.join("regions"));
    let (mut c, mut g) = Campaign::load(&dir, &regions, "austria", 1).unwrap();
    std::fs::remove_dir_all(&regions).unwrap();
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
