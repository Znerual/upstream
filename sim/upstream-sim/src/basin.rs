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

use crate::climate::DailyWeather;
use crate::groundwater::{Aquifer, Cell, Link};
use crate::karst::{self, KarstParams, KarstState};
use crate::lakes;
use crate::land::{self, Forcing, Params, State};
use crate::quality::loads::Loads;
use crate::quality::river::{
    ReachConcentration, ReachDay as QualityDay, ReachWater, ReachWeather, RiverQuality,
};
use crate::river::{Reach, RiverNetwork};
use crate::river::{ReachInput, RiverDay};
use crate::snow::{SnowInput, SnowParams, Snowpack};
use crate::water_use::allocate::{self, Allocation, Law, Model, Node, Source, SourceKind};
use crate::water_use::river_call::{self, RiverCall, RiverGraph};

/// Parameters of the basin model.
#[derive(Clone, Debug, PartialEq)]
pub struct BasinParams {
    pub land: Params,
    /// Mean flow velocity in the river reaches, m/s.
    pub velocity_ms: f64,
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
#[derive(Clone, Debug)]
pub struct Karst {
    pub params: KarstParams,
    /// Karst share of every unit, 0 to 1.
    pub fraction: Vec<f64>,
    /// Store of every unit, mm over the unit's karst area.
    pub states: Vec<KarstState>,
}

impl Karst {
    pub fn new(params: KarstParams, fraction: Vec<f64>) -> Self {
        let states = vec![KarstState::default(); fraction.len()];
        Self {
            params,
            fraction,
            states,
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
#[derive(Clone, Debug)]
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
        }
    }

    /// Return flows decided but not yet delivered, m3.
    pub fn pending_m3(&self) -> f64 {
        self.pending_reach_m3.iter().sum::<f64>() + self.pending_cell_m3.iter().sum::<f64>()
    }
}

/// Snowpacks of a basin with a radiation-aware or energy-balance melt model
/// ([`crate::snow`]), one per unit, replacing the degree-day routine of the land columns
/// when daily weather is given to [`Basin::step_weather`].
#[derive(Clone, Debug)]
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
    land::soil_and_response(p, state, &mut f, sf.outflow, forcing.pet, lower_zone);
    f.evapotranspiration -= sf.vapour;
    state.snow = layer.packs[i].water();
    f
}

/// River water quality ([`crate::quality::river`]) run on the basin's daily water fluxes.
///
/// The caller sets the constituent loads entering every reach each day (`loads`, from
/// population, treatment and agriculture) and the temperature of local inflow
/// (`local_water_temp_c`, about the annual mean air temperature).
#[derive(Clone, Debug)]
pub struct QualityLayer {
    pub river: RiverQuality,
    pub loads: Vec<Loads>,
    pub local_water_temp_c: Vec<f64>,
}

/// Spatial pattern of aquifer properties per unit, from a hydrogeological map: log10
/// hydraulic conductivity (m/s) and porosity (0 to 1).
#[derive(Clone, Debug, PartialEq)]
pub struct AquiferPattern {
    pub log10_conductivity_ms: Vec<f64>,
    pub porosity: Vec<f64>,
}

/// Like [`build_aquifer`], but with per-unit properties: the map's spatial pattern is kept
/// and its area-weighted mean is moved to the calibrated basin value, so calibration
/// tunes one level while the map decides where the aquifer is more or less permeable.
/// Conductivity scales geometrically (log10 offset), specific yield proportionally to
/// porosity.
pub fn build_aquifer_spatial(
    reaches: &[Reach],
    geometry: &[UnitGeometry],
    links: Vec<Link>,
    p: &AquiferParams,
    pattern: &AquiferPattern,
) -> Aquifer {
    let total: f64 = reaches.iter().map(|r| r.area_km2).sum();
    let weighted = |v: &[f64]| {
        v.iter()
            .zip(reaches)
            .map(|(x, r)| x * r.area_km2)
            .sum::<f64>()
            / total
    };
    let mean_log_k = weighted(&pattern.log10_conductivity_ms);
    let mean_porosity = weighted(&pattern.porosity).max(1e-6);
    let mut aquifer = build_aquifer(reaches, geometry, links, p);
    for (i, cell) in aquifer.cells.iter_mut().enumerate() {
        cell.conductivity_ms =
            p.conductivity_ms * 10f64.powf(pattern.log10_conductivity_ms[i] - mean_log_k);
        cell.specific_yield =
            (p.specific_yield * pattern.porosity[i] / mean_porosity).clamp(0.001, 0.5);
        cell.drain_conductance_m2s =
            cell.specific_yield * cell.area_m2 / (p.drain_time_days.max(0.01) * 86_400.0);
    }
    aquifer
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
    /// Karst spring discharge of every unit, mm over its karst area (empty without karst).
    pub spring_mm: Vec<f64>,
    /// Area-weighted basin means of rain, snowfall (after correction), melt and
    /// groundwater recharge (percolation), mm.
    pub rain: f64,
    pub snowfall: f64,
    pub melt: f64,
    pub recharge: f64,
    /// Allocation of the day when a water system is attached.
    pub allocation: Option<Allocation>,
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
    /// River quality balances per reach (empty without a quality layer).
    pub quality: Vec<QualityDay>,
}

