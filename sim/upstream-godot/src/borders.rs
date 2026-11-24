//! National borders of the map: `borders.json` of the game package and the distance field the
//! terrain shader draws them from.
//!
//! The file is written by `pipeline/border_lines.py` in the display step (recorded in the section
//! `display` of the package manifest): the border of the player's country (`national`) and the
//! borders between two neighbours (`foreign`), as polylines in display-grid cells (x east, z
//! south, the world coordinates of the map). A catchment package holds only the part of a border
//! inside its map, often nothing. A package without the file has no borders.
//!
//! The map draws a border as a line of constant screen width on the terrain, above the land
//! colouring of every view and below the labels: [`Borders::distance_field`] gives for every
//! texel of a grid finer than the display cells the distance to the nearest national and foreign
//! border line in cells, and the terrain shader (`frontend/shaders/terrain_view.gdshader`)
//! turns the distance into pixels with the screen-space derivatives of the cell position.

use std::{fs, path::Path};

use serde::Deserialize;

/// File name in the package.
pub const FILE: &str = "borders.json";

/// Which border a line is.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BorderKind {
    /// The border of the player's country.
    National,
    /// A border between two neighbours.
    Foreign,
}

/// One polyline of a border.
#[derive(Clone, Debug, Deserialize)]
pub struct BorderLine {
    pub kind: BorderKind,
    /// ISO 3166 alpha-3 codes of the countries on both sides (the player's first for a national
    /// line; one code where no neighbour is known).
    pub countries: Vec<String>,
    /// Points in display-grid cells: `[x east, z south]`.
    pub points: Vec<[f32; 2]>,
}

/// The borders of a package.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Borders {
    /// The player's country (ISO 3166 alpha-3), empty when the region names none.
    #[serde(default)]
    pub player: String,
    /// Sources with their licences, for the About window.
    #[serde(default)]
    pub sources: Vec<String>,
    pub lines: Vec<BorderLine>,
}

/// Distance of the point `p` to the segment `a`-`b`, in the units of the coordinates.
fn segment_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let length2 = dx * dx + dz * dz;
    let t = if length2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (ex, ez) = (a[0] + t * dx - p[0], a[1] + t * dz - p[1]);
    (ex * ex + ez * ez).sqrt()
}

impl Borders {
    /// Reads `borders.json` in `dir`; `Ok(None)` when the package has no such file.
    pub fn load(dir: &Path) -> Result<Option<Self>, String> {
        let path = dir.join(FILE);
        if !path.is_file() {
            return Ok(None);
        }
        let text = fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let borders: Self = serde_json::from_slice(&text).map_err(|e| format!("{FILE}: {e}"))?;
        if let Some(line) = borders.lines.iter().find(|l| l.points.len() < 2) {
            return Err(format!(
                "{FILE}: a {:?} line of {:?} has fewer than two points",
                line.kind, line.countries
            ));
        }
        Ok(Some(borders))
    }

    /// Number of lines of `kind`.
    pub fn count(&self, kind: BorderKind) -> usize {
        self.lines.iter().filter(|l| l.kind == kind).count()
    }

