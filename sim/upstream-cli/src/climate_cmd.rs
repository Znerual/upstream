//! `climate` subcommands: patterns from CMIP6, global temperature table, perturbed forcing packages.
//!
//! - `upstream-cli climate patterns --data DIR --out FILE [--unit *] [--base 1985-2014]
//!   [--half-width 10] [--quantile 0.95] [--wet-mm 1.0]`: fits the pattern scaling coefficients
//!   (see `upstream_sim::pattern_fit`) from the converted CMIP6 data of
//!   `pipeline/export_climate_patterns.py` (`DIR/<model>/<scenario>/{dates.txt, daily.bin, gmt.txt,
//!   meta.json}`) and writes the pattern table (`patterns.csv`: multi-model mean and spread).
//! - `upstream-cli climate patterns-monthly --data DIR --daily FILE --out FILE [--base 1985-2014]
//!   [--half-width 10]`: the same fit for a larger ensemble of monthly model output
//!   (`DIR/<model>/<scenario>.csv` from `pipeline/cmip6_pangeo_monthly.py`); temperatures, humidity,
//!   total precipitation, radiation and wind come from it, the heavy/light split from the daily
//!   pattern table `--daily` (`PatternEnsemble::with_monthly`).
//! - `upstream-cli climate patterns-regional --data DIR --table FILE --out FILE [--regional-out FILE]
//!   [--base 1985-2014] [--half-width 10] [--balance driver|none] [--unit *]`: the same fit for
//!   regional climate model runs (`DIR/<driver>__<rcm>__<member>/<experiment>.csv`, experiments
//!   `historical` and `rcp*`, columns `year,month,gmt_k,tas_k,pr_kgm2s` from
//!   `pipeline/cordex_convert.py`, `gmt_k` the global mean temperature of the driving global model).
//!   The total precipitation sensitivity of the table `--table` (a patterns table with the global
//!   models) is replaced by the regional one (`PatternEnsemble::with_regional_precipitation`); all
//!   other quantities stay. `--regional-out` also writes the regional ensemble itself (precipitation
//!   and the mean temperature as `t_min` and `t_max`). With `--balance driver` (default) the
//!   regional runs of one driving model are averaged first, so that each driver counts once.
//! - `upstream-cli climate amoc --data DIR --out FILE`: the regional change for a collapse of the Atlantic
//!   circulation (see amoc_cmd.rs).
//! - `upstream-cli climate gmt --obs FILE --scenario FILE [--until YEAR] [--window N] [--first YEAR]`:
//!   the global temperature of the game: observed, FaIR and the spliced series, per year.
//! - `upstream-cli climate emissions --rcmip-emissions FILE --rcmip-forcing FILE --primap FILE --out DIR
//!   [--scenarios ssp126,ssp245,ssp370] [--country ISO3] [--fade-years 20] [--scale-years 3]
//!   [--primap-scenario HISTCR] [--category M.0.EL] [--reference-scenario ssp245]`: writes the baseline tables
//!   `DIR/world_<scenario>.csv`, `DIR/countries.csv` (every area from 1990, for the AI group shares) and,
//!   with `--country`, `DIR/country_<ISO3>.csv` from the raw
//!   downloads of `pipeline/emissions_download.py` (`upstream_sim::emissions_data`, splice rules in
//!   its module documentation).
//! - `upstream-cli climate check --obs FILE --scenarios a.csv,b.csv [--first 1850] [--last 2023] [--ecs K] [--config FILE]`: runs FaIR on the
//!   baseline tables and prints the fit to the observed temperature of
//!   1850 to 2023 (bias, RMSE, by period) and the warming of 2100 and of 2081 to 2100.
//! - `upstream-cli climate fit --obs FILE --co2 FILE --scenario world_ssp245.csv [--evals 4000] [--seeds 6]
//!   [--split 1989]`: fits the response parameters of FaIR (`upstream_sim::fair_fit`: ECS, ocean heat
//!   exchange, aerosol scale, CO2 sink scale) to the observed temperature of 1850 to 2023 and the CO2
//!   concentration with DDS; prints the `[climate_response]` block for `climate_game.toml`, the fit over
//!   the whole record and a hold-out (fit to 1850 to `--split`, test on the later years).
//!   `check --config regions/common/climate_game.toml` runs the fitted response (the check without it
//!   runs the central parameters).
//! - `upstream-cli climate perturb --forcing DIR --out DIR --pattern FILE (--delta-k K | --game-year Y
//!   --obs FILE --scenario FILE [--config FILE]) [--window N] [--basis observed|fair] [--limit-cc 0|1]`: writes a
//!   forcing package (same layout as `forcing`) in which every day carries the warming `dT`: constant `K`, or the
//!   difference between the game's global temperature in year `Y` and that of the day's historical year
//!   (`upstream_sim::climate_delta`). The game itself applies the delta when it reads a day and never
//!   writes such a package; this command is for experiments and for checking the model.
//!   Experiment options that select what the pattern changes: `--components LIST` (comma list of
//!   `temperature,precipitation,humidity,radiation,wind`; default all), `--humidity
//!   pattern|constant|fixed` (relative humidity follows the pattern, is held constant, or the vapour
//!   pressure is held fixed), `--flat-precipitation 1` (annual mean precipitation sensitivity in
//!   every month, no seasonal shift), `--solar-per-k F` and `--wind-per-k F` (uniform fractional
//!   change per K where the pattern has none), `--closure record|model` (light-day sensitivity closed
//!   on the heavy-day share of the record, default, or as fitted on the models), `--params FILE`
//!   (calibrated land parameters: keeps the true precipitation when snow turns into rain, see
//!   `climate_delta::Undercatch`).
//! - `upstream-cli climate pet --forcing DIR --latitude DEG --units FILE [--co2 PPM]`: monthly
//!   means of the FAO-56 Penman-Monteith reference evapotranspiration, temperature, vapour pressure
//!   deficit and radiation of a forcing package (area-weighted over the units of `units.csv`),
//!   to compare a perturbed package with its baseline.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use upstream_sim::climate_delta::{
    Components, GlobalWarming, HistoricalBasis, HumidityMode, PatternTable, Undercatch,
    UnitPerturbation, heavy_share_of_record, perturb_day,
};
use upstream_sim::fair::Params;
use upstream_sim::fair_fit::Response;
use upstream_sim::pattern_fit::{
    self, DailyBox, ModelPattern, ModelRun, PatternEnsemble, Quantity,
};
use upstream_sim::world_emissions::{
    ClimateEngine, EmissionsLedger, ScenarioTable, params_with_ecs,
};

use crate::{Options, read_f32};

pub fn run(sub: &str, rest: &[String]) -> Result<(), String> {
    let options = Options::parse(rest)?;
    match sub {
        "patterns" => patterns(&options),
        "patterns-monthly" => patterns_monthly(&options),
        "patterns-regional" => patterns_regional(&options),
        "gmt" => gmt(&options),
        "emissions" => emissions(&options),
        "check" => check(&options),
        "fit" => fit_command(&options),
        "perturb" => perturb(&options),
        "pet" => pet_table(&options),
        "amoc" => crate::amoc_cmd::run(&options),
        other => Err(format!("unknown climate subcommand {other:?}")),
    }
}

fn need<'a>(options: &'a Options, key: &str) -> Result<&'a String, String> {
    options
        .0
        .get(key)
        .ok_or_else(|| format!("climate needs --{key}"))
}

fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

// --- patterns --------------------------------------------------------------------------------

