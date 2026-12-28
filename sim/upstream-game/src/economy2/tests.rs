//! Tests of the economic model on a small country of five products and three states, with the rules of the repository.

use std::path::Path;
use std::sync::Arc;

use super::csv::Csv;
use super::cycle::{self, Coefficient, Quarter, SHOCKS, Shock, VARIABLES};
use super::firms::Conditions;
use super::price_fit;
use super::prices::{self, Costs, Drivers, PriceState, Prices};
use super::rules::TrendSource;
use super::shock::{
    Baseline, Disturbance, ELECTRICITY, FLOOD, FOREIGN, INPUT, ORDERS, Outage, SHORTAGE, WATER,
    WEEKS,
};
use super::split::{self, National, Regions, SplitSettings};
use super::tables::{NamedFirm, Ratios, StateInfo};
use super::*;
use crate::data::test_config;
use crate::turn::{Decisions, TurnResult, resolve_turn};

const PRODUCTS: [&str; 5] = ["A01", "C10-12", "D", "F", "G46"];

fn national() -> National {
    // Domestic flows from the row to the column, million EUR a year.
    let flows = vec![
        5.0, 40.0, 0.0, 0.0, 2.0, //
        8.0, 30.0, 1.0, 10.0, 12.0, //
        2.0, 10.0, 15.0, 2.0, 6.0, //
        1.0, 3.0, 2.0, 20.0, 5.0, //
        6.0, 20.0, 2.0, 12.0, 15.0,
    ];
    let demand = [
        vec![10.0, 60.0, 25.0, 5.0, 80.0],
        vec![0.0, 10.0, 0.0, 90.0, 15.0],
        vec![0.0, 0.0, 0.0, 4.0, 5.0],
        vec![20.0, 120.0, 10.0, 2.0, 40.0],
        vec![1.0, -1.0, 0.0, 0.0, 0.0],
    ];
    let output: Vec<f64> = (0..5)
        .map(|i| {
            flows[i * 5..(i + 1) * 5].iter().sum::<f64>()
                + demand.iter().map(|d: &Vec<f64>| d[i]).sum::<f64>()
        })
        .collect();
    let value_added = (0..5)
        .map(|j| 0.8 * (output[j] - (0..5).map(|i| flows[i * 5 + j]).sum::<f64>()))
        .collect();
    National {
        products: PRODUCTS.map(String::from).to_vec(),
        flows,
        demand,
        output,
        value_added,
    }
}

fn tables() -> Tables {
    let t = national();
    let regions = Regions {
        position: vec![(47.0, 11.0), (48.0, 14.0), (48.2, 16.4)],
        income: vec![20.0, 40.0, 60.0],
        investment: vec![25.0, 40.0, 50.0],
        sectors: vec![
            ("A".into(), vec![3.0, 5.0, 1.0]),
            ("BDE".into(), vec![4.0, 5.0, 6.0]),
            ("C".into(), vec![10.0, 40.0, 20.0]),
            ("F".into(), vec![6.0, 10.0, 12.0]),
            ("GHI".into(), vec![10.0, 20.0, 40.0]),
        ],
        persons: vec![None; 5],
    };
    let cells = split::split(
        &t,
        &regions,
        &SplitSettings {
            delta: 0.3,
            beta: 1.0,
        },
    )
    .expect("split");
    // Persistence of 0.5 in every variable but the gap, small shocks, one deep crisis.
    let equations = cycle::EQUATIONS
        .iter()
        .map(|(y, terms)| {
            let c = terms
                .iter()
                .map(|(variable, lag)| Coefficient {
                    variable: *variable,
                    lag: *lag,
                    value: if variable == y { 0.5 } else { 0.1 },
                })
                .collect();
            (*y, c)
        })
        .collect();
    let first = cycle::quarter_index("2006Q1").expect("quarter");
    let residuals: Vec<(i32, Shock)> = (0..56)
        .map(|i| {
            let q = first + i;
            let deep = (11..14).contains(&i);
            let x = if deep {
                -3.0
            } else {
                0.8 * (f64::from(i) * 2.3).sin()
            };
            (q, std::array::from_fn(|k| x * (1.0 - 0.05 * k as f64)))
        })
        .collect();
    let start = cycle::quarter_index("1996Q1").expect("quarter");
    let end = cycle::quarter_index("2026Q3").expect("quarter");
    let record: Vec<(i32, Quarter)> = (start..=end)
        .map(|q| {
            (
                q,
                std::array::from_fn(|k| (f64::from(q) + k as f64).cos() * 0.3),
            )
        })
        .collect();
    let ratio = Ratios {
        equity: [10.0, 30.0, 55.0],
        cash: [2.0, 8.0, 20.0],
        operating_result: [0.0, 5.0, 11.0],
        bank_debt: [0.0, 15.0, 40.0],
        turnover: [1.0, 1.5, 2.3],
        material: [30.0, 45.0, 58.0],
    };
    let firm = |name: &str, product: usize, state: usize, share: f64| NamedFirm {
        id: name.into(),
        name: name.into(),
        product,
        state,
        share,
        basis: "revenue".into(),
        flag: String::new(),
        revenue_meur: Some(1.0),
        year: Some(2022),
        parent: String::new(),
        source: "test".into(),
    };
    Tables {
        products: t.products.clone(),
        prices: None,
        state_shocks: Vec::new(),
        partners: Default::default(),
        world: Vec::new(),
        builders: vec![("Alpha Bau AG".into(), 3.0), ("Beta Bau GmbH".into(), 1.0)],
        foreign: None,
        sizes: Vec::new(),
        states: ["West", "Mid", "East"]
            .iter()
            .enumerate()
            .map(|(i, n)| StateInfo {
                code: i as u32 + 1,
                name: (*n).into(),
            })
            .collect(),
        coefficients: t.coefficients(),
        persons: cells.value_added.iter().map(|v| 10.0 * v).collect(),
        cells,
        equations,
        weights: t.weights(),
        residuals,
        record,
        mean_growth: 0.4,
        trend: vec![(2025, 0.8, 0.2), (2050, 0.7, 0.0), (2080, 0.9, -0.1)],
        ratios: "CFG".chars().map(|c| (c, ratio)).collect(),
        firms: vec![
            firm("Alpha Foods", 1, 1, 0.3),
            firm("Beta Power", 2, 2, 0.5),
            firm("Gamma Trade", 4, 0, 0.9),
        ],
        units: vec![(0, 0, 60.0), (0, 1, 40.0), (1, 2, 100.0)],
    }
}

pub(crate) fn config(change: impl Fn(&mut Rules)) -> Config {
    let mut cfg = test_config();
    let e = cfg.economy2.as_mut().expect("economy2.toml");
    // The tests of the cycle compare with the GDP series; the default trend has a test of its own.
    e.rules.trend_source.value = TrendSource::GdpSeries;
    // The tests start from the solver without the firm network and its tables and turn on what they test; the default
    // has a test of its own (`the_default_is_the_measured_configuration`).
    let (c, k) = (&mut e.rules.chains, &mut e.rules.shocks);
    for switch in [
        &mut c.enabled,
        &mut c.share_by_link,
        &mut c.slow_links,
        &mut c.capacity_bound,
        &mut k.critical_by_rating,
        &mut k.stock_by_materials,
    ] {
        switch.value = false;
    }
    change(&mut e.rules);
    e.country.enabled = true;
    let model = Model::new(&e.rules, &e.country, tables()).expect("model");
    e.model = Some(Arc::new(model));
    cfg
}

pub(crate) fn projection(cfg: &Config, seed: u64) -> CountryState {
    let mut st = CountryState::new(cfg, seed);
    let start = cfg.gdp.as_ref().expect("series").projection_start_year();
    st.next_election_season = u32::MAX;
    st.season = (start - st.start_year) as u32 * SEASONS_PER_YEAR;
    st
}

pub(crate) fn play(cfg: &Config, st: &CountryState, seasons: u32) -> Vec<TurnResult> {
    let mut out: Vec<TurnResult> = Vec::new();
    for _ in 0..seasons {
        let now = out.last().map_or(st, |r| &r.state).clone();
        let s = SeasonSummary::calm(8.0e6);
        out.push(resolve_turn(cfg, &now, &s, &Decisions::default()));
    }
    out
}

fn assert_same(a: &[TurnResult], b: &[TurnResult]) {
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        assert_eq!(a.state, b.state);
        assert_eq!(a.economy2, b.economy2);
        assert_eq!(a.economy, b.economy);
    }
}

#[test]
fn split_keeps_the_national_table() {
    let (t, x) = (national(), tables());
    let (n, m) = (5, 3);
    assert!(t.imbalance() < 1e-9);
    for i in 0..n {
        let by_state = |v: &[f64]| (0..m).map(|s| v[s * n + i]).sum::<f64>();
        assert!((by_state(&x.cells.output) - t.output[i]).abs() < 1e-6 * t.output[i]);
        assert!((by_state(&x.cells.value_added) - t.value_added[i]).abs() < 1e-6 * t.output[i]);
        for k in 0..5 {
            assert!((by_state(&x.cells.demand[k]) - t.demand[k][i]).abs() < 1e-6 * t.output[i]);
        }
        for s in 0..m {
            let sum: f64 = (0..m).map(|r| x.cells.trade[(i * m + r) * m + s]).sum();
            assert!((sum - 1.0).abs() < 1e-9);
        }
    }
    assert!(x.cells.trade.iter().all(|t| *t >= 0.0));
}

#[test]
fn propagation_conserves_money() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    // Undisturbed demand gives the output of the table: all value added is embodied in final demand.
    let v = model.propagate(&[0.0; 5]);
    assert!((v.iter().sum::<f64>() - 1.0).abs() < 1e-3);
    for (v, w) in v.iter().zip(&model.weight) {
        assert!((v - w).abs() < 2e-2 * w.max(1e-3), "{v} {w}");
    }
    // Deliveries of an industry equal what its buyers use: output = intermediate use + final demand.
    let t = &model.tables;
    let demand = t.demand_on_cells(split::CONSUMPTION);
    let x = t.required_output(&demand);
    let used: f64 = (0..x.len())
        .map(|c| x[c] * (0..5).map(|i| t.coefficients[i * 5 + c % 5]).sum::<f64>())
        .sum();
    let sum = |v: &[f64]| v.iter().sum::<f64>();
    assert!((sum(&x) - used - sum(&demand)).abs() < 1e-6 * sum(&x));
}

#[test]
fn cycle_shocks_have_no_drift_with_crises() {
    let cfg = config(|_| ());
    let c = &model(&cfg).expect("model").cycle;
    let p = c.crisis_chance;
    assert!(p > 0.0 && c.crisis.len() == 3);
    for k in 0..SHOCKS {
        let mean = c.pool.iter().map(|r| r[k]).sum::<f64>() / c.pool.len() as f64;
        let event: f64 = c.crisis.iter().map(|r| r[k]).sum();
        assert!(((1.0 - p) * mean + p * event).abs() < 1e-12);
    }
    let calm = config(|r| r.cycle.crises.value = false);
    assert!(model(&calm).expect("model").cycle.crisis.is_empty());
}

#[test]
fn a_tiny_loss_does_not_hold_up_the_recovery() {
    let cfg = config(|_| ());
    let m = model(&cfg).expect("model");
    let cells = m.weight.len();
    let run = |after: f64| {
        let disturbance = |cell: usize, share: f64| {
            let mut closed = vec![0.0; cells];
            closed[cell] = share;
            Disturbance::flood(closed)
        };
        let mut state = None;
        m.baseline
            .season(&mut state, &disturbance(6, 0.9), &m.rules.shocks);
        let last = disturbance(cells - 1, after);
        (0..6)
            .map(|_| {
                m.baseline
                    .season(&mut state, &last, &m.rules.shocks)
                    .total_meur
            })
            .last()
            .expect("seasons")
    };
    // Weather outages close a little somewhere in nearly every season.
    let (calm, tiny) = (run(0.0), run(1e-6));
    let normal = m.baseline.season_value_added();
    assert!(
        (calm - tiny).abs() < 1e-4 * normal,
        "{calm} {tiny} {normal}"
    );
}

