//! `upstream-cli country glaciers`: the glacier layer of the country model on its own.
//!
//! The glaciers of the country model take nothing from the rest of the basin (only the forcing of their
//! unit and the parameters of the glacier donor), so their history can be run without the rivers and the
//! soil: seconds instead of minutes, with the same bits (`basin` steps the same [`GlacierLayer`]).
//!
//! - `--history-out CSV`: balance and area of every outline at every year end.
//! - `--match-date YYYY-MM-DD --older-grid PREFIX --survey-grid PREFIX --dem PREFIX --start-out DIR
//!   [--iterations 30]`: the start geometry from which the model reaches the surveyed glaciers of the
//!   band table at that date ([`upstream_sim::glacier_start`]), written as a band table with ice
//!   thickness. The date is the first day of a hydrological year. `--survey-grid` is the raster of the
//!   table's outlines, `--older-grid` that of an older, larger extent (`rasterize_glaciers.py`).
//! - `--fit-date YYYY-MM-DD --later-grid PREFIX --survey-grid PREFIX --groups CSV --fit-out DIR`: the
//!   precipitation factor per group of outlines (`outline,group`) with which the modelled area at that date
//!   is the part of the surveyed outlines that is still ice in the later inventory
//!   ([`upstream_sim::glacier_balance_fit`]); writes the band table with the factors and
//!   `precipitation-factors.csv`.
//!   With `--geodetic CSV` (`outline,area_km2,balance_mm`, `pipeline/glacier_geodetic.py`) and
//!   `--geodetic-years FIRST-LAST` (hydrological years, default 2000-2019) the factor meets the measured mean
//!   balance of the group in these years instead; groups without a measurement keep the area as target.
//!   `--factor-season FIRST-LAST` (days of the year) limits the factor to a season
//!   ([`upstream_sim::glacier::GlacierBand::factor_season`]), `--factor-range LOW-HIGH` changes its bounds.
//!   `--accumulation-profile CSV` (`relative_elevation,factor`, 0 at the top and 1 at the terminus) spreads the
//!   precipitation of a glacier over its bands ([`upstream_sim::glacier_thickness::profile_accumulation`]).
//!   `--prior-spread S` with `--also-date`, `--also-grid` (a second later inventory) and `--geodetic` (with the column
//!   `uncertainty_mm`) fits all of them at once with a prior ([`glacier_balance_fit::fit_several`]).
//!   `--fit-melt FACTOR` gives every glacier this precipitation factor and fits the factor on its melt
//!   ([`upstream_sim::glacier::GlacierBand::melt_factor`]) instead, between the inverse bounds.
//! - `--variants FILE --variants-out DIR`: many parameter sets in one process
//!   (`country_glacier_variants.rs`).
//! - `--start-snow 1`: with the snow of the autumn before the first day (off in the country run), always by the
//!   temperature-index parameters.
//! - `--glacier-gpu ADAPTER`: the hourly energy balance of the donor, if it has one, on a GPU.

use std::collections::{BTreeMap, VecDeque};
use std::fs;

use upstream_gpu::glacier_hourly::GpuGlacierHourly;
use upstream_sim::climate::DailyWeather;
use upstream_sim::glacier_balance_fit::{self, Observation};
use upstream_sim::glacier_hourly_batch;
use upstream_sim::glacier_layer::{self, BandRow, GlacierLayer, GlacierYearEnd};
use upstream_sim::glacier_start::{self, ForefieldCell, Part};
use upstream_sim::glacier_thickness::{Profile, profile_accumulation};
use upstream_sim::land::Forcing;

use crate::country_model::{Inputs, load_inputs, load_network};
use crate::{Options, RawGrid};

/// The glacier layer of the country model as the basin holds it (rain and snow limits of the donor's
/// land parameters copied into the glacier snow, `Basin::with_glaciers`).
fn layer_of(inputs: &Inputs) -> Result<GlacierLayer, String> {
    let n = inputs.net.reaches.len();
    inputs
        .basin(None, &vec![false; n], None)?
        .glaciers
        .ok_or("country glaciers needs --glaciers".to_string())
}

