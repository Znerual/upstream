//! Command-line support for the hourly wind and solar generation (`upstream_sim::power`).
//!
//! - `upstream-cli power shapes <era5land_dir> --units DIR --energy CSV --utc-offset H --out DIR
//!   [--source TEXT]`: writes `wind-shape.bin` and `wind-shape.json`, the hourly wind of every state and
//!   record day over the mean of the day, from the hourly reanalysis nodes
//!   (`pipeline/export_era5land.py`). A state's wind is the mean over its units, weighted by their
//!   share in the wind capacity; a unit's wind is the area-weighted mean of the nodes, as in the daily
//!   forcing.
//! - `upstream-cli power validate <package_dir> --energy CSV --shapes DIR --params FILE[,FILE]
//!   --observed CSV --wind-column NAME --pv-column NAME [--periods Y0-Y1,Y0-Y1] [--analogue-from YEAR]
//!   [--capacity CSV] [--out CSV]`: the generation from the daily weather of the package against an hourly
//!   record with UTC time stamps (first column). The capacity of the years is not known well enough,
//!   so the modelled hours of every calendar year are scaled to the recorded sum of the year (over the hours
//!   with a record); the scores then judge the course within the year, not the yearly sum. With
//!   `--analogue-from YEAR` the shapes from that year on are dropped and the days after take the hours of
//!   an analogue day, as generated weather does. `--capacity` (columns year, wind_mw and pv_mw at the end of the
//!   year) adds the recorded over the modelled yearly sum.

use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
};

use upstream_sim::power::{
    EnergyUnits, HOURS, HourlySupply, PowerModel, PowerParams, ShapeMeta, ShapeState, SupplyDay,
    SupplyInput, UnitWeather, WindShapes,
};
use upstream_sim::weather::calendar::{days_from_civil, format_date, parse_date, year_of};
use upstream_sim::{climate::HOURLY_VARIABLES, forcing, pet::wind_at_2m};

use crate::Options;
use crate::forcing_cmd::read_u32_index;

/// Variables per unit and day in `forcing.f32` of a package: precipitation, t_min, t_max, vapour
/// pressure, radiation, wind at 2 m.
const FORCING_VARIABLES: usize = 6;

/// `upstream-cli power <shapes|validate> ...`.
pub fn run(step: &str, args: &[String]) -> Result<(), String> {
    let dir = args.first().ok_or("power needs a directory")?;
    let options = Options::parse(&args[1..])?;
    match step {
        "shapes" => write_shapes(dir, &options),
        "validate" => validate(dir, &options),
        _ => Err(format!("unknown power step {step:?}")),
    }
}

fn need<'a>(options: &'a Options, key: &str) -> Result<&'a str, String> {
    options
        .0
        .get(key)
        .map(String::as_str)
        .ok_or(format!("power needs --{key}"))
}

