//! Tables of [`super::Tables`] from rasters (offline, `upstream-cli avalanche build`): release terrain by unit, band and aspect, wind on the
//! crests, warning regions and mapped avalanche paths, and the wind rose of the units from hourly reanalysis.
//!
//! Release terrain are cells of 28 to 55 degrees. Slope and aspect come from central differences (Horn's weights are not needed at 100 m).
//! The wind factor of a crest is `exp(a + b h)`, `h` the height in km above the mean of the surroundings, fitted at mountain stations
//! (`docs/research/avalanche.md`, section 12).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use super::{SECTORS, transport_rate};

/// Value of a cell outside every unit, region or path.
pub const NONE: u16 = u16::MAX;

/// Rules for the release terrain.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Lower limits of the bands, rising, and the height that stands for each band, m.
    pub band_from_m: Vec<f64>,
    pub band_height_m: Vec<f64>,
    pub slope_deg: [f64; 2],
    /// Cells of unit and band with less release terrain are left out, km2.
    pub min_release_km2: f64,
    /// Side of the square whose mean height counts as the surroundings, m, and the quantile that stands for the crests of a cell.
    pub surroundings_m: f64,
    pub crest_quantile: f64,
}

/// Wind on crests: `exp(a + b h)` with `h` within `max_km` of 0.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrestWind {
    pub a: f64,
    pub b_per_km: f64,
    pub max_km: f64,
}

/// Rasters of one grid, north up, row by row.
pub struct Rasters<'a> {
    pub rows: usize,
    pub cols: usize,
    pub cell_m: f64,
    /// Height, m; NaN outside the model.
    pub height_m: &'a [f32],
    pub units: &'a [u16],
    pub regions: &'a [u16],
    pub paths: &'a [u16],
}

#[derive(Default)]
struct Sum {
    aspects: [f64; 4],
    above: Vec<f64>,
}

/// Mean height of the square of `half` cells around every cell over the valid cells.
fn surroundings(r: &Rasters, half: usize) -> Vec<f64> {
    let w = r.cols + 1;
    let mut sums = vec![(0.0, 0.0); (r.rows + 1) * w];
    for i in 0..r.rows {
        let mut line = (0.0, 0.0);
        for j in 0..r.cols {
            let z = f64::from(r.height_m[i * r.cols + j]);
            if z.is_finite() {
                line = (line.0 + z, line.1 + 1.0);
            }
            let up = sums[i * w + j + 1];
            sums[(i + 1) * w + j + 1] = (up.0 + line.0, up.1 + line.1);
        }
    }
    let mut out = Vec::with_capacity(r.rows * r.cols);
    for i in 0..r.rows {
        let (a, b) = (i.saturating_sub(half), (i + half + 1).min(r.rows));
        for j in 0..r.cols {
            let (c, d) = (j.saturating_sub(half), (j + half + 1).min(r.cols));
            let f = |g: fn(&(f64, f64)) -> f64| {
                g(&sums[b * w + d]) - g(&sums[a * w + d]) - g(&sums[b * w + c])
                    + g(&sums[a * w + c])
            };
            out.push(f(|s| s.0) / f(|s| s.1).max(1.0));
        }
    }
    out
}

