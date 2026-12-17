//! Hourly surface energy balance of snow and ice on a glacier (optional, off by default).
//!
//! The daily melt models work on the mean of a day. Over a glacier the sign of the surface energy changes
//! within the day: it melts in the afternoon and freezes again at night, and the daily mean hides both. This
//! module steps every elevation band through 24 hours with the energy fluxes at the surface temperature that
//! balances them.
//!
//! # Hourly weather from the daily forcing
//!
//! The forcing packages and the weather generator are daily. The hours follow from them
//! ([`HourlyDay`]) as in MELODIST (Foerster et al. 2016, Geosci. Model Dev. 9, 2315-2333):
//!
//! - temperature: their eq. 1 (method T1a), a cosine with the daily minimum and maximum and the maximum at
//!   14:00; its daily mean is the mean of the two;
//! - shortwave: the daily sum spread with the extraterrestrial radiation of the hour (FAO-56, Allen et al.
//!   1998, eq. 28), times the band's terrain factor;
//! - vapour pressure and wind: constant, the vapour pressure at most saturated over ice or water;
//! - precipitation: even over the day; rain and snow are separated by the daily mean temperature as in
//!   the daily models, so the parameters of the precipitation correction keep their meaning.
//!
//! # Energy balance
//!
//! `Q(Ts) = (1 - alpha) SW + eps (LW_in - sigma Ts^4) + H(Ts) + LE(Ts) + Q_rain`, positive towards the surface.
//!
//! - Incoming longwave: Brutsaert (1975) clear-sky emissivity with the cloud share of the day from the ratio of
//!   shortwave to clear-sky shortwave, as [`crate::snow`].
//! - Turbulent fluxes: bulk method with the stability correction of [`crate::turbulent`] (Braithwaite 1995),
//!   here over a surface at `Ts`.
//! - Surface temperature: the equilibrium approach of the Utah Energy Balance model (Tarboton and Luce 1996,
//!   Utah Energy Balance Snow Accumulation and Melt Model, eqs. 44 to 46): `Q(Ts) = K (Ts - T)`, with
//!   the temperature `T` of the store below and the surface conductance `K`. The equation is linearised and
//!   iterated; when the solution is above 0 C, `Ts` is 0 C and the surplus melts.
//! - Store: the snow and the uppermost [`LAYER_MM`] of ice below it, with the cold content
//!   `cold = -c_i (swe + LAYER_MM) T` ([`Snowpack::cold_content`]). Liquid water refreezes in a cold store; the ice
//!   surface lets its melt water run off.
//!
//! Mass closes as in the daily models. Energy closes as
//! `energy_in = d(Lf liquid - cold) + Lf (outflow of melt and rain)` ([`HourlyFluxes`]).
//!
//! Units: mm w.e., MJ m-2, W m-2 for fluxes, degrees C, kPa, m s-1.

use std::f64::consts::PI;

use crate::climate::DailyWeather;
use crate::glacier::{
    Glacier, GlacierBand, GlacierFluxes, GlacierParams, ICE_DENSITY, WATER_DENSITY,
};
use crate::pet::{extraterrestrial_radiation, pressure_from_elevation, saturation_vapour_pressure};
use crate::snow::LATENT_FUSION;
use crate::turbulent::{GRAVITY, TurbulentParams, richardson_factor};