fn read_text(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

fn read_json(path: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str(&read_text(path)?).map_err(|e| format!("{path}: {e}"))
}

/// Wind speed at 10 m of every hour of a node file, m/s.
fn node_speeds(path: &str, hours: usize) -> Result<Vec<f32>, String> {
    let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if bytes.len() != hours * HOURLY_VARIABLES * 4 {
        return Err(format!("{path}: not {hours} hours"));
    }
    let value = |record: &[u8], v: usize| {
        f32::from_le_bytes([
            record[4 * v],
            record[4 * v + 1],
            record[4 * v + 2],
            record[4 * v + 3],
        ])
    };
    Ok(bytes
        .as_chunks::<{ HOURLY_VARIABLES * 4 }>()
        .0
        .iter()
        .map(|r| value(r, 4).hypot(value(r, 5)))
        .collect())
}

fn write_shapes(reanalysis: &str, options: &Options) -> Result<(), String> {
    let (units_dir, out) = (need(options, "units")?, need(options, "out")?);
    let energy_path = need(options, "energy")?;
    let utc_offset_h: f64 = need(options, "utc-offset")?
        .parse()
        .map_err(|_| "bad --utc-offset")?;

    let header = read_json(&format!("{reanalysis}/era5land.json"))?;
    let first_hour = header["first_hour_utc"]
        .as_str()
        .ok_or("era5land.json: first_hour_utc")?;
    if !first_hour.ends_with("T00") {
        return Err(format!(
            "reanalysis must start at 00 UTC, starts {first_hour}"
        ));
    }
    let hours = header["hours"].as_u64().ok_or("era5land.json: hours")? as usize;
    let nodes: Vec<(f64, f64)> = header["nodes"]
        .as_array()
        .ok_or("era5land.json: nodes")?
        .iter()
        .map(|n| Some((n["latitude"].as_f64()?, n["longitude"].as_f64()?)))
        .collect::<Option<_>>()
        .ok_or("era5land.json: node without coordinates")?;

    let labels: Vec<usize> = read_u32_index(&format!("{units_dir}/labels.bin"))?
        .into_iter()
        .map(|l| l.unwrap_or(usize::MAX))
        .collect();
    let units = labels
        .iter()
        .filter(|l| **l != usize::MAX)
        .max()
        .ok_or("no unit in labels.bin")?
        + 1;
    let index = read_u32_index(&format!("{reanalysis}/index.bin"))?;
    let node_weights = forcing::unit_weights(&labels, &index, units);
    let energy = EnergyUnits::parse(&read_text(energy_path)?, units)?;

    // Weight of every node in the wind of a state, and the centre of the state's solar capacity.
    let mut state_nodes: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); energy.states.len()];
    let mut centre = vec![(0.0, 0.0); energy.states.len()];
    let wind = energy.weights_in_state(&energy.wind_share);
    let pv = energy.weights_in_state(&energy.pv_share);
    for (row, (&unit, &state)) in energy.unit.iter().zip(&energy.state).enumerate() {
        if node_weights[unit].is_empty() {
            return Err(format!("unit {unit} has no reanalysis node"));
        }
        for &(node, share) in &node_weights[unit] {
            if wind[row] > 0.0 {
                *state_nodes[state].entry(node).or_default() += wind[row] * share;
            }
            centre[state].0 += pv[row] * share * nodes[node].0;
            centre[state].1 += pv[row] * share * nodes[node].1;
        }
    }
    let mut speed = vec![vec![0.0f32; hours]; energy.states.len()];
    for node in 0..nodes.len() {
        if state_nodes.iter().all(|s| !s.contains_key(&node)) {
            continue;
        }
        let v = node_speeds(&format!("{reanalysis}/node_{node}.bin"), hours)?;
        for (sum, weights) in speed.iter_mut().zip(&state_nodes) {
            if let Some(weight) = weights.get(&node) {
                for (s, v) in sum.iter_mut().zip(&v) {
                    *s += *weight as f32 * v;
                }
            }
        }
    }
    let meta = ShapeMeta {
        first_date: first_hour[..10].to_string(),
        days: hours / HOURS,
        utc_offset_h,
        states: energy
            .states
            .iter()
            .zip(&centre)
            .map(|(code, c)| ShapeState {
                code: code.clone(),
                latitude_deg: (c.0 * 1e4).round() / 1e4,
                longitude_deg: (c.1 * 1e4).round() / 1e4,
            })
            .collect(),
        source: options
            .0
            .get("source")
            .cloned()
            .unwrap_or_else(|| "ERA5-Land hourly wind at 10 m (Copernicus Climate Change Service, Munoz Sabater 2019, doi:10.24381/cds.e2161bac)".into()),
    };
    let shapes = WindShapes::build(meta, &speed, wind_at_2m(1.0, 10.0))?;
    fs::create_dir_all(out).map_err(|e| format!("{out}: {e}"))?;
    let bytes = shapes.to_bytes();
    let full = (0..shapes.meta().days * energy.states.len() * HOURS)
        .filter(|i| bytes[*i] == u8::MAX)
        .count();
    fs::write(format!("{out}/wind-shape.bin"), &bytes).map_err(|e| e.to_string())?;
    fs::write(
        format!("{out}/wind-shape.json"),
        serde_json::to_string_pretty(shapes.meta()).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "{} states, {} days from {}: {:.2} MB, {full} hours at the upper end of the byte",
        energy.states.len(),
        shapes.meta().days,
        shapes.meta().first_date,
        bytes.len() as f64 / 1e6
    );
    Ok(())
}

