//! Landscape and supply layers of the game: land cover, glaciers, water bodies from data,
//! boundary inflows, irrigation fields and the quality chain ([`crate::supply_quality`]).
//!
//! [`Landscape`] reads the package folder `landscape/` (written by `export_landscape`; every
//! component is optional) and hooks into the season loop:
//!
//! - [`Landscape::attach_static`] runs while the basin is built, before the spin-up: land
//!   cover tiles with the shares of the first year, glaciers, boundary inflows and the water
//!   bodies that exist at the start (natural lakes and dams of earlier years).
//! - [`Landscape::attach_quality`] runs after the spin-up and the water system are in place.
//! - [`Landscape::before_day`] and [`Landscape::after_day`] are called around every
//!   `Basin::step`: they follow the land-cover history year by year (the player's own land-use
//!   changes stay: the history then acts as a trend of changes, not as absolute shares), set
//!   the CO2 of the year, place dams in their construction year, keep the basin calendar on the
//!   real day of year when glaciers or rule curves need it, run the irrigation fields and the
//!   daily loads of the quality chain.
//! - The season-level levers ([`Landscape::set_border_factors`], wastewater plant levels, land
//!   use) are called by the player-action layer (`actions.rs`) between seasons.
//!
//! Conservation: all changes go through `upstream-sim` operations that conserve water
//! (`Basin::change_land_use`, `set_waterbody`, the glacier year end). Water bodies that exist
//! at the start start at their initial state during the spin-up, later dams start empty.
//!
//! Nothing here names a region; tables and series come from the package.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use upstream_sim::{
    basin::{Basin, BasinDay},
    boundary::{self, BoundaryInflow, BoundaryInflows, Source},
    glacier::Glacier,
    glacier_config::GlacierConfig,
    glacier_layer,
    land::{Forcing, State},
    landcover::{
        ClassTable, LandCover, LandCoverParams, history::ShareHistory, local_climate::LocalClimate,
    },
    moisture::{Feedback, MoistureLinks, ResponseBand, UnitCells},
    water_use::irrigation::{IrrigationSystem, RegionIrrigation, area_share},
    water_use::level_rule::{LevelRule, Levels, Zone},
    waterbodies::{Record, WaterbodySchedule},
    wetland::{WetlandLayer, WetlandParams, parse_shares},
};

use crate::calendar::Date;
use crate::package::{LocalAdjust, Package};
use crate::supply_quality::SupplyQuality;

/// Groups the player can set with the land-use tool, in the order of the sliders.
pub const TOOL_GROUPS: [&str; 4] = ["forest", "wetland", "crop", "built"];

/// Land-cover data of the package.
#[derive(Clone, Debug)]
struct LandCoverData {
    table: ClassTable,
    history: ShareHistory,
    /// Column of every land class of the table in the shares file.
    land_cols: Vec<usize>,
    co2: Vec<(i32, f64)>,
    /// Shares of the mean over all years (the mix the calibrated parameters refer to).
    reference: Vec<Vec<f64>>,
    wind_2m_ms: f64,
}

impl LandCoverData {
    /// Land-class shares `[unit][land class]` of a year.
    fn shares_in(&self, year: i32) -> Vec<Vec<f64>> {
        self.history
            .at(year)
            .iter()
            .map(|row| self.land_cols.iter().map(|&c| row[c]).collect())
            .collect()
    }
}

/// CO2 of a year from a series (linear, held constant outside); `None` for an empty series.
fn co2_of(series: &[(i32, f64)], year: i32) -> Option<f64> {
    let (&(y0, p0), &(y1, p1)) = (series.first()?, series.last()?);
    if year <= y0 {
        return Some(p0);
    }
    if year >= y1 {
        return Some(p1);
    }
    let k = series.iter().position(|&(y, _)| y >= year)?;
    let ((ya, pa), (yb, pb)) = (series[k - 1], series[k]);
    Some(pa + (pb - pa) * f64::from(year - ya) / f64::from(yb - ya))
}

/// File of the package with the limit and warning level of the units, written by `export_well_limits`.
pub const LEVEL_LIMITS: &str = "level_limits.csv";

/// File of the package with the sub-regions of the units: `unit,zone,share,limit_sd,warning_sd`
/// (`pipeline/irrigation_districts.py`).
pub const LEVEL_ZONES: &str = "level_zones.csv";

/// Parses `unit,limit_m,warning_m` with the optional columns `zone,share`: a row with a share is a part of the unit
/// with levels of its own (a sub-region of the authority, or the rest of the unit with an empty name).
fn parse_levels(text: &str, units: usize) -> Result<(Vec<Option<Levels>>, Vec<Zone>), String> {
    let t = crate::package::Table::parse(text, LEVEL_LIMITS)?;
    let unit = t.column("unit")?;
    let zone = t.column("zone").ok().zip(t.column("share").ok());
    let mut out = vec![None; units];
    let mut zones: Vec<Zone> = Vec::new();
    for k in 0..t.len() {
        let u: usize = (t.cell(k, unit).parse()).map_err(|_| "level_limits.csv: bad unit")?;
        let l = Levels {
            limit_m: t.number(k, "limit_m")?,
            warning_m: t.number(k, "warning_m")?,
        };
        if u >= units || l.warning_m < l.limit_m {
            return Err(format!("level_limits.csv: bad row {}", k + 2));
        }
        match zone {
            Some((name, share)) if !t.cell(k, share).is_empty() => zones.push(Zone {
                name: t.cell(k, name).to_string(),
                unit: u,
                share: (t.cell(k, share).parse())
                    .map_err(|_| format!("level_limits.csv: bad share in row {}", k + 2))?,
                levels: l,
                since: None,
            }),
            _ => out[u] = Some(l),
        }
    }
    Ok((out, zones))
}

/// Irrigation fields with the daily demand they set on the water system.
#[derive(Clone)]
struct Irrigation {
    system: IrrigationSystem,
    irrigated_ha: f64,
    /// Demand set today per unit, m3/day.
    demand: Vec<f64>,
    /// Claim of the node that carries the irrigation (public agriculture).
    claim: usize,
    /// Growth of the irrigated area from the region table ([`RegionIrrigation::area_share`]).
    history: Vec<(i32, f64)>,
    /// Limits by the groundwater level (`level_limits.csv` of the package); `None` without them.
    limits: Option<LevelRule>,
    /// Share of the farms that keep the limits under the player's law, in every unit of the country.
    limits_law: f64,
    /// Units the player governs (empty = all).
    own: Vec<bool>,
    irrigable_ha: Option<f64>,
    /// Share of the irrigated land of every unit that has wells; the rest takes from the river.
    well_share: Vec<f64>,
    /// Volume a permit grants in a calendar year, mm over the irrigated land (`[model] permit_mm_year`).
    permit_mm: Option<f64>,
    /// Factor on that volume under a pumping quota, in the units the player governs; `None` without a quota.
    quota: Option<f64>,
    /// Water every unit has drawn for irrigation in the year `drawn_year`, m3.
    drawn_m3: Vec<f64>,
    drawn_year: i32,
    /// Whether the farms plan with the yearly volume of their permits also without a quota: they stop asking
    /// when it is used up. False in a game saved before the permits counted.
    permit_binds: bool,
    /// Share of today's need of the fields that the farms ask for under their permits.
    asked_share: Vec<f64>,
    /// Monthly mean heads for `export_well_limits`; `None` in the game.
    head_log: Option<HeadLog>,
}

/// Mean head of every unit by month, m.
#[derive(Clone, Debug, Default)]
struct HeadLog {
    month: Option<(i32, u32)>,
    days: f64,
    sum: Vec<f64>,
    done: Vec<Vec<f64>>,
}

impl HeadLog {
    fn add(&mut self, month: (i32, u32), head_m: &[f64]) {
        if self.month != Some(month) {
            if self.month.is_some() {
                let mean = self.sum.iter().map(|s| s / self.days).collect();
                self.done.push(mean);
            }
            (self.month, self.days, self.sum) = (Some(month), 0.0, vec![0.0; head_m.len()]);
        }
        self.days += 1.0;
        for (s, h) in self.sum.iter_mut().zip(head_m) {
            *s += h;
        }
    }
}

impl std::fmt::Debug for Irrigation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Irrigation({:.1} ha)", self.irrigated_ha)
    }
}

/// Static inputs of the sediment layer of a package: unit factors, parameters and the ratings of
/// the boundary inflows.
#[derive(Clone, Debug)]
struct SedimentInputs {
    factors: Vec<upstream_sim::sediment::UnitFactors>,
    params: upstream_sim::sediment::SedimentParams,
    boundary: Vec<Option<upstream_sim::sediment::BoundaryRating>>,
}

/// Sediment of one season per unit (t of soil eroded and delivered, mean and highest suspended
/// sediment of the reach in mg/L) and the reservoir capacity left per unit (share of the original;
/// `None` without a reservoir).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SedimentRecord {
    pub year: i32,
    pub season: usize,
    /// Middle of the season as a decimal year (for charts).
    pub mid_year: f64,
    pub eroded_t: Vec<f64>,
    pub delivered_t: Vec<f64>,
    pub ssc_mean_mg_l: Vec<f64>,
    pub ssc_max_mg_l: Vec<f64>,
    pub capacity_share: Vec<Option<f64>>,
}

