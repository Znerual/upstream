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
//!
//! The soil store can be replaced by the layered soil of [`crate::soil`] (topsoil and
//! subsoil, infiltration excess, root uptake by depth) with [`Params::layers`].

use crate::soil::{self, SoilLayers};

/// Parameters of one land column. Units: mm, degrees C, days.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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
    /// Frozen-ground routine (see [`FrostParams`]); `None` switches it off, and the
    /// column is then identical to one without the routine. Not calibrated.
    pub frost: Option<FrostParams>,
    /// Layered soil (topsoil and subsoil, infiltration excess, root uptake by depth; see
    /// [`crate::soil`]); `None` keeps the single soil store of the HBV bucket, unchanged.
    pub layers: Option<SoilLayers>,
    /// Height bands of the unit for snow and rain (see [`HeightBand`]); empty: the unit's mean
    /// height only.
    #[serde(default)]
    pub bands: Vec<HeightBand>,
    /// Ground of the unit whose storage spills late (see [`LateGround`]); `None`: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late: Option<LateGround>,
}

/// Late ground: the share of a unit whose storage (debris, moraine, weathered rock above the tree
/// line) lets ordinary storms run off little and great ones a lot. The ground holds stores of
/// unequal size, so the part of it that is full is a power of the stored water (the distribution of
/// capacities of Moore 1985, Hydrological Sciences Journal 30, 273-297), and water that falls on
/// full ground runs off the same day (saturation excess above a storage threshold, Rogger et al.
/// 2012, Water Resources Research 48, W05544). `docs/research/flood-peaks.md`, section 29.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LateGround {
    /// Share of the unit's area, 0 to 1. At 0 the column is the one without late ground.
    pub share: f64,
    /// Water in the upper zone at which all late ground is full, mm.
    pub capacity_mm: f64,
    /// Exponent of the share of full ground, `(store / capacity)^shape`.
    pub shape: f64,
    /// Storage coefficient of the slow drainage in the place of `k1`, days.
    pub drainage_days: f64,
}

impl LateGround {
    /// Water that runs off when `inflow` (mm) meets a store of `stored` mm: the integral of the
    /// share of full ground over the filling, and everything above the capacity. Between 0 and
    /// `inflow`.
    pub fn spill(&self, stored: f64, inflow: f64) -> f64 {
        let capacity = self.capacity_mm.max(1e-9);
        let power = self.shape.max(0.0) + 1.0;
        let (from, to) = (stored.max(0.0), stored.max(0.0) + inflow.max(0.0));
        let part = |x: f64| (x.min(capacity) / capacity).powf(power) * capacity / power;
        let above = (to - capacity).max(0.0) - (from - capacity).max(0.0);
        (part(to) - part(from) + above).clamp(0.0, inflow.max(0.0))
    }
}

/// Late ground of a unit and its melt factor, mm per degree C per day (`None`: that of the unit's
/// parameter set).
pub type LateRow = (LateGround, Option<f64>);

/// Late ground of the units from a table
/// `unit,share,capacity_mm,shape,drainage_days,degree_day_factor` (`pipeline/late_ground.py`). The
/// last column is the melt factor of the late ground, mm per degree C per day; empty: that of the
/// unit's parameter set.
pub fn parse_late_ground(text: &str, units: usize) -> Result<Vec<Option<LateRow>>, String> {
    let mut out = vec![None; units];
    for (n, line) in text.lines().enumerate().skip(1) {
        let bad = |what: &str| format!("late ground, line {}: {what}", n + 1);
        let v: Vec<&str> = line.split(',').map(str::trim).collect();
        let [unit, share, capacity, shape, drainage, melt] = v[..] else {
            return Err(bad("expected 6 values"));
        };
        let number = |x: &str| x.parse::<f64>().map_err(|e| bad(&e.to_string()));
        let ground = LateGround {
            share: number(share)?,
            capacity_mm: number(capacity)?,
            shape: number(shape)?,
            drainage_days: number(drainage)?,
        };
        let melt = if melt.is_empty() {
            None
        } else {
            Some(number(melt)?)
        };
        let positive = |x: f64| x.is_finite() && x > 0.0;
        if !(0.0..=1.0).contains(&ground.share)
            || !positive(ground.capacity_mm)
            || !positive(ground.drainage_days)
            || !(ground.shape.is_finite() && ground.shape >= 0.0)
            || melt.is_some_and(|m| !positive(m))
        {
            return Err(bad("value out of range"));
        }
        let unit: usize = unit.parse().map_err(|_| bad("bad unit"))?;
        *out.get_mut(unit).ok_or_else(|| bad("no such unit"))? = Some((ground, melt));
    }
    Ok(out)
}

