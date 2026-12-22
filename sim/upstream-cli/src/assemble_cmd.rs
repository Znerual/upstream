//! `upstream-cli assemble SPEC.toml`: one connected model from several catchment models
//! (`upstream_sim::assembly`, `docs/modules/country.md`, stage 2).
//!
//! Each member is a catchment folder as the `basin` command reads it (units, forcing
//! package, parameter file, lithology and tables, boundary inflows); its basin is built
//! with its own parameters exactly as `basin` builds it. The connections join a member's
//! outlet to a reach of another member and replace the boundary inflow that stood for the
//! upstream water. The command runs the assembled model over the common dates and scores
//! the daily discharge of one unit against a gauge record, optionally also against
//! reference series (for example the monolithic model of the whole catchment).
//!
//! Spec (paths relative to the working directory):
//!
//! ```toml
//! cal = [1979, 2000]            # calibration and validation years for the scores
//! val = [2001, 2023]
//! discharge = "data/processed/<catchment>/discharge.csv"   # gauge record (date,q_m3s)
//! out = "data/processed/<...>/simulated.csv"               # date,q_sim_m3s,q_obs_m3s
//! [gauge]
//! member = "below"              # the unit whose outflow is scored
//! unit = "outlet"               # or a unit index of that member
//! [[member]]
//! name = "upper"
//! units = "..."                 # units folder (units.csv, links.csv, labels.bin)
//! forcing = "..."               # forcing package
//! params = "..."                # name = value parameter file (land, velocity, aquifer, karst)
//! latitude_raster = "..."       # optional, float32 cell latitudes on the label grid
//! lithology = "..."             # optional, with karst_table (and aquifer_table)
//! karst_table = "..."
//! aquifer_table = "..."
//! boundaries = "..."            # optional boundary table of the member
//! [[connection]]
//! from = "upper"                # its outlet unit drains ...
//! to = "below"                  # ... into the reach of this member's boundary inflow
//! boundary = "opponitz"         # which the connection replaces
//! [[reference]]
//! name = "monolithic"
//! series = "..."                # a simulated.csv (date,q_sim_m3s,...)
//! ```

use std::collections::BTreeMap;
use std::fs;

use upstream_sim::assembly::{self, Connection};
use upstream_sim::{karst, land, metrics};

use crate::{
    AQUIFER_BOUNDS, LoadOptions, Options, build_basin, load_basin_with, mam7, period_of,
    read_named_values, spatial_inputs, waterbodies_cmd,
};

/// One member of the spec, loaded.
struct Member {
    name: String,
    basin: upstream_sim::basin::Basin,
    data: crate::BasinData,
}

fn text(table: &toml::Table, key: &str) -> Option<String> {
    table.get(key).and_then(|v| v.as_str()).map(str::to_string)
}

fn years(spec: &toml::Table, key: &str, default: (i32, i32)) -> (i32, i32) {
    spec.get(key)
        .and_then(|v| v.as_array())
        .and_then(|a| {
            Some((
                a.first()?.as_integer()? as i32,
                a.get(1)?.as_integer()? as i32,
            ))
        })
        .unwrap_or(default)
}

/// Parameter vector of a member in the order of `basin`: land, velocity, aquifer, karst;
/// values from the file, defaults where the file has none.
pub(crate) fn parameter_vector(
    path: &str,
    groundwater: bool,
    karst: bool,
) -> Result<Vec<f64>, String> {
    let given = read_named_values(path)?;
    let mut names: Vec<&str> = land::PARAM_BOUNDS.iter().map(|b| b.0).collect();
    let mut defaults = land::Params::default().to_vec();
    names.push("velocity_ms");
    defaults.push(1.0);
    if groundwater {
        names.extend(AQUIFER_BOUNDS.iter().map(|b| b.0));
        defaults.extend([-5.0, 0.05, 30.0, 60.0]);
    }
    if karst {
        names.extend(karst::KARST_BOUNDS.iter().map(|b| b.0));
        defaults.extend(karst::KarstParams::default().to_vec());
    }
    let missing: Vec<&str> = names
        .iter()
        .filter(|n| !given.contains_key(**n))
        .copied()
        .collect();
    if !missing.is_empty() {
        println!("  {path}: defaults for {}", missing.join(", "));
    }
    Ok(names
        .iter()
        .zip(&defaults)
        .map(|(n, &d)| given.get(*n).copied().unwrap_or(d))
        .collect())
}

