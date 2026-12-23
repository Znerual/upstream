//! Tables of the outage model: `regions/common/outage.toml` ([`OutageParams`]), the country's
//! `outage.toml` ([`RegionOutage`]) and the tables beside them ([`Tables`]).

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::data::Status;
use crate::power_balance::params::Sourced;

/// Kind of a plant in the restoration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlantKind {
    Storage,
    PumpedStorage,
    RunOfRiver,
    Gas,
}

impl PlantKind {
    pub fn has_storage(self) -> bool {
        matches!(self, Self::Storage | Self::PumpedStorage)
    }

    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "storage" => Self::Storage,
            "pumped_storage" => Self::PumpedStorage,
            "run_of_river" => Self::RunOfRiver,
            "gas" => Self::Gas,
            _ => return None,
        })
    }
}

/// How the black-start capability of a plant is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    /// A source names the plant.
    Named,
    /// A source states it for all plants of a kind of the operator.
    Class,
    /// Assumed from type and size.
    Rule,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stress {
    pub import_share: f64,
    pub factor_at_limit: f64,
    pub factor_unserved: f64,
}

/// Outages by one kind of weather.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherKind {
    /// Winter, spring, summer, autumn.
    pub events_per_state_season: [f64; 4],
    /// Mean hours until a customer is back.
    pub repair_h: f64,
    /// Bounds and exponent of the density of the share of the state's load lost.
    pub share_min: f64,
    pub share_max: f64,
    pub exponent: f64,
}

/// Storm losses ([`super::weather`]).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Storm {
    /// Quantile of the highest hourly wind of the days that a place bears without loss, over the years
    /// `first_year` to `last_year`.
    pub quantile: f64,
    pub first_year: i32,
    pub last_year: i32,
    pub exponent: f64,
    /// Share of the load lost at an index of 1.
    pub share: f64,
}

/// Losses by wet snow.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WetSnow {
    /// Daily means between which snow is wet, degrees C.
    pub cold_c: f64,
    pub warm_c: f64,
    /// Wet snow of two days that lines and trees bear, mm of water.
    pub threshold_mm: f64,
    pub exponent: f64,
    pub share: f64,
}

/// Bounds of the share of the load that one weather outage takes.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShareLimits {
    pub least: f64,
    pub most: f64,
}

/// Thermal plants in heat with low rivers.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Heat {
    /// Highest river temperature of the season, degrees C, and flow over the mean flow.
    pub water_c: f64,
    pub flow_share: f64,
    /// Share of the thermal power of the state that stops.
    pub loss_share: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    pub restart_h: f64,
    pub ramp_h: f64,
}

/// Plants that need a live grid.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Followers {
    pub run_of_river: Start,
    pub storage: Start,
    pub thermal: Start,
    pub variable: Start,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColdLoad {
    pub extra: f64,
    pub full_after_h: f64,
    pub decay_h: f64,
}

/// A quantity of a restoration as recorded blackouts show it: lognormal, with a median that may depend
/// on the size of the lost load and on neighbours that stayed in operation. Estimated by
/// [`super::recorded`].
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Law {
    /// Median for 1 GW of lost load without live neighbours.
    pub median: f64,
    /// Power of the lost load in GW.
    pub size_exponent: f64,
    /// Factor with live neighbours.
    pub live_factor: f64,
    /// Standard deviation of the logarithm between events.
    pub spread: f64,
    /// Range of the recorded cases; draws stay inside.
    pub least: f64,
    pub most: f64,
}

impl Law {
    /// The same value in every event.
    pub fn fixed(value: f64) -> Self {
        Self {
            median: value,
            size_exponent: 0.0,
            live_factor: 1.0,
            spread: 0.0,
            least: value,
            most: value,
        }
    }

    /// Value of an event that lies `deviation` standard deviations from the median.
    pub fn at(&self, lost_mw: f64, live: bool, deviation: f64) -> f64 {
        let size = (lost_mw / 1000.0).max(1e-3).powf(self.size_exponent);
        let live = if live { self.live_factor } else { 1.0 };
        (self.median * size * live * (self.spread * deviation).exp()).clamp(self.least, self.most)
    }

