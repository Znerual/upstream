//! Water use in the game: the per-unit demand table, the water system attached to the basin
//! and the supply report ("why" panel) of a season.
//!
//! The demand table is the output of `upstream-cli demand` (`demand-<year>.csv`, one row per
//! unit, m3/day by sector); the export binary copies the files into the game package
//! (`demand/`). Between two available years the demand is interpolated linearly, outside the
//! range the nearest year holds (the campaign starts in 1950, the table in 1951).
//!
//! [`WaterModel`] builds one demand [`Node`] per unit, supplied from the unit's karst springs
//! (if any), its reservoir (if built), its aquifer cell and its river reach, in that order of
//! preference (the CLI's `water_system_from_demand` without the reservoir). The fields of a unit have
//! wells of their own beside those of the town: a second source on the same aquifer cell, open to
//! the agriculture claim only. They share the water of the cell with the town's wells, not the
//! pumps (`upstream_sim::water_use::shared_cell`), and take from no spring. Wastewater returns
//! to the unit's reach. Capacities of the sources are infrastructure: at the start the intake
//! and the wells hold a multiple of the demand of the start year (`regions/common/actions.toml`),
//! and finished projects add to them ([`Infrastructure`]).
//!
//! A pipeline from unit A to unit B is a supply link of B's node to the river source of A
//! with the pipe capacity as the link limit: the water is taken from A's reach, so the water
//! balance of the basin stays closed (nothing is created at B).

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use upstream_sim::{
    basin::Basin,
    lakes::{Bathymetry, ReleasePolicy, Reservoir, ReservoirParams, RuleCurve, Waterbody},
    water_use::allocate::{
        Allocation, ClaimResult, Law, Link, Node, NodeDemand, OWN_SUPPLY, Sector, ShortageReason,
        Source, SourceKind,
    },
    water_use::small_supply::{SmallSupplies, SmallUnit},
};

use crate::calendar::Season;
use crate::package::Table;

/// Claims of one node in order: household public, household self-supplied, services and
/// public industry, public agriculture, self-supplied industry, livestock.
pub const CLAIMS_PER_NODE: usize = 6;

/// Large number for "no limit", m3/day.
const BIG: f64 = 1.0e9;

