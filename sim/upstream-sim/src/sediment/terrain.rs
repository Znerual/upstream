//! Erosion factors on the terrain grid: slope, the topographic factor LS, the connectivity
//! index IC with its delivery ratio, and their aggregation per unit catchment and land-cover
//! group (the static part of the soil loss that the daily layer multiplies by the erosivity,
//! the cover and the practice).
//!
//! Grids are row by row, rows from north to south, square cells of `cell_m` metres; no-data
//! cells are NaN in the elevation.

use super::rusle;
use crate::terrain::{self, D8, Grid};

/// Settings of the grid computation.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainSettings {
    /// Upper bound of the slope length entering L, m (`A_in` at most this times the cell size).
    pub max_slope_length_m: f64,
    /// Upstream area from which a cell is a stream channel (the end of a hillslope path), m2.
    pub channel_area_m2: f64,
    /// Bounds of the slope gradient in the connectivity index (m/m).
    pub min_gradient: f64,
    pub max_gradient: f64,
    /// Lower bound of the weighting factor (cover factor) in the connectivity index.
    pub min_weight: f64,
    /// Delivery ratio function of the connectivity index (Vigiak et al. 2012).
    pub sdr_max: f64,
    pub ic0: f64,
    pub k: f64,
}

impl Default for TerrainSettings {
    fn default() -> Self {
        Self {
            max_slope_length_m: 305.0,
            channel_area_m2: 1.0e6,
            min_gradient: 0.005,
            max_gradient: 1.0,
            min_weight: 0.001,
            sdr_max: 0.8,
            ic0: 0.5,
            k: 2.0,
        }
    }
}

/// Slope gradient (tan of the slope angle) of every cell by the third-order finite difference
/// of Horn (1981, Proceedings of the IEEE 69, 14-47). A missing neighbour (grid edge or no data)
/// is mirrored through the centre cell (`2 z0 - z` of the opposite neighbour), or takes the
/// centre elevation when that one is missing too. NaN for no-data cells.
pub fn gradient(dem: &Grid<f64>, cell_m: f64) -> Vec<f64> {
    let (rows, cols) = (dem.rows, dem.cols);
    let mut out = vec![f64::NAN; rows * cols];
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            let z0 = dem.data[i];
            if !z0.is_finite() {
                continue;
            }
            let raw = |dr: isize, dc: isize| -> Option<f64> {
                let rr = r as isize + dr;
                let cc = c as isize + dc;
                if rr < 0 || cc < 0 || rr >= rows as isize || cc >= cols as isize {
                    return None;
                }
                let v = dem.data[rr as usize * cols + cc as usize];
                v.is_finite().then_some(v)
            };
            let z = |dr: isize, dc: isize| -> f64 {
                raw(dr, dc)
                    .or_else(|| raw(-dr, -dc).map(|o| 2.0 * z0 - o))
                    .unwrap_or(z0)
            };
            let dzdx = ((z(-1, 1) + 2.0 * z(0, 1) + z(1, 1))
                - (z(-1, -1) + 2.0 * z(0, -1) + z(1, -1)))
                / (8.0 * cell_m);
            let dzdy = ((z(1, -1) + 2.0 * z(1, 0) + z(1, 1))
                - (z(-1, -1) + 2.0 * z(-1, 0) + z(-1, 1)))
                / (8.0 * cell_m);
            out[i] = (dzdx * dzdx + dzdy * dzdy).sqrt();
        }
    }
    out
}

/// Flow directions (D8 on the depression-filled surface), the upstream-first order and the
/// upstream cell count (including the cell itself).
pub struct Flow {
    pub dirs: Grid<u8>,
    pub order: Vec<usize>,
    pub cells: Vec<f64>,
}

impl Flow {
    pub fn new(dem: &Grid<f64>) -> Self {
        let filled = terrain::fill_depressions(dem);
        Self::from_directions(terrain::flow_directions(&filled))
    }

