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
            let (sum, share) = w
                .iter()
                .filter(|&&(cell, _)| field[cell].is_finite())
                .fold((0.0, 0.0), |(s, a), &(cell, share)| {
                    (s + share * f64::from(field[cell]), a + share)
                });
            if share > 0.0 { sum / share } else { f64::NAN }
        })
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;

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
