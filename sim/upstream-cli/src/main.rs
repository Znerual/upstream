//! Command-line runner for the simulation.
//!
//! - `upstream-cli column <forcing.csv> <latitude_deg>`: one land column over a daily
//!   forcing series with header `date,precipitation_mm,t_min_c,t_max_c`; daily output
//!   CSV on stdout. Uses Hargreaves PET.
//! - `upstream-cli bands <dir> <latitude_deg> [options]`: elevation-band catchment from
//!   the pipeline output in `<dir>` (`bands.csv`, `forcing_bands.csv`, `discharge.csv`);
//!   prints goodness of fit and writes `<dir>/simulated.csv`.
//! - `upstream-cli calibrate <dir> <latitude_deg> [options]`: DDS calibration on one
//!   period, evaluation on another; writes `<dir>/params-<pet>.txt`.
//!
//! - `upstream-cli network <grid_prefix> --row R --col C --area-km2 A [--factor N]
//!   [--snap-cells N] [--compare MASK_PREFIX] [--out DIR]`: terrain analysis on a raw
//!   grid from `pipeline/export_grid.py`; delineates the catchment above the snapped
//!   gauge and builds unit catchments of `factor` x `factor` cells.
//!
//! - `upstream-cli basin <units_dir> <spartacus_dir> <discharge.csv> <latitude_deg>
//!   [--params FILE] [--groundwater 1] [--calibrate N] [--cal Y0-Y1] [--val Y0-Y1]`:
//!   distributed model on unit catchments from `network --out`, forced by SPARTACUS
//!   averaged per unit (Hargreaves PET); scores daily discharge at the network outlet
//!   in m3/s. `--groundwater 1` replaces the lower zone by the aquifer model. With
//!   `--objective kge|kge-logkge|kge-logkge-mam7|kge-logkge-mam7-peak`, each optionally with the suffix `-balance` (glacier
//!   mass balance term, see glacier_cmd.rs), selects the calibration objective.
//!   With `--calibrate N`, runs N DDS evaluations over land parameters, velocity and (with
//!   groundwater) the aquifer parameters, and writes `<units_dir>/params-basin[-gw].txt`.
//!
//! - `upstream-cli wetlands extent <units_dir> ...` and `basin --wetlands CSV`: wetland storage
//!   (see wetland_cmd.rs and docs/modules/wetlands.md).
//!
//! - `upstream-cli forcing <units_dir> --gridded DIR --reanalysis DIR --out DIR
//!   [--overlap Y0-Y1] [--check Y0-Y1]`: daily forcing package per unit (see forcing_cmd.rs).
//!
//! - `upstream-cli homogenise <forcing_dir> --reference FILE.csv [options]`: relative
//!   homogenisation of the precipitation against a station (see homogenise_cmd.rs).
//! - `upstream-cli glaciers <units_dir> --dem PREFIX --glacier-grid PREFIX --out DIR`: glacier
//!   band table per unit; `basin --glaciers FILE` couples glaciers into the run (see
//!   glacier_cmd.rs).
//! - `upstream-cli glacier albedo --scenes DIR --dem PREFIX --outlines PREFIX --out DIR`: glacier
//!   surface albedo, bare-ice albedo per glacier and year and the transient snowline from
//!   Landsat and Sentinel-2 scenes (see albedo_cmd.rs).
//! - `upstream-cli modflow <catchment_dir> domain|calibrate|validate [options]`: MODFLOW 6 valley
//!   aquifer next to the fast aquifer (see modflow_cmd.rs and docs/modules/modflow.md).
//! - `upstream-cli climate patterns|gmt|perturb ...`: climate layer tools (see climate_cmd.rs).
//! - `upstream-cli flood exposure ...`: flood maps per unit for the game's flood damage (see
//!   flood_cmd.rs and docs/modules/flood-maps.md).
//! - `upstream-cli quality <units_dir> <forcing_dir> <discharge.csv> <latitude_deg> [options]`:
//!   the complete water-quality chain with validation (see quality_cmd.rs).
//!
//! Options: `--pet pm|hargreaves` (default pm if the forcing has humidity, radiation and
//! wind), `--params FILE`, `--from YEAR` (first simulated year), `--cal Y0-Y1`,
//! `--val Y0-Y1`, `--evals N`, `--seed N`.

mod albedo_cmd;
mod amoc_cmd;
mod assemble_cmd;
mod avalanche_cmd;
mod climate_cmd;
mod co2_pet;
mod country_cmd;
mod country_glacier_variants;
mod country_glaciers;
mod country_links;
mod country_model;
mod country_peaks;
mod country_zone;
mod demand_cmd;
mod directions_cmd;
mod economy_cmd;
mod flood_cmd;
mod forcing_cmd;
mod frost_cmd;
mod glacier_cmd;
mod homogenise_cmd;
mod hydropower_cmd;
mod irrigation_cmd;
mod landcover_cmd;
mod licence_cmd;
mod modflow_cmd;
mod power_cmd;
mod quality_cmd;
mod rain_cmd;
mod sediment_cmd;
mod transport_cmd;
mod unit_days;
mod unit_flow;
mod waterbodies_cmd;
mod weather_cmd;
mod weather_validate;
mod wetland_cmd;

use std::{collections::BTreeMap, env, fs, process};

use upstream_sim::{
    basin, calibrate, catchment, forcing, groundwater, karst, land, metrics, pet, river, snow,
    soil, terrain,
};

fn is_leap(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

/// Parses `YYYY-MM-DD` and returns the day of year (1-based).
fn day_of_year(date: &str) -> Result<u32, String> {
    let parts: Vec<u32> = date
        .split('-')
        .map(|p| {
            p.parse::<u32>()
                .map_err(|e| format!("bad date {date:?}: {e}"))
        })
        .collect::<Result<_, _>>()?;
    let [year, month, day] = parts[..] else {
        return Err(format!("bad date {date:?}: expected YYYY-MM-DD"));
    };
    const CUMULATIVE: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(format!("bad date {date:?}: month or day out of range"));
    }
    let leap_day = u32::from(month > 2 && is_leap(year));
    Ok(CUMULATIVE[month as usize - 1] + day + leap_day)
}

fn year_of(date: &str) -> i32 {
    date[..4].parse().unwrap_or(0)
}

fn run_column(path: &str, latitude: f64) -> Result<(), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let params = land::Params::default();
    let mut state = land::State {
        soil: 0.5 * params.field_capacity,
        ..land::State::default()
    };

    println!("date,pet,rain,snowfall,melt,et,runoff,snow,soil,upper,lower");
    for (number, line) in text.lines().enumerate().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        let [date, p, t_min, t_max] = fields[..] else {
            return Err(format!("line {}: expected 4 columns", number + 1));
        };
        let num = |s: &str| {
            s.parse::<f64>()
                .map_err(|e| format!("line {}: {e}", number + 1))
        };
        let (t_min, t_max) = (num(t_min)?, num(t_max)?);
        let forcing = land::Forcing {
            precipitation: num(p)?,
            temperature: 0.5 * (t_min + t_max),
            pet: pet::hargreaves(t_min, t_max, latitude, day_of_year(date)?),
        };
        let f = land::step(&params, &mut state, forcing);
        println!(
            "{date},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}",
            forcing.pet,
            f.rain,
            f.snowfall,
            f.melt,
            f.evapotranspiration,
            f.runoff(),
            state.snow,
            state.soil,
            state.upper,
            state.lower
        );
    }
    Ok(())
}

/// Reads a CSV file with a header line into rows of named string fields.
fn read_csv(path: &str) -> Result<Vec<BTreeMap<String, String>>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let mut lines = text.lines();
    let header: Vec<String> = lines
        .next()
        .ok_or(format!("{path} is empty"))?
        .split(',')
        .map(|h| h.trim().to_string())
        .collect();
    Ok(lines
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            header
                .iter()
                .cloned()
                .zip(l.split(',').map(|v| v.trim().to_string()))
                .collect()
        })
        .collect())
}

fn field(row: &BTreeMap<String, String>, name: &str) -> Result<f64, String> {
    row.get(name)
        .ok_or(format!("missing column {name}"))?
        .parse::<f64>()
        .map_err(|e| format!("column {name}: {e}"))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PetMethod {
    PenmanMonteith,
    Hargreaves,
}

impl PetMethod {
    fn name(self) -> &'static str {
        match self {
            PetMethod::PenmanMonteith => "pm",
            PetMethod::Hargreaves => "hargreaves",
        }
    }
}

/// Catchment input prepared once: forcing with PET per day and band, observed runoff.
struct Dataset {
    bands: Vec<catchment::Band>,
    dates: Vec<String>,
    forcing: Vec<Vec<land::Forcing>>,
    observed: Vec<f64>,
}

impl Dataset {
    fn load(
        dir: &str,
        latitude: f64,
        pet_choice: Option<PetMethod>,
        from_year: i32,
    ) -> Result<(Self, PetMethod), String> {
        let mut bands = Vec::new();
        let mut band_index = BTreeMap::new();
        for row in read_csv(&format!("{dir}/bands.csv"))? {
            band_index.insert(row["band"].clone(), bands.len());
            bands.push(catchment::Band {
                fraction: field(&row, "fraction")?,
                mean_elevation_m: field(&row, "mean_elevation_m")?,
            });
        }

        let rows = read_csv(&format!("{dir}/forcing_bands.csv"))?;
        let has_pm_inputs = rows.first().is_some_and(|r| {
            r.contains_key("vapour_pressure_kpa") && r.contains_key("solar_radiation_mj")
        });
        let method = pet_choice.unwrap_or(if has_pm_inputs {
            PetMethod::PenmanMonteith
        } else {
            PetMethod::Hargreaves
        });
        if method == PetMethod::PenmanMonteith && !has_pm_inputs {
            return Err(
                "Penman-Monteith needs vapour_pressure_kpa, solar_radiation_mj and wind_2m_ms"
                    .into(),
            );
        }

        let mut by_date: BTreeMap<String, Vec<Option<land::Forcing>>> = BTreeMap::new();
        for row in rows {
            let date = row["date"].clone();
            if year_of(&date) < from_year {
                continue;
            }
            let i = *band_index
                .get(&row["band"])
                .ok_or(format!("unknown band {}", row["band"]))?;
            let (t_min, t_max) = (field(&row, "t_min_c")?, field(&row, "t_max_c")?);
            let doy = day_of_year(&date)?;
            let pet = match method {
                PetMethod::Hargreaves => pet::hargreaves(t_min, t_max, latitude, doy),
                PetMethod::PenmanMonteith => pet::penman_monteith(
                    &pet::DailyWeather {
                        t_min_c: t_min,
                        t_max_c: t_max,
                        vapour_pressure_kpa: field(&row, "vapour_pressure_kpa")?,
                        solar_radiation_mj: field(&row, "solar_radiation_mj")?,
                        wind_2m_ms: field(&row, "wind_2m_ms")?,
                        elevation_m: bands[i].mean_elevation_m,
                    },
                    latitude,
                    doy,
                ),
            };
            let entry = by_date
                .entry(date)
                .or_insert_with(|| vec![None; bands.len()]);
            entry[i] = Some(land::Forcing {
                precipitation: field(&row, "precipitation_mm")?,
                temperature: 0.5 * (t_min + t_max),
                pet,
            });
        }

        let observed_map: BTreeMap<String, f64> = read_csv(&format!("{dir}/discharge.csv"))?
            .iter()
            .map(|row| Ok((row["date"].clone(), field(row, "runoff_mm")?)))
            .collect::<Result<_, String>>()?;

        let mut dates = Vec::with_capacity(by_date.len());
        let mut forcing = Vec::with_capacity(by_date.len());
        let mut observed = Vec::with_capacity(by_date.len());
        for (date, day) in by_date {
            let day: Vec<land::Forcing> = day
                .into_iter()
                .map(|f| f.ok_or(format!("{date}: band missing")))
                .collect::<Result<_, _>>()?;
            observed.push(observed_map.get(&date).copied().unwrap_or(f64::NAN));
            forcing.push(day);
            dates.push(date);
        }
        Ok((
            Self {
                bands,
                dates,
                forcing,
                observed,
            },
            method,
        ))
    }

    /// Indices of the days in the inclusive year range.
    fn period(&self, first: i32, last: i32) -> std::ops::Range<usize> {
        let start = self
            .dates
            .iter()
            .position(|d| year_of(d) >= first)
            .unwrap_or(self.dates.len());
        let end = self
            .dates
            .iter()
            .rposition(|d| year_of(d) <= last)
            .map_or(start, |i| i + 1);
        start..end.max(start)
    }
}

fn initial_state(params: &land::Params) -> land::State {
    params.initial_state(0.5, 50.0)
}

fn scores(sim: &[f64], obs: &[f64]) -> String {
    let k = metrics::kge(sim, obs);
    let log = |v: &[f64]| v.iter().map(|x| (x + 0.01).ln()).collect::<Vec<_>>();
    format!(
        "KGE {:.3} (r {:.3}, alpha {:.3}, beta {:.3}), NSE {:.3}, NSE(log) {:.3}, KGE(log) {:.3}",
        k.kge,
        k.r,
        k.alpha,
        k.beta,
        metrics::nse(sim, obs),
        metrics::nse(&log(sim), &log(obs)),
        metrics::kge(&log(sim), &log(obs)).kge
    )
}

