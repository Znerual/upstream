//! `homogenise`: relative homogenisation of the precipitation of a forcing package against a
//! reference station (`upstream_sim::homogenise`, `docs/modules/snow-glacier.md`, "Homogenised precipitation").
//!
//! `upstream-cli homogenise <forcing_dir> --reference FILE.csv [--from-year 1961] [--level 0.95]
//! [--last-break-year 1990] [--units 3,4,17] [--test-only 1]`
//!
//! `--units` tests and adjusts only the listed units (a country package, where one station is the
//! reference of a few valleys only); the others keep their precipitation and are not reported.
//! Runs with other references and other units add up: each run takes its units from
//! `forcing-raw.bin` and keeps the rest of `forcing.bin`; `forcing.json` keeps one record per
//! reference (`homogenisation.groups`).
//! `--test-only 1` reports the tests and the factors without writing anything (a screen of the
//! units around a station for breaks).
//!
//! The reference is a daily station series with the columns `time` (ISO date first) and `rr`
//! (mm; negative values are traces and count as 0, empty cells as missing), the format of the
//! GeoSphere Austria station API (`klima-v2-1d`). Every unit's ratio to it is tested per
//! hydrological year from `--from-year` on (the gridded years); breaks are found by binary
//! segmentation and kept only before `--last-break-year` (later breaks can come from the
//! reference itself, e.g. a new station in a combined record, and the network is dense by then).
//! Every segment before the last break is multiplied by the half-year factors of the ratio method
//! that bring it to the level of the last segment; the days before the first tested year (the
//! scaled reanalysis years, which inherit the level of the gridded data) take the factors of the
//! oldest segment.
//!
//! The package is rewritten in place. A package without a `homogenisation` record in
//! `forcing.json` is unadjusted: its `forcing.bin` is copied to `forcing-raw.bin` first (also over
//! an older copy, so a rebuilt package is never adjusted from a stale original); a package with
//! the record is adjusted again from `forcing-raw.bin`, so reruns do not compound. `forcing.json`
//! records the tests, breaks and factors per unit (`homogenisation`).

use std::fs;

use upstream_sim::homogenise::{UnitAdjustment, adjust_unit, apply, snht_critical};
use upstream_sim::weather::calendar::{civil_from_days, parse_date};

use crate::{Options, read_f32};

const VARS: usize = 6;

/// Daily reference precipitation by day number.
fn read_reference(path: &str) -> Result<std::collections::BTreeMap<i64, f64>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().ok_or("empty reference")?.split(',').collect();
    let col = |name: &str| {
        header
            .iter()
            .position(|h| h.trim() == name)
            .ok_or(format!("{path}: no column {name}"))
    };
    let (t, rr) = (col("time")?, col("rr")?);
    let mut out = std::collections::BTreeMap::new();
    for line in lines {
        let c: Vec<&str> = line.split(',').collect();
        let (Some(date), Some(v)) = (c.get(t), c.get(rr)) else {
            continue;
        };
        let Ok(day) = parse_date(date.get(..10).unwrap_or(date)) else {
            continue;
        };
        if let Ok(x) = v.trim().parse::<f64>() {
            out.insert(day, x.max(0.0));
        }
    }
    Ok(out)
}

