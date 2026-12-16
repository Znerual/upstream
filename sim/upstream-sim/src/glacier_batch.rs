//! The temperature-index glacier layer of a basin day as flat arrays, for the land engine
//! ([`crate::land_batch`], the GPU of `sim/upstream-gpu`): one *glacier lane* per unit with ice of
//! every member, its elevation bands with their snowpack and the ice melt of the hydrological
//! year.
//!
//! What runs on the engine is [`crate::glacier_layer::GlacierLayer::step_unit`] on its
//! temperature-index path: the band temperature and precipitation from the unit's forcing (lapse
//! rate, precipitation gradient), the degree-day snowpack of the band ([`crate::snow::Snowpack`]
//! with liquid retention, refreezing and the albedo of the snow scheme), and the ice melt where
//! the band is bare (degree-day factor of the ice, of firn, or scaled by an observed ice albedo),
//! limited by the ice left in the band. The year end ([`crate::glacier::Glacier::end_of_year`]),
//! the radiation model, the turbulent flux and the energy balance stay on the CPU; a layer that
//! uses them on a day ([`supported`]) runs that day's glaciers on the CPU.
//!
//! Units: mm w.e., degrees C, km2.

use crate::basin::Basin;
use crate::glacier::{GlacierFluxes, ICE_DENSITY, WATER_DENSITY};
use crate::glacier_layer::GlacierLayer;
use crate::snow::MeltModel;

/// State values per band: solid snow, liquid water in the snow, snow albedo, positive degree days
/// since the last snowfall (Brock albedo), ice melt of the hydrological year, mm w.e.
pub const BAND_STATE: usize = 6;

/// Outputs per glacier lane and day: rain, snowfall, vapour, snow melt, ice melt, runoff (mm w.e.
/// over the glacier), area (km2) and the area-weighted snow water of the bands (mm).
pub const OUT: usize = 8;

/// Glacier lane parameters.
pub mod lane {
    /// Land lane of the unit (its forcing in the day inputs).
    pub const LAND_LANE: usize = 0;
    pub const FIRST_BAND: usize = 1;
    pub const BANDS: usize = 2;
    /// Glacier area, km2.
    pub const AREA: usize = 3;
    pub const COUNT: usize = 4;
}

/// Band parameters.
pub mod band {
    /// Elevation above the unit's reference elevation, m.
    pub const DZ: usize = 0;
    /// Share of the glacier area.
    pub const WEIGHT: usize = 1;
    pub const AREA: usize = 2;
    /// Ice of the band, mm w.e.
    pub const ICE_MM: usize = 3;
    /// Degree-day factor of the bare ice (firn, observed albedo applied), mm per degree C day.
    pub const ICE_FACTOR: usize = 4;
    /// Albedo under the snow (ice or firn).
    pub const UNDERLYING_ALBEDO: usize = 5;
    /// Precipitation correction of the band.
    pub const PRECIP_FACTOR: usize = 6;
    pub const COUNT: usize = 8;
}

/// Global parameters (the layer's temperature-index set).
pub mod global {
    pub const T_RAIN: usize = 0;
    pub const T_SNOW: usize = 1;
    pub const RAIN_CORRECTION: usize = 2;
    pub const SNOW_CORRECTION: usize = 3;
    pub const RESET_MM: usize = 4;
    /// 1 with the Brock albedo, then its two coefficients.
    pub const BROCK: usize = 5;
    pub const BROCK_P1: usize = 6;
    pub const BROCK_P2: usize = 7;
    pub const FRESH: usize = 8;
    pub const AGED: usize = 9;
    pub const DECAY_DAYS: usize = 10;
    pub const THIN_MM: usize = 11;
    /// 1 when the degree-day factor follows the albedo, then the reference albedo.
    pub const DD_REFERENCE_ON: usize = 12;
    pub const DD_REFERENCE: usize = 13;
    pub const SNOW_FACTOR: usize = 14;
    pub const T_MELT: usize = 15;
    pub const REFREEZE: usize = 16;
    pub const HOLDING: usize = 17;
    pub const ICE_THRESHOLD: usize = 18;
    pub const LAPSE: usize = 19;
    pub const PRECIP_GRADIENT: usize = 20;
    pub const COUNT: usize = 24;
}

