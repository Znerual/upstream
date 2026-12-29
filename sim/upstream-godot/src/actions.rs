//! Player actions in the season loop: build, monitor, research, legislate, with costs, build
//! times and effects on the simulation.
//!
//! [`Campaign`] sits between the season loop ([`crate::game::Game`]) and the society crate
//! (`upstream-game`). It holds no engine types and no copy of the basin; every method that
//! needs the basin takes the game as an argument.
//!
//! # What comes from where
//!
//! - Costs, build times, operating cost, condition decay and retirement of infrastructure:
//!   the society crate (`regions/common/projects.toml`, `upstream_game::projects`). Capex is
//!   paid over the build time by `resolve_turn`; this module only chooses the number of units
//!   (capacity divided by the project's `unit_size`) and the site.
//! - Treasury, debt, approval ("why" decomposition), political capital, laws with delay and
//!   enforcement, events: `upstream_game::resolve_turn` once per season.
//! - How a finished project acts on the hydrological model, placement limits, station cost
//!   factors, research prices: `regions/common/actions.toml` ([`crate::water::ActionParams`]).
//! - Station types and the knowledge tree: `upstream_sim::observe`.
//!
//! # Season cycle ([`Campaign::advance`])
//!
//! 1. The finished projects and the `SimInputs` of the previous turn are applied to the basin
//!    ([`crate::water::WaterModel::sync`] and `set_season`): wells raise the aquifer
//!    capacity, a reservoir is built empty with a rule curve (`Basin::set_waterbody`), a
//!    pipeline is a link of the receiving node to the river source of the sending unit.
//! 2. The game simulates the season with the water system; the daily allocations give the
//!    supply report and the society's `SeasonSummary`.
//! 3. The orders queued during the turn (builds, laws, research, maintenance level) go to
//!    `resolve_turn` as `Decisions`. A project ordered now has its first construction season
//!    in this call, so a project with build time n seasons works in the simulation of season
//!    n + 1 after the order; a law with delay d is in force d seasons after the next one.
//! 4. Finished projects, research and stations are collected and the events become messages.
//!
//! # Scale
//!
//! The society crate works at country scale (Austria: 6.9 million people, budget in million
//! EUR), the simulation on one catchment. The catchment stands for the country: the volumes of
//! the season summary are multiplied by `country population / catchment population`
//! ([`Campaign::scale`]), so shortage shares are unchanged and revenue and debt keep their
//! country-scale meaning. Project costs are for the one catchment's projects.
//!
//! # Hooks
//!
//! - Society: all money flows through `Decisions` and `TurnResult`; the order and its cost
//!   come from [`Action::build_order`] and [`Campaign::quote`]. A different budget model needs
//!   only the quote.
//! - Knowledge views: the owned nodes and the station network sit behind [`KnowledgeState`].
//!   [`LocalKnowledge`] is the minimal implementation; implement the trait for the views
//!   crate's state and pass it to [`Campaign::set_knowledge`].

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use upstream_game::{
    Config, CountryState, Decisions, SeasonSummary, TurnResult,
    data::{PolicyKind, ProjectDef},
    economy2::{
        self,
        passengers::ticket_record::TicketRecord,
        work_costs::{self, WorkPrice, WorkPrices},
    },
    groups::ApprovalChange,
    modes::EconomyModel,
    opposition::{self, Ask, Motion},
    policy::{self, SimInputs},
    policy_text,
    projects::{self, BuildOrder},
    resolve_turn_with,
    state::{GameStatus, LoseReason, ProjectPhase},
    summary::{HealthSummary, NodeRoles, SummaryBuilder},
    turn::{Event, PolicyAction},
};
use upstream_sim::{
    basin::Basin,
    observe::{
        ensemble::{self, Band, Case, EnsembleConfig, Target},
        knowledge::{Blocked, KnowledgeTree},
        stations::Location,
    },
    quality::supply::{NodeSeason, PublicHealth},
    water_use::allocate::{Allocation, Law},
};

use crate::calendar::Season;
use crate::game::{Game, SeasonReport};
use crate::landscape::Setup;
use crate::landscape_actions::{LandscapeActions, LandscapeRules};
use crate::load_progress::{Progress, Stage};
use crate::ownership::{NeighbourShare, Ownership};
use crate::power_parks::ParkKind;
use crate::preview_base::{self, PreviewBase};
use crate::preview_weather::{PreviewWeather, PreviewYears};
use crate::water::{
    ActionParams, DemandRow, DemandTable, Infrastructure, PipelineAsset, ReservoirAsset,
    SeasonSetup, SupplyReport, TreatmentLevel, WaterModel, consumptive_fractions,
    reservoir_area_m2, sector_name,
};

// ---------------------------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------------------------

/// A build action of the player.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Action {
    /// Reservoir at the reach of `unit`, `capacity_m3` at full supply.
    Reservoir { unit: usize, capacity_m3: f64 },
    /// Wells in `unit`, raising the aquifer source capacity by `capacity_m3d`.
    Wells { unit: usize, capacity_m3d: f64 },
    /// Pipeline from the river of `from` to the node of `to`.
    Pipeline {
        from: usize,
        to: usize,
        capacity_m3d: f64,
    },
    /// Water treatment plant in `unit` with the treatment train `train` (an id of
    /// `regions/common/landscape.toml`; empty: the cheapest train).
    Treatment {
        unit: usize,
        capacity_m3d: f64,
        train: String,
    },
    /// Land-use change in `unit`: the share of each land group (`forest`, `wetland`, `crop`,
    /// `built`, ...) of the unit's land after the change; `units` is the cost weight in project
    /// units, set by [`Campaign::plan`] and [`Campaign::quote`].
    LandUse {
        unit: usize,
        targets: Vec<(String, f64)>,
        units: f64,
    },
    /// Drains or restores wetland in `unit`: the wetland share of the unit area after the
    /// order (below the present share drains, above restores); `units` as above.
    Wetland { unit: usize, share: f64, units: f64 },
    /// Raises the wastewater plants of `unit` to `level` (`primary`, `secondary`, `advanced`);
    /// `units` as above.
    Wastewater {
        unit: usize,
        level: String,
        units: f64,
    },
    /// Monitoring station of `type_id`; `unit` is `None` for wide-area stations.
    Station {
        type_id: String,
        unit: Option<usize>,
    },
    /// Levees and walls protecting the people of `unit` in the flood zone of the design return
    /// period (`persons`, set by [`Campaign::plan`] and [`Campaign::quote`]).
    FloodProtection { unit: usize, persons: f64 },
    /// Floodplain works along the river of `unit`: `hectares` of former floodplain reconnected
    /// (levees removed or set back) or, with `polder`, diked as a controlled retention polder
    /// (`flood_land.rs`).
    Floodplain {
        unit: usize,
        hectares: f64,
        polder: bool,
    },
    /// Storm-water measure in the towns of `unit`: `measure` is `retention`, `unsealing` or
    /// `separation`, `share` the share of the unit's sealed area the order adds; `units` as for
    /// land use.
    StormWater {
        unit: usize,
        measure: String,
        share: f64,
        units: f64,
    },
    /// Soil-care programme (controlled traffic, cover crops) on the farmland of `unit`; `units`
    /// (100 ha of farmland) as for land use.
    SoilCare { unit: usize, units: f64 },
    /// Riparian buffer strips on the field banks of the streams of `unit` (`docs/modules/
    /// land-levers.md`); `units` hectares of strip, set by [`Campaign::plan`] and the quote.
    BufferStrip { unit: usize, units: f64 },
    /// Hydropower on the river of `unit`: a new run-of-river plant of `capacity_mw`, or with
    /// `upgrade` more capacity for the largest plant of the unit (`hydro.rs`).
    Hydropower {
        unit: usize,
        capacity_mw: f64,
        upgrade: bool,
    },
    /// Pumped storage of `capacity_mw` in `unit` (an energy store, no change of the river).
    PumpedStorage { unit: usize, capacity_mw: f64 },
    /// Wind or solar park of `capacity_mw` in `unit` (`actions/parks.rs`).
    PowerPark {
        unit: usize,
        kind: ParkKind,
        capacity_mw: f64,
    },
    /// Fish passes at every barrier of `unit` without one (`barriers`, set by [`Campaign::plan`]
    /// and [`Campaign::quote`]; ecology model, `actions/ecology.rs`).
    FishPass { unit: usize, barriers: f64 },
    /// Banks and bed of `km` of river in `unit` set free (`actions/restoration.rs`); 0 km: all that
    /// can be restored. `units` as for land use.
    RiverRestoration { unit: usize, km: f64, units: f64 },
    /// Torrent and avalanche control works in `unit` (`actions/hazards.rs`): debris flows and
    /// avalanches damage its supply works less often.
    HazardProtection { unit: usize },
    /// Emergency power for the waterworks of `unit` (`actions/outage.rs`): they run through a large outage.
    /// `persons` on the public supply, set by [`Campaign::plan`] and [`Campaign::quote`].
    EmergencyPower { unit: usize, persons: f64 },
    /// Elevated tanks of `capacity_m3` in `unit`: water flows on without pumps for some hours.
    ElevatedStorage { unit: usize, capacity_m3: f64 },
    /// Managed aquifer recharge in `unit` (`actions/recharge.rs`): infiltration basins, injection
    /// wells or bank filtration of `capacity_m3d`.
    Recharge {
        unit: usize,
        kind: recharge::RechargeKind,
        capacity_m3d: f64,
    },
    /// Desalination plant in `unit` (`actions/desalination.rs`).
    Desalination { unit: usize, capacity_m3d: f64 },
}

impl Action {
    /// Id of the society project this action buys.
    pub fn project_id(&self) -> &'static str {
        match self {
            Self::Reservoir { .. } => "reservoir",
            Self::Wells { .. } => "well",
            Self::Pipeline { .. } => "pipeline",
            Self::Treatment { .. } => "treatment_plant",
            Self::LandUse { .. } | Self::Wetland { .. } => "land_use",
            Self::Wastewater { .. } => "wastewater_plant",
            Self::Station { .. } => "monitoring",
            Self::FloodProtection { .. } => "flood_protection",
            Self::Floodplain { polder: true, .. } => "retention_polder",
            Self::Floodplain { .. } => "floodplain_restoration",
            Self::StormWater { measure, .. } => match measure.as_str() {
                "retention" => "storm_retention",
                "unsealing" => "storm_unsealing",
                _ => "sewer_separation",
            },
            Self::SoilCare { .. } => "soil_care",
            Self::BufferStrip { .. } => "buffer_strip",
            Self::Hydropower { upgrade: true, .. } => "hydropower_upgrade",
            Self::Hydropower { .. } => "hydropower",
            Self::PumpedStorage { .. } => "pumped_storage",
            Self::PowerPark { kind, .. } => kind.id(),
            Self::FishPass { .. } => "fish_pass",
            Self::RiverRestoration { .. } => "river_restoration",
            Self::HazardProtection { .. } => "hazard_protection",
            Self::EmergencyPower { .. } => "emergency_power",
            Self::ElevatedStorage { .. } => "elevated_storage",
            Self::Recharge { kind, .. } => kind.id(),
            Self::Desalination { .. } => "desalination",
        }
    }

    /// Short name for lists.
    pub fn label(&self) -> String {
        match self {
            Self::Reservoir { unit, capacity_m3 } => {
                format!("Reservoir {:.1} Mm3 at unit {unit}", capacity_m3 / 1e6)
            }
            Self::Wells { unit, capacity_m3d } => {
                format!("Wells +{capacity_m3d:.0} m3/day at unit {unit}")
            }
            Self::Pipeline {
                from,
                to,
                capacity_m3d,
            } => format!("Pipeline {capacity_m3d:.0} m3/day, unit {from} to unit {to}"),
            Self::Treatment {
                unit,
                capacity_m3d,
                train,
            } => {
                let name = LandscapeRules::shared()
                    .train(train)
                    .map_or("treatment", |t| t.name.as_str());
                format!("Treatment plant {capacity_m3d:.0} m3/day at unit {unit}: {name}")
            }
            Self::LandUse { unit, targets, .. } => {
                let list: Vec<String> = targets
                    .iter()
                    .map(|(g, s)| format!("{g} {:.0} percent", 100.0 * s))
                    .collect();
                format!("Land use of unit {unit}: {}", list.join(", "))
            }
            Self::Wetland { unit, share, .. } => {
                format!(
                    "Wetland of unit {unit} set to {:.1} percent of the unit",
                    100.0 * share
                )
            }
            Self::Wastewater { unit, level, .. } => {
                format!("Wastewater plants of unit {unit} upgraded to {level}")
            }
            Self::Station { type_id, unit } => match unit {
                Some(u) => format!("Station {type_id} at unit {u}"),
                None => format!("Station {type_id} (basin)"),
            },
            Self::FloodProtection { unit, persons } => {
                format!("Flood protection at unit {unit} for {persons:.0} people")
            }
            Self::Floodplain {
                unit,
                hectares,
                polder,
            } => {
                if *polder {
                    format!("Retention polder of {hectares:.0} ha at unit {unit}")
                } else {
                    format!("Floodplain of {hectares:.0} ha reconnected at unit {unit}")
                }
            }
            Self::StormWater {
                unit,
                measure,
                share,
                ..
            } => format!(
                "{} for {:.0} percent of the sealed area of unit {unit}",
                flood_land::measure_name(measure),
                100.0 * share
            ),
            Self::SoilCare { unit, .. } => {
                format!("Soil-care programme on the farmland of unit {unit}")
            }
            Self::BufferStrip { unit, .. } => {
                format!("Buffer strips along the streams of unit {unit}")
            }
            Self::Hydropower {
                unit,
                capacity_mw,
                upgrade,
            } => {
                if *upgrade {
                    format!("Hydropower upgrade +{capacity_mw:.0} MW at unit {unit}")
                } else {
                    format!("Hydropower plant {capacity_mw:.0} MW at unit {unit}")
                }
            }
            Self::PumpedStorage { unit, capacity_mw } => {
                format!("Pumped storage {capacity_mw:.0} MW at unit {unit}")
            }
            Self::PowerPark {
                unit,
                kind,
                capacity_mw,
            } => match kind {
                ParkKind::Wind => format!("Wind park {capacity_mw:.0} MW at unit {unit}"),
                ParkKind::Solar => format!("Solar park {capacity_mw:.0} MW at unit {unit}"),
            },
            Self::FishPass { unit, barriers } => {
                format!("Fish passes at {barriers:.0} barriers of unit {unit}")
            }
            Self::RiverRestoration { unit, km, .. } => {
                format!("{km:.1} km of river restored in unit {unit}")
            }
            Self::HazardProtection { unit } => {
                format!("Torrent and avalanche protection at unit {unit}")
            }
            Self::EmergencyPower { unit, .. } => {
                format!("Emergency power for the waterworks of unit {unit}")
            }
            Self::ElevatedStorage { unit, capacity_m3 } => {
                format!("Elevated tanks {capacity_m3:.0} m3 at unit {unit}")
            }
            Self::Recharge {
                unit,
                kind,
                capacity_m3d,
            } => format!("{} {capacity_m3d:.0} m3/day at unit {unit}", kind.name()),
            Self::Desalination { unit, capacity_m3d } => {
                format!("Desalination plant {capacity_m3d:.0} m3/day at unit {unit}")
            }
        }
    }

    /// Every unit the action touches (both ends of a pipeline).
    pub fn units(&self) -> Vec<usize> {
        match self {
            Self::Pipeline { from, to, .. } => vec![*from, *to],
            other => other.site_unit().into_iter().collect(),
        }
    }

    /// Unit where the action takes effect (the receiving unit of a pipeline).
    pub fn site_unit(&self) -> Option<usize> {
        match self {
            Self::Reservoir { unit, .. }
            | Self::Wells { unit, .. }
            | Self::Treatment { unit, .. }
            | Self::LandUse { unit, .. }
            | Self::Wetland { unit, .. }
            | Self::Wastewater { unit, .. }
            | Self::FloodProtection { unit, .. }
            | Self::Floodplain { unit, .. }
            | Self::StormWater { unit, .. }
            | Self::SoilCare { unit, .. }
            | Self::BufferStrip { unit, .. }
            | Self::Hydropower { unit, .. }
            | Self::PumpedStorage { unit, .. }
            | Self::PowerPark { unit, .. }
            | Self::FishPass { unit, .. }
            | Self::RiverRestoration { unit, .. }
            | Self::HazardProtection { unit }
            | Self::EmergencyPower { unit, .. }
            | Self::ElevatedStorage { unit, .. }
            | Self::Recharge { unit, .. }
            | Self::Desalination { unit, .. } => Some(*unit),
            Self::Pipeline { to, .. } => Some(*to),
            Self::Station { unit, .. } => *unit,
        }
    }

    /// The order for the society crate. `length_km` is the pipeline route length.
    pub fn build_order(
        &self,
        cfg: &Config,
        params: &ActionParams,
        length_km: f64,
    ) -> Result<BuildOrder, String> {
        let def = cfg
            .project(self.project_id())
            .ok_or_else(|| format!("project {} missing in projects.toml", self.project_id()))?;
        let capacity = match self {
            Self::Reservoir { capacity_m3, .. } => *capacity_m3,
            Self::Wells { capacity_m3d, .. }
            | Self::Pipeline { capacity_m3d, .. }
            | Self::Recharge { capacity_m3d, .. }
            | Self::Desalination { capacity_m3d, .. } => *capacity_m3d,
            Self::FloodProtection { persons, .. } | Self::EmergencyPower { persons, .. } => {
                *persons
            }
            Self::ElevatedStorage { capacity_m3, .. } => *capacity_m3,
            Self::Hydropower { capacity_mw, .. }
            | Self::PumpedStorage { capacity_mw, .. }
            | Self::PowerPark { capacity_mw, .. } => *capacity_mw,
            Self::FishPass { barriers, .. } => barriers.max(1.0),
            Self::HazardProtection { .. } => 1.0,
            Self::Floodplain {
                hectares, polder, ..
            } => {
                if *polder {
                    hectares * 1.0e4 * LandscapeRules::shared().polder.depth_m
                } else {
                    *hectares
                }
            }
            Self::Treatment {
                capacity_m3d,
                train,
                ..
            } => {
                let factor = LandscapeRules::shared()
                    .train(train)
                    .ok_or_else(|| format!("unknown treatment train {train:?}"))?
                    .cost_factor;
                *capacity_m3d * factor
            }
            Self::LandUse { units, .. }
            | Self::Wetland { units, .. }
            | Self::Wastewater { units, .. }
            | Self::StormWater { units, .. }
            | Self::SoilCare { units, .. }
            | Self::BufferStrip { units, .. }
            | Self::RiverRestoration { units, .. } => {
                return Ok(BuildOrder {
                    project: def.id.clone(),
                    units: *units,
                    length_km: 0.0,
                    site: String::new(),
                });
            }
            Self::Station { type_id, .. } => {
                return Ok(BuildOrder {
                    project: def.id.clone(),
                    units: params
                        .station_cost_factor(type_id)
                        .ok_or_else(|| format!("no cost factor for station type {type_id}"))?,
                    length_km: 0.0,
                    site: String::new(),
                });
            }
        };
        Ok(BuildOrder {
            project: def.id.clone(),
            units: capacity / def.unit_size,
            length_km: if def.per_100km { length_km } else { 0.0 },
            site: String::new(),
        })
    }
}

/// Cost and time of an action, and whether it can be placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Quote {
    pub capex_meur: f64,
    pub build_seasons: u32,
    /// Operating plus full maintenance cost, million EUR per year.
    pub running_meur_year: f64,
    pub length_km: f64,
    /// One line on what the action does when finished.
    pub effect: String,
    /// Things that do not forbid the action but matter.
    pub warnings: Vec<String>,
    /// How the prices moved since 2020; `None` where the costs keep them.
    pub price: Option<PriceNote>,
}

/// The cost of an order against the prices of 2020 (`upstream_game::economy2::work_costs`).
#[derive(Clone, Debug, PartialEq)]
pub struct PriceNote {
    /// Cost of building at the prices of 2020, million EUR.
    pub base_meur: f64,
    /// Levels of the cost of building and of running it, 1 at the prices of 2020.
    pub building: f64,
    pub running: f64,
    /// Page that explains it (`explain::causes`).
    pub page: String,
}

/// Operation and maintenance (at the level `maintenance`, 0 to 1) of a work that costs `base` million EUR at the prices of 2020,
/// million EUR a year.
fn running_meur_year(def: &ProjectDef, base: f64, price: WorkPrice, maintenance: f64) -> f64 {
    base * (def.opex_frac_year * price.operation
        + def.upkeep_frac_year * price.maintenance * maintenance)
}

/// What a finished project is, to apply it to the simulation.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct ProjectMeta {
    action: Action,
    ordered_season: u32,
}

/// A project in the queue: planned, being built or working.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectView {
    /// Society project uid, 0 for an order that is not placed yet.
    pub uid: u32,
    /// Its removal is ordered for the end of the season.
    pub leaving: bool,
    /// Society project id (`Action::project_id`).
    pub kind: &'static str,
    pub label: String,
    pub planned: bool,
    pub building: bool,
    pub seasons_left: u32,
    pub condition: f64,
    pub capex_meur: f64,
}

