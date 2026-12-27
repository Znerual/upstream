use super::*;
use crate::snapshot::Snapshot;

fn params() -> Params {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../regions/common/avalanche.toml"
    ));
    let doc: toml::Table = text.parse().unwrap();
    doc["snow"].clone().try_into().unwrap()
}

/// Two units with a cell each and one region, west wind.
fn model(crest_wind: f64) -> Avalanches {
    let cells = format!(
        "{}\n0,2,2250,{crest_wind},1,1,1,1\n1,1,1750,{crest_wind},1,2,0,1\n",
        Tables::CELLS
    );
    let links = format!("{}\n0,0,2,4\n0,1,1,4\n", Tables::REGION_CELLS);
    let rose = format!("{}\n0,0,0,0,0,0,0,1,0\n1,0,0,0,0,0,0,1,0\n", Tables::ROSE);
    let tables = Tables::parse([&cells, "region,id\n0,A\n", &links, &rose], 2).unwrap();
    let region = RegionParams {
        slope_wind: 3.0,
        solar_offset_h: 0.0,
        features: danger::FEATURES
            .iter()
            .map(|f| {
                (
                    f.to_string(),
                    [0.0, 1.0, f64::from(u8::from(*f == "new_snow_3d"))],
                )
            })
            .collect(),
        cuts: vec![0.5, 1.0, 2.0],
        extreme: None,
        band_2_3: 0.0,
    };
    Avalanches::new(
        params(),
        region,
        tables,
        vec![(1500.0, 1.2), (1200.0, 1.2)],
        47.0,
        7,
    )
    .unwrap()
}

fn day(k: u32) -> DayOf {
    // From 1 October of a common year.
    let d = 274 + k;
    let (year, day_of_year) = if d > 365 { (2002, d - 365) } else { (2001, d) };
    let month = [31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334]
        .partition_point(|m| *m < day_of_year) as u32
        + 1;
    DayOf {
        year,
        month,
        day_of_year,
    }
}

fn weather(k: u32, wind: f32) -> Vec<f32> {
    let t = -4.0 + 6.0 * ((k as f32) * 0.21).sin() + if k > 180 { 12.0 } else { 0.0 };
    let p = if k % 6 < 2 { 14.0 } else { 0.0 };
    let one = [p, t - 4.0, t + 4.0, 0.35, 7.0, wind];
    [one, one].concat()
}

#[test]
fn water_is_conserved_with_drift_through_a_winter() {
    let mut m = model(5.0);
    let (mut fallen, mut gone, mut drifted) = (0.0, 0.0, 0.0);
    for k in 0..270 {
        let d = m.step(
            day(k),
            Weather {
                values: &weather(k, if k % 5 == 0 { 3.0 } else { 0.5 }),
                wind: None,
            },
        );
        for c in &d.cells {
            fallen += 4.0 * (c.new_snow + c.rain);
            gone += c.outflow + c.sublimated;
            drifted += c.slopes.iter().map(|s| s.drift).sum::<f64>();
            // West wind: the snow goes to the slopes that face east.
            assert!(c.slopes[3].drift == 0.0 && c.slopes[0].drift == 0.0);
        }
        let stored: f64 = m.snow().iter().flatten().map(Slope::water_mm).sum();
        assert!(
            (fallen - gone - stored).abs() < 1e-6,
            "day {k}: {fallen} {gone} {stored}"
        );
        assert!(
            m.snow()
                .iter()
                .flatten()
                .flat_map(|s| s.layers())
                .all(|l| l.swe > 0.0 && l.liquid >= 0.0)
        );
    }
    assert!(drifted > 50.0 && fallen > 1000.0, "{drifted} {fallen}");
}

#[test]
fn the_published_threshold_and_transport_hold() {
    // Li and Pomeroy 1997, eq. 3: 9.43 m/s at 0 degrees C, least at -0.18 / (2 x 0.0033) = -27 degrees C.
    assert_eq!(threshold_wind(0.0), 9.43);
    assert!((threshold_wind(-27.0) - 6.98).abs() < 0.01);
    // Pomeroy 1991, the equation at 15 m/s.
    assert!((transport_rate(15.0) - 0.123).abs() < 0.001);
}

#[test]
fn calm_air_moves_nothing_and_snowfall_raises_the_level() {
    let mut m = model(5.0);
    let mut levels = Vec::new();
    for k in 40..70 {
        let mut w = weather(1, 0.2);
        (w[0], w[6]) = if (60..63).contains(&k) {
            (45.0, 45.0)
        } else {
            (0.0, 0.0)
        };
        let d = m.step(
            day(k),
            Weather {
                values: &w,
                wind: None,
            },
        );
        assert!(
            d.cells
                .iter()
                .flat_map(|c| c.slopes)
                .all(|s| s.drift == 0.0)
        );
        levels.push(d.regions[0].level.unwrap());
    }
    assert_eq!((levels[0], levels[22], levels[29]), (1, 4, 1));
}

