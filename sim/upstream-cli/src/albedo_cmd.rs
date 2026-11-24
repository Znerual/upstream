//! `upstream-cli glacier albedo`: glacier surface albedo, bare-ice albedo per glacier and year,
//! snow albedo through the melt season and the transient snowline from satellite scenes.
//!
//! ```text
//! upstream-cli glacier albedo --scenes DIR --dem PREFIX --outlines PREFIX --out DIR
//!     [--inventories YEAR=PREFIX,...] [--stations PREFIX,...] [--ela NAME=OUTLINE=FILE,...]
//!     [--snow-albedo 0.4] [--ndsi-min 0.4] [--diffuse 0.15] [--min-cos 0.3]
//!     [--msi-formula li2018|liang]
//!     [--late-summer 08-01/09-30] [--min-valid 0.3] [--min-ice-cells 20]
//!     [--min-area-km2 1] [--shadow-km 10] [--threads 4]
//! ```
//!
//! Inputs (all on the terrain grid of the catchment): `--scenes` is the folder written by
//! `pipeline/satellite_albedo_download.py` (`cells.bin`, the linear indices of the kept cells, and
//! one `<scene>.bin/.json` per acquisition under a folder per collection); `--dem` the terrain model;
//! `--outlines` the glacier raster whose outline identifiers name the glaciers in the outputs (the
//! band table of the model run, for example the inventory of the start geometry); `--inventories`
//! the glacier rasters by year: a cell counts as glacier in a scene when it is glacier in the latest
//! inventory not after the scene (the earliest before the first), else in `--outlines`.
//!
//! Per cell and scene: quality mask (Landsat QA_PIXEL fill, dilated cloud, cirrus, cloud, cloud
//! shadow; Sentinel-2 SCL no data, saturated, dark or shadow, cloud shadow, clouds, cirrus), surface
//! reflectance from the stored digital numbers (scale and offset of the product), illumination
//! correction and cast-shadow mask from the terrain model, broadband albedo, NDSI and the class
//! (snow, ice, other), all from [`upstream_sim::glacier_albedo`]. Cells with `cos i` below
//! `--min-cos` are not used.
//!
//! Outputs in `--out`:
//! - `glacier-scenes.csv`: per scene and glacier (outlines of at least `--min-area-km2`, plus `all`)
//!   the illuminated, valid (illuminated and clear), ice, snow and other cells, median and mean bare-ice albedo, mean snow albedo, the
//!   snowline (`at`, `below` = all snow, `above` = no snow) and the glacier's elevation range.
//! - `ice-albedo.csv`: late-summer bare-ice albedo per glacier and year (`glacier,year,albedo,
//!   scenes,ice_cells`), the mean over the late-summer scenes with at least `--min-valid` of the
//!   glacier's illuminated cells clear (and a fifth of its cells illuminated) and
//!   `--min-ice-cells` ice cells of the per-scene median. The input of
//!   `basin --glacier-albedo`.
//! - `snowline.csv`: end-of-summer snowline per glacier and year (highest late-summer snowline).
//! - `snow-albedo-season.csv`: mean snow albedo of all glaciers by half month and sensor.
//!   Landsat TM and ETM+ visible bands saturate over fresh snow; saturated cells with a
//!   reflectance above 1 are dropped, roll-over to low values is not detected (no QA_RADSAT).
//! - `stations.csv`: satellite albedo at the cells of weather stations (3 x 3 cells) against the
//!   daily station albedo (sum of reflected over sum of incoming shortwave of the day).
//! - `summary.txt`: trends, sensor comparison, snowline against WGMS ELA, station bias and RMSE.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;

use upstream_sim::glacier_albedo::{self as ga, Bands, Sensor, Snowline, Sun, Surface, Thresholds};
use upstream_sim::terrain::Grid;

use crate::{Options, RawGrid};

/// Settings of the processing.
struct Settings {
    thresholds: Thresholds,
    diffuse: f64,
    min_cos: f64,
    late: (u32, u32),
    min_valid: f64,
    min_ice_cells: usize,
    shadow_m: f64,
    /// Sentinel-2 with the Liang (2001) weights instead of Li et al. (2018).
    msi_liang: bool,
}

/// One cell of the scene mask.
struct Cell {
    index: usize,
    elevation: f64,
    slope_aspect: Option<(f64, f64)>,
    /// Index into the outline list (`usize::MAX`: no outline).
    outline: usize,
    /// Glacier in inventory k (bit k).
    inventories: u32,
}

/// Results of one glacier in one scene.
#[derive(Clone, Default)]
struct GlacierScene {
    cells: usize,
    /// Cells usable by their illumination (incidence angle, no cast shadow).
    lit: usize,
    valid: usize,
    ice: Vec<f64>,
    snow_sum: f64,
    snow: usize,
    other: usize,
    classified: Vec<(f64, bool)>,
    z_min: f64,
    z_max: f64,
}

