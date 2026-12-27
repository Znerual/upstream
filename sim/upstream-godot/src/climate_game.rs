//! Climate in the game: the world emissions ledger, the climate engine (FaIR) advanced once per
//! game year, the warming it gives the weather, and the countries that react to summits.
//! Design and numbers: `docs/modules/climate-game.md`; library parts: `docs/modules/climate-layer.md`.
//!
//! # What the player changes
//!
//! World emissions of a gas in year `y` are `B(y) (1 + sum_s share_s weight_s (index_s(y) - 1))`
//! (`upstream_sim::world_emissions::EmissionsLedger`), with `B` the scenario baseline and one
//! source per emitter:
//!
//! - the player's country: share from the region (`[emissions] player_share`), **game weight**
//!   from `regions/common/climate_game.toml` (default 25) and index = the emissions multiplier of
//!   the energy system (`upstream_game::energy`: the power-sector change of the mix and the carbon
//!   price on the rest of the economy, `SimInputs::energy_emissions`, 1 = business as usual);
//! - the AI countries ("neighbours", "major economies", "rest of the world"): index glides towards
//!   `1 - target cut`; the target cut moves at the summits with the player's pledge and reputation
//!   (see [`ClimateGame::after_turn`]).
//!
//! Why a game weight: Austria emits about 0.13 % of the world's greenhouse gases; at the real weight
//! 1 even a complete phase-out changes the 2100 temperature by about 0.003 K, so no decision of the
//! player could ever be seen. Weight 25 makes the country stand for a leading bloc of about 3 % of
//! the world that follows its lead; the interface states the weight and shows the temperature effect
//! of the player's own emissions at real size next to the effect with the weight (the third engine
//! `real` below).
//!
//! # Clock
//!
//! The engine advances once per game year, at the first season of the year ([`ClimateGame::ensure_year`]),
//! with the indices in force at that moment: a policy changes the emissions from the next year on
//! (design 5.1, a shown season is never recomputed). Years before the campaign are the scenario
//! baseline. FaIR state of year `y` is the state at its end; the weather of year `y` uses it as the
//! climate of `y`, a lead of at most a year over the strict reading, documented in the module docs.
//!
//! # Warming of the weather
//!
//! `GlobalWarming` (observed record, FaIR after it, `HistoricalBasis::Observed`): `T_game(y)` and
//! `T_hist(y)` coincide for every year up to the last observed one, so the record replays unchanged
//! (`warming of zero leaves the record unchanged`). The FaIR part after the last observed year `a`
//! is `O(a) + F(y) - F_base(a)` with `F_base` the run without any deviation from the baseline (the
//! engine `base` below): everything the player and the AI countries changed before `a` therefore shows
//! in the later temperature, instead of cancelling in the difference `F(y) - F(a)`.
//! Generated days carry `T_game(y) - T_hist(reference year of the generator)`; historical days of the
//! preview ensembles carry `T_game(game year) - T_hist(weather year)` ([`ClimateGame::preview_history`]).

use std::{cell::RefCell, collections::BTreeMap, fs, path::Path, sync::Arc};

use serde::Deserialize;
use upstream_game::turn::Event;
use upstream_sim::{
    climate_delta::{GlobalWarming, HistoricalBasis, PatternTable, UnitPerturbation},
    fair::Params,
    fair_fit::Response,
    world_emissions::{ClimateEngine, EmissionsLedger, ScenarioTable, params_with_ecs},
};

use crate::{
    calendar::Date,
    climate_export::{parse_heavy_share, parse_land_params},
    package::{Package, VARIABLES},
    preview_weather::{DayChange, PreviewWeather, PreviewYears},
    time::{self, Continuation, HORIZON_YEAR},
};

pub mod amoc;

/// Directory of the climate files in the package.
pub const DIR: &str = "climate";
/// Trained weather generator in the package's climate directory (compact binary form).
pub const WEATHER_FILE: &str = "weather_generator.bin";
/// Change factors that carry a generator trained on a coarser network of the same domain to the
/// package's units (`upstream_sim::weather::downscale`); packages whose own units were fitted have none.
pub const WEATHER_DOWNSCALE_FILE: &str = "weather_downscale.csv";
/// The text form that packages exported before [`WEATHER_FILE`] carry.
pub const WEATHER_TEXT_FILE: &str = "weather_params.txt";

/// Environment variable that overrides the game weight of the player's emissions.
pub const WEIGHT_ENV: &str = "UPSTREAM_CLIMATE_WEIGHT";

/// Environment variable that overrides the baseline scenario (`[scenario] baseline`).
pub const BASELINE_ENV: &str = "UPSTREAM_BASELINE";

/// File name of a baseline scenario in the package's `climate/` directory.
pub fn scenario_file(id: &str) -> String {
    format!("scenario_{id}.csv")
}

/// Years of the synthetic weather of a generator-based preview.
const PREVIEW_YEARS: usize = 16;

