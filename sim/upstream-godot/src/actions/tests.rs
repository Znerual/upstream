use super::*;
use crate::calendar::Date;
use crate::package::Package;
use crate::water::{DemandRow, DemandTable};
use upstream_sim::{
    basin::{AquiferParams, BasinParams, UnitGeometry},
    groundwater::Link,
    karst::KarstParams,
    land::Params,
    river::Reach,
};

pub(super) const WATER_USE: &str = include_str!("../../../../regions/austria/water_use.toml");

pub(super) fn regions() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions")
}

/// Four units (three headwaters and the outlet), eight years from 2000.
pub(super) fn package(years: i32) -> Package {
    let reaches = vec![
        Reach {
            downstream: Some(3),
            area_km2: 12.0,
            length_km: 4.0,
        },
        Reach {
            downstream: Some(3),
            area_km2: 8.0,
            length_km: 3.0,
        },
        Reach {
            downstream: Some(3),
            area_km2: 6.0,
            length_km: 3.0,
        },
        Reach {
            downstream: None,
            area_km2: 5.0,
            length_km: 2.0,
        },
    ];
    let geometry = [
        (900.0, 700.0),
        (850.0, 650.0),
        (800.0, 640.0),
        (700.0, 600.0),
    ]
    .into_iter()
    .map(|(m, o)| UnitGeometry {
        mean_elevation_m: m,
        outlet_elevation_m: o,
    })
    .collect();
    let links = (0..3)
        .map(|a| Link {
            a,
            b: 3,
            width_m: 3000.0,
            distance_m: 4000.0,
        })
        .collect();
    let (mut dates, mut forcing, mut obs) = (Vec::new(), Vec::new(), Vec::new());
    let mut date = Date::new(2000, 1, 1);
    let end = Date::new(2000 + years, 1, 1);
    let mut k = 0usize;
    while date < end {
        let phase = f64::from(date.day_of_year()) / 365.0 * std::f64::consts::TAU;
        let t = 8.0 - 12.0 * phase.cos();
        for u in 0..4usize {
            forcing.push(if (k + u).is_multiple_of(3) { 9.0 } else { 0.0 });
            forcing.push((t - 4.0 - u as f64) as f32);
            forcing.push((t + 4.0 - u as f64) as f32);
            forcing.push(0.9);
            forcing.push((14.0 - 10.0 * phase.cos()) as f32);
            forcing.push(2.0);
        }
        obs.push(1.5);
        dates.push(date);
        date = date.next_day();
        k += 1;
    }
    Package {
        reaches,
        geometry,
        links,
        outlet: 3,
        params: BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        },
        aquifer: Some(AquiferParams {
            conductivity_ms: 1e-4,
            specific_yield: 0.05,
            thickness_m: 50.0,
            drain_time_days: 60.0,
        }),
        karst: Some(KarstParams::default()),
        dates,
        forcing,
        elevation_m: vec![900.0, 850.0, 800.0, 700.0],
        latitude_deg: vec![47.6, 47.8, 47.7, 48.0],
        karst_share: vec![0.6, 0.3, 0.0, 0.0],
        percolation: None,
        precipitation_factor: None,
        height_bands: None,
        observed_m3s: obs,
        zones: None,
        owners: None,
        saline: Vec::new(),
        velocity_reference_km2: None,
        channel_routing_km2: None,
        local_store: false,
        local_store_exponent: 0.0,
        aquifer_pattern: None,
        pet_co2_rise: None,
        start: None,
        sites: Default::default(),
    }
}

pub(super) fn row(pop: f64) -> DemandRow {
    DemandRow {
        population: pop,
        connected_population: 0.9 * pop,
        household_public: 0.12 * pop,
        household_peak: 0.14 * pop,
        household_self: 0.01 * pop,
        service: 0.03 * pop,
        industry_public: 0.02 * pop,
        agriculture_public: 0.003 * pop,
        industry_self: 0.0,
        livestock: 0.0,
        network_loss: 0.025 * pop,
        household_consumptive: 0.14,
    }
}

/// Demand grows tenfold between 2000 and 2004 so that the start capacity runs out.
pub(super) fn demand(growth: f64) -> DemandTable {
    let a: Vec<DemandRow> = [300.0, 200.0, 5000.0, 100.0].map(row).to_vec();
    let b: Vec<DemandRow> = [300.0, 200.0, 5000.0, 100.0]
        .map(|p| row(p * growth))
        .to_vec();
    DemandTable::from_years(vec![(2000, a), (2004, b)]).unwrap()
}

pub(crate) fn campaign_with(growth: f64, fast_projects: bool) -> (Campaign, Game) {
    campaign_with_water_use(growth, fast_projects, WATER_USE)
}

/// [`campaign_with`] with the intakes fixed at the start (the municipal works do not follow the
/// demand), so that growing demand runs into the intake capacity.
pub(crate) fn campaign_with_fixed_intakes(growth: f64) -> (Campaign, Game) {
    let fixed = WATER_USE.replace("follow_demand = true", "follow_demand = false");
    assert_ne!(
        fixed, WATER_USE,
        "the water-use table switches the municipal works on"
    );
    campaign_with_water_use(growth, true, &fixed)
}

fn campaign_with_water_use(growth: f64, fast_projects: bool, water_use: &str) -> (Campaign, Game) {
    let mut cfg = Config::load(&regions().join("common"), &regions().join("austria")).unwrap();
    if fast_projects {
        for p in &mut cfg.projects {
            p.build_seasons = p.build_seasons.min(2);
        }
    }
    let params =
        ActionParams::from_toml(include_str!("../../../../regions/common/actions.toml")).unwrap();
    let centroids = vec![(0.0, 0.0), (6.0, 0.0), (0.0, 8.0), (3.0, 4.0)];
    Campaign::new(
        package(8),
        cfg,
        params,
        demand(growth),
        water_use,
        centroids,
        11,
    )
    .unwrap()
}

pub(super) fn campaign() -> (Campaign, Game) {
    campaign_with(1.0, true)
}

#[test]
fn campaign_starts_with_the_largest_unit_as_capital() {
    let (c, g) = campaign();
    assert_eq!(c.capital_unit(), 2);
    assert_eq!(c.units(), 4);
    assert!(g.basin().water.is_some());
    assert!(c.mean_outflow_m3s(3) > c.mean_outflow_m3s(0));
}

#[test]
fn reservoir_placement_is_validated_with_reasons() {
    let (mut c, g) = campaign();
    let ok = Action::Reservoir {
        unit: 0,
        capacity_m3: 1.0e6,
    };
    let q = c.quote(&g, &ok).unwrap();
    // 3 EUR per m3 of storage, 1 Mm3.
    assert!((q.capex_meur - 3.0).abs() < 1e-9, "{}", q.capex_meur);
    assert!(q.build_seasons >= 1);
    assert!(q.running_meur_year > 0.0);
    // Too small, too large, wrong unit, too little water.
    for (action, needle) in [
        (
            Action::Reservoir {
                unit: 0,
                capacity_m3: 1.0e3,
            },
            "capacity must be",
        ),
        (
            Action::Reservoir {
                unit: 9,
                capacity_m3: 1.0e6,
            },
            "does not exist",
        ),
        (
            Action::Reservoir {
                unit: 0,
                capacity_m3: 4.0e7,
            },
            "too little water",
        ),
    ] {
        let err = c.quote(&g, &action).unwrap_err();
        assert!(err.contains(needle), "{err}");
    }
    // A lake that covers too much of a small unit.
    let big = Action::Reservoir {
        unit: 3,
        capacity_m3: 2.5e7,
    };
    assert!(c.quote(&g, &big).is_err());
    // A second reservoir in the same unit is refused once one is queued.
    c.plan(&g, ok.clone()).unwrap();
    assert!(c.quote(&g, &ok).unwrap_err().contains("already"));
}

#[test]
fn wells_and_pipelines_are_limited_and_priced_by_the_project_table() {
    let (mut c, g) = campaign();
    let w = Action::Wells {
        unit: 0,
        capacity_m3d: 4000.0,
    };
    let q = c.quote(&g, &w).unwrap();
    assert!((q.capex_meur - 0.4).abs() < 1e-9);
    let too_many = Action::Wells {
        unit: 0,
        capacity_m3d: 1.0e6,
    };
    assert!(c.quote(&g, &too_many).unwrap_err().contains("limited"));

    let p = Action::Pipeline {
        from: 3,
        to: 2,
        capacity_m3d: 1000.0,
    };
    let q = c.quote(&g, &p).unwrap();
    // Length: centroid distance 5 km (3,4 to 0,8) times 1.3, cost 12 M EUR per 100 km per unit.
    let len = (3.0f64.powi(2) + 4.0f64.powi(2)).sqrt() * 1.3;
    assert!((q.length_km - len).abs() < 1e-9);
    assert!((q.capex_meur - (1000.0 / 20000.0) * 12.0 * len / 100.0).abs() < 1e-9);
    assert!(
        c.quote(
            &g,
            &Action::Pipeline {
                from: 2,
                to: 2,
                capacity_m3d: 10.0
            }
        )
        .is_err()
    );
    assert!(
        c.quote(
            &g,
            &Action::Pipeline {
                from: 0,
                to: 2,
                capacity_m3d: 1.0e7
            }
        )
        .unwrap_err()
        .contains("at most")
    );
    c.plan(&g, w).unwrap();
    assert_eq!(c.projects().len(), 1);
    assert!(c.projects()[0].planned);
    assert!(c.unplan(0));
    assert!(c.projects().is_empty());
}

#[test]
fn stations_need_research_and_research_respects_prerequisites_and_years() {
    let (mut c, g) = campaign();
    let station = Action::Station {
        type_id: "rain_gauge".into(),
        unit: Some(0),
    };
    assert!(c.quote(&g, &station).unwrap_err().contains("research"));
    // The game starts in 2000: nodes of 2002 and later do not exist yet, prerequisites bind.
    let list = c.research_list(&g);
    let by = |id: &str| list.iter().find(|e| e.id == id).unwrap().clone();
    assert!(by("anecdote").owned);
    let late = list
        .iter()
        .find(|e| e.earliest_year > 2000)
        .expect("a node later than 2000");
    assert!(late.blocked.contains("does not exist before"));
    assert!(c.plan_research(&g, &late.id).is_err());
    let rain = by("rain_gauges");
    assert!(rain.blocked.is_empty(), "{}", rain.blocked);
    assert!(rain.cost_meur >= 0.0);
    c.plan_research(&g, "rain_gauges").unwrap();
    assert!(c.plan_research(&g, "rain_gauges").is_err());
    let dependent = list
        .iter()
        .find(|e| !e.owned && e.blocked.contains("needs"))
        .expect("a node with an unmet prerequisite");
    assert!(c.plan_research(&g, &dependent.id).is_err());
}

#[test]
fn research_finishes_after_its_build_time_and_unlocks_stations() {
    let (mut c, mut g) = campaign();
    let turns = g
        .knowledge
        .tree
        .node("rain_gauges")
        .unwrap()
        .build_turns
        .max(1);
    c.plan_research(&g, "rain_gauges").unwrap();
    for i in 0..turns {
        assert!(!g.knowledge.owned().contains("rain_gauges"), "turn {i}");
        c.advance(&mut g).unwrap();
    }
    assert!(g.knowledge.owned().contains("rain_gauges"));
    let text = &c
        .last()
        .unwrap()
        .messages
        .iter()
        .find(|m| m.kind == "research")
        .unwrap()
        .text;
    assert!(text.contains("You can now build: Rain gauge"), "{text}");
    // Now a rain gauge can be ordered and shows up in the network after construction.
    let station = Action::Station {
        type_id: "rain_gauge".into(),
        unit: Some(1),
    };
    c.plan(&g, station.clone()).unwrap();
    c.advance(&mut g).unwrap();
    assert_eq!(c.station_count(&g), 1);
    assert!(c.quote(&g, &station).unwrap_err().contains("already"));
    assert!(
        c.last()
            .unwrap()
            .messages
            .iter()
            .any(|m| m.text.contains("Station"))
    );
}

#[test]
fn wells_follow_their_construction_timer_and_raise_the_source_capacity() {
    let (mut c, mut g) = campaign();
    let before = c.model.baseline_well_m3d[0];
    c.plan(
        &g,
        Action::Wells {
            unit: 0,
            capacity_m3d: 2000.0,
        },
    )
    .unwrap();
    // The order is placed when the first season ends and builds for two seasons.
    c.advance(&mut g).unwrap();
    let p = c.projects();
    assert_eq!(p.len(), 1);
    assert!(p[0].building && p[0].seasons_left == 1, "{:?}", p[0]);
    assert!(c.infrastructure().wells_m3d[0] == 0.0);
    c.advance(&mut g).unwrap();
    assert!(!c.projects()[0].building);
    assert!(c.infrastructure().wells_m3d[0] > 1000.0);
    assert!(
        c.last()
            .unwrap()
            .messages
            .iter()
            .any(|m| m.kind == "finished")
    );
    // The next season applies it to the aquifer source.
    c.advance(&mut g).unwrap();
    let src = c.model.aquifer_source[0];
    let cap = g.basin().water.as_ref().unwrap().sources[src].capacity_m3d;
    assert!(cap > before + 1000.0, "{cap} vs {before}");
    // Capex was paid over the build time: the budget saw construction cost.
    assert!(c.state().projects.iter().any(|p| p.def == "well"));
}

#[test]
fn reservoir_is_built_empty_and_the_water_balance_stays_closed() {
    let (mut c, mut g) = campaign();
    c.advance(&mut g).unwrap();
    c.plan(
        &g,
        Action::Reservoir {
            unit: 0,
            capacity_m3: 2.0e6,
        },
    )
    .unwrap();
    let mut worst: f64 = 0.0;
    let mut reservoir_seen = false;
    for _ in 0..10 {
        let out = c.advance(&mut g).unwrap();
        worst = worst.max(out.report.balance_error_mm().abs());
        if let Some(upstream_sim::lakes::Waterbody::Reservoir(r)) =
            g.basin().river.waterbodies[0].as_ref()
        {
            reservoir_seen = true;
            assert!(r.storage_m3 >= 0.0 && r.storage_m3 <= r.params.capacity_m3 + 1.0);
        }
    }
    assert!(reservoir_seen, "the reservoir was never built");
    assert!(g.basin().land_fraction(0) < 1.0);
    assert!(worst < 1e-3, "balance error {worst} mm");
    let storage = match g.basin().river.waterbodies[0].as_ref() {
        Some(upstream_sim::lakes::Waterbody::Reservoir(r)) => r.storage_m3,
        _ => 0.0,
    };
    assert!(storage > 0.0, "the reservoir never filled");
}

#[test]
fn water_balance_closes_with_water_use_pipelines_and_wells() {
    let (mut c, mut g) = campaign_with(6.0, true);
    c.advance(&mut g).unwrap();
    c.plan(
        &g,
        Action::Pipeline {
            from: 3,
            to: 2,
            capacity_m3d: 200.0,
        },
    )
    .unwrap();
    c.plan(
        &g,
        Action::Wells {
            unit: 2,
            capacity_m3d: 1000.0,
        },
    )
    .unwrap();
    for _ in 0..12 {
        let out = c.advance(&mut g).unwrap();
        assert!(
            out.report.balance_error_mm().abs() < 1e-3,
            "balance error {}",
            out.report.balance_error_mm()
        );
        assert!(out.report.withdrawn_m3 > 0.0);
    }
    assert_eq!(c.infrastructure().pipelines.len(), 1);
}

#[test]
fn growing_demand_runs_out_of_intake_and_the_why_panel_names_the_cause() {
    let (mut c, mut g) = campaign_with_fixed_intakes(10.0);
    let mut worst = 1.0f64;
    let mut reasons = Vec::new();
    for i in 0..16 {
        if c.state().status != GameStatus::Running {
            eprintln!("game over at season {i}: {:?}", c.state().status);
            break;
        }
        let out = c.advance(&mut g).unwrap();
        worst = worst.min(out.supply.reliability());
        for s in &out.supply.sectors {
            reasons.extend(s.reasons.iter().map(|r| r.text.clone()));
        }
        assert!(out.supply.reliability() <= 1.0 + 1e-12);
    }
    assert!(worst < 0.95, "demand was always met ({worst})");
    assert!(
        reasons
            .iter()
            .any(|r| r.contains("intake capacity") || r.contains("dry")),
        "{reasons:?}"
    );
    let msgs: Vec<_> = c
        .last()
        .unwrap()
        .messages
        .iter()
        .map(|m| m.kind.as_str())
        .collect();
    assert!(msgs.contains(&"shortage"), "{msgs:?}");
}

