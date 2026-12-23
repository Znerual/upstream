//! Tests of the outage model on small grids, on the tables of the region and on recorded blackouts.

use std::path::Path;

use super::consequence::{cost_eur_kwh, lost_hours, water_loss};
use super::params::{Basis, Law, OutageParams, PlantKind, RegionOutage, Tables};
use super::recorded::{self, Driver, Fit, Recorded, Sample, held_out};
use super::replay::{IBERIA_2025, ITALY_2003, Replay};
use super::report::{PlantOutcome, Trigger};
use super::restore::{
    Border, Course, Damage, Limit, Node, Origin, Pace, Profile, Restoration, Situation, Source,
    StepKind, restore,
};
use super::trigger::{
    Cause, Collapse, HourStress, WeatherOutage, collapse, collapse_probability, weather_outages,
};
use super::{OutageModel, SeasonInput, weather};
use crate::power_balance::{BalanceInput, BalanceResult, HourlyBalance};

/// The 64 products of the A*64 classification as the economic model writes them.
const PRODUCTS: [&str; 64] = [
    "A01", "A02", "A03", "B", "C10-12", "C13-15", "C16", "C17", "C18", "C19", "C20", "C21", "C22",
    "C23", "C24", "C25", "C26", "C27", "C28", "C29", "C30", "C31_32", "C33", "D", "E36", "E37-39",
    "F", "G45", "G46", "G47", "H49", "H50", "H51", "H52", "H53", "I", "J58", "J59_60", "J61",
    "J62_63", "K64", "K65", "K66", "L68B", "L68A", "M69_70", "M71", "M72", "M73", "M74_75", "N77",
    "N78", "N79", "N80-82", "O", "P", "Q86", "Q87_88", "R90-92", "R93", "S94", "S95", "S96", "T",
];

fn regions() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions")
}

fn params() -> OutageParams {
    let text = std::fs::read_to_string(regions().join("common/outage.toml")).unwrap();
    OutageParams::parse(&text).unwrap()
}

/// Parameters without chance and cold load.
fn plain() -> OutageParams {
    let mut p = params();
    p.start_success.value.values_mut().for_each(|x| *x = 1.0);
    p.cold_load.value.extra = 0.0;
    // Preparation of 1.5 h, 8 % of the load and 20 % of the imports an hour.
    p.pickup_share_per_h.value = Law::fixed(0.08);
    p.import_ramp_factor.value = 2.5;
    p.first_load_h.value = Law::fixed(1.5 + p.border_delay_h.value + 0.05 / 0.08);
    p
}

fn model() -> OutageModel {
    let p = params();
    let text = std::fs::read_to_string(regions().join("austria/outage.toml")).unwrap();
    let tables = Tables::load(&regions(), "austria", &p).unwrap();
    OutageModel::new(p, RegionOutage::parse(&text).unwrap(), tables)
}

fn node(load: f64, thermal: f64) -> Node {
    Node {
        load_mw: Profile::constant(load),
        thermal_mw: Profile::constant(thermal),
        ..Default::default()
    }
}

fn source(state: usize, mw: f64, energy_mwh: f64) -> Source {
    Source {
        id: format!("plant {state}"),
        state,
        kind: PlantKind::Storage,
        mw,
        energy_mwh,
    }
}

/// Three states in a row, a black-start plant in the first one.
fn chain() -> Situation {
    Situation {
        nodes: vec![node(1000.0, 900.0), node(800.0, 900.0), node(600.0, 500.0)],
        ties: vec![(0, 1, 500.0), (1, 2, 300.0)],
        sources: vec![source(0, 400.0, 50_000.0)],
        dark: vec![true; 3],
        damage: Vec::new(),
    }
}

fn country(season: usize) -> SeasonInput {
    let n = 91 * 24;
    SeasonInput {
        season,
        load_mw: (0..n)
            .map(|h| if h % 24 < 6 { 6500.0 } else { 9000.0 })
            .collect(),
        run_of_river_mw: vec![2000.0],
        wind_mw: vec![800.0],
        pv_mw: vec![200.0],
        thermal_mw: vec![4000.0],
        stress: vec![HourStress::Normal; n],
        storage_level: vec![0.5],
        ..Default::default()
    }
}

fn blackout(m: &OutageModel, neighbours_live: bool) -> Trigger {
    let all: Vec<String> = m.tables.borders.iter().map(|b| b.1.clone()).collect();
    Trigger::Collapse(Collapse {
        cause: Cause::External,
        hour: 1002,
        first: 0,
        dark: vec![true; m.tables.states.len()],
        neighbours_dark: if neighbours_live { Vec::new() } else { all },
    })
}