fn read_params(path: &str) -> Result<land::Params, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let values: BTreeMap<&str, f64> = text
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| {
            Ok((
                k.trim(),
                v.trim().parse::<f64>().map_err(|e| format!("{k}: {e}"))?,
            ))
        })
        .collect::<Result<_, String>>()?;
    let vector = land::PARAM_BOUNDS
        .iter()
        .map(|(name, _, _)| match values.get(name) {
            Some(v) => Ok(*v),
            // Parameter files written before the rain correction existed.
            None if *name == "rain_correction" => Ok(1.0),
            None => Err(format!("{path}: missing {name}")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(land::Params::from_vec(&vector))
}

fn format_params(params: &land::Params) -> String {
    land::PARAM_BOUNDS
        .iter()
        .zip(params.to_vec())
        .map(|((name, _, _), v)| format!("{name} = {v:.4}\n"))
        .collect()
}

/// Command-line options after the positional arguments.
struct Options(BTreeMap<String, String>);

impl Options {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut map = BTreeMap::new();
        let mut it = args.iter();
        while let Some(key) = it.next() {
            let name = key
                .strip_prefix("--")
                .ok_or(format!("unexpected argument {key:?}"))?;
            let value = it.next().ok_or(format!("{key} needs a value"))?;
            map.insert(name.to_string(), value.clone());
        }
        Ok(Self(map))
    }

    fn get<T: std::str::FromStr>(&self, name: &str, default: T) -> Result<T, String> {
        match self.0.get(name) {
            None => Ok(default),
            Some(v) => v
                .parse()
                .map_err(|_| format!("bad value for --{name}: {v:?}")),
        }
    }

    fn years(&self, name: &str, default: (i32, i32)) -> Result<(i32, i32), String> {
        match self.0.get(name) {
            None => Ok(default),
            Some(v) => {
                let (a, b) = v.split_once('-').ok_or(format!("--{name} expects Y0-Y1"))?;
                Ok((
                    a.parse().map_err(|_| format!("bad --{name}"))?,
                    b.parse().map_err(|_| format!("bad --{name}"))?,
                ))
            }
        }
    }

    /// `--threads N` (default 1) and `--batch B` (candidates in flight, default N) of a DDS
    /// calibration (`calibrate::dds_parallel`). The result depends on the seed and the batch,
    /// not on the threads.
    fn parallel(&self) -> Result<calibrate::Parallel, String> {
        let threads: usize = self.get("threads", 1)?;
        let batch = match self.0.get("batch") {
            Some(_) => Some(self.get("batch", 1usize)?),
            None => None,
        };
        if threads == 0 || batch == Some(0) {
            return Err("--threads and --batch must be at least 1".into());
        }
        Ok(calibrate::Parallel::new(threads, batch))
    }

    fn pet(&self) -> Result<Option<PetMethod>, String> {
        match self.0.get("pet").map(String::as_str) {
            None => Ok(None),
            Some("pm") => Ok(Some(PetMethod::PenmanMonteith)),
            Some("hargreaves") => Ok(Some(PetMethod::Hargreaves)),
            Some(other) => Err(format!("unknown --pet {other:?}")),
        }
    }
}

fn run_bands(dir: &str, latitude: f64, options: &Options) -> Result<(), String> {
    let (data, method) = Dataset::load(dir, latitude, options.pet()?, options.get("from", 0)?)?;
    let params = match options.0.get("params") {
        Some(path) => read_params(path)?,
        None => land::Params::default(),
    };
    let warmup: i32 = options.get("warmup", 2)?;
    let first = year_of(&data.dates[0]) + warmup;
    let last = year_of(data.dates.last().ok_or("no forcing")?);

    let mut model =
        catchment::Catchment::new(data.bands.clone(), params.clone(), initial_state(&params));
    let mut out = String::from("date,precipitation,pet,snow,et,runoff_sim,runoff_obs\n");
    let mut sim = Vec::with_capacity(data.dates.len());
    let mut yearly: BTreeMap<i32, [f64; 5]> = BTreeMap::new();
    for ((date, day), &q_obs) in data.dates.iter().zip(&data.forcing).zip(&data.observed) {
        let weighted = |f: fn(&land::Forcing) -> f64| -> f64 {
            day.iter()
                .zip(&data.bands)
                .map(|(x, b)| b.fraction * f(x))
                .sum()
        };
        let (p, pet) = (weighted(|f| f.precipitation), weighted(|f| f.pet));
        let flux = model.step(day);
        sim.push(flux.runoff());
        out.push_str(&format!(
            "{date},{p:.3},{pet:.3},{:.2},{:.3},{:.4},{q_obs:.4}\n",
            model.snow(),
            flux.evapotranspiration,
            flux.runoff()
        ));
        if year_of(date) >= first {
            let y = yearly.entry(year_of(date)).or_default();
            for (slot, v) in
                y.iter_mut()
                    .zip([p, pet, flux.evapotranspiration, flux.runoff(), q_obs])
            {
                *slot += if v.is_finite() { v } else { 0.0 };
            }
        }
    }
    fs::write(format!("{dir}/simulated.csv"), out).map_err(|e| e.to_string())?;

    let n = yearly.len() as f64;
    let avg = |i: usize| yearly.values().map(|v| v[i]).sum::<f64>() / n;
    let range = data.period(first, last);
    println!("PET method: {}; evaluation {first}-{last}", method.name());
    println!(
        "mean annual: P {:.0} mm, PET {:.0} mm, ET {:.0} mm, Q sim {:.0} mm, Q obs {:.0} mm",
        avg(0),
        avg(1),
        avg(2),
        avg(3),
        avg(4)
    );
    println!(
        "daily {}",
        scores(&sim[range.clone()], &data.observed[range])
    );
    Ok(())
}

fn run_calibrate(dir: &str, latitude: f64, options: &Options) -> Result<(), String> {
    let (cal0, cal1) = options.years("cal", (1963, 1992))?;
    let (val0, val1) = options.years("val", (1993, 2023))?;
    let (data, method) = Dataset::load(dir, latitude, options.pet()?, options.get("from", 0)?)?;
    let evaluations: usize = options.get("evals", 3000)?;
    let seed: u64 = options.get("seed", 1)?;

    let cal = data.period(cal0, cal1);
    let val = data.period(val0, val1);
    if cal.is_empty() || val.is_empty() {
        return Err("calibration or validation period outside the forcing".into());
    }
    // Simulate only up to the end of the calibration period during the search.
    let cal_forcing = &data.forcing[..cal.end];
    let bounds: Vec<(f64, f64)> = land::PARAM_BOUNDS
        .iter()
        .map(|&(_, lo, hi)| (lo, hi))
        .collect();
    let objective = |x: &[f64]| {
        let params = land::Params::from_vec(x);
        let sim = catchment::simulate(&data.bands, &params, &initial_state(&params), cal_forcing);
        let k = metrics::kge(&sim[cal.clone()], &data.observed[cal.clone()]).kge;
        if k.is_finite() { k } else { f64::NEG_INFINITY }
    };
    let started = std::time::Instant::now();
    let mut rng = calibrate::Rng::new(seed);
    let result = calibrate::dds(
        objective,
        &bounds,
        &land::Params::default().to_vec(),
        evaluations,
        0.2,
        &mut rng,
    );
    let params = land::Params::from_vec(&result.best);

    let sim = catchment::simulate(&data.bands, &params, &initial_state(&params), &data.forcing);
    println!(
        "PET {}: {evaluations} DDS evaluations in {:.1} s",
        method.name(),
        started.elapsed().as_secs_f64()
    );
    println!(
        "calibration {cal0}-{cal1}: {}",
        scores(&sim[cal.clone()], &data.observed[cal])
    );
    println!(
        "validation  {val0}-{val1}: {}",
        scores(&sim[val.clone()], &data.observed[val])
    );
    let path = format!("{dir}/params-{}.txt", method.name());
    fs::write(&path, format_params(&params)).map_err(|e| e.to_string())?;
    println!("parameters written to {path}:\n{}", format_params(&params));
    Ok(())
}

/// Raw grid written by `pipeline/export_grid.py`: header and values.
struct RawGrid {
    header: serde_json::Value,
    rows: usize,
    cols: usize,
    bytes: Vec<u8>,
}

impl RawGrid {
    fn read(prefix: &str) -> Result<Self, String> {
        let text = fs::read_to_string(format!("{prefix}.json"))
            .map_err(|e| format!("{prefix}.json: {e}"))?;
        let header: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{prefix}.json: {e}"))?;
        let dim = |k: &str| {
            header[k]
                .as_u64()
                .map(|v| v as usize)
                .ok_or(format!("{prefix}.json: missing {k}"))
        };
        let (rows, cols) = (dim("rows")?, dim("cols")?);
        let bytes = fs::read(format!("{prefix}.bin")).map_err(|e| format!("{prefix}.bin: {e}"))?;
        Ok(Self {
            header,
            rows,
            cols,
            bytes,
        })
    }

    fn cell_size(&self) -> f64 {
        self.header["transform"][1].as_f64().unwrap_or(1.0).abs()
    }

    /// Centroids of the units of the label grid `labels` (this grid's shape) in its projected
    /// coordinates, km (x towards the east, y towards the north): the places of the units in the
    /// storm field of the rain cascade (`upstream_sim::storm_field`). Without a transform the
    /// grid counts from 0 in cells of 1 m.
    fn unit_positions_km(&self, labels: &[usize], units: usize) -> Vec<(f64, f64)> {
        let t = |k: usize, d: f64| self.header["transform"][k].as_f64().unwrap_or(d);
        let (x0, dx, y0, dy) = (t(0, 0.0), t(1, 1.0), t(3, 0.0), t(5, -1.0));
        terrain::unit_centroids(labels, self.cols, units)
            .into_iter()
            .map(|(r, c)| {
                (
                    (x0 + (c + 0.5) * dx) / 1000.0,
                    (y0 + (r + 0.5) * dy) / 1000.0,
                )
            })
            .collect()
    }

    fn f32_grid(&self) -> Result<terrain::Grid<f64>, String> {
        if self.bytes.len() != self.rows * self.cols * 4 {
            return Err("grid is not float32 of the stated size".into());
        }
        let data = self
            .bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b) as f64)
            .collect();
        Ok(terrain::Grid::new(self.rows, self.cols, data))
    }
}

fn run_network(prefix: &str, options: &Options) -> Result<(), String> {
    let raw = RawGrid::read(prefix)?;
    let dem = raw.f32_grid()?;
    let cell_km2 = raw.cell_size().powi(2) / 1e6;
    let row: usize = options.get("row", usize::MAX)?;
    let col: usize = options.get("col", usize::MAX)?;
    let area_km2: f64 = options.get("area-km2", f64::NAN)?;
    if row >= dem.rows || col >= dem.cols || !area_km2.is_finite() {
        return Err("--row, --col and --area-km2 are required and must lie on the grid".into());
    }
    let factor: usize = options.get("factor", 40)?;
    let snap_cells: usize = options.get("snap-cells", 40)?;

    let started = std::time::Instant::now();
    let filled = terrain::fill_depressions(&dem);
    let dirs = terrain::flow_directions(&filled);
    let acc = terrain::accumulation(&dirs);
    let outlet = terrain::snap_outlet(&acc, row, col, snap_cells, area_km2 / cell_km2);
    let mut mask = terrain::catchment_mask(&dirs, outlet);
    // Optional border points: everything that drains through them lies outside the model.
    let cuts = match options.0.get("boundary") {
        Some(spec) => {
            waterbodies_cmd::cut_at_boundaries(&dirs, &acc, &mut mask, spec, snap_cells, cell_km2)?
        }
        None => Vec::new(),
    };
    let net = terrain::unit_catchments(&dirs, &acc, factor, factor * factor / 4, &mask);
    let elapsed = started.elapsed().as_secs_f64();

    let (orow, ocol) = dem.row_col(outlet);
    let snap_m = ((orow as f64 - row as f64).hypot(ocol as f64 - col as f64)) * raw.cell_size();
    let inside = mask.iter().filter(|&&m| m).count();
    println!(
        "terrain analysis of {} x {} cells in {elapsed:.2} s; catchment {:.1} km2 (target {area_km2}), outlet snapped {snap_m:.0} m",
        dem.rows,
        dem.cols,
        inside as f64 * cell_km2
    );
    println!(
        "{} unit catchments from {factor} x {factor} cell blocks ({:.2} km), slivers under a quarter block merged",
        net.units.len(),
        factor as f64 * raw.cell_size() / 1000.0
    );

    if let Some(other) = options.0.get("compare") {
        let reference = RawGrid::read(other)?;
        if reference.bytes.len() != mask.len() {
            return Err("comparison mask has a different size".into());
        }
        let both = mask
            .iter()
            .zip(&reference.bytes)
            .filter(|(m, r)| **m && **r == 1)
            .count();
        let either = mask
            .iter()
            .zip(&reference.bytes)
            .filter(|(m, r)| **m || **r == 1)
            .count();
        println!(
            "agreement with {other}: intersection over union {:.4}",
            both as f64 / either as f64
        );
    }

    if let Some(out) = options.0.get("out") {
        fs::create_dir_all(out).map_err(|e| e.to_string())?;
        let mut elevation_sum = vec![0.0; net.units.len()];
        for (i, &l) in net.label.iter().enumerate() {
            if l != usize::MAX {
                elevation_sum[l] += dem.data[i];
            }
        }
        let mut csv = String::from(
            "unit,downstream,cells,area_km2,upstream_km2,reach_length_km,mean_elevation_m,outlet_row,outlet_col,outlet_elevation_m\n",
        );
        for (k, u) in net.units.iter().enumerate() {
            let (r, c) = dem.row_col(u.outlet);
            csv.push_str(&format!(
                "{k},{},{},{:.4},{:.4},{:.4},{:.1},{r},{c},{:.1}\n",
                u.downstream.map_or(-1, |d| d as i64),
                u.cells,
                u.cells as f64 * cell_km2,
                u.upstream_cells * cell_km2,
                u.reach_length * raw.cell_size() / 1000.0,
                elevation_sum[k] / u.cells.max(1) as f64,
                dem.data[u.outlet]
            ));
        }
        if let (Some(dir), Some(spec)) = (options.0.get("boundary-out"), options.0.get("boundary"))
        {
            waterbodies_cmd::write_geometry(
                dir,
                &cuts,
                &net.label,
                &acc,
                cell_km2,
                raw.cell_size(),
                spec,
            )?;
        }
        fs::write(format!("{out}/units.csv"), csv).map_err(|e| e.to_string())?;
        let mut links = String::from("a,b,width_m,distance_m\n");
        for l in terrain::unit_links(&net.label, dem.rows, dem.cols, net.units.len()) {
            links.push_str(&format!(
                "{},{},{:.1},{:.1}\n",
                l.a,
                l.b,
                l.shared_edges as f64 * raw.cell_size(),
                l.distance * raw.cell_size()
            ));
        }
        fs::write(format!("{out}/links.csv"), links).map_err(|e| e.to_string())?;
        let labels: Vec<u8> = net
            .label
            .iter()
            .flat_map(|&l| (if l == usize::MAX { u32::MAX } else { l as u32 }).to_le_bytes())
            .collect();
        fs::write(format!("{out}/labels.bin"), labels).map_err(|e| e.to_string())?;
        let mut header = raw.header.clone();
        header["dtype"] = "<u4".into();
        header["nodata"] = u32::MAX.into();
        fs::write(format!("{out}/labels.json"), header.to_string()).map_err(|e| e.to_string())?;
        println!("wrote {out}/units.csv and labels.bin");
    }
    Ok(())
}

