//! Region table of lakes and reservoirs: derivation of model parameters from open data,
//! snapping to the unit network and placement in a basin by construction year.
//!
//! Data flow (see `docs/modules/lakes.md`, "Water bodies from data"):
//!
//! 1. `pipeline/waterbodies_candidates.py` converts the region's data sources (named in
//!    `regions/<country>/region.toml`: HydroLAKES, Global Dam Watch, GLOBathy) to a
//!    candidate table ([`Candidate`]): area, volume, depth, mean flow, kind, purpose, year,
//!    outlet position on the terrain grid. Format conversion only.
//! 2. `upstream-cli waterbodies` ([`snap_to_unit`], [`derive`]) snaps each outlet to a unit of
//!    the river network and derives the model parameters from the candidate and the
//!    defaults ([`Defaults`], `regions/common/waterbodies.toml` plus an optional region
//!    layer). The result is the region table of [`Record`]s, which a person may edit.
//! 3. [`WaterbodySchedule`] places the records in a [`Basin`] from their construction
//!    year: natural lakes and dams built before the run start exist from day one (reservoirs
//!    part full), later dams appear empty in their year and fill from their inflow.
//!
//! Parameter derivation (all values of the defaults are inputs, not region constants):
//!
//! - Lake: HydroLAKES volume `V` and area `A` are the values at the outlet sill, so the
//!   sill lies at the maximum depth. The shape is the power law of [`Bathymetry`] with
//!   exponent `p = Hmax / Hmean - 1` where `Hmean = V / A` and `Hmax` is the GLOBathy
//!   maximum depth (Khazaei et al. 2022, Scientific Data 9, 1); without it the default
//!   area-volume exponent is used. The weir width follows from the long-term mean outflow
//!   `Q` and a design head `h` above the sill at that flow: `L = Q / (C h^1.5)`
//!   (rating `Q = C L H^1.5`, `C = (2/3) Cd sqrt(2 g)`, Chow 1959).
//! - Reservoir: capacity from Global Dam Watch (Lehner et al. 2024, Earth System Science
//!   Data 16, 3115), dead storage and sedimentation as fractions, minimum release a fraction of the
//!   mean inflow (Tennant 1976: 10 % of the mean flow is the minimum for survival habitat),
//!   maximum release a multiple of it. Rule curve by purpose from the defaults; a reservoir whose
//!   degree of regulation `V / (Q yr)` is below a threshold is treated as run of river (almost
//!   full all year).

use std::collections::BTreeMap;

use crate::basin::Basin;
use crate::lakes::{
    Bathymetry, Lake, LakeParams, ReleasePolicy, Reservoir, ReservoirParams, RuleCurve, Waterbody,
    weir_coefficient,
};
use crate::terrain::Grid;

const YEAR_S: f64 = 365.25 * 86_400.0;

/// Natural lake (also a lake with a regulating weir) or reservoir behind a dam.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Lake,
    Reservoir,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Lake => "lake",
            Kind::Reservoir => "reservoir",
        }
    }

    fn parse(s: &str) -> Result<Self, String> {
        match s {
            "lake" => Ok(Kind::Lake),
            "reservoir" => Ok(Kind::Reservoir),
            other => Err(format!("unknown water body kind {other:?}")),
        }
    }
}

/// Raw attributes of one water body from the data sources, before any model decision.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// `hydropower`, `irrigation`, `supply`, `flood_control`, `recreation`, `navigation`,
    /// `other` or `none` (natural lakes).
    pub purpose: String,
    pub source: String,
    /// Year the dam was built; `None` for natural lakes and unknown years.
    pub year: Option<i32>,
    pub area_m2: f64,
    /// Volume at the outlet sill (lake) or capacity at full supply level (reservoir), m3.
    pub volume_m3: f64,
    pub max_depth_m: Option<f64>,
    /// Long-term mean outflow, m3/s.
    pub mean_flow_m3s: f64,
    /// Catchment area at the outlet from the source data, km2 (guides the snapping).
    pub catchment_km2: f64,
    /// Outlet position on the terrain grid.
    pub row: usize,
    pub col: usize,
}