/// Texts of `cells.csv`, `region_cells.csv` and `path_cells.csv` (`path,unit,band` and the release terrain by aspect).
pub fn tables(r: &Rasters, rules: &Rules, wind: &CrestWind) -> Result<[String; 3], String> {
    let n = r.rows * r.cols;
    if [
        r.height_m.len(),
        r.units.len(),
        r.regions.len(),
        r.paths.len(),
    ] != [n; 4]
    {
        return Err("rasters of different size".into());
    }
    if rules.band_from_m.is_empty() || rules.band_from_m.len() != rules.band_height_m.len() {
        return Err("one height per band".into());
    }
    let mean = surroundings(r, (rules.surroundings_m / r.cell_m / 2.0) as usize);
    let km2 = r.cell_m * r.cell_m / 1e6;
    let mut cells: BTreeMap<(u16, usize), Sum> = BTreeMap::new();
    let mut regions: BTreeMap<(u16, u16, usize), f64> = BTreeMap::new();
    let mut paths: BTreeMap<(u16, u16, usize), [f64; 4]> = BTreeMap::new();
    for i in 1..r.rows.saturating_sub(1) {
        for j in 1..r.cols.saturating_sub(1) {
            let k = i * r.cols + j;
            let z = f64::from(r.height_m[k]);
            let unit = r.units[k];
            if unit == NONE || z.is_nan() || z < rules.band_from_m[0] {
                continue;
            }
            let band = rules.band_from_m.partition_point(|b| *b <= z) - 1;
            let cell = cells.entry((unit, band)).or_default();
            cell.above.push(z - mean[k]);
            let (east, north) = gradient(r, k);
            let slope = east.hypot(north).atan().to_degrees();
            if !(rules.slope_deg[0]..=rules.slope_deg[1]).contains(&slope) {
                continue;
            }
            // Direction down the slope: 0 north, 1 east, 2 south, 3 west.
            let down = (-east).atan2(-north).to_degrees();
            let aspect = ((down + 45.0).rem_euclid(360.0) / 90.0) as usize % 4;
            cell.aspects[aspect] += km2;
            if r.regions[k] != NONE {
                *regions.entry((r.regions[k], unit, band)).or_default() += km2;
            }
            if r.paths[k] != NONE {
                paths.entry((r.paths[k], unit, band)).or_default()[aspect] += km2;
            }
        }
    }
    cells.retain(|_, c| c.aspects.iter().sum::<f64>() > rules.min_release_km2);
    let mut out = [
        format!("{}\n", super::Tables::CELLS),
        format!("{}\n", super::Tables::REGION_CELLS),
        "path,unit,band,north_km2,east_km2,south_km2,west_km2\n".to_string(),
    ];
    for ((unit, band), c) in &mut cells {
        c.above.sort_by(f64::total_cmp);
        let at = rules.crest_quantile * (c.above.len() - 1) as f64;
        let (lo, part) = (at as usize, at.fract());
        let h = c.above[lo] + part * (c.above[(lo + 1).min(c.above.len() - 1)] - c.above[lo]);
        let factor = (wind.a + wind.b_per_km * (h / 1000.0).clamp(-wind.max_km, wind.max_km)).exp();
        let [n, e, s, w] = c.aspects;
        let _ = writeln!(
            out[0],
            "{unit},{band},{},{factor:.3},{n:.2},{e:.2},{s:.2},{w:.2}",
            rules.band_height_m[*band]
        );
    }
    for ((region, unit, band), km2) in &regions {
        if cells.contains_key(&(*unit, *band)) {
            let _ = writeln!(out[1], "{region},{unit},{band},{km2:.2}");
        }
    }
    for ((path, unit, band), [n, e, s, w]) in &paths {
        if cells.contains_key(&(*unit, *band)) {
            let _ = writeln!(out[2], "{path},{unit},{band},{n:.2},{e:.2},{s:.2},{w:.2}");
        }
    }
    Ok(out)
}

/// Statistical reach of an avalanche without a mapped path: `alpha = slope beta + intercept`, degrees. `beta` is the angle of the line from
/// the release to the first point of the track with less than `beta_point_deg`, `alpha` that to the end of the avalanche.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reach {
    pub slope: f64,
    pub intercept_deg: f64,
    pub beta_point_deg: f64,
    /// A mapped path that is larger holds many avalanches under one name; there the tracks count, km2.
    pub collective_km2: f64,
}

/// A point of a link in the open: position of the link, row and column of its cell.
pub type LinkPoint = (usize, usize, usize);

/// Rise of the ground to the east and to the north at a cell inside the grid.
fn gradient(r: &Rasters, k: usize) -> (f64, f64) {
    let at = |k: usize| f64::from(r.height_m[k]);
    (
        (at(k + 1) - at(k - 1)) / (2.0 * r.cell_m),
        (at(k - r.cols) - at(k + r.cols)) / (2.0 * r.cell_m),
    )
}

/// Whether every cell is release terrain.
fn release_terrain(r: &Rasters, rules: &Rules) -> Vec<bool> {
    let mut out = vec![false; r.rows * r.cols];
    for i in 1..r.rows.saturating_sub(1) {
        for j in 1..r.cols.saturating_sub(1) {
            let k = i * r.cols + j;
            let z = f64::from(r.height_m[k]);
            if r.units[k] == NONE || z.is_nan() || z < rules.band_from_m[0] {
                continue;
            }
            let (east, north) = gradient(r, k);
            let slope = east.hypot(north).atan().to_degrees();
            out[k] = (rules.slope_deg[0]..=rules.slope_deg[1]).contains(&slope);
        }
    }
    out
}

