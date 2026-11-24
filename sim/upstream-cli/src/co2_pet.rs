//! CO2 effect on the reference evapotranspiration of a basin run without the land-cover layer.
//!
//! Options of `upstream-cli basin`:
//! - `--pet-co2-ppm PPM`: one concentration for the whole run (a scenario year held constant);
//! - `--pet-co2 FILE`: CSV `year,ppm` (see `regions/common/co2_observed.csv`), interpolated linearly
//!   and constant outside the series.
//!
//! Every day's Penman-Monteith reference evapotranspiration is multiplied by
//! [`upstream_sim::pet::co2_resistance_ratio`] (Yang et al. 2019) with that day's mean temperature,
//! the unit's pressure and the day's wind from the forcing package. The ratio is relative to 300 ppm,
//! the reference concentration of the FAO-56 surface resistance. With the land-cover layer
//! (`--landcover-shares`) the same ratio is applied per class there: use `--co2` and `--co2-ppm`
//! of that layer instead.

use std::fs;

use upstream_sim::pet;

use crate::{BasinData, Options, forcing_cmd, read_f32, year_of};

/// Series of concentrations by year: linear interpolation, constant outside.
fn concentration(series: &[(i32, f64)], year: i32) -> f64 {
    let (&(y0, p0), &(y1, p1)) = (series.first().unwrap(), series.last().unwrap());
    if year <= y0 {
        return p0;
    }
    if year >= y1 {
        return p1;
    }
    let k = series.iter().position(|&(y, _)| y >= year).unwrap();
    let ((ya, pa), (yb, pb)) = (series[k - 1], series[k]);
    pa + (pb - pa) * f64::from(year - ya) / f64::from(yb - ya)
}

/// Applies the CO2 ratio to `data.forcing` if the options ask for it. `forcing_dir` is the forcing
/// package of the run.
pub fn apply(data: &mut BasinData, forcing_dir: &str, options: &Options) -> Result<(), String> {
    let series: Vec<(i32, f64)> = if let Some(ppm) = options.0.get("pet-co2-ppm") {
        let ppm: f64 = ppm.parse().map_err(|_| "bad --pet-co2-ppm")?;
        vec![(0, ppm)]
    } else if let Some(path) = options.0.get("pet-co2") {
        let mut v = Vec::new();
        for line in fs::read_to_string(path)
            .map_err(|e| format!("{path}: {e}"))?
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty() && !l.starts_with("year"))
        {
            let (y, p) = line.split_once(',').ok_or("bad CO2 line")?;
            v.push((
                y.trim().parse().map_err(|_| "bad CO2 year")?,
                p.trim().parse().map_err(|_| "bad CO2 value")?,
            ));
        }
        if v.is_empty() {
            return Err(format!("{path}: no CO2 values"));
        }
        v
    } else {
        return Ok(());
    };
    let vars = forcing_cmd::VARIABLES.len();
    let values = read_f32(&format!("{forcing_dir}/forcing.bin"))?;
    let units = data.reaches.len();
    // A run that starts later than the package (`--from-year`) reads the package from its first day.
    let package_dates: Vec<String> = fs::read_to_string(format!("{forcing_dir}/dates.txt"))
        .map_err(|e| format!("{forcing_dir}/dates.txt: {e}"))?
        .lines()
        .map(str::to_string)
        .collect();
    let offset = package_dates
        .iter()
        .position(|d| Some(d) == data.dates.first())
        .unwrap_or(0);
    if values.len() != package_dates.len() * units * vars
        || package_dates.get(offset..offset + data.dates.len()) != Some(&data.dates[..])
    {
        return Err("--pet-co2 needs a forcing package that matches the run".into());
    }
    let pressure: Vec<f64> = data
        .geometry
        .iter()
        .map(|g| pet::pressure_from_elevation(g.mean_elevation_m))
        .collect();
    for (d, date) in data.dates.iter().enumerate() {
        let ppm = concentration(&series, year_of(date));
        for u in 0..units {
            let wind = f64::from(values[((offset + d) * units + u) * vars + 5]);
            let f = &mut data.forcing[d][u];
            f.pet *= pet::co2_resistance_ratio(
                f.temperature,
                pressure[u],
                wind,
                ppm,
                pet::CO2_REFERENCE_PPM,
                pet::CO2_SLOPE_PER_PPM,
            );
        }
    }
    Ok(())
}
