//! Tests of the climate of the game on a small synthetic package: 12 years of weather (1990 to
//! 2001) on three units, the real scenario baseline, observed temperature and CO2 of the
//! repository and a weather generator trained on the synthetic record.

use std::sync::OnceLock;

use upstream_game::turn::Event;
use upstream_sim::{
    basin::BasinParams,
    calibrate::Rng,
    climate_delta::{PatternTable, Undercatch},
    land::Params as LandParams,
    observe::ensemble::Weather,
    river::Reach,
    weather::{
        calendar::days_from_civil,
        fit::{FitOptions, TrainingData, fit},
        params::VARS,
    },
};

use super::*;
use crate::{
    game::{DEFAULT_WARMUP_YEARS, Game},
    package::{Package, VARIABLES},
};

const UNITS: usize = 3;

const PATTERN_HEADER: &str = "unit,month,quantity,mean,sd,min,max,models";

/// Twelve years of weather from a seasonal model with a shared wet/dry state (the record).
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

/// Trained generator parameters of the synthetic record (fitted once for all tests).
fn weather_text() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| {
        let (first, values) = synthetic_record();
        fit(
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
        .unwrap()
        .to_text()
    })
}

/// Pattern table with the same simple pattern for every month: t_min and t_max rise 1.3 K per K of
/// global warming, light-day precipitation changes by -2 % per K, heavy days by +6 % per K,
/// relative humidity by -1 % per K.
fn pattern_text() -> String {
    let mut s = format!("{PATTERN_HEADER}\n*,0,heavy_day_mm,15,0,15,15,4\n");
    for (name, value) in [
        ("t_min", 1.3),
        ("t_max", 1.3),
        ("relative_humidity", -0.01),
        ("vapour_pressure", 0.07),
        ("precipitation", 0.0),
        ("precipitation_light", -0.02),
        ("precipitation_heavy", 0.06),
    ] {
        for m in 1..=12 {
            s.push_str(&format!("*,{m},{name},{value},0,{value},{value},4\n"));
        }
    }
    s
}

/// Heavy-day shares and land parameters of the synthetic package, as `export_climate` writes them.
fn perturbation_tables() -> (String, String) {
    let (first, forcing) = synthetic_record();
    let n = forcing.len() / (UNITS * VARIABLES);
    let months: Vec<u8> = (0..n)
        .map(|d| crate::time::date_of(first + d as i64).month as u8)
        .collect();
    let table = PatternTable::parse(&pattern_text()).unwrap();
    let share = crate::climate_export::heavy_share_csv(&table, &months, &forcing, UNITS).unwrap();
    let land = LandParams::default();
    let land = vec![
        Undercatch {
            snow_correction: land.snow_correction,
            rain_correction: land.rain_correction,
            t_rain: land.t_rain,
            t_snow: land.t_snow,
        };
        UNITS
    ];
    (share, crate::climate_export::land_params_csv(&land))
}

/// A country's greenhouse-gas history in MtCO2e (rounded values of a small European country; the
/// real table is built by `upstream-cli climate emissions`), ending in 2023 like PRIMAP-hist.
const PLAYER_HISTORY: &str = "year,mt_co2e,world_mt_co2e\n1950,36,10000\n1970,66,25000\n1990,80,38000\n2005,95,45000\n2014,77,50000\n2023,70,53000\n";

fn data() -> ClimateData {
    let (heavy_share, land_params) = perturbation_tables();
    let mut config = include_str!("../../../../regions/common/climate_game.toml").to_string();
    config.push_str(
        "\n[region]\nplayer_share = 0.0013\nai_shares = { neighbours = 0.0286, major_economies = 0.5593, rest_of_world = 0.4106 }\n",
    );
    ClimateData {
        config: toml::from_str(&config).unwrap(),
        scenario: include_str!("../../../upstream-sim/tests/data/rcmip_v5_1_0_world_1750_2100.csv")
            .to_string(),
        observed_temperature: include_str!("../../../../regions/common/gmt_observed.csv")
            .to_string(),
        observed_co2: include_str!("../../../../regions/common/co2_observed.csv").to_string(),
        patterns: pattern_text(),
        heavy_share: Some(heavy_share),
        land_params: Some(land_params),
        player_emissions: PLAYER_HISTORY.to_string(),
        weather_params: Some(weather_text().as_bytes().to_vec()),
        weather_downscale: None,
    }
}

pub(crate) fn package() -> Package {
    let (first, forcing) = synthetic_record();
    let n = forcing.len() / (UNITS * VARIABLES);
    let dates: Vec<Date> = (0..n)
        .map(|d| crate::time::date_of(first + d as i64))
        .collect();
    let reaches = vec![
        Reach {
            downstream: Some(2),
            area_km2: 12.0,
            length_km: 4.0,
        },
        Reach {
            downstream: Some(2),
            area_km2: 8.0,
            length_km: 3.0,
        },
        Reach {
            downstream: None,
            area_km2: 5.0,
            length_km: 2.0,
        },
    ];
    let geometry = [(900.0, 700.0), (850.0, 650.0), (700.0, 600.0)]
        .into_iter()
        .map(|(m, o)| upstream_sim::basin::UnitGeometry {
            mean_elevation_m: m,
            outlet_elevation_m: o,
        })
        .collect();
    Package {
        reaches,
        geometry,
        links: Vec::new(),
        outlet: 2,
        params: BasinParams {
            land: LandParams::default(),
            velocity_ms: 0.8,
        },
        aquifer: None,
        karst: None,
        dates,
        forcing,
        elevation_m: vec![900.0, 850.0, 700.0],
        latitude_deg: vec![47.6, 47.8, 48.0],
        karst_share: vec![0.0; 3],
        percolation: None,
        precipitation_factor: None,
        height_bands: None,
        observed_m3s: vec![1.0; n],
        zones: None,
        owners: None,
        saline: Vec::new(),
        velocity_reference_km2: None,
        channel_routing_km2: None,
        local_store: false,
        local_store_exponent: 0.0,
        aquifer_pattern: None,
        pet_co2_rise: None,
        start: None,
        sites: Default::default(),
    }
}

fn record_end() -> Date {
    Date::new(2001, 12, 31)
}

/// A game on the synthetic package, with or without the climate.
fn game(with_climate: bool) -> Game {
    let mut g = Game::new(package(), DEFAULT_WARMUP_YEARS).unwrap();
    if with_climate {
        attach_synthetic(&mut g);
    }
    g
}

