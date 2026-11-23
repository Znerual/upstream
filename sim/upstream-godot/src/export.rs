//! Export of the game package of the distributed basin model.
//!
//! Reads the offline pipeline products (unit catchments, the SPARTACUS cubes on their
//! grid, the observed discharge) and writes the compact package that [`crate::package`]
//! loads. All numerical steps are here, in Rust:
//!
//! - unit forcing: the mean over the 25 m terrain cells of every unit of the SPARTACUS
//!   cell each of them lies in, via [`upstream_sim::forcing::unit_weights`] and
//!   [`upstream_sim::forcing::aggregate`] (area-weighted remapping);
//! - unit label raster for the map: the unit label of the 25 m cells is resampled to the
//!   display grid of `terrain.json` by majority vote per display cell.

use std::{collections::BTreeMap, fs, path::Path};

use upstream_sim::forcing;

use crate::{
    calendar::Date,
    package::{self, Manifest, NO_UNIT, Table},
};

/// Placement of a regular raster in a projected coordinate system (upper-left corner).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridGeometry {
    pub rows: usize,
    pub cols: usize,
    /// x of the upper-left corner, m.
    pub origin_x: f64,
    /// y of the upper-left corner, m (rows run to decreasing y).
    pub origin_y: f64,
    /// Cell edge length, m.
    pub cell_m: f64,
}

/// Daily forcing of every unit from gridded fields.
///
/// `labels[cell]` is the unit of every fine terrain cell (any value `>= units` marks no
/// unit) and `forcing_cell[cell]` the index of the forcing-grid cell holding its centre.
/// `fields[d][c]` is a forcing field (`days x forcing cells`, row-major) and the result
/// is `days x units`, day-major, as float32.
pub fn aggregate_cube(
    labels: &[usize],
    forcing_cell: &[Option<usize>],
    units: usize,
    cube: &[f32],
    days: usize,
) -> Result<Vec<f32>, String> {
    if days == 0 || !cube.len().is_multiple_of(days) {
        return Err("forcing cube size does not divide by the number of days".into());
    }
    let cells = cube.len() / days;
    let weights = forcing::unit_weights(labels, forcing_cell, units);
    if let Some(k) = weights.iter().position(Vec::is_empty) {
        return Err(format!("unit {k} has no forcing cell"));
    }
    if weights.iter().flatten().any(|&(c, _)| c >= cells) {
        return Err("a forcing cell index lies outside the cube".into());
    }
    let mut out = Vec::with_capacity(days * units);
    for d in 0..days {
        out.extend(
            forcing::aggregate(&weights, &cube[d * cells..(d + 1) * cells])
                .into_iter()
                .map(|v| v as f32),
        );
    }
    Ok(out)
}

