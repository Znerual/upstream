//! Writer of the MODFLOW 6 input files (text, one GWF model, structured DIS grid).
//!
//! Layout of a model directory (names are fixed so the reader and the tests find them):
//!
//! | file | package | content |
//! |---|---|---|
//! | `mfsim.nam` | simulation | TDIS, one GWF model, one IMS solution |
//! | `mfsim.tdis` | TDIS | stress periods (`perlen nstp tsmult`) in days |
//! | `model.ims` | IMS | `COMPLEXITY COMPLEX` (robust for Newton and thin cells) with closure from the settings |
//! | `model.nam` | GWF name file | package list |
//! | `model.disu` | DISU | one node per active cell (no inactive cells in the files), 4-neighbour connections of length `cell_m / 2` and width `cell_m`, top, bottom, area |
//! | `model.ic` | IC | starting heads |
//! | `model.npf` | NPF | convertible layer (`icelltype 1`), conductivity in m/day |
//! | `model.sto` | STO | specific yield and storage, steady or transient per period |
//! | `model.rch` | RCH (list form) | recharge in m/day per node and period |
//! | `model.riv` | RIV | stage, conductance and bottom of the river cells per period |
//! | `model.drn` | DRN | edge drains (static) |
//! | `model.wel` | WEL | pumping wells per period (negative = extraction), m3/day |
//! | `model.oc` | OC | heads and budgets of every step to `model.hds` and `model.cbc` |
//!
//! The valley is written as an unstructured grid (DISU) that holds only the active cells: the
//! valley covers a few percent of the terrain's bounding box, and a structured grid with inactive
//! cells would make every yearly run read and write tens of megabytes. Node numbers count the
//! active cells in row-major order of the structured grid ([`Layout::nodes`] maps node to cell).
//!
//! Units: metres and days. The formulation is MODFLOW 6's control-volume finite difference
//! method with the Newton-Raphson option (`NEWTON UNDER_RELAXATION`), which keeps convertible
//! cells stable when they dry (Langevin et al. 2017, USGS Techniques and Methods 6-A55,
//! chapters on the NPF package and the Newton formulation; input reference: MODFLOW 6
//! Description of Input and Output, USGS Techniques and Methods 6-A57).

use std::fmt::Write as _;
use std::path::Path;

use super::grid::Valley;
use super::settings::Settings;

/// Seconds per day.
pub const DAY_S: f64 = 86_400.0;

/// River boundary of one cell and period.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverBc {
    /// Water-surface elevation, m.
    pub stage_m: f64,
    /// Riverbed conductance, m2/day.
    pub conductance_m2d: f64,
    /// Riverbed bottom, m.
    pub bottom_m: f64,
}

/// Stresses of one stress period.
#[derive(Clone, Debug, PartialEq)]
pub struct Period {
    /// Length, days.
    pub days: f64,
    /// Recharge, m/day, one value per grid cell (inactive cells are ignored).
    pub recharge_m_d: Vec<f64>,
    /// One entry per river cell of [`Layout::river_cells`].
    pub rivers: Vec<RiverBc>,
    /// Pumping: (grid cell, m3/day), positive numbers extract water.
    pub wells: Vec<(usize, f64)>,
}

/// Cells behind the boundary lists of a written model, in file order.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// Grid cell of every node (ascending); node `k` of the files is `nodes[k - 1]`.
    pub nodes: Vec<usize>,
    pub river_cells: Vec<usize>,
    pub drain_cells: Vec<usize>,
    /// Time steps of every period.
    pub steps: Vec<usize>,
    /// Length of every period, days.
    pub period_days: Vec<f64>,
}

/// Cells with a river, in ascending order.
pub fn river_cells(valley: &Valley) -> Vec<usize> {
    (0..valley.active.len())
        .filter(|&i| valley.active[i] && valley.river_length_m[i] > 0.0)
        .collect()
}

