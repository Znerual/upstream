//! Geology of the map: lithology class per display cell and per unit, with the karst share
//! and aquifer properties of every class.
//!
//! Export side (called from [`crate::export`]): the 25 m lithology raster of the offline
//! pipeline (`grid/lithology.bin` with `lithology.json`, one `u8` class per cell, 255 for
//! no data) is
//!
//! - resampled to the display grid by majority vote ([`resample_classes`], the same cell
//!   alignment as [`crate::export::display_labels`]);
//! - reduced to a dominant class per unit ([`unit_dominant`]) and the area-weighted mean of
//!   the aquifer properties of the class table ([`unit_means`]).
//!
//! Game side: [`Geology`] loads the three files the export writes (`lithology.u8`,
//! `geology.json`, `unit_geology.csv`) and serves them to the views (`crate::views`).
//!
//! Nothing here depends on the region: class names come from the raster header and the
//! per-class values from the region's tables (karst shares, aquifer properties); both are
//! arguments.

use std::{collections::BTreeMap, fs, path::Path};

use serde::{Deserialize, Serialize};
use upstream_sim::{forcing, groundwater::AquiferClassTable, karst::KarstShareTable};

use crate::{
    export::GridGeometry,
    package::{NO_UNIT, Table},
};

/// Class index meaning "no lithology data".
pub const NO_CLASS: u8 = 255;

/// One lithology class of the map legend.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ClassInfo {
    pub index: u8,
    pub name: String,
    /// Karst share of the class, 0 to 1 (region's karst table).
    pub karst_share: f64,
    /// log10 hydraulic conductivity, m/s (region's aquifer table; `NaN` stored as null
    /// when the table is missing).
    pub log10_conductivity_ms: Option<f64>,
    pub specific_yield: Option<f64>,
    /// Published range of the specific yield (region's aquifer table, optional columns).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specific_yield_range: Option<(f64, f64)>,
}

/// Classes of the raster header (`{"0": "name", ...}`) with the region's tables applied.
/// Classes missing from the karst table count as non-karst; the aquifer table is optional.
pub fn class_table(
    header_classes: &serde_json::Value,
    karst: Option<&KarstShareTable>,
    aquifer: Option<&AquiferClassTable>,
) -> Result<Vec<ClassInfo>, String> {
    let classes = header_classes
        .as_object()
        .ok_or("lithology header has no classes")?;
    let mut out = Vec::with_capacity(classes.len());
    for (key, name) in classes {
        let index: usize = key
            .parse()
            .map_err(|_| format!("bad lithology class index {key:?}"))?;
        if index >= usize::from(NO_CLASS) {
            return Err(format!("lithology class index {index} out of range"));
        }
        let name = name.as_str().unwrap_or("").to_string();
        let props = aquifer.and_then(|t| t.get(&name));
        out.push(ClassInfo {
            index: index as u8,
            karst_share: karst.map_or(0.0, |t| t.share(&name)),
            log10_conductivity_ms: props.map(|p| p.0),
            specific_yield: props.map(|p| p.1),
            specific_yield_range: aquifer.and_then(|t| t.specific_yield_range(&name)),
            name,
        });
    }
    out.sort_by_key(|c| c.index);
    Ok(out)
}

/// Dominant class of every unit and its share of the unit's classified cells. Units
/// without classified cells get `(NO_CLASS, 0)`; ties go to the lowest class index.
pub fn unit_dominant(labels: &[usize], class: &[u8], units: usize) -> Vec<(u8, f64)> {
    assert_eq!(labels.len(), class.len(), "one class per fine cell");
    let mut counts = vec![[0u32; 255]; units];
    for (&unit, &c) in labels.iter().zip(class) {
        if unit < units && c != NO_CLASS {
            counts[unit][usize::from(c)] += 1;
        }
    }
    counts
        .iter()
        .map(|row| {
            let total: u32 = row.iter().sum();
            if total == 0 {
                return (NO_CLASS, 0.0);
            }
            let mut best = 0;
            for (c, &n) in row.iter().enumerate() {
                if n > row[best] {
                    best = c;
                }
            }
            (best as u8, f64::from(row[best]) / f64::from(total))
        })
        .collect()
}

