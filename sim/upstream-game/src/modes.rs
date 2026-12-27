//! Modes of a run: campaign, historic scenario and sandbox; the end of a run, its score and
//! grade, and the record behind the debrief (`docs/modules/modes.md`).
//!
//! The tables are `regions/common/modes.toml` ([`ModeRules`]: campaign lengths, score, grades,
//! sandbox ranges) and `regions/<region>/scenarios.toml` ([`Scenario`]). The state of a run is
//! [`RunState`]: plain data beside the country state, written once per turn by [`RunState::record`]
//! and never read by the turn resolution, so it cannot change the game's numbers.
//!
//! Rules:
//!
//! - A run ends when a season is played and the next one would belong to a year after
//!   [`RunSetup::end_year`]. It then has the status [`GameStatus::Completed`]. A loss in the last
//!   season stays a loss.
//! - The score is the mean over the seasons played of four components, each mapped to 0 to 1
//!   between two anchors of the table, times the weights (sum 100). A completed campaign gets the
//!   grade of its score; a lost one gets none. A scenario is won when every objective is met at
//!   its end.
//! - The sandbox and the free play after an end have no lose conditions and no score
//!   ([`RunState::no_loss`] goes to [`crate::turn::Decisions::no_loss`]).

use crate::voters::founding::Choice;
use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::data::Status;
use crate::groups::{Cause, Contribution};
use crate::state::{GameStatus, LoseReason};
use crate::summary::SeasonSummary;
use crate::turn::{Event, TurnResult};

// ---- tables ----------------------------------------------------------------------------------

/// A campaign length offered on the start screen.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignLength {
    /// Last year played (its autumn is the last season).
    pub end_year: i32,
    pub name: String,
    pub note: String,
}

/// Linear map of a season's value to 0 to 1: `zero` gives 0, `full` gives 1 (either order).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub zero: f64,
    pub full: f64,
}

impl Anchor {
    pub fn map(&self, v: f64) -> f64 {
        ((v - self.zero) / (self.full - self.zero)).clamp(0.0, 1.0)
    }
}

/// The score: weights (sum 100) and anchors of the components.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoringRules {
    pub weight_safe_water: f64,
    pub weight_ecology: f64,
    pub weight_debt: f64,
    pub weight_standing: f64,
    /// Share of the people with safe drinking water.
    pub safe_water: Anchor,
    /// Ecology index, 0 to 1.
    pub ecology: Anchor,
    /// Net debt of the water fund over the annual GDP.
    pub debt_per_gdp: Anchor,
    /// Standing in climate diplomacy, 0 to 100.
    pub standing: Anchor,
    pub status: Status,
    pub source: String,
}

/// A grade: the best one whose `min_share` the run reaches applies. The share is the position of
/// the score between the two measured runs of [`Reference`]: 0 for a run without any decision,
/// 1 for the scripted strategy.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grade {
    pub id: String,
    pub name: String,
    /// `None`: the lowest grade.
    #[serde(default)]
    pub min_share: Option<f64>,
    pub text: String,
}

/// Points of two measured runs of one campaign length in one package (`modes_run` example):
/// without any decision, and with a simple scripted strategy. Maps differ in what a player can
/// reach, so the grade is read between them.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    /// Folder name of the package; empty in the fallback of `modes.toml`.
    #[serde(default)]
    pub package: String,
    #[serde(default)]
    pub end_year: i32,
    pub passive: f64,
    pub played: f64,
    #[serde(default)]
    pub note: String,
}

impl Reference {
    /// Position of `points` between the passive (0) and the scripted run (1).
    pub fn share(&self, points: f64) -> f64 {
        (points - self.passive) / (self.played - self.passive)
    }
}

/// How a run starts in another year than the first of the record.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartRules {
    /// Calendar years simulated before the start year.
    pub lead_years: i32,
    /// Knowledge nodes whose first real year lies at least this many years before the start
    /// year are owned at the start, unless the scenario sets its own lag.
    pub knowledge_lag_years: i32,
    pub status: Status,
    pub source: String,
}

