//! `upstream-cli country glaciers --variants FILE --variants-out DIR`: many parameter sets of the
//! temperature-index glacier layer on the country's glaciers in one process.
//!
//! The response of the glaciers to warming depends on the melt factors, on the geometry of the bands and
//! on the precipitation factor per glacier, which is fitted again for every set. Reading the country's
//! forcing takes longer than the glaciers themselves, so the sets share it and run in parallel
//! (`--threads N`, default 3).
//!
//! Every line of FILE is `name key=value ...` (`#` starts a comment). Keys, all optional, else the value of the
//! glacier donor:
//!
//! - `ice`, `snow`: degree-day factors, mm K-1 day-1; `melt`: melt threshold, degrees C; `snowmelt`: that of the snow alone; `gradient`:
//!   precipitation gradient, per m; `lapse`: temperature lapse rate, K per m; `firn`: 0 or 1; `exponent`
//!   ([`upstream_sim::glacier::GlacierParams::band_area_exponent`]) and `even`
//!   ([`upstream_sim::glacier::GlacierParams::even_thinning`]);
//! - `dark`, `season`, `recouple`: feedbacks of the ice surface ([`upstream_sim::glacier_feedback`]);
//! - `phase`: shift of the temperatures between which snow turns to rain, K;
//! - `bands`: band table instead of `--glaciers`;
//! - `fit`: 1 fits the precipitation factors (options of `--fit-date`), 0 (default) takes those of the table;
//! - `factor-season`, `factor-range`, `fit-melt`, `accumulation-profile`,
//!   `prior-spread`, `also-date`, `also-grid`, `geodetic`, `geodetic-years`: as the options of `--fit-date`, for this set;
//! - `hold`: year until which the geometry is held.
//!
//! `--future CSV` continues every set after the record: one line per year, `year,source_year,dt_01..dt_12,p_01..p_12`, a
//! year of the record with the temperature (K, per month) added and the precipitation multiplied. The year
//! ends of these years join the output.
//!
//! Output per set: `DIR/<name>.csv` (balance and area per outline and year end, as `--history-out`),
//! `DIR/<name>.bands.csv` (bands with ice at the year ends of `--band-years`, comma separated, with the balance of the year
//! that ended), with `--snow-day MM-DD` `DIR/<name>.snow.csv` (snow of every band on that day of the record, the winter
//! balance when it is the end of the winter) and, with a fit,
//! `DIR/<name>/` with the table and the factors. `pipeline/glacier_response.py` compares them with the records.

use std::collections::BTreeMap;
use std::fs;

use rayon::prelude::*;
use upstream_sim::glacier_layer::{self, GlacierLayer, GlacierYearEnd};
use upstream_sim::snow::MeltModel;

use crate::Options;
use crate::country_glaciers::{fit_balance, history_with};
use crate::country_model::Inputs;

/// Applies the keys of one line to a copy of the donor's layer.
fn apply(layer: &GlacierLayer, keys: &BTreeMap<String, String>) -> Result<GlacierLayer, String> {
    let mut l = layer.clone();
    let number = |k: &str| -> Result<Option<f64>, String> {
        keys.get(k)
            .map(|v| v.parse().map_err(|_| format!("bad {k}={v}")))
            .transpose()
    };
    let MeltModel::DegreeDay {
        factor: donor_snow,
        t_melt: donor_melt,
    } = l.index_params.snow.melt
    else {
        return Err("--variants needs a temperature-index donor".into());
    };
    let snow = number("snow")?.unwrap_or(donor_snow);
    let t_melt = number("melt")?.unwrap_or(donor_melt);
    let ice = number("ice")?.unwrap_or(l.index_params.ice.temp_factor);
    l.index_params.snow.melt = MeltModel::DegreeDay {
        factor: snow,
        t_melt: number("snowmelt")?.unwrap_or(t_melt),
    };
    l.index_params.ice.temp_factor = ice;
    l.index_params.ice.t_threshold = t_melt;
    let firn = number("firn")?.map_or(l.index_params.ice.firn_melt_ratio.is_some(), |v| v > 0.5);
    l.index_params.ice.firn_melt_ratio = None;
    l.params.ice.firn_melt_ratio = None;
    if firn {
        glacier_layer::enable_firn(&mut l, snow, ice);
    }
    let (exponent, even) = (number("exponent")?, number("even")?);
    let feedback = [number("dark")?, number("season")?, number("recouple")?];
    let (gradient, lapse) = (number("gradient")?, number("lapse")?);
    for p in [&mut l.params, &mut l.index_params] {
        p.band_area_exponent = exponent.unwrap_or(p.band_area_exponent);
        let f = &mut p.feedback;
        f.darkening = feedback[0].unwrap_or(f.darkening);
        f.season = feedback[1].unwrap_or(f.season);
        f.recoupling = feedback[2].unwrap_or(f.recoupling);
        p.even_thinning = even.unwrap_or(p.even_thinning);
        p.precipitation_gradient = gradient.unwrap_or(p.precipitation_gradient);
        p.lapse_rate = lapse.unwrap_or(p.lapse_rate);
    }
    if let Some(shift) = number("phase")? {
        l.index_params.snow.t_rain += shift;
        l.index_params.snow.t_snow += shift;
    }
    if let Some(y) = number("hold")? {
        l.survey_year = Some(y as i32);
    }
    Ok(l)
}

