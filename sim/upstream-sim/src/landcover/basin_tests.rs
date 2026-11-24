//! Tests of the land-cover layer inside a [`Basin`].

use super::{ClassTable, LandCover, LandCoverParams};
use crate::basin::{Basin, BasinParams};
use crate::land::{Forcing, Params, State};
use crate::river::Reach;

const COMMON: &str = include_str!("../../../../regions/common/landcover.toml");

fn reaches() -> Vec<Reach> {
    vec![
        Reach {
            downstream: Some(2),
            area_km2: 12.0,
            length_km: 4.0,
        },
        Reach {
            downstream: Some(2),
            area_km2: 8.0,
            length_km: 3.0,
        },
        Reach {
            downstream: None,
            area_km2: 5.0,
            length_km: 2.0,
        },
    ]
}

fn params() -> BasinParams {
    BasinParams {
        land: Params::default(),
        velocity_ms: 0.8,
    }
}

fn start() -> State {
    State {
        soil: 60.0,
        ..State::default()
    }
}

fn forcing(day: usize) -> Vec<Forcing> {
    let t = 6.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
    (0..3)
        .map(|u| Forcing {
            precipitation: ((day + u) % 4) as f64 * 3.0,
            temperature: t - u as f64,
            pet: (1.5 - 1.5 * (day as f64 / 365.25 * std::f64::consts::TAU).cos()).max(0.0),
        })
        .collect()
}

/// Shares in the order of the common table's land classes (two conifer and broadleaf forest
/// classes, shrub, grass, crop, wetland, built, bare).
fn shares(forest: f64) -> Vec<Vec<f64>> {
    let rest = 1.0 - forest;
    vec![
        vec![
            forest * 0.6,
            forest * 0.4,
            0.0,
            rest * 0.4,
            rest * 0.5,
            0.0,
            rest * 0.1,
            0.0
        ];
        3
    ]
}

fn basin_with(table_text: &str, shares: Vec<Vec<f64>>) -> Basin {
    let table = ClassTable::parse(table_text).unwrap();
    let areas: Vec<f64> = reaches().iter().map(|r| r.area_km2).collect();
    let layer = LandCover::new(
        &table,
        LandCoverParams::default(),
        &shares,
        &shares,
        &areas,
        &[600.0, 700.0, 500.0],
        &start(),
    );
    Basin::new(reaches(), params(), start()).with_landcover(layer)
}

#[test]
fn basin_with_land_cover_conserves_water_through_a_land_use_change() {
    let mut basin = basin_with(COMMON, shares(0.5));
    basin.landcover.as_mut().unwrap().co2_ppm = 420.0;
    let initial = basin.storage_mm();
    let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
    for day in 0..1500 {
        if day == 600 {
            // Unit 0: half of its fields become town, forest takes the rest of the change.
            let mut s = basin.landcover.as_ref().unwrap().shares(0).to_vec();
            s[4] -= 0.2;
            s[6] += 0.1;
            s[0] += 0.1;
            let released = basin.change_land_use(0, &s);
            assert!(released >= 0.0);
        }
        let d = basin.step(&forcing(day));
        p += d.precipitation;
        et += d.evapotranspiration;
        q_out += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
    }
    let error = initial + p - et - q_out - basin.storage_mm();
    assert!(error.abs() < 1e-5, "balance error {error} mm");
    assert!(et > 0.0 && q_out > 0.0);
}

