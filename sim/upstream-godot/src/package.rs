//! Reading the game package of the distributed basin model.
//!
//! The package directory is written by the `export_package` binary (module
//! [`crate::export`]) and holds
//!
//! - `basin.json`: manifest (unit count, outlet unit, days, first date, source names);
//! - `units.csv`: one row per unit catchment (`unit`, `downstream`, `area_km2`,
//!   `reach_length_km`, `mean_elevation_m`, `outlet_elevation_m`, ...);
//! - `links.csv`: aquifer links between neighbouring units (`a`, `b`, `width_m`, `distance_m`);
//! - `dates.txt`: one `YYYY-MM-DD` per forcing day, consecutive;
//! - `forcing.f32`: little-endian float32, `days` x `units` x [`VARIABLES`] values (the
//!   forcing package of `upstream-cli forcing`, copied unchanged): precipitation (mm per
//!   day), minimum and maximum air temperature (degrees C), vapour pressure (kPa), solar
//!   radiation (MJ m-2 per day) and wind speed at 2 m (m s-1), one set per unit and day;
//! - `unit_attributes.csv`: per unit `elevation_m` and `latitude_deg` (means of the
//!   terrain and latitude rasters over the unit's 25 m cells) and `karst_share` (0 to 1,
//!   from the lithology raster and the region's karst table);
//! - `discharge_m3s.f32`: observed discharge at the outlet in m3/s per day, NaN if missing;
//! - `params.txt`: `name = value` lines (land, velocity and optionally aquifer and karst
//!   parameters);
//! - `unit.u16`: unit index per display-grid cell (see [`crate::terrain`]), [`NO_UNIT`] outside;
//! - optional parameter zones (a country model whose units carry different calibrated or
//!   regionalised parameter sets, `docs/modules/country.md`): `zones.csv` (`zone,params,pet`: the
//!   zone's parameter file in the package and its reference evapotranspiration, `pm` or
//!   `hargreaves`) and `unit_zones.csv` (`unit,zone`). `params.txt` then holds the basin-wide
//!   values (frozen ground, glacier layer) and stands for the zone of most units.
//! - optional `saline.csv` (`unit,kind`, `kind` = `sea` or `brackish`): units where salt water can be
//!   taken for a desalination plant; without the file there is none;
//! - optional `owners.csv` (`unit,owner,neighbour`, from the country mask of the pipeline,
//!   `pipeline/country_mask.py`): per unit the ISO 3166 alpha-3 code of the country that holds
//!   most of its cells and, for a unit outside the player's country, the id of the neighbour of
//!   the region's `society.toml` it belongs to (empty for the player's own units). Foreign units
//!   are simulated but not governed ([`crate::ownership`]). Without the file every unit belongs to
//!   the player.
//!
//! A network may have several outlets (a country drains through several rivers); the outlet of
//! the package is the one with the largest upstream area.
//!
//! The terrain files of the display grid (`terrain.json`, `elevation.f32`, ...) live in
//! the same directory.

use std::{collections::BTreeMap, fs, path::Path, sync::OnceLock};

use serde::{Deserialize, Serialize};
use upstream_sim::{
    basin::{AquiferParams, BasinParams, UnitGeometry},
    groundwater::Link,
    karst::{self, KarstParams},
    land::{self, Forcing},
    pet,
    river::Reach,
};

use crate::calendar::Date;

/// Variables per unit and day in `forcing.f32`, in the order of the forcing package:
/// precipitation, t_min, t_max, vapour pressure, solar radiation, wind at 2 m.
pub const VARIABLES: usize = 6;

/// Value of `unit.u16` outside every unit catchment.
pub const NO_UNIT: u16 = u16::MAX;

/// Manifest `basin.json`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Manifest {
    pub units: usize,
    pub outlet_unit: usize,
    pub days: usize,
    pub first_date: String,
    pub last_date: String,
    /// Directory of the unit catchments the package was built from, for provenance.
    pub source_units: String,
}

/// Parsed CSV table: header names and rows of fields.
pub struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Table {
    /// Parses CSV text with a header line (no quoting; the pipeline writes none).
    pub fn parse(text: &str, what: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let header: Vec<String> = lines
            .next()
            .ok_or_else(|| format!("{what} is empty"))?
            .split(',')
            .map(|h| h.trim().to_string())
            .collect();
        let mut rows = Vec::new();
        for (n, line) in lines.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let row: Vec<String> = line.split(',').map(|v| v.trim().to_string()).collect();
            if row.len() < header.len() {
                return Err(format!("{what} line {}: too few fields", n + 2));
            }
            rows.push(row);
        }
        Ok(Self { header, rows })
    }

    /// Column names in file order.
    pub fn header(&self) -> &[String] {
        &self.header
    }

    /// Index of the column `name`.
    pub fn column(&self, name: &str) -> Result<usize, String> {
        self.header
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| format!("missing column {name}"))
    }

    /// Numeric value of the column `name` in row `row`.
    pub fn number(&self, row: usize, name: &str) -> Result<f64, String> {
        let text = &self.rows[row][self.column(name)?];
        text.parse::<f64>()
            .map_err(|e| format!("row {}: {name} = {text:?}: {e}", row + 2))
    }

    /// Text of one field.
    pub fn cell(&self, row: usize, column: usize) -> &str {
        &self.rows[row][column]
    }

    /// Number of data rows.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether the table has no data rows.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// Unit table: reaches, aquifer geometry and the outlet unit (of several outlets, the one with
/// the largest upstream area).
pub fn parse_units(text: &str) -> Result<(Vec<Reach>, Vec<UnitGeometry>, usize), String> {
    let table = Table::parse(text, "units.csv")?;
    let mut reaches = Vec::with_capacity(table.len());
    let mut geometry = Vec::with_capacity(table.len());
    let mut outlets = Vec::new();
    for k in 0..table.len() {
        let down = table.number(k, "downstream")?;
        if down < 0.0 {
            outlets.push(k);
        } else if down as usize >= table.len() {
            return Err(format!("unit {k}: downstream {down} out of range"));
        }
        reaches.push(Reach {
            downstream: (down >= 0.0).then_some(down as usize),
            area_km2: table.number(k, "area_km2")?,
            length_km: table.number(k, "reach_length_km")?,
        });
        geometry.push(UnitGeometry {
            mean_elevation_m: table.number(k, "mean_elevation_m")?,
            outlet_elevation_m: table.number(k, "outlet_elevation_m")?,
        });
    }
    let upstream = upstream_areas(&reaches);
    let outlet = outlets
        .into_iter()
        .max_by(|&a, &b| upstream[a].total_cmp(&upstream[b]))
        .ok_or("units.csv has no outlet unit")?;
    Ok((reaches, geometry, outlet))
}

/// Upstream area of every unit (its own area plus all units draining into it), km2.
fn upstream_areas(reaches: &[Reach]) -> Vec<f64> {
    upstream_sim::river::upstream_areas(reaches)
}

/// Parameter zones of a package (see the module documentation).
#[derive(Clone, Debug)]
pub struct Zones {
    pub names: Vec<String>,
    pub params: Vec<Parameters>,
    /// Reference evapotranspiration of every zone by Hargreaves instead of Penman-Monteith.
    pub hargreaves: Vec<bool>,
    /// Zone of every unit.
    pub unit_zone: Vec<usize>,
    /// Level of the aquifer map pattern at which each zone's calibrated values hold (the donor's
    /// calibration catchment, `aquifer_level_log10_k` and `aquifer_level_porosity`); `None`: the
    /// mean over the zone's units (`upstream_sim::basin::build_aquifer_zoned`).
    pub aquifer_levels: Vec<Option<upstream_sim::basin::PatternLevel>>,
    /// Upstream area at which each zone's velocity holds, km2 (`velocity_reference_km2`); larger
    /// reaches take the downstream hydraulic geometry. `None`: the zone's velocity everywhere.
    pub velocity_reference_km2: Vec<Option<f64>>,
}

