//! `weather validate`: out-of-sample validation of the generator against held-out observations,
//! including the hydrological response of the basin model.
//!
//! `upstream-cli weather validate <forcing_dir> --out DIR [--train 1961-1999] [--test 2000-2023]
//! [--members 100] [--seed 1] [--calibrate-years 120] [--threads N] [--gpu [--gpu-adapter A]]
//! [--unit-subset FILE] [--shrink S] [--taper-km C | --no-taper 1]
//! [--units DIR --discharge FILE --basin-args "..." [--hydro-members 100]]`
//!
//! `--threads`, `--gpu` and `--gpu-adapter` as for `weather fit`; the threads apply to the whole
//! validation. `--residual-ranks K1,K2,...` and `--residual-neighbours M1,M2,...` also generate the
//! realisations with the residual field in low-rank form (`K` leading components plus a nugget)
//! or in nearest-neighbour form (`M` neighbours per element) and compare every statistic with
//! the full generator ("Storage forms of the generator" in the report, tolerance
//! [`FORM_TOLERANCE`]). The realisations are reduced to their statistics as they are generated.
//!
//! Writes `DIR/validation.md` and the trained generator `DIR/generator.bin`.
//!
//! Procedure: train on the training years; generate `members` independent realisations of the test
//! years, each continuing from the observed state at the end of the training period (the way the game
//! continues after the record); compare statistics of the held-out observations with the spread of
//! the realisations. Observed temperature, vapour pressure are detrended with the trained trend to
//! the reference year of the training period, because the generator describes that climate; the
//! trend is then re-applied through the climate-change interface for the warm variant of the
//! hydrological check. Hydrology: the basin model (`upstream-cli basin`) runs on observed forcing
//! up to the end of the training period followed by (a) the observed test years, (b) each synthetic
//! realisation, (c) each realisation with the trained trend applied; flow statistics over the test
//! years are compared.

use std::fmt::Write as _;
use std::fs;

use upstream_sim::pgw::PgwPattern;
use upstream_sim::weather::calendar::{days_from_civil, year_of};
use upstream_sim::weather::change::ClimateChange;
use upstream_sim::weather::fit::{FitOptions, TrainingData, fit_with};
use upstream_sim::weather::generator::{GenerateOptions, Generator};
use upstream_sim::weather::params::{DETREND, VARS, WeatherParams};
use upstream_sim::weather::stats::{
    annual_maxima, autocorrelation, basin_mean, correlation, gumbel_return_level, mean,
    period_table, quantile, rolling_sum, run_lengths, sd,
};

use crate::weather_cmd::{read_package, write_package};
use crate::{Options, read_csv};

type Metrics = Vec<(String, f64)>;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

struct Series<'a> {
    first_day: i64,
    values: &'a [f32],
    units: usize,
    /// Pairs of neighbouring units (see [`near_pairs`]).
    near: &'a [(usize, usize)],
}

impl Series<'_> {
    fn days(&self) -> usize {
        self.values.len() / (self.units * VARS)
    }
    fn at(&self, d: usize, u: usize, v: usize) -> f64 {
        f64::from(self.values[(d * self.units + u) * VARS + v])
    }
    fn unit_series(&self, u: usize, v: usize) -> Vec<f64> {
        (0..self.days()).map(|d| self.at(d, u, v)).collect()
    }
}

fn push(m: &mut Metrics, name: &str, v: f64) {
    m.push((name.to_string(), v));
}

fn push_months(m: &mut Metrics, name: &str, v: [f64; 12]) {
    for (i, x) in v.iter().enumerate() {
        m.push((format!("{name}|{i}"), *x));
    }
}

