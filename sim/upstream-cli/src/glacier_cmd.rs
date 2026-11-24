//! `upstream-cli glaciers`: glacier band table from a glacier raster, and the glacier options
//! of `upstream-cli basin`.
//!
//! `upstream-cli glaciers <units_dir> --dem PREFIX --glacier-grid PREFIX --out DIR [--band-m 50]`
//! intersects the rasterised outlines (`pipeline/rasterize_glaciers.py`: a uint32 raster of
//! outline indices, 0 for none, with a JSON sidecar listing `{index, id, area_km2}` per
//! outline) with the unit labels of `network --out`, cuts every outline in every unit into
//! elevation bands of the terrain model and writes `DIR/glacier-bands.csv`
//! (`unit,glacier,elevation_m,area_km2,outline_area_km2`). The initial ice thickness is not
//! in the table: `basin --glaciers` derives it by volume-area scaling
//! ([`upstream_sim::glacier_layer`]), or reads an optional `thickness_m` column.
//!
//! `upstream-cli basin ... --glaciers DIR/glacier-bands.csv [--glacier-model radiation|degree-day]
//! [--hydro-year-start MM-DD]` couples the glaciers into the basin run (see `docs/modules/
//! snow-glacier.md`). The glacier parameters join the calibration vector (see
//! [`GlacierSetup::bounds`]).

use std::fs;

use upstream_sim::basin::Basin;
use upstream_sim::glacier::{GlacierParams, Retreat};
use upstream_sim::glacier_layer::{self, GlacierLayer};
use upstream_sim::snow::{MeltModel, SnowParams};

use crate::{Options, RawGrid};

/// Glacier settings of a basin run.
pub struct GlacierSetup {
    rows: Vec<glacier_layer::BandRow>,
    /// Use daily radiation (needs a forcing package) or the temperature-index path.
    pub radiation: bool,
    /// Day of the 365-day calendar on which the hydrological year starts.
    pub year_start_doy: u32,
    /// Surface type feedback: snow-free firn melts with the mean of the snow and ice factors
    /// (`--glacier-firn on`, Huss and Hock 2015 section 3.1.4).
    pub firn: bool,
    /// Liquid water holding capacity and refreezing factor of the glacier snowpack
    /// (`--glacier-holding`, `--glacier-refreeze`); `None` keeps the snow layer defaults (0.05).
    pub holding: Option<f64>,
    pub refreeze: Option<f64>,
    /// Upper bound of the relative precipitation gradient on the calibration vector, per m
    /// (`--glacier-gradient-max`).
    pub gradient_max: f64,
    /// Observed late-summer bare-ice albedo per outline and year (`--glacier-albedo FILE`, the
    /// `ice-albedo.csv` of `upstream-cli glacier albedo`; rows of glacier `all` are the fallback
    /// for outlines without their own series). Before the first year: `--glacier-albedo-before
    /// first|trend`. See `docs/modules/snow-glacier.md`.
    pub ice_albedo: Option<upstream_sim::glacier_albedo::IceAlbedoSeries>,
    /// Share of the ice degree-day factor that follows the observed albedo
    /// (`--glacier-albedo-weight`, default 1; [`upstream_sim::glacier::IceParams::albedo_weight`]).
    pub albedo_weight: f64,
    /// Reference albedo of the albedo-dependent snow degree-day factor on the glacier
    /// (`--glacier-snow-albedo REF`; [`upstream_sim::snow::AlbedoParams::degree_day_reference`]).
    pub snow_albedo_reference: Option<f64>,
    /// E-folding time of the snow albedo decay on the glacier, days (`--glacier-snow-albedo-days`;
    /// default the Oerlemans and Knap 1998 value of [`upstream_sim::snow::AlbedoParams`]).
    pub snow_albedo_days: Option<f64>,
    /// Snow albedo aging by accumulated temperature (`--glacier-snow-albedo-aging brock`,
    /// Brock et al. 2000 eq. 2, coefficients 0.713 and 0.112) instead of time (`time`, default).
    pub snow_albedo_brock: bool,
}

/// Day of the 365-day calendar (no leap day) of an `MM-DD` string.
pub fn doy_of_month_day(text: &str) -> Result<u32, String> {
    let (m, d) = text
        .split_once('-')
        .ok_or(format!("bad month-day {text:?}"))?;
    let (m, d): (usize, u32) = (
        m.parse().map_err(|_| format!("bad month in {text:?}"))?,
        d.parse().map_err(|_| format!("bad day in {text:?}"))?,
    );
    const DAYS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=12).contains(&m) || d == 0 || d > DAYS[m - 1] {
        return Err(format!("bad month-day {text:?}"));
    }
    Ok(DAYS[..m - 1].iter().sum::<u32>() + d)
}

