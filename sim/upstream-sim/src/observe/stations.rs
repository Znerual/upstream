//! Station types as data, the error model of a measurement and the player's network.
//!
//! A [`StationType`] lists the [`Channel`]s it measures (a [`Measurand`] with an
//! [`ErrorModel`]), how often it samples, whether it covers a whole area (radar, satellites)
//! and how it fails and decays. The defaults live in `regions/common/stations.toml`
//! ([`StationTypes::default_table`]) with their sources and verification status.

use super::truth::SeasonTruth;
use super::{Status, get_num, get_str, get_tables, stream};
use std::collections::BTreeMap;

/// A physical quantity a station can measure. Values and units are those of
/// [`SeasonTruth`].
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Measurand {
    /// Season sum, mm.
    Precipitation,
    /// Season mean, degrees C.
    Temperature,
    /// Season mean discharge, m3/s.
    Discharge,
    /// Lake or reservoir storage at the end of the season, m3.
    WaterbodyStorage,
    /// Water-table head at the end of the season, m above sea level.
    GroundwaterHead,
    /// Mean spring discharge, mm per day over the karst area.
    SpringDischarge,
    /// Soil moisture relative to field capacity.
    SoilMoisture,
    /// Snow water equivalent, mm.
    SnowWaterEquivalent,
    /// Share of the season's days the ground is frozen, 0 to 1 (unit mean of the frozen
    /// fraction, a soil-temperature probe reads it at its site).
    FrozenFraction,
    /// Total water storage of the basin, mm.
    TotalWaterStorage,
    /// River water temperature, degrees C.
    WaterTemperature,
    /// Total dissolved solids, mg/L.
    Tds,
    /// Nitrogen, mg N/L.
    Nitrogen,
    /// Phosphorus, mg P/L.
    Phosphorus,
    /// Biochemical oxygen demand, mg/L.
    Bod,
    /// Faecal coliforms, CFU per 100 mL.
    FaecalColiform,
    /// Suspended sediment (season mean), mg/L.
    SuspendedSediment,
}

/// Where a measurand lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// One value per unit catchment (also aquifer cells).
    Unit,
    /// One value per river reach.
    Reach,
    /// One value for the basin.
    Basin,
}

impl Measurand {
    pub fn parse(s: &str) -> Result<Self, String> {
        Ok(match s {
            "precipitation" => Self::Precipitation,
            "temperature" => Self::Temperature,
            "discharge" => Self::Discharge,
            "waterbody_storage" => Self::WaterbodyStorage,
            "groundwater_head" => Self::GroundwaterHead,
            "spring_discharge" => Self::SpringDischarge,
            "soil_moisture" => Self::SoilMoisture,
            "snow_water_equivalent" => Self::SnowWaterEquivalent,
            "frozen_fraction" => Self::FrozenFraction,
            "total_water_storage" => Self::TotalWaterStorage,
            "water_temperature" => Self::WaterTemperature,
            "tds" => Self::Tds,
            "nitrogen" => Self::Nitrogen,
            "phosphorus" => Self::Phosphorus,
            "bod" => Self::Bod,
            "faecal_coliform" => Self::FaecalColiform,
            "suspended_sediment" => Self::SuspendedSediment,
            other => return Err(format!("unknown measurand '{other}'")),
        })
    }

    pub fn scope(self) -> Scope {
        match self {
            Self::Precipitation
            | Self::Temperature
            | Self::GroundwaterHead
            | Self::SpringDischarge
            | Self::SoilMoisture
            | Self::FrozenFraction
            | Self::SnowWaterEquivalent => Scope::Unit,
            Self::Discharge
            | Self::WaterbodyStorage
            | Self::WaterTemperature
            | Self::Tds
            | Self::Nitrogen
            | Self::Phosphorus
            | Self::Bod
            | Self::FaecalColiform
            | Self::SuspendedSediment => Scope::Reach,
            Self::TotalWaterStorage => Scope::Basin,
        }
    }