/// With the municipal works following the demand (the region's table), the same growth is served.
#[test]
fn municipal_works_keep_up_with_growing_demand() {
    let (mut c, mut g) = campaign_with(10.0, true);
    let mut worst = 1.0f64;
    for _ in 0..16 {
        if c.state().status != GameStatus::Running {
            break;
        }
        worst = worst.min(c.advance(&mut g).unwrap().supply.reliability());
    }
    assert!(worst > 0.95, "demand not met ({worst})");
}

#[test]
fn wells_relieve_a_capacity_shortage() {
    let run = |wells: bool| {
        let (mut c, mut g) = campaign_with_fixed_intakes(5.0);
        if wells {
            c.plan(
                &g,
                Action::Wells {
                    unit: 2,
                    capacity_m3d: 2000.0,
                },
            )
            .unwrap();
        }
        let mut short = 0.0;
        for i in 0..10 {
            let out = c.advance(&mut g).unwrap();
            if i >= 4 {
                short += out.supply.requested_m3() - out.supply.delivered_m3();
            }
        }
        short
    };
    let (without, with) = (run(false), run(true));
    assert!(with < without, "with wells {with}, without {without}");
}

#[test]
fn a_law_takes_effect_after_its_delay_and_only_then() {
    let (mut c, mut g) = campaign();
    let (_, delay, _) = c
        .quote_policy("allocation", 0.0, Some("household_first"))
        .unwrap();
    assert!(delay >= 1);
    c.plan_policy("allocation", 0.0, Some("household_first"))
        .unwrap();
    assert!(
        c.policy_views()
            .iter()
            .any(|p| p.id == "allocation" && p.planned)
    );
    let proportional = |c: &Campaign| {
        matches!(
            c.inputs().law.model,
            upstream_sim::water_use::allocate::Model::Proportional
        )
    };
    let mut seasons_until = 0;
    while proportional(&c) && seasons_until < 20 {
        c.advance(&mut g).unwrap();
        seasons_until += 1;
    }
    // The decision is made at the end of season 1; the law is in force for the simulation of
    // season 1 + 1 + delay, so the inputs switch after `delay + 1` calls.
    assert_eq!(seasons_until as u32, delay + 1, "delay {delay}");
    assert!(
        c.last()
            .unwrap()
            .messages
            .iter()
            .any(|m| m.text.contains("Law in force"))
    );
    assert!(c.law_text().contains("priority"));
    // A queued law costs political capital: a second one on top is validated against the
    // first.
    assert!(c.quote_policy("env_flow", 0.9, None).is_err());
}

#[test]
fn law_window_texts_come_from_the_policy_table() {
    let (c, _) = campaign();
    for p in c.policy_views() {
        assert!(!p.explain.is_empty(), "{} has no explanation", p.id);
        assert!(
            !p.level_text.is_empty() && !p.level_text.contains('{'),
            "{}: {}",
            p.id,
            p.level_text
        );
        assert!(p.choices.iter().all(|(_, _, explain)| !explain.is_empty()));
    }
    // A slider level reads in words, with the number of its format.
    let text = c.policy_level_text("env_flow", 0.2).unwrap();
    assert!(text.contains("20 %"), "{text}");
    assert!(c.policy_level_text("no_such_law", 0.2).is_none());
}

#[test]
fn environmental_flow_and_permits_reach_the_water_law() {
    let (mut c, mut g) = campaign();
    c.plan_policy("env_flow", 0.3, None).unwrap();
    // Political capital is short at the start; it accumulates season by season.
    for _ in 0..8 {
        c.advance(&mut g).unwrap();
    }
    c.plan_policy("pumping_quota", 0.5, None).unwrap();
    for _ in 0..8 {
        c.advance(&mut g).unwrap();
    }
    let law = g.basin().water.as_ref().unwrap().law.clone();
    assert!(
        matches!(law.env_flow, upstream_sim::water_use::allocate::EnvFlow::FractionOfMean(f) if f > 0.0),
        "{law:?}"
    );
    assert!(law.enforce_permits);
    assert!(c.inputs().permit_scale < 1.0);
}

/// The minimum-flow law keeps its share of the mean flow of the unit in the river: the river sources know that mean (until
/// 2026-12-27 it was 0 and the law kept nothing).
#[test]
fn the_minimum_flow_keeps_a_share_of_the_mean_flow_in_the_river() {
    use upstream_sim::water_use::allocate::{EnvFlow, Law, Model, SourceKind, allocate};
    let (mut c, mut g) = campaign();
    c.advance(&mut g).unwrap();
    let mut water = g.basin().water.clone().unwrap();
    let mut rivers = 0;
    for s in &mut water.sources {
        if let SourceKind::River { reach } = s.kind {
            let mean = c.mean_outflow_m3s(reach) * 86_400.0;
            assert!(mean > 0.0 && (s.mean_flow_m3d - mean).abs() < 1e-9);
            // A river at half of its mean, and nothing else to draw on.
            s.available_m3d = 0.5 * mean;
            s.capacity_m3d = f64::INFINITY;
            rivers += 1;
        } else {
            s.available_m3d = 0.0;
        }
    }
    assert!(rivers > 0);
    for n in &mut water.nodes {
        n.treatment_capacity_m3d = f64::INFINITY;
        n.links.iter_mut().for_each(|l| l.max_m3d = f64::INFINITY);
        n.demands.iter_mut().for_each(|d| d.demand_m3d = 1e9);
    }
    let taken = |env_flow| {
        let law = Law {
            model: Model::Proportional,
            enforce_permits: false,
            env_flow,
        };
        allocate(&water.sources, &water.nodes, &law).source_withdrawal_m3d
    };
    let (free, kept) = (taken(EnvFlow::Off), taken(EnvFlow::FractionOfMean(0.4)));
    for (i, s) in water.sources.iter().enumerate() {
        if matches!(s.kind, SourceKind::River { .. }) && free[i] > 0.0 {
            assert!(free[i] > 0.4 * s.mean_flow_m3d);
            assert!(s.available_m3d - kept[i] >= 0.4 * s.mean_flow_m3d - 1e-6);
        }
    }
}

#[test]
fn society_budget_pays_for_construction_and_approval_has_a_why() {
    let (mut c, mut g) = campaign();
    c.plan(
        &g,
        Action::Treatment {
            unit: 2,
            capacity_m3d: 10_000.0,
            train: String::new(),
        },
    )
    .unwrap();
    let out = c.advance(&mut g).unwrap();
    assert!(out.turn.budget.construction > 0.0);
    let why = &out.turn.why;
    let sum: f64 = why.country.iter().map(|x| x.points).sum();
    assert!((why.mean_before + sum - why.mean_after).abs() < 1e-6);
    assert!(c.state().debt_meur.is_finite());
}

#[test]
fn treatment_plants_set_the_quality_flag() {
    let (mut c, mut g) = campaign();
    let rows = c.demand_now(&g);
    assert!(
        c.treatment_levels(&rows)
            .iter()
            .all(|l| *l == TreatmentLevel::None)
    );
    c.plan(
        &g,
        Action::Treatment {
            unit: 2,
            capacity_m3d: 10_000.0,
            train: String::new(),
        },
    )
    .unwrap();
    for _ in 0..4 {
        c.advance(&mut g).unwrap();
    }
    let rows = c.demand_now(&g);
    assert_eq!(c.treatment_levels(&rows)[2], TreatmentLevel::Advanced);
    let out = c.last().unwrap();
    assert!(out.safe_share > c.params().treatment.untreated_safe_share - 1e-9);
}

#[test]
fn preview_is_deterministic_and_shows_the_effect() {
    let (mut c, mut g) = campaign();
    c.advance(&mut g).unwrap();
    let action = Action::Reservoir {
        unit: 0,
        capacity_m3: 2.0e6,
    };
    let a = c.preview(&g, &action).unwrap();
    let b = c.preview(&g, &action).unwrap();
    assert_eq!(a, b, "same seed must give the same bands");
    assert_eq!(a.seasons.len(), c.params().preview.seasons);
    let storage = a
        .series
        .iter()
        .find(|s| s.label.starts_with("Reservoir"))
        .unwrap();
    assert!(storage.with.iter().any(|band| band.p50 > 0.0));
    assert!(storage.without.iter().all(|band| band.p50 == 0.0));
    for s in &a.series {
        assert!(
            s.with
                .iter()
                .chain(&s.without)
                .all(|b| b.p05 <= b.p50 && b.p50 <= b.p95)
        );
    }
    // An action without hydrological effect leaves the paired bands identical.
    let plant = Action::Treatment {
        unit: 2,
        capacity_m3d: 1000.0,
        train: String::new(),
    };
    let p = c.preview(&g, &plant).unwrap();
    for s in &p.series {
        assert_eq!(s.with, s.without, "{}", s.label);
    }
    // The reservoir changes the outlet discharge in at least one season (it fills first).
    let q = a
        .series
        .iter()
        .find(|s| s.label == "Outlet discharge")
        .unwrap();
    assert!(q.with != q.without);
}

/// The ensemble without the action is kept between the previews of one state and computed again
/// when the state changes: every preview equals the one of a campaign that has kept nothing.
#[test]
fn previews_share_the_ensemble_without_the_action_until_the_state_changes() {
    let (mut c, mut g) = campaign();
    let (mut fresh, mut h) = campaign();
    let wells = Action::Wells {
        unit: 1,
        capacity_m3d: 3000.0,
    };
    let reservoir = Action::Reservoir {
        unit: 0,
        capacity_m3: 2.0e6,
    };
    for season in 0..3 {
        c.advance(&mut g).unwrap();
        fresh.advance(&mut h).unwrap();
        for action in [&wells, &reservoir, &wells] {
            fresh.preview_base = PreviewBase::default();
            assert_eq!(
                c.preview(&g, action).unwrap(),
                fresh.preview(&h, action).unwrap(),
                "season {season}"
            );
        }
    }
    // The kept ensemble belongs to the state: the same basin gives the same key, another does not.
    let inputs = c.inputs().clone();
    let cfg = EnsembleConfig::new(4, 4, 91, 1);
    let (basin, _) = c.scenario(&g, None, &inputs);
    let (with, _) = c.scenario(&g, Some(&reservoir), &inputs);
    let weather = c.preview_history(&g).unwrap();
    let key = |b: &Basin| preview_base::Key::new(b, weather.source(), &cfg);
    assert!(key(&basin).is_some());
    assert!(key(&basin) == key(&basin.clone()));
    assert!(key(&basin) != key(&with));
}

#[test]
fn preview_of_a_law_runs_and_does_not_change_the_game() {
    let (mut c, mut g) = campaign_with(10.0, true);
    for _ in 0..10 {
        c.advance(&mut g).unwrap();
    }
    let storage = g.storage_mm();
    let before = c.inputs().law.clone();
    let p = c
        .preview_policy(&g, "allocation", 0.0, Some("household_first"))
        .unwrap();
    assert!(!p.series.is_empty());
    assert_eq!(g.storage_mm(), storage);
    assert_eq!(c.inputs().law, before);
}

#[test]
fn day_zero_countdown_uses_the_crate_value_or_a_declining_reserve() {
    let mut cap = CapitalSupply::default();
    assert_eq!(cap.countdown_days(540.0), None);
    cap.trend_days = Some(300.0);
    assert_eq!(cap.countdown_days(540.0), Some(300.0));
    cap.trend_days = Some(900.0);
    assert_eq!(cap.countdown_days(540.0), None);
    cap.crate_days = Some(100.0);
    assert_eq!(cap.countdown_days(540.0), Some(100.0));
    cap.crate_days = Some(690_428.0);
    assert_eq!(cap.countdown_days(540.0), None);
}

/// The capital's reserve holds the stores its supply draws on, not every lake upstream: a lake
/// that is no supply source in another unit does not change it.
#[test]
fn reserve_of_the_capital_leaves_out_lakes_that_do_not_supply_it() {
    use upstream_sim::lakes::{Bathymetry, Lake, LakeParams, Waterbody};
    let reserve = |with_lake: bool| {
        let (mut c, mut g) = campaign();
        let cap = c.capital_unit();
        if with_lake {
            let other = (0..c.units()).find(|&u| u != cap).unwrap();
            g.basin_mut().set_waterbody(
                other,
                Waterbody::Lake(Lake::new(LakeParams {
                    bathymetry: Bathymetry::from_volume_area(5.0e7, 2.0e6, 1.5),
                    sill_level_m: 20.0,
                    weir_width_m: 5.0,
                    weir_coefficient: 1.8,
                })),
            );
        }
        c.advance(&mut g).unwrap();
        c.last().unwrap().capital.reserve_m3
    };
    // The lake changes the groundwater a little; its own storage (tens of hm3) does not count.
    let (without, with) = (reserve(false), reserve(true));
    assert!((with - without).abs() < 1e-3 * without, "{without} {with}");
}

#[test]
fn centroids_come_from_the_unit_raster() {
    let raster = [0u16, 0, 1, 1, 0, 0, 1, 65535];
    let c = centroids_km(&raster, 4, 1000.0, 3);
    assert!((c[0].0 - 1.0).abs() < 1e-9 && (c[0].1 - 1.0).abs() < 1e-9);
    assert!((c[1].0 - 8.5 / 3.0).abs() < 1e-9);
    // Unit 2 has no cell: the centroid of everything.
    assert!(c[2].0 > 0.0);
}

#[test]
fn actions_map_to_society_orders_with_site_free_monitoring() {
    let (c, _g) = campaign();
    let order = Action::Station {
        type_id: "stream_gauge".into(),
        unit: Some(0),
    }
    .build_order(c.config(), c.params(), 0.0)
    .unwrap();
    assert_eq!(order.project, "monitoring");
    assert!(order.site.is_empty());
    assert!((order.units - 0.4).abs() < 1e-12);
    let r = Action::Reservoir {
        unit: 1,
        capacity_m3: 5.0e6,
    }
    .build_order(c.config(), c.params(), 0.0)
    .unwrap();
    assert!((r.units - 0.5).abs() < 1e-12);
}

/// Needs the exported package (`UPSTREAM_DATA`, default `data/export/ybbs-opponitz`); run with
/// `cargo test --release -p upstream-godot real_campaign -- --include-ignored --nocapture`.
#[test]
#[ignore = "needs the exported game package"]
fn real_campaign_plays_seasons_with_water_use() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/ybbs-opponitz"));
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    let rows = c.demand_now(&g);
    let total: f64 = rows.iter().map(DemandRow::total).sum();
    println!(
        "capital unit {} pop {:.0}, total demand {total:.0} m3/day, scale {:.0}",
        c.capital_unit(),
        rows[c.capital_unit()].population,
        c.scale(&rows)
    );
    for i in 0..80 {
        if c.state().status != GameStatus::Running {
            break;
        }
        let out = c.advance(&mut g).unwrap();
        if i % 8 == 0 || out.supply.reliability() < 0.999 {
            println!(
                "{} {} reliability {:.4} balance {:.2e} mm approval {:.1} debt {:.1}",
                out.year,
                out.season.code(),
                out.supply.reliability(),
                out.report.balance_error_mm(),
                out.turn.why.mean_after,
                out.turn.budget.debt_after
            );
        }
        assert!(out.report.balance_error_mm().abs() < 1e-3);
    }
}

