//! The land phase of a basin day as flat arrays, for engines that step many land columns at once
//! (the GPU engine of `sim/upstream-gpu`, `docs/modules/gpu.md`).
//!
//! The land phase of [`crate::basin::Basin::step_weather`] steps every unit's land column (with
//! its land-cover tiles) independently of the other units: degree-day snow, the frozen-ground
//! index, interception, crop coefficient and CO2 effect, impervious runoff and soakaways, the
//! single-store or layered soil (infiltration excess, daily or from hourly rain shares, root
//! uptake) and the response routine. Everything else of the day (karst, glaciers, water use,
//! aquifer, wetlands, routing, quality) stays on the CPU and receives the land fluxes.
//!
//! This module defines the seam:
//!
//! - [`LandPack`]: the static description of a batch of *lanes* (one lane is the land column of
//!   one unit of one basin; a batch holds the units of one basin or of many ensemble members) and
//!   their *tiles* (one per stepped land-cover class, or one neutral tile without land cover),
//!   with every parameter the kernel needs, derived quantities precomputed here in f64;
//! - the state of the tiles as flat arrays ([`STATE`] values per tile) and the day's inputs
//!   ([`LandDay`]) and outputs ([`OUT`] values per lane);
//! - the traits [`LandEngine`] and [`LandRun`] that an engine implements on these arrays;
//! - [`LandHandle`], attached to a basin (`Basin::land_engine`), which runs the land phase of one
//!   basin on the engine with the CPU state authoritative: the state goes to the engine and back
//!   every day, so every other part of the model (land-use change, glacier year end, spin-up
//!   scaling, the CPU fallback on any day) sees and changes the state as before.
//!
//! The CPU land phase (`Basin::land_phase_cpu`) is the reference. Without an engine attached the
//! basin runs it unchanged and gives bit-identical results to the model before this module.
//!
//! Units: as in [`crate::land`]: mm, mm per day, degrees C, days.

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::basin::{Basin, DayStart, unit_land_params};
use crate::land::{Fluxes, Forcing, Params, State};
use crate::landcover::params::ClassParams;

/// Values per tile in the state array: snow, soil, subsoil, upper zone, lower zone, frost index.
pub const STATE: usize = 6;

/// Outputs per lane: the nine fluxes of [`Fluxes`], the aggregated column state ([`STATE`]
/// values) and the runoff of the connected impervious surfaces (mm over the unit's land).
pub const OUT: usize = 16;

/// Inputs per lane and day: precipitation, temperature, reference evapotranspiration (mm, degrees
/// C, mm), and the lane's mode of the day (bit 0: hourly rain shares given, bit 1: synchronise the
/// tiles to the column given in the day's column section, bit 2: draw the hourly rain on the
/// engine).
pub const DAY_IN: usize = 4;

/// Mode bits of [`DAY_IN`] (stored as an f32-exact integer).
pub const MODE_HOURS: u32 = 1;
pub const MODE_SYNC: u32 = 2;
pub const MODE_ENGINE_HOURS: u32 = 4;

/// Lane parameters (index into a lane's row of [`LandPack::lane`]).
pub mod lane {
    pub const RAIN_CORRECTION: usize = 0;
    pub const SNOW_CORRECTION: usize = 1;
    pub const DEGREE_DAY: usize = 2;
    pub const T_RAIN: usize = 3;
    pub const T_SNOW: usize = 4;
    pub const T_MELT: usize = 5;
    pub const LP_RATIO: usize = 6;
    pub const BETA: usize = 7;
    /// Drained fractions `1 - exp(-1/k)` of the three response stores.
    pub const DRAIN0: usize = 8;
    pub const DRAIN1: usize = 9;
    pub const DRAIN2: usize = 10;
    pub const UPPER_THRESHOLD: usize = 11;
    pub const PERCOLATION: usize = 12;
    /// 1 with the frozen-ground index, else 0; then its constants.
    pub const FROST: usize = 13;
    pub const FROST_DECAY: usize = 14;
    pub const FROST_K_COLD: usize = 15;
    pub const FROST_K_WARM: usize = 16;
    pub const FROST_DENSITY: usize = 17;
    pub const FROST_THAWED: usize = 18;
    pub const FROST_FROZEN: usize = 19;
    /// 1 with the layered soil, else 0; then its lane constants.
    pub const LAYERS: usize = 20;
    pub const UPTAKE_CRITICAL: usize = 21;
    /// Repellency, already clamped to 0..1.
    pub const REPELLENCY: usize = 22;
    pub const REPELLENCY_WETNESS: usize = 23;
    /// Air pressure for the CO2 factor, kPa.
    pub const PRESSURE: usize = 24;
    /// Disconnected share of the impervious surface (soakaways), 0..1.
    pub const DISCONNECTED: usize = 25;
    /// First tile and number of tiles (f32-exact integers).
    pub const FIRST_TILE: usize = 26;
    pub const TILES: usize = 27;
    /// Index of the unit in its basin (seeds the hourly rain).
    pub const UNIT: usize = 28;
    /// Field capacity of the lane (the HBV store without land cover), mm.
    pub const FIELD_CAPACITY: usize = 29;
    pub const COUNT: usize = 32;
}