/// One height band of a unit: rain, snowfall and melt are computed at its own temperature and
/// precipitation; the soil below is shared by all bands.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HeightBand {
    /// Share of the unit's area (the shares sum to 1).
    pub share: f64,
    /// Air temperature less that of the unit, K.
    pub temperature_k: f64,
    /// Precipitation relative to that of the unit (mean 1 over the shares).
    pub precipitation: f64,
}

/// Constants of the continuous frozen-ground index (CFGI) of Molnau and Bissell (1983), with
/// the values used by Follum et al. (2018, Hydrology and Earth System Sciences 22, 2669-2688,
/// eq. 10). All are literature values, none is calibrated; see `docs/modules/soil-frost.md`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FrostParams {
    /// Daily decay of the index, dimensionless (0.97).
    pub decay: f64,
    /// Snow insulation coefficient on cooling days (air temperature below 0), per cm of snow
    /// depth (0.08).
    pub snow_k_cold: f64,
    /// Snow insulation coefficient on warming days, per cm of snow depth (0.5).
    pub snow_k_warm: f64,
    /// Bulk density of the snowpack that converts snow water equivalent to depth, kg per m3.
    pub snow_density: f64,
    /// Index below which the ground is thawed, degrees C days (56).
    pub thawed_below: f64,
    /// Index above which the ground is frozen, degrees C days (83).
    pub frozen_above: f64,
}

impl Default for FrostParams {
    fn default() -> Self {
        Self {
            decay: 0.97,
            snow_k_cold: 0.08,
            snow_k_warm: 0.5,
            snow_density: 250.0,
            thawed_below: 56.0,
            frozen_above: 83.0,
        }
    }
}

impl FrostParams {
    /// Frozen fraction of the ground for a frost index `index` (degrees C days): 0 below
    /// `thawed_below`, 1 above `frozen_above`, linear in the band where Molnau and Bissell
    /// found the state uncertain.
    pub fn frozen_fraction(&self, index: f64) -> f64 {
        ((index - self.thawed_below) / (self.frozen_above - self.thawed_below)).clamp(0.0, 1.0)
    }

    /// One day of the index: `F = A F_prev - T exp(-0.4 K D)` with `D` the snow depth in cm
    /// (snow water equivalent `swe_mm` over the bulk density), never below zero.
    pub fn advance(&self, index: f64, temperature: f64, swe_mm: f64) -> f64 {
        let depth_cm = swe_mm.max(0.0) / self.snow_density * 100.0;
        let k = if temperature < 0.0 {
            self.snow_k_cold
        } else {
            self.snow_k_warm
        };
        (self.decay * index - temperature * (-0.4 * k * depth_cm).exp()).max(0.0)
    }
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
            frost: None,
            layers: None,
            bands: Vec::new(),
            late: None,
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
    /// Gives the unit its late ground and, on that share, the melt factor of the late ground.
    pub fn set_late_ground(&mut self, (ground, melt): LateRow) {
        if let Some(melt) = melt {
            self.degree_day_factor += ground.share * (melt - self.degree_day_factor);
        }
        self.late = Some(ground);
    }

    /// Scales the precipitation that reaches the column, rain and snow alike (the regional water
    /// balance of a unit, `docs/modules/country.md`, 1.3).
    pub fn scale_precipitation(&mut self, factor: f64) {
        self.rain_correction *= factor;
        self.snow_correction *= factor;
    }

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
            frost: None,
            layers: None,
            bands: Vec::new(),
            late: None,
        }
    }

    /// Start state with the soil filled to `fill` of its capacity (both layers alike when the
    /// soil is layered) and `lower` mm in the lower zone.
    pub fn initial_state(&self, fill: f64, lower: f64) -> State {
        let (soil, subsoil) = match &self.layers {
            Some(layers) => {
                let (top, sub) = layers.capacities(self.field_capacity);
                (fill * top, fill * sub)
            }
            None => (fill * self.field_capacity, 0.0),
        };
        State {
            soil,
            subsoil,
            lower,
            ..State::default()
        }
    }
}