/// MJ m-2 of 1 W m-2 over an hour.
pub const HOUR_MJ_PER_W: f64 = 3.6e-3;
const SIGMA: f64 = 5.670_374e-8;
/// Longwave emissivity of snow and ice (as [`crate::snow`]).
pub const EMISSIVITY: f64 = 0.98;
/// Specific heat of air, J kg-1 K-1.
pub const CP_AIR: f64 = 1005.0;
/// Gas constant of dry air, J kg-1 K-1.
pub const R_DRY: f64 = 287.05;
const MIN_WIND: f64 = 0.5;
/// Specific heat of ice, MJ kg-1 K-1.
pub const C_ICE: f64 = 2.1e-3;
/// Specific heat of water, MJ kg-1 K-1.
pub const C_WATER: f64 = 4.18e-3;
/// Latent heat of sublimation and of vaporisation, MJ kg-1. Their difference is the latent heat of
/// fusion, so that condensation as liquid and as frost book the same energy.
pub const LATENT_SUBLIMATION: f64 = 2.834;
/// See [`LATENT_SUBLIMATION`], MJ kg-1.
pub const LATENT_VAPORISATION: f64 = LATENT_SUBLIMATION - LATENT_FUSION;
/// Surface conductance of snow, W m-2 K-1: `K_s rho_s c_s` with the calibrated `K_s` = 0.02 m h-1, 450 kg m-3
/// and 2.09 kJ kg-1 K-1 of Tarboton and Luce (1996, tables 1 and 2).
pub const CONDUCTANCE_SNOW: f64 = 0.02 / 3600.0 * 450.0 * 2090.0;
/// Surface conductance of ice, W m-2 K-1: the conductivity of ice 2.1 W m-1 K-1 over the depth of
/// penetration of the daily temperature wave, `sqrt(k P / (pi rho c))` = 0.175 m (their section on `K_s`).
pub const CONDUCTANCE_ICE: f64 = 12.0;
/// Ice in the thermal store below the surface, mm w.e.: the 0.4 m interacting depth of Tarboton and Luce (1996,
/// table 2, `D_e`) at the density of ice.
pub const LAYER_MM: f64 = 360.0;
/// Linearised steps for the surface temperature per hour; the first starts from the hour before.
pub const ITERATIONS: usize = 3;
/// Hour of the highest temperature (Foerster et al. 2016, method T1a).
const HOUR_OF_MAXIMUM: f64 = 14.0;

/// Settings of the hourly balance that the daily models do not have.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HourlyParams {
    /// Turbulent exchange over snow and over ice. [`crate::turbulent::Stability::Neutral`] switches the
    /// stability correction off; the other variants use the Richardson number.
    pub snow: TurbulentParams,
    pub ice: TurbulentParams,
}

/// The hours of one day for one unit, shared by its bands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HourlyDay {
    /// Departure of the temperature from the daily mean, K.
    pub temperature_offset: [f64; 24],
    /// Share of the daily shortwave sum.
    pub shortwave_share: [f64; 24],
    pub weather: DailyWeather,
    /// Clear-sky shortwave radiation of the day, MJ m-2.
    pub clear_sky_mj: f64,
}

/// Departure of the hour's temperature from the daily mean over half the daily range: the mean of eq. 1 of
/// Foerster et al. (2016) over hour `h`.
fn temperature_shape(h: usize) -> f64 {
    let x = |t: f64| (PI * (t - HOUR_OF_MAXIMUM) / 12.0).sin() * 12.0 / PI;
    x(h as f64 + 1.0) - x(h as f64)
}

/// `sin(lat) sin(decl)`, `cos(lat) cos(decl)` and the sunset hour angle (FAO-56 eqs. 24 and 25).
pub(crate) fn sun_terms(latitude_deg: f64, day_of_year: u32) -> (f64, f64, f64) {
    let phi = latitude_deg.to_radians();
    let declination = 0.409 * (2.0 * PI / 365.0 * f64::from(day_of_year) - 1.39).sin();
    let sunset = (-phi.tan() * declination.tan()).clamp(-1.0, 1.0).acos();
    (
        phi.sin() * declination.sin(),
        phi.cos() * declination.cos(),
        sunset,
    )
}

