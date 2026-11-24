//! Population per unit catchment and year from gridded epochs and municipal totals.
//!
//! Inputs (all prepared offline, see `pipeline/export_population.py`):
//! - gridded population counts (persons per cell) for a few epochs, for example one raster
//!   every five years from a global population grid;
//! - a zone raster (municipality index of every cell);
//! - the whole-zone total of each epoch grid (also for the part of a zone outside the raster);
//! - a table of observed zone populations at known times (censuses, registers).
//!
//! Method (documented, no forecast):
//! 1. Time `t` lies between two epochs; the unscaled cell value is the linear blend
//!    `(1 - w) * lower + w * upper` with `w = (t - e0) / (e1 - e0)`; outside the first and last
//!    epoch the nearest epoch is used (`w` is 0 or 1).
//! 2. The zone total of the blended grid is the same blend of the epoch totals.
//! 3. The observed zone population at `t` comes from [`interpolate`] (linear in time between
//!    the observations, constant before the first one) and, beyond the last observation,
//!    optionally from a scenario index ([`scenario_value`]).
//! 4. Every cell of a zone is multiplied by `observed / blended total` of its zone, so the
//!    zone sums equal the observed population exactly (for zones fully inside the raster) and
//!    the spatial pattern follows the grids. Cells outside every zone keep their blended value.
//!
//! The pattern of the earliest epoch is used for earlier years: settlement growth before then
//! shows up only as a change of the zone totals, not of the distribution inside a zone. The map
//! of settlements back-casts that pattern ([`extent_ratio`], [`core_weights`]: settlements shrink
//! to their densest blocks with a historical built-up extent); the demand tables of the units
//! keep the earliest pattern.
//!
//! Units: persons for counts, years (decimal) for times.

/// Piecewise-linear interpolation of `points` (sorted by increasing x) at `x`.
/// Constant outside the range (the first or last value); exact at every node.
/// Returns `None` for an empty table.
pub fn interpolate(points: &[(f64, f64)], x: f64) -> Option<f64> {
    let (first, last) = (points.first()?, points.last()?);
    if x <= first.0 {
        return Some(first.1);
    }
    if x >= last.0 {
        return Some(last.1);
    }
    let k = points.partition_point(|p| p.0 <= x);
    let (a, b) = (points[k - 1], points[k]);
    Some(a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0))
}

/// Observed value at time `t` with a scenario beyond the last observation: for `t` after the
/// last observation `(t_last, v_last)` the value is `v_last * I(t) / I(t_last)`, where `index`
/// is a scenario table of `(time, relative index)` (for example population relative to a
/// base year, in the same units for all zones). Without an index, or inside the observed
/// range, this equals [`interpolate`]. The index is a user input, not a forecast.
pub fn scenario_value(points: &[(f64, f64)], index: &[(f64, f64)], t: f64) -> Option<f64> {
    let last = points.last()?;
    if t <= last.0 || index.is_empty() {
        return interpolate(points, t);
    }
    let (i_now, i_last) = (interpolate(index, t)?, interpolate(index, last.0)?);
    if i_last <= 0.0 {
        return Some(last.1);
    }
    Some(last.1 * i_now / i_last)
}

/// Position of a time between two epochs: `value = (1 - weight) * epochs[lower] +
/// weight * epochs[upper]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blend {
    pub lower: usize,
    pub upper: usize,
    /// Weight of the upper epoch, in [0, 1].
    pub weight: f64,
}

/// Blend of the epochs (sorted, years) enclosing `t`; nearest epoch outside the range.
/// Panics on an empty epoch list.
pub fn epoch_blend(epochs: &[f64], t: f64) -> Blend {
    assert!(!epochs.is_empty(), "at least one epoch");
    let last = epochs.len() - 1;
    if t <= epochs[0] {
        return Blend {
            lower: 0,
            upper: 0,
            weight: 0.0,
        };
    }
    if t >= epochs[last] {
        return Blend {
            lower: last,
            upper: last,
            weight: 0.0,
        };
    }
    let upper = epochs.partition_point(|&e| e <= t);
    let lower = upper - 1;
    Blend {
        lower,
        upper,
        weight: (t - epochs[lower]) / (epochs[upper] - epochs[lower]),
    }
}

