//! Closed links in the small country of `economy2/tests.rs`: three states on a line, two roads between the first two, one railway, and a place
//! abroad behind the third.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::closures::{Cause, ClosureState, LinkTrigger, Triggers};
use super::effect::{ClosedLink, Effect, SEASON_DAYS, Season, TransportReport};
use super::graph::Graph;
use super::rules::{self, TransportRules};
use super::winter::SnowDay;
use super::*;
use crate::data::Config;
use crate::economy2::shock::{
    Baseline, CAUSES, Disturbance, FLOOD, FOREIGN, INPUT, Loss, TRANSPORT, WEEKS,
};
use crate::economy2::tests::{config, projection, with_imports};
use crate::economy2::{Losses, Model, model};
use crate::state::CountryState;
use crate::summary::SeasonSummary;
use crate::turn::{Decisions, TurnResult, resolve_turn};

const NODES: &str = "node,lon,lat,state,country,name\n\
    W,10,47,1,AT,Westtown\n\
    M,13,48,2,AT,Midtown\n\
    E,16,48,3,AT,Easttown\n\
    X,18,48,0,HU,Farland\n";
const LINKS: &str = "link,mode,from,to,km,hours,toll_eur,climb_m,extra_eur_t,abroad,access,protection_years,avalanche\n\
    road:W-M:a,road,W,M,100,1.25,0,0,0,0,all,100,1\n\
    road:W-M:b,road,W,M,300,5,0,0,0,0,all,100,1\n\
    road:M-E,road,M,E,100,1.25,0,0,0,0,all,100,0\n\
    road:E-X,road,E,X,50,1,0,0,0,0,all,100,0\n\
    rail:W-M,rail,W,M,100,2,0,0,0,0,all,100,1\n";
const FLOWS: &str = "layer,group,from,to,kt\n\
    road,1,W,M,300\n\
    road,4,W,M,500\n\
    road,4,M,W,500\n\
    road,18,W,M,200\n\
    road,4,M,E,800\n\
    road,4,E,M,400\n\
    road,0,X,E,300\n\
    road,0,E,X,300\n\
    rail,0,W,M,1000\n";
const UNITS: &str = "link,unit,km,open_km,wet10,wet20,wet50,wet100,wet200,wet500\n\
    road:W-M:a,0,50,50,0,0,0,1,2,3\n";

fn some_rules() -> TransportRules {
    let mut r = rules::parse(rules::tests::TEXT).unwrap();
    // One road at a time, and the goods of the small country.
    r.routes.spread.value = 0.0;
    r.routes.draws.value = 2;
    r.effect.households.value = "G46".into();
    r.effect.shown_kt.value = 1000.0;
    r
}

fn transport() -> Transport {
    let rules = some_rules();
    let graph = Graph::parse(NODES, LINKS, &rules).unwrap();
    let flows = parse_flows(&graph, FLOWS).unwrap();
    Transport {
        exposure: Exposure::parse(&graph, UNITS, &rules).unwrap(),
        routes: routes::Routes::new(&graph, &flows),
        graph,
        flows,
        rules,
    }
}

fn effect(m: &Model, base: &Baseline) -> Effect {
    Effect::new(transport(), base, &m.tables.products, &[1, 2, 3]).unwrap()
}

fn play_with(
    cfg: &Config,
    st: &CountryState,
    seasons: std::ops::Range<usize>,
    triggers: &dyn Fn(usize) -> Triggers,
) -> Vec<TurnResult> {
    let mut out: Vec<TurnResult> = Vec::new();
    for k in seasons {
        let now = out.last().map_or(st, |r| &r.state).clone();
        let mut s = SeasonSummary::calm(8.0e6);
        s.transport = triggers(k);
        out.push(resolve_turn(cfg, &now, &s, &Decisions::default()));
    }
    out
}

