use super::agenda::*;
use super::coalition::*;
use super::*;
use crate::data::test_config;
use crate::summary::SeasonSummary;
use crate::turn::{BillText, Decisions, Event, PolicyAction, resolve_turn};

fn tables(cfg: &Config) -> &PoliticsTables {
    cfg.politics.as_ref().unwrap()
}

/// A country in `year` with the approval of every group at `approval`, camps switched on.
fn country(year: i32, approval: f64) -> (Config, CountryState) {
    let cfg = test_config();
    let mut st = CountryState::new(&cfg, 1);
    st.season = (year - st.start_year) as u32 * 4;
    st.next_election_season = st.season + 16;
    for (id, share) in cfg.group_shares(f64::from(year)) {
        st.groups.iter_mut().find(|g| g.id == id).unwrap().share = share;
    }
    for g in &mut st.groups {
        g.approval = approval;
    }
    st.political_capital = 100.0;
    start(&cfg, &mut st, 7);
    (cfg, st)
}

/// The same country after a defeat, governed by `camps` (empty: by those the seats give).
fn beaten(year: i32, camps: &[&str]) -> (Config, CountryState) {
    let (cfg, mut st) = country(year, 50.0);
    let mut events = Vec::new();
    crate::opposition::leave_office(&cfg, &mut st);
    after_election(&cfg, &mut st, 50.0, 0.9, false, 10.0, &mut events);
    assert!(matches!(
        events[0],
        Event::Government {
            role: Role::Opposition,
            ..
        }
    ));
    if !camps.is_empty() {
        st.politics.camps = camps.iter().map(ToString::to_string).collect();
        write_programme(&cfg, &mut st);
    }
    st.political_capital = 60.0;
    (cfg, st)
}

fn set_law(st: &mut CountryState, id: &str, level: f64) {
    st.policies.iter_mut().find(|p| p.id == id).unwrap().level = level;
}

fn level(st: &CountryState, id: &str) -> f64 {
    st.policy(id).unwrap().level
}

#[test]
fn seats_add_up_and_follow_the_groups() {
    let cfg = test_config();
    let t = tables(&cfg);
    for year in [1950, 1985, 2020, 2100] {
        let (_, st) = country(year, 50.0);
        for day in [0.0, 30.0, 45.0, 60.0, 100.0] {
            let s = seats(&cfg, t, &st, day);
            assert_eq!(s.iter().map(|x| x.1).sum::<u32>(), t.parliament.seats);
        }
    }
    let of = |year, id: &str| country(year, 50.0).1.politics.seats_of(id);
    assert!(
        of(1950, "country") > 2 * of(2020, "country"),
        "the farmers leave"
    );
    assert!(of(2020, "town") > of(1950, "town"));
    assert_eq!(of(1950, "river"), 0, "no camp without its group");
    assert!(of(2020, "river") > 0);
    // A group that is content with the player votes less for its own camp.
    let (_, mut st) = country(2020, 50.0);
    let before = seats(&cfg, t, &st, 45.0);
    st.groups
        .iter_mut()
        .find(|g| g.id == "industry")
        .unwrap()
        .approval = 90.0;
    let after = seats(&cfg, t, &st, 45.0);
    let at = |v: &[(String, u32)], id: &str| v.iter().find(|s| s.0 == id).unwrap().1;
    assert!(at(&after, "industry") < at(&before, "industry"));
    assert_eq!(
        at(&after, PLAYER),
        at(&before, PLAYER),
        "own votes follow the result alone"
    );
}

/// The seats come from the draw of the election: every won election gives more votes than every
/// lost one, and the share at the chance itself is the share that just wins.
#[test]
fn the_vote_share_agrees_with_the_election() {
    let cfg = test_config();
    let t = tables(&cfg);
    let e = &cfg.rules.election;
    for approval in [30.0, 45.0, 57.0, 70.0] {
        let p = 1.0 / (1.0 + (-(approval - e.centre) / e.spread).exp());
        for k in 1..200 {
            let u = f64::from(k) / 200.0;
            let share = own_share(&cfg, t, day_approval(&cfg, approval, u));
            if (u - p).abs() > 1e-9 {
                assert_eq!(
                    u < p,
                    share > t.parliament.win_share,
                    "{approval} {u} {share}"
                );
            }
        }
    }
}

