//! Terrain analysis on a regular elevation grid: depression filling, D8 flow directions,
//! flow accumulation, catchment delineation and unit catchments for a coarse river network.
//!
//! - Depression filling: Priority-Flood with epsilon (Barnes, Lehman and Mulla 2014,
//!   Computers and Geosciences 62, 117-127, algorithm 3). Every filled cell is raised to
//!   the next representable value above its spill neighbour, so every cell has a strictly
//!   descending path to the grid edge or to a no-data cell.
//! - Flow directions: D8 steepest descent (O'Callaghan and Mark 1984, Computer Vision,
//!   Graphics and Image Processing 28, 323-344), slope = drop / distance with diagonal
//!   distance sqrt(2).
//! - Unit catchments: the fine grid is divided into coarse blocks; each block's outlet is
//!   its fine cell with the largest upstream area. Every fine cell belongs to the first
//!   block outlet on its downstream path, and each block's downstream neighbour is the
//!   block whose outlet its flow path reaches next. This follows the outlet-pixel idea of
//!   the FLOW upscaling method (Yamazaki et al. 2009, Water Resources Research 45,
//!   W09512), simplified to plain outlet-to-outlet tracing.
//!
//! No-data cells are `f64::NAN`. Rows run from north to south.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// D8 neighbour offsets (row, column): N, NE, E, SE, S, SW, W, NW.
pub const D8: [(isize, isize); 8] = [
    (-1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
    (1, 0),
    (1, -1),
    (0, -1),
    (-1, -1),
];

/// Flow direction code for a cell that drains off the grid or into no-data.
pub const OUTLET: u8 = 254;
/// Flow direction code for a no-data cell.
pub const NO_DATA: u8 = 255;

/// A regular grid stored row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid<T> {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<T>,
}

impl<T: Clone> Grid<T> {
    pub fn filled(rows: usize, cols: usize, value: T) -> Self {
        Self {
            rows,
            cols,
            data: vec![value; rows * cols],
        }
    }
}

impl<T> Grid<T> {
    pub fn new(rows: usize, cols: usize, data: Vec<T>) -> Self {
        assert_eq!(data.len(), rows * cols, "grid size mismatch");
        Self { rows, cols, data }
    }

    pub fn index(&self, row: usize, col: usize) -> usize {
        row * self.cols + col
    }

    pub fn row_col(&self, index: usize) -> (usize, usize) {
        (index / self.cols, index % self.cols)
    }

    /// Index of the neighbour in direction `d`, if inside the grid.
    pub fn neighbour(&self, index: usize, d: usize) -> Option<usize> {
        let (r, c) = self.row_col(index);
        let (dr, dc) = D8[d];
        let (nr, nc) = (r as isize + dr, c as isize + dc);
        (nr >= 0 && nc >= 0 && (nr as usize) < self.rows && (nc as usize) < self.cols)
            .then(|| nr as usize * self.cols + nc as usize)
    }
}

/// Elevation ordered for the priority queue (lowest first via `Reverse`).
#[derive(Clone, Copy, PartialEq)]
struct Key(f64, usize);

impl Eq for Key {}

impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Key {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0).then(self.1.cmp(&other.1))
    }
}

/// Fills depressions with Priority-Flood+epsilon and returns the filled elevations.
pub fn fill_depressions(dem: &Grid<f64>) -> Grid<f64> {
    let mut filled = dem.clone();
    let mut closed = vec![false; dem.data.len()];
    let mut queue = BinaryHeap::new();

    // Seed with valid cells on the grid edge or next to no-data.
    for (i, done) in closed.iter_mut().enumerate() {
        if dem.data[i].is_nan() {
            *done = true;
            continue;
        }
        let border = (0..8).any(|d| dem.neighbour(i, d).is_none_or(|n| dem.data[n].is_nan()));
        if border {
            *done = true;
            queue.push(Reverse(Key(dem.data[i], i)));
        }
    }
    while let Some(Reverse(Key(z, i))) = queue.pop() {
        for d in 0..8 {
            let Some(n) = dem.neighbour(i, d) else {
                continue;
            };
            if closed[n] {
                continue;
            }
            closed[n] = true;
            if filled.data[n] <= z {
                filled.data[n] = z.next_up();
            }
            queue.push(Reverse(Key(filled.data[n], n)));
        }
    }
    filled
}

