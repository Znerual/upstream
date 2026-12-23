//! Hourly generation of wind and solar power from daily weather.
//!
//! The daily weather of the units (mean wind at 2 m, solar radiation, mean temperature), the shares
//! of the units in the installed capacity and the capacity itself give the hourly generation of
//! a season ([`PowerModel::supply`]). Hours are hours of the day in the standard time of the
//! region ([`ShapeMeta::utc_offset_h`]), 24 a day; generation is the mean power of the hour, MW.
//!
//! Wind:
//! - The daily mean wind at 2 m goes back to 10 m by the relation it was made with (FAO-56, eq. 47)
//!   and up to the hub by the logarithmic wind profile, times a correction for the low wind of the
//!   reanalysis over open land ([`PowerParams::wind_speed_correction`]).
//! - The hours of the day come from [`WindShapes`]: the hourly wind speed of the unit's state over
//!   its daily mean, from the reanalysis hours of the same day, or of an analogue day for
//!   generated weather. The shape holds the speed, not the generation: the power curve then sees
//!   the hourly speed, and one curve serves the day and the hour.
//! - Over the day the wind at the hub does not follow the wind at 10 m: by day the heated ground mixes
//!   fast air down, so the surface wind has its maximum at noon while the wind at 100 m is flat or has its
//!   maximum at night (reversal of the daily cycle with height, Wieringa 1989, Boundary-Layer Meteorology 47,
//!   85-110). The ratio of hub wind to surface wind is therefore multiplied by `exp(-m G)` with
//!   the irradiance `G` of the hour from the daily radiation and the solar geometry below
//!   ([`PowerParams::mixing_per_kw_m2`]). It lowers the ratio in summer against winter as well.
//! - Air density: the speed is multiplied by `(rho / rho0)^(1/3)` (IEC 61400-12-1 normalisation for
//!   turbines with active power control), with the density ratio from the daily mean temperature
//!   against 15 degrees C. The constant effect of the elevation is part of the speed correction.
//! - The power curve of one turbine is cubic between cut-in and rated speed (Lydia et al. 2014,
//!   Renewable and Sustainable Energy Reviews 30, 452-460). The turbines of a unit do not see the
//!   same wind at the same moment, so the curve is convolved with a normal distribution of the speed
//!   (multi-turbine power curve, Norgaard and Holttinen 2004, Nordic Wind Power Conference) with
//!   the standard deviation `a + b v` (Staffell and Pfenninger 2016, Energy 114, 1224-1239, eq. 1).
//!   Without it the generation rises and falls much too fast.
//!
//! Solar:
//! - The daily radiation is spread over the hours by solar geometry: the ratio of hourly to daily
//!   global radiation of Collares-Pereira and Rabl (1979), Solar Energy 22, 155-164, with the
//!   declination and the seasonal correction of solar time of FAO-56 (eqs. 24, 32 and 33).
//! - The cell is warmer than the air in proportion to the irradiance (Ross 1976), and the output
//!   falls linearly with the cell temperature above 25 degrees C.
//! - The irradiance is that on the horizontal plane; the performance ratio carries the gain of the
//!   tilt together with the losses.
//!
//! Nothing here draws random numbers: the same input gives the same output.

mod shapes;

pub use shapes::{
    HOURS, MEAN_CODES_PER_MS, SHAPE_CODES_PER_UNIT, ShapeMeta, ShapeState, WindShapes,
};

use std::f64::consts::PI;

use crate::pet::wind_at_2m;
use crate::waterbodies::Defaults;
use crate::weather::calendar::{civil_from_days, days_from_civil, format_date};

/// Temperature of the reference air density of a power curve (ISO standard atmosphere), K.
const REFERENCE_AIR_K: f64 = 288.15;

/// Cell temperature of the rated power of a module (standard test conditions), degrees C.
const REFERENCE_CELL_C: f64 = 25.0;

/// Height of the reanalysis wind behind the daily wind at 2 m, m.
const REANALYSIS_WIND_M: f64 = 10.0;

/// Parts of an hour over which the solar geometry is averaged.
const SUBSTEPS: usize = 4;

