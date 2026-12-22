//! `irrigation` subcommand: irrigation demand from the crop water model, and the river-call demo.
//!
//! `upstream-cli irrigation units <units_dir> <forcing_dir> <discharge.csv> <latitude> --crops FILE
//!  --table FILE --crop-raster PREFIX [--latitude-raster FILE] [--from Y] [--to Y] [--supply-fraction F] [--irrigable CSV]
//!  [--out DIR]`
//!
//! Daily irrigation demand per unit catchment for the years `--from`..`--to` from the
//! FAO-56 root-zone balance of `upstream_sim::water_use::{crop, irrigation}`, driven by each
//! unit's precipitation and reference evapotranspiration (the forcing package of
//! `upstream-cli forcing`, Penman-Monteith). `--crops` is the common crop table
//! (`regions/common/crops.toml`), `--table` the region's table
//! (`regions/<country>/irrigation.toml`: soil, methods, land-use class to crop and irrigated
//! share), `--crop-raster` a land-use class raster on the unit label grid
//! (`pipeline/rasterize_crops.py`). `--supply-fraction` delivers only that share of the demand
//! (a drought or restriction; default 1). `--irrigable CSV` (`unit,scale`) scales the
//! irrigated share per unit. Writes `irrigation-daily.csv`, `irrigation-units.csv` and
//! `irrigation-seasons.csv` into `--out` (default `<units_dir>`).
//!
//! `upstream-cli irrigation point <forcing.csv> <latitude> --crops FILE --table FILE --areas CSV
//!  [--from Y] [--to Y] [--supply-fraction F] [--unit-scale S]`
//!
//! The same for one place (an irrigation district: the class shares apply in full, `--unit-scale` 1): forcing CSV `date,precipitation_mm,t_min_c,t_max_c` (Hargreaves
//! PET) and a class area table `class,area_ha` (`pipeline/invekos_class_areas.py`).
//!
//! `upstream-cli irrigation call-demo <units_dir> <forcing_dir> <discharge.csv> <latitude>
//!  --params FILE [--senior-unit U] [--junior-unit U] [--drought-from DATE] [--drought-days N]
//!  [--drought-factor F] [--demand-fraction F] [--env-fraction F] [--quantile Q] [--out FILE]`
//!
//! Scenario demo of river-aware prior appropriation: two rights holders on one river, an
//! artificial drought (precipitation scaled by `--drought-factor` for `--drought-days` days),
//! three laws (proportional sharing, seniority with independent stocks, river-aware
//! seniority). Prints the deliveries and writes the daily series to `--out`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;

use upstream_sim::basin::{Basin, BasinParams, WaterSystem};
use upstream_sim::land;
use upstream_sim::water_use::allocate::{
    EnvFlow, Law, Link, Model, Node, NodeDemand, Sector, Source, SourceKind,
};
use upstream_sim::water_use::irrigation::{
    IrrigationSystem, RegionIrrigation, UnitDay, unit_class_area_ha,
};
use upstream_sim::{pet, river};

use crate::{
    BasinData, Options, RawGrid, day_of_year, initial_state, load_basin, read_csv,
    read_named_values, year_of,
};

pub fn run(first: &str, args: &[String]) -> Result<(), String> {
    let pos: Vec<&String> = args.iter().take_while(|a| !a.starts_with("--")).collect();
    let options = Options::parse(&args[pos.len()..])?;
    let p = |i: usize, what: &str| -> Result<&str, String> {
        pos.get(i)
            .map(|s| s.as_str())
            .ok_or(format!("missing {what}"))
    };
    match first {
        "units" => units(
            p(0, "units_dir")?,
            p(1, "forcing_dir")?,
            p(2, "discharge.csv")?,
            parse(p(3, "latitude")?)?,
            &options,
        ),
        "point" => point(p(0, "forcing.csv")?, parse(p(1, "latitude")?)?, &options),
        "call-demo" => call_demo(
            p(0, "units_dir")?,
            p(1, "forcing_dir")?,
            p(2, "discharge.csv")?,
            parse(p(3, "latitude")?)?,
            &options,
        ),
        other => Err(format!(
            "irrigation: unknown mode {other:?} (units, point, call-demo)"
        )),
    }
}