/// Runs `layer` over the first `days` days of the package and returns the year ends with their dates. A radiation or
/// energy-balance donor gets the weather of the day; the hourly balance runs on `engine` when there is one.
fn history(
    layer: &mut GlacierLayer,
    inputs: &Inputs,
    days: usize,
    engine: Option<&GpuGlacierHourly>,
) -> Result<Vec<(String, GlacierYearEnd)>, String> {
    history_with(layer, inputs, days, engine, None, |_, _| {})
}

/// [`history`] that shows `at_end` the date and the layer after every year end and, before its step, on the day
/// `MM-DD` of `also`.
pub(crate) fn history_with(
    layer: &mut GlacierLayer,
    inputs: &Inputs,
    days: usize,
    engine: Option<&GpuGlacierHourly>,
    also: Option<&str>,
    mut at_end: impl FnMut(&str, &GlacierLayer),
) -> Result<Vec<(String, GlacierYearEnd)>, String> {
    let units: Vec<usize> = (0..layer.glaciers.len())
        .filter(|&u| layer.glaciers[u].is_some())
        .collect();
    let calendar = |d: usize| crate::glacier_cmd::calendar_day(&inputs.dates[d]);
    let mut ends = Vec::new();
    for (d, (date, day)) in inputs
        .dates
        .iter()
        .zip(&inputs.forcing)
        .take(days)
        .enumerate()
    {
        let doy = calendar(d);
        layer.set_year(crate::year_of(date));
        if doy == layer.year_start_doy && !date.ends_with("02-29") {
            let (_, end) = layer.end_of_year();
            at_end(date, layer);
            ends.push((date.clone(), end));
        }
        if also.is_some_and(|day| date.ends_with(day)) {
            at_end(date, layer);
        }
        if let (Some(engine), Some(w), true) =
            (engine, &inputs.glacier_weather, layer.prepared.is_empty())
        {
            let n = glacier_hourly_batch::block_days(layer, d, days - d, calendar);
            let weather: Vec<Vec<DailyWeather>> = (d..d + n)
                .map(|k| {
                    let mut v = vec![DailyWeather::default(); layer.glaciers.len()];
                    for &u in &units {
                        v[u] = w.unit_day(u, layer.elevation_m[u], k);
                    }
                    v
                })
                .collect();
            let block: Vec<_> = (d..d + n)
                .zip(&weather)
                .map(|(k, w)| (inputs.forcing[k].as_slice(), w.as_slice(), calendar(k)))
                .collect();
            glacier_hourly_batch::prepare(layer, engine, &block)?;
        }
        if layer.prepared.pop_front().is_none() {
            for &u in &units {
                let weather = inputs
                    .glacier_weather
                    .as_ref()
                    .map(|w| w.unit_day(u, layer.elevation_m[u], d));
                layer.step_unit(u, &day[u], weather.as_ref(), doy);
            }
        }
    }
    Ok(ends)
}

/// Gives the glaciers their snow of the autumn before the first day (the first calendar year of the
/// package repeated, as the spin-up of the basin).
pub(crate) fn start_snow(layer: &mut GlacierLayer, dates: &[String], forcing: &[Vec<Forcing>]) {
    let Some(first) = dates.first() else { return };
    let year = crate::year_of(first);
    let days = dates
        .iter()
        .take_while(|d| crate::year_of(d) == year)
        .count();
    glacier_start::spin_up_snow(
        layer,
        &forcing[..days],
        crate::glacier_cmd::calendar_day(first),
    );
}

