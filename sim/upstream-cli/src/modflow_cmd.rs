//! `modflow` subcommand: MODFLOW 6 valley aquifer next to the game's fast aquifer.
//!
//! `upstream-cli modflow <catchment_dir> <mode> [options]` with a catchment folder written by
//! `pipeline/build_region.py` (`grid/`, `units-N/`, `discharge.csv`, `modflow/wells/`). Modes:
//!
//! - `domain`: builds the valley grid and lists which monitoring wells it contains;
//! - `calibrate`: DDS over the valley model's free parameters against the wells (anomaly
//!   correlation and amplitude of the monthly heads) over `--cal`, writes
//!   `<out>/params-modflow.txt`;
//! - `validate`: runs the basin model for the whole record, the valley model in blocks of
//!   `--block` months (12: a game year, 3: a season) from the previous block's heads, and a
//!   second, coupled pass in which every block's MODFLOW result corrects the fast aquifer
//!   `--latency` months after the block (0: at once; 3: one season later, as when the player's
//!   next season starts before MODFLOW has finished); books the head correction as an
//!   assimilation increment and checks the basin's water balance with it; scores the heads
//!   against the wells and the gauge discharge and its low flows (KGE, KGE of log flows, Q95,
//!   MAM7) in the calibration and validation periods, and reports run times per block and year.
//!
//! Options: `--units N` (default 200), `--params FILE` (basin parameters, default
//! `<units>/params-basin-karst.txt`), `--karst-table`, `--aquifer-table`, `--valley-class NAME`
//! (lithology class whose table row describes the valley fill), `--settings A.toml,B.toml`
//! (common defaults then catchment overrides), `--mf-params FILE`, `--cal Y0-Y1`, `--val Y0-Y1`,
//! `--calibrate N`, `--seed N`, `--spinup-years N` (default 3), `--well-radius-m M` (default
//! 300), `--out DIR`, `--work DIR`, `--no-coupled 1`, `--block 12|3` (default 12), `--latency M`
//! (default 0).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use upstream_sim::modflow::couple::{
    Assimilator, Correction, Coupler, PeriodForcing, RunResult, aggregate_periods,
};
use upstream_sim::modflow::input::DAY_S;
use upstream_sim::modflow::{grid, run as mf_run, settings::Settings};
use upstream_sim::{basin, calibrate, forcing, groundwater, karst, land, metrics};

use crate::{
    AQUIFER_BOUNDS, BasinData, Options, RawGrid, build_basin, load_basin, read_named_values,
};

/// Daily output of a basin run, `[day][unit]`.
struct Series {
    recharge_mm: Vec<Vec<f64>>,
    river_q_m3s: Vec<Vec<f64>>,
    pumping_m3s: Vec<Vec<f64>>,
    drain_m3: Vec<Vec<f64>>,
    fast_head_m: Vec<Vec<f64>>,
    outlet_m3s: Vec<f64>,
}

impl Series {
    fn new() -> Self {
        Self {
            recharge_mm: Vec::new(),
            river_q_m3s: Vec::new(),
            pumping_m3s: Vec::new(),
            drain_m3: Vec::new(),
            fast_head_m: Vec::new(),
            outlet_m3s: Vec::new(),
        }
    }

    fn push(&mut self, d: &basin::BasinDay, head: &[f64], outlet: usize) {
        self.recharge_mm.push(d.aquifer_recharge_mm.clone());
        self.river_q_m3s.push(d.outflow.clone());
        self.pumping_m3s.push(d.aquifer_pumping_m3s.clone());
        self.drain_m3.push(d.aquifer_drain_m3.clone());
        self.fast_head_m.push(head.to_vec());
        self.outlet_m3s.push(d.outflow[outlet]);
    }
}

/// Everything the modes share.
struct Inputs {
    data: BasinData,
    x: Vec<f64>,
    karst_share: Option<Vec<f64>>,
    settings: Settings,
    valley: grid::Valley,
    wells: Vec<Well>,
    /// (year, month, days) of every stress period, in time order.
    months: Vec<(i32, u32, usize)>,
    /// First day of every month in `months` (index into the daily series).
    month_start: Vec<usize>,
    out: PathBuf,
    work: PathBuf,
    mf6: PathBuf,
}

struct Well {
    hzb: String,
    name: String,
    /// Cell of the valley grid, if an active cell lies within the well radius.
    cell: Option<usize>,
    distance_m: f64,
    unit: Option<usize>,
    /// Observed monthly head by month index (year x 12 + month - 1), m.
    obs: BTreeMap<i32, f64>,
}

fn month_index(year: i32, month: u32) -> i32 {
    year * 12 + month as i32 - 1
}

fn parse_date(date: &str) -> (i32, u32) {
    let year = date[0..4].parse().unwrap_or(0);
    let month = date[5..7].parse().unwrap_or(1);
    (year, month)
}

fn read_table(path: &str) -> Result<Vec<BTreeMap<String, String>>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = groundwater::split_csv_line(lines.next().ok_or(format!("{path} is empty"))?);
    Ok(lines
        .map(|l| {
            header
                .iter()
                .cloned()
                .zip(groundwater::split_csv_line(l))
                .collect()
        })
        .collect())
}