/// Plays the whole campaign without player action and reports the health events: the share of
/// seasons with an outbreak event, the distribution of deaths per 100,000 per season, and the
/// cholera scenario: infected persons that entered, neighbour outbreaks, the largest cholera
/// incidence and the epidemic declarations. In a normal campaign cholera is introduced now and
/// then but the treated supply stops it: no epidemic. Needs the exported package
/// (`UPSTREAM_DATA`); run with `UPSTREAM_DEV_KEEP_OFFICE=1 cargo test --release -p upstream-godot
/// real_campaign_health -- --include-ignored --nocapture` (without the switch an election is
/// lost around 1990 and the campaign ends).
#[test]
#[ignore = "needs the exported game package"]
fn real_campaign_health_events_are_rare() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/ybbs-opponitz"));
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    let pop: f64 = c.demand_now(&g).iter().map(|r| r.population).sum();
    let mut seasons = 0;
    let mut outbreaks = 0;
    let mut epidemics = 0;
    let mut neighbour_outbreaks = 0;
    let mut imported = 0.0;
    let mut by_season = [0usize; 4];
    let mut worst: f64 = 0.0;
    let mut worst_cholera: f64 = 0.0;
    let mut sum = 0.0;
    while c.state().status == GameStatus::Running && seasons < 296 {
        imported += c.inputs().cholera_imports;
        let out = c.advance(&mut g).unwrap();
        let (events, year, season) = (out.turn.events.clone(), out.year, out.season);
        seasons += 1;
        let d = out.turn.deaths_per_100k;
        sum += d;
        worst = worst.max(d);
        let cholera: f64 = c.scape.nodes.iter().map(|n| n.cholera_cases).sum();
        worst_cholera = worst_cholera.max(cholera / pop * 1.0e5);
        for e in &events {
            match e {
                upstream_game::turn::Event::Outbreak { .. } => {
                    outbreaks += 1;
                    by_season[season as usize % 4] += 1;
                }
                upstream_game::turn::Event::EpidemicStart { .. } => epidemics += 1,
                upstream_game::turn::Event::NeighbourOutbreak { .. } => neighbour_outbreaks += 1,
                _ => {}
            }
        }
        println!("{} {} deaths/100k {d:.3}", year, season.code());
    }
    println!(
        "seasons {seasons} outbreaks {outbreaks} by season {by_season:?} mean {:.3} worst {worst:.3}",
        sum / f64::from(seasons.max(1))
    );
    println!(
        "cholera: {imported:.0} infected persons imported, {neighbour_outbreaks} neighbour outbreaks, worst {worst_cholera:.4} cases per 100,000 and season, {epidemics} epidemics"
    );
    assert!(
        outbreaks * 10 <= seasons,
        "outbreaks in {outbreaks} of {seasons} seasons"
    );
    assert!(imported > 0.0, "cholera was never introduced");
    assert_eq!(epidemics, 0, "a normal campaign has no cholera epidemic");
    assert!(
        worst_cholera < c.config().rules.cholera.epidemic_cases_per_100k,
        "{worst_cholera}"
    );
}

/// What a run of the cholera failure scenario reports.
#[derive(Debug, Default)]
struct CholeraRun {
    /// Seasons with an epidemic declaration and the first season of one.
    declared: usize,
    first_declared: Option<usize>,
    /// Infected persons introduced.
    imported: f64,
    /// Cases per 100,000 in the worst season and the deaths per 100,000 over the whole run.
    worst_cases_per_100k: f64,
    total_deaths_per_100k: f64,
    /// The game was lost to the epidemic condition (`UPSTREAM_DEV_KEEP_OFFICE=1` keeps it going).
    lost_to_epidemic: bool,
    /// Text of the first declaration.
    first_text: String,
    /// Share of the people on their own wells (not protected by treatment plants).
    private_share: f64,
}

/// Plays `seasons` seasons of the package in `dir` (the supply trains of its quality table),
/// introducing `persons` infected people at the start of each season of `introduce`.
/// With `plants`, disinfection plants are ordered in all units first (the player's lever).
fn cholera_run(
    dir: &std::path::Path,
    seasons: usize,
    introduce: std::ops::Range<usize>,
    persons: f64,
    plants: bool,
    law: bool,
) -> CholeraRun {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut c, mut g) = Campaign::load(dir, &root.join("regions"), "austria", 1).unwrap();
    let rows = c.demand_now(&g);
    let pop: f64 = rows.iter().map(|r| r.population).sum();
    if plants {
        for (u, r) in rows.iter().enumerate() {
            if r.public_withdrawal() > 0.0 {
                let _ = c.plan(
                    &g,
                    Action::Treatment {
                        unit: u,
                        capacity_m3d: 3.0 * r.public_withdrawal(),
                        train: "disinfection".into(),
                    },
                );
            }
        }
    }
    if law {
        c.plan_policy("public_health", 1.0, None).unwrap();
        c.plan_enforcement("public_health", 1.0).unwrap();
    }
    let mut run = CholeraRun {
        private_share: 1.0
            - rows
                .iter()
                .map(|r| r.connected_population.min(r.population))
                .sum::<f64>()
                / pop,
        ..CholeraRun::default()
    };
    for i in 0..seasons {
        if introduce.contains(&i) {
            c.inputs.cholera_imports = persons;
            run.imported += persons;
        }
        let out = c.advance(&mut g).unwrap();
        let (events, messages) = (out.turn.events.clone(), out.messages.clone());
        let cases: f64 = c.scape.nodes.iter().map(|n| n.cholera_cases).sum();
        let deaths: f64 = c.scape.nodes.iter().map(|n| n.cholera_deaths).sum();
        run.worst_cases_per_100k = run.worst_cases_per_100k.max(cases / pop * 1.0e5);
        run.total_deaths_per_100k += deaths / pop * 1.0e5;
        for e in &events {
            match e {
                upstream_game::turn::Event::EpidemicStart { .. } => {
                    run.declared += 1;
                    run.first_declared.get_or_insert(i);
                }
                upstream_game::turn::Event::GameLost {
                    reason: upstream_game::state::LoseReason::Epidemic,
                } => run.lost_to_epidemic = true,
                _ => {}
            }
        }
        if run.first_text.is_empty()
            && let Some(m) = messages
                .iter()
                .find(|m| m.text.starts_with("Cholera epidemic"))
        {
            run.first_text = m.text.clone();
        }
    }
    run
}

fn cholera_dir(name: &str) -> std::path::PathBuf {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    match std::env::var("UPSTREAM_DATA") {
        Ok(d) if name.is_empty() => std::path::PathBuf::from(d),
        _ => root.join("data/export").join(if name.is_empty() {
            "ybbs-opponitz-cholera"
        } else {
            name
        }),
    }
}

/// Failure scenario of the plausibility plan: the supply of the package has no treatment (the
/// package `ybbs-opponitz-cholera` is the Ybbs-Opponitz export with empty trains in
/// `landscape/quality/quality-region.toml` and the current common quality table; with the
/// calibrated water route of docs/modules/quality.md the groundwater must be contaminated by
/// sewage, `spring_fc_base` 3,000 and `aquifer_fc_base` 1,000 per 100 mL as in the package
/// `ybbs-opponitz-cholera-health2`; at 300 and 100 the route stays below R0 = 1), cholera is
/// introduced in several seasons, and the campaign plays through floods. Deaths over the
/// run per 100,000 must lie between the Haiti 2010 national rate (about 100) and Hamburg
/// 1892 (about 1,300); disinfection plants (the player's lever) contain it. Run with
/// `UPSTREAM_DATA=<dir> cargo test --release -p upstream-godot real_campaign_cholera --
/// --include-ignored --nocapture`.
#[test]
#[ignore = "needs the exported cholera test package"]
fn real_campaign_cholera_failure_scenario() {
    let dir = cholera_dir("");
    let open = cholera_run(&dir, 40, 8..16, 3.0, false, false);
    println!("untreated: {open:#?}");
    let plants = cholera_run(&dir, 40, 8..16, 3.0, true, false);
    println!("with disinfection plants: {plants:#?}");
    let both = cholera_run(&dir, 40, 8..16, 3.0, true, true);
    println!("plants and public-health law: {both:#?}");
    assert!(open.declared >= 1, "no epidemic declared: {open:?}");
    assert!(open.lost_to_epidemic, "{open:?}");
    assert!(open.worst_cases_per_100k > 100.0, "{open:?}");
    assert!(
        (100.0..3000.0).contains(&open.total_deaths_per_100k),
        "{open:?}"
    );
    // Without surveillance the first report is about deaths, with no case count.
    assert!(open.first_text.contains("suspected"), "{}", open.first_text);
    // Plants protect the public supply only, not the people on their own wells.
    assert!(
        plants.total_deaths_per_100k < open.total_deaths_per_100k,
        "{plants:?}"
    );
    assert!(
        plants.total_deaths_per_100k > 0.5 * open.private_share * open.total_deaths_per_100k,
        "{plants:?}"
    );
    assert!(
        both.total_deaths_per_100k < plants.total_deaths_per_100k,
        "{both:?}"
    );
}

/// Event messages name laws, groups and neighbours by their names, not by their ids.
#[test]
fn event_messages_use_names() {
    let cfg = Config::load(&regions().join("common"), &regions().join("austria")).unwrap();
    let neighbour = cfg.country.neighbour[0].clone();
    let text = |e: Event| describe_event(&e, &cfg).expect("message").text;
    let law = text(Event::PolicyInForce {
        id: "tariff".into(),
    });
    assert!(law.contains(&cfg.policy("tariff").unwrap().name), "{law}");
    let outbreak = text(Event::NeighbourOutbreak {
        neighbour: neighbour.id.clone(),
    });
    assert!(outbreak.contains(&neighbour.name), "{outbreak}");
    let lost = text(Event::GameLost {
        reason: LoseReason::DayZero,
    });
    assert!(!lost.contains("DayZero"), "{lost}");
}

#[test]
fn a_pumping_quota_in_force_shows_in_the_law_text() {
    let (mut c, mut g) = campaign();
    assert!(
        c.law_text().contains("no permit limits"),
        "{}",
        c.law_text()
    );
    c.plan_policy("pumping_quota", 0.5, None).unwrap();
    for _ in 0..12 {
        c.advance(&mut g).unwrap();
        if c.inputs().law.enforce_permits {
            break;
        }
    }
    assert!(c.inputs().law.enforce_permits);
    assert!(
        c.law_text().contains("permits enforced"),
        "{}",
        c.law_text()
    );
}

#[test]
fn historic_news_fire_by_season_and_gate_and_discount_research() {
    let (mut c, mut g) = campaign();
    let base = |g: &Game, c: &Campaign, id: &str| {
        g.knowledge.tree.node(id).unwrap().cost_units * c.params().research.meur_per_cost_unit
    };
    // The campaign starts in 2000: earlier events are past; Sputnik's lasting satellite discount
    // counts, the news itself does not appear.
    let cost = c.research_cost_meur(&g, "grace").unwrap();
    assert!((cost / base(&g, &c, "grace") - 0.9).abs() < 1e-9, "{cost}");
    assert!(c.news_pages().is_empty());
    g.knowledge.grant_node("groundwater_wells").unwrap();
    // Play to the season before GRACE (spring 2002): the year gate of the tree is open, the
    // node waits for its launch.
    while g.current_date().unwrap() < Date::new(2002, 3, 1) {
        c.advance(&mut g).unwrap();
    }
    let entry = |c: &Campaign, g: &Game| {
        c.research_list(g)
            .into_iter()
            .find(|e| e.id == "grace")
            .unwrap()
    };
    assert!(entry(&c, &g).blocked.contains("does not exist before 2002"));
    assert!(c.plan_research(&g, "grace").is_err());
    c.advance(&mut g).unwrap();
    assert!(
        entry(&c, &g).blocked.is_empty(),
        "{}",
        entry(&c, &g).blocked
    );
    // GRACE takes 20 % less time after the space race (5 seasons in the tree).
    assert_eq!(entry(&c, &g).build_seasons, 4);
    // Front pages so far: winter 2001 (Water Framework Directive), winter 2002 (euro), spring
    // 2002 (GRACE), each with the effects in words.
    let pages: Vec<(i32, &str, Vec<String>)> = c
        .news_pages()
        .iter()
        .map(|p| (p.year, p.season.name(), p.ids.clone()))
        .collect();
    assert_eq!(
        pages,
        vec![
            (2001, "Winter", vec!["wfd".to_string()]),
            (2002, "Winter", vec!["euro_cash".to_string()]),
            (2002, "Spring", vec!["grace".to_string()]),
        ]
    );
    let story = c.news_story(&g, "grace").unwrap();
    assert!(story.effects[0].starts_with("New research available"));
    assert!(
        c.last()
            .unwrap()
            .messages
            .iter()
            .all(|m| !m.text.contains("GRACE"))
    );
}

/// With the simulated news on, the strongest items of a season stand on the front page, with their texts and a date.
#[test]
fn simulated_news_are_printed_beside_the_historic_ones() {
    let (mut c, mut g) = campaign();
    let table = include_str!("../../../../regions/common/news.toml");
    c.cfg.news = upstream_game::news::rules::parse(table, "enabled = true").unwrap();
    c.state.next_election_season = c.state.season + 2;
    for _ in 0..3 {
        c.advance(&mut g).unwrap();
    }
    let page = c.news_pages().iter().find(|p| {
        let mut stories = p.ids.iter().filter_map(|id| c.news_story(&g, id));
        stories.any(|s| s.label == "Election")
    });
    let page = page.expect("page of the election");
    for id in &page.ids {
        let s = c.news_story(&g, id).unwrap();
        assert_eq!(c.news_headline(id).as_deref(), Some(s.headline.as_str()));
        assert!(!s.effects.is_empty() && !s.deck.contains('{'));
        let year: i32 = s.date[..4].parse().unwrap();
        assert!((page.year - 1..=page.year).contains(&year), "{}", s.date);
    }
}