/// One converted model run: dates, box-mean daily fields and the daily global mean temperature.
struct Converted {
    days: DailyBox,
    /// Annual mean global temperature, K, years with at least 360 days.
    global_k: BTreeMap<i32, f64>,
}

fn read_converted(dir: &Path) -> Result<Converted, String> {
    let dates = read(&dir.join("dates.txt").to_string_lossy())?;
    let gmt = read(&dir.join("gmt.txt").to_string_lossy())?;
    let values = read_f32(&dir.join("daily.bin").to_string_lossy())?;
    let dates: Vec<&str> = dates.lines().collect();
    let gmt: Vec<f64> = gmt
        .lines()
        .map(|l| {
            l.trim()
                .parse::<f64>()
                .map_err(|_| format!("bad gmt value {l:?}"))
        })
        .collect::<Result<_, _>>()?;
    let n = dates.len();
    if n == 0 || gmt.len() != n || values.len() % (n * 4) != 0 {
        return Err(format!(
            "{}: sizes of dates, gmt and daily.bin disagree",
            dir.display()
        ));
    }
    let cells = values.len() / (n * 4);
    let mut days = DailyBox::default();
    let mut year_sum: BTreeMap<i32, (f64, usize)> = BTreeMap::new();
    for (d, date) in dates.iter().enumerate() {
        let year: i32 = date
            .get(0..4)
            .and_then(|v| v.parse().ok())
            .ok_or("bad date")?;
        let month: u8 = date
            .get(5..7)
            .and_then(|v| v.parse().ok())
            .ok_or("bad date")?;
        let mut acc = [0.0f64; 4];
        let mut count = 0usize;
        for c in 0..cells {
            let v: Vec<f64> = (0..4)
                .map(|k| f64::from(values[(d * cells + c) * 4 + k]))
                .collect();
            if v.iter().all(|x| x.is_finite() && x.abs() < 1e10) {
                for k in 0..4 {
                    acc[k] += v[k];
                }
                count += 1;
            }
        }
        if count == 0 {
            return Err(format!("{}: no valid cell on {date}", dir.display()));
        }
        let c = count as f64;
        // daily.bin variables: t_min [C], t_max [C], precipitation [mm/day], relative humidity [%].
        days.push(year, month, acc[0] / c, acc[1] / c, acc[3] / c, acc[2] / c);
        let e = year_sum.entry(year).or_default();
        e.0 += gmt[d];
        e.1 += 1;
    }
    let global_k = year_sum
        .into_iter()
        .filter(|(_, (_, n))| *n >= 360)
        .map(|(y, (s, n))| (y, s / n as f64))
        .collect();
    Ok(Converted { days, global_k })
}

fn concat(a: &Converted, b: &Converted) -> Converted {
    let mut days = a.days.clone();
    for i in 0..b.days.len() {
        days.push(
            b.days.year[i],
            b.days.month[i],
            b.days.t_min_c[i],
            b.days.t_max_c[i],
            b.days.relative_humidity_percent[i],
            b.days.precipitation_mm[i],
        );
    }
    let mut global_k = a.global_k.clone();
    global_k.extend(b.global_k.iter().map(|(&y, &v)| (y, v)));
    Converted { days, global_k }
}

fn patterns(options: &Options) -> Result<(), String> {
    let data = Path::new(need(options, "data")?);
    let out = need(options, "out")?;
    let unit = options.0.get("unit").map_or("*", String::as_str);
    let base = options.years("base", (1985, 2014))?;
    let half_width: i32 = options.get("half-width", 10)?;
    let quantile: f64 = options.get("quantile", 0.95)?;
    let wet_mm: f64 = options.get("wet-mm", 1.0)?;
    if Path::new(out).exists() {
        return Err(format!("{out} exists; refusing to overwrite"));
    }

    let mut models: Vec<String> = fs::read_dir(data)
        .map_err(|e| format!("{}: {e}", data.display()))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("historical").is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    models.sort();
    if models.is_empty() {
        return Err(format!(
            "no model with a historical run in {}",
            data.display()
        ));
    }
    let mut fitted: Vec<ModelPattern> = Vec::new();
    for model in &models {
        let hist = read_converted(&data.join(model).join("historical"))?;
        let thr = pattern_fit::heavy_threshold(&hist.days, base, wet_mm, quantile)
            .ok_or_else(|| format!("{model}: no wet days in the baseline"))?;
        let mut scenarios: Vec<String> = fs::read_dir(data.join(model))
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("ssp"))
            .collect();
        scenarios.sort();
        let mut runs = Vec::new();
        for (i, scenario) in scenarios.iter().enumerate() {
            let future = read_converted(&data.join(model).join(scenario))?;
            let joined = concat(&hist, &future);
            let fields = pattern_fit::monthly_fields(&joined.days, thr);
            runs.push(ModelRun {
                global_k: joined.global_k,
                fields,
                // History is counted once, in the first scenario run.
                fit_from: if i == 0 { 0 } else { 2015 },
            });
        }
        let p = pattern_fit::fit_model(&runs, base, half_width, thr)?;
        let annual = |q: Quantity| p.slope[q_index(q)].iter().sum::<f64>() / 12.0;
        println!(
            "{model}: {} scenarios, {} fitted years, warming range {:.2}..{:.2} K, P_heavy {:.1} mm; annual mean slopes: t_min {:.2}, t_max {:.2}, precipitation {:+.1} %/K, heavy {:+.1} %/K",
            scenarios.len(),
            p.years,
            p.warming_range_k.0,
            p.warming_range_k.1,
            p.heavy_threshold_mm,
            annual(Quantity::TMin),
            annual(Quantity::TMax),
            100.0 * annual(Quantity::Precipitation),
            100.0 * annual(Quantity::PrecipitationHeavy)
        );
        fitted.push(p);
    }
    let ensemble = PatternEnsemble::combine(&fitted).ok_or("no models fitted")?;
    print_ensemble(&ensemble);
    let mut table = BTreeMap::new();
    table.insert(unit.to_string(), ensemble);
    if let Some(parent) = Path::new(out).parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(out, pattern_fit::write_table(&table)).map_err(|e| e.to_string())?;
    println!("patterns written to {out}");
    Ok(())
}

/// Reads `DIR/<model>/<scenario>.csv` monthly records: `year,month,gmt_k,tasmin_k,tasmax_k,pr_kgm2s,
/// hurs_pct,rsds_wm2,sfcwind_ms` (empty = missing).
fn read_monthly(path: &Path) -> Result<Vec<pattern_fit::MonthlyRecord>, String> {
    let text = read(&path.to_string_lossy())?;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        if f.len() < 7 {
            return Err(format!("{}: line {} too short", path.display(), i + 1));
        }
        let num = |k: usize| f.get(k).and_then(|v| v.trim().parse::<f64>().ok());
        let (Some(y), Some(m)) = (num(0), num(1)) else {
            return Err(format!("{}: bad date on line {}", path.display(), i + 1));
        };
        // Runs of some models continue past 2100 with fewer variables: rows with a missing core
        // field (or later than 2100) are skipped.
        let (Some(g), Some(tn), Some(tx), Some(pr), Some(rh)) =
            (num(2), num(3), num(4), num(5), num(6))
        else {
            continue;
        };
        if y as i32 > 2100 {
            continue;
        }
        out.push(pattern_fit::MonthlyRecord {
            year: y as i32,
            month: m as u8,
            global_k: g,
            t_min_c: tn - 273.15,
            t_max_c: tx - 273.15,
            precipitation_mm: pr * 86400.0,
            relative_humidity_percent: rh,
            solar_radiation: num(7).unwrap_or(f64::NAN),
            wind: num(8).unwrap_or(f64::NAN),
        });
    }
    Ok(out)
}

