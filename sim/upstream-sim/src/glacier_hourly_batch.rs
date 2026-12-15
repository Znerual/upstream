//! The hourly glacier energy balance ([`crate::glacier_hourly`]) as flat batches for an engine (the GPU,
//! `upstream_gpu::glacier_hourly`).
//!
//! Glaciers take nothing back from the basin: their day depends on the weather only. A block of days up to the
//! next year end can therefore run ahead of the basin, all units with ice at once. [`prepare`] does so for one layer
//! and leaves the daily fluxes in [`GlacierLayer::prepared`], which [`crate::basin::Basin::begin_day`] hands to the
//! basin day by day instead of stepping the bands.
//!
//! The band states of the layer are those of the end of the block from the start of the block on: the ice and snow
//! of the storage diagnostics ([`crate::basin::Basin::storage_mm`]) run ahead inside a block and agree again at
//! its end. The discharge and the year ends are not affected. Runs that show the storage every day (the game) step
//! the glaciers on the CPU.

use std::sync::Arc;

use crate::climate::DailyWeather;
use crate::glacier::{GlacierFluxes, ICE_DENSITY, WATER_DENSITY};
use crate::glacier_hourly::HourlyDay;
use crate::glacier_layer::GlacierLayer;
use crate::land::Forcing;
use crate::pet::pressure_from_elevation;
use crate::turbulent::{Stability, TurbulentParams};

/// Fluxes and mean snow water of the units of one day (`None`: no ice), as `DayStart::glacier`.
pub type DayFluxes = Vec<Option<(GlacierFluxes, f64)>>;

/// Values per glacier lane and day.
pub mod day_in {
    pub const PRECIP: usize = 0;
    pub const MEAN_C: usize = 1;
    /// Half the daily temperature range, K.
    pub const HALF_RANGE: usize = 2;
    pub const VAPOUR_KPA: usize = 3;
    pub const SHORTWAVE_MJ: usize = 4;
    pub const WIND: usize = 5;
    pub const PRESSURE_KPA: usize = 6;
    pub const CLOUD: usize = 7;
    /// `sin(lat) sin(decl)`, `cos(lat) cos(decl)` and the sunset hour angle of the day.
    pub const SIN_SIN: usize = 8;
    pub const COS_COS: usize = 9;
    pub const SUNSET: usize = 10;
    /// Day of the 365-day calendar less one (terrain factor).
    pub const DAY: usize = 11;
    pub const COUNT: usize = 12;
}

/// Values per lane.
pub mod lane {
    pub const FIRST_BAND: usize = 0;
    pub const BANDS: usize = 1;
    pub const AREA: usize = 2;
    pub const COUNT: usize = 4;
}

/// Values per band.
pub mod band {
    pub const DZ: usize = 0;
    pub const WEIGHT: usize = 1;
    pub const AREA: usize = 2;
    pub const ICE_MM: usize = 3;
    pub const UNDERLYING: usize = 4;
    pub const PRECIP_FACTOR: usize = 5;
    /// Pressure at the band over that at the unit's elevation.
    pub const PRESSURE_RATIO: usize = 6;
    /// Row of the terrain factors, -1 without.
    pub const RADIATION_ROW: usize = 7;
    /// Lane of the band.
    pub const LANE: usize = 8;
    pub const COUNT: usize = 10;
}

/// State per band: solid and liquid water, cold content, albedo, accumulated temperature, ice melt of the year.
pub const STATE: usize = 6;
/// Outputs per lane and day, as [`crate::glacier_batch::OUT`].
pub const OUT: usize = crate::glacier_batch::OUT;

/// Global parameters.
pub mod global {
    pub const T_RAIN: usize = 0;
    pub const T_SNOW: usize = 1;
    pub const RAIN_CORRECTION: usize = 2;
    pub const SNOW_CORRECTION: usize = 3;
    pub const RESET_MM: usize = 4;
    pub const FRESH: usize = 5;
    pub const AGED: usize = 6;
    pub const DECAY_DAYS: usize = 7;
    pub const THIN_MM: usize = 8;
    pub const HOLDING: usize = 9;
    pub const LAPSE: usize = 10;
    pub const PRECIP_GRADIENT: usize = 11;
    /// Neutral exchange coefficient times wind factor, and the Richardson term `g z / factor^2` (0: neutral).
    pub const SNOW_EXCHANGE: usize = 12;
    pub const SNOW_RICHARDSON: usize = 13;
    pub const ICE_EXCHANGE: usize = 14;
    pub const ICE_RICHARDSON: usize = 15;
    pub const WIND_FACTOR: usize = 16;
    pub const COUNT: usize = 20;
}

