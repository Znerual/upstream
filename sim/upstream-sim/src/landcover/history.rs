//! Class shares per unit and year from several land-cover datasets.
//!
//! Three kinds of input layers, each a raster of dataset codes on the unit grid that is
//! converted to shares per unit with a code map (`regions/common/landcover_*.csv`):
//!
//! - the **present** layer, the best and finest map of the present day (a 10 m product),
//! - **change** layers of several years from a coarser, consistent survey series
//!   (a 25 ha minimum mapping unit), which date the changes since the present layer,
//! - **history** layers, annual reconstructions that reach back before the surveys.
//!
//! The datasets use different class systems and resolutions, so absolute shares are not
//! compared across them. Each coarser layer contributes only its change relative to a
//! reference year, added to the finer layer's shares (delta approach, as used to combine
//! land-cover products in change-detection work):
//!
//! `S(y) = S_present + (C(y) - C(y_ref))` for the survey years, then
//! `S(y) = S(y0) + (H(y) - H(y0))` for earlier years, with `y0` the first survey year,
//! linear interpolation between anchor years and constant outside them. Shares are computed
//! per group (all forest classes together, because the datasets resolve only the group);
//! only land groups change, groups a dataset does not distinguish keep their present
//! shares; the result is clipped at zero and the land groups are rescaled to the present
//! land total of the unit (water and ice stay as in the present layer). Finally each
//! group is split into its classes with the ratio of the finest class-level layer (the
//! survey of the reference year).

use std::collections::BTreeMap;

use super::params::{ClassTable, CodeMap};

/// Share of every code among the classified cells of every unit. Cells with a label at or
/// beyond `units` or with the no-data code are ignored.
pub fn zonal_code_shares(
    labels: &[usize],
    raster: &[u16],
    nodata: u16,
    units: usize,
) -> Vec<BTreeMap<u32, f64>> {
    assert_eq!(labels.len(), raster.len(), "one code per label cell");
    let mut counts: Vec<BTreeMap<u32, f64>> = vec![BTreeMap::new(); units];
    for (&unit, &code) in labels.iter().zip(raster) {
        if unit < units && code != nodata {
            *counts[unit].entry(u32::from(code)).or_insert(0.0) += 1.0;
        }
    }
    for c in &mut counts {
        let total: f64 = c.values().sum();
        if total > 0.0 {
            for v in c.values_mut() {
                *v /= total;
            }
        }
    }
    counts
}

/// Level at which a code map is applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Targets are resolved to groups (classes count for their group).
    Group,
    /// Targets must resolve to a single class.
    Class,
}

/// Converts code shares to shares of the table's groups or classes (all classes, land and
/// other). Codes missing from the map are dropped and the rest is renormalised. Also
/// returns which entries the map can resolve at all.
pub fn map_shares(
    codes: &[BTreeMap<u32, f64>],
    map: &CodeMap,
    table: &ClassTable,
    level: Level,
) -> Result<(Vec<Vec<f64>>, Vec<bool>), String> {
    let names: Vec<String> = match level {
        Level::Group => table.groups(),
        Level::Class => table.classes.iter().map(|c| c.name.clone()).collect(),
    };
    let resolve = |target: &str| -> Result<usize, String> {
        match level {
            Level::Group => {
                let group = table
                    .classes
                    .iter()
                    .find(|c| c.name == target)
                    .map(|c| c.group.as_str())
                    .unwrap_or(target);
                names
                    .iter()
                    .position(|g| g == group)
                    .ok_or(format!("code map: unknown class or group {target:?}"))
            }
            Level::Class => {
                if let Some(i) = names.iter().position(|n| n == target) {
                    return Ok(i);
                }
                let members: Vec<usize> = table
                    .classes
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.group == target)
                    .map(|(i, _)| i)
                    .collect();
                match members.as_slice() {
                    [one] => Ok(*one),
                    _ => Err(format!("code map: {target:?} is not a single class")),
                }
            }
        }
    };
    let mut resolved = vec![false; names.len()];
    for list in map.targets.values() {
        for (t, _) in list {
            resolved[resolve(t)?] = true;
        }
    }
    let mut out = Vec::with_capacity(codes.len());
    for unit in codes {
        let mut row = vec![0.0; names.len()];
        for (code, share) in unit {
            if let Some(list) = map.targets.get(code) {
                for (t, w) in list {
                    row[resolve(t)?] += share * w;
                }
            }
        }
        let total: f64 = row.iter().sum();
        if total > 0.0 {
            for v in &mut row {
                *v /= total;
            }
        }
        out.push(row);
    }
    Ok((out, resolved))
}

/// A layer of group shares `[unit][group]` for one year.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub year: i32,
    pub shares: Vec<Vec<f64>>,
    /// Groups the dataset distinguishes; only those take part in the change terms.
    pub resolved: Vec<bool>,
}

