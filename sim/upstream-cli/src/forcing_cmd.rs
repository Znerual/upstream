//! `forcing` subcommand: builds the daily forcing package of a unit network.
//!
//! Per unit and day: precipitation, minimum and maximum temperature from the gridded
//! station dataset where it exists (SPARTACUS in Austria), otherwise from reanalysis
//! (ERA5-Land) scaled per unit and calendar month to the gridded dataset over an overlap
//! period; vapour pressure, solar radiation and 2 m wind from the reanalysis for all days.
//!
//! Output in `<out>`: `forcing.bin` (float32, days x units x 6 variables: precipitation
//! [mm], t_min [C], t_max [C], vapour pressure [kPa], solar radiation [MJ m-2], wind at 2 m
//! [m/s]), `dates.txt`, and `forcing.json` with sizes, sources, check statistics and the
//! coverage of every unit by valid cells.
//!
//! Coverage guard (`--min-coverage`, a share, default 0.5): a unit mean over gridded cells is
//! renormalised over the valid cells, so a unit that lies mostly outside the dataset (cells
//! across a national border are NaN, or lie outside the exported window) would silently get
//! the mean of a small part of its area. The command reports the coverage per unit, writes it
//! to `forcing.json` and fails if any unit is below the threshold, for the gridded data and
//! for the reanalysis nodes.
//!
//! Country models (`docs/modules/country.md`): the gridded export may be written per year
//! (`years.txt` and one folder per year, `export_spartacus.py --national`), read one year after the
//! other. `--reanalysis-below SHARE` lets units whose area lies less than SHARE inside the gridded
//! dataset (abroad, or mostly across a border) use the scaled reanalysis on every day instead of
//! failing the guard; they take the monthly scaling of the nearest unit (by centroid) that has
//! gridded data, the best local estimate of the reanalysis bias. They are listed in `forcing.json`
//! (`reanalysis_units`).
//!
//! A second gridded source (`--gridded-2 DIR`, the same export format with the header `hyras.json`:
//! DWD HYRAS-DE for the German units, `pipeline/export_hyras.py`) covers units outside the first:
//! a unit takes the first source that covers at least `--reanalysis-below` of its area. Where the
//! second source has relative humidity (`HURS.bin`, %) and global radiation (`RSDS.bin`, W m-2),
//! they replace the reanalysis (vapour pressure by FAO-56 equation 19) unless
//! `--gridded-2-humidity-radiation 0`; the reanalysis is scaled
//! to the unit's own source and fills its gaps (HYRAS-DE: 1950, radiation after 2020). The units
//! are listed in `forcing.json` (`second_gridded_units`).

//!
//! Elevation (`--elevation-raster PREFIX`, the terrain grid of the units): a unit that the gridded data cover in part has
//! the mean of the covered cells, often a valley without its mountains across the border. Its temperatures are moved
//! from the mean elevation of the covered cells to that of the unit, with the monthly gradient of the complete units
//! around (`climate::elevation_gradient`); the means of the border units that match the second source to the first as
//! well. A unit on the scaled reanalysis takes the temperature shift of its neighbour less the part that comes from the
//! neighbour's elevation above its reanalysis nodes, whose elevation follows from their mean surface pressure.
//! Precipitation is not corrected. Without the option the temperatures stay as read.

use std::collections::BTreeMap;
use std::fs;

use upstream_sim::climate::{self, DailyWeather, LinearScaling};
use upstream_sim::forcing;

use crate::{Options, RawGrid, read_csv, read_f32};

/// Variables per unit and day in `forcing.bin`.
pub const VARIABLES: [&str; 6] = [
    "precipitation_mm",
    "t_min_c",
    "t_max_c",
    "vapour_pressure_kpa",
    "solar_radiation_mj",
    "wind_2m_ms",
];

/// Days since 1970-01-01 of a proleptic Gregorian date (Hinnant's days_from_civil).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of [`days_from_civil`].
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if m <= 2 {
            yoe + era * 400 + 1
        } else {
            yoe + era * 400
        },
        m,
        d,
    )
}

fn parse_date(s: &str) -> Result<i64, String> {
    let p: Vec<i64> = s
        .get(..10)
        .ok_or(format!("bad date {s:?}"))?
        .split(['-', 'T'])
        .map(|x| x.parse().map_err(|_| format!("bad date {s:?}")))
        .collect::<Result<_, _>>()?;
    Ok(days_from_civil(p[0], p[1], p[2]))
}

fn format_date(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn read_u32_index(path: &str) -> Result<Vec<Option<usize>>, String> {
    Ok(fs::read(path)
        .map_err(|e| format!("{path}: {e}"))?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| match u32::from_le_bytes(*b) {
            u32::MAX => None,
            i => Some(i as usize),
        })
        .collect())
}

