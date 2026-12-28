//! Monthly peaks of the record run per unit, for the test of the flood damage against recorded
//! losses (`docs/modules/flood-maps.md`): the hydrology alone over the record (no works, no water
//! use; the run the flood statistics are fitted on, `Game::simulated_record`), per calendar month
//! the highest daily outflow and the highest hourly peak of the sub-daily step of every unit.
//!
//! Usage: flood_month_peaks <package dir> <out dir> [regions dir]
//!
//! Writes `months.csv` (row, year, month), `daily.f32` and `hourly.f32` (little endian, one row of
//! all units per month, m3/s; without the hourly step the daily value) and `units.csv` (own unit,
//! upstream area, people of 2011, GEV of the annual daily maxima as the game fits it).
use std::fmt::Write as _;
use std::path::Path;

use upstream_godot::actions::Campaign;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let dir = Path::new(args.get(1).ok_or("package dir")?);
    let out = Path::new(args.get(2).ok_or("out dir")?);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let regions = args
        .get(3)
        .map_or_else(|| root.join("regions"), std::path::PathBuf::from);
    let (c, g) = Campaign::load(dir, &regions, "austria", 1)?;
    let units = g.package().units();
    let up = g.package().upstream_km2();
    let rows = c.demand_rows_of_year(2011.5);
    let own = c.power_law_sites(&c.flood_sites(&rows, &vec![0.0; units], 1.0, 2011), &rows);
    let mut table = String::from("unit,own,upstream_km2,people,gev_loc,gev_scale,gev_shape\n");
    for u in 0..units {
        let s = c.flood_statistics(u).unwrap_or_default();
        let is_own = own.iter().any(|x| x.unit == u);
        writeln!(
            table,
            "{u},{},{},{},{},{},{}",
            i32::from(is_own),
            up[u],
            rows[u].population,
            s.loc,
            s.scale,
            s.shape
        )
        .map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let write = |name: &str, bytes: &[u8]| {
        std::fs::write(out.join(name), bytes).map_err(|e| format!("{name}: {e}"))
    };
    write("units.csv", table.as_bytes())?;

    let mut basin = g.basin().clone();
    basin.water = None;
    basin.quality = None;
    let (mut daily, mut hourly) = (Vec::<f32>::new(), Vec::<f32>::new());
    let mut months = String::from("row,year,month\n");
    let mut now = (0, 0);
    let (mut d_max, mut h_max) = (vec![0.0f64; units], vec![0.0f64; units]);
    let mut n = 0;
    let dates = g.package().dates.clone();
    for (day, date) in dates.iter().enumerate() {
        let key = (date.year, date.month as u32);
        if key != now {
            if day > 0 {
                daily.extend(d_max.iter().map(|x| *x as f32));
                hourly.extend(h_max.iter().map(|x| *x as f32));
                d_max.fill(0.0);
                h_max.fill(0.0);
            }
            now = key;
            writeln!(months, "{n},{},{}", key.0, key.1).map_err(|e| e.to_string())?;
            n += 1;
        }
        basin.day_of_year = upstream_godot::landscape::calendar_day(*date);
        let d = basin.step(&g.package().forcing(day));
        for u in 0..units {
            let q = d.outflow[u];
            let h = d
                .subdaily
                .get(u)
                .and_then(Option::as_ref)
                .map_or(q, |h| h.peak_m3s.max(q));
            d_max[u] = d_max[u].max(q);
            h_max[u] = h_max[u].max(h);
        }
    }
    daily.extend(d_max.iter().map(|x| *x as f32));
    hourly.extend(h_max.iter().map(|x| *x as f32));
    let bytes = |v: &[f32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    write("daily.f32", &bytes(&daily))?;
    write("hourly.f32", &bytes(&hourly))?;
    write("months.csv", months.as_bytes())?;
    println!("{n} months, {units} units");
    Ok(())
}