/// Class shares `[year][unit][class]` for consecutive years from `first_year`, over all
/// classes of the table (land and other).
#[derive(Clone, Debug, PartialEq)]
pub struct ShareHistory {
    pub first_year: i32,
    pub classes: Vec<String>,
    pub shares: Vec<Vec<Vec<f64>>>,
}

impl ShareHistory {
    /// Shares of all units in a year; years outside the range take the nearest year.
    pub fn at(&self, year: i32) -> &[Vec<f64>] {
        let i = (year - self.first_year).clamp(0, self.shares.len() as i32 - 1) as usize;
        &self.shares[i]
    }

    pub fn last_year(&self) -> i32 {
        self.first_year + self.shares.len() as i32 - 1
    }

    /// CSV text `year,unit,class,share`.
    pub fn to_csv(&self) -> String {
        let mut out = String::from("year,unit,class,share\n");
        for (y, units) in self.shares.iter().enumerate() {
            for (u, row) in units.iter().enumerate() {
                for (c, s) in row.iter().enumerate() {
                    out.push_str(&format!(
                        "{},{u},{},{s:.6}\n",
                        self.first_year + y as i32,
                        self.classes[c]
                    ));
                }
            }
        }
        out
    }

    /// Parses [`ShareHistory::to_csv`] output.
    pub fn from_csv(text: &str) -> Result<Self, String> {
        let mut rows: Vec<(i32, usize, String, f64)> = Vec::new();
        for line in text.lines().skip(1).filter(|l| !l.trim().is_empty()) {
            let p: Vec<&str> = line.split(',').collect();
            if p.len() != 4 {
                return Err(format!("shares csv: bad row {line:?}"));
            }
            rows.push((
                p[0].parse().map_err(|_| "shares csv: bad year")?,
                p[1].parse().map_err(|_| "shares csv: bad unit")?,
                p[2].to_string(),
                p[3].parse().map_err(|_| "shares csv: bad share")?,
            ));
        }
        let first_year = rows.iter().map(|r| r.0).min().ok_or("shares csv: empty")?;
        let last_year = rows.iter().map(|r| r.0).max().unwrap();
        let units = rows.iter().map(|r| r.1).max().unwrap() + 1;
        let mut classes: Vec<String> = Vec::new();
        for r in &rows {
            if !classes.contains(&r.2) {
                classes.push(r.2.clone());
            }
        }
        let mut shares =
            vec![vec![vec![0.0; classes.len()]; units]; (last_year - first_year + 1) as usize];
        for (y, u, c, s) in rows {
            let ci = classes.iter().position(|n| *n == c).unwrap();
            shares[(y - first_year) as usize][u][ci] = s;
        }
        Ok(Self {
            first_year,
            classes,
            shares,
        })
    }
}

/// Linear interpolation of layers (sorted by year) at `year`, constant outside.
fn layer_at(layers: &[Layer], year: i32) -> Vec<Vec<f64>> {
    let first = &layers[0];
    let last = &layers[layers.len() - 1];
    if year <= first.year {
        return first.shares.clone();
    }
    if year >= last.year {
        return last.shares.clone();
    }
    let hi = layers.iter().position(|l| l.year >= year).unwrap();
    let (a, b) = (&layers[hi - 1], &layers[hi]);
    let t = f64::from(year - a.year) / f64::from(b.year - a.year);
    a.shares
        .iter()
        .zip(&b.shares)
        .map(|(ra, rb)| ra.iter().zip(rb).map(|(x, y)| x + t * (y - x)).collect())
        .collect()
}

/// `base + (layer - reference)` on the groups that the layer resolves and that are land.
fn add_change(
    base: &[Vec<f64>],
    layer: &[Vec<f64>],
    reference: &[Vec<f64>],
    resolved: &[bool],
    land: &[bool],
) -> Vec<Vec<f64>> {
    base.iter()
        .zip(layer.iter().zip(reference))
        .map(|(b, (l, r))| {
            b.iter()
                .enumerate()
                .map(|(g, &v)| {
                    if resolved[g] && land[g] {
                        v + l[g] - r[g]
                    } else {
                        v
                    }
                })
                .collect()
        })
        .collect()
}