/// Tile parameters (index into a tile's row of [`LandPack::tile`]).
pub mod tile {
    pub const SHARE: usize = 0;
    pub const IMPERVIOUS: usize = 1;
    pub const KC_MIN: usize = 2;
    pub const KC_MAX: usize = 3;
    pub const LAI_MIN: usize = 4;
    pub const LAI_MAX: usize = 5;
    pub const LAI_STORAGE: usize = 6;
    pub const WET_EVAP: usize = 7;
    /// Melt factor of the class relative to the reference mix.
    pub const MELT_SCALE: usize = 8;
    pub const CO2_SENSITIVITY: usize = 9;
    /// 1 when the CO2 factor applies (land-cover tiles), 0 for the neutral tile.
    pub const CO2_ON: usize = 10;
    /// Field capacity of the tile's soil, mm.
    pub const FIELD_CAPACITY: usize = 11;
    /// Capacities of topsoil and subsoil, mm, and the topsoil share of the roots.
    pub const TOP: usize = 12;
    pub const SUB: usize = 13;
    pub const ROOT_TOP: usize = 14;
    /// Infiltration capacity before repellency, mm/day: without and with the day's hourly rain
    /// (the hours bring the unit's compaction into force; see `Basin::unit_land_params`).
    pub const INFILTRATION: usize = 15;
    pub const INFILTRATION_HOURS: usize = 16;
    /// Index of the land-cover class (for the per-class evapotranspiration).
    pub const CLASS: usize = 17;
    pub const COUNT: usize = 20;
}

/// Global parameters ([`LandPack::global`]).
pub mod global {
    pub const PEAK_DOY: usize = 0;
    pub const KC_SCALE: usize = 1;
    pub const INTERCEPTION_SCALE: usize = 2;
    pub const WIND: usize = 3;
    pub const CO2_PPM: usize = 4;
    pub const CO2_REFERENCE: usize = 5;
    pub const CO2_SLOPE: usize = 6;
    /// 1 when the columns keep their lower zone (no aquifer), else 0.
    pub const LOWER_ZONE: usize = 7;
    pub const COUNT: usize = 8;
}

/// Output values of a lane ([`OUT`]).
pub mod out {
    pub const RAIN: usize = 0;
    pub const SNOWFALL: usize = 1;
    pub const MELT: usize = 2;
    pub const ET: usize = 3;
    pub const RECHARGE: usize = 4;
    pub const PERCOLATION: usize = 5;
    pub const FAST: usize = 6;
    pub const INTERFLOW: usize = 7;
    pub const BASEFLOW: usize = 8;
    /// The aggregated column state starts here ([`super::STATE`] values).
    pub const STATE: usize = 9;
    pub const SEALED: usize = 15;
}

/// Static description of a batch of lanes. Lanes are ordered member by member, unit by unit:
/// lane `m * units + u`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LandPack {
    pub lanes: usize,
    pub units: usize,
    pub tiles: usize,
    /// `lanes x lane::COUNT`.
    pub lane: Vec<f64>,
    /// `tiles x tile::COUNT`.
    pub tile: Vec<f64>,
    pub global: Vec<f64>,
    /// Land-cover class of every tile, `None` for the neutral tile of a unit without land cover
    /// (CPU side, for unpacking).
    pub tile_class: Vec<Option<usize>>,
}

