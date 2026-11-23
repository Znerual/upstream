//! Valley-aquifer grid derived from the terrain.
//!
//! The MODFLOW 6 model covers the aquifers of the valleys, not the whole catchment: hillslope
//! rock and karst stay in the game's fast model. The domain is found from the terrain grid
//! alone, so a new region needs only a DEM and the unit labels:
//!
//! 1. depression filling, D8 flow directions and flow accumulation ([`crate::terrain`]);
//! 2. every terrain cell gets the elevation of the first stream cell on its downstream path
//!    (streams drain at least `valley_stream_km2`) and its height above that stream, HAND
//!    (Renno et al. 2008, Remote Sensing of Environment 112, 3469-3481);
//! 3. terrain cells are aggregated to blocks of `cell_m`; a block is part of the aquifer when
//!    its mean HAND is at most `hand_max_m`, its slope (central differences of the block
//!    means) at most `slope_max`, and it lies within `buffer_m` of the catchment; patches
//!    smaller than `min_component_cells` are dropped;
//! 4. the aquifer base lies `base_below_channel_m` below the stream-bed level of the block
//!    (thickness limited to `min_thickness_m` .. `max_thickness_m`);
//! 5. stream cells draining at least `channel_km2` give river length and level per block;
//!    blocks next to the domain boundary count their outer faces for the edge drains.
//!
//! Each block belongs to the unit catchment that holds most of its terrain cells (blocks outside
//! the catchment take the nearest unit), which links recharge, river discharge and pumping of
//! the unit network to the blocks.

use super::settings::Settings;
use crate::terrain::{self, D8, Grid};

/// Grid of the valley aquifer: one layer of square cells, row 0 in the north (as the terrain).
#[derive(Clone, Debug)]
pub struct Valley {
    pub nrow: usize,
    pub ncol: usize,
    /// Terrain cells per block edge.
    pub block: usize,
    /// Edge of a MODFLOW cell, m.
    pub cell_m: f64,
    /// Rows and columns of the terrain grid.
    pub fine_rows: usize,
    pub fine_cols: usize,
    /// Cell belongs to the aquifer.
    pub active: Vec<bool>,
    /// Land surface (block mean), m a.s.l.
    pub top_m: Vec<f64>,
    /// Aquifer base, m a.s.l.
    pub bottom_m: Vec<f64>,
    /// Elevation of the stream that the cell drains to (block mean), m a.s.l.
    pub base_level_m: Vec<f64>,
    /// Unit catchment of the cell (`usize::MAX` where none is near).
    pub unit: Vec<usize>,
    /// Hydraulic conductivity, m/s.
    pub conductivity_ms: Vec<f64>,
    /// Specific yield, dimensionless.
    pub specific_yield: Vec<f64>,
    /// Length of stream channel in the cell, m (0 without river).
    pub river_length_m: Vec<f64>,
    /// Water-surface elevation of the channel in the DEM, m a.s.l. (lowest channel cell).
    pub river_level_m: Vec<f64>,
    /// Faces towards inactive cells or the grid edge.
    pub edge_faces: Vec<u8>,
}

impl Valley {
    pub fn index(&self, row: usize, col: usize) -> usize {
        row * self.ncol + col
    }

    /// Indices of the active cells in ascending order.
    pub fn active_cells(&self) -> Vec<usize> {
        (0..self.active.len()).filter(|&i| self.active[i]).collect()
    }

    pub fn n_active(&self) -> usize {
        self.active.iter().filter(|&&a| a).count()
    }

    /// Plan area of one cell, m2.
    pub fn cell_area_m2(&self) -> f64 {
        self.cell_m * self.cell_m
    }

    /// Cell that contains the terrain cell (`row`, `col`), if inside the grid.
    pub fn cell_of_terrain(&self, row: usize, col: usize) -> Option<usize> {
        (row < self.fine_rows && col < self.fine_cols)
            .then(|| (row / self.block) * self.ncol + col / self.block)
    }

    /// Active cell nearest to `cell` within `radius` cells (Chebyshev), preferring the closest.
    pub fn nearest_active(&self, cell: usize, radius: usize) -> Option<(usize, f64)> {
        let (r0, c0) = ((cell / self.ncol) as isize, (cell % self.ncol) as isize);
        let radius = radius as isize;
        let mut best: Option<(usize, f64)> = None;
        for r in (r0 - radius).max(0)..=(r0 + radius).min(self.nrow as isize - 1) {
            for c in (c0 - radius).max(0)..=(c0 + radius).min(self.ncol as isize - 1) {
                let i = r as usize * self.ncol + c as usize;
                if self.active[i] {
                    let d = (((r - r0).pow(2) + (c - c0).pow(2)) as f64).sqrt() * self.cell_m;
                    if best.is_none_or(|(_, bd)| d < bd) {
                        best = Some((i, d));
                    }
                }
            }
        }
        best
    }

