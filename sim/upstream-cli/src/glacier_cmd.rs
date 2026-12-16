//! `upstream-cli glaciers`: glacier band table from a glacier raster, and the glacier options
//! of `upstream-cli basin`.
//!
//! `upstream-cli glaciers <units_dir> --dem PREFIX --glacier-grid PREFIX --out DIR [--band-m 50] [--latitude RASTER]`
//! intersects the rasterised outlines (`pipeline/rasterize_glaciers.py`: a uint32 raster of
//! outline indices, 0 for none, with a JSON sidecar listing `{index, id, area_km2}` per
//! outline) with the unit labels of `network --out`, cuts every outline in every unit into
//! elevation bands of the terrain model and writes `DIR/glacier-bands.csv`
//! (`unit,glacier,elevation_m,area_km2,outline_area_km2`). With `--latitude RASTER` (latitude of
//! the terrain grid, `grid/dem_lat.bin`) it adds `slope_deg` (mean slope of the band, Horn 1981,
//! for the slope thickness shape) and `radiation_01` to `radiation_12` (monthly terrain factor of
//! the radiation with slope, aspect and horizon, [`upstream_sim::glacier_terrain`]; empty where no
//! cell of the band has a gradient). The initial ice thickness is not
//! in the table: `basin --glaciers` derives it by volume-area scaling
//! ([`upstream_sim::glacier_layer`]), or reads an optional `thickness_m` column.
//!
//! `upstream-cli basin ... --glaciers DIR/glacier-bands.csv [--glacier-model radiation|degree-day|energy-balance]
//! [--glacier-gpu ADAPTER] [--hydro-year-start MM-DD]` couples the glaciers into the basin run (see
//! `docs/modules/snow-glacier.md`); `--glacier-gpu` runs the hourly balance of `energy-balance` on a GPU. The glacier parameters join the calibration vector (see
//! [`GlacierSetup::bounds`]).

use std::fs;

use upstream_sim::basin::Basin;
use upstream_sim::glacier_config::GlacierConfig;
use upstream_sim::glacier_layer::{self, GlacierLayer};
use upstream_sim::glacier_thickness::{Profile, VolumeScaling, profile_thickness};
use upstream_sim::snow::SnowParams;

use crate::{Options, RawGrid};

