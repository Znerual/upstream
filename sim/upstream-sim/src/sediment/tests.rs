use super::*;
use crate::lakes::{Bathymetry, ReleasePolicy, Reservoir, ReservoirParams, RuleCurve};
use crate::river::{Reach, ReachInput};

/// Deterministic pseudo-random numbers in [0, 1).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Two headwater reaches joining into an outlet reach.
fn y_network() -> RiverNetwork {
    RiverNetwork::new(vec![
        Reach {
            downstream: Some(2),
            area_km2: 40.0,
            length_km: 6.0,
        },
        Reach {
            downstream: Some(2),
            area_km2: 60.0,
            length_km: 8.0,
        },
        Reach {
            downstream: None,
            area_km2: 50.0,
            length_km: 10.0,
        },
    ])
}

fn factors(crop_share: f64) -> UnitFactors {
    let mut groups = BTreeMap::new();
    groups.insert(
        "crop".to_string(),
        GroupRow {
            share: crop_share,
            kls: 0.04,
            klsd: 0.01,
        },
    );
    groups.insert(
        "forest".to_string(),
        GroupRow {
            share: 1.0 - crop_share,
            kls: 0.12,
            klsd: 0.02,
        },
    );
    UnitFactors {
        groups,
        all: GroupRow {
            share: 1.0,
            kls: 0.08,
            klsd: 0.015,
        },
        k: 0.035,
        channel_slope: 0.02,
        lithology_factor: 1.0,
        stream_km: 10.0,
        field_bank_share: 0.5,
        impounded_km: 0.0,
        impoundments: 0.0,
        published_km: 0.0,
        published_m3: 0.0,
    }
}

fn reservoir() -> Reservoir {
    Reservoir::new(
        ReservoirParams {
            capacity_m3: 20.0e6,
            dead_storage_m3: 2.0e6,
            bathymetry: Bathymetry::from_volume_area(20.0e6, 2.0e6, 1.5),
            min_release_m3s: 0.2,
            max_release_m3s: 50.0,
            sedimentation_per_year: 0.0,
            policy: ReleasePolicy::RuleCurve {
                curve: RuleCurve::constant(0.8),
                flood_release_days: 10.0,
                hedging_exponent: 1.0,
            },
        },
        15.0e6,
    )
}

fn input(n: usize, rain: f64) -> UnitInput {
    UnitInput {
        rain_mm: vec![rain; n],
        snow_mm: vec![0.0; n],
        land_share: vec![1.0; n],
        karst_share: vec![0.0; n],
        wetland_capture: vec![0.0; n],
        glacier_runoff_m3: vec![0.0; n],
        compaction: vec![0.0; n],
        compaction_reference: 0.0,
        boundary_m3: vec![0.0; n],
        spring_mm: Vec::new(),
    }
}

#[test]
fn soil_loss_is_the_product_of_the_factors() {
    let net = y_network();
    let p = SedimentParams::default();
    let layer = SedimentLayer::new(p.clone(), vec![factors(0.4); 3], &net);
    let r = 300.0;
    let (gross, net_t) = layer.soil_loss_t_ha(0, r, 0.0, 0.0, None);
    let c_crop = p.cover["crop"];
    let c_forest = p.cover["forest"];
    let expected = r * (0.4 * c_crop * 0.04 + 0.6 * c_forest * 0.12);
    assert!((gross - expected).abs() < 1e-12);
    let expected_net = r * (0.4 * c_crop * 0.01 + 0.6 * c_forest * 0.02);
    assert!((net_t - expected_net).abs() < 1e-12);
    // More fields, more erosion; soil care lowers it; compaction raises it.
    let more = SedimentLayer::new(p.clone(), vec![factors(0.8); 3], &net);
    assert!(more.soil_loss_t_ha(0, r, 0.0, 0.0, None).0 > gross);
    let mut cared = SedimentLayer::new(p.clone(), vec![factors(0.4); 3], &net);
    cared.soil_care[0] = 1.0;
    let with_care = cared.soil_loss_t_ha(0, r, 0.0, 0.0, None).0;
    let crop_part = r * 0.4 * c_crop * 0.04;
    assert!((gross - with_care - crop_part * (1.0 - p.care_cover_factor)).abs() < 1e-12);
    let compacted = layer.soil_loss_t_ha(0, r, 0.35, 0.19, None).0;
    let dk = rusle::permeability_k_shift(p.compaction_classes * 0.16);
    assert!((compacted - gross - crop_part * dk / 0.035).abs() < 1e-12);
}

