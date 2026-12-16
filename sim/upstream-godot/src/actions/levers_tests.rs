//! The levers beside building and law making: enforcement, removal of works, diplomacy,
//! desalination, and the list of orders with its records (`enforcement.rs`, `removal.rs`,
//! `diplomacy.rs`, `desalination.rs`, `orders.rs`).

use upstream_game::{data::TreatyKind, diplomacy::DiplomacyAction};
use upstream_sim::observe::stations::Location;

use super::diplomacy::Known;
use super::tests::{WATER_USE, campaign, demand, package, regions};
use super::*;
use crate::package::{Owners, Saline};

/// Campaign on the four-unit package after `change`, with works that take at most two seasons.
fn campaign_on(growth: f64, change: impl FnOnce(&mut crate::package::Package)) -> (Campaign, Game) {
    let mut cfg = Config::load(&regions().join("common"), &regions().join("austria")).unwrap();
    for p in &mut cfg.projects {
        p.build_seasons = p.build_seasons.min(2);
    }
    let params =
        ActionParams::from_toml(include_str!("../../../../regions/common/actions.toml")).unwrap();
    let mut p = package(8);
    change(&mut p);
    let centroids = vec![(0.0, 0.0), (6.0, 0.0), (0.0, 8.0), (3.0, 4.0)];
    // The intakes stay as they are, so growing demand runs into their capacity.
    let water_use = WATER_USE.replace("follow_demand = true", "follow_demand = false");
    Campaign::new(p, cfg, params, demand(growth), &water_use, centroids, 11).unwrap()
}

/// Unit 0 belongs to a neighbour with rivers both ways; its river enters the player's unit 3,
/// which drains out of the map.
fn with_neighbour() -> (Campaign, Game, String) {
    let cfg = Config::load(&regions().join("common"), &regions().join("austria")).unwrap();
    let id = cfg
        .country
        .neighbour
        .iter()
        .find(|n| n.dependency == upstream_game::data::Dependency::Shared)
        .unwrap()
        .id
        .clone();
    let owner = id.clone();
    let (c, mut g) = campaign_on(1.0, move |p| {
        p.owners = Some(Owners {
            country: ["XXX", "YYY", "YYY", "YYY"].map(String::from).to_vec(),
            neighbour: vec![Some(owner), None, None, None],
        });
    });
    g.attach_natural_reference();
    (c, g, id)
}

fn seasons(c: &mut Campaign, g: &mut Game, n: usize) {
    for _ in 0..n {
        c.advance(g).unwrap();
    }
}

fn uid_of(c: &Campaign, project: &str) -> u32 {
    c.state()
        .projects
        .iter()
        .find(|p| p.def == project)
        .unwrap()
        .uid
}

#[test]
fn enforcement_is_quoted_ordered_and_moves_compliance_and_cost() {
    let (mut c, mut g) = campaign();
    c.state.next_election_season = 10_000;
    assert!(
        c.quote_enforcement("env_flow", 0.9).is_err(),
        "not in force"
    );
    assert!(c.quote_enforcement("tariff", 0.9).is_err(), "a price");
    c.plan_policy("env_flow", 0.3, None).unwrap();
    seasons(&mut c, &mut g, 4);
    let (now, then) = c.quote_enforcement("env_flow", 1.0).unwrap();
    assert!(then.compliance > now.compliance && then.cost_meur_year > now.cost_meur_year);
    assert_ne!(then.effect, now.effect);
    c.plan_enforcement("env_flow", 0.6).unwrap();
    c.plan_enforcement("env_flow", 1.0).unwrap();
    assert_eq!(c.planned_enforcement("env_flow"), Some(1.0));
    // The law and its enforcement are separate orders.
    assert!(!c.policy_views().iter().any(|p| p.planned));
    c.plan_policy("env_flow", 0.2, None).unwrap();
    assert!(c.unplan_policy("env_flow"));
    assert_eq!(c.planned_orders(), 1);
    let flow = c.inputs().law.env_flow;
    seasons(&mut c, &mut g, 2);
    assert_eq!(c.state().policy("env_flow").unwrap().enforcement, 1.0);
    let (after, _) = c.quote_enforcement("env_flow", 1.0).unwrap();
    assert!((after.compliance - then.compliance).abs() < 1e-9);
    assert_ne!(
        format!("{:?}", c.inputs().law.env_flow),
        format!("{flow:?}")
    );
    // The level in force takes the order back.
    c.plan_enforcement("env_flow", 0.5).unwrap();
    c.plan_enforcement("env_flow", 1.0).unwrap();
    assert_eq!(c.planned_orders(), 0);
    assert!(
        c.run()
            .state
            .decisions
            .iter()
            .any(|d| d.kind == "enforcement" && !d.in_effect.is_empty())
    );
}

