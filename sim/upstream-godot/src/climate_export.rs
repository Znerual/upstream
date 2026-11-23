//! Writes the climate files of the game package (`<package>/climate/`, read by
//! [`crate::climate_game::ClimateData`]): the configuration, the world emissions baseline, the
//! observed global temperature and CO2, the patterns of the catchment (the monthly CMIP6 ensemble
//! when the catchment has one), the player's emissions history and, if fitted, the trained weather
//! generator. The baseline tables (`world_<scenario>.csv`) and the country history
//! (`country_<ISO3>.csv`) are the output of `upstream-cli climate emissions` (pipeline step
//! `emissions`), read from [`Options::emissions`]. Run after `export_package`; see
//! `docs/modules/climate-game.md`.
//!
//! Two region tables make the perturbation of the weather exact (the chain of the offline
//! experiments, `docs/validation.md`): `heavy_share.csv`, the share of the precipitation that falls
//! on heavy days per unit and calendar month of the record in the package (closure of the
//! precipitation sensitivities on the record, [`upstream_sim::climate_delta::heavy_share_of_record`]),
//! and `land_params.csv`, the four land parameters per unit that convert the gauge corrections of
//! snow and rain ([`upstream_sim::climate_delta::Undercatch`]). Both are derived from the package
//! (`forcing.f32`, `dates.txt`, `params.txt`) and the patterns; nothing in them names a region.

use std::{fs, path::Path};

use upstream_sim::climate_delta::{PatternTable, Undercatch, heavy_share_of_record};
use upstream_sim::emissions_data::recent_share;

use crate::{
    climate_game::{ClimateConfig, ClimateData, DIR, scenario_file},
    package::{VARIABLES, f32s_from_bytes, parse_dates, parse_params},
};

/// Header of `heavy_share.csv`.
pub const HEAVY_SHARE_HEADER: &str = "unit,month,share";
/// Header of `land_params.csv`.
pub const LAND_PARAMS_HEADER: &str = "unit,snow_correction,rain_correction,t_rain,t_snow";

/// Heavy-day share of the precipitation per unit and calendar month of `forcing`
/// (`days x units x 6`, package order; `months[d]` is the month 1-12 of day `d`), with the heavy-day
/// threshold of the unit's pattern. Text of `heavy_share.csv`.
pub fn heavy_share_csv(
    patterns: &PatternTable,
    months: &[u8],
    forcing: &[f32],
    units: usize,
) -> Result<String, String> {
    if forcing.len() != months.len() * units * VARIABLES {
        return Err("forcing does not match the dates and units".into());
    }
    let mut text = format!("{HEAVY_SHARE_HEADER}\n");
    for u in 0..units {
        let ensemble = patterns
            .ensemble(&u.to_string())
            .ok_or_else(|| format!("no pattern for unit {u} and no default entry"))?;
        let share = heavy_share_of_record(
            months
                .iter()
                .enumerate()
                .map(|(d, &m)| (m, f64::from(forcing[(d * units + u) * VARIABLES]))),
            ensemble.heavy_day_mm,
        );
        for (m, v) in share.iter().enumerate() {
            text.push_str(&format!("{u},{},{v:?}\n", m + 1));
        }
    }
    Ok(text)
}

/// Heavy-day shares of every unit from the text of `heavy_share.csv`, `[unit][month - 1]`.
pub fn parse_heavy_share(text: &str, units: usize) -> Result<Vec<[f64; 12]>, String> {
    let mut out = vec![[f64::NAN; 12]; units];
    for (n, line) in text.lines().enumerate().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split(',').collect();
        let bad = || format!("heavy_share.csv line {}", n + 1);
        if f.len() != 3 {
            return Err(bad());
        }
        let unit: usize = f[0].trim().parse().map_err(|_| bad())?;
        let month: usize = f[1].trim().parse().map_err(|_| bad())?;
        let share: f64 = f[2].trim().parse().map_err(|_| bad())?;
        if unit >= units || !(1..=12).contains(&month) {
            return Err(format!("{}: unit or month out of range", bad()));
        }
        out[unit][month - 1] = share;
    }
    if out.iter().flatten().any(|v| v.is_nan()) {
        return Err("heavy_share.csv does not cover every unit and month".into());
    }
    Ok(out)
}

