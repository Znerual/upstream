//! Glaciers: ice melt beneath the snowpack, annual mass balance and area change.
//!
//! A [`Glacier`] is a set of elevation bands, each with a glacierised area, an ice thickness,
//! a surface elevation and a [`Snowpack`]. All inputs (areas, thickness, elevations) come
//! from data; the code knows no glacier names or places. Typical data sources are the
//! Randolph Glacier Inventory (outlines) and the ice thickness of Farinotti et al. (2019),
//! processed offline into bands (see `docs/modules/snow-glacier.md` for licences).
//!
//! # Daily step ([`Glacier::step`])
//!
//! - Each band gets the reference weather shifted to its elevation: temperature by a
//!   constant lapse rate, precipitation by a relative gradient, humidity at constant
//!   relative humidity, pressure from the standard atmosphere.
//! - The snowpack of the band runs first ([`Snowpack::step`]; any [`crate::snow::MeltModel`]).
//! - Ice melts only once the snow is gone: the ice melt is the potential ice melt times the
//!   share of the day's melt demand that found no snow left ([`SnowFluxes::unmet_fraction`]).
//!   Potential ice melt is the enhanced temperature index of Pellicciotti et al. (2005,
//!   Journal of Glaciology 51(175), 573-587, eq. 3) with the ice albedo:
//!   `M = TF T + SRF (1 - alpha_ice) G` for `T > TT`.
//! - Ice melt is limited by the ice left in the band that year.
//! - Runoff of the glacier is rain that passed the pack, drained melt water and ice melt.
//!
//! # Annual step ([`Glacier::end_of_year`])
//!
//! At the end of the hydrological year the water left in the snowpacks (the accumulation
//! that survived the summer) is added to the glacier, and the specific balance of each band
//! is `b = surviving snow water - ice melt` (mm w.e.). The total mass change `dV` (in ice
//! volume, density 900 kg m-3) is then distributed over the glacier and the area is updated:
//!
//! - [`Retreat::DeltaH`], the delta-h parameterisation of Huss et al. (2010, Hydrology and
//!   Earth System Sciences 14, 815-829): the thickness change of a band is `fs * dh(hr)` with
//!   the normalised function of eq. 1 `dh = (hr + a)^gamma + b (hr + a) + c` and `hr` the
//!   normalised elevation range (0 at the top, 1 at the terminus). The scale `fs` follows from
//!   mass conservation, `dV = fs * sum(A_i dh_i)` (eq. 2, written there for the balance
//!   `Ba = fs rho_ice sum(A_i dh_i)`); surface elevations change by `fs * dh_i`. Bands whose ice runs out disappear,
//!   and the remaining loss is redistributed over the other bands (iteratively, so mass is conserved exactly). The
//!   coefficients are those fitted by Huss et al. for large (> 20 km2, n = 8), medium (5 to
//!   20 km2, n = 12) and small (< 5 km2, n = 14) glaciers of the Swiss Alps; verified against
//!   fig. 3b of the paper: large `(hr - 0.02)^6 + 0.12 (hr - 0.02)`, medium
//!   `(hr - 0.05)^4 + 0.19 (hr - 0.05) + 0.01`, small `(hr - 0.30)^2 + 0.60 (hr - 0.30)
//!   plus 0.09`, equal to the `(gamma, a, b, c)` below. Other regions should be
//!   recalibrated.
//!   The parameterisation describes retreat. Gains are spread uniformly over the glacierised
//!   bands, and a glacier does not advance into bands that lost their ice.
//!   Two options change how a band loses area and where the ice thins (both 0 = off):
//!   - [`GlacierParams::band_area_exponent`] `p`: a band narrows as it thins, `A = A_s (V / V_s)^p` with the
//!     area and the volume of the survey (subscript s). A bed whose width grows with the power `s` of
//!     the height above its deepest line gives `p = s / (s + 1)`: 1/3 for the parabolic cross-section of Huss
//!     and Hock (2015, Frontiers in Earth Science 3, 54, section 3.3, eq. 12), 1/2 for a V-shaped bed. Written
//!     with the volume it keeps the mass exactly (they correct it afterwards). The surface sinks by
//!     the change of the depth over the deepest line, `1 / (1 - p)` times that of the mean thickness. A
//!     band grows back to the area of the survey and no further. Without it a band keeps its whole area
//!     until its last ice melts: the tongue vanishes at once and the area higher up never shrinks.
//!   - [`GlacierParams::even_thinning`] `u`: share of the volume loss spread evenly over the glacier, the rest
//!     by the delta-h function: `dh_i = fs ((1 - u) dh(hr_i) / mean(dh) + u)`. The published functions
//!     leave the upper part unchanged; glaciers far from balance thin there too (`docs/modules/snow-glacier.md`,
//!     "Geometry that keeps its tongues").
//! - [`Retreat::VolumeArea`], volume-area scaling after Bahr et al. (1997, Journal of
//!   Geophysical Research 102(B9), 20355-20362): `V = c A^gamma` with `gamma` = 1.375. Used
//!   relatively, `A_new = A_old (V_new / V_old)^(1 / gamma)`, so a glacier that is not in
//!   equilibrium keeps its present size ratio. Area is taken from the lowest bands first,
//!   the remaining ice is thinned or thickened uniformly to the new volume. Cheaper and less
//!   spatially realistic than delta-h.
//!
//! # Units
//!
//! Water fluxes in mm w.e. over the glacier area, areas in km2, ice thickness and elevation
//! in m, temperature in degrees C, radiation in MJ m-2 day-1. Ice density 900 kg m-3 and
//! water 1000 kg m-3 (Huss et al. 2010).

use crate::pet::pressure_from_elevation;
use crate::pet::saturation_vapour_pressure;
use crate::snow::{LATENT_FUSION, MeltModel, SnowFluxes, SnowInput, SnowParams, Snowpack};

/// Density of glacier ice, kg m-3.
pub const ICE_DENSITY: f64 = 900.0;
/// Density of water, kg m-3.
pub const WATER_DENSITY: f64 = 1000.0;
/// Conversion of one metre of ice to mm of water equivalent.
const ICE_M_TO_MM_WE: f64 = 1000.0 * ICE_DENSITY / WATER_DENSITY;

/// Years of balance history that decide the surface type (Huss and Hock 2015, section 3.1.4).
pub const FIRN_YEARS: usize = 5;

/// Bahr et al. (1997) exponent for valley glaciers and ice caps.
pub const BAHR_GAMMA: f64 = 1.375;
/// Bahr et al. (1997) scaling constant for area in km2 and volume in km3.
pub const BAHR_C_KM: f64 = 0.034;

/// Ice volume in km3 from area in km2 by volume-area scaling `V = c A^gamma`.
pub fn bahr_volume_km3(area_km2: f64) -> f64 {
    BAHR_C_KM * area_km2.max(0.0).powf(BAHR_GAMMA)
}

/// Area in km2 from ice volume in km3, the inverse of [`bahr_volume_km3`].
pub fn bahr_area_km2(volume_km3: f64) -> f64 {
    (volume_km3.max(0.0) / BAHR_C_KM).powf(1.0 / BAHR_GAMMA)
}

/// Size class of the generalised delta-h functions of Huss et al. (2010), fig. 3b.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeltaHClass {
    /// Large valley glaciers, area above 20 km2.
    Large,
    /// Medium valley glaciers, 5 to 20 km2.
    Medium,
    /// Small glaciers, below 5 km2.
    Small,
}

impl DeltaHClass {
    /// Class from the glacier area, km2.
    pub fn from_area_km2(area_km2: f64) -> Self {
        if area_km2 > 20.0 {
            Self::Large
        } else if area_km2 > 5.0 {
            Self::Medium
        } else {
            Self::Small
        }
    }

    /// Normalised surface elevation change `dh` at normalised elevation range `hr`
    /// (0 at the glacier top, 1 at the terminus); eq. 1 of Huss et al. (2010) with
    /// `(gamma, a, b, c)` = (6, -0.02, 0.12, 0), (4, -0.05, 0.19, 0.01) and
    /// (2, -0.30, 0.60, 0.09). Clamped to 0 to 1.
    pub fn dh(self, hr: f64) -> f64 {
        let (gamma, a, b, c) = match self {
            Self::Large => (6, -0.02, 0.12, 0.0),
            Self::Medium => (4, -0.05, 0.19, 0.01),
            Self::Small => (2, -0.30, 0.60, 0.09),
        };
        let x = hr.clamp(0.0, 1.0) + a;
        (x.powi(gamma) + b * x + c).clamp(0.0, 1.0)
    }
}

/// Diffuse share of the global radiation in the terrain factor of a band
/// ([`crate::glacier_terrain`]): 0.15, the clear-sky value of the satellite albedo processing
/// (`docs/modules/snow-glacier.md`); an assumption, not a fitted value.
pub const TERRAIN_DIFFUSE_FRACTION: f64 = 0.15;

/// How glacier geometry follows the mass balance.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Retreat {
    /// Delta-h parameterisation (Huss et al. 2010) with one size class for every outline.
    DeltaH(DeltaHClass),
    /// Delta-h parameterisation (Huss et al. 2010) with the size class of every outline taken
    /// from the area of the whole outline ([`DeltaHClass::from_area_km2`]; the area of the part
    /// in the glacier object when the outline area is unknown).
    DeltaHBySize,
    /// Relative volume-area scaling with exponent `gamma` (Bahr et al. 1997).
    VolumeArea { gamma: f64 },
}

