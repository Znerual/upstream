//! New building land (`docs/modules/zoning.md`, section 6): the yearly land take of the country
//! from the growth of its households, and its allocation to the units by a suitability rule fitted
//! on the CORINE growth of the built-up area.
//!
//! **Allocation.** Unit `u` of area `A_u` receives the share `A_u exp(beta . x_u) / sum` of the
//! country's new built-up area, with the features `x_u`:
//!
//! 1. `ln(b_u + 0.002)`, `b_u` the built-up share of the unit (existing settlement: towns grow at
//!    their edges);
//! 2. `ln(1 + d_u)`, `d_u` the people per km2 (demand and access: roads and services follow the
//!    people);
//! 3. the relief `(h_mean - h_outlet) / sqrt(A_u)` in km per km (steep units have little flat
//!    land);
//! 4. the share of the unit's people in the 100-year flood zone (valley floors).
//!
//! `beta` is fitted by maximum likelihood (a multinomial model of the growth with the unit areas as
//! exposure) on one period of the record and checked on the next.

/// Number of features of the allocation.
pub const FEATURES: usize = 4;

/// Names of the features, in order.
pub const FEATURE_NAMES: [&str; FEATURES] =
    ["ln_built_share", "ln_density", "relief", "flood_share"];

/// What the allocation knows of a unit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitLand {
    pub area_km2: f64,
    pub built_km2: f64,
    pub people: f64,
    /// Mean elevation above the outlet over the square root of the area, km per km.
    pub relief: f64,
    /// Share of the people in the 100-year flood zone, 0 to 1.
    pub flood_share: f64,
}

/// Features of a unit (module docs).
pub fn features(u: &UnitLand) -> [f64; FEATURES] {
    let a = u.area_km2.max(1e-9);
    [
        ((u.built_km2 / a).clamp(0.0, 1.0) + 0.002).ln(),
        (1.0 + u.people.max(0.0) / a).ln(),
        u.relief.max(0.0),
        u.flood_share.clamp(0.0, 1.0),
    ]
}

/// Shares (summing to 1 over the units with `eligible`) of new built-up area by the rule `beta`.
pub fn shares(units: &[UnitLand], beta: &[f64; FEATURES], eligible: &[bool]) -> Vec<f64> {
    let logits: Vec<Option<f64>> = units
        .iter()
        .enumerate()
        .map(|(i, u)| {
            (eligible.get(i).copied().unwrap_or(true) && u.area_km2 > 0.0).then(|| {
                let x = features(u);
                u.area_km2.ln() + beta.iter().zip(&x).map(|(b, v)| b * v).sum::<f64>()
            })
        })
        .collect();
    let top = logits
        .iter()
        .flatten()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let w: Vec<f64> = logits
        .iter()
        .map(|l| l.map_or(0.0, |l| (l - top).exp()))
        .collect();
    let sum: f64 = w.iter().sum();
    if sum > 0.0 {
        w.iter().map(|x| x / sum).collect()
    } else {
        w
    }
}

/// Fits `beta` to the observed growth of the built-up area per unit (km2, negative growth counts
/// as none) by Newton's method on the multinomial log-likelihood.
pub fn fit(units: &[UnitLand], growth_km2: &[f64], eligible: &[bool]) -> [f64; FEATURES] {
    let g: Vec<f64> = growth_km2.iter().map(|x| x.max(0.0)).collect();
    let total: f64 = g
        .iter()
        .enumerate()
        .filter(|(i, _)| eligible.get(*i).copied().unwrap_or(true))
        .map(|(_, x)| x)
        .sum();
    let mut beta = [0.0; FEATURES];
    if total <= 0.0 {
        return beta;
    }
    let xs: Vec<[f64; FEATURES]> = units.iter().map(features).collect();
    for _ in 0..50 {
        let p = shares(units, &beta, eligible);
        let mut mean = [0.0; FEATURES];
        for (pi, x) in p.iter().zip(&xs) {
            for k in 0..FEATURES {
                mean[k] += pi * x[k];
            }
        }
        let mut grad = [0.0; FEATURES];
        let mut hess = [[0.0; FEATURES]; FEATURES];
        for (i, x) in xs.iter().enumerate() {
            if !eligible.get(i).copied().unwrap_or(true) || units[i].area_km2 <= 0.0 {
                continue;
            }
            let d: Vec<f64> = (0..FEATURES).map(|k| x[k] - mean[k]).collect();
            for a in 0..FEATURES {
                grad[a] += g[i] * d[a];
                for b in 0..FEATURES {
                    hess[a][b] += total * p[i] * d[a] * d[b];
                }
            }
        }
        // grad of sum g ln p = sum g (x - mean); the Hessian is -total * cov_p(x).
        let Some(step) = solve(hess, grad) else {
            break;
        };
        let mut change = 0.0f64;
        for k in 0..FEATURES {
            beta[k] += step[k];
            change = change.max(step[k].abs());
        }
        if change < 1e-10 {
            break;
        }
    }
    beta
}

/// Solves `m x = v` by Gaussian elimination with pivoting (`None` when singular).
fn solve(mut m: [[f64; FEATURES]; FEATURES], mut v: [f64; FEATURES]) -> Option<[f64; FEATURES]> {
    for c in 0..FEATURES {
        let p = (c..FEATURES).max_by(|a, b| m[*a][c].abs().total_cmp(&m[*b][c].abs()))?;
        if m[p][c].abs() < 1e-12 {
            return None;
        }
        m.swap(c, p);
        v.swap(c, p);
        for r in 0..FEATURES {
            if r != c {
                let f = m[r][c] / m[c][c];
                let pivot = m[c];
                for (x, y) in m[r].iter_mut().zip(pivot).skip(c) {
                    *x -= f * y;
                }
                v[r] -= f * v[c];
            }
        }
    }
    Some(std::array::from_fn(|k| v[k] / m[k][k]))
}

