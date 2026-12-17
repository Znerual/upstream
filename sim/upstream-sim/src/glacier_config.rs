//! Structure and fitted values of the glacier layer, shared by every driver of the basin model.
//!
//! The calibration (`upstream-cli basin --glaciers`), the country model (`upstream-cli country
//! run`) and the game (`upstream-godot`, `landscape.rs`) build their [`GlacierLayer`] from one
//! [`GlacierConfig`] with [`GlacierConfig::layer`], so a parameter file fitted offline gives the
//! same glacier model everywhere. The parameter file stores the fitted values under the names of
//! [`GlacierConfig::bounds`] and the structure as flags ([`GlacierConfig::structure_lines`]).
//!
//! Models (`docs/modules/snow-glacier.md`):
//!
//! - temperature index (`glacier_radiation = 0`): degree-day snow and ice melt;
//! - radiation (`glacier_radiation = 1`): ice melts by the enhanced temperature index of
//!   Pellicciotti et al. (2005, J. Glaciol. 51(175), 573-587, eq. 3) with the bare-ice albedo
//!   (`glacier_ice_albedo`, or an observed series per outline and year), snow on the glacier by a
//!   degree-day factor, or with `glacier_snow_radiation = 1` by the same equation and factors with
//!   the albedo of the snow layer (decay after snowfall, Oerlemans and Knap 1998), as Pellicciotti
//!   et al. use one temperature and one shortwave factor for snow and ice;
//! - `glacier_terrain = 1`: the shortwave radiation of every band is corrected for the band's mean
//!   slope and aspect ([`crate::glacier_terrain`]);
//! - `glacier_thickness_slope = 1`: the initial ice volume is spread over the bands by their
//!   slope ([`ThicknessShape::Slope`]) instead of the plastic profile over the elevation range;
//! - `glacier_band_area_exponent = p`: bands narrow as they thin ([`GlacierParams::band_area_exponent`])
//!   instead of keeping their area until their ice is gone;
//! - `glacier_even_thinning = u`: share of the ice loss spread evenly over the glacier
//!   ([`GlacierParams::even_thinning`]) instead of by the delta-h function;
//! - `glacier_turbulent = 1` (radiation model only): the sensible and latent heat of the melting
//!   snow and ice surface ([`crate::turbulent`]) add to the melt energy ([`TurbulentConfig`]);
//! - `glacier_hourly = 1` (with `glacier_radiation = 1`, which hands the daily weather over): the hourly
//!   surface energy balance ([`crate::glacier_hourly`]) instead of the daily melt models. Fitted are the wind
//!   over the glacier and the albedo of old snow instead of melt factors.

use crate::glacier::{GlacierParams, Retreat};
use crate::glacier_albedo::IceAlbedoSeries;
use crate::glacier_layer::{self, BandRow, GlacierLayer, ThicknessShape};
use crate::snow::{MeltModel, SnowParams};
use crate::turbulent::{Stability, TurbulentParams};

/// Turbulent heat flux of the radiation model: stability correction, wind over the glacier and
/// roughness lengths (`docs/modules/snow-glacier.md`, section "Turbulent heat flux").
#[derive(Clone, Debug, PartialEq)]
pub struct TurbulentConfig {
    pub stability: Stability,
    /// Wind over the glacier over the wind of the forcing, dimensionless.
    pub wind_factor: f64,
    /// Momentum roughness length of ice and of snow, m.
    pub z0_ice_m: f64,
    pub z0_snow_m: f64,
    /// Scalar over momentum roughness length, `z0T / z0m = z0q / z0m`.
    pub scalar_ratio: f64,
}

impl Default for TurbulentConfig {
    fn default() -> Self {
        Self {
            stability: Stability::Richardson,
            wind_factor: 1.0,
            // Brock et al. (2006, J. Glaciol. 52(177), section 7.2): mean of glacier ice 2.24 mm;
            // melting snow stabilises at a few millimetres (their eq. 8 tends to about 2 mm).
            z0_ice_m: 0.00224,
            z0_snow_m: 0.002,
            // z0T = z0q = z0m / 100 (Hock and Holmgren 2005, J. Glaciol. 51(172), p. 30).
            scalar_ratio: 0.01,
        }
    }
}

impl TurbulentConfig {
    /// Parameters of the surface with momentum roughness `z0_m` (2 m input height).
    pub fn params(&self, z0_m: f64) -> TurbulentParams {
        TurbulentParams {
            roughness_m: z0_m,
            scalar_ratio: self.scalar_ratio,
            height_m: 2.0,
            stability: self.stability,
            wind_factor: self.wind_factor,
        }
    }
}

