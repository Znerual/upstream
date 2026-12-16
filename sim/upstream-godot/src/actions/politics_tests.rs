//! Camps, programmes and coalitions in the small synthetic campaign: switch, window, orders, record
//! and the explanations.

use super::tests::campaign;
use super::*;
use upstream_game::modes::{Mode, RunSetup, RunState};
use upstream_game::politics::{self, PoliticsAction, Role, coalition};

/// A campaign to 2007 with camps, in opposition when `lost`.
fn run(lost: bool, setup: RunSetup) -> (Campaign, Game) {
    let (mut c, g) = campaign();
    c.set_run_state(RunState::new(RunSetup {
        end_year: 2007,
        ..setup
    }));
    c.state.next_election_season = c.state.season + 16;
    if lost {
        c.state.opposition_since = Some(c.state.season);
    }
    c.begin_politics();
    c.state.political_capital = 80.0;
    (c, g)
}

#[test]
fn only_runs_with_elections_have_camps() {
    assert!(run(false, RunSetup::default()).0.state.politics.enabled);
    let simple = RunSetup {
        simple_elections: true,
        ..RunSetup::default()
    };
    let (c, _) = run(false, simple);
    assert!(!c.state.politics.enabled && c.politics_view().is_none());
    assert!(c.law_politics("tariff", 1.0, None).is_none());
    let sandbox = RunSetup {
        mode: Mode::Sandbox,
        ..RunSetup::default()
    };
    assert!(!run(false, sandbox).0.state.politics.enabled);
    // No election before the end.
    let (mut c, _) = campaign();
    c.set_run_state(RunState::new(RunSetup {
        end_year: 2007,
        ..RunSetup::default()
    }));
    c.state.next_election_season = 10_000;
    c.begin_politics();
    assert!(!c.state.politics.enabled);
}

#[test]
fn the_window_shows_the_programme_and_takes_orders() {
    let (mut c, mut g) = run(true, RunSetup::default());
    c.state.politics.camps = vec!["country".into()];
    let i = c
        .state
        .policies
        .iter()
        .position(|p| p.id == "fertiliser_limit");
    c.state.policies[i.unwrap()].level = 1.0;
    let mut rng = c.state.clone();
    politics::agenda::write_programme(&c.cfg, &mut rng);
    c.state = rng;
    let v = c.politics_view().unwrap();
    assert_eq!(v.role, Role::Opposition);
    assert_eq!(v.camps.iter().map(|x| x.seats).sum::<u32>(), v.seats);
    let b = v
        .bills
        .iter()
        .find(|b| b.law == "fertiliser_limit")
        .unwrap()
        .clone();
    assert!(b.yours && b.chance > 0.0 && b.when.len() > 6 && !b.text.contains('{'));
    let counter = b.counter.as_ref().unwrap();
    assert!(counter.chance < b.chance && counter.capital > 0.0);
    let campaign = b.campaigns[0].clone();

    let against = PoliticsAction::Counter { bill: b.id };
    c.plan_politics(against.clone()).unwrap();
    let group = campaign.id.clone();
    c.plan_politics(PoliticsAction::Campaign { bill: b.id, group })
        .unwrap();
    let other = v.bills.iter().find(|o| o.id != b.id).unwrap().id;
    let trade = PoliticsAction::Compromise {
        drop: other,
        support: b.id,
    };
    assert!(c.plan_politics(trade).is_err(), "support and fight");
    let after = c.politics_view().unwrap();
    let a = after.bills.iter().find(|x| x.id == b.id).unwrap();
    assert!(a.chance < counter.chance && a.counter.as_ref().unwrap().planned);
    assert!(a.campaigns[0].planned && !a.campaigns[0].done);
    assert_eq!(c.planned_orders(), 2);
    let orders = c.other_orders(&g);
    assert!(
        orders
            .iter()
            .all(|o| o.kind == "politics" && !o.text.contains('{'))
    );
    assert!(c.cancel_order(&mut g, "politics", "1"));
    assert_eq!(c.politics_orders(), [against]);
    c.advance(&mut g).unwrap();
    assert!(c.state.politics.bill(b.id).unwrap().countered);
    assert!(
        c.run()
            .state
            .decisions
            .iter()
            .any(|d| d.kind == "politics" && d.text.starts_with("Motion against"))
    );
    assert!(c.politics_orders().is_empty());
}

