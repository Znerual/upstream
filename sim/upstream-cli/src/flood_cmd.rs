//! Flood maps per unit: the table that the game's flood damage reads (`flood/exposure.csv` of a
//! package, `upstream_game::flood_maps`, `docs/modules/flood-maps.md`).
//!
//! `upstream-cli flood exposure --grid PREFIX --units DIR --hazard DIR --landuse PREFIX
//!  --classes CSV --curves TOML --population FILE --out CSV`
//!
//! - `--grid`: the terrain grid header `<PREFIX>.json` (rows, cols, GDAL transform) that the unit
//!   labels, the land-use raster and the population raster share.
//! - `--units`: unit folder with `labels.bin` (u32 per grid cell, `u32::MAX` outside) and
//!   `units.csv` (one row per unit).
//! - `--hazard`: folder with `hazard.json` (`{"maps": [{"years": T, "file": "x.bin", "rows",
//!   "cols", "transform"}], "source": ...}`) and the water-depth rasters (f32, m; NaN or <= 0 dry),
//!   cut from the hazard maps at their own resolution (`pipeline/flood_hazard_maps.py`).
//! - `--landuse`: land-use code raster `<PREFIX>.bin` (u16, 65535 no data) on the grid.
//! - `--classes`: CSV `code,<class>,...`: the weight of each damage class on a land-use code
//!   (shares of the class's land; a code without a row has no assets).
//! - `--curves`: TOML `[[curve]] class, depth_m = [...], factor = [...]`: the depth-damage function of
//!   every class (factor 0..1, increasing depths; linear between points, the last factor
//!   beyond the last depth, 0 at no water).
//! - `--population`: people per grid cell (f32, NaN no data).
//!
//! Overlay: every cell of the finer of the two grids is one sample. When the terrain grid is
//! the finer one (25 m catchment grids against the 100 m hazard maps) each terrain cell takes
//! the water depth of the hazard cell under its centre; when the hazard grid is finer (the 200 m
//! country grid) each hazard cell takes the unit, land use and population density of the
//! terrain cell under its centre. A sample of area `a` and depth `h` adds `a` to the flooded area
//! of its unit, `a h` to its water volume, its people, and `a w_c f_c(h)` to the
//! damage-equivalent area of every class `c` with weight `w_c` of its land-use code.
//!
//! Output, one row per unit and map where the unit floods: `unit,return_years,area_km2,depth_m,
//! people_share,damage_m2_<class>...` (`depth_m` the mean over the flooded area, `people_share`
//! the people on it over the people of the unit).
//!
//! `upstream-cli flood protection --grid PREFIX --units DIR --exposure CSV --population FILE
//!  --standard FILE --points CSV --out CSV`: the protection standard of every unit on the flood
//! maps (the units with rows in `--exposure`). `--standard` holds a standard (return period, years;
//! NaN none) per grid cell, `--points` the dated standards of single places (`x,y,from_year,years,
//! source` in the grid CRS); both from `pipeline/flood_protection_maps.py`. A unit takes the
//! standard that holds most of its people (most of its cells without people; the lower one on a
//! tie) from year 0; a dated place adds a row from its year to the unit under it. Output
//! `unit,from_year,years,source`, read by `upstream_game::flood_maps::FloodMaps::protection`.

use std::collections::BTreeMap;
use std::fs;

use crate::Options;

/// GDAL transform and size of a raster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub rows: usize,
    pub cols: usize,
    /// Upper-left x, cell width, 0, upper-left y, 0, negative cell height.
    pub transform: [f64; 6],
}

impl Grid {
    fn from_json(v: &serde_json::Value, what: &str) -> Result<Grid, String> {
        let n = |k: &str| {
            v[k].as_u64()
                .map(|x| x as usize)
                .ok_or(format!("{what}: needs {k}"))
        };
        let t: Vec<f64> = v["transform"]
            .as_array()
            .ok_or(format!("{what}: needs transform"))?
            .iter()
            .filter_map(serde_json::Value::as_f64)
            .collect();
        let transform: [f64; 6] = t
            .try_into()
            .map_err(|_| format!("{what}: transform needs 6 numbers"))?;
        if transform[2] != 0.0 || transform[4] != 0.0 || transform[1] <= 0.0 || transform[5] >= 0.0
        {
            return Err(format!("{what}: only north-up grids"));
        }
        Ok(Grid {
            rows: n("rows")?,
            cols: n("cols")?,
            transform,
        })
    }

