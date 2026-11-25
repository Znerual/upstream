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

use std::{collections::BTreeMap, fs, path::Path};

use upstream_sim::climate_delta::{PatternTable, Undercatch, heavy_share_of_record};
use upstream_sim::emissions_data::{recent_share, recent_shares};

use crate::{
    climate_game::{
        ClimateConfig, ClimateData, DIR, WEATHER_DOWNSCALE_FILE, WEATHER_FILE, WEATHER_TEXT_FILE,
        scenario_file,
    },
    package::{VARIABLES, f32s_from_bytes, parse_dates, parse_params},
    package_manifest,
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

/// Shares of the world's greenhouse-gas emissions of the AI groups (`[[ai]]` of `climate_game.toml`),
/// `(id, share, countries)` in the order of the table. A group lists its countries by PRIMAP-hist area
/// code in `members`, or names a list of the region in `region_members` (a key of `[emissions]` in
/// `region.toml`, for example `neighbours`); `members = "rest"` takes what the player (`player`, the
/// region's `iso3`, with `player_share`) and the other groups leave. A country counts in the first group
/// that lists it and never in a group when it is the player's. `shares` are the recent shares of every
/// area ([`recent_shares`] of `countries.csv`).
pub fn ai_shares(
    config: &toml::Table,
    region_emissions: Option<&toml::Value>,
    shares: &BTreeMap<String, f64>,
    player: &str,
    player_share: f64,
) -> Result<Vec<(String, f64, usize)>, String> {
    let groups = config
        .get("ai")
        .and_then(toml::Value::as_array)
        .ok_or("climate_game.toml has no [[ai]] groups")?;
    let mut taken = vec![player.to_string()];
    let mut out = Vec::new();
    let mut rest = None;
    for g in groups {
        let id = g
            .get("id")
            .and_then(toml::Value::as_str)
            .ok_or("[[ai]] without id")?;
        let list = match (g.get("members"), g.get("region_members")) {
            (Some(toml::Value::String(r)), None) if r == "rest" => {
                if rest.replace(out.len()).is_some() {
                    return Err("more than one [[ai]] group with members = \"rest\"".into());
                }
                out.push((id.to_string(), 0.0, 0));
                continue;
            }
            (Some(toml::Value::Array(a)), None) => a.clone(),
            (None, Some(toml::Value::String(key))) => region_emissions
                .and_then(|e| e.get(key))
                .and_then(toml::Value::as_array)
                .cloned()
                .ok_or_else(|| format!("[[ai]] {id}: region.toml has no [emissions] {key}"))?,
            _ => {
                return Err(format!(
                    "[[ai]] {id}: give members (a list of PRIMAP-hist codes or \"rest\") or region_members"
                ));
            }
        };
        let (mut share, mut n) = (0.0, 0);
        for m in &list {
            let code = m
                .as_str()
                .ok_or_else(|| format!("[[ai]] {id}: members must be strings"))?;
            if taken.iter().any(|t| t == code) {
                continue;
            }
            share += shares
                .get(code)
                .ok_or_else(|| format!("[[ai]] {id}: no emissions for {code} in countries.csv"))?;
            n += 1;
            taken.push(code.to_string());
        }
        out.push((id.to_string(), share, n));
    }
    if let Some(k) = rest {
        let listed: f64 = out.iter().map(|g| g.1).sum();
        let remainder = 1.0 - player_share - listed;
        if remainder < 0.0 {
            return Err("the AI groups and the player exceed the world total".into());
        }
        let countries = shares
            .keys()
            .filter(|a| a.len() == 3 && *a != "EARTH" && *a != "LDC");
        out[k].1 = remainder;
        out[k].2 = countries.filter(|a| !taken.contains(a)).count();
    }
    Ok(out)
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
    package_manifest::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// Pattern table of the catchment for the region's precipitation source: the regional-model copy
/// (`patterns-monthly-cordex.csv`) for `"euro-cordex"`, else the monthly CMIP6 ensemble
/// (`patterns-monthly.csv`), else the daily-model table (`patterns.csv`).
pub fn pattern_file(
    catchment: &Path,
    precipitation_source: &str,
) -> Result<std::path::PathBuf, String> {
    let climate = catchment.join("climate");
    // The table taken depends on which files exist: one that appears later makes the package stale.
    for name in [
        "patterns-monthly-cordex.csv",
        "patterns-monthly.csv",
        "patterns.csv",
    ] {
        package_manifest::note_absent(&climate.join(name));
    }
    match precipitation_source {
        "euro-cordex" => {
            let regional = climate.join("patterns-monthly-cordex.csv");
            if regional.exists() {
                Ok(regional)
            } else {
                Err(format!(
                    "precipitation_source = \"euro-cordex\" but {} is missing (run the climate_patterns step)",
                    regional.display()
                ))
            }
        }
        "cmip6" => {
            let monthly = climate.join("patterns-monthly.csv");
            Ok(if monthly.exists() {
                monthly
            } else {
                climate.join("patterns.csv")
            })
        }
        other => Err(format!(
            "unknown [climate_patterns] precipitation_source {other:?} (cmip6 or euro-cordex)"
        )),
    }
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
    // The AI groups' shares from the table of every area, over the same years.
    let all = recent_shares(&read(&emissions_dir.join("countries.csv"))?, years as usize)?;
    let groups = ai_shares(
        &toml::from_str(&config).map_err(|e| format!("climate_game.toml: {e}"))?,
        emissions,
        &all,
        iso3,
        share,
    )?;
    let listed: Vec<String> = groups
        .iter()
        .map(|(id, s, _)| format!("{id} = {s}"))
        .collect();
    config.push_str(&format!(
        "\n[region]\nplayer_share = {share}\nai_shares = {{ {} }}\n",
        listed.join(", ")
    ));
    let parsed: ClimateConfig =
        toml::from_str(&config).map_err(|e| format!("climate_game.toml: {e}"))?;

    let write = |name: &str, text: &str| {
        package_manifest::write(out.join(name), text)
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
    // replaces the daily-model patterns where the catchment has it; the file keeps the name. With
    // `[climate_patterns] precipitation_source = "euro-cordex"` the copy whose total precipitation
    // comes from the regional models (`patterns-monthly-cordex.csv`) is taken instead.
    let precipitation_source = region_toml
        .get("climate_patterns")
        .and_then(|t| t.get("precipitation_source"))
        .and_then(toml::Value::as_str)
        .unwrap_or("cmip6");
    let pattern_file = pattern_file(catchment, precipitation_source)?;
    let patterns_text = read(&pattern_file)?;
    write("patterns.csv", &patterns_text)?;
    let tables = write_perturbation_tables(&patterns_text, Path::new(&o.out), &out)?;
    // Weather generator: the compact form of the fit (`weather/generator.bin`), or one converted
    // from the text parameters of an older fit; the package carries only the compact form.
    let generator_file = catchment.join("weather/generator.bin");
    let text_file = catchment.join("weather/params.txt");
    package_manifest::note_absent(&generator_file);
    let generator_bytes = if generator_file.exists() {
        Some(
            package_manifest::read(&generator_file)
                .map_err(|e| format!("cannot read {}: {e}", generator_file.display()))?,
        )
    } else {
        package_manifest::note_absent(&text_file);
        if text_file.exists() {
            let g = upstream_sim::weather::binary::load_generator(read(&text_file)?.as_bytes())?;
            let mut bytes = Vec::new();
            upstream_sim::weather::binary::write_generator(&g, &mut bytes)
                .map_err(|e| e.to_string())?;
            Some(bytes)
        } else {
            None
        }
    };
    let with_generator = generator_bytes.is_some();
    let _ = fs::remove_file(out.join(WEATHER_TEXT_FILE));
    if let Some(bytes) = generator_bytes {
        // The file must load as a generator before it goes into the package.
        upstream_sim::weather::binary::read_generator(&bytes)?;
        package_manifest::write(out.join(WEATHER_FILE), &bytes)
            .map_err(|e| format!("cannot write {}: {e}", out.join(WEATHER_FILE).display()))?;
    } else {
        let _ = fs::remove_file(out.join(WEATHER_FILE));
    }
    // A generator of a coarser network of the same domain comes with the change factors to the
    // package's units (`weather/downscale.csv`, `upstream-cli weather downscale`).
    let downscale_file = catchment.join("weather/downscale.csv");
    package_manifest::note_absent(&downscale_file);
    if with_generator && downscale_file.exists() {
        let text = read(&downscale_file)?;
        upstream_sim::weather::downscale::Downscale::from_csv(&text)?;
        package_manifest::write(out.join(WEATHER_DOWNSCALE_FILE), text.as_bytes()).map_err(
            |e| {
                format!(
                    "cannot write {}: {e}",
                    out.join(WEATHER_DOWNSCALE_FILE).display()
                )
            },
        )?;
    } else {
        let _ = fs::remove_file(out.join(WEATHER_DOWNSCALE_FILE));
    }
    // The files must read back.
    ClimateData::read(Path::new(&o.out))?.ok_or("climate directory missing after export")?;
    Ok(format!(
        "wrote climate files to {}: patterns {}, {tables}, player share {share}, AI groups {}, weather generator {}",
        out.display(),
        pattern_file.display(),
        groups
            .iter()
            .map(|(id, s, n)| format!("{id} {:.4} ({n} countries)", s))
            .collect::<Vec<_>>()
            .join(", "),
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
    // Every calibration fits one value of the four parameters per catchment, applied in every unit
    // (docs/modules/climate-game.md); the table is per unit for a calibration that differs by unit.
    let land = vec![
        Undercatch {
            snow_correction: params.basin.land.snow_correction,
            rain_correction: params.basin.land.rain_correction,
            t_rain: params.basin.land.t_rain,
            t_snow: params.basin.land.t_snow,
        };
        units
    ];
    package_manifest::write(
        out.join("heavy_share.csv"),
        heavy_share_csv(&table, &months, &forcing, units)?,
    )
    .map_err(|e| format!("cannot write heavy_share.csv: {e}"))?;
    package_manifest::write(out.join("land_params.csv"), land_params_csv(&land))
        .map_err(|e| format!("cannot write land_params.csv: {e}"))?;
    Ok(format!(
        "heavy-day shares and land parameters of {units} units over {} days",
        dates.len()
    ))
}

#[cfg(test)]
mod pattern_file_tests {
    use super::pattern_file;
    use std::fs;

    #[test]
    fn the_precipitation_source_selects_the_pattern_table() {
        let dir = std::env::temp_dir().join(format!("upstream-patterns-{}", std::process::id()));
        let climate = dir.join("climate");
        fs::create_dir_all(&climate).unwrap();
        fs::write(climate.join("patterns.csv"), "daily").unwrap();
        assert!(
            pattern_file(&dir, "cmip6")
                .unwrap()
                .ends_with("patterns.csv")
        );
        assert!(pattern_file(&dir, "euro-cordex").is_err());
        fs::write(climate.join("patterns-monthly.csv"), "monthly").unwrap();
        fs::write(climate.join("patterns-monthly-cordex.csv"), "regional").unwrap();
        assert!(
            pattern_file(&dir, "cmip6")
                .unwrap()
                .ends_with("patterns-monthly.csv")
        );
        assert!(
            pattern_file(&dir, "euro-cordex")
                .unwrap()
                .ends_with("patterns-monthly-cordex.csv")
        );
        assert!(pattern_file(&dir, "rcm").is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