/// The glacier lanes of a batch (see the module header).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlacierPack {
    pub lanes: usize,
    pub bands: usize,
    pub lane: Vec<f64>,
    pub band: Vec<f64>,
    pub global: Vec<f64>,
    /// (member, unit) of every glacier lane (CPU side).
    pub lane_unit: Vec<(usize, usize)>,
}

/// Whether the layer steps its glaciers on the temperature-index path without the parts the
/// engine does not have (weather handed over or a climatology for the radiation model, turbulent
/// flux, melt models other than the degree day).
pub fn supported(layer: &GlacierLayer) -> bool {
    let p = &layer.index_params;
    let weather = layer.use_weather && (layer.has_day_weather() || layer.has_climatology());
    !weather
        && matches!(p.snow.melt, MeltModel::DegreeDay { .. })
        && p.snow.turbulent.is_none()
        && p.ice.turbulent.is_none()
        && p.ice.shortwave_factor == 0.0
        && p.feedback == Default::default()
}

impl GlacierPack {
    /// The glacier lanes of `members` (lanes `m * units + u` of the land batch), `None` without
    /// glaciers or when the layer is not [`supported`].
    pub fn from_basins(members: &[&Basin], units: usize) -> Option<Self> {
        let first = members.first()?.glaciers.as_ref()?;
        if !supported(first) {
            return None;
        }
        let p = &first.index_params;
        let MeltModel::DegreeDay { factor, t_melt } = p.snow.melt else {
            return None;
        };
        let mut pack = GlacierPack {
            global: vec![0.0; global::COUNT],
            ..GlacierPack::default()
        };
        let g = &mut pack.global;
        let a = &p.snow.albedo;
        g[global::T_RAIN] = p.snow.t_rain;
        g[global::T_SNOW] = p.snow.t_snow;
        g[global::RAIN_CORRECTION] = p.snow.rain_correction;
        g[global::SNOW_CORRECTION] = p.snow.snow_correction;
        g[global::RESET_MM] = a.reset_mm.max(1e-6);
        if let Some((p1, p2)) = a.brock {
            g[global::BROCK] = 1.0;
            g[global::BROCK_P1] = p1;
            g[global::BROCK_P2] = p2;
        }
        g[global::FRESH] = a.fresh;
        g[global::AGED] = a.aged;
        g[global::DECAY_DAYS] = a.decay_days.max(1e-6);
        g[global::THIN_MM] = a.thin_pack_mm.max(1e-6);
        if let Some(r) = a.degree_day_reference {
            g[global::DD_REFERENCE_ON] = 1.0;
            g[global::DD_REFERENCE] = r;
        }
        g[global::SNOW_FACTOR] = factor;
        g[global::T_MELT] = t_melt;
        g[global::REFREEZE] = p.snow.refreeze_factor;
        g[global::HOLDING] = p.snow.holding;
        g[global::ICE_THRESHOLD] = p.ice.t_threshold;
        g[global::LAPSE] = p.lapse_rate;
        g[global::PRECIP_GRADIENT] = p.precipitation_gradient;
        let ice = &p.ice;
        let ice_mm_per_m = 1000.0 * ICE_DENSITY / WATER_DENSITY;
        for (m, b) in members.iter().enumerate() {
            let layer = b.glaciers.as_ref()?;
            for u in 0..units {
                let Some(glacier) = layer.glaciers[u].as_ref() else {
                    continue;
                };
                let total = glacier.area_km2();
                let first_band = pack.bands;
                for band in &glacier.bands {
                    let mut row = vec![0.0; band::COUNT];
                    row[band::DZ] = band.elevation_m - layer.elevation_m[u];
                    row[band::WEIGHT] = if total > 0.0 {
                        band.area_km2 / total
                    } else {
                        0.0
                    };
                    row[band::AREA] = band.area_km2;
                    row[band::PRECIP_FACTOR] = band.precipitation_factor;
                    row[band::ICE_MM] = band.ice_thickness_m * ice_mm_per_m;
                    // `Glacier::step_on_day` on the temperature-index path: the factor of firn, of
                    // ice with an observed albedo, or of plain ice; the albedo under the snow.
                    let ice_albedo = band.ice_albedo.unwrap_or(ice.albedo);
                    let firn = band.firn && ice.firn_melt_ratio.is_some();
                    let observed = match band.ice_albedo {
                        Some(a) => {
                            let w = ice.albedo_weight;
                            ice.temp_factor * ((1.0 - w) + w * (1.0 - a) / (1.0 - ice.albedo))
                        }
                        None => ice.temp_factor,
                    };
                    row[band::ICE_FACTOR] = match ice.firn_melt_ratio {
                        Some(r) if firn => ice.temp_factor * r,
                        _ => observed,
                    };
                    row[band::UNDERLYING_ALBEDO] = if firn { ice.firn_albedo } else { ice_albedo };
                    pack.band.extend_from_slice(&row);
                    pack.bands += 1;
                }
                let mut l = vec![0.0; lane::COUNT];
                l[lane::LAND_LANE] = (m * units + u) as f64;
                l[lane::FIRST_BAND] = first_band as f64;
                l[lane::BANDS] = (pack.bands - first_band) as f64;
                l[lane::AREA] = total;
                pack.lane.extend_from_slice(&l);
                pack.lane_unit.push((m, u));
                pack.lanes += 1;
            }
        }
        Some(pack)
    }