pub fn run(dir: &str, options: &Options) -> Result<(), String> {
    let reference_path = options
        .0
        .get("reference")
        .ok_or("homogenise needs --reference FILE.csv")?;
    let from_year: i64 = options.get("from-year", 1961)?;
    let level: f64 = options.get("level", 0.95)?;
    let last_break_year: i64 = options.get("last-break-year", 1990)?;
    let test_only = options.get::<u32>("test-only", 0)? != 0;
    let selected: Option<Vec<usize>> = match options.0.get("units") {
        Some(list) => Some(
            list.split(',')
                .map(|v| {
                    v.trim()
                        .parse::<usize>()
                        .map_err(|_| format!("--units: bad unit {v:?}"))
                })
                .collect::<Result<_, _>>()?,
        ),
        None => None,
    };
    let meta_path = format!("{dir}/forcing.json");
    let mut meta: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&meta_path).map_err(|e| format!("{meta_path}: {e}"))?,
    )
    .map_err(|e| e.to_string())?;
    let units = meta["units"].as_u64().ok_or("forcing.json: units")? as usize;
    if let Some(sel) = &selected
        && let Some(&bad) = sel.iter().find(|&&u| u >= units)
    {
        return Err(format!(
            "--units: unit {bad} not in the package ({units} units)"
        ));
    }
    let raw = format!("{dir}/forcing-raw.bin");
    let adjusted_before =
        meta.get("homogenisation").is_some() && std::path::Path::new(&raw).exists();
    if !adjusted_before && !test_only {
        fs::copy(format!("{dir}/forcing.bin"), &raw).map_err(|e| e.to_string())?;
    }
    let source = if adjusted_before || !test_only {
        raw.clone()
    } else {
        format!("{dir}/forcing.bin")
    };
    let mut values = read_f32(&source)?;
    // A subset of units starts from the unadjusted precipitation of those units only: the other
    // units keep what earlier runs with other references made of them.
    if let Some(sel) = &selected
        && adjusted_before
    {
        let current = read_f32(&format!("{dir}/forcing.bin"))?;
        let raw_values = std::mem::replace(&mut values, current);
        let days = values.len() / (units * VARS);
        for d in 0..days {
            for &u in sel {
                let i = (d * units + u) * VARS;
                values[i] = raw_values[i];
            }
        }
    }
    let first = fs::read_to_string(format!("{dir}/dates.txt"))
        .map_err(|e| e.to_string())?
        .lines()
        .next()
        .ok_or("dates.txt is empty")?
        .to_string();
    let first_day = parse_date(&first)?;
    let days = values.len() / (units * VARS);
    let reference = read_reference(reference_path)?;
    let dates: Vec<(i64, u32)> = (0..days as i64)
        .map(|d| {
            let (y, m, _) = civil_from_days(first_day + d);
            (y, m as u32)
        })
        .collect();
    // The test runs on the gridded years only; the adjustment applies to every earlier day.
    let tested: Vec<usize> = (0..days).filter(|&d| dates[d].0 >= from_year).collect();
    let test_dates: Vec<(i64, u32)> = tested.iter().map(|&d| dates[d]).collect();
    let ref_series: Vec<f64> = tested
        .iter()
        .map(|&d| {
            reference
                .get(&(first_day + d as i64))
                .copied()
                .unwrap_or(f64::NAN)
        })
        .collect();
    let mut critical_cache = std::collections::BTreeMap::new();
    let mut critical = |n: usize| -> f64 {
        *critical_cache
            .entry(n)
            .or_insert_with(|| snht_critical(n, level, 4000, 1))
    };
    let mut report = Vec::new();
    let mut adjusted = 0;
    let todo: Vec<usize> = selected.clone().unwrap_or_else(|| (0..units).collect());
    for u in todo {
        let unit: Vec<f64> = tested
            .iter()
            .map(|&d| f64::from(values[(d * units + u) * VARS]))
            .collect();
        let crit = {
            let years = test_dates
                .iter()
                .map(|d| upstream_sim::homogenise::hydro_year(d.0, d.1))
                .collect::<std::collections::BTreeSet<_>>()
                .len();
            // Critical values for the possible lengths of the ratio series (years with enough
            // reference days are a subset).
            (1..=years).map(&mut critical).collect::<Vec<f64>>()
        };
        let adj: UnitAdjustment = adjust_unit(
            &test_dates,
            &unit,
            &ref_series,
            &|n| {
                crit.get(n.saturating_sub(1))
                    .copied()
                    .unwrap_or(f64::INFINITY)
            },
            last_break_year,
        );
        if !adj.segments.is_empty() {
            adjusted += 1;
            let mut p: Vec<f64> = (0..days)
                .map(|d| f64::from(values[(d * units + u) * VARS]))
                .collect();
            apply(&dates, &mut p, &adj);
            for (d, v) in p.iter().enumerate() {
                values[(d * units + u) * VARS] = *v as f32;
            }
        }
        let segments: Vec<String> = adj
            .segments
            .iter()
            .map(|(until, f)| format!("before {until}: {:.3} / {:.3}", f[0], f[1]))
            .collect();
        println!(
            "unit {u}: SNHT {:.1}{}",
            adj.test.map_or(0.0, |t| t.t),
            if segments.is_empty() {
                String::new()
            } else {
                format!(", factors (Oct-Mar / Apr-Sep) {}", segments.join(", "))
            }
        );
        report.push(serde_json::json!({
            "unit": u,
            "snht": adj.test.map(|t| t.t),
            "segments": adj.segments.iter().map(|(until, f)| serde_json::json!({
                "until_hydro_year": until, "factor_oct_mar": f[0], "factor_apr_sep": f[1],
            })).collect::<Vec<_>>(),
        }));
    }
    if test_only {
        println!("{adjusted} units would be adjusted (test only, nothing written)");
        return Ok(());
    }
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    fs::write(format!("{dir}/forcing.bin"), bytes).map_err(|e| e.to_string())?;
    let record = serde_json::json!({
        "method": "SNHT (Alexandersson 1986) by binary segmentation on the annual ratio to the reference, ratio-method factors per half-year to the level of the last segment",
        "last_break_year": last_break_year,
        "reference": reference_path,
        "from_year": from_year,
        "level": level,
        "tested_units": selected,
        "units": report,
    });
    if selected.is_some() {
        // One record per reference: a country package is homogenised valley by valley.
        let mut groups: Vec<serde_json::Value> = meta["homogenisation"]["groups"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        groups.retain(|g| g["reference"] != record["reference"]);
        groups.push(record);
        meta["homogenisation"] = serde_json::json!({ "groups": groups });
    } else {
        meta["homogenisation"] = record;
    }
    fs::write(
        &meta_path,
        serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "{adjusted} of {} units adjusted; original kept in {raw}",
        selected.as_ref().map_or(units, Vec::len)
    );
    Ok(())
}