/// Parameters of the generation, from `regions/common/power.toml`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowerParams {
    /// Mean hub height of the turbines, m.
    pub hub_height_m: f64,
    /// Roughness length of the logarithmic wind profile, m.
    pub roughness_length_m: f64,
    /// Factor on the wind speed at the hub.
    pub wind_speed_correction: f64,
    /// Wind speeds at which a turbine starts, reaches its rated power and stops, m/s.
    pub cut_in_ms: f64,
    pub rated_ms: f64,
    pub cut_out_ms: f64,
    /// Standard deviation of the wind speed among the turbines of a unit: `smoothing_ms +
    /// smoothing_share * speed`, m/s.
    pub smoothing_ms: f64,
    pub smoothing_share: f64,
    /// Fall of the logarithm of the ratio of hub wind to surface wind per irradiance, 1/(kW m-2).
    pub mixing_per_kw_m2: f64,
    /// Generation over the generation of the power curve (wake, outages, electrical losses).
    pub wind_net_factor: f64,
    /// Loss of output per degree of the cell above 25 degrees C, 1/K.
    pub pv_temperature_coefficient_per_k: f64,
    /// Heating of the cell above the air, K per kW m-2.
    pub pv_heating_k_per_kw_m2: f64,
    /// Generation over the rated power times the irradiance on the horizontal plane, kW m-2.
    pub pv_performance_ratio: f64,
    /// Greatest distance in the year between a day and its analogue, days.
    pub analogue_window_days: f64,
    /// Weight of the days before and after against the day itself in the choice of the analogue.
    pub analogue_neighbour_weight: f64,
    /// Hours on each side of midnight over which two days from different record days are joined.
    pub joint_hours: f64,
}

impl PowerParams {
    /// Parses the parameter table; later layers override earlier ones key by key.
    pub fn from_layers(layers: &[&str]) -> Result<Self, String> {
        let table = Defaults::from_layers(layers)?;
        let get = |key: &str| table.number(&format!("{key}.value"));
        let p = Self {
            hub_height_m: get("wind.hub_height_m")?,
            roughness_length_m: get("wind.roughness_length_m")?,
            wind_speed_correction: get("wind.speed_correction")?,
            cut_in_ms: get("wind.cut_in_ms")?,
            rated_ms: get("wind.rated_ms")?,
            cut_out_ms: get("wind.cut_out_ms")?,
            smoothing_ms: get("wind.smoothing_ms")?,
            smoothing_share: get("wind.smoothing_share")?,
            mixing_per_kw_m2: get("wind.mixing_per_kw_m2")?,
            wind_net_factor: get("wind.net_factor")?,
            pv_temperature_coefficient_per_k: get("pv.temperature_coefficient_per_k")?,
            pv_heating_k_per_kw_m2: get("pv.heating_k_per_kw_m2")?,
            pv_performance_ratio: get("pv.performance_ratio")?,
            analogue_window_days: get("analogue.window_days")?,
            analogue_neighbour_weight: get("analogue.neighbour_weight")?,
            joint_hours: get("analogue.joint_hours")?,
        };
        let speeds = 0.0 < p.cut_in_ms && p.cut_in_ms < p.rated_ms && p.rated_ms < p.cut_out_ms;
        let profile = 0.0 < p.roughness_length_m && p.roughness_length_m < REANALYSIS_WIND_M;
        let positive = [
            p.wind_speed_correction,
            p.wind_net_factor,
            p.pv_performance_ratio,
        ];
        let not_negative = [
            p.smoothing_ms,
            p.smoothing_share,
            p.pv_temperature_coefficient_per_k,
            p.pv_heating_k_per_kw_m2,
            p.analogue_window_days,
            p.analogue_neighbour_weight,
            p.mixing_per_kw_m2,
            p.joint_hours,
        ];
        if !speeds
            || !profile
            || p.hub_height_m < REANALYSIS_WIND_M
            || positive.iter().any(|v| *v <= 0.0)
            || not_negative.iter().any(|v| *v < 0.0)
        {
            return Err(format!("power parameters out of range: {p:?}"));
        }
        Ok(p)
    }

    /// Wind speed at the hub over the wind speed at 2 m.
    pub fn hub_over_2m(&self) -> f64 {
        let profile = (self.hub_height_m / self.roughness_length_m).ln()
            / (REANALYSIS_WIND_M / self.roughness_length_m).ln();
        self.wind_speed_correction * profile / wind_at_2m(1.0, REANALYSIS_WIND_M)
    }
}