// ----- configuration and data ------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize)]
pub struct PlayerConfig {
    pub game_weight: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EngineConfig {
    pub ecs_low: f64,
    pub ecs_high: f64,
    pub horizon_year: i32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SummitConfig {
    pub slip: f64,
    pub credibility_loss: f64,
    pub glide: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AiConfig {
    pub id: String,
    pub name: String,
    /// Share of the world's emissions set by hand; a package exported with group members has the
    /// derived share in `[region] ai_shares` instead, which takes precedence.
    #[serde(default)]
    pub share: Option<f64>,
    pub follow: f64,
    pub max_cut: f64,
}

/// The world baseline scenarios the package carries and the one the game runs on.
#[derive(Clone, Debug, Deserialize)]
pub struct ScenarioConfig {
    /// Default baseline (an entry of `available`), for example `ssp245`.
    pub baseline: String,
    /// Scenario ids; each is a table `world_<id>.csv` built by `upstream-cli climate emissions`.
    pub available: Vec<String>,
    /// Global warming potentials (100 years) that turn CH4 and N2O into CO2 equivalents, to carry
    /// the country's emissions beyond its last year of data with the world path.
    pub gwp_ch4: f64,
    pub gwp_n2o: f64,
}

/// Fitted FaIR response (`[climate_response]`, see `upstream_sim::fair_fit`).
#[derive(Clone, Debug, Deserialize)]
pub struct ResponseConfig {
    pub ecs_k: f64,
    pub heat_exchange_scale: f64,
    pub aerosol_scale: f64,
    pub co2_uptake_scale: f64,
}

impl ResponseConfig {
    pub fn response(&self) -> Response {
        Response {
            ecs_k: self.ecs_k,
            heat_exchange_scale: self.heat_exchange_scale,
            aerosol_scale: self.aerosol_scale,
            co2_uptake_scale: self.co2_uptake_scale,
        }
    }
}

/// Region values the package export adds to the common table.
#[derive(Clone, Debug, Deserialize)]
pub struct RegionConfig {
    /// Share of the world's emissions of the playable country.
    pub player_share: f64,
    /// Share of the world's emissions of every AI group by id, derived by `export_climate` from the
    /// group members (`climate_export::ai_shares`).
    #[serde(default)]
    pub ai_shares: std::collections::BTreeMap<String, f64>,
}

/// `climate/config.toml` of the package: `regions/common/climate_game.toml` plus `[region]`.
#[derive(Clone, Debug, Deserialize)]
pub struct ClimateConfig {
    pub player: PlayerConfig,
    pub engine: EngineConfig,
    pub summit: SummitConfig,
    pub scenario: ScenarioConfig,
    pub climate_response: ResponseConfig,
    pub ai: Vec<AiConfig>,
    pub region: RegionConfig,
}

/// Piecewise linear series of `(year, value)` anchors, held outside the range.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Anchors(Vec<(i32, f64)>);

impl Anchors {
    /// CSV with a header and the columns `year` and one value column; `#` lines are comments.
    pub fn parse(text: &str) -> Result<Self, String> {
        let map = GlobalWarming::parse_observed(text)?;
        if map.is_empty() {
            return Err("empty series".into());
        }
        Ok(Self(map.into_iter().collect()))
    }

    /// Anchors from `(year, value)` points in increasing year order.
    pub fn from_points(points: Vec<(i32, f64)>) -> Result<Self, String> {
        if points.is_empty() || points.windows(2).any(|w| w[0].0 >= w[1].0) {
            return Err("anchors need increasing years".into());
        }
        Ok(Self(points))
    }

    pub fn at(&self, year: f64) -> f64 {
        let a = &self.0;
        if year <= f64::from(a[0].0) {
            return a[0].1;
        }
        for w in a.windows(2) {
            let (y0, y1) = (f64::from(w[0].0), f64::from(w[1].0));
            if year <= y1 {
                return w[0].1 + (year - y0) / (y1 - y0) * (w[1].1 - w[0].1);
            }
        }
        a[a.len() - 1].1
    }

    pub fn last_year(&self) -> i32 {
        self.0[self.0.len() - 1].0
    }
}

/// The climate files of a package directory, read but not yet interpreted.
pub struct ClimateData {
    pub config: ClimateConfig,
    /// The selected baseline table (`scenario_<baseline>.csv`).
    pub scenario: String,
    pub observed_temperature: String,
    pub observed_co2: String,
    pub patterns: String,
    /// `heavy_share.csv` and `land_params.csv` (see [`crate::climate_export`]); a package exported
    /// before they existed has neither, and its weather is perturbed without the closure of the
    /// precipitation and the conservation across the gauge corrections.
    pub heavy_share: Option<String>,
    pub land_params: Option<String>,
    /// Emissions of the player's country up to its last year of data (`year,mt_co2e`); the
    /// business-as-usual path beyond it follows the baseline (see [`extend_with_world`]).
    pub player_emissions: String,
    /// Trained weather generator, [`WEATHER_FILE`] (compact binary) or, in packages exported
    /// before it, [`WEATHER_TEXT_FILE`]; without it the game ends with the record.
    pub weather_params: Option<Vec<u8>>,
    /// [`WEATHER_DOWNSCALE_FILE`] when the generator belongs to a coarser network.
    pub weather_downscale: Option<String>,
}

impl ClimateData {
    /// Reads `dir/climate/`; `Ok(None)` if the package has no climate directory.
    pub fn read(package_dir: &Path) -> Result<Option<Self>, String> {
        Self::read_path(package_dir, None)
    }

    /// [`ClimateData::read`] with the emissions path `path` (an id of `available`).
    pub fn read_path(package_dir: &Path, path: Option<&str>) -> Result<Option<Self>, String> {
        let dir = package_dir.join(DIR);
        if !dir.is_dir() {
            return Ok(None);
        }
        let text = |name: &str| {
            fs::read_to_string(dir.join(name))
                .map_err(|e| format!("cannot read {}: {e}", dir.join(name).display()))
        };
        let config: ClimateConfig = toml::from_str(&text("config.toml")?)
            .map_err(|e| format!("climate/config.toml: {e}"))?;
        let baseline = path
            .map(str::to_string)
            .or_else(|| std::env::var(BASELINE_ENV).ok())
            .unwrap_or_else(|| config.scenario.baseline.clone());
        if !config.scenario.available.contains(&baseline) {
            return Err(format!(
                "baseline {baseline:?} is not one of {:?}",
                config.scenario.available
            ));
        }
        Ok(Some(Self {
            scenario: text(&scenario_file(&baseline))?,
            config,
            observed_temperature: text("gmt_observed.csv")?,
            observed_co2: text("co2_observed.csv")?,
            patterns: text("patterns.csv")?,
            heavy_share: fs::read_to_string(dir.join("heavy_share.csv")).ok(),
            land_params: fs::read_to_string(dir.join("land_params.csv")).ok(),
            player_emissions: text("player_emissions.csv")?,
            weather_params: fs::read(dir.join(WEATHER_FILE))
                .or_else(|_| fs::read(dir.join(WEATHER_TEXT_FILE)))
                .ok(),
            weather_downscale: fs::read_to_string(dir.join(WEATHER_DOWNSCALE_FILE)).ok(),
        }))
    }
}

// ----- state ---------------------------------------------------------------------------------

/// Carries the country's history beyond its last year of data: the country keeps its share of the
/// world's greenhouse-gas path, `bau(y) = history(last) * W(y) / W(last)` with `W` the baseline's
/// emissions in CO2 equivalents (`CO2 + gwp_ch4 CH4 + gwp_n2o N2O`). The share is held at its last
/// value; changing it needs an official projection of the country, which a region may supply by
/// ending its history file later.
pub fn extend_with_world(
    history: &Anchors,
    baseline: &ScenarioTable,
    gwp: (f64, f64),
    horizon: i32,
) -> Result<Anchors, String> {
    let world_mt = |y: i32| -> Result<f64, String> {
        let e = baseline
            .get(y)
            .ok_or_else(|| format!("the baseline has no emissions for {y}"))?;
        Ok(e.co2_gtco2 * 1000.0 + e.ch4_mt * gwp.0 + e.n2o_mt * gwp.1)
    };
    let last = history.last_year();
    let mut points = history.0.clone();
    if horizon > last {
        let (w_last, own_last) = (world_mt(last)?, history.at(f64::from(last)));
        if w_last <= 0.0 {
            return Err("the baseline's world emissions are not positive".into());
        }
        for y in (last + 1)..=horizon {
            points.push((y, own_last * world_mt(y)? / w_last));
        }
    }
    Anchors::from_points(points)
}

/// An AI emitter group.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct AiState {
    pub id: String,
    pub name: String,
    pub follow: f64,
    pub max_cut: f64,
    /// Cut against the baseline path the group is moving to (0 to `max_cut`).
    pub target_cut: f64,
    /// Emissions index against the baseline now (1 = baseline).
    pub index: f64,
    handle: usize,
}

/// What the engine said about one game year.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct YearRecord {
    pub year: i32,
    /// Global mean temperature of the game against 1850-1900, K (record: observed).
    pub temperature_k: f64,
    /// Atmospheric CO2, ppm (record: observed).
    pub co2_ppm: f64,
    /// Total effective radiative forcing of the engine, W m-2.
    pub erf_wm2: f64,
    /// World CO2 emissions of the year with all deviations and of the baseline, GtCO2.
    pub world_co2_gt: f64,
    pub baseline_co2_gt: f64,
    /// Emissions of the player's country, MtCO2e, and its business-as-usual path.
    pub player_mt: f64,
    pub player_bau_mt: f64,
    /// Emissions multiplier of the player's law that year.
    pub multiplier: f64,
    /// Change of the country's emissions by the player's land use that year (peat soils rewetted
    /// or drained, `actions::land_levers`), MtCO2e; included in `player_mt`.
    pub land_mt: f64,
    /// Index of every AI group that year.
    pub ai_index: Vec<f64>,
    /// Temperature effect of all deviations from the baseline so far (player and AI), K.
    pub effect_k: f64,
    /// Temperature effect of the player's emissions alone at real size (game weight 1), K.
    pub real_effect_k: f64,
}

/// A summit and how it went.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SummitRecord {
    pub year: i32,
    /// Cut pledged by the player, `None` if the player stayed away (free rider).
    pub pledge: Option<f64>,
    pub reputation: f64,
    /// Target cut of every AI group after the summit.
    pub ai_targets: Vec<f64>,
    /// Filled when the pledge is evaluated at the next summit: share of the pledged cut achieved.
    pub achieved: Option<f64>,
    /// Change of the standing when the pledge was evaluated.
    #[serde(default)]
    pub standing_change: Option<f64>,
}