/// Inputs of one day for a batch.
#[derive(Clone, Debug, Default)]
pub struct LandDay {
    pub day_of_year: u32,
    /// `lanes x DAY_IN`.
    pub input: Vec<f64>,
    /// `lanes x STATE` when any lane synchronises its tiles to its column, else empty.
    pub columns: Vec<f64>,
    /// `lanes x 24` hourly rain shares when any lane has them, else empty.
    pub hours: Vec<f64>,
    /// Day counter of the hourly rain (as [`crate::subdaily::SubdailyLayer`] counts its days) and
    /// its seed, for engines that draw the hours.
    pub hours_day: u64,
    pub hours_seed: u64,
}

/// What [`LandRun::step`] returns.
#[derive(Clone, Debug, Default)]
pub struct LandOut {
    /// `lanes x OUT`.
    pub lane: Vec<f64>,
    /// With `read_tiles`: the tile state after the day (`tiles x STATE`) and the
    /// evapotranspiration of every tile (mm over the tile).
    pub tile_state: Vec<f64>,
    pub tile_et: Vec<f64>,
    /// With engine hours: the hourly rain of every lane (mm per hour, `lanes x 24`).
    pub hours: Vec<f64>,
}

/// An engine that steps the land phase of a batch (the GPU, `sim/upstream-gpu`).
pub trait LandEngine: Send + Sync + fmt::Debug {
    /// Name for the interface ("NVIDIA RTX ...").
    fn name(&self) -> String;
    /// Opens a run for a batch of the shape of `pack`.
    fn open(&self, pack: &LandPack) -> Result<Box<dyn LandRun>, String>;
    /// Whether the engine can draw the hourly rain of the nested units itself (the cascade of
    /// [`crate::rain_cascade`]); `false` takes the hours from the CPU.
    fn draws_hours(&self) -> bool {
        false
    }
}

/// A batch opened on an engine. The tile state stays on the engine between the steps.
pub trait LandRun: Send {
    /// Replaces the static description (same numbers of lanes and tiles as the pack the run was
    /// opened with).
    fn set_static(&mut self, pack: &LandPack) -> Result<(), String>;
    /// Replaces the tile state (`tiles x STATE`).
    fn set_state(&mut self, state: &[f64]) -> Result<(), String>;
    /// Sets the hourly rain of the day before of every lane (`lanes x 24`, mm per hour), the
    /// state of an engine that draws the hours.
    fn set_hours_state(&mut self, _hours: &[f64]) -> Result<(), String> {
        Err("this engine does not draw the hours".into())
    }
    /// Steps one day; with `read_tiles` the tile state and evapotranspiration come back as well.
    fn step(&mut self, day: &LandDay, read_tiles: bool) -> Result<LandOut, String>;
}