#[test]
fn snow_cover_and_light_rain_do_not_erode() {
    let mut net = y_network();
    let mut layer = SedimentLayer::new(SedimentParams::default(), vec![factors(0.5); 3], &net);
    let river = net.step_with(&[1.0, 1.0, 1.0], 1.0, &[ReachInput::default(); 3], 200);
    let d = layer.step(&input(3, 5.0), None, &river, &mut net, 1.0, 200);
    assert!(d.eroded_t.iter().all(|&x| x == 0.0));
    let mut snowy = input(3, 40.0);
    snowy.snow_mm = vec![50.0; 3];
    let river = net.step_with(&[1.0, 1.0, 1.0], 1.0, &[ReachInput::default(); 3], 201);
    let d = layer.step(&snowy, None, &river, &mut net, 1.0, 201);
    assert!(d.eroded_t.iter().all(|&x| x == 0.0));
    let river = net.step_with(&[1.0, 1.0, 1.0], 1.0, &[ReachInput::default(); 3], 202);
    let d = layer.step(&input(3, 40.0), None, &river, &mut net, 1.0, 202);
    assert!(d.eroded_t.iter().all(|&x| x > 0.0));
}

/// A reach that lost its water but for a denormal remainder stays finite: its sediment settles on
/// the bed and nothing leaves it.
#[test]
fn a_reach_with_a_denormal_remainder_of_water_counts_as_dry() {
    let mut net = y_network();
    let mut layer = SedimentLayer::new(SedimentParams::default(), vec![factors(0.5); 3], &net);
    let mut river = net.step_with(&[0.0; 3], 1.0, &[ReachInput::default(); 3], 200);
    river.outflow = vec![8.0e-314; 3];
    river.storage_end_m3 = vec![1.8e-310; 3];
    let d = layer.step(&input(3, 40.0), None, &river, &mut net, 1.0, 200);
    assert!(d.delivered_t.iter().all(|&x| x > 0.0));
    assert_eq!(d.outflow_t, vec![0.0; 3]);
    for (bed, delivered) in layer.bed_t.iter().zip(&d.delivered_t) {
        assert!((bed - delivered).abs() < 1e-12);
    }
    assert!(layer.budget.exported.is_finite() && layer.reach_t.iter().all(|&x| x == 0.0));
}

/// Budget: sources (delivered, glacier, channel) = exported + withdrawn + floodplain + lake
/// deposits + change of the stored sediment; stores stay non-negative.
#[test]
fn sediment_mass_is_conserved_through_reaches_and_a_reservoir() {
    let mut net = y_network();
    net.set_waterbody(1, Waterbody::Reservoir(reservoir()));
    // Part of the reach bypasses the reservoir (its own catchment is 60 % of the unit's water).
    net.set_waterbody_share(1, 0.6);
    let p = SedimentParams {
        glacier_ssc_mg_l: 500.0,
        transport: TransportParams {
            channel_erodibility: 0.2,
            ..TransportParams::default()
        },
        ..SedimentParams::default()
    };
    let mut layer = SedimentLayer::new(p, vec![factors(0.5); 3], &net);
    // Run-of-river impoundments on the outlet reach.
    layer.units[2].impounded_km = 3.0;
    layer.units[2].impoundments = 2.0;
    layer.units[2].channel_slope = 0.002;
    // A boundary inflow with its rating enters the first reach.
    layer.boundary[0] = Some(BoundaryRating {
        a_mg_l: 50.0,
        b: 1.5,
        q_mean_m3s: 2.0,
    });
    let mut rng = Lcg(7);
    for day in 0..3000u32 {
        let wet = rng.next() < 0.3;
        let rain = if wet { 60.0 * rng.next() } else { 0.0 };
        let runoff: Vec<f64> = (0..3)
            .map(|_| if wet { rain * 0.5 } else { 0.5 * rng.next() })
            .collect();
        let mut inputs = [ReachInput::default(); 3];
        inputs[1].withdrawal_m3 = 2.0e4;
        inputs[2].withdrawal_m3 = 1.0e4 * rng.next();
        let boundary = 86_400.0 * 4.0 * rng.next();
        inputs[0].boundary_m3 = boundary;
        let river = net.step_with(&runoff, 1.0, &inputs, day % 365 + 1);
        let mut inp = input(3, rain);
        inp.glacier_runoff_m3 = vec![1.0e4 * rng.next(), 0.0, 0.0];
        inp.boundary_m3 = vec![boundary, 0.0, 0.0];
        let before = layer.stored_t()
            - layer.budget.delivered
            - layer.budget.glacier
            - layer.budget.channel
            - layer.budget.boundary
            + layer.budget.exported
            + layer.budget.withdrawn
            + layer.budget.floodplain
            + layer.budget.lake_deposit
            + layer.budget.impounded;
        layer.step(&inp, None, &river, &mut net, 1.0, day % 365 + 1);
        let after = layer.stored_t()
            - layer.budget.delivered
            - layer.budget.glacier
            - layer.budget.channel
            - layer.budget.boundary
            + layer.budget.exported
            + layer.budget.withdrawn
            + layer.budget.floodplain
            + layer.budget.lake_deposit
            + layer.budget.impounded;
        let scale = 1.0
            + layer.budget.delivered
            + layer.budget.glacier
            + layer.budget.channel
            + layer.budget.boundary;
        assert!(
            (after - before).abs() < 1e-9 * scale,
            "day {day}: {before} {after}"
        );
        assert!(
            layer
                .reach_t
                .iter()
                .chain(&layer.bed_t)
                .chain(&layer.lake_t)
                .all(|&x| x >= 0.0)
        );
    }
    let b = layer.budget;
    assert!(b.eroded > b.hillslope_delivered && b.hillslope_delivered > 0.0);
    assert!(b.lake_deposit > 0.0 && b.withdrawn > 0.0 && b.exported > 0.0 && b.boundary > 0.0);
    assert!(b.impounded > 0.0, "the impoundments keep sediment");
    // The reservoir lost the deposited volume.
    let Some(Waterbody::Reservoir(r)) = &net.waterbodies[1] else {
        panic!()
    };
    assert!((r.sediment_m3 - b.reservoir_fill_m3).abs() < 1e-6);
    assert!(
        (b.reservoir_fill_m3 - b.lake_deposit / layer.params.deposit_density_t_m3).abs() < 1e-6
    );
}