#[test]
fn flood_loss_is_bounded_and_ends() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let rules = &model.rules.shocks;
    // Nothing closed: exactly nothing happens.
    let mut state = None;
    let none = vec![0.0; 15];
    let l = model
        .baseline
        .season(&mut state, &Disturbance::flood(none.clone()), rules);
    assert_eq!((l.total_meur, state.is_none()), (0.0, true));
    // A closed share so small that only rounding is left gives a loss of its size.
    let mut tiny = none.clone();
    tiny[5 + 1] = 1e-6;
    let l = model
        .baseline
        .season(&mut None, &Disturbance::flood(tiny.clone()), rules);
    assert!(l.total_meur.abs() < 1e-3 * model.baseline.season_value_added());

    let mut closed = none.clone();
    closed[5 + 1] = 0.9;
    let direct = 0.9 * model.tables.cells.value_added[6] / 52.0 * WEEKS as f64;
    let mut total = 0.0;
    let l = model
        .baseline
        .season(&mut state, &Disturbance::flood(closed.clone()), rules);
    assert!((l.direct_meur - direct).abs() < 1e-9);
    total += l.total_meur;
    assert!(Baseline::least_stock(state.as_ref().expect("disturbed")) >= 0.0);
    for _ in 0..40 {
        total += model
            .baseline
            .season(&mut state, &Disturbance::flood(none.clone()), rules)
            .total_meur;
        if let Some(s) = &state {
            assert!(Baseline::least_stock(s) >= 0.0);
        }
    }
    assert!(state.is_none(), "the disturbance ends");
    // No cap: the loss is limited only by the output that exists.
    assert!(total > 0.3 * direct && total < 41.0 * model.baseline.season_value_added());
}

/// One season with a disturbance and three calm ones: the losses.
fn four_seasons(m: &Model, d: &Disturbance) -> Vec<super::shock::Loss> {
    let calm = Disturbance::flood(vec![0.0; m.weight.len()]);
    let mut state = None;
    (0..4)
        .map(|k| {
            m.baseline
                .season(&mut state, if k == 0 { d } else { &calm }, &m.rules.shocks)
        })
        .collect()
}

#[test]
fn causes_add_up_to_the_loss() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let mut d = Disturbance::flood(vec![0.0; 15]);
    d.flood[5 + 1] = 0.6;
    d.shortage[5 + 1] = 0.3;
    d.shortage[10 + 2] = 0.2;
    let mut served = vec![1.0; 3 * WEEKS];
    served[2 * WEEKS + 4] = 0.0;
    d.outage = Some(Outage {
        electricity: served,
        ..Outage::default()
    });
    let losses = four_seasons(model, &d);
    let scale = losses[0].direct_meur;
    for l in &losses {
        let total: f64 = l.parts.iter().flatten().sum();
        assert!((total - l.total_meur).abs() < 1e-9 * scale);
        let week = |c: usize| model.tables.cells.value_added[c] / 52.0 * WEEKS as f64;
        let direct: f64 = l.parts.iter().flat_map(|p| &p[..INPUT]).sum();
        assert!((direct - l.direct_meur).abs() < 1e-9 * scale);
        for (c, p) in l.parts.iter().enumerate() {
            assert!((p.iter().sum::<f64>() - l.cells[c] * week(c)).abs() < 1e-9 * scale);
            let by_supplier: f64 = l.links.iter().filter(|(k, _)| k.0 == c).map(|x| x.1).sum();
            assert!((by_supplier - p[INPUT]).abs() < 1e-9 * scale);
            assert!(p[..ORDERS].iter().all(|x| *x >= 0.0));
        }
        // The report keeps the sums.
        if let Some(r) = super::Losses::new(l, 1.0) {
            assert!((r.causes().iter().sum::<f64>() - l.total_meur).abs() < 1e-9 * scale);
            let links: f64 = r.links.iter().map(|x| x.2).sum::<f64>() + r.rest_links;
            assert!((links - r.causes()[INPUT]).abs() < 1e-9 * scale);
        }
    }
    let first = &losses[0].parts;
    // Two causes in one cell share its closed capacity 1 - 0.4 x 0.7 as 2 : 1.
    let v = model.tables.cells.value_added[6] / 52.0 * WEEKS as f64;
    assert!((first[6][FLOOD] / (0.72 * v * 2.0 / 3.0) - 1.0).abs() < 1e-9);
    assert!((first[6][SHORTAGE] / (0.72 * v / 3.0) - 1.0).abs() < 1e-9);
    assert!(first[10][ELECTRICITY] > 0.0 && first[0][ELECTRICITY] == 0.0);
    // Somebody misses the deliveries of the closed cell.
    assert!(
        losses
            .iter()
            .any(|l| l.links.iter().any(|(k, x)| k.1 == 6 && *x > 0.0))
    );
}

#[test]
fn outages_of_a_day_and_a_week_cost_what_the_industries_depend_on() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let rules = &model.rules.shocks;
    let day = model.baseline.season_value_added() / (7 * WEEKS) as f64;
    let run = |days: f64, water: bool| {
        let served: Vec<f64> = (0..3 * WEEKS)
            .map(|k| {
                if k % WEEKS == 2 {
                    1.0 - days / 7.0
                } else {
                    1.0
                }
            })
            .collect();
        let (electricity, water) = if water {
            (vec![], served)
        } else {
            (served, vec![])
        };
        let mut d = Disturbance::flood(vec![0.0; 15]);
        d.outage = Some(Outage {
            electricity,
            water,
            closed: None,
        });
        four_seasons(model, &d)
    };
    let sum = |l: &[super::shock::Loss]| l.iter().map(|x| x.total_meur).sum::<f64>();
    for (water, table, cause) in [
        (false, &rules.electricity_dependence, ELECTRICITY),
        (true, &rules.water_dependence, WATER),
    ] {
        let want: f64 = model
            .weight
            .iter()
            .enumerate()
            .map(|(c, w)| w * rules::by_prefix(&table.value, &model.tables.products[c % 5]))
            .sum();
        for days in [1.0, 7.0] {
            let l = run(days, water);
            assert!((l[0].direct_meur / (want * days * day) - 1.0).abs() < 1e-9);
            let by_cause: f64 = l[0].parts.iter().map(|p| p[cause]).sum();
            assert!((by_cause - l[0].direct_meur).abs() < 1e-9 * by_cause);
            // Neither more than the output of the days with the weeks of the recovery, nor a gain.
            assert!(sum(&l) > 0.3 * l[0].direct_meur && sum(&l) < 3.0 * days * day);
        }
        assert!(sum(&run(7.0, water)) > 6.0 * sum(&run(1.0, water)));
    }
    // The users of the missing electricity do not lose it a second time as an input.
    let l = run(7.0, false);
    let grid = model.tables.products.iter().position(|p| p == "D");
    assert!(l[0].links.keys().all(|(_, s)| Some(s % 5) != grid));
    // A caller that knows the lost share of the season gives it instead.
    let closed: Vec<f64> = (0..15).map(|c| 0.01 * f64::from(c as u8 % 3)).collect();
    let mut d = Disturbance::flood(vec![0.0; 15]);
    d.outage = Some(Outage {
        electricity: (0..3 * WEEKS)
            .map(|k| if k % WEEKS < 2 { 0.5 } else { 1.0 })
            .collect(),
        water: vec![],
        closed: Some(closed.clone()),
    });
    let direct: f64 = closed.iter().zip(&model.weight).map(|(c, w)| c * w).sum();
    let l = four_seasons(model, &d);
    assert!((l[0].direct_meur / (direct * model.baseline.season_value_added()) - 1.0).abs() < 1e-9);
}

#[test]
fn floods_hit_the_states_of_the_workplaces() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let flood = FloodDamage {
        unit: 1,
        peak_m3s: 0.0,
        return_years: 100.0,
        depth_m: 1.0,
        people: 0.0,
        damage_meur: 5_000.0,
        fund_meur: 0.0,
    };
    let closed = model
        .closed_capacity(&cfg, &SeasonSummary::calm(8.0e6), &[flood], 4.0e5)
        .flood;
    assert!(closed[..10].iter().all(|c| *c == 0.0));
    assert!(closed[10..].iter().all(|c| *c > 0.0 && *c < 1.0));
    // In total the direct loss of the national rule.
    let loss: f64 = closed.iter().zip(&model.weight).map(|(c, w)| c * w).sum();
    let national = cfg.rules.flood.output_loss_per_damage * 5_000.0 / 4.0e5;
    assert!((loss - national).abs() < 1e-9);
}

/// Without any irrigation water a state loses at most the irrigated share of its farming; rain-fed fields go on. The other
/// industries, whose water is their own, are closed as before.
#[test]
fn missing_irrigation_closes_only_irrigated_farming() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let sensitivity = cfg.sector_sensitivity();
    let share = [0.0485, 0.0113, 0.0382];
    let mut s = SeasonSummary::calm(8.0e6);
    s.requested_m3 = [100.0; 5];
    s.delivered_m3 = [0.0; 5];
    let d = model.closed_capacity(&cfg, &s, &[], 4.0e5);
    for (state, share) in share.iter().enumerate() {
        let farming = d.shortage[state * 5];
        assert!(farming > 0.0 && farming <= *share);
        assert!((farming - sensitivity[Sector::Agriculture as usize] * share).abs() < 1e-12);
        let food = d.shortage[state * 5 + 1];
        assert!((food - sensitivity[Sector::Industry as usize]).abs() < 1e-12);
    }
}

/// What a large outage closes (`outage::EconomyOutage::closed_cells`, written into the summary by the adapter) reaches the
/// solver, spreads beyond the state it hit, and leaves a game without outages alone.
#[test]
fn large_outages_close_cells_and_spread() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let mut s = SeasonSummary::calm(8.0e6);
    let calm = model.closed_capacity(&cfg, &s, &[], 4.0e5);
    assert!(calm.outage.is_none() && (0..15).all(|c| calm.closed(c) == 0.0));
    // The electricity and the food industry of the second state.
    s.power_closed = vec![0.0; 15];
    s.power_closed[5 + 1] = 0.05;
    s.power_closed[5 + 2] = 0.1;
    let closed = model.closed_capacity(&cfg, &s, &[], 4.0e5);
    assert_eq!(
        closed.outage.as_ref().and_then(|o| o.closed.as_ref()),
        Some(&s.power_closed)
    );
    let mut state = None;
    let loss = model
        .baseline
        .season(&mut state, &closed, &model.rules.shocks);
    let v = &model.tables.cells.value_added;
    let direct = (0.05 * v[6] + 0.1 * v[7]) / 52.0 * WEEKS as f64;
    assert!((loss.direct_meur - direct).abs() < 1e-9);
    assert!(loss.cells[6] > 0.0 && loss.cells[7] > 0.0);
    assert!(loss.cells[..5].iter().any(|c| c.abs() > 1e-9));

    // The same closure in one week hits harder: stocks and spare capacity cover less of it.
    s.power_served = vec![1.0; 3 * WEEKS];
    s.power_served[WEEKS + 4] = 0.5;
    let week = model.closed_capacity(&cfg, &s, &[], 4.0e5);
    let short = model.baseline.season(&mut None, &week, &model.rules.shocks);
    assert!(short.total_meur - short.direct_meur >= loss.total_meur - loss.direct_meur - 1e-9);
    s.power_served.clear();

    let st = projection(&cfg, 1);
    let hit = resolve_turn(&cfg, &st, &s, &Decisions::default());
    let quiet = play(&cfg, &st, 1).remove(0);
    assert!(hit.state.gdp_meur_year < quiet.state.gdp_meur_year);
}

