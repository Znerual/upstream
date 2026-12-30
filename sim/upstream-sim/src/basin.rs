//! Distributed basin model: one land column per unit catchment, coupled by river routing.
//!
//! Every unit catchment from [`crate::terrain::unit_catchments`] runs the [`crate::land`]
//! column with its own forcing; its runoff enters the unit's reach in the
//! [`crate::river`] network. All units share one land parameter set and one flow
//! velocity (regionalisation per land-cover class and soil comes later).
//!
//! With an [`Aquifer`] attached, the land columns run without their conceptual lower
//! zone: percolation recharges the aquifer cell of the unit, and the aquifer's drain
//! outflow (baseflow, springs, seepage) enters the unit's river reach on the same day.
//!
//! With [`Karst`] attached as well, each unit splits its recharge by its karst share: the
//! karst part of everything leaving the soil (fast runoff, interflow and percolation, since
//! karst has hardly any surface runoff) passes the conduit and matrix stores of
//! [`crate::karst`] and leaves as spring discharge into the unit's reach; the non-karst
//! part runs off or recharges the aquifer as before.

use crate::border_diversion::BorderDiversion;
use crate::boundary::BoundaryInflows;
use crate::climate::DailyWeather;
use crate::floodplain::FloodplainParams;
use crate::glacier_layer::{GlacierLayer, GlacierYearEnd};
use crate::groundwater::{Aquifer, Cell, Link, SteadyState};
use crate::karst::{self, KarstParams, KarstState};
use crate::lakes;
use crate::land::{self, Forcing, Params, State};
use crate::landcover::{LandCover, tile::ExternalSnow};
use crate::managed_recharge::{RechargeFlows, RechargeLayer};
use crate::quality::boundary::BoundaryWater;
use crate::quality::coupling::{
    GroundwaterQuality, LakeInput, LakeReach, LakeReachDay, UnitGroundwater, UnitGroundwaterDay,
};
use crate::quality::lake_start::{self, MeanLoad};
use crate::quality::loads::Loads;
use crate::quality::river::{
    Outlet, ReachConcentration, ReachDay as QualityDay, ReachWater, ReachWeather, RiverQuality,
};
use crate::quality::supply::{NodeSeason, NodeSupplyDay, SourceWater, SupplySystem};
use crate::quickflow::QuickDay;
use crate::river::{Reach, RiverNetwork};
use crate::river::{ReachInput, RiverDay};
use crate::river_leakage::{LeakageParams, RiverLeakage};
use crate::sediment::{SedimentDay, SedimentLayer, UnitInput as SedimentInput};
use crate::snow::{SnowInput, SnowParams, Snowpack};
use crate::stormwater::DetentionBasin;
use crate::subdaily::{SubdailyLayer, UnitHours};
use crate::water_balance::UnitWater;
use crate::water_use::allocate::{self, Allocation, Law, Model, Node, Source, SourceKind};
use crate::water_use::river_call::{self, RiverCall, RiverGraph};
use crate::water_use::totals::{AllocationPlan, AllocationTotals};
use crate::water_use::works::{WorksDay, WorksSystem};
use crate::wetland::WetlandLayer;

/// One step of [`Basin::spin_up_observed`]: `day` of `days` of cycle `cycle` (1-based) done;
/// at the end of a cycle `change` is the relative change of the active storage against the
/// previous cycle (the spin-up stops when it falls to the tolerance); `None` at the end of a
/// cycle after which the aquifer heads were set to a steady state, which is not compared.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinUpStep {
    pub cycle: usize,
    pub day: usize,
    pub days: usize,
    pub change: Option<f64>,
}

/// Parameters of the basin model.

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BasinParams {
    pub land: Params,
    /// Mean flow velocity in the river reaches, m/s.
    pub velocity_ms: f64,
}

fn one() -> f64 {
    1.0
}

/// Uniform aquifer properties for a basin; per-cell values from hydrogeological maps
/// replace them later.
#[derive(Clone, Debug, PartialEq)]
pub struct AquiferParams {
    /// Hydraulic conductivity, m/s.
    pub conductivity_ms: f64,
    /// Specific yield, dimensionless.
    pub specific_yield: f64,
    /// Aquifer thickness below the river bed of each unit, m.
    pub thickness_m: f64,
    /// Time constant of drainage to the river, days: drain conductance = Sy * A / tau.
    pub drain_time_days: f64,
}

/// Geometry of one unit needed for its aquifer cell.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitGeometry {
    /// Mean land-surface elevation, m.
    pub mean_elevation_m: f64,
    /// Elevation of the unit's river outlet, m.
    pub outlet_elevation_m: f64,
}

/// Builds the aquifer of a basin: one cell per unit, draining at the unit outlet
/// elevation, initially filled to its drain level.
pub fn build_aquifer(
    reaches: &[Reach],
    geometry: &[UnitGeometry],
    links: Vec<Link>,
    p: &AquiferParams,
) -> Aquifer {
    let cells: Vec<Cell> = reaches
        .iter()
        .zip(geometry)
        .map(|(r, g)| {
            let area = r.area_km2 * 1e6;
            let drain = g.outlet_elevation_m.min(g.mean_elevation_m);
            Cell {
                area_m2: area,
                top_m: g.mean_elevation_m.max(drain + 0.1),
                bottom_m: drain - p.thickness_m,
                conductivity_ms: p.conductivity_ms,
                specific_yield: p.specific_yield,
                drain_m: drain,
                drain_conductance_m2s: p.specific_yield * area
                    / (p.drain_time_days.max(0.01) * 86_400.0),
            }
        })
        .collect();
    let head = cells.iter().map(|c| c.drain_m).collect();
    Aquifer::new(cells, links, head)
}

/// Karst systems of a basin: one per unit, weighted by the unit's karst share.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Karst {
    pub params: KarstParams,
    /// Karst share of every unit, 0 to 1.
    pub fraction: Vec<f64>,
    /// Store of every unit, mm over the unit's karst area.
    pub states: Vec<KarstState>,
    /// Parameters of every unit when the units carry different sets (a model assembled from
    /// catchments, [`crate::assembly`]); `None` uses `params` everywhere.
    pub unit_params: Option<Vec<KarstParams>>,
}

impl Karst {
    pub fn new(params: KarstParams, fraction: Vec<f64>) -> Self {
        let states = vec![KarstState::default(); fraction.len()];
        Self {
            params,
            fraction,
            states,
            unit_params: None,
        }
    }
}

/// Human water use: sources, demand nodes and the water law, allocated every day.
///
/// The caller (the game) sets the demands of the nodes and the capacities of the sources;
/// the basin updates the availability of hydrological sources each day: river reaches
/// from the previous day's outflow, reservoirs from their storage, springs from the day's
/// karst discharge, aquifer cells from drawable storage times `aquifer_daily_fraction`.
/// Transfers, desalination and reuse keep the availability the caller sets. Return flows
/// enter rivers and aquifers on the next day.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WaterSystem {
    pub sources: Vec<Source>,
    pub nodes: Vec<Node>,
    pub law: Law,
    /// Share of the drawable aquifer storage that wells can lift per day.
    pub aquifer_daily_fraction: f64,
    /// Under `Model::Seniority`, link the river sources along the reach graph so that
    /// senior downstream rights call on junior upstream users
    /// ([`crate::water_use::river_call`]); the `available_m3d` of a river source is then the
    /// natural flow (routed outflow plus yesterday's withdrawals at and above the reach).
    /// With `false`, or under another model, river sources are independent stocks fed by
    /// yesterday's outflow.
    pub river_aware: bool,
    pending_reach_m3: Vec<f64>,
    pending_cell_m3: Vec<f64>,
    last_outflow_m3d: Vec<f64>,
    /// Water actually taken from each reach yesterday, m3/day.
    last_withdrawn_m3d: Vec<f64>,
    /// Per node: the two well fields (town, farms) that share the node's aquifer cell
    /// ([`crate::water_use::shared_cell`]). Empty: one well field per cell.
    #[serde(default)]
    pub shared_wells: Vec<Option<(usize, usize)>>,
    /// House wells and springs of hamlets with a store of their own ([`crate::water_use::small_supply`]);
    /// `None`: their people draw on the works of the town (also in a save from before them).
    #[serde(default)]
    pub small: Option<crate::water_use::small_supply::SmallSupplies>,
    /// Industry and power stations with their own water ([`crate::water_use::works`]); `None`: not
    /// simulated (also in a save from before them).
    #[serde(default)]
    pub works: Option<WorksSystem>,
    /// Set for the members of an ensemble ([`WaterSystem::totals_only`]).
    #[serde(skip)]
    plan: Option<Box<AllocationPlan>>,
}

impl WaterSystem {
    pub fn new(sources: Vec<Source>, nodes: Vec<Node>, law: Law) -> Self {
        Self {
            sources,
            nodes,
            law,
            aquifer_daily_fraction: 0.01,
            river_aware: true,
            last_withdrawn_m3d: Vec::new(),
            pending_reach_m3: Vec::new(),
            pending_cell_m3: Vec::new(),
            last_outflow_m3d: Vec::new(),
            shared_wells: Vec::new(),
            small: None,
            works: None,
            plan: None,
        }
    }

    /// Allocates only the totals of every day from now on ([`BasinDay::allocation_totals`] in the
    /// place of [`BasinDay::allocation`]), for the members of an ensemble: the same water, less
    /// work ([`crate::water_use::totals`]). The sources (but for what they have available), the
    /// nodes and the law must not change any more. Stays with the full allocation where the law
    /// calls along the river.
    pub fn totals_only(&mut self) {
        let along_the_river = self.river_aware && self.law.model == Model::Seniority;
        self.plan = (!along_the_river)
            .then(|| AllocationPlan::new(&self.sources, &self.nodes, &self.law))
            .flatten()
            .map(Box::new);
    }

    /// Return flows decided but not yet delivered, m3.
    pub fn pending_m3(&self) -> f64 {
        self.pending_reach_m3.iter().sum::<f64>() + self.pending_cell_m3.iter().sum::<f64>()
    }
}

/// Snowpacks of a basin with a radiation-aware or energy-balance melt model
/// ([`crate::snow`]), one per unit, replacing the degree-day routine of the land columns
/// when daily weather is given to [`Basin::step_weather`].
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SnowLayer {
    pub params: SnowParams,
    pub packs: Vec<Snowpack>,
    /// Latitude and mean elevation of every unit, for radiation.
    pub latitude_deg: Vec<f64>,
    pub elevation_m: Vec<f64>,
    /// Albedo of the snow-free ground.
    pub ground_albedo: f64,
}

impl SnowLayer {
    pub fn new(params: SnowParams, latitude_deg: Vec<f64>, elevation_m: Vec<f64>) -> Self {
        let packs = vec![Snowpack::default(); latitude_deg.len()];
        Self {
            params,
            packs,
            latitude_deg,
            elevation_m,
            ground_albedo: 0.2,
        }
    }
}

/// Land parameters of unit `i` as the land phase uses them: the unit's set (`unit_land`, else
/// `base`), with the unit's compaction against the reference and the hourly rain shares `hours`
/// in its layered soil (a copy only when one of them applies).
pub(crate) fn unit_land_params<'a>(
    unit_land: Option<&'a [Params]>,
    base: &'a Params,
    compaction: &[f64],
    compaction_reference: f64,
    i: usize,
    hours: Option<[f64; 24]>,
) -> std::borrow::Cow<'a, Params> {
    let p = unit_land.map_or(base, |u| &u[i]);
    // A compacted unit runs its layered soil with the lower infiltration capacity (relative to
    // the compaction of the calibration period when a reference is set).
    let c = compaction.get(i).copied().unwrap_or(0.0);
    match &p.layers {
        Some(_) if c > 0.0 || compaction_reference > 0.0 || hours.is_some() => {
            let mut q = p.clone();
            if let Some(l) = q.layers.as_mut() {
                l.compaction = c;
                l.compaction_reference = compaction_reference;
                // A nested unit: the infiltration excess of the hourly rain.
                l.rain_hours = hours;
            }
            std::borrow::Cow::Owned(q)
        }
        _ => std::borrow::Cow::Borrowed(p),
    }
}

/// What the land-cover tiles of a day have in common: the phenology, and per class the factors of the
/// unit stepped last.
struct CoverMemo {
    phenology: f64,
    factors: Vec<land::Factors>,
}

/// Land column step with the snowpack of unit `i` instead of the degree-day routine.
/// The pack applies the land parameters' rain and snow corrections (undercatch) after its
/// rain/snow partition, as the land routine does; sublimation counts as
/// evapotranspiration (condensation as negative evapotranspiration).
#[allow(clippy::too_many_arguments)]
fn land_step_with_snow(
    p: &land::Params,
    layer: &mut SnowLayer,
    i: usize,
    state: &mut State,
    forcing: &Forcing,
    weather: &DailyWeather,
    day_of_year: u32,
    lower_zone: bool,
) -> land::Fluxes {
    let t = forcing.temperature;
    let mut input = SnowInput::from_weather(
        weather,
        layer.latitude_deg[i],
        day_of_year,
        layer.elevation_m[i],
        1.0,
        layer.ground_albedo,
    );
    input.precipitation_mm = forcing.precipitation.max(0.0);
    input.temperature_c = t;
    let sf = layer.packs[i].step(&layer.params, &input);
    let mut f = land::Fluxes {
        rain: sf.rain,
        snowfall: sf.snowfall,
        melt: sf.melt,
        ..Default::default()
    };
    state.snow = layer.packs[i].water();
    land::update_frost(p, state, t);
    land::soil_and_response(p, state, &mut f, sf.outflow, forcing.pet, lower_zone);
    f.evapotranspiration -= sf.vapour;
    f
}

/// Land step of unit `i` with land-cover tiles ([`crate::landcover`]). With a snow layer and
/// weather, the unit's snowpack is simulated once and shared by the tiles (its rain,
/// snowfall, melt and outflow enter every tile; sublimation counts as evapotranspiration of
/// the unit); the snow-free ground albedo of the layer follows the class mix. Afterwards the
/// unit's column is the share-weighted mean of the tiles.
#[allow(clippy::too_many_arguments)]
fn land_step_with_cover(
    cover: &mut LandCover,
    p: &land::Params,
    snow: Option<(&mut SnowLayer, &[DailyWeather])>,
    i: usize,
    state: &mut State,
    forcing: &Forcing,
    day_of_year: u32,
    lower_zone: bool,
    memo: &mut CoverMemo,
) -> land::Fluxes {
    cover.sync_to_column(i, state);
    let CoverMemo { phenology, factors } = memo;
    let flux = match snow {
        Some((layer, w)) => {
            layer.ground_albedo = cover.ground_albedo(i);
            let mut input = SnowInput::from_weather(
                &w[i],
                layer.latitude_deg[i],
                day_of_year,
                layer.elevation_m[i],
                1.0,
                layer.ground_albedo,
            );
            input.precipitation_mm = forcing.precipitation.max(0.0);
            input.temperature_c = forcing.temperature;
            let sf = layer.packs[i].step(&layer.params, &input);
            let mut f = cover.step_unit_with(
                factors,
                i,
                p,
                forcing,
                *phenology,
                lower_zone,
                Some(ExternalSnow {
                    rain: sf.rain,
                    snowfall: sf.snowfall,
                    melt: sf.melt,
                    outflow: sf.outflow,
                    water: layer.packs[i].water(),
                }),
            );
            f.evapotranspiration -= sf.vapour;
            f
        }
        None => cover.step_unit_with(factors, i, p, forcing, *phenology, lower_zone, None),
    };
    *state = cover.aggregate(i);
    flux
}

/// River water quality ([`crate::quality::river`]) run on the basin's daily water fluxes.
///
/// The caller sets the constituent loads entering every reach each day (`loads`, from
/// population, treatment and agriculture) and the temperature of local inflow
/// (`local_water_temp_c`, about the annual mean air temperature).
///
/// Optional parts (all in `crate::quality`): `lakes` gives a lake quality box to the water
/// body of a reach (`quality::coupling::LakeReach`; the river box of that reach then holds
/// only the reach's own water and passes its outflow through the lake), `groundwater` adds
/// aquifer and karst nitrate whose drained and spring mass enters the reach with the
/// unit's local load, and `supply` runs the drinking-water chain per demand node from the
/// water system's allocation.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct QualityLayer {
    pub river: RiverQuality,
    pub loads: Vec<Loads>,
    pub local_water_temp_c: Vec<f64>,
    /// Lake quality per reach with a water body (None: the reach box includes the water body).
    pub lakes: Vec<Option<LakeReach>>,
    pub groundwater: Option<GroundwaterQuality>,
    pub supply: Option<SupplySystem>,
    /// Transport of cholera down the river network (used only with `supply`).
    pub pathogen: PathogenTransport,
    /// Lowering of the equilibrium water temperature of each reach by the shade of riparian
    /// strips, K (empty: none; `crate::land_levers`).
    pub shade_k: Vec<f64>,
    /// Groundwater volumes and flows of the last day, per unit.
    pub gw_water: Vec<UnitGroundwater>,
    /// Nutrients of the boundary inflow of each reach (empty: clean water).
    #[serde(default)]
    pub boundary: Vec<Option<BoundaryWater>>,
    /// Factor on the nitrate of the groundwater (aquifer and karst) sources of each unit, 0..1
    /// (empty: 1). The groundwater protection zones cut the leaching of the zone around the
    /// public intakes; the unit's mixed cell sees the average cut, while an intake drawing the
    /// zone's water sees the zone concentration (`actions/zoning.rs`, `docs/modules/zoning.md`).
    #[serde(default)]
    pub intake_nitrate_factor: Vec<f64>,
}

/// Vibrio cholerae shed by infected people, carried down the river network.
///
/// The tracer is the faecal indicator of infected people: every day reach `r` receives
/// `domestic_fc_cfu[r]` (the domestic part of its faecal-coliform load after wastewater
/// treatment, set by the caller with the loads) times the infected share of the people of the
/// demand nodes whose wastewater goes to `r` (`Node::return_reach`). It is routed with the
/// faecal-coliform kinetics of the reaches ([`RiverQuality::route_tracer`], loss rate times
/// `decay_factor`) and gives the river and reservoir sources of the drinking-water chain
/// their infected indicator (`SourceWater::infected_fc_per_100ml`). Units: CFU (mass), CFU
/// per day (loads).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct PathogenTransport {
    pub domestic_fc_cfu: Vec<f64>,
    pub mass: Vec<f64>,
    pub decay_factor: f64,
}

impl QualityLayer {
    pub fn new(river: RiverQuality, loads: Vec<Loads>, local_water_temp_c: Vec<f64>) -> Self {
        let n = loads.len();
        Self {
            river,
            loads,
            local_water_temp_c,
            lakes: vec![None; n],
            groundwater: None,
            supply: None,
            pathogen: PathogenTransport {
                domestic_fc_cfu: vec![0.0; n],
                mass: vec![0.0; n],
                decay_factor: 1.0,
            },
            gw_water: vec![UnitGroundwater::default(); n],
            shade_k: Vec::new(),
            boundary: Vec::new(),
            intake_nitrate_factor: Vec::new(),
        }
    }
}

/// Spatial pattern of aquifer properties per unit, from a hydrogeological map: log10
/// hydraulic conductivity (m/s) and porosity (0 to 1). NaN for a unit the map does not cover
/// (abroad): such a unit takes its parameter set's calibrated values.
#[derive(Clone, Debug, PartialEq)]
pub struct AquiferPattern {
    pub log10_conductivity_ms: Vec<f64>,
    pub porosity: Vec<f64>,
    /// Published range (lowest, highest) of the specific yield of every unit's lithology: the
    /// area means of the class ranges of the region's table (`specific_yield_min`,
    /// `specific_yield_max`), NaN where the map does not cover the unit. A unit's specific yield
    /// is held within its range whatever parameter set it takes, so that the storage of its
    /// aquifer stays plausible for its own rock (`docs/modules/groundwater.md`, 1.2). `None`: no
    /// range (rasters, tables without the columns, older packages).
    pub specific_yield_range: Option<Vec<(f64, f64)>>,
}

/// The level of the map pattern at which a parameter set's calibrated aquifer values hold: the
/// area-weighted mean of the pattern over the catchment the set was calibrated on (log10 m/s and
/// porosity), and the range of the pattern the calibration saw there (`None`: no limit). A unit's
/// pattern value is held within that range: the calibration constrains the aquifer only for the
/// lithologies of its catchment, and the map's contrasts (four orders of magnitude between
/// crystalline rock and gravel) would otherwise carry a correction calibrated on one into the
/// other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatternLevel {
    pub log10_conductivity_ms: f64,
    pub porosity: f64,
    pub log10_range: Option<(f64, f64)>,
    pub porosity_range: Option<(f64, f64)>,
}

impl AquiferPattern {
    /// Area-weighted mean of the pattern over the units with `take(unit)` that the map covers;
    /// `None` when it covers none of them.
    pub fn level(&self, area_km2: &[f64], take: impl Fn(usize) -> bool) -> Option<PatternLevel> {
        let (mut a, mut k, mut n) = (0.0, 0.0, 0.0);
        for (i, &w) in area_km2.iter().enumerate() {
            let (lk, por) = (self.log10_conductivity_ms[i], self.porosity[i]);
            if take(i) && lk.is_finite() && por.is_finite() {
                a += w;
                k += lk * w;
                n += por * w;
            }
        }
        (a > 0.0).then(|| PatternLevel {
            log10_conductivity_ms: k / a,
            porosity: n / a,
            log10_range: None,
            porosity_range: None,
        })
    }

    /// Conductivity (m/s) and specific yield of unit `i` for the calibrated values of `p` at the
    /// pattern level `level`: conductivity scales geometrically (log10 offset), specific yield in
    /// proportion to porosity and within the range of the unit's lithology
    /// ([`Self::specific_yield_range`]). A unit outside the map, or without a level, takes `p`
    /// unchanged.
    fn unit_values(&self, i: usize, p: &AquiferParams, level: Option<PatternLevel>) -> (f64, f64) {
        let (lk, por) = (self.log10_conductivity_ms[i], self.porosity[i]);
        match level {
            Some(l) if lk.is_finite() && por.is_finite() => {
                let within = |v: f64, r: Option<(f64, f64)>| r.map_or(v, |(a, b)| v.clamp(a, b));
                let (lk, por) = (within(lk, l.log10_range), within(por, l.porosity_range));
                let sy = (p.specific_yield * por / l.porosity.max(1e-6)).clamp(0.001, 0.5);
                (
                    p.conductivity_ms * 10f64.powf(lk - l.log10_conductivity_ms),
                    self.unit_range(i).map_or(sy, |(a, b)| sy.clamp(a, b)),
                )
            }
            _ => (p.conductivity_ms, p.specific_yield),
        }
    }

    /// The specific-yield range of unit `i`, when the pattern has ranges and covers the unit.
    fn unit_range(&self, i: usize) -> Option<(f64, f64)> {
        self.specific_yield_range
            .as_ref()
            .and_then(|r| r.get(i).copied())
            .filter(|(a, b)| a.is_finite() && b.is_finite() && a <= b)
    }

    /// Area-weighted mean of the specific-yield ranges of the units with `take(unit)` that the map
    /// covers: the bounds of the calibrated specific yield of a set whose level is the mean over
    /// those units (a catchment calibration, a parameter zone). `None` without ranges or units.
    pub fn mean_specific_yield_range(
        &self,
        area_km2: &[f64],
        take: impl Fn(usize) -> bool,
    ) -> Option<(f64, f64)> {
        let (mut a, mut lo, mut hi) = (0.0, 0.0, 0.0);
        for (i, &w) in area_km2.iter().enumerate() {
            if let Some((l, h)) = self.unit_range(i).filter(|_| take(i)) {
                a += w;
                lo += l * w;
                hi += h * w;
            }
        }
        (a > 0.0).then(|| (lo / a, hi / a))
    }
}

/// Like [`build_aquifer`], but with per-unit properties: the map's spatial pattern is kept
/// and its area-weighted mean is moved to the calibrated basin value, so calibration
/// tunes one level while the map decides where the aquifer is more or less permeable.
/// Conductivity scales geometrically (log10 offset), specific yield proportionally to
/// porosity. Units outside the map take the calibrated values.
pub fn build_aquifer_spatial(
    reaches: &[Reach],
    geometry: &[UnitGeometry],
    links: Vec<Link>,
    p: &AquiferParams,
    pattern: &AquiferPattern,
) -> Aquifer {
    let area: Vec<f64> = reaches.iter().map(|r| r.area_km2).collect();
    let level = pattern.level(&area, |_| true);
    let mut aquifer = build_aquifer(reaches, geometry, links, p);
    for (i, cell) in aquifer.cells.iter_mut().enumerate() {
        (cell.conductivity_ms, cell.specific_yield) = pattern.unit_values(i, p, level);
        cell.drain_conductance_m2s =
            cell.specific_yield * cell.area_m2 / (p.drain_time_days.max(0.01) * 86_400.0);
    }
    aquifer
}

/// Like [`build_aquifer_spatial`] for a model whose units carry different parameter sets
/// (`docs/modules/country.md`): unit `i` takes `params[zone[i]]`, with the map's pattern moved to
/// the set's level. `levels[z]` is that level: for a donor, the pattern mean over its own
/// calibration catchment (so a donor's units do not change when other units take or leave the
/// set); `None` takes the area-weighted mean over the set's units in this model (a parameter
/// zone, calibrated on its units). With one set and no level it equals [`build_aquifer_spatial`]
/// (without a pattern, [`build_aquifer`]).
pub fn build_aquifer_zoned(
    reaches: &[Reach],
    geometry: &[UnitGeometry],
    links: Vec<Link>,
    params: &[AquiferParams],
    zone: &[usize],
    pattern: Option<&AquiferPattern>,
    levels: &[Option<PatternLevel>],
) -> Aquifer {
    assert_eq!(zone.len(), reaches.len(), "one zone per unit");
    let mut aquifer = build_aquifer(reaches, geometry, links, &params[0]);
    let area: Vec<f64> = reaches.iter().map(|r| r.area_km2).collect();
    let level: Vec<Option<PatternLevel>> = (0..params.len())
        .map(|z| {
            let given = levels.get(z).copied().flatten();
            pattern.and_then(|p| given.or_else(|| p.level(&area, |i| zone[i] == z)))
        })
        .collect();
    for (i, cell) in aquifer.cells.iter_mut().enumerate() {
        let (z, p) = (zone[i], &params[zone[i]]);
        cell.bottom_m = cell.drain_m - p.thickness_m;
        (cell.conductivity_ms, cell.specific_yield) = match pattern {
            Some(pattern) => pattern.unit_values(i, p, level[z]),
            None => (p.conductivity_ms, p.specific_yield),
        };
        cell.drain_conductance_m2s =
            cell.specific_yield * cell.area_m2 / (p.drain_time_days.max(0.01) * 86_400.0);
    }
    aquifer
}