/// Share of every hour in the daily extraterrestrial radiation (FAO-56 eqs. 28 to 33, solar time).
pub fn shortwave_shares(latitude_deg: f64, day_of_year: u32) -> [f64; 24] {
    let (sin_sin, cos_cos, sunset) = sun_terms(latitude_deg, day_of_year);
    let angle = |t: f64| (PI / 12.0 * (t - 12.0)).clamp(-sunset, sunset);
    let mut share: [f64; 24] = std::array::from_fn(|h| {
        let (a, b) = (angle(h as f64), angle(h as f64 + 1.0));
        ((b - a) * sin_sin + cos_cos * (b.sin() - a.sin())).max(0.0)
    });
    let sum: f64 = share.iter().sum();
    if sum > 0.0 {
        share.iter_mut().for_each(|s| *s /= sum);
    } else {
        share = [1.0 / 24.0; 24];
    }
    share
}

impl HourlyDay {
    /// The hours of `weather` at `latitude_deg` and the elevation of the weather.
    pub fn new(
        weather: &DailyWeather,
        latitude_deg: f64,
        elevation_m: f64,
        day_of_year: u32,
    ) -> Self {
        let half_range = 0.5 * (weather.t_max_c - weather.t_min_c).max(0.0);
        let mut weather = *weather;
        if weather.pressure_kpa <= 0.0 {
            weather.pressure_kpa = pressure_from_elevation(elevation_m);
        }
        Self {
            temperature_offset: std::array::from_fn(|h| half_range * temperature_shape(h)),
            shortwave_share: shortwave_shares(latitude_deg, day_of_year),
            weather,
            clear_sky_mj: (0.75 + 2e-5 * elevation_m)
                * extraterrestrial_radiation(latitude_deg, day_of_year),
        }
    }

    /// Cloud share of the day from the ratio of shortwave to clear-sky shortwave (FAO-56 eq. 39, as `snow.rs`).
    pub fn cloud(&self) -> f64 {
        if self.clear_sky_mj > 0.5 {
            let ratio = (self.weather.solar_radiation_mj.max(0.0) / self.clear_sky_mj).min(1.0);
            (1.0 - (1.35 * ratio - 0.35)).clamp(0.0, 1.0)
        } else {
            0.5
        }
    }
}

/// Water and energy of one band over one day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HourlyFluxes {
    pub rain: f64,
    pub snowfall: f64,
    /// Condensation minus sublimation and evaporation.
    pub vapour: f64,
    pub snow_melt: f64,
    /// Loss of ice: melt plus sublimation.
    pub ice_loss: f64,
    pub runoff: f64,
    pub refreeze: f64,
    /// Energy that entered the band, MJ m-2: surface fluxes, heat of the precipitation and the latent heat of
    /// the liquid that arrives.
    pub energy_in: f64,
    /// Mean surface temperature, degrees C.
    pub surface_temperature: f64,
    /// Mean fluxes of the day, W m-2: net shortwave, net longwave, sensible, latent.
    pub shortwave_w: f64,
    pub longwave_w: f64,
    pub sensible_w: f64,
    pub latent_w: f64,
}

/// Saturation vapour pressure over ice, kPa (Magnus form of Alduchov and Eskridge 1996), and its slope.
fn over_ice(t_c: f64) -> (f64, f64) {
    let e = 0.61094 * (21.875 * t_c / (t_c + 265.5)).exp();
    (e, e * 21.875 * 265.5 / ((t_c + 265.5) * (t_c + 265.5)))
}

/// Constant terms of the turbulent fluxes of a band and day.
#[derive(Clone, Copy)]
struct Exchange {
    /// `rho cp C u`, W m-2 K-1, and `rho 0.622 / P C u`, kg m-2 s-1 kPa-1, both neutral.
    heat: f64,
    vapour: f64,
    /// `g z / u^2`, K K-1.
    richardson: f64,
}

impl Exchange {
    fn new(p: &TurbulentParams, rho: f64, wind_ms: f64, pressure_kpa: f64) -> Self {
        let u = (wind_ms * p.wind_factor).max(MIN_WIND);
        let c = p.neutral_coefficient() * u * rho;
        Self {
            heat: c * CP_AIR,
            vapour: c * 0.622 / pressure_kpa,
            richardson: if p.stability == crate::turbulent::Stability::Neutral {
                0.0
            } else {
                GRAVITY * p.height_m / (u * u)
            },
        }
    }
}