/// With the fate of a failed named firm known, its group loses all of a firm that closes and nothing of one that is continued.
#[test]
fn a_closed_firm_costs_its_group_all_of_it_and_a_continued_one_nothing() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let rules = &model.rules.firms;
    let lost = 1.0 - rules.takeover_share.get();
    let slump = Conditions {
        demand: -0.3,
        ..Conditions::default()
    };
    let conditions = vec![slump; model.firms.groups.len()];
    let all: &dyn Fn(usize, u16) -> bool = &|_, _| true;
    let none: &dyn Fn(usize, u16) -> bool = &|_, _| false;
    let (mut seen, mut failures) = (0, 0);
    for seed in 0..5 {
        let mut s = model.firms.start(seed, rules);
        for _ in 0..40 {
            // The same quarter from the same state, with the three rules.
            let (mut mean, mut closed, mut kept) = (s.clone(), s.clone(), s.clone());
            let q = model.firms.step(&mut mean, &conditions, true, rules);
            failures += q.failures.len();
            let same = model
                .firms
                .step_with(&mut s.clone(), &conditions, true, rules, None);
            assert_eq!(q, same);
            assert_eq!(
                model
                    .firms
                    .step_with(&mut closed, &conditions, true, rules, Some(all)),
                q
            );
            assert_eq!(
                model
                    .firms
                    .step_with(&mut kept, &conditions, true, rules, Some(none)),
                q
            );
            // Nothing but the capacity of the groups differs.
            for k in 0..model.firms.groups.len() {
                let of = |v: &[f64]| -> f64 {
                    q.failures
                        .iter()
                        .filter(|f| model.firms.named_group[f.named] == Some(k))
                        .map(|f| v[f.named])
                        .sum()
                };
                // The mean is counted on output, a whole firm on its value added (`Firms::named_value`).
                let (named, value) = (of(&model.firms.named_weight), of(&model.firms.named_value));
                let free = |c: f64| c.abs() < 0.5;
                let (a, b, c) = (kept.capacity[k], mean.capacity[k], closed.capacity[k]);
                if named == 0.0 {
                    assert!(a == b && b == c);
                    continue;
                }
                // The capacity of a group stays within a half; inside it the differences are the shares of the firms.
                assert!(a >= b && a > c, "{a} {b} {c}");
                seen += 1;
                if free(a) && free(b) {
                    assert!((a - b - lost * named).abs() < 1e-12);
                    // The group effect of a closed firm is its own value added.
                    let group: f64 = model.firms.groups[k]
                        .cells
                        .iter()
                        .map(|c| model.weight[c.0])
                        .sum();
                    let f = q
                        .failures
                        .iter()
                        .find(|f| model.firms.named_group[f.named] == Some(k))
                        .expect("one");
                    let x = &model.tables.firms[f.named];
                    let cell = x.state * model.tables.products.len() + x.product;
                    if q.failures
                        .iter()
                        .filter(|f| model.firms.named_group[f.named] == Some(k))
                        .count()
                        == 1
                        && free(c)
                    {
                        assert!(((a - c) * group - f.share * model.weight[cell]).abs() < 1e-12);
                    }
                }
                if free(b) && free(c) {
                    assert!((b - c - (value - lost * named)).abs() < 1e-12);
                }
            }
            closed.capacity.clone_from(&mean.capacity);
            assert_eq!(closed, mean);
            s = mean;
        }
    }
    assert!(seen > 0, "a named firm failed: {failures}");
}

#[test]
fn insolvencies_rise_in_a_slump_and_named_firms_wait_for_the_projection() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let rules = &model.rules.firms;
    let run = |demand: f64, named: bool| {
        let (mut failed, mut real) = (0.0, 0);
        for seed in 0..5 {
            let mut s = model.firms.start(seed, rules);
            for _ in 0..40 {
                let c = Conditions {
                    demand,
                    ..Conditions::default()
                };
                let q = model
                    .firms
                    .step(&mut s, &vec![c; model.firms.groups.len()], named, rules);
                failed += q.rate.iter().sum::<f64>();
                real += q.failures.len();
                assert!(s.capacity.iter().all(|c| c.abs() <= 0.5));
            }
        }
        (failed, real)
    };
    let (calm, slump) = (run(0.0, false), run(-0.1, true));
    assert!(slump.0 > 1.3 * calm.0, "{calm:?} {slump:?}");
    assert_eq!(calm.1, 0);
    assert!(run(-0.3, true).1 > 0);
    let start = |sound: bool| {
        let cfg = config(|r| r.firms.named_sound_start.value = sound);
        let m = super::model(&cfg).expect("model").clone();
        (0..20)
            .map(|seed| m.firms.start(seed, &m.rules.firms).equity[0])
            .fold(f64::INFINITY, f64::min)
    };
    assert!(start(true) >= 30.0 && start(false) < 30.0);
    // Shares of named firms are capped, and a successor has a generated name.
    assert!(model.firms.named_share.iter().all(|s| *s <= 0.6));
    assert_eq!(model.firm_name(0, 0), ("Alpha Foods".into(), false));
    assert!(model.firm_name(0, 1).1);
    let generated = config(|r| r.firms.names.value = rules::FirmNames::Generated);
    assert!(super::model(&generated).expect("model").firm_name(0, 0).1);
}

/// The region enables the model for new runs. Without the tables of a package a turn neither saves nor reports anything of it.
#[test]
fn on_by_default_and_off_without_tables() {
    let cfg = test_config();
    let e = cfg.economy2.as_ref().expect("economy2.toml");
    assert!(e.country.enabled && e.model.is_none());
    let r = play(&cfg, &projection(&cfg, 3), 1).remove(0);
    assert!(r.economy2.is_none() && r.state.economy2.is_none());
}

/// The default turns on the couplings that the campaigns of 2026-12-24 measured, and none of the switches that wait for evidence.
#[test]
fn the_default_is_the_measured_configuration() {
    let cfg = test_config();
    let r = &cfg.economy2.as_ref().expect("economy2.toml").rules;
    let c = &r.couplings;
    let on = [
        &c.gdp,
        &c.shocks,
        &c.firms,
        &c.industrial_water,
        &c.electricity,
        &c.water_fund,
        &c.water_costs,
        &c.work_costs,
        &c.prices,
        &c.migration,
        &c.employment,
        &c.transport,
    ];
    assert!(on.iter().all(|s| s.get()));
    // The firm network with its four rules, and the two tables of the solver (validation entry 2026-12-25-09).
    let network = [
        &r.chains.enabled,
        &r.chains.slow_links,
        &r.chains.share_by_link,
        &r.chains.capacity_bound,
        &r.shocks.stock_by_materials,
        &r.shocks.critical_by_rating,
    ];
    let country = &cfg.economy2.as_ref().expect("economy2.toml").country;
    assert!(country.firm_network, "the preset of the firm network is on");
    assert!(network.iter().all(|s| s.get()));
    // The link of the works' own water to output failed its test (docs/research/industrial-water.md).
    let off = [
        &r.foreign.events,
        &r.shocks.stock_by_product,
        &c.works_water,
    ];
    assert!(off.iter().all(|s| !s.get()));
    assert!(!cfg.market.as_ref().expect("market.toml").country.enabled);
    assert!(cfg.news.is_none());
    assert!(cfg.energy.as_ref().is_none_or(|e| e.hourly.is_none()));
}

