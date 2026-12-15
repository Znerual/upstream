//! Snowpack with radiation-aware melt: an alternative to the degree-day routine of
//! [`crate::land`].
//!
//! One [`Snowpack`] holds solid snow, liquid water, cold content and an albedo state. A
//! daily [`Snowpack::step`] takes a [`SnowParams`] with one of four melt models
//! ([`MeltModel`]):
//!
//! 1. [`MeltModel::DegreeDay`]: classic temperature index, `M = DDF (T - Tm)`. It reproduces
//!    the land-column routine, plus liquid water holding and refreezing.
//! 2. [`MeltModel::Hock`]: Hock (1999, Journal of Glaciology 45(149), 101-111, eq. 2, "model
//!    2"; eq. 5 is the variant that also scales by measured global radiation):
//!    `M = (MF + RF I) T` for `T > Tm`, where `I` is potential clear-sky shortwave radiation.
//!    Hock's own hourly Storglaciaren values (table 1, read from the PDF text layer) are
//!    MF = 1.8 mm d-1 K-1 and RF = 0.0008 (ice) and 0.0006 (snow) m2 W-1 mm h-1 K-1.
//!    Original `I` is potential direct radiation; here the clear-sky global radiation `Rso`
//!    of FAO-56 (eq. 37) stands in for it.
//! 3. [`MeltModel::Pellicciotti`]: Pellicciotti et al. (2005, Journal of Glaciology 51(175),
//!    573-587, eq. 3): `M = TF T + SRF (1 - alpha) G` for `T > TT`, else 0. Their model D
//!    (additive form) was the best of the temperature-index variants they tested.
//! 4. [`MeltModel::EnergyBalance`]: a single-layer energy balance of the pack with cold
//!    content and liquid water, in the spirit of the Utah Energy Balance model (Tarboton and
//!    Luce 1996, Utah Water Research Laboratory Research Report) and of Walter et al. (2005,
//!    Journal of Hydrology 300, 65-75, "Process-based snowmelt modeling: does it require more
//!    input data than temperature-index modeling?"). The simplifications listed below are mine.
//!
//! # Common parts
//!
//! - Rain/snow partition: linear between `t_snow` and `t_rain` (as in [`crate::land`]).
//! - Albedo: exponential decay towards an aged value with e-folding time `tau`, reset
//!   towards a fresh-snow value by snowfall, and blending towards the underlying surface
//!   albedo for thin packs, after Oerlemans and Knap (1998, Journal of Glaciology 44(147),
//!   231-238, eqs. 4 and 5 and table 2; their `alpha_firn` 0.53, `alpha_frsnow` 0.75, `t*` 21.9 d,
//!   `d*` 3.2 cm). Here the reset is proportional to the snowfall and the thin-pack depth is
//!   in mm of water equivalent; both are my adaptations.
//! - Liquid water: melt water stays in the pack up to a fraction `holding` of the solid
//!   water equivalent (Tarboton and Luce 1996 use 0.05 to 0.1), the rest drains. Temperature-
//!   index models refreeze liquid at `T < Tm` with a refreeze factor (HBV: `CFR` = 0.05 of
//!   the degree-day factor; Bergstrom 1992).
//!
//! # Energy balance, daily step (MJ m-2 day-1, W m-2 x 0.0864)
//!
//! - Shortwave: `(1 - alpha) Rs`, with `Rs` the radiation on the surface; for a slope pass
//!   a radiation already corrected for slope and aspect (see [`SnowInput::shortwave_mj`]).
//! - Longwave in: `eps_sky sigma Ta^4` with the clear-sky emissivity of Brutsaert (1975,
//!   Water Resources Research 11(5), 742-744) `1.24 (e/Ta)^(1/7)` (`e` in hPa, `Ta` in K),
//!   blended to 1 with a cloud fraction from `Rs / Rso` via the FAO-56 cloudiness term
//!   `1.35 Rs/Rso - 0.35` (Allen et al. 1998, eq. 39). Longwave out: `0.98 sigma Ts^4`.
//! - Surface temperature: `Ts = min(Ta, 0)`. The Utah model solves `Ts` iteratively on the
//!   sub-daily scale; with a daily step this closure is the main simplification. Pack
//!   temperature is limited to `min(Ta, 0)` from below: energy beyond this is lost to the
//!   surface adjustment and reported as `energy_dissipated`.
//! - Sensible heat: `H = rho_a c_p (Ta - Ts) / r_a`, neutral bulk transfer with
//!   `r_a = ln(z / z0)^2 / (k^2 u)`, von Karman `k` = 0.41 (e.g. Brutsaert 1982;
//!   Oke 1987, Boundary Layer Climates). No stability correction.
//! - Latent heat: `LE = lambda_s rho_a 0.622 (e_a - e_s(Ts)) / (P r_a)`, with `e_s` over ice
//!   (Magnus form, Alduchov and Eskridge 1996, J. Appl. Meteorol. 35, 601-609) and the
//!   latent heat of sublimation. Negative values sublimate mass from the solid pack.
//! - Precipitation heat: rain adds `Lf + c_w T`, snow adds `c_i min(T, 0)` per kg.
//! - Pack energy: first refreeze liquid (negative energy), then cold content; positive
//!   energy first warms the pack to 0 C, then melts. Melt water enters the liquid store.
//!
//! # Units
//!
//! Water in mm water equivalent (mm w.e., = kg m-2), energy in MJ m-2 per day, radiation in
//! MJ m-2 day-1, temperature in degrees C, wind in m s-1, pressure in kPa.
//!
//! Mass closes exactly: `P + vapour = outflow + d(swe + liquid)` ([`SnowFluxes::vapour`] is
//! condensation minus sublimation). The energy-balance model closes
//! `energy_in - energy_dissipated = d(U) + Lf outflow` with `U = Lf liquid - cold`.