/// The parameters of the lane of unit `u` of `basin` and of its tiles, appended to `pack`.
fn push_unit(pack: &mut LandPack, basin: &Basin, u: usize) {
    let base = basin.unit_land.as_deref();
    let p = unit_land_params(
        base,
        &basin.params.land,
        &basin.compaction,
        basin.compaction_reference,
        u,
        None,
    );
    let ph = unit_land_params(
        base,
        &basin.params.land,
        &basin.compaction,
        basin.compaction_reference,
        u,
        Some([0.0; 24]),
    );
    let p: &Params = p.as_ref();
    let ph: &Params = ph.as_ref();
    let drain = |k: f64| 1.0 - (-1.0 / k.max(f64::MIN_POSITIVE)).exp();
    let mut row = vec![0.0; lane::COUNT];
    row[lane::RAIN_CORRECTION] = p.rain_correction;
    row[lane::SNOW_CORRECTION] = p.snow_correction;
    row[lane::DEGREE_DAY] = p.degree_day_factor;
    row[lane::T_RAIN] = p.t_rain;
    row[lane::T_SNOW] = p.t_snow;
    row[lane::T_MELT] = p.t_melt;
    row[lane::LP_RATIO] = p.lp_ratio;
    row[lane::BETA] = p.beta;
    row[lane::DRAIN0] = drain(p.k0);
    row[lane::DRAIN1] = drain(p.k1);
    row[lane::DRAIN2] = drain(p.k2);
    row[lane::UPPER_THRESHOLD] = p.upper_threshold;
    row[lane::PERCOLATION] = p.percolation;
    row[lane::FIELD_CAPACITY] = p.field_capacity;
    if let Some(f) = &p.frost {
        row[lane::FROST] = 1.0;
        row[lane::FROST_DECAY] = f.decay;
        row[lane::FROST_K_COLD] = f.snow_k_cold;
        row[lane::FROST_K_WARM] = f.snow_k_warm;
        row[lane::FROST_DENSITY] = f.snow_density;
        row[lane::FROST_THAWED] = f.thawed_below;
        row[lane::FROST_FROZEN] = f.frozen_above;
    }
    if let Some(l) = &p.layers {
        row[lane::LAYERS] = 1.0;
        row[lane::UPTAKE_CRITICAL] = l.uptake_critical;
        row[lane::REPELLENCY] = l.repellency.clamp(0.0, 1.0);
        row[lane::REPELLENCY_WETNESS] = l.repellency_wetness;
    }
    row[lane::UNIT] = u as f64;
    let first = pack.tiles;
    // Tile rows: the tile's land parameters (as `LandCover::tile_params` derives them) give the
    // capacities, the root share and the infiltration capacity before repellency.
    let push_tile = |pack: &mut LandPack,
                     class: Option<(usize, &ClassParams)>,
                     share: f64,
                     tp: &Params,
                     tph: &Params,
                     melt_scale: f64| {
        let mut t = vec![0.0; tile::COUNT];
        t[tile::SHARE] = share;
        t[tile::MELT_SCALE] = melt_scale;
        t[tile::FIELD_CAPACITY] = tp.field_capacity;
        match class {
            Some((k, c)) => {
                t[tile::IMPERVIOUS] = c.impervious;
                t[tile::KC_MIN] = c.kc_min;
                t[tile::KC_MAX] = c.kc_max;
                t[tile::LAI_MIN] = c.lai_min;
                t[tile::LAI_MAX] = c.lai_max;
                t[tile::LAI_STORAGE] = c.lai_storage_mm;
                t[tile::WET_EVAP] = c.wet_evap_ratio;
                t[tile::CO2_SENSITIVITY] = c.co2_sensitivity;
                t[tile::CO2_ON] = 1.0;
                t[tile::CLASS] = k as f64;
            }
            None => {
                t[tile::KC_MIN] = 1.0;
                t[tile::KC_MAX] = 1.0;
            }
        }
        if let (Some(l), Some(lh)) = (&tp.layers, &tph.layers) {
            let (top, sub) = l.capacities(tp.field_capacity.max(1e-9));
            t[tile::TOP] = top;
            t[tile::SUB] = sub;
            t[tile::ROOT_TOP] = l.topsoil_root_fraction();
            t[tile::INFILTRATION] = infiltration_base(l);
            t[tile::INFILTRATION_HOURS] = infiltration_base(lh);
        }
        pack.tile.extend_from_slice(&t);
        pack.tile_class.push(class.map(|(k, _)| k));
        pack.tiles += 1;
    };
    match &basin.landcover {
        Some(cover) => {
            row[lane::PRESSURE] = cover.pressure_kpa[u];
            row[lane::DISCONNECTED] = cover.disconnected[u];
            let skip = cover.skip_empty_tiles && !cover.step_all.get(u).copied().unwrap_or(false);
            for (k, class) in cover.classes.iter().enumerate() {
                let share = cover.shares[u][k];
                if skip && share == 0.0 {
                    continue;
                }
                let tp = cover.tile_params(p, class);
                let tph = cover.tile_params(ph, class);
                let melt = class.melt_scale / cover.reference_melt_scale;
                push_tile(pack, Some((k, class)), share, &tp, &tph, melt);
            }
        }
        None => push_tile(pack, None, 1.0, p, ph, 1.0),
    }
    row[lane::FIRST_TILE] = first as f64;
    row[lane::TILES] = (pack.tiles - first) as f64;
    pack.lane.extend_from_slice(&row);
    pack.lanes += 1;
}

/// `infiltration_capacity_mm * infiltration_factor * 10^(-decades (compaction - reference))`, the
/// part of [`crate::soil::SoilLayers::infiltration_capacity`] that does not depend on the day.
fn infiltration_base(l: &crate::soil::SoilLayers) -> f64 {
    let compaction = 10f64.powf(
        -l.compaction_decades
            * (l.compaction.clamp(0.0, 1.0) - l.compaction_reference.clamp(0.0, 1.0)),
    );
    l.infiltration_capacity_mm * l.infiltration_factor * compaction
}