fn patterns_monthly(options: &Options) -> Result<(), String> {
    let data = Path::new(need(options, "data")?);
    let out = need(options, "out")?;
    let daily = PatternTable::parse(&read(need(options, "daily")?)?)?;
    let unit = options.0.get("unit").map_or("*", String::as_str);
    let base = options.years("base", (1985, 2014))?;
    let half_width: i32 = options.get("half-width", 10)?;
    if Path::new(out).exists() {
        return Err(format!("{out} exists; refusing to overwrite"));
    }
    let mut models: Vec<String> = fs::read_dir(data)
        .map_err(|e| format!("{}: {e}", data.display()))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("historical.csv").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    models.sort();
    let mut fitted = Vec::new();
    for model in &models {
        let hist = read_monthly(&data.join(model).join("historical.csv"))?;
        let mut scenarios: Vec<String> = fs::read_dir(data.join(model))
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("ssp") && n.ends_with(".csv"))
            .collect();
        scenarios.sort();
        let mut runs = Vec::new();
        for (i, name) in scenarios.iter().enumerate() {
            let mut records = hist.clone();
            records.extend(read_monthly(&data.join(model).join(name))?);
            runs.push(pattern_fit::monthly_run(
                &records,
                if i == 0 { 0 } else { 2015 },
            ));
        }
        let p = pattern_fit::fit_model(&runs, base, half_width, 0.0)?;
        let annual = |q: Quantity| p.slope[q_index(q)].iter().sum::<f64>() / 12.0;
        println!(
            "{model}: {} scenarios, warming {:.2}..{:.2} K, annual mean slopes: t_min {:.2}, t_max {:.2}, P {:+.2} %/K, DJF P {:+.1} %/K, JJA P {:+.1} %/K, solar {:+.2} %/K, wind {:+.2} %/K",
            scenarios.len(),
            p.warming_range_k.0,
            p.warming_range_k.1,
            annual(Quantity::TMin),
            annual(Quantity::TMax),
            100.0 * annual(Quantity::Precipitation),
            100.0
                * [11usize, 0, 1]
                    .iter()
                    .map(|&m| p.slope[q_index(Quantity::Precipitation)][m])
                    .sum::<f64>()
                / 3.0,
            100.0
                * [5usize, 6, 7]
                    .iter()
                    .map(|&m| p.slope[q_index(Quantity::Precipitation)][m])
                    .sum::<f64>()
                / 3.0,
            100.0 * annual(Quantity::SolarRadiation),
            100.0 * annual(Quantity::Wind)
        );
        fitted.push(p);
    }
    let monthly = PatternEnsemble::combine(&fitted).ok_or("no models fitted")?;
    let base_entry = daily
        .ensemble(unit)
        .ok_or("daily pattern table has no entry")?;
    let merged = base_entry.with_monthly(&monthly);
    print_ensemble(&merged);
    let mut table = BTreeMap::new();
    table.insert(unit.to_string(), merged);
    fs::write(out, pattern_fit::write_table(&table)).map_err(|e| e.to_string())?;
    println!(
        "patterns written to {out} ({} monthly models)",
        monthly.models
    );
    Ok(())
}

/// Reads `DIR/<run>/<experiment>.csv` regional monthly records: `year,month,gmt_k,tas_k,pr_kgm2s` (`tas_k` may be empty).
/// The temperature fills both `t_min` and `t_max`; humidity is a constant so that its sensitivity is zero.
fn read_regional(path: &Path) -> Result<Vec<pattern_fit::MonthlyRecord>, String> {
    let text = read(&path.to_string_lossy())?;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate().skip(1) {
        let f: Vec<f64> = line
            .split(',')
            .map(|v| v.trim().parse::<f64>().unwrap_or(f64::NAN))
            .collect();
        if f.len() < 5 || f[0].is_nan() || f[1].is_nan() {
            return Err(format!("{}: bad line {}", path.display(), i + 1));
        }
        // Runs without a temperature (empty column) get a constant one: their temperature slope is zero
        // and `patterns_regional` leaves them out of the temperature ensemble.
        let tas = if f[3].is_finite() { f[3] } else { 288.15 };
        if !f[2].is_finite() || !f[4].is_finite() || f[0] as i32 > 2100 {
            continue;
        }
        out.push(pattern_fit::MonthlyRecord {
            year: f[0] as i32,
            month: f[1] as u8,
            global_k: f[2],
            t_min_c: tas - 273.15,
            t_max_c: tas - 273.15,
            precipitation_mm: f[4] * 86400.0,
            relative_humidity_percent: 70.0,
            solar_radiation: f64::NAN,
            wind: f64::NAN,
        });
    }
    Ok(out)
}

fn patterns_regional(options: &Options) -> Result<(), String> {
    let data = Path::new(need(options, "data")?);
    let out = need(options, "out")?;
    let table = PatternTable::parse(&read(need(options, "table")?)?)?;
    let unit = options.0.get("unit").map_or("*", String::as_str);
    let base = options.years("base", (1985, 2014))?;
    let half_width: i32 = options.get("half-width", 10)?;
    let balance = options.0.get("balance").map_or("driver", String::as_str);
    if !matches!(balance, "driver" | "none") {
        return Err(format!("unknown --balance {balance:?}"));
    }
    for path in [Some(out), options.0.get("regional-out")]
        .into_iter()
        .flatten()
    {
        if Path::new(path).exists() {
            return Err(format!("{path} exists; refusing to overwrite"));
        }
    }
    let mut runs_dirs: Vec<String> = fs::read_dir(data)
        .map_err(|e| format!("{}: {e}", data.display()))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("historical.csv").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    runs_dirs.sort();
    let mut fitted: Vec<(String, ModelPattern, bool)> = Vec::new();
    for run in &runs_dirs {
        let hist = read_regional(&data.join(run).join("historical.csv"))?;
        let mut scenarios: Vec<String> = fs::read_dir(data.join(run))
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("rcp") && n.ends_with(".csv"))
            .collect();
        scenarios.sort();
        let mut runs = Vec::new();
        let mut has_tas = false;
        for (i, name) in scenarios.iter().enumerate() {
            let mut records = hist.clone();
            records.extend(read_regional(&data.join(run).join(name))?);
            has_tas |= records.iter().any(|r| r.t_max_c != 288.15 - 273.15);
            // The historical years count once, in the first scenario run; scenarios start in 2006.
            runs.push(pattern_fit::monthly_run(
                &records,
                if i == 0 { 0 } else { 2006 },
            ));
        }
        // A run without a complete baseline or without any scenario cannot be fitted.
        let p = match pattern_fit::fit_model(&runs, base, half_width, 0.0) {
            Ok(p) if !runs.is_empty() => p,
            Ok(_) | Err(_) => {
                println!("{run}: skipped (no scenario or incomplete baseline)");
                continue;
            }
        };
        let pt = q_index(Quantity::Precipitation);
        let season = |ms: [usize; 3]| 100.0 * ms.iter().map(|&m| p.slope[pt][m]).sum::<f64>() / 3.0;
        let tas_text = if has_tas {
            format!(
                "{:.2}",
                p.slope[q_index(Quantity::TMax)].iter().sum::<f64>() / 12.0
            )
        } else {
            "n/a".to_string()
        };
        println!(
            "{run}: {} scenarios, warming {:.2}..{:.2} K, annual mean tas {tas_text} K/K, P {:+.2} %/K, DJF {:+.1} %/K, JJA {:+.1} %/K",
            scenarios.len(),
            p.warming_range_k.0,
            p.warming_range_k.1,
            100.0 * p.slope[pt].iter().sum::<f64>() / 12.0,
            season([11, 0, 1]),
            season([5, 6, 7]),
        );
        let driver = run.split("__").next().unwrap_or(run).to_string();
        fitted.push((driver, p, has_tas));
    }
    if fitted.is_empty() {
        return Err("no regional run could be fitted".into());
    }
    let regional = regional_ensemble(
        &fitted
            .iter()
            .map(|(d, p, _)| (d.clone(), p.clone()))
            .collect::<Vec<_>>(),
        balance == "driver",
    )?;
    // Temperature only from the runs that have it (the others carry a constant and a zero slope).
    let with_tas: Vec<(String, ModelPattern)> = fitted
        .iter()
        .filter(|(_, _, t)| *t)
        .map(|(d, p, _)| (d.clone(), p.clone()))
        .collect();
    let regional_t = if with_tas.is_empty() {
        None
    } else {
        Some(regional_ensemble(&with_tas, balance == "driver")?)
    };
    println!(
        "regional ensemble: {} members ({} runs), temperature from {} runs, balance {balance}",
        regional.models,
        fitted.len(),
        with_tas.len()
    );
    let base_entry = table
        .ensemble(unit)
        .ok_or("pattern table has no entry for the unit")?;
    let merged = base_entry.with_regional_precipitation(&regional);
    print_ensemble(&merged);
    let mut tables = BTreeMap::new();
    tables.insert(unit.to_string(), merged);
    fs::write(out, pattern_fit::write_table(&tables)).map_err(|e| e.to_string())?;
    if let Some(path) = options.0.get("regional-out") {
        let mut raw = regional.clone();
        if let Some(t) = &regional_t {
            for q in [Quantity::TMin, Quantity::TMax] {
                let i = q_index(q);
                raw.mean[i] = t.mean[i];
                raw.sd[i] = t.sd[i];
                raw.min[i] = t.min[i];
                raw.max[i] = t.max[i];
            }
        }
        let mut table_out = BTreeMap::new();
        table_out.insert(unit.to_string(), raw);
        fs::write(path, pattern_fit::write_table(&table_out)).map_err(|e| e.to_string())?;
        println!("regional ensemble written to {path}");
    }
    println!("patterns written to {out}");
    Ok(())
}

