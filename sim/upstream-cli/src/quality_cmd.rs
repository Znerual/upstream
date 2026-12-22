//! `quality` subcommand: the complete water-quality chain on a calibrated basin, with
//! validation against observations.
//!
//! `upstream-cli quality <units_dir> <forcing_dir> <discharge.csv> <latitude_deg>
//!  --params FILE --lithology PREFIX --karst-table FILE [--aquifer-table FILE]
//!  [--latitude-raster FILE] --loads DIR --region FILE [--common FILE] --demand-dir DIR
//!  [--water-use FILE --supply-year Y] [--obs DIR] [--reference FILE --catchment NAME]
//!  [--eval Y0-Y1] [--from Y] [--deposition KG_N_HA_YR] [--out DIR]`
//!
//! - The hydrology is the same as in `basin` (same positional arguments and the options
//!   `--params`, `--lithology`, `--karst-table`, `--aquifer-table`, `--latitude-raster`).
//! - `--loads DIR`: output of the pipeline step `loads`: `landuse-units.csv`, `plants.csv`,
//!   `roads-units.csv`, `surplus.csv` (see `pipeline/loads_*.py`).
//! - `--region FILE` (and `--common`, default `regions/common/quality.toml`): coefficients with
//!   their status and sources.
//! - `--demand-dir DIR`: folder with `demand-<year>.csv` from `upstream-cli demand`; the
//!   population of every unit is interpolated between the years present.
//! - `--water-use FILE` and `--supply-year Y`: also run the water system of that demand year
//!   and the drinking-water chain with season reports per node.
//! - `--obs DIR`: output of `pipeline/quality_obs_ehyd_wt.py` (river temperature series).
//! - `--reference FILE`: published reference values (`regions/<country>/quality_reference.toml`).
//! - `--eval Y0-Y1`: years that are scored (default 2000-2023); the run starts three years
//!   earlier (`--from`) so that soil, aquifer, vadose zone and karst are spun up.
//!
//! Method: pass one runs the hydrology over the whole period to get the mean flow of every
//! reach (channel depth, Leopold and Maddock 1953), the mean recharge and groundwater volumes
//! (vadose travel time, steady-state nitrate). Pass two runs the hydrology again with the
//! quality layer: per day the sources of every unit (`quality::sources`) enter the reaches,
//! lakes are coupled where the quality layer has them, nitrate of the aquifer cells and karst
//! stores drains into the reaches. Loads use the runoff of the previous day (the runoff of a
//! day is only known after the step).
//!
//! Output (`--out`, default `<units_dir>`): `quality-daily.csv` (outlet), `quality-wt.csv`
//! (monthly temperature, simulated and observed), `quality-loads.csv` (annual budget),
//! `quality-supply.csv` (season reports per node) and a printed summary.

use std::collections::BTreeMap;
use std::fs;

use toml::Value;
use upstream_sim::lakes::{Bathymetry, Lake, LakeParams as WaterLakeParams, Waterbody};
use upstream_sim::quality::aquifer::{nitrate_n_to_no3, vadose_travel_time_years};
use upstream_sim::quality::coupling::LakeReach;
use upstream_sim::quality::coupling::{GroundwaterParams, GroundwaterQuality, UnitGroundwater};
use upstream_sim::quality::industry;
use upstream_sim::quality::loads::Loads;
use upstream_sim::quality::river::{RiverParams, RiverQuality};
use upstream_sim::quality::sources::{Plant, SourceParams, TreatmentLevel, UnitSources, unit_day};
use upstream_sim::quality::supply::{
    NodePeople, SourceClass, SupplyParams, SupplySystem, stage_by_name,
};
use upstream_sim::quality::treatment::TreatmentTrain;
use upstream_sim::{basin, forcing, groundwater, karst, land};

use crate::{
    AQUIFER_BOUNDS, BasinData, Options, RawGrid, build_basin, field, load_basin, period_of,
    read_csv, read_named_values, water_system_from_demand, year_of,
};

// --- region tables ---------------------------------------------------------------------

/// Merged common and region tables with the `value` / `status` / `source` layout.
struct Table(Value);