/// Gives a game on the synthetic package its climate.
pub(crate) fn attach_synthetic(g: &mut Game) {
    let start = g.current_date().unwrap().season_year();
    let mut c = ClimateGame::new(data(), UNITS, start, record_end()).unwrap();
    c.ensure_year(start).unwrap();
    // The tables of a collapse are there in every campaign; only a sandbox lever uses them.
    c.set_amoc_model(Some(amoc_model()));
    g.climate = Some(c);
}

/// The rules of the game with a plain pattern: -4 K, 20 % less precipitation in every month.
pub(crate) fn amoc_model() -> amoc::AmocModel {
    let mut pattern = String::from("quantity,month,mean\n");
    for (name, value) in [
        ("temperature", -4.0),
        ("precipitation", 0.8f64.ln()),
        ("relative_humidity", -0.02),
        ("solar_radiation", 0.03),
        ("wind", 0.08),
    ] {
        for m in 1..=12 {
            pattern.push_str(&format!("{name},{m},{value}\n"));
        }
    }
    amoc::AmocModel::parse(
        include_str!("../../../../regions/common/amoc.toml"),
        &pattern,
    )
    .unwrap()
}

/// Mean difference of the temperature over the days `days` of two packages, K.
fn cooling(a: &Package, b: &Package, days: std::ops::Range<usize>) -> f64 {
    let n = days.len() as f64;
    days.map(|d| t_mean(a, d, 0) - t_mean(b, d, 0)).sum::<f64>() / n
}

#[test]
fn a_collapse_cools_the_record_and_the_generated_weather_by_what_the_warming_does_not_hold() {
    let c = upstream_sim::amoc::Collapse {
        onset_year: 1992,
        strength: 1.0,
    };
    let (mut with, mut without) = (game(true), game(true));
    let first = with.current_date().unwrap().season_year();
    with.climate.as_mut().unwrap().set_collapse(Some(c), first);
    play_until(&mut with, Date::new(2030, 3, 1));
    play_until(&mut without, Date::new(2030, 3, 1));
    let day = |d: Date| {
        let dates = &with.package().dates;
        dates.iter().position(|x| *x == d).unwrap()
    };
    let year = |y: i32| day(Date::new(y, 3, 1))..day(Date::new(y, 12, 1));
    let climate = with.climate.as_ref().unwrap();
    let rules = &climate.amoc_model().unwrap().rules;
    assert_eq!(
        cooling(with.package(), without.package(), year(1991)),
        0.0,
        "before the onset"
    );
    // A record year in itself has no warming, so it takes the whole loss.
    let t = cooling(with.package(), without.package(), year(2000));
    assert!((t + 4.0 * rules.lost(c, 2000)).abs() < 1e-4, "{t}");
    // A generated year has lost a part with its warming.
    let dt = climate.warming_of_generated(2028).unwrap();
    assert!(dt > 0.2, "{dt}");
    let extra = rules.lost(c, 2028) - rules.contained_per_k.value * dt;
    let t = cooling(with.package(), without.package(), year(2028));
    assert!((t + 4.0 * extra).abs() < 1e-3, "{t} {extra}");
    let status = climate.amoc_status(2028).unwrap();
    assert!((status.seasons[0].1 + 4.0 * extra).abs() < 1e-6);
    assert!((status.contained - rules.contained_per_k.value * dt).abs() < 1e-9);
}

/// A record day that the collapse changed in the package is not changed a second time for the preview.
#[test]
fn played_record_days_lose_the_circulation_once() {
    use upstream_sim::observe::ensemble::Weather;
    let collapse = Some(upstream_sim::amoc::Collapse {
        onset_year: 1990,
        strength: 1.0,
    });
    // Both previews show the circulation of 1999; only one package holds the collapse already.
    let days = |before: bool| -> Vec<f64> {
        let mut g = game(true);
        if before {
            g.climate.as_mut().unwrap().set_collapse(collapse, 1990);
        }
        play_until(&mut g, Date::new(1999, 9, 1));
        let index = g
            .package()
            .dates
            .iter()
            .position(|d| *d == Date::new(1999, 9, 1));
        g.climate.as_mut().unwrap().amoc.collapse = collapse;
        let c = g.climate.as_ref().unwrap();
        let h = c
            .preview_history(g.package(), index.unwrap(), 1, 2)
            .unwrap();
        (0..h.years())
            .flat_map(|y| (0..365).map(move |d| (y, d)))
            .map(|(y, d)| h.day(y, d)[0].temperature)
            .collect()
    };
    let (a, b) = (days(true), days(false));
    assert!(a.len() > 365);
    for (a, b) in a.into_iter().zip(b) {
        assert!((a - b).abs() < 1.0e-4, "{a} {b}");
    }
}

#[test]
fn a_collapse_under_way_cannot_be_taken_back_and_is_told_three_times() {
    let mut g = game(true);
    let c = g.climate.as_mut().unwrap();
    let want = |onset_year, strength| {
        Some(upstream_sim::amoc::Collapse {
            onset_year,
            strength,
        })
    };
    assert_eq!(
        c.set_collapse(want(1980, 0.5), 1990).unwrap().onset_year,
        1990
    );
    assert_eq!(c.set_collapse(None, 1990), None, "not begun yet");
    let set = c.set_collapse(want(0, 0.0), 1990).unwrap();
    let lever = &c.amoc_model().unwrap().rules.lever;
    assert_eq!(
        (set.onset_year, set.strength),
        (lever.year_default, lever.strength_default),
        "zero means the default"
    );
    c.set_collapse(want(1995, 0.9), 1990);
    let mut told = Vec::new();
    for year in 1990..2060 {
        for _ in 0..4 {
            if let Some(m) = c.amoc_message(year) {
                told.push((year, m));
            }
        }
        if year >= 1995 {
            assert!(c.collapse_begun());
            assert_eq!(c.set_collapse(None, year), want(1995, 0.9));
        }
    }
    let years: Vec<i32> = told.iter().map(|t| t.0).collect();
    assert_eq!(years, [1995, 2020, 2045], "{told:?}");
}

/// Plays seasons until the next season starts on or after `date`; returns the reports.
fn play_until(g: &mut Game, date: Date) -> Vec<crate::game::SeasonReport> {
    let mut out = Vec::new();
    while g.current_date().is_some_and(|d| d < date) {
        out.push(g.advance_season().expect("season"));
    }
    out
}

fn t_mean(p: &Package, day: usize, unit: usize) -> f64 {
    let v = |k: usize| f64::from(p.forcing[(day * UNITS + unit) * VARIABLES + k]);
    0.5 * (v(1) + v(2))
}

