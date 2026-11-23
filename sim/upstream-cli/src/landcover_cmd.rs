//! Land cover in the command line: share composition, the `basin` options, and experiments.
//!
//! `upstream-cli landcover compose <units_dir> <landcover_dir> --first-year Y0 --last-year Y1
//!  [--out FILE]`: class shares per unit and year from the rasters listed in
//! `<landcover_dir>/landcover.json` (written by `pipeline/build_region.py`, step `landcover`),
//! the code maps and the class table; writes `shares.csv` (see `upstream_sim::landcover::history`).
//!
//! Options of `upstream-cli basin` handled here (the hooks in `main.rs` call into this file):
//! - `--landcover-shares FILE`: shares CSV from `compose`; switches the land-cover tiles on.
//! - `--landcover-table FILE`: class parameters (default `regions/common/landcover.toml`).
//! - `--co2 FILE`: CSV `year,ppm` (default `regions/common/co2_observed.csv`).
//! - `--landcover-fixed YEAR`: hold the shares of one year instead of following the history.
//! - `--landcover-out DIR`: folder for the parameters, simulated series and experiment table.
//! - `--lc-experiments Y0-Y1` with `--lc-experiment-table FILE` (default
//!   `regions/common/landcover_experiments.toml`): land-use experiments over the window.
//! - `--moisture-links FILE --moisture-cells FILE`: moisture-recycling links and the unit to
//!   cell overlap (from `pipeline/landcover_moisture.py`) for the downwind precipitation.
//!
//! The two land-cover levels (`landcover_kc_scale`, `landcover_interception_scale`) join the
//! calibration vector after the karst block.

use std::collections::BTreeMap;
use std::fs;

use upstream_sim::basin::Basin;
use upstream_sim::landcover::history::{self, Layer, Level, ShareHistory};
use upstream_sim::landcover::{ClassTable, CodeMap, LANDCOVER_BOUNDS, LandCover, LandCoverParams};
use upstream_sim::moisture::{self, MoistureLinks, ResponseBand, UnitCells};

use crate::{BasinData, Options, forcing_cmd, land, read_f32, year_of};

const DEFAULT_TABLE: &str = "regions/common/landcover.toml";
const DEFAULT_CO2: &str = "regions/common/co2_observed.csv";
const DEFAULT_EXPERIMENTS: &str = "regions/common/landcover_experiments.toml";

/// Land-cover inputs of a basin run.
pub struct Prepared {
    table: ClassTable,
    history: ShareHistory,
    /// Columns of the share history that are land classes, in table order.
    land_cols: Vec<usize>,
    co2: Vec<(i32, f64)>,
    wind_2m_ms: f64,
    /// Land shares `[unit][land class]` that the calibrated land parameters refer to.
    reference: Vec<Vec<f64>>,
    fixed_year: Option<i32>,
    moisture: Option<(MoistureLinks, UnitCells)>,
    experiments: Option<((i32, i32), String)>,
}

fn read_labels(units_dir: &str) -> Result<Vec<usize>, String> {
    Ok(fs::read(format!("{units_dir}/labels.bin"))
        .map_err(|e| format!("{units_dir}/labels.bin: {e}"))?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| match u32::from_le_bytes(*b) {
            u32::MAX => usize::MAX,
            l => l as usize,
        })
        .collect())
}

fn read_codes(path: &str) -> Result<Vec<u16>, String> {
    Ok(fs::read(path)
        .map_err(|e| format!("{path}: {e}"))?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect())
}

/// One entry of the manifest: a raster and its code map.
struct Source {
    year: i32,
    raster: String,
    map: String,
}

fn sources(manifest: &serde_json::Value, key: &str) -> Result<Vec<Source>, String> {
    manifest[key]
        .as_array()
        .map_or(Ok(Vec::new()), |list| list.iter().map(source_of).collect())
}

