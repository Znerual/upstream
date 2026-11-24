//! History of the settlements and industrial sites of the map (`docs/modules/sites.md`, section
//! History): the inputs of the back-cast of the settlement pattern before the first population
//! epoch, the size steps of dated industrial sites and the dating of the wastewater plants.
//!
//! - **Built-up history** ([`BuiltHistory`]): rasters of a land-use reconstruction (for example
//!   HILDA+, 1 km, yearly from 1899) on any metric grid, with the code map of the region that
//!   names the built-up class (`class = built` of `regions/common/landcover_map_<source>.csv`).
//!   [`BuiltHistory::ratios`] gives, per box (a settlement and a margin), the built-up area of
//!   every history year over that of the reference year (the first population epoch), shrunk
//!   towards the ratio of the whole raster where the box holds little built-up area
//!   (`upstream_sim::population::extent_ratio`).
//! - **Plant dating** ([`PlantCurve`]): a national series of the population share connected to
//!   municipal wastewater treatment; plants without a recorded first year are ranked by the
//!   persons they serve (largest first) and the plant of rank `k` of `n` takes the year in which
//!   the national share reached `(k + 0.5) / n` of its last value ([`PlantCurve::date`]). The
//!   ranks count plants, not persons: the share of persons would crowd the hundreds of small
//!   plants into the last few years of the series (in the Austrian list the plants above 2,500
//!   persons carry 98 % of the persons served). The result is an estimate and marked so.
//!
//! Nothing here is region specific: the rasters, the code map and the series are inputs.

use std::{collections::HashMap, path::Path};

use upstream_sim::population;

use crate::package_manifest;

/// Grid of a raster: rows, columns and the affine transform (x0, dx, 0, y0, 0, dy).
#[derive(Clone, Debug)]
struct Grid {
    rows: usize,
    cols: usize,
    tf: [f64; 6],
}

/// One history year: the summed-area table of the built-up share per cell (rows + 1 by
/// cols + 1, built-up area in m2).
struct Layer {
    year: i32,
    grid: Grid,
    integral: Vec<f64>,
    total: f64,
}

impl Layer {
    /// Built-up area (m2) of the cells whose centres lie in the metric box `[x0, x1] x [y0, y1]`.
    fn area_in(&self, b: [f64; 4]) -> f64 {
        let g = &self.grid;
        let col = |x: f64| ((x - g.tf[0]) / g.tf[1] - 0.5).ceil();
        let row = |y: f64| ((y - g.tf[3]) / g.tf[5] - 0.5).ceil();
        let (c0, c1) = {
            let (a, b) = (col(b[0]), col(b[1]));
            (a.min(b), a.max(b))
        };
        let (r0, r1) = {
            let (a, b) = (row(b[2]), row(b[3]));
            (a.min(b), a.max(b))
        };
        // Cells [c0, c1) and [r0, r1) after clipping (centre inside the box).
        let clip = |v: f64, n: usize| v.clamp(0.0, n as f64) as usize;
        let (c0, c1) = (clip(c0, g.cols), clip(c1, g.cols));
        let (r0, r1) = (clip(r0, g.rows), clip(r1, g.rows));
        if c1 <= c0 || r1 <= r0 {
            return 0.0;
        }
        let w = g.cols + 1;
        let at = |r: usize, c: usize| self.integral[r * w + c];
        at(r1, c1) - at(r0, c1) - at(r1, c0) + at(r0, c0)
    }
}

/// Historical built-up extent: one layer per history year.
pub struct BuiltHistory {
    layers: Vec<Layer>,
}