    fn valid(&self) -> bool {
        self.median > 0.0
            && self.live_factor > 0.0
            && self.spread >= 0.0
            && self.size_exponent.is_finite()
            && self.least > 0.0
            && self.least <= self.most
    }
}

/// `regions/common/outage.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutageParams {
    pub external_rate_per_year: Sourced<f64>,
    pub stress: Sourced<Stress>,
    pub spread_probability: Sourced<f64>,
    pub neighbour_affected_probability: Sourced<f64>,
    /// Hours until a dark neighbour can give voltage again.
    pub neighbour_back_h: Sourced<f64>,
    pub weather: BTreeMap<String, Sourced<WeatherKind>>,
    pub storm: Sourced<Storm>,
    pub wet_snow: Sourced<WetSnow>,
    /// Water depth at which every station in the flooded area is out, m.
    pub flood_depth_m: Sourced<f64>,
    /// Standard deviation of the logarithm of the seeded factor on the expected loss.
    pub weather_spread: Sourced<f64>,
    pub weather_share: Sourced<ShareLimits>,
    pub heat: Sourced<Heat>,
    pub escalation_at_full_loss: Sourced<f64>,
    /// Hours from the collapse until 5 % of the lost load is back.
    pub first_load_h: Sourced<Law>,
    pub start_h: Sourced<BTreeMap<PlantKind, f64>>,
    pub start_success: Sourced<BTreeMap<PlantKind, f64>>,
    pub retry_h: Sourced<f64>,
    pub min_start_hours: Sourced<f64>,
    pub unknown_storage_h: Sourced<f64>,
    pub turbine_efficiency: Sourced<f64>,
    pub border_delay_h: Sourced<f64>,
    /// Rise of the imports per hour (share of the border capacity) over the pick-up rate of the event.
    pub import_ramp_factor: Sourced<f64>,
    /// Usable share of the thermal rating of a line.
    pub line_factor: Sourced<f64>,
    pub tie_h: Sourced<f64>,
    pub sync_h: Sourced<f64>,
    pub follower: Sourced<Followers>,
    /// Share of the load that can be switched on per hour.
    pub pickup_share_per_h: Sourced<Law>,
    /// New load per hour of an island without the interconnected system, share of its running plants.
    pub island_pickup_share_per_h: Sourced<f64>,
    pub cold_load: Sourced<ColdLoad>,
    pub restored_share: Sourced<f64>,
    pub horizon_h: Sourced<f64>,
    /// `(hours, failure)`: 1 is the failure after 72 h.
    pub water_failure_curve: Sourced<Vec<(f64, f64)>>,
    pub water_refill_h: Sourced<f64>,
    /// Most hours of its demand that new elevated storage may hold in a unit.
    pub tank_most_h: Sourced<f64>,
    pub report_share: Sourced<f64>,
}

const KINDS: [PlantKind; 4] = [
    PlantKind::Storage,
    PlantKind::PumpedStorage,
    PlantKind::RunOfRiver,
    PlantKind::Gas,
];

fn check<T>(name: &str, s: &Sourced<T>, ok: bool) -> Result<(), String> {
    if !ok {
        return Err(format!("outage.toml: bad value of {name}"));
    }
    if s.source.trim().is_empty() {
        return Err(format!("outage.toml: {name} without a source"));
    }
    Ok(())
}

