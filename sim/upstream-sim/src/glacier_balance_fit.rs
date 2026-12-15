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
//! areas at the bounds takes the bound.
//!
//! The factor is applied to all precipitation on the band ([`crate::glacier::GlacierBand`]'s
//! `precipitation_factor`); the water it adds leaves the glacier as melt or stays as ice, so the basin's
//! precipitation total contains it.

/// Range of the precipitation factor (Huss and Hock 2015, section 4.1.2).
pub const FACTOR_RANGE: (f64, f64) = (0.8, 2.0);

/// Factors per group, with the modelled value they give.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub factor: Vec<f64>,
    pub modelled: Vec<f64>,
}

/// Factor of every group for which `run(factors)` gives the `target` of the group; `run` returns one
/// value per group that does not fall with the group's factor. `steps` bisections after the two bounds.
pub fn fit(
    target: &[f64],
    (low, high): (f64, f64),
    steps: usize,
    mut run: impl FnMut(&[f64]) -> Result<Vec<f64>, String>,
) -> Result<Fit, String> {
    let n = target.len();
    let (at_low, at_high) = (run(&vec![low; n])?, run(&vec![high; n])?);
    let (mut lo, mut hi) = (vec![low; n], vec![high; n]);
    for g in 0..n {
        if at_low[g] >= target[g] {
            hi[g] = low;
        } else if at_high[g] <= target[g] {
            lo[g] = high;
        }
    }
    let middle = |lo: &[f64], hi: &[f64]| -> Vec<f64> {
        lo.iter().zip(hi).map(|(a, b)| 0.5 * (a + b)).collect()
    };
    for _ in 0..steps {
        let x = middle(&lo, &hi);
        for (g, v) in run(&x)?.into_iter().enumerate() {
            if v < target[g] {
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
