//! Terrain package of the front end and the low-poly meshes built from it.
//!
//! The package is written by `pipeline/terrain_export.py`: `terrain.json` (header),
//! `elevation.f32`, `mask.u8` and `band.u8`; the `export_package` binary adds `unit.u16`,
//! the unit catchment of every cell, and `pipeline/border_lines.py` the national borders
//! (`borders.json`, optional; [`crate::borders`]). World coordinates: one unit is one grid cell
//! (`cell_m` metres); x points east, z south, y up. Heights are the elevation in metres
//! divided by `cell_m` and multiplied by the vertical exaggeration.

use std::{fs, path::Path};

use serde::Deserialize;

use crate::{borders::Borders, package::NO_UNIT};

/// Band index marking cells outside the catchment.
pub const OUTSIDE: u8 = 255;

/// Default vertical exaggeration of the map.
pub const DEFAULT_EXAGGERATION: f32 = 2.0;

/// River point: grid position in cells (x east, y south) and upstream area in km2.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct RiverPoint(pub f32, pub f32, pub f32);

/// One band of the header table.
#[derive(Clone, Debug, Deserialize)]
pub struct BandInfo {
    pub index: u8,
    pub lower_m: f64,
    pub upper_m: f64,
    pub mean_elevation_m: f64,
    pub area_km2: f64,
    pub fraction: f64,
}

#[derive(Deserialize)]
struct Header {
    width: usize,
    height: usize,
    cell_m: f32,
    /// Reference system and upper-left corner of the grid, m (absent in hand-made test packages).
    #[serde(default)]
    crs: String,
    #[serde(default)]
    origin_x: f64,
    #[serde(default)]
    origin_y: f64,
    elevation_min_m: f32,
    elevation_max_m: f32,
    outlet_cell: [f32; 2],
    bands: Vec<BandInfo>,
    rivers: Vec<Vec<RiverPoint>>,
}

/// The loaded terrain package.
pub struct Terrain {
    pub width: usize,
    pub height: usize,
    /// Cell edge length, m.
    pub cell_m: f32,
    /// Reference system of the grid ("EPSG:3035"), empty when the package names none.
    pub crs: String,
    /// Upper-left corner of the grid in that system, m (easting, northing).
    pub origin: [f64; 2],
    pub elevation_min_m: f32,
    pub elevation_max_m: f32,
    /// Outlet position in grid cells (x east, y south).
    pub outlet_cell: [f32; 2],
    pub bands: Vec<BandInfo>,
    pub rivers: Vec<Vec<RiverPoint>>,
    /// Elevation per cell, m, row-major from the north row.
    pub elevation: Vec<f32>,
    /// 1 inside the catchment, else 0.
    pub mask: Vec<u8>,
    /// Elevation band per cell, [`OUTSIDE`] outside the catchment.
    pub band: Vec<u8>,
    /// Unit catchment per cell, [`NO_UNIT`] outside the catchment.
    pub unit: Vec<u16>,
    pub exaggeration: f32,
    /// National borders on the map (empty for a package without `borders.json`).
    pub borders: Borders,
    /// Heights of the (width+1) x (height+1) cell corners, world units.
    corner_height: Vec<f32>,
}

/// Triangle list with per-vertex attributes (no index buffer; flat shading needs
/// unshared vertices).
#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// RGBA vertex colours.
    pub colors: Vec<[f32; 4]>,
    /// Two attributes per vertex, see the individual builders.
    pub uvs: Vec<[f32; 2]>,
    /// Unit catchment index per vertex (-1 for none) in `x`; `y` is unused. Empty for
    /// meshes without unit information.
    pub uv2s: Vec<[f32; 2]>,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Unit normal of the triangle `a, b, c` for Godot's clockwise front faces: the
/// right-handed cross product of the edges, negated.
fn normal_of(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let (u, v) = (sub(c, a), sub(b, a));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
    [n[0] / len, n[1] / len, n[2] / len]
}

