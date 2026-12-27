//! Tests of the share market on the small country of the tests of the economic model, with the rules of the repository.

use super::*;
use crate::data::test_config;
use crate::economy2::cycle::{SHOCKS, quarter_index};
use crate::economy2::tests::{config, play, projection};
use crate::turn::TurnResult;

/// The small country with the market on and its first two named firms listed.
fn with_market(change: impl Fn(&mut Market)) -> Config {
    let mut cfg = config(|_| ());
    let mut m = cfg.market.take().expect("market.toml");
    let model = economy2::model(&cfg).expect("model");
    m.country.enabled = true;
    m.country.listed.value = model.tables.firms[..2]
        .iter()
        .map(|f| f.id.clone())
        .collect();
    change(&mut m);
    m.attach(cfg.economy2.as_ref());
    cfg.market = Some(m);
    cfg
}

/// The turn without the market.
fn without(r: &TurnResult) -> CountryState {
    let mut state = r.state.clone();
    state.market = None;
    state
}

#[test]
fn off_by_default() {
    let cfg = test_config();
    let m = cfg.market.as_ref().expect("market.toml");
    assert!(!m.country.enabled && m.process.is_none() && !m.rules.couplings.wealth.value);
    let r = play(&config(|_| ()), &projection(&cfg, 3), 1).remove(0);
    assert!(r.market.is_none() && r.state.market.is_none());
}

/// Without its coupling the market changes nothing of the economy, the country or the streams of random numbers.
#[test]
fn the_economy_is_the_same_with_the_market() {
    let (on, off) = (with_market(|_| ()), config(|_| ()));
    let st = projection(&on, 5);
    for (a, b) in play(&on, &st, 24).iter().zip(&play(&off, &st, 24)) {
        assert!(a.market.as_ref().is_some_and(|r| r.simulated));
        assert_eq!(without(a), b.state);
        assert_eq!((&a.economy2, &a.economy), (&b.economy2, &b.economy));
        assert_eq!(a.sim_inputs, b.sim_inputs);
    }
}

#[test]
fn the_wealth_effect_is_a_switch() {
    let on = with_market(|m| m.rules.couplings.wealth.value = true);
    let st = projection(&on, 5);
    let a = play(&on, &st, 12);
    let b = play(&with_market(|_| ()), &st, 12);
    let gdp = |r: &[TurnResult]| r[11].economy.gdp_meur_year;
    assert_ne!(gdp(&a), gdp(&b));
    // Small: the measured size, not a motor.
    assert!((gdp(&a) / gdp(&b) - 1.0).abs() < 0.01);
}

#[test]
fn a_seed_gives_one_path_and_a_saved_state_continues_it() {
    let cfg = with_market(|_| ());
    let long = play(&cfg, &projection(&cfg, 7), 24);
    for (a, b) in play(&cfg, &long[9].state, 14).iter().zip(&long[10..]) {
        assert_eq!((&a.state, &a.market), (&b.state, &b.market));
    }
    let other = play(&cfg, &projection(&cfg, 8), 24);
    assert_ne!(long[23].market, other[23].market);
}

/// In a quarter of the record the index is that of the table, later ones go on from its last value.
#[test]
fn the_record_is_followed() {
    let cfg = with_market(|_| ());
    let m = cfg.market.as_ref().expect("market");
    let mut st = projection(&cfg, 1);
    st.season = (2020 - st.start_year) as u32 * SEASONS_PER_YEAR;
    let r = play(&cfg, &st, 30);
    let last = m.past.last().expect("record");
    for x in r.iter().filter_map(|x| x.market.as_ref()) {
        let row = m.past.iter().find(|p| p.quarter == x.now.quarter);
        assert_eq!(x.simulated, row.is_none());
        if let Some(row) = row {
            assert!((x.now.index / row.index - 1.0).abs() < 1e-9);
            assert!((x.now.financials / row.financials - 1.0).abs() < 1e-9);
        }
    }
    let history = m.history(&r[29].state);
    assert!(history.windows(2).all(|w| w[1].quarter == w[0].quarter + 1));
    assert_eq!(history[0].quarter, m.past[0].quarter);
    assert!(history.last().expect("rows").quarter > last.quarter);
    // A year before the record has no market.
    st.season = (1960 - st.start_year) as u32 * SEASONS_PER_YEAR;
    assert!(play(&cfg, &st, 1)[0].market.is_none());
}

