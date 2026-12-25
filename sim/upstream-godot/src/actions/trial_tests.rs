//! The preview "with and without a work" on the synthetic basin: it changes nothing in the campaign, both runs differ by the
//! work alone, and what is shown is what the rules make of it.

use super::landscape_tests::{Fixture, campaign_with_package};
use super::preview_tests::sandbox;
use super::save_tests::{pack, transport_package, with_transport};
use super::tests::{campaign_with, campaign_with_fixed_intakes, package};
use super::trial::{Outcome, Place, Quantity, Row, SEASONS, Watch};
use super::*;

const WELLS: Action = Action::Wells {
    unit: 2,
    capacity_m3d: 2000.0,
};

fn played(c: &Campaign, g: &Game, a: &Action, courses: usize) -> Outcome {
    let trial = c.trial(g, a, courses).unwrap();
    trial.play(&Watch::default(), |_| ()).unwrap()
}

fn row(o: &Outcome, quantity: Quantity, place: Place) -> &Row {
    o.rows
        .iter()
        .find(|r| r.quantity == quantity && r.place == place)
        .unwrap()
}

/// A flood record for the river of unit 2: its floods begin below the flows of the synthetic seasons.
fn with_flood_record(c: &mut Campaign) {
    c.flood_stats[2] = Some(upstream_game::summary::FloodFrequency {
        loc: 1.0,
        scale: 0.3,
        shape: 0.0,
    });
}

/// All figures bit for bit.
fn bits(o: &Outcome) -> Vec<(Vec<u64>, Vec<u64>)> {
    let of = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect();
    o.rows
        .iter()
        .map(|r| (of(&r.without), of(&r.with)))
        .collect()
}

#[test]
fn a_trial_leaves_the_campaign_its_save_and_its_future_untouched() {
    let fixture = Fixture::new(
        "trial-untouched",
        &[
            "landcover",
            "wetlands",
            "wetland-potential",
            "quality",
            "irrigation",
        ],
    );
    let make = || {
        let (mut c, mut g) = campaign_with_package(&fixture, 1.5, package(8));
        with_flood_record(&mut c);
        for _ in 0..3 {
            c.advance(&mut g).unwrap();
        }
        // An open plan, which a trial must neither play nor lose.
        c.plan(
            &g,
            Action::Wells {
                unit: 1,
                capacity_m3d: 900.0,
            },
        )
        .unwrap();
        (c, g)
    };
    let (mut a, mut ga) = make();
    let (mut b, mut gb) = make();
    let before = pack(&a, &ga).state().to_vec();
    assert_eq!(
        before,
        pack(&b, &gb).state().to_vec(),
        "the fixture is reproducible"
    );
    let floods = Action::FloodProtection {
        unit: 2,
        persons: 0.0,
    };
    for action in [WELLS, floods] {
        played(&a, &ga, &action, 2);
        assert!(
            before == pack(&a, &ga).state().to_vec(),
            "{}",
            action.label()
        );
    }
    for _ in 0..4 {
        a.advance(&mut ga).unwrap();
        b.advance(&mut gb).unwrap();
    }
    assert!(
        pack(&a, &ga).state().to_vec() == pack(&b, &gb).state().to_vec(),
        "the seasons after a trial are those without one"
    );
}