    fn cell(&self) -> f64 {
        self.transform[1]
    }

    fn cell_area_m2(&self) -> f64 {
        self.transform[1] * -self.transform[5]
    }

    /// Centre of a cell.
    fn centre(&self, r: usize, c: usize) -> (f64, f64) {
        (
            self.transform[0] + (c as f64 + 0.5) * self.transform[1],
            self.transform[3] + (r as f64 + 0.5) * self.transform[5],
        )
    }

    /// Index of the cell holding a point.
    fn index(&self, x: f64, y: f64) -> Option<usize> {
        let c = ((x - self.transform[0]) / self.transform[1]).floor();
        let r = ((y - self.transform[3]) / self.transform[5]).floor();
        (c >= 0.0 && r >= 0.0 && (c as usize) < self.cols && (r as usize) < self.rows)
            .then(|| r as usize * self.cols + c as usize)
    }
}

/// Depth-damage function of one class.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub class: String,
    pub points: Vec<[f64; 2]>,
}

impl Curve {
    /// Damage factor (0..1) at a water depth in m.
    pub fn factor(&self, depth_m: f64) -> f64 {
        if depth_m.is_nan() || depth_m <= 0.0 || self.points.is_empty() {
            return 0.0;
        }
        let mut prev = [0.0, 0.0];
        for p in &self.points {
            if depth_m <= p[0] {
                let t = if p[0] > prev[0] {
                    (depth_m - prev[0]) / (p[0] - prev[0])
                } else {
                    1.0
                };
                return (prev[1] + t * (p[1] - prev[1])).clamp(0.0, 1.0);
            }
            prev = *p;
        }
        prev[1].clamp(0.0, 1.0)
    }
}

/// Parses `[[curve]]` tables.
pub fn parse_curves(text: &str) -> Result<Vec<Curve>, String> {
    let v: toml::Table = toml::from_str(text).map_err(|e| format!("curves: {e}"))?;
    let list = v
        .get("curve")
        .and_then(toml::Value::as_array)
        .ok_or("curves: needs [[curve]] tables")?;
    list.iter()
        .map(|c| {
            let class = c
                .get("class")
                .and_then(toml::Value::as_str)
                .ok_or("curve: needs class")?
                .to_string();
            let nums = |k: &str| -> Result<Vec<f64>, String> {
                c.get(k)
                    .and_then(toml::Value::as_array)
                    .ok_or(format!("curve {class}: needs {k}"))?
                    .iter()
                    .map(|x| {
                        x.as_float()
                            .or_else(|| x.as_integer().map(|i| i as f64))
                            .ok_or(format!("curve {class}: {k} must be numbers"))
                    })
                    .collect()
            };
            let (d, f) = (nums("depth_m")?, nums("factor")?);
            if d.len() != f.len()
                || d.is_empty()
                || d.windows(2).any(|w| w[1] <= w[0])
                || f.iter().any(|x| !(0.0..=1.0).contains(x))
            {
                return Err(format!(
                    "curve {class}: increasing depths and factors 0..1 of the same length"
                ));
            }
            Ok(Curve {
                class,
                points: d.into_iter().zip(f).map(|(a, b)| [a, b]).collect(),
            })
        })
        .collect()
}

/// Class weights of the land-use codes: the class names and, per code, the weight of each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClassMap {
    pub classes: Vec<String>,
    pub weights: std::collections::BTreeMap<u16, Vec<f64>>,
}

