//! Parameter calibration with Dynamically Dimensioned Search (DDS).
//!
//! DDS (Tolson and Shoemaker 2007, Water Resources Research 43, W01413) is a single-
//! solution global search designed for watershed model calibration with a fixed budget of
//! model runs. It starts by perturbing all parameters and narrows to fewer parameters as
//! the budget is used up. Implemented from the published algorithm (section 2.1),
//! maximising the objective.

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
    let dims = bounds.len();
    let mut best: Vec<f64> = start
        .iter()
        .zip(bounds)
        .map(|(&x, &(lo, hi))| x.clamp(lo, hi))
        .collect();
    let mut best_value = objective(&best);
    let mut trace = vec![best_value];

    for i in 1..evaluations {
        // Probability of perturbing each dimension shrinks with the iteration count.
        let p = 1.0 - (i as f64).ln() / (evaluations as f64).ln();
        let mut selected: Vec<usize> = (0..dims).filter(|_| rng.uniform() < p).collect();
        if selected.is_empty() {
            selected.push((rng.uniform() * dims as f64) as usize % dims);
        }
        let mut candidate = best.clone();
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