/// The same seed gives the same elections with and without the camps while nothing else differs.
#[test]
fn the_camps_do_not_change_the_draws_of_the_elections() {
    let cfg = test_config();
    for seed in 0..20 {
        let play = |camps: bool| {
            let mut st = CountryState::new(&cfg, seed);
            if camps {
                start(&cfg, &mut st, seed);
            }
            let mut first = None;
            for _ in 0..16 {
                let s = SeasonSummary::calm(7.0e6);
                let r = resolve_turn(&cfg, &st, &s, &Decisions::default());
                st = r.state;
                first = first.or(r.events.iter().find_map(|e| match e {
                    Event::Election {
                        won, probability, ..
                    } => Some((*won, *probability)),
                    _ => None,
                }));
            }
            first.unwrap()
        };
        assert_eq!(play(true), play(false), "seed {seed}");
    }
}

#[test]
fn the_start_is_the_grand_coalition_without_conditions() {
    let (_, st) = country(1950, 52.0);
    assert_eq!(st.politics.role, Role::Coalition);
    assert_eq!(st.politics.camps, vec!["country"]);
    assert!(st.politics.promises.is_empty() && st.politics.offers.is_empty());
    assert!(!st.in_opposition());
    // Even with a majority of the votes: it governs until 1966.
    assert_eq!(country(1950, 90.0).1.politics.role, Role::Coalition);
    assert_eq!(country(1990, 90.0).1.politics.role, Role::Alone);
    // A defeat in that time always comes with the offer of a place in the government.
    let (cfg, mut st) = country(1954, 30.0);
    after_election(&cfg, &mut st, 30.0, 0.9, false, 0.0, &mut Vec::new());
    assert!(st.politics.offers.iter().any(|o| o.junior));
    let (cfg, mut st) = country(1990, 30.0);
    after_election(&cfg, &mut st, 30.0, 0.9, false, 0.0, &mut Vec::new());
    assert!(
        st.politics.offers.is_empty(),
        "a clear defeat brings no offer"
    );
}

#[test]
fn a_programme_is_short_dated_and_wanted_by_its_camps() {
    for year in [1954, 1970, 1990, 2010, 2060] {
        let (cfg, mut st) = beaten(year, &[]);
        for law in ["fertiliser_limit", "residual_flow", "pumping_quota"] {
            set_law(&mut st, law, 1.0);
        }
        write_programme(&cfg, &mut st);
        let p = &st.politics;
        assert!((1..=4).contains(&p.bills.len()), "{year}: {:?}", p.bills);
        for b in &p.bills {
            assert!(b.vote_season >= st.season + 4 && b.vote_season < st.next_election_season);
            let def = cfg.policy(&b.law).unwrap();
            for id in &p.camps {
                let camp = tables(&cfg).camp(id).unwrap();
                let now = (
                    level(&st, &b.law),
                    st.policy(&b.law).unwrap().choice.as_deref(),
                );
                let s = camp_support(&cfg, &st, camp, def, now, (b.level, b.choice.as_deref()));
                if b.kind.cuts() {
                    assert!(s >= 0.0, "{year}: {id} wants {} but it is to be cut", b.law);
                } else {
                    assert!(s >= -tables(&cfg).agenda.tolerance, "{year} {id} {}", b.law);
                }
            }
        }
        let laws: std::collections::BTreeSet<&str> =
            p.bills.iter().map(|b| b.law.as_str()).collect();
        assert_eq!(laws.len(), p.bills.len(), "one bill per law");
    }
}

#[test]
fn camps_cut_the_laws_their_groups_oppose_and_spare_the_others() {
    let (cfg, mut st) = beaten(2010, &["country"]);
    set_law(&mut st, "fertiliser_limit", 1.0);
    set_law(&mut st, "irrigation_programme", 0.5);
    write_programme(&cfg, &mut st);
    let cut = |st: &CountryState, law: &str| {
        st.politics
            .bills
            .iter()
            .any(|b| b.law == law && b.kind.cuts())
    };
    assert!(cut(&st, "fertiliser_limit"));
    assert!(!cut(&st, "irrigation_programme"));
    st.politics.camps = vec!["river".into()];
    write_programme(&cfg, &mut st);
    assert!(!cut(&st, "fertiliser_limit"));
    // With a partner that wants the law nobody touches it.
    st.politics.camps = vec!["country".into(), "river".into()];
    write_programme(&cfg, &mut st);
    assert!(!cut(&st, "fertiliser_limit"));
}