/// Glacier layer settings: model structure and fitted values.
#[derive(Clone, Debug, PartialEq)]
pub struct GlacierConfig {
    /// Radiation model with daily weather (else temperature index).
    pub radiation: bool,
    /// Surface type feedback (Huss and Hock 2015, section 3.1.4).
    pub firn: bool,
    /// Radiation model only: snow on the glacier melts by Pellicciotti et al. (2005) eq. 3 with
    /// the ice factors and the snow albedo, instead of the glacier snow degree-day factor.
    pub snow_radiation: bool,
    /// Radiation model only: terrain factor of the shortwave radiation per band.
    pub terrain: bool,
    /// Distribution of the initial ice volume over the bands.
    pub thickness: ThicknessShape,
    /// Exponent of the band area with its ice volume ([`GlacierParams::band_area_exponent`]), 0: off.
    pub band_area_exponent: f64,
    /// Share of the ice loss spread evenly over the glacier ([`GlacierParams::even_thinning`]), 0: off.
    pub even_thinning: f64,
    /// Constant bare-ice albedo of the radiation model; `None` keeps the default 0.34
    /// (Oerlemans and Knap 1998).
    pub ice_albedo: Option<f64>,
    /// Weight of an observed ice albedo series (`Some` when the fit used one; the series itself
    /// is a separate input).
    pub albedo_weight: Option<f64>,
    /// Reference albedo of the albedo-dependent glacier snow degree-day factor.
    pub snow_albedo_reference: Option<f64>,
    /// E-folding time of the snow albedo decay on the glacier, days.
    pub snow_albedo_days: Option<f64>,
    /// Snow albedo aging by accumulated temperature (Brock et al. 2000).
    pub snow_albedo_brock: bool,
    /// Liquid water holding and refreezing factor of the glacier snow (`None`: snow defaults).
    pub holding: Option<f64>,
    pub refreeze: Option<f64>,
    /// Radiation model only: turbulent heat flux of the melting surface (`None`: off).
    pub turbulent: Option<TurbulentConfig>,
    /// Hourly surface energy balance with the exchange of [`GlacierConfig::turbulent`] (or its defaults).
    pub hourly: bool,
    /// Albedo of old snow on the glacier (hourly balance; `None`: the snow default, 0.53).
    pub old_snow_albedo: Option<f64>,
    /// Day of the 365-day calendar on which the hydrological year starts.
    pub year_start_doy: u32,
    /// Year of the survey of the outlines until which the geometry is held
    /// ([`GlacierLayer::survey_year`]); comes with the band table, not with the parameters.
    pub survey_year: Option<i32>,
    /// Fitted values: degree-day factor of ice (temperature index), mm K-1 day-1.
    pub ice_degree_day_factor: f64,
    /// Fitted values of the radiation model: temperature factor (mm K-1 day-1) and shortwave
    /// factor (mm per MJ m-2 absorbed).
    pub ice_temp_factor: f64,
    pub ice_shortwave_factor: f64,
    /// Degree-day factor of the snow on the glacier, mm K-1 day-1.
    pub snow_degree_day_factor: f64,
    /// Relative precipitation gradient above the unit mean elevation, per m.
    pub precip_gradient: f64,
    /// Whether the gradient is a fixed input (a measured regional value) instead of a value of
    /// the calibration vector; recorded as `glacier_precip_gradient_fixed = 1`.
    pub gradient_fixed: bool,
}

impl Default for GlacierConfig {
    /// Temperature-index model with the start values of [`GlacierConfig::bounds`].
    fn default() -> Self {
        Self {
            radiation: false,
            firn: false,
            snow_radiation: false,
            terrain: false,
            thickness: ThicknessShape::Plastic,
            band_area_exponent: 0.0,
            even_thinning: 0.0,
            ice_albedo: None,
            albedo_weight: None,
            snow_albedo_reference: None,
            snow_albedo_days: None,
            snow_albedo_brock: false,
            holding: None,
            refreeze: None,
            turbulent: None,
            hourly: false,
            old_snow_albedo: None,
            year_start_doy: 274,
            survey_year: None,
            ice_degree_day_factor: 7.0,
            ice_temp_factor: 1.2,
            ice_shortwave_factor: 2.6,
            snow_degree_day_factor: 3.5,
            precip_gradient: 0.0002,
            gradient_fixed: false,
        }
    }
}

/// Names of a parameter file that belong to the glacier layer (fitted values and structure).
pub const NAMES: [&str; 28] = [
    "ice_degree_day_factor",
    "ice_temp_factor",
    "ice_shortwave_factor",
    "glacier_snow_degree_day_factor",
    "glacier_precip_gradient",
    "glacier_precip_gradient_fixed",
    "glacier_firn",
    "glacier_radiation",
    "glacier_snow_radiation",
    "glacier_terrain",
    "glacier_thickness_slope",
    "glacier_band_area_exponent",
    "glacier_even_thinning",
    "glacier_ice_albedo",
    "glacier_albedo_weight",
    "glacier_snow_albedo",
    "glacier_snow_albedo_days",
    "glacier_snow_albedo_brock",
    "glacier_holding",
    "glacier_refreeze",
    "glacier_turbulent",
    "glacier_turbulent_stability",
    "glacier_wind_factor",
    "glacier_z0_ice",
    "glacier_z0_snow",
    "glacier_z0_scalar_ratio",
    "glacier_hourly",
    "glacier_old_snow_albedo",
];