/// Ensemble of fits `(driver, fit)`: with `balance` the fits of one driver (consecutive entries) are averaged first.
fn regional_ensemble(
    fitted: &[(String, ModelPattern)],
    balance: bool,
) -> Result<PatternEnsemble, String> {
    let members: Vec<ModelPattern> = if balance {
        let mut drivers: Vec<&String> = fitted.iter().map(|(d, _)| d).collect();
        drivers.dedup();
        drivers
            .iter()
            .filter_map(|d| {
                let group: Vec<ModelPattern> = fitted
                    .iter()
                    .filter(|(g, _)| g == *d)
                    .map(|(_, p)| p.clone())
                    .collect();
                println!("driver {d}: {} regional runs averaged", group.len());
                ModelPattern::average(&group)
            })
            .collect()
    } else {
        fitted.iter().map(|(_, p)| p.clone()).collect()
    };
    PatternEnsemble::combine(&members).ok_or_else(|| "no regional ensemble".to_string())
}

fn q_index(q: Quantity) -> usize {
    Quantity::ALL.iter().position(|&x| x == q).unwrap()
}

fn print_ensemble(e: &PatternEnsemble) {
    println!(
        "multi-model pattern ({} models, heavy-day threshold {:.1} mm); mean (sd) per month",
        e.models, e.heavy_day_mm
    );
    println!(
        "month  t_min K/K     t_max K/K     RH %/K        e_a %/K       P %/K         P light %/K   P heavy %/K"
    );
    for m in 1..=12u8 {
        let cell = |q: Quantity, scale: f64| {
            format!(
                "{:+6.2} ({:4.2})",
                scale * e.get(q, m),
                scale * e.spread(q, m)
            )
        };
        println!(
            "{m:>5}  {}  {}  {}  {}  {}  {}  {}",
            cell(Quantity::TMin, 1.0),
            cell(Quantity::TMax, 1.0),
            cell(Quantity::RelativeHumidity, 100.0),
            cell(Quantity::VapourPressure, 100.0),
            cell(Quantity::Precipitation, 100.0),
            cell(Quantity::PrecipitationLight, 100.0),
            cell(Quantity::PrecipitationHeavy, 100.0),
        );
    }
}

// --- global temperature ------------------------------------------------------------------------

/// The game's global warming: observed series, and the FaIR run of the scenario table from the year
/// after the record to `until`.
fn build_warming(options: &Options, until: i32) -> Result<(GlobalWarming, ClimateEngine), String> {
    let obs = GlobalWarming::parse_observed(&read(need(options, "obs")?)?)?;
    let window: usize = options.get("window", 20)?;
    let basis = match options.0.get("basis").map_or("observed", String::as_str) {
        "observed" => HistoricalBasis::Observed,
        "fair" => HistoricalBasis::Fair,
        other => return Err(format!("unknown --basis {other:?}")),
    };
    let mut warming = GlobalWarming::new(obs, window, basis);
    let mut table = ScenarioTable::parse(&read(need(options, "scenario")?)?)?;
    // `--config FILE`: the fitted response of `[climate_response]` (the game's configuration).
    let mut params = Params::default();
    if let Some(c) = options.0.get("config") {
        let response = Response::from_toml(&read(c)?)?;
        table = response.table(&table);
        params = response.params(&params);
    }
    let ledger = EmissionsLedger::new(table);
    let start = warming.anchor_year() + 1;
    let mut engine = ClimateEngine::new(params, ledger, start)?;
    while engine.next_year() <= until {
        engine.advance()?;
    }
    engine.fill(&mut warming);
    Ok((warming, engine))
}