#[test]
fn votes_change_the_law_once_and_then_leave_it_alone() {
    let (cfg, base) = beaten(2010, &["country"]);
    let (mut fell, mut stood) = (0, 0);
    for seed in 0..40 {
        let mut st = base.clone();
        st.politics.rng = seed;
        set_law(&mut st, "fertiliser_limit", 1.0);
        write_programme(&cfg, &mut st);
        let b = st
            .politics
            .bills
            .iter()
            .find(|b| b.law == "fertiliser_limit")
            .unwrap()
            .clone();
        st.season = b.vote_season;
        let mut events = Vec::new();
        votes(&cfg, &mut st, &mut events);
        let passed = events.iter().any(|e| {
            matches!(e, Event::GovernmentBill { bill: BillText { law, .. }, passed: true, yours: true, .. } if law == "fertiliser_limit")
        });
        let now = decided(st.policy("fertiliser_limit").unwrap()).0;
        assert_eq!(passed, now < 1.0);
        assert_eq!(
            passed,
            st.politics
                .fallen
                .iter()
                .any(|f| f.law == "fertiliser_limit")
        );
        if passed {
            fell += 1
        } else {
            stood += 1
        }
        // Neither this government nor the next one takes it up again for years.
        for camps in [vec!["country".to_string()], vec!["river".to_string()]] {
            st.politics.camps = camps;
            write_programme(&cfg, &mut st);
            assert!(
                !st.politics
                    .bills
                    .iter()
                    .any(|b| b.law == "fertiliser_limit")
            );
        }
    }
    assert!(fell > 15 && stood > 3, "{fell} fell, {stood} stood");
}

#[test]
fn the_player_can_turn_a_bill() {
    let (cfg, mut st) = beaten(2010, &["country"]);
    set_law(&mut st, "fertiliser_limit", 1.0);
    write_programme(&cfg, &mut st);
    let b = st
        .politics
        .bills
        .iter()
        .find(|b| b.law == "fertiliser_limit")
        .unwrap()
        .clone();
    let p0 = chance(&cfg, &st, &b);
    let capital = st.political_capital;
    counter(&cfg, &mut st, b.id).unwrap();
    let p1 = chance(&cfg, &st, st.politics.bill(b.id).unwrap());
    assert!(counter(&cfg, &mut st, b.id).is_err(), "once");
    let groups = losers(&cfg, &st, &b);
    assert!(groups.iter().any(|g| g.0 == "environmentalists"));
    assert!(
        campaign(&cfg, &mut st, b.id, "farmers").is_err(),
        "the farmers gain"
    );
    campaign(&cfg, &mut st, b.id, "environmentalists").unwrap();
    let p2 = chance(&cfg, &st, st.politics.bill(b.id).unwrap());
    assert!(p0 > p1 && p1 > p2 && p2 > 0.02, "{p0} {p1} {p2}");
    assert!(st.political_capital < capital);
    st.political_capital = 0.0;
    assert!(campaign(&cfg, &mut st, b.id, "households").is_err());
}

#[test]
fn a_compromise_saves_one_law_for_the_votes_on_another() {
    let (cfg, mut base) = beaten(2010, &["country", "industry"]);
    set_law(&mut base, "fertiliser_limit", 1.0);
    set_law(&mut base, "residual_flow", 1.0);
    base.debt_meur = -1.0e5;
    write_programme(&cfg, &mut base);
    let bills = base.politics.bills.clone();
    assert!(bills.len() >= 2, "{bills:?}");
    let (a, b) = (bills[0].clone(), bills[1].clone());
    let (mut yes, mut no) = (0, 0);
    for seed in 0..40 {
        let mut st = base.clone();
        st.politics.rng = seed;
        assert!(compromise(&cfg, &mut st, a.id, a.id).is_err());
        let Event::Compromise {
            accepted,
            probability,
            ..
        } = compromise(&cfg, &mut st, a.id, b.id).unwrap()
        else {
            panic!()
        };
        assert!((0.05..0.95).contains(&probability));
        if accepted {
            yes += 1;
            assert!(st.politics.bill(a.id).is_none());
            assert_eq!(chance(&cfg, &st, st.politics.bill(b.id).unwrap()), 1.0);
            assert!(counter(&cfg, &mut st, b.id).is_err(), "the word holds");
        } else {
            no += 1;
            assert!(compromise(&cfg, &mut st, a.id, b.id).is_err(), "asked once");
        }
    }
    assert!(yes > 5 && no > 5, "{yes} {no}");
}