/// A game with the links.
fn connected() -> Config {
    let mut cfg = config(|_| ());
    let e = cfg.economy2.as_mut().unwrap();
    let (tables, _) = with_imports(e.model.as_ref().unwrap());
    let mut m = Model::new(&e.rules, &e.country, tables).unwrap();
    m.join_transport(transport()).unwrap();
    e.model = Some(Arc::new(m));
    cfg
}

fn closing(links: &[(u16, i32, f64)]) -> Triggers {
    Triggers {
        links: links
            .iter()
            .map(|(link, day, days)| LinkTrigger {
                link: *link,
                day: *day,
                cause: Cause::Avalanche,
                days: Some(*days),
            })
            .collect(),
        ..Triggers::default()
    }
}

fn run(e: &Effect, links: &[(u16, i32, f64)]) -> Season {
    e.season(&mut ClosureState::new(1), 0, 0, &closing(links), 2.0, None)
}

fn check_sums(l: &Loss) {
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9 * l.total_meur.abs().max(1.0));
    near(l.parts.iter().flatten().sum(), l.total_meur);
    for (c, p) in l.parts.iter().enumerate() {
        let named = |list: &BTreeMap<(usize, usize), f64>| -> f64 {
            list.iter().filter(|x| x.0.0 == c).map(|x| x.1).sum()
        };
        near(named(&l.links), p[INPUT]);
        near(named(&l.imports), p[FOREIGN]);
    }
}

#[test]
fn a_detour_costs_the_buyers_and_stops_nothing() {
    let cfg = config(|_| ());
    let m = model(&cfg).unwrap();
    let (_, base) = with_imports(m);
    let e = effect(m, &base);
    let nothing = run(&e, &[]);
    assert_eq!(nothing, Season::default());
    // The short road is closed for half of the season; the long one costs more.
    let s = run(&e, &[(0, 0, 45.5)]);
    assert!(s.carriage.is_none());
    let r = s.report.unwrap();
    let extra: f64 = s.extra.iter().sum();
    // 1.5 Mt a year in 45.5 days, at 200 km and 3.75 h more.
    let v = &e.transport.rules.cost.road;
    let want = 1500.0 * 45.5 / 365.0 * v.per_tonne(200.0, 3.75, 0.0, 0.0) / 1e3;
    assert!((extra - want).abs() < 1e-9, "{extra} {want}");
    // The report is in the size of the economy of the season.
    assert!((r.extra_meur - 2.0 * want).abs() < 1e-9 && r.transit_meur == 0.0);
    assert!((r.closed[0].extra_meur - r.extra_meur).abs() < 1e-9);
    assert!((r.detour_kt - 1500.0 * 45.5 / 365.0).abs() < 1e-9 && r.stopped_kt == 0.0);
    // Only the two states at its ends pay, and the loss of the cells is what was charged.
    assert!(s.extra[2 * base.n..].iter().all(|x| *x == 0.0));
    let mut l = base.season(
        &mut None,
        &Disturbance::flood(vec![0.0; 15]),
        &m.rules.shocks,
    );
    l.charge(&s.extra, &base);
    check_sums(&l);
    assert!((l.total_meur - want).abs() < 1e-9 && l.direct_meur == 0.0);
    assert!(
        l.parts
            .iter()
            .all(|p| p[..TRANSPORT].iter().all(|x| *x == 0.0))
    );
}