/// Inputs of the distributed model held in memory.
struct BasinData {
    reaches: Vec<river::Reach>,
    labels: Vec<usize>,
    /// Columns of the label grid.
    grid_cols: usize,
    /// Centroid of every unit in the projected coordinates of the label grid, km (the storm field
    /// of the hourly rain).
    positions_km: Vec<(f64, f64)>,
    geometry: Vec<basin::UnitGeometry>,
    links: Vec<groundwater::Link>,
    outlet: usize,
    dates: Vec<String>,
    forcing: Vec<Vec<land::Forcing>>,
    /// Full daily weather per unit (only loaded for the snow layer, from a forcing package).
    weather: Vec<Vec<upstream_sim::climate::DailyWeather>>,
    unit_latitude: Vec<f64>,
    observed_m3s: Vec<f64>,
    /// Spatial aquifer properties per unit from a lithology table (`--aquifer-table`).
    aquifer_pattern: Option<basin::AquiferPattern>,
    /// Glaciers coupled into the run (`--glaciers`, see glacier_cmd.rs).
    glaciers: Option<glacier_cmd::GlacierSetup>,
    /// Land-cover tiles and shares (`--landcover-shares`), see `landcover_cmd.rs`.
    landcover: Option<landcover_cmd::Prepared>,
    /// Water bodies and boundary inflows (`--waterbodies`, `--boundaries`).
    extras: waterbodies_cmd::Extras,
    /// Frozen-ground routine on (`--soil-frost 1`, see `docs/modules/soil-frost.md`).
    soil_frost: bool,
    /// Constants of the frozen-ground index when the routine or the diagnostic runs; the
    /// literature values unless `--frost-thresholds LO,HI` (experiments, see frost_cmd.rs).
    frost_params: land::FrostParams,
    /// Layered soil (`--soil-layers 1` or `soil_layers = 1` in the parameter file, see
    /// `docs/modules/soil.md`): the literature constants; the calibrated values come from the
    /// parameter vector (block after the glacier parameters). `None`: the single soil store.
    soil_layers: Option<soil::SoilLayers>,
    /// Upstream area at which the calibrated flow velocity holds, km2 (`--velocity-reference-km2`
    /// or `velocity_reference_km2` in the parameter file): larger reaches take the downstream
    /// hydraulic geometry (`river::downstream_velocity`). `None`: one velocity for every reach.
    velocity_reference_km2: Option<f64>,
    /// Muskingum-Cunge routing of the reaches with at least this upstream area, km2
    /// (`--channel-routing-km2` or `channel_routing_km2` in the parameter file); the reference
    /// discharge is the mean outflow of the first year, the warm-up. `None`: linear reservoirs.
    channel_routing_km2: Option<f64>,
    /// With channel routing, the own runoff of every routed reach passes its local store first
    /// (`--local-store 1` or `local_store = 1`, `river::RiverNetwork::set_local_store`).
    local_store: bool,
    /// The hourly step on every unit (`--hourly CASCADE_TOML`, `docs/modules/subdaily.md`): the
    /// day's rain disaggregated by the cascade, the hourly infiltration excess of the layered soil,
    /// as the game's GPU path runs it. `None`: the daily step.
    hourly: Option<upstream_sim::rain_cascade::CascadeParams>,
    /// Share of glacier runoff that recharges the aquifer cell of its unit, 0..1
    /// (`--glacier-aquifer-share`, `docs/modules/groundwater.md`); 0: all enters the reach.
    glacier_aquifer_share: f64,
    /// Share of karst spring discharge that recharges the aquifer cell of its unit, 0..1
    /// (`--karst-spring-aquifer-share`); 0: all enters the reach.
    karst_spring_aquifer_share: f64,
    /// Wetland bottom conductivity, m/s (`--wetland-bottom-conductivity-ms`; 0: exchange off).
    wetland_bottom_conductivity_ms: f64,
    /// Wetland bottom thickness, m (`--wetland-bottom-thickness-m`).
    wetland_bottom_thickness_m: f64,
}

fn read_f32(path: &str) -> Result<Vec<f32>, String> {
    let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect())
}

/// `latitude` applies to every unit unless `latitude_raster` names a float32 raster of
/// cell-centre latitudes on the label grid (`export_grid.py --latitude`), which is then
/// averaged per unit.
fn load_basin(
    units_dir: &str,
    spartacus: &str,
    discharge: &str,
    latitude: f64,
    latitude_raster: Option<&str>,
    with_weather: bool,
) -> Result<BasinData, String> {
    load_basin_with(
        units_dir,
        spartacus,
        discharge,
        latitude,
        latitude_raster,
        with_weather,
        &LoadOptions::default(),
    )
}

/// Choices of [`load_basin_with`] on top of the inputs (`--pet`, `--from-year`).
#[derive(Default)]
struct LoadOptions {
    /// Reference evapotranspiration of a forcing package: Hargreaves (temperature range) instead
    /// of Penman-Monteith. The package still supplies the radiation, humidity and wind that
    /// the snow and glacier layers read.
    hargreaves: bool,
    /// First year of the run (0: the whole package). Glaciers start from the geometry of one
    /// inventory, so the run should start close to its year.
    from_year: i32,
}