/// A package without the tables, and one with tables that do not fit, leave the model off with a reason and without a panic.
#[test]
fn a_package_without_usable_tables_leaves_the_model_off() {
    let mut e = test_config().economy2.expect("economy2.toml");
    let dir = std::env::temp_dir().join(format!("upstream-economy-off-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(e.attach(&dir), Ok(Some(Missing::NoTables)));
    assert!(e.model.is_none());
    std::fs::create_dir_all(dir.join("economy")).expect("folder");
    let error = e.attach(&dir).expect_err("an empty folder");
    assert!(error.contains("states.csv"), "{error}");
    std::fs::write(dir.join("economy/states.csv"), "code,name\n1,West\n").expect("table");
    let error = e.attach(&dir).expect_err("an older package");
    assert!(error.contains("cells.csv"), "{error}");
    assert!(e.model.is_none());
    e.country.enabled = false;
    assert_eq!(e.attach(&dir), Ok(None));
    std::fs::remove_dir_all(&dir).expect("clean");
}

/// In the years of the record the model changes no result of the game.
#[test]
fn shadow_changes_nothing_on_the_record() {
    let (on, off) = (config(|_| ()), test_config());
    let st = CountryState::new(&on, 5);
    for (a, b) in play(&on, &st, 12).iter().zip(&play(&off, &st, 12)) {
        let report = a.economy2.as_ref().expect("report");
        assert!(!report.active && report.gdp_factor > 0.0);
        let mut state = a.state.clone();
        state.economy2 = None;
        assert_eq!(state, b.state);
        assert_eq!((a.economy, a.budget), (b.economy, b.budget));
        assert_eq!(a.sim_inputs, b.sim_inputs);
    }
}

#[test]
fn a_seed_gives_one_path_and_a_saved_state_continues_it() {
    let cfg = config(|_| ());
    let long = play(&cfg, &projection(&cfg, 7), 24);
    assert_same(&long, &play(&cfg, &projection(&cfg, 7), 24));
    let other = play(&cfg, &projection(&cfg, 8), 24);
    assert_ne!(
        long[23].economy.gdp_meur_year,
        other[23].economy.gdp_meur_year
    );
    // The state after 10 seasons holds everything: stocks, firms and the stream of random numbers.
    let rest = play(&cfg, &long[9].state, 14);
    assert_same(&rest, &long[10..]);
}

#[test]
fn gdp_is_the_series_times_the_factors() {
    let (on, off) = (config(|_| ()), test_config());
    let (a, b) = (
        play(&on, &projection(&on, 11), 40),
        play(&off, &projection(&off, 11), 40),
    );
    let mut moved: f64 = 0.0;
    for (a, b) in a.iter().zip(&b) {
        let r = a.economy2.as_ref().expect("report");
        assert!(r.active);
        let ratio = a.economy.gdp_meur_year / b.economy.gdp_meur_year;
        // The population and the capital of the two games part slowly, so only the size is compared.
        assert!((ratio / r.gdp_factor - 1.0).abs() < 0.02, "{ratio}");
        moved = moved.max((ratio - 1.0).abs());
        let total: f64 = r.state_value_added.iter().sum();
        assert!((total / a.economy.gdp_meur_year - 1.0).abs() < 1e-9);
        assert!(r.water_factor > 0.0 && r.electricity_factor > 0.0);
    }
    assert!(moved > 0.002);
    // The official forecast already contains the state of the cycle, so the first season has no jump.
    let first = a[0].economy2.as_ref().expect("report");
    assert!(first.gap.abs() < 1e-9);
}

#[test]
fn couplings_switch_one_by_one() {
    let last = |change: fn(&mut Rules)| {
        let cfg = config(change);
        play(&cfg, &projection(&cfg, 13), 16).remove(15)
    };
    let all = last(|_| ());
    let plain = {
        let cfg = test_config();
        play(&cfg, &projection(&cfg, 13), 16).remove(15)
    };
    let no_gdp = last(|r| r.couplings.gdp.value = false);
    assert_eq!(no_gdp.economy.gdp_meur_year, plain.economy.gdp_meur_year);
    let industry = Sector::Industry as usize;
    let no_water = last(|r| r.couplings.industrial_water.value = false);
    assert_eq!(
        no_water.sim_inputs.demand_multiplier[industry],
        plain.sim_inputs.demand_multiplier[industry]
    );
    assert_ne!(
        all.sim_inputs.demand_multiplier[industry],
        plain.sim_inputs.demand_multiplier[industry]
    );
    let no_fund = last(|r| r.couplings.water_fund.value = false);
    let fund = |r: &TurnResult| r.economy2.as_ref().and_then(|e| e.fund_gdp);
    assert!((fund(&no_fund).expect("fund") / plain.economy.gdp_meur_year - 1.0).abs() < 1e-3);
    assert_eq!(fund(&all), Some(all.economy.gdp_meur_year));
    let migration = |r: &TurnResult| {
        r.economy2
            .as_ref()
            .and_then(|e| e.migration_growth_dev)
            .expect("active")
    };
    let by_gdp = last(|r| r.couplings.employment.value = false);
    let none = last(|r| r.couplings.migration.value = false);
    assert_ne!(migration(&all), migration(&by_gdp));
    assert_ne!(migration(&none), migration(&by_gdp));
}

#[test]
fn the_hourly_balance_takes_the_electricity_demand() {
    use crate::power_balance::season::{test_hourly_config, test_hours};
    let run = |mut cfg: Config, hourly: bool, start: Option<i32>| {
        if hourly {
            cfg.energy.as_mut().expect("energy").hourly = Some(test_hourly_config());
        }
        let mut st = projection(&cfg, 13);
        if let Some(year) = start {
            st.season = (year - st.start_year) as u32 * SEASONS_PER_YEAR;
        }
        let mut s = SeasonSummary::calm(8.0e6);
        s.energy.hydro_gwh = 9_000.0;
        s.energy.hydro_ref_gwh = 9_000.0;
        s.energy.hours = Some(test_hours());
        let mut out: Vec<TurnResult> = Vec::new();
        for _ in 0..12 {
            let now = out.last().map_or(&st, |r| &r.state).clone();
            out.push(resolve_turn(&cfg, &now, &s, &Decisions::default()));
        }
        out
    };
    let demand = |r: &TurnResult| r.state.energy.last().expect("mix").demand_gwh;
    let mixes = |v: &[TurnResult]| v.iter().map(demand).collect::<Vec<_>>();
    let off = |r: &mut Rules| r.couplings.electricity.value = false;
    let (plain, joined, apart) = (
        run(test_config(), true, None),
        run(config(|_| ()), true, None),
        run(config(off), true, None),
    );
    assert!(
        plain
            .iter()
            .all(|r| r.state.energy.last().expect("mix").hourly.is_some())
    );
    // The balance of a season uses the factor of the season before; the report starts from the consumption without it.
    let mut factor = 1.0;
    for (j, p) in joined.iter().zip(&plain) {
        assert!((demand(j) / (demand(p) * factor) - 1.0).abs() < 1e-12);
        let r = j.economy2.as_ref().expect("report");
        assert!((r.electricity_gwh / (demand(p) * r.electricity_factor) - 1.0).abs() < 1e-12);
        factor = r.electricity_factor;
    }
    assert!((factor - 1.0).abs() > 1e-4);
    let thermal = |v: &[TurnResult]| -> f64 {
        let mix = |r: &TurnResult| r.state.energy.last().expect("mix").clone();
        v.iter()
            .map(|r| mix(r).thermal_gwh + mix(r).net_imports_gwh)
            .sum()
    };
    assert_ne!(thermal(&joined), thermal(&plain));
    // Coupling off, hourly balance off, or a year of the record: the consumption stays.
    assert_eq!(mixes(&apart), mixes(&plain));
    assert_eq!(
        mixes(&run(config(|_| ()), false, None)),
        mixes(&run(test_config(), false, None))
    );
    assert_eq!(
        mixes(&run(config(|_| ()), true, Some(2018))),
        mixes(&run(test_config(), true, Some(2018)))
    );
}

#[test]
fn a_save_goes_on_without_the_model() {
    let (on, off) = (config(|_| ()), test_config());
    let last = play(&on, &projection(&on, 23), 20).remove(19);
    let plain = play(&off, &projection(&off, 23), 22);
    let next = play(&off, &last.state, 2);
    for (a, b) in next.iter().zip(&plain[20..]) {
        assert!(a.state.economy2.is_none() && a.economy2.is_none());
        assert!((a.economy.gdp_meur_year / b.economy.gdp_meur_year - 1.0).abs() < 0.01);
    }
}

#[test]
fn trend_of_the_ageing_report_is_a_switch() {
    let level = |source: TrendSource| {
        let cfg = config(|r| r.trend_source.value = source);
        let r = play(&cfg, &projection(&cfg, 17), 40).remove(39);
        r.economy2.expect("report").potential_factor
    };
    assert_eq!(level(TrendSource::GdpSeries), 1.0);
    let default = test_config().economy2.expect("economy2.toml").rules;
    assert_eq!(default.trend_source.value, TrendSource::AgeingReport);
    // About 0.8 % a year against the 1.24 % of the series, over ten years, less the part of the population.
    let x = level(TrendSource::AgeingReport);
    assert!((0.92..0.99).contains(&x), "{x}");
}

#[test]
fn the_fan_draws_nothing_from_the_campaign() {
    let cfg = config(|r| r.cycle.fan_paths.value = 40);
    let model = model(&cfg).expect("model").clone();
    let r = play(&cfg, &projection(&cfg, 19), 5).remove(4);
    let s = r.state.economy2.as_deref().expect("state");
    let next = r.state.year() * 4 + r.state.season_of_year() as i32;
    let fan = model.fan(s, next, next, 20);
    assert_eq!(fan, model.fan(s, next, next, 20));
    assert_eq!((fan.len(), fan[0].year), (20, r.state.year() + 1));
    for y in &fan {
        assert!(y.p05 <= y.p25 && y.p25 <= y.p50 && y.p50 <= y.p75 && y.p75 <= y.p95);
    }
    assert!(fan[19].p95 - fan[19].p05 > fan[0].p95 - fan[0].p05);
}

#[test]
fn tables_without_a_source_are_refused() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let read = |p: &str| std::fs::read_to_string(dir.join(p)).expect("table");
    let (common, region) = (read("common/economy2.toml"), read("austria/economy2.toml"));
    let (rules, _) = rules::parse(&common, &region)
        .expect("valid")
        .expect("present");
    assert_eq!(rules.firms.profit_tax.value, 0.23);
    let bad = common.replacen(
        "gap_correction = { value = 0.04",
        "gap_correction = { value = 1.4",
        1,
    );
    assert!(rules::parse(&bad, &region).is_err());
    let start = common.find("value = \"ageing_report\"").expect("trend");
    let bad = format!(
        "{}{}",
        &common[..start],
        common[start..].replacen("source = \"", "source = \"\" # ", 1)
    );
    assert!(rules::parse(&bad, &region).is_err());
    assert_eq!(rules::parse("", "").expect("absent"), None);
    // One switch of the region turns the four rules of the firm network on; without it they are off.
    let c = &rules.chains;
    assert!(
        c.enabled.get() && c.share_by_link.get() && c.slow_links.get() && c.capacity_bound.get()
    );
    assert!(!rules.shocks.stock_by_product.get());
    let off = region.replacen("firm_network = true", "firm_network = false", 1);
    assert_ne!(off, region);
    let (without, country) = rules::parse(&common, &off)
        .expect("valid")
        .expect("present");
    let c = &without.chains;
    assert!(!country.firm_network);
    assert!(
        !c.enabled.get()
            && !c.share_by_link.get()
            && !c.slow_links.get()
            && !c.capacity_bound.get()
    );
    // The rules of the solver are no part of the switch.
    assert!(without.shocks.stock_by_materials.get() && without.shocks.critical_by_rating.get());
}

#[test]
fn quarters_and_rows_are_read() {
    assert_eq!(
        cycle::quarter_index("2026Q3").map(cycle::quarter_name),
        Some("2026Q3".into())
    );
    assert_eq!(cycle::quarter_index("2026Q5"), None);
    let t = Csv::parse("t", "a,b\n1,\"x, y\"\n").expect("table");
    assert_eq!(t.text(0, 1), "x, y");
    assert_eq!(cycle::NAMES.len(), VARIABLES);
}

fn costs() -> Costs {
    Costs {
        labour: vec![0.2, 0.2, 0.1, 0.35, 0.4],
        import_energy: vec![0.02, 0.05, 0.3, 0.03, 0.01],
        import_goods: vec![0.1, 0.2, 0.05, 0.15, 0.05],
        import_services: vec![0.0, 0.02, 0.01, 0.01, 0.05],
        consumer: [150.0, 80.0, 290.0, 480.0],
        shocks: (0..56)
            .map(|k| {
                let q = cycle::quarter_index("2006Q1").expect("quarter") + k;
                (q, [8.0 * f64::from(k).sin(), f64::from(k).cos()])
            })
            .collect(),
    }
}

#[test]
fn cost_changes_reach_prices_and_wages() {
    let cfg = config(|_| ());
    let mut r = model(&cfg).expect("model").rules.prices.clone();
    let t = national();
    let make = |r: &rules::PriceRules| Prices::new(&t.products, &t.coefficients(), costs(), r);
    let quiet = Drivers::default();
    // Without drivers nothing moves.
    let mut s = PriceState::default();
    make(&r).step(&mut s, &quiet, &r);
    assert!(s.consumer == 0.0 && s.wage == 0.0 && s.producer.iter().all(|x| *x == 0.0));
    // Full pass-through in the quarter, no indexation: the price of food solves the price side of the input-output table.
    r.pass_through.value = [("C".to_string(), vec![1.0]), ("F".to_string(), vec![1.0])].into();
    r.wage_indexation.value = 0.0;
    r.services_on_consumer_prices.value = 0.0;
    r.goods_on_energy.value = vec![0.0];
    let hit = Drivers {
        electricity: 10.0,
        shocks: [20.0, 0.0],
    };
    let mut s = PriceState::default();
    make(&r).step(&mut s, &hit, &r);
    let (a, c, p) = (t.coefficients(), costs(), &s.producer);
    let n = t.products.len();
    for j in [1, 3] {
        let cost: f64 =
            (0..n).map(|i| a[i * n + j] * p[i]).sum::<f64>() + 20.0 * c.import_energy[j];
        assert!((p[j] - cost).abs() < 1e-6, "{} {cost}", p[j]);
        assert!(s.squeeze[j].abs() < 1e-6);
    }
    assert_eq!(p[2], 10.0);
    // Without pass-through the firms keep the cost; services do not pass it on either.
    r.pass_through
        .value
        .values_mut()
        .for_each(|w| *w = vec![0.0]);
    let mut s = PriceState::default();
    make(&r).step(&mut s, &hit, &r);
    assert!(s.producer[1] == 0.0 && s.squeeze[1] > 1.0 && s.squeeze[4] > 0.0);
    // Wages follow consumer prices with a delay; the shock of energy fades and inflation stays bounded.
    let r = &model(&cfg).expect("model").rules.prices;
    let prices = make(r);
    let mut s = PriceState::default();
    prices.step(&mut s, &hit, r);
    let (first, wage) = (s.consumer, s.wage);
    assert!(first > 0.0 && wage == 0.0);
    let mut top: f64 = 0.0;
    for _ in 0..200 {
        prices.step(
            &mut s,
            &Drivers {
                shocks: [0.0; 2],
                ..hit
            },
            r,
        );
        top = top.max(s.wage);
    }
    assert!(top > 0.1 && s.import_energy.abs() < 0.01);
    assert!(s.consumer.abs() < 20.0 && s.inflation(0).abs() < 1e-3);
}

#[test]
fn the_price_table_survives_its_file() {
    let products = PRODUCTS.map(String::from).to_vec();
    let c = costs();
    let back = prices::read(&prices::write(&c, &products), &products).expect("table");
    assert_eq!(back.labour, c.labour);
    assert_eq!(back.consumer, c.consumer);
    assert_eq!(back.shocks.len(), c.shocks.len());
    assert!((back.shocks[7].1[0] - c.shocks[7].1[0]).abs() < 1e-4);
    assert!(prices::read("kind,name\ncost,XX,1,2,3,4\n", &products).is_err());
}

#[test]
fn the_fit_finds_the_coefficients_of_a_panel() {
    let mut seed = 5_u64;
    let mut draw = || rng::next_f64(&mut seed) - 0.5;
    let rows: Vec<price_fit::Row> = (0..3)
        .flat_map(|s| (0..200).map(move |q| (s, q)))
        .map(|(s, q)| {
            let x = vec![draw(), draw()];
            let season = f64::from(q % 4) + s as f64;
            let y = 0.7 * x[0] - 0.2 * x[1] + season + 0.1 * draw();
            (s, q, x, y)
        })
        .collect();
    let f = price_fit::Fit::new(&rows).expect("fit");
    assert!((f.b[0] - 0.7).abs() < 0.02 && (f.b[1] + 0.2).abs() < 0.02);
    assert!(f.error.iter().all(|e| (0.001..0.02).contains(e)));
    let (model, mean, n) = f.outside(&rows);
    assert!(n == 600 && model < 0.05 && mean > 0.15);
}

#[test]
fn prices_act_on_the_firms_only_with_the_switch() {
    let run = |on: bool, with_table: bool| {
        let mut cfg = config(|r| r.couplings.prices.value = on);
        let e = cfg.economy2.as_mut().expect("economy2");
        let mut t = tables();
        t.prices = with_table.then(costs);
        e.model = Some(Arc::new(
            Model::new(&e.rules, &e.country, t).expect("model"),
        ));
        play(&cfg, &projection(&cfg, 3), 60)
    };
    let (on, off, none) = (run(true, true), run(false, true), run(true, false));
    let last = |r: &[TurnResult]| r.last().expect("turns").economy2.clone().expect("report");
    assert!(last(&on).prices.is_some() && last(&none).prices.is_none());
    // Computed and reported with the switch off, but nothing else changes.
    let mut quiet = last(&off);
    assert!(quiet.prices.take().is_some_and(|p| p.consumer != 0.0));
    assert_eq!(quiet, last(&none));
    let sheets = |r: &[TurnResult]| {
        let s = r.last().and_then(|t| t.state.economy2.clone());
        s.expect("state").firms.equity
    };
    assert_eq!(sheets(&off), sheets(&none));
    assert_ne!(sheets(&on), sheets(&off));
}

#[test]
fn partners_follow_the_drawn_year_and_change_nothing_else() {
    let mut cfg = config(|_| ());
    let start = projection(&cfg, 3);
    let without = play(&cfg, &start, 8);
    let e = cfg.economy2.as_mut().expect("economy2");
    let mut t = tables();
    let years = t.residuals.iter().map(|r| (r.0.div_euclid(4), vec![2.0]));
    t.partners = super::partners::Groups {
        names: vec!["asia".into()],
        years: years.collect(),
    };
    let model = Arc::new(Model::new(&e.rules, &e.country, t).expect("model"));
    e.model = Some(model.clone());
    let with = play(&cfg, &start, 8);
    let r = with[7].economy2.as_ref().expect("report");
    // Two points a year against the euro area, before the slow return.
    let ahead = 100.0 * (model.partner_factor(r, Some("asia")) / r.area_factor).ln();
    assert!((3.0..=4.0).contains(&ahead), "{ahead}");
    assert_eq!(model.partner_factor(r, Some("mars")), r.area_factor);
    assert_eq!(
        with[7].state.economy2.as_ref().expect("s").cycle,
        without[7].state.economy2.as_ref().expect("s").cycle
    );
}

#[test]
fn states_take_the_rests_of_one_year_of_the_record_together() {
    let mut cfg = config(|_| ());
    let e = cfg.economy2.as_mut().expect("economy2");
    let mut t = tables();
    // One year for all: the first state gains two points a year.
    t.state_shocks = vec![(2010, vec![2.0, -1.0, 0.0])];
    e.model = Some(Arc::new(
        Model::new(&e.rules, &e.country, t).expect("model"),
    ));
    let turns = play(&cfg, &projection(&cfg, 3), 8);
    let s = turns[7].state.economy2.clone().expect("state").states;
    let model = model(&cfg).expect("model");
    let mean: f64 = s
        .iter()
        .enumerate()
        .map(|(k, x)| x * model.state_weight(k))
        .sum();
    assert!(mean.abs() < 1e-9);
    // Two years: 4 points before the slow return.
    assert!((s[0] - s[2] - 0.04).abs() < 0.003, "{s:?}");
    assert!(s[2] > s[1]);
}

#[test]
fn works_have_one_builder_for_the_whole_campaign() {
    let cfg = config(|_| ());
    let m = model(&cfg).expect("model");
    let s = m.start(5);
    let names: Vec<_> = (0..400).map(|uid| m.builder(&s, uid)).collect();
    assert_eq!(names[7], m.builder(&s, 7));
    let alpha = names
        .iter()
        .filter(|n| n.as_ref().is_some_and(|n| n.0 == "Alpha Bau AG" && !n.1))
        .count();
    assert!((250..350).contains(&alpha), "{alpha}");
    let other = m.start(6);
    assert!((0..400).any(|uid| m.builder(&other, uid) != names[uid as usize]));
    // Generated names on request, and none without the table.
    let mut rules = m.rules.clone();
    rules.firms.names.value = FirmNames::Generated;
    let e = cfg.economy2.as_ref().expect("economy2");
    let g = Model::new(&rules, &e.country, m.tables.clone()).expect("model");
    assert!(
        g.builder(&s, 7)
            .is_some_and(|n| n.1 && n.0 != "Alpha Bau AG")
    );
    let mut t = m.tables.clone();
    t.builders.clear();
    let none = Model::new(&e.rules, &e.country, t).expect("model");
    assert_eq!(none.builder(&s, 7), None);
}

fn play_connected(
    change: impl Fn(&mut Rules),
    seasons: u32,
    people: impl Fn(u32) -> f64,
) -> Vec<TurnResult> {
    let cfg = config(change);
    let mut st = projection(&cfg, 21);
    let mut out = Vec::new();
    for k in 0..seasons {
        let mut s = SeasonSummary::calm(8.0e6);
        s.costs.supply_connected = people(k);
        s.costs.sewer_connected = people(k);
        let r = resolve_turn(&cfg, &st, &s, &Decisions::default());
        st = r.state.clone();
        out.push(r);
    }
    out
}

#[test]
fn water_costs_follow_wages_and_buildings() {
    let run = |on: bool| play_connected(|r| r.couplings.water_costs.value = on, 160, |_| 8.0e6);
    let (on, off) = (run(true), run(false));
    // Without the coupling the unit costs keep the prices of 2020.
    assert!(
        off.iter()
            .all(|r| r.economy2.as_ref().is_some_and(|e| e.water_costs.is_none()))
    );
    let first = on[0]
        .economy2
        .as_ref()
        .and_then(|e| e.water_costs)
        .expect("levels");
    assert!(
        (first.labour - 1.0).abs() < 0.01 && (first.operation - 1.0).abs() < 0.01,
        "{first:?}"
    );
    let (a, b) = (&on[159], &off[159]);
    let c = a
        .economy2
        .as_ref()
        .and_then(|e| e.water_costs)
        .expect("levels");
    let r = config(|_| ()).economy2.expect("rules").rules.water_costs;
    // Without shocks of prices: 40 years of 0.6 to 0.8 % a year per head.
    assert!(
        c.labour > c.operation && c.operation > 1.0 && c.operation < 1.4,
        "{c:?}"
    );
    let due = super::costs::renewal_share(&config(|_| ()), 2067);
    assert!(due.iter().all(|x| (0.013..0.02).contains(x)), "{due:?}");
    assert!(r.efficiency.get() > 0.0);
    let ratio = |f: fn(&TurnResult) -> f64| f(a) / f(b);
    assert!((ratio(|r| r.budget.administration) / c.offices - 1.0).abs() < 0.01);
    assert!(
        ratio(|r| r.budget.network_opex) > 1.0
            && ratio(|r| r.budget.network_opex) <= c.operation + 1e-9
    );
    assert!(ratio(|r| r.grants.eligible_meur) > c.construction * 0.99);
    assert!(a.budget.mandatory() > b.budget.mandatory());
}

#[test]
fn renewal_follows_the_age_of_the_network() {
    use super::{costs::renewal_need, rules::NetworkRow};
    // All pipes of one year fall due around their life, once and again after another life.
    let table = [NetworkRow(1900, 1.0, 0.0), NetworkRow(1901, 1.0, 0.0)];
    let need = renewal_need(&table, 0, 60.0, 0.1, 2100);
    let at = |y: i32| need.iter().find(|r| r.0 == y).expect("year").1;
    assert!(at(1930) < 1e-3 && at(1960) > 0.05 && at(1990) < 0.01 && at(2020) > 0.02);
    let once: f64 = need.iter().filter(|r| r.0 < 1990).map(|r| r.1).sum();
    assert!((once - 1.0).abs() < 0.03, "{once}");
    // A network that has stood long enough needs 1 / life a year; without a table nothing is due.
    let old = renewal_need(&table, 0, 60.0, 0.4, 2600);
    assert!((old.last().expect("year").1 * 60.0 - 1.0).abs() < 0.05);
    assert!(renewal_need(&[], 0, 60.0, 0.3, 2100).is_empty());
    assert!(
        renewal_need(&table, 1, 60.0, 0.3, 2100)
            .iter()
            .all(|r| r.1 == 0.0)
    );
}

/// The works of the player follow the drivers of the water costs: a treatment plant, half machines, rises less than a dyke; the
/// electricity of the energy model counts with its share; what is built does not depend on its price.
#[test]
fn works_of_the_player_follow_the_prices() {
    use super::work_costs::{WorkPrice, WorkPrices, work_price};
    use crate::projects::{self, BuildOrder};
    let cfg = config(|_| ());
    let start = projection(&cfg, 21);
    // The first season of the forecast still pays the prices of 2020.
    assert_eq!(work_price(&cfg, &start, "well"), WorkPrice::BASE);
    let last = play(&cfg, &start, 160).pop().expect("season").state;
    let p = WorkPrices::new(&cfg, &last).expect("prices");
    let (dyke, plant) = (p.of("flood_protection"), p.of("treatment_plant"));
    assert_eq!(dyke.building, p.now.construction);
    assert!(p.now.materials < 1.0 && dyke.building > 1.05 && plant.building < dyke.building);
    let middle = (p.now.construction + p.now.materials) / 2.0;
    assert!((plant.building - middle).abs() < 1e-12);
    assert_eq!(plant.maintenance, p.now.operation);
    let mut dear = p;
    dear.electricity = p.electricity + 1.0;
    assert!((dear.of("treatment_plant").operation - plant.operation - 0.15).abs() < 1e-12);
    assert_eq!(dear.of("flood_protection"), dyke);

    // One level a year, the first at the start of the forecast.
    let costs = &last.economy2.as_ref().expect("state").costs;
    assert_eq!(costs.history.len(), 40);
    assert!(costs.history.windows(2).all(|w| w[0].year + 1 == w[1].year));

    // The same order at both prices.
    let off = config(|r| r.couplings.work_costs.value = false);
    let season = |cfg: &Config| {
        let mut st = last.clone();
        st.projects.clear();
        for project in ["flood_protection", "treatment_plant"] {
            let order = BuildOrder {
                project: project.into(),
                units: 1.0,
                length_km: 0.0,
                site: String::new(),
            };
            projects::start(cfg, &mut st, &order).expect("order");
        }
        projects::step(cfg, &mut st, false)
    };
    let (on, off) = (season(&cfg), season(&off));
    assert_eq!(on.built_meur, off.built_meur);
    assert_eq!(off.construction_meur, off.built_meur);
    assert!(on.construction_meur > off.construction_meur);
    // Every entry of the table names a work.
    let rules = &cfg.economy2.as_ref().expect("rules").rules.work_costs;
    let named = rules
        .equipment_share
        .keys()
        .chain(rules.electricity_share.keys());
    assert!(named.into_iter().all(|id| cfg.project(id).is_some()));
}

/// Foreign links of the small country: every industry uses imported food products, half of them from each of two groups.
pub(crate) fn with_imports(model: &Model) -> (Tables, Baseline) {
    let mut t = model.tables.clone();
    let n = t.products.len();
    let mut imports = vec![0.0; n * n];
    imports[n..2 * n].iter_mut().for_each(|x| *x = 0.05);
    t.foreign = Some(foreign::Foreign {
        groups: vec!["near".into(), "far".into()],
        imports,
        import_share: [0.5, 0.5].repeat(n),
        export_share: [1.0, 0.0].repeat(n),
    });
    let base = Baseline::new(&t, &model.rules.shocks);
    (t, base)
}

#[test]
fn imports_matter_only_while_some_are_closed() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let (t, base) = with_imports(model);
    let rules = &model.rules.shocks;
    // Nothing closed abroad: the same losses to the last bit as without the foreign tables.
    let mut d = Disturbance::flood(vec![0.0; 15]);
    d.flood[5 + 1] = 0.6;
    let (mut a, mut b) = (None, None);
    for k in 0..4 {
        let calm = Disturbance::flood(vec![0.0; 15]);
        let d = if k == 0 { &d } else { &calm };
        assert_eq!(
            base.season(&mut a, d, rules),
            model.baseline.season(&mut b, d, rules)
        );
    }
    // Imports closed: output falls after the stocks, the loss is that of missing imports, and its parts add up.
    let f = t.foreign.as_ref().expect("foreign");
    let closure = f.close(&t.products, &["C10"], "far", 1.0);
    let closed = Disturbance {
        foreign: Some(closure.clone()),
        ..Disturbance::flood(vec![0.0; 15])
    };
    let mut state = None;
    let mut lost = 0.0;
    for _ in 0..3 {
        let l = base.season(&mut state, &closed, rules);
        let total: f64 = l.parts.iter().flatten().sum();
        assert!((total - l.total_meur).abs() < 1e-9 * l.total_meur.abs().max(1.0));
        assert_eq!(l.direct_meur, 0.0);
        for (c, p) in l.parts.iter().enumerate() {
            let named: f64 = l
                .imports
                .iter()
                .filter(|(k, _)| k.0 == c)
                .map(|x| x.1)
                .sum();
            assert!((named - p[FOREIGN]).abs() < 1e-9 * l.total_meur.abs().max(1.0));
            assert!(l.imports.keys().all(|k| k.1 == 1));
        }
        // The report of the season names the product, largest loss first.
        if let Some(report) = super::Losses::new(&l, 2.0) {
            let named: f64 = report.imports.iter().map(|x| x.2).sum();
            assert!(named <= 2.0 * l.imports.values().sum::<f64>() + 1e-9);
            assert!(report.imports.iter().all(|x| x.1 == 1 && x.2 > 0.0));
            assert!(report.imports.windows(2).all(|w| w[0].2 >= w[1].2));
            assert_eq!(report.imports.is_empty(), l.imports.is_empty());
        }
        lost += l.parts.iter().map(|p| p[FOREIGN]).sum::<f64>();
    }
    assert!(lost > 0.0, "closed imports cost output");
    // Open again: the stocks fill up and the state is dropped.
    let calm = Disturbance::flood(vec![0.0; 15]);
    let mut seasons = 0;
    while state.is_some() && seasons < 40 {
        base.season(&mut state, &calm, rules);
        seasons += 1;
    }
    assert!(state.is_none(), "the closure ends");
    // Less demand of a group of partners: orders are missing, nothing else.
    let fewer = Disturbance {
        foreign: Some(foreign::Closure {
            demand: vec![0.2, 0.0],
            ..foreign::Closure::default()
        }),
        ..Disturbance::flood(vec![0.0; 15])
    };
    let l = base.season(&mut None, &fewer, rules);
    assert!(l.total_meur > 0.0);
    assert!(
        l.parts
            .iter()
            .all(|p| p[..ORDERS].iter().chain(&p[FOREIGN..]).all(|x| *x == 0.0))
    );
}

