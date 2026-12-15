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
//! - `upstream-cli rain coherence --dir DIR --stations ID:LAT:LON,... [--min-mm 10]` compares the
//!   hours of heavy days between stations (correlation of the hourly shares by distance): how far
//!   neighbouring units share a storm (`storm_km2` of the cascade table).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use upstream_sim::rain_cascade::{CascadeParams, HourlyStats, Rng, hourly_stats};

use crate::Options;

pub fn run(args: &[String]) -> Result<(), String> {
    let (sub, rest) = args
        .split_first()
        .ok_or("rain needs a step: cascade-fit, cascade-check or coherence")?;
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

fn coherence(options: &Options) -> Result<(), String> {
    let dir: String = options.get("dir", String::new())?;
    let min_mm: f64 = options.get("min-mm", 10.0)?;
    let (first, last): (i32, i32) = (options.get("first", 2008)?, options.get("last", 2023)?);
    let mut sites = Vec::new();
    for item in stations(options)? {
        let parts: Vec<&str> = item.split(':').collect();
        let number = |k: usize| parts.get(k).and_then(|v| v.parse::<f64>().ok());
        let (Some(lat), Some(lon)) = (number(1), number(2)) else {
            return Err(format!("--stations ID:LAT:LON expected, got {item}"));
        };
        let days: BTreeMap<(i32, u32), [f64; 24]> =
            read_station(Path::new(&dir), parts[0], first, last)?
                .into_iter()
                .filter_map(|(y, doy, h)| Some(((y, doy), h?)))
                .filter(|(_, h)| h.iter().sum::<f64>() >= min_mm)
                .collect();
        sites.push((lat, lon, days));
    }
    // Distance classes, km: pairs, common days, sum of the pair means of the correlation.
    let classes = [10.0, 20.0, 30.0, 40.0, 60.0, 100.0];
    for (season, name) in [(1, "April to September"), (0, "October to March")] {
        let mut acc = vec![(0usize, 0usize, 0.0f64, 0.0f64); classes.len()];
        for (i, a) in sites.iter().enumerate() {
            for b in &sites[i + 1..] {
                let km_per_degree = 111.2;
                let dy = (a.0 - b.0) * km_per_degree;
                let dx = (a.1 - b.1) * km_per_degree * (0.5 * (a.0 + b.0)).to_radians().cos();
                let km = dx.hypot(dy);
                let Some(class) = classes.iter().position(|c| km <= *c) else {
                    continue;
                };
                let r: Vec<f64> =
                    a.2.iter()
                        .filter(|(day, _)| upstream_sim::rain_cascade::season_of(day.1) == season)
                        .filter_map(|(day, h)| Some(correlation(h, b.2.get(day)?)))
                        .collect();
                if r.len() >= 15 {
                    let slot = &mut acc[class];
                    slot.0 += 1;
                    slot.1 += r.len();
                    slot.2 += r.iter().sum::<f64>() / r.len() as f64;
                    slot.3 += km;
                }
            }
        }
        println!("{name}, days with at least {min_mm} mm at both stations:");
        for (c, (pairs, days, r, km)) in classes.iter().zip(acc) {
            if pairs > 0 {
                println!(
                    "  up to {c:>3.0} km: {pairs} pairs (mean {:.0} km, {days} days), mean correlation of the hours {:.2}",
                    km / pairs as f64,
                    r / pairs as f64
                );
            }
        }
    }
    Ok(())
}