/// Continuous frozen-ground index per unit, computed from the unit's air temperature and snow
/// water equivalent but never fed back: the hydrology is unchanged. It gives the game a frozen
/// fraction for catchments whose frozen-ground routine (`land::Params::frost`) is off.
/// See `docs/modules/soil-frost.md`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FrostDiagnostic {
    pub params: land::FrostParams,
    /// Index of every unit, degrees C days.
    pub index: Vec<f64>,
}

impl FrostDiagnostic {
    pub fn new(params: land::FrostParams, units: usize) -> Self {
        Self {
            params,
            index: vec![0.0; units],
        }
    }

    /// Advances unit `unit` by one day (air temperature `t` in degrees C, snow water
    /// equivalent `swe_mm`); returns the index and the frozen fraction.
    pub fn advance(&mut self, unit: usize, t: f64, swe_mm: f64) -> (f64, f64) {
        let index = self.params.advance(self.index[unit], t, swe_mm);
        self.index[unit] = index;
        (index, self.params.frozen_fraction(index))
    }
}

/// Storage error (mm over the aquifer) at which the steady state of the spin-up's aquifer heads
/// is accepted ([`crate::groundwater::Aquifer::steady_state`]), and the cap on its pseudo-time
/// steps. 0.5 mm is two orders of magnitude below what the spin-up criterion of the game (1 % of
/// an active storage of several hundred mm) resolves; the country aquifer with its very
/// permeable map cells reaches 0.2 to 2 mm before its kinks make the steps oscillate.
pub const STEADY_TOLERANCE_MM: f64 = 0.5;
pub const STEADY_MAX_STEPS: usize = 400;

/// Outcome of [`Basin::spin_up`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpinUp {
    /// Cycles run.
    pub cycles: usize,
    /// Whether the tolerance was reached within the cycle cap.
    pub converged: bool,
    /// Change of the active storage over the last compared cycle, mm.
    pub last_change_mm: f64,
    /// Times the aquifer heads were set to a steady state, and the last solve (`None` without an
    /// aquifer).
    pub steady_starts: usize,
    pub steady: Option<SteadyState>,
    /// Aquifer water below the reference heads, mm over the basin: excluded from the active
    /// storage (see [`Basin::spin_up`]).
    pub reference_storage_mm: f64,
}

/// What [`Basin::begin_day`] prepares for the rest of the day.
#[derive(Clone, Debug, Default)]
pub struct DayStart {
    /// Set on the day the glacier year end ran.
    pub glacier_year_end: Option<GlacierYearEnd>,
    /// Hourly shares of the day's rain of every unit (`None`: no hourly step or no rain).
    pub shapes: Vec<Option<[f64; 24]>>,
    /// Whether the hours of the nested units are drawn on the land engine (the shapes are then
    /// filled by the land phase).
    pub engine_hours: bool,
    /// Water the glacier year end added to the stores of every unit, m3 (the ledger of the units;
    /// empty on other days and without it).
    pub added_m3: Vec<f64>,
    /// The glaciers' day from the land engine ([`crate::glacier_batch`]): fluxes and snow water of
    /// every unit (`None` for units without ice); `None` steps them on the CPU.
    pub glacier: Option<Vec<Option<(crate::glacier::GlacierFluxes, f64)>>>,
}

/// Result of one day for the whole basin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BasinDay {
    /// Mean outflow of every reach, m3/s.
    pub outflow: Vec<f64>,
    /// Area-weighted basin means, mm.
    pub precipitation: f64,
    pub evapotranspiration: f64,
    pub runoff: f64,
    pub snow: f64,
    /// Frozen share of the ground of every unit, 0 to 1 (empty unless the frozen-ground
    /// routine is on, `land::Params::frost`); for views and reports.
    pub frozen_fraction: Vec<f64>,
    /// Frost index (CFGI) of every unit, degrees C days; filled with `frozen_fraction`.
    pub frost_index: Vec<f64>,
    /// Karst spring discharge of every unit, mm over its karst area (empty without karst).
    pub spring_mm: Vec<f64>,
    /// Aquifer inputs and outputs of every unit on this day (empty without an aquifer), for
    /// the MODFLOW coupling (`crate::modflow`): recharge into the unit's cell, mm over the
    /// unit; requested pumping, m3/s; water drained to the river, m3.
    pub aquifer_recharge_mm: Vec<f64>,
    pub aquifer_pumping_m3s: Vec<f64>,
    pub aquifer_drain_m3: Vec<f64>,
    /// Area-weighted basin means of rain, snowfall (after correction), melt and
    /// groundwater recharge (percolation), mm.
    pub rain: f64,
    pub snowfall: f64,
    pub melt: f64,
    pub recharge: f64,
    /// Allocation of the day when a water system is attached.
    pub allocation: Option<Allocation>,
    /// Its totals in the place of `allocation` after [`WaterSystem::totals_only`].
    pub allocation_totals: Option<AllocationTotals>,
    /// Calls of senior downstream rights that curtailed junior upstream river sources today
    /// (empty unless the law is `Model::Seniority` and the water system is river-aware).
    pub river_calls: Vec<RiverCall>,
    /// Water actually taken from rivers, reservoirs, springs and aquifers, m3.
    pub withdrawn_m3: f64,
    /// Water allocated from those sources but not physically available, m3.
    pub supply_deficit_m3: f64,
    /// Return flows delivered today (decided yesterday), m3.
    pub returned_m3: f64,
    /// Return flows decided today, delivered tomorrow, m3 (counted in the basin storage
    /// until then).
    pub returns_decided_m3: f64,
    /// Water supplied from outside the hydrological system (desalination, transfers
    /// from outside the basin), m3.
    pub external_m3: f64,
    /// Precipitation on and evaporation from lakes and reservoirs, m3.
    pub waterbody_precipitation_m3: f64,
    pub waterbody_evaporation_m3: f64,
    /// Basin-mean precipitation on and evaporation from wetlands, mm (also included in
    /// `precipitation` and `evapotranspiration`), and wetland storage at the end of the day,
    /// mm over the basin (zero without wetlands).
    pub wetland_precipitation: f64,
    pub wetland_evaporation: f64,
    pub wetland_storage: f64,
    /// River quality balances per reach (empty without a quality layer).
    pub quality: Vec<QualityDay>,
    /// Glacier terms (zero without a glacier layer): area-weighted basin means in mm over the
    /// whole basin. `glacier_melt` is ice melt, `glacier_snow_melt` melt of snow on glaciers,
    /// `glacier_runoff` all water leaving glaciers (snow melt, rain, ice melt).
    pub glacier_melt: f64,
    pub glacier_snow_melt: f64,
    pub glacier_runoff: f64,
    /// Glacier ice volume (km3 of ice) and area (km2) at the end of the day.
    pub ice_volume_km3: f64,
    pub glacier_area_km2: f64,
    /// Set on the day the year-end update ran (before that day's step).
    pub glacier_year_end: Option<GlacierYearEnd>,
    /// Water that entered through boundary inflows today, m3 ([`crate::boundary`]).
    pub boundary_inflow_m3: f64,
    /// Lake quality balances per reach (None for reaches without a lake quality box).
    pub lakes: Vec<Option<LakeReachDay>>,
    /// Groundwater quality of every unit (empty without a groundwater quality layer).
    pub groundwater: Vec<UnitGroundwaterDay>,
    /// Groundwater volumes and flows of the day per unit, m3 (for spin-up of the quality).
    pub gw_water: Vec<UnitGroundwater>,
    /// Drinking-water chain per demand node (empty without a supply system).
    pub supply: Vec<NodeSupplyDay>,
    /// Runoff entering every unit's reach (land runoff, springs and aquifer drain), mm over
    /// the unit; the runoff that drives diffuse loads.
    pub unit_runoff_mm: Vec<f64>,
    /// Erosion, delivery and suspended sediment of the day (without a sediment layer: `None`).
    pub sediment: Option<SedimentDay>,
    /// Water the managed-recharge works of every unit took from its reach (empty without them),
    /// m3; it enters the aquifer the next day.
    pub managed_recharge: Vec<RechargeFlows>,
    /// River water that entered every aquifer cell today (taken from its reach yesterday), mm
    /// over the unit; included in `aquifer_recharge_mm` (empty without river leakage).
    pub aquifer_leak_mm: Vec<f64>,
    /// River water taken today by the cells below the rivers, m3 (it enters them tomorrow).
    pub river_leak_m3: f64,
    /// Hours of the nested units (`None` for the others; empty without the sub-daily layer).
    pub subdaily: Vec<Option<UnitHours>>,
    /// Quick-flow components of every unit (empty without the quick-flow paths of the hourly step).
    pub quick: Vec<QuickDay>,
    /// Water ledger of every unit ([`crate::water_balance`]); empty unless
    /// [`Basin::record_units`] is set.
    pub units: Vec<UnitWater>,
}

/// Basin state.
#[derive(Clone, Debug)]
pub struct Basin {
    pub params: BasinParams,
    /// Land parameters of every unit when the units carry different sets: a model assembled
    /// from catchments with their own calibrated or regionalised parameters
    /// ([`crate::assembly`], `docs/modules/country.md`). `None` uses `params.land` for every
    /// unit. The frozen-ground switch (`params.land.frost`) and the snow and land-cover layers'
    /// own parameters stay basin-wide.
    pub unit_land: Option<Vec<Params>>,
    pub columns: Vec<State>,
    pub river: RiverNetwork,
    pub aquifer: Option<Aquifer>,
    pub karst: Option<Karst>,
    pub water: Option<WaterSystem>,
    pub snow: Option<SnowLayer>,
    pub glaciers: Option<GlacierLayer>,
    pub quality: Option<QualityLayer>,
    /// Land-cover tiles per unit (see [`crate::landcover`]); `None` keeps one land column per unit.
    pub landcover: Option<LandCover>,
    /// Wetland stores per unit (see [`crate::wetland`]); `None` leaves the land and river
    /// computations untouched.
    pub wetlands: Option<WetlandLayer>,
    /// Inflows from outside the modelled network ([`crate::boundary`]).
    pub boundary: Option<BoundaryInflows>,
    /// Frost index computed beside the hydrology for display (see [`FrostDiagnostic`]); only
    /// used while `params.land.frost` is `None`.
    pub frost_diagnostic: Option<FrostDiagnostic>,
    /// Open-water evaporation coefficient on reference evapotranspiration for lakes and
    /// reservoirs ([`lakes::open_water_evaporation_mm`]).
    pub open_water_kc: f64,
    /// Day of year used by reservoir rule curves; advanced by [`Basin::step`].
    pub day_of_year: u32,
    /// Compacted share of the soil surface of every unit, 0 to 1 (a land-use lever of the game;
    /// see [`Basin::set_compaction`]). Empty: no compaction anywhere. Acts only on the layered
    /// soil ([`crate::soil`]), whose infiltration capacity it lowers.
    pub compaction: Vec<f64>,
    /// Compacted share that the calibrated infiltration capacity refers to (the compaction of
    /// the calibration period, `SoilLayers::compaction_reference`); 0 reads `compaction` as
    /// absolute.
    pub compaction_reference: f64,
    /// Storm-water basins of the towns of every unit ([`crate::stormwater`]); empty: none.
    pub storm_basins: Vec<Option<DetentionBasin>>,
    /// Share of the land of every unit drained by field drains (tiles), 0..1; empty: none. The
    /// drains take `drain_capture` of the percolation of that land to the river on the same day
    /// ([`crate::land_levers::drain_flow_mm`]).
    pub drainage: Vec<f64>,
    pub drain_capture: f64,
    /// Soil erosion and sediment ([`crate::sediment`]); `None` leaves everything else unchanged.
    /// With it, reservoirs fill with the settled sediment instead of their fixed rate.
    pub sediment: Option<SedimentLayer>,
    /// Managed aquifer recharge ([`crate::managed_recharge`]): river water and treated effluent
    /// taken at the reaches and put into the aquifer cells; `None`: none.
    pub managed_recharge: Option<RechargeLayer>,
    /// Water a neighbour keeps at border reaches ([`crate::border_diversion`]).
    pub border_diversion: Option<BorderDiversion>,
    /// River leakage into the aquifer cells below their rivers ([`crate::river_leakage`]);
    /// `None`: rivers only receive the drains.
    pub river_leakage: Option<RiverLeakage>,
    /// Share of glacier runoff that recharges the aquifer cell of its unit instead of entering
    /// the reach directly, 0..1 ([`crate::exchanges`]; 0: the whole runoff enters the reach).
    pub glacier_aquifer_share: f64,
    /// Share of karst spring discharge that recharges the aquifer cell of its unit instead of
    /// entering the reach, 0..1 ([`crate::exchanges`]; 0: the whole spring enters the reach).
    pub karst_spring_aquifer_share: f64,
    /// Hydraulic conductivity of the wetland bottom, m/s (0: wetland-groundwater exchange off).
    pub wetland_bottom_conductivity_ms: f64,
    /// Thickness of the wetland bottom layer, m.
    pub wetland_bottom_thickness_m: f64,
    /// Hourly step nested in the daily model for some units ([`crate::subdaily`]); `None` (and
    /// units not nested) run the daily model unchanged.
    pub subdaily: Option<SubdailyLayer>,
    /// Engine that runs the land phase of the day ([`crate::land_batch`], the GPU); `None` runs
    /// it on the CPU.
    pub land_engine: Option<crate::land_batch::LandHandle>,
    /// Whether every day returns the water ledger of the units ([`BasinDay::units`]). Changes no
    /// result.
    pub record_units: bool,
    /// Land share of every unit (1 minus the reference area of its water body); land
    /// fluxes and stores count only on this share, so rain on a lake is not counted twice.
    land_fraction: Vec<f64>,
    total_area_km2: f64,
}

impl Basin {
    /// For the members of an ensemble, whose days only enter season values: leaves out the hours
    /// of the flash floods and, without a quality chain (which needs the deliveries), the record of
    /// every claim ([`WaterSystem::totals_only`]). The water and every total stay the same; sources,
    /// nodes and the law must not change any more.
    pub fn only_totals(&mut self) {
        if let Some(sd) = self.subdaily.as_mut() {
            sd.record_hours = false;
        }
        if self.quality.is_none()
            && let Some(water) = self.water.as_mut()
        {
            water.totals_only();
        }
    }

    pub fn new(reaches: Vec<Reach>, params: BasinParams, initial: State) -> Self {
        let n_units = reaches.len();
        let total_area_km2 = reaches.iter().map(|r| r.area_km2).sum();
        let columns = vec![initial; reaches.len()];
        Self {
            params,
            unit_land: None,
            columns,
            river: RiverNetwork::new(reaches),
            aquifer: None,
            karst: None,
            water: None,
            snow: None,
            glaciers: None,
            quality: None,
            landcover: None,
            wetlands: None,
            boundary: None,
            frost_diagnostic: None,
            open_water_kc: 1.05,
            day_of_year: 1,
            compaction: Vec::new(),
            compaction_reference: 0.0,
            storm_basins: Vec::new(),
            drainage: Vec::new(),
            drain_capture: 0.0,
            sediment: None,
            managed_recharge: None,
            border_diversion: None,
            river_leakage: None,
            glacier_aquifer_share: 0.0,
            karst_spring_aquifer_share: 0.0,
            wetland_bottom_conductivity_ms: 0.0,
            wetland_bottom_thickness_m: 1.0,
            subdaily: None,
            land_engine: None,
            record_units: false,
            land_fraction: vec![1.0; n_units],
            total_area_km2,
        }
    }

    /// Sets the compacted share of a unit's soil surface (0 to 1): machinery traffic, grazing or
    /// sealing crusts lower the infiltration capacity of the layered soil by up to
    /// `compaction_decades` orders of magnitude at full compaction ([`crate::soil`]), so the
    /// same storm sheds more fast runoff. Has no effect on the single-store soil. Returns the
    /// share in force before.
    pub fn set_compaction(&mut self, unit: usize, share: f64) -> f64 {
        if self.compaction.len() != self.columns.len() {
            self.compaction = vec![0.0; self.columns.len()];
        }
        std::mem::replace(&mut self.compaction[unit], share.clamp(0.0, 1.0))
    }

    /// Compacted share of a unit's soil surface, 0 to 1.
    pub fn compaction(&self, unit: usize) -> f64 {
        self.compaction.get(unit).copied().unwrap_or(0.0)
    }

    /// Whether the units run the layered soil (the only soil that responds to compaction).
    pub fn has_layered_soil(&self, unit: usize) -> bool {
        self.unit_land
            .as_ref()
            .map_or(&self.params.land, |u| &u[unit])
            .layers
            .is_some()
    }

    /// Sets the connected floodplain or retention polder of the reach of `unit`
    /// ([`crate::floodplain`]); `None` removes it. Water is conserved: a smaller or removed
    /// store hands its water back to the reach.
    pub fn set_floodplain(&mut self, unit: usize, params: Option<FloodplainParams>) {
        self.river.set_floodplain(unit, params);
    }

    /// Sets the controlled retention polder of the reach of `unit` (a second store with a
    /// higher threshold, stepped after the floodplain); `None` removes it.
    pub fn set_polder(&mut self, unit: usize, params: Option<FloodplainParams>) {
        self.river.set_polder(unit, params);
    }

    /// Sets the storm-water basin of the towns of `unit` (`capacity_m3`, floor area for
    /// infiltration, emptying time constant in days, floor infiltration in mm/day); a capacity of
    /// 0 removes it. A smaller or removed basin hands its water to the unit's reach.
    pub fn set_storm_basin(
        &mut self,
        unit: usize,
        capacity_m3: f64,
        floor_m2: f64,
        release_days: f64,
        seepage_mm_day: f64,
    ) {
        if self.storm_basins.len() != self.columns.len() {
            self.storm_basins = vec![None; self.columns.len()];
        }
        let excess = match (capacity_m3 > 0.0, self.storm_basins[unit].as_mut()) {
            (true, Some(b)) => {
                b.release_days = release_days.max(0.1);
                b.seepage_mm_day = seepage_mm_day.max(0.0);
                b.resize(capacity_m3, floor_m2)
            }
            (true, None) => {
                self.storm_basins[unit] = Some(DetentionBasin::new(
                    capacity_m3,
                    floor_m2,
                    release_days,
                    seepage_mm_day,
                ));
                0.0
            }
            (false, _) => self.storm_basins[unit].take().map_or(0.0, |b| b.storage_m3),
        };
        self.river.storage[unit] += excess;
    }

    /// Share of the impervious surface of `unit` that drains to soakaways (storm-water lever;
    /// needs the land-cover layer, which holds the impervious shares). Returns the share before,
    /// or `None` without the layer.
    pub fn set_disconnected(&mut self, unit: usize, share: f64) -> Option<f64> {
        self.landcover
            .as_mut()
            .map(|c| c.set_disconnected(unit, share))
    }

    /// Computes the frost index beside the hydrology (see [`FrostDiagnostic`]); the results of
    /// the simulation do not change. Has no effect while the frozen-ground routine is on.
    pub fn with_frost_diagnostic(mut self, params: land::FrostParams) -> Self {
        self.frost_diagnostic = Some(FrostDiagnostic::new(params, self.columns.len()));
        self
    }

    /// Attaches an aquifer with one cell per unit (same order as the reaches).
    pub fn with_aquifer(mut self, aquifer: Aquifer) -> Self {
        assert_eq!(
            aquifer.cells.len(),
            self.columns.len(),
            "one aquifer cell per unit"
        );
        self.aquifer = Some(aquifer);
        self
    }

    /// Lets the rivers lose water to the aquifer cells whose heads lie below them
    /// ([`crate::river_leakage`]). The riverbed conductance follows the mean flow of every reach,
    /// set by [`Basin::spin_up`] (no leakage before a spin-up) or by
    /// [`Basin::set_river_leakage_flow`]. Requires an aquifer.
    pub fn with_river_leakage(mut self, params: LeakageParams) -> Self {
        assert!(self.aquifer.is_some(), "river leakage needs an aquifer");
        self.river_leakage = Some(RiverLeakage::new(params, self.columns.len()));
        self
    }

    /// Sets the riverbed conductance of every cell from the mean flow of its reach, m3/s.
    pub fn set_river_leakage_flow(&mut self, mean_m3s: &[f64]) {
        if let (Some(l), Some(a)) = (self.river_leakage.as_ref(), self.aquifer.as_mut()) {
            let length: Vec<f64> = self.river.reaches.iter().map(|r| r.length_km).collect();
            l.set_conductance(a, &length, mean_m3s);
            // Lakes and reservoirs do not leak (their beds are sealed; `RiverLeakage::request`).
            for (c, body) in a
                .river_conductance_m2s
                .iter_mut()
                .zip(&self.river.waterbodies)
            {
                if body.is_some() {
                    *c = 0.0;
                }
            }
        }
    }

    /// Attaches karst systems; requires an aquifer for the non-karst share of recharge.
    pub fn with_karst(mut self, karst: Karst) -> Self {
        assert!(
            self.aquifer.is_some(),
            "karst needs an aquifer for the non-karst recharge"
        );
        assert_eq!(
            karst.fraction.len(),
            self.columns.len(),
            "one karst share per unit"
        );
        self.karst = Some(karst);
        self
    }

    /// Attaches a water system (demands, sources, law).
    pub fn with_water(mut self, water: WaterSystem) -> Self {
        self.water = Some(water);
        self
    }

    /// Attaches boundary inflows (water entering from outside the network, see
    /// [`crate::boundary`]); the water is part of the balance as `BasinDay::boundary_inflow_m3`.
    pub fn with_boundary(mut self, boundary: BoundaryInflows) -> Self {
        assert!(
            boundary
                .inflows
                .iter()
                .all(|b| b.reach < self.columns.len()),
            "boundary inflow on a reach that does not exist"
        );
        self.boundary = Some(boundary);
        self
    }

    /// Places a lake or reservoir at the outlet of `reach` and takes its reference area out
    /// of the unit's land. Water stored on the flooded land moves into the reach. The water
    /// body's own storage enters the basin as an initial condition: a reservoir built during
    /// a game should start empty and fill from its inflow (returns the water added, m3).
    pub fn set_waterbody(&mut self, reach: usize, mut body: lakes::Waterbody) -> f64 {
        // With a sediment layer the deposits come from the catchment, not from a fixed rate.
        if let (Some(_), lakes::Waterbody::Reservoir(r)) = (&self.sediment, &mut body) {
            r.params.sedimentation_per_year = 0.0;
        }
        let added = body.storage_m3();
        let area_m2 = self.river.reaches[reach].area_km2 * 1e6;
        let new_fraction = (1.0 - body.reference_area_m2() / area_m2).clamp(0.05, 1.0);
        let old_fraction = self.land_fraction[reach];
        if new_fraction < old_fraction {
            // The land water of the flooded share goes into the reach: as `storage_mm` counts it,
            // only on the share of the unit that is neither glacier nor wetland.
            let open = self.glaciers.as_ref().map_or(1.0, |g| 1.0 - g.share[reach]);
            let dry = self.wetlands.as_ref().map_or(1.0, |w| 1.0 - w.share[reach]);
            let flooded_mm =
                self.columns[reach].total() * (old_fraction - new_fraction) * open * dry;
            self.river.storage[reach] += flooded_mm * self.river.reaches[reach].area_km2 * 1000.0;
        } else {
            scale_state(&mut self.columns[reach], old_fraction / new_fraction);
        }
        self.land_fraction[reach] = new_fraction;
        self.river.set_waterbody(reach, body);
        added
    }

    /// Attaches the sediment layer ([`crate::sediment`]): reservoirs already in place stop their
    /// fixed sedimentation rate and fill with the sediment that settles in them.
    pub fn with_sediment(mut self, layer: SedimentLayer) -> Self {
        self.set_sediment(layer);
        self
    }

    /// [`Basin::with_sediment`] on a basin in place.
    pub fn set_sediment(&mut self, layer: SedimentLayer) {
        assert_eq!(
            layer.units.len(),
            self.columns.len(),
            "one row of factors per unit"
        );
        for body in self.river.waterbodies.iter_mut().flatten() {
            if let lakes::Waterbody::Reservoir(r) = body {
                r.params.sedimentation_per_year = 0.0;
            }
        }
        self.sediment = Some(layer);
    }

    /// Share of the cropland of `unit` under the soil-care programme (cover crops lower its
    /// cover factor, [`crate::sediment`]); no effect without a sediment layer.
    pub fn set_soil_care(&mut self, unit: usize, share: f64) {
        if let Some(s) = self.sediment.as_mut()
            && let Some(x) = s.soil_care.get_mut(unit)
        {
            *x = share.clamp(0.0, 1.0);
        }
    }

    /// Removes the water body at `reach`: its water is released into the reach and the land
    /// share returns to 1 (land stores are spread over the larger area).
    pub fn remove_waterbody(&mut self, reach: usize) {
        let water = self.river.remove_waterbody(reach);
        self.river.storage[reach] += water;
        scale_state(&mut self.columns[reach], self.land_fraction[reach]);
        self.land_fraction[reach] = 1.0;
    }