pub(crate) fn csv_rows(text: &str) -> Result<Vec<BTreeMap<String, String>>, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header: Vec<String> = lines
        .next()
        .ok_or("empty table")?
        .split(',')
        .map(|s| s.trim().to_string())
        .collect();
    lines
        .map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            if f.len() != header.len() {
                return Err(format!(
                    "row has {} fields, expected {}: {l}",
                    f.len(),
                    header.len()
                ));
            }
            Ok(header
                .iter()
                .cloned()
                .zip(f.iter().map(|s| s.trim().to_string()))
                .collect())
        })
        .collect()
}

pub(crate) fn num(row: &BTreeMap<String, String>, key: &str) -> Result<f64, String> {
    row.get(key)
        .ok_or(format!("missing column {key}"))?
        .parse()
        .map_err(|_| format!("bad number in column {key}: {:?}", row[key]))
}

pub(crate) fn opt(row: &BTreeMap<String, String>, key: &str) -> Option<f64> {
    row.get(key)
        .and_then(|v| v.parse().ok())
        .filter(|v: &f64| v.is_finite())
}

impl Candidate {
    /// Parses the candidate table written by `pipeline/waterbodies_candidates.py`.
    pub fn parse_table(text: &str) -> Result<Vec<Candidate>, String> {
        csv_rows(text)?
            .iter()
            .map(|r| {
                Ok(Candidate {
                    id: r["id"].clone(),
                    name: r["name"].clone(),
                    kind: Kind::parse(&r["kind"])?,
                    purpose: r["purpose"].clone(),
                    source: r["source"].clone(),
                    year: opt(r, "year").map(|y| y as i32).filter(|&y| y > 0),
                    area_m2: num(r, "area_km2")? * 1e6,
                    volume_m3: num(r, "volume_mm3")? * 1e6,
                    max_depth_m: opt(r, "max_depth_m").filter(|&d| d > 0.0),
                    mean_flow_m3s: opt(r, "mean_flow_m3s").unwrap_or(0.0),
                    catchment_km2: opt(r, "catchment_km2").unwrap_or(0.0),
                    row: num(r, "row")? as usize,
                    col: num(r, "col")? as usize,
                })
            })
            .collect()
    }
}

/// Defaults of the derivation, from `regions/common/waterbodies.toml` and an optional
/// region layer that overrides single keys.
#[derive(Clone, Debug, PartialEq)]
pub struct Defaults {
    table: toml::Table,
}

