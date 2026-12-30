//! Layered soil: a topsoil and a subsoil store per land column, infiltration excess from the
//! topsoil surface, saturation excess from the wet root zone, and root water uptake by depth.
//!
//! Replaces the single soil store of [`crate::land`] when [`crate::land::Params::layers`] is
//! set; with `None` the column is the HBV bucket, unchanged. Full description, sources and
//! the calibration in `docs/modules/soil.md`. Units: mm, mm per day, m, dimensionless shares.
//!
//! Processes, in the order of a day:
//!
//! 1. **Infiltration excess** (Hortonian runoff) of rain on the topsoil surface. Within a
//!    rain day the intensity is taken as exponentially distributed with mean `P / D` (`P`
//!    the day's rain, `D` the hours with rain), the standard storm-intensity model of the
//!    derived-distribution approach (Eagleson 1978, Water Resources Research 14, 713-721).
//!    With an infiltration capacity `f` (mm/h) the expected excess is
//!    `E[(i - f)+] D = P exp(-f D / P)`; only the daily capacity `F = f D` (mm/day) is used,
//!    so `surface = P exp(-F / P)`. `F` is the calibrated capacity of the reference surface
//!    times a land-use factor (forest soils with macropores infiltrate several times more than
//!    pasture or cropland: Ilstedt et al. 2007, Forest Ecology and Management 251, 45-51),
//!    times `10^(-d c)` for a compaction share `c` (0 to 1): heavy-machinery traffic lowers the
//!    saturated conductivity of the topsoil by about one order of magnitude, `d = 1` (Alaoui,
//!    Lipiec and Gerke 2011, Soil and Tillage Research 115-116, 1-15), times a water
//!    repellency factor that lowers `F` on a dry topsoil (below a critical wetness soils turn
//!    water repellent: Doerr, Shakesby and Walsh 2000, Earth-Science Reviews 51, 33-65; Doerr
//!    and Thomas 2000, Journal of Hydrology 231-232, 134-147). Snowmelt infiltrates at the low
//!    rates of melt and is not subject to the excess.
//! 2. **Saturation excess** (variable contributing area): of the infiltrated water the share
//!    `w^beta` recharges the response zones, `w` the wetness of the whole root zone, as in the
//!    HBV soil routine (Bergstroem 1995, in Singh (ed.), Computer Models of Watershed Hydrology,
//!    443-476); the rest enters the topsoil.
//! 3. **Percolation between the layers**: water above the topsoil capacity drains into the
//!    subsoil, water above the subsoil capacity leaves as recharge (cascade of stores filled
//!    to field capacity, as the soil layers of SWAT, Neitsch et al. 2011, Soil and Water
//!    Assessment Tool Theoretical Documentation 2009, section 2:3.2, and of HYPE, Lindstroem et
//!    al. 2010, Hydrology Research 41, 295-319). Recharge feeds the existing response zones
//!    and through them the aquifer or the karst stores.
//! 4. **Root water uptake by depth**: the roots of the column are distributed with the
//!    cumulative fraction `Y(d) = 1 - b^d` (`d` in cm; Gale and Grigal 1987; `b` per vegetation
//!    type from Jackson et al. 1996, Oecologia 108, 389-411). Each layer's stress factor is
//!    `min(1, S / (lp C))` as in the bucket; the uptake is compensated after Jarvis (1989,
//!    Journal of Hydrology 111, 107-117): with the weighted stress index
//!    `omega = r1 f1 + r2 f2`, actual evapotranspiration is `PET min(1, omega / omega_c)`,
//!    taken from the layers in proportion to `r_i f_i`. A wet subsoil under deep roots keeps
//!    transpiration going when the topsoil has dried; `omega_c = 1` is uncompensated uptake.
//!
//! With an infinite infiltration capacity, `omega_c = 1` and roots distributed like the
//! storage, the layered column partitions input exactly as the bucket and evaporates the
//! same as long as both layers are equally wet (test `nests_the_bucket`).

use crate::land::{Fluxes, Params, State};