    /// Flow on given D8 directions, for example those of a river network that was burnt in.
    pub fn from_directions(dirs: Grid<u8>) -> Self {
        let order = terrain::upstream_first_order(&dirs);
        let mut cells = vec![0.0; dirs.data.len()];
        for &i in &order {
            cells[i] += 1.0;
            if let Some(j) = terrain::downstream(&dirs, i) {
                cells[j] += cells[i];
            }
        }
        Self { dirs, order, cells }
    }

    /// Flow width factor x and flow length (m) of cell `i` (cardinal or diagonal direction).
    fn width_and_length(&self, i: usize, cell_m: f64) -> (f64, f64) {
        match self.dirs.data[i] as usize {
            d if d < 8 && D8[d].0 != 0 && D8[d].1 != 0 => (2f64.sqrt(), cell_m * 2f64.sqrt()),
            _ => (1.0, cell_m),
        }
    }
}

/// LS of every cell (NaN for no data): L of Desmet and Govers with the contributing area at the
/// cell inlet, bounded by the maximum slope length, times S of McCool et al. 1987, both with the
/// slope gradient of [`gradient`].
pub fn ls_factor(flow: &Flow, slope: &[f64], cell_m: f64, s: &TerrainSettings) -> Vec<f64> {
    let cap = s.max_slope_length_m * cell_m;
    slope
        .iter()
        .enumerate()
        .map(|(i, &g)| {
            if !g.is_finite() || flow.cells[i] <= 0.0 {
                return f64::NAN;
            }
            let (x, _) = flow.width_and_length(i, cell_m);
            let a_in = ((flow.cells[i] - 1.0) * cell_m * cell_m).min(cap);
            let m = rusle::length_exponent(g);
            rusle::desmet_govers_l(a_in, cell_m, x, m) * rusle::slope_factor(g)
        })
        .collect()
}

/// Connectivity index of Borselli, Cassi and Torri (2008, Catena 75, 268-277, eqs. 1-3):
/// `IC = log10(D_up / D_dn)`, `D_up = W_mean S_mean sqrt(A)` over the area draining through the
/// cell (itself included), `D_dn = sum d_i / (W_i S_i)` along the flow path down to the first
/// stream cell (upstream area at least `channel_area_m2`) or the grid edge. The weight W is the
/// cover factor of the cell (`weight`), S the slope gradient, both bounded as in the InVEST
/// sediment delivery model. NaN for no data.
pub fn connectivity(
    flow: &Flow,
    slope: &[f64],
    weight: &[f64],
    cell_m: f64,
    s: &TerrainSettings,
) -> Vec<f64> {
    let n = slope.len();
    let w_of = |i: usize| weight[i].max(s.min_weight);
    let s_of = |i: usize| slope[i].clamp(s.min_gradient, s.max_gradient);
    // Upslope sums of W and S (cells with data only).
    let mut sum_w = vec![0.0; n];
    let mut sum_s = vec![0.0; n];
    let mut count = vec![0.0; n];
    for &i in &flow.order {
        if slope[i].is_finite() {
            sum_w[i] += w_of(i);
            sum_s[i] += s_of(i);
            count[i] += 1.0;
        }
        if let Some(j) = terrain::downstream(&flow.dirs, i) {
            sum_w[j] += sum_w[i];
            sum_s[j] += sum_s[i];
            count[j] += count[i];
        }
    }
    let channel_cells = s.channel_area_m2 / (cell_m * cell_m);
    let mut d_dn = vec![0.0; n];
    // Downstream first: the path below a cell is known when the cell is reached.
    for &i in flow.order.iter().rev() {
        if !slope[i].is_finite() {
            continue;
        }
        let (_, len) = flow.width_and_length(i, cell_m);
        let own = len / (w_of(i) * s_of(i));
        d_dn[i] = match terrain::downstream(&flow.dirs, i) {
            Some(j) if flow.cells[j] < channel_cells && slope[j].is_finite() => own + d_dn[j],
            _ => own,
        };
    }
    (0..n)
        .map(|i| {
            if !slope[i].is_finite() || count[i] <= 0.0 {
                return f64::NAN;
            }
            let area = count[i] * cell_m * cell_m;
            let d_up = (sum_w[i] / count[i]) * (sum_s[i] / count[i]) * area.sqrt();
            (d_up / d_dn[i]).log10()
        })
        .collect()
}