/// The two sectors add up to the index, and the parts to its change.
#[test]
fn sectors_and_parts_add_up() {
    let cfg = with_market(|_| ());
    let w = cfg
        .market
        .as_ref()
        .expect("market")
        .country
        .weight_financials
        .value;
    let r = play(&cfg, &projection(&cfg, 2), 40);
    for pair in r.windows(2) {
        let (a, b) = (pair[0].market.as_ref(), pair[1].market.as_ref());
        let (a, b) = (a.expect("report").now, b.expect("report"));
        let f = (b.now.financials / a.financials).ln();
        let o = (b.now.others / a.others).ln();
        let all = 100.0 * (w * f + (1.0 - w) * o);
        assert!((all - b.change.total).abs() < 1e-9);
        let c = &b.change;
        let parts = c.profits + c.reversion + c.surprises + c.unexplained;
        assert!((parts - c.total).abs() < 1e-9);
    }
}

/// The surprises and the quarter of the record are found again from two states of the cycle.
#[test]
fn the_drawn_quarter_is_read_back() {
    let cfg = config(|_| ());
    let c = &economy2::model(&cfg).expect("model").cycle;
    let (mut s, mut seed) = (CycleState::default(), 9);
    for _ in 0..200 {
        let last = s;
        let quarter = c.step(&mut s, &mut seed, &[0.0; SHOCKS]).expect("quarter");
        let (_, found) = drawn(c, &last, &s);
        assert_eq!(found.map(|f| f.0), Some(quarter));
    }
}

/// The process has no drift beyond the profits, and the regimes keep the size of the residuals.
#[test]
fn the_valuation_has_no_drift() {
    let cfg = with_market(|_| ());
    let (_, p, model) = active(&cfg).expect("market");
    let (mut cycle, mut level) = (CycleState::default(), Level::default());
    let (mut seed, mut own) = (4, 5);
    let (mut sum, n) = (0.0, 40_000);
    for _ in 0..n {
        let last = cycle;
        model.cycle.step(&mut cycle, &mut seed, &[0.0; SHOCKS]);
        let (surprise, q) = drawn(&model.cycle, &last, &cycle);
        let news = News {
            surprise,
            quarter: q.map(|q| q.0),
            crisis: q.is_some_and(|q| q.1),
            ..News::default()
        };
        p.step(&mut level, &news, &mut own);
        sum += level.valuation;
    }
    assert!((sum / f64::from(n)).abs() < 5.0, "{}", sum / f64::from(n));
    let share = p.start / (p.start + p.end);
    let square = (1.0 - share) * p.size[0].powi(2) + share * p.size[1].powi(2);
    assert!((square - 1.0).abs() < 1e-12);
}

/// A listed firm that fails is worth nothing; its successor is listed later under a generated name.
#[test]
fn a_failed_firm_leaves_the_market() {
    let cfg = with_market(|m| m.rules.listed.return_seasons.value = 2);
    let (market, _, model) = active(&cfg).expect("market");
    let r = play(&cfg, &projection(&cfg, 7), 1).remove(0);
    let rules = &market.rules.listed;
    let cells = &r.economy2.as_ref().expect("report").cells;
    let mut e = *r.state.economy2.clone().expect("economy");
    let mut share = Share::new(model, &e, cells, (0, 0), 0.0, rules);
    let mut seed = 1;
    let mut next = |share: &mut Share, e: &economy2::State, link: f64| {
        share.step((model, e, cells), 0.0, link, rules, &mut seed)
    };
    assert_eq!(next(&mut share, &e, 0.0), Change::None);
    let before = share.index;
    // A loss by the counterparts lowers the price.
    assert_eq!(next(&mut share, &e, -80.0), Change::None);
    assert!(share.index < before);
    e.firms.generation[0] += 1;
    assert_eq!(next(&mut share, &e, 0.0), Change::Failed);
    assert_eq!(share.index, 0.0);
    assert_eq!(next(&mut share, &e, 0.0), Change::None);
    assert_eq!(next(&mut share, &e, 0.0), Change::Entered);
    assert_eq!((share.index, share.generation), (100.0, 1));
    assert!(model.firm_name(0, 1).1);
    assert_eq!(share.history.len(), 6);
}