/// Karst share and aquifer pattern from the lithology raster, as the `basin` command does.
fn lithology_inputs(
    data: &mut BasinData,
    prefix: &str,
    karst_table: &str,
    aquifer_table: &str,
) -> Result<Vec<f64>, String> {
    let raw = RawGrid::read(prefix)?;
    if raw.bytes.len() != data.labels.len() {
        return Err("lithology raster does not match the unit label grid".into());
    }
    let classes = raw.header["classes"]
        .as_object()
        .ok_or("lithology header has no classes")?;
    let n = data.reaches.len();
    let karst_t = karst::KarstShareTable::parse(
        &fs::read_to_string(karst_table).map_err(|e| format!("{karst_table}: {e}"))?,
    )?;
    let mut value = vec![0.0; 255];
    for (k, name) in classes {
        let i: usize = k.parse().map_err(|_| "bad class index")?;
        value[i] = karst_t.share(name.as_str().unwrap_or(""));
    }
    let share = forcing::unit_class_mean(&data.labels, &raw.bytes, &value, n);
    let table = groundwater::AquiferClassTable::parse(
        &fs::read_to_string(aquifer_table).map_err(|e| format!("{aquifer_table}: {e}"))?,
    )?;
    let default = table
        .get("default")
        .ok_or("aquifer table needs a default row")?;
    let (mut log_k, mut sy) = (vec![default.0; 255], vec![default.1; 255]);
    for (k, name) in classes {
        let i: usize = k.parse().map_err(|_| "bad class index")?;
        let (lk, y) = table.get(name.as_str().unwrap_or("")).unwrap_or(default);
        log_k[i] = lk;
        sy[i] = y;
    }
    let ranges = crate::class_specific_yield_ranges(&table, classes)?
        .map(|r| crate::unit_specific_yield_ranges(&data.labels, &raw.bytes, &r, n));
    data.aquifer_pattern = Some(basin::AquiferPattern {
        log10_conductivity_ms: forcing::unit_class_mean(&data.labels, &raw.bytes, &log_k, n),
        porosity: forcing::unit_class_mean(&data.labels, &raw.bytes, &sy, n),
        specific_yield_range: ranges,
    });
    Ok(share)
}

/// Parameter vector of the basin model (land, velocity, aquifer, karst) from a parameter file.
fn basin_vector(path: &str) -> Result<Vec<f64>, String> {
    let given = read_named_values(path)?;
    let mut names: Vec<(&str, f64, f64)> = land::PARAM_BOUNDS.to_vec();
    names.push(("velocity_ms", 0.1, 3.0));
    names.extend(AQUIFER_BOUNDS);
    names.extend(karst::KARST_BOUNDS);
    let mut defaults = land::Params::default().to_vec();
    defaults.push(1.0);
    defaults.extend([-5.0, 0.05, 30.0, 60.0]);
    defaults.extend(karst::KarstParams::default().to_vec());
    Ok(names
        .iter()
        .zip(&defaults)
        .map(|(&(name, _, _), &d)| given.get(name).copied().unwrap_or(d))
        .collect())
}

fn opt<'a>(o: &'a Options, name: &str) -> Result<&'a str, String> {
    o.0.get(name)
        .map(String::as_str)
        .ok_or(format!("missing --{name}"))
}

fn prepare(dir: &str, options: &Options) -> Result<Inputs, String> {
    let units: usize = options.get("units", 200)?;
    let units_dir = format!("{dir}/units-{units}");
    let started = std::time::Instant::now();
    let mut data = load_basin(
        &units_dir,
        &format!("{units_dir}/forcing"),
        &format!("{dir}/discharge.csv"),
        0.0,
        Some(&format!("{dir}/grid/dem_lat.bin")),
        false,
    )?;
    let params = options
        .0
        .get("params")
        .cloned()
        .unwrap_or(format!("{units_dir}/params-basin-karst.txt"));
    let mut x = basin_vector(&params)?;
    crate::attach_soil_layers(&mut data, &mut x, &params)?;
    let karst_share = lithology_inputs(
        &mut data,
        &format!("{dir}/grid/lithology"),
        opt(options, "karst-table")?,
        opt(options, "aquifer-table")?,
    )?;

    // Settings: common defaults, catchment overrides, then calibrated values.
    let texts: Vec<String> = opt(options, "settings")?
        .split(',')
        .map(|p| fs::read_to_string(p).map_err(|e| format!("{p}: {e}")))
        .collect::<Result<_, _>>()?;
    let docs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let mut settings = Settings::from_tables(&docs)?;
    let out = PathBuf::from(
        options
            .0
            .get("out")
            .cloned()
            .unwrap_or(format!("{dir}/modflow")),
    );
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mf_params = options.0.get("mf-params").cloned().unwrap_or_else(|| {
        out.join("params-modflow.txt")
            .to_string_lossy()
            .into_owned()
    });
    if let Ok(values) = read_named_values(&mf_params) {
        apply_parameters(&mut settings, &values);
        println!("valley parameters from {mf_params}");
    }

    // Valley grid from the terrain.
    let dem = RawGrid::read(&format!("{dir}/grid/dem"))?;
    let terrain = dem.f32_grid()?;
    let table = groundwater::AquiferClassTable::parse(
        &fs::read_to_string(opt(options, "aquifer-table")?).map_err(|e| e.to_string())?,
    )?;
    let class = opt(options, "valley-class")?;
    let (log_k, sy) = table
        .get(class)
        .ok_or("aquifer table has neither the valley class nor a default row")?;
    let valley = grid::build(
        &terrain,
        &data.labels,
        dem.cell_size(),
        &settings,
        10f64.powf(log_k),
        sy,
    )?;
    println!(
        "valley grid {} x {} cells of {:.0} m, {} active ({:.1} km2), terrain and inputs in {:.1} s",
        valley.nrow,
        valley.ncol,
        valley.cell_m,
        valley.n_active(),
        valley.n_active() as f64 * valley.cell_area_m2() / 1e6,
        started.elapsed().as_secs_f64()
    );

    // Wells.
    let radius_m: f64 = options.get("well-radius-m", 300.0)?;
    let mut wells = Vec::new();
    let wells_csv = format!("{dir}/modflow/wells/wells.csv");
    if fs::metadata(&wells_csv).is_ok() {
        for row in read_table(&wells_csv)? {
            let (r, c): (usize, usize) = (
                row["row"].parse().map_err(|_| "bad well row")?,
                row["col"].parse().map_err(|_| "bad well col")?,
            );
            let nearest = valley.cell_of_terrain(r, c).and_then(|cell| {
                valley.nearest_active(cell, (radius_m / valley.cell_m).ceil() as usize + 1)
            });
            let (cell, distance_m) = match nearest {
                Some((i, d)) if d <= radius_m => (Some(i), d),
                Some((_, d)) => (None, d),
                None => (None, f64::INFINITY),
            };
            let unit = match data.labels.get(r * valley.fine_cols + c) {
                Some(&u) if u != usize::MAX => Some(u),
                _ => cell.map(|i| valley.unit[i]).filter(|&u| u != usize::MAX),
            };
            let mut obs = BTreeMap::new();
            for v in read_table(&format!("{dir}/modflow/wells/{}", row["csv"]))? {
                let (y, m) = parse_date(&v["date"]);
                obs.insert(
                    month_index(y, m),
                    v["head_m"].parse::<f64>().map_err(|_| "bad head")?,
                );
            }
            wells.push(Well {
                hzb: row["hzb"].clone(),
                name: row["name"].clone(),
                cell,
                distance_m,
                unit,
                obs,
            });
        }
    }

    // Calendar months of the forcing.
    let mut months: Vec<(i32, u32, usize)> = Vec::new();
    let mut month_start = Vec::new();
    for (d, date) in data.dates.iter().enumerate() {
        let (y, m) = parse_date(date);
        match months.last_mut() {
            Some(last) if (last.0, last.1) == (y, m) => last.2 += 1,
            _ => {
                months.push((y, m, 1));
                month_start.push(d);
            }
        }
    }
    let mf6 = mf_run::find_mf6().ok_or("MODFLOW 6 not found: see docs/modules/modflow.md")?;
    let work = PathBuf::from(
        options
            .0
            .get("work")
            .cloned()
            .unwrap_or(format!("{dir}/modflow/work")),
    );
    Ok(Inputs {
        data,
        x,
        karst_share: Some(karst_share),
        settings,
        valley,
        wells,
        months,
        month_start,
        out,
        work,
        mf6,
    })
}