/// Basin-clock day (365-day calendar) of an ISO date: the leap day repeats February 28.
pub fn calendar_day(date: &str) -> u32 {
    let doy = crate::day_of_year(date).unwrap_or(1);
    let year = crate::year_of(date);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    (if leap && doy > 59 { doy - 1 } else { doy }).min(365)
}

/// Sets the basin clock for `date`: the 365-day calendar day and, for a layer with observed ice
/// albedo, the year of the albedo ([`upstream_sim::glacier_layer::GlacierLayer::set_year`]).
pub fn set_date(model: &mut Basin, date: &str) {
    model.day_of_year = calendar_day(date);
    if let Some(layer) = model.glaciers.as_mut() {
        layer.set_year(crate::year_of(date));
    }
}

impl GlacierSetup {
    /// Reads the glacier options; `None` without `--glaciers`. The hydrological year start
    /// comes from `--hydro-year-start`, else from `hydrological_year_start` in the
    /// `glaciers.json` next to the band table (written by the pipeline from the region
    /// configuration), else 1 October.
    pub fn from_options(options: &Options) -> Result<Option<Self>, String> {
        let Some(path) = options.0.get("glaciers") else {
            return Ok(None);
        };
        let rows = glacier_layer::parse_band_rows(
            &fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?,
        )?;
        let meta = std::path::Path::new(path).with_file_name("glaciers.json");
        let from_file = fs::read_to_string(&meta)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v["hydrological_year_start"].as_str().map(str::to_string));
        let start = options
            .0
            .get("hydro-year-start")
            .cloned()
            .or(from_file)
            .unwrap_or_else(|| "10-01".to_string());
        // Structure stored with a parameter file (`--params`) applies unless an option overrides it.
        let stored = |key: &str| -> Option<bool> {
            let text = fs::read_to_string(options.0.get("params")?).ok()?;
            text.lines()
                .filter_map(|l| l.split_once('='))
                .find(|(k, _)| k.trim() == key)
                .and_then(|(_, v)| v.trim().parse::<f64>().ok())
                .map(|v| v > 0.5)
        };
        let radiation = match options.0.get("glacier-model").map(String::as_str) {
            None if stored("glacier_radiation") == Some(false) => false,
            None | Some("radiation") => true,
            Some("degree-day") => false,
            Some(other) => return Err(format!("unknown --glacier-model {other:?}")),
        };
        let firn = match options.0.get("glacier-firn").map(String::as_str) {
            None => stored("glacier_firn").unwrap_or(false),
            Some("off") => false,
            Some("on") => true,
            Some(other) => return Err(format!("unknown --glacier-firn {other:?}")),
        };
        Ok(Some(Self {
            rows,
            radiation,
            year_start_doy: doy_of_month_day(&start)?,
            firn,
            holding: options
                .0
                .get("glacier-holding")
                .and_then(|v| v.parse().ok()),
            refreeze: options
                .0
                .get("glacier-refreeze")
                .and_then(|v| v.parse().ok()),
            gradient_max: options.get("glacier-gradient-max", 0.001)?,
            ice_albedo: match options.0.get("glacier-albedo") {
                None => None,
                Some(file) => {
                    let before = match options.0.get("glacier-albedo-before").map(String::as_str) {
                        None | Some("first") => upstream_sim::glacier_albedo::Before::First,
                        Some("trend") => upstream_sim::glacier_albedo::Before::Trend,
                        Some(other) => {
                            return Err(format!("unknown --glacier-albedo-before {other:?}"));
                        }
                    };
                    Some(upstream_sim::glacier_albedo::IceAlbedoSeries::parse(
                        &fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?,
                        "all",
                        before,
                    )?)
                }
            },
            albedo_weight: options.get("glacier-albedo-weight", 1.0)?,
            snow_albedo_reference: options
                .0
                .get("glacier-snow-albedo")
                .map(|v| {
                    v.parse()
                        .map_err(|_| format!("bad --glacier-snow-albedo {v:?}"))
                })
                .transpose()?,
            snow_albedo_days: options
                .0
                .get("glacier-snow-albedo-days")
                .map(|v| {
                    v.parse()
                        .map_err(|_| format!("bad --glacier-snow-albedo-days {v:?}"))
                })
                .transpose()?,
            snow_albedo_brock: match options
                .0
                .get("glacier-snow-albedo-aging")
                .map(String::as_str)
            {
                None | Some("time") => false,
                Some("brock") => true,
                Some(other) => {
                    return Err(format!("unknown --glacier-snow-albedo-aging {other:?}"));
                }
            },
        }))
    }

    /// Glacier parameters on the calibration vector: (name, lower, upper, start). Ice melt
    /// factors of the radiation-aware model (Pellicciotti et al. 2005 eq. 3, daily units) or a
    /// degree-day factor, and the relative precipitation gradient above the unit mean
    /// elevation (glaciers lie far above it).
    pub fn bounds(&self) -> Vec<(&'static str, f64, f64, f64)> {
        if self.radiation {
            vec![
                ("ice_temp_factor", 0.0, 6.0, 1.2),
                ("ice_shortwave_factor", 0.0, 4.0, 2.6),
                ("glacier_snow_degree_day_factor", 1.5, 6.0, 3.5),
                ("glacier_precip_gradient", 0.0, self.gradient_max, 0.0002),
            ]
        } else {
            vec![
                ("ice_degree_day_factor", 3.0, 12.0, 7.0),
                ("glacier_snow_degree_day_factor", 1.5, 6.0, 3.5),
                ("glacier_precip_gradient", 0.0, self.gradient_max, 0.0002),
            ]
        }
    }

    /// Glacier layer for the basin of `data` with the parameters `v` (as in [`Self::bounds`])
    /// and the snow parameters the unit snow follows (`snow`, else the land column's
    /// degree-day routine).
    pub fn layer(
        &self,
        data: &crate::BasinData,
        v: &[f64],
        land: &upstream_sim::land::Params,
        snow: Option<&SnowParams>,
    ) -> GlacierLayer {
        self.layer_for(
            data.unit_latitude.clone(),
            data.geometry.iter().map(|g| g.mean_elevation_m).collect(),
            data.reaches.iter().map(|r| r.area_km2).collect(),
            v,
            land,
            snow,
        )
    }

    /// [`Self::layer`] for units given by their latitude (degrees), mean elevation (m) and area
    /// (km2), for models not loaded as `BasinData` (the country model).
    pub fn layer_for(
        &self,
        latitude: Vec<f64>,
        elevation: Vec<f64>,
        area_km2: Vec<f64>,
        v: &[f64],
        land: &upstream_sim::land::Params,
        snow: Option<&SnowParams>,
    ) -> GlacierLayer {
        let n = area_km2.len();
        let mut params = GlacierParams {
            retreat: Retreat::DeltaHBySize,
            ..GlacierParams::default()
        };
        // Snow on the glacier melts with its own degree-day factor (parameter, 1.5 to 6 mm K-1
        // day-1): the land column's factor is tuned for forest and soil surfaces and, when it is
        // low, would let glacier snow accumulate for ever.
        let snow_factor = v[v.len() - 2];
        let degree_day = MeltModel::DegreeDay {
            factor: snow_factor,
            t_melt: land.t_melt,
        };
        params.snow = snow.cloned().unwrap_or(SnowParams {
            melt: degree_day.clone(),
            ..SnowParams::default()
        });
        if let Some(h) = self.holding {
            params.snow.holding = h;
        }
        if let Some(r) = self.refreeze {
            params.snow.refreeze_factor = r;
        }
        let gradient = v[v.len() - 1];
        params.precipitation_gradient = gradient;
        let mut index = params.clone();
        // Degree-day ice factor of the temperature-index path: the calibrated one, or a typical
        // value (5 to 10 mm K-1 day-1, Hock 2003, J. Hydrol. 282, 104-115) when the radiation
        // set is calibrated and the index path is only a fallback.
        let mut ice_factor = 7.0;
        if self.radiation {
            params.ice.temp_factor = v[0];
            params.ice.shortwave_factor = v[1];
        } else {
            ice_factor = v[0];
        }
        index.snow.melt = degree_day;
        let mut layer = GlacierLayer::new(
            params,
            glacier_layer::glaciers_from_rows(&self.rows, n),
            latitude,
            elevation,
            area_km2,
        );
        // Temperature-index path: degree-day snow as the land column, ice factor from the
        // degree-day parameter (or a typical ice value when the radiation set is calibrated).
        layer.index_params =
            glacier_layer::temperature_index_params(&index, snow_factor, land.t_melt, ice_factor);
        if self.firn {
            // The radiation model has no single ice factor; the ratio then uses the ice factor
            // of the temperature-index fallback (7).
            glacier_layer::enable_firn(&mut layer, snow_factor, ice_factor);
        }
        layer.outline_ids = glacier_layer::outline_ids(&self.rows);
        if let Some(series) = &self.ice_albedo {
            layer.ice_albedo = Some(series.clone());
            layer.params.ice.albedo_weight = self.albedo_weight;
            layer.index_params.ice.albedo_weight = self.albedo_weight;
        }
        for p in [&mut layer.params, &mut layer.index_params] {
            if let Some(r) = self.snow_albedo_reference {
                p.snow.albedo.degree_day_reference = Some(r);
            }
            if let Some(d) = self.snow_albedo_days {
                p.snow.albedo.decay_days = d;
            }
            if self.snow_albedo_brock {
                p.snow.albedo.brock = Some((0.713, 0.112));
            }
        }
        layer.use_weather = self.radiation;
        layer.year_start_doy = self.year_start_doy;
        layer
    }

    /// Attaches the glaciers to `model`.
    pub fn attach(
        &self,
        model: Basin,
        data: &crate::BasinData,
        v: &[f64],
        snow: Option<&SnowParams>,
    ) -> Basin {
        let land = model.params.land.clone();
        let layer = self.layer(data, v, &land, snow);
        model.with_glaciers(layer)
    }
}