/// Passive player on a package, reported per decade: budget and debt, supply (served share,
/// public and total delivery), health (cases, deaths per 100,000), ecology index, energy (demand,
/// hydropower against its reference, thermal, imports), the Day Zero countdown, the highest
/// nitrate of a reach and the worst flood. Needs the exported package (`UPSTREAM_DATA`); run with
/// `UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_CAMPAIGN_YEARS=76 cargo test --release -p upstream-godot
/// real_campaign_report -- --include-ignored --nocapture` (years default 10). Per year with
/// `UPSTREAM_CAMPAIGN_YEARLY=1`; floods above 1000 years and nitrate above 50 mg/l with
/// `UPSTREAM_CAMPAIGN_DEBUG=1`.
#[test]
#[ignore = "needs the exported game package"]
fn real_campaign_report_of_a_passive_player() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/austria"));
    let years: usize = std::env::var("UPSTREAM_CAMPAIGN_YEARS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);
    let yearly = std::env::var_os("UPSTREAM_CAMPAIGN_YEARLY").is_some();
    // Floods above 1000 years and reaches above 50 mg/l nitrate-N, every season.
    let debug = std::env::var_os("UPSTREAM_CAMPAIGN_DEBUG").is_some();
    let started = std::time::Instant::now();
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    println!("loaded in {:.1} s", started.elapsed().as_secs_f64());
    #[derive(Default, Clone)]
    struct Acc {
        seasons: f64,
        revenue: f64,
        cost: f64,
        debt: f64,
        served: f64,
        public_req: f64,
        public_del: f64,
        all_req: f64,
        all_del: f64,
        cases: f64,
        deaths: f64,
        deaths_100k: f64,
        ecology: f64,
        demand_gwh: f64,
        hydro_gwh: f64,
        hydro_ref_gwh: f64,
        thermal_gwh: f64,
        imports_gwh: f64,
        day_zero: f64,
        day_zero_min: f64,
        nitrate: f64,
        nitrate_unit: usize,
        worst_flood: f64,
        flood_damage: f64,
        population: f64,
        budget: upstream_game::economy::BudgetReport,
    }
    // Budget lines per decade (million EUR per year), printed after the main table.
    let mut budget_lines: Vec<String> = Vec::new();
    let budget_line = |label: &str, a: &Acc| {
        let yrs = a.seasons.max(1.0) / 4.0;
        let b = &a.budget;
        format!(
            "{label} | {:6.0} {:6.0} {:6.0} {:6.0} | {:6.0} {:6.0} {:6.0} {:6.0} {:6.0} {:6.0} {:6.0} {:6.0} {:6.0} {:6.0} | {:8.0}",
            b.tax_revenue / yrs,
            b.tariff_revenue / yrs,
            b.electricity_sales / yrs,
            b.disaster_fund / yrs,
            b.network_opex / yrs,
            b.works_opex / yrs,
            b.grants / yrs,
            b.outbreak_response / yrs,
            b.administration / yrs,
            b.research_staff / yrs,
            b.flood_repair / yrs,
            b.drought_response / yrs,
            b.project_opex / yrs,
            b.interest / yrs,
            a.debt,
        )
    };
    let shown_cap = c.cfg.rules.flood.max_shown_return_years;
    let header = "period | revenue cost debt (MEUR) | served public total (%) | cases deaths/100k | ecology | demand hydro (ref) thermal imports (GWh/yr) | DayZero seasons (min days) | max nitrate N mg/l (unit) | worst flood T, damage MEUR/yr | population";
    println!("{header}");
    let line = |label: String, a: &Acc| {
        let n = a.seasons.max(1.0);
        let yrs = n / 4.0;
        println!(
            "{label} | {:7.0} {:7.0} {:8.0} | {:5.1} {:5.1} {:5.1} | {:7.0} {:5.2} | {:4.2} | {:6.0} {:6.0} ({:6.0}) {:6.0} {:6.0} | {:3.0} ({:5.0}) | {:5.1} ({}) | {:>6} {:7.1} | {:9.0}",
            a.revenue / yrs,
            a.cost / yrs,
            a.debt,
            100.0 * a.served / n,
            100.0 * a.public_del / a.public_req.max(1.0),
            100.0 * a.all_del / a.all_req.max(1.0),
            a.cases / yrs,
            a.deaths_100k / yrs,
            a.ecology / n,
            a.demand_gwh / yrs,
            a.hydro_gwh / yrs,
            a.hydro_ref_gwh / yrs,
            a.thermal_gwh / yrs,
            a.imports_gwh / yrs,
            a.day_zero,
            if a.day_zero > 0.0 {
                a.day_zero_min
            } else {
                f64::NAN
            },
            a.nitrate,
            a.nitrate_unit,
            // As the game names it: rarer than the record supports is "more than" the cap.
            if a.worst_flood > shown_cap {
                format!(">{shown_cap:.0}")
            } else {
                format!("{:.0}", a.worst_flood)
            },
            a.flood_damage / yrs,
            a.population,
        );
    };
    // Groundwater nitrate of some units (`UPSTREAM_GW_UNITS`, comma separated): mean nitrate-N of
    // the porous aquifer cell over the seasons of 2015 to 2019, the period of the groundwater bodies
    // of the Austrian nitrate report 2024 (docs/validation.md).
    let gw_units: Vec<usize> = std::env::var("UPSTREAM_GW_UNITS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let mut gw_sum = vec![(0.0_f64, 0.0_f64); gw_units.len()];
    let mut acc: Option<(i32, Acc)> = None;
    let public = [
        upstream_sim::water_use::Sector::Household as usize,
        upstream_sim::water_use::Sector::Industry as usize,
    ];
    for _ in 0..years * 4 {
        if c.state().status != GameStatus::Running {
            println!("game over: {:?}", c.state().status);
            break;
        }
        let Ok(out) = c.advance(&mut g).cloned() else {
            println!("advance failed");
            break;
        };
        let key = if yearly {
            out.year
        } else {
            out.year - out.year.rem_euclid(10)
        };
        if acc.as_ref().is_some_and(|(k, _)| *k != key) {
            let (k, a) = acc.take().unwrap();
            let label = format!("{k}{}", if yearly { " " } else { "s" });
            line(label.clone(), &a);
            budget_lines.push(budget_line(&label, &a));
        }
        let a = &mut acc
            .get_or_insert_with(|| {
                (
                    key,
                    Acc {
                        day_zero_min: f64::INFINITY,
                        ..Acc::default()
                    },
                )
            })
            .1;
        let b = &out.turn.budget;
        let s = &out.summary;
        a.seasons += 1.0;
        a.revenue += b.revenue();
        a.cost +=
            b.cost() + b.maintenance + b.construction + b.admin + b.research + b.side_payments;
        a.debt = b.debt_after;
        let t = &mut a.budget;
        t.tax_revenue += b.tax_revenue;
        t.tariff_revenue += b.tariff_revenue;
        t.electricity_sales += b.electricity_sales;
        t.disaster_fund += b.disaster_fund;
        t.network_opex += b.network_opex;
        t.works_opex += b.works_opex;
        t.grants += b.grants;
        t.outbreak_response += b.outbreak_response;
        t.administration += b.administration;
        t.research_staff += b.research_staff;
        t.flood_repair += b.flood_repair;
        t.drought_response += b.drought_response;
        // Everything else the fund pays: projects, enforcement, programmes, hazards.
        t.project_opex +=
            b.cost() + b.maintenance + b.construction + b.admin + b.research + b.side_payments
                - b.network_opex
                - b.works_opex
                - b.grants
                - b.outbreak_response
                - b.administration
                - b.research_staff
                - b.flood_repair
                - b.drought_response
                - b.interest;
        t.interest += b.interest;
        a.served += s.served_share;
        for k in 0..5 {
            a.all_req += s.requested_m3[k];
            a.all_del += s.delivered_m3[k];
        }
        for &k in &public {
            a.public_req += s.requested_m3[k];
            a.public_del += s.delivered_m3[k];
        }
        a.cases += s.health.cases;
        a.deaths += s.health.deaths;
        a.deaths_100k += out.turn.deaths_per_100k;
        a.ecology += s.ecology_index;
        if let Some(m) = c.state().energy.last() {
            a.demand_gwh += m.demand_gwh;
            a.hydro_gwh += m.hydro_gwh;
            a.hydro_ref_gwh += m.hydro_ref_gwh;
            a.thermal_gwh += m.thermal_gwh;
            a.imports_gwh += m.net_imports_gwh;
        }
        if let Some(d) = c.state().day_zero_days {
            a.day_zero += 1.0;
            a.day_zero_min = a.day_zero_min.min(d);
        }
        for (u, &n) in out.report.unit_nitrate_n_mg_l.iter().enumerate() {
            if n > a.nitrate {
                a.nitrate = n;
                a.nitrate_unit = u;
            }
        }
        for f in &out.turn.floods {
            a.worst_flood = a.worst_flood.max(f.return_years);
            a.flood_damage += f.damage_meur;
            if debug && f.return_years > 1000.0 {
                let g = c.flood_statistics(f.unit);
                println!(
                    "  flood {} unit {} peak {:.1} m3/s T {:.0} years damage {:.1} MEUR (GEV loc {:.2} scale {:.2} shape {:.3})",
                    out.year,
                    f.unit,
                    f.peak_m3s,
                    f.return_years,
                    f.damage_meur,
                    g.map_or(f64::NAN, |g| g.loc),
                    g.map_or(f64::NAN, |g| g.scale),
                    g.map_or(f64::NAN, |g| g.shape)
                );
            }
        }
        if debug {
            // The capital's supply every season.
            let cap = &out.capital;
            let days = out.report.days.max(1) as f64;
            println!(
                "  capital {} {:?} unit {}: requested {:.0} delivered {:.0} m3/day, water shortage {:.0} m3/day, reserve {:.0} m3, why {:?}",
                out.year,
                out.season,
                cap.unit,
                cap.requested_m3 / days,
                cap.delivered_m3 / days,
                out.summary.capital.water_shortage_m3 / days,
                cap.reserve_m3,
                out.supply
                    .unit(cap.unit)
                    .map(|u| u.why.clone())
                    .unwrap_or_default()
            );
            for (u, &n) in out.report.unit_nitrate_n_mg_l.iter().enumerate() {
                if n > 50.0 {
                    println!(
                        "  nitrate {} unit {u}: {n:.1} mg/l N, outflow {:.4} m3/s",
                        out.year, out.report.unit_outflow_m3s[u]
                    );
                }
            }
        }
        a.population = s.population;
        if (2015..=2019).contains(&out.year) && !gw_units.is_empty() {
            let b = g.basin();
            if let (Some(gw), Some(aq)) = (
                b.quality.as_ref().and_then(|q| q.groundwater.as_ref()),
                b.aquifer.as_ref(),
            ) {
                for (k, &u) in gw_units.iter().enumerate() {
                    let cell = &aq.cells[u];
                    let v =
                        cell.specific_yield * cell.area_m2 * (aq.head[u] - cell.bottom_m).max(0.0);
                    gw_sum[k].0 += gw.cell_concentration(u, v).0;
                    gw_sum[k].1 += 1.0;
                }
            }
        }
    }
    let quality = g.landscape.as_ref().and_then(|l| l.quality.as_ref());
    for (k, &u) in gw_units.iter().enumerate() {
        let w = quality
            .and_then(|q| q.water_mm().get(u).copied())
            .unwrap_or([f64::NAN; 3]);
        let f = quality
            .and_then(|q| q.leaching_water_factors().get(u).copied())
            .unwrap_or(f64::NAN);
        let running = quality
            .and_then(|q| q.surplus_mean_mm().get(u).copied())
            .unwrap_or(f64::NAN);
        println!(
            "groundwater nitrate 2015-2019 unit {u}: {:.1} mg/l N (P {:.0} PET {:.0} surplus {:.0} mm/yr in the spin-up, {running:.0} at the end, leaching factor {:.2})",
            gw_sum[k].0 / gw_sum[k].1.max(1.0),
            w[0],
            w[1],
            w[2],
            f
        );
    }
    if let Some((k, a)) = acc {
        let label = format!("{k}{}", if yearly { " " } else { "s" });
        line(label.clone(), &a);
        budget_lines.push(budget_line(&label, &a));
    }
    println!(
        "period | levy tariff power disaster | network works grants outbreak admin staff flood drought other interest (MEUR/yr) | debt"
    );
    for l in &budget_lines {
        println!("{l}");
    }
    println!(
        "{} seasons in {:.0} s",
        c.state().season,
        started.elapsed().as_secs_f64()
    );
}

/// Passive player: plays the campaign without decisions and prints the budget lines per year
/// (revenue and every cost line in million EUR, the debt at the end of the year, the largest
/// flood of the year). Needs the exported package (`UPSTREAM_DATA`, default
/// `data/export/ybbs-opponitz`); run with `UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_BUDGET_YEARS=71
/// cargo test --release -p upstream-godot real_campaign_budget -- --include-ignored --nocapture`
/// (years default 20). The numbers are in docs/validation.md (Budget of a passive player).
#[test]
#[ignore = "needs the exported game package"]
fn real_campaign_budget_of_a_passive_player() {
    use upstream_game::economy::BudgetReport;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/ybbs-opponitz"));
    let years: usize = std::env::var("UPSTREAM_BUDGET_YEARS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    let add = |a: &mut BudgetReport, b: &BudgetReport| {
        a.tax_revenue += b.tax_revenue;
        a.tariff_revenue += b.tariff_revenue;
        a.network_opex += b.network_opex;
        a.works_opex += b.works_opex;
        a.grants += b.grants;
        a.outbreak_response += b.outbreak_response;
        a.administration += b.administration;
        a.research_staff += b.research_staff;
        a.flood_repair += b.flood_repair;
        a.drought_response += b.drought_response;
        a.project_opex += b.project_opex + b.maintenance + b.construction;
        a.enforcement += b.enforcement + b.admin + b.research + b.side_payments;
        a.interest += b.interest;
        a.debt_after = b.debt_after;
    };
    println!(
        "year revenue (levy tariff) | network works grants outbreak admin research flood drought other interest | balance debt | worst flood (T years) | outstanding grants"
    );
    let mut acc: Option<(i32, BudgetReport, f64)> = None;
    // Total flood damage of the year (all payers) and GDP at the end of it, million EUR.
    let (mut damage, mut gdp) = (0.0_f64, 0.0_f64);
    let print = |y: i32, b: &BudgetReport, worst: f64, outstanding: f64, damage: f64, gdp: f64| {
        println!(
            "{y} damage {damage:7.0} gdp {gdp:8.0} {:6.1} ({:5.1} {:6.1}) | {:6.1} {:5.1} {:5.1} {:5.1} {:5.1} {:5.1} {:6.1} {:5.1} {:5.1} {:5.1} | {:+6.1} {:8.1} | {worst:6.0} | {outstanding:6.1}",
            b.revenue(),
            b.tax_revenue,
            b.tariff_revenue,
            b.network_opex,
            b.works_opex,
            b.grants,
            b.outbreak_response,
            b.administration,
            b.research_staff,
            b.flood_repair,
            b.drought_response,
            b.project_opex + b.enforcement,
            b.interest,
            b.revenue()
                - b.cost()
                - b.maintenance
                - b.construction
                - b.admin
                - b.research
                - b.side_payments,
            b.debt_after,
        );
    };
    let mut first = true;
    for _ in 0..years * 4 {
        if c.state().status != GameStatus::Running {
            println!("game over: {:?}", c.state().status);
            break;
        }
        let Ok(out) = c.advance(&mut g).cloned() else {
            break;
        };
        let (y, b) = (out.year, out.turn.budget);
        let season_damage: f64 = out.turn.floods.iter().map(|f| f.damage_meur).sum();
        gdp = c.state().gdp_meur_year;
        if std::env::var_os("UPSTREAM_FLOOD_DEBUG").is_some() {
            let mut fl = out.turn.floods.clone();
            fl.sort_by(|a, b| b.damage_meur.total_cmp(&a.damage_meur));
            for f in fl.iter().take(4) {
                println!(
                    "  flood {} s{} unit {} peak {:.1} T {:.1} depth {:.2} people {:.0} damage {:.1}",
                    out.year,
                    c.state().season,
                    f.unit,
                    f.peak_m3s,
                    f.return_years,
                    f.depth_m,
                    f.people,
                    f.damage_meur
                );
            }
        }
        let worst = out
            .turn
            .floods
            .iter()
            .map(|f| f.return_years)
            .fold(0.0, f64::max);
        let ratio = {
            let rows = c.demand_now(&g);
            let prot = c.protection_m3s(&rows);
            let mut r: f64 = 0.0;
            for day in &out.report.daily_unit_outflow_m3s {
                for (u, q) in day.iter().enumerate() {
                    if prot[u] > 0.0 {
                        r = r.max(q / prot[u]);
                    }
                }
            }
            r
        };
        if std::env::var_os("UPSTREAM_BUDGET_DEBUG").is_some() {
            let short: Vec<String> = out
                .supply
                .units
                .iter()
                .filter(|u| u.reliability() < 0.999)
                .map(|u| format!("u{} {:.3} {}", u.unit, u.reliability(), u.why))
                .take(3)
                .collect();
            let sim_max = out
                .report
                .daily_discharge_m3s
                .iter()
                .copied()
                .fold(0.0, f64::max);
            let obs_max = out
                .report
                .daily_observed_m3s
                .iter()
                .copied()
                .filter(|v| v.is_finite())
                .fold(0.0, f64::max);
            println!(
                "  {} peak/protection {ratio:.2} outlet sim {sim_max:.0} obs {obs_max:.0} drought {:.2} {:?}",
                out.year, b.drought_response, short
            );
        }
        if first {
            let rows = c.demand_now(&g);
            for u in 0..c.units() {
                if let Some(gm) = c.flood_statistics(u) {
                    print!("u{u} Q30 {:.1} ", gm.quantile(30.0));
                }
            }
            println!();
            println!(
                "scale {:.0}, flood scale {:.1}, units {}",
                c.scale(&rows),
                upstream_game::mandatory::flood_scale(c.config(), c.scale(&rows)),
                c.units()
            );
            first = false;
        }
        match &mut acc {
            Some((yy, a, w)) if *yy == y => {
                damage += season_damage;
                add(a, &b);
                *w = w.max(worst);
            }
            _ => {
                if let Some((yy, a, w)) = &acc {
                    print(*yy, a, *w, c.state().grants.outstanding_meur(), damage, gdp);
                    damage = 0.0;
                }
                let mut a = BudgetReport::default();
                add(&mut a, &b);
                damage += season_damage;
                acc = Some((y, a, worst));
            }
        }
    }
    if let Some((yy, a, w)) = &acc {
        print(*yy, a, *w, c.state().grants.outstanding_meur(), damage, gdp);
    }
    println!(
        "municipal works at country scale: added since the start {:.0} m3/day",
        c.state().grants.works_added_total_m3d
    );
    if std::env::var_os("UPSTREAM_PROJECT_DEBUG").is_some() {
        println!("projects at the end: {}", c.state().projects.len());
        for p in c.state().projects.iter().take(15) {
            println!("  {p:?}");
        }
    }
}

/// Time per season of a real package: the campaign turn (`Campaign::advance`: hydrology, water
/// use, quality and health chain, society) after loading and spin-up. Needs the exported package
/// (`UPSTREAM_DATA`); run with `UPSTREAM_DATA=data/export/austria cargo test --release -p
/// upstream-godot real_campaign_season_time -- --include-ignored --nocapture`. Prints the load
/// time and the mean, minimum and maximum milliseconds of `UPSTREAM_BENCH_SEASONS` seasons (default 8),
/// the time of one action preview and the peak resident memory.
#[test]
#[ignore = "needs the exported game package"]
fn real_campaign_season_time() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/ybbs-opponitz"));
    let seasons: usize = std::env::var("UPSTREAM_BENCH_SEASONS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    let started = std::time::Instant::now();
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    println!(
        "{}: {} units, load and spin-up {:.1} s",
        dir.display(),
        c.units(),
        started.elapsed().as_secs_f64()
    );
    let mut ms = Vec::new();
    for _ in 0..seasons {
        if c.state().status != GameStatus::Running {
            break;
        }
        let t = std::time::Instant::now();
        c.advance(&mut g).unwrap();
        ms.push(t.elapsed().as_secs_f64() * 1e3);
    }
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    let min = ms.iter().copied().fold(f64::INFINITY, f64::min);
    let max = ms.iter().copied().fold(0.0, f64::max);
    println!(
        "season time over {} seasons: mean {mean:.1} ms, min {min:.1} ms, max {max:.1} ms",
        ms.len()
    );
    // Preview of a build action (the ghost bands of a reservoir in the first unit that takes one),
    // the ensemble the player waits for before building.
    for unit in 0..c.units() {
        let action = Action::Reservoir {
            unit,
            capacity_m3: 2.0e6,
        };
        let t = std::time::Instant::now();
        if c.preview(&g, &action).is_ok() {
            println!(
                "preview of a reservoir in unit {unit}: {:.0} ms",
                t.elapsed().as_secs_f64() * 1e3
            );
            break;
        }
    }
    // Peak resident memory of the process (Linux).
    if let Ok(status) = std::fs::read_to_string("/proc/self/status")
        && let Some(line) = status.lines().find(|l| l.starts_with("VmHWM"))
    {
        println!("peak memory {}", line.trim_start_matches("VmHWM:").trim());
    }
}

/// Validation of the quality chain and the water bodies of a real package against observations: plays the
/// campaign from its start to the end of 2019 without player action and samples the true state at the end of
/// every season. Prints, and writes to `UPSTREAM_VALIDATION_OUT` (folder, optional):
/// - river nitrate 2015-2019 against the mean of the monitoring stations of the Nitrate Directive report
///   (`UPSTREAM_NITRATE_OBS`: CSV of `pipeline/quality_obs_nitrate_at.py` with `unit` and `no3_mean_mg_l`):
///   per station the simulated mean of the season-end samples (mg NO3/L, nitrogen times 4.43);
/// - river temperature 2000-2019 against the monthly means of the eHYD gauges (`UPSTREAM_WT_OBS`: folder
///   of `pipeline/quality_obs_ehyd_wt.py`, `stations.csv` with `unit` and `csv`): the season-end value
///   against the observed mean of its month;
/// - the filling of the reservoirs by season (stored volume over the full volume of every placed
///   reservoir, 1990-2019).
///
/// Needs the exported package (`UPSTREAM_DATA`); run with `UPSTREAM_DEV_KEEP_OFFICE=1 cargo test --release
/// -p upstream-godot real_campaign_quality_validation -- --include-ignored --nocapture`.
#[test]
#[ignore = "needs the exported game package"]
fn real_campaign_quality_validation() {
    use std::collections::BTreeMap;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/ybbs-opponitz"));
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    let units = c.units();
    let read_csv = |path: &std::path::Path| -> Vec<BTreeMap<String, String>> {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let mut lines = text.lines();
        let header: Vec<String> = lines
            .next()
            .unwrap_or("")
            .split(',')
            .map(str::to_string)
            .collect();
        lines
            .map(|l| {
                header
                    .iter()
                    .cloned()
                    .zip(l.split(',').map(str::to_string))
                    .collect()
            })
            .collect()
    };
    let nitrate_obs = std::env::var("UPSTREAM_NITRATE_OBS")
        .map(|p| read_csv(std::path::Path::new(&p)))
        .unwrap_or_default();
    let wt_dir = std::env::var("UPSTREAM_WT_OBS")
        .ok()
        .map(std::path::PathBuf::from);
    // Observed monthly water temperature per unit: (unit, year, month) -> value.
    let mut wt_obs: BTreeMap<(usize, i32, u32), Vec<f64>> = BTreeMap::new();
    if let Some(d) = &wt_dir {
        // Station names may hold commas: unit and file are the last two fields.
        let list = std::fs::read_to_string(d.join("stations.csv")).unwrap_or_default();
        for line in list.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            let (Some(csv), Some(Ok(unit))) = (
                f.last(),
                f.get(f.len().saturating_sub(2)).map(|u| u.parse::<usize>()),
            ) else {
                continue;
            };
            for r in read_csv(&d.join(csv)) {
                let (Some(date), Some(v)) = (r.get("date"), r.get("value_c")) else {
                    continue;
                };
                let (Ok(y), Ok(m), Ok(v)) = (date[0..4].parse(), date[5..7].parse(), v.parse())
                else {
                    continue;
                };
                wt_obs.entry((unit, y, m)).or_default().push(v);
            }
        }
    }
    let mut n_sum = vec![0.0; units];
    let mut n_count = vec![0usize; units];
    let mut wt_pairs: Vec<(f64, f64)> = Vec::new();
    let mut fill: BTreeMap<&'static str, (f64, f64)> = BTreeMap::new();
    let capacity: Vec<Option<f64>> = (0..units)
        .map(|u| {
            g.landscape
                .as_ref()
                .and_then(|l| l.water_body_record(u))
                .filter(|r| r.kind.name() == "reservoir")
                .map(|r| r.volume_m3)
        })
        .collect();
    loop {
        if c.state().status != GameStatus::Running {
            println!("campaign ended: {:?}", c.state().status);
            break;
        }
        let out = c.advance(&mut g).unwrap();
        let (year, season) = (out.year, out.season);
        let Some(end) = g.current_date() else { break };
        let Some(t) = g.last_truth() else { continue };
        if (2015..=2019).contains(&year) {
            for (u, conc) in t.concentration.iter().enumerate() {
                n_sum[u] += conc.n;
                n_count[u] += 1;
            }
        }
        if (2000..=2019).contains(&year) {
            let last = if end.month == 1 {
                (end.year - 1, 12)
            } else {
                (end.year, end.month - 1)
            };
            for (u, conc) in t.concentration.iter().enumerate() {
                if let Some(v) = wt_obs.get(&(u, last.0, last.1)) {
                    wt_pairs.push((conc.temp_c, v.iter().sum::<f64>() / v.len() as f64));
                }
            }
        }
        if (1990..=2019).contains(&year) {
            let e = fill.entry(season.name()).or_insert((0.0, 0.0));
            for (u, cap) in capacity.iter().enumerate() {
                if let (Some(cap), Some(Some(v))) = (cap, t.waterbody_storage_m3.get(u)) {
                    e.0 += v;
                    e.1 += cap;
                }
            }
        }
        if end.year > 2019 && end.month >= 3 {
            break;
        }
    }
    let mut lines = String::from("code,unit,obs_no3_mg_l,sim_no3_mg_l\n");
    let mut pairs = Vec::new();
    for s in &nitrate_obs {
        let u: usize = s["unit"].parse().unwrap();
        if n_count[u] == 0 {
            continue;
        }
        let sim = upstream_sim::quality::aquifer::nitrate_n_to_no3(n_sum[u] / n_count[u] as f64);
        let obs: f64 = s["no3_mean_mg_l"].parse().unwrap();
        lines.push_str(&format!("{},{u},{obs:.2},{sim:.2}\n", s["code"]));
        pairs.push((sim, obs));
    }
    let stats = |p: &[(f64, f64)]| {
        let n = p.len() as f64;
        let (ms, mo) = (
            p.iter().map(|x| x.0).sum::<f64>() / n,
            p.iter().map(|x| x.1).sum::<f64>() / n,
        );
        let cov = p.iter().map(|x| (x.0 - ms) * (x.1 - mo)).sum::<f64>();
        let vs = p.iter().map(|x| (x.0 - ms).powi(2)).sum::<f64>();
        let vo = p.iter().map(|x| (x.1 - mo).powi(2)).sum::<f64>();
        let rmse = (p.iter().map(|x| (x.0 - x.1).powi(2)).sum::<f64>() / n).sqrt();
        let mut ratio: Vec<f64> = p.iter().filter(|x| x.1 > 0.0).map(|x| x.0 / x.1).collect();
        ratio.sort_by(f64::total_cmp);
        let median = ratio.get(ratio.len() / 2).copied().unwrap_or(f64::NAN);
        (p.len(), ms, mo, cov / (vs * vo).sqrt(), rmse, median)
    };
    if !pairs.is_empty() {
        let (n, ms, mo, r, rmse, med) = stats(&pairs);
        println!(
            "nitrate 2015-2019, {n} stations: mean sim {ms:.2} obs {mo:.2} mg NO3/L, r {r:.2}, RMSE {rmse:.2}, median sim/obs {med:.2}"
        );
    }
    if !wt_pairs.is_empty() {
        let (n, ms, mo, r, rmse, _) = stats(&wt_pairs);
        println!(
            "river temperature 2000-2019, {n} station-seasons: mean sim {ms:.2} obs {mo:.2} degC, r {r:.2}, RMSE {rmse:.2} K"
        );
    }
    for (s, (v, cap)) in &fill {
        if *cap > 0.0 {
            println!("reservoir filling {s} 1990-2019: {:.0} %", 100.0 * v / cap);
        }
    }
    if let Ok(out) = std::env::var("UPSTREAM_VALIDATION_OUT") {
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(std::path::Path::new(&out).join("nitrate.csv"), lines).unwrap();
    }
}