/// An emissions path the sandbox offers.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathChoice {
    /// Baseline id of the package's climate (`scenario_<id>.csv`).
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SandboxRules {
    /// Range of the warming offset, K.
    pub warming_min_k: f64,
    pub warming_max_k: f64,
    /// Range of the factor on every water demand.
    pub demand_min: f64,
    pub demand_max: f64,
    pub path: Vec<PathChoice>,
    pub note: String,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreePlayRules {
    /// Last year of the free play and the sandbox: after the horizon of the emission tables the
    /// emissions stay at their last value.
    pub last_year: i32,
    pub status: Status,
    pub source: String,
}

/// `regions/common/modes.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeRules {
    pub campaign: Vec<CampaignLength>,
    pub scoring: ScoringRules,
    pub grade: Vec<Grade>,
    /// Reference of packages without a measured one.
    pub default_reference: Reference,
    pub start: StartRules,
    pub free_play: FreePlayRules,
    pub sandbox: SandboxRules,
}

/// What an objective measures, from the season samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quantity {
    /// Share of the people with safe drinking water.
    SafeShare,
    /// Share of the people connected and supplied.
    ServedShare,
    /// Delivered over requested water.
    DeliveredShare,
    /// Ecology index.
    Ecology,
    /// Net debt, million EUR.
    DebtMeur,
    /// Net debt over the annual GDP.
    DebtPerGdp,
    Standing,
    Approval,
    /// Deaths from water-borne disease per 100,000 and season.
    DeathsPer100k,
    /// Direct flood damage, million EUR.
    FloodDamageMeur,
    /// Glacier area, km2.
    GlacierKm2,
}

/// How the season values become one number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Statistic {
    /// Value of the last season that counts.
    End,
    Mean,
    Min,
    Max,
    Sum,
}

/// An objective: a statistic of a quantity over the seasons that count, against a threshold.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Objective {
    pub id: String,
    /// Sentence with `{target}` for the threshold.
    pub text: String,
    pub quantity: Quantity,
    pub statistic: Statistic,
    /// Season codes that count (`MAM`, `JJA`, `SON`, `DJF`); empty: all.
    #[serde(default)]
    pub seasons: Vec<String>,
    /// First year that counts.
    #[serde(default)]
    pub from_year: Option<i32>,
    /// True: the value must reach the threshold; false: it must not exceed it.
    pub at_least: bool,
}

/// A law in force at the start.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartLaw {
    pub id: String,
    #[serde(default)]
    pub level: f64,
    #[serde(default)]
    pub choice: Option<String>,
}

/// Stations standing at the start (`at`: `outlet`, `basin` or `spread:N`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartStations {
    #[serde(rename = "type")]
    pub type_id: String,
    pub at: String,
}

/// Starting conditions the simulation of the lead-in cannot supply.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartConditions {
    /// Net debt of the water fund, million EUR.
    #[serde(default)]
    pub debt_meur: f64,
    #[serde(default)]
    pub political_capital: Option<f64>,
    /// Standing in climate diplomacy.
    #[serde(default)]
    pub standing: Option<f64>,
    /// First year whose spring brings an election; before it the government stays in office
    /// whatever the approval is (a coalition that outlasts elections). A year after the end: no
    /// election at all. `None`: the interval of the country from the start year.
    #[serde(default)]
    pub first_election_year: Option<i32>,
    /// Lag of the owned knowledge behind the real first years ([`StartRules`]).
    #[serde(default)]
    pub knowledge_lag_years: Option<i32>,
    #[serde(default)]
    pub law: Vec<StartLaw>,
    #[serde(default)]
    pub station: Vec<StartStations>,
    /// Where these values come from.
    #[serde(default)]
    pub source: String,
}

/// Thresholds of a scenario for one package, measured with headless runs.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioPackage {
    /// Folder name of the package.
    pub id: String,
    /// Threshold of every objective in this package.
    pub target: BTreeMap<String, f64>,
    /// What the passive and the scripted run reached (documentation of the thresholds).
    pub measured: String,
}

/// A source of the briefing.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub text: String,
    pub url: String,
}