/// Ice melt parameters: Pellicciotti et al. (2005) eq. 3 in daily units.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IceParams {
    /// Temperature factor, mm K-1 day-1.
    pub temp_factor: f64,
    /// Shortwave radiation factor, mm per MJ m-2 of absorbed radiation.
    pub shortwave_factor: f64,
    /// Threshold temperature, degrees C.
    pub t_threshold: f64,
    /// Albedo of bare ice, dimensionless (Oerlemans and Knap 1998: 0.34 on an Alpine glacier).
    pub albedo: f64,
    /// Surface type feedback after Huss and Hock (2015, Frontiers in Earth Science 3, 54,
    /// section 3.1.4): `Some(r)` lets a snow-free band melt like firn, with `r` times the
    /// potential ice melt, while the band's mean annual balance over the preceding five years
    /// is positive (their firn degree-day factor is the mean of the snow and ice factors, so
    /// `r = (f_snow + f_ice) / (2 f_ice)`); `None` melts every snow-free band like ice.
    /// With `firn_melt_ratio` the radiation term of a firn surface uses this albedo instead of
    /// the ice albedo (Oerlemans and Knap 1998: 0.53 for firn, 0.34 for ice); Pellicciotti et
    /// al. (2005) use one temperature factor for snow and ice and let the albedo carry the
    /// difference. The ratio then scales the temperature factor only when the radiation term is
    /// off (degree-day melt, `shortwave_factor` 0).
    pub firn_albedo: f64,
    pub firn_melt_ratio: Option<f64>,
    /// Share `w` of the ice degree-day factor that follows an observed ice albedo
    /// ([`GlacierBand::ice_albedo`]) in the temperature-index model: the factor becomes
    /// `f ((1 - w) + w (1 - alpha_obs) / (1 - albedo))`, so `albedo` is the reference albedo at
    /// which the factor is `f`. 1 scales the whole factor with the absorbed shortwave share
    /// `1 - alpha`; 0 ignores the observed albedo. Without observed albedo nothing changes.
    pub albedo_weight: f64,
    /// Turbulent heat flux of the melting ice (or firn) surface added to the melt energy
    /// ([`crate::turbulent`]); `None` (default) keeps eq. 3 of Pellicciotti et al. (2005) alone.
    pub turbulent: Option<crate::turbulent::TurbulentParams>,
}

impl Default for IceParams {
    /// Published hourly constants of Pellicciotti et al. (2005) table 2, model D, converted
    /// to daily units (see [`crate::snow::MeltModel::pellicciotti_published`]).
    fn default() -> Self {
        Self {
            temp_factor: 0.05 * 24.0,
            shortwave_factor: 0.0094 * 24.0 / 0.0864,
            t_threshold: 1.0,
            albedo: 0.34,
            firn_albedo: 0.53,
            firn_melt_ratio: None,
            albedo_weight: 1.0,
            turbulent: None,
        }
    }
}

/// Parameters of a glacier.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GlacierParams {
    pub ice: IceParams,
    /// Snowpack on the glacier (any melt model).
    pub snow: SnowParams,
    /// Temperature lapse rate, K per m (positive: colder with elevation).
    pub lapse_rate: f64,
    /// Relative precipitation increase with elevation, per m (for example 0.0003).
    pub precipitation_gradient: f64,
    pub retreat: Retreat,
    /// Exponent `p` of the area of a band with its ice volume (delta-h retreat only; module
    /// documentation), 0 to below 1; 0 (default): a band keeps its area until it has no ice.
    pub band_area_exponent: f64,
    /// Share `u` of the volume loss spread evenly over the glacier (delta-h retreat only; module
    /// documentation); 0 (default): the published delta-h functions.
    pub even_thinning: f64,
    /// Feedbacks of the ice surface on its melt ([`crate::glacier_feedback`]; temperature-index ice melt
    /// only); all 0 (default): off.
    pub feedback: crate::glacier_feedback::IceFeedback,
    /// Hourly surface energy balance instead of the daily melt models
    /// ([`crate::glacier_hourly`]; needs daily weather); `None` (default): off.
    pub hourly: Option<crate::glacier_hourly::HourlyParams>,
}

impl Default for GlacierParams {
    fn default() -> Self {
        Self {
            ice: IceParams::default(),
            snow: SnowParams::default(),
            lapse_rate: 0.0065,
            precipitation_gradient: 0.0,
            retreat: Retreat::DeltaH(DeltaHClass::Medium),
            band_area_exponent: 0.0,
            even_thinning: 0.0,
            feedback: Default::default(),
            hourly: None,
        }
    }
}

/// One elevation band of a glacier.
#[derive(Clone, Debug, PartialEq)]
pub struct GlacierBand {
    /// Mean surface elevation, m. Changes with the ice thickness.
    pub elevation_m: f64,
    /// Glacierised area, km2. Zero once the band has lost its ice.
    pub area_km2: f64,
    /// Mean ice thickness, m of ice.
    pub ice_thickness_m: f64,
    /// Snow on the band.
    pub snow: Snowpack,
    /// Ice melted this hydrological year, mm w.e.
    pub ice_melt_year_mm: f64,
    /// Annual balances of the last five years, mm w.e. (newest last): the memory of the surface
    /// type. `history_len` counts the year-ends seen (0, 1, then the history is full).
    pub balance_history_mm: [f64; FIRN_YEARS],
    pub history_len: usize,
    /// The surface below the snow is firn (mean balance of the last five years positive).
    pub firn: bool,
    /// Area of the whole outline the band belongs to (also the part in other units), km2;
    /// 0 when unknown. The delta-h size class follows it.
    pub outline_area_km2: f64,
    /// Index of the outline the band belongs to (0 when the glacier is not split into outlines).
    /// Balance and retreat are computed per outline, because a unit can hold several glaciers
    /// that do not share one ice surface.
    pub outline: u32,
    /// Observed bare-ice albedo of the band this year (for example late-summer satellite albedo
    /// of its outline, set by [`crate::glacier_layer::GlacierLayer::set_year`]); `None` uses
    /// [`IceParams::albedo`]. In the radiation model it replaces the ice albedo; in the
    /// temperature-index model (shortwave factor 0) it scales the ice degree-day factor, see
    /// [`IceParams::albedo_weight`].
    pub ice_albedo: Option<f64>,
    /// Terrain factor of the shortwave radiation on the band, one value per day of the 365-day
    /// calendar (index `day - 1`): the radiation the band's mean surface receives per unit of
    /// map area over that of an open horizontal surface ([`crate::glacier_terrain`]). `None`: flat
    /// (factor 1). Used by [`Glacier::step_on_day`] when the day is known.
    pub radiation_factor: Option<std::sync::Arc<[f32]>>,
    /// Precipitation on the band over the precipitation of the unit at the band's elevation, 1 without
    /// a correction: the precipitation correction of a glacier or mountain range
    /// ([`crate::glacier_balance_fit`]).
    pub precipitation_factor: f64,
    /// First and last day of the 365-day calendar (across the turn of the year when the first is the later one) on
    /// which [`GlacierBand::precipitation_factor`] applies, 1 on the other days; `None`: the whole year. Snow
    /// that drifts and avalanches onto a glacier, and the snow a gauge misses, belong to the winter.
    pub factor_season: Option<(u32, u32)>,
    /// Factor on the degree-day factors of snow and ice of the band, 1 without: glaciers differ in shade,
    /// aspect, albedo and wind (temperature-index melt only, [`crate::glacier_balance_fit`]).
    pub melt_factor: f64,
    /// Area (km2) and mean ice thickness (m) of the band at the survey: the reference of
    /// [`GlacierParams::band_area_exponent`].
    pub survey_area_km2: f64,
    pub survey_thickness_m: f64,
    /// Factor of [`crate::glacier_feedback`] on the ice melt of this year, 1 without feedback.
    pub ice_feedback: f64,
}

impl GlacierBand {
    /// A band with bare ice and no snow.
    pub fn new(elevation_m: f64, area_km2: f64, ice_thickness_m: f64) -> Self {
        let live = area_km2 > 0.0 && ice_thickness_m > 0.0;
        Self {
            elevation_m,
            area_km2: if live { area_km2 } else { 0.0 },
            ice_thickness_m: if live { ice_thickness_m } else { 0.0 },
            snow: Snowpack::default(),
            ice_melt_year_mm: 0.0,
            balance_history_mm: [0.0; FIRN_YEARS],
            history_len: 0,
            firn: false,
            outline_area_km2: 0.0,
            outline: 0,
            ice_albedo: None,
            radiation_factor: None,
            precipitation_factor: 1.0,
            factor_season: None,
            melt_factor: 1.0,
            survey_area_km2: if live { area_km2 } else { 0.0 },
            survey_thickness_m: if live { ice_thickness_m } else { 0.0 },
            ice_feedback: 1.0,
        }
    }

    /// Changes the ice of the band by `dh_m` metres over its present area (negative: loss) and its area
    /// with the volume by the `exponent` of [`GlacierParams::band_area_exponent`]. The volume changes by
    /// exactly `dh_m` times the present area; a band whose ice runs out loses its area.
    fn change_thickness(&mut self, dh_m: f64, exponent: f64) {
        let mean = self.ice_thickness_m + dh_m;
        if mean <= 1e-9 {
            self.ice_thickness_m = 0.0;
            self.area_km2 = 0.0;
            return;
        }
        let survey = self.survey_area_km2 * self.survey_thickness_m;
        if exponent <= 0.0 || survey <= 0.0 {
            self.ice_thickness_m = mean;
            self.elevation_m += dh_m;
            return;
        }
        // Area and depth over the deepest line for a volume (km2 x m) up to that of the survey, plus a
        // layer of even thickness above it.
        let shape = |volume: f64| {
            let full = volume.min(survey);
            let area = self.survey_area_km2 * (full / survey).powf(exponent);
            (
                area,
                full / area / (1.0 - exponent) + (volume - full) / area,
            )
        };
        let after = self.area_km2 * mean;
        let (_, depth_before) = shape(self.area_km2 * self.ice_thickness_m);
        let (area, depth) = shape(after);
        self.area_km2 = area;
        self.ice_thickness_m = after / area;
        self.elevation_m += depth - depth_before;
    }

