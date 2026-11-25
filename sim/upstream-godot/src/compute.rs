//! Where the game computes (`docs/modules/gpu.md`): on a GPU or on the CPU.
//!
//! On the **GPU path** the land phase of every basin day (snow, soil, land-cover tiles, the
//! hourly rain and its infiltration excess) runs on the graphics adapter
//! ([`upstream_gpu::land::GpuLand`] behind [`upstream_sim::land_batch`]), every unit runs the
//! hourly step (on the CPU path only the small catchments and the towns with storm-water basins
//! do), and the preview ensembles run their members' land phases as one batch with more members.
//! The **CPU path** is the model as it was: the reference, for machines without a usable GPU.
//!
//! The choice:
//!
//! - the setting `UPSTREAM_COMPUTE=auto|cpu|gpu` (environment), else the one saved from the About
//!   window (`<user cache>/compute.json`), else `auto`;
//! - `cpu`: the CPU path. `gpu` or `auto`: the first discrete adapter, else the first integrated
//!   one (software renderers are never used); none: the CPU path;
//! - a short benchmark at the first start of a package on an adapter (cached in
//!   `<user cache>/compute.json`): a few days of preview members on both paths give the cost of a
//!   member-day; the GPU path takes as many members as fit into the time the CPU path needs for its
//!   24 (at least 24, at most 200). With `auto` the GPU path is taken only when it allows more
//!   members than the CPU path, else the CPU path runs.
//!
//! The user cache is the folder of the flood record (`$UPSTREAM_CACHE_DIR`, else
//! `$XDG_CACHE_HOME/upstream`, else `~/.cache/upstream`).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use upstream_gpu::AdapterChoice;
use upstream_gpu::land::{GpuDevice, GpuLand};
use upstream_sim::land_batch::LandHandle;
use upstream_sim::observe::ensemble::{self, EnsembleConfig, Target};
use upstream_sim::rain_cascade::CascadeParams;

use crate::game::Game;

/// Most preview members on the GPU path.
pub const MAX_MEMBERS: usize = 200;

/// The setting of the player (or the environment).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Setting {
    #[default]
    Auto,
    Cpu,
    Gpu,
}

impl Setting {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "" => Some(Self::Auto),
            "cpu" => Some(Self::Cpu),
            "gpu" => Some(Self::Gpu),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Cpu => "cpu",
            Self::Gpu => "gpu",
        }
    }
}

/// The path chosen for the loaded package.
#[derive(Clone, Debug)]
pub struct Compute {
    pub setting: Setting,
    /// The land engine of the GPU path (`None`: the CPU path).
    pub engine: Option<Arc<GpuLand>>,
    /// Adapter name and backend (empty on the CPU path).
    pub adapter: String,
    /// Members of the preview ensembles.
    pub members: usize,
    /// Why this path runs.
    pub reason: String,
    /// The benchmark behind the member count.
    pub probe: Option<Probe>,
    /// The hourly nesting of the CPU path, kept while the GPU path nests every unit.
    pub cpu_nested: Option<Vec<bool>>,
}

impl Default for Compute {
    fn default() -> Self {
        Self::cpu(Setting::Auto, "the CPU path".into(), 24)
    }
}

/// Measured wall times of a few preview days of one ensemble, seconds per day.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Probe {
    /// CPU path: one day of `cpu_members` members.
    pub cpu_day_s: f64,
    pub cpu_members: usize,
    /// GPU path: one day of `small` and of `large` members.
    pub gpu_small_day_s: f64,
    pub gpu_large_day_s: f64,
    pub small: usize,
    pub large: usize,
    /// Threads of the CPU part.
    pub threads: usize,
}

/// How many members a preview may have and how long it may take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Budget {
    /// Members of the CPU path (the design value).
    pub cpu_members: usize,
    /// Most members of the GPU path.
    pub max_members: usize,
    /// Seconds a preview may take on the GPU path (unless the CPU path takes longer).
    pub seconds: f64,
    /// Seasons of a preview; a preview runs two ensembles (with and without the action).
    pub seasons: usize,
}

