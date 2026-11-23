//! Runs one land column over a daily forcing series.
//!
//! Usage: `upstream-cli <forcing.csv> <latitude_deg>`
//!
//! Input CSV columns, with a header line: `date,precipitation_mm,t_min_c,t_max_c`,
//! date as `YYYY-MM-DD`. Output CSV goes to stdout, one line per day.

use std::{env, fs, process};

use upstream_sim::{land, pet};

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

fn run(path: &str, latitude: f64) -> Result<(), String> {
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

fn main() {
    let args: Vec<String> = env::args().collect();
    let (Some(path), Some(lat)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: upstream-cli <forcing.csv> <latitude_deg>");
        process::exit(2);
    };
    let result = lat
        .parse::<f64>()
        .map_err(|e| format!("bad latitude {lat:?}: {e}"))
        .and_then(|lat| run(path, lat));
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