// ---------------------------------------------------------------------------------------------
// Parameters (regions/common/actions.toml)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize)]
pub struct WaterParams {
    pub baseline_well_factor: f64,
    pub baseline_spring_factor: f64,
    pub baseline_river_factor: f64,
    pub baseline_intake_min_m3d: f64,
    pub permit_headroom: f64,
    pub aquifer_daily_fraction: f64,
    pub seniority: BTreeMap<String, u32>,
    pub max_well_m3d_per_km2: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ReservoirRules {
    pub mean_depth_m: f64,
    pub area_volume_exponent: f64,
    pub dead_storage_fraction: f64,
    pub max_fill_years: f64,
    pub max_area_share: f64,
    pub min_capacity_m3: f64,
    pub max_capacity_m3: f64,
    pub min_release_fraction: f64,
    pub max_release_factor: f64,
    pub rule_curve_monthly: [f64; 12],
    pub flood_release_days: f64,
    pub hedging_exponent: f64,
    pub sedimentation_per_year: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GroundwaterRules {
    pub usable_reserve_fraction: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PipelineRules {
    pub detour_factor: f64,
    pub max_flow_share: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TreatmentRules {
    pub basic_ratio: f64,
    pub advanced_ratio: f64,
    pub untreated_safe_share: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ResearchRules {
    pub meur_per_cost_unit: f64,
}

/// Flood statistics of the units (`actions/costs.rs`).
#[derive(Clone, Debug, Deserialize)]
pub struct FloodStatRules {
    /// Exponent b of the index-flood transfer `Q ~ A^b` from the gauge to a unit.
    pub area_exponent: f64,
    /// Fewest years of gauge record for a fit, and fewest observed days of a counted year.
    pub min_record_years: usize,
    pub min_days_per_year: usize,
    /// Calendar years of the record run with the hydrology alone for the statistics.
    pub record_years: usize,
    /// Smallest mean annual maximum (m3/s) of a unit that counts as a river with a flood zone;
    /// brooks and dry valleys below it have no flood statistics (a fit to flows of 1e-3 m3/s
    /// makes every rain event a flood of record).
    pub min_flood_m3s: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PreviewRules {
    pub members: usize,
    pub seasons: usize,
    pub seed: u64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DayZeroRules {
    pub show_below_days: f64,
    /// Units with less than this share of the largest unit's population count as rural.
    #[serde(default = "default_rural_ratio")]
    pub rural_population_ratio: f64,
}

fn default_rural_ratio() -> f64 {
    0.25
}

/// The parameter table of the actions.
#[derive(Clone, Debug, Deserialize)]
pub struct ActionParams {
    pub water: WaterParams,
    pub reservoir: ReservoirRules,
    pub groundwater: GroundwaterRules,
    pub pipeline: PipelineRules,
    pub treatment: TreatmentRules,
    pub stations: BTreeMap<String, toml::Value>,
    pub research: ResearchRules,
    pub preview: PreviewRules,
    pub day_zero: DayZeroRules,
    pub flood: FloodStatRules,
    pub hydropower: HydropowerRules,
    pub ecology: EcologyRules,
}

/// Approval response to the ecological status (`[ecology]` of `actions.toml`).
#[derive(Clone, Debug, Deserialize)]
pub struct EcologyRules {
    /// Target approval points per percentage point of the river length in good or better
    /// status gained since the first scored year (group, points).
    pub approval_per_point: Vec<(String, f64)>,
}

/// Placement limits of hydropower orders (`[hydropower]` of `actions.toml`).
#[derive(Clone, Debug, Deserialize)]
pub struct HydropowerRules {
    pub min_mw: f64,
    pub max_mw: f64,
    pub min_mean_flow_m3s: f64,
    pub max_head_m: f64,
    pub max_plants_per_unit: usize,
    pub max_upgrade_share: f64,
    pub min_pumped_mw: f64,
    pub max_pumped_mw: f64,
    pub pumped_min_elevation_m: f64,
    /// Target approval points per 100 MW the player built (standing shock; positive helps).
    pub approval_per_100mw: Vec<(String, f64)>,
}

impl ActionParams {
    pub fn from_toml(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("actions.toml: {e}"))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Self::from_toml(&text)
    }

    /// Cost factor of a station type against one `monitoring` unit.
    pub fn station_cost_factor(&self, type_id: &str) -> Option<f64> {
        self.stations
            .get(type_id)
            .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
    }

    pub fn seniority_of(&self, sector: Sector) -> u32 {
        let key = match sector {
            Sector::Household => "household",
            Sector::Livestock => "livestock",
            Sector::Industry => "industry",
            Sector::Energy => "energy",
            Sector::Agriculture => "agriculture",
        };
        self.water.seniority.get(key).copied().unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------------------------
// Demand table
// ---------------------------------------------------------------------------------------------

/// Demand of one unit, m3/day, as written by `upstream-cli demand`.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DemandRow {
    pub population: f64,
    pub connected_population: f64,
    pub household_public: f64,
    pub household_peak: f64,
    pub household_self: f64,
    pub service: f64,
    pub industry_public: f64,
    pub agriculture_public: f64,
    pub industry_self: f64,
    pub livestock: f64,
    pub network_loss: f64,
    pub household_consumptive: f64,
}

const COLUMNS: [&str; 12] = [
    "population",
    "connected_population",
    "household_public_m3d",
    "household_peak_m3d",
    "household_self_supply_m3d",
    "service_m3d",
    "industry_public_m3d",
    "agriculture_public_m3d",
    "industry_self_supplied_m3d",
    "livestock_m3d",
    "network_loss_m3d",
    "household_consumptive_fraction",
];

impl DemandRow {
    fn from_values(v: [f64; 12]) -> Self {
        Self {
            population: v[0],
            connected_population: v[1],
            household_public: v[2],
            household_peak: v[3],
            household_self: v[4],
            service: v[5],
            industry_public: v[6],
            agriculture_public: v[7],
            industry_self: v[8],
            livestock: v[9],
            network_loss: v[10],
            household_consumptive: v[11],
        }
    }

    fn values(&self) -> [f64; 12] {
        [
            self.population,
            self.connected_population,
            self.household_public,
            self.household_peak,
            self.household_self,
            self.service,
            self.industry_public,
            self.agriculture_public,
            self.industry_self,
            self.livestock,
            self.network_loss,
            self.household_consumptive,
        ]
    }

    /// Share of the people connected to the public supply, 0 to 1.
    pub fn connected_share(&self) -> f64 {
        if self.population > 0.0 {
            (self.connected_population / self.population).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The row with `share` of the people connected to the public supply: household water
    /// moves between the public network and self-supply in proportion, so the household demand
    /// stays the same (the connection programme of the grants, `upstream_game::mandatory`).
    pub fn with_connection_share(&self, share: f64) -> Self {
        let mut r = *self;
        let old = self.connected_share();
        let share = share.clamp(0.0, 1.0);
        r.connected_population = share * self.population;
        if old > 0.0 && self.household_public > 0.0 {
            let moved = (self.household_public * (share / old - 1.0))
                .clamp(-self.household_public, self.household_self);
            let f = (self.household_public + moved) / self.household_public;
            r.household_public = self.household_public + moved;
            r.household_self = self.household_self - moved;
            r.household_peak = self.household_peak * f;
        }
        r
    }

    /// The row with all water demands multiplied by `factor` (people unchanged).
    pub fn with_demand_scaled(&self, factor: f64) -> Self {
        let mut v = self.values();
        for x in &mut v[2..11] {
            *x *= factor;
        }
        Self::from_values(v)
    }

    /// The row with `factor` times the people: the people, the connected people and every demand
    /// that the demand table derives from them (households, services, public industry and
    /// farms, network loss); self-supplied industry and livestock stay.
    pub fn with_people_scaled(&self, factor: f64) -> Self {
        if factor == 1.0 {
            return *self;
        }
        let mut v = self.values();
        for (k, x) in v.iter_mut().enumerate() {
            if !matches!(k, 8 | 9 | 11) {
                *x *= factor;
            }
        }
        Self::from_values(v)
    }

    /// Public demand plus network loss, m3/day.
    pub fn public_withdrawal(&self) -> f64 {
        self.household_public
            + self.service
            + self.industry_public
            + self.agriculture_public
            + self.network_loss
    }

    /// Total demand of the unit at the point of use, m3/day.
    pub fn total(&self) -> f64 {
        self.household_public
            + self.household_self
            + self.service
            + self.industry_public
            + self.agriculture_public
            + self.industry_self
            + self.livestock
    }
}

/// Demand rows of the available years.
#[derive(Clone, Debug, Default)]
pub struct DemandTable {
    years: Vec<i32>,
    rows: Vec<Vec<DemandRow>>,
    units: usize,
    /// People factor of every unit after the last year (`crate::population_path`): row `k` is
    /// the year `last + k`, the first row all ones; `None`: the last year holds.
    people_path: Option<Vec<Vec<f64>>>,
}

impl DemandTable {
    /// Builds a table from `(year, rows per unit)`.
    pub fn from_years(mut years: Vec<(i32, Vec<DemandRow>)>) -> Result<Self, String> {
        if years.is_empty() {
            return Err("no demand years".into());
        }
        years.sort_by_key(|y| y.0);
        let units = years[0].1.len();
        if years.iter().any(|y| y.1.len() != units) {
            return Err("demand years differ in the number of units".into());
        }
        Ok(Self {
            years: years.iter().map(|y| y.0).collect(),
            rows: years.into_iter().map(|y| y.1).collect(),
            units,
            people_path: None,
        })
    }

    /// Sets the people factors after the last year (`factors[k][unit]` for the year `last + k`;
    /// linear in between, the last row held). Rows of the wrong length are refused.
    pub fn set_people_path(&mut self, factors: Vec<Vec<f64>>) -> Result<(), String> {
        if factors.iter().any(|r| r.len() != self.units) {
            return Err("population path: one factor per unit".into());
        }
        self.people_path = (!factors.is_empty()).then_some(factors);
        Ok(())
    }

    /// The people factors after the last year, if any.
    pub fn people_path(&self) -> Option<&[Vec<f64>]> {
        self.people_path.as_deref()
    }

    /// The last year's rows with the people of the path at `year` (after the last year).
    fn after_last(&self, year: f64) -> Vec<DemandRow> {
        let last = self.rows[self.rows.len() - 1].clone();
        let Some(path) = &self.people_path else {
            return last;
        };
        let k = (year - f64::from(self.years[self.years.len() - 1]))
            .clamp(0.0, (path.len() - 1) as f64);
        let (i, w) = (k.floor() as usize, k - k.floor());
        let next = &path[(i + 1).min(path.len() - 1)];
        last.iter()
            .enumerate()
            .map(|(u, r)| r.with_people_scaled(path[i][u] + w * (next[u] - path[i][u])))
            .collect()
    }

    /// Parses one `demand-<year>.csv` for `units` units; units missing from the file get zero
    /// demand.
    pub fn parse_year(text: &str, units: usize) -> Result<Vec<DemandRow>, String> {
        let table = Table::parse(text, "demand table")?;
        let unit_col = table.column("unit")?;
        let mut rows = vec![DemandRow::default(); units];
        for r in 0..table.len() {
            let u: usize = table
                .cell(r, unit_col)
                .parse()
                .map_err(|e| format!("demand table row {}: unit: {e}", r + 2))?;
            if u >= units {
                return Err(format!("demand table: unit {u} outside the network"));
            }
            let mut v = [0.0; 12];
            for (k, name) in COLUMNS.iter().enumerate() {
                v[k] = table.number(r, name)?;
            }
            rows[u] = DemandRow::from_values(v);
        }
        Ok(rows)
    }

    /// Loads every `demand-<year>.csv` of `dir`.
    pub fn load(dir: &Path, units: usize) -> Result<Self, String> {
        let mut years = Vec::new();
        let entries =
            std::fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(year) = name
                .strip_prefix("demand-")
                .and_then(|s| s.strip_suffix(".csv"))
                .and_then(|s| s.parse::<i32>().ok())
            else {
                continue;
            };
            let text = std::fs::read_to_string(entry.path())
                .map_err(|e| format!("cannot read {name}: {e}"))?;
            years.push((
                year,
                Self::parse_year(&text, units).map_err(|e| format!("{name}: {e}"))?,
            ));
        }
        Self::from_years(years)
    }

    pub fn units(&self) -> usize {
        self.units
    }

    pub fn years(&self) -> &[i32] {
        &self.years
    }

    /// Demand of every unit in `year` (fractional years allowed): linear interpolation between
    /// the two neighbouring years, the nearest year outside the range.
    pub fn at(&self, year: f64) -> Vec<DemandRow> {
        let n = self.years.len();
        if year <= f64::from(self.years[0]) {
            return self.rows[0].clone();
        }
        if year >= f64::from(self.years[n - 1]) {
            return self.after_last(year);
        }
        let k = self
            .years
            .iter()
            .position(|&y| f64::from(y) > year)
            .expect("inside the range");
        let (y0, y1) = (f64::from(self.years[k - 1]), f64::from(self.years[k]));
        let t = (year - y0) / (y1 - y0);
        self.rows[k - 1]
            .iter()
            .zip(&self.rows[k])
            .map(|(a, b)| {
                let (va, vb) = (a.values(), b.values());
                let mut v = [0.0; 12];
                for i in 0..12 {
                    v[i] = va[i] + t * (vb[i] - va[i]);
                }
                DemandRow::from_values(v)
            })
            .collect()
    }
}

/// Consumptive fractions of the non-household sectors from the region's water-use table
/// (`regions/<region>/water_use.toml`): `(commercial, livestock)`.
pub fn consumptive_fractions(water_use_toml: &str) -> Result<(f64, f64), String> {
    let table: toml::Value =
        toml::from_str(water_use_toml).map_err(|e| format!("water_use.toml: {e}"))?;
    let get = |section: &str, default: f64| {
        table
            .get(section)
            .and_then(|t| t.get("consumptive_fraction"))
            .and_then(|t| t.get("value"))
            .and_then(toml::Value::as_float)
            .unwrap_or(default)
    };
    Ok((get("commercial", 0.1), get("livestock", 1.0)))
}

/// Copies the demand tables of a catchment (`<catchment>/population/units-<n>/demand-<year>.csv`,
/// written by `upstream-cli demand`) and the region's water-use table into the game package:
/// `<out>/demand/` and `<out>/water_use.toml`. Every table is parsed first. Returns the years.
pub fn export_demand(
    catchment: &Path,
    units_n: u32,
    water_use: &Path,
    out: &Path,
) -> Result<Vec<i32>, String> {
    let units_text = crate::package_manifest::read_to_string(
        catchment.join(format!("units-{units_n}/units.csv")),
    )
    .map_err(|e| format!("cannot read units.csv: {e}"))?;
    let units = Table::parse(&units_text, "units.csv")?.len();
    let dir = catchment.join(format!("population/units-{units_n}"));
    let target = out.join("demand");
    std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    let mut years = Vec::new();
    for entry in std::fs::read_dir(&dir)
        .map_err(|e| format!("cannot read {}: {e}", dir.display()))?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(year) = name
            .strip_prefix("demand-")
            .and_then(|s| s.strip_suffix(".csv"))
            .and_then(|s| s.parse::<i32>().ok())
        else {
            continue;
        };
        let text = crate::package_manifest::read_to_string(entry.path())
            .map_err(|e| format!("{name}: {e}"))?;
        DemandTable::parse_year(&text, units).map_err(|e| format!("{name}: {e}"))?;
        crate::package_manifest::write(target.join(&name), text).map_err(|e| e.to_string())?;
        years.push(year);
    }
    if years.is_empty() {
        return Err(format!("no demand-<year>.csv in {}", dir.display()));
    }
    // The people by municipality of the last year: the weights of the population path.
    let last = years.iter().max().copied().unwrap_or_default();
    let zones = dir.join(format!("{}-{last}.csv", crate::population_path::UNIT_ZONES));
    if zones.exists() {
        let text = crate::package_manifest::read_to_string(&zones)
            .map_err(|e| format!("{}: {e}", zones.display()))?;
        crate::population_path::parse_unit_zones(&text)?;
        crate::package_manifest::write(
            target.join(format!("{}-{last}.csv", crate::population_path::UNIT_ZONES)),
            text,
        )
        .map_err(|e| e.to_string())?;
    } else {
        crate::package_manifest::note_absent(&zones);
    }
    // Works with their own water (`pipeline/works_water.py`).
    let works = catchment.join("works").join(crate::works_water::FILE);
    if works.exists() {
        let text = crate::package_manifest::read_to_string(&works)
            .map_err(|e| format!("{}: {e}", works.display()))?;
        crate::works_water::WorksTable::parse(&text, units)?;
        crate::package_manifest::write(target.join(crate::works_water::FILE), text)
            .map_err(|e| e.to_string())?;
    } else {
        crate::package_manifest::note_absent(&works);
    }
    let text = crate::package_manifest::read_to_string(water_use)
        .map_err(|e| format!("cannot read {}: {e}", water_use.display()))?;
    consumptive_fractions(&text)?;
    crate::package_manifest::write(out.join("water_use.toml"), text).map_err(|e| e.to_string())?;
    export_transfers(catchment, units, out)?;
    export_small(catchment, out)?;
    years.sort_unstable();
    Ok(years)
}

/// Source kind at the start of an existing supply line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TransferSource {
    /// The karst springs of the source unit (the unit's aquifer where it has no karst).
    Spring,
    /// The wells of the source unit.
    Aquifer,
    /// The river intake of the source unit.
    River,
}

/// A supply line that existed or was built in the historic record (`supply/transfers.csv` of a
/// package, from the region table `regions/<region>/supply.toml` placed on the units by
/// `pipeline/build_country.py`, step `supply`): from its year on, the source of `from` gets
/// `capacity_m3d` more capacity and every unit of `to` a link to it of that size. The units of
/// `to` share the line's capacity (the source capacity bounds their sum).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Transfer {
    pub id: String,
    pub name: String,
    pub year: i32,
    pub source: TransferSource,
    pub from: usize,
    pub to: Vec<usize>,
    pub capacity_m3d: f64,
}

impl Transfer {
    /// Parses `id,name,year,source,from_unit,to_units,capacity_m3d` (`to_units` separated by `;`).
    pub fn parse_table(text: &str, units: usize) -> Result<Vec<Self>, String> {
        let t = Table::parse(text, "transfers.csv")?;
        let col = |k: &str| t.column(k);
        let (ci, cn, cy, cs, cf, ct, cc) = (
            col("id")?,
            col("name")?,
            col("year")?,
            col("source")?,
            col("from_unit")?,
            col("to_units")?,
            col("capacity_m3d")?,
        );
        let unit = |v: &str| -> Result<usize, String> {
            let u: usize = v
                .trim()
                .parse()
                .map_err(|_| format!("transfers.csv: bad unit {v:?}"))?;
            if u >= units {
                return Err(format!("transfers.csv: unit {u} does not exist"));
            }
            Ok(u)
        };
        (0..t.len())
            .map(|k| {
                let source = match t.cell(k, cs) {
                    "spring" => TransferSource::Spring,
                    "aquifer" => TransferSource::Aquifer,
                    "river" => TransferSource::River,
                    other => return Err(format!("transfers.csv: unknown source {other:?}")),
                };
                let capacity_m3d: f64 = t
                    .cell(k, cc)
                    .parse()
                    .map_err(|_| "transfers.csv: bad capacity")?;
                Ok(Self {
                    id: t.cell(k, ci).to_string(),
                    name: t.cell(k, cn).to_string(),
                    year: t
                        .cell(k, cy)
                        .parse()
                        .map_err(|_| "transfers.csv: bad year")?,
                    source,
                    from: unit(t.cell(k, cf))?,
                    to: t
                        .cell(k, ct)
                        .split(';')
                        .filter(|s| !s.trim().is_empty())
                        .map(unit)
                        .collect::<Result<_, _>>()?,
                    capacity_m3d: capacity_m3d.max(0.0),
                })
            })
            .collect()
    }
}

/// Capacity of the farms' own wells, mm per day over the irrigated area (`[supply.municipal_works]
/// farm_wells_mm_day` of the water-use table; default 0).
pub fn farm_wells_mm_day(water_use_toml: &str) -> f64 {
    toml::from_str::<toml::Value>(water_use_toml)
        .ok()
        .and_then(|v| {
            let w = v
                .get("supply")?
                .get("municipal_works")?
                .get("farm_wells_mm_day")?;
            w.as_float().or_else(|| w.as_integer().map(|i| i as f64))
        })
        .unwrap_or(0.0)
        .max(0.0)
}

/// Whether the municipal works follow the demand (`[supply.municipal_works] follow_demand` of the
/// water-use table; default false).
pub fn municipal_works_follow_demand(water_use_toml: &str) -> bool {
    toml::from_str::<toml::Value>(water_use_toml)
        .ok()
        .and_then(|v| {
            v.get("supply")?
                .get("municipal_works")?
                .get("follow_demand")?
                .as_bool()
        })
        .unwrap_or(false)
}

/// Copies `<catchment>/supply/transfers.csv` into `<out>/supply/` when the catchment has it (parsed
/// first); returns whether it did.
pub fn export_transfers(catchment: &Path, units: usize, out: &Path) -> Result<bool, String> {
    let path = catchment.join("supply/transfers.csv");
    crate::package_manifest::note_absent(&path);
    if !path.exists() {
        return Ok(false);
    }
    let text = crate::package_manifest::read_to_string(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Transfer::parse_table(&text, units)?;
    std::fs::create_dir_all(out.join("supply")).map_err(|e| e.to_string())?;
    crate::package_manifest::write(out.join("supply/transfers.csv"), text)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Copies `<catchment>/supply/small_supplies.csv` into `<out>/supply/` when the catchment has it.
fn export_small(catchment: &Path, out: &Path) -> Result<(), String> {
    let path = catchment.join("supply").join(crate::small_supply::SHARES);
    crate::package_manifest::note_absent(&path);
    if !path.exists() {
        return Ok(());
    }
    let text = crate::package_manifest::read_to_string(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = out.join("supply");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    crate::package_manifest::write(dir.join(crate::small_supply::SHARES), text)
        .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------------------------
// Infrastructure and the water model
// ---------------------------------------------------------------------------------------------

/// A pipeline that works.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PipelineAsset {
    pub uid: u32,
    pub from: usize,
    pub to: usize,
    pub capacity_m3d: f64,
}

/// A reservoir that works.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ReservoirAsset {
    pub uid: u32,
    pub unit: usize,
    pub capacity_m3: f64,
}

/// What the finished projects give, derived from the society state each season
/// (condition included).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Infrastructure {
    /// Well capacity added to the baseline, m3/day per unit.
    pub wells_m3d: Vec<f64>,
    /// Treatment plant capacity, m3/day per unit.
    pub treatment_m3d: Vec<f64>,
    pub pipelines: Vec<PipelineAsset>,
    pub reservoirs: Vec<ReservoirAsset>,
    /// Managed-recharge works per unit (`actions/recharge.rs`).
    pub recharge: Vec<upstream_sim::managed_recharge::RechargeSite>,
    /// Desalination capacity, m3/day per unit (`actions/desalination.rs`).
    pub desalination_m3d: Vec<f64>,
}

impl Infrastructure {
    pub fn empty(units: usize) -> Self {
        Self {
            wells_m3d: vec![0.0; units],
            treatment_m3d: vec![0.0; units],
            recharge: vec![upstream_sim::managed_recharge::RechargeSite::default(); units],
            desalination_m3d: vec![0.0; units],
            ..Self::default()
        }
    }
}

/// Treatment level of a unit, from the plant capacity against the public demand.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum TreatmentLevel {
    None,
    Basic,
    Advanced,
}

impl TreatmentLevel {
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Basic => "basic",
            Self::Advanced => "advanced",
        }
    }

    pub fn of(capacity_m3d: f64, public_withdrawal_m3d: f64, rules: &TreatmentRules) -> Self {
        let ratio = if public_withdrawal_m3d > 0.0 {
            capacity_m3d / public_withdrawal_m3d
        } else if capacity_m3d > 0.0 {
            f64::INFINITY
        } else {
            0.0
        };
        if ratio >= rules.advanced_ratio {
            Self::Advanced
        } else if ratio >= rules.basic_ratio {
            Self::Basic
        } else {
            Self::None
        }
    }
}

/// What a season needs from the society inputs: demand rows, season, the policy demand
/// multiplier by sector (`Sector as usize`), the permit scale of the pumping quota and the law.
pub struct SeasonSetup<'a> {
    pub rows: &'a [DemandRow],
    pub season: Season,
    pub multipliers: [f64; 5],
    pub permit_scale: f64,
    pub law: Law,
}

impl<'a> SeasonSetup<'a> {
    pub fn new(
        rows: &'a [DemandRow],
        season: Season,
        inputs: &upstream_game::policy::SimInputs,
    ) -> Self {
        Self {
            rows,
            season,
            multipliers: inputs.demand_multiplier,
            permit_scale: inputs.permit_scale,
            law: inputs.law.clone(),
        }
    }
}

/// Index maps of the water system built for a basin, and the baselines.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WaterModel {
    pub spring_source: Vec<Option<usize>>,
    pub aquifer_source: Vec<usize>,
    pub river_source: Vec<usize>,
    pub reservoir_source: Vec<Option<usize>>,
    /// Capacity of the existing wells of each unit at the start, m3/day.
    pub baseline_well_m3d: Vec<f64>,
    /// Capacity that [`WaterModel::follow_demand`] has added to the town's wells, spring catchment and river
    /// intake of every unit since the start, m3/day (the stock of the start year is not in it).
    pub works_grown_m3d: Vec<f64>,
    /// Town part of the wells of every unit, m3/day (`baseline_well_m3d` without the farm wells).
    town_well_m3d: Vec<f64>,
    /// Permit of each claim at the start, m3/day (node-major, [`CLAIMS_PER_NODE`] per node).
    pub baseline_permit_m3d: Vec<f64>,
    pub commercial_consumptive: f64,
    pub livestock_consumptive: f64,
    /// Reservoirs this model placed (units).
    pub built_reservoirs: Vec<usize>,
    /// Pipeline end points, to label sources.
    pub pipelines: Vec<PipelineAsset>,
    /// Supply lines of the historic record (see [`Transfer`]) and the source each one draws on.
    pub transfers: Vec<(Transfer, usize)>,
    /// Calendar year of the coming season (decides which transfers exist).
    pub year: i32,
    /// Capacity of the spring and river sources that transfers draw on, without the transfers.
    transfer_base: Vec<(usize, f64)>,
    /// Units with a desalination plant and its source (kept at capacity 0 when the plant is gone).
    #[serde(default)]
    desalination_source: Vec<(usize, usize)>,
    /// Source of the farms' own wells of every unit (`None` before the unit has any; empty in a
    /// save from before they were a source of their own).
    #[serde(default)]
    farm_source: Vec<Option<usize>>,
    /// Capacity of the farms' own wells, m3/day: it follows the irrigated area up and never down.
    #[serde(default)]
    farm_well_m3d: Vec<f64>,
    /// Capacity of the town's wells, spring catchment and river intake over the demand of the unit, as the
    /// game began ([`WaterParams`]); a save from before it was kept has the factors of that time.
    #[serde(default = "old_intake_factors")]
    intake_factors: [f64; 3],
    /// Source of the small supplies of every unit ([`WaterModel::add_small`]; empty without them).
    #[serde(default)]
    small_source: Vec<Option<usize>>,
}

/// Wells, springs and river intakes over the demand in the games saved before [`WaterModel`] kept the factors.
fn old_intake_factors() -> [f64; 3] {
    [0.8, 1.2, 0.5]
}

/// Bit of the farms in [`Node::link_sectors`], and the bits of all others.
pub(crate) const FARMS: u8 = 1 << Sector::Agriculture as u8;
const EVERYONE: u8 = 0xFF;

/// Yield index with which the store of the small supplies starts at least, half of it, mm a day.
const START_MM: f64 = 0.25;

fn big_source(kind: SourceKind, capacity: f64) -> Source {
    Source {
        kind,
        available_m3d: 0.0,
        capacity_m3d: capacity,
        reserved_m3d: 0.0,
        mean_flow_m3d: 0.0,
    }
}

impl WaterModel {
    /// Builds the water system for `units` units from the demand of the start year. Returns
    /// the model and the system to attach to the basin.
    pub fn build(
        start: &[DemandRow],
        karst_share: &[f64],
        params: &ActionParams,
        consumptive: (f64, f64),
    ) -> (Self, upstream_sim::basin::WaterSystem) {
        let units = start.len();
        let mut sources = Vec::new();
        let mut nodes = Vec::new();
        let mut m = Self {
            spring_source: vec![None; units],
            aquifer_source: vec![0; units],
            river_source: vec![0; units],
            reservoir_source: vec![None; units],
            baseline_well_m3d: vec![0.0; units],
            works_grown_m3d: vec![0.0; units],
            town_well_m3d: vec![0.0; units],
            baseline_permit_m3d: Vec::new(),
            commercial_consumptive: consumptive.0,
            livestock_consumptive: consumptive.1,
            built_reservoirs: Vec::new(),
            pipelines: Vec::new(),
            transfers: Vec::new(),
            year: i32::MIN,
            transfer_base: Vec::new(),
            desalination_source: Vec::new(),
            farm_source: vec![None; units],
            farm_well_m3d: vec![0.0; units],
            small_source: Vec::new(),
            intake_factors: [
                params.water.baseline_well_factor,
                params.water.baseline_spring_factor,
                params.water.baseline_river_factor,
            ],
        };
        let [well, spring, river] = m.intake_factors;
        for (u, row) in start.iter().enumerate() {
            let demand =
                row.public_withdrawal() + row.household_self + row.industry_self + row.livestock;
            let cap = |factor: f64| (factor * demand).max(params.water.baseline_intake_min_m3d);
            m.baseline_well_m3d[u] = cap(well);
            m.town_well_m3d[u] = m.baseline_well_m3d[u];
            if karst_share.get(u).is_some_and(|k| *k > 0.0) {
                sources.push(big_source(SourceKind::Spring(u), cap(spring)));
                m.spring_source[u] = Some(sources.len() - 1);
            }
            sources.push(big_source(
                SourceKind::Aquifer { cell: u },
                m.baseline_well_m3d[u],
            ));
            m.aquifer_source[u] = sources.len() - 1;
            sources.push(big_source(SourceKind::River { reach: u }, cap(river)));
            m.river_source[u] = sources.len() - 1;
        }
        for (u, row) in start.iter().enumerate() {
            let mut node = Node::new(Vec::new(), Vec::new());
            node.return_reach = Some(u);
            node.demands = m.demands_of(row, 1.0, [1.0; 5], params, true);
            for d in &node.demands {
                m.baseline_permit_m3d
                    .push((d.demand_m3d * params.water.permit_headroom).max(1.0));
            }
            nodes.push(node);
        }
        let law = Law {
            model: upstream_sim::water_use::allocate::Model::Proportional,
            enforce_permits: false,
            env_flow: upstream_sim::water_use::allocate::EnvFlow::Off,
        };
        let mut water = upstream_sim::basin::WaterSystem::new(sources, nodes, law);
        water.aquifer_daily_fraction = params.water.aquifer_daily_fraction;
        m.relink(&mut water, &Infrastructure::empty(units), &[]);
        for (u, row) in start.iter().enumerate() {
            let public = row.public_withdrawal() - row.network_loss;
            if public > 0.0 {
                water.nodes[u].network_loss_fraction =
                    (row.network_loss / (public + row.network_loss)).clamp(0.0, 0.9);
            }
        }
        (m, water)
    }

