//! Daily conceptual land column: snow, soil moisture and runoff response.
//!
//! The structure follows the HBV family in the form of TUWmodel, which has been
//! calibrated and regionalised for several hundred Austrian catchments (Parajka et al.
//! 2007, Hydrological Processes 21, 435-446). It has a degree-day snow routine, a
//! nonlinear soil moisture store and a two-store runoff response. This is the v0
//! baseline: process-based versions (energy-balance snow, layered soil,
//! Penman-Monteith with vegetation classes) are validated against it later.
//!
//! The implementation is written from the published equations, not from TUWmodel code.
//! Two deliberate differences: outflows from the response stores use the exact
//! solution of a linear reservoir over one day (`1 - exp(-1/k)`), which keeps every
//! store non-negative for any parameter value; and within-cell routing is left to the
//! river network module.

/// Parameters of one land column. Units: mm, degrees C, days.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// Snow correction factor applied to snowfall (gauge undercatch), dimensionless.
    pub snow_correction: f64,
    /// Rain correction factor applied to rainfall (gauge undercatch), dimensionless.
    /// Wind-induced undercatch of liquid precipitation is typically a few percent up to
    /// about 15 % in exposed mountain sites (Sevruk 1985, WMO Instruments and Observing
    /// Methods Report 21; Goodison et al. 1998, WMO/TD-No. 872), smaller than for snow.
    pub rain_correction: f64,
    /// Degree-day melt factor, mm per degree C per day.
    pub degree_day_factor: f64,
    /// Air temperature above which all precipitation is rain, degrees C.
    pub t_rain: f64,
    /// Air temperature below which all precipitation is snow, degrees C.
    pub t_snow: f64,
    /// Air temperature above which snow melts, degrees C.
    pub t_melt: f64,
    /// Field capacity of the soil moisture store, mm.
    pub field_capacity: f64,
    /// Fraction of field capacity above which evapotranspiration is not limited.
    pub lp_ratio: f64,
    /// Nonlinearity of runoff generation from the soil store.
    pub beta: f64,
    /// Storage coefficient of fast surface runoff above `upper_threshold`, days.
    pub k0: f64,
    /// Storage coefficient of interflow from the upper zone, days.
    pub k1: f64,
    /// Storage coefficient of baseflow from the lower zone, days.
    pub k2: f64,
    /// Upper-zone storage above which fast runoff starts, mm.
    pub upper_threshold: f64,
    /// Maximum percolation from upper to lower zone, mm per day.
    pub percolation: f64,
}

impl Default for Params {
    /// Mid-range values inside the TUWmodel calibration ranges. Placeholders until the
    /// first catchment is calibrated.
    fn default() -> Self {
        Self {
            snow_correction: 1.1,
            rain_correction: 1.0,
            degree_day_factor: 2.5,
            t_rain: 2.0,
            t_snow: -1.0,
            t_melt: 0.0,
            field_capacity: 200.0,
            lp_ratio: 0.7,
            beta: 3.0,
            k0: 2.0,
            k1: 20.0,
            k2: 100.0,
            upper_threshold: 20.0,
            percolation: 2.0,
        }
    }
}

/// Parameter names in the order of [`Params::to_vec`], with calibration bounds.
///
/// Ranges follow the TUWmodel calibration ranges (Parajka et al. 2007, table I), plus a
/// rain correction factor (1.0 to 1.3, see [`Params::rain_correction`]), narrowed
/// at the lower end of `field_capacity` and `lp_ratio` so that the soil store never
/// divides by zero.
pub const PARAM_BOUNDS: [(&str, f64, f64); 14] = [
    ("snow_correction", 0.9, 1.5),
    ("degree_day_factor", 0.0, 5.0),
    ("t_rain", 1.0, 3.0),
    ("t_snow", -3.0, 1.0),
    ("t_melt", -2.0, 2.0),
    ("field_capacity", 50.0, 600.0),
    ("lp_ratio", 0.1, 1.0),
    ("beta", 0.0, 20.0),
    ("k0", 0.0, 2.0),
    ("k1", 2.0, 30.0),
    ("k2", 30.0, 250.0),
    ("upper_threshold", 1.0, 100.0),
    ("percolation", 0.0, 8.0),
    ("rain_correction", 1.0, 1.3),
];