fn merge(base: &mut toml::Table, layer: toml::Table) {
    for (k, v) in layer {
        match (base.get_mut(&k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(l)) => merge(b, l),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

impl Defaults {
    /// Parses defaults from TOML layers; later layers override earlier ones key by key.
    pub fn from_layers(layers: &[&str]) -> Result<Self, String> {
        let mut table = toml::Table::new();
        for text in layers {
            merge(
                &mut table,
                text.parse::<toml::Table>().map_err(|e| e.to_string())?,
            );
        }
        Ok(Self { table })
    }

    pub fn value(&self, path: &str) -> Result<&toml::Value, String> {
        let mut v: Option<&toml::Value> = None;
        let mut table = &self.table;
        for key in path.split('.') {
            let next = table.get(key).ok_or(format!("defaults: missing {path}"))?;
            v = Some(next);
            if let toml::Value::Table(t) = next {
                table = t;
            }
        }
        v.ok_or(format!("defaults: missing {path}"))
    }

    /// Number at `path` (for example `lake.mean_head_m`).
    pub fn number(&self, path: &str) -> Result<f64, String> {
        match self.value(path)? {
            toml::Value::Float(f) => Ok(*f),
            toml::Value::Integer(i) => Ok(*i as f64),
            _ => Err(format!("defaults: {path} is not a number")),
        }
    }

    /// The twelve monthly target fractions of the rule curve of `purpose`
    /// (`rule_curve.<purpose>`), falling back to `rule_curve.other`.
    pub fn rule_curve(&self, purpose: &str) -> Result<[f64; 12], String> {
        let path = format!("rule_curve.{purpose}");
        let v = self
            .value(&path)
            .or_else(|_| self.value("rule_curve.other"))?;
        let toml::Value::Array(a) = v else {
            return Err("rule curve must be an array of 12 numbers".into());
        };
        let nums: Vec<f64> = a
            .iter()
            .filter_map(|x| x.as_float().or(x.as_integer().map(|i| i as f64)))
            .collect();
        nums.try_into()
            .map_err(|_| "rule curve must have 12 numbers".to_string())
    }
}

/// One row of the region table: a water body with its network position and parameters.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub purpose: String,
    pub source: String,
    /// Unit (reach) index in the catchment's network.
    pub unit: usize,
    /// Distance between the source outlet and the snapped cell, m.
    pub snap_m: f64,
    /// Upstream area at the snapped cell, km2.
    pub snapped_km2: f64,
    pub year: Option<i32>,
    pub area_m2: f64,
    /// Volume at the sill (lake) or at full supply level (reservoir), m3.
    pub volume_m3: f64,
    pub max_depth_m: f64,
    pub area_volume_exponent: f64,
    /// Lake: sill level above the lowest point, m, weir width, m, coefficient C.
    pub sill_level_m: f64,
    pub weir_width_m: f64,
    pub weir_c: f64,
    /// Reservoir only.
    pub dead_m3: f64,
    pub min_release_m3s: f64,
    pub max_release_m3s: f64,
    pub sedimentation_per_year: f64,
    pub rule_curve: [f64; 12],
    pub flood_release_days: f64,
    pub hedging_exponent: f64,
    /// Share of the live storage at the start of a run when the dam already exists.
    pub initial_fraction: f64,
    /// `true` if a larger water body in the same unit took the place (not placed).
    pub dropped: bool,
}

const COLUMNS: &str = "id,name,kind,purpose,source,unit,snap_m,snapped_km2,year,area_m2,volume_m3,max_depth_m,\
area_volume_exponent,sill_level_m,weir_width_m,weir_c,dead_m3,min_release_m3s,max_release_m3s,\
sedimentation_per_year,rule_curve,flood_release_days,hedging_exponent,initial_fraction,dropped";

impl Record {
    /// Table header line.
    pub fn header() -> &'static str {
        COLUMNS
    }

    /// One CSV line (commas in the name are replaced; the rule curve is `;` separated).
    pub fn to_csv(&self) -> String {
        let curve = self
            .rule_curve
            .iter()
            .map(|v| format!("{v:.3}"))
            .collect::<Vec<_>>()
            .join(";");
        format!(
            "{},{},{},{},{},{},{:.0},{:.2},{},{:.0},{:.0},{:.2},{:.4},{:.3},{:.3},{:.5},{:.0},{:.4},{:.3},{:.5},{curve},{:.1},{:.2},{:.2},{}",
            self.id,
            self.name.replace(',', " "),
            self.kind.name(),
            self.purpose,
            self.source,
            self.unit,
            self.snap_m,
            self.snapped_km2,
            self.year.map_or(String::new(), |y| y.to_string()),
            self.area_m2,
            self.volume_m3,
            self.max_depth_m,
            self.area_volume_exponent,
            self.sill_level_m,
            self.weir_width_m,
            self.weir_c,
            self.dead_m3,
            self.min_release_m3s,
            self.max_release_m3s,
            self.sedimentation_per_year,
            self.flood_release_days,
            self.hedging_exponent,
            self.initial_fraction,
            u8::from(self.dropped)
        )
    }

    /// Parses the region table (header plus one line per water body).
    pub fn parse_table(text: &str) -> Result<Vec<Record>, String> {
        csv_rows(text)?
            .iter()
            .map(|r| {
                let curve: Vec<f64> = r["rule_curve"]
                    .split(';')
                    .map(|v| {
                        v.parse()
                            .map_err(|_| format!("bad rule curve {:?}", r["rule_curve"]))
                    })
                    .collect::<Result<_, _>>()?;
                Ok(Record {
                    id: r["id"].clone(),
                    name: r["name"].clone(),
                    kind: Kind::parse(&r["kind"])?,
                    purpose: r["purpose"].clone(),
                    source: r["source"].clone(),
                    unit: num(r, "unit")? as usize,
                    snap_m: num(r, "snap_m")?,
                    snapped_km2: num(r, "snapped_km2")?,
                    year: opt(r, "year").map(|y| y as i32),
                    area_m2: num(r, "area_m2")?,
                    volume_m3: num(r, "volume_m3")?,
                    max_depth_m: num(r, "max_depth_m")?,
                    area_volume_exponent: num(r, "area_volume_exponent")?,
                    sill_level_m: num(r, "sill_level_m")?,
                    weir_width_m: num(r, "weir_width_m")?,
                    weir_c: num(r, "weir_c")?,
                    dead_m3: num(r, "dead_m3")?,
                    min_release_m3s: num(r, "min_release_m3s")?,
                    max_release_m3s: num(r, "max_release_m3s")?,
                    sedimentation_per_year: num(r, "sedimentation_per_year")?,
                    rule_curve: curve
                        .try_into()
                        .map_err(|_| "rule curve needs 12 values".to_string())?,
                    flood_release_days: num(r, "flood_release_days")?,
                    hedging_exponent: num(r, "hedging_exponent")?,
                    initial_fraction: num(r, "initial_fraction")?,
                    dropped: num(r, "dropped")? > 0.5,
                })
            })
            .collect()
    }

    fn bathymetry(&self) -> Bathymetry {
        Bathymetry::from_volume_area(self.volume_m3, self.area_m2, self.area_volume_exponent)
    }

    /// The model object. A dam that is built during the run starts at its dead storage
    /// (`at_start == false`); a lake or an existing dam starts at the sill level or at
    /// `initial_fraction` of its live storage.
    pub fn build(&self, at_start: bool) -> Waterbody {
        match self.kind {
            Kind::Lake => Waterbody::Lake(Lake::new(LakeParams {
                bathymetry: self.bathymetry(),
                sill_level_m: self.sill_level_m,
                weir_width_m: self.weir_width_m,
                weir_coefficient: self.weir_c,
            })),
            Kind::Reservoir => {
                let params = ReservoirParams {
                    capacity_m3: self.volume_m3,
                    dead_storage_m3: self.dead_m3,
                    bathymetry: self.bathymetry(),
                    min_release_m3s: self.min_release_m3s,
                    max_release_m3s: self.max_release_m3s,
                    sedimentation_per_year: self.sedimentation_per_year,
                    policy: ReleasePolicy::RuleCurve {
                        curve: RuleCurve::monthly(self.rule_curve),
                        flood_release_days: self.flood_release_days,
                        hedging_exponent: self.hedging_exponent,
                    },
                };
                let initial = if at_start {
                    self.dead_m3 + self.initial_fraction * (self.volume_m3 - self.dead_m3)
                } else {
                    self.dead_m3
                };
                Waterbody::Reservoir(Reservoir::new(params, initial))
            }
        }
    }
}

/// Snaps a source outlet to the river network: the cell within `radius` cells of
/// (`row`, `col`) that lies inside the network (`label` != `usize::MAX`) and whose upstream
/// area (`acc` in cells) best matches `target_cells`, with a small penalty on the distance
/// (so equal matches prefer the nearer cell). Without a usable target the cell with the
/// largest accumulation is taken. Returns the cell index and its unit.
pub fn snap_to_unit(
    acc: &Grid<f64>,
    label: &[usize],
    row: usize,
    col: usize,
    radius: usize,
    target_cells: f64,
) -> Option<(usize, usize)> {
    let mut best: Option<(f64, usize)> = None;
    for r in row.saturating_sub(radius)..=(row + radius).min(acc.rows - 1) {
        for c in col.saturating_sub(radius)..=(col + radius).min(acc.cols - 1) {
            let i = acc.index(r, c);
            if label[i] == usize::MAX {
                continue;
            }
            let dist =
                ((r as f64 - row as f64).hypot(c as f64 - col as f64)) / radius.max(1) as f64;
            let miss = if target_cells > 0.0 {
                (acc.data[i].max(1.0) / target_cells).ln().abs()
            } else {
                -acc.data[i].max(1.0).ln()
            };
            let cost = miss + 0.1 * dist;
            if best.is_none_or(|(b, _)| cost < b) {
                best = Some((cost, i));
            }
        }
    }
    best.map(|(_, i)| (i, label[i]))
}

/// Derives the model parameters of one candidate placed on `unit` (see the module
/// documentation for the equations). `snap_m` and `snapped_km2` are copied to the record.
pub fn derive(
    c: &Candidate,
    unit: usize,
    snap_m: f64,
    snapped_km2: f64,
    d: &Defaults,
) -> Result<Record, String> {
    if !(c.area_m2 > 0.0 && c.volume_m3 > 0.0) {
        return Err(format!("{}: area and volume must be positive", c.id));
    }
    let mean_depth = c.volume_m3 / c.area_m2;
    let default_b = d.number(&format!("{}.area_volume_exponent", c.kind.name()))?;
    // p = Hmax / Hmean - 1 from the maximum depth, within the limits of the defaults.
    let (min_p, max_p) = (
        d.number("shape.min_exponent")?,
        d.number("shape.max_exponent")?,
    );
    let b = match c.max_depth_m {
        Some(hmax) if hmax > mean_depth => {
            1.0 + 1.0 / (hmax / mean_depth - 1.0).clamp(min_p, max_p)
        }
        // A maximum depth not above the mean depth (inconsistent sources) means nearly
        // vertical walls: the flattest allowed exponent.
        Some(_) => 1.0 + 1.0 / min_p,
        None => default_b,
    };
    let bathy = Bathymetry::from_volume_area(c.volume_m3, c.area_m2, b);
    let max_depth = match bathy {
        Bathymetry::PowerLaw { max_depth_m, .. } => max_depth_m,
        Bathymetry::Table { .. } => unreachable!(),
    };
    let mut rec = Record {
        id: c.id.clone(),
        name: c.name.clone(),
        kind: c.kind,
        purpose: c.purpose.clone(),
        source: c.source.clone(),
        unit,
        snap_m,
        snapped_km2,
        year: if c.kind == Kind::Lake { None } else { c.year },
        area_m2: c.area_m2,
        volume_m3: c.volume_m3,
        max_depth_m: max_depth,
        area_volume_exponent: b,
        sill_level_m: 0.0,
        weir_width_m: 0.0,
        weir_c: 0.0,
        dead_m3: 0.0,
        min_release_m3s: 0.0,
        max_release_m3s: 0.0,
        sedimentation_per_year: 0.0,
        rule_curve: [1.0; 12],
        flood_release_days: 0.0,
        hedging_exponent: 0.0,
        initial_fraction: 1.0,
        dropped: false,
    };
    let q = c.mean_flow_m3s;
    match c.kind {
        Kind::Lake => {
            if q <= 0.0 {
                return Err(format!("{}: a lake needs a mean outflow", c.id));
            }
            let head = d.number("lake.mean_head_m")?;
            let coefficient = weir_coefficient(d.number("lake.discharge_coefficient")?);
            rec.sill_level_m = max_depth;
            rec.weir_c = coefficient;
            rec.weir_width_m = q / (coefficient * head.powf(1.5));
        }
        Kind::Reservoir => {
            rec.dead_m3 = d.number("reservoir.dead_fraction")? * c.volume_m3;
            let q_ref = if q > 0.0 {
                q
            } else {
                // Without a mean inflow: fill time from the defaults (years to fill at the
                // mean inflow would be the degree of regulation; use it as given).
                c.volume_m3 / (d.number("reservoir.default_degree_of_regulation")? * YEAR_S)
            };
            rec.min_release_m3s = d.number("reservoir.min_release_fraction")? * q_ref;
            rec.max_release_m3s =
                (d.number("reservoir.max_release_factor")? * q_ref).max(rec.min_release_m3s);
            rec.sedimentation_per_year = d.number("reservoir.sedimentation_per_year")?;
            rec.flood_release_days = d.number("reservoir.flood_release_days")?;
            rec.hedging_exponent = d.number("reservoir.hedging_exponent")?;
            rec.initial_fraction = d.number("reservoir.initial_fraction")?;
            let regulation = c.volume_m3 / (q_ref * YEAR_S);
            rec.rule_curve = if regulation < d.number("reservoir.run_of_river_below_regulation")? {
                d.rule_curve("run_of_river")?
            } else {
                d.rule_curve(&c.purpose)?
            };
        }
    }
    Ok(rec)
}

/// Keeps one water body per unit (the largest by volume) and flags the others as dropped.
pub fn resolve_conflicts(records: &mut [Record]) {
    let mut best: BTreeMap<usize, usize> = BTreeMap::new();
    for (i, r) in records.iter().enumerate() {
        match best.get(&r.unit) {
            Some(&j) if records[j].volume_m3 >= r.volume_m3 => {}
            _ => {
                best.insert(r.unit, i);
            }
        }
    }
    for (i, r) in records.iter_mut().enumerate() {
        r.dropped = best[&r.unit] != i;
    }
}

/// Places the records of a region table in a basin as the game year advances.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WaterbodySchedule {
    pub records: Vec<Record>,
    placed: Vec<bool>,
    /// Transfer tunnels that feed the water bodies ([`crate::diversion`]), put in service in
    /// their year like the bodies.
    pub diversions: Vec<crate::diversion::Diversion>,
    diversion_placed: Vec<bool>,
}