use crate::climate::DailyWeather;
use crate::pet::{extraterrestrial_radiation, pressure_from_elevation, saturation_vapour_pressure};

/// Latent heat of fusion, MJ kg-1.
pub const LATENT_FUSION: f64 = 0.334;
/// Latent heat of sublimation, MJ kg-1.
const LATENT_SUBLIMATION: f64 = 2.83;
/// Specific heat of ice, MJ kg-1 K-1.
const C_ICE: f64 = 2.1e-3;
/// Specific heat of liquid water, MJ kg-1 K-1.
const C_WATER: f64 = 4.18e-3;
/// Stefan-Boltzmann constant, W m-2 K-4.
const SIGMA: f64 = 5.670_374e-8;
/// Conversion from W m-2 to MJ m-2 day-1.
const W_TO_MJ_DAY: f64 = 0.0864;
/// Surface emissivity of snow (Oke 1987).
const EMISSIVITY: f64 = 0.98;
/// Specific heat of air at constant pressure, J kg-1 K-1.
const CP_AIR: f64 = 1005.0;
/// Gas constant of dry air, J kg-1 K-1.
const R_DRY: f64 = 287.05;
/// Minimum wind speed for the bulk transfer, m s-1.
const MIN_WIND: f64 = 0.5;

/// Melt model of the snowpack. Temperature factors are per day.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum MeltModel {
    /// `M = factor (T - t_melt)`, mm per degree C per day.
    DegreeDay { factor: f64, t_melt: f64 },
    /// Hock (1999) eq. 2, `M = (melt_factor + radiation_factor I) (T - 0)` for `T > t_melt`.
    /// `melt_factor` in mm K-1 day-1, `radiation_factor` in mm K-1 day-1 per W m-2 of
    /// clear-sky radiation `I`.
    Hock {
        melt_factor: f64,
        radiation_factor: f64,
        t_melt: f64,
    },
    /// Pellicciotti et al. (2005) eq. 3. `temp_factor` in mm K-1 day-1, `shortwave_factor`
    /// in mm per MJ m-2 of absorbed shortwave, `t_threshold` in degrees C.
    Pellicciotti {
        temp_factor: f64,
        shortwave_factor: f64,
        t_threshold: f64,
    },
    /// Single-layer energy balance (see module documentation).
    EnergyBalance,
}

impl MeltModel {
    /// Pellicciotti et al. (2005) model D constants as published for hourly data on Haut
    /// Glacier d'Arolla (table 2, verified in the paper: `TF` = 0.05 mm h-1 K-1, `SRF` =
    /// 0.0094 m2 mm W-1 h-1; text: `TT` = 1 C), converted to daily units (x 24 for TF; x 24 x 11.574 for SRF per MJ m-2
    /// day-1). Applying hourly-calibrated factors to daily means underestimates melt on
    /// days with a strong diurnal cycle; recalibrate for daily use.
    pub fn pellicciotti_published() -> Self {
        MeltModel::Pellicciotti {
            temp_factor: 0.05 * 24.0,
            shortwave_factor: 0.0094 * 24.0 / W_TO_MJ_DAY,
            t_threshold: 1.0,
        }
    }

    /// Hock (1999) form with the snow constants of Pellicciotti et al. (2005) table 2, model B
    /// (`MF` = 0.082 mm h-1 K-1, `RF_snow` = 0.00052 m2 mm W-1 h-1 K-1, `RF_ice` = 0.00106;
    /// verified in the paper), daily units.
    pub fn hock_published_snow() -> Self {
        MeltModel::Hock {
            melt_factor: 0.082 * 24.0,
            radiation_factor: 0.00052 * 24.0,
            t_melt: 0.0,
        }
    }
}

/// Parameters of the albedo scheme (Oerlemans and Knap 1998, adapted).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AlbedoParams {
    /// Albedo of fresh snow, dimensionless. Oerlemans and Knap: 0.75.
    pub fresh: f64,
    /// Albedo of old snow/firn, dimensionless. Oerlemans and Knap: 0.53.
    pub aged: f64,
    /// E-folding time of the decay, days. Oerlemans and Knap: 21.9.
    pub decay_days: f64,
    /// Snowfall that fully resets the albedo to `fresh`, mm w.e.
    pub reset_mm: f64,
    /// Depth scale of the blending with the underlying surface, mm w.e. (3 cm of
    /// snow at about 300 kg m-3 is 9 mm).
    pub thin_pack_mm: f64,
    /// Albedo-dependent degree-day melt: `Some(alpha_ref)` multiplies the degree-day factor of
    /// [`MeltModel::DegreeDay`] by the absorbed shortwave share relative to the reference,
    /// `(1 - alpha) / (1 - alpha_ref)`, with `alpha` the surface albedo of the day (aging,
    /// snowfall reset, thin-pack blending). Fresh snow then melts slower than old snow, and the
    /// decay after snowfall (Oerlemans and Knap 1998) acts on the melt. `None` (default) keeps the
    /// constant factor. The refreezing factor stays unscaled.
    pub degree_day_reference: Option<f64>,
    /// Aging by accumulated temperature instead of time: `Some((p1, p2))` sets the snow albedo
    /// to `p1 - p2 log10(T_acc)` (Brock et al. 2000, Journal of Glaciology 46(155), 675-688,
    /// eq. 2, deep snow: 0.713 and 0.112), with `T_acc` the sum of positive temperatures since
    /// the last snowfall (degree days, at least 1), limited to 0.85 (their upper limit) and to
    /// `aged` from below. Brock et al. sum daily maximum temperatures; the daily forcing here has
    /// the daily mean only, which ages the snow more slowly. Snowfall resets `T_acc` in
    /// proportion to `reset_mm`. `None` (default): exponential decay in time.
    pub brock: Option<(f64, f64)>,
}