/// A knowledge node with its state for the research panel.
#[derive(Clone, Debug, PartialEq)]
pub struct ResearchEntry {
    pub id: String,
    pub name: String,
    pub tier: u32,
    pub cost_meur: f64,
    pub build_seasons: u32,
    pub earliest_year: i32,
    pub owned: bool,
    pub in_progress: bool,
    pub seasons_left: u32,
    pub planned: bool,
    /// Empty when the node can be bought, else why not.
    pub blocked: String,
    /// Staff and operation once owned, million EUR per year (`upstream_game::mandatory`).
    pub running_meur_year: f64,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct ResearchJob {
    id: String,
    seasons_left: u32,
    cost_per_season_meur: f64,
}

/// Message after a season.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Message {
    /// `finished`, `shortage`, `day_zero`, `law`, `research`, `rejected`, `politics`, `health`, `info`,
    /// `wetland` (a drain or restore order finished).
    pub kind: String,
    pub text: String,
}

/// State of a policy for the law panel.
#[derive(Clone, Debug, PartialEq)]
pub struct PolicyView {
    pub id: String,
    pub name: String,
    pub kind: PolicyKind,
    pub min: f64,
    pub max: f64,
    /// Level when the law is not in force.
    pub default: f64,
    pub level: f64,
    pub choice: String,
    /// Choices of an allocation policy: id, name and the player's explanation.
    pub choices: Vec<(String, String, String)>,
    /// What the law does, for the player (`[policy.display]`).
    pub explain: String,
    /// The level in force as a sentence for the player (the choice's explanation for
    /// allocation policies).
    pub level_text: String,
    pub pending_level: Option<f64>,
    pub pending_choice: Option<String>,
    pub pending_seasons: u32,
    pub enforcement: f64,
    pub delay_seasons: u32,
    pub capital_cost: f64,
    pub planned: bool,
}

/// The town for the Day Zero countdown.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CapitalSupply {
    pub unit: usize,
    pub population: f64,
    pub requested_m3: f64,
    pub delivered_m3: f64,
    /// Water the town can fall back on: storage of the reservoirs of its catchment plus the
    /// usable share of its groundwater, m3 (not scaled).
    pub reserve_m3: f64,
    /// Reserve at the end of the previous season, m3.
    pub reserve_prev_m3: f64,
    /// Days until the reserve is empty at the present rate of decline, when it declines.
    pub trend_days: Option<f64>,
    /// The society crate's own countdown (unserved share and empty reserve).
    pub crate_days: Option<f64>,
}

impl CapitalSupply {
    /// Days to show, if the countdown applies: the crate's countdown, else the trend, while it
    /// is below `show_below_days` (a store that lasts years is no countdown).
    pub fn countdown_days(&self, show_below_days: f64) -> Option<f64> {
        self.crate_days
            .or(self.trend_days)
            .filter(|d| *d <= show_below_days)
    }
}

/// Everything the interface shows after a season.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SeasonOutcome {
    pub year: i32,
    pub season: Season,
    pub report: SeasonReport,
    pub supply: SupplyReport,
    pub capital: CapitalSupply,
    pub messages: Vec<Message>,
    pub turn: TurnResult,
    /// Treatment level of each unit at the end of the season.
    pub treatment: Vec<TreatmentLevel>,
    /// Population-weighted share that drinks safe water.
    pub safe_share: f64,
    /// What the season handed to the society model (supply, health, ecology, energy).
    pub summary: upstream_game::summary::SeasonSummary,
    /// Own water of industry and power stations by unit, foreign units included.
    #[serde(default)]
    pub works: Vec<upstream_sim::water_use::works::WorksUse>,
}

// ---------------------------------------------------------------------------------------------
// Preview
// ---------------------------------------------------------------------------------------------

/// The store or river the preview of an action shows besides the outlet and the shortage.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PreviewStore {
    Reservoir,
    Aquifer,
    /// Highest and lowest daily flow of the unit's reach (wetlands).
    River,
}

/// One quantity of the preview ghost: its bands with and without the action, one per season.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewSeries {
    pub label: String,
    pub unit: String,
    pub without: Vec<Band>,
    pub with: Vec<Band>,
}

/// Result of a preview: bands of the next seasons with and without an action, same seed.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub seasons: Vec<String>,
    pub series: Vec<PreviewSeries>,
    /// Factor on the band width from the owned knowledge nodes (1 without any).
    pub width_factor: f64,
    pub note: String,
    /// Simulation target of every series (name and unit index, `run.rs`), for the debrief.
    pub targets: Vec<(&'static str, usize)>,
}

// ---------------------------------------------------------------------------------------------
// Unit geometry
// ---------------------------------------------------------------------------------------------

