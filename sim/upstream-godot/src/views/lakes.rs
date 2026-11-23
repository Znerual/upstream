//! Lake and reservoir surfaces from the reference area of the model's water bodies.
//!
//! The model has no outlines: a water body ([`upstream_sim::lakes::Waterbody`]) knows its
//! surface area at the reference level (`reference_area_m2`). The map draws it as a disc of
//! that area, placed in the lowest display cell of the unit that holds it, at the elevation
//! of that cell. A region with lake polygons would replace [`surface`] by the polygon (data
//! source in the report: HydroLAKES, CC BY 4.0, or national hydrography); the rest stays.

use crate::views::frame::DisplayGrid;

/// A water surface on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct LakeSurface {
    pub unit: usize,
    /// Centre in display cells (x east, z south).
    pub centre: [f32; 2],
    /// Radius in display cells of the disc with the reference area.
    pub radius_cells: f32,
    /// Ground elevation at the centre, m.
    pub elevation_m: f32,
}

/// Surface of a water body of `reference_area_m2` in `unit`, or `None` if the unit has no
/// display cell. `cell_m` is the display cell edge in metres.
pub fn surface(
    grid: &DisplayGrid,
    unit: usize,
    reference_area_m2: f64,
    cell_m: f64,
) -> Option<LakeSurface> {
    let mut best: Option<(usize, f32)> = None;
    for (idx, &u) in grid.unit.iter().enumerate() {
        if usize::from(u) == unit && u != crate::package::NO_UNIT {
            let e = grid.elevation_m[idx];
            if best.is_none_or(|(_, b)| e < b) {
                best = Some((idx, e));
            }
        }
    }
    let (idx, elevation_m) = best?;
    let radius_m = (reference_area_m2.max(0.0) / std::f64::consts::PI).sqrt();
    Some(LakeSurface {
        unit,
        centre: [
            (idx % grid.width) as f32 + 0.5,
            (idx / grid.width) as f32 + 0.5,
        ],
        radius_cells: (radius_m / cell_m) as f32,
        elevation_m,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disc_has_the_reference_area_and_sits_in_the_lowest_cell() {
        // 3 x 2 grid, unit 0 on the left two columns, unit 1 on the right.
        let grid = DisplayGrid::new(
            3,
            2,
            vec![0, 0, 1, 0, 0, 1],
            vec![500.0, 450.0, 300.0, 520.0, 480.0, 310.0],
            2,
        );
        let s = surface(&grid, 0, 250.0 * 250.0 * std::f64::consts::PI * 4.0, 250.0).unwrap();
        assert_eq!(s.centre, [1.5, 0.5], "lowest cell of unit 0 is (1, 0)");
        assert_eq!(s.elevation_m, 450.0);
        assert!((s.radius_cells - 2.0).abs() < 1e-5);
        assert!(surface(&grid, 5, 1.0, 250.0).is_none());
    }
}