/// Key of `glaciers.json` (next to a band table) with [`GlacierConfig::survey_year`].
pub const HOLD_KEY: &str = "geometry_held_until";

impl GlacierConfig {
    /// Reads the structure flags and fitted values from named values (a parameter file);
    /// missing names keep the defaults. The hydrological year start is not part of a parameter
    /// file (it comes with the band table, `glaciers.json`).
    pub fn from_named(get: impl Fn(&str) -> Option<f64>) -> Self {
        let flag = |k: &str| get(k).is_some_and(|v| v > 0.5);
        let d = Self::default();
        Self {
            radiation: flag("glacier_radiation"),
            firn: flag("glacier_firn"),
            snow_radiation: flag("glacier_snow_radiation"),
            terrain: flag("glacier_terrain"),
            thickness: if flag("glacier_thickness_slope") {
                ThicknessShape::Slope
            } else {
                ThicknessShape::Plastic
            },
            band_area_exponent: get("glacier_band_area_exponent").unwrap_or(0.0),
            even_thinning: get("glacier_even_thinning").unwrap_or(0.0),
            ice_albedo: get("glacier_ice_albedo"),
            albedo_weight: get("glacier_albedo_weight"),
            snow_albedo_reference: get("glacier_snow_albedo").filter(|v| *v != 0.0),
            snow_albedo_days: get("glacier_snow_albedo_days"),
            snow_albedo_brock: flag("glacier_snow_albedo_brock"),
            holding: get("glacier_holding"),
            refreeze: get("glacier_refreeze"),
            hourly: flag("glacier_hourly"),
            old_snow_albedo: get("glacier_old_snow_albedo"),
            turbulent: (flag("glacier_turbulent") || flag("glacier_hourly")).then(|| {
                let t = TurbulentConfig::default();
                TurbulentConfig {
                    stability: get("glacier_turbulent_stability")
                        .map_or(t.stability, Stability::from_code),
                    wind_factor: get("glacier_wind_factor").unwrap_or(t.wind_factor),
                    z0_ice_m: get("glacier_z0_ice").unwrap_or(t.z0_ice_m),
                    z0_snow_m: get("glacier_z0_snow").unwrap_or(t.z0_snow_m),
                    scalar_ratio: get("glacier_z0_scalar_ratio").unwrap_or(t.scalar_ratio),
                }
            }),
            year_start_doy: d.year_start_doy,
            survey_year: d.survey_year,
            ice_degree_day_factor: get("ice_degree_day_factor").unwrap_or(d.ice_degree_day_factor),
            ice_temp_factor: get("ice_temp_factor").unwrap_or(d.ice_temp_factor),
            ice_shortwave_factor: get("ice_shortwave_factor").unwrap_or(d.ice_shortwave_factor),
            snow_degree_day_factor: get("glacier_snow_degree_day_factor")
                .unwrap_or(d.snow_degree_day_factor),
            precip_gradient: get("glacier_precip_gradient").unwrap_or(d.precip_gradient),
            gradient_fixed: flag("glacier_precip_gradient_fixed"),
        }
    }

    /// Glacier parameters on the calibration vector: (name, lower, upper, start). Ice melt
    /// factors of the radiation model (Pellicciotti et al. 2005 eq. 3, daily units) or a
    /// degree-day factor, the glacier snow degree-day factor (not with snow radiation melt) and
    /// the relative precipitation gradient (upper bound `gradient_max`, per m), unless it is fixed
    /// ([`GlacierConfig::gradient_fixed`]).
    pub fn bounds(&self, gradient_max: f64) -> Vec<(&'static str, f64, f64, f64)> {
        let mut b = if self.hourly {
            // The wind of a reanalysis is far below that over a glacier, and the turbulent exchange
            // grows with it; the albedo of old snow is the other large uncertainty of the melt (0.53 in
            // Oerlemans and Knap 1998).
            vec![
                ("glacier_wind_factor", 1.0, 10.0, 5.1),
                ("glacier_old_snow_albedo", 0.4, 0.65, 0.53),
            ]
        } else if self.radiation {
            vec![
                ("ice_temp_factor", 0.0, 6.0, 1.2),
                ("ice_shortwave_factor", 0.0, 4.0, 2.6),
            ]
        } else {
            vec![("ice_degree_day_factor", 3.0, 12.0, 7.0)]
        };
        if !(self.hourly || self.radiation && self.snow_radiation) {
            b.push(("glacier_snow_degree_day_factor", 1.5, 6.0, 3.5));
        }
        if !self.gradient_fixed {
            b.push(("glacier_precip_gradient", 0.0, gradient_max, 0.0002));
        }
        b
    }

    /// Sets the fitted values named in [`GlacierConfig::bounds`] (others are left alone).
    pub fn set_value(&mut self, name: &str, value: f64) {
        match name {
            "ice_degree_day_factor" => self.ice_degree_day_factor = value,
            "ice_temp_factor" => self.ice_temp_factor = value,
            "ice_shortwave_factor" => self.ice_shortwave_factor = value,
            "glacier_snow_degree_day_factor" => self.snow_degree_day_factor = value,
            "glacier_precip_gradient" => self.precip_gradient = value,
            "glacier_wind_factor" => {
                self.turbulent.get_or_insert_default().wind_factor = value;
            }
            "glacier_old_snow_albedo" => self.old_snow_albedo = Some(value),
            _ => {}
        }
    }