    /// Precipitation factor of the band on `day_of_year`; without a day the factor of the season.
    pub fn precipitation_factor_on(&self, day_of_year: Option<u32>) -> f64 {
        match (self.factor_season, day_of_year) {
            (Some((first, last)), Some(day)) => {
                let inside = if first <= last {
                    (first..=last).contains(&day)
                } else {
                    day >= first || day <= last
                };
                if inside {
                    self.precipitation_factor
                } else {
                    1.0
                }
            }
            _ => self.precipitation_factor,
        }
    }

    /// The same band assigned to outline `outline` of total area `outline_area_km2`.
    pub fn with_outline(mut self, outline: u32, outline_area_km2: f64) -> Self {
        self.outline = outline;
        self.outline_area_km2 = outline_area_km2;
        self
    }
}

/// Area-weighted fluxes of one day over the glacier, mm w.e. per day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlacierFluxes {
    pub rain: f64,
    pub snowfall: f64,
    /// Condensation minus sublimation.
    pub vapour: f64,
    pub snow_melt: f64,
    pub ice_melt: f64,
    /// Water leaving the glacier towards the reach: pack outflow plus ice melt.
    pub runoff: f64,
    /// Glacierised area during the day, km2.
    pub area_km2: f64,
}

/// Result of the annual update.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct YearBalance {
    /// Glacier-wide specific mass balance, mm w.e. over the area before the update.
    pub specific_balance_mm: f64,
    pub area_before_km2: f64,
    pub area_after_km2: f64,
    /// Ice volume change, km3 of ice.
    pub volume_change_km3: f64,
    /// Balance (km3 of ice) the ice did not take because its geometry was held
    /// ([`Glacier::end_of_year_held`]); zero otherwise.
    pub withheld_km3: f64,
    /// The same figures per outline (outline index, balance of that outline), empty inside the
    /// entries themselves.
    pub by_outline: Vec<(u32, YearBalance)>,
}

/// A glacier: elevation bands ordered from low to high.
#[derive(Clone, Debug, PartialEq)]
pub struct Glacier {
    pub bands: Vec<GlacierBand>,
}

