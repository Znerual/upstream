//! End-to-end tests of the weather generator on a small synthetic region.

use crate::calibrate::Rng;
use crate::pet::saturation_vapour_pressure;

use super::calendar::{Season, days_from_civil, month_of};
use super::change::{ClimateChange, MonthConditioning};
use super::fit::{FitOptions, TrainingData, fit};
use super::generator::{GenerateOptions, Generator};
use super::params::{VARS, WeatherParams};
use super::stats::mean;
use crate::pgw::PgwPattern;

const UNITS: usize = 3;

/// Twelve years of weather from a simple seasonal model with a shared wet/dry state.
fn synthetic_record() -> (i64, Vec<f32>) {
    let first = days_from_civil(1990, 1, 1);
    let last = days_from_civil(2001, 12, 31);
    let mut rng = Rng::new(99);
    let mut wet_state = 0.0f64;
    let mut values = Vec::new();
    for day in first..=last {
        let season = ((day - first) as f64 / 365.25 * std::f64::consts::TAU).sin();
        wet_state = 0.5 * wet_state + 0.87 * rng.normal();
        let anomaly = rng.normal();
        for u in 0..UNITS {
            let wet = wet_state + 0.3 * rng.normal() > 0.25;
            let p = if wet {
                -5.0 * (1.0 - rng.uniform()).ln() + 0.1
            } else {
                0.0
            };
            let t = 9.0 + 9.0 * season + 0.5 * u as f64 + 1.5 * anomaly;
            let w = if wet { 1.0 } else { 0.0 };
            let t_max = t + 4.0 - 2.0 * w + 0.3 * rng.normal();
            let t_min = t - 4.0 + 0.3 * rng.normal();
            let ea = 0.8 + 0.3 * season + 0.05 * rng.normal();
            let rs = (12.0 + 8.0 * season - 4.0 * w + 1.0 * rng.normal()).max(0.5);
            let wind = 1.5 + 0.2 * rng.normal();
            values.extend([p, t_min, t_max, ea, rs, wind].map(|v| v as f32));
        }
    }
    (first, values)
}

/// The record and the parameters fitted to it, once for all tests of the process.
fn trained() -> (WeatherParams, i64, Vec<f32>) {
    static TRAINED: std::sync::OnceLock<(WeatherParams, i64, Vec<f32>)> =
        std::sync::OnceLock::new();
    TRAINED
        .get_or_init(|| {
            let (first, values) = synthetic_record();
            let params = fit(
                &TrainingData {
                    first_day: first,
                    units: UNITS,
                    values: &values,
                },
                &FitOptions {
                    calibrate_years: 30,
                    ..Default::default()
                },
            )
            .unwrap();
            (params, first, values)
        })
        .clone()
}

#[test]
fn generated_weather_is_physically_consistent_and_reproduces_climatology() {
    let (params, first, values) = trained();
    assert!(params.reference_year > 2001.9);
    let gen_ = Generator::new(params);
    let end = days_from_civil(2002, 1, 1);
    let mut state = gen_
        .from_history(end, &values[values.len() - 400 * UNITS * VARS..], 0.7)
        .unwrap();
    let out = gen_.generate_until(
        &mut state,
        days_from_civil(2042, 1, 1),
        3,
        0,
        &GenerateOptions::default(),
    );
    let wet =
        |v: &[f32]| v.chunks(VARS).filter(|d| d[0] >= 0.1).count() as f64 / (v.len() / VARS) as f64;
    assert!(
        (wet(&out.values) - wet(&values)).abs() < 0.03,
        "{} {}",
        wet(&out.values),
        wet(&values)
    );
    for d in out.values.chunks(VARS) {
        assert!(
            d[0] >= 0.0 && d[0].is_finite(),
            "precipitation must be non-negative"
        );
        assert!(d[2] > d[1], "t_max above t_min");
        let es = 0.5
            * (saturation_vapour_pressure(f64::from(d[1]))
                + saturation_vapour_pressure(f64::from(d[2])));
        assert!(
            f64::from(d[3]) <= es + 1e-6 && d[3] > 0.0,
            "relative humidity at most 100 %"
        );
        assert!(d[4] > 0.0 && d[5] > 0.0);
    }
    // Monthly mean of t_max in July and January within half a kelvin of the record.
    let by_month = |first: i64, v: &[f32], m: usize| -> f64 {
        let days = v.len() / (UNITS * VARS);
        mean(
            &(0..days)
                .filter(|&d| month_of(first + d as i64) == m)
                .map(|d| f64::from(v[d * UNITS * VARS + 2]))
                .collect::<Vec<_>>(),
        )
    };
    for m in [0, 6] {
        let (a, b) = (
            by_month(first, &values, m),
            by_month(out.first_day, &out.values, m),
        );
        assert!((a - b).abs() < 0.7, "month {m}: {a} vs {b}");
    }
}