#[test]
fn a_removed_reservoir_and_removed_wells_leave_the_basin() {
    let (mut c, mut g) = campaign();
    let base = g.basin().water.as_ref().unwrap().sources[c.model.aquifer_source[0]].capacity_m3d;
    for a in [
        Action::Reservoir {
            unit: 1,
            capacity_m3: 5.0e5,
        },
        Action::Wells {
            unit: 0,
            capacity_m3d: 2000.0,
        },
    ] {
        c.plan(&g, a).unwrap();
    }
    seasons(&mut c, &mut g, 4);
    assert!(g.basin().river.waterbodies[1].is_some());
    let wells = |c: &Campaign, g: &Game| {
        g.basin().water.as_ref().unwrap().sources[c.model.aquifer_source[0]].capacity_m3d
    };
    assert!(wells(&c, &g) > base + 1500.0);
    let cost = c.last().unwrap().turn.budget.project_opex;
    let (dam, well) = (uid_of(&c, "reservoir"), uid_of(&c, "well"));
    let q = c.removal_quote(&g, dam).unwrap();
    assert!(!q.building && q.running_meur_year > 0.0 && q.spent_meur > 0.0);
    assert!(
        q.consequences[0].contains("storage"),
        "{:?}",
        q.consequences
    );
    c.plan_removal(&g, dam).unwrap();
    c.plan_removal(&g, dam).unwrap();
    c.plan_removal(&g, well).unwrap();
    assert_eq!(c.planned_removals().len(), 2);
    assert!(c.projects().iter().all(|p| p.leaving));
    assert!(c.unplan_removal(well));
    c.plan_removal(&g, well).unwrap();
    // The order is carried out when the season ends; the next season runs without the works.
    seasons(&mut c, &mut g, 1);
    assert!(c.projects().is_empty());
    seasons(&mut c, &mut g, 1);
    assert!(g.basin().river.waterbodies[1].is_none());
    assert!((wells(&c, &g) - base).abs() < 1e-6 * base);
    assert!(c.last().unwrap().turn.budget.project_opex < cost);
    let removed = c.run().state.decisions.iter();
    assert_eq!(removed.filter(|d| d.kind == "removal").count(), 2);
    assert!(c.removal_quote(&g, dam).is_err());
}

#[test]
fn construction_can_be_stopped_and_changed_land_cannot_be_undone() {
    let (mut c, mut g) = campaign();
    for p in &mut c.cfg.projects {
        p.build_seasons = 4;
    }
    c.plan(
        &g,
        Action::Wells {
            unit: 0,
            capacity_m3d: 2000.0,
        },
    )
    .unwrap();
    seasons(&mut c, &mut g, 2);
    let uid = uid_of(&c, "well");
    let q = c.removal_quote(&g, uid).unwrap();
    assert!(q.building && q.saved_meur > 0.0 && q.running_meur_year == 0.0);
    c.plan_removal(&g, uid).unwrap();
    seasons(&mut c, &mut g, 1);
    assert!(c.projects().is_empty());
    assert!(
        c.last()
            .unwrap()
            .messages
            .iter()
            .any(|m| m.text.starts_with("Construction stopped"))
    );
    // A finished change of the land stays: the wells of unit 1 stand in for one.
    c.plan(
        &g,
        Action::Wells {
            unit: 1,
            capacity_m3d: 500.0,
        },
    )
    .unwrap();
    seasons(&mut c, &mut g, 6);
    let uid = uid_of(&c, "well");
    c.meta.get_mut(&uid).unwrap().action = Action::LandUse {
        unit: 0,
        targets: vec![("forest".into(), 0.5)],
        units: 1.0,
    };
    assert!(c.removal_quote(&g, uid).unwrap_err().contains("for good"));
}

