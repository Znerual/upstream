//! Player actions on the landscape and the supply quality: land-use change, wastewater plant
//! upgrades and the treatment train of drinking-water plants.
//!
//! The rules (costs per hectare, upgrade cost factors, the catalogue of treatment trains)
//! live in `regions/common/landscape.toml` ([`LandscapeRules`], embedded like the other
//! tables); the money and the delay run through the society crate as projects
//! (`land_use`, `wastewater_plant`, `treatment_plant` of `regions/common/projects.toml`), so
//! the budget, the approval and the queue treat them like every other build. This module only
//! turns an order into project units and says what the finished project does:
//!
//! - land use: [`Landscape::shares_for_targets`] gives the new class shares of the unit and
//!   `Basin::change_land_use` applies them with conservation of every store; the diffuse loads
//!   of the quality chain follow the new crop and grass area;
//! - wastewater: the plants of the unit are raised to the new level; the domestic loads of the
//!   quality chain use the removal of the level (`quality::loads::Removal` presets);
//! - treatment: the train of the best working plant of a unit becomes the node's train of the
//!   drinking-water chain (`SupplySystem::node_trains`) instead of the train of the source class.
//!
//! The effect of a laws is separate: the fertiliser and road-salt multipliers of the policies in
//! force reach the quality chain through `SimInputs` (see `actions.rs`, `prepare`).

use std::collections::BTreeSet;

use serde::Deserialize;
use std::collections::BTreeMap;
use upstream_game::summary::SummaryBuilder;
use upstream_sim::quality::{
    health::Outcome,
    sources::TreatmentLevel,
    supply::{NodeSeason, stage_by_name},
    treatment::TreatmentTrain,
};

use crate::game::Game;
use crate::supply_quality::{LEVELS, level_rank};
use upstream_game::groups::Shock;

/// Text of `regions/common/landscape.toml`.
pub const RULES_TEXT: &str = include_str!("../../../regions/common/landscape.toml");
/// Coefficients of the land levers (buffer strips, drains, peat).
pub const LEVERS_TEXT: &str = include_str!("../../../regions/common/land_levers.toml");
/// Parameters of managed aquifer recharge (basins, injection wells, bank filtration).
pub const RECHARGE_TEXT: &str = include_str!("../../../regions/common/managed_recharge.toml");