/// Water stores of one land column, mm.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct State {
    /// Snow water equivalent.
    pub snow: f64,
    /// Soil moisture; the topsoil when the soil is layered ([`Params::layers`]).
    pub soil: f64,
    /// Subsoil moisture of the layered soil; stays 0 in the single-store soil.
    pub subsoil: f64,
    /// Upper response zone (fast runoff and interflow).
    pub upper: f64,
    /// Lower response zone (groundwater feeding baseflow).
    pub lower: f64,
    /// Continuous frozen-ground index, degrees C days; stays 0 unless [`Params::frost`] is set.
    pub frost: f64,
    /// Snow of every height band, mm over the band ([`Params::bands`]); empty without bands.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub band_snow: Vec<f64>,
}

impl State {
    /// Total water stored in the column, mm.
    pub fn total(&self) -> f64 {
        self.snow + self.soil + self.subsoil + self.upper + self.lower
    }

    /// Water in the soil (both layers), mm.
    pub fn soil_total(&self) -> f64 {
        self.soil + self.subsoil
    }
}

/// Daily forcing for one column.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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
    /// Fast runoff: the surface runoff of the day plus the upper zone's outflow with `k0`.
    pub fast_runoff: f64,
    /// Part of `fast_runoff` that ran off at the surface and never entered the soil or the upper
    /// zone: infiltration and saturation excess, frozen ground, connected sealed surfaces.
    pub surface_runoff: f64,
    /// Part of `surface_runoff` that is rain above the infiltration capacity (Hortonian).
    pub infiltration_excess: f64,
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

/// Snow routine of one surface: linear rain/snow partition between `t_snow` and `t_rain`, then
/// degree-day melt of `snow` with `melt_scale` times the degree-day factor. Fills rain, snowfall
/// and melt of `f`.
fn snow_routine(params: &Params, snow: &mut f64, f: &mut Fluxes, p: f64, t: f64, melt_scale: f64) {
    let rain_fraction = if t >= params.t_rain {
        1.0
    } else if t <= params.t_snow {
        0.0
    } else {
        (t - params.t_snow) / (params.t_rain - params.t_snow)
    };
    f.rain = p * rain_fraction * params.rain_correction;
    f.snowfall = p * (1.0 - rain_fraction) * params.snow_correction;
    *snow += f.snowfall;
    if t > params.t_melt {
        f.melt = (params.degree_day_factor * melt_scale * (t - params.t_melt)).min(*snow);
        *snow -= f.melt;
    }
}

/// Snow of one day on a column or a land-cover tile: the unit's mean height, or every height band
/// ([`Params::bands`]) with its own pack. With bands `state.snow` is the mean of the packs over the
/// area; a mean changed from outside (a start value, a lever, a new land use) is spread over them in
/// proportion.
pub(crate) fn snow_day(
    params: &Params,
    state: &mut State,
    f: &mut Fluxes,
    p: f64,
    t: f64,
    melt_scale: f64,
) {
    let bands = &params.bands;
    if bands.is_empty() {
        return snow_routine(params, &mut state.snow, f, p, t, melt_scale);
    }
    let mean = |s: &[f64]| s.iter().zip(bands).map(|(s, b)| s * b.share).sum::<f64>();
    if state.band_snow.len() != bands.len() {
        state.band_snow = vec![state.snow; bands.len()];
    }
    let held = mean(&state.band_snow);
    if (held - state.snow).abs() > 1e-9 * held.max(1.0) {
        for s in &mut state.band_snow {
            *s = if held > 0.0 {
                *s * state.snow / held
            } else {
                state.snow
            };
        }
    }
    for (snow, band) in state.band_snow.iter_mut().zip(bands) {
        let mut own = Fluxes::default();
        snow_routine(
            params,
            snow,
            &mut own,
            p * band.precipitation,
            t + band.temperature_k,
            melt_scale,
        );
        f.rain += band.share * own.rain;
        f.snowfall += band.share * own.snowfall;
        f.melt += band.share * own.melt;
    }
    state.snow = mean(&state.band_snow);
}