#[test]
fn treaties_are_offered_where_they_act() {
    // Without a foreign unit no river crosses the border: only the health checks remain.
    let (c, g) = campaign();
    for n in c.diplomacy_views(&g) {
        assert!(n.offers.iter().all(|o| o.id == "health_checks"), "{n:?}");
        assert!(n.not_here.iter().any(|(_, why)| why.contains("no river")));
    }
    let (mut c, g, id) = with_neighbour();
    let v = c.diplomacy_views(&g);
    let n = v.iter().find(|n| n.id == id).unwrap();
    let ids: Vec<&str> = n.offers.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(
        ids,
        ["min_flow", "data_partial", "data_full", "health_checks"]
    );
    assert!(n.not_here.iter().any(|(name, _)| name.contains("dam")));
    for o in &n.offers {
        let sum: f64 = o.reasons.iter().map(|r| r.1).sum();
        let mut st = c.state().clone();
        let nb = c.config().neighbour(&id).unwrap().clone();
        let t = c.config().treaty(&o.id).unwrap().clone();
        let u = upstream_game::diplomacy::proposal_utility(c.config(), &st, &nb, &t, 0.0);
        assert!((sum - u).abs() < 1e-9);
        // The chance shown is the share of accepted proposals.
        let mut yes = 0;
        for _ in 0..4000 {
            let r = upstream_game::diplomacy::propose(c.config(), &mut st, &id, &o.id, 0.0);
            yes += usize::from(r.is_ok_and(|p| p.accepted));
            st.treaties.clear();
            st.neighbours.clone_from(&c.state().neighbours);
        }
        let share = yes as f64 / 4000.0;
        assert!(
            (share - o.chance).abs() < 0.04,
            "{} {share} {}",
            o.id,
            o.chance
        );
    }
    // A payment of the same season raises the chance.
    let chance = |c: &Campaign| c.quote_treaty(&g, &id, "min_flow", 0.0).unwrap().reasons;
    let before = chance(&c);
    c.plan_diplomacy(
        &g,
        DiplomacyAction::SidePayment {
            neighbour: id.clone(),
            meur: 50.0,
        },
    )
    .unwrap();
    assert_ne!(before, chance(&c));
    assert!(c.payment_effect(&id, 50.0) > 0.0);
}

#[test]
fn shared_data_opens_a_gauge_at_the_border_until_the_treaty_ends() {
    let (mut c, mut g, id) = with_neighbour();
    let n = c.state.neighbours.iter_mut().find(|n| n.id == id).unwrap();
    (n.relation, n.trust) = (100.0, 100.0);
    c.plan_diplomacy(
        &g,
        DiplomacyAction::Propose {
            neighbour: id.clone(),
            treaty: "data_partial".into(),
            side_payment_meur: 1.0,
        },
    )
    .unwrap();
    let shared = |g: &Game| {
        g.knowledge
            .network
            .open()
            .filter(|s| s.shared && s.location == Location::Unit(0))
            .count()
    };
    let width = c.shared_outlook(g.package());
    seasons(&mut c, &mut g, 2);
    let view = |c: &Campaign, g: &Game| {
        let v = c.diplomacy_views(g);
        v.into_iter().find(|n| n.id == id).unwrap()
    };
    let v = view(&c, &g);
    assert_eq!(v.treaties.len(), 1, "{v:?}");
    assert_eq!(v.treaties[0].neighbour, Known::NoDuty);
    assert_eq!(shared(&g), 1);
    assert!(c.shared_outlook(g.package()) < width);
    let records = c.run().state.decisions.clone();
    let treaty = records.iter().find(|d| d.kind == "treaty").unwrap();
    assert!(treaty.text.starts_with("Treaty signed"), "{}", treaty.text);
    c.plan_diplomacy(
        &g,
        DiplomacyAction::Withdraw {
            neighbour: id.clone(),
            treaty: "data_partial".into(),
        },
    )
    .unwrap();
    assert!(view(&c, &g).treaties[0].leaving);
    let trust = view(&c, &g).trust;
    seasons(&mut c, &mut g, 2);
    assert!(view(&c, &g).treaties.is_empty());
    assert!(view(&c, &g).trust < trust);
    assert_eq!(shared(&g), 0);
}