    /// The six claims of a row. `household_factor` scales the household demand (seasonal
    /// cycle), `multipliers` is the policy demand multiplier by sector (`Sector as usize`).
    fn demands_of(
        &self,
        row: &DemandRow,
        household_factor: f64,
        multipliers: [f64; 5],
        params: &ActionParams,
        initial: bool,
    ) -> Vec<NodeDemand> {
        let mk = |sector: Sector, m3d: f64, consumptive: f64, public: bool| NodeDemand {
            sector,
            demand_m3d: (m3d * multipliers[sector as usize]).max(0.0),
            consumptive_fraction: consumptive.clamp(0.0, 1.0),
            public,
            permit_m3d: None,
            seniority: params.seniority_of(sector),
        };
        let hh = row.household_consumptive;
        let hf = if initial { 1.0 } else { household_factor };
        vec![
            mk(Sector::Household, row.household_public * hf, hh, true),
            mk(Sector::Household, row.household_self * hf, hh, false),
            mk(
                Sector::Industry,
                row.service + row.industry_public,
                self.commercial_consumptive,
                true,
            ),
            mk(
                Sector::Agriculture,
                row.agriculture_public,
                self.commercial_consumptive,
                true,
            ),
            mk(
                Sector::Industry,
                row.industry_self,
                self.commercial_consumptive,
                false,
            ),
            mk(
                Sector::Livestock,
                row.livestock,
                self.livestock_consumptive,
                false,
            ),
        ]
    }