    /// Attaches the wetland layer. Where a land-cover layer is attached and the wetland
    /// parameters name a land-cover group, that group's tiles are taken over by the wetland
    /// store (their share is spread over the other classes with conservation of water), so
    /// the wetland area is not simulated twice.
    pub fn with_wetlands(mut self, layer: WetlandLayer) -> Self {
        assert_eq!(
            layer.share.len(),
            self.columns.len(),
            "one wetland share per unit"
        );
        if let Some(lc) = self.landcover.as_mut()
            && !layer.params.landcover_group.is_empty()
        {
            for i in 0..self.columns.len() {
                lc.sync_to_column(i, &self.columns[i]);
                let group = layer.params.landcover_group.as_str();
                let shares: Vec<f64> = lc
                    .classes()
                    .iter()
                    .zip(lc.shares(i))
                    .map(|(c, s)| if c.group == group { 0.0 } else { *s })
                    .collect();
                if shares.iter().sum::<f64>() > 0.0 {
                    let released = lc.change_shares(i, &shares);
                    self.columns[i] = lc.aggregate(i);
                    self.river.storage[i] +=
                        released * self.land_fraction[i] * self.river.reaches[i].area_km2 * 1000.0;
                }
            }
        }
        self.wetlands = Some(layer);
        self
    }

    /// Wetland share of a unit (0 without a wetland layer).
    pub fn wetland_share(&self, unit: usize) -> f64 {
        self.wetlands.as_ref().map_or(0.0, |w| w.share[unit])
    }

    /// Changes the wetland share of a unit (draining or restoring; game action) with
    /// conservation of water. Draining releases the water of the lost wetland area into the
    /// unit's reach and gives the land back its area (its stores are diluted over it, the
    /// reclaimed soil starts empty); restoring floods land, whose water enters the reach,
    /// and the new wetland area starts empty (the stored depth is spread over the larger
    /// area). Returns the water released into the reach, m3.
    pub fn set_wetland_share(&mut self, unit: usize, new_share: f64) -> f64 {
        let layer = self.wetlands.as_mut().expect("no wetland layer attached");
        let old = layer.share[unit];
        let new = new_share.clamp(0.0, 0.95);
        let area_km2 = self.river.reaches[unit].area_km2;
        let land =
            self.land_fraction[unit] * self.glaciers.as_ref().map_or(1.0, |g| 1.0 - g.share[unit]);
        let mut to_reach_mm = 0.0;
        if new < old {
            // The water of the wetland area given up leaves; the depth over the rest stays.
            // The returned land area starts dry, so the land stores are diluted over it.
            to_reach_mm += layer.stores[unit].depth_mm * (old - new);
            if new <= 0.0 {
                layer.stores[unit].depth_mm = 0.0;
            }
            scale_state(&mut self.columns[unit], (1.0 - old) / (1.0 - new));
        } else if new > old {
            // Flooded land: its water enters the reach; the new wetland area starts empty.
            to_reach_mm += self.columns[unit].total() * land * (new - old);
            layer.stores[unit].depth_mm *= old / new;
        }
        layer.share[unit] = new;
        let m3 = to_reach_mm * area_km2 * 1000.0;
        self.river.storage[unit] += m3;
        m3
    }

    /// Sets the land share of every unit (a model assembled from members keeps the members'
    /// shares, see [`crate::assembly`]).
    pub(crate) fn set_land_fractions(&mut self, fractions: Vec<f64>) {
        assert_eq!(fractions.len(), self.columns.len(), "one share per unit");
        self.land_fraction = fractions;
    }

    /// Land share of a unit (1 without a water body).
    pub fn land_fraction(&self, unit: usize) -> f64 {
        self.land_fraction[unit]
    }

    /// Land share of every unit.
    pub(crate) fn land_fractions(&self) -> &[f64] {
        &self.land_fraction
    }

    /// Attaches snowpacks; their initial water equivalent is taken from the land columns,
    /// and the rain/snow thresholds and precipitation corrections from the land parameters,
    /// so that one calibrated partition applies to both snow paths.
    pub fn with_snow(mut self, mut layer: SnowLayer) -> Self {
        layer.params.t_rain = self.params.land.t_rain;
        layer.params.t_snow = self.params.land.t_snow;
        layer.params.rain_correction = self.params.land.rain_correction;
        layer.params.snow_correction = self.params.land.snow_correction;
        assert_eq!(
            layer.packs.len(),
            self.columns.len(),
            "one snowpack per unit"
        );
        for (pack, column) in layer.packs.iter_mut().zip(&self.columns) {
            pack.swe = column.snow;
            pack.liquid = 0.0;
        }
        self.snow = Some(layer);
        self
    }

    /// Attaches glaciers (one optional glacier per unit). The land column of a unit then
    /// covers the non-glacier share of its area; the rain/snow limits and precipitation
    /// corrections of the land parameters are copied into the glacier snow so that one
    /// calibrated partition applies everywhere. Glacier runoff enters the unit's reach
    /// directly; see [`crate::glacier_layer`].
    pub fn with_glaciers(mut self, mut layer: GlacierLayer) -> Self {
        assert_eq!(
            layer.glaciers.len(),
            self.columns.len(),
            "one glacier slot per unit"
        );
        let land = &self.params.land;
        for p in [&mut layer.params, &mut layer.index_params] {
            p.snow.t_rain = land.t_rain;
            p.snow.t_snow = land.t_snow;
            p.snow.rain_correction = land.rain_correction;
            p.snow.snow_correction = land.snow_correction;
        }
        self.glaciers = Some(layer);
        self
    }

    /// Year-end update of the glaciers: surviving snow becomes ice, the retreat
    /// parameterisation changes the geometry and the freed area returns to the land columns
    /// (their stored water is spread over the larger land area, so volumes are conserved).
    /// [`Basin::step_weather`] calls it before the first day of the hydrological year
    /// ([`GlacierLayer::year_start_doy`]); drivers with their own calendar may call it
    /// directly. Returns `None` without glaciers.
    pub fn end_of_hydrological_year(&mut self) -> Option<GlacierYearEnd> {
        let layer = self.glaciers.as_mut()?;
        let (old, summary) = layer.end_of_year();
        for (i, &old_share) in old.iter().enumerate() {
            let (old_w, new_w) = (1.0 - old_share, 1.0 - layer.share[i]);
            if (old_w - new_w).abs() < 1e-12 {
                continue;
            }
            if new_w < 1e-6 {
                // Land vanished under ice: its water joins the reach (wetland share excluded, as
                // `storage_mm` counts it).
                let dry = self.wetlands.as_ref().map_or(1.0, |w| 1.0 - w.share[i]);
                let mm = self.columns[i].total() * self.land_fraction[i] * old_w * dry;
                self.river.storage[i] += mm * self.river.reaches[i].area_km2 * 1000.0;
                self.columns[i] = State::default();
            } else if old_w >= 1e-6 {
                scale_state(&mut self.columns[i], old_w / new_w);
            }
        }
        Some(summary)
    }

    /// Attaches river water quality.
    pub fn with_quality(mut self, layer: QualityLayer) -> Self {
        assert_eq!(layer.loads.len(), self.columns.len(), "one load per reach");
        self.quality = Some(layer);
        self
    }

    /// Attaches the land-cover layer: every unit then runs one tile per land-cover class
    /// instead of one land column, and the unit's column is the share-weighted mean of its
    /// tiles. The layer's tiles start from the layer's own initial state.
    pub fn with_landcover(mut self, layer: LandCover) -> Self {
        assert_eq!(
            layer.area_km2s().len(),
            self.columns.len(),
            "one land-cover row per unit"
        );
        for (i, column) in self.columns.iter_mut().enumerate() {
            *column = layer.aggregate(i);
        }
        self.landcover = Some(layer);
        self
    }

    /// Changes the land-cover shares of a unit (land-use change by the player or a scenario)
    /// with conservation of every store. Water that has no tile to stay in, for example when
    /// fields become town, is released into the unit's reach; returns that water, m3.
    pub fn change_land_use(&mut self, unit: usize, shares: &[f64]) -> f64 {
        let lc = self
            .landcover
            .as_mut()
            .expect("no land-cover layer attached");
        lc.sync_to_column(unit, &self.columns[unit]);
        let released_mm = lc.change_shares(unit, shares);
        self.columns[unit] = lc.aggregate(unit);
        // The column covers the land without glaciers and wetlands (as in `storage_mm`).
        let open = self.glaciers.as_ref().map_or(1.0, |g| 1.0 - g.share[unit]);
        let dry = self.wetlands.as_ref().map_or(1.0, |w| 1.0 - w.share[unit]);
        let m3 = released_mm
            * self.land_fraction[unit]
            * open
            * dry
            * self.river.reaches[unit].area_km2
            * 1000.0;
        self.river.storage[unit] += m3;
        m3
    }

    /// Finishes the season of the drinking-water chain: summary per demand node since the last
    /// call (empty without a supply system).
    pub fn season_report(&mut self) -> Vec<NodeSeason> {
        self.quality
            .as_mut()
            .and_then(|q| q.supply.as_mut())
            .map_or(Vec::new(), SupplySystem::season_report)
    }

    /// Fills the vadose zone, aquifer and karst nitrate with their steady state for the mean
    /// groundwater flows `mean` (average of `BasinDay::gw_water` over a warm-up of the
    /// hydrology) and the leaching set in the quality layer.
    pub fn spin_up_groundwater_quality(&mut self, mean: &[UnitGroundwater]) {
        // Lateral flows between the aquifer cells at the heads of the spin-up (the steady state
        // of the mean recharge), m3 a day, and the cells by falling head.
        let (lateral, order) = self.aquifer.as_ref().map_or((Vec::new(), Vec::new()), |a| {
            let flows = a
                .links
                .iter()
                .zip(a.link_flows_m3s())
                .map(|(l, q)| {
                    if q >= 0.0 {
                        (l.a, l.b, q * 86_400.0)
                    } else {
                        (l.b, l.a, -q * 86_400.0)
                    }
                })
                .collect::<Vec<_>>();
            let mut order: Vec<usize> = (0..a.cells.len()).collect();
            order.sort_by(|&i, &j| a.head[j].total_cmp(&a.head[i]));
            (flows, order)
        });
        if let Some(g) = self.quality.as_mut().and_then(|q| q.groundwater.as_mut()) {
            let cell: Vec<f64> = mean.iter().map(|m| m.cell_drain + m.cell_pumping).collect();
            let karst: Vec<f64> = mean.iter().map(|m| m.karst_spring).collect();
            g.spin_up(mean, &cell, &karst, &lateral, &order);
        }
    }

    /// Fills the lakes with the nitrogen and solids of their steady state ([`lake_start`]) for the
    /// mean loads of the units (g/day), the mean groundwater flows (call after
    /// [`Self::spin_up_groundwater_quality`]), the mean outflow (m3/s) and air temperature of the
    /// reaches.
    pub fn spin_up_lake_quality(
        &mut self,
        surface: &[Loads],
        mean: &[UnitGroundwater],
        outflow_m3s: &[f64],
        temp_c: &[f64],
    ) {
        let volume: Vec<f64> = self
            .river
            .waterbodies
            .iter()
            .map(|b| b.as_ref().map_or(0.0, lakes::Waterbody::storage_m3))
            .collect();
        let Some(q) = self.quality.as_mut() else {
            return;
        };
        let mut local = surface.to_vec();
        if let Some(g) = &q.groundwater {
            for (i, (l, m)) in local.iter_mut().zip(mean).enumerate() {
                let (cell_n, cell_tds) = g.cell_concentration(i, m.cell_volume);
                let (karst_n, karst_tds) = g.karst_concentration(i, m.karst_volume);
                l.n_g += cell_n * m.cell_drain + karst_n * m.karst_spring;
                l.tds_g += cell_tds * m.cell_drain + karst_tds * m.karst_spring;
            }
        }
        let outflow_m3: Vec<f64> = outflow_m3s.iter().map(|q| q * 86_400.0).collect();
        let (downstream, order) = q.river.network();
        lake_start::fill(
            &mut q.lakes,
            &volume,
            temp_c,
            &MeanLoad {
                local: &local,
                outflow_m3: &outflow_m3,
                downstream,
                order,
            },
        );
    }

    /// Concentrations of the water that left every reach on the last step: the lake's water for
    /// a unit with a lake or reservoir, else the reach outflow (empty without quality;
    /// [`crate::quality::river::RiverQuality::outflow_concentration`]).
    pub fn concentrations(&self) -> Vec<ReachConcentration> {
        self.quality.as_ref().map_or(Vec::new(), |q| {
            (0..self.columns.len())
                .map(|i| {
                    // A unit with a lake or reservoir lets out the water of the lake.
                    match (
                        q.lakes.get(i).and_then(Option::as_ref),
                        self.river.waterbodies.get(i).and_then(Option::as_ref),
                    ) {
                        (Some(l), Some(b)) => l.outflow_concentration(b.storage_m3().max(1.0)),
                        _ => q
                            .river
                            .outflow_concentration(i, self.river.storage[i].max(1.0)),
                    }
                })
                .collect()
        })
    }

    /// Basin area, km2.
    pub fn total_area_km2(&self) -> f64 {
        self.total_area_km2
    }

    /// Runs `forcing` repeatedly until the active storage changes by less than `tolerance`
    /// (relative) between two cycles, at most `max_cycles` times (the calendar day and the
    /// boundary-inflow series are rewound to their start before every cycle).
    ///
    /// With an aquifer, its heads start from a steady state (`docs/modules/groundwater.md`,
    /// "Spin-up"): after a cycle whose mean aquifer recharge differs from the one the heads were
    /// last set for by more than `tolerance` (relative, summed over the cells), the heads are set
    /// to the steady state of that cycle's mean recharge and pumping
    /// ([`crate::groundwater::Aquifer::steady_state`]), and that cycle does not count as converged.
    /// The first cycle always ends so, and the second usually, while the soil leaves its initial
    /// state. The cycles that follow only have to settle the seasonal state around the steady
    /// heads instead of draining or filling thick aquifers over decades to centuries.
    ///
    /// With Muskingum-Cunge routing of the large reaches ([`RiverNetwork::set_channel_routing`]),
    /// every cycle sets their parameters from its mean outflow, the reference discharge of the
    /// constant-parameter method ([`crate::channel`]); before the first cycle they route as
    /// linear reservoirs.
    ///
    /// The active storage is [`Basin::storage_mm`] minus the aquifer water below the reference
    /// heads: the steady heads once set, before that the drain levels. That water is a constant
    /// part of the state that would hide changes of a few millimetres.
    pub fn spin_up(
        &mut self,
        forcing: &[Vec<Forcing>],
        tolerance: f64,
        max_cycles: usize,
    ) -> SpinUp {
        self.spin_up_observed(forcing, tolerance, max_cycles, &mut |_| {})
    }

    /// [`Basin::spin_up`] that reports every simulated day and the relative storage change at
    /// the end of every cycle to `observer` (a loading screen); the results are the same. A cycle
    /// after which the aquifer heads were set to a steady state reports no change (`None`): it
    /// is not compared.
    pub fn spin_up_observed(
        &mut self,
        forcing: &[Vec<Forcing>],
        tolerance: f64,
        max_cycles: usize,
        observer: &mut dyn FnMut(SpinUpStep),
    ) -> SpinUp {
        let start_day = self.day_of_year;
        let start_boundary = self.boundary.as_ref().map(BoundaryInflows::day);
        let area_m3_per_mm = self.total_area_km2 * 1000.0;
        let mut report = SpinUp {
            reference_storage_mm: self.aquifer.as_ref().map_or(0.0, |a| {
                a.cells
                    .iter()
                    .map(|c| c.specific_yield * c.area_m2 * (c.drain_m - c.bottom_m).max(0.0))
                    .sum::<f64>()
            }) / area_m3_per_mm,
            ..SpinUp::default()
        };
        let units = self.columns.len();
        let area: Vec<f64> = self.river.reaches.iter().map(|r| r.area_km2).collect();
        // Mean recharge (mm per day) the heads were last set for.
        let mut steady_for: Option<Vec<f64>> = None;
        let mut previous = self.storage_mm() - report.reference_storage_mm;
        let days = forcing.len();
        for cycle in 1..=max_cycles {
            report.cycles = cycle;
            self.day_of_year = start_day;
            if let (Some(b), Some(d)) = (self.boundary.as_mut(), start_boundary) {
                b.set_day(d);
            }
            let (mut recharge, mut pumping) = (vec![0.0; units], vec![0.0; units]);
            let mut outflow = vec![
                0.0;
                if self.river.channel.is_some() || self.river_leakage.is_some() {
                    units
                } else {
                    0
                }
            ];
            for (i, day) in forcing.iter().enumerate() {
                let d = self.step(day);
                for (sum, q) in outflow.iter_mut().zip(&d.outflow) {
                    *sum += q;
                }
                for (sum, r) in recharge.iter_mut().zip(&d.aquifer_recharge_mm) {
                    *sum += r;
                }
                // River water reaches the cells as recharge; the steady state takes the river
                // leakage as its own head-dependent term instead.
                for (sum, r) in recharge.iter_mut().zip(&d.aquifer_leak_mm) {
                    *sum -= r;
                }
                for (sum, p) in pumping.iter_mut().zip(&d.aquifer_pumping_m3s) {
                    *sum += p;
                }
                observer(SpinUpStep {
                    cycle,
                    day: i + 1,
                    days,
                    change: None,
                });
            }
            let count = days.max(1) as f64;
            recharge.iter_mut().for_each(|r| *r /= count);
            pumping.iter_mut().for_each(|p| *p /= count);
            if !outflow.is_empty() {
                // The Muskingum-Cunge reaches take the cycle's mean flow as reference discharge,
                // the riverbed of the leaking rivers its width.
                outflow.iter_mut().for_each(|q| *q /= count);
                if self.river.channel.is_some() {
                    self.river.set_channel_reference(&outflow);
                }
                // Cells far below their river are judged once, on the steady heads without
                // leakage of the first cycle's recharge (`LeakageParams::max_head_below_m`).
                if let (Some(leak), Some(aquifer)) =
                    (self.river_leakage.as_mut(), self.aquifer.as_ref())
                    && leak.params.max_head_below_m > 0.0
                    && leak.disconnected.is_empty()
                {
                    let mut dry = aquifer.clone();
                    dry.river_conductance_m2s.clear();
                    dry.steady_state(&recharge, &pumping, STEADY_TOLERANCE_MM, STEADY_MAX_STEPS);
                    leak.disconnected = dry
                        .cells
                        .iter()
                        .zip(&dry.head)
                        .map(|(c, h)| c.drain_m - h > leak.params.max_head_below_m)
                        .collect();
                }
                self.set_river_leakage_flow(&outflow);
            }
            if let Some(aquifer) = self.aquifer.as_mut() {
                let change = steady_for.as_ref().map_or(f64::INFINITY, |old| {
                    let volume = |v: &[f64], i: usize| v[i] * area[i];
                    let diff: f64 = (0..units)
                        .map(|i| (volume(&recharge, i) - volume(old, i)).abs())
                        .sum();
                    let total: f64 = (0..units).map(|i| volume(old, i)).sum();
                    diff / total.max(1e-12)
                });
                if change > tolerance {
                    report.steady = Some(aquifer.steady_state(
                        &recharge,
                        &pumping,
                        STEADY_TOLERANCE_MM,
                        STEADY_MAX_STEPS,
                    ));
                    report.steady_starts += 1;
                    report.reference_storage_mm = aquifer.storage_m3() / area_m3_per_mm;
                    steady_for = Some(recharge);
                    previous = self.storage_mm() - report.reference_storage_mm;
                    observer(SpinUpStep {
                        cycle,
                        day: days,
                        days,
                        change: None,
                    });
                    continue;
                }
            }
            let now = self.storage_mm() - report.reference_storage_mm;
            report.last_change_mm = now - previous;
            observer(SpinUpStep {
                cycle,
                day: days,
                days,
                change: Some((now - previous).abs() / now.abs().max(1e-9)),
            });
            if (now - previous).abs() <= tolerance * now.abs().max(1e-9) {
                report.converged = true;
                break;
            }
            previous = now;
        }
        self.day_of_year = start_day;
        if let (Some(b), Some(d)) = (self.boundary.as_mut(), start_boundary) {
            b.set_day(d);
        }
        report
    }

    /// Advances one day; `forcing[i]` belongs to unit `i`.
    pub fn step(&mut self, forcing: &[Forcing]) -> BasinDay {
        self.step_weather(forcing, None)
    }

    /// Advances one day; with `weather` (one entry per unit) and a [`SnowLayer`] attached,
    /// snow is simulated by the snow layer's melt model instead of the degree-day routine.
    ///
    /// The day runs in three parts: [`Basin::begin_day`] (glacier year end, hourly rain of the
    /// nested units), the land phase (the land columns of all units, independent of each other;
    /// on the CPU, or on a [`crate::land_batch::LandEngine`] when one is attached) and the rest
    /// (karst, glaciers, water use, aquifer, wetlands, routing, quality) on the CPU.
    pub fn step_weather(
        &mut self,
        forcing: &[Forcing],
        weather: Option<&[DailyWeather]>,
    ) -> BasinDay {
        let mut start = self.begin_day(forcing);
        let fluxes = self.land_phase(forcing, weather, &mut start);
        self.finish_day(forcing, weather, start, fluxes)
    }

    /// First part of a day: the glacier year end on its day and the hourly rain of the nested
    /// units (the shares of every unit's daily precipitation per hour; `None` for units without
    /// the hourly step or without rain).
    pub fn begin_day(&mut self, forcing: &[Forcing]) -> DayStart {
        let engine_hours = self.subdaily.is_some()
            && self
                .land_engine
                .as_ref()
                .is_some_and(crate::land_batch::LandHandle::hours_on_engine);
        self.begin_day_with(forcing, engine_hours)
    }

    /// [`Basin::begin_day`] with the choice where the hours of the nested units are drawn:
    /// `engine_hours` leaves them to the land engine (a batch of members on one engine,
    /// [`crate::observe::ensemble::run_batched`]).
    pub fn begin_day_with(&mut self, forcing: &[Forcing], engine_hours: bool) -> DayStart {
        assert_eq!(forcing.len(), self.columns.len(), "one forcing per unit");
        let engine_hours = engine_hours && self.subdaily.is_some();
        let year_end =
            (self.glaciers.as_ref()).is_some_and(|g| g.year_start_doy == self.day_of_year);
        let before_year_end = (year_end && self.record_units).then(|| self.unit_stores());
        let glacier_year_end = if year_end {
            self.end_of_hydrological_year()
        } else {
            None
        };
        // Ice put back while the geometry is held at the survey year: water the record adds.
        let added_m3 = match (&glacier_year_end, before_year_end) {
            (Some(_), Some(before)) => self
                .unit_stores()
                .iter()
                .zip(&before)
                .map(|(now, then)| now.total() - then.total())
                .collect(),
            _ => Vec::new(),
        };
        let day_of_year = self.day_of_year;
        // Sub-daily step: the day's rain of the nested units in hours (on the land engine when it
        // draws the hours itself).
        let n_all = forcing.len();
        if !engine_hours && let Some(sd) = self.subdaily.as_mut() {
            let p: Vec<f64> = forcing.iter().map(|f| f.precipitation).collect();
            sd.begin_day(&p, day_of_year);
        }
        let shapes: Vec<Option<[f64; 24]>> = if engine_hours {
            vec![None; n_all]
        } else {
            (0..n_all)
                .map(|i| self.subdaily.as_ref().and_then(|s| s.shape(i)))
                .collect()
        };
        DayStart {
            glacier_year_end,
            shapes,
            engine_hours,
            added_m3,
            glacier: self.glaciers.as_mut().and_then(|g| g.prepared.pop_front()),
        }
    }

    /// Land phase of a day: steps the land column (and its land-cover tiles) of every unit and
    /// returns its fluxes, mm over the unit's land. Runs on the attached land engine when it can
    /// (no energy-balance snow layer with weather), else on the CPU.
    fn land_phase(
        &mut self,
        forcing: &[Forcing],
        weather: Option<&[DailyWeather]>,
        start: &mut DayStart,
    ) -> Vec<land::Fluxes> {
        if let Some(handle) = self.land_engine.take() {
            let result = if !self.needs_cpu_columns() && (weather.is_none() || self.snow.is_none())
            {
                // Glaciers that take today's weather (the radiation model) stay on the CPU.
                let glaciers =
                    weather.is_none() || !self.glaciers.as_ref().is_some_and(|g| g.use_weather);
                Some(handle.step_basin(self, forcing, start, glaciers))
            } else {
                None
            };
            match result {
                Some(Ok(f)) => {
                    if start.engine_hours {
                        start.shapes = (0..forcing.len())
                            .map(|i| self.subdaily.as_ref().and_then(|s| s.shape(i)))
                            .collect();
                    }
                    self.land_engine = Some(handle);
                    return f;
                }
                Some(Err(e)) => handle.report_failure(&e),
                None => {}
            }
            self.land_engine = Some(handle);
            if start.engine_hours {
                // The hours were to be drawn on the engine: draw them here instead.
                if let Some(sd) = self.subdaily.as_mut() {
                    let p: Vec<f64> = forcing.iter().map(|f| f.precipitation).collect();
                    sd.begin_day(&p, self.day_of_year);
                }
                start.shapes = (0..forcing.len())
                    .map(|i| self.subdaily.as_ref().and_then(|s| s.shape(i)))
                    .collect();
                start.engine_hours = false;
            }
        }
        let shapes = start.shapes.clone();
        let lower_zone = self.aquifer.is_none();
        self.land_phase_cpu(forcing, weather, &shapes, lower_zone)
    }

    /// Whether a unit has height bands or late ground ([`land::Params::bands`],
    /// [`land::Params::late`]), which are not part of the engine's column: such a basin stays on
    /// the CPU.
    pub fn needs_cpu_columns(&self) -> bool {
        self.unit_land
            .as_ref()
            .is_some_and(|u| u.iter().any(|p| !p.bands.is_empty() || p.late.is_some()))
    }