    /// Unit of the value, for display.
    pub fn unit(self) -> &'static str {
        match self {
            Self::Precipitation | Self::SnowWaterEquivalent | Self::TotalWaterStorage => "mm",
            Self::Temperature | Self::WaterTemperature => "degC",
            Self::Discharge => "m3/s",
            Self::WaterbodyStorage => "m3",
            Self::GroundwaterHead => "m a.s.l.",
            Self::SpringDischarge => "mm/day",
            Self::SoilMoisture | Self::FrozenFraction => "-",
            Self::Tds | Self::Bod | Self::SuspendedSediment => "mg/L",
            Self::Nitrogen => "mg N/L",
            Self::Phosphorus => "mg P/L",
            Self::FaecalColiform => "CFU/100 mL",
        }
    }

    /// Whether negative measured values are clamped to zero.
    pub fn non_negative(self) -> bool {
        !matches!(
            self,
            Self::Temperature | Self::WaterTemperature | Self::GroundwaterHead
        )
    }

    /// Band quantity of the knowledge tree that governs this measurand.
    pub fn quantity(self) -> super::Quantity {
        use super::Quantity as Q;
        match self {
            Self::Precipitation | Self::SnowWaterEquivalent => Q::Rain,
            Self::Temperature | Self::FrozenFraction => Q::Temperature,
            Self::Discharge | Self::SpringDischarge => Q::Flow,
            Self::WaterbodyStorage => Q::Storage,
            Self::GroundwaterHead | Self::TotalWaterStorage => Q::Groundwater,
            Self::SoilMoisture => Q::SoilMoisture,
            Self::WaterTemperature
            | Self::Tds
            | Self::Nitrogen
            | Self::Phosphorus
            | Self::Bod
            | Self::FaecalColiform
            | Self::SuspendedSediment => Q::Quality,
        }
    }

    /// Whether a value for an unobserved place can be derived from neighbours.
    pub fn interpolatable(self) -> bool {
        !matches!(self, Self::WaterbodyStorage | Self::TotalWaterStorage)
    }

    /// Number of locations of this measurand in the truth (units, reaches or 1).
    pub fn locations(self, t: &SeasonTruth) -> Vec<usize> {
        match self.scope() {
            Scope::Basin => vec![0],
            _ => (0..t.area_km2.len())
                .filter(|&i| self.truth(t, i).is_some())
                .collect(),
        }
    }

    /// True value at location `i` (unit or reach index; ignored for basin scope), if the
    /// simulated basin has such a thing there.
    pub fn truth(self, t: &SeasonTruth, i: usize) -> Option<f64> {
        let at = |v: &[f64]| v.get(i).copied();
        match self {
            Self::Precipitation => at(&t.precipitation_mm),
            Self::Temperature => at(&t.temperature_c),
            Self::Discharge => at(&t.discharge_m3s),
            Self::WaterbodyStorage => t.waterbody_storage_m3.get(i).copied().flatten(),
            Self::GroundwaterHead => at(&t.groundwater_head_m),
            Self::SpringDischarge => at(&t.spring_mm_day),
            Self::SoilMoisture => at(&t.soil_saturation),
            Self::SnowWaterEquivalent => at(&t.snow_mm),
            Self::FrozenFraction => at(&t.frozen_fraction),
            Self::TotalWaterStorage => Some(t.basin_storage_mm),
            Self::WaterTemperature => t.concentration.get(i).map(|c| c.temp_c),
            Self::Tds => t.concentration.get(i).map(|c| c.tds),
            Self::Nitrogen => t.concentration.get(i).map(|c| c.n),
            Self::Phosphorus => t.concentration.get(i).map(|c| c.p),
            Self::Bod => t.concentration.get(i).map(|c| c.bod),
            Self::FaecalColiform => t.concentration.get(i).map(|c| c.fc_per_100ml),
            Self::SuspendedSediment => at(&t.suspended_sediment_mg_l),
        }
    }
}