/// What is shown is what is drawn: over many draws the shares of accepted compromises and passed
/// bills are the chances named before.
#[test]
fn the_chances_shown_are_the_shares_drawn() {
    let (cfg, mut base) = beaten(2010, &["country", "industry"]);
    set_law(&mut base, "fertiliser_limit", 1.0);
    set_law(&mut base, "residual_flow", 1.0);
    base.debt_meur = -1.0e5;
    write_programme(&cfg, &mut base);
    let (a, b) = (
        base.politics.bills[0].clone(),
        base.politics.bills[1].clone(),
    );
    let trade = compromise_chance(&cfg, &base, &a, &b);
    let vote = chance(&cfg, &base, &a);
    let n = 4000;
    let (mut accepted, mut passed) = (0, 0);
    let mut seed = base.politics.rng;
    for _ in 0..n {
        let mut st = base.clone();
        st.politics.rng = seed;
        if let Event::Compromise { accepted: true, .. } =
            compromise(&cfg, &mut st, a.id, b.id).unwrap()
        {
            accepted += 1;
        }
        let mut st = base.clone();
        st.politics.rng = seed;
        st.politics.bills.truncate(1);
        st.season = a.vote_season;
        let mut events = Vec::new();
        votes(&cfg, &mut st, &mut events);
        if matches!(events[0], Event::GovernmentBill { passed: true, .. }) {
            passed += 1;
        }
        seed = st.politics.rng;
    }
    for (count, p) in [(accepted, trade), (passed, vote)] {
        let share = f64::from(count) / f64::from(n);
        assert!((share - p).abs() < 0.03, "drawn {share}, shown {p}");
    }
}

#[test]
fn events_change_the_programme_once_per_term() {
    let (cfg, mut st) = beaten(2010, &["country"]);
    set_law(&mut st, "pumping_quota", 1.0);
    write_programme(&cfg, &mut st);
    assert!(
        st.politics
            .bills
            .iter()
            .any(|b| b.law == "pumping_quota" && b.kind.cuts())
    );
    let drought = Trouble {
        drought: true,
        ..Trouble::default()
    };
    let mut events = Vec::new();
    react(&cfg, &mut st, drought, &mut events);
    assert!(
        matches!(&events[0], Event::ProgrammeChanged { withdrawn: true, reason, .. } if reason == "drought")
    );
    assert!(!st.politics.bills.iter().any(|b| b.law == "pumping_quota"));
    react(&cfg, &mut st, drought, &mut events);
    assert_eq!(events.len(), 1, "once per term");
    // An outbreak brings the hygiene law into the programme with a date.
    react(
        &cfg,
        &mut st,
        Trouble {
            outbreak: true,
            ..Trouble::default()
        },
        &mut events,
    );
    let b = st
        .politics
        .bills
        .iter()
        .find(|b| b.reason == "outbreak")
        .unwrap();
    assert_eq!(
        (b.law.as_str(), b.vote_season),
        ("public_health", st.season + 2)
    );
    assert!(st.politics.bills.len() <= 4);
}

#[test]
fn a_won_election_without_a_majority_brings_offers_with_conditions() {
    for year in [1958, 1975, 1995, 2030] {
        let (cfg, mut st) = country(year, 50.0);
        let mut events = Vec::new();
        after_election(&cfg, &mut st, 50.0, 0.5, true, 0.0, &mut events);
        assert_eq!(st.politics.role, Role::Minority);
        assert!(!st.politics.offers.is_empty(), "{year}");
        for o in &st.politics.offers {
            let demands = o.promises.iter().filter(|p| !p.veto).count();
            let vetoes = o.promises.iter().filter(|p| p.veto).count();
            assert!(o.seats >= 51);
            assert!(demands <= 2 && (1..=2).contains(&vetoes), "{year} {o:?}");
        }
        let first = st.politics.offers[0].camp.clone();
        accept(&cfg, &mut st, &first).unwrap();
        assert_eq!(st.politics.role, Role::Coalition);
        assert!(
            accept(&cfg, &mut st, &first).is_err(),
            "the offers are gone"
        );
    }
    // With a majority nobody asks for anything.
    let (cfg, mut st) = country(1995, 80.0);
    after_election(&cfg, &mut st, 80.0, 0.5, true, 0.0, &mut Vec::new());
    assert_eq!(st.politics.role, Role::Alone);
}