/// `upstream-cli glaciers`.
pub fn run(units_dir: &str, rest: &[String]) -> Result<(), String> {
    let options = Options::parse(rest)?;
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("glaciers needs --{k}"))
    };
    let dem = RawGrid::read(&need("dem")?)?;
    let grid = RawGrid::read(&need("glacier-grid")?)?;
    let out = need("out")?;
    let band_m: f64 = options.get("band-m", 50.0)?;
    if grid.rows != dem.rows || grid.cols != dem.cols {
        return Err("glacier raster and terrain model differ in size".into());
    }
    let elevation: Vec<f64> = dem.f32_grid()?.data.clone();
    if grid.bytes.len() != grid.rows * grid.cols * 4 {
        return Err("glacier raster is not uint32 of the stated size".into());
    }
    let glacier: Vec<u32> = grid
        .bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    let labels: Vec<usize> = fs::read(format!("{units_dir}/labels.bin"))
        .map_err(|e| e.to_string())?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| match u32::from_le_bytes(*b) {
            u32::MAX => usize::MAX,
            l => l as usize,
        })
        .collect();
    if labels.len() != glacier.len() {
        return Err("unit labels do not match the glacier raster".into());
    }
    let cell_km2 = (dem.cell_size() / 1000.0).powi(2);
    let outlines = grid.header["glaciers"]
        .as_array()
        .ok_or("glacier raster header lacks the glaciers list")?;
    let outline_of = |index: u32| {
        outlines
            .iter()
            .find(|o| o["index"].as_u64() == Some(u64::from(index)))
    };
    let bands = glacier_layer::aggregate_cells(&labels, &glacier, &elevation, cell_km2, band_m);
    if bands.is_empty() {
        println!("no glaciers inside the catchment; no band table written");
        return Ok(());
    }
    let mut text = String::from("unit,glacier,elevation_m,area_km2,outline_area_km2\n");
    let mut total = 0.0;
    for b in &bands {
        let o = outline_of(b.glacier).ok_or(format!("outline {} not listed", b.glacier))?;
        total += b.area_km2;
        text.push_str(&format!(
            "{},{},{:.1},{:.6},{:.6}\n",
            b.unit,
            o["id"].as_str().unwrap_or("?"),
            b.elevation_m,
            b.area_km2,
            o["area_km2"].as_f64().unwrap_or(b.area_km2)
        ));
    }
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    fs::write(format!("{out}/glacier-bands.csv"), text).map_err(|e| e.to_string())?;
    let units: std::collections::BTreeSet<usize> = bands.iter().map(|b| b.unit).collect();
    println!(
        "{} bands, {} units with glaciers, {total:.1} km2 of ice inside the catchment; wrote {out}/glacier-bands.csv",
        bands.len(),
        units.len()
    );
    Ok(())
}