/// A neighbour that cheats: the player learns it only with a gauge or shared data, and nothing in
/// the view hints at it before.
#[test]
fn a_breach_is_told_only_where_it_can_be_seen() {
    let (mut c, mut g, id) = with_neighbour();
    let t = c.cfg.treaty("min_flow").unwrap().clone();
    assert_eq!(t.kind, TreatyKind::MinBorderFlow);
    let i = c
        .cfg
        .country
        .neighbour
        .iter()
        .position(|n| n.id == id)
        .unwrap();
    c.cfg.country.neighbour[i].diversion_max = 0.6;
    let n = c.state.neighbours.iter_mut().find(|n| n.id == id).unwrap();
    (n.relation, n.trust) = (100.0, 100.0);
    c.plan_diplomacy(
        &g,
        DiplomacyAction::Propose {
            neighbour: id.clone(),
            treaty: "min_flow".into(),
            side_payment_meur: 0.0,
        },
    )
    .unwrap();
    seasons(&mut c, &mut g, 1);
    let hostile = |c: &mut Campaign| {
        let n = c.state.neighbours.iter_mut().find(|n| n.id == id).unwrap();
        (n.relation, n.trust) = (-100.0, 0.0);
    };
    for _ in 0..4 {
        hostile(&mut c);
        seasons(&mut c, &mut g, 1);
    }
    let view = |c: &Campaign, g: &Game| {
        let v = c.diplomacy_views(g);
        v.into_iter().find(|n| n.id == id).unwrap()
    };
    assert!(
        c.state.treaties[0].neighbour_violating,
        "{:?}",
        c.last().unwrap().turn.compliance
    );
    let v = view(&c, &g);
    assert_eq!(v.treaties[0].neighbour, Known::Unknown);
    assert!(v.treaties[0].to_know.contains("gauge"));
    assert!(!v.breach_known);
    let told = |c: &Campaign| {
        c.last()
            .unwrap()
            .messages
            .iter()
            .any(|m| m.kind == "diplomacy" && m.text.contains("breaks"))
    };
    assert!(!told(&c));
    // A gauge of the player where the river enters.
    let net = &mut g.knowledge.network;
    net.add("stream_gauge", Location::Unit(3), None).unwrap();
    hostile(&mut c);
    seasons(&mut c, &mut g, 1);
    let v = view(&c, &g);
    assert!(
        matches!(v.treaties[0].neighbour, Known::Breaks(s) if s > 0.05),
        "{v:?}"
    );
    assert!(v.breach_known && told(&c));
    hostile(&mut c);
    seasons(&mut c, &mut g, 1);
    assert!(!told(&c), "a standing breach is told once");
}

