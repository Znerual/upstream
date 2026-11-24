//! Foreign units in the campaign: simulated, not governed (`crate::ownership`).

use super::tests::{WATER_USE, demand, package, regions};
use super::*;
use crate::package::Owners;

/// Campaign of the four-unit test package; `foreign` units belong to the first neighbour of
/// the society configuration, `owners` false: no owner table at all.
fn campaign_owned(foreign: &[usize], owners: bool) -> (Campaign, Game, String) {
    let cfg = Config::load(&regions().join("common"), &regions().join("austria")).unwrap();
    let neighbour = cfg.country.neighbour[0].clone();
    let params =
        ActionParams::from_toml(include_str!("../../../../regions/common/actions.toml")).unwrap();
    let mut p = package(8);
    if owners {
        p.owners = Some(Owners {
            country: (0..4)
                .map(|u| if foreign.contains(&u) { "XXX" } else { "YYY" }.to_string())
                .collect(),
            neighbour: (0..4)
                .map(|u| foreign.contains(&u).then(|| neighbour.id.clone()))
                .collect(),
        });
    }
    let centroids = vec![(0.0, 0.0), (6.0, 0.0), (0.0, 8.0), (3.0, 4.0)];
    let (c, g) = Campaign::new(p, cfg, params, demand(1.0), WATER_USE, centroids, 11).unwrap();
    (c, g, neighbour.name)
}

#[test]
fn actions_on_foreign_units_are_refused_with_the_owner() {
    let (mut c, g, name) = campaign_owned(&[2], true);
    let refused = format!("unit 2 belongs to {name}: foreign units are simulated, not governed");
    let wells = Action::Wells {
        unit: 2,
        capacity_m3d: 500.0,
    };
    assert_eq!(c.quote(&g, &wells).unwrap_err(), refused);
    assert_eq!(c.plan(&g, wells).unwrap_err(), refused);
    // A pipeline may neither take from nor deliver to a foreign unit.
    for (from, to) in [(2, 0), (0, 2)] {
        let pipe = Action::Pipeline {
            from,
            to,
            capacity_m3d: 500.0,
        };
        assert_eq!(c.quote(&g, &pipe).unwrap_err(), refused);
    }
    let land = Action::LandUse {
        unit: 2,
        targets: vec![("forest".into(), 0.5)],
        units: 0.0,
    };
    assert_eq!(c.quote(&g, &land).unwrap_err(), refused);
    // The player's units stay open.
    assert!(
        c.quote(
            &g,
            &Action::Wells {
                unit: 0,
                capacity_m3d: 500.0
            }
        )
        .is_ok()
    );
    assert!(c.planned().is_empty());
}

#[test]
fn national_figures_count_only_the_players_units() {
    let (mut c, mut g, _) = campaign_owned(&[2], true);
    let (mut all, mut ga, _) = campaign_owned(&[], false);
    // The largest town (unit 2) is abroad: the capital is the largest of the player's units.
    assert_eq!(all.capital_unit(), 2);
    assert_eq!(c.capital_unit(), 0);
    // The country scale divides by the player's people only.
    let rows = c.demand_now(&g);
    let own: f64 = [0, 1, 3].iter().map(|&u| rows[u].population).sum();
    let country = c.config().country.country.population;
    assert!((c.scale(&rows) - country / own).abs() < 1e-9 * country);
    assert!(c.scale(&rows) > all.scale(&rows));

    c.advance(&mut g).unwrap();
    all.advance(&mut ga).unwrap();
    let out = c.last().unwrap();
    // Every unit is simulated: the foreign unit has its own supply line ...
    let line = |u: usize| out.supply.unit(u).unwrap().requested_m3;
    assert!(line(2) > 0.0);
    // ... but the national supply is the sum of the player's units.
    let own_requested = line(0) + line(1) + line(3);
    let national = out.supply.requested_m3();
    assert!(
        (national - own_requested).abs() < 1e-6 * national,
        "{national} vs {own_requested}"
    );
    assert!(national < all.last().unwrap().supply.requested_m3());
    // Per-neighbour figures carry the foreign unit.
    let shares = c.neighbour_shares(&g);
    assert_eq!(shares.len(), 1);
    assert_eq!(shares[0].units, 1);
    assert_eq!(shares[0].population, c.demand_now(&g)[2].population);
    assert!(all.neighbour_shares(&ga).is_empty());
}

