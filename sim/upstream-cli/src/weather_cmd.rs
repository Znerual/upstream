//! `weather` subcommands: train, run and validate the stochastic weather generator.
//!
//! - `weather fit <forcing_dir> --out DIR [--train Y0-Y1] [--calibrate-years N] [--seed N]
//!   [--tau-long DAYS] [--threads N] [--gpu [--gpu-adapter nvidia|intel|amd|INDEX]] [--quiet 1]`:
//!   trains on a forcing package (`forcing.bin`, `dates.txt`, `forcing.json` from
//!   `upstream-cli forcing`) and writes `DIR/generator.bin` (the compact generator,
//!   `weather::binary`; `--residual-neighbours M` stores the residual field in its
//!   nearest-neighbour form with `M` neighbours per element, `--residual-rank K` as `K` leading
//!   components plus a nugget), `DIR/fit.json` and, with `--text 1`, `DIR/params.txt`. `--threads` defaults
//!   to `RAYON_NUM_THREADS` if set, else all cores but one; the parameters do not depend on it.
//!   `--gpu` computes the pair statistics (co-occurrence, tetrachoric and amount correlations,
//!   residual cross products) on a GPU through `wgpu` (Vulkan, Metal, DX12; crate `upstream-gpu`),
//!   by default the first discrete GPU, else the first integrated one; `--gpu-adapter` picks one
//!   (and implies `--gpu`; indices from `upstream-cli weather gpus`). Without a usable adapter the
//!   fit runs on the CPU. The GPU kernels work in f32, so the parameters differ from the CPU fit
//!   within a stated tolerance: correlation matrices 1e-5, `alpha`, `beta` and `amount_coupling`
//!   1e-3, every other parameter identical (`upstream_gpu::compare`); they are identical run to
//!   run on the same GPU and driver.
//!   The default training period starts in the year of `gridded_from` in `forcing.json` (the
//!   first year with observed precipitation and temperature) and ends with the package.
//! - `weather generate <forcing_dir> --params FILE --years Y0-Y1 --out DIR [--seed N]
//!   [--members N] [--warming-k K | --warming-per-decade K]`: continues the weather after the last
//!   day of the package, season by season as the game does, and writes a forcing package per
//!   member in `DIR` (`member-000/` ...) that `upstream-cli basin` reads like any other.
//!   `--params` takes `generator.bin` or a text `params.txt`.
//! - `weather compact <generator.bin | params.txt> --out FILE [--residual-neighbours M |
//!   --residual-rank K] [--seed N] [--threads N]`: writes the compact generator, optionally with
//!   the residual field in a reduced form.
//! - `weather validate <forcing_dir> --out DIR [...]`: see `weather_validate.rs`.
//! - `weather gpus`: lists the GPU adapters with their indices.
//! - `weather downscale <forcing_dir> --labels FILE --parent-forcing DIR --parent-labels FILE --out FILE
//!   [--train Y0-Y1]`: the change factors that carry the generator of a coarser network of the same
//!   domain (`--parent-forcing`, its units' `labels.bin` as `--parent-labels`) to the units of
//!   `forcing_dir` (`--labels`), fitted on the training years (default: the generator's, from
//!   `gridded_from` of `forcing.json` to the end); writes the table of
//!   `upstream_sim::weather::downscale` (`docs/modules/weather-generator.md`, "Finer networks").
//!
//! The generator never names a region: everything region specific is in `generator.bin` (or
//! `params.txt`; see `docs/modules/weather-generator.md`, "How to add a region").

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
        "compact" => {
            let (input, opts) = split_dir(rest)?;
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(fit_threads(&opts)?)
                .build()
                .map_err(|e| e.to_string())?;
            pool.install(|| run_compact(&input, &opts))
        }
        "downscale" => {
            let (dir, opts) = split_dir(rest)?;
            run_downscale(&dir, &opts)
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
            "unknown weather subcommand {other:?} (fit, generate, validate, compact, downscale, gpus)"
        )),
    }
}

