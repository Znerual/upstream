use upstream_sim::weather::calendar::days_from_civil;

use super::params::Holidays;
use super::profile::{DayType, foreign_price, heat_factor, hourly_load, load_days};
use super::*;
use crate::rng::next_f64;

fn params() -> BalanceParams {
    BalanceParams::parse(include_str!(
        "../../../../regions/common/power_balance.toml"
    ))
    .expect("common table")
}

fn thermal(fuel: &str, capacity: f64, cost: f64) -> ThermalPlant {
    ThermalPlant {
        fuel: fuel.into(),
        capacity_mw: capacity,
        marginal_cost_eur_mwh: cost,
        cost_spread_eur_mwh: 5.0,
        emission_t_mwh: 0.4,
        heat_led_mw: Vec::new(),
    }
}

/// A country of 8,000 MW mean load with every kind of source.
fn country(days: usize) -> BalanceInput {
    let n = days * 24;
    let day = |h: usize| (std::f64::consts::TAU * (h as f64 - 9.0) / 24.0).sin();
    BalanceInput {
        load_mw: (0..n).map(|h| 8000.0 + 1500.0 * day(h)).collect(),
        run_of_river_mw: vec![2500.0; n],
        wind_mw: vec![700.0; n],
        pv_mw: (0..n).map(|h| (day(h + 3) * 1000.0).max(0.0)).collect(),
        must_run_mw: vec![800.0; n],
        storage_inflow_mwh: vec![12_000.0; days],
        storage: Reservoirs {
            power_mw: 2400.0,
            energy_mwh: 1.0e6,
            start_mwh: 5.0e5,
            end_mwh: None,
        },
        pumped: PumpedStorage {
            turbine_mw: 3000.0,
            pump_mw: 2700.0,
            energy_mwh: 60_000.0,
            start_mwh: 30_000.0,
            end_mwh: None,
            pump_efficiency: 0.87,
            turbine_efficiency: 0.9,
        },
        thermal: vec![thermal("gas", 3000.0, 45.0), thermal("coal", 500.0, 30.0)],
        import_capacity_mw: 5000.0,
        export_capacity_mw: 5000.0,
        foreign_price_eur_mwh: Vec::new(),
        keep_hours: true,
    }
}

/// Seasons with random weather, among them small stores, little capacity and large surpluses.
fn random_country(seed: u64) -> BalanceInput {
    let mut state = seed;
    let mut x = country(60);
    let mut u = || next_f64(&mut state);
    let (green, tight, size) = (6.0 * u(), 0.2 + u(), 0.01 + u() * u());
    let mut w = 0.5f64;
    for h in 0..x.load_mw.len() {
        w = (w + 0.12 * (u() - 0.5)).clamp(0.0, 1.0);
        x.wind_mw[h] = 2500.0 * green * w * w;
        x.pv_mw[h] *= green * u();
        x.load_mw[h] *= 0.9 + 0.2 * u();
        x.foreign_price_eur_mwh.push(20.0 + 40.0 * u());
    }
    for d in &mut x.storage_inflow_mwh {
        *d *= 3.0 * u() * u();
    }
    for t in &mut x.thermal {
        t.capacity_mw *= tight;
        t.heat_led_mw = vec![200.0 * u(); 60];
    }
    x.import_capacity_mw *= tight;
    x.storage.energy_mwh *= size;
    x.storage.start_mwh = u() * x.storage.energy_mwh;
    x.storage.end_mwh = Some(u() * x.storage.energy_mwh);
    x.pumped.energy_mwh *= size;
    x.pumped.start_mwh = u() * x.pumped.energy_mwh;
    x
}

