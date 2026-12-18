//! Rain intensity: the daily-to-hourly cascade (`upstream_sim::rain_cascade`,
//! `docs/modules/subdaily.md`).
//!
//! - `upstream-cli rain cascade-fit --dir DIR --stations ID,ID --out TOML [--first Y --last Y]`
//!   fits the cascade from the hourly station files `rr-<id>-*.csv` of GeoSphere Austria
//!   (Stationsdaten-v2 1 h, columns time, station, rr, rr_flag; times in UTC) and writes the table.
//! - `upstream-cli rain cascade-check --dir DIR --stations ID,ID --params TOML [--realisations N]`
//!   disaggregates the observed daily totals of the stations and compares the hourly statistics
//!   (share of the wettest hour, wet hours, annual maximum hour, 99th percentile of wet hours) with
//!   the observed ones.
//! - `upstream-cli rain coherence --dir DIR --stations ID:LAT:LON,... [--min-mm 10] [--params TOML
//!   [--realisations 4] [--fit 1]]` compares the hours of heavy days between stations: the mean
//!   correlation of the hours by distance class, and the lag of the peak of the cross-correlation
//!   between west and east stations against their distance (the speed at which the storms travel
//!   east). With `--params` the cascade draws the hours of the stations from their observed daily
//!   totals (with the storm field of the table at the stations' places,
//!   `upstream_sim::storm_field`) and the same numbers are printed beside the observed ones; with
//!   `--fit 1` the field is fitted per season first: the speed from the observed lag, length and
//!   nugget by a grid search on the class means.
//! - `upstream-cli rain intensity-table UNITS_DIR FORCING_DIR --params TOML --out CSV [--first Y
//!   --last Y] [--seed N]` draws the hours of every unit's daily precipitation as the game does
//!   (the table's storm field at the units' centroids, or its shared storms) and writes, per unit and day of April to November
//!   with at least 10 mm in the last three days, the largest mean intensity over 1, 2, 3, 6, 12,
//!   24, 48 and 72 hours ending on that day (mm/h), the precipitation of the day and of the two
//!   days before, the mean air
//!   temperature: the table for fitting rainfall thresholds of debris flows
//!   (`docs/modules/hazards.md`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use upstream_sim::rain_cascade::{CascadeParams, HourlyStats, Rng, SplitTables, hourly_stats};
use upstream_sim::storm_field::StormField;

use crate::Options;

pub fn run(args: &[String]) -> Result<(), String> {
    let (sub, rest) = args
        .split_first()
        .ok_or("rain needs a step: cascade-fit, cascade-check or coherence")?;
    if sub == "intensity-table" {
        return intensity_table(rest);
    }
    let options = Options::parse(rest)?;
    match sub.as_str() {
        "cascade-fit" => fit(&options),
        "cascade-check" => check(&options),
        "coherence" => coherence(&options),
        other => Err(format!("unknown rain step {other}")),
    }
}

/// Days of a station: (year, day of year, 24 hours or `None` if an hour is missing).
type StationDays = Vec<(i32, u32, Option<[f64; 24]>)>;

/// Reads the hourly files of a station (all `rr-<id>-*.csv` in `dir`) into complete UTC days.
fn read_station(dir: &Path, id: &str, first: i32, last: i32) -> Result<StationDays, String> {
    let mut hours: BTreeMap<(i32, u32), [Option<f64>; 24]> = BTreeMap::new();
    let prefix = format!("rr-{id}-");
    let mut files: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".csv"))
        })
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("no files rr-{id}-*.csv in {}", dir.display()));
    }
    for f in files {
        let text = fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        for line in text.lines().skip(1) {
            let cols: Vec<&str> = line.split(',').collect();
            if cols.len() < 3 {
                continue;
            }
            // 2008-01-01T01:00+00:00
            let t = cols[0];
            let (Ok(y), Ok(m), Ok(d), Ok(h)) = (
                t.get(0..4).unwrap_or("").parse::<i32>(),
                t.get(5..7).unwrap_or("").parse::<u32>(),
                t.get(8..10).unwrap_or("").parse::<u32>(),
                t.get(11..13).unwrap_or("").parse::<usize>(),
            ) else {
                continue;
            };
            if y < first || y > last || h > 23 {
                continue;
            }
            let doy = day_of_year(y, m, d);
            let v = cols[2].trim().parse::<f64>().ok().filter(|x| *x >= 0.0);
            hours.entry((y, doy)).or_insert([None; 24])[h] = v;
        }
    }
    Ok(hours
        .into_iter()
        .map(|((y, doy), h)| {
            let complete = h.iter().all(Option::is_some);
            let day = complete.then(|| {
                let mut a = [0.0; 24];
                for (x, v) in a.iter_mut().zip(h) {
                    *x = v.unwrap_or(0.0);
                }
                a
            });
            (y, doy, day)
        })
        .collect())
}