/// Reads the shape files of a directory.
fn read_shapes(dir: &str) -> Result<WindShapes, String> {
    let meta = serde_json::from_str(&read_text(&format!("{dir}/wind-shape.json"))?)
        .map_err(|e| format!("{dir}/wind-shape.json: {e}"))?;
    let bytes = fs::read(format!("{dir}/wind-shape.bin"))
        .map_err(|e| format!("{dir}/wind-shape.bin: {e}"))?;
    WindShapes::from_bytes(meta, &bytes)
}

/// Daily weather of all units of a package from `first` on, `days` days.
fn package_weather(
    dir: &str,
    first: i64,
    days: usize,
) -> Result<(usize, Vec<UnitWeather>), String> {
    let dates = read_text(&format!("{dir}/dates.txt"))?;
    let start = parse_date(dates.lines().next().ok_or("dates.txt is empty")?)?;
    let total = dates.lines().filter(|l| !l.trim().is_empty()).count();
    let path = format!("{dir}/forcing.f32");
    let mut file = fs::File::open(&path).map_err(|e| format!("{path}: {e}"))?;
    let size = file.metadata().map_err(|e| e.to_string())?.len() as usize;
    let record = size / total;
    let units = record / (4 * FORCING_VARIABLES);
    if units * 4 * FORCING_VARIABLES * total != size {
        return Err(format!("{path} does not match dates.txt"));
    }
    let skip = usize::try_from(first - start).map_err(|_| "the package starts too late")?;
    if skip + days > total {
        return Err("the package ends before the last validation year".into());
    }
    file.seek(SeekFrom::Start((skip * record) as u64))
        .map_err(|e| e.to_string())?;
    let mut bytes = vec![0; days * record];
    file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let values: Vec<f64> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f64::from(f32::from_le_bytes(*b)))
        .collect();
    let weather = values
        .as_chunks::<FORCING_VARIABLES>()
        .0
        .iter()
        .map(|v| UnitWeather {
            wind_2m_ms: v[5],
            radiation_mj: v[4],
            t_mean_c: 0.5 * (v[1] + v[2]),
        })
        .collect();
    Ok((units, weather))
}

/// Two columns of an hourly table with UTC time stamps `YYYY-MM-DDTHH...` in the first column, as series
/// from the local hour 0 of the day `first` on. Missing values are NaN.
fn read_observed(
    path: &str,
    columns: [&str; 2],
    first: i64,
    hours: usize,
    utc_offset_h: i64,
) -> Result<[Vec<f64>; 2], String> {
    let file = fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut lines = BufReader::new(file).lines();
    let header = lines
        .next()
        .ok_or("empty record")?
        .map_err(|e| e.to_string())?;
    let header: Vec<&str> = header.split(',').collect();
    let at = |name: &str| {
        header
            .iter()
            .position(|h| *h == name)
            .ok_or(format!("{path}: no column {name}"))
    };
    let at = [at(columns[0])?, at(columns[1])?];
    let mut out = [vec![f64::NAN; hours], vec![f64::NAN; hours]];
    for line in lines {
        let line = line.map_err(|e| e.to_string())?;
        let cells: Vec<&str> = line.split(',').collect();
        let hour: i64 = cells[0]
            .get(11..13)
            .and_then(|h| h.parse().ok())
            .ok_or(format!("bad time stamp {:?}", cells[0]))?;
        let i = (parse_date(cells[0])? - first) * HOURS as i64 + hour + utc_offset_h;
        let Some(i) = usize::try_from(i).ok().filter(|i| *i < hours) else {
            continue;
        };
        for (series, column) in out.iter_mut().zip(at) {
            series[i] = cells
                .get(column)
                .and_then(|v| v.parse().ok())
                .unwrap_or(f64::NAN);
        }
    }
    Ok(out)
}

/// Agreement of two hourly series whose yearly sums are equal.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scores {
    r_hour: f64,
    r_day: f64,
    r_month: f64,
    /// Mean absolute error over the recorded mean.
    mae: f64,
    /// Modelled over recorded: standard deviation, 99th percentile of the absolute change from hour
    /// to hour, and 99th percentile of the generation.
    spread: f64,
    ramp99: f64,
    high99: f64,
}

