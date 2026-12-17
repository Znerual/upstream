//! Groundwater divides between units (`docs/modules/groundwater.md`, section 1.1).
//!
//! Neighbouring units exchange groundwater by the difference of their heads, which lie near the
//! outlets of their rivers. Across a mountain ridge that is wrong: the water table rises under the
//! ridge and the groundwater divides where the surface water does (Toth 1963, Journal of Geophysical
//! Research 68, 4795-4812: local flow systems under pronounced relief drain to the nearest valley).
//! With one head per unit the ridge is invisible, and a headwater whose outlet lies higher than that
//! of the next valley loses water through the mountain. The parameter sets do not know such losses:
//! they are calibrated on catchments without neighbours.
//!
//! The rule: the lowest point of the shared boundary of two units ([`boundary_passes`]) lies more
//! than a threshold above the higher of the two rivers, then the boundary is a groundwater divide
//! and the link is closed ([`is_divide`]). Along a river the lowest boundary point is the river
//! itself, and on a plain it lies a few metres above it; both stay open.

use std::collections::BTreeMap;

/// Lowest point of the boundary between every two neighbouring units (`a < b`), in the unit of
/// `elevation`: the minimum over the shared fine-cell edges of the higher of their two cells.
/// `label` holds the unit of every cell (values from `units` on: none), row by row.
pub fn boundary_passes(
    label: &[usize],
    elevation: &[f64],
    cols: usize,
    units: usize,
) -> BTreeMap<(usize, usize), f64> {
    let mut pass = BTreeMap::new();
    for (i, &a) in label.iter().enumerate().filter(|(_, a)| **a < units) {
        let right = (i + 1) % cols != 0;
        for j in [(right, i + 1), (true, i + cols)]
            .into_iter()
            .filter_map(|(ok, j)| ok.then_some(j))
        {
            match label.get(j) {
                Some(&b) if b < units && b != a => {
                    let low = pass.entry((a.min(b), a.max(b))).or_insert(f64::INFINITY);
                    *low = low.min(elevation[i].max(elevation[j]));
                }
                _ => {}
            }
        }
    }
    pass
}

/// Whether the boundary of two units with the pass `pass_m` and river levels `river_a_m` and
/// `river_b_m` is a groundwater divide: the pass lies more than `divide_m` above both rivers, and
/// neither unit drains into the other (`connected`).
pub fn is_divide(
    pass_m: f64,
    river_a_m: f64,
    river_b_m: f64,
    connected: bool,
    divide_m: f64,
) -> bool {
    !connected && pass_m - river_a_m.max(river_b_m) > divide_m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three units side by side: a ridge of 300 m with a pass of 180 m between the first two, a
    /// plain between the last two.
    #[test]
    fn a_ridge_is_a_divide_and_a_plain_is_not() {
        let cols = 6;
        let label = [0, 0, 1, 1, 2, 2, 0, 0, 1, 1, 2, 2, 0, 9, 1, 1, 2, 2];
        let z = [
            100.0, 300.0, 250.0, 90.0, 95.0, 80.0, //
            100.0, 180.0, 170.0, 90.0, 92.0, 80.0, //
            100.0, 10.0, 170.0, 90.0, 99.0, 80.0,
        ];
        let pass = boundary_passes(&label, &z, cols, 3);
        assert_eq!(pass.len(), 2);
        assert_eq!(pass[&(0, 1)], 180.0);
        assert_eq!(pass[&(1, 2)], 92.0);
        assert!(is_divide(pass[&(0, 1)], 100.0, 90.0, false, 25.0));
        assert!(!is_divide(pass[&(0, 1)], 100.0, 90.0, true, 25.0));
        assert!(!is_divide(pass[&(0, 1)], 100.0, 90.0, false, 100.0));
        assert!(!is_divide(pass[&(1, 2)], 90.0, 80.0, false, 25.0));
    }
}