pub fn run(units_dir: &str, rest: &[String]) -> Result<(), String> {
    let options = Options::parse(rest)?;
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("forcing needs --{k}"))
    };
    let (gridded, reanalysis, out) = (need("gridded")?, need("reanalysis")?, need("out")?);
    let (o0, o1) = options.years("overlap", (1961, 1990))?;
    let (c0, c1) = options.years("check", (1991, 2020))?;
    let min_coverage: f64 = options.get("min-coverage", 0.5)?;
    let reanalysis_below: f64 = options.get("reanalysis-below", 0.0)?;
    // Hour (CET) at which a day of the gridded sources starts (`--rain-day-start`, 0: the
    // calendar day). SPARTACUS and HYRAS-DE sum the precipitation from 07:00 CET (06 UTC) to
    // 07:00 CET of the next day and give it the date of the start; the part after midnight is
    // moved to the next calendar day with the hours of the reanalysis.
    let rain_day_start: usize = options.get("rain-day-start", 0)?;
    if rain_day_start >= 24 {
        return Err(format!(
            "--rain-day-start {rain_day_start}: an hour 0 to 23"
        ));
    }

    let units_rows = read_csv(&format!("{units_dir}/units.csv"))?;
    let units = units_rows.len();
    let area: Vec<f64> = units_rows
        .iter()
        .map(|r| crate::field(r, "area_km2"))
        .collect::<Result<_, _>>()?;
    let labels: Vec<usize> = read_u32_index(&format!("{units_dir}/labels.bin"))?
        .into_iter()
        .map(|l| l.unwrap_or(usize::MAX))
        .collect();
    let label_grid = RawGrid::read(&format!("{units_dir}/labels"))?; // header must exist

    // Gridded station data: the main source (`--gridded`, SPARTACUS) and optionally a second one
    // (`--gridded-2`, HYRAS-DE abroad). A unit takes the first source that covers at least
    // `--reanalysis-below` of its area (with the default 0 every unit takes the main source), else the
    // scaled reanalysis on every day.
    let mut sources = vec![GriddedSource::open(&gridded, &labels, units)?];
    if let Some(dir) = options.0.get("gridded-2") {
        sources.push(GriddedSource::open(dir, &labels, units)?);
    }
    let source_of: Vec<Option<usize>> = (0..units)
        .map(|u| (0..sources.len()).find(|&s| sources[s].indexed[u] >= reanalysis_below))
        .collect();
    let reanalysis_only: Vec<bool> = source_of.iter().map(Option::is_none).collect();
    let elevation: Option<Elevation> = match options.0.get("elevation-raster") {
        Some(prefix) => Some(Elevation::read(prefix, &labels, units, &sources)?),
        None => None,
    };
    // Reanalysis units stay at 1 for the guard; their (low) gridded share is reported below.
    let mut g_coverage: Vec<f64> = vec![1.0; units];
    // Per day and unit: precipitation, t_min, t_max, relative humidity (%), radiation (W m-2);
    // NaN where the unit's source has no value (about 1.3 GB for the country model).
    let mut station: BTreeMap<i64, Vec<[f64; 5]>> = BTreeMap::new();
    let mut g_dates: Vec<i64> = Vec::new();
    // Matching of the second source to the first along the border (`--gridded-2-match-km R`):
    // units with at least `BORDER_SHARE` of their area in each source give daily means of both
    // over the overlap years (`--overlap`); see `climate::border_scaling`.
    let match_km: Option<f64> = options
        .0
        .get("gridded-2-match-km")
        .map(|v| {
            v.parse()
                .map_err(|_| format!("bad --gridded-2-match-km {v:?}"))
        })
        .transpose()?;
    let border: Vec<usize> = match (match_km, sources.len()) {
        (Some(_), 2) => (0..units)
            .filter(|&u| {
                sources[0].indexed[u] >= BORDER_SHARE && sources[1].indexed[u] >= BORDER_SHARE
            })
            .collect(),
        _ => Vec::new(),
    };
    let use_humidity_radiation = options.get::<u8>("gridded-2-humidity-radiation", 1)? != 0;
    let in_overlap = |day: i64| (o0 as i64..=o1 as i64).contains(&civil_from_days(day).0);
    // Per source: day -> (precipitation, t_min, t_max) of every border unit.
    let mut border_days: Vec<BTreeMap<i64, Vec<[f64; 3]>>> = vec![BTreeMap::new(); sources.len()];
    for (k, source) in sources.iter().enumerate() {
        let mine: Vec<bool> = source_of.iter().map(|&s| s == Some(k)).collect();
        if !mine.contains(&true) && border.is_empty() {
            continue;
        }
        for chunk in &source.chunks {
            let dates: Vec<i64> = fs::read_to_string(format!("{chunk}/dates.txt"))
                .map_err(|e| format!("{chunk}/dates.txt: {e}"))?
                .lines()
                .map(parse_date)
                .collect::<Result<_, _>>()?;
            let cube = |name: &str| read_f32(&format!("{chunk}/{name}.bin"));
            let (rr, tn, tx) = (cube("RR")?, cube("TN")?, cube("TX")?);
            // Humidity and radiation: only in sources that have them (HYRAS), and only with
            // `--gridded-2-humidity-radiation 1` (default); with 0 the reanalysis gives them, as for
            // the units of the first source.
            let optional = |name: &str| -> Result<Option<Vec<f32>>, String> {
                if use_humidity_radiation
                    && std::path::Path::new(&format!("{chunk}/{name}.bin")).exists()
                {
                    cube(name).map(Some)
                } else {
                    Ok(None)
                }
            };
            let (hurs, rsds) = (optional("HURS")?, optional("RSDS")?);
            let cells = source.cells;
            let size = dates.len() * cells;
            if rr.len() != size
                || tn.len() != size
                || tx.len() != size
                || hurs.as_ref().is_some_and(|v| v.len() != size)
                || rsds.as_ref().is_some_and(|v| v.len() != size)
            {
                return Err(format!("{chunk}: cube size does not match dates and cells"));
            }
            for (d, &day) in dates.iter().enumerate() {
                let span = d * cells..(d + 1) * cells;
                for field in [&rr, &tn, &tx] {
                    let c =
                        forcing::coverage(&source.weights, &source.indexed, &field[span.clone()]);
                    for ((low, v), &m) in g_coverage.iter_mut().zip(c).zip(&mine) {
                        if m {
                            *low = low.min(v);
                        }
                    }
                }
                forcing::check_coverage(&g_coverage, min_coverage, "gridded data")?;
                let p = forcing::aggregate(&source.weights, &rr[span.clone()]);
                let lo = forcing::aggregate(&source.weights, &tn[span.clone()]);
                let hi = forcing::aggregate(&source.weights, &tx[span.clone()]);
                let nan = vec![f64::NAN; units];
                let rh = hurs.as_ref().map_or(nan.clone(), |v| {
                    forcing::aggregate(&source.weights, &v[span.clone()])
                });
                let sw = rsds.as_ref().map_or(nan, |v| {
                    forcing::aggregate(&source.weights, &v[span.clone()])
                });
                if let Some(u) = (0..units).find(|&u| {
                    mine[u] && !(p[u].is_finite() && lo[u].is_finite() && hi[u].is_finite())
                }) {
                    return Err(format!("unit {u} has no valid gridded value on day {day}"));
                }
                if !border.is_empty() && in_overlap(day) {
                    border_days[k]
                        .insert(day, border.iter().map(|&u| [p[u], lo[u], hi[u]]).collect());
                }
                if !mine.contains(&true) {
                    continue;
                }
                let row = station
                    .entry(day)
                    .or_insert_with(|| vec![[f64::NAN; 5]; units]);
                for u in (0..units).filter(|&u| mine[u]) {
                    row[u] = [p[u], lo[u], hi[u], rh[u], sw[u]];
                }
            }
            if k == 0 {
                g_dates.extend(dates);
            }
        }
    }
    for (u, c) in g_coverage.iter_mut().enumerate() {
        if reanalysis_only[u] {
            *c = sources[0].indexed[u];
        }
    }
    // The second source's precipitation and temperature matched to the first along the border.
    let centroids_km: Vec<(f64, f64)> = {
        let km = label_grid.cell_size() / 1000.0;
        upstream_sim::terrain::unit_centroids(&labels, label_grid.cols, units)
            .into_iter()
            .map(|(r, c)| (c * km, r * km))
            .collect()
    };
    // Temperatures of the covered part of a unit moved to the elevation of the whole unit.
    let mut gradients: Vec<Gradients> = Vec::new();
    if let Some(e) = &elevation {
        for k in 0..sources.len() {
            let complete = |u: usize| source_of[u] == Some(k) && g_coverage[u] > COMPLETE_SHARE;
            gradients.push(Gradients::of(
                &station,
                complete,
                &centroids_km,
                &e.unit,
                in_overlap,
            ));
        }
        let shift = |k: usize, u: usize| -> [[f64; 2]; 12] {
            let rise = e.unit[u] - e.covered[k][u];
            if !rise.is_finite() || sources[k].indexed[u] > 1.0 - 1e-9 {
                return [[0.0; 2]; 12];
            }
            gradients[k]
                .at(centroids_km[u])
                .map(|m| m.map(|g| g * rise))
        };
        let month = |day: i64| civil_from_days(day).1 as usize - 1;
        for u in 0..units {
            let Some(k) = source_of[u] else { continue };
            let by_month = shift(k, u);
            if by_month == [[0.0; 2]; 12] {
                continue;
            }
            for (&day, row) in station.iter_mut() {
                for j in 0..2 {
                    row[u][1 + j] += by_month[month(day)][j];
                }
            }
        }
        for (b, &u) in border.iter().enumerate() {
            for (k, days) in border_days.iter_mut().enumerate() {
                let by_month = shift(k, u);
                for (&day, row) in days.iter_mut() {
                    for j in 0..2 {
                        row[b][1 + j] += by_month[month(day)][j];
                    }
                }
            }
        }
    }
    let mut matching = serde_json::Value::Null;
    if let (Some(radius), false) = (match_km, border.is_empty()) {
        let series: Vec<climate::BorderSeries> = border
            .iter()
            .enumerate()
            .map(|(b, &u)| {
                let mut s = climate::BorderSeries {
                    centre_km: centroids_km[u],
                    ..Default::default()
                };
                for (day, second) in &border_days[1] {
                    let (Some(first), [p2, n2, x2]) = (border_days[0].get(day), second[b]) else {
                        continue;
                    };
                    let [p1, n1, x1] = first[b];
                    if [p1, n1, x1, p2, n2, x2].iter().all(|v| v.is_finite()) {
                        let w = |p, n, x| DailyWeather {
                            precipitation_mm: p,
                            t_min_c: n,
                            t_max_c: x,
                            ..Default::default()
                        };
                        s.second.push(w(p2, n2, x2));
                        s.first.push(w(p1, n1, x1));
                        s.month.push(civil_from_days(*day).1 as u8);
                    }
                }
                s
            })
            .collect();
        let targets: Vec<usize> = (0..units).filter(|&u| source_of[u] == Some(1)).collect();
        let fits = climate::border_scaling(
            &targets.iter().map(|&u| centroids_km[u]).collect::<Vec<_>>(),
            &series,
            radius,
        );
        for (&u, fit) in targets.iter().zip(&fits) {
            let Some(fit) = fit else { continue };
            for (&day, row) in station.iter_mut() {
                let [p, n, x, ..] = row[u];
                if p.is_finite() && n.is_finite() && x.is_finite() {
                    let m = civil_from_days(day).1 as u8;
                    let w = fit.apply(
                        &DailyWeather {
                            precipitation_mm: p,
                            t_min_c: n,
                            t_max_c: x,
                            ..Default::default()
                        },
                        m,
                    );
                    row[u][0] = w.precipitation_mm;
                    row[u][1] = w.t_min_c;
                    row[u][2] = w.t_max_c;
                }
            }
        }
        let mean = |f: &dyn Fn(&LinearScaling) -> f64| {
            let v: Vec<f64> = fits.iter().flatten().map(f).collect();
            v.iter().sum::<f64>() / v.len().max(1) as f64
        };
        let p = mean(&|s| s.precipitation_factor.iter().sum::<f64>() / 12.0);
        let t = mean(&|s| s.t_max_shift.iter().sum::<f64>() / 12.0);
        println!(
            "second source matched to the first along the border: {} border units, radius {radius} km; mean precipitation factor {p:.3}, t_max shift {t:+.2} C over {} units",
            border.len(),
            targets.len()
        );
        matching = serde_json::json!({
            "radius_km": radius,
            "border_units": border,
            "mean_precipitation_factor": p,
            "mean_t_max_shift_c": t,
            "units": targets.iter().zip(&fits).map(|(&u, f)| serde_json::json!({
                "unit": u,
                "precipitation_factor": f.as_ref().map(|s| s.precipitation_factor.to_vec()),
                "t_min_shift": f.as_ref().map(|s| s.t_min_shift.to_vec()),
                "t_max_shift": f.as_ref().map(|s| s.t_max_shift.to_vec()),
            })).collect::<Vec<_>>(),
        });
    }
    let nearest_gridded: Vec<usize> = {
        let centroids = upstream_sim::terrain::unit_centroids(&labels, label_grid.cols, units);
        (0..units)
            .map(|u| {
                if !reanalysis_only[u] {
                    return Ok(u);
                }
                let (r, c) = centroids[u];
                (0..units)
                    .filter(|&v| !reanalysis_only[v])
                    .min_by(|&a, &b| {
                        let d = |v: usize| (centroids[v].0 - r).hypot(centroids[v].1 - c);
                        d(a).total_cmp(&d(b))
                    })
                    .ok_or("no unit has gridded data".to_string())
            })
            .collect::<Result<_, String>>()?
    };
    if reanalysis_only.iter().any(|&r| r) {
        println!(
            "{} of {units} units below {:.0} % gridded coverage use the scaled reanalysis on every day",
            reanalysis_only.iter().filter(|&&r| r).count(),
            reanalysis_below * 100.0
        );
    }
    let second_units: Vec<usize> = (0..units).filter(|&u| source_of[u] == Some(1)).collect();
    if !second_units.is_empty() {
        println!(
            "{} units take the second gridded source ({})",
            second_units.len(),
            sources[1].dir
        );
    }

    // Reanalysis nodes: daily weather per node, then per unit.
    let r_header: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(format!("{reanalysis}/era5land.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let first_hour = r_header["first_hour_utc"]
        .as_str()
        .ok_or("era5land.json: first_hour_utc")?;
    if !first_hour.ends_with("T00") {
        return Err(format!(
            "reanalysis must start at 00 UTC, starts {first_hour}"
        ));
    }
    let r_first_day = parse_date(first_hour)?;
    let nodes = r_header["nodes"]
        .as_array()
        .ok_or("era5land.json: nodes")?
        .len();
    // Per node and day: the daily weather of the UTC day and, for `--rain-day-start`, the
    // reanalysis precipitation of the gridded day (from its start hour, CET = UTC + 1) and of its
    // part after midnight CET.
    let mut node_split: Vec<Vec<(f32, f32)>> = Vec::with_capacity(nodes);
    let node_days: Vec<Vec<DailyWeather>> = (0..nodes)
        .map(|i| {
            read_f32(&format!("{reanalysis}/node_{i}.bin")).map(|h| {
                if rain_day_start > 0 {
                    node_split.push(climate::split_rain_days(&h, rain_day_start - 1, 23));
                }
                climate::daily_from_hourly(&h)
            })
        })
        .collect::<Result<_, _>>()?;
    let r_index = read_u32_index(&format!("{reanalysis}/index.bin"))?;
    let r_weights = forcing::unit_weights(&labels, &r_index, units);
    let r_coverage = forcing::indexed_share(&labels, &r_index, units);
    forcing::check_coverage(&r_coverage, min_coverage, "reanalysis nodes")?;
    let r_days = node_days.iter().map(Vec::len).min().unwrap_or(0);
    let reanalysis_unit = |u: usize, k: usize| -> DailyWeather {
        let mut w = DailyWeather::default();
        for &(n, share) in &r_weights[u] {
            let d = &node_days[n][k];
            w.precipitation_mm += share * d.precipitation_mm;
            w.t_min_c += share * d.t_min_c;
            w.t_max_c += share * d.t_max_c;
            w.vapour_pressure_kpa += share * d.vapour_pressure_kpa;
            w.solar_radiation_mj += share * d.solar_radiation_mj;
            w.wind_2m_ms += share * d.wind_2m_ms;
            w.pressure_kpa += share * d.pressure_kpa;
        }
        w
    };

    // Fit the monthly scaling per unit on the overlap.
    let year = |day: i64| civil_from_days(day).0;
    let month = |day: i64| civil_from_days(day).1 as u8;
    let in_years = |day: i64, a: i32, b: i32| (a as i64..=b as i64).contains(&year(day));
    let fitted: Vec<Option<LinearScaling>> = (0..units)
        .map(|u| {
            if reanalysis_only[u] {
                return None;
            }
            let (mut model, mut reference, mut months) = (Vec::new(), Vec::new(), Vec::new());
            for k in 0..r_days {
                let day = r_first_day + k as i64;
                if let (true, Some(s)) = (in_years(day, o0, o1), station.get(&day)) {
                    let [p, lo, hi, ..] = s[u];
                    if !(p.is_finite() && lo.is_finite() && hi.is_finite()) {
                        continue;
                    }
                    model.push(reanalysis_unit(u, k));
                    reference.push(DailyWeather {
                        precipitation_mm: p,
                        t_min_c: lo,
                        t_max_c: hi,
                        ..Default::default()
                    });
                    months.push(month(day));
                }
            }
            Some(LinearScaling::fit(&model, &reference, &months))
        })
        .collect();
    let mut scaling: Vec<LinearScaling> = nearest_gridded
        .iter()
        .map(|&v| fitted[v].clone().expect("gridded units are fitted"))
        .collect();
    if let Some(e) = &elevation {
        // Elevation of every unit above its reanalysis nodes; the shift of a unit holds this difference.
        let node_elevation: Vec<f64> = node_days
            .iter()
            .map(|d| {
                let mean = |f: &dyn Fn(&DailyWeather) -> f64| {
                    d.iter().map(f).sum::<f64>() / d.len().max(1) as f64
                };
                let t = mean(&|w| 0.5 * (w.t_min_c + w.t_max_c));
                climate::elevation_from_pressure(mean(&|w| w.pressure_kpa), t)
            })
            .collect();
        let above = |u: usize| {
            let nodes: f64 = r_weights[u]
                .iter()
                .map(|&(n, share)| share * node_elevation[n])
                .sum();
            e.unit[u] - nodes
        };
        for u in (0..units).filter(|&u| reanalysis_only[u]) {
            let v = nearest_gridded[u];
            let source = source_of[v].expect("a gridded unit has a source");
            let by_month = gradients[source].at(centroids_km[v]);
            let rise = above(u) - above(v);
            for (m, g) in by_month.iter().enumerate() {
                scaling[u].t_min_shift[m] += g[0] * rise;
                scaling[u].t_max_shift[m] += g[1] * rise;
            }
        }
    }

    // Assemble the package and the check statistics.
    let last_day = *g_dates.last().ok_or("no gridded dates")?;
    let days: Vec<i64> = (r_first_day..=last_day.min(r_first_day + r_days as i64 - 1)).collect();
    let mut values: Vec<f32> = Vec::with_capacity(days.len() * units * VARIABLES.len());
    let mut first_station_day = None;
    // Check statistics over the units with gridded data.
    let gridded_area: f64 = (0..units)
        .filter(|&u| source_of[u] == Some(0))
        .map(|u| area[u])
        .sum();
    let (mut check_s, mut check_r) = (Vec::new(), Vec::new());
    let mut tmax_diff = (0.0, 0usize);
    // Precipitation of the gridded day before that falls on this calendar day, mm per unit.
    let mut carry = vec![0.0; units];
    let mut moved = (0.0, 0.0);
    for (k, &day) in days.iter().enumerate() {
        let s = station.get(&day);
        if g_dates.binary_search(&day).is_ok() && first_station_day.is_none() {
            first_station_day = Some(day);
        }
        let (mut cs, mut cr) = (0.0, 0.0);
        for u in 0..units {
            let r = reanalysis_unit(u, k);
            let scaled = scaling[u].apply(&r, month(day));
            let v = s
                .filter(|_| !reanalysis_only[u])
                .map(|v| v[u])
                .filter(|v| v[..3].iter().all(|x| x.is_finite()));
            let (p, lo, hi) = v.map_or(
                (scaled.precipitation_mm, scaled.t_min_c, scaled.t_max_c),
                |v| (v[0], v[1], v[2]),
            );
            let p = if rain_day_start > 0 {
                // Share of the gridded day after midnight by the reanalysis hours; on a day the
                // reanalysis keeps dry, the share of the hours.
                let tail = match v {
                    Some(_) => {
                        let (mut whole, mut late) = (0.0, 0.0);
                        for &(n, share) in &r_weights[u] {
                            let (a, b) = node_split[n].get(k).copied().unwrap_or((0.0, 0.0));
                            whole += share * f64::from(a);
                            late += share * f64::from(b);
                        }
                        let f = if whole > 0.1 {
                            (late / whole).clamp(0.0, 1.0)
                        } else {
                            (24 - rain_day_start) as f64 / 24.0
                        };
                        f * p
                    }
                    None => 0.0,
                };
                moved.0 += tail * area[u];
                moved.1 += p * area[u];
                let out = p - tail + carry[u];
                carry[u] = tail;
                out
            } else {
                p
            };
            // Humidity and radiation of the gridded source where it has them, else the reanalysis.
            let ea = v
                .filter(|v| v[3].is_finite())
                .map_or(r.vapour_pressure_kpa, |v| {
                    forcing::vapour_pressure_from_relative_humidity(v[3], lo, hi)
                });
            let rs = v
                .filter(|v| v[4].is_finite())
                .map_or(r.solar_radiation_mj, |v| {
                    forcing::radiation_mj_from_mean_flux(v[4])
                });
            values.extend([p, lo, hi, ea, rs, r.wind_2m_ms].map(|v| v as f32));
            if let (true, Some(v), Some(0)) = (in_years(day, c0, c1), v, source_of[u]) {
                cs += area[u] / gridded_area * v[0];
                cr += area[u] / gridded_area * scaled.precipitation_mm;
                tmax_diff.0 += area[u] / gridded_area * (scaled.t_max_c - v[2]);
            }
        }
        if in_years(day, c0, c1) && s.is_some() && g_dates.binary_search(&day).is_ok() {
            check_s.push(cs);
            check_r.push(cr);
            tmax_diff.1 += 1;
        }
    }

    if let Some(i) = values.iter().position(|v| !v.is_finite()) {
        let (day, rest) = (i / (units * VARIABLES.len()), i % (units * VARIABLES.len()));
        return Err(format!(
            "non-finite {} for unit {} on {}: the forcing package is not written",
            VARIABLES[rest % VARIABLES.len()],
            rest / VARIABLES.len(),
            format_date(days[day])
        ));
    }
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    fs::write(format!("{out}/forcing.bin"), bytes).map_err(|e| e.to_string())?;
    let dates: String = days.iter().map(|&d| format_date(d) + "\n").collect();
    fs::write(format!("{out}/dates.txt"), dates).map_err(|e| e.to_string())?;

    let sum = |v: &[f64]| v.iter().sum::<f64>();
    let bias = 100.0 * (sum(&check_r) / sum(&check_s) - 1.0);
    let r = upstream_sim::metrics::kge(&check_r, &check_s).r;
    let monthly = |v: &[f64]| v.chunks(30).map(|c| c.iter().sum()).collect::<Vec<f64>>();
    let r_month = upstream_sim::metrics::kge(&monthly(&check_r), &monthly(&check_s)).r;
    let meta = serde_json::json!({
        "days": days.len(),
        "units": units,
        "variables": VARIABLES,
        "first_date": format_date(days[0]),
        "last_date": format_date(*days.last().unwrap_or(&days[0])),
        "gridded_from": first_station_day.map(format_date),
        "overlap_years": [o0, o1],
        "check_years": [c0, c1],
        "check_precipitation_bias_pct": bias,
        "check_precipitation_daily_r": r,
        "check_precipitation_30day_r": r_month,
        "rain_day_start_cet": rain_day_start,
        "rain_day_moved_share": if moved.1 > 0.0 { moved.0 / moved.1 } else { 0.0 },
        "min_coverage": min_coverage,
        "gridded_coverage": g_coverage,
        "reanalysis_coverage": r_coverage,
        "reanalysis_units": (0..units).filter(|&u| reanalysis_only[u]).collect::<Vec<_>>(),
        "reanalysis_scaling_from": nearest_gridded,
        "check_tmax_bias_c": tmax_diff.0 / tmax_diff.1.max(1) as f64,
        // Cells without a value (the national grid ends at the border) are skipped and the unit
        // mean renormalised; packages without this key were built with NaN units (read as no
        // precipitation) and are rebuilt by the pipeline.
        "aggregation": "skip-missing-cells",
        // Mean elevation of the covered cells of the units' source, m (null: scaled reanalysis); the key is
        // missing in packages whose temperatures were not moved to the elevation of the unit.
        "covered_elevation_m": elevation.as_ref().map(|e| {
            (0..units).map(|u| source_of[u].map(|k| e.covered[k][u])).collect::<Vec<_>>()
        }),
        "second_gridded_units": second_units,
        "second_gridded_matching": matching,
        "second_gridded": sources.get(1).map(|s| s.dir.clone()),
        "sources": {"precipitation_temperature": "gridded from gridded_from (the second gridded source for second_gridded_units), scaled reanalysis before and for reanalysis_units",
                    "humidity_radiation": "the second gridded source where it has them, else the reanalysis",
                    "wind": "reanalysis"},
    });
    // The unadjusted copy of an earlier package would make `homogenise` start from old data.
    let _ = fs::remove_file(format!("{out}/forcing-raw.bin"));
    fs::write(
        format!("{out}/forcing.json"),
        serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "{} days ({} to {}), {units} units; gridded data from {}",
        days.len(),
        format_date(days[0]),
        format_date(*days.last().unwrap_or(&days[0])),
        first_station_day.map_or("never".into(), format_date)
    );
    println!("{}", coverage_report(&g_coverage, &r_coverage));
    println!(
        "check {c0}-{c1}, scaled reanalysis vs gridded, catchment mean: precipitation bias {bias:.1} %, daily r {r:.3}, 30-day r {r_month:.3}, t_max bias {:.2} C",
        tmax_diff.0 / tmax_diff.1.max(1) as f64
    );
    Ok(())
}

/// Share of a unit's area in each of two gridded sources from which it counts as a border unit for
/// the matching of the second to the first (`--gridded-2-match-km`).
const BORDER_SHARE: f64 = 0.1;

/// A gridded station dataset exported per cell (`export_spartacus.py`, `export_hyras.py`): its
/// cells mapped to the units, and its year folders.
struct GriddedSource {
    dir: String,
    cells: usize,
    weights: forcing::Weights,
    /// Share of every unit's area inside the dataset's cells.
    indexed: Vec<f64>,
    chunks: Vec<String>,
}

impl GriddedSource {
    fn open(dir: &str, labels: &[usize], units: usize) -> Result<Self, String> {
        let header = ["spartacus.json", "hyras.json"]
            .iter()
            .map(|h| format!("{dir}/{h}"))
            .find(|p| std::path::Path::new(p).exists())
            .ok_or(format!("{dir}: no spartacus.json or hyras.json"))?;
        let h: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&header).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        let cells = (h["ny"].as_u64().unwrap_or(0) * h["nx"].as_u64().unwrap_or(0)) as usize;
        let index = read_u32_index(&format!("{dir}/index.bin"))?;
        // One cube, or one folder per year (`years.txt`).
        let chunks = match fs::read_to_string(format!("{dir}/years.txt")) {
            Ok(text) => text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|y| format!("{dir}/{}", y.trim()))
                .collect(),
            Err(_) => vec![dir.to_string()],
        };
        Ok(Self {
            dir: dir.to_string(),
            cells,
            weights: forcing::unit_weights(labels, &index, units),
            indexed: forcing::indexed_share(labels, &index, units),
            chunks,
        })
    }
}