#[test]
fn every_hour_conserves_energy_and_the_stores_keep_their_bounds() {
    for seed in 0..40 {
        let x = random_country(seed);
        let r = balance(&params(), &x);
        let t = r.hours.as_ref().expect("hours");
        let (mut water, mut upper) = (x.storage.start_mwh, x.pumped.start_mwh);
        let mut spilled = 0.0;
        for h in 0..x.load_mw.len() {
            let supply = x.run_of_river_mw[h]
                + x.wind_mw[h]
                + x.pv_mw[h]
                + x.must_run_mw[h]
                + t.storage_mw[h]
                + t.pumped_out_mw[h]
                + t.thermal_mw[h]
                + t.import_mw[h]
                + t.unserved_mw[h];
            let use_ = x.load_mw[h] + t.pumped_in_mw[h] + t.export_mw[h] + t.curtailed_mw[h];
            assert!((supply - use_).abs() < 1e-5, "seed {seed}, hour {h}");
            for q in [
                t.storage_mw[h],
                t.pumped_out_mw[h],
                t.pumped_in_mw[h],
                t.import_mw[h],
                t.export_mw[h],
                t.curtailed_mw[h],
                t.unserved_mw[h],
            ] {
                assert!(q >= 0.0);
            }
            assert!(t.storage_mw[h] <= x.storage.power_mw + 1e-9);
            assert!(t.pumped_out_mw[h] <= x.pumped.turbine_mw + 1e-9);
            assert!(t.pumped_in_mw[h] <= x.pumped.pump_mw + 1e-9);
            assert!(t.import_mw[h] == 0.0 || t.export_mw[h] == 0.0);
            // The stores: level change = inflow - output - spill.
            let full = water + x.storage_inflow_mwh[h / 24] / 24.0 - t.storage_mw[h];
            water = t.storage_level_mwh[h];
            assert!(full - water > -1e-6);
            spilled += full - water;
            upper += 0.87 * t.pumped_in_mw[h] - t.pumped_out_mw[h] / 0.9;
            assert!((upper - t.pumped_level_mwh[h]).abs() < 1e-5);
            assert!((0.0..=x.storage.energy_mwh).contains(&water));
            assert!((0.0..=x.pumped.energy_mwh).contains(&t.pumped_level_mwh[h]));
        }
        assert!((spilled - r.spilled_mwh).abs() < 1e-3);
        let sum = r.run_of_river_mwh + r.wind_mwh + r.pv_mwh + r.must_run_mwh + r.storage_mwh
            - r.curtailed_mwh
            + r.pumped_out_mwh
            - r.pumped_in_mwh
            + r.thermal_total_mwh()
            + r.net_import_mwh()
            + r.unserved_mwh;
        assert!((sum - r.load_mwh).abs() < 1e-2);
    }
}

#[test]
fn sources_run_in_the_order_of_their_cost() {
    for seed in 0..20 {
        let mut x = random_country(seed);
        x.thermal.iter_mut().for_each(|t| t.heat_led_mw.clear());
        let r = balance(&params(), &x);
        let t = r.hours.as_ref().expect("hours");
        for h in 0..x.load_mw.len() {
            let price = t.price_eur_mwh[h];
            // Every plant that costs less than the price runs, none that costs more.
            let below: f64 = x
                .thermal
                .iter()
                .filter(|p| p.marginal_cost_eur_mwh + p.cost_spread_eur_mwh <= price)
                .map(|p| p.capacity_mw)
                .sum();
            let started: f64 = x
                .thermal
                .iter()
                .filter(|p| p.marginal_cost_eur_mwh < price)
                .map(|p| p.capacity_mw)
                .sum();
            assert!(t.thermal_mw[h] >= below - 1e-6 && t.thermal_mw[h] <= started + 1e-6);
            let f = x.foreign_price_eur_mwh[h];
            assert!(t.import_mw[h] < 1e-9 || price > f);
            assert!(t.export_mw[h] < 1e-9 || price < f);
            assert!(t.curtailed_mw[h] < 1e-9 || t.export_mw[h] > x.export_capacity_mw - 1e-6);
        }
    }
}

#[test]
fn no_shortage_before_imports_and_plants_are_used_up() {
    let mut hours = 0;
    for seed in 0..60 {
        let mut x = random_country(seed);
        x.import_capacity_mw *= 0.3;
        x.wind_mw.iter_mut().for_each(|w| *w *= 0.2);
        let r = balance(&params(), &x);
        let t = r.hours.as_ref().expect("hours");
        let plants: f64 = x.thermal.iter().map(|p| p.capacity_mw).sum();
        for h in 0..x.load_mw.len() {
            if t.unserved_mw[h] > 0.0 {
                hours += 1;
                assert!(t.import_mw[h] > x.import_capacity_mw - 1e-6);
                assert!(t.thermal_mw[h] > plants - 1e-6);
                assert!(t.pumped_in_mw[h] < 1e-6, "pumping in a shortage");
                assert_eq!(t.export_mw[h], 0.0);
            }
        }
        assert_eq!(
            r.unserved_hours,
            t.unserved_mw.iter().filter(|u| **u > 0.0).count()
        );
    }
    assert!(hours > 100, "the test needs shortages: {hours}");
}