impl Blend {
    /// Blends two values belonging to the lower and upper epoch.
    pub fn apply(&self, lower: f64, upper: f64) -> f64 {
        (1.0 - self.weight) * lower + self.weight * upper
    }
}

/// Scale factor of each zone: `target / raw_total` (0 where the raw total is not positive,
/// since nothing can be distributed over an empty zone).
pub fn zone_factors(target: &[f64], raw_total: &[f64]) -> Vec<f64> {
    assert_eq!(target.len(), raw_total.len(), "one total per zone");
    target
        .iter()
        .zip(raw_total)
        .map(|(&t, &r)| if r > 0.0 { t / r } else { 0.0 })
        .collect()
}

/// Cell values after blending two epoch grids and scaling every zone: persons per cell.
/// `zone[i]` is the zone index of cell `i` (`usize::MAX` or an index beyond `factor`: no zone,
/// factor 1). Non-finite grid values count as 0.
pub fn scaled_cells(
    blend: Blend,
    lower: &[f32],
    upper: &[f32],
    zone: &[usize],
    factor: &[f64],
) -> Vec<f32> {
    assert_eq!(lower.len(), upper.len(), "epoch grids of equal size");
    assert_eq!(lower.len(), zone.len(), "one zone per cell");
    let clean = |v: f32| {
        if v.is_finite() {
            f64::from(v.max(0.0))
        } else {
            0.0
        }
    };
    lower
        .iter()
        .zip(upper)
        .zip(zone)
        .map(|((&a, &b), &z)| {
            let raw = blend.apply(clean(a), clean(b));
            (raw * factor.get(z).copied().unwrap_or(1.0)) as f32
        })
        .collect()
}

/// Sum of a per-cell field over each unit (cells with label `>= units` or non-finite
/// values are skipped; units without valid cells get 0). Counterpart of
/// `forcing::unit_mean` for extensive quantities such as persons.
pub fn unit_sum(labels: &[usize], values: &[f32], units: usize) -> Vec<f64> {
    assert_eq!(labels.len(), values.len(), "one value per fine cell");
    let mut sum = vec![0.0; units];
    for (&unit, &v) in labels.iter().zip(values) {
        if unit < units && v.is_finite() {
            sum[unit] += f64::from(v);
        }
    }
    sum
}

// ---------------------------------------------------------------------------------------------
// Back-cast of the settlement pattern before the first epoch (map display, docs/modules/sites.md).
//
// The gridded epochs start in 1975; earlier years would otherwise spread a municipality's census
// population over the 1975 pattern, suburbs included. The back-cast shrinks every settlement to
// its densest blocks in proportion to a historical built-up extent ratio (built-up area in the
// year over the built-up area at the first epoch, from a land-use reconstruction such as the
// urban class of HILDA+), so the census population of the earlier year lives in the historic
// cores and the suburbs appear as the ratio approaches one. Density ranking follows the
// urban-morphology observation that historic centres are the densest parts of European towns.

/// Built-up extent ratio of an area: built-up area `area` in a year over `area_ref` at the
/// reference epoch. A small area holds few cells of a 1 km reconstruction, so the local ratio is
/// shrunk towards the regional ratio `prior` with the pseudo-area `prior_area` (same unit as the
/// areas): `(area + prior_area * prior) / (area_ref + prior_area)`, clamped to `[min, 1]`. An
/// area without built-up cells takes the regional ratio.
pub fn extent_ratio(area: f64, area_ref: f64, prior: f64, prior_area: f64, min: f64) -> f64 {
    let (area, area_ref, k) = (area.max(0.0), area_ref.max(0.0), prior_area.max(0.0));
    let ratio = if area_ref + k > 0.0 {
        (area + k * prior) / (area_ref + k)
    } else {
        prior
    };
    ratio.clamp(min.clamp(0.0, 1.0), 1.0)
}