/// Calibration parameters of the valley model: (name, lower, upper, start).
const PARAMETERS: [(&str, f64, f64, f64); 5] = [
    ("log10_conductivity_scale", -1.5, 1.5, 0.0),
    ("log10_specific_yield_scale", -0.6, 0.3, 0.0),
    ("recharge_factor", 0.5, 4.0, 1.0),
    ("log10_edge_drain_scale", -2.0, 2.0, 0.0),
    ("log10_bed_conductivity_scale", -2.0, 2.0, 0.0),
];

fn apply_parameters(s: &mut Settings, v: &BTreeMap<String, f64>) {
    let get = |k: &str| v.get(k).copied();
    if let Some(x) = get("log10_conductivity_scale") {
        s.conductivity_scale = 10f64.powf(x);
    }
    if let Some(x) = get("log10_specific_yield_scale") {
        s.specific_yield_scale = 10f64.powf(x);
    }
    if let Some(x) = get("recharge_factor") {
        s.recharge_factor = x;
    }
    if let Some(x) = get("log10_edge_drain_scale") {
        s.edge_drain_scale = 10f64.powf(x);
    }
    if let Some(x) = get("log10_bed_conductivity_scale") {
        s.bed_conductivity_ms = 1.0e-5 * 10f64.powf(x);
    }
}

/// Daily basin run without feedback from the valley model.
fn basin_series(inp: &Inputs, days: std::ops::Range<usize>) -> Series {
    let mut model = build_basin(&inp.data, &inp.x, true, inp.karst_share.as_deref(), None);
    let mut s = Series::new();
    for d in days {
        crate::glacier_cmd::set_date(&mut model, &inp.data.dates[d]);
        let day = model.step(&inp.data.forcing[d]);
        let head = model
            .aquifer
            .as_ref()
            .map_or(Vec::new(), |a| a.head.clone());
        s.push(&day, &head, inp.data.outlet);
    }
    s
}

fn mean_over(series: &[Vec<f64>], range: std::ops::Range<usize>) -> Vec<f64> {
    let units = series[0].len();
    (0..units)
        .map(|u| range.clone().map(|d| series[d][u]).sum::<f64>() / range.len() as f64)
        .collect()
}

fn forcing_for(s: &Series, months: &[(i32, u32, usize)], first_day: usize) -> Vec<PeriodForcing> {
    let lens: Vec<usize> = months.iter().map(|m| m.2).collect();
    let end = first_day + lens.iter().sum::<usize>();
    aggregate_periods(
        &lens,
        &s.recharge_mm[first_day..end],
        &s.river_q_m3s[first_day..end],
        &s.pumping_m3s[first_day..end],
    )
}

fn new_coupler(inp: &Inputs, settings: &Settings, series: &Series, tag: &str) -> Coupler {
    let reference = mean_over(&series.river_q_m3s, 0..series.river_q_m3s.len());
    Coupler::new(
        inp.valley.clone(),
        settings.clone(),
        inp.mf6.clone(),
        inp.work.join(tag),
        inp.data.reaches.len(),
        reference,
    )
}

/// Steady-state start from the mean forcing of `spinup_days` days starting at `first_day`.
fn spin_up(
    c: &mut Coupler,
    s: &Series,
    first_day: usize,
    spinup_days: usize,
) -> Result<(), String> {
    let range = first_day..first_day + spinup_days;
    let mean = PeriodForcing {
        days: 1.0,
        recharge_mm_d: mean_over(&s.recharge_mm, range.clone()),
        river_q_m3s: mean_over(&s.river_q_m3s, range.clone()),
        pumping_m3s: mean_over(&s.pumping_m3s, range),
    };
    c.spin_up(&mean).map(|_| ())
}

