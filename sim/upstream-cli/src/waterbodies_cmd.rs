//! Command-line support for water bodies and boundary inflows.
//!
//! - `upstream-cli waterbodies <grid_prefix> --units DIR --candidates CSV --defaults FILE[,FILE]
//!   --out CSV [--radius CELLS]`: snaps the candidates of `pipeline/waterbodies_candidates.py`
//!   to the unit network of `DIR` and writes the region table with derived parameters
//!   (`upstream_sim::waterbodies`).
//! - `upstream-cli basin ... --waterbodies TABLE --boundaries TABLE`: [`Extras`] attaches
//!   the region table (bodies appear from their construction year) and the boundary inflows
//!   to the basin runs. `--waterbody-series FILE` writes the daily level, storage and outflow
//!   of every placed body.
//! - `upstream-cli network ... --boundary SPEC --boundary-out DIR`: cuts the catchment at the
//!   given border points ([`cut_at_boundaries`]) and writes the geometry of the boundary
//!   inflows. SPEC is `name:row,col,area_km2` entries separated by `;`; the area guides the
//!   snapping of the point to the river like the outlet.

use std::{collections::BTreeMap, fs};

use upstream_sim::boundary::{self, BoundaryInflow, BoundaryInflows, BoundaryKind, Source};
use upstream_sim::terrain::{self, Grid};
use upstream_sim::waterbodies::{self, Candidate, Defaults, Record, WaterbodySchedule};
use upstream_sim::{basin::Basin, lakes::Waterbody};

use crate::{Options, RawGrid, day_of_year, year_of};

/// `upstream-cli waterbodies`: candidate table to region table.
pub fn run(prefix: &str, rest: &[String]) -> Result<(), String> {
    let options = Options::parse(rest)?;
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("waterbodies needs --{k}"))
    };
    let (units_dir, candidates, defaults, out) = (
        need("units")?,
        need("candidates")?,
        need("defaults")?,
        need("out")?,
    );
    let radius: usize = options.get("radius", 40)?;
    let raw = RawGrid::read(prefix)?;
    let dem = raw.f32_grid()?;
    let cell_km2 = raw.cell_size().powi(2) / 1e6;
    let filled = terrain::fill_depressions(&dem);
    let dirs = terrain::flow_directions(&filled);
    let acc = terrain::accumulation(&dirs);
    let label: Vec<usize> = fs::read(format!("{units_dir}/labels.bin"))
        .map_err(|e| format!("{units_dir}/labels.bin: {e}"))?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| match u32::from_le_bytes(*b) {
            u32::MAX => usize::MAX,
            l => l as usize,
        })
        .collect();
    if label.len() != acc.data.len() {
        return Err("unit labels do not match the grid".into());
    }
    let layers: Vec<String> = defaults
        .split(',')
        .map(|p| fs::read_to_string(p).map_err(|e| format!("{p}: {e}")))
        .collect::<Result<_, _>>()?;
    let defaults = Defaults::from_layers(&layers.iter().map(String::as_str).collect::<Vec<_>>())?;
    let cands = Candidate::parse_table(
        &fs::read_to_string(&candidates).map_err(|e| format!("{candidates}: {e}"))?,
    )?;

    let mut records = Vec::new();
    let mut outside = 0;
    for c in &cands {
        if c.row >= acc.rows || c.col >= acc.cols {
            outside += 1;
            continue;
        }
        let target = c.catchment_km2 / cell_km2;
        let Some((cell, unit)) =
            waterbodies::snap_to_unit(&acc, &label, c.row, c.col, radius, target)
        else {
            outside += 1;
            continue;
        };
        let (r, k) = acc.row_col(cell);
        let snap_m = (r as f64 - c.row as f64).hypot(k as f64 - c.col as f64) * raw.cell_size();
        let snapped_km2 = acc.data[cell] * cell_km2;
        // A match is accepted when the snapped upstream area is within a factor of the
        // source catchment (the sources use other terrain models); otherwise the body
        // lies on another river and is skipped.
        if c.catchment_km2 > 0.0 {
            let ratio = snapped_km2 / c.catchment_km2;
            let limit = defaults.number("snapping.max_area_ratio")?;
            if ratio > limit || ratio < 1.0 / limit {
                println!(
                    "skipped {} ({}): upstream area {snapped_km2:.1} km2 against {:.1} km2 in the source",
                    c.id, c.name, c.catchment_km2
                );
                outside += 1;
                continue;
            }
        }
        records.push(waterbodies::derive(
            c,
            unit,
            snap_m,
            snapped_km2,
            &defaults,
        )?);
    }
    waterbodies::resolve_conflicts(&mut records);
    let mut text = format!("{}\n", Record::header());
    for r in &records {
        text.push_str(&r.to_csv());
        text.push('\n');
    }
    if let Some(parent) = std::path::Path::new(&out).parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&out, text).map_err(|e| format!("{out}: {e}"))?;
    println!(
        "{} candidates, {} water bodies on the network ({} dropped for sharing a unit, {outside} outside or skipped); table in {out}",
        cands.len(),
        records.len(),
        records.iter().filter(|r| r.dropped).count()
    );
    for r in &records {
        println!(
            "  {} {} ({}): unit {}, area {:.2} km2, volume {:.1} Mm3, snapped {:.0} m, upstream {:.1} km2{}",
            r.id,
            r.name,
            r.kind.name(),
            r.unit,
            r.area_m2 / 1e6,
            r.volume_m3 / 1e6,
            r.snap_m,
            r.snapped_km2,
            if r.dropped { " [dropped]" } else { "" }
        );
    }
    Ok(())
}

