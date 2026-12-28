//! One land-cover tile: phenology, crop coefficient, canopy interception, CO2 effect on
//! evapotranspiration, impervious runoff, and the daily step of a tile's column.
//!
//! A tile is the share of a unit covered by one class. It runs the same snow, soil and
//! response routines as [`crate::land`] (the soil and response routine is called
//! unchanged), with these additions:
//!
//! - Evaporative demand is `Kc(day) * ET0 * co2_factor` instead of the reference `ET0`.
//!   `Kc` moves between the class's dormant and peak values with a phenology curve
//!   (FAO-56 crop-coefficient approach, Allen et al. 1998, chapter 6).
//! - Rain is intercepted by the canopy before it reaches the soil. Daily form of a Rutter or
//!   Gash canopy store: capacity `C = lai_storage * LAI(day)`; the loss of a rainy day is
//!   `C (1 - exp(-R / C))`, which is the whole rain for light showers and tends to `C` for
//!   heavy rain, plus the evaporation during rain `wet_evap_ratio * R` (Gash 1979,
//!   Quarterly Journal of the Royal Meteorological Society 105, 43-55; Rutter et al. 1971,
//!   Journal of Applied Ecology 8, 367-384). The canopy empties every day (storms of a day are
//!   lumped), so no canopy store enters the water balance; the capacity is an effective daily
//!   capacity and is scaled by one calibrated level. Intercepted water counts as
//!   evapotranspiration and is taken from the day's evaporative demand before the soil
//!   is asked to supply any.
//! - The impervious share of the tile passes all liquid input (rain plus melt) to fast runoff
//!   on the same day; the pervious share runs the column. A disconnected part of the impervious
//!   share (roofs and yards drained to soakaways, swales or permeable paving, a storm-water lever of
//!   the game) sends its water into the upper response zone of the pervious share instead: it
//!   leaves as interflow over days or percolates to the groundwater, as infiltration devices pass
//!   storm water below the root zone (`docs/modules/stormwater.md`).
//! - Rising CO2 lowers evapotranspiration through stomatal closure, with the reference-crop
//!   resistance adjustment of Yang et al. (2019, Nature Climate Change 9, 44-48). Milly and
//!   Dunne (2016, Nature Climate Change 6, 946-949) reach the same conclusion by a different
//!   route (potential evapotranspiration from available energy only, no resistance term).
//!   Interception evaporation is not stomata-controlled and is not reduced.
//!
//! Units: mm, mm per day, degrees C, kPa, m s-1, ppm.

use super::params::ClassParams;
use crate::land::{self, Fluxes, Forcing, State};

/// Phenology curve, 0 (dormant) to 1 (peak canopy): a cosine over the year with its maximum
/// on `peak_doy`.
pub fn phenology(day_of_year: u32, peak_doy: f64) -> f64 {
    let phase = (f64::from(day_of_year) - peak_doy + 182.625) / 365.25;
    0.5 * (1.0 - (std::f64::consts::TAU * phase).cos())
}

/// Crop coefficient of a class at a value of [`phenology`].
pub fn kc(class: &ClassParams, phenology: f64) -> f64 {
    class.kc_min + (class.kc_max - class.kc_min) * phenology
}

/// Leaf area index of a class at a value of [`phenology`], m2 m-2.
pub fn lai(class: &ClassParams, phenology: f64) -> f64 {
    class.lai_min + (class.lai_max - class.lai_min) * phenology
}

/// Daily interception loss in mm for rain `rain_mm`, canopy capacity `capacity_mm` and wet
/// evaporation ratio `ratio` (see the module header). Never exceeds the rain.
pub fn interception_mm(rain_mm: f64, capacity_mm: f64, ratio: f64) -> f64 {
    if rain_mm <= 0.0 {
        return 0.0;
    }
    let stored = if capacity_mm > 1e-9 {
        capacity_mm * (1.0 - (-rain_mm / capacity_mm).exp())
    } else {
        0.0
    };
    (stored + ratio.max(0.0) * rain_mm).min(rain_mm)
}