#[test]
fn seeded_closures_come_at_their_rate_and_only_with_the_switch() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let (t, base) = with_imports(model);
    let f = t.foreign.as_ref().expect("foreign");
    let (goods, output) = base.goods_and_output();
    let r = &model.rules.foreign;
    assert!(!r.events.get(), "off until the evidence is there");
    let mut e = foreign::EventState::default();
    let seasons = 40_000;
    let closed = (0..seasons)
        .filter(|_| e.step(f, r, &goods, &output, 7).is_some())
        .count();
    // A closure of event_seasons starts with the chance 1 / (4 x interval) in a free season.
    let (length, wait) = (
        f64::from(r.event_seasons.get()),
        4.0 * r.event_interval_years.get(),
    );
    let expected = length / (length + wait);
    assert!((closed as f64 / f64::from(seasons) / expected - 1.0).abs() < 0.15);
    assert!(goods[e.product]);
}

/// A firm network on the small country: four firms with a place, and large food firms from the size table.
fn network(model: &Model, share: f64, seed: u64) -> chains::Network {
    let mut rules = model.rules.chains.clone();
    rules.supplier_share.value = share;
    let named = [
        (5 + 1, 0.3),
        (0, 0.4),
        (10 + 1, 0.2),
        (5 + 3, 0.3),
        (10 + 4, 0.2),
    ];
    chains::Network::new(&model.baseline, &named, &[(1, 8.0, 0.9)], &rules, seed)
}