#[test]
fn record_replays_unchanged_with_a_climate_and_warming_of_zero_is_the_identity() {
    let mut with = game(true);
    let mut without = game(false);
    // The last full record season is autumn 2001; the winter after it reaches into 2002.
    let a = play_until(&mut with, Date::new(2001, 12, 1));
    let b = play_until(&mut without, Date::new(2001, 12, 1));
    assert_eq!(a.len(), b.len());
    // The weather is the record bit for bit, and so is the run: the package has no land-cover layer,
    // so the game applies the stomatal effect of CO2 itself, but only for the rise against the
    // conditions of the weather, which is zero for every record day in its own year. The record
    // replays as the calibrated basin model (the run without a climate), bit for bit.
    let n = without.package().forcing.len();
    assert_eq!(with.package().forcing[..n], without.package().forcing[..n]);
    assert!(with.package().pet_co2_rise.is_some());
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(
            format!("{x:?}"),
            format!("{y:?}"),
            "season {} {:?}",
            x.year,
            x.season
        );
        assert!(x.balance_error_mm().abs() < 1e-6);
    }
    let c = with.climate.as_ref().unwrap();
    for year in 1990..=2001 {
        assert_eq!(
            c.warming_of_record_day(year, year),
            Some(0.0),
            "year {year}"
        );
    }
    // Warmed preview years of the record, read in their own year, equal the record.
    let p = with.package();
    let h = c.preview_history(p, with.cursor(), 1, 1).unwrap();
    assert!(h.years() > 0);
    // dt = 0 changes nothing, bit for bit.
    let mut v = p.forcing[..UNITS * VARS].to_vec();
    let before = v.clone();
    crate::time::warm_values(&mut v, 1, c.perturbation(), 0.0);
    assert_eq!(v, before);
    // A positive warming does change the day.
    crate::time::warm_values(&mut v, 1, c.perturbation(), 1.0);
    assert!(v[1] > before[1] + 1.0);
}

#[test]
fn continuation_starts_where_the_record_ends() {
    let mut g = game(true);
    play_until(&mut g, Date::new(2001, 12, 1));
    assert_eq!(g.current_date(), Some(Date::new(2001, 12, 1)));
    assert!(g.has_full_season());
    let winter = g.advance_season().unwrap();
    // Winter 2002 is December 2001 (record) plus January and February (generated).
    assert_eq!(winter.start, Date::new(2001, 12, 1));
    assert_eq!(winter.end, Date::new(2002, 2, 28));
    assert_eq!(winter.days, 31 + 31 + 28);
    let p = g.package();
    assert_eq!(p.dates.len(), p.forcing.len() / (UNITS * VARIABLES));
    assert_eq!(p.dates.len(), p.observed_m3s.len());
    assert!(
        p.dates.windows(2).all(|w| w[0].next_day() == w[1]),
        "no gap or overlap"
    );
    let first_generated = p
        .dates
        .iter()
        .position(|&d| d == Date::new(2002, 1, 1))
        .unwrap();
    assert!(p.observed_m3s[first_generated - 1] == 1.0 && p.observed_m3s[first_generated].is_nan());
    assert!(p.forcing.iter().all(|v| v.is_finite()));
    // The step across the boundary is no larger than the day-to-day steps of the record's last
    // winter, and the generated days continue the weather regime in their size.
    let mean_step = |from: usize, to: usize| -> f64 {
        (from..to)
            .map(|d| (t_mean(p, d + 1, 0) - t_mean(p, d, 0)).abs())
            .sum::<f64>()
            / (to - from) as f64
    };
    let across = (t_mean(p, first_generated, 0) - t_mean(p, first_generated - 1, 0)).abs();
    let inside_record = mean_step(first_generated - 60, first_generated - 1);
    let inside_generated = mean_step(first_generated, first_generated + 55);
    assert!(
        across < 5.0 * inside_record.max(1.0),
        "step across the end of the record {across} K"
    );
    assert!(
        inside_generated > 0.4 * inside_record && inside_generated < 2.5 * inside_record,
        "daily steps: record {inside_record}, generated {inside_generated}"
    );
    // The level continues too: mean temperature of the first generated month against the record's
    // December (same season, same units) within the interannual spread of this synthetic climate.
    let mean = |from: usize, to: usize| -> f64 {
        (from..to).map(|d| t_mean(p, d, 0)).sum::<f64>() / (to - from) as f64
    };
    assert!(
        (mean(first_generated, first_generated + 30) - mean(first_generated - 31, first_generated))
            .abs()
            < 6.0
    );
}

#[test]
fn the_game_runs_past_the_record_to_the_horizon_year_by_year() {
    let mut g = game(true);
    let reports = play_until(&mut g, Date::new(2008, 3, 1));
    let last = reports.last().unwrap();
    assert_eq!((last.season.name(), last.year), ("Winter", 2008));
    for r in &reports {
        assert!(
            r.balance_error_mm().abs() < 1e-6,
            "{} {}",
            r.year,
            r.season.name()
        );
        assert!(r.precipitation_mm.is_finite() && r.discharge_mm.is_finite());
        if r.start >= Date::new(2002, 1, 1) {
            assert_eq!(
                r.observed_days, 0,
                "generated days have no observed discharge"
            );
        }
    }
    let c = g.climate.as_ref().unwrap();
    // One engine step per game year, from the start year to the year being played.
    let years: Vec<i32> = c.records().iter().map(|r| r.year).collect();
    assert_eq!(years, (1990..=2008).collect::<Vec<_>>());
    assert!(c.can_run(Date::new(2100, 9, 1)) && !c.can_run(Date::new(2100, 12, 1)));
}

#[test]
fn generated_weather_is_deterministic_in_the_seed() {
    let run = |seed: u64| {
        let mut g = game(true);
        g.knowledge.seed = seed;
        play_until(&mut g, Date::new(2004, 3, 1));
        g.package().forcing.clone()
    };
    let (a, b, c) = (run(5), run(5), run(6));
    assert_eq!(a, b, "same seed, same weather");
    assert_ne!(a, c, "another seed gives other weather");
}

