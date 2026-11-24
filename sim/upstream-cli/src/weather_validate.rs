//! `weather validate`: out-of-sample validation of the generator against held-out observations,
//! including the hydrological response of the basin model.
//!
//! `upstream-cli weather validate <forcing_dir> --out DIR [--train 1961-1999] [--test 2000-2023]
//! [--members 100] [--seed 1] [--calibrate-years 120] [--threads N] [--gpu [--gpu-adapter A]]
//! [--units DIR --discharge FILE --basin-args "..." [--hydro-members 100]]`
//!
//! `--threads`, `--gpu` and `--gpu-adapter` as for `weather fit`; the threads apply to the whole
//! validation.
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
use std::sync::atomic::{AtomicUsize, Ordering};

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

    // Inter-site correlation of daily values (mean over all unit pairs, subsample of pairs).
    let step = (u / 12).max(1);
    for (v, label) in [(0usize, "P"), (1, "Tmin"), (2, "Tmax"), (4, "Rs")] {
        let (mut sum, mut n, mut lo) = (0.0, 0usize, 1.0f64);
        let cols: Vec<Vec<f64>> = (0..u).step_by(step).map(|k| s.unit_series(k, v)).collect();
        for i in 0..cols.len() {
            for j in i + 1..cols.len() {
                let c = correlation(&cols[i], &cols[j]);
                sum += c;
                n += 1;
                lo = lo.min(c);
            }
        }
        push(
            &mut m,
            &format!("corr_sites_{label}_mean"),
            sum / n.max(1) as f64,
        );
        push(&mut m, &format!("corr_sites_{label}_min"), lo);
    }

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
fn parallel_map<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(4, |c| c.get())
        .min(n.max(1));
    let mut out: Vec<(usize, T)> = Vec::new();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut local = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::SeqCst);
                        if i >= n {
                            break;
                        }
                        local.push((i, f(i)));
                    }
                    local
                })
            })
            .collect();
        for h in handles {
            out.extend(h.join().expect("worker panicked"));
        }
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, t)| t).collect()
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
    let package = read_package(dir)?;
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
            ..Default::default()
        },
        pair_stats.as_ref(),
    )?;
    fs::write(format!("{out}/params.txt"), params.to_text()).map_err(|e| e.to_string())?;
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
    let m_train = metrics(
        &Series {
            first_day: train_first,
            values: &train_det,
            units: u,
        },
        w,
        ref_p,
    );
    let m_test = metrics(
        &Series {
            first_day: test_first,
            values: &test_det,
            units: u,
        },
        w,
        ref_p,
    );

    // Synthetic realisations of the test years, continuing from the end of the training years.
    let generator = Generator::new(params.clone());
    let hist_days = 400usize;
    let hist_first = train_to + 1 - hist_days as i64;
    let (hist, _) = slice_days(&package.values, package.first_day, u, hist_first, train_to);
    let base =
        generator.from_history(train_to + 1, &detrended(hist, u, hist_first, &params), 0.7)?;
    let test_days = (test_to - train_to) as usize; // generate from the day after training to the end of test
    let gen_member = |k: usize, climate: Option<&ClimateChange>| -> Vec<f32> {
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
        debug_assert_eq!(g.days, test_days);
        g.values
    };
    let started = std::time::Instant::now();
    let syn: Vec<Vec<f32>> = parallel_map(members, |k| gen_member(k, None));
    println!(
        "generated {members} realisations in {:.1} s",
        started.elapsed().as_secs_f64()
    );
    let skip = (test_from - (train_to + 1)) as usize; // gap between training end and test start, days
    let syn_metrics: Vec<Metrics> = parallel_map(members, |k| {
        let vals = &syn[k][skip * u * VARS..];
        metrics(
            &Series {
                first_day: test_from,
                values: vals,
                units: u,
            },
            w,
            ref_p,
        )
    });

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
    fs::write(format!("{out}/validation.md"), &report).map_err(|e| e.to_string())?;
    println!("{report}");
    let _ = write_package;
    Ok(())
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