#[test]
fn a_line_without_another_way_stops_its_share_of_the_goods() {
    let cfg = config(|_| ());
    let m = model(&cfg).unwrap();
    let (_, base) = with_imports(m);
    let e = effect(m, &base);
    let (n, states) = (base.n, base.m);
    // The railway for one week and a half.
    let s = run(&e, &[(4, 7, 10.5)]);
    let c = s.carriage.unwrap();
    let weeks: Vec<bool> = c.weeks.iter().map(Option::is_some).collect();
    assert_eq!(weeks[..4], [false, true, true, false]);
    let home = |week: usize, i: usize, from: usize, to: usize| {
        c.open[c.weeks[week].unwrap()].home[(i * states + from) * states + to]
    };
    // Half of the tonnes from west to mid go by railway (1,000 of 2,000 thousand t), for every group alike.
    assert!((home(1, 0, 0, 1) - 0.5).abs() < 1e-9);
    assert!((home(1, 1, 0, 1) - 0.5).abs() < 1e-9);
    assert!((home(2, 1, 0, 1) - 0.75).abs() < 1e-9);
    // Not against the direction of the freight, not elsewhere, and no services.
    assert_eq!((home(1, 1, 1, 0), home(1, 1, 1, 2)), (1.0, 1.0));
    assert_eq!(home(1, 4, 0, 1), 1.0);
    // The only road to the third state: nothing arrives, also no import of it.
    let s = run(&e, &[(2, 0, 91.0), (3, 0, 91.0)]);
    let c = s.carriage.unwrap();
    let o = &c.open[c.weeks[5].unwrap()];
    assert_eq!(o.home[(states + 1) * states + 2], 0.0);
    assert_eq!(o.imports[2 * n + 1], 0.0);
    assert_eq!(o.imports[1], 1.0);
    // Exports wait: nobody loses orders.
    assert!(s.report.unwrap().stopped_kt > 0.0);
}

#[test]
fn stopped_goods_cost_output_and_the_causes_add_up() {
    let cfg = config(|_| ());
    let m = model(&cfg).unwrap();
    let (_, base) = with_imports(m);
    let e = effect(m, &base);
    let rules = &m.rules.shocks;
    let calm = Disturbance::flood(vec![0.0; 15]);
    let closed = |links: &[(u16, i32, f64)], flood: f64| {
        let mut d = calm.clone();
        d.flood[5 + 1] = flood;
        d.transport = run(&e, links).carriage;
        d
    };
    let all = [(2, 0, 91.0), (3, 0, 91.0)];
    let mut state = None;
    let l = base.season(&mut state, &closed(&all, 0.0), rules);
    check_sums(&l);
    let sum = |l: &Loss, k: usize| l.parts.iter().map(|p| p[k]).sum::<f64>();
    assert!(sum(&l, TRANSPORT) > 0.0, "the stocks run out");
    assert_eq!((sum(&l, FLOOD), l.direct_meur), (0.0, 0.0));
    // The lines open, the stocks fill and the state is dropped.
    let mut seasons = 0;
    while state.is_some() && seasons < 40 {
        check_sums(&base.season(&mut state, &calm, rules));
        seasons += 1;
    }
    assert!(state.is_none());
    // A few days of closure pass through the stocks.
    let short = base.season(&mut None, &closed(&[(2, 10, 3.0)], 0.0), rules);
    assert!(sum(&short, TRANSPORT) < 0.02 * sum(&l, TRANSPORT));
    // With a flood at the same time both causes are named, and they add up.
    let both = base.season(&mut None, &closed(&all, 0.6), rules);
    check_sums(&both);
    assert!(sum(&both, TRANSPORT) > 0.0 && sum(&both, FLOOD) > 0.0);
    // A closed line that takes nothing away changes no number of the solver.
    let mut open = closed(&all, 0.6);
    for o in &mut open.transport.as_mut().unwrap().open {
        o.home
            .iter_mut()
            .chain(&mut o.imports)
            .for_each(|x| *x = 1.0);
    }
    assert_eq!(
        base.season(&mut None, &open, rules),
        base.season(&mut None, &closed(&[], 0.6), rules)
    );
}