struct SceneResult {
    scene: String,
    date: String,
    year: i32,
    doy: u32,
    sensor: Sensor,
    /// Per reported glacier (same order as the report list), the last entry is `all`.
    glaciers: Vec<GlacierScene>,
    snowlines: Vec<Option<Snowline>>,
    stations: Vec<Option<(f64, usize)>>,
}

fn sensor_name(s: Sensor) -> &'static str {
    match s {
        Sensor::Tm => "tm",
        Sensor::Etm => "etm",
        Sensor::Oli => "oli",
        Sensor::Msi => "msi",
    }
}

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn read_u32(path: &str) -> Result<Vec<u32>, String> {
    Ok(fs::read(path)
        .map_err(|e| format!("{path}: {e}"))?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect())
}

/// Outline raster: per cell the index into the identifier list (`usize::MAX` for none).
fn read_outlines(prefix: &str, ids: &mut Vec<String>) -> Result<Vec<usize>, String> {
    let grid = RawGrid::read(prefix)?;
    let raw = read_u32(&format!("{prefix}.bin"))?;
    let list = grid.header["glaciers"]
        .as_array()
        .ok_or(format!("{prefix}.json lacks the glaciers list"))?;
    let mut by_index = BTreeMap::new();
    for o in list {
        let id = match &o["id"] {
            serde_json::Value::String(s) => s.clone(),
            v => v.to_string(),
        };
        let k = match ids.iter().position(|x| *x == id) {
            Some(k) => k,
            None => {
                ids.push(id);
                ids.len() - 1
            }
        };
        by_index.insert(o["index"].as_u64().unwrap_or(0) as u32, k);
    }
    Ok(raw
        .iter()
        .map(|v| by_index.get(v).copied().unwrap_or(usize::MAX))
        .collect())
}

fn month_day(text: &str) -> Result<u32, String> {
    crate::glacier_cmd::doy_of_month_day(text)
}

/// Daily station albedo: sum of reflected over sum of incoming shortwave of each day with at
/// least 80 % of the 10-minute records and a mean incoming shortwave of at least 50 W m-2.
fn station_daily(path: &str) -> Result<BTreeMap<String, f64>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut days: BTreeMap<String, (f64, f64, usize)> = BTreeMap::new();
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        if f.len() < 3 || f[0].len() < 10 {
            continue;
        }
        let (Ok(down), Ok(up)) = (f[1].parse::<f64>(), f[2].parse::<f64>()) else {
            continue;
        };
        let e = days.entry(f[0][..10].to_string()).or_default();
        e.0 += down.max(0.0);
        e.1 += up.max(0.0);
        e.2 += 1;
    }
    Ok(days
        .into_iter()
        .filter(|(_, (d, _, n))| *n >= 115 && *d / *n as f64 >= 50.0)
        .map(|(k, (d, u, _))| (k, (u / d).min(1.0)))
        .collect())
}