/// Parses the CSV `code,<class>,...` (lines with `#` are comments).
pub fn parse_classes(text: &str) -> Result<ClassMap, String> {
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let header: Vec<&str> = lines.next().ok_or("classes: empty")?.split(',').collect();
    if header.first() != Some(&"code") || header.len() < 2 {
        return Err("classes: header code,<class>,...".into());
    }
    let mut map = ClassMap {
        classes: header[1..].iter().map(|s| s.trim().to_string()).collect(),
        ..ClassMap::default()
    };
    for line in lines {
        let v: Vec<&str> = line.split(',').collect();
        if v.len() != header.len() {
            return Err(format!("classes: row {line:?} has {} values", v.len()));
        }
        let code: u16 = v[0]
            .trim()
            .parse()
            .map_err(|_| format!("classes: code {:?}", v[0]))?;
        let w = v[1..]
            .iter()
            .map(|x| x.trim().parse::<f64>().map_err(|e| format!("classes: {e}")))
            .collect::<Result<Vec<_>, _>>()?;
        if w.iter().any(|x| !(0.0..=1.0).contains(x)) || w.iter().sum::<f64>() > 1.0 + 1e-9 {
            return Err(format!(
                "classes: weights of code {code} must be 0..1 and sum to at most 1"
            ));
        }
        map.weights.insert(code, w);
    }
    Ok(map)
}

/// The layers on the terrain grid.
pub struct Layers<'a> {
    pub grid: Grid,
    pub labels: &'a [usize],
    pub landuse: &'a [u16],
    pub population: &'a [f32],
    pub units: usize,
}

/// Tally of one unit and map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub area_m2: f64,
    pub volume_m3: f64,
    pub people: f64,
    pub damage_m2: Vec<f64>,
}

/// Overlays one hazard map on the layers (see the module text): per unit the flooded area,
/// water volume, people and damage-equivalent areas per class of `classes`.
pub fn overlay(
    layers: &Layers,
    hazard: &Grid,
    depth: &[f32],
    classes: &ClassMap,
    curves: &[Curve],
) -> Result<Vec<Tally>, String> {
    let curve: Vec<&Curve> = classes
        .classes
        .iter()
        .map(|c| {
            curves
                .iter()
                .find(|k| &k.class == c)
                .ok_or(format!("no depth-damage curve for class {c}"))
        })
        .collect::<Result<_, _>>()?;
    let mut out = vec![
        Tally {
            damage_m2: vec![0.0; classes.classes.len()],
            ..Tally::default()
        };
        layers.units
    ];
    let g = &layers.grid;
    let mut add = |cell: usize, area: f64, people_fraction: f64, h: f64| {
        let u = layers.labels[cell];
        if u >= layers.units {
            return;
        }
        let t = &mut out[u];
        t.area_m2 += area;
        t.volume_m3 += area * h;
        let p = f64::from(layers.population[cell]);
        if p.is_finite() && p > 0.0 {
            t.people += p * people_fraction;
        }
        if let Some(w) = classes.weights.get(&layers.landuse[cell]) {
            for ((d, w), k) in t.damage_m2.iter_mut().zip(w).zip(&curve) {
                *d += area * w * k.factor(h);
            }
        }
    };
    let wet = |v: f32| v.is_finite() && v > 0.0;
    if g.cell() <= hazard.cell() {
        for r in 0..g.rows {
            for c in 0..g.cols {
                let (x, y) = g.centre(r, c);
                if let Some(i) = hazard.index(x, y)
                    && wet(depth[i])
                {
                    add(r * g.cols + c, g.cell_area_m2(), 1.0, f64::from(depth[i]));
                }
            }
        }
    } else {
        let share = hazard.cell_area_m2() / g.cell_area_m2();
        for r in 0..hazard.rows {
            for c in 0..hazard.cols {
                let i = r * hazard.cols + c;
                if !wet(depth[i]) {
                    continue;
                }
                let (x, y) = hazard.centre(r, c);
                if let Some(cell) = g.index(x, y) {
                    add(cell, hazard.cell_area_m2(), share, f64::from(depth[i]));
                }
            }
        }
    }
    Ok(out)
}