#[test]
fn closures_last_into_the_next_season() {
    let cfg = config(|_| ());
    let m = model(&cfg).unwrap();
    let e = effect(m, &m.baseline);
    let mut state = ClosureState::new(3);
    let first = e.season(&mut state, 5, 0, &closing(&[(4, 84, 21.0)]), 1.0, None);
    let again = e.season(&mut state, 6, 0, &Triggers::default(), 1.0, None);
    let after = e.season(&mut state, 7, 0, &Triggers::default(), 1.0, None);
    let days = |s: &Season| {
        s.report
            .as_ref()
            .map(|r| (r.closed[0].from, r.closed[0].days_now))
    };
    assert_eq!(days(&first), Some((84.0, 7.0)));
    assert_eq!(days(&again), Some((84.0 - f64::from(SEASON_DAYS), 14.0)));
    assert_eq!(first.report.unwrap().closed[0].days_left(), 14.0);
    assert_eq!(after, Season::default());
    assert!(state.closures.is_empty());
}

#[test]
fn a_game_saved_in_the_middle_of_a_closure_goes_on_the_same() {
    let cfg = connected();
    let off = config(|_| ());
    // Every tenth season both lines to the third state are closed for longer than the season.
    let triggers = |k: usize| {
        if k % 10 == 3 {
            closing(&[(2, 30, 100.0), (3, 30, 100.0), (0, 5, 20.0)])
        } else {
            Triggers::default()
        }
    };
    let long = play_with(&cfg, &projection(&cfg, 7), 0..40, &triggers);
    let loss = |k: usize| {
        let e = long[k].economy2.as_ref().unwrap();
        e.losses.as_ref().map_or(0.0, |l| l.causes()[TRANSPORT])
    };
    assert!((3..40).step_by(10).all(|k| loss(k) > 0.0));
    let report = |k: usize| long[k].economy2.as_ref().unwrap().transport.as_ref();
    assert!(report(3).is_some() && report(4).is_some() && report(6).is_none());
    // Written and read in the middle of the closure.
    let bytes = rmp_serde::to_vec_named(&long[3].state).unwrap();
    let read = rmp_serde::from_slice(&bytes).unwrap();
    assert_eq!(long[3].state, read);
    let rest = play_with(&cfg, &read, 4..40, &triggers);
    for (a, b) in rest.iter().zip(&long[4..]) {
        assert_eq!((&a.state, &a.economy2), (&b.state, &b.economy2));
    }
    // Without the links in the package the triggers do nothing, and nothing of them is in the state or the report.
    let without = play_with(&off, &projection(&off, 7), 0..12, &triggers);
    let calm = play_with(&off, &projection(&off, 7), 0..12, &|_| Triggers::default());
    for (a, b) in without.iter().zip(&calm) {
        assert_eq!((&a.state, &a.economy2), (&b.state, &b.economy2));
        assert!(a.state.economy2.as_ref().unwrap().transport.is_none());
    }
    let named = |r: &TurnResult| {
        let bytes = rmp_serde::to_vec_named(&(&r.state, &r.economy2)).unwrap();
        bytes.windows(9).any(|w| w == b"transport")
    };
    assert!(!without.iter().any(named) && named(&long[3]));
    // A save of a game with the links goes on without them.
    let rest = play_with(&off, &read, 4..8, &triggers);
    assert!(rest[0].state.economy2.as_ref().unwrap().transport.is_none());
}

#[test]
fn the_views_say_what_is_closed_and_hide_uncertain_tonnes() {
    let cfg = connected();
    let m = model(&cfg).unwrap();
    let out = play_with(&cfg, &projection(&cfg, 7), 0..1, &|_| {
        closing(&[(0, 60, 40.0), (3, 0, 5.0)])
    });
    let r = out[0].economy2.as_ref().unwrap();
    let v = m.transport_links(r);
    assert_eq!(v.len(), 5);
    assert_eq!((v[0].from.name, v[0].to.name), ("Westtown", "Midtown"));
    assert!(v[0].is_closed() && !v[3].is_closed() && v[1].closures.is_empty());
    let c = v[0].closures[0];
    assert_eq!((c.days, c.days_now, c.days_left), (40.0, 31.0, 9.0));
    assert!((c.kt.unwrap() - 1500.0 * 31.0 / 365.0).abs() < 1e-9 && c.extra_meur > 0.0);
    // Below the limit no tonnes are shown.
    assert!(v[3].kt_year.is_none() && v[3].closures[0].kt.is_none());
    assert_eq!(v[0].kt_year, Some(1500.0));
    // The freight of the closed link goes over the others.
    let d = m.transport_detours(r);
    assert!(!d.is_empty() && d.iter().all(|d| d.link != 0));
    assert!(
        d.iter()
            .all(|d| d.kt.is_some() == v[d.link].kt_year.is_some())
    );
    let calm = play_with(&cfg, &projection(&cfg, 7), 0..1, &|_| closing(&[]));
    assert!(
        m.transport_detours(calm[0].economy2.as_ref().unwrap())
            .is_empty()
    );
}