#[test]
fn identity_change_factors_give_the_generator_weather() {
    use upstream_sim::weather::downscale::Downscale;
    let identity = Downscale {
        parents: UNITS,
        parent: (0..UNITS).collect(),
        weight: vec![1.0; UNITS],
        factor: vec![[[1.0, 0.0, 0.0, 1.0, 1.0, 1.0]; 12]; UNITS],
    };
    let (mut p0, mut p1) = (package(), package());
    let mut plain = Continuation::new(weather_text().as_bytes()).unwrap();
    let mut mapped =
        Continuation::with_downscale(weather_text().as_bytes(), Some(&identity.to_csv())).unwrap();
    assert_eq!(mapped.units(), UNITS);
    plain.extend_one_season(&mut p0, &[], 0.0, 3).unwrap();
    mapped.extend_one_season(&mut p1, &[], 0.0, 3).unwrap();
    assert_eq!(p0.dates, p1.dates);
    for (k, (a, b)) in p0.forcing.iter().zip(&p1.forcing).enumerate() {
        // The table keeps the minimum temperature at or below the maximum.
        if k % VARIABLES == 1 || k % VARIABLES == 2 {
            continue;
        }
        assert!(
            (a - b).abs() <= 1e-5 * a.abs().max(1.0),
            "value {k}: {a} {b}"
        );
    }
    // A table of another generator is refused.
    let other = Downscale {
        parents: UNITS + 1,
        ..identity
    };
    assert!(
        Continuation::with_downscale(weather_text().as_bytes(), Some(&other.to_csv())).is_err()
    );
}

#[test]
fn warming_shifts_generated_weather_by_the_pattern() {
    // The same season generated twice, with and without 2 K of warming: the generator's noise is
    // the same, so the temperatures differ by the pattern times the warming.
    let mut p0 = package();
    let mut p1 = package();
    let mut a = Continuation::new(weather_text().as_bytes()).unwrap();
    let mut b = Continuation::new(weather_text().as_bytes()).unwrap();
    let patterns = ClimateGame::new(data(), UNITS, 1990, record_end())
        .unwrap()
        .perturbation()
        .to_vec();
    a.extend_one_season(&mut p0, &patterns, 0.0, 3).unwrap();
    b.extend_one_season(&mut p1, &patterns, 2.0, 3).unwrap();
    let n0 = package().dates.len();
    let days = p0.dates.len() - n0;
    assert!(days > 50);
    let mean = |p: &Package, k: usize| {
        (n0..n0 + days)
            .flat_map(|d| (0..UNITS).map(move |u| (d, u)))
            .map(|(d, u)| f64::from(p.forcing[(d * UNITS + u) * VARIABLES + k]))
            .sum::<f64>()
            / (days * UNITS) as f64
    };
    for k in [1, 2] {
        let shift = mean(&p1, k) - mean(&p0, k);
        assert!(
            (shift - 2.6).abs() < 0.05,
            "temperature {k} shifted by {shift} K, expected 2.6"
        );
    }
    // Relative humidity falls by 1 % per K on top of constant relative humidity, so the vapour
    // pressure rises less than saturation: more than 0, less than 2 * 7 % per K.
    assert!(mean(&p1, 3) > mean(&p0, 3));
}

#[test]
fn emissions_ledger_bookkeeping_adds_up_and_cuts_lower_the_temperature() {
    let mut cut = game(true);
    let mut base = game(true);
    cut.climate.as_mut().unwrap().set_multiplier(0.2);
    // Eighteen game years, 1990 to 2007: the cut runs from the start year on.
    play_until(&mut cut, Date::new(2008, 3, 1));
    play_until(&mut base, Date::new(2008, 3, 1));
    let (c, b) = (
        cut.climate.as_ref().unwrap(),
        base.climate.as_ref().unwrap(),
    );
    let share = c.player_share();
    // (1990 was run before the multiplier was set.)
    for r in c.records().iter().filter(|r| r.year > 1990) {
        // World CO2 = baseline * (1 + share * weight * (multiplier - 1)), no AI reaction yet.
        let expected = r.baseline_co2_gt * (1.0 + share * c.weight() * (0.2 - 1.0));
        assert!(
            (r.world_co2_gt - expected).abs() < 1e-9,
            "{}: {} against {expected}",
            r.year,
            r.world_co2_gt
        );
        assert!((r.player_mt - 0.2 * r.player_bau_mt).abs() < 1e-9);
    }
    for r in b.records() {
        assert!(
            (r.world_co2_gt - r.baseline_co2_gt).abs() < 1e-12,
            "no cut, no deviation"
        );
        assert_eq!(r.effect_k, 0.0);
    }
    let last = c.records().last().unwrap();
    assert!(
        last.effect_k < 0.0,
        "cut lowers the temperature: {}",
        last.effect_k
    );
    // At real size the same cut is tiny: the game weight multiplies the effect.
    assert!(last.real_effect_k < 0.0 && last.real_effect_k.abs() < last.effect_k.abs() / 10.0);
    // Emissions index against the start year follows the business-as-usual path times the cut.
    let year = 2005;
    let expected =
        c.record(year).unwrap().player_bau_mt / c.record(1990).unwrap().player_bau_mt * 0.2;
    assert!((c.emissions_index(year) - expected).abs() < 1e-9 + 0.0 * year as f64);
}

#[test]
fn land_change_of_peat_soils_enters_the_country_emissions() {
    let mut land = ClimateGame::new(data(), UNITS, 1990, record_end()).unwrap();
    let mut base = ClimateGame::new(data(), UNITS, 1990, record_end()).unwrap();
    // Rewetting about 1,000 ha of drained grassland peat: 1000 x (10.8 - 29.5) t CO2e a year.
    let mt = 1000.0 * (10.8 - 29.5) / 1.0e6;
    land.set_land_change_mt(mt);
    assert_eq!(land.land_change_mt(), mt);
    land.ensure_year(2030).unwrap();
    base.ensure_year(2030).unwrap();
    let (r, b) = (land.record(2030).unwrap(), base.record(2030).unwrap());
    assert!(
        (r.player_mt - (b.player_mt + mt)).abs() < 1e-9,
        "{} {}",
        r.player_mt,
        b.player_mt
    );
    assert_eq!(r.land_mt, mt);
    assert_eq!(r.multiplier, 1.0, "the law's multiplier is unchanged");
    assert!(r.world_co2_gt < b.world_co2_gt);
    assert!(r.effect_k <= 0.0);
    // Draining raises them.
    land.set_land_change_mt(-mt);
    land.ensure_year(2031).unwrap();
    base.ensure_year(2031).unwrap();
    assert!(land.record(2031).unwrap().player_mt > base.record(2031).unwrap().player_mt);
}