/// A historic scenario (`[[scenario]]` of `regions/<region>/scenarios.toml`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub title: String,
    pub start_year: i32,
    pub end_year: i32,
    /// What happened, in two or three short paragraphs.
    pub briefing: String,
    /// The task in one sentence.
    pub task: String,
    /// Landscape components of the package the scenario needs (`glaciers`, ...).
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(default)]
    pub start: StartConditions,
    pub objective: Vec<Objective>,
    pub package: Vec<ScenarioPackage>,
    pub source: Vec<Source>,
    pub status: Status,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenarioFile {
    #[serde(default)]
    scenario: Vec<Scenario>,
    #[serde(default)]
    reference: Vec<Reference>,
}

/// The tables of the modes.
#[derive(Clone, Debug)]
pub struct ModeTables {
    pub rules: ModeRules,
    pub scenarios: Vec<Scenario>,
    /// Measured campaigns of the region's packages.
    pub references: Vec<Reference>,
}

impl ModeTables {
    pub fn from_strs(modes: &str, scenarios: &str) -> Result<Self, String> {
        let region: ScenarioFile =
            toml::from_str(scenarios).map_err(|e| format!("scenarios.toml: {e}"))?;
        let t = Self {
            rules: toml::from_str(modes).map_err(|e| format!("modes.toml: {e}"))?,
            scenarios: region.scenario,
            references: region.reference,
        };
        t.validate()?;
        Ok(t)
    }

    /// Reads `common/modes.toml` and the optional `<region>/scenarios.toml`.
    pub fn load(common: &Path, region: &Path) -> Result<Self, String> {
        let modes = common.join("modes.toml");
        let modes = std::fs::read_to_string(&modes)
            .map_err(|e| format!("cannot read {}: {e}", modes.display()))?;
        let scenarios = region.join("scenarios.toml");
        let scenarios = if scenarios.exists() {
            std::fs::read_to_string(&scenarios)
                .map_err(|e| format!("cannot read {}: {e}", scenarios.display()))?
        } else {
            String::new()
        };
        Self::from_strs(&modes, &scenarios)
    }

    pub fn scenario(&self, id: &str) -> Option<&Scenario> {
        self.scenarios.iter().find(|s| s.id == id)
    }

    /// The measured runs a campaign to `end_year` in `package` is graded against.
    pub fn reference(&self, package: &str, end_year: i32) -> &Reference {
        self.references
            .iter()
            .find(|r| r.package == package && r.end_year == end_year)
            .unwrap_or(&self.rules.default_reference)
    }

    /// The grade of `points` after a campaign to `end_year` in `package`.
    pub fn grade(&self, package: &str, end_year: i32, points: f64) -> Option<&Grade> {
        let share = self.reference(package, end_year).share(points);
        self.rules
            .grade
            .iter()
            .find(|g| g.min_share.is_none_or(|m| share >= m))
    }

