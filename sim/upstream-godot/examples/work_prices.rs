//! What the works of the player cost over the years, and the pages that explain it (`docs/modules/economy.md`, section 5c): one unit
//! of each kind of work that a campaign without decisions can order, with the economic model of the region tables.
//!
//! ```sh
//! cargo run --release -p upstream-godot --example work_prices -- PACKAGE REGIONS SEED YEAR,YEAR,...
//! ```

use std::path::Path;

use upstream_game::economy2::work_costs::work_price;
use upstream_game::modes::RunSetup;
use upstream_godot::actions::Campaign;
use upstream_godot::explain::{Ctx, causes::cause};
use upstream_godot::load_progress::Progress;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, package, regions, seed, years] = args.as_slice() else {
        panic!("usage: work_prices PACKAGE REGIONS SEED YEAR,YEAR,...");
    };
    let years: Vec<i32> = years
        .split(',')
        .map(|y| y.parse().expect("a year"))
        .collect();
    let last = *years.iter().max().expect("a year");
    let setup = RunSetup {
        end_year: last + 1,
        ..RunSetup::default()
    };
    let seed = seed.parse().expect("a seed");
    let paths = (Path::new(package), Path::new(regions));
    let (mut c, mut g) =
        Campaign::load_run(paths.0, paths.1, "austria", seed, &setup, &Progress::none())
            .expect("the package loads");
    println!("year,work,building,operation,maintenance");
    loop {
        let o = c.advance(&mut g).expect("the season plays");
        let (year, season) = (o.year, o.season.code());
        if season != "SON" || !years.contains(&year) {
            continue;
        }
        for d in &c.config().projects {
            let p = work_price(c.config(), c.state(), &d.id);
            println!(
                "{},{},{:.3},{:.3},{:.3}",
                year, d.id, p.building, p.operation, p.maintenance
            );
        }
        if year == last {
            break;
        }
    }
    let ctx = Ctx::new(&c, &g).expect("a season was played");
    let plant = |id: &str| c.config().projects.iter().position(|p| p.id == id);
    let mut ids = vec!["prices".to_string()];
    ids.extend(
        ["treatment_plant", "flood_protection"]
            .into_iter()
            .filter_map(plant)
            .map(|k| format!("price:{k}")),
    );
    for p in ids.iter().filter_map(|id| cause(&ctx, id)) {
        println!("[{}] {} | {}", p.id, p.title, p.text);
        for f in &p.figures {
            println!("    {}: {}", f.label, f.value);
        }
        for l in &p.links {
            let share = l
                .share
                .map_or(String::new(), |s| format!(" ({:.0} %)", 100.0 * s));
            println!("    -> {} {}{share} [{}{}]", l.text, l.value, l.id, l.open);
        }
    }
}
