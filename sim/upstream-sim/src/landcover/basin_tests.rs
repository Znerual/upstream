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
