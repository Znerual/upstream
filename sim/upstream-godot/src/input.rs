//! Reading the catchment input package written by the offline pipeline.
//!
//! The package directory holds `bands.csv` (band, fraction, mean_elevation_m),
//! `forcing_bands.csv` (date, band, precipitation_mm, t_min_c, t_max_c), `discharge.csv`
//! (date, q_m3s, runoff_mm) and optionally `params-<pet>.txt` with `name = value` lines.

use std::{collections::BTreeMap, fs, path::Path};

use upstream_sim::{catchment::Band, land::Params};

use crate::calendar::Date;

/// Potential evapotranspiration method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PetMethod {
    /// FAO-56 Penman-Monteith (Allen et al. 1998, eq. 6); needs humidity, radiation and wind.
    PenmanMonteith,
    /// Hargreaves-Samani from temperature only (FAO-56 eq. 52).
    Hargreaves,
}

impl PetMethod {
    /// Name used in file names, matching `upstream-cli`.
    pub fn file_name(self) -> &'static str {
        match self {
            PetMethod::PenmanMonteith => "pm",
            PetMethod::Hargreaves => "hargreaves",
        }
    }

    /// Display name.
    pub fn display_name(self) -> &'static str {
        match self {
            PetMethod::PenmanMonteith => "Penman-Monteith",
            PetMethod::Hargreaves => "Hargreaves-Samani",
        }
    }
}

/// Extra weather for Penman-Monteith.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PmInputs {
    /// Actual vapour pressure, kPa.
    pub vapour_pressure_kpa: f64,
    /// Incoming shortwave radiation, MJ m-2 day-1.
    pub solar_radiation_mj: f64,
    /// Wind speed at 2 m height, m s-1.
    pub wind_2m_ms: f64,
}

/// Weather of one band on one day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandWeather {
    /// Precipitation, mm per day.
    pub precipitation_mm: f64,
    /// Daily minimum and maximum air temperature, degrees C.
    pub t_min_c: f64,
    pub t_max_c: f64,
    /// Humidity, radiation and wind; present when the forcing has these columns.
    pub pm: Option<PmInputs>,
}

/// Forcing of all bands on one day, in band order.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub date: Date,
    pub bands: Vec<BandWeather>,
}

/// Parsed CSV table: header names and rows of fields.
pub struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Table {
    /// Parses CSV text with a header line (no quoting; the pipeline writes none).
    pub fn parse(text: &str, what: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let header: Vec<String> = lines
            .next()
            .ok_or_else(|| format!("{what} is empty"))?
            .split(',')
            .map(|h| h.trim().to_string())
            .collect();
        let mut rows = Vec::new();
        for (n, line) in lines.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let row: Vec<String> = line.split(',').map(|v| v.trim().to_string()).collect();
            if row.len() < header.len() {
                return Err(format!("{what} line {}: too few fields", n + 2));
            }
            rows.push(row);
        }
        Ok(Self { header, rows })
    }

    /// Index of the column `name`.
    pub fn column(&self, name: &str) -> Result<usize, String> {
        self.header
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| format!("missing column {name}"))
    }

    /// Whether the column `name` exists.
    pub fn has(&self, name: &str) -> bool {
        self.header.iter().any(|h| h == name)
    }
}

fn number(row: &[String], column: usize, line: usize) -> Result<f64, String> {
    let text = row
        .get(column)
        .ok_or_else(|| format!("line {line}: too few fields"))?;
    text.parse::<f64>()
        .map_err(|e| format!("line {line}: {text:?}: {e}"))
}