/// Cells that an avalanche from `start` runs over: down the steepest way until the line back to the start is flatter than `alpha`.
fn track(r: &Rasters, start: usize, reach: &Reach) -> Vec<usize> {
    let z = |k: usize| f64::from(r.height_m[k]);
    let angle = |k: usize, length: f64| ((z(start) - z(k)) / length).atan().to_degrees();
    let mut path = vec![start];
    let (mut k, mut length, mut alpha) = (start, 0.0, None);
    loop {
        let (i, j) = (k / r.cols, k % r.cols);
        if i == 0 || j == 0 || i + 1 >= r.rows || j + 1 >= r.cols {
            return path;
        }
        // The lowest neighbour by slope that the track has not crossed; the bottom of a valley may rise a little.
        let next = (0..9)
            .filter(|n| *n != 4)
            .map(|n| {
                let step = if n % 2 == 0 {
                    std::f64::consts::SQRT_2
                } else {
                    1.0
                };
                ((i + n / 3 - 1) * r.cols + j + n % 3 - 1, step * r.cell_m)
            })
            .filter(|(n, _)| z(*n).is_finite() && !path.contains(n))
            .max_by(|a, b| ((z(k) - z(a.0)) / a.1).total_cmp(&((z(k) - z(b.0)) / b.1)));
        let Some((next, step)) = next else {
            return path;
        };
        if alpha.is_none() && ((z(k) - z(next)) / step).atan().to_degrees() < reach.beta_point_deg {
            if length == 0.0 {
                return path;
            }
            alpha = Some(reach.slope * angle(k, length) + reach.intercept_deg);
        }
        length += step;
        if alpha.is_some_and(|a| angle(next, length) < a) {
            return path;
        }
        path.push(next);
        k = next;
    }
}

/// Text of `link_release.csv`: the share of the release terrain of every unit from which avalanches reach a link. Where the country has
/// mapped paths (`r.paths`), those that hold a point of the link; without any and in collective paths, the tracks from the release terrain. `skip` names mapped
/// paths that are fully built up.
pub fn link_release(
    r: &Rasters,
    rules: &Rules,
    reach: &Reach,
    ids: &[String],
    points: &[LinkPoint],
    skip: &[u16],
) -> String {
    let release = release_terrain(r, rules);
    let mut all: BTreeMap<u16, f64> = BTreeMap::new();
    for (k, _) in release.iter().enumerate().filter(|(_, yes)| **yes) {
        *all.entry(r.units[k]).or_default() += 1.0;
    }
    let mut hit: BTreeMap<(usize, u16), f64> = BTreeMap::new();
    let mapped = r.paths.iter().any(|p| *p != NONE);
    let mut size = vec![0usize; usize::from(NONE) + 1];
    r.paths.iter().for_each(|p| size[usize::from(*p)] += 1);
    let largest = reach.collective_km2 * 1e6 / (r.cell_m * r.cell_m);
    // Links by mapped path and by cell.
    let (mut by_path, mut by_cell): (
        BTreeMap<u16, BTreeSet<usize>>,
        BTreeMap<usize, BTreeSet<usize>>,
    ) = Default::default();
    for &(link, i, j) in points {
        let k = i * r.cols + j;
        by_path.entry(r.paths[k]).or_default().insert(link);
        by_cell.entry(k).or_default().insert(link);
    }
    for (k, _) in release.iter().enumerate().filter(|(_, yes)| **yes) {
        let path = r.paths[k];
        if skip.contains(&path) || (mapped && path == NONE) {
            continue;
        }
        let links: BTreeSet<usize> = if mapped && size[usize::from(path)] as f64 <= largest {
            by_path.get(&path).cloned().unwrap_or_default()
        } else {
            let cells = track(r, k, reach);
            cells
                .iter()
                .filter_map(|c| by_cell.get(c))
                .flatten()
                .copied()
                .collect()
        };
        for l in links {
            *hit.entry((l, r.units[k])).or_default() += 1.0;
        }
    }
    let mut out = format!("{}\n", super::release::Release::LINKS);
    for ((link, unit), n) in &hit {
        let _ = writeln!(out, "{},{unit},{:.5}", ids[*link], n / all[unit]);
    }
    out
}