/// Resamples the unit labels of the fine grid to the display grid by majority vote.
///
/// Only display cells with `inside[cell]` get a unit; ties go to the lowest unit index.
/// An inside cell without any labelled fine cell takes the most frequent unit among its
/// neighbours (repeated up to three times); it stays [`NO_UNIT`] if none is found.
/// The display cell size must be a whole multiple of the fine cell size and the display
/// origin must lie on the fine grid.
pub fn display_labels(
    labels: &[usize],
    units: usize,
    fine: &GridGeometry,
    display: &GridGeometry,
    inside: &[bool],
) -> Result<Vec<u16>, String> {
    if units >= usize::from(NO_UNIT) {
        return Err("too many units for a u16 raster".into());
    }
    if labels.len() != fine.rows * fine.cols || inside.len() != display.rows * display.cols {
        return Err("raster sizes do not match their geometry".into());
    }
    let integral = |v: f64| (v - v.round()).abs() < 1e-6;
    let factor = display.cell_m / fine.cell_m;
    let col0 = (display.origin_x - fine.origin_x) / fine.cell_m;
    let row0 = (fine.origin_y - display.origin_y) / fine.cell_m;
    if !(integral(factor) && integral(col0) && integral(row0) && factor >= 1.0) {
        return Err("display grid is not aligned with the label grid".into());
    }
    let (factor, col0, row0) = (
        factor.round() as i64,
        col0.round() as i64,
        row0.round() as i64,
    );
    let (w, h) = (display.cols, display.rows);
    let mut out = vec![NO_UNIT; w * h];
    for j in 0..h {
        for i in 0..w {
            if !inside[j * w + i] {
                continue;
            }
            let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
            for fj in 0..factor {
                for fi in 0..factor {
                    let (r, c) = (row0 + j as i64 * factor + fj, col0 + i as i64 * factor + fi);
                    if r < 0 || c < 0 || r >= fine.rows as i64 || c >= fine.cols as i64 {
                        continue;
                    }
                    let l = labels[r as usize * fine.cols + c as usize];
                    if l < units {
                        *counts.entry(l).or_default() += 1;
                    }
                }
            }
            // BTreeMap iterates by unit index; max_by_key keeps the last maximum, so
            // reverse to let the lowest index win ties.
            if let Some((&unit, _)) = counts.iter().rev().max_by_key(|(_, n)| **n) {
                out[j * w + i] = unit as u16;
            }
        }
    }
    for _ in 0..3 {
        let snapshot = out.clone();
        for j in 0..h {
            for i in 0..w {
                if !inside[j * w + i] || snapshot[j * w + i] != NO_UNIT {
                    continue;
                }
                let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
                for (di, dj) in [
                    (-1, -1),
                    (0, -1),
                    (1, -1),
                    (-1, 0),
                    (1, 0),
                    (-1, 1),
                    (0, 1),
                    (1, 1),
                ] {
                    let (ni, nj) = (i as i64 + di, j as i64 + dj);
                    if ni >= 0 && nj >= 0 && (ni as usize) < w && (nj as usize) < h {
                        let u = snapshot[nj as usize * w + ni as usize];
                        if u != NO_UNIT {
                            *counts.entry(u).or_default() += 1;
                        }
                    }
                }
                if let Some((&unit, _)) = counts.iter().rev().max_by_key(|(_, n)| **n) {
                    out[j * w + i] = unit;
                }
            }
        }
    }
    Ok(out)
}

/// Options of [`export`].
pub struct Options {
    /// Pipeline products: contains `units-<n>/`, `spartacus-raw/`, `discharge.csv`, `grid/`.
    pub processed: String,
    /// Unit resolution, the `n` of `units-<n>` (200 for 5 km, 40 for 1 km units).
    pub units: u32,
    /// Package directory; must already hold the display terrain (`terrain.json`, `band.u8`).
    pub out: String,
}

/// What [`export`] wrote.
#[derive(Debug)]
pub struct Summary {
    pub manifest: Manifest,
    pub bytes: u64,
    /// Display cells inside the catchment that got no unit.
    pub unlabelled_cells: usize,
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))
}

fn read_text(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))
}