fn day_of_year(y: i32, m: u32, d: u32) -> u32 {
    const CUM: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    CUM[(m.clamp(1, 12) - 1) as usize] + d + u32::from(leap && m > 2)
}

fn stations(options: &Options) -> Result<Vec<String>, String> {
    let list: String = options.get("stations", String::new())?;
    let v: Vec<String> = list
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if v.is_empty() {
        return Err("--stations ID,ID is needed".into());
    }
    Ok(v)
}

fn fit(options: &Options) -> Result<(), String> {
    let dir: String = options.get("dir", String::new())?;
    let out: String = options.get("out", String::new())?;
    let (first, last): (i32, i32) = (options.get("first", 2008)?, options.get("last", 2023)?);
    let ids = stations(options)?;
    let mut days: Vec<(u32, Option<[f64; 24]>)> = Vec::new();
    for id in &ids {
        let st = read_station(Path::new(&dir), id, first, last)?;
        let complete = st.iter().filter(|d| d.2.is_some()).count();
        println!("station {id}: {} days, {complete} complete", st.len());
        days.extend(st.into_iter().map(|(_, doy, h)| (doy, h)));
        // A gap between stations: the neighbours of the first day of the next are unknown.
        days.push((1, None));
    }
    let p = CascadeParams::fit(&days);
    let header = format!(
        "# Daily-to-hourly rain cascade (upstream_sim::rain_cascade), fitted by\n# `upstream-cli rain cascade-fit` from GeoSphere Austria, Stationsdaten-v2 (1 h),\n# https://doi.org/10.60669/9bdm-yq93, CC BY 4.0; stations {}, {first} to {last}, complete UTC days.\n# Levels: 24 h -> 8 + 16, 16 -> 8 + 8, 8 -> 4 + 4, 4 -> 2 + 2, 2 -> 1 + 1; season 0 winter (Oct-Mar),\n# 1 summer (Apr-Sep); position 0 isolated, 1 starting, 2 enclosed, 3 ending; volume 0 to 3: quartile\n# class among the wet boxes of the level (bounds_mm).\n",
        ids.join(", ")
    );
    fs::write(&out, p.to_toml(&header)).map_err(|e| format!("{out}: {e}"))?;
    println!("wrote {out}");
    Ok(())
}

fn print_stats(label: &str, s: &HourlyStats) {
    println!(
        "  {label:<10} wettest-hour share {:.3}, wet hours {:.2}, annual max hour {:.1} mm, p99 of wet hours {:.2} mm ({} wet days)",
        s.max_share, s.wet_hours, s.annual_max_mm, s.p99_mm, s.days
    );
}