impl Default for AlbedoParams {
    fn default() -> Self {
        Self {
            fresh: 0.75,
            aged: 0.53,
            decay_days: 21.9,
            reset_mm: 3.0,
            thin_pack_mm: 9.0,
            degree_day_reference: None,
            brock: None,
        }
    }
}

/// Parameters of the energy-balance model.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EnergyParams {
    /// Aerodynamic roughness length of snow, m (order of millimetres).
    pub roughness_m: f64,
    /// Height of the wind and temperature input, m (the FAO-56 2 m wind).
    pub measurement_height_m: f64,
}

impl Default for EnergyParams {
    fn default() -> Self {
        Self {
            roughness_m: 0.002,
            measurement_height_m: 2.0,
        }
    }
}

/// Parameters of one snowpack.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SnowParams {
    pub melt: MeltModel,
    /// Air temperature above which all precipitation is rain, degrees C.
    pub t_rain: f64,
    /// Air temperature below which all precipitation is snow, degrees C.
    pub t_snow: f64,
    /// Liquid water holding capacity as a fraction of the solid water equivalent.
    pub holding: f64,
    /// Refreezing factor of temperature-index models, fraction of the melt factor.
    pub refreeze_factor: f64,
    /// Factor on rainfall (gauge undercatch), applied inside the pack step after the
    /// rain/snow partition, dimensionless. 1 for precipitation that is already corrected.
    pub rain_correction: f64,
    /// Factor on snowfall (gauge undercatch), applied like `rain_correction`.
    pub snow_correction: f64,
    pub albedo: AlbedoParams,
    pub energy: EnergyParams,
    /// Turbulent heat flux of a melting surface added to the melt of the temperature-index
    /// models ([`crate::turbulent`], the radiation glacier model); `None` (default) leaves the
    /// models as published.
    pub turbulent: Option<crate::turbulent::TurbulentParams>,
}

impl SnowParams {
    /// Corrected rain and snowfall (mm) of a day with mean temperature `t`.
    pub(crate) fn rain_and_snow(&self, t: f64, precip: f64) -> (f64, f64) {
        let rain_fraction = if t >= self.t_rain {
            1.0
        } else if t <= self.t_snow {
            0.0
        } else {
            (t - self.t_snow) / (self.t_rain - self.t_snow)
        };
        (
            precip * rain_fraction * self.rain_correction,
            precip * (1.0 - rain_fraction) * self.snow_correction,
        )
    }
}

impl Default for SnowParams {
    /// Degree-day melt with the land-column defaults and the Pellicciotti-compatible
    /// albedo scheme. Placeholders until calibrated.
    fn default() -> Self {
        Self {
            melt: MeltModel::DegreeDay {
                factor: 2.5,
                t_melt: 0.0,
            },
            t_rain: 2.0,
            t_snow: -1.0,
            holding: 0.05,
            refreeze_factor: 0.05,
            rain_correction: 1.0,
            snow_correction: 1.0,
            albedo: AlbedoParams::default(),
            energy: EnergyParams::default(),
            turbulent: None,
        }
    }
}

/// Daily forcing of one snowpack. Precipitation is the measured amount; the correction
/// factors of [`SnowParams`] are applied after the rain/snow partition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnowInput {
    /// Precipitation, mm per day.
    pub precipitation_mm: f64,
    /// Mean air temperature, degrees C.
    pub temperature_c: f64,
    /// Shortwave radiation on the surface, MJ m-2 day-1.
    pub shortwave_mj: f64,
    /// Clear-sky shortwave radiation on the same surface, MJ m-2 day-1.
    pub clear_sky_mj: f64,
    /// Actual vapour pressure, kPa.
    pub vapour_pressure_kpa: f64,
    /// Wind speed at the measurement height, m s-1.
    pub wind_ms: f64,
    /// Air pressure, kPa.
    pub pressure_kpa: f64,
    /// Albedo of the surface below the snow (ground or ice), dimensionless.
    pub underlying_albedo: f64,
}

impl SnowInput {
    /// Builds the input from ERA5-Land daily weather.
    ///
    /// `elevation_m` sets the FAO-56 clear-sky radiation (eq. 37), `latitude_deg` and
    /// `day_of_year` the extraterrestrial radiation (eq. 21). `terrain_factor` scales the
    /// shortwave and the clear-sky radiation for slope and aspect; it is the ratio of the
    /// clear-sky direct radiation on the sloping surface to that on the horizontal, from
    /// the terrain module (1.0 for flat ground). Mean temperature is the mean of the
    /// daily minimum and maximum.
    pub fn from_weather(
        w: &DailyWeather,
        latitude_deg: f64,
        day_of_year: u32,
        elevation_m: f64,
        terrain_factor: f64,
        underlying_albedo: f64,
    ) -> Self {
        let ra = extraterrestrial_radiation(latitude_deg, day_of_year);
        let rso = (0.75 + 2e-5 * elevation_m) * ra;
        Self {
            precipitation_mm: w.precipitation_mm.max(0.0),
            temperature_c: 0.5 * (w.t_min_c + w.t_max_c),
            shortwave_mj: w.solar_radiation_mj.max(0.0) * terrain_factor,
            clear_sky_mj: rso * terrain_factor,
            vapour_pressure_kpa: w.vapour_pressure_kpa,
            wind_ms: w.wind_2m_ms,
            pressure_kpa: if w.pressure_kpa > 0.0 {
                w.pressure_kpa
            } else {
                pressure_from_elevation(elevation_m)
            },
            underlying_albedo,
        }
    }
}