/// Area-weighted mean per unit of a per-class value (`value[class]`, 255 entries).
pub fn unit_means(labels: &[usize], class: &[u8], value: &[f64], units: usize) -> Vec<f64> {
    forcing::unit_class_mean(labels, class, value, units)
}

/// Resamples the class raster of the fine grid to the display grid by majority vote over
/// the fine cells of every display cell; ties go to the lowest class, display cells
/// without any classified fine cell get [`NO_CLASS`]. Only cells with `inside[cell]` are
/// filled. Alignment rules as for [`crate::export::display_labels`].
pub fn resample_classes(
    class: &[u8],
    fine: &GridGeometry,
    display: &GridGeometry,
    inside: &[bool],
) -> Result<Vec<u8>, String> {
    if class.len() != fine.rows * fine.cols || inside.len() != display.rows * display.cols {
        return Err("raster sizes do not match their geometry".into());
    }
    let integral = |v: f64| (v - v.round()).abs() < 1e-6;
    let factor = display.cell_m / fine.cell_m;
    let col0 = (display.origin_x - fine.origin_x) / fine.cell_m;
    let row0 = (fine.origin_y - display.origin_y) / fine.cell_m;
    if !(integral(factor) && integral(col0) && integral(row0) && factor >= 1.0) {
        return Err("display grid is not aligned with the lithology grid".into());
    }
    let (factor, col0, row0) = (
        factor.round() as i64,
        col0.round() as i64,
        row0.round() as i64,
    );
    let (w, h) = (display.cols, display.rows);
    let mut out = vec![NO_CLASS; w * h];
    for j in 0..h {
        for i in 0..w {
            if !inside[j * w + i] {
                continue;
            }
            let mut counts = [0u32; 255];
            for fj in 0..factor {
                for fi in 0..factor {
                    let (r, c) = (row0 + j as i64 * factor + fj, col0 + i as i64 * factor + fi);
                    if r < 0 || c < 0 || r >= fine.rows as i64 || c >= fine.cols as i64 {
                        continue;
                    }
                    let k = class[r as usize * fine.cols + c as usize];
                    if k != NO_CLASS {
                        counts[usize::from(k)] += 1;
                    }
                }
            }
            let mut best = None;
            for (k, &n) in counts.iter().enumerate() {
                if n > 0 && best.is_none_or(|b: usize| n > counts[b]) {
                    best = Some(k);
                }
            }
            if let Some(k) = best {
                out[j * w + i] = k as u8;
            }
        }
    }
    Ok(out)
}

/// Family of a class name for the legend colours: carbonate, clastic and sedimentary,
/// crystalline and metamorphic, volcanic, unconsolidated and other. Matches on generic
/// rock-type words, not on region names.
fn family(name: &str) -> usize {
    let n = name.to_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if any(&["carbonat", "limestone", "marble", "dolomit"]) {
        0
    } else if any(&[
        "clastic",
        "sandstone",
        "molasse",
        "flysch",
        "conglomerate",
        "sediment",
    ]) {
        1
    } else if any(&[
        "gneiss",
        "granit",
        "schist",
        "amphibol",
        "crystalline",
        "migmatite",
        "eclogite",
        "granulite",
        "phyllite",
        "quartzite",
        "serpentin",
        "greenschist",
    ]) {
        2
    } else if any(&["basalt", "andesite", "volcan", "tuff", "dyke"]) {
        3
    } else if any(&[
        "quaternary",
        "alluvi",
        "glacier",
        "moraine",
        "gravel",
        "sand",
    ]) {
        4
    } else {
        5
    }
}

/// Legend colour of a class: a hue per rock family, varied in lightness by the class
/// index so that neighbouring classes of one family stay distinguishable. Deterministic.
pub fn class_color(name: &str, index: u8) -> [f32; 3] {
    const BASE: [[f32; 3]; 6] = [
        [0.36, 0.58, 0.82], // carbonate: blue
        [0.90, 0.74, 0.38], // clastic and sedimentary: sand
        [0.82, 0.42, 0.44], // crystalline and metamorphic: red
        [0.62, 0.46, 0.74], // volcanic: purple
        [0.80, 0.78, 0.70], // unconsolidated: pale grey-brown
        [0.55, 0.68, 0.52], // other: green-grey
    ];
    let base = BASE[family(name)];
    let shift = (f32::from(index % 5) - 2.0) * 0.06;
    std::array::from_fn(|k| (base[k] + shift).clamp(0.05, 0.98))
}

