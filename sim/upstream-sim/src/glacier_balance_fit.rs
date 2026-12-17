//! Precipitation correction of glaciers from a repeated inventory.
//!
//! One parameter set of a calibrated catchment does not give every glacier of a country its observed
//! mass balance: gridded precipitation misses a share of the snowfall at high elevation that differs from
//! range to range. Glacier models without a balance record per glacier therefore fit a precipitation
//! factor to an observed glacier change: Huss and Hock (2015, Front. Earth Sci. 3, 54, section 4.1.2)
//! change the precipitation factor first (range 0.8 to 2.0), before the melt factors and the
//! temperature. Here the observed change is the glacier area of a later inventory, per group of outlines
//! (a mountain range, or a single glacier).
//!
//! [`fit`] finds the factor of every group by bisection, all groups in the same model run, because
//! glaciers do not interact. The modelled area grows with the factor. A group whose target lies outside the
//! areas at the bounds takes the bound. A glacier whose outline did not change between the inventories has kept its
//! area with every factor from some value on; it takes the smallest of them, the balance that just holds the
//! outline, not the largest, with which its ice would grow without limit under the same outline.
//!
//! The factor is applied to all precipitation on the band ([`crate::glacier::GlacierBand`]'s
//! `precipitation_factor`); the water it adds leaves the glacier as melt or stays as ice, so the basin's
//! precipitation total contains it.

/// Range of the precipitation factor (Huss and Hock 2015, section 4.1.2).
pub const FACTOR_RANGE: (f64, f64) = (0.8, 2.0);

/// Relative difference below which a modelled value has reached its target.
const SAME: f64 = 1e-9;

/// Factors per group, with the modelled value they give.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub factor: Vec<f64>,
    pub modelled: Vec<f64>,
}

/// Factor of every group for which `run(factors)` gives the `target` of the group; `run` returns one
/// value per group that does not fall with the group's factor, and the smallest factor is taken where several
/// give the target. `steps` bisections after the two bounds.
pub fn fit(
    target: &[f64],
    (low, high): (f64, f64),
    steps: usize,
    mut run: impl FnMut(&[f64]) -> Result<Vec<f64>, String>,
) -> Result<Fit, String> {
    let n = target.len();
    // Sums of areas reach an equal target only within rounding.
    let short = |value: f64, target: f64| value < target - SAME * target.abs();
    let (at_low, at_high) = (run(&vec![low; n])?, run(&vec![high; n])?);
    let (mut lo, mut hi) = (vec![low; n], vec![high; n]);
    for g in 0..n {
        if at_low[g] >= target[g] {
            hi[g] = low;
        } else if short(at_high[g], target[g]) {
            lo[g] = high;
        }
    }
    let middle = |lo: &[f64], hi: &[f64]| -> Vec<f64> {
        lo.iter().zip(hi).map(|(a, b)| 0.5 * (a + b)).collect()
    };
    for _ in 0..steps {
        let x = middle(&lo, &hi);
        for (g, v) in run(&x)?.into_iter().enumerate() {
            if short(v, target[g]) {
                lo[g] = x[g];
            } else {
                hi[g] = x[g];
            }
        }
    }
    let factor = middle(&lo, &hi);
    let modelled = run(&factor)?;
    Ok(Fit { factor, modelled })
}

/// One observation of a group: the value and its standard error (measurement and model).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Observation {
    pub value: f64,
    pub error: f64,
}