/// The parts of the change of a share add up to it, and a loss by the counterparts is a part of its own.
#[test]
fn the_parts_of_a_share_add_up() {
    let cfg = with_market(|_| ());
    let r = play(&cfg, &projection(&cfg, 7), 24);
    let mut seen = 0;
    for pair in r.windows(2) {
        let report = pair[1].market.as_ref().expect("report");
        let (a, b) = (pair[0].state.market.as_ref(), pair[1].state.market.as_ref());
        let (a, b) = (&a.expect("state").shares, &b.expect("state").shares);
        for m in &report.moves {
            let of = |s: &[Share]| s.iter().find(|x| x.firm == m.firm).expect("share").index;
            let all = m.sector + m.business + m.links + m.own;
            assert!((all - 100.0 * (of(b) / of(a)).ln()).abs() < 1e-9);
            seen += 1;
        }
        let listed = |s: &&Share| s.index > 0.0;
        assert!(report.moves.len() <= b.iter().filter(listed).count());
    }
    assert!(seen > 24, "{seen} moves");
    let (market, _, model) = active(&cfg).expect("market");
    let e = *r[0].state.economy2.clone().expect("economy");
    let cells = &r[0].economy2.as_ref().expect("report").cells;
    let rules = &market.rules.listed;
    let mut share = Share::new(model, &e, cells, (0, 0), 0.0, rules);
    let old = (share.index, share.own());
    share.step((model, &e, cells), 3.0, -20.0, rules, &mut 1);
    let m = share.moved(old, 3.0, -20.0).expect("listed");
    assert_eq!((m.sector, m.links), (3.0, -20.0));
    // The same cells and equity: the business did not change.
    assert!(m.business.abs() < 1e-9 && m.own != 0.0);
}

#[test]
fn weekly_points_and_fan_draw_nothing() {
    let cfg = with_market(|_| ());
    let r = play(&cfg, &projection(&cfg, 7), 8).remove(7);
    let (market, _, model) = active(&cfg).expect("market");
    let s = r.state.market.as_ref().expect("state");
    let (a, b) = (s.history[6], s.history[7]);
    let weeks = market.weekly(s.display_seed(), a.index, &b);
    assert_eq!(weeks, market.weekly(s.display_seed(), a.index, &b));
    assert!((weeks[WEEKS - 1] / b.index - 1.0).abs() < 1e-9);
    let fan = market.fan(model, &r.state, 10);
    assert_eq!(fan, market.fan(model, &r.state, 10));
    assert_eq!(fan.len(), 10);
    assert!(fan.iter().all(|y| y.p05 < y.p50 && y.p50 < y.p95));
}

#[test]
fn tables_without_a_source_are_refused() {
    let common = include_str!("../../../../regions/common/market.toml");
    let region = "enabled = true\nindex_name = \"A\"\n[weight_financials]\nvalue = 0.4\nstatus = \"measured\"\nsource = \"x\"\n[listed]\nvalue = []\nstatus = \"published\"\nsource = \"\"\n";
    assert!(Market::parse(common, region, "").is_err());
    let region = region.replace("source = \"\"", "source = \"y\"");
    assert!(Market::parse(common, &region, "").expect("rules").is_some());
    assert!(Market::parse("", &region, "").expect("none").is_none());
    let gap = "quarter,total,relative,valuation\n2000Q1,1,0,\n2000Q3,1,0,\n";
    assert!(Market::parse(common, &region, gap).is_err());
    assert_eq!(quarter_index("2000Q1"), Some(8000));
}