fn load_member(table: &toml::Table, discharge: &str) -> Result<Member, String> {
    let name = text(table, "name").ok_or("member without name")?;
    let need = |k: &str| text(table, k).ok_or(format!("member {name}: missing {k}"));
    let units = need("units")?;
    let mut map = BTreeMap::new();
    for (key, flag) in [
        ("lithology", "lithology"),
        ("karst_table", "karst-table"),
        ("aquifer_table", "aquifer-table"),
        ("boundaries", "boundaries"),
    ] {
        if let Some(v) = text(table, key) {
            map.insert(flag.to_string(), v);
        }
    }
    let options = Options(map);
    let mut data = load_basin_with(
        &units,
        &need("forcing")?,
        discharge,
        table
            .get("latitude")
            .and_then(|v| v.as_float())
            .unwrap_or(47.5),
        text(table, "latitude_raster").as_deref(),
        false,
        &LoadOptions::default(),
    )?;
    data.extras = waterbodies_cmd::Extras::load(&options, &data.dates)?;
    let karst_share = spatial_inputs(&options, &mut data, true)?;
    let mut x = parameter_vector(&need("params")?, true, karst_share.is_some())?;
    crate::attach_soil_layers(&mut data, &mut x, &need("params")?)?;
    let basin = build_basin(&data, &x, true, karst_share.as_deref(), None);
    println!(
        "member {name}: {} units, {:.1} km2, parameters {}",
        data.reaches.len(),
        data.reaches.iter().map(|r| r.area_km2).sum::<f64>(),
        need("params")?
    );
    Ok(Member { name, basin, data })
}

/// Scores of `sim` against `obs` on the days of `range` where `obs` is valid.
fn period_scores(sim: &[f64], obs: &[f64], range: std::ops::Range<usize>) -> (f64, f64, f64) {
    let (s, o): (Vec<f64>, Vec<f64>) = range
        .filter(|&k| obs[k].is_finite())
        .map(|k| (sim[k], obs[k]))
        .unzip();
    let log = |v: &[f64]| v.iter().map(|x| (x + 0.01).ln()).collect::<Vec<_>>();
    (
        metrics::kge(&s, &o).kge,
        metrics::nse(&s, &o),
        metrics::kge(&log(&s), &log(&o)).kge,
    )
}

/// Reads the `q_sim_m3s` column of a simulated.csv aligned to `dates` (NaN where missing).
fn reference_series(path: &str, dates: &[String]) -> Result<Vec<f64>, String> {
    let rows = crate::read_csv(path)?;
    let by_date: BTreeMap<&str, f64> = rows
        .iter()
        .filter_map(|r| Some((r.get("date")?.as_str(), r.get("q_sim_m3s")?.parse().ok()?)))
        .collect();
    Ok(dates
        .iter()
        .map(|d| by_date.get(d.as_str()).copied().unwrap_or(f64::NAN))
        .collect())
}