    fn validate(&self) -> Result<(), String> {
        let mut errs = Vec::new();
        for r in self
            .references
            .iter()
            .chain([&self.rules.default_reference])
        {
            if r.played <= r.passive {
                errs.push(format!(
                    "reference {} {}: the scripted run is not better than the passive one",
                    r.package, r.end_year
                ));
            }
        }
        let r = &self.rules;
        let s = &r.scoring;
        let sum = s.weight_safe_water + s.weight_ecology + s.weight_debt + s.weight_standing;
        if (sum - 100.0).abs() > 1e-9 {
            errs.push(format!("score weights add up to {sum}, not 100"));
        }
        for (what, a) in [
            ("safe_water", s.safe_water),
            ("ecology", s.ecology),
            ("debt_per_gdp", s.debt_per_gdp),
            ("standing", s.standing),
        ] {
            if (a.full - a.zero).abs() < 1e-12 {
                errs.push(format!("scoring.{what}: the anchors are equal"));
            }
        }
        if r.campaign.is_empty() {
            errs.push("no campaign length".into());
        }
        let falling = |w: &[Grade]| match (w[0].min_share, w[1].min_share) {
            (Some(a), Some(b)) => b < a,
            (Some(_), None) => true,
            (None, _) => false,
        };
        if !r.grade.windows(2).all(falling) || r.grade.last().is_none_or(|g| g.min_share.is_some())
        {
            errs.push("grades must fall from the best to one without min_share".into());
        }
        if r.start.lead_years < 1 {
            errs.push("start.lead_years must be at least 1".into());
        }
        for (what, source) in [
            ("scoring", &s.source),
            ("start", &r.start.source),
            ("free_play", &r.free_play.source),
            ("sandbox", &r.sandbox.source),
        ] {
            if source.trim().is_empty() {
                errs.push(format!("{what}: empty source"));
            }
        }
        for (i, sc) in self.scenarios.iter().enumerate() {
            let id = &sc.id;
            if self.scenarios[..i].iter().any(|o| &o.id == id) {
                errs.push(format!("scenario {id} is listed twice"));
            }
            if sc.end_year <= sc.start_year {
                errs.push(format!("scenario {id}: ends before it starts"));
            }
            if sc.source.is_empty() || sc.source.iter().any(|s| s.url.trim().is_empty()) {
                errs.push(format!("scenario {id}: needs sources with addresses"));
            }
            if sc.objective.is_empty() {
                errs.push(format!("scenario {id}: no objective"));
            }
            for o in &sc.objective {
                if !o.text.contains("{target}") {
                    errs.push(format!("scenario {id}, {}: text without {{target}}", o.id));
                }
                for p in &sc.package {
                    if !p.target.contains_key(&o.id) {
                        errs.push(format!("scenario {id}: package {} lacks {}", p.id, o.id));
                    }
                }
            }
            for p in &sc.package {
                if p.measured.trim().is_empty() {
                    errs.push(format!("scenario {id}: package {} is not measured", p.id));
                }
            }
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(errs.join("; "))
        }
    }
}

// ---- state of a run --------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Campaign,
    Scenario,
    Sandbox,
}

/// Levers of the sandbox. The defaults change nothing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SandboxLevers {
    /// Global warming added to the climate of every season played from now on, K.
    pub warming_k: f64,
    /// Baseline emissions path (empty: that of the package); fixed at the start.
    pub emissions_path: String,
    /// Factor on every water demand.
    pub demand_factor: f64,
    /// The water fund's debt is cancelled after every season.
    pub free_money: bool,
    /// Political capital is filled up after every season.
    pub free_capital: bool,
    /// Every knowledge node is owned from the start (also those of later years).
    pub all_knowledge: bool,
    /// A collapse of the Atlantic overturning circulation (`regions/common/amoc.toml`).
    #[serde(default)]
    pub amoc: Option<upstream_sim::amoc::Collapse>,
}

impl Default for SandboxLevers {
    fn default() -> Self {
        Self {
            warming_k: 0.0,
            emissions_path: String::new(),
            demand_factor: 1.0,
            free_money: false,
            free_capital: false,
            all_knowledge: false,
            amoc: None,
        }
    }
}

/// Whether a run plays with the economic model (`economy2`). A new run asks for it by default; after the load the setup says
/// whether the model runs, and the save keeps that. A save names it only when it is on, so that a save of a game without the
/// model has the same bytes as before the model was the default, and a save without the entry goes on without the model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EconomyModel {
    #[default]
    On,
    Off,
}

impl EconomyModel {
    pub fn from_on(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }

    pub fn is_on(&self) -> bool {
        *self == Self::On
    }

    fn off() -> Self {
        Self::Off
    }

    fn is_off(&self) -> bool {
        !self.is_on()
    }
}

/// What was chosen on the start screen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RunSetup {
    pub mode: Mode,
    /// Scenario id (mode `Scenario`), else empty.
    pub scenario: String,
    /// First year played; `None`: the first of the record.
    pub start_year: Option<i32>,
    /// Last year played; the sandbox ends with the simulated climate only. 0: the last length
    /// of the table.
    pub end_year: i32,
    /// Seed of the weather generator and of the draws (elections, events); set by the load.
    pub seed: u64,
    pub levers: SandboxLevers,
    /// Elections without camps, government programmes and coalitions (`politics`).
    #[serde(default)]
    pub simple_elections: bool,
    /// The player's party where the voter model holds the elections (`voters::coupling`).
    #[serde(default, skip_serializing_if = "Choice::is_default")]
    pub party: Choice,
    #[serde(
        default = "EconomyModel::off",
        skip_serializing_if = "EconomyModel::is_off"
    )]
    pub economy: EconomyModel,
}