/// Drains of the valley: (cell, elevation m, conductance m2/day), see
/// `regions/common/modflow.toml`. Edge cells drain toward the local base level (a seepage
/// face), and every cell drains at the land surface, so water cannot stand above the ground:
/// the surface drain has the conductance K A / `surface_drain_thickness_m`.
pub fn drains(valley: &Valley, settings: &Settings) -> Vec<(usize, f64, f64)> {
    let mut out = Vec::new();
    for i in valley.active_cells() {
        let k_md = valley.conductivity_ms[i] * DAY_S;
        if valley.edge_faces[i] > 0 {
            let b = 0.5 * (valley.top_m[i] - valley.bottom_m[i]);
            let length = f64::from(valley.edge_faces[i]) * valley.cell_m;
            let c = settings.edge_drain_scale * k_md * b * length / settings.edge_drain_distance_m;
            out.push((
                i,
                (valley.base_level_m[i] + settings.edge_drain_height_m)
                    .max(valley.bottom_m[i] + 0.01),
                c,
            ));
        }
        out.push((
            i,
            valley.top_m[i],
            k_md * valley.cell_area_m2() / settings.surface_drain_thickness_m,
        ));
    }
    out
}

/// Writes a block array. MODFLOW reads two-dimensional arrays row by row with list-directed
/// input, so every grid row starts on a new line (`ncol` values per line).
fn array(
    out: &mut String,
    name: &str,
    ncol: usize,
    values: impl Iterator<Item = f64>,
    uniform: Option<f64>,
) {
    let _ = writeln!(out, "  {name}");
    if let Some(v) = uniform {
        let _ = writeln!(out, "    CONSTANT {v:e}");
        return;
    }
    out.push_str("    INTERNAL\n");
    let mut line = 0;
    for v in values {
        let _ = write!(out, " {v:.9e}");
        line += 1;
        if line == ncol {
            out.push('\n');
            line = 0;
        }
    }
    if line != 0 {
        out.push('\n');
    }
}

