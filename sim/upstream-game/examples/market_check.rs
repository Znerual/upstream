//! Checks of the share market and of the news against the prototype and the record (`docs/modules/market.md`, section 6):
//!
//! `cargo run --release -p upstream-game --example market_check -- <regions/x> <regions/common> <inputs> <package dir>
//!  <held-out regimes> [targets.csv]`
//!
//! Prints the facts of 400 paths over 75 years, the held-out test of the fan with the parameters to 2012, the fan and the cost of
//! a season. The regimes are those estimated to 2012: `calm,stress,start,end`. The table of the targets (`fact,record,low,high,python`)
//! stays outside the repository, because the yearly bands rest on data that may not ship.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use upstream_game::data::Config;
use upstream_game::economy2::cycle::{AREA_CONFIDENCE, AREA_GDP, Cycle, CycleState, quarter_index};
use upstream_game::economy2::estimate::{self, Record, quantile};
use upstream_game::economy2::{self, Model, tables};
use upstream_game::market::process::{Level, News, Process, drawn};
use upstream_game::market::{self, Market};
use upstream_game::rng;
use upstream_game::state::CountryState;
use upstream_game::summary::SeasonSummary;
use upstream_game::turn::Event;

type Failure = Box<dyn std::error::Error>;
const PATHS: usize = 400;
const QUARTERS: usize = 300;

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [region, common, inputs, package, regimes, rest @ ..] = args.as_slice() else {
        return Err(
            "market_check <region> <common> <inputs> <package dir> <regimes> [targets.csv]".into(),
        );
    };
    let mut cfg = Config::load(Path::new(common), Path::new(region))?;
    let eco = cfg.economy2.as_mut().ok_or("no economy2.toml")?;
    eco.country.enabled = true;
    eco.attach(Path::new(package))?;
    let m = cfg.market.as_mut().ok_or("no market.toml")?;
    m.country.enabled = true;
    m.attach(cfg.economy2.as_ref());
    let text = std::fs::read_to_string(Path::new(common).join("news.toml"))?;
    cfg.news = upstream_game::news::rules::parse(&text, "enabled = true")?;
    let model = economy2::model(&cfg).ok_or("no folder economy/")?.clone();
    let market = cfg.market.as_ref().ok_or("no market")?;
    let targets = rest.first().map(std::fs::read_to_string).transpose()?;
    facts(market, &model, targets.as_deref().unwrap_or_default())?;
    held_out(market, Path::new(inputs), regimes)?;
    season(&cfg, &model)
}

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

/// Central moment of order `k`.
fn moment(x: &[f64], k: i32) -> f64 {
    let m = mean(x);
    x.iter().map(|v| (v - m).powi(k)).sum::<f64>() / x.len() as f64
}

fn deviation(x: &[f64]) -> f64 {
    (moment(x, 2) * x.len() as f64 / (x.len() as f64 - 1.0)).sqrt()
}

fn autocorrelation(x: &[f64], k: usize) -> f64 {
    let m = mean(x);
    let c: f64 = x.iter().zip(&x[k..]).map(|(a, b)| (a - m) * (b - m)).sum();
    c / (moment(x, 2) * x.len() as f64)
}

fn correlation(x: &[f64], y: &[f64]) -> f64 {
    let (a, b) = (mean(x), mean(y));
    let c: f64 = x.iter().zip(y).map(|(x, y)| (x - a) * (y - b)).sum();
    c / x.len() as f64 / (moment(x, 2) * moment(y, 2)).sqrt()
}

fn kurtosis(x: &[f64]) -> f64 {
    moment(x, 4) / moment(x, 2).powi(2) - 3.0
}

fn quantile_of(mut x: Vec<f64>, p: f64) -> f64 {
    x.sort_by(f64::total_cmp);
    quantile(&x, p)
}

/// Deepest fall in percent, longest time below an old peak in steps, number of falls of 40 % and more.
fn falls(returns: &[f64]) -> (f64, usize, usize) {
    let (mut level, mut peak, mut deepest) = (0.0, 0.0f64, 0.0f64);
    let (mut run, mut longest, mut count, mut inside) = (0, 0, 0, false);
    for r in returns {
        level += r;
        peak = peak.max(level);
        let below: f64 = level - peak;
        deepest = deepest.min(below);
        run = if below < -1e-10 { run + 1 } else { 0 };
        longest = longest.max(run);
        if below < 100.0 * 0.6f64.ln() && !inside {
            count += 1;
            inside = true;
        }
        inside &= below < -1e-10;
    }
    (100.0 * ((deepest / 100.0).exp() - 1.0), longest, count)
}