/// `upstream-cli country glaciers <units_dir> <options of country run>` (see the module header).
pub fn run(units_dir: &str, options: &Options) -> Result<(), String> {
    let net = load_network(units_dir)?;
    let inputs = load_inputs(units_dir, options, net, None)?;
    let with_snow = options.get::<u8>("start-snow", 0)? != 0;
    let mut layer = layer_of(&inputs)?;
    let engine = crate::glacier_cmd::hourly_engine(options)?;
    if options.0.contains_key("variants") {
        return crate::country_glacier_variants::run(&inputs, options, &layer);
    }
    if let Some(date) = options.0.get("match-date") {
        let rows = match_start(&inputs, options, &layer, date, with_snow, engine.as_ref())?;
        layer.replace_glaciers(&rows)?;
    }
    if let Some(date) = options.0.get("fit-date") {
        let rows = fit_balance(&inputs, options, &layer, date, engine.as_ref())?;
        layer.replace_glaciers(&rows)?;
    }
    if with_snow {
        start_snow(&mut layer, &inputs.dates, &inputs.forcing);
    }
    let ends = history(&mut layer, &inputs, inputs.dates.len(), engine.as_ref())?;
    for (date, end) in &ends {
        println!(
            "{date} area {:.1} km2 balance {:.0} mm w.e.",
            end.area_after_km2, end.specific_balance_mm
        );
    }
    if let Some(path) = options.0.get("history-out") {
        fs::write(path, history_csv(&ends)).map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(())
}

/// The table of `--history-out`.
pub(crate) fn history_csv(ends: &[(String, GlacierYearEnd)]) -> String {
    let mut csv = String::from("date,outline,specific_balance_mm,area_before_km2,area_after_km2\n");
    for (date, end) in ends {
        for o in &end.by_outline {
            csv.push_str(&format!(
                "{date},{},{:.1},{:.4},{:.4}\n",
                o.id, o.specific_balance_mm, o.area_before_km2, o.area_after_km2
            ));
        }
    }
    csv
}

fn read_index(prefix: &str) -> Result<(RawGrid, Vec<u32>), String> {
    let grid = RawGrid::read(prefix)?;
    let values: Vec<u32> = grid
        .bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    if values.len() != grid.rows * grid.cols {
        return Err(format!("{prefix}: not a uint32 raster of the stated size"));
    }
    Ok((grid, values))
}

/// Distance of every cell of `inside` to the nearest cell of `source` through `inside` (cell steps, with
/// diagonal steps of sqrt(2) relaxed until they settle) and the index of that cell.
fn distance_within(
    inside: &[bool],
    source: &[usize],
    rows: usize,
    cols: usize,
) -> (Vec<f64>, Vec<usize>) {
    let mut distance = vec![f64::INFINITY; inside.len()];
    let mut nearest = vec![usize::MAX; inside.len()];
    let mut queue: VecDeque<usize> = VecDeque::new();
    for &k in source {
        distance[k] = 0.0;
        nearest[k] = k;
        queue.push_back(k);
    }
    while let Some(k) = queue.pop_front() {
        let (r, c) = ((k / cols) as i64, (k % cols) as i64);
        for (dr, dc) in [
            (-1i64, -1i64),
            (-1, 0),
            (-1, 1),
            (0, -1),
            (0, 1),
            (1, -1),
            (1, 0),
            (1, 1),
        ] {
            let (nr, nc) = (r + dr, c + dc);
            if nr < 0 || nc < 0 || nr >= rows as i64 || nc >= cols as i64 {
                continue;
            }
            let j = nr as usize * cols + nc as usize;
            let step = if dr != 0 && dc != 0 {
                std::f64::consts::SQRT_2
            } else {
                1.0
            };
            if inside[j] && distance[k] + step < distance[j] - 1e-9 {
                distance[j] = distance[k] + step;
                nearest[j] = nearest[k];
                queue.push_back(j);
            }
        }
    }
    (distance, nearest)
}

/// Start bands from which `layer` (with the surveyed bands of `--glaciers`) reaches the survey at `date`.
fn match_start(
    inputs: &Inputs,
    options: &Options,
    layer: &GlacierLayer,
    date: &str,
    with_snow: bool,
    engine: Option<&GpuGlacierHourly>,
) -> Result<Vec<BandRow>, String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("--match-date needs --{k}"))
    };
    let table = need("glaciers")?;
    let mut rows = glacier_layer::parse_band_rows(
        &fs::read_to_string(&table).map_err(|e| format!("{table}: {e}"))?,
    )?;
    let days = inputs
        .dates
        .iter()
        .position(|d| d == date)
        .ok_or(format!("--match-date {date} is not a day of the package"))?
        + 1;
    if crate::glacier_cmd::calendar_day(date) != layer.year_start_doy {
        return Err(format!(
            "--match-date {date} does not start a hydrological year"
        ));
    }
    glacier_layer::fill_thickness(
        &mut rows,
        upstream_sim::glacier_layer::ThicknessShape::Plastic,
    )?;
    let survey_prefix = need("survey-grid")?;
    let (survey, surveyed) = read_index(&survey_prefix)?;
    let (_, older) = read_index(&need("older-grid")?)?;
    let dem = RawGrid::read(&need("dem")?)?;
    let cell_m = dem.cell_size();
    let dem = dem.f32_grid()?;
    let labels = &inputs.net.labels;
    if [surveyed.len(), older.len(), dem.data.len()]
        .iter()
        .any(|&n| n != labels.len())
    {
        return Err("the rasters of --match-date differ from the unit labels in size".into());
    }
    let mut id_of: BTreeMap<u32, String> = BTreeMap::new();
    for g in survey.header["glaciers"].as_array().into_iter().flatten() {
        if let (Some(i), Some(id)) = (g["index"].as_u64(), g["id"].as_str()) {
            id_of.insert(i as u32, id.to_string());
        }
    }

    // The forefield of every surveyed glacier: ice-free cells of the older extent, given to the surveyed
    // glacier nearest through that extent, with their position between the two outlines.
    let ice: Vec<usize> = (0..surveyed.len()).filter(|&k| surveyed[k] != 0).collect();
    let extent: Vec<bool> = older
        .iter()
        .zip(&surveyed)
        .map(|(o, s)| *o != 0 || *s != 0)
        .collect();
    let (to_survey, nearest) = distance_within(&extent, &ice, survey.rows, survey.cols);
    let cols = survey.cols;
    let outside: Vec<usize> = (0..extent.len())
        .filter(|&k| {
            !extent[k]
                && [k.wrapping_sub(1), k + 1, k.wrapping_sub(cols), k + cols]
                    .iter()
                    .any(|&j| extent.get(j).is_some_and(|e| *e))
        })
        .collect();
    let forefield: Vec<bool> = extent
        .iter()
        .zip(&surveyed)
        .map(|(e, s)| *e && *s == 0)
        .collect();
    let (to_margin, _) = distance_within(&forefield, &outside, survey.rows, survey.cols);

    let mut parts: Vec<Part> = Vec::new();
    let mut index: BTreeMap<(usize, String), usize> = BTreeMap::new();
    for r in &rows {
        let k = *index.entry((r.unit, r.glacier.clone())).or_insert_with(|| {
            parts.push(Part {
                unit: r.unit,
                outline: r.glacier.clone(),
                bands: Vec::new(),
                forefield: Vec::new(),
            });
            parts.len() - 1
        });
        parts[k].bands.push(r.clone());
    }
    // Median surface elevation of every part: the retreat takes next to nothing from above it, so cells
    // higher up (outline differences at the headwall) are not given back.
    let median: Vec<f64> = parts
        .iter()
        .map(|p| {
            let mut b: Vec<(f64, f64)> = p
                .bands
                .iter()
                .map(|b| (b.elevation_m, b.area_km2))
                .collect();
            b.sort_by(|a, b| a.0.total_cmp(&b.0));
            let half = 0.5 * p.area_km2();
            let mut below = 0.0;
            b.iter()
                .find(|(_, a)| {
                    below += a;
                    below >= half
                })
                .map_or(f64::INFINITY, |(z, _)| *z)
        })
        .collect();
    let (mut available, mut dropped) = (0usize, 0usize);
    for k in (0..extent.len()).filter(|&k| forefield[k] && to_survey[k].is_finite()) {
        let z = dem.data[k];
        let part = id_of
            .get(&surveyed[nearest[k]])
            .and_then(|id| index.get(&(labels[k], id.clone())));
        match part {
            Some(&p) if z.is_finite() && z <= median[p] => {
                available += 1;
                parts[p].forefield.push(ForefieldCell {
                    cell: k,
                    elevation_m: z,
                    position: glacier_start::interpolation_position(to_survey[k], to_margin[k]),
                });
            }
            _ => dropped += 1,
        }
    }
    for p in &mut parts {
        p.forefield
            .sort_by(|a, b| a.position.total_cmp(&b.position));
    }
    let cell_km2 = (cell_m / 1000.0).powi(2);
    let band_m: f64 = options.get("band-m", 50.0)?;
    println!(
        "{} parts, {:.1} km2 and {:.2} km3 at the survey; forefield {:.1} km2 ({:.1} km2 above the median \
         elevation, in other units or apart from the surveyed ice left out)",
        parts.len(),
        parts.iter().map(Part::area_km2).sum::<f64>(),
        parts.iter().map(Part::volume_km3).sum::<f64>(),
        available as f64 * cell_km2,
        dropped as f64 * cell_km2
    );
    let result = glacier_start::match_survey(
        &parts,
        cell_km2,
        band_m,
        options.get("iterations", 30)?,
        options.get("match-tolerance", 0.002)?,
        |rows| {
            let mut l = layer.clone();
            l.replace_glaciers(rows)?;
            if with_snow {
                start_snow(&mut l, &inputs.dates, &inputs.forcing);
            }
            // The year end of `date` closes the last year before the survey.
            let ends = history(&mut l, inputs, days, engine)?;
            if let Some((d, e)) = ends.last() {
                println!(
                    "{d}: {:.1} km2, {:.3} km3",
                    e.area_after_km2,
                    l.ice_volume_km3()
                );
            }
            Ok(glacier_start::part_volumes(&l))
        },
    )?;
    println!(
        "volume error at the survey per iteration: {}",
        result
            .error
            .iter()
            .map(|e| format!("{e:.4}"))
            .collect::<Vec<_>>()
            .join(" ")
    );

    // The table, with the terrain of the added forefield bands.
    let latitude = crate::read_f32(&need("latitude-raster")?)?;
    let mut out = Vec::new();
    for (p, &x) in parts.iter().zip(&result.excess_km3) {
        for mut b in glacier_start::start_geometry(p, x, cell_km2, band_m) {
            if !b.cells.is_empty() {
                let mut radiation = upstream_sim::glacier_terrain::BandRadiation::default();
                let (mut slope, mut n) = (0.0, 0usize);
                for &k in &b.cells {
                    if let Some(g) = upstream_sim::glacier_albedo::gradient(&dem, cell_m, k) {
                        radiation.add(
                            f64::from(latitude[k]),
                            g,
                            &upstream_sim::glacier_terrain::horizon(&dem, cell_m, k),
                        );
                        slope += g.0.hypot(g.1).atan().to_degrees();
                        n += 1;
                    }
                }
                b.row.radiation =
                    radiation.factors(upstream_sim::glacier::TERRAIN_DIFFUSE_FRACTION);
                b.row.slope_deg = (n > 0).then(|| slope / n as f64);
            }
            out.push(b.row);
        }
    }
    let dir = need("start-out")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(
        format!("{dir}/glacier-bands.csv"),
        glacier_layer::write_band_rows(&out),
    )
    .map_err(|e| e.to_string())?;
    println!(
        "start: {:.1} km2, {:.2} km3 ({} bands); wrote {dir}/glacier-bands.csv",
        out.iter().map(|r| r.area_km2).sum::<f64>(),
        out.iter()
            .map(|r| r.area_km2 * r.thickness_m.unwrap_or(0.0) / 1000.0)
            .sum::<f64>(),
        out.len()
    );
    Ok(out)
}