/// The aquifer map pattern of `unit_geology.csv` (see [`Package::aquifer_pattern`]): units whose
/// dominant class is the empty class (no mapped cell) get NaN; `None` when no unit has values (no
/// aquifer table at the export).
pub fn parse_aquifer_pattern(
    text: &str,
    units: usize,
) -> Result<Option<upstream_sim::basin::AquiferPattern>, String> {
    let table = Table::parse(text, "unit_geology.csv")?;
    if table.len() != units {
        return Err("unit_geology.csv does not match units.csv".into());
    }
    let mut pattern = upstream_sim::basin::AquiferPattern {
        log10_conductivity_ms: vec![f64::NAN; units],
        porosity: vec![f64::NAN; units],
        specific_yield_range: None,
    };
    // The specific-yield range of the units' lithology (columns written since 2026-12-20, `nan`
    // when the aquifer table has no ranges).
    let with_ranges = table.column("specific_yield_min").is_ok();
    let mut ranges = vec![(f64::NAN, f64::NAN); units];
    let optional = |k: usize, name: &str| -> Result<f64, String> {
        match table.cell(k, table.column(name)?) {
            "nan" => Ok(f64::NAN),
            _ => table.number(k, name),
        }
    };
    for k in 0..units {
        let unit = table.number(k, "unit")? as usize;
        if unit >= units {
            return Err(format!("unit_geology.csv: unit {unit} out of range"));
        }
        if table.number(k, "dominant_class")? as u16 == u16::from(crate::geology::NO_CLASS) {
            continue;
        }
        pattern.log10_conductivity_ms[unit] = table.number(k, "log10_conductivity_ms")?;
        pattern.porosity[unit] = table.number(k, "specific_yield")?;
        if with_ranges {
            ranges[unit] = (
                optional(k, "specific_yield_min")?,
                optional(k, "specific_yield_max")?,
            );
        }
    }
    if ranges.iter().any(|(a, b)| a.is_finite() && b.is_finite()) {
        pattern.specific_yield_range = Some(ranges);
    }
    let any = pattern
        .log10_conductivity_ms
        .iter()
        .zip(&pattern.porosity)
        .any(|(k, p)| k.is_finite() && p.is_finite());
    Ok(any.then_some(pattern))
}

/// Reads `zones.csv` and `unit_zones.csv` with the zone parameter files through `text`; `None`
/// when the package has no zones.
pub fn parse_zones(
    text: &dyn Fn(&str) -> Result<String, String>,
    has: &dyn Fn(&str) -> bool,
    units: usize,
) -> Result<Option<Zones>, String> {
    if !has("zones.csv") {
        return Ok(None);
    }
    let table = Table::parse(&text("zones.csv")?, "zones.csv")?;
    let (cz, cp, ce) = (
        table.column("zone")?,
        table.column("params")?,
        table.column("pet")?,
    );
    let mut zones = Zones {
        names: Vec::new(),
        params: Vec::new(),
        hargreaves: Vec::new(),
        unit_zone: vec![usize::MAX; units],
        aquifer_levels: Vec::new(),
        velocity_reference_km2: Vec::new(),
    };
    // Optional columns (written since 2026-11-24): empty cells or no column give `None`.
    let optional = |k: usize, name: &str| -> Result<Option<f64>, String> {
        match table.column(name).ok().map(|c| table.cell(k, c).trim()) {
            None | Some("") => Ok(None),
            Some(v) => v
                .parse()
                .map(Some)
                .map_err(|_| format!("zones.csv row {}: bad {name} {v:?}", k + 2)),
        }
    };
    for k in 0..table.len() {
        zones.aquifer_levels.push(
            match (
                optional(k, "aquifer_level_log10_k")?,
                optional(k, "aquifer_level_porosity")?,
            ) {
                (Some(l), Some(p)) => {
                    let range = |a: &str, b: &str| -> Result<Option<(f64, f64)>, String> {
                        Ok(optional(k, a)?.zip(optional(k, b)?))
                    };
                    Some(upstream_sim::basin::PatternLevel {
                        log10_conductivity_ms: l,
                        porosity: p,
                        log10_range: range("aquifer_log10_k_min", "aquifer_log10_k_max")?,
                        porosity_range: range("aquifer_porosity_min", "aquifer_porosity_max")?,
                    })
                }
                _ => None,
            },
        );
        zones
            .velocity_reference_km2
            .push(optional(k, "velocity_reference_km2")?);
        zones.names.push(table.cell(k, cz).to_string());
        zones.params.push(
            parse_params(&text(table.cell(k, cp))?)
                .map_err(|e| format!("{}: {e}", table.cell(k, cp)))?,
        );
        zones.hargreaves.push(match table.cell(k, ce) {
            "pm" => false,
            "hargreaves" => true,
            other => return Err(format!("zones.csv: unknown pet {other:?}")),
        });
    }
    if zones.params.iter().any(|p| {
        p.aquifer.is_none() != zones.params[0].aquifer.is_none()
            || p.karst.is_none() != zones.params[0].karst.is_none()
    }) {
        return Err("zones.csv: every zone needs the same model parts (aquifer, karst)".into());
    }
    let map = Table::parse(&text("unit_zones.csv")?, "unit_zones.csv")?;
    let (cu, cz) = (map.column("unit")?, map.column("zone")?);
    for k in 0..map.len() {
        let u: usize = map
            .cell(k, cu)
            .parse()
            .map_err(|_| format!("unit_zones.csv row {}: bad unit", k + 2))?;
        let z = zones
            .names
            .iter()
            .position(|n| n == map.cell(k, cz))
            .ok_or_else(|| format!("unit_zones.csv: unknown zone {}", map.cell(k, cz)))?;
        *zones
            .unit_zone
            .get_mut(u)
            .ok_or_else(|| format!("unit_zones.csv: unit {u} out of range"))? = z;
    }
    if zones.unit_zone.contains(&usize::MAX) {
        return Err("unit_zones.csv does not cover every unit".into());
    }
    Ok(Some(zones))
}

/// Owners of the units of a package (`owners.csv`, see the module documentation).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Owners {
    /// ISO 3166 alpha-3 code of the country that holds most of the unit's cells, per unit
    /// (empty when the file leaves it open).
    pub country: Vec<String>,
    /// Neighbour id of a foreign unit (`[[neighbour]] id` of `regions/<region>/society.toml`);
    /// `None` for a unit of the player's country.
    pub neighbour: Vec<Option<String>>,
}

impl Owners {
    /// Whether any unit belongs to a neighbour.
    pub fn has_foreign(&self) -> bool {
        self.neighbour.iter().any(Option::is_some)
    }
}

/// Reads `owners.csv` (columns `unit`, `owner`, `neighbour`); every unit of `0..units` exactly once.
/// The neighbour ids are checked against the society configuration by
/// [`crate::ownership::Ownership::new`], which knows it.
pub fn parse_owners(text: &str, units: usize) -> Result<Owners, String> {
    let table = Table::parse(text, "owners.csv")?;
    let (cu, co, cn) = (
        table.column("unit")?,
        table.column("owner")?,
        table.column("neighbour")?,
    );
    let mut seen = vec![false; units];
    let mut owners = Owners {
        country: vec![String::new(); units],
        neighbour: vec![None; units],
    };
    for k in 0..table.len() {
        let u: usize = table
            .cell(k, cu)
            .parse()
            .map_err(|_| format!("owners.csv row {}: bad unit {:?}", k + 2, table.cell(k, cu)))?;
        if u >= units {
            return Err(format!(
                "owners.csv row {}: unit {u} out of range (the package has {units} units)",
                k + 2
            ));
        }
        if std::mem::replace(&mut seen[u], true) {
            return Err(format!("owners.csv row {}: unit {u} listed twice", k + 2));
        }
        owners.country[u] = table.cell(k, co).to_string();
        let n = table.cell(k, cn);
        owners.neighbour[u] = (!n.is_empty()).then(|| n.to_string());
    }
    if let Some(u) = seen.iter().position(|s| !s) {
        return Err(format!("owners.csv does not list unit {u}"));
    }
    Ok(owners)
}

/// Salt water a desalination plant can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Saline {
    Sea,
    Brackish,
}

/// Reads `saline.csv` (columns `unit`, `kind`): the units with a source of salt water.
pub fn parse_saline(text: &str, units: usize) -> Result<Vec<Option<Saline>>, String> {
    let table = Table::parse(text, "saline.csv")?;
    let (cu, ck) = (table.column("unit")?, table.column("kind")?);
    let mut out = vec![None; units];
    for k in 0..table.len() {
        let bad = |what: &str| format!("saline.csv row {}: {what}", k + 2);
        let u: usize = table.cell(k, cu).parse().map_err(|_| bad("bad unit"))?;
        let slot = out
            .get_mut(u)
            .ok_or_else(|| bad(&format!("unit {u} out of range")))?;
        *slot = Some(match table.cell(k, ck) {
            "sea" => Saline::Sea,
            "brackish" => Saline::Brackish,
            other => return Err(bad(&format!("unknown kind {other:?}"))),
        });
    }
    Ok(out)
}

