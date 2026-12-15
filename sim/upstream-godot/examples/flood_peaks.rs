//! Flood peaks of the game against eHYD instantaneous maxima, gauge by gauge: plays a package
//! passively and records, for every gauge unit, the annual maxima of the daily outflow and of the
//! hourly peak of the sub-daily step (`subdaily_game.rs`; on the GPU path every unit has the hourly
//! step, on the CPU path the units up to 150 km2 and the towns with storm-water basins; a unit
//! without it has the daily maximum as its peak). The observed side: the monthly maxima of the
//! instantaneous discharge and the daily means of eHYD (CC BY 4.0) for the same years.
//!
//! Usage: flood_peaks <package dir> <gauges csv> <eHYD owf dir> <out csv> [first year] [last year] [regions] [share]
//!
//! `regions` is the folder of the region tables (default `regions/`), `share` sets the share of
//! saturation excess (`SoilLayers::saturation_runoff_share`) of every unit for an experiment.
//!
//! Instead of the first and last year the fifth argument may list periods (`1976-1992,2006-2019`,
//! the sixth is then ignored): one run, one table per period, `<out csv>` with the period before
//! the extension.
//!
//! The gauges csv has the columns `hzb,name,river,unit,area_km2,unit_area_km2` (the validation
//! table of the country runs, `data/processed/austria/validation-*/validation.csv`); a gauge is used
//! when the upstream area of its unit agrees with `unit_area_km2` and eHYD has at least ten years of
//! both series in the period. Set `UPSTREAM_DEV_KEEP_OFFICE=1`: the passive player otherwise loses an
//! election before the years of the comparison and the run ends without any. Prints the medians per
//! size class.
use std::collections::BTreeMap;
use std::path::Path;

use upstream_godot::actions::Campaign;