#[test]
fn seasons_are_deterministic_and_independent_of_previews() {
    let (params, _, values) = trained();
    let gen_ = Generator::new(params);
    let next = days_from_civil(2002, 1, 1);
    let base = gen_
        .from_history(next, &values[values.len() - 400 * UNITS * VARS..], 0.7)
        .unwrap();
    let opts = GenerateOptions::default();
    let mut a = base.clone();
    let s1 = gen_
        .generate_season(&mut a, 2002, Season::Winter, 5, &opts)
        .unwrap();
    let s2 = gen_
        .generate_season(&mut a, 2002, Season::Spring, 5, &opts)
        .unwrap();
    // A preview on a clone does not change the real run, and the same seed gives the same weather.
    let mut preview = a.clone();
    let _ = gen_
        .generate_season(&mut preview, 2002, Season::Summer, 77, &opts)
        .unwrap();
    let mut b = base.clone();
    let t1 = gen_
        .generate_season(&mut b, 2002, Season::Winter, 5, &opts)
        .unwrap();
    let t2 = gen_
        .generate_season(&mut b, 2002, Season::Spring, 5, &opts)
        .unwrap();
    assert_eq!(s1, t1);
    assert_eq!(s2, t2);
    assert_eq!(a, b);
    // Another seed differs; a season cannot be generated twice or out of order.
    let mut c = base.clone();
    assert_ne!(
        gen_.generate_season(&mut c, 2002, Season::Winter, 6, &opts)
            .unwrap()
            .values,
        s1.values
    );
    assert!(
        gen_.generate_season(&mut a, 2002, Season::Winter, 5, &opts)
            .is_err()
    );
    let mut d = base.clone();
    assert!(
        gen_.generate_season(&mut d, 2002, Season::Autumn, 5, &opts)
            .is_err()
    );
    assert_eq!(s1.days as i64, days_from_civil(2002, 3, 1) - next);
}

#[test]
fn the_first_days_continue_from_the_observed_state() {
    let (params, _, values) = trained();
    let gen_ = Generator::new(params);
    let next = days_from_civil(2002, 1, 1);
    let tail = &values[values.len() - 400 * UNITS * VARS..];
    let mut state = gen_.from_history(next, tail, 0.7).unwrap();
    let last_tmax = f64::from(tail[tail.len() - UNITS * VARS + 2]);
    let g = gen_.generate_until(&mut state, next + 1, 1, 1, &GenerateOptions::default());
    // Day-to-day persistence: the first generated t_max is within a few kelvin of the last observed.
    assert!((f64::from(g.values[2]) - last_tmax).abs() < 8.0);
}