/// A year after the record: a year of the record, warmer and with other precipitation per month.
struct FutureYear {
    year: i32,
    source: i32,
    add_k: [f64; 12],
    times: [f64; 12],
}

fn read_future(path: &str) -> Result<Vec<FutureYear>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    text.lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let v: Vec<f64> = l
                .split(',')
                .map(|x| {
                    x.trim()
                        .parse()
                        .map_err(|_| format!("{path}: {x} is not a number"))
                })
                .collect::<Result<_, _>>()?;
            if v.len() != 26 {
                return Err(format!("{path}: 26 columns expected, {} found", v.len()));
            }
            Ok(FutureYear {
                year: v[0] as i32,
                source: v[1] as i32,
                add_k: std::array::from_fn(|m| v[2 + m]),
                times: std::array::from_fn(|m| v[14 + m]),
            })
        })
        .collect()
}

/// Continues `layer` through the years of `future` and appends their year ends to `ends`.
fn run_future(
    layer: &mut GlacierLayer,
    inputs: &Inputs,
    future: &[FutureYear],
    ends: &mut Vec<(String, GlacierYearEnd)>,
    mut at_end: impl FnMut(&str, &GlacierLayer),
) -> Result<(), String> {
    let units: Vec<usize> = (0..layer.glaciers.len())
        .filter(|&u| layer.glaciers[u].is_some())
        .collect();
    for f in future {
        let days: Vec<usize> = (0..inputs.dates.len())
            .filter(|&d| crate::year_of(&inputs.dates[d]) == f.source)
            .collect();
        if days.is_empty() {
            return Err(format!("--future: {} is not in the record", f.source));
        }
        layer.set_year(f.year);
        for d in days {
            let date = &inputs.dates[d];
            let doy = crate::glacier_cmd::calendar_day(date);
            if doy == layer.year_start_doy && !date.ends_with("02-29") {
                let date = format!("{}{}", f.year, &date[4..]);
                let (_, end) = layer.end_of_year();
                at_end(&date, layer);
                ends.push((date, end));
            }
            let month: usize = date[5..7].parse().map_err(|_| format!("bad date {date}"))?;
            for &u in &units {
                let mut day = inputs.forcing[d][u];
                day.temperature += f.add_k[month - 1];
                day.precipitation *= f.times[month - 1];
                layer.step_unit(u, &day, None, doy);
            }
        }
    }
    Ok(())
}