/// Supply of the largest towns of a real package without player action: per unit (the 15 units with
/// the most people) the requested and delivered water over `UPSTREAM_SUPPLY_FROM`..`UPSTREAM_SUPPLY_TO`
/// (default 2001-2010) with the main shortage cause of the last season, and the national volumes per
/// year by sector (household and industry are the billed volume). Needs the exported package
/// (`UPSTREAM_DATA`); run with `UPSTREAM_DEV_KEEP_OFFICE=1 cargo test --release -p upstream-godot
/// real_campaign_supply -- --include-ignored --nocapture`.
#[test]
#[ignore = "needs the exported game package"]
fn real_campaign_supply_of_the_largest_units() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/ybbs-opponitz"));
    let year = |k: &str, d: i32| -> i32 {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let (y0, y1) = (
        year("UPSTREAM_SUPPLY_FROM", 2001),
        year("UPSTREAM_SUPPLY_TO", 2010),
    );
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    let units = c.units();
    let rows = c.demand_now(&g);
    let mut order: Vec<usize> = (0..units).collect();
    order.sort_by(|a, b| rows[*b].population.total_cmp(&rows[*a].population));
    let mut req = vec![0.0; units];
    let mut del = vec![0.0; units];
    let mut why = vec![String::new(); units];
    let mut sectors: std::collections::BTreeMap<String, (f64, f64)> = Default::default();
    loop {
        if c.state().status != GameStatus::Running {
            println!("campaign ended: {:?}", c.state().status);
            break;
        }
        let out = c.advance(&mut g).unwrap();
        if out.year > y1 {
            break;
        }
        if out.year < y0 {
            continue;
        }
        for u in &out.supply.units {
            req[u.unit] += u.requested_m3;
            del[u.unit] += u.delivered_m3;
            if !u.why.is_empty() {
                why[u.unit].clone_from(&u.why);
            }
        }
        for s in &out.supply.sectors {
            let e = sectors.entry(format!("{:?}", s.sector)).or_default();
            e.0 += s.requested_m3;
            e.1 += s.delivered_m3;
        }
    }
    let years = f64::from(y1 - y0 + 1);
    println!("unit population requested_Mm3/yr delivered_Mm3/yr reliability cause");
    for &u in order.iter().take(15) {
        println!(
            "{u:4} {:9.0} {:8.2} {:8.2} {:5.3} {}",
            rows[u].population,
            req[u] / years / 1e6,
            del[u] / years / 1e6,
            if req[u] > 0.0 { del[u] / req[u] } else { 1.0 },
            why[u]
        );
    }
    for (s, (r, d)) in &sectors {
        println!(
            "sector {s}: requested {:.0} Mm3/yr, delivered {:.0} Mm3/yr",
            r / years / 1e6,
            d / years / 1e6
        );
    }
}

/// The energy system on the exported package: the national hydropower follows the series of the
/// country run, the mix balances, a passive player keeps the emissions of the path, a carbon
/// price and the residual-flow law move them and the rivers. Run with `cargo test --release -p
/// upstream-godot real_campaign_energy -- --include-ignored --nocapture` (`UPSTREAM_DATA` as for
/// the other real-package tests).
#[test]
#[ignore = "needs the exported game package"]
fn real_campaign_energy_mix_and_levers() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/ybbs-opponitz"));
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    assert!(c.hydro.is_some(), "hydropower tables of the region");
    c.state.political_capital = 100.0;
    for _ in 0..8 {
        c.advance(&mut g).unwrap();
        c.state.status = GameStatus::Running;
    }
    let mix = c.state().energy.last().cloned().unwrap();
    let supply = mix.hydro_gwh
        + mix.wind_solar_gwh
        + mix.biomass_gwh
        + mix.thermal_gwh
        + mix.net_imports_gwh;
    assert!((supply - mix.demand_gwh - mix.pumped_loss_gwh).abs() < 1e-6);
    assert!(
        (mix.power_mt - mix.power_base_mt).abs() < 1e-9,
        "no lever, no change"
    );
    let hs = c.hydro.as_ref().unwrap().last.clone().unwrap();
    println!(
        "{} season {}: hydro {:.0} GWh (rest {:.0}), demand {:.0}, thermal {:.0}, imports {:.0}, power {:.2} Mt",
        mix.year,
        mix.season_in_year,
        mix.hydro_gwh,
        hs.rest_gwh,
        mix.demand_gwh,
        mix.thermal_gwh,
        mix.net_imports_gwh,
        mix.power_mt
    );
    assert!(mix.hydro_gwh > 500.0, "national hydropower in the 1950s");
    // The history runs forward in time, one entry per season.
    let t: Vec<f64> = c
        .energy_history()
        .iter()
        .map(|m| f64::from(m.year) + m.season_in_year as f64 / 4.0)
        .collect();
    assert!(
        t.windows(2).all(|w| (w[1] - w[0] - 0.25).abs() < 1e-9),
        "{t:?}"
    );
    assert_eq!(c.inputs().energy_emissions.multiplier(10.0), 1.0);
    // A carbon price and the strict residual-flow law.
    c.plan_policy("carbon_price", 100.0, None).unwrap();
    c.plan_policy("residual_flow", 1.0, None).unwrap();
    for _ in 0..16 {
        c.advance(&mut g).unwrap();
        c.state.status = GameStatus::Running;
    }
    let em = c.inputs().energy_emissions;
    println!("{em:?} multiplier at 40 Mt: {:.3}", em.multiplier(40.0));
    assert!(em.nonpower_cut > 0.0 && em.multiplier(40.0) < 1.0);
    let hs = c.hydro.as_ref().unwrap().last.clone().unwrap();
    assert!(
        hs.national_gwh < hs.national_ref_gwh,
        "the residual flow costs generation"
    );
}