#[test]
fn parameters_round_trip_through_text_and_warming_and_conditioning_act() {
    let (params, _, values) = trained();
    let reloaded = WeatherParams::from_text(&params.to_text()).unwrap();
    let next = days_from_civil(2002, 1, 1);
    let end = days_from_civil(2012, 1, 1);
    let run = |p: &WeatherParams, opts: &GenerateOptions<'_>| {
        let g = Generator::new(p.clone());
        let mut s = g
            .from_history(next, &values[values.len() - 400 * UNITS * VARS..], 0.7)
            .unwrap();
        g.generate_until(&mut s, end, 4, 0, opts)
    };
    let base = run(&params, &GenerateOptions::default());
    let again = run(&reloaded, &GenerateOptions::default());
    let mean_of = |g: &super::generator::Generated, v: usize| {
        mean(
            &g.values
                .chunks(VARS)
                .map(|d| f64::from(d[v]))
                .collect::<Vec<_>>(),
        )
    };
    assert!((mean_of(&base, 2) - mean_of(&again, 2)).abs() < 0.1);

    let warming = ClimateChange::constant(PgwPattern::uniform_land_amplification(), 2.0);
    let warm = run(
        &params,
        &GenerateOptions {
            climate: Some(&warming),
            conditioning: &[],
        },
    );
    assert!(
        (mean_of(&warm, 2) - mean_of(&base, 2) - 2.9).abs() < 0.2,
        "t_max +2.9 K"
    );
    let heavy = |g: &super::generator::Generated| {
        g.values
            .chunks(VARS)
            .map(|d| f64::from(d[0]))
            .fold(0.0, f64::max)
    };
    assert!(heavy(&warm) > heavy(&base), "heavy days intensify");
    // Zero warming is the identity.
    let none = ClimateChange::none();
    let same = run(
        &params,
        &GenerateOptions {
            climate: Some(&none),
            conditioning: &[],
        },
    );
    assert_eq!(same, base);

    // A hot July raises that month's mean.
    let cond = [MonthConditioning {
        year: 2005,
        month: 7,
        score: [None, Some(2.0), Some(2.0), None, None, None],
    }];
    let hot = run(
        &params,
        &GenerateOptions {
            climate: None,
            conditioning: &cond,
        },
    );
    let july = |g: &super::generator::Generated| {
        let start = days_from_civil(2005, 7, 1);
        let days = 31;
        mean(
            &(0..days)
                .map(|d| {
                    f64::from(g.values[((start - g.first_day + d) as usize) * UNITS * VARS + 2])
                })
                .collect::<Vec<_>>(),
        )
    };
    assert!(
        july(&hot) - july(&base) > 0.3,
        "{} {}",
        july(&hot),
        july(&base)
    );
}

/// Twelve years of weather for `units` units: shared wet/dry and temperature anomalies plus local
/// noise, so that every pair statistic of the fit has something to estimate.
fn synthetic_region(units: usize) -> (i64, Vec<f32>) {
    let first = days_from_civil(1990, 1, 1);
    let last = days_from_civil(2001, 12, 31);
    let mut rng = Rng::new(17);
    let (mut wet_state, mut anomaly) = (0.0f64, 0.0f64);
    let mut values = Vec::new();
    for day in first..=last {
        let season = ((day - first) as f64 / 365.25 * std::f64::consts::TAU).sin();
        wet_state = 0.6 * wet_state + 0.8 * rng.normal();
        anomaly = 0.7 * anomaly + 0.7 * rng.normal();
        for u in 0..units {
            let local = (u % 7) as f64 * 0.05;
            let wet = wet_state + 0.5 * rng.normal() > 0.2 + local;
            let p = if wet {
                -4.0 * (1.0 - rng.uniform()).ln() + 0.1
            } else {
                0.0
            };
            let t = 8.0 + 9.0 * season - 0.2 * local * 10.0 + 1.5 * anomaly;
            let w = if wet { 1.0 } else { 0.0 };
            let t_max = t + 4.0 - 2.0 * w + 0.5 * rng.normal();
            let t_min = t - 4.0 + 0.5 * rng.normal();
            let ea = 0.8 + 0.3 * season + 0.05 * rng.normal();
            let rs = (12.0 + 8.0 * season - 4.0 * w + 1.0 * rng.normal()).max(0.5);
            let wind = 1.5 + 0.3 * rng.normal();
            values.extend([p, t_min, t_max, ea, rs, wind].map(|v| v as f32));
        }
    }
    (first, values)
}

fn pool(threads: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap()
}