    /// Appends the band state of the lanes of `member` in `basin` (`BAND_STATE` per band).
    pub fn pack_state(&self, basin: &Basin, member: usize, out: &mut Vec<f32>) {
        let Some(layer) = basin.glaciers.as_ref() else {
            return;
        };
        for &(m, u) in &self.lane_unit {
            if m != member {
                continue;
            }
            for b in layer.glaciers[u].iter().flat_map(|g| &g.bands) {
                out.extend_from_slice(
                    &[
                        b.snow.swe,
                        b.snow.liquid,
                        b.snow.albedo,
                        b.snow.t_acc,
                        b.ice_melt_year_mm,
                        0.0,
                    ]
                    .map(|x| x as f32),
                );
            }
        }
    }

    /// Writes the band state (`state`, all lanes) back into the glaciers of `member`'s basin.
    pub fn apply_state(&self, basin: &mut Basin, member: usize, state: &[f32]) {
        let Some(layer) = basin.glaciers.as_mut() else {
            return;
        };
        for (k, &(m, u)) in self.lane_unit.iter().enumerate() {
            if m != member {
                continue;
            }
            let first = self.lane[k * lane::COUNT + lane::FIRST_BAND] as usize;
            let Some(glacier) = layer.glaciers[u].as_mut() else {
                continue;
            };
            for (j, b) in glacier.bands.iter_mut().enumerate() {
                let s = &state[(first + j) * BAND_STATE..(first + j + 1) * BAND_STATE];
                b.snow.swe = f64::from(s[0]);
                b.snow.liquid = f64::from(s[1]);
                b.snow.albedo = f64::from(s[2]);
                b.snow.t_acc = f64::from(s[3]);
                // A band whose ice the engine melted completely (its f32 ice amount) has melted
                // all of it: the year end must see no ice left, not an f32 rounding remainder.
                let ice_mm = b.ice_thickness_m * 1000.0 * ICE_DENSITY / WATER_DENSITY;
                b.ice_melt_year_mm = if s[4] >= ice_mm as f32 {
                    ice_mm
                } else {
                    f64::from(s[4])
                };
                // The temperature-index path never builds cold content; a vanished pack has none.
                b.snow.cold_content = 0.0;
            }
        }
    }

    /// The glacier fluxes and the snow water of every unit of `member` on one day (`out`: the
    /// day's outputs of all lanes); `None` for units without ice.
    pub fn day(
        &self,
        member: usize,
        units: usize,
        out: &[f32],
    ) -> Vec<Option<(GlacierFluxes, f64)>> {
        let mut day = vec![None; units];
        for (k, &(m, u)) in self.lane_unit.iter().enumerate() {
            if m != member {
                continue;
            }
            let o = &out[k * OUT..(k + 1) * OUT];
            let v = |i: usize| f64::from(o[i]);
            day[u] = Some((
                GlacierFluxes {
                    rain: v(0),
                    snowfall: v(1),
                    vapour: v(2),
                    snow_melt: v(3),
                    ice_melt: v(4),
                    runoff: v(5),
                    area_km2: v(6),
                },
                v(7),
            ));
        }
        day
    }
}
