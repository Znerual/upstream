//! Water quality and the drinking-water chain inside the game loop.
//!
//! Builds the [`QualityLayer`] of `upstream-sim` (rivers, lakes, aquifer and karst nitrate,
//! drinking-water chain per demand node) from the quality inputs of the game package
//! (`landscape/quality/`, written by `export_landscape`), drives it every day and keeps the
//! levers the player has: the treatment level of the wastewater plants, the fertiliser and
//! road-salt multipliers of the laws in force, and the land use (cropland and grassland area
//! of the unit, read from the land-cover layer when there is one).
//!
//! This is the game counterpart of `upstream-cli quality` (`quality_cmd.rs`); the method is
//! the same and documented in `docs/modules/quality.md`:
//!
//! 1. A pass over one forcing cycle of the spun-up hydrology without loads gives the mean
//!    flow of every reach (channel depth after Leopold and Maddock, 1953, from the table), the
//!    mean recharge and the mean groundwater volumes (vadose travel time, steady-state nitrate).
//! 2. The real layer is attached; every day the sources of every unit
//!    (`quality::sources::unit_day`) enter the reaches, nitrate of aquifers and karst drains
//!    into the reaches, water bodies get a lake quality box.
//! 3. With a water system attached the supply chain runs after every day's allocation; the
//!    season report per node (cases, deaths, tap water, compliance) goes to the society crate.
//!
//! The loads use the runoff of the previous day, the diffuse nitrogen surplus follows the
//! national series (scaled to the reference period) and the fertiliser multiplier of the
//! policy `fertiliser_limit`. Nothing in here names a region: tables come from the package.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use toml::Value;
use upstream_sim::{
    basin::{Basin, BasinDay, QualityLayer},
    lakes::Waterbody,
    land::Forcing,
    quality::{
        aquifer::vadose_travel_time_years,
        boundary::BoundaryWater,
        coupling::{
            GroundwaterParams, GroundwaterQuality, LakeReach, MAX_RESIDENCE_DAYS, ReducedPart,
            UnitGroundwater,
        },
        epidemic::{Mixing, network_distances_km},
        industry,
        loads::{Loads, Removal, domestic_load},
        river::{RiverParams, RiverQuality},
        sources::{
            LeachingWater, Plant, SourceParams, SubsurfaceLoss, TreatmentLevel, UnitSources,
            interflow_share, regional_surplus_factor, running_surplus_mm, unit_day,
        },
        supply::{NodePeople, SourceClass, SupplyParams, SupplySystem, stage_by_name},
        treatment::TreatmentTrain,
    },
};

use crate::package::{Package, Table};

mod mixing;

/// Merged common and region tables with the `value` / `status` / `source` layout of
/// `regions/common/quality.toml`.
#[derive(Clone, Debug)]
struct Tables(Value);