/// A point of the temperature plume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlumePoint {
    pub year: i32,
    pub low: f64,
    pub central: f64,
    pub high: f64,
}

/// Climate state of a game.
pub struct ClimateGame {
    cfg: ClimateConfig,
    weight: f64,
    start_year: i32,
    record_end: Date,
    bau: Anchors,
    observed: BTreeMap<i32, f64>,
    co2_observed: Anchors,
    warming: GlobalWarming,
    params: Params,
    /// Engine with the player's and the AI countries' emissions.
    engine: ClimateEngine,
    /// The same without any deviation from the baseline.
    base: ClimateEngine,
    /// Only the player at game weight 1: the realistic effect.
    real: ClimateEngine,
    player: usize,
    real_player: usize,
    ai: Vec<AiState>,
    /// Perturbation of every unit: its pattern (the default pattern of the table where the table has
    /// no unit row; closed on the record) and the gauge correction factors of the land column.
    perturbation: Vec<UnitPerturbation>,
    corrected: bool,
    multiplier: f64,
    /// Change of the country's emissions by the player's land use, MtCO2e a year.
    land_mt: f64,
    records: Vec<YearRecord>,
    summit_open: bool,
    pledge_plan: Option<f64>,
    summits: Vec<SummitRecord>,
    /// The weather generator of the package; without it the campaign ends with the record.
    weather: Option<Continuation>,
    history_cache: RefCell<Option<(HistoryKey, Arc<PreviewYears>)>>,
    /// Last game year that can be played ([`HORIZON_YEAR`], later in the free play).
    last_playable: i32,
    /// Sandbox lever: warming added to the weather of every season from now on, K, and the
    /// offsets already in the record days of the package (first index, end index, K).
    warming_offset_k: f64,
    applied_offsets: Vec<(usize, usize, f64)>,
    /// Sandbox lever: a collapse of the Atlantic circulation, with its tables (`amoc.rs`).
    amoc_model: Option<amoc::AmocModel>,
    amoc: amoc::AmocState,
    /// The copy of a trial run (`game/fork.rs`): its days are already those of the climate it runs in, and come from the
    /// record this many years later (or earlier, negative).
    lent_years: Option<i32>,
}

/// What the preview weather was formed for: the game year and the package index of the next day
/// (a new season drops the days the last one had formed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HistoryKey {
    year: i32,
    index: usize,
}

impl ClimateGame {
    /// Loads the climate files of a package directory for a campaign of `units` units that starts in
    /// `start_year` on a record that ends on `record_end`; `Ok(None)` if the package has none.
    pub fn load(
        package_dir: &Path,
        units: usize,
        start_year: i32,
        record_end: Date,
    ) -> Result<Option<Self>, String> {
        match ClimateData::read(package_dir)? {
            Some(data) => Self::new(data, units, start_year, record_end).map(Some),
            None => Ok(None),
        }
    }

    pub fn new(
        data: ClimateData,
        units: usize,
        start_year: i32,
        record_end: Date,
    ) -> Result<Self, String> {
        let cfg = data.config;
        let weight = std::env::var(WEIGHT_ENV)
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|w| *w >= 0.0)
            .unwrap_or(cfg.player.game_weight);
        let response = cfg.climate_response.response();
        let scenario = response.table(&ScenarioTable::parse(&data.scenario)?);
        if scenario.last_year() < cfg.engine.horizon_year.min(HORIZON_YEAR) {
            return Err("the scenario ends before the horizon".into());
        }
        let bau = extend_with_world(
            &Anchors::parse(&data.player_emissions)?,
            &scenario,
            (cfg.scenario.gwp_ch4, cfg.scenario.gwp_n2o),
            cfg.engine.horizon_year.max(HORIZON_YEAR),
        )?;
        let params = response.params(&Params::default());
        let observed = GlobalWarming::parse_observed(&data.observed_temperature)?;
        let warming = GlobalWarming::new(observed.clone(), 20, HistoricalBasis::Observed);

