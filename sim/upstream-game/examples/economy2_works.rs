//! Renewal works on the links of a package (`docs/research/transport.md`, section 26): contracts and money by body and state, the part of the
//! lines that lies in a site, the slower traffic, and the run time.
//!
//! ```text
//! cargo run --release -p upstream-game --example economy2_works -- PACKAGE_TRANSPORT WORKS_TOML [SEEDS]
//! ```

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use upstream_game::economy2::transport::effect::SEASON_DAYS;
use upstream_game::economy2::transport::graph::Mode;
use upstream_game::economy2::transport::{Transport, rules, works};

const YEARS: i32 = 10;

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

#[derive(Default)]
struct Body {
    km: f64,
    contracts: f64,
    meur: f64,
    running: f64,
    /// Km of sites that slow the traffic, mean over the days.
    site_km: f64,
    values: Vec<f64>,
    by_state: BTreeMap<u32, f64>,
    km_state: BTreeMap<u32, f64>,
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, table, rest @ ..] = &args[..] else {
        return Err("PACKAGE_TRANSPORT WORKS_TOML [SEEDS]".into());
    };
    let seeds: u64 = rest
        .first()
        .map_or(Ok(200), |s| s.parse())
        .map_err(|_| "SEEDS")?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let rules = rules::parse(&read(&root.join("common/transport.toml"))?)?;
    let main = rules.protection.main_years.value;
    let g = Transport::load(Path::new(dir), rules)?.graph;
    let r = works::parse(&read(Path::new(table))?)?.ok_or("the switch is off")?;
    let names = ["main road", "other road", "railway"];
    let body = |link: usize| match g.links[link].mode {
        Mode::Rail => 2,
        _ => usize::from(g.links[link].protection_years < main),
    };
    let mut all: [Body; 3] = Default::default();
    for (l, link) in g.links.iter().enumerate() {
        if r.body(&g, l, main).is_none() {
            continue;
        }
        let b = &mut all[body(l)];
        b.km += link.km;
        let ends = [link.a, link.b].map(|n| g.nodes[n].state);
        let home: Vec<u32> = ends.into_iter().filter(|s| *s > 0).collect();
        for s in &home {
            *b.km_state.entry(*s).or_default() += link.km / home.len() as f64;
        }
    }
    let years = seeds as f64 * f64::from(YEARS);
    let (mut seasons, mut time) = (0.0, 0.0);
    for seed in 0..seeds {
        let mut list = None;
        for k in 0..4 * YEARS {
            let season = k as usize % 4;
            let begun = Instant::now();
            r.step(&g, main, &mut list, seed, k, season);
            time += begun.elapsed().as_secs_f64();
            seasons += 1.0;
            let start = f64::from(k * SEASON_DAYS);
            for w in list.iter().flatten() {
                let b = &mut all[body(usize::from(w.link))];
                let (days, _) = r.slows(&g, main, w, start, season);
                b.site_km += days / f64::from(SEASON_DAYS) * w.km / 4.0;
                b.running += 0.25;
                if w.from >= start {
                    b.contracts += 1.0;
                    b.meur += w.meur;
                    b.values.push(w.meur);
                    *b.by_state.entry(w.state).or_default() += 1.0;
                }
            }
        }
    }
    for (name, b) in names.iter().zip(&mut all) {
        if b.values.is_empty() {
            println!("{name}: no works");
            continue;
        }
        b.values.sort_by(f64::total_cmp);
        let at = |q: f64| b.values[(q * (b.values.len() - 1) as f64) as usize];
        println!(
            "{name}: {:.0} km, {:.1} contracts and {:.0} million EUR a year, {:.0} running, median {:.2}, 90 % {:.2}, {:.2} % of the km in a slow site",
            b.km,
            b.contracts / years,
            b.meur / years,
            b.running / years,
            at(0.5),
            at(0.9),
            100.0 * b.site_km / years / b.km
        );
        let (n, km): (f64, f64) = (b.by_state.values().sum(), b.km_state.values().sum());
        for (s, x) in &b.by_state {
            print!(
                "  {s}: {:.3} ({:.3})",
                x / n,
                b.km_state.get(s).unwrap_or(&0.0) / km
            );
        }
        println!("  share of the contracts by state (of the km)");
    }
    println!("{:.1} microseconds a season", 1e6 * time / seasons);
    Ok(())
}