    /// The land phase on the CPU (the reference implementation).
    pub(crate) fn land_phase_cpu(
        &mut self,
        forcing: &[Forcing],
        weather: Option<&[DailyWeather]>,
        shapes: &[Option<[f64; 24]>],
        lower_zone: bool,
    ) -> Vec<land::Fluxes> {
        let day_of_year = self.day_of_year;
        let mut memo = CoverMemo {
            phenology: (self.landcover.as_ref()).map_or(0.0, |c| c.phenology(day_of_year)),
            factors: Vec::new(),
        };
        let mut out = Vec::with_capacity(forcing.len());
        for i in 0..forcing.len() {
            let p = unit_land_params(
                self.unit_land.as_deref(),
                &self.params.land,
                &self.compaction,
                self.compaction_reference,
                i,
                shapes[i],
            );
            let p = p.as_ref();
            let state = &mut self.columns[i];
            let f = &forcing[i];
            let flux = match (&mut self.landcover, &mut self.snow, weather) {
                (Some(cover), layer, w) => land_step_with_cover(
                    cover,
                    p,
                    layer.as_mut().zip(w),
                    i,
                    state,
                    f,
                    day_of_year,
                    lower_zone,
                    &mut memo,
                ),
                (None, Some(layer), Some(w)) => {
                    land_step_with_snow(p, layer, i, state, f, &w[i], day_of_year, lower_zone)
                }
                _ => land::step_with(p, state, *f, lower_zone),
            };
            out.push(flux);
        }
        out
    }