/// D8 flow directions on a depression-free grid: index into [`D8`], [`OUTLET`] or [`NO_DATA`].
pub fn flow_directions(filled: &Grid<f64>) -> Grid<u8> {
    let mut dirs = Grid::filled(filled.rows, filled.cols, NO_DATA);
    for i in 0..filled.data.len() {
        let z = filled.data[i];
        if z.is_nan() {
            continue;
        }
        let mut best = (0.0, OUTLET);
        let mut drains_off_grid = false;
        for (d, (dr, dc)) in D8.iter().enumerate() {
            match filled.neighbour(i, d) {
                Some(n) if !filled.data[n].is_nan() => {
                    let distance = if dr * dc == 0 {
                        1.0
                    } else {
                        std::f64::consts::SQRT_2
                    };
                    let slope = (z - filled.data[n]) / distance;
                    if slope > best.0 {
                        best = (slope, d as u8);
                    }
                }
                _ => drains_off_grid = true,
            }
        }
        // Border cells without a lower inner neighbour drain off the grid.
        dirs.data[i] = if best.1 == OUTLET && !drains_off_grid {
            OUTLET
        } else {
            best.1
        };
    }
    dirs
}

/// Downstream cell of `i`, or `None` for outlets and no-data.
pub fn downstream(dirs: &Grid<u8>, i: usize) -> Option<usize> {
    match dirs.data[i] {
        d if (d as usize) < 8 => dirs.neighbour(i, d as usize),
        _ => None,
    }
}

/// Cells ordered so that every cell comes before its downstream cell (Kahn's algorithm).
pub fn upstream_first_order(dirs: &Grid<u8>) -> Vec<usize> {
    let n = dirs.data.len();
    let mut inflow = vec![0u8; n];
    for i in 0..n {
        if let Some(j) = downstream(dirs, i) {
            inflow[j] += 1;
        }
    }
    let mut order: Vec<usize> = (0..n)
        .filter(|&i| inflow[i] == 0 && dirs.data[i] != NO_DATA)
        .collect();
    let mut k = 0;
    while k < order.len() {
        if let Some(j) = downstream(dirs, order[k]) {
            inflow[j] -= 1;
            if inflow[j] == 0 {
                order.push(j);
            }
        }
        k += 1;
    }
    order
}

/// Number of cells draining through each cell, including itself (0 for no-data).
pub fn accumulation(dirs: &Grid<u8>) -> Grid<f64> {
    let mut acc = Grid::filled(dirs.rows, dirs.cols, 0.0);
    for i in upstream_first_order(dirs) {
        acc.data[i] += 1.0;
        if let Some(j) = downstream(dirs, i) {
            acc.data[j] += acc.data[i];
        }
    }
    acc
}

/// Mask of the cells draining through `outlet`, including the outlet.
pub fn catchment_mask(dirs: &Grid<u8>, outlet: usize) -> Vec<bool> {
    let mut inside = vec![false; dirs.data.len()];
    inside[outlet] = true;
    // Downstream-first order: a cell is inside if its downstream cell is inside.
    for i in upstream_first_order(dirs).into_iter().rev() {
        if let Some(j) = downstream(dirs, i)
            && inside[j]
        {
            inside[i] = true;
        }
    }
    inside
}