/// Annual maxima by year from an eHYD series (`dd.mm.yyyy hh:mm:ss; value`, comma decimals).
fn ehyd_annual_max(path: &Path) -> BTreeMap<i32, f64> {
    let mut out = BTreeMap::new();
    let Ok(bytes) = std::fs::read(path) else {
        return out;
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut values = false;
    for line in text.lines() {
        if line.starts_with("Werte:") {
            values = true;
            continue;
        }
        if !values {
            continue;
        }
        let Some((date, value)) = line.split_once(';') else {
            continue;
        };
        let Some(year) = date.get(6..10).and_then(|y| y.parse::<i32>().ok()) else {
            continue;
        };
        let Ok(v) = value.trim().replace(',', ".").parse::<f64>() else {
            continue;
        };
        let e = out.entry(year).or_insert(f64::NEG_INFINITY);
        *e = e.max(v);
    }
    out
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

struct Gauge {
    hzb: String,
    name: String,
    river: String,
    unit: usize,
    area: f64,
    inst: BTreeMap<i32, f64>,
    daily: BTreeMap<i32, f64>,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!(
            "usage: flood_peaks <package> <gauges.csv> <ehyd owf dir> <out.csv> [first] [last]"
        );
        std::process::exit(2);
    }
    let dir = Path::new(&args[1]);
    let listed: Vec<(i32, i32)> = args.get(5).map_or_else(Vec::new, |s| {
        s.split(',')
            .filter_map(|p| p.split_once('-'))
            .filter_map(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
            .collect()
    });
    let periods = if listed.is_empty() {
        let year =
            |k: usize, default: i32| (args.get(k).and_then(|s| s.parse().ok())).unwrap_or(default);
        vec![(year(5, 2006), year(6, 2019))]
    } else {
        listed
    };
    let first = periods.iter().map(|p| p.0).min().unwrap();
    let last = periods.iter().map(|p| p.1).max().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let regions = args
        .get(7)
        .map_or_else(|| root.join("regions"), std::path::PathBuf::from);
    let t0 = std::time::Instant::now();
    let (mut c, mut g) = Campaign::load(dir, &regions, "austria", 1).unwrap();
    println!(
        "{}: {} units, {}; loaded in {:.0} s",
        dir.display(),
        g.package().units(),
        g.compute.label(),
        t0.elapsed().as_secs_f64()
    );
    if let Some(share) = args.get(8).and_then(|s| s.parse::<f64>().ok()) {
        let basin = g.basin_mut();
        let units = basin.unit_land.iter_mut().flatten();
        for p in units.chain([&mut basin.params.land]) {
            if let Some(l) = p.layers.as_mut() {
                l.saturation_runoff_share = share;
            }
        }
        println!("share of saturation excess {share} on every unit");
    }
    let upstream = g.package().upstream_km2();
    let ehyd = Path::new(&args[3]);
    let text = std::fs::read_to_string(&args[2]).unwrap();
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    let col = |n: &str| header.iter().position(|h| *h == n).unwrap();
    let (c_hzb, c_name, c_river, c_unit, c_area, c_ua) = (
        col("hzb"),
        col("name"),
        col("river"),
        col("unit"),
        col("area_km2"),
        col("unit_area_km2"),
    );
    let mut gauges = Vec::new();
    for line in lines {
        let f: Vec<&str> = line.split(',').collect();
        let Ok(unit) = f[c_unit].parse::<usize>() else {
            continue;
        };
        let ua: f64 = f[c_ua].parse().unwrap_or(f64::NAN);
        if unit >= upstream.len() || (upstream[unit] - ua).abs() > 0.01 * ua.max(1.0) {
            continue;
        }
        let hzb = f[c_hzb].to_string();
        let inst = ehyd_annual_max(&ehyd.join(format!("Q-Monatsmaxima/Q-Monatsmaxima-{hzb}.csv")));
        let daily = ehyd_annual_max(&ehyd.join(format!("Q-Tagesmittel/Q-Tagesmittel-{hzb}.csv")));
        let enough = periods.iter().any(|&(a, b)| {
            let both = |y: &i32| inst.contains_key(y) && daily.contains_key(y);
            (a..=b).filter(both).count() >= 10
        });
        if !enough {
            continue;
        }
        gauges.push(Gauge {
            hzb,
            name: f[c_name].to_string(),
            river: f[c_river].to_string(),
            unit,
            area: f[c_area].parse().unwrap_or(f64::NAN),
            inst,
            daily,
        });
    }
    println!(
        "{} gauges with ten or more years of eHYD maxima in one of {periods:?}",
        gauges.len()
    );
    // Simulated annual maxima per gauge: daily outflow and hourly peak.
    let units: Vec<usize> = gauges.iter().map(|g| g.unit).collect();
    let mut sim_daily: Vec<BTreeMap<i32, f64>> = vec![BTreeMap::new(); units.len()];
    let mut sim_hourly: Vec<BTreeMap<i32, f64>> = vec![BTreeMap::new(); units.len()];
    let t1 = std::time::Instant::now();
    loop {
        if g.current_date().is_none() {
            break;
        }
        let out = match c.advance(&mut g) {
            Ok(out) => out,
            Err(e) => {
                eprintln!(
                    "stopped at {:?}: {e} (set UPSTREAM_DEV_KEEP_OFFICE=1)",
                    g.current_date()
                );
                break;
            }
        };
        let start = out.report.start;
        if start.year > last {
            break;
        }
        let days = out.report.daily_unit_outflow_m3s.clone();
        let mut date = start;
        for d in &days {
            if (first..=last).contains(&date.year) {
                for (k, &u) in units.iter().enumerate() {
                    let e = sim_daily[k].entry(date.year).or_insert(0.0);
                    *e = e.max(d[u]);
                    let h = sim_hourly[k].entry(date.year).or_insert(0.0);
                    *h = h.max(d[u]);
                }
            }
            date = date.next_day();
        }
        for (k, &u) in units.iter().enumerate() {
            if let Some(Some(p)) = g.subdaily.season.get(u)
                && (first..=last).contains(&p.date.year)
            {
                let h = sim_hourly[k].entry(p.date.year).or_insert(0.0);
                *h = h.max(p.peak_m3s);
            }
        }
    }
    println!("played in {:.0} s", t1.elapsed().as_secs_f64());
    for &(from, to) in &periods {
        let table = if periods.len() == 1 {
            args[4].clone()
        } else {
            let base = args[4].strip_suffix(".csv").unwrap_or(&args[4]);
            println!("{from}-{to}:");
            format!("{base}-{from}-{to}.csv")
        };
        let text = compare(&gauges, &upstream, &sim_daily, &sim_hourly, from..=to);
        std::fs::write(table, text).unwrap();
    }
}

/// Prints the medians per size class over the years of a period and returns the table of the
/// gauges with at least ten years in it.
fn compare(
    gauges: &[Gauge],
    upstream: &[f64],
    sim_daily: &[BTreeMap<i32, f64>],
    sim_hourly: &[BTreeMap<i32, f64>],
    period: std::ops::RangeInclusive<i32>,
) -> String {
    let mut csv = String::from(
        "hzb,name,river,unit,area_km2,years,obs_inst,obs_daily,sim_hourly,sim_daily,obs_ratio,sim_ratio\n",
    );
    // Size classes of the upstream area, km2.
    let classes = [
        (0.0, 150.0),
        (150.0, 1000.0),
        (1000.0, 10_000.0),
        (10_000.0, f64::INFINITY),
    ];
    let mut by_class: Vec<[Vec<f64>; 6]> = vec![Default::default(); classes.len()];
    for (k, gauge) in gauges.iter().enumerate() {
        let years: Vec<i32> = (period.clone())
            .filter(|y| {
                gauge.inst.contains_key(y)
                    && gauge.daily.contains_key(y)
                    && sim_daily[k].contains_key(y)
            })
            .collect();
        if years.len() < 10 {
            continue;
        }
        let mean =
            |m: &BTreeMap<i32, f64>| years.iter().map(|y| m[y]).sum::<f64>() / years.len() as f64;
        let ratios = |a: &BTreeMap<i32, f64>, b: &BTreeMap<i32, f64>| -> f64 {
            let mut r: Vec<f64> = years.iter().map(|y| a[y] / b[y].max(1e-9)).collect();
            median(&mut r)
        };
        let (oi, od, sh, sd) = (
            mean(&gauge.inst),
            mean(&gauge.daily),
            mean(&sim_hourly[k]),
            mean(&sim_daily[k]),
        );
        let (ro, rs) = (
            ratios(&gauge.inst, &gauge.daily),
            ratios(&sim_hourly[k], &sim_daily[k]),
        );
        csv.push_str(&format!(
            "{},{},{},{},{:.1},{},{:.2},{:.2},{:.2},{:.2},{:.3},{:.3}\n",
            gauge.hzb,
            gauge.name,
            gauge.river,
            gauge.unit,
            gauge.area,
            years.len(),
            oi,
            od,
            sh,
            sd,
            ro,
            rs
        ));
        let a = upstream[gauge.unit];
        if let Some(ci) = classes.iter().position(|(lo, hi)| a > *lo && a <= *hi) {
            by_class[ci][0].push(sh / oi);
            by_class[ci][1].push(rs / ro);
            by_class[ci][2].push(sd / od);
            by_class[ci][3].push(rs);
            by_class[ci][4].push((sh / oi).ln().abs());
            by_class[ci][5].push(ro);
        }
    }
    for (ci, (lo, hi)) in classes.iter().enumerate() {
        let v = &mut by_class[ci];
        let n = v[0].len();
        println!(
            "upstream {lo:.0}-{hi:.0} km2: {n} gauges; median simulated hourly peak / observed instantaneous {:.3}, simulated daily / observed daily {:.3}, peak-to-daily ratio simulated / observed {:.3} (median simulated ratio {:.3}, observed {:.3}); median |ln(peak / observed)| {:.3}",
            median(&mut v[0]),
            median(&mut v[2]),
            median(&mut v[1]),
            median(&mut v[3]),
            median(&mut v[5]),
            median(&mut v[4])
        );
    }
    csv
}