#[test]
fn both_runs_share_weather_and_chance() {
    let (mut c, mut g) = campaign_with(1.0, true);
    for _ in 0..2 {
        c.advance(&mut g).unwrap();
    }
    let o = played(&c, &g, &WELLS, 2);
    assert_eq!((o.seasons, o.courses), (SEASONS, 2));
    assert!(
        o.rows
            .iter()
            .all(|r| r.without.len() == 2 && r.with.len() == 2)
    );
    assert_eq!(bits(&o), bits(&played(&c, &g, &WELLS, 2)), "reproducible");
    // The run without the work does not depend on the work asked for.
    let other = Action::Reservoir {
        unit: 0,
        capacity_m3: 1.0e6,
    };
    let p = played(&c, &g, &other, 2);
    for r in p.rows.iter().filter(|r| r.place == Place::Country) {
        assert_eq!(r.without, row(&o, r.quantity, r.place).without, "{r:?}");
    }
    // Wells in this basin touch neither floods nor the hazards.
    for q in [Quantity::FloodDamage, Quantity::HazardRepair] {
        let r = row(&o, q, Place::Country);
        assert_eq!(r.without, r.with, "{q:?}");
    }
    // What the work costs is paid out of the fund of the run with it.
    let fund = row(&o, Quantity::Fund, Place::Country);
    assert!(fund.with[0] < fund.without[0], "{fund:?}");
}

#[test]
fn wells_deliver_what_was_missing() {
    let (mut c, mut g) = campaign_with_fixed_intakes(10.0);
    for _ in 0..8 {
        c.advance(&mut g).unwrap();
    }
    let o = played(&c, &g, &WELLS, 1);
    let r = &o.rows[0];
    assert_eq!(
        (r.quantity, r.place, r.purpose),
        (Quantity::Delivered, Place::Here, true)
    );
    assert!(r.with[0] > r.without[0] + 1.0, "{r:?}");
    let missing = row(&o, Quantity::Missing, Place::Here);
    assert!(missing.with[0] < missing.without[0], "{missing:?}");
}

#[test]
fn flood_protection_shows_its_design_flood() {
    let (mut c, mut g) = campaign_with(1.0, true);
    with_flood_record(&mut c);
    c.advance(&mut g).unwrap();
    let action = Action::FloodProtection {
        unit: 2,
        persons: 0.0,
    };
    let f = played(&c, &g, &action, 1)
        .design_flood
        .expect("a design flood");
    assert_eq!(f.years, c.config().rules.flood.design_return_years);
    assert!(
        f.damage_meur[0] > 0.0 && f.damage_meur[1] < f.damage_meur[0],
        "{f:?}"
    );
    assert!(played(&c, &g, &WELLS, 1).design_flood.is_none());
}

#[test]
fn the_borrowed_weather_is_never_that_of_the_seasons_ahead() {
    let (mut c, mut g) = campaign_with(1.0, true);
    for _ in 0..5 {
        c.advance(&mut g).unwrap();
    }
    let now = g.current_date().unwrap();
    let found = g.stretches(SEASONS);
    assert!(!found.is_empty());
    for s in found {
        assert!((s.year - now.year).abs() > 1, "{s:?} at {now:?}");
    }
}

#[test]
fn a_trial_can_be_stopped_and_refuses_what_it_cannot_show() {
    let (mut c, mut g) = campaign_with(1.0, true);
    c.advance(&mut g).unwrap();
    let watch = Watch::default();
    watch.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let trial = c.trial(&g, &WELLS, 1).unwrap();
    assert!(trial.play(&watch, |_| panic!("no result")).is_err());
    let too_small = Action::Reservoir {
        unit: 0,
        capacity_m3: 1.0,
    };
    assert!(c.trial(&g, &too_small, 1).is_err());
}