/// Per-unit geology as exported to `unit_geology.csv`.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitGeology {
    pub dominant_class: u8,
    pub dominant_fraction: f64,
    /// Area-weighted mean log10 conductivity (m/s); `NaN` without aquifer table.
    pub log10_conductivity_ms: f64,
    /// Area-weighted mean specific yield; `NaN` without aquifer table.
    pub specific_yield: f64,
    /// Area-weighted means of the lowest and highest specific yield of the classes; `NaN`
    /// without ranges in the aquifer table (`upstream_sim::basin::AquiferPattern`).
    pub specific_yield_min: f64,
    pub specific_yield_max: f64,
}

/// Rows of `unit_geology.csv` for all units.
pub fn unit_geology(
    labels: &[usize],
    class: &[u8],
    classes: &[ClassInfo],
    units: usize,
) -> Vec<UnitGeology> {
    let dominant = unit_dominant(labels, class, units);
    let mut log_k = vec![f64::NAN; 255];
    let mut sy = vec![f64::NAN; 255];
    let (mut lo, mut hi) = (vec![f64::NAN; 255], vec![f64::NAN; 255]);
    for c in classes {
        if let (Some(k), Some(y)) = (c.log10_conductivity_ms, c.specific_yield) {
            log_k[usize::from(c.index)] = k;
            sy[usize::from(c.index)] = y;
        }
        if let Some((a, b)) = c.specific_yield_range {
            lo[usize::from(c.index)] = a;
            hi[usize::from(c.index)] = b;
        }
    }
    // The ranges only when every class has one (the table's default row covers the rest).
    let have_ranges =
        !classes.is_empty() && classes.iter().all(|c| c.specific_yield_range.is_some());
    // Cells of classes without values would poison the mean with NaN, so replace them by
    // the table mean of classes that have values (only for the mean, not the class).
    let fill = |v: &mut [f64]| {
        let known: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
        if known.is_empty() {
            return;
        }
        let mean = known.iter().sum::<f64>() / known.len() as f64;
        for x in v.iter_mut().filter(|x| !x.is_finite()) {
            *x = mean;
        }
    };
    let have_table = log_k.iter().any(|x| x.is_finite());
    fill(&mut log_k);
    fill(&mut sy);
    let (mean_k, mean_y) = if have_table {
        (
            unit_means(labels, class, &log_k, units),
            unit_means(labels, class, &sy, units),
        )
    } else {
        (vec![f64::NAN; units], vec![f64::NAN; units])
    };
    let (mean_lo, mean_hi) = if have_ranges {
        (
            unit_means(labels, class, &lo, units),
            unit_means(labels, class, &hi, units),
        )
    } else {
        (vec![f64::NAN; units], vec![f64::NAN; units])
    };
    (0..units)
        .map(|u| UnitGeology {
            dominant_class: dominant[u].0,
            dominant_fraction: dominant[u].1,
            log10_conductivity_ms: mean_k[u],
            specific_yield: mean_y[u],
            specific_yield_min: mean_lo[u],
            specific_yield_max: mean_hi[u],
        })
        .collect()
}

/// Text of `unit_geology.csv`.
pub fn unit_geology_csv(rows: &[UnitGeology]) -> String {
    let mut text = String::from(
        "unit,dominant_class,dominant_fraction,log10_conductivity_ms,specific_yield,specific_yield_min,specific_yield_max\n",
    );
    for (u, r) in rows.iter().enumerate() {
        text.push_str(&format!(
            "{u},{},{:.4},{},{},{},{}\n",
            r.dominant_class,
            r.dominant_fraction,
            number(r.log10_conductivity_ms),
            number(r.specific_yield),
            number(r.specific_yield_min),
            number(r.specific_yield_max)
        ));
    }
    text
}

