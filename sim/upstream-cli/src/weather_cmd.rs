//! `weather` subcommands: train, run and validate the stochastic weather generator.
//!
//! - `weather fit <forcing_dir> --out DIR [--train Y0-Y1] [--calibrate-years N] [--seed N]
//!   [--tau-long DAYS] [--threads N] [--gpu [--gpu-adapter nvidia|intel|amd|INDEX]] [--quiet 1]`:
//!   trains on a forcing package (`forcing.bin`, `dates.txt`, `forcing.json` from
//!   `upstream-cli forcing`) and writes `DIR/params.txt` and `DIR/fit.json`. `--threads` defaults
//!   to `RAYON_NUM_THREADS` if set, else all cores but one; the parameters do not depend on it.
//!   `--gpu` computes the pair statistics (co-occurrence, tetrachoric and amount correlations,
//!   residual cross products) on a GPU through `wgpu` (Vulkan, Metal, DX12; crate `upstream-gpu`),
//!   by default the first discrete GPU, else the first integrated one; `--gpu-adapter` picks one
//!   (and implies `--gpu`; indices from `upstream-cli weather gpus`). Without a usable adapter the
//!   fit runs on the CPU. The GPU kernels work in f32, so the parameters differ from the CPU fit
//!   within a stated tolerance: correlation matrices 1e-5, `alpha`, `beta` and `amount_coupling`
//!   1e-3, every other parameter identical (`upstream_gpu::compare`); they are identical run to
//!   run on the same GPU and driver.
//! - `weather gpus`: lists the GPU adapters with their indices.
//!   The default training period starts in the year of `gridded_from` in `forcing.json` (the
//!   first year with observed precipitation and temperature) and ends with the package.
//! - `weather generate <forcing_dir> --params FILE --years Y0-Y1 --out DIR [--seed N]
//!   [--members N] [--warming-k K | --warming-per-decade K]`: continues the weather after the last
//!   day of the package, season by season as the game does, and writes a forcing package per
//!   member in `DIR` (`member-000/` ...) that `upstream-cli basin` reads like any other.
//! - `weather validate <forcing_dir> --out DIR [...]`: see `weather_validate.rs`.
//!
//! The generator never names a region: everything region specific is in `params.txt`
//! (see `docs/modules/weather-generator.md`, "How to add a region").

use std::fs;

use upstream_gpu::{AdapterChoice, GpuOptions, GpuPairs};
use upstream_sim::pgw::PgwPattern;
use upstream_sim::weather::calendar::{Season, format_date, parse_date, year_of};
use upstream_sim::weather::change::ClimateChange;
use upstream_sim::weather::fit::{FitOptions, TrainingData, fit_with};
use upstream_sim::weather::generator::{GenerateOptions, Generator};
use upstream_sim::weather::pairs::{CpuPairs, PairStatistics};
use upstream_sim::weather::params::{VARIABLES, VARS, WeatherParams};

use crate::{Options, read_f32};

/// A forcing package in memory.
pub struct Package {
    pub first_day: i64,
    pub units: usize,
    pub values: Vec<f32>,
    pub meta: serde_json::Value,
}

impl Package {
    pub fn days(&self) -> usize {
        self.values.len() / (self.units * VARS)
    }
    pub fn last_day(&self) -> i64 {
        self.first_day + self.days() as i64 - 1
    }
}

pub fn read_package(dir: &str) -> Result<Package, String> {
    let meta: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(format!("{dir}/forcing.json")).map_err(|e| format!("{dir}: {e}"))?,
    )
    .map_err(|e| e.to_string())?;
    let units = meta["units"].as_u64().ok_or("forcing.json: units")? as usize;
    let first = fs::read_to_string(format!("{dir}/dates.txt"))
        .map_err(|e| e.to_string())?
        .lines()
        .next()
        .ok_or("dates.txt is empty")?
        .to_string();
    let values = read_f32(&format!("{dir}/forcing.bin"))?;
    if values.len() % (units * VARS) != 0 {
        return Err("forcing.bin size does not match units x 6".into());
    }
    Ok(Package {
        first_day: parse_date(&first)?,
        units,
        values,
        meta,
    })
}