/// At a steady inflow and load the reservoir keeps the share of the Brune curve in the form of
/// Voeroesmarty et al. (1997): 1 - 0.05 / sqrt(tau) for its residence time tau in years.
#[test]
fn reservoir_keeps_the_brune_share_at_steady_state() {
    let mut net = RiverNetwork::new(vec![Reach {
        downstream: None,
        area_km2: 100.0,
        length_km: 5.0,
    }]);
    let mut res = reservoir();
    res.params.policy = ReleasePolicy::RuleCurve {
        curve: RuleCurve::constant(0.5),
        flood_release_days: 1.0,
        hedging_exponent: 1.0,
    };
    net.set_waterbody(0, Waterbody::Reservoir(res));
    let p = SedimentParams {
        transport: TransportParams {
            // A capacity far above the load: nothing settles in the reach itself.
            c_sp: 1.0,
            ..TransportParams::default()
        },
        ..SedimentParams::default()
    };
    let mut layer = SedimentLayer::new(p, vec![factors(0.5); 1], &net);
    // 1 mm/day over 100 km2 = 1e5 m3/day; capacity 20e6 m3: tau about 200 days.
    let runoff = [1.0];
    for day in 0..4000u32 {
        let river = net.step_with(&runoff, 1.0, &[ReachInput::default()], day % 365 + 1);
        layer.step(&input(1, 30.0), None, &river, &mut net, 1.0, 200);
    }
    layer.reset_budget();
    let mut load = 0.0;
    let mut kept = 0.0;
    for day in 0..365u32 {
        let river = net.step_with(&runoff, 1.0, &[ReachInput::default()], day % 365 + 1);
        let d = layer.step(&input(1, 30.0), None, &river, &mut net, 1.0, 200);
        load += d.delivered_t[0];
        kept += d.lake_deposit_t[0];
    }
    let storage = match &net.waterbodies[0] {
        Some(Waterbody::Reservoir(r)) => r.storage_m3,
        _ => unreachable!(),
    };
    let tau = storage / 1.0e5 / 365.0;
    let te = 1.0 - 0.05 / tau.sqrt();
    assert!(
        (kept / load - te).abs() < 0.01,
        "kept {} expected {te}",
        kept / load
    );
}