/// All validation statistics of one series (basin quantities are weighted by `weights`).
fn metrics(s: &Series<'_>, weights: Option<&[f64]>, reference_annual_p: f64) -> Metrics {
    let u = s.units;
    let days = s.days();
    let mut m: Metrics = Vec::new();
    let bm: Vec<Vec<f64>> = (0..VARS)
        .map(|v| basin_mean(s.values, u, VARS, v, weights))
        .collect();
    let tables: Vec<_> = (0..VARS)
        .map(|v| period_table(s.first_day, &bm[v], v == 0))
        .collect();
    let names = ["P", "Tmin", "Tmax", "ea", "Rs", "wind"];
    for v in 0..VARS {
        push_months(
            &mut m,
            &format!("mean_{}", names[v]),
            tables[v].month_means(),
        );
    }
    push_months(&mut m, "sd_P", tables[0].month_sds());
    push_months(&mut m, "sd_Tmax", tables[2].month_sds());
    // Daily standard deviation of the basin-mean maximum temperature and radiation by month.
    let month_idx: Vec<usize> = (0..days)
        .map(|d| upstream_sim::weather::calendar::month_of(s.first_day + d as i64))
        .collect();
    for (v, label) in [(2usize, "dsd_Tmax"), (4, "dsd_Rs")] {
        let mut a = [0.0; 12];
        for (mo, slot) in a.iter_mut().enumerate() {
            let xs: Vec<f64> = (0..days)
                .filter(|&d| month_idx[d] == mo)
                .map(|d| bm[v][d])
                .collect();
            *slot = sd(&xs);
        }
        push_months(&mut m, label, a);
    }

    // Wet-day frequency per month (unit mean), and spells (unit pooled).
    let mut wet = [0.0; 12];
    let mut wet1 = [0.0; 12];
    let mut count = [0usize; 12];
    for d in 0..days {
        count[month_idx[d]] += 1;
    }
    let (mut dry_runs, mut wet_runs, mut max_dry) = (Vec::new(), Vec::new(), Vec::new());
    let (mut ann_max_unit, mut ge20, mut wet_amounts) = (Vec::new(), 0.0, Vec::new());
    let (mut wet_given_wet, mut wet_prev) = (0usize, 0usize);
    for unit in 0..u {
        let p = s.unit_series(unit, 0);
        let flags: Vec<bool> = p.iter().map(|&x| x >= 0.1).collect();
        for d in 0..days {
            if flags[d] {
                wet[month_idx[d]] += 1.0 / u as f64;
            }
            if p[d] >= 1.0 {
                wet1[month_idx[d]] += 1.0 / u as f64;
            }
            if p[d] >= 20.0 {
                ge20 += 1.0;
            }
            if p[d] >= 0.1 {
                wet_amounts.push(p[d]);
            }
            if d > 0 && flags[d - 1] {
                wet_prev += 1;
                if flags[d] {
                    wet_given_wet += 1;
                }
            }
        }
        dry_runs.extend(run_lengths(&flags, false).into_iter().map(|x| x as f64));
        wet_runs.extend(run_lengths(&flags, true).into_iter().map(|x| x as f64));
        // Longest dry spell per calendar year.
        let (y0, y1) = (year_of(s.first_day), year_of(s.first_day + days as i64 - 1));
        let mut annual = Vec::new();
        for y in y0..=y1 {
            let a = days_from_civil(y, 1, 1);
            let b = days_from_civil(y + 1, 1, 1);
            if a >= s.first_day && b <= s.first_day + days as i64 {
                let seg = &flags[(a - s.first_day) as usize..(b - s.first_day) as usize];
                annual.push(run_lengths(seg, false).into_iter().max().unwrap_or(0) as f64);
            }
        }
        max_dry.push(mean(&annual));
        ann_max_unit.push(mean(&annual_maxima(s.first_day, &p)));
    }
    for mo in 0..12 {
        wet[mo] /= count[mo].max(1) as f64;
        wet1[mo] /= count[mo].max(1) as f64;
    }
    push_months(&mut m, "wetfreq", wet);
    push_months(&mut m, "wetfreq1mm", wet1);
    push(
        &mut m,
        "wet_after_wet",
        wet_given_wet as f64 / wet_prev.max(1) as f64,
    );
    push(&mut m, "dry_spell_mean", mean(&dry_runs));
    push(&mut m, "dry_spell_p95", quantile(&dry_runs, 0.95));
    push(&mut m, "wet_spell_mean", mean(&wet_runs));
    push(&mut m, "wet_spell_p95", quantile(&wet_runs, 0.95));
    push(&mut m, "dry_spell_annual_max", mean(&max_dry));
    push(&mut m, "wet_day_p99_mm", quantile(&wet_amounts, 0.99));
    push(&mut m, "wet_day_p999_mm", quantile(&wet_amounts, 0.999));
    push(
        &mut m,
        "days_ge_20mm_per_unit_year",
        ge20 / u as f64 / (days as f64 / 365.25),
    );
    push(&mut m, "annual_max_daily_P_unit", mean(&ann_max_unit));
    let am = annual_maxima(s.first_day, &bm[0]);
    push(&mut m, "annual_max_daily_P_basin", mean(&am));
    push(&mut m, "RL10_daily_P_basin", gumbel_return_level(&am, 10.0));
    let p3: Vec<f64> = rolling_sum(&bm[0], 3);
    push(
        &mut m,
        "annual_max_3day_P_basin",
        mean(&annual_maxima(s.first_day, &p3)),
    );

    // Inter-site correlation of daily values (mean, 10th percentile and minimum over the pairs
    // of a subsample of about 24 units), of wet-day occurrence (precipitation >= 0.1 mm) and of
    // the amounts on days wet at both units.
    let step = (u / 24).max(1);
    let sites: Vec<usize> = (0..u).step_by(step).collect();
    let pair_stats = |m: &mut Metrics, label: &str, cs: Vec<f64>| {
        let mut cs: Vec<f64> = cs.into_iter().filter(|c| c.is_finite()).collect();
        cs.sort_by(f64::total_cmp);
        push(m, &format!("corr_sites_{label}_mean"), mean(&cs));
        push(m, &format!("corr_sites_{label}_p10"), quantile(&cs, 0.1));
        push(
            m,
            &format!("corr_sites_{label}_min"),
            cs.first().copied().unwrap_or(f64::NAN),
        );
    };
    let pairs = |cols: &[Vec<f64>], f: &dyn Fn(&[f64], &[f64]) -> f64| -> Vec<f64> {
        let mut cs = Vec::new();
        for i in 0..cols.len() {
            for j in i + 1..cols.len() {
                cs.push(f(&cols[i], &cols[j]));
            }
        }
        cs
    };
    for (v, label) in [
        (0usize, "P"),
        (1, "Tmin"),
        (2, "Tmax"),
        (3, "ea"),
        (4, "Rs"),
        (5, "wind"),
    ] {
        let cols: Vec<Vec<f64>> = sites.iter().map(|&k| s.unit_series(k, v)).collect();
        let cs = pairs(&cols, &|a, b| correlation(a, b));
        pair_stats(&mut m, label, cs);
        if v == 0 {
            let wet: Vec<Vec<f64>> = cols
                .iter()
                .map(|c| c.iter().map(|&x| f64::from(u8::from(x >= 0.1))).collect())
                .collect();
            let cs = pairs(&wet, &|a, b| correlation(a, b));
            pair_stats(&mut m, "wet", cs);
            let cs = pairs(&cols, &|a, b| {
                let (x, y): (Vec<f64>, Vec<f64>) = a
                    .iter()
                    .zip(b)
                    .filter(|(x, y)| **x >= 0.1 && **y >= 0.1)
                    .map(|(x, y)| (*x, *y))
                    .unzip();
                if x.len() < 30 {
                    f64::NAN
                } else {
                    correlation(&x, &y)
                }
            });
            pair_stats(&mut m, "amount", cs);
        }
    }
    // Neighbouring units: correlation of daily values, of wet-day occurrence and of the amounts
    // on days wet at both (the factor forms of the fields act first on these).
    if !s.near.is_empty() {
        for (v, label) in [
            (0usize, "P"),
            (1, "Tmin"),
            (2, "Tmax"),
            (3, "ea"),
            (4, "Rs"),
            (5, "wind"),
        ] {
            let cs: Vec<f64> = s
                .near
                .iter()
                .map(|&(a, b)| {
                    let (x, y) = (s.unit_series(a, v), s.unit_series(b, v));
                    if v == 0 {
                        correlation(&x, &y)
                    } else {
                        // Day-to-day anomalies (first differences), so the shared seasonal
                        // cycle does not hide the local part.
                        let dx: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
                        let dy: Vec<f64> = y.windows(2).map(|w| w[1] - w[0]).collect();
                        correlation(&dx, &dy)
                    }
                })
                .collect();
            push(&mut m, &format!("corr_near_{label}_mean"), mean(&cs));
            push(
                &mut m,
                &format!("corr_near_{label}_min"),
                cs.iter().copied().fold(f64::INFINITY, f64::min),
            );
        }
        let wet: Vec<f64> = s
            .near
            .iter()
            .map(|&(a, b)| {
                let x: Vec<f64> = s
                    .unit_series(a, 0)
                    .iter()
                    .map(|&p| f64::from(u8::from(p >= 0.1)))
                    .collect();
                let y: Vec<f64> = s
                    .unit_series(b, 0)
                    .iter()
                    .map(|&p| f64::from(u8::from(p >= 0.1)))
                    .collect();
                correlation(&x, &y)
            })
            .collect();
        push(&mut m, "corr_near_wet_mean", mean(&wet));
    }
    // Spatial coherence of wet days: share of units wet on a day, its spread, and the shares of
    // days on which nearly all units are wet or only a few.
    let wet_share: Vec<f64> = (0..days)
        .map(|d| (0..u).filter(|&k| s.at(d, k, 0) >= 0.1).count() as f64 / u as f64)
        .collect();
    push(&mut m, "wet_area_mean", mean(&wet_share));
    push(&mut m, "wet_area_sd", sd(&wet_share));
    push(
        &mut m,
        "wet_area_ge90_share",
        wet_share.iter().filter(|&&x| x >= 0.9).count() as f64 / days.max(1) as f64,
    );
    push(
        &mut m,
        "wet_area_scattered_share",
        wet_share.iter().filter(|&&x| x > 0.0 && x < 0.1).count() as f64 / days.max(1) as f64,
    );

    // Cross-variable consistency (basin means).
    push(&mut m, "corr_P_Tmax", correlation(&bm[0], &bm[2]));
    push(&mut m, "corr_P_Rs", correlation(&bm[0], &bm[4]));
    push(&mut m, "corr_P_ea", correlation(&bm[0], &bm[3]));
    push(&mut m, "corr_Tmin_Tmax", correlation(&bm[1], &bm[2]));
    push(&mut m, "corr_Tmax_Rs", correlation(&bm[2], &bm[4]));
    let wet_days: Vec<usize> = (0..days).filter(|&d| bm[0][d] >= 1.0).collect();
    let dry_days: Vec<usize> = (0..days).filter(|&d| bm[0][d] < 1.0).collect();
    for (v, label) in [(2usize, "Tmax"), (4, "Rs"), (3, "ea")] {
        let a = mean(&wet_days.iter().map(|&d| bm[v][d]).collect::<Vec<_>>());
        let b = mean(&dry_days.iter().map(|&d| bm[v][d]).collect::<Vec<_>>());
        push(&mut m, &format!("wet_minus_dry_{label}"), a - b);
    }
    push(&mut m, "lag1_Tmax_anomaly", {
        // Lag-1 autocorrelation of the deseasonalised basin-mean maximum temperature.
        let mm = tables[2].month_means();
        let an: Vec<f64> = (0..days).map(|d| bm[2][d] - mm[month_idx[d]]).collect();
        autocorrelation(&an, 1)
    });

    // Inter-annual variability and drought.
    let annual_p = tables[0].annual_values();
    push(&mut m, "annual_mean_P", mean(&annual_p));
    push(&mut m, "annual_sd_P", sd(&annual_p));
    push(&mut m, "annual_lag1_P", autocorrelation(&annual_p, 1));
    push(&mut m, "annual_sd_Tmax", sd(&tables[2].annual_values()));
    push(&mut m, "annual_sd_Rs", sd(&tables[4].annual_values()));
    let monthly_p: Vec<f64> = tables[0]
        .monthly
        .iter()
        .flatten()
        .copied()
        .filter(|x| x.is_finite())
        .collect();
    for k in [3usize, 6, 12, 24] {
        let r = rolling_sum(&monthly_p, k);
        let reference = reference_annual_p * k as f64 / 12.0;
        let lowest = r.iter().copied().fold(f64::INFINITY, f64::min);
        push(
            &mut m,
            &format!("drought_min_{k}month_pct"),
            100.0 * lowest / reference,
        );
    }
    push(
        &mut m,
        "years_below_85pct_share",
        annual_p
            .iter()
            .filter(|&&a| a < 0.85 * reference_annual_p)
            .count() as f64
            / annual_p.len().max(1) as f64,
    );
    let mut longest = 0;
    let mut run = 0;
    for &a in &annual_p {
        if a < reference_annual_p {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    push(&mut m, "longest_run_years_below_mean", longest as f64);
    m
}

fn flow_metrics(dates: &[String], q: &[f64], y0: i64, y1: i64) -> Metrics {
    let year = |d: &String| d[..4].parse::<i64>().unwrap_or(0);
    let idx: Vec<usize> = (0..dates.len())
        .filter(|&i| (y0..=y1).contains(&year(&dates[i])))
        .collect();
    let flows: Vec<f64> = idx.iter().map(|&i| q[i]).collect();
    let mut m = Metrics::new();
    push(&mut m, "flow_mean_m3s", mean(&flows));
    push(&mut m, "flow_Q95_m3s", quantile(&flows, 0.05));
    push(&mut m, "flow_Q50_m3s", quantile(&flows, 0.5));
    push(&mut m, "flow_Q5_m3s", quantile(&flows, 0.95));
    let mut mam = Vec::new();
    let mut maxima = Vec::new();
    for y in y0..=y1 {
        let yi: Vec<f64> = idx
            .iter()
            .filter(|&&i| year(&dates[i]) == y)
            .map(|&i| q[i])
            .collect();
        if yi.len() < 360 {
            continue;
        }
        let w = rolling_sum(&yi, 7);
        mam.push(w.iter().copied().fold(f64::INFINITY, f64::min) / 7.0);
        maxima.push(yi.iter().copied().fold(0.0, f64::max));
    }
    push(&mut m, "flow_MAM7_mean_m3s", mean(&mam));
    push(
        &mut m,
        "flow_MAM7_min_m3s",
        mam.iter().copied().fold(f64::INFINITY, f64::min),
    );
    push(&mut m, "flow_annual_max_mean_m3s", mean(&maxima));
    push(&mut m, "flow_RL10_m3s", gumbel_return_level(&maxima, 10.0));
    push(&mut m, "flow_annual_mean_sd_m3s", {
        let ann: Vec<f64> = (y0..=y1)
            .map(|y| {
                let v: Vec<f64> = idx
                    .iter()
                    .filter(|&&i| year(&dates[i]) == y)
                    .map(|&i| q[i])
                    .collect();
                mean(&v)
            })
            .collect();
        sd(&ann)
    });
    m
}

/// Applies `f` to `0..n` on all cores and returns the results in order.
/// `f(0..n)` in parallel on the current rayon pool (`--threads`), results in index order.
fn parallel_map<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
    use rayon::prelude::*;
    (0..n).into_par_iter().map(f).collect()
}

fn detrended(values: &[f32], units: usize, first_day: i64, params: &WeatherParams) -> Vec<f32> {
    let mut x = values.to_vec();
    let days = x.len() / (units * VARS);
    for d in 0..days {
        let t = upstream_sim::weather::calendar::decimal_year(first_day + d as i64)
            - params.reference_year;
        for u in 0..units {
            for v in 0..VARS {
                if DETREND[v] {
                    x[(d * units + u) * VARS + v] -= (params.trend_per_year[v] * t) as f32;
                }
            }
        }
    }
    x
}

fn slice_days(values: &[f32], first: i64, units: usize, a: i64, b: i64) -> (&[f32], i64) {
    let n = (values.len() / (units * VARS)) as i64;
    let i0 = (a - first).clamp(0, n);
    let i1 = (b - first + 1).clamp(0, n);
    (
        &values[(i0 as usize) * units * VARS..(i1 as usize) * units * VARS],
        first + i0,
    )
}

pub fn run(dir: &str, options: &Options) -> Result<(), String> {
    let out = options
        .0
        .get("out")
        .ok_or("validate needs --out DIR")?
        .clone();
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut package = read_package(dir)?;
    // `--unit-subset FILE`: a cut-out of the package (one unit index per line), for testing the
    // generator on part of a large network.
    let (mut unit_xy_m, taper_km) = crate::weather_cmd::taper_options(options, dir, package.units)?;
    if let Some(path) = options.0.get("unit-subset") {
        let keep: Vec<usize> = fs::read_to_string(path)
            .map_err(|e| format!("{path}: {e}"))?
            .lines()
            .filter_map(|l| l.trim().parse().ok())
            .collect();
        if keep.is_empty() || keep.iter().any(|&k| k >= package.units) {
            return Err(format!("{path}: no valid unit indices"));
        }
        let days = package.days();
        let mut values = Vec::with_capacity(days * keep.len() * VARS);
        for d in 0..days {
            for &k in &keep {
                let at = (d * package.units + k) * VARS;
                values.extend_from_slice(&package.values[at..at + VARS]);
            }
        }
        package.values = values;
        package.units = keep.len();
        unit_xy_m = unit_xy_m.map(|xy| keep.iter().map(|&k| xy[k]).collect());
        println!("cut-out of {} units", keep.len());
    }
    let u = package.units;
    let (t0, t1) = options.years("train", (1961, 1999))?;
    let (v0, v1) = options.years("test", (2000, 2023))?;
    let members: usize = options.get("members", 100)?;
    let seed: u64 = options.get("seed", 1)?;
    let train_from = days_from_civil(i64::from(t0), 1, 1);
    let train_to = days_from_civil(i64::from(t1), 12, 31);
    let test_from = days_from_civil(i64::from(v0), 1, 1);
    let test_to = days_from_civil(i64::from(v1), 12, 31);

    let weights: Option<Vec<f64>> = match options.0.get("units") {
        Some(units_dir) => Some(
            read_csv(&format!("{units_dir}/units.csv"))?
                .iter()
                .map(|r| crate::field(r, "area_km2"))
                .collect::<Result<_, _>>()?,
        ),
        None => None,
    };
    let pair_stats = crate::weather_cmd::pair_statistics(options)?;
    let started = std::time::Instant::now();
    let params = fit_with(
        &TrainingData {
            first_day: package.first_day,
            units: u,
            values: &package.values,
        },
        &FitOptions {
            train_from,
            train_to,
            calibrate_years: options.get("calibrate-years", 120)?,
            seed,
            verbose: false,
            shrink: options.get("shrink", FitOptions::default().shrink)?,
            unit_xy_m: unit_xy_m.clone(),
            taper_km,
            ..Default::default()
        },
        pair_stats.as_ref(),
    )?;
    println!(
        "trained on {t0}-{t1} in {:.1} s",
        started.elapsed().as_secs_f64()
    );

    // Observed series, detrended to the reference year.
    let (train_obs, train_first) =
        slice_days(&package.values, package.first_day, u, train_from, train_to);
    let (test_obs, test_first) =
        slice_days(&package.values, package.first_day, u, test_from, test_to);
    let train_det = detrended(train_obs, u, train_first, &params);
    let test_det = detrended(test_obs, u, test_first, &params);
    let ref_p = mean(
        &period_table(
            train_first,
            &basin_mean(&train_det, u, VARS, 0, weights.as_deref()),
            true,
        )
        .annual_values(),
    );
    let w = weights.as_deref();
    let near = near_pairs(&train_det, u);
    let m_train = metrics(
        &Series {
            first_day: train_first,
            values: &train_det,
            units: u,
            near: &near,
        },
        w,
        ref_p,
    );
    let m_test = metrics(
        &Series {
            first_day: test_first,
            values: &test_det,
            units: u,
            near: &near,
        },
        w,
        ref_p,
    );

    // Synthetic realisations of the test years, continuing from the end of the training years,
    // with the full generator and with the residual field in reduced forms (`--residual-ranks`,
    // `--residual-neighbours`).
    let mut generator = Generator::new(params);
    generator.drop_matrices();
    let params = generator.params.clone();
    // The trained generator, in the compact form of `weather fit`.
    crate::weather_cmd::write_generator_file(
        &format!("{out}/{}", crate::weather_cmd::GENERATOR_FILE),
        &generator,
    )?;
    let list = |key: &str| -> Result<Vec<usize>, String> {
        options.0.get(key).map_or(Ok(Vec::new()), |list| {
            list.split(',')
                .map(|r| {
                    r.trim()
                        .parse::<usize>()
                        .map_err(|_| format!("bad value {r:?} in --{key}"))
                })
                .collect()
        })
    };
    let ranks = list("residual-ranks")?;
    let neighbours = list("residual-neighbours")?;
    let hist_days = 400usize;
    let hist_first = train_to + 1 - hist_days as i64;
    let (hist, _) = slice_days(&package.values, package.first_day, u, hist_first, train_to);
    let hist = detrended(hist, u, hist_first, &params);
    let test_days = (test_to - train_to) as usize; // generate from the day after training to the end of test
    let skip = (test_from - (train_to + 1)) as usize; // gap between training end and test start, days
    // Metrics of every realisation, computed as each is generated (the realisations of a large
    // region are not kept).
    let realisations = |g: &Generator| -> Result<(Vec<Metrics>, f64, f64), String> {
        let base = g.from_history(train_to + 1, &hist, 0.7)?;
        let gen_member = |k: usize| -> Vec<f32> {
            let mut state = base.clone();
            let out = g.generate_until(
                &mut state,
                test_to + 1,
                seed.wrapping_add(k as u64 * 7919),
                k as u64,
                &GenerateOptions::default(),
            );
            debug_assert_eq!(out.days, test_days);
            out.values
        };
        // Speed of one realisation using all threads.
        let t = std::time::Instant::now();
        let first = gen_member(0);
        let per_year = t.elapsed().as_secs_f64() / (test_days as f64 / 365.25);
        drop(first);
        let started = std::time::Instant::now();
        let m = parallel_map(members, |k| {
            let vals = gen_member(k);
            metrics(
                &Series {
                    first_day: test_from,
                    values: &vals[skip * u * VARS..],
                    units: u,
                    near: &near,
                },
                w,
                ref_p,
            )
        });
        Ok((m, per_year, started.elapsed().as_secs_f64()))
    };
    let (syn_metrics, per_year, seconds) = realisations(&generator)?;
    println!(
        "generated {members} realisations in {seconds:.1} s (one realisation: {per_year:.3} s per year)"
    );
    let mut forms: Vec<(String, Vec<Metrics>, f64, u64)> = vec![(
        "full".into(),
        syn_metrics.clone(),
        per_year,
        generator_bytes(&generator)?,
    )];
    for &rank in &ranks {
        let mut g = generator.clone();
        let shares = g.compact_residual(rank, seed);
        let (m, per_year, seconds) = realisations(&g)?;
        let share = shares.iter().sum::<f64>() / shares.len() as f64;
        println!(
            "residual rank {rank} ({:.1} % of the residual variance in the components): {members} realisations in {seconds:.1} s ({per_year:.3} s per year)",
            100.0 * share
        );
        forms.push((
            format!("rank {rank} ({:.0} %)", 100.0 * share),
            m,
            per_year,
            generator_bytes(&g)?,
        ));
    }
    for &m in &neighbours {
        let mut g = generator.clone();
        let t = std::time::Instant::now();
        g.compact_residual_sparse(m);
        let built = t.elapsed().as_secs_f64();
        let (metrics_m, per_year, seconds) = realisations(&g)?;
        println!(
            "residual field with {m} neighbours (built in {built:.1} s): {members} realisations in {seconds:.1} s ({per_year:.3} s per year)"
        );
        forms.push((
            format!("{m} neighbours"),
            metrics_m,
            per_year,
            generator_bytes(&g)?,
        ));
    }
    let base = generator.from_history(train_to + 1, &hist, 0.7)?;

    let mut report = String::new();
    write_report(
        &mut report,
        &m_train,
        &m_test,
        &syn_metrics,
        (t0, t1),
        (v0, v1),
        members,
        &params,
    );

    // Hydrological response.
    if let (Some(units_dir), Some(discharge)) = (options.0.get("units"), options.0.get("discharge"))
    {
        let hydro = hydrology(
            &package.values,
            package.first_day,
            u,
            &params,
            &generator,
            &base,
            train_to,
            test_from,
            test_to,
            units_dir,
            discharge,
            options.0.get("basin-args").map_or("", String::as_str),
            options.get("hydro-members", members.min(100))?,
            seed,
            &out,
            (v0, v1),
        )?;
        report.push_str(&hydro);
    }
    if forms.len() > 1 {
        report.push_str(&compare_forms(&forms, &m_test, members));
    }
    fs::write(format!("{out}/validation.md"), &report).map_err(|e| e.to_string())?;
    println!("{report}");
    let _ = write_package;
    Ok(())
}

/// Pairs of neighbouring units: for about 48 units spread over the index range, the unit whose
/// daily precipitation correlates most with it in `values` (the observed training years); the
/// forcing has no coordinates, and precipitation correlation falls off with distance.
fn near_pairs(values: &[f32], units: usize) -> Vec<(usize, usize)> {
    use rayon::prelude::*;
    if units < 2 {
        return Vec::new();
    }
    let days = values.len() / (units * VARS);
    let series = |k: usize| -> Vec<f64> {
        (0..days)
            .map(|d| f64::from(values[(d * units + k) * VARS]))
            .collect()
    };
    let all: Vec<Vec<f64>> = (0..units).into_par_iter().map(series).collect();
    (0..units)
        .step_by((units / 48).max(1))
        .map(|a| {
            let best = (0..units)
                .into_par_iter()
                .filter(|&b| b != a)
                .map(|b| (correlation(&all[a], &all[b]), b))
                .reduce(
                    || (f64::NEG_INFINITY, a),
                    |x, y| if y.0 > x.0 { y } else { x },
                );
            (a, best.1)
        })
        .collect()
}

/// Size of the compact generator file (`weather::binary`) of `g`, bytes.
fn generator_bytes(g: &Generator) -> Result<u64, String> {
    struct Count(u64);
    impl std::io::Write for Count {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0 += b.len() as u64;
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    upstream_sim::weather::binary::write_generator(g, Count(0)).map_err(|e| e.to_string())
}

/// Tolerance of a storage form: the mean over the realisations of every statistic may differ from
/// that of the full generator by at most this share of the larger of the full generator's 5-95 %
/// range (the spread of the statistic between realisations) and its error against the held-out
/// observations (the median minus the observed value).
pub const FORM_TOLERANCE: f64 = 0.1;

/// Comparison of the generator's storage forms. Realisation `k` of every form uses the same random
/// numbers except the extra deviates of the low-rank field (common random numbers), so the
/// difference of a statistic is taken realisation by realisation and averaged, in units of the
/// full form's 5-95 % range.
fn compare_forms(
    forms: &[(String, Vec<Metrics>, f64, u64)],
    test: &Metrics,
    members: usize,
) -> String {
    let mut out = String::new();
    let col = |syn: &[Metrics], i: usize| -> Vec<f64> {
        let mut v: Vec<f64> = syn
            .iter()
            .map(|m| m[i].1)
            .filter(|x| x.is_finite())
            .collect();
        v.sort_by(f64::total_cmp);
        v
    };
    let _ = writeln!(
        out,
        "### Storage forms of the generator\n\nResidual field of the other variables stored in full (Cholesky factor), as its leading components plus a nugget (percentage: share of the residual variance in the components, mean over the months) or in nearest-neighbour form (each element drawn given its most correlated earlier elements). For every statistic: `d` = mean over {members} realisations of (value of the form - value of the full form, same random numbers except those of the residual field) / scale, with scale the larger of the full form's 5-95 % range over the realisations and its error against the held-out observations (|median - observed|): a storage form may move a statistic by a tenth of what separates the full generator from the observations or of the scatter between realisations. A form passes when no statistic has |d| > {FORM_TOLERANCE} with a significant mean difference (|t| >= 2 over the realisations); values in parentheses are not significant, `=` marks statistics identical in every realisation (monthly statistics: the largest |d| of the 12 months, significant ones first).\n"
    );
    let _ = writeln!(
        out,
        "| form | file size MB | s per simulated year | significant statistics with \\|d\\| > {FORM_TOLERANCE} | largest \\|d\\| (statistic) | within tolerance |"
    );
    let _ = writeln!(out, "|---|---:|---:|---:|---|---|");
    // Per statistic name (monthly ones grouped): the largest |d| of each form.
    let full = &forms[0].1;
    let mut table: Vec<(String, Vec<f64>)> = Vec::new();
    for (i, (name, _)) in test.iter().enumerate() {
        let group = name.split_once('|').map_or(name.as_str(), |(g, _)| g);
        let f = col(full, i);
        // Scale: the larger of the spread between realisations and the full generator's own
        // error against the held-out observations.
        let error = (quantile(&f, 0.5) - test[i].1).abs();
        let range = (quantile(&f, 0.95) - quantile(&f, 0.05))
            .abs()
            .max(if error.is_finite() { error } else { 0.0 })
            .max(1e-12);
        // |d|, set to zero when the mean difference is not significant (|t| < 2): then the
        // difference is the scatter of the realisations, not a property of the form.
        let ds: Vec<f64> = forms
            .iter()
            .map(|(_, syn, _, _)| {
                let diffs: Vec<f64> = syn
                    .iter()
                    .zip(full)
                    .map(|(a, b)| a[i].1 - b[i].1)
                    .filter(|x| x.is_finite())
                    .collect();
                let d = (mean(&diffs) / range).abs();
                let se = sd(&diffs) / (diffs.len().max(1) as f64).sqrt();
                if d == 0.0 || mean(&diffs).abs() < 2.0 * se {
                    -d
                } else {
                    d
                }
            })
            .collect();
        match table.iter_mut().find(|(g, _)| g == group) {
            Some((_, worst)) => {
                for (w, d) in worst.iter_mut().zip(&ds) {
                    // Significant differences first, then the largest.
                    let key = |x: f64| (x >= 0.0, x.abs());
                    if key(*d) > key(*w) {
                        *w = *d;
                    }
                }
            }
            None => table.push((group.to_string(), ds)),
        }
    }
    for (k, (label, _, per_year, bytes)) in forms.iter().enumerate() {
        let over = table.iter().filter(|(_, d)| d[k] > FORM_TOLERANCE).count();
        let (worst_name, worst) = table
            .iter()
            .map(|(g, d)| (g.as_str(), d[k].abs()))
            .fold(("", 0.0f64), |a, b| if b.1 > a.1 { b } else { a });
        let _ = writeln!(
            out,
            "| {label} | {:.1} | {per_year:.3} | {over} of {} | {worst:.2} ({worst_name}) | {} |",
            *bytes as f64 / 1e6,
            table.len(),
            if over == 0 { "yes" } else { "no" }
        );
    }
    let _ = writeln!(
        out,
        "\n| statistic | {} |",
        forms[1..]
            .iter()
            .map(|f| f.0.as_str())
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let _ = writeln!(out, "|---|{}|", vec!["---:"; forms.len() - 1].join("|"));
    for (g, d) in &table {
        let _ = writeln!(
            out,
            "| {g} | {} |",
            d[1..]
                .iter()
                .map(|x| if *x == 0.0 {
                    "=".to_string()
                } else if *x < 0.0 {
                    format!("({:.2})", -x)
                } else {
                    format!("{x:.2}")
                })
                .collect::<Vec<_>>()
                .join(" | ")
        );
    }
    // Values of the statistics that some form moves significantly by more than the tolerance:
    // observed (test years) and the median over the realisations of every form.
    let flagged: Vec<usize> = test
        .iter()
        .enumerate()
        .filter(|(_, (name, _))| {
            let group = name.split_once('|').map_or(name.as_str(), |(g, _)| g);
            !name.contains('|')
                && table
                    .iter()
                    .any(|(g, d)| g == group && d.iter().any(|&x| x > FORM_TOLERANCE))
        })
        .map(|(i, _)| i)
        .collect();
    if !flagged.is_empty() {
        let _ = writeln!(
            out,
            "\nValues of the statistics outside the tolerance in some form (median over the realisations):\n\n| statistic | observed | {} |\n|---|---:|{}|",
            forms
                .iter()
                .map(|f| f.0.as_str())
                .collect::<Vec<_>>()
                .join(" | "),
            vec!["---:"; forms.len()].join("|")
        );
        for i in flagged {
            let _ = writeln!(
                out,
                "| {} | {:.4} | {} |",
                test[i].0,
                test[i].1,
                forms
                    .iter()
                    .map(|(_, syn, _, _)| format!("{:.4}", quantile(&col(syn, i), 0.5)))
                    .collect::<Vec<_>>()
                    .join(" | ")
            );
        }
    }
    out.push('\n');
    out
}

fn percentile_of(sorted: &[f64], x: f64) -> f64 {
    sorted.iter().filter(|&&v| v < x).count() as f64 / sorted.len().max(1) as f64
}

#[allow(clippy::too_many_arguments)]
fn write_report(
    out: &mut String,
    train: &Metrics,
    test: &Metrics,
    syn: &[Metrics],
    train_years: (i32, i32),
    test_years: (i32, i32),
    members: usize,
    params: &WeatherParams,
) {
    let _ = writeln!(
        out,
        "Trained on {}-{}; held-out observations {}-{}; {members} synthetic realisations of {} years each ({} synthetic years). Observed temperature and vapour pressure are detrended to the end of the training period (trend per decade: t_min {:.2} K, t_max {:.2} K, vapour pressure {:.3} kPa).\n",
        train_years.0,
        train_years.1,
        test_years.0,
        test_years.1,
        test_years.1 - test_years.0 + 1,
        members as i32 * (test_years.1 - test_years.0 + 1),
        params.trend_per_year[1] * 10.0,
        params.trend_per_year[2] * 10.0,
        params.trend_per_year[3] * 10.0
    );
    let _ = writeln!(
        out,
        "Slow-component amplitude alpha per variable (P, t_min, t_max, e_a, Rs, wind): {:.2?}; long share beta: {:.2?}.\n",
        params.alpha, params.beta
    );
    let col = |name: &str| -> Vec<f64> {
        let i = test.iter().position(|(n, _)| n == name).unwrap_or(0);
        let mut v: Vec<f64> = syn
            .iter()
            .map(|m| m[i].1)
            .filter(|x| x.is_finite())
            .collect();
        v.sort_by(f64::total_cmp);
        v
    };
    let get = |m: &Metrics, name: &str| {
        m.iter()
            .find(|(n, _)| n == name)
            .map_or(f64::NAN, |(_, v)| *v)
    };
    // Grouped monthly rows.
    let mut groups: Vec<String> = Vec::new();
    for (n, _) in test {
        if let Some((g, _)) = n.split_once('|')
            && !groups.iter().any(|x| x == g)
        {
            groups.push(g.to_string());
        }
    }
    let _ = writeln!(out, "### Monthly statistics\n");
    for g in &groups {
        let _ = writeln!(
            out,
            "**{g}** (obs test, synthetic median, difference in % of the observed value; * = observed outside the 5-95 % range of the realisations)\n"
        );
        let _ = writeln!(out, "| | {} |", MONTHS.join(" | "));
        let _ = writeln!(out, "|---|{}|", ["---:"; 12].join("|"));
        let (mut o, mut s, mut dlt) = (Vec::new(), Vec::new(), Vec::new());
        let mut train_row = Vec::new();
        for mo in 0..12 {
            let name = format!("{g}|{mo}");
            let v = col(&name);
            let (obs, med) = (get(test, &name), quantile(&v, 0.5));
            let (lo, hi) = (quantile(&v, 0.05), quantile(&v, 0.95));
            let flag = if obs < lo || obs > hi { "*" } else { "" };
            o.push(format!("{obs:.2}"));
            train_row.push(format!("{:.2}", get(train, &name)));
            s.push(format!("{med:.2}"));
            dlt.push(format!(
                "{:+.0}{flag}",
                100.0 * (med - obs) / obs.abs().max(1e-9)
            ));
        }
        let _ = writeln!(out, "| obs train | {} |", train_row.join(" | "));
        let _ = writeln!(out, "| obs test | {} |", o.join(" | "));
        let _ = writeln!(out, "| synthetic median | {} |", s.join(" | "));
        let _ = writeln!(out, "| difference % | {} |\n", dlt.join(" | "));
    }
    let _ = writeln!(out, "### Scalar statistics\n");
    let _ = writeln!(
        out,
        "| statistic | obs train | obs test | synthetic median | p5 | p95 | obs test percentile |"
    );
    let _ = writeln!(out, "|---|---:|---:|---:|---:|---:|---:|");
    for (name, obs) in test {
        if name.contains('|') {
            continue;
        }
        let v = col(name);
        let _ = writeln!(
            out,
            "| {name} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.0} % |",
            get(train, name),
            obs,
            quantile(&v, 0.5),
            quantile(&v, 0.05),
            quantile(&v, 0.95),
            100.0 * percentile_of(&v, *obs)
        );
    }
    out.push('\n');
}

#[allow(clippy::too_many_arguments)]
fn hydrology(
    all: &[f32],
    first_day: i64,
    u: usize,
    params: &WeatherParams,
    generator: &Generator,
    base: &upstream_sim::weather::generator::WeatherState,
    train_to: i64,
    test_from: i64,
    test_to: i64,
    units_dir: &str,
    discharge: &str,
    basin_args: &str,
    members: usize,
    seed: u64,
    out: &str,
    years: (i32, i32),
) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let work = format!("{out}/hydro");
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let extra: Vec<&str> = basin_args.split_whitespace().collect();
    let run_basin =
        |tag: &str, values: &[f32], first: i64| -> Result<(Vec<String>, Vec<f64>), String> {
            let pdir = format!("{work}/{tag}");
            write_package(&pdir, first, u, values, "validation")?;
            let sim = format!("{work}/{tag}.csv");
            let output = std::process::Command::new(&exe)
                .arg("basin")
                .arg(units_dir)
                .arg(&pdir)
                .arg(discharge)
                .arg("0")
                .args(&extra)
                .args([
                    "--cal",
                    &format!("{}-{}", years.0, years.0),
                    "--val",
                    &format!("{}-{}", years.0, years.0),
                    "--sim-out",
                    &sim,
                ])
                .output()
                .map_err(|e| e.to_string())?;
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).to_string());
            }
            let text = fs::read_to_string(&sim).map_err(|e| e.to_string())?;
            let _ = fs::remove_dir_all(&pdir);
            let _ = fs::remove_file(&sim);
            let mut dates = Vec::new();
            let mut q = Vec::new();
            for l in text.lines().skip(1) {
                let f: Vec<&str> = l.split(',').collect();
                dates.push(f[0].to_string());
                q.push(f[1].parse::<f64>().unwrap_or(f64::NAN));
            }
            Ok((dates, q))
        };
    // Observed forcing through the test years.
    let (obs_vals, obs_first) = slice_days(all, first_day, u, first_day, test_to);
    let (d, q) = run_basin("observed", obs_vals, obs_first)?;
    let m_obs = flow_metrics(&d, &q, i64::from(years.0), i64::from(years.1));
    // Observed history to the end of training, then synthetic years.
    let (hist, hist_first) = slice_days(all, first_day, u, first_day, train_to);
    let tdec_mid = 0.5 * (test_from + test_to) as f64;
    let _ = tdec_mid;
    // Trend ramp for the warm variant: the trained trend applied to the test years.
    let t_tmax = params.trend_per_year[2];
    let ratio = if t_tmax.abs() > 1e-9 {
        params.trend_per_year[1] / t_tmax
    } else {
        1.0
    };
    let mut pattern = PgwPattern::none();
    pattern.t_max_per_k = [1.0; 12];
    pattern.t_min_per_k = [ratio; 12];
    let warm = ClimateChange {
        patterns: vec![pattern],
        warming_k: vec![
            (params.reference_year, 0.0),
            (params.reference_year + 100.0, 100.0 * t_tmax),
        ],
        wet_day_change_per_k: [0.0; 12],
    };
    let run_member = |k: usize, climate: Option<&ClimateChange>| -> Result<Metrics, String> {
        let mut state = base.clone();
        let g = generator.generate_until(
            &mut state,
            test_to + 1,
            seed.wrapping_add(k as u64 * 7919),
            k as u64,
            &GenerateOptions {
                climate,
                conditioning: &[],
            },
        );
        let mut values = hist.to_vec();
        values.extend_from_slice(&g.values);
        let tag = format!("m{}{k}", if climate.is_some() { "w" } else { "p" });
        let (d, q) = run_basin(&tag, &values, hist_first)?;
        Ok(flow_metrics(&d, &q, i64::from(years.0), i64::from(years.1)))
    };
    let plain: Vec<Metrics> = parallel_map(members, |k| run_member(k, None))
        .into_iter()
        .collect::<Result<_, _>>()?;
    let warmed: Vec<Metrics> = parallel_map(members, |k| run_member(k, Some(&warm)))
        .into_iter()
        .collect::<Result<_, _>>()?;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "### Hydrological response (outlet flow, basin model on observed history to {} then {} synthetic realisations; years {}-{})\n",
        year_of(train_to),
        members,
        years.0,
        years.1
    );
    let _ = writeln!(
        s,
        "| statistic | observed forcing | synthetic median (p5 - p95) | synthetic with the trained warming trend, median (p5 - p95) |"
    );
    let _ = writeln!(s, "|---|---:|---:|---:|");
    for (i, (name, obs)) in m_obs.iter().enumerate() {
        let col = |set: &[Metrics]| {
            let v: Vec<f64> = set.iter().map(|m| m[i].1).collect();
            format!(
                "{:.2} ({:.2} - {:.2})",
                quantile(&v, 0.5),
                quantile(&v, 0.05),
                quantile(&v, 0.95)
            )
        };
        let _ = writeln!(
            s,
            "| {name} | {obs:.2} | {} | {} |",
            col(&plain),
            col(&warmed)
        );
    }
    s.push('\n');
    Ok(s)
}