/// Streams of every unit (`label`, `u32::MAX` for none): the length of the channel cells (upstream
/// area at least `channel_area_m2`), km, and the share of those cells with a field cell (`field`)
/// among their eight neighbours: the banks along which a riparian strip would lie on farmland.
pub fn stream_banks(
    flow: &Flow,
    label: &[u32],
    field: &[bool],
    units: usize,
    cell_m: f64,
    channel_area_m2: f64,
) -> Vec<(f64, f64)> {
    let channel_cells = channel_area_m2 / (cell_m * cell_m);
    let (rows, cols) = (flow.dirs.rows, flow.dirs.cols);
    let mut km = vec![0.0; units];
    let mut cells = vec![0.0; units];
    let mut by_fields = vec![0.0; units];
    for (i, &l) in label.iter().enumerate() {
        let u = l as usize;
        if u >= units || flow.cells[i] < channel_cells {
            continue;
        }
        let (_, len) = flow.width_and_length(i, cell_m);
        km[u] += len / 1000.0;
        cells[u] += 1.0;
        let (r, c) = (i / cols, i % cols);
        let near_field = D8.iter().any(|(dr, dc)| {
            let (rr, cc) = (r as isize + dr, c as isize + dc);
            rr >= 0
                && cc >= 0
                && (rr as usize) < rows
                && (cc as usize) < cols
                && field[rr as usize * cols + cc as usize]
        });
        if near_field {
            by_fields[u] += 1.0;
        }
    }
    (0..units)
        .map(|u| {
            let share = if cells[u] > 0.0 {
                by_fields[u] / cells[u]
            } else {
                0.0
            };
            (km[u], share)
        })
        .collect()
}

/// Main channel of every unit: from its outlet cell (`outlet`, `None` for none) up the largest
/// inflowing cell to the border of the unit or to the channel head (upstream area `channel_area_m2`),
/// as (length in m, gradient in m/m: the drop between the two ends over that length). Zero length
/// where the channel is a single cell.
pub fn main_channels(
    flow: &Flow,
    dem: &Grid<f64>,
    label: &[u32],
    outlet: &[Option<usize>],
    cell_m: f64,
    channel_area_m2: f64,
) -> Vec<(f64, f64)> {
    let channel_cells = channel_area_m2 / (cell_m * cell_m);
    let (rows, cols) = (flow.dirs.rows as isize, flow.dirs.cols as isize);
    let up = |i: usize| -> Option<usize> {
        let (r, c) = (i as isize / cols, i as isize % cols);
        D8.iter()
            .map(|(dr, dc)| (r + dr, c + dc))
            .filter(|&(rr, cc)| rr >= 0 && cc >= 0 && rr < rows && cc < cols)
            .map(|(rr, cc)| (rr * cols + cc) as usize)
            .filter(|&j| terrain::downstream(&flow.dirs, j) == Some(i))
            .max_by(|&a, &b| flow.cells[a].total_cmp(&flow.cells[b]))
            .filter(|&j| label[j] == label[i] && flow.cells[j] >= channel_cells)
    };
    outlet
        .iter()
        .map(|&o| {
            let Some(o) = o else { return (0.0, 0.0) };
            let (mut i, mut length) = (o, 0.0);
            while let Some(j) = up(i) {
                length += flow.width_and_length(j, cell_m).1;
                i = j;
            }
            let drop = dem.data[i] - dem.data[o];
            let gradient = if length > 0.0 { drop / length } else { 0.0 };
            (length, gradient)
        })
        .collect()
}