/// Writes the whole model to `dir` (created if needed). `start_head` gives the starting head of
/// every grid cell; with `steady_first` the first period is steady-state (spin-up).
pub fn write_model(
    dir: &Path,
    valley: &Valley,
    settings: &Settings,
    start_head: &[f64],
    steady_first: bool,
    periods: &[Period],
) -> Result<Layout, String> {
    let n = valley.active.len();
    if start_head.len() != n || periods.is_empty() {
        return Err("model needs one starting head per cell and at least one period".into());
    }
    let rivers = river_cells(valley);
    for p in periods {
        if p.recharge_m_d.len() != n || p.rivers.len() != rivers.len() {
            return Err("period arrays do not match the grid".into());
        }
    }
    let drains = drains(valley, settings);
    let max_wells = periods.iter().map(|p| p.wells.len()).max().unwrap_or(0);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let write = |name: &str, text: String| -> Result<(), String> {
        std::fs::write(dir.join(name), text).map_err(|e| format!("{name}: {e}"))
    };

    write(
        "mfsim.nam",
        "BEGIN options\nEND options\n\nBEGIN timing\n  TDIS6 mfsim.tdis\nEND timing\n\nBEGIN models\n  GWF6 model.nam valley\nEND models\n\nBEGIN exchanges\nEND exchanges\n\nBEGIN solutiongroup 1\n  IMS6 model.ims valley\nEND solutiongroup\n".into(),
    )?;

    let steps: Vec<usize> = periods
        .iter()
        .enumerate()
        .map(|(k, _)| {
            if steady_first && k == 0 {
                1
            } else {
                settings.steps_per_period
            }
        })
        .collect();
    let mut tdis = String::from("BEGIN options\n  TIME_UNITS days\nEND options\n\n");
    let _ = writeln!(
        tdis,
        "BEGIN dimensions\n  NPER {}\nEND dimensions\n",
        periods.len()
    );
    tdis.push_str("BEGIN perioddata\n");
    for (p, s) in periods.iter().zip(&steps) {
        let _ = writeln!(tdis, "  {:.6} {s} 1.0", p.days);
    }
    tdis.push_str("END perioddata\n");
    write("mfsim.tdis", tdis)?;

    write(
        "model.ims",
        format!(
            "BEGIN options\n  PRINT_OPTION SUMMARY\n  COMPLEXITY COMPLEX\nEND options\n\nBEGIN nonlinear\n  OUTER_DVCLOSE {:e}\n  OUTER_MAXIMUM 200\nEND nonlinear\n\nBEGIN linear\n  INNER_MAXIMUM 500\n  INNER_DVCLOSE {:e}\n  INNER_RCLOSE {:e}\nEND linear\n",
            settings.head_closure_m, settings.head_closure_m, settings.flow_closure_m3d
        ),
    )?;

    let mut nam = String::from(
        "BEGIN options\n  NEWTON UNDER_RELAXATION\nEND options\n\nBEGIN packages\n  DISU6 model.disu\n  IC6 model.ic\n  NPF6 model.npf\n  STO6 model.sto\n  RCH6 model.rch\n",
    );
    if !rivers.is_empty() {
        nam.push_str("  RIV6 model.riv\n");
    }
    if !drains.is_empty() {
        nam.push_str("  DRN6 model.drn\n");
    }
    if max_wells > 0 {
        nam.push_str("  WEL6 model.wel\n");
    }
    nam.push_str("  OC6 model.oc\nEND packages\n");
    write("model.nam", nam)?;

    // Nodes and connections of the active cells.
    let nodes = valley.active_cells();
    let mut node_of = vec![u32::MAX; n];
    for (k, &c) in nodes.iter().enumerate() {
        node_of[c] = k as u32 + 1;
    }
    let nn = nodes.len();
    let (mut iac, mut ja) = (Vec::with_capacity(nn), Vec::new());
    for &c in &nodes {
        let (r, col) = (c / valley.ncol, c % valley.ncol);
        let mut count = 1;
        ja.push(f64::from(node_of[c]));
        // Neighbours in ascending node order: north, west, east, south.
        let mut push = |ok: bool, cell: usize| {
            if ok && node_of[cell] != u32::MAX {
                ja.push(f64::from(node_of[cell]));
                count += 1;
            }
        };
        push(r > 0, c.wrapping_sub(valley.ncol));
        push(col > 0, c.wrapping_sub(1));
        push(col + 1 < valley.ncol, c + 1);
        push(r + 1 < valley.nrow, c + valley.ncol);
        iac.push(f64::from(count));
    }
    let nja = ja.len();
    let mut disu = format!(
        "BEGIN options\n  LENGTH_UNITS meters\n  NOGRB\nEND options\n\nBEGIN dimensions\n  NODES {nn}\n  NJA {nja}\nEND dimensions\n\nBEGIN griddata\n"
    );
    array(
        &mut disu,
        "top",
        8,
        nodes.iter().map(|&i| valley.top_m[i]),
        None,
    );
    array(
        &mut disu,
        "bot",
        8,
        nodes.iter().map(|&i| valley.bottom_m[i]),
        None,
    );
    array(
        &mut disu,
        "area",
        8,
        std::iter::empty(),
        Some(valley.cell_area_m2()),
    );
    disu.push_str("END griddata\n\nBEGIN connectiondata\n");
    array(&mut disu, "iac", 8, iac.iter().copied(), None);
    // Entries of ja are node numbers; `ja` is written as integers.
    disu.push_str("  ja\n    INTERNAL\n");
    {
        let mut line = 0;
        for v in &ja {
            let _ = write!(disu, " {}", *v as u64);
            line += 1;
            if line == 10 {
                disu.push('\n');
                line = 0;
            }
        }
        if line != 0 {
            disu.push('\n');
        }
    }
    let diagonal = {
        let mut flags = Vec::with_capacity(nja);
        for &count in &iac {
            flags.push(true);
            flags.extend(std::iter::repeat_n(false, count as usize - 1));
        }
        flags
    };
    disu.push_str("  ihc\n    INTERNAL\n");
    for chunk in diagonal.chunks(10) {
        for &d in chunk {
            let _ = write!(disu, " {}", u8::from(!d));
        }
        disu.push('\n');
    }
    array(
        &mut disu,
        "cl12",
        8,
        diagonal
            .iter()
            .map(|&d| if d { 0.0 } else { 0.5 * valley.cell_m }),
        None,
    );
    array(
        &mut disu,
        "hwva",
        8,
        diagonal
            .iter()
            .map(|&d| if d { 0.0 } else { valley.cell_m }),
        None,
    );
    disu.push_str("END connectiondata\n");
    write("model.disu", disu)?;
    let nodeid = |cell: usize| node_of[cell];

    let mut ic = String::from("BEGIN griddata\n");
    array(
        &mut ic,
        "strt",
        8,
        nodes
            .iter()
            .map(|&i| start_head[i].clamp(valley.bottom_m[i] + 0.01, valley.top_m[i])),
        None,
    );
    ic.push_str("END griddata\n");
    write("model.ic", ic)?;

    let mut npf = String::from("BEGIN options\n  SAVE_FLOWS\nEND options\n\nBEGIN griddata\n");
    array(&mut npf, "icelltype", 8, std::iter::empty(), Some(1.0));
    array(
        &mut npf,
        "k",
        8,
        nodes.iter().map(|&i| valley.conductivity_ms[i] * DAY_S),
        None,
    );
    npf.push_str("END griddata\n");
    write("model.npf", npf)?;

    let mut sto = String::from("BEGIN options\n  SAVE_FLOWS\nEND options\n\nBEGIN griddata\n");
    array(&mut sto, "iconvert", 8, std::iter::empty(), Some(1.0));
    array(
        &mut sto,
        "ss",
        8,
        std::iter::empty(),
        Some(settings.specific_storage),
    );
    array(
        &mut sto,
        "sy",
        8,
        nodes.iter().map(|&i| valley.specific_yield[i]),
        None,
    );
    sto.push_str("END griddata\n\n");
    for k in 0..periods.len() {
        let steady = steady_first && k == 0;
        if k <= 1 {
            let _ = writeln!(
                sto,
                "BEGIN period {}\n  {}\nEND period\n",
                k + 1,
                if steady { "STEADY-STATE" } else { "TRANSIENT" }
            );
        }
    }
    write("model.sto", sto)?;

    let mut rch = format!(
        "BEGIN options\n  SAVE_FLOWS\nEND options\n\nBEGIN dimensions\n  MAXBOUND {nn}\nEND dimensions\n\n"
    );
    for (k, p) in periods.iter().enumerate() {
        let _ = writeln!(rch, "BEGIN period {}", k + 1);
        for &cell in &nodes {
            let _ = writeln!(rch, "  {} {:.6e}", nodeid(cell), p.recharge_m_d[cell]);
        }
        rch.push_str("END period\n\n");
    }
    write("model.rch", rch)?;

    if !rivers.is_empty() {
        let mut riv = format!(
            "BEGIN options\n  SAVE_FLOWS\nEND options\n\nBEGIN dimensions\n  MAXBOUND {}\nEND dimensions\n\n",
            rivers.len()
        );
        for (k, p) in periods.iter().enumerate() {
            let _ = writeln!(riv, "BEGIN period {}", k + 1);
            for (&cell, bc) in rivers.iter().zip(&p.rivers) {
                let _ = writeln!(
                    riv,
                    "  {} {:.6} {:.6e} {:.6}",
                    nodeid(cell),
                    bc.stage_m,
                    bc.conductance_m2d,
                    bc.bottom_m
                );
            }
            riv.push_str("END period\n\n");
        }
        write("model.riv", riv)?;
    }

    if !drains.is_empty() {
        let mut drn = format!(
            "BEGIN options\n  SAVE_FLOWS\nEND options\n\nBEGIN dimensions\n  MAXBOUND {}\nEND dimensions\n\nBEGIN period 1\n",
            drains.len()
        );
        for &(cell, elevation, cond) in &drains {
            let _ = writeln!(drn, "  {} {elevation:.6} {cond:.6e}", nodeid(cell));
        }
        drn.push_str("END period\n");
        write("model.drn", drn)?;
    }

    if max_wells > 0 {
        let mut wel = format!(
            "BEGIN options\n  SAVE_FLOWS\nEND options\n\nBEGIN dimensions\n  MAXBOUND {max_wells}\nEND dimensions\n\n"
        );
        for (k, p) in periods.iter().enumerate() {
            let _ = writeln!(wel, "BEGIN period {}", k + 1);
            for &(cell, q) in &p.wells {
                let _ = writeln!(wel, "  {} {:.6e}", nodeid(cell), -q);
            }
            wel.push_str("END period\n\n");
        }
        write("model.wel", wel)?;
    }

    let mut oc = String::from(
        "BEGIN options\n  HEAD FILEOUT model.hds\n  BUDGET FILEOUT model.cbc\nEND options\n\n",
    );
    for k in 0..periods.len() {
        let _ = writeln!(
            oc,
            "BEGIN period {}\n  SAVE HEAD ALL\n  SAVE BUDGET ALL\nEND period\n",
            k + 1
        );
    }
    write("model.oc", oc)?;

    Ok(Layout {
        nodes,
        river_cells: rivers,
        drain_cells: drains.iter().map(|d| d.0).collect(),
        steps,
        period_days: periods.iter().map(|p| p.days).collect(),
    })
}
