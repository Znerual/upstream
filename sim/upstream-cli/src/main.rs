//! Command-line runner for the simulation.
//!
//! - `upstream-cli column <forcing.csv> <latitude_deg>`: one land column over a daily
//!   forcing series with header `date,precipitation_mm,t_min_c,t_max_c`; daily output
//!   CSV on stdout.
//! - `upstream-cli bands <dir> <latitude_deg> [warmup_years]`: elevation-band catchment
//!   from the pipeline output in `<dir>` (`bands.csv`, `forcing_bands.csv`,
//!   `discharge.csv`); prints goodness of fit against observed runoff and writes
//!   `<dir>/simulated.csv`.

use std::{collections::BTreeMap, env, fs, process};

use upstream_sim::{catchment, land, metrics, pet};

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

fn run_bands(dir: &str, latitude: f64, warmup_years: i32) -> Result<(), String> {
    let mut bands = Vec::new();
    let mut band_index = BTreeMap::new();
    for row in read_csv(&format!("{dir}/bands.csv"))? {
        band_index.insert(row["band"].clone(), bands.len());
        bands.push(catchment::Band {
            fraction: field(&row, "fraction")?,
            mean_elevation_m: field(&row, "mean_elevation_m")?,
        });
    }

    // Forcing per date, one entry per band in band order.
    let mut forcing: BTreeMap<String, Vec<Option<land::Forcing>>> = BTreeMap::new();
    for row in read_csv(&format!("{dir}/forcing_bands.csv"))? {
        let date = row["date"].clone();
        let i = *band_index
            .get(&row["band"])
            .ok_or(format!("unknown band {}", row["band"]))?;
        let (t_min, t_max) = (field(&row, "t_min_c")?, field(&row, "t_max_c")?);
        let entry = forcing
            .entry(date.clone())
            .or_insert_with(|| vec![None; bands.len()]);
        entry[i] = Some(land::Forcing {
            precipitation: field(&row, "precipitation_mm")?,
            temperature: 0.5 * (t_min + t_max),
            pet: pet::hargreaves(t_min, t_max, latitude, day_of_year(&date)?),
        });
    }
    let observed: BTreeMap<String, f64> = read_csv(&format!("{dir}/discharge.csv"))?
        .iter()
        .map(|row| Ok((row["date"].clone(), field(row, "runoff_mm")?)))
        .collect::<Result<_, String>>()?;

    let params = land::Params::default();
    let initial = land::State {
        soil: 0.5 * params.field_capacity,
        ..land::State::default()
    };
    let mut model = catchment::Catchment::new(bands, params, initial);
    let first_year: i32 = forcing.keys().next().ok_or("no forcing")?[..4]
        .parse()
        .unwrap_or(0);

    let mut out = String::from("date,precipitation,snow,et,runoff_sim,runoff_obs\n");
    let (mut sim, mut obs) = (Vec::new(), Vec::new());
    let mut yearly: BTreeMap<i32, [f64; 4]> = BTreeMap::new();
    for (date, day) in &forcing {
        let day: Vec<land::Forcing> = day
            .iter()
            .map(|f| f.ok_or(format!("{date}: band missing")))
            .collect::<Result<_, _>>()?;
        let p: f64 = day
            .iter()
            .zip(&model.bands)
            .map(|(f, b)| b.fraction * f.precipitation)
            .sum();
        let flux = model.step(&day);
        let q_obs = observed.get(date).copied().unwrap_or(f64::NAN);
        out.push_str(&format!(
            "{date},{p:.3},{:.2},{:.3},{:.4},{q_obs:.4}\n",
            model.snow(),
            flux.evapotranspiration,
            flux.runoff()
        ));
        let year: i32 = date[..4].parse().unwrap_or(0);
        if year >= first_year + warmup_years {
            sim.push(flux.runoff());
            obs.push(q_obs);
            let y = yearly.entry(year).or_default();
            y[0] += p;
            y[1] += flux.evapotranspiration;
            y[2] += flux.runoff();
            y[3] += if q_obs.is_finite() { q_obs } else { 0.0 };
        }
    }
    fs::write(format!("{dir}/simulated.csv"), out).map_err(|e| e.to_string())?;

    let n = yearly.len() as f64;
    let avg = |i: usize| yearly.values().map(|v| v[i]).sum::<f64>() / n;
    let k = metrics::kge(&sim, &obs);
    println!(
        "evaluation: {} years after {warmup_years} warm-up years",
        yearly.len()
    );
    println!(
        "mean annual: P {:.0} mm, ET {:.0} mm, Q sim {:.0} mm, Q obs {:.0} mm",
        avg(0),
        avg(1),
        avg(2),
        avg(3)
    );
    println!("daily NSE {:.3}", metrics::nse(&sim, &obs));
    println!(
        "daily KGE {:.3} (r {:.3}, alpha {:.3}, beta {:.3})",
        k.kge, k.r, k.alpha, k.beta
    );
    let log = |v: &[f64]| v.iter().map(|x| (x + 0.01).ln()).collect::<Vec<_>>();
    println!(
        "daily NSE of log flow {:.3}",
        metrics::nse(&log(&sim), &log(&obs))
    );
    Ok(())
}

fn usage() -> ! {
    eprintln!("usage: upstream-cli column <forcing.csv> <latitude_deg>");
    eprintln!("       upstream-cli bands <dir> <latitude_deg> [warmup_years]");
    process::exit(2);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let latitude = |i: usize| -> Result<f64, String> {
        let text = args.get(i).ok_or("missing latitude")?;
        text.parse::<f64>()
            .map_err(|e| format!("bad latitude {text:?}: {e}"))
    };
    let result = match (args.get(1).map(String::as_str), args.get(2)) {
        (Some("column"), Some(path)) => latitude(3).and_then(|lat| run_column(path, lat)),
        (Some("bands"), Some(dir)) => {
            let warmup = args.get(4).and_then(|w| w.parse().ok()).unwrap_or(2);
            latitude(3).and_then(|lat| run_bands(dir, lat, warmup))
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