/// Monthly well heads of a result: value per (well, period).
fn well_heads(inp: &Inputs, r: &RunResult) -> Vec<Vec<f64>> {
    inp.wells
        .iter()
        .map(|w| {
            (0..r.heads.len())
                .map(|k| w.cell.map_or(f64::NAN, |c| r.head(k, c)))
                .collect()
        })
        .collect()
}

/// Run of the valley model over `months[first..first+count]` in one MODFLOW simulation.
fn run_valley_block(
    inp: &Inputs,
    settings: &Settings,
    s: &Series,
    first_month: usize,
    count: usize,
    spinup_months: usize,
    tag: &str,
) -> Result<(Vec<Vec<f64>>, f64), String> {
    let mut c = new_coupler(inp, settings, s, tag);
    let spin_from = inp.month_start[first_month];
    let spin_days = inp.month_start[first_month + spinup_months.min(count)] - spin_from;
    spin_up(&mut c, s, spin_from, spin_days)?;
    let f = forcing_for(
        s,
        &inp.months[first_month..first_month + count],
        inp.month_start[first_month],
    );
    let r = c.run(&f)?;
    Ok((well_heads(inp, &r), r.timings.write_and_run))
}

/// Skill of simulated monthly heads against one well over a range of month indices:
/// (correlation of the anomalies from the mean seasonal cycle, ratio of anomaly standard
/// deviations, ratio of seasonal-cycle ranges, bias in m, number of months).
#[derive(Clone, Copy, Debug)]
struct Skill {
    r: f64,
    amplitude: f64,
    seasonal: f64,
    bias_m: f64,
    n: usize,
}