fn parse(s: &str) -> Result<f64, String> {
    s.parse().map_err(|_| format!("bad number {s:?}"))
}

fn read_tables(options: &Options) -> Result<RegionIrrigation, String> {
    let get = |k: &str| {
        options
            .0
            .get(k)
            .ok_or(format!("missing --{k}"))
            .and_then(|p| fs::read_to_string(p).map_err(|e| format!("{p}: {e}")))
    };
    RegionIrrigation::parse(&get("crops")?, &get("table")?)
}

fn units(
    units_dir: &str,
    forcing_dir: &str,
    discharge: &str,
    latitude: f64,
    options: &Options,
) -> Result<(), String> {
    let table = read_tables(options)?;
    let data = load_basin(
        units_dir,
        forcing_dir,
        discharge,
        latitude,
        options.0.get("latitude-raster").map(String::as_str),
        false,
    )?;
    let n = data.reaches.len();
    // Class areas per unit from the land-use raster and the unit labels.
    let prefix = options
        .0
        .get("crop-raster")
        .ok_or("missing --crop-raster")?;
    let raw = RawGrid::read(prefix)?;
    if raw.bytes.len() != data.labels.len() {
        return Err("crop raster does not match the unit label grid".into());
    }
    let classes = raw.header["classes"]
        .as_object()
        .ok_or("crop raster header has no classes")?;
    // Raster class index -> index in the region table (255 = not in the table).
    let mut map = vec![255u8; 256];
    let mut unmapped: Vec<&str> = Vec::new();
    for (k, name) in classes {
        let i: usize = k.parse().map_err(|_| "bad class index")?;
        let name = name.as_str().unwrap_or("");
        match table.class_index(name) {
            Some(t) => map[i] = t as u8,
            None => unmapped.push(name),
        }
    }
    let class: Vec<u8> = raw.bytes.iter().map(|&b| map[b as usize]).collect();
    let cell_ha = raw.cell_size().powi(2) / 1.0e4;
    let area = unit_class_area_ha(&data.labels, &class, table.classes.len(), n, cell_ha);
    let scale = match options.0.get("irrigable") {
        Some(path) => {
            let mut s = vec![1.0; n];
            for row in read_csv(path)? {
                let u = crate::field(&row, "unit")? as usize;
                if u < n {
                    s[u] = crate::field(&row, "scale")?;
                }
            }
            Some(s)
        }
        None => None,
    };
    let mut system = IrrigationSystem::new(&table, &area, scale.as_deref());
    let total_area: f64 = area.iter().flatten().sum();
    println!(
        "{n} units, {:.0} ha in simulated classes, {:.0} ha irrigated; {} raster classes without a table entry",
        total_area,
        system.irrigated_area_ha().iter().sum::<f64>(),
        unmapped.len()
    );
    let (y0, y1) = options.years("years", (1991, 2020))?;
    let (y0, y1) = (options.get("from", y0)?, options.get("to", y1)?);
    let supply: f64 = options.get("supply-fraction", 1.0)?;
    let out = options.0.get("out").map_or(units_dir, String::as_str);
    let report = simulate(&mut system, &data, y0, y1, supply, &table, n)?;
    fs::write(format!("{out}/irrigation-daily.csv"), report.daily).map_err(|e| e.to_string())?;
    fs::write(format!("{out}/irrigation-units.csv"), report.units).map_err(|e| e.to_string())?;
    fs::write(format!("{out}/irrigation-seasons.csv"), report.seasons)
        .map_err(|e| e.to_string())?;
    print!("{}", report.summary);
    Ok(())
}

struct Report {
    daily: String,
    units: String,
    seasons: String,
    summary: String,
}