/// The ecology model on the exported package: the natural reference runs, every reach gets a
/// class, the national shares add up, a fish pass at a barrier lifts its continuity. Run with
/// `cargo test --release -p upstream-godot real_campaign_ecology -- --include-ignored --nocapture`
/// (`UPSTREAM_DATA` as for the other real-package tests).
#[test]
#[ignore = "needs the exported game package"]
fn real_campaign_ecology_status() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/ybbs-opponitz"));
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    assert!(g.has_natural_reference());
    for _ in 0..8 {
        c.advance(&mut g).unwrap();
        c.state.status = GameStatus::Running;
    }
    let eco = c.ecology.as_ref().unwrap();
    let (_, last) = eco.history.last().unwrap();
    let total: f64 = last.class_share.iter().sum();
    assert!((total - 1.0).abs() < 1e-9, "{last:?}");
    println!(
        "class shares {:?}, good {:.2}, mean score {:.2}",
        last.class_share, last.good_share, last.mean_score
    );
    let mut limits: std::collections::BTreeMap<String, usize> = Default::default();
    for (u, s) in eco.status.iter().enumerate() {
        if let Some((e, _, _)) = s.limiting() {
            *limits.entry(e.name().to_string()).or_insert(0) += 1;
        }
        assert!(eco.classes[u].is_some());
    }
    println!("limiting elements: {limits:?}");
    println!("unit 0: {:?}", eco.status[0].elements);
    // The ecology index of the society crate follows the status.
    assert!((0.0..=1.0).contains(&last.mean_score));
    // A fish pass where there is a barrier.
    let barriers = c.barriers(&g);
    if let Some(u) = (0..barriers.len()).find(|&u| barriers[u] > 0 && c.owners.is_own(u)) {
        c.plan(
            &g,
            Action::FishPass {
                unit: u,
                barriers: 0.0,
            },
        )
        .unwrap();
        for _ in 0..12 {
            c.advance(&mut g).unwrap();
            c.state.status = GameStatus::Running;
        }
        let e = c.ecology.as_ref().unwrap();
        assert!(e.fish_passes[u] > 0, "the fish pass is in the model");
        println!("fish pass at unit {u}: status {:?}", e.status[u].elements);
    }
}

/// Whole-country validation of the ecological status per water body: plays the country package
/// passively to the end of 2019 (the monitoring years behind the NGP 2021), then scores every
/// NGP river water body with the simulated elements of the unit that holds most of its length
/// (flow, residual flow and peaking of the simulated plants, temperature and nutrients of the
/// quality chain, fine sediment) and its own survey (fish region, barriers, impoundments,
/// surveyed residual-flow and peaking reaches), and compares with the reported class.
///
/// Environment: `UPSTREAM_DATA` (the country package), `UPSTREAM_WATERBODIES` (the folder of
/// `pipeline/ecology_reaches.py --status`: `waterbodies.csv`, `waterbody_barriers.csv`);
/// optional `UPSTREAM_ECOLOGY_OUT` (folder for `waterbodies-simulated.csv`),
/// `UPSTREAM_ECOLOGY_BEFORE` (the unit classes of an earlier run, `unit,reported,simulated,...`,
/// scored on the same water bodies), `UPSTREAM_ECOLOGY_TUNE=1` (sets the survey thresholds on the
/// training half, half 0, by coordinate search and reports both halves), `UPSTREAM_ECOLOGY_YEAR`
/// (last year, default 2019) and `UPSTREAM_ECOLOGY_START` (first year, default that of the record).
/// Run with `cargo test --release -p upstream-godot real_country_ecology -- --include-ignored
/// --nocapture`.
#[test]
#[ignore = "needs the country package and the reported status"]
fn real_country_ecology_against_the_reported_status() {
    use upstream_sim::ecology::{self, Class, ReachInput, Survey, Thresholds};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (Ok(dir), Ok(wb_dir)) = (
        std::env::var("UPSTREAM_DATA"),
        std::env::var("UPSTREAM_WATERBODIES"),
    ) else {
        println!("set UPSTREAM_DATA and UPSTREAM_WATERBODIES");
        return;
    };
    let wb_dir = std::path::PathBuf::from(wb_dir);
    let started = std::time::Instant::now();
    let start_year = std::env::var("UPSTREAM_ECOLOGY_START")
        .ok()
        .and_then(|v| v.parse().ok());
    let (mut c, mut g) = Campaign::load_run(
        std::path::Path::new(&dir),
        &root.join("regions"),
        "austria",
        1,
        &upstream_game::modes::RunSetup {
            start_year,
            ..Default::default()
        },
        &crate::load_progress::Progress::none(),
    )
    .unwrap();
    c.ecology.as_mut().unwrap().keep_inputs = true;
    let last_year: i32 = std::env::var("UPSTREAM_ECOLOGY_YEAR")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2019);
    while g
        .current_date()
        .is_some_and(|d| d.season_year() <= last_year)
    {
        if c.advance(&mut g).is_err() {
            break;
        }
        c.state.status = GameStatus::Running;
    }
    println!(
        "played to {last_year} in {:.0} s (quality chain {}, sediment {})",
        started.elapsed().as_secs_f64(),
        g.basin().quality.is_some(),
        g.basin().sediment.is_some()
    );
    let eco = c.ecology.as_ref().unwrap();
    let t0 = eco.thresholds.clone();

    // The water bodies and their survey.
    let table = std::fs::read_to_string(wb_dir.join("waterbodies.csv")).unwrap();
    let barriers = std::fs::read_to_string(wb_dir.join("waterbody_barriers.csv")).unwrap();
    let surveys = crate::ecology_game::parse_rows(&table, &barriers, "wb").unwrap();
    struct Body {
        wb: String,
        unit: usize,
        km: f64,
        reported: usize,
        assessment: String,
        half: usize,
        /// Catchment of the water body and at the outlet of its unit, km2.
        area_km2: f64,
        unit_km2: f64,
        survey: Survey,
        dynamic: ecology::ReachScore,
    }
    let mut lines = table.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    let col = |n: &str| header.iter().position(|h| *h == n).unwrap();
    let (cw, cu, ck, cr, ca, ch) = (
        col("wb"),
        col("unit"),
        col("length_km"),
        col("reported"),
        col("assessment"),
        col("half"),
    );
    let (c_area, c_up) = (col("area_km2"), col("unit_upstream_km2"));
    let mut bodies = Vec::new();
    for l in lines {
        let f: Vec<&str> = l.split(',').collect();
        let (Ok(unit), Ok(km), Ok(reported), Ok(half)) = (
            f[cu].parse::<usize>(),
            f[ck].parse::<f64>(),
            f[cr].parse::<usize>(),
            f[ch].parse::<usize>(),
        ) else {
            continue;
        };
        if unit >= c.units || !c.owners.is_own(unit) || eco.recent_inputs[unit].is_empty() {
            continue;
        }
        let survey = surveys.get(f[cw]).cloned().unwrap_or_default();
        // The simulated elements of the unit with the fish region of the water body.
        let region_only = Survey {
            fish_region: survey.fish_region,
            ..Survey::default()
        };
        let seasons: Vec<_> = eco.recent_inputs[unit]
            .iter()
            .map(|i| {
                ecology::score(
                    &ReachInput {
                        survey: Some(region_only.clone()),
                        ..i.clone()
                    },
                    &t0,
                )
            })
            .collect();
        bodies.push(Body {
            wb: f[cw].to_string(),
            unit,
            km,
            reported,
            assessment: f[ca].to_string(),
            half,
            area_km2: f[c_area].parse().unwrap_or(f64::NAN),
            unit_km2: f[c_up].parse().unwrap_or(f64::NAN),
            survey,
            dynamic: ecology::combine(&seasons, &t0),
        });
    }
    println!("{} water bodies on the player's units", bodies.len());

    // The class of a water body: one out, all out over the simulated and the survey elements. A
    // side stream of its unit (catchment below `main_share` of the unit's outlet catchment) takes
    // only the diffuse elements of the unit (nutrients, fine sediment): the simulated flow,
    // plants, temperature and floodplain are those of the unit's main river. The share 0.9 was
    // set on the training half among 0, 0.1, 0.25, 0.5, 0.75 and 0.9.
    let main_share: f64 = std::env::var("UPSTREAM_ECOLOGY_MAIN_SHARE")
        .ok()
        .and_then(|v| v.parse().ok())
        // Set on the training half (coordinate search below).
        .unwrap_or(0.9);
    let survey_score = |b: &Body, t: &Thresholds| {
        ecology::score(
            &ReachInput {
                survey: Some(b.survey.clone()),
                ..ReachInput::default()
            },
            t,
        )
    };
    // `riparian`: keep the riparian element of the unit where the simulation gave it (the rule of
    // the land levers: reaches with at least a fifth of field banks, capped at good without
    // strips); false: the element only where strips exist (none in a passive run).
    let classify_with =
        |b: &Body, t: &Thresholds, main: f64, riparian: bool| -> (Class, &'static str) {
            let s = survey_score(b, t);
            // A missing area counts as the main river.
            let on_main =
                b.area_km2.partial_cmp(&(main * b.unit_km2)) != Some(std::cmp::Ordering::Less);
            // With the combined index a side stream has its own corridor and barriers in it, and the
            // diffuse elements of the unit's river fit it worse than none (training half kappa
            // 0.40 against 0.44).
            let diffuse = t.combined.is_none();
            let mut all: Vec<_> = b
                .dynamic
                .elements
                .iter()
                .copied()
                .filter(|e| on_main || (diffuse && e.0.diffuse()))
                .filter(|e| riparian || e.0 != ecology::Element::Riparian)
                .collect();
            all.extend(s.deciding().copied());
            // Simulated and surveyed residual flow and peaking: the worse of the two.
            let worst = all.iter().map(|e| e.2).max().unwrap_or(Class::High);
            let lim = all.iter().find(|e| e.2 == worst).map_or("", |e| e.0.name());
            (worst, lim)
        };
    let classify_in = |b: &Body, t: &Thresholds, main: f64| classify_with(b, t, main, true);
    let classify = |b: &Body, t: &Thresholds| classify_in(b, t, main_share);
    type Confusion = [[f64; 5]; 5];
    let confusion = |pick: &dyn Fn(&Body) -> bool, class: &dyn Fn(&Body) -> Option<Class>| {
        let mut m: Confusion = [[0.0; 5]; 5];
        for b in bodies.iter().filter(|b| pick(b)) {
            if let Some(s) = class(b) {
                m[b.reported - 1][s as usize] += b.km;
            }
        }
        m
    };
    // Same class, within one, objective agreement, good or better reported and simulated (% of
    // the length), and the linearly weighted kappa (agreement beyond chance, 0 to 1).
    let measures = |m: &Confusion| -> [f64; 6] {
        let total: f64 = m.iter().flatten().sum::<f64>().max(1e-9);
        let rows: Vec<f64> = m.iter().map(|r| r.iter().sum::<f64>() / total).collect();
        let cols: Vec<f64> = (0..5)
            .map(|s| m.iter().map(|r| r[s]).sum::<f64>() / total)
            .collect();
        let (mut po, mut pe) = (0.0, 0.0);
        for r in 0..5usize {
            for s in 0..5 {
                let w = 1.0 - r.abs_diff(s) as f64 / 4.0;
                po += w * m[r][s] / total;
                pe += w * rows[r] * cols[s];
            }
        }
        let kappa = if pe < 1.0 {
            (po - pe) / (1.0 - pe)
        } else {
            0.0
        };
        let diag: f64 = (0..5).map(|k| m[k][k]).sum();
        let mut within = 0.0;
        let mut agree = 0.0;
        let (mut rep_good, mut sim_good) = (0.0, 0.0);
        for (r, row) in m.iter().enumerate() {
            for (s, v) in row.iter().enumerate() {
                if r.abs_diff(s) <= 1 {
                    within += v;
                }
                if (r <= 1) == (s <= 1) {
                    agree += v;
                }
                if r <= 1 {
                    rep_good += v;
                }
                if s <= 1 {
                    sim_good += v;
                }
            }
        }
        let p = [diag, within, agree, rep_good, sim_good].map(|v| 100.0 * v / total);
        [p[0], p[1], p[2], p[3], p[4], kappa]
    };
    let report = |name: &str, class: &dyn Fn(&Body) -> Option<Class>| {
        for (label, pick) in [
            (
                "training half",
                &(|b: &Body| b.half == 0) as &dyn Fn(&Body) -> bool,
            ),
            ("validation half", &|b: &Body| b.half == 1),
            ("validation half, measured (A)", &|b: &Body| {
                b.half == 1 && b.assessment == "A"
            }),
            ("all", &|_: &Body| true),
        ] {
            let m = confusion(pick, class);
            let x = measures(&m);
            println!(
                "{name}, {label}: same class {:.1} %, within one {:.1} %, objective agreement {:.1} %, good or better reported {:.1} % simulated {:.1} %, weighted kappa {:.3}, {:.0} km",
                x[0],
                x[1],
                x[2],
                x[3],
                x[4],
                x[5],
                m.iter().flatten().sum::<f64>()
            );
            if label != "validation half, measured (A)" {
                for (k, row) in m.iter().enumerate() {
                    println!(
                        "  {} {}",
                        k + 1,
                        row.iter().map(|v| format!("{v:8.0}")).collect::<String>()
                    );
                }
            }
        }
    };

    // Before: the unit classes of an earlier run on the same water bodies.
    if let Ok(p) = std::env::var("UPSTREAM_ECOLOGY_BEFORE") {
        let text = std::fs::read_to_string(p).unwrap();
        let mut before = std::collections::BTreeMap::new();
        for l in text.lines().skip(1) {
            let f: Vec<&str> = l.split(',').collect();
            if let (Ok(u), Ok(s)) = (f[0].parse::<usize>(), f[2].parse::<u8>()) {
                before.insert(u, Class::from_number(s).unwrap());
            }
        }
        report("before (unit classes of the earlier model)", &|b: &Body| {
            before.get(&b.unit).copied()
        });
    }
    report("reference: every water body moderate", &|_: &Body| {
        Some(Class::Moderate)
    });
    // Without the morphology element (its limits at infinity: every reach high in it).
    let mut no_morph = t0.clone();
    no_morph.morph_survey_limits = [f64::INFINITY; 4];
    no_morph.morph_index_limits = [f64::INFINITY; 4];
    no_morph.combined = None;
    report("without morphology", &|b: &Body| {
        Some(classify(b, &no_morph).0)
    });
    // Without the combined pressure index: every surveyed pressure scored by itself.
    let mut single = t0.clone();
    single.combined = None;
    report("without the combined pressure index", &|b: &Body| {
        Some(classify(b, &single).0)
    });
    {
        let (mut surveyed, mut index) = (0.0, 0.0);
        for b in &bodies {
            match b.survey.morphology(&t0) {
                Some((_, _, true)) => surveyed += b.km,
                Some((_, _, false)) => index += b.km,
                None => {}
            }
        }
        println!("morphology: surveyed on {surveyed:.0} km, corridor index on {index:.0} km");
    }
    report("thresholds of ecology.toml", &|b: &Body| {
        Some(classify(b, &t0).0)
    });
    // The riparian rule: decided on the training half (weighted kappa), reported on the other.
    let kappa_of = |riparian: bool, half: usize| {
        let m = confusion(&|b: &Body| b.half == half, &|b: &Body| {
            Some(classify_with(b, &t0, main_share, riparian).0)
        });
        measures(&m)[5]
    };
    let field_reaches = bodies
        .iter()
        .filter(|b| {
            b.dynamic
                .elements
                .iter()
                .any(|e| e.0 == ecology::Element::Riparian)
        })
        .map(|b| b.km)
        .sum::<f64>();
    println!(
        "riparian rule: the element on {field_reaches:.0} km; training half kappa with the field-bank rule {:.3}, strips only {:.3}; validation half {:.3} and {:.3}",
        kappa_of(true, 0),
        kappa_of(false, 0),
        kappa_of(true, 1),
        kappa_of(false, 1)
    );
    report("riparian element only where strips exist", &|b: &Body| {
        Some(classify_with(b, &t0, main_share, false).0)
    });

    // Coordinate search of the survey thresholds on the training half.
    let mut t = t0.clone();
    let mut tuned_main = main_share;
    if std::env::var("UPSTREAM_ECOLOGY_TUNE").is_ok_and(|v| v == "1") {
        // The thresholds of the single pressures only act without the combined index.
        t.combined = None;
        let objective_in = |t: &Thresholds, main: f64| -> f64 {
            let m = confusion(&|b: &Body| b.half == 0, &|b: &Body| {
                Some(classify_in(b, t, main).0)
            });
            // The weighted kappa: a higher share of the same class alone is reached by calling
            // every water body moderate (the most frequent reported class).
            100.0 * measures(&m)[5]
        };
        let small = [10u16, 30, 35, 45];
        let set_weight = |t: &mut Thresholds, w: f64| {
            for r in t
                .region_codes
                .iter_mut()
                .filter(|r| small.contains(&r.code))
            {
                r.barrier_weight = w;
            }
        };
        let mut main = main_share;
        let mut best = objective_in(&t, main);
        println!("tuning (weighted kappa x 100): start {best:.2}");
        for round in 0..3 {
            let before_round = best;
            for m in [0.0, 0.1, 0.25, 0.5, 0.75, 0.9] {
                let v = objective_in(&t, m);
                if v > best + 1e-9 {
                    best = v;
                    main = m;
                }
            }
            let objective = |t: &Thresholds| objective_in(t, main);
            // Weight of the barriers in the small fish regions (headwater and lowland brooks).
            for w in [0.0, 0.1, 0.25, 0.5, 0.75, 1.0] {
                let mut x = t.clone();
                set_weight(&mut x, w);
                let v = objective(&x);
                if v > best + 1e-9 {
                    best = v;
                    t = x;
                }
            }
            for k in 0..3 {
                for v in [
                    0.02, 0.05, 0.1, 0.2, 0.3, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 5.0, 8.0, 1e9,
                ] {
                    let mut x = t.clone();
                    x.survey_density[k] = v;
                    if x.survey_density.windows(2).any(|w| w[0] > w[1]) {
                        continue;
                    }
                    let o = objective(&x);
                    if o > best + 1e-9 {
                        best = o;
                        t = x;
                    }
                }
            }
            for k in 1..4 {
                for v in [0.0, 0.02, 0.05, 0.1, 0.2, 0.3, 0.5, 0.75, 1.0, 1e9] {
                    let mut x = t.clone();
                    x.impoundment[k] = v;
                    if x.impoundment.windows(2).any(|w| w[0] > w[1]) {
                        continue;
                    }
                    let o = objective(&x);
                    if o > best + 1e-9 {
                        best = o;
                        t = x;
                    }
                }
            }
            for v in [0.0, 0.02, 0.05, 0.1, 0.2, 0.3, 0.5] {
                let mut x = t.clone();
                x.survey_min_share = v;
                let o = objective(&x);
                if o > best + 1e-9 {
                    best = o;
                    t = x;
                }
            }
            // Morphology: the corridor index limits, the mean-class limits of the regional survey
            // and the coverage the survey needs.
            for k in 0..4 {
                for v in [
                    0.0, 0.05, 0.1, 0.15, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 1.0, 1.2, 1.5, 2.0,
                    1e9,
                ] {
                    let mut x = t.clone();
                    x.morph_index_limits[k] = v;
                    if x.morph_index_limits.windows(2).any(|w| w[0] > w[1]) {
                        continue;
                    }
                    let o = objective(&x);
                    if o > best + 1e-9 {
                        best = o;
                        t = x;
                    }
                }
                for v in [
                    1.05, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 2.75, 3.0, 3.25, 3.5, 4.0, 4.5, 1e9,
                ] {
                    let mut x = t.clone();
                    x.morph_survey_limits[k] = v;
                    if x.morph_survey_limits.windows(2).any(|w| w[0] > w[1]) {
                        continue;
                    }
                    let o = objective(&x);
                    if o > best + 1e-9 {
                        best = o;
                        t = x;
                    }
                }
            }
            for v in [0.25, 0.5, 0.75] {
                let mut x = t.clone();
                x.morph_survey_min_share = v;
                let o = objective(&x);
                if o > best + 1e-9 {
                    best = o;
                    t = x;
                }
            }
            println!(
                "round {round}: {best:.2}; main-river share {main}, small-region weight {}, density {:?}, impoundment {:?}, min share {}, morphology index {:?}, survey classes {:?}, survey coverage {}",
                t.region_codes
                    .iter()
                    .find(|r| r.code == 10)
                    .map_or(f64::NAN, |r| r.barrier_weight),
                t.survey_density,
                t.impoundment,
                t.survey_min_share,
                t.morph_index_limits,
                t.morph_survey_limits,
                t.morph_survey_min_share
            );
            if best <= before_round + 1e-9 {
                break;
            }
        }
        report("tuned on the training half", &|b: &Body| {
            Some(classify_in(b, &t, main).0)
        });
        tuned_main = main;
    }

    // Limiting elements and the table of the water bodies.
    let mut limits: std::collections::BTreeMap<&str, f64> = Default::default();
    let mut out =
        String::from("wb,unit,half,assessment,reported,simulated,limiting,length_km,elements\n");
    for b in &bodies {
        let (cls, lim) = classify_in(b, &t, tuned_main);
        // The class of every element, for the fit of the combined pressure index
        // (pipeline/ecology_pressure_fit.py --simulated).
        let on_main =
            b.area_km2.partial_cmp(&(tuned_main * b.unit_km2)) != Some(std::cmp::Ordering::Less);
        let survey = survey_score(b, &t);
        let elements: Vec<String> = b
            .dynamic
            .elements
            .iter()
            .filter(|_| on_main)
            .map(|e| format!("simulated {}={}", e.0.name(), e.2.number()))
            .chain(
                survey
                    .elements
                    .iter()
                    .map(|e| format!("{}={}", e.0.name(), e.2.number())),
            )
            .collect();
        *limits.entry(lim).or_default() += b.km;
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{:.2},{}\n",
            b.wb,
            b.unit,
            b.half,
            b.assessment,
            b.reported,
            cls.number(),
            lim,
            b.km,
            elements.join(";")
        ));
    }
    println!("limiting elements (km): {limits:?}");
    if let Ok(p) = std::env::var("UPSTREAM_ECOLOGY_OUT") {
        let p = std::path::PathBuf::from(p);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("waterbodies-simulated.csv"), out).unwrap();
        // The unit classes of this run (for a later before/after comparison).
        let mut units = String::from("unit,reported,simulated\n");
        for (u, cl) in eco.classes.iter().enumerate() {
            if let Some(cl) = cl {
                units.push_str(&format!("{u},,{}\n", cl.number()));
            }
        }
        std::fs::write(p.join("units-simulated.csv"), units).unwrap();
    }
}

