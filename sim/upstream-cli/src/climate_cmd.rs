//! `climate` subcommands: patterns from CMIP6, global temperature table, perturbed forcing packages.
//!
//! - `upstream-cli climate patterns --data DIR --out FILE [--unit *] [--base 1985-2014]
//!   [--half-width 10] [--quantile 0.95] [--wet-mm 1.0]`: fits the pattern scaling coefficients
//!   (see `upstream_sim::pattern_fit`) from the converted CMIP6 data of
//!   `pipeline/export_climate_patterns.py` (`DIR/<model>/<scenario>/{dates.txt, daily.bin, gmt.txt,
//!   meta.json}`) and writes the pattern table (`patterns.csv`: multi-model mean and spread).
//! - `upstream-cli climate gmt --obs FILE --scenario FILE [--until YEAR] [--window N] [--first YEAR]`:
//!   the global temperature of the game: observed, FaIR and the spliced series, per year.
//! - `upstream-cli climate perturb --forcing DIR --out DIR --pattern FILE (--delta-k K | --game-year Y
//!   --obs FILE --scenario FILE) [--window N] [--basis observed|fair] [--limit-cc 0|1]`: writes a
//!   forcing package (same layout as `forcing`) in which every day carries the warming `dT`: constant `K`, or the
//!   difference between the game's global temperature in year `Y` and that of the day's historical year
//!   (`upstream_sim::climate_delta`). The game itself applies the delta when it reads a day and never
//!   writes such a package; this command is for experiments and for checking the model.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use upstream_sim::climate::DailyWeather;
use upstream_sim::climate_delta::{ClimatePattern, GlobalWarming, HistoricalBasis, PatternTable};
use upstream_sim::fair::Params;
use upstream_sim::pattern_fit::{
    self, DailyBox, ModelPattern, ModelRun, PatternEnsemble, Quantity,
};
use upstream_sim::world_emissions::{ClimateEngine, EmissionsLedger, ScenarioTable};

use crate::{Options, read_f32};

pub fn run(sub: &str, rest: &[String]) -> Result<(), String> {
    let options = Options::parse(rest)?;
    match sub {
        "patterns" => patterns(&options),
        "gmt" => gmt(&options),
        "perturb" => perturb(&options),
        other => Err(format!("unknown climate subcommand {other:?}")),
    }
}

fn need<'a>(options: &'a Options, key: &str) -> Result<&'a String, String> {
    options
        .0
        .get(key)
        .ok_or_else(|| format!("climate needs --{key}"))
}

fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

// --- patterns --------------------------------------------------------------------------------

/// One converted model run: dates, box-mean daily fields and the daily global mean temperature.
struct Converted {
    days: DailyBox,
    /// Annual mean global temperature, K, years with at least 360 days.
    global_k: BTreeMap<i32, f64>,
}

fn read_converted(dir: &Path) -> Result<Converted, String> {
    let dates = read(&dir.join("dates.txt").to_string_lossy())?;
    let gmt = read(&dir.join("gmt.txt").to_string_lossy())?;
    let values = read_f32(&dir.join("daily.bin").to_string_lossy())?;
    let dates: Vec<&str> = dates.lines().collect();
    let gmt: Vec<f64> = gmt
        .lines()
        .map(|l| {
            l.trim()
                .parse::<f64>()
                .map_err(|_| format!("bad gmt value {l:?}"))
        })
        .collect::<Result<_, _>>()?;
    let n = dates.len();
    if n == 0 || gmt.len() != n || values.len() % (n * 4) != 0 {
        return Err(format!(
            "{}: sizes of dates, gmt and daily.bin disagree",
            dir.display()
        ));
    }
    let cells = values.len() / (n * 4);
    let mut days = DailyBox::default();
    let mut year_sum: BTreeMap<i32, (f64, usize)> = BTreeMap::new();
    for (d, date) in dates.iter().enumerate() {
        let year: i32 = date
            .get(0..4)
            .and_then(|v| v.parse().ok())
            .ok_or("bad date")?;
        let month: u8 = date
            .get(5..7)
            .and_then(|v| v.parse().ok())
            .ok_or("bad date")?;
        let mut acc = [0.0f64; 4];
        let mut count = 0usize;
        for c in 0..cells {
            let v: Vec<f64> = (0..4)
                .map(|k| f64::from(values[(d * cells + c) * 4 + k]))
                .collect();
            if v.iter().all(|x| x.is_finite() && x.abs() < 1e10) {
                for k in 0..4 {
                    acc[k] += v[k];
                }
                count += 1;
            }
        }
        if count == 0 {
            return Err(format!("{}: no valid cell on {date}", dir.display()));
        }
        let c = count as f64;
        // daily.bin variables: t_min [C], t_max [C], precipitation [mm/day], relative humidity [%].
        days.push(year, month, acc[0] / c, acc[1] / c, acc[3] / c, acc[2] / c);
        let e = year_sum.entry(year).or_default();
        e.0 += gmt[d];
        e.1 += 1;
    }
    let global_k = year_sum
        .into_iter()
        .filter(|(_, (_, n))| *n >= 360)
        .map(|(y, (s, n))| (y, s / n as f64))
        .collect();
    Ok(Converted { days, global_k })
}