impl Budget {
    /// The GPU path's keys of `[preview]` in `actions.toml` (`gpu_members_max`, default 200;
    /// `gpu_budget_s`, default 3 s) with the CPU path's members and the seasons of a preview.
    pub fn from_actions(
        path: &std::path::Path,
        cpu_members: usize,
        seasons: usize,
    ) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let preview = root.get("preview").and_then(toml::Value::as_table);
        let get = |k: &str| {
            preview
                .and_then(|t| t.get(k))
                .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
        };
        Ok(Self {
            cpu_members,
            max_members: get("gpu_members_max").map_or(MAX_MEMBERS, |v| v.max(1.0) as usize),
            seconds: get("gpu_budget_s").unwrap_or(3.0),
            seasons,
        })
    }
}

impl Probe {
    /// Days of one preview (two ensembles of `seasons` seasons of 91 days).
    fn preview_days(seasons: usize) -> f64 {
        (2 * seasons * 91) as f64
    }

    /// Estimated seconds of a preview on the CPU path with `members` members (the time is
    /// proportional to the members).
    pub fn cpu_preview_s(&self, members: usize, seasons: usize) -> f64 {
        self.cpu_day_s * members as f64 / self.cpu_members.max(1) as f64
            * Self::preview_days(seasons)
    }

    /// Estimated seconds of a preview on the GPU path with `members` members: `a + b n` per day
    /// from the two measured sizes.
    pub fn gpu_preview_s(&self, members: usize, seasons: usize) -> f64 {
        let (a, b) = self.gpu_line();
        (a + b * members as f64) * Self::preview_days(seasons)
    }

    fn gpu_line(&self) -> (f64, f64) {
        let b = ((self.gpu_large_day_s - self.gpu_small_day_s)
            / (self.large.saturating_sub(self.small)).max(1) as f64)
            .max(1e-9);
        let a = (self.gpu_small_day_s - b * self.small as f64).max(0.0);
        (a, b)
    }

    /// Members of the GPU path: as many as fit into the budget's seconds, or into the CPU path's
    /// time for its members where that is longer, at most the budget's maximum (0 when not even
    /// one fits).
    pub fn members(&self, budget: &Budget) -> usize {
        let target = budget
            .seconds
            .max(self.cpu_preview_s(budget.cpu_members, budget.seasons));
        let (a, b) = self.gpu_line();
        let n = ((target / Self::preview_days(budget.seasons) - a) / b).floor();
        if n.is_finite() && n > 0.0 {
            (n as usize).min(budget.max_members)
        } else {
            0
        }
    }
}

impl Compute {
    pub fn cpu(setting: Setting, reason: String, members: usize) -> Self {
        Self {
            setting,
            engine: None,
            adapter: String::new(),
            members,
            reason,
            probe: None,
            cpu_nested: None,
        }
    }

    pub fn is_gpu(&self) -> bool {
        self.engine.is_some()
    }

    /// "Computing on <adapter>" or "Computing on the CPU".
    pub fn label(&self) -> String {
        if self.is_gpu() {
            format!("Computing on {}", self.adapter)
        } else {
            "Computing on the CPU".into()
        }
    }
}

/// The label of the last path chosen in this process (for the loading screen).
static CURRENT: Mutex<String> = Mutex::new(String::new());

pub fn current_label() -> String {
    CURRENT.lock().map(|s| s.clone()).unwrap_or_default()
}

fn set_current(label: &str) {
    if let Ok(mut s) = CURRENT.lock() {
        *s = label.to_string();
    }
}

fn cache_file() -> PathBuf {
    crate::flood_cache::user_base().join("compute.json")
}

