//! Writes the limit and warning level of the groundwater into a package: `landscape/irrigation/level_limits.csv`.
//!
//! Usage: export_well_limits --out DIR --regions DIR --region NAME
//!
//! The limit level of an authority is the lower end of the range in which the level moved before the rule came
//! into force, here the lowest monthly mean of the model from 1970 to 1997; the warning level is the lowest tenth of
//! the months. The levels come from a passive campaign with its water use, not from the gauges, because a unit of
//! the map has one mean level and no gauge stands for it. Units without irrigated land get no row. Runs after
//! `export_landscape` and before `export_flood_cache`, whose key covers every file of the package.

use std::path::Path;

use upstream_game::modes::RunSetup;
use upstream_godot::landscape::LEVEL_LIMITS;
use upstream_godot::{actions::Campaign, load_progress::Progress};

const USAGE: &str = "usage: export_well_limits --out DIR --regions DIR --region NAME";
/// Years of the reference levels: the rule of the district Neusiedl am See began at the end of the 1990s.
const FIRST: i32 = 1970;
const LAST: i32 = 1997;
/// Share of the months below the warning level.
const WARNING_SHARE: f64 = 0.1;

fn run(out: &Path, regions: &Path, region: &str) -> Result<usize, String> {
    let file = out.join("landscape/irrigation").join(LEVEL_LIMITS);
    // The reference campaign runs without limits.
    if file.exists() {
        std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    upstream_godot::compute::force_cpu();
    let setup = RunSetup {
        start_year: Some(FIRST),
        end_year: LAST + 3,
        seed: 1,
        ..RunSetup::default()
    };
    let (mut c, mut g) = Campaign::load_run(out, regions, region, 1, &setup, &Progress::none())?;
    let scape = g.landscape.as_mut().ok_or("the package has no landscape")?;
    scape.log_heads();
    let irrigated = scape.irrigated_ha_by_unit();
    while c
        .last()
        .is_none_or(|l| l.year < LAST || l.season != upstream_godot::calendar::Season::Autumn)
    {
        c.advance(&mut g)?;
    }
    let log = g.landscape.as_ref().map_or(&[][..], |l| l.month_heads());
    let mut months: Vec<Vec<f64>> = (0..irrigated.len())
        .map(|u| log.iter().map(|m| m[u]).collect())
        .collect();
    let mut text = String::from("unit,limit_m,warning_m\n");
    let mut rows = 0;
    for (u, m) in months.iter_mut().enumerate() {
        if irrigated[u] <= 0.0 || m.is_empty() {
            continue;
        }
        m.sort_by(f64::total_cmp);
        let warning = m[(WARNING_SHARE * (m.len() - 1) as f64).round() as usize];
        text.push_str(&format!("{u},{:.4},{warning:.4}\n", m[0]));
        rows += 1;
    }
    std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(rows)
}

fn main() {
    let (mut out, mut regions, mut region) = (None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match (flag.as_str(), args.next()) {
            ("--out", Some(v)) => out = Some(v),
            ("--regions", Some(v)) => regions = Some(v),
            ("--region", Some(v)) => region = Some(v),
            _ => {
                eprintln!("{USAGE}");
                std::process::exit(2);
            }
        }
    }
    let (Some(out), Some(regions), Some(region)) = (out, regions, region) else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    match run(Path::new(&out), Path::new(&regions), &region) {
        Ok(rows) => println!("level limits of {rows} units shipped in {out}"),
        Err(e) => {
            eprintln!("export_well_limits: {e}");
            std::process::exit(1);
        }
    }
}
