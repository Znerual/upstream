//! Plays a package without player action and writes the electricity of every season for the test of the nine
//! regions (`docs/modules/power.md`, section 7): the mix of the country and the output of every hydropower plant.
//!
//! Usage: `UPSTREAM_DEV_KEEP_OFFICE=1 power_states PACKAGE REGION START END MIX.csv PLANTS.csv [REGIONS.csv]`
//! MIX.csv, GWh: consumption, hydropower, small hydropower, rest of the country, wind and solar, biomass, thermal
//! generation and net imports. PLANTS.csv: id, unit, year, season and the national share of the output, GWh.
//! REGIONS.csv: what the Energy window shows after every season: year, season, kind (state, hydro or border), name and GWh (balance and
//! hydropower of the state over four seasons, or net import of the season).
//! `UPSTREAM_REGIONS=DIR` reads the region tables from `DIR`.

use std::fmt::Write as _;
use std::path::Path;

use upstream_game::modes::RunSetup;
use upstream_godot::{actions::Campaign, load_progress::Progress};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (package, region, start, end, mix_out, plants_out) = match args.as_slice() {
        [_, p, r, s, e, m, l] | [_, p, r, s, e, m, l, _] => (p, r, s, e, m, l),
        _ => {
            panic!("usage: power_states PACKAGE REGION START END MIX.csv PLANTS.csv [REGIONS.csv]")
        }
    };
    let start: i32 = start.parse().expect("a year");
    let end: i32 = end.parse().expect("a year");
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
    let mut mix = String::from(
        "year,season,demand,hydro,small,rest,wind_solar,biomass,thermal,net_imports\n",
    );
    let mut plants = String::from("id,unit,year,season,gwh\n");
    let mut shown = String::from("year,season,kind,name,gwh\n");
    loop {
        let o = c.advance(&mut g).expect("the season plays");
        if o.year > end {
            break;
        }
        let h = c.hydro.as_ref().expect("hydropower tables");
        let s = h.last.as_ref().expect("a season was stepped");
        let m = c.state().energy.last().expect("a mix").clone();
        let _ = writeln!(
            mix,
            "{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2}",
            m.year,
            m.season_in_year,
            m.demand_gwh,
            m.hydro_gwh,
            s.small_gwh,
            s.rest_gwh,
            m.wind_solar_gwh,
            m.biomass_gwh,
            m.thermal_gwh,
            m.net_imports_gwh
        );
        if let (Some(f), Some(r)) = (c.power_regions(), c.region_power()) {
            let mut row = |kind: &str, name: &str, gwh: f64| {
                let _ = writeln!(shown, "{},{},{kind},{name},{gwh:.1}", s.year, s.season);
            };
            for (name, x) in r.tables.states.iter().zip(f.states.iter().flatten()) {
                row("state", name, x.surplus());
                row("hydro", name, x.hydro);
            }
            for (b, x) in r
                .tables
                .borders
                .iter()
                .zip(f.borders.last().into_iter().flatten().flatten())
            {
                row("border", &b.name, *x);
            }
        }
        for (p, r) in s.plants.iter().zip(h.plants()) {
            let _ = writeln!(
                plants,
                "{},{},{},{},{:.4}",
                r.plant.id,
                r.plant.unit,
                s.year,
                s.season,
                p.energy_mwh * r.plant.national_share / 1000.0
            );
        }
    }
    if let Some(path) = args.get(7) {
        std::fs::write(path, shown).expect("the regions are written");
    }
    std::fs::write(mix_out, mix).expect("the mix is written");
    std::fs::write(plants_out, plants).expect("the plants are written");
}