/// Covered share from which a unit counts as complete.
const COMPLETE_SHARE: f64 = 0.99;

/// Mean elevation of every unit and, per gridded source, of its cells that the source covers, m.
struct Elevation {
    unit: Vec<f64>,
    covered: Vec<Vec<f64>>,
}

impl Elevation {
    fn read(
        prefix: &str,
        labels: &[usize],
        units: usize,
        sources: &[GriddedSource],
    ) -> Result<Self, String> {
        let dem = read_f32(&format!("{prefix}.bin"))?;
        if dem.len() != labels.len() {
            return Err(format!("{prefix}: another grid than the units"));
        }
        let covered = sources
            .iter()
            .map(|s| {
                let index = read_u32_index(&format!("{}/index.bin", s.dir))?;
                let inside = |(&l, c): (&usize, &Option<usize>)| match c {
                    Some(_) => l,
                    None => usize::MAX,
                };
                let part: Vec<usize> = labels.iter().zip(&index).map(inside).collect();
                Ok(forcing::unit_mean(&part, &dem, units))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            unit: forcing::unit_mean(labels, &dem, units),
            covered,
        })
    }
}

/// Monthly mean temperatures of the complete units of a source, for the gradient with elevation anywhere.
struct Gradients {
    sites: Vec<climate::Site>,
    /// Per month: minimum and maximum temperature of every site.
    means: Vec<[Vec<f64>; 2]>,
}