/// Errors of the observations of `--prior-spread` that are not published with them: the outline area as a share of the
/// surveyed area (a cell is added), and the part of the model in the mean balance of some years, mm w.e. per year.
const AREA_ERROR: f64 = 0.05;
const BALANCE_ERROR_MM: f64 = 200.0;

/// Balance of a group that has melted away before the measured years, mm w.e. per year: a loss beyond any target.
const MELTED_MM: f64 = -1e4;

/// Band rows of `--glaciers` with the precipitation factor of their group for which the modelled area
/// of the group at `date` meets the later inventory.
pub(crate) fn fit_balance(
    inputs: &Inputs,
    options: &Options,
    layer: &GlacierLayer,
    date: &str,
    engine: Option<&GpuGlacierHourly>,
) -> Result<Vec<BandRow>, String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("--fit-date needs --{k}"))
    };
    let table = need("glaciers")?;
    let mut rows = glacier_layer::parse_band_rows(
        &fs::read_to_string(&table).map_err(|e| format!("{table}: {e}"))?,
    )?;
    glacier_layer::fill_thickness(&mut rows, glacier_layer::ThicknessShape::Plastic)?;
    let days = inputs
        .dates
        .iter()
        .position(|d| d == date)
        .ok_or(format!("--fit-date {date} is not a day of the package"))?
        + 1;
    if crate::glacier_cmd::calendar_day(date) != layer.year_start_doy {
        return Err(format!(
            "--fit-date {date} does not start a hydrological year"
        ));
    }
    let groups_path = need("groups")?;
    let group_of: BTreeMap<String, String> = fs::read_to_string(&groups_path)
        .map_err(|e| format!("{groups_path}: {e}"))?
        .lines()
        .skip(1)
        .filter_map(|l| l.split_once(','))
        .map(|(o, g)| (o.trim().to_string(), g.trim().to_string()))
        .collect();
    let mut names: Vec<String> = rows
        .iter()
        .map(|r| {
            group_of
                .get(&r.glacier)
                .cloned()
                .ok_or(format!("{groups_path}: no group for outline {}", r.glacier))
        })
        .collect::<Result<_, _>>()?;
    names.sort();
    names.dedup();
    let group = |outline: &str| names.binary_search(&group_of[outline]).unwrap_or(0);

    // Surveyed area and the part of it that is still ice later, per group, on the cells of the units.
    let (survey, surveyed) = read_index(&need("survey-grid")?)?;
    let (_, later) = read_index(&need("later-grid")?)?;
    if surveyed.len() != later.len() || surveyed.len() != inputs.net.labels.len() {
        return Err("the rasters of --fit-date differ from the unit labels in size".into());
    }
    let cell_km2 = (survey.cell_size() / 1000.0).powi(2);
    let mut id_of: BTreeMap<u32, String> = BTreeMap::new();
    for g in survey.header["glaciers"].as_array().into_iter().flatten() {
        if let (Some(i), Some(id)) = (g["index"].as_u64(), g["id"].as_str()) {
            id_of.insert(i as u32, id.to_string());
        }
    }
    // `--prior-spread S` with `--also-date` and `--also-grid`: several observations at once (`fit_several`).
    let spread: Option<f64> = options
        .0
        .get("prior-spread")
        .map(|v| v.parse().map_err(|_| format!("bad --prior-spread {v}")))
        .transpose()?;
    let also = match (options.0.get("also-date"), options.0.get("also-grid")) {
        (Some(d), Some(g)) if spread.is_some() => Some((d.clone(), read_index(g)?.1)),
        _ => None,
    };
    let mut also_target = vec![0.0; names.len()];
    let (mut before, mut target) = (vec![0.0; names.len()], vec![0.0; names.len()]);
    for (k, s) in surveyed.iter().enumerate().filter(|(_, s)| **s != 0) {
        if inputs.net.labels[k] >= inputs.net.reaches.len() {
            continue;
        }
        if let Some(id) = id_of.get(s).filter(|id| group_of.contains_key(*id)) {
            before[group(id)] += cell_km2;
            if later[k] != 0 {
                target[group(id)] += cell_km2;
            }
            if also.as_ref().is_some_and(|(_, grid)| grid[k] != 0) {
                also_target[group(id)] += cell_km2;
            }
        }
    }
    // Measured balance of the group, the target where there is one (area-weighted over its outlines).
    let mut uncertainty = vec![0.0; names.len()];
    let measured: Vec<Option<f64>> = match options.0.get("geodetic") {
        None => vec![None; names.len()],
        Some(path) => {
            let mut sum = vec![(0.0, 0.0, 0.0); names.len()];
            for row in crate::read_csv(path)? {
                let id = row
                    .get("outline")
                    .ok_or("--geodetic needs the column outline")?
                    .as_str();
                if group_of.contains_key(id) {
                    let s = &mut sum[group(id)];
                    let area = crate::field(&row, "area_km2")?;
                    s.0 += area;
                    s.1 += area * crate::field(&row, "balance_mm")?;
                    if spread.is_some() {
                        s.2 += area * crate::field(&row, "uncertainty_mm")?;
                    }
                }
            }
            uncertainty = sum.iter().map(|s| s.2 / s.0.max(1e-9)).collect();
            sum.iter()
                .map(|(a, b, _)| (*a > 0.0).then(|| b / a))
                .collect()
        }
    };
    let (first, last) = options
        .0
        .get("geodetic-years")
        .map_or(Some((2000, 2019)), |v| {
            let (a, b) = v.split_once('-')?;
            Some((a.parse::<i32>().ok()?, b.parse::<i32>().ok()?))
        })
        .ok_or("--geodetic-years FIRST-LAST")?;
    // The run reaches the last measured year end.
    let days = if measured.iter().any(Option::is_some) {
        let end = format!("{last}{}", &date[4..]);
        days.max(
            inputs
                .dates
                .iter()
                .position(|d| *d == end)
                .ok_or(format!("{end} is not a day of the package"))?
                + 1,
        )
    } else {
        days
    };
    let days = match &also {
        Some((d, _)) => days.max(
            inputs
                .dates
                .iter()
                .position(|x| x == d)
                .ok_or(format!("--also-date {d} is not a day of the package"))?
                + 1,
        ),
        None => days,
    };
    let area_target = target.clone();
    let target: Vec<f64> = measured
        .iter()
        .zip(&target)
        .map(|(m, t)| m.filter(|_| spread.is_none()).unwrap_or(*t))
        .collect();
    // `FIRST-LAST`, days of the year on which the factor applies; without it the whole year.
    let factor_season: Option<(u32, u32)> = options
        .0
        .get("factor-season")
        .map(|v| {
            v.split_once('-')
                .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
                .ok_or("--factor-season FIRST-LAST, days of the year")
        })
        .transpose()?;
    let range = match options.0.get("factor-range") {
        None => glacier_balance_fit::FACTOR_RANGE,
        Some(v) => v
            .split_once('-')
            .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
            .ok_or("--factor-range LOW-HIGH")?,
    };
    // `--fit-melt FACTOR`: every glacier gets this precipitation factor, and the factor on its melt is fitted; the
    // fit looks for the inverse, which the ice grows with.
    let given: Option<f64> = options
        .0
        .get("fit-melt")
        .map(|v| v.parse().map_err(|_| format!("bad --fit-melt {v}")))
        .transpose()?;
    // `--accumulation-profile CSV`: relative accumulation by relative elevation, multiplied into the factor.
    let mut shape = vec![1.0; rows.len()];
    if let Some(path) = options.0.get("accumulation-profile") {
        let profile =
            Profile::parse(&fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)?;
        let mut of: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (k, r) in rows.iter().enumerate() {
            of.entry(&r.glacier).or_default().push(k);
        }
        for idx in of.values() {
            let bands: Vec<(f64, f64)> = idx
                .iter()
                .map(|&k| (rows[k].elevation_m, rows[k].area_km2))
                .collect();
            for (&k, s) in idx.iter().zip(profile_accumulation(&bands, &profile)) {
                shape[k] = s;
            }
        }
    }
    let with_factors = |x: &[f64]| -> Vec<BandRow> {
        rows.iter()
            .zip(&shape)
            .map(|(r, s)| BandRow {
                precipitation_factor: s * given.unwrap_or(x[group(&r.glacier)]),
                melt_factor: given.map_or(1.0, |_| 1.0 / x[group(&r.glacier)]),
                factor_season,
                ..r.clone()
            })
            .collect()
    };
    // Areas at the two dates and the mean balance of every group.
    let simulate = |x: &[f64]| -> Result<Vec<Vec<f64>>, String> {
        let mut l = layer.clone();
        l.replace_glaciers(&with_factors(x))?;
        let ends = history(&mut l, inputs, days, engine)?;
        let mut area = vec![0.0; names.len()];
        let mut area_also = vec![0.0; names.len()];
        let mut balance = vec![(0.0, 0.0); names.len()];
        for (day, e) in &ends {
            let year = crate::year_of(day);
            for o in &e.by_outline {
                if day == date {
                    area[group(&o.id)] += o.area_after_km2;
                }
                if also.as_ref().is_some_and(|(d, _)| d == day) {
                    area_also[group(&o.id)] += o.area_after_km2;
                }
                if (first..=last).contains(&year) {
                    let b = &mut balance[group(&o.id)];
                    b.0 += o.area_before_km2;
                    b.1 += o.area_before_km2 * o.specific_balance_mm;
                }
            }
        }
        let balance = balance
            .iter()
            .map(|(a, b)| if *a > 0.0 { b / a } else { MELTED_MM })
            .collect();
        Ok(vec![area, area_also, balance])
    };
    let steps: usize = options.get("fit-steps", 10)?;
    let fitted = match spread {
        Some(spread) => {
            let of_area = |target: &[f64]| -> Vec<Option<Observation>> {
                let error = |surveyed: f64| AREA_ERROR * surveyed + cell_km2;
                target
                    .iter()
                    .zip(&before)
                    .map(|(&value, &b)| {
                        Some(Observation {
                            value,
                            error: error(b),
                        })
                    })
                    .collect()
            };
            let second = also
                .as_ref()
                .map_or(vec![None; names.len()], |_| of_area(&also_target));
            let of_balance = measured
                .iter()
                .zip(&uncertainty)
                .map(|(m, u)| {
                    m.map(|value| Observation {
                        value,
                        error: u.hypot(BALANCE_ERROR_MM),
                    })
                })
                .collect();
            let observed = [of_area(&area_target), second, of_balance];
            glacier_balance_fit::fit_several(&observed, range, steps + 3, spread, simulate)?
        }
        None => glacier_balance_fit::fit(&target, range, steps, |x| {
            let m = simulate(x)?;
            Ok((0..names.len())
                .map(|g| m[if measured[g].is_some() { 2 } else { 0 }][g])
                .collect())
        })?,
    };
    let mut csv = String::from("group,quantity,surveyed_km2,target,modelled,");
    csv.push_str(if given.is_some() {
        "melt_factor\n"
    } else {
        "precipitation_factor\n"
    });
    for (g, name) in names.iter().enumerate() {
        let quantity = if measured[g].is_some() && spread.is_none() {
            "balance_mm"
        } else {
            "area_km2"
        };
        csv.push_str(&format!(
            "{name},{quantity},{:.2},{:.2},{:.2},{:.4}\n",
            before[g],
            target[g],
            fitted.modelled[g],
            given.map_or(fitted.factor[g], |_| 1.0 / fitted.factor[g])
        ));
    }
    let out = with_factors(&fitted.factor);
    let dir = need("fit-out")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(
        format!("{dir}/glacier-bands.csv"),
        glacier_layer::write_band_rows(&out),
    )
    .map_err(|e| e.to_string())?;
    fs::write(format!("{dir}/precipitation-factors.csv"), &csv).map_err(|e| e.to_string())?;
    println!("{csv}wrote {dir}/glacier-bands.csv");
    Ok(out)
}
