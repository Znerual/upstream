//! The season loop: the distributed basin model stepped through the forcing series one
//! meteorological season at a time.
//!
//! All hydrology lives in `upstream-sim` ([`upstream_sim::basin::Basin`] with river
//! routing, the aquifer and, where the package has karst parameters, karst springs); this
//! module splits the series into seasons, spins the model up before the first turn and
//! totals the fluxes of each season. PET is Penman-Monteith per unit from the unit's
//! weather, elevation and latitude (see [`Package::forcing`]); there is no catchment-wide
//! latitude.
//!
//! # Spin-up
//!
//! The campaign starts in the first forcing year, on the first season start on or after
//! the first forcing day (spring of that year). The model needs plausible stores (soil,
//! snow, groundwater, rivers) at that date, which the forcing cannot give because it
//! starts there. The model therefore runs silently over one *cycle* of the first forcing
//! (`warmup_years` calendar years from the first forcing day) and repeats the cycle until
//! the active storage changes by less than [`SPINUP_TOLERANCE`] (relative) between two
//! cycles, at most [`MAX_SPINUP_CYCLES`] cycles, using [`Basin::spin_up`] of the
//! simulation library. Then the model runs once more from the first forcing day to the
//! campaign start, and the calendar stands at that date: the first turn starts from a
//! state consistent with the climate of the first forcing year. The method is the
//! standard repeated-forcing spin-up of land surface and hydrological models
//! (equilibrium of the storage terms under cyclic forcing); the state is that of a
//! typical year and not of the actual antecedent conditions, which are unknown.
//!
//! With an aquifer, the groundwater heads start from a steady state: after the first cycle
//! (and after any later cycle whose mean recharge still changed by more than the tolerance)
//! the heads are set to the steady state of that cycle's mean recharge, so thick, permeable
//! aquifers need not drain or fill over decades of repeated cycles (`Basin::spin_up`,
//! `docs/modules/groundwater.md`).
//!
//! Active storage is [`Basin::storage_mm`] minus the aquifer water below the steady heads
//! (below the drain levels without an aquifer start), which is part of the constant initial
//! state and would otherwise hide changes of a few millimetres in a total of several hundred;
//! the library applies the same rule.

pub mod fork;

use upstream_sim::basin::{Basin, build_aquifer};

use upstream_game::economy2::transport::Transport;
use upstream_game::economy2::transport::closures::{SnowSum, Triggers};
use upstream_game::economy2::transport::rules::ClosureRules;
use upstream_game::economy2::transport::winter::Lines;
use upstream_sim::observe::truth::{SeasonRecorder, SeasonTruth};

use crate::{
    calendar::{Date, Season},
    knowledge_state::{DEFAULT_SEED, Knowledge},
    landscape::{Landscape, Setup},
    load_progress::{Progress, Stage, spinup_fraction},
    package::Package,
};

/// Years of the fault record, and the warming of the extremes in Austria for one kelvin of the globe (estimate: +2.0 K on the lines
/// at mid-century under SSP2-4.5, docs/research/mobility.md, section 6).
const FAULT_RECORD: (i32, i32) = (2004, 2023);
const LOCAL_WARMING: f64 = 2.0;

/// Groundwater constants of all regions (river leakage).
pub const GROUNDWATER_TEXT: &str = include_str!("../../../regions/common/groundwater.toml");

/// Calendar years of forcing in one spin-up cycle.
pub const DEFAULT_WARMUP_YEARS: i32 = 1;

/// Relative change of the active storage between two cycles below which the spin-up stops.
pub const SPINUP_TOLERANCE: f64 = 0.01;

/// Upper limit of spin-up cycles.
pub const MAX_SPINUP_CYCLES: usize = 40;

/// Outcome of the spin-up.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SpinupReport {
    /// Cycles run.
    pub cycles: usize,
    /// Whether the tolerance was reached before the cycle cap.
    pub converged: bool,
    /// Active storage at the campaign start, mm.
    pub storage_mm: f64,
    /// Change of the active storage over the last compared cycle, mm.
    pub last_change_mm: f64,
    /// Times the aquifer heads were set to a steady state during the spin-up.
    pub steady_starts: usize,
}

/// Totals and daily series of one simulated season. Water depths are basin means in mm.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SeasonReport {
    pub season: Season,
    /// Label year, see [`Date::season_year`].
    pub year: i32,
    pub start: Date,
    /// Last simulated day (inclusive).
    pub end: Date,
    pub days: usize,
    /// Precipitation after correction (what enters the model), mm.
    pub precipitation_mm: f64,
    /// Part of the precipitation that fell as rain and as snow, and snow melt, mm.
    pub rain_mm: f64,
    pub snowfall_mm: f64,
    pub melt_mm: f64,
    /// Groundwater recharge (percolation below the soil), mm.
    pub recharge_mm: f64,
    /// Actual evapotranspiration, mm.
    pub evapotranspiration_mm: f64,
    /// Runoff generated in the unit catchments (land and aquifer drain), before routing, mm.
    pub generated_runoff_mm: f64,
    /// Simulated discharge at the outlet expressed as depth over the basin, mm.
    pub discharge_mm: f64,
    /// Water that left through the other outlets of a network with several (a country drains
    /// through several rivers; the outlet of `discharge_mm` is the package's gauge), mm over the
    /// basin; zero for a single catchment.
    pub other_outlets_mm: f64,
    /// Observed discharge as depth over the basin, mm; sum over the days with observations.
    pub observed_mm: f64,
    /// Number of days with an observation.
    pub observed_days: usize,
    /// Water stored in land, rivers and aquifer at the start and end of the season, mm.
    pub storage_start_mm: f64,
    pub storage_end_mm: f64,
    /// Daily simulated discharge at the outlet, m3/s.
    pub daily_discharge_m3s: Vec<f64>,
    /// Daily observed discharge at the outlet, m3/s; NaN where missing.
    pub daily_observed_m3s: Vec<f64>,
    /// Season mean outflow of every unit's reach, m3/s.
    pub unit_outflow_m3s: Vec<f64>,
    /// Season mean karst spring discharge of every unit, m3/s (zero without karst).
    pub unit_spring_m3s: Vec<f64>,
    // --- water use (empty or zero without a water system; see `water.rs`) ---
    /// Daily allocation results, one per day, when a water system is attached.
    /// Only used while the season is accounted, so a save leaves it out.
    #[serde(skip)]
    pub allocations: Vec<upstream_sim::water_use::allocate::Allocation>,
    /// Daily outflow of every unit, m3/s (one vector per day).
    pub daily_unit_outflow_m3s: Vec<Vec<f64>>,
    /// Daily outflow of every unit in the natural reference (no water use, no reservoirs;
    /// [`Game::attach_natural_reference`]), m3/s; empty without it.
    pub daily_natural_outflow_m3s: Vec<Vec<f64>>,
    /// Season maximum of the daily water temperature, degrees C, and the flow-weighted season
    /// means of nitrate-N and total P, mg/L, of every unit's reach (0 for a reach without
    /// outflow); empty without the quality chain.
    pub unit_temp_max_c: Vec<f64>,
    pub unit_nitrate_n_mg_l: Vec<f64>,
    pub unit_phosphorus_mg_l: Vec<f64>,
    /// Season mean suspended sediment of every reach and of the natural reference (its fields
    /// under grass cover), mg/L; empty without the sediment layer or the reference.
    pub unit_ssc_mg_l: Vec<f64>,
    pub natural_ssc_mg_l: Vec<f64>,
    /// Hazard triggers of the season (river ice jams, debris flows, avalanches; [`Game::attach_hazards`])
    /// with their day, and the thickest ice (cm) and the days with an ice cover of every unit.
    pub hazards: Vec<(Date, upstream_sim::hazards::HazardEvent)>,
    pub unit_ice_max_cm: Vec<f64>,
    pub unit_ice_days: Vec<u32>,
    /// Avalanche danger of the regions (`crate::avalanche_game`); `None` while the model is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avalanches: Option<crate::avalanche_game::SeasonDanger>,
    /// Water net taken out of the basin by water use and lakes during the season, mm over the
    /// basin: withdrawals minus the return flows decided, minus precipitation on and plus
    /// evaporation from water bodies. Enters [`SeasonReport::balance_error_mm`].
    pub water_use_net_mm: f64,
    /// Withdrawals from the sources, m3.
    pub withdrawn_m3: f64,
    /// Water allocated but not physically available, m3.
    pub supply_deficit_m3: f64,
}

impl SeasonReport {
    /// Observed discharge scaled to the full season when some days are missing, mm; NaN
    /// if no day is observed.
    pub fn observed_complete_mm(&self) -> f64 {
        if self.observed_days == 0 {
            f64::NAN
        } else {
            self.observed_mm * self.days as f64 / self.observed_days as f64
        }
    }

    /// Water balance residual of the season, mm: storage change minus
    /// (precipitation - evapotranspiration - discharge). Zero up to rounding.
    pub fn balance_error_mm(&self) -> f64 {
        self.storage_end_mm
            - self.storage_start_mm
            - (self.precipitation_mm
                - self.evapotranspiration_mm
                - self.discharge_mm
                - self.other_outlets_mm
                - self.water_use_net_mm)
    }

    /// Mean simulated discharge at the outlet, m3/s.
    pub fn mean_discharge_m3s(&self) -> f64 {
        self.daily_discharge_m3s.iter().sum::<f64>() / self.days.max(1) as f64
    }

    /// Mean observed discharge over the observed days, m3/s; NaN if none.
    pub fn mean_observed_m3s(&self) -> f64 {
        let n = self.observed_days;
        if n == 0 {
            f64::NAN
        } else {
            self.daily_observed_m3s
                .iter()
                .filter(|v| !v.is_nan())
                .sum::<f64>()
                / n as f64
        }
    }
}

/// What the player's campaign tells the map views and the inspector, which see only the
/// [`Game`] (`UpstreamSim`), not the campaign. `Campaign::publish_facts` sets it after loading and
/// after every season; without player actions it stays empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CampaignFacts {
    /// Restorable floodplain of every unit, ha (0 without flood statistics); empty without
    /// player actions.
    pub floodplain_potential_ha: Vec<f64>,
    /// Household demand of every unit in the coming season from the demand table, m3/day
    /// (public supply and own wells, before the seasonal cycle).
    pub household_table_m3d: Vec<f64>,
    /// The same after the demand multiplier of the laws (tariff and building code; 1 for
    /// units abroad, where the player's laws do not apply).
    pub household_now_m3d: Vec<f64>,
    /// Whether the player governs the unit (false abroad).
    pub governed: Vec<bool>,
    /// The water-saving building code.
    pub building_code: Option<BuildingCodeFacts>,
    /// Hydropower plants of the game with their last season (Hydropower view, `hydro_views.rs`).
    pub hydro: Vec<PlantFact>,
    /// The campaign has hydropower tables (the player can build plants).
    pub hydro_tables: bool,
    /// Ecological status of every unit's reach (Ecology view, `ecology_views.rs`); empty
    /// without the ecology model.
    pub ecology: Vec<ReachFact>,
    /// How far that status agreed with the reported one in the validation.
    pub ecology_agreement: Option<upstream_sim::ecology::Agreement>,
    /// Land levers in force per unit (`actions/land_levers.rs`) and the strip area each unit
    /// could plant, ha; empty without player actions.
    pub levers: Vec<crate::actions::land_levers::UnitLevers>,
    pub strip_ha: Vec<f64>,
    /// Managed recharge: per season played (decimal year) the water every unit's works put into
    /// the aquifer, m3 (basins, injection, bank filtrate; `actions/recharge.rs`).
    pub recharge_history: Vec<(f64, Vec<[f64; 3]>)>,
    /// Strictness of the drainage ban in force (0 none).
    pub drainage_ban: f64,
    /// The zoning laws (`actions/zoning.rs`); empty without them.
    pub zoning: ZoningFacts,
}

/// What the zoning laws do per unit, for the inspector of the Floodplains and nitrate views.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ZoningFacts {
    /// Return period of the banned flood zone (0 without a ban) and the compliance with the ban.
    pub ban_years: f64,
    pub ban_compliance: f64,
    /// People of every unit kept out of the banned zone since the ban, people that moved to the
    /// neighbouring units and people that came from there.
    pub kept: Vec<f64>,
    pub left: Vec<f64>,
    pub received: Vec<f64>,
    /// People in the banned zone now and without the ban.
    pub zone_now: Vec<f64>,
    pub zone_record: Vec<f64>,
    /// Share (0 to 1) of every unit's area in the protection zones of the law (the recharge
    /// area of its public intakes) and the cut of the nitrogen surplus there (0 without the law).
    pub protection_share: Vec<f64>,
    pub protection_cut: f64,
    /// The country's land take of the last year, ha a day (UBA definition), before and after the
    /// cap (0 when none was allocated).
    pub land_take_ha_day: (f64, f64),
    /// Factor on the price of floodplain works while the retention areas are kept free (1
    /// without the law).
    pub retention_cost_factor: f64,
}