impl LandPack {
    /// The batch of all units of `members` (basins of the same network: one member, or the
    /// members of an ensemble). Units are stepped as `Basin::land_phase_cpu` steps them; the
    /// global values (land-cover phenology, CO2, the lower zone) come from the first member.
    pub fn from_basins(members: &[&Basin]) -> Self {
        let first = members.first().expect("at least one basin");
        let units = first.columns.len();
        let mut pack = LandPack {
            units,
            global: vec![0.0; global::COUNT],
            ..LandPack::default()
        };
        for b in members {
            assert_eq!(b.columns.len(), units, "members of one network");
            for u in 0..units {
                push_unit(&mut pack, b, u);
            }
        }
        if let Some(c) = &first.landcover {
            pack.global[global::PEAK_DOY] = c.peak_doy;
            pack.global[global::KC_SCALE] = c.params.kc_scale;
            pack.global[global::INTERCEPTION_SCALE] = c.params.interception_scale;
            pack.global[global::WIND] = c.wind_2m_ms;
            pack.global[global::CO2_PPM] = c.co2_ppm;
            pack.global[global::CO2_REFERENCE] = c.co2_reference_ppm;
            pack.global[global::CO2_SLOPE] = c.co2_slope_per_ppm;
        } else {
            pack.global[global::KC_SCALE] = 1.0;
            pack.global[global::INTERCEPTION_SCALE] = 1.0;
        }
        pack.global[global::LOWER_ZONE] = if first.aquifer.is_none() { 1.0 } else { 0.0 };
        pack
    }

    /// Lane row.
    pub fn lane_row(&self, l: usize) -> &[f64] {
        &self.lane[l * lane::COUNT..(l + 1) * lane::COUNT]
    }

    /// Tiles of lane `l` (range into the tile rows).
    pub fn lane_tiles(&self, l: usize) -> std::ops::Range<usize> {
        let r = self.lane_row(l);
        let first = r[lane::FIRST_TILE] as usize;
        first..first + r[lane::TILES] as usize
    }
}

/// Appends the tile state of `basin` in the order of its lanes in a [`LandPack`] built from it.
/// With land cover the tiles are those of the cover (after `LandCover::sync_to_column`, which the
/// caller has run); without it the column is the tile.
pub fn pack_state(basin: &Basin, pack: &LandPack, member: usize, out: &mut Vec<f64>) {
    let push = |out: &mut Vec<f64>, s: &State| {
        out.extend_from_slice(&[s.snow, s.soil, s.subsoil, s.upper, s.lower, s.frost]);
    };
    for u in 0..pack.units {
        let l = member * pack.units + u;
        for t in pack.lane_tiles(l) {
            match (pack.tile_class[t], &basin.landcover) {
                (Some(k), Some(cover)) => push(out, &cover.tiles[u][k]),
                _ => push(out, &basin.columns[u]),
            }
        }
    }
}

fn state_of(v: &[f64]) -> State {
    State {
        snow: v[0],
        soil: v[1],
        subsoil: v[2],
        upper: v[3],
        lower: v[4],
        frost: v[5],
    }
}

/// The fluxes of lane `l` of a step's output.
pub fn lane_fluxes(out_lane: &[f64]) -> Fluxes {
    Fluxes {
        rain: out_lane[out::RAIN],
        snowfall: out_lane[out::SNOWFALL],
        melt: out_lane[out::MELT],
        evapotranspiration: out_lane[out::ET],
        recharge: out_lane[out::RECHARGE],
        percolation: out_lane[out::PERCOLATION],
        fast_runoff: out_lane[out::FAST],
        interflow: out_lane[out::INTERFLOW],
        baseflow: out_lane[out::BASEFLOW],
    }
}

/// Applies the outputs of member `member` to its basin: the columns become the aggregated
/// state, the land cover's records of the day (evapotranspiration, sealed runoff) are set, and
/// with `tiles` (`tile_state`, `tile_et` of the step) the tile states as well. Returns the
/// fluxes of every unit.
pub fn apply_outputs(
    basin: &mut Basin,
    pack: &LandPack,
    member: usize,
    lane_out: &[f64],
    tiles: Option<(&[f64], &[f64])>,
) -> Vec<Fluxes> {
    let units = pack.units;
    let mut fluxes = Vec::with_capacity(units);
    for u in 0..units {
        let l = member * units + u;
        let o = &lane_out[l * OUT..(l + 1) * OUT];
        let f = lane_fluxes(o);
        basin.columns[u] = state_of(&o[out::STATE..out::STATE + STATE]);
        if let Some(cover) = basin.landcover.as_mut() {
            cover.last_et[u] = f.evapotranspiration;
            cover.last_sealed[u] = o[out::SEALED];
            if let Some((state, et)) = tiles {
                for v in cover.last_class_et[u].iter_mut() {
                    *v = 0.0;
                }
                for t in pack.lane_tiles(l) {
                    if let Some(k) = pack.tile_class[t] {
                        cover.tiles[u][k] = state_of(&state[t * STATE..(t + 1) * STATE]);
                        cover.last_class_et[u][k] = et[t];
                    }
                }
                // The column as the CPU aggregates the tiles (in f64), so that tomorrow's
                // synchronisation finds them in agreement.
                basin.columns[u] = cover.aggregate(u);
            }
        }
        fluxes.push(f);
    }
    fluxes
}