impl RunSetup {
    /// The run of a save made before the modes existed: the standard campaign without the economic model.
    pub fn before_the_modes() -> Self {
        Self {
            economy: EconomyModel::Off,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    Playing,
    /// The run has ended ([`RunState::end`]); no season can be played.
    Ended,
    /// The player goes on after a completed run: no loss, no score, nothing recorded.
    FreePlay,
}

/// The values of one season that the score, the objectives and the debrief need.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ScoreSample {
    pub year: i32,
    /// `MAM`, `JJA`, `SON` or `DJF` (winter counts to the year of its January).
    pub season: String,
    pub population: f64,
    pub safe_share: f64,
    pub served_share: f64,
    pub delivered_share: f64,
    pub ecology: f64,
    pub debt_meur: f64,
    pub gdp_meur_year: f64,
    pub standing: f64,
    pub approval: f64,
    /// The player was in opposition (`opposition.rs`); absent in older saves.
    #[serde(default)]
    pub in_opposition: bool,
    pub deaths_per_100k: f64,
    pub flood_damage_meur: f64,
    /// Glacier area, km2 (0 without glaciers).
    pub glacier_km2: f64,
    /// Reserve of the capital, m3, and the share of its demand that lacked water.
    pub capital_reserve_m3: f64,
    pub capital_shortage: f64,
    /// Causes of the change of the mean approval: label and points.
    pub approval_causes: Vec<(String, f64)>,
}

/// Predicted band of one quantity in one season and what came.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prediction {
    pub label: String,
    pub unit: String,
    /// Target of the simulation (`discharge`, `peak`, `low`, `storage`, `head`, `shortage`) and
    /// its unit index.
    pub target: String,
    pub index: usize,
    /// Factor from the target's unit to `unit`.
    pub factor: f64,
    /// Season code of each band.
    pub seasons: Vec<String>,
    /// 5, 50 and 95 % with the decision, and the median without it.
    pub p05: Vec<f64>,
    pub p50: Vec<f64>,
    pub p95: Vec<f64>,
    pub without_p50: Vec<f64>,
}

/// A season after the decision took effect, against the prediction for it: the first one for a law, those of the first year for a
/// work.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub label: String,
    pub unit: String,
    pub year: i32,
    pub season: String,
    pub p05: f64,
    pub p50: f64,
    pub p95: f64,
    pub without_p50: f64,
    pub actual: f64,
}

impl DecisionRecord {
    /// For every quantity the season in which the decision was expected to change most, the first one when nothing was.
    pub fn telling_outcomes(&self) -> Vec<&Outcome> {
        let effect = |o: &Outcome| (o.p50 - o.without_p50).abs();
        let mut out: Vec<&Outcome> = Vec::new();
        for o in &self.outcomes {
            match out.iter_mut().find(|x| x.label == o.label) {
                Some(best) if effect(o) > effect(best) => *best = o,
                Some(_) => {}
                None => out.push(o),
            }
        }
        out
    }
}

/// A decision of the player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecisionRecord {
    pub year: i32,
    pub season: String,
    /// `build`, `law`, `repeal`, `motion`, `research`, `enforcement`, `removal`, `treaty`, `refused`,
    /// `payment`, `complaint`, `sanction`, `withdrawal`, `pledge` or `maintenance`.
    pub kind: String,
    /// Project kind, law id or node id.
    pub id: String,
    pub text: String,
    pub cost_meur: f64,
    /// Uid of the project, 0 for the others.
    pub uid: u32,
    /// `<season> <year>` from which the decision acts; empty while it does not.
    pub in_effect: String,
    /// What the preview showed, when the player made one.
    pub predictions: Vec<Prediction>,
    pub outcomes: Vec<Outcome>,
}