/// The facts of `facts.py` and `market_sim.py` for the levels and the output of one path.
fn path_facts(
    process: &Process,
    path: &[(f64, f64)],
    trend: f64,
    dividend: f64,
) -> Vec<(&'static str, f64)> {
    let change = |f: fn(&(f64, f64)) -> f64| -> Vec<f64> {
        let mut last = 0.0;
        let step = |x| {
            let d = f(x) - last;
            last = f(x);
            d
        };
        path.iter().map(step).collect()
    };
    let (r, y) = (change(|p| p.0), change(|p| p.1));
    let absolute: Vec<f64> = r.iter().map(|x| x.abs()).collect();
    let year = |x: &[f64]| -> Vec<f64> {
        let years = x.as_chunks::<4>().0.iter();
        years.map(|c| c.iter().sum()).collect()
    };
    let (ry, yy) = (year(&r), year(&y));
    let (depth, below, count) = falls(&r);
    let n = r.len();
    // Price over the dividends: those follow the profits of five years.
    let mut value = 0.0;
    let profits: Vec<f64> = (0..n)
        .map(|t| {
            let at = |k: usize| t.checked_sub(k).map_or(0.0, |i| path[i].1);
            value += trend + process.profit([at(0), at(1), at(2)]);
            value
        })
        .collect();
    let ratio: Vec<f64> = (20..n)
        .map(|t| path[t].0 - mean(&profits[t - 19..=t]))
        .collect();
    let middle = quantile_of(ratio.clone(), 0.5);
    let pd = |p| 100.0 / dividend * ((quantile_of(ratio.clone(), p) - middle) / 100.0).exp();
    let yearly: Vec<f64> = ratio.iter().step_by(4).copied().collect();
    vec![
        ("mean", 4.0 * mean(&r)),
        ("vol", 2.0 * deviation(&r)),
        ("exkurt", kurtosis(&r)),
        ("worst", r.iter().copied().fold(f64::INFINITY, f64::min)),
        ("ac1", autocorrelation(&r, 1)),
        ("ac_abs1", autocorrelation(&absolute, 1)),
        (
            "ac_abs4",
            (1..5).map(|k| autocorrelation(&absolute, k)).sum::<f64>() / 4.0,
        ),
        ("corr_gdp_0q", correlation(&r, &y)),
        ("corr_gdp_1q", correlation(&r[..n - 1], &y[1..])),
        ("mean_y", 4.0 * mean(&r)),
        ("vol_y", deviation(&ry)),
        ("ac1_y", autocorrelation(&ry, 1)),
        ("exkurt_y", kurtosis(&ry)),
        ("dd", depth),
        ("dd_years", below as f64 / 4.0),
        ("n40_100y", count as f64 * 400.0 / n as f64),
        ("pd_lo", pd(0.05)),
        ("pd_hi", pd(0.95)),
        ("pd_ac1", autocorrelation(&yearly, 1)),
        ("corr_gdp_0y", correlation(&ry, &yy)),
        ("corr_gdp_1y", correlation(&ry[..ry.len() - 1], &yy[1..])),
    ]
}

fn facts(market: &Market, model: &Model, targets: &str) -> Result<(), Failure> {
    let process = market.process.as_ref().ok_or("market is off")?;
    let next = quarter_index("2027Q1").ok_or("quarter")?;
    let start = (CycleState::default(), Level::default(), 0.0, [0.0; 2]);
    let paths: Vec<Vec<(f64, f64)>> = (0..PATHS)
        .map(|k| {
            let mut seed = 1000 + k as u64;
            market::path(model, process, start, (next, QUARTERS), &mut seed)
        })
        .collect();
    let used: Vec<f64> = (0..QUARTERS as i32)
        .filter_map(|t| {
            let year = (next + t).div_euclid(4);
            model.tables.trend.iter().rfind(|r| r.0 <= year)
        })
        .map(|r| r.1 / 4.0)
        .collect();
    let dividend = market.rules.dividends.yield_percent.value;
    let mut all: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    let mut order = Vec::new();
    for p in &paths {
        let list = path_facts(process, p, mean(&used), dividend);
        order = list.iter().map(|x| x.0).collect();
        for (name, x) in list {
            all.entry(name).or_default().push(x);
        }
    }
    println!("## Facts, median of {PATHS} paths of 75 years (5 to 95 %); * outside the band");
    let bands: Vec<Vec<&str>> = targets
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect())
        .collect();
    let mut inside = 0;
    for name in &order {
        let q = |p| quantile_of(all[name].clone(), p);
        let row = bands.iter().find(|b| b[0] == *name);
        let numbers: Vec<f64> = row.map_or(Vec::new(), |b| {
            b[1..].iter().filter_map(|x| x.parse().ok()).collect()
        });
        let (mut mark, mut text) = ("", String::new());
        if let [record, low, high, python] = numbers[..] {
            let ok = (low..=high).contains(&q(0.5));
            inside += usize::from(ok);
            mark = if ok { "" } else { "*" };
            text = format!(" | record {record} band {low} to {high} prototype {python}");
        }
        println!(
            "{name}: {:.2}{mark} ({:.2} to {:.2}){text}",
            q(0.5),
            q(0.05),
            q(0.95)
        );
    }
    if !bands.is_empty() {
        println!("inside: {inside} of {}", order.len());
    }
    print!("Fan, start = 1:");
    for t in [99, 199, 299] {
        let v: Vec<f64> = paths.iter().map(|p| (p[t].0 / 100.0).exp()).collect();
        let q = |p| quantile_of(v.clone(), p);
        print!(
            " {} years {:.2} ({:.2} to {:.2});",
            (t + 1) / 4,
            q(0.5),
            q(0.05),
            q(0.95)
        );
    }
    println!();
    Ok(())
}