/// People of every unit on the grid.
pub fn unit_people(layers: &Layers) -> Vec<f64> {
    let mut p = vec![0.0; layers.units];
    for (cell, &u) in layers.labels.iter().enumerate() {
        let v = f64::from(layers.population[cell]);
        if u < layers.units && v.is_finite() && v > 0.0 {
            p[u] += v;
        }
    }
    p
}

/// Rows of the output table for one map.
pub fn rows(years: f64, tallies: &[Tally], people: &[f64]) -> Vec<String> {
    tallies
        .iter()
        .enumerate()
        .filter(|(_, t)| t.area_m2 > 0.0)
        .map(|(u, t)| {
            let share = if people[u] > 0.0 {
                (t.people / people[u]).min(1.0)
            } else {
                0.0
            };
            let mut row = format!(
                "{u},{years},{:.6},{:.3},{:.6}",
                t.area_m2 / 1e6,
                t.volume_m3 / t.area_m2,
                share
            );
            for d in &t.damage_m2 {
                row.push_str(&format!(",{d:.0}"));
            }
            row
        })
        .collect()
}

/// The standard of every unit (see the module text): the value of `standard` that holds most of
/// the unit's people, most of its cells without people; `None` without any value.
pub fn unit_standards(
    labels: &[usize],
    population: &[f32],
    standard: &[f32],
    units: usize,
) -> Vec<Option<f64>> {
    // Per unit: standard (as bits of a positive f32, ordered like the value) -> (people, cells).
    let mut weight: Vec<BTreeMap<u32, (f64, f64)>> = vec![BTreeMap::new(); units];
    for ((&u, &p), &v) in labels.iter().zip(population).zip(standard) {
        if u >= units || !v.is_finite() || v <= 0.0 {
            continue;
        }
        let e = weight[u].entry(v.to_bits()).or_insert((0.0, 0.0));
        if p.is_finite() && p > 0.0 {
            e.0 += f64::from(p);
        }
        e.1 += 1.0;
    }
    weight
        .iter()
        .map(|w| {
            let people = w.values().any(|(p, _)| *p > 0.0);
            // Ascending values: a later one replaces the best only with strictly more weight.
            let mut best: Option<(u32, f64)> = None;
            for (&bits, &(p, n)) in w {
                let x = if people { p } else { n };
                if best.is_none_or(|(_, b)| x > b) {
                    best = Some((bits, x));
                }
            }
            best.map(|(bits, _)| f64::from(f32::from_bits(bits)))
        })
        .collect()
}

/// A dated standard of a place: from `from_year` on, the unit under (`x`, `y`) is protected to
/// `years`.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub from_year: i32,
    pub years: f64,
    pub source: String,
}

pub fn parse_places(text: &str) -> Result<Vec<Place>, String> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.splitn(5, ',').collect();
        let [x, y, from, years, source] = f[..] else {
            return Err(format!("points row {}: x,y,from_year,years,source", i + 1));
        };
        let num = |v: &str| {
            v.trim()
                .parse::<f64>()
                .map_err(|e| format!("points row {}: {e}", i + 1))
        };
        let place = Place {
            x: num(x)?,
            y: num(y)?,
            from_year: from
                .trim()
                .parse()
                .map_err(|e| format!("points row {}: {e}", i + 1))?,
            years: num(years)?,
            source: source.trim().to_string(),
        };
        if place.years < 1.0 {
            return Err(format!("points row {}: years below 1", i + 1));
        }
        out.push(place);
    }
    Ok(out)
}

/// Rows `unit,from_year,years,source` of the units in `mapped`: the standard of the unit from year
/// 0 and the dated places from their years (places outside the mapped units are left out).
pub fn protection_rows(
    grid: &Grid,
    labels: &[usize],
    mapped: &[bool],
    standards: &[Option<f64>],
    places: &[Place],
    source: &str,
) -> Vec<String> {
    let mut rows: BTreeMap<(usize, i32), String> = BTreeMap::new();
    for (u, s) in standards.iter().enumerate() {
        if let (true, Some(v)) = (mapped.get(u).copied().unwrap_or(false), s) {
            rows.insert((u, 0), format!("{u},0,{v},{source}"));
        }
    }
    for p in places {
        let Some(cell) = grid.index(p.x, p.y) else {
            continue;
        };
        let u = labels[cell];
        if mapped.get(u).copied().unwrap_or(false) {
            rows.insert(
                (u, p.from_year),
                format!("{u},{},{},{}", p.from_year, p.years, p.source),
            );
        }
    }
    rows.into_values().collect()
}