/// The ecological status of a reach as the map shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReachFact {
    /// Status class (1 high to 5 bad), `None` before the first scored season.
    pub class: Option<u8>,
    /// Elements present: name, value, class (1 to 5); the limiting one first. Class 0: a surveyed
    /// pressure that the combined pressure index holds, shown without a class of its own.
    pub elements: Vec<(String, f64, u8)>,
    /// The flow index furthest from natural (name, index).
    pub flow_limiting: Option<(String, f64)>,
    /// Fish region and its temperature limit, degrees C.
    pub fish_region: (String, f64),
    /// Barriers and fish passes of the reach.
    pub barriers: usize,
    pub fish_passes: usize,
    /// Hydromorphological survey of the reach as the last season was scored, with the player's laws
    /// and works in it (none without one: the barriers are then the
    /// plants' weirs and dams) and the weighted density of open barriers up to which continuity
    /// is good (per km of fish river).
    pub survey: Option<upstream_sim::ecology::Survey>,
    /// River restored by the player, river that can be restored in all, and the length whose
    /// animals have followed, km.
    pub restored_km: f64,
    pub restorable_km: f64,
    pub followed_km: f64,
    pub density_good: f64,
    /// Share of the river length the regional morphology survey must cover to set the element.
    pub morph_min_share: f64,
    /// Share of every surveyed pressure in the combined pressure index, the largest first
    /// (names of `upstream_sim::ecology::combined::TERMS`; empty without any pressure).
    pub pressures: Vec<(String, f64)>,
    /// Probability of each class, high to bad, from the surveyed pressures alone
    /// (`upstream_sim::ecology::combined`; none without a survey).
    pub probabilities: Option<[f64; 5]>,
}

/// A hydropower plant as the map shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlantFact {
    pub name: String,
    pub river: String,
    /// `run_of_river`, `storage` or `pumped_storage`; for a park of the player `wind_park` or
    /// `solar_park`.
    pub kind: String,
    pub unit: usize,
    pub year: Option<i32>,
    /// Operating in the coming season (built and past its commissioning year).
    pub operating: bool,
    /// Built by the player (or upgraded).
    pub player: bool,
    pub capacity_mw: f64,
    pub head_m: f64,
    pub design_flow_m3s: f64,
    pub mean_flow_m3s: f64,
    pub diversion: bool,
    /// Last season: energy, GWh; mean turbine flow and mean flow left in the river, m3/s; mean
    /// peak-to-base ratio; share of the days in poor state.
    pub season_gwh: f64,
    pub turbine_m3s: f64,
    pub residual_m3s: f64,
    pub peak_ratio: f64,
    pub poor_share: f64,
    /// Whether a season was played since the plant runs.
    pub has_season: bool,
    /// Expected generation of a wind or solar park (`wind_park`, `solar_park`) in an average year, GWh.
    pub year_gwh: f64,
}

/// State of the water-saving building code (policy kind `building_code`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BuildingCodeFacts {
    /// Name of the law and the sentence of the level in force (`[policy.display]`).
    pub name: String,
    pub level_text: String,
    /// Whether a level above the default is in force.
    pub in_force: bool,
    /// Compliance with the law, 0 to 1.
    pub compliance: f64,
    /// Cut of household demand once the buildings follow, 0 to 1 (`effect_scale` times the
    /// effective level, compliance included).
    pub target_cut: f64,
    /// Coming change: sentence of the new level and the seasons until it is in force.
    pub pending: Option<(String, u32)>,
    /// Household demand multiplier of the coming season (tariff, code and the water-use
    /// restrictions after droughts together; the part of tariff and code closes `adjustment` of
    /// the gap to its target every season).
    pub household_multiplier: f64,
    /// Share of the gap closed per season.
    pub adjustment: f64,
}

/// Water of a season that was allocated and then not used, m3 per unit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnusedWater {
    /// Reservoirs included.
    pub from_river: Vec<f64>,
    pub from_springs: Vec<f64>,
    pub from_wells: Vec<f64>,
    /// Return flows that did not come: they count against the water that stays.
    pub returned_river: Vec<f64>,
    pub returned_ground: Vec<f64>,
    /// What the river of every unit gains, by day of the season.
    pub river: std::collections::BTreeMap<usize, Vec<f64>>,
}

impl UnusedWater {
    pub fn new(units: usize) -> Self {
        let zero = vec![0.0; units];
        Self {
            from_river: zero.clone(),
            from_springs: zero.clone(),
            from_wells: zero.clone(),
            returned_river: zero.clone(),
            returned_ground: zero,
            river: std::collections::BTreeMap::new(),
        }
    }

    pub fn add(&mut self, day: usize, w: &upstream_sim::water_use::allocate::Unused) {
        use upstream_sim::water_use::allocate::{ReturnTarget, SourceKind};
        let n = self.from_river.len();
        let river = self.river.entry(day).or_insert_with(|| vec![0.0; n]);
        for (kind, m3) in &w.withdrawals {
            match *kind {
                SourceKind::River { reach } | SourceKind::Reservoir(reach) => {
                    self.from_river[reach] += m3;
                    river[reach] += m3;
                }
                SourceKind::Spring(u) => {
                    self.from_springs[u] += m3;
                    river[u] += m3;
                }
                SourceKind::Aquifer { cell } => self.from_wells[cell] += m3,
                // Not water of the model.
                SourceKind::Transfer(_) | SourceKind::Desalination(_) | SourceKind::Reuse(_) => {}
            }
        }
        for r in &w.returns {
            match r.target {
                ReturnTarget::River { reach } => {
                    self.returned_river[reach] += r.m3d;
                    river[reach] -= r.m3d;
                }
                ReturnTarget::Aquifer { cell } => self.returned_ground[cell] += r.m3d,
            }
        }
    }

    /// Withdrawals from the rivers, springs and wells that did not take place, m3.
    pub fn withdrawn_m3(&self) -> f64 {
        [&self.from_river, &self.from_springs, &self.from_wells]
            .iter()
            .map(|v| v.iter().sum::<f64>())
            .sum()
    }

    pub fn returned_m3(&self) -> f64 {
        self.returned_river
            .iter()
            .chain(&self.returned_ground)
            .sum()
    }
}

/// Snowfall of the running season for the transport links.
struct SnowWatch {
    rules: ClosureRules,
    sum: SnowSum,
    lines: Lines,
    day: i32,
    /// Avalanche danger (`snow`), snow on the lines (`winter`), heat and cold (`restrictions`).
    found: Triggers,
}

/// The distributed basin run through the forcing series, one season per call.
pub struct Game {
    model: Basin,
    /// Where the previews are computed (`compute.rs`): the GPU path or the CPU path.
    pub compute: crate::compute::Compute,
    /// Region tables the load read before the flood record (`flood_cache::tables_fingerprint`):
    /// part of the record's cache key, empty when the game was built without them.
    pub flood_record_tables: String,
    package: Package,
    cursor: usize,
    /// Water below the aquifer drain level in the initial state, mm over the basin.
    dead_storage_mm: f64,
    spinup: SpinupReport,
    /// Outflow and karst spring discharge of every unit on the last spin-up day, m3/s.
    start_outflow_m3s: Vec<f64>,
    start_spring_m3s: Vec<f64>,
    /// Owned knowledge nodes, monitoring network and last observation (views and player
    /// actions; see [`crate::knowledge_state`]).
    pub knowledge: Knowledge,
    /// True state of the last simulated season. Not for display: only the observation
    /// model and what is visible from the ground may read it.
    last_truth: Option<SeasonTruth>,
    /// Records the days of the season being simulated.
    recorder: Option<SeasonRecorder>,
    /// Climate engine and weather continuation after the record (`climate_game.rs`, `time.rs`);
    /// `None` for packages without climate files: the campaign then ends with the forcing.
    pub climate: Option<crate::climate_game::ClimateGame>,
    /// Land cover, glaciers, water bodies, boundary inflows, irrigation and the quality chain
    /// (see [`crate::landscape`]); `None` for a package without them.
    pub landscape: Option<Landscape>,
    /// What the campaign tells the views (empty without player actions).
    pub facts: CampaignFacts,
    /// Natural reference of the ecology model: a copy of the basin without water use, quality
    /// chain and reservoirs, stepped with the same weather ([`Game::attach_natural_reference`]).
    natural: Option<Basin>,
    /// Outflow of the natural reference on the day just stepped.
    natural_day: Option<Vec<f64>>,
    /// Water of every unit over the season just played (`crate::explain`), taken by the campaign
    /// with [`Game::take_season_water`].
    season_water: Option<crate::explain::record::SeasonRecord>,
    /// Hourly peaks of the units with the sub-daily step (`subdaily_game.rs`).
    pub subdaily: crate::subdaily_game::FlashRecord,
    /// Weather of the season being played or last played, for the map (`weather_map.rs`).
    pub weather: crate::weather_map::SeasonWeather,
    /// River ice and mass movements (`upstream_sim::hazards`), the triggers and the ice of the
    /// season so far.
    pub(crate) hazards: Option<upstream_sim::hazards::Hazards>,
    hazard_season: (
        Vec<(Date, upstream_sim::hazards::HazardEvent)>,
        Vec<f64>,
        Vec<u32>,
    ),
    /// Snowfall that can close a transport link in the season so far ([`Game::watch_snow`]).
    snow_watch: Option<SnowWatch>,
    /// Layered snow on slopes beside the snow store (`crate::avalanche_game`), `None` while it is off,
    /// and the weather of the season so far with the index of every day.
    pub(crate) avalanches: Option<upstream_sim::avalanche::Avalanches>,
    /// Avalanches onto the transport links, `None` while the model is off or the package has no tables of them.
    pub(crate) avalanche_release: Option<upstream_sim::avalanche::release::Release>,
    /// Avalanches by unit for the views, and the days on which they can damage works; `None` while they are off.
    pub(crate) avalanche_events: Option<upstream_sim::avalanche::events::Events>,
    pub(crate) avalanche_weather: Vec<(usize, Vec<f32>)>,
    /// Names, bands and exposed links for the views (`crate::avalanche_game::Facts`).
    pub avalanche_facts: crate::avalanche_game::Facts,
    /// Heat response of the household demand that the campaign orders for the coming season,
    /// applied once its weather is known (`weather_links.rs`), and what it gave.
    pub household_heat: Option<crate::weather_links::HeatOrder>,
    pub last_heat: Option<crate::weather_links::HeatApplied>,
    /// A copy for a trial run (`game/fork.rs`): it keeps no books for the player (map weather, observations, water ledger).
    trial: bool,
}

/// Weather of a day for the game's basin, with the land-use effects the landscape added to it.
struct DayWeather {
    forcing: Vec<upstream_sim::land::Forcing>,
    adjust: Option<Vec<crate::package::LocalAdjust>>,
}

/// Units from which a day is long enough (some ms) to step the natural reference on a thread of its
/// own; starting a thread takes about 0.05 ms, more than a day of the small packages.
const PARALLEL_UNITS: usize = 200;

impl Game {
    /// Builds the model from the package and runs the spin-up described in the module
    /// documentation; the first turn starts on the first season start on or after the
    /// first forcing day.
    pub fn new(package: Package, warmup_years: i32) -> Result<Self, String> {
        Self::with_spinup(package, warmup_years, SPINUP_TOLERANCE, MAX_SPINUP_CYCLES)
    }

    /// Like [`Game::new`] with an explicit spin-up tolerance and cycle cap.
    pub fn with_spinup(
        package: Package,
        warmup_years: i32,
        tolerance: f64,
        max_cycles: usize,
    ) -> Result<Self, String> {
        Self::with_spinup_water(package, warmup_years, tolerance, max_cycles, None)
    }

    /// Like [`Game::new`] with a water system (water use, see `water.rs`) that is attached
    /// after the spin-up, so that the days up to the campaign start already run with it and the
    /// first season starts from a consistent river state. The spin-up itself runs without
    /// water use: it finds the natural storage equilibrium.
    pub fn with_water(
        package: Package,
        warmup_years: i32,
        water: upstream_sim::basin::WaterSystem,
    ) -> Result<Self, String> {
        Self::with_spinup_water(
            package,
            warmup_years,
            SPINUP_TOLERANCE,
            MAX_SPINUP_CYCLES,
            Some(water),
        )
    }

    /// Like [`Game::with_water`] with the landscape and supply layers of [`Setup`]: land cover,
    /// glaciers, boundary inflows and the water bodies of the start year are in the basin during
    /// the spin-up, the quality chain is attached after it.
    pub fn with_landscape(
        package: Package,
        warmup_years: i32,
        water: upstream_sim::basin::WaterSystem,
        setup: Option<Setup>,
    ) -> Result<Self, String> {
        Self::with_landscape_progress(package, warmup_years, water, setup, &Progress::none())
    }

    /// [`Game::with_landscape`] that reports the stages and the spin-up days to `progress`
    /// (loading screen, `load_progress.rs`).
    pub fn with_landscape_progress(
        package: Package,
        warmup_years: i32,
        water: upstream_sim::basin::WaterSystem,
        setup: Option<Setup>,
        progress: &Progress,
    ) -> Result<Self, String> {
        Self::with_spinup_landscape(
            package,
            warmup_years,
            SPINUP_TOLERANCE,
            MAX_SPINUP_CYCLES,
            Some(water),
            setup,
            progress,
        )
    }