/// Calibrated parameters of the layered soil: names and bounds for the optimiser, in the order
/// of [`SoilLayers::calibrated`].
pub const LAYER_BOUNDS: [(&str, f64, f64); 3] = [
    // Share of the field capacity of the reference root zone that lies in the topsoil.
    ("topsoil_share", 0.1, 0.6),
    // Infiltration capacity of the reference surface (pasture), mm/day: 24 f of the hourly step,
    // f D of the daily formula. The upper bound is 75 mm/h: pastures in the Stubai Valley shed 0.18
    // of a simulated storm of 90 mm/h on average, so 74 mm/h infiltrated (Leitinger et al. 2010,
    // Journal of Hydrology 385, 95-104). The bound of 500 mm/day held until 2026-12-15 is 21 mm/h on
    // the hourly step, a bound of the daily formula (D about 7 wet hours) read with D = 24.
    ("infiltration_capacity_mm", 10.0, 1800.0),
    // Critical stress index of compensated root water uptake (Jarvis 1989), dimensionless.
    ("uptake_critical", 0.3, 1.0),
];

/// Name of the optional fixed share of saturation excess in parameter files
/// ([`SoilLayers::saturation_runoff_share`], 0 when absent). Daily discharge does not identify it
/// (`docs/modules/soil.md`), so it is not calibrated. Physical range 0 to 0.5: the share of new water
/// at the flood peak was 0.46 to 0.50 on average in the Hydrological Open Air Laboratory
/// Petzenkirchen, Lower Austria (Szeles et al. 2024, EGU24-20344), all surface paths together.
pub const SATURATION_SHARE: &str = "saturation_runoff_share";

/// Name of the switch in parameter files: `soil_layers = 1` selects the layered soil.
pub const SWITCH: &str = "soil_layers";

/// Parameters of the layered soil of one column.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SoilLayers {
    /// Share of the reference field capacity held by the topsoil (calibrated).
    pub topsoil_share: f64,
    /// Daily infiltration capacity `F` of the reference surface without compaction, mm/day
    /// (calibrated).
    pub infiltration_capacity_mm: f64,
    /// Critical stress index `omega_c` of compensated uptake, 0 to 1 (calibrated).
    pub uptake_critical: f64,
    /// Rooting depth of the column, m (a land-cover class sets its own).
    pub root_depth_m: f64,
    /// Rooting depth the field capacity refers to (the reference mix of the basin), m. The
    /// topsoil is `topsoil_share` of it, whatever the vegetation.
    pub reference_root_depth_m: f64,
    /// Root distribution coefficient `b` of `Y(d) = 1 - b^d`, `d` in cm (Jackson et al. 1996).
    pub root_beta: f64,
    /// Infiltration capacity of the column's surface relative to the reference surface.
    pub infiltration_factor: f64,
    /// Compacted share of the surface, 0 (none) to 1 (fully compacted); a game lever.
    pub compaction: f64,
    /// Compacted share that the calibrated capacity refers to (the compaction of the calibration
    /// period), 0 to 1; the capacity is scaled by `10^(-d (compaction - compaction_reference))`,
    /// so a surface less compacted than in the calibration period infiltrates more. 0 (default)
    /// keeps the absolute reading.
    pub compaction_reference: f64,
    /// Orders of magnitude by which full compaction lowers the infiltration capacity.
    pub compaction_decades: f64,
    /// Share of the rain on the saturated contributing area (`w^beta`) that runs off over the
    /// surface instead of entering the upper response zone, 0 to 1.
    pub saturation_runoff_share: f64,
    /// Largest relative loss of infiltration capacity of a dry, water-repellent topsoil, 0 to 1.
    pub repellency: f64,
    /// Topsoil wetness (store over capacity) below which repellency sets in, 0 to 1.
    pub repellency_wetness: f64,
    /// Shares of the day's rain in each hour (sum 1) when the unit runs the sub-daily step
    /// ([`crate::subdaily`]): the infiltration excess is then the hourly rain above the hourly
    /// capacity `F / 24` instead of the daily expectation. `None`: the daily formula.
    pub rain_hours: Option<[f64; 24]>,
}