/// Fluxes of one day, mm w.e. per day unless stated otherwise.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnowFluxes {
    pub rain: f64,
    pub snowfall: f64,
    /// Snow turned to liquid.
    pub melt: f64,
    /// Liquid turned to snow.
    pub refreeze: f64,
    /// Condensation (positive) minus sublimation (negative) at the pack surface.
    pub vapour: f64,
    /// Liquid water leaving the pack (rain that passed through plus drained melt).
    pub outflow: f64,
    /// Albedo used on this day, dimensionless.
    pub albedo: f64,
    /// Potential melt of the temperature-index or energy-balance model, mm per day.
    pub melt_potential: f64,
    /// Share of the day's melt demand that found no snow left, 0 to 1; nonzero only when
    /// the pack is gone at the end of the day. A glacier uses it to melt ice.
    pub unmet_fraction: f64,
    /// Energy balance only, MJ m-2 per day: total energy supplied to the pack.
    pub energy_in: f64,
    /// Energy balance only, MJ m-2 per day: energy lost to surface adjustment, to bare ground
    /// or beyond the last snow.
    pub energy_dissipated: f64,
    /// Energy balance only, W m-2: sensible, latent, net shortwave and net longwave.
    pub sensible_w: f64,
    pub latent_w: f64,
    pub shortwave_w: f64,
    pub longwave_w: f64,
}

/// A snowpack: solid and liquid water, cold content and albedo state.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Snowpack {
    /// Solid snow water equivalent, mm.
    pub swe: f64,
    /// Liquid water held in the pack, mm.
    pub liquid: f64,
    /// Cold content (energy needed to warm the pack to 0 C), MJ m-2, never negative.
    pub cold_content: f64,
    /// Albedo of the snow surface before the thin-pack blending, dimensionless.
    pub albedo: f64,
    /// Accumulated positive air temperature since the last snowfall, degree days (state of the
    /// Brock et al. 2000 aging, [`AlbedoParams::brock`]).
    pub t_acc: f64,
}

impl Default for Snowpack {
    fn default() -> Self {
        Self {
            swe: 0.0,
            liquid: 0.0,
            cold_content: 0.0,
            albedo: AlbedoParams::default().fresh,
            t_acc: 0.0,
        }
    }
}

/// Saturation vapour pressure over ice, kPa (Magnus form of Alduchov and Eskridge 1996).
fn saturation_vapour_pressure_ice(t_c: f64) -> f64 {
    0.61094 * (21.875 * t_c / (t_c + 265.5)).exp()
}

impl Snowpack {
    /// Total water in the pack, mm.
    pub fn water(&self) -> f64 {
        self.swe + self.liquid
    }

    /// Internal energy relative to ice at 0 C, MJ m-2: `Lf liquid - cold content`.
    pub fn internal_energy(&self) -> f64 {
        LATENT_FUSION * self.liquid - self.cold_content
    }

    /// Ages the albedo by one day at mean temperature `t`, then resets it by the snowfall of the day
    /// (fresh snow on a bare surface starts fresh). Call it before the snowfall joins the pack.
    pub(crate) fn age_albedo(&mut self, a: &AlbedoParams, t: f64, snowfall: f64) {
        let reset = (snowfall / a.reset_mm.max(1e-6)).min(1.0);
        if let Some((p1, p2)) = a.brock {
            if self.swe <= 0.0 && self.liquid <= 0.0 {
                self.t_acc = 0.0;
            } else {
                self.t_acc += t.max(0.0);
            }
            self.t_acc *= 1.0 - reset;
            self.albedo = (p1 - p2 * self.t_acc.max(1.0).log10()).clamp(a.aged, 0.85);
        } else {
            if self.swe <= 0.0 && self.liquid <= 0.0 {
                self.albedo = a.fresh;
            } else {
                self.albedo =
                    a.aged + (self.albedo - a.aged) * (-1.0 / a.decay_days.max(1e-6)).exp();
            }
            self.albedo += (a.fresh - self.albedo) * reset;
        }
    }

    /// Advances the pack by one day.
    pub fn step(&mut self, p: &SnowParams, input: &SnowInput) -> SnowFluxes {
        let mut f = SnowFluxes::default();
        let t = input.temperature_c;
        let precip = input.precipitation_mm.max(0.0);
        (f.rain, f.snowfall) = p.rain_and_snow(t, precip);
        self.age_albedo(&p.albedo, t, f.snowfall);
        self.swe += f.snowfall;
        self.liquid += f.rain;
        let thin = (-self.swe / p.albedo.thin_pack_mm.max(1e-6)).exp();
        f.albedo = self.albedo + (input.underlying_albedo - self.albedo) * thin;

        match &p.melt {
            MeltModel::EnergyBalance => self.energy_balance(p, input, &mut f),
            model => self.temperature_index(model, p, input, &mut f),
        }

        // Drainage of liquid above the holding capacity.
        let capacity = p.holding * self.swe;
        f.outflow = (self.liquid - capacity).max(0.0);
        self.liquid -= f.outflow;
        if self.swe <= 1e-12 && self.liquid <= 1e-12 {
            self.swe = 0.0;
            self.liquid = 0.0;
            // Cold content of a vanished pack returns to the surroundings.
            f.energy_dissipated -= self.cold_content;
            self.cold_content = 0.0;
        }
        if self.swe > 0.0 {
            f.unmet_fraction = 0.0;
        }
        f
    }