/// Factor on the wind speed that stands for the air density at the temperature `t_c` (degrees C).
pub fn density_speed_factor(t_c: f64) -> f64 {
    (REFERENCE_AIR_K / (t_c + 273.15).max(150.0)).cbrt()
}

/// Output of one turbine over its rated power at the hub-height wind speed `v`, m/s.
pub fn turbine_output(p: &PowerParams, v: f64) -> f64 {
    if v < p.cut_in_ms || v > p.cut_out_ms {
        return 0.0;
    }
    let start = p.cut_in_ms.powi(3);
    ((v.powi(3) - start) / (p.rated_ms.powi(3) - start)).min(1.0)
}

/// The power curve of the turbines of a unit, smoothed over their different winds and tabulated.
#[derive(Clone, Debug)]
pub struct FarmCurve {
    table: Vec<f64>,
}

impl FarmCurve {
    /// Table entries per m/s, and the greatest tabulated speed, m/s.
    const PER_MS: f64 = 20.0;
    const MAX_MS: f64 = 60.0;

    pub fn new(p: &PowerParams) -> Self {
        // Normal distribution in steps of 0.05 standard deviations up to 4.
        let nodes: Vec<(f64, f64)> = (-80..=80)
            .map(|i| f64::from(i) * 0.05)
            .map(|z| (z, (-0.5 * z * z).exp()))
            .collect();
        let total: f64 = nodes.iter().map(|n| n.1).sum();
        let entries = (Self::PER_MS * Self::MAX_MS) as usize;
        let table = (0..=entries)
            .map(|i| {
                let v = i as f64 / Self::PER_MS;
                let sd = p.smoothing_ms + p.smoothing_share * v;
                nodes
                    .iter()
                    .map(|(z, weight)| weight * turbine_output(p, v + z * sd))
                    .sum::<f64>()
                    / total
            })
            .collect();
        Self { table }
    }

    /// Mean output over the rated power at the mean hub-height wind speed `v`, m/s.
    pub fn output(&self, v: f64) -> f64 {
        let x = (v.max(0.0) * Self::PER_MS).min((self.table.len() - 1) as f64);
        let i = (x as usize).min(self.table.len() - 2);
        let w = x - i as f64;
        self.table[i] * (1.0 - w) + self.table[i + 1] * w
    }
}

/// Share of the daily global radiation that falls in every hour of the day in standard time
/// (Collares-Pereira and Rabl 1979). The shares sum to 1, or are all 0 in the polar night.
pub fn radiation_profile(
    latitude_deg: f64,
    longitude_deg: f64,
    utc_offset_h: f64,
    day_of_year: u32,
) -> [f64; HOURS] {
    let phi = latitude_deg.to_radians();
    let j = f64::from(day_of_year);
    let declination = 0.409 * (2.0 * PI / 365.0 * j - 1.39).sin(); // FAO-56, eq. 24
    let b = 2.0 * PI * (j - 81.0) / 364.0; // eq. 33
    let season_h = 0.1645 * (2.0 * b).sin() - 0.1255 * b.cos() - 0.025 * b.sin(); // eq. 32
    let sunset = (-phi.tan() * declination.tan()).clamp(-1.0, 1.0).acos(); // eq. 25
    let (c0, c1) = (
        0.409 + 0.5016 * (sunset - PI / 3.0).sin(),
        0.6609 - 0.4767 * (sunset - PI / 3.0).sin(),
    );
    let mut share = [0.0; HOURS];
    for (hour, s) in share.iter_mut().enumerate() {
        for k in 0..SUBSTEPS {
            let clock = hour as f64 + (k as f64 + 0.5) / SUBSTEPS as f64;
            let solar_h = clock - utc_offset_h + longitude_deg / 15.0 + season_h;
            // Hour angle in [-pi, pi).
            let angle = (PI / 12.0 * (solar_h - 12.0) + PI).rem_euclid(2.0 * PI) - PI;
            if angle.abs() < sunset {
                *s += ((c0 + c1 * angle.cos()) * (angle.cos() - sunset.cos())).max(0.0);
            }
        }
    }
    let total: f64 = share.iter().sum();
    if total > 0.0 {
        share.iter_mut().for_each(|s| *s /= total);
    }
    share
}