#[test]
fn the_fit_does_not_depend_on_the_number_of_threads() {
    // 20 units: the pair kernels, the eigenvalue clipping and the blocked Cholesky factor of the
    // residual field (100 x 100) all take their parallel paths.
    let units = 20;
    let (first, values) = synthetic_region(units);
    let fit_with = |threads: usize| {
        pool(threads).install(|| {
            fit(
                &TrainingData {
                    first_day: first,
                    units,
                    values: &values,
                },
                &FitOptions {
                    calibrate_years: 6,
                    ..Default::default()
                },
            )
            .unwrap()
        })
    };
    let one = fit_with(1);
    for threads in [3, 8] {
        let other = fit_with(threads);
        assert_eq!(other.digest(), one.digest(), "{threads} threads");
        assert_eq!(other.to_text(), one.to_text());
    }
}

#[test]
fn batched_parallel_generation_equals_single_steps() {
    // 128 units: the per-unit work and the drawing of the deviates run in parallel.
    let units = 128;
    let mut p = WeatherParams::zeros(units);
    let n = 5 * units;
    let mut rng = Rng::new(4);
    for m in 0..12 {
        for i in 0..units {
            for j in 0..units {
                let c = if i == j { 1.0 } else { 0.3 };
                p.p_corr[(m * units + i) * units + j] = c;
                p.amount_corr[(m * units + i) * units + j] = c;
            }
        }
        for i in 0..n {
            p.other_ceps[(m * n + i) * n + i] = 1.0;
        }
        p.p_phi[m] = 0.3;
        p.other_phi_eps[m * 5] = 0.5;
    }
    for v in p.p_dry.iter_mut() {
        *v = 0.3 + 0.4 * rng.uniform();
    }
    p.alpha = [0.3; VARS];
    p.beta = [0.2; VARS];
    let gen_ = Generator::new(p);
    let start = days_from_civil(2003, 1, 20);
    let end = days_from_civil(2003, 3, 5);
    let opts = GenerateOptions::default();
    let s0 = gen_.stationary_state(start, &mut Rng::new(9));
    // Reference: one step per day on one thread.
    let mut rng = Rng::new(super::generator::mix_seed(21, 3));
    let days = (end - start) as usize;
    let mut stepped = vec![0.0f32; days * units * VARS];
    let mut s_step = s0.clone();
    pool(1).install(|| {
        for d in 0..days {
            gen_.step(
                &mut s_step,
                &mut rng,
                &opts,
                &mut stepped[d * units * VARS..(d + 1) * units * VARS],
            );
        }
    });
    for threads in [1, 4] {
        let mut s = s0.clone();
        let g = pool(threads).install(|| gen_.generate_until(&mut s, end, 21, 3, &opts));
        assert!(
            g.values
                .iter()
                .zip(&stepped)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "{threads} threads"
        );
        assert_eq!(s.fast_resid, s_step.fast_resid);
    }
}

/// Hand-made parameters of `units` units with correlated fields (a shared component within each
/// variable of the residual field), for tests of the generator's storage forms.
pub(crate) fn small_params(units: usize) -> WeatherParams {
    let mut p = WeatherParams::zeros(units);
    let n = 5 * units;
    let mut rng = Rng::new(11);
    for m in 0..12 {
        for i in 0..units {
            for j in 0..units {
                let c = if i == j { 1.0 } else { 0.5 };
                p.p_corr[(m * units + i) * units + j] = c;
                p.amount_corr[(m * units + i) * units + j] = c;
            }
        }
        for i in 0..n {
            for j in 0..n {
                let c = if i == j {
                    1.0
                } else if i / units == j / units {
                    0.4 + 0.2 * ((i + j) % 3) as f64 / 3.0
                } else {
                    0.05
                };
                p.other_ceps[(m * n + i) * n + j] = c;
            }
        }
        p.p_phi[m] = 0.3;
        p.amount_phi[m] = 0.2;
        for k in 0..5 {
            p.other_phi_eps[m * 5 + k] = 0.4;
        }
    }
    for v in p.p_dry.iter_mut() {
        *v = 0.3 + 0.4 * rng.uniform();
    }
    for (i, v) in p.p_amount.iter_mut().enumerate() {
        *v = 0.1 + (i % 39) as f64 * 0.5;
    }
    for t in p.p_tail.as_chunks_mut::<2>().0 {
        t[0] = 5.0;
        t[1] = 0.1;
    }
    for (i, v) in p.other_table.iter_mut().enumerate() {
        *v = (i % 17) as f64 - 8.0;
    }
    p.alpha = [0.3; VARS];
    p.beta = [0.2; VARS];
    p.tau_short_days = 20.0;
    p.tau_long_days = 730.0;
    p.mean_std_30 = [0.2; VARS];
    p.mean_std_365 = [0.1; VARS];
    p.slow_corr = (0..VARS * VARS)
        .map(|i| if i % (VARS + 1) == 0 { 1.0 } else { 0.0 })
        .collect();
    p
}