/// Weather effects of the player's land-use changes over a season (roadmap item 13): the local
/// temperature offset of the changed units and the precipitation the moisture-recycling feedback added
/// or removed downwind. Volumes in m3, temperatures in K.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LandWeather {
    pub days: usize,
    /// Evapotranspiration change of the land-use change (running mean that drives the feedback), m3.
    pub d_et_m3: f64,
    /// Precipitation change applied (central response) and its band, m3.
    pub d_precip_m3: f64,
    pub d_precip_low_m3: f64,
    pub d_precip_high_m3: f64,
    /// Precipitation change per unit, mm over the unit (central).
    pub unit_precip_mm: Vec<f64>,
    /// Mean offset of the daily mean temperature per unit, K.
    pub unit_temp_k: Vec<f64>,
}

/// Moisture and local-climate parameters of the class table (`[moisture]`: response band and the
/// memory of the running mean, days).
fn moisture_settings(text: &str) -> (ResponseBand, f64) {
    let v: toml::Value = toml::from_str(text).unwrap_or(toml::Value::Integer(0));
    let d = ResponseBand::default();
    let num = |k: &str, x: f64| {
        v.get("moisture")
            .and_then(|m| m.get(k))
            .and_then(|n| n.as_float().or_else(|| n.as_integer().map(|i| i as f64)))
            .unwrap_or(x)
    };
    (
        ResponseBand {
            low: num("response_low", d.low),
            central: num("response_central", d.central),
            high: num("response_high", d.high),
        },
        num("memory_days", 30.0),
    )
}

/// A loaded landscape with the population tables the quality chain starts from.
pub struct Setup {
    pub landscape: Landscape,
    /// Population and population on the public sewer per unit in the start year.
    pub population: Vec<f64>,
    pub connected: Vec<f64>,
    /// Population in the year of the wastewater plant list.
    pub reference_population: Vec<f64>,
}

/// The landscape and supply layers of a game (see the module documentation).
#[derive(Clone, Debug)]
pub struct Landscape {
    landcover: Option<LandCoverData>,
    /// CO2 series that replaces the package's (the climate layer sets it); `(year, ppm)`.
    pub co2_override: Option<Vec<(i32, f64)>>,
    /// Rise of CO2 against the conditions of the weather of each year, `(year, ppm)` (the climate
    /// layer sets it, `ClimateGame::co2_rise_series`): the stomatal effect of the land-cover layer
    /// counts from the CO2 under which the weather was observed, as the reference evapotranspiration
    /// of a package without land cover does (`Package::pet_co2_rise`), because the parameters were
    /// calibrated without a CO2 term. `None`: no rise (the record replayed in its own years).
    pub co2_rise: Option<Vec<(i32, f64)>>,
    schedule: Option<WaterbodySchedule>,
    /// Wetland shares per unit and parameters (`landscape/wetlands/`), if the package has them.
    wetlands: Option<(Vec<f64>, WetlandParams)>,
    /// Restoration potential per unit (`landscape/wetlands/potential.csv`): the wetland share
    /// a restore order may reach at most, at least the present share.
    wetland_potential: Option<Vec<f64>>,
    /// Peat soils per unit, share of the unit area (`landscape/wetlands/peat.csv`, GLWD v2
    /// peatland classes; `docs/modules/land-levers.md`).
    wetland_peat: Option<Vec<f64>>,
    /// Emissions of the peat soils of every unit per season played, t CO2e a year (history of the
    /// inspector chart), with the decimal year of the season.
    pub peat_history: Vec<(f64, Vec<f64>)>,
    /// Glacier band table, the layer configuration of the parameter file (`docs/modules/
    /// snow-glacier.md`, the same [`GlacierConfig`] as the calibration) and the glaciers built
    /// from the table (thickness, terrain factors).
    glaciers: Option<(
        Vec<glacier_layer::BandRow>,
        GlacierConfig,
        Vec<Option<Glacier>>,
    )>,
    /// Observed late-summer bare-ice albedo per outline and year (`glaciers/ice-albedo.csv`),
    /// shown by the glacier view; the simulation uses it only when the parameters were fitted
    /// with it (`glacier_albedo_weight`).
    ice_albedo: Option<upstream_sim::glacier_albedo::IceAlbedoSeries>,
    boundary: Option<BoundaryInflows>,
    /// The quality chain, if the package has quality inputs.
    pub quality: Option<SupplyQuality>,
    /// Static erosion factors and parameters of the sediment layer (`landscape/sediment/`), if the
    /// package has them; attached to the basin after the spin-up ([`Landscape::attach_sediment`]).
    sediment: Option<SedimentInputs>,
    /// Sediment of every season played, per unit (`docs/modules/sediment.md`): the history of the
    /// inspector's chart and the season report.
    pub sediment_history: Vec<SedimentRecord>,
    /// Season reports of the demand nodes of the last season (set by the campaign).
    pub last_nodes: Vec<upstream_sim::quality::supply::NodeSeason>,
    /// The same reports one season earlier (deaths reach the registry one season late).
    pub prev_nodes: Vec<upstream_sim::quality::supply::NodeSeason>,
    irrigation: Option<Irrigation>,
    /// Units whose land use the player has changed.
    player_changed: Vec<bool>,
    /// Built-up share added to every unit by the zoning laws and the land take after the record
    /// (`actions/zoning.rs`), share of the unit area; empty without them. Taken from cropland
    /// and grassland.
    built_offset: Vec<f64>,
    /// The offset already in the land use of a unit the player changed (its shares follow only
    /// the change of the offset).
    applied_offset: Vec<f64>,
    /// Moisture-recycling feedback of land-use change (`landscape/moisture/`), roadmap item 13.
    moisture: Option<Feedback>,
    /// Local temperature offsets of the land-cover classes (`[local_climate]` of the class table).
    local_climate: Option<LocalClimate>,
    /// Land-class shares of the historical land cover of the current year as the layer would run them
    /// (without the wetland group when a wetland layer owns it, normalised): the reference of the
    /// land-use effects.
    reference_shares: Vec<Vec<f64>>,
    /// Weather effects of land use in the running season and in the last finished one.
    land_weather: LandWeather,
    last_land_weather: LandWeather,
    applied_year: i32,
    first_year: i32,
    units: usize,
    /// Class names of the land-cover layer in share order.
    pub class_names: Vec<String>,
    /// Water the placements added before the run started, m3 (initial condition).
    pub placed_m3: f64,
    /// Water that placements during the run added since the last [`Landscape::take_added_m3`].
    added_m3: f64,
    components: Vec<String>,
}

pub fn calendar_day(date: Date) -> u32 {
    let doy = date.day_of_year();
    let leap = date.year % 4 == 0 && (date.year % 100 != 0 || date.year % 400 == 0);
    (if leap && doy > 59 { doy - 1 } else { doy }).min(365)
}