#[test]
fn the_players_laws_do_not_scale_foreign_demand() {
    let (c, g, _) = campaign_owned(&[1], true);
    let mut water = g.basin().water.clone().unwrap();
    let rows = c.demand_now(&g);
    let mut inputs = c.inputs().clone();
    inputs.demand_multiplier = [1.0; 5];
    inputs.permit_scale = 1.0;
    c.set_season(&c.model, &mut water, &rows, Season::Summer, &inputs);
    let base: Vec<Vec<f64>> = water
        .nodes
        .iter()
        .map(|n| n.demands.iter().map(|d| d.demand_m3d).collect())
        .collect();
    inputs.demand_multiplier = [0.5; 5];
    inputs.permit_scale = 0.5;
    c.set_season(&c.model, &mut water, &rows, Season::Summer, &inputs);
    let total = |u: usize| {
        water.nodes[u]
            .demands
            .iter()
            .map(|d| d.demand_m3d)
            .sum::<f64>()
    };
    let base_total = |u: usize| base[u].iter().sum::<f64>();
    assert!(total(0) < base_total(0));
    assert_eq!(total(1), base_total(1));
}

#[test]
fn an_owner_table_without_foreign_units_changes_nothing() {
    let (mut a, mut ga, _) = campaign_owned(&[], false);
    let (mut b, mut gb, _) = campaign_owned(&[], true);
    for _ in 0..2 {
        a.advance(&mut ga).unwrap();
        b.advance(&mut gb).unwrap();
    }
    let (x, y) = (a.last().unwrap(), b.last().unwrap());
    assert_eq!(x.supply, y.supply);
    assert_eq!(x.safe_share, y.safe_share);
    assert_eq!(x.turn.budget.debt_after, y.turn.budget.debt_after);
    assert_eq!(a.state().population, b.state().population);
    assert_eq!(a.capital_unit(), b.capital_unit());
}

/// The allocation law of the player (rule, permits, environmental flow) leaves the claims of a
/// foreign unit as with no law in force; the player's units follow it. Unit 1 is a headwater
/// abroad, so no physical effect of the law upstream reaches it.
#[test]
fn the_allocation_law_skips_foreign_nodes() {
    use upstream_sim::water_use::allocate::{EnvFlow, Law, Model, Sector, SourceKind, allocate};
    use upstream_sim::water_use::river_call::{RiverGraph, allocate_on_river};
    let (c, g, _) = campaign_owned(&[1], true);
    let rows = c.demand_now(&g);
    let graph = RiverGraph::new(
        g.basin()
            .river
            .reaches
            .iter()
            .map(|r| r.downstream)
            .collect(),
    );
    let deliveries = |law: Law, permit_scale: f64| {
        let mut water = g.basin().water.clone().unwrap();
        let mut inputs = c.inputs().clone();
        inputs.law = law;
        inputs.permit_scale = permit_scale;
        c.set_season(&c.model, &mut water, &rows, Season::Summer, &inputs);
        assert!(water.nodes[0].governed && !water.nodes[1].governed);
        // Scarce water: every source gives 40 % of its unit's demand, the mean flow twice that.
        for s in &mut water.sources {
            let u = match s.kind {
                SourceKind::River { reach } => reach,
                SourceKind::Aquifer { cell } => cell,
                SourceKind::Spring(u) => u,
                _ => continue,
            };
            let demand: f64 = water.nodes[u].demands.iter().map(|d| d.demand_m3d).sum();
            s.available_m3d = 0.4 * demand;
            s.mean_flow_m3d = 0.8 * demand;
        }
        let a = if water.law.model == Model::Seniority {
            allocate_on_river(&water.sources, &water.nodes, &water.law, &graph).allocation
        } else {
            allocate(&water.sources, &water.nodes, &water.law)
        };
        let of = |u: usize| -> Vec<f64> {
            a.claims
                .iter()
                .filter(|c| c.node == u)
                .map(|c| c.delivered_m3d)
                .collect()
        };
        (of(0), of(1))
    };
    let none = Law {
        model: Model::Proportional,
        enforce_permits: false,
        env_flow: EnvFlow::Off,
    };
    let (own0, foreign0) = deliveries(none, 1.0);
    for model in [
        Model::SectorPriority(vec![Sector::Agriculture]),
        Model::Seniority,
        Model::Proportional,
    ] {
        let strict = Law {
            model: model.clone(),
            enforce_permits: true,
            env_flow: EnvFlow::FractionOfMean(0.4),
        };
        let (own, foreign) = deliveries(strict, 0.3);
        assert_eq!(foreign, foreign0, "{model:?}");
        assert_ne!(own, own0, "{model:?}");
    }
}