impl Params {
    /// Parameters as a vector, in the order of [`PARAM_BOUNDS`].
    pub fn to_vec(&self) -> Vec<f64> {
        vec![
            self.snow_correction,
            self.degree_day_factor,
            self.t_rain,
            self.t_snow,
            self.t_melt,
            self.field_capacity,
            self.lp_ratio,
            self.beta,
            self.k0,
            self.k1,
            self.k2,
            self.upper_threshold,
            self.percolation,
            self.rain_correction,
        ]
    }

    /// Parameters from a vector in the order of [`PARAM_BOUNDS`].
    pub fn from_vec(v: &[f64]) -> Self {
        assert_eq!(v.len(), PARAM_BOUNDS.len(), "wrong number of parameters");
        Self {
            snow_correction: v[0],
            degree_day_factor: v[1],
            t_rain: v[2],
            t_snow: v[3],
            t_melt: v[4],
            field_capacity: v[5],
            lp_ratio: v[6],
            beta: v[7],
            k0: v[8],
            k1: v[9],
            k2: v[10],
            upper_threshold: v[11],
            percolation: v[12],
            rain_correction: v[13],
        }
    }
}

/// Water stores of one land column, mm.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Snow water equivalent.
    pub snow: f64,
    /// Soil moisture.
    pub soil: f64,
    /// Upper response zone (fast runoff and interflow).
    pub upper: f64,
    /// Lower response zone (groundwater feeding baseflow).
    pub lower: f64,
}

impl State {
    /// Total water stored in the column, mm.
    pub fn total(&self) -> f64 {
        self.snow + self.soil + self.upper + self.lower
    }
}

/// Daily forcing for one column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Forcing {
    /// Precipitation as measured, mm per day.
    pub precipitation: f64,
    /// Mean air temperature, degrees C.
    pub temperature: f64,
    /// Potential evapotranspiration, mm per day.
    pub pet: f64,
}

/// Fluxes of one day, mm per day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fluxes {
    pub rain: f64,
    /// Snowfall after the snow correction factor.
    pub snowfall: f64,
    pub melt: f64,
    pub evapotranspiration: f64,
    /// Water leaving the soil store towards the response zones.
    pub recharge: f64,
    pub percolation: f64,
    pub fast_runoff: f64,
    pub interflow: f64,
    pub baseflow: f64,
}

impl Fluxes {
    /// Water entering the column, after snow correction.
    pub fn input(&self) -> f64 {
        self.rain + self.snowfall
    }

    /// Total runoff leaving the column towards the river network.
    pub fn runoff(&self) -> f64 {
        self.fast_runoff + self.interflow + self.baseflow
    }
}

/// Fraction of a linear reservoir with storage coefficient `k` (days) that drains in one day.
fn drained_fraction(k: f64) -> f64 {
    1.0 - (-1.0 / k.max(f64::MIN_POSITIVE)).exp()
}

/// Advances one column by one day and returns the fluxes of that day.
pub fn step(params: &Params, state: &mut State, forcing: Forcing) -> Fluxes {
    step_with(params, state, forcing, true)
}

/// Like [`step`], but with `lower_zone == false` percolation leaves the column as
/// groundwater recharge (reported in [`Fluxes::percolation`]) instead of filling the
/// lower zone; baseflow then comes from an external aquifer model and is zero here.
pub fn step_with(params: &Params, state: &mut State, forcing: Forcing, lower_zone: bool) -> Fluxes {
    let mut f = Fluxes::default();
    let p = forcing.precipitation.max(0.0);
    let t = forcing.temperature;

    // Snow routine: linear rain/snow partition between t_snow and t_rain.
    let rain_fraction = if t >= params.t_rain {
        1.0
    } else if t <= params.t_snow {
        0.0
    } else {
        (t - params.t_snow) / (params.t_rain - params.t_snow)
    };
    f.rain = p * rain_fraction * params.rain_correction;
    f.snowfall = p * (1.0 - rain_fraction) * params.snow_correction;
    state.snow += f.snowfall;
    if t > params.t_melt {
        f.melt = (params.degree_day_factor * (t - params.t_melt)).min(state.snow);
        state.snow -= f.melt;
    }

    let liquid = f.rain + f.melt;
    soil_and_response(params, state, &mut f, liquid, forcing.pet, lower_zone);
    f
}