/// Saves with six causes (before the imports and the firms) and with eight (before the transport) are read; with nothing lost by
/// transport the bytes are those of eight causes.
#[test]
fn losses_of_older_saves_are_read() {
    let old = |causes: usize| {
        let p: Vec<f64> = (0..causes).map(|k| 1.0 + k as f64).collect();
        #[derive(serde::Serialize)]
        struct Old {
            direct_meur: f64,
            total_meur: f64,
            cells: Vec<(usize, Vec<f64>)>,
            rest: Vec<f64>,
            links: Vec<(usize, usize, f64)>,
            rest_links: f64,
            firms: Vec<(usize, usize, f64)>,
            customers: Vec<(usize, f64)>,
        }
        rmp_serde::to_vec_named(&Old {
            direct_meur: 1.0,
            total_meur: 2.0,
            cells: vec![(4, p.clone())],
            rest: p,
            links: vec![(1, 2, 3.0)],
            rest_links: 0.0,
            firms: Vec::new(),
            customers: Vec::new(),
        })
        .unwrap()
    };
    for causes in [6, 8] {
        let l: Losses = rmp_serde::from_slice(&old(causes)).unwrap();
        for p in [&l.cells[0].1, &l.rest] {
            assert!((0..CAUSES).all(|k| p[k] == if k < causes { 1.0 + k as f64 } else { 0.0 }));
        }
    }
    let l: Losses = rmp_serde::from_slice(&old(8)).unwrap();
    assert_eq!(rmp_serde::to_vec_named(&l).unwrap(), old(8));
    let mut new = l.clone();
    new.rest[TRANSPORT] = 7.0;
    let bytes = rmp_serde::to_vec_named(&new).unwrap();
    assert_eq!(rmp_serde::from_slice::<Losses>(&bytes).unwrap(), new);
    assert!(rmp_serde::from_slice::<Losses>(&old(CAUSES + 1)).is_err());
    assert_eq!(WEEKS, super::closures::WEEKS);
}

#[test]
fn one_snowfall_can_close_several_lines() {
    let closed = |link: u16, cause: Cause, from: f64| ClosedLink {
        link,
        cause,
        from,
        days: 2.0,
        days_now: 2.0,
        kt: 0.0,
        extra_meur: 0.0,
    };
    let mut r = TransportReport::default();
    assert_eq!(r.snowfalls(), (0, 0));
    r.closed = vec![
        closed(4, Cause::AvalancheDanger, 12.0),
        closed(1, Cause::AvalancheDanger, 10.0),
        closed(2, Cause::DebrisFlow, 30.0),
        closed(1, Cause::AvalancheDanger, 40.0),
    ];
    assert_eq!(r.snowfalls(), (2, 2));
}

