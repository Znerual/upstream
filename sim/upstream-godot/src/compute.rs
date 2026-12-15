//! Where the game computes (`docs/modules/gpu.md`): the preview ensembles on a GPU or on the CPU.
//!
//! The game itself (the seasons, the spin-up, the flood record) always runs on the CPU. One basin
//! stepped day by day gains nothing from a graphics adapter: the land phase is 15 to 30 % of its
//! day, and every day would pay a round trip of the state. A campaign therefore has the same bits
//! on every machine, whatever its adapter.
//!
//! The **previews** have two paths. On the GPU path the land phase of every basin day (snow, soil,
//! land-cover tiles, the hourly rain and its infiltration excess) of all members runs as one batch
//! on the graphics adapter ([`upstream_gpu::land::GpuLand`] behind [`upstream_sim::land_batch`])
//! and the rest of the day on the CPU. On the CPU path every member runs on the CPU. Both run the
//! same model.
//!
//! The choice:
//!
//! - the setting `UPSTREAM_COMPUTE=auto|cpu|gpu` (environment), else the one saved from the About
//!   window (`<user cache>/compute.json`), else `auto`;
//! - `cpu`: the CPU path. `gpu` or `auto`: the first discrete adapter, else the first integrated
//!   one (software renderers are never used); none: the CPU path;
//! - a short benchmark at the first start of a package on an adapter, once the game is complete
//!   (cached in `<user cache>/compute.json`): one season of the preview as it runs (the scenario
//!   basin, the preview's weather and targets) on both paths ([`choose`]). The GPU path gets the
//!   members that fit into the budget's seconds, at least the CPU path's 24 and at most 200; with
//!   `auto` it is taken when its preview lasts no longer than the CPU path's or stays within the
//!   budget.
//!
//! The user cache is the folder of the flood record (`$UPSTREAM_CACHE_DIR`, else
//! `$XDG_CACHE_HOME/upstream`, else `~/.cache/upstream`).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use upstream_gpu::AdapterChoice;
use upstream_gpu::land::{GpuDevice, GpuLand};
use upstream_sim::basin::Basin;
use upstream_sim::observe::ensemble::{self, EnsembleConfig, Target, Weather};
use upstream_sim::rain_cascade::CascadeParams;

use crate::game::Game;

/// What the player reads on the CPU path (and of the seasons on either path).
pub const CPU_LABEL: &str = "Computing on the CPU";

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

/// The path of the previews chosen for the loaded package.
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
}

impl Default for Compute {
    fn default() -> Self {
        Self::cpu(Setting::Auto, "the CPU path".into(), 24)
    }
}

/// Measured wall times of a preview ensemble (one of the two of a preview), seconds.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Probe {
    /// CPU path: one member's season, with all threads busy (wall time of the run over its
    /// member-seasons).
    pub cpu_member_season_s: f64,
    /// GPU path: an ensemble of all seasons with `small` and with `large` members (equal when only
    /// one size was measured).
    pub gpu_small_s: f64,
    pub gpu_large_s: f64,
    pub small: usize,
    pub large: usize,
}

