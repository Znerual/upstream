//! Progress of loading a package, for the loading screen of the front end.
//!
//! Loading a country package (reading the forcing, building the basin, the spin-up cycles and
//! the landscape layers) takes tens of seconds. The game loads it on a worker thread
//! (`load_thread.rs`) and the front end polls a [`Progress`] handle once per frame. The loading
//! code reports the stage it enters and, inside the spin-up, every simulated day and the
//! storage change at the end of every cycle.
//!
//! The handle is a cheap clone of a shared state behind a mutex; [`Progress::none`] reports to
//! nothing, so the synchronous loading paths (tests, smoke tests) pass it without cost.
//!
//! The overall fraction weights the stages by their typical share of the load time
//! ([`Stage::weight`], measured on the 909-unit country package; see `frontend/README.md`).
//! Inside the spin-up the number of cycles is not known in advance: after two cycles the
//! remaining ones are estimated from the geometric decline of the storage change towards the
//! tolerance, and the fraction never moves backwards.

use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Stages of a load, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Package tables, forcing, demand and region tables, landscape inputs.
    Reading,
    /// Basin model: land columns, aquifer, karst, water system, landscape layers in the basin.
    Building,
    /// Repeated first forcing year until the storage settles.
    SpinUp,
    /// Quality chain and the days up to the campaign start.
    Landscape,
    /// The hydrology alone over the record, for the flood statistics of the player actions.
    FloodRecord,
    /// Climate of the game, map views, towns and industry.
    Views,
    /// Everything is loaded; the front end builds the map.
    Done,
}

impl Stage {
    /// All stages before [`Stage::Done`].
    pub const ALL: [Stage; 6] = [
        Stage::Reading,
        Stage::Building,
        Stage::SpinUp,
        Stage::Landscape,
        Stage::FloodRecord,
        Stage::Views,
    ];

    /// Words for the loading screen.
    pub fn label(self) -> &'static str {
        match self {
            Stage::Reading => "Reading the tables",
            Stage::Building => "Building the basin",
            Stage::SpinUp => "Spin-up cycles",
            Stage::Landscape => "Landscape layers",
            Stage::FloodRecord => "Flood record",
            Stage::Views => "Climate and map views",
            Stage::Done => "Drawing the map",
        }
    }

    /// Typical share of the load time (sums to 1 over [`Stage::ALL`]).
    pub fn weight(self) -> f64 {
        match self {
            Stage::Reading => 0.04,
            Stage::Building => 0.01,
            Stage::SpinUp => 0.03,
            Stage::Landscape => 0.02,
            Stage::FloodRecord => 0.87,
            Stage::Views => 0.03,
            Stage::Done => 0.0,
        }
    }

    /// Position in [`Stage::ALL`] (its length for [`Stage::Done`]).
    pub fn index(self) -> usize {
        Stage::ALL
            .iter()
            .position(|s| *s == self)
            .unwrap_or(Stage::ALL.len())
    }
}

/// What the front end shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub stage: Stage,
    /// Detail of the stage ("cycle 3, storage change 2.1 %").
    pub detail: String,
    /// Fraction of the whole load, 0 to 1, never decreasing.
    pub fraction: f64,
    /// Seconds since the load started.
    pub elapsed_s: f64,
    /// Seconds spent in every finished stage (stage, seconds).
    pub stage_seconds: Vec<(Stage, f64)>,
}

#[derive(Debug)]
struct State {
    start: Instant,
    stage: Stage,
    stage_start: Instant,
    within: f64,
    detail: String,
    fraction: f64,
    stage_seconds: Vec<(Stage, f64)>,
}

impl State {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            start: now,
            stage: Stage::Reading,
            stage_start: now,
            within: 0.0,
            detail: String::new(),
            fraction: 0.0,
            stage_seconds: Vec::new(),
        }
    }

    fn update_fraction(&mut self) {
        let before: f64 = Stage::ALL
            .iter()
            .take(self.stage.index())
            .map(|s| s.weight())
            .sum();
        let f = (before + self.stage.weight() * self.within.clamp(0.0, 1.0)).min(1.0);
        self.fraction = self.fraction.max(f);
    }
}

/// Shared progress of one load; clones report to the same state.
#[derive(Clone, Debug, Default)]
pub struct Progress(Option<Arc<Mutex<State>>>);

impl Progress {
    /// A handle that records nothing.
    pub fn none() -> Self {
        Self(None)
    }

    /// A handle that records the stages, starting the clock now.
    pub fn shared() -> Self {
        Self(Some(Arc::new(Mutex::new(State::new()))))
    }

    fn with(&self, f: impl FnOnce(&mut State)) {
        if let Some(m) = &self.0
            && let Ok(mut s) = m.lock()
        {
            f(&mut s);
        }
    }

    /// Enters `stage` (a later one than the current; an earlier or the same one is ignored).
    pub fn stage(&self, stage: Stage, detail: &str) {
        self.with(|s| {
            if stage <= s.stage {
                if stage == s.stage {
                    s.detail = detail.to_string();
                }
                return;
            }
            let now = Instant::now();
            let secs = now.duration_since(s.stage_start).as_secs_f64();
            let old = s.stage;
            s.stage_seconds.push((old, secs));
            // Stages skipped on the way count as done (their weight is in the fraction).
            s.stage = stage;
            s.stage_start = now;
            s.within = 0.0;
            s.detail = detail.to_string();
            s.update_fraction();
        });
    }

    /// Progress inside the current stage (0 to 1) with its detail.
    pub fn within(&self, fraction: f64, detail: impl FnOnce() -> String) {
        self.with(|s| {
            s.within = s.within.max(fraction);
            s.detail = detail();
            s.update_fraction();
        });
    }