fn gmt(options: &Options) -> Result<(), String> {
    let until: i32 = options.get("until", 2100)?;
    let first: i32 = options.get("first", 1950)?;
    let (warming, engine) = build_warming(options, until)?;
    let obs = GlobalWarming::parse_observed(&read(need(options, "obs")?)?)?;
    println!("year,observed_k,fair_k,t_hist_k,t_game_k");
    for y in first..=until {
        let f = |v: Option<f64>| v.map_or(String::from("-"), |x| format!("{x:.3}"));
        println!(
            "{y},{},{},{},{}",
            f(obs.get(&y).copied()),
            f(engine.temperature_k(y)),
            f(warming.historical_k(y)),
            f(warming.game_k(y))
        );
    }
    // The decision on T_hist: observed against FaIR over the record.
    let mean = |a: i32, b: i32, g: &dyn Fn(i32) -> Option<f64>| {
        let v: Vec<f64> = (a..=b).filter_map(g).collect();
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    for (a, b) in [(1981, 2010), (2001, 2020), (2011, 2020)] {
        println!(
            "# {a}-{b}: observed {:.3} K, FaIR {:.3} K above 1850-1900",
            mean(a, b, &|y| obs.get(&y).copied()),
            mean(a, b, &|y| engine.temperature_k(y))
        );
    }
    Ok(())
}

// --- emissions tables and the FaIR check ---------------------------------------------------------

fn emissions(options: &Options) -> Result<(), String> {
    use upstream_sim::emissions_data::{
        BuildOptions, ObservedWorld, PrimapQuery, ScenarioSeries, build_world, countries_csv,
        country_csv, country_history, read_primap, read_primap_areas, world_csv,
    };
    let rcmip_e = read(need(options, "rcmip-emissions")?)?;
    let rcmip_f = read(need(options, "rcmip-forcing")?)?;
    let primap = read(need(options, "primap")?)?;
    let out = Path::new(need(options, "out")?);
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let primap_scenario = options
        .0
        .get("primap-scenario")
        .map_or("HISTCR", String::as_str);
    let category = options.0.get("category").map_or("M.0.EL", String::as_str);
    let defaults = BuildOptions::default();
    let opts = BuildOptions {
        fade_years: options.get("fade-years", defaults.fade_years)?,
        scale_years: options.get("scale-years", defaults.scale_years)?,
        last_year: options.get("last-year", defaults.last_year)?,
    };
    let scenarios = options
        .0
        .get("scenarios")
        .map_or("ssp126,ssp245,ssp370", String::as_str);
    let history = ScenarioSeries::from_rcmip(&rcmip_e, &rcmip_f, "historical")?;
    let reference = options
        .0
        .get("reference-scenario")
        .map_or("ssp245", String::as_str);
    let observed = ObservedWorld::from_primap(&primap, primap_scenario, category)?;
    let obs_end = observed.fossil_gt.keys().next_back().copied().unwrap_or(0);
    let reference_series = ScenarioSeries::from_rcmip(&rcmip_e, &rcmip_f, reference)?;
    for name in scenarios.split(',').filter(|n| !n.is_empty()) {
        let scenario = ScenarioSeries::from_rcmip(&rcmip_e, &rcmip_f, name)?;
        let rows = build_world(&history, &scenario, &reference_series, &observed, &opts)?;
        let header = vec![
            format!(
                "World emissions baseline, scenario {name}, built by `upstream-cli climate emissions` ({})",
                "docs/modules/climate-game.md"
            ),
            "1750-2014: RCMIP v4.0.0 historical, CC BY 4.0 (Nicholls et al. 2021, doi:10.5281/zenodo.4589727, CEDS/GCP/PRIMAP composite); other_erf = anthropogenic ERF minus the CO2, CH4 and N2O ERF, plus solar and volcanic ERF relative to their 1750-1850 mean and median (volcanic background removed, no volcanic forcing after 2014).".to_string(),
            format!(
                "2015-{obs_end}: PRIMAP-hist v2.6.1 {primap_scenario} world {category} (Guetschow et al. 2025, CC BY 4.0, doi:10.5281/zenodo.15016289) scaled to the RCMIP level of 2012-2014 (CO2 fossil and industrial, CH4, N2O); land-use CO2 and the non-gas forcing of the reference scenario {reference} (the same history in every scenario)."
            ),
            format!(
                "after: RCMIP {name} (SSP marker, anchor years linearly interpolated) plus the offset at {obs_end} fading to zero over {} years.",
                opts.fade_years
            ),
            "co2_gtco2 = fossil and industrial + land use, GtCO2/yr; ch4_mt Mt CH4/yr; n2o_mt Mt N2O/yr; other_erf_wm2 W m-2.".to_string(),
        ];
        let path = out.join(format!("world_{name}.csv"));
        fs::write(&path, world_csv(&rows, &header))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let last = rows.last().unwrap();
        println!(
            "{}: {} years, {obs_end}: {:.2} GtCO2 {:.0} MtCH4 {:.2} MtN2O, {}: {:.2} GtCO2 {:.0} MtCH4 {:.2} MtN2O",
            path.display(),
            rows.len(),
            rows.iter()
                .find(|r| r.year == obs_end)
                .map_or(0.0, |r| r.co2_gtco2),
            rows.iter()
                .find(|r| r.year == obs_end)
                .map_or(0.0, |r| r.ch4_mt),
            rows.iter()
                .find(|r| r.year == obs_end)
                .map_or(0.0, |r| r.n2o_mt),
            last.year,
            last.co2_gtco2,
            last.ch4_mt,
            last.n2o_mt
        );
    }
    // Every area's greenhouse-gas total (the basis of the AI group shares that `export_climate` derives,
    // docs/modules/climate-game.md).
    {
        let entity = options
            .0
            .get("country-entity")
            .map_or("KYOTOGHG (AR6GWP100)", String::as_str);
        let areas = read_primap_areas(&primap, primap_scenario, entity, category)?;
        let header = vec![
            format!(
                "Greenhouse-gas emissions of every PRIMAP-hist area (PRIMAP-hist v2.6.1 {primap_scenario}, {entity}, category {category}: national total without LULUCF), MtCO2e per year, from 1990."
            ),
            "Guetschow et al. 2025, CC BY 4.0, doi:10.5281/zenodo.15016289; built by `upstream-cli climate emissions`.".to_string(),
            "area: ISO3 code, EARTH for the world, or a PRIMAP-hist aggregate (EU27BX, ANNEXI, ...); world_mt_co2e: the world total of the same entity and category.".to_string(),
        ];
        let path = out.join("countries.csv");
        fs::write(&path, countries_csv(&areas, 1990, &header)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}: {} areas", path.display(), areas.len());
    }
    if let Some(iso3) = options.0.get("country") {
        let entity = options
            .0
            .get("country-entity")
            .map_or("KYOTOGHG (AR6GWP100)", String::as_str);
        let query = |area| PrimapQuery {
            scenario: primap_scenario,
            area,
            entity,
            category,
        };
        let series = read_primap(&primap, &query(iso3))?;
        let world = read_primap(&primap, &query("EARTH"))?;
        let rows = country_history(&series, &world)?;
        let last = *series
            .values
            .keys()
            .next_back()
            .ok_or("empty country series")?;
        let header = vec![
            format!(
                "Greenhouse-gas emissions of {iso3} (PRIMAP-hist v2.6.1 {primap_scenario}, {entity}, category {category}: national total without LULUCF), MtCO2e per year."
            ),
            "Guetschow et al. 2025, CC BY 4.0, doi:10.5281/zenodo.15016289; built by `upstream-cli climate emissions`.".to_string(),
            "world_mt_co2e: the world total (EARTH) of the same entity and category, the basis of the country's share.".to_string(),
        ];
        let path = out.join(format!("country_{iso3}.csv"));
        fs::write(&path, country_csv(&rows, &header))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!(
            "{}: {} years to {last}, {:.1} MtCO2e in {last}, share of the world total {:.5}",
            path.display(),
            rows.len(),
            rows.last().map_or(0.0, |r| r.1),
            rows.last().map_or(0.0, |r| r.1 / r.2)
        );
    }
    Ok(())
}

fn fit_command(options: &Options) -> Result<(), String> {
    use upstream_sim::fair_fit::{
        BOUNDS, FitSettings, Observations, Response, TCR_RANGE, annual, evaluate, fit,
    };
    let obs = GlobalWarming::parse_observed(&read(need(options, "obs")?)?)?;
    let co2 = annual(&GlobalWarming::parse_observed(&read(need(
        options, "co2",
    )?)?)?);
    let table = ScenarioTable::parse(&read(need(options, "scenario")?)?)?;
    let evals: usize = options.get("evals", 4000)?;
    let n_seeds: u64 = options.get("seeds", 6)?;
    let split: i32 = options.get("split", 1989)?;
    let seeds: Vec<u64> = (1..=n_seeds).collect();
    let observations = Observations {
        temperature: &obs,
        co2_ppm: &co2,
    };
    let base = Params::default();
    let last: i32 = options.get("last", 2023)?;
    let report = |label: &str, r: &Response, a: i32, b: i32| -> Result<(), String> {
        let m = evaluate(&table, &base, r, &observations, a, b, last)?;
        println!(
            "{label} {a}-{b}: temperature bias {:+.3} K, RMSE {:.3} K; CO2 RMSE {:.2} ppm",
            m.bias_k, m.rmse_k, m.rmse_co2_ppm
        );
        Ok(())
    };
    let identity = Response::identity(&base);
    println!("central parameters:");
    report("  ", &identity, 1850, last)?;
    let settings = |first, last_year| FitSettings {
        first,
        last: last_year,
        report_last: last,
        evaluations: evals,
        seeds: &seeds,
    };
    let (train, _) = fit(&table, &base, &observations, &settings(1850, split))?;
    println!("hold-out: fitted to 1850-{split}: {train:?}");
    report("  train", &train, 1850, split)?;
    report("  test ", &train, split + 1, last)?;
    report("  central, test", &identity, split + 1, last)?;
    let (best, m) = fit(&table, &base, &observations, &settings(1850, last))?;
    println!(
        "full fit 1850-{last}: ECS {:.3} K, TCR {:.3} K (likely range {}-{})",
        m.ecs_k, m.tcr_k, TCR_RANGE.0, TCR_RANGE.1
    );
    report("  fit ", &best, 1850, last)?;
    for (name, v, (lo, hi)) in [
        ("ecs_k", best.ecs_k, BOUNDS[0]),
        ("heat_exchange_scale", best.heat_exchange_scale, BOUNDS[1]),
        ("aerosol_scale", best.aerosol_scale, BOUNDS[2]),
        ("co2_uptake_scale", best.co2_uptake_scale, BOUNDS[3]),
    ] {
        let at_bound = (v - lo).abs() < 0.01 * (hi - lo) || (hi - v).abs() < 0.01 * (hi - lo);
        println!(
            "# {name} = {v:.4}  (bounds {lo} to {hi}){}",
            if at_bound { "  AT BOUND" } else { "" }
        );
    }
    println!(
        "[climate_response]\necs_k = {:.4}\nheat_exchange_scale = {:.4}\naerosol_scale = {:.4}\nco2_uptake_scale = {:.4}",
        best.ecs_k, best.heat_exchange_scale, best.aerosol_scale, best.co2_uptake_scale
    );
    Ok(())
}

fn check(options: &Options) -> Result<(), String> {
    let obs = GlobalWarming::parse_observed(&read(need(options, "obs")?)?)?;
    let files = need(options, "scenarios")?;
    let (first, last_obs) = (options.get("first", 1850)?, options.get("last", 2023)?);
    for file in files.split(',') {
        let mut table = ScenarioTable::parse(&read(file)?)?;
        let response = options
            .0
            .get("config")
            .map(|c| Response::from_toml(&read(c)?))
            .transpose()?;
        let params = match options.0.get("ecs") {
            Some(v) => params_with_ecs(
                &Params::default(),
                v.parse().map_err(|_| format!("bad --ecs {v:?}"))?,
            ),
            None => match &response {
                Some(r) => {
                    table = r.table(&table);
                    r.params(&Params::default())
                }
                None => Params::default(),
            },
        };
        let mut engine = ClimateEngine::new(params, EmissionsLedger::new(table), last_obs + 1)?;
        while engine.next_year() <= 2100 {
            engine.advance()?;
        }
        let pairs: Vec<(i32, f64, f64)> = (first..=last_obs)
            .filter_map(|y| Some((y, *obs.get(&y)?, engine.temperature_k(y)?)))
            .collect();
        let stat = |a: i32, b: i32| {
            let e: Vec<f64> = pairs
                .iter()
                .filter(|p| p.0 >= a && p.0 <= b)
                .map(|p| p.2 - p.1)
                .collect();
            let n = e.len().max(1) as f64;
            (
                e.iter().sum::<f64>() / n,
                (e.iter().map(|x| x * x).sum::<f64>() / n).sqrt(),
            )
        };
        println!("== {file}");
        let (bias, rmse) = stat(first, last_obs);
        println!(
            "{first}-{last_obs}: bias {bias:+.3} K, RMSE {rmse:.3} K over {} years",
            pairs.len()
        );
        for (a, b) in [
            (1850, 1900),
            (1901, 1950),
            (1951, 1980),
            (1981, 2010),
            (2011, 2023),
        ] {
            let (bias, rmse) = stat(a, b);
            println!("  {a}-{b}: bias {bias:+.3} K, RMSE {rmse:.3} K");
        }
        // 20-year means against the observed 2004-2023 mean (smooths the year-to-year variability).
        let mean = |g: &dyn Fn(i32) -> Option<f64>, a: i32, b: i32| {
            let v: Vec<f64> = (a..=b).filter_map(g).collect();
            v.iter().sum::<f64>() / v.len().max(1) as f64
        };
        println!(
            "  2004-2023 mean: observed {:.3} K, FaIR {:.3} K",
            mean(&|y| obs.get(&y).copied(), 2004, 2023),
            mean(&|y| engine.temperature_k(y), 2004, 2023)
        );
        println!(
            "  2011-2020 mean: observed {:.3} K, FaIR {:.3} K (AR6 WGI SPM A.1.2 assessed GSAT 1.09 K, very likely 0.95 to 1.20 K)",
            mean(&|y| obs.get(&y).copied(), 2011, 2020),
            mean(&|y| engine.temperature_k(y), 2011, 2020)
        );
        let s2023 = engine.state(2023).ok_or("no state for 2023")?;
        let s2100 = engine.state(2100).ok_or("no state for 2100")?;
        println!(
            "  2023: FaIR {:.3} K (observed {:.3} K), {:.1} ppm CO2, {:.0} ppb CH4, {:.1} ppb N2O, ERF {:.2} W m-2",
            engine.temperature_k(2023).unwrap_or(f64::NAN),
            obs.get(&2023).copied().unwrap_or(f64::NAN),
            s2023.co2_ppm,
            s2023.ch4_ppb,
            s2023.n2o_ppb,
            s2023.erf_total_wm2
        );
        let s2014 = engine.state(2014).ok_or("no state for 2014")?;
        println!(
            "  2014: ERF CO2 {:.3}, CH4 {:.3}, N2O {:.3}, other {:.3}, total {:.3} W m-2; {:.1} ppm CO2, {:.0} ppb CH4, {:.1} ppb N2O",
            s2014.erf_co2_wm2,
            s2014.erf_ch4_wm2,
            s2014.erf_n2o_wm2,
            s2014.erf_other_wm2,
            s2014.erf_total_wm2,
            s2014.co2_ppm,
            s2014.ch4_ppb,
            s2014.n2o_ppb
        );
        println!(
            "  2100: {:.3} K, mean 2081-2100 {:.3} K, {:.0} ppm CO2",
            engine.temperature_k(2100).unwrap_or(f64::NAN),
            mean(&|y| engine.temperature_k(y), 2081, 2100),
            s2100.co2_ppm
        );
    }
    Ok(())
}

// --- perturbed forcing -----------------------------------------------------------------------------

/// Warming of a weather year, K.
type WarmingOfYear = Box<dyn Fn(i32) -> Result<f64, String>>;

fn perturb(options: &Options) -> Result<(), String> {
    let forcing_dir = need(options, "forcing")?;
    let out = need(options, "out")?;
    let patterns = PatternTable::parse(&read(need(options, "pattern")?)?)?;
    let limit_cc = options.get("limit-cc", 0u8)? == 1;
    let components = components_of(options)?;
    let mut undercatch = None;
    if let Some(path) = options.0.get("params") {
        // Calibrated land parameters (named values): conserve the true precipitation across the
        // snow-rain transition (climate_delta::Undercatch).
        let named = crate::read_named_values(path)?;
        let get = |k: &str| named.get(k).copied().ok_or(format!("{path}: no {k}"));
        undercatch = Some(Undercatch {
            snow_correction: get("snow_correction")?,
            rain_correction: get("rain_correction")?,
            t_rain: get("t_rain")?,
            t_snow: get("t_snow")?,
        });
    }
    let closure_on_record = options.0.get("closure").map_or("record", String::as_str) == "record";
    let flat_precipitation = options.get("flat-precipitation", 0u8)? == 1;
    let solar_per_k: f64 = options.get("solar-per-k", 0.0)?;
    let wind_per_k: f64 = options.get("wind-per-k", 0.0)?;
    if Path::new(out).exists() {
        return Err(format!("{out} exists; refusing to overwrite"));
    }
    let meta: serde_json::Value =
        serde_json::from_str(&read(&format!("{forcing_dir}/forcing.json"))?)
            .map_err(|e| e.to_string())?;
    let units = meta["units"]
        .as_u64()
        .ok_or("forcing.json has no unit count")? as usize;
    let dates: Vec<String> = read(&format!("{forcing_dir}/dates.txt"))?
        .lines()
        .map(str::to_string)
        .collect();
    let mut values = read_f32(&format!("{forcing_dir}/forcing.bin"))?;
    const VARS: usize = 6;
    if values.len() != dates.len() * units * VARS {
        return Err("forcing package size does not match dates and units".into());
    }

    // Warming per weather year.
    let year_of = |d: &str| -> Result<i32, String> {
        d.get(0..4)
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("bad date {d:?}"))
    };
    let (dt_of_year, description): (WarmingOfYear, String) = if let Some(k) =
        options.0.get("delta-k")
    {
        let k: f64 = k.parse().map_err(|_| "bad --delta-k")?;
        (
            Box::new(move |_| Ok(k)),
            format!("constant {k:+} K of global warming"),
        )
    } else {
        let game_year: i32 = need(options, "game-year")?
            .parse()
            .map_err(|_| "bad --game-year")?;
        let (warming, _) = build_warming(options, game_year)?;
        (
            Box::new(move |y| {
                warming.warming_for_day(y, game_year).ok_or_else(|| {
                    format!("no global temperature for weather year {y} or game year {game_year}")
                })
            }),
            format!("game year {game_year}: T_game minus T_hist of the weather year"),
        )
    };
    let mut dt_cache: BTreeMap<i32, f64> = BTreeMap::new();
    // Heavy-day share of the record per unit, for the closure of the precipitation sensitivities.
    let month_of: Vec<u8> = dates
        .iter()
        .map(|d| d.get(5..7).and_then(|v| v.parse().ok()).ok_or("bad date"))
        .collect::<Result<_, _>>()?;
    let unit_patterns: Vec<UnitPerturbation> = (0..units)
        .map(|u| {
            let mut p = patterns
                .pattern(&u.to_string(), limit_cc)
                .ok_or_else(|| format!("no pattern for unit {u} and no default entry"))?;
            if closure_on_record {
                let share = heavy_share_of_record(
                    (0..dates.len())
                        .map(|d| (month_of[d], f64::from(values[(d * units + u) * VARS]))),
                    p.pgw.heavy_day_mm,
                );
                p = p.with_closure(&share);
            }
            if flat_precipitation {
                p = p.with_flat_precipitation();
            }
            if solar_per_k != 0.0 {
                p.solar_radiation_per_k = [solar_per_k; 12];
            }
            if wind_per_k != 0.0 {
                p.wind_per_k = [wind_per_k; 12];
            }
            Ok(UnitPerturbation {
                pattern: p,
                undercatch,
            })
        })
        .collect::<Result<_, String>>()?;

    for (d, date) in dates.iter().enumerate() {
        let year = year_of(date)?;
        let month: u8 = date
            .get(5..7)
            .and_then(|v| v.parse().ok())
            .ok_or("bad date")?;
        let dt = match dt_cache.get(&year) {
            Some(&v) => v,
            None => {
                let v = dt_of_year(year)?;
                dt_cache.insert(year, v);
                v
            }
        };
        let day = &mut values[d * units * VARS..(d + 1) * units * VARS];
        perturb_day(day, month, dt, &unit_patterns, &components);
    }

    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    fs::write(format!("{out}/forcing.bin"), bytes).map_err(|e| e.to_string())?;
    fs::write(format!("{out}/dates.txt"), dates.join("\n") + "\n").map_err(|e| e.to_string())?;
    let mut meta = meta;
    let dts: Vec<f64> = dt_cache.values().copied().collect();
    meta["perturbation"] = serde_json::json!({
        "warming": description,
        "pattern": need(options, "pattern")?,
        "limit_to_clausius_clapeyron": limit_cc,
        "components": format!("{components:?}"),
        "undercatch": undercatch.map(|u| format!("{u:?}")),
        "flat_precipitation": flat_precipitation,
        "closure_on_record": closure_on_record,
        "dt_k_min": dts.iter().cloned().fold(f64::INFINITY, f64::min),
        "dt_k_max": dts.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
    });
    fs::write(
        format!("{out}/forcing.json"),
        serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "perturbed forcing written to {out}: {description}; dT {:.2} to {:.2} K over {} weather years",
        dts.iter().cloned().fold(f64::INFINITY, f64::min),
        dts.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        dts.len()
    );
    Ok(())
}