/// Per unit and land-cover group: land cells and the sums of `K LS` and `K LS SDR`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupFactors {
    pub cells: f64,
    pub kls_sum: f64,
    pub klsd_sum: f64,
}

impl GroupFactors {
    /// Mean `K LS` (t ha h ha-1 MJ-1 mm-1) of the group's cells.
    pub fn kls(&self) -> f64 {
        if self.cells > 0.0 {
            self.kls_sum / self.cells
        } else {
            0.0
        }
    }
    /// Mean `K LS SDR` of the group's cells.
    pub fn klsd(&self) -> f64 {
        if self.cells > 0.0 {
            self.klsd_sum / self.cells
        } else {
            0.0
        }
    }
}

/// Sums [`GroupFactors`] per unit (`label`, `u32::MAX` or out of range for none) and group
/// (`group`, `usize::MAX` for none) over the cells where K, LS and SDR are finite.
pub fn aggregate(
    label: &[u32],
    group: &[usize],
    k: &[f64],
    ls: &[f64],
    sdr: &[f64],
    units: usize,
    groups: usize,
) -> Vec<Vec<GroupFactors>> {
    let mut out = vec![vec![GroupFactors::default(); groups]; units];
    for i in 0..label.len() {
        let (u, g) = (label[i] as usize, group[i]);
        if u >= units
            || g >= groups
            || !(k[i].is_finite() && ls[i].is_finite() && sdr[i].is_finite())
        {
            continue;
        }
        let f = &mut out[u][g];
        f.cells += 1.0;
        f.kls_sum += k[i] * ls[i];
        f.klsd_sum += k[i] * ls[i] * sdr[i];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plane tilted towards the south with `grad` (m/m), rows x cols cells.
    fn plane(rows: usize, cols: usize, cell: f64, grad: f64) -> Grid<f64> {
        let data = (0..rows * cols)
            .map(|i| 1000.0 - (i / cols) as f64 * cell * grad)
            .collect();
        Grid::new(rows, cols, data)
    }

    #[test]
    fn gradient_of_a_plane_is_its_slope() {
        let g = gradient(&plane(10, 10, 25.0, 0.12), 25.0);
        assert!((g[55] - 0.12).abs() < 1e-12);
    }

    #[test]
    fn ls_on_a_plane_grows_down_the_slope_and_follows_the_plot_formula() {
        let (rows, cols, cell, grad) = (12, 5, 25.0, 0.12);
        let dem = plane(rows, cols, cell, grad);
        let slope = gradient(&dem, cell);
        let flow = Flow::new(&dem);
        let s = TerrainSettings::default();
        let ls = ls_factor(&flow, &slope, cell, &s);
        // Middle column flows straight south: mean L over the column equals the plot formula.
        let c = 2;
        let m = rusle::length_exponent(grad);
        let sf = rusle::slope_factor(grad);
        let col: Vec<f64> = (0..rows).map(|r| ls[r * cols + c] / sf).collect();
        assert!(col.windows(2).all(|w| w[1] > w[0]));
        let mean = col.iter().sum::<f64>() / rows as f64;
        let lambda = rows as f64 * cell;
        assert!((mean - (lambda / 22.13).powf(m)).abs() < 1e-6, "{mean}");
        // The cap bounds the slope length.
        let short = TerrainSettings {
            max_slope_length_m: 50.0,
            ..s
        };
        let capped = ls_factor(&flow, &slope, cell, &short);
        assert!(capped[(rows - 1) * cols + c] < ls[(rows - 1) * cols + c]);
    }

    #[test]
    fn connectivity_is_higher_near_the_stream_and_with_bare_soil() {
        let (rows, cols, cell, grad) = (20, 3, 25.0, 0.1);
        let dem = plane(rows, cols, cell, grad);
        let slope = gradient(&dem, cell);
        let flow = Flow::new(&dem);
        let s = TerrainSettings {
            channel_area_m2: 1e12,
            ..TerrainSettings::default()
        };
        let forest = vec![0.001; rows * cols];
        let field = vec![0.2; rows * cols];
        let ic_forest = connectivity(&flow, &slope, &forest, cell, &s);
        let ic_field = connectivity(&flow, &slope, &field, cell, &s);
        let c = 1;
        // Far from the outlet (top) less connected than next to it (bottom row).
        assert!(ic_field[c] < ic_field[(rows - 1) * cols + c]);
        // Bare soil connects better than forest along the same path.
        assert!(ic_field[c] > ic_forest[c]);
        // On a uniform path IC follows the closed form: D_up = W S sqrt(A), D_dn = sum d/(W S).
        let i = 5 * cols + c;
        let a = flow.cells[i] * cell * cell;
        let path = (rows - 5) as f64 * cell / (0.2 * 0.1);
        let expected = (0.2 * 0.1 * a.sqrt() / path).log10();
        assert!((ic_field[i] - expected).abs() < 1e-9);
    }

    #[test]
    fn streams_and_their_field_banks_are_counted_per_unit() {
        // A plane draining south: the lowest rows carry the most area.
        let (rows, cols, cell) = (10, 3, 100.0);
        let dem = plane(rows, cols, cell, 0.05);
        let flow = Flow::new(&dem);
        let label = vec![0u32; rows * cols];
        // Fields in the west column only.
        let field: Vec<bool> = (0..rows * cols).map(|i| i % cols == 0).collect();
        // Channels from 5 cells of upstream area: rows 4 to 9 of every column.
        let s = stream_banks(&flow, &label, &field, 1, cell, 5.0 * cell * cell);
        assert!((s[0].0 - 18.0 * 0.1).abs() < 1e-9, "{:?}", s);
        // The west and middle columns touch the fields, the east column does not.
        assert!((s[0].1 - 2.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn main_channel_runs_up_to_the_unit_border_or_the_channel_head() {
        let (rows, cols, cell) = (10, 3, 100.0);
        let dem = plane(rows, cols, cell, 0.05);
        let flow = Flow::new(&dem);
        // Unit 0 is rows 0 to 5, unit 1 the rest; the outlets lie in the middle column.
        let label: Vec<u32> = (0..rows * cols).map(|i| u32::from(i / cols > 5)).collect();
        let outlets = [Some(5 * cols + 1), Some(9 * cols + 1), None];
        // Channels from 3 cells: rows 2 and below.
        let m = main_channels(&flow, &dem, &label, &outlets, cell, 3.0 * cell * cell);
        // Unit 0 from its channel head in row 2, unit 1 from its border in row 6.
        assert!((m[0].0 - 300.0).abs() < 1e-9 && (m[0].1 - 0.05).abs() < 1e-9);
        assert!((m[1].0 - 300.0).abs() < 1e-9 && (m[1].1 - 0.05).abs() < 1e-9);
        assert_eq!(m[2], (0.0, 0.0));
    }

    #[test]
    fn aggregation_sums_per_unit_and_group() {
        let label = [0, 0, 1, 1, u32::MAX];
        let group = [0, 1, 1, 1, 0];
        let k = [0.03, 0.04, 0.02, 0.02, 0.05];
        let ls = [1.0, 2.0, 3.0, f64::NAN, 1.0];
        let sdr = [0.5, 0.5, 0.1, 0.1, 0.5];
        let f = aggregate(&label, &group, &k, &ls, &sdr, 2, 2);
        assert_eq!(f[0][0].cells, 1.0);
        assert!((f[0][1].kls() - 0.08).abs() < 1e-12);
        assert!((f[1][1].klsd() - 0.006).abs() < 1e-12);
        assert_eq!(f[1][1].cells, 1.0);
    }
}