#[test]
fn a_single_neutral_class_reproduces_the_plain_basin() {
    // One class with Kc 1, no canopy, no impervious share: the tile is the land column.
    let neutral = "[phenology]\npeak_doy = 196\n[co2]\nreference_ppm = 300.0\nslope_per_ppm = 2.4e-4\n\
        [[class]]\nname = \"all\"\ngroup = \"all\"\nkind = \"land\"\nkc_min = 1.0\nkc_max = 1.0\n\
        lai_min = 0.0\nlai_max = 0.0\nlai_storage_mm = 0.2\nwet_evap_ratio = 0.0\nroot_depth_m = 1.0\n\
        albedo_free = 0.2\nalbedo_snow = 0.7\nmelt_scale = 1.0\nimpervious = 0.0\nco2_sensitivity = 1.0\n";
    let mut plain = Basin::new(reaches(), params(), start());
    let mut tiled = basin_with(neutral, vec![vec![1.0]; 3]);
    for day in 0..1000 {
        let a = plain.step(&forcing(day));
        let b = tiled.step(&forcing(day));
        assert!(
            (a.outflow[2] - b.outflow[2]).abs() < 1e-9,
            "day {day}: {} vs {}",
            a.outflow[2],
            b.outflow[2]
        );
        assert!((a.evapotranspiration - b.evapotranspiration).abs() < 1e-9);
    }
}

#[test]
fn more_forest_means_more_evapotranspiration_and_less_runoff() {
    let run = |forest: f64| {
        let mut b = basin_with(COMMON, shares(forest));
        let (mut et, mut q) = (0.0, 0.0);
        for day in 0..2200 {
            let d = b.step(&forcing(day));
            if day >= 700 {
                et += d.evapotranspiration;
                q += d.runoff;
            }
        }
        (et, q)
    };
    let (et_low, q_low) = run(0.2);
    let (et_high, q_high) = run(0.8);
    assert!(et_high > et_low, "{et_high} {et_low}");
    assert!(q_high < q_low, "{q_high} {q_low}");
}

#[test]
fn converting_fields_to_town_raises_fast_runoff() {
    let fast = |built: f64| {
        let mut s = shares(0.3);
        for row in &mut s {
            row[4] = 0.5 - built;
            row[6] = 0.1 + built;
        }
        let mut b = basin_with(COMMON, s);
        let mut peak: f64 = 0.0;
        for day in 0..1200 {
            peak = peak.max(b.step(&forcing(day)).outflow[2]);
        }
        peak
    };
    assert!(fast(0.4) > fast(0.0));
}

#[test]
fn land_cover_with_the_snow_layer_conserves_water() {
    use crate::basin::SnowLayer;
    use crate::climate::DailyWeather;
    use crate::snow::SnowParams;
    let mut basin = basin_with(COMMON, shares(0.5)).with_snow(SnowLayer::new(
        SnowParams::default(),
        vec![47.8; 3],
        vec![600.0, 700.0, 500.0],
    ));
    let initial = basin.storage_mm();
    let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
    for day in 0..1200 {
        let f = forcing(day);
        let season = (day as f64 / 365.25 * std::f64::consts::TAU).cos();
        let weather: Vec<DailyWeather> = f
            .iter()
            .map(|x| DailyWeather {
                precipitation_mm: x.precipitation,
                t_min_c: x.temperature - 4.0,
                t_max_c: x.temperature + 4.0,
                vapour_pressure_kpa: 0.7,
                solar_radiation_mj: 12.0 - 9.0 * season,
                wind_2m_ms: 2.0,
                pressure_kpa: 93.0,
            })
            .collect();
        let d = basin.step_weather(&f, Some(&weather));
        p += d.precipitation;
        et += d.evapotranspiration;
        q_out += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
    }
    let error = initial + p - et - q_out - basin.storage_mm();
    assert!(error.abs() < 1e-5, "balance error {error} mm");
}

/// Land-use change in a unit that is partly wetland: the water released from the land tiles covers only
/// the land without the wetland (the column's area in `storage_mm`), so the storage stays the same.
#[test]
fn land_use_change_next_to_a_wetland_conserves_storage() {
    let params = crate::wetland::WetlandParams::from_toml(include_str!(
        "../../../../regions/common/wetlands.toml"
    ))
    .unwrap();
    let mut basin = basin_with(COMMON, shares(0.5)).with_wetlands(
        crate::wetland::WetlandLayer::new(params, vec![0.3, 0.0, 0.0]),
    );
    for day in 0..200 {
        basin.step(&forcing(day));
    }
    let before = basin.storage_mm();
    let mut s = basin.landcover.as_ref().unwrap().shares(0).to_vec();
    // Fields to town: the pervious area shrinks and water is released into the reach.
    s[4] -= 0.25;
    s[6] += 0.25;
    let released = basin.change_land_use(0, &s);
    assert!(released > 0.0);
    let after = basin.storage_mm();
    assert!((after - before).abs() < 1e-9, "storage {before} -> {after}");
}