fn crps(sorted: &[f64], y: f64) -> f64 {
    let n = sorted.len() as f64;
    let spread: f64 = sorted
        .iter()
        .enumerate()
        .map(|(i, x)| (2.0 * i as f64 + 1.0 - n) * x)
        .sum();
    sorted.iter().map(|x| (x - y).abs()).sum::<f64>() / n - spread / (n * n)
}

/// Everything estimated to 2012, origins 2012Q4 to the end of the record of the shares.
fn held_out(market: &Market, inputs: &Path, regimes: &str) -> Result<(), Failure> {
    let read = |n: &str| std::fs::read_to_string(inputs.join(n));
    let model = market.process.as_ref().ok_or("market is off")?;
    let quarter = |t: &str| quarter_index(t).ok_or("quarter");
    let end = quarter("2012Q4")?;
    let record = Record::parse(
        &read("quarterly.csv")?,
        (quarter("2020Q1")?, quarter("2021Q4")?),
    )?;
    let tables = tables::national(&read("io.csv")?, &read("io_totals.csv")?)?;
    let weights = tables.get(&2010).ok_or("no table of 2010")?.weights();
    let est = estimate::estimate(&record, end, true)?;
    let residuals = estimate::with_identity(&record, &est, &weights);
    let crisis = [quarter("2008Q4")?, quarter("2009Q1")?, quarter("2009Q2")?];
    let cycle = Cycle::prepare(
        est.equations.clone(),
        weights,
        &residuals,
        &crisis,
        0.25 / 15.0,
    )?;
    let known: Vec<_> = market
        .record
        .iter()
        .filter(|r| r.quarter <= end)
        .copied()
        .collect();
    let (mut x, mut y) = (Vec::new(), Vec::new());
    for r in &known {
        if let Some((_, e)) = residuals.iter().find(|e| e.0 == r.quarter) {
            x.push(vec![1.0, e[AREA_GDP], e[AREA_CONFIDENCE]]);
            y.push(r.total);
        }
    }
    let b = estimate::least_squares(&x, &y).ok_or("regression")?;
    let values: Vec<f64> = known.iter().filter_map(|r| r.valuation).collect();
    let mut rules = market.rules.clone();
    let p = &mut rules.process;
    let r: Vec<f64> = regimes
        .split(',')
        .map(str::parse)
        .collect::<Result<_, _>>()?;
    let [calm, stress, start, stop] = r[..] else {
        return Err("regimes: calm,stress,start,end".into());
    };
    (p.calm_deviation.value, p.stress_deviation.value) = (calm, stress);
    (p.stress_start.value, p.stress_end.value) = (start, stop);
    (
        p.return_on_growth_surprise.value,
        p.return_on_confidence_surprise.value,
    ) = (b[1], b[2]);
    p.valuation_persistence.value = autocorrelation(&values, 1);
    println!(
        "## Held out: loadings {:.1} and {:.1}, persistence {:.3}, {} quarters",
        b[1],
        b[2],
        p.valuation_persistence.value,
        y.len()
    );
    let process = Process::new(&rules, &market.country, &known, &residuals, &cycle);
    assert!(process.rest.len() <= model.rest.len());
    let usual = mean(&values);
    let past: Vec<f64> = known.iter().map(|r| r.total).collect();
    let means = record.means(end);
    let last = market.record.last().ok_or("record")?.quarter;
    let horizons = [1usize, 4, 8, 20];
    let mut rows: BTreeMap<(usize, &str), Vec<(f64, bool)>> = BTreeMap::new();
    for o in end..last {
        let Some(row) = record.at(o) else { continue };
        let now = std::array::from_fn(|k| row[k] - means[k]);
        let valuation = market
            .record
            .iter()
            .find(|r| r.quarter == o)
            .and_then(|r| r.valuation);
        let mut seed = o as u64;
        let mut paths = vec![Vec::new(); 1000];
        let mut draws = vec![Vec::new(); 1000];
        for (path, draw) in paths.iter_mut().zip(&mut draws) {
            let mut s = CycleState {
                now,
                crisis_left: 0,
            };
            let mut level = Level {
                valuation: valuation.unwrap_or(usual) - usual,
                ..Level::default()
            };
            let gap = now[economy2::cycle::GAP];
            let mut d = [gap; 3];
            let (mut sum, mut other) = (0.0, 0.0);
            for _ in 0..20 {
                let before = s;
                let q = cycle.step(&mut s, &mut seed, &[0.0; economy2::cycle::SHOCKS]);
                d = [s.now[economy2::cycle::GAP], d[0], d[1]];
                let news = News {
                    // As in the prototype: 0.8 % a year.
                    profit: 0.2 + process.profit(d),
                    surprise: drawn(&cycle, &before, &s).0,
                    quarter: q,
                    crisis: q.is_some_and(|q| cycle.quarters.1.contains(&q)),
                };
                sum += process.step(&mut level, &news, &mut seed).total;
                path.push(sum);
                other += past[(rng::next_f64(&mut seed) * past.len() as f64) as usize];
                draw.push(other);
            }
        }
        for h in horizons {
            if o + h as i32 > last {
                continue;
            }
            let window = o + 1..=o + h as i32;
            let real: f64 = market
                .record
                .iter()
                .filter(|r| window.contains(&r.quarter))
                .map(|r| r.total)
                .sum();
            for (name, list) in [("model", &paths), ("draws", &draws)] {
                let mut v: Vec<f64> = list.iter().map(|p| p[h - 1]).collect();
                v.sort_by(f64::total_cmp);
                let band = quantile(&v, 0.1)..=quantile(&v, 0.9);
                rows.entry((h, name))
                    .or_default()
                    .push((crps(&v, real), band.contains(&real)));
            }
        }
    }
    for ((h, name), v) in &rows {
        let error: Vec<f64> = v.iter().map(|x| x.0).collect();
        let hit = v.iter().filter(|x| x.1).count() as f64 / v.len() as f64;
        println!(
            "h={h} {name}: CRPS {:.2}, in the 80 % band {hit:.2}, n {}",
            mean(&error),
            v.len()
        );
    }
    Ok(())
}