/// Treaty violations of a neighbour that the player could not see.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViolationRecord {
    pub neighbour: String,
    pub treaty: String,
    pub first_year: i32,
    pub last_year: i32,
    /// Seasons of hidden violation.
    pub seasons: u32,
}

/// A line of the run's history.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    pub year: i32,
    pub season: String,
    /// Message kind (`flood`, `health`, `politics`, `day_zero`, ...).
    pub kind: String,
    pub text: String,
    /// Size of the event for the choice of the lines shown (flood damage, deaths, else 0).
    pub weight: f64,
}

/// Value of an objective so far.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectiveState {
    pub id: String,
    pub text: String,
    /// `None` before the first season that counts.
    pub value: Option<f64>,
    pub target: f64,
    pub at_least: bool,
    pub met: bool,
}

/// Mean of the four score components, 0 to 1, and the points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub safe_water: f64,
    pub ecology: f64,
    pub debt: f64,
    pub standing: f64,
    /// 0 to 100.
    pub points: f64,
}

/// How the run ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunEnd {
    pub year: i32,
    pub season: String,
    /// Empty for a completed run, else `day_zero`, `epidemic`, `unrest` or, in saves made before a
    /// lost election led into opposition, `election`.
    pub lost: String,
    pub score: Score,
    /// Grade id of a completed campaign, else empty.
    pub grade: String,
    pub objectives: Vec<ObjectiveState>,
    /// Whether a scenario was won.
    pub won: bool,
}

/// State of a run beside the country state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RunState {
    pub setup: RunSetup,
    pub phase: Phase,
    pub end: Option<RunEnd>,
    /// One per season that counts.
    pub samples: Vec<ScoreSample>,
    pub decisions: Vec<DecisionRecord>,
    pub violations: Vec<ViolationRecord>,
    pub log: Vec<LogEntry>,
}

/// Id of a lose reason in [`RunEnd::lost`].
pub fn lose_id(r: LoseReason) -> &'static str {
    match r {
        LoseReason::DayZero => "day_zero",
        LoseReason::Epidemic => "epidemic",
        LoseReason::Election => "election",
        LoseReason::Unrest => "unrest",
    }
}

/// Score of the samples; zero without any.
pub fn score(rules: &ScoringRules, samples: &[ScoreSample]) -> Score {
    if samples.is_empty() {
        return Score::default();
    }
    let n = samples.len() as f64;
    let mut s = Score::default();
    for c in samples.iter().map(|x| components(rules, x)) {
        s.safe_water += c[0] / n;
        s.ecology += c[1] / n;
        s.debt += c[2] / n;
        s.standing += c[3] / n;
    }
    s.points = rules.weight_safe_water * s.safe_water
        + rules.weight_ecology * s.ecology
        + rules.weight_debt * s.debt
        + rules.weight_standing * s.standing;
    s
}

/// The components of one season, 0 to 1: safe water, ecology, debt, standing.
pub fn components(rules: &ScoringRules, s: &ScoreSample) -> [f64; 4] {
    [
        rules.safe_water.map(s.safe_share),
        rules.ecology.map(s.ecology),
        rules
            .debt_per_gdp
            .map(s.debt_meur / s.gdp_meur_year.max(1.0)),
        rules.standing.map(s.standing),
    ]
}

/// The value of a quantity in one season.
pub fn value_of(q: Quantity, s: &ScoreSample) -> f64 {
    match q {
        Quantity::SafeShare => s.safe_share,
        Quantity::ServedShare => s.served_share,
        Quantity::DeliveredShare => s.delivered_share,
        Quantity::Ecology => s.ecology,
        Quantity::DebtMeur => s.debt_meur,
        Quantity::DebtPerGdp => s.debt_meur / s.gdp_meur_year.max(1.0),
        Quantity::Standing => s.standing,
        Quantity::Approval => s.approval,
        Quantity::DeathsPer100k => s.deaths_per_100k,
        Quantity::FloodDamageMeur => s.flood_damage_meur,
        Quantity::GlacierKm2 => s.glacier_km2,
    }
}