/// The day's inputs of member `member` (lanes `member * units ..`), written into `day`.
pub fn write_inputs(
    day: &mut LandDay,
    pack: &LandPack,
    member: usize,
    forcing: &[Forcing],
    shapes: &[Option<[f64; 24]>],
    engine_hours: Option<&[bool]>,
) {
    let units = pack.units;
    if day.input.len() != pack.lanes * DAY_IN {
        day.input = vec![0.0; pack.lanes * DAY_IN];
    }
    let any_hours = shapes.iter().any(Option::is_some);
    if any_hours && day.hours.len() != pack.lanes * 24 {
        day.hours = vec![0.0; pack.lanes * 24];
    }
    for u in 0..units {
        let l = member * units + u;
        let f = &forcing[u];
        let mut mode = 0;
        if let Some(s) = shapes[u] {
            mode |= MODE_HOURS;
            day.hours[l * 24..(l + 1) * 24].copy_from_slice(&s);
        }
        if engine_hours.is_some_and(|n| n.get(u).copied().unwrap_or(false)) {
            mode |= MODE_ENGINE_HOURS;
        }
        day.input[l * DAY_IN..(l + 1) * DAY_IN].copy_from_slice(&[
            f.precipitation,
            f.temperature,
            f.pet,
            f64::from(mode),
        ]);
    }
}

/// Marks every lane of member `member` to synchronise its tiles to the basin's columns (the
/// state the CPU part of the day may have changed: lower-zone water without an aquifer, the
/// glacier year end).
pub fn write_columns(day: &mut LandDay, pack: &LandPack, member: usize, basin: &Basin) {
    let units = pack.units;
    if day.columns.len() != pack.lanes * STATE {
        day.columns = vec![0.0; pack.lanes * STATE];
    }
    for u in 0..units {
        let l = member * units + u;
        let s = &basin.columns[u];
        day.columns[l * STATE..(l + 1) * STATE]
            .copy_from_slice(&[s.snow, s.soil, s.subsoil, s.upper, s.lower, s.frost]);
        let m = day.input[l * DAY_IN + 3] as u32 | MODE_SYNC;
        day.input[l * DAY_IN + 3] = f64::from(m);
    }
}

/// A land engine attached to one basin ([`Basin::land_engine`]).
///
/// Every day the land-cover tiles are synchronised to the columns on the CPU, the static
/// description is rebuilt and sent when it changed (land use, compaction, CO2, parameters), the
/// state goes to the engine, the engine steps the day and the state comes back. Cloning the
/// handle (a cloned basin) shares the engine but opens its own run.
pub struct LandHandle {
    pub engine: Arc<dyn LandEngine>,
    /// Draw the hourly rain of the nested units on the engine (when it can).
    pub engine_hours: bool,
    run: Mutex<Option<(LandPack, Box<dyn LandRun>)>>,
    failed: Mutex<Option<String>>,
}

impl fmt::Debug for LandHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LandHandle")
            .field("engine", &self.engine.name())
            .field("engine_hours", &self.engine_hours)
            .finish()
    }
}

impl Clone for LandHandle {
    fn clone(&self) -> Self {
        Self {
            engine: Arc::clone(&self.engine),
            engine_hours: self.engine_hours,
            run: Mutex::new(None),
            failed: Mutex::new(None),
        }
    }
}

impl LandHandle {
    pub fn new(engine: Arc<dyn LandEngine>) -> Self {
        Self {
            engine,
            engine_hours: false,
            run: Mutex::new(None),
            failed: Mutex::new(None),
        }
    }

    /// Whether the hours of the nested units are drawn on the engine.
    pub fn hours_on_engine(&self) -> bool {
        self.engine_hours && self.engine.draws_hours()
    }