/// The debrief sets what the preview expected beside the first season of the finished work, by the quantities of its purpose.
#[test]
fn the_debrief_compares_the_preview_with_what_came() {
    let (mut c, mut g) = campaign_with_fixed_intakes(10.0);
    sandbox(&mut c);
    for _ in 0..8 {
        c.advance(&mut g).unwrap();
    }
    let o = played(&c, &g, &WELLS, 3);
    let all = o.predictions(2, |_| true);
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(o.predictions(2, |q| q != Quantity::Missing).len() == 1);
    for p in &all {
        assert_eq!(p.seasons.len(), SEASONS);
        for k in 0..SEASONS {
            assert!(p.p05[k] <= p.p50[k] && p.p50[k] <= p.p95[k], "{p:?}");
        }
    }
    c.plan(&g, WELLS).unwrap();
    c.expect(&WELLS, all);
    for _ in 0..8 {
        c.advance(&mut g).unwrap();
    }
    let d = &c.run().state.decisions[0];
    assert_eq!(
        d.outcomes.len(),
        3 * SEASONS,
        "every season of the first year once: {d:?}"
    );
    let told = d.telling_outcomes();
    assert_eq!(told.len(), 3);
    for o in &d.outcomes {
        let t = told.iter().find(|t| t.label == o.label).unwrap();
        assert!((t.p50 - t.without_p50).abs() >= (o.p50 - o.without_p50).abs());
    }
    let first = &d.outcomes[0];
    assert_eq!(first.label, "Water delivered");
    assert_eq!(
        format!("{} {}", first.season, first.year),
        d.in_effect,
        "the first season in effect"
    );
    // The wells work: closer to what was expected with them than without.
    assert!(
        (first.actual - first.p50).abs() < (first.actual - first.without_p50).abs(),
        "{first:?}"
    );
}

/// With the days and the chance that really come the copy plays what the game plays, bit for bit.
#[test]
fn a_copy_with_the_same_weather_plays_the_same_seasons() {
    let fixture = Fixture::new(
        "trial-same",
        &[
            "landcover",
            "wetlands",
            "quality",
            "irrigation",
            "boundaries",
            "glaciers",
        ],
    );
    let (mut c, mut g) = campaign_with_package(&fixture, 1.5, package(8));
    for _ in 0..5 {
        c.advance(&mut g).unwrap();
    }
    let now = g.current_date().unwrap();
    let own = crate::game::fork::Stretch {
        first: g.package().dates.iter().position(|d| *d == now).unwrap(),
        year: now.year,
    };
    for quality in [true, false] {
        let parts = crate::game::fork::Parts {
            quality,
            natural: false,
        };
        let (mut a, mut ga) = (c.clone(), g.fork(own, SEASONS, parts).unwrap());
        a.trial = true;
        let (mut b, mut gb) = (c.clone(), g.fork(own, SEASONS, parts).unwrap().copy());
        b.trial = true;
        for _ in 0..SEASONS {
            let x = a.advance(&mut ga).unwrap();
            let y = b.advance(&mut gb).unwrap();
            assert_eq!(
                x.report.daily_unit_outflow_m3s,
                y.report.daily_unit_outflow_m3s
            );
        }
        if quality {
            let (mut real, mut game) = campaign_with_package(&fixture, 1.5, package(8));
            for _ in 0..5 {
                real.advance(&mut game).unwrap();
            }
            for _ in 0..SEASONS {
                real.advance(&mut game).unwrap();
            }
            assert_eq!(
                upstream_sim::snapshot::debug_hash(&real.state),
                upstream_sim::snapshot::debug_hash(&a.state),
                "society, money and chance"
            );
            let (x, y) = (real.last().unwrap(), a.last().unwrap());
            assert_eq!(
                x.report.daily_unit_outflow_m3s,
                y.report.daily_unit_outflow_m3s
            );
            assert_eq!(x.supply.delivered_m3(), y.supply.delivered_m3());
            assert_eq!(x.report.unit_nitrate_n_mg_l, y.report.unit_nitrate_n_mg_l);
        }
    }
}

/// The same with a climate: borrowed days are warmed from their year to that of the game, which for the own days is no warming,
/// in a December too (it counts to the winter of the next year).
#[test]
fn a_copy_in_a_climate_warms_its_own_days_by_nothing() {
    let (mut c, mut g) = super::preview_tests::climate_sandbox(None);
    for _ in 0..2 {
        c.advance(&mut g).unwrap();
    }
    let now = g.current_date().unwrap();
    let own = crate::game::fork::Stretch {
        first: g.package().dates.iter().position(|d| *d == now).unwrap(),
        year: now.year,
    };
    let parts = crate::game::fork::Parts {
        quality: true,
        natural: false,
    };
    let (mut a, mut ga) = (c.clone(), g.fork(own, SEASONS, parts).unwrap());
    a.trial = true;
    for _ in 0..SEASONS {
        let x = a.advance(&mut ga).unwrap().clone();
        let y = c.advance(&mut g).unwrap();
        assert_eq!(
            x.report.daily_unit_outflow_m3s, y.report.daily_unit_outflow_m3s,
            "{:?}",
            y.season
        );
        assert_eq!(
            upstream_sim::snapshot::debug_hash(&a.state),
            upstream_sim::snapshot::debug_hash(&c.state)
        );
    }
}