fn check(options: &Options) -> Result<(), String> {
    let dir: String = options.get("dir", String::new())?;
    let params: String = options.get("params", String::new())?;
    let n: usize = options.get("realisations", 20)?;
    let (first, last): (i32, i32) = (options.get("first", 2008)?, options.get("last", 2023)?);
    let p = CascadeParams::from_toml(
        &fs::read_to_string(&params).map_err(|e| format!("{params}: {e}"))?,
    )?;
    let ids = stations(options)?;
    let mut rel = [0.0f64; 4];
    for id in &ids {
        let st = read_station(Path::new(&dir), id, first, last)?;
        let observed: Vec<(i32, [f64; 24])> = st
            .iter()
            .filter_map(|(y, _, h)| h.map(|h| (*y, h)))
            .collect();
        let obs = hourly_stats(&observed);
        let mut sims = Vec::new();
        for r in 0..n {
            let mut rng = Rng::new(0xC0FFEE ^ (r as u64) << 20 ^ id.parse::<u64>().unwrap_or(0));
            let mut prev = [0.0; 24];
            let mut out: Vec<(i32, [f64; 24])> = Vec::with_capacity(observed.len());
            for (i, (y, doy, h)) in st.iter().enumerate() {
                let Some(h) = h else {
                    prev = [0.0; 24];
                    continue;
                };
                let total: f64 = h.iter().sum();
                let next_wet = st
                    .get(i + 1)
                    .and_then(|d| d.2)
                    .is_some_and(|n| n.iter().sum::<f64>() > 0.05);
                let d = p.disaggregate(total, *doy, &prev, next_wet, &mut rng);
                out.push((*y, d));
                prev = d;
            }
            sims.push(hourly_stats(&out));
        }
        let mean = |f: fn(&HourlyStats) -> f64| sims.iter().map(f).sum::<f64>() / n as f64;
        let sim = HourlyStats {
            max_share: mean(|s| s.max_share),
            wet_hours: mean(|s| s.wet_hours),
            annual_max_mm: mean(|s| s.annual_max_mm),
            p99_mm: mean(|s| s.p99_mm),
            days: sims.first().map_or(0, |s| s.days),
        };
        println!("station {id}:");
        print_stats("observed", &obs);
        print_stats("cascade", &sim);
        for (k, (o, s)) in [
            (obs.max_share, sim.max_share),
            (obs.wet_hours, sim.wet_hours),
            (obs.annual_max_mm, sim.annual_max_mm),
            (obs.p99_mm, sim.p99_mm),
        ]
        .into_iter()
        .enumerate()
        {
            rel[k] += (s - o) / o.max(1e-9) / ids.len() as f64;
        }
    }
    println!(
        "mean relative error: wettest-hour share {:+.1} %, wet hours {:+.1} %, annual max hour {:+.1} %, p99 {:+.1} %",
        100.0 * rel[0],
        100.0 * rel[1],
        100.0 * rel[2],
        100.0 * rel[3]
    );
    Ok(())
}

/// Correlation of two slices of equal length (0 when one is constant).
fn slice_correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len()) as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        ab += (x - ma) * (y - mb);
        aa += (x - ma).powi(2);
        bb += (y - mb).powi(2);
    }
    if aa > 0.0 && bb > 0.0 {
        ab / (aa * bb).sqrt()
    } else {
        0.0
    }
}

/// Correlation of two series of equal length.
fn correlation(a: &[f64; 24], b: &[f64; 24]) -> f64 {
    let mean = |v: &[f64; 24]| v.iter().sum::<f64>() / 24.0;
    let (ma, mb) = (mean(a), mean(b));
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        ab += (x - ma) * (y - mb);
        aa += (x - ma).powi(2);
        bb += (y - mb).powi(2);
    }
    if aa > 0.0 && bb > 0.0 {
        ab / (aa * bb).sqrt()
    } else {
        0.0
    }
}

/// A station of the coherence check: its place (km, x towards the east) and its complete days.
struct Site {
    x_km: f64,
    y_km: f64,
    days: BTreeMap<(i32, u32), [f64; 24]>,
}

/// The day after `(year, day of year)`.
fn day_after(d: (i32, u32)) -> (i32, u32) {
    let leap = d.0 % 4 == 0 && (d.0 % 100 != 0 || d.0 % 400 == 0);
    if d.1 < if leap { 366 } else { 365 } {
        (d.0, d.1 + 1)
    } else {
        (d.0 + 1, 1)
    }
}

/// Distance classes of the coherence check, km.
const CLASSES_KM: [f64; 6] = [10.0, 20.0, 30.0, 40.0, 60.0, 100.0];
/// Pairs at least this far apart from west to east enter the lag of the cross-correlation, km.
const LAG_MIN_KM: f64 = 40.0;
/// Lags of the cross-correlation, hours either way.
const MAX_LAG: usize = 6;

/// Largest speed of the storm field the fit takes from the observed lag, km/h: a bound on a lag
/// too small to measure (one hour over 200 km; the fit of 2026-12-18 measured 67 and 132 km/h).
const MAX_SPEED_KMH: f64 = 200.0;