/// Ratio of reference evapotranspiration at CO2 concentration `ppm` to the value at the
/// reference concentration (Yang et al. 2019): the FAO-56 Penman-Monteith numerator does not
/// depend on surface resistance, so only the denominator changes,
/// `(D + g (1 + 0.34 u)) / (D + g (1 + u (0.34 + slope (C - C0) s)))` with the slope of the
/// resistance term, the wind `u` at 2 m, the psychrometric constant `g`, the slope `D` of the
/// saturation vapour pressure curve and the class sensitivity `s` (0 to 1). Clamped to 0.5 to
/// 1.5. The constants 0.34, slope 2.4e-4 per ppm and reference 300 ppm are verified against
/// eq. 2 of Yang et al. 2020 (HESS Discussions hess-2019-701, section 2.3), which restates the
/// Yang et al. 2019 derivation: `EP = (0.408 Rn* + g 900/(T+273) u D) / (D + g (1 + u (0.34 +
/// 2.4e-4 ([CO2] - 300))))`. The class sensitivity `s` is a game input, not a published value.
pub fn co2_factor(
    t_mean_c: f64,
    pressure_kpa: f64,
    wind_2m_ms: f64,
    ppm: f64,
    reference_ppm: f64,
    slope_per_ppm: f64,
    sensitivity: f64,
) -> f64 {
    let day = crate::pet::Resistance::new(t_mean_c, pressure_kpa, wind_2m_ms);
    co2_factor_at(&day, ppm, reference_ppm, slope_per_ppm, sensitivity)
}

/// [`co2_factor`] with the terms of the day's weather at hand, which all classes of a unit share.
pub fn co2_factor_at(
    day: &crate::pet::Resistance,
    ppm: f64,
    reference_ppm: f64,
    slope_per_ppm: f64,
    sensitivity: f64,
) -> f64 {
    day.co2_ratio(
        reference_ppm + (ppm - reference_ppm) * sensitivity,
        reference_ppm,
        slope_per_ppm,
    )
}

/// Snow and rain of a day when the snowpack is simulated outside the tile (the unit's snow
/// layer): all tiles of the unit then share it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExternalSnow {
    pub rain: f64,
    pub snowfall: f64,
    pub melt: f64,
    /// Liquid leaving the pack (rain that passed plus drained melt).
    pub outflow: f64,
    /// Water equivalent of the pack at the end of the day.
    pub water: f64,
}

/// Day-specific inputs of a tile step.
#[derive(Clone, Copy, Debug)]
pub struct TileDay {
    pub forcing: Forcing,
    /// [`phenology`] of the day.
    pub phenology: f64,
    /// Calibrated levels: crop coefficient and canopy capacity multipliers.
    pub kc_scale: f64,
    pub interception_scale: f64,
    /// CO2 factor of the class for the day (1 = none).
    pub co2_factor: f64,
    /// Melt-factor multiplier of the class relative to the reference mix.
    pub melt_factor_scale: f64,
    pub lower_zone: bool,
    /// Share of the impervious surface whose water infiltrates on site (0 to 1).
    pub disconnected: f64,
}

/// Advances one tile by one day. `params` already carries the tile's field capacity and
/// is used with the unit's calibrated values otherwise. `state.snow` is the tile's snow
/// store over the whole tile; `state.soil`, `upper` and `lower` are mm over the pervious
/// share. Returns fluxes in mm over the whole tile; the interception loss is included in
/// `evapotranspiration`.
pub fn step(
    params: &land::Params,
    class: &ClassParams,
    state: &mut State,
    day: &TileDay,
    external: Option<ExternalSnow>,
) -> Fluxes {
    step_with_sealed(
        params,
        &land::Factors::of(params),
        class,
        state,
        day,
        external,
    )
    .0
}