impl OutageParams {
    pub fn parse(text: &str) -> Result<Self, String> {
        let p: Self = toml::from_str(text).map_err(|e| format!("outage.toml: {e}"))?;
        let share = |x: f64| (0.0..=1.0).contains(&x);
        let time = |x: f64| x.is_finite() && x >= 0.0;
        for (name, s) in [
            ("spread_probability", &p.spread_probability),
            (
                "neighbour_affected_probability",
                &p.neighbour_affected_probability,
            ),
            ("escalation_at_full_loss", &p.escalation_at_full_loss),
            ("report_share", &p.report_share),
        ] {
            check(name, s, share(s.value))?;
        }
        for (name, s) in [
            ("turbine_efficiency", &p.turbine_efficiency),
            ("island_pickup_share_per_h", &p.island_pickup_share_per_h),
            ("restored_share", &p.restored_share),
            ("line_factor", &p.line_factor),
        ] {
            check(name, s, share(s.value) && s.value > 0.0)?;
        }
        for (name, s) in [
            ("external_rate_per_year", &p.external_rate_per_year),
            ("import_ramp_factor", &p.import_ramp_factor),
            ("weather_spread", &p.weather_spread),
            ("tank_most_h", &p.tank_most_h),
            ("retry_h", &p.retry_h),
            ("min_start_hours", &p.min_start_hours),
            ("unknown_storage_h", &p.unknown_storage_h),
            ("border_delay_h", &p.border_delay_h),
            ("neighbour_back_h", &p.neighbour_back_h),
            ("tie_h", &p.tie_h),
            ("sync_h", &p.sync_h),
            ("horizon_h", &p.horizon_h),
            ("water_refill_h", &p.water_refill_h),
        ] {
            check(name, s, time(s.value))?;
        }
        for (name, s) in [
            ("first_load_h", &p.first_load_h),
            ("pickup_share_per_h", &p.pickup_share_per_h),
        ] {
            check(name, s, s.value.valid())?;
        }
        let s = &p.stress.value;
        let ok = share(s.import_share) && s.factor_at_limit >= 1.0 && s.factor_unserved >= 1.0;
        check("stress", &p.stress, ok)?;
        for (name, w) in &p.weather {
            let v = &w.value;
            let ok = v.events_per_state_season.iter().all(|x| time(*x))
                && v.repair_h > 0.0
                && v.share_min > 0.0
                && v.share_min < v.share_max
                && v.share_max <= 1.0
                && v.exponent > 1.0;
            check(name, w, ok)?;
        }
        let w = &p.storm.value;
        let ok =
            share(w.quantile) && w.first_year <= w.last_year && w.exponent > 0.0 && time(w.share);
        check("storm", &p.storm, ok)?;
        let w = &p.wet_snow.value;
        let ok = w.cold_c < w.warm_c && w.threshold_mm > 0.0 && w.exponent > 0.0 && time(w.share);
        check("wet_snow", &p.wet_snow, ok)?;
        let ok = p.flood_depth_m.value > 0.0;
        check("flood_depth_m", &p.flood_depth_m, ok)?;
        let w = &p.weather_share.value;
        let ok = share(w.least) && share(w.most) && w.least < w.most;
        check("weather_share", &p.weather_share, ok)?;
        let w = &p.heat.value;
        let ok = w.water_c.is_finite() && time(w.flow_share) && share(w.loss_share);
        check("heat", &p.heat, ok)?;
        let every = |m: &BTreeMap<PlantKind, f64>| KINDS.iter().all(|k| m.contains_key(k));
        let ok = every(&p.start_h.value) && p.start_h.value.values().all(|x| time(*x));
        check("start_h", &p.start_h, ok)?;
        let ok = every(&p.start_success.value) && p.start_success.value.values().all(|x| share(*x));
        check("start_success", &p.start_success, ok)?;
        let f = &p.follower.value;
        let ok = [f.run_of_river, f.storage, f.thermal, f.variable]
            .iter()
            .all(|s| time(s.restart_h) && time(s.ramp_h));
        check("follower", &p.follower, ok)?;
        let c = &p.cold_load.value;
        let ok = time(c.extra) && c.full_after_h > 0.0 && c.decay_h > 0.0;
        check("cold_load", &p.cold_load, ok)?;
        let c = &p.water_failure_curve.value;
        let ok = c.len() > 1
            && c[0] == (0.0, 0.0)
            && c.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1);
        check("water_failure_curve", &p.water_failure_curve, ok)?;
        Ok(p)
    }
}

/// `regions/<region>/outage.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionOutage {
    #[serde(default)]
    pub enabled: bool,
    /// Count plants with [`Basis::Rule`].
    #[serde(default)]
    pub use_rule_plants: bool,
    pub import_capacity_mw: Sourced<f64>,
    /// Turbines of all storage plants, black-start plants included, and their energy when full.
    pub storage_mw: Sourced<f64>,
    pub storage_mwh: Sourced<f64>,
    pub thermal_mw: Sourced<f64>,
    pub sewage_kept: Sourced<SewageKept>,
}

/// Removal of the waste water plants of the country without the grid, over their normal removal.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SewageKept {
    pub organic: f64,
    pub nitrogen: f64,
    pub phosphorus: f64,
}