/// Eastward speed of the storm field from the observed slope of the lag on the west-east
/// distance (h/km), and a note when the slope gives none: no eastward lag (zero, negative or
/// undefined slope) leaves a standing field, a slope of less than one hour per `MAX_SPEED_KMH`
/// km the largest speed.
fn speed_from_lag(slope_h_km: f64) -> (f64, Option<String>) {
    if slope_h_km.is_nan() || slope_h_km <= 0.0 {
        return (
            0.0,
            Some(format!(
                "no eastward lag observed (slope {slope_h_km} h/km): standing field, speed 0"
            )),
        );
    }
    let v = (1.0 / slope_h_km).round();
    if v > MAX_SPEED_KMH {
        return (
            MAX_SPEED_KMH,
            Some(format!(
                "observed lag {slope_h_km} h/km gives {v} km/h: limited to {MAX_SPEED_KMH} km/h"
            )),
        );
    }
    (v, None)
}

/// What the coherence check measures for one season: per distance class the pairs, their mean
/// distance, the days and the mean over the pairs of the mean correlation of the hours on days
/// with at least `min_mm` at both stations; per west-east pair the distance and the lag of the
/// peak of the mean cross-correlation (hours, positive when the eastern station is later); the
/// slope of the lag over the distance (h/km, through the origin).
#[derive(Clone, Debug, Default)]
struct Coherence {
    pairs: Vec<usize>,
    km: Vec<f64>,
    days: Vec<usize>,
    r: Vec<f64>,
    lags: Vec<(f64, f64)>,
    slope_h_km: f64,
}

impl Coherence {
    fn class_r(&self, c: usize) -> Option<f64> {
        (self.pairs[c] > 0).then(|| self.r[c] / self.pairs[c] as f64)
    }
}

/// [`Coherence`] of the hours `hours(site, day)` on the days on which the observed totals of both
/// stations of a pair reach `min_mm`, in `season`.
fn measure(
    sites: &[Site],
    hours: &dyn Fn(usize, (i32, u32)) -> Option<[f64; 24]>,
    min_mm: f64,
    season: usize,
) -> Coherence {
    let n = CLASSES_KM.len();
    let mut c = Coherence {
        pairs: vec![0; n],
        km: vec![0.0; n],
        days: vec![0; n],
        r: vec![0.0; n],
        ..Coherence::default()
    };
    let heavy = |i: usize, d: &(i32, u32)| {
        sites[i]
            .days
            .get(d)
            .is_some_and(|h| h.iter().sum::<f64>() >= min_mm)
    };
    for i in 0..sites.len() {
        for j in i + 1..sites.len() {
            let (a, b) = (&sites[i], &sites[j]);
            let (dx, dy) = (b.x_km - a.x_km, b.y_km - a.y_km);
            let km = dx.hypot(dy);
            let common: Vec<(i32, u32)> = a
                .days
                .keys()
                .filter(|d| upstream_sim::rain_cascade::season_of(d.1) == season)
                .filter(|d| heavy(i, d) && heavy(j, d))
                .copied()
                .collect();
            if let Some(class) = CLASSES_KM.iter().position(|x| km <= *x) {
                let r: Vec<f64> = common
                    .iter()
                    .filter_map(|d| Some(correlation(&hours(i, *d)?, &hours(j, *d)?)))
                    .collect();
                if r.len() >= 15 {
                    c.pairs[class] += 1;
                    c.days[class] += r.len();
                    c.r[class] += r.iter().sum::<f64>() / r.len() as f64;
                    c.km[class] += km;
                }
            }
            if dx.abs() < LAG_MIN_KM {
                continue;
            }
            // West and east station: the hours of the day, the eastern ones shifted by the lag
            // (the overlap of the two days only, so that the totals of the neighbouring days,
            // which the cascade takes as given, do not enter).
            let (w, e) = if dx > 0.0 { (i, j) } else { (j, i) };
            let mut cc = [0.0; 2 * MAX_LAG + 1];
            let mut count = 0usize;
            for d in &common {
                let (Some(hw), Some(he)) = (hours(w, *d), hours(e, *d)) else {
                    continue;
                };
                for (k, slot) in cc.iter_mut().enumerate() {
                    let lag = k as isize - MAX_LAG as isize;
                    let (a, b) = if lag >= 0 {
                        (&hw[..24 - lag as usize], &he[lag as usize..])
                    } else {
                        (&hw[(-lag) as usize..], &he[..(24 + lag) as usize])
                    };
                    *slot += slice_correlation(a, b);
                }
                count += 1;
            }
            if count < 15 {
                continue;
            }
            let k = (0..cc.len())
                .max_by(|x, y| cc[*x].total_cmp(&cc[*y]))
                .unwrap_or(MAX_LAG);
            // Parabola through the peak and its neighbours.
            let off = if k > 0 && k + 1 < cc.len() {
                let den = cc[k - 1] - 2.0 * cc[k] + cc[k + 1];
                if den < 0.0 {
                    0.5 * (cc[k - 1] - cc[k + 1]) / den
                } else {
                    0.0
                }
            } else {
                0.0
            };
            c.lags.push((dx.abs(), k as f64 - MAX_LAG as f64 + off));
        }
    }
    let sxx: f64 = c.lags.iter().map(|(x, _)| x * x).sum();
    let sxy: f64 = c.lags.iter().map(|(x, l)| x * l).sum();
    c.slope_h_km = if sxx > 0.0 { sxy / sxx } else { 0.0 };
    c
}