/// Optimality of one store (the other one idle): between two hours in which the reservoir is empty
/// or full the value of the water is one number, at most the price of the hours at full power and
/// at least the price of the hours at rest.
#[test]
fn water_has_one_value_between_empty_and_full() {
    let mut pinned = 0;
    for seed in 0..60 {
        let mut x = random_country(seed);
        x.pumped = PumpedStorage::default();
        let supply = Supply::new(&params(), &x);
        let r = balance(&params(), &x);
        let t = r.hours.as_ref().expect("hours");
        let (mut low, mut high) = (0.0f64, f64::INFINITY);
        for h in 0..x.load_mw.len() {
            let s = t.storage_mw[h];
            let heat: f64 = x.thermal.iter().map(|p| heat_led(p, h / 24)).sum();
            let need = t.thermal_mw[h] - heat + t.import_mw[h] - t.export_mw[h] + t.unserved_mw[h]
                - t.curtailed_mw[h];
            // What a little more water saves and what a little less costs.
            if s < x.storage.power_mw - 0.01 {
                low = low.max(supply.price(h, need - 0.01));
            }
            if s > 0.01 {
                high = high.min(supply.price(h, need + 0.01));
            }
            assert!(low <= high + 1e-2, "seed {seed}, hour {h}: {low} > {high}");
            let l = t.storage_level_mwh[h];
            let edge = 1e-6 * x.storage.energy_mwh + 1e-3;
            if l < edge || l > x.storage.energy_mwh - edge {
                (low, high) = (0.0, f64::INFINITY);
                pinned += 1;
            }
        }
    }
    assert!(pinned > 100, "the test needs full and empty reservoirs");
}

#[test]
fn a_store_lowers_the_cost_against_a_constant_release() {
    let p = params();
    let mut x = country(90);
    x.foreign_price_eur_mwh = x.load_mw.iter().map(|l| l / 200.0 * (l / 8000.0)).collect();
    let best = balance(&p, &x);
    let mut flat = x.clone();
    let release = x.storage_inflow_mwh[0] / 24.0;
    flat.run_of_river_mw.iter_mut().for_each(|q| *q += release);
    flat.storage_inflow_mwh.fill(0.0);
    flat.pumped = PumpedStorage::default();
    let flat = balance(&p, &flat);
    assert!((best.storage_mwh - 12_000.0 * 90.0).abs() < 1.0);
    assert!(best.cost_eur < flat.cost_eur);
    assert!(best.pumped_out_mwh > 0.0);
    let round_trip = best.pumped_out_mwh / best.pumped_in_mwh;
    assert!((round_trip - 0.87 * 0.9).abs() < 1e-6);
}

/// Four weeks of ordinary weather with one special week in the middle.
fn with_week(change: impl Fn(&mut BalanceInput, usize)) -> (BalanceInput, BalanceResult) {
    let p = params();
    let mut x = country(28);
    for h in 7 * 24..14 * 24 {
        change(&mut x, h);
    }
    x.foreign_price_eur_mwh = foreign_price(
        &p.foreign_price_shape.value,
        p.foreign_price_eur_mwh.value,
        &x.load_mw,
        &x.wind_mw,
        &x.pv_mw,
    );
    let r = balance(&p, &x);
    (x, r)
}

fn week_mean(v: &[f64], week: usize) -> f64 {
    v[week * 168..(week + 1) * 168].iter().sum::<f64>() / 168.0
}

#[test]
fn a_calm_dark_cold_week_brings_high_prices_and_imports() {
    // The plants cannot carry such a week alone.
    let (_, r) = with_week(|x, h| {
        x.thermal[0].capacity_mw = 800.0;
        x.wind_mw[h] *= 0.05;
        x.pv_mw[h] *= 0.1;
        x.run_of_river_mw[h] *= 0.7;
        x.load_mw[h] *= 1.25;
    });
    let t = r.hours.as_ref().expect("hours");
    assert!(week_mean(&t.price_eur_mwh, 1) > 1.2 * week_mean(&t.price_eur_mwh, 3));
    assert!(week_mean(&t.import_mw, 1) > 1.2 * week_mean(&t.import_mw, 3));
    assert!(week_mean(&t.storage_mw, 1) > week_mean(&t.storage_mw, 3));
    assert_eq!(r.unserved_mwh, 0.0);
}

#[test]
fn a_windy_sunny_week_brings_exports_and_then_curtailment() {
    let (x, r) = with_week(|x, h| {
        x.wind_mw[h] = 7000.0;
        x.pv_mw[h] *= 6.0;
    });
    let t = r.hours.as_ref().expect("hours");
    assert!(week_mean(&t.export_mw, 1) > 500.0);
    assert!(week_mean(&t.price_eur_mwh, 1) < week_mean(&t.price_eur_mwh, 3));
    assert!(week_mean(&t.pumped_in_mw, 1) > 0.0);
    let mut closed = x;
    closed.export_capacity_mw = 300.0;
    let r = balance(&params(), &closed);
    assert!(r.curtailed_mwh > 0.0);
}