fn coalition_with(promise: Promise) -> (Config, CountryState) {
    let (cfg, mut st) = country(1995, 50.0);
    st.politics.role = Role::Coalition;
    st.politics.camps = vec![promise.camp.clone()];
    st.politics.promises = vec![promise];
    (cfg, st)
}

#[test]
fn a_kept_promise_is_cheap_and_pays_a_broken_one_costs() {
    let demand = Promise {
        camp: "river".into(),
        law: "fertiliser_limit".into(),
        level: 0.4,
        deadline: 100_000,
        ..Promise::default()
    };
    let (cfg, st) = coalition_with(demand.clone());
    let def = cfg.policy("fertiliser_limit").unwrap();
    let cost = |st: &CountryState| crate::policy::enact_capital_cost(&cfg, st, def, 0.4, None);
    let mut free = st.clone();
    free.politics.promises.clear();
    assert!((cost(&st) - 0.5 * cost(&free)).abs() < 1e-9);
    free.politics.role = Role::Minority;
    assert!(cost(&free) > 2.9 * cost(&st));
    let d = Decisions {
        policies: vec![PolicyAction::Enact {
            id: "fertiliser_limit".into(),
            level: 0.4,
            choice: None,
        }],
        ..Decisions::default()
    };
    let s = SeasonSummary::calm(7.0e6);
    let r = resolve_turn(&cfg, &st, &s, &d);
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::PromiseKept { .. }))
    );
    assert_eq!(r.state.politics.role, Role::Coalition);
    // Out of time.
    let late = Promise {
        deadline: st.season,
        ..demand
    };
    let (cfg, st) = coalition_with(late);
    let (mut left, mut stayed) = (0, 0);
    for seed in 0..40 {
        let mut st = st.clone();
        st.politics.rng = seed;
        let r = resolve_turn(&cfg, &st, &s, &Decisions::default());
        assert!(
            r.events
                .iter()
                .any(|e| matches!(e, Event::PromiseBroken { .. }))
        );
        assert!(r.state.political_capital < st.political_capital);
        let env = |s: &CountryState| s.group("environmentalists").unwrap().approval;
        let calm = resolve_turn(&cfg, &free, &s, &Decisions::default());
        assert!(env(&r.state) < env(&calm.state) - 3.0);
        if r.state.politics.role == Role::Minority {
            left += 1;
            assert_eq!(
                r.state.next_election_season,
                r.state.season + 2,
                "early election"
            );
        } else {
            stayed += 1;
        }
    }
    assert!(left > 8 && stayed > 8, "{left} {stayed}");
}

#[test]
fn a_vetoed_law_breaks_the_promise() {
    let (cfg, st) = coalition_with(Promise {
        camp: "country".into(),
        veto: true,
        law: "fertiliser_limit".into(),
        ..Promise::default()
    });
    assert_eq!(breaks(&cfg, &st, "fertiliser_limit", 0.3), Some(0));
    assert_eq!(breaks(&cfg, &st, "env_flow", 0.3), None);
    let mut strict = st.clone();
    set_law(&mut strict, "fertiliser_limit", 0.8);
    assert_eq!(
        breaks(&cfg, &strict, "fertiliser_limit", 0.3),
        None,
        "weaker is no breach"
    );
    let d = Decisions {
        policies: vec![PolicyAction::Enact {
            id: "fertiliser_limit".into(),
            level: 0.3,
            choice: None,
        }],
        ..Decisions::default()
    };
    let r = resolve_turn(&cfg, &st, &SeasonSummary::calm(7.0e6), &d);
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::PromiseBroken { .. }))
    );
}

#[test]
fn a_junior_partner_passes_only_the_laws_of_its_field() {
    let (cfg, mut st) = country(1995, 50.0);
    crate::opposition::leave_office(&cfg, &mut st);
    let mut events = Vec::new();
    after_election(&cfg, &mut st, 46.0, 0.6, false, 50.0, &mut events);
    let offer = st
        .politics
        .offers
        .iter()
        .find(|o| o.junior)
        .expect("a narrow defeat")
        .clone();
    let poor = st.political_capital;
    accept(&cfg, &mut st, &offer.camp).unwrap();
    assert!(!st.in_opposition() && st.political_capital > poor);
    assert!(!by_motion(&cfg, &st, "env_flow") && by_motion(&cfg, &st, "fertiliser_limit"));
    let field = &tables(&cfg).junior.field;
    assert!(st.politics.bills.iter().all(|b| !field.contains(&b.law)));
    for b in st.politics.bills.clone() {
        assert!(counter(&cfg, &mut st, b.id).is_err());
    }
    let gain = crate::opposition::capital_gain_factor(&cfg, &st);
    assert!(gain > cfg.rules.opposition.capital_gain_factor && gain < 1.0);
    // The next defeat ends it, the next victory too.
    for seed in 0..60 {
        let mut s = st.clone();
        s.rng = seed;
        s.next_election_season = s.season + 1;
        let r = resolve_turn(&cfg, &s, &SeasonSummary::calm(7.0e6), &Decisions::default()).state;
        assert_eq!(r.in_opposition(), r.politics.role == Role::Opposition);
        assert_ne!(r.politics.role, Role::Junior);
    }
}