/// Output of solar modules over their rated power at `irradiance` (horizontal, kW m-2) and air
/// temperature `t_c` (degrees C).
pub fn pv_output(p: &PowerParams, irradiance: f64, t_c: f64) -> f64 {
    let cell = t_c + p.pv_heating_k_per_kw_m2 * irradiance;
    let efficiency = 1.0 - p.pv_temperature_coefficient_per_k * (cell - REFERENCE_CELL_C);
    p.pv_performance_ratio * irradiance.max(0.0) * efficiency.max(0.0)
}

/// Where the national capacity stands: the rows of `units-energy.csv`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnergyUnits {
    /// Index of the unit in the package.
    pub unit: Vec<usize>,
    /// Shares of the unit in the national capacity; each sums to 1.
    pub wind_share: Vec<f64>,
    pub pv_share: Vec<f64>,
    /// Index into [`EnergyUnits::states`].
    pub state: Vec<usize>,
    /// Codes of the states, sorted.
    pub states: Vec<String>,
}

impl EnergyUnits {
    /// Parses the table with the columns `unit`, `wind_share`, `pv_share` and `state` (others are
    /// ignored, lines that start with `#` are comments). Rows without a state
    /// (units outside the country) are left out; the shares of the others must still sum to 1 within 0.001. `units` is the number of units of the package.
    pub fn parse(text: &str, units: usize) -> Result<Self, String> {
        let mut lines = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        let header: Vec<&str> = lines
            .next()
            .ok_or("energy units: empty table")?
            .split(',')
            .map(str::trim)
            .collect();
        let column = |name: &str| {
            header
                .iter()
                .position(|h| *h == name)
                .ok_or(format!("energy units: no column {name}"))
        };
        let (cu, cw, cp, cs) = (
            column("unit")?,
            column("wind_share")?,
            column("pv_share")?,
            column("state")?,
        );
        let mut out = Self::default();
        let mut codes = Vec::new();
        for line in lines {
            let cells: Vec<&str> = line.split(',').map(str::trim).collect();
            let bad = || format!("energy units: bad row {line:?}");
            let share = |c: usize| {
                cells
                    .get(c)
                    .and_then(|v| v.parse::<f64>().ok())
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .ok_or_else(bad)
            };
            let unit: usize = cells
                .get(cu)
                .and_then(|v| v.parse().ok())
                .filter(|u| *u < units)
                .ok_or_else(bad)?;
            let (wind, pv) = (share(cw)?, share(cp)?);
            let code = *cells.get(cs).ok_or_else(bad)?;
            if code.is_empty() {
                continue;
            }
            out.unit.push(unit);
            out.wind_share.push(wind);
            out.pv_share.push(pv);
            codes.push(code.to_string());
        }
        out.states = codes.clone();
        out.states.sort();
        out.states.dedup();
        out.state = codes
            .iter()
            .map(|c| out.states.binary_search(c).expect("collected above"))
            .collect();
        for (name, shares) in [("wind", &out.wind_share), ("pv", &out.pv_share)] {
            let sum: f64 = shares.iter().sum();
            if (sum - 1.0).abs() > 1e-3 {
                return Err(format!("energy units: {name} shares sum to {sum}, not 1"));
            }
        }
        Ok(out)
    }

    /// Share of every state in the national wind capacity.
    pub fn state_wind_shares(&self) -> Vec<f64> {
        let mut out = vec![0.0; self.states.len()];
        for (s, share) in self.state.iter().zip(&self.wind_share) {
            out[*s] += share;
        }
        out
    }

    /// Weight of every row in the mean of its state, by `share`, or equal for all rows of a state
    /// without any capacity. The weights of a state sum to 1.
    pub fn weights_in_state(&self, share: &[f64]) -> Vec<f64> {
        let mut total = vec![(0.0, 0.0); self.states.len()];
        for (s, share) in self.state.iter().zip(share) {
            total[*s].0 += share;
            total[*s].1 += 1.0;
        }
        self.state
            .iter()
            .zip(share)
            .map(|(s, share)| match total[*s] {
                (sum, _) if sum > 0.0 => share / sum,
                (_, rows) => 1.0 / rows,
            })
            .collect()
    }
}