/// Floods carry most of the load of a river. The reservoir keeps the share of the Brune curve of
/// the load of many years (the curve was fitted to surveys over years), not more at low flow and
/// far less in floods.
#[test]
fn reservoir_keeps_the_brune_share_of_a_load_carried_by_floods() {
    let mut net = RiverNetwork::new(vec![Reach {
        downstream: None,
        area_km2: 100.0,
        length_km: 5.0,
    }]);
    let mut res = reservoir();
    res.params.policy = ReleasePolicy::RuleCurve {
        curve: RuleCurve::constant(0.5),
        flood_release_days: 1.0,
        hedging_exponent: 1.0,
    };
    net.set_waterbody(0, Waterbody::Reservoir(res));
    let p = SedimentParams {
        transport: TransportParams {
            c_sp: 1.0,
            ..TransportParams::default()
        },
        ..SedimentParams::default()
    };
    let mut layer = SedimentLayer::new(p, vec![factors(0.5); 1], &net);
    let (mut load, mut kept, mut water, mut storage) = (0.0, 0.0, 0.0, 0.0);
    for day in 0..12 * 365u32 {
        // Ten days of flood and erosive rain a year on 1 mm/day.
        let flood = day % 365 < 10;
        let (runoff, rain) = if flood { (15.0, 60.0) } else { (1.0, 13.0) };
        let river = net.step_with(&[runoff], 1.0, &[ReachInput::default()], day % 365 + 1);
        let d = layer.step(&input(1, rain), None, &river, &mut net, 1.0, 200);
        if day >= 4 * 365 {
            load += d.delivered_t[0];
            kept += d.lake_deposit_t[0];
            water += river.outflow[0] * 86_400.0;
            storage += river.body_storage_end_m3[0];
        }
    }
    let days = f64::from(8 * 365);
    let tau = (storage / days) / (water / days) / 365.0;
    let te = 1.0 - 0.05 / tau.sqrt();
    assert!(
        (kept / load - te).abs() < 0.03,
        "kept {} expected {te}",
        kept / load
    );
}

/// The deposits of a run-of-river impoundment fill its pool above the normal depth; then the load
/// passes. The mass budget closes all the way.
#[test]
fn impoundments_fill_and_then_pass_the_load() {
    let mut net = RiverNetwork::new(vec![Reach {
        downstream: None,
        area_km2: 100.0,
        length_km: 5.0,
    }]);
    let p = SedimentParams {
        transport: TransportParams {
            c_sp: 1.0,
            ..TransportParams::default()
        },
        ..SedimentParams::default()
    };
    let mut f = factors(0.5);
    f.impounded_km = 1.0;
    f.impoundments = 1.0;
    let run = |net: &mut RiverNetwork, layer: &mut SedimentLayer, days: u32| {
        let (mut load, mut out) = (0.0, 0.0);
        for day in 0..days {
            let river = net.step_with(&[2.0], 1.0, &[ReachInput::default()], day % 365 + 1);
            let d = layer.step(&input(1, 40.0), None, &river, net, 1.0, 200);
            load += d.delivered_t[0];
            out += d.outflow_t[0];
        }
        out / load
    };
    let mut new = SedimentLayer::new(p, vec![f], &net);
    let first = run(&mut net.clone(), &mut new, 5);
    assert!(first < 0.9, "a new pool traps: {first}");
    let (_, pool) = impounded_volume_m3(&new.units[0], 2.0 * 100.0e3 / 86_400.0);
    assert!(new.impounded_fill_m3[0] < 0.2 * pool, "{pool}");
    let last = {
        run(&mut net, &mut new, 365 * 60);
        let filled = new.impounded_fill_m3[0];
        let share = run(&mut net, &mut new, 365);
        assert_eq!(new.impounded_fill_m3[0], filled, "the pool is full");
        share
    };
    assert!(
        (last - 1.0).abs() < 1e-3,
        "a full pool passes the load: {last}"
    );
    let b = &new.budget;
    let sources = b.delivered + b.glacier + b.channel + b.boundary;
    let sinks = b.exported + b.withdrawn + b.floodplain + b.lake_deposit + b.impounded;
    assert!((sources - sinks - new.stored_t()).abs() < 1e-6 * sources);
}

#[test]
fn floods_take_up_the_bed_and_low_flow_deposits() {
    let mut net = RiverNetwork::new(vec![Reach {
        downstream: None,
        area_km2: 100.0,
        length_km: 5.0,
    }]);
    let p = SedimentParams {
        transport: TransportParams {
            c_sp: 1.0e-4,
            sp_exp: 1.5,
            ..TransportParams::default()
        },
        ..SedimentParams::default()
    };
    let mut layer = SedimentLayer::new(p, vec![factors(0.5); 1], &net);
    // Low flow with a large load: deposition.
    for day in 0..30 {
        let river = net.step_with(&[0.2], 1.0, &[ReachInput::default()], day + 1);
        layer.step(&input(1, 60.0), None, &river, &mut net, 1.0, 200);
    }
    let bed = layer.bed_t[0];
    assert!(bed > 0.0);
    // A dry flood (no erosive rain): the bed is taken up and the water carries it out.
    let river = net.step_with(&[40.0], 1.0, &[ReachInput::default()], 31);
    let d = layer.step(&input(1, 0.0), None, &river, &mut net, 1.0, 200);
    assert!(layer.bed_t[0] < bed);
    assert!(d.outflow_t[0] > 0.0 && d.ssc_mg_l[0] > 0.0);
}