/// Fluxes at a surface temperature, W m-2.
#[derive(Clone, Copy, Default)]
struct Surface {
    longwave: f64,
    sensible: f64,
    latent: f64,
    /// Derivative of their sum by the surface temperature at a fixed stability, negative.
    slope: f64,
}

/// Weather of one hour on a band.
#[derive(Clone, Copy)]
struct Hour {
    t: f64,
    e: f64,
    longwave_in: f64,
}

fn surface(x: &Exchange, h: &Hour, ts: f64) -> Surface {
    let tk = ts + 273.15;
    let stability = richardson_factor(x.richardson * (h.t - ts) / (h.t + 273.15));
    let (es, des) = if ts == 0.0 {
        (0.61094, 0.61094 * 21.875 / 265.5)
    } else {
        over_ice(ts)
    };
    // At the melting point the surface is wet: evaporation, below it sublimation.
    let latent_heat = if ts < 0.0 {
        LATENT_SUBLIMATION
    } else {
        LATENT_VAPORISATION
    } * 1e6;
    let (heat, vapour) = (x.heat * stability, x.vapour * stability * latent_heat);
    let radiated = EMISSIVITY * SIGMA * tk * tk * tk;
    Surface {
        longwave: h.longwave_in - radiated * tk,
        sensible: heat * (h.t - ts),
        latent: vapour * (h.e - es),
        slope: -4.0 * radiated - heat - vapour * des,
    }
}