/// Decades of play with a scripted player and random seeds keep every rule of the module.
#[test]
fn a_century_keeps_the_rules() {
    let cfg = test_config();
    let t = tables(&cfg);
    let mut roles = std::collections::BTreeSet::new();
    let (mut repealed, mut elections) = (0, 0);
    for seed in 0..12 {
        let mut st = CountryState::new(&cfg, seed);
        start(&cfg, &mut st, seed);
        let mut last: std::collections::BTreeMap<String, u32> = Default::default();
        for i in 0..600u32 {
            let mut s = SeasonSummary::calm(7.0e6);
            s.ecology_index = 0.45;
            s.health.relative_risk = if i % 37 < 4 { 1.8 } else { 1.1 };
            let mut d = Decisions {
                politics: auto::orders(&cfg, &st),
                ..Decisions::default()
            };
            if let Some(p) = auto::promised_law(&cfg, &st) {
                d.policies.push(if p.kind == BillKind::Repeal {
                    PolicyAction::Repeal { id: p.law }
                } else {
                    PolicyAction::Enact {
                        id: p.law,
                        level: p.level,
                        choice: p.choice,
                    }
                });
            } else if i % 5 == 0 {
                let law = ["residual_flow", "fertiliser_limit", "env_flow"][(i / 5) as usize % 3];
                let level = 0.8 * cfg.policy(law).unwrap().max;
                if level_of(&st, law) < level && !auto::vetoed(&st, law) {
                    d.policies.push(PolicyAction::Enact {
                        id: law.into(),
                        level,
                        choice: None,
                    });
                }
            }
            let r = resolve_turn(&cfg, &st, &s, &d);
            for e in &r.events {
                match e {
                    Event::GovernmentBill {
                        bill, passed: true, ..
                    } => {
                        if let Some(before) = last.insert(bill.law.clone(), st.season) {
                            assert!(
                                st.season >= before + t.agenda.rest_passed,
                                "{} oscillates",
                                bill.law
                            );
                        }
                        repealed += u32::from(bill.kind == BillKind::Repeal);
                    }
                    Event::Election { .. } => elections += 1,
                    Event::Rejected { action, reason } if action == "politics" => {
                        panic!("season {i}: {reason}")
                    }
                    _ => {}
                }
                let ctx = crate::policy_text::TextContext::new(&cfg, 1.0e5);
                if let Some(m) = text::message(&cfg, &ctx, e) {
                    assert!(!m.contains('{') && !m.is_empty(), "{m}");
                }
            }
            st = r.state;
            let p = &st.politics;
            assert_eq!(p.role == Role::Opposition, st.in_opposition());
            assert!(p.bills.len() <= t.agenda.items_max);
            assert_eq!(p.seats.iter().map(|x| x.1).sum::<u32>(), t.parliament.seats);
            roles.insert(format!("{:?}", p.role));
        }
        assert!(st.politics.history.len() > 5);
    }
    assert_eq!(roles.len(), 5, "every form of government occurs: {roles:?}");
    assert!(
        repealed > 5,
        "{repealed} laws repealed in {elections} elections"
    );
}

fn level_of(st: &CountryState, id: &str) -> f64 {
    decided(st.policy(id).unwrap()).0
}

#[test]
fn simple_elections_know_no_camps() {
    let cfg = test_config();
    let mut st = CountryState::new(&cfg, 3);
    for _ in 0..200 {
        let r = resolve_turn(
            &cfg,
            &st,
            &SeasonSummary::calm(7.0e6),
            &Decisions::default(),
        );
        st = r.state;
        assert_eq!(st.politics, Politics::default());
    }
}