    /// Marks the load finished.
    pub fn done(&self) {
        self.stage(Stage::Done, "");
        self.with(|s| s.fraction = 1.0);
    }

    /// The present state (`None` for [`Progress::none`]).
    pub fn snapshot(&self) -> Option<Snapshot> {
        let m = self.0.as_ref()?;
        let s = m.lock().ok()?;
        Some(Snapshot {
            stage: s.stage,
            detail: s.detail.clone(),
            fraction: s.fraction,
            elapsed_s: s.start.elapsed().as_secs_f64(),
            stage_seconds: s.stage_seconds.clone(),
        })
    }
}

/// Estimate of the spin-up progress after `cycle` cycles (1-based) whose relative storage
/// changes were `changes` (one per finished cycle), with `day` of `days` of the running cycle
/// done; `tolerance` is the convergence threshold and `max_cycles` the cap.
///
/// The storage change of a repeated-forcing spin-up falls roughly geometrically; the ratio of
/// the last two changes gives the cycles still needed to reach the tolerance. Before two
/// cycles are known the estimate assumes the 6 cycles of the small packages.
pub fn spinup_fraction(
    changes: &[f64],
    day: usize,
    days: usize,
    tolerance: f64,
    max_cycles: usize,
) -> f64 {
    const FIRST_GUESS: f64 = 6.0;
    let done = changes.len() as f64;
    let in_cycle = if days > 0 {
        day as f64 / days as f64
    } else {
        0.0
    };
    let mut total = FIRST_GUESS.max(done + 1.0);
    if let [.., a, b] = changes {
        let (a, b) = (a.abs(), b.abs());
        if b <= tolerance {
            total = done.max(1.0);
        } else if a > 0.0 && b < a {
            let ratio = b / a;
            let remaining = ((tolerance / b).ln() / ratio.ln()).ceil().max(1.0);
            total = done + remaining;
        } else {
            // Not converging (yet): count up to the cap.
            total = max_cycles as f64;
        }
    }
    let total = total.min(max_cycles as f64).max(1.0);
    ((done + in_cycle) / total).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_weights_sum_to_one() {
        let sum: f64 = Stage::ALL.iter().map(|s| s.weight()).sum();
        assert!((sum - 1.0).abs() < 1e-12);
    }

    #[test]
    fn fraction_follows_the_stages_and_never_falls() {
        let w = |s: Stage| s.weight();
        let p = Progress::shared();
        p.stage(Stage::Reading, "forcing");
        assert_eq!(p.snapshot().unwrap().fraction, 0.0);
        p.within(0.5, || "half".into());
        let f1 = p.snapshot().unwrap().fraction;
        assert!((f1 - 0.5 * w(Stage::Reading)).abs() < 1e-12, "{f1}");
        p.stage(Stage::SpinUp, "cycle 1");
        let s = p.snapshot().unwrap();
        let before = w(Stage::Reading) + w(Stage::Building);
        assert!((s.fraction - before).abs() < 1e-12, "{}", s.fraction);
        // Reading was finished; building was skipped (no entry of its own).
        assert_eq!(s.stage_seconds.len(), 1);
        assert_eq!(s.stage_seconds[0].0, Stage::Reading);
        p.within(0.5, || "cycle 3".into());
        // A smaller estimate later does not move the bar back.
        p.within(0.3, || "cycle 4".into());
        let s = p.snapshot().unwrap();
        assert!((s.fraction - (before + 0.5 * w(Stage::SpinUp))).abs() < 1e-12);
        assert_eq!(s.detail, "cycle 4");
        // Going back to an earlier stage is ignored.
        p.stage(Stage::Reading, "again");
        assert_eq!(p.snapshot().unwrap().stage, Stage::SpinUp);
        p.stage(Stage::FloodRecord, "1950");
        p.done();
        let s = p.snapshot().unwrap();
        assert_eq!(s.fraction, 1.0);
        assert_eq!(s.stage, Stage::Done);
        let stages: Vec<Stage> = s.stage_seconds.iter().map(|t| t.0).collect();
        assert_eq!(stages, [Stage::Reading, Stage::SpinUp, Stage::FloodRecord]);
    }

    #[test]
    fn none_records_nothing() {
        let p = Progress::none();
        p.stage(Stage::SpinUp, "x");
        p.within(0.5, || {
            unreachable!("detail of a handle that records nothing")
        });
        assert!(p.snapshot().is_none());
    }

    #[test]
    fn spinup_estimate_uses_the_geometric_decline() {
        // Before any cycle: the first guess of 6 cycles.
        assert!((spinup_fraction(&[], 0, 365, 0.01, 40) - 0.0).abs() < 1e-12);
        assert!((spinup_fraction(&[], 365, 365, 0.01, 40) - 1.0 / 6.0).abs() < 1e-12);
        // Changes 0.16, 0.08: ratio 0.5, 0.08 -> 0.01 needs 3 more cycles: 2 of 5 done.
        let f = spinup_fraction(&[0.16, 0.08], 0, 365, 0.01, 40);
        assert!((f - 2.0 / 5.0).abs() < 1e-12, "{f}");
        // Converged: complete.
        assert!((spinup_fraction(&[0.02, 0.005], 0, 365, 0.01, 40) - 1.0).abs() < 1e-12);
        // Growing change: counted against the cap.
        let f = spinup_fraction(&[0.01, 0.02], 0, 365, 0.01, 40);
        assert!((f - 2.0 / 40.0).abs() < 1e-12, "{f}");
    }
}
