//! `upstream-cli country calibrate <units_dir> --zone <name> ...`: calibration of a parameter zone
//! inside the country model (`docs/modules/country.md`, 1.3 and 3).
//!
//! A zone is a row of `donors.csv` with `kind = zone` (written by `pipeline/build_country.py` from
//! `[[zone]]` of the region table): its units are chosen by owner, by a point they drain to and by
//! elevation ([`crate::country_model::zone_units`]), not by a donor catchment. Regions abroad have
//! no calibrated catchment of their own (the catchment pipeline needs the national terrain model
//! and the gridded climate), so the zone is calibrated where it is used: in the country model, with
//! the country forcing, against the gauges named by `--cal-gauges`.
//!
//! The model is the part of the domain upstream of those gauges ([`Inputs::basin`] with a subset):
//! every unit keeps its donor set (`--unit-donors`) except the zone's units, which take the
//! calibrated vector. The vector is that of a donor catchment with the layered soil (land,
//! velocity, aquifer, karst, layered soil); `--params` gives the start values, `--bounds
//! name=lo:hi,...` overrides bounds. Each evaluation spins the part up like `country run`
//! (`--spinup-years`, default 1: steady-state aquifer start, `docs/modules/groundwater.md`) and runs
//! it to the end of the calibration years. The objective is the mean over the gauges of the
//! catchment objective (`--objective kge|kge-logkge|kge-logkge-mam7|kge-logkge-mam7-peak`, as `upstream-cli basin`) on
//! the days with observations; `--scale-observed 1` scales their flow by the area of the unit outlet
//! over that of the gauge (small zones, whose gauges lie off the outlets). DDS (`--calibrate N`, `--seed S`; `--threads N` runs up to `--batch B`
//! candidates at once, `docs/modules/calibration.md`). Outputs in `--out DIR`:
//! `params.txt` (the vector in the donor format, `soil_layers = 1`), `gauges.csv` (KGE, r, alpha,
//! beta, NSE of every calibration gauge for `--cal` and `--val`), `log.txt`.

use std::fs;

use upstream_sim::land::Forcing;
use upstream_sim::{calibrate, karst, land, metrics, soil};

use crate::country_model::{
    Gauge, Inputs, ParamSet, load_inputs, load_network, place_gauges, read_donors, zone_units,
};
use crate::{
    AQUIFER_BOUNDS, Options, annual_maxima, decode, decode_karst, mam7, peak_term, period_of,
    year_of,
};

/// Snow water equivalent on 30 September above which a zone unit counts as snow-covered, mm.
const PERENNIAL_SNOW_MM: f64 = 1.0;

/// Number of zone units that are snow-covered on 30 September in at least half of `autumns` years
/// (`snowy[i]` of them for unit `i`). A zone has no glacier (the glacier layer is basin-wide and
/// holds the inventory's ice); a unit whose snow survives the summer most years accumulates snow
/// without limit, a water sink that a calibration can use to fit too wet a forcing (the Bavarian
/// zone of round 2, degree-day factor 0.04). Such parameter sets are rejected.
fn perennial_snow(snowy: &[usize], autumns: usize) -> usize {
    snowy
        .iter()
        .filter(|&&n| autumns > 0 && 2 * n >= autumns)
        .count()
}

/// Names and bounds of the zone vector: land, velocity, aquifer, karst and layered soil, in the
/// order of the donor parameter files.
fn vector_bounds() -> Vec<(&'static str, f64, f64)> {
    let mut b: Vec<(&str, f64, f64)> = land::PARAM_BOUNDS.to_vec();
    b.push(("velocity_ms", 0.1, 3.0));
    b.extend(AQUIFER_BOUNDS);
    b.extend(karst::KARST_BOUNDS);
    b.extend(soil::LAYER_BOUNDS);
    b
}

/// The parameter set of a zone vector; `template` gives the values of the layered soil that are not
/// calibrated (the share of saturation excess of the start set).
fn decode_set(x: &[f64], template: &soil::SoilLayers) -> ParamSet {
    let (mut basin, aquifer) = decode(x, true);
    let start = land::PARAM_BOUNDS.len() + 1 + AQUIFER_BOUNDS.len() + karst::KARST_BOUNDS.len();
    let mut layers = template.clone();
    layers.set_calibrated(&x[start..start + soil::LAYER_BOUNDS.len()]);
    basin.land.layers = Some(layers);
    ParamSet {
        basin,
        aquifer: aquifer.expect("aquifer block"),
        karst: decode_karst(x),
    }
}