fn source_of(v: &serde_json::Value) -> Result<Source, String> {
    let text = |k: &str| {
        v[k].as_str()
            .map(str::to_string)
            .ok_or(format!("landcover manifest: entry needs {k}"))
    };
    Ok(Source {
        year: v["year"]
            .as_i64()
            .ok_or("landcover manifest: entry needs year")? as i32,
        raster: text("raster")?,
        map: text("map")?,
    })
}

/// `upstream-cli landcover compose ...`.
pub fn run(args: &[String]) -> Result<(), String> {
    let [verb, units_dir, dir, rest @ ..] = args else {
        return Err("usage: landcover compose <units_dir> <landcover_dir> --first-year Y --last-year Y [--out FILE]".into());
    };
    if verb != "compose" {
        return Err(format!("unknown landcover command {verb:?}"));
    }
    let options = Options::parse(rest)?;
    let manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(format!("{dir}/landcover.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("{dir}/landcover.json: {e}"))?;
    let table = ClassTable::parse(
        &fs::read_to_string(manifest["table"].as_str().unwrap_or(DEFAULT_TABLE))
            .map_err(|e| e.to_string())?,
    )?;
    let labels = read_labels(units_dir)?;
    let units = labels
        .iter()
        .filter(|&&l| l != usize::MAX)
        .max()
        .map_or(0, |m| m + 1);

    let layer = |s: &Source, level: Level| -> Result<(Layer, Vec<Vec<f64>>), String> {
        let raster = read_codes(&format!("{dir}/{}.bin", s.raster))?;
        if raster.len() != labels.len() {
            return Err(format!("{}: does not match the unit label grid", s.raster));
        }
        let map =
            CodeMap::parse(&fs::read_to_string(&s.map).map_err(|e| format!("{}: {e}", s.map))?)?;
        let codes = history::zonal_code_shares(&labels, &raster, u16::MAX, units);
        let (shares, resolved) = history::map_shares(&codes, &map, &table, level)?;
        Ok((
            Layer {
                year: s.year,
                shares: shares.clone(),
                resolved,
            },
            shares,
        ))
    };
    let present_source = source_of(&manifest["present"])?;
    let (present, _) = layer(&present_source, Level::Group)?;
    let mut changes = Vec::new();
    for s in sources(&manifest, "changes")? {
        changes.push(layer(&s, Level::Group)?.0);
    }
    let mut hist = Vec::new();
    for s in sources(&manifest, "history")? {
        hist.push(layer(&s, Level::Group)?.0);
    }
    let refine = match manifest.get("refine").filter(|v| !v.is_null()) {
        Some(v) => Some(layer(&source_of(v)?, Level::Class)?.1),
        None => None,
    };
    let first: i32 = options.get("first-year", 1950)?;
    let last: i32 = options.get("last-year", 2023)?;
    let composed = history::compose(
        &table,
        &present,
        &changes,
        &hist,
        refine.as_deref(),
        first,
        last,
    );
    let out = options
        .0
        .get("out")
        .cloned()
        .unwrap_or_else(|| format!("{dir}/shares.csv"));
    fs::write(&out, composed.to_csv()).map_err(|e| e.to_string())?;
    // Basin-wide summary at a few years.
    let area: Vec<f64> = {
        let rows = crate::read_csv(&format!("{units_dir}/units.csv"))?;
        rows.iter()
            .map(|r| crate::field(r, "area_km2"))
            .collect::<Result<_, _>>()?
    };
    let total: f64 = area.iter().sum();
    println!("{units} units; shares of the basin in % (area-weighted), written to {out}");
    print!("year");
    for c in &composed.classes {
        print!(" {c:>16}");
    }
    println!();
    for y in [first, 1960, 1970, 1980, 1990, 2000, 2010, 2018, last] {
        if y < first || y > last {
            continue;
        }
        print!("{y}");
        for c in 0..composed.classes.len() {
            let v: f64 = composed
                .at(y)
                .iter()
                .zip(&area)
                .map(|(row, a)| row[c] * a)
                .sum::<f64>()
                / total;
            print!(" {:>16.1}", v * 100.0);
        }
        println!();
    }
    Ok(())
}

/// Reads the land-cover options of a basin run; `None` when `--landcover-shares` is absent.
pub fn prepare(
    options: &Options,
    data: &BasinData,
    forcing_dir: &str,
    cal_years: (i32, i32),
) -> Result<Option<Prepared>, String> {
    let Some(shares_path) = options.0.get("landcover-shares") else {
        return Ok(None);
    };
    let table = ClassTable::parse(
        &fs::read_to_string(
            options
                .0
                .get("landcover-table")
                .map_or(DEFAULT_TABLE, String::as_str),
        )
        .map_err(|e| e.to_string())?,
    )?;
    let history =
        ShareHistory::from_csv(&fs::read_to_string(shares_path).map_err(|e| e.to_string())?)?;
    if history.shares[0].len() != data.reaches.len() {
        return Err("land-cover shares do not match the number of units".into());
    }
    let land_cols: Vec<usize> = table
        .land_names()
        .iter()
        .map(|n| {
            history
                .classes
                .iter()
                .position(|c| c == n)
                .ok_or(format!("shares file has no class {n:?}"))
        })
        .collect::<Result<_, _>>()?;
    let co2_path = options.0.get("co2").map_or(DEFAULT_CO2, String::as_str);
    let co2 = fs::read_to_string(co2_path)
        .map(|text| {
            text.lines()
                .filter(|l| !l.starts_with('#') && !l.starts_with("year"))
                .filter_map(|l| {
                    let (y, p) = l.split_once(',')?;
                    Some((y.trim().parse().ok()?, p.trim().parse().ok()?))
                })
                .collect::<Vec<(i32, f64)>>()
        })
        .unwrap_or_default();
    // Mean wind at 2 m over the forcing package, for the CO2 factor.
    let vars = forcing_cmd::VARIABLES.len();
    let wind_2m_ms = match read_f32(&format!("{forcing_dir}/forcing.bin")) {
        Ok(v) if !v.is_empty() => {
            let (sum, n) = v
                .chunks(vars)
                .map(|c| f64::from(c[5]))
                .filter(|w| w.is_finite())
                .fold((0.0, 0usize), |(s, n), w| (s + w, n + 1));
            sum / n.max(1) as f64
        }
        _ => 2.0,
    };
    let mut prepared = Prepared {
        table,
        history,
        land_cols,
        co2,
        wind_2m_ms,
        reference: Vec::new(),
        fixed_year: options
            .0
            .get("landcover-fixed")
            .map(|v| v.parse().map_err(|_| "bad --landcover-fixed".to_string()))
            .transpose()?,
        moisture: None,
        experiments: options
            .0
            .get("lc-experiments")
            .map(|_| {
                options.years("lc-experiments", (1991, 2020)).map(|y| {
                    (
                        y,
                        options
                            .0
                            .get("lc-experiment-table")
                            .cloned()
                            .unwrap_or(DEFAULT_EXPERIMENTS.into()),
                    )
                })
            })
            .transpose()?,
    };
    // Reference mix: mean over the calibration years.
    let years: Vec<i32> = (cal_years.0..=cal_years.1).collect();
    let n_units = data.reaches.len();
    let mut reference = vec![vec![0.0; prepared.land_cols.len()]; n_units];
    for &y in &years {
        let rows = prepared.shares_in(y);
        for (r, row) in reference.iter_mut().zip(&rows) {
            for (a, b) in r.iter_mut().zip(row) {
                *a += b / years.len() as f64;
            }
        }
    }
    prepared.reference = reference;
    if let (Some(links), Some(cells)) = (
        options.0.get("moisture-links"),
        options.0.get("moisture-cells"),
    ) {
        let l = MoistureLinks::parse(&fs::read_to_string(links).map_err(|e| e.to_string())?, 1.0)?;
        let c = UnitCells::parse(
            &fs::read_to_string(cells).map_err(|e| e.to_string())?,
            &l,
            n_units,
        )?;
        prepared.moisture = Some((l, c));
    }
    println!(
        "land cover: {} land classes, shares {}-{}, CO2 series {} points, mean wind {:.2} m/s",
        prepared.land_cols.len(),
        prepared.history.first_year,
        prepared.history.last_year(),
        prepared.co2.len(),
        prepared.wind_2m_ms
    );
    Ok(Some(prepared))
}

impl Prepared {
    /// Land-class shares `[unit][land class]` of a year (the fixed year if one is set).
    fn shares_in(&self, year: i32) -> Vec<Vec<f64>> {
        let y = self.fixed_year.unwrap_or(year);
        self.history
            .at(y)
            .iter()
            .map(|row| self.land_cols.iter().map(|&c| row[c]).collect())
            .collect()
    }

    /// CO2 concentration of a year, ppm (linear interpolation, constant outside the series;
    /// the table's reference value without a series, which switches the effect off).
    fn co2_in(&self, year: i32) -> f64 {
        let Some(&(y0, p0)) = self.co2.first() else {
            return self.table.co2_reference_ppm;
        };
        let &(y1, p1) = self.co2.last().unwrap();
        if year <= y0 {
            return p0;
        }
        if year >= y1 {
            return p1;
        }
        let k = self.co2.iter().position(|&(y, _)| y >= year).unwrap();
        let ((ya, pa), (yb, pb)) = (self.co2[k - 1], self.co2[k]);
        pa + (pb - pa) * f64::from(year - ya) / f64::from(yb - ya)
    }
}

/// Parameter names, bounds and start values to append to the calibration vector.
pub fn parameters(prepared: &Option<Prepared>) -> Vec<(&'static str, f64, f64, f64)> {
    if prepared.is_none() {
        return Vec::new();
    }
    let d = LandCoverParams::default().to_vec();
    LANDCOVER_BOUNDS
        .iter()
        .zip(d)
        .map(|(&(n, lo, hi), v)| (n, lo, hi, v))
        .collect()
}

/// Number of land-cover parameters in the vector (0 without land cover).
pub fn parameter_count(prepared: &Option<Prepared>) -> usize {
    if prepared.is_some() {
        LANDCOVER_BOUNDS.len()
    } else {
        0
    }
}

/// Attaches the land-cover layer to a basin; `x_lc` are the land-cover parameters of the vector.
pub fn attach(
    model: Basin,
    data: &BasinData,
    p: &Prepared,
    x_lc: &[f64],
    land: &land::Params,
) -> Basin {
    let year0 = data
        .dates
        .first()
        .map_or(p.history.first_year, |d| year_of(d));
    let shares = p.shares_in(year0);
    let area: Vec<f64> = data.reaches.iter().map(|r| r.area_km2).collect();
    let elevation: Vec<f64> = data.geometry.iter().map(|g| g.mean_elevation_m).collect();
    let mut layer = LandCover::new(
        &p.table,
        LandCoverParams::from_vec(x_lc),
        &shares,
        &p.reference,
        &area,
        &elevation,
        &crate::initial_state(land),
    );
    layer.wind_2m_ms = p.wind_2m_ms;
    layer.co2_ppm = p.co2_in(year0);
    model.with_landcover(layer)
}

/// Follows the share history and the CO2 series: call before stepping day `k`.
pub fn apply_year(model: &mut Basin, data: &BasinData, k: usize) {
    let Some(p) = &data.landcover else { return };
    let year = year_of(&data.dates[k]);
    if k > 0 && year_of(&data.dates[k - 1]) == year {
        return;
    }
    if let Some(layer) = model.landcover.as_mut() {
        layer.co2_ppm = p.co2_in(year);
    }
    if p.fixed_year.is_some() {
        return;
    }
    let shares = p.shares_in(year);
    for (u, row) in shares.iter().enumerate() {
        let current = model.landcover.as_ref().unwrap().shares(u);
        if row.iter().zip(current).any(|(a, b)| (a - b).abs() > 1e-9) {
            model.change_land_use(u, row);
        }
    }
}

/// Runs a prepared basin day by day with the share and CO2 updates and returns the daily
/// outflow at the outlet, m3/s.
pub fn simulate(mut model: Basin, data: &BasinData, with_snow: bool, days: usize) -> Vec<f64> {
    (0..days)
        .map(|d| {
            apply_year(&mut model, data, d);
            let weather = with_snow.then(|| data.weather[d].as_slice());
            model.step_weather(&data.forcing[d], weather).outflow[data.outlet]
        })
        .collect()
}

// ---------------------------------------------------------------------------------------
// Experiments

/// One land-use experiment from the experiment table.
struct Experiment {
    name: String,
    group: String,
    factor: Option<f64>,
    add: Option<f64>,
    from: Vec<String>,
    /// `None` for all units, else the number of units with the largest share of `group`.
    top: Option<usize>,
}

fn parse_experiments(text: &str) -> Result<Vec<Experiment>, String> {
    let root: toml::Table = toml::from_str(text).map_err(|e| format!("experiments: {e}"))?;
    let rows = root
        .get("experiment")
        .and_then(toml::Value::as_array)
        .ok_or("experiments: no [[experiment]]")?;
    rows.iter()
        .map(|r| {
            let t = r.as_table().ok_or("experiments: bad entry")?;
            let text = |k: &str| {
                t.get(k)
                    .and_then(toml::Value::as_str)
                    .map(str::to_string)
                    .ok_or(format!("experiments: entry needs {k}"))
            };
            let num = |k: &str| {
                t.get(k)
                    .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
            };
            Ok(Experiment {
                name: text("name")?,
                group: text("group")?,
                factor: num("factor"),
                add: num("add"),
                from: t
                    .get("from")
                    .and_then(toml::Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                top: num("top_units").map(|v| v as usize),
            })
        })
        .collect()
}

/// Shares after an experiment: the group's share is multiplied by `factor` or increased by
/// `add` (limited by what the donor groups hold) in the selected units; classes inside a
/// group keep their proportions.
fn apply_experiment(
    e: &Experiment,
    table: &ClassTable,
    shares: &[Vec<f64>],
) -> Result<Vec<Vec<f64>>, String> {
    let classes = table.land_classes();
    let group_of: Vec<&str> = classes.iter().map(|c| c.group.as_str()).collect();
    if !group_of.contains(&e.group.as_str()) {
        return Err(format!("experiment {}: unknown group {}", e.name, e.group));
    }
    let share_of = |row: &[f64], g: &str| -> f64 {
        row.iter()
            .zip(&group_of)
            .filter(|(_, c)| **c == g)
            .map(|(s, _)| s)
            .sum()
    };
    let mut order: Vec<usize> = (0..shares.len()).collect();
    order.sort_by(|&a, &b| {
        share_of(&shares[b], &e.group).total_cmp(&share_of(&shares[a], &e.group))
    });
    let selected: Vec<usize> = order
        .into_iter()
        .take(e.top.unwrap_or(shares.len()))
        .collect();
    let mut out = shares.to_vec();
    for &u in &selected {
        let row = &mut out[u];
        let have = share_of(row, &e.group);
        let donors: f64 = e.from.iter().map(|g| share_of(row, g)).sum();
        let want = match (e.factor, e.add) {
            (Some(f), _) => have * (f - 1.0),
            (None, Some(a)) => a,
            _ => return Err(format!("experiment {}: needs factor or add", e.name)),
        };
        // Growth is limited by the donors; shrinking gives the area to the donors in
        // proportion to their present share (or equally without any).
        let delta = if want >= 0.0 {
            want.min(donors)
        } else {
            want.max(-have)
        };
        for (s, g) in row.iter_mut().zip(&group_of) {
            if *g == e.group {
                *s = if have > 0.0 {
                    *s * (have + delta) / have
                } else {
                    delta / group_of.iter().filter(|x| **x == e.group).count() as f64
                };
            } else if e.from.iter().any(|f| f == g) {
                let n_from = group_of
                    .iter()
                    .filter(|x| e.from.iter().any(|f| f == **x))
                    .count() as f64;
                *s = if donors > 0.0 {
                    *s - delta * *s / donors
                } else {
                    *s - delta / n_from
                };
            }
        }
    }
    Ok(out)
}

/// Daily series of one run.
struct Run {
    q: Vec<f64>,
    precipitation: Vec<f64>,
    et: Vec<f64>,
    runoff: Vec<f64>,
    /// Evapotranspiration per day and unit, mm over the unit's land.
    unit_et: Vec<Vec<f64>>,
}

/// Runs the basin with fixed shares and optional monthly precipitation scale factors
/// `[month][unit]` applied to the forcing.
#[allow(clippy::too_many_arguments)]
fn run_fixed(
    data: &BasinData,
    x: &[f64],
    groundwater: bool,
    karst_share: Option<&[f64]>,
    snow: Option<&upstream_sim::snow::SnowParams>,
    shares: &[Vec<f64>],
    scale: Option<&[Vec<f64>]>,
) -> Run {
    let mut model = crate::build_basin(data, x, groundwater, karst_share, snow);
    let p = data.landcover.as_ref().expect("land cover");
    for (u, row) in shares.iter().enumerate() {
        model.change_land_use(u, row);
    }
    let mut run = Run {
        q: Vec::new(),
        precipitation: Vec::new(),
        et: Vec::new(),
        runoff: Vec::new(),
        unit_et: Vec::new(),
    };
    for (d, date) in data.dates.iter().enumerate() {
        if let Some(layer) = model.landcover.as_mut() {
            layer.co2_ppm = p.co2_in(year_of(date));
        }
        let month: usize = date[5..7].parse().unwrap_or(1);
        let mut forcing = data.forcing[d].clone();
        if let Some(s) = scale {
            for (f, k) in forcing.iter_mut().zip(&s[month - 1]) {
                f.precipitation *= k;
            }
        }
        let weather = snow.is_some().then(|| data.weather[d].as_slice());
        let day = model.step_weather(&forcing, weather);
        run.q.push(day.outflow[data.outlet]);
        run.precipitation.push(day.precipitation);
        run.et.push(day.evapotranspiration);
        run.runoff.push(day.runoff);
        run.unit_et
            .push(model.landcover.as_ref().unwrap().last_et().to_vec());
    }
    run
}

struct Summary {
    precipitation: f64,
    et: f64,
    runoff: f64,
    q_mean: f64,
    mam7: f64,
}

fn summarise(data: &BasinData, run: &Run, window: std::ops::Range<usize>) -> Summary {
    let years = window.len() as f64 / 365.25;
    let sum = |v: &[f64]| v[window.clone()].iter().sum::<f64>() / years;
    Summary {
        precipitation: sum(&run.precipitation),
        et: sum(&run.et),
        runoff: sum(&run.runoff),
        q_mean: run.q[window.clone()].iter().sum::<f64>() / window.len() as f64,
        mam7: crate::mam7(&data.dates, &run.q, &run.q, window).0,
    }
}

/// Land-use experiments with the moisture-recycling effect (see the module header).
pub fn experiments(
    data: &BasinData,
    x: &[f64],
    groundwater: bool,
    karst_share: Option<&[f64]>,
    snow: Option<&upstream_sim::snow::SnowParams>,
    out_dir: &str,
) -> Result<(), String> {
    let p = data
        .landcover
        .as_ref()
        .ok_or("--lc-experiments needs --landcover-shares")?;
    let ((y0, y1), table_path) = p.experiments.clone().ok_or("no experiment window")?;
    let list = parse_experiments(
        &fs::read_to_string(&table_path).map_err(|e| format!("{table_path}: {e}"))?,
    )?;
    let window = crate::period_of(&data.dates, y0, y1);
    let present_year = data
        .dates
        .last()
        .map_or(p.history.last_year(), |d| year_of(d));
    let base_shares = {
        let mut f = p.shares_in(present_year);
        let norm = |r: &mut Vec<f64>| {
            let t: f64 = r.iter().sum();
            r.iter_mut().for_each(|v| *v /= t);
        };
        f.iter_mut().for_each(norm);
        f
    };
    let area: Vec<f64> = data.reaches.iter().map(|r| r.area_km2).collect();
    let total: f64 = area.iter().sum();
    println!(
        "experiments {y0}-{y1}: fixed shares of {present_year}, observed CO2 series, forcing as given"
    );
    let base = run_fixed(data, x, groundwater, karst_share, snow, &base_shares, None);
    let sb = summarise(data, &base, window.clone());
    println!(
        "baseline: P {:.0} mm/yr, ET {:.0}, runoff {:.0}, Q {:.2} m3/s, MAM7 {:.2} m3/s",
        sb.precipitation, sb.et, sb.runoff, sb.q_mean, sb.mam7
    );
    let mut csv = String::from(
        "experiment,dP_mm,dET_mm,dRunoff_mm,dQ_pct,dMAM7_pct,dP_downwind_central_mm,dP_downwind_low_mm,dP_downwind_high_mm,dQ_feedback_pct,dMAM7_feedback_pct,share_of_dET_returning_in_region,share_of_dET_returning_downwind_pct,downwind_volume_m3_per_year\n",
    );
    for e in &list {
        let shares = apply_experiment(e, &p.table, &base_shares)?;
        let changed: f64 = shares
            .iter()
            .zip(&base_shares)
            .zip(&area)
            .map(|((a, b), ar)| a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f64>() * 0.5 * ar)
            .sum::<f64>()
            / total;
        let run = run_fixed(data, x, groundwater, karst_share, snow, &shares, None);
        let s = summarise(data, &run, window.clone());
        println!(
            "{:<12} land changed {:.1} % of the area: dP {:+.1}, dET {:+.1}, dRunoff {:+.1} mm/yr; Q {:+.2} %, MAM7 {:+.2} %",
            e.name,
            changed * 100.0,
            s.precipitation - sb.precipitation,
            s.et - sb.et,
            s.runoff - sb.runoff,
            (s.q_mean / sb.q_mean - 1.0) * 100.0,
            (s.mam7 / sb.mam7 - 1.0) * 100.0
        );
        let (mut dp, mut fb_q, mut fb_m, mut returning, mut downwind_pct, mut down_vol) = (
            BandedTriple::default(),
            f64::NAN,
            f64::NAN,
            f64::NAN,
            f64::NAN,
            f64::NAN,
        );
        if let Some((links, cells)) = &p.moisture {
            // Monthly mean evapotranspiration change per unit over the window.
            let years = window.len() as f64 / 365.25;
            let mut d_et = vec![vec![0.0; data.reaches.len()]; 12];
            let mut base_p = vec![vec![0.0; data.reaches.len()]; 12];
            for d in window.clone() {
                let month: usize = data.dates[d][5..7].parse().unwrap_or(1);
                for u in 0..data.reaches.len() {
                    d_et[month - 1][u] += (run.unit_et[d][u] - base.unit_et[d][u]) / years;
                    base_p[month - 1][u] += data.forcing[d][u].precipitation / years;
                }
            }
            let band = ResponseBand::default();
            let region_cells: Vec<usize> = cells.0.iter().flatten().map(|(c, _)| *c).collect();
            let mut scale = vec![vec![1.0; data.reaches.len()]; 12];
            let mut scale_low = scale.clone();
            let mut scale_high = scale.clone();
            let (mut vol_in, mut vol_out, mut d_evap) = (0.0, 0.0, 0.0);
            let mut cell_volume: BTreeMap<usize, f64> = BTreeMap::new();
            for m in 1..=12 {
                let (units, effect) = moisture::region_effect(
                    links,
                    cells,
                    &area,
                    m,
                    &d_et[m - 1],
                    &BTreeMap::new(),
                    band,
                );
                for u in 0..units.len() {
                    scale[m - 1][u] =
                        moisture::precipitation_scale(units[u].central, base_p[m - 1][u]);
                    scale_low[m - 1][u] =
                        moisture::precipitation_scale(units[u].low, base_p[m - 1][u]);
                    scale_high[m - 1][u] =
                        moisture::precipitation_scale(units[u].high, base_p[m - 1][u]);
                    dp.central += units[u].central * area[u] / total;
                    dp.low += units[u].low * area[u] / total;
                    dp.high += units[u].high * area[u] / total;
                }
                d_evap += effect.delta_evap_m3;
                for (&c, d) in &effect.delta_mm {
                    let v = d.central / 1000.0 * links.area_m2(c);
                    *cell_volume.entry(c).or_insert(0.0) += v;
                    if region_cells.contains(&c) {
                        vol_in += v;
                    } else {
                        vol_out += v;
                    }
                }
            }
            returning = if d_evap.abs() > 0.0 {
                vol_in / (band.central * d_evap)
            } else {
                f64::NAN
            };
            downwind_pct = if d_evap.abs() > 0.0 {
                vol_out / (band.central * d_evap) * 100.0
            } else {
                f64::NAN
            };
            down_vol = vol_out;
            // One more run with the central precipitation change applied to the forcing.
            let fb = run_fixed(
                data,
                x,
                groundwater,
                karst_share,
                snow,
                &shares,
                Some(&scale),
            );
            let sf = summarise(data, &fb, window.clone());
            fb_q = (sf.q_mean / sb.q_mean - 1.0) * 100.0;
            fb_m = (sf.mam7 / sb.mam7 - 1.0) * 100.0;
            let lo = run_fixed(
                data,
                x,
                groundwater,
                karst_share,
                snow,
                &shares,
                Some(&scale_low),
            );
            let hi = run_fixed(
                data,
                x,
                groundwater,
                karst_share,
                snow,
                &shares,
                Some(&scale_high),
            );
            let (sl, sh) = (
                summarise(data, &lo, window.clone()),
                summarise(data, &hi, window.clone()),
            );
            println!(
                "{:<12} moisture recycling: regional dP {:+.2} mm/yr (band {:+.2} to {:+.2}); {:.1} % of dET returns in the region's cell, {:.1} % downwind; with feedback Q {:+.2} % (band {:+.2} to {:+.2} %), MAM7 {:+.2} %",
                "",
                dp.central,
                dp.low,
                dp.high,
                returning * 100.0,
                downwind_pct,
                fb_q,
                (sl.q_mean / sb.q_mean - 1.0) * 100.0,
                (sh.q_mean / sb.q_mean - 1.0) * 100.0,
                fb_m
            );
            let mut top: Vec<(usize, f64)> = cell_volume
                .iter()
                .filter(|(c, _)| !region_cells.contains(c))
                .map(|(&c, &v)| (c, v))
                .collect();
            top.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
            for (c, v) in top.iter().take(3) {
                let cell = links.cells[*c];
                println!(
                    "{:<12} downwind cell ({:.1}, {:.1}): {:+.2} mm/yr (central), {:+.0} m3/yr",
                    "",
                    cell.lat,
                    cell.lon,
                    v / links.area_m2(*c) * 1000.0,
                    v
                );
            }
        }
        csv.push_str(&format!(
            "{},{:.3},{:.3},{:.3},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.3},{:.1}\n",
            e.name,
            s.precipitation - sb.precipitation,
            s.et - sb.et,
            s.runoff - sb.runoff,
            (s.q_mean / sb.q_mean - 1.0) * 100.0,
            (s.mam7 / sb.mam7 - 1.0) * 100.0,
            dp.central,
            dp.low,
            dp.high,
            fb_q,
            fb_m,
            returning,
            downwind_pct,
            down_vol
        ));
    }
    let path = format!("{out_dir}/experiments.csv");
    fs::write(&path, csv).map_err(|e| e.to_string())?;
    println!("written to {path}");
    Ok(())
}

#[derive(Default)]
struct BandedTriple {
    low: f64,
    central: f64,
    high: f64,
}