/// Basin with the layered soil ([`crate::soil`]) and the common class table.
fn layered_basin(shares: Vec<Vec<f64>>) -> Basin {
    let table = ClassTable::parse(COMMON).unwrap();
    let areas: Vec<f64> = reaches().iter().map(|r| r.area_km2).collect();
    let mut p = params();
    p.land.layers = Some(crate::soil::SoilLayers {
        infiltration_capacity_mm: 60.0,
        ..crate::soil::SoilLayers::default()
    });
    let initial = p.land.initial_state(0.5, 0.0);
    let layer = LandCover::new(
        &table,
        LandCoverParams::default(),
        &shares,
        &shares,
        &areas,
        &[600.0, 700.0, 500.0],
        &initial,
    );
    Basin::new(reaches(), p, initial).with_landcover(layer)
}

#[test]
fn layered_soil_conserves_water_through_land_use_and_compaction_changes() {
    let mut basin = layered_basin(shares(0.5));
    let initial = basin.storage_mm();
    let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
    for day in 0..1500 {
        if day == 500 {
            let mut s = basin.landcover.as_ref().unwrap().shares(1).to_vec();
            s[0] += s[4];
            s[4] = 0.0;
            basin.change_land_use(1, &s);
        }
        if day == 700 {
            basin.set_compaction(0, 0.8);
        }
        let mut f = forcing(day);
        if day % 50 == 0 {
            for x in &mut f {
                x.precipitation += 60.0;
            }
        }
        let d = basin.step(&f);
        p += d.precipitation;
        et += d.evapotranspiration;
        q_out += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
        assert!(
            basin
                .columns
                .iter()
                .all(|c| c.soil >= 0.0 && c.subsoil >= 0.0)
        );
    }
    let error = initial + p - et - q_out - basin.storage_mm();
    assert!(error.abs() < 1e-6, "balance error {error} mm");
}

/// The game levers on the layered soil: turning fields into forest lets more of a storm
/// infiltrate, compacting the surface sheds more as fast runoff.
#[test]
fn land_use_and_compaction_change_the_infiltration_of_a_storm() {
    let storm_runoff = |forest: f64, compaction: f64| {
        let mut b = layered_basin(shares(forest));
        for u in 0..3 {
            b.set_compaction(u, compaction);
        }
        for day in 0..200 {
            b.step(&forcing(day));
        }
        let storm: Vec<Forcing> = (0..3)
            .map(|_| Forcing {
                precipitation: 50.0,
                temperature: 18.0,
                pet: 2.0,
            })
            .collect();
        b.step(&storm).runoff
    };
    let fields = storm_runoff(0.1, 0.0);
    let forest = storm_runoff(0.9, 0.0);
    let compacted = storm_runoff(0.1, 0.7);
    assert!(forest < fields - 0.5, "forest {forest} fields {fields}");
    assert!(
        compacted > fields + 1.0,
        "compacted {compacted} fields {fields}"
    );
    // The single-store soil ignores compaction.
    let mut plain = basin_with(COMMON, shares(0.1));
    let mut packed = basin_with(COMMON, shares(0.1));
    packed.set_compaction(0, 1.0);
    for day in 0..100 {
        assert_eq!(
            plain.step(&forcing(day)).runoff,
            packed.step(&forcing(day)).runoff
        );
    }
}

// ----- floodplains, storm water and compaction (game levers of roadmap item 14) -----------

fn plain_params(area_m2: f64, threshold_m3s: f64) -> crate::floodplain::FloodplainParams {
    crate::floodplain::FloodplainParams {
        area_m2,
        max_depth_m: 1.0,
        threshold_m3s,
        inflow_share: 0.5,
        release_days: 5.0,
        seepage_mm_day: 10.0,
    }
}

