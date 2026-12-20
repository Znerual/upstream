//! Flood damage of the record years from the flood maps and from the power law, replayed on the
//! annual maxima of the record run (`Game::simulated_annual_maxima`, the run the flood statistics
//! are fitted on): per year and unit of the player, the year's highest daily outflow becomes a
//! flood site of the passive player (no levees, protection to `flood_protection_years`) and is
//! valued with both damage models (`mandatory::flood_damage`) at the real GDP of the year. A year
//! counts one flood per unit; the game counts the peak of every season, so a year with floods in
//! two seasons is valued higher there. The validation of `docs/modules/flood-maps.md`.
//!
//! Usage: flood_record_damage <package dir> [record years, default 80] [regions dir]
//!
//! Prints one line per year (damage of the maps and of the power law, million EUR at 2020 prices;
//! people flooded; units flooded) and the means.
use std::path::Path;

use upstream_game::mandatory;
use upstream_godot::actions::Campaign;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = Path::new(args.get(1).expect("package dir"));
    let years: usize = args.get(2).map_or(80, |v| v.parse().expect("record years"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let regions = args
        .get(3)
        .map_or_else(|| root.join("regions"), std::path::PathBuf::from);
    let (c, g) = Campaign::load(dir, &regions, "austria", 1).expect("loads");
    if c.flood_maps().is_none() {
        eprintln!("the package has no flood maps: both columns are the power law");
    }
    let cfg = c.config().clone();
    let maxima = g.simulated_annual_maxima(years);
    let first = g.package().dates.first().expect("dates").year;
    let n = maxima.iter().map(Vec::len).min().unwrap_or(0);
    println!("year,maps_meur,law_meur,maps_people,law_people,maps_units,law_units,largest_units");
    let (mut sum_maps, mut sum_law) = (0.0, 0.0);
    for i in 0..n {
        let year = first + i as i32;
        let rows = c.demand_rows_of_year(f64::from(year) + 0.5);
        let k = c.scale(&rows);
        let peaks: Vec<f64> = maxima.iter().map(|m| m[i]).collect();
        let gdp = cfg
            .gdp
            .as_ref()
            .map_or(cfg.country.country.gdp_meur_year, |s| s.year_value(year));
        let sites = c.flood_sites(&rows, &peaks, k, year);
        let law_sites = c.power_law_sites(&sites, &rows);
        let value = |sites: &[upstream_game::summary::FloodSite]| {
            let d: Vec<_> = sites
                .iter()
                .map(|s| mandatory::flood_damage(&cfg, s, gdp))
                .filter(|d| d.damage_meur > 0.0)
                .collect();
            let total: f64 = d.iter().map(|x| x.damage_meur).sum();
            let people: f64 = d.iter().map(|x| x.people).sum();
            (total, people, d)
        };
        let (maps, maps_people, maps_list) = value(&sites);
        let (law, law_people, law_list) = value(&law_sites);
        let mut top: Vec<_> = maps_list.iter().map(|d| (d.unit, d.damage_meur)).collect();
        top.sort_by(|a, b| b.1.total_cmp(&a.1));
        let largest: Vec<String> = top
            .iter()
            .take(3)
            .map(|(u, d)| format!("{u}:{d:.0}"))
            .collect();
        println!(
            "{year},{maps:.1},{law:.1},{maps_people:.0},{law_people:.0},{},{},{}",
            maps_list.len(),
            law_list.len(),
            largest.join(" ")
        );
        sum_maps += maps;
        sum_law += law;
    }
    let years = n.max(1) as f64;
    println!(
        "mean {first}-{}: maps {:.1} MEUR a year, power law {:.1} MEUR a year",
        first + n as i32 - 1,
        sum_maps / years,
        sum_law / years
    );
}
