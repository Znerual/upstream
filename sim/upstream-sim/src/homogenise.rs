//! Relative homogenisation of gridded precipitation against a reference station
//! (`docs/modules/snow-glacier.md`, "Homogenised precipitation").
//!
//! Gridded daily precipitation built from a station network that changed over time can carry
//! steps: where high stations were added, the grid of the years before is too dry up there. The
//! test series of a unit is the ratio of its precipitation to that of a homogeneous reference
//! station nearby, summed per hydrological year (October to September); the climate cancels in
//! the ratio, a step in it is a change of the network.
//!
//! - **Detection**: the standard normal homogeneity test of Alexandersson (1986, Journal of
//!   Climatology 6, 661-675) on the standardised ratio series `z`: `T(k) = k mean(z_1..k)^2 +
//!   (n - k) mean(z_k+1..n)^2`, the break after the year that maximises `T`; it is significant when
//!   the maximum exceeds the 95 % quantile of the maximum under the null hypothesis, found here by
//!   simulation of independent normal series of the same length ([`snht_critical`]). Several
//!   steps (a network that grew in stages) are found by binary segmentation ([`breaks`]): the
//!   test is repeated on both parts of a significant break, each part with the critical value of
//!   its own length; no part shorter than [`MIN_SEGMENT`] years.
//! - **Adjustment**: the ratio method (Peterson et al. 1998, International Journal of Climatology
//!   18, 1493-1517, section 5): every day of a segment before the last break is multiplied by
//!   `mean(ratio of the last segment) / mean(ratio of its segment)` of its half-year (October to
//!   March, April to September), so that the unit keeps the climate of the reference and the
//!   level of the recent network.
//!
//! Units: precipitation in mm; days as day numbers of [`crate::weather::calendar`].

use crate::calibrate::Rng;

/// Result of the test on one series.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snht {
    /// Number of values before the break (the break lies after index `k - 1`).
    pub k: usize,
    /// The test statistic at the break.
    pub t: f64,
}

/// Shortest segment on either side of a break, values (years): the test is unstable at the
/// ends of a series, where a few years can make a break (the usual restriction of the search).
pub const MIN_SEGMENT: usize = 5;

/// Alexandersson's statistic of `x` (at least `2 MIN_SEGMENT` values): the most likely single
/// break with at least [`MIN_SEGMENT`] values on each side.
pub fn snht(x: &[f64]) -> Option<Snht> {
    let n = x.len();
    if n < 2 * MIN_SEGMENT {
        return None;
    }
    let mean = x.iter().sum::<f64>() / n as f64;
    let sd = (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt();
    // A constant series (to rounding) has no break.
    if sd <= 1e-9 * mean.abs().max(1e-12) {
        return None;
    }
    let z: Vec<f64> = x.iter().map(|v| (v - mean) / sd).collect();
    let total: f64 = z.iter().sum();
    let mut best = Snht {
        k: MIN_SEGMENT,
        t: f64::MIN,
    };
    let mut head = 0.0;
    for k in 1..n {
        head += z[k - 1];
        if k < MIN_SEGMENT || n - k < MIN_SEGMENT {
            continue;
        }
        let tail = total - head;
        let t = head * head / k as f64 + tail * tail / (n - k) as f64;
        if t > best.t {
            best = Snht { k, t };
        }
    }
    Some(best)
}

/// The `q` quantile of the SNHT maximum for `n` independent standard normal values, from
/// `runs` simulated series (deterministic in `seed`).
pub fn snht_critical(n: usize, q: f64, runs: usize, seed: u64) -> f64 {
    let mut rng = Rng::new(seed);
    let mut maxima: Vec<f64> = (0..runs)
        .filter_map(|_| {
            let x: Vec<f64> = (0..n).map(|_| rng.normal()).collect();
            snht(&x).map(|s| s.t)
        })
        .collect();
    maxima.sort_by(f64::total_cmp);
    let i = ((maxima.len() as f64 * q) as usize).min(maxima.len().saturating_sub(1));
    maxima.get(i).copied().unwrap_or(f64::INFINITY)
}

/// Half-year of a month (1 to 12): 0 for October to March, 1 for April to September.
pub fn half_year(month: u32) -> usize {
    usize::from((4..=9).contains(&month))
}

/// Hydrological year (October to September) of a date, named by its September.
pub fn hydro_year(year: i64, month: u32) -> i64 {
    year + i64::from(month >= 10)
}

/// Breaks of a series by binary segmentation: the SNHT break of the series if significant, then
/// the same in each of the two parts (binary segmentation, Scott and Knott 1974, Biometrics 30,
/// 507-512). Each break is the index of the first value after it; sorted.
pub fn breaks(x: &[f64], critical: &dyn Fn(usize) -> f64) -> Vec<usize> {
    fn split(x: &[f64], offset: usize, critical: &dyn Fn(usize) -> f64, out: &mut Vec<usize>) {
        let n = x.len();
        if n < 2 * MIN_SEGMENT {
            return;
        }
        let Some(test) = snht(x) else { return };
        if test.t <= critical(n) {
            return;
        }
        out.push(offset + test.k);
        split(&x[..test.k], offset, critical, out);
        split(&x[test.k..], offset + test.k, critical, out);
    }
    let mut out = Vec::new();
    split(x, 0, critical, &mut out);
    out.sort_unstable();
    out
}

/// Homogenisation of one unit against the reference.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitAdjustment {
    /// The test on the whole annual ratio series.
    pub test: Option<Snht>,
    /// Segments before the last break: (first hydrological year of the next segment, factors per
    /// half-year applied to the years before it and after the previous break), oldest first.
    /// Empty: homogeneous.
    pub segments: Vec<(i64, [f64; 2])>,
}