#[test]
fn karst_and_wetlands_keep_sediment_from_the_reach() {
    let mut net = y_network();
    let mut a = SedimentLayer::new(SedimentParams::default(), vec![factors(0.5); 3], &net);
    let mut b = a.clone();
    let river = net.step_with(&[5.0, 5.0, 5.0], 1.0, &[ReachInput::default(); 3], 200);
    let plain = a.step(&input(3, 50.0), None, &river, &mut net.clone(), 1.0, 200);
    let mut inp = input(3, 50.0);
    inp.karst_share = vec![0.5, 0.0, 0.0];
    inp.wetland_capture = vec![0.0, 1.0, 0.0];
    let kept = b.step(&inp, None, &river, &mut net, 1.0, 200);
    assert!((kept.delivered_t[0] - 0.5 * plain.delivered_t[0]).abs() < 1e-9);
    let trap = b.params.wetland_trap;
    assert!((kept.delivered_t[1] - (1.0 - trap) * plain.delivered_t[1]).abs() < 1e-9);
    assert_eq!(kept.eroded_t, plain.eroded_t);
}

#[test]
fn unit_table_and_parameters_parse() {
    let text = "unit,group,share,kls,klsd,k\n0,all,1,0.08,0.01,0.035\n0,crop,0.3,0.05,0.008,0.035\n1,all,1,0.1,0.02,0.03\n";
    let u = parse_units(text, 2).unwrap();
    assert_eq!(u[0].groups["crop"].share, 0.3);
    assert_eq!(u[0].row("forest").kls, 0.08);
    assert_eq!(u[1].k, 0.03);
    assert!(parse_units("unit,group,share,kls,klsd,k\n5,all,1,0,0,0\n", 2).is_err());
    let p = SedimentParams::from_toml(
        "[erosivity]\nalpha_warm = 0.3\n[cover]\ncrop = 0.2\n[transport]\nc_sp = 0.001\n",
    )
    .unwrap();
    assert_eq!(p.erosivity.alpha_warm, 0.3);
    assert_eq!(p.cover["crop"], 0.2);
    assert_eq!(p.cover["forest"], SedimentParams::default().cover["forest"]);
    assert_eq!(p.transport.c_sp, 0.001);
    assert!(SedimentParams::from_toml("[cover]\ncrop = 2\n").is_err());
}

/// The channel erodes only above the critical flow, more in steeper reaches.
#[test]
fn channels_erode_in_floods_and_more_where_steep() {
    let run = |slope: f64, runoff: f64| {
        let mut net = RiverNetwork::new(vec![Reach {
            downstream: None,
            area_km2: 100.0,
            length_km: 5.0,
        }]);
        let p = SedimentParams {
            transport: TransportParams {
                channel_erodibility: 0.01,
                ..TransportParams::default()
            },
            ..SedimentParams::default()
        };
        let mut f = factors(0.5);
        f.channel_slope = slope;
        let mut layer = SedimentLayer::new(p, vec![f], &net);
        for day in 0..400 {
            let river = net.step_with(&[1.5], 1.0, &[ReachInput::default()], day % 365 + 1);
            layer.step(&input(1, 0.0), None, &river, &mut net, 1.0, 200);
        }
        let before = layer.budget.channel;
        let river = net.step_with(&[runoff], 1.0, &[ReachInput::default()], 40);
        layer.step(&input(1, 0.0), None, &river, &mut net, 1.0, 200);
        layer.budget.channel - before
    };
    assert_eq!(run(0.02, 1.5), 0.0, "no channel erosion at the mean flow");
    let flood = run(0.02, 30.0);
    assert!(flood > 0.0);
    assert!(run(0.04, 30.0) > 1.9 * flood);
}

/// With a limited supply a flood takes no more from the channel than its store holds, and the long run
/// no more than the store and what reached it.
#[test]
fn a_limited_supply_bounds_the_channel_erosion() {
    let run = |t_per_km_year: f64| {
        let mut net = RiverNetwork::new(vec![Reach {
            downstream: None,
            area_km2: 100.0,
            length_km: 5.0,
        }]);
        let mut p = SedimentParams::default();
        p.transport.channel_erodibility = 0.2;
        p.transport.supply.t_per_km_year = t_per_km_year;
        let mut layer = SedimentLayer::new(p, vec![factors(0.5)], &net);
        for day in 0..3650 {
            let runoff = if day % 20 == 0 { 30.0 } else { 1.5 };
            let river = net.step_with(&[runoff], 1.0, &[ReachInput::default()], day % 365 + 1);
            layer.step(&input(1, 0.0), None, &river, &mut net, 1.0, 200);
        }
        layer.budget.channel
    };
    let (free, limited) = (run(0.0), run(0.1));
    // 10 km of stream: 1 t a year, a store of two years.
    assert!(free > 100.0, "unlimited {free} t");
    assert!((limited - 12.0).abs() < 1.1, "limited {limited} t");
}