    /// Distance field of the borders on a grid of `texels_per_cell` texels per display cell
    /// along each axis, `width` x `height` cells: per texel (row by row from the north, texel
    /// centres) the distance in cells to the nearest national line and to the nearest foreign
    /// line, at most `max_cells` (also where there is no line of that kind).
    pub fn distance_field(
        &self,
        width: usize,
        height: usize,
        texels_per_cell: usize,
        max_cells: f32,
    ) -> Vec<[f32; 2]> {
        let t = texels_per_cell.max(1);
        let (tw, th) = (width * t, height * t);
        let mut field = vec![[max_cells; 2]; tw * th];
        let scale = t as f32;
        for line in &self.lines {
            let channel = match line.kind {
                BorderKind::National => 0,
                BorderKind::Foreign => 1,
            };
            for pair in line.points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                // Texels whose centre can lie within max_cells of the segment.
                let lo_x = ((a[0].min(b[0]) - max_cells) * scale - 0.5)
                    .floor()
                    .max(0.0) as usize;
                let hi_x = ((a[0].max(b[0]) + max_cells) * scale - 0.5).ceil();
                let lo_z = ((a[1].min(b[1]) - max_cells) * scale - 0.5)
                    .floor()
                    .max(0.0) as usize;
                let hi_z = ((a[1].max(b[1]) + max_cells) * scale - 0.5).ceil();
                if hi_x < 0.0 || hi_z < 0.0 {
                    continue;
                }
                let hi_x = (hi_x as usize).min(tw.saturating_sub(1));
                let hi_z = (hi_z as usize).min(th.saturating_sub(1));
                for j in lo_z..=hi_z {
                    let z = (j as f32 + 0.5) / scale;
                    for i in lo_x..=hi_x {
                        let x = (i as f32 + 0.5) / scale;
                        let d = segment_distance([x, z], a, b);
                        let texel = &mut field[j * tw + i][channel];
                        if d < *texel {
                            *texel = d;
                        }
                    }
                }
            }
        }
        field
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(kind: BorderKind, points: &[[f32; 2]]) -> BorderLine {
        BorderLine {
            kind,
            countries: vec!["AAA".into(), "BBB".into()],
            points: points.to_vec(),
        }
    }

    #[test]
    fn distance_to_a_segment_is_perpendicular_inside_and_to_the_end_outside() {
        assert!((segment_distance([1.0, 1.0], [0.0, 0.0], [2.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!((segment_distance([3.0, 0.0], [0.0, 0.0], [2.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!((segment_distance([0.0, 2.0], [0.0, 0.0], [0.0, 0.0]) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn the_field_holds_the_distance_to_each_kind_of_border() {
        // A national border along z = 2 and a foreign one along x = 6, on a 8 x 4 cell grid.
        let borders = Borders {
            player: "AAA".into(),
            sources: Vec::new(),
            lines: vec![
                line(BorderKind::National, &[[0.0, 2.0], [8.0, 2.0]]),
                line(BorderKind::Foreign, &[[6.0, 0.0], [6.0, 4.0]]),
            ],
        };
        let t = 2;
        let field = borders.distance_field(8, 4, t, 3.0);
        assert_eq!(field.len(), 8 * t * 4 * t);
        let at = |x: f32, z: f32| field[(z * t as f32) as usize * 8 * t + (x * t as f32) as usize];
        // Texel centres at (k + 0.5) / 2 cells: the row next to z = 2 lies 0.25 cells away.
        assert!((at(1.0, 1.9)[0] - 0.25).abs() < 1e-5);
        assert!((at(1.0, 0.1)[0] - 1.75).abs() < 1e-5);
        assert!((at(5.9, 3.0)[1] - 0.25).abs() < 1e-5);
        // Far from the foreign line the distance is capped.
        assert_eq!(at(0.1, 0.1)[1], 3.0);
    }

    #[test]
    fn a_package_without_the_file_has_no_borders_and_a_bad_line_is_refused() {
        let dir = std::env::temp_dir().join(format!("upstream-borders-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(Borders::load(&dir).unwrap().is_none());
        fs::write(
            dir.join(FILE),
            r#"{"format":1,"player":"AAA","sources":["s"],"lines":[{"kind":"national","countries":["AAA","BBB"],"points":[[0,0],[1,1]]}]}"#,
        )
        .unwrap();
        let borders = Borders::load(&dir).unwrap().unwrap();
        assert_eq!(borders.count(BorderKind::National), 1);
        assert_eq!(borders.lines[0].countries, ["AAA", "BBB"]);
        fs::write(
            dir.join(FILE),
            r#"{"lines":[{"kind":"foreign","countries":[],"points":[[0,0]]}]}"#,
        )
        .unwrap();
        assert!(Borders::load(&dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