fn concat(a: &Converted, b: &Converted) -> Converted {
    let mut days = a.days.clone();
    for i in 0..b.days.len() {
        days.push(
            b.days.year[i],
            b.days.month[i],
            b.days.t_min_c[i],
            b.days.t_max_c[i],
            b.days.relative_humidity_percent[i],
            b.days.precipitation_mm[i],
        );
    }
    let mut global_k = a.global_k.clone();
    global_k.extend(b.global_k.iter().map(|(&y, &v)| (y, v)));
    Converted { days, global_k }
}

fn patterns(options: &Options) -> Result<(), String> {
    let data = Path::new(need(options, "data")?);
    let out = need(options, "out")?;
    let unit = options.0.get("unit").map_or("*", String::as_str);
    let base = options.years("base", (1985, 2014))?;
    let half_width: i32 = options.get("half-width", 10)?;
    let quantile: f64 = options.get("quantile", 0.95)?;
    let wet_mm: f64 = options.get("wet-mm", 1.0)?;
    if Path::new(out).exists() {
        return Err(format!("{out} exists; refusing to overwrite"));
    }

    let mut models: Vec<String> = fs::read_dir(data)
        .map_err(|e| format!("{}: {e}", data.display()))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("historical").is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    models.sort();
    if models.is_empty() {
        return Err(format!(
            "no model with a historical run in {}",
            data.display()
        ));
    }
    let mut fitted: Vec<ModelPattern> = Vec::new();
    for model in &models {
        let hist = read_converted(&data.join(model).join("historical"))?;
        let thr = pattern_fit::heavy_threshold(&hist.days, base, wet_mm, quantile)
            .ok_or_else(|| format!("{model}: no wet days in the baseline"))?;
        let mut scenarios: Vec<String> = fs::read_dir(data.join(model))
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("ssp"))
            .collect();
        scenarios.sort();
        let mut runs = Vec::new();
        for (i, scenario) in scenarios.iter().enumerate() {
            let future = read_converted(&data.join(model).join(scenario))?;
            let joined = concat(&hist, &future);
            let fields = pattern_fit::monthly_fields(&joined.days, thr);
            runs.push(ModelRun {
                global_k: joined.global_k,
                fields,
                // History is counted once, in the first scenario run.
                fit_from: if i == 0 { 0 } else { 2015 },
            });
        }
        let p = pattern_fit::fit_model(&runs, base, half_width, thr)?;
        let annual = |q: Quantity| p.slope[q_index(q)].iter().sum::<f64>() / 12.0;
        println!(
            "{model}: {} scenarios, {} fitted years, warming range {:.2}..{:.2} K, P_heavy {:.1} mm; annual mean slopes: t_min {:.2}, t_max {:.2}, precipitation {:+.1} %/K, heavy {:+.1} %/K",
            scenarios.len(),
            p.years,
            p.warming_range_k.0,
            p.warming_range_k.1,
            p.heavy_threshold_mm,
            annual(Quantity::TMin),
            annual(Quantity::TMax),
            100.0 * annual(Quantity::Precipitation),
            100.0 * annual(Quantity::PrecipitationHeavy)
        );
        fitted.push(p);
    }
    let ensemble = PatternEnsemble::combine(&fitted).ok_or("no models fitted")?;
    print_ensemble(&ensemble);
    let mut table = BTreeMap::new();
    table.insert(unit.to_string(), ensemble);
    if let Some(parent) = Path::new(out).parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(out, pattern_fit::write_table(&table)).map_err(|e| e.to_string())?;
    println!("patterns written to {out}");
    Ok(())
}