impl Default for SoilLayers {
    /// Mid-range calibrated values and the literature constants of the module header:
    /// rooting depth 1 m, `b = 0.966` (the mean of all biomes, Jackson et al. 1996, table 1),
    /// one order of magnitude for full compaction (Alaoui et al. 2011). The repellency
    /// constants (half the capacity at a dry topsoil, onset at 40 % of the topsoil capacity)
    /// are estimates after Doerr and Thomas (2000), whose forest soils lost their repellency
    /// above about 28 % volumetric water content.
    fn default() -> Self {
        Self {
            topsoil_share: 0.3,
            infiltration_capacity_mm: 100.0,
            uptake_critical: 0.7,
            root_depth_m: 1.0,
            reference_root_depth_m: 1.0,
            root_beta: 0.966,
            infiltration_factor: 1.0,
            compaction: 0.0,
            compaction_reference: 0.0,
            compaction_decades: 1.0,
            saturation_runoff_share: 0.0,
            repellency: 0.5,
            repellency_wetness: 0.4,
            rain_hours: None,
        }
    }
}

impl SoilLayers {
    /// The calibrated values in the order of [`LAYER_BOUNDS`].
    pub fn calibrated(&self) -> Vec<f64> {
        vec![
            self.topsoil_share,
            self.infiltration_capacity_mm,
            self.uptake_critical,
        ]
    }

    /// Sets the calibrated values from a slice in the order of [`LAYER_BOUNDS`].
    pub fn set_calibrated(&mut self, v: &[f64]) {
        assert_eq!(
            v.len(),
            LAYER_BOUNDS.len(),
            "wrong number of soil parameters"
        );
        self.topsoil_share = v[0];
        self.infiltration_capacity_mm = v[1];
        self.uptake_critical = v[2];
    }

    /// The layered soil named in a parameter file (`soil_layers = 1` plus the calibrated
    /// values, defaults for missing ones), or `None` when the switch is absent or 0.
    pub fn from_named(get: impl Fn(&str) -> Option<f64>) -> Option<Self> {
        if get(SWITCH).is_none_or(|v| v < 0.5) {
            return None;
        }
        let mut layers = Self::default();
        let values: Vec<f64> = LAYER_BOUNDS
            .iter()
            .zip(layers.calibrated())
            .map(|((name, _, _), d)| get(name).unwrap_or(d))
            .collect();
        layers.set_calibrated(&values);
        layers.saturation_runoff_share = get(SATURATION_SHARE).unwrap_or(0.0).clamp(0.0, 1.0);
        Some(layers)
    }

    /// `name = value` lines of the switch and the calibrated values for a parameter file.
    pub fn to_named(&self) -> String {
        let mut text = format!("{SWITCH} = 1\n");
        for ((name, _, _), v) in LAYER_BOUNDS.iter().zip(self.calibrated()) {
            text.push_str(&format!("{name} = {v:.4}\n"));
        }
        text.push_str(&self.fixed_named());
        text
    }

    /// Parameter-file lines of the values that are set but not calibrated (the share of
    /// saturation excess when it is in use).
    pub fn fixed_named(&self) -> String {
        if self.saturation_runoff_share > 0.0 {
            format!("{SATURATION_SHARE} = {}\n", self.saturation_runoff_share)
        } else {
            String::new()
        }
    }

    /// Capacities of the topsoil and the subsoil, mm, for a column with field capacity `fc`.
    /// The topsoil holds `topsoil_share` of the reference field capacity: a column with deeper
    /// roots (larger `fc` in proportion to its rooting depth) has the same topsoil and more
    /// subsoil. The topsoil never takes more than 90 % of the column.
    pub fn capacities(&self, fc: f64) -> (f64, f64) {
        let fc = fc.max(1e-9);
        let scale = (self.root_depth_m / self.reference_root_depth_m.max(1e-9)).max(1e-9);
        let top = (self.topsoil_share * fc / scale).clamp(1e-9, 0.9 * fc);
        (top, fc - top)
    }

    /// Share of the roots in the topsoil: `Y(z1) / Y(z)` with `z1` the topsoil depth and `z`
    /// the rooting depth, 1 when the roots end in the topsoil.
    pub fn topsoil_root_fraction(&self) -> f64 {
        let z1 = 100.0 * self.topsoil_share * self.reference_root_depth_m;
        let z = 100.0 * self.root_depth_m;
        if z <= z1 {
            return 1.0;
        }
        let b = self.root_beta.clamp(1e-6, 1.0 - 1e-9);
        ((1.0 - b.powf(z1)) / (1.0 - b.powf(z))).clamp(0.0, 1.0)
    }