#[test]
fn summer_clears_the_snow_and_only_winter_has_a_level() {
    let mut m = model(5.0);
    m.step(
        DayOf {
            year: 2001,
            month: 6,
            day_of_year: 180,
        },
        Weather {
            values: &weather(0, 1.0),
            wind: None,
        },
    );
    assert!(m.snow().iter().flatten().any(|s| s.water_mm() > 0.0));
    let d = m.step(
        DayOf {
            year: 2001,
            month: 7,
            day_of_year: 200,
        },
        Weather {
            values: &weather(0, 1.0),
            wind: None,
        },
    );
    assert!(d.cells.is_empty() && d.regions[0].level.is_none());
    assert!(m.snow().iter().flatten().all(|s| s.water_mm() == 0.0));
}

#[test]
fn a_restored_model_goes_on_with_the_same_bits() {
    let run = |m: &mut Avalanches, from: u32, to: u32| -> Vec<Day> {
        (from..to)
            .map(|k| {
                m.step(
                    day(k),
                    Weather {
                        values: &weather(k, 2.0),
                        wind: None,
                    },
                )
            })
            .collect()
    };
    let mut a = model(5.0);
    run(&mut a, 0, 90);
    let bytes = rmp_serde::to_vec_named(&a.capture()).unwrap();
    let mut b = model(5.0);
    b.restore(rmp_serde::from_slice(&bytes).unwrap()).unwrap();
    assert_eq!(b.last(), Some(day(89)));
    assert_eq!(run(&mut a, 90, 200), run(&mut b, 90, 200));
    let (mut x, mut y) = (Vec::new(), Vec::new());
    a.fixed("a", &mut x);
    model(5.0).fixed("a", &mut y);
    assert_eq!(x, y);
}

#[test]
fn a_season_in_one_call_gives_the_bits_of_single_days() {
    let days: Vec<DayOf> = (0..60).map(day).collect();
    let values: Vec<Vec<f32>> = (0..60).map(|k| weather(k, 2.0)).collect();
    let all: Vec<Weather> = values
        .iter()
        .map(|v| Weather {
            values: v,
            wind: None,
        })
        .collect();
    let (mut a, mut b) = (model(5.0), model(5.0));
    let mut together = Vec::new();
    a.run(&days, &all, |k, d| {
        assert_eq!(k, together.len());
        together.push(d);
    });
    let single: Vec<Day> = days.iter().zip(&all).map(|(d, w)| b.step(*d, *w)).collect();
    assert_eq!(together, single);
    assert_eq!((a.snow(), a.last()), (b.snow(), Some(day(59))));
}

#[test]
fn wrong_tables_are_refused() {
    let rose = format!("{}\n0,1,0,0,0,0,0,0,0\n", Tables::ROSE);
    let good = format!("{}\n0,1,1750,5,1,0,0,0\n", Tables::CELLS);
    let link = |s: &str| format!("{}\n{s}\n", Tables::REGION_CELLS);
    let parse =
        |cells: &str, links: &str| Tables::parse([cells, "region,id\n0,A\n", links, &rose], 1);
    assert!(parse(&good, &link("0,0,1,1")).is_ok());
    assert!(
        parse(&good, &link("0,0,2,1"))
            .unwrap_err()
            .contains("region 0")
    );
    assert!(parse(&good.replace("\n0,", "\n1,"), &link("0,0,1,1")).is_err());
    assert!(parse(&good.replace("5,1", "x,1"), &link("0,0,1,1")).is_err());
}

#[test]
fn names_the_problem_and_where_the_snow_is_weakest() {
    use problem::Problem;
    let run = |p: f32, t: f32, wind: f32, from: u32, days: u32| {
        let mut m = model(5.0);
        let mut last = RegionDay::default();
        for k in from..from + days {
            let one = [p, t - 2.0, t + 2.0, 0.3, 4.0, wind];
            let values = [one, one].concat();
            last = m
                .step(
                    day(k),
                    Weather {
                        values: &values,
                        wind: None,
                    },
                )
                .regions[0];
        }
        last
    };
    // December: heavy snowfall without wind, then with storm (from the west: the snow lies in the east), then warm rain on it.
    let calm = run(30.0, -4.0, 0.1, 70, 4);
    assert_eq!(calm.behind.problem, Problem::NewSnow);
    assert!((calm.behind.snow_3d - 3.0 * 30.0 * 1.2).abs() < 1e-9);
    let storm = run(16.0, -4.0, 3.0, 70, 4);
    assert_eq!(
        (storm.behind.problem, storm.behind.aspect),
        (Problem::WindSlab, 1),
        "{storm:?}"
    );
    assert!((storm.behind.wind - 3.0 / WIND_2M * 5.0).abs() < 1e-5);
    let mut m = model(5.0);
    m.lay_snow(&[400.0, 300.0], day(120));
    assert!((m.snow()[0][2].water_mm() - 400.0).abs() < 1e-9 && m.last() == Some(day(120)));
    let one = [40.0, 9.0, 13.0, 1.2, 8.0, 1.0];
    let values = [one, one].concat();
    let weather = Weather {
        values: &values,
        wind: None,
    };
    let wet = m.step(day(121), weather).regions[0];
    assert!(wet.behind.wet > 0.0 && wet.behind.rain > 0.0);
    // Level 1 has no problem; in summer there is no snow to lay.
    let quiet = run(0.0, -4.0, 0.1, 70, 4);
    assert_eq!(
        (quiet.level, quiet.behind.problem),
        (Some(1), Problem::None)
    );
    m.lay_snow(&[400.0, 300.0], day(300));
    assert!(m.snow()[0][0].layers().is_empty());
}