    /// Active cells of every unit catchment (`units` units).
    pub fn cells_by_unit(&self, units: usize) -> Vec<Vec<usize>> {
        let mut out = vec![Vec::new(); units];
        for i in self.active_cells() {
            if self.unit[i] < units {
                out[self.unit[i]].push(i);
            }
        }
        out
    }
}

/// Builds the valley grid from the terrain.
///
/// `dem` in m, `labels` the unit of every terrain cell (`usize::MAX` outside the catchment),
/// `fine_m` the terrain cell size, `conductivity_ms` and `specific_yield` the properties of the
/// valley fill (from the region's aquifer table, times the scales of `settings`).
pub fn build(
    dem: &Grid<f64>,
    labels: &[usize],
    fine_m: f64,
    settings: &Settings,
    conductivity_ms: f64,
    specific_yield: f64,
) -> Result<Valley, String> {
    if labels.len() != dem.data.len() {
        return Err("unit labels do not match the terrain grid".into());
    }
    let block = ((settings.cell_m / fine_m).round() as usize).max(1);
    let (rows, cols) = (dem.rows, dem.cols);
    let (nrow, ncol) = (rows.div_ceil(block), cols.div_ceil(block));
    let n = nrow * ncol;
    let fine_cell_km2 = fine_m * fine_m / 1e6;

    let filled = terrain::fill_depressions(dem);
    let dirs = terrain::flow_directions(&filled);
    let acc = terrain::accumulation(&dirs);
    let valley_cells = settings.valley_stream_km2 / fine_cell_km2;
    let channel_cells = settings.channel_km2 / fine_cell_km2;

    // Elevation of the first valley stream cell on the downstream path (downstream first).
    let mut base = vec![f64::NAN; dem.data.len()];
    for i in terrain::upstream_first_order(&dirs).into_iter().rev() {
        base[i] = if acc.data[i] >= valley_cells {
            filled.data[i]
        } else {
            terrain::downstream(&dirs, i).map_or(f64::NAN, |j| base[j])
        };
    }

    // Aggregate to blocks.
    let mut z_sum = vec![0.0; n];
    let mut z_n = vec![0u32; n];
    let mut hand_sum = vec![0.0; n];
    let mut base_sum = vec![0.0; n];
    let mut base_n = vec![0u32; n];
    let mut river_len = vec![0.0; n];
    let mut river_level = vec![f64::INFINITY; n];
    let mut label_counts: Vec<Vec<(usize, u32)>> = vec![Vec::new(); n];
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            let b = (r / block) * ncol + c / block;
            let z = dem.data[i];
            if z.is_nan() {
                continue;
            }
            z_sum[b] += z;
            z_n[b] += 1;
            if base[i].is_finite() {
                base_sum[b] += base[i];
                hand_sum[b] += (z - base[i]).max(0.0);
                base_n[b] += 1;
            }
            if acc.data[i] >= channel_cells {
                let diagonal = dirs.data[i] < 8 && dirs.data[i] % 2 == 1;
                river_len[b] += fine_m
                    * if diagonal {
                        std::f64::consts::SQRT_2
                    } else {
                        1.0
                    };
                river_level[b] = river_level[b].min(filled.data[i]);
            }
            let l = labels[i];
            if l != usize::MAX {
                match label_counts[b].iter_mut().find(|(k, _)| *k == l) {
                    Some(e) => e.1 += 1,
                    None => label_counts[b].push((l, 1)),
                }
            }
        }
    }
    let per_block = (block * block) as f64;
    let z_mean: Vec<f64> = (0..n)
        .map(|b| {
            if z_n[b] as f64 >= 0.5 * per_block {
                z_sum[b] / z_n[b] as f64
            } else {
                f64::NAN
            }
        })
        .collect();

    // Units: majority label; the others take the nearest labelled block within the buffer.
    let mut unit = vec![usize::MAX; n];
    let mut distance = vec![usize::MAX; n];
    let mut queue = std::collections::VecDeque::new();
    for b in 0..n {
        if let Some(&(l, _)) = label_counts[b].iter().max_by_key(|(_, k)| *k) {
            unit[b] = l;
            distance[b] = 0;
            queue.push_back(b);
        }
    }
    let buffer_blocks = (settings.buffer_m / (block as f64 * fine_m)).ceil() as usize;
    while let Some(b) = queue.pop_front() {
        if distance[b] >= buffer_blocks {
            continue;
        }
        let (r, c) = ((b / ncol) as isize, (b % ncol) as isize);
        for (dr, dc) in D8 {
            let (nr, nc) = (r + dr, c + dc);
            if nr < 0 || nc < 0 || nr >= nrow as isize || nc >= ncol as isize {
                continue;
            }
            let nb = nr as usize * ncol + nc as usize;
            if distance[nb] == usize::MAX {
                distance[nb] = distance[b] + 1;
                unit[nb] = unit[b];
                queue.push_back(nb);
            }
        }
    }

    // Slope of the block means (central differences, one-sided at gaps).
    let slope: Vec<f64> = (0..n)
        .map(|b| {
            let (r, c) = (b / ncol, b % ncol);
            let z = z_mean[b];
            let at = |rr: isize, cc: isize| -> f64 {
                if rr < 0 || cc < 0 || rr >= nrow as isize || cc >= ncol as isize {
                    return z;
                }
                let v = z_mean[rr as usize * ncol + cc as usize];
                if v.is_nan() { z } else { v }
            };
            let (r, c) = (r as isize, c as isize);
            let gy = (at(r + 1, c) - at(r - 1, c)) / (2.0 * block as f64 * fine_m);
            let gx = (at(r, c + 1) - at(r, c - 1)) / (2.0 * block as f64 * fine_m);
            gx.hypot(gy)
        })
        .collect();

    let mut active: Vec<bool> = (0..n)
        .map(|b| {
            unit[b] != usize::MAX
                && z_mean[b].is_finite()
                && base_n[b] as f64 >= 0.5 * per_block
                && hand_sum[b] / (base_n[b] as f64) <= settings.hand_max_m
                && slope[b] <= settings.slope_max
        })
        .collect();

    // Drop small patches (4-neighbour components).
    let mut seen = vec![false; n];
    for start in 0..n {
        if !active[start] || seen[start] {
            continue;
        }
        let mut patch = vec![start];
        seen[start] = true;
        let mut k = 0;
        while k < patch.len() {
            let b = patch[k];
            k += 1;
            let (r, c) = (b / ncol, b % ncol);
            let mut next = Vec::with_capacity(4);
            if r > 0 {
                next.push(b - ncol);
            }
            if r + 1 < nrow {
                next.push(b + ncol);
            }
            if c > 0 {
                next.push(b - 1);
            }
            if c + 1 < ncol {
                next.push(b + 1);
            }
            for nb in next {
                if active[nb] && !seen[nb] {
                    seen[nb] = true;
                    patch.push(nb);
                }
            }
        }
        if patch.len() < settings.min_component_cells {
            for b in patch {
                active[b] = false;
            }
        }
    }

    let mut top = vec![0.0; n];
    let mut bottom = vec![0.0; n];
    let mut base_level = vec![0.0; n];
    for b in 0..n {
        if !active[b] {
            continue;
        }
        top[b] = z_mean[b];
        base_level[b] = base_sum[b] / base_n[b] as f64;
        let mut bot = base_level[b] - settings.base_below_channel_m;
        bot = bot.max(top[b] - settings.max_thickness_m);
        bot = bot.min(top[b] - settings.min_thickness_m);
        bottom[b] = bot;
    }
    let mut edge_faces = vec![0u8; n];
    for b in 0..n {
        if !active[b] {
            continue;
        }
        let (r, c) = (b / ncol, b % ncol);
        let open = |ok: bool, nb: usize| !ok || !active[nb];
        edge_faces[b] = [
            open(r > 0, b.wrapping_sub(ncol)),
            open(r + 1 < nrow, b + ncol),
            open(c > 0, b.wrapping_sub(1)),
            open(c + 1 < ncol, b + 1),
        ]
        .iter()
        .filter(|&&o| o)
        .count() as u8;
    }
    for b in 0..n {
        if !active[b] || river_len[b] == 0.0 {
            river_len[b] = 0.0;
            river_level[b] = f64::NAN;
        }
    }
    let valley = Valley {
        nrow,
        ncol,
        block,
        cell_m: block as f64 * fine_m,
        fine_rows: rows,
        fine_cols: cols,
        top_m: top,
        bottom_m: bottom,
        base_level_m: base_level,
        unit,
        conductivity_ms: vec![conductivity_ms * settings.conductivity_scale; n],
        specific_yield: vec![(specific_yield * settings.specific_yield_scale).clamp(0.001, 0.5); n],
        river_length_m: river_len,
        river_level_m: river_level,
        edge_faces,
        active,
    };
    if valley.n_active() == 0 {
        return Err(
            "no valley aquifer found: relax valley_stream_km2, hand_max_m or slope_max".into(),
        );
    }
    Ok(valley)
}