fn number(v: f64) -> String {
    if v.is_finite() {
        format!("{v:.4}")
    } else {
        "nan".to_string()
    }
}

/// The geology of a package, as the views use it.
#[derive(Clone, Debug)]
pub struct Geology {
    pub classes: Vec<ClassInfo>,
    /// Class per display cell, [`NO_CLASS`] outside or without data.
    pub display_class: Vec<u8>,
    pub units: Vec<UnitGeology>,
}

impl Geology {
    /// Loads `geology.json`, `lithology.u8` and `unit_geology.csv` from a package
    /// directory; `Ok(None)` when the package has no geology files.
    pub fn load(dir: &Path, display_cells: usize, units: usize) -> Result<Option<Self>, String> {
        let json = dir.join("geology.json");
        if !json.exists() {
            return Ok(None);
        }
        let read = |name: &str| {
            fs::read(dir.join(name)).map_err(|e| format!("cannot read geology file {name}: {e}"))
        };
        let classes: Vec<ClassInfo> = serde_json::from_slice(&read("geology.json")?)
            .map_err(|e| format!("geology.json: {e}"))?;
        let display_class = read("lithology.u8")?;
        if display_class.len() != display_cells {
            return Err("lithology.u8 does not match the display grid".into());
        }
        let text = String::from_utf8(read("unit_geology.csv")?)
            .map_err(|e| format!("unit_geology.csv: {e}"))?;
        let table = Table::parse(&text, "unit_geology.csv")?;
        if table.len() != units {
            return Err("unit_geology.csv does not match units.csv".into());
        }
        let parse = |row: usize, name: &str| -> Result<f64, String> {
            let text = table.cell(row, table.column(name)?);
            if text == "nan" {
                Ok(f64::NAN)
            } else {
                table.number(row, name)
            }
        };
        // Columns written since 2026-12-20; older packages have none.
        let optional = |row: usize, name: &str| -> Result<f64, String> {
            if table.column(name).is_ok() {
                parse(row, name)
            } else {
                Ok(f64::NAN)
            }
        };
        let units = (0..units)
            .map(|u| {
                Ok(UnitGeology {
                    dominant_class: parse(u, "dominant_class")? as u8,
                    dominant_fraction: parse(u, "dominant_fraction")?,
                    log10_conductivity_ms: parse(u, "log10_conductivity_ms")?,
                    specific_yield: parse(u, "specific_yield")?,
                    specific_yield_min: optional(u, "specific_yield_min")?,
                    specific_yield_max: optional(u, "specific_yield_max")?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Some(Self {
            classes,
            display_class,
            units,
        }))
    }

    /// Class entry by index.
    pub fn class(&self, index: u8) -> Option<&ClassInfo> {
        self.classes.iter().find(|c| c.index == index)
    }

    /// Class entry of the dominant class of a unit (for the generalised map).
    pub fn dominant_class_info(&self, unit: usize) -> Option<&ClassInfo> {
        self.class(self.units.get(unit)?.dominant_class)
    }

    /// Display cells per class, for a legend limited to the classes that occur.
    pub fn present_classes(&self, display_unit: &[u16]) -> BTreeMap<u8, usize> {
        let mut out = BTreeMap::new();
        for (c, u) in self.display_class.iter().zip(display_unit) {
            if *c != NO_CLASS && *u != NO_UNIT {
                *out.entry(*c).or_default() += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn majority_resampling_with_offset_and_ties() {
        // Fine 4 x 6; display cells of 2 x 2 fine cells start one fine column in.
        let mut class = vec![3u8; 24];
        for r in 0..4 {
            for c in 3..6 {
                class[r * 6 + c] = 7;
            }
        }
        class[6 + 1] = 7; // one minority cell inside display cell (0, 0)
        class[2] = NO_CLASS;
        let fine = geometry(4, 6, 1000.0, 2000.0, 25.0);
        let display = geometry(2, 2, 1025.0, 2000.0, 50.0);
        let out = resample_classes(&class, &fine, &display, &[true, true, true, false]).unwrap();
        assert_eq!(out[0], 3, "three against one");
        assert_eq!(out[1], 7);
        assert_eq!(out[2], 3);
        assert_eq!(out[3], NO_CLASS, "outside");
        // Tie of two classes goes to the lower index.
        let class = [5u8, 2, 5, 2];
        let fine = geometry(2, 2, 0.0, 50.0, 25.0);
        let display = geometry(1, 1, 0.0, 50.0, 50.0);
        let out = resample_classes(&class, &fine, &display, &[true]).unwrap();
        assert_eq!(out[0], 2);
        // Misaligned grids are rejected.
        let display = geometry(1, 1, 10.0, 50.0, 50.0);
        assert!(resample_classes(&class, &fine, &display, &[true]).is_err());
    }

    #[test]
    fn dominant_class_per_unit() {
        let labels = [0, 0, 0, 1, 1, usize::MAX, 2];
        let class = [4u8, 4, 9, 9, NO_CLASS, 4, NO_CLASS];
        let d = unit_dominant(&labels, &class, 3);
        assert_eq!(d[0].0, 4);
        assert!((d[0].1 - 2.0 / 3.0).abs() < 1e-12);
        assert_eq!(d[1], (9, 1.0));
        assert_eq!(d[2], (NO_CLASS, 0.0));
    }

    #[test]
    fn class_table_joins_the_region_tables() {
        let header = serde_json::json!({"1": "marble", "0": "paragneiss"});
        let karst = KarstShareTable::parse("class,karst_share\nmarble,1.0\n").unwrap();
        let aquifer = AquiferClassTable::parse(
            "class,log10_conductivity_ms,specific_yield\ndefault,-6,0.03\nmarble,-5,0.02\n",
        )
        .unwrap();
        let t = class_table(&header, Some(&karst), Some(&aquifer)).unwrap();
        assert_eq!(t[0].name, "paragneiss");
        assert_eq!(t[0].karst_share, 0.0);
        assert_eq!(t[0].log10_conductivity_ms, Some(-6.0));
        assert_eq!(t[1].karst_share, 1.0);
        assert_eq!(t[1].specific_yield, Some(0.02));
        let none = class_table(&header, None, None).unwrap();
        assert_eq!(none[1].log10_conductivity_ms, None);
    }

    #[test]
    fn unit_geology_averages_the_aquifer_values() {
        let classes = vec![
            ClassInfo {
                index: 0,
                name: "a".into(),
                karst_share: 0.0,
                log10_conductivity_ms: Some(-4.0),
                specific_yield: Some(0.1),
                specific_yield_range: Some((0.05, 0.2)),
            },
            ClassInfo {
                index: 1,
                name: "b".into(),
                karst_share: 0.0,
                log10_conductivity_ms: Some(-8.0),
                specific_yield: Some(0.02),
                specific_yield_range: Some((0.01, 0.04)),
            },
        ];
        let rows = unit_geology(&[0, 0, 0, 0], &[0, 0, 0, 1], &classes, 1);
        assert_eq!(rows[0].dominant_class, 0);
        assert!((rows[0].log10_conductivity_ms - -5.0).abs() < 1e-12);
        assert!((rows[0].specific_yield - 0.08).abs() < 1e-12);
        assert!((rows[0].specific_yield_min - 0.04).abs() < 1e-12);
        assert!((rows[0].specific_yield_max - 0.16).abs() < 1e-12);
        let csv = unit_geology_csv(&rows);
        assert!(csv.starts_with("unit,dominant_class"));
        assert!(csv.contains(",0.0400,0.1600"));
        let blank = unit_geology(&[0], &[0], &[], 1);
        assert!(blank[0].log10_conductivity_ms.is_nan());
        assert!(blank[0].specific_yield_min.is_nan());
        assert!(unit_geology_csv(&blank).contains(",nan,nan"));
    }

    #[test]
    fn class_colours_are_deterministic_and_by_family() {
        assert_eq!(
            class_color("carbonatic rock", 3),
            class_color("carbonatic rock", 3)
        );
        let (a, b) = (class_color("marble", 0), class_color("paragneiss", 0));
        assert!(a[2] > a[0], "carbonate is blue");
        assert!(b[0] > b[2], "crystalline is red");
    }
}