/// The pattern components selected by `--components` and `--humidity`.
fn components_of(options: &Options) -> Result<Components, String> {
    let mut c = Components::ALL;
    if let Some(list) = options.0.get("components") {
        let names: Vec<&str> = list.split(',').map(str::trim).collect();
        for n in &names {
            if ![
                "temperature",
                "precipitation",
                "humidity",
                "radiation",
                "wind",
            ]
            .contains(n)
            {
                return Err(format!("unknown component {n:?}"));
            }
        }
        c.temperature = names.contains(&"temperature");
        c.precipitation = names.contains(&"precipitation");
        c.radiation = names.contains(&"radiation");
        c.wind = names.contains(&"wind");
        if !names.contains(&"humidity") {
            c.humidity = HumidityMode::ConstantRelativeHumidity;
        }
    }
    if let Some(mode) = options.0.get("humidity") {
        c.humidity = match mode.as_str() {
            "pattern" => HumidityMode::Pattern,
            "constant" => HumidityMode::ConstantRelativeHumidity,
            "fixed" => HumidityMode::FixedVapourPressure,
            other => return Err(format!("unknown --humidity {other:?}")),
        };
    }
    Ok(c)
}

// --- Penman-Monteith table ----------------------------------------------------------------------

/// Monthly means of reference evapotranspiration and its drivers over a forcing package.
fn pet_table(options: &Options) -> Result<(), String> {
    let dir = need(options, "forcing")?;
    let latitude: f64 = need(options, "latitude")?
        .parse()
        .map_err(|_| "bad --latitude")?;
    let co2: Option<f64> = options
        .0
        .get("co2")
        .map(|v| v.parse().map_err(|_| "bad --co2".to_string()))
        .transpose()?;
    let units_text = read(need(options, "units")?)?;
    let mut lines = units_text.lines();
    let header: Vec<&str> = lines.next().ok_or("empty units file")?.split(',').collect();
    let col = |name: &str| {
        header
            .iter()
            .position(|h| *h == name)
            .ok_or(format!("units file has no column {name}"))
    };
    let (ca, ce) = (col("area_km2")?, col("mean_elevation_m")?);
    let mut area = Vec::new();
    let mut elevation = Vec::new();
    for l in lines.filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = l.split(',').collect();
        area.push(f[ca].parse::<f64>().map_err(|_| "bad area")?);
        elevation.push(f[ce].parse::<f64>().map_err(|_| "bad elevation")?);
    }
    let units = area.len();
    let total: f64 = area.iter().sum();
    let dates: Vec<String> = read(&format!("{dir}/dates.txt"))?
        .lines()
        .map(str::to_string)
        .collect();
    let values = read_f32(&format!("{dir}/forcing.bin"))?;
    const VARS: usize = 6;
    if values.len() != dates.len() * units * VARS {
        return Err("forcing package size does not match dates and units".into());
    }
    let (first, last): (i32, i32) = (
        options.get("first-year", 0)?,
        options.get("last-year", 9999)?,
    );
    // month: precipitation, pet, t_mean, vpd, radiation, ea, days
    let mut acc = [[0.0f64; 7]; 12];
    for (d, date) in dates.iter().enumerate() {
        let year: i32 = date
            .get(0..4)
            .and_then(|v| v.parse().ok())
            .ok_or("bad date")?;
        if year < first || year > last {
            continue;
        }
        let month: usize = date
            .get(5..7)
            .and_then(|v| v.parse().ok())
            .ok_or("bad date")?;
        let doy = crate::day_of_year(date)?;
        let a = &mut acc[month - 1];
        for u in 0..units {
            let at = (d * units + u) * VARS;
            let v = |k: usize| f64::from(values[at + k]);
            let w = area[u] / total;
            let weather = upstream_sim::pet::DailyWeather {
                t_min_c: v(1),
                t_max_c: v(2),
                vapour_pressure_kpa: v(3),
                solar_radiation_mj: v(4),
                wind_2m_ms: v(5),
                elevation_m: elevation[u],
            };
            let t_mean = 0.5 * (v(1) + v(2));
            let mut et0 = upstream_sim::pet::penman_monteith(&weather, latitude, doy);
            if let Some(ppm) = co2 {
                et0 *= upstream_sim::pet::co2_resistance_ratio(
                    t_mean,
                    upstream_sim::pet::pressure_from_elevation(elevation[u]),
                    v(5),
                    ppm,
                    upstream_sim::pet::CO2_REFERENCE_PPM,
                    upstream_sim::pet::CO2_SLOPE_PER_PPM,
                );
            }
            let es = 0.5
                * (upstream_sim::pet::saturation_vapour_pressure(v(1))
                    + upstream_sim::pet::saturation_vapour_pressure(v(2)));
            a[0] += w * v(0);
            a[1] += w * et0;
            a[2] += w * t_mean;
            a[3] += w * (es - v(3)).max(0.0);
            a[4] += w * v(4);
            a[5] += w * v(3);
        }
        a[6] += 1.0;
    }
    println!(
        "month,precipitation_mm,pet_mm,t_mean_c,vpd_kpa,radiation_mj,vapour_pressure_kpa,days"
    );
    let (mut p, mut e) = (0.0, 0.0);
    let mut years = 0.0;
    for (m, a) in acc.iter().enumerate() {
        let days = a[6].max(1.0);
        println!(
            "{},{:.4},{:.4},{:.4},{:.5},{:.4},{:.5},{}",
            m + 1,
            a[0] / days,
            a[1] / days,
            a[2] / days,
            a[3] / days,
            a[4] / days,
            a[5] / days,
            a[6]
        );
        p += a[0];
        e += a[1];
        years += a[6];
    }
    let years = years / 365.25;
    println!(
        "# annual: precipitation {:.1} mm, reference ET {:.1} mm over {:.1} years",
        p / years,
        e / years,
        years
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONTH_DAYS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

    /// Writes a converted run of two cells with a known trend: global warming `g(year)`, local
    /// t_min/t_max change of 1.25 and 1.5 K per K, relative humidity falling 0.5 % per K, a light
    /// and a heavy wet day per month changing by -3 % and +7 % per K.
    fn write_run(
        dir: &Path,
        years: std::ops::RangeInclusive<i32>,
        g: &dyn Fn(i32) -> f64,
        scale: f64,
    ) {
        fs::create_dir_all(dir).unwrap();
        let (mut dates, mut gmt, mut bin) = (String::new(), String::new(), Vec::<u8>::new());
        for y in years {
            let x = g(y);
            for (m, days) in MONTH_DAYS.iter().enumerate() {
                for d in 1..=*days {
                    dates.push_str(&format!("{y:04}-{:02}-{d:02}\n", m + 1));
                    gmt.push_str(&format!("{}\n", 287.0 + x));
                    let p = match d {
                        3..=5 => 30.0 * (1.0 + 0.07 * x),
                        1..=10 => 3.0 * (1.0 - 0.03 * x),
                        _ => 0.0,
                    };
                    for cell in 0..2 {
                        let shift = 0.1 * f64::from(cell);
                        let v = [
                            1.0 + m as f64 + scale * 1.25 * x + shift,
                            8.0 + m as f64 + scale * 1.5 * x + shift,
                            p,
                            70.0 - 0.5 * x * 0.01 * 70.0 / 0.7,
                        ];
                        for k in v {
                            bin.extend((k as f32).to_le_bytes());
                        }
                    }
                }
            }
        }
        fs::write(dir.join("dates.txt"), dates).unwrap();
        fs::write(dir.join("gmt.txt"), gmt).unwrap();
        fs::write(dir.join("daily.bin"), bin).unwrap();
    }

    #[test]
    fn patterns_command_recovers_a_known_pattern() {
        let root =
            std::env::temp_dir().join(format!("upstream-climate-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let hist = |y: i32| 0.015 * f64::from(y - 1951);
        let g126 = |y: i32| hist(2014) + 0.01 * f64::from(y - 2014);
        let g370 = |y: i32| hist(2014) + 0.035 * f64::from(y - 2014);
        for model in ["model-a", "model-b"] {
            write_run(
                &root.join(model).join("historical"),
                1951..=2014,
                &hist,
                1.0,
            );
            write_run(&root.join(model).join("ssp126"), 2015..=2100, &g126, 1.0);
            write_run(&root.join(model).join("ssp370"), 2015..=2100, &g370, 1.0);
        }
        let out = root.join("patterns.csv");
        run(
            "patterns",
            &[
                "--data".into(),
                root.to_string_lossy().into_owned(),
                "--out".into(),
                out.to_string_lossy().into_owned(),
                "--quantile".into(),
                "0.9".into(),
            ],
        )
        .unwrap();
        let table = pattern_fit::parse_table(&fs::read_to_string(&out).unwrap()).unwrap();
        let e = &table["*"];
        assert_eq!(e.models, 2);
        for m in 1..=12u8 {
            assert!((e.get(Quantity::TMin, m) - 1.25).abs() < 1e-3);
            assert!((e.get(Quantity::TMax, m) - 1.5).abs() < 1e-3);
            assert!((e.get(Quantity::PrecipitationHeavy, m) - 0.07).abs() < 6e-3);
            assert!(e.get(Quantity::PrecipitationLight, m) < 0.0);
            assert!(e.get(Quantity::RelativeHumidity, m) < 0.0);
            assert!(e.spread(Quantity::TMin, m) < 1e-6); // identical models
        }
        // Refuses to overwrite.
        assert!(
            run(
                "patterns",
                &[
                    "--data".into(),
                    root.to_string_lossy().into_owned(),
                    "--out".into(),
                    out.to_string_lossy().into_owned()
                ]
            )
            .is_err()
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