    /// Structure lines of a parameter file (`name = value`), so a later run and the game rebuild
    /// the same layer. The first two flags are always written; the others only when set.
    pub fn structure_lines(&self, with_series: bool) -> String {
        let mut text = format!(
            "glacier_firn = {}\nglacier_radiation = {}\n",
            u8::from(self.firn),
            u8::from(self.radiation)
        );
        if self.radiation && self.snow_radiation {
            text.push_str("glacier_snow_radiation = 1\n");
        }
        if self.radiation && self.terrain {
            text.push_str("glacier_terrain = 1\n");
        }
        if self.thickness == ThicknessShape::Slope {
            text.push_str("glacier_thickness_slope = 1\n");
        }
        if self.band_area_exponent > 0.0 {
            text.push_str(&format!(
                "glacier_band_area_exponent = {}\n",
                self.band_area_exponent
            ));
        }
        if self.even_thinning > 0.0 {
            text.push_str(&format!("glacier_even_thinning = {}\n", self.even_thinning));
        }
        if self.gradient_fixed {
            text.push_str(&format!(
                "glacier_precip_gradient = {}\nglacier_precip_gradient_fixed = 1\n",
                self.precip_gradient
            ));
        }
        if let (true, Some(a)) = (self.radiation, self.ice_albedo) {
            text.push_str(&format!("glacier_ice_albedo = {a}\n"));
        }
        // Observed ice albedo and albedo-dependent snow melt (recorded only when used; the
        // albedo table itself is a separate input).
        if let (true, Some(w)) = (with_series, self.albedo_weight) {
            text.push_str(&format!("glacier_albedo_weight = {w}\n"));
        }
        if let Some(r) = self.snow_albedo_reference {
            text.push_str(&format!("glacier_snow_albedo = {r}\n"));
        }
        if let Some(d) = self.snow_albedo_days {
            text.push_str(&format!("glacier_snow_albedo_days = {d}\n"));
        }
        if self.snow_albedo_brock {
            text.push_str("glacier_snow_albedo_brock = 1\n");
        }
        if let Some(h) = self.holding {
            text.push_str(&format!("glacier_holding = {h}\n"));
        }
        if let Some(r) = self.refreeze {
            text.push_str(&format!("glacier_refreeze = {r}\n"));
        }
        if self.hourly {
            // The wind factor and the old-snow albedo are fitted values.
            let t = self.turbulent.clone().unwrap_or_default();
            text.push_str(&format!(
                "glacier_hourly = 1\nglacier_turbulent_stability = {}\nglacier_z0_ice = {}\n\
                 glacier_z0_snow = {}\nglacier_z0_scalar_ratio = {}\n",
                t.stability.code(),
                t.z0_ice_m,
                t.z0_snow_m,
                t.scalar_ratio
            ));
        } else if let (true, Some(t)) = (self.radiation, &self.turbulent) {
            text.push_str(&format!(
                "glacier_turbulent = 1\nglacier_turbulent_stability = {}\nglacier_wind_factor = {}\n\
                 glacier_z0_ice = {}\nglacier_z0_snow = {}\nglacier_z0_scalar_ratio = {}\n",
                t.stability.code(),
                t.wind_factor,
                t.z0_ice_m,
                t.z0_snow_m,
                t.scalar_ratio
            ));
        }
        text
    }

    /// The glaciers of a band table for `n_units` units with the thickness shape and, for the
    /// radiation model with [`GlacierConfig::terrain`], the terrain factor of every band. They
    /// depend on the structure only, so a calibration builds them once.
    pub fn glaciers(
        &self,
        rows: &[BandRow],
        n_units: usize,
    ) -> Result<Vec<Option<crate::glacier::Glacier>>, String> {
        glacier_layer::glaciers_from_rows_with(
            rows,
            n_units,
            self.thickness,
            self.radiation && self.terrain,
        )
    }

    /// Builds the glacier layer for units given by their latitude (degrees), mean elevation (m)
    /// and area (km2). `t_melt` is the land column's melt threshold (degrees C), `snow` the snow
    /// parameters of a unit snow layer the glacier snow follows (else degree-day snow with the
    /// glacier snow factor), `series` an observed ice albedo series.
    #[allow(clippy::too_many_arguments)]
    pub fn layer(
        &self,
        rows: &[BandRow],
        latitude: Vec<f64>,
        elevation: Vec<f64>,
        area_km2: Vec<f64>,
        t_melt: f64,
        snow: Option<&SnowParams>,
        series: Option<&IceAlbedoSeries>,
    ) -> Result<GlacierLayer, String> {
        let glaciers = self.glaciers(rows, latitude.len())?;
        Ok(self.layer_from(
            glaciers,
            glacier_layer::outline_ids(rows),
            latitude,
            elevation,
            area_km2,
            t_melt,
            snow,
            series,
        ))
    }

