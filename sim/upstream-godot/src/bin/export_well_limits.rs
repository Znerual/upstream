//! Writes the limit and warning level of the groundwater into a package: `landscape/irrigation/level_limits.csv`.
//!
//! Usage: export_well_limits --out DIR --regions DIR --region NAME
//!
//! The limit level of an authority is the lower end of the range in which the level moved before the rule came
//! into force, here the lowest monthly mean of the model from 1970 to 1997; the warning level is the lowest tenth of
//! the months. The levels come from a passive campaign with its water use, not from the gauges, because a unit of
//! the map has one mean level and no gauge stands for it. Where the package names the sub-regions of a unit
//! (`landscape/irrigation/level_zones.csv`), each of them gets a row of its own: its limit lies as many standard
//! deviations of the monthly means below their mean as at its observation wells. Units without irrigated land get no row. Runs after
//! `export_landscape` and before `export_flood_cache`, whose key covers every file of the package.
//!
//! The same campaign gives the usual lowest yield of the small supplies (`supply/small_reference.csv`): the median over the
//! years 1971 to 1997 of the lowest daily yield index of a year ([`upstream_godot::small_supply`]).

use std::collections::BTreeMap;
use std::path::Path;

use upstream_game::modes::RunSetup;
use upstream_godot::landscape::{LEVEL_LIMITS, LEVEL_ZONES};
use upstream_godot::package::Table;
use upstream_godot::small_supply::REFERENCE;
use upstream_godot::{actions::Campaign, load_progress::Progress};

const USAGE: &str = "usage: export_well_limits --out DIR --regions DIR --region NAME";
/// Years of the reference levels: the rule of the district Neusiedl am See began at the end of the 1990s.
const FIRST: i32 = 1970;
const LAST: i32 = 1997;
/// Share of the months below the warning level.
const WARNING_SHARE: f64 = 0.1;

/// Rows of the sub-regions: unit, name, share and the depths of limit and warning level in standard
/// deviations (`None` for the land of the unit outside them).
type ZoneRow = (usize, String, String, Option<(f64, f64)>);

fn read_zones(path: &Path) -> Result<Vec<ZoneRow>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let t = Table::parse(&text, LEVEL_ZONES)?;
    let (zone, share, limit) = (t.column("zone")?, t.column("share")?, t.column("limit_sd")?);
    (0..t.len())
        .map(|k| {
            let depth = if t.cell(k, limit).is_empty() {
                None
            } else {
                Some((t.number(k, "limit_sd")?, t.number(k, "warning_sd")?))
            };
            Ok((
                t.number(k, "unit")? as usize,
                t.cell(k, zone).to_string(),
                t.cell(k, share).to_string(),
                depth,
            ))
        })
        .collect()
}

fn run(out: &Path, regions: &Path, region: &str) -> Result<usize, String> {
    let file = out.join("landscape/irrigation").join(LEVEL_LIMITS);
    let small_file = out.join("supply").join(REFERENCE);
    if small_file.exists() {
        std::fs::remove_file(&small_file).map_err(|e| format!("{}: {e}", small_file.display()))?;
    }
    // The reference campaign runs without limits.
    if file.exists() {
        std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    upstream_godot::compute::force_cpu();
    // The flood record belongs to the campaign from the first year. A run from FIRST that does not find it loads that
    // campaign while its own package is open, which holds the weather twice (6.2 of 7.2 GB on the 5 km map of Austria).
    // Made here first, it lies in the user cache when the reference campaign asks for it.
    drop(Campaign::load(out, regions, region, 1)?);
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
    let mut lowest: BTreeMap<i32, Vec<f64>> = BTreeMap::new();
    while c
        .last()
        .is_none_or(|l| l.year < LAST || l.season != upstream_godot::calendar::Season::Autumn)
    {
        c.advance(&mut g)?;
        let year = c.last().map_or(FIRST, |l| l.year);
        if let (Some(small), true) = (
            g.basin().water.as_ref().and_then(|w| w.small.as_ref()),
            year > FIRST,
        ) {
            let lows = small.units.iter().map(|u| u.map(|u| u.low_mm));
            let of_year = lowest
                .entry(year)
                .or_insert_with(|| vec![f64::INFINITY; small.units.len()]);
            for (old, new) in of_year.iter_mut().zip(lows) {
                *old = old.min(new.unwrap_or(f64::INFINITY));
            }
        }
    }
    if let Some(units) = lowest.values().next().map(Vec::len) {
        let mut text = String::from("unit,reference_mm\n");
        for u in 0..units {
            let mut v: Vec<f64> = lowest.values().map(|y| y[u]).collect();
            v.sort_by(f64::total_cmp);
            let median = v[v.len() / 2];
            if median.is_finite() {
                text.push_str(&format!("{u},{median:.6}\n"));
            }
        }
        std::fs::write(&small_file, text).map_err(|e| format!("{}: {e}", small_file.display()))?;
    }
    let log = g.landscape.as_ref().map_or(&[][..], |l| l.month_heads());
    let mut months: Vec<Vec<f64>> = (0..irrigated.len())
        .map(|u| log.iter().map(|m| m[u]).collect())
        .collect();
    let zones = read_zones(&out.join("landscape/irrigation").join(LEVEL_ZONES))?;
    let mut text = String::from("unit,limit_m,warning_m,zone,share\n");
    let mut rows = 0;
    for (u, m) in months.iter_mut().enumerate() {
        if irrigated[u] <= 0.0 || m.is_empty() {
            continue;
        }
        m.sort_by(f64::total_cmp);
        let warning = m[(WARNING_SHARE * (m.len() - 1) as f64).round() as usize];
        // Always the levels of the whole unit: the law of the player and games without sub-regions use them.
        text.push_str(&format!("{u},{:.4},{warning:.4},,\n", m[0]));
        rows += 1;
        let mean = m.iter().sum::<f64>() / m.len() as f64;
        let sd = (m.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / m.len() as f64).sqrt();
        for (_, name, share, depth) in zones.iter().filter(|z| z.0 == u) {
            let (limit, warning) =
                depth.map_or((m[0], warning), |(l, w)| (mean - l * sd, mean - w * sd));
            text.push_str(&format!("{u},{limit:.4},{warning:.4},{name},{share}\n"));
        }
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