impl WaterbodySchedule {
    /// Schedule of the records that are not dropped.
    pub fn new(records: Vec<Record>) -> Self {
        let records: Vec<Record> = records.into_iter().filter(|r| !r.dropped).collect();
        let placed = vec![false; records.len()];
        Self {
            records,
            placed,
            diversions: Vec::new(),
            diversion_placed: Vec::new(),
        }
    }

    /// The schedule with the transfer tunnels of `diversions.csv`.
    pub fn with_diversions(mut self, diversions: Vec<crate::diversion::Diversion>) -> Self {
        self.diversion_placed = vec![false; diversions.len()];
        self.diversions = diversions;
        self
    }

    /// Places every record whose construction year has come (`year`) and that is not yet
    /// placed, with the share of its unit's water that passes through it: its snapped
    /// catchment over the upstream area at the unit outlet, at most 1
    /// ([`crate::river::RiverNetwork::set_waterbody_share`]). Bodies that exist at the start of the run (`year <= run_start_year`, natural
    /// lakes) start at their initial state; later dams start empty. Returns the water added
    /// to the basin by the placements, m3 (an initial condition for the balance).
    pub fn place_due(&mut self, basin: &mut Basin, year: i32, run_start_year: i32) -> f64 {
        let mut added = 0.0;
        let mut upstream: Option<Vec<f64>> = None;
        for (rec, placed) in self.records.iter().zip(self.placed.iter_mut()) {
            if *placed || rec.year.is_some_and(|y| y > year) {
                continue;
            }
            let at_start = rec.year.is_none_or(|y| y <= run_start_year);
            added += basin.set_waterbody(rec.unit, rec.build(at_start));
            // A body whose snapped catchment is smaller than the area at its unit's outlet lies
            // on a side stream or above the unit's own lower part: it takes the share of the
            // unit's water that its catchment drains, the rest bypasses it.
            let up =
                upstream.get_or_insert_with(|| crate::river::upstream_areas(&basin.river.reaches));
            if rec.snapped_km2 > 0.0 && up[rec.unit] > 0.0 {
                basin
                    .river
                    .set_waterbody_share(rec.unit, (rec.snapped_km2 / up[rec.unit]).min(1.0));
            }
            *placed = true;
        }
        for (d, placed) in self.diversions.iter().zip(self.diversion_placed.iter_mut()) {
            if !*placed && d.year <= year {
                basin.river.add_diversion(d.clone());
                *placed = true;
            }
        }
        added
    }