fn read_cache() -> serde_json::Value {
    std::fs::read_to_string(cache_file())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

fn write_cache(v: &serde_json::Value) {
    let path = cache_file();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(v) {
        let _ = std::fs::write(path, text);
    }
}

/// The setting in force: `UPSTREAM_COMPUTE`, else the saved one, else `auto`.
pub fn setting() -> Setting {
    if FORCE_CPU.load(std::sync::atomic::Ordering::SeqCst) {
        return Setting::Cpu;
    }
    if let Some(s) = std::env::var("UPSTREAM_COMPUTE")
        .ok()
        .and_then(|v| Setting::parse(&v))
    {
        return s;
    }
    // The unit tests of the game check the CPU path (the reference) unless asked otherwise.
    if cfg!(test) {
        return Setting::Cpu;
    }
    saved_setting()
}

/// Set by [`force_cpu`]: the CPU path whatever the environment and the saved setting.
static FORCE_CPU: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Runs this process on the CPU path (the pipeline's `export_flood_cache`, which ships the CPU
/// path's flood record whatever the machine's setting or adapter).
pub fn force_cpu() {
    FORCE_CPU.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// The setting saved from the About window (`auto` when none).
pub fn saved_setting() -> Setting {
    read_cache()
        .get("setting")
        .and_then(|v| v.as_str())
        .and_then(Setting::parse)
        .unwrap_or_default()
}

/// Saves the setting for the next start.
pub fn save_setting(s: Setting) {
    let mut v = read_cache();
    v["setting"] = serde_json::Value::from(s.id());
    write_cache(&v);
}

/// Opens the path of `setting`: the GPU engine on the chosen adapter (with the region's rain
/// cascade, so that the hours are drawn on the GPU), or the CPU path when the setting asks for it
/// or no adapter can be used. `members` is the CPU path's member count.
pub fn open(setting: Setting, cascade: Option<&CascadeParams>, members: usize) -> Compute {
    let compute = match setting {
        Setting::Cpu => Compute::cpu(setting, "set to the CPU".into(), members),
        Setting::Auto | Setting::Gpu => match GpuDevice::open(&AdapterChoice::Auto)
            .and_then(|dev| Ok((dev.describe(), GpuLand::new(dev, cascade)?)))
        {
            Ok((adapter, engine)) => Compute {
                setting,
                engine: Some(Arc::new(engine)),
                adapter,
                members,
                reason: match setting {
                    Setting::Gpu => "set to the GPU".into(),
                    _ => "a GPU adapter was found".into(),
                },
                probe: None,
                cpu_nested: None,
            },
            Err(e) => Compute::cpu(setting, format!("no usable GPU adapter ({e})"), members),
        },
    };
    set_current(&compute.label());
    compute
}

/// Attaches the path to the game: on the GPU path the land engine of the basin and the hourly
/// step of every unit (when the game has the hourly layer); the CPU path leaves the game as it is.
pub fn attach(game: &mut Game, mut compute: Compute) {
    if let Some(engine) = &compute.engine {
        let basin = game.basin_mut();
        let mut handle =
            LandHandle::new(Arc::clone(engine) as Arc<dyn upstream_sim::land_batch::LandEngine>);
        handle.engine_hours = true;
        basin.land_engine = Some(handle);
        if let Some(sd) = basin.subdaily.as_mut() {
            compute.cpu_nested = Some(sd.nested.clone());
            sd.nested = vec![true; sd.nested.len()];
        }
    }
    game.compute = compute;
}

/// Key of the benchmark of the package in `dir` on the adapter.
fn probe_key(dir: &std::path::Path, adapter: &str, threads: usize) -> String {
    let id = crate::flood_cache::package_id(dir);
    // The version of the benchmark: a new one measures again.
    format!("probe 3 {id} {adapter} {threads} threads")
}

/// Chooses the preview members of the GPU path from the benchmark of the package (cached per
/// package, adapter and thread count; run on a miss); with `auto` falls back to the CPU path when
/// the GPU allows no more members than the CPU path. `history` is the preview weather.
pub fn choose_members(game: &mut Game, dir: &std::path::Path, budget: &Budget) {
    let cpu_members = budget.cpu_members;
    let Some(engine) = game.compute.engine.clone() else {
        return;
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let key = probe_key(dir, &game.compute.adapter, threads);
    let mut cache = read_cache();
    let cached: Option<Probe> = cache
        .get("probes")
        .and_then(|p| p.get(&key))
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    let probe = match cached {
        Some(p) => p,
        None => match run_probe(game, &package_history(game), &engine, threads, budget) {
            Ok(p) => {
                if !cache
                    .get("probes")
                    .is_some_and(serde_json::Value::is_object)
                {
                    cache["probes"] = serde_json::json!({});
                }
                cache["probes"][&key] = serde_json::to_value(p).unwrap_or_default();
                write_cache(&cache);
                p
            }
            Err(e) => {
                eprintln!("compute: benchmark failed ({e}); the CPU path runs");
                fall_back(game, format!("the GPU benchmark failed ({e})"));
                return;
            }
        },
    };
    let n = probe.members(budget);
    game.compute.probe = Some(probe);
    if n < cpu_members && game.compute.setting == Setting::Auto {
        fall_back(
            game,
            format!(
                "the GPU path would allow fewer preview members than the CPU path here ({n} against {cpu_members})"
            ),
        );
        return;
    }
    game.compute.members = n.max(cpu_members);
    game.compute.reason = format!(
        "{}; {} preview members estimated at {:.1} s a preview (CPU path: {} members, {:.1} s)",
        game.compute.reason,
        game.compute.members,
        probe.gpu_preview_s(game.compute.members, budget.seasons),
        cpu_members,
        probe.cpu_preview_s(cpu_members, budget.seasons)
    );
}

/// Back to the CPU path: the engine detached and the nesting of the CPU path restored.
fn fall_back(game: &mut Game, reason: String) {
    let members = game.compute.members;
    let setting = game.compute.setting;
    let nested = game.compute.cpu_nested.take();
    let basin = game.basin_mut();
    basin.land_engine = None;
    if let (Some(sd), Some(n)) = (basin.subdaily.as_mut(), nested) {
        sd.nested = n;
    }
    game.compute = Compute::cpu(setting, reason, members);
    set_current(&game.compute.label());
}

/// A few preview days of the game's basin on both paths.
fn run_probe(
    game: &Game,
    history: &[Vec<Vec<upstream_sim::land::Forcing>>],
    engine: &GpuLand,
    threads: usize,
    budget: &Budget,
) -> Result<Probe, String> {
    let mut basin = game.basin().clone();
    basin.quality = None;
    let units = basin.columns.len();
    // About 30,000 unit-days per member, 20 to 91 days (a season: the blocks of the GPU path).
    let days = (30_000 / units.max(1)).clamp(20, 91);
    let targets = [Target::Discharge(game.package().outlet)];
    let cfg = |members: usize| {
        let mut c = EnsembleConfig::new(members, 1, days, 1);
        c.threads = threads;
        c
    };
    // CPU path: the basin as the CPU path runs it (its own nesting).
    let mut cpu_basin = basin.clone();
    cpu_basin.land_engine = None;
    if let (Some(sd), Some(n)) = (cpu_basin.subdaily.as_mut(), &game.compute.cpu_nested) {
        sd.nested = n.clone();
    }
    let cpu_members = threads.max(2);
    // Every time is the shorter of two runs (other programs share the machine).
    let best = |f: &dyn Fn() -> Result<f64, String>| -> Result<f64, String> { Ok(f()?.min(f()?)) };
    let cpu_day_s = best(&|| {
        let t = Instant::now();
        ensemble::run(&cpu_basin, history, &targets, &cfg(cpu_members))?;
        Ok(t.elapsed().as_secs_f64() / days as f64)
    })?;
    let (small, large) = (threads.max(8), 4 * threads.max(8));
    let time = |n: usize| -> Result<f64, String> {
        best(&|| {
            let t = Instant::now();
            ensemble::run_batched(&basin, history, &targets, &cfg(n), engine, true)?;
            Ok(t.elapsed().as_secs_f64() / days as f64)
        })
    };
    let gpu_small_day_s = time(small)?;
    let gpu_large_day_s = time(large)?;
    let first = Probe {
        cpu_day_s,
        cpu_members,
        gpu_small_day_s,
        gpu_large_day_s,
        small,
        large,
        threads,
    };
    // The cost per member grows somewhat with the batch (memory): where the estimate lies far
    // beyond the measured sizes, measure at the estimate and fit again.
    let n = first.members(budget);
    if n > 2 * large {
        let at_n = time(n)?;
        return Ok(Probe {
            gpu_large_day_s: at_n,
            large: n,
            ..first
        });
    }
    Ok(first)
}

/// Up to three years of the package's forcing (365 days each) as the benchmark's weather.
fn package_history(game: &Game) -> Vec<Vec<Vec<upstream_sim::land::Forcing>>> {
    let n = game.package().dates.len();
    (0..(n / 365).min(3))
        .map(|y| game.package().forcing_days(y * 365..(y + 1) * 365))
        .collect()
}