impl Glacier {
    /// Creates a glacier from bands (any order; they are sorted by elevation).
    pub fn new(mut bands: Vec<GlacierBand>) -> Self {
        bands.sort_by(|a, b| a.elevation_m.total_cmp(&b.elevation_m));
        // First surface type as in Huss and Hock (2015, section 3.1.4): firn above the median
        // elevation (area-weighted, per outline), bare ice below.
        let mut ids: Vec<u32> = bands.iter().map(|b| b.outline).collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            let total: f64 = bands
                .iter()
                .filter(|b| b.outline == id)
                .map(|b| b.area_km2)
                .sum();
            let mut below = 0.0;
            for b in bands.iter_mut().filter(|b| b.outline == id) {
                below += b.area_km2;
                b.firn = below - 0.5 * b.area_km2 > 0.5 * total;
            }
        }
        Self { bands }
    }

    /// Glacierised area, km2.
    pub fn area_km2(&self) -> f64 {
        self.bands.iter().map(|b| b.area_km2).sum()
    }

    /// Ice volume, km3 of ice.
    pub fn ice_volume_km3(&self) -> f64 {
        self.bands
            .iter()
            .map(|b| b.area_km2 * b.ice_thickness_m / 1000.0)
            .sum()
    }

    /// Water stored in snow and ice (ice net of this year's melt), in km2 x mm w.e.
    /// Multiply by 1e-6 for km3 w.e. Used for water balance checks.
    pub fn water_storage_km2_mm(&self) -> f64 {
        self.bands
            .iter()
            .map(|b| {
                b.area_km2
                    * (b.snow.water() + b.ice_thickness_m * ICE_M_TO_MM_WE - b.ice_melt_year_mm)
            })
            .sum()
    }

    /// Advances all bands by one day. `reference_elevation_m` is the elevation of `input`
    /// (the cell or unit the weather belongs to). Returns fluxes averaged over the glacier area.
    pub fn step(
        &mut self,
        params: &GlacierParams,
        input: &SnowInput,
        reference_elevation_m: f64,
    ) -> GlacierFluxes {
        self.step_on_day(params, input, reference_elevation_m, None)
    }

    /// [`Glacier::step`] on day `day_of_year` of the 365-day calendar: bands with a
    /// [`GlacierBand::radiation_factor`] get the shortwave (and clear-sky) radiation of `input`
    /// times their factor of that day. Without a day every band takes the radiation as given.
    pub fn step_on_day(
        &mut self,
        params: &GlacierParams,
        input: &SnowInput,
        reference_elevation_m: f64,
        day_of_year: Option<u32>,
    ) -> GlacierFluxes {
        let total_area = self.area_km2();
        let mut out = GlacierFluxes {
            area_km2: total_area,
            ..GlacierFluxes::default()
        };
        if total_area <= 0.0 {
            return out;
        }
        // Only these melt models read humidity and pressure, the costliest part of the band's weather.
        let humid = matches!(params.snow.melt, MeltModel::EnergyBalance)
            || params.snow.turbulent.is_some()
            || params.ice.turbulent.is_some();
        for band in self.bands.iter_mut().filter(|b| b.area_km2 > 0.0) {
            let w = band.area_km2 / total_area;
            let dz = band.elevation_m - reference_elevation_m;
            let t = input.temperature_c - params.lapse_rate * dz;
            let mut bi = *input;
            bi.temperature_c = t;
            bi.precipitation_mm = input.precipitation_mm
                * (1.0 + params.precipitation_gradient * dz).max(0.0)
                * band.precipitation_factor_on(day_of_year);
            if humid {
                bi.vapour_pressure_kpa = input.vapour_pressure_kpa * saturation_vapour_pressure(t)
                    / saturation_vapour_pressure(input.temperature_c);
                bi.pressure_kpa = input.pressure_kpa * pressure_from_elevation(band.elevation_m)
                    / pressure_from_elevation(reference_elevation_m);
            }
            if let (Some(factor), Some(day)) = (&band.radiation_factor, day_of_year) {
                let k = f64::from(factor[(day.clamp(1, 365) - 1) as usize]);
                bi.shortwave_mj *= k;
                bi.clear_sky_mj *= k;
            }
            let ice_albedo = band.ice_albedo.unwrap_or(params.ice.albedo);
            bi.underlying_albedo = if band.firn && params.ice.firn_melt_ratio.is_some() {
                params.ice.firn_albedo
            } else {
                ice_albedo
            };

            let own_snow = match params.snow.melt {
                MeltModel::DegreeDay { factor, t_melt } if band.melt_factor != 1.0 => {
                    Some(SnowParams {
                        melt: MeltModel::DegreeDay {
                            factor: factor * band.melt_factor,
                            t_melt,
                        },
                        ..params.snow.clone()
                    })
                }
                _ => None,
            };
            let sf: SnowFluxes = band
                .snow
                .step(own_snow.as_ref().unwrap_or(&params.snow), &bi);
            let ice = &params.ice;
            // Surface type feedback (Huss and Hock 2015, section 3.1.4): firn below the snow.
            let firn = band.firn && ice.firn_melt_ratio.is_some();
            // Observed ice albedo in the temperature-index model: the absorbed shortwave share.
            let ice_factor = match band.ice_albedo {
                Some(a) if ice.shortwave_factor == 0.0 => {
                    let w = ice.albedo_weight;
                    ice.temp_factor * ((1.0 - w) + w * (1.0 - a) / (1.0 - ice.albedo))
                }
                _ => ice.temp_factor,
            };
            let (temp_factor, albedo) = match ice.firn_melt_ratio {
                Some(r) if firn && ice.shortwave_factor == 0.0 => (ice.temp_factor * r, ice.albedo),
                Some(_) if firn => (ice.temp_factor, ice.firn_albedo),
                _ => (ice_factor, ice_albedo),
            };
            let mut feedback = if ice.shortwave_factor == 0.0 && !firn {
                band.ice_feedback * params.feedback.season_factor(band.ice_melt_year_mm)
            } else {
                1.0
            };
            if ice.shortwave_factor == 0.0 {
                feedback *= band.melt_factor;
            }
            let mut potential = if t > ice.t_threshold {
                temp_factor * feedback * t + ice.shortwave_factor * (1.0 - albedo) * bi.shortwave_mj
            } else {
                0.0
            };
            // Turbulent heat of the melting ice surface (`crate::turbulent`).
            let turbulent = ice.turbulent.as_ref().map(|tp| {
                crate::turbulent::melting_surface(
                    tp,
                    t,
                    bi.vapour_pressure_kpa,
                    bi.wind_ms,
                    bi.pressure_kpa,
                )
            });
            if let Some(tf) = &turbulent {
                potential = (potential + tf.energy_mj() / LATENT_FUSION).max(0.0);
            }
            let available =
                (band.ice_thickness_m * ICE_M_TO_MM_WE - band.ice_melt_year_mm).max(0.0);
            let ice_melt = if band.snow.swe <= 0.0 {
                (potential * sf.unmet_fraction).min(available)
            } else {
                0.0
            };
            // Vapour of the bare ice (the share of the day without snow): condensate runs off with
            // the melt water, evaporation takes melt water first and then ice.
            let (ice_loss, ice_runoff, ice_vapour) = match &turbulent {
                Some(tf) if band.snow.swe <= 0.0 => {
                    let share = if sf.snowfall > 0.0 || sf.melt > 0.0 || sf.vapour != 0.0 {
                        sf.unmet_fraction
                    } else {
                        1.0
                    };
                    let vapour = share * tf.vapour_mm;
                    if ice_melt + vapour >= 0.0 {
                        (ice_melt, ice_melt + vapour, vapour)
                    } else {
                        let extra = (-(ice_melt + vapour)).min(available - ice_melt);
                        (ice_melt + extra, 0.0, -(ice_melt + extra))
                    }
                }
                _ => (ice_melt, ice_melt, 0.0),
            };
            band.ice_melt_year_mm += ice_loss;

            out.rain += w * sf.rain;
            out.snowfall += w * sf.snowfall;
            out.vapour += w * (sf.vapour + ice_vapour);
            out.snow_melt += w * sf.melt;
            out.ice_melt += w * ice_loss;
            out.runoff += w * (sf.outflow + ice_runoff);
        }
        out
    }

    /// Closes the hydrological year: converts surviving snow to ice, computes the balance
    /// and updates thickness, elevation and area with the chosen [`Retreat`]. Every outline
    /// ([`GlacierBand::outline`]) is closed on its own (its own balance, its own delta-h
    /// function and size class); the returned balance is the area-weighted total and
    /// [`YearBalance::by_outline`] lists the outlines.
    pub fn end_of_year(&mut self, params: &GlacierParams) -> YearBalance {
        self.close_outlines(params, false)
    }

    /// [`Glacier::end_of_year`] for a year before the survey of the outlines: the balance and the
    /// surface types are closed as usual, area, thickness and elevation stay, and the balance the ice
    /// would have taken is returned as [`YearBalance::withheld_km3`].
    pub fn end_of_year_held(&mut self, params: &GlacierParams) -> YearBalance {
        self.close_outlines(params, true)
    }

    fn close_outlines(&mut self, params: &GlacierParams, held: bool) -> YearBalance {
        let mut ids: Vec<u32> = self.bands.iter().map(|b| b.outline).collect();
        ids.sort_unstable();
        ids.dedup();
        let mut rest = std::mem::take(&mut self.bands);
        let mut total = YearBalance::default();
        let mut balance_km2_mm = 0.0;
        let mut merged = Vec::with_capacity(rest.len());
        for id in ids {
            let (mine, others): (Vec<_>, Vec<_>) = rest.into_iter().partition(|b| b.outline == id);
            rest = others;
            let mut part = Glacier { bands: mine };
            let y = part.close_year(params, held);
            if y.area_before_km2 > 0.0 {
                balance_km2_mm += y.specific_balance_mm * y.area_before_km2;
                total.area_before_km2 += y.area_before_km2;
                total.area_after_km2 += y.area_after_km2;
                total.volume_change_km3 += y.volume_change_km3;
                total.withheld_km3 += y.withheld_km3;
                total.by_outline.push((id, y));
            }
            merged.extend(part.bands);
        }
        self.bands = merged;
        self.bands
            .sort_by(|a, b| a.elevation_m.total_cmp(&b.elevation_m));
        if total.area_before_km2 > 0.0 {
            total.specific_balance_mm = balance_km2_mm / total.area_before_km2;
        }
        total
    }

    /// Year end of one outline (all bands of `self` are treated as one glacier).
    fn close_year(&mut self, params: &GlacierParams, held: bool) -> YearBalance {
        let area_before = self.area_km2();
        let mut balance_km2_mm = 0.0; // km2 x mm w.e.
        for b in self.bands.iter_mut().filter(|b| b.area_km2 > 0.0) {
            let gain = b.snow.water();
            let annual = gain - b.ice_melt_year_mm;
            balance_km2_mm += b.area_km2 * annual;
            // Surface type of the next year: firn while the mean of the last five annual
            // balances is positive (Huss and Hock 2015, section 3.1.4). The first year-end of a
            // run closes a partial year (no snow at the start), so it is not used: the initial
            // type (firn above the median elevation) stays, and the first full year seeds the
            // history because the earlier years are unknown.
            match b.history_len {
                0 => b.history_len = 1,
                1 => {
                    b.balance_history_mm = [annual; FIRN_YEARS];
                    b.history_len = FIRN_YEARS;
                    b.firn = annual > 0.0;
                }
                _ => {
                    b.balance_history_mm.rotate_left(1);
                    b.balance_history_mm[FIRN_YEARS - 1] = annual;
                    b.firn = b.balance_history_mm.iter().sum::<f64>() > 0.0;
                }
            }
            b.snow = Snowpack::default();
            b.ice_melt_year_mm = 0.0;
        }
        // km2 x mm w.e. -> km3 of ice: x 1e-6, divided by the density ratio.
        let dv_km3 = balance_km2_mm * 1e-6 * WATER_DENSITY / ICE_DENSITY;
        match params.retreat {
            _ if held => {}
            Retreat::DeltaH(class) => self.apply_delta_h(dv_km3, class, params),
            Retreat::DeltaHBySize => {
                // The class follows the whole outline (the part in this unit can be small).
                let whole = self
                    .bands
                    .iter()
                    .map(|b| b.outline_area_km2)
                    .fold(0.0, f64::max);
                let size = if whole > 0.0 { whole } else { area_before };
                self.apply_delta_h(dv_km3, DeltaHClass::from_area_km2(size), params)
            }
            Retreat::VolumeArea { gamma } => self.apply_volume_area(dv_km3, gamma),
        }
        let surveyed: f64 = self.bands.iter().map(|b| b.survey_area_km2).sum();
        let left = if surveyed > 0.0 {
            self.area_km2() / surveyed
        } else {
            1.0
        };
        for b in &mut self.bands {
            let mean = b.balance_history_mm.iter().sum::<f64>() / FIRN_YEARS as f64;
            b.ice_feedback = params.feedback.year_factor(mean, left);
        }
        YearBalance {
            specific_balance_mm: if area_before > 0.0 {
                balance_km2_mm / area_before
            } else {
                0.0
            },
            area_before_km2: area_before,
            area_after_km2: self.area_km2(),
            volume_change_km3: if held { 0.0 } else { dv_km3 },
            withheld_km3: if held { dv_km3 } else { 0.0 },
            by_outline: Vec::new(),
        }
    }

    /// Delta-h redistribution of a volume change `dv_km3` (ice).
    fn apply_delta_h(&mut self, dv_km3: f64, class: DeltaHClass, params: &GlacierParams) {
        let exponent = params.band_area_exponent;
        if dv_km3 >= 0.0 {
            let area = self.area_km2();
            if area > 0.0 {
                let dh_m = dv_km3 * 1000.0 / area; // km3/km2 = km -> m
                for b in self.bands.iter_mut().filter(|b| b.area_km2 > 0.0) {
                    b.change_thickness(dh_m, exponent);
                }
            }
            return;
        }
        let mut deficit_km3 = -dv_km3;
        for _ in 0..=self.bands.len() {
            let active: Vec<usize> = (0..self.bands.len())
                .filter(|&i| self.bands[i].area_km2 > 0.0)
                .collect();
            if active.is_empty() || deficit_km3 <= 0.0 {
                break;
            }
            let zmin = self.bands[active[0]].elevation_m;
            let zmax = self.bands[active[active.len() - 1]].elevation_m;
            let mut weights: Vec<f64> = active
                .iter()
                .map(|&i| {
                    let hr = if zmax > zmin {
                        (zmax - self.bands[i].elevation_m) / (zmax - zmin)
                    } else {
                        1.0
                    };
                    class.dh(hr)
                })
                .collect();
            let mut denom: f64 = active
                .iter()
                .zip(&weights)
                .map(|(&i, w)| self.bands[i].area_km2 * w)
                .sum();
            if params.even_thinning > 0.0 && denom > 0.0 {
                let mean = denom / self.area_km2();
                let u = params.even_thinning;
                for w in &mut weights {
                    *w = (1.0 - u) * *w / mean + u;
                }
                denom = self.area_km2();
            }
            if denom <= 0.0 {
                // Degenerate shape: spread uniformly.
                let area = self.area_km2();
                let fs_m = deficit_km3 * 1000.0 / area;
                for &i in &active {
                    let take = fs_m.min(self.bands[i].ice_thickness_m);
                    deficit_km3 -= take * self.bands[i].area_km2 / 1000.0;
                    self.bands[i].change_thickness(-take, exponent);
                }
                continue;
            }
            let fs_m = deficit_km3 * 1000.0 / denom; // size of the lowering, m
            let violators: Vec<usize> = active
                .iter()
                .zip(&weights)
                .filter(|&(&i, &w)| fs_m * w > self.bands[i].ice_thickness_m)
                .map(|(&i, _)| i)
                .collect();
            if violators.is_empty() {
                for (&i, &w) in active.iter().zip(&weights) {
                    self.bands[i].change_thickness(-fs_m * w, exponent);
                }
                deficit_km3 = 0.0;
            } else {
                for i in violators {
                    let b = &mut self.bands[i];
                    deficit_km3 -= b.area_km2 * b.ice_thickness_m / 1000.0;
                    b.ice_thickness_m = 0.0;
                    b.area_km2 = 0.0;
                }
            }
        }
    }

    /// Volume-area scaling of a volume change `dv_km3` (ice); see [`Retreat::VolumeArea`].
    fn apply_volume_area(&mut self, dv_km3: f64, gamma: f64) {
        let v_old = self.ice_volume_km3();
        let a_old = self.area_km2();
        if v_old <= 0.0 || a_old <= 0.0 {
            return;
        }
        let v_new = v_old + dv_km3;
        if v_new <= 1e-12 {
            for b in &mut self.bands {
                b.area_km2 = 0.0;
                b.ice_thickness_m = 0.0;
            }
            return;
        }
        let a_new = (a_old * (v_new / v_old).powf(1.0 / gamma)).min(a_old);
        let mut to_remove = a_old - a_new;
        for b in self.bands.iter_mut().filter(|b| b.area_km2 > 0.0) {
            if to_remove <= 0.0 {
                break;
            }
            if b.area_km2 <= to_remove {
                to_remove -= b.area_km2;
                b.area_km2 = 0.0;
                b.ice_thickness_m = 0.0;
            } else {
                b.area_km2 -= to_remove;
                to_remove = 0.0;
            }
        }
        let v_rest = self.ice_volume_km3();
        if v_rest > 0.0 {
            let s = v_new / v_rest;
            for b in self.bands.iter_mut().filter(|b| b.area_km2 > 0.0) {
                let new_th = b.ice_thickness_m * s;
                b.elevation_m += new_th - b.ice_thickness_m;
                b.ice_thickness_m = new_th;
            }
        }
    }
}