/// Runs the irrigation system over the years with unlimited supply scaled by `supply`.
fn simulate(
    system: &mut IrrigationSystem,
    data: &BasinData,
    y0: i32,
    y1: i32,
    supply: f64,
    table: &RegionIrrigation,
    n: usize,
) -> Result<Report, String> {
    let days: Vec<usize> = (0..data.dates.len())
        .filter(|&d| (y0..=y1).contains(&year_of(&data.dates[d])))
        .collect();
    if days.is_empty() {
        return Err(format!("no forcing days in {y0}-{y1}"));
    }
    let mut daily =
        String::from("date,demand_m3d,applied_gross_m3d,etc_m3d,deep_percolation_m3d\n");
    let mut gross_by_unit = vec![0.0; n];
    let mut seasons =
        String::from("year,unit,crop,irrigated,area_ha,yield_ratio,etc_mm,irrigation_mm\n");
    let mut by_crop: BTreeMap<(usize, bool), (f64, f64, f64, f64)> = BTreeMap::new();
    let mut annual: BTreeMap<i32, f64> = BTreeMap::new();
    for &d in &days {
        let doy = day_of_year(&data.dates[d])?;
        let et0: Vec<f64> = data.forcing[d].iter().map(|f| f.pet).collect();
        let rain: Vec<f64> = data.forcing[d].iter().map(|f| f.precipitation).collect();
        let demand = system.demand_m3d(doy);
        let step: Vec<UnitDay> = system.step(doy, &et0, &rain, &vec![supply; n]);
        for (u, s) in step.iter().enumerate() {
            gross_by_unit[u] += s.applied_gross_m3;
        }
        let total = |f: fn(&UnitDay) -> f64| step.iter().map(f).sum::<f64>();
        let year = year_of(&data.dates[d]);
        *annual.entry(year).or_default() += total(|s| s.applied_gross_m3);
        writeln!(
            daily,
            "{},{:.1},{:.1},{:.1},{:.1}",
            data.dates[d],
            demand.iter().sum::<f64>(),
            total(|s| s.applied_gross_m3),
            total(|s| s.etc_m3),
            total(|s| s.deep_percolation_m3)
        )
        .map_err(|e| e.to_string())?;
        for h in system.take_harvests() {
            writeln!(
                seasons,
                "{year},{},{},{},{:.2},{:.4},{:.1},{:.1}",
                h.unit,
                table.crop_names[h.crop],
                h.irrigated,
                h.area_ha,
                h.yield_ratio,
                h.etc_mm,
                h.irrigation_mm
            )
            .map_err(|e| e.to_string())?;
            let e = by_crop.entry((h.crop, h.irrigated)).or_default();
            e.0 += h.area_ha;
            e.1 += h.area_ha * h.yield_ratio;
            e.2 += h.area_ha * h.irrigation_mm;
            e.3 += h.area_ha * h.etc_mm;
        }
    }
    let years = (y1 - y0 + 1) as f64;
    let area = system.irrigated_area_ha();
    let mut units = String::from(
        "unit,irrigated_ha,mean_annual_gross_m3,mean_annual_gross_mm_per_irrigated_ha\n",
    );
    for u in 0..n {
        let m3 = gross_by_unit[u] / years;
        let mm = if area[u] > 0.0 {
            m3 / (area[u] * 10.0)
        } else {
            0.0
        };
        writeln!(units, "{u},{:.2},{m3:.0},{mm:.1}", area[u]).map_err(|e| e.to_string())?;
    }
    let mut summary = String::new();
    let total_m3: f64 = gross_by_unit.iter().sum::<f64>() / years;
    let irr_ha: f64 = area.iter().sum();
    let _ = writeln!(
        summary,
        "{y0}-{y1}, supply {:.0} %: mean annual gross irrigation {:.3} Mm3 on {irr_ha:.0} ha irrigated = {:.0} mm per irrigated ha",
        supply * 100.0,
        total_m3 / 1.0e6,
        if irr_ha > 0.0 {
            total_m3 / (irr_ha * 10.0)
        } else {
            0.0
        }
    );
    let (mut dry, mut wet) = (f64::MAX, 0.0_f64);
    for v in annual.values() {
        dry = dry.min(*v);
        wet = wet.max(*v);
    }
    let _ = writeln!(
        summary,
        "annual gross irrigation: highest year {:.3} Mm3, lowest year {:.3} Mm3",
        wet / 1.0e6,
        if dry == f64::MAX { 0.0 } else { dry / 1.0e6 }
    );
    let _ = writeln!(
        summary,
        "crop                 irrigated  area_ha  mean_yield  irrigation_mm  etc_mm (per season)"
    );
    for ((c, irrigated), (a, y, i, e)) in &by_crop {
        if *a > 0.0 {
            // Area-weighted over all seasons in the period.
            let _ = writeln!(
                summary,
                "{:<20} {:<9} {:>8.0}  {:>10.3}  {:>13.1}  {:>6.1}",
                table.crop_names[*c],
                irrigated,
                a / years,
                y / a,
                i / a,
                e / a
            );
        }
    }
    Ok(Report {
        daily,
        units,
        seasons,
        summary,
    })
}