/// Aquifer links of `links.csv`; `units` is the unit count for range checks.
pub fn parse_links(text: &str, units: usize) -> Result<Vec<Link>, String> {
    let table = Table::parse(text, "links.csv")?;
    (0..table.len())
        .map(|k| {
            let (a, b) = (
                table.number(k, "a")? as usize,
                table.number(k, "b")? as usize,
            );
            if a >= units || b >= units || a == b {
                return Err(format!("links.csv row {}: bad link {a} - {b}", k + 2));
            }
            Ok(Link {
                a,
                b,
                width_m: table.number(k, "width_m")?,
                distance_m: table.number(k, "distance_m")?,
            })
        })
        .collect()
}

/// Model parameters of a package: land and routing, optional aquifer, optional karst.
#[derive(Clone, Debug)]
pub struct Parameters {
    pub basin: BasinParams,
    /// Present when the file gives `log10_conductivity_ms`.
    pub aquifer: Option<AquiferParams>,
    /// Present when the file gives the karst parameters; needs the aquifer.
    pub karst: Option<KarstParams>,
    /// Upstream area at which `velocity_ms` holds (`velocity_reference_km2`); larger reaches take
    /// the downstream hydraulic geometry (`river::downstream_velocity`). `None`: one velocity.
    pub velocity_reference_km2: Option<f64>,
    /// Upstream area from which reaches route by Muskingum-Cunge (`channel_routing_km2`,
    /// `upstream_sim::channel`); `None`: every reach is a linear reservoir.
    pub channel_routing_km2: Option<f64>,
    /// With channel routing, the own runoff of every routed reach passes its local store first
    /// (`local_store = 1`, `upstream_sim::river::RiverNetwork::set_local_store`).
    pub local_store: bool,
    /// Exponent of the velocity of the local stores on their flow (`local_store_exponent`,
    /// `upstream_sim::river::local_store_day`); 0: linear stores.
    pub local_store_exponent: f64,
}

