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
/// Units without any forcing cell get NaN.
pub fn aggregate(weights: &Weights, field: &[f32]) -> Vec<f64> {
    weights
        .iter()
        .map(|w| {
            if w.is_empty() {
                f64::NAN
            } else {
                w.iter()
                    .map(|&(cell, share)| share * f64::from(field[cell]))
                    .sum()
            }
        })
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
}