/// Border point from `--boundary`.
struct Point {
    name: String,
    row: usize,
    col: usize,
    area_km2: f64,
}

fn parse_points(spec: &str) -> Result<Vec<Point>, String> {
    spec.split(';')
        .filter(|s| !s.trim().is_empty())
        .map(|entry| {
            let (name, rest) = entry.split_once(':').ok_or(format!(
                "--boundary entry {entry:?}: expected name:row,col,area"
            ))?;
            let v: Vec<&str> = rest.split(',').collect();
            if v.len() != 3 {
                return Err(format!(
                    "--boundary entry {entry:?}: expected name:row,col,area"
                ));
            }
            let bad = || format!("--boundary entry {entry:?}: bad number");
            Ok(Point {
                name: name.trim().to_string(),
                row: v[0].trim().parse().map_err(|_| bad())?,
                col: v[1].trim().parse().map_err(|_| bad())?,
                area_km2: v[2].trim().parse().map_err(|_| bad())?,
            })
        })
        .collect()
}

/// A border point on the river: the snapped cell upstream of which everything lies outside
/// the model, and the first cell inside it where the water enters.
pub struct BorderCut {
    name: String,
    snapped: usize,
    entry: usize,
    target_km2: f64,
}

/// Removes everything that drains through the border points from `mask`. `spec` is the
/// `--boundary` value. Fails if a point's downstream cell is outside the remaining mask.
pub fn cut_at_boundaries(
    dirs: &Grid<u8>,
    acc: &Grid<f64>,
    mask: &mut [bool],
    spec: &str,
    snap_cells: usize,
    cell_km2: f64,
) -> Result<Vec<BorderCut>, String> {
    let mut cuts = Vec::new();
    for p in parse_points(spec)? {
        if p.row >= dirs.rows || p.col >= dirs.cols {
            return Err(format!("boundary {} lies outside the grid", p.name));
        }
        let snapped = terrain::snap_outlet(acc, p.row, p.col, snap_cells, p.area_km2 / cell_km2);
        let entry = terrain::downstream(dirs, snapped)
            .filter(|&e| mask[e])
            .ok_or(format!(
                "boundary {}: the water does not flow into the catchment",
                p.name
            ))?;
        for (m, up) in mask.iter_mut().zip(terrain::catchment_mask(dirs, snapped)) {
            if up {
                *m = false;
            }
        }
        cuts.push(BorderCut {
            name: p.name,
            snapped,
            entry,
            target_km2: p.area_km2,
        });
    }
    Ok(cuts)
}