/// How many members a preview may have and how long it may take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Budget {
    /// Members of the CPU path (the design value).
    pub cpu_members: usize,
    /// Most members of the GPU path.
    pub max_members: usize,
    /// Seconds a preview of the GPU path may take to have more members than the CPU path.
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
    /// Estimated seconds of a preview (two ensembles) on the CPU path with `members` members: the
    /// members of both wait in one queue (`ensemble::run_set`), so the threads stay busy.
    pub fn cpu_preview_s(&self, members: usize, seasons: usize) -> f64 {
        self.cpu_member_season_s * (2 * members * seasons) as f64
    }

    /// Estimated seconds of a preview on the GPU path with `members` members: two ensembles of
    /// `a + b n` from the two measured sizes; from one size in proportion to the members.
    pub fn gpu_preview_s(&self, members: usize) -> f64 {
        let (a, b) = self.gpu_line();
        2.0 * (a + b * members as f64)
    }

    fn gpu_line(&self) -> (f64, f64) {
        if self.large <= self.small {
            return (0.0, (self.gpu_small_s / self.small.max(1) as f64).max(1e-9));
        }
        let b =
            ((self.gpu_large_s - self.gpu_small_s) / (self.large - self.small) as f64).max(1e-9);
        ((self.gpu_small_s - b * self.small as f64).max(0.0), b)
    }

    /// Members of the GPU path: as many as fit into the budget's seconds, at least the CPU path's
    /// and at most the budget's maximum. Where a preview takes longer than the budget, the gain
    /// against the CPU path shortens the wait instead of adding members.
    pub fn gpu_members(&self, budget: &Budget) -> usize {
        let (a, b) = self.gpu_line();
        let n = ((0.5 * budget.seconds - a) / b).floor().max(0.0) as usize;
        n.min(budget.max_members).max(budget.cpu_members)
    }

    /// Whether the GPU path is the better one for this package: more members within the budget, or
    /// a preview within the budget or no longer than the CPU path's.
    pub fn gpu_pays(&self, budget: &Budget) -> bool {
        let members = self.gpu_members(budget);
        members > budget.cpu_members
            || self.gpu_preview_s(members)
                <= budget
                    .seconds
                    .max(self.cpu_preview_s(budget.cpu_members, budget.seasons))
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
        }
    }

    pub fn is_gpu(&self) -> bool {
        self.engine.is_some()
    }

    /// "Computing on the CPU", on the GPU path "Computing on the CPU, previews on <adapter>".
    pub fn label(&self) -> String {
        if self.is_gpu() {
            format!("{CPU_LABEL}, previews on {}", self.adapter)
        } else {
            CPU_LABEL.into()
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

/// Runs this process on the CPU path (the pipeline's `export_flood_cache`, which needs no
/// previews and no adapter).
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
            },
            Err(e) => Compute::cpu(setting, format!("no usable GPU adapter ({e})"), members),
        },
    };
    set_current(&compute.label());
    compute
}

/// Seconds under which a run is timed twice (other programs share the machine).
const SHORT_RUN_S: f64 = 0.3;

/// Chooses the path and the members of the previews from the benchmark of the package (cached per
/// package, adapter and thread count; run on a miss). `basin` is the scenario basin of a preview
/// without an action and `history` its weather. Nothing to choose without an adapter.
pub fn choose(
    game: &Game,
    dir: &std::path::Path,
    budget: &Budget,
    basin: &Basin,
    history: &dyn Weather,
) -> Compute {
    let mut compute = game.compute.clone();
    let Some(engine) = compute.engine.clone() else {
        return compute;
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let id = crate::flood_cache::package_id(dir);
    // The version of the benchmark: a new one measures again.
    let key = format!("preview 2 {id} {} {threads} threads", compute.adapter);
    let mut cache = read_cache();
    let cached: Option<Probe> = cache
        .get("probes")
        .and_then(|p| p.get(&key))
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    let probe = match cached {
        Some(p) => p,
        None => match run_probe(
            basin,
            game.package().outlet,
            history,
            &engine,
            threads,
            budget,
        ) {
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
                eprintln!("compute: benchmark failed ({e}); the previews run on the CPU");
                let c = Compute::cpu(
                    compute.setting,
                    format!("the GPU benchmark failed ({e})"),
                    budget.cpu_members,
                );
                set_current(&c.label());
                return c;
            }
        },
    };
    let members = probe.gpu_members(budget);
    let gpu_s = probe.gpu_preview_s(members);
    let cpu_s = probe.cpu_preview_s(budget.cpu_members, budget.seasons);
    if compute.setting == Setting::Auto && !probe.gpu_pays(budget) {
        compute = Compute::cpu(
            compute.setting,
            format!(
                "the CPU is faster for this package: a preview {cpu_s:.1} s against {gpu_s:.1} s on {}",
                compute.adapter
            ),
            budget.cpu_members,
        );
    } else {
        compute.members = members;
        compute.reason = format!(
            "{}; a preview estimated at {gpu_s:.1} s (on the CPU: {} members, {cpu_s:.1} s)",
            compute.reason, budget.cpu_members,
        );
    }
    compute.probe = Some(probe);
    set_current(&compute.label());
    compute
}