fn one() -> f64 {
    1.0
}

crate::snapshot! { GlacierBand {
    saved {
        // The surface sinks as the ice melts.
        elevation_m: f64,
        area_km2: f64,
        ice_thickness_m: f64,
        snow: Snowpack,
        ice_melt_year_mm: f64,
        balance_history_mm: [f64; FIRN_YEARS],
        history_len: usize,
        firn: bool,
        ice_albedo: Option<f64>,
        outline_area_km2: f64,
        outline: u32,
        precipitation_factor: f64,
        // Absent in campaigns saved before the season of the factor: the whole year.
        #[serde(default)]
        factor_season: Option<(u32, u32)>,
        // Absent in campaigns saved before the melt factor of a band.
        #[serde(default = "one")]
        melt_factor: f64,
        // Absent in campaigns saved before the band area exponent, which they do not use.
        #[serde(default)]
        survey_area_km2: f64,
        #[serde(default)]
        survey_thickness_m: f64,
        // Absent in older campaigns: no feedback.
        #[serde(default = "one")]
        ice_feedback: f64,
    }
    // Static, but it moves with its band: `Glacier` puts it back.
    runtime { radiation_factor }
} }

/// Key of a terrain factor: FNV-1a over the bits of its values, 0 without one.
fn terrain_key(factor: Option<&[f32]>) -> u64 {
    factor.map_or(0, |f| {
        f.iter().fold(0xcbf2_9ce4_8422_2325, |h, x| {
            (h ^ u64::from(x.to_bits())).wrapping_mul(0x0100_0000_01b3)
        })
    })
}

/// State of a glacier as it is saved.
#[derive(serde::Serialize)]
pub struct GlacierRef<'a> {
    bands: Vec<<GlacierBand as crate::snapshot::Snapshot>::Ref<'a>>,
    terrain: Vec<u64>,
}

/// State of a glacier as it is read back.
#[derive(serde::Deserialize)]
pub struct GlacierOwned {
    bands: Vec<<GlacierBand as crate::snapshot::Snapshot>::Owned>,
    terrain: Vec<u64>,
}

/// The bands are sorted by elevation at the end of every year. The bands of two outlines in one
/// unit can therefore change places, and the static terrain factor of a band is found by its key,
/// not by the position of the band.
impl crate::snapshot::Snapshot for Glacier {
    type Ref<'a> = GlacierRef<'a>;
    type Owned = GlacierOwned;