impl Gradients {
    fn of(
        station: &BTreeMap<i64, Vec<[f64; 5]>>,
        complete: impl Fn(usize) -> bool,
        centroids_km: &[(f64, f64)],
        elevation_m: &[f64],
        in_years: impl Fn(i64) -> bool,
    ) -> Self {
        let chosen: Vec<usize> = (0..elevation_m.len()).filter(|&u| complete(u)).collect();
        let mut sums = vec![[vec![0.0; chosen.len()], vec![0.0; chosen.len()]]; 12];
        let mut count = vec![vec![0.0; chosen.len()]; 12];
        for (&day, row) in station.iter().filter(|(day, _)| in_years(**day)) {
            let m = civil_from_days(day).1 as usize - 1;
            for (i, &u) in chosen.iter().enumerate() {
                if row[u][1].is_finite() && row[u][2].is_finite() {
                    sums[m][0][i] += row[u][1];
                    sums[m][1][i] += row[u][2];
                    count[m][i] += 1.0;
                }
            }
        }
        for (s, c) in sums.iter_mut().zip(&count) {
            for v in s.iter_mut() {
                v.iter_mut().zip(c).for_each(|(x, n)| *x /= n);
            }
        }
        let site = |&u: &usize| climate::Site {
            centre_km: centroids_km[u],
            elevation_m: elevation_m[u],
        };
        Self {
            sites: chosen.iter().map(site).collect(),
            means: sums,
        }
    }