fn protection(o: &Options) -> Result<(), String> {
    let grid = Grid::from_json(
        &json(&format!("{}.json", need(o, "grid")?))?,
        "terrain grid",
    )?;
    let units_dir = need(o, "units")?;
    let labels = crate::landcover_cmd::read_labels(&units_dir)?;
    let units = fs::read_to_string(format!("{units_dir}/units.csv"))
        .map_err(|e| format!("{units_dir}/units.csv: {e}"))?
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .count();
    let population = crate::read_f32(&need(o, "population")?)?;
    let standard = crate::read_f32(&need(o, "standard")?)?;
    let cells = grid.rows * grid.cols;
    for (what, n) in [
        ("labels", labels.len()),
        ("population", population.len()),
        ("standard", standard.len()),
    ] {
        if n != cells {
            return Err(format!("{what}: {n} cells, the grid {cells}"));
        }
    }
    let exposure = need(o, "exposure")?;
    let mut mapped = vec![false; units];
    for line in fs::read_to_string(&exposure)
        .map_err(|e| format!("{exposure}: {e}"))?
        .lines()
        .skip(1)
    {
        if let Some(u) = line.split(',').next().and_then(|v| v.parse::<usize>().ok())
            && u < units
        {
            mapped[u] = true;
        }
    }
    let places_file = need(o, "points")?;
    let places = parse_places(
        &fs::read_to_string(&places_file).map_err(|e| format!("{places_file}: {e}"))?,
    )?;
    let standards = unit_standards(&labels, &population, &standard, units);
    let source =
        o.0.get("source")
            .cloned()
            .unwrap_or_else(|| "standard".into());
    let rows = protection_rows(&grid, &labels, &mapped, &standards, &places, &source);
    let out = need(o, "out")?;
    let mut text = String::from("unit,from_year,years,source\n");
    for r in &rows {
        text.push_str(r);
        text.push('\n');
    }
    fs::write(&out, text).map_err(|e| format!("{out}: {e}"))?;
    let missing = mapped
        .iter()
        .zip(&standards)
        .filter(|(m, s)| **m && s.is_none())
        .count();
    println!(
        "wrote {out}: {} rows ({} mapped units, {missing} without a standard)",
        rows.len(),
        mapped.iter().filter(|m| **m).count()
    );
    Ok(())
}

fn json(path: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str(&fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)
        .map_err(|e| format!("{path}: {e}"))
}

fn need(o: &Options, k: &str) -> Result<String, String> {
    o.0.get(k)
        .cloned()
        .ok_or(format!("flood exposure: needs --{k}"))
}