    /// Records a failure of the engine (the day then runs on the CPU); the first one is printed.
    pub fn report_failure(&self, error: &str) {
        let mut f = self.failed.lock().expect("land handle");
        if f.is_none() {
            eprintln!(
                "land engine {}: {error}; this day runs on the CPU",
                self.engine.name()
            );
            *f = Some(error.to_string());
        }
        *self.run.lock().expect("land handle") = None;
    }

    /// The first failure, if any.
    pub fn failure(&self) -> Option<String> {
        self.failed.lock().expect("land handle").clone()
    }

    /// The land phase of `basin` for one day on the engine.
    pub fn step_basin(
        &self,
        basin: &mut Basin,
        forcing: &[Forcing],
        start: &DayStart,
        _lower_zone: bool,
    ) -> Result<Vec<Fluxes>, String> {
        if let Some(cover) = basin.landcover.as_mut() {
            for (u, column) in basin.columns.iter().enumerate() {
                cover.sync_to_column(u, column);
            }
        }
        let pack = LandPack::from_basins(&[basin]);
        let mut guard = self.run.lock().map_err(|e| e.to_string())?;
        let reopen = match guard.as_ref() {
            Some((old, _)) => old.lanes != pack.lanes || old.tiles != pack.tiles,
            None => true,
        };
        if reopen {
            let run = self.engine.open(&pack)?;
            *guard = Some((pack.clone(), run));
        }
        let (old, run) = guard.as_mut().expect("opened");
        if *old != pack {
            run.set_static(&pack)?;
            *old = pack;
        }
        let pack = &*old;
        let mut state = Vec::with_capacity(pack.tiles * STATE);
        pack_state(basin, pack, 0, &mut state);
        run.set_state(&state)?;
        let nested: Option<Vec<bool>> = if start.engine_hours {
            let sd = basin
                .subdaily
                .as_mut()
                .ok_or("hours without a sub-daily layer")?;
            let mut prev = Vec::with_capacity(pack.lanes * 24);
            for u in 0..pack.units {
                prev.extend_from_slice(&sd.prev_hours(u));
            }
            run.set_hours_state(&prev)?;
            Some((0..pack.units).map(|u| sd.is_nested(u)).collect())
        } else {
            None
        };
        let mut day = LandDay {
            day_of_year: basin.day_of_year,
            ..LandDay::default()
        };
        if let Some(sd) = basin.subdaily.as_mut().filter(|_| start.engine_hours) {
            // The day counter advances as `SubdailyLayer::begin_day` would advance it.
            day.hours_day = sd.advance_day();
            day.hours_seed = sd.seed;
        }
        write_inputs(&mut day, pack, 0, forcing, &start.shapes, nested.as_deref());
        let out = run.step(&day, true)?;
        let fluxes = apply_outputs(
            basin,
            pack,
            0,
            &out.lane,
            Some((&out.tile_state, &out.tile_et)),
        );
        if start.engine_hours
            && let Some(sd) = basin.subdaily.as_mut()
        {
            for (u, f) in forcing.iter().enumerate().take(pack.units) {
                if sd.is_nested(u) {
                    let mut h = [0.0; 24];
                    h.copy_from_slice(&out.hours[u * 24..(u + 1) * 24]);
                    sd.set_hours(u, h, f.precipitation.max(0.0));
                }
            }
        }
        Ok(fluxes)
    }
}

/// Basins of one network stepped in lockstep with their land phase batched on an engine: the
/// members of an ensemble, or one basin run over many days (the flood record). The land state
/// stays on the engine; every day the CPU part of each member's day runs on a rayon pool.
pub struct Lockstep {
    pub members: Vec<Basin>,
    pack: LandPack,
    run: Box<dyn LandRun>,
    engine_hours: bool,
    nested: Vec<bool>,
    day: LandDay,
    pool: rayon::ThreadPool,
}