/// Error model of one channel; see the module header of `stations.toml` for the formula.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ErrorModel {
    /// Random relative error per sample (1 sigma).
    pub rel_sigma: f64,
    /// Random absolute error per sample (1 sigma), in the unit of the measurand.
    pub abs_sigma: f64,
    /// Fixed relative bias.
    pub bias_rel: f64,
    /// Fixed absolute bias.
    pub bias_abs: f64,
    /// Persistent relative error of the station (1 sigma), for example a rating curve.
    pub systematic_rel_sigma: f64,
    /// Persistent absolute error of the station (1 sigma), for example a datum error.
    pub systematic_abs_sigma: f64,
    /// Calibrated range as multiples of the station's reference value.
    pub range_rel: Option<(f64, f64)>,
    /// Added relative sigma per unit of relative excess outside the calibrated range.
    pub extrapolation_growth: f64,
}

impl ErrorModel {
    /// A perfect instrument.
    pub fn perfect() -> Self {
        Self::default()
    }

    /// Relative excess of `value` outside `range` (0 inside).
    fn excess(value: f64, range: (f64, f64)) -> f64 {
        let (lo, hi) = range;
        if value > hi && hi > 0.0 {
            ((value - hi) / hi).min(4.0)
        } else if value < lo && lo > 0.0 {
            ((lo - value) / lo).min(4.0)
        } else {
            0.0
        }
    }

    /// Standard deviation of the total error of a seasonal value `v`: random part averaged
    /// over `n` samples, persistent part and extrapolation, all scaled by the decay factor.
    /// This is the uncertainty shown to the player.
    pub fn total_sigma(&self, v: f64, n: f64, decay: f64, range: Option<(f64, f64)>) -> f64 {
        let (rand, sys) = self.parts(v, n, decay);
        let ext = self.extrapolation_sigma(v, decay, range);
        (rand * rand + sys * sys + ext * ext).sqrt()
    }

    /// Random (averaged over `n` samples) and persistent standard deviations.
    pub(crate) fn parts(&self, v: f64, n: f64, decay: f64) -> (f64, f64) {
        let rand = ((self.rel_sigma * v).powi(2) + self.abs_sigma.powi(2)).sqrt()
            / n.max(1.0).sqrt()
            * decay;
        let sys = ((self.systematic_rel_sigma * v).powi(2) + self.systematic_abs_sigma.powi(2))
            .sqrt()
            * decay;
        (rand, sys)
    }

    /// Standard deviation of the extra error outside the calibrated range (not reduced by
    /// averaging: it is a property of the rating curve).
    pub(crate) fn extrapolation_sigma(&self, v: f64, decay: f64, range: Option<(f64, f64)>) -> f64 {
        range.map_or(0.0, |r| {
            self.extrapolation_growth * Self::excess(v, r) * v.abs() * decay
        })
    }
}

/// One measured quantity of a station type.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub measurand: Measurand,
    pub error: ErrorModel,
}

/// A kind of station: what it measures and how it behaves.
#[derive(Clone, Debug, PartialEq)]
pub struct StationType {
    pub id: String,
    pub name: String,
    pub channels: Vec<Channel>,
    /// Sampling interval, days.
    pub interval_days: f64,
    /// One station serves every location of its measurands (radar, satellites).
    pub wide_area: bool,
    /// Smallest area the product resolves, km2 (basin area for basin-scope measurands,
    /// upstream area for reach-scope ones); 0 for no limit.
    pub min_area_km2: f64,
    /// Probability per season that the sensor fails until maintained.
    pub failure_prob: f64,
    /// Growth of the error sigma per season without maintenance.
    pub decay_sigma_growth: f64,
    pub status: Status,
    pub source: String,
}

/// Table of station types by id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StationTypes {
    pub types: BTreeMap<String, StationType>,
}

impl StationTypes {
    /// The default table, `regions/common/stations.toml`.
    pub fn default_table() -> Self {
        Self::from_toml(include_str!("../../../../regions/common/stations.toml"))
            .expect("regions/common/stations.toml is valid")
    }