/// Height bands of the units from a table `unit,share,temperature_k,precipitation`
/// (`pipeline/height_bands.py`): one list per unit, empty for a unit without rows.
pub fn parse_height_bands(text: &str, units: usize) -> Result<Vec<Vec<HeightBand>>, String> {
    let mut out = vec![Vec::new(); units];
    for (n, line) in text.lines().enumerate().skip(1) {
        let v = line
            .split(',')
            .map(|x| x.trim().parse::<f64>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("height bands, line {}: {e}", n + 1))?;
        let [unit, share, temperature_k, precipitation] = v[..] else {
            return Err(format!("height bands, line {}: expected 4 values", n + 1));
        };
        out.get_mut(unit as usize)
            .ok_or_else(|| format!("height bands, line {}: no unit {unit}", n + 1))?
            .push(HeightBand {
                share,
                temperature_k,
                precipitation,
            });
    }
    for (u, bands) in out.iter_mut().enumerate().filter(|(_, b)| !b.is_empty()) {
        let sum: f64 = bands.iter().map(|b| b.share).sum();
        if (sum - 1.0).abs() > 1e-3 || bands.iter().any(|b| b.share <= 0.0) {
            return Err(format!("height bands of unit {u}: shares sum to {sum}"));
        }
        for b in bands.iter_mut() {
            b.share /= sum;
        }
    }
    Ok(out)
}

/// Factors of a column's day that depend only on its parameters.
#[derive(Clone, Copy, Debug, Default)]
pub struct Factors {
    /// Shares of the three linear stores that drain in a day.
    drained: [f64; 3],
    /// Share of the upper zone of the late ground that drains in a day ([`Params::late`]).
    late: f64,
    layers: soil::LayerFactors,
}

impl Factors {
    pub fn of(params: &Params) -> Self {
        let mut out = Self::default();
        out.set_drainage(params);
        out.set_layers(params);
        out
    }

    /// Brings the shares of the response zones to `params`.
    pub fn set_drainage(&mut self, params: &Params) {
        self.drained = [params.k0, params.k1, params.k2].map(drained_fraction);
        self.late = (params.late.as_ref()).map_or(0.0, |l| drained_fraction(l.drainage_days));
    }

    /// Takes the shares of the response zones from the factors of the same unit.
    pub(crate) fn take_drainage(&mut self, of: &Self) {
        self.drained = of.drained;
        self.late = of.late;
    }

    /// Brings the factors of the layered soil to `params`.
    pub fn set_layers(&mut self, params: &Params) {
        if let Some(layers) = &params.layers {
            self.layers.update(layers);
        }
    }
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

    snow_day(params, state, &mut f, p, t, 1.0);
    update_frost(params, state, t);
    let liquid = f.rain + f.melt;
    soil_and_response(params, state, &mut f, liquid, forcing.pet, lower_zone);
    f
}

/// Advances the frozen-ground index of a column by one day, with the snow water equivalent
/// in `state.snow`. Does nothing when the routine is off. Call it once per day after the
/// snow routine and before [`soil_and_response`].
pub fn update_frost(params: &Params, state: &mut State, temperature: f64) {
    if let Some(frost) = &params.frost {
        state.frost = frost.advance(state.frost, temperature, state.snow);
    }
}

/// Frozen fraction of the column's ground, 0 when the routine is off.
pub fn frozen_fraction(params: &Params, state: &State) -> f64 {
    params
        .frost
        .as_ref()
        .map_or(0.0, |f| f.frozen_fraction(state.frost))
}

/// Soil and response routines for a given liquid input (rain plus snowmelt reaching the
/// ground), mm. Fills the soil, evapotranspiration, recharge and runoff fields of `f`.
/// Used by [`step_with`] and by callers that run their own snow model
/// ([`crate::snow`]). `f.rain` on entry is the rain part of `liquid` (the layered soil's
/// infiltration excess acts on rain only); the single-store soil does not read it.
pub fn soil_and_response(
    params: &Params,
    state: &mut State,
    f: &mut Fluxes,
    liquid: f64,
    pet: f64,
    lower_zone: bool,
) {
    let factors = Factors::of(params);
    soil_and_response_with(params, &factors, state, f, liquid, pet, lower_zone);
}