/// Writes a daily glacier series for diagnosis (`--glacier-series FILE`): basin-mean snow, ice
/// melt, glacier runoff and basin runoff (mm), ice volume (km3) and glacier area (km2); the
/// year-end balance (specific balance of all glaciers, mm w.e.) is filled on the day the
/// hydrological year ends, and `<path>.balance.csv` gets the per-unit balances of every year-end,
/// `<path>.outlines.csv` the balance per outline and `<path>.snow-albedo.csv` the daily snow
/// albedo of the outlines of at least 1 km2 from May to October.
/// `model` must be freshly built.
pub fn write_series(data: &crate::BasinData, mut model: Basin, path: &str) -> Result<(), String> {
    let mut out = String::from(
        "date,glacier_melt_mm,glacier_snow_melt_mm,glacier_runoff_mm,runoff_mm,ice_volume_km3,glacier_area_km2,year_balance_mm\n",
    );
    let mut balance = String::from(
        "date,unit,specific_balance_mm,area_before_km2,area_after_km2,volume_change_km3\n",
    );
    let mut outlines =
        String::from("date,outline,specific_balance_mm,area_before_km2,area_after_km2\n");
    // Snow albedo of the larger outlines (at least 1 km2 at the start) in May to October, for
    // the check against satellite snow albedo (`upstream-cli glacier albedo-check`).
    let mut snow_albedo = String::from("date,outline,snow_albedo,snow_share\n");
    let large: std::collections::BTreeSet<String> = {
        let mut area: std::collections::BTreeMap<String, f64> = Default::default();
        for (id, a) in self_rows(&model) {
            *area.entry(id).or_default() += a;
        }
        area.into_iter()
            .filter(|(_, a)| *a >= 1.0)
            .map(|(k, _)| k)
            .collect()
    };
    for (k, date) in data.dates.iter().enumerate() {
        set_date(&mut model, date);
        let d = model.step_weather(&data.forcing[k], data.weather.get(k).map(Vec::as_slice));
        let month: u32 = date.get(5..7).and_then(|m| m.parse().ok()).unwrap_or(0);
        if (5..=10).contains(&month)
            && let Some(layer) = &model.glaciers
        {
            for (id, a, share) in layer.snow_albedo_by_outline(10.0) {
                if large.contains(&id) && a.is_finite() {
                    snow_albedo.push_str(&format!("{date},{id},{a:.4},{share:.3}\n"));
                }
            }
        }
        out.push_str(&format!(
            "{date},{:.4},{:.4},{:.4},{:.4},{:.5},{:.4},{}\n",
            d.glacier_melt,
            d.glacier_snow_melt,
            d.glacier_runoff,
            d.runoff,
            d.ice_volume_km3,
            d.glacier_area_km2,
            d.glacier_year_end
                .as_ref()
                .map_or(String::new(), |y| format!("{:.1}", y.specific_balance_mm))
        ));
        if let Some(y) = &d.glacier_year_end {
            for o in &y.by_outline {
                outlines.push_str(&format!(
                    "{date},{},{:.1},{:.5},{:.5}\n",
                    o.id, o.specific_balance_mm, o.area_before_km2, o.area_after_km2
                ));
            }
        }
        if let (Some(_), Some(layer)) = (&d.glacier_year_end, &model.glaciers) {
            for (u, b) in layer.last_year.iter().enumerate() {
                if let Some(b) = b {
                    balance.push_str(&format!(
                        "{date},{u},{:.1},{:.5},{:.5},{:.6}\n",
                        b.specific_balance_mm,
                        b.area_before_km2,
                        b.area_after_km2,
                        b.volume_change_km3
                    ));
                }
            }
        }
    }
    fs::write(path, out).map_err(|e| e.to_string())?;
    fs::write(format!("{path}.outlines.csv"), outlines).map_err(|e| e.to_string())?;
    fs::write(format!("{path}.snow-albedo.csv"), snow_albedo).map_err(|e| e.to_string())?;
    fs::write(format!("{path}.balance.csv"), balance).map_err(|e| e.to_string())
}