fn q_index(q: Quantity) -> usize {
    Quantity::ALL.iter().position(|&x| x == q).unwrap()
}

fn print_ensemble(e: &PatternEnsemble) {
    println!(
        "multi-model pattern ({} models, heavy-day threshold {:.1} mm); mean (sd) per month",
        e.models, e.heavy_day_mm
    );
    println!(
        "month  t_min K/K     t_max K/K     RH %/K        e_a %/K       P %/K         P light %/K   P heavy %/K"
    );
    for m in 1..=12u8 {
        let cell = |q: Quantity, scale: f64| {
            format!(
                "{:+6.2} ({:4.2})",
                scale * e.get(q, m),
                scale * e.spread(q, m)
            )
        };
        println!(
            "{m:>5}  {}  {}  {}  {}  {}  {}  {}",
            cell(Quantity::TMin, 1.0),
            cell(Quantity::TMax, 1.0),
            cell(Quantity::RelativeHumidity, 100.0),
            cell(Quantity::VapourPressure, 100.0),
            cell(Quantity::Precipitation, 100.0),
            cell(Quantity::PrecipitationLight, 100.0),
            cell(Quantity::PrecipitationHeavy, 100.0),
        );
    }
}

// --- global temperature ------------------------------------------------------------------------

/// The game's global warming: observed series, and the FaIR run of the scenario table from the year
/// after the record to `until`.
fn build_warming(options: &Options, until: i32) -> Result<(GlobalWarming, ClimateEngine), String> {
    let obs = GlobalWarming::parse_observed(&read(need(options, "obs")?)?)?;
    let window: usize = options.get("window", 20)?;
    let basis = match options.0.get("basis").map_or("observed", String::as_str) {
        "observed" => HistoricalBasis::Observed,
        "fair" => HistoricalBasis::Fair,
        other => return Err(format!("unknown --basis {other:?}")),
    };
    let mut warming = GlobalWarming::new(obs, window, basis);
    let table = ScenarioTable::parse(&read(need(options, "scenario")?)?)?;
    let ledger = EmissionsLedger::new(table);
    let start = warming.anchor_year() + 1;
    let mut engine = ClimateEngine::new(Params::default(), ledger, start)?;
    while engine.next_year() <= until {
        engine.advance()?;
    }
    engine.fill(&mut warming);
    Ok((warming, engine))
}