impl UnitAdjustment {
    /// The factors of the days of hydrological year `y`, half-year `h` (1 after the last break).
    pub fn factor(&self, y: i64, h: usize) -> f64 {
        self.segments
            .iter()
            .find(|(until, _)| y < *until)
            .map_or(1.0, |(_, f)| f[h])
    }

    /// First hydrological year after the last break.
    pub fn last_break(&self) -> Option<i64> {
        self.segments.last().map(|s| s.0)
    }
}

/// Tests and adjusts one unit. `dates` are (year, month) of the days, `unit` and `reference`
/// their precipitation (the reference `NaN` where missing). Hydrological years with less than
/// 330 reference days are left out of the ratio series; `critical(n)` is the significance level
/// of the test for `n` years ([`snht_critical`]); breaks from `last_break_year` on are dropped
/// (their segments merge with the last one). Every segment is scaled to the level of the most recent one by the ratio method.
pub fn adjust_unit(
    dates: &[(i64, u32)],
    unit: &[f64],
    reference: &[f64],
    critical: &dyn Fn(usize) -> f64,
    last_break_year: i64,
) -> UnitAdjustment {
    use std::collections::BTreeMap;
    // year -> [unit sum, reference sum, days] per half-year and in total.
    let mut sums: BTreeMap<i64, [[f64; 3]; 3]> = BTreeMap::new();
    for ((&(y, m), &p), &r) in dates.iter().zip(unit).zip(reference) {
        if !r.is_finite() || !p.is_finite() {
            continue;
        }
        let e = sums.entry(hydro_year(y, m)).or_insert([[0.0; 3]; 3]);
        for slot in [half_year(m), 2] {
            e[slot][0] += p;
            e[slot][1] += r;
            e[slot][2] += 1.0;
        }
    }
    let years: Vec<(i64, [[f64; 3]; 3])> = sums
        .into_iter()
        .filter(|(_, s)| s[2][2] >= 330.0 && s[2][1] > 0.0)
        .collect();
    let ratio: Vec<f64> = years.iter().map(|(_, s)| s[2][0] / s[2][1]).collect();
    let test = snht(&ratio);
    let cuts: Vec<usize> = breaks(&ratio, critical)
        .into_iter()
        .filter(|&k| years[k].0 < last_break_year)
        .collect();
    if cuts.is_empty() {
        return UnitAdjustment {
            test,
            segments: Vec::new(),
        };
    }
    let mean = |part: &[(i64, [[f64; 3]; 3])], h: usize| {
        let (p, r) = part
            .iter()
            .fold((0.0, 0.0), |a, (_, s)| (a.0 + s[h][0], a.1 + s[h][1]));
        if r > 0.0 { p / r } else { f64::NAN }
    };
    let last = &years[*cuts.last().unwrap()..];
    let mut bounds = vec![0];
    bounds.extend(&cuts);
    let segments = bounds
        .windows(2)
        .map(|w| {
            let part = &years[w[0]..w[1]];
            let f = std::array::from_fn(|h| {
                let (before, after) = (mean(part, h), mean(last, h));
                if before > 0.0 && after.is_finite() {
                    after / before
                } else {
                    1.0
                }
            });
            (years[w[1]].0, f)
        })
        .collect();
    UnitAdjustment { test, segments }
}