/// Catchment objective of one gauge over `range` (the days with an observation).
fn objective_of(
    name: &str,
    dates: &[String],
    sim: &[f64],
    obs: &[f64],
    range: std::ops::Range<usize>,
) -> f64 {
    let (s, o): (Vec<f64>, Vec<f64>) = range
        .clone()
        .filter(|&k| obs[k].is_finite())
        .map(|k| (sim[k], obs[k]))
        .unzip();
    let log = |v: &[f64]| v.iter().map(|x| (x + 0.01).ln()).collect::<Vec<_>>();
    let kge = metrics::kge(&s, &o).kge;
    match name {
        "kge-logkge" => 0.5 * (kge + metrics::kge(&log(&s), &log(&o)).kge),
        "kge-logkge-mam7" => {
            let (ms, mo) = mam7(dates, sim, obs, range);
            (kge + metrics::kge(&log(&s), &log(&o)).kge + 1.0 - (ms / mo - 1.0).abs()) / 3.0
        }
        "kge-logkge-mam7-peak" => {
            let (ms, mo) = mam7(dates, sim, obs, range.clone());
            let (fs, fo) = annual_maxima(dates, sim, obs, range);
            (kge + metrics::kge(&log(&s), &log(&o)).kge + 1.0 - (ms / mo - 1.0).abs()
                + peak_term(fs, fo))
                / 4.0
        }
        _ => kge,
    }
}

/// Brings the observed flow of a gauge to the area of the unit outlet it is compared at (equal specific
/// discharge), so that the precipitation corrections do not fit the difference of the two areas.
fn scale_to_unit(gauge: &mut Gauge, unit_km2: f64) {
    let factor = unit_km2 / gauge.area_km2;
    gauge.observed.iter_mut().for_each(|q| *q *= factor);
}

/// Every unit upstream of (and including) the units `outlets`, in ascending order.
fn upstream_closure(inputs: &Inputs, outlets: &[usize]) -> Vec<usize> {
    let n = inputs.net.reaches.len();
    let mut take = vec![false; n];
    for (u, t) in take.iter_mut().enumerate() {
        let mut v = Some(u);
        while let Some(w) = v {
            if outlets.contains(&w) {
                *t = true;
                break;
            }
            v = inputs.net.reaches[w].downstream;
        }
    }
    (0..n).filter(|&u| take[u]).collect()
}