    /// Seasonal factor of the household demand: the summer peak value of the table
    /// (`household_peak / household_public`), the mirrored winter value, the mean in between.
    pub fn household_factor(row: &DemandRow, season: Season) -> f64 {
        if row.household_public <= 0.0 {
            return 1.0;
        }
        let peak = row.household_peak / row.household_public;
        match season {
            Season::Summer => peak,
            Season::Winter => 2.0 - peak,
            _ => 1.0,
        }
    }

    /// Sets the demands and the law of the season, see [`SeasonSetup`]. Permits follow the
    /// demand of the season before any policy ([`ActionParams`] headroom on top) and never fall
    /// below the permits of the start; the permit scale of the pumping quota applies to the result.
    /// A quota therefore cuts the same share of the rights in 2060 as in 1960.
    pub fn set_season(
        &self,
        water: &mut upstream_sim::basin::WaterSystem,
        setup: &SeasonSetup,
        params: &ActionParams,
    ) {
        for (u, row) in setup.rows.iter().enumerate() {
            let factor = Self::household_factor(row, setup.season);
            let demands = self.demands_of(row, factor, setup.multipliers, params, false);
            let granted = self.demands_of(row, 1.0, [1.0; 5], params, true);
            for (k, mut d) in demands.into_iter().enumerate() {
                let permit = (granted[k].demand_m3d * params.water.permit_headroom)
                    .max(self.baseline_permit_m3d[u * CLAIMS_PER_NODE + k]);
                // The permit of the farms with wells is what their wells were licensed for.
                let permit = match self.farm_well_m3d.get(u) {
                    Some(&wells) if d.sector == Sector::Agriculture => permit.max(wells),
                    _ => permit,
                };
                d.permit_m3d = Some(permit * setup.permit_scale);
                water.nodes[u].demands[k] = d;
            }
        }
        water.law = setup.law.clone();
    }