/// Built-up weight of every code of a code map (`code,name,class,weight`): the sum of the
/// weights of its rows with class `built`.
fn built_weights(text: &str) -> Result<HashMap<u16, f64>, String> {
    let mut out: HashMap<u16, f64> = HashMap::new();
    let mut header: Option<Vec<String>> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        let Some(h) = &header else {
            header = Some(fields.iter().map(|s| s.to_string()).collect());
            continue;
        };
        let col = |n: &str| h.iter().position(|x| x == n);
        let (Some(c), Some(k)) = (col("code"), col("class")) else {
            return Err("code map needs the columns code and class".into());
        };
        if fields.get(k) != Some(&"built") {
            continue;
        }
        let code: u16 = fields
            .get(c)
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("code map: bad code in {line:?}"))?;
        let weight = col("weight")
            .and_then(|w| fields.get(w))
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(1.0);
        *out.entry(code).or_default() += weight;
    }
    Ok(out)
}

impl BuiltHistory {
    /// Reads the `history` list of a land-cover manifest (`landcover.json` of the pipeline: entries
    /// `{year, raster, map}`, the raster a prefix of `<raster>.bin` and `<raster>.json` next to the
    /// manifest, u16 codes, the map a code map relative to the working directory or the manifest).
    /// Only the years up to `until` are read (the back-cast needs none after the first epoch).
    pub fn load(manifest: &Path, until: i32) -> Result<Self, String> {
        let text = package_manifest::read_to_string(manifest)
            .map_err(|e| format!("{}: {e}", manifest.display()))?;
        let v: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", manifest.display()))?;
        let dir = manifest.parent().unwrap_or(Path::new("."));
        let mut layers = Vec::new();
        for entry in v["history"].as_array().into_iter().flatten() {
            let year = entry["year"].as_i64().ok_or("history entry needs a year")? as i32;
            if year > until {
                continue;
            }
            let raster = entry["raster"]
                .as_str()
                .ok_or("history entry needs a raster")?;
            let map = entry["map"].as_str().ok_or("history entry needs a map")?;
            let map_path = [Path::new(map).to_path_buf(), dir.join(map)]
                .into_iter()
                .find(|p| p.exists())
                .ok_or_else(|| format!("history: code map {map} not found"))?;
            let weights = built_weights(
                &package_manifest::read_to_string(&map_path).map_err(|e| format!("{map}: {e}"))?,
            )?;
            let header: serde_json::Value = serde_json::from_str(
                &package_manifest::read_to_string(dir.join(format!("{raster}.json")))
                    .map_err(|e| format!("{raster}.json: {e}"))?,
            )
            .map_err(|e| format!("{raster}.json: {e}"))?;
            let tf: Vec<f64> = header["transform"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
                .unwrap_or_default();
            let (Some(rows), Some(cols), Ok(tf)) = (
                header["rows"].as_u64(),
                header["cols"].as_u64(),
                <[f64; 6]>::try_from(tf),
            ) else {
                return Err(format!("{raster}.json: rows, cols and transform needed"));
            };
            let nodata = header["nodata"].as_u64().map(|n| n as u16);
            let bytes = package_manifest::read(dir.join(format!("{raster}.bin")))
                .map_err(|e| format!("{raster}.bin: {e}"))?;
            let (rows, cols) = (rows as usize, cols as usize);
            if bytes.len() != rows * cols * 2 {
                return Err(format!("{raster}.bin does not match its header"));
            }
            let cell_area = (tf[1] * tf[5]).abs();
            let w = cols + 1;
            let mut integral = vec![0.0; (rows + 1) * w];
            for r in 0..rows {
                let mut run = 0.0;
                for c in 0..cols {
                    let k = (r * cols + c) * 2;
                    let code = u16::from_le_bytes([bytes[k], bytes[k + 1]]);
                    if Some(code) != nodata {
                        run += weights.get(&code).copied().unwrap_or(0.0) * cell_area;
                    }
                    integral[(r + 1) * w + c + 1] = integral[r * w + c + 1] + run;
                }
            }
            let total = integral[rows * w + cols];
            layers.push(Layer {
                year,
                grid: Grid { rows, cols, tf },
                integral,
                total,
            });
        }
        layers.sort_by_key(|l| l.year);
        Ok(Self { layers })
    }

    /// History years.
    pub fn years(&self) -> Vec<i32> {
        self.layers.iter().map(|l| l.year).collect()
    }

    /// Extent ratios per box (metric `[x0, x1, y0, y1]`) for every history year before
    /// `reference` (the first population epoch), and the regional ratio: `(years, regional,
    /// per box)`, each ratio the built-up area of the year over that of the reference layer (the
    /// last layer not after `reference`), shrunk to the regional ratio with the pseudo-area
    /// `prior_m2` and clamped to `[min, 1]` (`population::extent_ratio`). Empty when no layer lies
    /// at or before `reference`.
    #[allow(clippy::type_complexity)]
    pub fn ratios(
        &self,
        boxes: &[[f64; 4]],
        reference: i32,
        prior_m2: f64,
        min: f64,
    ) -> (Vec<i32>, Vec<f64>, Vec<Vec<f64>>) {
        let Some(r) = self.layers.iter().rposition(|l| l.year <= reference) else {
            return (Vec::new(), Vec::new(), vec![Vec::new(); boxes.len()]);
        };
        let reference_layer = &self.layers[r];
        let ref_area: Vec<f64> = boxes.iter().map(|b| reference_layer.area_in(*b)).collect();
        let mut years = Vec::new();
        let mut regional = Vec::new();
        let mut per_box = vec![Vec::new(); boxes.len()];
        for layer in &self.layers[..r] {
            let prior = if reference_layer.total > 0.0 {
                (layer.total / reference_layer.total).min(1.0)
            } else {
                1.0
            };
            years.push(layer.year);
            regional.push(prior.max(min));
            for (i, b) in boxes.iter().enumerate() {
                per_box[i].push(population::extent_ratio(
                    layer.area_in(*b),
                    ref_area[i],
                    prior,
                    prior_m2,
                    min,
                ));
            }
        }
        (years, regional, per_box)
    }
}

/// Ratio at time `t` from the history `(years, ratios)` with ratio 1 at the reference time
/// `reference`: linear between the points, the first ratio before them, 1 from `reference` on.
pub fn ratio_at(years: &[i32], ratios: &[f64], reference: f64, t: f64) -> f64 {
    if t >= reference || years.is_empty() {
        return 1.0;
    }
    let mut pts: Vec<(f64, f64)> = years
        .iter()
        .zip(ratios)
        .map(|(&y, &r)| (f64::from(y), r))
        .filter(|p| p.0 < reference)
        .collect();
    pts.push((reference, 1.0));
    population::interpolate(&pts, t).unwrap_or(1.0)
}

/// Size classes of a site over time from `year:size` pairs separated by `;` (as written in the
/// region tables, "1950:2;1975:3"): sorted by year; malformed pairs are an error.
pub fn parse_sizes(text: &str) -> Result<Vec<(i32, u8)>, String> {
    let mut out = Vec::new();
    for part in text.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let (y, s) = part
            .split_once(':')
            .ok_or_else(|| format!("size steps: {part:?} is not year:size"))?;
        let year: i32 = y
            .trim()
            .parse()
            .map_err(|_| format!("size steps: bad year in {part:?}"))?;
        let size: u8 = s
            .trim()
            .parse()
            .map_err(|_| format!("size steps: bad size in {part:?}"))?;
        out.push((year, size.clamp(1, 3)));
    }
    out.sort_by_key(|p| p.0);
    Ok(out)
}