/// Whole-country hindcast of the food system: plays the country package passively to the end of
/// 2020 and compares the simulated harvest years with the FAOSTAT record (`food_history.csv`):
/// the yield anomaly of every group with crops against the record's production over its trend
/// (correlation, the drought years), and the virtual water of production, imports and exports.
/// Needs `UPSTREAM_DATA` (a country package with the irrigation component); writes the years to
/// `UPSTREAM_FOOD_OUT` when set. Run with `cargo test --release -p upstream-godot
/// real_country_food -- --include-ignored --nocapture`.
#[test]
#[ignore = "needs the country package"]
fn real_country_food_hindcast() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let Ok(dir) = std::env::var("UPSTREAM_DATA") else {
        println!("set UPSTREAM_DATA");
        return;
    };
    let started = std::time::Instant::now();
    let (mut c, mut g) = Campaign::load(
        std::path::Path::new(&dir),
        &root.join("regions"),
        "austria",
        1,
    )
    .unwrap();
    let last_year: i32 = std::env::var("UPSTREAM_FOOD_YEAR")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2020);
    while g
        .current_date()
        .is_some_and(|d| d.season_year() <= last_year)
    {
        if c.advance(&mut g).is_err() {
            break;
        }
        c.state.status = GameStatus::Running;
    }
    let f = c.cfg.food.as_ref().unwrap();
    let years = &c.state.food.years;
    println!(
        "played to {last_year} in {:.0} s: {} harvest years, irrigated {:.0} ha",
        started.elapsed().as_secs_f64(),
        years.len(),
        years.last().map_or(0.0, |y| y.irrigated_ha)
    );
    let mut out = String::from(
        "year,group,production_t,record_t,trend_t,anomaly,record_anomaly,import_t,record_import_t,export_t,record_export_t\n",
    );
    let corr = |a: &[f64], b: &[f64]| -> f64 {
        let n = a.len() as f64;
        let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
        let cov: f64 = a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum();
        let va: f64 = a.iter().map(|x| (x - ma).powi(2)).sum();
        let vb: f64 = b.iter().map(|y| (y - mb).powi(2)).sum();
        cov / (va * vb).sqrt()
    };
    for (k, def) in f.params.groups.iter().enumerate() {
        let (mut sim, mut rec, mut lines) = (Vec::new(), Vec::new(), Vec::new());
        for y in years.iter().filter(|y| f.history.contains_key(&y.year)) {
            let r = &f.history[&y.year][k];
            let gy = &y.groups[k];
            out.push_str(&format!(
                "{},{},{:.0},{:.0},{:.0},{:.4},{:.4},{:.0},{:.0},{:.0},{:.0}\n",
                y.year,
                def.id,
                gy.production_t,
                r.production_t,
                r.trend_t,
                gy.yield_anomaly,
                r.production_t / r.trend_t.max(1.0),
                gy.import_t,
                r.import_t,
                gy.export_t,
                r.export_t
            ));
            if def.crops.is_empty() || r.trend_t <= 0.0 {
                continue;
            }
            sim.push(gy.yield_anomaly);
            rec.push(r.production_t / r.trend_t);
            lines.push((y.year, gy.yield_anomaly, r.production_t / r.trend_t));
        }
        if sim.len() < 5 {
            continue;
        }
        let pick = |yr: i32| {
            lines
                .iter()
                .find(|l| l.0 == yr)
                .map_or("-".to_string(), |l| format!("{:.2}/{:.2}", l.1, l.2))
        };
        let modern: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].0 >= 1991).collect();
        let sm: Vec<f64> = modern.iter().map(|&i| sim[i]).collect();
        let rm: Vec<f64> = modern.iter().map(|&i| rec[i]).collect();
        println!(
            "{:12} {} years: r {:.2} (1991-: r {:.2}); sd sim {:.3} record {:.3}; simulated/record 1992 {}, 2003 {}, 2012 {}, 2015 {}, 2018 {}",
            def.id,
            sim.len(),
            corr(&sim, &rec),
            corr(&sm, &rm),
            {
                let m = sim.iter().sum::<f64>() / sim.len() as f64;
                (sim.iter().map(|x| (x - m).powi(2)).sum::<f64>() / sim.len() as f64).sqrt()
            },
            {
                let m = rec.iter().sum::<f64>() / rec.len() as f64;
                (rec.iter().map(|x| (x - m).powi(2)).sum::<f64>() / rec.len() as f64).sqrt()
            },
            pick(1992),
            pick(2003),
            pick(2012),
            pick(2015),
            pick(2018)
        );
    }
    // Virtual water: the simulated domestic footprint against the record's global averages.
    for (from, to) in [(1996, 2005), (2011, 2020)] {
        let sel: Vec<_> = years
            .iter()
            .filter(|y| y.year >= from && y.year <= to)
            .collect();
        if sel.is_empty() {
            continue;
        }
        let n = sel.len() as f64;
        let mean = |k: fn(&upstream_game::food::FoodYear) -> f64| {
            sel.iter().map(|y| k(y)).sum::<f64>() / n / 1e9
        };
        let rec = |k: fn(&upstream_game::food::Row) -> f64| {
            sel.iter()
                .map(|y| {
                    f.history
                        .get(&y.year)
                        .map_or(0.0, |rows| rows.iter().map(k).sum::<f64>())
                })
                .sum::<f64>()
                / n
                / 1e9
        };
        let wf = mean(|y| y.wf_production_total());
        let blue = mean(|y| y.wf_production_m3[1]);
        let vi = mean(|y| y.vw_import_total());
        let ve = mean(|y| y.vw_export_total());
        let pop = c.state.population.max(1.0);
        println!(
            "{from}-{to}: production footprint {wf:.2} km3 (blue {blue:.3}; record at global averages {:.2}), virtual water import {vi:.2} (record {:.2}), export {ve:.2} (record {:.2}) km3; consumption {:.2} km3 = {:.0} l per person and day; dependence {:.2}; self-sufficiency {:.2}",
            rec(|r| r.vw_production.iter().sum()),
            rec(|r| r.vw_import.iter().sum()),
            rec(|r| r.vw_export.iter().sum()),
            wf + vi - ve,
            (wf + vi - ve) * 1e12 / pop / 365.0,
            sel.iter().map(|y| y.dependence).sum::<f64>() / n,
            sel.iter().map(|y| y.self_sufficiency).sum::<f64>() / n
        );
    }
    let spikes: Vec<i32> = years.iter().filter(|y| y.spike).map(|y| y.year).collect();
    println!("price spikes: {spikes:?}");
    if let Ok(p) = std::env::var("UPSTREAM_FOOD_OUT") {
        std::fs::write(p, out).unwrap();
    }
    assert!(!years.is_empty());
}

/// Hazard hindcast on the country package: plays passively to the end of 2020 and lists per
/// winter the river ice of the Danube reaches (own units with a mean flow above 1000 m3/s) and of
/// all reaches, the ice jams, and per year the debris-flow and avalanche triggers, for the
/// comparison with known Austrian ice winters and hazard years. Needs `UPSTREAM_DATA`; writes the
/// table to `UPSTREAM_HAZARD_OUT` when set. Run with `cargo test --release -p upstream-godot
/// real_country_hazard_hindcast -- --include-ignored --nocapture`.
#[test]
#[ignore = "needs the country package"]
fn real_country_hazard_hindcast() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let Ok(dir) = std::env::var("UPSTREAM_DATA") else {
        println!("set UPSTREAM_DATA");
        return;
    };
    let (mut c, mut g) = Campaign::load(
        std::path::Path::new(&dir),
        &root.join("regions"),
        "austria",
        1,
    )
    .unwrap();
    assert!(g.has_hazards());
    let danube: Vec<usize> = (0..c.units)
        .filter(|&u| {
            c.owners.is_own(u) && c.mean_outflow_m3s.get(u).copied().unwrap_or(0.0) > 1000.0
        })
        .collect();
    println!("Danube reaches: {} units", danube.len());
    // The Danube reach with the largest flow logs its days for the sweep of the freeze-up rule.
    let probe = *danube
        .iter()
        .max_by(|a, b| c.mean_outflow_m3s[**a].total_cmp(&c.mean_outflow_m3s[**b]))
        .unwrap();
    g.hazards_mut().unwrap().probe = Some(probe);
    // Winter (label year of the December-February season) -> Danube ice days (max over the
    // reaches), Danube max cm, units with ice, ice jams; year -> debris flows, avalanches.
    let mut winters: std::collections::BTreeMap<i32, (u32, f64, usize, usize)> = Default::default();
    let mut years: std::collections::BTreeMap<i32, (usize, usize, usize)> = Default::default();
    while g.current_date().is_some_and(|d| d.season_year() <= 2020) {
        if c.advance(&mut g).is_err() {
            break;
        }
        c.state.status = GameStatus::Running;
    }
    let h = c.hazards.as_ref().unwrap();
    let winter_of = |d: &crate::calendar::Date| if d.month >= 9 { d.year + 1 } else { d.year };
    for (start, days, max) in &h.ice {
        let w = winters.entry(winter_of(start)).or_default();
        for &u in &danube {
            w.0 = w.0.max(days.get(u).copied().unwrap_or(0));
            w.1 = w.1.max(max.get(u).copied().unwrap_or(0.0));
        }
        w.2 = w.2.max(
            days.iter()
                .enumerate()
                .filter(|(u, d)| **d > 0 && c.owners.is_own(*u))
                .count(),
        );
    }
    for (d, e) in &h.events {
        let y = years.entry(d.year).or_default();
        match e.kind {
            upstream_sim::hazards::HazardKind::IceJam => {
                winters.entry(winter_of(d)).or_default().3 += 1
            }
            upstream_sim::hazards::HazardKind::DebrisFlow => y.0 += 1,
            upstream_sim::hazards::HazardKind::Avalanche => y.1 += 1,
        }
    }
    // Winters with an ice cover on the probe reach for several freeze-up sums (the rule's one
    // parameter): the frequency against the record of about ten frozen winters 1951-2016.
    let log = g.hazards_mut().unwrap().probe_log.clone();
    let base = g.hazards_mut().unwrap().params.clone();
    for fdd in [0.0, 25.0, 50.0, 75.0, 100.0, 150.0, 200.0, 300.0] {
        let p = upstream_sim::hazards::HazardParams {
            freeze_fdd: fdd,
            ..base.clone()
        };
        let mut ice = upstream_sim::hazards::Ice::default();
        let mut frozen: std::collections::BTreeSet<i32> = Default::default();
        for (y, m, w, a, q) in &log {
            ice.step(*w, *a, *q, &p);
            if ice.covered {
                frozen.insert(if *m >= 9 { y + 1 } else { *y });
            }
        }
        let in_period = frozen.iter().filter(|w| (1951..=2016).contains(*w)).count();
        println!(
            "probe unit {probe}, freeze_fdd {fdd}: {in_period} frozen winters 1951-2016: {:?}",
            frozen
        );
    }
    let mut out =
        String::from("winter,danube_ice_days,danube_ice_max_cm,units_with_ice,ice_jams\n");
    for (w, v) in &winters {
        out.push_str(&format!("{w},{},{:.1},{},{}\n", v.0, v.1, v.2, v.3));
    }
    out.push_str("year,debris_flow_triggers,avalanche_triggers\n");
    for (y, v) in &years {
        out.push_str(&format!("{y},{},{}\n", v.0, v.1));
    }
    let mut ranked: Vec<_> = winters.iter().collect();
    ranked.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(b.1.1.total_cmp(&a.1.1)));
    println!(
        "winters by Danube ice days: {:?}",
        ranked
            .iter()
            .take(15)
            .map(|(w, v)| (**w, v.0, v.1.round(), v.2))
            .collect::<Vec<_>>()
    );
    for w in [
        1954, 1956, 1963, 1985, 1987, 2006, 2012, 2017, 1975, 1990, 2007, 2014, 2016, 2020,
    ] {
        println!("winter {w}: {:?}", winters.get(&w));
    }
    let mut df: Vec<_> = years.iter().collect();
    df.sort_by_key(|(_, v)| std::cmp::Reverse(v.0));
    println!(
        "years by debris-flow triggers: {:?}",
        df.iter()
            .take(10)
            .map(|(y, v)| (**y, v.0))
            .collect::<Vec<_>>()
    );
    df.sort_by_key(|(_, v)| std::cmp::Reverse(v.1));
    println!(
        "years by avalanche triggers: {:?}",
        df.iter()
            .take(10)
            .map(|(y, v)| (**y, v.1))
            .collect::<Vec<_>>()
    );
    println!(
        "damaging hits {} (repair {:.0} MEUR): ice jams {}, debris flows {}, avalanches {}",
        h.hits.len(),
        h.hits.iter().map(|x| x.repair_meur).sum::<f64>(),
        h.hits
            .iter()
            .filter(|x| x.kind == upstream_sim::hazards::HazardKind::IceJam)
            .count(),
        h.hits
            .iter()
            .filter(|x| x.kind == upstream_sim::hazards::HazardKind::DebrisFlow)
            .count(),
        h.hits
            .iter()
            .filter(|x| x.kind == upstream_sim::hazards::HazardKind::Avalanche)
            .count()
    );
    if let Ok(p) = std::env::var("UPSTREAM_HAZARD_OUT") {
        std::fs::write(p, out).unwrap();
    }
}