fn skill(sim: &[(i32, f64)], obs: &BTreeMap<i32, f64>, from: i32, to: i32) -> Option<Skill> {
    let pairs: Vec<(i32, f64, f64)> = sim
        .iter()
        .filter(|(m, s)| *m >= from && *m <= to && s.is_finite())
        .filter_map(|&(m, s)| obs.get(&m).map(|&o| (m, s, o)))
        .collect();
    if pairs.len() < 36 {
        return None;
    }
    let cycle = |pick: &dyn Fn(&(i32, f64, f64)) -> f64| -> [f64; 12] {
        let mut sum = [0.0; 12];
        let mut n = [0usize; 12];
        for p in &pairs {
            let k = (p.0.rem_euclid(12)) as usize;
            sum[k] += pick(p);
            n[k] += 1;
        }
        std::array::from_fn(|k| sum[k] / n[k].max(1) as f64)
    };
    let (cs, co) = (cycle(&|p| p.1), cycle(&|p| p.2));
    let anomalies = |c: &[f64; 12], pick: &dyn Fn(&(i32, f64, f64)) -> f64| -> Vec<f64> {
        pairs
            .iter()
            .map(|p| pick(p) - c[(p.0.rem_euclid(12)) as usize])
            .collect()
    };
    let (a_s, a_o) = (anomalies(&cs, &|p| p.1), anomalies(&co, &|p| p.2));
    let std = |v: &[f64]| (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
    let k = metrics::kge(&a_s, &a_o);
    let range = |c: &[f64; 12]| {
        c.iter().cloned().fold(f64::MIN, f64::max) - c.iter().cloned().fold(f64::MAX, f64::min)
    };
    let n = pairs.len();
    Some(Skill {
        r: k.r,
        amplitude: std(&a_s) / std(&a_o).max(1e-9),
        seasonal: range(&cs) / range(&co).max(1e-9),
        bias_m: pairs.iter().map(|p| p.1 - p.2).sum::<f64>() / n as f64,
        n,
    })
}

/// Objective of a calibration: mean over the wells of r minus half the absolute log ratio of
/// the anomaly amplitudes and a small penalty for the level bias (capped at 30 m).
fn objective(inp: &Inputs, heads: &[Vec<f64>], first_month: usize, cal: (i32, i32)) -> f64 {
    let mut total = 0.0;
    let mut n = 0;
    for (w, h) in inp.wells.iter().zip(heads) {
        let sim: Vec<(i32, f64)> = h
            .iter()
            .enumerate()
            .map(|(k, &v)| {
                let (y, m, _) = inp.months[first_month + k];
                (month_index(y, m), v)
            })
            .collect();
        if let Some(s) = skill(&sim, &w.obs, month_index(cal.0, 1), month_index(cal.1, 12)) {
            total += s.r - 0.5 * s.amplitude.max(1e-3).ln().abs() - 0.01 * s.bias_m.abs().min(30.0);
            n += 1;
        }
    }
    if n == 0 {
        f64::NEG_INFINITY
    } else {
        total / n as f64
    }
}

fn month_of_year(inp: &Inputs, year: i32) -> Result<usize, String> {
    inp.months
        .iter()
        .position(|m| m.0 == year && m.1 == 1)
        .ok_or(format!("year {year} is not in the forcing"))
}

pub fn run(dir: &str, rest: &[String]) -> Result<(), String> {
    let [mode, tail @ ..] = rest else {
        return Err("modflow needs a mode: domain, calibrate or validate".into());
    };
    let options = Options::parse(tail)?;
    let mut inp = prepare(dir, &options)?;
    match mode.as_str() {
        "domain" => domain(&inp),
        "calibrate" => calibrate_mode(&mut inp, &options),
        "validate" => validate(&inp, &options),
        other => Err(format!("unknown modflow mode {other:?}")),
    }
}

fn domain(inp: &Inputs) -> Result<(), String> {
    let v = &inp.valley;
    let mut csv = String::from("row,col,top_m,bottom_m,unit,river_length_m,river_level_m\n");
    for i in v.active_cells() {
        csv.push_str(&format!(
            "{},{},{:.1},{:.1},{},{:.0},{:.1}\n",
            i / v.ncol,
            i % v.ncol,
            v.top_m[i],
            v.bottom_m[i],
            v.unit[i],
            v.river_length_m[i],
            v.river_level_m[i]
        ));
    }
    fs::write(inp.out.join("domain.csv"), csv).map_err(|e| e.to_string())?;
    let rivers = v.river_length_m.iter().filter(|&&l| l > 0.0).count();
    println!(
        "{rivers} river cells, {} edge cells",
        v.edge_faces.iter().filter(|&&f| f > 0).count()
    );
    for w in &inp.wells {
        println!(
            "well {} {:<32} {} months  valley cell {:?} at {:.0} m  unit {:?}",
            w.hzb,
            w.name,
            w.obs.len(),
            w.cell,
            w.distance_m,
            w.unit
        );
    }
    Ok(())
}

fn calibrate_mode(inp: &mut Inputs, options: &Options) -> Result<(), String> {
    let (c0, c1) = options.years("cal", (1980, 2000))?;
    let spinup_years: usize = options.get("spinup-years", 3)?;
    let evaluations: usize = options.get("calibrate", 40)?;
    let first = month_of_year(inp, c0 - spinup_years as i32)?;
    let last = month_of_year(inp, c1)? + 12;
    let started = std::time::Instant::now();
    let series = basin_series(inp, 0..inp.month_start[last.min(inp.months.len() - 1)]);
    println!(
        "basin series computed in {:.1} s",
        started.elapsed().as_secs_f64()
    );
    let count = last - first;
    let spinup_months = 12 * spinup_years;
    let base = inp.settings.clone();
    let obj = |v: &[f64]| -> f64 {
        let mut s = base.clone();
        let values: BTreeMap<String, f64> = PARAMETERS
            .iter()
            .zip(v)
            .map(|(p, &x)| (p.0.to_string(), x))
            .collect();
        apply_parameters(&mut s, &values);
        // One time step per month keeps an evaluation short; the validation runs use the setting.
        s.steps_per_period = 1;
        match run_valley_block(inp, &s, &series, first, count, spinup_months, "calibrate") {
            Ok((heads, _)) => {
                let scored: Vec<Vec<f64>> =
                    heads.iter().map(|h| h[spinup_months..].to_vec()).collect();
                let o = objective(inp, &scored, first + spinup_months, (c0, c1));
                if o.is_finite() { o } else { f64::NEG_INFINITY }
            }
            Err(e) => {
                eprintln!("evaluation failed: {}", e.lines().next().unwrap_or(""));
                f64::NEG_INFINITY
            }
        }
    };
    let bounds: Vec<(f64, f64)> = PARAMETERS.iter().map(|p| (p.1, p.2)).collect();
    let start: Vec<f64> = PARAMETERS.iter().map(|p| p.3).collect();
    let t = std::time::Instant::now();
    let mut rng = calibrate::Rng::new(options.get("seed", 1)?);
    let result = calibrate::dds(obj, &bounds, &start, evaluations, 0.2, &mut rng);
    println!(
        "{evaluations} DDS evaluations in {:.1} s; objective {:.3} (start {:.3})",
        t.elapsed().as_secs_f64(),
        result.best_value,
        result.trace[0]
    );
    let text: String = PARAMETERS
        .iter()
        .zip(&result.best)
        .map(|(p, v)| format!("{} = {v:.4}\n", p.0))
        .collect();
    fs::write(inp.out.join("params-modflow.txt"), &text).map_err(|e| e.to_string())?;
    print!("{text}");
    Ok(())
}

/// Schedule of the background slot that a pass emulates.
#[derive(Clone, Copy, Debug)]
struct Schedule {
    coupled: bool,
    /// Months per MODFLOW run: 12 for one game year, 3 for one season.
    block_months: usize,
    /// Months from the end of a run's period to the month whose first day receives its
    /// correction: 0 applies it at once, 3 one season later (the player's next season started
    /// before MODFLOW had finished).
    latency_months: usize,
}

struct Pass {
    /// Simulated monthly heads per well, indexed like `inp.months` (NaN outside the pass).
    valley: Vec<Vec<f64>>,
    fast: Vec<Vec<f64>>,
    /// Gauge discharge per forcing day (NaN outside the pass), m3/s.
    outlet_m3s: Vec<f64>,
    /// Wall time of every MODFLOW run (write, run, read) and of MODFLOW alone, s.
    run_seconds: Vec<f64>,
    mf6_seconds: Vec<f64>,
    budget_error_percent: f64,
    /// Volume the head corrections added to the fast aquifer (assimilation increment), m3 and mm
    /// over the basin.
    storage_booked_m3: f64,
    booked_mm: f64,
    /// Water balance residual of the basin over the pass, mm: storage change minus
    /// (precipitation - evapotranspiration - outflow of the terminal reaches + booked increment).
    balance_residual_mm: f64,
    /// The same residual without the booked increment.
    unbooked_residual_mm: f64,
    corrections: usize,
}

/// Mean forcing over the periods (weighted by their days), as one period of one day.
fn mean_forcing(f: &[PeriodForcing], units: usize) -> PeriodForcing {
    let days: f64 = f.iter().map(|p| p.days).sum();
    let m = |sel: &dyn Fn(&PeriodForcing) -> &Vec<f64>| -> Vec<f64> {
        (0..units)
            .map(|u| f.iter().map(|p| sel(p)[u] * p.days).sum::<f64>() / days)
            .collect()
    };
    PeriodForcing {
        days: 1.0,
        recharge_mm_d: m(&|p| &p.recharge_mm_d),
        river_q_m3s: m(&|p| &p.river_q_m3s),
        pumping_m3s: m(&|p| &p.pumping_m3s),
    }
}

/// Mean valley head of every unit (NaN for units without valley cells), m.
fn valley_unit_heads(c: &Coupler, units: usize) -> Vec<f64> {
    let mut sum = vec![0.0; units];
    let mut n = vec![0usize; units];
    for i in c.valley.active_cells() {
        let u = c.valley.unit[i];
        if u < units {
            sum[u] += c.head[i];
            n[u] += 1;
        }
    }
    sum.iter()
        .zip(&n)
        .map(|(s, &k)| if k == 0 { f64::NAN } else { s / k as f64 })
        .collect()
}

/// Pass over the months `first_month..end_month`: the basin steps through every block of
/// `block_months`, the valley model runs for the same block from the heads of the previous run
/// and, when coupled, its correction reaches the fast aquifer `latency_months` after the block,
/// as the game's background slot would apply it. The valley model starts from a steady state of
/// the mean forcing of the first twelve months.
fn run_pass(
    inp: &Inputs,
    first_month: usize,
    end_month: usize,
    sched: Schedule,
    reference: &Series,
) -> Result<Pass, String> {
    let tag = format!(
        "{}-{}-{}",
        if sched.coupled { "coupled" } else { "plain" },
        sched.block_months,
        sched.latency_months
    );
    let mut model = build_basin(&inp.data, &inp.x, true, inp.karst_share.as_deref(), None);
    let n_units = inp.data.reaches.len();
    let original: Vec<f64> = model
        .aquifer
        .as_ref()
        .map(|a| a.cells.iter().map(|c| c.drain_conductance_m2s).collect())
        .unwrap_or_default();
    let area: Vec<f64> = inp.data.reaches.iter().map(|r| r.area_km2 * 1e6).collect();
    let m3_per_mm = area.iter().sum::<f64>() / 1000.0;
    let terminal: Vec<usize> = (0..n_units)
        .filter(|&u| inp.data.reaches[u].downstream.is_none())
        .collect();
    let mut coupler = new_coupler(inp, &inp.settings, reference, &tag);
    for d in 0..inp.month_start[first_month] {
        crate::glacier_cmd::set_date(&mut model, &inp.data.dates[d]);
        model.step(&inp.data.forcing[d]);
    }
    let year = &inp.months[first_month..(first_month + 12).min(inp.months.len())];
    coupler.spin_up(&mean_forcing(
        &forcing_for(reference, year, inp.month_start[first_month]),
        n_units,
    ))?;
    let mut assimilator = match (sched.coupled, model.aquifer.as_ref()) {
        (true, Some(a)) => Some(
            Assimilator::new(
                inp.settings.clone(),
                coupler.valley_share(&area),
                &valley_unit_heads(&coupler, n_units),
                &a.head,
            )
            .with_updates_per_year(12.0 / sched.block_months as f64),
        ),
        (true, None) => return Err("the basin has no aquifer to correct".into()),
        _ => None,
    };
    let nan_months = vec![f64::NAN; inp.months.len()];
    let mut pass = Pass {
        valley: vec![nan_months.clone(); inp.wells.len()],
        fast: vec![nan_months; inp.wells.len()],
        outlet_m3s: vec![f64::NAN; inp.data.dates.len()],
        run_seconds: Vec::new(),
        mf6_seconds: Vec::new(),
        budget_error_percent: 0.0,
        storage_booked_m3: 0.0,
        booked_mm: 0.0,
        balance_residual_mm: 0.0,
        unbooked_residual_mm: 0.0,
        corrections: 0,
    };
    let storage_start = model.storage_mm();
    let (mut p, mut et, mut q) = (0.0, 0.0, 0.0);
    let mut pending: Vec<(usize, Correction)> = Vec::new();
    let mut m = first_month;
    while m < end_month {
        let block_end = (m + sched.block_months).min(end_month);
        let mut series = Series::new();
        for k in m..block_end {
            let (due, rest): (Vec<_>, Vec<_>) = pending.into_iter().partition(|(at, _)| *at <= k);
            pending = rest;
            for (_, c) in due {
                if let Some(a) = model.aquifer.as_mut() {
                    pass.storage_booked_m3 += c.apply(a, &original);
                    pass.corrections += 1;
                }
            }
            let start = inp.month_start[k];
            for d in start..start + inp.months[k].2 {
                crate::glacier_cmd::set_date(&mut model, &inp.data.dates[d]);
                let day = model.step(&inp.data.forcing[d]);
                p += day.precipitation;
                et += day.evapotranspiration;
                q += terminal.iter().map(|&u| day.outflow[u]).sum::<f64>() * DAY_S / m3_per_mm;
                pass.outlet_m3s[d] = day.outflow[inp.data.outlet];
                let head = model
                    .aquifer
                    .as_ref()
                    .map_or(Vec::new(), |a| a.head.clone());
                series.push(&day, &head, inp.data.outlet);
            }
        }
        let lens: Vec<usize> = inp.months[m..block_end].iter().map(|x| x.2).collect();
        let f = aggregate_periods(
            &lens,
            &series.recharge_mm,
            &series.river_q_m3s,
            &series.pumping_m3s,
        );
        let result = coupler.run(&f)?;
        pass.run_seconds.push(result.timings.write_and_run);
        pass.mf6_seconds.push(result.timings.mf6);
        pass.budget_error_percent = pass.budget_error_percent.max(result.budget_error_percent);
        for (w, well) in inp.wells.iter().enumerate() {
            let mut at = 0;
            for (j, k) in (m..block_end).enumerate() {
                let len = inp.months[k].2;
                pass.valley[w][k] = well.cell.map_or(f64::NAN, |c| result.head(j, c));
                pass.fast[w][k] = well.unit.map_or(f64::NAN, |u| {
                    series.fast_head_m[at..at + len]
                        .iter()
                        .map(|h| h[u])
                        .sum::<f64>()
                        / len as f64
                });
                at += len;
            }
        }
        if let (Some(asm), Some(a)) = (assimilator.as_mut(), model.aquifer.as_ref()) {
            let discharge: Vec<f64> = (0..n_units)
                .map(|u| {
                    result
                        .river_discharge_m3
                        .iter()
                        .zip(&result.drain_discharge_m3)
                        .map(|(r, d)| r[u] + d[u])
                        .sum()
                })
                .collect();
            let fast_drain: Vec<f64> = (0..n_units)
                .map(|u| series.drain_m3.iter().map(|d| d[u]).sum())
                .collect();
            let mf_head = result
                .unit_head_m
                .last()
                .ok_or("MODFLOW returned no period")?;
            let c = asm.update(mf_head, &discharge, &a.head, &fast_drain);
            pending.push((block_end + sched.latency_months, c));
        }
        m = block_end;
    }
    pass.booked_mm = pass.storage_booked_m3 / m3_per_mm;
    let change = model.storage_mm() - storage_start;
    pass.unbooked_residual_mm = change - (p - et - q);
    pass.balance_residual_mm = change - (p - et - q + pass.booked_mm);
    Ok(pass)
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

fn validate(inp: &Inputs, options: &Options) -> Result<(), String> {
    let (c0, c1) = options.years("cal", (1980, 2000))?;
    let (v0, v1) = options.years("val", (2001, 2023))?;
    let spinup: i32 = options.get("spinup-years", 3)?;
    let block: usize = options.get("block", 12)?;
    let latency: usize = options.get("latency", 0)?;
    if !(1..=12).contains(&block) || 12 % block != 0 {
        return Err("--block must divide 12 (12: yearly runs, 3: seasonal runs)".into());
    }
    let first_year = parse_date(&inp.data.dates[0]).0 + 1;
    let last_year = v1.min(parse_date(inp.data.dates.last().unwrap()).0);
    println!("basin run over {} days ...", inp.data.dates.len());
    let started = std::time::Instant::now();
    let reference = basin_series(inp, 0..inp.data.dates.len());
    println!(
        "basin: {:.1} s for {} years",
        started.elapsed().as_secs_f64(),
        inp.data.dates.len() / 365
    );

    let spin_from = (c0 - spinup).max(first_year);
    let first_month = month_of_year(inp, spin_from)?;
    let end_month = (month_of_year(inp, last_year)? + 12).min(inp.months.len());
    let schedule = |coupled| Schedule {
        coupled,
        block_months: block,
        latency_months: latency,
    };
    let t = std::time::Instant::now();
    let plain = run_pass(inp, first_month, end_month, schedule(false), &reference)?;
    let plain_s = t.elapsed().as_secs_f64();
    let mut per_run = plain.run_seconds.clone();
    let mut mf = plain.mf6_seconds.clone();
    let per_year: Vec<f64> = plain
        .run_seconds
        .chunks(12 / block)
        .map(|c| c.iter().sum())
        .collect();
    println!(
        "valley model in runs of {block} months, {} runs: {:.1} s in total; per run (write, MODFLOW, read) median {:.2} s, max {:.2} s; MODFLOW itself median {:.2} s; per simulated year median {:.2} s; worst budget error {:.4} %",
        per_run.len(),
        plain_s,
        median(&mut per_run),
        plain.run_seconds.iter().cloned().fold(0.0, f64::max),
        median(&mut mf),
        median(&mut per_year.clone()),
        plain.budget_error_percent
    );
    println!(
        "plain pass water balance residual {:.2e} mm",
        plain.balance_residual_mm
    );
    let coupled = if options.get("no-coupled", 0u8)? == 0 {
        let t = std::time::Instant::now();
        let p = run_pass(inp, first_month, end_month, schedule(true), &reference)?;
        println!(
            "coupled pass ({block}-month runs, correction {latency} months after a run): {:.1} s; {} corrections; head corrections booked {:.3e} m3 ({:.1} mm over the basin); water balance residual {:.2e} mm with the booked increment, {:.2} mm without",
            t.elapsed().as_secs_f64(),
            p.corrections,
            p.storage_booked_m3,
            p.booked_mm,
            p.balance_residual_mm,
            p.unbooked_residual_mm
        );
        Some(p)
    } else {
        None
    };

    // Scores of the heads.
    let sim_of = |v: &[f64]| -> Vec<(i32, f64)> {
        (first_month..end_month)
            .map(|k| {
                let (y, m, _) = inp.months[k];
                (month_index(y, m), v[k])
            })
            .collect()
    };
    let mut table = String::from(
        "hzb,name,distance_m,period,source,months,r,amplitude_ratio,seasonal_ratio,bias_m\n",
    );
    let mut sums: BTreeMap<(String, &str), (f64, f64, f64, usize)> = BTreeMap::new();
    let periods = [("calibration", c0, c1), ("validation", v0, v1)];
    println!(
        "\nwell                              dist   period       source    r   ampl  seas  bias"
    );
    for (k, w) in inp.wells.iter().enumerate() {
        if w.cell.is_none() {
            continue;
        }
        let mut sources: Vec<(&str, &[f64])> =
            vec![("fast", &plain.fast[k]), ("modflow", &plain.valley[k])];
        if let Some(c) = &coupled {
            sources.push(("fast-coupled", &c.fast[k]));
        }
        for (pname, y0, y1) in periods {
            for (source, values) in &sources {
                if let Some(s) = skill(
                    &sim_of(values),
                    &w.obs,
                    month_index(y0, 1),
                    month_index(y1, 12),
                ) {
                    println!(
                        "{:<32} {:>5.0}  {:<11} {:<12} {:>5.2} {:>5.2} {:>5.2} {:>6.1}",
                        w.name, w.distance_m, pname, source, s.r, s.amplitude, s.seasonal, s.bias_m
                    );
                    table.push_str(&format!(
                        "{},\"{}\",{:.0},{pname},{source},{},{:.3},{:.3},{:.3},{:.2}\n",
                        w.hzb, w.name, w.distance_m, s.n, s.r, s.amplitude, s.seasonal, s.bias_m
                    ));
                    let e = sums
                        .entry((pname.to_string(), source))
                        .or_insert((0.0, 0.0, 0.0, 0));
                    e.0 += s.r;
                    e.1 += s.amplitude.ln().abs();
                    e.2 += s.bias_m.abs();
                    e.3 += 1;
                }
            }
        }
    }
    println!("\nmean over the wells (r, mean |ln amplitude ratio|, mean |bias| m, wells):");
    for ((p, s), (r, a, b, n)) in &sums {
        println!(
            "  {p:<12} {s:<13} r {:.2}  |ln amp| {:.2}  |bias| {:.1} m  n {n}",
            r / *n as f64,
            a / *n as f64,
            b / *n as f64
        );
    }
    fs::write(inp.out.join("well-scores.csv"), table).map_err(|e| e.to_string())?;

    // Monthly series for plots.
    let mut series_csv = String::from("hzb,month,observed_m,fast_m,modflow_m,fast_coupled_m\n");
    for (k, w) in inp.wells.iter().enumerate() {
        if w.cell.is_none() {
            continue;
        }
        for j in first_month..end_month {
            let (y, m, _) = inp.months[j];
            series_csv.push_str(&format!(
                "{},{y}-{m:02},{},{:.3},{:.3},{}\n",
                w.hzb,
                w.obs
                    .get(&month_index(y, m))
                    .map_or(String::new(), |v| format!("{v:.2}")),
                plain.fast[k][j],
                plain.valley[k][j],
                coupled
                    .as_ref()
                    .map_or(String::new(), |c| format!("{:.3}", c.fast[k][j]))
            ));
        }
    }
    fs::write(inp.out.join("well-series.csv"), series_csv).map_err(|e| e.to_string())?;

    // Gauge discharge and low flows with and without the coupling. The valley model alone gives
    // no gauge discharge (it covers the valleys only), so it has no row here.
    let mut flows: Vec<(&str, &[f64])> = vec![("fast", &plain.outlet_m3s)];
    if let Some(c) = &coupled {
        flows.push(("fast-coupled", &c.outlet_m3s));
    }
    let mut low = String::from(
        "period,source,days,kge,kge_log,q95_sim_m3s,q95_obs_m3s,mam7_sim_m3s,mam7_obs_m3s\n",
    );
    println!("\ngauge discharge: KGE, KGE of log flows, Q95 and MAM7 simulated / observed (m3/s)");
    for (pname, y0, y1) in periods {
        let range = day_range(inp, y0, y1);
        for (source, sim) in &flows {
            let s = low_flow_scores(inp, sim, range.clone());
            println!(
                "  {pname:<12} {source:<13} KGE {:.3}  KGE(log) {:.3}  Q95 {:.2} / {:.2}  MAM7 {:.2} / {:.2}",
                s.kge, s.kge_log, s.q95.0, s.q95.1, s.mam7.0, s.mam7.1
            );
            low.push_str(&format!(
                "{pname},{source},{},{:.4},{:.4},{:.3},{:.3},{:.3},{:.3}\n",
                s.days, s.kge, s.kge_log, s.q95.0, s.q95.1, s.mam7.0, s.mam7.1
            ));
        }
    }
    fs::write(inp.out.join("lowflow-scores.csv"), low).map_err(|e| e.to_string())?;
    Ok(())
}

/// Forcing days from 1 January of `y0` to 31 December of `y1` (clipped to the record).
fn day_range(inp: &Inputs, y0: i32, y1: i32) -> std::ops::Range<usize> {
    let from = inp
        .data
        .dates
        .iter()
        .position(|d| parse_date(d).0 >= y0)
        .unwrap_or(inp.data.dates.len());
    let to = inp
        .data
        .dates
        .iter()
        .rposition(|d| parse_date(d).0 <= y1)
        .map_or(from, |k| k + 1);
    from..to.max(from)
}

struct LowFlow {
    days: usize,
    kge: f64,
    kge_log: f64,
    /// (simulated, observed), m3/s.
    q95: (f64, f64),
    mam7: (f64, f64),
}

/// Daily scores over the days of `range` with an observation and a simulated value: KGE, KGE of
/// the logarithms (low flows weigh as much as floods), the flow exceeded on 95 % of the days
/// (Q95) and the mean annual minimum of the 7-day mean flow (MAM7).
fn low_flow_scores(inp: &Inputs, sim: &[f64], range: std::ops::Range<usize>) -> LowFlow {
    let obs = &inp.data.observed_m3s;
    let (s, o): (Vec<f64>, Vec<f64>) = range
        .clone()
        .filter(|&d| obs[d].is_finite() && sim[d].is_finite())
        .map(|d| (sim[d], obs[d]))
        .unzip();
    let log = |v: &[f64]| -> Vec<f64> { v.iter().map(|x| x.max(1e-3).ln()).collect() };
    let q95 = |v: &[f64]| -> f64 {
        let mut v = v.to_vec();
        v.sort_by(|a, b| a.total_cmp(b));
        v.get(v.len() / 20).copied().unwrap_or(f64::NAN)
    };
    LowFlow {
        days: s.len(),
        kge: metrics::kge(&s, &o).kge,
        kge_log: metrics::kge(&log(&s), &log(&o)).kge,
        q95: (q95(&s), q95(&o)),
        mam7: crate::mam7(&inp.data.dates, sim, obs, range),
    }
}