fn doy_of_month_day(text: &str) -> Option<u32> {
    let (m, d) = text.split_once('-')?;
    let (m, d): (usize, u32) = (m.parse().ok()?, d.parse().ok()?);
    const DAYS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    ((1..=12).contains(&m) && d >= 1 && d <= DAYS[m - 1])
        .then(|| DAYS[..m - 1].iter().sum::<u32>() + d)
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads a `date,value` CSV aligned to `dates`; missing days are NaN.
fn aligned_series(path: &Path, dates: &[Date]) -> Result<Vec<f64>, String> {
    let mut by_date: BTreeMap<String, f64> = BTreeMap::new();
    for line in read(path)?.lines().skip(1) {
        let mut f = line.split(',');
        if let (Some(d), Some(v)) = (f.next(), f.next())
            && let Ok(v) = v.trim().parse::<f64>()
        {
            by_date.insert(d.trim().to_string(), v);
        }
    }
    Ok(dates
        .iter()
        .map(|d| {
            by_date
                .get(&format!("{:04}-{:02}-{:02}", d.year, d.month, d.day))
                .copied()
                .unwrap_or(f64::NAN)
        })
        .collect())
}

/// Moisture feedback of the package: links and unit cells of `dir`, the units' areas and their mean
/// precipitation per calendar month from the package forcing (the climatology the multipliers refer to).
fn load_moisture(dir: &Path, package: &Package, table: &str) -> Result<Feedback, String> {
    let units = package.units();
    let links = MoistureLinks::parse(&read(&dir.join("links.csv"))?, 1.0)?;
    let cells = UnitCells::parse(&read(&dir.join("unit_cells.csv"))?, &links, units)?;
    let mut sum = vec![vec![0.0; units]; 12];
    let mut years = [0.0f64; 12];
    let mut last = (0, 0);
    for (d, date) in package.dates.iter().enumerate() {
        let m = date.month as usize - 1;
        if (date.year, date.month) != last {
            years[m] += 1.0;
            last = (date.year, date.month);
        }
        let day = &package.forcing[d * units * crate::package::VARIABLES..];
        for (u, s) in sum[m].iter_mut().enumerate() {
            let p = f64::from(day[u * crate::package::VARIABLES]);
            if p.is_finite() {
                *s += p;
            }
        }
    }
    for (row, n) in sum.iter_mut().zip(years) {
        for v in row.iter_mut() {
            *v /= n.max(1.0);
        }
    }
    let (band, memory) = moisture_settings(table);
    let area = package.reaches.iter().map(|r| r.area_km2).collect();
    Ok(Feedback::new(links, cells, area, sum, band, memory))
}

impl Landscape {
    /// Loads `<dir>/landscape/` of the package; `Ok(None)` if the package has none.
    pub fn load(dir: &Path, package: &Package) -> Result<Option<Self>, String> {
        let root = dir.join("landscape");
        let Ok(manifest) = fs::read_to_string(root.join("landscape.json")) else {
            return Ok(None);
        };
        let manifest: serde_json::Value =
            serde_json::from_str(&manifest).map_err(|e| format!("landscape.json: {e}"))?;
        let units = package.units();
        let has = |name: &str| {
            manifest["components"]
                .as_array()
                .is_some_and(|a| a.iter().any(|c| c.as_str() == Some(name)))
        };
        let first_year = package
            .first_day()
            .map(|d| d.season_start_on_or_after().season_year())
            .ok_or("no forcing days")?;
        let mut landscape = Self {
            landcover: None,
            co2_override: None,
            co2_rise: None,
            schedule: None,
            wetlands: None,
            wetland_potential: None,
            wetland_peat: None,
            peat_history: Vec::new(),
            glaciers: None,
            ice_albedo: None,
            boundary: None,
            quality: None,
            sediment: None,
            sediment_history: Vec::new(),
            last_nodes: Vec::new(),
            prev_nodes: Vec::new(),
            irrigation: None,
            player_changed: vec![false; units],
            built_offset: Vec::new(),
            applied_offset: Vec::new(),
            moisture: None,
            local_climate: None,
            reference_shares: Vec::new(),
            land_weather: LandWeather::default(),
            last_land_weather: LandWeather::default(),
            applied_year: i32::MIN,
            first_year,
            units,
            class_names: Vec::new(),
            placed_m3: 0.0,
            added_m3: 0.0,
            components: Vec::new(),
        };

        if has("landcover") {
            let dir = root.join("landcover");
            let table = ClassTable::parse(&read(&dir.join("landcover.toml"))?)?;
            let history = ShareHistory::from_csv(&read(&dir.join("shares.csv"))?)?;
            let land_cols: Vec<usize> = table
                .land_names()
                .iter()
                .map(|n| {
                    history
                        .classes
                        .iter()
                        .position(|c| c == n)
                        .ok_or(format!("shares file has no class {n:?}"))
                })
                .collect::<Result<_, _>>()?;
            let co2 = read(&dir.join("co2.csv"))
                .map(|t| {
                    t.lines()
                        .filter(|l| !l.starts_with('#') && !l.starts_with("year"))
                        .filter_map(|l| {
                            let (y, p) = l.split_once(',')?;
                            Some((y.trim().parse().ok()?, p.trim().parse().ok()?))
                        })
                        .collect::<Vec<(i32, f64)>>()
                })
                .unwrap_or_default();
            // Mean wind of the forcing for the CO2 factor.
            let wind = {
                let (mut sum, mut n) = (0.0, 0usize);
                for chunk in package.forcing.chunks(crate::package::VARIABLES) {
                    let w = f64::from(chunk[5]);
                    if w.is_finite() {
                        sum += w;
                        n += 1;
                    }
                }
                if n > 0 { sum / n as f64 } else { 2.0 }
            };
            let mut data = LandCoverData {
                reference: Vec::new(),
                table,
                history,
                land_cols,
                co2,
                wind_2m_ms: wind,
            };
            let years: Vec<i32> = (data.history.first_year..=data.history.last_year()).collect();
            let classes = data.land_cols.len();
            let mut reference = vec![vec![0.0; classes]; units];
            for &y in &years {
                for (r, row) in reference.iter_mut().zip(data.shares_in(y)) {
                    for (a, b) in r.iter_mut().zip(row) {
                        *a += b / years.len() as f64;
                    }
                }
            }
            data.reference = reference;
            let classes: Vec<_> = data.table.land_classes().into_iter().cloned().collect();
            let table_text = read(&dir.join("landcover.toml"))?;
            let local = LocalClimate::parse(&table_text, &classes)?;
            landscape.local_climate = (!local.is_zero()).then_some(local);
            if has("moisture") {
                landscape.moisture =
                    Some(load_moisture(&root.join("moisture"), package, &table_text)?);
                landscape.components.push("moisture".into());
            }
            landscape.class_names = data
                .table
                .land_names()
                .iter()
                .map(|s| s.to_string())
                .collect();
            landscape.landcover = Some(data);
            landscape.components.push("landcover".into());
        }

        if has("waterbodies") {
            let records = Record::parse_table(&read(&root.join("waterbodies/waterbodies.csv"))?)?;
            let mut schedule = WaterbodySchedule::new(records);
            // Transfer tunnels that feed the bodies (optional), put in service in their year.
            let tunnels = root.join("waterbodies/diversions.csv");
            if tunnels.exists() {
                schedule = schedule.with_diversions(
                    upstream_sim::diversion::Diversion::parse_table(&read(&tunnels)?, units)?,
                );
            }
            landscape.schedule = Some(schedule);
            landscape.components.push("waterbodies".into());
        }

        if has("sediment") {
            let dir = root.join("sediment");
            let factors =
                upstream_sim::sediment::parse_units(&read(&dir.join("units.csv"))?, units)?;
            let params = upstream_sim::sediment::SedimentParams::from_toml(&read(
                &dir.join("sediment.toml"),
            )?)?;
            let boundary = if dir.join("boundaries.csv").exists() {
                upstream_sim::sediment::parse_boundary_ratings(
                    &read(&dir.join("boundaries.csv"))?,
                    units,
                )?
            } else {
                vec![None; units]
            };
            landscape.sediment = Some(SedimentInputs {
                factors,
                params,
                boundary,
            });
            landscape.components.push("sediment".into());
        }

        if has("wetlands") {
            let dir = root.join("wetlands");
            let shares = parse_shares(&read(&dir.join("wetlands.csv"))?, units)?;
            let params = WetlandParams::from_toml(&read(&dir.join("wetlands.toml"))?)?;
            if dir.join("potential.csv").exists() {
                let potential = parse_shares(&read(&dir.join("potential.csv"))?, units)?;
                landscape.wetland_potential = Some(
                    potential
                        .iter()
                        .zip(&shares)
                        .map(|(p, s)| p.max(*s))
                        .collect(),
                );
            }
            if dir.join("peat.csv").exists() {
                landscape.wetland_peat = Some(parse_shares(&read(&dir.join("peat.csv"))?, units)?);
            }
            landscape.wetlands = Some((shares, params));
            landscape.components.push("wetlands".into());
        }

        if has("glaciers") {
            let gdir = root.join("glaciers");
            let rows = glacier_layer::parse_band_rows(&read(&gdir.join("glacier-bands.csv"))?)?;
            let meta = fs::read_to_string(gdir.join("glaciers.json"))
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
            let start = meta
                .as_ref()
                .and_then(|v| v["hydrological_year_start"].as_str().map(str::to_string))
                .unwrap_or_else(|| "10-01".into());
            let values = fs::read_to_string(dir.join("params.txt"))
                .ok()
                .map(|t| params_map(&t))
                .unwrap_or_default();
            landscape.ice_albedo = fs::read_to_string(gdir.join("ice-albedo.csv"))
                .ok()
                .map(|t| {
                    upstream_sim::glacier_albedo::IceAlbedoSeries::parse(
                        &t,
                        "all",
                        upstream_sim::glacier_albedo::Before::First,
                    )
                })
                .transpose()?;
            let mut config = GlacierConfig::from_named(|k| values.get(k).copied());
            config.year_start_doy =
                doy_of_month_day(&start).ok_or("bad hydrological year start")?;
            config.survey_year = meta
                .as_ref()
                .and_then(|v| v[upstream_sim::glacier_config::HOLD_KEY].as_i64())
                .map(|y| y as i32);
            if config.albedo_weight.is_some() && landscape.ice_albedo.is_none() {
                return Err(
                    "params.txt: the glacier parameters were fitted with an observed ice albedo \
                     series, but the package has no glaciers/ice-albedo.csv"
                        .into(),
                );
            }
            let glaciers = config.glaciers(&rows, package.units())?;
            landscape.glaciers = Some((rows, config, glaciers));
            landscape.components.push("glaciers".into());
        }

        if has("boundaries") {
            let dir = root.join("boundaries");
            let rows = boundary::parse_table(&read(&dir.join("boundaries.csv"))?)?;
            let doy: Vec<u32> = package.dates.iter().map(|d| calendar_day(*d)).collect();
            let mut inflows = Vec::new();
            for row in rows {
                let mut b = if row.series == "live" {
                    BoundaryInflow::new(&row.name, row.kind, row.reach, Source::Live)
                } else if let Ok(q) = row.series.parse::<f64>() {
                    BoundaryInflow::new(&row.name, row.kind, row.reach, Source::Constant(q))
                } else {
                    let series = aligned_series(&dir.join(&row.series), &package.dates)?;
                    BoundaryInflow::from_series(&row.name, row.kind, row.reach, &series, &doy)
                };
                if let Some(n) = &row.neighbour {
                    b = b.from_neighbour(n);
                }
                inflows.push(b);
            }
            landscape.boundary = Some(BoundaryInflows::new(inflows));
            landscape.components.push("boundaries".into());
        }

        if has("quality") {
            let area: Vec<f64> = package.reaches.iter().map(|r| r.area_km2).collect();
            landscape.quality = Some(SupplyQuality::load(&root.join("quality"), units, &area)?);
            landscape.components.push("quality".into());
        }

        if has("irrigation") {
            let dir = root.join("irrigation");
            let table = RegionIrrigation::parse(
                &read(&dir.join("crops.toml"))?,
                &read(&dir.join("irrigation.toml"))?,
            )?;
            let t = crate::package::Table::parse(
                &read(&dir.join("class_areas.csv"))?,
                "class_areas.csv",
            )?;
            let (cu, cc, ca) = (t.column("unit")?, t.column("class")?, t.column("area_ha")?);
            let mut area = vec![vec![0.0; table.class_names.len()]; units];
            for k in 0..t.len() {
                let u: usize = t
                    .cell(k, cu)
                    .parse()
                    .map_err(|_| "class_areas.csv: bad unit")?;
                if let (true, Some(c)) = (u < units, table.class_index(t.cell(k, cc))) {
                    area[u][c] += t
                        .cell(k, ca)
                        .parse::<f64>()
                        .map_err(|_| "class_areas.csv: bad area")?;
                }
            }
            // The irrigated fields carry the demand; the rainfed fields of the food crops (all but
            // grassland) ask for nothing and give the yields of the food system
            // (`upstream_game::food`).
            // Irrigated share of the units by the record of their districts (`unit_scale.csv`, optional).
            let mut scale = vec![table.default_unit_scale; units];
            let mut authority = vec![false; units];
            let mut well_share = vec![1.0; units];
            let by_unit = dir.join("unit_scale.csv");
            if by_unit.exists() {
                let t = crate::package::Table::parse(&read(&by_unit)?, "unit_scale.csv")?;
                let (cu, cs) = (t.column("unit")?, t.column("scale")?);
                let rule = t.column("level_rule").ok();
                let wells = t.column("well_share").ok();
                for k in 0..t.len() {
                    let u: usize = t
                        .cell(k, cu)
                        .parse()
                        .map_err(|_| "unit_scale.csv: bad unit")?;
                    if u < units {
                        scale[u] = t
                            .cell(k, cs)
                            .parse()
                            .map_err(|_| "unit_scale.csv: bad scale")?;
                        authority[u] = rule.is_some_and(|c| t.cell(k, c) == "1");
                        if let Some(c) = wells {
                            let share: f64 = (t.cell(k, c).parse())
                                .map_err(|_| "unit_scale.csv: bad well_share")?;
                            well_share[u] = share.clamp(0.0, 1.0);
                        }
                    }
                }
            }
            let system = IrrigationSystem::new(&table, &area, Some(&scale))
                .irrigated_and_crops(|c| c != "grassland");
            let irrigated_ha: f64 = system.irrigated_area_ha().iter().sum();
            let limits_file = dir.join(LEVEL_LIMITS);
            let limits = match &table.restriction {
                Some(r) if limits_file.exists() => {
                    let (levels, zones) = parse_levels(&read(&limits_file)?, units)?;
                    Some(LevelRule::new(levels, authority, r.from_year).with_zones(zones))
                }
                _ => None,
            };
            landscape.irrigation = Some(Irrigation {
                system,
                irrigated_ha,
                demand: vec![0.0; units],
                claim: 3,
                history: table.history.clone(),
                limits,
                limits_law: 0.0,
                own: Vec::new(),
                irrigable_ha: table.irrigable_ha,
                well_share,
                permit_mm: table.permit_mm_year,
                quota: None,
                drawn_m3: vec![0.0; units],
                drawn_year: i32::MIN,
                permit_binds: true,
                asked_share: Vec::new(),
                head_log: None,
            });
            landscape.components.push("irrigation".into());
        }
        Ok(Some(landscape))
    }

    /// Water that water bodies placed during the run brought as initial storage since the last
    /// call, m3; the season report counts it as an inflow so that the balance closes.
    pub fn take_added_m3(&mut self) -> f64 {
        std::mem::take(&mut self.added_m3)
    }

    /// Table record of the water body in `unit` (lakes and dams of the package data).
    pub fn water_body_record(&self, unit: usize) -> Option<&Record> {
        self.schedule
            .as_ref()
            .and_then(|s| s.records.iter().find(|r| r.unit == unit))
    }

    /// Table records of all water bodies.
    pub fn water_body_records(&self) -> impl Iterator<Item = &Record> {
        self.schedule.iter().flat_map(|s| &s.records)
    }

    /// Components present in the package.
    pub fn components(&self) -> &[String] {
        &self.components
    }

    /// Whether the package has a land-cover layer.
    pub fn has_landcover(&self) -> bool {
        self.landcover.is_some()
    }

    /// Whether the package has a wetland layer.
    pub fn has_wetlands(&self) -> bool {
        self.wetlands.is_some()
    }

    /// Wetland share of `unit` at the start of the game (the package's present extent).
    pub fn wetland_start(&self, unit: usize) -> f64 {
        self.wetlands
            .as_ref()
            .and_then(|(s, _)| s.get(unit).copied())
            .unwrap_or(0.0)
    }

    /// Restoration potential of `unit` (share of the unit area), if the package has one.
    /// Peat soils of a unit, share of its area (`None` without the peat table).
    pub fn wetland_peat(&self, unit: usize) -> Option<f64> {
        self.wetland_peat
            .as_ref()
            .and_then(|p| p.get(unit).copied())
    }

    /// Whether the package has the peat table.
    pub fn has_peat(&self) -> bool {
        self.wetland_peat.is_some()
    }

    pub fn wetland_potential(&self, unit: usize) -> Option<f64> {
        self.wetland_potential
            .as_ref()
            .and_then(|p| p.get(unit).copied())
    }

    /// Capacity the farms need, m3/day per unit at `mm_day` over the irrigated land: in wells and
    /// in river pumps.
    pub fn farm_pumps_m3d(&self, mm_day: f64) -> (Vec<f64>, Vec<f64>) {
        let Some(i) = self.irrigation.as_ref() else {
            return (Vec::new(), Vec::new());
        };
        (i.system.irrigated_area_ha().iter().zip(&i.well_share))
            .map(|(ha, s)| (ha * 10.0 * mm_day * s, ha * 10.0 * mm_day * (1.0 - s)))
            .unzip()
    }

    /// Whether the package has glaciers.
    pub fn has_glaciers(&self) -> bool {
        self.glaciers.is_some()
    }

    /// Land that got water from the fields' equipment this year, ha per unit, when read after the summer
    /// ([`IrrigationSystem::watered_area_ha`]; empty without irrigation).
    pub fn watered_ha_by_unit(&self) -> Vec<f64> {
        self.irrigation
            .as_ref()
            .map_or(Vec::new(), |i| i.system.watered_area_ha())
    }

    /// Share of the irrigated land of every unit closed by the groundwater level now.
    pub fn closed_share_by_unit(&self) -> Vec<f64> {
        let limits = self.irrigation.as_ref().and_then(|i| i.limits.as_ref());
        limits.map_or(vec![0.0; self.units], |l| {
            (0..self.units).map(|u| l.closed_share(u)).collect()
        })
    }

    /// The sub-regions of the authority's rule with their state.
    pub fn level_zones(&self) -> &[Zone] {
        let limits = self.irrigation.as_ref().and_then(|i| i.limits.as_ref());
        limits.map_or(&[], |l| l.zones())
    }

    /// Irrigated area of every unit, ha (empty without irrigation).
    pub fn irrigated_ha_by_unit(&self) -> Vec<f64> {
        self.irrigation
            .as_ref()
            .map_or(Vec::new(), |i| i.system.irrigated_area_ha())
    }

    /// Cropland of the units `own` accepts now (after the player's land-use changes) over the
    /// cropland of the package's land-cover history in `year` (`None` without the land-cover
    /// layer): the food system scales the harvest of the crops with it (`upstream_game::food`).
    pub fn cropland_ratio(
        &self,
        basin: &Basin,
        year: i32,
        own: impl Fn(usize) -> bool,
    ) -> Option<f64> {
        let d = self.landcover.as_ref()?;
        let lc = basin.landcover.as_ref()?;
        let crop = lc.classes().iter().position(|c| c.name == "crop")?;
        let history = d.shares_in(year);
        let (mut now, mut then) = (0.0, 0.0);
        for u in (0..history.len()).filter(|u| own(*u)) {
            let a = lc.unit_area_km2(u);
            now += a * lc.shares(u).get(crop).copied().unwrap_or(0.0);
            then += a * history[u].get(crop).copied().unwrap_or(0.0);
        }
        (then > 0.0).then(|| now / then)
    }

    /// Irrigated area of the fields, ha (0 without irrigation).
    pub fn irrigated_ha(&self) -> f64 {
        self.irrigation.as_ref().map_or(0.0, |i| i.irrigated_ha)
    }

    /// Largest multiple of the irrigated area that a programme can add in the units `own` before the
    /// land with irrigation equipment is used up; infinite without a bound in the region table.
    pub fn irrigation_headroom(&self, own: impl Fn(usize) -> bool) -> f64 {
        let Some((i, bound)) = (self.irrigation.as_ref()).and_then(|i| Some((i, i.irrigable_ha?)))
        else {
            return f64::INFINITY;
        };
        let area = i.system.base_irrigated_ha();
        let base: f64 = (0..area.len()).filter(|u| own(*u)).map(|u| area[u]).sum();
        if base > 0.0 {
            (bound / base - 1.0).max(0.0)
        } else {
            f64::INFINITY
        }
    }

    /// The player's law that limits irrigation by the groundwater level in the units he governs: the
    /// share of the farms that keep it.
    pub fn set_level_rule(&mut self, kept: f64, own: Vec<bool>) {
        if let Some(i) = self.irrigation.as_mut() {
            i.limits_law = kept;
            i.own = own;
        }
    }

    /// Factor of the pumping quota on the yearly volume of the farms' permits (`None`: no quota in force).
    pub fn set_quota(&mut self, scale: Option<f64>) {
        if let Some(i) = self.irrigation.as_mut() {
            i.quota = scale;
        }
    }

    /// Keeps the monthly mean heads of the groundwater from now on ([`Self::month_heads`]).
    pub fn log_heads(&mut self) {
        if let Some(i) = self.irrigation.as_mut() {
            i.head_log = Some(HeadLog::default());
        }
    }

    /// The finished months since [`Self::log_heads`]: the mean head of every unit, m.
    pub fn month_heads(&self) -> &[Vec<f64>] {
        let log = self.irrigation.as_ref().and_then(|i| i.head_log.as_ref());
        log.map_or(&[], |l| &l.done)
    }

    /// Units where irrigation is restricted now by the groundwater level.
    pub fn restricted_units(&self) -> Vec<usize> {
        let limits = self.irrigation.as_ref().and_then(|i| i.limits.as_ref());
        limits.map_or(Vec::new(), |l| {
            (0..self.units).filter(|u| l.restricted(*u)).collect()
        })
    }

    /// The finished field seasons since the last call, with the crop names (empty without
    /// irrigation).
    pub fn take_harvests(
        &mut self,
    ) -> (
        Vec<upstream_sim::water_use::irrigation::Harvest>,
        Vec<String>,
    ) {
        self.irrigation
            .as_mut()
            .map_or((Vec::new(), Vec::new()), |i| {
                (i.system.take_harvests(), i.system.crop_names().to_vec())
            })
    }

    /// The food levers on the fields (`upstream_game::food`): a share `shift` of the maize area
    /// sown with soybean and sunflower, and the irrigated area of every crop raised by the
    /// multiple `expansion` from its rainfed fields. The irrigated area is that of `year` in the
    /// history of the region table.
    pub fn set_field_levers(&mut self, year: i32, shift: f64, expansion: f64) {
        let Some(i) = self.irrigation.as_mut() else {
            return;
        };
        let names = i.system.crop_names().to_vec();
        let area = i.system.base_area_by_crop();
        let of = |n: &str| names.iter().position(|c| c == n);
        let mut factor = vec![1.0; names.len()];
        if let Some(m) = of("maize_grain") {
            let moved = shift.clamp(0.0, 1.0) * area[m];
            factor[m] = 1.0 - shift.clamp(0.0, 1.0);
            let targets: Vec<usize> = ["soybean", "sunflower"]
                .iter()
                .filter_map(|n| of(n))
                .collect();
            let to: f64 = targets.iter().map(|t| area[*t]).sum();
            for t in targets {
                if to > 0.0 {
                    factor[t] = 1.0 + moved / to;
                }
            }
        }
        let built = area_share(&i.history, year);
        i.system
            .set_levers(&factor, built * (1.0 + expansion.max(0.0)) - 1.0);
        i.irrigated_ha = i.system.irrigated_area_ha().iter().sum();
    }

    /// CO2 concentration of a year, ppm: the climate layer's series if set, else the package's.
    pub fn co2_ppm(&self, year: i32) -> Option<f64> {
        if let Some(series) = &self.co2_override
            && let Some(v) = co2_of(series, year)
        {
            return Some(v);
        }
        self.landcover
            .as_ref()
            .and_then(|d| co2_of(&d.co2, year))
            .or(self.landcover.as_ref().map(|d| d.table.co2_reference_ppm))
    }

    /// CO2 the land-cover layer computes its stomatal effect with in `year`, ppm: the class table's
    /// reference concentration plus the rise of [`Landscape::co2_rise`] (the effect depends on the
    /// difference only), so the record replays as calibrated and the future effect counts from the
    /// CO2 of the weather. See `docs/modules/climate-game.md`.
    pub fn layer_co2_ppm(&self, year: i32) -> Option<f64> {
        let d = self.landcover.as_ref()?;
        let rise = self
            .co2_rise
            .as_ref()
            .and_then(|s| co2_of(s, year))
            .unwrap_or(0.0);
        Some(d.table.co2_reference_ppm + rise)
    }

    // ----- attaching ---------------------------------------------------------------------

    /// Attaches land cover, glaciers, boundary inflows and the water bodies that exist at the
    /// start. Call on the freshly built basin before the spin-up.
    pub fn attach_static(&mut self, mut basin: Basin, package: &Package, initial: &State) -> Basin {
        let area: Vec<f64> = package.reaches.iter().map(|r| r.area_km2).collect();
        if let Some(d) = &self.landcover {
            let mut layer = LandCover::new(
                &d.table,
                LandCoverParams::default(),
                &d.shares_in(self.first_year),
                &d.reference,
                &area,
                &package.elevation_m,
                initial,
            );
            layer.wind_2m_ms = d.wind_2m_ms;
            // Tiles without area are not stepped (exact for the hydrology); the units the player changes
            // step all of theirs (the moisture feedback needs every class's evapotranspiration).
            layer.skip_empty_tiles = true;
            layer.co2_ppm = self
                .layer_co2_ppm(self.first_year)
                .unwrap_or(d.table.co2_reference_ppm);
            basin = basin.with_landcover(layer);
        }
        if let Some((shares, params)) = &self.wetlands {
            basin = basin.with_wetlands(WetlandLayer::new(params.clone(), shares.clone()));
        }
        if let Some((rows, config, glaciers)) = &self.glaciers {
            let series = config.albedo_weight.and(self.ice_albedo.as_ref());
            let mut layer = config.layer_from(
                glaciers.clone(),
                glacier_layer::outline_ids(rows),
                package.latitude_deg.clone(),
                package.elevation_m.clone(),
                area.clone(),
                basin.params.land.t_melt,
                None,
                series,
            );
            if config.radiation {
                // The radiation model takes the day's weather of the package in `before_day`; the
                // spin-up, the previews and the ensembles step without it and use the mean weather
                // of the calendar day.
                let n = package.units();
                let per_day = n * crate::package::VARIABLES;
                layer.fit_climatology(
                    package.dates.len(),
                    |d| calendar_day(package.dates[d]),
                    |d, u| unit_weather_of(package, d * per_day, u),
                );
            }
            basin = basin.with_glaciers(layer);
        }
        if let Some(b) = &self.boundary {
            basin = basin.with_boundary(b.clone());
        }
        if let Some(s) = self.schedule.as_mut() {
            self.placed_m3 += s.place_due(&mut basin, self.first_year, self.first_year);
        }
        basin
    }

    /// Attaches the quality chain to the spun-up basin (with the water system attached). `cycle`
    /// is the forcing of the spin-up cycle, `population` and `connected` the demand table of
    /// the start year and `reference_population` that of the plant list's year.
    pub fn attach_quality(
        &mut self,
        basin: Basin,
        package: &Package,
        cycle: &[Vec<Forcing>],
        population: (&[f64], &[f64]),
        reference_population: &[f64],
    ) -> Basin {
        let Some(q) = self.quality.as_mut() else {
            return basin;
        };
        q.set_population(population.0, population.1);
        q.set_reference_population(reference_population);
        if let Some(lc) = basin.landcover.as_ref() {
            q.set_land_shares(land_shares(lc, self.units));
        }
        q.attach(basin, package, cycle, self.first_year)
    }

    /// Attaches the sediment layer to the spun-up basin: the suspended sediment and the bed start
    /// empty, reservoirs fill with the sediment that settles in them from now on.
    pub fn attach_sediment(&self, basin: &mut Basin) {
        if let Some(s) = &self.sediment {
            let mut layer = upstream_sim::sediment::SedimentLayer::new(
                s.params.clone(),
                s.factors.clone(),
                &basin.river,
            );
            layer.boundary = s.boundary.clone();
            basin.set_sediment(layer);
        }
    }

    /// Whether the package has the sediment layer.
    pub fn has_sediment(&self) -> bool {
        self.sediment.is_some()
    }

    /// Records the sediment season of `basin` (and starts a new one).
    pub fn finish_sediment_season(
        &mut self,
        basin: &mut Basin,
        year: i32,
        season: usize,
        mid_year: f64,
    ) {
        let Some(layer) = basin.sediment.as_mut() else {
            return;
        };
        let s = layer.take_season();
        let capacity_share = basin
            .river
            .waterbodies
            .iter()
            .map(|b| match b {
                Some(upstream_sim::lakes::Waterbody::Reservoir(r))
                    if r.params.capacity_m3 > 0.0 =>
                {
                    Some(r.capacity_m3() / r.params.capacity_m3)
                }
                _ => None,
            })
            .collect();
        self.sediment_history.push(SedimentRecord {
            year,
            season,
            mid_year,
            ssc_mean_mg_l: (0..s.ssc_sum.len()).map(|i| s.ssc_mean(i)).collect(),
            ssc_max_mg_l: s.ssc_max.clone(),
            eroded_t: s.eroded_t,
            delivered_t: s.delivered_t,
            capacity_share,
        });
    }

    /// Plant list year of the quality chain (the demand table is read at it).
    pub fn plant_reference_year(&self) -> Option<f64> {
        self.quality.as_ref().map(|q| q.plant_reference_year)
    }

    // ----- the day loop --------------------------------------------------------------------

    /// Call before `Basin::step` of day `day`.
    pub fn before_day(
        &mut self,
        basin: &mut Basin,
        package: &Package,
        day: usize,
        forcing: &[Forcing],
    ) {
        let date = package.dates[day];
        if self.applied_year != date.year {
            self.apply_year(basin, date.year);
        }
        basin.day_of_year = calendar_day(date);
        if let Some(layer) = basin.glaciers.as_mut() {
            // Observed ice albedo of the year (when fitted with it) and the day's weather of the
            // radiation model, from the package as in the calibration run.
            layer.set_year(date.year);
            if layer.use_weather {
                let start = day * package.units() * crate::package::VARIABLES;
                layer.set_day_weather(|u| unit_weather_of(package, start, u));
            }
        }
        if let Some(s) = self.schedule.as_mut() {
            self.added_m3 += s.place_due(basin, date.year, self.first_year);
        }
        if let Some(q) = self.quality.as_mut() {
            q.before_day(basin, forcing, date.year);
        }
        if let (Some(irr), Some(water)) = (self.irrigation.as_mut(), basin.water.as_mut())
            && irr.irrigated_ha > 0.0
        {
            if let (Some(log), Some(a)) = (irr.head_log.as_mut(), basin.aquifer.as_ref()) {
                log.add((date.year, date.month), &a.head);
            }
            if let (Some(limits), Some(a)) = (irr.limits.as_mut(), basin.aquifer.as_ref()) {
                let (law, own) = (irr.limits_law, &irr.own);
                limits.update(&a.head, date.year, |u| {
                    if own.get(u).copied().unwrap_or(true) {
                        law
                    } else {
                        0.0
                    }
                });
            }
            irr.demand =
                (irr.system).demand_under(date.day_of_year(), date.year, irr.limits.as_ref());
            if irr.drawn_year != date.year || irr.drawn_m3.len() != irr.demand.len() {
                irr.drawn_year = date.year;
                irr.drawn_m3 = vec![0.0; irr.demand.len()];
            }
            // Without a quota the farms keep to the volume of their permits on their own.
            irr.asked_share = match (irr.permit_mm, irr.permit_binds) {
                // Nothing to share out on a day without demand (most of the year).
                (Some(mm), true) if irr.demand.iter().any(|d| *d > 0.0) => {
                    let ha = irr.system.irrigated_area_ha();
                    (0..irr.demand.len())
                        .map(|u| {
                            let left = (mm * 10.0 * ha[u] - irr.drawn_m3[u]).max(0.0);
                            let ask = irr.demand[u];
                            if ask > left { left / ask } else { 1.0 }
                        })
                        .collect()
                }
                _ => vec![1.0; irr.demand.len()],
            };
            for (d, s) in irr.demand.iter_mut().zip(&irr.asked_share) {
                *d *= s;
            }
            // Water left of today's permit under a quota, m3 per unit.
            let left = match (irr.quota, irr.permit_mm) {
                (Some(q), Some(mm)) => permit_left(
                    q * mm,
                    &irr.system.irrigated_area_ha(),
                    &irr.drawn_m3,
                    &irr.own,
                ),
                _ => Vec::new(),
            };
            for (u, node) in water.nodes.iter_mut().enumerate() {
                if let Some(d) = node.demands.get_mut(irr.claim) {
                    d.demand_m3d = irr.demand[u];
                    d.consumptive_fraction = irr.system.efficiency(u);
                    // The farms draw from their own wells: no loss in the pipes of the town.
                    d.public = false;
                    // A quota cuts the volume of the year; the pumps may run at their full rate until then.
                    if let Some(l) = left.get(u) {
                        d.permit_m3d = *l;
                    }
                }
                // Fields without wells depend on the river: the wells give the share of today's
                // water that belongs to the fields they stand on.
                let share = irr.well_share[u];
                for (k, link) in node.links.iter_mut().enumerate() {
                    if node.link_sectors.get(k) == Some(&crate::water::FARMS) {
                        link.max_m3d = share * irr.demand[u];
                    }
                }
            }
        }
    }

    /// Call after `Basin::step` of day `day` with its result.
    pub fn after_day(
        &mut self,
        package: &Package,
        day: usize,
        forcing: &[Forcing],
        result: &BasinDay,
    ) {
        if let Some(q) = self.quality.as_mut() {
            q.after_day(result);
        }
        // The fields grow every day: the irrigated ones with the water delivered, the rainfed
        // ones of the food crops for their yield (`take_harvests`).
        if let Some(irr) = self.irrigation.as_mut() {
            let mut delivered = match irr.asked_share.len() {
                n if n == self.units => irr.asked_share.clone(),
                _ => vec![1.0; self.units],
            };
            if let Some(a) = &result.allocation {
                for c in a
                    .claims
                    .iter()
                    .filter(|c| c.sector == upstream_sim::water_use::allocate::Sector::Agriculture)
                {
                    if c.requested_m3d > 0.0 && c.node < delivered.len() {
                        delivered[c.node] *= c.delivered_m3d / c.requested_m3d;
                        if let Some(m3) = irr.drawn_m3.get_mut(c.node) {
                            *m3 += c.delivered_m3d;
                        }
                    }
                }
            }
            let et0: Vec<f64> = forcing.iter().map(|f| f.pet).collect();
            let rain: Vec<f64> = forcing.iter().map(|f| f.precipitation).collect();
            irr.system
                .step(package.dates[day].day_of_year(), &et0, &rain, &delivered);
        }
    }

    /// Follows the land-cover history and the CO2 series at the start of `year`.
    fn apply_year(&mut self, basin: &mut Basin, year: i32) {
        let previous = self.applied_year;
        self.applied_year = year;
        let Some(d) = &self.landcover else { return };
        if let Some(ppm) = self.layer_co2_ppm(year)
            && let Some(lc) = basin.landcover.as_mut()
        {
            lc.co2_ppm = ppm;
        }
        if basin.landcover.is_none() {
            return;
        }
        let now = d.shares_in(year);
        let before = (previous != i32::MIN).then(|| d.shares_in(year - 1));
        if self.moisture.is_some() || self.local_climate.is_some() {
            self.reference_shares = now
                .iter()
                .map(|row| normalised(&self.without_wetland_group(basin, row.clone())))
                .collect();
        }
        for (u, row) in now.iter().enumerate() {
            let current = basin
                .landcover
                .as_ref()
                .expect("checked")
                .shares(u)
                .to_vec();
            let target: Vec<f64> = if self.player_changed[u] {
                // The player's land use stays; the history adds its year-to-year change.
                match &before {
                    Some(b) => current
                        .iter()
                        .zip(row.iter().zip(&b[u]))
                        .map(|(c, (n, o))| (c + n - o).max(0.0))
                        .collect(),
                    None => current.clone(),
                }
            } else {
                row.clone()
            };
            let target = self.with_built_offset(u, target);
            // With a wetland layer the wetland store owns the wetland area; the history's
            // wetland group is not run as land tiles as well.
            let target = self.without_wetland_group(basin, target);
            if target
                .iter()
                .zip(&current)
                .any(|(a, b)| (a - b).abs() > 1e-9)
            {
                basin.change_land_use(u, &target);
            }
        }
        if let (Some(q), Some(lc)) = (self.quality.as_mut(), basin.landcover.as_ref()) {
            q.set_land_shares(land_shares(lc, self.units));
        }
    }

    /// `target` with the built-up offset of unit `u` (`built_offset`): built-up land added from
    /// cropland and grassland in proportion (or given back to them), as far as they reach. A
    /// unit the player changed takes only the change since the last year.
    fn with_built_offset(&mut self, u: usize, mut target: Vec<f64>) -> Vec<f64> {
        let Some(&offset) = self.built_offset.get(u) else {
            return target;
        };
        if self.applied_offset.len() != self.units {
            self.applied_offset = vec![0.0; self.units];
        }
        let delta = if self.player_changed[u] {
            offset - self.applied_offset[u]
        } else {
            offset
        };
        self.applied_offset[u] = offset;
        if delta == 0.0 {
            return target;
        }
        let col = |n: &str| self.class_names.iter().position(|c| c == n);
        let (Some(b), Some(c), Some(g)) = (col("built"), col("crop"), col("grass")) else {
            return target;
        };
        let open = target[c] + target[g];
        let d = if delta > 0.0 {
            delta.min(open)
        } else {
            delta.max(-target[b])
        };
        if d == 0.0 {
            return target;
        }
        target[b] += d;
        if open > 0.0 {
            let (fc, fg) = (target[c] / open, target[g] / open);
            target[c] = (target[c] - d * fc).max(0.0);
            target[g] = (target[g] - d * fg).max(0.0);
        } else {
            target[g] -= d;
        }
        target
    }

    /// Sets the built-up offsets of the units (share of each unit's area; empty: none). They
    /// enter the land use at the start of the next year.
    pub fn set_built_offsets(&mut self, offsets: &[f64]) {
        if offsets.is_empty() && self.built_offset.is_empty() {
            return;
        }
        self.built_offset = offsets.to_vec();
    }

    /// The built-up offsets in force (share of each unit's area).
    pub fn built_offsets(&self) -> &[f64] {
        &self.built_offset
    }

    /// Built-up share of every unit in the land-cover record of `year` (the record's last year
    /// after it), `None` without a land-cover layer.
    pub fn record_built_shares(&self, year: i32) -> Option<Vec<f64>> {
        let d = self.landcover.as_ref()?;
        let b = self.class_names.iter().position(|c| c == "built")?;
        Some(d.shares_in(year).iter().map(|row| row[b]).collect())
    }

    /// Cropland and grassland share of every unit in the land-cover record of `year`: the land
    /// that new building land can take (`with_built_offset`). `None` without a land-cover layer.
    pub fn record_open_shares(&self, year: i32) -> Option<Vec<f64>> {
        let d = self.landcover.as_ref()?;
        let col = |n: &str| self.class_names.iter().position(|c| c == n);
        let (c, g) = (col("crop")?, col("grass")?);
        Some(
            d.shares_in(year)
                .iter()
                .map(|row| row[c] + row[g])
                .collect(),
        )
    }

    /// Last year of the land-cover record, `None` without one.
    pub fn record_last_year(&self) -> Option<i32> {
        Some(self.landcover.as_ref()?.history.last_year())
    }

    /// `target` with the shares of the wetland layer's land-cover group set to zero (the other
    /// classes keep their proportions) when the basin has a wetland layer.
    fn without_wetland_group(&self, basin: &Basin, mut target: Vec<f64>) -> Vec<f64> {
        let (Some(w), Some(lc)) = (&basin.wetlands, &basin.landcover) else {
            return target;
        };
        let group = w.params.landcover_group.as_str();
        if group.is_empty() {
            return target;
        }
        for (t, c) in target.iter_mut().zip(lc.classes()) {
            if c.group == group {
                *t = 0.0;
            }
        }
        target
    }

    // ----- land use and weather (roadmap item 13) ------------------------------------------

    /// Local change of every unit's weather on day `day` from the player's land-use changes: the local
    /// temperature offset of the changed units and the precipitation multiplier of the moisture-recycling
    /// feedback. `None` while nothing has changed (the forcing is then the package's, bit for bit).
    pub fn forcing_adjustment(
        &mut self,
        basin: &Basin,
        package: &Package,
        day: usize,
    ) -> Option<Vec<LocalAdjust>> {
        let lc = basin.landcover.as_ref()?;
        let feedback = self.moisture.as_ref().is_some_and(Feedback::active);
        let changed = self.player_changed.iter().any(|c| *c);
        if !feedback && !(changed && self.local_climate.is_some()) {
            return None;
        }
        let month = package.dates[day].month;
        let mut adjust = vec![LocalAdjust::default(); self.units];
        if let Some(c) = &self.local_climate {
            for (u, a) in adjust.iter_mut().enumerate() {
                if self.player_changed[u]
                    && let Some(r) = self.reference_shares.get(u)
                {
                    (a.dt_min, a.dt_max) = c.offsets(month, lc.shares(u), r);
                }
            }
        }
        if let Some(m) = self.moisture.as_ref().filter(|m| m.active()) {
            for (a, s) in adjust.iter_mut().zip(m.scales(month as usize)) {
                a.p_scale = s;
            }
        }
        Some(adjust)
    }

    /// Call after `Basin::step` of day `day` with the adjustment that was applied (`None`: none) and the
    /// forcing the basin ran: records the evapotranspiration change of the changed units for the moisture
    /// feedback and adds the day to the season's land-weather summary.
    pub fn after_basin_day(
        &mut self,
        basin: &Basin,
        package: &Package,
        forcing: &[Forcing],
        adjust: Option<&[LocalAdjust]>,
    ) {
        let units = self.units;
        let w = &mut self.land_weather;
        if w.unit_precip_mm.len() != units {
            w.unit_precip_mm = vec![0.0; units];
            w.unit_temp_k = vec![0.0; units];
        }
        w.days += 1;
        if let Some(adjust) = adjust {
            let (low, high) = self.moisture.as_ref().map_or((0.0, 0.0), |m| {
                let c = m.band.central;
                if c.abs() > 1e-12 {
                    (m.band.low / c, m.band.high / c)
                } else {
                    (0.0, 0.0)
                }
            });
            for (u, (a, f)) in adjust.iter().zip(forcing).enumerate() {
                let area_m2 = package.reaches[u].area_km2 * 1e6;
                if a.p_scale != 1.0 && a.p_scale > 0.0 {
                    let added_mm = f.precipitation * (1.0 - 1.0 / a.p_scale);
                    w.unit_precip_mm[u] += added_mm;
                    let m3 = added_mm / 1000.0 * area_m2;
                    w.d_precip_m3 += m3;
                    w.d_precip_low_m3 += low * m3;
                    w.d_precip_high_m3 += high * m3;
                }
                w.unit_temp_k[u] += 0.5 * (a.dt_min + a.dt_max);
            }
        }
        let (Some(m), Some(lc)) = (self.moisture.as_mut(), basin.landcover.as_ref()) else {
            return;
        };
        let mut d_et = vec![0.0; units];
        for (u, d) in d_et.iter_mut().enumerate() {
            if !self.player_changed[u] {
                continue;
            }
            let Some(r) = self.reference_shares.get(u) else {
                continue;
            };
            let et = lc.last_class_et(u);
            let change: f64 = lc
                .shares(u)
                .iter()
                .zip(r)
                .zip(et)
                .map(|((a, b), e)| (a - b) * e)
                .sum();
            *d = change * basin.land_fraction(u);
        }
        if m.active() || d_et.iter().any(|d| *d != 0.0) {
            m.record_day(&d_et);
            w.d_et_m3 += m
                .d_et_mm_day()
                .iter()
                .zip(&package.reaches)
                .map(|(d, r)| d / 1000.0 * r.area_km2 * 1e6)
                .sum::<f64>();
        }
    }

    /// Ends the season of the land-weather summary: the running season becomes the last one.
    pub fn finish_land_weather_season(&mut self) {
        self.last_land_weather = std::mem::take(&mut self.land_weather);
    }

    /// Weather effects of land use in the last finished season.
    pub fn last_land_weather(&self) -> &LandWeather {
        &self.last_land_weather
    }

    /// Whether the package couples land use to the weather (moisture links or local-climate offsets).
    pub fn has_land_weather(&self) -> bool {
        self.moisture.is_some() || self.local_climate.is_some()
    }

    // ----- levers of the player -----------------------------------------------------------

    /// Sets the wetland share of `unit` (share of the unit area; draining lowers it, restoring
    /// raises it) with conservation of water. Returns the water released into the river, m3.
    pub fn set_wetland_share(&mut self, basin: &mut Basin, unit: usize, share: f64) -> f64 {
        basin.set_wetland_share(unit, share)
    }

    /// Applies the neighbours' border-flow factors of the society module (once per season) to the
    /// rivers that enter the map in a unit of `own` (the player's); a river that enters it abroad
    /// crosses the border inside the map, where its flow is held back (`actions::borders`).
    pub fn set_border_factors(
        &mut self,
        basin: &mut Basin,
        factors: &[(String, f64)],
        own: impl Fn(usize) -> bool,
    ) {
        for b in [basin.boundary.as_mut(), self.boundary.as_mut()]
            .into_iter()
            .flatten()
        {
            b.apply_border_flow_factors(factors);
            for i in b.inflows.iter_mut().filter(|i| !own(i.reach)) {
                i.factor = 1.0;
            }
        }
    }

    /// Shares of the groups of one unit, `[(group, share)]` over all land classes.
    pub fn unit_groups(&self, basin: &Basin, unit: usize) -> Vec<(String, f64)> {
        let Some(lc) = basin.landcover.as_ref() else {
            return Vec::new();
        };
        let mut groups: Vec<(String, f64)> = Vec::new();
        for c in lc.classes() {
            if !groups.iter().any(|g| g.0 == c.group) {
                groups.push((c.group.clone(), lc.group_share(unit, &c.group)));
            }
        }
        groups
    }

    /// New class shares for `targets` (group, share of the unit's land): the groups named take
    /// their share (split among their classes as they are now), the others share the rest in
    /// proportion to what they have. Returns `None` if the targets sum to more than 1 or name
    /// an unknown group.
    pub fn shares_for_targets(
        &self,
        basin: &Basin,
        unit: usize,
        targets: &[(String, f64)],
    ) -> Option<Vec<f64>> {
        let lc = basin.landcover.as_ref()?;
        let sum: f64 = targets.iter().map(|t| t.1.max(0.0)).sum();
        if sum > 1.0 + 1e-9
            || targets
                .iter()
                .any(|t| !lc.classes().iter().any(|c| c.group == t.0))
        {
            return None;
        }
        let current = lc.shares(unit);
        let rest = (1.0 - sum).max(0.0);
        let others: f64 = lc
            .classes()
            .iter()
            .zip(current)
            .filter(|(c, _)| !targets.iter().any(|t| t.0 == c.group))
            .map(|(_, s)| s)
            .sum();
        let mut out = vec![0.0; current.len()];
        for (k, c) in lc.classes().iter().enumerate() {
            out[k] = match targets.iter().find(|t| t.0 == c.group) {
                Some(t) => {
                    let group_now = lc.group_share(unit, &c.group);
                    if group_now > 1e-12 {
                        t.1.max(0.0) * current[k] / group_now
                    } else {
                        // Empty group: the first class of the group takes the share.
                        let first = lc.classes().iter().position(|x| x.group == c.group);
                        if first == Some(k) { t.1.max(0.0) } else { 0.0 }
                    }
                }
                None if others > 1e-12 => rest * current[k] / others,
                None => 0.0,
            };
        }
        if others <= 1e-12 && rest > 1e-12 {
            // Nothing to take the remainder: the first class that is not a target gets it.
            if let Some(k) = lc
                .classes()
                .iter()
                .position(|c| !targets.iter().any(|t| t.0 == c.group))
            {
                out[k] += rest;
            }
        }
        Some(out)
    }

    /// Changes the land use of `unit` to `shares` (one per land class) with conservation of
    /// every store; the history of later years then acts as a trend. Returns the water released
    /// into the river, m3.
    pub fn change_land_use(&mut self, basin: &mut Basin, unit: usize, shares: &[f64]) -> f64 {
        self.player_changed[unit] = true;
        if let Some(lc) = basin.landcover.as_mut()
            && let Some(s) = lc.step_all.get_mut(unit)
        {
            *s = true;
        }
        let m3 = basin.change_land_use(unit, shares);
        if let (Some(q), Some(lc)) = (self.quality.as_mut(), basin.landcover.as_ref()) {
            q.set_land_shares(land_shares(lc, self.units));
        }
        m3
    }

    /// Whether the player changed the land use of a unit.
    pub fn player_changed(&self, unit: usize) -> bool {
        self.player_changed.get(unit).copied().unwrap_or(false)
    }

    /// Observed bare-ice albedo of the glacier of `unit` in `year` (the latest observed value
    /// after the last satellite year): area-weighted over the unit's outlines, each outline's
    /// own series or the catchment series. `None` without the albedo table or ice.
    pub fn glacier_albedo(&self, basin: &Basin, unit: usize, year: i32) -> Option<f64> {
        let series = self.ice_albedo.as_ref()?;
        let layer = basin.glaciers.as_ref()?;
        let g = layer.glaciers.get(unit)?.as_ref()?;
        let (mut sum, mut area) = (0.0, 0.0);
        for b in g.bands.iter().filter(|b| b.area_km2 > 0.0) {
            let id = layer
                .outline_ids
                .get(b.outline as usize)
                .cloned()
                .unwrap_or_default();
            if let Some(a) = series.value(&id, year) {
                sum += a * b.area_km2;
                area += b.area_km2;
            }
        }
        (area > 0.0).then(|| sum / area)
    }

    /// Whether the package has the observed bare-ice albedo table.
    pub fn has_glacier_albedo(&self) -> bool {
        self.ice_albedo.is_some()
    }

    /// Glacier summary: `(unit, area km2, ice volume km3)` of every unit with ice.
    pub fn glacier_units(&self, basin: &Basin) -> Vec<(usize, f64, f64)> {
        basin.glaciers.as_ref().map_or(Vec::new(), |g| {
            g.glaciers
                .iter()
                .enumerate()
                .filter_map(|(u, x)| x.as_ref().map(|x| (u, x.area_km2(), x.ice_volume_km3())))
                .collect()
        })
    }
}

/// `[crop, grass, other]` shares of the units' area from the land-cover layer (the part of the
/// unit that is not open water or ice).
pub fn land_shares(lc: &LandCover, units: usize) -> Vec<[f64; 3]> {
    (0..units)
        .map(|u| {
            let crop = lc.group_share(u, "crop");
            let grass = lc.group_share(u, "grass");
            [crop, grass, (1.0 - crop - grass).max(0.0)]
        })
        .collect()
}

/// `name = value` lines of a parameter file.
/// Glacier weather of unit `u` from the package values of the day starting at index `start` of
/// `Package::forcing` ([`glacier_layer::unit_weather`]).
fn unit_weather_of(
    package: &Package,
    start: usize,
    u: usize,
) -> upstream_sim::climate::DailyWeather {
    let k = start + u * crate::package::VARIABLES;
    let v = |i: usize| f64::from(package.forcing[k + i]);
    glacier_layer::unit_weather([v(0), v(1), v(2), v(3), v(4), v(5)], package.elevation_m[u])
}

fn params_map(text: &str) -> BTreeMap<String, f64> {
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            Some((k.trim().to_string(), v.trim().parse().ok()?))
        })
        .collect()
}