/// Weather of one unit and day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitWeather {
    /// Mean wind speed at 2 m, m/s.
    pub wind_2m_ms: f64,
    /// Solar radiation on the horizontal plane, MJ m-2 per day.
    pub radiation_mj: f64,
    /// Mean air temperature, degrees C.
    pub t_mean_c: f64,
}

/// One day of the season.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupplyDay {
    /// Calendar day (days since 1970-01-01, [`crate::weather::calendar`]).
    pub date: i64,
    /// The weather is that of the record on this date, also with a climate signal on top; the
    /// wind takes the hours of the same day. Otherwise an analogue day is chosen.
    pub recorded: bool,
}

/// Input of [`PowerModel::supply`].
#[derive(Clone, Copy, Debug)]
pub struct SupplyInput<'a> {
    pub units: &'a EnergyUnits,
    pub shapes: &'a WindShapes,
    /// Installed capacity of the country, MW.
    pub wind_capacity_mw: f64,
    pub pv_capacity_mw: f64,
    /// Consecutive days.
    pub days: &'a [SupplyDay],
    /// Weather of all units of the package, day by day (`days x units`).
    pub weather: &'a [UnitWeather],
}

/// Capacity of plants of their own at one unit, MW.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SiteCapacity {
    /// Row of the unit in [`EnergyUnits`].
    pub row: usize,
    pub wind_mw: f64,
    pub pv_mw: f64,
}

/// Hourly generation of the country, MW; hours in standard time, 24 per day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HourlySupply {
    pub wind_mw: Vec<f64>,
    pub pv_mw: Vec<f64>,
}

/// Day of the year (1 to 366) of a calendar day.
pub(crate) fn day_of_year(date: i64) -> u32 {
    (date - days_from_civil(civil_from_days(date).0, 1, 1) + 1) as u32
}

/// Index of every state of `units` in the wind shapes.
fn shape_states(units: &EnergyUnits, shapes: &WindShapes) -> Result<Vec<usize>, String> {
    let states = &shapes.meta().states;
    units
        .states
        .iter()
        .map(|code| {
            states
                .iter()
                .position(|s| s.code == *code)
                .ok_or(format!("power: no wind shape for the state {code:?}"))
        })
        .collect()
}

/// Share of the daily radiation in every hour of `day` at the state `s` of the wind shapes.
fn sun_hours(shapes: &WindShapes, s: usize, day: i64) -> [f64; HOURS] {
    let (meta, doy) = (shapes.meta(), day_of_year(day));
    let place = &meta.states[s];
    radiation_profile(
        place.latitude_deg,
        place.longitude_deg,
        meta.utc_offset_h,
        doy,
    )
}

/// The generation model: parameters and the tabulated power curve.
#[derive(Clone, Debug)]
pub struct PowerModel {
    params: PowerParams,
    curve: FarmCurve,
}

impl PowerModel {
    pub fn new(params: PowerParams) -> Self {
        Self {
            params,
            curve: FarmCurve::new(&params),
        }
    }

    pub fn params(&self) -> &PowerParams {
        &self.params
    }

    /// Hourly wind and solar generation of the days of `input`.
    pub fn supply(&self, input: &SupplyInput) -> Result<HourlySupply, String> {
        self.supply_with_sites(input, &[]).map(|s| s.0)
    }

