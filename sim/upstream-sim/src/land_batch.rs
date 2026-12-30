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
use crate::glacier_batch::GlacierPack;
use crate::land::{Fluxes, Forcing, Params, State};
use crate::landcover::params::ClassParams;

/// Values per tile in the state array: snow, soil, subsoil, upper zone, lower zone, frost index.
pub const STATE: usize = 6;

/// Outputs per lane: nine fluxes of [`Fluxes`], the aggregated column state ([`STATE`]
/// values), the runoff of the connected impervious surfaces, and the surface runoff and its
/// infiltration excess (parts of the fast runoff), mm over the unit's land.
pub const OUT: usize = 18;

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
    /// Random stream of the unit's hourly rain (`SubdailyLayer::stream`).
    pub const UNIT: usize = 28;
    /// Field capacity of the lane (the HBV store without land cover), mm.
    pub const FIELD_CAPACITY: usize = 29;
    /// Slot of the lane in the hours returned for every day of a block (`-1`: none).
    pub const HOURS_SLOT: usize = 30;
    /// Share of the rain on the contributing area that runs off over the surface.
    pub const SATURATION_SHARE: usize = 31;
    /// Position of the unit in the storm field of the cascade
    /// (`upstream_sim::storm_field::FieldPoint`): x and y of the winter lattice, then of the
    /// summer lattice, each an i32 as its upper (signed) and lower 16 bits, f32-exact.
    pub const STORM: usize = 32;
    /// 1 when the unit draws its hours from the storm field, else 0.
    pub const STORM_ON: usize = 40;
    pub const COUNT: usize = 41;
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
    /// Surface runoff (part of [`FAST`]) and the infiltration excess in it.
    pub const SURFACE: usize = 16;
    pub const EXCESS: usize = 17;
}

/// Static description of a batch of lanes. Lanes are ordered member by member, unit by unit:
/// lane `m * units + u`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LandPack {
    pub lanes: usize,
    pub units: usize,
    pub tiles: usize,
    /// Lanes that return their hours for every day of a block ([`lane::HOURS_SLOT`]).
    pub slots: usize,
    /// `lanes x lane::COUNT`.
    pub lane: Vec<f64>,
    /// `tiles x tile::COUNT`.
    pub tile: Vec<f64>,
    pub global: Vec<f64>,
    /// Land-cover class of every tile, `None` for the neutral tile of a unit without land cover
    /// (CPU side, for unpacking).
    pub tile_class: Vec<Option<usize>>,
    /// The glacier lanes ([`crate::glacier_batch`]), when the members have glaciers the engine
    /// can step.
    pub glacier: Option<GlacierPack>,
}

/// Inputs of one day, or of a block of days, for a batch.
#[derive(Clone, Debug, Default)]
pub struct LandDay {
    /// Day of the year of the (first) day.
    pub day_of_year: u32,
    /// Days of the block; 0 counts as 1. A block of more than one day takes no columns and no
    /// hours from the CPU (its lanes draw their hours on the engine or have none).
    pub days: usize,
    /// `days x lanes x DAY_IN`.
    pub input: Vec<f32>,
    /// `lanes x STATE` when any lane synchronises its tiles to its column, else empty.
    pub columns: Vec<f32>,
    /// `lanes x 24` hourly rain shares when any lane has them, else empty.
    pub hours: Vec<f32>,
    /// Day counter of the hourly rain of the (first) day (as [`crate::subdaily::SubdailyLayer`]
    /// counts its days) and its seed, for engines that draw the hours.
    pub hours_day: u64,
    pub hours_seed: u64,
}

