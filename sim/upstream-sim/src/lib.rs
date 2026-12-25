//! Upstream simulation core.
//!
//! Engine-independent: no rendering, no game logic. The game front end and the
//! command-line tools call into this crate.
//!
//! Modules in v0:
//! - [`pet`]: potential evapotranspiration.
//! - [`land`]: daily land column (snow, soil moisture, runoff response).
//! - [`land_batch`]: the land phase of a basin day as flat arrays for batched engines (GPU).
//! - [`soil`]: layered soil (topsoil and subsoil, infiltration excess, root uptake by depth).
//! - [`catchment`]: elevation bands, each running a land column.
//! - [`metrics`]: goodness-of-fit measures against observations.
//! - [`calibrate`]: Dynamically Dimensioned Search for parameter calibration.
//! - [`climate`]: daily weather from reanalysis hours; monthly linear bias scaling.
//! - [`forcing`]: area-weighted aggregation of gridded forcing to unit catchments.
//! - [`groundwater`]: single-layer unconfined aquifer on a cell network (implicit, CG).
//! - [`karst`]: two-store karst aquifer (conduits and matrix) feeding springs.
//! - [`lakes`]: lake and reservoir water balance, weir outflow, reservoir operating rules.
//! - [`border_diversion`]: water a neighbour keeps at the reaches of the border
//! - [`boundary`]: inflows from outside the modelled network (gauge, neighbour model, treaty flow).
//! - [`waterbodies`]: region table of lakes and reservoirs, parameter derivation, placement by year.
//! - [`ecology`]: ecological status of river reaches after the WFD (pressure-based elements, one-out-all-out).
//! - [`hydropower`]: hydropower plants (run of river, storage, pumped storage), residual flow, hydropeaking.
//! - [`power`]: hourly wind and solar generation from daily weather (wind shapes, analogue days).
//! - [`river`]: linear-reservoir routing through a reach network.
//! - [`channel`]: Muskingum-Cunge routing of the large reaches from channel geometry.
//! - [`sediment`]: soil erosion (daily RUSLE), sediment delivery and transport, reservoir sedimentation.
//! - [`land_levers`]: riparian buffer strips, field drainage, peatland rewetting (roadmap item 21).
//! - [`subdaily`]: hourly step nested in the daily model (storms, flash floods, storm basins).
//! - [`rain_cascade`]: disaggregation of daily rain into hours (multiplicative cascade).
//! - [`storm_field`]: moving, distance-correlated random field of the cascade's draws.
//! - [`managed_recharge`]: infiltration basins, injection wells and bank filtration with clogging
//!   (roadmap item 20).
//! - [`floodplain`]: floodplain and retention-polder storage beside a reach.
//! - [`diversion`]: transfer tunnels from one unit into the water body of another.
//! - [`stormwater`]: storm-water basins of the towns (throttled release, infiltration).
//! - [`basin`]: one land column per unit catchment, coupled by river routing.
//! - [`quality`]: water quality of rivers, lakes and aquifers, drinking-water treatment, health.
//! - [`snow`]: snowpack with radiation-aware temperature-index and energy-balance melt.
//! - [`glacier`]: glacier ice melt, mass balance and area change (delta-h, volume-area).
//! - [`glacier_albedo`]: glacier surface albedo from satellite reflectance, observed ice albedo as model input.
//! - [`glacier_batch`]: the temperature-index glaciers of a basin day as flat arrays (GPU).
//! - [`glacier_layer`]: glaciers coupled into the basin (per-unit state, year-end update, band tables).
//! - [`avalanche`]: layered snow with wind drift on slopes, avalanche danger level of regions (beside the snow store).
//! - [`fair`]: FaIR simple climate model (emissions to global mean temperature).
//! - [`pgw`]: pseudo-global-warming deltas applied to historical daily weather.
//! - [`pattern_fit`]: CMIP6 pattern scaling coefficients per month (offline derivation).
//! - [`climate_delta`]: warming signal of the game (patterns, observed plus FaIR global temperature).
//! - [`world_emissions`]: world emissions bookkeeping and the yearly FaIR run.
//! - [`terrain`]: depression filling, flow directions, catchments, unit catchments.
//! - [`water_use`]: sectoral demand and allocation by water law (withdrawals, shortages, return flows).
//! - [`landcover`]: land-cover classes, sub-grid tiles, interception, CO2 effect, land-use change.
//! - [`moisture`]: moisture-recycling coupling (evapotranspiration change to downwind precipitation).
//! - [`modflow`]: MODFLOW 6 valley-aquifer model (writer, runner, readers, coupling) for the yearly background slot.
//! - [`weather`]: stochastic multi-site daily weather generator for the years after the record.
//! - [`snapshot`]: saving and restoring the state of running models beside their static data.
//! - [`observe`]: monitoring network, observation errors, knowledge tree, preview ensembles.

pub mod amoc;
pub mod areal_rain;
pub mod assembly;
pub mod avalanche;
pub mod basin;
pub mod border_diversion;
pub mod boundary;
pub mod calibrate;
pub mod catchment;
pub mod channel;
pub mod climate;
pub mod climate_delta;
pub mod country;
pub mod diversion;
pub mod divides;
pub mod ecology;
pub mod emissions_data;
pub mod exchanges;
pub mod fair;
pub mod fair_fit;
pub mod floodplain;
pub mod forcing;
pub mod frost_validation;
pub mod glacier;
pub mod glacier_albedo;
pub mod glacier_balance_fit;
pub mod glacier_batch;
pub mod glacier_config;
pub mod glacier_feedback;
pub mod glacier_hourly;
pub mod glacier_hourly_batch;
pub mod glacier_layer;
pub mod glacier_start;
pub mod glacier_terrain;
pub mod glacier_thickness;
pub mod groundwater;
pub mod hazards;
pub mod homogenise;
pub mod hydropower;
pub mod karst;
pub mod lakes;
pub mod land;
pub mod land_batch;
pub mod land_levers;
pub mod landcover;
pub mod managed_recharge;
pub mod metrics;
pub mod modflow;
pub mod moisture;
pub mod observe;
pub mod pattern_fit;
pub mod pet;
pub mod pgw;
pub mod population;
pub mod power;
pub mod quality;
pub mod quickflow;
pub mod rain_cascade;
pub mod river;
pub mod river_leakage;
pub mod sediment;
pub mod snapshot;
pub mod snow;
pub mod soil;
pub mod storm_field;
pub mod stormwater;
pub mod subdaily;
pub mod terrain;
pub mod turbulent;
pub mod water_balance;
pub mod water_use;
pub mod waterbodies;
pub mod weather;
pub mod wetland;
pub mod world_emissions;