    /// Like [`PowerModel::supply`], with the generation of single plants of their own (`sites`)
    /// beside that of the country, in the same weather and the same hours of wind.
    pub fn supply_with_sites(
        &self,
        input: &SupplyInput,
        sites: &[SiteCapacity],
    ) -> Result<(HourlySupply, HourlySupply), String> {
        let (units, shapes, days) = (input.units, input.shapes, input.days);
        if days.is_empty() {
            return Ok(Default::default());
        }
        if !input.weather.len().is_multiple_of(days.len()) {
            return Err("power: the weather does not match the days".into());
        }
        let stride = input.weather.len() / days.len();
        if units.unit.iter().any(|u| *u >= stride) {
            return Err(format!("power: a unit has no weather ({stride} units)"));
        }
        if sites.iter().any(|s| s.row >= units.unit.len()) {
            return Err("power: a site is not in the table of the units".into());
        }
        // State of the shape file of every state of the table.
        let shape_state = shape_states(units, shapes)?;
        let shape = self.wind_shapes(input, stride, &shape_state)?;

        let zero = HourlySupply {
            wind_mw: vec![0.0; days.len() * HOURS],
            pv_mw: vec![0.0; days.len() * HOURS],
        };
        let mut own = zero.clone();
        let mut out = zero;
        for (d, day) in days.iter().enumerate() {
            let weather = &input.weather[d * stride..(d + 1) * stride];
            let hours = d * HOURS..(d + 1) * HOURS;
            let sun: Vec<[f64; HOURS]> = shape_state
                .iter()
                .map(|&s| sun_hours(shapes, s, day.date))
                .collect();
            let add = |to: &mut HourlySupply, row: usize, wind_mw: f64, pv_mw: f64| {
                self.add_day(
                    &weather[units.unit[row]],
                    &shape[d][units.state[row]],
                    &sun[units.state[row]],
                    (wind_mw, pv_mw),
                    (&mut to.wind_mw[hours.clone()], &mut to.pv_mw[hours.clone()]),
                );
            };
            for row in 0..units.unit.len() {
                add(
                    &mut out,
                    row,
                    units.wind_share[row] * input.wind_capacity_mw,
                    units.pv_share[row] * input.pv_capacity_mw,
                );
            }
            for s in sites {
                add(&mut own, s.row, s.wind_mw, s.pv_mw);
            }
        }
        Ok((out, own))
    }

    /// Adds the generation of `wind_mw` and `pv_mw` of capacity in the weather `w` of one day to the
    /// hours `out` (wind, PV), MW: `shape` is the hourly wind over the daily mean, `sun` the
    /// share of the daily radiation in every hour.
    fn add_day(
        &self,
        w: &UnitWeather,
        shape: &[f64; HOURS],
        sun: &[f64; HOURS],
        (wind_mw, pv_mw): (f64, f64),
        (wind, pv): (&mut [f64], &mut [f64]),
    ) {
        let day_kwh = w.radiation_mj / 3.6;
        if wind_mw > 0.0 {
            let mw = wind_mw * self.params.wind_net_factor;
            let hub = w.wind_2m_ms * self.params.hub_over_2m() * density_speed_factor(w.t_mean_c);
            for ((out, factor), share) in wind.iter_mut().zip(shape).zip(sun) {
                let mixing = self.params.mixing_per_kw_m2 * day_kwh * share;
                *out += mw * self.curve.output(hub * factor * (-mixing).exp());
            }
        }
        if pv_mw > 0.0 {
            for (out, share) in pv.iter_mut().zip(sun).filter(|(_, s)| **s > 0.0) {
                *out += pv_mw * pv_output(&self.params, day_kwh * share, w.t_mean_c);
            }
        }
    }

    /// Full-load hours a year (wind turbine, solar modules; generation over the rated power, h) of a
    /// plant at every row of `units`, over the calendar days `days` that the wind shapes cover, with the
    /// weather `weather(index of the day, unit)`. Empty without such a day.
    pub fn full_load_hours(
        &self,
        units: &EnergyUnits,
        shapes: &WindShapes,
        days: &[i64],
        weather: impl Fn(usize, usize) -> UnitWeather,
    ) -> Result<Vec<(f64, f64)>, String> {
        let state = shape_states(units, shapes)?;
        let mut sum = vec![([0.0; HOURS], [0.0; HOURS]); units.unit.len()];
        let mut count = 0;
        for (d, &day) in days.iter().enumerate() {
            let Some(record) = shapes.day(day) else {
                continue;
            };
            count += 1;
            let today: Vec<_> = state
                .iter()
                .map(|&s| (shapes.shape(record, s), sun_hours(shapes, s, day)))
                .collect();
            for (row, (wind, pv)) in sum.iter_mut().enumerate() {
                let (shape, sun) = &today[units.state[row]];
                let w = weather(d, units.unit[row]);
                self.add_day(&w, shape, sun, (1.0, 1.0), (wind, pv));
            }
        }
        if count == 0 {
            return Ok(Vec::new());
        }
        let year = |v: [f64; HOURS]| v.iter().sum::<f64>() * 365.25 / f64::from(count);
        Ok(sum.into_iter().map(|(w, p)| (year(w), year(p))).collect())
    }