    /// After a restore: what the seasons already played changed in the weather of the package beside
    /// its days, the sandbox levers on the record days and the rise of CO2 (`advance_season`), so
    /// that a preview before the next season reads the same weather.
    pub(crate) fn restore_weather(&mut self) {
        let Some(c) = self.climate.as_ref() else {
            return;
        };
        c.restore_offsets(&mut self.package);
        let played = self.last_truth.is_some();
        if played && self.landscape.as_ref().is_none_or(|l| !l.has_landcover()) {
            self.package.pet_co2_rise = Some(c.co2_rise_series());
        }
    }

    /// The game of a saved campaign before its state is put back (`crate::save`): all parts and
    /// static data as [`Game::with_landscape`] builds them, without the spin-up, the first level
    /// of the water quality and the days to the campaign start, which the saved state replaces.
    /// Not playable before [`upstream_sim::snapshot::Snapshot::restore`].
    pub(crate) fn unspun(
        package: Package,
        warmup_years: i32,
        water: upstream_sim::basin::WaterSystem,
        setup: Option<Setup>,
        progress: &Progress,
    ) -> Result<Self, String> {
        // No cycle: nothing is simulated.
        Self::with_spinup_landscape(
            package,
            warmup_years,
            SPINUP_TOLERANCE,
            0,
            Some(water),
            setup,
            progress,
        )
    }

    /// Like [`Game::new`] with the landscape layers of a package that has no water use (no
    /// demand tables): land cover, glaciers, wetlands, water bodies and boundary inflows still
    /// enter the basin; the population is zero.
    pub fn with_landscape_only(
        package: Package,
        warmup_years: i32,
        landscape: Landscape,
    ) -> Result<Self, String> {
        Self::with_landscape_only_progress(package, warmup_years, landscape, &Progress::none())
    }

    /// [`Game::with_landscape_only`] that reports its progress.
    pub fn with_landscape_only_progress(
        package: Package,
        warmup_years: i32,
        landscape: Landscape,
        progress: &Progress,
    ) -> Result<Self, String> {
        let units = package.units();
        let setup = Setup {
            landscape,
            population: vec![0.0; units],
            connected: vec![0.0; units],
            reference_population: vec![0.0; units],
        };
        Self::with_spinup_landscape(
            package,
            warmup_years,
            SPINUP_TOLERANCE,
            MAX_SPINUP_CYCLES,
            None,
            Some(setup),
            progress,
        )
    }

    fn with_spinup_water(
        package: Package,
        warmup_years: i32,
        tolerance: f64,
        max_cycles: usize,
        water: Option<upstream_sim::basin::WaterSystem>,
    ) -> Result<Self, String> {
        Self::with_spinup_landscape(
            package,
            warmup_years,
            tolerance,
            max_cycles,
            water,
            None,
            &Progress::none(),
        )
    }

    fn with_spinup_landscape(
        package: Package,
        warmup_years: i32,
        tolerance: f64,
        max_cycles: usize,
        water: Option<upstream_sim::basin::WaterSystem>,
        setup: Option<Setup>,
        progress: &Progress,
    ) -> Result<Self, String> {
        progress.stage(Stage::Building, "land columns, aquifer and karst");
        // Without spin-up cycles ([`Game::unspun`]) no day is simulated here.
        let simulate = max_cycles > 0;
        let first = package.first_day().ok_or("no forcing days")?;
        let start = package.campaign_start().ok_or("no forcing days")?;
        let cycle_end = Date::new(first.year + warmup_years, 1, 1);
        let day_index = |date: Date| package.dates.iter().position(|&d| d == date);
        let (first_index, cycle_days, start_index) =
            match (day_index(first), day_index(cycle_end), day_index(start)) {
                (Some(f), Some(c), Some(s)) if warmup_years >= 1 && c > f => (f, c, s),
                _ => return Err(format!("forcing ends before the game start {start}")),
            };

        let initial = package.params.land.initial_state(0.5, 50.0);
        let (mut landscape, people) = match setup {
            Some(s) => (
                Some(s.landscape),
                Some((s.population, s.connected, s.reference_population)),
            ),
            None => (None, None),
        };
        let mut model = Basin::new(
            package.reaches.clone(),
            package.params.clone(),
            initial.clone(),
        );
        // Parameter zones of a country package: every unit runs its zone's land parameters and
        // flow velocity and starts from its zone's soil level (`docs/modules/country.md`).
        if let Some(z) = &package.zones {
            let unit = |u: usize| &z.params[z.unit_zone[u]].basin;
            model.unit_land = Some(
                (0..package.units())
                    .map(|u| {
                        let mut land = unit(u).land.clone();
                        land.frost = package.params.land.frost.clone();
                        land
                    })
                    .collect(),
            );
            // The zone's velocity holds up to its reference area; larger reaches take the
            // downstream hydraulic geometry, as in the country runs (`docs/modules/country.md`).
            let upstream = package.upstream_km2();
            model.river.reach_velocity_ms = Some(
                (0..package.units())
                    .map(|u| {
                        let k = z.unit_zone[u];
                        let v = unit(u).velocity_ms;
                        z.velocity_reference_km2
                            .get(k)
                            .copied()
                            .flatten()
                            .map_or(v, |r| {
                                upstream_sim::river::downstream_velocity(v, upstream[u], r)
                            })
                    })
                    .collect(),
            );
            model.columns = (0..package.units())
                .map(|u| unit(u).land.initial_state(0.5, initial.lower))
                .collect();
        }
        // A catchment package calibrated with the velocity rule (`velocity_reference_km2`).
        if package.zones.is_none()
            && let Some(r) = package.velocity_reference_km2
        {
            model.river.reach_velocity_ms = Some(upstream_sim::river::downstream_velocities(
                &package.reaches,
                package.params.velocity_ms,
                r,
            ));
        }
        // Large reaches route by Muskingum-Cunge from the channel geometry, as in the country runs
        // (`channel_routing_km2`, `docs/modules/country.md`); the spin-up sets their reference
        // discharge.
        if let Some(a) = package.channel_routing_km2 {
            let outlet: Vec<f64> = package
                .geometry
                .iter()
                .map(|g| g.outlet_elevation_m)
                .collect();
            model.river.set_channel_routing(Some(a), &outlet);
            model.river.set_local_store(package.local_store);
            model.river.set_local_exponent(package.local_store_exponent);
        }
        // The map's soil-frost view needs a frozen fraction also when the catchment's frozen-ground
        // routine is off: the index is then computed beside the hydrology, which it does not change.
        if package.params.land.frost.is_none() {
            model = model.with_frost_diagnostic(upstream_sim::land::FrostParams::default());
        }
        // Lithology classes with a percolation capacity of their own (sand and gravel) replace the
        // set's percolation on their share of a unit (`upstream_sim::land::blended_percolation`).
        if let Some((share, value)) = &package.percolation {
            let mut lands = model
                .unit_land
                .take()
                .unwrap_or_else(|| vec![model.params.land.clone(); package.units()]);
            for (u, land) in lands.iter_mut().enumerate() {
                land.percolation =
                    upstream_sim::land::blended_percolation(land.percolation, share[u], value[u]);
            }
            model.unit_land = Some(lands);
        }
        // The regional water balance: precipitation the grid misses or adds, per unit.
        if let Some(factor) = &package.precipitation_factor {
            let mut lands = model
                .unit_land
                .take()
                .unwrap_or_else(|| vec![model.params.land.clone(); package.units()]);
            for (land, f) in lands.iter_mut().zip(factor) {
                land.scale_precipitation(*f);
            }
            model.unit_land = Some(lands);
        }
        // Snow and rain by height inside a unit (`upstream_sim::land::HeightBand`).
        if let Some(bands) = &package.height_bands {
            let mut lands = model
                .unit_land
                .take()
                .unwrap_or_else(|| vec![model.params.land.clone(); package.units()]);
            for (land, own) in lands.iter_mut().zip(bands) {
                land.bands.clone_from(own);
            }
            model.unit_land = Some(lands);
        }
        let mut dead_storage_mm = 0.0;
        if let Some(aq) = &package.aquifer {
            let aquifer = match &package.zones {
                Some(z) => upstream_sim::basin::build_aquifer_zoned(
                    &package.reaches,
                    &package.geometry,
                    package.links.clone(),
                    &z.params
                        .iter()
                        .map(|p| p.aquifer.clone().unwrap_or_else(|| aq.clone()))
                        .collect::<Vec<_>>(),
                    &z.unit_zone,
                    package.aquifer_pattern.as_ref(),
                    &z.aquifer_levels,
                ),
                // The calibrations moved the map pattern to their aquifer values (`upstream-cli
                // basin --aquifer-table`); the game keeps it where the package has it.
                None => match &package.aquifer_pattern {
                    Some(pattern) => upstream_sim::basin::build_aquifer_spatial(
                        &package.reaches,
                        &package.geometry,
                        package.links.clone(),
                        aq,
                        pattern,
                    ),
                    None => build_aquifer(
                        &package.reaches,
                        &package.geometry,
                        package.links.clone(),
                        aq,
                    ),
                },
            };
            let area_m2 = package.area_km2() * 1e6;
            dead_storage_mm = aquifer
                .cells
                .iter()
                .map(|c| c.specific_yield * c.area_m2 * (c.drain_m - c.bottom_m).max(0.0))
                .sum::<f64>()
                / area_m2
                * 1000.0;
            model = model.with_aquifer(aquifer);
            // Exchanges with the groundwater: glacier runoff recharging the aquifer cell
            // (regions/common/groundwater.toml, [exchanges]).
            let exchanges = upstream_sim::exchanges::ExchangeParams::from_toml(GROUNDWATER_TEXT)?;
            model.glacier_aquifer_share = exchanges.glacier_runoff_aquifer_share;
            model.karst_spring_aquifer_share = exchanges.karst_spring_aquifer_share;
            model.wetland_bottom_conductivity_ms = exchanges.wetland_bottom_conductivity_ms;
            model.wetland_bottom_thickness_m = exchanges.wetland_bottom_thickness_m;
            // Rivers lose water to the cells whose heads lie below them (regions/common/
            // groundwater.toml); the riverbed follows the mean flow of the spin-up.
            if let Some(p) =
                upstream_sim::river_leakage::LeakageParams::from_toml_enabled(GROUNDWATER_TEXT)?
            {
                model = model.with_river_leakage(p);
            }
        }
        if let Some(params) = &package.karst {
            if package.aquifer.is_none() {
                return Err("karst parameters need an aquifer".into());
            }
            let mut karst =
                upstream_sim::basin::Karst::new(params.clone(), package.karst_share.clone());
            if let Some(z) = &package.zones {
                karst.unit_params = Some(
                    z.unit_zone
                        .iter()
                        .map(|&k| z.params[k].karst.clone().unwrap_or_else(|| params.clone()))
                        .collect(),
                );
            }
            model = model.with_karst(karst);
        }

        if let Some(l) = landscape.as_mut() {
            model = l.attach_static(model, &package, &initial);
        }
        // The glaciers keep their inventory geometry through the spin-up: repeating the first
        // years would melt them down cycle after cycle, and their ice would keep the storage
        // from converging. They take part again from the first forcing day.
        let glaciers = model.glaciers.take();
        let cycle_forcing = if simulate {
            package.forcing_days(first_index..cycle_days)
        } else {
            Vec::new()
        };
        progress.stage(Stage::SpinUp, "cycle 1");
        let mut changes: Vec<f64> = Vec::new();
        let mut observer = |s: upstream_sim::basin::SpinUpStep| {
            if let Some(c) = s.change {
                changes.push(c);
            } else if !s.day.is_multiple_of(8) {
                // Every eighth day is enough for a smooth bar.
                return;
            }
            let f = spinup_fraction(&changes, s.day % s.days, s.days, tolerance, max_cycles);
            progress.within(f, || match changes.last() {
                Some(c) => format!(
                    "cycle {}: storage change {:.1} % after the last cycle (stops below {:.0} %)",
                    if s.change.is_some() {
                        s.cycle + 1
                    } else {
                        s.cycle
                    },
                    100.0 * c,
                    100.0 * tolerance
                ),
                None => format!("cycle {}", s.cycle),
            });
        };
        let spun = if simulate {
            model.spin_up_observed(&cycle_forcing, tolerance, max_cycles, &mut observer)
        } else {
            upstream_sim::basin::SpinUp::default()
        };
        drop(cycle_forcing);
        progress.stage(
            Stage::Landscape,
            "water quality and the days to the campaign start",
        );
        model.glaciers = glaciers;
        if package.aquifer.is_some() {
            // The aquifer started from a steady state: the water below those heads is the
            // constant part of the state (see `Basin::spin_up`).
            dead_storage_mm = spun.reference_storage_mm;
        }
        let mut game = Self {
            model,
            compute: crate::compute::Compute::default(),
            flood_record_tables: String::new(),
            package,
            cursor: 0,
            dead_storage_mm,
            spinup: SpinupReport {
                cycles: spun.cycles,
                converged: spun.converged,
                storage_mm: 0.0,
                last_change_mm: spun.last_change_mm,
                steady_starts: spun.steady_starts,
            },
            start_outflow_m3s: Vec::new(),
            start_spring_m3s: Vec::new(),
            knowledge: Knowledge::new(DEFAULT_SEED),
            last_truth: None,
            recorder: None,
            climate: None,
            landscape,
            facts: CampaignFacts::default(),
            natural: None,
            natural_day: None,
            season_water: None,
            subdaily: crate::subdaily_game::FlashRecord::default(),
            weather: crate::weather_map::SeasonWeather::default(),
            hazards: None,
            hazard_season: (Vec::new(), Vec::new(), Vec::new()),
            snow_watch: None,
            avalanches: None,
            avalanche_release: None,
            avalanche_events: None,
            avalanche_weather: Vec::new(),
            avalanche_facts: Default::default(),
            household_heat: None,
            last_heat: None,
            trial: false,
        };
        game.model.water = water;
        if simulate
            && let Some((pop, conn, reference)) = people
            && let Some(mut l) = game.landscape.take()
        {
            progress.within(0.0, || {
                "water quality: loads, groundwater and lakes at their first-year level".into()
            });
            let cycle = game.package.forcing_days(first_index..cycle_days);
            game.model = l.attach_quality(
                game.model.clone(),
                &game.package,
                &cycle,
                (&pop, &conn),
                &reference,
            );
            game.landscape = Some(l);
        }
        if let Some(l) = game.landscape.as_ref() {
            l.attach_sediment(&mut game.model);
        }
        // Run from the first forcing day to the campaign start; the last day gives the
        // outflow of the spun-up state for the map before the first season.
        let mut last = None;
        let lead_days = if simulate {
            start_index - first_index
        } else {
            0
        };
        for (n, day) in (first_index..first_index + lead_days).enumerate() {
            last = Some(game.step_day(day));
            progress.within(0.5 + 0.5 * (n + 1) as f64 / lead_days as f64, || {
                format!(
                    "day {} of {lead_days} up to the campaign start, with water use and quality",
                    n + 1
                )
            });
        }
        let units = game.package.units();
        if let Some(day) = last {
            game.start_spring_m3s = game.spring_m3s(&day.spring_mm);
            game.start_outflow_m3s = day.outflow;
        } else {
            game.start_outflow_m3s = vec![0.0; units];
            game.start_spring_m3s = vec![0.0; units];
        }
        game.cursor = start_index;
        game.spinup.storage_mm = game.active_storage_mm();
        Ok(game)
    }