/// Steps one band through the hours of `day`. `dz` is the band's elevation above that of the weather, `precip` its
/// precipitation (mm) and `radiation` its terrain factor.
#[allow(clippy::too_many_arguments)]
pub fn step_band(
    band: &mut GlacierBand,
    params: &GlacierParams,
    hourly: &HourlyParams,
    day: &HourlyDay,
    dz: f64,
    mean_c: f64,
    precip: f64,
    radiation: f64,
) -> HourlyFluxes {
    let mut f = HourlyFluxes::default();
    let w = &day.weather;
    let t = mean_c - params.lapse_rate * dz;
    let e_day = w.vapour_pressure_kpa.max(0.0) * saturation_vapour_pressure(t)
        / saturation_vapour_pressure(mean_c);
    let pressure = w.pressure_kpa * pressure_from_elevation(band.elevation_m)
        / pressure_from_elevation(band.elevation_m - dz);
    let ice_albedo = band.ice_albedo.unwrap_or(params.ice.albedo);
    let underlying = if band.firn && params.ice.firn_melt_ratio.is_some() {
        params.ice.firn_albedo
    } else {
        ice_albedo
    };
    (f.rain, f.snowfall) = params.snow.rain_and_snow(t, precip);
    band.snow.age_albedo(&params.snow.albedo, t, f.snowfall);
    let thin_mm = params.snow.albedo.thin_pack_mm.max(1e-6);

    // Sky of the day (Brutsaert 1975, clouds by the shortwave ratio; `snow.rs`).
    let cloud = day.cloud();
    let clear = (1.24 * (10.0 * e_day / (t + 273.15)).powf(1.0 / 7.0)).min(1.0);
    let sky = EMISSIVITY * (clear * (1.0 - cloud) + cloud) * SIGMA;

    let rho = pressure * 1000.0 / (R_DRY * (t + 273.15));
    let snow_exchange = Exchange::new(&hourly.snow, rho, w.wind_2m_ms, pressure);
    let ice_exchange = Exchange::new(&hourly.ice, rho, w.wind_2m_ms, pressure);
    let available = (band.ice_thickness_m * 1000.0 * ICE_DENSITY / WATER_DENSITY
        - band.ice_melt_year_mm)
        .max(0.0);
    let (rain, snowfall) = (f.rain / 24.0, f.snowfall / 24.0);
    let precipitation_heat = rain * C_WATER * t.max(0.0) + snowfall * C_ICE * t.min(0.0);
    let pack = &mut band.snow;
    let mut ts = t.min(0.0);
    // Below saturation over ice at the lowest temperature: no hour is saturated.
    let coldest = t + day.temperature_offset.iter().copied().fold(0.0, f64::min);
    let unsaturated = e_day <= over_ice(coldest.min(0.0)).0;
    for h in 0..24 {
        pack.swe += snowfall;
        pack.liquid += rain;
        let on_snow = pack.swe > 0.0;
        let t_h = t + day.temperature_offset[h];
        // Saturated at most (over ice below 0 C).
        let e = if unsaturated {
            e_day
        } else if t_h < 0.0 {
            e_day.min(over_ice(t_h).0)
        } else {
            e_day.min(saturation_vapour_pressure(t_h))
        };
        let tk = t_h + 273.15;
        let hour = Hour {
            t: t_h,
            e,
            longwave_in: sky * tk * tk * tk * tk,
        };
        let (x, conductance) = if on_snow {
            (&snow_exchange, CONDUCTANCE_SNOW)
        } else {
            (&ice_exchange, CONDUCTANCE_ICE)
        };
        let albedo = if on_snow && pack.swe > 30.0 * thin_mm {
            pack.albedo
        } else if on_snow {
            pack.albedo + (underlying - pack.albedo) * (-pack.swe / thin_mm).exp()
        } else {
            underlying
        };
        let gain =
            (1.0 - albedo) * w.solar_radiation_mj.max(0.0) * radiation * day.shortwave_share[h]
                / HOUR_MJ_PER_W
                + precipitation_heat / HOUR_MJ_PER_W;
        let capacity = C_ICE * (pack.swe + LAYER_MM);
        let t_store = -pack.cold_content / capacity;

        // Surface temperature: at most 0 C, else in equilibrium with the conduction into the store.
        let mut s = surface(x, &hour, 0.0);
        let melting = gain + s.longwave + s.sensible + s.latent + conductance * t_store >= 0.0;
        if melting {
            ts = 0.0;
        } else {
            for _ in 0..ITERATIONS {
                s = surface(x, &hour, ts);
                let q = gain + s.longwave + s.sensible + s.latent;
                ts = (ts - (q - conductance * (ts - t_store)) / (s.slope - conductance))
                    .clamp(-80.0, -1e-9);
            }
            s = surface(x, &hour, ts);
        }

        // Vapour: frost and sublimation on the solid, condensation and evaporation on the liquid. A pack
        // cannot lose more than it has; the energy of the missing part is not spent.
        let latent_heat = if melting {
            LATENT_VAPORISATION
        } else {
            LATENT_SUBLIMATION
        };
        let mut vapour = s.latent * HOUR_MJ_PER_W / latent_heat;
        if on_snow {
            vapour = vapour.max(-pack.swe);
        } else {
            vapour = vapour.max(-(available - f.ice_loss).max(0.0));
        }
        let latent = vapour * latent_heat;
        let mut e = (gain + s.longwave + s.sensible) * HOUR_MJ_PER_W + latent;
        // Liquid that arrives (rain, and condensate on a melting surface) brings its latent heat of fusion.
        f.energy_in += e + LATENT_FUSION * rain;
        f.vapour += vapour;
        f.surface_temperature += ts / 24.0;
        f.shortwave_w += (gain - precipitation_heat / HOUR_MJ_PER_W) / 24.0;
        f.longwave_w += s.longwave / 24.0;
        f.sensible_w += s.sensible / 24.0;
        f.latent_w += latent / HOUR_MJ_PER_W / 24.0;

        // The store first gets the conducted heat, then the surplus melts.
        if melting {
            let warm = (-conductance * t_store * HOUR_MJ_PER_W)
                .min(pack.cold_content)
                .min(e.max(0.0));
            pack.cold_content -= warm;
            e -= warm;
        } else {
            // All of the flux at `Ts < 0` goes to or comes from the store.
            pack.cold_content -= e;
            e = 0.0;
            if pack.cold_content < 0.0 {
                e = -pack.cold_content;
                pack.cold_content = 0.0;
            }
        }
        if e < 0.0 {
            // Rounding, or a limited vapour flux: the store takes it.
            pack.cold_content -= e;
            e = 0.0;
        }
        // Mass of the vapour. Evaporation from a melting snow surface takes liquid first.
        let mut ice_vapour = 0.0;
        if on_snow {
            if melting {
                pack.liquid += vapour;
                f.energy_in += LATENT_FUSION * vapour;
                if pack.liquid < 0.0 {
                    // The missing liquid is melted from the pack for it.
                    pack.swe += pack.liquid;
                    pack.cold_content -= LATENT_FUSION * pack.liquid;
                    pack.liquid = 0.0;
                }
            } else {
                pack.swe += vapour;
            }
        } else {
            ice_vapour = vapour;
        }
        // Melt of the snow, then of the ice below it.
        let melt = (e / LATENT_FUSION).min(pack.swe.max(0.0));
        pack.swe -= melt;
        pack.liquid += melt;
        f.snow_melt += melt;
        e -= melt * LATENT_FUSION;
        if pack.swe <= 1e-12 {
            pack.swe = 0.0;
            let left = (available - f.ice_loss).max(0.0);
            let ice_melt = (e / LATENT_FUSION).min(left);
            e -= ice_melt * LATENT_FUSION;
            // Without snow nothing holds the water: it runs off with the melt of the ice.
            let mut water = ice_melt + pack.liquid;
            pack.liquid = 0.0;
            let mut loss = ice_melt;
            if melting && ice_vapour != 0.0 {
                f.energy_in += LATENT_FUSION * ice_vapour;
                water += ice_vapour;
                if water < 0.0 {
                    loss -= water;
                    pack.cold_content -= LATENT_FUSION * water;
                    water = 0.0;
                }
            } else {
                // Frost on the ice and sublimation change the ice itself.
                loss -= ice_vapour;
            }
            f.ice_loss += loss;
            f.runoff += water;
        } else {
            // Refreezing in a cold store, then drainage above the holding capacity.
            let freeze = pack.liquid.min(pack.cold_content / LATENT_FUSION).max(0.0);
            pack.liquid -= freeze;
            pack.swe += freeze;
            pack.cold_content = (pack.cold_content - freeze * LATENT_FUSION).max(0.0);
            f.refreeze += freeze;
            let out = (pack.liquid - params.snow.holding * pack.swe).max(0.0);
            pack.liquid -= out;
            f.runoff += out;
        }
        // Energy without ice left to melt leaves the band.
        f.energy_in -= e;
    }
    band.ice_melt_year_mm += f.ice_loss;
    f
}