fn read(dir: &Path, file: &str) -> Result<String, String> {
    let path = dir.join(file);
    fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// Parses `bands.csv`. Returns the bands and the band label to index map.
pub fn parse_bands(text: &str) -> Result<(Vec<Band>, BTreeMap<String, usize>), String> {
    let table = Table::parse(text, "bands.csv")?;
    let (cb, cf, ce) = (
        table.column("band")?,
        table.column("fraction")?,
        table.column("mean_elevation_m")?,
    );
    let mut bands = Vec::new();
    let mut index = BTreeMap::new();
    for (n, row) in table.rows.iter().enumerate() {
        index.insert(row[cb].clone(), bands.len());
        bands.push(Band {
            fraction: number(row, cf, n + 2)?,
            mean_elevation_m: number(row, ce, n + 2)?,
        });
    }
    Ok((bands, index))
}

/// Parses `forcing_bands.csv` into one [`Day`] per date, sorted by date.
///
/// Fails if a date lacks a band, if a band label is unknown, or if dates are not
/// consecutive calendar days (the season loop relies on contiguous series).
pub fn parse_forcing(text: &str, band_index: &BTreeMap<String, usize>) -> Result<Vec<Day>, String> {
    let table = Table::parse(text, "forcing_bands.csv")?;
    let (cd, cb) = (table.column("date")?, table.column("band")?);
    let (cp, cn, cx) = (
        table.column("precipitation_mm")?,
        table.column("t_min_c")?,
        table.column("t_max_c")?,
    );
    let pm_columns = if table.has("vapour_pressure_kpa")
        && table.has("solar_radiation_mj")
        && table.has("wind_2m_ms")
    {
        Some((
            table.column("vapour_pressure_kpa")?,
            table.column("solar_radiation_mj")?,
            table.column("wind_2m_ms")?,
        ))
    } else {
        None
    };
    let n_bands = band_index.len();
    let mut days: BTreeMap<Date, Vec<Option<BandWeather>>> = BTreeMap::new();
    for (n, row) in table.rows.iter().enumerate() {
        let line = n + 2;
        let date = Date::parse(&row[cd]).map_err(|e| format!("line {line}: {e}"))?;
        let i = *band_index
            .get(&row[cb])
            .ok_or_else(|| format!("line {line}: unknown band {}", row[cb]))?;
        days.entry(date).or_insert_with(|| vec![None; n_bands])[i] = Some(BandWeather {
            precipitation_mm: number(row, cp, line)?,
            t_min_c: number(row, cn, line)?,
            t_max_c: number(row, cx, line)?,
            pm: match pm_columns {
                Some((cv, cs, cw)) => Some(PmInputs {
                    vapour_pressure_kpa: number(row, cv, line)?,
                    solar_radiation_mj: number(row, cs, line)?,
                    wind_2m_ms: number(row, cw, line)?,
                }),
                None => None,
            },
        });
    }
    let mut out: Vec<Day> = Vec::with_capacity(days.len());
    for (date, bands) in days {
        if let Some(previous) = out.last()
            && previous.date.next_day() != date
        {
            return Err(format!("forcing gap between {} and {date}", previous.date));
        }
        let bands = bands
            .into_iter()
            .map(|b| b.ok_or_else(|| format!("{date}: a band has no forcing")))
            .collect::<Result<Vec<_>, _>>()?;
        out.push(Day { date, bands });
    }
    if out.is_empty() {
        return Err("forcing_bands.csv has no data rows".into());
    }
    Ok(out)
}

/// Parses `discharge.csv` into observed runoff in mm per day by date.
pub fn parse_observed(text: &str) -> Result<BTreeMap<Date, f64>, String> {
    let table = Table::parse(text, "discharge.csv")?;
    let (cd, cr) = (table.column("date")?, table.column("runoff_mm")?);
    let mut out = BTreeMap::new();
    for (n, row) in table.rows.iter().enumerate() {
        let date = Date::parse(&row[cd]).map_err(|e| format!("line {}: {e}", n + 2))?;
        if let Ok(v) = number(row, cr, n + 2)
            && v.is_finite()
        {
            out.insert(date, v);
        }
    }
    Ok(out)
}

/// Applies `name = value` lines (as written by `upstream-cli calibrate`) to `params`.
pub fn apply_params(text: &str, params: &mut Params) -> Result<(), String> {
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line
            .split_once('=')
            .ok_or_else(|| format!("params line {}: expected name = value", n + 1))?;
        let value: f64 = value
            .trim()
            .parse()
            .map_err(|e| format!("params line {}: {e}", n + 1))?;
        let slot = match name.trim() {
            "snow_correction" => &mut params.snow_correction,
            "rain_correction" => &mut params.rain_correction,
            "degree_day_factor" => &mut params.degree_day_factor,
            "t_rain" => &mut params.t_rain,
            "t_snow" => &mut params.t_snow,
            "t_melt" => &mut params.t_melt,
            "field_capacity" => &mut params.field_capacity,
            "lp_ratio" => &mut params.lp_ratio,
            "beta" => &mut params.beta,
            "k0" => &mut params.k0,
            "k1" => &mut params.k1,
            "k2" => &mut params.k2,
            "upper_threshold" => &mut params.upper_threshold,
            "percolation" => &mut params.percolation,
            other => return Err(format!("params line {}: unknown name {other}", n + 1)),
        };
        *slot = value;
    }
    Ok(())
}

/// Everything read from a package directory.
pub struct Input {
    pub bands: Vec<Band>,
    pub days: Vec<Day>,
    pub observed: BTreeMap<Date, f64>,
    pub params: Params,
    /// PET method: Penman-Monteith if the forcing has humidity, radiation and wind,
    /// else Hargreaves-Samani.
    pub pet_method: PetMethod,
    /// Name of the parameter file that was applied, if any.
    pub params_source: Option<String>,
}