/// (outline identifier, area km2) of every band of the model's glacier layer.
fn self_rows(model: &Basin) -> Vec<(String, f64)> {
    let Some(layer) = &model.glaciers else {
        return Vec::new();
    };
    layer
        .glaciers
        .iter()
        .flatten()
        .flat_map(|g| g.bands.iter())
        .map(|b| {
            (
                layer
                    .outline_ids
                    .get(b.outline as usize)
                    .cloned()
                    .unwrap_or_else(|| b.outline.to_string()),
                b.area_km2,
            )
        })
        .collect()
}

/// One observed annual balance series.
pub struct BalanceSeries {
    /// Name of the series (file stem), for reports.
    pub name: String,
    /// (hydrological year end, specific balance mm w.e.).
    pub observed: Vec<(i32, f64)>,
    /// Identifier of the outline in the band table whose balance is the modelled counterpart
    /// (`--balance-outlines NAME=ID,...`); `None` compares with the mean of all glaciers.
    pub outline: Option<String>,
}

/// Modelled year-end balances: the mean over all glaciers of the basin and one series per
/// outline (identifier, (hydrological year, mm w.e.)).
#[derive(Clone, Debug, Default)]
pub struct Balances {
    pub mean: Vec<(i32, f64)>,
    pub outlines: std::collections::BTreeMap<String, Vec<(i32, f64)>>,
}