/// Colour ramp of the elevation bands: green valley floors, olive and brown slopes,
/// grey rock. `t` runs from 0 (lowest band) to 1 (highest).
pub fn band_color(t: f32) -> [f32; 3] {
    const STOPS: [[f32; 3]; 5] = [
        [0.36, 0.62, 0.36],
        [0.52, 0.70, 0.38],
        [0.72, 0.68, 0.42],
        [0.62, 0.50, 0.38],
        [0.62, 0.62, 0.64],
    ];
    let x = t.clamp(0.0, 1.0) * (STOPS.len() - 1) as f32;
    let i = (x.floor() as usize).min(STOPS.len() - 2);
    let f = x - i as f32;
    std::array::from_fn(|k| STOPS[i][k] * (1.0 - f) + STOPS[i + 1][k] * f)
}

impl Terrain {
    /// Loads the package from `dir`.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let read = |name: &str| {
            fs::read(dir.join(name))
                .map_err(|e| format!("cannot read {}: {e}", dir.join(name).display()))
        };
        let header: Header = serde_json::from_slice(&read("terrain.json")?)
            .map_err(|e| format!("terrain.json: {e}"))?;
        let elevation_bytes = read("elevation.f32")?;
        let cells = header.width * header.height;
        if elevation_bytes.len() != cells * 4 {
            return Err(format!(
                "elevation.f32 has {} bytes, expected {}",
                elevation_bytes.len(),
                cells * 4
            ));
        }
        let elevation = elevation_bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        let mask = read("mask.u8")?;
        let band = read("band.u8")?;
        let unit = read("unit.u16")?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect();
        let mut terrain = Self::from_parts(header, elevation, mask, band, unit)?;
        terrain.borders = Borders::load(dir)?.unwrap_or_default();
        Ok(terrain)
    }

    fn from_parts(
        header: Header,
        elevation: Vec<f32>,
        mask: Vec<u8>,
        band: Vec<u8>,
        unit: Vec<u16>,
    ) -> Result<Self, String> {
        let cells = header.width * header.height;
        if header.width < 2 || header.height < 2 {
            return Err("terrain grid is smaller than 2 x 2 cells".into());
        }
        if elevation.len() != cells
            || mask.len() != cells
            || band.len() != cells
            || unit.len() != cells
        {
            return Err("terrain grid files do not match the header size".into());
        }
        let mut terrain = Self {
            width: header.width,
            height: header.height,
            cell_m: header.cell_m,
            crs: header.crs,
            origin: [header.origin_x, header.origin_y],
            elevation_min_m: header.elevation_min_m,
            elevation_max_m: header.elevation_max_m,
            outlet_cell: header.outlet_cell,
            bands: header.bands,
            rivers: header.rivers,
            elevation,
            mask,
            band,
            unit,
            exaggeration: DEFAULT_EXAGGERATION,
            borders: Borders::default(),
            corner_height: Vec::new(),
        };
        terrain.rebuild_corners();
        Ok(terrain)
    }

    /// Sets the vertical exaggeration and recomputes the corner heights.
    pub fn set_exaggeration(&mut self, exaggeration: f32) {
        self.exaggeration = exaggeration;
        self.rebuild_corners();
    }

    /// Height in world units of an elevation in metres.
    pub fn world_height(&self, elevation_m: f32) -> f32 {
        elevation_m / self.cell_m * self.exaggeration
    }

    /// Corner heights: the mean of the up to four cells touching each corner.
    fn rebuild_corners(&mut self) {
        let (w, h) = (self.width, self.height);
        let mut corners = vec![0.0; (w + 1) * (h + 1)];
        for j in 0..=h {
            for i in 0..=w {
                let (mut sum, mut n) = (0.0, 0.0);
                for (di, dj) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    if i >= di && j >= dj && i - di < w && j - dj < h {
                        sum += self.elevation[(j - dj) * w + (i - di)];
                        n += 1.0;
                    }
                }
                corners[j * (w + 1) + i] = self.world_height(sum / n);
            }
        }
        self.corner_height = corners;
    }

    /// Terrain height in world units at the grid position `(x, z)` (cells), bilinear
    /// between corner heights.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let (w, h) = (self.width + 1, self.height + 1);
        let x = x.clamp(0.0, (w - 1) as f32);
        let z = z.clamp(0.0, (h - 1) as f32);
        let (i, j) = (
            (x.floor() as usize).min(w - 2),
            (z.floor() as usize).min(h - 2),
        );
        let (fx, fz) = (x - i as f32, z - j as f32);
        let c = |i: usize, j: usize| self.corner_height[j * w + i];
        let top = c(i, j) * (1.0 - fx) + c(i + 1, j) * fx;
        let bottom = c(i, j + 1) * (1.0 - fx) + c(i + 1, j + 1) * fx;
        top * (1.0 - fz) + bottom * fz
    }

    /// Lowest corner of the map, world units: the level of the sheet around it (`continent.gd`).
    pub fn lowest(&self) -> f32 {
        self.corner_height
            .iter()
            .copied()
            .fold(f32::INFINITY, f32::min)
    }

    /// How far the land has dissolved into the sheet around the map at every cell corner, row by row: 0 in the
    /// catchment and at its edge, 1 along the edge of the grid, between them the share of the way,
    /// `c / (c + e)` with the distances `c` to the catchment and `e` to the grid edge (in cells, chamfer distance).
    pub fn margin_fade(&self) -> Vec<f32> {
        const DIAGONAL: f32 = std::f32::consts::SQRT_2;
        let (w, h) = (self.width + 1, self.height + 1);
        let mut d = vec![f32::INFINITY; w * h];
        for (cell, band) in self.band.iter().enumerate() {
            if *band != OUTSIDE {
                let (i, j) = (cell % self.width, cell / self.width);
                for (di, dj) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    d[(j + dj) * w + i + di] = 0.0;
                }
            }
        }
        // Two passes of a chamfer transform: from the north-west, then from the south-east.
        for j in 0..h {
            for i in 0..w {
                let mut best = d[j * w + i];
                if i > 0 {
                    best = best.min(d[j * w + i - 1] + 1.0);
                }
                if j > 0 {
                    best = best.min(d[(j - 1) * w + i] + 1.0);
                    if i > 0 {
                        best = best.min(d[(j - 1) * w + i - 1] + DIAGONAL);
                    }
                    if i + 1 < w {
                        best = best.min(d[(j - 1) * w + i + 1] + DIAGONAL);
                    }
                }
                d[j * w + i] = best;
            }
        }
        for j in (0..h).rev() {
            for i in (0..w).rev() {
                let mut best = d[j * w + i];
                if i + 1 < w {
                    best = best.min(d[j * w + i + 1] + 1.0);
                }
                if j + 1 < h {
                    best = best.min(d[(j + 1) * w + i] + 1.0);
                    if i + 1 < w {
                        best = best.min(d[(j + 1) * w + i + 1] + DIAGONAL);
                    }
                    if i > 0 {
                        best = best.min(d[(j + 1) * w + i - 1] + DIAGONAL);
                    }
                }
                d[j * w + i] = best;
            }
        }
        (0..w * h)
            .map(|k| {
                let (i, j) = (k % w, k / w);
                let edge = i.min(w - 1 - i).min(j).min(h - 1 - j) as f32;
                match d[k] {
                    0.0 => 0.0,
                    c if c.is_infinite() => 1.0,
                    c => c / (c + edge),
                }
            })
            .collect()
    }

    /// A flat terrain of `width` x `height` cells for tests.
    #[cfg(test)]
    pub fn flat_for_tests(width: usize, height: usize) -> Self {
        let mut t = Self {
            width,
            height,
            cell_m: 250.0,
            crs: String::new(),
            origin: [0.0; 2],
            elevation_min_m: 500.0,
            elevation_max_m: 500.0,
            outlet_cell: [0.0, 0.0],
            bands: Vec::new(),
            rivers: Vec::new(),
            elevation: vec![500.0; width * height],
            mask: vec![1; width * height],
            band: vec![0; width * height],
            unit: vec![0; width * height],
            exaggeration: DEFAULT_EXAGGERATION,
            borders: Borders::default(),
            corner_height: Vec::new(),
        };
        t.rebuild_corners();
        t
    }

    /// Number of bands in the catchment table.
    pub fn band_count(&self) -> usize {
        self.bands
            .iter()
            .map(|b| b.index as usize + 1)
            .max()
            .unwrap_or(0)
    }

    /// Position of `band` in the colour ramp, 0 (lowest band) to 1 (highest).
    pub fn band_t(&self, band: u8) -> f32 {
        let n = self.band_count().max(2) - 1;
        f32::from(band) / n as f32
    }

    /// Flat-shaded terrain: two triangles per cell with unshared vertices.
    ///
    /// Colour is the band colour inside the catchment and a darkened, desaturated
    /// elevation colour outside. `uv.x` is the band index (-1 outside), `uv.y` is 1
    /// inside the catchment and 0 outside.
    pub fn terrain_mesh(&self) -> MeshData {
        let (w, h) = (self.width, self.height);
        let cw = w + 1;
        let mut mesh = MeshData::default();
        let span = (self.elevation_max_m - self.elevation_min_m).max(1.0);
        for j in 0..h {
            for i in 0..w {
                let cell = j * w + i;
                let corner = |di: usize, dj: usize| {
                    [
                        (i + di) as f32,
                        self.corner_height[(j + dj) * cw + i + di],
                        (j + dj) as f32,
                    ]
                };
                let (p00, p10, p01, p11) = (corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1));
                let inside = self.band[cell] != OUTSIDE;
                let (rgb, uv) = if inside {
                    (
                        band_color(self.band_t(self.band[cell])),
                        [f32::from(self.band[cell]), 1.0],
                    )
                } else {
                    let t = (self.elevation[cell] - self.elevation_min_m) / span;
                    let c = band_color(t);
                    let grey = (c[0] + c[1] + c[2]) / 3.0;
                    (
                        std::array::from_fn(|k| (0.5 * c[k] + 0.5 * grey) * 0.8),
                        [-1.0, 0.0],
                    )
                };
                let color = [rgb[0], rgb[1], rgb[2], 1.0];
                let unit = self.unit_at_cell(i, j);
                let triangles = if (i + j) % 2 == 0 {
                    [[p00, p10, p11], [p00, p11, p01]]
                } else {
                    [[p00, p10, p01], [p10, p11, p01]]
                };
                for tri in triangles {
                    let n = normal_of(tri[0], tri[1], tri[2]);
                    for p in tri {
                        mesh.positions.push(p);
                        mesh.normals.push(n);
                        mesh.colors.push(color);
                        mesh.uvs.push(uv);
                        mesh.uv2s.push([unit, 0.0]);
                    }
                }
            }
        }
        mesh
    }

    /// Unit index of cell `(i, j)` as a float for vertex attributes, -1 for none.
    fn unit_at_cell(&self, i: usize, j: usize) -> f32 {
        match self.unit[j * self.width + i] {
            NO_UNIT => -1.0,
            u => f32::from(u),
        }
    }

    /// Unit catchment at the grid position `(x, y)` in cells; the nearest cell with a
    /// unit within three cells if the position itself has none; -1 if there is none.
    pub fn unit_at(&self, x: f32, y: f32) -> f32 {
        let (ci, cj) = (
            (x.floor() as isize).clamp(0, self.width as isize - 1),
            (y.floor() as isize).clamp(0, self.height as isize - 1),
        );
        let mut best: Option<(isize, u16)> = None;
        for dj in -3..=3_isize {
            for di in -3..=3_isize {
                let (i, j) = (ci + di, cj + dj);
                if i < 0 || j < 0 || i >= self.width as isize || j >= self.height as isize {
                    continue;
                }
                let u = self.unit[j as usize * self.width + i as usize];
                let d = di * di + dj * dj;
                if u != NO_UNIT && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, u));
                }
            }
        }
        best.map_or(-1.0, |(_, u)| f32::from(u))
    }

    /// Boundary of the catchment as flat ribbons of `width` world units, lifted by
    /// `lift` above the terrain. All normals point up.
    pub fn outline_mesh(&self, width: f32, lift: f32) -> MeshData {
        let (w, h) = (self.width as isize, self.height as isize);
        let inside = |i: isize, j: isize| {
            i >= 0 && j >= 0 && i < w && j < h && self.band[(j * w + i) as usize] != OUTSIDE
        };
        let mut mesh = MeshData::default();
        let half = width / 2.0;
        for j in 0..h {
            for i in 0..w {
                if !inside(i, j) {
                    continue;
                }
                // (neighbour offset, edge start corner, edge end corner)
                let edges = [
                    ((0, -1), (i, j), (i + 1, j)),
                    ((0, 1), (i, j + 1), (i + 1, j + 1)),
                    ((-1, 0), (i, j), (i, j + 1)),
                    ((1, 0), (i + 1, j), (i + 1, j + 1)),
                ];
                for ((di, dj), a, b) in edges {
                    if inside(i + di, j + dj) {
                        continue;
                    }
                    let (a, b) = ([a.0 as f32, a.1 as f32], [b.0 as f32, b.1 as f32]);
                    // Offset perpendicular to the edge.
                    let (ox, oz) = (half * (b[1] - a[1]).abs(), half * (b[0] - a[0]).abs());
                    let at = |p: [f32; 2], sx: f32, sz: f32| {
                        [
                            p[0] + sx * ox,
                            self.height_at(p[0], p[1]) + lift,
                            p[1] + sz * oz,
                        ]
                    };
                    let quad = [
                        at(a, -1.0, -1.0),
                        at(b, -1.0, -1.0),
                        at(b, 1.0, 1.0),
                        at(a, 1.0, 1.0),
                    ];
                    for k in [0, 1, 2, 0, 2, 3] {
                        mesh.positions.push(quad[k]);
                        mesh.normals.push([0.0, 1.0, 0.0]);
                        mesh.colors.push([0.12, 0.16, 0.22, 1.0]);
                        mesh.uvs.push([0.0, 0.0]);
                    }
                }
            }
        }
        mesh
    }

    /// River ribbons as a triangle list.
    ///
    /// Each vertex sits on the river centreline lifted by `lift`. `normal.xz` is the
    /// unit direction to offset the vertex sideways, `uv.x` is the side (-1 or 1) and
    /// `uv.y` is the upstream area in km2 and `uv2.x` the unit catchment of the point;
    /// the vertex shader scales the offset by a width derived from the unit's outflow.
    pub fn river_mesh(&self, lift: f32) -> MeshData {
        let mut mesh = MeshData::default();
        for line in &self.rivers {
            let positions: Vec<[f32; 2]> = line.iter().map(|p| [p.0, p.1]).collect();
            let sideways = |k: usize| {
                let a = positions[k.saturating_sub(1)];
                let b = positions[(k + 1).min(positions.len() - 1)];
                let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
                let len = (dx * dx + dz * dz).sqrt().max(1e-6);
                [-dz / len, dx / len]
            };
            for k in 0..line.len().saturating_sub(1) {
                let corner = |k: usize, side: f32| {
                    let p = line[k];
                    let n = sideways(k);
                    (
                        [p.0, self.height_at(p.0, p.1) + lift, p.1],
                        [n[0], 0.0, n[1]],
                        [side, p.2],
                        self.unit_at(p.0, p.1),
                    )
                };
                let quad = [
                    corner(k, -1.0),
                    corner(k, 1.0),
                    corner(k + 1, 1.0),
                    corner(k + 1, -1.0),
                ];
                for q in [0, 1, 2, 0, 2, 3] {
                    mesh.positions.push(quad[q].0);
                    mesh.normals.push(quad[q].1);
                    mesh.colors.push([0.25, 0.5, 0.85, 1.0]);
                    mesh.uvs.push(quad[q].2);
                    mesh.uv2s.push([quad[q].3, 0.0]);
                }
            }
        }
        mesh
    }

    /// Largest upstream area of any river point, km2 (the outlet reach).
    pub fn max_river_area_km2(&self) -> f32 {
        self.rivers
            .iter()
            .flatten()
            .map(|p| p.2)
            .fold(0.0, f32::max)
    }

    /// World position of the outlet.
    pub fn outlet_world(&self) -> [f32; 3] {
        let [x, z] = self.outlet_cell;
        [x, self.height_at(x, z), z]
    }

    /// Centre of the grid in world units, with the mean height of the catchment.
    pub fn centre_world(&self) -> [f32; 3] {
        let n = self
            .mask
            .iter()
            .map(|&m| f32::from(m))
            .sum::<f32>()
            .max(1.0);
        let mean: f32 = self
            .elevation
            .iter()
            .zip(&self.mask)
            .map(|(e, &m)| e * f32::from(m))
            .sum::<f32>()
            / n;
        [
            self.width as f32 / 2.0,
            self.world_height(mean),
            self.height as f32 / 2.0,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4 x 3 grid, ramp rising 100 m per column; the middle two columns of the
    /// middle row form the catchment (band 0 and 1).
    fn small() -> Terrain {
        let header = Header {
            width: 4,
            height: 3,
            cell_m: 100.0,
            crs: String::new(),
            origin_x: 0.0,
            origin_y: 0.0,
            elevation_min_m: 0.0,
            elevation_max_m: 300.0,
            outlet_cell: [1.5, 1.5],
            bands: Vec::new(),
            rivers: vec![vec![RiverPoint(1.5, 1.5, 1.0), RiverPoint(2.5, 1.5, 2.0)]],
        };
        let elevation: Vec<f32> = (0..12).map(|k| (k % 4) as f32 * 100.0).collect();
        let mut mask = vec![0; 12];
        let mut band = vec![OUTSIDE; 12];
        mask[5] = 1;
        mask[6] = 1;
        band[5] = 0;
        band[6] = 1;
        let mut unit = vec![NO_UNIT; 12];
        unit[5] = 0;
        unit[6] = 1;
        Terrain::from_parts(header, elevation, mask, band, unit).unwrap()
    }

    #[test]
    fn corner_heights_average_adjacent_cells() {
        let t = small();
        // Interior corner (2, 1) touches cells with columns 1 and 2: mean 150 m,
        // 150 / 100 cells * 2.0 exaggeration = 3.0.
        assert!((t.height_at(2.0, 1.0) - 3.0).abs() < 1e-5);
        // The west edge touches only column 0: 0 m.
        assert!(t.height_at(0.0, 1.0).abs() < 1e-5);
        // Bilinear midpoint between corner (1,1) = 50 m -> 1.0 and (2,1) = 3.0.
        assert!((t.height_at(1.5, 1.0) - 2.0).abs() < 1e-5);
    }

    #[test]
    fn margin_dissolves_from_the_catchment_to_the_grid_edge() {
        let t = small();
        let fade = t.margin_fade();
        assert_eq!(fade.len(), 5 * 4);
        // The catchment covers the corners (1..3, 1..2); every other corner lies on the grid edge.
        for j in 0..4 {
            for i in 0..5 {
                let inside = (1..=3).contains(&i) && (1..=2).contains(&j);
                let expected = if inside { 0.0 } else { 1.0 };
                assert_eq!(fade[j * 5 + i], expected, "corner {i}, {j}");
            }
        }
        // A wider margin passes through every share, and never leaves 0..1.
        let mut wide = Terrain::flat_for_tests(21, 21);
        wide.band = vec![OUTSIDE; 21 * 21];
        wide.band[10 * 21 + 10] = 0;
        let fade = wide.margin_fade();
        let row: Vec<f32> = (0..=10).map(|i| fade[10 * 22 + i]).collect();
        assert_eq!((row[0], row[10]), (1.0, 0.0));
        assert!(row.windows(2).all(|p| p[0] > p[1]), "{row:?}");
        assert!(fade.iter().all(|f| (0.0..=1.0).contains(f)));
    }

    #[test]
    fn terrain_mesh_has_two_flat_triangles_per_cell() {
        let t = small();
        let mesh = t.terrain_mesh();
        assert_eq!(mesh.positions.len(), 4 * 3 * 6);
        assert_eq!(mesh.normals.len(), mesh.positions.len());
        for tri in mesh.normals.chunks(3) {
            assert_eq!(tri[0], tri[1]);
            assert_eq!(tri[1], tri[2]);
            let n = tri[0];
            assert!((n[0] * n[0] + n[1] * n[1] + n[2] * n[2] - 1.0).abs() < 1e-4);
            assert!(n[1] > 0.0, "faces must point up");
        }
        // Cells outside carry band -1, inside carry their band index.
        let inside: Vec<f32> = mesh
            .uvs
            .iter()
            .filter(|uv| uv[1] > 0.5)
            .map(|uv| uv[0])
            .collect();
        assert_eq!(inside.len(), 12);
        assert!(inside.iter().all(|&b| b == 0.0 || b == 1.0));
    }

    #[test]
    fn terrain_mesh_carries_the_unit_of_each_cell() {
        let t = small();
        let mesh = t.terrain_mesh();
        assert_eq!(mesh.uv2s.len(), mesh.positions.len());
        let units: std::collections::BTreeSet<i32> =
            mesh.uv2s.iter().map(|u| u[0] as i32).collect();
        assert_eq!(units, [-1, 0, 1].into_iter().collect());
        // Cell 5 is column 1 of row 1: its six vertices carry unit 0.
        assert!(mesh.uv2s[5 * 6..6 * 6].iter().all(|u| u[0] == 0.0));
    }

    #[test]
    fn river_vertices_carry_the_unit_below_them() {
        let t = small();
        let mesh = t.river_mesh(0.3);
        assert_eq!(mesh.uv2s.len(), mesh.positions.len());
        // First point (1.5, 1.5) lies in cell (1, 1) = unit 0; second in cell (2, 1) = unit 1.
        assert_eq!(t.unit_at(1.5, 1.5), 0.0);
        assert_eq!(t.unit_at(2.5, 1.5), 1.0);
        // A position outside snaps to the nearest unit cell within three cells.
        assert_eq!(t.unit_at(0.5, 0.5), 0.0);
        assert!(mesh.uv2s.iter().all(|u| u[0] == 0.0 || u[0] == 1.0));
    }

    #[test]
    fn outline_surrounds_the_catchment() {
        let t = small();
        // Two adjacent cells: perimeter edges 2 + 2 + 1 + 1 = 6, six vertices each.
        assert_eq!(t.outline_mesh(0.2, 0.1).positions.len(), 6 * 6);
    }

    #[test]
    fn river_mesh_carries_side_and_area() {
        let t = small();
        let mesh = t.river_mesh(0.3);
        assert_eq!(mesh.positions.len(), 6);
        assert!(mesh.uvs.iter().all(|uv| uv[0].abs() == 1.0));
        assert_eq!(t.max_river_area_km2(), 2.0);
        // Sideways direction of an eastward river is along z.
        assert!(mesh.normals[0][0].abs() < 1e-5 && mesh.normals[0][2].abs() > 0.99);
    }

    #[test]
    fn rejects_mismatched_grid_files() {
        let header = Header {
            width: 2,
            height: 2,
            cell_m: 1.0,
            crs: String::new(),
            origin_x: 0.0,
            origin_y: 0.0,
            elevation_min_m: 0.0,
            elevation_max_m: 1.0,
            outlet_cell: [0.0, 0.0],
            bands: Vec::new(),
            rivers: Vec::new(),
        };
        assert!(
            Terrain::from_parts(header, vec![0.0; 3], vec![0; 4], vec![0; 4], vec![0; 4]).is_err()
        );
    }

    #[test]
    fn band_colors_stay_in_unit_range() {
        for k in 0..=20 {
            let c = band_color(k as f32 / 20.0);
            assert!(c.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }
}