fn with_aquifer(b: Basin) -> Basin {
    use crate::basin::{AquiferParams, UnitGeometry, build_aquifer};
    use crate::groundwater::Link;
    let geometry: Vec<UnitGeometry> = [(900.0, 600.0), (850.0, 600.0), (650.0, 500.0)]
        .iter()
        .map(|&(m, o)| UnitGeometry {
            mean_elevation_m: m,
            outlet_elevation_m: o,
        })
        .collect();
    let links = vec![
        Link {
            a: 0,
            b: 2,
            width_m: 3000.0,
            distance_m: 4000.0,
        },
        Link {
            a: 1,
            b: 2,
            width_m: 2000.0,
            distance_m: 3500.0,
        },
    ];
    let aq = AquiferParams {
        conductivity_ms: 1e-4,
        specific_yield: 0.05,
        thickness_m: 50.0,
        drain_time_days: 60.0,
    };
    b.with_aquifer(build_aquifer(&reaches(), &geometry, links, &aq))
}

/// Storm days every 30 days on the shared forcing.
fn stormy(day: usize) -> Vec<Forcing> {
    let mut f = forcing(day);
    if day.is_multiple_of(30) {
        for x in &mut f {
            x.precipitation += 70.0;
            x.temperature = x.temperature.max(12.0);
        }
    }
    f
}

/// Water balance of the basin with a floodplain, a storm-water basin with an infiltrating
/// floor, disconnected roofs and a compaction path, with the conceptual lower zone and with an
/// aquifer; the stores are changed during the run.
#[test]
fn floodplains_and_storm_water_conserve_water_in_both_groundwater_modes() {
    for aquifer in [false, true] {
        let mut basin = layered_basin(shares(0.3));
        if aquifer {
            basin = with_aquifer(basin);
        }
        basin.compaction_reference = 0.3;
        let initial = basin.storage_mm();
        let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
        for day in 0..1200 {
            match day {
                100 => {
                    basin.set_floodplain(0, Some(plain_params(1.5e6, 0.3)));
                    basin.set_floodplain(2, Some(plain_params(1.0e6, 0.6)));
                    basin.set_polder(
                        2,
                        Some(crate::floodplain::FloodplainParams {
                            inflow_share: 1.0,
                            max_depth_m: 3.0,
                            ..plain_params(0.5e6, 1.2)
                        }),
                    );
                    basin.set_storm_basin(1, 20_000.0, 8_000.0, 1.0, 200.0);
                    basin.set_disconnected(1, 0.5);
                    basin.set_compaction(0, 0.1);
                }
                600 => {
                    // A smaller floodplain, a removed one, a smaller basin.
                    basin.set_floodplain(0, Some(plain_params(0.4e6, 0.3)));
                    basin.set_floodplain(2, None);
                    basin.set_polder(2, None);
                    basin.set_storm_basin(1, 2_000.0, 800.0, 1.0, 200.0);
                }
                900 => basin.set_storm_basin(1, 0.0, 0.0, 1.0, 0.0),
                _ => {}
            }
            let d = basin.step(&stormy(day));
            p += d.precipitation;
            et += d.evapotranspiration;
            q_out += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
        }
        let error = initial + p - et - q_out - basin.storage_mm();
        assert!(
            error.abs() < 1e-6,
            "aquifer {aquifer}: balance error {error} mm"
        );
    }
}

/// A reconnected floodplain on the headwater lowers the highest daily flow at the outlet and
/// adds recharge to the aquifer below it.
#[test]
fn a_floodplain_lowers_the_outlet_peak_and_recharges_the_aquifer() {
    let run = |plain: bool| {
        let mut b = with_aquifer(layered_basin(shares(0.3)));
        for day in 0..200 {
            b.step(&forcing(day));
        }
        if plain {
            b.set_floodplain(0, Some(plain_params(2.0e6, 0.4)));
        }
        let (mut peak, mut recharge) = (0.0f64, 0.0);
        for day in 200..800 {
            let d = b.step(&stormy(day));
            peak = peak.max(d.outflow[2]);
            recharge += d.aquifer_recharge_mm[0];
        }
        (peak, recharge)
    };
    let (open, r_open) = run(false);
    let (with, r_with) = run(true);
    assert!(with < 0.97 * open, "peak {with} vs {open}");
    assert!(r_with > r_open, "recharge {r_with} vs {r_open}");
}