/// [`soil_and_response`] with the factors of `params` at hand.
pub fn soil_and_response_with(
    params: &Params,
    factors: &Factors,
    state: &mut State,
    f: &mut Fluxes,
    liquid: f64,
    pet: f64,
    lower_zone: bool,
) {
    // Frozen ground: the frozen share of the liquid input runs off at the surface instead of
    // entering the soil, and the same share of the percolation capacity is closed.
    let frozen = frozen_fraction(params, state);
    let mut surface = liquid * frozen;
    let liquid = liquid - surface;
    if let Some(layers) = &params.layers {
        // The frozen share of the rain ran off above; the rest meets the unfrozen surface.
        let rain = (f.rain.max(0.0) * (1.0 - frozen)).min(liquid.max(0.0));
        surface += soil::step(params, layers, &factors.layers, state, f, liquid, rain, pet);
    } else {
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
    }

    // Response routine: upper zone drains by fast runoff, interflow and percolation;
    // the lower zone drains by baseflow. On late ground the water that meets full stores runs off
    // at once, the threshold of the fast runoff is the capacity and the interflow is slow.
    if let Some(late) = params.late.as_ref().filter(|l| l.share > 0.0) {
        let spill = late.share * late.spill(state.upper, f.recharge);
        surface += spill;
        state.upper -= spill;
    }
    state.upper += f.recharge;
    f.percolation = (params.percolation * (1.0 - frozen)).min(state.upper);
    state.upper -= f.percolation;
    if lower_zone {
        state.lower += f.percolation;
    }

    let mut above = (state.upper - params.upper_threshold).max(0.0);
    let mut slow = factors.drained[1];
    if let Some(late) = params.late.as_ref().filter(|l| l.share > 0.0) {
        let full = (state.upper - late.capacity_mm).max(0.0);
        above += late.share * (full - above);
        slow += late.share * (factors.late - slow);
    }
    f.surface_runoff = surface;
    f.fast_runoff = above * factors.drained[0] + surface;
    state.upper -= f.fast_runoff - surface;
    f.interflow = state.upper * slow;
    state.upper -= f.interflow;
    if lower_zone {
        f.baseflow = state.lower * factors.drained[2];
        state.lower -= f.baseflow;
    }
}

/// Percolation capacity of a unit whose rocks are partly listed with a percolation capacity of
/// their own (the region's table per lithology class, for example free-draining sand and gravel),
/// mm per day: the donor's calibrated value on the unlisted share, the listed values on theirs,
/// `p = p_donor (1 - s) + s max(p_l, p_donor)` with `listed_share = s = sum_c s_c`,
/// `listed_mm_day = sum_c s_c p_c` and `p_l` its mean over the listed share (shares of the unit's
/// mapped cells): the listed rocks never percolate slower than the donor's own. A donor calibrated on loess
/// hills percolates at most a few tenths of a millimetre a day; carried to a gravel plain it turned
/// half of the seepage into interflow (docs/validation, round 2 of the water accuracy).
pub fn blended_percolation(donor_mm_day: f64, listed_share: f64, listed_mm_day: f64) -> f64 {
    let s = listed_share.clamp(0.0, 1.0);
    if s <= 0.0 {
        return donor_mm_day;
    }
    // Sand and gravel are never slower than the donor's own substrate.
    let listed = (listed_mm_day.max(0.0) / s).max(donor_mm_day);
    (donor_mm_day * (1.0 - s) + s * listed).max(0.0)
}

/// Percolation capacity per lithology class (`class,percolation_mm_day[,status,source]`; classes
/// not listed keep the donor's value).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PercolationTable {
    pub rows: Vec<(String, f64)>,
}

impl PercolationTable {
    /// Parses the CSV table (`#` comments, quoted fields allowed).
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'));
        let header = split_csv(lines.next().ok_or("percolation table: empty")?);
        let col = |n: &str| {
            header
                .iter()
                .position(|h| h == n)
                .ok_or(format!("percolation table: no column {n}"))
        };
        let (cc, cp) = (col("class")?, col("percolation_mm_day")?);
        let mut rows = Vec::new();
        for l in lines {
            let f = split_csv(l);
            let v: f64 = f
                .get(cp)
                .and_then(|x| x.parse().ok())
                .ok_or(format!("percolation table: bad value in {l:?}"))?;
            if !(0.0..=1000.0).contains(&v) {
                return Err(format!("percolation table: {v} out of range"));
            }
            rows.push((f.get(cc).cloned().unwrap_or_default(), v));
        }
        Ok(Self { rows })
    }

    /// Percolation capacity of a class, mm per day (`None`: not listed).
    pub fn get(&self, class: &str) -> Option<f64> {
        self.rows.iter().find(|(c, _)| c == class).map(|(_, v)| *v)
    }
}

