//! Water per real value added of manufacturing in 14 countries (docs/modules/economy.md, section 6a).
//!
//!     cargo run --release -p upstream-game --example economy2_water -- data/processed/austria/economy/inputs

use std::path::Path;

use upstream_game::economy2::water::{error_after, middle, parse, trends};

/// Countries that were market economies before 1990, and the others.
const WEST: [&str; 7] = ["BE", "DE", "DK", "ES", "FI", "NL", "SE"];
const EAST: [&str; 6] = ["BG", "HR", "PL", "RS", "SI", "CZ"];

fn main() -> Result<(), String> {
    let dir = std::env::args()
        .nth(1)
        .ok_or("usage: economy2_water INPUTS")?;
    let text = std::fs::read_to_string(Path::new(&dir).join("industry_water.csv"))
        .map_err(|e| e.to_string())?;
    let all = parse(&text)?;
    let both: Vec<&str> = WEST.iter().chain(&EAST).copied().collect();
    println!(
        "branch, group: trend 2000-2024 % a year, spread, countries | to 2012 | from 2012 | error after 2012 with no trend, -1 %, trend to 2012, half of it (n)"
    );
    for (branch, d) in &all {
        for (name, list) in [("west", &WEST[..]), ("east", &EAST[..]), ("all", &both[..])] {
            let t = trends(d, list, (2000, 2024), 8);
            if t.len() < 3 {
                continue;
            }
            let (m, s) = middle(&t);
            let early = middle(&trends(d, list, (2000, 2012), 6)).0;
            let late = middle(&trends(d, list, (2012, 2024), 5)).0;
            let e = |p: f64| error_after(d, list, 2012, p).0;
            println!(
                "{branch}, {name}: {m:.1}, {s:.1}, {} | {early:.1} | {late:.1} | {:.2} {:.2} {:.2} {:.2} ({})",
                t.len(),
                e(0.0),
                e(-1.0),
                e(early),
                e(early / 2.0),
                error_after(d, list, 2012, 0.0).1
            );
        }
    }
    Ok(())
}