/// Hours of every station's complete days drawn by the cascade from their observed totals, with
/// the field of `cascade` at the stations' places (or the units' own streams without it),
/// realisation `r`. The stations are units `0..`; the day count runs from the first day of the
/// record, the same for all stations.
fn simulate(
    sites: &[Site],
    cascade: &CascadeParams,
    tables: &SplitTables,
    r: u64,
) -> Vec<BTreeMap<(i32, u32), [f64; 24]>> {
    let first = sites
        .iter()
        .filter_map(|s| s.days.keys().next().copied())
        .min()
        .unwrap_or((2000, 1));
    let seed = 0x5707_0000_0000_0000 ^ r.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    sites
        .iter()
        .enumerate()
        .map(|(u, site)| {
            let point = cascade.storm.map(|f| f.point(site.x_km, site.y_km));
            let mut out = BTreeMap::new();
            let mut prev = [0.0; 24];
            let mut last: Option<(i32, u32)> = None;
            let mut day = first;
            let mut count = 1u64;
            for (d, h) in &site.days {
                while day < *d {
                    day = day_after(day);
                    count += 1;
                }
                if last.map(day_after) != Some(*d) {
                    prev = [0.0; 24];
                }
                let total: f64 = h.iter().sum();
                let s = upstream_sim::rain_cascade::season_of(d.1);
                let hours = match (cascade.storm, point) {
                    (Some(f), Some(p)) => {
                        cascade.disaggregate_field(total, d.1, &prev, false, tables, |l, hour| {
                            f.uniform(seed, p, u as u64, s, l, count, hour as u64)
                        })
                    }
                    _ => {
                        let mut rng = Rng::new(
                            seed ^ count.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                                ^ (u as u64).wrapping_mul(0xD1B5_4A32_D192_ED03),
                        );
                        cascade.disaggregate(total, d.1, &prev, false, &mut rng)
                    }
                };
                out.insert(*d, hours);
                prev = hours;
                last = Some(*d);
            }
            out
        })
        .collect()
}

/// [`measure`] of `realisations` simulations, averaged.
fn simulated(
    sites: &[Site],
    cascade: &CascadeParams,
    min_mm: f64,
    season: usize,
    realisations: u64,
) -> Coherence {
    let tables = SplitTables::new(cascade);
    let runs: Vec<Coherence> = (0..realisations)
        .map(|r| {
            let sim = simulate(sites, cascade, &tables, r);
            measure(sites, &|i, d| sim[i].get(&d).copied(), min_mm, season)
        })
        .collect();
    let mut c = runs[0].clone();
    let n = runs.len() as f64;
    for k in 0..CLASSES_KM.len() {
        c.r[k] = runs.iter().map(|x| x.r[k]).sum::<f64>() / n;
    }
    c.slope_h_km = runs.iter().map(|x| x.slope_h_km).sum::<f64>() / n;
    for (k, l) in c.lags.iter_mut().enumerate() {
        l.1 = runs.iter().map(|x| x.lags[k].1).sum::<f64>() / n;
    }
    c
}