/// Shares normalised to sum 1 (negative values as zero); all zero stays all zero.
fn normalised(v: &[f64]) -> Vec<f64> {
    let total: f64 = v.iter().map(|x| x.max(0.0)).sum();
    if total > 0.0 {
        v.iter().map(|x| x.max(0.0) / total).collect()
    } else {
        v.to_vec()
    }
}

upstream_sim::snapshot! { Irrigation {
    saved {
        system: IrrigationSystem,
        irrigated_ha: f64,
        demand: Vec<f64>,
        claim: usize,
        #[serde(default)] limits: Option<LevelRule>,
        #[serde(default)] limits_law: f64,
        #[serde(default)] own: Vec<bool>,
        #[serde(default)] quota: Option<f64>,
        #[serde(default)] drawn_m3: Vec<f64>,
        #[serde(default)] drawn_year: i32,
        #[serde(default)] permit_binds: bool,
    }
    fixed { history, irrigable_ha, well_share, permit_mm }
    runtime { head_log, asked_share }
} }

upstream_sim::snapshot! { Landscape {
    saved {
        co2_override: Option<Vec<(i32, f64)>>,
        co2_rise: Option<Vec<(i32, f64)>>,
        schedule: Option<WaterbodySchedule>,
        peat_history: Vec<(f64, Vec<f64>)>,
        sediment_history: Vec<SedimentRecord>,
        last_nodes: Vec<upstream_sim::quality::supply::NodeSeason>,
        prev_nodes: Vec<upstream_sim::quality::supply::NodeSeason>,
        player_changed: Vec<bool>,
        #[serde(default)] built_offset: Vec<f64>,
        #[serde(default)] applied_offset: Vec<f64>,
        reference_shares: Vec<Vec<f64>>,
        land_weather: LandWeather,
        last_land_weather: LandWeather,
        applied_year: i32,
        placed_m3: f64,
        added_m3: f64,
    }
    nested {
        boundary: Option<BoundaryInflows>,
        quality: Option<SupplyQuality>,
        irrigation: Option<Irrigation>,
        moisture: Option<Feedback>,
    }
    fixed {
        landcover,
        wetlands,
        wetland_potential,
        wetland_peat,
        glaciers,
        ice_albedo,
        sediment,
        local_climate,
        first_year,
        units,
        class_names,
        components,
    }
} }

/// Water the farms of every unit may still draw this year under a permit of `permit_mm` over their irrigated land,
/// m3; `None` in units the law does not reach (`own`; an empty list: it reaches all).
fn permit_left(
    permit_mm: f64,
    area_ha: &[f64],
    drawn_m3: &[f64],
    own: &[bool],
) -> Vec<Option<f64>> {
    (area_ha.iter().zip(drawn_m3).enumerate())
        .map(|(u, (ha, drawn))| {
            let reached = own.get(u).copied().unwrap_or(true);
            reached.then(|| (permit_mm * 10.0 * ha - drawn).max(0.0))
        })
        .collect()
}

#[cfg(test)]
mod quota_tests {
    use super::permit_left;

    #[test]
    fn a_quota_cuts_the_yearly_volume_of_the_permits() {
        // 100 mm over 2 ha are 2000 m3 a year; what was drawn counts, a unit abroad has no permit.
        let left = permit_left(
            100.0,
            &[2.0, 2.0, 2.0],
            &[500.0, 3000.0, 0.0],
            &[true, true, false],
        );
        assert_eq!(left, [Some(1500.0), Some(0.0), None]);
        assert_eq!(permit_left(100.0, &[2.0], &[0.0], &[]), [Some(2000.0)]);
    }
}