/// One place: forcing CSV and a class area table.
fn point(forcing_csv: &str, latitude: f64, options: &Options) -> Result<(), String> {
    let table = read_tables(options)?;
    let areas_path = options.0.get("areas").ok_or("missing --areas")?;
    let mut area = vec![vec![0.0; table.classes.len()]];
    let (mut known, mut unknown) = (0.0, 0.0);
    for row in read_csv(areas_path)? {
        let a = crate::field(&row, "area_ha")?;
        match table.class_index(row.get("class").map_or("", String::as_str)) {
            Some(c) => {
                area[0][c] += a;
                known += a;
            }
            None => unknown += a,
        }
    }
    println!("{known:.0} ha in classes of the table, {unknown:.0} ha without entry");
    let mut system = IrrigationSystem::new(&table, &area, Some(&[options.get("unit-scale", 1.0)?]));
    let rows = read_csv(forcing_csv)?;
    let mut dates = Vec::new();
    let mut forcing = Vec::new();
    for row in &rows {
        let date = row
            .get("date")
            .ok_or("forcing needs a date column")?
            .clone();
        let (tn, tx) = (crate::field(row, "t_min_c")?, crate::field(row, "t_max_c")?);
        forcing.push(vec![land::Forcing {
            precipitation: crate::field(row, "precipitation_mm")?,
            temperature: 0.5 * (tn + tx),
            pet: pet::hargreaves(tn, tx, latitude, day_of_year(&date)?),
        }]);
        dates.push(date);
    }
    let data = BasinData {
        reaches: vec![river::Reach {
            downstream: None,
            area_km2: 1.0,
            length_km: 1.0,
        }],
        labels: Vec::new(),
        grid_cols: 0,
        positions_km: Vec::new(),
        geometry: Vec::new(),
        links: Vec::new(),
        outlet: 0,
        dates,
        forcing,
        weather: Vec::new(),
        unit_latitude: vec![latitude],
        observed_m3s: Vec::new(),
        aquifer_pattern: None,
        glaciers: None,
        landcover: None,
        extras: Default::default(),
        soil_frost: false,
        frost_params: upstream_sim::land::FrostParams::default(),
        soil_layers: None,
        velocity_reference_km2: None,
        channel_routing_km2: None,
        local_store: false,
        hourly: None,
        glacier_aquifer_share: 0.0,
        karst_spring_aquifer_share: 0.0,
        wetland_bottom_conductivity_ms: 0.0,
        wetland_bottom_thickness_m: 1.0,
    };
    let first = year_of(&data.dates[0]);
    let last = year_of(data.dates.last().ok_or("empty forcing")?);
    let (y0, y1) = (options.get("from", first)?, options.get("to", last)?);
    let supply: f64 = options.get("supply-fraction", 1.0)?;
    let report = simulate(&mut system, &data, y0, y1, supply, &table, 1)?;
    if let Some(out) = options.0.get("out") {
        fs::write(format!("{out}/irrigation-daily.csv"), &report.daily)
            .map_err(|e| e.to_string())?;
        fs::write(format!("{out}/irrigation-seasons.csv"), &report.seasons)
            .map_err(|e| e.to_string())?;
    }
    print!("{}", report.summary);
    Ok(())
}