/// Squared misfit of the class means of `sim` against `obs`.
fn misfit(obs: &Coherence, sim: &Coherence) -> f64 {
    (0..CLASSES_KM.len())
        .filter_map(|c| Some((obs.class_r(c)? - sim.class_r(c)?).powi(2)))
        .sum()
}

fn speed(slope_h_km: f64) -> String {
    match speed_from_lag(slope_h_km) {
        (v, None) => format!("{v:.0} km/h"),
        (v, Some(_)) if v > 0.0 => format!("above {v:.0} km/h"),
        _ => "none".into(),
    }
}

fn coherence(options: &Options) -> Result<(), String> {
    let dir: String = options.get("dir", String::new())?;
    let min_mm: f64 = options.get("min-mm", 10.0)?;
    let (first, last): (i32, i32) = (options.get("first", 2008)?, options.get("last", 2023)?);
    let realisations: u64 = options.get("realisations", 4)?;
    let mut sites = Vec::new();
    let mut coords = Vec::new();
    for item in stations(options)? {
        let parts: Vec<&str> = item.split(':').collect();
        let number = |k: usize| parts.get(k).and_then(|v| v.parse::<f64>().ok());
        let (Some(lat), Some(lon)) = (number(1), number(2)) else {
            return Err(format!("--stations ID:LAT:LON expected, got {item}"));
        };
        coords.push((lat, lon));
        let days: BTreeMap<(i32, u32), [f64; 24]> =
            read_station(Path::new(&dir), parts[0], first, last)?
                .into_iter()
                .filter_map(|(y, doy, h)| Some(((y, doy), h?)))
                .collect();
        sites.push(Site {
            x_km: 0.0,
            y_km: 0.0,
            days,
        });
    }
    // Plane coordinates around the mean latitude (km, x towards the east).
    let lat0 = coords.iter().map(|c| c.0).sum::<f64>() / coords.len().max(1) as f64;
    let km_per_degree = 111.2;
    for (s, (lat, lon)) in sites.iter_mut().zip(&coords) {
        s.x_km = lon * km_per_degree * lat0.to_radians().cos();
        s.y_km = lat * km_per_degree;
    }
    let params = options.0.get("params");
    let mut cascade = match params {
        Some(path) => CascadeParams::from_toml(
            &fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?,
        )?,
        None => CascadeParams::default(),
    };
    let fit_field = options.get("fit", 0)? == 1;
    if fit_field && params.is_none() {
        return Err("--fit 1 needs --params with the cascade table".into());
    }
    let mut fitted = cascade.storm.unwrap_or(StormField {
        length_km: [60.0; 2],
        nugget: [0.2; 2],
        speed_kmh: [0.0; 2],
    });
    let obs: Vec<Coherence> = [0, 1]
        .iter()
        .map(|&s| measure(&sites, &|i, d| sites[i].days.get(&d).copied(), min_mm, s))
        .collect();
    if fit_field {
        // The field of one season at a time, with common random numbers: the speed from the
        // observed lag, then length and nugget on the class means. (The speed cannot be fitted on
        // the simulated lag: the boxes of the cascade are fixed in the day, the finest branching
        // splits two hours, so a unit downstream of the storm does not draw its burst an hour
        // later; a grid of 0 to 150 km/h left the simulated lag below 0.003 h/km, observed 0.015.)
        let lengths = [
            40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 120.0, 135.0, 150.0, 175.0, 200.0,
        ];
        let nuggets = [0.0, 0.05, 0.1, 0.15, 0.2, 0.25, 0.3];
        for (s, o) in obs.iter().enumerate() {
            let (speed, note) = speed_from_lag(o.slope_h_km);
            if let Some(note) = note {
                println!("fit, season {s}: {note}");
            }
            fitted.speed_kmh[s] = speed;
            for &l in &lengths {
                StormField {
                    length_km: [l; 2],
                    nugget: [0.0; 2],
                    speed_kmh: [speed; 2],
                }
                .validate()?;
            }
            let mut best = (f64::INFINITY, fitted);
            for &l in &lengths {
                for &n in &nuggets {
                    let mut f = fitted;
                    f.length_km[s] = l;
                    f.nugget[s] = n;
                    let mut c = cascade.clone();
                    c.storm = Some(f);
                    let e = misfit(o, &simulated(&sites, &c, min_mm, s, realisations));
                    if e < best.0 {
                        best = (e, f);
                    }
                }
            }
            fitted = best.1;
            println!(
                "fit, season {s}: speed {} km/h, length {} km, nugget {}, misfit {:.4}",
                fitted.speed_kmh[s], fitted.length_km[s], fitted.nugget[s], best.0
            );
        }
        cascade.storm = Some(fitted);
        println!(
            "fitted storm field: length_km = [{}, {}], nugget = [{}, {}], speed_kmh = [{}, {}]",
            fitted.length_km[0],
            fitted.length_km[1],
            fitted.nugget[0],
            fitted.nugget[1],
            fitted.speed_kmh[0],
            fitted.speed_kmh[1]
        );
    }
    for (season, name) in [(1, "April to September"), (0, "October to March")] {
        let o = &obs[season];
        let sim = params.map(|_| simulated(&sites, &cascade, min_mm, season, realisations));
        println!("{name}, days with at least {min_mm} mm at both stations:");
        for (c, limit) in CLASSES_KM.iter().enumerate() {
            let Some(r) = o.class_r(c) else {
                continue;
            };
            let simulated = sim
                .as_ref()
                .and_then(|x| x.class_r(c))
                .map_or(String::new(), |x| format!(", cascade {x:.2}"));
            println!(
                "  up to {limit:>3.0} km: {} pairs (mean {:.0} km, {} days), mean correlation of the hours {r:.2}{simulated}",
                o.pairs[c],
                o.km[c] / o.pairs[c] as f64,
                o.days[c],
            );
        }
        let sim_lag = sim.as_ref().map_or(String::new(), |x| {
            format!(
                "; cascade {:.4} h/km ({})",
                x.slope_h_km,
                speed(x.slope_h_km)
            )
        });
        println!(
            "  lag of the cross-correlation, {} west-east pairs at least {LAG_MIN_KM} km apart: {:.4} h/km ({}){sim_lag}",
            o.lags.len(),
            o.slope_h_km,
            speed(o.slope_h_km)
        );
    }
    Ok(())
}

