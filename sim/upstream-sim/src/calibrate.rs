//! Parameter calibration with Dynamically Dimensioned Search (DDS).
//!
//! DDS (Tolson and Shoemaker 2007, Water Resources Research 43, W01413) is a single-
//! solution global search designed for watershed model calibration with a fixed budget of
//! model runs. It starts by perturbing all parameters and narrows to fewer parameters as
//! the budget is used up. Implemented from the published algorithm (section 2.1),
//! maximising the objective.
//!
//! [`dds_parallel`] evaluates several candidates at once on worker threads. Candidate `k` is
//! perturbed from the best of the evaluations `0..=k - batch` (taken in order), so up to
//! `batch` candidates are in flight while the acceptance stays the sequential rule, applied
//! in evaluation order. The search path depends on the seed and `batch` only, never on the
//! number of threads or on which thread finishes first; `batch = 1` is [`dds`] exactly.
//! Design and measurements: `docs/modules/calibration.md`.

/// Deterministic pseudo-random generator (SplitMix64) so calibrations are reproducible
/// from a seed without an external dependency.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The generator after `draws` further calls of [`Self::next_u64`] (a normal deviate takes
    /// two), without drawing them: SplitMix64 is a counter, so a stream can be split into blocks
    /// that are drawn independently and give the same numbers as one sequential stream.
    pub fn skipped(&self, draws: u64) -> Self {
        Self(
            self.0
                .wrapping_add(draws.wrapping_mul(0x9E37_79B9_7F4A_7C15)),
        )
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Standard normal by the Box-Muller transform.
    pub fn normal(&mut self) -> f64 {
        let u1 = 1.0 - self.uniform(); // (0, 1], avoids ln(0)
        let u2 = self.uniform();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

/// Result of a DDS run.
#[derive(Clone, Debug)]
pub struct DdsResult {
    pub best: Vec<f64>,
    pub best_value: f64,
    /// Best objective value after each evaluation.
    pub trace: Vec<f64>,
}

/// Maximises `objective` over the box `bounds` (lower, upper per dimension), starting
/// from `start`, with `evaluations` objective calls in total and perturbation size
/// `r` (0.2 in the original paper).
pub fn dds(
    mut objective: impl FnMut(&[f64]) -> f64,
    bounds: &[(f64, f64)],
    start: &[f64],
    evaluations: usize,
    r: f64,
    rng: &mut Rng,
) -> DdsResult {
    assert_eq!(
        bounds.len(),
        start.len(),
        "bounds and start differ in length"
    );
    assert!(evaluations >= 1, "need at least one evaluation");
    let mut best: Vec<f64> = start
        .iter()
        .zip(bounds)
        .map(|(&x, &(lo, hi))| x.clamp(lo, hi))
        .collect();
    let mut best_value = objective(&best);
    let mut trace = vec![best_value];

    for i in 1..evaluations {
        let candidate = perturb(&best, bounds, i, evaluations, r, rng);
        let value = objective(&candidate);
        if value >= best_value || best_value.is_nan() {
            best = candidate;
            best_value = value;
        }
        trace.push(best_value);
    }
    DdsResult {
        best,
        best_value,
        trace,
    }
}

/// Candidate `i` (1-based) of `evaluations`: `best` with a random subset of the dimensions
/// perturbed (Tolson and Shoemaker 2007, section 2.1, steps 3 and 4).
fn perturb(
    best: &[f64],
    bounds: &[(f64, f64)],
    i: usize,
    evaluations: usize,
    r: f64,
    rng: &mut Rng,
) -> Vec<f64> {
    let dims = bounds.len();
    // Probability of perturbing each dimension shrinks with the iteration count.
    let p = 1.0 - (i as f64).ln() / (evaluations as f64).ln();
    let mut selected: Vec<usize> = (0..dims).filter(|_| rng.uniform() < p).collect();
    if selected.is_empty() {
        selected.push((rng.uniform() * dims as f64) as usize % dims);
    }
    let mut candidate = best.to_vec();
    for &j in &selected {
        let (lo, hi) = bounds[j];
        let mut x = best[j] + r * (hi - lo) * rng.normal();
        // Reflect at the bounds; if the reflection overshoots, sit on the bound.
        if x < lo {
            x = lo + (lo - x);
            if x > hi {
                x = lo;
            }
        } else if x > hi {
            x = hi - (x - hi);
            if x < lo {
                x = hi;
            }
        }
        candidate[j] = x;
    }
    candidate
}

/// How a calibration spreads its model runs over the cores: `threads` workers and up to
/// `batch` candidates in flight ([`dds_parallel`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parallel {
    pub threads: usize,
    pub batch: usize,
}

impl Parallel {
    /// One thread, one candidate at a time: sequential DDS.
    pub const SEQUENTIAL: Self = Self {
        threads: 1,
        batch: 1,
    };

    /// `threads` workers (at least 1) and `batch` candidates in flight (default: as many as
    /// threads).
    pub fn new(threads: usize, batch: Option<usize>) -> Self {
        let threads = threads.max(1);
        Self {
            threads,
            batch: batch.unwrap_or(threads).max(1),
        }
    }
}

/// [`dds`] with up to `parallel.batch` model runs at once on `parallel.threads` threads.
///
/// Candidate `k` is perturbed from the best of the evaluations `0..=k - batch`, accepted or
/// rejected in the order of `k` with the sequential rule, and drawn from `rng` in that order,
/// so the result depends on the seed and `batch` but not on the thread count or the timing.
/// With `batch = 1` it is [`dds`] (same draws, same candidates, same result). A batch larger
/// than the thread count keeps every thread busy when run times differ, at the price of
/// older information in each candidate; threads beyond the batch would idle and are not
/// started.
pub fn dds_parallel(
    objective: impl Fn(&[f64]) -> f64 + Sync,
    bounds: &[(f64, f64)],
    start: &[f64],
    evaluations: usize,
    r: f64,
    rng: &mut Rng,
    parallel: Parallel,
) -> DdsResult {
    assert_eq!(
        bounds.len(),
        start.len(),
        "bounds and start differ in length"
    );
    assert!(evaluations >= 1, "need at least one evaluation");
    let batch = parallel.batch.max(1);
    let threads = parallel.threads.clamp(1, batch);
    let first: Vec<f64> = start
        .iter()
        .zip(bounds)
        .map(|(&x, &(lo, hi))| x.clamp(lo, hi))
        .collect();
    let (result_tx, result_rx) = std::sync::mpsc::channel::<(usize, Vec<f64>, f64)>();
    if threads == 1 {
        let submit = |k: usize, x: Vec<f64>| {
            let v = objective(&x);
            result_tx.send((k, x, v)).expect("receiver alive");
        };
        let wait = || result_rx.recv().expect("a result");
        return run_lagged(submit, wait, first, bounds, evaluations, r, rng, batch);
    }
    let (job_tx, job_rx) = std::sync::mpsc::channel::<(usize, Vec<f64>)>();
    let job_rx = std::sync::Mutex::new(job_rx);
    let (panic_tx, panic_rx) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let (job_rx, result_tx, panic_tx, objective) =
                (&job_rx, result_tx.clone(), panic_tx.clone(), &objective);
            scope.spawn(move || {
                loop {
                    // The lock is held only while taking a job, not during the model run.
                    let job = job_rx.lock().map(|rx| rx.recv());
                    let Ok(Ok((k, x))) = job else { break };
                    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| objective(&x))) {
                        Ok(v) => {
                            if result_tx.send((k, x, v)).is_err() {
                                break;
                            }
                        }
                        // A failed model run: hand the panic to the caller, end the search.
                        Err(payload) => {
                            let _ = panic_tx.send(payload);
                            let _ = result_tx.send((k, x, f64::NAN));
                            break;
                        }
                    }
                }
            });
        }
        // The queue is moved in here so that it closes (and the workers end) even when the
        // caller's thread unwinds.
        let job_tx = job_tx;
        let submit = |k: usize, x: Vec<f64>| job_tx.send((k, x)).expect("workers alive");
        let wait = || {
            let item = result_rx.recv().expect("a result");
            if let Ok(payload) = panic_rx.try_recv() {
                std::panic::resume_unwind(payload);
            }
            item
        };
        run_lagged(submit, wait, first, bounds, evaluations, r, rng, batch)
    })
}