    /// Temperature-index melt with liquid retention and refreezing.
    fn temperature_index(
        &mut self,
        model: &MeltModel,
        p: &SnowParams,
        input: &SnowInput,
        f: &mut SnowFluxes,
    ) {
        let t = input.temperature_c;
        let (potential, factor, t_melt) = match *model {
            MeltModel::DegreeDay { factor, t_melt } => {
                let scale = p
                    .albedo
                    .degree_day_reference
                    .map_or(1.0, |r| (1.0 - f.albedo) / (1.0 - r));
                (factor * scale * (t - t_melt).max(0.0), factor, t_melt)
            }
            MeltModel::Hock {
                melt_factor,
                radiation_factor,
                t_melt,
            } => {
                let i_w = input.clear_sky_mj / W_TO_MJ_DAY;
                let m = if t > t_melt {
                    (melt_factor + radiation_factor * i_w) * t
                } else {
                    0.0
                };
                (m, melt_factor, t_melt)
            }
            MeltModel::Pellicciotti {
                temp_factor,
                shortwave_factor,
                t_threshold,
            } => {
                let m = if t > t_threshold {
                    temp_factor * t + shortwave_factor * (1.0 - f.albedo) * input.shortwave_mj
                } else {
                    0.0
                };
                (m, temp_factor, t_threshold)
            }
            MeltModel::EnergyBalance => unreachable!("handled by the caller"),
        };
        let mut potential = potential;
        if let Some(tp) = &p.turbulent {
            // Turbulent heat of the melting surface (`crate::turbulent`): its energy adds to the
            // melt, its vapour (condensation or evaporation of melt water) to the pack's water.
            let tf = crate::turbulent::melting_surface(
                tp,
                t,
                input.vapour_pressure_kpa,
                input.wind_ms,
                input.pressure_kpa,
            );
            f.sensible_w = tf.sensible_w;
            f.latent_w = tf.latent_w;
            let melt_energy = LATENT_FUSION * potential + tf.energy_mj();
            f.energy_in = melt_energy;
            potential = melt_energy.max(0.0) / LATENT_FUSION;
            if self.swe > 0.0 {
                let vapour = if tf.vapour_mm >= 0.0 {
                    self.liquid += tf.vapour_mm;
                    tf.vapour_mm
                } else {
                    let from_liquid = self.liquid.min(-tf.vapour_mm);
                    let from_snow = self.swe.min(-tf.vapour_mm - from_liquid);
                    self.liquid -= from_liquid;
                    self.swe -= from_snow;
                    -(from_liquid + from_snow)
                };
                f.vapour = vapour;
            }
        }
        f.melt_potential = potential;
        f.melt = potential.min(self.swe);
        self.swe -= f.melt;
        self.liquid += f.melt;
        if t < t_melt {
            f.refreeze = (p.refreeze_factor * factor * (t_melt - t)).min(self.liquid);
            self.liquid -= f.refreeze;
            self.swe += f.refreeze;
        }
        if potential > 0.0 && self.swe <= 0.0 {
            f.unmet_fraction = (1.0 - f.melt / potential).clamp(0.0, 1.0);
        }
        if p.turbulent.is_some() {
            // Energy not used by this pack: negative melt energy and the share beyond the snow.
            f.energy_dissipated = f.energy_in - LATENT_FUSION * f.melt;
        }
    }