/// Durations of the intensity table, hours.
pub const DURATIONS_H: [usize; 8] = [1, 2, 3, 6, 12, 24, 48, 72];

/// Largest mean intensity (mm/h) over each of [`DURATIONS_H`] of the windows that end in the last
/// 24 hours of `hours` (the oldest hour first; at least 96 hours).
pub fn window_intensities(hours: &[f64]) -> [f64; 8] {
    let n = hours.len();
    let mut prefix = vec![0.0; n + 1];
    for (k, h) in hours.iter().enumerate() {
        prefix[k + 1] = prefix[k] + h;
    }
    let mut out = [0.0; 8];
    for (o, &d) in out.iter_mut().zip(&DURATIONS_H) {
        for end in (n - 24 + 1)..=n {
            if end >= d {
                *o = f64::max(*o, (prefix[end] - prefix[end - d]) / d as f64);
            }
        }
    }
    out
}

fn intensity_table(rest: &[String]) -> Result<(), String> {
    let (units_dir, rest) = rest
        .split_first()
        .ok_or("intensity-table needs UNITS_DIR")?;
    let (forcing_dir, rest) = rest
        .split_first()
        .ok_or("intensity-table needs FORCING_DIR")?;
    let options = Options::parse(rest)?;
    let params_path = options
        .0
        .get("params")
        .ok_or("intensity-table needs --params")?;
    let out = options.0.get("out").ok_or("intensity-table needs --out")?;
    let first: i32 = options.get("first", 1961)?;
    let last: i32 = options.get("last", 2023)?;
    let seed: u64 = options.get("seed", crate::HOURLY_SEED)?;
    let cascade = CascadeParams::from_toml(
        &fs::read_to_string(params_path).map_err(|e| format!("{params_path}: {e}"))?,
    )?;
    let rows = crate::read_csv(&format!("{units_dir}/units.csv"))?;
    let reaches: Vec<upstream_sim::river::Reach> = rows
        .iter()
        .map(|r| {
            let down: i64 = crate::field(r, "downstream")? as i64;
            Ok(upstream_sim::river::Reach {
                downstream: (down >= 0).then_some(down as usize),
                area_km2: crate::field(r, "area_km2")?,
                length_km: crate::field(r, "reach_length_km")?,
            })
        })
        .collect::<Result<_, String>>()?;
    let n = reaches.len();
    // The hours as the game draws them: the shared storms of the table or its storm field at the
    // units' centroids.
    let mut layer = upstream_sim::subdaily::SubdailyLayer::new(
        cascade.clone(),
        vec![true; n],
        vec![1.0; n],
        seed,
    );
    layer.streams = upstream_sim::subdaily::network_streams(&cascade, &reaches);
    if cascade.storm.is_some() {
        let grid = crate::RawGrid::read(&format!("{units_dir}/labels"))?;
        let labels: Vec<usize> =
            crate::forcing_cmd::read_u32_index(&format!("{units_dir}/labels.bin"))?
                .into_iter()
                .map(|l| l.unwrap_or(usize::MAX))
                .collect();
        layer.set_positions(grid.unit_positions_km(&labels, n));
    }
    let dates: Vec<String> = fs::read_to_string(format!("{forcing_dir}/dates.txt"))
        .map_err(|e| format!("{forcing_dir}/dates.txt: {e}"))?
        .lines()
        .map(str::to_string)
        .collect();
    let values = crate::read_f32(&format!("{forcing_dir}/forcing.bin"))?;
    let vars = crate::forcing_cmd::VARIABLES.len();
    if values.len() != dates.len() * n * vars {
        return Err(format!(
            "forcing.bin holds {} values, expected {} days x {n} units x {vars}",
            values.len(),
            dates.len()
        ));
    }
    let mut history: Vec<Vec<f64>> = vec![vec![0.0; 96]; n];
    let mut days_p: Vec<[f64; 3]> = vec![[0.0; 3]; n];
    let mut text = String::from("unit,date,p_mm,p_before_mm,p_before2_mm,t_c");
    for d in DURATIONS_H {
        text.push_str(&format!(",i{d}"));
    }
    text.push('\n');
    let mut written = 0usize;
    for (k, date) in dates.iter().enumerate() {
        let year: i32 = date[..4].parse().map_err(|_| format!("bad date {date}"))?;
        let month: u32 = date[5..7].parse().map_err(|_| format!("bad date {date}"))?;
        let day = upstream_sim::weather::calendar::parse_date(date)?;
        let (y0, _, _) = upstream_sim::weather::calendar::civil_from_days(day);
        let doy = (day - upstream_sim::weather::calendar::days_from_civil(y0, 1, 1) + 1) as u32;
        let day_p: Vec<f64> = (0..n)
            .map(|u| f64::from(values[(k * n + u) * vars]).max(0.0))
            .collect();
        layer.begin_day(&day_p, doy);
        for u in 0..n {
            let at = (k * n + u) * vars;
            let p = day_p[u];
            let t = 0.5 * (f64::from(values[at + 1]) + f64::from(values[at + 2]));
            let hours = layer.prev_hours(u);
            let dp = &mut days_p[u];
            dp.rotate_left(1);
            dp[2] = p;
            let h = &mut history[u];
            h.drain(..24);
            h.extend_from_slice(&hours);
            if !(first..=last).contains(&year) || !(4..=11).contains(&month) {
                continue;
            }
            let three: f64 = h[24..].iter().sum();
            if three < 10.0 {
                continue;
            }
            let i = window_intensities(h);
            text.push_str(&format!(
                "{u},{date},{p:.2},{:.2},{:.2},{t:.1}",
                dp[1], dp[0]
            ));
            for v in i {
                text.push_str(&format!(",{v:.3}"));
            }
            text.push('\n');
            written += 1;
        }
    }
    fs::write(out, text).map_err(|e| format!("{out}: {e}"))?;
    println!("{written} unit days written to {out}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speed_of_the_field_from_the_observed_lag() {
        assert_eq!(speed_from_lag(0.0149), (67.0, None));
        for slope in [0.0, -0.002, f64::NAN] {
            let (v, note) = speed_from_lag(slope);
            assert_eq!(v, 0.0);
            assert!(note.is_some());
        }
        let (v, note) = speed_from_lag(1e-7);
        assert_eq!(v, MAX_SPEED_KMH);
        assert!(note.is_some());
    }
}