#[test]
fn a_carbon_price_moves_generation_from_coal_to_gas_and_abroad() {
    let p = params();
    let fleet: Vec<_> = [("gas", 3000.0), ("hard_coal", 2000.0)]
        .iter()
        .map(|f| params::Fleet {
            fuel: f.0.into(),
            capacity_mw: f.1,
            heat_led_share: 0.1,
        })
        .collect();
    let run = |carbon: f64| {
        let mut x = country(30);
        x.thermal = p.plants(&fleet, None, carbon, &[1.0; 30]).expect("fuels");
        balance(&p, &x)
    };
    let (none, high) = (run(0.0), run(80.0));
    assert!(high.emissions_t < 0.6 * none.emissions_t);
    assert!(high.thermal_mwh[1] < none.thermal_mwh[1]);
    assert!(high.net_import_mwh() > none.net_import_mwh());
    // The heat-led part runs whatever the price.
    assert!(high.thermal_mwh[1] >= 200.0 * 24.0 * 30.0 - 1e-3);
}

#[test]
fn water_beyond_the_turbines_spills_and_an_unreachable_level_is_approached() {
    let mut x = country(20);
    x.storage_inflow_mwh.fill(200_000.0);
    let r = balance(&params(), &x);
    assert!(r.spilled_mwh > 0.0);
    // Full turbines all season.
    assert!((r.storage_mwh - 2400.0 * 24.0 * 20.0).abs() < 1.0);
    let mut x = country(20);
    x.storage_inflow_mwh.fill(0.0);
    x.storage.end_mwh = Some(9.0e5);
    let r = balance(&params(), &x);
    assert_eq!(r.storage_mwh, 0.0);
    assert_eq!(r.storage_end_mwh, 5.0e5);
}

#[test]
fn a_country_without_stores_plants_or_neighbours_still_balances() {
    let mut x = country(2);
    x.storage = Reservoirs::default();
    x.pumped = PumpedStorage::default();
    x.thermal.clear();
    x.import_capacity_mw = 0.0;
    x.export_capacity_mw = 0.0;
    let r = balance(&params(), &x);
    assert!(r.unserved_mwh > 0.0 && r.cost_eur.is_finite());
    let inflow: f64 = x.storage_inflow_mwh.iter().sum();
    assert!((r.spilled_mwh - inflow).abs() < 1e-6);
}

#[test]
fn bad_input_is_refused() {
    let mut x = country(2);
    x.wind_mw.pop();
    assert!(x.check().is_err());
    let mut x = country(2);
    x.load_mw[3] = f64::NAN;
    assert!(x.check().is_err());
    let mut x = country(2);
    x.storage.start_mwh = 2.0e6;
    assert!(x.check().is_err());
    assert!(country(2).check().is_ok());
}

#[test]
fn load_adds_up_and_follows_day_type_temperature_and_summer_time() {
    let p = params();
    let shape = &p.load_shape.value;
    let power = CountryPower::parse(include_str!(
        "../../../../regions/austria/power_balance.toml"
    ))
    .expect("country table");
    let holidays: &Holidays = &power.holidays.value;
    // 25 March 2019 is a Monday, summer time begins on the 31st, Easter Monday is 22 April.
    let first = days_from_civil(2019, 3, 25);
    let mut t = vec![10.0; 35];
    t[2] = -5.0;
    let days = load_days(first, &t, holidays);
    assert_eq!(days[0].day_type, DayType::Workday);
    assert_eq!(days[5].day_type, DayType::Saturday);
    assert_eq!(days[6].day_type, DayType::Sunday);
    assert!(!days[5].summer_time && days[6].summer_time);
    assert_eq!(days[28].day_type, DayType::Sunday);
    assert_eq!(days[29].day_type, DayType::Workday);
    let load = hourly_load(shape, 5.0e6, &days);
    assert_eq!(load.len(), 35 * 24);
    assert!((load.iter().sum::<f64>() - 5.0e6).abs() < 1e-3);
    let day = |d: usize| load[d * 24..(d + 1) * 24].iter().sum::<f64>();
    assert!(day(6) < day(5) && day(5) < day(4));
    assert!(day(2) > 1.1 * day(1));
    // The same clock hour comes one hour earlier in summer time.
    assert!((load[7 * 24 + 6] / load[7] - 1.0).abs() < 1e-9);
    let thermal = p
        .plants(
            &power.fleet(2019.0),
            None,
            10.0,
            &heat_factor(&t, 0.4, 3400.0),
        )
        .expect("every fuel has a cost");
    assert!(thermal.iter().all(|x| x.heat_led_mw.len() == 35));
    // Mellach only from 2020.
    let coal = |y: f64| {
        power
            .fleet(y)
            .iter()
            .find(|f| f.fuel == "hard_coal")
            .map(|f| f.capacity_mw)
    };
    assert_eq!((coal(2020.0), coal(2030.0)), (Some(246.0), Some(0.0)));
}