    /// The rest of a day after the land phase: every consumer of the land fluxes `fluxes` (one per
    /// unit, as the land phase returns them) on the CPU.
    pub fn finish_day(
        &mut self,
        forcing: &[Forcing],
        weather: Option<&[DailyWeather]>,
        start: DayStart,
        fluxes: Vec<land::Fluxes>,
    ) -> BasinDay {
        assert_eq!(fluxes.len(), self.columns.len(), "one land flux per unit");
        let mut day = BasinDay {
            glacier_year_end: start.glacier_year_end,
            ..BasinDay::default()
        };
        let mut runoff = Vec::with_capacity(forcing.len());
        let mut recharge = Vec::with_capacity(forcing.len());
        // Water ledger of the units (empty when it is off: `get_mut` then skips every entry).
        let mut ledger =
            vec![UnitWater::default(); if self.record_units { forcing.len() } else { 0 }];
        for (l, m3) in ledger.iter_mut().zip(&start.added_m3) {
            l.added = *m3;
        }
        let mut erosion = self.sediment.as_ref().map(|_| SedimentInput {
            compaction_reference: self.compaction_reference,
            ..SedimentInput::default()
        });
        let lower_zone = self.aquifer.is_none();
        let day_of_year = self.day_of_year;
        let n_all = forcing.len();
        let mut fast_mm = vec![0.0; n_all];
        // Quick-flow paths of the nested units for their hours (`crate::quickflow`).
        let quick_paths = self
            .subdaily
            .as_ref()
            .is_some_and(|s| s.record_hours && s.quick.is_some());
        let mut quick = vec![QuickDay::default(); if quick_paths { n_all } else { 0 }];
        let mut storm_hours: Vec<Option<([f64; 24], [f64; 24])>> = vec![None; n_all];
        let mut storm_inflow_mm = vec![0.0; n_all];
        let shapes = start.shapes;
        for (i, ((((state, f), reach), &land), flux)) in self
            .columns
            .iter_mut()
            .zip(forcing)
            .zip(&self.river.reaches)
            .zip(&self.land_fraction)
            .zip(fluxes)
            .enumerate()
        {
            // Frost and the rain correction do not depend on the compaction or the hours.
            let p = self.unit_land.as_ref().map_or(&self.params.land, |u| &u[i]);
            let c = self.compaction.get(i).copied().unwrap_or(0.0);
            // Glacier-covered area is not land: the column covers the rest.
            let land = land * self.glaciers.as_ref().map_or(1.0, |g| 1.0 - g.share[i]);
            // Wetland area is not land: its store is stepped below.
            let land = land * self.wetlands.as_ref().map_or(1.0, |w| 1.0 - w.share[i]);
            let w = land * reach.area_km2 / self.total_area_km2;
            day.precipitation += w * flux.input();
            day.evapotranspiration += w * flux.evapotranspiration;
            day.runoff += w * flux.runoff();
            day.snow += w * state.snow;
            if self.params.land.frost.is_some() {
                day.frozen_fraction.push(land::frozen_fraction(p, state));
                day.frost_index.push(state.frost);
            } else if let Some(diagnostic) = self.frost_diagnostic.as_mut() {
                let (index, fraction) = diagnostic.advance(i, f.temperature, state.snow);
                day.frozen_fraction.push(fraction);
                day.frost_index.push(index);
            }
            day.rain += w * flux.rain;
            day.snowfall += w * flux.snowfall;
            day.melt += w * flux.melt;
            day.recharge += w * flux.percolation;
            if let Some(l) = ledger.get_mut(i) {
                let m3 = land * reach.area_km2 * 1000.0;
                l.rain = m3 * flux.rain;
                l.snowfall = m3 * flux.snowfall;
                l.evapotranspiration = m3 * flux.evapotranspiration;
                l.snow_melt = m3 * flux.melt;
                l.temperature = f.temperature;
                if lower_zone {
                    l.recharge = m3 * flux.percolation;
                    l.baseflow = m3 * flux.baseflow;
                }
            }
            if let Some(e) = erosion.as_mut() {
                // Erosivity from the measured rain: the calibrated gauge-catch correction of the
                // water balance is taken out again (the erosivity law was fitted to gauge rain).
                e.rain_mm.push(flux.rain / p.rain_correction.max(1e-6));
                e.snow_mm.push(state.snow);
                e.land_share.push(land);
                e.compaction.push(c);
            }
            // Field drains take part of the percolation of the drained land to the river.
            let drained = self.drainage.get(i).copied().unwrap_or(0.0);
            let mut drain = 0.0;
            if drained > 0.0 && self.drain_capture > 0.0 {
                drain = crate::land_levers::drain_flow_mm(
                    flux.percolation,
                    drained,
                    self.drain_capture,
                );
                if lower_zone {
                    // The percolation is already in the lower zone of the column; with land-cover
                    // tiles the column is their aggregate, so drains act only with an aquifer.
                    drain = if self.landcover.is_some() {
                        0.0
                    } else {
                        drain.min(state.lower.max(0.0))
                    };
                    state.lower -= drain;
                }
                day.runoff += w * drain;
                day.recharge -= w * drain;
            }
            fast_mm[i] = land * flux.fast_runoff;
            if let Some(q) = quick.get_mut(i) {
                let liquid = flux.rain + flux.melt;
                *q = QuickDay {
                    surface_mm: land * flux.surface_runoff,
                    excess_mm: land * flux.infiltration_excess,
                    upper_mm: land * (flux.fast_runoff - flux.surface_runoff),
                    k0_days: p.k0,
                    rain_share: if liquid > 0.0 {
                        flux.rain / liquid
                    } else {
                        0.0
                    },
                    pass: 1.0,
                    ..QuickDay::default()
                };
            }
            runoff.push(land * (flux.runoff() + drain));
            recharge.push(if lower_zone {
                0.0
            } else {
                land * (flux.percolation - drain)
            });
            // Storm-water basin of the unit's towns: takes the runoff of the connected
            // impervious surfaces, releases it through the throttle, infiltrates through the floor.
            if let (Some(Some(sb)), Some(cover)) =
                (self.storm_basins.get_mut(i), self.landcover.as_ref())
            {
                let m3_per_mm = reach.area_km2 * 1000.0;
                let inflow_mm = (land * cover.last_sealed()[i]).min(runoff[i]);
                let b = match shapes[i] {
                    // A nested unit: the basin steps by the hour, its throttle cuts the peak.
                    Some(shape) => {
                        let inflow = shape.map(|s| s * inflow_mm * m3_per_mm);
                        let (b, out) = sb.step_hours(&inflow);
                        storm_hours[i] = Some((inflow, out));
                        storm_inflow_mm[i] = inflow_mm;
                        b
                    }
                    None => sb.step(inflow_mm * m3_per_mm),
                };
                let out_mm = b.outflow_m3 / m3_per_mm;
                let seep_mm = b.seepage_m3 / m3_per_mm;
                let unit_w = reach.area_km2 / self.total_area_km2;
                if let Some(q) = quick.get_mut(i) {
                    q.surface_mm = (q.surface_mm - inflow_mm).max(0.0);
                }
                runoff[i] += out_mm - inflow_mm;
                day.runoff += unit_w * (out_mm - inflow_mm);
                day.recharge += unit_w * seep_mm;
                if lower_zone {
                    state.lower += seep_mm / land.max(1e-6);
                } else {
                    recharge[i] += seep_mm;
                }
            }
        }
        // What the soils of the units give to the ground, before karst takes its part (small supplies).
        let soil_recharge = if (self.water.as_ref()).is_some_and(|w| w.small.is_some()) {
            recharge.clone()
        } else {
            Vec::new()
        };
        let n_units = runoff.len();
        let mut gw = vec![UnitGroundwater::default(); n_units];
        let mut lateral_flows: Vec<crate::quality::coupling::LateralFlow> = Vec::new();
        let karst_spring_aquifer_share = if self.aquifer.is_some() {
            self.karst_spring_aquifer_share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if let Some(k) = &mut self.karst {
            for (i, (r, reach)) in recharge.iter_mut().zip(&self.river.reaches).enumerate() {
                let share = k.fraction[i].clamp(0.0, 1.0);
                let w = reach.area_km2 / self.total_area_km2;
                // In karst, water leaving the soil sinks through fissures and shafts instead
                // of running off: fast runoff, interflow and percolation all feed the karst.
                let input = runoff[i] + *r;
                let spring = if share > 0.0 {
                    let p = k.unit_params.as_ref().map_or(&k.params, |v| &v[i]);
                    if let Some(q) = quick.get_mut(i) {
                        q.karst_share = share;
                        q.conduit_fraction = p.conduit_fraction.clamp(0.0, 1.0);
                        q.conduit_k_days = p.conduit_k_days;
                    }
                    karst::step(p, &mut k.states[i], input)
                } else {
                    0.0
                };
                let km2_to_m3 = reach.area_km2 * 1000.0 * share;
                let diverted = share * spring * karst_spring_aquifer_share;
                gw[i].karst_share = share;
                gw[i].karst_input = input * km2_to_m3;
                gw[i].karst_spring = spring * km2_to_m3 * (1.0 - karst_spring_aquifer_share);
                gw[i].karst_volume = k.states[i].total() * km2_to_m3;
                day.runoff += w * (share * (spring - runoff[i]) - diverted);
                runoff[i] = (1.0 - share) * runoff[i] + share * spring - diverted;
                *r = *r * (1.0 - share) + diverted;
                day.recharge += w * diverted;
                day.spring_mm.push(spring);
            }
        }
        let glacier_aquifer_share = if self.aquifer.is_some() {
            self.glacier_aquifer_share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if let Some(layer) = &mut self.glaciers {
            let engine_glaciers = start.glacier;
            for (i, reach) in self.river.reaches.iter().enumerate() {
                // The day of the glacier on the land engine (`crate::glacier_batch`), else here.
                let (gf, mean_snow) = match &engine_glaciers {
                    Some(g) => match g.get(i).cloned().flatten() {
                        Some(x) => x,
                        None => continue,
                    },
                    None => {
                        let Some(gf) =
                            layer.step_unit(i, &forcing[i], weather.map(|w| &w[i]), day_of_year)
                        else {
                            continue;
                        };
                        (gf, layer.mean_snow_mm(i))
                    }
                };
                let share = gf.area_km2 / reach.area_km2;
                let w = share * reach.area_km2 / self.total_area_km2;
                day.precipitation += w * (gf.rain + gf.snowfall);
                day.evapotranspiration -= w * gf.vapour;
                day.rain += w * gf.rain;
                day.snowfall += w * gf.snowfall;
                let melt = share * gf.runoff;
                let to_aquifer = melt * glacier_aquifer_share;
                // `to_aquifer` is a depth over the unit, `gf.runoff` one over the glacier.
                let diverted = to_aquifer * reach.area_km2 / self.total_area_km2;
                day.runoff += w * gf.runoff - diverted;
                day.recharge += diverted;
                day.snow += w * mean_snow;
                day.glacier_melt += w * gf.ice_melt;
                day.glacier_snow_melt += w * gf.snow_melt;
                day.glacier_runoff += w * gf.runoff;
                if let Some(l) = ledger.get_mut(i) {
                    let m3 = gf.area_km2 * 1000.0;
                    l.rain += m3 * gf.rain;
                    l.snowfall += m3 * gf.snowfall;
                    l.evapotranspiration -= m3 * gf.vapour;
                    l.snow_melt += m3 * gf.snow_melt;
                    l.ice_melt += m3 * gf.ice_melt;
                }
                // Glacier runoff skips soil and karst; the configured share recharges the
                // aquifer cell of the unit, the rest enters the reach.
                runoff[i] += melt - to_aquifer;
                recharge[i] += to_aquifer;
                if let Some(e) = erosion.as_mut() {
                    e.glacier_runoff_m3.resize(n_units, 0.0);
                    e.glacier_runoff_m3[i] = (melt - to_aquifer) * reach.area_km2 * 1000.0;
                }
            }
            layer.clear_day_weather();
            day.ice_volume_km3 = layer.ice_volume_km3();
            day.glacier_area_km2 = layer.area_km2();
        }
        let n = runoff.len();
        if let Some(e) = erosion.as_mut() {
            e.karst_share = (0..n)
                .map(|i| self.karst.as_ref().map_or(0.0, |k| k.fraction[i]))
                .collect();
            e.wetland_capture = (0..n)
                .map(|i| self.wetlands.as_ref().map_or(0.0, |w| w.draining_share(i)))
                .collect();
        }
        let mut inputs: Vec<ReachInput> = forcing
            .iter()
            .map(|f| ReachInput {
                precip_mm: f.precipitation,
                evaporation_mm: lakes::open_water_evaporation_mm(f.pet, self.open_water_kc),
                ..Default::default()
            })
            .collect();
        if let Some(boundary) = &mut self.boundary {
            for (input, m3) in inputs.iter_mut().zip(boundary.volumes_m3(n)) {
                input.boundary_m3 = m3;
                day.boundary_inflow_m3 += m3;
            }
        }
        if let Some(e) = erosion.as_mut() {
            e.boundary_m3 = inputs.iter().map(|i| i.boundary_m3).collect();
            e.spring_mm = day.spring_mm.clone();
        }
        let mut pumping = vec![0.0; n];
        let mut pumped_actual = 0.0;
        let mut works_day: Option<WorksDay> = None;
        if let Some(water) = &mut self.water {
            if water.pending_reach_m3.len() != n {
                water.pending_reach_m3 = vec![0.0; n];
                water.pending_cell_m3 = vec![0.0; n];
                water.last_outflow_m3d = vec![0.0; n];
                water.last_withdrawn_m3d = vec![0.0; n];
            }
            let aware = water.river_aware && water.law.model == Model::Seniority;
            let graph = aware.then(|| {
                RiverGraph::new(self.river.reaches.iter().map(|r| r.downstream).collect())
            });
            // Natural flow at each reach: yesterday's outflow plus what was taken at and
            // above it (river-aware mode only).
            let natural_m3d: Vec<f64> = match &graph {
                Some(g) => g
                    .accumulate_upstream(&water.last_withdrawn_m3d)
                    .iter()
                    .zip(&water.last_outflow_m3d)
                    .map(|(w, q)| w + q)
                    .collect(),
                None => water.last_outflow_m3d.clone(),
            };
            // Yesterday's decided return flows arrive today.
            for (input, r) in inputs.iter_mut().zip(water.pending_reach_m3.iter_mut()) {
                input.return_m3 = std::mem::take(r);
                day.returned_m3 += input.return_m3;
            }
            for (l, input) in ledger.iter_mut().zip(&inputs) {
                l.returned += input.return_m3;
            }
            for (i, r) in water.pending_cell_m3.iter_mut().enumerate() {
                let m3 = std::mem::take(r);
                recharge[i] += m3 / (self.river.reaches[i].area_km2 * 1000.0);
                day.returned_m3 += m3;
                if let Some(l) = ledger.get_mut(i) {
                    l.returned += m3;
                    l.returned_ground = m3;
                }
            }
            // Availability of hydrological sources.
            for source in &mut water.sources {
                source.available_m3d = match source.kind {
                    SourceKind::River { reach } => natural_m3d[reach],
                    SourceKind::Reservoir(reach) => self.river.waterbodies[reach]
                        .as_ref()
                        .map_or(0.0, lakes::Waterbody::storage_m3),
                    SourceKind::Spring(unit) => {
                        let share = self.karst.as_ref().map_or(0.0, |k| k.fraction[unit]);
                        day.spring_mm.get(unit).copied().unwrap_or(0.0)
                            * share
                            * self.river.reaches[unit].area_km2
                            * 1000.0
                    }
                    SourceKind::Aquifer { cell } => self.aquifer.as_ref().map_or(0.0, |a| {
                        let c = &a.cells[cell];
                        c.specific_yield
                            * c.area_m2
                            * (a.head[cell] - c.bottom_m).max(0.0)
                            * water.aquifer_daily_fraction
                    }),
                    _ => source.available_m3d,
                };
            }
            if let Some(small) = water.small.as_mut() {
                small.day(
                    &soil_recharge,
                    &mut water.sources,
                    &water.nodes,
                    &water.shared_wells,
                );
            }
            crate::water_use::shared_cell::share_cells(
                &water.shared_wells,
                &mut water.sources,
                &water.nodes,
                &water.law.model,
            );
            let withdrawal_m3d = match (&graph, water.plan.as_mut()) {
                (Some(g), _) => {
                    let out =
                        river_call::allocate_on_river(&water.sources, &water.nodes, &water.law, g);
                    day.river_calls = out.calls;
                    &day.allocation.insert(out.allocation).source_withdrawal_m3d
                }
                (None, Some(plan)) => {
                    let totals = plan.run(&water.sources, n);
                    &day.allocation_totals.insert(totals).source_withdrawal_m3d
                }
                (None, None) => {
                    let out = allocate::allocate(&water.sources, &water.nodes, &water.law);
                    &day.allocation.insert(out).source_withdrawal_m3d
                }
            };
            for (source, &m3) in water.sources.iter().zip(withdrawal_m3d) {
                match source.kind {
                    SourceKind::River { reach } | SourceKind::Reservoir(reach) => {
                        inputs[reach].withdrawal_m3 += m3;
                    }
                    SourceKind::Spring(unit) => {
                        // Taken at the spring before it reaches the river.
                        let mm = m3 / (self.river.reaches[unit].area_km2 * 1000.0);
                        let taken = mm.min(runoff[unit]);
                        runoff[unit] -= taken;
                        gw[unit].karst_withdrawn +=
                            taken * self.river.reaches[unit].area_km2 * 1000.0;
                        day.withdrawn_m3 += taken * self.river.reaches[unit].area_km2 * 1000.0;
                        day.supply_deficit_m3 +=
                            (mm - taken) * self.river.reaches[unit].area_km2 * 1000.0;
                    }
                    SourceKind::Aquifer { cell } => {
                        pumping[cell] += m3 / 86_400.0;
                    }
                    SourceKind::Transfer(_)
                    | SourceKind::Desalination(_)
                    | SourceKind::Reuse(_) => {
                        day.external_m3 += m3;
                    }
                }
            }
            // The works take what the towns and farms leave.
            if let Some(works) = water.works.as_mut() {
                let river: Vec<f64> = natural_m3d
                    .iter()
                    .zip(&inputs)
                    .map(|(q, i)| q - i.withdrawal_m3)
                    .collect();
                let wells: Vec<f64> = (0..n)
                    .map(|cell| {
                        self.aquifer.as_ref().map_or(0.0, |a| {
                            let c = &a.cells[cell];
                            c.specific_yield
                                * c.area_m2
                                * (a.head[cell] - c.bottom_m).max(0.0)
                                * water.aquifer_daily_fraction
                                - pumping[cell] * 86_400.0
                        })
                    })
                    .collect();
                let taken = works.day(&river, &wells, &water.law);
                for (i, (r, w)) in taken.river_m3.iter().zip(&taken.wells_m3).enumerate() {
                    inputs[i].withdrawal_m3 += r;
                    pumping[i] += w / 86_400.0;
                }
                works_day = Some(taken);
            }
        }
        // Water a neighbour keeps at the border joins the withdrawals of its reaches.
        if let Some(d) = &self.border_diversion {
            for (input, m3) in inputs.iter_mut().zip(d.requests()) {
                input.withdrawal_m3 += m3;
            }
        }
        // Managed recharge: yesterday's take enters the aquifer; today's requests join the
        // withdrawals of the reaches.
        let mut recharge_requested = vec![0.0; n];
        let mut delivered_by_works = vec![0.0; n];
        if let Some(mar) = self.managed_recharge.as_mut() {
            delivered_by_works = mar.take_pending_water();
            let outflow = mar.last_outflow_m3d.clone();
            let pumped: Vec<f64> = pumping.iter().map(|q| q * 86_400.0).collect();
            let mut wells = vec![0.0; n];
            if let Some(w) = &self.water {
                for s in &w.sources {
                    if let SourceKind::Aquifer { cell } = s.kind
                        && cell < n
                    {
                        wells[cell] += s.capacity_m3d;
                    }
                }
            }
            for (i, r) in mar.requests(&outflow, &pumped, &wells).iter().enumerate() {
                recharge_requested[i] = r.total();
                inputs[i].withdrawal_m3 += r.total();
            }
        }
        for (i, m3) in delivered_by_works.into_iter().enumerate() {
            if m3 <= 0.0 {
                continue;
            }
            let area = self.river.reaches[i].area_km2;
            let mm = m3 / (area * 1000.0);
            day.recharge += mm * area / self.total_area_km2;
            if self.aquifer.is_some() {
                recharge[i] += mm;
            } else {
                let open = self.glaciers.as_ref().map_or(1.0, |g| 1.0 - g.share[i]);
                let dry = self.wetlands.as_ref().map_or(1.0, |w| 1.0 - w.share[i]);
                let land = (self.land_fraction[i] * open * dry).max(1e-6);
                self.columns[i].lower += mm / land;
            }
        }
        // Seepage of yesterday's floodplain water reaches the groundwater below it.
        for (i, m3) in self.river.take_floodplain_seepage().into_iter().enumerate() {
            if m3 <= 0.0 {
                continue;
            }
            let area = self.river.reaches[i].area_km2;
            let mm = m3 / (area * 1000.0);
            day.recharge += mm * area / self.total_area_km2;
            if self.aquifer.is_some() {
                recharge[i] += mm;
            } else {
                let open = self.glaciers.as_ref().map_or(1.0, |g| 1.0 - g.share[i]);
                let dry = self.wetlands.as_ref().map_or(1.0, |w| 1.0 - w.share[i]);
                let land = (self.land_fraction[i] * open * dry).max(1e-6);
                self.columns[i].lower += mm / land;
            }
        }
        // River leakage: yesterday's take enters the cells; today's requests, from the heads of
        // the start of the day, join the withdrawals of the reaches.
        let mut leak_requested = 0.0;
        let mut leak_delivered = vec![0.0; n];
        if let (Some(leak), Some(aquifer)) = (self.river_leakage.as_mut(), self.aquifer.as_ref()) {
            leak_delivered = leak.take_water();
            day.aquifer_leak_mm = leak_delivered
                .iter()
                .zip(&self.river.reaches)
                .map(|(m3, r)| m3 / (r.area_km2 * 1000.0))
                .collect();
            for (i, mm) in day.aquifer_leak_mm.iter().enumerate() {
                recharge[i] += mm;
                day.recharge += mm * self.river.reaches[i].area_km2 / self.total_area_km2;
            }
            let bodies: Vec<bool> = self.river.waterbodies.iter().map(Option::is_some).collect();
            for (input, m3) in inputs
                .iter_mut()
                .zip(leak.request(aquifer, &bodies, 86_400.0))
            {
                input.withdrawal_m3 += m3;
                leak_requested += m3;
            }
        }
        // Wetland-groundwater exchange by head: the wetland stage is the unit outlet level plus
        // the stored depth over the wetland area, the aquifer head is the cell head; the flux
        // follows the same conductance form as the riverbed (K A / M). The wetland share is
        // small; positive flux leaves the wetland into the cell (recharge), negative flux leaves
        // the cell into the wetland (a sink on the aquifer, not a water use).
        let mut wetland_out_m3s = vec![0.0; n];
        let mut aquifer_pumping = pumping.clone();
        if self.wetland_bottom_conductivity_ms > 0.0 {
            let area_km2: Vec<f64> = self.river.reaches.iter().map(|r| r.area_km2).collect();
            let total_area_km2 = self.total_area_km2;
            let k_b = self.wetland_bottom_conductivity_ms;
            let m_b = self.wetland_bottom_thickness_m.max(1e-6);
            if let (Some(wet), Some(aquifer)) = (self.wetlands.as_mut(), self.aquifer.as_ref()) {
                for i in 0..n {
                    let share = wet.share[i];
                    if share <= 0.0 {
                        continue;
                    }
                    let cell = &aquifer.cells[i];
                    let wet_area_m2 = share * area_km2[i] * 1e6;
                    let stage_m = cell.drain_m + wet.stores[i].depth_mm / 1000.0;
                    let head_m = aquifer.head[i];
                    let conductance = k_b * wet_area_m2 / m_b;
                    let q_m3 = conductance * (stage_m - head_m) * 86_400.0;
                    if q_m3 > 0.0 {
                        let available = wet.stores[i].depth_mm * wet_area_m2 / 1000.0;
                        let vol = q_m3.min(available);
                        let mm_wet = vol / wet_area_m2 * 1000.0;
                        wet.stores[i].depth_mm -= mm_wet;
                        let mm_unit = vol / (area_km2[i] * 1000.0);
                        recharge[i] += mm_unit;
                        day.recharge += mm_unit * area_km2[i] / total_area_km2;
                    } else if q_m3 < 0.0 {
                        let storage_m3 =
                            cell.specific_yield * cell.area_m2 * (head_m - cell.bottom_m).max(0.0);
                        let vol = (-q_m3).min(0.5 * storage_m3);
                        wet.stores[i].depth_mm += vol / wet_area_m2 * 1000.0;
                        wetland_out_m3s[i] = vol / 86_400.0;
                        aquifer_pumping[i] += vol / 86_400.0;
                    }
                }
            }
        }
        if let Some(aquifer) = &mut self.aquifer {
            let mut balance = aquifer.step(&recharge, &aquifer_pumping, 86_400.0);
            let exchange_out: f64 = wetland_out_m3s.iter().sum::<f64>() * 86_400.0;
            if exchange_out > 0.0 {
                balance.pumping -= exchange_out;
                for (p, q) in balance.pumping_per_cell.iter_mut().zip(&wetland_out_m3s) {
                    *p -= q * 86_400.0;
                }
            }
            day.aquifer_recharge_mm = recharge.clone();
            day.aquifer_pumping_m3s = pumping.clone();
            day.aquifer_drain_m3 = balance.drain_per_cell.clone();
            day.withdrawn_m3 += balance.pumping;
            pumped_actual = balance.pumping;
            lateral_flows = aquifer
                .links
                .iter()
                .zip(&balance.link_flow)
                .map(|(l, &q)| {
                    if q >= 0.0 {
                        (l.a, l.b, q)
                    } else {
                        (l.b, l.a, -q)
                    }
                })
                .collect();
            for &(a, _, q) in &lateral_flows {
                gw[a].cell_lateral_out += q;
            }
            if !ledger.is_empty() {
                for &(a, b, q) in &lateral_flows {
                    ledger[a].groundwater_out += q;
                    ledger[b].groundwater_in += q;
                }
                for (i, l) in ledger.iter_mut().enumerate() {
                    // What the base of a cell held back came from its neighbours (`Aquifer::step`).
                    match balance.shifted_per_cell.get(i) {
                        Some(&q) if q > 0.0 => l.groundwater_in += q,
                        Some(&q) => l.groundwater_out -= q,
                        None => {}
                    }
                    l.from_wells = balance.pumping_per_cell[i];
                    l.recharge = recharge[i] * self.river.reaches[i].area_km2 * 1000.0;
                    l.baseflow = balance.drain_per_cell[i];
                }
            }
            for (i, c) in aquifer.cells.iter().enumerate() {
                gw[i].cell_volume =
                    c.specific_yield * c.area_m2 * (aquifer.head[i] - c.bottom_m).max(0.0);
                gw[i].cell_drain = balance.drain_per_cell[i];
                gw[i].cell_pumping = balance.pumping_per_cell[i];
                // The river water carries its own nitrate (`cell_leak_n_g`), not the leaching.
                gw[i].cell_recharge =
                    recharge[i] * self.river.reaches[i].area_km2 * 1000.0 - leak_delivered[i];
                gw[i].cell_leak = leak_delivered[i];
            }
            if let Some(leak) = self.river_leakage.as_ref() {
                for (g, n_g) in gw.iter_mut().zip(&leak.delivered_n_g) {
                    g.cell_leak_n_g = *n_g;
                }
            }
            for ((q, drained), reach) in runoff
                .iter_mut()
                .zip(&balance.drain_per_cell)
                .zip(&self.river.reaches)
            {
                let mm = drained / (reach.area_km2 * 1000.0);
                *q += mm;
                day.runoff += mm * reach.area_km2 / self.total_area_km2;
            }
        }

        // Share of the unit's runoff (groundwater drain included) that passes its wetland, 1
        // without one: the groundwater's nitrate and solids go with that water, the rest stays
        // in the wetland (see the quality step below).
        let mut wetland_pass = vec![1.0_f64; n];
        if let Some(wet) = &mut self.wetlands {
            // Wetlands take their draining share of the unit's runoff (surface, lateral and
            // groundwater flow), gain rain, lose evaporation and release what exceeds the
            // normal depth (SWAT eqs. 8:1.2.1 to 8:1.2.16, docs/modules/wetlands.md).
            for (i, reach) in self.river.reaches.iter().enumerate() {
                if wet.share[i] <= 0.0 {
                    continue;
                }
                let w = reach.area_km2 / self.total_area_km2;
                let (q, rain, evap) =
                    wet.step_unit(i, forcing[i].precipitation, forcing[i].pet, runoff[i]);
                day.runoff += w * (q - runoff[i]);
                day.precipitation += w * rain;
                // Falls on the open water of the wetland: counted as rain, so that rain and
                // snowfall add up to the precipitation of the day.
                day.rain += w * rain;
                day.evapotranspiration += w * evap;
                day.wetland_precipitation += w * rain;
                day.wetland_evaporation += w * evap;
                if let Some(l) = ledger.get_mut(i) {
                    l.rain += rain * reach.area_km2 * 1000.0;
                    l.evapotranspiration += evap * reach.area_km2 * 1000.0;
                }
                if runoff[i] > 0.0 {
                    wetland_pass[i] = (q / runoff[i]).clamp(0.0, 1.0);
                }
                runoff[i] = q;
            }
            day.wetland_storage = wet
                .share
                .iter()
                .zip(&wet.stores)
                .zip(&self.river.reaches)
                .map(|((s, st), r)| s * st.depth_mm * r.area_km2)
                .sum::<f64>()
                / self.total_area_km2;
        }
        day.unit_runoff_mm = runoff.clone();
        let local_runoff_mm = runoff.clone();
        let river: RiverDay =
            self.river
                .step_with(&runoff, self.params.velocity_ms, &inputs, self.day_of_year);
        // Open water standing on the floodplains evaporates.
        day.evapotranspiration +=
            river.floodplain_evaporation_m3.iter().sum::<f64>() / (self.total_area_km2 * 1000.0);
        let river_withdrawn: f64 = river.withdrawn_m3.iter().sum();
        day.withdrawn_m3 += river_withdrawn;
        // Sub-daily hours of the nested units: local quick flow through the hourly reservoir.
        if quick_paths && let Some(sd) = self.subdaily.as_mut() {
            for (q, pass) in quick.iter_mut().zip(&wetland_pass) {
                q.pass = *pass;
            }
            day.subdaily = sd.end_day_by_paths(&quick, &storm_hours, &self.river, &river.outflow);
            day.quick = quick;
        } else if let Some(sd) = self.subdaily.as_mut().filter(|s| s.record_hours) {
            day.subdaily = (0..n)
                .map(|i| {
                    if !sd.is_nested(i) {
                        return None;
                    }
                    let m3_per_mm = self.river.reaches[i].area_km2 * 1000.0;
                    let storm = storm_hours[i].as_ref().map(|(a, b)| (a, b));
                    Some(sd.end_day(
                        i,
                        local_runoff_mm[i] * m3_per_mm,
                        m3_per_mm,
                        storm,
                        river.outflow[i],
                    ))
                })
                .collect();
        }
        if let (Some(layer), Some(e)) = (self.sediment.as_mut(), erosion.as_ref()) {
            day.sediment = Some(layer.step(
                e,
                self.landcover.as_ref(),
                &river,
                &mut self.river,
                self.params.velocity_ms,
                self.day_of_year,
            ));
        }
        if let Some(d) = self.border_diversion.as_mut() {
            d.record(&river.outflow, |i| {
                let asked = inputs[i].withdrawal_m3;
                if asked > 0.0 {
                    (river.withdrawn_m3[i] / asked).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            });
        }
        // Managed recharge: the works get their share of what each reach could supply; the
        // water waits a day for the aquifer (a decided return, like the return flows).
        let mut recharge_taken = 0.0;
        if let Some(mar) = self.managed_recharge.as_mut() {
            let share: Vec<f64> = (0..n)
                .map(|i| {
                    let asked = inputs[i].withdrawal_m3;
                    if asked > 0.0 {
                        (river.withdrawn_m3[i] / asked).clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                })
                .collect();
            let outflow: Vec<f64> = river.outflow.iter().map(|q| q * 86_400.0).collect();
            day.managed_recharge = mar.record(&share, &outflow, self.day_of_year);
            recharge_taken = day.managed_recharge.iter().map(RechargeFlows::total).sum();
            day.returns_decided_m3 += recharge_taken;
            if let Some(d) = &day.sediment {
                mar.ssc_mg_l.clone_from(&d.ssc_mg_l);
            }
        }
        // River leakage: the cells get their share of what each reach could supply; the water
        // stays in the basin (river to aquifer), so it is not a withdrawal of the water use.
        let mut leak_taken = Vec::new();
        if let Some(leak) = self.river_leakage.as_mut() {
            let share: Vec<f64> = (0..n)
                .map(|i| {
                    let asked = inputs[i].withdrawal_m3;
                    if asked > 0.0 {
                        (river.withdrawn_m3[i] / asked).clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                })
                .collect();
            let outflow: Vec<f64> = river.outflow.iter().map(|q| q * 86_400.0).collect();
            leak_taken = leak.record(&share, &outflow);
            day.river_leak_m3 = leak_taken.iter().sum();
            day.withdrawn_m3 -= day.river_leak_m3;
        }
        let recharge_requested: f64 = recharge_requested.iter().sum();
        let pumped_requested: f64 = pumping.iter().sum::<f64>() * 86_400.0;
        let requested_river: f64 = inputs.iter().map(|i| i.withdrawal_m3).sum::<f64>()
            - recharge_requested
            - leak_requested;
        day.supply_deficit_m3 +=
            (requested_river - (river_withdrawn - recharge_taken - day.river_leak_m3)).max(0.0)
                + (pumped_requested - pumped_actual).max(0.0);
        // Turbidity of every reach (its lake where there is one) from the suspended sediment, and
        // of the karst springs after storms.
        let turbidity: Vec<f64> = match (&day.sediment, &self.sediment) {
            (Some(d), Some(layer)) => d
                .ssc_mg_l
                .iter()
                .map(|c| c / layer.params.ssc_per_ntu)
                .collect(),
            _ => vec![0.0; n],
        };
        let spring_turbidity: Vec<f64> = day
            .sediment
            .as_ref()
            .map_or(vec![0.0; n], |d| d.spring_ntu.clone());
        // Springs of every unit, m3: taken by intakes, given to the river, entered (the ledger).
        let karst_flows: Vec<(f64, f64, f64)> = gw
            .iter()
            .take(ledger.len())
            .map(|g| (g.karst_withdrawn, g.karst_spring, g.karst_input))
            .collect();
        if let Some(q) = &mut self.quality {
            let QualityLayer {
                river: rq,
                loads,
                local_water_temp_c,
                lakes,
                groundwater,
                supply,
                pathogen,
                gw_water,
                shade_k,
                boundary,
                intake_nitrate_factor,
            } = q;
            // Groundwater: nitrate and solids carried by the drain and the springs.
            let mut local = loads.clone();
            for ((l, water), input) in local.iter_mut().zip(&*boundary).zip(&inputs) {
                if let Some(w) = water {
                    *l += w.load(input.boundary_m3);
                }
            }
            if let Some(g) = groundwater.as_mut() {
                if let Some(mar) = self.managed_recharge.as_mut() {
                    let (n_g, tds_g) = mar.take_pending_mass();
                    g.inject(&n_g, &tds_g);
                }
                if let Some(leak) = self.river_leakage.as_ref() {
                    g.inject(&leak.delivered_n_g, &leak.delivered_tds_g);
                }
                for (i, w) in gw.iter().enumerate() {
                    let d = g.step_unit(i, w);
                    // Groundwater mass reaches the river with its water. Where the unit's
                    // wetland holds back or evaporates part of the runoff, the mass of that water
                    // stays in the wetland (nitrate: denitrification and plant uptake, solids:
                    // deposition), instead of entering the reach without water (a dry-season
                    // wetland of the Seewinkel had put the drain's nitrate of 8,400 m3 a day into
                    // 150 m3 of reach water, 1,600 mg/L nitrate-N).
                    local[i] += d.to_river * wetland_pass[i];
                    day.groundwater.push(d);
                }
                g.receive_lateral(&lateral_flows, &day.groundwater, &gw);
            }
            *gw_water = gw.clone();
            day.gw_water = gw;
            let has_lake = |i: usize| lakes.get(i).is_some_and(Option::is_some);
            // Floodplain water leaves the reach like an intake (its load stays on the floodplain:
            // deposition, uptake and denitrification) and comes back as clean local inflow.
            let plain_in = |i: usize| river.floodplain_inflow_m3[i];
            let plain_back = |i: usize| river.floodplain_release_m3[i];
            let water: Vec<ReachWater> = (0..n)
                .map(|i| {
                    if has_lake(i) {
                        // The reach box holds only the reach's own water; the lake takes
                        // its outflow, releases and intakes.
                        // Water of transfer tunnels: taken from the reach after its lake (part
                        // of the lake's release), delivered into the lake (clean, not counted here).
                        ReachWater {
                            storage_start: river.storage_start_m3[i]
                                - river.body_storage_start_m3[i],
                            storage_end: river.storage_end_m3[i] - river.body_storage_end_m3[i],
                            outflow: river.body_inflow_m3[i],
                            local_inflow: river.local_inflow_m3[i] + plain_back(i),
                            abstraction: plain_in(i),
                        }
                    } else {
                        // The local inflow includes the water a transfer tunnel delivered; the
                        // water it took leaves like an intake.
                        ReachWater {
                            storage_start: river.storage_start_m3[i],
                            storage_end: river.storage_end_m3[i],
                            outflow: river.outflow[i] * 86_400.0,
                            local_inflow: river.local_inflow_m3[i] + plain_back(i),
                            abstraction: river.withdrawn_m3[i]
                                + plain_in(i)
                                + river.diverted_out_m3[i],
                        }
                    }
                })
                .collect();
            let weather: Vec<ReachWeather> = (0..n)
                .map(|i| ReachWeather {
                    // The shade of riparian strips lowers the equilibrium temperature the reach
                    // relaxes to (the air temperature enters only there).
                    air_temp_c: forcing[i].temperature - shade_k.get(i).copied().unwrap_or(0.0),
                    // MJ m-2 per day to mean W m-2; a mid-latitude default without weather.
                    solar_w_m2: weather.map_or(150.0, |w| w[i].solar_radiation_mj * 1e6 / 86_400.0),
                    local_water_temp_c: local_water_temp_c[i],
                })
                .collect();
            let mut lake_days: Vec<Option<LakeReachDay>> = vec![None; n];
            day.quality = rq.step_with_outlets(&water, &weather, &local, &mut |i, mass, _t| {
                let lake = lakes.get_mut(i).and_then(Option::as_mut)?;
                let volume = 0.5 * (river.body_storage_start_m3[i] + river.body_storage_end_m3[i]);
                let released = river.outflow[i] * 86_400.0;
                let ld = lake.step(&LakeInput {
                    inflow: *mass,
                    volume_m3: volume,
                    downstream_m3: released,
                    // The water of a transfer tunnel leaves like that of an intake.
                    withdrawn_m3: river.withdrawn_m3[i] + river.diverted_out_m3[i],
                    air_temp_c: forcing[i].temperature,
                });
                lake_days[i] = Some(ld);
                Some(Outlet {
                    mass: ld.downstream,
                    volume: released,
                    temp_c: ld.temp_c,
                })
            });
            day.lakes = lake_days;
            // Managed recharge carries the nitrate and solids of its water into the aquifer.
            if let Some(mar) = self.managed_recharge.as_mut()
                && !day.managed_recharge.is_empty()
            {
                let c: Vec<_> = (0..n)
                    .map(|i| rq.concentration(i, self.river.storage[i].max(1.0)))
                    .collect();
                let n_mg: Vec<f64> = c.iter().map(|x| x.n).collect();
                let tds: Vec<f64> = c.iter().map(|x| x.tds).collect();
                mar.queue_mass(&day.managed_recharge, &n_mg, &tds);
            }
            // River leakage carries the nitrate and solids of the river water into the cells.
            if let Some(leak) = self.river_leakage.as_mut()
                && !leak_taken.is_empty()
            {
                let c: Vec<_> = (0..n)
                    .map(|i| rq.concentration(i, self.river.storage[i].max(1.0)))
                    .collect();
                let n_mg: Vec<f64> = c.iter().map(|x| x.n).collect();
                let tds: Vec<f64> = c.iter().map(|x| x.tds).collect();
                leak.queue_mass(&leak_taken, &n_mg, &tds);
            }
            // Drinking-water chain from the day's allocation and the sources' water.
            if let (Some(sys), Some(ws), Some(alloc)) = (
                supply.as_mut(),
                self.water.as_ref(),
                day.allocation.as_ref(),
            ) {
                // Cholera carried down the rivers: the infected people's share of the domestic
                // load of every reach, routed with the faecal-coliform kinetics.
                let infected = sys.infected_share_by_reach(&ws.nodes, n);
                let active =
                    infected.iter().any(|x| *x > 0.0) || pathogen.mass.iter().any(|m| *m > 0.0);
                let mut tracer_storage = vec![1.0; n];
                if active && pathogen.mass.len() == n && pathogen.domestic_fc_cfu.len() == n {
                    let local: Vec<f64> = (0..n)
                        .map(|i| pathogen.domestic_fc_cfu[i] * infected[i])
                        .collect();
                    let whole: Vec<ReachWater> = (0..n)
                        .map(|i| ReachWater {
                            storage_start: river.storage_start_m3[i],
                            storage_end: river.storage_end_m3[i],
                            outflow: river.outflow[i] * 86_400.0,
                            local_inflow: river.local_inflow_m3[i] + plain_back(i),
                            abstraction: river.withdrawn_m3[i] + plain_in(i),
                        })
                        .collect();
                    rq.route_tracer(
                        &whole,
                        &weather,
                        &local,
                        pathogen.decay_factor,
                        &mut pathogen.mass,
                    );
                    for (i, v) in tracer_storage.iter_mut().enumerate() {
                        *v = (0.5 * (river.storage_start_m3[i] + river.storage_end_m3[i])).max(1.0);
                    }
                    // Fade-out of the trace (less than one cell in the reach).
                    for m in &mut pathogen.mass {
                        if *m < 1.0 {
                            *m = 0.0;
                        }
                    }
                }
                let carried = |i: usize| {
                    pathogen
                        .mass
                        .get(i)
                        .map(|m| m / tracer_storage[i] / crate::quality::PER_100ML_PER_M3)
                };
                let reach_water = |i: usize| {
                    // The intake takes the water that flows through the reach.
                    let c = rq.outflow_concentration(i, self.river.storage[i].max(1.0));
                    SourceWater {
                        fc_per_100ml: c.fc_per_100ml,
                        nitrate_n_mg_l: c.n,
                        tds_mg_l: c.tds,
                        turbidity_ntu: turbidity[i],
                        infected_fc_per_100ml: carried(i),
                        ..SourceWater::default()
                    }
                };
                let sources: Vec<SourceWater> = ws
                    .sources
                    .iter()
                    .map(|s| match s.kind {
                        SourceKind::River { reach } => reach_water(reach),
                        SourceKind::Reservoir(reach) => {
                            match lakes.get(reach).and_then(Option::as_ref) {
                                Some(l) => {
                                    let v = river.body_storage_end_m3[reach].max(1.0);
                                    let c = l.concentration(v);
                                    SourceWater {
                                        fc_per_100ml: c.fc_per_100ml,
                                        nitrate_n_mg_l: c.n,
                                        tds_mg_l: c.tds,
                                        chl_ug_l: l.state.chl,
                                        bloom_risk: l.state.bloom_risk,
                                        turbidity_ntu: turbidity[reach],
                                        infected_fc_per_100ml: carried(reach),
                                    }
                                }
                                None => reach_water(reach),
                            }
                        }
                        SourceKind::Spring(u) => {
                            groundwater.as_ref().map_or(SourceWater::default(), |g| {
                                let (n, t) = g.karst_concentration(u, gw_water[u].karst_volume);
                                let factor = intake_nitrate_factor.get(u).copied().unwrap_or(1.0);
                                SourceWater {
                                    nitrate_n_mg_l: n * factor,
                                    tds_mg_l: t,
                                    turbidity_ntu: spring_turbidity.get(u).copied().unwrap_or(0.0),
                                    ..SourceWater::default()
                                }
                            })
                        }
                        SourceKind::Aquifer { cell } => {
                            groundwater.as_ref().map_or(SourceWater::default(), |g| {
                                let (n, t) = g.cell_concentration(cell, gw_water[cell].cell_volume);
                                let factor =
                                    intake_nitrate_factor.get(cell).copied().unwrap_or(1.0);
                                SourceWater {
                                    nitrate_n_mg_l: n * factor,
                                    tds_mg_l: t,
                                    ..SourceWater::default()
                                }
                            })
                        }
                        _ => SourceWater::default(),
                    })
                    .collect();
                day.supply = sys.day(alloc, &ws.nodes, &sources, day.runoff);
            }
        }
        for (i, l) in ledger.iter_mut().enumerate() {
            l.boundary = inputs[i].boundary_m3;
            l.rain += river.precipitation_m3[i];
            l.evaporation = river.evaporation_m3[i] + river.floodplain_evaporation_m3[i];
            l.outflow = river.outflow[i] * 86_400.0;
            l.tunnel_out = river.diverted_out_m3[i];
            // Water on its way through a tunnel belongs to the unit it goes to.
            l.tunnel_in = self
                .river
                .diverted_pending_m3
                .get(i)
                .copied()
                .unwrap_or(0.0);
            // Recharge works and river leakage only move water to the unit's groundwater.
            l.from_river = river.withdrawn_m3[i]
                - day
                    .managed_recharge
                    .get(i)
                    .map_or(0.0, RechargeFlows::total)
                - leak_taken.get(i).copied().unwrap_or(0.0);
            l.from_springs = karst_flows[i].0;
            l.baseflow += karst_flows[i].1;
            l.recharge += karst_flows[i].2;
        }
        day.units = ledger;
        day.waterbody_precipitation_m3 = river.precipitation_m3.iter().sum();
        day.waterbody_evaporation_m3 = river.evaporation_m3.iter().sum();
        if let Some(water) = &mut self.water {
            // From the full allocation or its totals (an ensemble member).
            let (withdrawal_m3d, to_reaches, to_cells) =
                match (&day.allocation, &mut day.allocation_totals) {
                    (Some(a), _) => (
                        &a.source_withdrawal_m3d,
                        a.return_to_reaches_m3d(n),
                        a.return_to_cells_m3d(n),
                    ),
                    (None, Some(t)) => (
                        &t.source_withdrawal_m3d,
                        std::mem::take(&mut t.return_to_reaches_m3d),
                        std::mem::take(&mut t.return_to_cells_m3d),
                    ),
                    (None, None) => unreachable!("a water system allocates every day"),
                };
            water.last_outflow_m3d = river.outflow.iter().map(|q| q * 86_400.0).collect();
            // Only river intakes (not reservoir releases) are part of the natural-flow
            // correction of tomorrow; never more than the reach actually supplied.
            let mut asked = vec![0.0; n];
            for (source, m3) in water.sources.iter().zip(withdrawal_m3d) {
                if let SourceKind::River { reach } = source.kind {
                    asked[reach] += m3;
                }
            }
            water.last_withdrawn_m3d = asked
                .iter()
                .zip(&river.withdrawn_m3)
                .map(|(asked, taken)| asked.min(*taken))
                .collect();
            // Return flows follow the water actually delivered: scale them down where the
            // sources could not supply what was allocated.
            let by_works = works_day
                .as_ref()
                .map_or(0.0, |w| w.river_m3.iter().chain(&w.wells_m3).sum::<f64>());
            let allocated: f64 = withdrawal_m3d.iter().sum::<f64>() + by_works;
            let ratio = if allocated > 0.0 {
                ((allocated - day.supply_deficit_m3) / allocated).clamp(0.0, 1.0)
            } else {
                1.0
            };
            for (r, m3) in water.pending_reach_m3.iter_mut().zip(to_reaches) {
                *r += ratio * m3;
                day.returns_decided_m3 += ratio * m3;
            }
            for (r, m3) in water
                .pending_reach_m3
                .iter_mut()
                .zip(works_day.iter().flat_map(|w| &w.returns_m3))
            {
                *r += ratio * m3;
                day.returns_decided_m3 += ratio * m3;
            }
            for (c, m3) in water.pending_cell_m3.iter_mut().zip(to_cells) {
                *c += ratio * m3;
                day.returns_decided_m3 += ratio * m3;
            }
        }
        day.outflow = river.outflow;
        self.day_of_year = self.day_of_year % 365 + 1;
        day
    }

    /// Water in land columns and rivers, expressed as mm over the basin.
    pub fn storage_mm(&self) -> f64 {
        let land: f64 = self
            .columns
            .iter()
            .zip(&self.river.reaches)
            .zip(&self.land_fraction)
            .enumerate()
            .map(|(i, ((s, r), f))| {
                let open = self.glaciers.as_ref().map_or(1.0, |g| 1.0 - g.share[i]);
                let dry = self.wetlands.as_ref().map_or(1.0, |w| 1.0 - w.share[i]);
                s.total() * f * open * dry * r.area_km2
            })
            .sum::<f64>()
            / self.total_area_km2
            + self.wetlands.as_ref().map_or(0.0, |w| {
                (0..w.share.len())
                    .map(|i| w.storage_unit_mm(i) * self.river.reaches[i].area_km2)
                    .sum::<f64>()
                    / self.total_area_km2
            });
        let aquifer = self.aquifer.as_ref().map_or(0.0, |a| a.storage_m3());
        let karst: f64 = self.karst.as_ref().map_or(0.0, |k| {
            k.states
                .iter()
                .zip(&k.fraction)
                .zip(&self.river.reaches)
                .map(|((s, f), r)| s.total() * f * r.area_km2)
                .sum::<f64>()
                / self.total_area_km2
        });
        let pending = self.water.as_ref().map_or(0.0, WaterSystem::pending_m3)
            + self
                .managed_recharge
                .as_ref()
                .map_or(0.0, RechargeLayer::pending_total_m3)
            + self
                .river_leakage
                .as_ref()
                .map_or(0.0, RiverLeakage::pending_total_m3)
            + self
                .storm_basins
                .iter()
                .flatten()
                .map(|b| b.storage_m3)
                .sum::<f64>();
        // Snow and ice on glaciers (ice net of this year's melt, so melt that already left as
        // runoff is not counted twice).
        let glacier = self
            .glaciers
            .as_ref()
            .map_or(0.0, |g| g.water_storage_km2_mm() / self.total_area_km2);
        land + karst
            + glacier
            + (self.river.total_storage() + aquifer + pending) / (self.total_area_km2 * 1000.0)
    }
}

/// Runs a fresh basin over `forcing[day][unit]` and returns the daily outflow of reach
/// `gauge` in m3/s.
pub fn simulate(
    reaches: &[Reach],
    params: &BasinParams,
    initial: &State,
    forcing: &[Vec<Forcing>],
    gauge: usize,
) -> Vec<f64> {
    simulate_with(
        Basin::new(reaches.to_vec(), params.clone(), initial.clone()),
        forcing,
        gauge,
    )
}

/// Runs a prepared basin (for example with an aquifer attached) and returns the daily
/// outflow of reach `gauge` in m3/s.
pub fn simulate_with(mut basin: Basin, forcing: &[Vec<Forcing>], gauge: usize) -> Vec<f64> {
    forcing
        .iter()
        .map(|day| basin.step(day).outflow[gauge])
        .collect()
}

/// Multiplies every store of a land column by `factor` (used when a unit's land area
/// changes, so the stored volume stays the same).
fn scale_state(state: &mut State, factor: f64) {
    state.snow *= factor;
    state.soil *= factor;
    state.subsoil *= factor;
    state.upper *= factor;
    state.lower *= factor;
}

crate::snapshot! { Basin {
    saved {
        params: BasinParams,
        unit_land: Option<Vec<Params>>,
        columns: Vec<State>,
        river: RiverNetwork,
        aquifer: Option<Aquifer>,
        karst: Option<Karst>,
        water: Option<WaterSystem>,
        snow: Option<SnowLayer>,
        quality: Option<QualityLayer>,
        landcover: Option<LandCover>,
        wetlands: Option<WetlandLayer>,
        frost_diagnostic: Option<FrostDiagnostic>,
        open_water_kc: f64,
        day_of_year: u32,
        compaction: Vec<f64>,
        compaction_reference: f64,
        storm_basins: Vec<Option<DetentionBasin>>,
        drainage: Vec<f64>,
        drain_capture: f64,
        sediment: Option<SedimentLayer>,
        managed_recharge: Option<RechargeLayer>,
        #[serde(default)] border_diversion: Option<BorderDiversion>,
        river_leakage: Option<RiverLeakage>,
        #[serde(default)]
        glacier_aquifer_share: f64,
        #[serde(default)]
        karst_spring_aquifer_share: f64,
        #[serde(default)]
        wetland_bottom_conductivity_ms: f64,
        #[serde(default = "one")]
        wetland_bottom_thickness_m: f64,
        land_fraction: Vec<f64>,
        total_area_km2: f64,
    }
    nested {
        glaciers: Option<GlacierLayer>,
        boundary: Option<BoundaryInflows>,
        subdaily: Option<SubdailyLayer>,
    }
    runtime { land_engine, record_units }
} }

#[cfg(test)]
mod tests {
    use super::*;

    fn reaches() -> Vec<Reach> {
        vec![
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
        ]
    }

    /// The quick-flow paths change the hours only: the daily outflows are those of the daily model
    /// bit for bit, every unit's hours have the daily outflow as their mean, and the peaks of the
    /// headwaters reach the outlet.
    #[test]
    fn quick_flow_paths_keep_the_daily_model() {
        use crate::rain_cascade::CascadeParams;
        use crate::subdaily::{SubdailyLayer, storm_streams};
        let run = |paths: bool| {
            let land = Params {
                k0: 0.5,
                upper_threshold: 5.0,
                layers: Some(crate::soil::SoilLayers {
                    infiltration_capacity_mm: 150.0,
                    saturation_runoff_share: 0.3,
                    ..crate::soil::SoilLayers::default()
                }),
                ..Params::default()
            };
            let initial = State {
                soil: 60.0,
                ..State::default()
            };
            let params = BasinParams {
                land,
                velocity_ms: 1.5,
            };
            let mut basin = Basin::new(reaches(), params, initial);
            let mut layer =
                SubdailyLayer::new(CascadeParams::default(), vec![true; 3], vec![1.5; 3], 9);
            let down: Vec<_> = reaches().iter().map(|r| r.downstream).collect();
            layer.streams = storm_streams(&down, &[12.0, 8.0, 25.0], 100.0);
            if paths {
                layer.quick = Some(crate::quickflow::QuickPaths::new(
                    vec![1.5; 3],
                    vec![0.01; 3],
                ));
            }
            basin.subdaily = Some(layer);
            let (mut daily, mut ratio) = (Vec::new(), 0.0f64);
            for day in 0..400usize {
                let f = Forcing {
                    precipitation: if day % 7 == 3 { 45.0 } else { 1.0 },
                    temperature: if day < 60 { -2.0 } else { 14.0 },
                    pet: 2.0,
                };
                let d = basin.step(&[f; 3]);
                for (h, q) in d.subdaily.iter().zip(&d.outflow) {
                    let h = h.as_ref().unwrap();
                    assert!(h.flow_m3s.iter().all(|x| *x >= 0.0));
                    assert!(h.peak_m3s >= *q);
                    if paths {
                        let mean = h.flow_m3s.iter().sum::<f64>() / 24.0;
                        assert!((mean - q).abs() < 1e-9 * q.max(1.0), "{mean} {q}");
                    }
                }
                let out = d.subdaily[2].as_ref().unwrap();
                if day % 7 == 3 && day > 100 {
                    ratio = ratio.max(out.peak_m3s / out.daily_m3s.max(1e-9));
                }
                daily.push(d.outflow.clone());
            }
            (daily, ratio)
        };
        let (daily_one, ratio_one) = run(false);
        let (daily_paths, ratio_paths) = run(true);
        assert_eq!(daily_one, daily_paths);
        assert!(
            ratio_paths > 1.3 && ratio_paths > ratio_one,
            "{ratio_paths} {ratio_one}"
        );
    }

    /// Sub-daily nesting: without the layer the basin is the daily model; with it the nested
    /// unit's convective days shed more infiltration excess (the cascade's bursts against the
    /// hourly capacity), its instantaneous peak lies above the daily outflow, the other units
    /// are untouched and the water balance closes.
    #[test]
    fn nested_units_shed_more_storm_runoff_and_keep_the_balance() {
        use crate::rain_cascade::CascadeParams;
        use crate::subdaily::SubdailyLayer;
        let run = |nested: Option<Vec<bool>>| {
            let land = Params {
                layers: Some(crate::soil::SoilLayers {
                    infiltration_capacity_mm: 150.0,
                    ..crate::soil::SoilLayers::default()
                }),
                ..Params::default()
            };
            let mut basin = Basin::new(
                reaches(),
                BasinParams {
                    land,
                    velocity_ms: 0.8,
                },
                State {
                    soil: 60.0,
                    ..State::default()
                },
            );
            if let Some(n) = nested {
                basin.subdaily = Some(SubdailyLayer::new(
                    CascadeParams::default(),
                    n,
                    vec![1.5; 3],
                    9,
                ));
            }
            let start = basin.storage_mm();
            let (mut p, mut et, mut q) = (0.0, 0.0, 0.0);
            let mut peaks = Vec::new();
            for day in 0..400usize {
                // Summer storms: a heavy day every week.
                let forcing: Vec<Forcing> = (0..3)
                    .map(|_| Forcing {
                        precipitation: if day % 7 == 3 { 45.0 } else { 1.0 },
                        temperature: 18.0,
                        pet: 3.0,
                    })
                    .collect();
                let d = basin.step(&forcing);
                p += d.precipitation;
                et += d.evapotranspiration;
                q += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
                if let Some(Some(h)) = d.subdaily.first() {
                    assert!(h.peak_m3s >= h.daily_m3s - 1e-12);
                    peaks.push(h.peak_m3s / h.daily_m3s.max(1e-9));
                }
            }
            let error = start + p - et - q - basin.storage_mm();
            assert!(error.abs() < 1e-6, "balance error {error} mm");
            (q, peaks, basin.columns[1].soil)
        };
        let (q_daily, none, soil1_daily) = run(None);
        assert!(none.is_empty());
        let (q_nested, peaks, soil1_nested) = run(Some(vec![true, false, false]));
        assert!(q_nested > q_daily, "{q_nested} {q_daily}");
        assert!(peaks.iter().any(|r| *r > 1.2), "{peaks:?}");
        // Unit 1 is not nested: its soil follows the daily model exactly.
        assert_eq!(soil1_daily, soil1_nested);
    }

    #[test]
    fn zoned_aquifer_with_one_zone_equals_the_spatial_one() {
        let r = reaches();
        let geometry: Vec<UnitGeometry> = (0..3)
            .map(|i| UnitGeometry {
                mean_elevation_m: 700.0 - 50.0 * i as f64,
                outlet_elevation_m: 500.0 - 40.0 * i as f64,
            })
            .collect();
        let p = AquiferParams {
            conductivity_ms: 2e-5,
            specific_yield: 0.12,
            thickness_m: 40.0,
            drain_time_days: 90.0,
        };
        let pattern = AquiferPattern {
            log10_conductivity_ms: vec![-4.0, -5.5, -6.0],
            porosity: vec![0.2, 0.05, 0.1],
            specific_yield_range: None,
        };
        let a = build_aquifer_spatial(&r, &geometry, Vec::new(), &p, &pattern);
        let b = build_aquifer_zoned(
            &r,
            &geometry,
            Vec::new(),
            std::slice::from_ref(&p),
            &[0, 0, 0],
            Some(&pattern),
            &[],
        );
        for (x, y) in a.cells.iter().zip(&b.cells) {
            assert!((x.conductivity_ms - y.conductivity_ms).abs() <= 1e-12 * x.conductivity_ms);
            assert!((x.specific_yield - y.specific_yield).abs() < 1e-12);
            assert_eq!(x.bottom_m, y.bottom_m);
        }
        // Two zones: each zone's cells keep their own thickness and level.
        let q = AquiferParams {
            thickness_m: 10.0,
            ..p.clone()
        };
        let c = build_aquifer_zoned(&r, &geometry, Vec::new(), &[p, q], &[0, 0, 1], None, &[]);
        assert_eq!(c.cells[2].bottom_m, c.cells[2].drain_m - 10.0);
        assert_eq!(c.cells[0].bottom_m, c.cells[0].drain_m - 40.0);
    }

    /// With the level of its calibration catchment, a donor's unit keeps its aquifer whatever
    /// other units take or leave the set (the coupling of `docs/validation.md`, Krems at Imbach);
    /// without a level the mean over the units served moves it.
    #[test]
    fn zoned_aquifer_level_decouples_a_donor_from_the_units_it_serves() {
        let r = reaches();
        let geometry: Vec<UnitGeometry> = (0..3)
            .map(|i| UnitGeometry {
                mean_elevation_m: 700.0 - 50.0 * i as f64,
                outlet_elevation_m: 500.0 - 40.0 * i as f64,
            })
            .collect();
        let p = AquiferParams {
            conductivity_ms: 2e-5,
            specific_yield: 0.12,
            thickness_m: 40.0,
            drain_time_days: 90.0,
        };
        let q = AquiferParams {
            conductivity_ms: 1e-6,
            ..p.clone()
        };
        let pattern = AquiferPattern {
            log10_conductivity_ms: vec![-4.0, -5.5, -6.0],
            porosity: vec![0.2, 0.05, 0.1],
            specific_yield_range: None,
        };
        let level = PatternLevel {
            log10_conductivity_ms: -5.0,
            porosity: 0.1,
            log10_range: None,
            porosity_range: None,
        };
        let build = |zone: &[usize], levels: &[Option<PatternLevel>]| {
            build_aquifer_zoned(
                &r,
                &geometry,
                Vec::new(),
                &[p.clone(), q.clone()],
                zone,
                Some(&pattern),
                levels,
            )
        };
        let (a, b) = (
            build(&[0, 0, 1], &[Some(level), None]),
            build(&[0, 1, 1], &[Some(level), None]),
        );
        assert_eq!(a.cells[0].conductivity_ms, b.cells[0].conductivity_ms);
        assert_eq!(a.cells[0].specific_yield, b.cells[0].specific_yield);
        assert!((a.cells[0].conductivity_ms - 2e-5 * 10.0).abs() < 1e-15);
        assert!((a.cells[0].specific_yield - 0.24).abs() < 1e-12);
        let (c, d) = (build(&[0, 0, 1], &[]), build(&[0, 1, 1], &[]));
        assert_ne!(c.cells[0].conductivity_ms, d.cells[0].conductivity_ms);
    }

    /// A unit whose lithology lies outside the range of the donor's calibration catchment takes
    /// the value at the edge of that range.
    #[test]
    fn pattern_values_outside_the_calibrated_range_are_held_at_its_edge() {
        let p = AquiferParams {
            conductivity_ms: 1e-4,
            specific_yield: 0.1,
            thickness_m: 10.0,
            drain_time_days: 30.0,
        };
        let pattern = AquiferPattern {
            log10_conductivity_ms: vec![-3.0, -7.5],
            porosity: vec![0.25, 0.02],
            specific_yield_range: None,
        };
        let level = PatternLevel {
            log10_conductivity_ms: -7.7,
            porosity: 0.015,
            log10_range: Some((-8.0, -7.0)),
            porosity_range: Some((0.01, 0.03)),
        };
        let (k, y) = pattern.unit_values(0, &p, Some(level));
        assert!((k - 1e-4 * 10f64.powf(0.7)).abs() < 1e-12);
        assert!((y - 0.1 * 0.03 / 0.015).abs() < 1e-12);
        let (k, _) = pattern.unit_values(1, &p, Some(level));
        assert!((k - 1e-4 * 10f64.powf(0.2)).abs() < 1e-12);
    }

    /// Whatever set a unit takes, its specific yield stays within the published range of its own
    /// lithology: a set calibrated on crystalline rock with a high level does not give a gravel
    /// unit or a granite unit more (or less) than their rocks hold, while values within the range
    /// are unchanged; the mean range over a catchment bounds the calibrated level.
    #[test]
    fn specific_yield_stays_within_the_range_of_the_units_lithology() {
        let r = reaches();
        let geometry: Vec<UnitGeometry> = (0..3)
            .map(|i| UnitGeometry {
                mean_elevation_m: 700.0 - 50.0 * i as f64,
                outlet_elevation_m: 500.0 - 40.0 * i as f64,
            })
            .collect();
        // Units: gravel (0.20, range 0.10 to 0.30), granite (0.01, 0.005 to 0.05), uncovered.
        let pattern = AquiferPattern {
            log10_conductivity_ms: vec![-3.0, -8.0, f64::NAN],
            porosity: vec![0.2, 0.01, f64::NAN],
            specific_yield_range: Some(vec![(0.1, 0.3), (0.005, 0.05), (f64::NAN, f64::NAN)]),
        };
        let set = |sy: f64| AquiferParams {
            conductivity_ms: 1e-5,
            specific_yield: sy,
            thickness_m: 30.0,
            drain_time_days: 60.0,
        };
        // Level of a granite catchment (0.01): a calibrated 0.15 would give the gravel unit 3.0 and
        // the granite unit 0.15; both are held at the top of their ranges.
        let granite = PatternLevel {
            log10_conductivity_ms: -8.0,
            porosity: 0.01,
            log10_range: None,
            porosity_range: None,
        };
        let build = |sy: f64| {
            build_aquifer_zoned(
                &r,
                &geometry,
                Vec::new(),
                &[set(sy)],
                &[0, 0, 0],
                Some(&pattern),
                &[Some(granite)],
            )
        };
        let high = build(0.15);
        assert!((high.cells[0].specific_yield - 0.3).abs() < 1e-12);
        assert!((high.cells[1].specific_yield - 0.05).abs() < 1e-12);
        // The uncovered unit takes the set's value.
        assert!((high.cells[2].specific_yield - 0.15).abs() < 1e-12);
        // Within the ranges nothing changes: 0.012 at the granite level gives 0.24 and 0.012.
        let mid = build(0.012);
        assert!((mid.cells[0].specific_yield - 0.24).abs() < 1e-12);
        assert!((mid.cells[1].specific_yield - 0.012).abs() < 1e-12);
        // The drain conductance follows the held value (the recession time stays the set's).
        let c = &high.cells[1];
        assert!(
            (c.drain_conductance_m2s - c.specific_yield * c.area_m2 / (60.0 * 86_400.0)).abs()
                < 1e-12
        );
        // The bounds of a level over the covered units: area means of their ranges.
        let area: Vec<f64> = r.iter().map(|x| x.area_km2).collect();
        let (lo, hi) = pattern.mean_specific_yield_range(&area, |_| true).unwrap();
        let w = area[0] + area[1];
        assert!((lo - (0.1 * area[0] + 0.005 * area[1]) / w).abs() < 1e-12);
        assert!((hi - (0.3 * area[0] + 0.05 * area[1]) / w).abs() < 1e-12);
        assert_eq!(pattern.mean_specific_yield_range(&area, |i| i == 2), None);
    }

    /// A unit the map does not cover (abroad) takes the calibrated values of its set, and the
    /// level of the others is the mean over the covered units only.
    #[test]
    fn units_outside_the_map_take_the_calibrated_values() {
        let r = reaches();
        let geometry: Vec<UnitGeometry> = (0..3)
            .map(|i| UnitGeometry {
                mean_elevation_m: 700.0 - 50.0 * i as f64,
                outlet_elevation_m: 500.0 - 40.0 * i as f64,
            })
            .collect();
        let p = AquiferParams {
            conductivity_ms: 2e-5,
            specific_yield: 0.12,
            thickness_m: 40.0,
            drain_time_days: 90.0,
        };
        let pattern = AquiferPattern {
            log10_conductivity_ms: vec![-4.0, -6.0, f64::NAN],
            porosity: vec![0.2, 0.1, f64::NAN],
            specific_yield_range: None,
        };
        let a = build_aquifer_spatial(&r, &geometry, Vec::new(), &p, &pattern);
        assert_eq!(a.cells[2].conductivity_ms, 2e-5);
        assert_eq!(a.cells[2].specific_yield, 0.12);
        // Units 0 and 1 (12 and 8 km2): level log10 K -4.8, porosity 0.16.
        let expect = 2e-5 * 10f64.powf(-4.0 + 4.8);
        assert!((a.cells[0].conductivity_ms - expect).abs() < 1e-12 * expect);
        assert!((a.cells[1].specific_yield - 0.12 * 0.1 / 0.16).abs() < 1e-12);
        assert!(
            a.cells
                .iter()
                .all(|c| c.conductivity_ms.is_finite() && c.specific_yield.is_finite())
        );
    }

    #[test]
    fn basin_water_balance_closes() {
        let params = BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        };
        let mut basin = Basin::new(
            reaches(),
            params,
            State {
                soil: 60.0,
                ..State::default()
            },
        );
        let start = basin.storage_mm();
        let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
        for day in 0..1500 {
            let t = 6.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
            let forcing: Vec<Forcing> = (0..3)
                .map(|u| Forcing {
                    precipitation: ((day + u) % 4) as f64 * 3.0,
                    temperature: t - u as f64,
                    pet: 1.5,
                })
                .collect();
            let d = basin.step(&forcing);
            p += d.precipitation;
            et += d.evapotranspiration;
            q_out += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
        }
        let error = start + p - et - q_out - basin.storage_mm();
        assert!(error.abs() < 1e-6, "balance error {error} mm");
    }

    /// Field drains move percolation to the river: the balance closes, more water leaves on rainy
    /// days and less is stored in the lower zone.
    #[test]
    fn field_drains_keep_the_balance_and_speed_up_runoff() {
        let run = |drained: f64| {
            let mut basin = Basin::new(
                reaches(),
                BasinParams {
                    land: Params::default(),
                    velocity_ms: 0.8,
                },
                State {
                    soil: 60.0,
                    ..State::default()
                },
            );
            basin.drainage = vec![drained; 3];
            basin.drain_capture = 0.5;
            let start = basin.storage_mm();
            let (mut p, mut et, mut q_out, mut wet_q) = (0.0, 0.0, 0.0, 0.0);
            for day in 0..1500 {
                let t = 6.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
                let forcing: Vec<Forcing> = (0..3)
                    .map(|u| Forcing {
                        precipitation: ((day + u) % 4) as f64 * 3.0,
                        temperature: t - u as f64,
                        pet: 1.5,
                    })
                    .collect();
                let d = basin.step(&forcing);
                p += d.precipitation;
                et += d.evapotranspiration;
                let q = d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
                q_out += q;
                if day % 4 == 3 {
                    wet_q += q;
                }
            }
            let error = start + p - et - q_out - basin.storage_mm();
            assert!(error.abs() < 1e-6, "balance error {error} mm");
            (wet_q, basin.columns[0].lower)
        };
        let (plain_wet, plain_lower) = run(0.0);
        let (drained_wet, drained_lower) = run(0.6);
        assert!(drained_wet > plain_wet);
        assert!(drained_lower < plain_lower);
    }

    /// The observed spin-up runs the same cycles as the plain one, reports every day of every
    /// cycle and, at the end of each, the relative storage change that decides convergence.
    #[test]
    fn observed_spin_up_reports_days_and_cycles_and_changes_nothing() {
        let make = || {
            Basin::new(
                reaches(),
                BasinParams {
                    land: Params::default(),
                    velocity_ms: 0.8,
                },
                State {
                    soil: 5.0,
                    ..State::default()
                },
            )
        };
        let cycle: Vec<Vec<Forcing>> = (0..120)
            .map(|day| {
                (0..3)
                    .map(|u| Forcing {
                        precipitation: ((day + u) % 5) as f64 * 2.0,
                        temperature: 8.0,
                        pet: 1.2,
                    })
                    .collect()
            })
            .collect();
        let mut plain = make();
        let n = plain.spin_up(&cycle, 0.01, 40);
        let mut observed = make();
        let mut steps = Vec::new();
        let m = observed.spin_up_observed(&cycle, 0.01, 40, &mut |s| steps.push(s));
        assert_eq!(n, m);
        let n = n.cycles;
        assert!(n > 1, "the test needs several cycles, got {n}");
        assert_eq!(plain.storage_mm(), observed.storage_mm());
        assert_eq!(steps.len(), n * (cycle.len() + 1));
        let ends: Vec<f64> = steps.iter().filter_map(|s| s.change).collect();
        assert_eq!(ends.len(), n);
        assert!(*ends.last().unwrap() <= 0.01);
        assert!(ends[..n - 1].iter().all(|c| *c > 0.01));
        assert!(steps.iter().all(|s| s.days == cycle.len() && s.day >= 1));
    }

    /// Frozen ground in a basin: the switch changes the outflow when the ground freezes, the
    /// water balance still closes, the frozen fraction is reported per unit, and with the
    /// routine off (or never triggered) the outflow is bit-identical.
    #[test]
    fn frozen_ground_in_a_basin() {
        let run = |frost: Option<land::FrostParams>| {
            let params = BasinParams {
                land: Params {
                    frost,
                    ..Params::default()
                },
                velocity_ms: 0.8,
            };
            let mut basin = Basin::new(
                reaches(),
                params,
                State {
                    soil: 60.0,
                    ..State::default()
                },
            );
            let start = basin.storage_mm();
            let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
            let (mut outflow, mut frozen_max) = (Vec::new(), 0.0f64);
            for day in 0..1500 {
                let t = -2.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos()
                    + 9.0 * (day as f64 / 9.0 * std::f64::consts::TAU).sin();
                let forcing: Vec<Forcing> = (0..3)
                    .map(|u| Forcing {
                        precipitation: ((day + u) % 4) as f64 * 3.0,
                        temperature: t - u as f64,
                        pet: 1.5,
                    })
                    .collect();
                let d = basin.step(&forcing);
                p += d.precipitation;
                et += d.evapotranspiration;
                q_out += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
                outflow.push(d.outflow[2]);
                assert!(d.frozen_fraction.is_empty() == basin.params.land.frost.is_none());
                frozen_max = d.frozen_fraction.iter().fold(frozen_max, |m, &v| m.max(v));
            }
            let error = start + p - et - q_out - basin.storage_mm();
            assert!(error.abs() < 1e-6, "balance error {error} mm");
            (outflow, frozen_max)
        };
        let (off, none) = run(None);
        let (never, _) = run(Some(land::FrostParams {
            thawed_below: 1e30,
            frozen_above: 2e30,
            ..land::FrostParams::default()
        }));
        let (on, frozen) = run(Some(land::FrostParams::default()));
        assert_eq!(none, 0.0);
        assert_eq!(off, never, "routine never triggered must not change a bit");
        assert!(frozen > 0.5, "the ground must freeze: {frozen}");
        assert_ne!(off, on);
    }

    /// The diagnostic index leaves the hydrology bit-identical and, while the routine is off,
    /// reports the same index and fraction that the routine reports when it is on (the snow
    /// store does not depend on frost).
    #[test]
    fn frost_diagnostic_is_read_only_and_matches_the_routine() {
        let make = |frost: Option<land::FrostParams>, diagnostic: bool| {
            let params = BasinParams {
                land: Params {
                    frost,
                    ..Params::default()
                },
                velocity_ms: 0.8,
            };
            let basin = Basin::new(reaches(), params, State::default());
            if diagnostic {
                basin.with_frost_diagnostic(land::FrostParams::default())
            } else {
                basin
            }
        };
        let forcing = |day: usize| -> Vec<Forcing> {
            let t = -2.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
            (0..3)
                .map(|u| Forcing {
                    precipitation: ((day + u) % 4) as f64 * 3.0,
                    temperature: t - u as f64,
                    pet: 1.5,
                })
                .collect()
        };
        let (mut plain, mut diag) = (make(None, false), make(None, true));
        let mut routine = make(Some(land::FrostParams::default()), false);
        let mut frozen_days = 0;
        for day in 0..1000 {
            let f = forcing(day);
            let (a, b, c) = (plain.step(&f), diag.step(&f), routine.step(&f));
            assert!(a.frozen_fraction.is_empty());
            assert_eq!(a.outflow, b.outflow, "diagnostic must not change a bit");
            // Frozen ground changes the soil, not the snow store that drives the index.
            assert_eq!(b.frost_index, c.frost_index);
            assert_eq!(b.frozen_fraction, c.frozen_fraction);
            if b.frozen_fraction.iter().any(|&v| v > 0.5) {
                frozen_days += 1;
            }
            assert_eq!(b.frozen_fraction.len(), 3);
            assert_eq!(b.frost_index.len(), 3);
        }
        assert!(frozen_days > 20, "the diagnostic must report frozen ground");
    }

    /// A basin whose upland units sit on thick, permeable aquifers hundreds of metres above the
    /// valley unit (the country model's 10 km units with the Traun and Opponitz sets).
    fn thick_upland_basin() -> Basin {
        let params = BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        };
        let geometry = [(1500.0, 1300.0), (1400.0, 1150.0), (700.0, 500.0)]
            .map(|(mean, outlet)| UnitGeometry {
                mean_elevation_m: mean,
                outlet_elevation_m: outlet,
            })
            .to_vec();
        let links = vec![
            Link {
                a: 0,
                b: 2,
                width_m: 4000.0,
                distance_m: 4000.0,
            },
            Link {
                a: 1,
                b: 2,
                width_m: 3000.0,
                distance_m: 3500.0,
            },
        ];
        let aq = AquiferParams {
            conductivity_ms: 3e-6,
            specific_yield: 0.2,
            thickness_m: 170.0,
            drain_time_days: 30.0,
        };
        Basin::new(
            reaches(),
            params,
            State {
                soil: 60.0,
                ..State::default()
            },
        )
        .with_aquifer(build_aquifer(&reaches(), &geometry, links, &aq))
    }

    fn year_of_forcing() -> Vec<Vec<Forcing>> {
        (0..365)
            .map(|day| {
                let t = 6.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
                (0..3)
                    .map(|u| Forcing {
                        precipitation: ((day + u) % 4) as f64 * 3.0,
                        temperature: t - u as f64,
                        pet: 1.5,
                    })
                    .collect()
            })
            .collect()
    }

    /// The spin-up starts the aquifer from a steady state and converges in a few cycles; the
    /// next cycle closes its water balance and keeps the active storage within the tolerance.
    /// Started from the drain levels without the steady state, the same aquifer drains for
    /// decades.
    #[test]
    fn spin_up_starts_thick_aquifers_from_a_steady_state() {
        let forcing = year_of_forcing();
        let mut cold = thick_upland_basin();
        for _ in 0..20 {
            for day in &forcing {
                cold.step(day);
            }
        }
        let before = cold.storage_mm();
        for day in &forcing {
            cold.step(day);
        }
        assert!(
            before - cold.storage_mm() > 20.0,
            "the cold start should still drain after 20 years: {} mm",
            before - cold.storage_mm()
        );

        let mut basin = thick_upland_basin();
        let s = basin.spin_up(&forcing, 0.01, 40);
        assert!(s.converged && s.cycles <= 6, "{s:?}");
        assert!(s.steady_starts >= 1);
        assert!(s.steady.is_some_and(|st| st.converged), "{s:?}");
        let active = |b: &Basin| b.storage_mm() - s.reference_storage_mm;
        let start = basin.storage_mm();
        let start_active = active(&basin);
        let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
        for day in &forcing {
            let d = basin.step(day);
            p += d.precipitation;
            et += d.evapotranspiration;
            q_out += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
        }
        let error = start + p - et - q_out - basin.storage_mm();
        assert!(error.abs() < 1e-4, "balance error {error} mm");
        let drift = active(&basin) - start_active;
        assert!(
            drift.abs() < 0.01 * start_active.abs(),
            "drift {drift} mm of {start_active} mm"
        );
    }

    /// With Muskingum-Cunge routing switched on, the spin-up sets the large reaches' reference
    /// discharge to their mean outflow of the last cycle; the small ones stay linear reservoirs.
    #[test]
    fn spin_up_sets_the_channel_reference_discharge() {
        let forcing = year_of_forcing();
        let mut basin = thick_upland_basin();
        let outlet = [1300.0, 1150.0, 500.0];
        // Only the outlet reach (25 km2 upstream) is large.
        basin.river.set_channel_routing(Some(20.0), &outlet);
        basin.spin_up(&forcing, 0.01, 40);
        let channel = basin.river.channel.clone().expect("channel routing");
        assert_eq!(channel.large, vec![false, false, true]);
        assert!(channel.reaches[2].is_some() && channel.reaches[0].is_none());
        let mean: f64 = forcing
            .iter()
            .map(|day| basin.step(day).outflow[2])
            .sum::<f64>()
            / forcing.len() as f64;
        let reference = channel.reference_m3s[2];
        assert!(
            (reference - mean).abs() < 0.05 * mean,
            "reference {reference}, mean {mean}"
        );
    }

    /// The spin-up rewinds the boundary-inflow series with the calendar: the first day after it
    /// takes the series' first value again.
    #[test]
    fn spin_up_rewinds_boundary_inflows() {
        use crate::boundary::{BoundaryInflow, BoundaryKind};
        let series: Vec<f64> = (0..800).map(|d| d as f64).collect();
        let doy: Vec<u32> = (0..800).map(|d| (d % 365 + 1) as u32).collect();
        let inflow = BoundaryInflow::from_series("in", BoundaryKind::Observed, 0, &series, &doy);
        let mut basin = thick_upland_basin().with_boundary(BoundaryInflows::new(vec![inflow]));
        basin.spin_up(&year_of_forcing(), 0.01, 5);
        assert_eq!(basin.boundary.as_ref().map(BoundaryInflows::day), Some(0));
    }

    #[test]
    fn basin_with_aquifer_and_karst_conserves_water() {
        let params = BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        };
        let geometry = vec![
            UnitGeometry {
                mean_elevation_m: 900.0,
                outlet_elevation_m: 700.0,
            },
            UnitGeometry {
                mean_elevation_m: 850.0,
                outlet_elevation_m: 650.0,
            },
            UnitGeometry {
                mean_elevation_m: 700.0,
                outlet_elevation_m: 600.0,
            },
        ];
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
        let aq = AquiferParams {
            conductivity_ms: 1e-4,
            specific_yield: 0.05,
            thickness_m: 50.0,
            drain_time_days: 60.0,
        };
        let aquifer = build_aquifer(&reaches(), &geometry, links, &aq);
        let mut basin = Basin::new(
            reaches(),
            params,
            State {
                soil: 60.0,
                ..State::default()
            },
        )
        .with_aquifer(aquifer);
        let start = basin.storage_mm();
        let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
        for day in 0..1500 {
            let t = 6.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
            let forcing: Vec<Forcing> = (0..3)
                .map(|u| Forcing {
                    precipitation: ((day + u) % 4) as f64 * 4.0,
                    temperature: t - u as f64,
                    pet: 1.5,
                })
                .collect();
            let d = basin.step(&forcing);
            p += d.precipitation;
            et += d.evapotranspiration;
            q_out += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
        }
        let error = start + p - et - q_out - basin.storage_mm();
        assert!(error.abs() < 1e-4, "balance error {error} mm");
        assert!(basin.columns.iter().all(|c| c.lower == 0.0));
    }

    #[test]
    fn river_aware_seniority_conserves_water_and_reduces_undelivered_water() {
        use crate::water_use::allocate::{EnvFlow, Model, NodeDemand, Sector};
        let run = |river_aware: bool| {
            let source = |reach| Source {
                kind: SourceKind::River { reach },
                available_m3d: 0.0,
                capacity_m3d: f64::INFINITY,
                reserved_m3d: 0.0,
                mean_flow_m3d: 8_000.0,
            };
            let user = |reach: usize, m3d: f64, seniority: u32| {
                Node::new(
                    vec![NodeDemand {
                        sector: Sector::Agriculture,
                        demand_m3d: m3d,
                        consumptive_fraction: 0.6,
                        public: false,
                        permit_m3d: None,
                        seniority,
                    }],
                    vec![allocate::Link {
                        source: reach,
                        max_m3d: f64::INFINITY,
                    }],
                )
            };
            let mut senior = user(2, 9_000.0, 1850);
            senior.return_reach = Some(2);
            let mut junior = user(0, 9_000.0, 1950);
            junior.return_reach = Some(0);
            let law = Law {
                model: Model::Seniority,
                enforce_permits: false,
                env_flow: EnvFlow::FractionOfMean(0.1),
            };
            let mut water = WaterSystem::new(
                vec![source(0), source(1), source(2)],
                vec![senior, junior],
                law,
            );
            water.river_aware = river_aware;
            let params = BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            };
            let mut basin = Basin::new(
                reaches(),
                params,
                State {
                    soil: 60.0,
                    ..State::default()
                },
            )
            .with_water(water);
            let m3_per_mm = 25.0 * 1000.0;
            let start = basin.storage_mm();
            let (mut balance, mut deficit, mut calls) = (0.0, 0.0, 0);
            for day in 0..1500 {
                let t = 6.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
                let forcing: Vec<Forcing> = (0..3)
                    .map(|u| Forcing {
                        precipitation: ((day + u) % 7) as f64 * 1.0,
                        temperature: t - u as f64,
                        pet: 2.0,
                    })
                    .collect();
                let d = basin.step(&forcing);
                balance += d.precipitation - d.evapotranspiration
                    + (d.returns_decided_m3 - d.withdrawn_m3 - d.outflow[2] * 86_400.0) / m3_per_mm;
                deficit += d.supply_deficit_m3;
                calls += d.river_calls.len();
            }
            let error = start + balance - basin.storage_mm();
            assert!(error.abs() < 1e-4, "balance error {error} mm");
            (deficit, calls)
        };
        let (deficit_aware, calls) = run(true);
        let (deficit_plain, calls_plain) = run(false);
        assert_eq!(calls_plain, 0);
        assert!(calls > 0, "the senior right at the outlet never called");
        assert!(
            deficit_aware < deficit_plain,
            "river-aware allocation should leave less undelivered water: {deficit_aware} vs {deficit_plain}"
        );
    }

    /// Works with intakes and wells of their own: they take less than the river has, their water comes back a day later,
    /// and the balance of the basin closes.
    #[test]
    fn works_with_their_own_water_keep_the_balance() {
        use crate::water_use::allocate::{EnvFlow, Sector};
        use crate::water_use::works::WorksDemand;
        let run = |m3d: f64| {
            let law = Law {
                model: Model::Proportional,
                enforce_permits: false,
                env_flow: EnvFlow::Off,
            };
            let mut water = WaterSystem::new(Vec::new(), Vec::new(), law);
            let mut works = WorksSystem::new(0.5);
            works.open_season(&[WorksDemand {
                unit: 2,
                sector: Sector::Industry,
                m3d,
                wells_m3d: 0.2 * m3d,
                consumptive: 0.05,
                permit_m3d: None,
                seniority: 0,
                governed: true,
                mean_flow_m3d: 0.0,
            }]);
            water.works = Some(works);
            let params = BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            };
            let initial = State {
                soil: 60.0,
                ..State::default()
            };
            let mut basin = Basin::new(reaches(), params, initial).with_water(water);
            let start = basin.storage_mm();
            let (mut balance, mut out) = (0.0, 0.0);
            for day in 0..1000 {
                let forcing = [Forcing {
                    precipitation: (day % 7) as f64,
                    temperature: 10.0,
                    pet: 2.0,
                }; 3];
                let d = basin.step(&forcing);
                balance += d.precipitation - d.evapotranspiration
                    + (d.returns_decided_m3 - d.withdrawn_m3 - d.outflow[2] * 86_400.0) / 25_000.0;
                out += d.outflow[2] * 86_400.0;
            }
            let error = start + balance - basin.storage_mm();
            assert!(error.abs() < 1e-4, "balance error {error} mm");
            let used = basin.water.as_ref().and_then(|w| w.works.as_ref());
            // With the water that is still in the basin at the end.
            (
                out + basin.storage_mm() * 25_000.0,
                used.expect("works").season()[0],
            )
        };
        let (without, little) = run(1.0);
        let (with, used) = run(5_000.0);
        assert!(used.delivered_m3 > 0.9 * used.requested_m3, "{used:?}");
        // Without an aquifer there are no wells; the river gives all, and only the used up part is missing.
        assert_eq!(used.wells_m3, 0.0);
        let missing = without - with;
        let used_up = 0.05 * (used.delivered_m3 - little.delivered_m3);
        assert!(
            (missing / used_up - 1.0).abs() < 1e-3,
            "{missing} {used_up}"
        );
    }

