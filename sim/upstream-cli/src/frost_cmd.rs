//! `upstream-cli frost validate dwd|era5 ...`: checks of the frozen-ground index (CFGI) against
//! soil temperature data. The metric logic is in `upstream_sim::frost_validation`; the
//! data conversion (downloads, daily means) is done by the Python scripts
//! `pipeline/dwd_soil_download.py` and `pipeline/export_soil_temperature.py`. See
//! `docs/modules/soil-frost.md`, section "Validation against soil temperature".
//!
//! - `frost validate dwd --stations DIR [--cutoff C --scale S --decay A]`: the index driven by
//!   the air temperature and snow depth of DWD stations, scored against measured soil
//!   temperature below 0 degC at 5, 10 and 20 cm.
//! - `frost validate era5 --series PREFIX --units DIR --reanalysis DIR --soil DIR
//!   [--cutoff C --scale S --decay A]`: the model's frozen fraction per unit (series file
//!   written by `upstream-cli basin ... --frost-units PREFIX`) against ERA5-Land soil
//!   temperature of the nodes that cover each unit.
//!
//! A frost index above `cutoff` degrees C days counts as frozen (default 69.5, the middle of
//! the 56 to 83 band, that is a frozen fraction of 0.5). `--scale S` multiplies the snow depth
//! in the insulation term (the density of the model's snow is then 250 / S kg/m3) and `--decay A`
//! replaces the daily decay; they define the "proposed" row next to the default constants.
//! Both commands finish with a grid search of cut-off, insulation scale and decay.

use std::{collections::BTreeMap, fs};

use upstream_sim::forcing;
use upstream_sim::frost_validation::{
    self as fv, Contingency, CutoffHistogram, ERA5_LAYER_MID_CM, cutoff_grid,
};
use upstream_sim::land::FrostParams;

use crate::forcing_cmd::{days_from_civil, read_u32_index};
use crate::{Options, read_csv};

/// Snow insulation scales tried (multiplier of the snow depth in the insulation term).
const SCALES: [f64; 5] = [0.25, 0.5, 1.0, 2.0, 4.0];
/// Daily decays tried.
const DECAYS: [f64; 6] = [0.94, 0.95, 0.96, 0.97, 0.98, 0.99];
/// Default cut-off: the middle of the 56 to 83 band, degrees C days.
const DEFAULT_CUTOFF: f64 = 69.5;
/// Scored days need this many consecutive days of complete forcing before them.
const RUN_DAYS: usize = 20;

pub fn run(sub: &str, rest: &[String]) -> Result<(), String> {
    match (sub, rest.first().map(String::as_str)) {
        ("validate", Some("dwd")) => validate_dwd(&Options::parse(&rest[1..])?),
        ("validate", Some("era5")) => validate_era5(&Options::parse(&rest[1..])?),
        _ => Err("usage: upstream-cli frost validate dwd|era5 [options] (see frost_cmd.rs)".into()),
    }
}

/// Index of the grid cell with the given scale and decay in the combination tables.
fn combo(scale: usize, decay: usize) -> usize {
    scale * DECAYS.len() + decay
}

fn combos() -> usize {
    SCALES.len() * DECAYS.len()
}

fn fmt(v: f64) -> String {
    if v.is_nan() {
        "-".into()
    } else {
        format!("{v:.3}")
    }
}

fn row(label: &str, t: &Contingency) -> String {
    format!(
        "| {label} | {} | {} | {} | {} | {} | {} |",
        t.total(),
        t.observed_frozen(),
        fmt(t.hit_rate()),
        fmt(t.false_alarm_rate()),
        fmt(t.false_alarm_ratio()),
        fmt(t.heidke())
    )
}

const HEADER: &str = "| | days | obs frozen | hit rate | false alarm rate | false alarm ratio | HSS |\n|---|---|---|---|---|---|---|";

/// Best (objective, scale, decay, cut-off index) of a table `objective(combo, cutoff)`.
fn best_of(objective: impl Fn(usize, usize) -> f64) -> (f64, usize, usize, usize) {
    let mut best = (f64::NEG_INFINITY, 0, 0, 0);
    for s in 0..SCALES.len() {
        for d in 0..DECAYS.len() {
            for k in 0..cutoff_grid().len() {
                let v = objective(combo(s, d), k);
                if v.is_finite() && v > best.0 {
                    best = (v, s, d, k);
                }
            }
        }
    }
    best
}

fn describe(best: (f64, usize, usize, usize)) -> String {
    format!(
        "cut-off {:.0}, insulation scale {} (snow density {:.0} kg/m3 on model snow), decay {}",
        cutoff_grid()[best.3],
        SCALES[best.1],
        250.0 / SCALES[best.1],
        DECAYS[best.2]
    )
}