/// Glacier settings of a basin run: the band table, the layer configuration (structure and,
/// after a fit, values; [`GlacierConfig`]) and the observed ice albedo series.
pub struct GlacierSetup {
    rows: Vec<glacier_layer::BandRow>,
    /// Model structure and start values; the fitted values come with the calibration vector.
    pub config: GlacierConfig,
    /// Upper bound of the relative precipitation gradient on the calibration vector, per m
    /// (`--glacier-gradient-max`).
    pub gradient_max: f64,
    /// Lower bound of the temperature factor of the radiation model on the calibration vector,
    /// mm K-1 day-1 (`--glacier-temp-factor-min`, default 0).
    pub temp_factor_min: f64,
    /// Observed late-summer bare-ice albedo per outline and year (`--glacier-albedo FILE`, the
    /// `ice-albedo.csv` of `upstream-cli glacier albedo`; rows of glacier `all` are the fallback
    /// for outlines without their own series). Before the first year: `--glacier-albedo-before
    /// first|trend`. See `docs/modules/snow-glacier.md`.
    pub ice_albedo: Option<upstream_sim::glacier_albedo::IceAlbedoSeries>,
    /// Glaciers of the band table (thickness and terrain factors), built once.
    glaciers: std::sync::OnceLock<Result<Vec<Option<upstream_sim::glacier::Glacier>>, String>>,
    /// Engine of the hourly energy balance (`--glacier-gpu ADAPTER`), `None` on the CPU.
    engine: Option<upstream_gpu::glacier_hourly::GpuGlacierHourly>,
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

/// The engine of the hourly energy balance on the adapter of `--glacier-gpu`, `None` without the option.
pub fn hourly_engine(
    options: &Options,
) -> Result<Option<upstream_gpu::glacier_hourly::GpuGlacierHourly>, String> {
    let Some(adapter) = options.0.get("glacier-gpu") else {
        return Ok(None);
    };
    let dev = upstream_gpu::land::GpuDevice::open(&adapter.parse()?)?;
    println!("hourly glacier balance on {}", dev.describe());
    Ok(Some(upstream_gpu::glacier_hourly::GpuGlacierHourly::new(
        dev,
    )))
}

/// With an engine (`--glacier-gpu`): runs the glaciers from day `d` of `data` to the day before the next year
/// end or 1 January (the observed ice albedo changes with the year) ahead of the basin, when no day is left from
/// the block before. The day of the year end itself steps on the CPU, because its geometry changes within the
/// basin's day. `days` is the length of the run. Call it after [`set_date`].
pub fn prepare_block(model: &mut Basin, data: &crate::BasinData, d: usize, days: usize) {
    let Some(engine) = data.glaciers.as_ref().and_then(|g| g.engine.as_ref()) else {
        return;
    };
    let Some(layer) = model.glaciers.as_mut() else {
        return;
    };
    let doy = |d: usize| calendar_day(&data.dates[d]);
    if !layer.prepared.is_empty() || doy(d) == layer.year_start_doy || data.weather.len() < days {
        return;
    }
    let n = upstream_sim::glacier_hourly_batch::block_days(layer, d, days - d, doy);
    let block: Vec<_> = (d..d + n)
        .map(|k| {
            (
                data.forcing[k].as_slice(),
                data.weather[k].as_slice(),
                doy(k),
            )
        })
        .collect();
    if let Err(e) = upstream_sim::glacier_hourly_batch::prepare(layer, engine, &block) {
        // The layer is unchanged: the bands step on the CPU.
        eprintln!("hourly glacier balance on the GPU: {e}; the CPU runs the block");
    }
}

impl GlacierSetup {
    /// Reads the glacier options; `None` without `--glaciers`. The hydrological year start
    /// comes from `--hydro-year-start`, else from `hydrological_year_start` in the
    /// `glaciers.json` next to the band table (written by the pipeline from the region
    /// configuration), else 1 October. The structure and values stored with a parameter file
    /// (`--params`) apply unless an option overrides them.
    pub fn from_options(options: &Options) -> Result<Option<Self>, String> {
        let Some(path) = options.0.get("glaciers") else {
            return Ok(None);
        };
        let rows = glacier_layer::parse_band_rows(
            &fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?,
        )?;
        let meta = std::path::Path::new(path).with_file_name("glaciers.json");
        let meta: Option<serde_json::Value> = fs::read_to_string(&meta)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        let from_file = meta
            .as_ref()
            .and_then(|v| v["hydrological_year_start"].as_str().map(str::to_string));
        let start = options
            .0
            .get("hydro-year-start")
            .cloned()
            .or(from_file)
            .unwrap_or_else(|| "10-01".to_string());
        let stored: std::collections::BTreeMap<String, f64> = match options.0.get("params") {
            Some(p) => fs::read_to_string(p)
                .ok()
                .map(|text| {
                    text.lines()
                        .filter_map(|l| l.split_once('='))
                        .filter_map(|(k, v)| Some((k.trim().to_string(), v.trim().parse().ok()?)))
                        .collect()
                })
                .unwrap_or_default(),
            None => Default::default(),
        };
        let mut config = GlacierConfig::from_named(|k| stored.get(k).copied());
        // Without a stored flag the radiation model is the default of `--glaciers`.
        config.radiation = match options.0.get("glacier-model").map(String::as_str) {
            None => stored.get("glacier_radiation").is_none_or(|v| *v > 0.5),
            Some("radiation" | "energy-balance") => true,
            Some("degree-day") => false,
            Some(other) => return Err(format!("unknown --glacier-model {other:?}")),
        };
        // Hourly energy balance (`upstream_sim::glacier_hourly`): needs the weather as the radiation model.
        if let Some(model) = options.0.get("glacier-model") {
            config.hourly = model == "energy-balance";
        }
        let on_off = |key: &str, current: bool| -> Result<bool, String> {
            match options.0.get(key).map(String::as_str) {
                None => Ok(current),
                Some("off" | "0") => Ok(false),
                Some("on" | "1") => Ok(true),
                Some(other) => Err(format!("unknown --{key} {other:?}")),
            }
        };
        config.firn = on_off("glacier-firn", config.firn)?;
        config.snow_radiation = match options.0.get("glacier-snow-model").map(String::as_str) {
            None => config.snow_radiation,
            Some("degree-day") => false,
            Some("radiation") => true,
            Some(other) => return Err(format!("unknown --glacier-snow-model {other:?}")),
        };
        config.terrain = on_off("glacier-terrain", config.terrain)?;
        config.thickness = match options.0.get("glacier-thickness").map(String::as_str) {
            None => config.thickness,
            Some("plastic") => glacier_layer::ThicknessShape::Plastic,
            Some("slope") => glacier_layer::ThicknessShape::Slope,
            Some(other) => return Err(format!("unknown --glacier-thickness {other:?}")),
        };
        let number = |key: &str| -> Result<Option<f64>, String> {
            options
                .0
                .get(key)
                .map(|v| v.parse().map_err(|_| format!("bad --{key} {v:?}")))
                .transpose()
        };
        if let Some(a) = number("glacier-ice-albedo")? {
            config.ice_albedo = Some(a);
        }
        // A measured precipitation gradient of the glacier bands instead of a calibrated one
        // (`--glacier-gradient G`, per m; docs/modules/snow-glacier.md).
        if let Some(g) = number("glacier-gradient")? {
            config.precip_gradient = g;
            config.gradient_fixed = true;
        }
        if let Some(h) = number("glacier-holding")? {
            config.holding = Some(h);
        }
        if let Some(r) = number("glacier-refreeze")? {
            config.refreeze = Some(r);
        }
        // Turbulent heat flux of the radiation model (`upstream_sim::turbulent`).
        use upstream_sim::turbulent::Stability;
        let stability = match options.0.get("glacier-turbulent").map(String::as_str) {
            None => config.turbulent.as_ref().map(|t| t.stability),
            Some("off") => None,
            Some("neutral") => Some(Stability::Neutral),
            Some("richardson") => Some(Stability::Richardson),
            Some("monin-obukhov") => Some(Stability::MoninObukhov),
            Some(other) => return Err(format!("unknown --glacier-turbulent {other:?}")),
        };
        let stability = stability.or(config.hourly.then_some(Stability::Richardson));
        config.turbulent = match stability {
            None => None,
            Some(stability) => {
                let mut t = config.turbulent.clone().unwrap_or_default();
                t.stability = stability;
                if let Some(v) = number("glacier-wind-factor")? {
                    t.wind_factor = v;
                }
                if let Some(v) = number("glacier-z0-ice")? {
                    t.z0_ice_m = v;
                }
                if let Some(v) = number("glacier-z0-snow")? {
                    t.z0_snow_m = v;
                }
                if let Some(v) = number("glacier-z0-scalar-ratio")? {
                    t.scalar_ratio = v;
                }
                Some(t)
            }
        };
        config.year_start_doy = doy_of_month_day(&start)?;
        // Geometry held until the survey (`--glacier-hold-until YEAR`, 0 for none).
        config.survey_year = match options.0.get("glacier-hold-until") {
            Some(v) => Some(
                v.parse::<i32>()
                    .map_err(|_| format!("--glacier-hold-until {v}?"))?,
            )
            .filter(|y| *y != 0),
            None => meta
                .as_ref()
                .and_then(|v| v[upstream_sim::glacier_config::HOLD_KEY].as_i64())
                .map(|y| y as i32),
        };
        let ice_albedo = match options.0.get("glacier-albedo") {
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
        };
        config.albedo_weight = match (&ice_albedo, number("glacier-albedo-weight")?) {
            (Some(_), w) => Some(w.or(config.albedo_weight).unwrap_or(1.0)),
            (None, _) => None,
        };
        if let Some(r) = number("glacier-snow-albedo")? {
            config.snow_albedo_reference = Some(r);
        }
        if let Some(d) = number("glacier-snow-albedo-days")? {
            config.snow_albedo_days = Some(d);
        }
        config.snow_albedo_brock = match options
            .0
            .get("glacier-snow-albedo-aging")
            .map(String::as_str)
        {
            None => config.snow_albedo_brock,
            Some("time") => false,
            Some("brock") => true,
            Some(other) => {
                return Err(format!("unknown --glacier-snow-albedo-aging {other:?}"));
            }
        };
        Ok(Some(Self {
            rows,
            config,
            gradient_max: options.get("glacier-gradient-max", 0.001)?,
            temp_factor_min: options.get("glacier-temp-factor-min", 0.0)?,
            ice_albedo,
            glaciers: std::sync::OnceLock::new(),
            engine: hourly_engine(options)?,
        }))
    }