/// Centroid of every unit in km from the unit raster of the display terrain (`unit.u16`,
/// `NO_UNIT` outside). Units without cells get the centroid of the whole raster.
pub fn centroids_km(unit: &[u16], width: usize, cell_m: f64, units: usize) -> Vec<(f64, f64)> {
    let mut sum = vec![(0.0, 0.0, 0usize); units];
    for (i, &u) in unit.iter().enumerate() {
        if let Some(s) = sum.get_mut(usize::from(u)) {
            s.0 += (i % width) as f64 + 0.5;
            s.1 += (i / width) as f64 + 0.5;
            s.2 += 1;
        }
    }
    let all = sum
        .iter()
        .fold((0.0, 0.0, 0usize), |a, s| (a.0 + s.0, a.1 + s.1, a.2 + s.2));
    let fallback = if all.2 > 0 {
        (all.0 / all.2 as f64, all.1 / all.2 as f64)
    } else {
        (0.0, 0.0)
    };
    sum.iter()
        .map(|s| {
            let (x, y) = if s.2 > 0 {
                (s.0 / s.2 as f64, s.1 / s.2 as f64)
            } else {
                fallback
            };
            (x * cell_m / 1000.0, y * cell_m / 1000.0)
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Campaign
// ---------------------------------------------------------------------------------------------

/// The player's side of the campaign: country state, queue, research, stations, water model.
/// Share of the country's area (`area_km2` of the society table) from which the player's units
/// are the whole country and the national figures take the package's own people (`k = 1`).
pub const COUNTRY_COVER: f64 = 0.9;

#[derive(Clone)]
pub struct Campaign {
    cfg: Config,
    params: ActionParams,
    demand: DemandTable,
    /// Saved economic migration factors of the dynamic population path.
    population: crate::population_path::PopulationState,
    model: WaterModel,
    /// Own water of industry and power stations (`demand/works.csv` of the package); `None` without the table.
    works: Option<crate::works_water::WorksTable>,
    state: CountryState,
    inputs: SimInputs,
    jobs: Vec<ResearchJob>,
    meta: BTreeMap<u32, ProjectMeta>,
    plan_builds: Vec<Action>,
    plan_policies: Vec<PolicyAction>,
    plan_politics: Vec<upstream_game::politics::PoliticsAction>,
    plan_research: Vec<String>,
    plan_maintenance: Option<f64>,
    /// Treaty proposals queued for the end of the turn (border health checks, `health.rs`).
    plan_diplomacy: Vec<upstream_game::diplomacy::DiplomacyAction>,
    /// Works to remove when the season ends (`actions/removal.rs`).
    plan_removals: Vec<u32>,
    centroids_km: Vec<(f64, f64)>,
    /// Climatological mean outflow of every unit, m3/s.
    mean_outflow_m3s: Vec<f64>,
    capital: usize,
    roles: NodeRoles,
    start_demand: Vec<DemandRow>,
    reserve_prev_m3: f64,
    last: Option<SeasonOutcome>,
    history: Option<Arc<PreviewYears>>,
    preview_base: PreviewBase,
    units: usize,
    /// Sandbox lever: factor on every water demand (1 = the demand table).
    stress: f64,
    /// Landscape and supply-quality actions (land use, wastewater, treatment trains).
    pub scape: LandscapeActions,
    /// Front pages of the seasons with historic world events (`news.rs`).
    /// The existing intakes grow with the demand of the year (municipal works, water_use.toml).
    follow_demand: bool,
    /// Capacity that the municipal works added in the coming season, per unit, m3/day (the
    /// cost drivers of the season take it, `costs.rs`).
    works_added_m3d: Vec<f64>,
    /// Capacity of the farms' wells over the irrigated area, mm/day (water_use.toml).
    farm_wells_mm_day: f64,
    news: Vec<news::FrontPage>,
    /// Owner of every unit: the player's or a neighbour's (simulated, not governed).
    owners: Ownership,
    /// Whether the player's units cover the country (a country package, own area at least
    /// [`COUNTRY_COVER`] of `area_km2` of the society table): its people are the country's,
    /// so the national figures are not scaled ([`Campaign::scale`]).
    covers_country: bool,
    /// Annual maximum flow of every unit (`costs.rs`; `None` without a gauge record).
    flood_stats: Vec<Option<upstream_game::summary::FloodFrequency>>,
    /// Flood maps of the package (`actions/flood_maps.rs`; `None`: the power law).
    flood_maps: Option<std::sync::Arc<upstream_game::flood_maps::FloodMaps>>,
    /// Compaction of the fields and the works on floodplains and in towns (`flood_land.rs`).
    flood_land: flood_land::FloodLand,
    /// Drained share of the farmland of every unit (follows the path and the drainage ban).
    drained: Vec<f64>,
    /// Land levers in force this season per unit (`actions/land_levers.rs`).
    levers_now: Vec<land_levers::UnitLevers>,
    /// Managed recharge: the water the works had put into the aquifer at the start of the
    /// season (per unit: basins, injection, bank filtrate, m3) and the season history.
    recharge_totals: Vec<[f64; 3]>,
    recharge_history: Vec<(f64, Vec<[f64; 3]>)>,
    /// Hydropower plants and the national hydropower of the energy system (`hydro.rs`); `None`
    /// without `regions/common/hydropower.toml`.
    pub hydro: Option<crate::hydro::Hydro>,
    /// Hourly wind and solar generation (`power.rs`), only with the hourly electricity balance.
    power: Option<crate::power::Power>,
    /// Large outages of electricity (`actions/outage.rs`); `None` unless the region enables them.
    outages: Option<crate::outages::Outages>,
    /// The energy mix of every season played.
    energy_history: Vec<upstream_game::energy::SeasonMix>,
    /// Ecological status of the rivers (`ecology_game.rs`); `None` without
    /// `regions/common/ecology.toml`.
    pub ecology: Option<crate::ecology_game::EcologyGame>,
    /// River ice, ice jams and mass movements: damage rules, protection, the record of the
    /// campaign (`actions/hazards.rs`); `None` without `regions/common/hazards.toml`.
    pub hazards: Option<hazards::HazardGame>,
    /// Mode, objectives and record of the run (`actions/run.rs`).
    run: run::Run,
    /// What the explanations, the water balance and the advisors keep (`crate::explain`).
    pub explain: crate::explain::Explain,
    /// Weather normals of the record for the links to the society layer (`actions/weather.rs`),
    /// built at the first season.
    weather_normals: Option<Arc<crate::weather_links::WeatherNormals>>,
    /// People by unit and municipality of the last demand table (static package data, read by
    /// the dynamic population path; not saved).
    population_zones: Vec<upstream_game::population_path::UnitZone>,
    /// What the zoning laws have done: growth kept out of the flood zones, people moved, the
    /// abstraction of the intakes (`actions/zoning.rs`).
    zoning: zoning::ZoningState,
    /// A copy for a trial run (`actions/trial.rs`): it cannot lose, and tells the player nothing.
    trial: bool,
    /// Why the run goes without the economic model that it asked for.
    economy_missing: Option<economy2::Missing>,
    /// The recorded tickets of public transport as history (`ticket_history_api.rs`): read from the package, never saved.
    ticket_record: Option<Arc<TicketRecord>>,
    /// Electricity of the states and over the borders, and the next unit downstream of every unit.
    region_power: Option<Arc<(crate::power_regions::RegionPower, Vec<Option<usize>>)>>,
}

impl Campaign {
    /// Builds the campaign for a package: the society configuration, the demand table and the
    /// action parameters are given. Returns the campaign and the game (with the water system
    /// of the start year attached after the spin-up).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        package: crate::package::Package,
        cfg: Config,
        params: ActionParams,
        demand: DemandTable,
        water_use_toml: &str,
        centroids_km: Vec<(f64, f64)>,
        seed: u64,
    ) -> Result<(Self, Game), String> {
        Self::new_with_landscape(
            package,
            cfg,
            params,
            demand,
            water_use_toml,
            centroids_km,
            seed,
            None,
        )
    }

    /// Like [`Campaign::new`] with the landscape and supply layers of the package (land cover,
    /// glaciers, water bodies, boundary inflows, irrigation, quality chain; see
    /// [`crate::landscape`]).
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_landscape(
        package: crate::package::Package,
        cfg: Config,
        params: ActionParams,
        demand: DemandTable,
        water_use_toml: &str,
        centroids_km: Vec<(f64, f64)>,
        seed: u64,
        landscape: Option<crate::landscape::Landscape>,
    ) -> Result<(Self, Game), String> {
        Self::new_with_progress(
            package,
            cfg,
            params,
            demand,
            water_use_toml,
            centroids_km,
            seed,
            landscape,
            None,
            &|_| Ok(()),
            false,
            &Progress::none(),
        )
    }

    /// [`Campaign::new_with_landscape`] that reports its stages to `progress`; with `cache_dir`
    /// (the package directory) the flood record is cached there (`flood_cache.rs`). With `resume`
    /// the parts are built without simulating anything, for a saved state (`crate::save`).
    #[allow(clippy::too_many_arguments)]
    fn new_with_progress(
        package: crate::package::Package,
        cfg: Config,
        params: ActionParams,
        demand: DemandTable,
        water_use_toml: &str,
        centroids_km: Vec<(f64, f64)>,
        seed: u64,
        landscape: Option<crate::landscape::Landscape>,
        cache_dir: Option<&Path>,
        before_floods: &dyn Fn(&mut Game) -> Result<(), String>,
        resume: bool,
        progress: &Progress,
    ) -> Result<(Self, Game), String> {
        progress.stage(Stage::Building, "water system and flood statistics");
        let units = package.units();
        let owners = Ownership::new(package.owners.as_ref(), units, &cfg)?;
        let own_area_km2: f64 = package
            .reaches
            .iter()
            .enumerate()
            .filter(|(u, _)| owners.is_own(*u))
            .map(|(_, r)| r.area_km2)
            .sum();
        let covers_country = own_area_km2 >= COUNTRY_COVER * cfg.country.country.area_km2;
        if demand.units() != units {
            return Err(format!(
                "demand table has {} units, the package {units}",
                demand.units()
            ));
        }
        let first_year = package
            .campaign_start()
            .map(|d| d.season_year())
            .ok_or("no forcing days")?;
        let start = demand.at(f64::from(first_year));
        let (model, water) = WaterModel::build(
            &start,
            &package.karst_share,
            &params,
            consumptive_fractions(water_use_toml)?,
        );
        let mean_outflow = climatological_outflow(&package);

        let setup = landscape.map(|landscape| {
            let reference = landscape
                .plant_reference_year()
                .map_or_else(|| start.clone(), |y| demand.at(y));
            Setup {
                landscape,
                population: start.iter().map(|r| r.population).collect(),
                connected: start.iter().map(|r| r.connected_population).collect(),
                reference_population: reference.iter().map(|r| r.population).collect(),
            }
        });
        let build = if resume {
            Game::unspun
        } else {
            Game::with_landscape_progress
        };
        let mut game = build(
            package,
            crate::game::DEFAULT_WARMUP_YEARS,
            water,
            setup,
            progress,
        )?;
        // Flood statistics from the game's own hydrology (with the parts `before_floods`
        // attaches, such as the hourly step of the small catchments, so that the record and the
        // game's floods come from the same model); the gauge record where the run is too short.
        before_floods(&mut game)?;
        progress.stage(Stage::FloodRecord, "river flow of the record");
        let (flood_stats, usual) = if resume {
            // Of the save, or (one from before it was kept) of the file beside the flood record.
            let usual = cache_dir.and_then(|d| costs::cached_normals(&game, &params.flood, d));
            (vec![None; units], usual.unwrap_or_default())
        } else {
            costs::record_statistics(
                &game,
                &params.flood,
                crate::explain::normals::Period::of_tables(),
                cache_dir,
                progress,
            )
        };
        let mut state = CountryState::new(&cfg, seed);
        // Historic events before the first season have happened: their lasting research and
        // law effects count (`upstream_game::world_events`).
        if let Some(d) = game.current_date() {
            upstream_game::world_events::record_past(&cfg, &mut state, (d.year, d.month, d.day));
        }
        let inputs = policy::sim_inputs(&cfg, &state);
        let (capital, roles) = roles_of(&start, &params, &owners);
        let mut scape = LandscapeActions::new();
        if owners.has_foreign() {
            scape.own = owners.own_mask();
        }
        // An irrigation programme ends at the land with irrigation equipment (`irrigable_ha` of the region table).
        let mut cfg = cfg;
        if let (Some(food), Some(l)) = (cfg.food.as_mut(), game.landscape.as_ref()) {
            let most = &mut food.params.levers.irrigation_max_expansion;
            *most = most.min(l.irrigation_headroom(|u| owners.is_own(u)));
        }
        let campaign = Self {
            cfg,
            params,
            demand,
            population: crate::population_path::PopulationState::default(),
            model,
            works: None,
            state,
            inputs,
            jobs: Vec::new(),
            meta: BTreeMap::new(),
            plan_builds: Vec::new(),
            plan_policies: Vec::new(),
            plan_politics: Vec::new(),
            plan_research: Vec::new(),
            plan_maintenance: None,
            plan_diplomacy: Vec::new(),
            plan_removals: Vec::new(),
            centroids_km,
            mean_outflow_m3s: mean_outflow,
            capital,
            roles,
            start_demand: start,
            reserve_prev_m3: 0.0,
            last: None,
            history: None,
            preview_base: PreviewBase::default(),
            units,
            stress: 1.0,
            scape,
            news: Vec::new(),
            owners,
            covers_country,
            flood_stats,
            flood_maps: None,
            flood_land: flood_land::FloodLand::default(),
            drained: Vec::new(),
            levers_now: Vec::new(),
            recharge_totals: Vec::new(),
            recharge_history: Vec::new(),
            hydro: None,
            power: None,
            outages: None,
            energy_history: Vec::new(),
            ecology: None,
            hazards: None,
            run: run::Run::standard(),
            explain: crate::explain::Explain::new(usual),
            follow_demand: crate::water::municipal_works_follow_demand(water_use_toml),
            works_added_m3d: vec![0.0; units],
            farm_wells_mm_day: crate::water::farm_wells_mm_day(water_use_toml),
            weather_normals: None,
            population_zones: Vec::new(),
            zoning: zoning::ZoningState::default(),
            trial: false,
            economy_missing: None,
            ticket_record: None,
            region_power: None,
        };
        let mut campaign = campaign;
        campaign.run.state.setup.economy = campaign.economy_model();
        // Before a save can put offsets into the record days (`ClimateGame::restore_offsets`).
        campaign.weather_normals(&game);
        campaign.init_flood_land(&mut game);
        campaign.init_land_levers(&mut game);
        campaign.publish_facts(&mut game);
        Ok((campaign, game))
    }

    /// Loads everything from disk: `package_dir` (with `demand/` and `water_use.toml` from
    /// `export_demand`), `regions_dir` holding `common/` and `<region>/`.
    pub fn load(
        package_dir: &Path,
        regions_dir: &Path,
        region: &str,
        seed: u64,
    ) -> Result<(Self, Game), String> {
        Self::load_with_progress(package_dir, regions_dir, region, seed, &Progress::none())
    }

    /// [`Campaign::load`] that reports the stages of the load to `progress` (the loading screen
    /// polls it from the main thread while this runs on a worker thread).
    pub fn load_with_progress(
        package_dir: &Path,
        regions_dir: &Path,
        region: &str,
        seed: u64,
        progress: &Progress,
    ) -> Result<(Self, Game), String> {
        let plain = (None, None);
        Self::load_from(
            package_dir,
            regions_dir,
            region,
            seed,
            plain,
            EconomyModel::default(),
            None,
            progress,
        )
    }

    /// [`Campaign::load_with_progress`] that starts in another year of the record and runs on
    /// another emissions path (`(None, None)`: the first year, the path of the package), with or
    /// without the economic model; the mode of the run is set by [`Campaign::load_run`]. With `saved` the campaign of a save:
    /// everything is read and built the same way but not simulated, then the saved state is put
    /// in.
    #[allow(clippy::too_many_arguments)]
    fn load_from(
        package_dir: &Path,
        regions_dir: &Path,
        region: &str,
        seed: u64,
        (start, baseline): (Option<crate::start::StartAt>, Option<&str>),
        economy: EconomyModel,
        saved: Option<crate::save::SavedCampaign>,
        progress: &Progress,
    ) -> Result<(Self, Game), String> {
        progress.stage(Stage::Reading, "units, links and parameters");
        let mut package = crate::package::Package::load_with_progress(package_dir, progress)?;
        if let Some(s) = start {
            package.set_start(s)?;
        }
        let other_start = package.start;
        let units = package.units();
        progress.within(0.75, || "water demand and region tables".into());
        let mut demand = DemandTable::load(&package_dir.join("demand"), units)?;
        let water_use = std::fs::read_to_string(package_dir.join("water_use.toml"))
            .map_err(|e| format!("cannot read water_use.toml in the package: {e}"))?;
        let common = regions_dir.join("common");
        let mut cfg = Config::load(&common, &regions_dir.join(region))?;
        if let Some(s) = other_start {
            cfg.country.country.start_year = s.year;
        }
        // The economic model runs where the region enables it, the run wants it and the package has its tables. A new run goes
        // on without tables that cannot be read; a save made with the model does not lose it that way.
        let economy_missing = match cfg.economy2.as_mut().filter(|_| economy.is_on()) {
            None => None,
            Some(e) => match e.attach(package_dir) {
                Ok(missing) => missing,
                Err(error) if saved.is_some() => return Err(error),
                Err(error) => {
                    eprintln!("upstream: {error}; the game runs without the economic model");
                    Some(economy2::Missing::Unreadable)
                }
            },
        };
        cfg.offer_tickets();
        // The share market runs only on the economic model.
        if let Some(m) = cfg.market.as_mut() {
            m.attach(cfg.economy2.as_ref());
        }
        // The people after the last demand table follow the region's projection.
        let population_zones =
            crate::population_path::attach(&mut demand, package_dir, cfg.population.as_ref())?;
        let params = ActionParams::load(&common.join("actions.toml"))?;
        let budget = crate::compute::Budget::from_actions(
            &common.join("actions.toml"),
            params.preview.members,
            params.preview.seasons,
        )?;
        let preview_members = budget.cpu_members;
        let positions_km = read_positions_km(package_dir, units).unwrap_or_default();
        let centroids = read_centroids(package_dir, units).unwrap_or_else(|| {
            (0..units)
                .map(|u| (5.0 * (u % 6) as f64, 5.0 * (u / 6) as f64))
                .collect()
        });
        progress.within(0.85, || {
            "land cover, water bodies, glaciers and quality inputs".into()
        });
        let landscape = crate::landscape::Landscape::load(package_dir, &package)?;
        let flood_rules = params.flood.clone();
        let resume = saved.is_some();
        let (mut campaign, mut game) = Self::new_with_progress(
            package,
            cfg,
            params,
            demand,
            &water_use,
            centroids,
            seed,
            landscape,
            Some(package_dir),
            // The hourly step of the small catchments (roadmap 18) shapes the floods: it is part
            // of the record the flood statistics are fitted on. Before 2026-11-25 it was attached
            // after the fit, and the hourly flash floods of the dry eastern units met statistics
            // of the daily model (return periods of 1e12 years and 1 bn EUR of repairs a year on
            // the country package).
            &|game| {
                game.flood_record_tables =
                    crate::flood_cache::tables_fingerprint(regions_dir, region);
                crate::subdaily_game::attach(game, regions_dir, region, &positions_km)?;
                // One flood record per package, whatever the start year: a later start reads the
                // record of the standard campaign, and has it computed when neither the package
                // nor the user cache holds it.
                if other_start.is_some()
                    && !resume
                    && !costs::flood_record_cached(game, &flood_rules, package_dir)
                {
                    Self::load_with_progress(package_dir, regions_dir, region, seed, progress)?;
                }
                let cascade = game.basin().subdaily.as_ref().map(|s| s.cascade.clone());
                game.compute = crate::compute::open(
                    crate::compute::setting(),
                    cascade.as_ref(),
                    preview_members,
                );
                Ok(())
            },
            resume,
            progress,
        )?;
        campaign.population_zones = population_zones.unwrap_or_default();
        campaign.economy_missing = economy_missing;
        // History to look at: a fault in it stops no game.
        campaign.ticket_record = TicketRecord::load(package_dir)
            .unwrap_or_else(|e| {
                eprintln!("upstream: {e}; the game shows no recorded tickets");
                None
            })
            .map(Arc::new);
        // Figures to look at as well: electricity by federal state and border, for a package of the whole country.
        if campaign.owners.has_foreign() {
            let down: Vec<Option<usize>> = game
                .package()
                .reaches
                .iter()
                .map(|r| r.downstream)
                .collect();
            campaign.region_power =
                crate::power_regions::RegionPower::load(package_dir, regions_dir, region, &down)
                    .unwrap_or_else(|e| {
                        eprintln!("upstream: {e}; the game shows no electricity by state");
                        None
                    })
                    .map(|r| Arc::new((r, down)));
        }
        // Supply lines of the historic record (`supply/transfers.csv`, optional).
        if let Ok(text) = std::fs::read_to_string(package_dir.join("supply/transfers.csv")) {
            let transfers = crate::water::Transfer::parse_table(&text, units)?;
            if let Some(water) = game.basin().water.as_ref() {
                campaign.model.add_transfers(water, transfers);
            }
        }
        // Works with their own water. A save from before them brings back a water system without them (`restore`).
        campaign.works = crate::works_water::WorksTable::load(package_dir, &water_use)?;
        if let (Some(t), Some(water)) = (&campaign.works, game.basin_mut().water.as_mut()) {
            if t.places.iter().any(|p| p.unit >= units) {
                return Err("demand/works.csv names a unit the package has not".into());
            }
            water.works = Some(upstream_sim::water_use::works::WorksSystem::new(
                t.max_river_share,
            ));
        }
        let own: Vec<bool> = (0..campaign.units)
            .map(|u| campaign.owners.is_own(u))
            .collect();
        // The plants are sized against the mean flow the game's hydrology gives at their units, not
        // against the area-scaled outlet record: a share of the simulated outflow that stands for a
        // volume (full-load hours) is only that volume against the simulated mean. Without the
        // record (a resumed save without the cache) the saved fleet replaces these values.
        let hydro_mean = campaign
            .explain
            .normals
            .mean_outflow_m3s(campaign.units)
            .unwrap_or_else(|| campaign.mean_outflow_m3s.clone());
        campaign.hydro = crate::hydro::Hydro::load(
            package_dir,
            regions_dir,
            region,
            &hydro_mean,
            &own,
            campaign.owners.has_foreign(),
        )?;
        if campaign
            .cfg
            .energy
            .as_ref()
            .is_some_and(|e| e.hourly.is_some())
        {
            campaign.power = crate::power::Power::load(package_dir, regions_dir, region, units)?;
            if let Some(p) = campaign.power.as_mut() {
                p.set_yields(game.package())?;
            }
            if let Some(p) = &campaign.power {
                campaign.outages =
                    crate::outages::Outages::load(regions_dir, region, p, game.package())?;
            }
        }
        // Hydropower storage round: the own stores of storage plants become synthetic
        // reservoirs of the basin at the plant unit (opt-in `[store] move_water`), so that
        // they shift the routed flow as well as the energy.
        if let Some(h) = campaign.hydro.as_mut() {
            let free: Vec<bool> = game
                .basin()
                .river
                .waterbodies
                .iter()
                .map(|b| b.is_none())
                .collect();
            let specs = h.take_own_stores(|u| free.get(u).copied().unwrap_or(false));
            for s in specs {
                let basin = game.basin_mut();
                basin.set_waterbody(
                    s.unit,
                    upstream_sim::lakes::Waterbody::Reservoir(s.reservoir),
                );
                basin.river.set_waterbody_share(s.unit, s.share);
            }
        }
        campaign.ecology = crate::ecology_game::EcologyGame::load(
            package_dir,
            regions_dir,
            region,
            campaign.units,
        )?;
        if campaign.ecology.is_some() {
            game.attach_natural_reference();
        }
        campaign.set_flood_maps(flood_maps::load(package_dir, campaign.units)?);
        if let Some((params, h)) = hazards::HazardGame::load(regions_dir, campaign.units)? {
            game.attach_hazards(params, &campaign.mean_outflow_m3s);
            campaign.hazards = Some(h);
        }
        let avalanches =
            crate::avalanche_game::load(package_dir, regions_dir, region, &game, seed)?;
        (game.avalanches, game.avalanche_release) = (avalanches.danger, avalanches.release);
        game.avalanche_events = avalanches.events;
        game.avalanche_facts = avalanches.facts;
        progress.stage(Stage::Views, "climate of the game");
        crate::climate_game::attach_path(&mut game, package_dir, baseline)?;
        if let Some(climate) = game.climate.as_mut() {
            // The collapse of the Atlantic circulation that a sandbox may choose (no region: none).
            climate.set_amoc_model(crate::climate_game::amoc::AmocModel::load(
                regions_dir,
                region,
            )?);
        }
        if let Some(saved) = saved {
            progress.within(0.5, || "putting the saved state back".into());
            saved.restore(&mut campaign, &mut game)?;
        }
        // The path and the members of the previews, from a preview ensemble of the complete game.
        if game.compute.is_gpu() {
            progress.within(1.0, || "timing the preview".into());
            let inputs = campaign.inputs.clone();
            let (basin, _) = campaign.scenario(&game, None, &inputs);
            let history = campaign.preview_history(&game)?;
            let chosen = crate::compute::choose(&game, package_dir, &budget, &basin, &history);
            drop(history);
            game.compute = chosen;
        }
        Ok((campaign, game))
    }

    // ----- accessors ---------------------------------------------------------------------

    pub fn config(&self) -> &Config {
        &self.cfg
    }
    pub fn params(&self) -> &ActionParams {
        &self.params
    }
    /// Electricity by federal state and border (`power_regions.rs`); `None` when switched off or in a catchment.
    pub fn region_power(&self) -> Option<&crate::power_regions::RegionPower> {
        self.region_power.as_deref().map(|r| &r.0)
    }
    /// Next unit downstream of every unit; empty without the electricity by state.
    pub(crate) fn downstream(&self) -> &[Option<usize>] {
        self.region_power.as_deref().map_or(&[], |r| &r.1)
    }
    /// The recorded tickets of public transport, if the package has them.
    pub fn ticket_record(&self) -> Option<&TicketRecord> {
        self.ticket_record.as_deref()
    }
    /// Puts a law into force at `level` with full enforcement, past parliament and budget. For measurements
    /// (`examples/irrigation_trace.rs`), never for the game.
    #[doc(hidden)]
    pub fn force_law(&mut self, id: &str, level: f64) {
        if let Some(p) = self.state.policies.iter_mut().find(|p| p.id == id) {
            (p.level, p.pending, p.enforcement) = (level, None, 1.0);
        }
        self.inputs = upstream_game::policy::sim_inputs(&self.cfg, &self.state);
    }

    pub fn state(&self) -> &CountryState {
        &self.state
    }
    /// The energy mix of every season played (for the charts).
    pub fn energy_history(&self) -> &[upstream_game::energy::SeasonMix] {
        &self.energy_history
    }
    pub fn inputs(&self) -> &SimInputs {
        &self.inputs
    }
    pub fn last(&self) -> Option<&SeasonOutcome> {
        self.last.as_ref()
    }
    pub fn units(&self) -> usize {
        self.units
    }
    pub fn capital_unit(&self) -> usize {
        self.capital
    }
    pub fn water_model(&self) -> &WaterModel {
        &self.model
    }
    pub fn centroid_km(&self, unit: usize) -> (f64, f64) {
        self.centroids_km[unit]
    }
    pub fn mean_outflow_m3s(&self, unit: usize) -> f64 {
        self.mean_outflow_m3s[unit]
    }

    /// Owner of every unit (the player's or a neighbour's, [`Ownership`]).
    pub fn ownership(&self) -> &Ownership {
        &self.owners
    }

    /// Units, area, people and demand of every neighbour that owns units of the package, at the
    /// date of the game.
    pub fn neighbour_shares(&self, game: &Game) -> Vec<NeighbourShare> {
        let area: Vec<f64> = game.package().reaches.iter().map(|r| r.area_km2).collect();
        self.owners.neighbour_shares(&self.demand_now(game), &area)
    }

    /// Sandbox lever: multiplies every water demand (not the population) by `factor`. The
    /// real upper Ybbs uses a few hundred m3/day against flows of m3/s, so without it
    /// shortage never happens there; the factor stands for a thirstier country or a smaller
    /// river. Takes effect from the next season.
    pub fn set_demand_stress(&mut self, factor: f64) {
        self.stress = factor.max(0.0);
    }

    pub fn demand_stress(&self) -> f64 {
        self.stress
    }

    /// Demand rows of the date of the game (with the sandbox factor).
    pub fn demand_now(&self, game: &Game) -> Vec<DemandRow> {
        let year = f64::from(self.game_year(game));
        let mut rows = self.demand.at(year);
        // People that a building ban moved to the neighbouring units (`actions/zoning.rs`).
        self.zoning.adjust_rows(&mut rows);
        // Grants to municipalities move the connection programme ahead of (or behind) the
        // historic series (`upstream_game::mandatory::step_grants`).
        // The programme is the player's: units abroad keep the connection of the calendar year.
        let lead = self.state.grants.lead_years;
        if lead.abs() > 1e-9 {
            let led = self.demand.at(year + lead);
            for (u, (r, l)) in rows.iter_mut().zip(&led).enumerate() {
                if self.owners.is_own(u) {
                    *r = r.with_connection_share(l.connected_share());
                }
            }
        }
        if (self.stress - 1.0).abs() < 1e-12 {
            rows
        } else {
            rows.iter()
                .map(|r| r.with_demand_scaled(self.stress))
                .collect()
        }
    }

    fn game_year(&self, game: &Game) -> i32 {
        game.current_date()
            .map_or(self.state.year(), |d| d.season_year())
    }

    /// Factor from catchment volumes to country volumes (see the module documentation); only
    /// the player's units count. 1 for a country package (`covers_country`).
    pub fn scale(&self, rows: &[DemandRow]) -> f64 {
        if self.covers_country {
            // A country package: its people grow with the demand tables and are the nation.
            return 1.0;
        }
        let pop: f64 = self.own_rows(rows).map(|(_, r)| r.population).sum();
        if pop > 0.0 {
            self.cfg.country.country.population / pop
        } else {
            1.0
        }
    }

    /// The player's rows of `rows` (per unit) with their unit index; foreign units left out.
    fn own_rows<'a>(
        &'a self,
        rows: &'a [DemandRow],
    ) -> impl Iterator<Item = (usize, &'a DemandRow)> + 'a {
        rows.iter()
            .enumerate()
            .filter(|(u, _)| self.owners.is_own(*u))
    }

    /// The daily allocations of a season with only the claims of the player's nodes (one node
    /// per unit); the input of the national figures. Unchanged without foreign units.
    fn own_allocations<'a>(&self, allocations: &'a [Allocation]) -> Cow<'a, [Allocation]> {
        if !self.owners.has_foreign() {
            return Cow::Borrowed(allocations);
        }
        Cow::Owned(
            allocations
                .iter()
                .map(|a| {
                    let mut a = a.clone();
                    a.claims.retain(|c| self.owners.is_own(c.node));
                    a
                })
                .collect(),
        )
    }

    // ----- infrastructure ----------------------------------------------------------------

    /// What the working projects give right now (condition included).
    pub fn infrastructure(&self) -> Infrastructure {
        let mut infra = Infrastructure::empty(self.units);
        for p in &self.state.projects {
            let (Some(meta), ProjectPhase::Operating) = (self.meta.get(&p.uid), &p.phase) else {
                continue;
            };
            let Some(def) = self.cfg.project(&p.def) else {
                continue;
            };
            let cap = p.units * def.unit_size;
            match &meta.action {
                Action::Wells { unit, .. } => infra.wells_m3d[*unit] += cap * p.condition,
                Action::Treatment {
                    unit, capacity_m3d, ..
                } => infra.treatment_m3d[*unit] += capacity_m3d * p.condition,
                Action::Pipeline { from, to, .. } => infra.pipelines.push(PipelineAsset {
                    uid: p.uid,
                    from: *from,
                    to: *to,
                    capacity_m3d: cap * p.condition,
                }),
                Action::Reservoir { unit, .. } => infra.reservoirs.push(ReservoirAsset {
                    uid: p.uid,
                    unit: *unit,
                    capacity_m3: cap,
                }),
                Action::Recharge { unit, kind, .. } => {
                    recharge::add_site(&mut infra.recharge, *unit, *kind, cap * p.condition);
                    // Bank-filtration wells pump for the supply like other wells.
                    if *kind == recharge::RechargeKind::Bank {
                        infra.wells_m3d[*unit] += cap * p.condition;
                    }
                }
                Action::Desalination { unit, .. } => {
                    infra.desalination_m3d[*unit] += cap * p.condition;
                }
                Action::Station { .. }
                | Action::LandUse { .. }
                | Action::Wetland { .. }
                | Action::Wastewater { .. }
                | Action::FloodProtection { .. }
                | Action::Floodplain { .. }
                | Action::StormWater { .. }
                | Action::SoilCare { .. }
                | Action::BufferStrip { .. }
                | Action::Hydropower { .. }
                | Action::PumpedStorage { .. }
                | Action::PowerPark { .. }
                | Action::FishPass { .. }
                | Action::RiverRestoration { .. }
                | Action::HazardProtection { .. }
                | Action::EmergencyPower { .. }
                | Action::ElevatedStorage { .. } => {}
            }
        }
        infra
    }

    /// Infrastructure including projects under construction and queued orders (placement
    /// limits count them).
    fn committed(&self) -> Vec<Action> {
        let standing: std::collections::HashSet<u32> =
            self.state.projects.iter().map(|p| p.uid).collect();
        let mut v: Vec<Action> = self
            .meta
            .iter()
            .filter(|(uid, _)| standing.contains(uid))
            .map(|(_, m)| m.action.clone())
            .collect();
        v.extend(self.plan_builds.iter().cloned());
        v
    }

    /// Treatment level of every unit from the working plants.
    pub fn treatment_levels(&self, rows: &[DemandRow]) -> Vec<TreatmentLevel> {
        let infra = self.infrastructure();
        (0..self.units)
            .map(|u| {
                TreatmentLevel::of(
                    infra.treatment_m3d[u],
                    rows[u].public_withdrawal(),
                    &self.params.treatment,
                )
            })
            .collect()
    }

    fn pipeline_length_km(&self, from: usize, to: usize) -> f64 {
        let (a, b) = (self.centroids_km[from], self.centroids_km[to]);
        ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt() * self.params.pipeline.detour_factor
    }

    // ----- placement checks and quotes ----------------------------------------------------

    /// Checks that the action can be placed, and prices it. Errors say why not (the build mode
    /// shows them as invalid placement).
    pub fn quote(&self, game: &Game, action: &Action) -> Result<Quote, String> {
        let units = self.units;
        let check_unit = |u: usize| {
            if u < units {
                Ok(())
            } else {
                Err(format!("unit {u} does not exist"))
            }
        };
        // Foreign units are simulated, not governed: no project, station or land order there
        // (a pipeline neither takes from nor delivers to one).
        for u in action.units() {
            check_unit(u)?;
            self.owners.guard(u)?;
        }
        let rows = self.demand_now(game);
        let committed = self.committed();
        let mut warnings = Vec::new();
        let mut length_km = 0.0;
        let mut priced_units: Option<f64> = None;
        let effect = match action {
            Action::Reservoir { unit, capacity_m3 } => {
                check_unit(*unit)?;
                let r = &self.params.reservoir;
                if *capacity_m3 < r.min_capacity_m3 || *capacity_m3 > r.max_capacity_m3 {
                    return Err(format!(
                        "capacity must be between {:.1} and {:.0} Mm3",
                        r.min_capacity_m3 / 1e6,
                        r.max_capacity_m3 / 1e6
                    ));
                }
                if committed
                    .iter()
                    .any(|a| matches!(a, Action::Reservoir { unit: u, .. } if u == unit))
                    || game
                        .basin()
                        .river
                        .waterbodies
                        .get(*unit)
                        .is_some_and(Option::is_some)
                {
                    return Err("there is already a reservoir or lake in this unit".into());
                }
                let area_m2 = game.package().reaches[*unit].area_km2 * 1e6;
                let lake = reservoir_area_m2(*capacity_m3, r);
                if lake > r.max_area_share * area_m2 {
                    return Err(format!(
                        "the lake would cover {:.0} percent of the unit; at most {:.0} percent",
                        100.0 * lake / area_m2,
                        100.0 * r.max_area_share
                    ));
                }
                let inflow_m3_year = self.mean_outflow_m3s[*unit] * 365.25 * 86_400.0;
                if *capacity_m3 > r.max_fill_years * inflow_m3_year {
                    return Err(format!(
                        "too little water: the unit's mean annual flow is {:.1} Mm3, the reservoir would need {:.1} years to fill (at most {:.1})",
                        inflow_m3_year / 1e6,
                        capacity_m3 / inflow_m3_year.max(1.0),
                        r.max_fill_years
                    ));
                }
                warnings.push(format!(
                    "floods {:.2} km2 of land; fills from empty over the first seasons",
                    lake / 1e6
                ));
                format!(
                    "Stores {:.1} Mm3 and releases by a rule curve; the town of the unit draws on it",
                    capacity_m3 / 1e6
                )
            }
            Action::Wells { unit, capacity_m3d } => {
                check_unit(*unit)?;
                if game.basin().aquifer.is_none() {
                    return Err("this region has no aquifer".into());
                }
                if *capacity_m3d <= 0.0 {
                    return Err("capacity must be positive".into());
                }
                let existing = committed.iter().fold(0.0, |sum, a| match a {
                    Action::Wells {
                        unit: u,
                        capacity_m3d: c,
                    } if u == unit => sum + c,
                    _ => sum,
                });
                let limit =
                    self.params.water.max_well_m3d_per_km2 * game.package().reaches[*unit].area_km2;
                if existing + capacity_m3d > limit {
                    return Err(format!(
                        "wells in this unit are limited to {limit:.0} m3/day ({existing:.0} are built or ordered)"
                    ));
                }
                format!(
                    "Raises the pumping capacity of the unit by {capacity_m3d:.0} m3/day; the aquifer head falls if more is pumped than recharges"
                )
            }
            Action::Pipeline {
                from,
                to,
                capacity_m3d,
            } => {
                check_unit(*from)?;
                check_unit(*to)?;
                if from == to {
                    return Err("a pipeline needs two different units".into());
                }
                if *capacity_m3d <= 0.0 {
                    return Err("capacity must be positive".into());
                }
                if committed.iter().any(|a| {
                    matches!(a, Action::Pipeline { from: f, to: t, .. } if f == from && t == to)
                }) {
                    return Err("this pipeline exists or is ordered".into());
                }
                let mean_m3d = self.mean_outflow_m3s[*from] * 86_400.0;
                let limit = self.params.pipeline.max_flow_share * mean_m3d;
                if *capacity_m3d > limit {
                    return Err(format!(
                        "the river of unit {from} carries {mean_m3d:.0} m3/day on average; a pipeline may take at most {limit:.0}"
                    ));
                }
                length_km = self.pipeline_length_km(*from, *to);
                format!(
                    "Takes up to {capacity_m3d:.0} m3/day from the river of unit {from} for unit {to} ({length_km:.1} km); used when the local sources fall short"
                )
            }
            Action::Treatment {
                unit,
                capacity_m3d,
                train,
            } => {
                check_unit(*unit)?;
                if *capacity_m3d <= 0.0 {
                    return Err("capacity must be positive".into());
                }
                let def = self
                    .scape
                    .rules
                    .train(train)
                    .ok_or_else(|| format!("unknown treatment train {train:?}"))?;
                let have = self.infrastructure().treatment_m3d[*unit];
                let level = TreatmentLevel::of(
                    have + capacity_m3d,
                    rows[*unit].public_withdrawal(),
                    &self.params.treatment,
                );
                if def.stages.iter().any(|s| s == "reverse_osmosis") {
                    warnings.push(
                        "reverse osmosis is expensive to run and wastes part of the water".into(),
                    );
                }
                format!(
                    "{}: {} Capacity covers the public demand of unit {unit} at the {} level (now {}).",
                    def.name,
                    def.note,
                    level.name(),
                    TreatmentLevel::of(
                        have,
                        rows[*unit].public_withdrawal(),
                        &self.params.treatment
                    )
                    .name()
                )
            }
            Action::LandUse { unit, targets, .. } => {
                check_unit(*unit)?;
                if committed
                    .iter()
                    .any(|a| matches!(a, Action::LandUse { unit: u, .. } if u == unit))
                {
                    return Err("this unit already has a land-use order".into());
                }
                let (order, _) = self.scape.land_use_order(game, *unit, targets)?;
                priced_units = Some(order.units);
                order.effect
            }
            Action::Wetland { unit, share, .. } => {
                check_unit(*unit)?;
                if committed
                    .iter()
                    .any(|a| matches!(a, Action::Wetland { unit: u, .. } if u == unit))
                {
                    return Err("this unit already has a wetland order".into());
                }
                // A drainage ban in force stops the draining of wetlands.
                if *share + 1e-9 < game.basin().wetland_share(*unit)
                    && self.owners.is_own(*unit)
                    && self.drainage_ban_refuses()
                {
                    return Err("the drainage ban in force forbids draining wetlands".into());
                }
                let order = self.scape.wetland_order(game, *unit, *share)?;
                priced_units = Some(order.units);
                let peat_note = self.peat_note(game, *unit, *share);
                order.effect
                    + &peat_note
                    + &self
                        .scape
                        .wetland_approval_text(game, *unit, order.share, |g| {
                            self.cfg
                                .group(g)
                                .map_or_else(|| g.to_string(), |d| d.name.clone())
                        })
            }
            Action::Wastewater { unit, level, .. } => {
                check_unit(*unit)?;
                if committed
                    .iter()
                    .any(|a| matches!(a, Action::Wastewater { unit: u, .. } if u == unit))
                {
                    return Err("this unit already has a wastewater order".into());
                }
                let order = self.scape.wastewater_order(game, *unit, level)?;
                priced_units = Some(order.units);
                order.effect
            }
            Action::FloodProtection { unit, .. } => {
                check_unit(*unit)?;
                let g = self
                    .flood_statistics(*unit)
                    .ok_or("this package has no flood record for the river")?;
                if committed
                    .iter()
                    .any(|a| matches!(a, Action::FloodProtection { unit: u, .. } if u == unit))
                {
                    return Err("this unit already has flood protection".into());
                }
                let persons = self.flood_zone_people(&rows, *unit);
                if persons < 1.0 {
                    return Err("nobody lives in the flood zone of this unit".into());
                }
                priced_units = Some(
                    persons
                        / self
                            .cfg
                            .project("flood_protection")
                            .map_or(1.0, |d| d.unit_size),
                );
                let base = self.cfg.country.country.flood_protection_years;
                let design = self.cfg.rules.flood.design_return_years;
                format!(
                    "Levees and walls protect the {persons:.0} people in the flood zone of unit {unit} against a {design:.0}-year flood ({:.0} m3/s) instead of a {base:.0}-year flood ({:.0} m3/s); keep them maintained",
                    g.quantile(design),
                    g.quantile(base)
                )
            }
            Action::Hydropower {
                unit,
                capacity_mw,
                upgrade,
            } => self.quote_hydropower(*unit, *capacity_mw, *upgrade, &committed, &mut warnings)?,
            Action::PowerPark {
                unit,
                kind,
                capacity_mw,
            } => self.quote_park(
                game,
                (*unit, *kind, *capacity_mw),
                &committed,
                &mut warnings,
            )?,
            Action::HazardProtection { unit } => self.quote_hazard_protection(*unit)?,
            Action::EmergencyPower { unit, .. } => {
                let (persons, effect) = self.quote_emergency_power(&rows, *unit, &committed)?;
                priced_units = Some(
                    persons
                        / self
                            .cfg
                            .project("emergency_power")
                            .map_or(1.0, |d| d.unit_size),
                );
                effect
            }
            Action::ElevatedStorage { unit, capacity_m3 } => {
                self.quote_elevated_storage(&rows, *unit, *capacity_m3, &committed)?
            }
            Action::FishPass { unit, .. } => {
                let open = self.open_barriers(game, *unit);
                if open == 0 {
                    return Err(
                        "there is no impassable barrier without a fish pass on this unit".into(),
                    );
                }
                priced_units = Some(open as f64);
                let pass = self
                    .ecology
                    .as_ref()
                    .map_or(0.0, |e| e.thresholds.fish_pass_passability);
                let mut effect = format!(
                    "Fish passes at the {open} impassable barrier{} (dams, weirs, sills) of unit {unit} without one: the continuity of the ecological status counts them as open; in surveys about {:.0} % of the migrating fish get through a fish pass",
                    if open == 1 { "" } else { "s" },
                    100.0 * pass
                );
                let outlook = self.outlook_text(game, action);
                if !outlook.is_empty() {
                    effect.push('.');
                    effect.push_str(&outlook);
                }
                effect
            }
            Action::RiverRestoration { unit, km, .. } => {
                let order = self.quote_restoration(game, *unit, *km, &committed)?;
                priced_units = Some(order.units);
                order.effect
            }
            Action::PumpedStorage { unit, capacity_mw } => {
                let h = &self.params.hydropower;
                if *capacity_mw < h.min_pumped_mw || *capacity_mw > h.max_pumped_mw {
                    return Err(format!(
                        "capacity must be between {:.0} and {:.0} MW",
                        h.min_pumped_mw, h.max_pumped_mw
                    ));
                }
                let relief = game
                    .package()
                    .geometry
                    .get(*unit)
                    .map_or(0.0, |g| g.mean_elevation_m);
                if relief < h.pumped_min_elevation_m {
                    return Err(format!(
                        "pumped storage needs mountains: the unit lies at {relief:.0} m on average, at least {:.0} m",
                        h.pumped_min_elevation_m
                    ));
                }
                warnings.push(
                    "builds an upper and a lower basin in a side valley; the river is not touched"
                        .into(),
                );
                format!(
                    "Stores night and weekend power and runs {capacity_mw:.0} MW in the peak hours instead of gas plants; pumping loses about a fifth of the energy"
                )
            }
            Action::Recharge {
                unit,
                kind,
                capacity_m3d,
            } => {
                check_unit(*unit)?;
                self.quote_recharge(game, *unit, *kind, *capacity_m3d, &committed)?
            }
            Action::Desalination { unit, capacity_m3d } => {
                check_unit(*unit)?;
                self.quote_desalination(game, *unit, *capacity_m3d, &committed)?
            }
            Action::Floodplain { .. }
            | Action::StormWater { .. }
            | Action::SoilCare { .. }
            | Action::BufferStrip { .. } => {
                let (effect, units) =
                    self.quote_flood_land(game, action, &committed, &mut warnings)?;
                priced_units = units;
                effect
            }
            Action::Station { type_id, unit } => {
                let t = game
                    .knowledge
                    .network
                    .types
                    .get(type_id)
                    .ok_or_else(|| format!("unknown station type {type_id}"))?;
                if !game
                    .knowledge
                    .tree
                    .station_types(game.knowledge.owned())
                    .contains(type_id)
                {
                    return Err(format!(
                        "{} needs research first (see the research panel)",
                        t.name
                    ));
                }
                match (t.wide_area, unit) {
                    (true, None) => {}
                    (true, Some(_)) => return Err(format!("{} serves the whole basin", t.name)),
                    (false, None) => return Err(format!("{} needs a unit", t.name)),
                    (false, Some(u)) => {
                        check_unit(*u)?;
                        if committed.iter().any(|a| matches!(a, Action::Station { type_id: ty, unit: Some(x) } if ty == type_id && x == u))
                            || game
                                .knowledge
                                .network
                                .stations
                                .iter()
                                .any(|s| &s.type_id == type_id && s.location == Location::Unit(*u))
                        {
                            return Err("there is already a station of this type here".into());
                        }
                    }
                }
                let measures: Vec<String> = t
                    .channels
                    .iter()
                    .map(|c| measurand_words(c.measurand).to_string())
                    .collect();
                format!("{} measures {}", t.name, measures.join(", "))
            }
        };
        let mut order = action.build_order(&self.cfg, &self.params, length_km)?;
        if let Some(units) = priced_units {
            order.units = units;
        }
        order.units = self.retention_priced(action, order.units);
        let def = self.cfg.project(&order.project).ok_or("project missing")?;
        let base = projects::capex_meur(def, order.units, order.length_km);
        let price = self.work_price(&def.id);
        let capex = base * price.building;
        if let (Some(last), true) = (self.last.as_ref(), capex > 0.0) {
            let revenue = (last.turn.budget.tax_revenue + last.turn.budget.tariff_revenue) * 4.0;
            let limit = self.cfg.rules.budget.debt_limit_years_revenue * revenue;
            if last.turn.budget.debt_after + capex > limit {
                warnings.push(format!(
                    "debt would pass the limit of {limit:.0} million EUR: construction stalls"
                ));
            }
        }
        // Siting: the hazard record of the unit.
        if let Some(w) = action.site_unit().and_then(|u| self.hazard_warning(u)) {
            warnings.push(w);
        }
        Ok(Quote {
            capex_meur: capex,
            build_seasons: def.build_seasons.max(1),
            running_meur_year: running_meur_year(def, base, price, 1.0),
            price: self.price_note(def, base, price),
            length_km,
            effect,
            warnings,
        })
    }

    /// Placement and effect of a hydropower order: the unit's river must carry the plant's
    /// design flow at a sensible head; an upgrade needs a plant on the unit.
    fn quote_hydropower(
        &self,
        unit: usize,
        capacity_mw: f64,
        upgrade: bool,
        committed: &[Action],
        warnings: &mut Vec<String>,
    ) -> Result<String, String> {
        let h = &self.params.hydropower;
        if capacity_mw < h.min_mw || capacity_mw > h.max_mw {
            return Err(format!(
                "capacity must be between {:.0} and {:.0} MW",
                h.min_mw, h.max_mw
            ));
        }
        let hydro = self
            .hydro
            .as_ref()
            .ok_or("this game has no hydropower tables")?;
        let mean = hydro.mean_m3s(unit);
        if upgrade {
            let Some(p) = hydro
                .plants()
                .iter()
                .filter(|p| p.plant.unit == unit && p.plant.capacity_mw > 0.0)
                .max_by(|a, b| a.plant.capacity_mw.total_cmp(&b.plant.capacity_mw))
            else {
                return Err("there is no hydropower plant on this unit to upgrade".into());
            };
            if capacity_mw > h.max_upgrade_share * p.plant.capacity_mw {
                return Err(format!(
                    "an upgrade adds at most {:.0} percent of the plant ({:.0} MW)",
                    100.0 * h.max_upgrade_share,
                    h.max_upgrade_share * p.plant.capacity_mw
                ));
            }
            return Ok(format!(
                "New turbines for {}: {:.0} MW more, a higher design flow and more output in wet seasons",
                p.plant.name, capacity_mw
            ));
        }
        if mean < h.min_mean_flow_m3s {
            return Err(format!(
                "the river of this unit carries {mean:.1} m3/s on average; a plant needs at least {:.0} m3/s",
                h.min_mean_flow_m3s
            ));
        }
        let new_here = committed
            .iter()
            .filter(
                |a| matches!(a, Action::Hydropower { unit: u, upgrade: false, .. } if *u == unit),
            )
            .count();
        let existing = hydro
            .plants()
            .iter()
            .filter(|p| p.plant.unit == unit && p.plant.capacity_mw > 0.0)
            .count();
        if existing + new_here >= h.max_plants_per_unit {
            return Err(format!(
                "this river stretch already has {} plants; at most {}",
                existing + new_here,
                h.max_plants_per_unit
            ));
        }
        let d = &hydro.defaults;
        let q = d.design_factor_run_of_river * mean;
        let head = capacity_mw
            / (upstream_sim::hydropower::RHO_WATER
                * upstream_sim::hydropower::G
                * q
                * d.efficiency_run_of_river
                * 1e-6);
        if head > h.max_head_m {
            return Err(format!(
                "{capacity_mw:.0} MW would need a head of {head:.0} m at this river's design flow ({q:.0} m3/s); at most {:.0} m",
                h.max_head_m
            ));
        }
        warnings.push(format!(
            "a weir and a diversion of {head:.0} m head: the reach below keeps only the residual flow the law asks for; environmental groups and anglers object"
        ));
        Ok(format!(
            "A run-of-river plant of {capacity_mw:.0} MW for a design flow of {q:.0} m3/s; its power is sold, half of the sales go to the fund"
        ))
    }

    // ----- the queue ---------------------------------------------------------------------

    /// Queues a build order for the end of the season. Returns its index in the plan.
    pub fn plan(&mut self, game: &Game, action: Action) -> Result<usize, String> {
        self.need_office()?;
        self.queue(game, action)
    }

    /// Queues an order of the player or of a government without the player.
    fn queue(&mut self, game: &Game, mut action: Action) -> Result<usize, String> {
        self.quote(game, &action)?;
        let flood_units = match &action {
            Action::StormWater { .. } | Action::SoilCare { .. } | Action::BufferStrip { .. } => {
                self.quote_flood_land(game, &action, &self.committed(), &mut Vec::new())?
                    .1
                    .unwrap_or(0.0)
            }
            _ => 0.0,
        };
        // Land-use and wastewater orders carry their cost weight (what the quote priced).
        match &mut action {
            Action::LandUse {
                unit,
                targets,
                units,
            } => *units = self.scape.land_use_order(game, *unit, targets)?.0.units,
            Action::Wetland { unit, share, units } => {
                *units = self.scape.wetland_order(game, *unit, *share)?.units;
            }
            Action::Wastewater { unit, level, units } => {
                *units = self.scape.wastewater_order(game, *unit, level)?.units;
            }
            Action::FloodProtection { unit, persons } => {
                *persons = self.flood_zone_people(&self.demand_now(game), *unit);
            }
            Action::EmergencyPower { unit, persons } => {
                *persons = self
                    .demand_now(game)
                    .get(*unit)
                    .map_or(0.0, |r| r.connected_population);
            }
            Action::FishPass { unit, barriers } => {
                *barriers = self.open_barriers(game, *unit) as f64;
            }
            Action::RiverRestoration { unit, km, units } => {
                let order = self.quote_restoration(game, *unit, *km, &self.committed())?;
                (*km, *units) = (order.km, order.units);
            }
            Action::StormWater { units, .. }
            | Action::SoilCare { units, .. }
            | Action::BufferStrip { units, .. } => {
                *units = flood_units;
            }
            _ => {}
        }
        self.plan_builds.push(action);
        Ok(self.plan_builds.len() - 1)
    }

    /// Removes a queued order.
    pub fn unplan(&mut self, index: usize) -> bool {
        if index < self.plan_builds.len() {
            self.plan_builds.remove(index);
            true
        } else {
            false
        }
    }

    /// Number of orders of the open plan: builds, laws, research, treaties and the maintenance
    /// level.
    pub fn planned_orders(&self) -> usize {
        self.plan_builds.len()
            + self.plan_policies.len()
            + self.plan_politics.len()
            + self.plan_research.len()
            + self.plan_diplomacy.len()
            + self.plan_removals.len()
            + usize::from(self.plan_maintenance.is_some())
    }

    pub fn planned(&self) -> &[Action] {
        &self.plan_builds
    }

    /// Queued orders, projects being built and working projects (those the player ordered).
    pub fn projects(&self) -> Vec<ProjectView> {
        let mut v = Vec::new();
        for a in &self.plan_builds {
            let capex = self
                .cfg
                .project(a.project_id())
                .and_then(|d| {
                    a.build_order(&self.cfg, &self.params, 0.0)
                        .ok()
                        .map(|mut o| {
                            o.units = self.retention_priced(a, o.units);
                            (d, o)
                        })
                })
                .map_or(0.0, |(d, o)| {
                    let len = match a {
                        Action::Pipeline { from, to, .. } => self.pipeline_length_km(*from, *to),
                        _ => 0.0,
                    };
                    projects::capex_meur(d, o.units, if d.per_100km { len } else { o.length_km })
                        * self.work_price(&d.id).building
                });
            v.push(ProjectView {
                uid: 0,
                leaving: false,
                kind: a.project_id(),
                label: a.label(),
                planned: true,
                building: false,
                seasons_left: self
                    .cfg
                    .project(a.project_id())
                    .map_or(0, |d| d.build_seasons.max(1)),
                condition: 1.0,
                capex_meur: capex,
            });
        }
        for p in &self.state.projects {
            let Some(meta) = self.meta.get(&p.uid) else {
                continue;
            };
            let capex = self.cfg.project(&p.def).map_or(0.0, |d| {
                projects::capex_meur(d, p.units, p.length_km) * self.work_price(&d.id).building
            });
            let (building, left) = match p.phase {
                ProjectPhase::Building { seasons_left } => (true, seasons_left),
                ProjectPhase::Operating => (false, 0),
            };
            v.push(ProjectView {
                uid: p.uid,
                leaving: self.plan_removals.contains(&p.uid),
                kind: meta.action.project_id(),
                label: meta.action.label(),
                planned: false,
                building,
                seasons_left: left,
                condition: p.condition,
                capex_meur: capex,
            });
        }
        v
    }

    /// Cost of a kind of work this season against the prices of 2020.
    pub(crate) fn work_price(&self, project: &str) -> WorkPrice {
        work_costs::work_price(&self.cfg, &self.state, project)
    }

    fn price_note(&self, def: &ProjectDef, base: f64, price: WorkPrice) -> Option<PriceNote> {
        WorkPrices::new(&self.cfg, &self.state)?;
        let running = running_meur_year(def, base, WorkPrice::BASE, 1.0);
        Some(PriceNote {
            base_meur: base,
            building: price.building,
            running: if running > 0.0 {
                running_meur_year(def, base, price, 1.0) / running
            } else {
                1.0
            },
            page: format!(
                "price:{}",
                self.cfg.projects.iter().position(|d| d.id == def.id)?
            ),
        })
    }

    // ----- research ----------------------------------------------------------------------

    /// Cost of a node in million EUR.
    pub fn research_cost_meur(&self, game: &Game, id: &str) -> Option<f64> {
        game.knowledge.tree.node(id).map(|n| {
            n.cost_units
                * self.params.research.meur_per_cost_unit
                * upstream_game::world_events::research_cost_factor(&self.cfg, &self.state, id)
        })
    }

    /// Research time of a node in seasons (historic events may shorten it).
    fn research_seasons(&self, id: &str, base: u32) -> u32 {
        upstream_game::world_events::research_seasons(&self.cfg, &self.state, id, base)
    }

    /// Why a node waits for a historic event that has not happened yet ("" when it does not).
    fn research_wait(&self, id: &str) -> Option<String> {
        upstream_game::world_events::research_waits_for(&self.cfg, &self.state, id)
            .map(|ev| format!("does not exist before {}", ev.year()))
    }

    /// The whole tree with the state of every node.
    pub fn research_list(&self, game: &Game) -> Vec<ResearchEntry> {
        let year = self.game_year(game);
        let owned = game.knowledge.owned();
        game.knowledge
            .tree
            .nodes
            .iter()
            .map(|n| {
                let job = self.jobs.iter().find(|j| j.id == n.id);
                let blocked = match game.knowledge.tree.can_start(&n.id, year, owned) {
                    Ok(()) => self.research_wait(&n.id).unwrap_or_default(),
                    Err(b) => describe_blocked(&game.knowledge.tree, &b),
                };
                ResearchEntry {
                    id: n.id.clone(),
                    name: n.name.clone(),
                    tier: n.tier,
                    cost_meur: self.research_cost_meur(game, &n.id).unwrap_or_default(),
                    running_meur_year: self.research_running_meur_year(game, &n.id),
                    build_seasons: self.research_seasons(&n.id, n.build_turns),
                    earliest_year: upstream_game::world_events::opening_event(&self.cfg, &n.id)
                        .map_or(n.earliest_year, |e| e.year().max(n.earliest_year)),
                    owned: owned.contains(&n.id),
                    in_progress: job.is_some(),
                    seasons_left: job.map_or(0, |j| j.seasons_left),
                    planned: self.plan_research.contains(&n.id),
                    blocked,
                }
            })
            .collect()
    }

    /// Queues a research node (prerequisites and the real-year gate are checked).
    pub fn plan_research(&mut self, game: &Game, id: &str) -> Result<(), String> {
        self.need_office()?;
        self.queue_research(game, id)
    }

    fn queue_research(&mut self, game: &Game, id: &str) -> Result<(), String> {
        let year = self.game_year(game);
        game.knowledge
            .tree
            .can_start(id, year, game.knowledge.owned())
            .map_err(|b| describe_blocked(&game.knowledge.tree, &b))?;
        if let Some(why) = self.research_wait(id) {
            return Err(why);
        }
        if self.jobs.iter().any(|j| j.id == id) {
            return Err("already in progress".into());
        }
        if self.plan_research.iter().any(|p| p == id) {
            return Err("already queued".into());
        }
        self.plan_research.push(id.to_string());
        Ok(())
    }

    pub fn unplan_research(&mut self, id: &str) -> bool {
        let n = self.plan_research.len();
        self.plan_research.retain(|p| p != id);
        self.plan_research.len() != n
    }

    // ----- laws --------------------------------------------------------------------------

    /// The policies relevant to water, with their state.
    pub fn policy_views(&self) -> Vec<PolicyView> {
        self.cfg
            .policies
            .iter()
            .filter_map(|d| {
                let ps = self.state.policy(&d.id)?;
                let level_text = if d.kind == PolicyKind::Allocation {
                    d.choices
                        .iter()
                        .find(|c| Some(&c.id) == ps.choice.as_ref())
                        .map_or_else(String::new, |c| c.explain.clone())
                } else {
                    policy_text::level_text(d, ps.level, &self.text_context())
                };
                Some(PolicyView {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    kind: d.kind,
                    min: d.min,
                    max: d.max,
                    default: d.default,
                    level: ps.level,
                    choice: ps.choice.clone().unwrap_or_default(),
                    choices: d
                        .choices
                        .iter()
                        .map(|c| (c.id.clone(), c.name.clone(), c.explain.clone()))
                        .collect(),
                    explain: d.display.explain.clone(),
                    level_text,
                    pending_level: ps.pending.as_ref().map(|p| p.level),
                    pending_choice: ps.pending.as_ref().and_then(|p| p.choice.clone()),
                    pending_seasons: ps.pending.as_ref().map_or(0, |p| p.seasons_left),
                    enforcement: ps.enforcement,
                    delay_seasons: d.delay_seasons,
                    capital_cost: d.capital_cost,
                    planned: self.plan_policies.iter().any(|a| match a {
                        PolicyAction::Enact { id, .. } | PolicyAction::Repeal { id } => *id == d.id,
                        PolicyAction::SetEnforcement { .. } => false,
                    }),
                })
            })
            .collect()
    }

    /// Country values the level texts need (reference tariff, current GDP).
    fn text_context(&self) -> policy_text::TextContext {
        policy_text::TextContext::new(&self.cfg, self.state.gdp_meur_year)
    }

    /// Effects of enacting `level`/`choice` of policy `id` against the law in force: the change of
    /// every group's target approval (display name, points; groups without a change left out)
    /// and the enforcement cost at full enforcement, million EUR per year at the present
    /// population (`upstream_game::policy::enforcement_cost_meur`, without the low-approval
    /// surcharge).
    pub fn policy_effects(
        &self,
        id: &str,
        level: f64,
        choice: Option<&str>,
    ) -> (Vec<(String, f64)>, f64) {
        let (Some(def), Some(ps)) = (self.cfg.policy(id), self.state.policy(id)) else {
            return (Vec::new(), 0.0);
        };
        let now = policy::stance_points(def, ps.level, ps.choice.as_deref());
        let next = policy::stance_points(def, level, choice);
        let (now, next) = if def.approval {
            (now, next)
        } else {
            Default::default()
        };
        let mut groups: Vec<String> = now.iter().chain(&next).map(|s| s.0.clone()).collect();
        groups.dedup();
        let mut out: Vec<(String, f64)> = Vec::new();
        for g in groups {
            if out.iter().any(|o| o.0 == g) {
                continue;
            }
            let get = |v: &[(String, f64)]| v.iter().filter(|s| s.0 == g).map(|s| s.1).sum::<f64>();
            let delta = get(&next) - get(&now);
            if delta.abs() > 0.05 {
                out.push((g, delta));
            }
        }
        let named = out
            .into_iter()
            .map(|(g, p)| {
                (
                    self.cfg
                        .group(&g)
                        .map_or_else(|| g.clone(), |d| d.name.clone()),
                    p,
                )
            })
            .collect();
        let in_force = (level - def.default).abs() > 1e-9 || choice.is_some();
        let scale = self.state.population / self.cfg.rules.budget.reference_population;
        let enforcement = if in_force {
            def.enforcement_cost_meur * scale * 4.0
        } else {
            0.0
        };
        (named, enforcement)
    }

    /// Sentence for the player of `level` of the numeric policy `id` (`[policy.display]`).
    pub fn policy_level_text(&self, id: &str, level: f64) -> Option<String> {
        let d = self.cfg.policy(id)?;
        Some(policy_text::level_text(d, level, &self.text_context()))
    }

    /// State with the queued policy actions applied, for validation and costs.
    fn scratch_state(&self) -> CountryState {
        let mut st = self.politics_scratch();
        for a in &self.plan_policies {
            let _ = apply_policy(&self.cfg, &mut st, a);
        }
        st
    }

    /// Motion for `level`/`choice` of policy `id` on top of the queued actions while the player is
    /// in opposition: cost, chance and the compromise the government would pass. `None` in office.
    pub fn quote_motion(
        &self,
        id: &str,
        level: f64,
        choice: Option<&str>,
    ) -> Option<Result<Motion, String>> {
        let st = self.scratch_state();
        upstream_game::politics::by_motion(&self.cfg, &st, id).then(|| {
            let ask = Ask::Change { level, choice };
            opposition::motion(&self.cfg, &st, id, ask)
        })
    }

    /// Political capital and delay of enacting `level`/`choice` of policy `id` on top of the
    /// queued actions: `(capital, delay in seasons, money in million EUR)`. In opposition those of
    /// the motion ([`Self::quote_motion`]).
    pub fn quote_policy(
        &self,
        id: &str,
        level: f64,
        choice: Option<&str>,
    ) -> Result<(f64, u32, f64), String> {
        if let Some(m) = self.quote_motion(id, level, choice) {
            return m.map(|m| (m.capital, m.delay_seasons, m.money_meur));
        }
        let mut st = self.scratch_state();
        let e = policy::enact(&self.cfg, &mut st, id, level, choice)?;
        Ok((e.capital_spent, e.delay_seasons, e.money_meur))
    }

    /// Queues a law (replacing an earlier queued action on the same policy).
    pub fn plan_policy(
        &mut self,
        id: &str,
        level: f64,
        choice: Option<&str>,
    ) -> Result<(), String> {
        self.quote_policy(id, level, choice)?;
        self.plan_policies.retain(|a| !policy_action_is(a, id));
        self.plan_policies.push(PolicyAction::Enact {
            id: id.to_string(),
            level,
            choice: choice.map(str::to_string),
        });
        Ok(())
    }

    pub fn plan_repeal(&mut self, id: &str) -> Result<(), String> {
        self.cfg
            .policy(id)
            .ok_or_else(|| format!("unknown policy {id}"))?;
        self.plan_policies.retain(|a| !policy_action_is(a, id));
        self.plan_policies
            .push(PolicyAction::Repeal { id: id.to_string() });
        Ok(())
    }

    /// Drops the queued law change of a policy (its enforcement is a lever of its own,
    /// `actions/enforcement.rs`).
    pub fn unplan_policy(&mut self, id: &str) -> bool {
        let n = self.plan_policies.len();
        self.plan_policies.retain(|a| !policy_action_is(a, id));
        self.plan_policies.len() != n
    }

    pub fn plan_maintenance_level(&mut self, level: f64) {
        if self.in_office() {
            self.plan_maintenance = Some(level.clamp(0.0, 1.0));
        }
    }

    // ----- simulation of the season ------------------------------------------------------

    /// Applies infrastructure and inputs to the basin for the coming season.
    /// Standing approval shift from the hydropower the player built (`[hydropower]
    /// approval_per_100mw` of `actions.toml`).
    fn hydropower_shocks(&self) -> Vec<upstream_game::groups::Shock> {
        let mw = self.inputs.capacity.hydropower_mw;
        if mw <= 0.0 {
            return Vec::new();
        }
        self.params
            .hydropower
            .approval_per_100mw
            .iter()
            .map(|(group, points)| upstream_game::groups::Shock {
                label: "hydropower built".into(),
                group: Some(group.clone()),
                points: points * mw / 100.0,
            })
            .collect()
    }

    /// Puts the finished hydropower projects of the player into the fleet.
    fn sync_hydro(&mut self) {
        let Some(hydro) = self.hydro.as_mut() else {
            return;
        };
        for p in &self.state.projects {
            if p.phase != ProjectPhase::Operating || hydro.player.iter().any(|(u, _)| *u == p.uid) {
                continue;
            }
            let Some(meta) = self.meta.get(&p.uid) else {
                continue;
            };
            if let Action::Hydropower {
                unit,
                capacity_mw,
                upgrade,
            } = meta.action
            {
                hydro.add_player_plant(p.uid, unit, capacity_mw, upgrade, self.owners.is_own(unit));
            }
        }
    }

    fn prepare(&mut self, game: &mut Game) -> Result<(), String> {
        // The dynamic population path records the migration factor of the last simulated year
        // before the building ban and the demand rows of the season are taken.
        self.step_population_path(game)?;
        // The building ban of the season acts on the growth of the record people before the
        // season's demand rows are taken.
        self.step_zoning(game);
        // New building land of a new year: the land take and the laws on where it may go.
        self.step_land_take(game);
        self.sync_shared_data(game);
        self.sync_hydro();
        self.sync_fish_passes(game);
        self.sync_protection();
        let infra = self.infrastructure();
        let date = game.current_date();
        let season = date.map_or(Season::Spring, |d| d.season());
        let rows = self.demand_now(game);
        if let Some(climate) = game.climate.as_mut() {
            // The energy mix and the carbon price of the last year set the emissions of the coming
            // game year (`upstream_game::energy`).
            let year = date.map_or(climate.start_year(), |d| d.season_year());
            let bau = climate.bau_mt(year);
            climate.set_multiplier(self.inputs.energy_emissions.multiplier(bau));
            // The player's peat soils (rewetted or drained) change the country's emissions.
            climate.set_land_change_mt(self.peat_change_t() / 1.0e6);
        }
        // Fields: the irrigated area of the year, crop choice and the irrigation programme (food levers).
        if let Some(l) = game.landscape.as_mut() {
            let (shift, expansion) = self.cfg.food.as_ref().map_or((0.0, 0.0), |food| {
                let lv = &food.params.levers;
                (
                    self.inputs.crop_choice_level * lv.crop_choice_max_shift,
                    self.inputs.irrigation_programme_level * lv.irrigation_max_expansion,
                )
            });
            let year = date.map_or(i32::MAX, |d| d.season_year());
            l.set_field_levers(year, shift, expansion);
            l.set_quota(
                self.inputs
                    .law
                    .enforce_permits
                    .then_some(self.inputs.permit_scale),
            );
            l.set_level_rule(self.inputs.well_level_rule_level, self.owners.own_mask());
        }
        self.prepare_landscape(game, &rows);
        self.prepare_borders(game);
        if let Some(d) = date {
            self.model.year = d.year;
        }
        self.works_added_m3d = vec![0.0; self.units];
        if self.follow_demand {
            // Farm wells and river pumps for the irrigated area.
            let (wells, pumps) = (game.landscape.as_ref())
                .map(|l| l.farm_pumps_m3d(self.farm_wells_mm_day))
                .unwrap_or_default();
            if let Some(water) = game.basin_mut().water.as_mut() {
                self.works_added_m3d =
                    self.model
                        .follow_demand(water, &rows, &self.params, (&wells, &pumps));
            }
        }
        // Floodplains, polders, storm water and the compaction of the fields.
        self.apply_flood_land(game);
        // Towns with storm-water basins run the hourly step: their throttle acts within hours.
        {
            let basin = game.basin_mut();
            let with_basin: Vec<usize> = basin
                .storm_basins
                .iter()
                .enumerate()
                .filter(|(_, b)| b.is_some())
                .map(|(u, _)| u)
                .collect();
            if let Some(sd) = basin.subdaily.as_mut() {
                for u in with_basin {
                    if let Some(n) = sd.nested.get_mut(u) {
                        *n = true;
                    }
                }
            }
        }
        let works = self.works(None);
        self.step_land_levers(game, &works);
        self.apply_recharge(game, &infra);
        let basin = game.basin_mut();
        self.model
            .sync(basin, &infra, &self.mean_outflow_m3s, &self.params);
        if let Some(water) = basin.water.as_mut() {
            self.set_season(&self.model, water, &rows, season, &self.inputs);
        }
        // The heat response of the household demand, applied when the season's weather is known.
        self.order_heat(game);
        Ok(())
    }

    /// Rebuilds the demand table's people path from the saved migration factors and the zones
    /// of the package (dynamic scenario; no-op for the static scenarios).
    pub(crate) fn rebuild_population_path(&mut self) -> Result<(), String> {
        let Some(path) = self.cfg.population.as_ref().filter(|p| p.is_dynamic()) else {
            return Ok(());
        };
        if self.population_zones.is_empty() {
            return Ok(());
        }
        let Some(&first) = self.demand.years().last() else {
            return Ok(());
        };
        let last = (path.end_time().ceil() as i32).max(first);
        let n = (last - first) as usize;
        let mut factors = vec![1.0; n];
        let applied = self.population.migration_factors.len().min(n);
        factors[..applied].copy_from_slice(&self.population.migration_factors[..applied]);
        let held = applied.checked_sub(1).map_or(1.0, |i| factors[i]);
        for f in factors[applied..].iter_mut() {
            *f = held;
        }
        let rows = path.dynamic_yearly_factors(&self.population_zones, self.units, first, &factors);
        self.demand.set_people_path(rows)
    }

    /// Records the economic factor of the last simulated year on the net migration and rebuilds
    /// the people path. A worse economy (growth below the reference or high debt) lowers the
    /// factor, a better one raises it.
    fn step_population_path(&mut self, game: &Game) -> Result<(), String> {
        let update = {
            let Some(path) = self.cfg.population.as_ref().filter(|p| p.is_dynamic()) else {
                return Ok(());
            };
            let Some(&first) = self.demand.years().last() else {
                return Ok(());
            };
            let flow_year = self.game_year(game) - 1;
            let last = (path.end_time().ceil() as i32).max(first);
            let n = (last - first) as usize;
            if flow_year >= first && flow_year >= self.state.start_year {
                let growth = self
                    .last
                    .as_ref()
                    .map_or(0.0, |o| o.turn.economy.growth_annual);
                let reference = upstream_game::economy::reference_growth(&self.cfg, &self.state);
                // The economic model gives its own measure: growth or employment over four seasons.
                let growth_dev = self
                    .last
                    .as_ref()
                    .and_then(|o| o.turn.economy2.as_ref()?.migration_growth_dev)
                    .unwrap_or(growth - reference);
                let debt_years = self.last.as_ref().map_or(0.0, |o| {
                    upstream_game::economy::debt_in_years_of_revenue(&o.turn.budget)
                });
                let factor = path.settings.migration.factor(growth_dev, debt_years);
                let k = (flow_year - first) as usize;
                (k < n).then_some((k, factor))
            } else {
                None
            }
        };
        if let Some((k, factor)) = update
            && self.population.migration_factors.len() <= k
        {
            self.population.migration_factors.resize(k + 1, 1.0);
            self.population.migration_factors[k] = factor;
        }
        self.rebuild_population_path()
    }

    /// Sets the demands, permits and law of the coming season ([`WaterModel::set_season`]); the
    /// player's demand multipliers and permit scale apply to the player's units only, foreign
    /// units keep the demand of the table, and the law (allocation rule, permits, environmental
    /// flow) does not apply to their nodes (`Node::governed`, `upstream_sim::water_use::allocate`).
    /// The river sources get the mean outflow of their unit, a share of which the environmental flow keeps in the river.
    fn set_season(
        &self,
        model: &WaterModel,
        water: &mut upstream_sim::basin::WaterSystem,
        rows: &[DemandRow],
        season: Season,
        inputs: &SimInputs,
    ) {
        for (s, q) in model.river_source.iter().zip(&self.mean_outflow_m3s) {
            water.sources[*s].mean_flow_m3d = q * 86_400.0;
        }
        let setup = SeasonSetup::new(rows, season, inputs);
        for (u, node) in water.nodes.iter_mut().enumerate() {
            node.governed = self.owners.is_own(u);
        }
        if let (Some(t), Some(works)) = (&self.works, water.works.as_mut()) {
            t.open_season(
                works,
                f64::from(model.year),
                (inputs.works_multiplier, inputs.permit_scale),
                &self.params,
                &self.mean_outflow_m3s,
                |u| self.owners.is_own(u),
            );
        }
        if !self.owners.has_foreign() {
            model.set_season(water, &setup, &self.params);
            return;
        }
        let neutral = SeasonSetup {
            multipliers: [1.0; 5],
            permit_scale: 1.0,
            ..SeasonSetup::new(rows, season, inputs)
        };
        model.set_season(water, &neutral, &self.params);
        let foreign: Vec<(usize, Vec<_>)> = (0..rows.len().min(water.nodes.len()))
            .filter(|u| !self.owners.is_own(*u))
            .map(|u| (u, water.nodes[u].demands.clone()))
            .collect();
        model.set_season(water, &setup, &self.params);
        for (u, demands) in foreign {
            water.nodes[u].demands = demands;
        }
    }

    /// Landscape and quality levers of the coming season: population, the fertiliser and
    /// road-salt laws, the border-flow factors, the one-time effects of finished land-use and
    /// wastewater projects and the treatment trains of the working plants.
    /// The field seasons finished since the last harvest year on the player's units, per crop
    /// (`upstream_game::food::CropHarvest`).
    fn harvest_year(&self, game: &mut Game) -> Vec<upstream_game::food::CropHarvest> {
        let Some(l) = game.landscape.as_mut() else {
            return Vec::new();
        };
        let (harvests, names) = l.take_harvests();
        let mut out: BTreeMap<usize, upstream_game::food::CropHarvest> = BTreeMap::new();
        for h in harvests.iter().filter(|h| self.owners.is_own(h.unit)) {
            let c = out
                .entry(h.crop)
                .or_insert_with(|| upstream_game::food::CropHarvest {
                    crop: names.get(h.crop).cloned().unwrap_or_default(),
                    ..Default::default()
                });
            c.area_ha += h.area_ha;
            if h.irrigated {
                c.irrigated_ha += h.area_ha;
            }
            c.yield_ratio += h.area_ha * h.yield_ratio;
            c.etc_mm += h.area_ha * h.etc_mm;
            c.irrigation_mm += h.area_ha * h.irrigation_mm;
        }
        out.into_values()
            .filter(|c| c.area_ha > 0.0)
            .map(|mut c| {
                c.yield_ratio /= c.area_ha;
                c.etc_mm /= c.area_ha;
                c.irrigation_mm /= c.area_ha;
                c
            })
            .collect()
    }

    fn prepare_landscape(&mut self, game: &mut Game, rows: &[DemandRow]) {
        if game.landscape.is_none() {
            return;
        }
        // One-time effects of finished projects.
        let finished: Vec<(u32, Action)> = self
            .state
            .projects
            .iter()
            .filter(|p| p.phase == ProjectPhase::Operating)
            .filter_map(|p| Some((p.uid, self.meta.get(&p.uid)?.action.clone())))
            .filter(|(_, a)| {
                matches!(
                    a,
                    Action::LandUse { .. } | Action::Wetland { .. } | Action::Wastewater { .. }
                )
            })
            .collect();
        for (uid, action) in finished {
            if !self.scape.mark_applied(uid) {
                continue;
            }
            match action {
                Action::LandUse { unit, targets, .. } => {
                    if let Ok((_, shares)) = self.scape.land_use_order(game, unit, &targets)
                        && let Some(mut ls) = game.landscape.take()
                    {
                        ls.change_land_use(game.basin_mut(), unit, &shares);
                        game.landscape = Some(ls);
                    }
                }
                Action::Wetland { unit, share, .. } => {
                    if let Ok(order) = self.scape.wetland_order(game, unit, share)
                        && let Some(mut ls) = game.landscape.take()
                    {
                        ls.set_wetland_share(game.basin_mut(), unit, order.share);
                        game.landscape = Some(ls);
                    }
                }
                Action::Wastewater { unit, level, .. } => {
                    if let (Some(level), Some(q)) = (
                        crate::landscape_actions::level_of(&level),
                        game.landscape.as_mut().and_then(|l| l.quality.as_mut()),
                    ) {
                        q.upgrade_plants(unit, level);
                    }
                }
                _ => {}
            }
        }
        // Treatment trains of the working plants.
        let plants: Vec<(usize, String, f64)> = self
            .state
            .projects
            .iter()
            .filter(|p| p.phase == ProjectPhase::Operating)
            .filter_map(|p| match &self.meta.get(&p.uid)?.action {
                Action::Treatment {
                    unit,
                    capacity_m3d,
                    train,
                } => Some((*unit, train.clone(), capacity_m3d * p.condition)),
                _ => None,
            })
            .collect();
        let trains = self.scape.node_trains(self.units, &plants, |u, cap| {
            TreatmentLevel::of(cap, rows[u].public_withdrawal(), &self.params.treatment)
                != TreatmentLevel::None
        });
        // Groundwater protection zones: the nitrogen surplus around the public intakes and the
        // zone's water at the intakes (per-intake mixing share).
        let protection = self.protection_multipliers(game);
        let protection_intake = self.protection_intake_multipliers(game);
        let Some(mut ls) = game.landscape.take() else {
            return;
        };
        if let Some(q) = ls.quality.as_mut() {
            q.set_protection_multipliers(&protection);
            q.set_protection_intakes(&protection_intake);
            let pop: Vec<f64> = rows.iter().map(|r| r.population).collect();
            let conn: Vec<f64> = rows.iter().map(|r| r.connected_population).collect();
            q.set_population(&pop, &conn);
            q.set_sewer_lead(self.state.grants.lead_years);
            q.set_policy_multipliers(
                self.inputs.fertiliser_surplus_multiplier,
                self.inputs.road_salt_multiplier,
            );
            // The laws and the connection lead act on the player's units only.
            if self.owners.has_foreign() {
                q.set_governed(&self.owners.own_mask());
            }
        }
        // Public health of the coming season: healthcare level from the knowledge tree, the
        // public-health law, and the cholera cases that enter the country.
        let rules = &self.cfg.rules.cholera;
        let care = if self.has_feature(game, &rules.rehydration_feature) {
            rules.care_rehydration
        } else {
            rules.care_base
        };
        let measures = PublicHealth {
            care_level: care,
            exposure_multiplier: self.inputs.public_health_multiplier,
            scale: self.scale(rows),
        };
        let imports = self.inputs.cholera_imports + dev_cholera_imports(self.state.season);
        let basin = game.basin_mut();
        ls.set_border_factors(basin, &self.inputs.border_flow_factor, |u| {
            self.owners.is_own(u)
        });
        if let Some(s) = basin.quality.as_mut().and_then(|q| q.supply.as_mut()) {
            s.node_trains = trains;
            s.measures = measures;
            // Units abroad: no public-health law and the base care level of the rules (the
            // player's research does not reach their hospitals); the imports enter the player's
            // country only.
            if self.owners.has_foreign() {
                s.governed = self.owners.own_mask();
                s.foreign_measures = PublicHealth {
                    care_level: rules.care_base,
                    exposure_multiplier: 1.0,
                    scale: measures.scale,
                };
            }
            s.introduce_cholera(imports);
        }
        game.landscape = Some(ls);
    }

    /// Whether the owned research nodes unlock the feature tag.
    pub fn has_feature(&self, game: &Game, feature: &str) -> bool {
        game.knowledge
            .tree
            .unlocks(game.knowledge.owned())
            .contains(feature)
    }

    /// Plays one season: infrastructure and law in force are applied, the season is simulated,
    /// the queued decisions go to the society crate, and the result is the outcome.
    pub fn advance(&mut self, game: &mut Game) -> Result<&SeasonOutcome, String> {
        if self.state.status != GameStatus::Running {
            return Err("the game is over".into());
        }
        if let Some(c) = game
            .climate
            .as_ref()
            .filter(|c| c.past_horizon(game.current_date()))
        {
            return Err(format!(
                "the simulated climate ends in {}",
                c.last_playable_year()
            ));
        }
        self.govern(game);
        self.prepare(game)?;
        let rows = self.demand_now(game);
        let date = game.current_date().ok_or("the forcing series has ended")?;
        self.watch_snow(game);
        let mut report = game
            .advance_season()
            .ok_or("no full season left in the forcing")?;
        // The abstraction of the public wells and springs (the recharge areas of the protection
        // zones, `actions/zoning.rs`).
        self.step_intakes(game, &report.allocations);
        // Hydropower of the season on the simulated flows, with the laws in force.
        let hydro_season = self.hydro.as_mut().map(|h| {
            h.step_season(
                date.season_year(),
                date.season().index(),
                report.start,
                &report.daily_unit_outflow_m3s,
                self.inputs.residual_flow_level,
                self.inputs.peaking_limit_level,
            )
        });
        let energy = hydro_season.as_ref().map(|hs| {
            let mut energy = upstream_game::energy::EnergySummary {
                season_in_year: date.season().index(),
                year: date.season_year(),
                hydro_gwh: hs.national_gwh,
                hydro_ref_gwh: hs.national_ref_gwh,
                player_plants_gwh: hs.player_gwh,
                river_stress: hs.river_stress,
                hydro_loss_share: hs.loss_share,
                pumped_mw: self.inputs.capacity.pumped_storage_mw,
                peak_shift_gwh: hs.peak_shift_gwh,
                ..Default::default()
            };
            // Degree days of the season against the weather the electricity record belongs to.
            self.degree_days(game, &report, &mut energy);
            self.power_hours(game, &report, &mut energy);
            energy
        });
        // Large outages take their share off the use of water before anybody counts it.
        let balance = energy.as_ref().and_then(|e| self.balance_ahead(e));
        let outage = balance
            .as_ref()
            .and_then(|b| self.outage_season(game, &mut report, date.season().index(), b, &rows));
        if let Some(w) = game.take_season_water() {
            self.explain
                .remember(crate::explain::record::SeasonWater::new(
                    (report.year, report.season),
                    w,
                    &report.allocations,
                ));
        }
        // The sectors (national supply) count the player's units, the per-unit lines every unit.
        let mut supply = SupplyReport::from_allocations(&report.allocations, &self.model);
        if self.owners.has_foreign() && !self.trial {
            supply.sectors = SupplyReport::from_allocations(
                &self.own_allocations(&report.allocations),
                &self.model,
            )
            .sectors;
        }
        let nodes = game.basin_mut().season_report();
        self.scape.nodes.clone_from(&nodes);
        if let Some(l) = game.landscape.as_mut() {
            l.prev_nodes = std::mem::replace(&mut l.last_nodes, nodes.clone());
        }

        // Summary for the society crate.
        let k = self.scale(&rows);
        let capital = self.capital_supply(game, &rows, &supply, &report);
        let treatment = self.treatment_levels(&rows);
        let (mut summary, safe_share) =
            self.summary(game, &rows, &report, &capital, &treatment, k, &nodes);
        let works = (game.basin().water.as_ref())
            .and_then(|w| w.works.as_ref())
            .map(|w| w.season().to_vec())
            .unwrap_or_default();
        summary.works = crate::works_water::by_unit(&works, |u| self.owners.is_own(u));
        // Ecological status of the reaches: replaces the flow-based ecology index.
        if let Some(index) = self.score_ecology(game, &report, hydro_season.as_ref(), date) {
            summary.ecology_index = index;
        }
        if let (Some(hs), Some(energy)) = (&hydro_season, energy) {
            summary.energy = energy;
            // Without the ecology model the diversion reaches count in the flow-based index like
            // the unit reaches.
            let unit_days = report.daily_unit_outflow_m3s.len()
                * (0..self.units).filter(|u| self.owners.is_own(*u)).count();
            if self.ecology.is_none() && hs.ecology_total > 0 && unit_days > 0 {
                let good = summary.ecology_index * unit_days as f64 + hs.ecology_good as f64;
                summary.ecology_index = good / (unit_days + hs.ecology_total) as f64;
            }
        }

        if let Some(o) = &outage {
            (summary.power_closed, summary.power_served) = self.power_closed(o);
        }
        // River ice jams, debris flows and avalanches that hit the supply works of the season.
        let connected: Vec<f64> = rows.iter().map(|r| r.connected_population).collect();
        summary.costs.hazards = self.hazard_damage(&report, &connected);
        summary.transport = self.transport_triggers(game, &report);
        if economy2::model(&self.cfg).is_some_and(|m| m.passengers.is_some()) {
            summary.line_warming_k = game.line_warming_k(report.year);
        }
        // The harvest year of the food system: after the autumn, when the fields of the year are
        // harvested (`upstream_game::food`).
        if self.cfg.food.is_some() && date.season() == Season::Autumn {
            summary.food.harvest = Some((date.season_year(), self.harvest_year(game)));
            summary.food.cropland_factor = game
                .landscape
                .as_ref()
                .and_then(|l| l.cropland_ratio(game.basin(), date.year, |u| self.owners.is_own(u)));
        }

        // Decisions.
        let research = self.plan_research.clone();
        let (mut decisions, accepted) = self.take_decisions(game)?;
        decisions.no_loss = self.run.state.no_loss();
        // Development lever: automated runs through decades without decisions stay in office and
        // go on after a loss.
        decisions.keep_office =
            self.trial || std::env::var_os("UPSTREAM_DEV_KEEP_OFFICE").is_some();
        let keep_office = decisions.keep_office;
        let climate_pledge = game.climate.as_mut().and_then(|c| c.take_pledge());
        decisions.pledge = climate_pledge;
        self.note_decisions(game, date, &decisions, &accepted, &research);
        decisions.world_events = self.news_due(date);
        let removed = self.works_to_remove(&decisions.decommission);
        let before: BTreeMap<u32, bool> = self
            .state
            .projects
            .iter()
            .map(|p| (p.uid, matches!(p.phase, ProjectPhase::Building { .. })))
            .collect();
        let next_uid = self.state.next_uid;
        let mut turn = resolve_turn_with(&self.cfg, &self.state, &summary, &decisions, balance);
        turn.outages = outage.map_or(Vec::new(), |o| {
            o.events.into_iter().map(|e| e.report).collect()
        });
        self.state = turn.state.clone();
        if let Some(m) = self.state.energy.last()
            && self.energy_history.last() != Some(m)
        {
            self.energy_history.push(m.clone());
        }
        if keep_office {
            self.state.status = GameStatus::Running;
            turn.state.status = GameStatus::Running;
        }
        self.inputs = turn.sim_inputs.clone();

        // Register the new projects in order.
        let mut new_uids: Vec<u32> = self
            .state
            .projects
            .iter()
            .map(|p| p.uid)
            .filter(|u| *u >= next_uid)
            .collect();
        new_uids.sort_unstable();
        for (uid, action) in new_uids.iter().zip(accepted) {
            self.meta.insert(
                *uid,
                ProjectMeta {
                    action,
                    ordered_season: self.state.season,
                },
            );
        }
        self.meta
            .retain(|uid, _| self.state.projects.iter().any(|p| p.uid == *uid));
        self.dismantle(game, &removed);

        let mut messages = Vec::new();
        self.collect_messages(&before, &turn, &supply, &capital, &mut messages, game);
        messages.extend(self.outage_messages(&turn.outages));
        messages.extend(self.election_messages(turn.elections.as_ref()));
        messages.extend(self.government_message());
        messages.extend(self.transport_message(turn.economy2.as_ref()));
        messages.extend(self.travel_message(turn.economy2.as_ref()));
        let danger = report.avalanches.as_ref();
        if let Some(text) = danger.and_then(|a| a.message(&game.avalanche_facts.names)) {
            messages.push(Message {
                kind: "avalanche".into(),
                text,
            });
        }
        messages.extend(removed.iter().map(|(_, action, operating)| Message {
            kind: "finished".into(),
            text: if *operating {
                format!("Removed: {}.", action.label())
            } else {
                format!("Construction stopped: {}.", action.label())
            },
        }));
        if let Some(climate) = game.climate.as_mut() {
            for (kind, text) in
                climate.after_turn(&turn.events, self.state.reputation, climate_pledge)
            {
                messages.push(Message { kind, text });
            }
            if let Some(text) = climate.amoc_message(date.season_year()) {
                self.note_amoc(date, &text);
                messages.push(Message {
                    kind: "climate".into(),
                    text,
                });
            }
        }
        self.finish_research(game, &mut messages);
        let mut fired: Vec<String> = turn
            .events
            .iter()
            .filter_map(|e| match e {
                Event::WorldEvent { id } => Some(id.clone()),
                _ => None,
            })
            .collect();
        let output = turn.economy.gdp_meur_year / 4.0;
        fired.extend(self.closure_news(turn.economy2.as_ref(), output));
        fired.extend(self.opening_news(turn.economy2.as_ref(), date));
        fired.extend(self.office_news(&turn.events));
        self.add_front_page(date, fired);
        // Epidemic news first: the panel shows only the first messages of a season.
        messages.sort_by_key(|m| m.kind != "health");
        let playing = self.run.state.phase == upstream_game::modes::Phase::Playing;
        self.record_season(game, date, &mut turn, &summary, &new_uids);
        if self.state.status == GameStatus::Completed {
            messages.push(Message {
                kind: "politics".into(),
                text: "The run is complete: the last season has been played.".into(),
            });
        }
        self.reserve_prev_m3 = capital.reserve_m3;
        self.sync_party_names();
        if !self.trial {
            self.publish_facts(game);
        }
        self.last = Some(SeasonOutcome {
            works,
            year: date.season_year(),
            season: date.season(),
            report,
            supply,
            capital,
            messages,
            turn,
            treatment,
            safe_share,
            summary,
        });
        if !self.trial {
            if playing {
                self.compare_trials(game);
            }
            self.ask_advisors(game);
        }
        Ok(self.last.as_ref().expect("just set"))
    }

    fn capital_supply(
        &self,
        game: &Game,
        rows: &[DemandRow],
        supply: &SupplyReport,
        report: &SeasonReport,
    ) -> CapitalSupply {
        let basin = game.basin();
        let cap = self.capital;
        // The reserve is the water the capital's supply draws on: the water body of its own unit
        // and of the units whose pipelines or historic supply lines feed it, where the body is a
        // supply source. The other lakes and reservoirs upstream (Alpine storage plants, natural
        // lakes) are not the city's: their seasonal drawdown is no countdown to Day Zero.
        let model = &self.model;
        let mut feeding = vec![cap];
        feeding.extend(
            model
                .pipelines
                .iter()
                .filter(|p| p.to == cap)
                .map(|p| p.from),
        );
        feeding.extend(
            model
                .transfers
                .iter()
                .filter(|(t, _)| t.to.contains(&cap) && t.year <= model.year)
                .map(|(t, _)| t.from),
        );
        feeding.sort_unstable();
        feeding.dedup();
        let mut reserve = 0.0;
        for u in feeding {
            let supply_body = model.reservoir_source.get(u).is_some_and(Option::is_some);
            if let (true, Some(b)) = (
                supply_body,
                basin.river.waterbodies.get(u).and_then(Option::as_ref),
            ) {
                reserve += b.storage_m3();
            }
        }
        if let Some(a) = &basin.aquifer {
            // The groundwater under the capital and under the groundwater works whose lines
            // feed it (Vienna's Lobau and Moosbrunn).
            let mut wells = vec![cap];
            wells.extend(
                model
                    .transfers
                    .iter()
                    .filter(|(t, _)| {
                        t.to.contains(&cap)
                            && t.year <= model.year
                            && t.source == crate::water::TransferSource::Aquifer
                    })
                    .map(|(t, _)| t.from),
            );
            wells.sort_unstable();
            wells.dedup();
            for u in wells {
                if let Some(c) = a.cells.get(u) {
                    reserve += self.params.groundwater.usable_reserve_fraction
                        * c.specific_yield
                        * c.area_m2
                        * (a.head[u] - c.bottom_m).max(0.0);
                }
            }
        }
        let (req, del) = supply
            .unit(cap)
            .map_or((0.0, 0.0), |u| (u.requested_m3, u.delivered_m3));
        let days = report.days.max(1) as f64;
        let decline = (self.reserve_prev_m3 - reserve) / days;
        let trend =
            (self.last.is_some() && decline > 1e-6 && reserve > 0.0).then(|| reserve / decline);
        CapitalSupply {
            unit: cap,
            population: rows[cap].population,
            requested_m3: req,
            delivered_m3: del,
            reserve_m3: reserve,
            reserve_prev_m3: self.reserve_prev_m3,
            trend_days: trend,
            crate_days: self.state.day_zero_days,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn summary(
        &self,
        game: &Game,
        rows: &[DemandRow],
        report: &SeasonReport,
        capital: &CapitalSupply,
        treatment: &[TreatmentLevel],
        k: f64,
        nodes: &[NodeSeason],
    ) -> (SeasonSummary, f64) {
        // National figures: only the player's units (foreign units are simulated, not governed).
        let mut b = SummaryBuilder::new();
        let own = self.own_allocations(&report.allocations);
        // Water by unit for the losses of the economic model.
        if upstream_game::economy2::model(&self.cfg).is_some() {
            b.keep_units();
        }
        for a in own.iter() {
            b.add_allocation(a, &self.roles, 1.0);
        }
        let people: f64 = self.own_rows(rows).map(|(_, r)| r.population).sum();
        let connected: f64 = self
            .own_rows(rows)
            .map(|(_, r)| r.connected_population)
            .sum();
        let emissions_index = game.climate.as_ref().map_or(1.0, |c| {
            c.emissions_index(
                game.current_date()
                    .map_or(c.start_year(), |d| d.season_year()),
            )
        });
        if !nodes.is_empty() {
            // Real health outcome of the drinking-water chain of the quality module, of the
            // player's units.
            let (own_nodes, pairs): (Vec<NodeSeason>, Vec<(f64, f64)>) = self
                .own_rows(rows)
                .filter_map(|(u, r)| {
                    let c = r.connected_population.min(r.population);
                    Some((*nodes.get(u)?, (c, r.population - c)))
                })
                .unzip();
            self.scape.add_health(
                &mut b,
                &own_nodes,
                &pairs,
                k,
                self.params.treatment.untreated_safe_share,
            );
        }
        let mut s = b.finish(
            1.0,
            capital.reserve_m3 * k,
            0.5,
            emissions_index,
            self.border_observations(game, report),
        );
        for v in s.requested_m3.iter_mut().chain(s.delivered_m3.iter_mut()) {
            *v *= k;
        }
        s.rural_requested_m3 *= k;
        s.rural_delivered_m3 *= k;
        for r in &mut s.reasons {
            r.shortage_m3 *= k;
        }
        s.capital.requested_m3 *= k;
        s.capital.delivered_m3 *= k;
        s.population = people * k;
        let req: f64 = s.requested_m3.iter().sum();
        let del: f64 = s.delivered_m3.iter().sum();
        let reliability = if req > 0.0 { del / req } else { 1.0 };
        s.served_share = if people > 0.0 {
            (connected / people * reliability).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // Ecology: share of unit-days with a flow of at least the minimum environmental flow
        // (Tennant 1976: 10 percent of the mean annual flow).
        let (mut good, mut total) = (0usize, 0usize);
        for day in &report.daily_unit_outflow_m3s {
            for (u, q) in day.iter().enumerate() {
                if !self.owners.is_own(u) {
                    continue;
                }
                total += 1;
                if *q >= 0.1 * self.mean_outflow_m3s[u] {
                    good += 1;
                }
            }
        }
        s.ecology_index = if total > 0 {
            good as f64 / total as f64
        } else {
            0.5
        };
        // Safe water: people behind a working plant, plus the safe share of the untreated
        // supply (protected springs and groundwater).
        let mut safe = 0.0;
        for (u, r) in self.own_rows(rows) {
            let share = if treatment[u] >= TreatmentLevel::Basic {
                1.0
            } else {
                self.params.treatment.untreated_safe_share
            };
            safe += r.population * share;
        }
        let mut safe_share = if people > 0.0 { safe / people } else { 1.0 };
        if nodes.is_empty() {
            s.health = HealthSummary {
                cases: 0.0,
                deaths: 0.0,
                relative_risk: 1.0,
                safe_share,
                ..HealthSummary::default()
            };
        } else {
            safe_share = s.health.safe_share;
        }
        s.health.surveillance =
            self.has_feature(game, &self.cfg.rules.cholera.surveillance_feature);
        s.costs = self.cost_drivers(game, rows, report, nodes, k);
        (s, safe_share)
    }

    /// Turns the queue into society decisions; returns the builds that will be accepted.
    fn take_decisions(&mut self, game: &Game) -> Result<(Decisions, Vec<Action>), String> {
        let mut d = Decisions {
            policies: std::mem::take(&mut self.plan_policies),
            politics: std::mem::take(&mut self.plan_politics),
            maintenance_level: self.plan_maintenance.take(),
            // Interest groups and the land: wetlands drained or restored so far.
            shocks: {
                let mut v = self.scape.wetland_shocks(game);
                v.extend(self.flood_land_shocks(game));
                v.extend(self.hydropower_shocks());
                v.extend(self.restoration_shocks());
                v.extend(self.ecology_shocks());
                v
            },
            diplomacy: std::mem::take(&mut self.plan_diplomacy),
            decommission: std::mem::take(&mut self.plan_removals),
            ..Decisions::default()
        };
        let mut accepted = Vec::new();
        let mut scratch = self.state.clone();
        for a in std::mem::take(&mut self.plan_builds) {
            let length = match &a {
                Action::Pipeline { from, to, .. } => self.pipeline_length_km(*from, *to),
                _ => 0.0,
            };
            let mut order = a.build_order(&self.cfg, &self.params, length)?;
            order.units = self.retention_priced(&a, order.units);
            if projects::start(&self.cfg, &mut scratch, &order).is_ok() {
                d.builds.push(order);
                accepted.push(a);
            }
        }
        // Research: new jobs start now, money for every running job this season.
        for id in std::mem::take(&mut self.plan_research) {
            if let Some(n) = game.knowledge.tree.node(&id) {
                let seasons = self.research_seasons(&id, n.build_turns).max(1);
                let cost = self.research_cost_meur(game, &id).unwrap_or_default();
                self.jobs.push(ResearchJob {
                    id,
                    seasons_left: seasons,
                    cost_per_season_meur: cost / f64::from(seasons),
                });
            }
        }
        d.research_meur = self.jobs.iter().map(|j| j.cost_per_season_meur).sum();
        let _ = game;
        Ok((d, accepted))
    }

    fn finish_research(&mut self, game: &mut Game, messages: &mut Vec<Message>) {
        for j in &mut self.jobs {
            j.seasons_left = j.seasons_left.saturating_sub(1);
        }
        let (done, running): (Vec<_>, Vec<_>) =
            self.jobs.drain(..).partition(|j| j.seasons_left == 0);
        self.jobs = running;
        for j in done {
            let _ = game.knowledge.grant_node(&j.id);
            let name = game
                .knowledge
                .tree
                .node(&j.id)
                .map_or(j.id.clone(), |n| n.name.clone());
            let unlocks: Vec<String> = game
                .knowledge
                .tree
                .node(&j.id)
                .map(|n| {
                    n.unlocks
                        .iter()
                        .filter_map(|u| u.strip_prefix("station:"))
                        .map(|u| {
                            crate::research_info::station_name(&game.knowledge.network.types, u)
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut text = format!("Research finished: {name}.");
            if !unlocks.is_empty() {
                text += &format!(" You can now build: {}.", unlocks.join(", "));
            }
            messages.push(Message {
                kind: "research".into(),
                text,
            });
        }
    }

    fn collect_messages(
        &mut self,
        before: &BTreeMap<u32, bool>,
        turn: &TurnResult,
        supply: &SupplyReport,
        capital: &CapitalSupply,
        messages: &mut Vec<Message>,
        game: &mut Game,
    ) {
        // Projects that finished: were building before (or were ordered this very turn and
        // have a build time of one season) and operate now.
        let finished: Vec<Action> = self
            .state
            .projects
            .iter()
            .filter(|p| p.phase == ProjectPhase::Operating)
            .filter(|p| before.get(&p.uid).is_none_or(|building| *building))
            .filter_map(|p| self.meta.get(&p.uid).map(|m| m.action.clone()))
            .collect();
        for action in finished {
            if let Action::Station { type_id, unit } = &action {
                let loc = unit.map_or(Location::Basin, Location::Unit);
                let reference = unit.map(|u| self.mean_outflow_m3s[u]);
                if let Err(e) = game.knowledge.add_station(type_id, loc, reference) {
                    messages.push(Message {
                        kind: "rejected".into(),
                        text: format!("Station could not be placed: {e}"),
                    });
                }
            }
            if let Some(m) = self.wetland_message(game, &action) {
                messages.push(m);
                continue;
            }
            messages.push(Message {
                kind: "finished".into(),
                text: format!("Project finished: {}.", action.label()),
            });
        }
        for (_, text) in self
            .scape
            .quality_messages(&self.scape.nodes)
            .into_iter()
            .filter(|(u, _)| self.owners.is_own(*u))
        {
            // Turbid supply is a caution of the season report; other quality notes are briefs.
            let kind = if text.starts_with("Turbid") {
                "turbidity"
            } else {
                "quality"
            };
            messages.push(Message {
                kind: kind.into(),
                text,
            });
        }
        for (_, text) in crate::subdaily_game::season_messages(game)
            .into_iter()
            .filter(|(u, _)| self.owners.is_own(*u))
        {
            messages.push(Message {
                kind: "flash_flood".into(),
                text,
            });
        }
        for (_, text) in crate::sediment_view::season_messages(game)
            .into_iter()
            .filter(|(u, _)| self.owners.is_own(*u))
        {
            messages.push(Message {
                kind: "sediment".into(),
                text,
            });
        }
        // Shortages and their causes.
        let requested = supply.sectors.iter().map(|s| s.requested_m3).sum();
        let rounding = upstream_game::summary::rounding_m3(requested);
        for s in &supply.sectors {
            if s.reliability() < 0.99 && s.requested_m3 > rounding {
                let why = s
                    .reasons
                    .first()
                    .map_or(String::new(), |r| format!(" Main cause: {}.", r.text));
                messages.push(Message {
                    kind: "shortage".into(),
                    text: format!(
                        "Shortage: {} received {:.1} percent of their demand.{why}",
                        sector_name(s.sector),
                        100.0 * s.reliability()
                    ),
                });
            }
        }
        if let Some(days) = capital.countdown_days(self.params.day_zero.show_below_days) {
            messages.push(Message {
                kind: "day_zero".into(),
                text: format!(
                    "Day Zero warning: the town of unit {} runs out of stored water in about {:.0} days at the present rate.",
                    capital.unit, days
                ),
            });
        }
        let before_turn = self.last.as_ref().map(|o| &o.turn);
        for e in &turn.events {
            if diplomacy::already_told(e, before_turn) {
                continue;
            }
            if let Some(m) = self.event_message(e) {
                messages.push(m);
            }
        }
        let _ = game;
    }

    /// Message when a wetland order is finished: what changes from the coming season (the
    /// share is applied in `prepare_landscape`) and how the interest groups take it.
    fn wetland_message(&self, game: &Game, action: &Action) -> Option<Message> {
        let Action::Wetland { unit, share, .. } = action else {
            return None;
        };
        let order = self.scape.wetland_order(game, *unit, *share).ok()?;
        let groups = self
            .scape
            .wetland_approval_text(game, *unit, order.share, |g| {
                self.cfg
                    .group(g)
                    .map_or_else(|| g.to_string(), |d| d.name.clone())
            });
        let text = if order.restore {
            format!(
                "Wetland restored in unit {unit}: {:.0} ha are re-wetted from the coming season ({:.1} percent of the unit). The wetland now holds back runoff of the unit.{groups}",
                order.hectares,
                100.0 * order.share
            )
        } else {
            format!(
                "Wetland drained in unit {unit}: {:.0} ha become farmland from the coming season ({:.1} percent of the unit left). Its stored water runs off and flood peaks are no longer held back.{groups}",
                order.hectares,
                100.0 * order.share
            )
        };
        Some(Message {
            kind: "wetland".into(),
            text,
        })
    }

    // ----- preview -----------------------------------------------------------------------

    /// Weather of the preview ensembles: with a climate (`climate_game.rs`) the record years warmed
    /// to the current game year, or synthetic years of the weather generator where the preview
    /// reaches past the record; else the plain record years.
    fn preview_history<'g>(&mut self, game: &'g Game) -> Result<PreviewWeather<'g>, String> {
        let p = game.package();
        match game.climate.as_ref() {
            Some(c) => c.preview_history(
                p,
                game.cursor(),
                self.params.preview.seed,
                self.params.preview.seasons,
            ),
            None => Ok(self
                .history
                .get_or_insert_with(|| {
                    let co2_rise = |year| p.pet_co2_rise(year);
                    Arc::new(PreviewYears::record(
                        p,
                        p.dates.len(),
                        |_, _| Default::default(),
                        co2_rise,
                    ))
                })
                .view(p, &[], None)),
        }
    }

    /// Basin and water model for the next season, optionally with an action finished or a
    /// different set of inputs.
    fn scenario(
        &self,
        game: &Game,
        extra: Option<&Action>,
        inputs: &SimInputs,
    ) -> (Basin, WaterModel) {
        let mut basin = game.basin().clone();
        let mut model = self.model.clone();
        model.year = game.current_date().map_or(model.year, |d| d.year);
        let mut infra = self.infrastructure();
        if let Some(Action::Wetland { unit, share, .. }) = extra
            && let Ok(order) = self.scape.wetland_order(game, *unit, *share)
        {
            basin.set_wetland_share(*unit, order.share);
        }
        if let Some(a) = extra {
            match a {
                Action::Wells { unit, capacity_m3d } => infra.wells_m3d[*unit] += capacity_m3d,
                Action::Treatment {
                    unit, capacity_m3d, ..
                } => {
                    infra.treatment_m3d[*unit] += capacity_m3d;
                }
                Action::Pipeline {
                    from,
                    to,
                    capacity_m3d,
                } => infra.pipelines.push(PipelineAsset {
                    uid: u32::MAX,
                    from: *from,
                    to: *to,
                    capacity_m3d: *capacity_m3d,
                }),
                Action::Reservoir { unit, capacity_m3 } => infra.reservoirs.push(ReservoirAsset {
                    uid: u32::MAX,
                    unit: *unit,
                    capacity_m3: *capacity_m3,
                }),
                Action::Recharge {
                    unit,
                    kind,
                    capacity_m3d,
                } => {
                    recharge::add_site(&mut infra.recharge, *unit, *kind, *capacity_m3d);
                    if *kind == recharge::RechargeKind::Bank {
                        infra.wells_m3d[*unit] += capacity_m3d;
                    }
                }
                Action::Desalination { unit, capacity_m3d } => {
                    infra.desalination_m3d[*unit] += capacity_m3d;
                }
                Action::Station { .. }
                | Action::LandUse { .. }
                | Action::Wetland { .. }
                | Action::Wastewater { .. }
                | Action::FloodProtection { .. }
                | Action::Floodplain { .. }
                | Action::StormWater { .. }
                | Action::SoilCare { .. }
                | Action::BufferStrip { .. }
                | Action::Hydropower { .. }
                | Action::PumpedStorage { .. }
                | Action::PowerPark { .. }
                | Action::FishPass { .. }
                | Action::RiverRestoration { .. }
                | Action::HazardProtection { .. }
                | Action::EmergencyPower { .. }
                | Action::ElevatedStorage { .. } => {}
            }
        }
        // Floodplain, storm-water and soil orders as if finished; a soil law through `inputs`.
        self.scenario_flood_land(game, &mut basin, extra, inputs);
        // The quality chain does not feed back into the water balance and costs time in an
        // ensemble of many seasons: the previews run without it.
        basin.quality = None;
        model.sync(&mut basin, &infra, &self.mean_outflow_m3s, &self.params);
        recharge::sync_recharge(
            &mut basin,
            &infra,
            &self.mean_outflow_m3s,
            &self.scape.recharge,
        );
        let season = game.current_date().map_or(Season::Spring, |d| d.season());
        let rows = self.demand_now(game);
        if let Some(water) = basin.water.as_mut() {
            self.set_season(&model, water, &rows, season, inputs);
        }
        (basin, model)
    }

    fn run_preview(
        &mut self,
        game: &Game,
        with: (Basin, Option<(usize, PreviewStore)>),
        without: Basin,
        label: &str,
    ) -> Result<Preview, String> {
        let pr = self.params.preview.clone();
        let outlet = game.package().outlet;
        let history = self.preview_history(game)?;
        // The members of the computing path (`compute.rs`): more on the GPU path.
        let members = if game.compute.is_gpu() {
            game.compute.members
        } else {
            pr.members
        };
        let cfg = EnsembleConfig::new(members, pr.seasons, 91, pr.seed);
        let mut targets = vec![Target::Discharge(outlet), Target::Shortage];
        let base_n = targets.len();
        let (with_basin, extra) = with;
        let mut extra_labels: Vec<(String, String)> = Vec::new();
        // Extra series compared with and without the action (`both`) or shown with it only.
        let mut both = false;
        match extra {
            Some((unit, PreviewStore::Reservoir)) => {
                targets.push(Target::WaterbodyStorage(unit));
                extra_labels.push((format!("Reservoir storage, unit {unit}"), "Mm3".into()));
            }
            Some((unit, PreviewStore::Aquifer)) if with_basin.aquifer.is_some() => {
                targets.push(Target::GroundwaterHead(unit));
                extra_labels.push((format!("Groundwater head, unit {unit}"), "m".into()));
            }
            Some((unit, PreviewStore::River)) => {
                // Wetlands act on the floods and low flows of their unit's river.
                targets.push(Target::PeakDischarge(unit));
                targets.push(Target::LowDischarge(unit));
                extra_labels.push((format!("Highest daily flow, unit {unit}"), "m3/s".into()));
                extra_labels.push((format!("Lowest daily flow, unit {unit}"), "m3/s".into()));
                both = true;
            }
            _ => {}
        }
        let names_of_targets = targets.iter().map(run::target_name).collect();
        // The ensemble without the action serves every preview of the same state (`preview_base.rs`).
        let key = preview_base::Key::new(&without, history.source(), &cfg);
        let base_targets = preview_base::targets(outlet, self.units);
        let with_case = Case {
            basin: &with_basin,
            targets: &targets,
        };
        let without_case = Case {
            basin: &without,
            targets: &base_targets,
        };
        let kept = self.preview_base.get(key.as_ref());
        let cases = if kept.is_some() {
            vec![with_case]
        } else {
            vec![with_case, without_case]
        };
        let mut runs = match &game.compute.engine {
            Some(engine) => cases
                .iter()
                .map(|c| {
                    ensemble::run_batched(c.basin, &history, c.targets, &cfg, engine.as_ref(), true)
                })
                .collect::<Result<Vec<_>, _>>()?,
            None => ensemble::run_set(&cases, &history, &cfg)?,
        }
        .into_iter();
        let e_with = runs.next().expect("the ensemble with the action");
        let without_bands = match (kept, runs.next()) {
            (Some(bands), _) => bands,
            (None, Some(e)) => {
                self.preview_base.keep(key, &e);
                e.bands
            }
            (None, None) => unreachable!("the ensemble without the action ran"),
        };
        let without_bands = |target: &Target| {
            let at = base_targets.iter().position(|t| t == target);
            &without_bands[at.expect("a target of every reference ensemble")]
        };
        let factor = {
            let owned = game.knowledge.owned();
            game.knowledge.tree.band_width(
                upstream_sim::observe::Quantity::Flow,
                owned,
                game.package().area_km2(),
            ) * self.shared_outlook(game.package())
        };
        let seasons: Vec<String> = {
            let mut d = game.current_date();
            (0..pr.seasons)
                .map(|_| {
                    let l = d.map_or(String::new(), |x| {
                        format!("{} {}", x.season().code(), x.season_year())
                    });
                    d = d.map(|x| x.next_season_start());
                    l
                })
                .collect()
        };
        let scale = |b: &Band, f: f64| Band {
            p05: b.p05 * f,
            p25: b.p25 * f,
            p50: b.p50 * f,
            p75: b.p75 * f,
            p95: b.p95 * f,
        };
        let mut series = Vec::new();
        let names = [
            ("Outlet discharge".to_string(), "m3/s".to_string()),
            ("Demand not delivered".to_string(), "Mm3".to_string()),
        ];
        for (i, (name, unit)) in names.iter().enumerate() {
            let f = if i == 1 { 1e-6 } else { 1.0 };
            series.push(PreviewSeries {
                label: name.clone(),
                unit: unit.clone(),
                without: without_bands(&targets[i])
                    .iter()
                    .map(|b| scale(b, f))
                    .collect(),
                with: e_with.bands[i].iter().map(|b| scale(b, f)).collect(),
            });
        }
        for (j, (name, unit)) in extra_labels.iter().enumerate() {
            let f = if unit == "Mm3" { 1e-6 } else { 1.0 };
            let zero = Band::from_samples(&[0.0]);
            series.push(PreviewSeries {
                label: name.clone(),
                unit: unit.clone(),
                without: if both {
                    without_bands(&targets[base_n + j])
                        .iter()
                        .map(|b| scale(b, f))
                        .collect()
                } else {
                    vec![zero; pr.seasons]
                },
                with: e_with.bands[base_n + j]
                    .iter()
                    .map(|b| scale(b, f))
                    .collect(),
            });
        }
        // Knowledge fogs the band: the shown width is the raw width times the factor.
        for s in &mut series {
            for list in [&mut s.without, &mut s.with] {
                for b in list.iter_mut() {
                    let (m, f) = (b.p50, factor);
                    *b = Band {
                        p05: m + (b.p05 - m) * f,
                        p25: m + (b.p25 - m) * f,
                        p50: m,
                        p75: m + (b.p75 - m) * f,
                        p95: m + (b.p95 - m) * f,
                    };
                }
            }
        }
        Ok(Preview {
            seasons,
            series,
            width_factor: factor,
            note: format!(
                "{label}: {} members, same weather and seed with and without; shows the first {} seasons after the action is finished.",
                members, pr.seasons
            ),
            targets: names_of_targets,
        })
    }

    /// Preview ghost of a build action: bands of the outlet discharge, the undelivered demand
    /// and the affected store, with and without the action (same seed, same weather).
    pub fn preview(&mut self, game: &Game, action: &Action) -> Result<Preview, String> {
        self.quote(game, action)?;
        let inputs = self.inputs.clone();
        let (without, _) = self.scenario(game, None, &inputs);
        let (with, _) = self.scenario(game, Some(action), &inputs);
        let extra = match action {
            Action::Reservoir { unit, .. } => Some((*unit, PreviewStore::Reservoir)),
            Action::Wells { unit, .. } | Action::Recharge { unit, .. } => {
                Some((*unit, PreviewStore::Aquifer))
            }
            Action::Wetland { unit, .. }
            | Action::Floodplain { unit, .. }
            | Action::StormWater { unit, .. }
            | Action::SoilCare { unit, .. }
            | Action::BufferStrip { unit, .. } => Some((*unit, PreviewStore::River)),
            _ => None,
        };
        self.run_preview(game, (with, extra), without, &action.label())
    }

    /// Preview of a law: the policy at `level`/`choice` in force from the next season, against
    /// the laws now in force. The legal delay is not applied. In opposition the compromise that
    /// the government would pass.
    pub fn preview_policy(
        &mut self,
        game: &Game,
        id: &str,
        level: f64,
        choice: Option<&str>,
    ) -> Result<Preview, String> {
        let def = self
            .cfg
            .policy(id)
            .ok_or_else(|| format!("unknown policy {id}"))?
            .clone();
        let st = self.with_law(id, level, choice)?;
        let with_inputs = policy::sim_inputs(&self.cfg, &st);
        let (without, _) = self.scenario(game, None, &self.inputs.clone());
        let (with, _) = self.scenario(game, None, &with_inputs);
        let p = self.run_preview(game, (with, None), without, &def.name)?;
        self.remember_preview(Self::law_key(id), &p);
        Ok(p)
    }

    /// The state with the policy in force and obeyed in full, for a preview; in opposition the compromise.
    fn with_law(&self, id: &str, level: f64, choice: Option<&str>) -> Result<CountryState, String> {
        let mut st = self.scratch_state();
        let level = match self.quote_motion(id, level, choice) {
            Some(m) => m?.level,
            None => {
                policy::enact(&self.cfg, &mut st, id, level, choice)?;
                level
            }
        };
        // Force it into effect and full compliance for the preview.
        if let Some(ps) = st.policies.iter_mut().find(|p| p.id == id) {
            ps.pending = None;
            ps.level = level;
            if choice.is_some() {
                ps.choice = choice.map(str::to_string);
            }
            ps.enforcement = 1.0;
        }
        Ok(st)
    }

    // ----- views for the interface -------------------------------------------------------

    /// Number of stations of the player's network.
    pub fn station_count(&self, game: &Game) -> usize {
        game.knowledge.network.open().filter(|s| !s.shared).count()
    }

    /// Station types the player may build now (research done), with the cost of one station
    /// in million EUR and whether it is placed on a unit.
    pub fn buildable_stations(&self, game: &Game) -> Vec<(String, String, f64, bool)> {
        let ok = game.knowledge.tree.station_types(game.knowledge.owned());
        let types = &game.knowledge.network.types;
        ok.into_iter()
            .filter_map(|id| {
                let t = types.get(&id)?;
                let f = self.params.station_cost_factor(&id)?;
                let c = self.cfg.project("monitoring")?.capex_meur_per_unit
                    * f
                    * self.work_price("monitoring").building;
                Some((id, t.name.clone(), c, !t.wide_area))
            })
            .collect()
    }

    /// Approval decomposition of the last turn.
    pub fn why(&self) -> Option<&ApprovalChange> {
        self.last.as_ref().map(|o| &o.turn.why)
    }

    /// Projects of kind `kind` working or under construction, for the map markers:
    /// `(unit, label, building)`.
    pub fn markers(&self) -> Vec<(usize, String, bool)> {
        self.state
            .projects
            .iter()
            .filter_map(|p| {
                let m = self.meta.get(&p.uid)?;
                let unit = m.action.site_unit()?;
                Some((
                    unit,
                    m.action.project_id().to_string(),
                    matches!(p.phase, ProjectPhase::Building { .. }),
                ))
            })
            .collect()
    }

    /// Sector priority text of the law in force, for the law panel.
    pub fn law_text(&self) -> String {
        describe_law(&self.inputs.law)
    }

    pub fn demand_total_m3d(&self, game: &Game) -> f64 {
        self.demand_now(game).iter().map(DemandRow::total).sum()
    }

    pub fn start_demand(&self) -> &[DemandRow] {
        &self.start_demand
    }

    pub fn ordered_season(&self, uid: u32) -> Option<u32> {
        self.meta.get(&uid).map(|m| m.ordered_season)
    }
}

// ---------------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------------

/// Whether a policy action is the enforcement of a law, which belongs to the water administration.
fn policy_action_is_enforcement(a: &PolicyAction) -> bool {
    matches!(a, PolicyAction::SetEnforcement { .. })
}

/// Whether the action changes the law `id` itself.
fn policy_action_is(a: &PolicyAction, id: &str) -> bool {
    match a {
        PolicyAction::Enact { id: x, .. } | PolicyAction::Repeal { id: x } => x == id,
        PolicyAction::SetEnforcement { .. } => false,
    }
}

fn apply_policy(cfg: &Config, st: &mut CountryState, a: &PolicyAction) -> Result<(), String> {
    // A queued motion has no known result: only its capital is gone.
    let motion = match a {
        PolicyAction::Enact { id, .. } | PolicyAction::Repeal { id }
            if !upstream_game::politics::by_motion(cfg, st, id) =>
        {
            None
        }
        PolicyAction::Enact { id, level, choice } => {
            let (level, choice) = (*level, choice.as_deref());
            Some(opposition::motion(
                cfg,
                st,
                id,
                Ask::Change { level, choice },
            )?)
        }
        PolicyAction::Repeal { id } => Some(opposition::motion(cfg, st, id, Ask::Repeal)?),
        PolicyAction::SetEnforcement { .. } => None,
    };
    if let Some(m) = motion {
        st.political_capital -= m.capital;
        return Ok(());
    }
    match a {
        PolicyAction::Enact { id, level, choice } => {
            policy::enact(cfg, st, id, *level, choice.as_deref()).map(|_| ())
        }
        PolicyAction::Repeal { id } => policy::repeal(cfg, st, id).map(|_| ()),
        PolicyAction::SetEnforcement { id, level } => policy::set_enforcement(st, id, *level),
    }
}

fn describe_blocked(tree: &KnowledgeTree, b: &Blocked) -> String {
    let name = |id: &str| tree.node(id).map_or(id.to_string(), |n| n.name.clone());
    match b {
        Blocked::UnknownNode => "unknown research node".into(),
        Blocked::AlreadyOwned => "already researched".into(),
        Blocked::TooEarly { earliest_year } => {
            format!("does not exist before {earliest_year}")
        }
        Blocked::MissingPrerequisite(p) => format!("needs {} first", name(p)),
        Blocked::MissingAnyOf(ps) => format!(
            "needs one of: {}",
            ps.iter().map(|p| name(p)).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// Text of a law for the panels.
pub fn describe_law(law: &Law) -> String {
    use upstream_sim::water_use::allocate::{EnvFlow, Model};
    let model = match &law.model {
        Model::Proportional => "proportional sharing".to_string(),
        Model::SectorPriority(order) => format!(
            "sector priority ({})",
            order
                .iter()
                .map(|s| sector_name(*s))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Model::Seniority => "seniority (prior appropriation)".to_string(),
    };
    let env = match law.env_flow {
        EnvFlow::Off => "no environmental flow".to_string(),
        EnvFlow::Fixed(q) => format!("environmental flow {q:.0} m3/day"),
        EnvFlow::FractionOfMean(f) => {
            format!("environmental flow {:.0} percent of the mean", 100.0 * f)
        }
    };
    let permits = if law.enforce_permits {
        "permits enforced"
    } else {
        "no permit limits"
    };
    format!("{model}; {env}; {permits}")
}

/// Message of a game event; ids of laws, groups and neighbours are replaced by their names from
/// the configuration.
fn describe_event(e: &Event, cfg: &Config) -> Option<Message> {
    let policy = |id: &str| cfg.policy(id).map_or(id.to_string(), |p| p.name.clone());
    let group = |id: &str| cfg.group(id).map_or(id.to_string(), |g| g.name.clone());
    let country = |id: &str| cfg.neighbour(id).map_or(id.to_string(), |n| n.name.clone());
    let (kind, text) = match e {
        Event::Rejected { action, reason } => {
            ("rejected", format!("Not done: {action}: {reason}."))
        }
        Event::PolicyInForce { id } => ("law", format!("Law in force: {}.", policy(id))),
        Event::PolicyRepealed { id, .. } => ("law", format!("Law repealed: {}.", policy(id))),
        Event::ProjectCompleted { .. } => return None,
        // Camps and governments: `actions/politics.rs`.
        Event::Government { .. }
        | Event::CoalitionOffer { .. }
        | Event::GovernmentBill { .. }
        | Event::ProgrammeChanged { .. }
        | Event::Compromise { .. }
        | Event::PromiseKept { .. }
        | Event::PromiseBroken { .. }
        | Event::Administration { .. }
        | Event::GovernmentFalls { .. }
        | Event::CoalitionEnded { .. } => return None,
        // Historic world events go to the newspaper (`news.rs`), not to the messages.
        Event::WorldEvent { .. } => return None,
        Event::Hazard {
            kind,
            unit,
            repair_meur,
        } => (
            "hazard",
            format!(
                "Damage to the water supply works of unit {unit} (cause: {}); repairs cost {repair_meur:.1} million EUR.",
                kind.replace('_', " ")
            ),
        ),
        Event::FoodPriceSpike {
            year,
            price_index,
            dependence,
            drawn: None,
        } => (
            "economy",
            format!(
                "The import prices of food in {year} are {:.0} % above their trend; {:.0} % of the water in the country's food comes from abroad.",
                100.0 * (price_index - 1.0),
                100.0 * dependence
            ),
        ),
        Event::FoodPriceSpike {
            year,
            price_index,
            dependence,
            drawn: Some(d),
        } => (
            "economy",
            if d.not_seen.is_empty() {
                format!(
                    "World market: the import prices of food in {year} are {:.0} % above their trend. Scenario event, untested range: drawn with the frequency of the record ({} episodes in {} years), not caused by anything in the game. {:.0} % of the water in the country's food comes from abroad.",
                    100.0 * (price_index - 1.0),
                    d.episodes,
                    d.years,
                    100.0 * dependence
                )
            } else {
                let not_seen: Vec<String> = d.not_seen.iter().map(i32::to_string).collect();
                format!(
                    "World market: the import prices of food in {year} are {:.0} % above their trend. Scenario event, untested range: drawn with the frequency of the record ({} episodes in {} years; the measure misses the world crises of {}), not caused by anything in the game. {:.0} % of the water in the country's food comes from abroad.",
                    100.0 * (price_index - 1.0),
                    d.episodes,
                    d.years,
                    not_seen.join(", "),
                    100.0 * dependence
                )
            },
        ),
        Event::UseRestrictions { saving } => (
            "economy",
            format!(
                "Water-use restrictions after the drought: towns ban lawn watering and the filling of pools, and household water demand falls by {:.0} %. Part of the saving will last after the restrictions end.",
                100.0 * saving
            ),
        ),
        Event::CapitalLost { meur, output_share } => (
            "flood",
            format!(
                "The floods destroyed {meur:.0} million EUR of uninsured homes, firms and roads; until they are rebuilt the country produces {:.2} % less.",
                100.0 * output_share
            ),
        ),
        Event::ProjectRetired { project } => (
            "finished",
            format!(
                "A {} reached the end of its life and was retired.",
                cfg.project(project)
                    .map_or(project.clone(), |p| p.name.to_lowercase())
            ),
        ),
        Event::ConstructionStalled => (
            "politics",
            "Construction stalled: debt is above the limit.".to_string(),
        ),
        Event::Protest {
            group: group_id,
            approval,
        } => (
            "politics",
            format!("Protest by {} (approval {approval:.0}).", group(group_id)),
        ),
        Event::Outbreak { deaths_per_100k } => (
            "health",
            format!("Disease outbreak: {deaths_per_100k:.1} deaths per 100,000."),
        ),
        Event::NeighbourOutbreak { neighbour } => (
            "health",
            format!(
                "Cholera outbreak in {}: imported cases are likely. Border health checks and treated drinking water protect the country.",
                country(neighbour)
            ),
        ),
        Event::EpidemicStart {
            cases_per_100k,
            deaths_per_100k,
        } => (
            "health",
            match cases_per_100k {
                Some(c) => format!(
                    "Cholera epidemic: {c:.0} cases and {deaths_per_100k:.1} deaths per 100,000 this season. Chlorinate or treat the supply, order boil-water notices (public-health law) and invest in care."
                ),
                None => format!(
                    "Cholera epidemic suspected: {deaths_per_100k:.1} deaths per 100,000 reported for last season; the number of cases is unknown without health surveillance. Chlorinate or treat the supply and order boil-water notices (public-health law)."
                ),
            },
        ),
        Event::EpidemicEnd {
            seasons,
            deaths_per_100k,
        } => (
            "health",
            format!(
                "The cholera epidemic is over after {seasons} seasons; {deaths_per_100k:.1} deaths per 100,000 were reported."
            ),
        ),
        Event::DayZeroCountdown { days } => (
            "day_zero",
            format!("Day Zero countdown: {days:.0} days of stored water left."),
        ),
        Event::Flood {
            unit,
            return_years,
            damage_meur,
            fund_meur,
        } => (
            "flood",
            format!(
                "Flood at unit {unit}: {} overtopped the protection. {}",
                {
                    let cap = cfg.rules.flood.max_shown_return_years;
                    if return_years.is_finite() && *return_years <= cap {
                        format!("about a {return_years:.0}-year flood")
                    } else {
                        format!("a flood beyond the record (more than {cap:.0} years)")
                    }
                },
                flood_text::damage(*damage_meur, *fund_meur)
            ),
        ),
        Event::DayZero => (
            "day_zero",
            "Day Zero: the capital's water has run out.".into(),
        ),
        Event::Election {
            won,
            probability,
            approval,
            from_opposition,
        } => (
            "politics",
            format!(
                "Election {} (approval {approval:.0}, chance {:.0} percent){}",
                if *won { "won" } else { "lost" },
                100.0 * probability,
                match (won, from_opposition) {
                    (true, false) => ".",
                    (true, true) => ": you are back in government and pass laws again.",
                    (false, false) =>
                        ": you are in opposition. You still run the water administration, \
                         but laws need motions that the government adopts.",
                    (false, true) => ": you stay in opposition.",
                }
            ),
        ),
        Event::Motion {
            id,
            adopted,
            probability,
            delay_seasons,
            repeal,
        } => (
            "law",
            format!(
                "The government {} your motion {}\"{}\" (chance {:.0} percent){}.",
                if *adopted { "adopted" } else { "voted down" },
                if *repeal { "to repeal " } else { "on " },
                policy(id),
                100.0 * probability,
                match (adopted, repeal) {
                    (false, _) => String::new(),
                    (true, true) => ": the law is repealed".into(),
                    (true, false) if *delay_seasons == 0 => ": a compromise is in force".into(),
                    (true, false) => format!(
                        ": a compromise comes into force in {delay_seasons} season{}",
                        if *delay_seasons == 1 { "" } else { "s" }
                    ),
                }
            ),
        ),
        Event::FiscalStress { debt_years_revenue } => (
            "politics",
            format!("Fiscal stress: debt is {debt_years_revenue:.1} years of revenue."),
        ),
        Event::Unrest => ("politics", "Unrest: approval stays very low.".into()),
        Event::GameLost { reason } => (
            "politics",
            format!(
                "Game lost: {}.",
                match reason {
                    LoseReason::DayZero => "the capital ran out of water (Day Zero)",
                    LoseReason::Epidemic => "an epidemic got out of control",
                    LoseReason::Election => "the election was lost",
                    LoseReason::Unrest => "unrest after a long time of very low approval",
                }
            ),
        ),
        Event::TreatySigned { neighbour, treaty } if treaty == "health_checks" => (
            "health",
            format!(
                "Border health checks agreed with {}: most cholera cases from there are now caught at the border.",
                country(neighbour)
            ),
        ),
        Event::TreatyRefused { neighbour, treaty } if treaty == "health_checks" => (
            "health",
            format!(
                "{} refused border health checks; better relations or a side payment may help.",
                country(neighbour)
            ),
        ),
        _ => return diplomacy::describe(e, cfg),
    };
    Some(Message {
        kind: kind.into(),
        text,
    })
}

/// Development lever `UPSTREAM_DEV_CHOLERA=persons[:first-last]`: infected persons (country
/// equivalents) introduced in addition to the drawn imports in the seasons `first..=last`
/// (default: every season), for screenshots and tests of an epidemic.
fn dev_cholera_imports(season: u32) -> f64 {
    let Ok(text) = std::env::var("UPSTREAM_DEV_CHOLERA") else {
        return 0.0;
    };
    let (persons, range) = text.split_once(':').unwrap_or((text.as_str(), ""));
    let persons: f64 = persons.trim().parse().unwrap_or(0.0);
    let inside = match range.split_once('-') {
        Some((a, b)) => {
            let (a, b) = (a.trim().parse(), b.trim().parse());
            matches!((a, b), (Ok(a), Ok(b)) if (a..=b).contains(&season))
        }
        None => true,
    };
    if inside { persons.max(0.0) } else { 0.0 }
}

/// Capital and rural roles from the start population: the largest of the player's units is the
/// capital of the game's catchment; the player's units with less than `rural_population_ratio`
/// of its population are rural (foreign units have no role, [`Ownership`]).
fn roles_of(rows: &[DemandRow], params: &ActionParams, owners: &Ownership) -> (usize, NodeRoles) {
    let capital = rows
        .iter()
        .enumerate()
        .filter(|(u, _)| owners.is_own(*u))
        .max_by(|a, b| a.1.population.total_cmp(&b.1.population))
        .map_or(0, |(u, _)| u);
    let top = rows[capital].population;
    let rural = rows
        .iter()
        .enumerate()
        .filter(|(u, r)| {
            *u != capital
                && owners.is_own(*u)
                && r.population < params.day_zero.rural_population_ratio * top
        })
        .map(|(u, _)| u)
        .collect();
    (
        capital,
        NodeRoles {
            capital: vec![capital],
            rural,
        },
    )
}

/// Climatological mean outflow of every unit, m3/s: the mean observed discharge at the outlet
/// scaled by the upstream area of each unit (falls back to the flow of the spun-up state when
/// there is no observation).
fn climatological_outflow(package: &crate::package::Package) -> Vec<f64> {
    let valid: Vec<f64> = package
        .observed_m3s
        .iter()
        .copied()
        .filter(|v| !v.is_nan())
        .collect();
    let mean = if valid.is_empty() {
        0.0
    } else {
        valid.iter().sum::<f64>() / valid.len() as f64
    };
    let up = package.upstream_km2();
    let outlet_area = up[package.outlet].max(1e-9);
    up.iter().map(|a| mean * a / outlet_area).collect()
}

/// Centroids of the units in the projected coordinates of the package (km, x towards the east, y
/// towards the north; `origin_x` and `origin_y` of `terrain.json` are the upper left corner): the
/// places of the units in the storm field of the rain cascade (`upstream_sim::storm_field`).
fn read_positions_km(dir: &Path, units: usize) -> Option<Vec<(f64, f64)>> {
    let header: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("terrain.json")).ok()?).ok()?;
    let (x0, y0) = (
        header["origin_x"].as_f64()? / 1000.0,
        header["origin_y"].as_f64()? / 1000.0,
    );
    let centroids = read_centroids(dir, units)?;
    Some(centroids.iter().map(|(x, y)| (x0 + x, y0 - y)).collect())
}

fn read_centroids(dir: &Path, units: usize) -> Option<Vec<(f64, f64)>> {
    let header: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("terrain.json")).ok()?).ok()?;
    let width = header["width"].as_u64()? as usize;
    let cell = header["cell_m"].as_f64()?;
    let bytes = std::fs::read(dir.join("unit.u16")).ok()?;
    let raster: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect();
    Some(centroids_km(&raster, width, cell, units))
}

pub mod borders;
mod costs;
pub mod debrief;
pub mod desalination;
pub mod diplomacy;
mod ecology;
pub mod elections;
#[cfg(test)]
mod elections_tests;
pub mod enforcement;
mod facts;
pub mod flood_land;
#[cfg(test)]
mod flood_land_tests;
pub mod flood_maps;
#[cfg(test)]
mod flood_maps_tests;
mod flood_text;
pub mod government;
pub mod hazards;
mod health;
pub mod land_levers;
#[cfg(test)]
mod land_levers_tests;
#[cfg(test)]
mod landscape_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod levers_tests;
pub mod news;
pub mod orders;
mod outage;
#[cfg(test)]
mod ownership_tests;
mod parks;
pub mod politics;
#[cfg(test)]
mod politics_tests;
#[cfg(test)]
mod population_path_tests;
#[cfg(test)]
mod preview_tests;
pub mod recharge;
#[cfg(test)]
mod recharge_tests;
pub mod removal;
pub mod restoration;
#[cfg(test)]
mod restoration_tests;
pub mod run;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod save_tests;
#[cfg(test)]
mod sediment_tests;
#[cfg(test)]
mod subdaily_tests;
#[cfg(test)]
mod tap_water_tests;
#[cfg(test)]
pub(crate) mod tests;
mod transport;
mod transport_news;
mod travel_news;
pub(crate) use transport::{closure_word, slow_word};
pub mod trial;
#[cfg(test)]
mod trial_economy_tests;
#[cfg(test)]
mod trial_tests;
mod weather;
pub mod zoning;
#[cfg(test)]
mod zoning_tests;

/// What a station measures, in the player's words.
pub(crate) fn measurand_words(m: upstream_sim::observe::stations::Measurand) -> &'static str {
    use upstream_sim::observe::stations::Measurand as M;
    match m {
        M::Precipitation => "rain and snowfall",
        M::Temperature => "air temperature",
        M::Discharge => "river flow",
        M::WaterbodyStorage => "the water stored in lakes and reservoirs",
        M::GroundwaterHead => "the groundwater level",
        M::SpringDischarge => "spring flow",
        M::SoilMoisture => "soil moisture",
        M::SnowWaterEquivalent => "the water in the snow",
        M::FrozenFraction => "frozen ground",
        M::TotalWaterStorage => "all the water stored in the basin",
        M::WaterTemperature => "river temperature",
        M::Tds => "dissolved salts",
        M::Nitrogen => "nitrogen",
        M::Phosphorus => "phosphorus",
        M::Bod => "organic pollution",
        M::FaecalColiform => "faecal bacteria",
        M::SuspendedSediment => "silt in the water",
    }
}

// `history` and `preview_base` are caches of the preview; `Game::facts` is published again after a restore.
/// The saved campaign holds a state of the economic model.
pub(crate) fn saved_economy(saved: &<Campaign as upstream_sim::snapshot::Snapshot>::Owned) -> bool {
    saved.state.economy2.is_some()
}

upstream_sim::snapshot! { Campaign {
    saved {
        model: WaterModel,
        state: CountryState,
        inputs: SimInputs,
        jobs: Vec<ResearchJob>,
        meta: BTreeMap<u32, ProjectMeta>,
        plan_builds: Vec<Action>,
        plan_policies: Vec<PolicyAction>,
        #[serde(default)] plan_politics: Vec<upstream_game::politics::PoliticsAction>,
        plan_research: Vec<String>,
        plan_maintenance: Option<f64>,
        plan_diplomacy: Vec<upstream_game::diplomacy::DiplomacyAction>,
        #[serde(default)] plan_removals: Vec<u32>,
        mean_outflow_m3s: Vec<f64>,
        capital: usize,
        start_demand: Vec<DemandRow>,
        reserve_prev_m3: f64,
        last: Option<SeasonOutcome>,
        stress: f64,
        follow_demand: bool,
        works_added_m3d: Vec<f64>,
        farm_wells_mm_day: f64,
        news: Vec<news::FrontPage>,
        flood_stats: Vec<Option<upstream_game::summary::FloodFrequency>>,
        flood_land: flood_land::FloodLand,
        drained: Vec<f64>,
        levers_now: Vec<land_levers::UnitLevers>,
        recharge_totals: Vec<[f64; 3]>,
        recharge_history: Vec<(f64, Vec<[f64; 3]>)>,
        energy_history: Vec<upstream_game::energy::SeasonMix>,
        #[serde(default)] population: crate::population_path::PopulationState,
        #[serde(default)] zoning: zoning::ZoningState,
    }
    nested {
        scape: LandscapeActions,
        hydro: Option<crate::hydro::Hydro>,
        ecology: Option<crate::ecology_game::EcologyGame>,
        hazards: Option<hazards::HazardGame>,
        #[serde(default)] run: run::Run,
        #[serde(default)] explain: crate::explain::Explain,
    }
    fixed { cfg, params, demand, centroids_km, roles, units, owners, covers_country, flood_maps }
    runtime { works, history, preview_base, weather_normals, population_zones, power, outages, trial, economy_missing, ticket_record, region_power }
} }
