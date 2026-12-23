use super::*;
use crate::weather::calendar::parse_date;

fn params() -> PowerParams {
    PowerParams {
        hub_height_m: 120.0,
        roughness_length_m: 0.05,
        wind_speed_correction: 1.4,
        cut_in_ms: 3.0,
        rated_ms: 12.0,
        cut_out_ms: 25.0,
        smoothing_ms: 1.0,
        smoothing_share: 0.2,
        mixing_per_kw_m2: 0.5,
        wind_net_factor: 0.95,
        pv_temperature_coefficient_per_k: 0.004,
        pv_heating_k_per_kw_m2: 30.0,
        pv_performance_ratio: 0.85,
        analogue_window_days: 15.0,
        analogue_neighbour_weight: 0.5,
        joint_hours: 6.0,
    }
}

fn meta(first_date: &str, days: usize, states: &[&str]) -> ShapeMeta {
    ShapeMeta {
        first_date: first_date.into(),
        days,
        utc_offset_h: 1.0,
        states: states
            .iter()
            .map(|c| ShapeState {
                code: c.to_string(),
                latitude_deg: 48.0,
                longitude_deg: 15.0,
            })
            .collect(),
        source: "test".into(),
    }
}

/// Two states and `days` days: a daily cycle whose mean and amplitude change with the day.
fn shapes(first_date: &str, days: usize) -> WindShapes {
    let speed: Vec<Vec<f32>> = (0..2)
        .map(|s| {
            (0..days * HOURS)
                .map(|h| {
                    let mean = 3.0 + 2.0 * ((h / HOURS * (7 + s)) as f64 * 0.9).sin();
                    let cycle = 0.4 * (2.0 * PI * h as f64 / 24.0).sin();
                    (mean * (1.0 + cycle)) as f32
                })
                .collect()
        })
        .collect();
    WindShapes::build(meta(first_date, days, &["a", "b"]), &speed, 0.748).unwrap()
}

fn units() -> EnergyUnits {
    EnergyUnits::parse(
        "# comment\nunit,wind_share,pv_share,state\n3,0,0.0001,\n0,0.7,0.2,a\n1,0.3,0.3,b\n2,0,0.5,b\n",
        4,
    )
    .unwrap()
}

/// The logarithmic profile from 10 m to 120 m over a roughness of 0.05 m gives ln(2400) / ln(200) = 1.469;
/// FAO-56 (eq. 47) turns 1 m/s at 10 m into 0.748 m/s at 2 m.
#[test]
fn hub_wind_follows_the_logarithmic_profile() {
    let mut p = params();
    p.wind_speed_correction = 1.0;
    assert!((p.hub_over_2m() - 1.469 / 0.748).abs() < 0.002);
}

/// Dry air at 0 C is 5.5 % denser than at 15 C (1.292 against 1.225 kg/m3): the cube of the
/// speed factor.
#[test]
fn cold_air_carries_more_power() {
    assert!((density_speed_factor(15.0) - 1.0).abs() < 1e-12);
    assert!((density_speed_factor(0.0).powi(3) - 1.292 / 1.225).abs() < 0.001);
}

#[test]
fn single_turbine_is_cubic_between_cut_in_and_rated_speed() {
    let p = params();
    for (v, output) in [
        (2.9, 0.0),
        (3.0, 0.0),
        (12.0, 1.0),
        (25.0, 1.0),
        (25.1, 0.0),
    ] {
        assert_eq!(turbine_output(&p, v), output, "at {v} m/s");
    }
    let half = (0.5f64 * (27.0 + 1728.0)).cbrt();
    assert!((turbine_output(&p, half) - 0.5).abs() < 1e-12);
}

#[test]
fn smoothing_flattens_the_curve_and_vanishes_without_spread() {
    let p = params();
    let smooth = FarmCurve::new(&p);
    let sharp = FarmCurve::new(&PowerParams {
        smoothing_ms: 0.0,
        smoothing_share: 0.0,
        ..p
    });
    let steepest = |c: &FarmCurve| {
        (0..200)
            .map(|i| f64::from(i) * 0.1)
            .map(|v| c.output(v + 0.1) - c.output(v))
            .fold(0.0, f64::max)
    };
    assert!(steepest(&smooth) < 0.7 * steepest(&sharp));
    for i in 0..600 {
        let v = f64::from(i) * 0.1;
        assert!((0.0..=1.0).contains(&smooth.output(v)));
    }
    // On the nodes of the table (away from cut-in and cut-out) the curve without spread is the turbine's.
    for v in [2.0, 6.0, 9.5, 14.0] {
        assert!((sharp.output(v) - turbine_output(&p, v)).abs() < 1e-9);
    }
    // Beyond the table the last value holds.
    assert_eq!(smooth.output(1000.0), smooth.output(60.0));
}

