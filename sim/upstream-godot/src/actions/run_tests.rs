//! Modes in a small synthetic campaign (record 2000 to 2007): start in another year, end of a
//! campaign, free play and sandbox levers.

use super::tests::{campaign, package, regions};
use super::*;
use crate::calendar::Date;
use crate::start::StartAt;
use upstream_game::modes::{Mode, ModeTables, Phase, RunSetup, RunState, SandboxLevers};

fn run_to(c: &mut Campaign, mode: Mode, end_year: i32, levers: SandboxLevers) {
    c.set_run_state(RunState::new(RunSetup {
        mode,
        end_year,
        levers,
        ..RunSetup::default()
    }));
}

#[test]
fn a_start_year_moves_the_campaign_and_keeps_the_record() {
    let mut p = package(8);
    let days = p.dates.len();
    p.set_start(StartAt {
        year: 2005,
        lead_years: 3,
    })
    .unwrap();
    assert_eq!(p.first_day(), Some(Date::new(2002, 1, 1)));
    assert_eq!(p.campaign_start(), Some(Date::new(2005, 3, 1)));
    assert_eq!(p.dates.len(), days);
    let late = StartAt {
        year: 2031,
        lead_years: 3,
    };
    assert!(p.set_start(late).unwrap_err().contains("2000 to 2007"));
}

#[test]
fn a_campaign_completes_and_goes_on_only_as_free_play() {
    let (mut c, mut g) = campaign();
    run_to(&mut c, Mode::Campaign, 2000, SandboxLevers::default());
    c.state.next_election_season = 10_000;
    assert!(c.continue_free_play(&mut g).is_err());
    // Spring, summer, autumn 2000.
    for _ in 0..3 {
        c.advance(&mut g).unwrap();
    }
    assert_eq!(c.state().status, GameStatus::Completed);
    assert_eq!(c.run().state.phase, Phase::Ended);
    assert!(c.advance(&mut g).is_err(), "a completed run stops");
    c.continue_free_play(&mut g).unwrap();
    c.advance(&mut g).unwrap();
    assert_eq!(c.run().state.phase, Phase::FreePlay);
    assert_eq!(
        c.run().state.end.as_ref().unwrap().year,
        2000,
        "the end and its score stay as they were"
    );
}

#[test]
fn sandbox_levers_are_bounded_and_work_only_in_the_sandbox() {
    let wild = SandboxLevers {
        demand_factor: 1.0e6,
        free_money: true,
        free_capital: true,
        ..SandboxLevers::default()
    };
    let (mut c, mut g) = campaign();
    run_to(&mut c, Mode::Campaign, 2005, SandboxLevers::default());
    assert!(!c.set_levers(&mut g, &wild));
    run_to(&mut c, Mode::Sandbox, 2005, SandboxLevers::default());
    assert!(c.set_levers(&mut g, &wild));
    let max = c.run().tables.rules.sandbox.demand_max;
    assert!((c.run().state.setup.levers.demand_factor - max).abs() < 1e-12);
    c.state.debt_meur = 500.0;
    c.advance(&mut g).unwrap();
    assert!(
        c.state().debt_meur <= 0.0,
        "free money leaves no debt: {}",
        c.state().debt_meur
    );
    assert!(!c.run().state.scored());
}

#[test]
fn the_shipped_scenarios_are_valid() {
    let t = ModeTables::load(&regions().join("common"), &regions().join("austria")).unwrap();
    assert!((4..=6).contains(&t.scenarios.len()));
    for s in &t.scenarios {
        assert!(!s.source.is_empty(), "{} cites no source", s.id);
        assert!(s.start_year < s.end_year);
    }
}

#[test]
fn in_opposition_orders_are_motions_and_the_record_says_what_became_of_them() {
    let (mut c, mut g) = campaign();
    run_to(&mut c, Mode::Campaign, 2007, SandboxLevers::default());
    c.state.next_election_season = 10_000;
    assert!(c.quote_motion("fertiliser_limit", 1.0, None).is_none());
    c.state.political_capital = 100.0;
    let law = c.quote_policy("fertiliser_limit", 1.0, None).unwrap().0;
    c.state.opposition_since = Some(0);
    let (mut adopted, mut down) = (0, 0);
    for _ in 0..24 {
        c.state.political_capital = 100.0;
        let i = c
            .state
            .policies
            .iter()
            .position(|p| p.id == "fertiliser_limit")
            .unwrap();
        c.state.policies[i].level = 0.0;
        c.state.policies[i].pending = None;
        let m = c
            .quote_motion("fertiliser_limit", 1.0, None)
            .unwrap()
            .unwrap();
        assert!(m.capital < law && m.probability > 0.0 && m.level < 1.0);
        c.plan_policy("fertiliser_limit", 1.0, None).unwrap();
        c.advance(&mut g).unwrap();
        let d = c.run().state.decisions.last().unwrap();
        let passed = c.state.policies[i].pending.is_some();
        assert_eq!(d.kind, if passed { "law" } else { "motion" });
        assert_eq!(d.text.starts_with("Motion adopted"), passed, "{}", d.text);
        if passed {
            adopted += 1;
        } else {
            down += 1;
        }
        assert!(c.run().state.samples.last().unwrap().in_opposition);
        let said = &c.last().unwrap().messages;
        assert!(said.iter().any(|m| m.text.contains("The government")));
    }
    assert!(adopted > 0 && down > 0, "{adopted} adopted, {down} not");
}