fn correlation(pairs: &[(f64, f64)]) -> f64 {
    let (a, b): (Vec<f64>, Vec<f64>) = pairs.iter().copied().unzip();
    upstream_sim::metrics::kge(&a, &b).r
}

fn standard_deviation(v: &[f64]) -> f64 {
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
}

fn quantile(mut v: Vec<f64>, q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q).round() as usize]
}

/// Scales the modelled hours of every year to the recorded sum over the hours with a record.
/// Returns the factors by year. `year[h]` is the calendar year of hour `h`.
fn scale_to_years(sim: &mut [f64], obs: &[f64], year: &[i64]) -> BTreeMap<i64, f64> {
    let mut sums: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
    for ((s, o), y) in sim.iter().zip(obs).zip(year) {
        if o.is_finite() {
            let sum = sums.entry(*y).or_default();
            sum.0 += s;
            sum.1 += o;
        }
    }
    let factor: BTreeMap<i64, f64> = sums
        .into_iter()
        .map(|(y, (s, o))| (y, if s > 0.0 { o / s } else { 0.0 }))
        .collect();
    for (s, y) in sim.iter_mut().zip(year) {
        *s *= factor.get(y).copied().unwrap_or(0.0);
    }
    factor
}

/// Scores of the hours with a record. `month[h]` is any label that changes with the month.
fn score(sim: &[f64], obs: &[f64], month: &[i64]) -> Option<Scores> {
    let pairs = |hours: std::ops::Range<usize>| {
        hours
            .filter(|h| obs[*h].is_finite())
            .map(|h| (sim[h], obs[h]))
            .collect::<Vec<_>>()
    };
    let hours = pairs(0..obs.len());
    if hours.len() < 2 {
        return None;
    }
    let sum = |p: &[(f64, f64)]| p.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
    let days: Vec<(f64, f64)> = (0..obs.len() / HOURS)
        .map(|d| pairs(d * HOURS..(d + 1) * HOURS))
        .filter(|p| !p.is_empty())
        .map(|p| sum(&p))
        .collect();
    let mut months: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
    for (h, m) in month
        .iter()
        .enumerate()
        .filter(|(h, _)| obs[*h].is_finite())
    {
        let total = months.entry(*m).or_default();
        total.0 += sim[h];
        total.1 += obs[h];
    }
    let months: Vec<(f64, f64)> = months.into_values().collect();
    let ramps: Vec<(f64, f64)> = (1..obs.len())
        .filter(|h| obs[*h].is_finite() && obs[h - 1].is_finite())
        .map(|h| ((sim[h] - sim[h - 1]).abs(), (obs[h] - obs[h - 1]).abs()))
        .collect();
    let ratio = |p: &[(f64, f64)], f: &dyn Fn(Vec<f64>) -> f64| {
        f(p.iter().map(|p| p.0).collect()) / f(p.iter().map(|p| p.1).collect())
    };
    Some(Scores {
        r_hour: correlation(&hours),
        r_day: correlation(&days),
        r_month: correlation(&months),
        mae: hours.iter().map(|(s, o)| (s - o).abs()).sum::<f64>() / sum(&hours).1,
        spread: ratio(&hours, &|v| standard_deviation(&v)),
        ramp99: ratio(&ramps, &|v| quantile(v, 0.99)),
        high99: ratio(&hours, &|v| quantile(v, 0.99)),
    })
}