fn merge(base: &mut Value, over: Value) {
    match (base, over) {
        (Value::Table(b), Value::Table(o)) => {
            for (k, v) in o {
                match b.get_mut(&k) {
                    Some(existing) => merge(existing, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (b, o) => *b = o,
    }
}

impl Table {
    fn load(common: &str, region: &str) -> Result<Self, String> {
        let read = |p: &str| -> Result<Value, String> {
            toml::from_str(&fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?)
                .map_err(|e| format!("{p}: {e}"))
        };
        let mut base = read(common)?;
        merge(&mut base, read(region)?);
        Ok(Self(base))
    }

    fn node(&self, path: &str) -> Option<&Value> {
        path.split('.').try_fold(&self.0, |v, k| v.get(k))
    }

    fn num(&self, path: &str) -> Option<f64> {
        let v = self.node(path)?;
        let v = v.get("value").unwrap_or(v);
        v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
    }

    fn need(&self, path: &str) -> Result<f64, String> {
        self.num(path)
            .ok_or(format!("region table has no number at {path}"))
    }

    fn text(&self, path: &str) -> Option<String> {
        let v = self.node(path)?;
        v.get("value").unwrap_or(v).as_str().map(str::to_string)
    }

    /// Series of `[[path]]` entries with `year` and `value`, sorted by year.
    fn series(&self, path: &str) -> Vec<(f64, f64)> {
        let mut out: Vec<(f64, f64)> = self
            .node(path)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|e| {
                        Some((
                            e.get("year")?
                                .as_float()
                                .or_else(|| e.get("year")?.as_integer().map(|i| i as f64))?,
                            e.get("value")?.as_float()?,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
}

/// Linear interpolation in a series sorted by x, held constant outside.
fn interp(series: &[(f64, f64)], x: f64) -> f64 {
    match series {
        [] => 0.0,
        [only] => only.1,
        _ => {
            if x <= series[0].0 {
                return series[0].1;
            }
            for w in series.windows(2) {
                if x <= w[1].0 {
                    let t = (x - w[0].0) / (w[1].0 - w[0].0).max(1e-12);
                    return w[0].1 + t * (w[1].1 - w[0].1);
                }
            }
            series[series.len() - 1].1
        }
    }
}

// --- inputs per unit ---------------------------------------------------------------------

struct Landuse {
    crop: f64,
    grass: f64,
    other: f64,
}

fn read_landuse(path: &str, n: usize) -> Result<Vec<Landuse>, String> {
    let mut out: Vec<Landuse> = (0..n)
        .map(|_| Landuse {
            crop: 0.0,
            grass: 0.0,
            other: 0.0,
        })
        .collect();
    for row in read_csv(path)? {
        let u = field(&row, "unit")? as usize;
        if u >= n {
            continue;
        }
        let g = |k: &str| field(&row, k).unwrap_or(0.0);
        out[u] = Landuse {
            crop: g("crop_ha"),
            grass: g("grass_ha"),
            // Built-up land and water carry no agricultural surplus but do receive deposition.
            other: g("tree_ha") + g("shrub_ha") + g("bare_ha") + g("wetland_ha") + g("built_ha"),
        };
    }
    Ok(out)
}

fn read_plants(path: &str, n: usize) -> Result<Vec<Vec<Plant>>, String> {
    let mut out = vec![Vec::new(); n];
    for row in read_csv(path)? {
        let u = field(&row, "unit")? as usize;
        if u >= n {
            continue;
        }
        let level = row
            .get("level")
            .and_then(|l| TreatmentLevel::parse(l))
            .ok_or("plants.csv: unknown treatment level")?;
        out[u].push(Plant {
            people: field(&row, "pop_served")?,
            level,
        });
    }
    Ok(out)
}

fn read_roads(path: &str, n: usize, w: (f64, f64, f64)) -> Result<Vec<f64>, String> {
    let mut out = vec![0.0; n];
    for row in read_csv(path)? {
        let u = field(&row, "unit")? as usize;
        if u < n {
            out[u] = w.0 * field(&row, "major_km")?
                + w.1 * field(&row, "minor_km")?
                + w.2 * field(&row, "local_km")?;
        }
    }
    Ok(out)
}

/// Population and connected population per unit for every `demand-<year>.csv` in `dir`.
type DemandYears = BTreeMap<i32, (Vec<f64>, Vec<f64>)>;

fn read_demand_years(dir: &str, n: usize) -> Result<DemandYears, String> {
    let mut out = BTreeMap::new();
    for e in fs::read_dir(dir)
        .map_err(|e| format!("{dir}: {e}"))?
        .flatten()
    {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(year) = name
            .strip_prefix("demand-")
            .and_then(|s| s.strip_suffix(".csv"))
            .and_then(|s| s.parse::<i32>().ok())
        else {
            continue;
        };
        let (mut pop, mut conn) = (vec![0.0; n], vec![0.0; n]);
        for row in read_csv(&e.path().to_string_lossy())? {
            let u = field(&row, "unit")? as usize;
            if u < n {
                pop[u] = field(&row, "population")?;
                conn[u] = field(&row, "connected_population")?;
            }
        }
        out.insert(year, (pop, conn));
    }
    if out.is_empty() {
        return Err(format!("no demand-<year>.csv in {dir}"));
    }
    Ok(out)
}

fn population_at(years: &DemandYears, year: f64, n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut pop = vec![0.0; n];
    let mut conn = vec![0.0; n];
    for u in 0..n {
        let p: Vec<(f64, f64)> = years.iter().map(|(y, v)| (f64::from(*y), v.0[u])).collect();
        let c: Vec<(f64, f64)> = years.iter().map(|(y, v)| (f64::from(*y), v.1[u])).collect();
        pop[u] = interp(&p, year);
        conn[u] = interp(&c, year);
    }
    (pop, conn)
}

// --- hydrology setup (as in `basin`) --------------------------------------------------------

/// Karst share and aquifer pattern from a lithology raster and class tables, as in `basin`.
fn lithology_inputs(data: &mut BasinData, options: &Options) -> Result<Option<Vec<f64>>, String> {
    let (Some(prefix), Some(table_path)) =
        (options.0.get("lithology"), options.0.get("karst-table"))
    else {
        return Ok(None);
    };
    let raw = RawGrid::read(prefix)?;
    if raw.bytes.len() != data.labels.len() {
        return Err("lithology raster does not match the unit label grid".into());
    }
    let classes = raw.header["classes"]
        .as_object()
        .ok_or("lithology header has no classes")?
        .clone();
    let table =
        karst::KarstShareTable::parse(&fs::read_to_string(table_path).map_err(|e| e.to_string())?)?;
    let mut value = vec![0.0; 255];
    for (k, name) in &classes {
        let i: usize = k.parse().map_err(|_| "bad class index")?;
        value[i] = table.share(name.as_str().unwrap_or(""));
    }
    let share = forcing::unit_class_mean(&data.labels, &raw.bytes, &value, data.reaches.len());
    if let Some(path) = options.0.get("aquifer-table") {
        let table = groundwater::AquiferClassTable::parse(
            &fs::read_to_string(path).map_err(|e| e.to_string())?,
        )?;
        let default = table
            .get("default")
            .ok_or("aquifer table needs a default row")?;
        let (mut log_k, mut sy) = (vec![default.0; 255], vec![default.1; 255]);
        for (k, name) in &classes {
            let i: usize = k.parse().map_err(|_| "bad class index")?;
            let (lk, y) = table.get(name.as_str().unwrap_or("")).unwrap_or(default);
            log_k[i] = lk;
            sy[i] = y;
        }
        let n = data.reaches.len();
        let ranges = crate::class_specific_yield_ranges(&table, &classes)?
            .map(|r| crate::unit_specific_yield_ranges(&data.labels, &raw.bytes, &r, n));
        data.aquifer_pattern = Some(basin::AquiferPattern {
            log10_conductivity_ms: forcing::unit_class_mean(&data.labels, &raw.bytes, &log_k, n),
            porosity: forcing::unit_class_mean(&data.labels, &raw.bytes, &sy, n),
            specific_yield_range: ranges,
        });
    }
    Ok(Some(share))
}

fn parameter_vector(options: &Options, karst: bool) -> Result<Vec<f64>, String> {
    let given = match options.0.get("params") {
        Some(p) => read_named_values(p)?,
        None => BTreeMap::new(),
    };
    let mut names: Vec<&str> = land::PARAM_BOUNDS.iter().map(|b| b.0).collect();
    let mut defaults = land::Params::default().to_vec();
    names.push("velocity_ms");
    defaults.push(1.0);
    names.extend(AQUIFER_BOUNDS.iter().map(|b| b.0));
    defaults.extend([-5.0, 0.05, 30.0, 60.0]);
    if karst {
        names.extend(karst::KARST_BOUNDS.iter().map(|b| b.0));
        defaults.extend(karst::KarstParams::default().to_vec());
    }
    Ok(names
        .iter()
        .zip(&defaults)
        .map(|(n, d)| given.get(*n).copied().unwrap_or(*d))
        .collect())
}

// --- main ---------------------------------------------------------------------------------

/// Calendar month (1..12) and year of an ISO date.
fn ym(date: &str) -> (i32, u32) {
    (year_of(date), date[5..7].parse().unwrap_or(1))
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let (ma, mb) = (mean(a), mean(b));
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma).powi(2);
        sbb += (y - mb).powi(2);
    }
    sab / (saa * sbb).sqrt().max(1e-12)
}

fn train_from(table: &Table, key: &str, default: &TreatmentTrain) -> TreatmentTrain {
    match table.text(key) {
        Some(s) => TreatmentTrain::new(
            s.split(',')
                .filter(|n| !n.trim().is_empty())
                .filter_map(stage_by_name)
                .collect(),
        ),
        None => default.clone(),
    }
}

pub fn run(units_dir: &str, rest: &[String]) -> Result<(), String> {
    let [spartacus, discharge, lat, options @ ..] = rest else {
        return Err("quality needs <forcing_dir> <discharge.csv> <latitude_deg>".into());
    };
    let latitude: f64 = lat.parse().map_err(|_| format!("bad latitude {lat:?}"))?;
    let options = Options::parse(options)?;
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("quality needs --{k}"))
    };
    let loads_dir = need("loads")?;
    let table = Table::load(
        options
            .0
            .get("common")
            .map_or("regions/common/quality.toml", String::as_str),
        &need("region")?,
    )?;
    let out_dir = options
        .0
        .get("out")
        .cloned()
        .unwrap_or(units_dir.to_string());
    let (eval0, eval1) = options.years("eval", (2000, 2023))?;
    let from: i32 = options.get("from", eval0 - 3)?;

    // Optional lake demo: --lake UNIT,AREA_KM2,VOLUME_M3 puts a natural lake at the outlet of a
    // unit and gives it a quality box (a stand-in until a water-body table is available).
    let lake_spec: Option<(usize, f64, f64)> = match options.0.get("lake") {
        None => None,
        Some(v) => {
            let p: Vec<&str> = v.split(',').collect();
            if p.len() != 3 {
                return Err("--lake expects UNIT,AREA_KM2,VOLUME_M3".into());
            }
            let num = |x: &str| {
                x.trim()
                    .parse::<f64>()
                    .map_err(|_| format!("bad --lake {v:?}"))
            };
            Some((num(p[0])? as usize, num(p[1])? * 1e6, num(p[2])?))
        }
    };
    let attach_lake = |model: &mut basin::Basin| {
        if let Some((unit, area, volume)) = lake_spec {
            let b = Bathymetry::from_volume_area(volume, area, 1.3);
            let depth = match &b {
                Bathymetry::PowerLaw { max_depth_m, .. } => *max_depth_m,
                Bathymetry::Table { levels_m, .. } => levels_m[levels_m.len() - 1],
            };
            model.set_waterbody(
                unit,
                Waterbody::Lake(Lake::new(WaterLakeParams {
                    bathymetry: b,
                    sill_level_m: depth,
                    weir_width_m: 8.0,
                    weir_coefficient: 1.7,
                })),
            );
        }
    };
    let mut data = load_basin(
        units_dir,
        spartacus,
        discharge,
        latitude,
        options.0.get("latitude-raster").map(String::as_str),
        false,
    )?;
    let karst_share = lithology_inputs(&mut data, &options)?;
    let mut x = parameter_vector(&options, karst_share.is_some())?;
    if let Some(path) = options.0.get("params") {
        crate::attach_soil_layers(&mut data, &mut x, path)?;
    }
    let n = data.reaches.len();
    let run_days = period_of(&data.dates, from, eval1);
    let eval_days = period_of(&data.dates, eval0, eval1);
    if run_days.is_empty() || eval_days.is_empty() {
        return Err("the forcing does not cover the requested years".into());
    }

    // Inputs per unit.
    let landuse = read_landuse(&format!("{loads_dir}/landuse-units.csv"), n)?;
    let plants = read_plants(&format!("{loads_dir}/plants.csv"), n)?;
    // Industrial point sources (pipeline step `loads`, optional): direct releases to water.
    let releases = match fs::read_to_string(format!("{loads_dir}/industry.csv")) {
        Ok(text) => industry::parse_csv(&text)?,
        Err(_) => Vec::new(),
    };
    if !releases.is_empty() {
        println!(
            "industry: {} release rows of {} facilities",
            releases.len(),
            releases
                .iter()
                .map(|r| r.facility.as_str())
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        );
    }
    let road_weights = (
        table.need("roads.weight_major")?,
        table.need("roads.weight_minor")?,
        table.need("roads.weight_local")?,
    );
    // Salted road length: from the OSM road table when the pipeline made one, otherwise a
    // proxy from the built-up area (street length per hectare of built-up land).
    let roads = match read_roads(&format!("{loads_dir}/roads-units.csv"), n, road_weights) {
        Ok(r) => r,
        Err(_) => {
            let per_ha = table.need("roads.km_per_built_ha")?;
            println!("road salt: no road table, using {per_ha} km of salted road per ha built-up");
            read_csv(&format!("{loads_dir}/landuse-units.csv"))?
                .iter()
                .map(|r| per_ha * field(r, "built_ha").unwrap_or(0.0))
                .collect()
        }
    };
    let demand_years = read_demand_years(&need("demand-dir")?, n)?;
    let surplus: Vec<(f64, f64, f64)> = read_csv(&format!("{loads_dir}/surplus.csv"))?
        .iter()
        .map(|r| {
            Ok((
                field(r, "year")?,
                field(r, "n_kg_ha")?,
                field(r, "p_kg_ha")?,
            ))
        })
        .collect::<Result<_, String>>()?;
    let reference_year = table.need("nutrients.reference_period")?;
    let ref_mean = |pick: fn(&(f64, f64, f64)) -> f64| {
        let v: Vec<f64> = surplus
            .iter()
            .filter(|s| (2015.0..=2019.0).contains(&s.0))
            .map(pick)
            .collect();
        mean(&v)
    };
    let (n_ref, p_ref) = (ref_mean(|s| s.1), ref_mean(|s| s.2));
    let scale_at = |year: f64, pick: fn(&(f64, f64, f64)) -> f64, reference: f64| {
        let s: Vec<(f64, f64)> = surplus.iter().map(|r| (r.0, pick(r))).collect();
        if reference.abs() < 1e-9 || s.is_empty() {
            1.0
        } else {
            (interp(&s, year) / reference).max(0.0)
        }
    };
    let _ = reference_year;
    let sewer = table.series("sewer.connection_rate");
    let plant_ref_year = table.need("plants.reference_year")?;
    let mut params = SourceParams {
        crop_n_surplus: table.need("nutrients.crop_n_surplus")?,
        grass_n_surplus: table.need("nutrients.grass_n_surplus")?,
        crop_p_surplus: table.need("nutrients.crop_p_surplus")?,
        grass_p_surplus: table.need("nutrients.grass_p_surplus")?,
        n_leaching: table.need("nutrients.n_leaching")?,
        n_surface_delivery: table.need("nutrients.n_surface_delivery")?,
        p_delivery: table.need("nutrients.p_delivery")?,
        p_background: table.need("nutrients.p_background")?,
        deposition_n: table.num("nutrients.deposition_n").unwrap_or(0.0),
        deposition_leaching: table.need("nutrients.deposition_leaching")?,
        salt_dose_g_m2: table.need("roads.salt_dose_g_m2")?,
        road_width_m: table.need("roads.width_m")?,
        salt_below_c: table.need("roads.salt_below_c")?,
        bypass_share: table.need("sewer_overflow.bypass_share")?,
        bypass_runoff_ratio: table.need("sewer_overflow.runoff_ratio")?,
        ..SourceParams::default()
    };
    if let Some(v) = options.0.get("deposition") {
        params.deposition_n = v.parse().map_err(|_| "bad --deposition")?;
    }
    let base = params.clone();
    let (pop_ref, _) = population_at(&demand_years, plant_ref_year, n);

    // Pass one: hydrology with a groundwater layer without loads, for mean flows.
    let started = std::time::Instant::now();
    let dummy_loads = vec![Loads::default(); n];
    let downstream: Vec<Option<usize>> = data.reaches.iter().map(|r| r.downstream).collect();
    let river_params = {
        let d = RiverParams::default();
        RiverParams {
            equilibrium_offset: match options.0.get("eq-offset") {
                Some(v) => v.parse::<f64>().map_err(|_| "bad --eq-offset")?,
                None => table
                    .num("river.equilibrium_offset_c")
                    .unwrap_or(d.equilibrium_offset),
            },
            heat_exchange: table
                .num("river.heat_exchange_w_m2_k")
                .unwrap_or(d.heat_exchange),
            ..d
        }
    };
    let make_layer =
        |depth: Vec<f64>, leaching: Vec<f64>, tau: Vec<f64>, tds: f64, local_t: Vec<f64>| {
            let mut layer = basin::QualityLayer::new(
                RiverQuality::new(downstream.clone(), depth, river_params),
                dummy_loads.clone(),
                local_t,
            );
            layer.groundwater = Some(GroundwaterQuality::new(
                GroundwaterParams {
                    k_denit_per_day: table
                        .num("groundwater.denitrification_per_day")
                        .unwrap_or(0.0),
                    vadose_tanks: table.num("groundwater.vadose_tanks").unwrap_or(3.0) as usize,
                },
                leaching,
                &tau,
                vec![tds; n],
            ));
            layer
        };
    let tds_recharge = table.num("groundwater.recharge_tds_mg_l").unwrap_or(0.0);
    let mut hydro = build_basin(&data, &x, true, karst_share.as_deref(), None);
    attach_lake(&mut hydro);
    hydro = hydro.with_quality(make_layer(
        vec![0.5; n],
        vec![0.0; n],
        vec![5.0; n],
        tds_recharge,
        vec![8.0; n],
    ));
    let mut mean_q = vec![0.0; n];
    let mut mean_gw = vec![UnitGroundwater::default(); n];
    let mut mean_runoff = 0.0;
    let mut mean_temp = vec![0.0; n];
    let mut count = 0.0;
    for d in run_days.clone() {
        crate::glacier_cmd::set_date(&mut hydro, &data.dates[d]);
        let day = hydro.step(&data.forcing[d]);
        if d >= eval_days.start {
            count += 1.0;
            for u in 0..n {
                mean_q[u] += day.outflow[u];
                mean_temp[u] += data.forcing[d][u].temperature;
                let (m, w) = (&mut mean_gw[u], &day.gw_water[u]);
                m.karst_share = w.karst_share;
                m.cell_volume += w.cell_volume;
                m.cell_drain += w.cell_drain;
                m.cell_pumping += w.cell_pumping;
                m.cell_recharge += w.cell_recharge;
                m.karst_volume += w.karst_volume;
                m.karst_spring += w.karst_spring;
                m.karst_input += w.karst_input;
            }
            mean_runoff += day.runoff;
        }
    }
    for u in 0..n {
        mean_q[u] /= count;
        mean_temp[u] /= count;
        let m = &mut mean_gw[u];
        for v in [
            &mut m.cell_volume,
            &mut m.cell_drain,
            &mut m.cell_pumping,
            &mut m.cell_recharge,
            &mut m.karst_volume,
            &mut m.karst_spring,
            &mut m.karst_input,
        ] {
            *v /= count;
        }
    }
    mean_runoff /= count;
    let local_offset = table.need("local_water.offset_c")?;
    let local_t: Vec<f64> = mean_temp.iter().map(|t| t + local_offset).collect();
    let (dc, df, dmin) = (
        table.need("channel.depth_coefficient")?,
        table.need("channel.depth_exponent")?,
        table.need("channel.min_depth_m")?,
    );
    let depth: Vec<f64> = mean_q
        .iter()
        .map(|q| (dc * q.max(1e-3).powf(df)).max(dmin))
        .collect();
    // Vadose travel time from the mean recharge of every unit.
    let (vdepth, vtheta) = (
        table.need("groundwater.vadose_depth_m")?,
        table.need("groundwater.vadose_water_content")?,
    );
    let tau: Vec<f64> = (0..n)
        .map(|u| {
            let area_m2 = data.reaches[u].area_km2 * 1e6;
            let recharge_m3 = mean_gw[u].cell_recharge + mean_gw[u].karst_input;
            vadose_travel_time_years(vdepth, vtheta, recharge_m3 * 365.0 / area_m2 * 1000.0)
        })
        .collect();
    println!(
        "pass 1 (mean flows) in {:.1} s: outlet mean flow {:.2} m3/s, mean runoff {:.2} mm/day, vadose travel time {:.1} to {:.1} years",
        started.elapsed().as_secs_f64(),
        mean_q[data.outlet],
        mean_runoff,
        tau.iter().cloned().fold(f64::MAX, f64::min),
        tau.iter().cloned().fold(0.0, f64::max)
    );

    // Pass two: the real quality layer.
    let mut model = build_basin(&data, &x, true, karst_share.as_deref(), None);
    attach_lake(&mut model);
    let leaching0 = vec![0.0; n];
    let mut layer = make_layer(
        depth.clone(),
        leaching0,
        tau.clone(),
        tds_recharge,
        local_t.clone(),
    );
    if let Some((unit, area, volume)) = lake_spec {
        layer.lakes[unit] = Some(LakeReach::from_geometry(
            area,
            volume,
            mean_q[unit] * 86_400.0,
            5.0,
            mean_temp[unit],
        ));
    }
    let mut supply_nodes = 0;
    let mut node_units: Vec<usize> = Vec::new();
    if let Some(wu) = options.0.get("water-use") {
        let year: i32 = options.get("supply-year", eval1)?;
        let (path, _) = {
            let best = demand_years
                .keys()
                .min_by_key(|y| (**y - year).abs())
                .copied()
                .ok_or("no demand years")?;
            (format!("{}/demand-{best}.csv", need("demand-dir")?), best)
        };
        let ws = water_system_from_demand(&path, wu, n, karst_share.as_deref())?;
        node_units = read_csv(&path)?
            .iter()
            .map(|r| field(r, "unit").map(|u| u as usize))
            .collect::<Result<_, _>>()?;
        model = model.with_water(ws);
        let mut sp = SupplyParams::default();
        let def = sp.trains.clone();
        sp.trains[SourceClass::Spring.index()] = train_from(&table, "supply.spring_train", &def[0]);
        sp.trains[SourceClass::Aquifer.index()] =
            train_from(&table, "supply.aquifer_train", &def[1]);
        sp.trains[SourceClass::River.index()] = train_from(&table, "supply.river_train", &def[2]);
        sp.trains[SourceClass::Reservoir.index()] =
            train_from(&table, "supply.reservoir_train", &def[3]);
        let set = |name: &str, target: &mut f64| {
            if let Some(v) = table.num(name) {
                *target = v;
            }
        };
        set("supply.virus_per_fc", &mut sp.virus_per_fc);
        set("supply.protozoa_per_fc", &mut sp.protozoa_per_fc);
        set("supply.spring_fc_base", &mut sp.spring_fc_base);
        set("supply.aquifer_fc_base", &mut sp.aquifer_fc_base);
        set(
            "supply.groundwater_rain_multiplier",
            &mut sp.groundwater_rain_multiplier,
        );
        set("supply.heavy_rain_runoff_mm", &mut sp.heavy_rain_runoff_mm);
        set("supply.handwashing", &mut sp.handwashing);
        set(
            "supply.baseline_incidence",
            &mut sp.health.baseline_incidence,
        );
        set("supply.case_fatality", &mut sp.health.case_fatality);
        let sewer_now = interp(&sewer, f64::from(year));
        let people: Vec<NodePeople> = read_csv(&path)?
            .iter()
            .map(|r| {
                let pop = field(r, "population").unwrap_or(0.0);
                let conn = field(r, "connected_population").unwrap_or(0.0).min(pop);
                NodePeople {
                    public: conn,
                    private: pop - conn,
                    sewer_share: sewer_now,
                }
            })
            .collect();
        supply_nodes = people.len();
        layer.supply = Some(SupplySystem::new(sp, people));
    }
    model = model.with_quality(layer);

    let mut annual: BTreeMap<i32, [f64; 15]> = BTreeMap::new();
    let mut daily =
        String::from("date,q_m3s,temp_c,bod_mg_l,fc_per_100ml,tds_mg_l,n_mg_l,no3_mg_l,p_ug_l\n");
    let mut month_temp: Vec<BTreeMap<(i32, u32), (f64, u32)>> = vec![BTreeMap::new(); n];
    let mut sums = [0.0f64; 8]; // eval-period means at the outlet
    let mut sum_no3_period: BTreeMap<i32, (f64, u32)> = BTreeMap::new();
    let (mut gw_cell_no3, mut gw_karst_no3, mut gw_n): (f64, f64, f64) = (0.0, 0.0, 0.0);
    let mut eval_count: f64 = 0.0;
    let mut season_rows = String::from(
        "year,season,node,unit,cases,deaths,cost_usd,nitrate_mean_mg_l,nitrate_max_mg_l,raw_nitrate_mean_mg_l,bacteria_mean_per_100ml,days_compliant,days_microbial_fail,days_nitrate_fail,days\n",
    );
    let mut last_season_print: Vec<String> = Vec::new();
    // Local inflow temperature: annual mean air temperature plus the offset, with a share
    // `damping` of the departure of the 30-day mean air temperature from it (quick flow follows
    // the weather, groundwater and springs are constant).
    let damping = match options.0.get("local-damping") {
        Some(v) => v.parse::<f64>().map_err(|_| "bad --local-damping")?,
        None => table.num("local_water.seasonal_damping").unwrap_or(0.0),
    };
    let mut air_ema = mean_temp.clone();
    let mut prev_unit_runoff: Vec<f64> = vec![mean_runoff; n];
    let mut current_year = i32::MIN;
    let mut unit_sources: Vec<UnitSources> = vec![UnitSources::default(); n];
    let mut spun = false;
    let spin_day = eval_days
        .start
        .saturating_sub(365)
        .max(run_days.start + 365);
    for d in run_days.clone() {
        let date = &data.dates[d];
        let (year, month) = ym(date);
        if year != current_year {
            current_year = year;
            let t = f64::from(year) + 0.5;
            let (pop, _) = population_at(&demand_years, t, n);
            let rate = interp(&sewer, t).clamp(0.0, 1.0);
            let n_scale = scale_at(t, |s| s.1, n_ref);
            let p_scale = scale_at(t, |s| s.2, p_ref);
            params.crop_n_surplus = base.crop_n_surplus * n_scale;
            params.grass_n_surplus = base.grass_n_surplus * n_scale;
            params.crop_p_surplus = base.crop_p_surplus * p_scale;
            params.grass_p_surplus = base.grass_p_surplus * p_scale;
            let industrial = industry::unit_loads(&releases, year, n);
            for u in 0..n {
                unit_sources[u] = UnitSources {
                    people: pop[u],
                    sewer_connection: rate,
                    plants: plants[u].clone(),
                    industry: industrial[u],
                    plant_scale: if pop_ref[u] > 0.0 {
                        pop[u] / pop_ref[u]
                    } else {
                        1.0
                    },
                    cropland_ha: landuse[u].crop,
                    grassland_ha: landuse[u].grass,
                    other_land_ha: landuse[u].other,
                    salted_road_km: roads[u],
                    overflow_factor: 1.0,
                    n_surplus_multiplier: 1.0,
                    regional_n_surplus: [1.0; 2],
                    interflow_leaching_share: 0.0,
                    ..UnitSources::default()
                };
            }
        }
        let q = model.quality.as_mut().ok_or("quality layer missing")?;
        for u in 0..n {
            air_ema[u] += (data.forcing[d][u].temperature - air_ema[u]) / 30.0;
            q.local_water_temp_c[u] =
                (mean_temp[u] + local_offset + damping * (air_ema[u] - mean_temp[u])).max(0.1);
        }
        let mut domestic_day = Loads::default();
        let mut diffuse_day = Loads::default();
        let mut industry_day = Loads::default();
        for u in 0..n {
            let day = unit_day(
                &unit_sources[u],
                &params,
                prev_unit_runoff[u],
                mean_runoff,
                data.forcing[d][u].temperature,
            );
            q.loads[u] = day.to_river;
            domestic_day += day.domestic;
            diffuse_day += day.to_river + day.domestic * -1.0 + day.industry * -1.0;
            industry_day += day.industry;
            if let Some(g) = q.groundwater.as_mut() {
                g.leaching_n_g_day[u] = day.leaching_n_g;
            }
        }
        if !spun && d >= spin_day {
            // Steady state of the vadose zone, aquifers and karst for this year's leaching.
            model.spin_up_groundwater_quality(&mean_gw);
            spun = true;
        }
        crate::glacier_cmd::set_date(&mut model, date);
        let out = model.step(&data.forcing[d]);
        prev_unit_runoff = out.unit_runoff_mm.clone();
        for (u, m) in month_temp.iter_mut().enumerate() {
            let e = m.entry((year, month)).or_insert((0.0, 0));
            e.0 += out.quality[u].temp_c;
            e.1 += 1;
        }
        if supply_nodes > 0 && !out.supply.is_empty() {
            let season_end = matches!((month, next_month(&data.dates, d)), (m, Some(nm)) if ((m + 1) % 3 == 0) && nm != m);
            if season_end {
                let reports = model.season_report();
                let season = ["DJF", "MAM", "JJA", "SON"][(month as usize / 3) % 4];
                for (k, r) in reports.iter().enumerate() {
                    if d >= eval_days.start {
                        season_rows.push_str(&format!(
                            "{year},{season},{k},{},{:.3},{:.5},{:.1},{:.2},{:.2},{:.2},{:.3},{},{},{},{}\n",
                            node_units.get(k).copied().unwrap_or(k),
                            r.cases, r.deaths, r.cost_usd, r.nitrate_mean, r.nitrate_max,
                            r.raw_nitrate_mean, r.bacteria_mean, r.days_compliant,
                            r.days_microbial_fail, r.days_nitrate_fail, r.days
                        ));
                    }
                }
                if d + 1 >= eval_days.end.saturating_sub(100) {
                    let cases: f64 = reports.iter().map(|r| r.cases).sum();
                    let cost: f64 = reports.iter().map(|r| r.cost_usd).sum();
                    let worst = reports.iter().map(|r| r.nitrate_max).fold(0.0, f64::max);
                    let fail: u32 = reports
                        .iter()
                        .map(|r| r.days_microbial_fail)
                        .max()
                        .unwrap_or(0);
                    last_season_print.push(format!(
                        "  {year} {season}: {cases:.0} cases, treatment cost {cost:.0} USD, worst tap nitrate {worst:.1} mg NO3/L, max microbial-fail days {fail}"
                    ));
                }
            }
        }
        if d >= eval_days.start && d < eval_days.end {
            let conc = model.concentrations();
            let c = conc[data.outlet];
            let no3 = nitrate_n_to_no3(c.n);
            let q_out = out.outflow[data.outlet];
            daily.push_str(&format!(
                "{date},{q_out:.3},{:.2},{:.3},{:.1},{:.1},{:.3},{no3:.3},{:.1}\n",
                c.temp_c,
                c.bod,
                c.fc_per_100ml,
                c.tds,
                c.n,
                c.p * 1000.0
            ));
            for (s, v) in sums.iter_mut().zip([
                q_out,
                c.temp_c,
                c.bod,
                c.fc_per_100ml,
                c.tds,
                c.n,
                no3,
                c.p * 1000.0,
            ]) {
                *s += v;
            }
            eval_count += 1.0;
            let e = sum_no3_period.entry(year).or_insert((0.0, 0));
            e.0 += no3;
            e.1 += 1;
            let a = annual.entry(year).or_insert([0.0; 15]);
            let o = &out.quality[data.outlet];
            let kg = 1e-3;
            a[0] += domestic_day.bod_g * kg;
            a[1] += domestic_day.n_g * kg;
            a[2] += domestic_day.p_g * kg;
            a[3] += diffuse_day.n_g * kg;
            a[4] += diffuse_day.p_g * kg;
            a[5] += diffuse_day.tds_g * kg;
            a[12] += industry_day.bod_g * kg;
            a[13] += industry_day.n_g * kg;
            a[14] += industry_day.p_g * kg;
            a[6] += out.groundwater.iter().map(|g| g.to_river.n_g).sum::<f64>() * kg;
            a[7] += (o.n.outflow + o.n.abstracted) * kg;
            a[8] += (o.p.outflow + o.p.abstracted) * kg;
            a[9] += (o.tds.outflow + o.tds.abstracted) * kg;
            a[10] += out
                .groundwater
                .iter()
                .map(|g| g.cell.nitrate_denitrified + g.karst.nitrate_denitrified)
                .sum::<f64>()
                * kg;
            a[11] += 1.0;
            // Groundwater nitrate, area weighted.
            if let Some(g) = model.quality.as_ref().and_then(|q| q.groundwater.as_ref()) {
                let tot: f64 = data.reaches.iter().map(|r| r.area_km2).sum();
                for (u, mg) in mean_gw.iter().enumerate() {
                    let w = data.reaches[u].area_km2 / tot;
                    let share = mg.karst_share;
                    let (c_cell, _) =
                        g.cell_concentration(u, out.gw_water[u].cell_volume.max(mg.cell_volume));
                    let (c_karst, _) =
                        g.karst_concentration(u, out.gw_water[u].karst_volume.max(1.0));
                    gw_cell_no3 += w * (1.0 - share) * nitrate_n_to_no3(c_cell);
                    gw_karst_no3 += w * share * nitrate_n_to_no3(c_karst);
                    gw_n += w;
                }
            }
        }
    }
    println!(
        "pass 2 done in {:.1} s ({} days, evaluation {} days)",
        started.elapsed().as_secs_f64(),
        run_days.len(),
        eval_days.len()
    );
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    fs::write(format!("{out_dir}/quality-daily.csv"), daily).map_err(|e| e.to_string())?;

    if let (true, Some(g)) = (
        options.0.contains_key("debug-units"),
        model.quality.as_ref().and_then(|q| q.groundwater.as_ref()),
    ) {
        {
            for (u, m) in mean_gw.iter().enumerate() {
                println!(
                    "unit {u}: karst {:.2} cell V {:.3e} drain {:.1} pump {:.1} recharge {:.1} | karst V {:.3e} spring {:.1} | N cell {:.3e} g karst {:.3e} g",
                    m.karst_share,
                    m.cell_volume,
                    m.cell_drain,
                    m.cell_pumping,
                    m.cell_recharge,
                    m.karst_volume,
                    m.karst_spring,
                    g.cell[u].nitrate_n_g,
                    g.karst[u].nitrate_n_g
                );
            }
        }
    }
    // Outlet summary.
    let m = |i: usize| sums[i] / eval_count.max(1.0);
    println!(
        "outlet, mean {eval0}-{eval1}: Q {:.2} m3/s, T {:.2} C, BOD {:.2} mg/L, FC {:.0} per 100 mL, TDS {:.0} mg/L, total N {:.2} mg N/L (= {:.1} mg NO3/L), TP {:.1} ug/L",
        m(0),
        m(1),
        m(2),
        m(3),
        m(4),
        m(5),
        m(6),
        m(7)
    );

    // Annual budget.
    let mut csv = String::from(
        "year,domestic_bod_kg,domestic_n_kg,domestic_p_kg,diffuse_n_surface_kg,diffuse_p_kg,road_salt_tds_kg,groundwater_n_to_river_kg,outlet_n_kg,outlet_p_kg,outlet_tds_kg,denitrified_kg,industrial_bod_kg,industrial_n_kg,industrial_p_kg\n",
    );
    println!("annual budget over the network (kg per year):");
    println!(
        "  year  domestic N  domestic P  surface N  groundwater N  outlet N  outlet P  salt  industry N"
    );
    for (y, a) in &annual {
        if a[11] < 300.0 {
            continue;
        }
        let f = 365.0 / a[11];
        csv.push_str(&format!(
            "{y},{}\n",
            a[..11]
                .iter()
                .chain(&a[12..15])
                .map(|v| format!("{:.0}", v * f))
                .collect::<Vec<_>>()
                .join(",")
        ));
        if (*y - eval0) % 5 == 0 || *y == eval1 {
            println!(
                "  {y}  {:>10.0}  {:>10.0}  {:>9.0}  {:>13.0}  {:>8.0}  {:>8.0}  {:>8.0}  {:>11.0}",
                a[1] * f,
                a[2] * f,
                a[3] * f,
                a[6] * f,
                a[7] * f,
                a[8] * f,
                a[5] * f,
                a[13] * f
            );
        }
    }
    fs::write(format!("{out_dir}/quality-loads.csv"), csv).map_err(|e| e.to_string())?;
    if gw_n > 0.0 {
        println!(
            "groundwater nitrate (area weighted, evaluation mean): aquifer cells {:.1} mg NO3/L, karst stores {:.1} mg NO3/L",
            gw_cell_no3 / eval_count.max(1.0),
            gw_karst_no3 / eval_count.max(1.0)
        );
    }

    // River temperature against eHYD monthly means.
    if let Some(obs_dir) = options.0.get("obs") {
        let mut rows = String::from("hzb,name,unit,month,obs_c,sim_c\n");
        println!(
            "river water temperature, monthly means {eval0}-{eval1} (simulated reach of the gauge's unit):"
        );
        println!("  gauge                         months  obs mean  sim mean  bias   RMSE   r");
        for st in read_csv(&format!("{obs_dir}/stations.csv"))? {
            let unit = field(&st, "unit")? as usize;
            let series = read_csv(&format!("{obs_dir}/{}", st["csv"]))?;
            let (mut o, mut s) = (Vec::new(), Vec::new());
            for r in series {
                let date = &r["date"];
                let (y, mo) = ym(date);
                if y < eval0 || y > eval1 {
                    continue;
                }
                if let Some((sum, cnt)) = month_temp.get(unit).and_then(|m| m.get(&(y, mo)))
                    && *cnt >= 25
                {
                    let (ov, sv) = (field(&r, "value_c")?, sum / f64::from(*cnt));
                    rows.push_str(&format!(
                        "{},{},{unit},{date},{ov:.2},{sv:.2}\n",
                        st["hzb"],
                        st["name"].replace(',', ";")
                    ));
                    o.push(ov);
                    s.push(sv);
                }
            }
            if o.is_empty() {
                continue;
            }
            let bias = mean(&s) - mean(&o);
            let rmse = (o.iter().zip(&s).map(|(a, b)| (b - a).powi(2)).sum::<f64>()
                / o.len() as f64)
                .sqrt();
            println!(
                "  {:<28} {:>6}  {:>8.2}  {:>8.2}  {:>5.2}  {:>5.2}  {:.3}",
                format!("{} ({})", st["name"], st["river"]),
                o.len(),
                mean(&o),
                mean(&s),
                bias,
                rmse,
                pearson(&o, &s)
            );
        }
        fs::write(format!("{out_dir}/quality-wt.csv"), rows).map_err(|e| e.to_string())?;
    }

    if let Some((unit, _, volume)) = lake_spec
        && let Some(l) = model.quality.as_ref().and_then(|q| q.lakes[unit].as_ref())
    {
        let c = l.concentration(volume);
        println!(
            "lake at unit {unit} at the end: TP {:.1} ug/L, chlorophyll {:.1} ug/L, bloom risk {:.2}, surface {:.1} C, nitrogen {:.2} mg N/L",
            l.state.tp_ug_l(volume),
            l.state.chl,
            l.state.bloom_risk,
            c.temp_c,
            c.n
        );
    }

    // Published reference values.
    if let (Some(path), Some(name)) = (options.0.get("reference"), options.0.get("catchment")) {
        let refs: Value = toml::from_str(&fs::read_to_string(path).map_err(|e| e.to_string())?)
            .map_err(|e| format!("{path}: {e}"))?;
        println!("published reference values:");
        for r in refs
            .get("reference")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if r.get("catchment").and_then(Value::as_str) != Some(name.as_str()) {
                continue;
            }
            let var = r.get("variable").and_then(Value::as_str).unwrap_or("");
            let value = r.get("value").and_then(Value::as_float).unwrap_or(f64::NAN);
            let (y0, y1) = r
                .get("period")
                .and_then(Value::as_array)
                .map_or((eval0, eval1), |p| {
                    (
                        p[0].as_integer().unwrap_or(0) as i32,
                        p[1].as_integer().unwrap_or(0) as i32,
                    )
                });
            let sim = match var {
                "outlet_nitrate_no3_mg_l" => {
                    let v: Vec<f64> = sum_no3_period
                        .iter()
                        .filter(|(y, _)| **y >= y0 && **y <= y1)
                        .map(|(_, (s, c))| s / f64::from(*c))
                        .collect();
                    mean(&v)
                }
                "aquifer_nitrate_no3_mg_l" => gw_cell_no3 / eval_count.max(1.0),
                "karst_nitrate_no3_mg_l" => gw_karst_no3 / eval_count.max(1.0),
                // Annual mean temperature of the local inflow (springs and groundwater) of the
                // unit that holds the grid cell (`row`, `col`).
                "spring_temp_c" => {
                    let cell = |k: &str| r.get(k).and_then(Value::as_integer).map(|v| v as usize);
                    match (cell("row"), cell("col")) {
                        (Some(row), Some(col)) => data
                            .labels
                            .get(row * data.grid_cols + col)
                            .filter(|u| **u < n)
                            .map_or(f64::NAN, |u| local_t[*u]),
                        _ => f64::NAN,
                    }
                }
                _ => f64::NAN,
            };
            println!(
                "  {var} {y0}-{y1}: simulated {sim:.2}, published {value:.2} ({}; {})",
                r.get("location").and_then(Value::as_str).unwrap_or("-"),
                r.get("source").and_then(Value::as_str).unwrap_or("-")
            );
        }
    }

    if supply_nodes > 0 {
        fs::write(format!("{out_dir}/quality-supply.csv"), season_rows)
            .map_err(|e| e.to_string())?;
        println!("drinking-water chain, {supply_nodes} nodes, seasons at the end of the run:");
        for l in last_season_print {
            println!("{l}");
        }
    }
    Ok(())
}

/// Month of the day after `d` (None at the end of the series).
fn next_month(dates: &[String], d: usize) -> Option<u32> {
    dates.get(d + 1).map(|s| ym(s).1)
}