/// Times the preview's ensemble on both paths over its first season and extends it to all seasons:
/// what opens an ensemble (the copies of the members, the buffers of the adapter) is timed apart,
/// because it is paid once.
fn run_probe(
    basin: &Basin,
    outlet: usize,
    history: &dyn Weather,
    engine: &GpuLand,
    threads: usize,
    budget: &Budget,
) -> Result<Probe, String> {
    let seasons = budget.seasons.max(1) as f64;
    let targets = [Target::Discharge(outlet), Target::Shortage];
    let cfg = |members: usize, days: usize| {
        let mut c = EnsembleConfig::new(members, 1, days, 1);
        c.threads = threads;
        c
    };
    let time = |run: &dyn Fn() -> Result<(), String>| -> Result<f64, String> {
        let once = || {
            let t = Instant::now();
            run().map(|()| t.elapsed().as_secs_f64())
        };
        let first = once()?;
        Ok(if first < SHORT_RUN_S {
            first.min(once()?)
        } else {
            first
        })
    };
    let gpu = |members: usize, days: usize| {
        ensemble::run_batched(basin, history, &targets, &cfg(members, days), engine, true)
            .map(|_| ())
    };
    let gpu_ensemble_s = |members: usize| -> Result<f64, String> {
        let open = time(&|| gpu(members, 1))?;
        let season = time(&|| gpu(members, 91))?;
        Ok(open + seasons * (season - open).max(0.0))
    };
    // The pipelines of the adapter are built at the first use.
    gpu(1, 2)?;
    let small = budget.cpu_members.max(1);
    let gpu_small_s = gpu_ensemble_s(small)?;
    // Two members per thread: the memory traffic of all threads, and the queue of a preview.
    let cpu_members = 2 * threads;
    let cpu_s =
        time(&|| ensemble::run(basin, history, &targets, &cfg(cpu_members, 91)).map(|_| ()))?;
    let mut probe = Probe {
        cpu_member_season_s: cpu_s / cpu_members as f64,
        gpu_small_s,
        gpu_large_s: gpu_small_s,
        small,
        large: small,
    };
    // Room for more members within the budget: the cost per member grows somewhat with the batch
    // (memory), so a larger batch is measured, and once more where the estimate lies far beyond it.
    for _ in 0..2 {
        let n = probe.gpu_members(budget);
        if n <= probe.large * 5 / 4 {
            break;
        }
        let large = n.min(4 * probe.large);
        probe.gpu_large_s = gpu_ensemble_s(large)?;
        probe.large = large;
    }
    Ok(probe)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUDGET: Budget = Budget {
        cpu_members: 24,
        max_members: 200,
        seconds: 3.0,
        seasons: 4,
    };

    fn probe(cpu_preview_s: f64, gpu_24_s: f64, large: usize, gpu_large_s: f64) -> Probe {
        Probe {
            cpu_member_season_s: cpu_preview_s / (2 * 24 * 4) as f64,
            gpu_small_s: 0.5 * gpu_24_s,
            gpu_large_s: 0.5 * gpu_large_s,
            small: 24,
            large,
        }
    }

    #[test]
    fn a_slow_preview_keeps_the_members_and_takes_the_faster_path() {
        let gpu_faster = probe(8.0, 6.0, 24, 6.0);
        assert_eq!(gpu_faster.gpu_members(&BUDGET), 24);
        assert!((gpu_faster.gpu_preview_s(24) - 6.0).abs() < 1e-9);
        assert!((gpu_faster.cpu_preview_s(24, 4) - 8.0).abs() < 1e-9);
        assert!(gpu_faster.gpu_pays(&BUDGET));
        assert!(!probe(6.0, 8.0, 24, 8.0).gpu_pays(&BUDGET));
    }

    #[test]
    fn a_quick_preview_on_the_gpu_takes_the_members_that_fit_the_budget() {
        // 0.2 s + 0.02 s a member.
        let p = probe(0.6, 0.68, 96, 2.12);
        assert_eq!(p.gpu_members(&BUDGET), 140);
        assert!(p.gpu_pays(&BUDGET));
        let quicker = probe(0.6, 0.1, 96, 0.3);
        assert_eq!(quicker.gpu_members(&BUDGET), 200);
    }
}