    pub fn from_toml(text: &str) -> Result<Self, String> {
        let doc: toml::Table = text.parse().map_err(|e| format!("stations: {e}"))?;
        let mut types = BTreeMap::new();
        for t in get_tables(&doc, "station_type")? {
            let id = get_str(t, "id")?.to_string();
            let ctx = |e: String| format!("station type '{id}': {e}");
            let mut channels = Vec::new();
            for c in get_tables(t, "channel").map_err(ctx)? {
                let lo = get_num(c, "range_rel_lo", f64::NAN).map_err(ctx)?;
                let hi = get_num(c, "range_rel_hi", f64::NAN).map_err(ctx)?;
                channels.push(Channel {
                    measurand: Measurand::parse(get_str(c, "measurand").map_err(ctx)?)
                        .map_err(ctx)?,
                    error: ErrorModel {
                        rel_sigma: get_num(c, "rel_sigma", 0.0).map_err(ctx)?,
                        abs_sigma: get_num(c, "abs_sigma", 0.0).map_err(ctx)?,
                        bias_rel: get_num(c, "bias_rel", 0.0).map_err(ctx)?,
                        bias_abs: get_num(c, "bias_abs", 0.0).map_err(ctx)?,
                        systematic_rel_sigma: get_num(c, "systematic_rel_sigma", 0.0)
                            .map_err(ctx)?,
                        systematic_abs_sigma: get_num(c, "systematic_abs_sigma", 0.0)
                            .map_err(ctx)?,
                        range_rel: (lo.is_finite() && hi.is_finite()).then_some((lo, hi)),
                        extrapolation_growth: get_num(c, "extrapolation_growth", 0.0)
                            .map_err(ctx)?,
                    },
                });
            }
            if channels.is_empty() {
                return Err(ctx("no channel".into()));
            }
            let st = StationType {
                id: id.clone(),
                name: get_str(t, "name").map_err(ctx)?.to_string(),
                channels,
                interval_days: get_num(t, "interval_days", 1.0).map_err(ctx)?,
                wide_area: t
                    .get("wide_area")
                    .and_then(toml::Value::as_bool)
                    .unwrap_or(false),
                min_area_km2: get_num(t, "min_area_km2", 0.0).map_err(ctx)?,
                failure_prob: get_num(t, "failure_prob", 0.0).map_err(ctx)?,
                decay_sigma_growth: get_num(t, "decay_sigma_growth", 0.0).map_err(ctx)?,
                status: Status::parse(get_str(t, "status").map_err(ctx)?).map_err(ctx)?,
                source: get_str(t, "source").map_err(ctx)?.to_string(),
            };
            if st.interval_days <= 0.0
                || st.interval_days.is_nan()
                || !(0.0..=1.0).contains(&st.failure_prob)
            {
                return Err(ctx("invalid interval or failure probability".into()));
            }
            if types.insert(id.clone(), st).is_some() {
                return Err(format!("duplicate station type '{id}'"));
            }
        }
        Ok(Self { types })
    }

    pub fn get(&self, id: &str) -> Option<&StationType> {
        self.types.get(id)
    }
}

/// Where a station stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Location {
    /// Unit catchment, reach or aquifer cell `i` (they share an index).
    Unit(usize),
    /// Wide-area stations and basin-scope products.
    Basin,
}

/// A station owned by the player.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Station {
    pub id: usize,
    pub type_id: String,
    pub location: Location,
    /// Reference value that scales the calibrated range (for example the mean discharge).
    pub reference: Option<f64>,
    pub seasons_since_maintenance: u32,
    pub failed: bool,
    /// The station belongs to a neighbour that shares its data: it costs the player nothing.
    #[serde(default)]
    pub shared: bool,
    /// No longer in use (removed, or the neighbour stopped sharing). It keeps its place in the
    /// list because the ids and the error draws of the others depend on it.
    #[serde(default)]
    pub closed: bool,
}

/// The monitoring network of the player.
#[derive(Clone, Debug)]
pub struct Network {
    pub types: StationTypes,
    pub stations: Vec<Station>,
}

impl Network {
    pub fn new(types: StationTypes) -> Self {
        Self {
            types,
            stations: Vec::new(),
        }
    }