#[test]
fn a_law_that_fell_is_in_the_record_and_in_the_explanations() {
    let (mut c, mut g) = run(true, RunSetup::default());
    let mut fell = None;
    for seed in 0..20 {
        c.state.politics.rng = seed;
        c.state.politics.rest.clear();
        c.state.politics.camps = vec!["country".into()];
        let i = c
            .state
            .policies
            .iter()
            .position(|p| p.id == "pumping_quota")
            .unwrap();
        c.state.policies[i].level = 1.0;
        politics::agenda::write_programme(&c.cfg, &mut c.state);
        for b in &mut c.state.politics.bills {
            b.vote_season = c.state.season;
        }
        c.advance(&mut g).unwrap();
        fell = c.fell_against("drought");
        if fell.is_some() {
            break;
        }
    }
    let fell = fell.expect("one of them passes");
    assert!(fell.fresh > 0.9 && !fell.when.is_empty());
    let said = &c.last().unwrap().messages;
    assert!(
        said.iter()
            .any(|m| m.kind == "politics" && m.text.contains("It was a law of yours"))
    );
    assert!(
        c.run()
            .state
            .log
            .iter()
            .any(|l| l.text.contains("It was a law of yours"))
    );
    let v = c.politics_view().unwrap();
    assert!(v.fallen.iter().any(|l| l.text.contains(&fell.law)));
    let ctx = crate::explain::Ctx::new(&c, &g).unwrap();
    let facts = crate::explain::advisors::facts(&ctx);
    assert!(facts["fell_drought"].text.contains(&fell.law));
    // Passed again it explains nothing any more.
    if fell.repealed {
        let i = c
            .state
            .policies
            .iter()
            .position(|p| p.id == "pumping_quota")
            .unwrap();
        c.state.policies[i].level = 1.0;
        assert!(c.fell_against("drought").is_none());
    }
}

#[test]
fn an_offer_is_answered_by_an_order_and_changes_the_price_of_laws() {
    let (mut c, mut g) = run(false, RunSetup::default());
    let mut events = Vec::new();
    coalition::after_election(&c.cfg, &mut c.state, 50.0, 0.5, true, 0.0, &mut events);
    for e in &events {
        assert!(!c.politics_message(e).unwrap().text.contains('{'));
    }
    let v = c.politics_view().unwrap();
    let o = &v.offers[0];
    assert!(!o.promises.is_empty() && o.promises.iter().all(|p| !p.text.contains('{')));
    let price = |c: &Campaign| c.quote_policy("tariff", 2.0, None).unwrap().0;
    let minority = price(&c);
    let camp = o.camp.clone();
    c.plan_politics(PoliticsAction::Accept { camp: camp.clone() })
        .unwrap();
    assert!(price(&c) < minority, "the partner counts at once");
    assert!(c.politics_view().unwrap().offers[0].planned);
    c.advance(&mut g).unwrap();
    assert_eq!(c.state.politics.role, Role::Coalition);
    assert_eq!(c.state.politics.camps, [camp]);
    assert_eq!(c.politics_view().unwrap().promises.len(), o.promises.len());
    // A law against a veto says so before the order.
    if let Some(p) = v.offers[0].promises.iter().find(|p| p.veto) {
        let max = c.cfg.policy(&p.law).unwrap().max;
        assert_eq!(c.law_politics(&p.law, max, None).unwrap().breaks, o.name);
    }
}

/// Programme, pressure, promises and open orders come back from a save, and the run goes on with
/// the same votes.
#[test]
fn a_save_keeps_the_government_and_goes_on_the_same() {
    use super::save_tests::pack;
    for lost in [true, false] {
        let (mut c, mut g) = run(lost, RunSetup::default());
        if lost {
            let bill = c.state.politics.bills[0].id;
            c.plan_politics(PoliticsAction::Counter { bill }).unwrap();
        } else {
            let mut events = Vec::new();
            coalition::after_election(&c.cfg, &mut c.state, 50.0, 0.5, true, 0.0, &mut events);
            let camp = c.state.politics.offers[0].camp.clone();
            c.plan_politics(PoliticsAction::Accept { camp }).unwrap();
        }
        let bytes = pack(&c, &g).encode().unwrap();
        let (_, saved) = crate::save::decode(&bytes).unwrap();
        let (mut c2, mut g2) = campaign();
        saved.restore(&mut c2, &mut g2).unwrap();
        assert_eq!(c2.politics_orders(), c.politics_orders());
        assert_eq!(c2.politics_view(), c.politics_view());
        for _ in 0..20 {
            c.advance(&mut g).unwrap();
            c2.advance(&mut g2).unwrap();
            assert_eq!(c2.state.politics, c.state.politics);
        }
    }
}

/// A save from before the camps has no such field: it goes on with simple elections.
#[test]
fn an_older_state_loads_without_camps() {
    let (c, _) = run(true, RunSetup::default());
    let mut v = serde_json::to_value(&c.state).unwrap();
    v.as_object_mut().unwrap().remove("politics").unwrap();
    let old: CountryState = serde_json::from_value(v).unwrap();
    assert!(!old.politics.enabled && old.in_opposition());
    let mut setup = serde_json::to_value(RunSetup::default()).unwrap();
    setup.as_object_mut().unwrap().remove("simple_elections");
    assert_eq!(
        serde_json::from_value::<RunSetup>(setup).unwrap(),
        RunSetup::default()
    );
}