/// Basin state.
#[derive(Clone, Debug)]
pub struct Basin {
    pub params: BasinParams,
    pub columns: Vec<State>,
    pub river: RiverNetwork,
    pub aquifer: Option<Aquifer>,
    pub karst: Option<Karst>,
    pub water: Option<WaterSystem>,
    pub snow: Option<SnowLayer>,
    pub quality: Option<QualityLayer>,
    /// Open-water evaporation coefficient on reference evapotranspiration for lakes and
    /// reservoirs ([`lakes::open_water_evaporation_mm`]).
    pub open_water_kc: f64,
    /// Day of year used by reservoir rule curves; advanced by [`Basin::step`].
    pub day_of_year: u32,
    /// Land share of every unit (1 minus the reference area of its water body); land
    /// fluxes and stores count only on this share, so rain on a lake is not counted twice.
    land_fraction: Vec<f64>,
    total_area_km2: f64,
}

impl Basin {
    pub fn new(reaches: Vec<Reach>, params: BasinParams, initial: State) -> Self {
        let n_units = reaches.len();
        let total_area_km2 = reaches.iter().map(|r| r.area_km2).sum();
        let columns = vec![initial; reaches.len()];
        Self {
            params,
            columns,
            river: RiverNetwork::new(reaches),
            aquifer: None,
            karst: None,
            water: None,
            snow: None,
            quality: None,
            open_water_kc: 1.05,
            day_of_year: 1,
            land_fraction: vec![1.0; n_units],
            total_area_km2,
        }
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

    /// Places a lake or reservoir at the outlet of `reach` and takes its reference area out
    /// of the unit's land. Water stored on the flooded land moves into the reach. The water
    /// body's own storage enters the basin as an initial condition: a reservoir built during
    /// a game should start empty and fill from its inflow (returns the water added, m3).
    pub fn set_waterbody(&mut self, reach: usize, body: lakes::Waterbody) -> f64 {
        let added = body.storage_m3();
        let area_m2 = self.river.reaches[reach].area_km2 * 1e6;
        let new_fraction = (1.0 - body.reference_area_m2() / area_m2).clamp(0.05, 1.0);
        let old_fraction = self.land_fraction[reach];
        if new_fraction < old_fraction {
            let flooded_mm = self.columns[reach].total() * (old_fraction - new_fraction);
            self.river.storage[reach] += flooded_mm * self.river.reaches[reach].area_km2 * 1000.0;
        } else {
            scale_state(&mut self.columns[reach], old_fraction / new_fraction);
        }
        self.land_fraction[reach] = new_fraction;
        self.river.set_waterbody(reach, body);
        added
    }

    /// Removes the water body at `reach`: its water is released into the reach and the land
    /// share returns to 1 (land stores are spread over the larger area).
    pub fn remove_waterbody(&mut self, reach: usize) {
        let water = self.river.remove_waterbody(reach);
        self.river.storage[reach] += water;
        scale_state(&mut self.columns[reach], self.land_fraction[reach]);
        self.land_fraction[reach] = 1.0;
    }

    /// Land share of a unit (1 without a water body).
    pub fn land_fraction(&self, unit: usize) -> f64 {
        self.land_fraction[unit]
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

    /// Attaches river water quality.
    pub fn with_quality(mut self, layer: QualityLayer) -> Self {
        assert_eq!(layer.loads.len(), self.columns.len(), "one load per reach");
        self.quality = Some(layer);
        self
    }

    /// Concentrations in every reach at the end of the last step (empty without quality).
    pub fn concentrations(&self) -> Vec<ReachConcentration> {
        self.quality.as_ref().map_or(Vec::new(), |q| {
            (0..self.columns.len())
                .map(|i| q.river.concentration(i, self.river.storage[i].max(1.0)))
                .collect()
        })
    }

    /// Basin area, km2.
    pub fn total_area_km2(&self) -> f64 {
        self.total_area_km2
    }

    /// Runs `forcing` repeatedly until the total storage changes by less than
    /// `tolerance` (relative) between two cycles, at most `max_cycles` times; returns the
    /// number of cycles run. Water below the aquifer drain levels is excluded from the
    /// comparison, because that constant part would hide small changes.
    pub fn spin_up(
        &mut self,
        forcing: &[Vec<Forcing>],
        tolerance: f64,
        max_cycles: usize,
    ) -> usize {
        let start_day = self.day_of_year;
        let active = |b: &Basin| {
            let fixed = b.aquifer.as_ref().map_or(0.0, |a| {
                a.cells
                    .iter()
                    .map(|c| c.specific_yield * c.area_m2 * (c.drain_m - c.bottom_m).max(0.0))
                    .sum::<f64>()
            }) / (b.total_area_km2 * 1000.0);
            b.storage_mm() - fixed
        };
        let mut previous = active(self);
        for cycle in 1..=max_cycles {
            self.day_of_year = start_day;
            for day in forcing {
                self.step(day);
            }
            let now = active(self);
            if (now - previous).abs() <= tolerance * now.abs().max(1e-9) {
                self.day_of_year = start_day;
                return cycle;
            }
            previous = now;
        }
        self.day_of_year = start_day;
        max_cycles
    }

    /// Advances one day; `forcing[i]` belongs to unit `i`.
    pub fn step(&mut self, forcing: &[Forcing]) -> BasinDay {
        self.step_weather(forcing, None)
    }

    /// Advances one day; with `weather` (one entry per unit) and a [`SnowLayer`] attached,
    /// snow is simulated by the snow layer's melt model instead of the degree-day routine.
    pub fn step_weather(
        &mut self,
        forcing: &[Forcing],
        weather: Option<&[DailyWeather]>,
    ) -> BasinDay {
        assert_eq!(forcing.len(), self.columns.len(), "one forcing per unit");
        let mut day = BasinDay::default();
        let mut runoff = Vec::with_capacity(forcing.len());
        let mut recharge = Vec::with_capacity(forcing.len());
        let lower_zone = self.aquifer.is_none();
        let day_of_year = self.day_of_year;
        for (i, (((state, f), reach), &land)) in self
            .columns
            .iter_mut()
            .zip(forcing)
            .zip(&self.river.reaches)
            .zip(&self.land_fraction)
            .enumerate()
        {
            let flux = match (&mut self.snow, weather) {
                (Some(layer), Some(w)) => land_step_with_snow(
                    &self.params.land,
                    layer,
                    i,
                    state,
                    f,
                    &w[i],
                    day_of_year,
                    lower_zone,
                ),
                _ => land::step_with(&self.params.land, state, *f, lower_zone),
            };
            let w = land * reach.area_km2 / self.total_area_km2;
            day.precipitation += w * flux.input();
            day.evapotranspiration += w * flux.evapotranspiration;
            day.runoff += w * flux.runoff();
            day.snow += w * state.snow;
            day.rain += w * flux.rain;
            day.snowfall += w * flux.snowfall;
            day.melt += w * flux.melt;
            day.recharge += w * flux.percolation;
            runoff.push(land * flux.runoff());
            recharge.push(if lower_zone {
                0.0
            } else {
                land * flux.percolation
            });
        }
        if let Some(k) = &mut self.karst {
            for (i, (r, reach)) in recharge.iter_mut().zip(&self.river.reaches).enumerate() {
                let share = k.fraction[i].clamp(0.0, 1.0);
                let w = reach.area_km2 / self.total_area_km2;
                // In karst, water leaving the soil sinks through fissures and shafts instead
                // of running off: fast runoff, interflow and percolation all feed the karst.
                let input = runoff[i] + *r;
                let spring = if share > 0.0 {
                    karst::step(&k.params, &mut k.states[i], input)
                } else {
                    0.0
                };
                day.runoff += w * share * (spring - runoff[i]);
                runoff[i] = (1.0 - share) * runoff[i] + share * spring;
                *r *= 1.0 - share;
                day.spring_mm.push(spring);
            }
        }
        let n = runoff.len();
        let mut inputs: Vec<ReachInput> = forcing
            .iter()
            .map(|f| ReachInput {
                precip_mm: f.precipitation,
                evaporation_mm: lakes::open_water_evaporation_mm(f.pet, self.open_water_kc),
                ..Default::default()
            })
            .collect();
        let mut pumping = vec![0.0; n];
        let mut pumped_actual = 0.0;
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
            for (i, r) in water.pending_cell_m3.iter_mut().enumerate() {
                let m3 = std::mem::take(r);
                recharge[i] += m3 / (self.river.reaches[i].area_km2 * 1000.0);
                day.returned_m3 += m3;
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
            let alloc = match &graph {
                Some(g) => {
                    let out =
                        river_call::allocate_on_river(&water.sources, &water.nodes, &water.law, g);
                    day.river_calls = out.calls;
                    out.allocation
                }
                None => allocate::allocate(&water.sources, &water.nodes, &water.law),
            };
            for (k, kind) in alloc.source_kind.iter().enumerate() {
                let m3 = alloc.source_withdrawal_m3d[k];
                match *kind {
                    SourceKind::River { reach } | SourceKind::Reservoir(reach) => {
                        inputs[reach].withdrawal_m3 += m3;
                    }
                    SourceKind::Spring(unit) => {
                        // Taken at the spring before it reaches the river.
                        let mm = m3 / (self.river.reaches[unit].area_km2 * 1000.0);
                        let taken = mm.min(runoff[unit]);
                        runoff[unit] -= taken;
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
            day.allocation = Some(alloc);
        }
        if let Some(aquifer) = &mut self.aquifer {
            let balance = aquifer.step(&recharge, &pumping, 86_400.0);
            day.withdrawn_m3 += balance.pumping;
            pumped_actual = balance.pumping;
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
        let river: RiverDay =
            self.river
                .step_with(&runoff, self.params.velocity_ms, &inputs, self.day_of_year);
        let river_withdrawn: f64 = river.withdrawn_m3.iter().sum();
        day.withdrawn_m3 += river_withdrawn;
        let pumped_requested: f64 = pumping.iter().sum::<f64>() * 86_400.0;
        let requested_river: f64 = inputs.iter().map(|i| i.withdrawal_m3).sum();
        day.supply_deficit_m3 += (requested_river - river_withdrawn).max(0.0)
            + (pumped_requested - pumped_actual).max(0.0);
        if let Some(q) = &mut self.quality {
            let water: Vec<ReachWater> = (0..n)
                .map(|i| ReachWater {
                    storage_start: river.storage_start_m3[i],
                    storage_end: river.storage_end_m3[i],
                    outflow: river.outflow[i] * 86_400.0,
                    local_inflow: river.local_inflow_m3[i],
                    abstraction: river.withdrawn_m3[i],
                })
                .collect();
            let weather: Vec<ReachWeather> = (0..n)
                .map(|i| ReachWeather {
                    air_temp_c: forcing[i].temperature,
                    // MJ m-2 per day to mean W m-2; a mid-latitude default without weather.
                    solar_w_m2: weather.map_or(150.0, |w| w[i].solar_radiation_mj * 1e6 / 86_400.0),
                    local_water_temp_c: q.local_water_temp_c[i],
                })
                .collect();
            day.quality = q.river.step(&water, &weather, &q.loads);
        }
        day.waterbody_precipitation_m3 = river.precipitation_m3.iter().sum();
        day.waterbody_evaporation_m3 = river.evaporation_m3.iter().sum();
        if let (Some(water), Some(alloc)) = (&mut self.water, &day.allocation) {
            water.last_outflow_m3d = river.outflow.iter().map(|q| q * 86_400.0).collect();
            // Only river intakes (not reservoir releases) are part of the natural-flow
            // correction of tomorrow; never more than the reach actually supplied.
            water.last_withdrawn_m3d = alloc
                .river_withdrawal_m3d(n)
                .iter()
                .zip(&river.withdrawn_m3)
                .map(|(asked, taken)| asked.min(*taken))
                .collect();
            // Return flows follow the water actually delivered: scale them down where the
            // sources could not supply what was allocated.
            let allocated: f64 = alloc.source_withdrawal_m3d.iter().sum();
            let ratio = if allocated > 0.0 {
                ((allocated - day.supply_deficit_m3) / allocated).clamp(0.0, 1.0)
            } else {
                1.0
            };
            for (r, m3) in water
                .pending_reach_m3
                .iter_mut()
                .zip(alloc.return_to_reaches_m3d(n))
            {
                *r += ratio * m3;
                day.returns_decided_m3 += ratio * m3;
            }
            for (c, m3) in water
                .pending_cell_m3
                .iter_mut()
                .zip(alloc.return_to_cells_m3d(n))
            {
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
            .map(|((s, r), f)| s.total() * f * r.area_km2)
            .sum::<f64>()
            / self.total_area_km2;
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
        let pending = self.water.as_ref().map_or(0.0, WaterSystem::pending_m3);
        land + karst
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
    state.upper *= factor;
    state.lower *= factor;
}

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
        let layer = QualityLayer {
            river: RiverQuality::new(downstream, vec![0.5, 0.6, 0.8], RiverParams::default()),
            loads: vec![load, Loads::default(), load],
            local_water_temp_c: vec![8.0; 3],
        };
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
}