#[test]
fn every_order_is_listed_cancelled_recorded_and_saved() {
    let (mut c, mut g, id) = with_neighbour();
    c.state.next_election_season = 10_000;
    c.plan(
        &g,
        Action::Wells {
            unit: 1,
            capacity_m3d: 500.0,
        },
    )
    .unwrap();
    c.plan_policy("env_flow", 0.3, None).unwrap();
    seasons(&mut c, &mut g, 4);
    let uid = uid_of(&c, "well");
    let fill = |c: &mut Campaign, g: &Game| {
        c.plan_policy("tariff", 1.2, None).unwrap();
        c.plan_enforcement("env_flow", 0.9).unwrap();
        c.plan_research(g, "rain_gauges").unwrap();
        c.plan_removal(g, uid).unwrap();
        c.plan_maintenance_level(0.8);
        c.plan_diplomacy(
            g,
            DiplomacyAction::Complaint {
                neighbour: id.clone(),
            },
        )
        .unwrap();
        c.plan_diplomacy(
            g,
            DiplomacyAction::SidePayment {
                neighbour: id.clone(),
                meur: 2.0,
            },
        )
        .unwrap();
    };
    fill(&mut c, &g);
    let orders = c.other_orders(&g);
    assert_eq!(orders.len(), 7);
    assert_eq!(c.planned_orders(), 7);
    assert!(orders.iter().all(|o| !o.text.is_empty()));
    assert!(
        matches!(
            c.planned_diplomacy()[0],
            DiplomacyAction::SidePayment { .. }
        ),
        "payments first"
    );
    for o in orders.iter().rev() {
        assert!(c.cancel_order(&mut g, o.kind, &o.key), "{o:?}");
    }
    assert_eq!(c.planned_orders(), 0);
    assert!(!c.cancel_order(&mut g, "diplomacy", "0"));
    fill(&mut c, &g);

    let bytes = super::save_tests::pack(&c, &g).encode().unwrap();
    let (_, saved) = crate::save::decode(&bytes).unwrap();
    let (mut c2, mut g2, _) = with_neighbour();
    saved.restore(&mut c2, &mut g2).unwrap();
    assert_eq!(c2.other_orders(&g2), c.other_orders(&g));
    // In opposition the administration keeps these levers; a law becomes a motion.
    c2.state.opposition_since = Some(c2.state.season);
    assert!(c2.other_orders(&g2)[0].text.starts_with("Motion"));
    for (c, g) in [(&mut c, &mut g), (&mut c2, &mut g2)] {
        seasons(c, g, 1);
        let kinds: Vec<&str> = c
            .run()
            .state
            .decisions
            .iter()
            .map(|d| d.kind.as_str())
            .collect();
        for k in [
            "enforcement",
            "research",
            "removal",
            "maintenance",
            "complaint",
            "payment",
        ] {
            assert!(kinds.contains(&k), "{k} in {kinds:?}");
        }
        assert_eq!(c.state().policy("env_flow").unwrap().enforcement, 0.9);
        assert!(c.projects().is_empty());
        assert_eq!(c.planned_orders(), 0);
    }
}

#[test]
fn desalination_needs_salt_water_and_fills_a_shortage() {
    let plant = |unit| Action::Desalination {
        unit,
        capacity_m3d: 3000.0,
    };
    let (c, g) = campaign();
    assert!(!c.desalination_possible(&g));
    assert!(c.quote(&g, &plant(2)).unwrap_err().contains("sea water"));
    let coast = |p: &mut crate::package::Package| {
        p.saline = vec![None, None, Some(Saline::Sea), None];
    };
    // Three times the people within four years: the intakes run short.
    let (mut c, mut g) = campaign_on(3.0, coast);
    let (mut dry, mut gd) = campaign_on(3.0, coast);
    c.state.next_election_season = 10_000;
    dry.state.next_election_season = 10_000;
    assert!(c.desalination_possible(&g));
    assert!(c.quote(&g, &plant(0)).is_err());
    let q = c.quote(&g, &plant(2)).unwrap();
    assert!(q.effect.contains("sea water"), "{}", q.effect);
    // 1,500 EUR per m3/day.
    assert!((q.capex_meur - 4.5).abs() < 1e-9);
    c.plan(&g, plant(2)).unwrap();
    let mut gained = 0.0;
    for _ in 0..16 {
        // Without the plant the taps may run dry and the run ends.
        if c.advance(&mut g).is_err() || dry.advance(&mut gd).is_err() {
            break;
        }
        let of = |c: &Campaign| {
            let l = c.last().unwrap().supply.unit(2).unwrap().clone();
            l.delivered_m3
        };
        gained += of(&c) - of(&dry);
    }
    assert!(gained > 0.0, "{gained}");
    // Removed, the source gives nothing.
    let uid = uid_of(&c, "desalination");
    c.state.status = GameStatus::Running;
    c.plan_removal(&g, uid).unwrap();
    seasons(&mut c, &mut g, 2);
    let left: f64 = g
        .basin()
        .water
        .as_ref()
        .unwrap()
        .sources
        .iter()
        .filter(|s| {
            matches!(
                s.kind,
                upstream_sim::water_use::allocate::SourceKind::Desalination(_)
            )
        })
        .map(|s| s.capacity_m3d)
        .sum();
    assert_eq!(left, 0.0);
}