    /// Hourly wind over the daily mean, `[day][state of the table]`, as [`PowerModel::supply`] uses it.
    pub fn hourly_wind(&self, input: &SupplyInput) -> Result<Vec<Vec<[f64; HOURS]>>, String> {
        if input.days.is_empty() || !input.weather.len().is_multiple_of(input.days.len()) {
            return Err("power: the weather does not match the days".into());
        }
        let states = shape_states(input.units, input.shapes)?;
        self.wind_shapes(input, input.weather.len() / input.days.len(), &states)
    }

    /// Hourly wind speed over the daily mean of every day and state of the table: the hours of the day
    /// itself or of its analogue, joined over midnight ([`join_over_midnight`]) where a day is generated.
    fn wind_shapes(
        &self,
        input: &SupplyInput,
        stride: usize,
        shape_state: &[usize],
    ) -> Result<Vec<Vec<[f64; HOURS]>>, String> {
        let (units, shapes, days) = (input.units, input.shapes, input.days);
        // Mean wind of the states on every day, in the order of the shape file.
        let weights = units.weights_in_state(&units.wind_share);
        let means: Vec<Vec<f64>> = input
            .weather
            .chunks_exact(stride)
            .map(|weather| {
                let mut mean = vec![0.0; shapes.meta().states.len()];
                for ((unit, s), weight) in units.unit.iter().zip(&units.state).zip(&weights) {
                    mean[shape_state[*s]] += weight * weather[*unit].wind_2m_ms;
                }
                mean
            })
            .collect();
        let mut importance = vec![0.0; shapes.meta().states.len()];
        for (s, share) in units.state_wind_shares().into_iter().enumerate() {
            importance[shape_state[s]] = share;
        }
        let near = |d: Option<usize>| d.and_then(|d| means.get(d)).map(Vec::as_slice);
        let mut out: Vec<Vec<[f64; HOURS]>> = Vec::with_capacity(days.len());
        for (d, day) in days.iter().enumerate() {
            let record = if day.recorded {
                shapes.day(day.date).ok_or(format!(
                    "power: {} is not in the wind shapes",
                    format_date(day.date)
                ))?
            } else {
                let around = [near(d.checked_sub(1)), near(Some(d)), near(Some(d + 1))];
                shapes
                    .analogue(&self.params, day_of_year(day.date), around, &importance)
                    .ok_or("power: the wind shapes hold no day of this season")?
            };
            let mut today: Vec<[f64; HOURS]> = shape_state
                .iter()
                .map(|s| shapes.shape(record, *s))
                .collect();
            if let Some(yesterday) = out.last_mut()
                && !(day.recorded && days[d - 1].recorded)
            {
                for (i, s) in shape_state.iter().enumerate() {
                    join_over_midnight(
                        (&mut yesterday[i], means[d - 1][*s]),
                        (&mut today[i], means[d][*s]),
                        self.params.joint_hours,
                    );
                }
            }
            out.push(today);
        }
        Ok(out)
    }
}

/// Closes the jump of the wind speed at midnight between two days whose hours come from different
/// days of the record. The logarithm of the ratio of the speeds on both sides is spread over
/// the last and the first `hours` hours, half on each side, falling linearly to nothing away
/// from midnight. `before` and `after` hold the hourly factors and the mean speed of the two days.
fn join_over_midnight(
    before: (&mut [f64; HOURS], f64),
    after: (&mut [f64; HOURS], f64),
    hours: f64,
) {
    let (left, right) = (before.0[HOURS - 1] * before.1, after.0[0] * after.1);
    if left <= 0.0 || right <= 0.0 || hours <= 0.0 {
        return;
    }
    let half = 0.5 * (right / left).ln();
    for k in 0..HOURS {
        let weight = 1.0 - k as f64 / hours;
        if weight <= 0.0 {
            break;
        }
        before.0[HOURS - 1 - k] *= (half * weight).exp();
        after.0[k] *= (-half * weight).exp();
    }
}

#[cfg(test)]
mod tests;