/// Multiplies the precipitation of every day before the unit's last break by the factor of its
/// segment and half-year (days before the first tested year take the oldest segment's factors).
pub fn apply(dates: &[(i64, u32)], precipitation: &mut [f64], adj: &UnitAdjustment) {
    if adj.segments.is_empty() {
        return;
    }
    for (&(y, m), p) in dates.iter().zip(precipitation.iter_mut()) {
        *p *= adj.factor(hydro_year(y, m), half_year(m));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days(first_year: i64, years: i64) -> Vec<(i64, u32)> {
        let mut d = Vec::new();
        for y in first_year..first_year + years {
            for m in 1..=12u32 {
                for _ in 0..30 {
                    d.push((y, m));
                }
            }
        }
        d
    }

    #[test]
    fn snht_finds_a_step_and_its_critical_value_matches_alexandersson() {
        let mut rng = Rng::new(3);
        let x: Vec<f64> = (0..60)
            .map(|i| if i < 20 { 0.75 } else { 1.12 } + 0.05 * rng.normal())
            .collect();
        let s = snht(&x).unwrap();
        assert_eq!(s.k, 20);
        // Alexandersson (1986) tabulates about 8.5 to 9 for 50 to 70 values at the 95 % level.
        let c = snht_critical(60, 0.95, 4000, 1);
        assert!(c > 7.5 && c < 10.0, "{c}");
        assert!(s.t > c);
        // A homogeneous series rarely passes.
        let flat: Vec<f64> = (0..60).map(|_| 1.0 + 0.05 * rng.normal()).collect();
        assert!(snht(&flat).unwrap().t < 3.0 * c);
    }

    /// A grid 30 % too dry in winter and 10 % in summer before 1978, against a reference with a
    /// trend: the adjustment restores the level, keeps the reference's climate, and leaves a
    /// homogeneous unit alone.
    #[test]
    fn the_ratio_method_removes_the_step_and_keeps_the_climate() {
        let d = days(1961, 63);
        let mut rng = Rng::new(7);
        let reference: Vec<f64> = d
            .iter()
            .map(|&(y, _)| (2.0 + 0.01 * (y - 1961) as f64) * (1.0 + 0.3 * rng.normal()).max(0.0))
            .collect();
        let truth: Vec<f64> = reference.iter().map(|r| 1.1 * r).collect();
        let grid: Vec<f64> = d
            .iter()
            .zip(&truth)
            .map(|(&(y, m), t)| {
                if hydro_year(y, m) < 1978 {
                    t * if half_year(m) == 0 { 0.7 } else { 0.9 }
                } else {
                    *t
                }
            })
            .collect();
        let crit = |n: usize| snht_critical(n, 0.95, 2000, 1);
        let adj = adjust_unit(&d, &grid, &reference, &crit, 2000);
        assert_eq!(adj.last_break(), Some(1978));
        assert_eq!(adj.segments.len(), 1, "{:?}", adj.segments);
        let f = adj.segments[0].1;
        assert!((f[0] - 1.0 / 0.7).abs() < 0.01, "{f:?}");
        assert!((f[1] - 1.0 / 0.9).abs() < 0.01, "{f:?}");
        let mut fixed = grid.clone();
        apply(&d, &mut fixed, &adj);
        let err: f64 = fixed
            .iter()
            .zip(&truth)
            .map(|(a, b)| (a - b).abs())
            .sum::<f64>()
            / truth.iter().sum::<f64>();
        assert!(err < 0.01, "{err}");
        // The homogeneous truth itself is not touched.
        let none = adjust_unit(&d, &truth, &reference, &crit, 2000);
        assert!(none.segments.is_empty());
        assert_eq!(none.factor(1965, 0), 1.0);
    }

    /// Two steps (a network growing in two stages): both are found and every segment is brought
    /// to the level of the last; a break from `last_break_year` on is dropped.
    #[test]
    fn binary_segmentation_finds_two_steps() {
        let d = days(1961, 63);
        let mut rng = Rng::new(11);
        let reference: Vec<f64> = d
            .iter()
            .map(|_| 2.0 * (1.0 + 0.3 * rng.normal()).max(0.0))
            .collect();
        let level = |y: i64| {
            if y < 1968 {
                0.6
            } else if y < 1979 {
                0.8
            } else {
                1.0
            }
        };
        let grid: Vec<f64> = d
            .iter()
            .zip(&reference)
            .map(|(&(y, m), r)| r * level(hydro_year(y, m)))
            .collect();
        let crit = |n: usize| snht_critical(n, 0.95, 2000, 1);
        let adj = adjust_unit(&d, &grid, &reference, &crit, 2000);
        let years: Vec<i64> = adj.segments.iter().map(|s| s.0).collect();
        assert_eq!(years, vec![1968, 1979], "{:?}", adj.segments);
        assert!((adj.factor(1965, 0) - 1.0 / 0.6).abs() < 0.01);
        assert!((adj.factor(1970, 1) - 1.0 / 0.8).abs() < 0.01);
        assert_eq!(adj.factor(1990, 0), 1.0);
        // Dropping breaks from 1975 on keeps the first step alone.
        let early = adjust_unit(&d, &grid, &reference, &crit, 1975);
        assert_eq!(early.last_break(), Some(1968));
    }
}