#[test]
fn the_firm_network_keeps_the_table_and_names_the_failed_supplier() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let (base, rules) = (&model.baseline, &model.rules.shocks);
    let net = network(model, 1.0, 3);
    assert_eq!(net, network(model, 1.0, 3), "a seed gives one network");
    assert_ne!(net.links, network(model, 1.0, 4).links);
    assert!(net.nodes.len() > 5, "synthetic firms beside the named ones");
    // Every link is a sale of the supplier and a purchase of the buyer.
    let sold: f64 = (0..net.nodes.len())
        .flat_map(|k| net.sales(k))
        .map(|x| x.1)
        .sum();
    let bought: f64 = (0..net.nodes.len())
        .flat_map(|k| net.purchases(k))
        .map(|x| x.1)
        .sum();
    assert!(sold > 0.0 && (sold - bought).abs() < 1e-9 * sold);
    let node = (0..net.nodes.len())
        .max_by(|a, b| net.sales(*a).len().cmp(&net.sales(*b).len()))
        .expect("nodes");
    assert!(!net.sales(node).is_empty());
    // Nothing closed: the larger table loses nothing.
    let e = net.expand(base, &[node]);
    let calm = Disturbance::flood(vec![0.0; 15]);
    let still = e.base.season(&mut None, &e.disturb(&calm, &[]), rules);
    assert!(still.parts.iter().flatten().all(|x| x.abs() < 1e-9));
    assert!(still.total_meur.abs() < 1e-9);
    // The firm closed for a season: its own loss is that of the same closure of its cell, the parts add up, and the customers
    // that miss its deliveries name it.
    let x = net.nodes[node];
    let (losses, customers) = chains::failure(&net, base, rules, node, 1.0, 4);
    let mut closed = vec![0.0; 15];
    closed[x.cell] = x.share;
    let cell = four_seasons(model, &Disturbance::flood(closed));
    let own: f64 = losses
        .iter()
        .map(|l| l.parts[x.cell][super::shock::FIRM])
        .sum();
    assert!((own / cell[0].direct_meur - 1.0).abs() < 1e-9);
    let mut named = 0.0;
    for l in &losses {
        let total: f64 = l.parts.iter().flatten().sum();
        assert!((total - l.total_meur).abs() < 1e-9 * own);
        for (c, p) in l.parts.iter().enumerate() {
            let week = model.tables.cells.value_added[c] / 52.0 * WEEKS as f64;
            assert!((p.iter().sum::<f64>() - l.cells[c] * week).abs() < 1e-9 * own);
            let by_supplier: f64 = l.links.iter().filter(|(k, _)| k.0 == c).map(|x| x.1).sum();
            assert!((by_supplier - p[INPUT]).abs() < 1e-9 * own);
        }
        assert!(l.firms.keys().all(|k| k.1 == node));
        named += l.firms.values().sum::<f64>();
    }
    assert!(named > 0.0, "the failed supplier is named");
    assert!(customers.values().any(|x| *x > 0.0));
    // With the whole input from one supplier the loss is larger than that of the cells.
    let total = |l: &[super::shock::Loss]| l.iter().map(|l| l.total_meur).sum::<f64>();
    assert!(total(&losses) > total(&cell));
}

#[test]
fn customers_of_a_failed_firm_change_suppliers_at_their_own_speed() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let (base, rules) = (&model.baseline, &model.rules.shocks);
    let with = |change: Option<f64>| {
        let mut r = model.rules.chains.clone();
        r.supplier_share.value = 0.7;
        if let Some(c) = change {
            r.slow_links.value = true;
            r.link_change_per_week.value = c;
        }
        let named = [(5 + 1, 0.3), (0, 0.4), (10 + 1, 0.2), (5 + 3, 0.3)];
        chains::Network::new(base, &named, &[(1, 8.0, 0.9)], &r, 3)
    };
    let net = with(None);
    assert!(!model.rules.chains.slow_links.get(), "off in the rules");
    let node = (0..net.nodes.len())
        .max_by(|a, b| net.sales(*a).len().cmp(&net.sales(*b).len()))
        .expect("nodes");
    assert!(net.expand(base, &[node]).base.change.is_empty());
    let total = |l: &[super::shock::Loss]| l.iter().map(|l| l.total_meur).sum::<f64>();
    let state_speed = chains::failure(&net, base, rules, node, 1.0, 4);
    // The speed of the states on the links: the same loss to the last bit.
    let same = with(Some(rules.supplier_change_per_week.get()));
    assert!(!same.expand(base, &[node]).base.change.is_empty());
    assert_eq!(
        chains::failure(&same, base, rules, node, 1.0, 4),
        state_speed
    );
    // Slower: the customers stay with the firm that does not deliver, and lose more.
    let mut last = state_speed.1.clone();
    let mut slowest = 0.0;
    for change in [0.05, 0.0122, 0.0] {
        let slow = with(Some(change));
        let e = slow.expand(base, &[node]);
        let calm = Disturbance::flood(vec![0.0; 15]);
        let still = e.base.season(&mut None, &e.disturb(&calm, &[]), rules);
        assert!(still.parts.iter().flatten().all(|x| x.abs() < 1e-9));
        let (losses, customers) = chains::failure(&slow, base, rules, node, 1.0, 4);
        for l in &losses {
            let sum: f64 = l.parts.iter().flatten().sum();
            assert!((sum - l.total_meur).abs() < 1e-9 * total(&losses));
            assert!(l.parts.iter().flatten().all(|x| x.is_finite()));
        }
        assert!(customers.values().any(|x| *x > 0.0) || change > 0.02);
        assert!(customers.iter().all(|(k, x)| *x >= last[k]));
        assert_ne!(customers, last);
        last = customers;
        slowest = total(&losses);
    }
    assert!(slowest > total(&state_speed.0));
}

#[test]
fn failed_firms_are_followed_until_they_are_open_again() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let (base, rules) = (&model.baseline, &model.rules.shocks);
    let net = network(model, 1.0, 3);
    let mut d = Disturbance::flood(vec![0.0; 15]);
    d.flood[2] = 0.3;
    // Nobody failed: the solver of the cells, to the last bit.
    let mut chain = chains::ChainState::default();
    let (mut a, mut b) = (None, None);
    assert_eq!(
        chain.season(&net, base, &mut a, &d, rules, 2),
        base.season(&mut b, &d, rules)
    );
    assert_eq!(a, b);
    // A failure in a season with a flood under way: the state of the solver moves to the larger table and back.
    let node = (0..net.nodes.len())
        .max_by(|a, b| net.sales(*a).len().cmp(&net.sales(*b).len()))
        .expect("nodes");
    chain.step(&[node], 0.3, 0.15, 0.05);
    let calm = Disturbance::flood(vec![0.0; 15]);
    let mut seasons = 0;
    let mut lost = 0.0;
    while (a.is_some() || !chain.closed.is_empty()) && seasons < 80 {
        let l = chain.season(&net, base, &mut a, &calm, rules, 2);
        // The closed capacity of the firm itself is left to the firm layer.
        assert!(l.parts.iter().all(|p| p[super::shock::FIRM] == 0.0));
        let total: f64 = l.parts.iter().flatten().sum();
        assert!((total - l.total_meur).abs() < 1e-9);
        lost += l.total_meur;
        chain.step(&[], 0.3, 0.15, 0.05);
        seasons += 1;
    }
    assert!(chain.closed.is_empty() && a.is_none(), "it ends");
    assert!(seasons >= 11 && lost.is_finite());
    // The layout is that of the cells again.
    let l = chain.season(&net, base, &mut a, &d, rules, 2);
    assert_eq!(l, base.season(&mut None, &d, rules));
    assert!(chain.key.is_empty());
}

#[test]
fn a_saved_state_continues_with_closed_imports_and_the_firm_network() {
    let mut cfg = config(|r| {
        r.foreign.events.value = true;
        r.foreign.event_interval_years.value = 1.0;
        r.foreign.event_share.value = 1.0;
        r.chains.enabled.value = true;
    });
    let e = cfg.economy2.as_mut().expect("economy2.toml");
    let (mut tables, _) = with_imports(e.model.as_ref().expect("model"));
    tables.sizes = vec![(1, 8.0, 0.9)];
    e.model = Some(Arc::new(
        Model::new(&e.rules, &e.country, tables).expect("model"),
    ));
    let long = play(&cfg, &projection(&cfg, 7), 60);
    let state = |r: &TurnResult| r.state.economy2.clone().expect("state");
    // Imports were closed, and that cost output.
    assert!(long.iter().any(|r| state(r).foreign.seasons > 0));
    let foreign = |r: &TurnResult| {
        r.economy2
            .as_ref()
            .and_then(|e| e.losses.as_ref())
            .map_or(0.0, |l| l.causes()[FOREIGN])
    };
    assert!(long.iter().any(|r| foreign(r) > 0.0));
    // The state in the middle of a closure holds the stocks of imports, the stream of the closures and the failed firms.
    let k = long
        .iter()
        .position(|r| state(r).foreign.seasons > 0)
        .expect("a closure");
    assert_same(&play(&cfg, &long[k].state, 59 - k as u32), &long[k + 1..]);
    // The switches off: the path without them.
    let off = config(|_| ());
    assert!(
        play(&off, &projection(&off, 7), 60)
            .iter()
            .all(|r| foreign(r) == 0.0)
    );
}

