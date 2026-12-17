//! `upstream-cli climate amoc --data DIR --out FILE`: the regional climate change for the loss of the
//! whole Atlantic overturning circulation (`upstream_sim::amoc`), from the box means of
//! `pipeline/amoc_download.py`:
//!
//! - `DIR/<model>/{control,hosing}.csv` (`year,month,gmt_k,tas_k,pr_kgm2s`) and `DIR/amoc.csv`
//!   (`model,experiment,year,sv`) of the NAHosMIP models: temperature and precipitation. Models whose
//!   names begin alike up to the first hyphen are one family and count once;
//! - `DIR/cesm1.csv` (`run,half_year,tas_k,pr_mm_day,rh,sw_wm2,wind_ms,sv`): humidity, radiation and wind,
//!   which the other models do not publish. Its temperature and precipitation stay out of the fit and
//!   are printed beside it as the independent check, also under RCP4.5.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use upstream_sim::amoc::{self, AmocPattern, HalfYears, ModelRuns, Months};

use crate::Options;

/// Pairs of CESM1 runs that differ in the circulation: collapsed, running.
const PAIRS: [(&str, &str); 3] = [
    ("pi_off_18", "pi_on_18"),
    ("pi_off_45", "pi_on_45"),
    ("rcp45_off_45", "rcp45_on_18"),
];
const WINTER: [u8; 6] = [10, 11, 12, 1, 2, 3];
const SUMMER: [u8; 6] = [4, 5, 6, 7, 8, 9];

fn rows(path: &Path) -> Result<Vec<Vec<String>>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(text
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split(',').map(|f| f.trim().to_string()).collect())
        .collect())
}

fn number(row: &[String], k: usize, what: &Path) -> Result<f64, String> {
    row.get(k)
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| format!("{}: bad row {row:?}", what.display()))
}

fn months(path: &Path) -> Result<(Months, f64), String> {
    let (mut out, mut global) = (Months::new(), 0.0);
    for r in rows(path)? {
        let n = |k| number(&r, k, path);
        global += n(2)?;
        out.push((n(0)? as i32, n(1)? as u8, n(3)? - 273.15, n(4)? * 86_400.0));
    }
    let count = out.len().max(1) as f64;
    Ok((out, global / count))
}

/// A CESM1 run: `[temperature, precipitation, humidity, radiation, wind, Sv]` of a half year.
type Cesm = BTreeMap<(String, String), [f64; 6]>;

fn cesm1(path: &Path) -> Result<Cesm, String> {
    rows(path)?
        .iter()
        .map(|r| {
            let mut v = [0.0; 6];
            for (k, x) in v.iter_mut().enumerate() {
                *x = number(r, k + 2, path)?;
            }
            Ok(((r[0].clone(), r[1].clone()), v))
        })
        .collect()
}

