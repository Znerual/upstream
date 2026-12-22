//! Plays a package without player action and prints the electricity mix of every year, with the
//! hourly balance when the regions directory enables it.
//!
//! Usage: `UPSTREAM_DEV_KEEP_OFFICE=1 power_seasons PACKAGE REGIONS REGION FROM TO`
//! Prints one CSV line per season (GWh, Mt, EUR/MWh) of the years FROM to TO.

use std::path::Path;

use upstream_game::modes::RunSetup;
use upstream_godot::{actions::Campaign, load_progress::Progress};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, package, regions, region, from, to] = args.as_slice() else {
        panic!("usage: power_seasons PACKAGE REGIONS REGION FROM TO");
    };
    let year = |s: &String| s.parse::<i32>().expect("a year");
    let setup = RunSetup {
        start_year: Some(year(from)),
        end_year: year(to) + 1,
        ..RunSetup::default()
    };
    let (mut c, mut g) = Campaign::load_run(
        Path::new(package),
        Path::new(regions),
        region,
        1,
        &setup,
        &Progress::none(),
    )
    .expect("the package loads");
    println!(
        "year,season,demand,hydro,wind_solar,biomass,thermal,net_imports,power_mt,power_base_mt,price_index,\
         wind,pv,other,pumped,curtailed,unserved,unserved_hours,peak_import_mw,price,seconds"
    );
    loop {
        let t = std::time::Instant::now();
        let o = c.advance(&mut g).expect("the season plays");
        if o.year > year(to) {
            break;
        }
        let Some(m) = c.energy_history().last() else {
            continue;
        };
        let h = m.hourly.clone().unwrap_or_default();
        println!(
            "{},{},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.4},{:.4},{:.4},{:.1},{:.1},{:.1},{:.1},{:.2},{:.3},{},{:.0},{:.2},{:.2}",
            m.year,
            m.season_in_year,
            m.demand_gwh,
            m.hydro_gwh,
            m.wind_solar_gwh,
            m.biomass_gwh,
            m.thermal_gwh,
            m.net_imports_gwh,
            m.power_mt,
            m.power_base_mt,
            m.price_index,
            h.wind_gwh,
            h.pv_gwh,
            h.other_gwh,
            m.pumped_gwh,
            h.curtailed_gwh,
            h.unserved_gwh,
            h.unserved_hours,
            h.peak_import_mw,
            h.price_eur_mwh,
            t.elapsed().as_secs_f64()
        );
    }
}