/// What [`LandRun::step`] returns.
#[derive(Clone, Debug, Default)]
pub struct LandOut {
    /// `days x lanes x OUT`.
    pub lane: Vec<f32>,
    /// With `read_tiles`: the tile state after the day (`tiles x STATE`) and the
    /// evapotranspiration of every tile (mm over the tile).
    pub tile_state: Vec<f32>,
    pub tile_et: Vec<f32>,
    /// With engine hours: the hourly rain of every lane after the (last) day (mm per hour,
    /// `lanes x 24`).
    pub hours: Vec<f32>,
    /// Hourly shares of the rain of the lanes with a slot, `days x slots x 24` (zero without
    /// hours that day).
    pub slot_hours: Vec<f32>,
    /// With glacier lanes: their outputs (`days x glacier lanes x glacier_batch::OUT`) and the band
    /// state after the (last) day.
    pub glacier: Vec<f32>,
    pub glacier_state: Vec<f32>,
}

/// An engine that steps the land phase of a batch (the GPU, `sim/upstream-gpu`).
pub trait LandEngine: Send + Sync + fmt::Debug {
    /// Name for the interface ("NVIDIA RTX ...").
    fn name(&self) -> String;
    /// Opens a run for a batch of the shape of `pack` that steps up to `max_days` days at once.
    fn open(&self, pack: &LandPack, max_days: usize) -> Result<Box<dyn LandRun>, String>;
    /// Largest block of days for a batch of `lanes` lanes (limited by the engine's memory).
    fn max_days(&self, _lanes: usize) -> usize {
        1
    }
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
    fn set_state(&mut self, state: &[f32]) -> Result<(), String>;
    /// Replaces the glacier bands (geometry after a year end) and their state
    /// (`bands x glacier_batch::BAND_STATE`); the numbers of lanes and bands stay those of the
    /// pack the run was opened with.
    fn set_glaciers(&mut self, _pack: &GlacierPack, _state: &[f32]) -> Result<(), String> {
        Err("this engine has no glaciers".into())
    }
    /// Sets the hourly rain of the day before of every lane (`lanes x 24`, mm per hour), the
    /// state of an engine that draws the hours.
    fn set_hours_state(&mut self, _hours: &[f32]) -> Result<(), String> {
        Err("this engine does not draw the hours".into())
    }
    /// Steps one day or a block of days; with `read_tiles` the tile state and the
    /// evapotranspiration of the last day come back as well.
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
        row[lane::SATURATION_SHARE] = l.saturation_runoff_share.clamp(0.0, 1.0);
        row[lane::REPELLENCY] = l.repellency.clamp(0.0, 1.0);
        row[lane::REPELLENCY_WETNESS] = l.repellency_wetness;
    }
    row[lane::UNIT] = basin.subdaily.as_ref().map_or(u, |s| s.stream(u)) as f64;
    if let Some(p) = (basin.subdaily.as_ref())
        .and_then(|s| s.field())
        .and_then(|f| f.points.get(u))
    {
        for (k, v) in [p.x[0], p.y[0], p.x[1], p.y[1]].into_iter().enumerate() {
            row[lane::STORM + 2 * k] = f64::from(v >> 16);
            row[lane::STORM + 2 * k + 1] = f64::from(v & 0xFFFF);
        }
        row[lane::STORM_ON] = 1.0;
    }
    row[lane::HOURS_SLOT] = -1.0;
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
        pack.glacier = GlacierPack::from_basins(members, units);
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
pub fn pack_state(basin: &Basin, pack: &LandPack, member: usize, out: &mut Vec<f32>) {
    let push = |out: &mut Vec<f32>, s: &State| {
        out.extend_from_slice(
            &[s.snow, s.soil, s.subsoil, s.upper, s.lower, s.frost].map(|x| x as f32),
        );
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

fn state_of(v: &[f32]) -> State {
    State {
        snow: f64::from(v[0]),
        soil: f64::from(v[1]),
        subsoil: f64::from(v[2]),
        upper: f64::from(v[3]),
        lower: f64::from(v[4]),
        frost: f64::from(v[5]),
        ..State::default()
    }
}

/// The fluxes of lane `l` of a step's output.
pub fn lane_fluxes(out_lane: &[f32]) -> Fluxes {
    let v = |i: usize| f64::from(out_lane[i]);
    Fluxes {
        rain: v(out::RAIN),
        snowfall: v(out::SNOWFALL),
        melt: v(out::MELT),
        evapotranspiration: v(out::ET),
        recharge: v(out::RECHARGE),
        percolation: v(out::PERCOLATION),
        fast_runoff: v(out::FAST),
        surface_runoff: v(out::SURFACE),
        infiltration_excess: v(out::EXCESS),
        interflow: v(out::INTERFLOW),
        baseflow: v(out::BASEFLOW),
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
    lane_out: &[f32],
    tiles: Option<(&[f32], &[f32])>,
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
            cover.last_sealed[u] = f64::from(o[out::SEALED]);
            if let Some((state, et)) = tiles {
                for v in cover.last_class_et[u].iter_mut() {
                    *v = 0.0;
                }
                for t in pack.lane_tiles(l) {
                    if let Some(k) = pack.tile_class[t] {
                        cover.tiles[u][k] = state_of(&state[t * STATE..(t + 1) * STATE]);
                        cover.last_class_et[u][k] = f64::from(et[t]);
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

/// The inputs of day `d` of the block (0 for a single day) of member `member` (lanes
/// `member * units ..`), written into `day` (sized for `day.days` days).
pub fn write_inputs(
    day: &mut LandDay,
    pack: &LandPack,
    member: usize,
    d: usize,
    forcing: &[Forcing],
    shapes: &[Option<[f64; 24]>],
    engine_hours: Option<&[bool]>,
) {
    let units = pack.units;
    let days = day.days.max(1);
    if day.input.len() != days * pack.lanes * DAY_IN {
        day.input = vec![0.0; days * pack.lanes * DAY_IN];
    }
    let any_hours = shapes.iter().any(Option::is_some);
    if any_hours && day.hours.len() != pack.lanes * 24 {
        assert_eq!(days, 1, "hours from the CPU only for a single day");
        day.hours = vec![0.0; pack.lanes * 24];
    }
    for (u, f) in forcing.iter().enumerate().take(units) {
        let l = member * units + u;
        let mut mode = 0;
        if let Some(s) = shapes.get(u).copied().flatten() {
            mode |= MODE_HOURS;
            for (dst, x) in day.hours[l * 24..(l + 1) * 24].iter_mut().zip(s) {
                *dst = x as f32;
            }
        }
        if engine_hours.is_some_and(|n| n.get(u).copied().unwrap_or(false)) {
            mode |= MODE_ENGINE_HOURS;
        }
        let i = (d * pack.lanes + l) * DAY_IN;
        day.input[i..i + DAY_IN].copy_from_slice(&[
            f.precipitation as f32,
            f.temperature as f32,
            f.pet as f32,
            mode as f32,
        ]);
    }
}

/// Marks every lane of member `member` to synchronise its tiles to the basin's columns (the
/// state the CPU part of the day may have changed: lower-zone water without an aquifer, the
/// glacier year end).
pub fn write_columns(day: &mut LandDay, pack: &LandPack, member: usize, basin: &Basin) {
    let units = pack.units;
    assert!(day.days <= 1, "columns from the CPU only for a single day");
    if day.columns.len() != pack.lanes * STATE {
        day.columns = vec![0.0; pack.lanes * STATE];
    }
    for u in 0..units {
        let l = member * units + u;
        let s = &basin.columns[u];
        day.columns[l * STATE..(l + 1) * STATE].copy_from_slice(
            &[s.snow, s.soil, s.subsoil, s.upper, s.lower, s.frost].map(|x| x as f32),
        );
        let m = day.input[l * DAY_IN + 3] as u32 | MODE_SYNC;
        day.input[l * DAY_IN + 3] = m as f32;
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
    run: Mutex<Option<OpenRun>>,
    failed: Mutex<Option<String>>,
}

/// A run opened for one basin: the inputs its pack was built from, the pack, the run.
type OpenRun = (PackKey, LandPack, Box<dyn LandRun>);

/// Receives every member's day of a [`Lockstep`]: member, its basin, its forcing, the day.
pub type MemberDay<'a> = &'a (dyn Fn(usize, &Basin, &[Forcing], crate::basin::BasinDay) + Sync);

/// Everything of a basin that its [`LandPack`] is built from: the pack is rebuilt only when one
/// of them changed (land use, compaction, CO2, soakaways, parameters).
#[derive(Clone, Debug, PartialEq)]
struct PackKey {
    glacier: Option<GlacierPack>,
    land: Params,
    unit_land: Option<Vec<Params>>,
    compaction: Vec<f64>,
    compaction_reference: f64,
    aquifer: bool,
    streams: Vec<usize>,
    positions: Vec<(f64, f64)>,
    cover: Option<CoverKey>,
}

#[derive(Clone, Debug, PartialEq)]
struct CoverKey {
    shares: Vec<Vec<f64>>,
    disconnected: Vec<f64>,
    skip_empty_tiles: bool,
    step_all: Vec<bool>,
    kc_scale: f64,
    interception_scale: f64,
    wind: f64,
    co2_ppm: f64,
    classes: usize,
}

/// The random streams of the units' hourly rain (empty without the sub-daily layer).
fn streams(b: &Basin) -> &[usize] {
    b.subdaily.as_ref().map_or(&[], |s| &s.streams)
}

/// The units' positions in the storm field (empty without the sub-daily layer).
fn positions(b: &Basin) -> &[(f64, f64)] {
    b.subdaily.as_ref().map_or(&[], |s| s.positions_km())
}

impl PackKey {
    fn matches(&self, b: &Basin, glacier: &Option<GlacierPack>) -> bool {
        self.glacier == *glacier
            && self.land == b.params.land
            && self.unit_land == b.unit_land
            && self.compaction == b.compaction
            && self.compaction_reference == b.compaction_reference
            && self.aquifer == b.aquifer.is_some()
            && self.streams == streams(b)
            && self.positions == positions(b)
            && match (&self.cover, &b.landcover) {
                (None, None) => true,
                (Some(k), Some(c)) => {
                    k.shares == c.shares
                        && k.disconnected == c.disconnected
                        && k.skip_empty_tiles == c.skip_empty_tiles
                        && k.step_all == c.step_all
                        && k.kc_scale == c.params.kc_scale
                        && k.interception_scale == c.params.interception_scale
                        && k.wind == c.wind_2m_ms
                        && k.co2_ppm == c.co2_ppm
                        && k.classes == c.classes.len()
                }
                _ => false,
            }
    }

    fn of(b: &Basin, glacier: &Option<GlacierPack>) -> Self {
        Self {
            glacier: glacier.clone(),
            land: b.params.land.clone(),
            unit_land: b.unit_land.clone(),
            compaction: b.compaction.clone(),
            compaction_reference: b.compaction_reference,
            aquifer: b.aquifer.is_some(),
            streams: streams(b).to_vec(),
            positions: positions(b).to_vec(),
            cover: b.landcover.as_ref().map(|c| CoverKey {
                shares: c.shares.clone(),
                disconnected: c.disconnected.clone(),
                skip_empty_tiles: c.skip_empty_tiles,
                step_all: c.step_all.clone(),
                kc_scale: c.params.kc_scale,
                interception_scale: c.params.interception_scale,
                wind: c.wind_2m_ms,
                co2_ppm: c.co2_ppm,
                classes: c.classes.len(),
            }),
        }
    }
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
        start: &mut DayStart,
        glaciers: bool,
    ) -> Result<Vec<Fluxes>, String> {
        if let Some(cover) = basin.landcover.as_mut() {
            for (u, column) in basin.columns.iter().enumerate() {
                cover.sync_to_column(u, column);
            }
        }
        let units = basin.columns.len();
        let glacier = GlacierPack::from_basins(&[basin], units).filter(|_| glaciers);
        let mut guard = self.run.lock().map_err(|e| e.to_string())?;
        let fresh = !guard
            .as_ref()
            .is_some_and(|(key, _, _)| key.matches(basin, &glacier));
        if fresh {
            let mut pack = LandPack::from_basins(&[basin]);
            pack.glacier = glacier.clone();
            let shape = |p: &LandPack| {
                (
                    p.lanes,
                    p.tiles,
                    p.glacier.as_ref().map(|g| (g.lanes, g.bands)),
                )
            };
            let reopen = guard
                .as_ref()
                .is_none_or(|(_, old, _)| shape(old) != shape(&pack));
            if reopen {
                let run = self.engine.open(&pack, 1)?;
                *guard = Some((PackKey::of(basin, &glacier), pack, run));
            } else if let Some((key, old, run)) = guard.as_mut() {
                run.set_static(&pack)?;
                *key = PackKey::of(basin, &glacier);
                *old = pack;
            }
        }
        let (_, old, run) = guard.as_mut().expect("opened");
        let pack = &*old;
        let mut state = Vec::with_capacity(pack.tiles * STATE);
        pack_state(basin, pack, 0, &mut state);
        run.set_state(&state)?;
        if let Some(g) = &pack.glacier {
            let mut gstate = Vec::new();
            g.pack_state(basin, 0, &mut gstate);
            run.set_glaciers(g, &gstate)?;
        }
        let nested: Option<Vec<bool>> = if start.engine_hours {
            let sd = basin
                .subdaily
                .as_mut()
                .ok_or("hours without a sub-daily layer")?;
            let mut prev = Vec::with_capacity(pack.lanes * 24);
            for u in 0..pack.units {
                prev.extend(sd.prev_hours(u).map(|x| x as f32));
            }
            run.set_hours_state(&prev)?;
            Some((0..pack.units).map(|u| sd.is_nested(u)).collect())
        } else {
            None
        };
        let mut day = LandDay {
            day_of_year: basin.day_of_year,
            days: 1,
            ..LandDay::default()
        };
        if let Some(sd) = basin.subdaily.as_mut().filter(|_| start.engine_hours) {
            // The day counter advances as `SubdailyLayer::begin_day` would advance it.
            day.hours_day = sd.advance_day();
            day.hours_seed = sd.seed;
        }
        write_inputs(
            &mut day,
            pack,
            0,
            0,
            forcing,
            &start.shapes,
            nested.as_deref(),
        );
        let out = run.step(&day, true)?;
        let fluxes = apply_outputs(
            basin,
            pack,
            0,
            &out.lane,
            Some((&out.tile_state, &out.tile_et)),
        );
        if let Some(g) = &pack.glacier {
            g.apply_state(basin, 0, &out.glacier_state);
            start.glacier = Some(g.day(0, units, &out.glacier));
        }
        if start.engine_hours
            && let Some(sd) = basin.subdaily.as_mut()
        {
            for (u, f) in forcing.iter().enumerate().take(pack.units) {
                if sd.is_nested(u) {
                    let mut h = [0.0; 24];
                    for (dst, x) in h.iter_mut().zip(&out.hours[u * 24..(u + 1) * 24]) {
                        *dst = f64::from(*x);
                    }
                    sd.set_hours(u, h, f.precipitation.max(0.0));
                }
            }
        }
        Ok(fluxes)
    }
}

/// Most days of a block of [`Lockstep`]. Short blocks let the members start early and keep the
/// outputs small (two blocks are in memory); a month keeps the round trips to the engine rare.
const BLOCK_DAYS: usize = 31;

/// Basins of one network stepped in lockstep with their land phase batched on an engine: the
/// members of an ensemble, or one basin run over many days (the flood record). The land state
/// stays on the engine; every day the CPU part of each member's day runs on a rayon pool.
pub struct Lockstep {
    pub members: Vec<Basin>,
    pack: LandPack,
    run: Box<dyn LandRun>,
    engine_hours: bool,
    nested: Vec<bool>,
    /// Hour slot of every unit (units with storm-water basins need their hours on the CPU).
    slot_of: Vec<Option<usize>>,
    max_days: usize,
    day: LandDay,
    pool: rayon::ThreadPool,
}

/// A block of days the engine has stepped, with the forcing of every member and day.
struct Block {
    forcings: Vec<Vec<Vec<Forcing>>>,
    out: LandOut,
}

/// The CPU part of the days of a block, every member on a thread of the pool.
fn finish_block(
    pool: &rayon::ThreadPool,
    members: &mut [Basin],
    pack: &LandPack,
    slot_of: &[Option<usize>],
    engine_hours: bool,
    block: Block,
    each: MemberDay<'_>,
) {
    use rayon::prelude::*;
    let (lanes, slots, units, count) = (pack.lanes, pack.slots, pack.units, members.len());
    let Block { forcings, out } = block;
    pool.install(|| {
        members
            .par_iter_mut()
            .zip(forcings.into_par_iter())
            .enumerate()
            .for_each(|(m, (b, f))| {
                for (d, fd) in f.iter().enumerate() {
                    let lane_out = &out.lane[d * lanes * OUT..(d + 1) * lanes * OUT];
                    let fluxes = apply_outputs(b, pack, m, lane_out, None);
                    let mut shapes = vec![None; units];
                    if engine_hours && let Some(sd) = b.subdaily.as_mut() {
                        sd.advance_day();
                        let per_member = slots / count.max(1);
                        for (u, slot) in slot_of.iter().enumerate() {
                            let Some(k) = slot else { continue };
                            let at = (d * slots + m * per_member + k) * 24;
                            let mut s = [0.0; 24];
                            for (dst, x) in s.iter_mut().zip(&out.slot_hours[at..at + 24]) {
                                *dst = f64::from(*x);
                            }
                            let total = fd[u].precipitation.max(0.0);
                            sd.set_hours(u, s.map(|x| x * total), total);
                            shapes[u] = sd.shape(u);
                        }
                    }
                    let glacier = pack.glacier.as_ref().map(|g| {
                        let per_day = g.lanes * crate::glacier_batch::OUT;
                        g.day(m, units, &out.glacier[d * per_day..(d + 1) * per_day])
                    });
                    let start = DayStart {
                        glacier_year_end: None,
                        shapes,
                        engine_hours,
                        glacier,
                        added_m3: Vec::new(),
                    };
                    let dd = b.finish_day(fd, None, start, fluxes);
                    // The ice and snow at the end of the block, before the last day is handed out.
                    if d + 1 == f.len()
                        && let Some(g) = &pack.glacier
                    {
                        g.apply_state(b, m, &out.glacier_state);
                    }
                    each(m, b, fd, dd);
                }
            });
    });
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
        if first.needs_cpu_columns() {
            return Err("height bands and late ground run on the CPU only".into());
        }
        let storm: Vec<bool> = (0..first.columns.len())
            .map(|u| first.storm_basins.get(u).is_some_and(Option::is_some))
            .collect();
        let units = first.columns.len();
        let engine_hours = engine_hours && engine.draws_hours() && first.subdaily.is_some();
        let nested: Vec<bool> = (0..units)
            .map(|u| first.subdaily.as_ref().is_some_and(|s| s.is_nested(u)))
            .collect();
        for b in &mut members {
            b.land_engine = None;
            b.only_totals();
            if let Some(cover) = b.landcover.as_mut() {
                for (u, column) in b.columns.iter().enumerate() {
                    cover.sync_to_column(u, column);
                }
            }
        }
        let mut pack = {
            let refs: Vec<&Basin> = members.iter().collect();
            LandPack::from_basins(&refs)
        };
        // Units whose storm-water basins step by the hour need the day's hours on the CPU.
        let mut slot_of = vec![None; units];
        if engine_hours {
            let mut k = 0;
            for (u, slot) in slot_of.iter_mut().enumerate() {
                if nested[u] && storm[u] {
                    *slot = Some(k);
                    k += 1;
                }
            }
            for m in 0..members.len() {
                for (u, slot) in slot_of.iter().enumerate() {
                    if let Some(k0) = slot {
                        let l = m * units + u;
                        pack.lane[l * lane::COUNT + lane::HOURS_SLOT] = (m * k + k0) as f64;
                    }
                }
            }
            pack.slots = members.len() * k;
        }
        let max_days = engine.max_days(pack.lanes).min(BLOCK_DAYS);
        let mut run = engine.open(&pack, max_days)?;
        let mut state = Vec::with_capacity(pack.tiles * STATE);
        for (m, b) in members.iter().enumerate() {
            pack_state(b, &pack, m, &mut state);
        }
        run.set_state(&state)?;
        if let Some(g) = &pack.glacier {
            let mut gstate = Vec::new();
            for (m, b) in members.iter().enumerate() {
                g.pack_state(b, m, &mut gstate);
            }
            run.set_glaciers(g, &gstate)?;
        }
        if engine_hours {
            let mut prev = Vec::with_capacity(pack.lanes * 24);
            for b in &members {
                let sd = b
                    .subdaily
                    .as_ref()
                    .ok_or("members without the hourly step")?;
                for u in 0..units {
                    prev.extend(sd.prev_hours(u).map(|x| x as f32));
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
            slot_of,
            max_days,
            day: LandDay::default(),
            pool,
        })
    }

    /// Steps `days` days: `forcing(member, d)` is member `member`'s forcing of day `d`. Where the
    /// coupling allows (every member has an aquifer, so the CPU part of a day never writes into
    /// the land columns, and the hours are drawn on the engine or there are none), the land phase
    /// runs in blocks of days ahead of the members, which then run the CPU part of those days one
    /// after the other; the day of the glacier year end runs alone. The land columns follow the CPU
    /// part day by day, but the ice and snow of the glaciers only at the end of a block: a block
    /// also ends with every period of `period` days, so that what `each` reads from the basin on
    /// those days (the storage at the end of a season) is of that day.
    pub fn run_days(
        &mut self,
        days: usize,
        period: usize,
        forcing: &(dyn Fn(usize, usize) -> Vec<Forcing> + Sync),
        each: MemberDay<'_>,
    ) -> Result<(), String> {
        let blocks = self.members.iter().all(|b| b.aquifer.is_some())
            && (self.engine_hours || self.members.iter().all(|b| b.subdaily.is_none()));
        let mut done = 0;
        while done < days {
            let n = if blocks {
                self.days_to_year_end(days - done)
            } else {
                1
            };
            if n <= 1 {
                self.step(&|m| forcing(m, done), each)?;
                done += 1;
            } else {
                let to_period = period - done % period;
                self.run_stretch(n, (to_period, period), &|m, d| forcing(m, done + d), each)?;
                done += n;
            }
        }
        Ok(())
    }

    /// Days before the glacier year end, at most `rest` (1 when it is today).
    fn days_to_year_end(&self, rest: usize) -> usize {
        let b = &self.members[0];
        let Some(year_start) = b.glaciers.as_ref().map(|g| g.year_start_doy) else {
            return rest;
        };
        (0..rest)
            .find(|d| (b.day_of_year as usize - 1 + d) % 365 + 1 == year_start as usize)
            .map_or(rest, |d| d.max(1))
    }

    /// `days` days without a glacier year end (see [`Lockstep::run_days`]): the engine runs block
    /// after block on a thread of its own, at most one block ahead, while the members run the CPU
    /// part of the block before. Nothing of the CPU part enters the land phase of these days.
    /// `period`: days to the end of the running period and length of the next ones.
    fn run_stretch(
        &mut self,
        days: usize,
        period: (usize, usize),
        forcing: &(dyn Fn(usize, usize) -> Vec<Forcing> + Sync),
        each: MemberDay<'_>,
    ) -> Result<(), String> {
        use rayon::prelude::*;
        let Self {
            members,
            pack,
            run,
            engine_hours,
            nested,
            slot_of,
            max_days,
            day,
            pool,
        } = self;
        let (pack, pool, engine_hours) = (&*pack, &*pool, *engine_hours);
        let nested = engine_hours.then_some(nested.as_slice());
        let first_day = members[0].day_of_year as usize;
        let hours = members[0]
            .subdaily
            .as_ref()
            .map(|sd| (sd.day_count() + 1, sd.seed));
        let count = members.len();
        let block = (*max_days).max(1);
        std::thread::scope(|scope| {
            // Without a buffer: the engine waits with a finished block until the members take it.
            let (send, receive) = std::sync::mpsc::sync_channel::<Result<Block, String>>(0);
            scope.spawn(move || {
                let mut from = 0;
                while from < days {
                    let to_period = if from < period.0 {
                        period.0 - from
                    } else {
                        period.1 - (from - period.0) % period.1
                    };
                    let n = block.min(days - from).min(to_period);
                    let of_member =
                        |m: usize| (0..n).map(|d| forcing(m, from + d)).collect::<Vec<_>>();
                    // The pool is idle only before the first block.
                    let forcings: Vec<Vec<Vec<Forcing>>> = if from == 0 {
                        pool.install(|| (0..count).into_par_iter().map(of_member).collect())
                    } else {
                        (0..count).map(of_member).collect()
                    };
                    day.days = n;
                    day.day_of_year = ((first_day - 1 + from) % 365 + 1) as u32;
                    day.columns.clear();
                    day.hours.clear();
                    for (m, f) in forcings.iter().enumerate() {
                        for (d, fd) in f.iter().enumerate() {
                            write_inputs(day, pack, m, d, fd, &[], nested);
                        }
                    }
                    if let Some((count, seed)) = hours {
                        day.hours_day = count + from as u64;
                        day.hours_seed = seed;
                    }
                    let out = run.step(day, false).map(|out| Block { forcings, out });
                    let failed = out.is_err();
                    if send.send(out).is_err() || failed {
                        break;
                    }
                    from += n;
                }
                day.days = 1;
            });
            for b in receive {
                finish_block(pool, members, pack, slot_of, engine_hours, b?, each);
            }
            Ok(())
        })
    }

    /// Steps every member one day with its forcing (`forcing(member)`); `each(member, basin,
    /// forcing, day)` receives every member's day on the pool.
    pub fn step(
        &mut self,
        forcing: &(dyn Fn(usize) -> Vec<Forcing> + Sync),
        each: MemberDay<'_>,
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
        day.days = 1;
        day.day_of_year = self.members[0].day_of_year;
        day.columns.clear();
        day.hours.clear();
        for (m, (b, (f, start))) in self.members.iter_mut().zip(&starts).enumerate() {
            let start = start.as_ref().expect("begun");
            write_inputs(
                day,
                &self.pack,
                m,
                0,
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
        // After a glacier year end (the same day for every member) the bands have a new geometry
        // and state on the CPU.
        if self.pack.glacier.is_some()
            && starts
                .iter()
                .any(|(_, s)| s.as_ref().is_some_and(|s| s.glacier_year_end.is_some()))
        {
            let refs: Vec<&Basin> = self.members.iter().collect();
            if let Some(g) = GlacierPack::from_basins(&refs, units) {
                let mut gstate = Vec::new();
                for (m, b) in self.members.iter().enumerate() {
                    g.pack_state(b, m, &mut gstate);
                }
                self.run.set_glaciers(&g, &gstate)?;
                self.pack.glacier = Some(g);
            }
        }
        let out = self.run.step(&self.day, false)?;
        let pack = &self.pack;
        self.pool.install(|| {
            self.members
                .par_iter_mut()
                .zip(starts.par_iter_mut())
                .enumerate()
                .for_each(|(m, (b, (f, start)))| {
                    let fluxes = apply_outputs(b, pack, m, &out.lane, None);
                    let mut start = start.take().expect("begun");
                    if let Some(g) = &pack.glacier {
                        g.apply_state(b, m, &out.glacier_state);
                        start.glacier = Some(g.day(m, units, &out.glacier));
                    }
                    if engine_hours && let Some(sd) = b.subdaily.as_mut() {
                        for (u, fu) in f.iter().enumerate() {
                            if sd.is_nested(u) {
                                let l = m * units + u;
                                let mut h = [0.0; 24];
                                for (dst, x) in h.iter_mut().zip(&out.hours[l * 24..(l + 1) * 24]) {
                                    *dst = f64::from(*x);
                                }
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