    /// Daily infiltration capacity of the surface, mm/day, at topsoil wetness `w1` (0 to 1).
    pub fn infiltration_capacity(&self, w1: f64) -> f64 {
        self.infiltration_capacity_at(w1, 10f64.powf(self.compaction_exponent()))
    }

    /// Decades by which the compaction raises the infiltration capacity.
    fn compaction_exponent(&self) -> f64 {
        -self.compaction_decades
            * (self.compaction.clamp(0.0, 1.0) - self.compaction_reference.clamp(0.0, 1.0))
    }

    fn infiltration_capacity_at(&self, w1: f64, compaction: f64) -> f64 {
        let dry = if self.repellency_wetness > 0.0 {
            (1.0 - w1 / self.repellency_wetness).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (self.infiltration_capacity_mm
            * self.infiltration_factor
            * compaction
            * (1.0 - self.repellency.clamp(0.0, 1.0) * dry))
            .max(0.0)
    }
}

/// Factors of [`step`] that depend only on the parameters of the layers, with what they were made
/// from: a column with the same values takes them over.
#[derive(Clone, Copy, Debug, Default)]
pub struct LayerFactors {
    /// [`SoilLayers::topsoil_root_fraction`] and its four parameters.
    roots: f64,
    roots_of: Option<[f64; 4]>,
    /// Factor of the compaction on the infiltration capacity and its exponent.
    compaction: f64,
    compaction_of: Option<f64>,
}

impl LayerFactors {
    /// Brings the factors to the parameters `layers`.
    pub fn update(&mut self, layers: &SoilLayers) {
        let roots_of = [
            layers.topsoil_share,
            layers.reference_root_depth_m,
            layers.root_depth_m,
            layers.root_beta,
        ];
        if self.roots_of != Some(roots_of) {
            self.roots = layers.topsoil_root_fraction();
            self.roots_of = Some(roots_of);
        }
        let exponent = layers.compaction_exponent();
        if self.compaction_of != Some(exponent) {
            self.compaction = 10f64.powf(exponent);
            self.compaction_of = Some(exponent);
        }
    }
}

/// Infiltration excess of a day's rain `rain` (mm) on a surface with daily infiltration
/// capacity `capacity` (mm/day): `rain exp(-capacity / rain)` (module header, step 1).
pub fn infiltration_excess(rain: f64, capacity: f64) -> f64 {
    if rain <= 0.0 {
        return 0.0;
    }
    rain * (-capacity.max(0.0) / rain).exp()
}

/// Infiltration excess of a day's rain `rain` (mm) falling in the hourly shares `shares` on a
/// surface with daily capacity `capacity` (mm/day): `sum (rain s_h - capacity / 24)+`. With the
/// rain spread as exponentially distributed intensities over 24 hours its expectation is the
/// daily formula [`infiltration_excess`] (Eagleson 1978 with `D = 24`); the cascade's bursts give
/// more.
pub fn hourly_infiltration_excess(rain: f64, shares: &[f64; 24], capacity: f64) -> f64 {
    if rain <= 0.0 {
        return 0.0;
    }
    let f = capacity.max(0.0) / 24.0;
    shares.iter().map(|s| (rain * s - f).max(0.0)).sum()
}

/// Moves water above the topsoil capacity into the subsoil and returns the water above the
/// subsoil capacity, which leaves the soil as recharge.
fn cascade(state: &mut State, top: f64, sub: f64) -> f64 {
    if state.soil > top {
        state.subsoil += state.soil - top;
        state.soil = top;
    }
    let mut out = 0.0;
    if state.subsoil > sub {
        out = state.subsoil - sub;
        state.subsoil = sub;
    }
    out
}

/// One day of the layered soil for a liquid input `liquid` (mm, rain plus melt reaching the
/// ground) of which `rain` is rain, and the evaporative demand `pet` (mm). `state.soil` is the
/// topsoil and `state.subsoil` the subsoil. Sets `f.recharge` and `f.evapotranspiration` and
/// returns the surface runoff of the day (mm), the infiltration excess (also in
/// `f.infiltration_excess`) and the saturation excess, which the caller adds to the fast runoff.
/// `factors` are those of `layers`.
#[allow(clippy::too_many_arguments)]
pub fn step(
    params: &Params,
    layers: &SoilLayers,
    factors: &LayerFactors,
    state: &mut State,
    f: &mut Fluxes,
    liquid: f64,
    rain: f64,
    pet: f64,
) -> f64 {
    let fc = params.field_capacity.max(1e-9);
    let (top, sub) = layers.capacities(fc);
    let liquid = liquid.max(0.0);
    // A state set from outside (a start value, a land-use change) may exceed a layer.
    let mut recharge = cascade(state, top, sub);

    let w1 = (state.soil / top).clamp(0.0, 1.0);
    let capacity = layers.infiltration_capacity_at(w1, factors.compaction);
    let rain = rain.clamp(0.0, liquid);
    let excess = match &layers.rain_hours {
        Some(shares) => hourly_infiltration_excess(rain, shares, capacity),
        None => infiltration_excess(rain, capacity),
    }
    .min(liquid);
    let infiltrated = liquid - excess;
    let wetness = ((state.soil + state.subsoil) / fc).clamp(0.0, 1.0);
    let contributing = wetness.powf(params.beta);
    let direct = infiltrated * contributing;
    // Saturation excess: rain on the contributing area that stays on the surface.
    let saturation = if layers.saturation_runoff_share > 0.0 {
        // Late ground has no fixed share: its runoff grows with its store (`land::LateGround`).
        let late = params.late.as_ref().map_or(0.0, |l| l.share);
        layers.saturation_runoff_share.min(1.0)
            * (1.0 - late)
            * contributing
            * (rain - excess).clamp(0.0, infiltrated)
    } else {
        0.0
    };
    recharge += direct - saturation;
    state.soil += infiltrated - direct;
    recharge += cascade(state, top, sub);

    // Root water uptake, compensated after Jarvis (1989).
    let r1 = factors.roots;
    let r2 = 1.0 - r1;
    let stress = |s: f64, c: f64| (s / (params.lp_ratio * c).max(1e-9)).clamp(0.0, 1.0);
    let (f1, f2) = (stress(state.soil, top), stress(state.subsoil, sub));
    let omega = r1 * f1 + r2 * f2;
    let (mut e1, mut e2) = (0.0, 0.0);
    if omega > 0.0 {
        let actual = pet.max(0.0) * (omega / layers.uptake_critical.max(1e-9)).min(1.0);
        e1 = (actual * r1 * f1 / omega).min(state.soil);
        e2 = (actual * r2 * f2 / omega).min(state.subsoil);
    }
    state.soil -= e1;
    state.subsoil -= e2;
    f.recharge = recharge;
    f.evapotranspiration = e1 + e2;
    f.infiltration_excess = excess;
    excess + saturation
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::{self, Forcing};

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
                80.0 * rng.next_unit().powi(3)
            } else {
                0.0
            },
            temperature: 8.0 - 12.0 * season.cos() + 6.0 * (rng.next_unit() - 0.5),
            pet: (2.0 - 2.0 * season.cos()).max(0.0) * rng.next_unit() * 2.0,
        }
    }

    fn layered(layers: SoilLayers) -> Params {
        Params {
            layers: Some(layers),
            ..Params::default()
        }
    }

    fn start(params: &Params) -> State {
        params.initial_state(0.5, 50.0)
    }

    #[test]
    fn water_balance_closes_to_round_off_over_twenty_years() {
        for (frost, lower) in [(false, true), (true, true), (false, false)] {
            let mut params = layered(SoilLayers {
                compaction: 0.5,
                ..SoilLayers::default()
            });
            if frost {
                params.frost = Some(land::FrostParams::default());
            }
            let mut state = start(&params);
            let begin = state.total();
            let (mut input, mut output) = (0.0, 0.0);
            let mut rng = Lcg(11);
            for day in 0..7300 {
                let mut forcing = random_forcing(&mut rng, day);
                if frost {
                    forcing.temperature -= 8.0;
                }
                let f = land::step_with(&params, &mut state, forcing, lower);
                input += f.input();
                output += f.evapotranspiration + f.runoff();
                if !lower {
                    output += f.percolation;
                }
                assert!(
                    state.soil >= 0.0 && state.subsoil >= 0.0 && state.upper >= -1e-12,
                    "{state:?}"
                );
                let (top, sub) = params
                    .layers
                    .as_ref()
                    .unwrap()
                    .capacities(params.field_capacity);
                assert!(state.soil <= top + 1e-9 && state.subsoil <= sub + 1e-9);
            }
            let error = begin + input - output - state.total();
            assert!(
                error.abs() < 1e-8 * input,
                "frost {frost}, lower zone {lower}: balance error {error} mm of {input} mm"
            );
        }
    }

    #[test]
    fn infiltration_excess_follows_the_exponential_intensity_formula() {
        // P exp(-F / P): 30 mm of rain on a capacity of 60 mm/day lose 30 e^-2.
        assert!((infiltration_excess(30.0, 60.0) - 30.0 * (-2.0f64).exp()).abs() < 1e-12);
        assert_eq!(infiltration_excess(0.0, 60.0), 0.0);
        assert!((infiltration_excess(10.0, 0.0) - 10.0).abs() < 1e-12);
        // Heavier rain on the same surface loses a larger share.
        assert!(infiltration_excess(60.0, 60.0) / 60.0 > infiltration_excess(20.0, 60.0) / 20.0);
        // Hourly: even rain below the hourly capacity gives none, a burst gives the excess.
        assert_eq!(
            hourly_infiltration_excess(24.0, &[1.0 / 24.0; 24], 48.0),
            0.0
        );
        let mut burst = [0.0; 24];
        burst[10] = 1.0;
        assert!((hourly_infiltration_excess(24.0, &burst, 48.0) - 22.0).abs() < 1e-12);
        // Exponential intensities over 24 hours: the mean of many draws approaches the daily
        // formula.
        let mut rng = crate::rain_cascade::Rng::new(5);
        let (rain, cap) = (30.0, 60.0);
        let mut sum = 0.0;
        let n = 20_000;
        for _ in 0..n {
            let mut h = [0.0; 24];
            for x in h.iter_mut() {
                *x = -(rain / 24.0) * rng.uniform().ln();
            }
            // Sum of hourly excesses with these intensities (not normalised to the day).
            sum += h.iter().map(|i| (i - cap / 24.0).max(0.0)).sum::<f64>();
        }
        let mean = sum / f64::from(n);
        assert!(
            (mean - infiltration_excess(rain, cap)).abs() < 0.02 * rain,
            "{mean}"
        );
        // Full compaction lowers the capacity by one order of magnitude.
        let open = SoilLayers::default();
        let packed = SoilLayers {
            compaction: 1.0,
            ..SoilLayers::default()
        };
        let ratio = packed.infiltration_capacity(0.8) / open.infiltration_capacity(0.8);
        assert!((ratio - 0.1).abs() < 1e-12, "{ratio}");
        // Against a calibration period with 30 percent compaction, a loose surface infiltrates
        // 10^0.3 times the calibrated capacity and the reference compaction exactly it.
        let calibrated = SoilLayers {
            compaction: 0.3,
            compaction_reference: 0.3,
            ..SoilLayers::default()
        };
        let loose = SoilLayers {
            compaction_reference: 0.3,
            ..SoilLayers::default()
        };
        assert!(
            (calibrated.infiltration_capacity(0.8) / open.infiltration_capacity(0.8) - 1.0).abs()
                < 1e-12
        );
        let gain = loose.infiltration_capacity(0.8) / open.infiltration_capacity(0.8);
        assert!((gain - 10f64.powf(0.3)).abs() < 1e-12, "{gain}");
        // A dry topsoil turns repellent: half the capacity when completely dry.
        assert!(
            (open.infiltration_capacity(0.0) / open.infiltration_capacity(0.8) - 0.5).abs() < 1e-12
        );
    }

    #[test]
    fn root_fractions_follow_jackson_and_deep_roots_reach_the_subsoil() {
        // b = 0.966, topsoil 30 cm of a 1 m root zone: (1 - b^30) / (1 - b^100).
        let reference = SoilLayers::default();
        let b: f64 = 0.966;
        let expect = (1.0 - b.powi(30)) / (1.0 - b.powi(100));
        assert!((reference.topsoil_root_fraction() - expect).abs() < 1e-12);
        let deep = SoilLayers {
            root_depth_m: 2.0,
            ..SoilLayers::default()
        };
        let shallow = SoilLayers {
            root_depth_m: 0.25,
            ..SoilLayers::default()
        };
        assert!(deep.topsoil_root_fraction() < reference.topsoil_root_fraction());
        assert_eq!(shallow.topsoil_root_fraction(), 1.0);
        // The topsoil is the same soil whatever the vegetation: equal capacity in mm.
        let (t_ref, s_ref) = reference.capacities(200.0);
        let (t_deep, s_deep) = deep.capacities(400.0);
        assert!((t_ref - t_deep).abs() < 1e-12 && s_deep > s_ref);
    }

    /// Saturation excess: rain on the contributing area `A_s = w^beta` (Gao et al. 2019, HESS 23,
    /// 787-809, eq. 1) runs off over the surface by the given share; the soil keeps the same
    /// water and the balance closes.
    #[test]
    fn saturation_excess_is_a_share_of_the_rain_on_the_contributing_area() {
        let storm = Forcing {
            precipitation: 30.0,
            temperature: 18.0,
            pet: 0.0,
        };
        let run = |share: f64| {
            let params = Params {
                beta: 2.0,
                ..layered(SoilLayers {
                    infiltration_capacity_mm: 1e9,
                    saturation_runoff_share: share,
                    ..SoilLayers::default()
                })
            };
            let mut state = params.initial_state(0.6, 10.0);
            let before = state.total();
            let f = land::step(&params, &mut state, storm);
            assert!((before + 30.0 - f.runoff() - state.total()).abs() < 1e-9);
            (f, state.soil + state.subsoil)
        };
        let (none, soil) = run(0.0);
        let (some, soil_some) = run(0.4);
        assert_eq!(none.surface_runoff, 0.0);
        assert!((some.surface_runoff - 0.4 * 0.6f64.powi(2) * 30.0).abs() < 1e-9);
        assert_eq!(some.infiltration_excess, 0.0);
        assert!((some.recharge + some.surface_runoff - none.recharge).abs() < 1e-9);
        assert!((soil - soil_some).abs() < 1e-12);
    }

    /// Behaviour test of the game lever: the same storm on a compacted surface gives more fast
    /// runoff than on an open one.
    #[test]
    fn compaction_raises_fast_runoff_for_the_same_storm() {
        let storm = Forcing {
            precipitation: 45.0,
            temperature: 18.0,
            pet: 1.0,
        };
        let run = |compaction: f64| {
            let params = layered(SoilLayers {
                compaction,
                ..SoilLayers::default()
            });
            let mut state = start(&params);
            let f = land::step(&params, &mut state, storm);
            (f.fast_runoff, state.soil + state.subsoil)
        };
        let (open, stored_open) = run(0.0);
        let (half, _) = run(0.5);
        let (packed, stored_packed) = run(1.0);
        assert!(
            half > open + 1.0 && packed > half + 1.0,
            "{open} {half} {packed}"
        );
        assert!(
            stored_packed < stored_open,
            "less water enters the compacted soil"
        );
        // The land-use factor acts the same way: a forest surface sheds less than the reference.
        let forest = layered(SoilLayers {
            infiltration_factor: 3.0,
            ..SoilLayers::default()
        });
        let mut state = start(&forest);
        assert!(land::step(&forest, &mut state, storm).fast_runoff < open);
    }

    /// Behaviour test: in a dry spell deep roots keep transpiring after the topsoil has dried,
    /// shallow roots stop.
    #[test]
    fn deep_roots_keep_transpiring_longer_in_a_dry_spell() {
        let dry = Forcing {
            precipitation: 0.0,
            temperature: 22.0,
            pet: 5.0,
        };
        // As in a land-cover tile: the field capacity grows with the rooting depth (200 mm for
        // the 1 m reference), the topsoil stays the same soil.
        let spell = |root_depth_m: f64, uptake_critical: f64| {
            let params = Params {
                field_capacity: 200.0 * root_depth_m,
                ..layered(SoilLayers {
                    root_depth_m,
                    uptake_critical,
                    ..SoilLayers::default()
                })
            };
            let mut state = params.initial_state(0.9, 0.0);
            (0..60)
                .map(|_| land::step(&params, &mut state, dry).evapotranspiration)
                .collect::<Vec<f64>>()
        };
        let late = |v: &[f64]| v[40..].iter().sum::<f64>();
        let shallow = spell(0.4, 0.7);
        let deep = spell(1.5, 0.7);
        assert!(
            late(&deep) > 1.5 * late(&shallow),
            "deep {} shallow {}",
            late(&deep),
            late(&shallow)
        );
        // Compensation: with the same roots, uptake from the wet subsoil makes up for the dry
        // topsoil, so the compensated column keeps closer to the demand.
        let uncompensated = spell(1.5, 1.0);
        assert!(deep[20..40].iter().sum::<f64>() > uncompensated[20..40].iter().sum::<f64>());
        // Separate layers: early in the spell the topsoil dries first.
        let params = layered(SoilLayers::default());
        let mut state = params.initial_state(0.9, 0.0);
        let (top, sub) = params
            .layers
            .as_ref()
            .unwrap()
            .capacities(params.field_capacity);
        for _ in 0..10 {
            land::step(&params, &mut state, dry);
        }
        assert!(state.soil / top < state.subsoil / sub);
    }

    /// With no infiltration excess, uncompensated uptake and roots distributed like the
    /// storage, the layered column partitions every input as the bucket does; with both layers
    /// equally wet it evaporates the same.
    #[test]
    fn nests_the_bucket() {
        let bucket = Params::default();
        let mut layers = SoilLayers {
            infiltration_capacity_mm: 1e12,
            uptake_critical: 1.0,
            repellency: 0.0,
            ..SoilLayers::default()
        };
        // Roots distributed like the storage: topsoil fraction equal to the topsoil share.
        layers.root_beta = 0.999_999;
        let layered_params = layered(layers);
        let r1 = layered_params
            .layers
            .as_ref()
            .unwrap()
            .topsoil_root_fraction();
        assert!((r1 - 0.3).abs() < 1e-3, "{r1}");
        // Partition of a rain day without evaporation.
        let wet = |p: &Params| {
            let mut s = p.initial_state(0.6, 30.0);
            let f = land::step(
                p,
                &mut s,
                Forcing {
                    precipitation: 25.0,
                    temperature: 12.0,
                    pet: 0.0,
                },
            );
            (f, s)
        };
        let (fb, sb) = wet(&bucket);
        let (fl, sl) = wet(&layered_params);
        assert!((fb.recharge - fl.recharge).abs() < 1e-9);
        assert!((sb.soil - (sl.soil + sl.subsoil)).abs() < 1e-9);
        assert!((fb.runoff() - fl.runoff()).abs() < 1e-9);
        // Evaporation of a dry day from equally wet layers.
        let dry = |p: &Params, fill: f64| {
            let mut s = p.initial_state(fill, 30.0);
            land::step(
                p,
                &mut s,
                Forcing {
                    precipitation: 0.0,
                    temperature: 12.0,
                    pet: 3.0,
                },
            )
            .evapotranspiration
        };
        for fill in [0.2, 0.5, 0.9] {
            let (b, l) = (dry(&bucket, fill), dry(&layered_params, fill));
            assert!(
                (b - l).abs() < 2e-3 * b,
                "fill {fill}: bucket {b}, layered {l}"
            );
        }
    }

    #[test]
    fn named_values_round_trip_and_the_switch_is_explicit() {
        assert!(SoilLayers::from_named(|_| None).is_none());
        assert!(SoilLayers::from_named(|n| (n == SWITCH).then_some(0.0)).is_none());
        let layers = SoilLayers {
            topsoil_share: 0.25,
            infiltration_capacity_mm: 80.0,
            uptake_critical: 0.5,
            saturation_runoff_share: 0.2,
            ..SoilLayers::default()
        };
        let text = layers.to_named();
        let values: std::collections::BTreeMap<String, f64> = text
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim().to_string(), v.trim().parse().unwrap()))
            .collect();
        let back = SoilLayers::from_named(|n| values.get(n).copied()).unwrap();
        assert_eq!(back, layers);
    }
}