/// `upstream-cli flood exposure ...`.
pub fn run(args: &[String]) -> Result<(), String> {
    let [verb, rest @ ..] = args else {
        return Err("usage: flood exposure|protection --grid PREFIX --units DIR --hazard DIR --landuse PREFIX --classes CSV --curves TOML --population FILE --out CSV".into());
    };
    let o = Options::parse(rest)?;
    match verb.as_str() {
        "exposure" => {}
        "protection" => return protection(&o),
        _ => return Err(format!("unknown flood command {verb:?}")),
    }
    let grid = Grid::from_json(
        &json(&format!("{}.json", need(&o, "grid")?))?,
        "terrain grid",
    )?;
    let units_dir = need(&o, "units")?;
    let units = fs::read_to_string(format!("{units_dir}/units.csv"))
        .map_err(|e| format!("{units_dir}/units.csv: {e}"))?
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .count();
    let labels = crate::landcover_cmd::read_labels(&units_dir)?;
    let landuse_prefix = need(&o, "landuse")?;
    let landuse = crate::landcover_cmd::read_codes(&format!("{landuse_prefix}.bin"))?;
    let population = crate::read_f32(&need(&o, "population")?)?;
    let cells = grid.rows * grid.cols;
    for (what, n) in [
        ("labels", labels.len()),
        ("land use", landuse.len()),
        ("population", population.len()),
    ] {
        if n != cells {
            return Err(format!("{what}: {n} cells, the grid {cells}"));
        }
    }
    let classes = parse_classes(
        &fs::read_to_string(need(&o, "classes")?).map_err(|e| format!("classes: {e}"))?,
    )?;
    let curves = parse_curves(
        &fs::read_to_string(need(&o, "curves")?).map_err(|e| format!("curves: {e}"))?,
    )?;
    let layers = Layers {
        grid,
        labels: &labels,
        landuse: &landuse,
        population: &population,
        units,
    };
    let people = unit_people(&layers);
    let hazard_dir = need(&o, "hazard")?;
    let manifest = json(&format!("{hazard_dir}/hazard.json"))?;
    let maps = manifest["maps"]
        .as_array()
        .ok_or("hazard.json: needs maps")?;
    let mut lines = vec![format!(
        "unit,return_years,area_km2,depth_m,people_share{}",
        classes
            .classes
            .iter()
            .map(|c| format!(",damage_m2_{c}"))
            .collect::<String>()
    )];
    for m in maps {
        let years = m["years"].as_f64().ok_or("hazard.json: map needs years")?;
        let hazard = Grid::from_json(m, "hazard map")?;
        let file = m["file"].as_str().ok_or("hazard.json: map needs file")?;
        let depth = crate::read_f32(&format!("{hazard_dir}/{file}"))?;
        if depth.len() != hazard.rows * hazard.cols {
            return Err(format!(
                "{file}: {} cells, header {}",
                depth.len(),
                hazard.rows * hazard.cols
            ));
        }
        let tallies = overlay(&layers, &hazard, &depth, &classes, &curves)?;
        let area: f64 = tallies.iter().map(|t| t.area_m2).sum::<f64>() / 1e6;
        let flooded: f64 = tallies.iter().map(|t| t.people).sum();
        println!(
            "{years:>5} years: {area:.1} km2 flooded, {flooded:.0} people on it ({} units)",
            tallies.iter().filter(|t| t.area_m2 > 0.0).count()
        );
        lines.extend(rows(years, &tallies, &people));
    }
    let out = need(&o, "out")?;
    if let Some(dir) = std::path::Path::new(&out).parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(&out, lines.join("\n") + "\n").map_err(|e| format!("{out}: {e}"))?;
    println!("wrote {out}: {} rows", lines.len() - 1);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curves() -> Vec<Curve> {
        parse_curves(
            "[[curve]]\nclass = \"res\"\ndepth_m = [0.5, 1.0, 6.0]\nfactor = [0.25, 0.4, 1.0]\n\
             [[curve]]\nclass = \"agr\"\ndepth_m = [1.0]\nfactor = [0.5]\n",
        )
        .unwrap()
    }

    #[test]
    fn depth_damage_curves_interpolate_from_zero_and_hold_the_last_factor() {
        let c = &curves()[0];
        assert_eq!(c.factor(0.0), 0.0);
        assert_eq!(c.factor(-1.0), 0.0);
        assert!((c.factor(0.25) - 0.125).abs() < 1e-12);
        assert!((c.factor(0.75) - 0.325).abs() < 1e-12);
        assert_eq!(c.factor(10.0), 1.0);
        assert!(
            parse_curves("[[curve]]\nclass = \"x\"\ndepth_m = [1, 0.5]\nfactor = [0.1, 0.2]\n")
                .is_err()
        );
        assert!(parse_classes("code,res\n1,0.7,0.5\n").is_err());
        assert!(
            parse_classes("code,res,agr\n1,0.7,0.5\n").is_err(),
            "weights above 1"
        );
    }

    /// A 4 x 4 terrain grid of 50 m cells, two units side by side, land use residential on the
    /// left and farmland on the right, 10 people a cell; the hazard map floods its left 100 m
    /// cells 1 m deep.
    fn fixture() -> (Grid, Vec<usize>, Vec<u16>, Vec<f32>, ClassMap) {
        let grid = Grid {
            rows: 4,
            cols: 4,
            transform: [0.0, 50.0, 0.0, 200.0, 0.0, -50.0],
        };
        let labels = (0..16).map(|i| if i % 4 < 2 { 0 } else { 1 }).collect();
        let landuse = (0..16).map(|i| if i % 4 < 2 { 111 } else { 211 }).collect();
        let classes = parse_classes("# test\ncode,res,agr\n111,1,0\n211,0,1\n").unwrap();
        (grid, labels, landuse, vec![10.0; 16], classes)
    }

    #[test]
    fn overlay_counts_area_volume_people_and_damage_at_both_resolutions() {
        let (grid, labels, landuse, population, classes) = fixture();
        let layers = Layers {
            grid,
            labels: &labels,
            landuse: &landuse,
            population: &population,
            units: 2,
        };
        // Coarser hazard (100 m): the left column of hazard cells is wet.
        let coarse = Grid {
            rows: 2,
            cols: 2,
            transform: [0.0, 100.0, 0.0, 200.0, 0.0, -100.0],
        };
        let depth = [1.0, f32::NAN, 1.0, 0.0];
        let t = overlay(&layers, &coarse, &depth, &classes, &curves()).unwrap();
        assert!((t[0].area_m2 - 20_000.0).abs() < 1e-9 && t[1].area_m2 == 0.0);
        assert!((t[0].volume_m3 - 20_000.0).abs() < 1e-9);
        assert!((t[0].people - 80.0).abs() < 1e-9);
        assert!((t[0].damage_m2[0] - 20_000.0 * 0.4).abs() < 1e-9 && t[0].damage_m2[1] == 0.0);
        // Finer hazard (25 m) flooding the same area: the same totals.
        let fine = Grid {
            rows: 8,
            cols: 8,
            transform: [0.0, 25.0, 0.0, 200.0, 0.0, -25.0],
        };
        let depth: Vec<f32> = (0..64).map(|i| if i % 8 < 4 { 1.0 } else { 0.0 }).collect();
        let f = overlay(&layers, &fine, &depth, &classes, &curves()).unwrap();
        assert!((f[0].area_m2 - t[0].area_m2).abs() < 1e-9);
        assert!((f[0].people - t[0].people).abs() < 1e-9);
        assert!((f[0].damage_m2[0] - t[0].damage_m2[0]).abs() < 1e-9);
        let people = unit_people(&layers);
        assert_eq!(people, vec![80.0, 80.0]);
        let r = rows(100.0, &t, &people);
        assert_eq!(r, vec!["0,100,0.020000,1.000,1.000000,8000,0".to_string()]);
    }

    #[test]
    fn units_take_the_standard_of_most_people_and_dated_places_add_rows() {
        let (grid, labels, _, _, _) = fixture();
        // Unit 0: the left column 100 years with 1 person a cell, the second column 30 years with
        // 5; unit 1: 1000 years, nobody.
        let standard: Vec<f32> = (0..16)
            .map(|i| match i % 4 {
                0 => 100.0,
                1 => 30.0,
                _ => 1000.0,
            })
            .collect();
        let population: Vec<f32> = (0..16)
            .map(|i| match i % 4 {
                0 => 1.0,
                1 => 5.0,
                _ => 0.0,
            })
            .collect();
        let s = unit_standards(&labels, &population, &standard, 3);
        assert_eq!(s, vec![Some(30.0), Some(1000.0), None]);
        let places = parse_places(
            "x,y,from_year,years,source\n10,190,2012,100,dam built\n150,10,1988,10000,relief channel\n",
        )
        .unwrap();
        let rows = protection_rows(&grid, &labels, &[true, false, true], &s, &places, "flopros");
        assert_eq!(rows, vec!["0,0,30,flopros", "0,2012,100,dam built"]);
        assert!(parse_places("x,y,from_year,years,source\n1,2,2000,0.5,x\n").is_err());
    }
}