impl Lockstep {
    /// Opens the batch of `members` on `engine` (their own engines are detached); with
    /// `engine_hours` the hourly rain of the nested units is drawn on the engine (when it can).
    /// `threads` (0: all) run the CPU part of the members' days.
    pub fn new(
        mut members: Vec<Basin>,
        engine: &dyn LandEngine,
        engine_hours: bool,
        threads: usize,
    ) -> Result<Self, String> {
        let first = members.first().ok_or("no members")?;
        let units = first.columns.len();
        let engine_hours = engine_hours && engine.draws_hours() && first.subdaily.is_some();
        let nested: Vec<bool> = (0..units)
            .map(|u| first.subdaily.as_ref().is_some_and(|s| s.is_nested(u)))
            .collect();
        for b in &mut members {
            b.land_engine = None;
            if let Some(cover) = b.landcover.as_mut() {
                for (u, column) in b.columns.iter().enumerate() {
                    cover.sync_to_column(u, column);
                }
            }
        }
        let pack = {
            let refs: Vec<&Basin> = members.iter().collect();
            LandPack::from_basins(&refs)
        };
        let mut run = engine.open(&pack)?;
        let mut state = Vec::with_capacity(pack.tiles * STATE);
        for (m, b) in members.iter().enumerate() {
            pack_state(b, &pack, m, &mut state);
        }
        run.set_state(&state)?;
        if engine_hours {
            let mut prev = Vec::with_capacity(pack.lanes * 24);
            for b in &members {
                let sd = b
                    .subdaily
                    .as_ref()
                    .ok_or("members without the hourly step")?;
                for u in 0..units {
                    prev.extend_from_slice(&sd.prev_hours(u));
                }
            }
            run.set_hours_state(&prev)?;
        }
        let threads = if threads == 0 {
            std::thread::available_parallelism().map_or(1, usize::from)
        } else {
            threads
        }
        .clamp(1, members.len());
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            members,
            pack,
            run,
            engine_hours,
            nested,
            day: LandDay::default(),
            pool,
        })
    }

    /// Steps every member one day with its forcing (`forcing(member)`); `each(member, basin,
    /// forcing, day)` receives every member's day on the pool.
    pub fn step(
        &mut self,
        forcing: &(dyn Fn(usize) -> Vec<Forcing> + Sync),
        each: &(dyn Fn(usize, &Basin, &[Forcing], crate::basin::BasinDay) + Sync),
    ) -> Result<(), String> {
        use rayon::prelude::*;
        let engine_hours = self.engine_hours;
        let units = self.pack.units;
        let mut starts: Vec<(Vec<Forcing>, Option<DayStart>)> =
            self.members.iter().map(|_| (Vec::new(), None)).collect();
        self.pool.install(|| {
            self.members
                .par_iter_mut()
                .zip(starts.par_iter_mut())
                .enumerate()
                .for_each(|(m, (b, slot))| {
                    let f = forcing(m);
                    let start = b.begin_day_with(&f, engine_hours);
                    *slot = (f, Some(start));
                });
        });
        let day = &mut self.day;
        day.day_of_year = self.members[0].day_of_year;
        day.columns.clear();
        for (m, (b, (f, start))) in self.members.iter_mut().zip(&starts).enumerate() {
            let start = start.as_ref().expect("begun");
            write_inputs(
                day,
                &self.pack,
                m,
                f,
                &start.shapes,
                engine_hours.then_some(self.nested.as_slice()),
            );
            // The CPU part may have changed the columns (water put into the lower zone without an
            // aquifer, the glacier year end): the engine follows them.
            if b.aquifer.is_none() || start.glacier_year_end.is_some() {
                write_columns(day, &self.pack, m, b);
            }
            if engine_hours && let Some(sd) = b.subdaily.as_mut() {
                let c = sd.advance_day();
                if m == 0 {
                    day.hours_day = c;
                    day.hours_seed = sd.seed;
                }
            }
        }
        let out = self.run.step(day, false)?;
        let pack = &self.pack;
        self.pool.install(|| {
            self.members
                .par_iter_mut()
                .zip(starts.par_iter_mut())
                .enumerate()
                .for_each(|(m, (b, (f, start)))| {
                    let fluxes = apply_outputs(b, pack, m, &out.lane, None);
                    let mut start = start.take().expect("begun");
                    if engine_hours && let Some(sd) = b.subdaily.as_mut() {
                        for (u, fu) in f.iter().enumerate() {
                            if sd.is_nested(u) {
                                let l = m * units + u;
                                let mut h = [0.0; 24];
                                h.copy_from_slice(&out.hours[l * 24..(l + 1) * 24]);
                                sd.set_hours(u, h, fu.precipitation.max(0.0));
                            }
                        }
                        start.shapes = (0..units).map(|u| sd.shape(u)).collect();
                    }
                    let d = b.finish_day(f, None, start, fluxes);
                    each(m, b, f, d);
                });
        });
        Ok(())
    }
}