/// Soil and response routines for a given liquid input (rain plus snowmelt reaching the
/// ground), mm. Fills the soil, evapotranspiration, recharge and runoff fields of `f`.
/// Used by [`step_with`] and by callers that run their own snow model
/// ([`crate::snow`]).
pub fn soil_and_response(
    params: &Params,
    state: &mut State,
    f: &mut Fluxes,
    liquid: f64,
    pet: f64,
    lower_zone: bool,
) {
    // Soil routine: the share of liquid input that recharges the response zones
    // grows with soil wetness; whatever exceeds field capacity also recharges.
    let wetness = (state.soil / params.field_capacity).clamp(0.0, 1.0);
    f.recharge = liquid * wetness.powf(params.beta);
    state.soil += liquid - f.recharge;
    if state.soil > params.field_capacity {
        f.recharge += state.soil - params.field_capacity;
        state.soil = params.field_capacity;
    }
    let et_limit = (state.soil / (params.lp_ratio * params.field_capacity)).min(1.0);
    f.evapotranspiration = (pet.max(0.0) * et_limit).min(state.soil);
    state.soil -= f.evapotranspiration;

    // Response routine: upper zone drains by fast runoff, interflow and percolation;
    // the lower zone drains by baseflow.
    state.upper += f.recharge;
    f.percolation = params.percolation.min(state.upper);
    state.upper -= f.percolation;
    if lower_zone {
        state.lower += f.percolation;
    }

    let above = (state.upper - params.upper_threshold).max(0.0);
    f.fast_runoff = above * drained_fraction(params.k0);
    state.upper -= f.fast_runoff;
    f.interflow = state.upper * drained_fraction(params.k1);
    state.upper -= f.interflow;
    if lower_zone {
        f.baseflow = state.lower * drained_fraction(params.k2);
        state.lower -= f.baseflow;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Small deterministic generator so tests need no dependency.
    struct Lcg(u64);

    impl Lcg {
        fn next_unit(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    fn random_forcing(rng: &mut Lcg, day: usize) -> Forcing {
        let season = (day as f64 / 365.0 * std::f64::consts::TAU).sin();
        let wet = rng.next_unit() < 0.4;
        Forcing {
            precipitation: if wet {
                40.0 * rng.next_unit().powi(2)
            } else {
                0.0
            },
            temperature: 8.0 - 12.0 * season.cos() + 6.0 * (rng.next_unit() - 0.5),
            pet: (2.0 - 2.0 * season.cos()).max(0.0) * rng.next_unit() * 2.0,
        }
    }

    #[test]
    fn water_balance_closes_over_ten_years() {
        let params = Params::default();
        let mut state = State {
            soil: 100.0,
            ..State::default()
        };
        let start = state.total();
        let (mut input, mut output) = (0.0, 0.0);
        let mut rng = Lcg(42);
        for day in 0..3650 {
            let f = step(&params, &mut state, random_forcing(&mut rng, day));
            input += f.input();
            output += f.evapotranspiration + f.runoff();
        }
        let error = start + input - output - state.total();
        assert!(error.abs() < 1e-6, "balance error {error} mm");
    }

    #[test]
    fn stores_never_go_negative_with_extreme_parameters() {
        let params = Params {
            k0: 0.01,
            k1: 0.01,
            k2: 0.01,
            percolation: 500.0,
            ..Params::default()
        };
        let mut state = State::default();
        let mut rng = Lcg(7);
        for day in 0..2000 {
            step(&params, &mut state, random_forcing(&mut rng, day));
            assert!(state.snow >= 0.0 && state.soil >= 0.0, "{state:?}");
            assert!(state.upper >= 0.0 && state.lower >= 0.0, "{state:?}");
        }
    }

    #[test]
    fn cold_precipitation_accumulates_as_snow() {
        let params = Params::default();
        let mut state = State::default();
        let f = step(
            &params,
            &mut state,
            Forcing {
                precipitation: 10.0,
                temperature: -5.0,
                pet: 0.0,
            },
        );
        assert_eq!(f.rain, 0.0);
        assert!((state.snow - 11.0).abs() < 1e-12, "snow {}", state.snow);
        assert_eq!(f.runoff(), 0.0);
    }

    #[test]
    fn melt_is_limited_by_degree_days_and_by_the_snowpack() {
        let params = Params::default();
        let mut state = State {
            snow: 100.0,
            ..State::default()
        };
        let f = step(
            &params,
            &mut state,
            Forcing {
                precipitation: 0.0,
                temperature: 4.0,
                pet: 0.0,
            },
        );
        assert!((f.melt - 10.0).abs() < 1e-12, "melt {}", f.melt);

        let mut thin = State {
            snow: 3.0,
            ..State::default()
        };
        let f = step(
            &params,
            &mut thin,
            Forcing {
                precipitation: 0.0,
                temperature: 10.0,
                pet: 0.0,
            },
        );
        assert!((f.melt - 3.0).abs() < 1e-12 && thin.snow == 0.0);
    }

    #[test]
    fn dry_soil_absorbs_rain_and_wet_soil_sheds_it() {
        let params = Params::default();
        let rain = Forcing {
            precipitation: 20.0,
            temperature: 15.0,
            pet: 0.0,
        };

        let mut dry = State {
            soil: 10.0,
            ..State::default()
        };
        let dry_flux = step(&params, &mut dry, rain);
        let mut wet = State {
            soil: 190.0,
            ..State::default()
        };
        let wet_flux = step(&params, &mut wet, rain);

        assert!(
            dry_flux.recharge < 0.01 * 20.0,
            "dry recharge {}",
            dry_flux.recharge
        );
        assert!(
            wet_flux.recharge > 0.5 * 20.0,
            "wet recharge {}",
            wet_flux.recharge
        );
    }

    #[test]
    fn evapotranspiration_is_reduced_in_dry_soil() {
        let params = Params::default();
        let hot = Forcing {
            precipitation: 0.0,
            temperature: 25.0,
            pet: 5.0,
        };
        let mut moist = State {
            soil: 180.0,
            ..State::default()
        };
        let mut dry = State {
            soil: 28.0,
            ..State::default()
        };
        let moist_et = step(&params, &mut moist, hot).evapotranspiration;
        let dry_et = step(&params, &mut dry, hot).evapotranspiration;
        assert!((moist_et - 5.0).abs() < 1e-12);
        assert!((dry_et - 1.0).abs() < 1e-12, "dry ET {dry_et}");
    }

    #[test]
    fn baseflow_recedes_exponentially_without_input() {
        let params = Params::default();
        let mut state = State {
            lower: 100.0,
            ..State::default()
        };
        let calm = Forcing {
            precipitation: 0.0,
            temperature: 10.0,
            pet: 0.0,
        };
        let first = step(&params, &mut state, calm).baseflow;
        let second = step(&params, &mut state, calm).baseflow;
        let expected_ratio = (-1.0 / params.k2).exp();
        assert!((second / first - expected_ratio).abs() < 1e-12);
    }

    #[test]
    fn without_lower_zone_percolation_leaves_the_column() {
        let params = Params::default();
        let mut state = State {
            soil: 190.0,
            upper: 40.0,
            ..State::default()
        };
        let start = state.total();
        let forcing = Forcing {
            precipitation: 20.0,
            temperature: 12.0,
            pet: 1.0,
        };
        let f = step_with(&params, &mut state, forcing, false);
        assert!(f.percolation > 0.0 && f.baseflow == 0.0 && state.lower == 0.0);
        let error =
            start + f.input() - f.evapotranspiration - f.runoff() - f.percolation - state.total();
        assert!(error.abs() < 1e-9, "balance error {error}");
    }
}