    /// Adds a station and returns its id. `reference` scales the calibrated range of
    /// channels that have one (rating curves).
    pub fn add(
        &mut self,
        type_id: &str,
        location: Location,
        reference: Option<f64>,
    ) -> Result<usize, String> {
        let st = self
            .types
            .get(type_id)
            .ok_or_else(|| format!("unknown station type '{type_id}'"))?;
        if st.wide_area != (location == Location::Basin) {
            return Err(format!(
                "station type '{type_id}': wide-area stations stand at Location::Basin, others at a unit"
            ));
        }
        let id = self.stations.len();
        self.stations.push(Station {
            id,
            type_id: type_id.to_string(),
            location,
            reference,
            seasons_since_maintenance: 0,
            failed: false,
            shared: false,
            closed: false,
        });
        Ok(id)
    }

    /// The stations in use.
    pub fn open(&self) -> impl Iterator<Item = &Station> {
        self.stations.iter().filter(|s| !s.closed)
    }

    /// Takes a station out of use.
    pub fn close(&mut self, station: usize) {
        if let Some(s) = self.stations.get_mut(station) {
            s.closed = true;
        }
    }

    /// Replaces the type of a station, for example after a rating campaign. Maintenance
    /// state is kept.
    pub fn set_type(&mut self, station: usize, type_id: &str) -> Result<(), String> {
        if self.types.get(type_id).is_none() {
            return Err(format!("unknown station type '{type_id}'"));
        }
        self.stations[station].type_id = type_id.to_string();
        Ok(())
    }

    /// Repairs a station and resets its decay.
    pub fn maintain(&mut self, station: usize) {
        let s = &mut self.stations[station];
        s.failed = false;
        s.seasons_since_maintenance = 0;
    }

    pub fn maintain_all(&mut self) {
        for i in 0..self.stations.len() {
            self.maintain(i);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.open().next().is_none()
    }

    /// Persistent error draws of a station channel: relative and absolute factors, unit
    /// normal, independent of the season.
    pub(crate) fn systematic_draw(seed: u64, station: usize, channel: usize) -> (f64, f64) {
        let mut r = stream(seed, &[0x5157, station as u64, channel as u64]);
        (r.normal(), r.normal())
    }
}

crate::snapshot! { Network {
    saved { stations: Vec<Station> }
    fixed { types }
} }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_table_parses_and_is_consistent() {
        let t = StationTypes::default_table();
        assert!(t.types.len() >= 12);
        for st in t.types.values() {
            assert!(!st.source.is_empty(), "{} has no source", st.id);
            for c in &st.channels {
                let scope = c.measurand.scope();
                if st.wide_area {
                    assert!(matches!(scope, Scope::Unit | Scope::Basin | Scope::Reach));
                }
                let e = &c.error;
                assert!(e.rel_sigma >= 0.0 && e.abs_sigma >= 0.0);
                assert!(e.bias_rel > -1.0);
            }
        }
        let rating = &t.get("stream_gauge").unwrap().channels[0].error;
        let crude = &t.get("stream_gauge_uncalibrated").unwrap().channels[0].error;
        assert!(rating.systematic_rel_sigma < crude.systematic_rel_sigma);
        assert_eq!(t.get("grace_satellite").unwrap().min_area_km2, 150_000.0);
    }

    #[test]
    fn rating_error_grows_outside_calibrated_range() {
        let e = ErrorModel {
            rel_sigma: 0.02,
            systematic_rel_sigma: 0.03,
            extrapolation_growth: 0.25,
            ..ErrorModel::default()
        };
        let range = Some((0.3, 2.0));
        let inside = e.total_sigma(1.0, 1.0, 1.0, range);
        let high = e.total_sigma(4.0, 1.0, 1.0, range) / 4.0;
        let low = e.total_sigma(0.1, 1.0, 1.0, range) / 0.1;
        assert!(high > 3.0 * inside && low > 3.0 * inside);
    }

    #[test]
    fn wide_area_placement_is_checked() {
        let mut n = Network::new(StationTypes::default_table());
        assert!(n.add("weather_radar", Location::Unit(0), None).is_err());
        assert!(n.add("weather_radar", Location::Basin, None).is_ok());
        assert!(n.add("rain_gauge", Location::Basin, None).is_err());
        assert!(n.add("nonsense", Location::Basin, None).is_err());
    }
}