/// Threshold as the player reads it: shares in percent, money and areas as whole numbers.
pub fn target_text(q: Quantity, v: f64) -> String {
    match q {
        Quantity::SafeShare | Quantity::ServedShare | Quantity::DeliveredShare => {
            format!("{:.1} %", 100.0 * v)
        }
        Quantity::DebtPerGdp if v < 0.0 => format!("a reserve of {:.2} % of GDP", -100.0 * v),
        Quantity::DebtMeur if v < 0.0 => format!("a reserve of {:.0} million EUR", -v),
        Quantity::DebtPerGdp => format!("{:.2} % of GDP", 100.0 * v),
        Quantity::Ecology => format!("{v:.3}"),
        Quantity::DebtMeur | Quantity::FloodDamageMeur => format!("{v:.0} million EUR"),
        Quantity::Standing | Quantity::Approval => format!("{v:.0}"),
        Quantity::DeathsPer100k => format!("{v:.2}"),
        Quantity::GlacierKm2 => format!("{v:.0} km2"),
    }
}

impl Objective {
    /// Whether the season counts (its code and the first year).
    pub fn counts(&self, s: &ScoreSample) -> bool {
        (self.seasons.is_empty() || self.seasons.contains(&s.season))
            && self.from_year.is_none_or(|y| s.year >= y)
    }

    /// The objective over `samples` against `target`.
    pub fn evaluate(&self, samples: &[ScoreSample], target: f64) -> ObjectiveState {
        let v: Vec<f64> = samples
            .iter()
            .filter(|s| self.counts(s))
            .map(|s| value_of(self.quantity, s))
            .collect();
        let value = v.last().map(|last| match self.statistic {
            Statistic::End => *last,
            Statistic::Mean => v.iter().sum::<f64>() / v.len() as f64,
            Statistic::Min => v.iter().copied().fold(f64::INFINITY, f64::min),
            Statistic::Max => v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            Statistic::Sum => v.iter().sum(),
        });
        ObjectiveState {
            id: self.id.clone(),
            text: self
                .text
                .replace("{target}", &target_text(self.quantity, target)),
            value,
            target,
            at_least: self.at_least,
            met: value.is_some_and(|v| {
                if self.at_least {
                    v >= target
                } else {
                    v <= target
                }
            }),
        }
    }
}

/// A season as the run records it, from the adapter.
pub struct SeasonFacts<'a> {
    pub year: i32,
    pub season: &'a str,
    /// Year of the next season.
    pub next_year: i32,
    pub summary: &'a SeasonSummary,
    pub glacier_km2: f64,
    /// The player was in opposition during the season.
    pub in_opposition: bool,
    /// Label of an approval cause.
    pub cause_label: &'a dyn Fn(&Cause) -> String,
}

impl RunState {
    pub fn new(setup: RunSetup) -> Self {
        Self {
            setup,
            ..Self::default()
        }
    }

    /// Whether the next season cannot be lost (sandbox, free play).
    pub fn no_loss(&self) -> bool {
        self.setup.mode == Mode::Sandbox || self.phase == Phase::FreePlay
    }

    /// Whether the run has a score (campaigns and scenarios until their end).
    pub fn scored(&self) -> bool {
        !self.no_loss()
    }

    /// Objectives of the scenario in `package` at this point.
    pub fn objectives(&self, tables: &ModeTables, package: &str) -> Vec<ObjectiveState> {
        let Some(sc) = tables.scenario(&self.setup.scenario) else {
            return Vec::new();
        };
        let targets = sc.package.iter().find(|p| p.id == package);
        sc.objective
            .iter()
            .filter_map(|o| {
                let t = targets?.target.get(&o.id)?;
                Some(o.evaluate(&self.samples, *t))
            })
            .collect()
    }