        let mut ledger = EmissionsLedger::new(scenario.clone());
        let player = ledger.add_source("player", cfg.region.player_share, weight);
        let mut ai = Vec::new();
        for a in &cfg.ai {
            let share = cfg
                .region
                .ai_shares
                .get(&a.id)
                .copied()
                .or(a.share)
                .ok_or_else(|| format!("AI group {} has no share (rerun export_climate)", a.id))?;
            let handle = ledger.add_source(&a.id, share, 1.0);
            ai.push(AiState {
                id: a.id.clone(),
                name: a.name.clone(),
                follow: a.follow,
                max_cut: a.max_cut,
                target_cut: 0.0,
                index: 1.0,
                handle,
            });
        }
        let engine = ClimateEngine::new(params.clone(), ledger, start_year)?;
        let base = ClimateEngine::new(
            params.clone(),
            EmissionsLedger::new(scenario.clone()),
            start_year,
        )?;
        let mut real_ledger = EmissionsLedger::new(scenario);
        let real_player = real_ledger.add_source("player", cfg.region.player_share, 1.0);
        let real = ClimateEngine::new(params.clone(), real_ledger, start_year)?;

        let weather = data
            .weather_params
            .as_deref()
            .map(|w| Continuation::with_downscale(w, data.weather_downscale.as_deref()))
            .transpose()?;
        if let Some(w) = &weather
            && w.units() != units
        {
            return Err(format!(
                "weather generator has {} units, the package {units}",
                w.units()
            ));
        }
        let table = PatternTable::parse(&data.patterns)?;
        let patterns = (0..units)
            .map(|u| {
                table
                    .pattern(&u.to_string(), false)
                    .ok_or_else(|| "patterns.csv has no default row".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let (shares, land) = match (&data.heavy_share, &data.land_params) {
            (Some(h), Some(l)) => (
                Some(parse_heavy_share(h, units)?),
                Some(parse_land_params(l, units)?),
            ),
            (None, None) => {
                eprintln!(
                    "climate: the package has no heavy_share.csv and land_params.csv (export_climate \
                     is outdated): weather is perturbed without the precipitation closure and the \
                     conservation across the gauge corrections"
                );
                (None, None)
            }
            _ => {
                return Err(
                    "climate files: heavy_share.csv and land_params.csv go together".into(),
                );
            }
        };
        let corrected = shares.is_some();
        let perturbation = patterns
            .iter()
            .enumerate()
            .map(|(u, p)| {
                UnitPerturbation::new(
                    p,
                    shares.as_ref().map(|s| &s[u]),
                    land.as_ref().map(|l| l[u]),
                )
            })
            .collect();
        Ok(Self {
            weight,
            start_year,
            record_end,
            bau,
            observed,
            co2_observed: Anchors::parse(&data.observed_co2)?,
            warming,
            params,
            engine,
            base,
            real,
            player,
            real_player,
            ai,
            perturbation,
            corrected,
            multiplier: 1.0,
            land_mt: 0.0,
            records: Vec::new(),
            summit_open: false,
            pledge_plan: None,
            summits: Vec::new(),
            weather,
            history_cache: RefCell::new(None),
            last_playable: HORIZON_YEAR,
            warming_offset_k: 0.0,
            applied_offsets: Vec::new(),
            amoc_model: None,
            amoc: amoc::AmocState::default(),
            lent_years: None,
            cfg,
        })
    }

    // ----- simple accessors ------------------------------------------------------------------

    pub fn config(&self) -> &ClimateConfig {
        &self.cfg
    }
    /// Game weight of the player's emissions.
    pub fn weight(&self) -> f64 {
        self.weight
    }
    /// Share of the world's emissions of the player's country.
    pub fn player_share(&self) -> f64 {
        self.cfg.region.player_share
    }
    pub fn start_year(&self) -> i32 {
        self.start_year
    }
    /// Last day of the record.
    pub fn record_end(&self) -> Date {
        self.record_end
    }
    pub fn records(&self) -> &[YearRecord] {
        &self.records
    }
    pub fn ai(&self) -> &[AiState] {
        &self.ai
    }
    pub fn summits(&self) -> &[SummitRecord] {
        &self.summits
    }
    pub fn summit_open(&self) -> bool {
        self.summit_open
    }
    pub fn plan(&self) -> Option<f64> {
        self.pledge_plan
    }
    /// The emissions multiplier of the player's law in force.
    pub fn multiplier(&self) -> f64 {
        self.multiplier
    }
    /// The engine's configuration for the plume.
    pub fn horizon_year(&self) -> i32 {
        self.cfg.engine.horizon_year.min(HORIZON_YEAR)
    }
    /// Last year the engine has run.
    pub fn last_year(&self) -> Option<i32> {
        self.records.last().map(|r| r.year)
    }
    /// The record of `year`, if the engine has run it.
    pub fn record(&self, year: i32) -> Option<&YearRecord> {
        self.records.iter().find(|r| r.year == year)
    }

    /// The global warming series of the game (read only).
    pub fn warming(&self) -> &GlobalWarming {
        &self.warming
    }

    /// Whether the package carries a trained weather generator: without it the campaign ends with
    /// the record.
    pub fn has_generator(&self) -> bool {
        self.weather.is_some()
    }

    /// Whether a season that starts on `date` can be played (generated) after the record.
    pub fn can_run(&self, date: Date) -> bool {
        self.has_generator() && date.season_year() <= self.last_playable
    }

    /// Whether the season that starts on `date` lies beyond the simulated climate.
    pub fn past_horizon(&self, date: Option<Date>) -> bool {
        self.has_generator() && date.is_some_and(|d| d.season_year() > self.last_playable)
    }

    /// Last game year that can be played.
    pub fn last_playable_year(&self) -> i32 {
        self.last_playable
    }

    /// Lets the climate run on to `year` (free play, sandbox): after the last year of the
    /// emission tables the world's emissions stay at their last value.
    pub fn extend_horizon(&mut self, year: i32) {
        self.last_playable = self.last_playable.max(year);
        for engine in [&mut self.engine, &mut self.base, &mut self.real] {
            engine.ledger_mut().hold_baseline_until(year);
        }
    }

    /// Sandbox lever: warming added to the weather from the next season on, K. It acts through
    /// the same patterns per kelvin as the warming of the engine, on record days too; the
    /// engine, the CO2 and the global temperature shown do not change.
    pub fn set_warming_offset(&mut self, k: f64) {
        if k != self.warming_offset_k {
            self.warming_offset_k = k;
            self.history_cache.borrow_mut().take();
        }
    }

    pub fn warming_offset_k(&self) -> f64 {
        self.warming_offset_k
    }

    /// Offset already in the stored weather of day `index`, K.
    fn offset_in(&self, index: usize) -> f64 {
        self.applied_offsets
            .iter()
            .find(|(a, b, _)| (*a..*b).contains(&index))
            .map_or(0.0, |(_, _, k)| *k)
    }

    /// Warms the record days of the coming season (package days `from` to the day before
    /// `end_exclusive`) by the sandbox offset; generated days get it in [`ClimateGame::extend`].
    pub fn warm_record_days(&mut self, package: &mut Package, from: usize, end_exclusive: Date) {
        if self.warming_offset_k == 0.0 || self.lent_years.is_some() {
            return;
        }
        let end = end_exclusive.min(self.record_end.next_day());
        let days = package.dates[from..].iter().take_while(|d| **d < end);
        let to = from + days.count();
        let per_day = package.units() * VARIABLES;
        for d in from..to {
            let month = package.dates[d].month as u8;
            time::warm_values(
                &mut package.forcing[d * per_day..(d + 1) * per_day],
                month,
                &self.perturbation,
                self.warming_offset_k,
            );
        }
        if to > from {
            self.applied_offsets.push((from, to, self.warming_offset_k));
            self.history_cache.borrow_mut().take();
        }
    }

    /// Puts the sandbox offsets and the collapse of the Atlantic circulation back into the record days
    /// of a package read from its files (a loaded save): the same sums as when the seasons were played.
    pub fn restore_offsets(&self, package: &mut Package) {
        self.history_cache.borrow_mut().take();
        let per_day = package.units() * VARIABLES;
        for &(from, to, k) in &self.applied_offsets {
            for d in from..to {
                let month = package.dates[d].month as u8;
                time::warm_values(
                    &mut package.forcing[d * per_day..(d + 1) * per_day],
                    month,
                    &self.perturbation,
                    k,
                );
            }
        }
        self.restore_amoc(package);
    }

    // ----- emissions -------------------------------------------------------------------------

    /// Sets the emissions multiplier of the player's law (from the society crate's sim inputs);
    /// it enters the ledger when the next game year is advanced.
    pub fn set_multiplier(&mut self, multiplier: f64) {
        self.multiplier = multiplier.clamp(0.0, 2.0);
    }

    /// Sets the change of the country's emissions by the player's land use, MtCO2e a year (peat
    /// soils: rewetting lowers, draining raises them); like the multiplier, it enters the ledger
    /// when the next game year is advanced. The business-as-usual path (PRIMAP-hist without land
    /// use) does not hold the peat soils, so only the player's change is added.
    pub fn set_land_change_mt(&mut self, mt: f64) {
        self.land_mt = if mt.is_finite() { mt } else { 0.0 };
    }

    /// Change of the country's emissions by the player's land use in force, MtCO2e a year.
    pub fn land_change_mt(&self) -> f64 {
        self.land_mt
    }

    /// The ledger index of the player's country in `year`: the law's multiplier plus the land
    /// change relative to the business-as-usual path, clamped to 0..2 like the multiplier.
    fn player_index(&self, year: i32) -> f64 {
        let bau = self.bau.at(f64::from(year));
        let land = if bau > 0.0 { self.land_mt / bau } else { 0.0 };
        (self.multiplier + land).clamp(0.0, 2.0)
    }

    /// The country's path without the player's deviation (`bau`) in `year`, MtCO2e: the
    /// PRIMAP-hist record, then the world path at a constant share.
    pub fn bau_mt(&self, year: i32) -> f64 {
        self.bau.at(f64::from(year))
    }

    /// Emissions of the player's country in `year`, MtCO2e.
    pub fn player_emissions_mt(&self, year: i32) -> f64 {
        self.bau.at(f64::from(year)) * self.player_index(year)
    }

    /// Greenhouse-gas emissions index of the player's country against the campaign start (1 = the
    /// start year), the `emissions_index` of the society crate's season summary.
    pub fn emissions_index(&self, year: i32) -> f64 {
        self.bau.at(f64::from(year)) / self.bau.at(f64::from(self.start_year))
            * self.player_index(year)
    }

    // ----- the yearly step ---------------------------------------------------------------------

    /// Advances the climate engine up to and including `year` (once per game year): the AI groups
    /// glide towards their targets, the indices in force enter the ledger, FaIR steps, and the
    /// warming series is refreshed.
    pub fn ensure_year(&mut self, year: i32) -> Result<(), String> {
        while self.engine.next_year() <= year {
            let y = self.engine.next_year();
            if y > self.last_playable {
                return Err(format!("the climate runs to {} only", self.last_playable));
            }
            let glide = self.cfg.summit.glide;
            for a in &mut self.ai {
                a.index += glide * ((1.0 - a.target_cut) - a.index);
            }
            let m = self.player_index(y);
            {
                let ledger = self.engine.ledger_mut();
                ledger.set_index(self.player, y, m);
                for a in &self.ai {
                    ledger.set_index(a.handle, y, a.index);
                }
            }
            self.real.ledger_mut().set_index(self.real_player, y, m);
            let state = self.engine.advance()?;
            self.base.advance()?;
            self.real.advance()?;
            self.refresh_warming();
            let base_state = self.base.state(y).expect("advanced");
            let total = self.engine.ledger().total(y).expect("advanced");
            let baseline = self.base.ledger().total(y).expect("advanced");
            let t = self.engine.temperature_k(y).expect("advanced");
            let t_base = self.base.temperature_k(y).expect("advanced");
            let t_real = self.real.temperature_k(y).expect("advanced");
            let a = self.warming.anchor_year();
            let temperature_k = if y <= a {
                self.observed.get(&y).copied().unwrap_or(t)
            } else {
                self.observed[&a] + t - self.base.temperature_k(a).unwrap_or(t_base)
            };
            let last_obs = self.co2_observed.last_year();
            let co2_ppm = if y <= last_obs {
                self.co2_observed.at(f64::from(y))
            } else {
                let at = self
                    .base
                    .state(last_obs)
                    .map_or(base_state.co2_ppm, |s| s.co2_ppm);
                self.co2_observed.at(f64::from(last_obs)) + state.co2_ppm - at
            };
            self.records.push(YearRecord {
                year: y,
                temperature_k,
                co2_ppm,
                erf_wm2: state.erf_total_wm2,
                world_co2_gt: total.co2_gtco2,
                baseline_co2_gt: baseline.co2_gtco2,
                player_mt: self.player_emissions_mt(y),
                player_bau_mt: self.bau.at(f64::from(y)),
                multiplier: self.multiplier,
                land_mt: self.land_mt,
                ai_index: self.ai.iter().map(|a| a.index).collect(),
                effect_k: t - t_base,
                real_effect_k: t_real - t_base,
            });
        }
        Ok(())
    }

    /// Hands the engine temperatures to the warming series; the anchor year takes the value of the
    /// run without deviations (module documentation).
    fn refresh_warming(&mut self) {
        self.engine.fill(&mut self.warming);
        let a = self.warming.anchor_year();
        if let Some(t) = self.base.temperature_k(a) {
            self.warming.set_fair(a, t);
        }
    }

    // ----- warming of the weather -----------------------------------------------------------

    /// Warming of generated weather of `year` against the climate the generator describes, K.
    pub fn warming_of_generated(&self, year: i32) -> Result<f64, String> {
        let reference = self
            .weather
            .as_ref()
            .map_or(self.record_end.year, Continuation::reference_year);
        self.warming
            .warming_for_day(reference, year)
            .ok_or_else(|| format!("no global temperature for {year}"))
    }

    /// Warming of a day of record year `weather_year` read in game year `game_year`
    /// (`T_game(game_year) - T_hist(weather_year)`), K. Zero for every record year in its own year.
    pub fn warming_of_record_day(&self, weather_year: i32, game_year: i32) -> Option<f64> {
        self.warming.warming_for_day(weather_year, game_year)
    }

    /// Whether the weather is perturbed by the full corrected chain (closure of the precipitation on
    /// the record and conservation across the gauge corrections); false for a package exported before
    /// `heavy_share.csv` and `land_params.csv` existed.
    pub fn corrected_chain(&self) -> bool {
        self.corrected
    }

    /// Perturbation (pattern and gauge factors) of every unit.
    pub fn perturbation(&self) -> &[UnitPerturbation] {
        &self.perturbation
    }

    /// CO2 of a year for the stomatal effect on the reference evapotranspiration, ppm: the observed
    /// concentration in record years, the climate engine's (FaIR) afterwards. `None` before the
    /// engine has run `year`.
    pub fn co2_ppm(&self, year: i32) -> Option<f64> {
        self.record(year).map(|r| r.co2_ppm)
    }

    /// The series `(year, ppm)` of every year the engine has run.
    pub fn co2_series(&self) -> Vec<(i32, f64)> {
        self.records.iter().map(|r| (r.year, r.co2_ppm)).collect()
    }

    /// CO2 under which the weather of calendar year `weather_year` was observed, ppm: the observed
    /// concentration of a record year; for a year after the record (generated weather, which
    /// reproduces the climate of the generator's reference year) that of the reference year.
    pub fn weather_co2_ppm(&self, weather_year: i32) -> f64 {
        let year = if weather_year > self.record_end.year {
            self.weather
                .as_ref()
                .map_or(self.record_end.year, Continuation::reference_year)
        } else {
            weather_year
        };
        self.co2_observed.at(f64::from(year))
    }

    /// Rise of CO2 for weather of `weather_year` in game year `game_year`, ppm: the engine's CO2 of the
    /// game year minus [`ClimateGame::weather_co2_ppm`]; exactly 0 for a record year in its own year.
    /// `None` before the engine has run `game_year`.
    pub fn co2_rise(&self, weather_year: i32, game_year: i32) -> Option<f64> {
        Some(self.co2_ppm(game_year)? - self.weather_co2_ppm(weather_year))
    }

    /// The rise of CO2 `(year, ppm)` of the weather days of every year the engine has run, read in
    /// that year ([`Package::pet_co2_rise`]): zero in the record, the engine's CO2 against the
    /// generator's reference year afterwards.
    pub fn co2_rise_series(&self) -> Vec<(i32, f64)> {
        self.records
            .iter()
            .map(|r| {
                let weather = r.year + self.lent_years.unwrap_or(0);
                (r.year, r.co2_ppm - self.weather_co2_ppm(weather))
            })
            .collect()
    }

    // ----- weather continuation ------------------------------------------------------------------

    /// Appends generated weather to the package until it covers the season that ends before
    /// `end_exclusive` (the engine is advanced for every season's year first).
    pub fn extend(
        &mut self,
        package: &mut Package,
        seed: u64,
        end_exclusive: Date,
    ) -> Result<(), String> {
        loop {
            let last = *package.dates.last().ok_or("no forcing days")?;
            let next = last.next_day();
            if next >= end_exclusive {
                return Ok(());
            }
            let year = next.season_year();
            self.ensure_year(year)?;
            let dt = self.warming_of_generated(year)? + self.warming_offset_k;
            let cont = self
                .weather
                .as_mut()
                .ok_or("the package has no weather generator parameters")?;
            let from = package.dates.len();
            cont.extend_one_season(package, &self.perturbation, dt, seed)?;
            let extra = self.amoc_extra(year, dt);
            self.weaken(package, from, package.dates.len(), extra);
        }
    }

    // ----- weather of the preview ensembles ----------------------------------------------------

    /// History for the preview ensembles of `seasons` seasons from the game's cursor (`index` is the
    /// package index of the next day to simulate). Seasons that stay in the record resample the
    /// record years, warmed to the climate of the current game year (`warmed_day` with
    /// `dT = T_game(year) - T_hist(record year)`); seasons that reach past the record use synthetic
    /// years of the weather generator, warmed like the real continuation. `None` if the package has
    /// no climate (the caller falls back to the plain record years).
    pub fn preview_history<'a>(
        &'a self,
        package: &'a Package,
        index: usize,
        seed: u64,
        seasons: usize,
    ) -> Result<PreviewWeather<'a>, String> {
        let cursor = package
            .dates
            .get(index)
            .copied()
            .unwrap_or_else(|| package.dates.last().copied().expect("not empty").next_day());
        // The engine has run up to the last season played; a season of a new year is previewed with
        // the climate of the last year the engine knows.
        let year = cursor
            .season_year()
            .min(self.last_year().unwrap_or(cursor.season_year()));
        let horizon = {
            let mut d = cursor;
            for _ in 0..seasons {
                d = d.next_season_start();
            }
            d
        };
        let reaches_past_record = horizon > self.record_end.next_day() && self.has_generator();
        let key = HistoryKey { year, index };
        if let Some((k, h)) = self.history_cache.borrow().as_ref()
            && *k == key
        {
            return Ok(h.view(package, &self.perturbation, self.amoc_model.as_ref()));
        }
        // Frees the days of the last season before new ones are formed.
        *self.history_cache.borrow_mut() = None;
        let years = if reaches_past_record {
            let dt = self.warming_of_generated(year)? + self.warming_offset_k;
            let (extra, per_day) = (self.amoc_extra(year, dt), package.units() * VARIABLES);
            // Shared by the threads that form the years: the model's tables only.
            let (amoc, units) = (self.amoc_model.as_ref(), &self.perturbation);
            let generated = self
                .weather
                .as_ref()
                .expect("has generator")
                .preview_years(
                    package,
                    index,
                    &self.perturbation,
                    (
                        dt,
                        self.preview_co2_rise(package, self.record_end.year + 1, year),
                    ),
                    |values, first_day| {
                        if let Some(m) = amoc {
                            m.perturb_days(values, first_day, extra, units, per_day);
                        }
                    },
                    seed,
                    PREVIEW_YEARS,
                )?;
            PreviewYears::Stored(generated)
        } else {
            self.warmed_record_years(package, year)
        };
        let years = Arc::new(years);
        let view = years.view(package, &self.perturbation, self.amoc_model.as_ref());
        *self.history_cache.borrow_mut() = Some((key, years));
        Ok(view)
    }