/// The cell within `radius` cells of (`row`, `col`) whose accumulation is closest to
/// `target_cells`.
pub fn snap_outlet(
    acc: &Grid<f64>,
    row: usize,
    col: usize,
    radius: usize,
    target_cells: f64,
) -> usize {
    let mut best = (f64::INFINITY, acc.index(row, col));
    for r in row.saturating_sub(radius)..=(row + radius).min(acc.rows - 1) {
        for c in col.saturating_sub(radius)..=(col + radius).min(acc.cols - 1) {
            let i = acc.index(r, c);
            let miss = (acc.data[i] - target_cells).abs();
            if miss < best.0 {
                best = (miss, i);
            }
        }
    }
    best.1
}

/// One unit catchment of the coarse river network.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// Fine cell index of the unit's outlet.
    pub outlet: usize,
    /// Index of the downstream unit, `None` if the flow leaves the grid.
    pub downstream: Option<usize>,
    /// Number of fine cells draining to this outlet without passing another outlet.
    pub cells: usize,
    /// Fine cells upstream of the outlet, including all upstream units.
    pub upstream_cells: f64,
    /// Flow-path length from this outlet to the downstream outlet, in fine-cell widths.
    pub reach_length: f64,
}

/// Coarse river network: units and the unit label of every fine cell.
#[derive(Clone, Debug)]
pub struct Network {
    pub units: Vec<Unit>,
    /// Unit index per fine cell; `usize::MAX` for no-data or cells outside `mask`.
    pub label: Vec<usize>,
}