/// [`step`], also returning the runoff of the connected impervious share, mm over the tile
/// (part of the fast runoff). `factors` are those of `params`.
pub fn step_with_sealed(
    params: &land::Params,
    factors: &land::Factors,
    class: &ClassParams,
    state: &mut State,
    day: &TileDay,
    external: Option<ExternalSnow>,
) -> (Fluxes, f64) {
    let f = day.forcing;
    let mut out = Fluxes::default();
    let liquid_in = match external {
        None => {
            let p = f.precipitation.max(0.0);
            let t = f.temperature;
            let rain_fraction = if t >= params.t_rain {
                1.0
            } else if t <= params.t_snow {
                0.0
            } else {
                (t - params.t_snow) / (params.t_rain - params.t_snow)
            };
            out.rain = p * rain_fraction * params.rain_correction;
            out.snowfall = p * (1.0 - rain_fraction) * params.snow_correction;
            state.snow += out.snowfall;
            if t > params.t_melt {
                out.melt = (params.degree_day_factor * day.melt_factor_scale * (t - params.t_melt))
                    .min(state.snow);
                state.snow -= out.melt;
            }
            out.rain + out.melt
        }
        Some(s) => {
            out.rain = s.rain;
            out.snowfall = s.snowfall;
            out.melt = s.melt;
            state.snow = s.water;
            s.outflow
        }
    };

    land::update_frost(params, state, f.temperature);
    let pervious = 1.0 - class.impervious;
    // Disconnected impervious surfaces drain to soakaways: their water enters the upper
    // response zone of the pervious share before the response routine runs (no pervious area,
    // no soakaway).
    let disconnected = if pervious > 0.05 {
        day.disconnected.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let soaked = class.impervious * disconnected * liquid_in;
    if soaked > 0.0 {
        state.upper += soaked / pervious;
    }
    let capacity = day.interception_scale * class.lai_storage_mm * lai(class, day.phenology);
    let intercepted = interception_mm(out.rain, capacity, class.wet_evap_ratio).min(liquid_in);
    let demand = (day.kc_scale * kc(class, day.phenology) * f.pet.max(0.0) * day.co2_factor
        - intercepted)
        .max(0.0);

    // The rain part of the input reaching the soil (the layered soil's infiltration excess acts
    // on rain only).
    let mut column = Fluxes {
        rain: (out.rain - intercepted).clamp(0.0, liquid_in - intercepted),
        ..Fluxes::default()
    };
    land::soil_and_response_with(
        params,
        factors,
        state,
        &mut column,
        liquid_in - intercepted,
        demand,
        day.lower_zone,
    );
    out.evapotranspiration = pervious * (intercepted + column.evapotranspiration);
    out.recharge = pervious * column.recharge + soaked;
    out.percolation = pervious * column.percolation;
    let sealed = class.impervious * (1.0 - disconnected) * liquid_in;
    out.fast_runoff = sealed + pervious * column.fast_runoff;
    out.surface_runoff = sealed + pervious * column.surface_runoff;
    out.infiltration_excess = pervious * column.infiltration_excess;
    out.interflow = pervious * column.interflow;
    out.baseflow = pervious * column.baseflow;
    (out, sealed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(imp: f64) -> ClassParams {
        ClassParams {
            name: "x".into(),
            group: "x".into(),
            land: true,
            kc_min: 1.0,
            kc_max: 1.0,
            lai_min: 0.0,
            lai_max: 0.0,
            lai_storage_mm: 0.2,
            wet_evap_ratio: 0.0,
            root_depth_m: 1.0,
            albedo_free: 0.2,
            albedo_snow: 0.7,
            melt_scale: 1.0,
            impervious: imp,
            co2_sensitivity: 1.0,
            infiltration_factor: 1.0,
            root_beta: 0.966,
            compaction_exposure: 1.0,
        }
    }

    fn day(f: Forcing) -> TileDay {
        TileDay {
            forcing: f,
            phenology: phenology(100, 196.0),
            kc_scale: 1.0,
            interception_scale: 1.0,
            co2_factor: 1.0,
            melt_factor_scale: 1.0,
            lower_zone: true,
            disconnected: 0.0,
        }
    }

    #[test]
    fn phenology_peaks_on_the_peak_day_and_is_dormant_half_a_year_later() {
        assert!((phenology(196, 196.0) - 1.0).abs() < 1e-3);
        assert!(phenology(196 - 183, 196.0) < 1e-3);
    }

    #[test]
    fn interception_is_bounded_by_rain_and_saturates() {
        assert_eq!(interception_mm(0.0, 2.0, 0.1), 0.0);
        // Light rain is intercepted almost entirely, heavy rain loses about the capacity.
        assert!(interception_mm(0.2, 2.0, 0.0) > 0.18);
        let heavy = interception_mm(50.0, 2.0, 0.0);
        assert!((heavy - 2.0).abs() < 0.01);
        assert!(interception_mm(3.0, 100.0, 0.5) <= 3.0);
        // No canopy, no evaporation ratio: nothing is intercepted.
        assert_eq!(interception_mm(10.0, 0.0, 0.0), 0.0);
    }

    #[test]
    fn co2_factor_matches_a_hand_calculation() {
        // 15 C, sea level, u = 2 m/s, 600 ppm. Delta = 0.1098 kPa/K, gamma = 0.0674 kPa/K.
        let f = co2_factor(15.0, 101.3, 2.0, 600.0, 300.0, 2.4e-4, 1.0);
        let (d, g, u) = (0.1098, 0.000665 * 101.3, 2.0);
        let expect = (d + g * (1.0 + 0.34 * u)) / (d + g * (1.0 + u * (0.34 + 0.072)));
        assert!((f - expect).abs() < 2e-3, "{f} vs {expect}");
        assert!(f < 1.0 && f > 0.9);
        // No change at the reference concentration or with zero sensitivity.
        assert!((co2_factor(15.0, 101.3, 2.0, 300.0, 300.0, 2.4e-4, 1.0) - 1.0).abs() < 1e-12);
        assert!((co2_factor(15.0, 101.3, 2.0, 800.0, 300.0, 2.4e-4, 0.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn impervious_share_sheds_rain_directly_and_conserves_water() {
        let p = land::Params::default();
        let c = class(0.5);
        let mut state = State {
            soil: 50.0,
            ..State::default()
        };
        let before = state.total() * 0.5;
        let fl = Forcing {
            precipitation: 20.0,
            temperature: 12.0,
            pet: 2.0,
        };
        let o = step(&p, &c, &mut state, &day(fl), None);
        // Half of the rain runs off at once.
        assert!(o.fast_runoff >= 0.5 * o.rain - 1e-12);
        let after = state.total() * 0.5;
        let error = before + o.input() - o.evapotranspiration - o.runoff() - after;
        assert!(error.abs() < 1e-9, "balance error {error}");
    }

    #[test]
    fn interception_lowers_soil_input_and_counts_as_evapotranspiration() {
        let p = land::Params::default();
        let mut c = class(0.0);
        c.lai_min = 4.0;
        c.lai_max = 4.0;
        let fl = Forcing {
            precipitation: 3.0,
            temperature: 12.0,
            pet: 0.5,
        };
        let mut s = State::default();
        let o = step(&p, &c, &mut s, &day(fl), None);
        assert!(o.evapotranspiration > 0.5, "interception {o:?}");
        assert!((o.evapotranspiration - 0.8 * 1.0f64.min(3.0)).abs() < 1.0);
        let error = o.input() - o.evapotranspiration - o.runoff() - s.total();
        assert!(error.abs() < 1e-9);
    }

    #[test]
    fn without_canopy_and_with_unit_kc_the_tile_equals_the_land_column() {
        let p = land::Params::default();
        let c = class(0.0);
        let mut a = State {
            soil: 90.0,
            ..State::default()
        };
        let mut b = a.clone();
        for d in 0..400 {
            let fl = Forcing {
                precipitation: if d % 3 == 0 { 12.0 } else { 0.0 },
                temperature: 5.0 + 10.0 * (d as f64 / 58.0).sin(),
                pet: 1.5,
            };
            let reference = land::step(&p, &mut a, fl);
            let o = step(&p, &c, &mut b, &day(fl), None);
            assert!((reference.runoff() - o.runoff()).abs() < 1e-12);
            assert!((reference.evapotranspiration - o.evapotranspiration).abs() < 1e-12);
        }
        assert_eq!(a, b);
    }
}