/// Served and unserved load make the load; generation makes served and cold load; every reason is
/// counted once; no tie or plant gives more than it has.
fn check_energy(sit: &Situation, r: &Restoration) {
    for (s, c) in r.states.iter().enumerate() {
        for h in 0..r.hours {
            assert!(c.served_mw[h] >= 0.0 && c.served_mw[h] <= c.load_mw[h] + 1e-6);
            assert_eq!(c.load_mw[h], sit.nodes[s].load_mw.at(h));
        }
        let parts: f64 = c.unserved_by_mwh.iter().sum();
        let unserved = c.unserved_mwh();
        assert!(
            (parts - unserved).abs() < 1e-6 * (1.0 + unserved),
            "{parts} {unserved}"
        );
    }
    for h in 0..r.hours {
        let sum = |f: fn(&Course) -> &Vec<f64>| r.states.iter().map(|c| f(c)[h]).sum::<f64>();
        let used = sum(|c| &c.served_mw) + sum(|c| &c.cold_mw);
        let made = sum(|c| &c.supply_mw);
        assert!(
            (made - used).abs() < 1e-4 * (1.0 + made),
            "hour {h}: {made} {used}"
        );
    }
    for (s, log) in sit.sources.iter().zip(&r.sources) {
        assert!(log.generated_mwh <= s.energy_mwh + 1e-6);
        assert!(log.generated_mwh <= s.mw * r.hours as f64 + 1e-6);
    }
}

#[test]
fn energy_closes_in_every_hour_and_reasons_add_up() {
    let mut p = params();
    for seed in 0..20u64 {
        let mut sit = chain();
        sit.nodes[0].load_mw = Profile((0..100).map(|h| 800.0 + 10.0 * (h % 24) as f64).collect());
        sit.damage = vec![Damage {
            state: 1,
            share: 0.3,
            repair_h: 8.0,
        }];
        p.pickup_share_per_h.value = Law::fixed(0.05 + 0.02 * seed as f64);
        let r = restore(&p, &sit, &mut { seed });
        check_energy(&sit, &r);
        assert!(r.states[1].unserved_by_mwh[0] > 0.0);
    }
}

#[test]
fn with_constant_load_and_enough_plants_the_restoration_never_goes_back() {
    let r = restore(&params(), &chain(), &mut 3);
    assert!(r.complete);
    for c in &r.states {
        assert!(c.served_mw.windows(2).all(|w| w[1] >= w[0] - 1e-6));
    }
    assert!((r.share(r.hours - 1) - 1.0).abs() < 1e-6);
}