/// Storm water: disconnecting roofs sends a storm's urban runoff into the ground (less runoff on
/// the storm day, more water in the ground), a retention basin moves part of it to the next day.
#[test]
fn storm_water_measures_lower_the_urban_runoff_of_a_storm() {
    // A town-heavy unit: half of the land built.
    let town = vec![vec![0.1, 0.1, 0.0, 0.2, 0.1, 0.0, 0.5, 0.0]; 3];
    let storm_day = |disconnected: f64, basin_m3: f64| {
        let mut b = layered_basin(town.clone());
        for day in 0..200 {
            b.step(&forcing(day));
        }
        for u in 0..3 {
            b.set_disconnected(u, disconnected);
            if basin_m3 > 0.0 {
                b.set_storm_basin(u, basin_m3, 0.0, 1.0, 0.0);
            }
        }
        let storm: Vec<Forcing> = (0..3)
            .map(|_| Forcing {
                precipitation: 40.0,
                temperature: 15.0,
                pet: 2.0,
            })
            .collect();
        let d = b.step(&storm);
        (d.runoff, b.storage_mm())
    };
    let (open, stored_open) = storm_day(0.0, 0.0);
    let (soaked, stored_soaked) = storm_day(0.5, 0.0);
    let (held, _) = storm_day(0.0, 200_000.0);
    assert!(soaked < open - 2.0, "soakaways {soaked} vs {open}");
    // What the soakaways took stays in the ground (upper zone, then interflow or percolation).
    assert!(stored_soaked > stored_open + 2.0);
    assert!(held < open - 2.0, "basin {held} vs {open}");
}

/// Compaction acts through the class exposure: a forest unit with no exposure does not respond,
/// fields do; against a compaction reference a loose field sheds less than the calibrated one.
#[test]
fn compaction_acts_on_the_exposed_classes_and_against_the_reference() {
    // The shipped table gives forests no exposure and cropland full exposure.
    let table = COMMON;
    let storm = |forest: f64, compaction: f64, reference: f64| {
        let tbl = ClassTable::parse(table).unwrap();
        let areas: Vec<f64> = reaches().iter().map(|r| r.area_km2).collect();
        let mut p = params();
        p.land.layers = Some(crate::soil::SoilLayers {
            infiltration_capacity_mm: 60.0,
            ..crate::soil::SoilLayers::default()
        });
        let initial = p.land.initial_state(0.5, 0.0);
        let s = if forest >= 1.0 {
            vec![vec![0.6, 0.4, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]; 3]
        } else {
            shares(forest)
        };
        let layer = LandCover::new(
            &tbl,
            LandCoverParams::default(),
            &s,
            &s,
            &areas,
            &[600.0, 700.0, 500.0],
            &initial,
        );
        let mut b = Basin::new(reaches(), p, initial).with_landcover(layer);
        b.compaction_reference = reference;
        for u in 0..3 {
            b.set_compaction(u, compaction);
        }
        for day in 0..200 {
            b.step(&forcing(day));
        }
        let wet: Vec<Forcing> = (0..3)
            .map(|_| Forcing {
                precipitation: 50.0,
                temperature: 18.0,
                pet: 2.0,
            })
            .collect();
        b.step(&wet).runoff
    };
    assert_eq!(storm(1.0, 0.0, 0.0), storm(1.0, 0.8, 0.0));
    assert!(storm(0.1, 0.8, 0.0) > storm(0.1, 0.0, 0.0) + 1.0);
    // Calibrated at 30 percent compaction: the reference compaction reproduces the absolute run
    // without compaction, a looser field sheds less.
    let calibrated = storm(0.1, 0.3, 0.3);
    assert!((calibrated - storm(0.1, 0.0, 0.0)).abs() < 1e-9);
    assert!(storm(0.1, 0.05, 0.3) < calibrated - 0.5);
}
