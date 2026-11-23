//! Writes the climate files of the game package (`<package>/climate/`, read by
//! [`crate::climate_game::ClimateData`]): the configuration, the world emissions baseline, the
//! observed global temperature and CO2, the patterns of the catchment, the player's emissions path
//! and, if fitted, the trained weather generator. Run after `export_package`; see
//! `docs/modules/climate-game.md`.

use std::{fs, path::Path};

use crate::climate_game::{ClimateData, DIR};

/// Inputs of [`export`].
pub struct Options {
    /// Catchment directory of the pipeline (`weather/params.txt`, `climate/patterns.csv`).
    pub catchment: String,
    /// Directory with `common/` and `<region>/`.
    pub regions: String,
    pub region: String,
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
    let share = region_toml
        .get("emissions")
        .and_then(|t| t.get("player_share"))
        .and_then(toml::Value::as_float)
        .ok_or("region.toml has no [emissions] player_share")?;
    let mut config = read(&common.join("climate_game.toml"))?;
    config.push_str(&format!("\n[region]\nplayer_share = {share}\n"));

    let write = |name: &str, text: &str| {
        fs::write(out.join(name), text)
            .map_err(|e| format!("cannot write {}: {e}", out.join(name).display()))
    };
    write("config.toml", &config)?;
    write(
        "scenario.csv",
        &read(&common.join("scenario_placeholder.csv"))?,
    )?;
    write("gmt_observed.csv", &read(&common.join("gmt_observed.csv"))?)?;
    write("co2_observed.csv", &read(&common.join("co2_observed.csv"))?)?;
    write(
        "player_emissions.csv",
        &read(&region.join("emissions.csv"))?,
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