    // ----- trial runs (`game/fork.rs`) ----------------------------------------------------------

    /// The copy for a trial run. It has no weather generator: its days are given.
    pub(crate) fn fork(&self) -> Self {
        Self {
            cfg: self.cfg.clone(),
            weight: self.weight,
            start_year: self.start_year,
            record_end: self.record_end,
            bau: self.bau.clone(),
            observed: self.observed.clone(),
            co2_observed: self.co2_observed.clone(),
            warming: self.warming.clone(),
            params: self.params.clone(),
            engine: self.engine.clone(),
            base: self.base.clone(),
            real: self.real.clone(),
            player: self.player,
            real_player: self.real_player,
            ai: self.ai.clone(),
            perturbation: self.perturbation.clone(),
            corrected: self.corrected,
            multiplier: self.multiplier,
            land_mt: self.land_mt,
            records: self.records.clone(),
            summit_open: self.summit_open,
            pledge_plan: self.pledge_plan,
            summits: self.summits.clone(),
            weather: None,
            history_cache: RefCell::new(None),
            last_playable: self.last_playable,
            warming_offset_k: self.warming_offset_k,
            applied_offsets: self.applied_offsets.clone(),
            amoc_model: self.amoc_model.clone(),
            amoc: self.amoc.clone(),
            lent_years: None,
        }
    }