#[test]
fn snow_on_a_line_costs_time_and_stops_nothing() {
    let cfg = connected();
    let m = model(&cfg).unwrap();
    let e = m.transport.as_ref().unwrap();
    let snow = |speed: f64, stuck: f64| Triggers {
        winter: vec![SnowDay {
            day: 10,
            link: 0,
            hours: 24.0,
            speed,
            capacity: 0.8,
            stuck,
        }],
        ..Triggers::default()
    };
    let season = |t: &Triggers| e.season(&mut ClosureState::new(1), 0, 0, t, 1.0, None);
    let s = season(&snow(0.5, 0.0));
    let r = s.report.as_ref().unwrap();
    assert!(s.carriage.is_none() && r.closed.is_empty() && r.detour_kt == 0.0);
    // 1,500 thousand t a year, one day at half the speed: the time of the way once more.
    let l = &e.transport.graph.links[0];
    let want = 1500.0 / 365.0 * l.time_cost / 1e3;
    assert!((r.delay_meur - want).abs() < 1e-9 && r.extra_meur == r.delay_meur);
    assert!((s.extra.iter().sum::<f64>() - want).abs() < 1e-9);
    let x = r.slowed[0];
    assert_eq!((x.cause, x.speed, x.capacity), (Cause::Snow, 0.5, 0.8));
    assert!((x.days - 1.0).abs() < 1e-9 && (x.extra_meur - want).abs() < 1e-9);
    // The model of the cars says that a line with 80 % of its capacity takes 1.25 times as long: 2.5 times with half the speed.
    let full = |link: usize, share: f64| {
        assert_eq!((link, share), (0, 0.8));
        1.25
    };
    let s = e.season(
        &mut ClosureState::new(1),
        0,
        0,
        &snow(0.5, 0.0),
        1.0,
        Some(&full),
    );
    let r = s.report.unwrap();
    assert!((r.delay_meur - 1.5 * want).abs() < 1e-9 && r.slowed[0].capacity == 0.8);
    // Deep snow over a long way: the line is closed for hours, and the freight waits.
    let s = season(&snow(0.5, 1e6));
    let r = s.report.as_ref().unwrap();
    assert!(s.carriage.is_none() && r.detour_kt == 0.0 && r.closed.len() == 1);
    assert!(r.closed[0].cause == Cause::Snow && r.closed[0].days <= 0.5);
    assert!(r.slowed[0].days < 1.0 && r.closed[0].extra_meur > 0.0);
    // Nothing of a past snowfall stays in the save.
    let mut state = ClosureState::new(1);
    e.season(&mut state, 0, 0, &snow(0.5, 0.0), 1.0, None);
    assert!(state.restrictions.is_empty());
}

#[test]
fn works_cost_the_freight_time_and_nothing_without_the_switch() {
    let cfg = config(|_| ());
    let m = model(&cfg).unwrap();
    let mut e = effect(m, &m.baseline);
    let text = include_str!("../../../../../regions/austria/transport_works.toml");
    let season = |e: &Effect, state: &mut ClosureState| {
        e.season(state, 40, 1, &Triggers::default(), 2.0, None)
    };
    let mut state = ClosureState::new(5);
    assert_eq!(season(&e, &mut state), super::effect::Season::default());
    assert_eq!(state, ClosureState::new(5));
    let mut rules = super::works::parse(&text.replacen("enabled = false", "enabled = true", 1))
        .unwrap()
        .unwrap();
    let any = rules.main_road.clone().or(rules.rail.clone()).unwrap();
    for b in [&mut rules.main_road, &mut rules.other_road, &mut rules.rail] {
        b.get_or_insert_with(|| any.clone()).per_km.value = 0.2;
    }
    e.works = Some(rules);
    let s = season(&e, &mut state);
    let r = s.report.unwrap();
    let sum: f64 = r.works.iter().map(|w| w.extra_meur).sum();
    assert!(!r.works.is_empty() && r.slowed.is_empty() && r.delay_meur == 0.0);
    assert!(r.works_meur > 0.0 && (sum - r.extra_meur - r.transit_meur).abs() < 1e-9);
    // In the size of the table: the payers bear what the report says.
    assert!((s.extra.iter().sum::<f64>() * 2.0 - r.works_meur).abs() < 1e-9);
    assert!(r.works.windows(2).all(|w| w[0].work.meur >= w[1].work.meur));
}