impl Glacier {
    /// One day of all bands with the hourly balance ([`step_band`]): the counterpart of
    /// [`Glacier::step_on_day`], without fluxes when [`GlacierParams::hourly`] is not set. `mean_c` and `precipitation_mm` are those of the model's forcing.
    pub fn step_hourly(
        &mut self,
        params: &GlacierParams,
        day: &HourlyDay,
        mean_c: f64,
        precipitation_mm: f64,
        reference_elevation_m: f64,
        day_of_year: u32,
    ) -> GlacierFluxes {
        let total = self.area_km2();
        let mut out = GlacierFluxes {
            area_km2: total,
            ..GlacierFluxes::default()
        };
        let Some(hourly) = params.hourly.as_ref().filter(|_| total > 0.0) else {
            return out;
        };
        for band in self.bands.iter_mut().filter(|b| b.area_km2 > 0.0) {
            let share = band.area_km2 / total;
            let dz = band.elevation_m - reference_elevation_m;
            let precip = precipitation_mm
                * (1.0 + params.precipitation_gradient * dz).max(0.0)
                * band.precipitation_factor_on(Some(day_of_year));
            let radiation = band.radiation_factor.as_ref().map_or(1.0, |r| {
                f64::from(r[(day_of_year.clamp(1, 365) - 1) as usize])
            });
            let f = step_band(band, params, hourly, day, dz, mean_c, precip, radiation);
            out.rain += share * f.rain;
            out.snowfall += share * f.snowfall;
            out.vapour += share * f.vapour;
            out.snow_melt += share * f.snow_melt;
            out.ice_melt += share * f.ice_loss;
            out.runoff += share * f.runoff;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::turbulent::Stability;

    fn hourly() -> HourlyParams {
        let t = |z0: f64| TurbulentParams {
            roughness_m: z0,
            scalar_ratio: 0.01,
            height_m: 2.0,
            stability: Stability::Richardson,
            wind_factor: 1.0,
        };
        HourlyParams {
            snow: t(0.002),
            ice: t(0.00224),
        }
    }

    fn weather(p: f64, t: f64, range: f64, e: f64, sun: f64, wind: f64) -> DailyWeather {
        DailyWeather {
            precipitation_mm: p,
            t_min_c: t - 0.5 * range,
            t_max_c: t + 0.5 * range,
            vapour_pressure_kpa: e,
            solar_radiation_mj: sun,
            wind_2m_ms: wind,
            pressure_kpa: 70.0,
        }
    }

    #[test]
    fn the_hours_keep_the_daily_values() {
        let w = weather(5.0, 3.0, 8.0, 0.5, 20.0, 3.0);
        let d = HourlyDay::new(&w, 47.0, 3000.0, 190);
        assert!(d.temperature_offset.iter().sum::<f64>().abs() < 1e-12);
        let max = d
            .temperature_offset
            .iter()
            .copied()
            .fold(f64::MIN, f64::max);
        assert!((3.9..4.0).contains(&max), "{max}");
        assert!((d.temperature_offset[13] - max).abs() < 1e-12);
        assert!((d.shortwave_share.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert_eq!(d.shortwave_share[1], 0.0);
        // Symmetric about noon, and the noon hour of midsummer near an eighth of the day.
        assert!((d.shortwave_share[11] - d.shortwave_share[12]).abs() < 1e-12);
        assert!((0.09..0.12).contains(&d.shortwave_share[12]));
        // Polar night: even, no division by zero.
        assert!((shortwave_shares(80.0, 355)[3] - 1.0 / 24.0).abs() < 1e-12);
    }

    /// Ten years of varied weather: water and energy close every day, stores stay in range.
    #[test]
    fn water_and_energy_close_every_day() {
        let params = GlacierParams::default();
        let h = hourly();
        for (elevation, start) in [(2500.0, 1.0), (3000.0, 1.0), (3400.0, 400.0)] {
            let mut b = GlacierBand::new(elevation, 1.0, 500.0);
            b.snow.swe = start;
            let mut melt_total = 0.0;
            for d in 0..3650_usize {
                let season = ((d % 365) as f64 / 365.0 * 2.0 * PI).cos();
                let x = ((d * 7919) % 1000) as f64 / 1000.0;
                let y = ((d * 104_729) % 1000) as f64 / 1000.0;
                let t = -2.0 - 8.0 * season + 8.0 * (x - 0.5);
                let w = weather(
                    if x > 0.6 { 20.0 * y } else { 0.0 },
                    t,
                    3.0 + 8.0 * y,
                    0.7 * saturation_vapour_pressure(t) * (0.5 + 0.6 * y),
                    (14.0 - 9.0 * season) * (0.3 + 0.8 * x),
                    6.0 * y,
                );
                let day = HourlyDay::new(&w, 47.0, 2800.0, (d % 365) as u32 + 1);
                let before = b.clone();
                let ice = |b: &GlacierBand| b.ice_melt_year_mm;
                let f = step_band(
                    &mut b,
                    &params,
                    &h,
                    &day,
                    elevation - 2800.0,
                    t,
                    w.precipitation_mm,
                    1.1,
                );
                let store = |b: &GlacierBand| b.snow.water() - ice(b);
                let mass = f.rain + f.snowfall + f.vapour - f.runoff - (store(&b) - store(&before));
                assert!(mass.abs() < 1e-9, "day {d}: mass {mass}");
                let energy = f.energy_in
                    - (b.snow.internal_energy() - before.snow.internal_energy())
                    - LATENT_FUSION * f.runoff;
                assert!(
                    energy.abs() < 1e-9,
                    "day {d} at {elevation}: energy {energy}, {f:?}"
                );
                assert!(b.snow.swe >= 0.0 && b.snow.liquid >= 0.0);
                assert!(b.snow.cold_content >= 0.0, "{}", b.snow.cold_content);
                assert!(f.runoff >= 0.0 && f.snow_melt >= 0.0);
                assert!((-60.0..=0.0).contains(&f.surface_temperature));
                melt_total += f.ice_loss;
            }
            if elevation < 2600.0 {
                assert!(melt_total > 1000.0, "{melt_total}");
            }
        }
    }

    /// Reference: Hock and Holmgren (2005) and Oerlemans and Klok (2002) describe melt by day with freezing at
    /// night. A day with a mean of 0 C, clear sky and a dry air melts in the sun and cools below 0 C at
    /// night, while the surface of a warm, humid, overcast day stays at 0 C.
    #[test]
    fn the_surface_freezes_at_night_and_melts_by_day() {
        let params = GlacierParams::default();
        let mut b = GlacierBand::new(3000.0, 1.0, 50.0);
        let clear = HourlyDay::new(&weather(0.0, 0.0, 10.0, 0.3, 30.0, 2.0), 47.0, 3000.0, 200);
        let f = step_band(&mut b, &params, &hourly(), &clear, 0.0, 0.0, 0.0, 1.0);
        assert!(f.ice_loss > 15.0 && f.surface_temperature < -0.5, "{f:?}");
        assert!(f.vapour < 0.0 && f.longwave_w < -50.0);
        let mut b = GlacierBand::new(3000.0, 1.0, 50.0);
        let warm = HourlyDay::new(&weather(0.0, 8.0, 4.0, 1.0, 12.0, 4.0), 47.0, 3000.0, 200);
        let f = step_band(&mut b, &params, &hourly(), &warm, 0.0, 8.0, 0.0, 1.0);
        assert!(f.surface_temperature.abs() < 1e-9, "{f:?}");
        assert!(f.sensible_w > 0.0 && f.latent_w > 0.0 && f.vapour > 0.0);
    }

    /// A surface at 0 C has the fluxes of the melting-surface formula of the daily models.
    #[test]
    fn the_fluxes_at_the_melting_point_are_those_of_the_daily_formula() {
        let p = hourly().ice;
        let (t, e, wind, pressure) = (5.0, 0.75, 3.0, 70.0);
        let daily = crate::turbulent::melting_surface(&p, t, e, wind, pressure);
        let rho = pressure * 1000.0 / (R_DRY * (t + 273.15));
        let s = surface(
            &Exchange::new(&p, rho, wind, pressure),
            &Hour {
                t,
                e,
                longwave_in: 0.0,
            },
            0.0,
        );
        assert!((s.sensible - daily.sensible_w).abs() < 1e-9 * daily.sensible_w);
        // Latent heat of vaporisation 2.500 here, 2.514 MJ kg-1 there.
        assert!((s.latent / daily.latent_w - 1.0).abs() < 0.006);
    }
}