    /// Brings the stored weather of record day `d` (its index and date) to the climate of `game_year`, like the previews
    /// ([`ClimateGame::warmed_record_years`]).
    pub(crate) fn borrow_day(&self, values: &mut [f32], (d, date): (usize, Date), game_year: i32) {
        let warming = self
            .warming
            .warming_for_day(date.year, game_year)
            .unwrap_or(0.0)
            + self.warming_offset_k;
        let month = date.month as u8;
        time::warm_values(
            values,
            month,
            &self.perturbation,
            warming - self.offset_in(d),
        );
        if let Some(m) = &self.amoc_model {
            let extra = self.amoc_extra(game_year, warming) - self.amoc_in(d);
            m.perturb_day(values, month, extra, &self.perturbation);
        }
    }

    /// The package of this copy now holds days of the record `years` later than their dates, in the climate of their dates.
    pub(crate) fn lend(&mut self, years: i32) {
        self.lent_years = Some(years);
        self.applied_offsets.clear();
        self.amoc.applied.clear();
    }

    /// The weather of a copy of `other`, itself a copy for a trial run.
    pub(crate) fn lent(&mut self, other: &Self) {
        self.lent_years = other.lent_years;
    }

    /// Drops the kept preview weather, so that the next preview forms it again.
    #[cfg(test)]
    pub(crate) fn forget_preview_weather(&self) {
        self.history_cache.borrow_mut().take();
    }