/// Runs every line of `--variants`.
pub fn run(inputs: &Inputs, options: &Options, layer: &GlacierLayer) -> Result<(), String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("--variants needs --{k}"))
    };
    let path = need("variants")?;
    let dir = need("variants-out")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let years: Vec<String> = options
        .0
        .get("band-years")
        .map(|v| v.split(',').map(|y| y.trim().to_string()).collect())
        .unwrap_or_default();
    let future = match options.0.get("future") {
        Some(f) => read_future(f)?,
        None => Vec::new(),
    };
    let snow_day = options.0.get("snow-day").map(String::as_str);
    let text = fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    let lines: Vec<(String, BTreeMap<String, String>)> = text
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .map(|l| {
            let mut words = l.split_whitespace();
            let name = words.next().unwrap_or("").to_string();
            let keys = words
                .map(|w| {
                    w.split_once('=')
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                        .ok_or(format!("{path}: {w} is not key=value"))
                })
                .collect::<Result<_, _>>()?;
            Ok((name, keys))
        })
        .collect::<Result<_, String>>()?;
    let one = |(name, keys): &(String, BTreeMap<String, String>)| -> Result<(), String> {
        let mut l = apply(layer, keys)?;
        let mut own = options.0.clone();
        if let Some(bands) = keys.get("bands") {
            own.insert("glaciers".into(), bands.clone());
        }
        for k in [
            "factor-season",
            "factor-range",
            "fit-melt",
            "accumulation-profile",
            "prior-spread",
            "also-date",
            "also-grid",
            "geodetic",
            "geodetic-years",
        ] {
            if let Some(v) = keys.get(k) {
                own.insert(k.into(), v.clone());
            }
        }
        let rows = if keys.get("fit").is_some_and(|v| v != "0") {
            own.insert("fit-out".into(), format!("{dir}/{name}"));
            let date = need("fit-date")?;
            fit_balance(inputs, &Options(own), &l, &date, None)?
        } else {
            let table = own.get("glaciers").cloned().unwrap_or_default();
            let mut rows = glacier_layer::parse_band_rows(
                &fs::read_to_string(&table).map_err(|e| format!("{table}: {e}"))?,
            )?;
            glacier_layer::fill_thickness(&mut rows, glacier_layer::ThicknessShape::Plastic)?;
            rows
        };
        l.replace_glaciers(&rows)?;
        let mut bands = String::from("date,outline,elevation_m,area_km2,thickness_m,balance_mm\n");
        let mut snow = String::from("date,outline,elevation_m,area_km2,snow_mm\n");
        let mut keep = |date: &str, l: &GlacierLayer| {
            if snow_day.is_some_and(|day| date.ends_with(day)) {
                for b in l.glaciers.iter().flatten().flat_map(|g| &g.bands) {
                    if b.area_km2 > 0.0 {
                        snow.push_str(&format!(
                            "{date},{},{:.1},{:.5},{:.0}\n",
                            l.outline_ids
                                .get(b.outline as usize)
                                .map_or("", String::as_str),
                            b.elevation_m,
                            b.area_km2,
                            b.snow.water()
                        ));
                    }
                }
                return;
            }
            if years.iter().any(|y| date.starts_with(y.as_str())) {
                for b in l.glaciers.iter().flatten().flat_map(|g| &g.bands) {
                    if b.area_km2 > 0.0 {
                        bands.push_str(&format!(
                            "{date},{},{:.1},{:.5},{:.2},{:.0}\n",
                            l.outline_ids
                                .get(b.outline as usize)
                                .map_or("", String::as_str),
                            b.elevation_m,
                            b.area_km2,
                            b.ice_thickness_m,
                            b.balance_history_mm[upstream_sim::glacier::FIRN_YEARS - 1]
                        ));
                    }
                }
            }
        };
        let mut ends = history_with(
            &mut l,
            inputs,
            inputs.dates.len(),
            None,
            snow_day,
            &mut keep,
        )?;
        run_future(&mut l, inputs, &future, &mut ends, &mut keep)?;
        fs::write(
            format!("{dir}/{name}.csv"),
            crate::country_glaciers::history_csv(&ends),
        )
        .map_err(|e| e.to_string())?;
        if snow_day.is_some() {
            fs::write(format!("{dir}/{name}.snow.csv"), snow).map_err(|e| e.to_string())?;
        }
        fs::write(format!("{dir}/{name}.bands.csv"), bands).map_err(|e| e.to_string())
    };
    rayon::ThreadPoolBuilder::new()
        .num_threads(options.get("threads", 3)?)
        .build()
        .map_err(|e| e.to_string())?
        .install(|| lines.par_iter().try_for_each(one))
}