    /// Energy balance of the pack; fills `f`.
    fn energy_balance(&mut self, p: &SnowParams, input: &SnowInput, f: &mut SnowFluxes) {
        let t = input.temperature_c;
        // Energy available to warm, melt or refreeze: heat of rain above 0 C and the (negative)
        // heat of cold snow. The latent heat of the rain itself (liquid versus the ice reference)
        // is only booked in `energy_in` for the closure.
        let mut e = f.rain * C_WATER * t.max(0.0) + f.snowfall * C_ICE * t.min(0.0);
        f.energy_in = e + f.rain * LATENT_FUSION;

        if self.swe <= 0.0 {
            // Bare surface: rain passes through; its heat above 0 C goes to the ground.
            f.energy_dissipated = C_WATER * f.rain * t.max(0.0);
            f.unmet_fraction = 1.0; // the whole melt demand finds no snow
            return;
        }

        // Surface fluxes, W m-2.
        let tk = t + 273.15;
        let ts = t.min(0.0);
        let tsk = ts + 273.15;
        let rso = input.clear_sky_mj;
        let cloud = if rso > 0.5 {
            (1.0 - (1.35 * (input.shortwave_mj / rso).min(1.0) - 0.35)).clamp(0.0, 1.0)
        } else {
            0.5
        };
        let e_hpa = 10.0 * input.vapour_pressure_kpa.max(0.0);
        let eps_clear = (1.24 * (e_hpa / tk).powf(1.0 / 7.0)).min(1.0);
        let eps_sky = eps_clear * (1.0 - cloud) + cloud;
        let sw = (1.0 - f.albedo) * input.shortwave_mj / W_TO_MJ_DAY;
        let lw = EMISSIVITY * eps_sky * SIGMA * tk.powi(4) - EMISSIVITY * SIGMA * tsk.powi(4);

        let pressure_pa = input.pressure_kpa * 1000.0;
        let rho_air = pressure_pa / (R_DRY * tk);
        let u = input.wind_ms.max(MIN_WIND);
        let ln = (p.energy.measurement_height_m / p.energy.roughness_m).ln();
        let r_a = ln * ln / (0.41 * 0.41 * u); // s m-1
        let sensible = rho_air * CP_AIR * (t - ts) / r_a;
        let es = saturation_vapour_pressure_ice(ts);
        let latent_w =
            LATENT_SUBLIMATION * 1e6 * rho_air * 0.622 * (input.vapour_pressure_kpa - es)
                / (input.pressure_kpa * r_a);
        let mut vapour = latent_w * W_TO_MJ_DAY / LATENT_SUBLIMATION;
        if vapour < -self.swe {
            vapour = -self.swe; // cannot sublimate more than the solid pack
        }
        f.vapour = vapour;
        self.swe += vapour;
        let latent_mj = vapour * LATENT_SUBLIMATION;
        f.sensible_w = sensible;
        f.latent_w = latent_mj / W_TO_MJ_DAY;
        f.shortwave_w = sw;
        f.longwave_w = lw;

        let surface = (sw + lw + sensible) * W_TO_MJ_DAY + latent_mj;
        e += surface;
        f.energy_in += surface;
        f.melt_potential = (e.max(0.0) / LATENT_FUSION).max(0.0);
        let e_positive = e.max(0.0);

        if e < 0.0 {
            let freeze = self.liquid.min(-e / LATENT_FUSION);
            self.liquid -= freeze;
            self.swe += freeze;
            f.refreeze = freeze;
            e += freeze * LATENT_FUSION;
            self.cold_content = (self.cold_content - e).max(0.0); // e <= 0 adds cold content
            e = 0.0;
        } else {
            let warm = self.cold_content.min(e);
            self.cold_content -= warm;
            e -= warm;
            let melt = self.swe.min(e / LATENT_FUSION);
            f.melt = melt;
            self.swe -= melt;
            self.liquid += melt;
            e -= melt * LATENT_FUSION;
            if self.swe <= 0.0 && e_positive > 0.0 {
                f.unmet_fraction = (e / e_positive).clamp(0.0, 1.0);
            }
        }
        // Energy that cannot be used: surplus after the pack is gone.
        f.energy_dissipated += e;
        // The pack cannot be colder than the air.
        let limit = C_ICE * self.swe * (-t).max(0.0);
        if self.cold_content > limit {
            f.energy_dissipated -= self.cold_content - limit; // negative: energy gained from below
            self.cold_content = limit;
        }
    }
}

/// Clear-sky potential radiation helper: FAO-56 `Rso` (eq. 37) in MJ m-2 day-1.
pub fn clear_sky_radiation(latitude_deg: f64, day_of_year: u32, elevation_m: f64) -> f64 {
    (0.75 + 2e-5 * elevation_m) * extraterrestrial_radiation(latitude_deg, day_of_year)
}