    /// Rise of CO2 for preview weather of `weather_year` read in game year `game_year`, for the
    /// stomatal effect on the reference evapotranspiration, when the package applies it (see
    /// [`Package::pet_co2_rise`]).
    fn preview_co2_rise(
        &self,
        package: &Package,
        weather_year: i32,
        game_year: i32,
    ) -> Option<f64> {
        package.pet_co2_rise.as_ref()?;
        self.co2_rise(weather_year, game_year)
            .or_else(|| package.pet_co2_rise(game_year))
    }

    /// The record years of the package, warmed to the climate of `game_year`.
    fn warmed_record_years(&self, package: &Package, game_year: i32) -> PreviewYears {
        let record_days = package
            .dates
            .iter()
            .take_while(|d| **d <= self.record_end)
            .count();
        // Warming of a day against its own weather year, the offset included.
        let warming_k = |weather_year| {
            self.warming
                .warming_for_day(weather_year, game_year)
                .unwrap_or(0.0)
                + self.warming_offset_k
        };
        PreviewYears::record(
            package,
            record_days,
            // Days the sandbox already changed in the package get the rest of the change only.
            |d, weather_year| DayChange {
                warming_k: warming_k(weather_year) - self.offset_in(d),
                amoc: self.amoc_extra(game_year, warming_k(weather_year)) - self.amoc_in(d),
            },
            |weather_year| self.preview_co2_rise(package, weather_year, game_year),
        )
    }

    // ----- summits --------------------------------------------------------------------------------

    /// Sets (or clears) the pledge for the open summit; the turn takes it with
    /// [`ClimateGame::take_pledge`].
    pub fn set_pledge(&mut self, cut: Option<f64>) {
        self.pledge_plan = cut.map(|c| c.clamp(0.0, 1.0));
    }

    /// The pledge to hand to the society crate this turn: the planned one while a summit is open.
    /// `None` at an open summit means staying away (free riding in the crate's rules).
    pub fn take_pledge(&mut self) -> Option<f64> {
        let plan = self.pledge_plan.take();
        if self.summit_open { plan } else { None }
    }

