//! Glacier ice on the display grid.
//!
//! The glacier layer of the model holds the ice area per unit catchment, not its outline. The map
//! draws it where a glacier lies in reality to first order: on the highest ground of the unit. For
//! every unit with ice, the share `ice area / unit area` of its display cells is marked, highest
//! cells first; the last cell gets the fractional remainder. As the glaciers shrink in the model,
//! the ice retreats uphill on the map. Ice is visible from the ground, so every view may show it
//! where it draws the plain terrain.

use super::DisplayGrid;
use crate::package::NO_UNIT;

/// Ice cover per display cell, 0 to 1. `ice_km2[u]` is the ice area of unit `u` and
/// `unit_km2[u]` its area (km2); units without ice have 0.
pub fn ice_cover(grid: &DisplayGrid, ice_km2: &[f64], unit_km2: &[f64]) -> Vec<f32> {
    let mut cover = vec![0.0f32; grid.unit.len()];
    let units = ice_km2.len().min(unit_km2.len());
    let mut cells: Vec<Vec<usize>> = vec![Vec::new(); units];
    for (k, &u) in grid.unit.iter().enumerate() {
        if u != NO_UNIT && usize::from(u) < units && ice_km2[usize::from(u)] > 0.0 {
            cells[usize::from(u)].push(k);
        }
    }
    for (u, list) in cells.iter_mut().enumerate() {
        if list.is_empty() || unit_km2[u] <= 0.0 {
            continue;
        }
        let share = (ice_km2[u] / unit_km2[u]).clamp(0.0, 1.0);
        let mut left = share * list.len() as f64;
        list.sort_by(|&a, &b| grid.elevation_m[b].total_cmp(&grid.elevation_m[a]));
        for &k in list.iter() {
            if left <= 0.0 {
                break;
            }
            cover[k] = left.min(1.0) as f32;
            left -= 1.0;
        }
    }
    cover
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4 x 1 grid: unit 0 on cells 0 to 2 (elevations 100, 300, 200), cell 3 outside.
    fn grid() -> DisplayGrid {
        DisplayGrid::new(
            4,
            1,
            vec![0, 0, 0, NO_UNIT],
            vec![100.0, 300.0, 200.0, 900.0],
            1,
        )
    }

    #[test]
    fn ice_covers_the_highest_cells_with_the_unit_share() {
        // Half of the unit: 1.5 of its 3 cells, the highest first.
        let c = ice_cover(&grid(), &[5.0], &[10.0]);
        assert_eq!(c, vec![0.0, 1.0, 0.5, 0.0]);
        let total: f32 = c.iter().sum();
        assert!((total - 1.5).abs() < 1e-6);
    }

    #[test]
    fn no_ice_and_full_ice() {
        assert!(
            ice_cover(&grid(), &[0.0], &[10.0])
                .iter()
                .all(|&v| v == 0.0)
        );
        // More ice than area is clamped to the whole unit; outside cells stay bare.
        assert_eq!(
            ice_cover(&grid(), &[20.0], &[10.0]),
            vec![1.0, 1.0, 1.0, 0.0]
        );
    }
}