pub fn calibrate(units_dir: &str, options: &Options) -> Result<(), String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("country calibrate needs --{k}"))
    };
    let started = std::time::Instant::now();
    let net = load_network(units_dir)?;
    let donors = read_donors(&need("donors")?)?;
    let name = need("zone")?;
    let spec = donors
        .iter()
        .find(|d| d.name == name && d.zone.is_some())
        .ok_or(format!("no zone {name} in --donors"))?;
    let in_zone = zone_units(units_dir, &net, spec)?;
    let zone_km2: f64 = (0..in_zone.len())
        .filter(|&u| in_zone[u])
        .map(|u| net.reaches[u].area_km2)
        .sum();
    let inputs = load_inputs(
        units_dir,
        options,
        net,
        Some((&in_zone, spec.hargreaves, spec.velocity_reference_km2)),
    )?;
    let (mut gauges, _) = place_gauges(
        units_dir,
        &inputs.net,
        &need("gauges")?,
        &inputs.dates,
        options.get("area-tolerance", 0.2)?,
    )?;
    let chosen = need("cal-gauges")?
        .split(',')
        .map(|h| {
            gauges
                .iter()
                .position(|g| g.hzb == h.trim())
                .ok_or(format!("calibration gauge {h} is not placed"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let outlets: Vec<usize> = chosen.iter().map(|&g| gauges[g].unit).collect();
    let subset = upstream_closure(&inputs, &outlets);
    if options.get("scale-observed", 0)? == 1u8 {
        for &g in &chosen {
            let unit_km2: f64 = upstream_closure(&inputs, &[gauges[g].unit])
                .iter()
                .map(|&u| inputs.net.reaches[u].area_km2)
                .sum();
            scale_to_unit(&mut gauges[g], unit_km2);
        }
    }
    let local = |u: usize| subset.binary_search(&u).expect("in the part");
    let zone_in_part = subset.iter().filter(|&&u| in_zone[u]).count();
    if zone_in_part == 0 {
        return Err(format!(
            "no unit of zone {name} drains to the calibration gauges"
        ));
    }
    let mut log = format!(
        "zone {name}: {} units, {zone_km2:.0} km2; model part upstream of {} gauges: {} units, {zone_in_part} of the zone\n",
        in_zone.iter().filter(|&&z| z).count(),
        chosen.len(),
        subset.len()
    );
    for &g in &chosen {
        log.push_str(&format!(
            "  gauge {} {} {} ({:.0} km2) on unit {}\n",
            gauges[g].hzb, gauges[g].river, gauges[g].name, gauges[g].area_km2, gauges[g].unit
        ));
    }
    print!("{log}");
    let printed = log.len();

    let dates = &inputs.dates;
    let (c0, c1) = options.years("cal", (1963, 1992))?;
    let (v0, v1) = options.years("val", (1993, 2023))?;
    let (cal, val) = (period_of(dates, c0, c1), period_of(dates, v0, v1));
    let forcing: Vec<Vec<Forcing>> = inputs
        .forcing
        .iter()
        .map(|day| subset.iter().map(|&u| day[u]).collect())
        .collect();
    let spin_years: i32 = options.get("spinup-years", 1)?;
    let first = year_of(dates.first().ok_or("no forcing days")?);
    let spin_days = dates
        .iter()
        .take_while(|d| year_of(d) < first + spin_years)
        .count();
    let watched: Vec<usize> = outlets.iter().map(|&u| local(u)).collect();
    // Daily outflow at the calibration gauges over the first `end` days.
    // Zone units in the part: a set under which one of them keeps snow through the summer is
    // rejected (`perennial_snow`).
    let zone_local: Vec<usize> = (0..subset.len()).filter(|&k| in_zone[subset[k]]).collect();
    // Lakes, reservoirs and transfer tunnels of the part (`--waterbodies`, `--diversions`), placed
    // as in `country run`.
    let schedule =
        crate::country_model::load_waterbodies(options, inputs.net.reaches.len(), Some(&subset))?;
    let simulate = |set: &ParamSet, end: usize| -> Result<(Vec<Vec<f64>>, usize), String> {
        let mut basin = inputs.basin(Some(set), &in_zone, Some(&subset))?;
        crate::glacier_cmd::set_date(&mut basin, &dates[0]);
        let mut bodies = schedule.clone();
        if let Some(s) = bodies.as_mut() {
            s.place_due(&mut basin, first, first);
        }
        if spin_days > 0 {
            basin.spin_up(
                &forcing[..spin_days],
                crate::country_model::SPINUP_TOLERANCE,
                crate::country_model::MAX_SPINUP_CYCLES,
            );
        }
        let mut out = vec![Vec::with_capacity(end); watched.len()];
        let (mut autumns, mut snowy) = (0usize, vec![0usize; zone_local.len()]);
        for (k, (date, day)) in dates.iter().zip(&forcing).take(end).enumerate() {
            crate::glacier_cmd::set_date(&mut basin, date);
            if let Some(s) = bodies.as_mut() {
                s.place_due(&mut basin, year_of(date), first);
            }
            let d = basin.step(day);
            for (o, &u) in out.iter_mut().zip(&watched) {
                o.push(d.outflow[u]);
            }
            if k >= cal.start && date.get(5..10) == Some("09-30") {
                autumns += 1;
                for (n, &j) in snowy.iter_mut().zip(&zone_local) {
                    if basin.columns[j].snow > PERENNIAL_SNOW_MM {
                        *n += 1;
                    }
                }
            }
        }
        Ok((out, perennial_snow(&snowy, autumns)))
    };

    let mut bounds = vector_bounds();
    // The zone's specific yield within the mean published range of its units' lithology (its
    // level is the mean over its units; each unit is held within its own range,
    // docs/modules/groundwater.md, 1.2); zones the map does not cover keep the table's bounds.
    if let Some(range) = inputs.specific_yield_range(&in_zone) {
        crate::set_bounds(&mut bounds, "specific_yield", range);
        log.push_str(&format!(
            "specific yield within {:.4} to {:.4} (mean range of the zone's lithology)\n",
            range.0, range.1
        ));
    }
    if let Some(text) = options.0.get("bounds") {
        for item in text.split(',') {
            let (key, range) = item
                .split_once('=')
                .ok_or("--bounds expects name=lo:hi,...")?;
            let (lo, hi) = range
                .split_once(':')
                .and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?)))
                .ok_or(format!("--bounds: bad range {range:?}"))?;
            let b = bounds
                .iter_mut()
                .find(|b| b.0 == key.trim())
                .ok_or(format!("--bounds: no parameter {key}"))?;
            b.1 = lo;
            b.2 = hi;
            log.push_str(&format!("bounds of {key}: {lo} to {hi}\n"));
        }
    }
    let given = crate::read_named_values(&need("params")?)?;
    let start_set = ParamSet::read(&need("params")?)?;
    let layers = start_set.basin.land.layers.clone().unwrap_or_default();
    let mut defaults = crate::assemble_cmd::parameter_vector(&need("params")?, true, true)?;
    defaults.extend(layers.calibrated());
    let mut x: Vec<f64> = bounds
        .iter()
        .zip(&defaults)
        .map(|(&(n, lo, hi), &d)| given.get(n).copied().unwrap_or(d).clamp(lo, hi))
        .collect();
    let objective_name = options
        .0
        .get("objective")
        .map_or("kge-logkge-mam7", String::as_str)
        .to_string();
    let observed: Vec<&[f64]> = chosen.iter().map(|&g| &gauges[g].observed[..]).collect();
    let score = |sims: &[Vec<f64>], range: std::ops::Range<usize>| -> f64 {
        sims.iter()
            .zip(&observed)
            .map(|(s, o)| objective_of(&objective_name, dates, s, o, range.clone()))
            .sum::<f64>()
            / sims.len() as f64
    };
    let evaluations: usize = options.get("calibrate", 0)?;
    if evaluations > 0 {
        let t = std::time::Instant::now();
        let (first, snow_units) = simulate(&decode_set(&x, &layers), cal.end)?;
        println!(
            "start objective {objective_name}: {:.4} (one evaluation {:.1} s; {snow_units} zone units with perennial snow)",
            score(&first, cal.clone()),
            t.elapsed().as_secs_f64()
        );
        let b: Vec<(f64, f64)> = bounds.iter().map(|&(_, lo, hi)| (lo, hi)).collect();
        let mut rng = calibrate::Rng::new(options.get("seed", 1)?);
        let parallel = options.parallel()?;
        let result = calibrate::dds_parallel(
            |v: &[f64]| match simulate(&decode_set(v, &layers), cal.end) {
                // Snow that never melts in the zone is a sink, not a fit.
                Ok((sims, 0)) => {
                    let k = score(&sims, cal.clone());
                    if k.is_finite() { k } else { f64::NEG_INFINITY }
                }
                _ => f64::NEG_INFINITY,
            },
            &b,
            &x,
            evaluations,
            0.2,
            &mut rng,
            parallel,
        );
        x = result.best;
        log.push_str(&format!(
            "objective {objective_name}: {:.4} after {evaluations} DDS evaluations (seed {}, batch {}, {} threads) in {:.0} s\n",
            result.best_value,
            options.get("seed", 1)?,
            parallel.batch,
            parallel.threads,
            t.elapsed().as_secs_f64()
        ));
        for ((n, lo, hi), v) in bounds.iter().zip(&x) {
            let edge = 0.02 * (hi - lo);
            if *v <= lo + edge || *v >= hi - edge {
                log.push_str(&format!("at bound: {n} = {v:.4} in [{lo}, {hi}]\n"));
            }
        }
    }

    let out = need("out")?;
    fs::create_dir_all(&out).map_err(|e| format!("{out}: {e}"))?;
    let mut text: String = bounds
        .iter()
        .zip(&x)
        .map(|((n, _, _), v)| format!("{n} = {v:.4}\n"))
        .collect();
    text.push_str(&format!("{} = 1\n{}", soil::SWITCH, layers.fixed_named()));
    fs::write(format!("{out}/params.txt"), &text).map_err(|e| e.to_string())?;
    let (sims, snow_units) = simulate(&decode_set(&x, &layers), dates.len())?;
    log.push_str(&format!(
        "zone units with perennial snow (snow on 30 September in at least half of the years): {snow_units}\n"
    ));
    let mut table = String::from("hzb,name,river,area_km2,period,kge,r,alpha,beta,nse,objective\n");
    for ((&g, s), o) in chosen.iter().zip(&sims).zip(&observed) {
        for (label, range) in [("calibration", cal.clone()), ("validation", val.clone())] {
            let (a, b): (Vec<f64>, Vec<f64>) = range
                .clone()
                .filter(|&k| o[k].is_finite())
                .map(|k| (s[k], o[k]))
                .unzip();
            let k = metrics::kge(&a, &b);
            let line = format!(
                "{},{},{},{:.0},{label},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}\n",
                gauges[g].hzb,
                gauges[g].name.replace(',', " "),
                gauges[g].river.replace(',', " "),
                gauges[g].area_km2,
                k.kge,
                k.r,
                k.alpha,
                k.beta,
                metrics::nse(&a, &b),
                objective_of(&objective_name, dates, s, o, range)
            );
            log.push_str(&format!("  {line}"));
            table.push_str(&line);
        }
    }
    log.push_str(&format!(
        "objective {objective_name}: calibration {:.4}, validation {:.4}; {:.0} s in all\nparameters:\n{text}",
        score(&sims, cal.clone()),
        score(&sims, val.clone()),
        started.elapsed().as_secs_f64()
    ));
    fs::write(format!("{out}/gauges.csv"), table).map_err(|e| e.to_string())?;
    fs::write(format!("{out}/log.txt"), &log).map_err(|e| e.to_string())?;
    println!("{}", &log[printed..]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perennial_snow_counts_units_snowy_in_half_of_the_autumns() {
        assert_eq!(perennial_snow(&[0, 15, 30, 14], 30), 2);
        assert_eq!(perennial_snow(&[3], 0), 0);
    }

    /// A zone vector written in the donor format reads back as the same parameter set, so the
    /// country model, the game package and the calibration agree on the order of the values.
    #[test]
    fn zone_vector_round_trips_through_the_parameter_file() {
        let bounds = vector_bounds();
        let x: Vec<f64> = bounds
            .iter()
            .enumerate()
            .map(|(k, (_, lo, hi))| lo + (hi - lo) * (0.1 + 0.8 * (k as f64 / bounds.len() as f64)))
            .collect();
        let mut text: String = bounds
            .iter()
            .zip(&x)
            .map(|((n, _, _), v)| format!("{n} = {v}\n"))
            .collect();
        let template = soil::SoilLayers {
            saturation_runoff_share: 0.15,
            ..soil::SoilLayers::default()
        };
        text.push_str(&format!("{} = 1\n{}", soil::SWITCH, template.fixed_named()));
        let path = std::env::temp_dir().join(format!("zone-{}.txt", std::process::id()));
        fs::write(&path, text).unwrap();
        let read = ParamSet::read(path.to_str().unwrap()).unwrap();
        fs::remove_file(&path).ok();
        let set = decode_set(&x, &template);
        assert_eq!(read.basin, set.basin);
        assert_eq!(read.aquifer, set.aquifer);
        assert_eq!(read.karst, set.karst);
        let share = |s: &ParamSet| {
            s.basin
                .land
                .layers
                .as_ref()
                .map(|l| l.saturation_runoff_share)
        };
        assert_eq!(share(&read), Some(0.15));
        assert_eq!(share(&read), share(&set));
    }

    #[test]
    fn scaled_observations_keep_the_specific_discharge() {
        let mut g = Gauge {
            hzb: String::new(),
            name: String::new(),
            river: String::new(),
            area_km2: 200.0,
            unit: 0,
            observed: vec![4.0, f64::NAN, 0.0],
        };
        scale_to_unit(&mut g, 250.0);
        assert_eq!((g.observed[0], g.observed[2]), (5.0, 0.0));
        assert!(g.observed[1].is_nan());
    }
}