    /// Storage that takes part in the dynamics, mm over the basin.
    fn active_storage_mm(&self) -> f64 {
        self.model.storage_mm() - self.dead_storage_mm
    }

    /// Karst spring discharge per unit, m3/s, from the daily depth over the karst area
    /// (mm); zeros when `spring_mm` is empty (no karst).
    fn spring_m3s(&self, spring_mm: &[f64]) -> Vec<f64> {
        (0..self.package.units())
            .map(|u| {
                spring_mm.get(u).map_or(0.0, |mm| {
                    mm * self.package.karst_share[u] * self.package.reaches[u].area_km2 * 1000.0
                        / 86_400.0
                })
            })
            .collect()
    }

    /// Result of the spin-up.
    pub fn spinup(&self) -> SpinupReport {
        self.spinup
    }

    /// Outflow of every unit's reach on the last day before the first turn, m3/s: the
    /// river state of the spun-up model.
    pub fn start_outflow_m3s(&self) -> &[f64] {
        &self.start_outflow_m3s
    }

    /// Karst spring discharge of every unit on the last day before the first turn, m3/s.
    pub fn start_spring_m3s(&self) -> &[f64] {
        &self.start_spring_m3s
    }

    /// The basin model with its unit states.
    pub fn basin(&self) -> &Basin {
        &self.model
    }

    /// Mutable access to the basin for the player's actions (water system, reservoirs).
    /// Changes between seasons only; the report of the next season accounts for them.
    pub fn basin_mut(&mut self) -> &mut Basin {
        &mut self.model
    }

    /// The loaded package.
    pub fn package(&self) -> &Package {
        &self.package
    }

    /// Total water stored in land, rivers and aquifer, mm over the basin.
    pub fn storage_mm(&self) -> f64 {
        self.model.storage_mm()
    }

    /// Date of the next day to simulate (first day of the next turn).
    pub fn current_date(&self) -> Option<Date> {
        self.package.dates.get(self.cursor).copied().or_else(|| {
            // After the record the days are generated when the season is played; the date of
            // the next season is known before.
            let next = self.package.dates.last()?.next_day();
            self.climate
                .as_ref()
                .filter(|c| c.can_run(next))
                .map(|_| next)
        })
    }

    /// Index in the package of the next day to simulate (the package length when the next season
    /// is still to be generated).
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Whether the forcing series is exhausted.
    pub fn is_finished(&self) -> bool {
        self.cursor >= self.package.dates.len()
    }

    /// Last date of the forcing series.
    pub fn last_date(&self) -> Date {
        *self.package.dates.last().expect("forcing is not empty")
    }

    /// Whether a complete season remains in the forcing series.
    pub fn has_full_season(&self) -> bool {
        match self.current_date() {
            Some(d) => {
                d.next_season_start() <= self.last_date().next_day()
                    || self.climate.as_ref().is_some_and(|c| c.can_run(d))
            }
            None => false,
        }
    }

    /// Steps the model one day with the forcing of day index `day`.
    fn step_day(&mut self, day: usize) -> upstream_sim::basin::BasinDay {
        // The natural reference of the ecology: it sees the package weather (the land-use effects
        // of the player are not natural) and the calendar day of the model (which
        // `Landscape::before_day` sets from the date, so a leap year does not shift it). The two
        // basins share nothing, so on a large package they step at the same time.
        if self.avalanche_weather.is_empty() {
            self.catch_up_avalanches(day);
        }
        let weather = self.begin_model_day(day);
        let Some(mut natural) = self.natural.take() else {
            return self.step_model_day(day, weather);
        };
        natural.day_of_year = self.model.day_of_year;
        // The weather of the game's basin is that of the package unless the player's land use changed it.
        let forcing = match &weather.adjust {
            None => weather.forcing.clone(),
            Some(_) => self.package.forcing(day),
        };
        let (result, outflow) = if natural.columns.len() >= PARALLEL_UNITS {
            std::thread::scope(|s| {
                let reference = s.spawn(|| natural.step(&forcing).outflow);
                let result = self.step_model_day(day, weather);
                (result, reference.join().expect("natural reference"))
            })
        } else {
            let result = self.step_model_day(day, weather);
            (result, natural.step(&forcing).outflow)
        };
        self.natural = Some(natural);
        self.natural_day = Some(outflow);
        result
    }

    /// The weather of the day for the game's basin, and the state the landscape sets before it.
    fn begin_model_day(&mut self, day: usize) -> DayWeather {
        // Land-use effects on the weather (local temperature, moisture recycling): only after the
        // player changed the land use, else the package forcing as it is.
        let adjust = self
            .landscape
            .as_mut()
            .and_then(|l| l.forcing_adjustment(&self.model, &self.package, day));
        let forcing = match &adjust {
            Some(a) => self.package.forcing_adjusted(day, a),
            None => self.package.forcing(day),
        };
        // Basins without a landscape follow the calendar too, leap days included.
        self.model.day_of_year = crate::landscape::calendar_day(self.package.dates[day]);
        if let Some(l) = self.landscape.as_mut() {
            // Dams of the record bring their first water at the turn of a year: the ledger of the
            // units books it where it was added.
            let year_turn = self.season_water.as_ref().is_some_and(|w| {
                w.ledger.days == 0
                    || day > 0 && self.package.dates[day].year != self.package.dates[day - 1].year
            });
            let before = year_turn.then(|| self.model.unit_stores());
            l.before_day(&mut self.model, &self.package, day, &forcing);
            if let (Some(before), Some(w)) = (before, self.season_water.as_mut()) {
                w.book_added(&before, &self.model.unit_stores());
            }
        }
        DayWeather { forcing, adjust }
    }

    /// The day of the game's basin and of what follows it (landscape, recorder, hazards).
    fn step_model_day(
        &mut self,
        day: usize,
        DayWeather { forcing, adjust }: DayWeather,
    ) -> upstream_sim::basin::BasinDay {
        let result = self.model.step(&forcing);
        if let Some(l) = self.landscape.as_mut() {
            l.after_day(&self.package, day, &forcing, &result);
            if l.has_land_weather() {
                l.after_basin_day(&self.model, &self.package, &forcing, adjust.as_deref());
            }
        }
        if let Some(recorder) = self.recorder.as_mut() {
            recorder.record(&forcing, &result);
        }
        if let Some(h) = self.hazards.as_mut() {
            let water: Vec<f64> = self
                .model
                .concentrations()
                .iter()
                .map(|c| c.temp_c)
                .collect();
            let air: Vec<f64> = forcing.iter().map(|f| f.temperature).collect();
            let precip: Vec<f64> = forcing.iter().map(|f| f.precipitation).collect();
            let date = self.package.dates[day];
            let events = h.step(
                date.year,
                date.month,
                &water,
                &air,
                &precip,
                &result.outflow,
            );
            let (list, max, days) = &mut self.hazard_season;
            if max.len() != h.ice.len() {
                *max = vec![0.0; h.ice.len()];
                *days = vec![0; h.ice.len()];
            }
            for (u, ice) in h.ice.iter().enumerate() {
                if ice.covered {
                    days[u] += 1;
                    max[u] = max[u].max(ice.thickness_cm);
                }
            }
            list.extend(events.into_iter().map(|e| (date, e)));
            if let Some(w) = self.snow_watch.as_mut() {
                let snow: Vec<f64> = precip
                    .iter()
                    .zip(&air)
                    .map(|(mm, c)| if *c < h.params.snow_below_c { *mm } else { 0.0 })
                    .collect();
                let elevation: Vec<f64> = h.terrain.iter().map(|t| t.mean_elevation_m).collect();
                let ground: Vec<f64> = self.model.columns.iter().map(|c| c.snow).collect();
                let units = w.sum.step(&snow, &elevation, &ground, &w.rules);
                w.found.snow.extend(units.into_iter().map(|u| (w.day, u)));
                let slow = w
                    .lines
                    .snow(w.day, &precip, &air, &elevation, h.params.snow_below_c);
                w.found.winter.extend(slow);
                let slow = w.lines.temperature(w.day, &air, &elevation);
                w.found.restrictions.extend(slow);
                w.day += 1;
            }
        }
        self.book_avalanche_weather(day, adjust.as_deref());
        result
    }

    /// Starts the natural reference of the ecology model from the state now: a copy of the basin
    /// without water use, quality chain and reservoirs (lakes stay), with the fields under grass
    /// cover in its sediment layer, stepped in lockstep with the game from the next day (`docs/modules/ecology.md`). Reservoirs placed later by the
    /// water-body schedule never enter it.
    pub fn attach_natural_reference(&mut self) {
        let mut n = self.model.clone();
        n.water = None;
        n.quality = None;
        // The sediment reference: the same catchment with its fields under the grassland cover
        // factor (the fine sediment of the arable land is the pressure the status counts).
        if let Some(s) = n.sediment.as_mut() {
            let grass = s.params.cover.get("grass").copied();
            let group = s.params.care_group.clone();
            if let Some(c) = grass {
                s.params.cover.insert(group, c);
            }
        }
        let reservoirs: Vec<usize> = (0..n.river.waterbodies.len())
            .filter(|&i| {
                matches!(
                    n.river.waterbodies[i],
                    Some(upstream_sim::lakes::Waterbody::Reservoir(_))
                )
            })
            .collect();
        for i in reservoirs {
            n.remove_waterbody(i);
        }
        self.natural = Some(n);
    }

    /// Starts the hazard triggers (`upstream_sim::hazards`): river ice from the water temperature
    /// of the quality chain (else the air), debris flows and avalanches on the high units.
    pub fn attach_hazards(
        &mut self,
        params: upstream_sim::hazards::HazardParams,
        mean_flow_m3s: &[f64],
    ) {
        let units = self.package.units();
        let terrain = (0..units)
            .map(|u| upstream_sim::hazards::UnitTerrain {
                area_km2: self.package.reaches[u].area_km2,
                mean_elevation_m: self.package.geometry[u].mean_elevation_m,
                mean_flow_m3s: mean_flow_m3s.get(u).copied().unwrap_or(0.0),
            })
            .collect();
        self.hazards = Some(upstream_sim::hazards::Hazards::new(params, terrain));
    }

    /// Starts to watch the snowfall, the heat and the cold on the transport links, for the coming season; `None` ends it. The sum starts empty, so a
    /// snowfall over the turn of two seasons (the ends of November and February) counts only from there.
    pub fn watch_snow(&mut self, transport: Option<&Transport>) {
        self.snow_watch = transport.map(|t| SnowWatch {
            rules: t.rules.closures.clone(),
            lines: Lines::new(t),
            sum: SnowSum::default(),
            day: 0,
            found: Triggers::default(),
        });
    }

    /// What the daily weather of the season does to the lines: avalanche danger by unit, snow on the lines, railways slowed by heat and cold.
    pub fn take_line_weather(&mut self) -> Triggers {
        self.snow_watch
            .take()
            .map_or_else(Default::default, |w| w.found)
    }

    /// Warming of the extremes at home against the years 2004 to 2023, for which the faults of the railway lines are recorded, K.
    pub fn line_warming_k(&self, year: i32) -> f64 {
        let k = self
            .climate
            .as_ref()
            .and_then(|c| c.warming().warming_vs_reference(year, FAULT_RECORD));
        LOCAL_WARMING * k.unwrap_or(0.0)
    }