#[allow(clippy::too_many_arguments)]
fn load_basin_with(
    units_dir: &str,
    spartacus: &str,
    discharge: &str,
    latitude: f64,
    latitude_raster: Option<&str>,
    with_weather: bool,
    load: &LoadOptions,
) -> Result<BasinData, String> {
    let mut weather_days: Vec<Vec<upstream_sim::climate::DailyWeather>> = Vec::new();
    let rows = read_csv(&format!("{units_dir}/units.csv"))?;
    let mut reaches = Vec::with_capacity(rows.len());
    let mut geometry = Vec::with_capacity(rows.len());
    let mut outlet = None;
    for (k, row) in rows.iter().enumerate() {
        let down = field(row, "downstream")?;
        if down < 0.0 {
            outlet = Some(k);
        }
        reaches.push(river::Reach {
            downstream: (down >= 0.0).then_some(down as usize),
            area_km2: field(row, "area_km2")?,
            length_km: field(row, "reach_length_km")?,
        });
        geometry.push(basin::UnitGeometry {
            mean_elevation_m: field(row, "mean_elevation_m")?,
            outlet_elevation_m: field(row, "outlet_elevation_m")?,
        });
    }
    let outlet = outlet.ok_or("no outlet unit")?;
    let links = read_csv(&format!("{units_dir}/links.csv"))?
        .iter()
        .map(|row| {
            Ok(groundwater::Link {
                a: field(row, "a")? as usize,
                b: field(row, "b")? as usize,
                width_m: field(row, "width_m")?,
                distance_m: field(row, "distance_m")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let labels: Vec<usize> = fs::read(format!("{units_dir}/labels.bin"))
        .map_err(|e| e.to_string())?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| match u32::from_le_bytes(*b) {
            u32::MAX => usize::MAX,
            l => l as usize,
        })
        .collect();
    let label_grid = RawGrid::read(&format!("{units_dir}/labels"))?;
    let grid_cols = label_grid.cols;
    let positions_km = label_grid.unit_positions_km(&labels, reaches.len());
    let unit_latitude: Vec<f64> = match latitude_raster {
        Some(path) => {
            let values = read_f32(path)?;
            if values.len() != labels.len() {
                return Err(format!("{path} does not match the label grid"));
            }
            forcing::unit_mean(&labels, &values, reaches.len())
        }
        None => vec![latitude; reaches.len()],
    };
    // A forcing package (`upstream-cli forcing`) gives Penman-Monteith inputs per unit;
    // otherwise the directory is a raw SPARTACUS export and PET is Hargreaves.
    let (dates, forcing_days, pet_method) = if fs::metadata(format!("{spartacus}/forcing.json"))
        .is_ok()
    {
        let dates: Vec<String> = fs::read_to_string(format!("{spartacus}/dates.txt"))
            .map_err(|e| e.to_string())?
            .lines()
            .map(str::to_string)
            .collect();
        let values = read_f32(&format!("{spartacus}/forcing.bin"))?;
        let n = reaches.len();
        let vars = forcing_cmd::VARIABLES.len();
        if values.len() != dates.len() * n * vars {
            return Err("forcing package size does not match dates and units".into());
        }
        let mut forcing_days = Vec::with_capacity(dates.len());
        let first_day = dates
            .iter()
            .position(|d| year_of(d) >= load.from_year)
            .unwrap_or(dates.len());
        let dates: Vec<String> = dates[first_day..].to_vec();
        for (d, date) in dates.iter().enumerate() {
            let d = d + first_day;
            let doy = day_of_year(date)?;
            if with_weather {
                weather_days.push(
                    (0..n)
                        .map(|u| {
                            let v = |k: usize| f64::from(values[(d * n + u) * vars + k]);
                            // The weather every driver of the radiation glacier model uses.
                            upstream_sim::glacier_layer::unit_weather(
                                [v(0), v(1), v(2), v(3), v(4), v(5)],
                                geometry[u].mean_elevation_m,
                            )
                        })
                        .collect(),
                );
            }
            forcing_days.push(
                (0..n)
                    .map(|u| {
                        let v = |k: usize| f64::from(values[(d * n + u) * vars + k]);
                        let weather = pet::DailyWeather {
                            t_min_c: v(1),
                            t_max_c: v(2),
                            vapour_pressure_kpa: v(3),
                            solar_radiation_mj: v(4),
                            wind_2m_ms: v(5),
                            elevation_m: geometry[u].mean_elevation_m,
                        };
                        land::Forcing {
                            precipitation: v(0),
                            temperature: 0.5 * (v(1) + v(2)),
                            pet: if load.hargreaves {
                                pet::hargreaves(v(1), v(2), unit_latitude[u], doy)
                            } else {
                                pet::penman_monteith(&weather, unit_latitude[u], doy)
                            },
                        }
                    })
                    .collect::<Vec<_>>(),
            );
        }
        (
            dates,
            forcing_days,
            if load.hargreaves {
                "Hargreaves (forcing package)"
            } else {
                "Penman-Monteith"
            },
        )
    } else {
        let index: Vec<Option<usize>> = fs::read(format!("{spartacus}/index.bin"))
            .map_err(|e| e.to_string())?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| match u32::from_le_bytes(*b) {
                u32::MAX => None,
                i => Some(i as usize),
            })
            .collect();
        let weights = forcing::unit_weights(&labels, &index, reaches.len());
        if let Some(k) = weights.iter().position(Vec::is_empty) {
            return Err(format!("unit {k} has no SPARTACUS cell"));
        }
        let header: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(format!("{spartacus}/spartacus.json"))
                .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let cells =
            (header["ny"].as_u64().unwrap_or(0) * header["nx"].as_u64().unwrap_or(0)) as usize;
        let dates: Vec<String> = fs::read_to_string(format!("{spartacus}/dates.txt"))
            .map_err(|e| e.to_string())?
            .lines()
            .map(str::to_string)
            .collect();
        let (rr, tn, tx) = (
            read_f32(&format!("{spartacus}/RR.bin"))?,
            read_f32(&format!("{spartacus}/TN.bin"))?,
            read_f32(&format!("{spartacus}/TX.bin"))?,
        );
        if rr.len() != dates.len() * cells {
            return Err("SPARTACUS cube size does not match dates and grid".into());
        }
        let mut forcing_days = Vec::with_capacity(dates.len());
        for (d, date) in dates.iter().enumerate() {
            let day = d * cells..(d + 1) * cells;
            let p = forcing::aggregate(&weights, &rr[day.clone()]);
            let lo = forcing::aggregate(&weights, &tn[day.clone()]);
            let hi = forcing::aggregate(&weights, &tx[day]);
            if let Some(u) = (0..reaches.len())
                .find(|&u| !(p[u].is_finite() && lo[u].is_finite() && hi[u].is_finite()))
            {
                return Err(format!(
                    "unit {u} has no valid SPARTACUS value on {date}: the models would read it as no precipitation"
                ));
            }
            let doy = day_of_year(date)?;
            forcing_days.push(
                (0..reaches.len())
                    .map(|u| land::Forcing {
                        precipitation: p[u],
                        temperature: 0.5 * (lo[u] + hi[u]),
                        pet: pet::hargreaves(lo[u], hi[u], unit_latitude[u], doy),
                    })
                    .collect(),
            );
        }
        (dates, forcing_days, "Hargreaves")
    };
    println!(
        "forcing: {} days from {}, PET {pet_method}",
        dates.len(),
        dates.first().map_or("-", String::as_str)
    );

    let observed: BTreeMap<String, f64> = read_csv(discharge)?
        .iter()
        .map(|row| Ok((row["date"].clone(), field(row, "q_m3s")?)))
        .collect::<Result<_, String>>()?;
    let observed_m3s = dates
        .iter()
        .map(|d| observed.get(d).copied().unwrap_or(f64::NAN))
        .collect();
    Ok(BasinData {
        reaches,
        labels,
        grid_cols,
        positions_km,
        geometry,
        links,
        outlet,
        dates,
        forcing: forcing_days,
        weather: weather_days,
        unit_latitude,
        observed_m3s,
        aquifer_pattern: None,
        glaciers: None,
        landcover: None,
        extras: waterbodies_cmd::Extras::default(),
        soil_frost: false,
        frost_params: land::FrostParams::default(),
        soil_layers: None,
        velocity_reference_km2: None,
        channel_routing_km2: None,
        local_store: false,
        hourly: None,
        glacier_aquifer_share: 0.0,
        karst_spring_aquifer_share: 0.0,
        wetland_bottom_conductivity_ms: 0.0,
        wetland_bottom_thickness_m: 1.0,
    })
}

fn period_of(dates: &[String], first: i32, last: i32) -> std::ops::Range<usize> {
    let start = dates
        .iter()
        .position(|d| year_of(d) >= first)
        .unwrap_or(dates.len());
    let end = dates
        .iter()
        .rposition(|d| year_of(d) <= last)
        .map_or(start, |i| i + 1);
    start..end.max(start)
}

/// Aquifer parameter names and calibration bounds; conductivity is searched as log10.
///
/// The aquifer is the shallow groundwater that drains to the rivers. Discharge does not identify
/// its storage (the drain recession depends on the drain time alone), so the specific yield is
/// held to physical ranges (2026-12-20, `docs/modules/groundwater.md`, 1.2):
/// within the published range of the lithology where the map covers the catchment
/// ([`set_bounds`] from `regions/<country>/lithology_aquifer.csv`), else 0.01 to 0.3. The
/// thickness below the unit outlet ranges from 5 to 200 m: a bound of 5 to 40 m (the saturated
/// thickness of Austrian Quaternary groundwater bodies) made the flows too variable and was
/// dropped again on 2026-12-20.
const AQUIFER_BOUNDS: [(&str, f64, f64); 4] = [
    ("log10_conductivity_ms", -7.0, -2.0),
    ("specific_yield", 0.01, 0.3),
    ("thickness_m", 5.0, 200.0),
    ("drain_time_days", 5.0, 1000.0),
];

/// Sets the bounds of parameter `name` in a list of (name, lower, upper); no change when the
/// list does not have it.
pub(crate) fn set_bounds(names: &mut [(&str, f64, f64)], name: &str, (lo, hi): (f64, f64)) {
    if let Some(b) = names.iter_mut().find(|b| b.0 == name) {
        (b.1, b.2) = (lo, hi);
    }
}

/// Decodes the karst parameters at the end of a parameter vector.
fn decode_karst(x: &[f64]) -> karst::KarstParams {
    // Order of the vector: land, velocity, aquifer, karst, then snow melt parameters.
    let start = land::PARAM_BOUNDS.len() + 1 + AQUIFER_BOUNDS.len();
    karst::KarstParams::from_vec(&x[start..start + karst::KARST_BOUNDS.len()])
}

/// Calibratable melt parameters of a snow model: (name, lower, upper, start value).
/// Ranges cover the published hourly constants converted to daily units and typical
/// daily temperature-index values; the energy balance has none.
fn snow_bounds(melt: &snow::MeltModel) -> Vec<(&'static str, f64, f64, f64)> {
    match *melt {
        snow::MeltModel::Hock {
            melt_factor,
            radiation_factor,
            t_melt,
        } => vec![
            ("snow_melt_factor", 0.5, 6.0, melt_factor),
            ("snow_radiation_factor", 0.0, 0.05, radiation_factor),
            ("snow_t_melt", -2.0, 2.0, t_melt),
        ],
        snow::MeltModel::Pellicciotti {
            temp_factor,
            shortwave_factor,
            t_threshold,
        } => vec![
            ("snow_temp_factor", 0.0, 6.0, temp_factor),
            ("snow_shortwave_factor", 0.0, 4.0, shortwave_factor),
            ("snow_t_threshold", -2.0, 3.0, t_threshold),
        ],
        // Energy balance: the turbulent exchange (roughness length, which also stands in for
        // the missing stability correction) and the albedo scheme are the uncertain parts.
        snow::MeltModel::EnergyBalance => vec![
            ("snow_roughness_m", 0.000_2, 0.05, 0.002),
            ("snow_albedo_fresh", 0.7, 0.95, 0.75),
            ("snow_albedo_aged", 0.4, 0.85, 0.53),
        ],
        _ => Vec::new(),
    }
}

/// Snow parameters with the melt factors taken from the tail of the parameter vector.
fn decode_snow(x: &[f64], base: &snow::SnowParams) -> snow::SnowParams {
    let n = snow_bounds(&base.melt).len();
    let v = &x[x.len() - n..];
    let melt = match base.melt {
        snow::MeltModel::Hock { .. } => snow::MeltModel::Hock {
            melt_factor: v[0],
            radiation_factor: v[1],
            t_melt: v[2],
        },
        snow::MeltModel::Pellicciotti { .. } => snow::MeltModel::Pellicciotti {
            temp_factor: v[0],
            shortwave_factor: v[1],
            t_threshold: v[2],
        },
        // The degree-day layer uses the land column's melt factor and threshold, so that it
        // reproduces the land routine (plus liquid holding and refreezing).
        snow::MeltModel::DegreeDay { .. } => {
            let land = land::Params::from_vec(&x[..land::PARAM_BOUNDS.len()]);
            snow::MeltModel::DegreeDay {
                factor: land.degree_day_factor,
                t_melt: land.t_melt,
            }
        }
        ref other => other.clone(),
    };
    let mut params = snow::SnowParams {
        melt,
        ..base.clone()
    };
    if matches!(base.melt, snow::MeltModel::EnergyBalance) {
        params.energy.roughness_m = v[0];
        params.albedo.fresh = v[1];
        params.albedo.aged = v[2];
    }
    params
}

/// Start of the layered-soil block of a parameter vector: after land, velocity, aquifer,
/// karst, land-cover levels and glacier parameters (the snow melt parameters, if any, follow).
fn layer_block_start(data: &BasinData, groundwater: bool, karst: bool) -> usize {
    land::PARAM_BOUNDS.len()
        + 1
        + if groundwater { AQUIFER_BOUNDS.len() } else { 0 }
        + if karst { karst::KARST_BOUNDS.len() } else { 0 }
        + landcover_cmd::parameter_count(&data.landcover)
        + data.glaciers.as_ref().map_or(0, |g| g.bounds().len())
}

/// [`decode`] plus the switches that are not part of the calibrated land block: the frozen
/// ground and the layered soil (whose calibrated values sit in their own block).
fn decode_run(
    data: &BasinData,
    x: &[f64],
    groundwater: bool,
    karst: bool,
) -> (basin::BasinParams, Option<basin::AquiferParams>) {
    let (mut params, aquifer) = decode(x, groundwater);
    if data.soil_frost {
        params.land.frost = Some(data.frost_params.clone());
    }
    if let Some(template) = &data.soil_layers {
        let start = layer_block_start(data, groundwater, karst);
        let mut layers = template.clone();
        layers.set_calibrated(&x[start..start + soil::LAYER_BOUNDS.len()]);
        params.land.layers = Some(layers);
    }
    (params, aquifer)
}

/// Decodes a parameter vector: land parameters, velocity, then optionally the aquifer.
fn decode(x: &[f64], groundwater: bool) -> (basin::BasinParams, Option<basin::AquiferParams>) {
    let n = land::PARAM_BOUNDS.len();
    let params = basin::BasinParams {
        land: land::Params::from_vec(&x[..n]),
        velocity_ms: x[n],
    };
    let aquifer = groundwater.then(|| basin::AquiferParams {
        conductivity_ms: 10f64.powf(x[n + 1]),
        specific_yield: x[n + 2],
        thickness_m: x[n + 3],
        drain_time_days: x[n + 4],
    });
    (params, aquifer)
}

/// Aquifer of the basin: spatial properties when a pattern is loaded, else uniform.
fn make_aquifer(data: &BasinData, a: &basin::AquiferParams) -> groundwater::Aquifer {
    match &data.aquifer_pattern {
        Some(pattern) => basin::build_aquifer_spatial(
            &data.reaches,
            &data.geometry,
            data.links.clone(),
            a,
            pattern,
        ),
        None => basin::build_aquifer(&data.reaches, &data.geometry, data.links.clone(), a),
    }
}

/// The distributed model for a parameter vector, with the snow layer when `snow` is given;
/// boundary inflows attached, water bodies not placed (see [`build_basin_driven`]).
fn build_basin(
    data: &BasinData,
    x: &[f64],
    groundwater: bool,
    karst_share: Option<&[f64]>,
    snow: Option<&snow::SnowParams>,
) -> basin::Basin {
    build_basin_driven(data, x, groundwater, karst_share, snow).0
}

/// Like [`build_basin`], plus the driver that places water bodies day by day
/// (`--waterbodies`) and keeps the calendar on the dates.
fn build_basin_driven(
    data: &BasinData,
    x: &[f64],
    groundwater: bool,
    karst_share: Option<&[f64]>,
    snow: Option<&snow::SnowParams>,
) -> (basin::Basin, waterbodies_cmd::Driver) {
    let (params, aquifer) = decode_run(data, x, groundwater, karst_share.is_some());
    let snow = snow.map(|sp| decode_snow(x, sp));
    let glacier_snow = snow.clone();
    let mut model = basin::Basin::new(
        data.reaches.clone(),
        params.clone(),
        initial_state(&params.land),
    );
    if let Some(r) = data.velocity_reference_km2 {
        model.river.reach_velocity_ms = Some(river::downstream_velocities(
            &data.reaches,
            params.velocity_ms,
            r,
        ));
    }
    if let Some(a) = data.channel_routing_km2 {
        let outlet: Vec<f64> = data.geometry.iter().map(|g| g.outlet_elevation_m).collect();
        model.river.set_channel_routing(Some(a), &outlet);
        model.river.set_local_store(data.local_store);
        model.river.set_reference_after(365);
    }
    if let Some(a) = aquifer {
        model = model.with_aquifer(make_aquifer(data, &a));
    }
    model.glacier_aquifer_share = data.glacier_aquifer_share.clamp(0.0, 1.0);
    model.karst_spring_aquifer_share = data.karst_spring_aquifer_share.clamp(0.0, 1.0);
    model.wetland_bottom_conductivity_ms = data.wetland_bottom_conductivity_ms.max(0.0);
    model.wetland_bottom_thickness_m = data.wetland_bottom_thickness_m.max(1e-6);
    if let Some(share) = karst_share {
        model = model.with_karst(basin::Karst::new(decode_karst(x), share.to_vec()));
    }
    if let Some(sp) = snow {
        let elevation = data.geometry.iter().map(|g| g.mean_elevation_m).collect();
        model = model.with_snow(basin::SnowLayer::new(
            sp,
            data.unit_latitude.clone(),
            elevation,
        ));
    }
    // Order after the karst block: land-cover levels, then glacier parameters.
    let after_karst = land::PARAM_BOUNDS.len()
        + 1
        + if groundwater { AQUIFER_BOUNDS.len() } else { 0 }
        + karst_share.map_or(0, |_| karst::KARST_BOUNDS.len());
    let n_landcover = landcover_cmd::parameter_count(&data.landcover);
    // Land-cover tiles; their two levels sit right after the karst block.
    if let Some(p) = &data.landcover {
        model = landcover_cmd::attach(
            model,
            data,
            p,
            &x[after_karst..after_karst + n_landcover],
            &params.land,
        );
    }
    if let Some(g) = &data.glaciers {
        // Glacier parameters follow the land-cover levels.
        let start = after_karst + n_landcover;
        let v = &x[start..start + g.bounds().len()];
        model = g.attach(model, data, v, glacier_snow.as_ref());
    }
    let mut out = data.extras.attach(model);
    attach_hourly(&mut out.0, data.hourly.as_ref(), &data.positions_km);
    out
}

/// Seed of the hourly rain of the game (`upstream-godot` `subdaily_game::attach`).
pub(crate) const HOURLY_SEED: u64 = 0x5EED_0018;

/// The hourly step on every unit of `model` with `cascade` (the game's GPU path), without the
/// hours of the peaks (only the water balance of the day counts in a calibration);
/// `positions_km` the units' centroids for the storm field of the cascade.
pub(crate) fn attach_hourly(
    model: &mut basin::Basin,
    cascade: Option<&upstream_sim::rain_cascade::CascadeParams>,
    positions_km: &[(f64, f64)],
) {
    if let Some(c) = cascade {
        let n = model.river.reaches.len();
        let mut layer = upstream_sim::subdaily::SubdailyLayer::new(
            c.clone(),
            vec![true; n],
            vec![1.0; n],
            HOURLY_SEED,
        );
        layer.streams = upstream_sim::subdaily::network_streams(c, &model.river.reaches);
        layer.set_positions(positions_km.to_vec());
        layer.record_hours = false;
        model.subdaily = Some(layer);
    }
}

fn simulate_basin(
    data: &BasinData,
    x: &[f64],
    groundwater: bool,
    karst_share: Option<&[f64]>,
    snow: Option<&snow::SnowParams>,
    days: usize,
) -> Vec<f64> {
    let (mut model, mut driver) = build_basin_driven(data, x, groundwater, karst_share, snow);
    (0..days)
        .map(|d| {
            driver.before_day(&mut model, d);
            landcover_cmd::apply_year(&mut model, data, d);
            // Rule curves, land cover and glacier years follow the calendar, leap days included.
            glacier_cmd::set_date(&mut model, &data.dates[d]);
            if model.glaciers.is_some() {
                glacier_cmd::prepare_block(&mut model, data, d, days);
            }
            if !data.weather.is_empty() {
                model
                    .step_weather(&data.forcing[d], Some(&data.weather[d]))
                    .outflow[data.outlet]
            } else {
                model.step(&data.forcing[d]).outflow[data.outlet]
            }
        })
        .collect()
}

/// Writes the basin-mean daily water balance terms (mm) to `path` for diagnosis: stored
/// snow, rain, snowfall (after correction), melt and evapotranspiration.
fn write_water_series(
    data: &BasinData,
    x: &[f64],
    groundwater: bool,
    karst_share: Option<&[f64]>,
    snow: Option<&snow::SnowParams>,
    path: &str,
) -> Result<(), String> {
    let (mut model, mut driver) = build_basin_driven(data, x, groundwater, karst_share, snow);
    let mut out = String::from("date,snow,rain,snowfall,melt,et,runoff,frozen\n");
    for (k, date) in data.dates.iter().enumerate() {
        driver.before_day(&mut model, k);
        glacier_cmd::set_date(&mut model, date);
        landcover_cmd::apply_year(&mut model, data, k);
        let d = model.step_weather(&data.forcing[k], data.weather.get(k).map(Vec::as_slice));
        out.push_str(&format!(
            "{date},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.4}\n",
            d.snow,
            d.rain,
            d.snowfall,
            d.melt,
            d.evapotranspiration,
            d.runoff,
            // Unit-mean frozen fraction (0 when the routine is off).
            d.frozen_fraction.iter().sum::<f64>() / d.frozen_fraction.len().max(1) as f64
        ));
    }
    fs::write(path, out).map_err(|e| e.to_string())
}

/// Writes the daily frost state of every unit for `upstream-cli frost validate era5`: the file
/// `PREFIX.json` (dates, number of units) and `PREFIX.bin` (float32, day-major, then the variables
/// air temperature in degrees C, snow water equivalent in mm, frost index in degrees C days and
/// frozen fraction, then the unit). With the frozen-ground routine off the index is computed
/// diagnostically and the hydrology is the one without the routine.
fn write_frost_units(
    data: &BasinData,
    x: &[f64],
    groundwater: bool,
    karst_share: Option<&[f64]>,
    snow: Option<&snow::SnowParams>,
    prefix: &str,
) -> Result<(), String> {
    let (mut model, mut driver) = build_basin_driven(data, x, groundwater, karst_share, snow);
    if model.params.land.frost.is_none() {
        model = model.with_frost_diagnostic(data.frost_params.clone());
    }
    let units = model.columns.len();
    let mut bytes: Vec<u8> = Vec::with_capacity(data.dates.len() * 4 * units * 4);
    for k in 0..data.dates.len() {
        driver.before_day(&mut model, k);
        glacier_cmd::set_date(&mut model, &data.dates[k]);
        landcover_cmd::apply_year(&mut model, data, k);
        let d = model.step_weather(&data.forcing[k], data.weather.get(k).map(Vec::as_slice));
        let temperature = data.forcing[k].iter().map(|f| f.temperature as f32);
        let swe = model.columns.iter().map(|c| c.snow as f32);
        let index = d.frost_index.iter().map(|&v| v as f32);
        let fraction = d.frozen_fraction.iter().map(|&v| v as f32);
        for value in temperature.chain(swe).chain(index).chain(fraction) {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    fs::write(format!("{prefix}.bin"), bytes).map_err(|e| e.to_string())?;
    let header = serde_json::json!({
        "units": units,
        "variables": ["temperature_c", "swe_mm", "frost_index_cdays", "frozen_fraction"],
        "dates": data.dates,
    });
    fs::write(format!("{prefix}.json"), header.to_string()).map_err(|e| e.to_string())
}

/// Snow model selected with `--snow` (default: the land column's degree-day routine).
fn snow_model(options: &Options) -> Result<Option<snow::SnowParams>, String> {
    let melt = match options.0.get("snow").map(String::as_str) {
        None | Some("degree-day") => return Ok(None),
        Some("degree-day-layer") => snow::MeltModel::DegreeDay {
            factor: 0.0,
            t_melt: 0.0,
        },
        Some("hock") => snow::MeltModel::hock_published_snow(),
        Some("pellicciotti") => snow::MeltModel::pellicciotti_published(),
        Some("energy") => snow::MeltModel::EnergyBalance,
        Some(other) => return Err(format!("unknown --snow {other:?}")),
    };
    let defaults = snow::SnowParams::default();
    Ok(Some(snow::SnowParams {
        melt,
        holding: options.get("snow-holding", defaults.holding)?,
        refreeze_factor: options.get("snow-refreeze", defaults.refreeze_factor)?,
        ..defaults
    }))
}

/// Daily karst spring discharge (mm over the karst area) of the given units.
fn spring_series(
    data: &BasinData,
    x: &[f64],
    karst_share: &[f64],
    snow: Option<&snow::SnowParams>,
    units: &[usize],
) -> Vec<Vec<f64>> {
    let (mut model, mut driver) = build_basin_driven(data, x, true, Some(karst_share), snow);
    let mut out = vec![Vec::with_capacity(data.forcing.len()); units.len()];
    for (k, day) in data.forcing.iter().enumerate() {
        driver.before_day(&mut model, k);
        glacier_cmd::set_date(&mut model, &data.dates[k]);
        let d = model.step_weather(day, data.weather.get(k).map(Vec::as_slice));
        for (series, &u) in out.iter_mut().zip(units) {
            series.push(d.spring_mm[u]);
        }
    }
    out
}

/// Compares simulated karst outflow with observed spring discharge. Both series are
/// divided by their mean over the common days, because the spring's catchment area is
/// unknown; the implied area follows from the two means.
fn compare_springs(
    data: &BasinData,
    x: &[f64],
    karst_share: &[f64],
    snow: Option<&snow::SnowParams>,
    springs_file: &str,
) -> Result<(), String> {
    let cols = data.grid_cols;
    let rows = read_csv(springs_file)?;
    let mut units = Vec::new();
    for row in &rows {
        let (r, c) = (field(row, "row")? as usize, field(row, "col")? as usize);
        let unit = data.labels[r * cols + c];
        if unit == usize::MAX {
            return Err(format!("spring {} lies outside the catchment", row["name"]));
        }
        units.push(unit);
    }
    let simulated = spring_series(data, x, karst_share, snow, &units);
    for ((row, unit), sim) in rows.iter().zip(&units).zip(&simulated) {
        let observed: BTreeMap<String, f64> = read_csv(&row["csv"])?
            .iter()
            .map(|r| Ok((r["date"].clone(), field(r, "value")?)))
            .collect::<Result<_, String>>()?;
        let pairs: Vec<(f64, f64)> = data
            .dates
            .iter()
            .zip(sim)
            .filter_map(|(d, &s)| observed.get(d).map(|&o| (s, o)))
            .collect();
        let mean_s = pairs.iter().map(|p| p.0).sum::<f64>() / pairs.len() as f64;
        let mean_o = pairs.iter().map(|p| p.1).sum::<f64>() / pairs.len() as f64;
        let s: Vec<f64> = pairs.iter().map(|p| p.0 / mean_s).collect();
        let o: Vec<f64> = pairs.iter().map(|p| p.1 / mean_o).collect();
        // Observed in l/s, simulated in mm/day: area = Q / q.
        let area_km2 = mean_o / 1000.0 * 86_400.0 / (mean_s / 1000.0) / 1e6;
        println!(
            "spring {} (unit {unit}, karst share {:.2}): {} days, normalised {}; implied catchment {area_km2:.1} km2",
            row["name"],
            karst_share[*unit],
            pairs.len(),
            scores(&s, &o)
        );
    }
    Ok(())
}

/// Builds a water system from a demand table (`upstream-cli demand`): one demand node per
/// unit, supplied from the unit's karst springs (if any), then its aquifer cell, then its
/// river reach; wastewater returns to the unit's reach. Consumptive fractions of the
/// non-household sectors come from the region's water-use table.
fn water_system_from_demand(
    path: &str,
    water_use_toml: &str,
    units: usize,
    karst_share: Option<&[f64]>,
) -> Result<basin::WaterSystem, String> {
    use upstream_sim::water_use::allocate::{
        EnvFlow, Law, Link, Model, Node, NodeDemand, Sector, Source, SourceKind,
    };
    let table: toml::Value =
        toml::from_str(&fs::read_to_string(water_use_toml).map_err(|e| e.to_string())?)
            .map_err(|e| format!("{water_use_toml}: {e}"))?;
    let fraction = |section: &str, default: f64| {
        table
            .get(section)
            .and_then(|t| t.get("consumptive_fraction"))
            .and_then(|t| t.get("value"))
            .and_then(toml::Value::as_float)
            .unwrap_or(default)
    };
    let commercial = fraction("commercial", 0.1);
    let livestock = fraction("livestock", 1.0);
    let big = 1.0e9;
    let mut sources = Vec::new();
    let mut nodes = Vec::new();
    for row in read_csv(path)? {
        let u = field(&row, "unit")? as usize;
        if u >= units {
            return Err(format!("{path}: unit {u} outside the network"));
        }
        let get = |k: &str| field(&row, k).unwrap_or(0.0);
        let mut links = Vec::new();
        let mut add = |kind| {
            sources.push(Source {
                kind,
                available_m3d: 0.0,
                capacity_m3d: big,
                reserved_m3d: 0.0,
                mean_flow_m3d: 0.0,
            });
            links.push(Link {
                source: sources.len() - 1,
                max_m3d: big,
            });
        };
        if karst_share.is_some_and(|k| k[u] > 0.0) {
            add(SourceKind::Spring(u));
        }
        add(SourceKind::Aquifer { cell: u });
        add(SourceKind::River { reach: u });
        let demand = |sector, m3d: f64, consumptive: f64, public| NodeDemand {
            sector,
            demand_m3d: m3d.max(0.0),
            consumptive_fraction: consumptive,
            public,
            permit_m3d: None,
            seniority: 0,
        };
        let public_total = get("household_public_m3d")
            + get("service_m3d")
            + get("industry_public_m3d")
            + get("agriculture_public_m3d");
        let mut node = Node::new(
            vec![
                demand(
                    Sector::Household,
                    get("household_public_m3d"),
                    get("household_consumptive_fraction"),
                    true,
                ),
                demand(
                    Sector::Household,
                    get("household_self_supply_m3d"),
                    get("household_consumptive_fraction"),
                    false,
                ),
                demand(
                    Sector::Industry,
                    get("service_m3d") + get("industry_public_m3d"),
                    commercial,
                    true,
                ),
                demand(
                    Sector::Agriculture,
                    get("agriculture_public_m3d"),
                    commercial,
                    true,
                ),
                demand(
                    Sector::Industry,
                    get("industry_self_supplied_m3d"),
                    commercial,
                    false,
                ),
                demand(Sector::Livestock, get("livestock_m3d"), livestock, false),
            ],
            links,
        );
        if public_total > 0.0 {
            node.network_loss_fraction = (get("network_loss_m3d")
                / (public_total + get("network_loss_m3d")))
            .clamp(0.0, 0.9);
        }
        node.return_reach = Some(u);
        nodes.push(node);
    }
    let law = Law {
        model: Model::Proportional,
        enforce_permits: false,
        env_flow: EnvFlow::Off,
    };
    Ok(basin::WaterSystem::new(sources, nodes, law))
}

/// Mean annual minimum of the 7-day mean flow (MAM7), a standard low-flow index (e.g. WMO
/// 2008, Manual on Low-flow Estimation and Prediction, Operational Hydrology Report 50),
/// of simulated and observed flow over the days in `range` (years from `dates`).
fn mam7(dates: &[String], sim: &[f64], obs: &[f64], range: std::ops::Range<usize>) -> (f64, f64) {
    let mut by_year: BTreeMap<i32, (f64, f64)> = BTreeMap::new();
    for (end, date) in dates
        .iter()
        .enumerate()
        .take(range.end)
        .skip(range.start + 6)
    {
        let window = end - 6..end + 1;
        let (s, o): (Vec<f64>, Vec<f64>) = window.map(|k| (sim[k], obs[k])).unzip();
        if o.iter().any(|v| !v.is_finite()) {
            continue;
        }
        let (ms, mo) = (s.iter().sum::<f64>() / 7.0, o.iter().sum::<f64>() / 7.0);
        let e = by_year
            .entry(year_of(date))
            .or_insert((f64::INFINITY, f64::INFINITY));
        e.0 = e.0.min(ms);
        e.1 = e.1.min(mo);
    }
    let n = by_year.len().max(1) as f64;
    (
        by_year.values().map(|v| v.0).sum::<f64>() / n,
        by_year.values().map(|v| v.1).sum::<f64>() / n,
    )
}

/// Number of discharge terms an objective averages; the glacier balance term of the `-balance`
/// suffixes joins them with the same weight (`kge-logkge-mam7-peak` and `-balance-var`: one
/// fifth). `balance` alone has none.
pub(crate) fn objective_terms(base: &str) -> f64 {
    match base {
        "kge-logkge" => 2.0,
        "kge-logkge-mam7" => 3.0,
        "kge-logkge-mam7-peak" => 4.0,
        "balance" => 0.0,
        _ => 1.0,
    }
}

/// Flood term of the objectives with `-peak`: `1 - |ln(sim / obs)|` of the mean annual maxima,
/// at least -1.
pub(crate) fn peak_term(sim: f64, obs: f64) -> f64 {
    if sim > 0.0 && obs > 0.0 {
        (1.0 - (sim / obs).ln().abs()).max(-1.0)
    } else {
        -1.0
    }
}

/// Mean annual maximum daily flow of simulated and observed series over `range`; years with
/// a missing observation are skipped (flood-peak bias is `sim / obs - 1`).
pub(crate) fn annual_maxima(
    dates: &[String],
    sim: &[f64],
    obs: &[f64],
    range: std::ops::Range<usize>,
) -> (f64, f64) {
    let mut by_year: BTreeMap<i32, (f64, f64, bool)> = BTreeMap::new();
    for k in range {
        let e = by_year
            .entry(year_of(&dates[k]))
            .or_insert((0.0, 0.0, true));
        if !obs[k].is_finite() {
            e.2 = false;
        } else {
            e.0 = e.0.max(sim[k]);
            e.1 = e.1.max(obs[k]);
        }
    }
    let years: Vec<_> = by_year.values().filter(|v| v.2).collect();
    let n = years.len().max(1) as f64;
    (
        years.iter().map(|v| v.0).sum::<f64>() / n,
        years.iter().map(|v| v.1).sum::<f64>() / n,
    )
}

fn read_named_values(path: &str) -> Result<BTreeMap<String, f64>, String> {
    fs::read_to_string(path)
        .map_err(|e| format!("cannot read {path}: {e}"))?
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| {
            Ok((
                k.trim().to_string(),
                v.trim().parse::<f64>().map_err(|e| format!("{k}: {e}"))?,
            ))
        })
        .collect()
}

/// The layered soil named in a parameter file (`soil_layers = 1` and its calibrated values), or
/// `None` for the single soil store.
pub(crate) fn soil_layers_of(path: &str) -> Result<Option<soil::SoilLayers>, String> {
    let given = read_named_values(path)?;
    Ok(soil::SoilLayers::from_named(|n| given.get(n).copied()))
}

/// For a run built by [`build_basin`] from a parameter file without land-cover levels or glacier
/// parameters: sets the layered soil of the file (if any) on `data` and appends its calibrated
/// values to the vector `x`, where [`decode_run`] reads them.
pub(crate) fn attach_soil_layers(
    data: &mut BasinData,
    x: &mut Vec<f64>,
    path: &str,
) -> Result<(), String> {
    if let Some(layers) = soil_layers_of(path)? {
        x.extend(layers.calibrated());
        data.soil_layers = Some(layers);
    }
    Ok(())
}

/// Karst share per unit (0 to 1) from a lithology raster on the label grid (`prefix`, classes in
/// its header) and the region's karst table.
fn karst_share_per_unit(
    labels: &[usize],
    units: usize,
    prefix: &str,
    table_path: &str,
) -> Result<Vec<f64>, String> {
    let raw = RawGrid::read(prefix)?;
    if raw.bytes.len() != labels.len() {
        return Err("lithology raster does not match the unit label grid".into());
    }
    let table =
        karst::KarstShareTable::parse(&fs::read_to_string(table_path).map_err(|e| e.to_string())?)?;
    let classes = raw.header["classes"]
        .as_object()
        .ok_or("lithology header has no classes")?;
    let mut value = vec![0.0; 255];
    for (k, name) in classes {
        let i: usize = k.parse().map_err(|_| "bad class index")?;
        value[i] = table.share(name.as_str().unwrap_or(""));
    }
    Ok(forcing::unit_class_mean(labels, &raw.bytes, &value, units))
}

/// Share of every unit's mapped cells in the lithology classes of the region's percolation table
/// and their share-weighted percolation capacity (mm/day): the inputs of
/// `land::blended_percolation`.
pub(crate) fn percolation_per_unit(
    labels: &[usize],
    units: usize,
    prefix: &str,
    table_path: &str,
) -> Result<(Vec<f64>, Vec<f64>), String> {
    let raw = RawGrid::read(prefix)?;
    if raw.bytes.len() != labels.len() {
        return Err("lithology raster does not match the unit label grid".into());
    }
    let table = upstream_sim::land::PercolationTable::parse(
        &fs::read_to_string(table_path).map_err(|e| format!("{table_path}: {e}"))?,
    )?;
    let classes = raw.header["classes"]
        .as_object()
        .ok_or("lithology header has no classes")?;
    // Every mapped class counts in the denominator (0 where not listed); 255 stays unmapped.
    let (mut listed, mut value) = (vec![0.0; 255], vec![0.0; 255]);
    for (k, name) in classes {
        let i: usize = k.parse().map_err(|_| "bad class index")?;
        if let (true, Some(p)) = (i < 255, table.get(name.as_str().unwrap_or(""))) {
            listed[i] = 1.0;
            value[i] = p;
        }
    }
    Ok((
        forcing::unit_class_mean(labels, &raw.bytes, &listed, units),
        forcing::unit_class_mean(labels, &raw.bytes, &value, units),
    ))
}

/// Aquifer conductivity and specific-yield pattern per unit from a lithology raster on the label
/// grid and the region's aquifer table (class means; unknown classes take the `default` row).
fn aquifer_pattern_per_unit(
    labels: &[usize],
    units: usize,
    prefix: &str,
    table_path: &str,
) -> Result<basin::AquiferPattern, String> {
    let (class, log_k, sy, ranges) = aquifer_class_values(prefix, table_path)?;
    if class.len() != labels.len() {
        return Err("lithology raster does not match the unit label grid".into());
    }
    // Units without any mapped cell (abroad) get NaN: they take their set's calibrated values.
    let mut mapped = vec![false; units];
    for (&u, &c) in labels.iter().zip(&class) {
        if u < units && usize::from(c) < log_k.len() {
            mapped[u] = true;
        }
    }
    let unmapped = |v: Vec<f64>| -> Vec<f64> {
        v.into_iter()
            .zip(&mapped)
            .map(|(x, &m)| if m { x } else { f64::NAN })
            .collect()
    };
    let ranges = ranges.map(|r| {
        let (lo, hi) = (
            unmapped(forcing::unit_class_mean(labels, &class, &r.0, units)),
            unmapped(forcing::unit_class_mean(labels, &class, &r.1, units)),
        );
        lo.into_iter().zip(hi).collect()
    });
    Ok(basin::AquiferPattern {
        log10_conductivity_ms: unmapped(forcing::unit_class_mean(labels, &class, &log_k, units)),
        porosity: unmapped(forcing::unit_class_mean(labels, &class, &sy, units)),
        specific_yield_range: ranges,
    })
}

/// The lithology raster (class per fine cell, 255 unmapped), the log10 conductivity (m/s) and
/// specific yield of every class, and the lowest and highest specific yield of every class (`None`
/// when the table has no range columns).
type ClassValues = (Vec<u8>, Vec<f64>, Vec<f64>, Option<ClassRanges>);

/// Lowest and highest specific yield of every class index.
pub(crate) type ClassRanges = (Vec<f64>, Vec<f64>);

/// The specific-yield range of every class index of a lithology header's `classes` from the
/// region's aquifer table (the `default` row for classes it does not list); `None` when the table
/// has no range columns.
pub(crate) fn class_specific_yield_ranges(
    table: &groundwater::AquiferClassTable,
    classes: &serde_json::Map<String, serde_json::Value>,
) -> Result<Option<ClassRanges>, String> {
    let Some(default) = table.specific_yield_range("default") else {
        return Ok(None);
    };
    let (mut lo, mut hi) = (vec![default.0; 255], vec![default.1; 255]);
    for (k, name) in classes {
        let i: usize = k.parse().map_err(|_| "bad class index")?;
        let (a, b) = table
            .specific_yield_range(name.as_str().unwrap_or(""))
            .unwrap_or(default);
        lo[i] = a;
        hi[i] = b;
    }
    Ok(Some((lo, hi)))
}

/// Per unit, the mean of the class ranges over its cells (`forcing::unit_class_mean`).
pub(crate) fn unit_specific_yield_ranges(
    labels: &[usize],
    class: &[u8],
    ranges: &ClassRanges,
    units: usize,
) -> Vec<(f64, f64)> {
    forcing::unit_class_mean(labels, class, &ranges.0, units)
        .into_iter()
        .zip(forcing::unit_class_mean(labels, class, &ranges.1, units))
        .collect()
}

/// The lithology raster (`prefix`, class per fine cell, 255 unmapped), the log10 conductivity
/// (m/s), specific yield and specific-yield range of every class from the region's aquifer table
/// (the `default` row for classes it does not list).
fn aquifer_class_values(prefix: &str, table_path: &str) -> Result<ClassValues, String> {
    let raw = RawGrid::read(prefix)?;
    let table = groundwater::AquiferClassTable::parse(
        &fs::read_to_string(table_path).map_err(|e| e.to_string())?,
    )?;
    let classes = raw.header["classes"]
        .as_object()
        .ok_or("lithology header has no classes")?;
    let default = table
        .get("default")
        .ok_or("aquifer table needs a default row")?;
    let (mut log_k, mut sy) = (vec![default.0; 255], vec![default.1; 255]);
    for (k, name) in classes {
        let i: usize = k.parse().map_err(|_| "bad class index")?;
        let (lk, y) = table.get(name.as_str().unwrap_or("")).unwrap_or(default);
        log_k[i] = lk;
        sy[i] = y;
    }
    let ranges = class_specific_yield_ranges(&table, classes)?;
    Ok((raw.bytes, log_k, sy, ranges))
}

/// Spatial inputs of the distributed model from the options: the karst share per unit
/// (`--lithology` with `--karst-table`, returned) and the aquifer pattern (`--aquifer-raster`
/// or `--aquifer-table`, stored in `data`).
fn spatial_inputs(
    options: &Options,
    data: &mut BasinData,
    groundwater: bool,
) -> Result<Option<Vec<f64>>, String> {
    // Karst share per unit from a lithology raster (same grid as the unit labels) and the
    // region's class table.
    let karst_share: Option<Vec<f64>> =
        match (options.0.get("lithology"), options.0.get("karst-table")) {
            (Some(prefix), Some(table_path)) => {
                if !groundwater {
                    return Err("karst needs --groundwater 1".into());
                }
                let share =
                    karst_share_per_unit(&data.labels, data.reaches.len(), prefix, table_path)?;
                let mean = share
                    .iter()
                    .zip(&data.reaches)
                    .map(|(s, r)| s * r.area_km2)
                    .sum::<f64>()
                    / data.reaches.iter().map(|r| r.area_km2).sum::<f64>();
                println!("karst share: {:.1} % of the area", mean * 100.0);
                Some(share)
            }
            (None, None) => None,
            _ => return Err("--lithology and --karst-table go together".into()),
        };
    // Aquifer properties from permeability and porosity rasters (e.g. GLHYMPS, written by
    // pipeline/rasterize_glhymps.py as <prefix>_logk.bin and <prefix>_porosity.bin on the label
    // grid): conductivity per cell from permeability at 10 degrees C, averaged per unit in log
    // space; porosity averaged per unit and used as the specific-yield pattern.
    if let Some(prefix) = options.0.get("aquifer-raster") {
        if options.0.contains_key("aquifer-table") {
            return Err("use either --aquifer-raster or --aquifer-table".into());
        }
        let log_k_perm = read_f32(&format!("{prefix}_logk.bin"))?;
        let porosity = read_f32(&format!("{prefix}_porosity.bin"))?;
        if log_k_perm.len() != data.labels.len() || porosity.len() != data.labels.len() {
            return Err("aquifer rasters do not match the label grid".into());
        }
        let log_k: Vec<f32> = log_k_perm
            .iter()
            .map(|&l| {
                if l.is_finite() {
                    groundwater::conductivity_from_permeability(10f64.powf(f64::from(l)), 10.0)
                        .log10() as f32
                } else {
                    f32::NAN
                }
            })
            .collect();
        let n = data.reaches.len();
        let mut pattern = basin::AquiferPattern {
            log10_conductivity_ms: forcing::unit_mean(&data.labels, &log_k, n),
            porosity: forcing::unit_mean(&data.labels, &porosity, n),
            specific_yield_range: None,
        };
        // Units without coverage take the basin mean.
        for v in [&mut pattern.log10_conductivity_ms, &mut pattern.porosity] {
            let valid: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
            let mean = valid.iter().sum::<f64>() / valid.len().max(1) as f64;
            for x in v.iter_mut().filter(|x| !x.is_finite()) {
                *x = mean;
            }
        }
        for p in &mut pattern.porosity {
            *p = p.max(0.005);
        }
        let (lo, hi) = pattern
            .log10_conductivity_ms
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        println!("aquifer pattern from rasters: log10 K {lo:.2} to {hi:.2} across units");
        data.aquifer_pattern = Some(pattern);
    }
    if let Some(table_path) = options.0.get("aquifer-table") {
        let prefix = options
            .0
            .get("lithology")
            .ok_or("--aquifer-table needs --lithology")?;
        let pattern =
            aquifer_pattern_per_unit(&data.labels, data.reaches.len(), prefix, table_path)?;
        let (lo, hi) = pattern
            .log10_conductivity_ms
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        println!("aquifer pattern: log10 K {lo:.2} to {hi:.2} across units");
        data.aquifer_pattern = Some(pattern);
    }
    Ok(karst_share)
}

fn run_basin(units_dir: &str, rest: &[String]) -> Result<(), String> {
    let [spartacus, discharge, lat, options @ ..] = rest else {
        return Err("basin needs <spartacus_dir> <discharge.csv> <latitude_deg>".into());
    };
    let latitude: f64 = lat.parse().map_err(|_| format!("bad latitude {lat:?}"))?;
    let options = Options::parse(options)?;
    let groundwater = options.get("groundwater", 0u8)? == 1;
    let glacier_aquifer_share: f64 = options.get("glacier-aquifer-share", 0.0)?;
    if !(0.0..=1.0).contains(&glacier_aquifer_share) {
        return Err("--glacier-aquifer-share must lie in 0..1".into());
    }
    let karst_spring_aquifer_share: f64 = options.get("karst-spring-aquifer-share", 0.0)?;
    if !(0.0..=1.0).contains(&karst_spring_aquifer_share) {
        return Err("--karst-spring-aquifer-share must lie in 0..1".into());
    }
    let wetland_bottom_conductivity_ms: f64 = options.get("wetland-bottom-conductivity-ms", 0.0)?;
    let wetland_bottom_thickness_m: f64 = options.get("wetland-bottom-thickness-m", 1.0)?;
    if wetland_bottom_conductivity_ms < 0.0 || wetland_bottom_thickness_m <= 0.0 {
        return Err("wetland bottom conductivity must be >= 0 and thickness > 0".into());
    }
    let started = std::time::Instant::now();
    let snow = snow_model(&options)?;
    let glaciers = glacier_cmd::GlacierSetup::from_options(&options)?;
    let load = LoadOptions {
        hargreaves: match options.0.get("pet").map(String::as_str) {
            None | Some("pm") => false,
            Some("hargreaves") => true,
            Some(other) => return Err(format!("unknown --pet {other:?}")),
        },
        from_year: options.get("from-year", 0)?,
    };
    let mut data = load_basin_with(
        units_dir,
        spartacus,
        discharge,
        latitude,
        options.0.get("latitude-raster").map(String::as_str),
        snow.is_some() || glaciers.as_ref().is_some_and(|g| g.radiation()),
        &load,
    )?;
    if data.weather.is_empty()
        && (snow.is_some() || glaciers.as_ref().is_some_and(|g| g.radiation()))
    {
        return Err(
            "--snow and the radiation glacier model need a forcing package (upstream-cli forcing)"
                .into(),
        );
    }
    data.glaciers = glaciers;
    data.glacier_aquifer_share = glacier_aquifer_share;
    data.karst_spring_aquifer_share = karst_spring_aquifer_share;
    data.wetland_bottom_conductivity_ms = wetland_bottom_conductivity_ms;
    data.wetland_bottom_thickness_m = wetland_bottom_thickness_m;
    data.extras = waterbodies_cmd::Extras::load(&options, &data.dates)?;
    let karst_share = spatial_inputs(&options, &mut data, groundwater)?;
    println!(
        "{} units, {} links, {} days, inputs prepared in {:.1} s; groundwater model: {}",
        data.reaches.len(),
        data.links.len(),
        data.dates.len(),
        started.elapsed().as_secs_f64(),
        if groundwater { "aquifer" } else { "lower zone" }
    );

    // Start vector: parameter file values where present, else defaults.
    let given = match options.0.get("params") {
        Some(path) => read_named_values(path)?,
        None => BTreeMap::new(),
    };
    // The hourly step on every unit (not calibrated): `--hourly CASCADE_TOML`.
    if let Some(path) = options.0.get("hourly") {
        let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        data.hourly = Some(upstream_sim::rain_cascade::CascadeParams::from_toml(&text)?);
    }
    // The frozen-ground switch (not calibrated): `--soil-frost 1`, or `soil_frost = 1` in the file.
    data.soil_frost = options.get::<u8>(
        "soil-frost",
        u8::from(given.get("soil_frost").is_some_and(|&v| v > 0.5)),
    )? != 0;
    // Frozen band (degrees C days): `--frost-thresholds LO,HI` or `soil_frost_band_lo` and
    // `soil_frost_band_hi` in the parameter file; default 56 / 83.
    if let (Some(&lo), Some(&hi)) = (
        given.get("soil_frost_band_lo"),
        given.get("soil_frost_band_hi"),
    ) {
        data.frost_params.thawed_below = lo;
        data.frost_params.frozen_above = hi;
    }
    // The layered soil (`--soil-layers 1`, or `soil_layers = 1` in the file); its calibrated
    // values join the vector after the glacier parameters.
    if options.get::<u8>(
        "soil-layers",
        u8::from(given.get(soil::SWITCH).is_some_and(|&v| v > 0.5)),
    )? != 0
    {
        data.soil_layers = Some(soil::SoilLayers {
            // Fixed share of saturation excess (`--saturation-share`, or the parameter file).
            saturation_runoff_share: options.get(
                "saturation-share",
                given.get(soil::SATURATION_SHARE).copied().unwrap_or(0.0),
            )?,
            ..soil::SoilLayers::default()
        });
    }
    // Velocity growing with the upstream area above a reference (`--velocity-reference-km2`, or
    // `velocity_reference_km2` in the parameter file; docs/modules/country.md, 1.3).
    data.velocity_reference_km2 = match options.0.get("velocity-reference-km2") {
        Some(v) => Some(
            v.parse()
                .map_err(|_| format!("bad --velocity-reference-km2 {v:?}"))?,
        ),
        None => given.get("velocity_reference_km2").copied(),
    };
    // Channel routing (`--channel-routing-km2 A`, or `channel_routing_km2` in the file) and the
    // local stores (`--local-store 1`, or `local_store = 1`).
    data.channel_routing_km2 = Some(options.get(
        "channel-routing-km2",
        given.get("channel_routing_km2").copied().unwrap_or(0.0),
    )?)
    .filter(|&a| a > 0.0);
    data.local_store = options.get::<u8>(
        "local-store",
        u8::from(given.get("local_store").is_some_and(|&v| v > 0.5)),
    )? != 0;
    if let Some(text) = options.0.get("frost-thresholds") {
        let (lo, hi) = text
            .split_once(',')
            .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
            .ok_or("--frost-thresholds expects LO,HI")?;
        data.frost_params.thawed_below = lo;
        data.frost_params.frozen_above = hi;
    }
    let mut defaults = land::Params::default().to_vec();
    let mut names: Vec<(&str, f64, f64)> = land::PARAM_BOUNDS.to_vec();
    names.push(("velocity_ms", 0.1, 3.0));
    defaults.push(1.0);
    if groundwater {
        names.extend(AQUIFER_BOUNDS);
        defaults.extend([-5.0, 0.05, 30.0, 60.0]);
    }
    if karst_share.is_some() {
        names.extend(karst::KARST_BOUNDS);
        defaults.extend(karst::KarstParams::default().to_vec());
    } else if snow
        .as_ref()
        .is_some_and(|sp| !snow_bounds(&sp.melt).is_empty())
    {
        return Err("calibrating snow melt factors needs the karst block (--lithology)".into());
    }
    // CO2 effect on reference evapotranspiration without the land-cover layer (co2_pet.rs).
    if options.0.contains_key("landcover-shares")
        && options.0.keys().any(|k| k.starts_with("pet-co2"))
    {
        return Err("--pet-co2 is for runs without land cover; use --co2 and --co2-ppm".into());
    }
    co2_pet::apply(&mut data, spartacus, &options)?;
    // Land cover: the shares and the two calibrated levels (see landcover_cmd.rs).
    data.landcover = landcover_cmd::prepare(
        &options,
        &data,
        spartacus,
        options.years("cal", (1963, 1992))?,
    )?;
    // With land cover, results go to --landcover-out (a new folder), never over existing files.
    let out_dir = match (&data.landcover, options.0.get("landcover-out")) {
        (Some(_), Some(dir)) => {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            dir.clone()
        }
        _ => units_dir.to_string(),
    };
    for (name, lo, hi, start) in landcover_cmd::parameters(&data.landcover) {
        names.push((name, lo, hi));
        defaults.push(start);
    }
    if let Some(g) = &data.glaciers {
        for (name, lo, hi, start) in g.bounds() {
            names.push((name, lo, hi));
            defaults.push(start);
        }
    }
    if let Some(layers) = &data.soil_layers {
        names.extend(soil::LAYER_BOUNDS);
        defaults.extend(layers.calibrated());
    }
    if let Some(sp) = &snow {
        for (name, lo, hi, start) in snow_bounds(&sp.melt) {
            names.push((name, lo, hi));
            defaults.push(start);
        }
    }
    // The calibrated specific yield is the level at the catchment's mean of the map pattern;
    // it is searched within the mean of the published ranges of the catchment's lithology, and
    // every unit is held within the range of its own (docs/modules/groundwater.md, 1.2).
    if let Some(range) = data.aquifer_pattern.as_ref().and_then(|p| {
        let area: Vec<f64> = data.reaches.iter().map(|r| r.area_km2).collect();
        p.mean_specific_yield_range(&area, |_| true)
    }) {
        set_bounds(&mut names, "specific_yield", range);
        println!(
            "specific yield within {:.4} to {:.4} (mean range of the lithology)",
            range.0, range.1
        );
    }
    let mut x: Vec<f64> = names
        .iter()
        .zip(&defaults)
        .map(|(&(name, _, _), &d)| given.get(name).copied().unwrap_or(d))
        .collect();

    let (cal0, cal1) = options.years("cal", (1963, 1992))?;
    let (val0, val1) = options.years("val", (1993, 2023))?;
    let cal = period_of(&data.dates, cal0, cal1);
    let val = period_of(&data.dates, val0, val1);

    let evaluations: usize = options.get("calibrate", 0)?;
    let mut balance_target = glacier_cmd::BalanceTarget::from_options(&options)?;
    // Objective: daily KGE, or the mean of KGE on flows and on log flows, which weights
    // low flows as much as floods (as in, e.g., Garcia et al. 2017, Hydrological Sciences
    // Journal 62, 1149-1166, for low-flow-oriented calibration).
    let objective_name = options
        .0
        .get("objective")
        .map_or("kge", String::as_str)
        .to_string();
    // A suffix `-balance` adds the glacier mass balance term (needs --glaciers and
    // --glacier-balance); the base name selects the discharge terms.
    // `-balance-var` adds the variability ratio of the balance series; `--balance-years Y0-Y1`
    // sets the years of the balance term (default: the calibration years).
    // `-balance-trend` adds to it the change of the mean balance between the halves of the years.
    let (objective_base, with_balance, balance_variability, balance_change) = match objective_name
        .strip_suffix("-balance-trend")
    {
        Some(base) => (base.to_string(), true, true, true),
        None => match objective_name.strip_suffix("-balance-var") {
            Some(base) => (base.to_string(), true, true, false),
            None => match objective_name.strip_suffix("-balance") {
                Some(base) => (base.to_string(), true, false, false),
                // `balance` and `balance-var` alone: the glacier term without discharge, to
                // separate the glacier physics from the basin calibration.
                None if objective_name == "balance" => ("balance".to_string(), true, false, false),
                None if objective_name == "balance-var" => {
                    ("balance".to_string(), true, true, false)
                }
                None => (objective_name.clone(), false, false, false),
            },
        },
    };
    if let Some(t) = &mut balance_target {
        t.variability = balance_variability;
        t.change = balance_change;
    }
    let (bal0, bal1) = options.years("balance-years", (cal0, cal1))?;
    let balance_end = period_of(&data.dates, bal0, bal1).end.max(cal.end);
    if !matches!(
        objective_base.as_str(),
        "kge" | "kge-logkge" | "kge-logkge-mam7" | "kge-logkge-mam7-peak" | "balance"
    ) {
        return Err(format!("unknown --objective {objective_name:?}"));
    }
    if with_balance && (balance_target.is_none() || data.glaciers.is_none()) {
        return Err(format!(
            "--objective {objective_name} needs --glaciers and --glacier-balance"
        ));
    }
    if evaluations > 0 {
        let bounds: Vec<(f64, f64)> = names.iter().map(|&(_, lo, hi)| (lo, hi)).collect();
        let objective = |v: &[f64]| {
            let (sim, balance) = match &balance_target {
                Some(t) if data.glaciers.is_some() => t.simulate(
                    &data,
                    build_basin(&data, v, groundwater, karst_share.as_deref(), snow.as_ref()),
                    balance_end,
                ),
                _ => (
                    simulate_basin(
                        &data,
                        v,
                        groundwater,
                        karst_share.as_deref(),
                        snow.as_ref(),
                        cal.end,
                    ),
                    glacier_cmd::Balances::default(),
                ),
            };
            let (sim_c, obs_c) = (&sim[cal.clone()], &data.observed_m3s[cal.clone()]);
            let k = match objective_base.as_str() {
                "kge-logkge" => {
                    let log = |v: &[f64]| v.iter().map(|x| (x + 0.01).ln()).collect::<Vec<_>>();
                    0.5 * (metrics::kge(sim_c, obs_c).kge
                        + metrics::kge(&log(sim_c), &log(obs_c)).kge)
                }
                // Adds drought low flows: 1 - |MAM7 sim / MAM7 obs - 1|, so the
                // calibration cannot trade dry-year minima for the rest of the record.
                "kge-logkge-mam7" => {
                    let log = |v: &[f64]| v.iter().map(|x| (x + 0.01).ln()).collect::<Vec<_>>();
                    let (ms, mo) = mam7(&data.dates, &sim, &data.observed_m3s, cal.clone());
                    (metrics::kge(sim_c, obs_c).kge
                        + metrics::kge(&log(sim_c), &log(obs_c)).kge
                        + 1.0
                        - (ms / mo - 1.0).abs())
                        / 3.0
                }
                // Adds the floods: 1 - |ln(mean annual maximum sim / obs)|, so that a smooth
                // flow cannot win while the timing of the rain is uncertain.
                "kge-logkge-mam7-peak" => {
                    let log = |v: &[f64]| v.iter().map(|x| (x + 0.01).ln()).collect::<Vec<_>>();
                    let (ms, mo) = mam7(&data.dates, &sim, &data.observed_m3s, cal.clone());
                    let (fs_, fo) =
                        annual_maxima(&data.dates, &sim, &data.observed_m3s, cal.clone());
                    (metrics::kge(sim_c, obs_c).kge
                        + metrics::kge(&log(sim_c), &log(obs_c)).kge
                        + 1.0
                        - (ms / mo - 1.0).abs()
                        + peak_term(fs_, fo))
                        / 4.0
                }
                _ => metrics::kge(sim_c, obs_c).kge,
            };
            // Optional glacier balance term, averaged in like one more objective term.
            let k = match &balance_target {
                Some(t) if with_balance && data.glaciers.is_some() => {
                    let terms = objective_terms(&objective_base);
                    (k * terms + t.score(&balance, bal0, bal1)) / (terms + 1.0)
                }
                _ => k,
            };
            if k.is_finite() { k } else { f64::NEG_INFINITY }
        };
        let t = std::time::Instant::now();
        let mut rng = calibrate::Rng::new(options.get("seed", 1)?);
        let parallel = options.parallel()?;
        let result =
            calibrate::dds_parallel(objective, &bounds, &x, evaluations, 0.2, &mut rng, parallel);
        println!(
            "objective {objective_name}: {:.4} (DDS batch {}, {} threads)",
            result.best_value, parallel.batch, parallel.threads
        );
        x = result.best;
        let mut text: String = names
            .iter()
            .zip(&x)
            .map(|((name, _, _), v)| format!("{name} = {v:.4}\n"))
            .chain(data.soil_frost.then(|| "soil_frost = 1\n".to_string()))
            .chain(
                data.soil_layers
                    .as_ref()
                    .map(|l| format!("{} = 1\n{}", soil::SWITCH, l.fixed_named())),
            )
            .chain(
                data.velocity_reference_km2
                    .map(|r| format!("velocity_reference_km2 = {r}\n")),
            )
            .chain(
                data.channel_routing_km2
                    .map(|a| format!("channel_routing_km2 = {a}\n")),
            )
            .chain(data.local_store.then(|| "local_store = 1\n".to_string()))
            .chain(
                (data.soil_frost && data.frost_params != land::FrostParams::default()).then(|| {
                    format!(
                        "soil_frost_band_lo = {}\nsoil_frost_band_hi = {}\n",
                        data.frost_params.thawed_below, data.frost_params.frozen_above
                    )
                }),
            )
            .collect();
        // Structure of the glacier model the values belong to (the game rebuilds the layer
        // from this file): 1 or 0.
        if let Some(g) = &data.glaciers {
            text.push_str(&g.config.structure_lines(g.ice_albedo.is_some()));
        }
        let path = options.0.get("params-out").cloned().unwrap_or_else(|| {
            format!(
                "{out_dir}/params-basin{}{}.txt",
                match (groundwater, karst_share.is_some()) {
                    (true, true) if snow.is_some() => "-karst-snow",
                    (true, true) => "-karst",
                    (true, false) => "-gw",
                    _ => "",
                },
                if data.landcover.is_some() {
                    "-landcover"
                } else {
                    ""
                }
            )
        });
        fs::write(&path, &text).map_err(|e| e.to_string())?;
        println!(
            "{evaluations} DDS evaluations in {:.1} s; parameters in {path}:\n{text}",
            t.elapsed().as_secs_f64()
        );
        // Parameters within 2 % of their range of a bound: the search is limited by the
        // bound and the value is not identified by the data.
        for ((name, lo, hi), v) in names.iter().zip(&x) {
            let edge = 0.02 * (hi - lo);
            if *v <= lo + edge || *v >= hi - edge {
                println!("at bound: {name} = {v:.4} in [{lo}, {hi}]");
            }
        }
    }

    let t = std::time::Instant::now();
    let sim = simulate_basin(
        &data,
        &x,
        groundwater,
        karst_share.as_deref(),
        snow.as_ref(),
        data.dates.len(),
    );
    println!(
        "one run of {} years in {:.2} s",
        data.dates.len() / 365,
        t.elapsed().as_secs_f64()
    );
    println!(
        "calibration {cal0}-{cal1}: {}",
        scores(&sim[cal.clone()], &data.observed_m3s[cal.clone()])
    );
    println!(
        "validation  {val0}-{val1}: {}",
        scores(&sim[val.clone()], &data.observed_m3s[val.clone()])
    );
    // July to September: the glacier melt season and the months the glacier terms act on.
    let summer = |range: &std::ops::Range<usize>| -> (Vec<f64>, Vec<f64>) {
        range
            .clone()
            .filter(|&k| matches!(data.dates[k].get(5..7), Some("07" | "08" | "09")))
            .map(|k| (sim[k], data.observed_m3s[k]))
            .unzip()
    };
    for (name, a, b, range) in [
        ("calibration", cal0, cal1, &cal),
        ("validation", val0, val1, &val),
    ] {
        let (s, o) = summer(range);
        println!("July-September {name} {a}-{b}: {}", scores(&s, &o));
    }
    if let (Some(t), Some(_)) = (&balance_target, &data.glaciers) {
        let (_, balance) = t.simulate(
            &data,
            build_basin(
                &data,
                &x,
                groundwater,
                karst_share.as_deref(),
                snow.as_ref(),
            ),
            data.dates.len(),
        );
        for (name, a, b) in [("calibration", cal0, cal1), ("validation", val0, val1)] {
            for (series, m, o) in t.means(&balance, a, b) {
                println!(
                    "glacier balance {name} {a}-{b}: modelled {m:.0}, observed {o:.0} mm w.e. per year ({series})"
                );
            }
        }
    }
    let (ms, mo) = mam7(&data.dates, &sim, &data.observed_m3s, val.clone());
    let (cs, co) = mam7(&data.dates, &sim, &data.observed_m3s, cal.clone());
    println!(
        "low flows MAM7 (sim/obs, m3/s): calibration {cs:.2}/{co:.2}, validation {ms:.2}/{mo:.2}"
    );
    let (fs_, fo) = annual_maxima(&data.dates, &sim, &data.observed_m3s, val.clone());
    let (gs, go) = annual_maxima(&data.dates, &sim, &data.observed_m3s, cal.clone());
    println!(
        "flood peaks, mean annual maximum (sim/obs, m3/s): calibration {gs:.1}/{go:.1} ({:+.1} %), validation {fs_:.1}/{fo:.1} ({:+.1} %)",
        100.0 * (gs / go - 1.0),
        100.0 * (fs_ / fo - 1.0)
    );
    if let Some(demand) = options.0.get("demand") {
        let water_use = options
            .0
            .get("water-use")
            .ok_or("--demand needs --water-use TABLE")?;
        let water = water_system_from_demand(
            demand,
            water_use,
            data.reaches.len(),
            karst_share.as_deref(),
        )?;
        let (params, aquifer) = decode_run(&data, &x, groundwater, karst_share.is_some());
        let mut model = basin::Basin::new(
            data.reaches.clone(),
            params.clone(),
            initial_state(&params.land),
        );
        if let Some(a) = aquifer {
            model = model.with_aquifer(make_aquifer(&data, &a));
        }
        if let Some(share) = &karst_share {
            model = model.with_karst(basin::Karst::new(decode_karst(&x), share.clone()));
        }
        model = model.with_water(water);
        let (mut withdrawn, mut deficit, mut shortage, mut demanded) = (0.0, 0.0, 0.0, 0.0);
        let mut with_use = Vec::with_capacity(data.forcing.len());
        for (day, date) in data.forcing.iter().zip(&data.dates) {
            glacier_cmd::set_date(&mut model, date);
            let d = model.step(day);
            withdrawn += d.withdrawn_m3;
            deficit += d.supply_deficit_m3;
            if let Some(a) = &d.allocation {
                shortage += a.claims.iter().map(|c| c.shortage_m3d).sum::<f64>();
                demanded += a.claims.iter().map(|c| c.requested_m3d).sum::<f64>();
            }
            with_use.push(d.outflow[data.outlet]);
        }
        let days = data.forcing.len() as f64;
        let low7 = |q: &[f64]| {
            q.windows(7)
                .map(|w| w.iter().sum::<f64>() / 7.0)
                .fold(f64::INFINITY, f64::min)
        };
        let mean = |q: &[f64]| q.iter().sum::<f64>() / q.len() as f64;
        println!(
            "water use: demand {:.0} m3/day, withdrawn {:.0} m3/day, shortage {:.2} %, undelivered {:.0} m3/day",
            demanded / days,
            withdrawn / days,
            100.0 * shortage / demanded.max(1e-9),
            deficit / days
        );
        // Compare over the calibration and validation years, after the warm-up.
        let span = cal.start.min(val.start)..val.end.max(cal.end);
        println!(
            "outlet with water use ({cal0}-{val1}): mean {:.3} m3/s (without {:.3}), lowest 7-day mean {:.3} m3/s (without {:.3})",
            mean(&with_use[span.clone()]),
            mean(&sim[span.clone()]),
            low7(&with_use[span.clone()]),
            low7(&sim[span])
        );
    }
    if let Some(path) = options.0.get("water-series") {
        write_water_series(
            &data,
            &x,
            groundwater,
            karst_share.as_deref(),
            snow.as_ref(),
            path,
        )?;
    }
    if let Some(dir) = options.0.get("sediment-out") {
        let (mut model, mut driver) = build_basin_driven(
            &data,
            &x,
            groundwater,
            karst_share.as_deref(),
            snow.as_ref(),
        );
        let first: i32 = options.get("sediment-from", year_of(&data.dates[0]) + 1)?;
        let mut rec = sediment_cmd::Recorder::new(model.columns.len(), data.outlet, first);
        for (k, date) in data.dates.iter().enumerate() {
            driver.before_day(&mut model, k);
            landcover_cmd::apply_year(&mut model, &data, k);
            glacier_cmd::set_date(&mut model, date);
            let d = model.step_weather(&data.forcing[k], data.weather.get(k).map(Vec::as_slice));
            rec.day(date, &model, &d);
        }
        rec.write(dir, &model)?;
    }
    if let Some(prefix) = options.0.get("frost-units") {
        write_frost_units(
            &data,
            &x,
            groundwater,
            karst_share.as_deref(),
            snow.as_ref(),
            prefix,
        )?;
    }
    if let Some(path) = options.0.get("waterbody-series") {
        let (model, driver) = build_basin_driven(
            &data,
            &x,
            groundwater,
            karst_share.as_deref(),
            snow.as_ref(),
        );
        waterbodies_cmd::write_series(
            model,
            driver,
            &data.dates,
            &data.forcing,
            &data.weather,
            snow.is_some(),
            path,
        )?;
    }
    if data.landcover.is_some() && options.0.contains_key("lc-experiments") {
        landcover_cmd::experiments(
            &data,
            &x,
            groundwater,
            karst_share.as_deref(),
            snow.as_ref(),
            &out_dir,
        )?;
    }
    let mut out = String::from("date,q_sim_m3s,q_obs_m3s\n");
    for ((d, s), o) in data.dates.iter().zip(&sim).zip(&data.observed_m3s) {
        out.push_str(&format!("{d},{s:.3},{o:.3}\n"));
    }
    if let (Some(path), Some(_)) = (options.0.get("glacier-series"), &data.glaciers) {
        glacier_cmd::write_series(
            &data,
            build_basin(
                &data,
                &x,
                groundwater,
                karst_share.as_deref(),
                snow.as_ref(),
            ),
            path,
        )?;
    }
    // `--sim-out FILE` redirects the simulated series (used by `weather validate`).
    let simulated = if data.landcover.is_some() {
        "simulated-landcover"
    } else {
        "simulated"
    };
    let sim_path = options
        .0
        .get("sim-out")
        .or(options.0.get("simulated"))
        .cloned()
        .unwrap_or_else(|| format!("{out_dir}/{simulated}.csv"));
    fs::write(sim_path, out).map_err(|e| e.to_string())?;
    if let (Some(springs), Some(share)) = (options.0.get("springs"), &karst_share) {
        compare_springs(&data, &x, share, snow.as_ref(), springs)?;
    }
    Ok(())
}

fn usage() -> ! {
    eprintln!("usage: upstream-cli column <forcing.csv> <latitude_deg>");
    eprintln!(
        "       upstream-cli bands <dir> <latitude_deg> [--pet pm|hargreaves] [--params FILE] [--from YEAR] [--warmup N]"
    );
    eprintln!(
        "       upstream-cli calibrate <dir> <latitude_deg> [--pet ...] [--cal Y0-Y1] [--val Y0-Y1] [--evals N] [--seed N] [--from YEAR]"
    );
    eprintln!(
        "       upstream-cli network <grid_prefix> --row R --col C --area-km2 A [--factor N] [--snap-cells N] [--compare PREFIX] [--out DIR]"
    );
    eprintln!("       upstream-cli directions <grid_prefix> --out FILE");
    eprintln!(
        "       upstream-cli waterbodies <grid_prefix> --units DIR --candidates CSV --defaults FILE[,FILE] --out CSV [--radius N]\n\
       upstream-cli hydropower <grid_prefix> --units DIR --candidates CSV --defaults FILE[,FILE] --out CSV [--radius N]"
    );
    eprintln!(
        "       upstream-cli power shapes <era5land_dir> --units DIR --energy CSV --utc-offset H --out DIR\n\
       upstream-cli power validate <package_dir> --energy CSV --shapes DIR --params FILE[,FILE] --observed CSV --wind-column NAME --pv-column NAME [--periods Y0-Y1,Y0-Y1] [--analogue-from YEAR] [--capacity CSV] [--out CSV]"
    );
    eprintln!("       upstream-cli assemble <spec.toml>   (one model from catchment models)");
    eprintln!(
        "       upstream-cli licence keygen|pubkey|issue --name NAME [--days N]|show KEY   (licence keys of the game)"
    );
    eprintln!(
        "       upstream-cli country network <grid_prefix> --country <mask_prefix> --cuts <cuts.csv> [--factor 50] --out <dir>"
    );
    eprintln!(
        "       upstream-cli basin <units_dir> <spartacus_dir> <discharge.csv> <latitude_deg> [--params FILE] [--groundwater 1] [--calibrate N] [--cal Y0-Y1] [--val Y0-Y1] [--seed N] [--threads N] [--batch B]"
    );
    process::exit(2);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let latitude = || -> Result<f64, String> {
        let text = args.get(3).ok_or("missing latitude")?;
        text.parse::<f64>()
            .map_err(|e| format!("bad latitude {text:?}: {e}"))
    };
    let options = || Options::parse(args.get(4..).unwrap_or(&[]));
    let result = match (args.get(1).map(String::as_str), args.get(2)) {
        (Some("column"), Some(path)) => latitude().and_then(|lat| run_column(path, lat)),
        (Some("bands"), Some(dir)) => latitude().and_then(|lat| run_bands(dir, lat, &options()?)),
        (Some("basin"), Some(dir)) => run_basin(dir, args.get(3..).unwrap_or(&[])),
        (Some("forcing"), Some(dir)) => forcing_cmd::run(dir, args.get(3..).unwrap_or(&[])),
        (Some("assemble"), Some(spec)) => assemble_cmd::run(spec),
        (Some("country"), Some(step)) => country_cmd::run(step, args.get(3..).unwrap_or(&[])),
        (Some("economy"), Some(step)) => economy_cmd::run(step, args.get(3..).unwrap_or(&[])),
        (Some("avalanche"), Some(step)) => avalanche_cmd::run(step, args.get(3..).unwrap_or(&[])),
        (Some("transport"), Some(step)) => transport_cmd::run(step, args.get(3..).unwrap_or(&[])),
        (Some("frost"), Some(sub)) => frost_cmd::run(sub, args.get(3..).unwrap_or(&[])),
        (Some("licence"), Some(sub)) => licence_cmd::run(sub, args.get(3..).unwrap_or(&[])),
        (Some("glaciers"), Some(dir)) => glacier_cmd::run(dir, args.get(3..).unwrap_or(&[])),
        (Some("glacier"), Some(sub)) if sub == "albedo" => {
            albedo_cmd::run(args.get(3..).unwrap_or(&[]))
        }
        (Some("glacier"), Some(sub)) if sub == "albedo-check" => {
            albedo_cmd::run_check(args.get(3..).unwrap_or(&[]))
        }
        (Some("climate"), Some(sub)) => climate_cmd::run(sub, args.get(3..).unwrap_or(&[])),
        (Some("waterbodies"), Some(prefix)) => {
            waterbodies_cmd::run(prefix, args.get(3..).unwrap_or(&[]))
        }
        (Some("hydropower"), Some(prefix)) => {
            hydropower_cmd::run(prefix, args.get(3..).unwrap_or(&[]))
        }
        (Some("power"), Some(step)) => power_cmd::run(step, args.get(3..).unwrap_or(&[])),
        (Some("demand"), Some(dir)) => demand_cmd::run(dir, args.get(3..).unwrap_or(&[])),
        (Some("wetlands"), Some(_)) => wetland_cmd::run(args.get(2..).unwrap_or(&[])),
        (Some("landcover"), Some(_)) => landcover_cmd::run(args.get(2..).unwrap_or(&[])),
        (Some("flood"), Some(_)) => flood_cmd::run(args.get(2..).unwrap_or(&[])),
        (Some("modflow"), Some(dir)) => modflow_cmd::run(dir, args.get(3..).unwrap_or(&[])),
        (Some("weather"), Some(sub)) => weather_cmd::run(sub, args.get(3..).unwrap_or(&[])),
        (Some("quality"), Some(dir)) => quality_cmd::run(dir, args.get(3..).unwrap_or(&[])),
        (Some("sediment"), Some(_)) => sediment_cmd::run(args.get(2..).unwrap_or(&[])),
        (Some("rain"), Some(_)) => rain_cmd::run(args.get(2..).unwrap_or(&[])),
        (Some("homogenise"), Some(dir)) => {
            Options::parse(args.get(3..).unwrap_or(&[])).and_then(|o| homogenise_cmd::run(dir, &o))
        }
        (Some("irrigation"), Some(mode)) => irrigation_cmd::run(mode, args.get(3..).unwrap_or(&[])),
        (Some("network"), Some(prefix)) => {
            Options::parse(args.get(3..).unwrap_or(&[])).and_then(|o| run_network(prefix, &o))
        }
        (Some("directions"), Some(prefix)) => Options::parse(args.get(3..).unwrap_or(&[]))
            .and_then(|o| directions_cmd::run(prefix, &o)),
        (Some("calibrate"), Some(dir)) => {
            latitude().and_then(|lat| run_calibrate(dir, lat, &options()?))
        }
        _ => usage(),
    };
    if let Err(message) = result {
        eprintln!("error: {message}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_balance_term_weighs_like_one_discharge_term() {
        assert_eq!(objective_terms("kge"), 1.0);
        assert_eq!(objective_terms("kge-logkge"), 2.0);
        assert_eq!(objective_terms("kge-logkge-mam7"), 3.0);
        assert_eq!(objective_terms("kge-logkge-mam7-peak"), 4.0);
        assert_eq!(objective_terms("balance"), 0.0);
    }

    /// One unit, three years of synthetic weather.
    fn tiny_basin() -> BasinData {
        let days = 3 * 365;
        let mut forcing = Vec::new();
        let mut weather = Vec::new();
        for d in 0..days {
            let season = (d as f64 / 365.0 * std::f64::consts::TAU).cos();
            let t = 3.0 - 12.0 * season;
            forcing.push(vec![land::Forcing {
                precipitation: if d % 3 == 0 { 8.0 } else { 0.0 },
                temperature: t,
                pet: 1.5,
            }]);
            weather.push(vec![upstream_sim::climate::DailyWeather {
                precipitation_mm: if d % 3 == 0 { 8.0 } else { 0.0 },
                t_min_c: t - 4.0,
                t_max_c: t + 4.0,
                vapour_pressure_kpa: 0.6,
                solar_radiation_mj: 14.0 - 8.0 * season,
                wind_2m_ms: 2.0,
                pressure_kpa: 85.0,
            }]);
        }
        BasinData {
            reaches: vec![river::Reach {
                downstream: None,
                area_km2: 20.0,
                length_km: 5.0,
            }],
            labels: Vec::new(),
            grid_cols: 0,
            positions_km: Vec::new(),
            geometry: vec![basin::UnitGeometry {
                mean_elevation_m: 1200.0,
                outlet_elevation_m: 800.0,
            }],
            links: Vec::new(),
            outlet: 0,
            // Three years without a leap day; every month from its first day of the year.
            dates: (0..days)
                .map(|d| {
                    let doy = d % 365;
                    let starts = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
                    let m = starts.partition_point(|&s| s <= doy);
                    let day = doy - starts[m - 1] + 1;
                    format!("{}-{m:02}-{day:02}", 2001 + d / 365)
                })
                .collect(),
            forcing,
            weather,
            unit_latitude: vec![47.8],
            observed_m3s: Vec::new(),
            aquifer_pattern: None,
            glaciers: None,
            landcover: None,
            extras: waterbodies_cmd::Extras::default(),
            soil_frost: false,
            frost_params: land::FrostParams::default(),
            soil_layers: None,
            velocity_reference_km2: None,
            hourly: None,
            channel_routing_km2: None,
            local_store: false,
            glacier_aquifer_share: 0.0,
            karst_spring_aquifer_share: 0.0,
            wetland_bottom_conductivity_ms: 0.0,
            wetland_bottom_thickness_m: 1.0,
        }
    }

    #[test]
    fn snow_melt_parameters_in_the_vector_reach_the_simulation() {
        let data = tiny_basin();
        let base = snow::SnowParams {
            melt: snow::MeltModel::Pellicciotti {
                temp_factor: 1.0,
                shortwave_factor: 1.0,
                t_threshold: 0.0,
            },
            ..snow::SnowParams::default()
        };
        let mut x = land::Params::default().to_vec();
        x.push(1.0);
        x.extend([1.0, 4.0, 1.0]);
        let low = simulate_basin(&data, &x, false, None, Some(&base), data.forcing.len());
        let n = x.len();
        x[n - 3] = 5.0;
        let high = simulate_basin(&data, &x, false, None, Some(&base), data.forcing.len());
        assert!(
            low.iter().zip(&high).any(|(a, b)| (a - b).abs() > 1e-6),
            "the melt factors of the vector do not change the discharge"
        );
    }

    #[test]
    fn degree_day_layer_takes_melt_parameters_from_the_land_vector() {
        let mut x = land::Params::default().to_vec();
        x.push(1.0);
        let land = land::Params::from_vec(&x[..land::PARAM_BOUNDS.len()]);
        let base = snow::SnowParams {
            melt: snow::MeltModel::DegreeDay {
                factor: 0.0,
                t_melt: 0.0,
            },
            ..snow::SnowParams::default()
        };
        match decode_snow(&x, &base).melt {
            snow::MeltModel::DegreeDay { factor, t_melt } => {
                assert_eq!(factor, land.degree_day_factor);
                assert_eq!(t_melt, land.t_melt);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn day_of_year_handles_leap_years() {
        assert_eq!(day_of_year("2023-03-01").unwrap(), 60);
        assert_eq!(day_of_year("2024-03-01").unwrap(), 61);
        assert_eq!(day_of_year("1900-12-31").unwrap(), 365);
        assert_eq!(day_of_year("2000-12-31").unwrap(), 366);
        assert!(day_of_year("2024-13-01").is_err());
    }
}