impl Valley {
    /// A rectangular valley of identical cells (idealised experiments and tests): flat land at
    /// `top_m`, base at `bottom_m`, one unit (0), no river, no edge drains.
    pub fn rectangle(
        nrow: usize,
        ncol: usize,
        cell_m: f64,
        top_m: f64,
        bottom_m: f64,
        conductivity_ms: f64,
        specific_yield: f64,
    ) -> Self {
        let n = nrow * ncol;
        Self {
            nrow,
            ncol,
            block: 1,
            cell_m,
            fine_rows: nrow,
            fine_cols: ncol,
            active: vec![true; n],
            top_m: vec![top_m; n],
            bottom_m: vec![bottom_m; n],
            base_level_m: vec![bottom_m; n],
            unit: vec![0; n],
            conductivity_ms: vec![conductivity_ms; n],
            specific_yield: vec![specific_yield; n],
            river_length_m: vec![0.0; n],
            river_level_m: vec![f64::NAN; n],
            edge_faces: vec![0; n],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modflow::settings::COMMON_DEFAULTS;

    /// A 60 x 60 terrain at 25 m with a valley floor (columns 25..35) that drains to a central
    /// channel and to the south, slightly rising toward the north, between steep valley walls.
    pub fn synthetic_terrain() -> (Grid<f64>, Vec<usize>) {
        let (rows, cols) = (60, 60);
        let mut z = vec![0.0; rows * cols];
        for r in 0..rows {
            for c in 0..cols {
                let floor = 200.0 + (rows - 1 - r) as f64 * 0.05;
                let off = (c as f64 - 29.5).abs() - 5.0;
                // A shallow channel along the centre drains the floor.
                z[r * cols + c] =
                    floor + 0.1 * (c as f64 - 29.5).abs() + if off > 0.0 { off * 6.0 } else { 0.0 };
            }
        }
        (Grid::new(rows, cols, z), vec![0; rows * cols])
    }

    pub fn settings(extra: &str) -> Settings {
        Settings::from_tables(&[COMMON_DEFAULTS, extra]).unwrap()
    }

    #[test]
    fn valley_floor_is_found_and_walls_are_excluded() {
        let (dem, labels) = synthetic_terrain();
        // 25 m terrain cells, 50 m blocks; the stream threshold of 0.5 km2 is 800 cells.
        let s = settings(
            "[modflow]\ncell_m = 50\nvalley_stream_km2 = 0.2\nchannel_km2 = 0.2\nhand_max_m = 5\nslope_max = 0.03\nmin_component_cells = 5\nbuffer_m = 0\n",
        );
        let v = build(&dem, &labels, 25.0, &s, 1e-3, 0.2).unwrap();
        assert_eq!(v.block, 2);
        let active = v.n_active();
        assert!(active > 100, "only {active} cells");
        // Every active cell lies on the floor: columns 25..35 of the terrain are blocks 12..18.
        for i in v.active_cells() {
            let c = i % v.ncol;
            assert!((11..=18).contains(&c), "wall cell {c} is active");
            assert!(v.bottom_m[i] < v.top_m[i] - 1.9);
            assert_eq!(v.unit[i], 0);
        }
        assert!(
            v.active_cells().iter().any(|&i| v.river_length_m[i] > 0.0),
            "channel cells expected"
        );
        assert!(v.edge_faces.iter().any(|&f| f > 0));
    }

    #[test]
    fn nearest_active_and_unit_lookup() {
        let (dem, labels) = synthetic_terrain();
        let s = settings(
            "[modflow]\ncell_m = 50\nvalley_stream_km2 = 0.2\nchannel_km2 = 0.2\nhand_max_m = 5\nslope_max = 0.03\nmin_component_cells = 5\nbuffer_m = 0\n",
        );
        let v = build(&dem, &labels, 25.0, &s, 1e-3, 0.2).unwrap();
        let cell = v.cell_of_terrain(30, 5).unwrap();
        assert!(!v.active[cell]);
        let (near, d) = v.nearest_active(cell, 20).unwrap();
        assert!(v.active[near] && d > 0.0);
        assert!(v.cells_by_unit(1)[0].len() == v.n_active());
    }
}