/// FAO-56, example 9: 11.7 hours of daylight at 20 degrees south on 3 September. The hours with sun
/// must cover them, centred on solar noon.
#[test]
fn sun_hours_match_fao56_example_9() {
    let share = radiation_profile(-20.0, 0.0, 0.0, 246);
    assert!((share.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    let lit = share.iter().filter(|s| **s > 0.0).count();
    assert!((12..=13).contains(&lit), "{lit} hours with sun");
    // The equation of time is almost nil in early September: morning and afternoon are alike.
    for h in 0..12 {
        assert!((share[h] - share[23 - h]).abs() < 0.002, "hour {h}");
    }
}

#[test]
fn sun_moves_with_the_longitude_and_vanishes_in_the_polar_night() {
    let centre = |lon: f64, offset: f64| {
        radiation_profile(48.0, lon, offset, 172)
            .iter()
            .enumerate()
            .map(|(h, s)| (h as f64 + 0.5) * s)
            .sum::<f64>()
    };
    // 7.5 degrees to the east the sun is half an hour earlier; one hour of offset is one hour.
    assert!((centre(7.5, 1.0) - centre(15.0, 1.0) - 0.5).abs() < 0.02);
    assert!((centre(15.0, 2.0) - centre(15.0, 1.0) - 1.0).abs() < 0.02);
    assert_eq!(radiation_profile(80.0, 15.0, 1.0, 355), [0.0; HOURS]);
    // Far from its meridian the day wraps around midnight and still sums to 1.
    let wrapped = radiation_profile(48.0, 170.0, 0.0, 172);
    assert!((wrapped.iter().sum::<f64>() - 1.0).abs() < 1e-12);
}

/// 800 W/m2 at 20 C air heat the cell by 24 K to 44 C: 7.6 % less than at 25 C.
#[test]
fn warm_modules_give_less() {
    let p = params();
    assert!((pv_output(&p, 0.8, 20.0) - 0.85 * 0.8 * 0.924).abs() < 1e-12);
    assert!(pv_output(&p, 0.8, 0.0) > pv_output(&p, 0.8, 30.0));
    assert_eq!(pv_output(&p, 0.0, 30.0), 0.0);
}

#[test]
fn energy_units_are_checked() {
    let u = units();
    assert_eq!(u.states, ["a", "b"]);
    assert_eq!(u.state_wind_shares(), [0.7, 0.3]);
    assert_eq!(u.weights_in_state(&u.wind_share), [1.0, 1.0, 0.0]);
    // A state without capacity weighs its units equally.
    assert_eq!(u.weights_in_state(&[1.0, 0.0, 0.0]), [1.0, 0.5, 0.5]);
    let head = "unit,wind_share,pv_share,state\n";
    for bad in ["0,0.5,1,a", "3,1,1,a", "0,-1,1,a", "0,1,1", "0,1,1,"] {
        assert!(
            EnergyUnits::parse(&format!("{head}{bad}\n"), 3).is_err(),
            "{bad}"
        );
    }
    assert!(EnergyUnits::parse("unit,wind_share,state\n0,1,a\n", 3).is_err());
}

/// The forcing's daily mean (UTC) times the shape gives back the hourly speeds in local time, within the
/// resolution of the bytes.
#[test]
fn shapes_give_back_the_hours_and_survive_the_file() {
    let days = 5;
    let speed: Vec<f32> = (0..days * HOURS)
        .map(|h| 4.0 + (h as f32 * 0.37).sin())
        .collect();
    let s = WindShapes::build(
        meta("2001-02-27", days, &["a"]),
        std::slice::from_ref(&speed),
        0.748,
    )
    .unwrap();
    for d in 1..days {
        let day = &speed[d * HOURS..(d + 1) * HOURS];
        let mean = day.iter().map(|v| f64::from(*v)).sum::<f64>() / 24.0;
        assert!((s.mean_2m_ms(d, 0) - 0.748 * mean).abs() <= 0.5 / MEAN_CODES_PER_MS + 1e-9);
        for (h, factor) in s.shape(d, 0).iter().enumerate() {
            // Local hour h starts one hour earlier in UTC.
            let start = d * HOURS + h - 1;
            let expected = 0.5 * f64::from(speed[start] + speed[start + 1]);
            let tolerance = mean * 0.5 / SHAPE_CODES_PER_UNIT + 1e-6;
            assert!(
                (factor * mean - expected).abs() <= tolerance,
                "day {d} hour {h}"
            );
        }
    }
    let back = WindShapes::from_bytes(s.meta().clone(), &s.to_bytes()).unwrap();
    assert_eq!(back, s);
    assert_eq!(s.to_bytes().len(), days * 25);
    assert!(WindShapes::from_bytes(s.meta().clone(), &[0; 7]).is_err());
    assert_eq!(s.day(parse_date("2001-03-01").unwrap()), Some(2));
    assert_eq!(s.day(parse_date("2001-02-26").unwrap()), None);
    assert_eq!(s.day(parse_date("2001-03-04").unwrap()), None);
}

#[test]
fn analogue_finds_its_own_day_and_stays_in_the_season() {
    let (p, s) = (params(), shapes("1990-01-01", 1000));
    let means = |d: usize| vec![s.mean_2m_ms(d, 0), s.mean_2m_ms(d, 1)];
    for d in [40, 200, 364, 366, 700] {
        let (before, own, after) = (means(d - 1), means(d), means(d + 1));
        let doy = day_of_year(s.date(d));
        let three = [Some(&before[..]), Some(&own[..]), Some(&after[..])];
        let found = s.analogue(&p, doy, three, &[0.7, 0.3]).unwrap();
        assert_eq!(
            [means(found - 1), means(found), means(found + 1)],
            [before, own, after]
        );
    }
    // Early January takes days from both sides of the turn of the year, never from the summer.
    for wind in [0.5, 2.0, 4.0, 9.0] {
        let found = s
            .analogue(&p, 3, [None, Some(&[wind, wind]), None], &[0.7, 0.3])
            .unwrap();
        let doy = day_of_year(s.date(found));
        assert!(doy <= 18 || doy >= 352, "day {doy}");
    }
    // A record without this season has no analogue.
    let winter = shapes("1990-01-01", 30);
    assert_eq!(
        winter.analogue(&p, 200, [None, Some(&[2.0, 2.0]), None], &[0.7, 0.3]),
        None
    );
    assert_eq!(s.first_days(30).meta().days, 30);
}

fn weather(days: usize, wind: f64) -> Vec<UnitWeather> {
    vec![
        UnitWeather {
            wind_2m_ms: wind,
            radiation_mj: 18.0,
            t_mean_c: 12.0,
        };
        days * 3
    ]
}

#[test]
fn supply_is_bounded_and_keeps_the_daily_radiation() {
    let model = PowerModel::new(PowerParams {
        pv_temperature_coefficient_per_k: 0.0,
        ..params()
    });
    let (units, shapes) = (units(), shapes("1990-01-01", 400));
    let first = parse_date("1990-05-01").unwrap();
    let days: Vec<SupplyDay> = (0..10)
        .map(|d| SupplyDay {
            date: first + d,
            recorded: true,
        })
        .collect();
    let run = |wind: f64, days: &[SupplyDay]| {
        model
            .supply(&SupplyInput {
                units: &units,
                shapes: &shapes,
                wind_capacity_mw: 3000.0,
                pv_capacity_mw: 1000.0,
                days,
                weather: &weather(days.len(), wind),
            })
            .unwrap()
    };
    let out = run(3.0, &days);
    assert_eq!((out.wind_mw.len(), out.pv_mw.len()), (240, 240));
    assert!(
        out.wind_mw
            .iter()
            .all(|w| (0.0..=3000.0 * 0.95).contains(w))
    );
    // 18 MJ m-2 are 5 kWh m-2: 5 full-load hours times the performance ratio.
    for day in out.pv_mw.chunks(HOURS) {
        assert!((day.iter().sum::<f64>() - 1000.0 * 5.0 * 0.85).abs() < 1e-6);
        assert_eq!(day[0], 0.0);
    }
    let sum = |s: &HourlySupply| s.wind_mw.iter().sum::<f64>();
    assert!(sum(&run(4.0, &days)) > sum(&out));
    assert!(sum(&run(0.0, &days)) < 0.01 * 3000.0 * 240.0);
    assert_eq!(run(3.0, &[]), HourlySupply::default());

    // Generated weather far after the record: an analogue day, and the same result on every call.
    let future: Vec<SupplyDay> = (0..10)
        .map(|d| SupplyDay {
            date: parse_date("2060-05-01").unwrap() + d,
            recorded: false,
        })
        .collect();
    assert_eq!(run(3.0, &future), run(3.0, &future));
}

#[test]
fn supply_rejects_input_that_does_not_fit() {
    let model = PowerModel::new(params());
    let (units, shapes) = (units(), shapes("1990-01-01", 40));
    let run = |units: &EnergyUnits, date: &str, weather: &[UnitWeather]| {
        model.supply(&SupplyInput {
            units,
            shapes: &shapes,
            wind_capacity_mw: 1.0,
            pv_capacity_mw: 1.0,
            days: &[SupplyDay {
                date: parse_date(date).unwrap(),
                recorded: true,
            }],
            weather,
        })
    };
    assert!(run(&units, "1990-01-05", &weather(1, 3.0)).is_ok());
    assert!(run(&units, "2060-01-05", &weather(1, 3.0)).is_err());
    assert!(run(&units, "1990-01-05", &weather(1, 3.0)[..2]).is_err());
    let mut other = units.clone();
    other.states[1] = "z".into();
    assert!(run(&other, "1990-01-05", &weather(1, 3.0)).is_err());
}

#[test]
fn common_table_is_complete() {
    let text = include_str!("../../../../regions/common/power.toml");
    let p = PowerParams::from_layers(&[text]).unwrap();
    assert!(p.hub_over_2m() > 1.0);
    let layer = "[wind.rated_ms]\nvalue = 13\n";
    let changed = PowerParams::from_layers(&[text, layer]).unwrap();
    assert_eq!((changed.rated_ms, changed.cut_in_ms), (13.0, p.cut_in_ms));
    assert!(PowerParams::from_layers(&[text, "[wind.rated_ms]\nvalue = 2\n"]).is_err());
}

/// Sun lowers the wind at the hub against the surface wind; the nights are untouched.
#[test]
fn sunny_hours_give_less_wind_power() {
    let (units, shapes) = (units(), shapes("1990-01-01", 200));
    let day = [SupplyDay {
        date: parse_date("1990-06-01").unwrap(),
        recorded: true,
    }];
    let run = |mixing_per_kw_m2: f64| {
        let model = PowerModel::new(PowerParams {
            mixing_per_kw_m2,
            ..params()
        });
        let input = SupplyInput {
            units: &units,
            shapes: &shapes,
            wind_capacity_mw: 1000.0,
            pv_capacity_mw: 0.0,
            days: &day,
            weather: &weather(1, 3.0),
        };
        model.supply(&input).unwrap().wind_mw
    };
    let (none, some) = (run(0.0), run(0.8));
    assert_eq!(none[0], some[0]);
    assert!(some[12] < 0.8 * none[12]);
}

#[test]
fn days_join_over_midnight() {
    let (mut a, mut b) = ([1.0; HOURS], [1.0; HOURS]);
    join_over_midnight((&mut a, 4.0), (&mut b, 2.0), 4.0);
    // Both sides meet at the geometric mean, the middle of the days is untouched.
    assert!((4.0 * a[23] - 8f64.sqrt()).abs() < 1e-12);
    assert!((2.0 * b[0] - 8f64.sqrt()).abs() < 1e-12);
    assert!(a[..20].iter().chain(&b[4..]).all(|v| *v == 1.0));
    assert!(a[20] > a[23] && b[0] > b[3]);
    // Calm air stays as it is.
    let before = b;
    join_over_midnight((&mut a, 0.0), (&mut b, 2.0), 4.0);
    assert_eq!(b, before);
}

/// A site with the shares of the country gives the generation of the country; the full-load hours of a
/// place are its generation over the capacity.
#[test]
fn sites_generate_as_the_country_does() {
    let model = PowerModel::new(params());
    let (units, shapes) = (units(), shapes("2001-06-01", 30));
    let first = days_from_civil(2001, 6, 1);
    let days: Vec<SupplyDay> = (0..30)
        .map(|d| SupplyDay {
            date: first + d,
            recorded: true,
        })
        .collect();
    let weather = weather(30, 4.0);
    let input = SupplyInput {
        units: &units,
        shapes: &shapes,
        wind_capacity_mw: 1000.0,
        pv_capacity_mw: 500.0,
        days: &days,
        weather: &weather,
    };
    let sites: Vec<SiteCapacity> = (0..units.unit.len())
        .map(|row| SiteCapacity {
            row,
            wind_mw: 1000.0 * units.wind_share[row],
            pv_mw: 500.0 * units.pv_share[row],
        })
        .collect();
    let (country, own) = model.supply_with_sites(&input, &sites).unwrap();
    assert_eq!(country, own);
    assert_eq!(
        model.supply(&input).unwrap(),
        country,
        "sites change nothing"
    );
    let one = [SiteCapacity {
        row: 0,
        wind_mw: 10.0,
        pv_mw: 20.0,
    }];
    let own = model.supply_with_sites(&input, &one).unwrap().1;
    let stride = weather.len() / 30;
    let dates: Vec<i64> = days.iter().map(|d| d.date).collect();
    let at = |d: usize, u: usize| weather[d * stride + u];
    let (wind, pv) = model.full_load_hours(&units, &shapes, &dates, at).unwrap()[0];
    let year = 365.25 / 30.0;
    assert!((own.wind_mw.iter().sum::<f64>() * year / 10.0 - wind).abs() < 1e-6 * wind);
    assert!((own.pv_mw.iter().sum::<f64>() * year / 20.0 - pv).abs() < 1e-6 * pv);
    let nowhere = SiteCapacity { row: 99, ..one[0] };
    assert!(model.supply_with_sites(&input, &[nowhere]).is_err());
    let none = model.full_load_hours(&units, &shapes, &[], at).unwrap();
    assert!(none.is_empty());
}
