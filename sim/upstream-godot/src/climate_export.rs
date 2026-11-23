//! Writes the climate files of the game package (`<package>/climate/`, read by
//! [`crate::climate_game::ClimateData`]): the configuration, the world emissions baseline, the
//! observed global temperature and CO2, the patterns of the catchment, the player's emissions
//! history and, if fitted, the trained weather generator. The baseline tables
//! (`world_<scenario>.csv`) and the country history (`country_<ISO3>.csv`) are the output of
//! `upstream-cli climate emissions` (pipeline step `emissions`), read from [`Options::emissions`]. Run after `export_package`; see
//! `docs/modules/climate-game.md`.

use std::{fs, path::Path};

use crate::climate_game::{ClimateConfig, ClimateData, DIR, scenario_file};

/// Inputs of [`export`].
pub struct Options {
    /// Catchment directory of the pipeline (`weather/params.txt`, `climate/patterns.csv`).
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

    // Player share from region.toml [emissions] player_share.
    let region_toml: toml::Table = read(&region.join("region.toml"))?
        .parse()
        .map_err(|e| format!("region.toml: {e}"))?;
    let emissions = region_toml.get("emissions");
    let share = emissions
        .and_then(|t| t.get("player_share"))
        .and_then(toml::Value::as_float)
        .ok_or("region.toml has no [emissions] player_share")?;
    let iso3 = emissions
        .and_then(|t| t.get("iso3"))
        .and_then(toml::Value::as_str)
        .ok_or("region.toml has no [emissions] iso3 (ISO 3166 alpha-3 code of the country)")?;
    let mut config = read(&common.join("climate_game.toml"))?;
    config.push_str(&format!("\n[region]\nplayer_share = {share}\n"));
    let parsed: ClimateConfig =
        toml::from_str(&config).map_err(|e| format!("climate_game.toml: {e}"))?;
    let emissions_dir = Path::new(&o.emissions);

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
    write(
        "player_emissions.csv",
        &read(&emissions_dir.join(format!("country_{iso3}.csv")))?,
    )?;
    write(
        "patterns.csv",
        &read(&catchment.join("climate/patterns.csv"))?,
    )?;
    let weather = catchment.join("weather/params.txt");
    let with_generator = weather.exists();
    if with_generator {
        write("weather_params.txt", &read(&weather)?)?;
    }
    // The files must read back.
    ClimateData::read(Path::new(&o.out))?.ok_or("climate directory missing after export")?;
    Ok(format!(
        "wrote climate files to {}: player share {share}, weather generator {}",
        out.display(),
        if with_generator {
            "included"
        } else {
            "missing (the campaign ends with the record)"
        }
    ))
}