/// Factor of every group from several observations and a prior, for glaciers whose one outline says little: the
/// factor that minimises `sum ((modelled - value) / error)^2 + ((ln x - ln m) / spread)^2`, the maximum of the posterior
/// for normal errors. `observed[k][g]` is observation `k` of group `g` (`None`: not measured), `run(factors)` returns the
/// modelled values in the same order. The model runs on `points` factors between the bounds, evenly spaced in
/// the logarithm, and is linear in between. The centre `m` of the prior is the median over the groups of
/// the factors without a prior. `modelled` of the result is observation 0.
pub fn fit_several(
    observed: &[Vec<Option<Observation>>],
    (low, high): (f64, f64),
    points: usize,
    spread: f64,
    mut run: impl FnMut(&[f64]) -> Result<Vec<Vec<f64>>, String>,
) -> Result<Fit, String> {
    const FINE: usize = 50;
    let n = observed.first().map_or(0, Vec::len);
    let points = points.max(2);
    let step = (high / low).ln() / (points - 1) as f64;
    let runs = (0..points)
        .map(|p| run(&vec![low * (step * p as f64).exp(); n]))
        .collect::<Result<Vec<_>, _>>()?;
    let best = |g: usize, centre: Option<f64>| -> f64 {
        let cost = |i: usize| -> f64 {
            let (p, part) = (
                (i / FINE).min(points - 2),
                i as f64 / FINE as f64 - (i / FINE).min(points - 2) as f64,
            );
            let misfit: f64 = observed
                .iter()
                .enumerate()
                .filter_map(|(k, o)| o[g].map(|o| (k, o)))
                .map(|(k, o)| {
                    let (a, b) = (runs[p][k][g], runs[p + 1][k][g]);
                    ((a + (b - a) * part - o.value) / o.error).powi(2)
                })
                .sum();
            let x = low.ln() + step * i as f64 / FINE as f64;
            misfit + centre.map_or(0.0, |m| ((x - m) / spread).powi(2))
        };
        // Equal costs take the smaller factor, as in [`fit`].
        let i = (0..=(points - 1) * FINE)
            .min_by(|&a, &b| cost(a).total_cmp(&cost(b)))
            .unwrap_or(0);
        low.ln() + step * i as f64 / FINE as f64
    };
    let mut free: Vec<f64> = (0..n).map(|g| best(g, None)).collect();
    free.sort_by(f64::total_cmp);
    let centre = free.get(n / 2).copied();
    let factor: Vec<f64> = (0..n).map(|g| best(g, centre).exp()).collect();
    let modelled = run(&factor)?.into_iter().next().unwrap_or_default();
    Ok(Fit { factor, modelled })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_observations_meet_where_their_errors_say_and_the_prior_fills_the_gaps() {
        let o = |value: f64, error: f64| Some(Observation { value, error });
        // Two observations of the factor itself that disagree (1.2 and 1.6, the first twice as certain), a group
        // that agrees, and two without any.
        let observed = vec![
            vec![o(1.2, 0.001), o(1.3, 0.001), None, None, o(1.3, 0.001)],
            vec![o(1.6, 0.002), None, None, None, None],
        ];
        let f = fit_several(&observed, (0.8, 2.0), 13, 0.18, |x| {
            Ok(vec![x.to_vec(), x.to_vec()])
        })
        .unwrap();
        // Weighted mean (4 * 1.2 + 1.6) / 5.
        assert!((f.factor[0] - 1.28).abs() < 0.003, "{:?}", f.factor);
        assert!((f.factor[1] - 1.3).abs() < 0.003);
        // Without an observation the fit without a prior takes the lower bound, so the median is 1.28.
        assert!((f.factor[2] - f.factor[0]).abs() < 0.003);
        assert!((f.modelled[4] - 1.3).abs() < 0.003);
    }

    #[test]
    fn every_group_gets_its_own_factor_inside_the_range() {
        let slope = [10.0, 20.0, 5.0, 5.0];
        let target = [12.0, 30.0, 1.0, 50.0];
        let f = fit(&target, FACTOR_RANGE, 30, |x| {
            Ok(x.iter().zip(slope).map(|(x, s)| x * s).collect())
        })
        .unwrap();
        for (a, b) in f.factor.iter().zip([1.2, 1.5, 0.8, 2.0]) {
            assert!((a - b).abs() < 1e-6, "{:?}", f.factor);
        }
        assert!((f.modelled[1] - 30.0).abs() < 1e-5);
    }

    #[test]
    fn an_unchanged_outline_takes_the_smallest_factor_that_keeps_it() {
        // The area saturates at the surveyed 3 km2 from a factor of 1.3 on.
        let f = fit(&[3.0], FACTOR_RANGE, 30, |x| {
            Ok(x.iter().map(|x| (x * 3.0 / 1.3).min(3.0 - 1e-12)).collect())
        })
        .unwrap();
        assert!((f.factor[0] - 1.3).abs() < 1e-5, "{:?}", f.factor);
    }
}