/// Saturation vapour pressure over water re-exported for callers that scale humidity
/// with temperature at constant relative humidity.
pub fn relative_humidity_scaled_vapour_pressure(e_kpa: f64, t_from_c: f64, t_to_c: f64) -> f64 {
    let es_from = saturation_vapour_pressure(t_from_c);
    if es_from <= 0.0 {
        return e_kpa;
    }
    e_kpa * saturation_vapour_pressure(t_to_c) / es_from
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(precip: f64, t: f64, sw: f64) -> SnowInput {
        SnowInput {
            precipitation_mm: precip,
            temperature_c: t,
            shortwave_mj: sw,
            clear_sky_mj: 25.0,
            vapour_pressure_kpa: 0.5,
            wind_ms: 2.0,
            pressure_kpa: 80.0,
            underlying_albedo: 0.2,
        }
    }

    #[test]
    fn corrections_apply_after_the_partition() {
        let p = SnowParams {
            rain_correction: 1.1,
            snow_correction: 1.4,
            ..SnowParams::default()
        };
        // Half rain, half snow at the middle of the transition band.
        let t = 0.5 * (p.t_rain + p.t_snow);
        let mut pack = Snowpack::default();
        let f = pack.step(&p, &input(10.0, t, 0.0));
        assert!((f.rain - 5.0 * 1.1).abs() < 1e-12, "rain {}", f.rain);
        assert!(
            (f.snowfall - 5.0 * 1.4).abs() < 1e-12,
            "snow {}",
            f.snowfall
        );
    }

    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    fn random_input(rng: &mut Lcg, day: usize) -> SnowInput {
        let season = (day as f64 / 365.0 * std::f64::consts::TAU).cos();
        let t = 2.0 - 12.0 * season + 8.0 * (rng.next() - 0.5);
        let sw = (14.0 - 12.0 * season).max(1.0) * (0.3 + 0.7 * rng.next());
        SnowInput {
            precipitation_mm: if rng.next() < 0.4 {
                30.0 * rng.next().powi(2)
            } else {
                0.0
            },
            temperature_c: t,
            shortwave_mj: sw,
            clear_sky_mj: (16.0 - 13.0 * season).max(1.0),
            vapour_pressure_kpa: 0.3 + 0.4 * rng.next(),
            wind_ms: 0.5 + 6.0 * rng.next(),
            pressure_kpa: 80.0,
            underlying_albedo: 0.2,
        }
    }

    fn all_models() -> Vec<MeltModel> {
        vec![
            MeltModel::DegreeDay {
                factor: 3.0,
                t_melt: 0.0,
            },
            MeltModel::hock_published_snow(),
            MeltModel::pellicciotti_published(),
            MeltModel::EnergyBalance,
        ]
    }

    #[test]
    fn mass_closes_and_stores_stay_non_negative() {
        for model in all_models() {
            let p = SnowParams {
                melt: model.clone(),
                ..SnowParams::default()
            };
            let mut pack = Snowpack::default();
            let mut rng = Lcg(11);
            let (mut input_sum, mut out) = (0.0, 0.0);
            for day in 0..3650 {
                let i = random_input(&mut rng, day);
                let f = pack.step(&p, &i);
                input_sum += f.rain + f.snowfall + f.vapour;
                out += f.outflow;
                assert!(pack.swe >= 0.0 && pack.liquid >= 0.0 && pack.cold_content >= 0.0);
                assert!(f.outflow >= 0.0 && f.melt >= 0.0);
            }
            let err = input_sum - out - pack.water();
            assert!(err.abs() < 1e-6, "{model:?}: mass error {err}");
        }
    }

    #[test]
    fn energy_balance_closes() {
        let p = SnowParams {
            melt: MeltModel::EnergyBalance,
            ..SnowParams::default()
        };
        let mut pack = Snowpack::default();
        let mut rng = Lcg(5);
        for day in 0..3650 {
            let i = random_input(&mut rng, day);
            let u0 = pack.internal_energy();
            let f = pack.step(&p, &i);
            let lhs = f.energy_in - f.energy_dissipated;
            let rhs = pack.internal_energy() - u0 + LATENT_FUSION * f.outflow;
            assert!((lhs - rhs).abs() < 1e-8, "day {day}: {lhs} vs {rhs}");
        }
    }

    #[test]
    fn pellicciotti_matches_published_hourly_example() {
        // Hourly eq. 3 with the published constants: T = 5 C, G = 500 W m-2, albedo 0.4:
        // M = 0.05 * 5 + 0.0094 * (1 - 0.4) * 500 = 3.07 mm per hour. A day with these
        // conditions in every hour gives 24 x 3.07 mm.
        let p = SnowParams {
            melt: MeltModel::pellicciotti_published(),
            albedo: AlbedoParams {
                fresh: 0.4,
                aged: 0.4,
                thin_pack_mm: 1e-9,
                ..AlbedoParams::default()
            },
            ..SnowParams::default()
        };
        let mut pack = Snowpack {
            swe: 1000.0,
            albedo: 0.4,
            ..Snowpack::default()
        };
        let i = input(0.0, 5.0, 500.0 * W_TO_MJ_DAY);
        let f = pack.step(&p, &i);
        let expected = 24.0 * (0.05 * 5.0 + 0.0094 * 0.6 * 500.0);
        assert!((f.melt - expected).abs() < 1e-9, "{} vs {expected}", f.melt);
    }

    #[test]
    fn hock_matches_published_constants() {
        // Model B of Pellicciotti et al. (2005): M = (MF + RF I) T per hour.
        let p = SnowParams {
            melt: MeltModel::hock_published_snow(),
            ..SnowParams::default()
        };
        let mut pack = Snowpack {
            swe: 1000.0,
            ..Snowpack::default()
        };
        let mut i = input(0.0, 4.0, 10.0);
        i.clear_sky_mj = 400.0 * W_TO_MJ_DAY;
        let f = pack.step(&p, &i);
        let expected = 24.0 * (0.082 + 0.00052 * 400.0) * 4.0;
        assert!((f.melt - expected).abs() < 1e-9);
    }

    #[test]
    fn more_melt_on_sunny_days_at_equal_temperature() {
        for model in [
            Some(MeltModel::pellicciotti_published()),
            Some(MeltModel::EnergyBalance),
        ]
        .into_iter()
        .flatten()
        {
            let p = SnowParams {
                melt: model.clone(),
                ..SnowParams::default()
            };
            let melt = |sw: f64| {
                let mut pack = Snowpack {
                    swe: 500.0,
                    albedo: 0.6,
                    ..Snowpack::default()
                };
                let mut i = input(0.0, 3.0, sw);
                i.clear_sky_mj = 28.0;
                pack.step(&p, &i).melt_potential
            };
            assert!(melt(26.0) > melt(6.0) + 1.0, "{model:?}");
        }
    }

    #[test]
    fn cold_pack_must_warm_before_melting() {
        let p = SnowParams {
            melt: MeltModel::EnergyBalance,
            ..SnowParams::default()
        };
        let run = |cold: f64| {
            let mut pack = Snowpack {
                swe: 200.0,
                cold_content: cold,
                ..Snowpack::default()
            };
            let mut i = input(0.0, 6.0, 25.0);
            i.vapour_pressure_kpa = 0.9;
            i.wind_ms = 5.0;
            let f = pack.step(&p, &i);
            (f.melt, pack.cold_content)
        };
        let (melt_warm, _) = run(0.0);
        let (melt_cold, cold_after) = run(1.0);
        assert!(melt_warm > 0.0);
        // The cold pack spends 1 MJ m-2 on warming, which is 1 / Lf mm of melt less.
        assert!((melt_warm - melt_cold - 1.0 / LATENT_FUSION).abs() < 1e-9);
        assert!(cold_after < 1e-12);
    }

    #[test]
    fn rain_on_cold_snow_refreezes() {
        let p = SnowParams {
            melt: MeltModel::EnergyBalance,
            t_rain: 0.0,
            t_snow: -0.5,
            ..SnowParams::default()
        };
        let mut pack = Snowpack {
            swe: 100.0,
            cold_content: 3.0,
            ..Snowpack::default()
        };
        let f = pack.step(&p, &input(5.0, 1.0, 2.0));
        assert!((f.rain - 5.0).abs() < 1e-12);
        assert!(f.outflow < f.rain, "cold pack must hold some rain");
    }

    #[test]
    fn liquid_holding_delays_outflow() {
        let p = SnowParams::default();
        let mut pack = Snowpack {
            swe: 100.0,
            ..Snowpack::default()
        };
        let f = pack.step(&p, &input(0.0, 4.0, 10.0));
        assert!(f.melt > 0.0);
        assert!(pack.liquid > 0.0 && pack.liquid <= 0.05 * pack.swe + 1e-12);
    }

    #[test]
    fn albedo_decays_and_resets_with_snowfall() {
        let p = SnowParams::default();
        let mut pack = Snowpack::default();
        pack.step(&p, &input(10.0, -5.0, 5.0));
        let fresh = pack.albedo;
        for _ in 0..30 {
            pack.step(&p, &input(0.0, -5.0, 5.0));
        }
        assert!(pack.albedo < fresh - 0.05);
        pack.step(&p, &input(10.0, -5.0, 5.0));
        assert!(pack.albedo > fresh - 0.01);
    }

    /// With an albedo reference the degree-day factor follows the absorbed shortwave share:
    /// fresh snow (0.75) melts at (1 - 0.75) / (1 - 0.53) of the factor, aged snow at the full
    /// factor once it has decayed to the reference; without a reference nothing changes. Mass
    /// stays closed.
    #[test]
    fn albedo_dependent_degree_day_melt() {
        let base = SnowParams {
            holding: 0.0,
            ..SnowParams::default()
        };
        let mut scaled = base.clone();
        scaled.albedo.degree_day_reference = Some(0.53);
        let melt_after_fall = |p: &SnowParams| {
            let mut pack = Snowpack::default();
            pack.step(p, &input(100.0, -5.0, 5.0));
            pack.step(p, &input(0.0, 4.0, 5.0)).melt
        };
        let (m0, m1) = (melt_after_fall(&base), melt_after_fall(&scaled));
        assert!((m0 - 2.5 * 4.0).abs() < 1e-9);
        // One day of aging: albedo 0.53 + 0.22 exp(-1 / 21.9) on the melt day (the thin-pack
        // blending adds about 1e-5).
        let alpha = 0.53 + 0.22 * (-1.0f64 / 21.9).exp();
        assert!((m1 - 2.5 * 4.0 * (1.0 - alpha) / 0.47).abs() < 1e-3, "{m1}");
        // Long after the snowfall the factor returns to the reference.
        let mut pack = Snowpack::default();
        pack.step(&scaled, &input(500.0, -5.0, 5.0));
        for _ in 0..400 {
            pack.step(&scaled, &input(0.0, -5.0, 5.0));
        }
        let late = pack.step(&scaled, &input(0.0, 4.0, 5.0)).melt;
        assert!((late - 10.0).abs() < 1e-6, "{late}");
        // Mass balance over a season.
        let mut pack = Snowpack::default();
        let (mut inp, mut out) = (0.0, 0.0);
        for day in 0..200 {
            let t = -8.0 + 0.1 * day as f64;
            let f = pack.step(
                &scaled,
                &input(if day % 7 == 0 { 15.0 } else { 0.0 }, t, 5.0),
            );
            inp += f.rain + f.snowfall;
            out += f.outflow - f.vapour;
        }
        assert!((inp - out - pack.water()).abs() < 1e-9);
    }

    /// Brock et al. (2000) eq. 2: albedo 0.713 - 0.112 log10(T_acc); cold days do not age the
    /// snow, warm days do, snowfall resets.
    #[test]
    fn brock_aging_follows_accumulated_temperature() {
        let mut p = SnowParams::default();
        p.albedo.brock = Some((0.713, 0.112));
        let mut pack = Snowpack::default();
        pack.step(&p, &input(1000.0, -5.0, 5.0));
        assert!((pack.albedo - 0.713).abs() < 1e-12);
        for _ in 0..30 {
            pack.step(&p, &input(0.0, -5.0, 5.0));
        }
        assert!((pack.albedo - 0.713).abs() < 1e-12, "cold days do not age");
        for _ in 0..20 {
            pack.step(&p, &input(0.0, 4.0, 5.0));
        }
        // 80 degree days: 0.713 - 0.112 log10(80) = 0.50, limited by `aged` (0.53).
        assert!((pack.albedo - 0.53).abs() < 1e-12, "{}", pack.albedo);
        pack.t_acc = 10.0;
        pack.step(&p, &input(0.0, 0.0, 5.0));
        assert!((pack.albedo - (0.713 - 0.112)).abs() < 1e-12);
        pack.step(&p, &input(10.0, -2.0, 5.0));
        assert!((pack.albedo - 0.713).abs() < 1e-12, "snowfall resets");
    }

    #[test]
    fn extraterrestrial_helpers_are_finite() {
        let w = DailyWeather {
            precipitation_mm: 1.0,
            t_min_c: -3.0,
            t_max_c: 5.0,
            vapour_pressure_kpa: 0.5,
            solar_radiation_mj: 12.0,
            wind_2m_ms: 2.0,
            pressure_kpa: 0.0,
        };
        let i = SnowInput::from_weather(&w, 47.0, 150, 2000.0, 1.0, 0.2);
        assert!(i.clear_sky_mj > i.shortwave_mj);
        assert!(i.pressure_kpa > 70.0 && i.pressure_kpa < 85.0);
        let e = relative_humidity_scaled_vapour_pressure(0.5, 0.0, -6.5);
        assert!(e < 0.5);
        assert!(clear_sky_radiation(47.0, 172, 0.0) > clear_sky_radiation(47.0, 355, 0.0));
    }
}