impl Balances {
    /// Only a mean series (no outlines).
    #[cfg(test)]
    pub fn mean_only(mean: Vec<(i32, f64)>) -> Self {
        Self {
            mean,
            outlines: Default::default(),
        }
    }

    /// The modelled counterpart of an observed series.
    pub fn counterpart(&self, series: &BalanceSeries) -> &[(i32, f64)] {
        series
            .outline
            .as_ref()
            .and_then(|id| self.outlines.get(id))
            .map_or(self.mean.as_slice(), Vec::as_slice)
    }
}

/// Observed glacier mass balance used as a calibration term and a check
/// (`--glacier-balance FILE[,FILE...]`, header `hydro_year_end,balance_mm`, mm w.e. per
/// hydrological year). The modelled counterpart is the area-weighted specific balance of all
/// glaciers in the basin, so the series should come from glaciers representative of the basin.
/// With several files the objective term is the mean of the terms of the series.
pub struct BalanceTarget {
    pub series: Vec<BalanceSeries>,
    /// Adds the variability term (ratio of the standard deviations) to the objective term,
    /// objective suffix `-balance-var`.
    pub variability: bool,
}

/// Hydrological year closed by a year-end update on `date`: a start in the second half of the
/// year closes the year ending in that calendar year, a start in the first half the year before.
fn closed_year(date: &str) -> i32 {
    let month: u32 = date.get(5..7).and_then(|m| m.parse().ok()).unwrap_or(1);
    crate::year_of(date) - i32::from(month < 7)
}