/// Diagnostic: the quality state of one unit after every season (`UPSTREAM_DEBUG_UNIT`) of the first
/// `UPSTREAM_DEBUG_SEASONS` (default 12), printed from the year `UPSTREAM_DEBUG_FROM` on.
#[test]
#[ignore = "needs the exported game package"]
fn real_quality_state_of_a_unit() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/austria"));
    let number = |k: &str, d: usize| -> usize {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let u = number("UPSTREAM_DEBUG_UNIT", 0);
    let from = number("UPSTREAM_DEBUG_FROM", 0) as i32;
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    for _ in 0..number("UPSTREAM_DEBUG_SEASONS", 12) {
        let out = c.advance(&mut g).unwrap().clone();
        if out.year < from {
            continue;
        }
        let b = g.basin();
        let q = b.quality.as_ref().unwrap();
        let gw = q.groundwater.as_ref().unwrap();
        let w = &q.gw_water[u];
        println!(
            "{} {:?}: outflow {:.4} m3/s, nitrate {:.1} mg/l; reach storage {:.0} m3, reach N {:.0} g; local loads {:?}; leaching {:.0} g/day; cell N {:.0} g in {:.0} m3 ({:.1} mg/l; drain {:.0} recharge {:.0} pumping {:.0} m3/day), karst N {:.0} g",
            out.year,
            out.season,
            out.report.unit_outflow_m3s[u],
            out.report.unit_nitrate_n_mg_l[u],
            b.river.storage[u],
            q.river.state[u].mass.n_g,
            q.loads[u],
            gw.leaching_n_g_day[u],
            gw.cell[u].nitrate_n_g,
            w.cell_volume,
            gw.cell_concentration(u, w.cell_volume).0,
            w.cell_drain,
            w.cell_recharge,
            w.cell_pumping,
            gw.karst[u].nitrate_n_g,
        );
        let up: Vec<String> = (0..b.river.reaches.len())
            .filter(|&i| b.river.reaches[i].downstream == Some(u))
            .map(|i| {
                format!(
                    "unit {i}: {:.4} m3/s {:.1} mg/l",
                    out.report.unit_outflow_m3s[i], out.report.unit_nitrate_n_mg_l[i]
                )
            })
            .collect();
        println!(
            "  upstream {up:?}; water body at the end of the season {:.0} m3",
            b.river.waterbodies[u]
                .as_ref()
                .map_or(0.0, upstream_sim::lakes::Waterbody::storage_m3)
        );
    }
}

/// Diagnostic: annual maxima of one unit in the hydrology-alone run of the flood statistics
/// against the daily outflow of the campaign (`UPSTREAM_DEBUG_UNIT`, years
/// `UPSTREAM_DEBUG_YEARS`, default 8).
#[test]
#[ignore = "needs the exported game package"]
fn real_flood_maxima_of_a_unit() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/austria"));
    let u: usize = std::env::var("UPSTREAM_DEBUG_UNIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let years: usize = std::env::var("UPSTREAM_DEBUG_YEARS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    let (mut c, mut g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    let record = g.simulated_annual_maxima(years);
    println!(
        "record run maxima: {:?}",
        record[u]
            .iter()
            .map(|q| (q * 10.0).round() / 10.0)
            .collect::<Vec<_>>()
    );
    let mut year_max = std::collections::BTreeMap::<i32, f64>::new();
    for _ in 0..years * 4 {
        let out = c.advance(&mut g).unwrap().clone();
        let m = out
            .report
            .daily_unit_outflow_m3s
            .iter()
            .map(|d| d[u])
            .fold(0.0, f64::max);
        let e = year_max.entry(out.year).or_insert(0.0);
        *e = e.max(m);
    }
    println!("campaign maxima: {year_max:?}");
}

/// Diagnostic: spring flow and mean outflow of some units at the start (`UPSTREAM_DEBUG_UNITS`,
/// comma separated).
#[test]
#[ignore = "needs the exported game package"]
fn real_spring_flow_of_units() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/austria"));
    let units: Vec<usize> = std::env::var("UPSTREAM_DEBUG_UNITS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let (c, g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    for u in units {
        println!(
            "unit {u}: spring {:.0} m3/day, outflow {:.2} m3/s, mean outflow {:.2} m3/s, area {:.1} km2",
            g.start_spring_m3s()[u] * 86_400.0,
            g.start_outflow_m3s()[u],
            c.mean_outflow_m3s[u],
            g.package().reaches[u].area_km2
        );
    }
}

/// Diagnostic: the fitted annual maximum distribution of some units (`UPSTREAM_DEBUG_UNITS`,
/// comma separated): location, scale and shape and the flows of 2, 30 and 100 years, for the
/// comparison with the gauge statistics (docs/validation.md, Flood frequency by L-moments).
#[test]
#[ignore = "needs the exported game package"]
fn real_flood_quantiles_of_units() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/austria"));
    let units: Vec<usize> = std::env::var("UPSTREAM_DEBUG_UNITS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let (c, _g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    println!("unit,loc,scale,shape,hq2,hq30,hq100");
    for u in units {
        if let Some(f) = c.flood_statistics(u) {
            println!(
                "{u},{:.2},{:.2},{:.4},{:.1},{:.1},{:.1}",
                f.loc,
                f.scale,
                f.shape,
                f.quantile(2.0),
                f.quantile(30.0),
                f.quantile(100.0)
            );
        } else {
            println!("{u},,,,,,");
        }
    }
}

/// Diagnostic: the seepage-water concentration that carries the leaching of every unit down
/// (`GroundwaterQuality::carrier_cell_mg_l`): percentiles and the highest units (or the units of
/// `UPSTREAM_DEBUG_UNITS`) with their leaching and mean recharge.
#[test]
#[ignore = "needs the exported game package"]
fn real_nitrate_carriers() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/austria"));
    let (_c, g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    let b = g.basin();
    let gw = b
        .quality
        .as_ref()
        .and_then(|q| q.groundwater.as_ref())
        .unwrap();
    let area = |u: usize| b.river.reaches[u].area_km2;
    let mut rows: Vec<(usize, f64)> = gw
        .carrier_cell_mg_l
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, c)| c.is_finite())
        .collect();
    rows.sort_by(|a, b| a.1.total_cmp(&b.1));
    let pct = |p: f64| rows[((rows.len() - 1) as f64 * p) as usize].1;
    println!(
        "carrier mg/l N: p10 {:.1} p50 {:.1} p90 {:.1} p99 {:.1} max {:.1}; infinite {}",
        pct(0.1),
        pct(0.5),
        pct(0.9),
        pct(0.99),
        pct(1.0),
        gw.carrier_cell_mg_l.len() - rows.len()
    );
    let listed: Vec<usize> = std::env::var("UPSTREAM_DEBUG_UNITS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let shown: Vec<(usize, f64)> = if listed.is_empty() {
        rows.iter().rev().take(15).copied().collect()
    } else {
        listed
            .iter()
            .map(|&u| (u, gw.carrier_cell_mg_l[u]))
            .collect()
    };
    for &(u, c) in &shown {
        let leach = gw.leaching_n_g_day[u] * 365.0 / 1000.0 / (area(u) * 100.0);
        let rech = c.recip() * gw.leaching_n_g_day[u] * 365.0 / (area(u) * 1.0e6) * 1000.0;
        println!(
            "unit {u}: carrier {c:.1} mg/l, leaching {leach:.1} kg/ha/yr, recharge of the cell {rech:.1} mm/yr, area {:.1} km2",
            area(u)
        );
    }
}

/// Diagnostic: the water balance of some units (`UPSTREAM_DEBUG_UNITS`) on a copy of the spun-up
/// country basin, stepped with the package forcing over the spin-up year, 1961-1990 and 1993-2019:
/// precipitation (forcing), potential and actual evapotranspiration of the land-cover tiles, the
/// land runoff that enters the reach directly, the recharge of the aquifer cell, its drain and the
/// net lateral and pumped outflow (recharge - drain - storage change), all mm/yr over the unit,
/// with the unit's land parameters (docs/validation, recharge of the Pannonian lowland).
#[test]
#[ignore = "needs the exported game package"]
fn real_unit_water_balance() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("UPSTREAM_DATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("data/export/austria"));
    let units: Vec<usize> = std::env::var("UPSTREAM_DEBUG_UNITS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let (_c, g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
    let package = g.package();
    let mut b = g.basin().clone();
    b.quality = None;
    let last_year: i32 = std::env::var("UPSTREAM_LAST_YEAR")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2019);
    let periods = [(1950, 1950), (1961, 1990), (1993, last_year)];
    // Per period and unit: P, PET, ET, land runoff, recharge, drain, unit runoff, days, river
    // leakage.
    let mut acc = vec![vec![[0.0_f64; 9]; units.len()]; periods.len()];
    let first = package.dates[0];
    for (day, date) in package.dates.iter().enumerate() {
        if date.year > last_year {
            break;
        }
        let forcing = package.forcing(day);
        let d = b.step(&forcing);
        let et = b.landcover.as_ref().map(|l| l.last_et().to_vec());
        for (p, &(y0, y1)) in periods.iter().enumerate() {
            if date.year < y0 || date.year > y1 {
                continue;
            }
            for (k, &u) in units.iter().enumerate() {
                let a = &mut acc[p][k];
                let m3_per_mm = package.reaches[u].area_km2 * 1000.0;
                let drain = d.aquifer_drain_m3.get(u).copied().unwrap_or(0.0) / m3_per_mm;
                let spring = d.spring_mm.get(u).copied().unwrap_or(0.0) * package.karst_share[u];
                let unit_runoff = d.unit_runoff_mm.get(u).copied().unwrap_or(0.0);
                a[0] += forcing[u].precipitation;
                a[1] += forcing[u].pet;
                a[2] += et.as_ref().map_or(f64::NAN, |e| e[u]);
                a[3] += unit_runoff - drain - spring;
                a[4] += d.aquifer_recharge_mm.get(u).copied().unwrap_or(0.0);
                a[5] += drain;
                a[6] += unit_runoff;
                a[7] += 1.0;
                a[8] += d.aquifer_leak_mm.get(u).copied().unwrap_or(0.0);
            }
        }
    }
    let _ = first;
    // Countrywide: mean head below the drain level and mean outflow of every unit over the last
    // period (`UPSTREAM_HEADS_OUT`, CSV), for the losing reaches.
    if let Ok(path) = std::env::var("UPSTREAM_HEADS_OUT") {
        let n = package.units();
        let (mut dh, mut q, mut days) = (vec![0.0; n], vec![0.0; n], 0.0);
        let start = package
            .dates
            .iter()
            .position(|d| d.year >= 2010)
            .unwrap_or(0);
        let mut b2 = b.clone();
        for day in start..package.dates.len() {
            if package.dates[day].year > last_year {
                break;
            }
            let d = b2.step(&package.forcing(day));
            if let Some(a) = b2.aquifer.as_ref() {
                for u in 0..n {
                    dh[u] += a.head[u] - a.cells[u].drain_m;
                    q[u] += d.outflow[u];
                }
                days += 1.0;
            }
        }
        let mut out = String::from("unit,head_minus_drain_m,outflow_m3s,area_km2\n");
        for u in 0..n {
            out.push_str(&format!(
                "{u},{:.3},{:.3},{:.1}\n",
                dh[u] / days,
                q[u] / days,
                package.reaches[u].area_km2
            ));
        }
        std::fs::write(path, out).unwrap();
    }
    println!("unit,period,p,pet,et,land_runoff,recharge,drain,unit_runoff,leak");
    for (p, &(y0, y1)) in periods.iter().enumerate() {
        for (k, &u) in units.iter().enumerate() {
            let a = &acc[p][k];
            let yr = |v: f64| v / a[7].max(1.0) * 365.25;
            println!(
                "{u},{y0}-{y1},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0}",
                yr(a[0]),
                yr(a[1]),
                yr(a[2]),
                yr(a[3]),
                yr(a[4] - a[8]),
                yr(a[5]),
                yr(a[6]),
                yr(a[8])
            );
        }
    }
    let land = |u: usize| b.unit_land.as_ref().map_or(&b.params.land, |v| &v[u]);
    for &u in &units {
        let p = land(u);
        println!(
            "unit {u}: fc {:.0} lp {:.2} beta {:.2} k0 {:.2} k1 {:.1} k2 {:.0} uzl {:.1} perc {:.2} rain_corr {:.2} layers {} karst {:.2} area {:.0} km2",
            p.field_capacity,
            p.lp_ratio,
            p.beta,
            p.k0,
            p.k1,
            p.k2,
            p.upper_threshold,
            p.percolation,
            p.rain_correction,
            p.layers.is_some(),
            package.karst_share[u],
            package.reaches[u].area_km2
        );
        if let Some(l) = b.landcover.as_ref() {
            let shares: Vec<String> = l
                .classes()
                .iter()
                .zip(l.shares(u))
                .filter(|(_, s)| **s > 0.02)
                .map(|(c, s)| format!("{} {:.2}", c.name, s))
                .collect();
            println!("  cover: {}", shares.join(", "));
        }
    }
}