    /// Number of bodies placed so far.
    pub fn placed_count(&self) -> usize {
        self.placed.iter().filter(|&&p| p).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::basin::{Basin, BasinParams};
    use crate::lakes::Forcing;
    use crate::land::{self, State};
    use crate::river::Reach;

    pub(crate) const DEFAULTS: &str = r#"
[shape]
min_exponent = 0.3
max_exponent = 6.0
[lake]
mean_head_m = 0.5
discharge_coefficient = 0.611
area_volume_exponent = 1.5
[reservoir]
area_volume_exponent = 1.5
dead_fraction = 0.1
min_release_fraction = 0.1
max_release_factor = 10.0
sedimentation_per_year = 0.0075
flood_release_days = 10.0
hedging_exponent = 1.0
initial_fraction = 0.7
default_degree_of_regulation = 0.2
run_of_river_below_regulation = 0.02
[rule_curve]
other = [0.9, 0.9, 0.9, 0.9, 0.9, 0.9, 0.9, 0.9, 0.9, 0.9, 0.9, 0.9]
run_of_river = [0.97, 0.97, 0.97, 0.97, 0.97, 0.97, 0.97, 0.97, 0.97, 0.97, 0.97, 0.97]
hydropower = [0.45, 0.35, 0.25, 0.25, 0.45, 0.75, 0.95, 1.0, 1.0, 0.95, 0.8, 0.6]
"#;

    fn defaults() -> Defaults {
        Defaults::from_layers(&[DEFAULTS]).unwrap()
    }

    fn lake_candidate() -> Candidate {
        Candidate {
            id: "L1".into(),
            name: "Test lake".into(),
            kind: Kind::Lake,
            purpose: "none".into(),
            source: "test".into(),
            year: None,
            area_m2: 8.0e6,
            volume_m3: 2.6e8,
            max_depth_m: Some(125.0),
            mean_flow_m3s: 18.0,
            catchment_km2: 590.0,
            row: 0,
            col: 0,
        }
    }

    #[test]
    fn lake_derivation_reproduces_volume_depth_and_mean_head() {
        let rec = derive(&lake_candidate(), 0, 0.0, 0.0, &defaults()).unwrap();
        assert!(
            (rec.max_depth_m - 125.0).abs() < 1e-6,
            "{}",
            rec.max_depth_m
        );
        let Waterbody::Lake(mut lake) = rec.build(true) else {
            panic!("lake expected");
        };
        // Volume at the sill is the source volume; a constant mean inflow settles at the
        // design head above the sill.
        assert!((lake.storage_m3 - 2.6e8).abs() < 1.0);
        for _ in 0..4000 {
            lake.step(&Forcing {
                inflow_m3: 18.0 * 86_400.0,
                ..Default::default()
            });
        }
        let head = lake.level_m() - lake.params.sill_level_m;
        assert!((head - 0.5).abs() < 1e-3, "head {head}");
        // Rating check against the textbook value: Cd 0.611 gives C 1.804.
        assert!((rec.weir_c - 1.804).abs() < 1e-3);
    }

    #[test]
    fn reservoir_derivation_uses_purpose_and_regulation() {
        let mut c = Candidate {
            id: "R1".into(),
            name: "Dam".into(),
            kind: Kind::Reservoir,
            purpose: "hydropower".into(),
            source: "test".into(),
            year: Some(1911),
            area_m2: 0.55e6,
            volume_m3: 25.5e6,
            max_depth_m: None,
            mean_flow_m3s: 0.96,
            catchment_km2: 33.0,
            row: 0,
            col: 0,
        };
        let rec = derive(&c, 3, 0.0, 0.0, &defaults()).unwrap();
        assert_eq!(
            rec.rule_curve[8], 1.0,
            "storage hydropower follows its curve"
        );
        assert!((rec.min_release_m3s - 0.096).abs() < 1e-9);
        assert!((rec.dead_m3 - 2.55e6).abs() < 1.0);
        // The same reservoir with a mean inflow of 400 m3/s regulates almost nothing.
        c.mean_flow_m3s = 400.0;
        let rec = derive(&c, 3, 0.0, 0.0, &defaults()).unwrap();
        assert_eq!(rec.rule_curve[0], 0.97, "run of river");
    }

    #[test]
    fn table_round_trips_and_conflicts_keep_the_larger_body() {
        let d = defaults();
        let a = derive(&lake_candidate(), 2, 120.0, 590.0, &d).unwrap();
        let mut small = lake_candidate();
        small.id = "L2".into();
        small.volume_m3 = 1.0e7;
        small.area_m2 = 1.0e6;
        small.max_depth_m = None;
        let b = derive(&small, 2, 10.0, 12.0, &d).unwrap();
        let mut records = vec![b, a];
        resolve_conflicts(&mut records);
        assert!(records[0].dropped && !records[1].dropped);
        let text = format!(
            "{}\n{}\n",
            Record::header(),
            records
                .iter()
                .map(Record::to_csv)
                .collect::<Vec<_>>()
                .join("\n")
        );
        let parsed = Record::parse_table(&text).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1].id, "L1");
        assert!((parsed[1].weir_width_m - records[1].weir_width_m).abs() < 1e-3);
        assert!(parsed[0].dropped);
        assert_eq!(WaterbodySchedule::new(parsed).records.len(), 1);
    }

    #[test]
    fn snapping_prefers_the_matching_upstream_area_inside_the_network() {
        let mut acc = Grid::filled(5, 5, 1.0);
        let (near, outside) = (acc.index(2, 3), acc.index(2, 1));
        acc.data[near] = 100.0;
        acc.data[outside] = 400.0;
        let mut label = vec![0usize; 25];
        label[outside] = usize::MAX; // outside the network
        let (cell, unit) = snap_to_unit(&acc, &label, 2, 2, 2, 120.0).unwrap();
        assert_eq!(cell, acc.index(2, 3));
        assert_eq!(unit, 0);
    }

    fn tiny_basin() -> Basin {
        let reaches = vec![
            Reach {
                downstream: Some(1),
                area_km2: 40.0,
                length_km: 4.0,
            },
            Reach {
                downstream: None,
                area_km2: 30.0,
                length_km: 3.0,
            },
        ];
        let params = BasinParams {
            land: land::Params::default(),
            velocity_ms: 1.0,
        };
        Basin::new(reaches, params, State::default())
    }

    #[test]
    fn schedule_places_bodies_in_their_year_and_conserves_water() {
        let d = defaults();
        let mut dam = derive(
            &Candidate {
                id: "R".into(),
                name: "Later dam".into(),
                kind: Kind::Reservoir,
                purpose: "other".into(),
                source: "test".into(),
                year: Some(1962),
                area_m2: 2.0e6,
                volume_m3: 3.0e7,
                max_depth_m: None,
                mean_flow_m3s: 2.0,
                catchment_km2: 40.0,
                row: 0,
                col: 0,
            },
            0,
            0.0,
            0.0,
            &d,
        )
        .unwrap();
        dam.year = Some(1962);
        let lake = derive(
            &Candidate {
                area_m2: 1.5e6,
                volume_m3: 4.0e7,
                max_depth_m: Some(60.0),
                ..lake_candidate()
            },
            1,
            0.0,
            0.0,
            &d,
        )
        .unwrap();
        let mut schedule = WaterbodySchedule::new(vec![dam, lake]);
        let mut basin = tiny_basin();
        let forcing = vec![
            land::Forcing {
                precipitation: 4.0,
                temperature: 8.0,
                pet: 1.5,
            };
            2
        ];
        let start_year = 1960;
        let m3_per_mm = basin.total_area_km2() * 1000.0;
        let start = basin.storage_mm();
        let mut added = schedule.place_due(&mut basin, start_year, start_year);
        assert_eq!(schedule.placed_count(), 1, "only the lake exists in 1960");
        let mut balance = 0.0;
        for day in 0..(4 * 365) {
            let year = start_year + day / 365;
            if day % 365 == 0 && day > 0 {
                added += schedule.place_due(&mut basin, year, start_year);
            }
            let d = basin.step(&forcing);
            balance += d.precipitation - d.evapotranspiration
                + (d.waterbody_precipitation_m3
                    - d.waterbody_evaporation_m3
                    - d.outflow[1] * 86_400.0)
                    / m3_per_mm;
        }
        assert_eq!(schedule.placed_count(), 2, "the dam of 1962 was added");
        let error = start + balance + added / m3_per_mm - basin.storage_mm();
        assert!(error.abs() < 1e-6, "balance error {error} mm");
    }

    /// A body whose snapped catchment is half the area at its unit's outlet takes half of the
    /// unit's water; one on the main river (snapped area at least the outlet's) takes all.
    #[test]
    fn schedule_gives_side_stream_bodies_their_share() {
        let d = defaults();
        let mut basin = tiny_basin();
        let up = crate::river::upstream_areas(&basin.river.reaches);
        let lake = derive(&lake_candidate(), 1, 0.0, 0.5 * up[1], &d).unwrap();
        let mut schedule = WaterbodySchedule::new(vec![lake]);
        schedule.place_due(&mut basin, 1960, 1960);
        assert!((basin.river.waterbody_share[1] - 0.5).abs() < 1e-12);
        let mut basin = tiny_basin();
        let lake = derive(&lake_candidate(), 1, 0.0, 2.0 * up[1], &d).unwrap();
        WaterbodySchedule::new(vec![lake]).place_due(&mut basin, 1960, 1960);
        assert_eq!(basin.river.waterbody_share[1], 1.0);
    }

    /// Transfer tunnels go into service in their year, like the dams.
    #[test]
    fn schedule_puts_tunnels_in_service_in_their_year() {
        let d = defaults();
        let lake = derive(&lake_candidate(), 1, 0.0, 0.0, &d).unwrap();
        let tunnel = crate::diversion::Diversion {
            id: "t".into(),
            name: "T".into(),
            year: 1962,
            from: 0,
            to: 1,
            capacity_m3s: 1.0,
            share: 1.0,
        };
        let mut schedule = WaterbodySchedule::new(vec![lake]).with_diversions(vec![tunnel]);
        let mut basin = tiny_basin();
        schedule.place_due(&mut basin, 1960, 1960);
        assert!(basin.river.diversions.is_empty());
        schedule.place_due(&mut basin, 1962, 1960);
        schedule.place_due(&mut basin, 1963, 1960);
        assert_eq!(basin.river.diversions.len(), 1);
    }
}