/// Kept share of each block of a settlement whose built-up extent is `ratio` times that of the
/// reference pattern: the blocks with persons are ranked by `density` (descending, ties by
/// index), the densest are kept whole until `ratio` times their number is reached, the marginal
/// block partly; at least one block (the densest) is kept. Returns weights in `[0, 1]` in the
/// order of `density`; blocks without persons get 0. The weights sum to
/// `max(ratio * n, 1)` (n populated blocks) for `ratio` in `[0, 1]`.
pub fn core_weights(density: &[f64], ratio: f64) -> Vec<f64> {
    let mut order: Vec<usize> = (0..density.len())
        .filter(|&k| density[k].is_finite() && density[k] > 0.0)
        .collect();
    order.sort_by(|&a, &b| density[b].total_cmp(&density[a]).then(a.cmp(&b)));
    let n = order.len() as f64;
    let mut keep = (ratio.clamp(0.0, 1.0) * n).max(n.min(1.0));
    let mut out = vec![0.0; density.len()];
    for k in order {
        let w = keep.min(1.0);
        if w <= 0.0 {
            break;
        }
        out[k] = w;
        keep -= w;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} != {b} (tol {tol})");
    }

    #[test]
    fn interpolation_is_exact_at_nodes_and_linear_between() {
        let pts = [(1951.0, 100.0), (1961.0, 150.0), (1971.0, 130.0)];
        for &(x, y) in &pts {
            close(interpolate(&pts, x).unwrap(), y, 1e-12);
        }
        close(interpolate(&pts, 1956.0).unwrap(), 125.0, 1e-12);
        close(interpolate(&pts, 1966.0).unwrap(), 140.0, 1e-12);
        // Constant outside the observed range.
        close(interpolate(&pts, 1900.0).unwrap(), 100.0, 1e-12);
        close(interpolate(&pts, 2000.0).unwrap(), 130.0, 1e-12);
        assert!(interpolate(&[], 1.0).is_none());
    }

    #[test]
    fn scenario_extends_the_last_observation_by_the_index() {
        let pts = [(2020.0, 1000.0), (2023.0, 1100.0)];
        let index = [(2023.0, 1.0), (2033.0, 0.9)];
        // Inside the observations the index is ignored.
        close(scenario_value(&pts, &index, 2021.5).unwrap(), 1050.0, 1e-12);
        close(scenario_value(&pts, &index, 2023.0).unwrap(), 1100.0, 1e-12);
        close(scenario_value(&pts, &index, 2033.0).unwrap(), 990.0, 1e-9);
        close(
            scenario_value(&pts, &index, 2028.0).unwrap(),
            1100.0 * 0.95,
            1e-9,
        );
        // No index: held constant.
        close(scenario_value(&pts, &[], 2040.0).unwrap(), 1100.0, 1e-12);
    }

    #[test]
    fn blend_is_exact_at_epochs() {
        let epochs = [1975.0, 1980.0, 1985.0];
        assert_eq!(
            epoch_blend(&epochs, 1980.0),
            Blend {
                lower: 1,
                upper: 2,
                weight: 0.0
            }
        );
        let b = epoch_blend(&epochs, 1982.0);
        assert_eq!((b.lower, b.upper), (1, 2));
        close(b.weight, 0.4, 1e-12);
        close(b.apply(10.0, 20.0), 14.0, 1e-12);
        // Before the first and after the last epoch the nearest one is used.
        close(epoch_blend(&epochs, 1950.0).apply(7.0, 9.0), 7.0, 1e-12);
        let late = epoch_blend(&epochs, 2030.0);
        assert_eq!((late.lower, late.upper, late.weight), (2, 2, 0.0));
    }

    /// Two zones on six cells; zone 1 total scaled to the observation, zone 0 to its own.
    #[test]
    fn zone_totals_are_preserved_and_pattern_kept() {
        let lower = [10.0f32, 30.0, 0.0, 5.0, 5.0, 8.0];
        let upper = [20.0f32, 40.0, 0.0, 10.0, 10.0, 8.0];
        let zone = [0usize, 0, 0, 1, 1, usize::MAX];
        let blend = Blend {
            lower: 0,
            upper: 1,
            weight: 0.5,
        };
        let raw_total = [blend.apply(40.0, 60.0), blend.apply(10.0, 20.0)];
        let target = [100.0, 30.0];
        let f = zone_factors(&target, &raw_total);
        let cells = scaled_cells(blend, &lower, &upper, &zone, &f);
        let z0: f64 = cells[..3].iter().map(|&v| f64::from(v)).sum();
        let z1: f64 = cells[3..5].iter().map(|&v| f64::from(v)).sum();
        close(z0, 100.0, 1e-4);
        close(z1, 30.0, 1e-4);
        // Ratio between cells of one zone follows the blended grid: 15 : 35.
        close(f64::from(cells[0]) / f64::from(cells[1]), 15.0 / 35.0, 1e-6);
        // A cell outside every zone keeps its blended value.
        close(f64::from(cells[5]), 8.0, 1e-6);
    }

    #[test]
    fn scaling_with_the_epoch_total_reproduces_the_epoch_grid() {
        let grid = [3.0f32, 4.0, 5.0];
        let zone = [0usize; 3];
        let blend = epoch_blend(&[2000.0], 2000.0);
        let f = zone_factors(&[12.0], &[12.0]);
        assert_eq!(scaled_cells(blend, &grid, &grid, &zone, &f), grid.to_vec());
    }

    #[test]
    fn empty_zone_gets_zero_and_bad_cells_are_ignored() {
        let f = zone_factors(&[50.0], &[0.0]);
        assert_eq!(f, vec![0.0]);
        let cells = scaled_cells(
            epoch_blend(&[1.0], 1.0),
            &[f32::NAN, 2.0],
            &[f32::NAN, 2.0],
            &[0, 0],
            &[2.0],
        );
        assert_eq!(cells, vec![0.0, 4.0]);
    }

    #[test]
    fn extent_ratio_shrinks_small_areas_towards_the_region() {
        // A large town keeps its own ratio, an area without built-up cells takes the region's.
        close(
            extent_ratio(40.0, 100.0, 0.3, 4.0, 0.1),
            41.2 / 104.0,
            1e-12,
        );
        close(extent_ratio(0.0, 0.0, 0.3, 4.0, 0.1), 0.3, 1e-12);
        close(extent_ratio(0.0, 0.0, 0.3, 0.0, 0.1), 0.3, 1e-12);
        // Clamped to [min, 1]: a shrinking reconstruction does not enlarge the 1975 town.
        close(extent_ratio(150.0, 100.0, 1.2, 4.0, 0.1), 1.0, 1e-12);
        close(extent_ratio(1.0, 100.0, 0.0, 0.0, 0.15), 0.15, 1e-12);
    }

    #[test]
    fn core_weights_keep_the_densest_blocks() {
        let density = [5.0, 40.0, 0.0, 12.0, 3.0, 25.0];
        // Five populated blocks; ratio 0.5 keeps 2.5 blocks: 40 and 25 whole, half of 12.
        let w = core_weights(&density, 0.5);
        assert_eq!(w, vec![0.0, 1.0, 0.0, 0.5, 0.0, 1.0]);
        close(w.iter().sum(), 2.5, 1e-12);
        // Ratio 1 keeps every populated block, ratio 0 the densest one only.
        assert_eq!(
            core_weights(&density, 1.0),
            vec![1.0, 1.0, 0.0, 1.0, 1.0, 1.0]
        );
        assert_eq!(
            core_weights(&density, 0.0),
            vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0]
        );
        assert!(
            core_weights(&[0.0, f64::NAN], 0.5)
                .iter()
                .all(|&v| v == 0.0)
        );
        // Nested: a larger ratio keeps at least what a smaller one kept.
        let (a, b) = (core_weights(&density, 0.3), core_weights(&density, 0.7));
        assert!(a.iter().zip(&b).all(|(x, y)| x <= y));
    }

    #[test]
    fn unit_sum_skips_invalid_cells() {
        let labels = [0, 0, 1, usize::MAX, 1];
        let out = unit_sum(&labels, &[1.5, 2.5, f32::NAN, 9.0, 3.0], 3);
        assert_eq!(out, vec![4.0, 3.0, 0.0]);
    }
}