/// `upstream-cli glacier albedo`.
pub fn run(rest: &[String]) -> Result<(), String> {
    let options = Options::parse(rest)?;
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("glacier albedo needs --{k}"))
    };
    let scenes_dir = need("scenes")?;
    let out = need("out")?;
    let dem_raw = RawGrid::read(&need("dem")?)?;
    let dem: Grid<f64> = dem_raw.f32_grid()?;
    let cell_m = dem_raw.cell_size();
    let mut ids: Vec<String> = Vec::new();
    let outlines = read_outlines(&need("outlines")?, &mut ids)?;
    let mut inventories: Vec<(i32, Vec<bool>)> = Vec::new();
    if let Some(list) = options.0.get("inventories") {
        for item in list.split(',') {
            let (y, p) = item
                .split_once('=')
                .ok_or("--inventories takes YEAR=PREFIX,...")?;
            let raw = read_u32(&format!("{p}.bin"))?;
            inventories.push((
                y.parse().map_err(|_| format!("bad year {y:?}"))?,
                raw.iter().map(|&v| v > 0).collect(),
            ));
        }
        inventories.sort_by_key(|i| i.0);
    }
    if inventories.len() > 31 {
        return Err("at most 31 inventories".into());
    }
    let (late0, late1) = options
        .0
        .get("late-summer")
        .map(String::as_str)
        .unwrap_or("08-01/09-30")
        .split_once('/')
        .ok_or("--late-summer takes MM-DD/MM-DD")?;
    let settings = Settings {
        thresholds: Thresholds {
            // 0.4 separates bare ice from firn and snow (Oerlemans and Knap 1998: ice 0.34, firn
            // 0.53); with it the end-of-summer snowline matches the level of the WGMS ELA of three
            // glaciers, with 0.5 (Klok et al. 2003) firn counts as ice and the line lies 130 to
            // 240 m too high (docs/validation.md, "glacier albedo").
            snow_albedo: options.get("snow-albedo", 0.4)?,
            ndsi_min: options.get("ndsi-min", 0.4)?,
        },
        diffuse: options.get("diffuse", 0.15)?,
        // 0.3: incidence up to 72.5 degrees (Klok et al. 2003 used 66 degrees, which leaves
        // too few cells on north-facing glaciers in late summer; the results barely differ).
        min_cos: options.get("min-cos", 0.3)?,
        late: (month_day(late0)?, month_day(late1)?),
        min_valid: options.get("min-valid", 0.3)?,
        min_ice_cells: options.get("min-ice-cells", 20)?,
        shadow_m: options.get::<f64>("shadow-km", 10.0)? * 1000.0,
        msi_liang: match options.0.get("msi-formula").map(String::as_str) {
            None | Some("li2018") => false,
            Some("liang") => true,
            Some(other) => return Err(format!("unknown --msi-formula {other:?}")),
        },
    };
    let threads: usize = options.get("threads", 4)?;
    let min_area_km2: f64 = options.get("min-area-km2", 1.0)?;

    // Cells of the scene mask.
    let mask = read_u32(&format!("{scenes_dir}/cells.bin"))?;
    let cells: Vec<Cell> = mask
        .iter()
        .map(|&i| {
            let i = i as usize;
            let mut bits = 0u32;
            for (k, (_, inv)) in inventories.iter().enumerate() {
                if inv[i] {
                    bits |= 1 << k;
                }
            }
            Cell {
                index: i,
                elevation: dem.data[i],
                slope_aspect: ga::slope_aspect(&dem, cell_m, i),
                outline: outlines[i],
                inventories: bits,
            }
        })
        .collect();
    // Reported glaciers: outlines with at least `min_area_km2` inside the mask.
    let cell_km2 = (cell_m / 1000.0).powi(2);
    let mut count = vec![0usize; ids.len()];
    for c in &cells {
        if c.outline != usize::MAX {
            count[c.outline] += 1;
        }
    }
    let report: Vec<usize> = (0..ids.len())
        .filter(|&k| count[k] as f64 * cell_km2 >= min_area_km2)
        .collect();
    let slot: Vec<usize> = (0..ids.len())
        .map(|k| report.iter().position(|&r| r == k).unwrap_or(usize::MAX))
        .collect();
    let n_rep = report.len();

    // Stations: PREFIX.csv (10-minute shortwave) and PREFIX.json (row, col).
    let mut stations: Vec<(String, Vec<usize>, BTreeMap<String, f64>)> = Vec::new();
    if let Some(list) = options.0.get("stations") {
        let position: BTreeMap<usize, usize> = cells
            .iter()
            .enumerate()
            .map(|(k, c)| (c.index, k))
            .collect();
        for prefix in list.split(',') {
            let meta: serde_json::Value = serde_json::from_str(
                &fs::read_to_string(format!("{prefix}.json"))
                    .map_err(|e| format!("{prefix}.json: {e}"))?,
            )
            .map_err(|e| e.to_string())?;
            let (r, c) = (
                meta["row"].as_i64().unwrap_or(-1),
                meta["col"].as_i64().unwrap_or(-1),
            );
            let mut near = Vec::new();
            for dr in -1..=1 {
                for dc in -1..=1 {
                    let (rr, cc) = (r + dr, c + dc);
                    if rr >= 0
                        && cc >= 0
                        && (rr as usize) < dem.rows
                        && (cc as usize) < dem.cols
                        && let Some(&k) = position.get(&(rr as usize * dem.cols + cc as usize))
                    {
                        near.push(k);
                    }
                }
            }
            let name = meta["name"].as_str().unwrap_or(prefix).to_string();
            if near.is_empty() {
                eprintln!("station {name}: no scene cells around row {r}, col {c}");
            }
            stations.push((name, near, station_daily(&format!("{prefix}.csv"))?));
        }
    }

    // Scene list.
    let mut scene_files = Vec::new();
    for entry in fs::read_dir(&scenes_dir).map_err(|e| format!("{scenes_dir}: {e}"))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() {
            for f in fs::read_dir(&path).map_err(|e| e.to_string())? {
                let p = f.map_err(|e| e.to_string())?.path();
                if p.extension().is_some_and(|e| e == "json") {
                    scene_files.push(p);
                }
            }
        }
    }
    scene_files.sort();
    println!(
        "{} scenes, {} cells, {} glaciers reported (at least {min_area_km2} km2)",
        scene_files.len(),
        cells.len(),
        n_rep
    );

    // A glacier is covered in a scene when at least `min_valid` of its illuminated cells are
    // clear and at least a fifth of all its cells are illuminated.
    let covered = |g: &GlacierScene| {
        g.cells > 0
            && g.lit as f64 >= 0.2 * g.cells as f64
            && g.valid as f64 >= settings.min_valid * g.lit as f64
    };
    let process = |path: &std::path::Path| -> Result<Option<SceneResult>, String> {
        let meta: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?,
        )
        .map_err(|e| e.to_string())?;
        let platform = meta["platform"].as_str().unwrap_or("");
        let Some(sensor) = Sensor::from_platform(platform) else {
            return Ok(None);
        };
        let date = meta["datetime"]
            .as_str()
            .unwrap_or("")
            .get(..10)
            .unwrap_or("")
            .to_string();
        let year = crate::year_of(&date);
        let doy = crate::glacier_cmd::calendar_day(&date);
        let sun = Sun {
            elevation_deg: meta["sun_elevation"].as_f64().unwrap_or(0.0),
            azimuth_deg: meta["sun_azimuth"].as_f64().unwrap_or(0.0),
        };
        let (scale, offset) = (
            meta["scale"].as_f64().unwrap_or(1.0),
            meta["offset"].as_f64().unwrap_or(0.0),
        );
        let n = meta["cells"].as_u64().unwrap_or(0) as usize;
        if n != cells.len() {
            return Err(format!(
                "{}: cell count differs from cells.bin",
                path.display()
            ));
        }
        let bin = path.with_extension("bin");
        let raw = fs::read(&bin).map_err(|e| format!("{}: {e}", bin.display()))?;
        let values: Vec<u16> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect();
        if values.len() != 7 * n {
            return Err(format!("{}: expected 7 bands", bin.display()));
        }
        let band = |b: usize, k: usize| values[b * n + k];
        let landsat = meta["collection"].as_str() == Some("landsat-c2-l2");
        let inv_bit = if inventories.is_empty() {
            None
        } else {
            let k = inventories
                .iter()
                .rposition(|(y, _)| *y <= year)
                .unwrap_or(0);
            Some(1u32 << k)
        };
        let mut glaciers = vec![
            GlacierScene {
                z_min: f64::INFINITY,
                z_max: f64::NEG_INFINITY,
                ..GlacierScene::default()
            };
            n_rep + 1
        ];
        let mut albedo_of = vec![f64::NAN; n];
        let station_cells: std::collections::BTreeSet<usize> =
            stations.iter().flat_map(|s| s.1.iter().copied()).collect();
        for (k, c) in cells.iter().enumerate() {
            let on_glacier = match inv_bit {
                Some(bit) => c.inventories & bit != 0,
                None => c.outline != usize::MAX,
            };
            let rep = if on_glacier && c.outline != usize::MAX {
                slot[c.outline]
            } else {
                usize::MAX
            };
            if !on_glacier && !station_cells.contains(&k) {
                continue;
            }
            let targets = [rep, if on_glacier { n_rep } else { usize::MAX }];
            for &t in &targets {
                if t != usize::MAX {
                    let g = &mut glaciers[t];
                    g.cells += 1;
                    g.z_min = g.z_min.min(c.elevation);
                    g.z_max = g.z_max.max(c.elevation);
                }
            }
            // Illumination: slope facing the sun enough and outside cast shadows.
            let Some((slope, aspect)) = c.slope_aspect else {
                continue;
            };
            let cos_i = ga::cos_incidence(slope, aspect, &sun);
            if cos_i < settings.min_cos {
                continue;
            }
            let ratio = ga::irradiance_ratio(cos_i, slope, &sun, settings.diffuse);
            if ratio < 0.25 || ga::in_cast_shadow(&dem, cell_m, c.index, &sun, settings.shadow_m) {
                continue;
            }
            for &t in &targets {
                if t != usize::MAX {
                    glaciers[t].lit += 1;
                }
            }
            // Quality mask.
            let q = band(6, k);
            let clear = if landsat {
                q != 0 && q & 0b1_1111 == 0
            } else {
                !matches!(q, 0 | 1 | 2 | 3 | 8 | 9 | 10)
            };
            if !clear || (0..6).any(|b| band(b, k) == 0) {
                continue;
            }
            let r = |b: usize| band(b, k) as f64 * scale + offset;
            // Reflectance above 1 before the correction: saturated or invalid.
            if (0..6).any(|b| r(b) > 1.0) {
                continue;
            }
            let bands = Bands {
                blue: r(0),
                green: r(1),
                red: r(2),
                nir: r(3),
                swir1: r(4),
                swir2: r(5),
            }
            .scaled(1.0 / ratio);
            let albedo = if sensor == Sensor::Msi && settings.msi_liang {
                ga::broadband_with(Sensor::liang(), &bands)
            } else {
                ga::broadband_albedo(sensor, &bands)
            };
            // Values below 0.05 or above 1 are not used (Naegeli et al. 2019).
            if !(0.05..=1.0).contains(&albedo) {
                continue;
            }
            albedo_of[k] = albedo;
            if !on_glacier {
                continue;
            }
            let class = ga::classify(albedo, ga::ndsi(&bands), &settings.thresholds);
            for &t in &targets {
                if t == usize::MAX {
                    continue;
                }
                let g = &mut glaciers[t];
                g.valid += 1;
                match class {
                    Surface::Ice => {
                        g.ice.push(albedo);
                        g.classified.push((c.elevation, false));
                    }
                    Surface::Snow => {
                        g.snow += 1;
                        g.snow_sum += albedo;
                        g.classified.push((c.elevation, true));
                    }
                    Surface::Other => g.other += 1,
                }
            }
        }
        let snowlines = glaciers
            .iter_mut()
            .map(|g| {
                if !covered(g) {
                    None
                } else {
                    ga::snowline(&mut g.classified, 0.02)
                }
            })
            .collect();
        for g in &mut glaciers {
            g.classified = Vec::new();
        }
        let station_values = stations
            .iter()
            .map(|(_, near, _)| {
                let v: Vec<f64> = near
                    .iter()
                    .map(|&k| albedo_of[k])
                    .filter(|a| a.is_finite())
                    .collect();
                (v.len() >= 5).then(|| (v.iter().sum::<f64>() / v.len() as f64, v.len()))
            })
            .collect();
        Ok(Some(SceneResult {
            scene: meta["scene"].as_str().unwrap_or("").to_string(),
            date,
            year,
            doy,
            sensor,
            glaciers,
            snowlines,
            stations: station_values,
        }))
    };

    // Parallel over scenes.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut results: Vec<SceneResult> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads.max(1))
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(p) = scene_files.get(k) else { break };
                        match process(p) {
                            Ok(Some(r)) => mine.push(r),
                            Ok(None) => {}
                            Err(e) => eprintln!("{e}"),
                        }
                    }
                    mine
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    });
    results.sort_by(|a, b| a.date.cmp(&b.date).then(a.scene.cmp(&b.scene)));
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let name_of = |slot: usize| {
        if slot == n_rep {
            "all".to_string()
        } else {
            ids[report[slot]].clone()
        }
    };

    // glacier-scenes.csv
    let mut text = String::from(
        "scene,date,doy,sensor,glacier,cells,lit,valid,ice,snow,other,ice_albedo_median,ice_albedo_mean,snow_albedo_mean,snowline,snowline_m,z_min_m,z_max_m\n",
    );
    for r in &mut results {
        for (s, g) in r.glaciers.iter_mut().enumerate() {
            if g.cells == 0 {
                continue;
            }
            let mean = if g.ice.is_empty() {
                f64::NAN
            } else {
                g.ice.iter().sum::<f64>() / g.ice.len() as f64
            };
            let ice_n = g.ice.len();
            let med = median(&mut g.ice);
            let (kind, z) = match r.snowlines[s] {
                Some(Snowline::At(z)) => ("at", z),
                Some(Snowline::Below(z)) => ("below", z),
                Some(Snowline::Above(z)) => ("above", z),
                None => ("", f64::NAN),
            };
            let _ = writeln!(
                text,
                "{},{},{},{},{},{},{},{},{},{},{},{:.4},{:.4},{:.4},{kind},{:.0},{:.0},{:.0}",
                r.scene,
                r.date,
                r.doy,
                sensor_name(r.sensor),
                name_of(s),
                g.cells,
                g.lit,
                g.valid,
                ice_n,
                g.snow,
                g.other,
                med,
                mean,
                if g.snow > 0 {
                    g.snow_sum / g.snow as f64
                } else {
                    f64::NAN
                },
                z,
                g.z_min,
                g.z_max
            );
            // Keep the median for the yearly table.
            g.ice = vec![med; ice_n];
        }
    }
    fs::write(format!("{out}/glacier-scenes.csv"), text).map_err(|e| e.to_string())?;

    // Late-summer selection.
    let late = |r: &SceneResult| r.doy >= settings.late.0 && r.doy <= settings.late.1;
    let usable = |g: &GlacierScene| covered(g) && g.ice.len() >= settings.min_ice_cells;
    // ice-albedo.csv: per glacier and year (also per sensor family for the comparison).
    // (glacier slot, year) -> (median ice albedo, ice cells, sensor) of every usable scene.
    type Scenes = Vec<(f64, usize, Sensor)>;
    let mut yearly: BTreeMap<(usize, i32), Scenes> = BTreeMap::new();
    for r in results.iter().filter(|r| late(r)) {
        for (s, g) in r.glaciers.iter().enumerate() {
            if usable(g) {
                yearly
                    .entry((s, r.year))
                    .or_default()
                    .push((g.ice[0], g.ice.len(), r.sensor));
            }
        }
    }
    let mut text = String::from("glacier,year,albedo,scenes,ice_cells,landsat,sentinel2\n");
    let mut series: BTreeMap<usize, Vec<(f64, f64)>> = BTreeMap::new();
    let mut sensor_pairs: Vec<(f64, f64)> = Vec::new();
    for (&(s, year), v) in &yearly {
        let mean = v.iter().map(|x| x.0).sum::<f64>() / v.len() as f64;
        let part = |msi: bool| {
            let w: Vec<f64> = v
                .iter()
                .filter(|x| (x.2 == Sensor::Msi) == msi)
                .map(|x| x.0)
                .collect();
            (!w.is_empty()).then(|| w.iter().sum::<f64>() / w.len() as f64)
        };
        let (l, m) = (part(false), part(true));
        if let (Some(l), Some(m)) = (l, m) {
            sensor_pairs.push((m, l));
        }
        let _ = writeln!(
            text,
            "{},{year},{mean:.4},{},{},{},{}",
            name_of(s),
            v.len(),
            v.iter().map(|x| x.1).sum::<usize>(),
            l.map_or(String::new(), |x| format!("{x:.4}")),
            m.map_or(String::new(), |x| format!("{x:.4}"))
        );
        series.entry(s).or_default().push((year as f64, mean));
    }
    fs::write(format!("{out}/ice-albedo.csv"), text).map_err(|e| e.to_string())?;

    // snowline.csv: highest late-summer snowline per glacier and year.
    let mut lines: BTreeMap<(usize, i32), (f64, String, &'static str)> = BTreeMap::new();
    for r in results.iter().filter(|r| late(r)) {
        for (s, sl) in r.snowlines.iter().enumerate() {
            let (z, kind) = match sl {
                Some(Snowline::At(z)) => (*z, "at"),
                Some(Snowline::Above(z)) => (*z, "above"),
                Some(Snowline::Below(z)) => (*z, "below"),
                None => continue,
            };
            let e = lines
                .entry((s, r.year))
                .or_insert((f64::NEG_INFINITY, String::new(), ""));
            if z > e.0 || (kind == "above" && e.2 != "above") {
                *e = (z, r.date.clone(), kind);
            }
        }
    }
    let mut text = String::from("glacier,year,snowline_m,kind,date\n");
    for (&(s, year), (z, date, kind)) in &lines {
        let _ = writeln!(text, "{},{year},{z:.0},{kind},{date}", name_of(s));
    }
    fs::write(format!("{out}/snowline.csv"), text).map_err(|e| e.to_string())?;

    // Snow albedo through the season: all glaciers, by half month and sensor family.
    let mut season: BTreeMap<(u32, &'static str), (f64, usize)> = BTreeMap::new();
    for r in &results {
        let g = &r.glaciers[n_rep];
        if g.snow >= 50 && covered(g) {
            let e = season
                .entry(((r.doy - 1) * 24 / 365, sensor_name(r.sensor)))
                .or_default();
            e.0 += g.snow_sum / g.snow as f64;
            e.1 += 1;
        }
    }
    let mut text = String::from("half_month,first_doy,sensor,snow_albedo,scenes\n");
    for (&(h, sensor), &(sum, k)) in &season {
        let _ = writeln!(
            text,
            "{h},{},{sensor},{:.4},{k}",
            h * 365 / 24 + 1,
            sum / k as f64
        );
    }
    fs::write(format!("{out}/snow-albedo-season.csv"), text).map_err(|e| e.to_string())?;

    // Summary.
    let mut summary = String::new();
    let _ = writeln!(
        summary,
        "{} scenes processed; thresholds: snow albedo {}, NDSI {}; diffuse fraction {}; late summer doy {}-{}",
        results.len(),
        settings.thresholds.snow_albedo,
        settings.thresholds.ndsi_min,
        settings.diffuse,
        settings.late.0,
        settings.late.1
    );
    let _ = writeln!(
        summary,
        "\nBare-ice albedo trend (late summer, per decade):"
    );
    for (&s, pts) in &series {
        if pts.len() < 8 {
            continue;
        }
        if let Some((_, b)) = ga::linear_fit(pts) {
            let mean = pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64;
            let early: Vec<f64> = pts.iter().filter(|p| p.0 < 2000.0).map(|p| p.1).collect();
            let recent: Vec<f64> = pts.iter().filter(|p| p.0 >= 2010.0).map(|p| p.1).collect();
            let avg = |v: &[f64]| {
                if v.is_empty() {
                    f64::NAN
                } else {
                    v.iter().sum::<f64>() / v.len() as f64
                }
            };
            let _ = writeln!(
                summary,
                "  {:>6}: {} years {:.0}-{:.0}, mean {mean:.3}, trend {:+.4} per decade, before 2000 {:.3}, 2010 on {:.3}",
                name_of(s),
                pts.len(),
                pts[0].0,
                pts[pts.len() - 1].0,
                10.0 * b,
                avg(&early),
                avg(&recent)
            );
        }
    }
    let (b, rmse, k) = ga::bias_rmse(&sensor_pairs);
    let _ = writeln!(
        summary,
        "\nSentinel-2 minus Landsat, same glacier and year: bias {b:+.4}, RMSE {rmse:.4}, n {k}"
    );
    if let Some(list) = options.0.get("ela") {
        let _ = writeln!(
            summary,
            "\nEnd-of-summer snowline against WGMS ELA (years with a snowline on the glacier):"
        );
        for item in list.split(',') {
            let parts: Vec<&str> = item.split('=').collect();
            let [name, outline, file] = parts[..] else {
                return Err("--ela takes NAME=OUTLINE=FILE,...".into());
            };
            let Some(s) = ids
                .iter()
                .position(|i| i == outline)
                .and_then(|k| (slot[k] != usize::MAX).then_some(slot[k]))
            else {
                let _ = writeln!(summary, "  {name}: outline {outline} not reported");
                continue;
            };
            let ela: BTreeMap<i32, f64> = fs::read_to_string(file)
                .map_err(|e| format!("{file}: {e}"))?
                .lines()
                .skip(1)
                .filter_map(|l| {
                    let (y, v) = l.split_once(',')?;
                    Some((y.parse().ok()?, v.parse().ok()?))
                })
                .collect();
            let mut pairs = Vec::new();
            let mut text = String::from("year,snowline_m,kind,ela_m\n");
            for (&(gs, year), (z, _, kind)) in &lines {
                if gs != s {
                    continue;
                }
                let e = ela.get(&year).copied();
                let _ = writeln!(
                    text,
                    "{year},{z:.0},{kind},{}",
                    e.map_or(String::new(), |e| format!("{e:.0}"))
                );
                if let (Some(e), "at") = (e, *kind) {
                    pairs.push((*z, e));
                }
            }
            fs::write(format!("{out}/snowline-ela-{name}.csv"), text).map_err(|e| e.to_string())?;
            let (b, rmse, k) = ga::bias_rmse(&pairs);
            let _ = writeln!(
                summary,
                "  {name} ({outline}): bias {b:+.0} m, RMSE {rmse:.0} m, r {:.2}, n {k}",
                correlation(&pairs)
            );
        }
    }
    if !stations.is_empty() {
        let mut text =
            String::from("station,date,scene,sensor,station_albedo,satellite_albedo,cells\n");
        let _ = writeln!(
            summary,
            "\nSatellite (3 x 3 cells) against station albedo (daily):"
        );
        for (j, (name, _, daily)) in stations.iter().enumerate() {
            let mut all = Vec::new();
            let mut snow = Vec::new();
            for r in &results {
                let (Some((sat, n)), Some(&obs)) = (r.stations[j], daily.get(&r.date)) else {
                    continue;
                };
                let _ = writeln!(
                    text,
                    "{name},{},{},{},{obs:.4},{sat:.4},{n}",
                    r.date,
                    r.scene,
                    sensor_name(r.sensor)
                );
                all.push((sat, obs));
                if obs >= 0.5 {
                    snow.push((sat, obs));
                }
            }
            let (b, rmse, k) = ga::bias_rmse(&all);
            let (bs, rs, ks) = ga::bias_rmse(&snow);
            let _ = writeln!(
                summary,
                "  {name}: all days bias {b:+.3}, RMSE {rmse:.3}, r {:.2}, n {k}; snow (station >= 0.5) bias {bs:+.3}, RMSE {rs:.3}, n {ks}",
                correlation(&all)
            );
        }
        fs::write(format!("{out}/stations.csv"), text).map_err(|e| e.to_string())?;
    }
    fs::write(format!("{out}/summary.txt"), &summary).map_err(|e| e.to_string())?;
    print!("{summary}");
    Ok(())
}

/// `upstream-cli glacier albedo-check --model SERIES.snow-albedo.csv --satellite
/// glacier-scenes.csv [--out FILE] [--min-snow-share 0.5]`: modelled snow albedo of the glacier
/// layer (written by `basin --glacier-series`) against the satellite snow albedo on the scene
/// dates, per outline. A pair needs at least `--min-snow-share` of the satellite's valid cells
/// classified snow (with at least 30 % of the glacier valid) and the same share of the model
/// glacier under snow. Prints bias, RMSE and correlation, overall and by month.
pub fn run_check(rest: &[String]) -> Result<(), String> {
    let options = Options::parse(rest)?;
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("glacier albedo-check needs --{k}"))
    };
    let min_share: f64 = options.get("min-snow-share", 0.5)?;
    let model_path = need("model")?;
    let mut model: BTreeMap<(String, String), (f64, f64)> = BTreeMap::new();
    for line in fs::read_to_string(&model_path)
        .map_err(|e| format!("{model_path}: {e}"))?
        .lines()
        .skip(1)
    {
        let f: Vec<&str> = line.split(',').collect();
        if let [date, id, a, share] = f[..]
            && let (Ok(a), Ok(share)) = (a.parse(), share.parse())
        {
            model.insert((date.to_string(), id.to_string()), (a, share));
        }
    }
    let sat_path = need("satellite")?;
    let text = fs::read_to_string(&sat_path).map_err(|e| format!("{sat_path}: {e}"))?;
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().unwrap_or("").split(',').collect();
    let col = |n: &str| {
        header
            .iter()
            .position(|h| *h == n)
            .ok_or(format!("{sat_path} lacks {n}"))
    };
    let (c_date, c_g, c_cells, c_valid, c_snow, c_alb, c_sensor) = (
        col("date")?,
        col("glacier")?,
        col("lit")?,
        col("valid")?,
        col("snow")?,
        col("snow_albedo_mean")?,
        col("sensor")?,
    );
    let mut pairs = Vec::new();
    let mut by_month: BTreeMap<String, Vec<(f64, f64)>> = BTreeMap::new();
    let mut out = String::from("date,glacier,sensor,satellite,model\n");
    for line in lines {
        let f: Vec<&str> = line.split(',').collect();
        let num = |c: usize| {
            f.get(c)
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(f64::NAN)
        };
        let (cells, valid, snow, sat) = (num(c_cells), num(c_valid), num(c_snow), num(c_alb));
        if f[c_g] == "all"
            || valid.partial_cmp(&(0.3 * cells)) == Some(std::cmp::Ordering::Less)
            || !valid.is_finite()
            || snow < min_share * valid
            || !sat.is_finite()
        {
            continue;
        }
        let Some(&(m, share)) = model.get(&(f[c_date].to_string(), f[c_g].to_string())) else {
            continue;
        };
        if share < min_share {
            continue;
        }
        let _ = writeln!(
            out,
            "{},{},{},{sat:.4},{m:.4}",
            f[c_date], f[c_g], f[c_sensor]
        );
        pairs.push((m, sat));
        by_month
            .entry(f[c_date][5..7].to_string())
            .or_default()
            .push((m, sat));
    }
    if let Some(path) = options.0.get("out") {
        fs::write(path, out).map_err(|e| e.to_string())?;
    }
    let (b, r, n) = ga::bias_rmse(&pairs);
    println!(
        "snow albedo, model minus satellite: bias {b:+.3}, RMSE {r:.3}, r {:.2}, n {n}",
        correlation(&pairs)
    );
    for (m, v) in &by_month {
        let (b, r, n) = ga::bias_rmse(v);
        let mean = |k: usize| {
            v.iter()
                .map(|p| if k == 0 { p.0 } else { p.1 })
                .sum::<f64>()
                / v.len() as f64
        };
        println!(
            "  month {m}: model {:.3}, satellite {:.3}, bias {b:+.3}, RMSE {r:.3}, n {n}",
            mean(0),
            mean(1)
        );
    }
    Ok(())
}