/// Flow and pollution at the borders of a country package (`UPSTREAM_DATA`) over `UPSTREAM_SEASONS`
/// seasons, printed per neighbour: without treaties, with hostile neighbours, and with flow,
/// pollution and data treaties with everyone.
#[test]
#[ignore = "needs a country package with foreign units"]
fn treaties_act_on_the_borders_of_a_country() {
    let Ok(dir) = std::env::var("UPSTREAM_DATA") else {
        return;
    };
    let n: usize = std::env::var("UPSTREAM_SEASONS").map_or(12, |v| v.parse().unwrap());
    // Per neighbour: flow in, natural in, flow out, natural out, pollution in and out, lowest ratios.
    let play = |relation: f64, treaties: &[&str]| -> BTreeMap<String, [f64; 8]> {
        let (mut c, mut g) =
            Campaign::load(std::path::Path::new(&dir), &regions(), "austria", 1).unwrap();
        c.state.next_election_season = 10_000;
        for nb in c.state.neighbours.clone() {
            for t in treaties {
                let def = c.cfg.treaty(t).unwrap();
                c.state.treaties.push(upstream_game::state::TreatyInstance {
                    def: def.id.clone(),
                    neighbour: nb.id.clone(),
                    signed_season: 0,
                    threshold: def.threshold,
                    expires_season: 1000,
                    neighbour_violating: false,
                    neighbour_known: false,
                });
            }
        }
        let mut out: BTreeMap<String, [f64; 8]> = BTreeMap::new();
        for s in 0..n {
            for nb in &mut c.state.neighbours {
                nb.relation = relation;
            }
            // The rules hand the behaviour to the next season: start from the relation set here.
            c.inputs = upstream_game::policy::sim_inputs(&c.cfg, &c.state);
            c.advance(&mut g).unwrap();
            let report = &c.last().unwrap().report;
            for o in c.border_observations(&g, report) {
                let e = out.entry(o.neighbour.clone()).or_insert([
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    f64::MAX,
                    f64::MAX,
                ]);
                if s * 2 >= n {
                    let half = (n - n / 2) as f64;
                    for (e, v) in e.iter_mut().zip([
                        o.flow_in_m3s,
                        o.natural_in_m3s,
                        o.flow_out_m3s,
                        o.natural_out_m3s,
                        o.pollution_in,
                        o.pollution_out,
                    ]) {
                        *e += v / half;
                    }
                }
                if o.natural_in_m3s > 0.0 {
                    e[6] = e[6].min(o.flow_in_m3s / o.natural_in_m3s);
                }
                if o.natural_out_m3s > 0.0 {
                    e[7] = e[7].min(o.flow_out_m3s / o.natural_out_m3s);
                }
            }
        }
        for (id, v) in &out {
            let v = v.map(|x| if x == f64::MAX { f64::NAN } else { x });
            println!("{relation:>5} {treaties:?} {id:<14} {v:8.3?}");
        }
        println!("outlook factor {:.3}", c.shared_outlook(g.package()));
        out
    };
    let plain = play(30.0, &[]);
    let hostile = play(-100.0, &[]);
    let bound = play(30.0, &["min_flow", "pollution_limit", "data_full"]);
    let cfg = Config::load(&regions().join("common"), &regions().join("austria")).unwrap();
    for (id, p) in &plain {
        // A neighbour downstream owes nothing.
        let owes =
            cfg.neighbour(id).unwrap().dependency != upstream_game::data::Dependency::Downstream;
        if p[1] > 0.0 && owes {
            assert!(
                hostile[id][0] < p[0],
                "{id}: a hostile neighbour holds water back"
            );
            assert!(bound[id][4] < p[4], "{id}: a pollution limit acts");
        }
    }
}