fn proposed(options: &Options) -> Result<Option<(f64, f64, f64)>, String> {
    Ok(match options.0.get("cutoff") {
        None => None,
        Some(_) => Some((
            options.get("cutoff", DEFAULT_CUTOFF)?,
            options.get("scale", 1.0)?,
            options.get("decay", 0.97)?,
        )),
    })
}

fn column(rows: &[BTreeMap<String, String>], name: &str) -> Vec<f64> {
    rows.iter()
        .map(|r| {
            r.get(name)
                .and_then(|v| v.trim().parse::<f64>().ok())
                .unwrap_or(f64::NAN)
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// DWD stations
// ---------------------------------------------------------------------------------------------

struct Station {
    id: String,
    name: String,
    elevation_m: f64,
    dates: Vec<String>,
    day_number: Vec<i64>,
    tmk: Vec<f64>,
    snow_cm: Vec<f64>,
    /// Soil temperature at 5, 10 and 20 cm.
    soil: [Vec<f64>; 3],
}

const DEPTHS_CM: [u32; 3] = [5, 10, 20];

fn read_stations(dir: &str) -> Result<Vec<Station>, String> {
    let list = read_csv(&format!("{dir}/stations.csv"))?;
    let mut out = Vec::new();
    for entry in &list {
        let id = entry.get("id").cloned().unwrap_or_default();
        let Ok(rows) = read_csv(&format!("{dir}/{id}.csv")) else {
            continue;
        };
        let dates: Vec<String> = rows.iter().map(|r| r["date"].clone()).collect();
        let day_number = dates
            .iter()
            .map(|d| {
                let (y, m, dd) = fv::parse_date(d).ok_or("bad date")?;
                Ok(days_from_civil(i64::from(y), i64::from(m), i64::from(dd)))
            })
            .collect::<Result<Vec<_>, String>>()?;
        out.push(Station {
            name: entry.get("name").cloned().unwrap_or_default(),
            elevation_m: entry
                .get("elevation_m")
                .and_then(|v| v.parse().ok())
                .unwrap_or(f64::NAN),
            dates,
            day_number,
            tmk: column(&rows, "tmk"),
            snow_cm: column(&rows, "sh"),
            soil: [
                column(&rows, "te005"),
                column(&rows, "te010"),
                column(&rows, "te020"),
            ],
            id,
        });
    }
    Ok(out)
}

/// Index of a station for one scale and decay; resets at gaps. Returns the index and whether
/// the forcing of the previous `RUN_DAYS` days was complete and consecutive.
fn station_index(st: &Station, scale: f64, decay: f64) -> (Vec<f64>, Vec<bool>) {
    let params = FrostParams {
        decay,
        ..FrostParams::default()
    };
    let (mut index, mut run) = (0.0, 0usize);
    let mut values = Vec::with_capacity(st.dates.len());
    let mut complete = Vec::with_capacity(st.dates.len());
    for k in 0..st.dates.len() {
        let consecutive = k > 0 && st.day_number[k] == st.day_number[k - 1] + 1;
        let known = st.tmk[k].is_finite() && st.snow_cm[k].is_finite();
        if !known || !consecutive {
            index = 0.0;
            run = 0;
        }
        if known {
            index = params.advance(
                index,
                st.tmk[k],
                st.snow_cm[k].max(0.0) * scale * params.snow_density / 100.0,
            );
            run += 1;
        }
        values.push(index);
        complete.push(known && run >= RUN_DAYS);
    }
    (values, complete)
}

fn validate_dwd(options: &Options) -> Result<(), String> {
    let dir = options
        .0
        .get("stations")
        .ok_or("frost validate dwd needs --stations DIR")?;
    let stations = read_stations(dir)?;
    let cutoffs = cutoff_grid();
    println!("# Frost index against DWD soil temperature\n");
    println!(
        "Index driven by the daily mean air temperature and the snow depth of the station; observed frozen = daily mean soil temperature below 0 degC at the depth; scored on November to March days after at least {RUN_DAYS} days of complete forcing. Default cut-off {DEFAULT_CUTOFF} (frozen fraction 0.5).\n"
    );

    // Histograms per station, depth and combination.
    let mut histograms: Vec<Vec<Vec<CutoffHistogram>>> = Vec::new();
    let mut default_index: Vec<(Vec<f64>, Vec<bool>)> = Vec::new();
    for st in &stations {
        let mut per_combo = Vec::with_capacity(combos());
        for (si, &s) in SCALES.iter().enumerate() {
            for (di, &d) in DECAYS.iter().enumerate() {
                let (index, complete) = station_index(st, s, d);
                let mut per_depth = vec![CutoffHistogram::default(); DEPTHS_CM.len()];
                for k in 0..index.len() {
                    if !(complete[k] && fv::in_scoring_season(&st.dates[k])) {
                        continue;
                    }
                    for (h, soil) in per_depth.iter_mut().zip(&st.soil) {
                        if soil[k].is_finite() {
                            h.add(index[k], soil[k] < 0.0);
                        }
                    }
                }
                per_combo.push(per_depth);
                if si == 2 && di == 3 {
                    default_index.push((index, complete));
                }
            }
        }
        histograms.push(per_combo);
    }
    let default_combo = combo(2, 3);
    let default_k = cutoffs
        .iter()
        .position(|&c| (c - 70.0).abs() < 1e-9)
        .unwrap();

    // Default constants: direct scoring at 69.5 (and the band edges) per station and depth.
    println!("## Default constants (cut-off {DEFAULT_CUTOFF})\n");
    println!("{HEADER}");
    let mut pooled = vec![Contingency::default(); DEPTHS_CM.len()];
    let mut edges: Vec<[Contingency; 3]> = vec![Default::default(); DEPTHS_CM.len()];
    for (st, (index, complete)) in stations.iter().zip(&default_index) {
        for (di, depth) in DEPTHS_CM.iter().enumerate() {
            let mut t = Contingency::default();
            for k in 0..index.len() {
                if complete[k] && fv::in_scoring_season(&st.dates[k]) && st.soil[di][k].is_finite()
                {
                    let observed = st.soil[di][k] < 0.0;
                    t.add(observed, index[k] > DEFAULT_CUTOFF);
                    for (e, c) in [56.0, DEFAULT_CUTOFF, 83.0].iter().enumerate() {
                        edges[di][e].add(observed, index[k] > *c);
                    }
                }
            }
            if t.total() > 0 {
                println!(
                    "{}",
                    row(
                        &format!(
                            "{} {} ({:.0} m) {} cm",
                            st.id, st.name, st.elevation_m, depth
                        ),
                        &t
                    )
                );
            }
            pooled[di].merge(&t);
        }
    }
    for (di, depth) in DEPTHS_CM.iter().enumerate() {
        println!(
            "{}",
            row(&format!("**all stations {depth} cm**"), &pooled[di])
        );
    }
    println!(
        "\nPooled over stations by cut-off of the frozen band (56 = fraction above 0, 69.5 = 0.5, 83 = 1):\n"
    );
    println!("| depth | cut-off | hit rate | false alarm rate | HSS |\n|---|---|---|---|---|");
    for (di, depth) in DEPTHS_CM.iter().enumerate() {
        for (e, c) in [56.0, DEFAULT_CUTOFF, 83.0].iter().enumerate() {
            let t = &edges[di][e];
            println!(
                "| {depth} cm | {c} | {} | {} | {} |",
                fmt(t.hit_rate()),
                fmt(t.false_alarm_rate()),
                fmt(t.heidke())
            );
        }
    }

    // Winter statistics against the 5 cm soil temperature.
    println!("\n## Frozen days per winter, onset and thaw (5 cm, default constants)\n");
    println!(
        "Winters October to April with at least 150 scored days; onset and thaw are the first and last day of a spell of 3 frozen days, in days; difference = model minus observation over winters in which both have a spell.\n"
    );
    println!(
        "| station | winters | obs frozen days | model frozen days | correlation of winter counts | onset diff (d) | thaw diff (d) |\n|---|---|---|---|---|---|---|"
    );
    for (st, (index, complete)) in stations.iter().zip(&default_index) {
        let obs: Vec<Option<bool>> = (0..index.len())
            .map(|k| (complete[k] && st.soil[0][k].is_finite()).then(|| st.soil[0][k] < 0.0))
            .collect();
        let model: Vec<Option<bool>> = (0..index.len())
            .map(|k| obs[k].map(|_| index[k] > DEFAULT_CUTOFF))
            .collect();
        print_winter_row(&st.id, &st.dates, &obs, &model);
    }

    if let Some((cutoff, scale, decay)) = proposed(options)? {
        println!(
            "\nSame with the proposed constants (cut-off {cutoff}, scale {scale}, decay {decay}):\n"
        );
        println!(
            "| station | winters | obs frozen days | model frozen days | correlation of winter counts | onset diff (d) | thaw diff (d) |\n|---|---|---|---|---|---|---|"
        );
        for st in &stations {
            let (index, complete) = station_index(st, scale, decay);
            let obs: Vec<Option<bool>> = (0..index.len())
                .map(|k| (complete[k] && st.soil[0][k].is_finite()).then(|| st.soil[0][k] < 0.0))
                .collect();
            let model: Vec<Option<bool>> = (0..index.len())
                .map(|k| obs[k].map(|_| index[k] > cutoff))
                .collect();
            print_winter_row(&st.id, &st.dates, &obs, &model);
        }
    }

    // Constants: grid search, pooled and leave-one-station-out.
    println!("\n## Constants\n");
    let pooled_hist = |exclude: Option<usize>, c: usize, depth: usize| {
        let mut h = CutoffHistogram::default();
        for (s, per_combo) in histograms.iter().enumerate() {
            if exclude != Some(s) {
                h.merge(&per_combo[c][depth]);
            }
        }
        h
    };
    let objective = |exclude: Option<usize>| {
        let hist: Vec<Vec<CutoffHistogram>> = (0..combos())
            .map(|c| {
                (0..DEPTHS_CM.len())
                    .map(|d| pooled_hist(exclude, c, d))
                    .collect()
            })
            .collect();
        move |c: usize, k: usize| {
            let v: Vec<f64> = (0..DEPTHS_CM.len())
                .map(|d| hist[c][d].table(k).heidke())
                .collect();
            v.iter().sum::<f64>() / v.len() as f64
        }
    };
    let all = objective(None);
    let best = best_of(&all);
    let default_score = all(default_combo, default_k);
    println!(
        "Objective: mean over 5, 10 and 20 cm of the pooled Heidke skill score. Defaults (cut-off 70 on the grid, scale 1, decay 0.97): {}. Best: {} with {}.\n",
        fmt(default_score),
        fmt(best.0),
        describe(best)
    );
    let thresholds_only = best_of(|c, k| {
        if c == default_combo {
            all(c, k)
        } else {
            f64::NAN
        }
    });
    println!(
        "Best with the literature decay and snow insulation kept (thresholds only): {} with {}.\n",
        fmt(thresholds_only.0),
        describe(thresholds_only)
    );
    println!(
        "| depth | HSS default (cut-off 70) | HSS best | hit rate best | false alarm rate best |\n|---|---|---|---|---|"
    );
    for (di, depth) in DEPTHS_CM.iter().enumerate() {
        let d = pooled_hist(None, default_combo, di).table(default_k);
        let b = pooled_hist(None, combo(best.1, best.2), di).table(best.3);
        println!(
            "| {depth} cm | {} | {} | {} | {} |",
            fmt(d.heidke()),
            fmt(b.heidke()),
            fmt(b.hit_rate()),
            fmt(b.false_alarm_rate())
        );
    }
    println!("\nHSS pooled over depths by cut-off (default scale and decay):\n");
    println!(
        "| cut-off | {} |\n|---|{}|",
        cutoffs
            .iter()
            .step_by(3)
            .map(|c| format!("{c:.0}"))
            .collect::<Vec<_>>()
            .join(" | "),
        vec!["---"; cutoffs.iter().step_by(3).count()].join("|")
    );
    println!(
        "| HSS | {} |",
        (0..cutoffs.len())
            .step_by(3)
            .map(|k| fmt(all(default_combo, k)))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    println!(
        "\nLeave-one-station-out (fit on the other stations, score the held-out one, mean over depths; default row = default constants at cut-off 70):\n"
    );
    println!(
        "| held-out station | chosen constants | HSS fitted | HSS default |\n|---|---|---|---|"
    );
    let (mut fitted_sum, mut default_sum, mut n) = (0.0, 0.0, 0.0);
    for (s, st) in stations.iter().enumerate() {
        let train = objective(Some(s));
        let chosen = best_of(&train);
        let score = |c: usize, k: usize| {
            let v: Vec<f64> = (0..DEPTHS_CM.len())
                .map(|d| histograms[s][c][d].table(k).heidke())
                .filter(|v| v.is_finite())
                .collect();
            if v.is_empty() {
                f64::NAN
            } else {
                v.iter().sum::<f64>() / v.len() as f64
            }
        };
        let (f, d) = (
            score(combo(chosen.1, chosen.2), chosen.3),
            score(default_combo, default_k),
        );
        if f.is_finite() && d.is_finite() {
            fitted_sum += f;
            default_sum += d;
            n += 1.0;
        }
        println!(
            "| {} {} | {} | {} | {} |",
            st.id,
            st.name,
            describe(chosen),
            fmt(f),
            fmt(d)
        );
    }
    println!(
        "| **mean** | | {} | {} |",
        fmt(fitted_sum / n),
        fmt(default_sum / n)
    );

    if let Some((cutoff, scale, decay)) = proposed(options)? {
        println!("\n## Proposed constants (cut-off {cutoff}, scale {scale}, decay {decay})\n");
        println!("{HEADER}");
        for (di, depth) in DEPTHS_CM.iter().enumerate() {
            let mut t = Contingency::default();
            for st in &stations {
                let (index, complete) = station_index(st, scale, decay);
                for k in 0..index.len() {
                    if complete[k]
                        && fv::in_scoring_season(&st.dates[k])
                        && st.soil[di][k].is_finite()
                    {
                        t.add(st.soil[di][k] < 0.0, index[k] > cutoff);
                    }
                }
            }
            println!("{}", row(&format!("all stations {depth} cm"), &t));
        }
    }
    Ok(())
}

/// One row of the winter table: counts, correlation, onset and thaw differences.
fn print_winter_row(label: &str, dates: &[String], obs: &[Option<bool>], model: &[Option<bool>]) {
    let (a, b) = (
        fv::winter_stats(dates, obs, 150, 3),
        fv::winter_stats(dates, model, 150, 3),
    );
    let both: Vec<(&fv::WinterStats, &fv::WinterStats)> = a
        .iter()
        .filter_map(|x| b.iter().find(|y| y.winter == x.winter).map(|y| (x, y)))
        .collect();
    if both.is_empty() {
        return;
    }
    let mean = |v: Vec<f64>| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let obs_days: Vec<f64> = both.iter().map(|(x, _)| f64::from(x.frozen_days)).collect();
    let model_days: Vec<f64> = both.iter().map(|(_, y)| f64::from(y.frozen_days)).collect();
    let diff = |f: fn(&fv::WinterStats) -> Option<i64>| {
        let v: Vec<f64> = both
            .iter()
            .filter_map(|(x, y)| Some((f(y)? - f(x)?) as f64))
            .collect();
        if v.is_empty() { f64::NAN } else { mean(v) }
    };
    println!(
        "| {label} | {} | {:.1} | {:.1} | {} | {} | {} |",
        both.len(),
        mean(obs_days.clone()),
        mean(model_days.clone()),
        fmt(fv::correlation(&obs_days, &model_days)),
        fmt_days(diff(|w| w.onset)),
        fmt_days(diff(|w| w.thaw)),
    );
}

fn fmt_days(v: f64) -> String {
    if v.is_nan() {
        "-".into()
    } else {
        format!("{v:+.1}")
    }
}

// ---------------------------------------------------------------------------------------------
// ERA5-Land against the model series
// ---------------------------------------------------------------------------------------------

/// Series written by `basin --frost-units`: day-major, variable, unit.
struct UnitSeries {
    dates: Vec<String>,
    units: usize,
    data: Vec<f32>,
}

const VAR_TEMPERATURE: usize = 0;
const VAR_SWE: usize = 1;
const VAR_INDEX: usize = 2;
const VAR_FRACTION: usize = 3;

impl UnitSeries {
    fn read(prefix: &str) -> Result<Self, String> {
        let header: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(format!("{prefix}.json"))
                .map_err(|e| format!("{prefix}.json: {e}"))?,
        )
        .map_err(|e| e.to_string())?;
        let dates: Vec<String> = header["dates"]
            .as_array()
            .ok_or("series json: dates")?
            .iter()
            .map(|d| d.as_str().unwrap_or("").to_string())
            .collect();
        let units = header["units"].as_u64().ok_or("series json: units")? as usize;
        let data = crate::read_f32(&format!("{prefix}.bin"))?;
        if data.len() != dates.len() * 4 * units {
            return Err("series file has the wrong size".into());
        }
        Ok(Self { dates, units, data })
    }

    fn at(&self, day: usize, var: usize, unit: usize) -> f64 {
        f64::from(self.data[(day * 4 + var) * self.units + unit])
    }
}

/// ERA5-Land daily soil rows of one node aligned to `dates`: stl1..stl4 (degC) and snow depth (m).
fn read_node(dir: &str, name: &str, dates: &[String]) -> Result<Vec<[f64; 5]>, String> {
    let rows = read_csv(&format!("{dir}/{name}.csv"))?;
    let by_date: BTreeMap<&str, usize> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| (r["date"].as_str(), i))
        .collect();
    let columns: Vec<Vec<f64>> = ["stl1", "stl2", "stl3", "stl4", "sde"]
        .iter()
        .map(|c| column(&rows, c))
        .collect();
    Ok(dates
        .iter()
        .map(|d| match by_date.get(d.as_str()) {
            Some(&i) => [
                columns[0][i],
                columns[1][i],
                columns[2][i],
                columns[3][i],
                columns[4][i],
            ],
            None => [f64::NAN; 5],
        })
        .collect())
}

fn validate_era5(options: &Options) -> Result<(), String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("frost validate era5 needs --{k}"))
    };
    let (series, units_dir, reanalysis, soil) = (
        need("series")?,
        need("units")?,
        need("reanalysis")?,
        need("soil")?,
    );
    let series = UnitSeries::read(&series)?;
    let units = series.units;
    let area: Vec<f64> = read_csv(&format!("{units_dir}/units.csv"))?
        .iter()
        .map(|r| crate::field(r, "area_km2"))
        .collect::<Result<_, _>>()?;
    let total_area: f64 = area.iter().sum();
    let labels: Vec<usize> = read_u32_index(&format!("{units_dir}/labels.bin"))?
        .into_iter()
        .map(|l| l.unwrap_or(usize::MAX))
        .collect();
    let header: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(format!("{reanalysis}/era5land.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let names: Vec<String> = header["nodes"]
        .as_array()
        .ok_or("era5land.json: nodes")?
        .iter()
        .map(|n| n["name"].as_str().unwrap_or("").to_string())
        .collect();
    let node_index = read_u32_index(&format!("{reanalysis}/index.bin"))?;
    let weights = forcing::unit_weights(&labels, &node_index, units);
    let mut used = vec![false; names.len()];
    for w in &weights {
        for &(n, _) in w {
            used[n] = true;
        }
    }
    let mut nodes: Vec<Option<Vec<[f64; 5]>>> = Vec::new();
    for (n, name) in names.iter().enumerate() {
        nodes.push(if used[n] {
            Some(read_node(&soil, name, &series.dates)?)
        } else {
            None
        });
    }
    let days = series.dates.len();
    let scoring: Vec<bool> = series
        .dates
        .iter()
        .map(|d| fv::in_scoring_season(d))
        .collect();

    // ERA5-Land state per unit and day: share of the unit frozen at layer 1 and 2, frost
    // depth (cm) and snow depth (m); NaN when a node lacks the day.
    let mut share = vec![vec![f64::NAN; days * units]; 2];
    let mut depth = vec![f64::NAN; days * units];
    let mut snow_depth = vec![f64::NAN; days * units];
    for u in 0..units {
        for k in 0..days {
            let (mut s1, mut s2, mut dp, mut sd) = (0.0, 0.0, 0.0, 0.0);
            let mut ok = !weights[u].is_empty();
            for &(n, w) in &weights[u] {
                let Some(node) = nodes[n].as_ref() else {
                    ok = false;
                    break;
                };
                let v = node[k];
                if v.iter().any(|x| x.is_nan()) {
                    ok = false;
                    break;
                }
                s1 += w * f64::from(u8::from(v[0] < 0.0));
                s2 += w * f64::from(u8::from(v[1] < 0.0));
                dp += w * fv::frost_depth_cm(&ERA5_LAYER_MID_CM, &v[..4]);
                sd += w * v[4];
            }
            if ok {
                share[0][k * units + u] = s1;
                share[1][k * units + u] = s2;
                depth[k * units + u] = dp;
                snow_depth[k * units + u] = sd;
            }
        }
    }
    println!("# Frost index against ERA5-Land soil temperature\n");
    println!(
        "{units} units, {days} days ({} to {}); a unit is frozen in ERA5-Land when at least half of its area, by node weight, has soil temperature below 0 degC in layer 1 (0-7 cm) or layer 2 (7-28 cm). Scored on November to March days. Default cut-off {DEFAULT_CUTOFF} (frozen fraction 0.5).\n",
        series.dates.first().map_or("", String::as_str),
        series.dates.last().map_or("", String::as_str)
    );

    // Sanity check: recompute the default index from temperature and SWE.
    let params = FrostParams::default();
    let mut max_diff = 0.0f64;
    for u in 0..units {
        let mut index = 0.0;
        for k in 0..days {
            index = params.advance(
                index,
                series.at(k, VAR_TEMPERATURE, u),
                series.at(k, VAR_SWE, u),
            );
            max_diff = max_diff.max((index - series.at(k, VAR_INDEX, u)).abs());
        }
    }
    println!(
        "Check: the index recomputed from the series' temperature and snow water equivalent differs from the model's by at most {max_diff:.2e} degrees C days (float32 storage).\n"
    );

    // Default scores.
    println!("## Default constants (cut-off {DEFAULT_CUTOFF})\n");
    println!("{HEADER}");
    let mut tables = [Contingency::default(), Contingency::default()];
    let mut edge: [[Contingency; 3]; 2] = Default::default();
    for u in 0..units {
        for k in (0..days).filter(|&k| scoring[k]) {
            for l in 0..2 {
                let s = share[l][k * units + u];
                if s.is_nan() {
                    continue;
                }
                let f = series.at(k, VAR_INDEX, u);
                tables[l].add(s >= 0.5, f > DEFAULT_CUTOFF);
                for (e, c) in [56.0, DEFAULT_CUTOFF, 83.0].iter().enumerate() {
                    edge[l][e].add(s >= 0.5, f > *c);
                }
            }
        }
    }
    println!(
        "{}",
        row("ERA5-Land layer 1 (0-7 cm) below 0 degC", &tables[0])
    );
    println!(
        "{}",
        row("ERA5-Land layer 2 (7-28 cm) below 0 degC", &tables[1])
    );
    println!("\nBy cut-off of the frozen band:\n");
    println!("| layer | cut-off | hit rate | false alarm rate | HSS |\n|---|---|---|---|---|");
    for (l, layer) in edge.iter().enumerate() {
        for (e, c) in [56.0, DEFAULT_CUTOFF, 83.0].iter().enumerate() {
            println!(
                "| {} | {c} | {} | {} | {} |",
                l + 1,
                fmt(layer[e].hit_rate()),
                fmt(layer[e].false_alarm_rate()),
                fmt(layer[e].heidke())
            );
        }
    }

    // Frost depth against the index.
    let (mut idx, mut dep) = (Vec::new(), Vec::new());
    let (mut frozen_depth, mut other_depth) = ((0.0, 0u64), (0.0, 0u64));
    for u in 0..units {
        for k in (0..days).filter(|&k| scoring[k]) {
            let d = depth[k * units + u];
            if d.is_nan() {
                continue;
            }
            let f = series.at(k, VAR_INDEX, u);
            idx.push(f);
            dep.push(d);
            let slot = if f > DEFAULT_CUTOFF {
                &mut frozen_depth
            } else {
                &mut other_depth
            };
            slot.0 += d;
            slot.1 += 1;
        }
    }
    let m = |s: (f64, u64)| if s.1 == 0 { f64::NAN } else { s.0 / s.1 as f64 };
    println!(
        "\nFrost depth (0 degC isotherm over the four layers): mean {:.1} cm on days with the index above {DEFAULT_CUTOFF} ({} unit-days), {:.1} cm on the other days ({} unit-days); correlation of index and frost depth over all scored unit-days {}.\n",
        m(frozen_depth),
        frozen_depth.1,
        m(other_depth),
        other_depth.1,
        fmt(fv::correlation(&idx, &dep))
    );

    // Snow density implied by the model's snow water equivalent and ERA5-Land snow depth.
    let (mut swe_sum, mut depth_sum) = (0.0, 0.0);
    for u in 0..units {
        for k in 0..days {
            let (swe, sd) = (series.at(k, VAR_SWE, u), snow_depth[k * units + u]);
            if swe > 10.0 && sd > 0.05 {
                swe_sum += swe;
                depth_sum += sd * 1000.0;
            }
        }
    }
    println!(
        "Snow: the model's snow water equivalent over the ERA5-Land snow depth gives a bulk density of {:.0} kg/m3 (days with at least 10 mm and 5 cm; the model's value is assumed 250 in the index).\n",
        1000.0 * swe_sum / depth_sum.max(1e-9)
    );

    // Basin-level winters: area-weighted mean fraction of the model, area-weighted share of ERA5-Land.
    let basin = |f: &dyn Fn(usize, usize) -> f64| -> Vec<f64> {
        (0..days)
            .map(|k| (0..units).map(|u| area[u] * f(k, u)).sum::<f64>() / total_area)
            .collect()
    };
    let model_phi = basin(&|k, u| series.at(k, VAR_FRACTION, u));
    let era_share = basin(&|k, u| share[0][k * units + u]);
    let valid: Vec<bool> = era_share.iter().map(|v| v.is_finite()).collect();
    let winter_sum = |v: &[f64]| -> BTreeMap<i32, (f64, u32)> {
        let mut m: BTreeMap<i32, (f64, u32)> = BTreeMap::new();
        for (k, &x) in v.iter().enumerate() {
            if let (Some(w), true) = (fv::winter_of(&series.dates[k]), valid[k]) {
                let e = m.entry(w).or_default();
                e.0 += x;
                e.1 += 1;
            }
        }
        m
    };
    let (model_w, era_w) = (winter_sum(&model_phi), winter_sum(&era_share));
    let winters: Vec<i32> = era_w
        .iter()
        .filter(|(_, v)| v.1 >= 150)
        .map(|(&w, _)| w)
        .collect();
    let obs_days: Vec<f64> = winters.iter().map(|w| era_w[w].0).collect();
    let model_days: Vec<f64> = winters.iter().map(|w| model_w[w].0).collect();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    println!("## Frozen days per winter, basin mean (October to April)\n");
    println!(
        "{} winters; frozen-day equivalents (sum of the basin-mean frozen fraction): ERA5-Land layer 1 {:.1}, model {:.1} per winter; correlation across winters {}.\n",
        winters.len(),
        mean(&obs_days),
        mean(&model_days),
        fmt(fv::correlation(&obs_days, &model_days))
    );
    let obs_b: Vec<Option<bool>> = (0..days)
        .map(|k| valid[k].then(|| era_share[k] >= 0.5))
        .collect();
    let mod_b: Vec<Option<bool>> = (0..days)
        .map(|k| valid[k].then(|| model_phi[k] >= 0.5))
        .collect();
    println!(
        "| | winters | ERA5 frozen days | model frozen days | correlation of winter counts | onset diff (d) | thaw diff (d) |\n|---|---|---|---|---|---|---|"
    );
    print_winter_row(
        "basin (frozen = mean fraction at least 0.5)",
        &series.dates,
        &obs_b,
        &mod_b,
    );

    if let Some((cutoff, scale, decay)) = proposed(options)? {
        // Model frozen on a day when units covering at least half of the basin exceed the cut-off.
        let p = FrostParams {
            decay,
            snow_density: 250.0 / scale,
            ..FrostParams::default()
        };
        let mut share_above = vec![0.0; days];
        for (u, unit_area) in area.iter().enumerate() {
            let mut index = 0.0;
            for (k, above) in share_above.iter_mut().enumerate() {
                index = p.advance(
                    index,
                    series.at(k, VAR_TEMPERATURE, u),
                    series.at(k, VAR_SWE, u),
                );
                if index > cutoff {
                    *above += unit_area / total_area;
                }
            }
        }
        let proposed_b: Vec<Option<bool>> = (0..days)
            .map(|k| valid[k].then(|| share_above[k] >= 0.5))
            .collect();
        print_winter_row(
            &format!("basin, proposed (cut-off {cutoff}, scale {scale}, decay {decay})"),
            &series.dates,
            &obs_b,
            &proposed_b,
        );
    }

    // Grid search on ERA5-Land layer 1.
    println!("\n## Constants\n");
    let mut hist = vec![CutoffHistogram::default(); combos()];
    for (si, &s) in SCALES.iter().enumerate() {
        for (di, &d) in DECAYS.iter().enumerate() {
            let p = FrostParams {
                decay: d,
                snow_density: 250.0 / s,
                ..FrostParams::default()
            };
            let h = &mut hist[combo(si, di)];
            for u in 0..units {
                let mut index = 0.0;
                for k in 0..days {
                    index = p.advance(
                        index,
                        series.at(k, VAR_TEMPERATURE, u),
                        series.at(k, VAR_SWE, u),
                    );
                    let sh = share[0][k * units + u];
                    if scoring[k] && !sh.is_nan() {
                        h.add(index, sh >= 0.5);
                    }
                }
            }
        }
    }
    let objective = |c: usize, k: usize| hist[c].table(k).heidke();
    let best = best_of(objective);
    let default_k = cutoff_grid()
        .iter()
        .position(|&c| (c - 70.0).abs() < 1e-9)
        .unwrap();
    println!(
        "Layer 1 (0-7 cm), all units pooled. HSS with the defaults (cut-off 70, scale 1, decay 0.97): {}. Best: {} with {}.\n",
        fmt(objective(combo(2, 3), default_k)),
        fmt(best.0),
        describe(best)
    );
    println!(
        "| cut-off | {} |\n|---|{}|",
        cutoff_grid()
            .iter()
            .step_by(3)
            .map(|c| format!("{c:.0}"))
            .collect::<Vec<_>>()
            .join(" | "),
        vec!["---"; cutoff_grid().iter().step_by(3).count()].join("|")
    );
    println!(
        "| HSS (scale 1, decay 0.97) | {} |",
        (0..cutoff_grid().len())
            .step_by(3)
            .map(|k| fmt(objective(combo(2, 3), k)))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let thresholds_only = best_of(|c, k| {
        if c == combo(2, 3) {
            objective(c, k)
        } else {
            f64::NAN
        }
    });
    println!(
        "\nBest with the literature decay and snow insulation kept (thresholds only): {} with {}.\n",
        fmt(thresholds_only.0),
        describe(thresholds_only)
    );
    println!("HSS by snow insulation scale (decay 0.97, cut-off of that scale's best):\n");
    println!(
        "| scale | snow density on model snow (kg/m3) | best cut-off | HSS |\n|---|---|---|---|"
    );
    for (si, &s) in SCALES.iter().enumerate() {
        let b = best_of(|c, k| {
            if c / DECAYS.len() == si && c % DECAYS.len() == 3 {
                objective(c, k)
            } else {
                f64::NAN
            }
        });
        println!(
            "| {s} | {:.0} | {:.0} | {} |",
            250.0 / s,
            cutoff_grid()[b.3],
            fmt(b.0)
        );
    }
    if let Some((cutoff, scale, decay)) = proposed(options)? {
        println!("\n## Proposed constants (cut-off {cutoff}, scale {scale}, decay {decay})\n");
        println!("{HEADER}");
        let p = FrostParams {
            decay,
            snow_density: 250.0 / scale,
            ..FrostParams::default()
        };
        let mut t = Contingency::default();
        for u in 0..units {
            let mut index = 0.0;
            for k in 0..days {
                index = p.advance(
                    index,
                    series.at(k, VAR_TEMPERATURE, u),
                    series.at(k, VAR_SWE, u),
                );
                let sh = share[0][k * units + u];
                if scoring[k] && !sh.is_nan() {
                    t.add(sh >= 0.5, index > cutoff);
                }
            }
        }
        println!("{}", row("ERA5-Land layer 1", &t));
    }
    Ok(())
}