/// In a basin: the layer runs after the river, reservoirs placed later drop their fixed rate and
/// fill from the catchment, the soil-care share lowers the erosion of the fields, the water above
/// the reservoir is untouched.
#[test]
fn basin_runs_the_layer_and_reservoirs_fill_from_the_catchment() {
    use crate::basin::{Basin, BasinParams};
    use crate::land::{Forcing, Params, State};
    let reaches = y_network().reaches.clone();
    let params = BasinParams {
        land: Params::default(),
        velocity_ms: 0.8,
    };
    let initial = State {
        soil: 60.0,
        ..State::default()
    };
    let forcing = |day: u32| -> Vec<Forcing> {
        let t = 8.0 - 10.0 * (f64::from(day) / 365.25 * std::f64::consts::TAU).cos();
        (0..3)
            .map(|_| Forcing {
                precipitation: if day.is_multiple_of(9) {
                    45.0
                } else if day.is_multiple_of(3) {
                    6.0
                } else {
                    0.0
                },
                temperature: t,
                pet: 2.0,
            })
            .collect()
    };
    let run = |care: f64| {
        let mut plain = Basin::new(reaches.clone(), params.clone(), initial.clone());
        let mut basin = Basin::new(reaches.clone(), params.clone(), initial.clone());
        let layer = SedimentLayer::new(
            SedimentParams::default(),
            vec![factors(0.6); 3],
            &basin.river,
        );
        basin = basin.with_sediment(layer);
        let mut res = reservoir();
        res.params.sedimentation_per_year = 0.0075;
        basin.set_waterbody(1, Waterbody::Reservoir(res.clone()));
        plain.set_waterbody(1, Waterbody::Reservoir(res));
        for u in 0..3 {
            basin.set_soil_care(u, care);
        }
        let mut eroded = 0.0;
        for day in 0..730u32 {
            let d = basin.step(&forcing(day));
            let p = plain.step(&forcing(day));
            // The layer changes the water only through the reservoir capacity: upstream of the
            // reservoir and before it fills the flows are the same.
            assert_eq!(d.outflow[0], p.outflow[0]);
            eroded += d
                .sediment
                .as_ref()
                .map_or(0.0, |s| s.eroded_t.iter().sum::<f64>());
        }
        let Some(Waterbody::Reservoir(r)) = &basin.river.waterbodies[1] else {
            panic!()
        };
        assert_eq!(r.params.sedimentation_per_year, 0.0);
        let fill = basin.sediment.as_ref().unwrap().budget.reservoir_fill_m3;
        assert!((r.sediment_m3 - fill).abs() < 1e-6);
        (eroded, fill)
    };
    let (eroded, fill) = run(0.0);
    assert!(eroded > 0.0 && fill > 0.0);
    let (cared, _) = run(1.0);
    assert!(cared < eroded);
}

#[test]
fn rating_fit_recovers_a_power_law_and_boundaries_parse() {
    // Loads of C = 80 (Q / 5)^1.6 mg/L over a range of flows.
    let q: Vec<f64> = (1..200).map(|k| 0.5 + 0.1 * f64::from(k)).collect();
    let load: Vec<f64> = q
        .iter()
        .map(|q| 80.0 * (q / 5.0).powf(1.6) * q * 86_400.0 * 1e-6)
        .collect();
    let (r, n) = fit_rating(&load, &q).unwrap();
    assert_eq!(n, q.len());
    assert!((r.b - 1.6).abs() < 1e-9);
    assert!((r.ssc_mg_l(5.0) - 80.0).abs() < 1e-6, "{}", r.ssc_mg_l(5.0));
    let t = parse_boundary_ratings(
        "name,reach,a_mg_l,b,q_mean_m3s,source\nrhine,2,40,1.8,150,fit\n",
        3,
    )
    .unwrap();
    assert!(t[0].is_none());
    assert_eq!(t[2].unwrap().b, 1.8);
    assert!(parse_boundary_ratings("name,reach,a_mg_l,b,q_mean_m3s\nx,9,1,1,1\n", 3).is_err());
}