#[derive(Clone, Debug, Deserialize)]
pub struct LandUseRules {
    /// Society project that carries cost and delay (one unit is `unit_ha` hectares of cost
    /// weight).
    pub project: String,
    pub unit_ha: f64,
    /// Largest area a single order may convert, share of the unit.
    pub max_change_share: f64,
    /// Cost multiplier by the group the land is converted to.
    pub cost_factor: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WetlandRules {
    /// Society project that carries cost and delay.
    pub project: String,
    pub unit_ha: f64,
    /// Cost multiplier of restoring and of draining a hectare.
    pub restore_factor: f64,
    pub drain_factor: f64,
    /// Largest change of a unit's wetland share per order, and the largest share it can reach
    /// without a restoration potential in the package.
    pub max_change_share: f64,
    pub max_share: f64,
    /// Target approval of interest groups per percent of the basin area restored (negative
    /// numbers: the group loses by restoring and gains by draining).
    #[serde(default)]
    pub approval: Vec<WetlandApproval>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WetlandApproval {
    /// Interest group id (`regions/common/groups.toml`).
    pub group: String,
    /// Target approval points per percent of the basin area of net wetland gain.
    pub points_per_percent: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WastewaterRules {
    /// Design flow per person served, m3 per day.
    pub m3_per_person_day: f64,
    /// Cost multiplier of an order that raises the plants to a level (a new plant is 1).
    pub upgrade_factor: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TrainDef {
    pub id: String,
    pub name: String,
    /// Stage names of `quality::supply::stage_by_name`, in order.
    pub stages: Vec<String>,
    /// Cost multiplier on the treatment plant project.
    pub cost_factor: f64,
    /// Higher is better; the best working plant of a unit sets its train.
    pub rank: u32,
    pub note: String,
}

impl TrainDef {
    /// The train as a model object.
    pub fn train(&self) -> TreatmentTrain {
        TreatmentTrain::new(
            self.stages
                .iter()
                .filter_map(|s| stage_by_name(s))
                .collect(),
        )
    }
}

/// Floodplain reconnection (`[floodplain]` of `landscape.toml`).
#[derive(Clone, Debug, Deserialize)]
pub struct FloodplainRules {
    pub project: String,
    /// Width of the restorable floodplain per square root of the mean annual flood, m per
    /// (m3/s)^0.5, and its cap as a share of the unit area.
    pub width_per_sqrt_flow: f64,
    pub max_unit_share: f64,
    pub min_hectares: f64,
    /// Depth at full storage, m.
    pub depth_m: f64,
    /// Return period of the bankfull flow, years.
    pub bankfull_return_years: f64,
    pub inflow_share: f64,
    pub release_days: f64,
    pub seepage_mm_day: f64,
    #[serde(default)]
    pub approval: Vec<WetlandApproval>,
}

/// Controlled retention polder (`[polder]`).
#[derive(Clone, Debug, Deserialize)]
pub struct PolderRules {
    pub project: String,
    pub depth_m: f64,
    pub min_hectares: f64,
    /// Return period of the flow at which the inlet opens, years.
    pub open_return_years: f64,
    pub inflow_share: f64,
    pub release_days: f64,
    pub seepage_mm_day: f64,
    #[serde(default)]
    pub approval: Vec<WetlandApproval>,
}

/// Storm-water measures (`[storm_water]`).
#[derive(Clone, Debug, Deserialize)]
pub struct StormWaterRules {
    /// Largest share of the sealed area one order may add.
    pub max_step: f64,
    pub retention_m3_per_ha: f64,
    pub retention_depth_m: f64,
    pub retention_seepage_mm_day: f64,
    pub retention_release_days: f64,
    pub retention_overflow_cut: f64,
    pub retention_max_share: f64,
    pub unsealing_max_share: f64,
    pub separation_max_share: f64,
}

/// Soil-care programme (`[soil_care]`).
#[derive(Clone, Debug, Deserialize)]
pub struct SoilCareRules {
    /// Cut of the unit's field compaction while the programme runs (0 to 1).
    pub compaction_cut: f64,
    #[serde(default)]
    pub approval: Vec<WetlandApproval>,
}

/// Riparian buffer strips (`[buffer_strip]`).
#[derive(Clone, Debug, Deserialize)]
pub struct BufferStripRules {
    #[serde(default)]
    pub approval: Vec<WetlandApproval>,
}

/// River restoration (`[restoration]`).
#[derive(Clone, Debug, Deserialize)]
pub struct RestorationRules {
    pub project: String,
    /// Smallest order, km of river (less only for the rest of a unit).
    pub min_km: f64,
    pub max_share: f64,
    pub town_bank_share: f64,
    pub response_share: f64,
    /// Range of the response share in the literature, low and high.
    pub response_range: [f64; 2],
    pub response_years: f64,
    pub corridor_width_m: f64,
    /// Prices and land need by fish region; the first row serves the reaches without one.
    pub size: Vec<RestorationSize>,
    #[serde(default)]
    pub approval: Vec<WetlandApproval>,
}

/// Price and land need of a restored kilometre (`[[restoration.size]]`).
#[derive(Clone, Debug, Deserialize)]
pub struct RestorationSize {
    pub fish_regions: Vec<u16>,
    pub open_meur_per_km: f64,
    pub town_meur_per_km: f64,
    pub land_ha_per_km: f64,
}

impl RestorationRules {
    /// The response with the share `response` in place of the central one.
    pub fn params(&self, response: f64) -> upstream_sim::ecology::RestorationParams {
        upstream_sim::ecology::RestorationParams {
            max_share: self.max_share,
            town_bank_share: self.town_bank_share,
            response_share: response,
            response_years: self.response_years,
            corridor_width_m: self.corridor_width_m,
        }
    }

    /// The price row of a fish region.
    pub fn size_of(&self, fish_region: u16) -> &RestorationSize {
        self.size
            .iter()
            .find(|s| s.fish_regions.contains(&fish_region))
            .unwrap_or(&self.size[0])
    }
}

/// Field drains (`[drainage]`).
#[derive(Clone, Debug, Deserialize)]
pub struct DrainageRules {
    /// `[year, drained share of the farmland]`, increasing years.
    pub path: Vec<[f64; 2]>,
    /// Years to reach a higher target, and the service life of drains that are not renewed.
    pub build_up_years: f64,
    pub lifetime_years: f64,
    /// Strictness of the drainage ban from which wetland drainage orders are refused.
    pub ban_refuses_wetland_drainage_from: f64,
}

impl DrainageRules {
    /// Drained share of the farmland in `year` (linear between the points, constant outside).
    pub fn at(&self, year: f64) -> f64 {
        let p = &self.path;
        match p.iter().position(|q| q[0] > year) {
            None => p.last().map_or(0.0, |q| q[1]),
            Some(0) => p[0][1],
            Some(i) => {
                let (a, b) = (p[i - 1], p[i]);
                a[1] + (b[1] - a[1]) * (year - a[0]) / (b[0] - a[0])
            }
        }
    }
}

/// Baseline compaction of the fields (`[compaction]`).
#[derive(Clone, Debug, Deserialize)]
pub struct CompactionRules {
    /// `[year, compacted share of the field surface]`, increasing years.
    pub path: Vec<[f64; 2]>,
    /// First and last year of the calibration the infiltration capacity refers to.
    pub reference_years: [i32; 2],
    /// Time constants of the approach to the target, years: rising and falling.
    pub build_up_years: f64,
    pub recovery_years: f64,
}

impl CompactionRules {
    /// Compacted share of the field surface in `year` (linear between the points, constant
    /// outside).
    pub fn at(&self, year: f64) -> f64 {
        let p = &self.path;
        match p.iter().position(|q| q[0] > year) {
            None => p.last().map_or(0.0, |q| q[1]),
            Some(0) => p[0][1],
            Some(i) => {
                let (a, b) = (p[i - 1], p[i]);
                a[1] + (b[1] - a[1]) * (year - a[0]) / (b[0] - a[0])
            }
        }
    }

    /// Mean compaction of the calibration years (the reference of the calibrated soil).
    pub fn reference(&self) -> f64 {
        let [a, b] = self.reference_years;
        let n = (b - a + 1).max(1);
        (a..=b.max(a))
            .map(|y| self.at(f64::from(y) + 0.5))
            .sum::<f64>()
            / f64::from(n)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct LandscapeRules {
    pub land_use: LandUseRules,
    pub wetland: WetlandRules,
    pub floodplain: FloodplainRules,
    pub polder: PolderRules,
    pub storm_water: StormWaterRules,
    pub soil_care: SoilCareRules,
    pub buffer_strip: BufferStripRules,
    pub restoration: RestorationRules,
    pub drainage: DrainageRules,
    pub compaction: CompactionRules,
    pub wastewater: WastewaterRules,
    #[serde(rename = "treatment_train")]
    pub trains: Vec<TrainDef>,
}

impl LandscapeRules {
    pub fn parse(text: &str) -> Result<Self, String> {
        let rules: Self = toml::from_str(text).map_err(|e| format!("landscape.toml: {e}"))?;
        for t in &rules.trains {
            if t.stages.iter().any(|s| stage_by_name(s).is_none()) {
                return Err(format!("train {}: unknown stage", t.id));
            }
        }
        if rules.restoration.size.is_empty() {
            return Err("landscape.toml has no [[restoration.size]]".into());
        }
        if rules.trains.is_empty() {
            return Err("landscape.toml has no treatment train".into());
        }
        if rules.compaction.path.is_empty()
            || rules.compaction.path.windows(2).any(|w| w[1][0] <= w[0][0])
            || rules
                .compaction
                .path
                .iter()
                .any(|p| !(0.0..=1.0).contains(&p[1]))
        {
            return Err(
                "landscape.toml: [compaction] path needs increasing years and shares in 0..1"
                    .into(),
            );
        }
        Ok(rules)
    }

    pub fn default_rules() -> Self {
        Self::parse(RULES_TEXT).expect("embedded landscape.toml parses")
    }

    /// The embedded rules, parsed once.
    pub fn shared() -> &'static Self {
        static RULES: std::sync::OnceLock<LandscapeRules> = std::sync::OnceLock::new();
        RULES.get_or_init(Self::default_rules)
    }

    /// Train by id; the empty id is the first (cheapest) train.
    pub fn train(&self, id: &str) -> Option<&TrainDef> {
        if id.is_empty() {
            self.trains.first()
        } else {
            self.trains.iter().find(|t| t.id == id)
        }
    }
}

/// What a land-use order changes and costs.
#[derive(Clone, Debug, PartialEq)]
pub struct LandUseOrder {
    /// Area that changes class, hectares.
    pub hectares: f64,
    /// Project units for the society crate (cost weight in units of `unit_ha`).
    pub units: f64,
    /// Share change per group, `(group, new - old)`.
    pub changes: Vec<(String, f64)>,
    pub effect: String,
}

/// What a wetland order (draining or restoring) changes and costs.
#[derive(Clone, Debug, PartialEq)]
pub struct WetlandOrder {
    /// Wetland share of the unit area after the order.
    pub share: f64,
    /// Area that changes, hectares.
    pub hectares: f64,
    /// True for restoring, false for draining.
    pub restore: bool,
    pub units: f64,
    pub effect: String,
}

/// What a wastewater order costs and does.
#[derive(Clone, Debug, PartialEq)]
pub struct WastewaterOrder {
    pub units: f64,
    pub persons: f64,
    pub effect: String,
}

/// Levels a wastewater order can reach, in the order of improvement (without "none").
pub const LEVELS_UP: [(&str, TreatmentLevel); 3] = [
    ("primary", TreatmentLevel::Primary),
    ("secondary", TreatmentLevel::Secondary),
    ("advanced", TreatmentLevel::Advanced),
];

/// Parses a treatment level name of the order.
pub fn level_of(name: &str) -> Option<TreatmentLevel> {
    LEVELS.iter().find(|(n, _)| *n == name).map(|(_, l)| *l)
}

/// Name of a level.
pub fn level_name(level: TreatmentLevel) -> &'static str {
    LEVELS[level_rank(level)].0
}

/// State of the landscape actions of a campaign.
#[derive(Clone, Debug)]
pub struct LandscapeActions {
    pub rules: LandscapeRules,
    /// Coefficients of the land levers (`regions/common/land_levers.toml`).
    pub levers: upstream_sim::land_levers::LeverParams,
    /// Parameters of managed aquifer recharge (`regions/common/managed_recharge.toml`).
    pub recharge: upstream_sim::managed_recharge::RechargeParams,
    /// Projects whose one-time effect has been applied.
    applied: BTreeSet<u32>,
    /// Season reports of the demand nodes of the last season (empty without the supply chain).
    pub nodes: Vec<NodeSeason>,
    /// Per unit: whether it belongs to the player (`crate::ownership`); empty: every unit does.
    /// The national wetland balance counts only the player's units.
    pub own: Vec<bool>,
}

impl LandscapeActions {
    pub fn new() -> Self {
        Self {
            rules: LandscapeRules::default_rules(),
            levers: upstream_sim::land_levers::LeverParams::from_toml(LEVERS_TEXT)
                .expect("land_levers.toml"),
            recharge: upstream_sim::managed_recharge::RechargeParams::from_toml(RECHARGE_TEXT)
                .expect("managed_recharge.toml"),
            applied: BTreeSet::new(),
            nodes: Vec::new(),
            own: Vec::new(),
        }
    }

    /// Marks the project's effect as applied; false if it was already.
    pub fn mark_applied(&mut self, uid: u32) -> bool {
        self.applied.insert(uid)
    }

    /// Land-use order for `unit`: the group shares to reach (`targets`, share of the unit's
    /// land) turned into class shares, the area converted and the project units.
    pub fn land_use_order(
        &self,
        game: &Game,
        unit: usize,
        targets: &[(String, f64)],
    ) -> Result<(LandUseOrder, Vec<f64>), String> {
        let landscape = game
            .landscape
            .as_ref()
            .filter(|l| l.has_landcover())
            .ok_or("this package has no land-cover data")?;
        let basin = game.basin();
        if basin
            .wetlands
            .as_ref()
            .is_some_and(|w| targets.iter().any(|t| t.0 == w.params.landcover_group))
        {
            return Err(
                "wetlands have their own order: use the drain or restore wetland action".into(),
            );
        }
        let shares = landscape
            .shares_for_targets(basin, unit, targets)
            .ok_or("the shares are above 100 percent or name an unknown land class")?;
        let lc = basin.landcover.as_ref().ok_or("no land-cover layer")?;
        let area_ha = game.package().reaches[unit].area_km2 * 100.0;
        let mut changes: Vec<(String, f64)> = Vec::new();
        for (k, c) in lc.classes().iter().enumerate() {
            let delta = shares[k] - lc.shares(unit)[k];
            match changes.iter_mut().find(|x| x.0 == c.group) {
                Some(x) => x.1 += delta,
                None => changes.push((c.group.clone(), delta)),
            }
        }
        let converted: f64 = changes.iter().map(|c| c.1.max(0.0)).sum();
        if converted < 1e-4 {
            return Err("nothing changes: set at least one share to another value".into());
        }
        if converted > self.rules.land_use.max_change_share {
            return Err(format!(
                "an order may convert at most {:.0} percent of the unit; this one {:.0} percent",
                100.0 * self.rules.land_use.max_change_share,
                100.0 * converted
            ));
        }
        let weight: f64 = changes
            .iter()
            .map(|(g, d)| {
                d.max(0.0)
                    * self
                        .rules
                        .land_use
                        .cost_factor
                        .get(g)
                        .copied()
                        .unwrap_or(1.0)
            })
            .sum();
        let hectares = converted * area_ha;
        let list: Vec<String> = changes
            .iter()
            .filter(|c| c.1.abs() >= 5e-4)
            .map(|(g, d)| format!("{g} {:+.1} points", 100.0 * d))
            .collect();
        Ok((
            LandUseOrder {
                hectares,
                units: weight * area_ha / self.rules.land_use.unit_ha,
                changes: changes.clone(),
                effect: format!(
                    "Converts {hectares:.0} ha of unit {unit} ({}); evapotranspiration, runoff and the nutrient loads follow the new cover",
                    list.join(", ")
                ),
            },
            shares,
        ))
    }

    /// Present wetland share of `unit` and the largest share a restore order may reach: the
    /// unit's restoration potential when the package has one, else `max_share` of the rules
    /// (never below the present share). `None` without a wetland layer.
    pub fn wetland_bounds(&self, game: &Game, unit: usize) -> Option<(f64, f64)> {
        let basin = game.basin();
        basin.wetlands.as_ref()?;
        let now = basin.wetland_share(unit);
        let upper = game
            .landscape
            .as_ref()
            .and_then(|l| l.wetland_potential(unit))
            .unwrap_or(self.rules.wetland.max_share);
        Some((now, upper.max(now)))
    }

    /// Net change of the wetland area against the start of the game, percent of the basin
    /// area of the player's units (positive: restored, negative: drained). With `order` the
    /// share of one unit is replaced by the share the order reaches.
    pub fn wetland_net_percent(&self, game: &Game, order: Option<(usize, f64)>) -> f64 {
        let (Some(layer), Some(ls)) = (game.basin().wetlands.as_ref(), game.landscape.as_ref())
        else {
            return 0.0;
        };
        let own = |u: usize| self.own.get(u).copied().unwrap_or(true);
        let reaches = &game.package().reaches;
        let total: f64 = reaches
            .iter()
            .enumerate()
            .filter(|(u, _)| own(*u))
            .map(|(_, r)| r.area_km2)
            .sum();
        let changed: f64 = reaches
            .iter()
            .enumerate()
            .filter(|(u, _)| own(*u))
            .map(|(u, r)| {
                let now = match order {
                    Some((ou, share)) if ou == u => share,
                    _ => layer.share[u],
                };
                (now - ls.wetland_start(u)) * r.area_km2
            })
            .sum();
        if total > 0.0 {
            100.0 * changed / total
        } else {
            0.0
        }
    }

    /// Target shifts of the interest groups from the wetlands drained or restored so far
    /// (`[[wetland.approval]]` of the rules); sent with the decisions of every season.
    pub fn wetland_shocks(&self, game: &Game) -> Vec<Shock> {
        let net = self.wetland_net_percent(game, None);
        if net.abs() < 1e-6 {
            return Vec::new();
        }
        let label = if net > 0.0 {
            "wetlands restored"
        } else {
            "wetlands drained"
        };
        self.rules
            .wetland
            .approval
            .iter()
            .map(|a| Shock {
                label: label.into(),
                group: Some(a.group.clone()),
                points: a.points_per_percent * net,
            })
            .collect()
    }

    /// One sentence on the standing approval shift after an order that sets `unit` to `share`;
    /// `name` gives the display name of a group id.
    pub fn wetland_approval_text(
        &self,
        game: &Game,
        unit: usize,
        share: f64,
        name: impl Fn(&str) -> String,
    ) -> String {
        let net = self.wetland_net_percent(game, Some((unit, share)));
        let parts: Vec<String> = self
            .rules
            .wetland
            .approval
            .iter()
            .map(|a| format!("{} {:+.1}", name(&a.group), a.points_per_percent * net))
            .collect();
        if parts.is_empty() {
            return String::new();
        }
        format!(
            " Wetland area then {:+.2} percent of the basin against the start; target approval while it lasts: {}.",
            net,
            parts.join(", ")
        )
    }

    /// Wetland order for `unit`: the wetland share of the unit area to reach (`share`; lower
    /// than now drains, higher restores up to [`Self::wetland_bounds`]). Needs a package with
    /// a wetland layer.
    pub fn wetland_order(
        &self,
        game: &Game,
        unit: usize,
        share: f64,
    ) -> Result<WetlandOrder, String> {
        let Some((now, upper)) = self.wetland_bounds(game, unit) else {
            return Err("this package has no wetland data".into());
        };
        let r = &self.rules.wetland;
        if share > upper + 1e-9 {
            return Err(format!(
                "unit {unit} can hold at most {:.1} percent of wetland (its restoration potential)",
                100.0 * upper
            ));
        }
        let share = share.clamp(0.0, upper);
        let delta = share - now;
        if delta.abs() < 1e-4 {
            return Err("nothing changes: set the wetland share to another value".into());
        }
        if delta.abs() > r.max_change_share + 1e-9 {
            return Err(format!(
                "an order may change the wetland area by at most {:.0} percent of the unit; this one {:.1} percent",
                100.0 * r.max_change_share,
                100.0 * delta.abs()
            ));
        }
        let restore = delta > 0.0;
        let area_ha = game.package().reaches[unit].area_km2 * 100.0;
        let hectares = delta.abs() * area_ha;
        let factor = if restore {
            r.restore_factor
        } else {
            r.drain_factor
        };
        // The hydrology follows the store of `upstream_sim::wetland` (docs/modules/wetlands.md):
        // the wetland holds back runoff above its normal depth and releases it over days, and
        // evaporates near the open-water rate; the sensitivity runs give lower flood peaks and,
        // where summers are dry, slightly lower low flows with more wetland.
        let effect = if restore {
            format!(
                "Restores {hectares:.0} ha of wetland in unit {unit} (now {:.1} percent of the unit, then {:.1}): runoff of the unit passes the wetland, flood peaks are held back; the wetland evaporates like open water, so dry-season flows can fall a little; the land leaves farming.",
                100.0 * now,
                100.0 * share
            )
        } else {
            format!(
                "Drains {hectares:.0} ha of wetland in unit {unit} (now {:.1} percent of the unit, then {:.1}): the stored water runs off, flood peaks of the unit are no longer held back; the land becomes farmland.",
                100.0 * now,
                100.0 * share
            )
        };
        Ok(WetlandOrder {
            share,
            hectares,
            restore,
            units: factor * hectares / r.unit_ha,
            effect,
        })
    }

    /// Wastewater upgrade of the plants of `unit` to `level`.
    pub fn wastewater_order(
        &self,
        game: &Game,
        unit: usize,
        level: &str,
    ) -> Result<WastewaterOrder, String> {
        let target = level_of(level).ok_or_else(|| format!("unknown treatment level {level:?}"))?;
        let q = game
            .landscape
            .as_ref()
            .and_then(|l| l.quality.as_ref())
            .ok_or("this package has no water-quality data")?;
        let (persons, lowest) = q
            .plant_summary(unit)
            .ok_or("no wastewater plant in this unit")?;
        if level_rank(target) <= level_rank(lowest) {
            return Err(format!(
                "the plants of this unit already treat at the {} level",
                level_name(lowest)
            ));
        }
        let factor = self
            .rules
            .wastewater
            .upgrade_factor
            .get(level)
            .copied()
            .ok_or_else(|| format!("no cost factor for level {level}"))?;
        let design_m3d = persons * self.rules.wastewater.m3_per_person_day;
        Ok(WastewaterOrder {
            units: design_m3d * factor / 10_000.0,
            persons,
            effect: format!(
                "Raises the wastewater plants of unit {unit} ({persons:.0} people served) from {} to {level} treatment: lower nutrient, oxygen-demand and bacteria loads in the river",
                level_name(lowest)
            ),
        })
    }

    /// Node trains from the working treatment plants: `plants` lists `(unit, train id,
    /// capacity after condition in m3/day)`; a plant counts when `covered` says its capacity
    /// serves the unit's public demand at least at the basic level.
    pub fn node_trains(
        &self,
        units: usize,
        plants: &[(usize, String, f64)],
        covered: impl Fn(usize, f64) -> bool,
    ) -> Vec<Option<TreatmentTrain>> {
        let mut best: Vec<Option<&TrainDef>> = vec![None; units];
        let mut capacity = vec![0.0; units];
        for (u, id, cap) in plants {
            capacity[*u] += cap;
            if let Some(t) = self.rules.train(id)
                && best[*u].is_none_or(|b| t.rank > b.rank)
            {
                best[*u] = Some(t);
            }
        }
        (0..units)
            .map(|u| {
                best[u]
                    .filter(|_| covered(u, capacity[u]))
                    .map(TrainDef::train)
            })
            .collect()
    }

    /// Feeds the season of the demand nodes to the society crate's summary builder: cases,
    /// deaths and the relative risk of each node, people and the people whose water meets the
    /// guidelines. `people[u] = (public, private)`; `scale` brings the catchment to the country;
    /// `private_safe_share` is the share of private wells and springs that meets the guidelines.
    pub fn add_health(
        &self,
        builder: &mut SummaryBuilder,
        nodes: &[NodeSeason],
        people: &[(f64, f64)],
        scale: f64,
        private_safe_share: f64,
    ) {
        for (n, (public, private)) in nodes.iter().zip(people) {
            let days = f64::from(n.days.max(1));
            let compliant = f64::from(n.days_compliant) / days;
            let total = (public + private) * scale;
            let safe = (public * compliant + private * private_safe_share) * scale;
            builder.add_cholera(n.cholera_cases * scale, n.cholera_deaths * scale);
            builder.add_health(
                &Outcome {
                    cases: n.cases * scale,
                    deaths: n.deaths * scale,
                    relative_risk: n.relative_risk_mean.max(0.0),
                },
                total,
                safe,
            );
        }
    }

    /// Messages about drinking water of a season: nitrate above the guideline, microbial
    /// failures (unit index, text).
    pub fn quality_messages(&self, nodes: &[NodeSeason]) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        for (u, n) in nodes.iter().enumerate() {
            let days = f64::from(n.days.max(1));
            if n.days_nitrate_fail > 0 {
                out.push((
                    u,
                    format!(
                        "Drinking water in unit {u} exceeded the nitrate guideline (50 mg/L) on {} of {} days (maximum {:.0} mg/L).",
                        n.days_nitrate_fail, n.days, n.nitrate_max
                    ),
                ));
            }
            // Turbid tap water (above 1 NTU, the operational limit of Directive (EU) 2020/2184 at
            // the plant) on a tenth of the days or more: sediment from the catchment or a karst
            // spring after storms that the treatment did not hold back.
            // Only events that reach the WHO single-sample value of 5 NTU in the raw water are news;
            // a spring a little cloudy after snowmelt is not.
            if f64::from(n.days_turbid) / days >= 0.1 && n.raw_turbidity_max >= 5.0 {
                out.push((
                    u,
                    format!(
                        "Turbid drinking water in unit {u}: above 1 NTU on {} of {} days (raw water up to {:.0} NTU after heavy rain). Filtration before the disinfection holds the sediment back; soil care and less bare farmland upstream lower it.",
                        n.days_turbid, n.days, n.raw_turbidity_max
                    ),
                ));
            }
            if f64::from(n.days_microbial_fail) / days > 0.05 {
                // Cholera cases are not counted here: the player sees them only through the
                // epidemic declaration (fog of knowledge, game crate `epidemic`).
                out.push((
                    u,
                    format!(
                        "Drinking water in unit {u} failed the microbial check on {} of {} days; {:.0} cases of diarrhoea this season.",
                        n.days_microbial_fail,
                        n.days,
                        (n.cases - n.cholera_cases).max(0.0)
                    ),
                ));
            }
        }
        out
    }
}

impl Default for LandscapeActions {
    fn default() -> Self {
        Self::new()
    }
}

upstream_sim::snapshot! { LandscapeActions {
    saved { applied: BTreeSet<u32>, nodes: Vec<NodeSeason> }
    fixed { rules, levers, recharge, own }
} }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_rules_parse_and_have_ordered_trains() {
        let r = LandscapeRules::default_rules();
        assert!(r.trains.len() >= 3);
        let ranks: Vec<u32> = r.trains.iter().map(|t| t.rank).collect();
        assert!(ranks.windows(2).all(|w| w[0] < w[1]), "{ranks:?}");
        for t in &r.trains {
            assert_eq!(t.train().stages.len(), t.stages.len(), "{}", t.id);
        }
        assert!(r.land_use.cost_factor.contains_key("built"));
    }

    #[test]
    fn the_compaction_path_interpolates_and_its_reference_is_the_calibration_mean() {
        let c = LandscapeRules::default_rules().compaction;
        assert!((c.at(1900.0) - c.path[0][1]).abs() < 1e-12);
        assert!((c.at(2100.0) - c.path.last().unwrap()[1]).abs() < 1e-12);
        let mid = 0.5 * (c.path[0][0] + c.path[1][0]);
        assert!((c.at(mid) - 0.5 * (c.path[0][1] + c.path[1][1])).abs() < 1e-12);
        // The path rises, so the reference lies between its value at the two ends.
        let [a, b] = c.reference_years;
        let r = c.reference();
        assert!(
            r > c.at(f64::from(a)) && r < c.at(f64::from(b) + 1.0),
            "{r}"
        );
    }

    #[test]
    fn levels_round_trip() {
        for (name, level) in LEVELS {
            assert_eq!(level_of(name), Some(level));
            assert_eq!(level_name(level), name);
        }
    }
}