/// Shares of the snow transport by the direction the wind comes from, from hourly wind components at 10 m (towards east and north, m s-1).
/// `factor` brings the wind to the crests.
pub fn rose(hours: impl Iterator<Item = (f64, f64)>, factor: f64) -> [f64; SECTORS] {
    let mut out = [0.0; SECTORS];
    for (east, north) in hours {
        let from = (-east).atan2(-north).to_degrees().rem_euclid(360.0);
        let sector = (from / 360.0 * SECTORS as f64).round() as usize % SECTORS;
        out[sector] += transport_rate(factor * east.hypot(north));
    }
    let sum: f64 = out.iter().sum();
    if sum > 0.0 {
        out.map(|s| s / sum)
    } else {
        [1.0 / SECTORS as f64; SECTORS]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ridge_gives_two_aspects_and_a_windy_crest() {
        // A ridge from north to south: 100 m cells, 40 degrees on both sides, crest at column 20.
        let (rows, cols) = (40, 41);
        let height: Vec<f32> = (0..rows * cols)
            .map(|k| (2400.0 - 83.9 * ((k % cols) as f64 - 20.0).abs()) as f32)
            .collect();
        let zero = vec![0; rows * cols];
        let none = vec![NONE; rows * cols];
        let r = Rasters {
            rows,
            cols,
            cell_m: 100.0,
            height_m: &height,
            units: &zero,
            regions: &zero,
            paths: &none,
        };
        let rules = Rules {
            band_from_m: vec![1000.0, 2000.0],
            band_height_m: vec![1500.0, 2250.0],
            slope_deg: [28.0, 55.0],
            min_release_km2: 0.2,
            surroundings_m: 4200.0,
            crest_quantile: 0.9,
        };
        let wind = CrestWind {
            a: 1.0,
            b_per_km: 1.0,
            max_km: 0.7,
        };
        let [cells, regions, paths] = tables(&r, &rules, &wind).unwrap();
        let t = super::super::Tables::parse(
            [
                &cells,
                "region,id\n0,X\n",
                &regions,
                "unit,n,ne,e,se,s,sw,w,nw\n0,0,0,0,0,0,0,1,0\n",
            ],
            1,
        )
        .unwrap();
        assert_eq!((t.cells.len(), paths.lines().count()), (2, 1));
        let top = &t.cells[1];
        assert_eq!(top.release_km2[0], 0.0);
        assert!(
            (top.release_km2[1] - 1.52).abs() < 1e-9 && (top.release_km2[3] - 1.52).abs() < 1e-9,
            "{top:?}"
        );
        assert!(top.crest_wind > t.cells[0].crest_wind);
        assert!((t.regions[0].cells.iter().map(|c| c.1).sum::<f64>() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_line_in_the_valley_is_reached_by_track_or_mapped_path() {
        // A slope of 35 degrees over 1.4 km to the west, then flat ground with 2 degrees.
        let (rows, cols) = (5, 60);
        let height: Vec<f32> = (0..rows * cols)
            .map(|k| {
                let x = (k % cols) as f64;
                (1200.0 + 70.0 * (x - 40.0).max(0.0) + 3.5 * x) as f32
            })
            .collect();
        let zero = vec![0; rows * cols];
        let none = vec![NONE; rows * cols];
        let mut r = Rasters {
            rows,
            cols,
            cell_m: 100.0,
            height_m: &height,
            units: &zero,
            regions: &zero,
            paths: &none,
        };
        let rules = Rules {
            band_from_m: vec![1000.0],
            band_height_m: vec![1500.0],
            slope_deg: [28.0, 55.0],
            min_release_km2: 0.0,
            surroundings_m: 4200.0,
            crest_quantile: 0.9,
        };
        let reach = Reach {
            slope: 0.946,
            intercept_deg: -0.83,
            beta_point_deg: 10.0,
            collective_km2: 10.0,
        };
        // From the top cell: 1.8 km of slope with 73.5 m a cell, beta 36.3 degrees, alpha 33.5; one more cell gives 34.9, two 33.5.
        let top = track(&r, 2 * cols + 58, &reach);
        let end = top.last().unwrap() % cols;
        assert!((38..=39).contains(&end), "{end}");
        let ids = ["near".to_string(), "far".to_string()];
        let points = [(0, 2, 39), (1, 2, 20)];
        let share = |text: &str| -> Vec<(String, f64)> {
            let row = |l: &str| {
                let v: Vec<&str> = l.split(',').collect();
                (v[0].to_string(), v[2].parse().unwrap())
            };
            text.lines().skip(1).map(row).collect()
        };
        let terrain = share(&link_release(&r, &rules, &reach, &ids, &points, &[]));
        assert_eq!(terrain.len(), 1);
        assert!(
            terrain[0].0 == "near" && terrain[0].1 > 0.1 && terrain[0].1 < 0.4,
            "{terrain:?}"
        );
        // A mapped path over the whole of row 2 reaches both; a path that is built up none.
        let paths: Vec<u16> = (0..rows * cols)
            .map(|k| if k / cols == 2 { 7 } else { NONE })
            .collect();
        r.paths = &paths;
        let mapped = share(&link_release(&r, &rules, &reach, &ids, &points, &[]));
        assert_eq!(mapped.len(), 2);
        assert!((mapped[0].1 - 1.0 / 3.0).abs() < 1e-4, "{mapped:?}");
        assert!(share(&link_release(&r, &rules, &reach, &ids, &points, &[7])).is_empty());
    }

    #[test]
    fn a_rose_weighs_the_strong_wind() {
        // One hour of 10 m/s from the west against ten hours of 5 m/s from the north: 2^4.04 = 16.4 against 10.
        let r = rose(
            (0..11).map(|k| if k == 0 { (10.0, 0.0) } else { (0.0, -5.0) }),
            1.0,
        );
        assert!((r[6] - 16.45 / 26.45).abs() < 1e-3 && (r[0] - 10.0 / 26.45).abs() < 1e-3);
    }
}