/// The bookkeeping of [`dds_parallel`], independent of where evaluations run: `submit`
/// starts evaluation `k` of `x`, `wait` blocks until some evaluation has finished and returns
/// it. Results may arrive in any order; they are applied in the order of `k`.
#[allow(clippy::too_many_arguments)]
fn run_lagged(
    mut submit: impl FnMut(usize, Vec<f64>),
    mut wait: impl FnMut() -> (usize, Vec<f64>, f64),
    first: Vec<f64>,
    bounds: &[(f64, f64)],
    evaluations: usize,
    r: f64,
    rng: &mut Rng,
    batch: usize,
) -> DdsResult {
    submit(0, first.clone());
    // Finished evaluations not yet applied, by index.
    let mut arrived: std::collections::BTreeMap<usize, (Vec<f64>, f64)> = Default::default();
    let mut best = first;
    let mut best_value = f64::NAN;
    let mut trace = Vec::with_capacity(evaluations);
    // Evaluations 0..applied are accepted or rejected, 0..submitted are started.
    let (mut applied, mut submitted) = (0usize, 1usize);
    while applied < evaluations {
        // Candidate k is perturbed from the best of the evaluations 0..=k - batch: it is
        // drawn right after evaluation k - batch is applied, never later, so that the search
        // does not depend on how fast the results come back.
        while submitted < evaluations && submitted < applied + batch {
            submit(
                submitted,
                perturb(&best, bounds, submitted, evaluations, r, rng),
            );
            submitted += 1;
        }
        let (x, v) = loop {
            if let Some(done) = arrived.remove(&applied) {
                break done;
            }
            let (k, x, v) = wait();
            arrived.insert(k, (x, v));
        };
        if applied == 0 || v >= best_value || best_value.is_nan() {
            best = x;
            best_value = v;
        }
        trace.push(best_value);
        applied += 1;
    }
    DdsResult {
        best,
        best_value,
        trace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catchment::{Band, simulate};
    use crate::land::{Forcing, PARAM_BOUNDS, Params, State};
    use crate::metrics::kge;

    #[test]
    fn normal_draws_have_unit_variance() {
        let mut rng = Rng::new(3);
        let draws: Vec<f64> = (0..20_000).map(|_| rng.normal()).collect();
        let mean = draws.iter().sum::<f64>() / draws.len() as f64;
        let var = draws.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / draws.len() as f64;
        assert!(
            mean.abs() < 0.03 && (var - 1.0).abs() < 0.05,
            "mean {mean}, var {var}"
        );
    }

    #[test]
    fn dds_finds_the_optimum_of_a_shifted_sphere() {
        let target = [0.3, -1.2, 2.5, 0.0, 4.0];
        let bounds = vec![(-5.0, 5.0); 5];
        let sphere = |x: &[f64]| {
            -x.iter()
                .zip(&target)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
        };
        let result = dds(sphere, &bounds, &[0.0; 5], 2000, 0.2, &mut Rng::new(1));
        assert!(result.best_value > -1e-2, "best {}", result.best_value);
        assert!(
            result.trace.windows(2).all(|w| w[1] >= w[0]),
            "trace must not decrease"
        );
    }

    #[test]
    fn dds_stays_inside_the_bounds() {
        let bounds = vec![(0.0, 1.0); 3];
        let mut outside = 0;
        let objective = |x: &[f64]| {
            if x.iter().any(|v| !(0.0..=1.0).contains(v)) {
                outside += 1;
            }
            x.iter().sum::<f64>()
        };
        dds(objective, &bounds, &[0.5; 3], 500, 0.5, &mut Rng::new(9));
        assert_eq!(outside, 0);
    }

    fn shifted_sphere(x: &[f64]) -> f64 {
        let target = [0.3, -1.2, 2.5, 0.0, 4.0];
        -x.iter()
            .zip(&target)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
    }

    /// With one candidate in flight the parallel search is sequential DDS: same draws, same
    /// candidates, the same result to the last bit, whatever the thread count.
    #[test]
    fn batch_of_one_is_sequential_dds() {
        let bounds = vec![(-5.0, 5.0); 5];
        let reference = dds(
            shifted_sphere,
            &bounds,
            &[0.0; 5],
            700,
            0.2,
            &mut Rng::new(4),
        );
        for threads in [1, 3] {
            let result = dds_parallel(
                shifted_sphere,
                &bounds,
                &[0.0; 5],
                700,
                0.2,
                &mut Rng::new(4),
                Parallel::new(threads, Some(1)),
            );
            assert_eq!(result.best, reference.best);
            assert_eq!(result.best_value.to_bits(), reference.best_value.to_bits());
            assert_eq!(result.trace, reference.trace);
        }
    }

    /// The result depends on the seed and the batch only: run times that differ by candidate
    /// (so results arrive out of order) and any thread count give the same search.
    #[test]
    fn parallel_result_does_not_depend_on_threads_or_timing() {
        let bounds = vec![(-5.0, 5.0); 5];
        let slow = |x: &[f64]| {
            // Up to 0.3 ms per run, varying with the candidate.
            let us = (x[0].abs() * 1e4) as u64 % 300;
            std::thread::sleep(std::time::Duration::from_micros(us));
            shifted_sphere(x)
        };
        let runs: Vec<DdsResult> = [1, 2, 4, 6]
            .iter()
            .map(|&threads| {
                dds_parallel(
                    slow,
                    &bounds,
                    &[0.0; 5],
                    300,
                    0.2,
                    &mut Rng::new(11),
                    Parallel::new(threads, Some(4)),
                )
            })
            .collect();
        for r in &runs[1..] {
            assert_eq!(r.best, runs[0].best);
            assert_eq!(r.trace, runs[0].trace);
        }
    }

    /// Every evaluation of the budget runs exactly once, inside the bounds, and the trace
    /// never decreases.
    #[test]
    fn parallel_dds_spends_the_budget_inside_the_bounds() {
        let bounds = vec![(0.0, 1.0); 3];
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let outside = std::sync::atomic::AtomicUsize::new(0);
        let objective = |x: &[f64]| {
            calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if x.iter().any(|v| !(0.0..=1.0).contains(v)) {
                outside.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            x.iter().sum::<f64>()
        };
        let result = dds_parallel(
            objective,
            &bounds,
            &[0.5; 3],
            500,
            0.5,
            &mut Rng::new(9),
            Parallel::new(4, Some(6)),
        );
        assert_eq!(calls.into_inner(), 500);
        assert_eq!(outside.into_inner(), 0);
        assert_eq!(result.trace.len(), 500);
        assert!(result.trace.windows(2).all(|w| w[1] >= w[0]));
    }

    /// The parallel search reaches the optimum of the test function with the same budget as
    /// the sequential one.
    #[test]
    fn parallel_dds_finds_the_optimum_of_a_shifted_sphere() {
        let bounds = vec![(-5.0, 5.0); 5];
        let result = dds_parallel(
            shifted_sphere,
            &bounds,
            &[0.0; 5],
            2000,
            0.2,
            &mut Rng::new(1),
            Parallel::new(4, Some(8)),
        );
        assert!(result.best_value > -1e-2, "best {}", result.best_value);
    }

    /// A model run that panics on a worker ends the calibration with that panic instead of
    /// waiting forever for its result.
    #[test]
    #[should_panic(expected = "model run failed")]
    fn a_failing_model_run_ends_the_parallel_search() {
        let bounds = vec![(0.0, 1.0); 2];
        dds_parallel(
            |x: &[f64]| {
                assert!(x[0] < 0.9, "model run failed");
                x[0]
            },
            &bounds,
            &[0.5; 2],
            2000,
            0.5,
            &mut Rng::new(3),
            Parallel::new(3, None),
        );
    }

    /// Synthetic test: runoff generated with known parameters must be fitted almost
    /// perfectly when calibrating from the default parameters.
    #[test]
    fn dds_recovers_synthetic_runoff() {
        let bands = vec![
            Band {
                fraction: 0.5,
                mean_elevation_m: 600.0,
            },
            Band {
                fraction: 0.5,
                mean_elevation_m: 1200.0,
            },
        ];
        let mut rng = Rng::new(5);
        let forcing: Vec<Vec<Forcing>> = (0..1500)
            .map(|day| {
                let season = (day as f64 / 365.25 * std::f64::consts::TAU).cos();
                let p = if rng.uniform() < 0.45 {
                    30.0 * rng.uniform().powi(2)
                } else {
                    0.0
                };
                (0..2)
                    .map(|b| Forcing {
                        precipitation: p,
                        temperature: 8.0 - 10.0 * season - 5.0 * b as f64,
                        pet: (2.0 - 2.0 * season).max(0.1),
                    })
                    .collect()
            })
            .collect();
        let truth = Params {
            field_capacity: 300.0,
            beta: 2.0,
            k1: 10.0,
            k2: 150.0,
            ..Params::default()
        };
        let initial = State {
            soil: 100.0,
            ..State::default()
        };
        let observed = simulate(&bands, &truth, &initial, &forcing);

        let bounds: Vec<(f64, f64)> = PARAM_BOUNDS.iter().map(|&(_, lo, hi)| (lo, hi)).collect();
        let objective = |x: &[f64]| {
            let sim = simulate(&bands, &Params::from_vec(x), &initial, &forcing);
            kge(&sim[365..], &observed[365..]).kge
        };
        let result = dds(
            objective,
            &bounds,
            &Params::default().to_vec(),
            1500,
            0.2,
            &mut Rng::new(2),
        );
        assert!(result.best_value > 0.97, "KGE {}", result.best_value);
    }
}