/// Parses `name = value` lines into the model parameters. Land parameters follow
/// [`land::PARAM_BOUNDS`]; missing ones (such as `rain_correction` in older files) take
/// the library default. The aquifer is present when `log10_conductivity_ms` is given;
/// it then also needs `specific_yield`, `thickness_m` and `drain_time_days`. Karst is
/// present when any of the [`karst::KARST_BOUNDS`] names is given; it then needs all of
/// them and the aquifer.
pub fn parse_params(text: &str) -> Result<Parameters, String> {
    let mut given: BTreeMap<String, f64> = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line
            .split_once('=')
            .ok_or_else(|| format!("params line {}: expected name = value", n + 1))?;
        let value: f64 = value
            .trim()
            .parse()
            .map_err(|e| format!("params line {}: {e}", n + 1))?;
        given.insert(name.trim().to_string(), value);
    }
    let mut vector = land::Params::default().to_vec();
    for (slot, (name, _, _)) in vector.iter_mut().zip(land::PARAM_BOUNDS) {
        if let Some(&v) = given.get(name) {
            *slot = v;
        }
    }
    let known = |name: &str| {
        name == "velocity_ms"
            || name == "velocity_reference_km2"
            || name == "channel_routing_km2"
            || name == "local_store"
            || name == "local_store_exponent"
            || name == "soil_frost"
            || name == "soil_frost_band_lo"
            || name == "soil_frost_band_hi"
            || upstream_sim::glacier_config::NAMES.contains(&name)
            || [
                "log10_conductivity_ms",
                "specific_yield",
                "thickness_m",
                "drain_time_days",
            ]
            .contains(&name)
            || karst::KARST_BOUNDS.iter().any(|(n, _, _)| *n == name)
            || land::PARAM_BOUNDS.iter().any(|(n, _, _)| *n == name)
            || name == upstream_sim::soil::SWITCH
            || name == upstream_sim::soil::SATURATION_SHARE
            || upstream_sim::soil::LAYER_BOUNDS
                .iter()
                .any(|(n, _, _)| *n == name)
    };
    if let Some(unknown) = given.keys().find(|k| !known(k)) {
        return Err(format!("params: unknown name {unknown}"));
    }
    // Glacier names (`upstream_sim::glacier_config`): the game builds the same glacier layer as
    // the calibration from them (`landscape.rs`), temperature-index or radiation model.
    let mut land = land::Params::from_vec(&vector);
    // Layered soil (`soil_layers = 1` and its calibrated values, docs/modules/soil.md); without
    // the switch the package keeps the single soil store it was calibrated with.
    land.layers = upstream_sim::soil::SoilLayers::from_named(|n| given.get(n).copied());
    if given.get("soil_frost").is_some_and(|&v| v > 0.5) {
        let mut frost = land::FrostParams::default();
        // Frozen band in degrees C days; both values or none (default 56 / 83).
        if let (Some(&lo), Some(&hi)) = (
            given.get("soil_frost_band_lo"),
            given.get("soil_frost_band_hi"),
        ) {
            if !(lo.is_finite() && hi.is_finite() && lo < hi) {
                return Err("params: soil_frost_band_lo must be below soil_frost_band_hi".into());
            }
            frost.thawed_below = lo;
            frost.frozen_above = hi;
        }
        land.frost = Some(frost);
    }
    let params = BasinParams {
        land,
        velocity_ms: *given
            .get("velocity_ms")
            .ok_or("params: velocity_ms missing")?,
    };
    let aquifer = match given.get("log10_conductivity_ms") {
        None => None,
        Some(&log_k) => {
            let need = |name: &str| {
                given
                    .get(name)
                    .copied()
                    .ok_or_else(|| format!("params: {name} missing for the aquifer"))
            };
            Some(AquiferParams {
                conductivity_ms: 10f64.powf(log_k),
                specific_yield: need("specific_yield")?,
                thickness_m: need("thickness_m")?,
                drain_time_days: need("drain_time_days")?,
            })
        }
    };
    let karst = if karst::KARST_BOUNDS
        .iter()
        .any(|(name, _, _)| given.contains_key(*name))
    {
        let values = karst::KARST_BOUNDS
            .iter()
            .map(|(name, _, _)| {
                given
                    .get(*name)
                    .copied()
                    .ok_or_else(|| format!("params: {name} missing for karst"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if aquifer.is_none() {
            return Err("params: karst needs the aquifer parameters".into());
        }
        Some(KarstParams::from_vec(&values))
    } else {
        None
    };
    Ok(Parameters {
        basin: params,
        aquifer,
        karst,
        velocity_reference_km2: given.get("velocity_reference_km2").copied(),
        channel_routing_km2: given
            .get("channel_routing_km2")
            .copied()
            .filter(|&a| a > 0.0),
        local_store: given.get("local_store").is_some_and(|&v| v > 0.5),
        local_store_exponent: match given.get("local_store_exponent") {
            Some(&v) if !(0.0..1.0).contains(&v) => {
                return Err("params: local_store_exponent outside 0..1".into());
            }
            v => v.copied().unwrap_or(0.0),
        },
    })
}

/// Little-endian float32 values of a byte buffer.
pub fn f32s_from_bytes(bytes: &[u8]) -> Result<Vec<f32>, String> {
    let (chunks, rest) = bytes.as_chunks::<4>();
    if !rest.is_empty() {
        return Err("float32 file has a partial value".into());
    }
    Ok(chunks.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

/// Little-endian float32 values of a file, read in blocks: the values without a second copy of the
/// file's bytes (the forcing of a fine country package is several GB).
pub fn read_f32s(path: &Path) -> Result<Vec<f32>, String> {
    use std::io::Read;
    let name = path.display();
    let mut file = fs::File::open(path).map_err(|e| format!("cannot read {name}: {e}"))?;
    let len = file
        .metadata()
        .map_err(|e| format!("cannot read {name}: {e}"))?
        .len() as usize;
    if !len.is_multiple_of(4) {
        return Err(format!("{name}: float32 file has a partial value"));
    }
    let mut out = Vec::with_capacity(len / 4);
    let mut block = vec![0u8; (16 << 20).min(len.max(4))];
    let mut left = len;
    while left > 0 {
        let n = left.min(block.len());
        file.read_exact(&mut block[..n])
            .map_err(|e| format!("cannot read {name}: {e}"))?;
        let (chunks, _) = block[..n].as_chunks::<4>();
        out.extend(chunks.iter().map(|b| f32::from_le_bytes(*b)));
        left -= n;
    }
    Ok(out)
}

/// Little-endian bytes of float32 values.
pub fn f32s_to_bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Local change of a unit's weather on one day (land-use effects, `crate::landscape`): offsets of the
/// daily minimum and maximum temperature, K, and a precipitation multiplier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalAdjust {
    pub dt_min: f64,
    pub dt_max: f64,
    pub p_scale: f64,
}

impl Default for LocalAdjust {
    fn default() -> Self {
        Self {
            dt_min: 0.0,
            dt_max: 0.0,
            p_scale: 1.0,
        }
    }
}

/// Everything the season loop needs, read from a package directory.
pub struct Package {
    pub reaches: Vec<Reach>,
    pub geometry: Vec<UnitGeometry>,
    pub links: Vec<Link>,
    /// Unit at the catchment outlet (the gauge).
    pub outlet: usize,
    pub params: BasinParams,
    /// Aquifer parameters, `None` if the parameter file has none (lower-zone model).
    pub aquifer: Option<AquiferParams>,
    /// Karst parameters, `None` if the parameter file has none.
    pub karst: Option<KarstParams>,
    /// Velocity reference area of `params.txt` (see [`Parameters::velocity_reference_km2`]).
    pub velocity_reference_km2: Option<f64>,
    /// Muskingum-Cunge threshold of `params.txt` (see [`Parameters::channel_routing_km2`]).
    pub channel_routing_km2: Option<f64>,
    /// Local stores of `params.txt` (see [`Parameters::local_store`]).
    pub local_store: bool,
    /// Exponent of the local stores (see [`Parameters::local_store_exponent`]).
    pub local_store_exponent: f64,
    /// Parameter zones (a country model, see the module documentation); `None`: every unit uses
    /// `params`, `aquifer` and `karst`.
    pub zones: Option<Zones>,
    /// Owner of every unit (`owners.csv`); `None`: every unit belongs to the player.
    pub owners: Option<Owners>,
    /// Source of salt water per unit (`saline.csv`); empty without one.
    pub saline: Vec<Option<Saline>>,
    pub dates: Vec<Date>,
    /// Daily forcing, `[(day * units + unit) * VARIABLES + variable]`: precipitation (mm),
    /// t_min, t_max (degrees C), vapour pressure (kPa), solar radiation (MJ m-2) and
    /// wind at 2 m (m s-1).
    pub forcing: Vec<f32>,
    /// Mean elevation of every unit, m, the elevation of its Penman-Monteith PET.
    pub elevation_m: Vec<f64>,
    /// Mean latitude of every unit, degrees north.
    pub latitude_deg: Vec<f64>,
    /// Karst share of every unit, 0 to 1.
    pub karst_share: Vec<f64>,
    /// Share of every unit in the lithology classes with a percolation capacity of their own and
    /// their weighted capacity, mm/day (`unit_attributes.csv`, optional;
    /// `upstream_sim::land::blended_percolation`).
    pub percolation: Option<(Vec<f64>, Vec<f64>)>,
    /// Factor on the rain and snow corrections of every unit (optional column
    /// `precipitation_factor`; the regional water balance, `docs/modules/country.md`, 1.3).
    pub precipitation_factor: Option<Vec<f64>>,
    /// Height bands of every unit for snow and rain (`height_bands.csv`, optional;
    /// `upstream_sim::land::HeightBand`); `None`: every unit is one column at its mean height.
    pub height_bands: Option<Vec<Vec<land::HeightBand>>>,
    /// Map pattern of the aquifer per unit (`unit_geology.csv`: the mean log10 conductivity and
    /// specific yield of the lithology classes, NaN for a unit without mapped cells); `None` without
    /// the file or an aquifer table. The calibrations move it to their aquifer values.
    pub aquifer_pattern: Option<upstream_sim::basin::AquiferPattern>,
    /// Observed discharge at the outlet, m3/s per day; NaN where missing.
    pub observed_m3s: Vec<f64>,
    /// Rise of CO2 by calendar year of the weather days, `(year, ppm)`, for the stomatal effect on
    /// the reference evapotranspiration ([`pet::co2_resistance_ratio`], Yang et al. 2019): the CO2 of
    /// the game year minus the CO2 under which the day's weather was observed (the observed
    /// concentration of a record year; for generated days that of the generator's reference year).
    /// The calibrated model reproduces the record without a CO2 term, so the effect acts only on
    /// the departure from it, like the warming (`T_game - T_hist`): zero, and skipped, on every
    /// record day replayed in its own year. Set by the game for runs without the land-cover layer,
    /// which applies the effect per class itself. `None`: no effect.
    pub pet_co2_rise: Option<Vec<(i32, f64)>>,
    /// Start of the campaign in another year of the record (`start.rs`); `None`: its first spring.
    pub start: Option<crate::start::StartAt>,
    /// Terms of the reference evapotranspiration that depend only on the unit, filled by
    /// [`Package::forcing_from`]; not part of the package's data.
    pub sites: OnceLock<Vec<pet::Site>>,
}

impl Package {
    /// Loads the package from `dir`.
    pub fn load(dir: &Path) -> Result<Self, String> {
        Self::load_with_progress(dir, &crate::load_progress::Progress::none())
    }

    /// [`Package::load`] that reports reading the forcing to `progress` (stage "Reading the
    /// tables", up to 0.7 of it).
    pub fn load_with_progress(
        dir: &Path,
        progress: &crate::load_progress::Progress,
    ) -> Result<Self, String> {
        let read = |name: &str| {
            fs::read(dir.join(name))
                .map_err(|e| format!("cannot read {}: {e}", dir.join(name).display()))
        };
        let text = |name: &str| -> Result<String, String> {
            String::from_utf8(read(name)?).map_err(|e| format!("{name}: {e}"))
        };
        let manifest: Manifest =
            serde_json::from_slice(&read("basin.json")?).map_err(|e| format!("basin.json: {e}"))?;
        let (reaches, geometry, outlet) = parse_units(&text("units.csv")?)?;
        let links = parse_links(&text("links.csv")?, reaches.len())?;
        let parameters = parse_params(&text("params.txt")?)?;
        let dates = parse_dates(&text("dates.txt")?)?;
        let units = reaches.len();
        let zones = parse_zones(&text, &|name| dir.join(name).exists(), units)?;
        if zones
            .as_ref()
            .is_some_and(|z| z.params[0].aquifer.is_none() != parameters.aquifer.is_none())
        {
            return Err("zones.csv: the zones and params.txt need the same model parts".into());
        }
        let saline = if dir.join("saline.csv").exists() {
            parse_saline(&text("saline.csv")?, units)?
        } else {
            Vec::new()
        };
        let owners = if dir.join("owners.csv").exists() {
            Some(parse_owners(&text("owners.csv")?, units)?)
        } else {
            None
        };
        progress.within(0.05, || {
            format!(
                "weather of {units} units over {} days (forcing.f32)",
                dates.len()
            )
        });
        let forcing = read_f32s(&dir.join("forcing.f32"))?;
        progress.within(0.6, || {
            "unit attributes, geology and discharge record".into()
        });
        if forcing.len() != dates.len() * units * VARIABLES {
            return Err(format!(
                "forcing.f32 has {} values, expected {} days x {units} units x {VARIABLES} variables",
                forcing.len(),
                dates.len()
            ));
        }
        let attributes = Table::parse(&text("unit_attributes.csv")?, "unit_attributes.csv")?;
        if attributes.len() != units {
            return Err("unit_attributes.csv does not match units.csv".into());
        }
        let column = |name: &str| -> Result<Vec<f64>, String> {
            (0..units).map(|k| attributes.number(k, name)).collect()
        };
        let (elevation_m, latitude_deg, karst_share) = (
            column("elevation_m")?,
            column("latitude_deg")?,
            column("karst_share")?,
        );
        if karst_share.iter().any(|s| !(0.0..=1.0).contains(s)) {
            return Err("unit_attributes.csv: karst_share outside 0..1".into());
        }
        // Percolation of the listed lithology classes (optional columns).
        let percolation = match (
            attributes.column("percolation_share"),
            attributes.column("percolation_mm_day"),
        ) {
            (Ok(_), Ok(_)) => Some((column("percolation_share")?, column("percolation_mm_day")?)),
            _ => None,
        };
        let precipitation_factor = match attributes.column("precipitation_factor") {
            Ok(_) => Some(column("precipitation_factor")?),
            Err(_) => None,
        };
        if precipitation_factor
            .as_ref()
            .is_some_and(|f| f.iter().any(|f| !(0.1..=10.0).contains(f)))
        {
            return Err("unit_attributes.csv: precipitation_factor outside 0.1..10".into());
        }
        let height_bands = if dir.join("height_bands.csv").exists() {
            Some(
                land::parse_height_bands(&text("height_bands.csv")?, units)
                    .map_err(|e| format!("height_bands.csv: {e}"))?,
            )
        } else {
            None
        };
        let aquifer_pattern = if dir.join("unit_geology.csv").exists() {
            parse_aquifer_pattern(&text("unit_geology.csv")?, units)?
        } else {
            None
        };
        let observed = f32s_from_bytes(&read("discharge_m3s.f32")?)?;
        if observed.len() != dates.len() {
            return Err("discharge_m3s.f32 does not match dates.txt".into());
        }
        if manifest.units != units || manifest.outlet_unit != outlet || manifest.days != dates.len()
        {
            return Err("basin.json does not match the package files".into());
        }
        Ok(Self {
            reaches,
            geometry,
            links,
            outlet,
            params: parameters.basin,
            aquifer: parameters.aquifer,
            karst: parameters.karst,
            velocity_reference_km2: parameters.velocity_reference_km2,
            channel_routing_km2: parameters.channel_routing_km2,
            local_store: parameters.local_store,
            local_store_exponent: parameters.local_store_exponent,
            zones,
            owners,
            saline,
            dates,
            forcing,
            elevation_m,
            latitude_deg,
            karst_share,
            percolation,
            precipitation_factor,
            height_bands,
            aquifer_pattern,
            observed_m3s: observed.iter().map(|&v| f64::from(v)).collect(),
            pet_co2_rise: None,
            start: None,
            sites: Default::default(),
        })
    }

    /// Number of unit catchments.
    pub fn units(&self) -> usize {
        self.reaches.len()
    }

    /// Total catchment area, km2.
    pub fn area_km2(&self) -> f64 {
        self.reaches.iter().map(|r| r.area_km2).sum()
    }

    /// Upstream area of every unit (its own area plus all units draining into it), km2.
    pub fn upstream_km2(&self) -> Vec<f64> {
        upstream_areas(&self.reaches)
    }

    /// Land, routing, aquifer and karst parameters of unit `u` (its zone's, else the package's).
    pub fn unit_params(
        &self,
        u: usize,
    ) -> (&BasinParams, Option<&AquiferParams>, Option<&KarstParams>) {
        match &self.zones {
            Some(z) => {
                let p = &z.params[z.unit_zone[u]];
                (&p.basin, p.aquifer.as_ref(), p.karst.as_ref())
            }
            None => (&self.params, self.aquifer.as_ref(), self.karst.as_ref()),
        }
    }

    /// Model forcing of every unit on day index `day`: precipitation, mean temperature
    /// and FAO-56 Penman-Monteith reference evapotranspiration, computed per unit from
    /// its weather, elevation and latitude ([`pet::penman_monteith`]).
    pub fn forcing(&self, day: usize) -> Vec<Forcing> {
        let n = self.units();
        self.forcing_from(
            &self.forcing[day * n * VARIABLES..(day + 1) * n * VARIABLES],
            self.dates[day].day_of_year(),
            self.pet_co2_rise(self.dates[day].year),
        )
    }

    /// [`Package::forcing`] with a local adjustment of every unit (`adjust[u]`, the land-use effects of
    /// `crate::landscape`): the minimum and maximum temperature are shifted before the reference
    /// evapotranspiration is computed (the vapour pressure is kept), the precipitation is multiplied.
    pub fn forcing_adjusted(&self, day: usize, adjust: &[LocalAdjust]) -> Vec<Forcing> {
        let n = self.units();
        let mut values = self.forcing[day * n * VARIABLES..(day + 1) * n * VARIABLES].to_vec();
        for (u, a) in adjust.iter().enumerate().take(n) {
            let v = &mut values[u * VARIABLES..(u + 1) * VARIABLES];
            v[0] = (f64::from(v[0]) * a.p_scale).max(0.0) as f32;
            v[1] = (f64::from(v[1]) + a.dt_min) as f32;
            v[2] = (f64::from(v[2]) + a.dt_max) as f32;
        }
        self.forcing_from(
            &values,
            self.dates[day].day_of_year(),
            self.pet_co2_rise(self.dates[day].year),
        )
    }

    /// The forcing of day index `day` after `warm` changed its weather values
    /// (`units x VARIABLES`), with the rise of CO2 `co2_rise_ppm` (the preview weather,
    /// `crate::preview_weather`).
    pub(crate) fn forcing_warmed(
        &self,
        day: usize,
        co2_rise_ppm: Option<f64>,
        warm: impl FnOnce(&mut [f32]),
    ) -> Vec<Forcing> {
        let per_day = self.units() * VARIABLES;
        let mut values = self.forcing[day * per_day..(day + 1) * per_day].to_vec();
        warm(&mut values);
        self.forcing_from(&values, self.dates[day].day_of_year(), co2_rise_ppm)
    }

    /// Rise of CO2 for the weather days of `year`, ppm: the value of [`Package::pet_co2_rise`] for the
    /// year (exactly), linear between its years, constant outside; `None` without a series.
    pub fn pet_co2_rise(&self, year: i32) -> Option<f64> {
        let series = self.pet_co2_rise.as_ref()?;
        let (&(y0, p0), &(y1, p1)) = (series.first()?, series.last()?);
        if year <= y0 {
            return Some(p0);
        }
        if year >= y1 {
            return Some(p1);
        }
        let k = series.iter().position(|&(y, _)| y >= year)?;
        if series[k].0 == year {
            return Some(series[k].1);
        }
        let ((ya, pa), (yb, pb)) = (series[k - 1], series[k]);
        Some(pa + (pb - pa) * f64::from(year - ya) / f64::from(yb - ya))
    }

    /// [`Package::forcing`] for the weather values of one day that is not stored in the package
    /// (`units x VARIABLES` values in package order) on day of year `doy`: the preview ensembles
    /// of generated or warmed weather use it. `co2_rise_ppm` is the rise of CO2 against the conditions
    /// the weather was observed in (see [`Package::pet_co2_rise`]; `None` or 0: no effect): the reference
    /// evapotranspiration is multiplied by [`pet::co2_resistance_ratio`] at `CO2_REFERENCE_PPM` plus
    /// the rise (the factor depends on the difference only) with the day's mean temperature, the
    /// unit's pressure and wind, the factor of the offline runs (`upstream-cli basin --pet-co2`).
    pub fn forcing_from(
        &self,
        values: &[f32],
        doy: u32,
        co2_rise_ppm: Option<f64>,
    ) -> Vec<Forcing> {
        let n = self.units();
        let site = |u: usize| pet::Site::new(self.latitude_deg[u], self.elevation_m[u]);
        let sites = self.sites.get_or_init(|| (0..n).map(site).collect());
        let day = pet::SunDay::new(doy);
        (0..n)
            .map(|u| {
                let v = |k: usize| f64::from(values[u * VARIABLES + k]);
                let site = match sites.get(u) {
                    Some(s) if s.is_at(self.latitude_deg[u], self.elevation_m[u]) => *s,
                    _ => site(u),
                };
                let weather = pet::DailyWeather {
                    t_min_c: v(1),
                    t_max_c: v(2),
                    vapour_pressure_kpa: v(3),
                    solar_radiation_mj: v(4),
                    wind_2m_ms: v(5),
                    elevation_m: self.elevation_m[u],
                };
                let temperature = 0.5 * (v(1) + v(2));
                let hargreaves = self
                    .zones
                    .as_ref()
                    .is_some_and(|z| z.hargreaves[z.unit_zone[u]]);
                let mut et0 = if hargreaves {
                    pet::hargreaves(v(1), v(2), self.latitude_deg[u], doy)
                } else {
                    pet::penman_monteith_at(&weather, &site, &day)
                };
                if let Some(rise) = co2_rise_ppm.filter(|r| *r != 0.0) {
                    et0 *= pet::co2_resistance_ratio(
                        temperature,
                        site.pressure_kpa,
                        v(5),
                        pet::CO2_REFERENCE_PPM + rise,
                        pet::CO2_REFERENCE_PPM,
                        pet::CO2_SLOPE_PER_PPM,
                    );
                }
                Forcing {
                    precipitation: v(0),
                    temperature,
                    pet: et0,
                }
            })
            .collect()
    }

    /// Appends consecutive days after the last one (a continuation of the record, see
    /// [`crate::time`]): `values` holds `days x units x VARIABLES` values; there is no observed
    /// discharge for them.
    pub fn append_days(&mut self, first: Date, values: &[f32]) -> Result<(), String> {
        let per_day = self.units() * VARIABLES;
        if values.is_empty() || !values.len().is_multiple_of(per_day) {
            return Err("appended weather does not match the units".into());
        }
        if self.dates.last().map(|d| d.next_day()) != Some(first) {
            return Err(format!("appended days must start the day after {first}"));
        }
        let days = values.len() / per_day;
        let mut date = first;
        for _ in 0..days {
            self.dates.push(date);
            self.observed_m3s.push(f64::NAN);
            date = date.next_day();
        }
        self.forcing.extend_from_slice(values);
        Ok(())
    }

    /// The same package with other days (a trial run, `game/fork.rs`): everything but the weather, whose size is most of it.
    pub(crate) fn with_days(
        &self,
        dates: Vec<Date>,
        forcing: Vec<f32>,
        observed_m3s: Vec<f64>,
    ) -> Self {
        Self {
            dates,
            forcing,
            observed_m3s,
            reaches: self.reaches.clone(),
            geometry: self.geometry.clone(),
            links: self.links.clone(),
            outlet: self.outlet,
            params: self.params.clone(),
            aquifer: self.aquifer.clone(),
            karst: self.karst.clone(),
            velocity_reference_km2: self.velocity_reference_km2,
            channel_routing_km2: self.channel_routing_km2,
            local_store: self.local_store,
            local_store_exponent: self.local_store_exponent,
            zones: self.zones.clone(),
            owners: self.owners.clone(),
            saline: self.saline.clone(),
            elevation_m: self.elevation_m.clone(),
            latitude_deg: self.latitude_deg.clone(),
            karst_share: self.karst_share.clone(),
            percolation: self.percolation.clone(),
            precipitation_factor: self.precipitation_factor.clone(),
            height_bands: self.height_bands.clone(),
            aquifer_pattern: self.aquifer_pattern.clone(),
            pet_co2_rise: self.pet_co2_rise.clone(),
            start: self.start,
            sites: Default::default(),
        }
    }

    /// [`Package::forcing`] for a range of day indices.
    pub fn forcing_days(&self, days: std::ops::Range<usize>) -> Vec<Vec<Forcing>> {
        days.map(|d| self.forcing(d)).collect()
    }
}

/// Parses `dates.txt`; the dates must be consecutive calendar days.
pub fn parse_dates(text: &str) -> Result<Vec<Date>, String> {
    let dates = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(Date::parse)
        .collect::<Result<Vec<_>, _>>()?;
    if dates.is_empty() {
        return Err("dates.txt is empty".into());
    }
    if let Some(w) = dates.windows(2).find(|w| w[0].next_day() != w[1]) {
        return Err(format!("forcing gap between {} and {}", w[0], w[1]));
    }
    Ok(dates)
}

/// Days at the end of the weather that a save keeps: the next day reads the day before it.
const SAVED_DAYS: usize = 2;

/// What a save keeps of a package: how far generated weather has extended the record, and its
/// last days. The earlier generated days are not read again (they come back as NaN).
#[derive(Serialize, Deserialize)]
pub struct PackageDays {
    days: usize,
    last: Date,
    /// Weather of the last [`SAVED_DAYS`] days (days x units x variables).
    tail: Vec<f32>,
}

impl upstream_sim::snapshot::Snapshot for Package {
    type Ref<'a> = PackageDays;
    type Owned = PackageDays;

    fn capture(&self) -> PackageDays {
        // Without `..`: decide for every new field whether the game changes it.
        let Self {
            dates,
            forcing,
            observed_m3s: _,
            reaches: _,
            geometry: _,
            links: _,
            outlet: _,
            params: _,
            aquifer: _,
            karst: _,
            velocity_reference_km2: _,
            channel_routing_km2: _,
            local_store: _,
            local_store_exponent: _,
            zones: _,
            owners: _,
            saline: _,
            elevation_m: _,
            latitude_deg: _,
            karst_share: _,
            percolation: _,
            precipitation_factor: _,
            height_bands: _,
            aquifer_pattern: _,
            pet_co2_rise: _,
            start: _,
            sites: _,
        } = self;
        let per_day = self.units() * VARIABLES;
        PackageDays {
            days: dates.len(),
            last: *dates.last().expect("a package has forcing days"),
            tail: forcing[forcing.len().saturating_sub(SAVED_DAYS * per_day)..].to_vec(),
        }
    }

    fn restore(&mut self, saved: PackageDays) -> Result<(), String> {
        let own = self.dates.len();
        if saved.days < own {
            return Err(format!(
                "the weather record has {own} days, the save was made with {}",
                saved.days
            ));
        }
        let mut day = *self.dates.last().ok_or("no forcing days")?;
        if saved.days == own {
            return if day == saved.last {
                Ok(())
            } else {
                Err("the weather record covers other dates than in the save".into())
            };
        }
        let per_day = self.units() * VARIABLES;
        let total = saved.days * per_day;
        if saved.tail.len() > total - self.forcing.len()
            || !saved.tail.len().is_multiple_of(per_day)
        {
            return Err("the saved weather days do not fit the package".into());
        }
        for _ in own..saved.days {
            day = day.next_day();
            self.dates.push(day);
        }
        if day != saved.last {
            return Err("the weather record ends on another date than in the save".into());
        }
        self.forcing.resize(total - saved.tail.len(), f32::NAN);
        self.forcing.extend_from_slice(&saved.tail);
        self.observed_m3s.resize(saved.days, f64::NAN);
        Ok(())
    }

    fn fixed(&self, path: &str, out: &mut Vec<(String, u64)>) {
        use upstream_sim::snapshot::debug_hash;
        let mut add = |name: &str, hash: u64| out.push((format!("{path}.{name}"), hash));
        add("reaches", debug_hash(&self.reaches));
        add("links", debug_hash(&self.links));
        add("params", debug_hash(&self.params));
        add("aquifer", debug_hash(&self.aquifer));
        add("karst", debug_hash(&self.karst));
        add("zones", debug_hash(&self.zones));
        add("owners", debug_hash(&self.owners));
        add("saline", debug_hash(&self.saline));
        add("elevation_m", debug_hash(&self.elevation_m));
        add("karst_share", debug_hash(&self.karst_share));
        add("percolation", debug_hash(&self.percolation));
        // Only a package with the column hashes it: the keys of the others stay as they are.
        if self.precipitation_factor.is_some() {
            add(
                "precipitation_factor",
                debug_hash(&self.precipitation_factor),
            );
        }
        // The same for the height bands and the exponent of the local stores.
        if self.height_bands.is_some() {
            add("height_bands", debug_hash(&self.height_bands));
        }
        if self.local_store_exponent > 0.0 {
            add(
                "local_store_exponent",
                debug_hash(&self.local_store_exponent),
            );
        }
        add("aquifer_pattern", debug_hash(&self.aquifer_pattern));
        add("pet_co2_rise", debug_hash(&self.pet_co2_rise));
        add("start", debug_hash(&self.start));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNITS: &str = "unit,downstream,cells,area_km2,upstream_km2,reach_length_km,mean_elevation_m,outlet_row,outlet_col,outlet_elevation_m\n\
        0,1,10,4.0,4.0,2.0,900.0,0,0,700.0\n1,-1,10,6.0,10.0,1.0,700.0,0,0,500.0\n";

    #[test]
    fn units_give_reaches_geometry_and_outlet() {
        let (reaches, geometry, outlet) = parse_units(UNITS).unwrap();
        assert_eq!(outlet, 1);
        assert_eq!(reaches[0].downstream, Some(1));
        assert_eq!(reaches[1].downstream, None);
        assert_eq!(geometry[0].outlet_elevation_m, 700.0);
        assert!(parse_units(&UNITS.replace("0,1,10", "0,5,10")).is_err());
    }

    #[test]
    fn several_outlets_take_the_largest_river() {
        // Unit 0 drains alone off the network; units 1 and 2 form the larger river.
        let text = "unit,downstream,cells,area_km2,upstream_km2,reach_length_km,mean_elevation_m,outlet_row,outlet_col,outlet_elevation_m\n\
            0,-1,10,5.0,5.0,2.0,900.0,0,0,700.0\n1,2,10,4.0,4.0,1.0,700.0,0,0,500.0\n2,-1,10,3.0,7.0,1.0,600.0,0,0,400.0\n";
        let (_, _, outlet) = parse_units(text).unwrap();
        assert_eq!(outlet, 2);
    }

    /// The optional columns of `zones.csv`: the aquifer level of a donor's catchment and the
    /// velocity reference area; empty cells and older files give `None`.
    #[test]
    fn zones_read_the_aquifer_level_and_the_velocity_reference() {
        let files: BTreeMap<&str, String> = [
            (
                "zones.csv",
                "zone,params,pet,aquifer_level_log10_k,aquifer_level_porosity,velocity_reference_km2\n\
                 donor,zones/a.txt,pm,-5.5,0.08,506.9\nzone,zones/a.txt,pm,,,100\n"
                    .to_string(),
            ),
            ("unit_zones.csv", "unit,zone\n0,donor\n1,zone\n".to_string()),
            ("zones/a.txt", "velocity_ms = 1.0\n".to_string()),
        ]
        .into_iter()
        .collect();
        let text = |name: &str| files.get(name).cloned().ok_or(format!("no {name}"));
        let has = |name: &str| files.contains_key(name);
        let z = parse_zones(&text, &has, 2).unwrap().unwrap();
        assert_eq!(
            z.aquifer_levels,
            vec![
                Some(upstream_sim::basin::PatternLevel {
                    log10_conductivity_ms: -5.5,
                    porosity: 0.08,
                    log10_range: None,
                    porosity_range: None,
                }),
                None
            ]
        );
        assert_eq!(z.velocity_reference_km2, vec![Some(506.9), Some(100.0)]);
    }

    /// Units without a mapped lithology cell get no pattern value (their set's calibrated values).
    #[test]
    fn aquifer_pattern_leaves_unmapped_units_open() {
        let text = "unit,dominant_class,dominant_fraction,log10_conductivity_ms,specific_yield\n\
                    0,4,0.8,-4.2,0.12\n1,255,0.0,0.0,0.0\n";
        let p = parse_aquifer_pattern(text, 2).unwrap().unwrap();
        assert_eq!(p.log10_conductivity_ms[0], -4.2);
        assert!(p.log10_conductivity_ms[1].is_nan() && p.porosity[1].is_nan());
        let none = "unit,dominant_class,dominant_fraction,log10_conductivity_ms,specific_yield\n\
                    0,255,0.0,0.0,0.0\n1,255,0.0,0.0,0.0\n";
        assert!(parse_aquifer_pattern(none, 2).unwrap().is_none());
        assert!(p.specific_yield_range.is_none());
        // With the range columns every mapped unit carries its lithology's range.
        let ranged = "unit,dominant_class,dominant_fraction,log10_conductivity_ms,specific_yield,specific_yield_min,specific_yield_max\n\
                      0,4,0.8,-4.2,0.12,0.06,0.25\n1,255,0.0,0.0,0.0,nan,nan\n";
        let r = parse_aquifer_pattern(ranged, 2).unwrap().unwrap();
        let ranges = r.specific_yield_range.unwrap();
        assert_eq!(ranges[0], (0.06, 0.25));
        assert!(ranges[1].0.is_nan());
    }

    #[test]
    fn zones_give_every_unit_its_parameters() {
        let files: BTreeMap<&str, String> = [
            (
                "zones.csv",
                "zone,params,pet\nlow,zones/low.txt,pm\nhigh,zones/high.txt,hargreaves\n"
                    .to_string(),
            ),
            ("unit_zones.csv", "unit,zone\n0,high\n1,low\n".to_string()),
            (
                "zones/low.txt",
                "field_capacity = 300\nvelocity_ms = 1.0\n".to_string(),
            ),
            (
                "zones/high.txt",
                "field_capacity = 80\nvelocity_ms = 2.0\n".to_string(),
            ),
        ]
        .into_iter()
        .collect();
        let text = |name: &str| files.get(name).cloned().ok_or(format!("no {name}"));
        let has = |name: &str| files.contains_key(name);
        let z = parse_zones(&text, &has, 2).unwrap().unwrap();
        assert_eq!(z.unit_zone, vec![1, 0]);
        assert_eq!(z.params[z.unit_zone[0]].basin.land.field_capacity, 80.0);
        assert!(z.hargreaves[z.unit_zone[0]] && !z.hargreaves[z.unit_zone[1]]);
        // A unit without a zone is refused.
        let short = |name: &str| {
            if name == "unit_zones.csv" {
                Ok("unit,zone\n0,high\n".to_string())
            } else {
                text(name)
            }
        };
        assert!(parse_zones(&short, &has, 2).is_err());
        // No zones.csv: no zones.
        assert!(parse_zones(&text, &|_| false, 2).unwrap().is_none());
    }

    #[test]
    fn saline_units_are_read_and_checked() {
        let s = parse_saline("unit,kind\n2,sea\n0,brackish\n", 3).unwrap();
        assert_eq!(s, vec![Some(Saline::Brackish), None, Some(Saline::Sea)]);
        assert!(parse_saline("unit,kind\n3,sea\n", 3).is_err());
        assert!(parse_saline("unit,kind\n1,lake\n", 3).is_err());
    }

    #[test]
    fn owners_mark_foreign_units_and_are_checked() {
        let o = parse_owners("unit,owner,neighbour\n1,DEU,germany\n0,AUT,\n", 2).unwrap();
        assert_eq!(o.neighbour, vec![None, Some("germany".to_string())]);
        assert_eq!(o.country, vec!["AUT".to_string(), "DEU".to_string()]);
        assert!(o.has_foreign());
        // Out of range, twice, missing, bad number, missing column.
        let err = |t: &str| parse_owners(t, 2).unwrap_err();
        assert!(err("unit,owner,neighbour\n0,AUT,\n2,DEU,germany\n").contains("out of range"));
        assert!(err("unit,owner,neighbour\n0,AUT,\n0,AUT,\n").contains("twice"));
        assert!(err("unit,owner,neighbour\n0,AUT,\n").contains("does not list unit 1"));
        assert!(err("unit,owner,neighbour\nx,AUT,\n1,AUT,\n").contains("bad unit"));
        assert!(err("unit,owner\n0,AUT\n1,AUT\n").contains("neighbour"));
        // Only own units: nothing foreign.
        assert!(
            !parse_owners("unit,owner,neighbour\n0,AUT,\n1,AUT,\n", 2)
                .unwrap()
                .has_foreign()
        );
    }

    /// Two-unit package with six forcing variables for one day; unit 1 is higher and
    /// further north than unit 0.
    fn small_package() -> Package {
        let (reaches, geometry, outlet) = parse_units(UNITS).unwrap();
        Package {
            reaches,
            geometry,
            links: Vec::new(),
            outlet,
            params: parse_params("velocity_ms = 1\n").unwrap().basin,
            aquifer: None,
            karst: None,
            dates: vec![Date::new(2000, 7, 1)],
            // precipitation, t_min, t_max, vapour pressure, radiation, wind per unit.
            forcing: vec![
                3.0, 12.0, 24.0, 1.25, 22.0, 2.0, //
                1.0, 12.0, 24.0, 1.25, 22.0, 2.0,
            ],
            elevation_m: vec![200.0, 2000.0],
            latitude_deg: vec![30.0, 60.0],
            karst_share: vec![0.0, 0.5],
            percolation: None,
            precipitation_factor: None,
            height_bands: None,
            observed_m3s: vec![5.0],
            zones: None,
            owners: None,
            saline: Vec::new(),
            velocity_reference_km2: None,
            channel_routing_km2: None,
            local_store: false,
            local_store_exponent: 0.0,
            aquifer_pattern: None,
            pet_co2_rise: None,
            start: None,
            sites: Default::default(),
        }
    }

    #[test]
    fn upstream_area_accumulates_along_the_network() {
        assert_eq!(small_package().upstream_km2(), vec![4.0, 10.0]);
    }

    #[test]
    fn pet_is_penman_monteith_per_unit_elevation_and_latitude() {
        let package = small_package();
        let f = package.forcing(0);
        assert_eq!(f.len(), 2);
        let doy = package.dates[0].day_of_year();
        for (u, forcing) in f.iter().enumerate() {
            let weather = pet::DailyWeather {
                t_min_c: 12.0,
                t_max_c: 24.0,
                vapour_pressure_kpa: 1.25,
                solar_radiation_mj: 22.0,
                wind_2m_ms: 2.0,
                elevation_m: package.elevation_m[u],
            };
            let expected = pet::penman_monteith(&weather, package.latitude_deg[u], doy);
            assert!((forcing.pet - expected).abs() < 1e-12, "unit {u}");
            assert!((forcing.temperature - 18.0).abs() < 1e-12);
            assert!(forcing.pet > 0.0);
        }
        assert_eq!((f[0].precipitation, f[1].precipitation), (3.0, 1.0));
        // Same weather, different elevation and latitude: different PET.
        assert!(
            (f[0].pet - f[1].pet).abs() > 0.05,
            "{} {}",
            f[0].pet,
            f[1].pet
        );
        assert_eq!(package.forcing_days(0..1).len(), 1);
    }

    #[test]
    fn karst_parameters_come_with_the_aquifer() {
        let aquifer = "log10_conductivity_ms = -5\nspecific_yield = 0.01\nthickness_m = 30\n\
                       drain_time_days = 20\n";
        let karst = "conduit_fraction = 0.7\nconduit_k_days = 1.5\nmatrix_k_days = 50\n";
        let p = parse_params(&format!("velocity_ms = 1\n{aquifer}{karst}")).unwrap();
        let k = p.karst.unwrap();
        assert_eq!(
            (k.conduit_fraction, k.conduit_k_days, k.matrix_k_days),
            (0.7, 1.5, 50.0)
        );
        assert!(
            parse_params(&format!("velocity_ms = 1\n{aquifer}"))
                .unwrap()
                .karst
                .is_none()
        );
        // Karst without the aquifer, or with a missing parameter, is rejected.
        assert!(parse_params(&format!("velocity_ms = 1\n{karst}")).is_err());
        assert!(
            parse_params(&format!(
                "velocity_ms = 1\n{aquifer}conduit_fraction = 0.5\n"
            ))
            .is_err()
        );
    }

    #[test]
    fn links_are_range_checked() {
        let ok = "a,b,width_m,distance_m\n0,1,100,200\n";
        assert_eq!(parse_links(ok, 2).unwrap()[0].width_m, 100.0);
        assert!(parse_links("a,b,width_m,distance_m\n0,2,1,1\n", 2).is_err());
    }

    #[test]
    fn params_default_the_missing_rain_correction() {
        let text = "snow_correction = 1.4\nvelocity_ms = 0.5\nlog10_conductivity_ms = -5.0\n\
                    specific_yield = 0.01\nthickness_m = 30\ndrain_time_days = 20\n";
        let parsed = parse_params(text).unwrap();
        let (p, a) = (parsed.basin, parsed.aquifer);
        assert_eq!(p.land.snow_correction, 1.4);
        assert_eq!(p.land.rain_correction, 1.0);
        assert_eq!(p.velocity_ms, 0.5);
        let a = a.unwrap();
        assert!((a.conductivity_ms - 1e-5).abs() < 1e-18);
        assert_eq!(a.thickness_m, 30.0);
    }

    #[test]
    fn soil_frost_switch_in_the_params_file() {
        let off = parse_params("velocity_ms = 1.0\n").unwrap();
        assert!(off.basin.land.frost.is_none());
        let on = parse_params("velocity_ms = 1.0\nsoil_frost = 1\n").unwrap();
        assert!(on.basin.land.frost.is_some());
        let zero = parse_params("velocity_ms = 1.0\nsoil_frost = 0\n").unwrap();
        assert!(zero.basin.land.frost.is_none());
        let default = parse_params("velocity_ms = 1.0\nsoil_frost = 1\n").unwrap();
        assert_eq!(default.basin.land.frost, Some(land::FrostParams::default()));
        let band = parse_params(
            "velocity_ms = 1.0\nsoil_frost = 1\nsoil_frost_band_lo = 16.5\nsoil_frost_band_hi = 43.5\n",
        )
        .unwrap();
        let f = band.basin.land.frost.unwrap();
        assert_eq!((f.thawed_below, f.frozen_above), (16.5, 43.5));
        assert_eq!(f.decay, land::FrostParams::default().decay);
        assert!(
            parse_params("soil_frost = 1\nsoil_frost_band_lo = 50\nsoil_frost_band_hi = 40\n")
                .is_err()
        );
    }

    #[test]
    fn channel_routing_threshold_in_the_params_file() {
        let off = parse_params("velocity_ms = 1.0\n").unwrap();
        assert_eq!(off.channel_routing_km2, None);
        let on = parse_params("velocity_ms = 1.0\nchannel_routing_km2 = 2500\n").unwrap();
        assert_eq!(on.channel_routing_km2, Some(2500.0));
        let zero = parse_params("velocity_ms = 1.0\nchannel_routing_km2 = 0\n").unwrap();
        assert_eq!(zero.channel_routing_km2, None);
    }

    #[test]
    fn soil_layers_switch_in_the_params_file() {
        // Without the switch the calibrated values alone change nothing: the single store stays.
        let off = parse_params("velocity_ms = 1.0\ntopsoil_share = 0.2\n").unwrap();
        assert!(off.basin.land.layers.is_none());
        let on = parse_params(
            "velocity_ms = 1.0\nsoil_layers = 1\ntopsoil_share = 0.2\ninfiltration_capacity_mm = 80\n",
        )
        .unwrap();
        let layers = on.basin.land.layers.unwrap();
        assert_eq!(layers.topsoil_share, 0.2);
        assert_eq!(layers.infiltration_capacity_mm, 80.0);
        assert_eq!(
            layers.uptake_critical,
            upstream_sim::soil::SoilLayers::default().uptake_critical
        );
        assert_eq!(layers.saturation_runoff_share, 0.0);
        let share =
            parse_params("velocity_ms = 1.0\nsoil_layers = 1\nsaturation_runoff_share = 0.25\n")
                .unwrap();
        let layers = share.basin.land.layers.unwrap();
        assert_eq!(layers.saturation_runoff_share, 0.25);
    }

    #[test]
    fn glacier_names_of_a_calibrated_file_are_accepted() {
        let text = "velocity_ms = 1.0\nice_degree_day_factor = 6.8\nglacier_snow_degree_day_factor = 3.7\n\
                    glacier_precip_gradient = 0.0003\nglacier_firn = 1\nglacier_radiation = 0\n";
        assert!(parse_params(text).is_ok());
        // The radiation model and its options are read by the game's glacier layer.
        assert!(
            parse_params(
                "velocity_ms = 1.0\nglacier_radiation = 1\nice_temp_factor = 1.1\n\
                 ice_shortwave_factor = 2.2\nglacier_snow_radiation = 1\nglacier_terrain = 1\n\
                 glacier_thickness_slope = 1\nglacier_ice_albedo = 0.23\n"
            )
            .is_ok()
        );
        assert!(parse_params("velocity_ms = 1.0\nglacier_unknown = 1\n").is_err());
        // A file fitted with an observed albedo series parses; the landscape refuses it when the
        // package lacks glaciers/ice-albedo.csv (landscape.rs).
        assert!(parse_params("velocity_ms = 1.0\nglacier_albedo_weight = 0.5\n").is_ok());
    }

    #[test]
    fn params_without_aquifer_and_bad_names() {
        let a = parse_params("velocity_ms = 1.0\n").unwrap().aquifer;
        assert!(a.is_none());
        assert!(parse_params("velocity_ms = 1.0\nfoo = 2\n").is_err());
        assert!(parse_params("snow_correction = 1.0\n").is_err());
        assert!(parse_params("velocity_ms = 1\nlog10_conductivity_ms = -5\n").is_err());
    }

    #[test]
    fn dates_must_be_consecutive() {
        assert_eq!(
            parse_dates("2000-02-28\n2000-02-29\n2000-03-01\n")
                .unwrap()
                .len(),
            3
        );
        assert!(parse_dates("2000-01-01\n2000-01-03\n").is_err());
    }

    #[test]
    fn float_buffers_round_trip() {
        let v = [1.5_f32, f32::NAN, -2.0];
        let back = f32s_from_bytes(&f32s_to_bytes(&v)).unwrap();
        assert_eq!(back[0], 1.5);
        assert!(back[1].is_nan());
        assert!(f32s_from_bytes(&[0, 1, 2]).is_err());
    }
}