    /// Gradient of minimum and maximum temperature around a place per month, K per m.
    fn at(&self, centre_km: (f64, f64)) -> [[f64; 2]; 12] {
        std::array::from_fn(|m| {
            [0, 1].map(|j| climate::elevation_gradient(&self.sites, &self.means[m][j], centre_km))
        })
    }
}

/// One line per data set: the coverage range over the units, and every unit below 100 %.
fn coverage_report(gridded: &[f64], reanalysis: &[f64]) -> String {
    let describe = |name: &str, c: &[f64]| {
        let low: Vec<String> = c
            .iter()
            .enumerate()
            .filter(|&(_, &v)| v < 1.0 - 1e-9)
            .map(|(u, v)| format!("{u}: {:.1} %", 100.0 * v))
            .collect();
        let min = c.iter().copied().fold(1.0, f64::min);
        format!(
            "coverage {name}: minimum {:.1} %, {} of {} units below 100 %{}{}",
            100.0 * min,
            low.len(),
            c.len(),
            if low.is_empty() {
                ""
            } else {
                " (unit: coverage) "
            },
            low.join(", ")
        )
    };
    format!(
        "{}\n{}",
        describe("gridded", gridded),
        describe("reanalysis", reanalysis)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_report_lists_units_below_full_coverage() {
        let r = coverage_report(&[1.0, 0.25], &[1.0, 1.0]);
        assert!(
            r.contains("1: 25.0 %") && r.contains("minimum 25.0 %"),
            "{r}"
        );
        assert!(
            r.contains("coverage reanalysis: minimum 100.0 %, 0 of 2"),
            "{r}"
        );
    }

    #[test]
    fn civil_day_round_trip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(
            days_from_civil(2000, 3, 1) - days_from_civil(2000, 2, 28),
            2
        );
        for z in [-10_000, -1, 0, 59, 11_016, 20_000] {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
        }
        assert_eq!(
            format_date(parse_date("1950-01-02T00").unwrap()),
            "1950-01-02"
        );
    }
}