/// Writes `geometry.csv` (`name,reach,row,col,snapped_km2,target_km2,snap_m`) to `dir`:
/// the unit that receives each border inflow and the snapped border cell.
pub fn write_geometry(
    dir: &str,
    cuts: &[BorderCut],
    label: &[usize],
    acc: &Grid<f64>,
    cell_km2: f64,
    cell_size_m: f64,
    requested: &str,
) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let points = parse_points(requested)?;
    let mut text = String::from("name,reach,row,col,snapped_km2,target_km2,snap_m\n");
    for (c, p) in cuts.iter().zip(&points) {
        let unit = label[c.entry];
        if unit == usize::MAX {
            return Err(format!("boundary {} enters outside every unit", c.name));
        }
        let (r, k) = acc.row_col(c.snapped);
        text.push_str(&format!(
            "{},{unit},{r},{k},{:.2},{:.2},{:.0}\n",
            c.name,
            acc.data[c.snapped] * cell_km2,
            c.target_km2,
            (r as f64 - p.row as f64).hypot(k as f64 - p.col as f64) * cell_size_m
        ));
    }
    fs::write(format!("{dir}/geometry.csv"), text).map_err(|e| e.to_string())?;
    println!("boundary geometry in {dir}/geometry.csv");
    Ok(())
}

/// Water bodies and boundary inflows attached to a basin run.
#[derive(Clone, Default)]
pub struct Extras {
    schedule: Option<WaterbodySchedule>,
    boundaries: Option<BoundaryInflows>,
    years: Vec<i32>,
    day_of_year: Vec<u32>,
    wetlands: Option<crate::wetland_cmd::Settings>,
    sediment: Option<crate::sediment_cmd::Settings>,
}

/// Reads a `date,value` CSV (value is the second column) aligned to `dates`; missing days
/// are NaN.
fn aligned_series(path: &str, dates: &[String]) -> Result<Vec<f64>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut by_date: BTreeMap<&str, f64> = BTreeMap::new();
    for line in text.lines().skip(1) {
        let mut f = line.split(',');
        if let (Some(d), Some(v)) = (f.next(), f.next())
            && let Ok(v) = v.trim().parse::<f64>()
        {
            by_date.insert(d.trim(), v);
        }
    }
    Ok(dates
        .iter()
        .map(|d| by_date.get(d.as_str()).copied().unwrap_or(f64::NAN))
        .collect())
}

impl Extras {
    /// Loads `--waterbodies TABLE` and `--boundaries TABLE` (both optional) for a run over
    /// `dates`.
    pub fn load(options: &Options, dates: &[String]) -> Result<Self, String> {
        let years = dates.iter().map(|d| year_of(d)).collect();
        let doy = dates
            .iter()
            .map(|d| day_of_year(d))
            .collect::<Result<Vec<_>, _>>()?;
        let mut extras = Extras {
            years,
            day_of_year: doy.clone(),
            ..Default::default()
        };
        extras.wetlands = crate::wetland_cmd::Settings::load(options)?;
        extras.sediment = crate::sediment_cmd::Settings::load(options)?;
        if let Some(path) = options.0.get("waterbodies") {
            let records = Record::parse_table(
                &fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?,
            )?;
            let schedule = WaterbodySchedule::new(records);
            println!(
                "water bodies: {} from {path}, placed from their construction year",
                schedule.records.len()
            );
            extras.schedule = Some(schedule);
        }
        if let Some(path) = options.0.get("boundaries") {
            let base = std::path::Path::new(path)
                .parent()
                .map(std::path::Path::to_path_buf)
                .unwrap_or_default();
            let rows = boundary::parse_table(
                &fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?,
            )?;
            let mut inflows = Vec::new();
            for row in rows {
                let mut b = if row.series == "live" {
                    BoundaryInflow::new(&row.name, row.kind, row.reach, Source::Live)
                } else if let Ok(q) = row.series.parse::<f64>() {
                    BoundaryInflow::new(&row.name, row.kind, row.reach, Source::Constant(q))
                } else {
                    let file = base.join(&row.series);
                    let series = aligned_series(&file.to_string_lossy(), dates)?;
                    BoundaryInflow::from_series(&row.name, row.kind, row.reach, &series, &doy)
                };
                if let Some(n) = &row.neighbour {
                    b = b.from_neighbour(n);
                }
                let kind = match row.kind {
                    BoundaryKind::Observed => "observed",
                    BoundaryKind::Neighbour => "neighbour model",
                    BoundaryKind::Scenario => "scenario",
                };
                println!(
                    "boundary inflow {} ({kind}) into unit {}: {} gap days filled",
                    b.name, b.reach, b.filled_days
                );
                inflows.push(b);
            }
            let mut set = BoundaryInflows::new(inflows);
            // `--border-flow-factor id=f,id=f` stands in for the game's border_flow_factor.
            if let Some(spec) = options.0.get("border-flow-factor") {
                let factors = spec
                    .split(',')
                    .map(|e| {
                        let (id, f) = e.split_once('=').ok_or("expected id=factor")?;
                        Ok((id.to_string(), f.parse::<f64>().map_err(|_| "bad factor")?))
                    })
                    .collect::<Result<Vec<_>, &str>>()?;
                set.apply_border_flow_factors(&factors);
            }
            extras.boundaries = Some(set);
        }
        Ok(extras)
    }