impl BalanceTarget {
    pub fn from_options(options: &Options) -> Result<Option<Self>, String> {
        let Some(paths) = options.0.get("glacier-balance") else {
            return Ok(None);
        };
        let outlines: std::collections::BTreeMap<String, String> = options
            .0
            .get("balance-outlines")
            .map(|t| {
                t.split(',')
                    .filter_map(|kv| kv.split_once('='))
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let mut series = Vec::new();
        for path in paths.split(',').filter(|p| !p.is_empty()) {
            let observed = crate::read_csv(path)?
                .iter()
                .map(|r| {
                    Ok((
                        crate::field(r, "hydro_year_end")? as i32,
                        crate::field(r, "balance_mm")?,
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            let name = std::path::Path::new(path)
                .file_stem()
                .map_or(path.to_string(), |s| s.to_string_lossy().into_owned());
            let outline = outlines.get(&name).cloned();
            series.push(BalanceSeries {
                name,
                observed,
                outline,
            });
        }
        Ok(Some(Self {
            series,
            variability: false,
        }))
    }

    /// Daily outflow at the outlet over `days` and the year-end balances (year, mm w.e.).
    pub fn simulate(
        &self,
        data: &crate::BasinData,
        mut model: Basin,
        days: usize,
    ) -> (Vec<f64>, Balances) {
        let mut q = Vec::with_capacity(days);
        let mut balance = Balances::default();
        for d in 0..days {
            set_date(&mut model, &data.dates[d]);
            let day = model.step_weather(&data.forcing[d], data.weather.get(d).map(Vec::as_slice));
            q.push(day.outflow[data.outlet]);
            if let Some(y) = day.glacier_year_end {
                let year = closed_year(&data.dates[d]);
                balance.mean.push((year, y.specific_balance_mm));
                for o in y.by_outline {
                    balance
                        .outlines
                        .entry(o.id)
                        .or_default()
                        .push((year, o.specific_balance_mm));
                }
            }
        }
        (q, balance)
    }

    /// Per series: name, modelled and observed mean balance over the years `first..=last` where
    /// both exist (mm w.e.); series without common years are left out.
    pub fn means(&self, modelled: &Balances, first: i32, last: i32) -> Vec<(&str, f64, f64)> {
        self.series
            .iter()
            .filter_map(|s| {
                let pairs = pairs(&s.observed, modelled.counterpart(s), first, last);
                (!pairs.is_empty()).then(|| {
                    let n = pairs.len() as f64;
                    (
                        s.name.as_str(),
                        pairs.iter().map(|p| p.0).sum::<f64>() / n,
                        pairs.iter().map(|p| p.1).sum::<f64>() / n,
                    )
                })
            })
            .collect()
    }

    /// Objective term for the glacier mass balance over the years `first..=last`: the mean over
    /// the observed series of [`series_score`].
    pub fn score(&self, modelled: &Balances, first: i32, last: i32) -> f64 {
        let n = self.series.len().max(1) as f64;
        self.series
            .iter()
            .map(|s| {
                series_score(
                    &s.observed,
                    modelled.counterpart(s),
                    first,
                    last,
                    self.variability,
                )
            })
            .sum::<f64>()
            / n
    }
}

/// (modelled, observed) balance of the years in `first..=last` present in both series.
fn pairs(
    observed: &[(i32, f64)],
    modelled: &[(i32, f64)],
    first: i32,
    last: i32,
) -> Vec<(f64, f64)> {
    observed
        .iter()
        .filter(|(y, _)| (first..=last).contains(y))
        .filter_map(|&(y, o)| modelled.iter().find(|m| m.0 == y).map(|m| (m.1, o)))
        .collect()
}

/// Objective term of one observed series over the years `first..=last`: the mean of
/// (a) `1 - |bias| / scale`, with the bias of the mean annual balance in mm w.e. and `scale`
/// the standard deviation of the observed annual balances in those years (at least
/// 300 mm w.e.; the term is floored at -4 for large errors), (b) the correlation of the annual
/// balances, which asks the model to follow the year-to-year variability and not only the
/// mean, and with `variability` (c) `1 - |s_sim / s_obs - 1|` (floored at -1), the variability
/// ratio of the KGE (Gupta et al. 2009, J. Hydrol. 377, 80-91, eq. 9): without it the
/// correlation lets a model with half the observed sensitivity to climate score as well as a
/// right one. All are at most 1. Without three common years the term is the bias term alone,
/// without any common year 0.
pub fn series_score(
    observed: &[(i32, f64)],
    modelled: &[(i32, f64)],
    first: i32,
    last: i32,
    variability: bool,
) -> f64 {
    let pairs = pairs(observed, modelled, first, last);
    if pairs.is_empty() {
        return 0.0;
    }
    let n = pairs.len() as f64;
    let (mm, mo) = (
        pairs.iter().map(|p| p.0).sum::<f64>() / n,
        pairs.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let var = |f: &dyn Fn(&(f64, f64)) -> f64, mean: f64| {
        pairs.iter().map(|p| (f(p) - mean).powi(2)).sum::<f64>() / n
    };
    let (vm, vo) = (var(&|p| p.0, mm), var(&|p| p.1, mo));
    let scale = vo.sqrt().max(300.0);
    let bias = 1.0 - ((mm - mo).abs() / scale).min(5.0);
    if pairs.len() < 3 || vm <= 0.0 || vo <= 0.0 {
        return bias;
    }
    let cov = pairs.iter().map(|p| (p.0 - mm) * (p.1 - mo)).sum::<f64>() / n;
    let corr = cov / (vm.sqrt() * vo.sqrt());
    if variability {
        let ratio = (1.0 - (vm.sqrt() / vo.sqrt() - 1.0).abs()).max(-1.0);
        (bias + corr + ratio) / 3.0
    } else {
        0.5 * (bias + corr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hydrological_year_start_is_a_day_of_the_365_day_calendar() {
        assert_eq!(doy_of_month_day("10-01").unwrap(), 274);
        assert_eq!(doy_of_month_day("01-01").unwrap(), 1);
        assert_eq!(doy_of_month_day("12-31").unwrap(), 365);
        assert!(doy_of_month_day("02-30").is_err());
        assert!(doy_of_month_day("13-01").is_err());
    }

    #[test]
    fn calendar_day_repeats_the_leap_day_so_the_year_end_keeps_its_date() {
        assert_eq!(calendar_day("2001-10-01"), 274);
        assert_eq!(calendar_day("2004-10-01"), 274);
        assert_eq!(calendar_day("2004-02-29"), 59);
        assert_eq!(calendar_day("2004-12-31"), 365);
        assert_eq!(calendar_day("1900-10-01"), 274);
    }

    #[test]
    fn year_end_closes_the_hydrological_year_ending_that_calendar_year() {
        assert_eq!(closed_year("1965-10-01"), 1965);
        assert_eq!(closed_year("1966-01-01"), 1965);
    }

    fn target(values: &[(i32, f64)]) -> BalanceTarget {
        BalanceTarget {
            series: vec![BalanceSeries {
                name: "test".into(),
                observed: values.to_vec(),
                outline: None,
            }],
            variability: false,
        }
    }

    #[test]
    fn balance_score_is_one_for_a_perfect_series_and_drops_with_bias_and_wrong_variability() {
        let obs = [
            (2000, -800.0),
            (2001, -200.0),
            (2002, -1200.0),
            (2003, -500.0),
        ];
        let t = target(&obs);
        assert!((t.score(&Balances::mean_only(obs.to_vec()), 2000, 2003) - 1.0).abs() < 1e-12);
        // A constant offset of one standard deviation costs the bias term about one.
        let sd = 361.0;
        let shifted: Vec<_> = obs.iter().map(|&(y, b)| (y, b - sd)).collect();
        let s = t.score(&Balances::mean_only(shifted.to_vec()), 2000, 2003);
        assert!(s > 0.4 && s < 0.6, "{s}");
        // Reversed variability gives correlation -1.
        let flipped: Vec<_> = obs
            .iter()
            .map(|&(y, b)| (y, -1000.0 - (b + 1000.0)))
            .collect();
        assert!(t.score(&Balances::mean_only(flipped.to_vec()), 2000, 2003) < 0.0);
        assert_eq!(t.score(&Balances::mean_only(obs.to_vec()), 1990, 1995), 0.0);
    }

    #[test]
    fn balance_score_has_a_gradient_for_large_errors() {
        let obs = [(2000, -150.0), (2001, -100.0), (2002, -200.0)];
        let t = target(&obs);
        let a = t.score(
            &Balances::mean_only(vec![(2000, -1000.0), (2001, -950.0), (2002, -1050.0)]),
            2000,
            2002,
        );
        let b = t.score(
            &Balances::mean_only(vec![(2000, -600.0), (2001, -550.0), (2002, -650.0)]),
            2000,
            2002,
        );
        assert!(b > a);
    }

    #[test]
    fn variability_term_separates_half_the_sensitivity_from_the_right_one() {
        let obs = [
            (2000, -300.0),
            (2001, -900.0),
            (2002, -1500.0),
            (2003, -2100.0),
        ];
        // Same mean and correlation, half the spread.
        let mean = -1200.0;
        let flat: Vec<_> = obs
            .iter()
            .map(|&(y, b)| (y, mean + 0.5 * (b - mean)))
            .collect();
        let mut t = target(&obs);
        let without = t.score(&Balances::mean_only(flat.to_vec()), 2000, 2003);
        t.variability = true;
        let with = t.score(&Balances::mean_only(flat.to_vec()), 2000, 2003);
        assert!((without - 1.0).abs() < 1e-9, "{without}");
        assert!((with - (2.0 + 0.5) / 3.0).abs() < 1e-9, "{with}");
        assert!((t.score(&Balances::mean_only(obs.to_vec()), 2000, 2003) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn several_series_average_their_terms() {
        let a = [(2000, -100.0), (2001, -300.0), (2002, -200.0)];
        let b = [(2000, -1000.0), (2001, -3000.0), (2002, -2000.0)];
        let mut t = target(&a);
        t.series.push(BalanceSeries {
            name: "b".into(),
            observed: b.to_vec(),
            outline: None,
        });
        let model: Vec<_> = a.to_vec();
        let single = target(&a).score(&Balances::mean_only(model.clone()), 2000, 2002);
        let both = t.score(&Balances::mean_only(model.to_vec()), 2000, 2002);
        let only_b = target(&b).score(&Balances::mean_only(model.clone()), 2000, 2002);
        assert!((both - 0.5 * (single + only_b)).abs() < 1e-12);
        assert_eq!(t.means(&Balances::mean_only(model), 2000, 2002).len(), 2);
    }
}