/// The cost of a season with the full model, a flood in every season, and of the fan.
fn season(cfg: &Config, model: &Model) -> Result<(), Failure> {
    let mut st = CountryState::new(cfg, 1);
    let calm = SeasonSummary::calm(st.population);
    let events = [Event::Flood {
        unit: 1,
        return_years: 50.0,
        damage_meur: 100.0,
        fund_meur: 10.0,
    }];
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
    while st.year() < 2100 {
        let before = market::before(cfg, &st);
        let economy = economy2::step(cfg, &mut st, &calm, &[], 1.0);
        let t = Instant::now();
        let r = market::step(cfg, &mut st, before, economy.as_ref(), &[]);
        a.push(t.elapsed().as_secs_f64() * 1e3);
        let season = st.season;
        let t = Instant::now();
        upstream_game::news::step(
            cfg,
            &mut st,
            season,
            &calm,
            &events,
            economy.as_ref(),
            r.as_ref(),
        );
        b.push(t.elapsed().as_secs_f64() * 1e3);
        for i in st
            .news
            .iter()
            .flat_map(|n| &n.items)
            .filter(|i| i.season == season)
        {
            *kinds.entry(i.kind.clone()).or_default() += 1;
        }
        st.season += 1;
    }
    println!("## Cost of a season, ms: median, 95 %, largest");
    for (name, v) in [("market", a), ("news", b)] {
        let q = |p| quantile_of(v.clone(), p);
        println!("{name}: {:.4} {:.4} {:.4}", q(0.5), q(0.95), q(1.0));
    }
    println!("items of a campaign to 2100: {kinds:?}");
    let market = cfg.market.as_ref().ok_or("market")?;
    let s = st.market.as_ref().ok_or("state")?;
    println!(
        "listed firms: {}, failed at the end: {}",
        s.shares.len(),
        s.shares.iter().filter(|x| x.failed.is_some()).count()
    );
    let t = Instant::now();
    let fan = market.fan(model, &st, 75);
    println!(
        "fan of {} years: {:.1} ms",
        fan.len(),
        t.elapsed().as_secs_f64() * 1e3
    );
    Ok(())
}