/// The connection programme of the grants law moves the connection of the player's units
/// only.
#[test]
fn the_connection_lead_skips_foreign_units() {
    let (mut c, g, _) = campaign_owned(&[1], true);
    // A table whose connection rises from half to the full share over ten years.
    let year = c.game_year(&g);
    let now = c.demand.at(f64::from(year));
    let early: Vec<DemandRow> = now.iter().map(|r| r.with_connection_share(0.5)).collect();
    let late: Vec<DemandRow> = now.iter().map(|r| r.with_connection_share(1.0)).collect();
    c.demand = DemandTable::from_years(vec![(year, early), (year + 10, late)]).unwrap();
    let before = c.demand_now(&g);
    c.state.grants.lead_years = 30.0;
    let after = c.demand_now(&g);
    assert_eq!(after[1], before[1]);
    assert!(
        (0..4)
            .filter(|&u| u != 1)
            .any(|u| after[u].connected_share() != before[u].connected_share()),
        "the lead moves the player's units"
    );
}

/// The water-saving building code through the game: the quote names its supporters and opponents
/// with an enforcement cost; the law is pending for its delay and then cuts the household demand
/// of the player's units, which the inspector row of the water use view reports, while the units
/// abroad keep the demand of the table and their row says that the law does not apply there.
#[test]
fn the_building_code_cuts_household_demand_at_home_only() {
    let (mut c, mut g, _) = campaign_owned(&[2], true);
    let row = |g: &Game, u: usize| crate::landscape_views::building_code_row(g, u);
    let off = row(&g, 0);
    assert_eq!(off[0].0, "Building code");
    assert!(off[0].1.contains("No water-saving rules"), "{off:?}");
    assert!(row(&g, 2)[0].1.contains("do not apply abroad"));
    let (approval, enforcement) = c.policy_effects("building_code", 1.0, None);
    let points = |name: &str| approval.iter().find(|a| a.0 == name).map(|a| a.1);
    assert!(
        points("Environmental groups").is_some_and(|p| p > 10.0),
        "{approval:?}"
    );
    assert!(points("Water utilities").is_some_and(|p| p > 5.0));
    assert!(points("Industry and energy producers").is_some_and(|p| p < -5.0));
    assert!(points("Households and cities").is_some_and(|p| p < 0.0));
    assert!(enforcement > 0.0);
    c.state.political_capital = 100.0;
    c.plan_policy("building_code", 1.0, None).unwrap();
    c.advance(&mut g).unwrap();
    let pending = row(&g, 0);
    assert!(pending[0].1.contains("Coming in"), "{pending:?}");
    for _ in 0..12 {
        c.advance(&mut g).unwrap();
    }
    let f = &g.facts;
    let code = f.building_code.as_ref().unwrap();
    assert!(code.in_force && code.pending.is_none());
    // Effect scale 0.15 at full strictness, times the compliance.
    assert!(
        (code.target_cut - 0.15 * code.compliance).abs() < 1e-9,
        "{code:?}"
    );
    assert!(code.household_multiplier < 1.0 - 0.5 * code.target_cut);
    for u in [0, 1, 3] {
        let ratio = f.household_now_m3d[u] / f.household_table_m3d[u];
        assert!(
            (ratio - code.household_multiplier).abs() < 1e-12,
            "unit {u}: {ratio}"
        );
    }
    assert_eq!(f.household_now_m3d[2], f.household_table_m3d[2]);
    let home = row(&g, 0);
    assert!(
        home[0].1.contains("In force") && home[0].1.contains("below the demand table"),
        "{home:?}"
    );
    assert!(row(&g, 2)[0].1.contains("do not apply abroad"));
    // The water system: the household claims of the season just played (same seasonal cycle in
    // every unit) are cut at home, not abroad.
    let water = g.basin().water.as_ref().unwrap();
    let household = |u: usize| -> f64 {
        water.nodes[u]
            .demands
            .iter()
            .filter(|d| d.sector == upstream_sim::water_use::Sector::Household)
            .map(|d| d.demand_m3d)
            .sum()
    };
    let share = |u: usize| household(u) / f.household_table_m3d[u];
    assert!(share(0) < 0.97 * share(2), "{} {}", share(0), share(2));
}