    /// Whether the hazard triggers run.
    pub fn has_hazards(&self) -> bool {
        self.hazards.is_some()
    }

    /// The hazard layer (validation: the probe of a unit).
    pub fn hazards_mut(&mut self) -> Option<&mut upstream_sim::hazards::Hazards> {
        self.hazards.as_mut()
    }

    /// Calendar days (1 to 365) of the model and of the natural reference after the last step.
    #[cfg(test)]
    pub(crate) fn calendar_days(&self) -> (u32, Option<u32>) {
        let natural = self.natural.as_ref().map(|n| n.day_of_year);
        (self.model.day_of_year, natural)
    }

    /// Whether the natural reference runs.
    pub fn has_natural_reference(&self) -> bool {
        self.natural.is_some()
    }

    /// Annual maxima of the daily outflow of every unit (`[unit][year]`, m3/s) from a run of
    /// the hydrology alone over the first `years` calendar years of the record: a copy of the
    /// model as it stands now, with water use, the quality chain and the yearly landscape
    /// changes left out (the flood statistics of the water fund, `actions/costs.rs`). Years with
    /// fewer than 300 days are left out.
    pub fn simulated_annual_maxima(&self, years: usize) -> Vec<Vec<f64>> {
        self.simulated_annual_maxima_progress(years, &Progress::none())
    }

    /// [`Game::simulated_annual_maxima`] that reports every simulated year to `progress`.
    pub fn simulated_annual_maxima_progress(
        &self,
        years: usize,
        progress: &Progress,
    ) -> Vec<Vec<f64>> {
        self.simulated_record(years, crate::explain::normals::Period::default(), progress)
            .0
    }

    /// The run over the record for [`Game::simulated_annual_maxima`], which also returns the usual
    /// water of every unit in the seasons of `period` ([`crate::explain::normals`]).
    pub fn simulated_record(
        &self,
        years: usize,
        period: crate::explain::normals::Period,
        progress: &Progress,
    ) -> (Vec<Vec<f64>>, crate::explain::normals::Normals) {
        let units = self.package.units();
        let mut out = vec![Vec::new(); units];
        let Some(first) = self.package.dates.first() else {
            return (out, crate::explain::normals::Normals::default());
        };
        let end_year = first.year + i32::try_from(years).unwrap_or(i32::MAX - first.year);
        let last_year = self
            .package
            .dates
            .last()
            .map_or(first.year, |d| d.year)
            .min(end_year - 1);
        let span = f64::from((last_year - first.year + 1).max(1));
        let mut usual =
            crate::explain::normals::Collector::new(period.within(first.year, last_year));
        let mut basin = self.model.clone();
        basin.water = None;
        basin.quality = None;
        let mut year = first.year;
        let mut max = vec![0.0f64; units];
        let mut days = 0usize;
        let close = |max: &mut Vec<f64>, days: usize, out: &mut Vec<Vec<f64>>| {
            if days >= 300 {
                for (o, m) in out.iter_mut().zip(max.iter()) {
                    o.push(*m);
                }
            }
            max.iter_mut().for_each(|m| *m = 0.0);
        };
        for (day, date) in self.package.dates.iter().enumerate() {
            if date.year >= end_year {
                break;
            }
            if date.year != year {
                close(&mut max, days, &mut out);
                year = date.year;
                days = 0;
                progress.within(f64::from(year - first.year) / span, || {
                    format!(
                        "river flow of {year} ({} of {span:.0} years) for the flood statistics",
                        year - first.year + 1
                    )
                });
            }
            basin.day_of_year = crate::landscape::calendar_day(*date);
            usual.before_day(*date, &mut basin);
            let d = basin.step(&self.package.forcing(day));
            usual.after_day(&d);
            for (m, q) in max.iter_mut().zip(&d.outflow) {
                *m = m.max(*q);
            }
            days += 1;
        }
        close(&mut max, days, &mut out);
        (out, usual.finish())
    }

    /// Puts water that was not used after all back into the season just played: into the groundwater of its
    /// cells and, without delay and downstream along the reaches, into the rivers. The balance of the
    /// season stays closed. Lakes on the way pass it on, and the hydropower of the season does not see it.
    pub fn book_unused(&mut self, report: &mut SeasonReport, water: &UnusedWater) {
        let units = self.package.units();
        let mut gained = vec![0.0; units];
        for (day, river) in &water.river {
            let mut m3 = river.clone();
            for &u in self.model.river.order() {
                // A river cannot lose more return flow than it carries.
                let out = &mut report.daily_unit_outflow_m3s[*day][u];
                *out = (*out + m3[u] / 86_400.0).max(0.0);
                gained[u] += m3[u];
                if let Some(d) = self.model.river.reaches[u].downstream {
                    m3[d] += m3[u];
                }
            }
            let outlet = self.package.outlet;
            report.daily_discharge_m3s[*day] = report.daily_unit_outflow_m3s[*day][outlet];
        }
        if let Some(a) = self.model.aquifer.as_mut() {
            for (u, (c, head)) in a.cells.iter().zip(&mut a.head).enumerate() {
                let m3 = water.from_wells[u] - water.returned_ground[u];
                *head += m3 / (c.specific_yield * c.area_m2);
            }
        }
        let mm = self.package.area_km2() * 1000.0;
        for (u, m3) in gained.iter().enumerate() {
            report.unit_outflow_m3s[u] += m3 / 86_400.0 / report.days.max(1) as f64;
            if u == self.package.outlet {
                report.discharge_mm += m3 / mm;
            } else if self.package.reaches[u].downstream.is_none() {
                report.other_outlets_mm += m3 / mm;
            }
        }
        report.withdrawn_m3 -= water.withdrawn_m3();
        report.water_use_net_mm -= (water.withdrawn_m3() - water.returned_m3()) / mm;
        report.storage_end_mm = self.model.storage_mm();
        if let Some(w) = self.season_water.as_mut() {
            w.book_unused(water, &gained);
        }
    }

    /// Hands over the water of every unit over the season just played.
    pub fn take_season_water(&mut self) -> Option<crate::explain::record::SeasonRecord> {
        self.season_water.take()
    }

    /// True state of the last simulated season (`None` before the first). Not for display.
    pub fn last_truth(&self) -> Option<&SeasonTruth> {
        self.last_truth.as_ref()
    }

    /// Simulates the next meteorological season and returns its report, or `None` if
    /// the forcing series does not contain the whole season.
    pub fn advance_season(&mut self) -> Option<SeasonReport> {
        if !self.has_full_season() {
            return None;
        }
        let start = self.current_date()?;
        let end_exclusive = start.next_season_start();
        if let Some(climate) = self.climate.as_mut() {
            // Climate engine for the game year, then the generated weather of the part of the
            // season that lies after the record (climate_game.rs, time.rs).
            let ready = climate.ensure_year(start.season_year()).and_then(|()| {
                climate.warm_record_days(&mut self.package, self.cursor, end_exclusive);
                climate.weaken_record_days(&mut self.package, self.cursor, end_exclusive);
                climate.extend(&mut self.package, self.knowledge.seed, end_exclusive)
            });
            if let Err(e) = ready {
                eprintln!("climate: {e}");
                return None;
            }
            // Without the land-cover layer (which applies the effect per class) the stomatal effect
            // of CO2 acts on the reference evapotranspiration of the package days, for the rise of
            // CO2 against the conditions of the weather (zero for the record replayed in its years,
            // so the record runs as the calibrated model; package.rs).
            if self.landscape.as_ref().is_none_or(|l| !l.has_landcover()) {
                self.package.pet_co2_rise = Some(climate.co2_rise_series());
            } else if let Some(l) = self.landscape.as_mut() {
                // With land cover the layer applies the effect per class, for the same rise.
                l.co2_rise = Some(climate.co2_rise_series());
            }
            // The engine's concentration replaces the observed CO2 of the landscape after the record.
            if let Some(l) = self.landscape.as_mut() {
                // Record years carry the observed values, later years the engine's.
                l.co2_override = Some(
                    climate
                        .records()
                        .iter()
                        .map(|r| (r.year, r.co2_ppm))
                        .collect(),
                );
            }
        }
        // The heat response of the household demand, now that the season's weather is known.
        self.last_heat = self.household_heat.take().map(|order| {
            let to = self.cursor
                + self.package.dates[self.cursor..]
                    .iter()
                    .take_while(|d| **d < end_exclusive)
                    .count();
            order.apply(&self.package, self.cursor, to, self.model.water.as_mut())
        });
        let units = self.package.units();
        let outlet = self.package.outlet;
        let other_outlets: Vec<usize> = (0..units)
            .filter(|&u| u != outlet && self.package.reaches[u].downstream.is_none())
            .collect();
        let to_mm = 86_400.0 / (self.package.area_km2() * 1000.0);
        let mut report = SeasonReport {
            season: start.season(),
            year: start.season_year(),
            start,
            end: start,
            days: 0,
            precipitation_mm: 0.0,
            rain_mm: 0.0,
            snowfall_mm: 0.0,
            melt_mm: 0.0,
            recharge_mm: 0.0,
            evapotranspiration_mm: 0.0,
            generated_runoff_mm: 0.0,
            discharge_mm: 0.0,
            other_outlets_mm: 0.0,
            observed_mm: 0.0,
            observed_days: 0,
            storage_start_mm: self.model.storage_mm(),
            storage_end_mm: 0.0,
            daily_discharge_m3s: Vec::new(),
            daily_observed_m3s: Vec::new(),
            unit_outflow_m3s: vec![0.0; units],
            unit_spring_m3s: vec![0.0; units],
            allocations: Vec::new(),
            daily_unit_outflow_m3s: Vec::new(),
            daily_natural_outflow_m3s: Vec::new(),
            unit_temp_max_c: Vec::new(),
            unit_nitrate_n_mg_l: Vec::new(),
            unit_phosphorus_mg_l: Vec::new(),
            unit_ssc_mg_l: Vec::new(),
            natural_ssc_mg_l: Vec::new(),
            hazards: Vec::new(),
            unit_ice_max_cm: Vec::new(),
            unit_ice_days: Vec::new(),
            avalanches: None,
            water_use_net_mm: 0.0,
            withdrawn_m3: 0.0,
            supply_deficit_m3: 0.0,
        };
        // Water that weights the season's nitrate and phosphorus, m3/s summed over the days.
        let mut quality_flow: Vec<f64> = Vec::new();
        let m3_per_mm = self.package.area_km2() * 1000.0;
        self.recorder = (!self.trial).then(|| SeasonRecorder::new(units));
        self.subdaily.begin_season(units);
        if !self.trial {
            self.weather.begin(&self.package, self.cursor);
        }
        if let Some(l) = self.landscape.as_mut() {
            l.take_added_m3();
        }
        // The sediment season starts with this season (the days before the campaign are not counted).
        if let Some(layer) = self.model.sediment.as_mut() {
            layer.take_season();
        }
        if let Some(layer) = self.natural.as_mut().and_then(|n| n.sediment.as_mut()) {
            layer.take_season();
        }
        self.model.record_units = !self.trial;
        self.season_water =
            (!self.trial).then(|| crate::explain::record::SeasonRecord::open(&self.model));
        while self.cursor < self.package.dates.len()
            && self.package.dates[self.cursor] < end_exclusive
        {
            let day = self.cursor;
            let d = self.step_day(day);
            if let Some(w) = self.season_water.as_mut() {
                w.add_day(&self.model, &d);
            }
            self.cursor += 1;
            report.end = self.package.dates[day];
            self.subdaily.record_day(&d, self.package.dates[day]);
            if !self.trial {
                self.weather.record_day(&self.package, day, &d);
            }
            report.days += 1;
            report.precipitation_mm += d.precipitation;
            report.rain_mm += d.rain;
            report.snowfall_mm += d.snowfall;
            report.melt_mm += d.melt;
            report.recharge_mm += d.recharge;
            report.evapotranspiration_mm += d.evapotranspiration;
            report.generated_runoff_mm += d.runoff;
            let q = d.outflow[outlet];
            report.discharge_mm += q * to_mm;
            report.other_outlets_mm += other_outlets
                .iter()
                .map(|&u| d.outflow[u] * to_mm)
                .sum::<f64>();
            report.daily_discharge_m3s.push(q);
            report.daily_unit_outflow_m3s.push(d.outflow.clone());
            if let Some(n) = self.natural_day.take() {
                report.daily_natural_outflow_m3s.push(n);
            }
            let c = self.model.concentrations();
            if !c.is_empty() {
                if report.unit_temp_max_c.is_empty() {
                    report.unit_temp_max_c = vec![f64::NEG_INFINITY; units];
                    report.unit_nitrate_n_mg_l = vec![0.0; units];
                    report.unit_phosphorus_mg_l = vec![0.0; units];
                }
                // Nitrate and phosphorus as flow-weighted means of the season (the mass the reach
                // carried over its water): a reach that holds almost no water on a day (a dry
                // stream, frozen headwaters) has no meaningful concentration that day.
                if quality_flow.is_empty() {
                    quality_flow = vec![0.0; units];
                }
                for (u, x) in c.iter().enumerate().take(units) {
                    report.unit_temp_max_c[u] = report.unit_temp_max_c[u].max(x.temp_c);
                    let q = d.outflow.get(u).copied().unwrap_or(0.0).max(0.0);
                    report.unit_nitrate_n_mg_l[u] += x.n * q;
                    report.unit_phosphorus_mg_l[u] += x.p * q;
                    quality_flow[u] += q;
                }
            }
            if let Some(y) = &d.glacier_year_end {
                // Ice put back while the geometry is held at the survey
                // (`GlacierLayer::survey_year`): water the glaciers gave without losing it.
                report.water_use_net_mm += y.withheld_water_m3() / m3_per_mm;
            }
            report.water_use_net_mm += (d.withdrawn_m3 - d.returns_decided_m3
                + d.waterbody_evaporation_m3
                - d.waterbody_precipitation_m3
                - d.boundary_inflow_m3)
                / m3_per_mm;
            report.withdrawn_m3 += d.withdrawn_m3;
            report.supply_deficit_m3 += d.supply_deficit_m3;
            if let Some(a) = d.allocation {
                report.allocations.push(a);
            }
            for (sum, out) in report.unit_outflow_m3s.iter_mut().zip(&d.outflow) {
                *sum += out;
            }
            for (sum, spring) in report
                .unit_spring_m3s
                .iter_mut()
                .zip(self.spring_m3s(&d.spring_mm))
            {
                *sum += spring;
            }
            let observed = self.package.observed_m3s[day];
            if observed.is_nan() {
                report.daily_observed_m3s.push(f64::NAN);
            } else {
                report.observed_mm += observed * to_mm;
                report.observed_days += 1;
                report.daily_observed_m3s.push(observed);
            }
        }
        for v in report
            .unit_outflow_m3s
            .iter_mut()
            .chain(&mut report.unit_spring_m3s)
        {
            *v /= report.days as f64;
        }
        for ((n, p), q) in report
            .unit_nitrate_n_mg_l
            .iter_mut()
            .zip(report.unit_phosphorus_mg_l.iter_mut())
            .zip(&quality_flow)
        {
            let (nw, pw) = if *q > 0.0 {
                (*n / q, *p / q)
            } else {
                (0.0, 0.0)
            };
            (*n, *p) = (nw, pw);
        }
        if let Some(l) = self.landscape.as_mut() {
            // Water that data dams placed during the season brought as their initial storage.
            report.water_use_net_mm -= l.take_added_m3() / m3_per_mm;
            l.finish_land_weather_season();
        }
        report.storage_end_mm = self.model.storage_mm();
        self.model.record_units = false;
        if let Some(w) = self.season_water.as_mut() {
            w.finish(&self.model);
        }
        if self.model.subdaily.is_some() {
            self.subdaily.end_season(
                f64::from(report.start.year) + f64::from(report.start.day_of_year()) / 365.25,
            );
        }
        if let Some(recorder) = self.recorder.take() {
            let truth = recorder.finish(&self.model);
            self.knowledge.observe(&truth);
            self.last_truth = Some(truth);
        }
        if let Some(l) = self.landscape.as_mut() {
            // Middle of the season as a decimal year: its first day plus half its length.
            let mid_year = f64::from(report.start.year)
                + (f64::from(report.start.day_of_year()) - 1.0 + 0.5 * report.days as f64) / 365.25;
            l.finish_sediment_season(
                &mut self.model,
                report.year,
                report.season as usize,
                mid_year,
            );
            if let Some(last) = l.sediment_history.last()
                && self.model.sediment.is_some()
            {
                report.unit_ssc_mg_l = last.ssc_mean_mg_l.clone();
            }
        }
        if let Some(layer) = self.natural.as_mut().and_then(|n| n.sediment.as_mut()) {
            let s = layer.take_season();
            report.natural_ssc_mg_l = (0..s.ssc_sum.len()).map(|i| s.ssc_mean(i)).collect();
        }
        let (list, max, days) = std::mem::take(&mut self.hazard_season);
        report.hazards = list;
        report.unit_ice_max_cm = max;
        report.unit_ice_days = days;
        report.avalanches = self.run_avalanches(&mut report.hazards);
        Some(report)
    }
}