/// Splits a CSV line at commas outside double quotes and removes the quotes.
fn split_csv(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut cur, mut quoted) = (String::new(), false);
    for ch in line.chars() {
        match ch {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(ch),
        }
    }
    out.push(cur.trim().to_string());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precipitation_factor_scales_rain_and_snow() {
        let plain = Params {
            rain_correction: 1.1,
            snow_correction: 1.4,
            ..Params::default()
        };
        let mut scaled = plain.clone();
        scaled.scale_precipitation(0.9);
        for temperature in [-10.0, 15.0] {
            let forcing = Forcing {
                precipitation: 20.0,
                temperature,
                pet: 0.0,
            };
            let gain = |params: &Params| {
                let mut state = State {
                    soil: 50.0,
                    ..State::default()
                };
                let start = state.total();
                let flux = step(params, &mut state, forcing);
                state.total() - start + flux.runoff() + flux.recharge
            };
            assert!((gain(&scaled) - 0.9 * gain(&plain)).abs() < 1e-9);
            assert!(gain(&plain) > 20.0);
        }
    }

    #[test]
    fn listed_rocks_take_their_own_percolation() {
        assert_eq!(blended_percolation(0.17, 0.0, 0.0), 0.17);
        // A donor that percolates faster than the listed rock keeps its value.
        assert!((blended_percolation(3.0, 0.5, 0.5 * 2.0) - 3.0).abs() < 1e-12);
        // Two thirds gravel at 4 mm/day: 0.17 / 3 + 2 * 4 / 3.
        let p = blended_percolation(0.17, 2.0 / 3.0, 2.0 / 3.0 * 4.0);
        assert!((p - (0.17 / 3.0 + 8.0 / 3.0)).abs() < 1e-12);
        let t = PercolationTable::parse(
            "# c\nclass,percolation_mm_day,status\n\"Quaternary: x, y\",4.0,estimated\n",
        )
        .unwrap();
        assert_eq!(t.get("Quaternary: x, y"), Some(4.0));
        assert_eq!(t.get("loess"), None);
    }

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
    fn frost_params() -> Params {
        Params {
            frost: Some(FrostParams::default()),
            ..Params::default()
        }
    }

    #[test]
    fn frost_index_follows_the_molnau_bissell_recursion() {
        // Constant -5 degrees C for 20 days without snow: F = 5 (1 - A^20) / (1 - A), A = 0.97.
        let frost = FrostParams::default();
        let mut index = 0.0;
        for _ in 0..20 {
            index = frost.advance(index, -5.0, 0.0);
        }
        let closed_form = 5.0 * (1.0 - 0.97f64.powi(20)) / (1.0 - 0.97);
        assert!(
            (index - closed_form).abs() < 1e-9,
            "{index} vs {closed_form}"
        );
        // Thresholds of Molnau and Bissell (1983): thawed below 56, frozen above 83.
        assert_eq!(frost.frozen_fraction(50.0), 0.0);
        assert_eq!(frost.frozen_fraction(90.0), 1.0);
        assert!((frost.frozen_fraction(69.5) - 0.5).abs() < 1e-12);
        assert!(frost.frozen_fraction(closed_form) > 0.6);
    }

    #[test]
    fn snow_cover_insulates_and_warm_days_thaw() {
        let frost = FrostParams::default();
        let (mut bare, mut covered) = (0.0, 0.0);
        for _ in 0..20 {
            bare = frost.advance(bare, -5.0, 0.0);
            covered = frost.advance(covered, -5.0, 100.0); // 100 mm SWE = 40 cm of snow
        }
        assert!(covered < 0.35 * bare, "covered {covered}, bare {bare}");
        let mut thawing = bare;
        for _ in 0..10 {
            thawing = frost.advance(thawing, 5.0, 0.0);
        }
        assert!(thawing == 0.0 || thawing < 0.4 * bare);
        assert!(frost.advance(0.0, 8.0, 0.0) == 0.0, "index never negative");
    }

    #[test]
    fn frozen_ground_sends_rain_to_the_surface_and_closes_percolation() {
        let wet = State {
            soil: 100.0,
            upper: 30.0,
            lower: 20.0,
            ..State::default()
        };
        let rain = Forcing {
            precipitation: 20.0,
            temperature: 4.0,
            pet: 0.0,
        };
        let mut open = wet.clone();
        let free = step(&frost_params(), &mut open, rain);
        let mut frozen = State {
            frost: 120.0,
            ..wet.clone()
        };
        let blocked = step(&frost_params(), &mut frozen, rain);
        assert!(blocked.fast_runoff > free.fast_runoff + 15.0);
        assert!(blocked.recharge < 1e-9 && blocked.percolation < 1e-9);
        assert!(
            frozen.soil <= wet.soil + 1e-12,
            "no water enters frozen soil"
        );
        // Water balance on the frozen day.
        let error = wet.total() + blocked.input()
            - blocked.evapotranspiration
            - blocked.runoff()
            - frozen.total();
        assert!(error.abs() < 1e-9, "balance error {error}");
    }

    #[test]
    fn frost_balances_and_keeps_stores_non_negative_over_ten_years() {
        let params = frost_params();
        let mut state = State {
            soil: 100.0,
            ..State::default()
        };
        let start = state.total();
        let (mut input, mut output, mut frozen_days) = (0.0, 0.0, 0);
        let mut rng = Lcg(42);
        for day in 0..3650 {
            let mut forcing = random_forcing(&mut rng, day);
            forcing.temperature -= 10.0; // a continental climate, so that the ground freezes
            let f = step(&params, &mut state, forcing);
            input += f.input();
            output += f.evapotranspiration + f.runoff();
            frozen_days += (frozen_fraction(&params, &state) > 0.0) as u32;
            assert!(state.soil >= 0.0 && state.upper >= -1e-12 && state.lower >= 0.0);
        }
        assert!(
            frozen_days > 20,
            "the routine must be active: {frozen_days}"
        );
        let error = start + input - output - state.total();
        assert!(error.abs() < 1e-6, "balance error {error} mm");
    }

    /// With the routine off, or on with thresholds that are never reached, every flux and
    /// store is bit-identical to the column without the routine.
    #[test]
    fn frost_off_is_bit_identical() {
        let off = Params::default();
        let never = Params {
            frost: Some(FrostParams {
                thawed_below: 1e30,
                frozen_above: 2e30,
                ..FrostParams::default()
            }),
            ..Params::default()
        };
        let (mut a, mut b) = (State::default(), State::default());
        let mut rng = Lcg(7);
        for day in 0..3650 {
            let forcing = random_forcing(&mut rng, day);
            let fa = step(&off, &mut a, forcing);
            let fb = step(&never, &mut b, forcing);
            assert_eq!(fa, fb, "day {day}");
            assert_eq!(
                (a.soil, a.upper, a.lower, a.snow),
                (b.soil, b.upper, b.lower, b.snow)
            );
        }
        assert_eq!(a.frost, 0.0);
    }

    #[test]
    fn height_bands_close_the_balance_and_hold_snow_longer_above() {
        let text = "unit,share,temperature_k,precipitation\n1,0.5,3.0,0.9\n1,0.5,-3.0,1.1\n";
        let bands = parse_height_bands(text, 2).unwrap();
        assert!(bands[0].is_empty());
        assert!(parse_height_bands("h\n0,0.5,0,1\n", 1).is_err());
        let params = Params {
            bands: bands[1].clone(),
            ..Params::default()
        };
        let (mut state, mut rng) = (params.initial_state(0.5, 50.0), Lcg(5));
        let (begin, mut net) = (state.total(), 0.0);
        let mut upper_longer = 0;
        for day in 0..3650 {
            let f = step(&params, &mut state, random_forcing(&mut rng, day));
            net += f.input() - f.evapotranspiration - f.runoff();
            upper_longer += usize::from(state.band_snow[0] == 0.0 && state.band_snow[1] > 0.0);
            if day == 2000 {
                // A lever takes half of the snow: both packs lose half.
                let before = state.band_snow.clone();
                net -= state.snow / 2.0;
                state.snow /= 2.0;
                let mut f = Fluxes::default();
                snow_day(&params, &mut state, &mut f, 0.0, -30.0, 1.0);
                for (a, b) in state.band_snow.iter().zip(&before) {
                    assert!((a - b / 2.0).abs() < 1e-9);
                }
            }
        }
        assert!((state.total() - begin - net).abs() < 1e-6);
        assert!(upper_longer > 100);
    }

    #[test]
    fn one_band_at_the_mean_height_is_the_column_without_bands() {
        let plain = Params::default();
        let banded = Params {
            bands: vec![HeightBand {
                share: 1.0,
                temperature_k: 0.0,
                precipitation: 1.0,
            }],
            ..Params::default()
        };
        let (mut a, mut b) = (
            plain.initial_state(0.5, 50.0),
            plain.initial_state(0.5, 50.0),
        );
        let mut rng = Lcg(9);
        for day in 0..2000 {
            let forcing = random_forcing(&mut rng, day);
            let (x, y) = (
                step(&plain, &mut a, forcing),
                step(&banded, &mut b, forcing),
            );
            assert_eq!(x, y);
        }
        assert_eq!(a.snow, b.snow);
    }

    fn late(share: f64) -> LateGround {
        LateGround {
            share,
            capacity_mm: 200.0,
            shape: 1.0,
            drainage_days: 45.0,
        }
    }

    /// Twenty years of a column with snow, storms and dry days: runoff per day and the end state.
    fn played(params: &Params) -> (Vec<f64>, State) {
        let mut state = params.initial_state(0.5, 50.0);
        let mut runoff = Vec::new();
        let begin = state.total();
        let (mut input, mut output) = (0.0, 0.0);
        for day in 0..7300 {
            let season = (day as f64 / 365.0 * std::f64::consts::TAU).cos();
            let forcing = Forcing {
                precipitation: if day % 5 < 2 {
                    (day * 37 % 71) as f64
                } else {
                    0.0
                },
                temperature: 4.0 - 10.0 * season,
                pet: 1.5 - 1.4 * season,
            };
            let f = step(params, &mut state, forcing);
            input += f.input();
            output += f.evapotranspiration + f.runoff();
            assert!(f.surface_runoff >= 0.0 && f.fast_runoff >= f.surface_runoff - 1e-12);
            assert!(state.upper >= 0.0 && state.lower >= 0.0 && state.soil >= 0.0);
            runoff.push(f.runoff());
        }
        assert!((begin + input - output - state.total()).abs() < 1e-8 * input);
        (runoff, state)
    }

    #[test]
    fn late_ground_closes_the_balance_and_a_share_of_zero_changes_no_bit() {
        for layers in [
            None,
            Some(SoilLayers {
                saturation_runoff_share: 0.25,
                ..SoilLayers::default()
            }),
        ] {
            let plain = Params {
                layers,
                ..Params::default()
            };
            let with = |share| {
                played(&Params {
                    late: Some(late(share)),
                    ..plain.clone()
                })
            };
            let none = played(&plain);
            assert_eq!(none, with(0.0));
            assert_ne!(none, with(0.5));
            with(1.0);
        }
    }

    #[test]
    fn late_ground_spills_a_growing_share_of_the_storm() {
        let l = late(1.0);
        // Shape 1 on an empty store: the square of the storm over twice the capacity.
        assert!((l.spill(0.0, 40.0) - 40.0 * 40.0 / 400.0).abs() < 1e-12);
        assert!((l.spill(0.0, 100.0) - 25.0).abs() < 1e-12);
        // A full store passes everything.
        assert!((l.spill(200.0, 30.0) - 30.0).abs() < 1e-12);
        assert!((l.spill(0.0, 300.0) - 200.0).abs() < 1e-9);
        assert_eq!(l.spill(50.0, 0.0), 0.0);
    }

    #[test]
    fn late_ground_table_and_saved_parameters() {
        let head = "unit,share,capacity_mm,shape,drainage_days,degree_day_factor\n";
        let rows = parse_late_ground(&format!("{head}1,0.5,200,1,45,4.8\n2,0.1,200,1,45,\n"), 3);
        let rows = rows.unwrap();
        assert_eq!(rows[0], None);
        assert_eq!(rows[2].unwrap().1, None);
        assert!(parse_late_ground(&format!("{head}0,1.5,200,1,45,\n"), 3).is_err());
        assert!(parse_late_ground(&format!("{head}3,0.5,200,1,45,\n"), 3).is_err());
        let mut p = Params::default();
        // Saved without the field: the parameters of a save made before late ground.
        let old = rmp_serde::to_vec_named(&p).unwrap();
        assert!(!old.windows(4).any(|w| w == b"late"));
        assert_eq!(rmp_serde::from_slice::<Params>(&old).unwrap(), p);
        p.set_late_ground(rows[1].unwrap());
        assert!((p.degree_day_factor - (2.5 + 4.8) / 2.0).abs() < 1e-12);
        let new = rmp_serde::to_vec_named(&p).unwrap();
        assert_eq!(rmp_serde::from_slice::<Params>(&new).unwrap(), p);
    }
}