fn merge(base: &mut Value, over: Value) {
    match (base, over) {
        (Value::Table(b), Value::Table(o)) => {
            for (k, v) in o {
                match b.get_mut(&k) {
                    Some(existing) => merge(existing, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (b, o) => *b = o,
    }
}

impl Tables {
    fn parse(common: &str, region: Option<&str>) -> Result<Self, String> {
        let mut base: Value = toml::from_str(common).map_err(|e| format!("quality-common: {e}"))?;
        if let Some(r) = region {
            merge(
                &mut base,
                toml::from_str(r).map_err(|e| format!("quality-region: {e}"))?,
            );
        }
        Ok(Self(base))
    }

    fn node(&self, path: &str) -> Option<&Value> {
        path.split('.').try_fold(&self.0, |v, k| v.get(k))
    }

    fn num(&self, path: &str) -> Option<f64> {
        let v = self.node(path)?;
        let v = v.get("value").unwrap_or(v);
        v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
    }

    fn need(&self, path: &str) -> Result<f64, String> {
        self.num(path)
            .ok_or_else(|| format!("quality table has no number at {path}"))
    }

    fn text(&self, path: &str) -> Option<String> {
        let v = self.node(path)?;
        v.get("value").unwrap_or(v).as_str().map(str::to_string)
    }

    fn series(&self, path: &str) -> Vec<(f64, f64)> {
        let mut out: Vec<(f64, f64)> = self
            .node(path)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|e| {
                        let y = e.get("year")?;
                        Some((
                            y.as_float().or_else(|| y.as_integer().map(|i| i as f64))?,
                            e.get("value")?.as_float()?,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
}

/// Linear interpolation in a series sorted by x, held constant outside.
pub fn interp(series: &[(f64, f64)], x: f64) -> f64 {
    match series {
        [] => 0.0,
        [only] => only.1,
        _ => {
            if x <= series[0].0 {
                return series[0].1;
            }
            for w in series.windows(2) {
                if x <= w[1].0 {
                    let t = (x - w[0].0) / (w[1].0 - w[0].0).max(1e-12);
                    return w[0].1 + t * (w[1].1 - w[0].1);
                }
            }
            series[series.len() - 1].1
        }
    }
}

fn train_from(table: &Tables, key: &str, default: &TreatmentTrain) -> TreatmentTrain {
    match table.text(key) {
        Some(s) => TreatmentTrain::new(
            s.split(',')
                .filter(|n| !n.trim().is_empty())
                .filter_map(stage_by_name)
                .collect(),
        ),
        None => default.clone(),
    }
}

/// Wastewater treatment level names in the order of improvement.
pub const LEVELS: [(&str, TreatmentLevel); 4] = [
    ("none", TreatmentLevel::None),
    ("primary", TreatmentLevel::Primary),
    ("secondary", TreatmentLevel::Secondary),
    ("advanced", TreatmentLevel::Advanced),
];

/// Rank of a level (0 none to 3 advanced).
pub fn level_rank(level: TreatmentLevel) -> usize {
    LEVELS.iter().position(|(_, l)| *l == level).unwrap_or(0)
}

/// Land use of a unit for the diffuse loads, hectares.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
struct Landuse {
    crop: f64,
    grass: f64,
    other: f64,
}

/// Quality inputs and run state of the game's quality chain.
#[derive(Clone, Debug)]
pub struct SupplyQuality {
    units: usize,
    base: SourceParams,
    params: SourceParams,
    landuse: Vec<Landuse>,
    /// Plants per unit with their current treatment level (the player upgrades them).
    pub plants: Vec<Vec<Plant>>,
    /// Reported direct releases to water of industrial facilities (empty without a table).
    releases: Vec<industry::Release>,
    roads_km: Vec<f64>,
    surplus: Vec<(f64, f64, f64)>,
    n_ref: f64,
    p_ref: f64,
    sewer: Vec<(f64, f64)>,
    /// Lead of the connection programme over the calendar, years (grants to municipalities,
    /// `upstream_game::mandatory`): the sewer share is that of the series at year + lead.
    sewer_lead_years: f64,
    /// Year of the plant list; persons served are scaled by population year / this year.
    pub plant_reference_year: f64,
    pop: Vec<f64>,
    connected: Vec<f64>,
    pop_ref: Vec<f64>,
    unit_sources: Vec<UnitSources>,
    /// Factor on the overflow share of every unit (storm-water measures); empty: 1 everywhere.
    overflow_factor: Vec<f64>,
    /// Land levers of every unit (`docs/modules/land-levers.md`): buffer retention of surface N
    /// and P, the drained share of the leaching and the nitrate of the peat soils, kg N a year.
    land_levers: Vec<[f64; 4]>,
    area_ha: Vec<f64>,
    /// Nutrients of the water entering each unit from outside the network (empty: clean).
    boundary_water: Vec<Option<BoundaryWater>>,
    /// Class shares of the land cover (crop, grass, other land, water excluded) if known.
    shares_override: Option<Vec<[f64; 3]>>,
    table: Tables,
    /// Redox type of the dominant rock of every unit (groundwater denitrification), empty
    /// without the package's geology files.
    pub redox: Vec<RedoxType>,
    mean_outflow_m3s: Vec<f64>,
    mean_air_c: Vec<f64>,
    mean_runoff_mm: f64,
    prev_runoff_mm: Vec<f64>,
    /// Factor of the water on every unit's leached share of the nitrogen surplus
    /// (`UnitSources::leaching_water_factor`), from the means of the spin-up cycle; empty: 1.
    leaching_water: Vec<f64>,
    /// Annual precipitation, potential evapotranspiration and precipitation surplus of every
    /// unit in the spin-up cycle, mm (the inputs of `leaching_water`).
    water_mm: Vec<[f64; 3]>,
    /// Running mean of every unit's precipitation surplus, mm per year (`running_surplus_mm` over
    /// `nutrients.leaching_surplus_days`, started at the spin-up cycle's surplus); the leaching
    /// rule takes it at every change of year.
    surplus_mean_mm: Vec<f64>,
    /// Factors of the unit's region on the national nitrogen surplus of cropland and grassland
    /// (`sources::regional_surplus_factor`); empty without `nitrogen-units.csv`: 1.
    regional_surplus: Vec<[f64; 2]>,
    /// Atmospheric nitrogen deposition on the land outside the farms, kg N per ha and year
    /// (`deposition-units.csv`; empty without it: `nutrients.deposition_n` everywhere).
    other_deposition: Vec<f64>,
    /// Share of the reduced part of every unit's groundwater (`redox-units.csv`,
    /// `pipeline/groundwater_redox.py`; empty without it).
    reduced_share: Vec<f64>,
    /// Mean slope of every unit, percent (`nitrogen-units.csv`; empty without it).
    slope_pct: Vec<f64>,
    /// Share of the leached nitrogen that takes the interflow (`sources::interflow_share`), from
    /// the water paths of the spin-up cycle; empty: 0.
    interflow: Vec<f64>,
    air_ema: Vec<f64>,
    local_offset: f64,
    damping: f64,
    fertiliser_multiplier: f64,
    road_salt_multiplier: f64,
    /// Per unit: governed by the player (empty: every unit). The fertiliser and road-salt laws
    /// and the lead of the connection programme act only on governed units; a unit abroad keeps
    /// the loads of no law and the sewer share of the calendar year.
    governed: Vec<bool>,
    /// Factor on the farm nitrogen surplus of every unit abroad (empty: 1), from the pollution
    /// limits its country keeps.
    foreign_surplus: Vec<f64>,
    /// Factor on the farm nitrogen surplus of every governed unit from the groundwater protection
    /// zones around its intakes (empty: 1; `actions/zoning.rs`, `docs/modules/zoning.md`).
    protection: Vec<f64>,
    /// Factor on the nitrate of the groundwater source of every governed unit: the zone's
    /// concentration relative to the unit's mixed cell (empty: 1). The law cuts the surplus of
    /// the protected share `z` by `cut`, so the unit's leaching falls by `1 - cut z` while the
    /// water drawn from the zone falls by `1 - cut`: `(1 - cut) / (1 - cut z)`. This is the
    /// value once the zone's groundwater has renewed; `intake_now` follows it.
    protection_intake: Vec<f64>,
    /// The factor that the intakes see today (empty: 1). It approaches `protection_intake` with
    /// the time constant `intake_lag_days`.
    intake_now: Vec<f64>,
    /// Time after which the groundwater below the fields of every unit has renewed, days: the
    /// travel time of the unsaturated zone plus the residence time of the aquifer cell.
    intake_lag_days: Vec<f64>,
    /// Whether the supply chain (drinking water per node) is attached.
    pub supply: bool,
    /// Distances between the units along the river network, km (mobility of the cholera
    /// model; empty until the layer is attached).
    distances_km: Vec<Vec<f64>>,
    year: i32,
    dirty: bool,
}

/// One day of the intake factors: `now` closes `1 - exp(-1 / lag)` of its distance to `target`
/// (empty: 1 everywhere), the response of a mixed store with the residence time `lag` (days).
/// Stays empty while no law has acted.
fn follow_intake_factors(now: &mut Vec<f64>, target: &[f64], lag_days: &[f64]) {
    if now.is_empty() {
        if target.is_empty() {
            return;
        }
        now.resize(target.len(), 1.0);
    }
    for (u, x) in now.iter_mut().enumerate() {
        let goal = target.get(u).copied().unwrap_or(1.0);
        let lag = lag_days.get(u).copied().unwrap_or(0.0).max(1.0);
        *x += (goal - *x) * (1.0 - (-1.0 / lag).exp());
    }
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn rows(text: &str, what: &str) -> Result<Table, String> {
    Table::parse(text, what)
}

/// Redox type of an aquifer by its rock (groundwater denitrification, `docs/modules/quality.md`):
/// the share of the aquifer in reduced conditions comes from the quality table per type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RedoxType {
    /// Tertiary basin fills (Molasse, Schlier): marls with organic matter and pyrite.
    Molasse,
    /// Quaternary gravels and sands of the valleys and terraces.
    Quaternary,
    /// Flysch and Helvetic sandstones and marls.
    Flysch,
    /// Limestone and dolomite (karst).
    Carbonate,
    /// Crystalline and other rocks.
    Other,
}

impl RedoxType {
    /// Every type.
    pub const ALL: [Self; 5] = [
        Self::Molasse,
        Self::Quaternary,
        Self::Flysch,
        Self::Carbonate,
        Self::Other,
    ];

    /// Type of a geology class by its name and karst share.
    pub fn of_class(name: &str, karst_share: f64) -> Self {
        let n = name.to_lowercase();
        if karst_share >= 0.5
            || ["limestone", "dolomite", "carbonat", "kalk"]
                .iter()
                .any(|k| n.contains(k))
        {
            Self::Carbonate
        } else if n.contains("molasse") || n.contains("tertiary") || n.contains("neogene") {
            Self::Molasse
        } else if n.contains("quaternary") || n.contains("alluvi") || n.contains("moraine") {
            Self::Quaternary
        } else if n.contains("flysch") || n.contains("helvetic") || n.contains("penninic") {
            Self::Flysch
        } else {
            Self::Other
        }
    }

    /// Key of the type in the quality table (`groundwater.reduced_share_<key>`).
    pub fn key(self) -> &'static str {
        match self {
            Self::Molasse => "molasse",
            Self::Quaternary => "quaternary",
            Self::Flysch => "flysch",
            Self::Carbonate => "carbonate",
            Self::Other => "other",
        }
    }
}

/// Redox type of the dominant class of every unit from the package's `geology.json` and
/// `unit_geology.csv` (two levels above `landscape/quality/`); empty when they are missing.
fn read_redox(dir: &Path, units: usize) -> Vec<RedoxType> {
    (dir.parent().and_then(Path::parent)).map_or(Vec::new(), |root| rock_types(root, units))
}

/// Rock type of the dominant class of every unit of the package `root` (see [`read_redox`]).
pub(crate) fn rock_types(root: &Path, units: usize) -> Vec<RedoxType> {
    let (Ok(json), Ok(csv)) = (
        fs::read(root.join("geology.json")),
        fs::read_to_string(root.join("unit_geology.csv")),
    ) else {
        return Vec::new();
    };
    let Ok(classes) = serde_json::from_slice::<Vec<crate::geology::ClassInfo>>(&json) else {
        return Vec::new();
    };
    let Ok(t) = Table::parse(&csv, "unit_geology.csv") else {
        return Vec::new();
    };
    let mut out = vec![RedoxType::Other; units];
    for k in 0..t.len() {
        let (Ok(u), Ok(c)) = (t.number(k, "unit"), t.number(k, "dominant_class")) else {
            continue;
        };
        let (u, c) = (u as usize, c as i64);
        if u >= units {
            continue;
        }
        if let Some(info) = classes.iter().find(|x| i64::from(x.index) == c) {
            out[u] = RedoxType::of_class(&info.name, info.karst_share);
        }
    }
    out
}

/// Nutrients of the boundary inflow of every unit: the concentrations of the region table
/// (`[boundary_water.<name of the inflow>]`) for the inflows of `landscape/boundaries/`. Empty
/// without boundary inflows; an inflow the table does not name stays clean.
fn read_boundary_water(
    dir: &Path,
    table: &Tables,
    units: usize,
) -> Result<Vec<Option<BoundaryWater>>, String> {
    let inflows = match dir
        .parent()
        .map(|p| fs::read_to_string(p.join("boundaries/boundaries.csv")))
    {
        Some(Ok(text)) => upstream_sim::boundary::parse_table(&text)?,
        _ => return Ok(Vec::new()),
    };
    let mut out = vec![None; units];
    for row in inflows {
        let value = |key: &str| table.num(&format!("boundary_water.{}.{key}", row.name));
        if let (Some(n_mg_l), Some(slot)) = (value("n_mg_l"), out.get_mut(row.reach)) {
            *slot = Some(BoundaryWater {
                n_mg_l,
                p_mg_l: value("p_mg_l").unwrap_or(0.0),
            });
        }
    }
    Ok(out)
}

/// Atmospheric nitrogen deposition on the land outside the farms of every unit, kg N per ha and year, from the
/// optional table `deposition-units.csv` (`pipeline/loads_deposition_emep.py`): the forest value on the tree
/// cover, the open-land value on the rest. Empty without the table.
fn read_deposition_units(dir: &Path, units: usize) -> Result<Vec<f64>, String> {
    let Ok(text) = fs::read_to_string(dir.join("deposition-units.csv")) else {
        return Ok(Vec::new());
    };
    let cover = fs::read_to_string(dir.join("landuse-units.csv"))
        .map_err(|e| format!("landuse-units.csv: {e}"))?;
    let cover = rows(&cover, "landuse-units.csv")?;
    let mut tree_share = vec![0.0; units];
    for k in 0..cover.len() {
        let u = cover.number(k, "unit")? as usize;
        let g = |name: &str| cover.number(k, name).unwrap_or(0.0);
        let open = g("shrub_ha") + g("bare_ha") + g("wetland_ha") + g("built_ha");
        if u < units && g("tree_ha") + open > 0.0 {
            tree_share[u] = g("tree_ha") / (g("tree_ha") + open);
        }
    }
    let t = rows(&text, "deposition-units.csv")?;
    let mut out = vec![f64::NAN; units];
    for k in 0..t.len() {
        let u = t.number(k, "unit")? as usize;
        if u < units {
            out[u] = tree_share[u] * t.number(k, "forest_kg_ha")?
                + (1.0 - tree_share[u]) * t.number(k, "open_kg_ha")?;
        }
    }
    if out.iter().any(|x| !x.is_finite()) {
        return Err("deposition-units.csv does not cover every unit".into());
    }
    Ok(out)
}

/// Share of the reduced part of the groundwater of every unit from the optional table `redox-units.csv`: measured bodies only,
/// 0 elsewhere. Empty without the table.
fn read_reduced_share(dir: &Path, units: usize) -> Result<Vec<f64>, String> {
    let Ok(text) = fs::read_to_string(dir.join("redox-units.csv")) else {
        return Ok(Vec::new());
    };
    let t = rows(&text, "redox-units.csv")?;
    let mut out = vec![0.0; units];
    for k in 0..t.len() {
        let u = t.number(k, "unit")? as usize;
        if u < units {
            out[u] = t.number(k, "reduced_share")?.clamp(0.0, 1.0);
        }
    }
    Ok(out)
}

/// Regional nitrogen of the units from the optional table `nitrogen-units.csv`
/// (`pipeline/loads_nitrogen_units.py`): the factors on the national surplus of cropland and of grassland,
/// with the shares that follow the livestock (`nutrients.crop_livestock_share`,
/// `nutrients.grass_livestock_share`; empty without them), and the mean slope in percent.
fn read_nitrogen_units(
    dir: &Path,
    table: &Tables,
    units: usize,
    national_kg_ha: f64,
) -> Result<(Vec<[f64; 2]>, Vec<f64>), String> {
    let Ok(text) = fs::read_to_string(dir.join("nitrogen-units.csv")) else {
        return Ok((Vec::new(), Vec::new()));
    };
    let shares = table
        .num("nutrients.crop_livestock_share")
        .zip(table.num("nutrients.grass_livestock_share"));
    let t = rows(&text, "nitrogen-units.csv")?;
    let mut factors = vec![[1.0; 2]; units];
    let mut slope = vec![0.0; units];
    for k in 0..t.len() {
        let u = t.number(k, "unit")? as usize;
        if u >= units {
            continue;
        }
        slope[u] = t.number(k, "slope_pct")?;
        let (surplus, manure, mean) = (
            t.number(k, "country_surplus_kg_ha")?,
            t.number(k, "manure_kg_ha")?,
            t.number(k, "country_manure_kg_ha")?,
        );
        if let Some((crop, grass)) = shares {
            factors[u] = [crop, grass]
                .map(|s| regional_surplus_factor(surplus, national_kg_ha, manure, mean, s));
        }
    }
    if shares.is_none() {
        factors.clear();
    }
    Ok((factors, slope))
}

impl SupplyQuality {
    /// Denitrification rate of every unit's aquifer cell, 1/day: the reduced share of its rock
    /// type times `ln 2 / half-life` of nitrate in reduced groundwater (first order, Kunkel and
    /// Wendland). The calibration hook `UPSTREAM_DENIT_SHARES` ("molasse=0.02,flysch=0") overrides
    /// table shares. Empty without geology or without a half-life in the table.
    pub fn denitrification_per_day(&self) -> Vec<f64> {
        let Some(half_life) = self
            .table
            .num("groundwater.denitrification_half_life_years")
        else {
            return Vec::new();
        };
        // The subsurface loss law holds the loss in the aquifer already.
        let in_law = self
            .table
            .num("nutrients.subsurface_seepage_share")
            .is_some();
        if self.redox.is_empty() || half_life <= 0.0 || in_law {
            return Vec::new();
        }
        let overrides: Vec<(String, f64)> = std::env::var("UPSTREAM_DENIT_SHARES")
            .unwrap_or_default()
            .split(',')
            .filter_map(|kv| {
                let (k, v) = kv.split_once('=')?;
                Some((k.trim().to_string(), v.trim().parse().ok()?))
            })
            .collect();
        let rate = std::f64::consts::LN_2 / (half_life * 365.25);
        self.redox
            .iter()
            .map(|r| {
                let share = overrides
                    .iter()
                    .find(|(k, _)| k == r.key())
                    .map(|x| x.1)
                    .or_else(|| {
                        self.table
                            .num(&format!("groundwater.reduced_share_{}", r.key()))
                    })
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);
                share * rate
            })
            .collect()
    }

    /// Reads `<dir>` (`landscape/quality/` of the package) for a package with `units` units
    /// and the unit areas in km2.
    pub fn load(dir: &Path, units: usize, area_km2: &[f64]) -> Result<Self, String> {
        let table = Tables::parse(
            &read(&dir.join("quality-common.toml"))?,
            read(&dir.join("quality-region.toml")).ok().as_deref(),
        )?;
        let mut landuse = vec![Landuse::default(); units];
        let t = rows(&read(&dir.join("landuse-units.csv"))?, "landuse-units.csv")?;
        for k in 0..t.len() {
            let u = t.number(k, "unit")? as usize;
            if u >= units {
                continue;
            }
            let g = |name: &str| t.number(k, name).unwrap_or(0.0);
            landuse[u] = Landuse {
                crop: g("crop_ha"),
                grass: g("grass_ha"),
                other: g("tree_ha")
                    + g("shrub_ha")
                    + g("bare_ha")
                    + g("wetland_ha")
                    + g("built_ha"),
            };
        }
        let mut plants: Vec<Vec<Plant>> = vec![Vec::new(); units];
        let t = rows(&read(&dir.join("plants.csv"))?, "plants.csv")?;
        let level_col = t.column("level")?;
        for k in 0..t.len() {
            let u = t.number(k, "unit")? as usize;
            if u >= units {
                continue;
            }
            let level = TreatmentLevel::parse(t.cell(k, level_col))
                .ok_or("plants.csv: unknown treatment level")?;
            plants[u].push(Plant {
                people: t.number(k, "pop_served")?,
                level,
            });
        }
        let releases = match read(&dir.join("industry.csv")) {
            Ok(text) => industry::parse_csv(&text)?,
            Err(_) => Vec::new(),
        };
        let t = rows(&read(&dir.join("surplus.csv"))?, "surplus.csv")?;
        let surplus: Vec<(f64, f64, f64)> = (0..t.len())
            .map(|k| {
                Ok((
                    t.number(k, "year")?,
                    t.number(k, "n_kg_ha")?,
                    t.number(k, "p_kg_ha")?,
                ))
            })
            .collect::<Result<_, String>>()?;
        let mean = |pick: fn(&(f64, f64, f64)) -> f64| {
            let v: Vec<f64> = surplus
                .iter()
                .filter(|s| (2015.0..=2019.0).contains(&s.0))
                .map(pick)
                .collect();
            if v.is_empty() {
                f64::NAN
            } else {
                v.iter().sum::<f64>() / v.len() as f64
            }
        };
        let (w_major, w_minor, w_local) = (
            table.need("roads.weight_major")?,
            table.need("roads.weight_minor")?,
            table.need("roads.weight_local")?,
        );
        let roads_km: Vec<f64> = match fs::read_to_string(dir.join("roads-units.csv")) {
            Ok(text) => {
                let t = rows(&text, "roads-units.csv")?;
                let mut out = vec![0.0; units];
                for k in 0..t.len() {
                    let u = t.number(k, "unit")? as usize;
                    if u < units {
                        out[u] = w_major * t.number(k, "major_km")?
                            + w_minor * t.number(k, "minor_km")?
                            + w_local * t.number(k, "local_km")?;
                    }
                }
                out
            }
            // No road table (OpenStreetMap data is offline only): street length per hectare of
            // built-up land.
            Err(_) => {
                let per_ha = table.need("roads.km_per_built_ha")?;
                let t = rows(&read(&dir.join("landuse-units.csv"))?, "landuse-units.csv")?;
                let mut out = vec![0.0; units];
                for k in 0..t.len() {
                    let u = t.number(k, "unit")? as usize;
                    if u < units {
                        out[u] = per_ha * t.number(k, "built_ha").unwrap_or(0.0);
                    }
                }
                out
            }
        };
        let base = SourceParams {
            crop_n_surplus: table.need("nutrients.crop_n_surplus")?,
            grass_n_surplus: table.need("nutrients.grass_n_surplus")?,
            crop_p_surplus: table.need("nutrients.crop_p_surplus")?,
            grass_p_surplus: table.need("nutrients.grass_p_surplus")?,
            n_leaching: table.need("nutrients.n_leaching")?,
            n_surface_delivery: table.need("nutrients.n_surface_delivery")?,
            p_delivery: table.need("nutrients.p_delivery")?,
            p_background: table.need("nutrients.p_background")?,
            deposition_n: table.num("nutrients.deposition_n").unwrap_or(0.0),
            deposition_leaching: table.need("nutrients.deposition_leaching")?,
            deposition_on_farmland: table
                .num("nutrients.deposition_on_farmland")
                .is_none_or(|x| x != 0.0),
            salt_dose_g_m2: table.need("roads.salt_dose_g_m2")?,
            road_width_m: table.need("roads.width_m")?,
            salt_below_c: table.need("roads.salt_below_c")?,
            bypass_share: table.need("sewer_overflow.bypass_share")?,
            bypass_runoff_ratio: table.need("sewer_overflow.runoff_ratio")?,
            ..SourceParams::default()
        };
        let redox = read_redox(dir, units);
        let reduced_share = read_reduced_share(dir, units)?;
        let boundary_water = read_boundary_water(dir, &table, units)?;
        let (regional_surplus, slope_pct) = read_nitrogen_units(dir, &table, units, mean(|s| s.1))?;
        Ok(Self {
            boundary_water,
            redox,
            reduced_share,
            units,
            params: base.clone(),
            base,
            landuse,
            plants,
            releases,
            roads_km,
            n_ref: mean(|s| s.1),
            p_ref: mean(|s| s.2),
            surplus,
            sewer: table.series("sewer.connection_rate"),
            sewer_lead_years: 0.0,
            plant_reference_year: table.need("plants.reference_year")?,
            pop: vec![0.0; units],
            connected: vec![0.0; units],
            pop_ref: vec![0.0; units],
            unit_sources: vec![UnitSources::default(); units],
            overflow_factor: Vec::new(),
            land_levers: Vec::new(),
            area_ha: area_km2.iter().map(|a| a * 100.0).collect(),
            shares_override: None,
            local_offset: table.need("local_water.offset_c")?,
            damping: table.num("local_water.seasonal_damping").unwrap_or(0.0),
            table,
            mean_outflow_m3s: vec![0.0; units],
            mean_air_c: vec![8.0; units],
            mean_runoff_mm: 1.0,
            prev_runoff_mm: vec![1.0; units],
            leaching_water: Vec::new(),
            water_mm: Vec::new(),
            surplus_mean_mm: Vec::new(),
            regional_surplus,
            other_deposition: read_deposition_units(dir, units)?,
            slope_pct,
            interflow: Vec::new(),
            air_ema: vec![8.0; units],
            fertiliser_multiplier: 1.0,
            road_salt_multiplier: 1.0,
            governed: Vec::new(),
            foreign_surplus: Vec::new(),
            protection: Vec::new(),
            protection_intake: Vec::new(),
            intake_now: Vec::new(),
            intake_lag_days: Vec::new(),
            supply: false,
            distances_km: Vec::new(),
            year: i32::MIN,
            dirty: true,
        })
    }

    /// Population of every unit and the part on the public sewer: the demand table of the year.
    pub fn set_population(&mut self, population: &[f64], connected: &[f64]) {
        if self.pop != population || self.connected != connected {
            self.pop = population.to_vec();
            self.connected = connected.to_vec();
            self.dirty = true;
        }
    }

    /// Population of the year of the plant list (the plants' served persons refer to it).
    pub fn set_reference_population(&mut self, population: &[f64]) {
        self.pop_ref = population.to_vec();
        self.dirty = true;
    }

    /// Fertiliser and road-salt multipliers of the laws in force (1 = no law).
    pub fn set_policy_multipliers(&mut self, fertiliser: f64, road_salt: f64) {
        if (fertiliser - self.fertiliser_multiplier).abs() > 1e-12
            || (road_salt - self.road_salt_multiplier).abs() > 1e-12
        {
            self.fertiliser_multiplier = fertiliser;
            self.road_salt_multiplier = road_salt;
            self.dirty = true;
        }
    }

    /// Which units the player governs (`crate::ownership`); empty: all. The laws above and the
    /// connection lead skip the others.
    pub fn set_governed(&mut self, governed: &[bool]) {
        if self.governed != governed {
            self.governed = governed.to_vec();
            self.dirty = true;
        }
    }

    /// Factor per unit that the player does not govern, below 1 where the neighbour keeps a pollution
    /// limit: it scales the nitrogen surplus of the farms and the phosphorus that leaves the fields,
    /// and the sewage plants clean one level better than they otherwise would.
    pub fn set_foreign_surplus(&mut self, factors: &[f64]) {
        let now = |u: usize| self.foreign_surplus.get(u).copied().unwrap_or(1.0);
        if factors
            .iter()
            .enumerate()
            .any(|(u, f)| (f - now(u)).abs() > 1e-12)
        {
            self.foreign_surplus = factors.to_vec();
            self.dirty = true;
        }
    }

    /// Factor per governed unit on the farm nitrogen surplus from the groundwater protection
    /// zones (empty: 1 everywhere).
    pub fn set_protection_multipliers(&mut self, factors: &[f64]) {
        if self.protection != factors {
            self.protection = factors.to_vec();
            self.dirty = true;
        }
    }

    /// The factors of [`Self::set_protection_multipliers`] (empty: none).
    pub fn protection_multipliers(&self) -> &[f64] {
        &self.protection
    }

    /// Factor per governed unit on the nitrate of its groundwater source from the groundwater
    /// protection zones (empty: 1 everywhere).
    pub fn set_protection_intakes(&mut self, factors: &[f64]) {
        if self.protection_intake != factors {
            self.protection_intake = factors.to_vec();
            self.dirty = true;
        }
    }

    /// The factors of [`Self::set_protection_intakes`] (empty: none), reached once the
    /// groundwater of the zones has renewed.
    pub fn protection_intakes(&self) -> &[f64] {
        &self.protection_intake
    }

    /// The factors that the intakes see today (empty: 1 everywhere).
    pub fn protection_intakes_now(&self) -> &[f64] {
        &self.intake_now
    }

    /// Renewal time of the groundwater of every unit, days (`intake_lag_days`).
    pub fn intake_lag_days(&self) -> &[f64] {
        &self.intake_lag_days
    }

    fn is_governed(&self, u: usize) -> bool {
        self.governed.get(u).copied().unwrap_or(true)
    }

    /// Land use of the units from the land-cover layer (crop, grass, other shares of the unit
    /// area); without it the area table of the package (`landuse-units.csv`) is used.
    pub fn set_land_shares(&mut self, shares: Vec<[f64; 3]>) {
        self.shares_override = Some(shares);
        self.dirty = true;
    }

    /// Multipliers of the fertiliser and road-salt laws in force (1 = no law).
    pub fn law_multipliers(&self) -> (f64, f64) {
        (self.fertiliser_multiplier, self.road_salt_multiplier)
    }

    /// Sources of a unit as last computed (land, roads after the road-salt law, people).
    pub fn unit_sources(&self, unit: usize) -> Option<&UnitSources> {
        self.unit_sources.get(unit)
    }

    /// Load that the plants of a unit hold back on a normal day, and the persons connected to them.
    pub fn held_back(&self, unit: usize) -> (Loads, f64) {
        let mut out = (Loads::default(), 0.0);
        let Some(u) = self.unit_sources.get(unit) else {
            return out;
        };
        for plant in &u.plants {
            let people = plant.people * u.plant_scale.max(0.0);
            let raw = domestic_load(people, &self.params.emission, &Removal::none());
            let left = domestic_load(people, &self.params.emission, &plant.level.removal());
            out.0 += raw + left * -1.0;
            out.1 += people;
        }
        out
    }

    /// Source coefficients in force (nitrogen surplus after the fertiliser law and the
    /// national series; salt dose and road width).
    pub fn source_params(&self) -> &SourceParams {
        &self.params
    }

    /// Factor on the combined-sewer overflow share of every unit (storm-water measures of the
    /// game; 1 = the regional share).
    /// Sets the land levers of every unit: `[buffer N retention, buffer P retention, drained
    /// share of the leaching, peat nitrate in kg N a year]`.
    pub fn set_land_levers(&mut self, levers: &[[f64; 4]]) {
        if self.land_levers != levers {
            self.land_levers = levers.to_vec();
            self.dirty = true;
        }
    }

    pub fn set_overflow_factors(&mut self, factors: &[f64]) {
        if self.overflow_factor != factors {
            self.overflow_factor = factors.to_vec();
            self.dirty = true;
        }
    }

    /// Sets the treatment level of every plant of `unit` to at least `level`.
    pub fn upgrade_plants(&mut self, unit: usize, level: TreatmentLevel) {
        for p in &mut self.plants[unit] {
            if level_rank(p.level) < level_rank(level) {
                p.level = level;
            }
        }
        self.dirty = true;
    }

    /// Persons served by the plants of a unit and their lowest treatment level (`None` without
    /// a plant), at the plant list's reference population.
    pub fn plant_summary(&self, unit: usize) -> Option<(f64, TreatmentLevel)> {
        let p = self.plants.get(unit)?;
        let lowest = p.iter().map(|p| p.level).min_by_key(|l| level_rank(*l))?;
        Some((p.iter().map(|p| p.people).sum(), lowest))
    }

    /// Mean flow of every reach found by the first pass, m3/s.
    pub fn mean_outflow_m3s(&self) -> &[f64] {
        &self.mean_outflow_m3s
    }

    fn scale_at(&self, year: f64, pick: fn(&(f64, f64, f64)) -> f64, reference: f64) -> f64 {
        let s: Vec<(f64, f64)> = self.surplus.iter().map(|r| (r.0, pick(r))).collect();
        if reference.is_nan() || reference.abs() < 1e-9 || s.is_empty() {
            1.0
        } else {
            (interp(&s, year) / reference).max(0.0)
        }
    }

    /// Recomputes the per-unit sources after a change of year, population, laws, plants or land.
    fn refresh(&mut self, year: i32) {
        // The leached share follows the running surplus of the recent years.
        if self.surplus_mean_mm.len() == self.units && self.water_mm.len() == self.units {
            let rule = self.leaching_rule();
            self.leaching_water = (0..self.units)
                .map(|u| {
                    let w = self.water_mm[u];
                    rule.factor(w[0], w[1], self.surplus_mean_mm[u])
                })
                .collect();
        }
        let t = f64::from(year) + 0.5;
        let rate = interp(&self.sewer, t + self.sewer_lead_years).clamp(0.0, 1.0);
        let calendar_rate = interp(&self.sewer, t).clamp(0.0, 1.0);
        let n_scale = self.scale_at(t, |s| s.1, self.n_ref);
        let p_scale = self.scale_at(t, |s| s.2, self.p_ref);
        self.params.crop_n_surplus = self.base.crop_n_surplus * n_scale;
        self.params.grass_n_surplus = self.base.grass_n_surplus * n_scale;
        self.params.crop_p_surplus = self.base.crop_p_surplus * p_scale;
        self.params.grass_p_surplus = self.base.grass_p_surplus * p_scale;
        let industrial = industry::unit_loads(&self.releases, year, self.units);
        for u in 0..self.units {
            let (crop, grass, other) = match &self.shares_override {
                Some(s) => (
                    s[u][0] * self.area_ha[u],
                    s[u][1] * self.area_ha[u],
                    s[u][2] * self.area_ha[u],
                ),
                None => (
                    self.landuse[u].crop,
                    self.landuse[u].grass,
                    self.landuse[u].other,
                ),
            };
            let reference = self.pop_ref.get(u).copied().unwrap_or(0.0);
            // The player's laws act on the governed units only.
            let (fertiliser, road_salt, sewer) = if self.is_governed(u) {
                let zones = self.protection.get(u).copied().unwrap_or(1.0);
                (
                    self.fertiliser_multiplier * zones,
                    self.road_salt_multiplier,
                    rate,
                )
            } else {
                let abroad = self.foreign_surplus.get(u).copied().unwrap_or(1.0);
                (abroad, 1.0, calendar_rate)
            };
            let mut levers = self.land_levers.get(u).copied().unwrap_or([0.0; 4]);
            let mut plants = self.plants[u].clone();
            if !self.is_governed(u) && fertiliser < 1.0 {
                levers[1] = 1.0 - (1.0 - levers[1]) * fertiliser;
                for p in &mut plants {
                    p.level = p.level.better();
                }
            }
            self.unit_sources[u] = UnitSources {
                people: self.pop.get(u).copied().unwrap_or(0.0),
                sewer_connection: sewer,
                plants,
                industry: industrial[u],
                plant_scale: if reference > 0.0 {
                    self.pop.get(u).copied().unwrap_or(0.0) / reference
                } else {
                    1.0
                },
                cropland_ha: crop,
                grassland_ha: grass,
                other_land_ha: other,
                other_deposition_n: self.other_deposition.get(u).copied(),
                subsurface_loss: self.subsurface_loss(u),
                salted_road_km: self.roads_km[u] * road_salt,
                n_surplus_multiplier: fertiliser,
                overflow_factor: self.overflow_factor.get(u).copied().unwrap_or(1.0),
                buffer_n_retention: levers[0],
                buffer_p_retention: levers[1],
                drained_leaching_share: levers[2],
                peat_n_kg_year: levers[3],
                leaching_water_factor: self.leaching_water.get(u).copied().unwrap_or(1.0),
                regional_n_surplus: self.regional_surplus.get(u).copied().unwrap_or([1.0; 2]),
                interflow_leaching_share: self.interflow.get(u).copied().unwrap_or(0.0),
            };
        }
        self.year = year;
        self.dirty = false;
    }

    /// Loss law of a unit between the soil and the groundwater (`nutrients.subsurface_seepage_share` switches it
    /// on), with the coefficients of its rock type and the running precipitation surplus.
    fn subsurface_loss(&self, u: usize) -> Option<SubsurfaceLoss> {
        let steep = self.table.num("nutrients.subsurface_seepage_share")?;
        // Flat land: the groundwater is the seepage; it falls to the share of steep land at the slope given.
        let seepage_share = match (
            self.table.num("nutrients.subsurface_seepage_slope_pct"),
            self.slope_pct.get(u),
        ) {
            (Some(full), Some(slope)) if full > 0.0 => {
                steep + (1.0 - steep) * (1.0 - slope / full).clamp(0.0, 1.0)
            }
            _ => steep,
        };
        let rock = self.redox.get(u).copied().unwrap_or(RedoxType::Other).key();
        let of_rock = |name: &str| self.table.num(&format!("subsurface_loss.{name}_{rock}"));
        Some(SubsurfaceLoss {
            water_mm: self.surplus_mean_mm.get(u).copied()?,
            soil_exponent: self.table.num("subsurface_loss.soil_exponent")?,
            k1: of_rock("k1")?,
            k2: of_rock("k2")?,
            b: of_rock("b")?,
            seepage_share,
        })
    }

    /// Public sewer share of the year (the series of the region, at the programme lead).
    pub fn sewer_share(&self, year: i32) -> f64 {
        interp(&self.sewer, f64::from(year) + 0.5 + self.sewer_lead_years).clamp(0.0, 1.0)
    }

    /// Public sewer share of the year last simulated.
    pub fn sewer_share_now(&self) -> f64 {
        self.sewer_share(self.year)
    }

    /// Sets the lead of the connection programme over the calendar, years.
    pub fn set_sewer_lead(&mut self, lead_years: f64) {
        if (lead_years - self.sewer_lead_years).abs() > 1e-12 {
            self.sewer_lead_years = lead_years;
            self.dirty = true;
        }
    }

    fn river_params(&self) -> RiverParams {
        let d = RiverParams::default();
        RiverParams {
            n_velocity: self
                .table
                .num("river.n_velocity_m_per_day")
                .unwrap_or(d.n_velocity),
            equilibrium_offset: self
                .table
                .num("river.equilibrium_offset_c")
                .unwrap_or(d.equilibrium_offset),
            heat_exchange: self
                .table
                .num("river.heat_exchange_w_m2_k")
                .unwrap_or(d.heat_exchange),
            ..d
        }
    }

    fn make_layer(
        &self,
        package: &Package,
        depth: Vec<f64>,
        leaching: Vec<f64>,
        tau: &[f64],
        local_t: Vec<f64>,
    ) -> QualityLayer {
        let n = self.units;
        let downstream: Vec<Option<usize>> = package.reaches.iter().map(|r| r.downstream).collect();
        let mut layer = QualityLayer::new(
            RiverQuality::new(downstream, depth, self.river_params()),
            vec![Loads::default(); n],
            local_t,
        );
        layer.boundary = self.boundary_water.clone();
        layer.groundwater = Some(GroundwaterQuality::new(
            GroundwaterParams {
                k_denit_per_day: self
                    .table
                    .num("groundwater.denitrification_per_day")
                    .unwrap_or(0.0),
                vadose_tanks: self.table.num("groundwater.vadose_tanks").unwrap_or(3.0) as usize,
            },
            leaching,
            tau,
            vec![
                self.table
                    .num("groundwater.recharge_tds_mg_l")
                    .unwrap_or(0.0);
                n
            ],
        ));
        if let Some(g) = layer.groundwater.as_mut() {
            let k = self.denitrification_per_day();
            if k.len() == n {
                g.k_denit_cell = k;
            }
            let half_life = (self
                .table
                .num("groundwater.denitrification_half_life_years"))
            .filter(|h| *h > 0.0);
            if let (Some(h), true) = (half_life, self.reduced_share.len() == n) {
                g.reduced = (self.reduced_share.iter())
                    .map(|&share| ReducedPart {
                        share,
                        k_per_day: std::f64::consts::LN_2 / (h * 365.25),
                        nitrate_n_g: 0.0,
                    })
                    .collect();
            }
            let area: Vec<f64> = package.reaches.iter().map(|r| r.area_km2).collect();
            let mixing = self.mixing_volumes_m3(&area, &package.karst_share);
            if mixing.len() == n {
                g.mixing_m3 = mixing;
            }
        }
        layer
    }

    /// Supply parameters (treatment trains per source class and the microbial baselines) of the
    /// quality table.
    pub fn supply_params(&self) -> SupplyParams {
        let t = &self.table;
        let mut sp = SupplyParams::default();
        let def = sp.trains.clone();
        sp.trains[SourceClass::Spring.index()] = train_from(t, "supply.spring_train", &def[0]);
        sp.trains[SourceClass::Aquifer.index()] = train_from(t, "supply.aquifer_train", &def[1]);
        sp.trains[SourceClass::River.index()] = train_from(t, "supply.river_train", &def[2]);
        sp.trains[SourceClass::Reservoir.index()] =
            train_from(t, "supply.reservoir_train", &def[3]);
        let set = |name: &str, target: &mut f64| {
            if let Some(v) = t.num(name) {
                *target = v;
            }
        };
        set("supply.virus_per_fc", &mut sp.virus_per_fc);
        set("supply.protozoa_per_fc", &mut sp.protozoa_per_fc);
        set("supply.spring_fc_base", &mut sp.spring_fc_base);
        set("supply.aquifer_fc_base", &mut sp.aquifer_fc_base);
        set(
            "supply.groundwater_rain_multiplier",
            &mut sp.groundwater_rain_multiplier,
        );
        set("supply.heavy_rain_runoff_mm", &mut sp.heavy_rain_runoff_mm);
        set("supply.handwashing", &mut sp.handwashing);
        set(
            "supply.baseline_incidence",
            &mut sp.health.baseline_incidence,
        );
        set("supply.case_fatality", &mut sp.health.case_fatality);
        set(
            "supply.cross_connection_share",
            &mut sp.cross_connection_share,
        );
        set("supply.sewage_fc_per_100ml", &mut sp.sewage_fc_per_100ml);
        let c = &mut sp.cholera;
        set("cholera.drinking_ml_per_day", &mut c.drinking_ml_per_day);
        set("cholera.alpha", &mut c.alpha);
        set("cholera.n50", &mut c.n50);
        set("cholera.vibrio_per_fc", &mut c.vibrio_per_fc);
        set("cholera.acid_barrier", &mut c.acid_barrier);
        set("cholera.severe_share", &mut c.severe_share);
        set("cholera.incubation_days", &mut c.incubation_days);
        set("cholera.infectious_days", &mut c.infectious_days);
        set("cholera.env_decay_per_day", &mut c.env_decay_per_day);
        set("cholera.river_decay_factor", &mut c.river_decay_factor);
        set(
            "cholera.immunity_loss_per_day",
            &mut c.immunity_loss_per_day,
        );
        set("cholera.direct_r0", &mut c.direct_r0);
        set("cholera.cfr_treated", &mut c.cfr_treated);
        set("cholera.cfr_untreated", &mut c.cfr_untreated);
        set("cholera.min_infectious", &mut c.min_infectious);
        let m = &mut sp.mobility;
        set("mobility.away_share", &mut m.away_share);
        set("mobility.destination_exponent", &mut m.destination_exponent);
        set("mobility.distance_km", &mut m.distance_km);
        sp
    }

    /// Attaches the quality layer to the spun-up `basin`. `cycle` is one cycle of forcing days
    /// (the spin-up cycle) for the first pass. With a water system on the basin the supply chain
    /// is attached too, with one node per unit.
    pub fn attach(
        &mut self,
        basin: Basin,
        package: &Package,
        cycle: &[Vec<Forcing>],
        year: i32,
    ) -> Basin {
        let n = self.units;
        // Pass one: mean flows and groundwater volumes of a probe copy without water use.
        let mut probe = basin.clone();
        probe.water = None;
        let day_count = cycle.len().max(1) as f64;
        let probe_layer = self.make_layer(
            package,
            vec![0.5; n],
            vec![0.0; n],
            &vec![5.0; n],
            vec![8.0; n],
        );
        probe = probe.with_quality(probe_layer);
        let mut mean_q = vec![0.0; n];
        let mut mean_t = vec![0.0; n];
        let mut mean_gw = vec![UnitGroundwater::default(); n];
        let mut mean_runoff = 0.0;
        // Annual precipitation, potential evapotranspiration and precipitation surplus (the water
        // leaving the soil: the unit's runoff with its groundwater drain, less the river water that
        // leaked into its cell) of every unit, mm.
        let year_days = 365.25;
        let mut water_mm = vec![[0.0_f64; 3]; n];
        for day in cycle {
            let d = probe.step(day);
            mean_runoff += d.runoff / day_count;
            for u in 0..n {
                let w = &mut water_mm[u];
                w[0] += day[u].precipitation * year_days / day_count;
                w[1] += day[u].pet * year_days / day_count;
                // River water that leaked into the cell and drains back is not water leaving
                // the soil.
                w[2] += (d.unit_runoff_mm.get(u).copied().unwrap_or(0.0)
                    - d.aquifer_leak_mm.get(u).copied().unwrap_or(0.0))
                    * year_days
                    / day_count;
            }
            for u in 0..n {
                mean_q[u] += d.outflow[u] / day_count;
                mean_t[u] += day[u].temperature / day_count;
                let (m, w) = (&mut mean_gw[u], &d.gw_water[u]);
                m.karst_share = w.karst_share;
                m.cell_volume += w.cell_volume / day_count;
                m.cell_drain += w.cell_drain / day_count;
                m.cell_pumping += w.cell_pumping / day_count;
                m.cell_recharge += w.cell_recharge / day_count;
                m.cell_leak += w.cell_leak / day_count;
                m.cell_leak_n_g += w.cell_leak_n_g / day_count;
                m.karst_volume += w.karst_volume / day_count;
                m.karst_spring += w.karst_spring / day_count;
                m.karst_input += w.karst_input / day_count;
            }
        }
        self.mean_outflow_m3s = mean_q.clone();
        self.mean_air_c = mean_t.clone();
        self.air_ema = mean_t.clone();
        self.mean_runoff_mm = mean_runoff.max(1e-6);
        self.prev_runoff_mm = vec![self.mean_runoff_mm; n];
        let rule = self.leaching_rule();
        self.leaching_water = water_mm
            .iter()
            .map(|w| rule.factor(w[0], w[1], w[2]))
            .collect();
        self.surplus_mean_mm = water_mm.iter().map(|w| w[2]).collect();
        let slope_range = self
            .table
            .num("nutrients.interflow_slope_from_pct")
            .zip(self.table.num("nutrients.interflow_slope_full_pct"));
        // With the subsurface loss law all water leaving the soil carries the same concentration, whatever the slope.
        let slope_range = self
            .table
            .num("nutrients.subsurface_seepage_share")
            .map(|_| (-1.0, 0.0))
            .or(slope_range);
        if let (Some((from, full)), true) = (slope_range, self.slope_pct.len() == n) {
            self.interflow = (0..n)
                .map(|u| {
                    // Runoff that never was groundwater: the unit's runoff less its drain and spring.
                    let g = &mean_gw[u];
                    let mm = |m3: f64| m3 * year_days / (package.reaches[u].area_km2 * 1000.0);
                    let unit_runoff = water_mm[u][2] + mm(g.cell_leak);
                    interflow_share(
                        mm(g.cell_recharge + g.karst_input),
                        unit_runoff - mm(g.cell_drain + g.karst_spring),
                        self.slope_pct[u],
                        [from, full],
                    )
                })
                .collect();
        }
        self.water_mm = water_mm;
        self.dirty = true;
        let t = &self.table;
        let local_t: Vec<f64> = mean_t.iter().map(|x| x + self.local_offset).collect();
        let depth: Vec<f64> = {
            let (dc, df, dmin) = (
                t.num("channel.depth_coefficient").unwrap_or(0.3),
                t.num("channel.depth_exponent").unwrap_or(0.4),
                t.num("channel.min_depth_m").unwrap_or(0.2),
            );
            mean_q
                .iter()
                .map(|q| (dc * q.max(1e-3).powf(df)).max(dmin))
                .collect()
        };
        let (vdepth, vtheta) = (
            t.num("groundwater.vadose_depth_m").unwrap_or(10.0),
            t.num("groundwater.vadose_water_content").unwrap_or(0.1),
        );
        let tau: Vec<f64> = (0..n)
            .map(|u| {
                let area_m2 = package.reaches[u].area_km2 * 1e6;
                let recharge_m3 = mean_gw[u].cell_recharge + mean_gw[u].karst_input;
                vadose_travel_time_years(vdepth, vtheta, recharge_m3 * 365.0 / area_m2 * 1000.0)
            })
            .collect();
        self.intake_lag_days = (0..n)
            .map(|u| {
                let g = &mean_gw[u];
                let water = g.cell_recharge.max(0.0) + g.cell_leak.max(0.0);
                let residence = if water > 0.0 {
                    (g.cell_volume / water).min(MAX_RESIDENCE_DAYS)
                } else {
                    MAX_RESIDENCE_DAYS
                };
                (tau[u] * 365.0).min(MAX_RESIDENCE_DAYS) + residence
            })
            .collect();
        self.refresh(year);
        let mut layer = self.make_layer(package, depth, vec![0.0; n], &tau, local_t);
        // Leaching of the first year and the groundwater steady state for the mean flows.
        let mut surface = vec![Loads::default(); n];
        for (u, load) in surface.iter_mut().enumerate() {
            let day = unit_day(
                &self.unit_sources[u],
                &self.params,
                self.mean_runoff_mm,
                self.mean_runoff_mm,
                self.mean_air_c[u],
            );
            if let Some(g) = layer.groundwater.as_mut() {
                g.leaching_n_g_day[u] = day.leaching_n_g;
            }
            *load = day.to_river;
        }
        for (u, body) in basin.river.waterbodies.iter().enumerate() {
            if let Some(b) = body {
                let mut lake = lake_box(b, mean_q[u], mean_t[u]);
                let key = match b {
                    Waterbody::Lake(_) => "lake.n_velocity_m_per_day",
                    Waterbody::Reservoir(_) => "lake.reservoir_n_velocity_m_per_day",
                };
                if let Some(v) = self.table.num(key) {
                    lake.river.n_velocity = v;
                }
                if let Some(theta) = self.table.num("lake.n_theta") {
                    lake.river.n_theta = theta;
                }
                layer.lakes[u] = Some(lake);
            }
        }
        if basin.water.is_some() {
            let people = self.node_people(year);
            self.distances_km = network_distances_km(&package.reaches);
            let mut system = SupplySystem::new(self.supply_params(), people);
            system.mixing = self.mixing(&system);
            layer.pathogen.decay_factor = system.params.cholera.river_decay_factor;
            layer.supply = Some(system);
            self.supply = true;
        }
        let mut out = basin.with_quality(layer);
        out.spin_up_groundwater_quality(&mean_gw);
        out.spin_up_lake_quality(&surface, &mean_gw, &mean_q, &mean_t);
        out
    }

    /// Computes again what [`SupplyQuality`]'s snapshot leaves out, after a restore.
    pub(crate) fn after_restore(&mut self, package: &Package) {
        if self.supply {
            self.distances_km = network_distances_km(&package.reaches);
        }
    }

    /// Gravity mixing of the people of the nodes (cholera; `docs/modules/quality.md`, Severe
    /// epidemics) for the people of `system`; one node per unit.
    fn mixing(&self, system: &SupplySystem) -> Mixing {
        if self.distances_km.len() != system.people.len() {
            return Mixing::default();
        }
        let people: Vec<f64> = system.people.iter().map(|p| p.public + p.private).collect();
        Mixing::gravity(&people, &self.distances_km, &system.params.mobility)
    }

    /// How the water acts on the leached share of the nitrogen surplus: the region table's
    /// `nutrients.leaching_water` ("constant", "ipcc" or "surplus" with the step table
    /// `nutrients.leaching_surplus_factor`, rows `[surplus mm, factor]`); constant without one.
    pub fn leaching_rule(&self) -> LeachingWater {
        match self.table.text("nutrients.leaching_water").as_deref() {
            Some("ipcc") => LeachingWater::Ipcc,
            Some("surplus") => {
                let rows: Vec<[f64; 2]> = self
                    .table
                    .node("nutrients.leaching_surplus_factor")
                    .map(|v| v.get("value").unwrap_or(v))
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|r| {
                                let r = r.as_array()?;
                                let num = |v: &Value| {
                                    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
                                };
                                Some([num(r.first()?)?, num(r.get(1)?)?])
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if rows.is_empty() {
                    LeachingWater::Constant
                } else {
                    LeachingWater::Surplus(rows)
                }
            }
            _ => LeachingWater::Constant,
        }
    }

    /// Leached share factor of the water of every unit (1 before the layer is attached).
    pub fn leaching_water_factors(&self) -> &[f64] {
        &self.leaching_water
    }

    /// Annual precipitation, potential evapotranspiration and precipitation surplus of every unit
    /// in the spin-up cycle, mm (empty before the layer is attached).
    pub fn water_mm(&self) -> &[[f64; 3]] {
        &self.water_mm
    }

    /// Running mean of the precipitation surplus of every unit, mm per year (empty before the
    /// layer is attached).
    pub fn surplus_mean_mm(&self) -> &[f64] {
        &self.surplus_mean_mm
    }

    /// People per demand node from the population of the year.
    pub fn node_people(&self, year: i32) -> Vec<NodePeople> {
        let sewer = self.sewer_share(year);
        (0..self.units)
            .map(|u| {
                let pop = self.pop.get(u).copied().unwrap_or(0.0);
                let conn = self.connected.get(u).copied().unwrap_or(0.0).min(pop);
                NodePeople {
                    public: conn,
                    private: pop - conn,
                    sewer_share: sewer,
                }
            })
            .collect()
    }

    /// Sets the loads of the day on the basin's quality layer; call before `Basin::step`.
    pub fn before_day(&mut self, basin: &mut Basin, forcing: &[Forcing], year: i32) {
        if self.dirty || year != self.year {
            self.refresh(year);
            if let Some(q) = basin.quality.as_mut()
                && let Some(s) = q.supply.as_mut()
            {
                s.people = self.node_people(year);
                s.mixing = self.mixing(s);
            }
        }
        // Water bodies placed since the layer was attached (dams of a later year, the player's
        // reservoirs) get a lake quality box.
        for (u, body) in basin.river.waterbodies.iter().enumerate() {
            if let (Some(b), Some(q)) = (body, basin.quality.as_mut())
                && q.lakes[u].is_none()
            {
                q.lakes[u] = Some(lake_box(b, self.mean_outflow_m3s[u], self.mean_air_c[u]));
            }
        }
        let Some(q) = basin.quality.as_mut() else {
            return;
        };
        follow_intake_factors(
            &mut self.intake_now,
            &self.protection_intake,
            &self.intake_lag_days,
        );
        q.intake_nitrate_factor.clone_from(&self.intake_now);
        for (u, f) in forcing.iter().enumerate().take(self.units) {
            self.air_ema[u] += (f.temperature - self.air_ema[u]) / 30.0;
            q.local_water_temp_c[u] = (self.mean_air_c[u]
                + self.local_offset
                + self.damping * (self.air_ema[u] - self.mean_air_c[u]))
                .max(0.1);
            let day = unit_day(
                &self.unit_sources[u],
                &self.params,
                self.prev_runoff_mm[u],
                // Interflow nitrate follows the unit's own mean runoff, so that its mass is kept.
                if self.interflow.is_empty() {
                    self.mean_runoff_mm
                } else {
                    (self.surplus_mean_mm[u] / 365.25).max(1e-6)
                },
                f.temperature,
            );
            q.loads[u] = day.to_river;
            if let Some(d) = q.pathogen.domestic_fc_cfu.get_mut(u) {
                *d = day.domestic.fc_cfu;
            }
            if let Some(g) = q.groundwater.as_mut() {
                g.leaching_n_g_day[u] = day.leaching_n_g;
            }
        }
    }

    /// Keeps the runoff of the day for the loads of the next, and moves the running surplus of the
    /// leaching rule (the unit's runoff with its drain, less the river water that leaked into its
    /// cell).
    pub fn after_day(&mut self, day: &BasinDay) {
        if day.unit_runoff_mm.len() == self.units {
            self.prev_runoff_mm.clone_from(&day.unit_runoff_mm);
            if self.surplus_mean_mm.len() == self.units {
                let tau = self
                    .table
                    .num("nutrients.leaching_surplus_days")
                    .unwrap_or(365.0);
                for (u, mean) in self.surplus_mean_mm.iter_mut().enumerate() {
                    let leak = day.aquifer_leak_mm.get(u).copied().unwrap_or(0.0);
                    *mean = running_surplus_mm(*mean, day.unit_runoff_mm[u] - leak, tau);
                }
            }
        }
    }

    /// Quality-table numbers by path (for the front end and tests).
    pub fn table_number(&self, path: &str) -> Option<f64> {
        self.table.num(path)
    }

    /// Treatment train of the quality table as stage names, by key (for example
    /// `supply.river_train`).
    pub fn table_text(&self, path: &str) -> Option<String> {
        self.table.text(path)
    }

    /// Source classes and their default trains, by name (for the unit inspector).
    pub fn default_trains(&self) -> BTreeMap<String, String> {
        ["spring", "aquifer", "river", "reservoir"]
            .iter()
            .filter_map(|c| {
                Some((
                    (*c).to_string(),
                    self.table.text(&format!("supply.{c}_train"))?,
                ))
            })
            .collect()
    }
}

/// Lake quality box of a water body from its reference geometry.
fn lake_box(body: &Waterbody, mean_outflow_m3s: f64, mean_air_c: f64) -> LakeReach {
    let area = body.reference_area_m2().max(1.0);
    let volume = body.storage_m3().max(0.05 * area * 5.0);
    LakeReach::from_geometry(
        area,
        volume,
        (mean_outflow_m3s * 86_400.0).max(1.0),
        5.0,
        mean_air_c.max(4.0),
    )
}

upstream_sim::snapshot! { SupplyQuality {
    saved {
        params: SourceParams,
        landuse: Vec<Landuse>,
        plants: Vec<Vec<Plant>>,
        releases: Vec<industry::Release>,
        sewer: Vec<(f64, f64)>,
        sewer_lead_years: f64,
        plant_reference_year: f64,
        pop: Vec<f64>,
        connected: Vec<f64>,
        pop_ref: Vec<f64>,
        unit_sources: Vec<UnitSources>,
        overflow_factor: Vec<f64>,
        land_levers: Vec<[f64; 4]>,
        shares_override: Option<Vec<[f64; 3]>>,
        redox: Vec<RedoxType>,
        mean_outflow_m3s: Vec<f64>,
        mean_air_c: Vec<f64>,
        mean_runoff_mm: f64,
        prev_runoff_mm: Vec<f64>,
        leaching_water: Vec<f64>,
        water_mm: Vec<[f64; 3]>,
        surplus_mean_mm: Vec<f64>,
        air_ema: Vec<f64>,
        local_offset: f64,
        damping: f64,
        fertiliser_multiplier: f64,
        road_salt_multiplier: f64,
        governed: Vec<bool>,
        #[serde(default)] foreign_surplus: Vec<f64>,
        #[serde(default)] protection: Vec<f64>,
        #[serde(default)] protection_intake: Vec<f64>,
        #[serde(default)] intake_now: Vec<f64>,
        #[serde(default)] intake_lag_days: Vec<f64>,
        #[serde(default)] interflow: Vec<f64>,
        supply: bool,
        year: i32,
        dirty: bool,
    }
    fixed { units, base, boundary_water, regional_surplus, other_deposition, slope_pct, roads_km, surplus, n_ref, p_ref, area_ha, table }
    runtime { distances_km, reduced_share }
} }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_intake_factor_follows_the_law_with_the_renewal_time() {
        let mut now = Vec::new();
        follow_intake_factors(&mut now, &[], &[3650.0]);
        assert!(now.is_empty(), "no law: nothing changes");
        for _ in 0..3650 {
            follow_intake_factors(&mut now, &[0.6, 1.0], &[3650.0, 3650.0]);
        }
        // One residence time: 1 - 1/e of the way (Chapra 1997, section 3.1).
        let want = 1.0 - 0.4 * (1.0 - (-1.0f64).exp());
        assert!((now[0] - want).abs() < 1e-9, "{now:?} {want}");
        assert_eq!(now[1], 1.0);
        // The law ends: the factor returns as slowly.
        for _ in 0..3650 {
            follow_intake_factors(&mut now, &[], &[3650.0, 3650.0]);
        }
        assert!(now[0] > want && now[0] < 1.0);
    }

    #[test]
    fn the_deposition_table_weighs_forest_and_open_land() {
        let dir = std::env::temp_dir().join(format!("upstream-deposition-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert!(read_deposition_units(&dir, 2).unwrap().is_empty());
        let cover = "unit,tree_ha,shrub_ha,grass_ha,crop_ha,built_ha,bare_ha,wetland_ha\n0,30,0,500,500,10,0,0\n1,0,0,10,0,0,0,0\n";
        fs::write(dir.join("landuse-units.csv"), cover).unwrap();
        fs::write(
            dir.join("deposition-units.csv"),
            "unit,forest_kg_ha,open_kg_ha\n0,20,12\n1,20,12\n",
        )
        .unwrap();
        // Farmland does not count: 30 ha of forest and 10 ha of built-up land.
        assert_eq!(read_deposition_units(&dir, 2).unwrap(), vec![18.0, 12.0]);
        assert!(read_deposition_units(&dir, 3).is_err(), "a unit is missing");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn levels_are_ordered() {
        assert!(level_rank(TreatmentLevel::None) < level_rank(TreatmentLevel::Primary));
        assert!(level_rank(TreatmentLevel::Secondary) < level_rank(TreatmentLevel::Advanced));
    }

    #[test]
    fn interpolation_holds_outside() {
        let s = [(2000.0, 1.0), (2010.0, 3.0)];
        assert_eq!(interp(&s, 1990.0), 1.0);
        assert_eq!(interp(&s, 2020.0), 3.0);
        assert!((interp(&s, 2005.0) - 2.0).abs() < 1e-12);
    }
}

#[cfg(test)]
mod health_plausibility_tests {
    use super::*;
    use upstream_sim::quality::aquifer::Guidelines;
    use upstream_sim::quality::health::{Group, Sanitation, Service, season_outcome};
    use upstream_sim::quality::treatment::Water;

    const COMMON: &str = include_str!("../../../regions/common/quality.toml");
    const AUSTRIA: &str = include_str!("../../../regions/austria/quality.toml");
    const RULES: &str = include_str!("../../../regions/common/rules.toml");

    /// Deaths per 100,000 people in one season of 91 days for the Austrian health inputs.
    fn deaths_per_100k(
        tap: &Water,
        access: Service,
        sanitation: Sanitation,
        flood: f64,
        filter: f64,
    ) -> f64 {
        let t = Tables::parse(COMMON, Some(AUSTRIA)).unwrap();
        let mut sp = SupplyParams::default();
        for (name, target) in [
            (
                "supply.baseline_incidence",
                &mut sp.health.baseline_incidence,
            ),
            ("supply.case_fatality", &mut sp.health.case_fatality),
            ("supply.handwashing", &mut sp.handwashing),
        ] {
            *target = t.need(name).unwrap();
        }
        let group = Group {
            people: 1.0e5,
            access,
            sanitation,
            handwashing: sp.handwashing,
            filter,
        };
        season_outcome(&sp.health, &Guidelines::default(), &group, tap, flood, 91.0).deaths
    }

    /// The cholera parameters of the common table and the code defaults are the same numbers.
    #[test]
    fn cholera_defaults_match_the_common_table() {
        let t = Tables::parse(COMMON, None).unwrap();
        let c = upstream_sim::quality::epidemic::CholeraParams::default();
        for (name, value) in [
            ("drinking_ml_per_day", c.drinking_ml_per_day),
            ("alpha", c.alpha),
            ("n50", c.n50),
            ("vibrio_per_fc", c.vibrio_per_fc),
            ("acid_barrier", c.acid_barrier),
            ("severe_share", c.severe_share),
            ("incubation_days", c.incubation_days),
            ("infectious_days", c.infectious_days),
            ("env_decay_per_day", c.env_decay_per_day),
            ("river_decay_factor", c.river_decay_factor),
            ("direct_r0", c.direct_r0),
            ("cfr_treated", c.cfr_treated),
            ("cfr_untreated", c.cfr_untreated),
            ("min_infectious", c.min_infectious),
        ] {
            let v = t.need(&format!("cholera.{name}")).unwrap();
            assert!((v - value).abs() < 1e-12, "{name}: {v} vs {value}");
        }
        let v = t.need("cholera.immunity_loss_per_day").unwrap();
        assert!((v - c.immunity_loss_per_day).abs() < 1e-5);
        let m = upstream_sim::quality::epidemic::MobilityParams::default();
        for (name, value) in [
            ("away_share", m.away_share),
            ("destination_exponent", m.destination_exponent),
            ("distance_km", m.distance_km),
        ] {
            let v = t.need(&format!("mobility.{name}")).unwrap();
            assert!((v - value).abs() < 1e-12, "{name}: {v} vs {value}");
        }
    }

    fn outbreak_threshold() -> f64 {
        let v: Value = toml::from_str(RULES).unwrap();
        v["health"]["outbreak_deaths_per_100k"].as_float().unwrap()
    }

    /// Normal Austrian conditions, even in 1950 (public supply, on-site sanitation only, no
    /// sewer, hand washing at the regional share): no outbreak event.
    #[test]
    fn normal_austrian_conditions_stay_below_the_outbreak_threshold() {
        let clean = Water::default();
        for sanitation in [Sanitation::Improved, Sanitation::Sewer] {
            let d = deaths_per_100k(&clean, Service::SafelyManaged, sanitation, 0.0, 0.0);
            assert!(d < 0.5 * outbreak_threshold(), "{sanitation:?}: {d}");
        }
        // The heaviest flood on treated, conforming water: a flood raises incidence by 1.4.
        let flood = deaths_per_100k(
            &clean,
            Service::SafelyManaged,
            Sanitation::Improved,
            1.0,
            0.0,
        );
        assert!(flood < outbreak_threshold(), "{flood}");
    }

    /// Failure of the water supply (flood, no treatment, faecal contamination above 100 per
    /// 100 mL, drops the service to unimproved): the outbreak event fires.
    #[test]
    fn a_flood_without_treatment_causes_an_outbreak() {
        let raw = Water {
            bacteria: 500.0,
            virus: 50.0,
            protozoa: 5.0,
            ..Water::default()
        };
        let d = deaths_per_100k(&raw, Service::SafelyManaged, Sanitation::Improved, 1.0, 0.0);
        assert!(d >= outbreak_threshold(), "{d}");
        let normal = deaths_per_100k(
            &Water::default(),
            Service::SafelyManaged,
            Sanitation::Improved,
            0.0,
            0.0,
        );
        assert!(d > 2.5 * normal, "{d} against {normal}");
    }

    /// The Austrian case fatality is far below the low-income default that gave 4 to 8 deaths
    /// per 100,000 and season in a normal campaign.
    #[test]
    fn the_regional_case_fatality_replaces_the_low_income_default() {
        let t = Tables::parse(COMMON, Some(AUSTRIA)).unwrap();
        let cfr = t.need("supply.case_fatality").unwrap();
        assert!(cfr < SupplyParams::default().health.case_fatality / 5.0);
    }
}