#[test]
fn karst_springs_turn_turbid_in_storms_only() {
    let mut net = y_network();
    let mut layer = SedimentLayer::new(SedimentParams::default(), vec![factors(0.5); 3], &net);
    let mut inp = input(3, 0.0);
    inp.karst_share = vec![1.0, 0.0, 0.0];
    let mut last = SedimentDay::default();
    for day in 0..400 {
        inp.spring_mm = vec![2.0, 0.0, 0.0];
        let river = net.step_with(
            &[1.0, 1.0, 1.0],
            1.0,
            &[ReachInput::default(); 3],
            day % 365 + 1,
        );
        last = layer.step(&inp, None, &river, &mut net, 1.0, 200);
    }
    let k = SpringTurbidity::default();
    assert!((last.spring_ntu[0] - k.base_ntu).abs() < 1e-9);
    assert_eq!(last.spring_ntu[1], 0.0);
    inp.spring_mm = vec![12.0, 0.0, 0.0];
    let river = net.step_with(&[1.0, 1.0, 1.0], 1.0, &[ReachInput::default(); 3], 100);
    let storm = layer.step(&inp, None, &river, &mut net, 1.0, 200);
    assert!(storm.spring_ntu[0] > 5.0 * k.base_ntu);
    assert!(storm.spring_ntu[0] <= k.max_ntu);
}

#[test]
fn soft_rocks_supply_more_channel_sediment() {
    let run = |rock: f64| {
        let mut net = RiverNetwork::new(vec![Reach {
            downstream: None,
            area_km2: 100.0,
            length_km: 5.0,
        }]);
        let p = SedimentParams {
            transport: TransportParams {
                channel_erodibility: 0.01,
                ..TransportParams::default()
            },
            ..SedimentParams::default()
        };
        let mut f = factors(0.5);
        f.lithology_factor = rock;
        let mut layer = SedimentLayer::new(p, vec![f], &net);
        for day in 0..400 {
            let river = net.step_with(&[1.5], 1.0, &[ReachInput::default()], day % 365 + 1);
            layer.step(&input(1, 0.0), None, &river, &mut net, 1.0, 200);
        }
        let river = net.step_with(&[30.0], 1.0, &[ReachInput::default()], 40);
        layer.step(&input(1, 0.0), None, &river, &mut net, 1.0, 200);
        layer.budget.channel
    };
    assert!((run(1.5) / run(0.5) - 3.0).abs() < 1e-6);
}

#[test]
fn buffer_strips_hold_back_field_sediment_only() {
    let net = y_network();
    let mut layer = SedimentLayer::new(SedimentParams::default(), vec![factors(0.5); 3], &net);
    let (gross, net0) = layer.soil_loss_t_ha(0, 300.0, 0.0, 0.0, None);
    layer.buffer_trap[0] = 0.6;
    let (gross1, net1) = layer.soil_loss_t_ha(0, 300.0, 0.0, 0.0, None);
    assert_eq!(gross, gross1);
    let c = SedimentParams::default();
    let crop = 300.0 * 0.5 * c.cover["crop"] * 0.01;
    let forest = 300.0 * 0.5 * c.cover["forest"] * 0.02;
    assert!((net0 - crop - forest).abs() < 1e-12);
    assert!((net1 - 0.4 * crop - forest).abs() < 1e-12);
}

/// A lake that stands still on half of the days, or lets out a litre: the same water, so the same sediment, and the share of the
/// load that the trap efficiency keeps.
#[test]
fn a_litre_of_outflow_does_not_change_the_settling() {
    let run = |litres: f64| {
        let mut net = RiverNetwork::new(vec![Reach {
            downstream: None,
            area_km2: 100.0,
            length_km: 5.0,
        }]);
        net.set_waterbody(0, Waterbody::Reservoir(reservoir()));
        let mut layer = SedimentLayer::new(SedimentParams::default(), vec![factors(0.5)], &net);
        let (mut ssc, mut left, mut kept, mut held) = (0.0, 0.0, 0.0, 0.0);
        for day in 0..10 * 365u32 {
            let wet = day % 10 < 5;
            let runoff = if wet { 2.0 } else { 0.0 };
            let mut river = net.step_with(&[runoff], 1.0, &[ReachInput::default()], day % 365 + 1);
            // What would leave on a still day leaves on the next wet one.
            if wet {
                river.outflow[0] += std::mem::take(&mut held);
            } else {
                held += std::mem::replace(&mut river.outflow[0], litres * 1e-3 / 86_400.0);
            }
            let rain = if wet { 30.0 } else { 0.0 };
            let d = layer.step(&input(1, rain), None, &river, &mut net, 1.0, 200);
            if day >= 5 * 365 {
                ssc += d.ssc_mg_l[0] / (5.0 * 365.0);
                left += d.outflow_t[0];
                kept += d.lake_deposit_t[0];
            }
        }
        let tau_days = layer.mean_body_volume_m3[0] / layer.mean_body_inflow_m3d[0];
        (
            ssc,
            kept / (kept + left),
            rusle::trap_efficiency(tau_days / 365.0),
        )
    };
    let (still, litre) = (run(0.0), run(1.0));
    assert!(
        (still.0 / litre.0 - 1.0).abs() < 1e-3,
        "{still:?} {litre:?}"
    );
    assert!((still.1 - still.2).abs() < 0.02, "{still:?}");
}