#[test]
fn little_memory_changes_the_order_not_the_result() {
    let (mut c, mut g) = campaign_with_fixed_intakes(10.0);
    c.advance(&mut g).unwrap();
    let play = |free| {
        let t = c.trial(&g, &WELLS, 3).unwrap().with_memory(free);
        t.play(&Watch::default(), |_| ()).unwrap()
    };
    assert_eq!(play(0), play(u64::MAX));
}

/// With the transport links on: a preview is reproducible, leaves the save and the seasons after it alone, and its copies carry
/// the closed roads, but not the durations that the campaign will draw.
#[test]
fn a_trial_carries_the_closed_roads_and_not_the_luck_of_the_next_ones() {
    use upstream_game::economy2::transport::closures::ClosureState;
    let package = transport_package("trial-transport");
    let closed = |c: &Campaign| -> ClosureState {
        let e = c.state.economy2.as_ref().expect("the economic model runs");
        e.transport.clone().expect("the links are in the game")
    };
    let make = || {
        let (mut c, mut g) = with_transport(&package);
        // Up to a season that ends with the road closed.
        while c.state.season < 12 {
            c.advance(&mut g).unwrap();
            if !closed(&c).closures.is_empty() {
                return (c, g);
            }
        }
        panic!("no flood closed the road");
    };
    let (mut a, mut ga) = make();
    let (mut b, mut gb) = make();
    let before = pack(&a, &ga).state().to_vec();
    assert!(
        before == pack(&b, &gb).state().to_vec(),
        "the fixture is reproducible"
    );
    let o = played(&a, &ga, &WELLS, 2);
    assert_eq!(bits(&o), bits(&played(&a, &ga, &WELLS, 2)), "reproducible");
    assert!(before == pack(&a, &ga).state().to_vec(), "the save");

    // The seasons that really come, played by the campaign, by a copy with its chance and by copies with that of a trial.
    let now = ga.current_date().unwrap();
    let dates = &ga.package().dates;
    let own = crate::game::fork::Stretch {
        first: dates.iter().position(|d| *d == now).unwrap(),
        year: now.year,
    };
    let parts = crate::game::fork::Parts {
        quality: true,
        natural: false,
    };
    let copy = |seed: Option<u64>| {
        let (mut c, mut g) = (a.clone(), ga.fork(own, SEASONS, parts).unwrap());
        c.trial = true;
        if let Some(s) = seed {
            c.reseed(s);
        }
        assert_eq!(closed(&c).closures, closed(&a).closures, "what is closed");
        let mut seen = Vec::new();
        for _ in 0..SEASONS {
            c.advance(&mut g).unwrap();
            seen.push(closed(&c).closures);
        }
        seen
    };
    let (same, trial) = (copy(None), copy(Some(7)));
    assert_eq!(trial, copy(Some(7)), "reproducible");
    let mut real = Vec::new();
    for _ in 0..SEASONS {
        a.advance(&mut ga).unwrap();
        b.advance(&mut gb).unwrap();
        real.push(closed(&a).closures);
    }
    assert_eq!(same, real, "nothing is lost in the copying");
    assert_ne!(trial, real, "the luck of the campaign");
    assert!(
        pack(&a, &ga).state() == pack(&b, &gb).state(),
        "the seasons after a trial are those without one"
    );
    std::fs::remove_dir_all(&package).unwrap();
}