#[test]
fn voltage_travels_along_the_ties_from_the_plant() {
    let r = restore(&plain(), &chain(), &mut 1);
    let first = |s: usize| {
        r.steps
            .iter()
            .find_map(|x| match &x.kind {
                StepKind::Voltage { origin, via } if x.state == s => {
                    Some((x.hour, origin.clone(), *via))
                }
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(first(0), (2, Origin::Plant(0), None));
    assert_eq!(first(1), (3, Origin::Plant(0), Some(0)));
    assert_eq!(first(2), (4, Origin::Plant(0), Some(1)));
}

#[test]
fn no_restoration_without_a_black_start_or_a_live_neighbour() {
    let p = params();
    let dark = |r: &Restoration| {
        r.states
            .iter()
            .all(|c| c.served_mw.iter().all(|x| *x == 0.0))
    };
    let mut sit = chain();
    sit.sources.clear();
    let r = restore(&p, &sit, &mut 1);
    assert!(dark(&r) && !r.complete && r.steps.is_empty());
    check_energy(&sit, &r);

    // An empty reservoir starts nothing either.
    let mut sit = chain();
    sit.sources[0].energy_mwh = p.min_start_hours.value * 400.0 - 1.0;
    let r = restore(&p, &sit, &mut 1);
    assert!(dark(&r) && r.sources[0].empty);

    // A neighbour helps only while it has voltage itself.
    for live in [false, true] {
        sit.nodes[2].borders = vec![Border {
            neighbour: "X".into(),
            mw: 400.0,
            live_from_h: if live { 0.0 } else { f64::INFINITY },
        }];
        let r = restore(&p, &sit, &mut 1);
        assert_eq!(dark(&r), !live);
    }
}

#[test]
fn a_store_that_runs_dry_drops_its_load() {
    // 400 MW for 5 hours and nothing else.
    let sit = Situation {
        nodes: vec![node(400.0, 0.0)],
        sources: vec![source(0, 400.0, 2000.0)],
        dark: vec![true],
        ..Default::default()
    };
    let r = restore(&plain(), &sit, &mut 1);
    check_energy(&sit, &r);
    assert!((r.sources[0].generated_mwh - 2000.0).abs() < 1e-3);
    assert_eq!(*r.states[0].served_mw.last().unwrap(), 0.0);
    assert!(r.states[0].unserved_by_mwh[4] > 0.0);
}

#[test]
fn a_full_tie_limits_the_state_behind_it() {
    let sit = Situation {
        nodes: vec![node(100.0, 5000.0), node(1000.0, 0.0)],
        ties: vec![(0, 1, 250.0)],
        sources: vec![source(0, 500.0, 1e6)],
        dark: vec![true; 2],
        ..Default::default()
    };
    let r = restore(&plain(), &sit, &mut 1);
    check_energy(&sit, &r);
    assert!((r.states[1].served_mw.last().unwrap() - 250.0).abs() < 1e-3);
    assert!(!r.complete);
}

#[test]
fn islands_are_joined_and_cold_load_costs_generation() {
    let mut sit = chain();
    sit.sources.push(source(2, 300.0, 50_000.0));
    let r = restore(&plain(), &sit, &mut 1);
    assert!(
        r.steps
            .iter()
            .any(|s| matches!(s.kind, StepKind::Joined { with: Some(_) }))
    );
    let mut p = plain();
    p.cold_load.value.extra = 0.5;
    let cold = restore(&p, &sit, &mut 1);
    check_energy(&sit, &cold);
    assert!(cold.states.iter().flat_map(|c| &c.cold_mw).sum::<f64>() > 0.0);
    assert!(r.states.iter().flat_map(|c| &c.cold_mw).sum::<f64>() < 1e-3);
}

#[test]
fn a_weather_outage_ends_with_the_repair() {
    let mut sit = chain();
    sit.dark = vec![false; 3];
    sit.damage = vec![Damage {
        state: 1,
        share: 0.4,
        repair_h: 5.0,
    }];
    let r = restore(&params(), &sit, &mut 1);
    check_energy(&sit, &r);
    assert!(r.complete);
    assert_eq!(r.hours, 11);
    // Mean time off of those cut off: 5 h and half an hour step.
    let hours = r.states[1].unserved_mwh() / (0.4 * 800.0);
    assert!((hours - 5.5).abs() < 0.01, "{hours}");
    assert_eq!(r.states[0].unserved_mwh() + r.states[2].unserved_mwh(), 0.0);
}

/// The laws of `outage.toml` are the estimates from the recorded curves, and the size of the system is
/// left out of the pick-up rate because the held-out half of the cases does not confirm it.
#[test]
fn the_pace_comes_from_the_recorded_restorations() {
    let cases = recorded::parse(recorded::CASES, recorded::CURVES).unwrap();
    assert_eq!(cases.len(), 16);
    for c in &cases {
        assert!(c.curve.windows(2).all(|w| w[1].0 >= w[0].0), "{}", c.id);
        assert!(
            c.curve.iter().all(|q| (-0.03..1.4).contains(&q.1)),
            "{}",
            c.id
        );
    }
    let samples = |f: fn(&Recorded) -> Option<f64>| -> Vec<(usize, Sample)> {
        cases
            .iter()
            .enumerate()
            .filter_map(|(k, c)| Some((k, Sample::new(c, f(c)?))))
            .collect()
    };
    let p = params();
    let check = |law: &Law, driver: Driver, samples: &[(usize, Sample)]| {
        let all: Vec<Sample> = samples.iter().map(|s| s.1).collect();
        let fit = Fit::new(driver, &all).unwrap();
        for s in &all {
            let gw = s.ln_gw.exp();
            let law = Law {
                least: 1e-9,
                most: 1e9,
                ..*law
            };
            let median = law.at(1000.0 * gw, s.live > 0.5, 0.0);
            assert!((median.ln() - fit.predict(s)).abs() < 0.02);
        }
        assert!((law.spread - fit.spread).abs() < 0.01);
        let values = all.iter().map(|s| s.ln_value.exp());
        let (least, most) = values.fold((f64::MAX, 0.0f64), |a, x| (a.0.min(x), a.1.max(x)));
        assert!((law.least / least - 1.0).abs() < 0.05, "{least}");
        assert!((law.most / most - 1.0).abs() < 0.05, "{most}");
    };
    let rates = samples(Recorded::rate_per_h);
    check(&p.pickup_share_per_h.value, Driver::Constant, &rates);
    let (half, one) = held_out(Driver::Constant, &rates).unwrap();
    let (half_size, one_size) = held_out(Driver::Size, &rates).unwrap();
    assert!(half_size > half && one_size < one);
    let delays = samples(Recorded::delay_h);
    check(&p.first_load_h.value, Driver::Both, &delays);
    let (half, one) = held_out(Driver::Both, &delays).unwrap();
    for d in [Driver::Constant, Driver::Size, Driver::Neighbours] {
        let other = held_out(d, &delays).unwrap();
        assert!(half < other.0 && one < other.1, "{d:?}");
    }
}

#[test]
fn the_pace_is_drawn_once_per_blackout_and_stays_in_the_recorded_range() {
    let (p, sit) = (params(), chain());
    let mut seed = 5;
    let mut rates: Vec<f64> = (0..2001)
        .map(|_| Pace::draw(&p, &sit, &mut seed).pickup_share_per_h)
        .collect();
    rates.sort_by(f64::total_cmp);
    let law = &p.pickup_share_per_h.value;
    assert!(rates[0] >= law.least && rates[2000] <= law.most.min(1.0));
    assert!((rates[1000] / law.median - 1.0).abs() < 0.1);
    // A weather outage leaves the generator alone.
    let mut lit = chain();
    lit.dark = vec![false; 3];
    let mut other = 5;
    Pace::draw(&p, &lit, &mut other);
    assert_eq!(other, 5);
}

/// Recorded events are tests of record: they hold the distance to the record and do not ask for a fit.
/// The spread of the model takes in both records; only the last hours of Italy are out of its reach,
/// because Sicily hangs on 200 MW (docs/modules/outage.md).
#[test]
fn the_records_of_italy_and_spain_lie_inside_the_spread_of_the_model() {
    let inside = |text: &str| {
        let replay = Replay::parse(text).unwrap();
        replay.measured[0].rank(&replay.run(&params(), 200))
    };
    let italy = inside(ITALY_2003);
    assert!(italy[..2].iter().all(|q| (0.2..0.8).contains(&q.2)));
    assert_eq!(italy[2].2, 1.0);
    let spain = inside(IBERIA_2025);
    assert!(spain.iter().all(|q| (0.2..0.8).contains(&q.2)), "{spain:?}");
}

/// With the rate and the delay of the event itself the steps of the model give the course of Spain
/// within 15 % after the first point.
#[test]
fn spain_2025_follows_from_its_own_pace() {
    let cases = recorded::parse(recorded::CASES, recorded::CURVES).unwrap();
    let own = cases.iter().find(|c| c.id == "spain_2025").unwrap();
    let replay = Replay::parse(IBERIA_2025).unwrap();
    let (rate, first) = (own.rate_per_h().unwrap(), own.delay_h().unwrap());
    let runs = replay.run_with(&params(), rate, first, 50);
    for (h, recorded, model) in &replay.measured[0].compare(&runs)[1..] {
        let ratio = model / recorded;
        assert!(
            (0.85..1.15).contains(&ratio),
            "hour {h}: {recorded} {model}"
        );
    }
}

#[test]
fn an_island_takes_load_in_steps_of_its_running_plants() {
    let mut p = plain();
    p.island_pickup_share_per_h.value = 0.1;
    let sit = chain();
    let slow = restore(&p, &sit, &mut 1);
    check_energy(&sit, &slow);
    // Hour 2: the plant alone, 400 MW, in a state of 1,000 MW.
    assert!((slow.states[0].served_mw[2] - 0.1 * 400.0).abs() < 1e-3);
    let waits = |r: &Restoration| -> f64 {
        r.states
            .iter()
            .map(|c| c.unserved_by_mwh[Limit::Island as usize])
            .sum()
    };
    assert!(waits(&slow) > 0.0);
    // With the interconnected system at hand the rule is out of force after the first hour.
    let mut linked = chain();
    linked.nodes[0].borders.push(Border {
        neighbour: "abroad".into(),
        mw: 1.0,
        live_from_h: 0.0,
    });
    assert!(waits(&restore(&p, &linked, &mut 1)) < waits(&slow));
    p.island_pickup_share_per_h.value = 1.0;
    assert!(restore(&p, &sit, &mut 1).states[0].served_mw[2] > slow.states[0].served_mw[2]);
}

#[test]
fn a_dark_neighbour_gives_voltage_when_it_is_back() {
    let mut sit = chain();
    sit.sources.clear();
    sit.nodes[1].borders.push(Border {
        neighbour: "abroad".into(),
        mw: 500.0,
        live_from_h: 6.0,
    });
    let r = restore(&plain(), &sit, &mut 1);
    let first = r.steps.first().unwrap();
    assert_eq!((first.hour, first.state), (6, 1));
}

#[test]
fn the_tables_of_the_region_are_complete() {
    let m = model();
    let t = &m.tables;
    assert!(!m.region.enabled);
    let sum = |f: fn(&super::params::State) -> f64| t.states.iter().map(f).sum::<f64>();
    for total in [
        sum(|s| s.load_share),
        sum(|s| s.hydro_share),
        sum(|s| s.wind_share),
        sum(|s| s.pv_share),
        sum(|s| s.thermal_share),
    ] {
        assert!((total - 1.0).abs() < 1e-9);
    }
    for s in &t.states {
        let sectors: f64 = s.sector_share.iter().sum();
        assert!(sectors > 0.8 && sectors < 1.0, "{}: {sectors}", s.name);
    }
    for p in PRODUCTS {
        assert!(t.sector_of(p).is_some(), "{p}");
    }
    assert!(t.plants.iter().any(|p| p.basis == Basis::Named));
    // Every state hangs on the grid.
    let mut seen = vec![false; t.states.len()];
    seen[0] = true;
    for _ in 0..t.states.len() {
        for (a, b, _) in &t.ties {
            let any = seen[*a] || seen[*b];
            seen[*a] = any;
            seen[*b] = any;
        }
    }
    assert!(seen.iter().all(|x| *x));
}

#[test]
fn a_nationwide_blackout_is_reported_with_parts_that_add_up() {
    let m = model();
    for live in [true, false] {
        let e = m.event(&country(0), blackout(&m, live), &mut 5);
        let r = &e.report;
        assert!(r.complete);
        let by_state: f64 = r.states.iter().map(|s| s.unserved_mwh).sum();
        let by_reason: f64 = r
            .states
            .iter()
            .flat_map(|s| &s.unserved_by)
            .map(|x| x.1)
            .sum();
        let by_sector: f64 =
            r.sectors.iter().map(|s| s.unserved_mwh).sum::<f64>() + r.grid_losses_mwh;
        let course: f64 = e.course.states.iter().map(Course::unserved_mwh).sum();
        for x in [by_state, by_reason, by_sector, course] {
            assert!((x - r.unserved_mwh).abs() < 1e-3, "{x} {}", r.unserved_mwh);
        }
        // Every dark state names the origin of its voltage; with dark neighbours only plants can be it.
        for s in &r.states {
            let (_, origin, _) = s.voltage.as_ref().unwrap();
            assert!(live || matches!(origin, Origin::Plant(_)));
        }
        let restored: usize = r.plants.iter().map(|p| p.restored.len()).sum();
        assert!(live || restored == r.states.len());
        assert!(!r.services.is_empty());
        for w in &r.water {
            assert!(w.worst_share <= w.without_reserve + 1e-9 && w.after_h <= w.worst_h);
        }
    }
}

#[test]
fn empty_reservoirs_leave_the_storage_plants_out() {
    let m = model();
    let mut input = country(0);
    let full = m.event(&input, blackout(&m, false), &mut 5);
    // The water simulation empties one reservoir: only its plants fail.
    let plant = m.tables.plants.iter().find(|p| !p.reservoir.is_empty());
    let body = &plant.unwrap().reservoir;
    input.reservoir_level.insert(body.clone(), 0.0);
    let one = m.situation(&input, 0, vec![true; 9], &[], Vec::new());
    for (s, p) in one
        .sources
        .iter()
        .zip(m.tables.plants.iter().filter(|p| p.basis != Basis::Rule))
    {
        assert_eq!(s.energy_mwh == 0.0, p.reservoir == *body, "{}", s.id);
    }
    input.reservoir_level.clear();
    input.storage_level = vec![0.0];
    let empty = m.event(&input, blackout(&m, false), &mut 5);
    assert!(
        empty
            .report
            .plants
            .iter()
            .any(|p| p.outcome == PlantOutcome::EmptyReservoir || p.generated_mwh == 0.0)
    );
    assert!(empty.report.unserved_mwh > full.report.unserved_mwh);
}

#[test]
fn a_season_depends_on_the_seed_only_and_is_quiet_without_events() {
    let m = model();
    let input = country(0);
    let run = |mut seed: u64| m.season(&input, &mut seed);
    assert_eq!(run(7), run(7));
    assert!((0..20).any(|k| run(k) != run(7)));
    let quiet = SeasonInput {
        weather: Some(Vec::new()),
        ..input
    };
    let mut p = m.clone();
    p.params.external_rate_per_year.value = 0.0;
    let out = p.season(&quiet, &mut 1);
    assert!(out.events.is_empty());
    assert!(out.economy.availability.iter().all(|x| *x == 1.0));
    assert!(out.economy.closed.iter().all(|x| *x == 0.0));
    assert!(out.water.availability.iter().all(|x| *x == 1.0));
}

#[test]
fn the_economy_gets_cells_and_weeks() {
    let mut m = model();
    m.params.external_rate_per_year.value = 1e6;
    let input = SeasonInput {
        weather: Some(Vec::new()),
        ..country(0)
    };
    let out = m.season(&input, &mut 1);
    let e = &out.economy;
    let products: Vec<String> = PRODUCTS.iter().map(|p| p.to_string()).collect();
    let mut states = e.states.clone();
    let cells = e.closed_cells(&m.tables, &states, &products);
    assert_eq!(cells.len(), 9 * 64);
    assert!(cells.iter().all(|c| (0.0..=1.0).contains(c)));
    assert!(cells.iter().any(|c| *c > 0.0));
    // The caller's order of the states counts, and an unknown state loses nothing.
    states.reverse();
    states.push("?".into());
    let turned = e.closed_cells(&m.tables, &states, &products);
    assert_eq!(turned[8 * 64..9 * 64], cells[..64]);
    assert!(turned[9 * 64..].iter().all(|c| *c == 0.0));
    let weeks = e.weekly(0);
    assert_eq!(weeks.len(), 13);
    let lost: f64 = weeks.iter().map(|w| 1.0 - w).sum::<f64>() * 7.0 * 24.0;
    let course: f64 = out.events[0].course.states[0]
        .load_mw
        .iter()
        .zip(&out.events[0].course.states[0].served_mw)
        .map(|(l, s)| 1.0 - s / l)
        .sum();
    assert!((lost - course).abs() < 1e-6, "{lost} {course}");
}

/// The industry of a state stands still for as many hours in the days as in the closed cells.
#[test]
fn the_days_of_the_closed_industry_add_up_to_the_closed_cells() {
    let m = model();
    let e = m.event(&country(0), blackout(&m, true), &mut 1);
    let mut days = super::EconomyOutage::undisturbed(&m.tables, 91);
    for (s, c) in e.course.states.iter().enumerate() {
        days.take(&m.tables, s, 30, c);
    }
    let n = m.tables.sectors.len();
    for (s, state) in m.tables.states.iter().enumerate() {
        let industry = |k: &usize| m.tables.sectors[*k].is_industry();
        let all: f64 = (0..n).filter(industry).map(|k| state.sector_share[k]).sum();
        let closed: f64 = (0..n)
            .filter(industry)
            .map(|k| state.sector_share[k] / all * days.closed[s * n + k])
            .sum();
        let by_day = (0..91).map(|d| days.on_day(s, d).1).sum::<f64>() / 91.0;
        assert!((closed - by_day).abs() < 1e-9 && closed > 0.0);
        assert_eq!(days.on_day(s, 0), (1.0, 0.0));
    }
}

fn total_blackout(hours: usize) -> Course {
    Course {
        load_mw: vec![100.0; hours],
        served_mw: vec![0.0; hours],
        ..Default::default()
    }
}

#[test]
fn water_fails_with_time_and_the_levers_delay_it() {
    let p = params();
    let c = total_blackout(72);
    let loss = water_loss(&p, 0.7, 0.0, 0.0, &c);
    assert!((loss[71] - 0.3).abs() < 1e-9);
    assert!(loss[..72].windows(2).all(|w| w[1] >= w[0]));
    // Water is back a few hours after the electricity.
    assert_eq!(loss.len(), 72 + p.water_refill_h.value as usize);
    let power = water_loss(&p, 0.7, 0.5, 0.0, &c);
    let tank = water_loss(&p, 0.7, 0.0, 12.0, &c);
    for h in 0..72 {
        assert!((power[h] - 0.5 * loss[h]).abs() < 1e-9);
        assert!(tank[h] <= loss[h]);
    }
    assert_eq!(tank[11], 0.0);
}

#[test]
fn costs_meet_the_published_outages() {
    let m = model();
    for s in &m.tables.sectors {
        assert!((cost_eur_kwh(s, 1.0) - s.cost_1h).abs() < 1e-9);
        assert!((cost_eur_kwh(s, 48.0) - s.cost_48h).abs() < 1e-9);
        assert_eq!(lost_hours(s, &total_blackout(0)), 0.0);
    }
    // 48 h without electricity in the whole country: 1,690 million EUR for 424 GWh in January
    // (Reichl et al., table 3-6). The model has its own split of the load by sector.
    let gwh = 424.0;
    let meur: f64 = m
        .tables
        .states
        .iter()
        .flat_map(|x| {
            x.sector_share
                .iter()
                .zip(&m.tables.sectors)
                .map(move |(k, s)| gwh * x.load_share * k * s.cost_48h)
        })
        .sum();
    assert!((1690.0 / 1.3..1690.0 * 1.3).contains(&meur), "{meur}");
}

#[test]
fn stress_raises_the_chance_of_a_collapse() {
    let p = params();
    let mut stress = vec![HourStress::Normal; 2184];
    let normal = collapse_probability(&p, &stress);
    // A quarter of the yearly rate.
    assert!((normal - p.external_rate_per_year.value / 4.0).abs() < 1e-4);
    stress[..100].fill(HourStress::Limit);
    let limit = collapse_probability(&p, &stress);
    stress[..100].fill(HourStress::Unserved);
    let unserved = collapse_probability(&p, &stress);
    assert!(normal < limit && limit < unserved);

    // The draw follows the probability, and shortage is named as the cause.
    let runs = 40_000;
    let (mut seed, mut found, mut shortage) = (1, 0, 0);
    for _ in 0..runs {
        if let Some(c) = collapse(
            &p,
            &stress,
            &[],
            &[1.0, 1.0],
            &[(0, 1, 1.0)],
            &[],
            &mut seed,
        ) {
            found += 1;
            shortage += usize::from(c.cause == Cause::Shortage { hours: 100 });
            assert!(c.dark[c.first]);
        }
    }
    let share = found as f64 / runs as f64;
    assert!((share / unserved - 1.0).abs() < 0.1, "{share} {unserved}");
    assert!(shortage * 2 > found);
}

#[test]
fn weather_outages_meet_the_statistics() {
    // Exceptional events added 11.5 customer minutes a year in 2005 to 2025 (testdata/outage_statistics.csv).
    // The table was set to this order.
    let m = model();
    let (mut seed, years) = (1, 4000);
    let mut minutes = 0.0;
    for k in 0..4 * years {
        for w in weather_outages(&m.params, k % 4, 2184, m.tables.states.len(), &mut seed) {
            assert!(w.hour < 2184 && w.share > 0.0 && w.share <= 1.0);
            minutes += w.share * w.repair_h * 60.0 * m.tables.states[w.state].load_share;
        }
    }
    let year = minutes / years as f64;
    assert!((5.5..18.0).contains(&year), "{year}");
}

#[test]
fn a_weather_outage_can_grow_into_a_collapse() {
    let mut p = params();
    p.external_rate_per_year.value = 0.0;
    p.escalation_at_full_loss.value = 1.0;
    let w = WeatherOutage {
        kind: "storm".into(),
        state: 1,
        hour: 5,
        share: 1.0,
        repair_h: 6.0,
        measure: 0.0,
    };
    let stress = [HourStress::Normal; 24];
    let c = collapse(
        &p,
        &stress,
        std::slice::from_ref(&w),
        &[1.0, 1.0],
        &[],
        &["X".into()],
        &mut 1,
    )
    .unwrap();
    assert_eq!(c.cause, Cause::Weather(w));
    // No tie, so the other state keeps its voltage; the neighbours do too.
    assert_eq!(c.dark, [false, true]);
    assert!(c.neighbours_dark.is_empty());
}

#[test]
fn a_dark_state_is_fed_by_its_live_neighbour() {
    let mut sit = chain();
    sit.sources.clear();
    sit.dark = vec![false, true, true];
    let r = restore(&plain(), &sit, &mut 1);
    check_energy(&sit, &r);
    assert!(r.complete);
    assert_eq!(r.states[0].unserved_mwh(), 0.0);
    assert!(r.states[2].unserved_by_mwh[Limit::NoVoltage as usize] > 0.0);
}

/// A day of the hourly balance with imports at the limit in hour 3 and unserved load in hour 4.
fn balance_day() -> (BalanceInput, HourlyBalance) {
    let n = 24;
    let mut input = BalanceInput {
        load_mw: vec![100.0; n],
        run_of_river_mw: vec![10.0; n],
        wind_mw: vec![0.0; n],
        pv_mw: vec![0.0; n],
        must_run_mw: vec![5.0; n],
        import_capacity_mw: 50.0,
        ..Default::default()
    };
    input.storage.energy_mwh = 200.0;
    let mut hours = HourlyBalance {
        import_mw: vec![10.0; n],
        thermal_mw: vec![60.0; n],
        unserved_mw: vec![0.0; n],
        storage_level_mwh: vec![50.0; n],
        pumped_level_mwh: vec![0.0; n],
        ..Default::default()
    };
    hours.import_mw[3] = 50.0;
    hours.import_mw[4] = 50.0;
    hours.unserved_mw[4] = 1.0;
    (input, hours)
}

#[test]
fn the_balance_gives_the_stress_of_the_hours() {
    let (input, hours) = balance_day();
    let mut result = BalanceResult::default();
    assert!(SeasonInput::from_balance(0, &params(), &input, &result).is_err());
    result.hours = Some(hours);
    let s = SeasonInput::from_balance(0, &params(), &input, &result).unwrap();
    assert_eq!(
        s.stress[2..5],
        [HourStress::Normal, HourStress::Limit, HourStress::Unserved]
    );
    assert_eq!(s.storage_level[0], 0.25);
}

#[test]
fn storm_and_wet_snow_indices() {
    let p = params();
    assert_eq!(weather::storm_index(&p, 9.0, 10.0), 0.0);
    assert!((weather::storm_index(&p, 15.0, 10.0) - 0.125).abs() < 1e-12);
    assert_eq!(weather::storm_index(&p, 15.0, 0.0), 0.0);
    let w = p.wet_snow.value;
    let middle = 0.5 * (w.cold_c + w.warm_c);
    assert!((weather::wet_snow_mm(&w, 12.0, middle) - 12.0).abs() < 1e-12);
    assert_eq!(weather::wet_snow_mm(&w, 12.0, w.warm_c), 0.0);
    assert_eq!(weather::wet_snow_mm(&w, 12.0, -10.0), 0.0);
    assert_eq!(weather::wet_snow_index(&w, w.threshold_mm), 0.0);
    assert!((weather::wet_snow_index(&w, 2.0 * w.threshold_mm) - 1.0).abs() < 1e-12);
    assert_eq!(weather::quantile(&mut [3.0, 1.0, 2.0], 0.5), 2.0);
}

/// Two states, three days: a storm in state 1 on day 1, wet snow in state 0 on day 2.
fn weather_season() -> weather::WeatherDays {
    let mut w = weather::WeatherDays::new(3, 2);
    let day = |index, measure, hour| weather::DayIndex {
        index,
        measure,
        hour,
    };
    w.add(1, 1, 0.5, day(0.4, 25.0, 15), Default::default());
    w.add(1, 1, 0.5, day(0.2, 20.0, 15), Default::default());
    w.add(2, 0, 1.0, Default::default(), day(5.0, 60.0, 12));
    w
}

#[test]
fn simulated_weather_makes_the_outages() {
    let p = params();
    let w = weather_season();
    let flood = weather::FloodHit {
        state: 0,
        day: 0,
        share: 0.1,
        return_years: 200.0,
    };
    let run = |seed: u64| weather::simulated_outages(&p, &w, &[flood], &mut { seed });
    let a = run(5);
    assert_eq!(a, run(5));
    assert_eq!(
        a.iter()
            .map(|x| (x.kind.as_str(), x.state, x.hour))
            .collect::<Vec<_>>(),
        [
            (weather::FLOOD, 0, 12),
            (weather::STORM, 1, 39),
            (weather::WET_SNOW, 0, 60)
        ]
    );
    assert_eq!(a[1].measure, 25.0);
    // The spread keeps the mean.
    let mean = (0..4000).map(|s| run(s)[1].share).sum::<f64>() / 4000.0;
    let expected = w.expected(&p, weather::STORM, 1, 1);
    assert!((expected - 0.3 * p.storm.value.share).abs() < 1e-12);
    assert!((mean / expected - 1.0).abs() < 0.05, "{mean} {expected}");
    let calm = weather::WeatherDays::new(3, 2);
    assert!(weather::simulated_outages(&p, &calm, &[], &mut 1).is_empty());
}

#[test]
fn heat_stops_thermal_power_and_raises_the_stress() {
    let p = params();
    let h = p.heat.value;
    assert_eq!(
        weather::heat_loss(&p, h.water_c, h.flow_share),
        h.loss_share
    );
    assert_eq!(weather::heat_loss(&p, h.water_c - 0.1, 0.0), 0.0);
    assert_eq!(weather::heat_loss(&p, 40.0, h.flow_share + 0.1), 0.0);

    let (input, hours) = balance_day();
    let result = BalanceResult {
        hours: Some(hours),
        ..Default::default()
    };
    let mut s = SeasonInput::from_balance(2, &p, &input, &result).unwrap();
    let before = s.clone();
    s.stop_thermal(&p, &input, &result, &[]);
    assert_eq!(s, before);
    let days = s.load_mw.len().div_ceil(24);
    s.stop_thermal(&p, &input, &result, &vec![1.0; days]);
    assert!(s.thermal_mw.iter().all(|x| *x == 0.0));
    assert!(s.stress.iter().all(|x| *x == HourStress::Unserved));
}