#[test]
fn a_cut_before_the_last_observed_year_still_shows_in_the_later_warming() {
    // Anchoring at the run without deviations: the game temperature after 2025 is lower when the
    // player cut earlier, although the record years themselves are observed.
    let mut cut = ClimateGame::new(data(), UNITS, 1990, record_end()).unwrap();
    let mut base = ClimateGame::new(data(), UNITS, 1990, record_end()).unwrap();
    cut.set_multiplier(0.0);
    cut.ensure_year(2040).unwrap();
    base.ensure_year(2040).unwrap();
    assert_eq!(
        cut.record(2020).unwrap().temperature_k,
        base.record(2020).unwrap().temperature_k,
        "observed years are replayed"
    );
    assert!(
        cut.record(2040).unwrap().temperature_k < base.record(2040).unwrap().temperature_k - 0.02
    );
    // And the warming of the weather follows: generated weather of 2040 is cooler with the cut.
    assert!(cut.warming_of_generated(2040).unwrap() < base.warming_of_generated(2040).unwrap());
}

#[test]
fn engine_advances_once_per_year_and_is_idempotent() {
    let mut c = ClimateGame::new(data(), UNITS, 1990, record_end()).unwrap();
    c.ensure_year(1995).unwrap();
    assert_eq!(c.records().len(), 6);
    c.ensure_year(1993).unwrap();
    c.ensure_year(1995).unwrap();
    assert_eq!(c.records().len(), 6);
    assert_eq!(c.last_year(), Some(1995));
    assert!(
        c.ensure_year(2101).is_err(),
        "the climate stops at the horizon"
    );
    // Observed years are shown as observed: the 1995 global temperature is the HadCRUT value.
    assert_eq!(c.record(1995).unwrap().temperature_k, 0.7398);
    assert!((c.record(2000).map_or(369.0, |r| r.co2_ppm) - 369.0).abs() < 3.0);
}

#[test]
fn summits_move_the_ai_countries_and_missed_pledges_cost_credibility() {
    let mut c = ClimateGame::new(data(), UNITS, 1990, record_end()).unwrap();
    c.ensure_year(1995).unwrap();
    // No summit open: nothing is handed to the crate and a plan is dropped.
    c.set_pledge(Some(0.3));
    assert_eq!(c.take_pledge(), None);
    // The crate opens a summit.
    let msgs = c.after_turn(&[Event::Summit { year: 1995 }], 50.0, None);
    assert!(c.summit_open() && msgs.len() == 1);
    // The player pledges 30 % with reputation 60: every group moves by follow * 0.3 * 0.6.
    c.set_pledge(Some(0.3));
    let pledge = c.take_pledge();
    assert_eq!(pledge, Some(0.3));
    c.after_turn(&[], 60.0, pledge);
    assert!(!c.summit_open());
    for a in c.ai() {
        let expected = (a.follow * 0.3 * 0.6).min(a.max_cut);
        assert!((a.target_cut - expected).abs() < 1e-12, "{}", a.id);
    }
    assert_eq!(c.summits().len(), 1);
    // The index glides towards 1 - target over the years.
    let before: Vec<f64> = c.ai().iter().map(|a| a.index).collect();
    c.ensure_year(1998).unwrap();
    for (a, b) in c.ai().iter().zip(before) {
        assert!(
            a.index < b && a.index > 1.0 - a.target_cut - 1e-9,
            "{}",
            a.id
        );
    }
    // The pledge is missed: the targets shrink by credibility_loss * (0.8 - ratio) / 0.8.
    let targets: Vec<f64> = c.ai().iter().map(|a| a.target_cut).collect();
    c.after_turn(
        &[Event::PledgeEvaluated {
            cut: 0.3,
            achieved_ratio: 0.0,
            reputation_delta: -9.6,
        }],
        50.0,
        None,
    );
    for (a, t) in c.ai().iter().zip(targets) {
        assert!((a.target_cut - t * (1.0 - c.config().summit.credibility_loss)).abs() < 1e-12);
    }
    assert_eq!(c.summits()[0].achieved, Some(0.0));
    // Staying away from the next summit lets the groups slip back.
    c.after_turn(&[Event::Summit { year: 2000 }], 50.0, None);
    let targets: Vec<f64> = c.ai().iter().map(|a| a.target_cut).collect();
    c.after_turn(&[], 50.0, None);
    for (a, t) in c.ai().iter().zip(targets) {
        assert!(a.target_cut <= t);
    }
}

#[test]
fn ai_reaction_changes_world_emissions_and_the_plume_orders_the_sensitivities() {
    let mut c = ClimateGame::new(data(), UNITS, 1990, record_end()).unwrap();
    c.ensure_year(1990).unwrap();
    c.after_turn(&[Event::Summit { year: 1990 }], 90.0, None);
    c.after_turn(&[], 90.0, Some(0.5));
    c.ensure_year(2010).unwrap();
    let r = c.record(2010).unwrap();
    assert!(
        r.world_co2_gt < r.baseline_co2_gt,
        "AI reaction lowers the world's emissions"
    );
    let plume = c.plume(c.multiplier()).unwrap();
    assert_eq!(plume.first().unwrap().year, 2011);
    assert_eq!(plume.last().unwrap().year, c.horizon_year());
    for p in &plume {
        assert!(p.low <= p.central && p.central <= p.high, "{p:?}");
    }
    // A deeper cut of the player gives a cooler plume (scenario sliders).
    let cut = c.plume(0.0).unwrap();
    assert!(cut.last().unwrap().central < plume.last().unwrap().central);
}

#[test]
fn previews_after_the_record_use_the_generator_and_stay_deterministic() {
    let mut g = game(true);
    play_until(&mut g, Date::new(2001, 9, 1));
    let c = g.climate.as_ref().unwrap();
    // Autumn 2001 plus three seasons reaches past the record: generated years.
    let h1 = c.preview_history(g.package(), g.cursor(), 7, 4).unwrap();
    let h2 = c.preview_history(g.package(), g.cursor(), 7, 4).unwrap();
    assert_eq!(h1.years(), PREVIEW_YEARS);
    assert!((0..h1.years()).all(|y| h1.days(y) == 365) && h1.fits(UNITS));
    assert_eq!(
        h1.day(3, 10)[1].precipitation,
        h2.day(3, 10)[1].precipitation
    );
    assert!(h1.day(0, 200)[0].temperature.is_finite());
    // The members differ.
    assert_ne!(h1.day(0, 100)[0].temperature, h1.day(1, 100)[0].temperature);
    // An early preview stays in the record: warmed record years.
    let mut early = game(true);
    play_until(&mut early, Date::new(1995, 3, 1));
    let c = early.climate.as_ref().unwrap();
    let h = c
        .preview_history(early.package(), early.cursor(), 7, 4)
        .unwrap();
    assert_eq!(h.years(), 12, "one entry per record year");
    // A day formed on reading is the record day warmed to the game year, bit for bit.
    let p = early.package();
    let d = 365 * 3 + 40;
    let date = p.dates[d];
    let year = h.years() - 1 - (2001 - date.year) as usize;
    let mut values = p.forcing[d * UNITS * VARS..(d + 1) * UNITS * VARS].to_vec();
    let dt = c.warming_of_record_day(date.year, 1995).unwrap();
    crate::time::warm_values(&mut values, date.month as u8, c.perturbation(), dt);
    let expected = p.forcing_from(
        &values,
        date.day_of_year(),
        c.preview_co2_rise(p, date.year, 1995),
    );
    assert_eq!(h.day(year, date.day_of_year() as usize - 1), expected);
}