/// Loads the input package from `dir`. The parameter file `params-<pet>.txt` of the
/// chosen PET method is used if present, otherwise [`Params::default`].
pub fn load(dir: &Path) -> Result<Input, String> {
    let (bands, index) = parse_bands(&read(dir, "bands.csv")?)?;
    let days = parse_forcing(&read(dir, "forcing_bands.csv")?, &index)?;
    let observed = parse_observed(&read(dir, "discharge.csv")?)?;
    let pet_method = if days[0].bands.iter().all(|b| b.pm.is_some()) {
        PetMethod::PenmanMonteith
    } else {
        PetMethod::Hargreaves
    };
    let mut params = Params::default();
    let mut params_source = None;
    let params_file = format!("params-{}.txt", pet_method.file_name());
    if dir.join(&params_file).exists() {
        apply_params(&read(dir, &params_file)?, &mut params)?;
        params_source = Some(params_file);
    }
    Ok(Input {
        bands,
        days,
        observed,
        params,
        pet_method,
        params_source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BANDS: &str = "band,fraction,mean_elevation_m\n0,0.4,500\n1,0.6,1200\n";

    #[test]
    fn forcing_is_grouped_by_date_in_band_order() {
        let (_, index) = parse_bands(BANDS).unwrap();
        let text = "date,band,precipitation_mm,t_min_c,t_max_c\n\
                    2000-01-01,1,2.0,-5.0,-1.0\n2000-01-01,0,1.0,-2.0,2.0\n\
                    2000-01-02,0,0.0,0.0,4.0\n2000-01-02,1,3.0,-4.0,0.0\n";
        let days = parse_forcing(text, &index).unwrap();
        assert_eq!(days.len(), 2);
        assert_eq!(days[0].bands[0].precipitation_mm, 1.0);
        assert_eq!(days[0].bands[1].precipitation_mm, 2.0);
        assert_eq!(days[1].bands[1].t_max_c, 0.0);
    }

    #[test]
    fn forcing_rejects_gaps_and_missing_bands() {
        let (_, index) = parse_bands(BANDS).unwrap();
        let gap = "date,band,precipitation_mm,t_min_c,t_max_c\n\
                   2000-01-01,0,1,0,1\n2000-01-01,1,1,0,1\n\
                   2000-01-03,0,1,0,1\n2000-01-03,1,1,0,1\n";
        assert!(parse_forcing(gap, &index).unwrap_err().contains("gap"));
        let missing = "date,band,precipitation_mm,t_min_c,t_max_c\n2000-01-01,0,1,0,1\n";
        assert!(
            parse_forcing(missing, &index)
                .unwrap_err()
                .contains("no forcing")
        );
        let unknown = "date,band,precipitation_mm,t_min_c,t_max_c\n2000-01-01,7,1,0,1\n";
        assert!(
            parse_forcing(unknown, &index)
                .unwrap_err()
                .contains("unknown band")
        );
    }

    #[test]
    fn humidity_radiation_wind_columns_select_penman_monteith_inputs() {
        let (_, index) = parse_bands("band,fraction,mean_elevation_m\n0,1.0,500\n").unwrap();
        let text = "date,band,precipitation_mm,t_min_c,t_max_c,vapour_pressure_kpa,\
                    solar_radiation_mj,wind_2m_ms,source\n2000-01-01,0,1,0,1,0.5,6.5,2.0,era5\n";
        let days = parse_forcing(text, &index).unwrap();
        assert_eq!(
            days[0].bands[0].pm,
            Some(PmInputs {
                vapour_pressure_kpa: 0.5,
                solar_radiation_mj: 6.5,
                wind_2m_ms: 2.0
            })
        );
        // Without the three columns the extra column `source` alone changes nothing.
        let plain = "date,band,precipitation_mm,t_min_c,t_max_c,source\n2000-01-01,0,1,0,1,x\n";
        assert_eq!(parse_forcing(plain, &index).unwrap()[0].bands[0].pm, None);
    }

    #[test]
    fn params_file_overrides_defaults_and_rejects_unknown_names() {
        let mut p = Params::default();
        apply_params(
            "snow_correction = 1.4765\n# comment\nk2 = 30.0152\n",
            &mut p,
        )
        .unwrap();
        assert_eq!(p.snow_correction, 1.4765);
        assert_eq!(p.k2, 30.0152);
        assert_eq!(p.k1, Params::default().k1);
        assert!(apply_params("bogus = 1", &mut p).is_err());
        assert!(apply_params("k1 = x", &mut p).is_err());
    }

    #[test]
    fn observed_skips_missing_values() {
        let text = "date,q_m3s,runoff_mm\n2000-01-01,8.0,1.5\n2000-01-02,,\n";
        let obs = parse_observed(text).unwrap();
        assert_eq!(obs.len(), 1);
        assert_eq!(obs[&Date::new(2000, 1, 1)], 1.5);
    }
}