impl RegionOutage {
    pub fn parse(text: &str) -> Result<Self, String> {
        let p: Self = toml::from_str(text).map_err(|e| format!("outage.toml: {e}"))?;
        for (name, s) in [
            ("import_capacity_mw", &p.import_capacity_mw),
            ("storage_mw", &p.storage_mw),
            ("storage_mwh", &p.storage_mwh),
            ("thermal_mw", &p.thermal_mw),
        ] {
            check(name, s, s.value.is_finite() && s.value >= 0.0)?;
        }
        let k = &p.sewage_kept.value;
        let ok = [k.organic, k.nitrogen, k.phosphorus]
            .iter()
            .all(|x| (0.0..=1.0).contains(x));
        check("sewage_kept", &p.sewage_kept, ok)?;
        Ok(p)
    }
}

/// Rows of a CSV table by column name. Lines that start with `#` are comments; fields may be quoted.
pub(crate) struct Csv {
    name: String,
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Csv {
    pub(crate) fn parse(name: &str, text: &str) -> Result<Self, String> {
        let mut lines = text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(split);
        let header = lines.next().ok_or(format!("{name}: no header"))?;
        let rows: Vec<Vec<String>> = lines.collect();
        if let Some(r) = rows.iter().find(|r| r.len() != header.len()) {
            return Err(format!("{name}: {} fields in row {r:?}", r.len()));
        }
        Ok(Self {
            name: name.to_string(),
            header,
            rows,
        })
    }

    fn column(&self, name: &str) -> Result<usize, String> {
        self.header
            .iter()
            .position(|h| h == name)
            .ok_or(format!("{}: no column {name}", self.name))
    }

    fn text(&self, row: usize, column: &str) -> Result<&str, String> {
        Ok(&self.rows[row][self.column(column)?])
    }

    /// `None`: empty field.
    fn maybe(&self, row: usize, column: &str) -> Result<Option<f64>, String> {
        let t = self.text(row, column)?;
        if t.is_empty() {
            return Ok(None);
        }
        match t.parse::<f64>() {
            Ok(x) if x.is_finite() && x >= 0.0 => Ok(Some(x)),
            _ => Err(format!("{}: {column} = {t}", self.name)),
        }
    }

    fn number(&self, row: usize, column: &str) -> Result<f64, String> {
        self.maybe(row, column)?
            .ok_or(format!("{}: empty {column}", self.name))
    }
}

fn split(line: &str) -> Vec<String> {
    let (mut fields, mut field, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = line.trim_end_matches('\r').chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(std::mem::take(&mut field)),
            c => field.push(c),
        }
    }
    fields.push(field);
    fields
}

/// A state of the country.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub code: String,
    pub name: String,
    /// Share of the national load and of the national generation by source.
    pub load_share: f64,
    pub hydro_share: f64,
    pub wind_share: f64,
    pub pv_share: f64,
    pub thermal_share: f64,
    /// Share of every sector ([`Tables::sectors`]) in the load of the state; the rest is losses.
    pub sector_share: Vec<f64>,
    /// Share of the people whose water supply runs unrestricted through 72 h without electricity.
    pub water_72h: f64,
}

