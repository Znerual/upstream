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
//! Options: `--pet pm|hargreaves` (default pm if the forcing has humidity, radiation and
//! wind), `--params FILE`, `--from YEAR` (first simulated year), `--cal Y0-Y1`,
//! `--val Y0-Y1`, `--evals N`, `--seed N`.

use std::{collections::BTreeMap, env, fs, process};

use upstream_sim::{calibrate, catchment, land, metrics, pet};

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
    land::State {
        soil: 0.5 * params.field_capacity,
        lower: 50.0,
        ..land::State::default()
    }
}

fn scores(sim: &[f64], obs: &[f64]) -> String {
    let k = metrics::kge(sim, obs);
    let log = |v: &[f64]| v.iter().map(|x| (x + 0.01).ln()).collect::<Vec<_>>();
    format!(
        "KGE {:.3} (r {:.3}, alpha {:.3}, beta {:.3}), NSE {:.3}, NSE(log) {:.3}",
        k.kge,
        k.r,
        k.alpha,
        k.beta,
        metrics::nse(sim, obs),
        metrics::nse(&log(sim), &log(obs))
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
        .map(|(name, _, _)| {
            values
                .get(name)
                .copied()
                .ok_or(format!("{path}: missing {name}"))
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

fn usage() -> ! {
    eprintln!("usage: upstream-cli column <forcing.csv> <latitude_deg>");
    eprintln!(
        "       upstream-cli bands <dir> <latitude_deg> [--pet pm|hargreaves] [--params FILE] [--from YEAR] [--warmup N]"
    );
    eprintln!(
        "       upstream-cli calibrate <dir> <latitude_deg> [--pet ...] [--cal Y0-Y1] [--val Y0-Y1] [--evals N] [--seed N] [--from YEAR]"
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
    use super::day_of_year;

    #[test]
    fn day_of_year_handles_leap_years() {
        assert_eq!(day_of_year("2023-03-01").unwrap(), 60);
        assert_eq!(day_of_year("2024-03-01").unwrap(), 61);
        assert_eq!(day_of_year("1900-12-31").unwrap(), 365);
        assert_eq!(day_of_year("2000-12-31").unwrap(), 366);
        assert!(day_of_year("2024-13-01").is_err());
    }
}
