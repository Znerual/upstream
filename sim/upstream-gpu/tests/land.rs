//! The land phase on the GPU (`upstream_gpu::land`) against the CPU land phase of the basin model:
//! synthetic basins with and without land cover, layered soil, frozen ground, compaction,
//! soakaways, the lower zone or an aquifer, and hourly rain, stepped for four years on the CPU and
//! with the GPU engine attached; daily outflows, stores and the water balance within the f32
//! tolerance, and runs on the GPU identical to each other. Every test runs on each hardware adapter
//! that is present and passes without running anything when there is none.

use std::sync::Arc;

use upstream_gpu::AdapterChoice;
use upstream_gpu::land::{GpuDevice, GpuLand};
use upstream_sim::basin::{AquiferParams, Basin, BasinParams, UnitGeometry, build_aquifer};
use upstream_sim::groundwater::Link;
use upstream_sim::land::{Forcing, FrostParams, Params, State};
use upstream_sim::land_batch::LandHandle;
use upstream_sim::landcover::{ClassTable, LandCover, LandCoverParams};
use upstream_sim::quickflow::QuickPaths;
use upstream_sim::rain_cascade::CascadeParams;
use upstream_sim::river::{Reach, upstream_areas};
use upstream_sim::soil::SoilLayers;
use upstream_sim::storm_field::StormField;
use upstream_sim::subdaily::{SubdailyLayer, storm_streams};

const COMMON: &str = include_str!("../../../regions/common/landcover.toml");
const CASCADE: &str = include_str!("../../../regions/austria/rain_cascade.toml");
const UNITS: usize = 12;

fn devices() -> Vec<Arc<GpuDevice>> {
    [
        AdapterChoice::Nvidia,
        AdapterChoice::Amd,
        AdapterChoice::Intel,
    ]
    .iter()
    .filter_map(|c| GpuDevice::open(c).ok())
    .collect()
}

