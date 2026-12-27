//! The mode of a campaign: loading a scenario or a sandbox, the sandbox levers, the record of
//! every season for score, objectives and debrief (`upstream_game::modes`,
//! `docs/modules/modes.md`).

use std::path::Path;

use upstream_game::{
    modes::{
        DecisionRecord, LogEntry, Mode, ModeTables, Outcome, Phase, Prediction, RunSetup, RunState,
        Scenario, SeasonFacts,
    },
    policy,
    turn::PolicyAction,
};
use upstream_sim::observe::{ensemble::Target, stations::Location};

use super::*;
use crate::calendar::Date;
use crate::start::StartAt;

/// The preview the player looked at last for an action or a law.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Seen {
    key: String,
    predictions: Vec<Prediction>,
}

/// Mode, tables and record of the run.
#[derive(Clone, Debug)]
pub struct Run {
    pub tables: ModeTables,
    /// Folder name of the package (key of the scenario targets).
    pub package: String,
    /// The state to save.
    pub state: RunState,
    /// Previews made this season.
    seen: Vec<Seen>,
    /// Uids that were planned this turn, with their decision (`take` order).
    pending: Vec<DecisionRecord>,
}

/// What a save keeps of a run: the record, the previews of the open plan and the decisions under
/// way. `None` in a save made before the modes existed: the standard campaign then goes on, its
/// record starts with the load.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SavedRun {
    state: RunState,
    seen: Vec<Seen>,
    pending: Vec<DecisionRecord>,
}

impl upstream_sim::snapshot::Snapshot for Run {
    type Ref<'a> = Option<SavedRun>;
    type Owned = Option<SavedRun>;

    fn capture(&self) -> Option<SavedRun> {
        // Without `..`: decide for every new field whether the game changes it.
        let Self {
            tables: _,
            package: _,
            state,
            seen,
            pending,
        } = self;
        Some(SavedRun {
            state: state.clone(),
            seen: seen.clone(),
            pending: pending.clone(),
        })
    }

    fn restore(&mut self, saved: Option<SavedRun>) -> Result<(), String> {
        if let Some(s) = saved {
            self.state = s.state;
            self.seen = s.seen;
            self.pending = s.pending;
        }
        Ok(())
    }

    fn fixed(&self, path: &str, out: &mut Vec<(String, u64)>) {
        use upstream_sim::snapshot::debug_hash;
        out.push((format!("{path}.tables"), debug_hash(&self.tables)));
        out.push((format!("{path}.package"), debug_hash(&self.package)));
    }
}

/// Tables of the modes for tests and tools that build a campaign without files.
fn shipped_tables() -> ModeTables {
    ModeTables::from_strs(include_str!("../../../../regions/common/modes.toml"), "")
        .expect("the shipped modes.toml parses")
}

impl Run {
    /// The standard campaign over the longest length of the table.
    pub(super) fn standard() -> Self {
        let tables = shipped_tables();
        let setup = RunSetup {
            end_year: longest(&tables),
            ..RunSetup::default()
        };
        Self {
            tables,
            package: String::new(),
            state: RunState::new(setup),
            seen: Vec::new(),
            pending: Vec::new(),
        }
    }

    /// The run in words for the player.
    pub fn name(&self) -> String {
        match (self.state.phase, self.state.setup.mode) {
            (Phase::FreePlay, _) => "Free play, no score".into(),
            (_, Mode::Sandbox) => "Sandbox, no score".into(),
            (_, Mode::Scenario) => format!(
                "Scenario: {}",
                self.scenario()
                    .map_or(self.state.setup.scenario.as_str(), |s| s.title.as_str())
            ),
            (_, Mode::Campaign) => format!("Campaign to {}", self.state.setup.end_year),
        }
    }

    pub fn scenario(&self) -> Option<&Scenario> {
        self.tables.scenario(&self.state.setup.scenario)
    }
}