#[test]
fn a_saved_state_continues_with_slow_links() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let (base, rules) = (&model.baseline, &model.rules.shocks);
    let with = |slow: bool| {
        let mut r = model.rules.chains.clone();
        r.supplier_share.value = 0.9;
        r.slow_links.value = slow;
        let named = [(5 + 1, 0.3), (0, 0.4), (10 + 1, 0.2), (5 + 3, 0.3)];
        chains::Network::new(base, &named, &[(1, 8.0, 0.9)], &r, 3)
    };
    let net = with(true);
    let node = (0..net.nodes.len())
        .max_by(|a, b| net.sales(*a).len().cmp(&net.sales(*b).len()))
        .expect("nodes");
    let calm = Disturbance::flood(vec![0.0; 15]);
    let run = |net: &chains::Network, cut: bool| {
        let mut chain = chains::ChainState::default();
        chain.step(&[node], 0.3, 0.15, 0.05);
        let mut state = None;
        let mut losses = Vec::new();
        // After a load the network is built again from the rules and the seed; the state holds no speed of a link.
        let again = with(!net.expand(base, &[node]).base.change.is_empty());
        for k in 0..12 {
            let net = if cut && k >= 2 { &again } else { net };
            losses.push(chain.season(net, base, &mut state, &calm, rules, 2));
            chain.step(&[], 0.3, 0.15, 0.05);
        }
        (losses, state, chain)
    };
    let whole = run(&net, false);
    assert!(whole.0.iter().any(|l| l.total_meur != 0.0));
    assert_eq!(run(&net, true), whole);
    // The rule acts: with the speed of the states the seasons are others.
    assert_ne!(run(&with(false), false).0, whole.0);
}

#[test]
fn the_capacity_bound_closes_a_failed_firm_fully() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let (base, rules) = (&model.baseline, &model.rules.shocks);
    assert!(!model.rules.chains.capacity_bound.get(), "off in the rules");
    let mut r = model.rules.chains.clone();
    r.supplier_share.value = 0.9;
    let named = [(5 + 1, 0.3), (0, 0.4), (10 + 1, 0.2), (5 + 3, 0.3)];
    let net = chains::Network::new(base, &named, &[(1, 8.0, 0.9)], &r, 3);
    let node = (0..net.nodes.len())
        .max_by(|a, b| net.sales(*a).len().cmp(&net.sales(*b).len()))
        .expect("nodes");
    let calm = Disturbance::flood(vec![0.0; 15]);
    // What the solver closes of the firm: the share that no competitor takes over at once, or all of it with the rule.
    let run = |lost: f64| {
        let mut chain = chains::ChainState::default();
        chain.step(&[node], lost, 0.15, 0.05);
        assert_eq!(chain.closed, vec![(node, lost)]);
        let mut state = None;
        let losses: Vec<_> = (0..8)
            .map(|_| {
                let l = chain.season(&net, base, &mut state, &calm, rules, 2);
                chain.step(&[], lost, 0.15, 0.05);
                l
            })
            .collect();
        for l in &losses {
            let parts: f64 = l.parts.iter().flatten().sum();
            assert!((parts - l.total_meur).abs() < 1e-9 * l.total_meur.abs().max(1.0));
        }
        let input: f64 = losses.iter().flat_map(|l| &l.parts).map(|p| p[INPUT]).sum();
        (input, chain.closed.first().map_or(0.0, |x| x.1))
    };
    let (part, full) = (run(0.3), run(1.0));
    assert!(full.0 > part.0, "{full:?} {part:?}");
    assert!(full.0 > 0.0);
    // The firm opens again at the same rate.
    assert!((full.1 - 0.85f64.powi(8)).abs() < 1e-12);
    // The solver counts the share of the firm's own closed capacity that it is asked for, as the cause `FIRM`, and nothing else moves.
    let own = |share: f64| {
        let mut chain = chains::ChainState::default();
        chain.step(&[node], 1.0, 0.15, 0.05);
        chain.season_with(&net, base, &mut None, &calm, rules, 2, share)
    };
    let (none, most, all) = (own(0.0), own(0.7), own(1.0));
    let firm = |l: &super::shock::Loss| l.parts.iter().map(|p| p[super::shock::FIRM]).sum::<f64>();
    assert!(firm(&none) == 0.0 && firm(&all) > 0.0);
    assert!((firm(&most) - 0.7 * firm(&all)).abs() < 1e-9 * firm(&all));
    assert!((most.total_meur - none.total_meur - firm(&most)).abs() < 1e-9 * firm(&all));
    assert_eq!(most.firms, none.firms);
    assert_eq!(most.customers, none.customers);
    // A failed firm is closed as a whole or continued: the same answer for a campaign, and the share of the rules over many.
    let closed = |seed: u64, share: f64| {
        (0..4000)
            .filter(|k| chains::liquidated(seed, k / 4, (k % 4) as u16, share))
            .count()
    };
    assert_eq!(closed(7, 0.0), 0);
    assert_eq!(closed(7, 1.0), 4000);
    assert_eq!(closed(7, 0.3), closed(7, 0.3));
    assert_ne!(closed(7, 0.3), closed(8, 0.3));
    for seed in [1, 7, 8] {
        assert!(
            (1080..1320).contains(&closed(seed, 0.3)),
            "{}",
            closed(seed, 0.3)
        );
    }
    // In a campaign the rule changes nothing while the firm network is off.
    let off = config(|r| r.chains.capacity_bound.value = true);
    assert_same(
        &play(&off, &projection(&off, 7), 12),
        &play(&cfg, &projection(&cfg, 7), 12),
    );
}

#[test]
fn links_with_shares_of_their_own_keep_the_table() {
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    let (base, rules) = (&model.baseline, &model.rules.shocks);
    assert!(!model.rules.chains.share_by_link.get(), "off in the rules");
    let with = |classes: usize, seed: u64| {
        let mut r = model.rules.chains.clone();
        r.share_by_link.value = true;
        r.share_classes.value = classes;
        let named = [(5 + 1, 0.3), (0, 0.4), (10 + 1, 0.2), (5 + 3, 0.3)];
        chains::Network::new(base, &named, &[(1, 8.0, 0.9), (3, 8.0, 0.9)], &r, seed)
    };
    // The draws follow the distribution of the rules: median 0.028 and mean 0.22.
    let shape = (
        model.rules.chains.share_alpha.get(),
        model.rules.chains.share_beta.get(),
    );
    let mut rng = 11;
    let mut draws: Vec<f64> = (0..20_000).map(|_| chains::beta(&mut rng, shape)).collect();
    draws.sort_by(f64::total_cmp);
    let mean = draws.iter().sum::<f64>() / draws.len() as f64;
    assert!((mean - 0.22).abs() < 0.01, "{mean}");
    assert!((draws[draws.len() / 2] - 0.028).abs() < 0.006);
    assert!(draws[0] >= 0.0 && draws[draws.len() - 1] <= 1.0);
    // The links carry them, and differ.
    let shares: Vec<f64> = with(4, 0).links.iter().map(|l| l.share).collect();
    assert!(shares.len() > 3 && shares.iter().all(|x| (0.0..=1.0).contains(x)));
    assert!(shares.iter().any(|x| *x != shares[0]));
    let calm = Disturbance::flood(vec![0.0; 15]);
    let total = |l: &[super::shock::Loss]| l.iter().map(|l| l.total_meur).sum::<f64>();
    let mut differ = false;
    for seed in 0..6 {
        let net = with(4, seed);
        assert_eq!(net, with(4, seed), "a seed gives one network");
        let node = (0..net.nodes.len())
            .max_by(|a, b| net.sales(*a).len().cmp(&net.sales(*b).len()))
            .expect("nodes");
        // Nothing closed: the table with the customers in groups loses nothing.
        let e = net.expand(base, &[node]);
        let still = e.base.season(&mut None, &e.disturb(&calm, &[]), rules);
        assert!(still.parts.iter().flatten().all(|x| x.abs() < 1e-9));
        // Closed: the firm's own loss is that of its cell, and the parts add up.
        let x = net.nodes[node];
        let (losses, _) = chains::failure(&net, base, rules, node, 1.0, 4);
        let mut closed = vec![0.0; 15];
        closed[x.cell] = x.share;
        let cell = four_seasons(model, &Disturbance::flood(closed));
        let own: f64 = losses
            .iter()
            .map(|l| l.parts[x.cell][super::shock::FIRM])
            .sum();
        assert!((own / cell[0].direct_meur - 1.0).abs() < 1e-9);
        for l in &losses {
            let sum: f64 = l.parts.iter().flatten().sum();
            assert!((sum - l.total_meur).abs() < 1e-9 * own);
        }
        // One group holds the customers with their mean share: another table, the same closed capacity.
        let one = with(1, seed);
        assert_eq!(one.links, net.links);
        differ |= total(&chains::failure(&one, base, rules, node, 1.0, 4).0) != total(&losses);
        // A failure that begins under a flood and ends: the state moves to the larger table and back.
        let mut chain = chains::ChainState::default();
        let mut d = Disturbance::flood(vec![0.0; 15]);
        d.flood[2] = 0.3;
        let mut state = None;
        chain.season(&net, base, &mut state, &d, rules, 2);
        chain.step(&[node], 0.3, 0.15, 0.05);
        let mut seasons = 0;
        while (state.is_some() || !chain.closed.is_empty()) && seasons < 80 {
            let l = chain.season(&net, base, &mut state, &calm, rules, 2);
            assert!(l.total_meur.is_finite());
            chain.step(&[], 0.3, 0.15, 0.05);
            seasons += 1;
        }
        assert!(chain.closed.is_empty() && state.is_none(), "it ends");
    }
    assert!(differ, "the groups matter");
}

#[test]
fn stocks_by_product_follow_the_industry_that_holds_them() {
    let off = config(|_| ());
    let plain = model(&off).expect("model");
    assert!(
        !plain.rules.shocks.stock_by_product.get(),
        "off in the rules"
    );
    assert!(plain.baseline.stock.is_empty());
    let products = plain.tables.products.clone();
    let with = |days: &dyn Fn(usize) -> f64| {
        let map: std::collections::BTreeMap<String, f64> = products
            .iter()
            .enumerate()
            .map(|(k, p)| (p.clone(), days(k)))
            .collect();
        config(move |r| {
            r.shocks.stock_by_product.value = true;
            r.shocks.stock_days_by_product.value = map.clone();
        })
    };
    let mut d = Disturbance::flood(vec![0.0; 15]);
    d.flood[5 + 1] = 0.6;
    let all = plain.rules.shocks.stock_days.get();
    // The stock of the rule for every product: the same seasons to the last bit.
    let same = with(&|_| all);
    let same = model(&same).expect("model");
    assert_eq!(same.baseline.stock.len(), products.len());
    assert_eq!(four_seasons(same, &d), four_seasons(plain, &d));
    // A product without a figure keeps the stock of the rule.
    let none = config(|r| {
        r.shocks.stock_by_product.value = true;
        r.shocks.stock_days_by_product.value.clear();
    });
    assert_eq!(
        four_seasons(model(&none).expect("model"), &d),
        four_seasons(plain, &d)
    );
    // Smaller stocks of some industries: nothing is lost in a calm season, and more under the flood.
    let small = with(&|k| if k % 2 == 0 { 3.0 } else { all });
    let small = model(&small).expect("model");
    let calm = Disturbance::flood(vec![0.0; 15]);
    assert!(
        four_seasons(small, &calm)
            .iter()
            .all(|l| l.total_meur.abs() < 1e-9)
    );
    let total = |l: &[super::shock::Loss]| l.iter().map(|l| l.total_meur).sum::<f64>();
    let lost = four_seasons(small, &d);
    assert!(total(&lost) > total(&four_seasons(plain, &d)));
    for l in &lost {
        let sum: f64 = l.parts.iter().flatten().sum();
        assert!((sum - l.total_meur).abs() < 1e-9 * total(&lost));
    }
}