    /// Rebuilds the supply links of every node: spring, reservoir, aquifer, river, then the
    /// pipelines that end in the unit.
    fn relink(
        &mut self,
        water: &mut upstream_sim::basin::WaterSystem,
        infra: &Infrastructure,
        reservoirs_present: &[usize],
    ) {
        let units = self.river_source.len();
        for u in 0..units {
            // Fields with wells of their own use neither the town's wells nor springs and supply lines.
            let farm = self.farm_source.get(u).copied().flatten();
            let small = self.small_source.get(u).copied().flatten();
            let everyone = if small.is_some() {
                !OWN_SUPPLY
            } else {
                EVERYONE
            };
            let town = everyone & if farm.is_some() { !FARMS } else { EVERYONE };
            let mut links = Vec::new();
            let mut sectors = Vec::new();
            if let Some(s) = self.spring_source[u] {
                sectors.push(town);
                links.push(Link {
                    source: s,
                    max_m3d: BIG,
                });
            }
            if let (Some(s), true) = (self.reservoir_source[u], reservoirs_present.contains(&u)) {
                sectors.push(everyone);
                links.push(Link {
                    source: s,
                    max_m3d: BIG,
                });
            }
            sectors.push(town);
            links.push(Link {
                source: self.aquifer_source[u],
                max_m3d: BIG,
            });
            if let Some(s) = farm {
                sectors.push(FARMS);
                links.push(Link {
                    source: s,
                    max_m3d: BIG,
                });
            }
            if let Some(s) = small {
                sectors.push(OWN_SUPPLY);
                links.push(Link {
                    source: s,
                    max_m3d: BIG,
                });
            }
            links.push(Link {
                source: self.river_source[u],
                max_m3d: BIG,
            });
            for p in infra.pipelines.iter().filter(|p| p.to == u) {
                links.push(Link {
                    source: self.river_source[p.from],
                    max_m3d: p.capacity_m3d.max(0.0),
                });
            }
            // Salt water made fresh is the last choice: it costs the most energy.
            if let Some((_, s)) = self.desalination_source.iter().find(|(v, _)| *v == u) {
                links.push(Link {
                    source: *s,
                    max_m3d: BIG,
                });
            }
            // A supply line of the record is the town's first choice (it was built to be its main
            // source: the Vienna spring water mains carry nearly all of the city's water by gravity).
            let mut first: Vec<Link> = self
                .transfers
                .iter()
                .filter(|(t, s)| {
                    t.year <= self.year && t.to.contains(&u) && *s != self.river_source[u]
                })
                .map(|(t, s)| Link {
                    source: *s,
                    max_m3d: t.capacity_m3d,
                })
                .collect();
            let mut link_sectors = vec![town; first.len()];
            link_sectors.extend(sectors);
            first.extend(links);
            if small.is_some() {
                // The people with a supply of their own have nothing else.
                link_sectors.resize(first.len(), everyone);
            }
            water.nodes[u].links = first;
            // Links after the wells and the river (pipelines, desalination) are open to everyone.
            water.nodes[u].link_sectors = if farm.is_some() || small.is_some() {
                link_sectors
            } else {
                Vec::new()
            };
        }
        water.shared_wells = (0..units)
            .map(|u| Some((self.aquifer_source[u], self.farm_source.get(u).copied()??)))
            .collect();
        self.pipelines.clone_from(&infra.pipelines);
    }

    /// Applies the finished projects to the basin: well capacity, reservoirs (built empty,
    /// removed when the project is gone), pipelines, links. `mean_outflow_m3s` is the mean
    /// flow of each unit, which sizes the release of new reservoirs.
    pub fn sync(
        &mut self,
        basin: &mut Basin,
        infra: &Infrastructure,
        mean_outflow_m3s: &[f64],
        params: &ActionParams,
    ) {
        let units = self.river_source.len();
        // Reservoirs first: they change the land fraction and the source list.
        for a in &infra.reservoirs {
            if self.built_reservoirs.contains(&a.unit)
                || basin
                    .river
                    .waterbodies
                    .get(a.unit)
                    .is_some_and(Option::is_some)
            {
                continue;
            }
            let body = new_reservoir(a.capacity_m3, mean_outflow_m3s[a.unit], &params.reservoir);
            basin.set_waterbody(a.unit, body);
            self.built_reservoirs.push(a.unit);
        }
        let gone: Vec<usize> = self
            .built_reservoirs
            .iter()
            .copied()
            .filter(|u| !infra.reservoirs.iter().any(|a| a.unit == *u))
            .collect();
        for u in gone {
            basin.remove_waterbody(u);
            self.built_reservoirs.retain(|x| *x != u);
        }
        let Some(water) = basin.water.as_mut() else {
            return;
        };
        for a in &infra.reservoirs {
            if self.reservoir_source[a.unit].is_none() {
                water
                    .sources
                    .push(big_source(SourceKind::Reservoir(a.unit), 0.0));
                self.reservoir_source[a.unit] = Some(water.sources.len() - 1);
            }
        }
        for (u, &cap) in infra.desalination_m3d.iter().enumerate() {
            let at = self.desalination_source.iter().find(|(v, _)| *v == u);
            let s = match at {
                Some((_, s)) => *s,
                None if cap > 0.0 => {
                    water
                        .sources
                        .push(big_source(SourceKind::Desalination(u), 0.0));
                    self.desalination_source.push((u, water.sources.len() - 1));
                    water.sources.len() - 1
                }
                None => continue,
            };
            water.sources[s].capacity_m3d = cap;
            water.sources[s].available_m3d = cap;
        }
        let present: Vec<usize> = self.built_reservoirs.clone();
        for u in 0..units {
            let wells = infra.wells_m3d.get(u).copied().unwrap_or(0.0);
            water.sources[self.aquifer_source[u]].capacity_m3d = self.baseline_well_m3d[u] + wells;
            if let Some(s) = self.farm_source.get(u).copied().flatten() {
                water.sources[s].capacity_m3d = self.farm_well_m3d[u];
            }
            if let Some(s) = self.reservoir_source[u] {
                let src = &mut water.sources[s];
                if let Some(Waterbody::Reservoir(r)) = basin.river.waterbodies[u].as_ref() {
                    src.capacity_m3d = r.params.max_release_m3s * 86_400.0;
                    src.reserved_m3d = r.dead_water_m3();
                } else {
                    src.capacity_m3d = 0.0;
                }
            }
        }
        // Supply lines of the record add their capacity to the source they draw on from their year
        // (the aquifer capacity was just reset; spring and river capacities are set from the base).
        for (s, base) in &self.transfer_base {
            water.sources[*s].capacity_m3d = *base;
        }
        for (t, s) in &self.transfers {
            if t.year <= self.year {
                water.sources[*s].capacity_m3d += t.capacity_m3d;
            }
        }
        self.relink(water, infra, &present);
    }

    /// Raises the existing intakes of every unit (wells, spring catchment, river intake) to the baseline
    /// factors times the demand of `rows` where that is more than they have (municipal works that follow
    /// the connections, `[supply.municipal_works]` of the region's water-use table). Never lowers them.
    /// `farm_wells[u]` is the capacity of the farms' own wells of unit `u` (irrigation), a source of its
    /// own, `farm_pumps[u]` that of their pumps at the river, part of the river intake (empty: none). Returns the capacity the municipal works added in every unit, m3/day (the
    /// town's wells, spring catchment and river intake; the farms' wells are the farms' own); it is
    /// also added to [`WaterModel::works_grown_m3d`].
    pub fn follow_demand(
        &mut self,
        water: &mut upstream_sim::basin::WaterSystem,
        rows: &[DemandRow],
        params: &ActionParams,
        (farm_wells, farm_pumps): (&[f64], &[f64]),
    ) -> Vec<f64> {
        let [well, spring, river] = self.intake_factors;
        let mut added = vec![0.0; self.river_source.len()];
        if self.farm_source.is_empty() {
            // A save from before the farms had wells of their own counted them to the town's.
            self.farm_source = vec![None; self.river_source.len()];
            self.farm_well_m3d = vec![0.0; self.river_source.len()];
            self.baseline_well_m3d.clone_from(&self.town_well_m3d);
        }
        for (u, row) in rows.iter().enumerate().take(self.river_source.len()) {
            let demand =
                row.public_withdrawal() + row.household_self + row.industry_self + row.livestock;
            let cap = |factor: f64| (factor * demand).max(params.water.baseline_intake_min_m3d);
            let farm = farm_wells.get(u).copied().unwrap_or(0.0);
            let town_well = cap(well);
            self.baseline_well_m3d[u] = self.baseline_well_m3d[u].max(town_well);
            self.farm_well_m3d[u] = self.farm_well_m3d[u].max(farm);
            if farm > 0.0 && self.farm_source[u].is_none() {
                water
                    .sources
                    .push(big_source(SourceKind::Aquifer { cell: u }, farm));
                self.farm_source[u] = Some(water.sources.len() - 1);
            }
            added[u] += (town_well - self.town_well_m3d[u]).max(0.0);
            self.town_well_m3d[u] = self.town_well_m3d[u].max(town_well);
            let mut raise = |s: usize, want: f64| -> f64 {
                if let Some(b) = self.transfer_base.iter_mut().find(|b| b.0 == s) {
                    let grown = (want - b.1).max(0.0);
                    b.1 = b.1.max(want);
                    grown
                } else {
                    let c = &mut water.sources[s].capacity_m3d;
                    let grown = (want - *c).max(0.0);
                    *c = c.max(want);
                    grown
                }
            };
            if let Some(s) = self.spring_source[u] {
                added[u] += raise(s, cap(spring));
            }
            added[u] += raise(self.river_source[u], cap(river));
            // The farms' pumps at the river share its intake; they are no works of the town.
            let pumps = farm_pumps.get(u).copied().unwrap_or(0.0);
            if pumps > 0.0 {
                let intake = cap(river) + pumps;
                raise(self.river_source[u], intake);
            }
            self.works_grown_m3d[u] += added[u];
        }
        added
    }