// The parts of a running season (`recorder`, `natural_day`, `hazard_season`, `snow_watch`, `line_watch`, `avalanche_weather`) are empty between
// seasons, the only time a campaign is saved (`crate::save`).
upstream_sim::snapshot! { Game {
    saved {
        cursor: usize,
        dead_storage_mm: f64,
        spinup: SpinupReport,
        start_outflow_m3s: Vec<f64>,
        start_spring_m3s: Vec<f64>,
        last_truth: Option<SeasonTruth>,
    }
    nested {
        package: Package,
        model: Basin,
        knowledge: Knowledge,
        climate: Option<crate::climate_game::ClimateGame>,
        landscape: Option<Landscape>,
        natural: Option<Basin>,
        subdaily: crate::subdaily_game::FlashRecord,
        weather: crate::weather_map::SeasonWeather,
        hazards: Option<upstream_sim::hazards::Hazards>,
    }
    optional {
        avalanches: upstream_sim::avalanche::Avalanches,
        avalanche_release: upstream_sim::avalanche::release::Release,
        avalanche_events: upstream_sim::avalanche::events::Events,
    }
    runtime { compute, flood_record_tables, facts, recorder, natural_day, season_water, hazard_season, snow_watch, avalanche_weather, avalanche_facts, household_heat, last_heat, trial }
} }

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use upstream_sim::{
        basin::{AquiferParams, BasinParams, UnitGeometry},
        groundwater::Link,
        karst::KarstParams,
        land::Params,
        river::Reach,
    };

    /// Synthetic package: `years` of contiguous days from 2000-01-01 on three units with
    /// seasonal temperature and a rain pattern; observed discharge is constant 1 m3/s
    /// except on the 15th of each month.
    fn package(years: i32, precipitation: f64, aquifer: bool) -> Package {
        package_with_karst(years, precipitation, aquifer, false)
    }

    /// Like [`package`], optionally with karst on the two upper units.
    fn package_with_karst(years: i32, precipitation: f64, aquifer: bool, karst: bool) -> Package {
        let reaches = vec![
            Reach {
                downstream: Some(2),
                area_km2: 12.0,
                length_km: 4.0,
            },
            Reach {
                downstream: Some(2),
                area_km2: 8.0,
                length_km: 3.0,
            },
            Reach {
                downstream: None,
                area_km2: 5.0,
                length_km: 2.0,
            },
        ];
        let geometry = [(900.0, 700.0), (850.0, 650.0), (700.0, 600.0)]
            .into_iter()
            .map(|(m, o)| UnitGeometry {
                mean_elevation_m: m,
                outlet_elevation_m: o,
            })
            .collect();
        let links = vec![
            Link {
                a: 0,
                b: 2,
                width_m: 3000.0,
                distance_m: 4000.0,
            },
            Link {
                a: 1,
                b: 2,
                width_m: 2000.0,
                distance_m: 3500.0,
            },
        ];
        let (mut dates, mut forcing, mut obs) = (Vec::new(), Vec::new(), Vec::new());
        let mut date = Date::new(2000, 1, 1);
        let end = Date::new(2000 + years, 1, 1);
        let mut k = 0usize;
        while date < end {
            let phase = f64::from(date.day_of_year()) / 365.0 * std::f64::consts::TAU;
            let t = 8.0 - 12.0 * phase.cos();
            for u in 0..3usize {
                // Rain on every third day, same long-term mean as `precipitation`.
                forcing.push(if (k + u).is_multiple_of(3) {
                    (3.0 * precipitation) as f32
                } else {
                    0.0
                });
                forcing.push((t - 4.0 - u as f64) as f32);
                forcing.push((t + 4.0 - u as f64) as f32);
                forcing.push(0.9); // vapour pressure, kPa
                forcing.push((14.0 - 10.0 * phase.cos()) as f32); // radiation, MJ m-2
                forcing.push(2.0); // wind, m s-1
            }
            obs.push(if date.day == 15 { f64::NAN } else { 1.0 });
            dates.push(date);
            date = date.next_day();
            k += 1;
        }
        Package {
            reaches,
            geometry,
            links,
            outlet: 2,
            params: BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            },
            aquifer: aquifer.then_some(AquiferParams {
                conductivity_ms: 1e-4,
                specific_yield: 0.05,
                thickness_m: 50.0,
                drain_time_days: 60.0,
            }),
            karst: (aquifer && karst).then(KarstParams::default),
            dates,
            forcing,
            elevation_m: vec![900.0, 850.0, 700.0],
            latitude_deg: vec![47.6, 47.8, 48.0],
            karst_share: if karst {
                vec![0.6, 0.3, 0.0]
            } else {
                vec![0.0; 3]
            },
            percolation: None,
            precipitation_factor: None,
            height_bands: None,
            observed_m3s: obs,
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

    fn game(years: i32, precipitation: f64, aquifer: bool) -> Game {
        Game::new(package(years, precipitation, aquifer), DEFAULT_WARMUP_YEARS).unwrap()
    }

    /// Avalanche tables with one cell on unit 0 and a law that reads the snowfall of three days.
    fn avalanches() -> upstream_sim::avalanche::Avalanches {
        use upstream_sim::avalanche::{Avalanches, Params, RegionParams, Tables, danger::FEATURES};
        let common: toml::Table = include_str!("../../../regions/common/avalanche.toml")
            .parse()
            .unwrap();
        let params: Params = common["snow"].clone().try_into().unwrap();
        let rose: String = (0..3).map(|u| format!("{u},0,0,0,0,0,0,1,0\n")).collect();
        let tables = Tables::parse(
            [
                &format!("{}\n0,2,2250,5,1,1,1,1\n", Tables::CELLS),
                &format!("{}\n0,A\n", Tables::REGIONS),
                &format!("{}\n0,0,2,4\n", Tables::REGION_CELLS),
                &format!("{}\n{rose}", Tables::ROSE),
            ],
            3,
        )
        .unwrap();
        let region = RegionParams {
            slope_wind: 3.0,
            solar_offset_h: 0.0,
            features: FEATURES
                .iter()
                .map(|f| {
                    (
                        f.to_string(),
                        [0.0, 1.0, f64::from(u8::from(*f == "new_snow_3d"))],
                    )
                })
                .collect(),
            cuts: vec![0.1, 1.0, 2.0],
            extreme: None,
            band_2_3: 0.5,
        };
        Avalanches::new(params, region, tables, vec![(900.0, 1.2); 3], 47.6, 1).unwrap()
    }

    /// One link below the cell of [`avalanches`]; every day of the winter has a fair chance of an avalanche.
    pub(crate) fn avalanche_release() -> upstream_sim::avalanche::release::Release {
        use upstream_sim::avalanche::release::{FEATURES, Release, ReleaseParams};
        let weight = |f: &str| f64::from(u8::from(f == "snow_30d"));
        let params = ReleaseParams {
            base: -4.0,
            area_exponent: 1.0,
            min_unit_km2: 1.0,
            extent_years: 5.0,
            winter_variance: 0.2,
            storm_variance: 0.5,
            group_variance: 0.5,
            closures_per_release: 1.0,
            provinces: Default::default(),
            features: FEATURES
                .iter()
                .map(|f| (f.to_string(), [0.0, 1.0, weight(f)]))
                .collect(),
        };
        let units = format!("{}\n0,A,50,20,80,30\n", Release::UNITS);
        let links = format!("{}\nrail:A-B,0,0.5\n", Release::LINKS);
        Release::new(
            params,
            &[11, 12, 1, 2, 3, 4],
            avalanches().cells(),
            [&units, &links],
            1,
        )
        .unwrap()
    }

    /// Avalanches in the unit of [`avalanches`]; most days of the winter have one.
    pub(crate) fn avalanche_events() -> upstream_sim::avalanche::events::Events {
        use upstream_sim::avalanche::events::Events;
        let (rule, law) = avalanche_law();
        let units = format!("{}\n0,A,20,10,50,20,80,30\n", Events::UNITS);
        let months = [11, 12, 1, 2, 3, 4];
        Events::new(&rule, &law, &months, avalanches().cells(), &units, 1).unwrap()
    }

    fn avalanche_law() -> (
        upstream_sim::avalanche::events::EventParams,
        upstream_sim::avalanche::events::Law,
    ) {
        use upstream_sim::avalanche::events::{
            EventParams, ForestTable, Law, LineTable, Variances,
        };
        let rule = EventParams {
            law: String::new(),
            min_unit_km2: 1.0,
            area_km2: 4.0,
            tree_area: 1.0,
        };
        let split = vec![0.0, 20.0, 1.0, 2.0];
        let law = Law {
            line: LineTable {
                base: -1.0,
                area: 1.0,
                features: [("l30".to_string(), [0.0, 1.0, 1.0])].into(),
            },
            tree_features: vec!["snow_30d".into()],
            forest: ForestTable {
                base: -1.0,
                trees: vec![vec![split, vec![0.0], vec![1.0]]],
            },
            variance: Variances {
                winter: 0.2,
                storm: 0.5,
                group: 0.5,
            },
        };
        (rule, law)
    }

    #[test]
    fn avalanches_run_beside_the_basin_and_catch_up_with_the_winter() {
        let new = || Game::new(package(4, 6.0, false), 1).unwrap();
        let (mut off, mut on, mut late) = (new(), new(), new());
        on.avalanches = Some(avalanches());
        on.avalanche_release = Some(avalanche_release());
        on.avalanche_events = Some(avalanche_events());
        let (mut levels, mut closures, mut marked) = (Vec::new(), 0, 0);
        let mut fallen = Vec::new();
        for season in 0..6 {
            if season == 4 {
                // Switched on later: the winter so far runs first, so that the snow is the same.
                late.avalanches = Some(avalanches());
                late.avalanche_release = Some(avalanche_release());
                late.avalanche_events = Some(avalanche_events());
            }
            let (a, b, c) = (
                off.advance_season().unwrap(),
                on.advance_season().unwrap(),
                late.advance_season().unwrap(),
            );
            assert!(a.avalanches.is_none());
            assert_eq!(a.daily_unit_outflow_m3s, b.daily_unit_outflow_m3s);
            assert_eq!(a.storage_end_mm.to_bits(), b.storage_end_mm.to_bits());
            let danger = b.avalanches.unwrap();
            assert_eq!((danger.start, danger.levels.len()), (Some(b.start), b.days));
            if season >= 4 {
                assert_eq!(c.avalanches.unwrap(), danger);
                assert_eq!(
                    late.avalanches().unwrap().snow(),
                    on.avalanches().unwrap().snow()
                );
            }
            // The marks "2 to 3" are for display: none outside the levels 2 and 3, and none in a save.
            assert_eq!(danger.between.len(), b.days);
            for (level, mark) in danger.levels.iter().zip(&danger.between) {
                assert!(!mark[0] || [2, 3].contains(&level[0]));
                marked += usize::from(mark[0]);
            }
            let saved = rmp_serde::to_vec_named(&danger).unwrap();
            let kept: crate::avalanche_game::SeasonDanger = rmp_serde::from_slice(&saved).unwrap();
            assert!(kept.between.is_empty() && kept.levels == danger.levels);
            for (day, link) in &danger.closures {
                assert!(link == "rail:A-B" && danger.levels[*day as usize][0] > 0);
            }
            closures += danger.closures.len();
            // The record starts in January without the autumn before: nothing until the first summer.
            fallen.push(danger.events.as_ref().map(Vec::len));
            for (day, unit) in danger.events.iter().flatten() {
                assert!(*unit == 0 && danger.levels[*day as usize][0] > 0);
            }
            levels.extend(danger.levels.into_iter().flatten());
        }
        assert!(
            levels.contains(&0) && levels.contains(&1) && levels.contains(&2),
            "{levels:?}"
        );
        assert!(closures > 0 && marked > 0, "{closures} {marked}");
        assert_eq!(fallen[0], None, "{fallen:?}");
        assert!(fallen.iter().flatten().any(|n| *n > 0), "{fallen:?}");
        assert!(fallen.contains(&Some(0)), "{fallen:?}");
    }

    fn hazard_params() -> upstream_sim::hazards::HazardParams {
        let table = include_str!("../../../regions/common/hazards.toml");
        upstream_sim::hazards::HazardParams::from_toml(table).unwrap()
    }

    /// [`avalanche_events`] with a law for the damages: days with much snow in 30 days.
    pub(crate) fn avalanche_works() -> upstream_sim::avalanche::events::Events {
        let (rule, law) = avalanche_law();
        let works = upstream_sim::avalanche::events::WorksParams {
            law: String::new(),
            limit: 0.8,
            quiet_days: 2,
        };
        avalanche_events().with_works(&rule, &works, &law).unwrap()
    }

    /// With their law the avalanches of the hazards come from the snow model in its months; the other hazards, the other months, the time before the
    /// first summer and the water stay.
    #[test]
    fn avalanches_that_damage_works_follow_their_law() {
        use upstream_sim::hazards::{HazardEvent, HazardKind};
        let hazards = hazard_params();
        let mut old = Game::new(package(4, 20.0, false), 1).unwrap();
        old.attach_hazards(hazards.clone(), &[]);
        let mut new = Game::new(package(4, 20.0, false), 1).unwrap();
        new.attach_hazards(hazards.clone(), &[]);
        new.avalanche_events = Some(avalanche_works());
        new.avalanches = Some(avalanches());
        let mut found = 0;
        for _ in 0..6 {
            let (a, b) = (old.advance_season().unwrap(), new.advance_season().unwrap());
            assert_eq!(a.daily_unit_outflow_m3s, b.daily_unit_outflow_m3s);
            let ready = b.avalanches.as_ref().unwrap().events.is_some();
            let of_law = |(date, e): &(Date, HazardEvent)| {
                e.kind == HazardKind::Avalanche
                    && ready
                    && ![5, 6, 7, 8, 9, 10].contains(&date.month)
            };
            let others = |r: &SeasonReport| -> Vec<_> {
                let all = r.hazards.iter();
                all.filter(|h| !of_law(h)).cloned().collect()
            };
            assert_eq!(others(&a), others(&b));
            assert!(b.hazards.is_sorted_by_key(|h| h.0));
            for (_, e) in b.hazards.iter().filter(|h| of_law(h)) {
                assert!(e.unit == 0 && e.magnitude >= 0.0);
                found += 1;
            }
        }
        assert!(found > 0);
        // A game that gets the model in the middle of a winter keeps the hazards of the rule for that winter, which knows no avalanche here.
        let mut kept = 0;
        for before in 0..5 {
            let [mut old, mut late] = [(); 2].map(|()| {
                let mut game = Game::new(package(4, 20.0, false), 1).unwrap();
                game.attach_hazards(hazards.clone(), &[]);
                game
            });
            for _ in 0..before {
                late.advance_season().unwrap();
                old.advance_season().unwrap();
            }
            late.avalanche_events = Some(avalanche_works());
            late.avalanches = Some(avalanches());
            let (a, b) = (
                old.advance_season().unwrap(),
                late.advance_season().unwrap(),
            );
            if b.avalanches.unwrap().events.is_none() {
                assert_eq!(a.hazards, b.hazards);
                kept += 1;
            }
        }
        assert!(kept > 0);
    }

    /// A save from before the model, loaded in a year of generated weather: the winter so far is not known any more, so the snow starts from the
    /// snow store of the units and nothing of the model is undefined.
    #[test]
    fn a_winter_without_its_weather_starts_from_the_snow_store() {
        let mut g = Game::new(package(4, 6.0, false), 1).unwrap();
        // To the first of March, with the snow of the winter on the units.
        for _ in 0..4 {
            g.advance_season().unwrap();
        }
        let start = g.current_date().unwrap();
        assert_eq!((start.month, start.day), (3, 1));
        // What `Package::restore` leaves of the days before the save.
        let known = (g.cursor - 2) * g.package.units() * crate::package::VARIABLES;
        g.package.forcing[..known].fill(f32::NAN);
        g.model.columns[0].snow = 250.0;
        g.avalanches = Some(avalanches());
        g.catch_up_avalanches(g.cursor);
        let model = g.avalanches().unwrap();
        assert!(model.last().is_some());
        for slope in &model.snow()[0] {
            assert!((slope.water_mm() - 250.0).abs() < 1e-9 && slope.layers().len() == 3);
        }
        let danger = g.advance_season().unwrap().avalanches.unwrap();
        // The season says that it began without its snow, and only this one.
        assert!(danger.short_history);
        // March and April have levels, May has none.
        assert!(danger.levels[..61].iter().all(|l| l[0] > 0) && danger.levels[61][0] == 0);
        for (levels, reasons) in danger.levels.iter().zip(&danger.reasons) {
            assert_eq!(reasons.len(), usize::from(levels[0] > 0));
        }
        let snow = g.avalanches().unwrap().snow()[0][0].water_mm();
        assert!(snow.is_finite());
        let next = g.advance_season().unwrap().avalanches.unwrap();
        assert!(!next.short_history);
    }

    #[test]
    fn first_turn_starts_in_spring_of_the_first_forcing_year() {
        let g = game(6, 3.0, true);
        assert_eq!(g.current_date(), Some(Date::new(2000, 3, 1)));
    }

    /// The factor of the regional water balance on the precipitation of every unit: 1 changes nothing, a
    /// factor of 1.2 gives the discharge of a fifth more rain.
    #[test]
    fn precipitation_factor_acts_like_more_rain() {
        let run = |precipitation: f64, factor: Option<f64>| -> Vec<f64> {
            let mut package = package(4, precipitation, true);
            package.precipitation_factor = factor.map(|f| vec![f; 3]);
            let mut g = Game::new(package, DEFAULT_WARMUP_YEARS).unwrap();
            let mut q = Vec::new();
            while let Some(r) = g.advance_season() {
                q.extend(r.daily_discharge_m3s);
            }
            q
        };
        let plain = run(3.0, None);
        assert_eq!(plain, run(3.0, Some(1.0)));
        let (more, wetter) = (run(3.0, Some(1.2)), run(3.6, None));
        assert!(more.iter().sum::<f64>() > 1.1 * plain.iter().sum::<f64>());
        for (a, b) in more.iter().zip(&wetter) {
            assert!((a - b).abs() < 1e-4 * b.max(1e-3), "{a} {b}");
        }
    }

    /// Height bands and the exponent of the local stores from the package reach the model: one band at the
    /// unit's own height changes nothing, real bands change the discharge and keep the water balance closed.
    #[test]
    fn height_bands_and_local_exponent_of_the_package_act_and_close_the_balance() {
        let run = |bands: Option<&str>, exponent: f64| {
            let mut package = package(4, 3.0, true);
            package.channel_routing_km2 = Some(1.0);
            package.local_store = true;
            package.local_store_exponent = exponent;
            package.height_bands =
                bands.map(|text| upstream_sim::land::parse_height_bands(text, 3).unwrap());
            let mut g = Game::new(package, DEFAULT_WARMUP_YEARS).unwrap();
            let mut q = Vec::new();
            while let Some(r) = g.advance_season() {
                assert!(r.balance_error_mm().abs() < 1e-6);
                q.extend(r.daily_discharge_m3s);
            }
            q
        };
        let head = "unit,share,temperature_k,precipitation\n";
        let flat = format!("{head}0,1,0,1\n1,1,0,1\n2,1,0,1\n");
        let steep = format!("{head}0,0.5,4,0.8\n0,0.5,-4,1.2\n1,0.5,3,1\n1,0.5,-3,1\n");
        let plain = run(None, 0.0);
        for (a, b) in plain.iter().zip(&run(Some(&flat), 0.0)) {
            assert!((a - b).abs() < 1e-9 * a.max(1.0), "{a} {b}");
        }
        assert_ne!(plain, run(Some(&steep), 0.0));
        assert_ne!(plain, run(None, 0.34));
    }

    /// With the frozen-ground routine off the season truth still carries a frozen fraction (the
    /// diagnostic index): high in winter, zero in summer, and the hydrology is unchanged.
    #[test]
    fn season_truth_carries_a_diagnostic_frozen_fraction() {
        let mut with = game(4, 0.3, true);
        let mut without = game(4, 0.3, true);
        without.model.frost_diagnostic = None;
        let (mut winter, mut summer) = (Vec::new(), Vec::new());
        while let Some(a) = with.advance_season() {
            let b = without.advance_season().unwrap();
            assert_eq!(a.daily_discharge_m3s, b.daily_discharge_m3s);
            let frozen = &with.last_truth().unwrap().frozen_fraction;
            assert_eq!(frozen.len(), 3);
            assert!(frozen.iter().all(|f| (0.0..=1.0).contains(f)));
            assert!(without.last_truth().unwrap().frozen_fraction.is_empty());
            match a.season {
                Season::Winter => winter.push(frozen[0]),
                Season::Summer => summer.push(frozen[0]),
                _ => {}
            }
        }
        assert!(winter.iter().any(|&f| f > 0.3), "winter {winter:?}");
        assert!(summer.iter().all(|&f| f == 0.0), "summer {summer:?}");
    }

    #[test]
    fn seasons_tile_the_series_without_gap_or_overlap() {
        let mut g = game(6, 3.0, true);
        let mut expected_start = g.current_date().unwrap();
        let mut seasons = Vec::new();
        while let Some(r) = g.advance_season() {
            assert_eq!(r.start, expected_start);
            assert_eq!(r.end.next_day(), r.start.next_season_start());
            assert_eq!(r.daily_discharge_m3s.len(), r.days);
            assert_eq!(r.daily_observed_m3s.len(), r.days);
            expected_start = r.start.next_season_start();
            seasons.push((r.season, r.year));
        }
        // 2000-03 to 2005-11 holds 23 full seasons; the last winter is incomplete.
        assert_eq!(seasons.len(), 23);
        assert_eq!(seasons[0], (Season::Spring, 2000));
        assert_eq!(seasons[22].0, Season::Autumn);
        assert!(g.advance_season().is_none());
    }

    #[test]
    fn observed_discharge_is_counted_and_scaled() {
        let mut g = game(6, 3.0, true);
        let spring = g.advance_season().unwrap();
        assert_eq!(spring.days, 92);
        assert_eq!(spring.observed_days, 92 - 3);
        let to_mm = 86_400.0 / (25.0 * 1000.0);
        assert!((spring.observed_complete_mm() - 92.0 * to_mm).abs() < 1e-9);
        assert!((spring.mean_observed_m3s() - 1.0).abs() < 1e-12);
        assert_eq!(
            spring
                .daily_observed_m3s
                .iter()
                .filter(|v| v.is_nan())
                .count(),
            3
        );
    }

    #[test]
    fn water_balance_closes_every_season_and_over_all_turns() {
        for aquifer in [true, false] {
            let mut g = game(6, 4.0, aquifer);
            let start = g.storage_mm();
            let (mut input, mut output) = (0.0, 0.0);
            while let Some(r) = g.advance_season() {
                assert!(
                    r.balance_error_mm().abs() < 1e-6,
                    "season balance error {} mm (aquifer {aquifer})",
                    r.balance_error_mm()
                );
                input += r.precipitation_mm;
                output += r.evapotranspiration_mm + r.discharge_mm;
            }
            let error = start + input - output - g.storage_mm();
            assert!(
                error.abs() < 1e-6,
                "balance error {error} (aquifer {aquifer})"
            );
            assert!(input > 0.0 && output > 0.0);
        }
    }

    /// Parameter zones (a country package): zones with the package's own parameters give the
    /// game without zones exactly; a zone with other parameters changes the discharge and keeps
    /// the water balance closed.
    #[test]
    fn zones_with_the_same_parameters_change_nothing_and_others_close_the_balance() {
        let base = package_with_karst(6, 4.0, true, true);
        let same = crate::package::Parameters {
            basin: base.params.clone(),
            aquifer: base.aquifer.clone(),
            karst: base.karst.clone(),
            velocity_reference_km2: None,
            channel_routing_km2: None,
            local_store: false,
            local_store_exponent: 0.0,
        };
        let zoned = |other: crate::package::Parameters| {
            let mut p = package_with_karst(6, 4.0, true, true);
            p.zones = Some(crate::package::Zones {
                names: vec!["a".into(), "b".into()],
                params: vec![same.clone(), other],
                hargreaves: vec![false, false],
                unit_zone: vec![0, 1, 0],
                aquifer_levels: vec![None, None],
                velocity_reference_km2: vec![None, None],
            });
            Game::new(p, DEFAULT_WARMUP_YEARS).unwrap()
        };
        let mut plain = Game::new(base, DEFAULT_WARMUP_YEARS).unwrap();
        let mut twin = zoned(same.clone());
        while let (Some(a), Some(b)) = (plain.advance_season(), twin.advance_season()) {
            assert_eq!(a.discharge_mm, b.discharge_mm);
        }
        let mut other = same.clone();
        other.basin.land.field_capacity *= 0.3;
        other.basin.velocity_ms *= 3.0;
        let mut g = zoned(other);
        let start = g.storage_mm();
        let (mut input, mut output) = (0.0, 0.0);
        while let Some(r) = g.advance_season() {
            assert!(r.balance_error_mm().abs() < 1e-6);
            input += r.precipitation_mm;
            output += r.evapotranspiration_mm + r.discharge_mm;
        }
        assert!((start + input - output - g.storage_mm()).abs() < 1e-6);
    }

    #[test]
    fn spinup_converges_and_leaves_a_stationary_state() {
        let g = game(6, 3.0, true);
        let s = g.spinup();
        assert!(s.converged, "no convergence: {s:?}");
        assert!(s.cycles >= 2 && s.cycles < MAX_SPINUP_CYCLES);
        assert!(s.storage_mm.is_finite());

        // Running the spin-up to a far tighter tolerance leaves the game start state
        // close to the default one: the remaining drift of a slowly converging store is a
        // few times the change over the last cycle.
        let tight = Game::with_spinup(package(6, 3.0, true), 1, 1e-12, 60).unwrap();
        let (a, b) = (g.active_storage_mm(), tight.active_storage_mm());
        assert!(
            (a - b).abs() / b.abs().max(1.0) < 5.0 * SPINUP_TOLERANCE,
            "default {a} mm, tight {b} mm"
        );
    }

    #[test]
    fn spinup_removes_the_transient_of_a_cold_start() {
        // Same forcing; compare the first season against a model that starts the game
        // straight away from the initial guess.
        let spun = game(6, 3.0, true).advance_season().unwrap();
        let mut cold = {
            let p = package(6, 3.0, true);
            let mut g = Game::new(p, 1).unwrap();
            // Reset to the initial guess and jump to the game start without spin-up.
            let initial = g.package.params.land.initial_state(0.5, 50.0);
            let aq = g.package.aquifer.clone().unwrap();
            g.model = Basin::new(g.package.reaches.clone(), g.package.params.clone(), initial)
                .with_aquifer(build_aquifer(
                    &g.package.reaches,
                    &g.package.geometry,
                    g.package.links.clone(),
                    &aq,
                ));
            g
        };
        let cold = cold.advance_season().unwrap();
        // The cold aquifer starts empty above its drain: it fills first, so the cold
        // start discharges less water than the spun-up state in the first season.
        assert!(
            cold.discharge_mm < spun.discharge_mm,
            "cold {} spun {}",
            cold.discharge_mm,
            spun.discharge_mm
        );
    }

    #[test]
    fn season_splitting_equals_one_continuous_run() {
        let mut g = game(6, 3.0, true);
        let mut reference = game(6, 3.0, true);
        let first_day = reference.cursor;
        let (mut split_q, mut split_et) = (0.0, 0.0);
        let mut days = 0;
        while let Some(r) = g.advance_season() {
            split_q += r.discharge_mm;
            split_et += r.evapotranspiration_mm;
            days += r.days;
        }
        let to_mm = 86_400.0 / (25.0 * 1000.0);
        let (mut q, mut et) = (0.0, 0.0);
        for day in first_day..first_day + days {
            let d = reference.step_day(day);
            q += d.outflow[2] * to_mm;
            et += d.evapotranspiration;
        }
        assert!((split_q - q).abs() < 1e-9 && (split_et - et).abs() < 1e-9);
        assert!((g.storage_mm() - reference.storage_mm()).abs() < 1e-9);
    }

    #[test]
    fn unit_outflows_are_season_means_and_the_outlet_matches_the_series() {
        let mut g = game(6, 3.0, true);
        let r = g.advance_season().unwrap();
        assert_eq!(r.unit_outflow_m3s.len(), 3);
        assert!((r.unit_outflow_m3s[2] - r.mean_discharge_m3s()).abs() < 1e-9);
        assert!(r.unit_outflow_m3s[2] >= r.unit_outflow_m3s[0]);
    }

    #[test]
    fn rejects_short_series() {
        // One year ends on 2000-12-31, before the end of the first spin-up cycle.
        assert!(Game::new(package(1, 3.0, true), DEFAULT_WARMUP_YEARS).is_err());
    }

    #[test]
    fn rivers_before_the_first_season_come_from_the_spun_up_state() {
        let g = game(6, 3.0, true);
        let flow = g.start_outflow_m3s();
        assert_eq!(flow.len(), 3);
        assert!(flow.iter().all(|q| q.is_finite() && *q >= 0.0));
        // The outlet receives the other two units, so it carries the most water.
        assert!(flow[2] > flow[0] && flow[2] > flow[1], "{flow:?}");
        assert!(g.start_spring_m3s().iter().all(|&q| q == 0.0), "no karst");
    }

    #[test]
    fn karst_springs_balance_and_report_per_unit_discharge() {
        let mut g =
            Game::new(package_with_karst(6, 4.0, true, true), DEFAULT_WARMUP_YEARS).unwrap();
        assert!(g.basin().karst.is_some());
        assert!(g.spinup().converged);
        let start = g.storage_mm();
        let (mut input, mut output) = (0.0, 0.0);
        let mut spring_mean = [0.0; 3];
        while let Some(r) = g.advance_season() {
            assert!(
                r.balance_error_mm().abs() < 1e-6,
                "{}",
                r.balance_error_mm()
            );
            input += r.precipitation_mm;
            output += r.evapotranspiration_mm + r.discharge_mm;
            for (m, s) in spring_mean.iter_mut().zip(&r.unit_spring_m3s) {
                assert!(*s >= 0.0 && s.is_finite());
                *m += s;
            }
            assert!(r.rain_mm >= 0.0 && r.snowfall_mm >= 0.0 && r.melt_mm >= 0.0);
            assert!(
                (r.rain_mm + r.snowfall_mm - r.precipitation_mm).abs() < 1e-6,
                "rain and snow make up the precipitation"
            );
        }
        assert!((start + input - output - g.storage_mm()).abs() < 1e-6);
        assert!(spring_mean[0] > 0.0 && spring_mean[1] > 0.0);
        assert_eq!(spring_mean[2], 0.0, "unit without karst has no spring");
        assert!(g.start_spring_m3s()[0] > 0.0);
    }

    /// The weather the map draws (`weather_map.rs`) is the weather the model got: one record per
    /// day, rain and snow of the units add up to the season's precipitation, nothing negative.
    #[test]
    fn season_weather_of_the_map_conserves_the_precipitation() {
        let mut g = game(3, 3.0, true);
        let area: Vec<f64> = g.package().reaches.iter().map(|r| r.area_km2).collect();
        for _ in 0..4 {
            let r = g.advance_season().unwrap();
            let w = &g.weather;
            assert_eq!(w.days(), r.days);
            assert_eq!(w.dates.first(), Some(&r.start));
            assert_eq!(w.dates.last(), Some(&r.end));
            let mut total = 0.0;
            for day in 0..w.days() {
                let b = w.basin_day(day, &area);
                total += b.rain_mm + b.snow_mm;
                for x in &w.units[day] {
                    assert!(x.rain_mm >= 0.0 && x.snow_mm >= 0.0 && x.wind_ms >= 0.0);
                    assert!((0.0..=1.0).contains(&x.cloud));
                }
                let hours = w.hour_rain(day);
                for (h, x) in hours.iter().zip(&w.units[day]) {
                    assert!((h.iter().sum::<f32>() - x.rain_mm).abs() < 1e-3);
                }
            }
            assert!(
                (total - r.precipitation_mm).abs() < 1e-3 * r.precipitation_mm.max(1.0),
                "map {total} mm, model {} mm",
                r.precipitation_mm
            );
            assert_eq!(w.wind_from().len(), r.days);
        }
    }

    #[test]
    fn season_spring_discharge_converts_depth_over_the_karst_area() {
        // One unit with all of its area karst: m3/s = mm * km2 * 1000 / 86400.
        let g = Game::new(package_with_karst(6, 4.0, true, true), 1).unwrap();
        let q = g.spring_m3s(&[2.0, 2.0, 2.0]);
        assert!((q[0] - 2.0 * 0.6 * 12.0 * 1000.0 / 86_400.0).abs() < 1e-12);
        assert!((q[1] - 2.0 * 0.3 * 8.0 * 1000.0 / 86_400.0).abs() < 1e-12);
        assert_eq!(q[2], 0.0);
        assert_eq!(g.spring_m3s(&[]), vec![0.0; 3]);
    }

    /// Needs the exported package (`export_package`, see the front-end README); run with
    /// `UPSTREAM_DATA=<package> cargo test --release -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs the exported game package"]
    fn real_package_spinup_and_first_seasons() {
        let dir = std::env::var("UPSTREAM_DATA").expect("set UPSTREAM_DATA to the package");
        let package = Package::load(std::path::Path::new(&dir)).unwrap();
        let mut g = Game::new(package, DEFAULT_WARMUP_YEARS).unwrap();
        let s = g.spinup();
        println!("spin-up: {s:?}, start {:?}", g.current_date());
        assert!(s.converged);
        for _ in 0..8 {
            let r = g.advance_season().unwrap();
            println!(
                "{:?} {}: P {:.0} (rain {:.0} snow {:.0} melt {:.0} recharge {:.0}) ET {:.0} Q sim {:.0} obs {:.0} mm, mean {:.1} / {:.1} m3/s, storage {:.0} -> {:.0}, balance {:.1e}",
                r.season,
                r.year,
                r.precipitation_mm,
                r.rain_mm,
                r.snowfall_mm,
                r.melt_mm,
                r.recharge_mm,
                r.evapotranspiration_mm,
                r.discharge_mm,
                r.observed_complete_mm(),
                r.mean_discharge_m3s(),
                r.mean_observed_m3s(),
                r.storage_start_mm,
                r.storage_end_mm,
                r.balance_error_mm()
            );
            assert!(r.balance_error_mm().abs() < 1e-6);
        }
    }

    /// Prints the simulated and observed runoff of every spring from the first season
    /// to 1965 for the first-season check of the front end.
    #[test]
    #[ignore = "needs the exported game package"]
    fn real_package_springs() {
        let dir = std::env::var("UPSTREAM_DATA").expect("set UPSTREAM_DATA to the package");
        let package = Package::load(std::path::Path::new(&dir)).unwrap();
        let mut g = Game::new(package, DEFAULT_WARMUP_YEARS).unwrap();
        while let Some(r) = g.advance_season() {
            if r.season == Season::Spring && r.year <= 1965 {
                println!(
                    "Spring {}: Q sim {:.0} mm ({:.1} m3/s), obs {:.0} mm ({:.1} m3/s), P {:.0}",
                    r.year,
                    r.discharge_mm,
                    r.mean_discharge_m3s(),
                    r.observed_complete_mm(),
                    r.mean_observed_m3s(),
                    r.precipitation_mm
                );
            }
            if r.year > 1965 {
                break;
            }
        }
    }
}