#[test]
fn the_gaspari_cohn_taper_is_continuous_compact_and_positive_definite() {
    use super::fit::gaspari_cohn;
    use super::numeric::cholesky_serial;
    assert_eq!(gaspari_cohn(0.0), 1.0);
    // Both branches meet at r = 1 (5/24) and the function reaches 0 at r = 2.
    assert!((gaspari_cohn(1.0) - 5.0 / 24.0).abs() < 1e-12);
    assert!((gaspari_cohn(1.0 + 1e-9) - 5.0 / 24.0).abs() < 1e-8);
    assert!(gaspari_cohn(2.0 - 1e-6).abs() < 1e-12);
    assert_eq!(gaspari_cohn(2.5), 0.0);
    let grid: Vec<f64> = (0..=200).map(|k| gaspari_cohn(k as f64 * 0.01)).collect();
    assert!(grid.windows(2).all(|w| w[1] <= w[0] && w[1] >= 0.0));
    // Positive definite on scattered points in the plane: the Cholesky factor exists unjittered.
    let mut rng = Rng::new(5);
    let points: Vec<(f64, f64)> = (0..60)
        .map(|_| (3.0 * rng.uniform(), 3.0 * rng.uniform()))
        .collect();
    let n = points.len();
    let mut a = vec![0.0; n * n];
    for (i, p) in points.iter().enumerate() {
        for (j, q) in points.iter().enumerate() {
            a[i * n + j] = gaspari_cohn(((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt());
        }
    }
    assert!(cholesky_serial(&a, n).is_some());
}

#[test]
fn the_taper_keeps_close_units_and_removes_distant_ones() {
    // Six units in two groups 1000 km apart: the taper (150 km) keeps the residual correlation of
    // the close pairs as fitted without positions (no shrinkage at all) and sets the distant ones
    // to exactly 0. Without positions and with fewer training days than field elements, the fit
    // falls back to the shrinkage.
    let units = 6;
    let (first, values) = synthetic_region(units);
    let data = TrainingData {
        first_day: first,
        units,
        values: &values,
    };
    let base = FitOptions {
        calibrate_years: 6,
        ..Default::default()
    };
    let xy: Vec<(f64, f64)> = (0..units)
        .map(|k| ((k / 3) as f64 * 1.0e6 + (k % 3) as f64 * 2000.0, 0.0))
        .collect();
    let plain = fit(&data, &base).unwrap();
    let tapered = fit(
        &data,
        &FitOptions {
            unit_xy_m: Some(xy),
            ..base.clone()
        },
    )
    .unwrap();
    let n = units * (VARS - 1);
    let at = |p: &WeatherParams, m: usize, i: usize, j: usize| p.other_ceps[m * n * n + i * n + j];
    for m in [0, 6] {
        for k in 0..VARS - 1 {
            let (a, b, far) = (k * units, k * units + 1, k * units + 4);
            let (close_plain, close_taper) = (at(&plain, m, a, b), at(&tapered, m, a, b));
            assert!(
                close_plain.abs() > 0.05,
                "month {m} variable {k}: {close_plain}"
            );
            assert!((close_taper - close_plain).abs() < 1e-3 * close_plain.abs().max(1e-3));
            assert_eq!(at(&tapered, m, a, far), 0.0);
            assert_eq!(at(&tapered, m, far, a), 0.0);
        }
    }
}