    /// Adds the supply lines of the record (see [`Transfer`]) to the model of `water`: each draws on
    /// the spring, wells or river of its source unit. Call once after [`WaterModel::build`]; they act
    /// from the next [`WaterModel::sync`] on, in the years from their `year`.
    pub fn add_transfers(
        &mut self,
        water: &upstream_sim::basin::WaterSystem,
        transfers: Vec<Transfer>,
    ) {
        for t in transfers {
            let s = match t.source {
                TransferSource::Spring => {
                    self.spring_source[t.from].unwrap_or(self.aquifer_source[t.from])
                }
                TransferSource::Aquifer => self.aquifer_source[t.from],
                TransferSource::River => self.river_source[t.from],
            };
            if s != self.aquifer_source[t.from] && !self.transfer_base.iter().any(|b| b.0 == s) {
                self.transfer_base.push((s, water.sources[s].capacity_m3d));
            }
            self.transfers.push((t, s));
        }
    }

    /// Gives the people with a supply of their own a source on the aquifer cell of their unit and a shallow
    /// store that decides what it yields ([`SmallSupplies`]), for the units with an entry in `table`. Call
    /// once after [`WaterModel::build`].
    pub fn add_small(
        &mut self,
        water: &mut upstream_sim::basin::WaterSystem,
        table: &crate::small_supply::SmallTable,
    ) {
        self.small_source = vec![None; self.river_source.len()];
        let mut units = vec![None; self.river_source.len()];
        for (u, row) in table.units.iter().enumerate().take(units.len()) {
            let Some(row) = row else { continue };
            water
                .sources
                .push(big_source(SourceKind::Aquifer { cell: u }, BIG));
            let source = water.sources.len() - 1;
            self.small_source[u] = Some(source);
            units[u] = Some(SmallUnit {
                source,
                town: self.aquifer_source[u],
                half_life_days: row.half_life_days,
                reference_mm: row.reference_mm,
                // Well filled: the first months of a game are no drought.
                store_mm: 2.0 * START_MM.max(row.reference_mm) * row.half_life_days
                    / std::f64::consts::LN_2,
                low_mm: f64::INFINITY,
                short: 0.0,
            });
        }
        water.small = Some(SmallSupplies {
            units,
            reserve: table.reserve,
        });
    }

    /// The sources of the small supplies.
    pub fn own_sources(&self) -> Vec<usize> {
        self.small_source.iter().flatten().copied().collect()
    }

    /// Whether the people with a supply of their own have sources of their own.
    pub fn has_small(&self) -> bool {
        !self.small_source.is_empty()
    }

    /// Human-readable name of a source, for the "why" panel.
    pub fn source_label(&self, kind: SourceKind) -> String {
        match kind {
            SourceKind::Spring(u) => format!("spring of unit {u}"),
            SourceKind::Aquifer { cell } => format!("wells of unit {cell}"),
            SourceKind::River { reach } => format!("river of unit {reach}"),
            SourceKind::Reservoir(u) => format!("reservoir of unit {u}"),
            SourceKind::Transfer(u) => format!("transfer {u}"),
            SourceKind::Desalination(u) => format!("desalination plant of unit {u}"),
            SourceKind::Reuse(u) => format!("reuse {u}"),
        }
    }
}

/// An empty reservoir of `capacity_m3` with a rule curve, sized to the flow of its unit.
pub fn new_reservoir(capacity_m3: f64, mean_outflow_m3s: f64, rules: &ReservoirRules) -> Waterbody {
    let area = capacity_m3 / rules.mean_depth_m;
    let mean_flow = mean_outflow_m3s.max(0.01);
    Waterbody::Reservoir(Reservoir::new(
        ReservoirParams {
            capacity_m3,
            dead_storage_m3: rules.dead_storage_fraction * capacity_m3,
            bathymetry: Bathymetry::from_volume_area(capacity_m3, area, rules.area_volume_exponent),
            min_release_m3s: rules.min_release_fraction * mean_flow,
            max_release_m3s: rules.max_release_factor * mean_flow,
            sedimentation_per_year: rules.sedimentation_per_year,
            policy: ReleasePolicy::RuleCurve {
                curve: RuleCurve::monthly(rules.rule_curve_monthly),
                flood_release_days: rules.flood_release_days,
                hedging_exponent: rules.hedging_exponent,
            },
        },
        0.0,
    ))
}

/// Surface area of a reservoir of `capacity_m3`, m2.
pub fn reservoir_area_m2(capacity_m3: f64, rules: &ReservoirRules) -> f64 {
    capacity_m3 / rules.mean_depth_m
}

// ---------------------------------------------------------------------------------------------
// Supply report
// ---------------------------------------------------------------------------------------------

/// One line of the "why" panel: a cause of shortage and its share.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ReasonShare {
    pub text: String,
    pub shortage_m3: f64,
}

/// Supply of one sector over a season.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SectorSupply {
    pub sector: Sector,
    pub requested_m3: f64,
    pub delivered_m3: f64,
    /// Causes, largest first.
    pub reasons: Vec<ReasonShare>,
}

impl SectorSupply {
    pub fn shortage_m3(&self) -> f64 {
        (self.requested_m3 - self.delivered_m3).max(0.0)
    }