/// A lake that loses its water to the air lets out next to nothing. The curve is of the residence time of the inflow, so the
/// sediment goes on settling and the lake stays clearer than the river that feeds it.
#[test]
fn a_lake_that_evaporates_its_inflow_does_not_turn_to_mud() {
    for left in [0.0, 1e-6, 0.01] {
        let mut net = RiverNetwork::new(vec![Reach {
            downstream: None,
            area_km2: 100.0,
            length_km: 5.0,
        }]);
        net.set_waterbody(0, Waterbody::Reservoir(reservoir()));
        let mut layer = SedimentLayer::new(SedimentParams::default(), vec![factors(0.5)], &net);
        let (mut load, mut water, mut ssc) = (0.0, 0.0, [0.0; 2]);
        for day in 0..40 * 365u32 {
            let mut river = net.step_with(&[2.0], 1.0, &[ReachInput::default()], day % 365 + 1);
            river.outflow[0] *= left;
            let d = layer.step(&input(1, 30.0), None, &river, &mut net, 1.0, 200);
            load += d.outflow_t[0] + d.lake_deposit_t[0];
            water += river.body_inflow_m3[0];
            let year = day / 365;
            if year == 9 || year == 39 {
                ssc[usize::from(year == 39)] += d.ssc_mg_l[0] / 365.0;
            }
        }
        let river_mg_l = load / water * 1e6;
        assert!(ssc[1] < river_mg_l, "{left}: {ssc:?} {river_mg_l}");
        assert!((ssc[1] / ssc[0] - 1.0).abs() < 0.05, "{left}: {ssc:?}");
    }
}

/// A canal or tunnel that takes water takes its sediment: without that the mass stayed in a small reservoir whose whole
/// outflow a canal carries off, and grew there without end; below a plain reach it ran on in less water.
#[test]
fn a_canal_takes_the_sediment_of_its_water() {
    for (body, share) in [(true, 1.0), (true, 0.5), (false, 0.5)] {
        let mut net = y_network();
        if body {
            let mut res = reservoir();
            res.params.capacity_m3 = 40_000.0;
            res.params.dead_storage_m3 = 0.0;
            res.params.bathymetry = Bathymetry::from_volume_area(40_000.0, 10_000.0, 1.5);
            res.storage_m3 = 40_000.0;
            net.set_waterbody(0, Waterbody::Reservoir(res));
        }
        net.add_diversion(crate::diversion::Diversion {
            id: "c".into(),
            name: "Canal".into(),
            year: 1900,
            from: 0,
            to: 1,
            capacity_m3s: 1000.0,
            share,
        });
        let mut layer = SedimentLayer::new(SedimentParams::default(), vec![factors(0.5); 3], &net);
        let (mut carried, mut water, mut ssc, mut arrived) = (0.0, 0.0, 0.0f64, 0.0);
        for day in 0..6 * 365u32 {
            let river = net.step_with(&[2.0; 3], 1.0, &[ReachInput::default(); 3], day % 365 + 1);
            let start = layer.stored_t();
            layer.reset_budget();
            let d = layer.step(&input(3, 30.0), None, &river, &mut net, 1.0, 200);
            let b = &layer.budget;
            let left = b.exported + b.lake_deposit + b.withdrawn + b.impounded;
            let error = start + b.delivered + b.channel - left - layer.stored_t();
            assert!(error.abs() < 1e-9 * layer.stored_t().max(1.0), "{error}");
            if day >= 5 * 365 {
                carried += d.outflow_t[0];
                water += river.outflow[0] * 86_400.0;
                arrived += layer.diverted_t[1];
                ssc = ssc.max(d.ssc_mg_l[0]);
            }
        }
        // Never above the transport capacity of the river that brings the load.
        assert!(ssc < 2000.0, "{body} {share}: {ssc} mg/l");
        assert!(arrived > 0.0, "{body} {share}");
        if share < 1.0 {
            let river_mg_l = carried / water * 1e6;
            assert!(
                (river_mg_l / ssc - 1.0).abs() < 0.1,
                "{body}: {river_mg_l} {ssc}"
            );
            assert!(
                (arrived / carried - 1.0).abs() < 1e-6,
                "{body}: {arrived} {carried}"
            );
        }
    }
}