#[test]
fn rated_inputs_and_materials_stocks_narrow_the_rules_of_the_solver() {
    use std::collections::BTreeMap;
    let off = config(|_| ());
    let plain = model(&off).expect("model");
    let r = &plain.rules.shocks;
    assert!(
        !r.critical_by_rating.get() && !r.stock_by_materials.get(),
        "off in the rules"
    );
    // The tables of the rules: goods, energy and water as inputs, ratings of a half and of one.
    let ratings = &r.input_ratings.value;
    assert!(ratings.len() > 40);
    assert!(
        ratings
            .values()
            .flatten()
            .all(|(k, x)| "ABCDE".contains(&k[..1]) && (*x == 0.5 || *x == 1.0))
    );
    assert_eq!(ratings["C29"]["C24"], 1.0);
    assert!(!ratings["K64"].contains_key("C24"));
    assert!(
        r.materials_days_by_product
            .value
            .keys()
            .all(|k| k.starts_with('C'))
    );
    let products = plain.tables.products.clone();
    let critical =
        |m: &Model| -> usize { m.baseline.inputs.iter().flatten().filter(|x| x.2).count() };
    let mut d = Disturbance::flood(vec![0.0; 15]);
    d.flood[5 + 1] = 0.6;
    let total = |l: &[super::shock::Loss]| l.iter().map(|l| l.total_meur).sum::<f64>();
    // Every input rated critical for every industry: the solver of before, to the last bit.
    let rated = |rating: f64, least: f64| {
        let inner: BTreeMap<String, f64> = products.iter().map(|p| (p.clone(), rating)).collect();
        let map: BTreeMap<String, BTreeMap<String, f64>> = products
            .iter()
            .map(|p| (p.clone(), inner.clone()))
            .collect();
        config(move |r| {
            r.shocks.critical_by_rating.value = true;
            r.shocks.critical_rating.value = least;
            r.shocks.input_ratings.value = map.clone();
        })
    };
    let all = rated(1.0, 1.0);
    let all = model(&all).expect("model");
    assert_eq!(critical(all), critical(plain));
    assert_eq!(four_seasons(all, &d), four_seasons(plain, &d));
    // An industry without ratings keeps the share alone.
    let none = config(|r| {
        r.shocks.critical_by_rating.value = true;
        r.shocks.input_ratings.value.clear();
    });
    assert_eq!(
        four_seasons(model(&none).expect("model"), &d),
        four_seasons(plain, &d)
    );
    // Rated important only: critical at a least rating of a half, not at one; then no input stops anything and the loss is
    // no larger.
    let half = rated(0.5, 0.5);
    assert_eq!(critical(model(&half).expect("model")), critical(plain));
    let low = rated(0.5, 1.0);
    let low = model(&low).expect("model");
    assert_eq!(critical(low), 0);
    assert!(total(&four_seasons(low, &d)) <= total(&four_seasons(plain, &d)) + 1e-9);
    for l in &four_seasons(low, &d) {
        let sum: f64 = l.parts.iter().flatten().sum();
        assert!((sum - l.total_meur).abs() < 1e-9 * l.total_meur.abs().max(1.0));
        assert!(l.parts.iter().all(|p| p[INPUT].abs() < 1e-12));
    }
    // Materials stocks go before the stocks by product, and only where they have a figure.
    let days = |materials: bool, both: bool| {
        let (first, second) = (products[1].clone(), products[2].clone());
        let cfg = config(move |r| {
            r.shocks.stock_by_materials.value = materials;
            r.shocks.stock_by_product.value = both;
            r.shocks.materials_days_by_product.value = [(first.clone(), 7.0)].into();
            r.shocks.stock_days_by_product.value =
                [(first.clone(), 14.0), (second.clone(), 21.0)].into();
        });
        model(&cfg).expect("model").baseline.stock.clone()
    };
    let rule = r.stock_days.get() / 7.0;
    assert!(days(false, false).is_empty());
    let m = days(true, false);
    assert!(m[1] == 1.0 && m[2] == rule && m[0] == rule);
    let b = days(true, true);
    assert!(b[1] == 1.0 && b[2] == 3.0 && b[0] == rule);
    let p = days(false, true);
    assert!(p[1] == 2.0 && p[2] == 3.0);
    // A stock below a week counts as a week: the solver steps in weeks, and less would stop an industry whose deliveries
    // all come.
    let all: BTreeMap<String, f64> = plain
        .tables
        .products
        .iter()
        .map(|p| (p.clone(), 0.5))
        .collect();
    let short = config(move |r| {
        r.shocks.stock_by_product.value = true;
        r.shocks.stock_days_by_product.value = all.clone();
    });
    let short = model(&short).expect("model");
    assert!(short.baseline.stock.iter().all(|w| *w == 1.0));
    let week = config(|r| r.shocks.stock_days.value = 7.0);
    assert_eq!(
        four_seasons(short, &d),
        four_seasons(model(&week).expect("model"), &d)
    );
}

#[test]
fn the_views_of_the_chains_keep_the_sums_of_the_table() {
    let cfg = config(|_| ());
    let small = model(&cfg).expect("model");
    let (tables, _) = with_imports(small);
    let e = cfg.economy2.as_ref().expect("rules");
    let model = Model::new(&e.rules, &e.country, tables).expect("model");
    // All flows into a state are what its industries and buyers take from the country.
    let all = model.state_flows(None);
    let by_section: f64 = model
        .product_sections()
        .iter()
        .flat_map(|c| model.state_flows(Some(*c)))
        .sum();
    assert!((all.iter().sum::<f64>() / by_section - 1.0).abs() < 1e-12);
    let sold: f64 = model.tables.cells.output.iter().sum::<f64>()
        - model.tables.cells.demand[3].iter().sum::<f64>();
    assert!((all.iter().sum::<f64>() / sold - 1.0).abs() < 1e-6);
    // Imports: one product, critical, half from each group.
    let imports = model.import_dependence();
    assert_eq!(model.partner_groups(), ["near", "far"]);
    assert_eq!(imports.len(), 1);
    assert!(imports[0].critical && imports[0].product == 1 && imports[0].groups == [0.5, 0.5]);
    assert!(imports[0].imported > 0.0 && imports[0].imported < 1.0);
    // The links of a firm are those of the network, with names.
    let played = play(&cfg, &projection(&cfg, 7), 1);
    let s = played[0].state.economy2.as_deref().expect("state");
    let net = model.network_of(s);
    // The network kept by the model is no change of the model: the checksum of the static data reads its printed form.
    let fresh = Model::new(&e.rules, &e.country, model.tables.clone()).expect("model");
    assert_eq!(format!("{fresh:?}"), format!("{model:?}"));
    // One network for the whole campaign.
    let later = play(&cfg, &played[0].state, 12);
    let then = later[11].state.economy2.as_deref().expect("state");
    assert!(Arc::ptr_eq(&net, &model.network_of(then)));
    for firm in 0..net.nodes.len() {
        let (sales, purchases) = model.firm_links(s, firm);
        assert_eq!(sales.len(), net.sales(firm).len());
        assert_eq!(purchases.len(), net.purchases(firm).len());
        assert!(
            sales
                .iter()
                .chain(&purchases)
                .all(|l| !l.name.is_empty() && l.meur > 0.0)
        );
        assert!(sales.windows(2).all(|w| w[0].meur >= w[1].meur));
    }
    assert_eq!(model.loss_without(s, 0, usize::MAX), 0.0);
    // A failed counterpart is found while it is closed, and nobody without the firm network.
    assert!((0..net.nodes.len()).all(|k| model.failed_counterpart(s, k).is_none()));
    if let Some(link) = net.links.first() {
        let mut with = s.clone();
        with.chains.step(&[link.supplier as usize], 0.3, 0.15, 0.05);
        let found = model.failed_counterpart(&with, link.buyer as usize);
        assert_eq!(found.map(|f| f.1), Some(true));
        let back = model.failed_counterpart(&with, link.supplier as usize);
        assert!(back.is_none_or(|f| f.0 != link.supplier as usize));
        // The orders that the supplier loses with the closed part of its customer, over its output.
        let (a, b) = (link.supplier as usize, link.buyer as usize);
        assert_eq!(model.lost_orders(s, a, b), 0.0);
        assert_eq!(model.lost_orders(&with, b, a), 0.0);
        let mut other = s.clone();
        other.chains.step(&[b], 0.5, 0.15, 0.05);
        let part = model.lost_orders(&other, a, b);
        let sold: f64 = net.sales(a).iter().filter(|l| l.0 == b).map(|l| l.1).sum();
        let output = 52.0 * net.nodes[a].share * model.baseline.output[net.nodes[a].cell];
        assert!(part > 0.0 && part <= 0.5 && (part - 0.5 * sold / output).abs() < 1e-12);
        // The firm that the solver follows, with its closed share and its part of the output of the country.
        assert!(model.followed(s).is_empty());
        let followed = model.followed(&with);
        assert_eq!(followed.len(), 1);
        let (node, closed, part) = followed[0];
        assert_eq!(node, link.supplier as usize);
        assert!((closed - 0.3).abs() < 1e-12);
        let x = net.nodes[node];
        let all: f64 = model.baseline.output.iter().sum();
        assert!((part - x.share * model.baseline.output[x.cell] / all).abs() < 1e-12 && part > 0.0);
        // Every node closed at once: the parts are those of all nodes.
        let mut every = s.clone();
        every.chains.closed = (0..net.nodes.len()).map(|k| (k, 1.0)).collect();
        let held: f64 = model.followed(&every).iter().map(|f| f.2).sum();
        assert!(held > 0.0 && held <= 1.0 + 1e-9);
    }
}

#[test]
fn the_share_market_gets_link_losses_only_from_the_firm_network() {
    // Without the firm network the list is empty in every season, so the market runs as with no links at all.
    let cfg = config(|_| ());
    let model = model(&cfg).expect("model");
    for r in play(&cfg, &projection(&cfg, 7), 40) {
        assert!(model.link_losses(r.economy2.as_ref()).is_empty());
    }
    assert!(model.link_losses(None).is_empty());
    // A customer of a failed firm that loses a tenth of the season: about -10.5 log points; synthetic firms have no share.
    let net = network(model, 1.0, 3);
    let node = (0..net.nodes.len())
        .max_by(|a, b| net.sales(*a).len().cmp(&net.sales(*b).len()))
        .expect("nodes");
    let (losses, customers) =
        chains::failure(&net, &model.baseline, &model.rules.shocks, node, 1.0, 1);
    assert_eq!(losses[0].customers, customers);
    let mut loss = losses[0].clone();
    loss.customers = [(0, 0.1), (1, 0.0), (10_000, 0.5)].into();
    let mut report = play(&cfg, &projection(&cfg, 7), 1)[0]
        .economy2
        .clone()
        .expect("report");
    report.losses = Losses::new(&loss, 1.0);
    let links = model.link_losses(Some(&report));
    assert_eq!(links.len(), 1);
    assert!(links[0].firm == 0 && (links[0].points - 100.0 * 0.9f64.ln()).abs() < 1e-12);
}

/// The own water of the works keeps the volumes of the record; with the switch it follows output and generation.
#[test]
fn own_water_of_the_works_follows_output_only_with_its_switch() {
    let run = |on: bool| {
        let cfg = config(|r| r.couplings.works_water.value = on);
        let last = play(&cfg, &projection(&cfg, 1), 24)
            .pop()
            .expect("a season")
            .state;
        let shadow = last.economy2.as_ref().expect("the model runs").works_shadow;
        (works_factors(&cfg, &last), shadow)
    };
    let (off, shadow) = run(false);
    // The link of the power stations has a switch of its own, which is on.
    assert_eq!(off, [1.0, shadow[1]]);
    assert!(
        shadow[0] != 1.0 && (0.5..1.5).contains(&shadow[0]),
        "{shadow:?}"
    );
    let (on, same) = run(true);
    assert_eq!((on, same), (shadow, shadow));
}

/// Twice the output of a product takes 2^e of its water; the trend acts on all.
#[test]
fn water_of_the_works_follows_elasticity_and_trend() {
    let cfg = config(|_| ());
    let e = cfg.economy2.as_ref().expect("economy2.toml");
    let rules = e
        .rules
        .works_water
        .as_ref()
        .expect("[works_water] of Austria");
    let names: Vec<String> = rules.volumes.value.keys().cloned().collect();
    let at = |x: f64| -> Vec<(String, f64)> { names.iter().map(|n| (n.clone(), x)).collect() };
    assert!((works::industry(rules, &at(1.0), 0.0) - 1.0).abs() < 1e-12);
    let twice = works::industry(rules, &at(2.0), 0.0);
    // `others` has no product of its own here and stays.
    let others = rules.volumes.value["others"] / rules.volumes.value.values().sum::<f64>();
    let want = (1.0 - others) * 2f64.powf(rules.elasticity.get()) + others;
    assert!(twice <= 2f64.powf(rules.elasticity.get()) + 1e-12 && twice >= want - 1e-12);
    assert!(works::industry(rules, &at(1.0), 10.0) < 0.95);
}