#[test]
fn climate_files_round_trip_through_the_export() {
    let dir = std::env::temp_dir().join(format!("upstream-climate-test-{}", std::process::id()));
    let catchment = dir.join("catchment");
    std::fs::create_dir_all(catchment.join("climate")).unwrap();
    std::fs::create_dir_all(catchment.join("weather")).unwrap();
    std::fs::write(catchment.join("climate/patterns.csv"), pattern_text()).unwrap();
    // The region may take its precipitation from the regional models (`precipitation_source`).
    std::fs::write(
        catchment.join("climate/patterns-monthly-cordex.csv"),
        pattern_text(),
    )
    .unwrap();
    std::fs::write(catchment.join("weather/params.txt"), weather_text()).unwrap();
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../regions");
    // The tables of the `emissions` step: one baseline per scenario of the configuration and the
    // history of the country named by `region.toml`.
    let emissions = dir.join("emissions");
    std::fs::create_dir_all(&emissions).unwrap();
    for id in &data().config.scenario.available {
        std::fs::write(emissions.join(format!("world_{id}.csv")), data().scenario).unwrap();
    }
    std::fs::write(emissions.join("country_AUT.csv"), PLAYER_HISTORY).unwrap();
    // Every country of the AI groups emits 1 % of the world in 2021 to 2023.
    let mut countries = String::from("# test\narea,year,mt_co2e,world_mt_co2e\n");
    let common: toml::Table =
        toml::from_str(include_str!("../../../../regions/common/climate_game.toml")).unwrap();
    let region: toml::Table =
        toml::from_str(include_str!("../../../../regions/austria/region.toml")).unwrap();
    let mut codes: Vec<&str> = region["emissions"]["neighbours"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(toml::Value::as_str)
        .collect();
    for g in common["ai"].as_array().unwrap() {
        if let Some(list) = g.get("members").and_then(toml::Value::as_array) {
            codes.extend(list.iter().filter_map(toml::Value::as_str));
        }
    }
    codes.sort_unstable();
    codes.dedup();
    for code in &codes {
        for year in 2021..=2023 {
            countries.push_str(&format!("{code},{year},530,53000\n"));
        }
    }
    std::fs::write(emissions.join("countries.csv"), countries).unwrap();
    let line = crate::climate_export::export(&crate::climate_export::Options {
        catchment: catchment.display().to_string(),
        regions: root.to_string(),
        region: "austria".into(),
        emissions: emissions.display().to_string(),
        out: dir.display().to_string(),
    })
    .unwrap();
    assert!(line.contains("included"), "{line}");
    let c = ClimateGame::load(&dir, UNITS, 1990, record_end())
        .unwrap()
        .unwrap();
    assert!(c.has_generator());
    assert!(c.player_share() > 0.0 && c.player_share() < 0.01);
    // The AI group shares come from the members: 8 neighbours, the major economies without the
    // player and the neighbours that are EU members, and the rest of the world total.
    let shares = &ClimateData::read(&dir)
        .unwrap()
        .unwrap()
        .config
        .region
        .ai_shares;
    assert!((shares["neighbours"] - 0.08).abs() < 1e-12, "{shares:?}");
    let major = 4 + 27 - 1 - 6;
    assert!((shares["major_economies"] - 0.01 * f64::from(major)).abs() < 1e-12);
    let total = c.player_share() + shares.values().sum::<f64>();
    assert!((total - 1.0).abs() < 1e-12);
    // Every available baseline is in the package; the default one is read.
    for id in &data().config.scenario.available {
        assert!(dir.join("climate").join(scenario_file(id)).is_file());
    }
    assert!(
        ClimateData::read(&dir)
            .unwrap()
            .unwrap()
            .scenario
            .starts_with('#')
    );
    assert!(
        ClimateGame::load(&dir.join("nothing"), UNITS, 1990, record_end())
            .unwrap()
            .is_none()
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_baseline_gives_a_plausible_present_and_future() {
    // The test baseline (RCMIP extract, SSP2-4.5) must give the concentration and warming of today
    // and a warming between 2 and 3.2 K in 2100; the shipped tables are checked against the observed
    // record by `upstream-cli climate check` (docs/modules/climate-game.md).
    let d = data();
    let scenario = ScenarioTable::parse(&d.scenario).unwrap();
    let mut engine =
        ClimateEngine::new(Params::default(), EmissionsLedger::new(scenario), 2024).unwrap();
    let s2023 = *engine.state(2023).unwrap();
    println!(
        "2023: {:.1} ppm, {:.2} K",
        s2023.co2_ppm,
        engine.temperature_k(2023).unwrap()
    );
    assert!((s2023.co2_ppm - 420.0).abs() < 8.0, "CO2 {}", s2023.co2_ppm);
    assert!((engine.temperature_k(2023).unwrap() - 1.2).abs() < 0.25);
    while engine.next_year() <= 2100 {
        engine.advance().unwrap();
    }
    let t2100 = engine.temperature_k(2100).unwrap();
    println!(
        "2100: {t2100:.2} K, {:.0} ppm",
        engine.state(2100).unwrap().co2_ppm
    );
    assert!(t2100 > 2.0 && t2100 < 3.2, "2100 warming {t2100}");
}

#[test]
fn generated_days_are_the_generator_days_through_the_perturbation_chain() {
    // The generator runs without a climate; the warming is applied afterwards by the same function
    // that perturbs the record (`perturb_day`), so a season generated with 2 K equals the season
    // generated with 0 K (same seed) perturbed by 2 K, bit for bit.
    let c = ClimateGame::new(data(), UNITS, 1990, record_end()).unwrap();
    assert!(c.corrected_chain());
    let mut p0 = package();
    let mut p1 = package();
    let n0 = p0.dates.len();
    let mut a = Continuation::new(weather_text().as_bytes()).unwrap();
    let mut b = Continuation::new(weather_text().as_bytes()).unwrap();
    a.extend_one_season(&mut p0, c.perturbation(), 0.0, 11)
        .unwrap();
    b.extend_one_season(&mut p1, c.perturbation(), 2.0, 11)
        .unwrap();
    let per_day = UNITS * VARIABLES;
    let mut expected = p0.forcing[n0 * per_day..].to_vec();
    let first = crate::time::epoch_day(p0.dates[n0]);
    crate::time::perturb_values(&mut expected, first, c.perturbation(), 2.0);
    assert_eq!(expected, p1.forcing[n0 * per_day..]);
    assert_ne!(expected, p0.forcing[n0 * per_day..]);
}

#[test]
fn the_closed_pattern_changes_the_record_precipitation_by_the_total_sensitivity() {
    // Pattern of the test: total precipitation unchanged, light days -2 % and heavy days +6 % per K.
    // Closed on the record the monthly totals of the record stay (almost) unchanged at 3 K, where
    // the unclosed pattern would change them.
    let (_, forcing) = synthetic_record();
    // Equal gauge corrections: no conservation term, only the closure acts.
    let mut d = data();
    d.land_params = Some(crate::climate_export::land_params_csv(
        &[Undercatch {
            snow_correction: 1.0,
            rain_correction: 1.0,
            t_rain: 2.0,
            t_snow: -1.0,
        }; UNITS],
    ));
    let c = ClimateGame::new(d, UNITS, 1990, record_end()).unwrap();
    let first = days_from_civil(1990, 1, 1);
    let mut warmed = forcing.clone();
    crate::time::perturb_values(&mut warmed, first, c.perturbation(), 3.0);
    let total = |v: &[f32]| {
        (0..v.len() / VARIABLES)
            .map(|i| f64::from(v[i * VARIABLES]))
            .sum::<f64>()
    };
    let ratio = total(&warmed) / total(&forcing);
    // Snow turning to rain changes the gauge factor, which the conservation removes again.
    assert!(
        (ratio - 1.0).abs() < 0.01,
        "precipitation changed by {ratio}"
    );
}

#[test]
fn co2_lowers_the_reference_evapotranspiration_like_the_offline_factor() {
    let mut p = package();
    let day = &p.forcing[100 * UNITS * VARIABLES..101 * UNITS * VARIABLES].to_vec();
    let doy = p.dates[100].day_of_year();
    let plain = p.forcing_from(day, doy, None);
    // A rise of 300 ppm: 600 ppm against the 300 ppm of the reference.
    let high = p.forcing_from(day, doy, Some(300.0));
    for u in 0..UNITS {
        let v = |k: usize| f64::from(day[u * VARIABLES + k]);
        let ratio = upstream_sim::pet::co2_resistance_ratio(
            0.5 * (v(1) + v(2)),
            upstream_sim::pet::pressure_from_elevation(p.elevation_m[u]),
            v(5),
            600.0,
            upstream_sim::pet::CO2_REFERENCE_PPM,
            upstream_sim::pet::CO2_SLOPE_PER_PPM,
        );
        assert!(ratio < 1.0);
        assert!((high[u].pet - plain[u].pet * ratio).abs() < 1e-12);
        assert_eq!(high[u].precipitation, plain[u].precipitation);
    }
    // A rise of zero changes nothing.
    assert_eq!(p.forcing_from(day, doy, Some(0.0)), plain);
    // The series is read by year (exactly), linear between years and constant outside.
    p.pet_co2_rise = Some(vec![(2000, 0.0), (2002, 10.0), (2003, 0.1 + 0.2)]);
    assert_eq!(p.pet_co2_rise(1990), Some(0.0));
    assert_eq!(p.pet_co2_rise(2001), Some(5.0));
    assert_eq!(p.pet_co2_rise(2003), Some(0.1 + 0.2));
    assert_eq!(p.pet_co2_rise(2050), Some(0.1 + 0.2));
}

#[test]
fn a_game_with_a_climate_takes_the_rise_of_co2_from_the_engine() {
    let mut g = game(true);
    play_until(&mut g, Date::new(2004, 1, 1));
    let c = g.climate.as_ref().unwrap();
    let series = g.package().pet_co2_rise.as_ref().expect("CO2 series set");
    assert_eq!(series.first().unwrap().0, 1990);
    let reference = c.weather_co2_ppm(record_end().year + 1);
    // The generated weather reproduces the climate of the generator's reference year.
    assert_eq!(reference, c.weather_co2_ppm(2001));
    for &(year, rise) in series {
        if year <= record_end().year {
            // Record years: the engine carries the observed CO2, the weather was observed under it.
            assert_eq!(rise, 0.0, "year {year}");
        } else {
            // Later years: the engine's (FaIR) CO2 against the reference year of the generated days.
            assert_eq!(Some(rise), c.co2_ppm(year).map(|ppm| ppm - reference));
            assert!(rise > 0.0);
        }
    }
    // A record year read in a later game year rises by the CO2 between the two.
    let later = c.co2_rise(1995, 2003).unwrap();
    assert_eq!(later, c.co2_ppm(2003).unwrap() - c.weather_co2_ppm(1995));
    assert!(later > 10.0);
}

#[test]
fn perturbation_tables_round_trip_and_reject_gaps() {
    let (share, land) = perturbation_tables();
    let s = crate::climate_export::parse_heavy_share(&share, UNITS).unwrap();
    assert!(s.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
    let l = crate::climate_export::parse_land_params(&land, UNITS).unwrap();
    assert_eq!(l.len(), UNITS);
    assert_eq!(crate::climate_export::land_params_csv(&l), land);
    // A missing unit is an error.
    let cut: String = share
        .lines()
        .take(1 + 12 * (UNITS - 1))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(crate::climate_export::parse_heavy_share(&cut, UNITS).is_err());
    assert!(crate::climate_export::parse_land_params("unit,a\n0,1,1,1,1\n", UNITS).is_err());
    // Only one of the two files is an error; neither loads the legacy chain.
    let mut d = data();
    d.land_params = None;
    assert!(ClimateGame::new(d, UNITS, 1990, record_end()).is_err());
    let mut d = data();
    (d.heavy_share, d.land_params) = (None, None);
    assert!(
        !ClimateGame::new(d, UNITS, 1990, record_end())
            .unwrap()
            .corrected_chain()
    );
}

#[test]
fn the_player_path_follows_its_history_and_then_the_world_path_at_a_constant_share() {
    let d = data();
    let scenario = ScenarioTable::parse(&d.scenario).unwrap();
    let history = Anchors::parse(PLAYER_HISTORY).unwrap();
    let gwp = (d.config.scenario.gwp_ch4, d.config.scenario.gwp_n2o);
    let path = extend_with_world(&history, &scenario, gwp, 2100).unwrap();
    // The history is untouched, including the held value between anchors.
    assert_eq!(path.at(1990.0), 80.0);
    assert_eq!(path.at(2023.0), 70.0);
    // After the last year the share of the world path is constant.
    let world = |y: i32| {
        let e = scenario.get(y).unwrap();
        e.co2_gtco2 * 1000.0 + e.ch4_mt * gwp.0 + e.n2o_mt * gwp.1
    };
    for y in [2024, 2050, 2100] {
        let share = path.at(f64::from(y)) / world(y);
        assert!((share - 70.0 / world(2023)).abs() < 1e-12, "{y}");
    }
    // A history that already reaches the horizon is not extended.
    let long = Anchors::parse("year,mt_co2e\n2000,50\n2100,40\n").unwrap();
    assert_eq!(
        extend_with_world(&long, &scenario, gwp, 2100)
            .unwrap()
            .last_year(),
        2100
    );
}

#[test]
fn the_baseline_scenarios_are_selectable_by_the_configuration() {
    let c = data().config.scenario;
    assert!(c.available.contains(&c.baseline));
    for id in ["ssp126", "ssp245", "ssp370"] {
        assert!(c.available.iter().any(|a| a == id), "{id}");
    }
}

/// Measures the levers of the climate game on a real package (the numbers of
/// `docs/modules/climate-game.md`, section "World emissions"):
/// `UPSTREAM_DATA=data/export/ybbs-opponitz-emissions cargo test --release -p upstream-godot
/// measure_the_levers -- --ignored --nocapture`.
#[test]
#[ignore = "needs a package with climate files (UPSTREAM_DATA)"]
fn measure_the_levers() {
    let dir = std::env::var("UPSTREAM_DATA").expect("set UPSTREAM_DATA to the package");
    let load = |weight: f64| {
        let mut d = ClimateData::read(std::path::Path::new(&dir))
            .unwrap()
            .unwrap();
        d.weather_params = None;
        d.config.player.game_weight = weight;
        ClimateGame::new(d, 23, 1990, Date::new(2023, 12, 31)).unwrap()
    };
    let last = |c: &ClimateGame| c.records().last().unwrap().clone();
    for (weight, multiplier) in [(1.0, 0.0), (1.0, 0.2), (25.0, 0.2), (60.0, 0.2)] {
        let mut c = load(weight);
        c.set_multiplier(multiplier);
        c.ensure_year(2100).unwrap();
        let r = last(&c);
        println!(
            "weight {weight}, multiplier {multiplier}: player share {:.5}, effect {:.4} K, real size {:.4} K",
            c.player_share(),
            r.effect_k,
            r.real_effect_k
        );
    }
    let mut c = load(25.0);
    c.set_multiplier(0.2);
    let mut year = 1995;
    while year <= 2095 {
        c.ensure_year(year).unwrap();
        c.after_turn(&[Event::Summit { year }], 70.0, None);
        c.set_pledge(Some(0.3));
        let pledge = c.take_pledge();
        c.after_turn(&[], 70.0, pledge);
        year += 5;
    }
    c.ensure_year(2100).unwrap();
    let r = last(&c);
    println!(
        "weight 25, multiplier 0.2, pledge 30 % at every summit from 1995 (reputation 70): effect {:.3} K, world CO2 2100 {:.1} against {:.1} GtCO2",
        r.effect_k, r.world_co2_gt, r.baseline_co2_gt
    );
    let base = load(1.0);
    let _ = base;
}

/// Glacier area, ice volume, discharge and precipitation of a campaign without player action from 1950
/// to 2100 under the default scenario, one line per hydrological year (`docs/validation.md`, radiation
/// glacier model): `UPSTREAM_DATA=data/export/oetztaler-ache-tumpen UPSTREAM_GLACIER_OUT=out.csv
/// cargo test --release -p upstream-godot glacier_campaign_to_2100 -- --ignored --nocapture`.
#[test]
#[ignore = "needs a package with glaciers and climate files (UPSTREAM_DATA)"]
fn glacier_campaign_to_2100() {
    let dir = std::path::PathBuf::from(std::env::var("UPSTREAM_DATA").expect("set UPSTREAM_DATA"));
    let until: i32 = std::env::var("UPSTREAM_SMOKE_UNTIL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2100);
    let package = crate::package::Package::load(&dir).unwrap();
    let landscape = crate::landscape::Landscape::load(&dir, &package)
        .unwrap()
        .expect("the package has a landscape");
    let mut game = crate::game::Game::with_landscape_only(
        package,
        crate::game::DEFAULT_WARMUP_YEARS,
        landscape,
    )
    .unwrap();
    crate::climate_game::attach(&mut game, &dir).unwrap();
    let mut out = String::from(
        "year,glacier_area_km2,ice_volume_km3,discharge_mm,precipitation_mm,temperature_k\n",
    );
    let (mut discharge, mut precipitation) = (0.0, 0.0);
    let mut year = None;
    while let Some(r) = game.advance_season() {
        if r.year > until {
            break;
        }
        assert!(
            r.balance_error_mm().abs() < 1e-6,
            "balance {}",
            r.balance_error_mm()
        );
        discharge += r.discharge_mm;
        precipitation += r.precipitation_mm;
        // Area and volume after the glacier year end of 1 October (autumn season); sums over the
        // four seasons up to it.
        if r.season == crate::calendar::Season::Autumn {
            let layer = game.basin().glaciers.as_ref().expect("glaciers");
            let t = game
                .climate
                .as_ref()
                .and_then(|c| c.records().iter().find(|x| x.year == r.year))
                .map_or(f64::NAN, |x| x.temperature_k);
            let line = format!(
                "{},{:.2},{:.4},{discharge:.0},{precipitation:.0},{t:.2}\n",
                r.year,
                layer.area_km2(),
                layer.ice_volume_km3()
            );
            print!("{line}");
            out.push_str(&line);
            (discharge, precipitation) = (0.0, 0.0);
            year = Some(r.year);
        }
    }
    assert!(
        year.is_some_and(|y| y >= until.min(2030)),
        "campaign stopped at {year:?}"
    );
    if let Ok(path) = std::env::var("UPSTREAM_GLACIER_OUT") {
        std::fs::write(path, out).unwrap();
    }
}