/// How well predicted shares of the growth match the observed growth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    /// Coefficient of determination of the shares of the growth per unit.
    pub r2: f64,
    /// Pearson correlation of the shares.
    pub correlation: f64,
    /// Share of the observed growth in the tenth of the units that the rule ranks highest.
    pub top_tenth: f64,
}

/// Compares predicted shares with the observed growth (km2; negative counts as none).
pub fn check(predicted: &[f64], growth_km2: &[f64], eligible: &[bool]) -> Check {
    let idx: Vec<usize> = (0..predicted.len())
        .filter(|i| eligible.get(*i).copied().unwrap_or(true))
        .collect();
    let total: f64 = idx.iter().map(|&i| growth_km2[i].max(0.0)).sum();
    let obs: Vec<f64> = idx
        .iter()
        .map(|&i| growth_km2[i].max(0.0) / total.max(1e-12))
        .collect();
    let pre: Vec<f64> = idx.iter().map(|&i| predicted[i]).collect();
    let n = obs.len() as f64;
    let (mo, mp) = (obs.iter().sum::<f64>() / n, pre.iter().sum::<f64>() / n);
    let (mut sxy, mut sxx, mut syy, mut sse) = (0.0, 0.0, 0.0, 0.0);
    for (o, p) in obs.iter().zip(&pre) {
        sxy += (o - mo) * (p - mp);
        sxx += (p - mp) * (p - mp);
        syy += (o - mo) * (o - mo);
        sse += (o - p) * (o - p);
    }
    let mut order: Vec<usize> = (0..obs.len()).collect();
    order.sort_by(|a, b| pre[*b].total_cmp(&pre[*a]));
    let top = (obs.len() / 10).max(1);
    Check {
        r2: 1.0 - sse / syy.max(1e-300),
        correlation: sxy / (sxx * syy).sqrt().max(1e-300),
        top_tenth: order.iter().take(top).map(|&i| obs[i]).sum(),
    }
}

/// Households of `people` at the mean household size of `year` (linear between the points of
/// `sizes`, held outside).
pub fn households(people: f64, year: f64, sizes: &[(f64, f64)]) -> f64 {
    let size = interpolate(sizes, year).unwrap_or(1.0).max(0.5);
    people / size
}

/// Linear interpolation in `(x, y)` points sorted by `x`, held outside.
pub fn interpolate(points: &[(f64, f64)], x: f64) -> Option<f64> {
    let (first, last) = (points.first()?, points.last()?);
    if x <= first.0 {
        return Some(first.1);
    }
    if x >= last.0 {
        return Some(last.1);
    }
    let k = points.iter().position(|p| p.0 >= x)?;
    let (a, b) = (points[k - 1], points[k]);
    Some(a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(area: f64, built: f64, people: f64, relief: f64, flood: f64) -> UnitLand {
        UnitLand {
            area_km2: area,
            built_km2: built,
            people,
            relief,
            flood_share: flood,
        }
    }

    #[test]
    fn zero_rule_allocates_by_area() {
        let u = [
            unit(10.0, 1.0, 100.0, 0.1, 0.0),
            unit(30.0, 1.0, 100.0, 0.1, 0.0),
        ];
        let s = shares(&u, &[0.0; FEATURES], &[true, true]);
        assert!((s[0] - 0.25).abs() < 1e-12 && (s[1] - 0.75).abs() < 1e-12);
        // An ineligible unit gets nothing.
        let s = shares(&u, &[0.0; FEATURES], &[true, false]);
        assert_eq!(s, vec![1.0, 0.0]);
    }

    /// Growth drawn from a known rule gives the rule back.
    #[test]
    fn the_fit_recovers_a_known_rule() {
        let truth = [0.8, 0.3, -2.0, 1.5];
        let units: Vec<UnitLand> = (0..200)
            .map(|i| {
                let f = f64::from(i);
                unit(
                    5.0 + (f * 7.3) % 40.0,
                    0.1 + (f * 3.1) % 4.0,
                    50.0 + (f * 97.0) % 5000.0,
                    (f * 0.37) % 1.2,
                    (f * 0.013) % 0.3,
                )
            })
            .collect();
        let all = vec![true; units.len()];
        let p = shares(&units, &truth, &all);
        let growth: Vec<f64> = p.iter().map(|x| 1000.0 * x).collect();
        let beta = fit(&units, &growth, &all);
        for k in 0..FEATURES {
            assert!((beta[k] - truth[k]).abs() < 1e-6, "{beta:?}");
        }
        let c = check(&shares(&units, &beta, &all), &growth, &all);
        assert!(c.r2 > 0.999999 && c.correlation > 0.999999);
    }

    #[test]
    fn households_follow_the_size() {
        let sizes = [(2024.0, 2.21), (2050.0, 2.04)];
        assert!((households(2.21e6, 2000.0, &sizes) - 1.0e6).abs() < 1e-6);
        assert!((households(2.04e6, 2060.0, &sizes) - 1.0e6).abs() < 1e-6);
        let mid = households(1.0e6, 2037.0, &sizes);
        assert!(mid > 1.0e6 / 2.21 && mid < 1.0e6 / 2.04);
    }
}