/// Text of `land_params.csv`: the four land parameters of every unit.
pub fn land_params_csv(land: &[Undercatch]) -> String {
    let mut text = format!("{LAND_PARAMS_HEADER}\n");
    for (u, l) in land.iter().enumerate() {
        text.push_str(&format!(
            "{u},{:?},{:?},{:?},{:?}\n",
            l.snow_correction, l.rain_correction, l.t_rain, l.t_snow
        ));
    }
    text
}

/// Land parameters of every unit from the text of `land_params.csv`.
pub fn parse_land_params(text: &str, units: usize) -> Result<Vec<Undercatch>, String> {
    let mut out: Vec<Option<Undercatch>> = vec![None; units];
    for (n, line) in text.lines().enumerate().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let bad = || format!("land_params.csv line {}", n + 1);
        let f: Vec<f64> = line
            .split(',')
            .map(|v| v.trim().parse::<f64>())
            .collect::<Result<_, _>>()
            .map_err(|_| bad())?;
        if f.len() != 5 || f[0] < 0.0 || f[0] as usize >= units {
            return Err(bad());
        }
        out[f[0] as usize] = Some(Undercatch {
            snow_correction: f[1],
            rain_correction: f[2],
            t_rain: f[3],
            t_snow: f[4],
        });
    }
    out.into_iter()
        .enumerate()
        .map(|(u, v)| v.ok_or_else(|| format!("land_params.csv has no row for unit {u}")))
        .collect()
}