/// Result of one law in the call demo.
struct Outcome {
    name: &'static str,
    /// Daily series over the whole run: (senior delivered, junior delivered, outlet outflow m3/s,
    /// call active, senior reach outflow m3/s).
    series: Vec<(f64, f64, f64, bool, f64)>,
    undelivered_m3: f64,
}

fn call_demo(
    units_dir: &str,
    forcing_dir: &str,
    discharge: &str,
    latitude: f64,
    options: &Options,
) -> Result<(), String> {
    let data = load_basin(
        units_dir,
        forcing_dir,
        discharge,
        latitude,
        options.0.get("latitude-raster").map(String::as_str),
        false,
    )?;
    let n = data.reaches.len();
    let params_path = options.0.get("params").ok_or("missing --params")?;
    let given = read_named_values(params_path)?;
    let mut x = land::Params::default().to_vec();
    for (i, &(name, _, _)) in land::PARAM_BOUNDS.iter().enumerate() {
        if let Some(v) = given.get(name) {
            x[i] = *v;
        }
    }
    let mut land = land::Params::from_vec(&x);
    land.layers = crate::soil_layers_of(params_path)?;
    let params = BasinParams {
        land,
        velocity_ms: given.get("velocity_ms").copied().unwrap_or(1.0),
    };
    // Units: senior at the outlet unless given; junior upstream of it.
    let senior: usize = options.get("senior-unit", data.outlet)?;
    let upstream_km2: Vec<f64> = {
        let mut v: Vec<f64> = data.reaches.iter().map(|r| r.area_km2).collect();
        let order = topological(&data.reaches);
        for &i in &order {
            if let Some(d) = data.reaches[i].downstream {
                let add = v[i];
                v[d] += add;
            }
        }
        v
    };
    let on_path = |from: usize, to: usize| {
        let mut at = Some(from);
        while let Some(r) = at {
            if r == to {
                return true;
            }
            at = data.reaches[r].downstream;
        }
        false
    };
    let junior: usize = match options.0.get("junior-unit") {
        Some(v) => v.parse().map_err(|_| "bad --junior-unit")?,
        // The unit upstream of the senior intake whose catchment is closest to 40 % of it.
        None => (0..n)
            .filter(|&u| u != senior && on_path(u, senior))
            .min_by(|&a, &b| {
                let t = 0.4 * upstream_km2[senior];
                (upstream_km2[a] - t)
                    .abs()
                    .total_cmp(&(upstream_km2[b] - t).abs())
            })
            .ok_or("no unit upstream of the senior unit")?,
    };
    if !on_path(junior, senior) || junior == senior {
        return Err("the junior unit must lie upstream of the senior unit".into());
    }
    // Drought window and forcing.
    let from = options
        .0
        .get("drought-from")
        .cloned()
        .unwrap_or_else(|| "2003-04-01".into());
    let days: usize = options.get("drought-days", 120)?;
    let factor: f64 = options.get("drought-factor", 0.4)?;
    let start = data
        .dates
        .iter()
        .position(|d| *d == from)
        .ok_or(format!("date {from} not in the forcing"))?;
    let warm: usize = options.get("warmup-days", 730)?;
    let first = start.saturating_sub(warm);
    let last = (start + days + 60).min(data.dates.len());
    let forcing: Vec<Vec<land::Forcing>> = (first..last)
        .map(|d| {
            data.forcing[d]
                .iter()
                .map(|f| {
                    let in_drought = d >= start && d < start + days;
                    land::Forcing {
                        precipitation: if in_drought {
                            f.precipitation * factor
                        } else {
                            f.precipitation
                        },
                        ..*f
                    }
                })
                .collect()
        })
        .collect();
    let build_basin = |water: Option<WaterSystem>| {
        let mut b = Basin::new(
            data.reaches.clone(),
            params.clone(),
            initial_state(&params.land),
        );
        if let Some(w) = water {
            b = b.with_water(w);
        }
        b
    };
    // Baseline without water use: mean flow and the dry-period flow at both intakes.
    let mut base = build_basin(None);
    let mut flows = Vec::new();
    for (f, date) in forcing.iter().zip(&data.dates[first..last]) {
        crate::glacier_cmd::set_date(&mut base, date);
        flows.push(base.step(f).outflow);
    }
    let w0 = start - first;
    let window = w0..(w0 + days).min(flows.len());
    let mean = |u: usize| {
        flows[w0.saturating_sub(365)..w0]
            .iter()
            .map(|f| f[u])
            .sum::<f64>()
            / 365.0_f64.min(w0 as f64).max(1.0)
    };
    // Flow of the dry window at `--quantile` (default 0.25) of the days, the basis of the demands.
    let quantile: f64 = options.get("quantile", 0.25)?;
    let low = |u: usize| {
        let mut v: Vec<f64> = window.clone().map(|d| flows[d][u]).collect();
        v.sort_by(f64::total_cmp);
        v[((v.len() - 1) as f64 * quantile) as usize]
    };
    let frac: f64 = options.get("demand-fraction", 0.9)?;
    // Demands in m3/day, from the baseline low flow at each intake.
    // Water above the environmental flow (`--env-fraction` of the mean flow of the year before;
    // the calibrated model runs very dry in a drought, so the default is far below Tennant's 10 %).
    let env_fraction: f64 = options.get("env-fraction", 0.02)?;
    let above_env = |u: usize| (low(u) - env_fraction * mean(u)).max(0.0);
    let senior_demand = frac * above_env(senior) * 86_400.0;
    let junior_demand = frac * above_env(junior) * 86_400.0;
    println!(
        "senior right: unit {senior} (seniority 1850), demand {senior_demand:.0} m3/day; junior right: unit {junior} (seniority 1950), demand {junior_demand:.0} m3/day"
    );
    println!(
        "baseline dry-window flow at the quantile: senior reach {:.3} m3/s (mean {:.3}), junior reach {:.3} m3/s (mean {:.3}); drought: precipitation x {factor} from {from} for {days} days",
        low(senior),
        mean(senior),
        low(junior),
        mean(junior)
    );
    let law = |model| Law {
        model,
        enforce_permits: false,
        env_flow: EnvFlow::FractionOfMean(env_fraction),
    };
    let make = |model: Model, aware: bool| {
        let source = |u: usize| Source {
            kind: SourceKind::River { reach: u },
            available_m3d: 0.0,
            capacity_m3d: f64::INFINITY,
            reserved_m3d: 0.0,
            mean_flow_m3d: mean(u) * 86_400.0,
        };
        let node = |src: usize, demand: f64, rank: u32, unit: usize| {
            let mut nd = Node::new(
                vec![NodeDemand {
                    sector: Sector::Agriculture,
                    demand_m3d: demand,
                    consumptive_fraction: 0.7,
                    public: false,
                    permit_m3d: None,
                    seniority: rank,
                }],
                vec![Link {
                    source: src,
                    max_m3d: f64::INFINITY,
                }],
            );
            nd.return_reach = Some(unit);
            nd
        };
        let mut w = WaterSystem::new(
            vec![source(senior), source(junior)],
            vec![
                node(0, senior_demand, 1850, senior),
                node(1, junior_demand, 1950, junior),
            ],
            law(model),
        );
        w.river_aware = aware;
        w
    };
    let scenarios = [
        ("proportional sharing", Model::Proportional, false),
        ("seniority, independent stocks", Model::Seniority, false),
        ("seniority, river-aware (call)", Model::Seniority, true),
    ];
    let mut outcomes = Vec::new();
    for (name, model, aware) in scenarios {
        let mut b = build_basin(Some(make(model, aware)));
        let mut o = Outcome {
            name,
            series: Vec::new(),
            undelivered_m3: 0.0,
        };
        for (f, date) in forcing.iter().zip(&data.dates[first..last]) {
            crate::glacier_cmd::set_date(&mut b, date);
            let d = b.step(f);
            let a = d.allocation.as_ref().ok_or("no allocation")?;
            o.series.push((
                a.claims[0].delivered_m3d,
                a.claims[1].delivered_m3d,
                d.outflow[data.outlet],
                !d.river_calls.is_empty(),
                d.outflow[senior],
            ));
            o.undelivered_m3 += d.supply_deficit_m3;
        }
        outcomes.push(o);
    }
    let env_senior = env_fraction * mean(senior);
    println!(
        "drought window ({days} days), mean deliveries as share of demand and flow at the senior intake:"
    );
    println!(
        "{:<34} {:>9} {:>9} {:>10} {:>10} {:>11} {:>9}",
        "law", "senior", "junior", "call days", "undeliv.", "min flow", "env. days"
    );
    for o in &outcomes {
        let w = &o.series[window.clone()];
        let share = |sel: fn(&(f64, f64, f64, bool, f64)) -> f64, demand: f64| {
            w.iter().map(sel).sum::<f64>() / (demand * w.len() as f64).max(1e-9)
        };
        let calls = w.iter().filter(|s| s.3).count();
        let minflow = w.iter().map(|s| s.4).fold(f64::INFINITY, f64::min);
        let violations = w
            .iter()
            .enumerate()
            .filter(|(k, s)| s.4 < env_senior.min(flows[window.start + k][senior]) * 0.99)
            .count();
        let undelivered: f64 = o.undelivered_m3;
        println!(
            "{:<34} {:>8.0}% {:>8.0}% {:>10} {:>8.0}m3 {:>9.3}  {:>9}",
            o.name,
            100.0 * share(|s| s.0, senior_demand),
            100.0 * share(|s| s.1, junior_demand),
            calls,
            undelivered,
            minflow,
            violations
        );
    }
    println!(
        "(env. days: days on which the withdrawals pushed the flow at the senior intake below the environmental minimum or below the natural flow if that was lower; undeliv.: water allocated but not physically there, whole run)"
    );
    if let Some(path) = options.0.get("out") {
        let mut csv = String::from(
            "date,law,senior_delivered_m3d,junior_delivered_m3d,outlet_m3s,senior_reach_m3s,call\n",
        );
        for o in &outcomes {
            for (k, s) in o.series.iter().enumerate() {
                let date = &data.dates[first + k];
                let _ = writeln!(
                    csv,
                    "{date},{},{:.1},{:.1},{:.3},{:.3},{}",
                    o.name,
                    s.0,
                    s.1,
                    s.2,
                    s.4,
                    u8::from(s.3)
                );
            }
        }
        fs::write(path, csv).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Reaches in upstream-first order.
fn topological(reaches: &[river::Reach]) -> Vec<usize> {
    let mut inflows = vec![0usize; reaches.len()];
    for r in reaches {
        if let Some(d) = r.downstream {
            inflows[d] += 1;
        }
    }
    let mut order: Vec<usize> = (0..reaches.len()).filter(|&i| inflows[i] == 0).collect();
    let mut k = 0;
    while k < order.len() {
        if let Some(d) = reaches[order[k]].downstream {
            inflows[d] -= 1;
            if inflows[d] == 0 {
                order.push(d);
            }
        }
        k += 1;
    }
    order
}