/// Writes size steps back in the form of [`parse_sizes`].
pub fn format_sizes(steps: &[(i32, u8)]) -> String {
    steps
        .iter()
        .map(|(y, s)| format!("{y}:{s}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// National series of the share of the population connected to municipal wastewater treatment
/// (`[plants] treatment_share` of the region's history table: entries `{year, value}`).
#[derive(Clone, Debug, Default)]
pub struct PlantCurve {
    pub points: Vec<(f64, f64)>,
    /// A plant of the register belongs to a dated plant of the region table within this
    /// distance, m.
    pub match_m: f64,
}

impl PlantCurve {
    pub fn parse(text: &str) -> Result<Self, String> {
        let t: toml::Table = text.parse().map_err(|e| format!("site history: {e}"))?;
        let plants = t
            .get("plants")
            .and_then(|v| v.as_table())
            .ok_or("site history: [plants] missing")?;
        let num = |v: &toml::Value| v.as_float().or_else(|| v.as_integer().map(|i| i as f64));
        let mut points: Vec<(f64, f64)> = plants
            .get("treatment_share")
            .and_then(|v| v.as_array())
            .ok_or("site history: plants.treatment_share missing")?
            .iter()
            .map(|e| {
                let year = e.get("year").and_then(num);
                let value = e.get("value").and_then(num);
                year.zip(value)
                    .ok_or_else(|| "site history: treatment_share needs year and value".to_string())
            })
            .collect::<Result<_, _>>()?;
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        if points.is_empty() {
            return Err("site history: plants.treatment_share is empty".into());
        }
        Ok(Self {
            points,
            match_m: plants.get("match_m").and_then(num).unwrap_or(3000.0),
        })
    }

    /// First year in which the share reaches `share` times the last value of the series (linear
    /// between the points; the first year if the first value already reaches it).
    pub fn year_for(&self, share: f64) -> i32 {
        let last = self.points.last().map_or(1.0, |p| p.1);
        let want = share.clamp(0.0, 1.0) * last;
        let first = self.points[0];
        if want <= first.1 {
            return first.0.round() as i32;
        }
        for w in self.points.windows(2) {
            let (a, b) = (w[0], w[1]);
            if want <= b.1 && b.1 > a.1 {
                return (a.0 + (b.0 - a.0) * (want - a.1) / (b.1 - a.1)).round() as i32;
            }
        }
        self.points.last().map_or(0, |p| p.0.round() as i32)
    }

    /// First years of plants serving `persons`: a recorded year (`known`) is kept; the others are
    /// ranked by persons served (descending, ties by index) and the plant of rank `k` of `n` takes
    /// [`Self::year_for`] of `(k + 0.5) / n` (all plants, recorded ones included, hold a rank).
    /// Returns `(year, estimated)`.
    pub fn date(&self, persons: &[f64], known: &[Option<i32>]) -> Vec<(i32, bool)> {
        let n = persons.len().max(1) as f64;
        let mut order: Vec<usize> = (0..persons.len()).collect();
        order.sort_by(|&a, &b| persons[b].total_cmp(&persons[a]).then(a.cmp(&b)));
        let mut out = vec![(0, false); persons.len()];
        for (rank, i) in order.into_iter().enumerate() {
            out[i] = match known.get(i).copied().flatten() {
                Some(y) => (y, false),
                None => (self.year_for((rank as f64 + 0.5) / n), true),
            };
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("upstream-history-{name}-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A 10 x 10 grid of 100 m cells with `built` cells of code 11 in the top-left corner.
    fn write_layer(dir: &Path, year: i32, built: usize) {
        let mut codes = [22u16; 100];
        for r in 0..built {
            for c in 0..built {
                codes[r * 10 + c] = 11;
            }
        }
        let bytes: Vec<u8> = codes.iter().flat_map(|c| c.to_le_bytes()).collect();
        fs::write(dir.join(format!("h-{year}.bin")), bytes).unwrap();
        fs::write(
            dir.join(format!("h-{year}.json")),
            r#"{"rows": 10, "cols": 10, "transform": [0.0, 100.0, 0.0, 1000.0, 0.0, -100.0], "nodata": 65535}"#,
        )
        .unwrap();
    }

    #[test]
    fn built_up_ratios_per_box_and_region() {
        let dir = tmp("ratios");
        fs::write(
            dir.join("map.csv"),
            "# test\ncode,name,class,weight\n11,Urban,built,1\n22,Crop,crop,1\n",
        )
        .unwrap();
        write_layer(&dir, 1950, 2);
        write_layer(&dir, 1975, 4);
        fs::write(
            dir.join("history.json"),
            r#"{"history": [{"year": 1975, "raster": "h-1975", "map": "map.csv"}, {"year": 1950, "raster": "h-1950", "map": "map.csv"}]}"#,
        )
        .unwrap();
        let h = BuiltHistory::load(&dir.join("history.json"), 1975).unwrap();
        assert!(
            BuiltHistory::load(&dir.join("history.json"), 1960)
                .unwrap()
                .years()
                == [1950]
        );
        assert_eq!(h.years(), vec![1950, 1975]);
        // The whole corner (4 x 4 cells) and an empty box far away.
        let corner = [0.0, 400.0, 600.0, 1000.0];
        let empty = [700.0, 1000.0, 0.0, 300.0];
        assert!((h.layers[1].area_in(corner) - 16.0 * 1e4).abs() < 1e-6);
        let (years, regional, per_box) = h.ratios(&[corner, empty], 1975, 0.0, 0.05);
        assert_eq!(years, vec![1950]);
        assert!((regional[0] - 0.25).abs() < 1e-12, "4 of 16 cells");
        assert!((per_box[0][0] - 0.25).abs() < 1e-12);
        // No built-up area in the box: the regional ratio.
        assert!((per_box[1][0] - 0.25).abs() < 1e-12);
        // Reference before every layer: no history.
        assert!(h.ratios(&[corner], 1900, 0.0, 0.05).0.is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn ratio_reaches_one_at_the_reference() {
        let (y, r) = (vec![1950, 1960], vec![0.3, 0.5]);
        assert_eq!(ratio_at(&y, &r, 1975.0, 1940.0), 0.3);
        assert!((ratio_at(&y, &r, 1975.0, 1955.0) - 0.4).abs() < 1e-12);
        assert!((ratio_at(&y, &r, 1975.0, 1967.5) - 0.75).abs() < 1e-12);
        assert_eq!(ratio_at(&y, &r, 1975.0, 1980.0), 1.0);
        assert_eq!(ratio_at(&[], &[], 1975.0, 1950.0), 1.0);
    }

    #[test]
    fn size_steps_round_trip() {
        let s = parse_sizes("1975:3; 1950:2;2000:1").unwrap();
        assert_eq!(s, vec![(1950, 2), (1975, 3), (2000, 1)]);
        assert_eq!(format_sizes(&s), "1950:2;1975:3;2000:1");
        assert!(parse_sizes("").unwrap().is_empty());
        assert!(parse_sizes("1950-2").is_err());
    }

    #[test]
    fn plants_are_dated_largest_first_along_the_national_share() {
        let curve = PlantCurve {
            points: vec![(1960.0, 0.0), (1980.0, 0.5), (2000.0, 1.0)],
            match_m: 1000.0,
        };
        assert_eq!(curve.year_for(0.0), 1960);
        assert_eq!(curve.year_for(0.5), 1980);
        assert_eq!(curve.year_for(1.0), 2000);
        // Persons 500, 300, 200: ranks 0, 1, 2 of 3 give the shares 1/6, 1/2, 5/6: 1967, 1980,
        // 1993.
        let d = curve.date(&[200.0, 500.0, 300.0], &[None, None, None]);
        assert_eq!(d, vec![(1993, true), (1967, true), (1980, true)]);
        // A recorded year is kept and the plant still holds its rank.
        let d = curve.date(&[200.0, 500.0, 300.0], &[None, Some(1984), None]);
        assert_eq!(d[1], (1984, false));
        assert_eq!(d[2], (1980, true));
    }

    #[test]
    fn plant_curve_parses_the_region_table() {
        let c = PlantCurve::parse(
            "[plants]\nmatch_m = 2500\n[[plants.treatment_share]]\nyear = 1990\nvalue = 0.7\n\
             [[plants.treatment_share]]\nyear = 1970\nvalue = 0.2\n",
        )
        .unwrap();
        assert_eq!(c.points, vec![(1970.0, 0.2), (1990.0, 0.7)]);
        assert_eq!(c.match_m, 2500.0);
        assert!(PlantCurve::parse("[plants]\n").is_err());
    }
}