/// Inputs of [`export`].
pub struct Options {
    /// Catchment directory of the pipeline (`weather/params.txt`, `climate/patterns-monthly.csv` or
    /// `climate/patterns.csv`).
    pub catchment: String,
    /// Directory with `common/` and `<region>/`.
    pub regions: String,
    pub region: String,
    /// Directory with the processed emissions tables (`data/processed/emissions`).
    pub emissions: String,
    /// Package directory.
    pub out: String,
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// Copies and assembles the climate files; returns a summary line.
pub fn export(o: &Options) -> Result<String, String> {
    let catchment = Path::new(&o.catchment);
    let common = Path::new(&o.regions).join("common");
    let region = Path::new(&o.regions).join(&o.region);
    let out = Path::new(&o.out).join(DIR);
    fs::create_dir_all(&out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;

    // The player's share of the world emissions comes from the country table (`share_years` mean).
    let region_toml: toml::Table = read(&region.join("region.toml"))?
        .parse()
        .map_err(|e| format!("region.toml: {e}"))?;
    let emissions = region_toml.get("emissions");
    let iso3 = emissions
        .and_then(|t| t.get("iso3"))
        .and_then(toml::Value::as_str)
        .ok_or("region.toml has no [emissions] iso3 (ISO 3166 alpha-3 code of the country)")?;
    let mut config = read(&common.join("climate_game.toml"))?;
    let emissions_dir = Path::new(&o.emissions);
    let country_table = read(&emissions_dir.join(format!("country_{iso3}.csv")))?;
    let years = toml::from_str::<toml::Table>(&config)
        .map_err(|e| format!("climate_game.toml: {e}"))?
        .get("player")
        .and_then(|t| t.get("share_years"))
        .and_then(toml::Value::as_integer)
        .ok_or("climate_game.toml has no [player] share_years")?;
    let share = recent_share(&country_table, years as usize)?;
    config.push_str(&format!("\n[region]\nplayer_share = {share}\n"));
    let parsed: ClimateConfig =
        toml::from_str(&config).map_err(|e| format!("climate_game.toml: {e}"))?;

    let write = |name: &str, text: &str| {
        fs::write(out.join(name), text)
            .map_err(|e| format!("cannot write {}: {e}", out.join(name).display()))
    };
    write("config.toml", &config)?;
    for id in &parsed.scenario.available {
        write(
            &scenario_file(id),
            &read(&emissions_dir.join(format!("world_{id}.csv")))?,
        )?;
    }
    write("gmt_observed.csv", &read(&common.join("gmt_observed.csv"))?)?;
    write("co2_observed.csv", &read(&common.join("co2_observed.csv"))?)?;
    write("player_emissions.csv", &country_table)?;
    // The monthly ensemble (totals, temperatures, humidity, radiation and wind of many CMIP6 models)
    // replaces the daily-model patterns where the catchment has it; the file keeps the name.
    let monthly = catchment.join("climate/patterns-monthly.csv");
    let pattern_file = if monthly.exists() {
        monthly
    } else {
        catchment.join("climate/patterns.csv")
    };
    let patterns_text = read(&pattern_file)?;
    write("patterns.csv", &patterns_text)?;
    let tables = write_perturbation_tables(&patterns_text, Path::new(&o.out), &out)?;
    let weather = catchment.join("weather/params.txt");
    let with_generator = weather.exists();
    if with_generator {
        write("weather_params.txt", &read(&weather)?)?;
    }
    // The files must read back.
    ClimateData::read(Path::new(&o.out))?.ok_or("climate directory missing after export")?;
    Ok(format!(
        "wrote climate files to {}: patterns {}, {tables}, player share {share}, weather generator {}",
        out.display(),
        pattern_file.display(),
        if with_generator {
            "included"
        } else {
            "missing (the campaign ends with the record)"
        }
    ))
}

/// Writes `heavy_share.csv` and `land_params.csv` from the package in `package` into `out`; returns a
/// description. A package without forcing or parameters (an old one) gets neither file, and the game
/// then perturbs without the closure and the conservation (it says so when it loads).
fn write_perturbation_tables(
    patterns_text: &str,
    package: &Path,
    out: &Path,
) -> Result<String, String> {
    let files = (
        package.join("forcing.f32"),
        package.join("dates.txt"),
        package.join("params.txt"),
    );
    if !(files.0.exists() && files.1.exists() && files.2.exists()) {
        return Ok("no heavy-day shares or land parameters (package without forcing)".into());
    }
    let dates = parse_dates(&read(&files.1)?)?;
    let forcing =
        f32s_from_bytes(&fs::read(&files.0).map_err(|e| format!("cannot read forcing.f32: {e}"))?)?;
    let per_day = forcing.len() / dates.len();
    if forcing.len() != per_day * dates.len() || per_day % VARIABLES != 0 {
        return Err("forcing.f32 does not match dates.txt".into());
    }
    let units = per_day / VARIABLES;
    let months: Vec<u8> = dates.iter().map(|d| d.month as u8).collect();
    let table = PatternTable::parse(patterns_text)?;
    let params = parse_params(&read(&files.2)?)?;
    let land = vec![
        Undercatch {
            snow_correction: params.basin.land.snow_correction,
            rain_correction: params.basin.land.rain_correction,
            t_rain: params.basin.land.t_rain,
            t_snow: params.basin.land.t_snow,
        };
        units
    ];
    fs::write(
        out.join("heavy_share.csv"),
        heavy_share_csv(&table, &months, &forcing, units)?,
    )
    .map_err(|e| format!("cannot write heavy_share.csv: {e}"))?;
    fs::write(out.join("land_params.csv"), land_params_csv(&land))
        .map_err(|e| format!("cannot write land_params.csv: {e}"))?;
    Ok(format!(
        "heavy-day shares and land parameters of {units} units over {} days",
        dates.len()
    ))
}
