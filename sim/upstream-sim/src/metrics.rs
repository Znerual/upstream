//! Goodness-of-fit measures for simulated against observed series.
//!
//! - Nash-Sutcliffe efficiency (Nash and Sutcliffe 1970, Journal of Hydrology 10, 282-290).
//! - Kling-Gupta efficiency (Gupta et al. 2009, Journal of Hydrology 377, 80-91, eq. 9).
//!
//! Pairs where either value is not finite are skipped, so gaps in the record can be
//! passed as `f64::NAN`.

fn pairs<'a>(sim: &'a [f64], obs: &'a [f64]) -> impl Iterator<Item = (f64, f64)> + 'a {
    assert_eq!(sim.len(), obs.len(), "series lengths differ");
    sim.iter()
        .zip(obs)
        .map(|(&s, &o)| (s, o))
        .filter(|(s, o)| s.is_finite() && o.is_finite())
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = values.fold((0.0, 0usize), |(s, n), v| (s + v, n + 1));
    sum / n as f64
}

/// Nash-Sutcliffe efficiency: 1 is perfect, 0 is no better than the observed mean.
pub fn nse(sim: &[f64], obs: &[f64]) -> f64 {
    let obs_mean = mean(pairs(sim, obs).map(|(_, o)| o));
    let (err, var) = pairs(sim, obs).fold((0.0, 0.0), |(e, v), (s, o)| {
        (e + (s - o).powi(2), v + (o - obs_mean).powi(2))
    });
    1.0 - err / var
}

/// Components of the Kling-Gupta efficiency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kge {
    pub kge: f64,
    /// Linear correlation coefficient.
    pub r: f64,
    /// Ratio of simulated to observed standard deviation.
    pub alpha: f64,
    /// Ratio of simulated to observed mean.
    pub beta: f64,
}

/// Kling-Gupta efficiency with its components.
pub fn kge(sim: &[f64], obs: &[f64]) -> Kge {
    let sim_mean = mean(pairs(sim, obs).map(|(s, _)| s));
    let obs_mean = mean(pairs(sim, obs).map(|(_, o)| o));
    let (cov, var_s, var_o) = pairs(sim, obs).fold((0.0, 0.0, 0.0), |(c, vs, vo), (s, o)| {
        let (ds, d_o) = (s - sim_mean, o - obs_mean);
        (c + ds * d_o, vs + ds * ds, vo + d_o * d_o)
    });
    let r = cov / (var_s * var_o).sqrt();
    let alpha = (var_s / var_o).sqrt();
    let beta = sim_mean / obs_mean;
    let kge = 1.0 - ((r - 1.0).powi(2) + (alpha - 1.0).powi(2) + (beta - 1.0).powi(2)).sqrt();
    Kge {
        kge,
        r,
        alpha,
        beta,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OBS: [f64; 6] = [1.0, 3.0, 2.0, 5.0, 4.0, 6.0];

    #[test]
    fn perfect_simulation_scores_one() {
        assert!((nse(&OBS, &OBS) - 1.0).abs() < 1e-12);
        let k = kge(&OBS, &OBS);
        assert!((k.kge - 1.0).abs() < 1e-12 && (k.r - 1.0).abs() < 1e-12);
    }

    #[test]
    fn observed_mean_scores_zero_nse() {
        let m = OBS.iter().sum::<f64>() / OBS.len() as f64;
        assert!(nse(&[m; 6], &OBS).abs() < 1e-12);
    }

    #[test]
    fn kge_components_detect_bias_and_variability() {
        let doubled: Vec<f64> = OBS.iter().map(|v| 2.0 * v).collect();
        let k = kge(&doubled, &OBS);
        assert!((k.beta - 2.0).abs() < 1e-12);
        assert!((k.alpha - 2.0).abs() < 1e-12);
        assert!((k.r - 1.0).abs() < 1e-12);
        assert!((k.kge - (1.0 - 2.0f64.sqrt())).abs() < 1e-12);
    }

    #[test]
    fn gaps_are_skipped() {
        let mut obs = OBS.to_vec();
        obs.push(f64::NAN);
        let mut sim = OBS.to_vec();
        sim.push(100.0);
        assert!((nse(&sim, &obs) - 1.0).abs() < 1e-12);
    }
}