fn reaches() -> Vec<Reach> {
    (0..UNITS)
        .map(|i| Reach {
            downstream: (i + 1 < UNITS).then(|| (i + 1 + usize::from(i % 3 == 0)).min(UNITS - 1)),
            area_km2: 6.0 + (i % 5) as f64 * 3.0,
            length_km: 3.0,
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
struct Case {
    cover: bool,
    layers: bool,
    frost: bool,
    aquifer: bool,
    hours: bool,
}

fn basin(case: Case) -> Basin {
    let mut land = Params::default();
    if case.layers {
        land.layers = Some(SoilLayers {
            infiltration_capacity_mm: 60.0,
            saturation_runoff_share: 0.3,
            ..SoilLayers::default()
        });
    }
    if case.frost {
        land.frost = Some(FrostParams::default());
    }
    let initial = land.initial_state(0.5, 30.0);
    let mut b = Basin::new(
        reaches(),
        BasinParams {
            land,
            velocity_ms: 0.8,
        },
        initial.clone(),
    );
    if case.cover {
        let table = ClassTable::parse(COMMON).unwrap();
        let n = table.land_classes().len();
        let shares: Vec<Vec<f64>> = (0..UNITS)
            .map(|u| {
                let mut s: Vec<f64> = (0..n).map(|k| ((u * 7 + k * 3) % 5) as f64).collect();
                // Some empty classes, so that skipped tiles occur.
                s[(u + 2) % n] = 0.0;
                s
            })
            .collect();
        let area: Vec<f64> = reaches().iter().map(|r| r.area_km2).collect();
        let elevation: Vec<f64> = (0..UNITS).map(|u| 400.0 + 120.0 * u as f64).collect();
        let mut layer = LandCover::new(
            &table,
            LandCoverParams::default(),
            &shares,
            &shares,
            &area,
            &elevation,
            &initial,
        );
        layer.co2_ppm = 450.0;
        layer.skip_empty_tiles = true;
        layer.set_disconnected(3, 0.5);
        b = b.with_landcover(layer);
    }
    if case.layers {
        b.set_compaction(1, 0.6);
        b.compaction_reference = 0.1;
    }
    if case.aquifer {
        let geometry: Vec<UnitGeometry> = (0..UNITS)
            .map(|u| UnitGeometry {
                mean_elevation_m: 900.0 - 20.0 * u as f64,
                outlet_elevation_m: 600.0 - 15.0 * u as f64,
            })
            .collect();
        let links: Vec<Link> = (0..UNITS - 1)
            .map(|u| Link {
                a: u,
                b: u + 1,
                width_m: 2000.0,
                distance_m: 3000.0,
            })
            .collect();
        let aq = AquiferParams {
            conductivity_ms: 1e-4,
            specific_yield: 0.05,
            thickness_m: 50.0,
            drain_time_days: 60.0,
        };
        b = b.with_aquifer(build_aquifer(&reaches(), &geometry, links, &aq));
    }
    if case.hours {
        let cascade = CascadeParams::from_toml(CASCADE).unwrap();
        let nested: Vec<bool> = (0..UNITS).map(|u| u.is_multiple_of(2)).collect();
        let mut layer = SubdailyLayer::new(cascade, nested, vec![2.0; UNITS], 99);
        // Shared storms of the headwaters and the quick-flow paths, whose hours use the surface
        // runoff and the infiltration excess of the land phase.
        let down: Vec<Option<usize>> = reaches().iter().map(|r| r.downstream).collect();
        layer.streams = storm_streams(&down, &upstream_areas(&reaches()), 60.0);
        layer.quick = Some(QuickPaths::new(vec![2.0; UNITS], vec![0.01; UNITS]));
        b.subdaily = Some(layer);
    }
    b
}

/// Daily forcing with a seasonal cycle, cold winters, storms and dry spells.
fn forcing(day: usize) -> Vec<Forcing> {
    let season = (day as f64 / 365.25 * std::f64::consts::TAU).cos();
    (0..UNITS)
        .map(|u| {
            let x = ((day * 37 + u * 11) % 23) as f64 / 23.0;
            let storm = if (day + u).is_multiple_of(29) {
                55.0
            } else {
                0.0
            };
            Forcing {
                precipitation: if x < 0.45 {
                    18.0 * x * x + storm
                } else {
                    storm
                },
                temperature: 7.0 - 13.0 * season - 0.4 * u as f64 + 5.0 * (x - 0.5),
                pet: (2.0 - 1.8 * season).max(0.0) * (0.6 + x),
            }
        })
        .collect()
}

struct Run {
    outflow: Vec<Vec<f64>>,
    /// Hourly peaks of the nested units, day by day.
    peaks: Vec<f64>,
    columns: Vec<State>,
    storage: Vec<f64>,
    balance_error: f64,
}

fn run(mut b: Basin, days: usize) -> Run {
    let area: f64 = reaches().iter().map(|r| r.area_km2).sum();
    let start = b.storage_mm();
    let (mut input, mut output) = (0.0, 0.0);
    let mut outflow = Vec::with_capacity(days);
    let mut peaks = Vec::new();
    let mut storage = Vec::with_capacity(days);
    for d in 0..days {
        let day = b.step(&forcing(d));
        input += day.precipitation;
        output += day.evapotranspiration + day.outflow[UNITS - 1] * 86_400.0 / (area * 1000.0);
        outflow.push(day.outflow.clone());
        peaks.extend(day.subdaily.iter().flatten().map(|h| h.peak_m3s));
        storage.push(b.storage_mm());
    }
    Run {
        balance_error: start + input - output - b.storage_mm(),
        outflow,
        peaks,
        columns: b.columns.clone(),
        storage,
    }
}

fn compare(case: Case, cpu: &Run, gpu: &Run) -> (f64, f64) {
    let peak = cpu
        .outflow
        .iter()
        .flatten()
        .fold(0.0f64, |a, &b| a.max(b.abs()));
    let mut q = 0.0f64;
    for (a, b) in cpu.outflow.iter().zip(&gpu.outflow) {
        for (x, y) in a.iter().zip(b) {
            q = q.max((x - y).abs() / peak);
        }
    }
    let mut s = 0.0f64;
    for (a, b) in cpu.storage.iter().zip(&gpu.storage) {
        s = s.max((a - b).abs());
    }
    println!(
        "{case:?}: max outflow difference {q:.2e} of the peak, storage {s:.2e} mm; balance error CPU {:.2e}, GPU {:.2e} mm",
        cpu.balance_error, gpu.balance_error
    );
    (q, s)
}

/// The cascade of the region with a moving storm field (the fitted values of 2026-12-18).
fn field_cascade() -> CascadeParams {
    let mut c = CascadeParams::from_toml(CASCADE).unwrap();
    c.storm = Some(StormField {
        length_km: [100.0, 100.0],
        nugget: [0.1, 0.1],
        speed_kmh: [130.0, 65.0],
    });
    c
}

/// The basin's hourly rain from the storm field, the units 7 km apart on a row from west to east
/// and 5 km apart between the rows, in the projected coordinates of a region.
fn with_field(mut b: Basin) -> Basin {
    if let Some(sd) = b.subdaily.as_mut() {
        sd.cascade = field_cascade();
        sd.set_positions(
            (0..UNITS)
                .map(|u| (4600.0 + 7.0 * (u % 4) as f64, 2800.0 - 5.0 * (u / 4) as f64))
                .collect(),
        );
        assert!(sd.field().is_some());
    }
    b
}

fn with_engine(b: Basin, dev: &Arc<GpuDevice>, engine_hours: bool) -> Basin {
    let cascade = CascadeParams::from_toml(CASCADE).unwrap();
    with_engine_cascade(b, dev, engine_hours, &cascade)
}

fn with_engine_cascade(
    mut b: Basin,
    dev: &Arc<GpuDevice>,
    engine_hours: bool,
    cascade: &CascadeParams,
) -> Basin {
    let engine = GpuLand::new(Arc::clone(dev), engine_hours.then_some(cascade)).unwrap();
    let mut h = LandHandle::new(Arc::new(engine));
    h.engine_hours = engine_hours;
    b.land_engine = Some(h);
    b
}

const DAYS: usize = 4 * 365;

#[test]
#[ignore = "slow tier"]
fn land_phase_on_the_gpu_matches_the_cpu() {
    let devs = devices();
    if devs.is_empty() {
        println!("no GPU adapter: nothing to compare");
        return;
    }
    let cases = [
        Case {
            cover: false,
            layers: false,
            frost: false,
            aquifer: false,
            hours: false,
        },
        Case {
            cover: false,
            layers: true,
            frost: true,
            aquifer: false,
            hours: false,
        },
        Case {
            cover: true,
            layers: false,
            frost: false,
            aquifer: false,
            hours: false,
        },
        Case {
            cover: true,
            layers: true,
            frost: true,
            aquifer: false,
            hours: true,
        },
        Case {
            cover: true,
            layers: true,
            frost: false,
            aquifer: true,
            hours: true,
        },
    ];
    for dev in &devs {
        println!("adapter {}", dev.describe());
        for case in cases {
            let cpu = run(basin(case), DAYS);
            let gpu = run(with_engine(basin(case), dev, false), DAYS);
            let (q, s) = compare(case, &cpu, &gpu);
            assert!(q < 1e-5, "{case:?}: outflow differs by {q:.2e} of the peak");
            assert!(s < 1e-3, "{case:?}: storage differs by {s:.2e} mm");
            assert!(
                gpu.balance_error.abs() < 1e-3,
                "{case:?}: GPU balance error"
            );
            let top = cpu.peaks.iter().copied().fold(1e-9, f64::max);
            assert_eq!(cpu.peaks.len(), gpu.peaks.len());
            for (c, g) in cpu.peaks.iter().zip(&gpu.peaks) {
                assert!((c - g).abs() < 1e-5 * top, "{case:?}: hourly peak {c} {g}");
            }
            for (c, g) in cpu.columns.iter().zip(&gpu.columns) {
                assert!((c.total() - g.total()).abs() < 1e-2, "{c:?} {g:?}");
            }
            // Run to run on the GPU: identical.
            let again = run(with_engine(basin(case), dev, false), DAYS);
            assert_eq!(gpu.outflow, again.outflow, "{case:?}: GPU runs differ");
        }
    }
}

/// The rain cascade on the GPU draws the same hours as on the CPU (same SplitMix64 stream per
/// seed, day and unit): almost every wet unit-day agrees to f32 rounding; a draw within about 1e-7
/// of a branching boundary may take the other branch. The hourly statistics agree.
#[test]
#[ignore = "slow tier"]
fn cascade_on_the_gpu_draws_the_cpu_hours() {
    let devs = devices();
    if devs.is_empty() {
        println!("no GPU adapter: nothing to compare");
        return;
    }
    let case = Case {
        cover: true,
        layers: true,
        frost: false,
        aquifer: true,
        hours: true,
    };
    let hours = |mut b: Basin| -> Vec<Vec<Option<[f64; 24]>>> {
        if let Some(sd) = b.subdaily.as_mut() {
            sd.nested = vec![true; UNITS];
        }
        (0..DAYS)
            .map(|d| {
                let day = b.step(&forcing(d));
                day.subdaily
                    .iter()
                    .map(|h| h.as_ref().map(|h| h.rain_mm))
                    .collect()
            })
            .collect()
    };
    let cpu = hours(basin(case));
    for dev in &devs {
        let gpu = hours(with_engine(basin(case), dev, true));
        let (mut wet, mut same) = (0usize, 0usize);
        let (mut peak_cpu, mut peak_gpu) = (0.0, 0.0);
        for (c, g) in cpu.iter().zip(&gpu) {
            for (c, g) in c.iter().zip(g) {
                let (c, g) = (c.unwrap(), g.unwrap());
                let total: f64 = c.iter().sum();
                assert!((total - g.iter().sum::<f64>()).abs() < 1e-4 * total.max(1.0));
                if total <= 0.0 {
                    continue;
                }
                wet += 1;
                let diff = c
                    .iter()
                    .zip(&g)
                    .fold(0.0f64, |a, (x, y)| a.max((x - y).abs()));
                if diff < 1e-4 * total {
                    same += 1;
                }
                peak_cpu += c.iter().copied().fold(0.0, f64::max) / total;
                peak_gpu += g.iter().copied().fold(0.0, f64::max) / total;
            }
        }
        let share = same as f64 / wet as f64;
        println!(
            "{}: {same} of {wet} wet unit-days drew the same hours ({:.4}); mean share of the wettest hour CPU {:.4}, GPU {:.4}",
            dev.describe(),
            share,
            peak_cpu / wet as f64,
            peak_gpu / wet as f64
        );
        assert!(share > 0.99, "{share}");
        assert!((peak_cpu - peak_gpu).abs() / peak_cpu < 0.01);
    }
}

/// The storm field on the GPU draws the same hours as on the CPU (the same hashed lattice nodes
/// and keys in 64-bit integers, the weights, the sum and Phi in f32): almost every wet unit-day
/// agrees; a number within about 1e-6 of a branching boundary may take the other branch. The
/// neighbouring units' hours are correlated on both.
#[test]
#[ignore = "slow tier"]
fn storm_field_on_the_gpu_draws_the_cpu_hours() {
    let devs = devices();
    if devs.is_empty() {
        println!("no GPU adapter: nothing to compare");
        return;
    }
    let case = Case {
        cover: true,
        layers: true,
        frost: false,
        aquifer: true,
        hours: true,
    };
    let hours = |mut b: Basin| -> Vec<Vec<Option<[f64; 24]>>> {
        if let Some(sd) = b.subdaily.as_mut() {
            sd.nested = vec![true; UNITS];
        }
        (0..DAYS)
            .map(|d| {
                let day = b.step(&forcing(d));
                day.subdaily
                    .iter()
                    .map(|h| h.as_ref().map(|h| h.rain_mm))
                    .collect()
            })
            .collect()
    };
    let neighbours = |run: &Vec<Vec<Option<[f64; 24]>>>| {
        // Mean correlation of the hours of units 0 and 1 (7 km apart) on days both are wet.
        let (mut sum, mut n) = (0.0, 0usize);
        for day in run {
            let (a, b) = (day[0].unwrap(), day[1].unwrap());
            let mean = |v: &[f64; 24]| v.iter().sum::<f64>() / 24.0;
            let (ma, mb) = (mean(&a), mean(&b));
            let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
            for (x, y) in a.iter().zip(&b) {
                ab += (x - ma) * (y - mb);
                aa += (x - ma).powi(2);
                bb += (y - mb).powi(2);
            }
            if aa > 0.0 && bb > 0.0 {
                sum += ab / (aa * bb).sqrt();
                n += 1;
            }
        }
        sum / n as f64
    };
    let cpu = hours(with_field(basin(case)));
    let near_cpu = neighbours(&cpu);
    let old = neighbours(&hours(basin(case)));
    println!(
        "units 7 km apart: correlation of the hours {near_cpu:.3} (shared storms of the old mode {old:.3})"
    );
    // On every wet day, whatever the two totals: lower than the stations' 0.64 on heavy days.
    assert!(near_cpu > 0.35 && near_cpu > old + 0.3, "{near_cpu}");
    for dev in &devs {
        let gpu = hours(with_engine_cascade(
            with_field(basin(case)),
            dev,
            true,
            &field_cascade(),
        ));
        let (mut wet, mut same) = (0usize, 0usize);
        for (c, g) in cpu.iter().zip(&gpu) {
            for (c, g) in c.iter().zip(g) {
                let (c, g) = (c.unwrap(), g.unwrap());
                let total: f64 = c.iter().sum();
                assert!((total - g.iter().sum::<f64>()).abs() < 1e-4 * total.max(1.0));
                if total <= 0.0 {
                    continue;
                }
                wet += 1;
                let diff = c
                    .iter()
                    .zip(&g)
                    .fold(0.0f64, |a, (x, y)| a.max((x - y).abs()));
                if diff < 1e-4 * total {
                    same += 1;
                }
            }
        }
        let share = same as f64 / wet as f64;
        let near_gpu = neighbours(&gpu);
        println!(
            "{}: {same} of {wet} wet unit-days drew the same hours ({share:.4}); correlation of the neighbours CPU {near_cpu:.4}, GPU {near_gpu:.4}",
            dev.describe()
        );
        assert!(share > 0.99, "{share}");
        assert!((near_cpu - near_gpu).abs() < 0.01);
    }
}

/// Preview ensembles with the members' land phase batched on the GPU
/// (`observe::ensemble::run_batched`) against the CPU ensemble (`ensemble::run`): every member's
/// season values within the f32 tolerance, with the hours from the CPU and drawn on the GPU.
#[test]
#[ignore = "slow tier"]
fn batched_ensemble_on_the_gpu_matches_the_cpu_ensemble() {
    use upstream_sim::observe::ensemble::{self, EnsembleConfig, Target};
    let devs = devices();
    if devs.is_empty() {
        println!("no GPU adapter: nothing to compare");
        return;
    }
    let history: Vec<Vec<Vec<Forcing>>> = (0..6)
        .map(|y| (0..365).map(|d| forcing(d + 365 * y)).collect())
        .collect();
    let targets = [
        Target::Discharge(UNITS - 1),
        Target::PeakDischarge(UNITS - 1),
        Target::LowDischarge(3),
        Target::BasinStorage,
        Target::GroundwaterHead(2),
    ];
    let mut cfg = EnsembleConfig::new(16, 4, 91, 7);
    cfg.threads = 4;
    for (aquifer, field) in [(true, false), (false, false), (true, true)] {
        let case = Case {
            cover: true,
            layers: true,
            frost: true,
            aquifer,
            hours: true,
        };
        let mut start = basin(case);
        if field {
            start = with_field(start);
        }
        for d in 0..200 {
            start.step(&forcing(d));
        }
        let targets: Vec<Target> = targets
            .iter()
            .copied()
            .filter(|t| aquifer || !matches!(t, Target::GroundwaterHead(_)))
            .collect();
        let cpu = ensemble::run(&start, &history, &targets, &cfg).unwrap();
        for dev in &devs {
            let cascade = if field {
                field_cascade()
            } else {
                CascadeParams::from_toml(CASCADE).unwrap()
            };
            for engine_hours in [false, true] {
                let engine =
                    GpuLand::new(Arc::clone(dev), engine_hours.then_some(&cascade)).unwrap();
                let gpu =
                    ensemble::run_batched(&start, &history, &targets, &cfg, &engine, engine_hours)
                        .unwrap();
                let mut worst = 0.0f64;
                for (t, (c, g)) in cpu.members.iter().zip(&gpu.members).enumerate() {
                    for (cs, gs) in c.iter().zip(g) {
                        for (x, y) in cs.iter().zip(gs) {
                            let scale = cs.iter().fold(1e-9f64, |a, v| a.max(v.abs()));
                            let rel = (x - y).abs() / scale;
                            assert!(rel < 1e-4, "target {t}: {x} vs {y}");
                            worst = worst.max(rel);
                        }
                    }
                }
                println!(
                    "{}: aquifer {aquifer}, storm field {field}, hours on the GPU {engine_hours}: largest member difference {worst:.2e} of the target's scale",
                    dev.describe()
                );
                let again =
                    ensemble::run_batched(&start, &history, &targets, &cfg, &engine, engine_hours)
                        .unwrap();
                assert_eq!(gpu.members, again.members, "batched runs differ");
            }
        }
    }
}

/// A basin with glaciers in three units (temperature-index path, firn, an observed ice albedo on
/// one band, the Brock snow albedo on request), warm enough for ice melt and retreat.
fn glacier_basin(brock: bool) -> Basin {
    use upstream_sim::glacier::{Glacier, GlacierBand, GlacierParams, Retreat};
    use upstream_sim::glacier_layer::{GlacierLayer, enable_firn, temperature_index_params};
    let case = Case {
        cover: true,
        layers: true,
        frost: false,
        aquifer: true,
        hours: false,
    };
    let b = basin(case);
    let band = |z: f64, a: f64, h: f64| GlacierBand::new(z, a, h);
    let mut glaciers: Vec<Option<Glacier>> = vec![None; UNITS];
    glaciers[UNITS - 1] = Some(Glacier::new(vec![
        band(2700.0, 1.0, 30.0),
        band(2900.0, 1.2, 60.0),
        band(3100.0, 0.8, 50.0),
    ]));
    glaciers[UNITS - 2] = Some(Glacier::new(vec![
        band(2800.0, 0.6, 25.0),
        band(3000.0, 0.4, 35.0),
    ]));
    let mut thin = Glacier::new(vec![band(2600.0, 0.3, 4.0)]);
    // Precipitation factors per band (`glacier_balance_fit`).
    for (b, f) in glaciers
        .iter_mut()
        .flatten()
        .flat_map(|g| &mut g.bands)
        .zip([1.4, 0.8])
    {
        b.precipitation_factor = f;
    }
    thin.bands[0].ice_albedo = Some(0.25);
    glaciers[UNITS - 3] = Some(thin);
    let params = GlacierParams {
        retreat: Retreat::DeltaHBySize,
        precipitation_gradient: 0.0002,
        ..GlacierParams::default()
    };
    let area: Vec<f64> = reaches().iter().map(|r| r.area_km2).collect();
    let elevation: Vec<f64> = (0..UNITS).map(|u| 1800.0 + 50.0 * u as f64).collect();
    let mut layer = GlacierLayer::new(params, glaciers, vec![47.0; UNITS], elevation, area);
    layer.index_params = temperature_index_params(&layer.params, 4.0, 0.0, 6.5);
    if brock {
        layer.index_params.snow.albedo.brock = Some((0.713, 0.112));
    } else {
        layer.index_params.snow.albedo.degree_day_reference = Some(0.6);
    }
    enable_firn(&mut layer, 4.0, 6.5);
    layer.use_weather = false;
    b.with_glaciers(layer)
}

/// The glaciers on the GPU (`glacier.wgsl`) against the CPU: four years with year ends, one basin
/// (state to the GPU and back every day) and a batched ensemble (state on the GPU, blocks of days).
#[test]
#[ignore = "slow tier"]
fn glaciers_on_the_gpu_match_the_cpu() {
    use upstream_sim::observe::ensemble::{self, EnsembleConfig, Target};
    let devs = devices();
    if devs.is_empty() {
        println!("no GPU adapter: nothing to compare");
        return;
    }
    let warm = |d: usize| {
        let mut f = forcing(d);
        for x in &mut f {
            x.temperature += 4.0;
        }
        f
    };
    for brock in [false, true] {
        let run_glaciers = |mut b: Basin| -> (Vec<f64>, Vec<f64>, f64) {
            let (mut q, mut melt) = (Vec::new(), Vec::new());
            for d in 0..DAYS {
                let day = b.step(&warm(d));
                q.push(day.outflow[UNITS - 1]);
                melt.push(day.glacier_melt + day.glacier_snow_melt);
            }
            let ice = b.glaciers.as_ref().unwrap().ice_volume_km3();
            (q, melt, ice)
        };
        let cpu = run_glaciers(glacier_basin(brock));
        for dev in &devs {
            let gpu = run_glaciers(with_engine(glacier_basin(brock), dev, false));
            let peak = cpu.0.iter().fold(1e-9f64, |a, &b| a.max(b));
            let dq = cpu
                .0
                .iter()
                .zip(&gpu.0)
                .fold(0.0f64, |a, (x, y)| a.max((x - y).abs() / peak));
            let total: f64 = cpu.1.iter().sum();
            let dm = (total - gpu.1.iter().sum::<f64>()).abs() / total;
            let dv = (cpu.2 - gpu.2).abs() / cpu.2;
            println!(
                "{} (Brock albedo {brock}): outlet flow within {dq:.2e} of the peak, glacier melt over four years within {dm:.2e}, ice volume within {dv:.2e}",
                dev.describe()
            );
            assert!(dq < 1e-4 && dm < 1e-4 && dv < 1e-5, "{dq} {dm} {dv}");
        }
    }
    // Batched ensemble with glaciers: blocks end before the year end.
    let mut start = glacier_basin(false);
    for d in 0..200 {
        start.step(&warm(d));
    }
    let history: Vec<Vec<Vec<Forcing>>> = (0..4)
        .map(|y| (0..365).map(|d| warm(d + 365 * y)).collect())
        .collect();
    let targets = [Target::Discharge(UNITS - 1), Target::BasinStorage];
    let mut cfg = EnsembleConfig::new(8, 6, 91, 3);
    cfg.threads = 4;
    let cpu = ensemble::run(&start, &history, &targets, &cfg).unwrap();
    for dev in &devs {
        let engine = GpuLand::new(Arc::clone(dev), None).unwrap();
        let gpu = ensemble::run_batched(&start, &history, &targets, &cfg, &engine, false).unwrap();
        let mut worst = 0.0f64;
        for (c, g) in cpu.members.iter().zip(&gpu.members) {
            for (cs, gs) in c.iter().zip(g) {
                let scale = cs.iter().fold(1e-9f64, |a, v| a.max(v.abs()));
                for (x, y) in cs.iter().zip(gs) {
                    worst = worst.max((x - y).abs() / scale);
                }
            }
        }
        println!(
            "{}: batched ensemble with glaciers, largest member difference {worst:.2e}",
            dev.describe()
        );
        assert!(worst < 1e-4, "{worst}");
    }
}