    fn capture(&self) -> GlacierRef<'_> {
        let Self { bands } = self;
        GlacierRef {
            bands: bands.iter().map(|b| b.capture()).collect(),
            terrain: bands
                .iter()
                .map(|b| terrain_key(b.radiation_factor.as_deref()))
                .collect(),
        }
    }

    fn restore(&mut self, saved: GlacierOwned) -> Result<(), String> {
        let factors: std::collections::BTreeMap<u64, _> = self
            .bands
            .iter()
            .map(|b| {
                let f = b.radiation_factor.clone();
                (terrain_key(f.as_deref()), f)
            })
            .collect();
        self.bands.restore(saved.bands)?;
        if saved.terrain.len() != self.bands.len() {
            return Err("terrain: another number of bands".into());
        }
        for (b, key) in self.bands.iter_mut().zip(saved.terrain) {
            b.radiation_factor = factors
                .get(&key)
                .ok_or("terrain: another terrain factor of the radiation")?
                .clone();
        }
        Ok(())
    }

    fn fixed(&self, path: &str, out: &mut Vec<(String, u64)>) {
        let mut keys: Vec<u64> = self
            .bands
            .iter()
            .map(|b| terrain_key(b.radiation_factor.as_deref()))
            .collect();
        keys.sort_unstable();
        out.push((
            format!("{path}.terrain"),
            crate::snapshot::debug_hash(&keys),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bands() -> Vec<GlacierBand> {
        // Eight bands of 100 m from 2600 to 3300 m; thicker in the middle.
        (0..8)
            .map(|i| {
                let z = 2600.0 + 100.0 * i as f64;
                let th = 120.0 - 10.0 * (i as f64 - 3.0).abs() * 2.0;
                GlacierBand::new(z, 0.5 + 0.1 * i as f64, th)
            })
            .collect()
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

    /// Reference weather at 2000 m with a seasonal cycle; `warming` shifts temperature, K.
    fn weather(rng: &mut Lcg, day: usize, warming: f64) -> SnowInput {
        let s = (day as f64 / 365.0 * std::f64::consts::TAU).cos();
        SnowInput {
            precipitation_mm: if rng.next() < 0.4 {
                25.0 * rng.next().powi(2)
            } else {
                0.0
            },
            temperature_c: 4.0 - 11.0 * s + 5.0 * (rng.next() - 0.5) + warming,
            shortwave_mj: ((15.0 - 11.0 * s) * (0.4 + 0.6 * rng.next())).max(1.0),
            clear_sky_mj: (17.0 - 13.0 * s).max(1.0),
            vapour_pressure_kpa: 0.6,
            wind_ms: 1.0 + 4.0 * rng.next(),
            pressure_kpa: 80.0,
            underlying_albedo: 0.3,
        }
    }

    fn run_years(g: &mut Glacier, p: &GlacierParams, years: usize, warming: f64, seed: u64) -> f64 {
        let mut rng = Lcg(seed);
        let mut net_km2_mm = 0.0;
        for _ in 0..years {
            for day in 0..365 {
                let w = weather(&mut rng, day, warming);
                let f = g.step(p, &w, 2000.0);
                net_km2_mm += f.area_km2 * (f.rain + f.snowfall + f.vapour - f.runoff);
            }
            g.end_of_year(p);
        }
        net_km2_mm
    }

    /// Radiation model with the turbulent flux of the melting surface on snow and ice.
    fn turbulent_params(retreat: Retreat) -> GlacierParams {
        let tp = |z0: f64| crate::turbulent::TurbulentParams {
            roughness_m: z0,
            scalar_ratio: 0.01,
            height_m: 2.0,
            stability: crate::turbulent::Stability::Richardson,
            wind_factor: 2.0,
        };
        GlacierParams {
            retreat,
            ice: IceParams {
                temp_factor: 0.5,
                shortwave_factor: 1.5,
                turbulent: Some(tp(0.00224)),
                ..IceParams::default()
            },
            snow: SnowParams {
                melt: MeltModel::Pellicciotti {
                    temp_factor: 0.5,
                    shortwave_factor: 1.5,
                    t_threshold: 1.0,
                },
                turbulent: Some(tp(0.002)),
                ..SnowParams::default()
            },
            ..GlacierParams::default()
        }
    }

    /// Mass balance with the turbulent flux: precipitation plus condensation minus evaporation and
    /// runoff equals the change of snow and ice over 15 years, for both retreat methods, also when
    /// the evaporation exceeds the melt (dry air).
    #[test]
    fn turbulent_flux_closes_the_glacier_water_balance() {
        for retreat in [
            Retreat::DeltaH(DeltaHClass::Medium),
            Retreat::VolumeArea { gamma: BAHR_GAMMA },
        ] {
            let p = turbulent_params(retreat);
            let mut g = Glacier::new(bands());
            let (s0, v0) = (g.water_storage_km2_mm(), g.ice_volume_km3());
            let net = run_years(&mut g, &p, 15, 5.0, 3);
            assert!(g.ice_volume_km3() < v0, "{retreat:?}: no ice loss");
            let ds = g.water_storage_km2_mm() - s0;
            assert!(
                (net - ds).abs() < 1e-6 * s0.max(1.0),
                "{retreat:?}: net {net} vs storage change {ds}"
            );
            for b in &g.bands {
                assert!(b.ice_thickness_m >= 0.0 && b.snow.swe >= 0.0 && b.snow.liquid >= 0.0);
            }
        }
        // Dry air on bare ice: evaporation takes the melt water and then ice; mass still closes.
        let p = turbulent_params(Retreat::DeltaHBySize);
        let mut g = Glacier::new(vec![GlacierBand::new(3000.0, 1.0, 50.0)]);
        let s0 = g.water_storage_km2_mm();
        let mut dry = SnowInput {
            precipitation_mm: 0.0,
            temperature_c: 1.5,
            shortwave_mj: 0.0,
            clear_sky_mj: 30.0,
            vapour_pressure_kpa: 0.1,
            wind_ms: 6.0,
            pressure_kpa: 70.0,
            underlying_albedo: 0.3,
        };
        let f = g.step(&p, &dry, 3000.0);
        assert!(
            f.vapour < 0.0 && f.runoff == 0.0 && f.ice_melt > 0.0,
            "{f:?}"
        );
        dry.vapour_pressure_kpa = 0.9; // humid: condensate runs off with the melt
        let f2 = g.step(&p, &dry, 3000.0);
        assert!(f2.vapour > 0.0 && f2.runoff > f2.ice_melt, "{f2:?}");
        let ds = g.water_storage_km2_mm() - s0;
        let net = f.vapour - f.runoff + f2.vapour - f2.runoff;
        assert!((net - ds).abs() < 1e-9, "{net} vs {ds}");
    }

    /// Energy closure of the melting surface: on snow-free days the ice melt times the latent heat
    /// of fusion equals the energy of eq. 3 of Pellicciotti et al. (2005) plus the sensible and
    /// latent heat (`crate::turbulent`) when positive, and the vapour carries the latent heat
    /// (`E L_v = LE`); on snow the pack's energy closes day by day.
    #[test]
    fn turbulent_flux_closes_the_surface_energy_balance() {
        let p = turbulent_params(Retreat::DeltaHBySize);
        let mut rng = Lcg(17);
        let mut checked = 0;
        for day in 0..3650 {
            let mut w = weather(&mut rng, day, 4.0);
            w.precipitation_mm = 0.0;
            let mut g = Glacier::new(vec![GlacierBand::new(2000.0, 1.0, 200.0)]);
            let f = g.step(&p, &w, 2000.0);
            let t = w.temperature_c;
            let eti = if t > p.ice.t_threshold {
                p.ice.temp_factor * t
                    + p.ice.shortwave_factor * (1.0 - p.ice.albedo) * w.shortwave_mj
            } else {
                0.0
            };
            let tf = crate::turbulent::melting_surface(
                p.ice.turbulent.as_ref().unwrap(),
                t,
                w.vapour_pressure_kpa,
                w.wind_ms,
                w.pressure_kpa,
            );
            let energy = LATENT_FUSION * eti + tf.energy_mj();
            let melt_energy = LATENT_FUSION * f.ice_melt;
            if f.runoff > 0.0 || f.vapour >= 0.0 {
                // Melt water left after the evaporation: the melt is the energy, the vapour E.
                assert!((melt_energy - energy.max(0.0)).abs() < 1e-9, "day {day}");
                assert!((f.vapour - tf.vapour_mm).abs() < 1e-9);
                assert!(
                    (f.vapour * crate::turbulent::LATENT_VAPORISATION / 1e6 - tf.latent_w * 0.0864)
                        .abs()
                        < 1e-9
                );
                checked += 1;
            }
            assert!((f.runoff - (f.ice_melt + f.vapour)).abs() < 1e-9);
        }
        assert!(checked > 1000);
        // Snow: energy in (eq. 3 plus turbulent heat) = latent heat of the melt + unused energy.
        let mut pack = Snowpack {
            swe: 3000.0,
            ..Snowpack::default()
        };
        let mut rng = Lcg(23);
        for day in 0..3650 {
            let w = weather(&mut rng, day, 4.0);
            let sf = pack.step(&p.snow, &w);
            assert!(
                (sf.energy_in - sf.energy_dissipated - LATENT_FUSION * sf.melt).abs() < 1e-9,
                "day {day}"
            );
        }
    }

    #[test]
    fn water_balance_closes_over_years_delta_h_and_volume_area() {
        for retreat in [
            Retreat::DeltaH(DeltaHClass::Medium),
            Retreat::VolumeArea { gamma: BAHR_GAMMA },
        ] {
            for (model, warming) in [
                (MeltModel::pellicciotti_published(), 6.0),
                (MeltModel::EnergyBalance, 14.0),
            ] {
                let p = GlacierParams {
                    retreat,
                    snow: SnowParams {
                        melt: model,
                        ..SnowParams::default()
                    },
                    ..GlacierParams::default()
                };
                let mut g = Glacier::new(bands());
                let s0 = g.water_storage_km2_mm();
                let v0 = g.ice_volume_km3();
                let net = run_years(&mut g, &p, 15, warming, 3);
                assert!(g.ice_volume_km3() < v0, "{retreat:?}: no ice loss");
                let ds = g.water_storage_km2_mm() - s0;
                assert!(
                    (net - ds).abs() < 1e-6 * s0.max(1.0),
                    "{retreat:?}: net {net} vs storage change {ds}"
                );
                for b in &g.bands {
                    assert!(b.ice_thickness_m >= 0.0 && b.area_km2 >= 0.0);
                    assert!(b.snow.swe >= 0.0 && b.snow.liquid >= 0.0);
                }
            }
        }
    }

    #[test]
    fn feedbacks_of_the_ice_surface_close_the_balance_and_raise_the_loss() {
        use crate::glacier_feedback::IceFeedback;
        let run = |feedback| {
            let mut p = GlacierParams {
                feedback,
                ..GlacierParams::default()
            };
            p.ice.shortwave_factor = 0.0;
            p.ice.temp_factor = 5.0;
            let mut g = Glacier::new(bands());
            let s0 = g.water_storage_km2_mm();
            let net = run_years(&mut g, &p, 15, 6.0, 3);
            let ds = g.water_storage_km2_mm() - s0;
            assert!((net - ds).abs() < 1e-6 * s0.max(1.0), "{net} vs {ds}");
            for b in &g.bands {
                assert!(b.ice_thickness_m >= 0.0 && b.area_km2 >= 0.0);
                assert!(b.ice_feedback >= 1.0);
            }
            g.ice_volume_km3()
        };
        let off = run(IceFeedback::default());
        for one in 0..3 {
            let s = |k: usize| if k == one { 0.3 } else { 0.0 };
            let on = run(IceFeedback {
                darkening: s(0),
                season: s(1),
                recoupling: s(2),
            });
            assert!(on < off, "feedback {one}: {on} of {off}");
        }
    }

    #[test]
    fn area_shrinks_under_sustained_negative_balance() {
        for retreat in [
            Retreat::DeltaH(DeltaHClass::Medium),
            Retreat::VolumeArea { gamma: BAHR_GAMMA },
        ] {
            let p = GlacierParams {
                retreat,
                ..GlacierParams::default()
            };
            let mut g = Glacier::new(bands());
            let mut rng = Lcg(9);
            let (a0, v0) = (g.area_km2(), g.ice_volume_km3());
            let mut last = a0;
            for _ in 0..25 {
                for day in 0..365 {
                    g.step(&p, &weather(&mut rng, day, 5.0), 2000.0);
                }
                let y = g.end_of_year(&p);
                assert!(y.specific_balance_mm < 0.0);
                assert!(g.area_km2() <= last + 1e-12);
                last = g.area_km2();
            }
            assert!(
                g.area_km2() < 0.9 * a0,
                "{retreat:?}: {} of {a0}",
                g.area_km2()
            );
            assert!(g.ice_volume_km3() < v0);
        }
    }

    #[test]
    fn ice_melts_only_after_snow_is_gone() {
        let p = GlacierParams::default();
        let mut g = Glacier::new(bands());
        // Snow on the glacier first, then a warm sunny spell.
        let snow_day = SnowInput {
            precipitation_mm: 40.0,
            temperature_c: -12.0,
            shortwave_mj: 5.0,
            clear_sky_mj: 10.0,
            vapour_pressure_kpa: 0.2,
            wind_ms: 2.0,
            pressure_kpa: 80.0,
            underlying_albedo: 0.3,
        };
        g.step(&p, &snow_day, 2000.0);
        let warm = SnowInput {
            precipitation_mm: 0.0,
            temperature_c: 12.0,
            shortwave_mj: 25.0,
            clear_sky_mj: 28.0,
            ..snow_day
        };
        let mut saw_snow_phase = false;
        let mut saw_ice_melt = false;
        for _ in 0..40 {
            let before: Vec<f64> = g.bands.iter().map(|b| b.ice_melt_year_mm).collect();
            g.step(&p, &warm, 2000.0);
            for (b, m0) in g.bands.iter().zip(before) {
                let melted = b.ice_melt_year_mm - m0;
                if melted > 0.0 {
                    saw_ice_melt = true;
                    assert!(b.snow.swe <= 0.0, "ice melt under {} mm snow", b.snow.swe);
                }
                if b.snow.swe > 0.0 {
                    saw_snow_phase = true;
                    assert!(melted == 0.0);
                }
            }
        }
        assert!(saw_snow_phase && saw_ice_melt);
    }

    #[test]
    fn ice_melt_matches_published_formula() {
        // Bare ice, T = 5 C, G = 500 W m-2 in every hour, albedo 0.34, published constants:
        // 24 h x (0.05 * 5 + 0.0094 * (1 - 0.34) * 500) mm.
        let p = GlacierParams::default();
        let mut g = Glacier::new(vec![GlacierBand::new(2000.0, 1.0, 100.0)]);
        let i = SnowInput {
            precipitation_mm: 0.0,
            temperature_c: 5.0,
            shortwave_mj: 500.0 * 0.0864,
            clear_sky_mj: 30.0,
            vapour_pressure_kpa: 0.5,
            wind_ms: 2.0,
            pressure_kpa: 80.0,
            underlying_albedo: 0.34,
        };
        let f = g.step(&p, &i, 2000.0);
        let expected = 24.0 * (0.05 * 5.0 + 0.0094 * 0.66 * 500.0);
        assert!(
            (f.ice_melt - expected).abs() < 1e-9,
            "{} vs {expected}",
            f.ice_melt
        );
        assert!((f.runoff - expected).abs() < 1e-9);
    }

    #[test]
    fn volume_area_scaling_reference_values() {
        // Bahr et al. (1997): V = 0.034 A^1.375 (km3, km2), so 10 km2 hold about 0.81 km3.
        assert!((bahr_volume_km3(10.0) - 0.806).abs() < 0.01);
        assert!((bahr_area_km2(bahr_volume_km3(7.3)) - 7.3).abs() < 1e-9);
    }

    /// The three functions written exactly as printed in fig. 3b of Huss et al. (2010).
    #[test]
    fn delta_h_matches_printed_expressions() {
        for i in 0..=20 {
            let h = f64::from(i) / 20.0;
            let large = ((h - 0.02).powi(6) + 0.12 * (h - 0.02)).clamp(0.0, 1.0);
            let medium = ((h - 0.05).powi(4) + 0.19 * (h - 0.05) + 0.01).clamp(0.0, 1.0);
            let small = ((h - 0.30).powi(2) + 0.60 * (h - 0.30) + 0.09).clamp(0.0, 1.0);
            assert!((DeltaHClass::Large.dh(h) - large).abs() < 1e-12, "{h}");
            assert!((DeltaHClass::Medium.dh(h) - medium).abs() < 1e-12, "{h}");
            assert!((DeltaHClass::Small.dh(h) - small).abs() < 1e-12, "{h}");
        }
    }

    #[test]
    fn delta_h_functions_reference_values() {
        // The fitted functions of Huss et al. (2010) fig. 3b are ~0 at the top of the
        // glacier and ~1 at the terminus for all three classes.
        for c in [DeltaHClass::Large, DeltaHClass::Medium, DeltaHClass::Small] {
            assert!(c.dh(0.0) < 0.01, "{c:?}");
            assert!((c.dh(1.0) - 1.0).abs() < 0.01, "{c:?}");
        }
        assert_eq!(DeltaHClass::from_area_km2(30.0), DeltaHClass::Large);
        assert_eq!(DeltaHClass::from_area_km2(10.0), DeltaHClass::Medium);
        assert_eq!(DeltaHClass::from_area_km2(1.0), DeltaHClass::Small);
        // Larger glaciers keep their upper part nearly unchanged: lowest thinning at mid-height.
        assert!(DeltaHClass::Large.dh(0.5) < DeltaHClass::Small.dh(0.5));
    }

    #[test]
    fn delta_h_removes_exactly_the_mass_change() {
        let mut g = Glacier::new(bands());
        let v0 = g.ice_volume_km3();
        let p = GlacierParams::default();
        g.apply_delta_h(-0.05, DeltaHClass::Medium, &p);
        assert!((v0 - g.ice_volume_km3() - 0.05).abs() < 1e-12);
        // Terminus thins more than the top.
        let fresh = Glacier::new(bands());
        let low = fresh.bands[0].ice_thickness_m - g.bands[0].ice_thickness_m;
        let high = fresh.bands[7].ice_thickness_m - g.bands[7].ice_thickness_m;
        assert!(low > high);
        // More loss than ice: the glacier disappears and the volume does not go negative.
        g.apply_delta_h(-100.0, DeltaHClass::Medium, &p);
        assert!(g.area_km2() == 0.0 && g.ice_volume_km3() == 0.0);
    }

    /// Two outlines in one glacier object: each closes its year on its own, the balances add
    /// up to the total, and mass is conserved per outline (no mass moves between outlines).
    #[test]
    fn outlines_close_their_years_separately() {
        let mut bands = Vec::new();
        for i in 0..5 {
            let z = 2600.0 + 100.0 * f64::from(i);
            bands.push(GlacierBand::new(z, 1.0, 80.0).with_outline(0, 0.0));
            bands.push(GlacierBand::new(z + 50.0, 0.4, 60.0).with_outline(1, 0.0));
        }
        let mut g = Glacier::new(bands);
        // Outline 0 melts 1000 mm, outline 1 gains 200 mm of surviving snow.
        for b in g.bands.iter_mut() {
            if b.outline == 0 {
                b.ice_melt_year_mm = 1000.0;
            } else {
                b.snow.swe = 200.0;
            }
        }
        let v1_before: f64 = g
            .bands
            .iter()
            .filter(|b| b.outline == 1)
            .map(|b| b.area_km2 * b.ice_thickness_m)
            .sum();
        let p = GlacierParams {
            retreat: Retreat::DeltaHBySize,
            ..GlacierParams::default()
        };
        let y = g.end_of_year(&p);
        assert_eq!(y.by_outline.len(), 2);
        let (b0, b1) = (&y.by_outline[0].1, &y.by_outline[1].1);
        assert!((b0.specific_balance_mm + 1000.0).abs() < 1e-9);
        assert!((b1.specific_balance_mm - 200.0).abs() < 1e-9);
        let total = (b0.specific_balance_mm * b0.area_before_km2
            + b1.specific_balance_mm * b1.area_before_km2)
            / (b0.area_before_km2 + b1.area_before_km2);
        assert!((y.specific_balance_mm - total).abs() < 1e-9);
        // Outline 1 gained ice: 200 mm w.e. over 2 km2 = 0.4 km2 x 200 mm / 0.9 ice.
        let v1_after: f64 = g
            .bands
            .iter()
            .filter(|b| b.outline == 1)
            .map(|b| b.area_km2 * b.ice_thickness_m)
            .sum();
        assert!((v1_after - v1_before - 2.0 * 200.0 / 0.9 / 1000.0).abs() < 1e-9);
        assert!(b0.area_after_km2 <= b0.area_before_km2);
    }

    /// A band that sinks below a band of another outline changes its place; a restored glacier
    /// keeps outline and terrain factor with the right band.
    #[test]
    fn a_snapshot_survives_bands_that_change_places() {
        use crate::snapshot::Snapshot;
        let band = |z: f64, outline: u32, factor: f32| {
            let mut b = GlacierBand::new(z, 1.0, 80.0).with_outline(outline, 3.0);
            b.radiation_factor = Some(vec![factor; 365].into());
            b
        };
        let fresh = Glacier::new(vec![band(2600.0, 0, 0.8), band(2610.0, 1, 1.1)]);
        let mut played = fresh.clone();
        played.bands[1].ice_melt_year_mm = 30_000.0;
        played.end_of_year(&GlacierParams::default());
        assert_eq!(played.bands[0].outline, 1, "the bands changed places");
        let bytes = rmp_serde::to_vec_named(&played.capture()).unwrap();
        let mut loaded = fresh.clone();
        loaded
            .restore(rmp_serde::from_slice(&bytes).unwrap())
            .unwrap();
        assert_eq!(loaded, played);
        let fixed = |g: &Glacier| {
            let mut out = Vec::new();
            g.fixed("g", &mut out);
            out
        };
        assert_eq!(fixed(&played), fixed(&fresh));
    }

    /// Huss and Hock (2015, section 3.1.4): firn melts with the mean of the snow and ice factors
    /// while the mean balance of the last five years is positive, then like ice.
    #[test]
    fn firn_melts_slower_than_ice_until_five_negative_years_pass() {
        let mut p = GlacierParams {
            lapse_rate: 0.0,
            ..GlacierParams::default()
        };
        p.ice.shortwave_factor = 0.0;
        p.ice.temp_factor = 8.0;
        p.ice.t_threshold = 0.0;
        p.ice.firn_melt_ratio = Some(0.5 * (1.0 + 4.0 / 8.0));
        let warm = SnowInput {
            precipitation_mm: 0.0,
            temperature_c: 5.0,
            shortwave_mj: 0.0,
            clear_sky_mj: 30.0,
            vapour_pressure_kpa: 0.6,
            wind_ms: 2.0,
            pressure_kpa: 80.0,
            underlying_albedo: 0.34,
        };
        // Upper band above the median is firn at the start, the lower one is ice.
        let mut g = Glacier::new(vec![
            GlacierBand::new(2500.0, 1.0, 100.0),
            GlacierBand::new(3200.0, 1.0, 100.0),
        ]);
        assert!(!g.bands[0].firn && g.bands[1].firn);
        g.step(&p, &warm, 2000.0);
        let (ice, firn) = (g.bands[0].ice_melt_year_mm, g.bands[1].ice_melt_year_mm);
        assert!((ice - 8.0 * 5.0).abs() < 1e-9, "{ice}");
        assert!((firn / ice - 0.75).abs() < 1e-9, "{firn}");
        // The first year-end (partial year) and a positive first full year keep the firn.
        g.end_of_year(&p);
        assert!(g.bands[1].firn);
        g.bands[1].snow.swe = 300.0;
        g.end_of_year(&p);
        assert!(g.bands[1].firn);
        // A history of +300 mm turns to ice only once the mean of the five years is negative:
        // after the fourth year of -100 mm.
        let mut was = Vec::new();
        for _ in 0..4 {
            g.bands[1].ice_melt_year_mm = 100.0;
            g.end_of_year(&p);
            was.push(g.bands[1].firn);
        }
        assert_eq!(was, [true, true, true, false]);
    }

    /// With the radiation term on, a firn surface differs from ice by its albedo only
    /// (Pellicciotti et al. 2005 use one temperature factor; Oerlemans and Knap 1998 albedos).
    #[test]
    fn firn_differs_from_ice_by_albedo_in_the_radiation_model() {
        let p = GlacierParams {
            lapse_rate: 0.0,
            ice: IceParams {
                firn_melt_ratio: Some(0.8),
                ..IceParams::default()
            },
            ..GlacierParams::default()
        };
        let i = SnowInput {
            precipitation_mm: 0.0,
            temperature_c: 5.0,
            shortwave_mj: 25.0,
            clear_sky_mj: 30.0,
            vapour_pressure_kpa: 0.6,
            wind_ms: 2.0,
            pressure_kpa: 80.0,
            underlying_albedo: 0.34,
        };
        let mut g = Glacier::new(vec![
            GlacierBand::new(2500.0, 1.0, 100.0),
            GlacierBand::new(3200.0, 1.0, 100.0),
        ]);
        assert!(!g.bands[0].firn && g.bands[1].firn);
        g.step(&p, &i, 2000.0);
        let (ice, firn) = (g.bands[0].ice_melt_year_mm, g.bands[1].ice_melt_year_mm);
        let (tf, srf) = (p.ice.temp_factor, p.ice.shortwave_factor);
        assert!((ice - (tf * 5.0 + srf * (1.0 - 0.34) * 25.0)).abs() < 1e-9);
        assert!((firn - (tf * 5.0 + srf * (1.0 - 0.53) * 25.0)).abs() < 1e-9);
        assert!(firn < ice);
    }

    /// An observed ice albedo replaces the ice albedo of the radiation model and scales the
    /// degree-day factor of the temperature-index model by the absorbed shortwave share; without
    /// it nothing changes.
    #[test]
    fn observed_ice_albedo_in_both_melt_models() {
        let i = SnowInput {
            precipitation_mm: 0.0,
            temperature_c: 5.0,
            shortwave_mj: 25.0,
            clear_sky_mj: 30.0,
            vapour_pressure_kpa: 0.6,
            wind_ms: 2.0,
            pressure_kpa: 80.0,
            underlying_albedo: 0.34,
        };
        let melt = |p: &GlacierParams, observed: Option<f64>| {
            let mut b = GlacierBand::new(2500.0, 1.0, 100.0);
            b.ice_albedo = observed;
            let mut g = Glacier::new(vec![b]);
            g.step(p, &i, 2500.0);
            g.bands[0].ice_melt_year_mm
        };
        let radiation = GlacierParams {
            lapse_rate: 0.0,
            ..GlacierParams::default()
        };
        let (tf, srf) = (radiation.ice.temp_factor, radiation.ice.shortwave_factor);
        assert!((melt(&radiation, None) - (tf * 5.0 + srf * 0.66 * 25.0)).abs() < 1e-9);
        assert!((melt(&radiation, Some(0.2)) - (tf * 5.0 + srf * 0.8 * 25.0)).abs() < 1e-9);
        let mut index = radiation.clone();
        index.ice.shortwave_factor = 0.0;
        index.ice.temp_factor = 7.0;
        index.ice.t_threshold = 0.0;
        assert!((melt(&index, None) - 35.0).abs() < 1e-9);
        // Darker ice (0.2 against the reference 0.34) melts 0.8 / 0.66 times faster.
        assert!((melt(&index, Some(0.2)) - 35.0 * 0.8 / 0.66).abs() < 1e-9);
        index.ice.albedo_weight = 0.5;
        assert!((melt(&index, Some(0.2)) - 35.0 * (0.5 + 0.5 * 0.8 / 0.66)).abs() < 1e-9);
        // The reference albedo itself changes nothing.
        index.ice.albedo_weight = 1.0;
        assert!((melt(&index, Some(0.34)) - 35.0).abs() < 1e-9);
    }

    /// The size class follows the area of the whole outline, not the part in the glacier object.
    #[test]
    fn delta_h_class_follows_the_whole_outline() {
        let make = |outline_area: f64| {
            Glacier::new(
                (0..8)
                    .map(|k| {
                        GlacierBand::new(2600.0 + 100.0 * f64::from(k), 0.25, 80.0)
                            .with_outline(0, outline_area)
                    })
                    .collect(),
            )
        };
        let p = GlacierParams {
            retreat: Retreat::DeltaHBySize,
            ..GlacierParams::default()
        };
        let (mut small, mut large) = (make(1.0), make(30.0));
        for g in [&mut small, &mut large] {
            for b in g.bands.iter_mut() {
                b.ice_melt_year_mm = 1500.0;
            }
            g.end_of_year(&p);
        }
        // Same mass loss; the large-glacier function concentrates it nearer the terminus,
        // the small one spreads it higher up: the lowest band lowers differently.
        let (zs, zl) = (small.bands[0].elevation_m, large.bands[0].elevation_m);
        assert!((zs - zl).abs() > 1e-6, "{zs} {zl}");
        let v = |g: &Glacier| g.ice_volume_km3();
        assert!((v(&small) - v(&large)).abs() < 1e-9);
    }

    #[test]
    fn band_radiation_factor_scales_the_shortwave_of_ice_melt() {
        // Pellicciotti et al. 2005 eq. 3 with the band's terrain factor: M = TF T + SRF (1 - a) k G.
        let p = GlacierParams {
            snow: SnowParams {
                t_rain: 0.0,
                t_snow: -1.0,
                ..SnowParams::default()
            },
            ..GlacierParams::default()
        };
        let input = SnowInput {
            precipitation_mm: 0.0,
            temperature_c: 4.0,
            shortwave_mj: 25.0,
            clear_sky_mj: 30.0,
            vapour_pressure_kpa: 0.5,
            wind_ms: 2.0,
            pressure_kpa: 80.0,
            underlying_albedo: 0.34,
        };
        let melt = |factor: Option<f32>, day: Option<u32>| {
            let mut band = GlacierBand::new(2000.0, 1.0, 100.0);
            band.radiation_factor = factor.map(|k| vec![k; 365].into());
            let mut g = Glacier::new(vec![band]);
            g.step_on_day(&p, &input, 2000.0, day).ice_melt
        };
        let i = &p.ice;
        let expected =
            |k: f64| i.temp_factor * 4.0 + i.shortwave_factor * (1.0 - i.albedo) * k * 25.0;
        assert!((melt(None, Some(180)) - expected(1.0)).abs() < 1e-9);
        assert!((melt(Some(0.5), Some(180)) - expected(0.5)).abs() < 1e-6);
        // Without the day the factor is not applied.
        assert!((melt(Some(0.5), None) - expected(1.0)).abs() < 1e-9);
    }

    #[test]
    fn narrowing_bands_keep_the_mass_and_their_tongue() {
        for (exponent, even) in [(1.0 / 3.0, 0.0), (0.5, 0.35), (0.0, 0.35), (0.7, 1.0)] {
            let p = GlacierParams {
                band_area_exponent: exponent,
                even_thinning: even,
                ..GlacierParams::default()
            };
            let mut g = Glacier::new(bands());
            let v0 = g.ice_volume_km3();
            for k in 1..=5 {
                g.apply_delta_h(-0.02, DeltaHClass::Medium, &p);
                let lost = v0 - g.ice_volume_km3();
                assert!(
                    (lost - 0.02 * f64::from(k)).abs() < 1e-12,
                    "{exponent}: {lost}"
                );
            }
            let fresh = Glacier::new(bands());
            for (b, f) in g
                .bands
                .iter()
                .zip(&fresh.bands)
                .filter(|(b, _)| b.area_km2 > 0.0)
            {
                assert!(b.elevation_m <= f.elevation_m);
                let share = b.area_km2 * b.ice_thickness_m / (f.area_km2 * f.ice_thickness_m);
                assert!((b.area_km2 - f.area_km2 * share.powf(exponent)).abs() < 1e-9);
            }
            // The gain returns the volume, and no band grows beyond the survey.
            g.apply_delta_h(0.3, DeltaHClass::Medium, &p);
            assert!((g.ice_volume_km3() - (v0 - 0.1 + 0.3)).abs() < 1e-12);
            for (b, f) in g.bands.iter().zip(&fresh.bands) {
                assert!(b.area_km2 <= f.area_km2 + 1e-12);
            }
            g.apply_delta_h(-100.0, DeltaHClass::Medium, &p);
            assert!(g.area_km2() == 0.0 && g.ice_volume_km3() == 0.0);
        }
    }

    /// Parabolic bed of half-width `w = k sqrt(d)`: a depth `d` has the width `2 k sqrt(d)` and the
    /// cross-section `4/3 k d^1.5`, so the width falls with the square root of the depth (Huss and Hock
    /// 2015, eq. 12) and the surface with the depth.
    #[test]
    fn parabolic_band_follows_its_cross_section() {
        let (depth, after) = (90.0_f64, 40.0_f64);
        let mean = |d: f64| 2.0 / 3.0 * d;
        let mut b = GlacierBand::new(2500.0, 3.0, mean(depth));
        let width = (after / depth).sqrt();
        let loss = mean(depth) - width * mean(after);
        b.change_thickness(-loss, 1.0 / 3.0);
        assert!((b.area_km2 - 3.0 * width).abs() < 1e-9);
        assert!((b.ice_thickness_m - mean(after)).abs() < 1e-9);
        assert!((b.elevation_m - (2500.0 - (depth - after))).abs() < 1e-9);
    }

    #[test]
    fn even_thinning_reaches_the_top_of_the_glacier() {
        let sink = |even: f64| {
            let p = GlacierParams {
                even_thinning: even,
                ..GlacierParams::default()
            };
            let mut g = Glacier::new(bands());
            g.apply_delta_h(-0.02, DeltaHClass::Medium, &p);
            let fresh = Glacier::new(bands());
            let d = |i: usize| fresh.bands[i].elevation_m - g.bands[i].elevation_m;
            (d(0), d(7), 0.02 * 1000.0 / fresh.area_km2())
        };
        let (low, high, mean) = sink(1.0);
        assert!((low - mean).abs() < 1e-9 && (high - mean).abs() < 1e-9);
        let (low, high, mean) = sink(0.4);
        assert!(low > mean && high > 0.39 * mean && high < mean);
        assert!(sink(0.0).1 < 0.01 * sink(0.0).2);
    }
}