/// A batch: one layer's units with ice over a block of days.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HourlyPack {
    pub lanes: usize,
    pub bands: usize,
    pub days: usize,
    pub lane: Vec<f32>,
    pub band: Vec<f32>,
    pub global: Vec<f32>,
    /// `days x lanes x day_in::COUNT`.
    pub day: Vec<f32>,
    /// Terrain factors, 365 per row.
    pub radiation: Vec<f32>,
    pub state: Vec<f32>,
    /// Unit of every lane (CPU side).
    pub units: Vec<usize>,
}

/// An engine that steps a batch: returns the outputs (`days x lanes x OUT`) and the band state at the end.
pub trait HourlyEngine: Send + Sync + std::fmt::Debug {
    fn run(&self, pack: &HourlyPack) -> Result<(Vec<f32>, Vec<f32>), String>;
}

/// The weather of one day of a block: forcing and daily weather of every unit, day of the 365-day calendar.
pub type BlockDay<'a> = (&'a [Forcing], &'a [DailyWeather], u32);

impl HourlyPack {
    /// Packs `layer` and the days of a block; `None` when the layer does not run the hourly balance, has no ice, or
    /// has an option that the engine does not have (the snow albedo of Brock et al. 2000, two wind factors).
    pub fn new(layer: &GlacierLayer, days: &[BlockDay<'_>]) -> Option<Self> {
        let p = &layer.params;
        let hourly = p.hourly.as_ref()?;
        let one_wind = hourly.snow.wind_factor == hourly.ice.wind_factor;
        if !layer.use_weather || !one_wind || p.snow.albedo.brock.is_some() {
            return None;
        }
        let mut pack = Self {
            days: days.len(),
            global: vec![0.0; global::COUNT],
            ..Self::default()
        };
        let a = &p.snow.albedo;
        let g = &mut pack.global;
        for (k, v) in [
            (global::T_RAIN, p.snow.t_rain),
            (global::T_SNOW, p.snow.t_snow),
            (global::RAIN_CORRECTION, p.snow.rain_correction),
            (global::SNOW_CORRECTION, p.snow.snow_correction),
            (global::RESET_MM, a.reset_mm.max(1e-6)),
            (global::FRESH, a.fresh),
            (global::AGED, a.aged),
            (global::DECAY_DAYS, a.decay_days.max(1e-6)),
            (global::THIN_MM, a.thin_pack_mm.max(1e-6)),
            (global::HOLDING, p.snow.holding),
            (global::LAPSE, p.lapse_rate),
            (global::PRECIP_GRADIENT, p.precipitation_gradient),
            (global::WIND_FACTOR, hourly.snow.wind_factor),
        ] {
            g[k] = v as f32;
        }
        let exchange = |t: &TurbulentParams| {
            let richardson = if t.stability == Stability::Neutral {
                0.0
            } else {
                crate::turbulent::GRAVITY * t.height_m
            };
            (t.neutral_coefficient() as f32, richardson as f32)
        };
        (g[global::SNOW_EXCHANGE], g[global::SNOW_RICHARDSON]) = exchange(&hourly.snow);
        (g[global::ICE_EXCHANGE], g[global::ICE_RICHARDSON]) = exchange(&hourly.ice);
        let mut rows: Vec<Arc<[f32]>> = Vec::new();
        for (u, glacier) in layer.glaciers.iter().enumerate() {
            let Some(glacier) = glacier else { continue };
            let total = glacier.area_km2();
            let mut l = [0.0f32; lane::COUNT];
            l[lane::FIRST_BAND] = pack.bands as f32;
            l[lane::BANDS] = glacier.bands.len() as f32;
            l[lane::AREA] = total as f32;
            pack.lane.extend_from_slice(&l);
            pack.units.push(u);
            for b in &glacier.bands {
                let mut r = [0.0f32; band::COUNT];
                let reference = layer.elevation_m[u];
                r[band::LANE] = (pack.units.len() - 1) as f32;
                r[band::DZ] = (b.elevation_m - reference) as f32;
                r[band::WEIGHT] = (b.area_km2 / total.max(1e-12)) as f32;
                r[band::AREA] = b.area_km2 as f32;
                r[band::ICE_MM] = (b.ice_thickness_m * 1000.0 * ICE_DENSITY / WATER_DENSITY) as f32;
                r[band::UNDERLYING] = if b.firn && p.ice.firn_melt_ratio.is_some() {
                    p.ice.firn_albedo
                } else {
                    b.ice_albedo.unwrap_or(p.ice.albedo)
                } as f32;
                r[band::PRECIP_FACTOR] = b.precipitation_factor as f32;
                r[band::PRESSURE_RATIO] = (pressure_from_elevation(b.elevation_m)
                    / pressure_from_elevation(reference))
                    as f32;
                r[band::RADIATION_ROW] = match &b.radiation_factor {
                    Some(f) => {
                        rows.push(f.clone());
                        (rows.len() - 1) as f32
                    }
                    None => -1.0,
                };
                pack.band.extend_from_slice(&r);
                pack.state.extend_from_slice(&[
                    b.snow.swe as f32,
                    b.snow.liquid as f32,
                    b.snow.cold_content as f32,
                    b.snow.albedo as f32,
                    b.snow.t_acc as f32,
                    b.ice_melt_year_mm as f32,
                ]);
                pack.bands += 1;
            }
        }
        pack.lanes = pack.units.len();
        if pack.lanes == 0 {
            return None;
        }
        pack.radiation = rows.iter().flat_map(|r| r.iter().copied()).collect();
        for (forcing, weather, doy) in days {
            for &u in &pack.units {
                let latitude = layer.latitude_deg[u];
                let d = HourlyDay::new(&weather[u], latitude, layer.elevation_m[u], *doy);
                let (sin_sin, cos_cos, sunset) = crate::glacier_hourly::sun_terms(latitude, *doy);
                let mut v = [0.0f32; day_in::COUNT];
                for (k, x) in [
                    (day_in::PRECIP, forcing[u].precipitation.max(0.0)),
                    (day_in::MEAN_C, forcing[u].temperature),
                    (
                        day_in::HALF_RANGE,
                        0.5 * (weather[u].t_max_c - weather[u].t_min_c).max(0.0),
                    ),
                    (day_in::VAPOUR_KPA, d.weather.vapour_pressure_kpa.max(0.0)),
                    (day_in::SHORTWAVE_MJ, d.weather.solar_radiation_mj.max(0.0)),
                    (day_in::WIND, d.weather.wind_2m_ms),
                    (day_in::PRESSURE_KPA, d.weather.pressure_kpa),
                    (day_in::CLOUD, d.cloud()),
                    (day_in::SIN_SIN, sin_sin),
                    (day_in::COS_COS, cos_cos),
                    (day_in::SUNSET, sunset),
                    (day_in::DAY, f64::from(doy.clamp(&1, &365) - 1)),
                ] {
                    v[k] = x as f32;
                }
                pack.day.extend_from_slice(&v);
            }
        }
        Some(pack)
    }

    /// Writes the band state back into `layer`.
    pub fn apply_state(&self, layer: &mut GlacierLayer, state: &[f32]) {
        let mut rows = state.as_chunks::<STATE>().0.iter();
        for &u in &self.units {
            for b in layer.glaciers[u].iter_mut().flat_map(|g| &mut g.bands) {
                let Some(s) = rows.next() else { return };
                b.snow.swe = f64::from(s[0]);
                b.snow.liquid = f64::from(s[1]);
                b.snow.cold_content = f64::from(s[2]);
                b.snow.albedo = f64::from(s[3]);
                b.snow.t_acc = f64::from(s[4]);
                // All ice melted in f32 is all ice melted (as `glacier_batch`).
                let ice_mm = b.ice_thickness_m * 1000.0 * ICE_DENSITY / WATER_DENSITY;
                b.ice_melt_year_mm = if s[5] >= ice_mm as f32 {
                    ice_mm
                } else {
                    f64::from(s[5])
                };
            }
        }
    }

    /// Daily fluxes of `units` units from the outputs of the engine.
    pub fn fluxes(&self, units: usize, out: &[f32]) -> Vec<DayFluxes> {
        out.chunks(self.lanes * OUT)
            .map(|day| {
                let mut v: DayFluxes = vec![None; units];
                for (o, &u) in day.as_chunks::<OUT>().0.iter().zip(&self.units) {
                    let o = o.map(f64::from);
                    let flux = GlacierFluxes {
                        rain: o[0],
                        snowfall: o[1],
                        vapour: o[2],
                        snow_melt: o[3],
                        ice_melt: o[4],
                        runoff: o[5],
                        area_km2: o[6],
                    };
                    v[u] = Some((flux, o[7]));
                }
                v
            })
            .collect()
    }
}

/// Days from `first` (its day of the 365-day calendar given by `calendar`) to the day before the next year end
/// or 1 January after it, at most `rest` and at least one.
pub fn block_days(
    layer: &GlacierLayer,
    first: usize,
    rest: usize,
    calendar: impl Fn(usize) -> u32,
) -> usize {
    (1..rest)
        .find(|&d| [1, layer.year_start_doy].contains(&calendar(first + d)))
        .unwrap_or(rest)
        .max(1)
}

/// Steps the glaciers of `layer` through `days` on `engine` and stores their fluxes for the basin. No day of the
/// block may be the day of a year end, whose geometry changes within the basin's day: that day runs on the CPU.
/// `Ok(false)`: the layer is not supported and is stepped on the CPU.
pub fn prepare(
    layer: &mut GlacierLayer,
    engine: &dyn HourlyEngine,
    days: &[BlockDay<'_>],
) -> Result<bool, String> {
    let Some(pack) = HourlyPack::new(layer, days) else {
        return Ok(false);
    };
    let (out, state) = engine.run(&pack)?;
    layer.prepared = pack.fluxes(layer.glaciers.len(), &out).into();
    pack.apply_state(layer, &state);
    Ok(true)
}