/// Mean capacity of every year from the capacities at the end of the years: (wind, pv), MW.
fn mean_capacity(path: &str) -> Result<BTreeMap<i64, [f64; 2]>, String> {
    let text = read_text(path)?;
    let mut lines = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let header: Vec<&str> = lines
        .next()
        .ok_or("empty capacity table")?
        .split(',')
        .collect();
    let at = |name: &str| {
        header
            .iter()
            .position(|h| h.trim() == name)
            .ok_or(format!("{path}: no column {name}"))
    };
    let (cy, cw, cp) = (at("year")?, at("wind_mw")?, at("pv_mw")?);
    let mut end = BTreeMap::new();
    for line in lines {
        let cells: Vec<&str> = line.split(',').map(str::trim).collect();
        let number = |c: usize| cells.get(c).and_then(|v| v.parse::<f64>().ok());
        if let (Some(y), Some(w), Some(p)) = (number(cy), number(cw), number(cp)) {
            end.insert(y as i64, [w, p]);
        }
    }
    Ok(end
        .iter()
        .filter_map(|(y, b)| {
            let a = end.get(&(y - 1))?;
            Some((*y, [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]))
        })
        .collect())
}

fn validate(package: &str, options: &Options) -> Result<(), String> {
    let layers = need(options, "params")?
        .split(',')
        .map(read_text)
        .collect::<Result<Vec<_>, _>>()?;
    let layers: Vec<&str> = layers.iter().map(String::as_str).collect();
    let model = PowerModel::new(PowerParams::from_layers(&layers)?);
    let periods: Vec<(i64, i64)> = options
        .0
        .get("periods")
        .map_or("2015-2017,2018-2019", String::as_str)
        .split(',')
        .map(|p| {
            let (a, b) = p.split_once('-')?;
            Some((a.parse().ok()?, b.parse().ok()?)).filter(|(a, b)| a <= b)
        })
        .collect::<Option<_>>()
        .ok_or("--periods expects Y0-Y1,Y0-Y1")?;
    let y0 = periods.iter().map(|p| p.0).min().ok_or("no period")?;
    let y1 = periods.iter().map(|p| p.1).max().ok_or("no period")?;
    let first = days_from_civil(y0, 1, 1);
    let days = (days_from_civil(y1 + 1, 1, 1) - first) as usize;

    let mut shapes = read_shapes(need(options, "shapes")?)?;
    let analogue_from: i64 = options.get("analogue-from", i64::MAX)?;
    if analogue_from < i64::MAX {
        let kept = days_from_civil(analogue_from, 1, 1) - shapes.date(0);
        shapes = shapes.first_days(kept.max(0) as usize);
    }
    let (units, weather) = package_weather(package, first, days)?;
    let energy = EnergyUnits::parse(&read_text(need(options, "energy")?)?, units)?;

    // One season of 92 days at a time, as the game runs it, with 1 MW of each.
    let calendar: Vec<SupplyDay> = (0..days as i64)
        .map(|d| SupplyDay {
            date: first + d,
            recorded: year_of(first + d) < analogue_from,
        })
        .collect();
    let clock = std::time::Instant::now();
    let mut supply = HourlySupply::default();
    for (days, weather) in calendar.chunks(92).zip(weather.chunks(92 * units)) {
        let season = model.supply(&SupplyInput {
            units: &energy,
            shapes: &shapes,
            wind_capacity_mw: 1.0,
            pv_capacity_mw: 1.0,
            days,
            weather,
        })?;
        supply.wind_mw.extend(season.wind_mw);
        supply.pv_mw.extend(season.pv_mw);
    }
    let seasons = days.div_ceil(92);
    println!(
        "{} units, {:.1} ms per season of 92 days",
        energy.unit.len(),
        clock.elapsed().as_secs_f64() * 1e3 / seasons as f64
    );

    let offset = shapes.meta().utc_offset_h as i64;
    let observed = read_observed(
        need(options, "observed")?,
        [need(options, "wind-column")?, need(options, "pv-column")?],
        first,
        days * HOURS,
        offset,
    )?;
    let capacity = options
        .0
        .get("capacity")
        .map(|p| mean_capacity(p))
        .transpose()?;
    let hour_date = |h: usize| first + (h / HOURS) as i64;
    let year: Vec<i64> = (0..days * HOURS).map(|h| year_of(hour_date(h))).collect();
    let month: Vec<i64> = (0..days * HOURS)
        .map(|h| {
            let (y, m, _) = upstream_sim::weather::calendar::civil_from_days(hour_date(h));
            y * 12 + m
        })
        .collect();
    println!("series period      r_hour r_day r_month   MAE spread ramp99 high99 mean_cf");
    let mut scaled = Vec::new();
    for (k, (name, mut sim)) in [("wind", supply.wind_mw), ("pv", supply.pv_mw)]
        .into_iter()
        .enumerate()
    {
        let raw = sim.clone();
        let obs = &observed[k];
        let factor = scale_to_years(&mut sim, obs, &year);
        for (a, b) in &periods {
            let from = (days_from_civil(*a, 1, 1) - first) as usize * HOURS;
            let to = (days_from_civil(b + 1, 1, 1) - first) as usize * HOURS;
            let Some(s) = score(&sim[from..to], &obs[from..to], &month[from..to]) else {
                println!("{name:6} {a}-{b}: no record");
                continue;
            };
            println!(
                "{name:6} {a}-{b}  {:6.3} {:5.3} {:7.3} {:5.3} {:6.3} {:6.3} {:6.3} {:7.3}",
                s.r_hour,
                s.r_day,
                s.r_month,
                s.mae,
                s.spread,
                s.ramp99,
                s.high99,
                raw[from..to].iter().sum::<f64>() / (to - from) as f64
            );
        }
        if let Some(capacity) = &capacity {
            for (y, f) in &factor {
                if let Some(mw) = capacity.get(y) {
                    println!(
                        "  {name} {y}: recorded over modelled {:.3} at {:.0} MW",
                        f / mw[k],
                        mw[k]
                    );
                }
            }
        }
        scaled.push(sim);
    }
    if let Some(path) = options.0.get("out") {
        let mut text = String::from("date,hour,wind_model,wind_record,pv_model,pv_record\n");
        for h in 0..days * HOURS {
            text += &format!(
                "{},{},{:.1},{:.1},{:.1},{:.1}\n",
                format_date(hour_date(h)),
                h % HOURS,
                scaled[0][h],
                observed[0][h],
                scaled[1][h],
                observed[1][h]
            );
        }
        fs::write(path, text).map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_perfect_series_scores_one_after_the_yearly_scaling() {
        let hours = 4 * HOURS;
        let obs: Vec<f64> = (0..hours)
            .map(|h| match h {
                5 => f64::NAN,
                _ => 10.0 + (h as f64 * 0.7).sin() * (1.0 + h as f64 / 50.0),
            })
            .collect();
        let year: Vec<i64> = (0..hours).map(|h| if h < 48 { 1 } else { 2 }).collect();
        let mut sim: Vec<f64> = obs
            .iter()
            .zip(&year)
            .map(|(o, y)| {
                if o.is_nan() {
                    3.0
                } else {
                    o / (*y as f64 * 5.0)
                }
            })
            .collect();
        let factor = scale_to_years(&mut sim, &obs, &year);
        assert!((factor[&1] - 5.0).abs() < 1e-9 && (factor[&2] - 10.0).abs() < 1e-9);
        let s = score(&sim, &obs, &year).unwrap();
        for v in [s.r_hour, s.r_day, s.r_month, s.spread, s.ramp99, s.high99] {
            assert!((v - 1.0).abs() < 1e-6, "{s:?}");
        }
        assert!(s.mae < 1e-9);
        assert_eq!(score(&sim, &vec![f64::NAN; hours], &year), None);
    }

    /// The record's time stamps are UTC; local hour 0 of a day at UTC+1 is 23 UTC of the day before.
    #[test]
    fn record_is_read_in_local_hours() {
        let path = std::env::temp_dir().join(format!("power-record-{}.csv", std::process::id()));
        fs::write(
            &path,
            "utc,other,w,p\n2015-01-01T22:00:00Z,9,1,2\n2015-01-01T23:00:00Z,9,3,\n2015-01-02T00:00:00Z,9,5,6\n",
        )
        .unwrap();
        let first = parse_date("2015-01-02").unwrap();
        let read = read_observed(path.to_str().unwrap(), ["w", "p"], first, 24, 1);
        fs::remove_file(&path).unwrap();
        let [w, p] = read.unwrap();
        assert_eq!(w[..2], [3.0, 5.0]);
        assert!(p[0].is_nan() && w[2].is_nan());
        assert_eq!(p[1], 6.0);
    }
}