/// Pearson correlation of pairs (NaN with fewer than three).
fn correlation(pairs: &[(f64, f64)]) -> f64 {
    let n = pairs.len() as f64;
    if pairs.len() < 3 {
        return f64::NAN;
    }
    let (ma, mb) = (
        pairs.iter().map(|p| p.0).sum::<f64>() / n,
        pairs.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let cov: f64 = pairs.iter().map(|p| (p.0 - ma) * (p.1 - mb)).sum();
    let va: f64 = pairs.iter().map(|p| (p.0 - ma).powi(2)).sum();
    let vb: f64 = pairs.iter().map(|p| (p.1 - mb).powi(2)).sum();
    cov / (va * vb).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_of_odd_and_even_counts() {
        assert_eq!(median(&mut [3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&mut [4.0, 1.0, 2.0, 3.0]), 2.5);
        assert!(median(&mut []).is_nan());
    }

    #[test]
    fn station_daily_albedo_is_the_ratio_of_daily_sums() {
        let dir = std::env::temp_dir().join(format!("albedo-station-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut text = String::from("datetime,swd_w_m2,swu_w_m2\n");
        for k in 0..144 {
            let down = if (36..108).contains(&k) { 600.0 } else { 0.0 };
            let _ = writeln!(
                text,
                "2010-07-01T{:02}:{:02},{down},{}",
                k / 6,
                (k % 6) * 10,
                0.3 * down
            );
        }
        // An incomplete day is dropped.
        text.push_str("2010-07-02T10:00,500,400\n");
        let path = dir.join("s.csv");
        fs::write(&path, text).unwrap();
        let daily = station_daily(path.to_str().unwrap()).unwrap();
        assert_eq!(daily.len(), 1);
        assert!((daily["2010-07-01"] - 0.3).abs() < 1e-12);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn correlation_of_a_line_is_one() {
        assert!((correlation(&[(1.0, 2.0), (2.0, 4.0), (3.0, 6.0)]) - 1.0).abs() < 1e-12);
    }
}