/// Builds unit catchments from `factor` x `factor` blocks of the fine grid, restricted to
/// the cells where `mask` is true (pass all-true for the whole grid). Units smaller than
/// `min_cells` are merged into the unit downstream of them.
pub fn unit_catchments(
    dirs: &Grid<u8>,
    acc: &Grid<f64>,
    factor: usize,
    min_cells: usize,
    mask: &[bool],
) -> Network {
    assert!(factor >= 1, "factor must be at least 1");
    let block_rows = dirs.rows.div_ceil(factor);
    let block_cols = dirs.cols.div_ceil(factor);

    // Outlet of each block: the masked cell with the largest accumulation.
    let mut block_outlet: Vec<Option<usize>> = vec![None; block_rows * block_cols];
    for (i, (&inside, &dir)) in mask.iter().zip(&dirs.data).enumerate() {
        if !inside || dir == NO_DATA {
            continue;
        }
        let (r, c) = dirs.row_col(i);
        let b = (r / factor) * block_cols + c / factor;
        if block_outlet[b].is_none_or(|o| acc.data[i] > acc.data[o]) {
            block_outlet[b] = Some(i);
        }
    }
    let mut outlets: Vec<usize> = block_outlet.into_iter().flatten().collect();
    // A mask with several exits (a country model, `crate::country`): every cell where at least
    // `min_cells` leave the mask is an outlet too, otherwise a river leaving the mask inside a
    // block whose largest river is another one would belong to no unit. A single catchment has
    // one exit, its outlet, which is its block's outlet already.
    {
        let known: std::collections::HashSet<usize> = outlets.iter().copied().collect();
        for (i, &inside) in mask.iter().enumerate() {
            if inside
                && dirs.data[i] != NO_DATA
                && acc.data[i] >= min_cells as f64
                && downstream(dirs, i).is_none_or(|j| !mask[j])
                && !known.contains(&i)
            {
                outlets.push(i);
            }
        }
    }
    let downstream_first: Vec<usize> = upstream_first_order(dirs).into_iter().rev().collect();

    // Label cells with the first outlet downstream; drop outlets whose own area is below
    // `min_cells` (slivers of blocks cut by the mask edge) unless nothing drains past them,
    // and relabel until every remaining unit is large enough.
    let (unit_of_outlet, label) = loop {
        let mut unit_of_outlet = vec![usize::MAX; dirs.data.len()];
        for (u, &o) in outlets.iter().enumerate() {
            unit_of_outlet[o] = u;
        }
        let mut label = vec![usize::MAX; dirs.data.len()];
        for &i in &downstream_first {
            if !mask[i] {
                continue;
            }
            label[i] = if unit_of_outlet[i] != usize::MAX {
                unit_of_outlet[i]
            } else {
                downstream(dirs, i).map_or(usize::MAX, |j| label[j])
            };
        }
        let mut cells = vec![0usize; outlets.len()];
        for &l in label.iter().filter(|&&l| l != usize::MAX) {
            cells[l] += 1;
        }
        let terminal = |o: usize| downstream(dirs, o).is_none_or(|j| !mask[j]);
        let keep: Vec<usize> = outlets
            .iter()
            .zip(&cells)
            .filter(|&(&o, &n)| n >= min_cells || terminal(o))
            .map(|(&o, _)| o)
            .collect();
        if keep.len() == outlets.len() {
            break (unit_of_outlet, label);
        }
        outlets = keep;
    };

    // Cells that drain out of the mask through no outlet (slivers along the edge of a mask with
    // several exits, smaller than a unit) join the unit of a neighbouring cell; their runoff then
    // enters that unit's reach. A single catchment has none.
    let mut label = label;
    loop {
        let mut changed = false;
        for i in 0..label.len() {
            if label[i] != usize::MAX || !mask[i] || dirs.data[i] == NO_DATA {
                continue;
            }
            if let Some(l) = (0..8)
                .filter_map(|d| dirs.neighbour(i, d))
                .map(|n| label[n])
                .find(|&l| l != usize::MAX)
            {
                label[i] = l;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut units: Vec<Unit> = outlets
        .iter()
        .map(|&o| Unit {
            outlet: o,
            downstream: None,
            cells: 0,
            upstream_cells: acc.data[o],
            reach_length: 0.0,
        })
        .collect();
    for &l in &label {
        if l != usize::MAX {
            units[l].cells += 1;
        }
    }
    // Trace each outlet downstream to the next outlet.
    for unit in &mut units {
        let mut i = unit.outlet;
        let mut length = 0.0;
        while let Some(j) = downstream(dirs, i) {
            let d = dirs.data[i] as usize;
            length += if D8[d].0 * D8[d].1 == 0 {
                1.0
            } else {
                std::f64::consts::SQRT_2
            };
            if !mask[j] {
                break;
            }
            if unit_of_outlet[j] != usize::MAX {
                unit.downstream = Some(unit_of_outlet[j]);
                break;
            }
            i = j;
        }
        unit.reach_length = length;
    }
    Network { units, label }
}

/// Neighbour relation between two units: shared boundary and centre distance, both in
/// fine-cell widths.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitLink {
    pub a: usize,
    pub b: usize,
    /// Number of fine-cell edges shared by the two units (4-neighbour adjacency).
    pub shared_edges: usize,
    /// Distance between the unit centroids, in fine-cell widths.
    pub distance: f64,
}

/// Centroid (row, column) of every unit from the fine-cell labels.
pub fn unit_centroids(label: &[usize], cols: usize, units: usize) -> Vec<(f64, f64)> {
    let mut sum = vec![(0.0, 0.0, 0usize); units];
    for (i, &l) in label.iter().enumerate() {
        if l < units {
            let (r, c) = (i / cols, i % cols);
            sum[l].0 += r as f64;
            sum[l].1 += c as f64;
            sum[l].2 += 1;
        }
    }
    sum.into_iter()
        .map(|(r, c, n)| (r / n.max(1) as f64, c / n.max(1) as f64))
        .collect()
}

/// Links between units that share at least one fine-cell edge, with `a < b`.
pub fn unit_links(label: &[usize], rows: usize, cols: usize, units: usize) -> Vec<UnitLink> {
    let mut shared = std::collections::BTreeMap::<(usize, usize), usize>::new();
    for r in 0..rows {
        for c in 0..cols {
            let a = label[r * cols + c];
            if a >= units {
                continue;
            }
            for (nr, nc) in [(r + 1, c), (r, c + 1)] {
                if nr < rows && nc < cols {
                    let b = label[nr * cols + nc];
                    if b < units && b != a {
                        *shared.entry((a.min(b), a.max(b))).or_default() += 1;
                    }
                }
            }
        }
    }
    let centroids = unit_centroids(label, cols, units);
    shared
        .into_iter()
        .map(|((a, b), n)| {
            let (ra, ca) = centroids[a];
            let (rb, cb) = centroids[b];
            UnitLink {
                a,
                b,
                shared_edges: n,
                distance: (ra - rb).hypot(ca - cb),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A valley: elevation rises away from a central column and towards the north,
    /// so everything drains to the bottom of the central column.
    fn valley(rows: usize, cols: usize) -> Grid<f64> {
        let mid = cols / 2;
        let data = (0..rows * cols)
            .map(|i| {
                let (r, c) = (i / cols, i % cols);
                10.0 * (c as f64 - mid as f64).abs() + (rows - r) as f64
            })
            .collect();
        Grid::new(rows, cols, data)
    }

    #[test]
    fn filling_removes_every_pit() {
        let mut dem = valley(9, 9);
        let pit = dem.index(4, 4);
        dem.data[pit] = -50.0; // a deep pit in the valley floor
        let filled = fill_depressions(&dem);
        let dirs = flow_directions(&filled);
        for i in 0..dirs.data.len() {
            let (r, c) = dirs.row_col(i);
            let border = r == 0 || c == 0 || r == dirs.rows - 1 || c == dirs.cols - 1;
            if !border {
                assert!(
                    (dirs.data[i] as usize) < 8,
                    "inner cell {r},{c} has no outflow"
                );
            }
        }
        assert!(
            filled.data[pit] > dem.data[dem.index(5, 4)],
            "pit must be raised to its spill level"
        );
    }

    #[test]
    fn filling_keeps_cells_that_already_drain() {
        let dem = valley(7, 7);
        let filled = fill_depressions(&dem);
        assert_eq!(filled, dem);
    }

    #[test]
    fn valley_drains_to_its_lowest_edge_cell() {
        let dem = valley(9, 9);
        let dirs = flow_directions(&fill_depressions(&dem));
        let acc = accumulation(&dirs);
        let outlet = dem.index(8, 4);
        let max = acc.data.iter().cloned().fold(0.0, f64::max);
        assert_eq!(acc.data[outlet], max);
        // Inner cells all drain through the outlet; cells on the side edges drain off grid.
        assert!(max >= 7.0 * 7.0, "accumulation at outlet {max}");
    }

    #[test]
    fn accumulation_sums_to_cell_count_over_outlets() {
        let dem = valley(12, 10);
        let dirs = flow_directions(&fill_depressions(&dem));
        let acc = accumulation(&dirs);
        let at_outlets: f64 = (0..dirs.data.len())
            .filter(|&i| downstream(&dirs, i).is_none())
            .map(|i| acc.data[i])
            .sum();
        assert_eq!(at_outlets, 120.0);
    }

    #[test]
    fn no_data_cells_are_skipped_and_act_as_edges() {
        let mut dem = valley(6, 6);
        let hole = dem.index(2, 2);
        dem.data[hole] = f64::NAN;
        let dirs = flow_directions(&fill_depressions(&dem));
        assert_eq!(dirs.data[dem.index(2, 2)], NO_DATA);
        let acc = accumulation(&dirs);
        assert_eq!(acc.data[dem.index(2, 2)], 0.0);
        let total: f64 = (0..dirs.data.len())
            .filter(|&i| dirs.data[i] != NO_DATA && downstream(&dirs, i).is_none())
            .map(|i| acc.data[i])
            .sum();
        assert_eq!(total, 35.0);
    }

    #[test]
    fn catchment_mask_matches_accumulation() {
        let dem = valley(10, 9);
        let dirs = flow_directions(&fill_depressions(&dem));
        let acc = accumulation(&dirs);
        let outlet = dem.index(6, 4);
        let mask = catchment_mask(&dirs, outlet);
        assert_eq!(mask.iter().filter(|&&m| m).count() as f64, acc.data[outlet]);
    }

    #[test]
    fn snapping_finds_the_cell_with_the_target_area() {
        let dem = valley(10, 9);
        let dirs = flow_directions(&fill_depressions(&dem));
        let acc = accumulation(&dirs);
        let target = acc.data[dem.index(7, 4)];
        let snapped = snap_outlet(&acc, 7, 6, 3, target);
        assert_eq!(acc.data[snapped], target);
    }

    /// A mask with two exits in one block (a country draining through two rivers): the second
    /// river gets its own outlet unit, and every masked cell belongs to a unit.
    #[test]
    fn several_exits_in_one_block_each_get_a_unit() {
        // West half drains south along column 2, east half drains north along column 7.
        let (rows, cols) = (10usize, 10usize);
        let data = (0..rows * cols)
            .map(|i| {
                let (r, c) = (i / cols, i % cols);
                if c < 5 {
                    5.0 * (c as f64 - 2.0).abs() + (rows - r) as f64
                } else {
                    5.0 * (c as f64 - 7.0).abs() + r as f64
                }
            })
            .collect();
        let dem = Grid::new(rows, cols, data);
        let dirs = flow_directions(&fill_depressions(&dem));
        let acc = accumulation(&dirs);
        let mask = vec![true; rows * cols];
        let net = unit_catchments(&dirs, &acc, 10, 5, &mask);
        assert!(net.units.len() >= 2, "one unit per exit: {:?}", net.units);
        assert!(net.units.iter().all(|u| u.downstream.is_none()));
        assert!(
            net.label.iter().all(|&l| l < net.units.len()),
            "unlabelled cells"
        );
        let cells: usize = net.units.iter().map(|u| u.cells).sum();
        assert_eq!(cells, rows * cols);
    }

    #[test]
    fn unit_catchments_partition_the_catchment_and_form_a_tree() {
        let dem = valley(16, 12);
        let dirs = flow_directions(&fill_depressions(&dem));
        let acc = accumulation(&dirs);
        let outlet = dem.index(15, 6);
        let mask = catchment_mask(&dirs, outlet);
        let net = unit_catchments(&dirs, &acc, 4, 4, &mask);

        let in_mask = mask.iter().filter(|&&m| m).count();
        let in_units: usize = net.units.iter().map(|u| u.cells).sum();
        assert_eq!(
            in_units, in_mask,
            "every catchment cell belongs to exactly one unit"
        );

        // Exactly one unit leaves the catchment, and it is the catchment outlet.
        let roots: Vec<&Unit> = net
            .units
            .iter()
            .filter(|u| u.downstream.is_none())
            .collect();
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].outlet, outlet);
        assert_eq!(roots[0].upstream_cells as usize, in_mask);

        // Upstream area of each unit equals its own cells plus its upstream units.
        for (k, unit) in net.units.iter().enumerate() {
            let inflow: f64 = net
                .units
                .iter()
                .filter(|u| u.downstream == Some(k))
                .map(|u| u.upstream_cells)
                .sum();
            assert_eq!(unit.upstream_cells, inflow + unit.cells as f64, "unit {k}");
        }
    }

    #[test]
    fn unit_links_count_shared_edges() {
        // Two units side by side (left 2 columns, right 2 columns), 3 rows; a third unit
        // below the right half only.
        let l = usize::MAX;
        let label = vec![
            0, 0, 1, 1, //
            0, 0, 1, 1, //
            0, 0, 1, 1, //
            l, l, 2, 2,
        ];
        let links = unit_links(&label, 4, 4, 3);
        assert_eq!(links.len(), 2);
        assert_eq!(
            links[0],
            UnitLink {
                a: 0,
                b: 1,
                shared_edges: 3,
                distance: 2.0
            }
        );
        assert_eq!((links[1].a, links[1].b, links[1].shared_edges), (1, 2, 2));
        assert!((links[1].distance - 2.0).abs() < 1e-12);
    }
}