/// A black-start capable plant with a known capacity.
#[derive(Clone, Debug, PartialEq)]
pub struct BlackStartPlant {
    pub id: String,
    pub name: String,
    pub state: usize,
    pub kind: PlantKind,
    pub mw: f64,
    /// Water body of its reservoir in the water simulation; empty: none known.
    pub reservoir: String,
    /// Energy of the full reservoir; `None`: volume or head not known, or no storage.
    pub energy_mwh: Option<f64>,
    pub basis: Basis,
    pub status: Status,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sector {
    pub id: String,
    /// Prefixes of the product codes that belong to it.
    pub products: Vec<String>,
    /// Loss of an outage of 1 h and of 48 h, EUR per kWh not supplied.
    pub cost_1h: f64,
    pub cost_48h: f64,
    pub ride_through_h: f64,
    pub restart_h: f64,
    /// Share of the output that needs electricity.
    pub dependence: f64,
}

impl Sector {
    /// Mining and manufacturing: sections B and C of NACE.
    pub fn is_industry(&self) -> bool {
        !self.products.is_empty() && self.products.iter().all(|p| p.starts_with(['B', 'C']))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub id: String,
    pub fails_after_h: f64,
    pub reason: String,
}

/// The tables of a region.
#[derive(Clone, Debug, PartialEq)]
pub struct Tables {
    pub states: Vec<State>,
    /// `(state, state, thermal rating in MVA)`.
    pub ties: Vec<(usize, usize, f64)>,
    /// `(state, neighbouring country, thermal rating in MVA)`.
    pub borders: Vec<(usize, String, f64)>,
    pub plants: Vec<BlackStartPlant>,
    /// Black-start plants without a known capacity: listed, not used.
    pub unused_plants: Vec<String>,
    pub sectors: Vec<Sector>,
    pub services: Vec<Service>,
}

/// Texts of the tables.
#[derive(Clone, Copy, Debug)]
pub struct TableTexts<'a> {
    pub states: &'a str,
    pub ties: &'a str,
    pub plants: &'a str,
    pub water: &'a str,
    pub sectors: &'a str,
    pub services: &'a str,
}

/// MWh per m3 and m of head at an efficiency of 1.
const MWH_PER_M3_M: f64 = 1000.0 * 9.81 / 3.6e9;

impl Tables {
    /// Reads the tables below `regions/`.
    pub fn load(regions: &Path, region: &str, p: &OutageParams) -> Result<Self, String> {
        let read = |folder: &str, file: &str| {
            let path = regions.join(folder).join(file);
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
        };
        Self::parse(
            TableTexts {
                states: &read(region, "outage_states.csv")?,
                ties: &read(region, "grid_ties.csv")?,
                plants: &read(region, "blackstart_plants.csv")?,
                water: &read(region, "outage_water.csv")?,
                sectors: &read("common", "outage_sectors.csv")?,
                services: &read("common", "outage_services.csv")?,
            },
            p,
        )
    }