    /// Processes the turn the society crate resolved: `pledge` was the decision handed over,
    /// `reputation` is the player's standing afterwards. Returns messages `(kind, text)`.
    ///
    /// At an open summit the AI groups react: each moves its target cut by
    /// `follow * pledge * reputation / 100` (capped at its maximum); a player who stays away lets
    /// every group slip back by `slip * follow`. A pledge that was missed (the crate's
    /// `PledgeEvaluated` with an achieved share below 0.8) cuts every target by
    /// `credibility_loss * (0.8 - ratio) / 0.8` of its value.
    pub fn after_turn(
        &mut self,
        events: &[Event],
        reputation: f64,
        pledge: Option<f64>,
    ) -> Vec<(String, String)> {
        let mut messages = Vec::new();
        let year = self.last_year().unwrap_or(self.start_year);
        if self.summit_open {
            self.summit_open = false;
            let trust = (reputation / 100.0).clamp(0.0, 1.0);
            for a in &mut self.ai {
                match pledge {
                    Some(p) => {
                        a.target_cut = (a.target_cut + a.follow * p * trust).min(a.max_cut);
                    }
                    None => {
                        a.target_cut = (a.target_cut - self.cfg.summit.slip * a.follow).max(0.0);
                    }
                }
            }
            self.summits.push(SummitRecord {
                year,
                pledge,
                reputation,
                ai_targets: self.ai.iter().map(|a| a.target_cut).collect(),
                achieved: None,
                standing_change: None,
            });
            let text = match pledge {
                Some(p) => format!(
                    "You pledged a cut of {:.0} % at the climate summit. Other countries respond: {}.",
                    100.0 * p,
                    self.ai_summary()
                ),
                None => format!(
                    "You stayed away from the climate summit; the other countries slip back: {}.",
                    self.ai_summary()
                ),
            };
            messages.push(("climate".to_string(), text));
        }
        for e in events {
            match e {
                Event::PledgeEvaluated {
                    cut,
                    achieved_ratio,
                    reputation_delta,
                } => {
                    if let Some(s) = self.summits.iter_mut().rev().find(|s| s.pledge.is_some()) {
                        s.achieved = Some(*achieved_ratio);
                        s.standing_change = Some(*reputation_delta);
                    }
                    if *achieved_ratio < 0.8 {
                        let loss = self.cfg.summit.credibility_loss
                            * (0.8 - achieved_ratio.max(0.0))
                            / 0.8;
                        for a in &mut self.ai {
                            a.target_cut *= 1.0 - loss;
                        }
                    }
                    messages.push((
                        "climate".to_string(),
                        format!(
                            "Your last pledge, a cut of {:.0} %, was {:.0} % fulfilled; standing {:+.1}.",
                            100.0 * cut,
                            100.0 * achieved_ratio.max(0.0),
                            reputation_delta
                        ),
                    ));
                }
                Event::Summit { year } => {
                    self.summit_open = true;
                    messages.push((
                        "climate".to_string(),
                        format!(
                            "Climate summit {year}: pledge an emission cut in the climate panel this season, or you count as a free rider."
                        ),
                    ));
                }
                _ => {}
            }
        }
        messages
    }

    /// Change of the country's emissions over the last `years` years of the record as a share of
    /// their level then (negative: a cut): what a pledge of the same effort would deliver. `None`
    /// before the engine has run that long.
    pub fn recent_change(&self, years: i32) -> Option<f64> {
        let now = self.records.last()?;
        let then = self.records.iter().find(|r| r.year == now.year - years)?;
        (then.player_mt > 0.0).then(|| now.player_mt / then.player_mt - 1.0)
    }

    fn ai_summary(&self) -> String {
        self.ai
            .iter()
            .map(|a| {
                format!(
                    "{} target {:.0} %",
                    a.name.to_lowercase(),
                    100.0 * a.target_cut
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    // ----- plume -----------------------------------------------------------------------------------

    /// Global temperature to the horizon if the player's multiplier were `multiplier` from the next
    /// year on and the AI groups kept their current indices, for the central engine and for the low
    /// and high climate sensitivity of the configuration. Values continue the game's series from the
    /// last year the engine has run.
    pub fn plume(&self, multiplier: f64) -> Result<Vec<PlumePoint>, String> {
        let now = self
            .last_year()
            .ok_or("the climate engine has not run yet")?;
        let t_now = self.record(now).expect("exists").temperature_k;
        let horizon = self.horizon_year();
        let mut ledger = self.engine.ledger().clone();
        for y in now + 1..=horizon {
            let bau = self.bau.at(f64::from(y));
            let land = if bau > 0.0 { self.land_mt / bau } else { 0.0 };
            ledger.set_index(self.player, y, (multiplier + land).clamp(0.0, 2.0));
            for a in &self.ai {
                ledger.set_index(a.handle, y, a.index);
            }
        }
        let run = |params: Params| -> Result<Vec<(i32, f64)>, String> {
            let engine = ClimateEngine::new(params, ledger.clone(), now + 1)?;
            let f_now = engine.temperature_k(now).expect("history run");
            Ok(engine
                .preview(&ledger, horizon)?
                .into_iter()
                .map(|(y, t)| (y, t_now + t - f_now))
                .collect())
        };
        let low = run(params_with_ecs(&self.params, self.cfg.engine.ecs_low))?;
        let central = run(self.params.clone())?;
        let high = run(params_with_ecs(&self.params, self.cfg.engine.ecs_high))?;
        Ok(central
            .iter()
            .zip(&low)
            .zip(&high)
            .map(|(((year, c), (_, l)), (_, h))| PlumePoint {
                year: *year,
                low: *l,
                central: *c,
                high: *h,
            })
            .collect())
    }
}

/// Attaches the climate of the package in `package_dir` to the game, if the package has climate
/// files, and runs the engine for the first game year.
pub fn attach(game: &mut crate::game::Game, package_dir: &Path) -> Result<(), String> {
    attach_path(game, package_dir, None)
}

/// [`attach`] on another emissions path of the package (`None`: the package's, or the
/// environment override).
pub fn attach_path(
    game: &mut crate::game::Game,
    package_dir: &Path,
    path: Option<&str>,
) -> Result<(), String> {
    let (units, start, end) = {
        let p = game.package();
        let start = p.campaign_start().ok_or("no forcing days")?;
        (
            p.units(),
            start.season_year(),
            *p.dates.last().expect("not empty"),
        )
    };
    let data = ClimateData::read_path(package_dir, path)?;
    if let Some(mut climate) = data
        .map(|d| ClimateGame::new(d, units, start, end))
        .transpose()?
    {
        climate.ensure_year(start)?;
        game.climate = Some(climate);
    }
    Ok(())
}

/// Last playable year of a save made before the free play existed.
fn horizon() -> i32 {
    HORIZON_YEAR
}

upstream_sim::snapshot! { ClimateGame {
    saved {
        weight: f64,
        bau: Anchors,
        warming: GlobalWarming,
        engine: ClimateEngine,
        base: ClimateEngine,
        real: ClimateEngine,
        player: usize,
        real_player: usize,
        ai: Vec<AiState>,
        corrected: bool,
        multiplier: f64,
        land_mt: f64,
        records: Vec<YearRecord>,
        summit_open: bool,
        pledge_plan: Option<f64>,
        summits: Vec<SummitRecord>,
        #[serde(default = "horizon")] last_playable: i32,
        #[serde(default)] warming_offset_k: f64,
        #[serde(default)] applied_offsets: Vec<(usize, usize, f64)>,
        #[serde(default)] amoc: amoc::AmocState,
    }
    nested { weather: Option<Continuation> }
    fixed { cfg, start_year, record_end, observed, co2_observed, params, perturbation, amoc_model }
    runtime { history_cache, lent_years }
} }

#[cfg(test)]
pub(crate) mod tests;