    /// Attaches the boundary inflows to a freshly built basin and returns the driver that
    /// places water bodies day by day.
    pub fn attach(&self, mut basin: Basin) -> (Basin, Driver) {
        if let Some(w) = &self.wetlands {
            basin = w.attach(basin);
        }
        if let Some(b) = &self.boundaries {
            basin = basin.with_boundary(b.clone());
        }
        if let Some(s) = &self.sediment {
            basin = s
                .attach(basin)
                .expect("sediment table does not fit the basin");
        }
        (
            basin,
            Driver {
                schedule: self.schedule.clone(),
                years: self.years.clone(),
                day_of_year: self.day_of_year.clone(),
                first_year: self.years.first().copied().unwrap_or(0),
            },
        )
    }
}

/// Per-run state: places water bodies in their construction year and keeps the basin's
/// calendar on the real day of year (so rule curves follow the dates, leap years included).
pub struct Driver {
    schedule: Option<WaterbodySchedule>,
    years: Vec<i32>,
    day_of_year: Vec<u32>,
    first_year: i32,
}

impl Driver {
    /// Call before stepping day `d`; returns the water that placements added, m3.
    pub fn before_day(&mut self, basin: &mut Basin, d: usize) -> f64 {
        let (Some(schedule), Some(&year)) = (&mut self.schedule, self.years.get(d)) else {
            return 0.0;
        };
        basin.day_of_year = self.day_of_year[d].min(365);
        schedule.place_due(basin, year, self.first_year)
    }
}

/// Writes the daily level above the lowest point (m), storage (m3) and outflow (m3/s) of
/// every placed water body: `date,<id>_level_m,<id>_storage_m3,<id>_outflow_m3s,...`.
pub fn write_series(
    mut basin: Basin,
    mut driver: Driver,
    dates: &[String],
    forcing: &[Vec<upstream_sim::land::Forcing>],
    weather: &[Vec<upstream_sim::climate::DailyWeather>],
    snow: bool,
    path: &str,
) -> Result<(), String> {
    let Some(schedule) = driver.schedule.clone() else {
        return Err("--waterbody-series needs --waterbodies".into());
    };
    let ids: Vec<(String, usize)> = schedule
        .records
        .iter()
        .map(|r| (r.id.clone(), r.unit))
        .collect();
    let mut out = String::from("date");
    for (id, _) in &ids {
        out.push_str(&format!(",{id}_level_m,{id}_storage_m3,{id}_outflow_m3s"));
    }
    out.push('\n');
    for (d, date) in dates.iter().enumerate() {
        driver.before_day(&mut basin, d);
        let day = if snow {
            basin.step_weather(&forcing[d], weather.get(d).map(Vec::as_slice))
        } else {
            basin.step(&forcing[d])
        };
        out.push_str(date);
        for (_, unit) in &ids {
            match basin.river.waterbodies[*unit].as_ref() {
                Some(Waterbody::Lake(l)) => out.push_str(&format!(
                    ",{:.3},{:.0},{:.3}",
                    l.level_m(),
                    l.storage_m3,
                    day.outflow[*unit]
                )),
                Some(Waterbody::Reservoir(r)) => out.push_str(&format!(
                    ",{:.3},{:.0},{:.3}",
                    r.params.bathymetry.level_at_volume(r.storage_m3),
                    r.storage_m3,
                    day.outflow[*unit]
                )),
                None => out.push_str(",,,"),
            }
        }
        out.push('\n');
    }
    fs::write(path, out).map_err(|e| format!("{path}: {e}"))?;
    println!("water body series in {path}");
    Ok(())
}