    /// [`GlacierConfig::layer`] from glaciers built by [`GlacierConfig::glaciers`] and the
    /// outline identifiers of the band table ([`glacier_layer::outline_ids`]).
    #[allow(clippy::too_many_arguments)]
    pub fn layer_from(
        &self,
        glaciers: Vec<Option<crate::glacier::Glacier>>,
        outline_ids: Vec<String>,
        latitude: Vec<f64>,
        elevation: Vec<f64>,
        area_km2: Vec<f64>,
        t_melt: f64,
        snow: Option<&SnowParams>,
        series: Option<&IceAlbedoSeries>,
    ) -> GlacierLayer {
        let n = area_km2.len();
        let mut params = GlacierParams {
            retreat: Retreat::DeltaHBySize,
            band_area_exponent: self.band_area_exponent,
            even_thinning: self.even_thinning,
            ..GlacierParams::default()
        };
        // Snow on the glacier melts with its own degree-day factor (1.5 to 6 mm K-1 day-1): the
        // land column's factor is tuned for forest and soil surfaces and, when it is low, would
        // let glacier snow accumulate for ever.
        let snow_factor = self.snow_degree_day_factor;
        let degree_day = MeltModel::DegreeDay {
            factor: snow_factor,
            t_melt,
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
        params.precipitation_gradient = self.precip_gradient;
        if let Some(a) = self.old_snow_albedo {
            params.snow.albedo.aged = a;
        }
        let mut index = params.clone();
        if self.hourly {
            let t = self.turbulent.clone().unwrap_or_default();
            params.hourly = Some(crate::glacier_hourly::HourlyParams {
                snow: t.params(t.z0_snow_m),
                ice: t.params(t.z0_ice_m),
            });
        }
        if let (true, false, Some(t)) = (self.radiation, self.hourly, &self.turbulent) {
            // Turbulent heat of the melting surface on ice (and firn) and on the glacier snow; the
            // temperature-index fallback (no weather) stays without it.
            params.ice.turbulent = Some(t.params(t.z0_ice_m));
            params.snow.turbulent = Some(t.params(t.z0_snow_m));
        }
        // Degree-day ice factor of the temperature-index path: the fitted one, or a typical
        // value (5 to 10 mm K-1 day-1, Hock 2003, J. Hydrol. 282, 104-115) when the radiation
        // set is fitted and the index path is only a fallback.
        let mut ice_factor = 7.0;
        if self.radiation {
            params.ice.temp_factor = self.ice_temp_factor;
            params.ice.shortwave_factor = self.ice_shortwave_factor;
            if let Some(a) = self.ice_albedo {
                params.ice.albedo = a;
            }
            if self.snow_radiation {
                // Pellicciotti et al. (2005): one temperature and one shortwave factor for snow
                // and ice; the albedo (snow layer scheme, firn, ice) carries the difference.
                params.snow.melt = MeltModel::Pellicciotti {
                    temp_factor: self.ice_temp_factor,
                    shortwave_factor: self.ice_shortwave_factor,
                    t_threshold: params.ice.t_threshold,
                };
            }
        } else {
            ice_factor = self.ice_degree_day_factor;
        }
        index.snow.melt = degree_day;
        assert_eq!(glaciers.len(), n, "one glacier slot per unit");
        let mut layer = GlacierLayer::new(params, glaciers, latitude, elevation, area_km2);
        // Temperature-index path: degree-day snow as the land column, ice factor from the
        // degree-day parameter (or a typical ice value when the radiation set is fitted).
        layer.index_params =
            glacier_layer::temperature_index_params(&index, snow_factor, t_melt, ice_factor);
        if self.firn {
            // The radiation model has no single ice factor; the ratio then uses the ice factor
            // of the temperature-index fallback (7).
            glacier_layer::enable_firn(&mut layer, snow_factor, ice_factor);
        }
        layer.outline_ids = outline_ids;
        if let Some(series) = series {
            layer.ice_albedo = Some(series.clone());
            let w = self.albedo_weight.unwrap_or(1.0);
            layer.params.ice.albedo_weight = w;
            layer.index_params.ice.albedo_weight = w;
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
        layer.survey_year = self.survey_year;
        layer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::basin::{Basin, BasinParams};
    use crate::climate::DailyWeather;
    use crate::glacier::Glacier;
    use crate::land::{Forcing, Params, State};
    use crate::river::Reach;

    fn reaches() -> Vec<Reach> {
        vec![
            Reach {
                downstream: Some(1),
                area_km2: 12.0,
                length_km: 4.0,
            },
            Reach {
                downstream: None,
                area_km2: 8.0,
                length_km: 3.0,
            },
        ]
    }

    /// Two outlines in unit 0, one in unit 1, with slope and gradient columns.
    fn rows() -> Vec<BandRow> {
        let row = |unit, glacier: &str, z: f64, a: f64, slope: f64, gn: f64| BandRow {
            unit,
            glacier: glacier.to_string(),
            elevation_m: z,
            area_km2: a,
            outline_area_km2: 3.0,
            thickness_m: None,
            slope_deg: Some(slope),
            radiation: Some(std::array::from_fn(|m| {
                // Seasonal factors of a slope facing north (gn < 0) or south (gn > 0).
                let winter = (m as f64 - 5.5).abs() / 5.5;
                1.0 + 2.0 * gn * (0.3 + 0.7 * winter)
            })),
            precipitation_factor: 1.0,
            factor_season: None,
            melt_factor: 1.0,
        };
        vec![
            row(0, "a", 2700.0, 0.6, 8.0, -0.15),
            row(0, "a", 2850.0, 1.0, 12.0, -0.2),
            row(0, "a", 3000.0, 0.8, 25.0, -0.45),
            row(0, "b", 2950.0, 0.4, 20.0, 0.3),
            row(1, "c", 2800.0, 0.5, 15.0, -0.1),
            row(1, "c", 2950.0, 0.5, 30.0, -0.5),
        ]
    }

    fn inputs(day: usize, u: usize, warming: f64) -> (Forcing, DailyWeather) {
        let phase = day as f64 / 365.0 * std::f64::consts::TAU;
        let t = -2.0 - 9.0 * phase.cos() + warming - 0.5 * u as f64;
        let precip = if (day * 7 + u * 3) % 5 < 2 { 9.0 } else { 0.0 };
        let sun = 14.0 - 11.0 * phase.cos() + 3.0 * ((day * 13) % 7) as f64 / 7.0;
        let f = Forcing {
            precipitation: precip,
            temperature: t,
            pet: (0.2 * t).max(0.0),
        };
        let w = crate::glacier_layer::unit_weather(
            [precip, t - 4.0, t + 4.0, 0.45, sun, 2.0],
            [2300.0, 2200.0][u],
        );
        (f, w)
    }

    fn basin(config: &GlacierConfig) -> Basin {
        let layer = config
            .layer(
                &rows(),
                vec![47.0, 46.9],
                vec![2300.0, 2200.0],
                vec![12.0, 8.0],
                Params::default().t_melt,
                None,
                None,
            )
            .unwrap();
        Basin::new(
            reaches(),
            BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            },
            State {
                soil: 60.0,
                ..State::default()
            },
        )
        .with_glaciers(layer)
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Feed {
        /// No weather.
        None,
        /// Weather to the whole basin (`step_weather`), as the calibration runs.
        Basin,
        /// Weather handed to the glacier layer (`set_day_weather`), as the game and the country model.
        HandOver,
    }

    /// Runs `years` years with the basin clock following the days; returns the outlet series,
    /// the ice melt and the water balance error in mm.
    fn run(mut b: Basin, years: usize, warming: f64, feed: Feed) -> (Vec<f64>, f64, f64, Basin) {
        let start = b.storage_mm();
        let (mut p, mut et, mut q, mut melt) = (0.0, 0.0, 0.0, 0.0);
        let mut out = Vec::new();
        for day in 0..years * 365 {
            b.day_of_year = (day % 365) as u32 + 1;
            let (f, w): (Vec<_>, Vec<_>) = (0..2).map(|u| inputs(day, u, warming)).unzip();
            let d = match feed {
                Feed::None => b.step(&f),
                Feed::Basin => b.step_weather(&f, Some(&w)),
                Feed::HandOver => {
                    b.glaciers.as_mut().unwrap().set_day_weather(|u| w[u]);
                    b.step(&f)
                }
            };
            p += d.precipitation;
            et += d.evapotranspiration;
            q += d.outflow[1] * 86_400.0 / (20.0 * 1000.0);
            melt += d.glacier_melt;
            out.push(d.outflow[1]);
        }
        let error = start + p - et - q - b.storage_mm();
        (out, melt, error, b)
    }

    fn radiation_config() -> GlacierConfig {
        GlacierConfig {
            radiation: true,
            firn: true,
            snow_radiation: true,
            terrain: true,
            thickness: ThicknessShape::Slope,
            ice_albedo: Some(0.23),
            ice_temp_factor: 1.0,
            ice_shortwave_factor: 2.0,
            ..GlacierConfig::default()
        }
    }

    #[test]
    fn temperature_index_config_builds_the_layer_the_game_built_before() {
        // The game's construction before the shared configuration (landscape.rs): degree-day snow
        // and ice, firn, outlines; the configuration must give the same run bit for bit.
        let values = [
            ("ice_degree_day_factor", 6.79),
            ("glacier_snow_degree_day_factor", 5.2),
            ("glacier_precip_gradient", 0.0001),
            ("glacier_firn", 1.0),
            ("glacier_radiation", 0.0),
        ];
        let get = |k: &str| values.iter().find(|(n, _)| *n == k).map(|(_, v)| *v);
        let config = GlacierConfig::from_named(get);
        let t_melt = Params::default().t_melt;
        let legacy = {
            let mut params = GlacierParams {
                retreat: Retreat::DeltaHBySize,
                ..GlacierParams::default()
            };
            params.snow.melt = MeltModel::DegreeDay {
                factor: 5.2,
                t_melt,
            };
            params.precipitation_gradient = 0.0001;
            let rows = rows();
            let mut layer = GlacierLayer::new(
                params.clone(),
                glacier_layer::glaciers_from_rows(&rows, 2),
                vec![47.0, 46.9],
                vec![2300.0, 2200.0],
                vec![12.0, 8.0],
            );
            layer.index_params =
                glacier_layer::temperature_index_params(&params, 5.2, t_melt, 6.79);
            layer.use_weather = false;
            glacier_layer::enable_firn(&mut layer, 5.2, 6.79);
            layer.outline_ids = glacier_layer::outline_ids(&rows);
            Basin::new(
                reaches(),
                BasinParams {
                    land: Params::default(),
                    velocity_ms: 0.8,
                },
                State {
                    soil: 60.0,
                    ..State::default()
                },
            )
            .with_glaciers(layer)
        };
        let (a, ..) = run(legacy, 8, 2.0, Feed::None);
        let (b, ..) = run(basin(&config), 8, 2.0, Feed::None);
        assert!(a == b, "the temperature-index layer changed");
        // Weather handed over or a climatology do not touch the degree-day path.
        let (c, ..) = run(basin(&config), 8, 2.0, Feed::HandOver);
        assert!(a == c, "weather changed the degree-day path");
        let mut with_climatology = basin(&config);
        with_climatology.glaciers.as_mut().unwrap().fit_climatology(
            730,
            |d| (d % 365) as u32 + 1,
            |d, u| inputs(d, u, 0.0).1,
        );
        let (d, ..) = run(with_climatology, 8, 2.0, Feed::None);
        assert!(a == d, "a climatology changed the degree-day path");
    }

    /// FNV-1a hash of the bits of a basin run's outlet series, ice melt and final ice volume.
    fn run_hash(config: &GlacierConfig, feed: Feed) -> u64 {
        let (out, melt, _, b) = run(basin(config), 8, 2.0, feed);
        let volume = b.glaciers.as_ref().unwrap().ice_volume_km3();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for x in out.iter().chain([melt, volume].iter()) {
            for byte in x.to_bits().to_le_bytes() {
                h ^= u64::from(byte);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
    }

    /// The temperature-index layer and the radiation variants without the turbulent flux give the
    /// same bits as the code before the turbulent flux was added (hashes recorded on that code).
    #[test]
    fn layers_without_the_turbulent_flux_are_bit_identical_to_before() {
        let ti = GlacierConfig {
            firn: true,
            ice_degree_day_factor: 6.79,
            snow_degree_day_factor: 5.2,
            precip_gradient: 0.0001,
            ..GlacierConfig::default()
        };
        let r1 = GlacierConfig {
            snow_radiation: false,
            ..radiation_config()
        };
        let hashes = [
            run_hash(&ti, Feed::None),
            run_hash(&ti, Feed::Basin),
            run_hash(&r1, Feed::Basin),
            run_hash(&radiation_config(), Feed::Basin),
            run_hash(&radiation_config(), Feed::HandOver),
        ];
        assert_eq!(
            hashes,
            [
                11_211_134_244_801_580_580,
                11_211_134_244_801_580_580,
                14_451_527_953_053_001_205,
                9_672_781_084_145_267_695,
                9_672_781_084_145_267_695,
            ],
            "{hashes:?}"
        );
    }

    /// The turbulent flux changes the melt, the more the more wind, and only in the radiation model
    /// with weather; the temperature-index fallback (no weather) ignores it. (The test weather is
    /// dry, 0.45 kPa, so the evaporation outweighs the sensible heat and the melt drops.)
    #[test]
    fn turbulent_flux_adds_melt_in_the_radiation_model_only() {
        let with = |wind_factor: f64| GlacierConfig {
            turbulent: Some(TurbulentConfig {
                wind_factor,
                ..TurbulentConfig::default()
            }),
            ..radiation_config()
        };
        let (_, m0, ..) = run(basin(&radiation_config()), 4, 2.0, Feed::Basin);
        let (_, m1, ..) = run(basin(&with(1.0)), 4, 2.0, Feed::Basin);
        let (_, m3, ..) = run(basin(&with(3.0)), 4, 2.0, Feed::Basin);
        assert!(
            m1 != m0 && (m3 - m0).abs() > (m1 - m0).abs(),
            "{m0} {m1} {m3}"
        );
        let (a, ..) = run(basin(&radiation_config()), 4, 2.0, Feed::None);
        let (b, ..) = run(basin(&with(3.0)), 4, 2.0, Feed::None);
        assert!(a == b, "the fallback without weather changed");
        // The temperature-index model does not write or use the turbulent settings.
        let ti = GlacierConfig {
            radiation: false,
            ..with(3.0)
        };
        assert!(!ti.structure_lines(false).contains("turbulent"));
        assert!(
            basin(&ti)
                .glaciers
                .as_ref()
                .unwrap()
                .params
                .ice
                .turbulent
                .is_none()
        );
    }

    #[test]
    fn weather_handed_to_the_layer_equals_weather_given_to_the_basin() {
        let config = radiation_config();
        let (a, melt_a, ..) = run(basin(&config), 6, 2.0, Feed::Basin);
        let (b, melt_b, ..) = run(basin(&config), 6, 2.0, Feed::HandOver);
        assert!(
            a == b && melt_a == melt_b,
            "hand-over differs from basin weather"
        );
        assert!(melt_a > 0.0);
    }

    #[test]
    fn radiation_model_closes_the_water_balance_and_retreats() {
        // Mass balance of the basin including snow, ice and the area returned to the land, for the
        // radiation model with snow radiation melt, terrain factors and the slope thickness.
        let turbulent = Some(TurbulentConfig {
            wind_factor: 4.0,
            ..TurbulentConfig::default()
        });
        for (snow_radiation, turbulent) in [(false, None), (true, None), (true, turbulent)] {
            let config = GlacierConfig {
                snow_radiation,
                turbulent,
                ..radiation_config()
            };
            let area = basin(&config).glaciers.as_ref().unwrap().area_km2();
            let (_, melt, error, b) = run(basin(&config), 25, 5.0, Feed::HandOver);
            assert!(
                error.abs() < 1e-6,
                "snow radiation {snow_radiation}, turbulent {}: {error} mm",
                config.turbulent.is_some()
            );
            assert!(melt > 0.0);
            let after = b.glaciers.as_ref().unwrap().area_km2();
            assert!(after < area - 0.5, "area {area} -> {after}");
        }
    }

    #[test]
    fn climatology_keeps_the_radiation_model_on_days_without_weather() {
        let config = radiation_config();
        let fit = |b: &mut Basin| {
            b.glaciers.as_mut().unwrap().fit_climatology(
                365,
                |d| (d % 365) as u32 + 1,
                |d, u| inputs(d, u, 0.0).1,
            );
        };
        // Without weather and without climatology the layer falls back to the temperature-index
        // set; with the climatology of a year whose days repeat it equals the run with weather.
        let mut clim = basin(&config);
        fit(&mut clim);
        let (with_clim, melt_clim, ..) = run(clim, 1, 0.0, Feed::None);
        let (with_weather, melt_weather, ..) = run(basin(&config), 1, 0.0, Feed::Basin);
        let (_, melt_none, ..) = run(basin(&config), 1, 0.0, Feed::None);
        assert!(with_clim == with_weather && melt_clim == melt_weather);
        assert!(melt_none != melt_weather);
    }

    #[test]
    fn terrain_and_snow_radiation_change_the_melt() {
        let base = radiation_config();
        let (_, m0, ..) = run(
            basin(&GlacierConfig {
                terrain: false,
                ..base.clone()
            }),
            3,
            2.0,
            Feed::Basin,
        );
        let (_, m1, ..) = run(basin(&base), 3, 2.0, Feed::Basin);
        assert!(m0 != m1);
        // The terrain factor of every band follows its gradient: the north-facing bands of the
        // table get less than 1 at midsummer, the south-facing one more.
        let g = base.glaciers(&rows(), 2).unwrap();
        let factor = |g: &Option<Glacier>, z: f64| {
            g.as_ref()
                .unwrap()
                .bands
                .iter()
                .find(|b| b.elevation_m == z)
                .unwrap()
                .radiation_factor
                .as_ref()
                .unwrap()[171]
        };
        assert!(factor(&g[0], 3000.0) < 1.0 && factor(&g[0], 2950.0) > 1.0);
    }

    #[test]
    fn structure_lines_round_trip() {
        let c = GlacierConfig {
            albedo_weight: Some(1.0),
            snow_albedo_days: Some(10.0),
            turbulent: Some(TurbulentConfig {
                stability: Stability::MoninObukhov,
                wind_factor: 5.1,
                z0_ice_m: 0.003,
                z0_snow_m: 0.001,
                scalar_ratio: 0.1,
            }),
            ..radiation_config()
        };
        let mut text = c.structure_lines(true);
        for (name, ..) in c.bounds(0.001) {
            text.push_str(&format!("{name} = 1.5\n"));
        }
        let values: std::collections::BTreeMap<String, f64> = text
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim().to_string(), v.trim().parse().unwrap()))
            .collect();
        assert!(
            values.keys().all(|k| NAMES.contains(&k.as_str())),
            "{values:?}"
        );
        let back = GlacierConfig::from_named(|k| values.get(k).copied());
        let mut expected = c.clone();
        for (name, ..) in c.bounds(0.001) {
            expected.set_value(name, 1.5);
        }
        assert_eq!(back, expected);
        // Snow radiation melt drops the glacier snow degree-day factor from the vector.
        assert!(
            !c.bounds(0.001)
                .iter()
                .any(|b| b.0 == "glacier_snow_degree_day_factor")
        );
    }
}