    #[test]
    fn basin_with_reservoir_and_water_use_conserves_water() {
        use crate::lakes::{
            Bathymetry, ReleasePolicy, Reservoir, ReservoirParams, RuleCurve, Waterbody,
        };
        use crate::water_use::allocate::{EnvFlow, Model, NodeDemand, Sector};
        let params = BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        };
        let geometry = vec![
            UnitGeometry {
                mean_elevation_m: 900.0,
                outlet_elevation_m: 700.0,
            },
            UnitGeometry {
                mean_elevation_m: 850.0,
                outlet_elevation_m: 650.0,
            },
            UnitGeometry {
                mean_elevation_m: 700.0,
                outlet_elevation_m: 600.0,
            },
        ];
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
        let aq = AquiferParams {
            conductivity_ms: 1e-4,
            specific_yield: 0.05,
            thickness_m: 50.0,
            drain_time_days: 60.0,
        };
        let source = |kind| Source {
            kind,
            available_m3d: 0.0,
            capacity_m3d: 20_000.0,
            reserved_m3d: 0.0,
            mean_flow_m3d: 0.0,
        };
        let sources = vec![
            source(SourceKind::River { reach: 2 }),
            source(SourceKind::Reservoir(1)),
            source(SourceKind::Aquifer { cell: 0 }),
        ];
        let demand = |sector, m3d, consumptive, public| NodeDemand {
            sector,
            demand_m3d: m3d,
            consumptive_fraction: consumptive,
            public,
            permit_m3d: None,
            seniority: 0,
        };
        let link = |source| allocate::Link {
            source,
            max_m3d: 50_000.0,
        };
        let mut node = Node::new(
            vec![
                demand(Sector::Household, 6_000.0, 0.2, true),
                demand(Sector::Agriculture, 9_000.0, 0.7, false),
            ],
            vec![link(1), link(0), link(2)],
        );
        node.return_reach = Some(2);
        node.return_cell = Some(2);
        let law = Law {
            model: Model::Proportional,
            enforce_permits: false,
            env_flow: EnvFlow::FractionOfMean(0.1),
        };
        let reservoir = Reservoir::new(
            ReservoirParams {
                capacity_m3: 3.0e6,
                dead_storage_m3: 2.0e5,
                bathymetry: Bathymetry::from_volume_area(3.0e6, 5.0e5, 1.5),
                min_release_m3s: 0.02,
                max_release_m3s: 3.0,
                sedimentation_per_year: 0.0,
                policy: ReleasePolicy::RuleCurve {
                    curve: RuleCurve::constant(0.6),
                    flood_release_days: 15.0,
                    hedging_exponent: 1.0,
                },
            },
            1.0e6,
        );
        let mut basin = Basin::new(
            reaches(),
            params,
            State {
                soil: 60.0,
                ..State::default()
            },
        )
        .with_aquifer(build_aquifer(&reaches(), &geometry, links, &aq))
        .with_water(WaterSystem::new(sources, vec![node], law));
        let mut reservoir = Some(reservoir);
        let m3_per_mm = 25.0 * 1000.0;
        let start = basin.storage_mm();
        let mut balance = 0.0;
        let mut supplied = 0.0;
        for day in 0..1200 {
            // The player builds the dam after 300 days and removes it after 900.
            if day == 300 {
                let added = basin.set_waterbody(1, Waterbody::Reservoir(reservoir.take().unwrap()));
                balance += added / m3_per_mm;
                assert!(basin.land_fraction(1) < 1.0);
            }
            if day == 900 {
                basin.remove_waterbody(1);
                assert_eq!(basin.land_fraction(1), 1.0);
            }
            let t = 6.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
            let forcing: Vec<Forcing> = (0..3)
                .map(|u| Forcing {
                    precipitation: ((day + u) % 4) as f64 * 4.0,
                    temperature: t - u as f64,
                    pet: 2.0,
                })
                .collect();
            let d = basin.step(&forcing);
            balance += d.precipitation - d.evapotranspiration
                + (d.waterbody_precipitation_m3 - d.waterbody_evaporation_m3 - d.withdrawn_m3
                    + d.returns_decided_m3
                    - d.outflow[2] * 86_400.0)
                    / m3_per_mm;
            supplied += d.withdrawn_m3;
        }
        let error = start + balance - basin.storage_mm();
        assert!(error.abs() < 1e-4, "balance error {error} mm");
        assert!(supplied > 0.0, "the water system never withdrew water");
    }

    #[test]
    fn basin_with_energy_balance_snow_conserves_water() {
        use crate::snow::MeltModel;
        for melt in [
            MeltModel::hock_published_snow(),
            MeltModel::pellicciotti_published(),
            MeltModel::EnergyBalance,
        ] {
            let params = BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            };
            let layer = SnowLayer::new(
                SnowParams {
                    melt,
                    ..SnowParams::default()
                },
                vec![47.8; 3],
                vec![900.0, 1400.0, 600.0],
            );
            let mut basin = Basin::new(
                reaches(),
                params,
                State {
                    soil: 60.0,
                    snow: 30.0,
                    ..State::default()
                },
            )
            .with_snow(layer);
            let start = basin.storage_mm();
            let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
            for day in 0..1500 {
                let season = (day as f64 / 365.25 * std::f64::consts::TAU).cos();
                let t = 5.0 - 12.0 * season;
                let forcing: Vec<Forcing> = (0..3)
                    .map(|u| Forcing {
                        precipitation: ((day + u) % 4) as f64 * 4.0,
                        temperature: t - u as f64,
                        pet: 1.5,
                    })
                    .collect();
                let weather: Vec<DailyWeather> = forcing
                    .iter()
                    .map(|f| DailyWeather {
                        precipitation_mm: f.precipitation,
                        t_min_c: f.temperature - 4.0,
                        t_max_c: f.temperature + 4.0,
                        vapour_pressure_kpa: 0.6,
                        solar_radiation_mj: 12.0 - 8.0 * season,
                        wind_2m_ms: 2.0,
                        pressure_kpa: 90.0,
                    })
                    .collect();
                let d = basin.step_weather(&forcing, Some(&weather));
                p += d.precipitation;
                et += d.evapotranspiration;
                q_out += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
            }
            let error = start + p - et - q_out - basin.storage_mm();
            assert!(error.abs() < 1e-6, "balance error {error} mm");
        }
    }

    /// The snow layer with a degree-day melt model, no liquid holding and no refreezing is
    /// the land routine: same partition, corrections, melt and outflow.
    #[test]
    fn degree_day_snow_layer_reproduces_the_land_routine() {
        use crate::snow::MeltModel;
        let land = Params {
            snow_correction: 1.35,
            rain_correction: 1.1,
            degree_day_factor: 3.1,
            t_rain: 1.5,
            t_snow: -2.5,
            t_melt: 0.4,
            ..Params::default()
        };
        let make = || {
            Basin::new(
                reaches(),
                BasinParams {
                    land: land.clone(),
                    velocity_ms: 0.8,
                },
                State {
                    soil: 60.0,
                    snow: 20.0,
                    ..State::default()
                },
            )
        };
        let layer = SnowLayer::new(
            SnowParams {
                melt: MeltModel::DegreeDay {
                    factor: land.degree_day_factor,
                    t_melt: land.t_melt,
                },
                holding: 0.0,
                refreeze_factor: 0.0,
                ..SnowParams::default()
            },
            vec![47.8; 3],
            vec![900.0, 1400.0, 600.0],
        );
        let mut reference = make();
        let mut layered = make().with_snow(layer);
        for day in 0..1500 {
            let season = (day as f64 / 365.25 * std::f64::consts::TAU).cos();
            let forcing: Vec<Forcing> = (0..3)
                .map(|u| Forcing {
                    precipitation: ((day + u) % 4) as f64 * 4.0,
                    // Many days inside the rain/snow transition band.
                    temperature: 1.0 - 9.0 * season + 3.0 * ((day * 7 + u) % 5) as f64 - 6.0,
                    pet: 1.5,
                })
                .collect();
            let weather: Vec<DailyWeather> = forcing
                .iter()
                .map(|f| DailyWeather {
                    precipitation_mm: f.precipitation,
                    t_min_c: f.temperature - 4.0,
                    t_max_c: f.temperature + 4.0,
                    vapour_pressure_kpa: 0.6,
                    solar_radiation_mj: 12.0,
                    wind_2m_ms: 2.0,
                    pressure_kpa: 90.0,
                })
                .collect();
            let a = reference.step(&forcing);
            let b = layered.step_weather(&forcing, Some(&weather));
            for (x, y) in [
                (a.rain, b.rain),
                (a.snowfall, b.snowfall),
                (a.melt, b.melt),
                (a.snow, b.snow),
                (a.runoff, b.runoff),
                (a.outflow[2], b.outflow[2]),
            ] {
                assert!((x - y).abs() < 1e-9, "day {day}: {x} versus {y}");
            }
        }
    }

    /// The nitrogen of the boundary water is in the budget of the basin: what entered left or is
    /// stored (no removal), and the river below carries the concentration of the cut.
    #[test]
    fn boundary_water_brings_its_nutrients() {
        use crate::boundary::{BoundaryInflow, BoundaryInflows, BoundaryKind};
        use crate::quality::river::RiverParams;
        let downstream: Vec<Option<usize>> = reaches().iter().map(|r| r.downstream).collect();
        let river = RiverParams {
            n_velocity: 0.0,
            ..RiverParams::default()
        };
        let mut layer = QualityLayer::new(
            RiverQuality::new(downstream, vec![0.5, 0.6, 0.8], river),
            vec![Loads::default(); 3],
            vec![8.0; 3],
        );
        let water = BoundaryWater {
            n_mg_l: 2.5,
            p_mg_l: 0.05,
        };
        layer.boundary = vec![Some(water), None, None];
        let params = BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        };
        let mut basin = Basin::new(reaches(), params, State::default())
            .with_boundary(BoundaryInflows::new(vec![BoundaryInflow::from_series(
                "cut",
                BoundaryKind::Observed,
                0,
                &[20.0; 60],
                &(1..=60).collect::<Vec<u32>>(),
            )]))
            .with_quality(layer);
        let (mut entered, mut left) = (0.0, 0.0);
        let dry = [Forcing {
            precipitation: 0.0,
            temperature: 10.0,
            pet: 0.0,
        }; 3];
        for _ in 0..60 {
            let d = basin.step(&dry);
            entered += 2.5 * d.boundary_inflow_m3;
            left += d.quality[2].n.outflow;
        }
        let river = &basin.quality.as_ref().unwrap().river;
        let stored = river.total_mass().n_g;
        let waiting: f64 = river.state.iter().map(|s| s.waiting_n_g).sum();
        assert!(entered > 2.0e8);
        assert!((entered - left - stored - waiting).abs() < 1e-6 * entered);
        assert!((basin.concentrations()[2].n - 2.5).abs() < 0.1);
    }

    #[test]
    fn quality_mass_balance_closes_inside_the_basin() {
        use crate::quality::river::RiverParams;
        let params = BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        };
        let downstream: Vec<Option<usize>> = reaches().iter().map(|r| r.downstream).collect();
        let load = Loads {
            bod_g: 5.0e5,
            fc_cfu: 1.0e12,
            tds_g: 2.0e6,
            n_g: 1.0e5,
            p_g: 2.0e4,
        };
        let layer = QualityLayer::new(
            RiverQuality::new(downstream, vec![0.5, 0.6, 0.8], RiverParams::default()),
            vec![load, Loads::default(), load],
            vec![8.0; 3],
        );
        let mut basin = Basin::new(
            reaches(),
            params,
            State {
                soil: 60.0,
                ..State::default()
            },
        )
        .with_quality(layer);
        let (mut added, mut left, mut decayed) = (0.0, 0.0, 0.0);
        for day in 0..400 {
            let t = 8.0 - 10.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
            let forcing: Vec<Forcing> = (0..3)
                .map(|u| Forcing {
                    precipitation: ((day + u) % 3) as f64 * 5.0,
                    temperature: t,
                    pet: 1.0,
                })
                .collect();
            let d = basin.step(&forcing);
            added += 2.0 * load.tds_g;
            left += d.quality[2].tds.outflow;
            decayed += d.quality.iter().map(|q| q.tds.decay).sum::<f64>();
            assert!(
                d.quality
                    .iter()
                    .all(|q| q.bod.residual().abs() < 1e-6 * load.bod_g)
            );
        }
        let stored: f64 = basin
            .quality
            .as_ref()
            .unwrap()
            .river
            .state
            .iter()
            .map(|s| s.mass.tds_g)
            .sum();
        assert!(decayed.abs() < 1e-9, "TDS is conservative");
        assert!(
            (added - left - stored).abs() < 1e-6 * added,
            "TDS balance {}",
            added - left - stored
        );
        assert_eq!(basin.concentrations().len(), 3);
    }

    #[test]
    fn spatial_aquifer_keeps_the_calibrated_mean_and_the_map_pattern() {
        let geometry = vec![
            UnitGeometry {
                mean_elevation_m: 800.0,
                outlet_elevation_m: 600.0
            };
            3
        ];
        let p = AquiferParams {
            conductivity_ms: 1e-4,
            specific_yield: 0.05,
            thickness_m: 30.0,
            drain_time_days: 50.0,
        };
        let pattern = AquiferPattern {
            log10_conductivity_ms: vec![-3.0, -5.0, -4.0],
            porosity: vec![0.3, 0.1, 0.2],
            specific_yield_range: None,
        };
        let aq = build_aquifer_spatial(&reaches(), &geometry, vec![], &p, &pattern);
        let area: Vec<f64> = reaches().iter().map(|r| r.area_km2).collect();
        let total: f64 = area.iter().sum();
        let mean_log: f64 = aq
            .cells
            .iter()
            .zip(&area)
            .map(|(c, a)| c.conductivity_ms.log10() * a)
            .sum::<f64>()
            / total;
        assert!((mean_log - (-4.0)).abs() < 1e-9, "mean log10 K {mean_log}");
        assert!(
            aq.cells[0].conductivity_ms > aq.cells[2].conductivity_ms
                && aq.cells[2].conductivity_ms > aq.cells[1].conductivity_ms
        );
        let mean_sy: f64 = aq
            .cells
            .iter()
            .zip(&area)
            .map(|(c, a)| c.specific_yield * a)
            .sum::<f64>()
            / total;
        assert!((mean_sy - 0.05).abs() < 1e-9);
    }

    fn quality_test_aquifer() -> (Aquifer, Vec<Link>) {
        let geometry = vec![
            UnitGeometry {
                mean_elevation_m: 900.0,
                outlet_elevation_m: 700.0,
            },
            UnitGeometry {
                mean_elevation_m: 850.0,
                outlet_elevation_m: 650.0,
            },
            UnitGeometry {
                mean_elevation_m: 700.0,
                outlet_elevation_m: 600.0,
            },
        ];
        let links = vec![Link {
            a: 0,
            b: 2,
            width_m: 3000.0,
            distance_m: 4000.0,
        }];
        let aq = AquiferParams {
            conductivity_ms: 1e-4,
            specific_yield: 0.05,
            thickness_m: 50.0,
            drain_time_days: 60.0,
        };
        (
            build_aquifer(&reaches(), &geometry, links.clone(), &aq),
            links,
        )
    }

    fn quality_test_forcing(day: usize) -> Vec<Forcing> {
        let t = 6.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
        (0..3)
            .map(|u| Forcing {
                precipitation: ((day + u) % 4) as f64 * 4.0,
                temperature: t - u as f64,
                pet: 1.5,
            })
            .collect()
    }

    /// An infiltration basin on unit 2 takes river water into the aquifer: the water balance
    /// stays closed (the take waits a day in the basin's storage), the cell's head rises and the
    /// river's nitrate enters the aquifer with the water.
    #[test]
    fn managed_recharge_moves_river_water_and_nitrate_into_the_aquifer() {
        use crate::managed_recharge::{RechargeParams, RechargeSite};
        use crate::quality::coupling::GroundwaterParams;
        use crate::quality::river::RiverParams;
        let run = |capacity: f64| {
            let (aquifer, _) = quality_test_aquifer();
            let mut basin = Basin::new(
                reaches(),
                BasinParams {
                    land: Params::default(),
                    velocity_ms: 0.8,
                },
                State {
                    soil: 60.0,
                    ..State::default()
                },
            )
            .with_aquifer(aquifer);
            let downstream: Vec<Option<usize>> = reaches().iter().map(|r| r.downstream).collect();
            let mut layer = QualityLayer::new(
                RiverQuality::new(downstream, vec![0.5, 0.6, 0.8], RiverParams::default()),
                vec![
                    Loads {
                        n_g: 2.0e5,
                        ..Loads::default()
                    };
                    3
                ],
                vec![8.0; 3],
            );
            layer.groundwater = Some(GroundwaterQuality::new(
                GroundwaterParams::default(),
                vec![0.0; 3],
                &[4.0, 6.0, 8.0],
                vec![0.0; 3],
            ));
            basin = basin.with_quality(layer);
            let mut mar = RechargeLayer::new(RechargeParams::default(), 3);
            mar.sites[2] = RechargeSite {
                basin_m3d: capacity,
                ..RechargeSite::default()
            };
            basin.managed_recharge = Some(mar);
            let start = basin.storage_mm();
            let (mut p, mut et, mut q_out, mut taken) = (0.0, 0.0, 0.0, 0.0);
            for day in 0..900 {
                let d = basin.step(&quality_test_forcing(day));
                p += d.precipitation;
                et += d.evapotranspiration;
                q_out += d.outflow[2] * 86_400.0 / (basin.total_area_km2() * 1000.0);
                taken += d
                    .managed_recharge
                    .iter()
                    .map(RechargeFlows::total)
                    .sum::<f64>();
            }
            let error = start + p - et - q_out - basin.storage_mm();
            assert!(error.abs() < 1e-6, "balance error {error} mm");
            let head = basin.aquifer.as_ref().unwrap().head[2];
            let n_cell = basin
                .quality
                .as_ref()
                .unwrap()
                .groundwater
                .as_ref()
                .unwrap()
                .cell[2]
                .nitrate_n_g;
            (taken, head, n_cell)
        };
        let (none, head0, n0) = run(0.0);
        let (taken, head1, n1) = run(20_000.0);
        assert_eq!(none, 0.0);
        assert!(taken > 1.0e6, "{taken}");
        assert!(head1 > head0 + 0.01, "{head1} {head0}");
        assert!(n1 > n0, "{n1} {n0}");
    }

    /// River leakage: an outlet cell drawn 45 m below its river takes river water and the river's
    /// nitrate through its bed; the water balance (with the water in transit) and the nitrogen
    /// in the cell close, and without the riverbed nothing leaks.
    #[test]
    fn a_river_above_its_aquifer_loses_water_and_nitrate_to_it() {
        use crate::quality::coupling::GroundwaterParams;
        use crate::quality::river::RiverParams;
        let run = |leaky: bool| {
            let (mut aquifer, _) = quality_test_aquifer();
            aquifer.head[2] = aquifer.cells[2].drain_m - 45.0;
            let mut basin = Basin::new(
                reaches(),
                BasinParams {
                    land: Params::default(),
                    velocity_ms: 0.8,
                },
                State {
                    soil: 60.0,
                    ..State::default()
                },
            )
            .with_aquifer(aquifer);
            let downstream: Vec<Option<usize>> = reaches().iter().map(|r| r.downstream).collect();
            let mut layer = QualityLayer::new(
                RiverQuality::new(downstream, vec![0.5, 0.6, 0.8], RiverParams::default()),
                vec![
                    Loads {
                        n_g: 2.0e5,
                        ..Loads::default()
                    };
                    3
                ],
                vec![8.0; 3],
            );
            layer.groundwater = Some(GroundwaterQuality::new(
                GroundwaterParams::default(),
                vec![0.0; 3],
                &[4.0, 6.0, 8.0],
                vec![0.0; 3],
            ));
            basin = basin.with_quality(layer);
            if leaky {
                basin = basin.with_river_leakage(LeakageParams {
                    bed_conductivity_ms: 1e-4,
                    bed_thickness_m: 1.0,
                    max_share_of_flow: 0.5,
                    max_head_below_m: 0.0,
                    min_mean_flow_m3s: 0.0,
                });
                basin.set_river_leakage_flow(&[0.2, 0.2, 0.5]);
            }
            let start = basin.storage_mm();
            let (mut p, mut et, mut q_out, mut taken, mut delivered) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for day in 0..400 {
                let d = basin.step(&quality_test_forcing(day));
                p += d.precipitation;
                et += d.evapotranspiration;
                q_out += d.outflow[2] * 86_400.0 / (basin.total_area_km2() * 1000.0);
                taken += d.river_leak_m3;
                delivered += d
                    .aquifer_leak_mm
                    .iter()
                    .zip(reaches())
                    .map(|(mm, r)| mm * r.area_km2 * 1000.0)
                    .sum::<f64>();
                assert!(d.withdrawn_m3.abs() < 1e-6, "leakage is not a water use");
            }
            let error = start + p - et - q_out - basin.storage_mm();
            assert!(error.abs() < 1e-6, "balance error {error} mm");
            let pending = basin
                .river_leakage
                .as_ref()
                .map_or(0.0, RiverLeakage::pending_total_m3);
            assert!((taken - delivered - pending).abs() < 1e-6 * taken.max(1.0));
            let a = basin.aquifer.as_ref().unwrap();
            let head = a.head[2] - a.cells[2].drain_m;
            let n_cell = basin
                .quality
                .as_ref()
                .unwrap()
                .groundwater
                .as_ref()
                .unwrap()
                .cell[2]
                .nitrate_n_g;
            (taken, head, n_cell)
        };
        let (none, head0, n0) = run(false);
        let (taken, head1, n1) = run(true);
        assert_eq!(none, 0.0);
        assert!(taken > 1.0e5, "{taken}");
        assert!(head1 > head0 + 0.5, "{head1} {head0}");
        assert!(n1 > n0, "{n1} {n0}");
    }

    #[test]
    fn groundwater_nitrate_budget_closes_in_the_basin() {
        use crate::quality::coupling::GroundwaterParams;
        use crate::quality::river::RiverParams;
        let params = BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        };
        let (aquifer, _) = quality_test_aquifer();
        let mut basin = Basin::new(
            reaches(),
            params,
            State {
                soil: 60.0,
                ..State::default()
            },
        )
        .with_aquifer(aquifer)
        .with_karst(Karst::new(
            crate::karst::KarstParams::default(),
            vec![0.6, 0.3, 0.0],
        ));
        let downstream: Vec<Option<usize>> = reaches().iter().map(|r| r.downstream).collect();
        let leaching = vec![3.0e4, 2.0e4, 1.0e4];
        let mut layer = QualityLayer::new(
            RiverQuality::new(downstream, vec![0.5, 0.6, 0.8], RiverParams::default()),
            vec![Loads::default(); 3],
            vec![8.0; 3],
        );
        layer.groundwater = Some(GroundwaterQuality::new(
            GroundwaterParams {
                k_denit_per_day: 2e-5,
                vadose_tanks: 3,
            },
            leaching.clone(),
            &[4.0, 6.0, 8.0],
            vec![120.0; 3],
        ));
        basin = basin.with_quality(layer);
        // Warm-up of the hydrology, mean groundwater flows, then spin-up of the quality.
        let mut mean = vec![UnitGroundwater::default(); 3];
        let warm = 2 * 365;
        for day in 0..warm {
            let d = basin.step(&quality_test_forcing(day));
            if day >= warm / 2 {
                for (m, w) in mean.iter_mut().zip(&d.gw_water) {
                    m.karst_share = w.karst_share;
                    m.cell_volume += w.cell_volume / (warm / 2) as f64;
                    m.cell_drain += w.cell_drain / (warm / 2) as f64;
                    m.karst_volume += w.karst_volume / (warm / 2) as f64;
                    m.karst_spring += w.karst_spring / (warm / 2) as f64;
                }
            }
        }
        basin.spin_up_groundwater_quality(&mean);
        let stores = |b: &Basin| {
            let g = b.quality.as_ref().unwrap().groundwater.as_ref().unwrap();
            g.vadose.iter().map(|v| v.total()).sum::<f64>()
                + g.cell.iter().map(|c| c.nitrate_n_g).sum::<f64>()
                + g.karst.iter().map(|c| c.nitrate_n_g).sum::<f64>()
                + g.waiting_cell_n_g.iter().sum::<f64>()
                + g.waiting_karst_n_g.iter().sum::<f64>()
        };
        let start = stores(&basin);
        // Local nitrogen that waits in a reach for local water to carry it.
        let waiting_in_reaches = |b: &Basin| -> f64 {
            b.quality
                .as_ref()
                .unwrap()
                .river
                .state
                .iter()
                .map(|s| s.waiting_n_g)
                .sum()
        };
        let waiting_start = waiting_in_reaches(&basin);
        let (mut leached, mut to_river, mut denit, mut local_in_river) = (0.0, 0.0, 0.0, 0.0);
        for day in 0..1000 {
            let d = basin.step(&quality_test_forcing(day));
            leached += leaching.iter().sum::<f64>();
            to_river += d.groundwater.iter().map(|g| g.to_river.n_g).sum::<f64>();
            denit += d
                .groundwater
                .iter()
                .map(|g| g.cell.nitrate_denitrified + g.karst.nitrate_denitrified)
                .sum::<f64>();
            local_in_river += d.quality.iter().map(|q| q.n.local_load).sum::<f64>();
            assert!(
                d.quality
                    .iter()
                    .all(|q| q.n.residual().abs()
                        < 1e-6 * (1.0 + q.n.local_load + q.n.from_upstream))
            );
        }
        let end = stores(&basin);
        let err = start + leached - to_river - denit - end;
        assert!(err.abs() < 1e-6 * leached, "groundwater N budget {err}");
        // Everything that drained or sprang entered the river reaches as local load, or waits
        // there for local water to carry it.
        let waiting = waiting_in_reaches(&basin) - waiting_start;
        assert!((to_river - local_in_river - waiting).abs() < 1e-6 * to_river);
        assert!(to_river > 0.0);
        // Spun up in steady state: the outflow is close to the leaching (small denitrification).
        assert!(to_river > 0.7 * leached, "{to_river} {leached}");
    }

    /// The mixing volume of the groundwater quality changes the nitrate, never the water: the
    /// discharge, the groundwater flows and the storages of a basin with and without mixing
    /// volumes are identical day by day.
    #[test]
    fn mixing_volume_leaves_the_hydrology_unchanged() {
        use crate::quality::coupling::{GroundwaterParams, mixing_volume_m3};
        use crate::quality::river::RiverParams;
        let build = |mixing: bool| {
            let (aquifer, _) = quality_test_aquifer();
            let basin = Basin::new(
                reaches(),
                BasinParams {
                    land: Params::default(),
                    velocity_ms: 0.8,
                },
                State {
                    soil: 60.0,
                    ..State::default()
                },
            )
            .with_aquifer(aquifer)
            .with_karst(Karst::new(
                crate::karst::KarstParams::default(),
                vec![0.6, 0.3, 0.0],
            ));
            let downstream: Vec<Option<usize>> = reaches().iter().map(|r| r.downstream).collect();
            let mut layer = QualityLayer::new(
                RiverQuality::new(downstream, vec![0.5, 0.6, 0.8], RiverParams::default()),
                vec![Loads::default(); 3],
                vec![8.0; 3],
            );
            let mut g = GroundwaterQuality::new(
                GroundwaterParams {
                    k_denit_per_day: 2e-5,
                    vadose_tanks: 3,
                },
                vec![3.0e4, 2.0e4, 1.0e4],
                &[4.0, 6.0, 8.0],
                vec![120.0; 3],
            );
            g.k_denit_cell = vec![1e-4; 3];
            if mixing {
                g.mixing_m3 = reaches()
                    .iter()
                    .zip([0.6, 0.3, 0.0])
                    .map(|(r, k)| mixing_volume_m3(r.area_km2 * 1e6, k, 1.5))
                    .collect();
            }
            layer.groundwater = Some(g);
            basin.with_quality(layer)
        };
        let (mut a, mut b) = (build(false), build(true));
        let mut mean = vec![UnitGroundwater::default(); 3];
        for day in 0..365 {
            let d = a.step(&quality_test_forcing(day));
            b.step(&quality_test_forcing(day));
            for (m, w) in mean.iter_mut().zip(&d.gw_water) {
                m.karst_share = w.karst_share;
                m.cell_volume += w.cell_volume / 365.0;
                m.cell_drain += w.cell_drain / 365.0;
                m.cell_recharge += w.cell_recharge / 365.0;
                m.karst_volume += w.karst_volume / 365.0;
                m.karst_spring += w.karst_spring / 365.0;
                m.karst_input += w.karst_input / 365.0;
            }
        }
        a.spin_up_groundwater_quality(&mean);
        b.spin_up_groundwater_quality(&mean);
        let mut nitrate_differs = false;
        for day in 365..1500 {
            let (da, db) = (
                a.step(&quality_test_forcing(day)),
                b.step(&quality_test_forcing(day)),
            );
            assert_eq!(da.outflow, db.outflow, "day {day}");
            assert_eq!(da.runoff, db.runoff, "day {day}");
            assert_eq!(da.gw_water, db.gw_water, "day {day}");
            let n = |d: &BasinDay| d.groundwater.iter().map(|g| g.to_river.n_g).sum::<f64>();
            nitrate_differs |= (n(&da) - n(&db)).abs() > 1e-6 * n(&da).max(1.0);
        }
        assert!(nitrate_differs);
    }

    #[test]
    fn lake_quality_on_a_reach_conserves_mass_and_damps_loads() {
        use crate::lakes::{Bathymetry, Lake, LakeParams as WaterLakeParams, Waterbody};
        use crate::quality::river::RiverParams;
        let params = BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        };
        let downstream: Vec<Option<usize>> = reaches().iter().map(|r| r.downstream).collect();
        let pulse = Loads {
            bod_g: 2.0e5,
            fc_cfu: 1.0e12,
            tds_g: 3.0e6,
            n_g: 1.0e5,
            p_g: 4.0e3,
        };
        let mut layer = QualityLayer::new(
            RiverQuality::new(downstream, vec![0.5, 0.6, 0.8], RiverParams::default()),
            vec![Loads::default(); 3],
            vec![8.0; 3],
        );
        let (area, volume) = (4.0e5, 2.0e6);
        layer.lakes[1] = Some(LakeReach::from_geometry(area, volume, 3.0e4, 10.0, 6.0));
        let mut basin = Basin::new(
            reaches(),
            params,
            State {
                soil: 60.0,
                ..State::default()
            },
        )
        .with_quality(layer);
        let bathymetry = Bathymetry::from_volume_area(volume, area, 1.3);
        basin.set_waterbody(
            1,
            Waterbody::Lake(Lake::new(WaterLakeParams {
                bathymetry,
                sill_level_m: 15.0,
                weir_width_m: 6.0,
                weir_coefficient: 1.7,
            })),
        );
        // Load only in reach 0 (upstream of nothing) and reach 1 (inside the lake reach).
        let mut tds_in = 0.0;
        let (mut tds_out, mut p_in, mut p_out_lake) = (0.0, 0.0, 0.0);
        let mut lake_in = 0.0;
        let mut lake_out = 0.0;
        for day in 0..1200 {
            let load = if day % 5 == 0 {
                pulse
            } else {
                Loads::default()
            };
            basin.quality.as_mut().unwrap().loads = vec![load, load, Loads::default()];
            let d = basin.step(&quality_test_forcing(day));
            tds_in += 2.0 * load.tds_g;
            tds_out += d.quality[2].tds.outflow + d.quality[2].tds.abstracted;
            let l = d.lakes[1].expect("lake day");
            assert!(l.p.residual().abs() < 1e-6 * (1.0 + l.p.load_in));
            for b in [l.bod, l.fc, l.tds, l.n] {
                let scale = 1.0 + b.from_upstream + b.decay + b.outflow + b.storage_change.abs();
                assert!(b.residual().abs() < 1e-9 * scale, "{b:?}");
            }
            p_in += l.p.load_in;
            p_out_lake += l.downstream.p_g + l.withdrawn.p_g;
            lake_in += l.tds.from_upstream;
            lake_out += l.downstream.tds_g;
            assert!(
                d.quality.iter().all(|q| q.tds.residual().abs()
                    < 1e-6 * (1.0 + q.tds.from_upstream + q.tds.local_load))
            );
        }
        let q = basin.quality.as_ref().unwrap();
        let stored: f64 = q.river.state.iter().map(|s| s.mass.tds_g).sum::<f64>()
            + q.lakes[1].as_ref().unwrap().mass.tds_g;
        assert!(
            (tds_in - tds_out - stored).abs() < 1e-6 * tds_in,
            "TDS budget {}",
            tds_in - tds_out - stored
        );
        // The lake holds back and smooths: what leaves is less than what came in, in the
        // sense that mass is stored; and the phosphorus leaving is below the load (retention).
        assert!(lake_out <= lake_in + 1e-6 * lake_in + q.lakes[1].as_ref().unwrap().mass.tds_g);
        assert!(p_out_lake < p_in);
        assert!(q.lakes[1].as_ref().unwrap().state.tp_g > 0.0);
    }

    /// A tunnel takes the salt of its water out of the lake: without that the lake kept it, and its concentration grew
    /// without end where the tunnel takes most of the outflow.
    #[test]
    fn a_tunnel_takes_the_solids_of_the_lake_water() {
        use crate::lakes::{Bathymetry, Lake, LakeParams as WaterLakeParams, Waterbody};
        use crate::quality::river::RiverParams;
        let end = |share: f64| {
            let params = BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            };
            let downstream: Vec<Option<usize>> = reaches().iter().map(|r| r.downstream).collect();
            let mut layer = QualityLayer::new(
                RiverQuality::new(downstream, vec![0.5, 0.6, 0.8], RiverParams::default()),
                vec![Loads::default(); 3],
                vec![8.0; 3],
            );
            layer.loads[1].tds_g = 3.0e6;
            let (area, volume) = (4.0e5, 2.0e6);
            layer.lakes[1] = Some(LakeReach::from_geometry(area, volume, 3.0e4, 10.0, 6.0));
            let state = State {
                soil: 60.0,
                ..State::default()
            };
            let mut basin = Basin::new(reaches(), params, state).with_quality(layer);
            basin.set_waterbody(
                1,
                Waterbody::Lake(Lake::new(WaterLakeParams {
                    bathymetry: Bathymetry::from_volume_area(volume, area, 1.3),
                    sill_level_m: 15.0,
                    weir_width_m: 6.0,
                    weir_coefficient: 1.7,
                })),
            );
            basin.river.add_diversion(crate::diversion::Diversion {
                id: "t".into(),
                name: "Tunnel".into(),
                year: 1900,
                from: 1,
                to: 2,
                capacity_m3s: 1000.0,
                share,
            });
            for day in 0..3000 {
                basin.step(&quality_test_forcing(day));
            }
            let lake = basin.quality.as_ref().unwrap().lakes[1].as_ref().unwrap();
            lake.mass.tds_g / basin.river.waterbodies[1].as_ref().unwrap().storage_m3()
        };
        let (without, with) = (end(0.0), end(1.0));
        assert!((with / without - 1.0).abs() < 1e-6, "{without} {with}");
    }

    #[test]
    fn supply_chain_reports_sources_and_tap_water_in_the_basin() {
        use crate::quality::coupling::GroundwaterParams;
        use crate::quality::river::RiverParams;
        use crate::quality::supply::{NodePeople, SupplyParams};
        use crate::water_use::allocate::{EnvFlow, Model, NodeDemand, Sector};
        let params = BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        };
        let (aquifer, _) = quality_test_aquifer();
        let source = |kind| Source {
            kind,
            available_m3d: 0.0,
            capacity_m3d: 20_000.0,
            reserved_m3d: 0.0,
            mean_flow_m3d: 0.0,
        };
        let demand = |public| NodeDemand {
            sector: Sector::Household,
            demand_m3d: 1_000.0,
            consumptive_fraction: 0.1,
            public,
            permit_m3d: None,
            seniority: 0,
        };
        let link = |source| allocate::Link {
            source,
            max_m3d: 50_000.0,
        };
        let mut node = Node::new(vec![demand(true), demand(false)], vec![link(0), link(1)]);
        node.return_reach = Some(2);
        let water = WaterSystem::new(
            vec![
                source(SourceKind::Aquifer { cell: 2 }),
                source(SourceKind::River { reach: 2 }),
            ],
            vec![node],
            Law {
                model: Model::Proportional,
                enforce_permits: false,
                env_flow: EnvFlow::Off,
            },
        );
        let downstream: Vec<Option<usize>> = reaches().iter().map(|r| r.downstream).collect();
        let mut layer = QualityLayer::new(
            RiverQuality::new(downstream, vec![0.5, 0.6, 0.8], RiverParams::default()),
            vec![
                Loads {
                    n_g: 5.0e4,
                    fc_cfu: 1.0e12,
                    ..Loads::default()
                };
                3
            ],
            vec![8.0; 3],
        );
        layer.groundwater = Some(GroundwaterQuality::new(
            GroundwaterParams::default(),
            vec![2.0e4; 3],
            &[5.0; 3],
            vec![100.0; 3],
        ));
        layer.supply = Some(SupplySystem::new(
            SupplyParams::default(),
            vec![NodePeople {
                public: 6_000.0,
                private: 500.0,
                sewer_share: 0.9,
            }],
        ));
        let mut basin = Basin::new(
            reaches(),
            params,
            State {
                soil: 60.0,
                ..State::default()
            },
        )
        .with_aquifer(aquifer)
        .with_water(water)
        .with_quality(layer);
        let mut last = BasinDay::default();
        for day in 0..400 {
            last = basin.step(&quality_test_forcing(day));
            assert_eq!(last.supply.len(), 1);
            let shares: f64 = last.supply[0].shares.iter().map(|s| s.1).sum();
            assert!((shares - 1.0).abs() < 1e-9);
            assert!(last.supply[0].cases > 0.0);
        }
        let report = basin.season_report();
        assert_eq!(report.len(), 1);
        assert_eq!(report[0].days, 400);
        assert!(report[0].cases > 0.0 && report[0].cost_usd >= 0.0);
        // The next season starts from zero.
        assert_eq!(basin.season_report()[0].days, 0);
        assert!(last.supply[0].tap.bacteria <= last.supply[0].raw.bacteria);
    }
}