/// `weather downscale`: see the module header.
fn run_downscale(dir: &str, options: &Options) -> Result<(), String> {
    use upstream_sim::weather::downscale::{Downscale, parents_by_overlap};
    let need = |name: &str| {
        options
            .0
            .get(name)
            .cloned()
            .ok_or(format!("weather downscale needs --{name}"))
    };
    let labels = |path: &str| -> Result<Vec<u32>, String> {
        let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        Ok(bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect())
    };
    let fine = read_package(dir)?;
    let coarse = read_package(&need("parent-forcing")?)?;
    let (parent, weight) = parents_by_overlap(
        &labels(&need("labels")?)?,
        &labels(&need("parent-labels")?)?,
        fine.units,
        u32::MAX,
    )?;
    let first_gridded = fine.meta["gridded_from"]
        .as_str()
        .map(parse_date)
        .transpose()?
        .map(year_of);
    let last_year = year_of(fine.last_day().min(coarse.last_day()));
    let (y0, y1) = options.years(
        "train",
        (
            first_gridded.unwrap_or(year_of(fine.first_day)) as i32,
            last_year as i32,
        ),
    )?;
    // The days both packages hold.
    let first = fine.first_day.max(coarse.first_day);
    let last = fine.last_day().min(coarse.last_day());
    if last < first {
        return Err("the two forcing packages share no day".into());
    }
    let days = (last - first + 1) as usize;
    fn window(p: &Package, first: i64, days: usize) -> &[f32] {
        let per = p.units * VARS;
        let start = (first - p.first_day) as usize * per;
        &p.values[start..start + days * per]
    }
    let mut months = Vec::with_capacity(days);
    let mut train = Vec::with_capacity(days);
    for d in 0..days as i64 {
        let (y, m, _) = upstream_sim::weather::calendar::civil_from_days(first + d);
        months.push((m - 1) as u8);
        train.push(y >= i64::from(y0) && y <= i64::from(y1));
    }
    let table = Downscale::fit(
        window(&fine, first, days),
        window(&coarse, first, days),
        &months,
        &train,
        coarse.units,
        parent,
        weight,
    )?;
    let out = need("out")?;
    if let Some(folder) = std::path::Path::new(&out).parent() {
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    fs::write(&out, table.to_csv()).map_err(|e| format!("{out}: {e}"))?;
    // Spread of the factors, for the log.
    let spread = |v: usize| {
        let all: Vec<f64> = table
            .factor
            .iter()
            .flat_map(|f| f.iter().map(move |m| m[v]))
            .collect();
        let lo = all.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = all.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        (lo, hi)
    };
    let (p0, p1) = spread(0);
    let (t0, t1) = spread(2);
    println!(
        "{} units onto {} parents, training {y0}-{y1}: precipitation ratio {p0:.2} to {p1:.2}, \
         maximum temperature {t0:+.2} to {t1:+.2} C; wrote {out}",
        table.units(),
        table.parents
    );
    Ok(())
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

/// Unit centroids, m (x, y).
pub type Positions = Vec<(f64, f64)>;

/// Centroids of the units of a forcing package, m: from the unit raster of its units folder
/// (`<forcing>/../labels.bin` with `labels.json`: rows, cols, GDAL transform, u32 labels).
/// `None` where the folder has none.
pub fn unit_positions(forcing_dir: &str, units: usize) -> Option<Positions> {
    let base = std::path::Path::new(forcing_dir).parent()?;
    let meta: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(base.join("labels.json")).ok()?).ok()?;
    let (rows, cols) = (
        meta["rows"].as_u64()? as usize,
        meta["cols"].as_u64()? as usize,
    );
    let t: Vec<f64> = meta["transform"]
        .as_array()?
        .iter()
        .filter_map(serde_json::Value::as_f64)
        .collect();
    if t.len() < 6 {
        return None;
    }
    let bytes = fs::read(base.join("labels.bin")).ok()?;
    if bytes.len() != rows * cols * 4 {
        return None;
    }
    let mut sum = vec![(0.0, 0.0, 0usize); units];
    for (k, c) in bytes.as_chunks::<4>().0.iter().enumerate() {
        let label = u32::from_le_bytes(*c) as usize;
        if label < units {
            let (r, col) = ((k / cols) as f64 + 0.5, (k % cols) as f64 + 0.5);
            let s = &mut sum[label];
            s.0 += t[0] + col * t[1] + r * t[2];
            s.1 += t[3] + col * t[4] + r * t[5];
            s.2 += 1;
        }
    }
    if sum.iter().any(|s| s.2 == 0) {
        return None;
    }
    Some(
        sum.iter()
            .map(|s| (s.0 / s.2 as f64, s.1 / s.2 as f64))
            .collect(),
    )
}

/// The taper options of `weather fit` and `weather validate`: `--taper-km C` (default 150) and
/// `--no-taper 1`; positions from [`unit_positions`].
pub fn taper_options(
    options: &Options,
    dir: &str,
    units: usize,
) -> Result<(Option<Positions>, f64), String> {
    let km: f64 = options.get("taper-km", 150.0)?;
    if options.get::<u8>("no-taper", 0)? == 1 {
        return Ok((None, km));
    }
    Ok((unit_positions(dir, units), km))
}

fn run_fit_in_pool(dir: &str, out: &str, options: &Options, threads: usize) -> Result<(), String> {
    let package = read_package(dir)?;
    let (unit_xy_m, taper_km) = taper_options(options, dir, package.units)?;
    if unit_xy_m.is_none() {
        println!("no unit positions: the residual field is not tapered");
    }
    let mut opt = FitOptions {
        unit_xy_m,
        taper_km,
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
    if options.get::<u8>("text", 0)? == 1 {
        write_params(&format!("{out}/params.txt"), &params)?;
    }
    let digest = params.digest();
    let summary = (
        params.units,
        params.reference_year,
        params.trend_per_year,
        params.alpha,
        params.beta,
    );
    let (tau_short, tau_long) = (params.tau_short_days, params.tau_long_days);
    let started_write = std::time::Instant::now();
    let generator = compact_generator(Generator::new(params), options, opt.seed)?;
    let bytes = write_generator_file(&format!("{out}/{GENERATOR_FILE}"), &generator)?;
    let generator_seconds = started_write.elapsed().as_secs_f64();
    let (units, reference_year, trend, alpha, beta) = summary;
    let info = serde_json::json!({
        "training_years": [y0, y1],
        "forcing_package": dir,
        "units": units,
        "reference_year": reference_year,
        "trend_per_decade": trend.iter().map(|t| t * 10.0).collect::<Vec<_>>(),
        "alpha": alpha,
        "beta": beta,
        "tau_short_days": tau_short,
        "tau_long_days": tau_long,
        "variables": VARIABLES,
        "params_digest": format!("{digest:016x}"),
        "fit_seconds": fit_seconds,
        "generator_file": GENERATOR_FILE,
        "generator_bytes": bytes,
        "generator_form": describe_form(&generator),
        "generator_seconds": generator_seconds,
        "threads": threads,
        "pair_statistics": pair_stats.describe(),
    });
    fs::write(
        format!("{out}/fit.json"),
        serde_json::to_string_pretty(&info).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "trained on {y0}-{y1}, {units} units, in {fit_seconds:.1} s with {threads} threads; generator in {out}/{GENERATOR_FILE} ({:.1} MB, {})",
        bytes as f64 / 1e6,
        describe_form(&generator)
    );
    Ok(())
}

/// File name of the compact generator written by `weather fit` (`weather::binary`).
pub const GENERATOR_FILE: &str = "generator.bin";

/// Drops the correlation matrices and stores the residual field in the form the options ask for:
/// `--residual-neighbours M` the nearest-neighbour form with `M` neighbours, `--residual-rank K`
/// the `K` leading components plus a nugget, else the full Cholesky factor.
fn compact_generator(mut g: Generator, options: &Options, seed: u64) -> Result<Generator, String> {
    g.drop_matrices();
    let rank: usize = options.get("residual-rank", 0)?;
    let neighbours: usize = options.get("residual-neighbours", 0)?;
    if rank > 0 && neighbours > 0 {
        return Err("--residual-rank and --residual-neighbours exclude each other".into());
    }
    if neighbours > 0 {
        g.compact_residual_sparse(neighbours);
    }
    if rank > 0 {
        let shares = g.compact_residual(rank, seed);
        eprintln!(
            "residual field: rank {rank}, {:.1} % of the variance in the components (months {:.1} to {:.1} %)",
            100.0 * shares.iter().sum::<f64>() / shares.len() as f64,
            100.0 * shares.iter().copied().fold(f64::INFINITY, f64::min),
            100.0 * shares.iter().copied().fold(0.0, f64::max)
        );
    }
    Ok(g)
}

fn describe_form(g: &Generator) -> String {
    let (p, a, e) = g.factors();
    format!(
        "occurrence {}, amount {}, residual {}",
        p[0].describe(),
        a[0].describe(),
        e[0].describe()
    )
}

/// Writes the compact generator file and returns its size in bytes.
pub fn write_generator_file(path: &str, g: &Generator) -> Result<u64, String> {
    let file = fs::File::create(path).map_err(|e| format!("{path}: {e}"))?;
    upstream_sim::weather::binary::write_generator(
        g,
        std::io::BufWriter::with_capacity(1 << 20, file),
    )
    .map_err(|e| format!("{path}: {e}"))
}

/// A generator from a compact file or from text parameters.
pub fn load_generator(path: &str) -> Result<Generator, String> {
    let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    upstream_sim::weather::binary::load_generator(&bytes).map_err(|e| format!("{path}: {e}"))
}

/// `weather compact <generator.bin | params.txt> --out FILE [--residual-rank K] [--seed N]`.
fn run_compact(input: &str, options: &Options) -> Result<(), String> {
    let out = options.0.get("out").ok_or("compact needs --out FILE")?;
    let started = std::time::Instant::now();
    let g = load_generator(input)?;
    let loaded = started.elapsed().as_secs_f64();
    let g = compact_generator(g, options, options.get("seed", 1)?)?;
    let bytes = write_generator_file(out, &g)?;
    println!(
        "{out}: {:.1} MB ({}); read in {loaded:.1} s, done in {:.1} s",
        bytes as f64 / 1e6,
        describe_form(&g),
        started.elapsed().as_secs_f64()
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
    let loading = std::time::Instant::now();
    let generator = load_generator(
        options
            .0
            .get("params")
            .ok_or("generate needs --params FILE")?,
    )?;
    println!(
        "generator loaded in {:.2} s ({})",
        loading.elapsed().as_secs_f64(),
        describe_form(&generator)
    );
    if generator.units() != package.units {
        return Err(format!(
            "parameters are for {} units, package has {}",
            generator.units(),
            package.units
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
    let climate = climate_from_options(options, generator.params.reference_year)?;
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

#[cfg(test)]
mod tests {
    use super::unit_positions;

    #[test]
    fn unit_positions_are_the_centroids_of_the_unit_raster() {
        // 2 x 3 raster of 100 m cells, origin (1000, 5000), north up: unit 0 the left column,
        // unit 1 the other four cells, one cell without a unit (u32::MAX).
        let dir = std::env::temp_dir().join(format!("upstream-positions-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("forcing")).unwrap();
        std::fs::write(
            dir.join("labels.json"),
            r#"{"rows": 2, "cols": 3, "transform": [1000.0, 100.0, 0.0, 5000.0, 0.0, -100.0]}"#,
        )
        .unwrap();
        let labels: [u32; 6] = [0, 1, 1, 0, 1, u32::MAX];
        let bytes: Vec<u8> = labels.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(dir.join("labels.bin"), bytes).unwrap();
        let forcing = dir.join("forcing");
        let xy = unit_positions(forcing.to_str().unwrap(), 2).unwrap();
        assert_eq!(xy[0], (1050.0, 4900.0));
        assert!((xy[1].0 - 1_183.333_333).abs() < 1e-3 && (xy[1].1 - 4_916.666_667).abs() < 1e-3);
        // A unit without cells gives no positions (the fit then falls back to the shrinkage).
        assert!(unit_positions(forcing.to_str().unwrap(), 3).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