    /// Whether the radiation model runs (it needs daily weather).
    pub fn radiation(&self) -> bool {
        self.config.radiation
    }

    /// Glacier parameters on the calibration vector: (name, lower, upper, start); see
    /// [`GlacierConfig::bounds`].
    pub fn bounds(&self) -> Vec<(&'static str, f64, f64, f64)> {
        let mut b = self.config.bounds(self.gradient_max);
        for (name, lo, hi, start) in &mut b {
            if *name == "ice_temp_factor" && self.temp_factor_min > *lo {
                *lo = self.temp_factor_min.min(*hi);
                *start = start.max(*lo);
            }
        }
        b
    }

    /// The configuration with the values `v` of the calibration vector (as in [`Self::bounds`]).
    pub fn config_with(&self, v: &[f64]) -> GlacierConfig {
        let mut c = self.config.clone();
        for ((name, ..), &x) in self.bounds().iter().zip(v) {
            c.set_value(name, x);
        }
        c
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
    ) -> Result<GlacierLayer, String> {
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
    ) -> Result<GlacierLayer, String> {
        let config = self.config_with(v);
        let glaciers = self
            .glaciers
            .get_or_init(|| config.glaciers(&self.rows, latitude.len()))
            .clone()?;
        Ok(config.layer_from(
            glaciers,
            glacier_layer::outline_ids(&self.rows),
            latitude,
            elevation,
            area_km2,
            land.t_melt,
            snow,
            self.ice_albedo.as_ref(),
        ))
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
        let layer = self
            .layer(data, v, &land, snow)
            .unwrap_or_else(|e| panic!("glacier layer: {e}"));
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
    let dem_grid = dem.f32_grid()?;
    let elevation: Vec<f64> = dem_grid.data.clone();
    // Surface gradient of every glacier cell (Horn 1981), for the band's mean slope (thickness
    // shape) and mean gradient (terrain factor of the radiation).
    let cell_m = dem.cell_size();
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
    // Terrain of every glacier cell with `--latitude` (latitude raster of the terrain grid): Horn
    // gradient and horizon, for the band's mean slope and the monthly terrain factors of the
    // radiation (upstream_sim::glacier_terrain).
    let latitude: Option<Vec<f64>> = match options.0.get("latitude") {
        Some(path) => {
            let lat = crate::read_f32(path)?;
            if lat.len() != elevation.len() {
                return Err("latitude raster does not match the terrain model".into());
            }
            Some(lat.into_iter().map(f64::from).collect())
        }
        None => None,
    };
    let terrain = |k: usize| {
        let lat = latitude.as_ref()?[k];
        let gradient = upstream_sim::glacier_albedo::gradient(&dem_grid, cell_m, k)?;
        Some(glacier_layer::CellTerrain {
            gradient,
            latitude_deg: lat,
            horizon: upstream_sim::glacier_terrain::horizon(&dem_grid, cell_m, k),
        })
    };
    let mut bands = glacier_layer::aggregate_cells_terrain(
        &labels,
        &glacier,
        &elevation,
        latitude
            .is_some()
            .then_some(&terrain as glacier_layer::TerrainOf),
        cell_km2,
        band_m,
    );
    // Surface of the inventory date (`--surface-later GRID`): the terrain model is younger than an
    // old inventory, and its surface lies below the surface of the inventory year by the ice lost
    // since. Every band of an outline is raised by that loss, distributed by the delta-h function
    // of the outline's size class (docs/modules/snow-glacier.md, "Start geometry").
    let scaling = match options.0.get("volume-scaling") {
        Some(v) => VolumeScaling::parse(v)?,
        None => VolumeScaling::default(),
    };
    let mut shift = vec![0.0; bands.len()];
    if let Some(path) = options.0.get("surface-later") {
        let later = RawGrid::read(path)?;
        if later.rows != grid.rows || later.cols != grid.cols {
            return Err("--surface-later raster differs in size".into());
        }
        let later: Vec<bool> = later
            .bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b) != 0)
            .collect();
        let mut area_later: std::collections::BTreeMap<u32, f64> = Default::default();
        for (g, l) in glacier.iter().zip(&later) {
            if *g != 0 && *l {
                *area_later.entry(*g).or_default() += cell_km2;
            }
        }
        let band_rows: Vec<(u32, f64, f64)> = bands
            .iter()
            .map(|b| (b.glacier, b.elevation_m, b.area_km2))
            .collect();
        shift = glacier_layer::surface_lowering_with(
            &band_rows,
            &|g| area_later.get(&g).copied().unwrap_or(0.0),
            scaling,
        );
        for (b, dz) in bands.iter_mut().zip(&shift) {
            b.elevation_m += dz;
        }
        let raised: f64 = shift
            .iter()
            .zip(&bands)
            .map(|(dz, b)| dz * b.area_km2)
            .sum::<f64>()
            / bands.iter().map(|b| b.area_km2).sum::<f64>().max(1e-9);
        println!(
            "surface of the inventory date: bands raised by {raised:.1} m on average (ice lost until the later inventory {path})"
        );
    }
    if bands.is_empty() {
        println!("no glaciers inside the catchment; no band table written");
        return Ok(());
    }
    // Ice thickness of the region (`--volume-scaling`, `--thickness-profile`) instead of the default the
    // run computes: the whole outline over all units, on the surface of the inventory date.
    let thickness: Option<Vec<f64>> = match options.0.get("thickness-profile") {
        None if options.0.contains_key("volume-scaling") => {
            return Err("--volume-scaling needs --thickness-profile".into());
        }
        None => None,
        Some(path) => {
            let profile =
                Profile::parse(&fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)?;
            let mut h = vec![0.0; bands.len()];
            let mut of: std::collections::BTreeMap<u32, Vec<usize>> = Default::default();
            for (k, b) in bands.iter().enumerate() {
                of.entry(b.glacier).or_default().push(k);
            }
            for (g, rows) in of {
                let part: Vec<(f64, f64)> = rows
                    .iter()
                    .map(|&k| (bands[k].elevation_m, bands[k].area_km2))
                    .collect();
                let area = outline_of(g)
                    .and_then(|o| o["area_km2"].as_f64())
                    .ok_or(format!("outline {g} has no area"))?;
                for (k, t) in rows
                    .into_iter()
                    .zip(profile_thickness(&part, area, scaling, &profile))
                {
                    h[k] = t;
                }
            }
            Some(h)
        }
    };
    let mut text = String::from("unit,glacier,elevation_m,area_km2,outline_area_km2");
    if thickness.is_some() {
        text.push_str(",thickness_m");
    }
    let shifted = shift.iter().any(|d| *d != 0.0);
    if shifted {
        text.push_str(",surface_shift_m");
    }
    if latitude.is_some() {
        text.push_str(",slope_deg");
        for m in 1..=12 {
            text.push_str(&format!(",radiation_{m:02}"));
        }
    }
    text.push('\n');
    let mut total = 0.0;
    for (k, (b, dz)) in bands.iter().zip(&shift).enumerate() {
        let thickness_text = thickness
            .as_ref()
            .map_or(String::new(), |h| format!(",{:.3}", h[k]));
        let o = outline_of(b.glacier).ok_or(format!("outline {} not listed", b.glacier))?;
        let shift_text = if shifted {
            format!(",{dz:.1}")
        } else {
            String::new()
        };
        total += b.area_km2;
        let terrain = match (&latitude, b.terrain) {
            (None, _) => String::new(),
            (Some(_), None) => ",".repeat(13),
            (Some(_), Some((slope, f))) => {
                let mut t = format!(",{slope:.2}");
                for x in f {
                    t.push_str(&format!(",{x:.4}"));
                }
                t
            }
        };
        text.push_str(&format!(
            "{},{},{:.1},{:.6},{:.6}{thickness_text}{shift_text}{terrain}\n",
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
        prepare_block(&mut model, data, k, data.dates.len());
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
    /// Adds the change term (change of the mean balance from the first to the second half of
    /// the balance years) to the objective term, objective suffix `-balance-trend` (with the
    /// variability term).
    pub change: bool,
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
            change: false,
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
            prepare_block(&mut model, data, d, days);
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
                    self.change,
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
/// mean, with `variability` (c) `1 - |s_sim / s_obs - 1|` (floored at -1), the variability
/// ratio of the KGE (Gupta et al. 2009, J. Hydrol. 377, 80-91, eq. 9): without it the
/// correlation lets a model with half the observed sensitivity to climate score as well as a
/// right one, and with `change` (d) `1 - |dB_sim - dB_obs| / scale` (floored at -4), with `dB`
/// the change of the mean balance from the first half of the years (up to their midpoint) to the
/// second: the response to the slow warming inside the calibration years, which neither the
/// mean nor the year-to-year terms see (my formulation). All are at most 1. Without three common
/// years the term is the bias term alone, without any common year 0.
pub fn series_score(
    observed: &[(i32, f64)],
    modelled: &[(i32, f64)],
    first: i32,
    last: i32,
    variability: bool,
    change: bool,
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
    let mut terms = vec![bias, corr];
    if variability {
        terms.push((1.0 - (vm.sqrt() / vo.sqrt() - 1.0).abs()).max(-1.0));
    }
    if change {
        // Mean of each half of the years of the series (with their modelled counterparts).
        let mid = 0.5 * f64::from(first + last);
        let years: Vec<i32> = observed
            .iter()
            .filter(|(y, _)| (first..=last).contains(y))
            .filter(|(y, _)| modelled.iter().any(|m| m.0 == *y))
            .map(|(y, _)| *y)
            .collect();
        let half = |early: bool| {
            let p: Vec<&(f64, f64)> = pairs
                .iter()
                .zip(&years)
                .filter(|(_, y)| (f64::from(**y) <= mid) == early)
                .map(|(p, _)| p)
                .collect();
            let k = p.len().max(1) as f64;
            (
                p.iter().map(|x| x.0).sum::<f64>() / k,
                p.iter().map(|x| x.1).sum::<f64>() / k,
                p.len(),
            )
        };
        let (a, b) = (half(true), half(false));
        if a.2 > 0 && b.2 > 0 {
            let (dm, d_o) = (b.0 - a.0, b.1 - a.1);
            terms.push(1.0 - ((dm - d_o).abs() / scale).min(5.0));
        }
    }
    terms.iter().sum::<f64>() / terms.len() as f64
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
            change: false,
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
    fn change_term_separates_a_flat_model_from_one_that_follows_the_warming() {
        // Observed: 0 in the first half, -600 in the second, with year-to-year noise. A model with
        // the right mean, variance and correlation but no change scores lower than the right one.
        let years: Vec<i32> = (1963..=1992).collect();
        let noise = |y: i32| 150.0 * (f64::from(y) * 1.7).sin();
        let obs: Vec<(i32, f64)> = years
            .iter()
            .map(|&y| (y, if y <= 1977 { 0.0 } else { -600.0 } + noise(y)))
            .collect();
        let flat: Vec<(i32, f64)> = years
            .iter()
            .map(|&y| (y, -300.0 + 1.9 * noise(y)))
            .collect();
        let right = obs.clone();
        let score = |m: &[(i32, f64)], change| series_score(&obs, m, 1963, 1992, true, change);
        assert!((score(&right, true) - 1.0).abs() < 1e-12);
        let (with, without) = (score(&flat, true), score(&flat, false));
        assert!(
            with < without,
            "change term must penalise the flat model: {with} {without}"
        );
        // The midpoint splits 1963-1977 from 1978-1992.
        assert!(score(&right, false) > 0.999);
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
