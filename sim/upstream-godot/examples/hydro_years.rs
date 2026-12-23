//! Plays a package without player action and writes the hydropower of every season: the input of
//! the comparison with the record (`regions/<region>/hydropower_national.csv`, `energy_history.csv`).
//!
//! Usage: `UPSTREAM_DEV_KEEP_OFFICE=1 hydro_years PACKAGE REGION START END OUT.csv [PLANTS.csv]`
//! Columns, GWh: national generation; the package's plants (national share); small hydropower; rest
//! of the country; of the package's plants the output of run-of-river, storage and pumped-storage
//! plants. PLANTS.csv: per plant the inflow share, mean flow and storage as resolved, and the mean
//! annual output over the run.
//!
//! `store_mm3` and `reservoir_mm3` are the water in the plants' own stores and in the reservoirs of the
//! basin at the end of the season. `UPSTREAM_REGIONS=DIR` reads the region tables from `DIR` (a variant
//! of a switch) instead of the repository's `regions/`.

use std::fmt::Write as _;
use std::path::Path;

use upstream_game::modes::RunSetup;
use upstream_godot::{actions::Campaign, load_progress::Progress};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (package, region, start, end, out) = match args.as_slice() {
        [_, p, r, s, e, o] | [_, p, r, s, e, o, _] => (p, r, s, e, o),
        _ => panic!("usage: hydro_years PACKAGE REGION START END OUT.csv [PLANTS.csv]"),
    };
    let year = |s: &String| s.parse::<i32>().expect("a year");
    let (start, end) = (year(start), year(end));
    let regions = std::env::var("UPSTREAM_REGIONS").map_or_else(
        |_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions"),
        std::path::PathBuf::from,
    );
    let setup = RunSetup {
        start_year: (start > 0).then_some(start),
        end_year: end + 1,
        ..RunSetup::default()
    };
    let (mut c, mut g) = Campaign::load_run(
        Path::new(package),
        &regions,
        region,
        1,
        &setup,
        &Progress::none(),
    )
    .expect("the package loads");
    let mut text = String::from(
        "year,season,national_gwh,package_gwh,small_gwh,rest_gwh,river_gwh,storage_gwh,pumped_gwh,store_mm3,reservoir_mm3\n",
    );
    let mut sums: Vec<f64> = Vec::new();
    let mut seasons = 0usize;
    loop {
        let o = c.advance(&mut g).expect("the season plays");
        if o.year > end {
            break;
        }
        let h = c.hydro.as_ref().expect("hydropower tables");
        let s = h.last.as_ref().expect("a season was stepped");
        let mut kinds = [0.0; 3];
        sums.resize(s.plants.len(), 0.0);
        for (i, (p, r)) in s.plants.iter().zip(h.plants()).enumerate() {
            let k = match r.plant.kind.name() {
                "run_of_river" => 0,
                "storage" => 1,
                _ => 2,
            };
            kinds[k] += p.energy_mwh * r.plant.national_share / 1000.0;
            sums[i] += p.energy_mwh / 1000.0;
        }
        seasons += 1;
        let reservoirs: f64 = g
            .basin()
            .river
            .waterbodies
            .iter()
            .flatten()
            .filter_map(|b| match b {
                upstream_sim::lakes::Waterbody::Reservoir(r) => Some(r.storage_m3),
                upstream_sim::lakes::Waterbody::Lake(_) => None,
            })
            .sum();
        let _ = writeln!(
            text,
            "{},{},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1}",
            s.year,
            s.season,
            s.national_gwh,
            s.package_gwh,
            s.small_gwh,
            s.rest_gwh,
            kinds[0],
            kinds[1],
            kinds[2],
            h.own_store_m3() / 1e6,
            reservoirs / 1e6,
        );
    }
    std::fs::write(out, text).expect("the output is written");
    if let Some(path) = args.get(6) {
        let h = c.hydro.as_ref().expect("hydropower tables");
        let mut text = String::from(
            "id,name,kind,unit,intake_unit,inflow_share,mean_flow_m3s,design_flow_m3s,storage_m3,\
             full_load_hours,catchment_km2,waterbody,national_share,gwh_year\n",
        );
        for (r, e) in h.plants().iter().zip(&sums) {
            let p = &r.plant;
            let _ = writeln!(
                text,
                "{},{},{},{},{},{:.4},{:.3},{:.3},{:.0},{},{},{},{:.2},{:.1}",
                p.id,
                p.name.replace(',', " "),
                p.kind.name(),
                p.unit,
                p.intake(),
                r.inflow_share,
                r.mean_flow_m3s,
                r.design_flow_m3s,
                r.storage_m3,
                p.full_load_hours.map_or(String::new(), |v| v.to_string()),
                p.catchment_km2.map_or(String::new(), |v| v.to_string()),
                u8::from(p.waterbody),
                p.national_share,
                e * 4.0 / seasons as f64,
            );
        }
        std::fs::write(path, text).expect("the plant table is written");
    }
}