pub fn write_package(
    dir: &str,
    first_day: i64,
    units: usize,
    values: &[f32],
    note: &str,
) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let days = values.len() / (units * VARS);
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    fs::write(format!("{dir}/forcing.bin"), bytes).map_err(|e| e.to_string())?;
    let dates: String = (0..days as i64)
        .map(|d| format_date(first_day + d) + "\n")
        .collect();
    fs::write(format!("{dir}/dates.txt"), dates).map_err(|e| e.to_string())?;
    let meta = serde_json::json!({
        "days": days,
        "units": units,
        "variables": VARIABLES,
        "first_date": format_date(first_day),
        "last_date": format_date(first_day + days as i64 - 1),
        "synthetic": note,
    });
    fs::write(
        format!("{dir}/forcing.json"),
        serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn run(sub: &str, rest: &[String]) -> Result<(), String> {
    match sub {
        "fit" => {
            let (dir, opts) = split_dir(rest)?;
            run_fit(&dir, &opts)
        }
        "generate" => {
            let (dir, opts) = split_dir(rest)?;
            run_generate(&dir, &opts)
        }
        "validate" => {
            let (dir, opts) = split_dir(rest)?;
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(fit_threads(&opts)?)
                .build()
                .map_err(|e| e.to_string())?;
            pool.install(|| crate::weather_validate::run(&dir, &opts))
        }
        "gpus" => {
            let list = upstream_gpu::list_adapters();
            if list.is_empty() {
                println!("no GPU adapter found");
            }
            for line in list {
                println!("{line}");
            }
            Ok(())
        }
        other => Err(format!(
            "unknown weather subcommand {other:?} (fit, generate, validate, gpus)"
        )),
    }
}

fn split_dir(rest: &[String]) -> Result<(String, Options), String> {
    let (dir, options) = rest
        .split_first()
        .ok_or("weather needs a forcing directory")?;
    // `--gpu` may stand alone (a flag); every other option takes a value.
    let mut args = Vec::with_capacity(options.len() + 1);
    for (i, a) in options.iter().enumerate() {
        args.push(a.clone());
        let next_is_option = options.get(i + 1).is_none_or(|n| n.starts_with("--"));
        if a == "--gpu" && next_is_option {
            args.push("1".into());
        }
    }
    Ok((dir.clone(), Options::parse(&args)?))
}

/// The pair statistics of the fit: on a GPU with `--gpu` (or `--gpu-adapter`), falling back to
/// the CPU when no adapter is usable; otherwise the CPU.
pub(crate) fn pair_statistics(options: &Options) -> Result<Box<dyn PairStatistics>, String> {
    let adapter = options.0.get("gpu-adapter");
    let wanted = adapter.is_some() || options.get::<u8>("gpu", 0)? == 1;
    if !wanted {
        return Ok(Box::new(CpuPairs));
    }
    let choice: AdapterChoice = adapter.map_or("auto", |a| a.as_str()).parse()?;
    Ok(match GpuPairs::new(&choice, GpuOptions::default()) {
        Ok(g) => Box::new(g),
        Err(e) => {
            eprintln!("weather fit: {e}; the pair statistics run on the CPU");
            Box::new(CpuPairs)
        }
    })
}

/// Number of worker threads: `--threads N`, else `RAYON_NUM_THREADS`, else all cores but one.
pub(crate) fn fit_threads(options: &Options) -> Result<usize, String> {
    let from_env = std::env::var("RAYON_NUM_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0);
    let default = from_env.unwrap_or_else(|| {
        std::thread::available_parallelism()
            .map_or(1, usize::from)
            .saturating_sub(1)
            .max(1)
    });
    let n: usize = options.get("threads", default)?;
    if n == 0 {
        return Err("--threads must be at least 1".into());
    }
    Ok(n)
}

fn run_fit(dir: &str, options: &Options) -> Result<(), String> {
    let out = options.0.get("out").ok_or("fit needs --out DIR")?;
    let threads = fit_threads(options)?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    pool.install(|| run_fit_in_pool(dir, out, options, threads))
}

fn run_fit_in_pool(dir: &str, out: &str, options: &Options, threads: usize) -> Result<(), String> {
    let package = read_package(dir)?;
    let mut opt = FitOptions {
        calibrate_years: options.get("calibrate-years", 120)?,
        seed: options.get("seed", 1)?,
        tau_long_days: options.get("tau-long", 730.0)?,
        tau_short_days: options.get("tau-short", 20.0)?,
        verbose: options.get::<u8>("quiet", 0)? == 0,
        ..Default::default()
    };
    let default_from = package.meta["gridded_from"]
        .as_str()
        .and_then(|s| parse_date(s).ok())
        .map_or(package.first_day, |d| d.max(package.first_day));
    let (y0, y1) = options.years(
        "train",
        (
            year_of(default_from) as i32,
            year_of(package.last_day()) as i32,
        ),
    )?;
    opt.train_from = upstream_sim::weather::calendar::days_from_civil(i64::from(y0), 1, 1);
    opt.train_to = upstream_sim::weather::calendar::days_from_civil(i64::from(y1), 12, 31);
    let pair_stats = pair_statistics(options)?;
    let started = std::time::Instant::now();
    let params = fit_with(
        &TrainingData {
            first_day: package.first_day,
            units: package.units,
            values: &package.values,
        },
        &opt,
        pair_stats.as_ref(),
    )?;
    let fit_seconds = started.elapsed().as_secs_f64();
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    write_params(&format!("{out}/params.txt"), &params)?;
    let info = serde_json::json!({
        "training_years": [y0, y1],
        "forcing_package": dir,
        "units": params.units,
        "reference_year": params.reference_year,
        "trend_per_decade": params.trend_per_year.iter().map(|t| t * 10.0).collect::<Vec<_>>(),
        "alpha": params.alpha,
        "beta": params.beta,
        "tau_short_days": params.tau_short_days,
        "tau_long_days": params.tau_long_days,
        "variables": VARIABLES,
        "params_digest": format!("{:016x}", params.digest()),
        "fit_seconds": fit_seconds,
        "threads": threads,
        "pair_statistics": pair_stats.describe(),
    });
    fs::write(
        format!("{out}/fit.json"),
        serde_json::to_string_pretty(&info).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "trained on {y0}-{y1}, {} units, in {fit_seconds:.1} s with {threads} threads; parameters in {out}/params.txt",
        params.units,
    );
    Ok(())
}

/// Writes `params.txt` through a buffer, number by number (the text of a large region is several
/// gigabytes).
pub fn write_params(path: &str, params: &WeatherParams) -> Result<(), String> {
    use std::io::Write as _;
    struct Adapter<W: std::io::Write> {
        inner: W,
        error: Option<std::io::Error>,
    }
    impl<W: std::io::Write> std::fmt::Write for Adapter<W> {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.inner.write_all(s.as_bytes()).map_err(|e| {
                self.error = Some(e);
                std::fmt::Error
            })
        }
    }
    let file = fs::File::create(path).map_err(|e| format!("{path}: {e}"))?;
    let mut w = Adapter {
        inner: std::io::BufWriter::with_capacity(1 << 20, file),
        error: None,
    };
    if params.write_text(&mut w).is_err() {
        let e = w.error.map_or("formatting error".into(), |e| e.to_string());
        return Err(format!("{path}: {e}"));
    }
    w.inner.flush().map_err(|e| format!("{path}: {e}"))
}

pub fn load_params(path: &str) -> Result<WeatherParams, String> {
    WeatherParams::from_text(&fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)
}

/// Climate change of the command line: a constant warming or one that grows per decade after the
/// reference year, with the placeholder pattern of `pgw` (patterns are region data of the
/// climate layer).
pub fn climate_from_options(
    options: &Options,
    reference_year: f64,
) -> Result<Option<ClimateChange>, String> {
    let constant: f64 = options.get("warming-k", 0.0)?;
    let per_decade: f64 = options.get("warming-per-decade", 0.0)?;
    if constant == 0.0 && per_decade == 0.0 {
        return Ok(None);
    }
    let mut c = ClimateChange::constant(PgwPattern::uniform_land_amplification(), constant);
    if per_decade != 0.0 {
        c.warming_k = vec![
            (reference_year, constant),
            (reference_year + 100.0, constant + per_decade * 10.0),
        ];
    }
    Ok(Some(c))
}

fn run_generate(dir: &str, options: &Options) -> Result<(), String> {
    let package = read_package(dir)?;
    let params = load_params(
        options
            .0
            .get("params")
            .ok_or("generate needs --params FILE")?,
    )?;
    if params.units != package.units {
        return Err(format!(
            "parameters are for {} units, package has {}",
            params.units, package.units
        ));
    }
    let out = options.0.get("out").ok_or("generate needs --out DIR")?;
    let (y0, y1) = options.years(
        "years",
        (
            year_of(package.last_day()) as i32 + 1,
            year_of(package.last_day()) as i32 + 10,
        ),
    )?;
    let seed: u64 = options.get("seed", 1)?;
    let members: usize = options.get("members", 1)?;
    let climate = climate_from_options(options, params.reference_year)?;
    let generator = Generator::new(params);
    let u = package.units;
    let history = (400.min(package.days())) * u * VARS;
    let tail = &package.values[package.values.len() - history..];
    let base = generator.from_history(package.last_day() + 1, tail, 0.7)?;
    let first_day = package.last_day() + 1;
    let started = std::time::Instant::now();
    for member in 0..members {
        let mut state = base.clone();
        let mut values: Vec<f32> = Vec::new();
        let opts = GenerateOptions {
            climate: climate.as_ref(),
            conditioning: &[],
        };
        let member_seed = seed.wrapping_add(member as u64 * 1_000_003);
        for year in i64::from(y0)..=i64::from(y1) {
            for season in Season::ALL {
                let (_, end) = season.days(year);
                if state.next_day >= end {
                    continue;
                }
                let g = generator.generate_season(&mut state, year, season, member_seed, &opts)?;
                values.extend_from_slice(&g.values);
            }
        }
        let name = if members == 1 {
            out.clone()
        } else {
            format!("{out}/member-{member:03}")
        };
        write_package(&name, first_day, u, &values, "stochastic weather generator")?;
    }
    println!(
        "{members} member(s) {y0}-{y1} from {} in {:.1} s",
        format_date(first_day),
        started.elapsed().as_secs_f64()
    );
    Ok(())
}