/// Composes the share history (see the module header). `refine` gives class shares
/// `[unit][class]` (all classes of the table) used to split groups; it may be `None`, then
/// groups split equally. Years run from `first_year` to `last_year`.
pub fn compose(
    table: &ClassTable,
    present: &Layer,
    changes: &[Layer],
    history: &[Layer],
    refine: Option<&[Vec<f64>]>,
    first_year: i32,
    last_year: i32,
) -> ShareHistory {
    let groups = table.groups();
    let land: Vec<bool> = groups
        .iter()
        .map(|g| table.classes.iter().any(|c| &c.group == g && c.land))
        .collect();
    let units = present.shares.len();

    let mut anchors: Vec<Layer> = vec![Layer {
        year: present.year,
        shares: present.shares.clone(),
        resolved: present.resolved.clone(),
    }];
    let mut changes = changes.to_vec();
    changes.sort_by_key(|l| l.year);
    if let Some(reference) = changes.last() {
        for c in &changes {
            anchors.push(Layer {
                year: c.year,
                shares: add_change(
                    &present.shares,
                    &c.shares,
                    &reference.shares,
                    &c.resolved,
                    &land,
                ),
                resolved: c.resolved.clone(),
            });
        }
    }
    anchors.sort_by_key(|l| l.year);
    let mut history = history.to_vec();
    history.sort_by_key(|l| l.year);
    if !history.is_empty() {
        let (y0, s0) = (anchors[0].year, anchors[0].shares.clone());
        let h0 = layer_at(&history, y0);
        for h in history.iter().filter(|h| h.year < y0) {
            anchors.push(Layer {
                year: h.year,
                shares: add_change(&s0, &h.shares, &h0, &h.resolved, &land),
                resolved: h.resolved.clone(),
            });
        }
        anchors.sort_by_key(|l| l.year);
    }
    anchors.dedup_by_key(|l| l.year);

    // Class split ratios per unit and group.
    let classes: Vec<String> = table.classes.iter().map(|c| c.name.clone()).collect();
    let group_of: Vec<usize> = table
        .classes
        .iter()
        .map(|c| groups.iter().position(|g| *g == c.group).unwrap())
        .collect();
    let mut mean_refine = vec![0.0; classes.len()];
    if let Some(r) = refine {
        for row in r {
            for (m, v) in mean_refine.iter_mut().zip(row) {
                *m += v / units as f64;
            }
        }
    }
    let split = |u: usize, c: usize| -> f64 {
        let members: Vec<usize> = (0..classes.len())
            .filter(|&k| group_of[k] == group_of[c])
            .collect();
        let basis = |row: &[f64]| -> Option<f64> {
            let total: f64 = members.iter().map(|&k| row[k]).sum();
            (total > 1e-9).then(|| row[c] / total)
        };
        refine
            .and_then(|r| basis(&r[u]))
            .or_else(|| basis(&mean_refine))
            .unwrap_or(1.0 / members.len() as f64)
    };

    let land_total: Vec<f64> = present
        .shares
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .filter(|(g, _)| land[*g])
                .map(|(_, v)| v)
                .sum()
        })
        .collect();
    let mut shares = Vec::new();
    for year in first_year..=last_year {
        let mut groups_now = layer_at(&anchors, year);
        for (u, row) in groups_now.iter_mut().enumerate() {
            for v in row.iter_mut() {
                *v = v.max(0.0);
            }
            let now: f64 = row
                .iter()
                .enumerate()
                .filter(|(g, _)| land[*g])
                .map(|(_, v)| v)
                .sum();
            if now > 1e-12 {
                for (g, v) in row.iter_mut().enumerate() {
                    if land[g] {
                        *v *= land_total[u] / now;
                    }
                }
            }
        }
        shares.push(
            groups_now
                .iter()
                .enumerate()
                .map(|(u, row)| {
                    (0..classes.len())
                        .map(|c| row[group_of[c]] * split(u, c))
                        .collect()
                })
                .collect(),
        );
    }
    ShareHistory {
        first_year,
        classes,
        shares,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMON: &str = include_str!("../../../../regions/common/landcover.toml");

    fn table() -> ClassTable {
        ClassTable::parse(COMMON).unwrap()
    }

    #[test]
    fn zonal_shares_count_cells_per_unit_and_skip_nodata() {
        let labels = [0, 0, 0, 1, 1, usize::MAX];
        let raster = [10u16, 10, 20, 20, 65535, 10];
        let z = zonal_code_shares(&labels, &raster, 65535, 2);
        assert!((z[0][&10] - 2.0 / 3.0).abs() < 1e-12);
        assert!((z[1][&20] - 1.0).abs() < 1e-12);
    }

    #[test]
    fn group_and_class_level_maps_resolve_targets() {
        let t = table();
        let map = CodeMap::parse(
            "code,name,class,weight\n10,tree,forest,1\n40,crop,crop,1\n80,water,water,1\n",
        )
        .unwrap();
        let codes = vec![BTreeMap::from([
            (10u32, 0.5),
            (40, 0.3),
            (80, 0.2),
            (99, 0.0),
        ])];
        let (g, resolved) = map_shares(&codes, &map, &t, Level::Group).unwrap();
        let groups = t.groups();
        let gi = |n: &str| groups.iter().position(|x| x == n).unwrap();
        assert!((g[0][gi("forest")] - 0.5).abs() < 1e-12);
        assert!(resolved[gi("forest")] && !resolved[gi("grass")]);
        // Class level: "forest" has two classes, so it cannot be a class target.
        assert!(map_shares(&codes, &map, &t, Level::Class).is_err());
    }

    #[test]
    fn deltas_move_shares_and_keep_the_land_total_and_water() {
        let t = table();
        let groups = t.groups();
        let gi = |n: &str| groups.iter().position(|x| x == n).unwrap();
        let mut resolved = vec![false; groups.len()];
        for n in ["forest", "crop", "grass"] {
            resolved[gi(n)] = true;
        }
        let row = |forest: f64, crop: f64, grass: f64, water: f64| {
            let mut r = vec![0.0; groups.len()];
            r[gi("forest")] = forest;
            r[gi("crop")] = crop;
            r[gi("grass")] = grass;
            r[gi("water")] = water;
            r
        };
        let present = Layer {
            year: 2021,
            shares: vec![row(0.5, 0.2, 0.2, 0.1)],
            resolved: resolved.clone(),
        };
        let mk = |year, f, c, g| Layer {
            year,
            shares: vec![row(f, c, g, 0.1)],
            resolved: resolved.clone(),
        };
        // Surveys: forest grew by 0.05 from 1990 to 2018; reconstruction: 0.1 more since 1950.
        let changes = vec![mk(1990, 0.40, 0.30, 0.20), mk(2018, 0.45, 0.25, 0.20)];
        let history = vec![mk(1950, 0.30, 0.40, 0.20), mk(1990, 0.40, 0.30, 0.20)];
        let h = compose(&t, &present, &changes, &history, None, 1950, 2030);
        let f = |y: i32| -> f64 {
            h.at(y)[0]
                .iter()
                .zip(&h.classes)
                .filter(|(_, c)| c.starts_with("forest"))
                .map(|(s, _)| s)
                .sum()
        };
        assert!((f(2021) - 0.5).abs() < 1e-9 && (f(2030) - 0.5).abs() < 1e-9);
        assert!((f(2018) - 0.5).abs() < 1e-9);
        assert!((f(1990) - 0.45).abs() < 1e-9, "{}", f(1990));
        assert!((f(1950) - 0.35).abs() < 1e-9, "{}", f(1950));
        for y in 1950..=2030 {
            let row = &h.at(y)[0];
            let sum: f64 = row.iter().sum();
            assert!((sum - 1.0).abs() < 1e-9, "year {y} sums to {sum}");
            let water: f64 = h
                .classes
                .iter()
                .zip(row)
                .filter(|(c, _)| *c == "water")
                .map(|(_, s)| s)
                .sum();
            assert!((water - 0.1).abs() < 1e-9);
        }
        // Linear interpolation between anchors.
        assert!((f(1970) - (0.35 + 0.10 * 0.5)).abs() < 1e-9);
    }

    #[test]
    fn groups_split_with_the_refinement_ratio() {
        let t = table();
        let groups = t.groups();
        let mut r = vec![0.0; groups.len()];
        r[groups.iter().position(|g| g == "forest").unwrap()] = 1.0;
        let present = Layer {
            year: 2021,
            shares: vec![r],
            resolved: vec![true; groups.len()],
        };
        let mut refine = vec![0.0; t.classes.len()];
        let ci = |n: &str| t.classes.iter().position(|c| c.name == n).unwrap();
        refine[ci("forest_conifer")] = 0.3;
        refine[ci("forest_broadleaf")] = 0.1;
        let h = compose(&t, &present, &[], &[], Some(&[refine]), 2021, 2021);
        assert!((h.at(2021)[0][ci("forest_conifer")] - 0.75).abs() < 1e-9);
        assert!((h.at(2021)[0][ci("forest_broadleaf")] - 0.25).abs() < 1e-9);
    }

    #[test]
    fn csv_round_trip() {
        let t = table();
        let groups = t.groups();
        let mut r = vec![0.0; groups.len()];
        r[0] = 1.0;
        let present = Layer {
            year: 2000,
            shares: vec![r.clone(), r],
            resolved: vec![true; groups.len()],
        };
        let h = compose(&t, &present, &[], &[], None, 1999, 2001);
        let back = ShareHistory::from_csv(&h.to_csv()).unwrap();
        assert_eq!(back.first_year, 1999);
        assert_eq!(back.shares.len(), 3);
        for (a, b) in h.shares[1][1].iter().zip(&back.shares[1][1]) {
            assert!((a - b).abs() < 1e-6);
        }
    }
}