pub fn run(options: &Options) -> Result<(), String> {
    let need = |key: &str| {
        options
            .0
            .get(key)
            .ok_or_else(|| format!("climate amoc needs --{key}"))
    };
    let (dir, out) = (Path::new(need("data")?), need("out")?);
    let strengths = rows(&dir.join("amoc.csv"))?;
    let strength = |model: &str, experiment: &str| -> Vec<(i32, f64)> {
        strengths
            .iter()
            .filter(|r| r[0] == model && r[1] == experiment)
            .filter_map(|r| Some((r[2].parse().ok()?, r[3].parse().ok()?)))
            .collect()
    };
    let mut models: Vec<String> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .filter(|e| e.path().join("hosing.csv").exists() && e.path().join("control.csv").exists())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    models.sort();
    let (mut responses, mut sources) = (Vec::new(), Vec::new());
    println!(
        "model               control Sv  lost    global K   winter K  summer K   winter P  summer P   (per whole loss)"
    );
    let half = |v: &[f64; 12], months: &[u8]| {
        months.iter().map(|m| v[usize::from(m - 1)]).sum::<f64>() / months.len() as f64
    };
    for name in &models {
        let (control, g0) = months(&dir.join(name).join("control.csv"))?;
        let (hosing, g1) = months(&dir.join(name).join("hosing.csv"))?;
        let span = |m: &Months| {
            let years = || m.iter().map(|r| r.0);
            format!(
                "{}-{}",
                years().min().unwrap_or(0),
                years().max().unwrap_or(0)
            )
        };
        sources.push(format!(
            "{name} {} against {}",
            span(&hosing),
            span(&control)
        ));
        let r = amoc::response(&ModelRuns {
            name: name.clone(),
            family: name.split('-').next().unwrap_or(name).to_string(),
            control,
            hosing,
            control_sv: strength(name, "control"),
            hosing_sv: strength(name, "hosing"),
        })?;
        println!(
            "{name:18} {:10.1} {:6.2} {:10.2} {:10.2} {:9.2} {:9.1}% {:8.1}%",
            r.control_sv,
            r.lost,
            (g1 - g0) / r.lost,
            half(&r.temperature_k, &WINTER) / r.lost,
            half(&r.temperature_k, &SUMMER) / r.lost,
            100.0 * ((half(&r.precipitation, &WINTER) / r.lost).exp() - 1.0),
            100.0 * ((half(&r.precipitation, &SUMMER) / r.lost).exp() - 1.0),
        );
        responses.push(r);
    }
    let cesm = cesm1(&dir.join("cesm1.csv"))?;
    let get = |run: &str, part: &str| {
        cesm.get(&(run.to_string(), part.to_string()))
            .copied()
            .ok_or_else(|| format!("cesm1.csv has no {run} {part}"))
    };
    // Mean over the pairs of the change per whole loss: temperature as a difference, else logarithms.
    let mut change = BTreeMap::new();
    for part in ["winter", "summer"] {
        let mut sum = [0.0; 5];
        for (off, on) in PAIRS {
            let (a, b) = (get(off, part)?, get(on, part)?);
            let lost = 1.0 - a[5] / b[5];
            let v: [f64; 5] = std::array::from_fn(|k| {
                if k == 0 {
                    (a[0] - b[0]) / lost
                } else {
                    (a[k] / b[k]).ln() / lost
                }
            });
            println!(
                "CESM1 {off:12} {part}: lost {lost:.2}, {:+.2} K, P {:+.1} %, RH {:+.1} %, radiation {:+.1} %, wind {:+.1} % (per whole loss)",
                v[0],
                100.0 * (v[1].exp() - 1.0),
                100.0 * (v[2].exp() - 1.0),
                100.0 * (v[3].exp() - 1.0),
                100.0 * (v[4].exp() - 1.0),
            );
            for (s, x) in sum.iter_mut().zip(v) {
                *s += x / PAIRS.len() as f64;
            }
        }
        change.insert(part, sum);
    }
    let of = |k: usize| HalfYears {
        winter: change["winter"][k],
        summer: change["summer"][k],
    };
    let fitted = amoc::fit(&responses, [of(2), of(3), of(4)])?;
    let pattern = AmocPattern::parse(&fitted.table())?;
    for (part, span) in [("winter", &WINTER), ("summer", &SUMMER)] {
        let (t, p) = pattern.season(span, 1.0);
        println!(
            "{part} half year: pattern {t:+.2} K, P {:+.1} %; CESM1 (not fitted) {:+.2} K, P {:+.1} %",
            100.0 * p,
            change[part][0],
            100.0 * (change[part][1].exp() - 1.0)
        );
    }
    let head = format!(
        "# Change of the regional climate for the loss of the whole Atlantic overturning circulation (docs/modules/climate-game.md).\n\
         # temperature in K, the others as the natural logarithm of the ratio; mean of {} model families, two harmonics of the year.\n\
         # temperature, precipitation: NAHosMIP, years of the run u03-hos against years of piControl: {}\n\
         # (Jackson et al. 2023, Geoscientific Model Development 16, 1975-1995; doi:10.5281/zenodo.14884357, CC BY 4.0).\n\
         # relative_humidity, solar_radiation, wind: ONE model, CESM1, half years (van Westen et al. 2025, Hydrology and Earth System\n\
         # Sciences 29, 6607-6630; doi:10.5281/zenodo.16905376, CC BY 4.0). Changes made: box mean, scaling, smoothing.\n\
         # Written by `upstream-cli climate amoc`; input from pipeline/amoc_download.py. Licence of this table: CC BY 4.0.\n",
        fitted.families,
        sources.join(", ")
    );
    fs::write(out, head + &fitted.table()).map_err(|e| format!("{out}: {e}"))?;
    println!("pattern written to {out}");
    Ok(())
}