    /// Records a resolved season and ends the run when it is over: a lost turn, or a season
    /// after which the next one lies beyond the end year (the turn then gets the status
    /// [`GameStatus::Completed`] and the event). Does nothing in the free play.
    pub fn record(
        &mut self,
        tables: &ModeTables,
        package: &str,
        turn: &mut TurnResult,
        facts: &SeasonFacts,
    ) {
        if self.phase != Phase::Playing {
            return;
        }
        let s = facts.summary;
        let (req, del) = (
            s.requested_m3.iter().sum::<f64>(),
            s.delivered_m3.iter().sum::<f64>(),
        );
        self.samples.push(ScoreSample {
            year: facts.year,
            season: facts.season.to_string(),
            population: s.population,
            safe_share: s.health.safe_share,
            served_share: s.served_share,
            delivered_share: if req > 0.0 { del / req } else { 1.0 },
            ecology: s.ecology_index,
            debt_meur: turn.state.debt_meur,
            gdp_meur_year: turn.state.gdp_meur_year,
            standing: turn.state.reputation,
            approval: turn.why.mean_after,
            in_opposition: facts.in_opposition,
            deaths_per_100k: turn.deaths_per_100k,
            flood_damage_meur: turn.floods.iter().map(|f| f.damage_meur).sum(),
            glacier_km2: facts.glacier_km2,
            capital_reserve_m3: s.capital.reserve_m3,
            capital_shortage: s.capital_water_shortage_frac(),
            approval_causes: turn
                .why
                .country
                .iter()
                .map(|c: &Contribution| ((facts.cause_label)(&c.cause), c.points))
                .collect(),
        });
        for (neighbour, treaty) in &turn.hidden_violations {
            match self
                .violations
                .iter_mut()
                .find(|v| &v.neighbour == neighbour && &v.treaty == treaty)
            {
                Some(v) => {
                    v.last_year = facts.year;
                    v.seasons += 1;
                }
                None => self.violations.push(ViolationRecord {
                    neighbour: neighbour.clone(),
                    treaty: treaty.clone(),
                    first_year: facts.year,
                    last_year: facts.year,
                    seasons: 1,
                }),
            }
        }
        let lost = match turn.state.status {
            GameStatus::Lost(r) => lose_id(r),
            _ => "",
        };
        // The sandbox has no end of its own: it runs as far as the simulated climate.
        let over = self.setup.mode != Mode::Sandbox && facts.next_year > self.setup.end_year;
        if lost.is_empty() && !over {
            return;
        }
        if lost.is_empty() {
            turn.state.status = GameStatus::Completed;
            turn.events.push(Event::RunCompleted { year: facts.year });
        }
        let score = score(&tables.rules.scoring, &self.samples);
        let objectives = self.objectives(tables, package);
        self.end = Some(RunEnd {
            year: facts.year,
            season: facts.season.to_string(),
            lost: lost.to_string(),
            score,
            grade: if lost.is_empty() && self.setup.mode == Mode::Campaign {
                tables
                    .grade(package, self.setup.end_year, score.points)
                    .map_or(String::new(), |g| g.id.clone())
            } else {
                String::new()
            },
            won: lost.is_empty() && !objectives.is_empty() && objectives.iter().all(|o| o.met),
            objectives,
        });
        self.phase = Phase::Ended;
    }

    /// Goes on after a completed run without loss and score.
    pub fn continue_free_play(&mut self) -> Result<(), String> {
        match &self.end {
            Some(e) if self.phase == Phase::Ended && e.lost.is_empty() => {
                self.phase = Phase::FreePlay;
                Ok(())
            }
            Some(_) if self.phase == Phase::Ended => Err("a lost run cannot go on".into()),
            _ => Err("the run has not ended".into()),
        }
    }

    /// Person-years with safe drinking water so far.
    pub fn safe_person_years(&self) -> f64 {
        self.samples
            .iter()
            .map(|s| s.population * s.safe_share / 4.0)
            .sum()
    }

    /// Sum of the approval points of every cause over the last `seasons`, largest loss first.
    pub fn approval_balance(&self, seasons: usize) -> Vec<(String, f64)> {
        let mut sum: BTreeMap<&str, f64> = BTreeMap::new();
        let from = self.samples.len().saturating_sub(seasons);
        for (label, points) in self.samples[from..].iter().flat_map(|s| &s.approval_causes) {
            *sum.entry(label).or_default() += points;
        }
        let mut v: Vec<(String, f64)> = sum.into_iter().map(|(l, p)| (l.to_string(), p)).collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v
    }
}

#[cfg(test)]
#[path = "modes_tests.rs"]
mod tests;