fn gmt(options: &Options) -> Result<(), String> {
    let until: i32 = options.get("until", 2100)?;
    let first: i32 = options.get("first", 1950)?;
    let (warming, engine) = build_warming(options, until)?;
    let obs = GlobalWarming::parse_observed(&read(need(options, "obs")?)?)?;
    println!("year,observed_k,fair_k,t_hist_k,t_game_k");
    for y in first..=until {
        let f = |v: Option<f64>| v.map_or(String::from("-"), |x| format!("{x:.3}"));
        println!(
            "{y},{},{},{},{}",
            f(obs.get(&y).copied()),
            f(engine.temperature_k(y)),
            f(warming.historical_k(y)),
            f(warming.game_k(y))
        );
    }
    // The decision on T_hist: observed against FaIR over the record.
    let mean = |a: i32, b: i32, g: &dyn Fn(i32) -> Option<f64>| {
        let v: Vec<f64> = (a..=b).filter_map(g).collect();
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    for (a, b) in [(1981, 2010), (2001, 2020), (2011, 2020)] {
        println!(
            "# {a}-{b}: observed {:.3} K, FaIR {:.3} K above 1850-1900",
            mean(a, b, &|y| obs.get(&y).copied()),
            mean(a, b, &|y| engine.temperature_k(y))
        );
    }
    Ok(())
}

// --- perturbed forcing -----------------------------------------------------------------------------

/// Warming of a weather year, K.
type WarmingOfYear = Box<dyn Fn(i32) -> Result<f64, String>>;

fn perturb(options: &Options) -> Result<(), String> {
    let forcing_dir = need(options, "forcing")?;
    let out = need(options, "out")?;
    let patterns = PatternTable::parse(&read(need(options, "pattern")?)?)?;
    let limit_cc = options.get("limit-cc", 0u8)? == 1;
    if Path::new(out).exists() {
        return Err(format!("{out} exists; refusing to overwrite"));
    }
    let meta: serde_json::Value =
        serde_json::from_str(&read(&format!("{forcing_dir}/forcing.json"))?)
            .map_err(|e| e.to_string())?;
    let units = meta["units"]
        .as_u64()
        .ok_or("forcing.json has no unit count")? as usize;
    let dates: Vec<String> = read(&format!("{forcing_dir}/dates.txt"))?
        .lines()
        .map(str::to_string)
        .collect();
    let mut values = read_f32(&format!("{forcing_dir}/forcing.bin"))?;
    const VARS: usize = 6;
    if values.len() != dates.len() * units * VARS {
        return Err("forcing package size does not match dates and units".into());
    }

    // Warming per weather year.
    let year_of = |d: &str| -> Result<i32, String> {
        d.get(0..4)
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("bad date {d:?}"))
    };
    let (dt_of_year, description): (WarmingOfYear, String) = if let Some(k) =
        options.0.get("delta-k")
    {
        let k: f64 = k.parse().map_err(|_| "bad --delta-k")?;
        (
            Box::new(move |_| Ok(k)),
            format!("constant {k:+} K of global warming"),
        )
    } else {
        let game_year: i32 = need(options, "game-year")?
            .parse()
            .map_err(|_| "bad --game-year")?;
        let (warming, _) = build_warming(options, game_year)?;
        (
            Box::new(move |y| {
                warming.warming_for_day(y, game_year).ok_or_else(|| {
                    format!("no global temperature for weather year {y} or game year {game_year}")
                })
            }),
            format!("game year {game_year}: T_game minus T_hist of the weather year"),
        )
    };
    let mut dt_cache: BTreeMap<i32, f64> = BTreeMap::new();
    let unit_patterns: Vec<ClimatePattern> = (0..units)
        .map(|u| {
            patterns
                .pattern(&u.to_string(), limit_cc)
                .ok_or_else(|| format!("no pattern for unit {u} and no default entry"))
        })
        .collect::<Result<_, _>>()?;

    for (d, date) in dates.iter().enumerate() {
        let year = year_of(date)?;
        let month: u8 = date
            .get(5..7)
            .and_then(|v| v.parse().ok())
            .ok_or("bad date")?;
        let dt = match dt_cache.get(&year) {
            Some(&v) => v,
            None => {
                let v = dt_of_year(year)?;
                dt_cache.insert(year, v);
                v
            }
        };
        for (u, pattern) in unit_patterns.iter().enumerate() {
            let at = (d * units + u) * VARS;
            let v = |k: usize| f64::from(values[at + k]);
            let day = DailyWeather {
                precipitation_mm: v(0),
                t_min_c: v(1),
                t_max_c: v(2),
                vapour_pressure_kpa: v(3),
                solar_radiation_mj: v(4),
                wind_2m_ms: v(5),
                pressure_kpa: 96.0,
            };
            let w = pattern.apply(&day, month, dt);
            for (k, x) in [
                w.precipitation_mm,
                w.t_min_c,
                w.t_max_c,
                w.vapour_pressure_kpa,
                w.solar_radiation_mj,
                w.wind_2m_ms,
            ]
            .into_iter()
            .enumerate()
            {
                values[at + k] = x as f32;
            }
        }
    }

    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    fs::write(format!("{out}/forcing.bin"), bytes).map_err(|e| e.to_string())?;
    fs::write(format!("{out}/dates.txt"), dates.join("\n") + "\n").map_err(|e| e.to_string())?;
    let mut meta = meta;
    let dts: Vec<f64> = dt_cache.values().copied().collect();
    meta["perturbation"] = serde_json::json!({
        "warming": description,
        "pattern": need(options, "pattern")?,
        "limit_to_clausius_clapeyron": limit_cc,
        "dt_k_min": dts.iter().cloned().fold(f64::INFINITY, f64::min),
        "dt_k_max": dts.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
    });
    fs::write(
        format!("{out}/forcing.json"),
        serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "perturbed forcing written to {out}: {description}; dT {:.2} to {:.2} K over {} weather years",
        dts.iter().cloned().fold(f64::INFINITY, f64::min),
        dts.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        dts.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONTH_DAYS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

    /// Writes a converted run of two cells with a known trend: global warming `g(year)`, local
    /// t_min/t_max change of 1.25 and 1.5 K per K, relative humidity falling 0.5 % per K, a light
    /// and a heavy wet day per month changing by -3 % and +7 % per K.
    fn write_run(
        dir: &Path,
        years: std::ops::RangeInclusive<i32>,
        g: &dyn Fn(i32) -> f64,
        scale: f64,
    ) {
        fs::create_dir_all(dir).unwrap();
        let (mut dates, mut gmt, mut bin) = (String::new(), String::new(), Vec::<u8>::new());
        for y in years {
            let x = g(y);
            for (m, days) in MONTH_DAYS.iter().enumerate() {
                for d in 1..=*days {
                    dates.push_str(&format!("{y:04}-{:02}-{d:02}\n", m + 1));
                    gmt.push_str(&format!("{}\n", 287.0 + x));
                    let p = match d {
                        3 => 30.0 * (1.0 + 0.07 * x),
                        1..=10 => 3.0 * (1.0 - 0.03 * x),
                        _ => 0.0,
                    };
                    for cell in 0..2 {
                        let shift = 0.1 * f64::from(cell);
                        let v = [
                            1.0 + m as f64 + scale * 1.25 * x + shift,
                            8.0 + m as f64 + scale * 1.5 * x + shift,
                            p,
                            70.0 - 0.5 * x * 0.01 * 70.0 / 0.7,
                        ];
                        for k in v {
                            bin.extend((k as f32).to_le_bytes());
                        }
                    }
                }
            }
        }
        fs::write(dir.join("dates.txt"), dates).unwrap();
        fs::write(dir.join("gmt.txt"), gmt).unwrap();
        fs::write(dir.join("daily.bin"), bin).unwrap();
    }

    #[test]
    fn patterns_command_recovers_a_known_pattern() {
        let root =
            std::env::temp_dir().join(format!("upstream-climate-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let hist = |y: i32| 0.015 * f64::from(y - 1951);
        let g126 = |y: i32| hist(2014) + 0.01 * f64::from(y - 2014);
        let g370 = |y: i32| hist(2014) + 0.035 * f64::from(y - 2014);
        for model in ["model-a", "model-b"] {
            write_run(
                &root.join(model).join("historical"),
                1951..=2014,
                &hist,
                1.0,
            );
            write_run(&root.join(model).join("ssp126"), 2015..=2100, &g126, 1.0);
            write_run(&root.join(model).join("ssp370"), 2015..=2100, &g370, 1.0);
        }
        let out = root.join("patterns.csv");
        run(
            "patterns",
            &[
                "--data".into(),
                root.to_string_lossy().into_owned(),
                "--out".into(),
                out.to_string_lossy().into_owned(),
                // 10 % of the wet days are heavy, so the 0.9 quantile lies between the clusters.
                "--quantile".into(),
                "0.9".into(),
            ],
        )
        .unwrap();
        let table = pattern_fit::parse_table(&fs::read_to_string(&out).unwrap()).unwrap();
        let e = &table["*"];
        assert_eq!(e.models, 2);
        for m in 1..=12u8 {
            assert!((e.get(Quantity::TMin, m) - 1.25).abs() < 1e-3);
            assert!((e.get(Quantity::TMax, m) - 1.5).abs() < 1e-3);
            assert!((e.get(Quantity::PrecipitationHeavy, m) - 0.07).abs() < 6e-3);
            assert!((e.get(Quantity::PrecipitationLight, m) + 0.03).abs() < 3e-3);
            assert!(e.get(Quantity::RelativeHumidity, m) < 0.0);
            assert!(e.spread(Quantity::TMin, m) < 1e-6); // identical models
        }
        // Refuses to overwrite.
        assert!(
            run(
                "patterns",
                &[
                    "--data".into(),
                    root.to_string_lossy().into_owned(),
                    "--out".into(),
                    out.to_string_lossy().into_owned()
                ]
            )
            .is_err()
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
