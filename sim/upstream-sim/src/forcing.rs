//! Aggregation of gridded forcing to unit catchments.
//!
//! Each fine terrain cell carries the unit it belongs to and the index of the forcing-grid
//! cell containing its centre. A unit's forcing is the mean over its fine cells, which
//! weights every forcing cell by the share of the unit it covers (area-weighted
//! remapping at the resolution of the terrain grid).

/// Area weights of forcing cells per unit: `weights[unit]` holds (forcing cell, weight)
/// pairs whose weights sum to 1.
pub type Weights = Vec<Vec<(usize, f64)>>;

/// Builds weights from the unit label and forcing-cell index of every fine cell.
/// Cells with `label >= units` or without a forcing cell (`None`) are ignored.
pub fn unit_weights(labels: &[usize], forcing_cell: &[Option<usize>], units: usize) -> Weights {
    assert_eq!(
        labels.len(),
        forcing_cell.len(),
        "one forcing index per fine cell"
    );
    let mut counts: Vec<std::collections::BTreeMap<usize, usize>> = vec![Default::default(); units];
    for (&unit, cell) in labels.iter().zip(forcing_cell) {
        if let (true, Some(cell)) = (unit < units, cell) {
            *counts[unit].entry(*cell).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .map(|c| {
            let total: usize = c.values().sum();
            c.into_iter()
                .map(|(cell, n)| (cell, n as f64 / total as f64))
                .collect()
        })
        .collect()
}

/// Weighted mean of one forcing field (`field[cell]`) for every unit.
///
/// Forcing cells without a value (NaN, for example the cells of a national gridded dataset that
/// lie across the border) are left out and the remaining weights are renormalised, so a unit that
/// only partly lies inside the dataset gets the mean of its covered part. Units without any
/// valid forcing cell get NaN. (Without the renormalisation one missing cell made the whole unit
/// NaN, which the models read as no precipitation.)
pub fn aggregate(weights: &Weights, field: &[f32]) -> Vec<f64> {
    weights
        .iter()
        .map(|w| {
            let (sum, share) = valid_sum(w, field);
            // Full coverage keeps the plain weighted sum (no division by a share that only
            // differs from 1 by rounding), so complete units are bit-identical to before.
            if share >= 1.0 - 1e-12 {
                sum
            } else if share > 0.0 {
                sum / share
            } else {
                f64::NAN
            }
        })
        .collect()
}

/// Weighted sum of the valid cells of one unit and the weight share they carry.
fn valid_sum(weights: &[(usize, f64)], field: &[f32]) -> (f64, f64) {
    weights
        .iter()
        .filter(|&&(cell, _)| field[cell].is_finite())
        .fold((0.0, 0.0), |(s, a), &(cell, share)| {
            (s + share * f64::from(field[cell]), a + share)
        })
}

/// Share of each unit's fine cells that have a forcing cell at all (`Some`), in 0..=1. Fine
/// cells outside the forcing grid lower it; `unit_weights` renormalises over the others, so
/// without this number a unit whose area lies mostly outside the grid looks fully covered.
/// Units without fine cells get 0.
pub fn indexed_share(labels: &[usize], forcing_cell: &[Option<usize>], units: usize) -> Vec<f64> {
    assert_eq!(
        labels.len(),
        forcing_cell.len(),
        "one forcing index per fine cell"
    );
    let mut count = vec![(0usize, 0usize); units];
    for (&unit, cell) in labels.iter().zip(forcing_cell) {
        if unit < units {
            count[unit].1 += 1;
            count[unit].0 += usize::from(cell.is_some());
        }
    }
    count
        .into_iter()
        .map(|(with, all)| {
            if all == 0 {
                0.0
            } else {
                with as f64 / all as f64
            }
        })
        .collect()
}

/// Coverage of every unit by valid values of one forcing field: the share of its fine cells
/// that lie in the forcing grid (`indexed`, from [`indexed_share`]) and whose forcing cell
/// holds a finite value. 1 means the unit mean uses its whole area; below 1 the mean
/// ([`aggregate`]) rests on the covered part only.
pub fn coverage(weights: &Weights, indexed: &[f64], field: &[f32]) -> Vec<f64> {
    weights
        .iter()
        .zip(indexed)
        .map(|(w, &i)| i * valid_sum(w, field).1)
        .collect()
}

/// Fails if a unit's coverage is below `min` (a share, 0..=1), naming the worst units with
/// their percentages. `what` names the data set in the message.
pub fn check_coverage(coverage: &[f64], min: f64, what: &str) -> Result<(), String> {
    let mut low: Vec<(usize, f64)> = coverage
        .iter()
        .copied()
        .enumerate()
        .filter(|&(_, c)| c.is_nan() || c < min)
        .collect();
    if low.is_empty() {
        return Ok(());
    }
    low.sort_by(|a, b| a.1.total_cmp(&b.1));
    let list: Vec<String> = low
        .iter()
        .take(10)
        .map(|(u, c)| format!("unit {u}: {:.1} %", 100.0 * c))
        .collect();
    Err(format!(
        "{what}: {} of {} units are covered by valid cells below {:.0} % ({}{}); the unit means would rest on a small part of the unit or on nothing, so the forcing is not built. Extend the data window (download margin) or lower the threshold knowingly",
        low.len(),
        coverage.len(),
        100.0 * min,
        list.join(", "),
        if low.len() > 10 { ", ..." } else { "" }
    ))
}

/// Mean of a per-class value over each unit: `class_value[c]` for every fine cell of
/// class `c` (cells with class outside the table, or label `>= units`, are skipped).
/// Used for shares such as the karst fraction of every unit. Units without classified
/// cells get 0.
pub fn unit_class_mean(
    labels: &[usize],
    class: &[u8],
    class_value: &[f64],
    units: usize,
) -> Vec<f64> {
    assert_eq!(labels.len(), class.len(), "one class per fine cell");
    let mut sum = vec![(0.0, 0usize); units];
    for (&unit, &c) in labels.iter().zip(class) {
        if unit < units && (c as usize) < class_value.len() {
            sum[unit].0 += class_value[c as usize];
            sum[unit].1 += 1;
        }
    }
    sum.into_iter()
        .map(|(s, n)| if n == 0 { 0.0 } else { s / n as f64 })
        .collect()
}

/// Mean of a per-cell field over each unit (cells with label `>= units` or non-finite
/// values are skipped; units without valid cells get NaN).
pub fn unit_mean(labels: &[usize], values: &[f32], units: usize) -> Vec<f64> {
    assert_eq!(labels.len(), values.len(), "one value per fine cell");
    let mut sum = vec![(0.0, 0usize); units];
    for (&unit, &v) in labels.iter().zip(values) {
        if unit < units && v.is_finite() {
            sum[unit].0 += f64::from(v);
            sum[unit].1 += 1;
        }
    }
    sum.into_iter()
        .map(|(s, n)| if n == 0 { f64::NAN } else { s / n as f64 })
        .collect()
}

/// Actual vapour pressure, kPa, from the daily mean relative humidity (%) and the daily minimum and
/// maximum temperature (C): `e_a = RH_mean / 100 * (e(T_max) + e(T_min)) / 2` (Allen et al. 1998,
/// FAO Irrigation and Drainage Paper 56, equation 19, with the saturation vapour pressure of
/// equation 11). For gridded data that give relative humidity (HYRAS-DE).
pub fn vapour_pressure_from_relative_humidity(rh_pct: f64, t_min_c: f64, t_max_c: f64) -> f64 {
    use crate::pet::saturation_vapour_pressure as es;
    (rh_pct.clamp(0.0, 100.0) / 100.0) * 0.5 * (es(t_max_c) + es(t_min_c))
}

/// Daily global radiation, MJ m-2, from its daily mean flux, W m-2 (86,400 s a day).
pub fn radiation_mj_from_mean_flux(w_m2: f64) -> f64 {
    w_m2.max(0.0) * 0.0864
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_humidity_gives_the_fao56_vapour_pressure() {
        // FAO-56 example 5: T_min 18 C, T_max 25 C, RH_mean 68 %, e_a about 1.78 kPa (eq. 19).
        let ea = vapour_pressure_from_relative_humidity(68.0, 18.0, 25.0);
        assert!((ea - 1.78).abs() < 0.01, "e_a = {ea}");
        assert_eq!(vapour_pressure_from_relative_humidity(0.0, 5.0, 10.0), 0.0);
        assert!((radiation_mj_from_mean_flux(100.0) - 8.64).abs() < 1e-12);
    }

    #[test]
    fn weights_follow_cell_counts_and_sum_to_one() {
        let labels = [0, 0, 0, 1, 1, usize::MAX];
        let cells = [Some(0), Some(0), Some(1), Some(1), None, Some(0)];
        let w = unit_weights(&labels, &cells, 2);
        assert_eq!(w[0], vec![(0, 2.0 / 3.0), (1, 1.0 / 3.0)]);
        assert_eq!(w[1], vec![(1, 1.0)]);
    }

    #[test]
    fn aggregate_is_the_weighted_mean() {
        let w: Weights = vec![vec![(0, 0.25), (1, 0.75)], vec![]];
        let out = aggregate(&w, &[4.0, 8.0]);
        assert!((out[0] - 7.0).abs() < 1e-12);
        assert!(out[1].is_nan());
    }

    #[test]
    fn aggregate_skips_missing_cells_and_renormalises() {
        // Unit 0 covers a missing cell with 30 % of its area, unit 1 only missing cells.
        let w: Weights = vec![vec![(0, 0.7), (1, 0.3)], vec![(1, 1.0)]];
        let out = aggregate(&w, &[10.0, f32::NAN]);
        assert!((out[0] - 10.0).abs() < 1e-12, "{}", out[0]);
        assert!(out[1].is_nan());
        let two: Weights = vec![vec![(0, 0.5), (1, 0.25), (2, 0.25)]];
        let out = aggregate(&two, &[2.0, f32::NAN, 6.0]);
        assert!((out[0] - (0.5 * 2.0 + 0.25 * 6.0) / 0.75).abs() < 1e-12);
    }

    #[test]
    fn coverage_counts_cells_outside_the_grid_and_missing_values() {
        // Unit 0: 4 fine cells, one outside the grid, one in a NaN cell, two valid.
        // Unit 1: all cells in the NaN cell. Unit 2: all valid.
        let labels = [0, 0, 0, 0, 1, 1, 2];
        let cells = [Some(0), Some(0), Some(1), None, Some(1), Some(1), Some(0)];
        let w = unit_weights(&labels, &cells, 3);
        let indexed = indexed_share(&labels, &cells, 3);
        assert_eq!(indexed, vec![0.75, 1.0, 1.0]);
        let c = coverage(&w, &indexed, &[1.0, f32::NAN]);
        assert!((c[0] - 0.5).abs() < 1e-12, "{c:?}");
        assert_eq!(c[1], 0.0);
        assert_eq!(c[2], 1.0);
        let err = check_coverage(&c, 0.5, "test").unwrap_err();
        assert!(
            err.contains("unit 1: 0.0 %") && !err.contains("unit 2"),
            "{err}"
        );
        assert!(check_coverage(&c, 0.5, "test").is_err());
        assert!(check_coverage(&[1.0, 0.5], 0.5, "test").is_ok());
        assert!(check_coverage(&[f64::NAN], 0.5, "test").is_err());
    }

    #[test]
    fn class_mean_per_unit() {
        let labels = [0, 0, 0, 1, 1, usize::MAX];
        let class = [0u8, 1, 1, 0, 255, 1];
        let out = unit_class_mean(&labels, &class, &[1.0, 0.25], 2);
        assert!((out[0] - 0.5).abs() < 1e-12);
        assert_eq!(out[1], 1.0);
    }

    #[test]
    fn unit_mean_skips_invalid_cells() {
        let labels = [0, 0, 1, usize::MAX];
        let out = unit_mean(&labels, &[46.0, 48.0, f32::NAN, 50.0], 2);
        assert_eq!(out[0], 47.0);
        assert!(out[1].is_nan());
    }
}