fn longest(tables: &ModeTables) -> i32 {
    tables
        .rules
        .campaign
        .iter()
        .map(|c| c.end_year)
        .max()
        .unwrap_or(crate::time::HORIZON_YEAR)
}

/// Folder name of a package directory.
pub fn package_id(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Why `scenario` cannot be played in the package in `dir` (empty: it can).
pub fn scenario_blocked(scenario: &Scenario, dir: &Path) -> String {
    let id = package_id(dir);
    if !scenario.package.iter().any(|p| p.id == id) {
        let names: Vec<&str> = scenario.package.iter().map(|p| p.id.as_str()).collect();
        return format!("not for this map; it is balanced for {}", names.join(", "));
    }
    let components: Vec<String> =
        std::fs::read_to_string(dir.join("landscape").join("landscape.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| {
                Some(
                    v["components"]
                        .as_array()?
                        .iter()
                        .filter_map(|c| c.as_str().map(str::to_string))
                        .collect(),
                )
            })
            .unwrap_or_default();
    match scenario.needs.iter().find(|n| !components.contains(n)) {
        Some(n) => format!("this map has no {n}"),
        None => String::new(),
    }
}

/// Whether the region offers the economic model to a new run, and why the package in `dir` cannot run it (empty: it can).
pub fn economy_offer(
    regions_dir: &Path,
    region: &str,
    dir: &Path,
) -> Result<(bool, &'static str), String> {
    let read = |folder: &str| {
        std::fs::read_to_string(regions_dir.join(folder).join("economy2.toml")).unwrap_or_default()
    };
    let rules = upstream_game::economy2::rules::parse(&read("common"), &read(region))?;
    let offered = rules.is_some_and(|(_, country)| country.enabled);
    Ok(match offered && !dir.join("economy").is_dir() {
        true => (true, upstream_game::economy2::Missing::NoTables.text()),
        false => (offered, ""),
    })
}

/// `setup` checked against the tables and completed with the years of its scenario.
pub fn resolve_setup(
    tables: &ModeTables,
    dir: &Path,
    setup: &RunSetup,
) -> Result<RunSetup, String> {
    let mut s = setup.clone();
    let b = &tables.rules.sandbox;
    match s.mode {
        Mode::Campaign => {
            s.scenario.clear();
            s.levers = Default::default();
        }
        Mode::Scenario => {
            let sc = tables
                .scenario(&s.scenario)
                .ok_or_else(|| format!("unknown scenario {:?}", s.scenario))?;
            let why = scenario_blocked(sc, dir);
            if !why.is_empty() {
                return Err(format!("{}: {why}", sc.title));
            }
            s.start_year = Some(sc.start_year);
            s.end_year = sc.end_year;
            s.levers = Default::default();
        }
        Mode::Sandbox => {
            s.scenario.clear();
            s.end_year = tables.rules.free_play.last_year;
            let l = &mut s.levers;
            l.warming_k = l.warming_k.clamp(b.warming_min_k, b.warming_max_k);
            l.demand_factor = l.demand_factor.clamp(b.demand_min, b.demand_max);
            if !l.emissions_path.is_empty() && !b.path.iter().any(|p| p.id == l.emissions_path) {
                return Err(format!("unknown emissions path {:?}", l.emissions_path));
            }
        }
    }
    if s.end_year == 0 {
        s.end_year = longest(tables);
    }
    if s.start_year.is_some_and(|y| y > s.end_year) {
        return Err("the run ends before it starts".into());
    }
    Ok(s)
}

impl Campaign {
    /// [`Campaign::load_with_progress`] for a run with the mode `setup`: the start year, the
    /// starting conditions of a scenario, the levers of a sandbox.
    pub fn load_run(
        package_dir: &Path,
        regions_dir: &Path,
        region: &str,
        seed: u64,
        setup: &RunSetup,
        progress: &Progress,
    ) -> Result<(Self, Game), String> {
        let tables = ModeTables::load(&regions_dir.join("common"), &regions_dir.join(region))?;
        let mut setup = resolve_setup(&tables, package_dir, setup)?;
        setup.seed = seed;
        if std::env::var("UPSTREAM_ECONOMY").is_ok_and(|v| v == "off") {
            setup.economy = EconomyModel::Off;
        }
        let start = setup.start_year.map(|year| StartAt {
            year,
            lead_years: tables.rules.start.lead_years,
        });
        let path = &setup.levers.emissions_path;
        let baseline = (!path.is_empty()).then_some(path.as_str());
        let (mut campaign, mut game) = Self::load_from(
            package_dir,
            regions_dir,
            region,
            seed,
            (start, baseline),
            setup.economy,
            None,
            progress,
        )?;
        setup.economy = campaign.economy_model();
        campaign.run = Run {
            package: package_id(package_dir),
            state: RunState::new(setup),
            tables,
            seen: Vec::new(),
            pending: Vec::new(),
        };
        campaign.begin_run(&mut game)?;
        Ok((campaign, game))
    }

    /// The campaign of a save (`crate::save`): built for the start year and the emissions path of
    /// `setup` (the run as it was saved), then the saved state is put in.
    pub(crate) fn resume_run(
        package_dir: &Path,
        regions_dir: &Path,
        region: &str,
        seed: u64,
        setup: &RunSetup,
        saved: crate::save::SavedCampaign,
        progress: &Progress,
    ) -> Result<(Self, Game), String> {
        let tables = ModeTables::load(&regions_dir.join("common"), &regions_dir.join(region))?;
        let start = setup.start_year.map(|year| StartAt {
            year,
            lead_years: tables.rules.start.lead_years,
        });
        let path = &setup.levers.emissions_path;
        let economy = saved.economy_model(setup);
        let (mut campaign, game) = Self::load_from(
            package_dir,
            regions_dir,
            region,
            seed,
            (start, (!path.is_empty()).then_some(path.as_str())),
            economy,
            Some(saved),
            progress,
        )?;
        campaign.run.tables = tables;
        campaign.run.package = package_id(package_dir);
        campaign.run.state.setup.economy = campaign.economy_model();
        Ok((campaign, game))
    }

    /// Whether this campaign runs the economic model.
    pub fn economy_model(&self) -> EconomyModel {
        EconomyModel::from_on(upstream_game::economy2::model(&self.cfg).is_some())
    }

    /// First year whose figures by industry, state and firm the tables of the economic model cover.
    pub fn economy_structure_year(&self) -> Option<i32> {
        let e = self.cfg.economy2.as_ref()?;
        Some(e.country.structure_year.value)
    }

    /// Why a run that asked for the economic model goes without it, in words for the player; empty when nothing is missing.
    pub fn economy_note(&self) -> &'static str {
        self.economy_missing.map_or("", |m| m.text())
    }

    /// Starting conditions of the scenario, knowledge of the start year, levers of the sandbox.
    fn begin_run(&mut self, game: &mut Game) -> Result<(), String> {
        if let Some(c) = game.climate.as_mut()
            && self.run.state.no_loss()
        {
            c.extend_horizon(self.run.tables.rules.free_play.last_year);
        }
        let setup = self.run.state.setup.clone();
        let scenario = self.run.scenario().cloned();
        let first_year = game
            .package()
            .dates
            .first()
            .map(|d| d.season_start_on_or_after().season_year());
        if let Some(year) = setup.start_year.filter(|y| Some(*y) > first_year) {
            let lag = scenario
                .as_ref()
                .and_then(|s| s.start.knowledge_lag_years)
                .unwrap_or(self.run.tables.rules.start.knowledge_lag_years);
            self.grant_knowledge(game, year - lag)?;
        }
        if std::env::var_os("UPSTREAM_DEV_OPPOSITION").is_some() {
            // Development lever: checks and screenshots of the opposition start in it.
            upstream_game::opposition::leave_office(&self.cfg, &mut self.state);
        }
        if let Some(sc) = &scenario {
            let s = &sc.start;
            self.state.debt_meur = s.debt_meur;
            if let Some(c) = s.political_capital {
                self.state.political_capital = c;
            }
            if let Some(v) = s.standing {
                self.state.reputation = v;
            }
            if let Some(year) = s.first_election_year {
                let years = (year - self.state.year()).max(0) as u32;
                self.state.next_election_season =
                    self.state.season + years * upstream_game::state::SEASONS_PER_YEAR;
            }
            for law in &s.law {
                let i = self
                    .state
                    .policies
                    .iter()
                    .position(|p| p.id == law.id)
                    .ok_or_else(|| format!("scenario {}: unknown law {}", sc.id, law.id))?;
                self.state.policies[i].level = law.level;
                if law.choice.is_some() {
                    self.state.policies[i].choice.clone_from(&law.choice);
                }
            }
            for st in &s.station {
                let wide = game
                    .knowledge
                    .network
                    .types
                    .get(&st.type_id)
                    .ok_or_else(|| format!("scenario {}: unknown station {}", sc.id, st.type_id))?
                    .wide_area;
                if wide {
                    game.knowledge
                        .add_station(&st.type_id, Location::Basin, None)?;
                    continue;
                }
                let units = game.package().units();
                let at = crate::knowledge_state::placement(&st.at, units, game.package().outlet)?;
                for u in at.into_iter().filter(|u| self.owners.is_own(*u)) {
                    let reference = Some(self.mean_outflow_m3s[u]);
                    game.knowledge
                        .add_station(&st.type_id, Location::Unit(u), reference)?;
                }
            }
            self.inputs = policy::sim_inputs(&self.cfg, &self.state);
        }
        if setup.mode == Mode::Sandbox {
            if setup.levers.all_knowledge {
                self.grant_knowledge(game, i32::MAX)?;
            }
            self.set_levers(game, &setup.levers);
        }
        self.begin_politics();
        self.begin_elections()
    }

    /// Grants every node whose first real year is `until` at the latest.
    fn grant_knowledge(&self, game: &mut Game, until: i32) -> Result<(), String> {
        let ids: Vec<String> = game
            .knowledge
            .tree
            .nodes
            .iter()
            .filter(|n| n.earliest_year <= until)
            .map(|n| n.id.clone())
            .collect();
        ids.iter().try_for_each(|id| game.knowledge.grant_node(id))
    }

    /// The run: mode, tables, record.
    pub fn run(&self) -> &Run {
        &self.run
    }

    /// Replaces the state of the run (tests and tools).
    pub fn set_run_state(&mut self, state: RunState) {
        self.run.state = state;
    }

    /// Sets the levers of a sandbox that can change during the run (the emissions path and the
    /// knowledge are fixed at the start). Takes effect from the next season.
    pub fn set_levers(
        &mut self,
        game: &mut Game,
        levers: &upstream_game::modes::SandboxLevers,
    ) -> bool {
        if self.run.state.setup.mode != Mode::Sandbox {
            return false;
        }
        let b = &self.run.tables.rules.sandbox;
        let l = &mut self.run.state.setup.levers;
        l.warming_k = levers.warming_k.clamp(b.warming_min_k, b.warming_max_k);
        l.demand_factor = levers.demand_factor.clamp(b.demand_min, b.demand_max);
        l.free_money = levers.free_money;
        l.free_capital = levers.free_capital;
        let coming_year = game.current_date().map(Date::season_year);
        l.amoc = match (game.climate.as_mut(), coming_year) {
            (Some(c), Some(year)) => c.set_collapse(levers.amoc, year),
            _ => None,
        };
        let l = l.clone();
        self.stress = l.demand_factor;
        if let Some(c) = game.climate.as_mut() {
            c.set_warming_offset(l.warming_k);
        }
        self.apply_free_levers();
        true
    }

    /// Keeps a turn of the collapse of the Atlantic circulation for the debrief.
    pub(super) fn note_amoc(&mut self, date: Date, text: &str) {
        self.run.state.log.push(LogEntry {
            year: date.season_year(),
            season: date.season().code().into(),
            kind: "climate".into(),
            text: text.into(),
            weight: 0.0,
        });
    }

    /// Free money and political capital.
    fn apply_free_levers(&mut self) {
        if self.run.state.setup.mode != Mode::Sandbox {
            return;
        }
        let l = &self.run.state.setup.levers;
        if l.free_money {
            self.state.debt_meur = self.state.debt_meur.min(0.0);
        }
        if l.free_capital {
            self.state.political_capital = self.cfg.rules.capital.cap;
        }
    }

    /// Goes on after a completed run: no loss, no score.
    pub fn continue_free_play(&mut self, game: &mut Game) -> Result<(), String> {
        self.run.state.continue_free_play()?;
        if let Some(c) = game.climate.as_mut() {
            c.extend_horizon(self.run.tables.rules.free_play.last_year);
        }
        self.state.status = GameStatus::Running;
        // Without loss there is no opposition either, and no camps.
        self.state.opposition_since = None;
        self.state.politics = upstream_game::politics::Politics::default();
        self.state.elections = None;
        self.plan_politics.clear();
        Ok(())
    }

    /// Year whose spring follows the next election; `None` when the run ends before it or cannot be
    /// lost.
    pub fn next_election_year(&self) -> Option<i32> {
        let s = &self.state;
        let ahead = s.next_election_season.checked_sub(s.season)?;
        let season = i64::from(s.season) + i64::from(ahead);
        const PER: i64 = upstream_game::state::SEASONS_PER_YEAR as i64;
        // Elections of real parties fall in any season: the first spring at or after it.
        let year = i64::from(s.start_year) + (season + PER - 1) / PER;
        let run = &self.run.state;
        (!run.no_loss() && year <= i64::from(run.setup.end_year)).then_some(year as i32)
    }

    // ----- record of a season --------------------------------------------------------------

    /// Keeps the preview of a law for the decision record; that of a work comes from its trial ([`Campaign::expect`]).
    pub(super) fn remember_preview(&mut self, key: String, p: &Preview) {
        let predictions = p
            .series
            .iter()
            .zip(&p.targets)
            .map(|(s, (target, index))| Prediction {
                label: s.label.clone(),
                unit: s.unit.clone(),
                target: (*target).to_string(),
                index: *index,
                factor: if s.unit == "Mm3" { 1.0e-6 } else { 1.0 },
                seasons: p
                    .seasons
                    .iter()
                    .map(|s| s.split(' ').next().unwrap_or("").to_string())
                    .collect(),
                p05: s.with.iter().map(|b| b.p05).collect(),
                p50: s.with.iter().map(|b| b.p50).collect(),
                p95: s.with.iter().map(|b| b.p95).collect(),
                without_p50: s.without.iter().map(|b| b.p50).collect(),
            })
            .collect();
        self.run.seen.retain(|s| s.key != key);
        self.run.seen.push(Seen { key, predictions });
    }

    /// Keeps what the trial of a work expected, when the work is ordered.
    pub(crate) fn expect(&mut self, action: &Action, predictions: Vec<Prediction>) {
        let key = Self::action_key(action);
        self.run.seen.retain(|s| s.key != key);
        if !predictions.is_empty() {
            self.run.seen.push(Seen { key, predictions });
        }
    }

    /// Sets the season just played (`last`) beside what the trials of the works in effect during it expected,
    /// in the first year of each work: every season once.
    pub(super) fn compare_trials(&mut self, game: &Game) {
        let Some(o) = self.last.as_ref() else {
            return;
        };
        let (year, season) = (o.year, o.season.code());
        let next = game
            .current_date()
            .map(|d| format!("{} {}", d.season().code(), d.season_year()));
        let mut found = Vec::new();
        for (k, d) in self.run.state.decisions.iter().enumerate() {
            if d.in_effect.is_empty()
                || Some(&d.in_effect) == next.as_ref()
                || d.outcomes.iter().any(|x| x.season == season)
            {
                continue;
            }
            for p in &d.predictions {
                let Some(i) = p.seasons.iter().position(|s| s == season) else {
                    continue;
                };
                let Some(actual) = self.trial_target(game, &p.target, p.index) else {
                    continue;
                };
                found.push((
                    k,
                    Outcome {
                        label: p.label.clone(),
                        unit: p.unit.clone(),
                        year,
                        season: season.to_string(),
                        p05: p.p05[i],
                        p50: p.p50[i],
                        p95: p.p95[i],
                        without_p50: p.without_p50[i],
                        actual,
                    },
                ));
            }
        }
        for (k, o) in found {
            self.run.state.decisions[k].outcomes.push(o);
        }
    }

    pub(super) fn action_key(action: &Action) -> String {
        format!("{} {:?}", action.project_id(), action.site_unit())
    }

    pub(super) fn law_key(id: &str) -> String {
        format!("law {id}")
    }

    fn predictions_for(&self, key: &str) -> Vec<Prediction> {
        self.run
            .seen
            .iter()
            .find(|s| s.key == key)
            .map_or(Vec::new(), |s| s.predictions.clone())
    }

    /// The decisions of the turn, from the orders that were accepted (before the projects have
    /// their uid).
    pub(super) fn note_decisions(
        &mut self,
        game: &Game,
        date: Date,
        decisions: &Decisions,
        accepted: &[Action],
        research: &[String],
    ) {
        self.run.pending.clear();
        if self.run.state.phase != Phase::Playing {
            return;
        }
        let base = |kind: &str, id: &str, text: String, cost: f64| DecisionRecord {
            year: date.season_year(),
            season: date.season().code().to_string(),
            kind: kind.into(),
            id: id.into(),
            text,
            cost_meur: cost,
            uid: 0,
            in_effect: String::new(),
            predictions: Vec::new(),
            outcomes: Vec::new(),
        };
        let mut out = Vec::new();
        for (a, order) in accepted.iter().zip(&decisions.builds) {
            let cost = self.cfg.project(&order.project).map_or(0.0, |p| {
                projects::capex_meur(p, order.units, order.length_km)
                    * self.work_price(&p.id).building
            });
            let mut d = base("build", a.project_id(), a.label(), cost);
            d.predictions = self.predictions_for(&Self::action_key(a));
            out.push(d);
        }
        out.extend(self.note_politics(decisions, &base));
        let scratch = self.politics_scratch_of(&decisions.politics);
        let by_motion = |id: &str| upstream_game::politics::by_motion(&self.cfg, &scratch, id);
        for p in &decisions.policies {
            let name = |id: &str| {
                self.cfg
                    .policy(id)
                    .map_or(id.to_string(), |d| d.name.clone())
            };
            match p {
                PolicyAction::Enact { id, level, choice } => {
                    let detail = match choice {
                        Some(c) => c.replace('_', " "),
                        None => self
                            .policy_level_text(id, *level)
                            .unwrap_or_else(|| format!("{level}")),
                    };
                    let kind = if by_motion(id) { "motion" } else { "law" };
                    let mut d = base(kind, id, format!("{}: {detail}", name(id)), 0.0);
                    d.predictions = self.predictions_for(&Self::law_key(id));
                    out.push(d);
                }
                PolicyAction::Repeal { id } => {
                    out.push(if by_motion(id) {
                        base("motion", id, format!("{}: repeal", name(id)), 0.0)
                    } else {
                        base("repeal", id, format!("{} repealed", name(id)), 0.0)
                    });
                }
                PolicyAction::SetEnforcement { .. } => {}
            }
        }
        for id in research {
            let name = game
                .knowledge
                .tree
                .node(id)
                .map_or(id.clone(), |n| n.name.clone());
            let cost = self.research_cost_meur(game, id).unwrap_or_default();
            out.push(base("research", id, format!("Research: {name}"), cost));
        }
        out.extend(self.note_other_decisions(decisions, &base));
        self.run.pending = out;
        self.run.seen.clear();
    }

    /// Closes the season in the record: uids of the new projects, effects that began, the
    /// comparison with the predictions, the log and the sample with the end rules.
    pub(super) fn record_season(
        &mut self,
        game: &Game,
        date: Date,
        turn: &mut TurnResult,
        summary: &SeasonSummary,
        new_uids: &[u32],
    ) {
        self.apply_free_levers();
        turn.state.debt_meur = self.state.debt_meur;
        turn.state.political_capital = self.state.political_capital;
        if self.run.state.phase != Phase::Playing {
            return;
        }
        let (year, season) = (date.season_year(), date.season().code());
        // Outcomes of decisions that were in effect during this season.
        if let Some(truth) = game.last_truth() {
            for d in &mut self.run.state.decisions {
                if d.in_effect.is_empty() || !d.outcomes.is_empty() {
                    continue;
                }
                for p in &d.predictions {
                    let Some(i) = p.seasons.iter().position(|s| s == season) else {
                        continue;
                    };
                    let Some(v) = target_of(&p.target, p.index).and_then(|t| t.value(truth)) else {
                        continue;
                    };
                    d.outcomes.push(Outcome {
                        label: p.label.clone(),
                        unit: p.unit.clone(),
                        year,
                        season: season.to_string(),
                        p05: p.p05[i],
                        p50: p.p50[i],
                        p95: p.p95[i],
                        without_p50: p.without_p50[i],
                        actual: v * p.factor,
                    });
                }
            }
        }
        let mut pending = std::mem::take(&mut self.run.pending);
        for (d, uid) in pending
            .iter_mut()
            .filter(|d| d.kind == "build")
            .zip(new_uids)
        {
            d.uid = *uid;
        }
        // What became of the motions: an adopted one is followed like a law of the player.
        for d in pending.iter_mut().filter(|d| d.kind == "motion") {
            let vote = turn.events.iter().find_map(|e| match e {
                Event::Motion {
                    id,
                    adopted,
                    repeal,
                    ..
                } if *id == d.id => Some((*adopted, *repeal)),
                _ => None,
            });
            match vote {
                Some((true, repeal)) => {
                    d.kind = if repeal { "repeal" } else { "law" }.into();
                    d.text = format!("Motion adopted as a compromise, {}", d.text);
                    if repeal {
                        d.text = d.text.replace(" as a compromise", "");
                    }
                }
                Some((false, _)) => d.text = format!("Motion voted down, {}", d.text),
                None => d.text = format!("Motion not tabled, {}", d.text),
            }
        }
        Self::settle_treaties(&mut pending, turn);
        self.run.state.decisions.append(&mut pending);
        let next = date.next_season_start();
        let from = format!("{} {}", next.season().code(), next.season_year());
        for d in &mut self.run.state.decisions {
            if !d.in_effect.is_empty() {
                continue;
            }
            let acts = match d.kind.as_str() {
                "build" => self
                    .state
                    .projects
                    .iter()
                    .any(|p| p.uid == d.uid && p.phase == ProjectPhase::Operating),
                "law" => self
                    .state
                    .policy(&d.id)
                    .zip(self.cfg.policy(&d.id))
                    .is_some_and(|(p, def)| p.pending.is_none() && p.in_force(def)),
                "repeal" => true,
                "motion" | "refused" => false,
                "treaty" | "payment" | "complaint" | "sanction" | "withdrawal" | "enforcement"
                | "removal" | "pledge" | "maintenance" | "politics" => true,
                _ => game.knowledge.owns(&d.id),
            };
            if acts {
                d.in_effect.clone_from(&from);
            }
        }
        for e in &turn.events {
            let weight = match e {
                Event::Flood { damage_meur, .. } => *damage_meur,
                Event::EpidemicStart {
                    deaths_per_100k, ..
                }
                | Event::EpidemicEnd {
                    deaths_per_100k, ..
                }
                | Event::Outbreak { deaths_per_100k } => *deaths_per_100k,
                Event::WorldEvent { id } => {
                    let Some(w) = self.cfg.world_events.get(id) else {
                        continue;
                    };
                    self.run.state.log.push(LogEntry {
                        year,
                        season: season.into(),
                        kind: "world".into(),
                        text: w.headline.clone(),
                        weight: f64::from(w.weight),
                    });
                    continue;
                }
                Event::DayZeroCountdown { .. }
                | Event::DayZero
                | Event::Election { .. }
                | Event::Motion { .. }
                | Event::GameLost { .. }
                | Event::ConstructionStalled
                | Event::Unrest
                | Event::SanctionByNeighbour { .. } => 0.0,
                e if politics::is_event(e) => 0.0,
                _ => continue,
            };
            if diplomacy::already_told(e, self.last.as_ref().map(|o| &o.turn)) {
                continue;
            }
            if let Some(m) = self.event_message(e) {
                self.run.state.log.push(LogEntry {
                    year,
                    season: season.into(),
                    kind: m.kind,
                    text: m.text,
                    weight,
                });
            }
        }
        let glacier_km2 = self.glacier_km2(game);
        // During the season, that is before the election at its end.
        let in_opposition = turn
            .events
            .iter()
            .find_map(|e| match e {
                Event::Election {
                    from_opposition, ..
                } => Some(*from_opposition),
                _ => None,
            })
            .unwrap_or_else(|| turn.state.in_opposition());
        let in_opposition = if turn.state.elections.is_some() {
            // With real parties what counts is who ran the water administration.
            !upstream_game::politics::office::administered(
                &turn.state,
                turn.state.season.saturating_sub(1),
            )
        } else {
            in_opposition
        };
        let cfg = &self.cfg;
        let Run {
            tables,
            package,
            state,
            ..
        } = &mut self.run;
        state.record(
            tables,
            package,
            turn,
            &SeasonFacts {
                year,
                season,
                next_year: next.season_year(),
                summary,
                glacier_km2,
                in_opposition,
                cause_label: &|c| crate::actions_api::cause_text(c, cfg),
            },
        );
        self.state.status = turn.state.status;
    }

    /// Glacier area of the player's units, km2.
    fn glacier_km2(&self, game: &Game) -> f64 {
        game.basin().glaciers.as_ref().map_or(0.0, |layer| {
            layer
                .glaciers
                .iter()
                .enumerate()
                .filter(|(u, _)| self.owners.is_own(*u))
                .filter_map(|(_, g)| g.as_ref().map(upstream_sim::glacier::Glacier::area_km2))
                .sum()
        })
    }
}

fn target_of(name: &str, i: usize) -> Option<Target> {
    Some(match name {
        "discharge" => Target::Discharge(i),
        "peak" => Target::PeakDischarge(i),
        "low" => Target::LowDischarge(i),
        "storage" => Target::WaterbodyStorage(i),
        "head" => Target::GroundwaterHead(i),
        "shortage" => Target::Shortage,
        _ => return None,
    })
}

/// Name and index of a target for the record of a prediction.
pub(super) fn target_name(t: &Target) -> (&'static str, usize) {
    match *t {
        Target::Discharge(i) => ("discharge", i),
        Target::PeakDischarge(i) => ("peak", i),
        Target::LowDischarge(i) => ("low", i),
        Target::WaterbodyStorage(i) => ("storage", i),
        Target::GroundwaterHead(i) => ("head", i),
        Target::Shortage => ("shortage", 0),
        Target::BasinStorage => ("basin", 0),
    }
}