    /// Delivered share of the demand, 1 without demand.
    pub fn reliability(&self) -> f64 {
        if self.requested_m3 > 0.0 {
            (self.delivered_m3 / self.requested_m3).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
}

/// Supply of one unit over a season.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UnitSupply {
    pub unit: usize,
    pub requested_m3: f64,
    pub delivered_m3: f64,
    /// Main cause of the shortage of the unit, empty without shortage.
    pub why: String,
    /// Water that the people with a supply of their own miss, m3: works of the town do not bring it.
    #[serde(default)]
    pub own_short_m3: f64,
}

impl UnitSupply {
    /// Delivered share of what the works of the unit have to serve, without the house wells and springs of hamlets.
    pub fn works_reliability(&self) -> f64 {
        let asked = self.requested_m3 - self.own_short_m3;
        if asked > 0.0 {
            (self.delivered_m3 / asked).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    pub fn reliability(&self) -> f64 {
        if self.requested_m3 > 0.0 {
            (self.delivered_m3 / self.requested_m3).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
}

/// Supply reliability of a season: per sector and per unit, with reasons.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SupplyReport {
    pub days: usize,
    pub sectors: Vec<SectorSupply>,
    pub units: Vec<UnitSupply>,
}

fn reason_text(model: &WaterModel, allocation: &Allocation, r: &ShortageReason) -> String {
    let name = |s: usize| {
        allocation
            .source_kind
            .get(s)
            .map_or_else(|| format!("source {s}"), |k| model.source_label(*k))
    };
    if let ShortageReason::SourceDry { source } | ShortageReason::SourceShared { source } = r
        && let Some(u) = (model.small_source.iter()).position(|x| *x == Some(*source))
    {
        return format!("house wells and small springs of unit {u} run short");
    }
    match r {
        ShortageReason::PermitCap { .. } => "pumping quota (permit) caps the claim".into(),
        ShortageReason::NoSupply => "no supply link".into(),
        ShortageReason::SourceDry { source } => format!("{} is dry", name(*source)),
        ShortageReason::EnvironmentalFlow { source } => {
            format!(
                "environmental flow keeps the water of the {} in the river",
                name(*source)
            )
        }
        ShortageReason::SourceCapacity { source } => {
            format!("intake capacity of the {} used up", name(*source))
        }
        ShortageReason::SourceShared { source } => {
            format!("water of the {} shared with other claims", name(*source))
        }
        ShortageReason::OutrankedAtSource { source } => {
            format!(
                "water of the {} taken by higher-ranking claims",
                name(*source)
            )
        }
        ShortageReason::LinkCapacity { source } => {
            format!("pipe to the {} at capacity", name(*source))
        }
        ShortageReason::TreatmentCapacity => "treatment plant at capacity".into(),
        ShortageReason::PowerOutage => "no electricity for the pumps and works".into(),
    }
}

impl SupplyReport {
    /// Aggregates the daily allocations of a season (one per day).
    pub fn from_allocations(allocations: &[Allocation], model: &WaterModel) -> Self {
        Self::with_own(allocations, model, |_| true)
    }

    /// [`SupplyReport::from_allocations`] whose sectors count only the claims of the nodes `own` holds for;
    /// the lines per unit count every claim.
    pub fn with_own(
        allocations: &[Allocation],
        model: &WaterModel,
        own: impl Fn(usize) -> bool,
    ) -> Self {
        let mut sectors: Vec<Option<Tally>> = Vec::new();
        let mut units: Vec<Option<Tally>> = Vec::new();
        let mut own_short: BTreeMap<usize, f64> = BTreeMap::new();
        let small = model.own_sources();
        for a in allocations {
            for c in &a.claims {
                let of_small = |r: &ShortageReason| matches!(r, ShortageReason::SourceDry { source } | ShortageReason::SourceShared { source } if small.contains(source));
                if c.shortage_m3d > 0.0 && c.reasons.iter().any(of_small) {
                    *own_short.entry(c.node).or_default() += c.shortage_m3d;
                }
                if own(c.node) {
                    add_claim(&mut sectors, c.sector as usize, c, a, model);
                }
                add_claim(&mut units, c.node, c, a, model);
            }
        }
        let rank = |m: BTreeMap<String, f64>| {
            let mut v: Vec<ReasonShare> = m
                .into_iter()
                .map(|(text, shortage_m3)| ReasonShare { text, shortage_m3 })
                .collect();
            v.sort_by(|a, b| b.shortage_m3.total_cmp(&a.shortage_m3));
            v
        };
        Self {
            days: allocations.len(),
            sectors: sectors
                .into_iter()
                .enumerate()
                .filter_map(|(s, tally)| Some((s, tally?)))
                .map(|(s, (req, del, why))| SectorSupply {
                    sector: Sector::ALL[s],
                    requested_m3: req,
                    delivered_m3: del,
                    reasons: rank(why),
                })
                .collect(),
            units: units
                .into_iter()
                .enumerate()
                .filter_map(|(unit, tally)| Some((unit, tally?)))
                .map(|(unit, (req, del, why))| UnitSupply {
                    unit,
                    requested_m3: req,
                    delivered_m3: del,
                    why: rank(why)
                        .first()
                        .map(|r| r.text.clone())
                        .unwrap_or_default(),
                    own_short_m3: own_short.get(&unit).copied().unwrap_or(0.0),
                })
                .collect(),
        }
    }

    pub fn requested_m3(&self) -> f64 {
        self.sectors.iter().map(|s| s.requested_m3).sum()
    }

    pub fn delivered_m3(&self) -> f64 {
        self.sectors.iter().map(|s| s.delivered_m3).sum()
    }

    /// Delivered share of the total demand.
    pub fn reliability(&self) -> f64 {
        let r = self.requested_m3();
        if r > 0.0 {
            (self.delivered_m3() / r).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    pub fn sector(&self, sector: Sector) -> Option<&SectorSupply> {
        self.sectors.iter().find(|s| s.sector == sector)
    }

    pub fn unit(&self, unit: usize) -> Option<&UnitSupply> {
        self.units.iter().find(|u| u.unit == unit)
    }
}

/// Water asked for and delivered, m3, and the missing water by reason.
type Tally = (f64, f64, BTreeMap<String, f64>);

fn add_claim(
    into: &mut Vec<Option<Tally>>,
    key: usize,
    c: &ClaimResult,
    a: &Allocation,
    model: &WaterModel,
) {
    if into.len() <= key {
        into.resize_with(key + 1, || None);
    }
    let e = into[key].get_or_insert_default();
    e.0 += c.requested_m3d;
    e.1 += c.delivered_m3d;
    if c.shortage_m3d > 0.0 && !c.reasons.is_empty() {
        let part = c.shortage_m3d / c.reasons.len() as f64;
        for r in &c.reasons {
            *e.2.entry(reason_text(model, a, r)).or_insert(0.0) += part;
        }
    }
}

/// Sector name for the interface.
pub fn sector_name(sector: Sector) -> &'static str {
    match sector {
        Sector::Household => "Households",
        Sector::Livestock => "Livestock",
        Sector::Industry => "Industry and services",
        Sector::Energy => "Energy",
        Sector::Agriculture => "Agriculture",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const ACTIONS: &str = include_str!("../../../regions/common/actions.toml");

    pub(crate) fn params() -> ActionParams {
        ActionParams::from_toml(ACTIONS).unwrap()
    }

    pub(crate) fn row(pop: f64) -> DemandRow {
        DemandRow {
            population: pop,
            connected_population: 0.9 * pop,
            household_public: 0.12 * pop,
            household_peak: 0.14 * pop,
            household_self: 0.01 * pop,
            service: 0.03 * pop,
            industry_public: 0.02 * pop,
            agriculture_public: 0.003 * pop,
            industry_self: 0.0,
            livestock: 0.0,
            network_loss: 0.025 * pop,
            household_consumptive: 0.14,
        }
    }

    #[test]
    fn parameter_table_parses() {
        let p = params();
        assert_eq!(p.reservoir.rule_curve_monthly.len(), 12);
        assert!(p.station_cost_factor("rain_gauge").unwrap() > 0.0);
        assert_eq!(p.seniority_of(Sector::Agriculture), 1);
    }

    #[test]
    fn demand_interpolates_between_years_and_holds_outside() {
        let t = DemandTable::from_years(vec![(1951, vec![row(100.0)]), (1971, vec![row(300.0)])])
            .unwrap();
        assert_eq!(t.at(1940.0)[0].population, 100.0);
        assert_eq!(t.at(2000.0)[0].population, 300.0);
        let mid = t.at(1961.0)[0];
        assert!((mid.population - 200.0).abs() < 1e-9);
        assert!((mid.household_public - 24.0).abs() < 1e-9);
        let quarter = t.at(1956.0)[0].population;
        assert!((quarter - 150.0).abs() < 1e-9);
    }

    #[test]
    fn demand_csv_parses_the_cli_format() {
        let text = "unit,area_km2,population,connected_population,household_public_m3d,household_peak_m3d,household_self_supply_m3d,service_m3d,industry_public_m3d,agriculture_public_m3d,industry_self_supplied_m3d,livestock_m3d,network_loss_m3d,public_withdrawal_m3d,household_consumptive_fraction\n1,13.6,73.2,68.0,8.84,9.83,0.67,2.11,1.41,0.21,0.00,0.00,2.01,14.73,0.14\n";
        let rows = DemandTable::parse_year(text, 3).unwrap();
        assert_eq!(rows[0], DemandRow::default());
        assert!((rows[1].household_public - 8.84).abs() < 1e-12);
        assert!(DemandTable::parse_year(text, 1).is_err());
    }

    #[test]
    fn household_demand_follows_the_season() {
        let r = row(1000.0);
        let s = WaterModel::household_factor(&r, Season::Summer);
        let w = WaterModel::household_factor(&r, Season::Winter);
        assert!(s > 1.0 && w < 1.0);
        assert!(((s + w) / 2.0 - 1.0).abs() < 1e-12);
        assert_eq!(WaterModel::household_factor(&r, Season::Spring), 1.0);
    }

    /// The connection programme of the grants moves household water between the public network
    /// and self-supply; the household demand of the unit stays the same.
    #[test]
    fn connection_share_moves_household_water_and_keeps_the_total() {
        let r = DemandRow {
            population: 1000.0,
            connected_population: 500.0,
            household_public: 60.0,
            household_peak: 80.0,
            household_self: 60.0,
            service: 10.0,
            industry_public: 5.0,
            agriculture_public: 1.0,
            industry_self: 0.0,
            livestock: 0.0,
            network_loss: 8.0,
            household_consumptive: 0.14,
        };
        let more = r.with_connection_share(0.75);
        assert!((more.connected_population - 750.0).abs() < 1e-9);
        assert!((more.household_public - 90.0).abs() < 1e-9);
        assert!((more.household_self - 30.0).abs() < 1e-9);
        assert!((more.household_peak - 120.0).abs() < 1e-9);
        let all = r.with_connection_share(1.0);
        assert!(all.household_self.abs() < 1e-9 && (all.household_public - 120.0).abs() < 1e-9);
        let fewer = r.with_connection_share(0.25);
        assert!((fewer.household_public + fewer.household_self - 120.0).abs() < 1e-9);
        assert!((r.with_connection_share(0.5).household_public - 60.0).abs() < 1e-9);
    }

    #[test]
    fn treatment_level_follows_capacity_ratio() {
        let rules = params().treatment;
        assert_eq!(TreatmentLevel::of(0.0, 100.0, &rules), TreatmentLevel::None);
        assert_eq!(
            TreatmentLevel::of(60.0, 100.0, &rules),
            TreatmentLevel::Basic
        );
        assert_eq!(
            TreatmentLevel::of(100.0, 100.0, &rules),
            TreatmentLevel::Advanced
        );
        assert_eq!(
            TreatmentLevel::of(10.0, 0.0, &rules),
            TreatmentLevel::Advanced
        );
    }

    #[test]
    fn model_builds_one_node_per_unit_with_six_claims() {
        let rows = vec![row(100.0), row(2000.0)];
        let (m, w) = WaterModel::build(&rows, &[0.5, 0.0], &params(), (0.1, 1.0));
        assert_eq!(w.nodes.len(), 2);
        assert!(w.nodes.iter().all(|n| n.demands.len() == CLAIMS_PER_NODE));
        // Unit 0 has a spring, unit 1 does not.
        assert!(m.spring_source[0].is_some() && m.spring_source[1].is_none());
        assert_eq!(w.nodes[0].links.len(), 3);
        assert_eq!(w.nodes[1].links.len(), 2);
        assert!(w.nodes[1].network_loss_fraction > 0.0);
        assert_eq!(m.baseline_permit_m3d.len(), 2 * CLAIMS_PER_NODE);
    }

    /// A quota enacted after decades of growth cuts the permits of that time, not those of the first season.
    #[test]
    fn permits_follow_the_demand_and_the_quota_cuts_their_share() {
        let p = params();
        let (m, mut w) = WaterModel::build(&[row(1000.0)], &[0.0], &p, (0.1, 1.0));
        let law = w.law.clone();
        let mut permit = |demand: f64, permit_scale: f64| {
            let rows = [row(demand)];
            let setup = SeasonSetup {
                rows: &rows,
                season: Season::Spring,
                multipliers: [1.0; 5],
                permit_scale,
                law: law.clone(),
            };
            m.set_season(&mut w, &setup, &p);
            let d = &w.nodes[0].demands[0];
            (d.permit_m3d.unwrap(), d.demand_m3d)
        };
        let (start, _) = permit(1000.0, 1.0);
        let (grown, demand) = permit(5000.0, 1.0);
        assert!((grown - demand * p.water.permit_headroom).abs() < 1e-6);
        assert!((permit(5000.0, 0.76).0 - 0.76 * grown).abs() < 1e-6);
        // A falling demand does not take rights away.
        assert!((permit(200.0, 1.0).0 - start).abs() < 1e-6);
    }

    /// A supply line of the record links its source to every town unit from its year on and adds its
    /// capacity to the source; before its year it does nothing.
    #[test]
    fn transfers_link_the_source_to_the_town_from_their_year() {
        let rows = vec![row(100.0), row(2000.0), row(50_000.0)];
        let (mut m, mut w) = WaterModel::build(&rows, &[0.8, 0.0, 0.0], &params(), (0.1, 1.0));
        let table = "id,name,year,source,from_unit,to_units,capacity_m3d\n\
                     main,Spring main,1910,spring,0,1;2,30000\n";
        let t = Transfer::parse_table(table, 3).unwrap();
        assert_eq!(t[0].to, vec![1, 2]);
        assert!(Transfer::parse_table(&table.replace("1;2", "1;7"), 3).is_err());
        m.add_transfers(&w, t);
        let spring = m.spring_source[0].unwrap();
        let base = w.sources[spring].capacity_m3d;
        let basin_free = |m: &mut WaterModel, w: &mut upstream_sim::basin::WaterSystem, year| {
            m.year = year;
            for (s, b) in &m.transfer_base {
                w.sources[*s].capacity_m3d = *b;
            }
            for (t, s) in &m.transfers {
                if t.year <= m.year {
                    w.sources[*s].capacity_m3d += t.capacity_m3d;
                }
            }
            m.relink(w, &Infrastructure::empty(3), &[]);
        };
        basin_free(&mut m, &mut w, 1900);
        assert_eq!(w.sources[spring].capacity_m3d, base);
        assert!(w.nodes[2].links.iter().all(|l| l.source != spring));
        basin_free(&mut m, &mut w, 1950);
        assert_eq!(w.sources[spring].capacity_m3d, base + 30_000.0);
        for u in [1, 2] {
            assert!(
                w.nodes[u]
                    .links
                    .iter()
                    .any(|l| l.source == spring && l.max_m3d == 30_000.0)
            );
        }
        assert!(!w.nodes[0].links.iter().any(|l| l.max_m3d == 30_000.0));
    }

    /// The fields use their own wells and the river, never the town's wells; nobody else uses theirs,
    /// and a pumping quota cuts what the wells were licensed for.
    #[test]
    fn farm_wells_serve_the_fields_only() {
        let rows = vec![row(1000.0)];
        let (mut m, mut w) = WaterModel::build(&rows, &[0.3], &params(), (0.1, 1.0));
        m.follow_demand(&mut w, &rows, &params(), (&[5000.0], &[200.0]));
        m.relink(&mut w, &Infrastructure::empty(1), &[]);
        let farm = m.farm_source[0].unwrap();
        assert_eq!(w.shared_wells, vec![Some((m.aquifer_source[0], farm))]);
        let node = &w.nodes[0];
        for (k, link) in node.links.iter().enumerate() {
            let field = node.may_use(k, Sector::Agriculture, false);
            let town = node.may_use(k, Sector::Household, true);
            let river = link.source == m.river_source[0];
            assert_eq!(field, river || link.source == farm);
            assert_eq!(town, link.source != farm);
        }
        let mut setup = SeasonSetup {
            rows: &rows,
            season: Season::Summer,
            multipliers: [1.0; 5],
            permit_scale: 0.4,
            law: w.law.clone(),
        };
        setup.law.enforce_permits = true;
        m.set_season(&mut w, &setup, &params());
        assert_eq!(w.nodes[0].demands[3].permit_m3d, Some(2000.0));
        // A save from before the farms had wells of their own: the town keeps its own part.
        let town = m.baseline_well_m3d[0];
        (m.farm_source, m.farm_well_m3d) = (Vec::new(), Vec::new());
        m.baseline_well_m3d[0] = town + 5000.0;
        m.follow_demand(&mut w, &rows, &params(), (&[5000.0], &[]));
        assert_eq!(m.baseline_well_m3d[0], town);
        assert!(m.farm_source[0].is_some());
    }

    /// Dry house wells leave their people short and nobody else; the report says that works do not help.
    #[test]
    fn dry_house_wells_are_no_shortage_of_the_works() {
        let rows = vec![DemandRow {
            household_self: 200.0,
            ..row(1000.0)
        }];
        let (mut m, mut w) = WaterModel::build(&rows, &[0.0], &params(), (0.1, 1.0));
        let small = crate::small_supply::SmallRow {
            people_share: 0.2,
            half_life_days: 30.0,
            reference_mm: 1.0,
        };
        m.add_small(
            &mut w,
            &crate::small_supply::SmallTable {
                units: vec![Some(small)],
                reserve: 0.5,
                ..Default::default()
            },
        );
        m.relink(&mut w, &Infrastructure::empty(1), &[]);
        let setup = SeasonSetup {
            rows: &rows,
            season: Season::Winter,
            multipliers: [1.0; 5],
            permit_scale: 1.0,
            law: w.law.clone(),
        };
        m.set_season(&mut w, &setup, &params());
        w.sources.iter_mut().for_each(|s| s.available_m3d = 1e6);
        let system = w.small.as_mut().unwrap();
        system.units[0].as_mut().unwrap().store_mm = 5.0;
        system.day(&[0.0], &mut w.sources, &w.nodes, &[]);
        let a = upstream_sim::water_use::allocate::allocate(&w.sources, &w.nodes, &w.law);
        let report = SupplyReport::from_allocations(&[a], &m);
        let unit = report.unit(0).unwrap();
        assert!(unit.reliability() < 0.95, "{unit:?}");
        assert!(unit.works_reliability() > 0.999, "{unit:?}");
        assert!(unit.why.starts_with("house wells"), "{unit:?}");
    }

    /// The municipal works follow the demand: intakes grow to the baseline factors of the new demand
    /// and never shrink when the demand falls.
    #[test]
    fn municipal_works_follow_the_demand_upwards_only() {
        // Large enough that the river intake is above the smallest intake of the parameters.
        let rows = vec![row(10_000.0)];
        let (mut m, mut w) = WaterModel::build(&rows, &[0.0], &params(), (0.1, 1.0));
        let river = m.river_source[0];
        let (well0, river0) = (m.baseline_well_m3d[0], w.sources[river].capacity_m3d);
        let installed0 = m.works_grown_m3d[0];
        let added = m.follow_demand(&mut w, &[row(100_000.0)], &params(), (&[], &[]));
        assert!(added[0] > 0.0);
        assert!((m.works_grown_m3d[0] - installed0 - added[0]).abs() < 1e-9);
        assert!(
            m.baseline_well_m3d[0] > 5.0 * well0 && w.sources[river].capacity_m3d > 5.0 * river0
        );
        let (well1, river1) = (m.baseline_well_m3d[0], w.sources[river].capacity_m3d);
        let installed1 = m.works_grown_m3d[0];
        // No growth, nothing added.
        let added = m.follow_demand(&mut w, &[row(500.0)], &params(), (&[], &[]));
        assert_eq!(added, vec![0.0]);
        assert_eq!(m.works_grown_m3d[0], installed1);
        assert_eq!(
            (m.baseline_well_m3d[0], w.sources[river].capacity_m3d),
            (well1, river1)
        );
        // The farms' wells are a source of their own on the same cell; the town's stay as they are.
        let added = m.follow_demand(&mut w, &[row(100_000.0)], &params(), (&[5000.0], &[]));
        assert_eq!(m.baseline_well_m3d[0], well1);
        let farm = m.farm_source[0].expect("a source for the farms");
        assert_eq!(w.sources[farm].kind, SourceKind::Aquifer { cell: 0 });
        assert_eq!(w.sources[farm].capacity_m3d, 5000.0);
        // The farms' wells are not municipal works.
        assert_eq!(added, vec![0.0]);
        assert!(municipal_works_follow_demand(
            "[supply.municipal_works]\nfollow_demand = true\n"
        ));
        assert!(!municipal_works_follow_demand("[supply]\n"));
        assert_eq!(
            farm_wells_mm_day("[supply.municipal_works]\nfarm_wells_mm_day = 3\n"),
            3.0
        );
    }
}