pub fn run(spec_path: &str) -> Result<(), String> {
    let spec: toml::Table = fs::read_to_string(spec_path)
        .map_err(|e| format!("{spec_path}: {e}"))?
        .parse()
        .map_err(|e| format!("{spec_path}: {e}"))?;
    let discharge = text(&spec, "discharge").ok_or("spec needs discharge")?;
    let members: Vec<Member> = spec
        .get("member")
        .and_then(|v| v.as_array())
        .ok_or("spec needs [[member]] entries")?
        .iter()
        .map(|m| {
            m.as_table()
                .ok_or("member must be a table".to_string())
                .and_then(|t| load_member(t, &discharge))
        })
        .collect::<Result<_, _>>()?;
    let dates = members[0].data.dates.clone();
    if let Some(m) = members.iter().find(|m| m.data.dates != dates) {
        return Err(format!("member {} has other forcing dates", m.name));
    }
    let index = |name: &str| {
        members
            .iter()
            .position(|m| m.name == name)
            .ok_or(format!("no member {name}"))
    };
    let mut connections = Vec::new();
    for c in spec
        .get("connection")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        let c = c.as_table().ok_or("connection must be a table")?;
        let from = index(&text(c, "from").ok_or("connection without from")?)?;
        let to = index(&text(c, "to").ok_or("connection without to")?)?;
        let boundary = text(c, "boundary").ok_or("connection without boundary")?;
        let reach = members[to]
            .basin
            .boundary
            .as_ref()
            .and_then(|b| b.inflows.iter().find(|i| i.name == boundary))
            .map(|i| i.reach)
            .ok_or(format!(
                "member {} has no boundary inflow {boundary}",
                members[to].name
            ))?;
        connections.push(Connection {
            from: (from, members[from].data.outlet),
            to: (to, reach),
            replaces: Some(boundary),
        });
    }
    let gauge = spec
        .get("gauge")
        .and_then(|v| v.as_table())
        .ok_or("spec needs [gauge]")?;
    let gauge_member = index(&text(gauge, "member").ok_or("gauge needs member")?)?;
    let gauge_unit = match gauge.get("unit") {
        Some(toml::Value::Integer(u)) => *u as usize,
        _ => members[gauge_member].data.outlet,
    };
    let forcing: Vec<Vec<land::Forcing>> = (0..dates.len())
        .map(|d| {
            members
                .iter()
                .flat_map(|m| m.data.forcing[d].iter().copied())
                .collect()
        })
        .collect();
    let observed = members[gauge_member].data.observed_m3s.clone();
    let assembled = assembly::assemble(
        members.into_iter().map(|m| m.basin).collect(),
        &connections,
        &[],
    )?;
    let gauge_unit = assembled.unit(gauge_member, gauge_unit);
    let mut basin = assembled.basin;
    println!(
        "assembled: {} units, {:.1} km2, {} connections; gauge unit {gauge_unit}",
        basin.columns.len(),
        basin.total_area_km2(),
        connections.len()
    );
    let started = std::time::Instant::now();
    let sim: Vec<f64> = forcing
        .iter()
        .zip(&dates)
        .map(|(f, date)| {
            crate::glacier_cmd::set_date(&mut basin, date);
            basin.step(f).outflow[gauge_unit]
        })
        .collect();
    println!(
        "{} days in {:.2} s",
        dates.len(),
        started.elapsed().as_secs_f64()
    );

    let cal = years(&spec, "cal", (1963, 1992));
    let val = years(&spec, "val", (1993, 2023));
    let mut series: Vec<(String, Vec<f64>)> = vec![("assembled".into(), sim.clone())];
    for r in spec
        .get("reference")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        let r = r.as_table().ok_or("reference must be a table")?;
        let name = text(r, "name").ok_or("reference without name")?;
        let path = text(r, "series").ok_or("reference without series")?;
        series.push((name, reference_series(&path, &dates)?));
    }
    println!(
        "| series | cal. KGE | val. KGE | val. NSE | val. KGE(log) | val. MAM7 sim/obs m3/s | val. mean m3/s |"
    );
    println!("|---|---|---|---|---|---|---|");
    for (name, s) in &series {
        let (kc, _, _) = period_scores(s, &observed, period_of(&dates, cal.0, cal.1));
        let v = period_of(&dates, val.0, val.1);
        let (kv, nv, lv) = period_scores(s, &observed, v.clone());
        let (ms, mo) = mam7(&dates, s, &observed, v.clone());
        let mean = v.clone().map(|k| s[k]).sum::<f64>() / v.len().max(1) as f64;
        println!(
            "| {name} | {kc:.3} | {kv:.3} | {nv:.3} | {lv:.3} | {ms:.2}/{mo:.2} | {mean:.2} |"
        );
    }
    // Agreement of the assembled series with each reference over the scored years.
    let all = period_of(&dates, cal.0, val.1);
    for (name, s) in series.iter().skip(1) {
        let (a, b): (Vec<f64>, Vec<f64>) = all
            .clone()
            .filter(|&k| s[k].is_finite())
            .map(|k| (sim[k], s[k]))
            .unzip();
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        println!(
            "assembled against {name}, {}-{}: r {:.4}, NSE {:.4}, means {:.2} and {:.2} m3/s, largest daily difference {:.1} m3/s",
            cal.0,
            val.1,
            metrics::kge(&a, &b).r,
            metrics::nse(&a, &b),
            mean(&a),
            mean(&b),
            a.iter()
                .zip(&b)
                .map(|(x, y)| (x - y).abs())
                .fold(0.0, f64::max)
        );
    }
    if let Some(out) = text(&spec, "out") {
        let mut csv = String::from("date,q_sim_m3s,q_obs_m3s\n");
        for (k, d) in dates.iter().enumerate() {
            csv.push_str(&format!("{d},{:.3},{}\n", sim[k], observed[k]));
        }
        if let Some(parent) = std::path::Path::new(&out).parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&out, csv).map_err(|e| format!("{out}: {e}"))?;
        println!("wrote {out}");
    }
    Ok(())
}