fn write(dir: &str, name: &str, bytes: impl AsRef<[u8]>) -> Result<(), String> {
    let path = Path::new(dir).join(name);
    fs::write(&path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn u32s(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect()
}

fn geometry_of(header: &serde_json::Value) -> Result<GridGeometry, String> {
    let bad = || "bad raster header".to_string();
    let t = header["transform"].as_array().ok_or_else(bad)?;
    Ok(GridGeometry {
        rows: header["rows"].as_u64().ok_or_else(bad)? as usize,
        cols: header["cols"].as_u64().ok_or_else(bad)? as usize,
        origin_x: t.first().and_then(|v| v.as_f64()).ok_or_else(bad)?,
        origin_y: t.get(3).and_then(|v| v.as_f64()).ok_or_else(bad)?,
        cell_m: t.get(1).and_then(|v| v.as_f64()).ok_or_else(bad)?,
    })
}

/// Writes the package into `options.out`.
pub fn export(options: &Options) -> Result<Summary, String> {
    let (p, out) = (options.processed.as_str(), options.out.as_str());
    let units_dir = format!("{p}/units-{}", options.units);
    let spartacus = format!("{p}/spartacus-raw");

    let units_text = read_text(&format!("{units_dir}/units.csv"))?;
    let (_, _, outlet) = package::parse_units(&units_text)?;
    let units = Table::parse(&units_text, "units.csv")?.len();
    let links_text = read_text(&format!("{units_dir}/links.csv"))?;
    package::parse_links(&links_text, units)?;
    let params_file = ["params-basin-gw.txt", "params-basin.txt"]
        .into_iter()
        .find(|f| Path::new(&format!("{units_dir}/{f}")).exists())
        .ok_or("no parameter file params-basin-gw.txt or params-basin.txt")?;
    let params_text = read_text(&format!("{units_dir}/{params_file}"))?;
    package::parse_params(&params_text)?;

    // Unit forcing.
    let labels: Vec<usize> = u32s(&read(&format!("{units_dir}/labels.bin"))?)
        .into_iter()
        .map(|l| {
            if l == u32::MAX {
                usize::MAX
            } else {
                l as usize
            }
        })
        .collect();
    let index: Vec<Option<usize>> = u32s(&read(&format!("{spartacus}/index.bin"))?)
        .into_iter()
        .map(|i| (i != u32::MAX).then_some(i as usize))
        .collect();
    let dates_text = read_text(&format!("{spartacus}/dates.txt"))?;
    let dates = package::parse_dates(&dates_text)?;
    let cube = |name: &str| -> Result<Vec<f32>, String> {
        package::f32s_from_bytes(&read(&format!("{spartacus}/{name}.bin"))?)
    };
    let precipitation = aggregate_cube(&labels, &index, units, &cube("RR")?, dates.len())?;
    let t_min = aggregate_cube(&labels, &index, units, &cube("TN")?, dates.len())?;
    let t_max = aggregate_cube(&labels, &index, units, &cube("TX")?, dates.len())?;

    // Observed discharge on the forcing dates.
    let discharge = Table::parse(&read_text(&format!("{p}/discharge.csv"))?, "discharge.csv")?;
    let (cd, cq) = (discharge.column("date")?, discharge.column("q_m3s")?);
    let mut observed: BTreeMap<Date, f32> = BTreeMap::new();
    for row in 0..discharge.len() {
        let date = Date::parse(discharge.cell(row, cd))?;
        if let Ok(v) = discharge.cell(row, cq).parse::<f32>()
            && v.is_finite()
        {
            observed.insert(date, v);
        }
    }
    let discharge_m3s: Vec<f32> = dates
        .iter()
        .map(|d| observed.get(d).copied().unwrap_or(f32::NAN))
        .collect();

    // Unit raster on the display grid.
    let fine_header: serde_json::Value =
        serde_json::from_str(&read_text(&format!("{units_dir}/labels.json"))?)
            .map_err(|e| format!("labels.json: {e}"))?;
    let fine = geometry_of(&fine_header)?;
    let terrain: serde_json::Value =
        serde_json::from_str(&read_text(&format!("{out}/terrain.json"))?)
            .map_err(|e| format!("terrain.json: {e}"))?;
    let num = |k: &str| {
        terrain[k]
            .as_f64()
            .ok_or(format!("terrain.json: {k} missing"))
    };
    let display = GridGeometry {
        rows: num("height")? as usize,
        cols: num("width")? as usize,
        origin_x: num("origin_x")?,
        origin_y: num("origin_y")?,
        cell_m: num("cell_m")?,
    };
    let band = read(&format!("{out}/band.u8"))?;
    let inside: Vec<bool> = band.iter().map(|&b| b != crate::terrain::OUTSIDE).collect();
    let raster = display_labels(&labels, units, &fine, &display, &inside)?;
    let unlabelled_cells = raster
        .iter()
        .zip(&inside)
        .filter(|(u, i)| **i && **u == NO_UNIT)
        .count();

    let manifest = Manifest {
        units,
        outlet_unit: outlet,
        days: dates.len(),
        first_date: dates[0].to_string(),
        last_date: dates[dates.len() - 1].to_string(),
        source_units: format!("units-{}", options.units),
    };
    write(
        out,
        "basin.json",
        serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?,
    )?;
    write(out, "units.csv", &units_text)?;
    write(out, "links.csv", &links_text)?;
    write(out, "params.txt", &params_text)?;
    write(out, "dates.txt", &dates_text)?;
    write(
        out,
        "forcing_precipitation.f32",
        package::f32s_to_bytes(&precipitation),
    )?;
    write(out, "forcing_tmin.f32", package::f32s_to_bytes(&t_min))?;
    write(out, "forcing_tmax.f32", package::f32s_to_bytes(&t_max))?;
    write(
        out,
        "discharge_m3s.f32",
        package::f32s_to_bytes(&discharge_m3s),
    )?;
    write(
        out,
        "unit.u16",
        raster
            .iter()
            .flat_map(|u| u.to_le_bytes())
            .collect::<Vec<u8>>(),
    )?;
    let bytes = [
        "basin.json",
        "units.csv",
        "links.csv",
        "params.txt",
        "dates.txt",
        "forcing_precipitation.f32",
        "forcing_tmin.f32",
        "forcing_tmax.f32",
        "discharge_m3s.f32",
        "unit.u16",
    ]
    .iter()
    .filter_map(|f| fs::metadata(Path::new(out).join(f)).ok())
    .map(|m| m.len())
    .sum();
    Ok(Summary {
        manifest,
        bytes,
        unlabelled_cells,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_aggregation_is_the_area_weighted_mean() {
        // 6 fine cells: unit 0 on forcing cells 0,0,1; unit 1 on forcing cell 1; one outside.
        let labels = [0, 0, 0, 1, 1, usize::MAX];
        let cells = [Some(0), Some(0), Some(1), Some(1), Some(1), Some(0)];
        // Two days, two forcing cells.
        let cube = [1.0_f32, 4.0, 10.0, 20.0];
        let out = aggregate_cube(&labels, &cells, 2, &cube, 2).unwrap();
        // Day 0: unit 0 = (2 * 1 + 1 * 4) / 3 = 2, unit 1 = 4. Day 1: 40 / 3, 20.
        assert!((out[0] - 2.0).abs() < 1e-6 && (out[1] - 4.0).abs() < 1e-6);
        assert!((out[2] - 40.0 / 3.0).abs() < 1e-5 && (out[3] - 20.0).abs() < 1e-6);
    }

    #[test]
    fn cube_aggregation_rejects_units_without_forcing() {
        let err = aggregate_cube(&[0, 0], &[Some(0), Some(0)], 2, &[1.0], 1).unwrap_err();
        assert!(err.contains("unit 1"), "{err}");
    }

    fn geometry(rows: usize, cols: usize, x: f64, y: f64, cell: f64) -> GridGeometry {
        GridGeometry {
            rows,
            cols,
            origin_x: x,
            origin_y: y,
            cell_m: cell,
        }
    }

    #[test]
    fn display_labels_vote_by_majority_with_offset() {
        // Fine grid 4 x 6 (25 m); display cells of 50 m start one fine column in.
        // Display cell (0,0) covers fine rows 0-1, cols 1-2; cell (1,0) covers cols 3-4.
        let mut labels = vec![0usize; 24];
        for r in 0..4 {
            for c in 3..6 {
                labels[r * 6 + c] = 1;
            }
        }
        labels[6 + 1] = 1; // minority inside display cell (0,0)
        let fine = geometry(4, 6, 1000.0, 2000.0, 25.0);
        let display = geometry(2, 2, 1025.0, 2000.0, 50.0);
        let inside = [true, true, true, false];
        let out = display_labels(&labels, 2, &fine, &display, &inside).unwrap();
        assert_eq!(out[0], 0);
        assert_eq!(out[1], 1);
        assert_eq!(out[2], 0);
        assert_eq!(out[3], NO_UNIT);
    }

    #[test]
    fn display_labels_fill_unlabelled_inside_cells_from_neighbours() {
        let mut labels = vec![0usize; 16];
        for l in labels.iter_mut().take(8).skip(4) {
            *l = usize::MAX; // second fine row unlabelled
        }
        for r in 2..4 {
            for c in 0..4 {
                labels[r * 4 + c] = 1;
            }
        }
        // Fine rows 0-1 -> display row 0: one labelled row of unit 0 remains; blank it.
        for l in labels.iter_mut().take(4) {
            *l = usize::MAX;
        }
        let fine = geometry(4, 4, 0.0, 100.0, 25.0);
        let display = geometry(2, 2, 0.0, 100.0, 50.0);
        let out = display_labels(&labels, 2, &fine, &display, &[true; 4]).unwrap();
        assert_eq!(out[2], 1);
        assert_eq!(out[3], 1);
        assert_eq!(out[0], 1, "filled from the labelled neighbours");
    }

    #[test]
    fn display_labels_reject_misaligned_grids() {
        let fine = geometry(4, 4, 0.0, 100.0, 25.0);
        let display = geometry(2, 2, 10.0, 100.0, 50.0);
        assert!(display_labels(&[0; 16], 1, &fine, &display, &[true; 4]).is_err());
    }
}