    pub fn parse(t: TableTexts, p: &OutageParams) -> Result<Self, String> {
        let table = Csv::parse("outage_sectors.csv", t.sectors)?;
        let mut sectors = Vec::new();
        let mut keys = Vec::new();
        for r in 0..table.rows.len() {
            let list = |c: &str| -> Result<Vec<String>, String> {
                Ok(table.text(r, c)?.split(';').map(str::to_string).collect())
            };
            keys.push((list("load")?, table.number(r, "weight")?));
            let s = Sector {
                id: table.text(r, "sector")?.to_string(),
                products: list("products")?,
                cost_1h: table.number(r, "cost_1h")?,
                cost_48h: table.number(r, "cost_48h")?,
                ride_through_h: table.number(r, "ride_through_h")?,
                restart_h: table.number(r, "restart_h")?,
                dependence: table.number(r, "dependence")?,
            };
            if s.cost_1h <= 0.0 || s.cost_48h <= 0.0 || s.dependence > 1.0 {
                return Err(format!("outage_sectors.csv: bad value of {}", s.id));
            }
            sectors.push(s);
        }

        let table = Csv::parse("outage_states.csv", t.states)?;
        let water = Csv::parse("outage_water.csv", t.water)?;
        let first = table.column("year")? + 1;
        let mut states = Vec::new();
        let mut raw = Vec::new();
        for r in 0..table.rows.len() {
            let code = table.text(r, "state")?.to_string();
            let load: f64 = (first..table.header.len())
                .filter(|c| !table.header[*c].starts_with("gen_"))
                .map(|c| table.number(r, &table.header[c]))
                .sum::<Result<f64, String>>()?;
            if load <= 0.0 {
                return Err(format!("outage_states.csv: no load in {code}"));
            }
            let mut sector_share = Vec::new();
            for (columns, weight) in &keys {
                let mwh: f64 = columns
                    .iter()
                    .map(|c| table.number(r, c))
                    .sum::<Result<f64, String>>()?;
                sector_share.push(weight * mwh / load);
            }
            let row = (0..water.rows.len())
                .find(|w| water.text(*w, "state") == Ok(code.as_str()))
                .ok_or(format!("outage_water.csv: no state {code}"))?;
            let mut generation = [load, 0.0, 0.0, 0.0, 0.0];
            for (g, c) in
                generation[1..]
                    .iter_mut()
                    .zip(["gen_hydro", "gen_wind", "gen_pv", "gen_thermal"])
            {
                *g = table.number(r, c)?;
            }
            raw.push(generation);
            states.push(State {
                code,
                name: table.text(r, "name")?.to_string(),
                load_share: 0.0,
                hydro_share: 0.0,
                wind_share: 0.0,
                pv_share: 0.0,
                thermal_share: 0.0,
                sector_share,
                water_72h: water.number(row, "people_unrestricted_72h")?.min(1.0),
            });
        }
        let sum = |k: usize| raw.iter().map(|g| g[k]).sum::<f64>().max(f64::MIN_POSITIVE);
        for (s, g) in states.iter_mut().zip(&raw) {
            s.load_share = g[0] / sum(0);
            s.hydro_share = g[1] / sum(1);
            s.wind_share = g[2] / sum(2);
            s.pv_share = g[3] / sum(3);
            s.thermal_share = g[4] / sum(4);
        }
        let index = |code: &str| states.iter().position(|s| s.code == code);

        let table = Csv::parse("grid_ties.csv", t.ties)?;
        let (mut ties, mut borders) = (Vec::new(), Vec::new());
        for r in 0..table.rows.len() {
            let from = table.text(r, "from")?;
            let a = index(from).ok_or(format!("grid_ties.csv: no state {from}"))?;
            let (to, mva) = (table.text(r, "to")?, table.number(r, "s_nom_mva")?);
            match index(to) {
                Some(b) => ties.push((a, b, mva)),
                None => borders.push((a, to.to_string(), mva)),
            }
        }

        let table = Csv::parse("blackstart_plants.csv", t.plants)?;
        let (mut plants, mut unused_plants) = (Vec::new(), Vec::new());
        for r in 0..table.rows.len() {
            let id = table.text(r, "id")?.to_string();
            let bad = |what: &str| format!("blackstart_plants.csv: bad {what} of {id}");
            let kind = PlantKind::parse(table.text(r, "kind")?).ok_or(bad("kind"))?;
            let basis = match table.text(r, "basis")? {
                "named" => Basis::Named,
                "class" => Basis::Class,
                "rule" => Basis::Rule,
                _ => return Err(bad("basis")),
            };
            let status = match table.text(r, "status")? {
                "verified" => Status::Verified,
                "derived" => Status::Derived,
                "estimated" => Status::Estimated,
                _ => return Err(bad("status")),
            };
            if table.text(r, "source")?.is_empty() {
                return Err(bad("source"));
            }
            let state = index(table.text(r, "state")?).ok_or(bad("state"))?;
            let Some(mw) = table.maybe(r, "capacity_mw")? else {
                unused_plants.push(id);
                continue;
            };
            let energy_mwh = match (
                table.maybe(r, "storage_mm3")?,
                table.maybe(r, "head_m")?,
                kind.has_storage(),
            ) {
                (Some(v), Some(h), true) => {
                    Some(v * 1e6 * h * MWH_PER_M3_M * p.turbine_efficiency.value)
                }
                _ => None,
            };
            plants.push(BlackStartPlant {
                name: table.text(r, "name")?.to_string(),
                state,
                kind,
                mw,
                reservoir: table.text(r, "reservoir")?.to_string(),
                energy_mwh,
                basis,
                status,
                id,
            });
        }

        let table = Csv::parse("outage_services.csv", t.services)?;
        let services = (0..table.rows.len())
            .map(|r| {
                Ok(Service {
                    id: table.text(r, "service")?.to_string(),
                    fails_after_h: table.number(r, "fails_after_h")?,
                    reason: table.text(r, "reason")?.to_string(),
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            states,
            ties,
            borders,
            plants,
            unused_plants,
            sectors,
            services,
        })
    }

    /// Sector of a product code: the longest matching prefix.
    pub fn sector_of(&self, product: &str) -> Option<usize> {
        let mut best: Option<(usize, usize)> = None;
        for (i, s) in self.sectors.iter().enumerate() {
            for p in &s.products {
                if product.starts_with(p.as_str()) && best.is_none_or(|(n, _)| p.len() > n) {
                    best = Some((p.len(), i));
                }
            }
        }
        best.map(|(_, i)| i)
    }
}
