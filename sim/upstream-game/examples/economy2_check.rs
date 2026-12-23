//! Checks of the economic model against its prototype and the record (`docs/modules/economy.md`, section 7):
//!
//! `cargo run --release -p upstream-game --example economy2_check -- <regions/x> <regions/common> <inputs> <package dir>`
//!
//! Prints the backtest of the forecasts, the shadow run on the record, the fan of 200 paths over 80 years, the flood case,
//! the reaction of the insolvencies and the cost of a season. `<package dir>` holds the folder `economy/`.

use std::path::Path;
use std::time::Instant;

use upstream_game::data::Config;
use upstream_game::economy2::cycle::{self, GAP};
use upstream_game::economy2::estimate::{self, ForecastError, Record};
use upstream_game::economy2::firms::Conditions;
use upstream_game::economy2::rules::TrendSource;
use upstream_game::economy2::shock::{Disturbance, Outage, WEEKS};
use upstream_game::economy2::{self, Model, tables};
use upstream_game::state::CountryState;
use upstream_game::summary::SeasonSummary;
use upstream_game::turn::{Decisions, resolve_turn};

type Failure = Box<dyn std::error::Error>;

fn rms(v: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = v.collect();
    (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
}

fn mean_sd(v: &[f64]) -> (f64, f64) {
    let m = v.iter().sum::<f64>() / v.len() as f64;
    let s = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0);
    (m, s.sqrt())
}

fn quantiles(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(f64::total_cmp);
    let q = |p| estimate::quantile(&v, p);
    (q(0.5), q(0.05), q(0.95))
}

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [region, common, inputs, package] = args.as_slice() else {
        return Err("economy2_check <region> <common> <inputs> <package dir>".into());
    };
    let mut cfg = Config::load(Path::new(common), Path::new(region))?;
    let eco = cfg.economy2.as_mut().ok_or("no economy2.toml")?;
    eco.country.enabled = true;
    eco.attach(Path::new(package))?;
    let model = economy2::model(&cfg).ok_or("no folder economy/")?.clone();
    backtest(Path::new(inputs), &model)?;
    shadow(&cfg)?;
    projection(&cfg)?;
    price_channel(&mut cfg)?;
    trend(&mut cfg)?;
    fan(&model);
    flood(&model);
    extremes(&model);
    outages(&model);
    insolvencies(&model);
    Ok(())
}

fn backtest(inputs: &Path, model: &Model) -> Result<(), Failure> {
    let read = |n: &str| std::fs::read_to_string(inputs.join(n));
    let record = Record::parse(&read("quarterly.csv")?, model.rules.excluded())?;
    let tables = tables::national(&read("io.csv")?, &read("io_totals.csv")?)?;
    let (first, last) = (
        *tables.keys().next().ok_or("no tables")?,
        *tables.keys().last().ok_or("no tables")?,
    );
    // The table of a year is published about four years later.
    let weights = |year: i32| tables[&(year - 4).clamp(first, last)].weights();
    let quarter = |t: &str| cycle::quarter_index(t).ok_or("quarter");
    let all = estimate::backtest(
        &record,
        (quarter("2006Q1")?, quarter("2024Q3")?),
        8,
        60,
        &weights,
    )?;
    println!("## Backtest, RMSE of cumulated GDP growth, points");
    for (name, a, b) in [
        ("2006-2017", "2006Q1", "2017Q4"),
        ("2010-2017", "2010Q1", "2017Q4"),
        ("2022-2024", "2022Q1", "2024Q3"),
        ("all", "2006Q1", "2024Q3"),
    ] {
        let range = quarter(a)?..=quarter(b)?;
        for h in [1, 4, 8] {
            let v: Vec<&ForecastError> = all
                .iter()
                .filter(|e| e.horizon == h && range.contains(&e.origin))
                .collect();
            let col = |f: fn(&ForecastError) -> f64| v.iter().map(|e| f(e)).collect::<Vec<f64>>();
            let (m, ar) = (col(|e| e.model), col(|e| e.autoregression));
            println!(
                "{name} n={} h={h}: model {:.2} with gap {:.2} AR(1) {:.2} mean {:.2} zero {:.2}; DM {:.2}; in 80 % band {:.0} %",
                v.len(),
                rms(m.iter().copied()),
                rms(col(|e| e.with_gap).into_iter()),
                rms(ar.iter().copied()),
                rms(col(|e| e.mean).into_iter()),
                rms(col(|e| e.zero).into_iter()),
                estimate::diebold_mariano(&m, &ar, h),
                100.0 * v.iter().filter(|e| e.inside).count() as f64 / v.len() as f64
            );
        }
    }
    Ok(())
}

/// The seasons from 1961 to 2100 with calm summaries: the shadow on the record and the cost of a season.
fn shadow(cfg: &Config) -> Result<(), Failure> {
    let mut st = CountryState::new(cfg, 1);
    let calm = SeasonSummary::calm(st.population);
    let (mut model, mut record, mut time) = (Vec::new(), Vec::new(), Vec::new());
    let (mut active, mut rates) = (0, Vec::new());
    while st.year() < 2100 {
        let t = Instant::now();
        let r = economy2::step(cfg, &mut st, &calm, &[], 1.0).ok_or("not running")?;
        time.push(t.elapsed().as_secs_f64() * 1e3);
        let pandemic = r.quarter.as_str() >= "2020Q1" && r.quarter.as_str() <= "2021Q4";
        if let (Some(g), false) = (r.record_growth, pandemic) {
            model.push(r.growth);
            record.push(g);
        }
        active += usize::from(r.active);
        if r.active {
            rates.push(
                r.insolvencies.iter().map(|x| x.1).sum::<f64>() / r.insolvencies.len() as f64,
            );
        }
        st.season += 1;
    }
    let (m, r) = (mean_sd(&model), mean_sd(&record));
    let cov = model
        .iter()
        .zip(&record)
        .map(|(a, b)| (a - m.0) * (b - r.0))
        .sum::<f64>()
        / (model.len() as f64 - 1.0);
    println!("## Shadow on the record, quarterly growth without 2020-2021");
    println!(
        "n={} model mean {:.2} sd {:.2}, record mean {:.2} sd {:.2}, correlation {:.2}, RMSE {:.2}",
        model.len(),
        m.0,
        m.1,
        r.0,
        r.1,
        cov / (m.1 * r.1),
        rms(model.iter().zip(&record).map(|(a, b)| a - b))
    );
    // Four quarters together.
    let year = |v: &[f64]| {
        v.as_chunks::<4>()
            .0
            .iter()
            .map(|c| c.iter().sum())
            .collect::<Vec<f64>>()
    };
    let (a, b) = (year(&model), year(&record));
    let (ma, mb) = (mean_sd(&a), mean_sd(&b));
    let c = a
        .iter()
        .zip(&b)
        .map(|(x, y)| (x - ma.0) * (y - mb.0))
        .sum::<f64>()
        / (a.len() as f64 - 1.0);
    println!(
        "four quarters: n={} correlation {:.2}, sd {:.2} against {:.2}",
        a.len(),
        c / (ma.1 * mb.1),
        ma.1,
        mb.1
    );
    let (q50, q5, q95) = quantiles(rates);
    println!(
        "active seasons {active}; mean insolvency rate {q50:.2} ({q5:.2} to {q95:.2}) % a year"
    );
    let worst = time.iter().copied().fold(0.0, f64::max);
    println!(
        "## Cost of a season: mean {:.2} ms, largest {worst:.2} ms",
        time.iter().sum::<f64>() / time.len() as f64
    );
    Ok(())
}

/// GDP and revenue of the water fund to 2099 without the model and with it, by trend source; the people follow the outlook.
fn trend(cfg: &mut Config) -> Result<(), Failure> {
    println!(
        "## GDP (million EUR) and revenue of the water fund (million EUR a year), median of 20 seeds (5 to 95 %)"
    );
    let eco = cfg.economy2.clone().ok_or("no economy2.toml")?;
    let model = eco.model.clone().ok_or("no tables")?;
    let start = cfg.gdp.as_ref().map_or(2028, |g| g.projection_start_year());
    let mut runs = vec![("model off", None)];
    for (name, source) in [
        ("model on, gdp_series", TrendSource::GdpSeries),
        ("model on, ageing_report", TrendSource::AgeingReport),
    ] {
        let mut rules = eco.rules.clone();
        rules.trend_source.value = source;
        let m = Model::new(&rules, &eco.country, model.tables.clone())?;
        runs.push((name, Some(std::sync::Arc::new(m))));
    }
    for (name, m) in runs {
        cfg.economy2.as_mut().ok_or("rules")?.model = m;
        let mut out: Vec<(i32, Vec<f64>, Vec<f64>)> =
            [2050, 2099].map(|y| (y, vec![], vec![])).to_vec();
        for seed in 0..20 {
            let mut st = CountryState::new(cfg, seed);
            st.season = (start - st.start_year) as u32 * 4;
            st.next_election_season = u32::MAX;
            let mut people = 9.2e6;
            for year in start..2100 {
                let growth = model
                    .tables
                    .trend
                    .iter()
                    .rfind(|t| t.0 <= year)
                    .map_or(0.0, |t| t.2);
                people *= 1.0 + growth / 100.0;
                let (mut gdp, mut fund) = (0.0, 0.0);
                for _ in 0..4 {
                    let r = resolve_turn(
                        cfg,
                        &st,
                        &SeasonSummary::calm(people),
                        &Decisions::default(),
                    );
                    gdp += r.economy.gdp_meur_year / 4.0;
                    fund += r.budget.tax_revenue + r.budget.tariff_revenue;
                    st = r.state;
                }
                if let Some(o) = out.iter_mut().find(|o| o.0 == year) {
                    o.1.push(gdp);
                    o.2.push(fund);
                }
            }
        }
        for (year, gdp, fund) in out {
            let (g, f) = (quantiles(gdp), quantiles(fund));
            println!(
                "{name}, {year}: GDP {:.0} ({:.0} to {:.0}); fund {:.0} ({:.0} to {:.0})",
                g.0, g.1, g.2, f.0, f.1, f.2
            );
        }
    }
    *cfg.economy2.as_mut().ok_or("rules")? = eco;
    Ok(())
}

/// 20 campaigns to 2100 without and with the prices, and with electricity twice as dear in 2040 and 2041: medians.
fn price_channel(cfg: &mut Config) -> Result<(), Failure> {
    println!("## Prices, 20 seeds to 2100, median (5 to 95 %)");
    let start = cfg.gdp.as_ref().map_or(2028, |g| g.projection_start_year());
    let old = cfg.economy2.clone();
    for (name, on, factor) in [
        ("prices off", false, 1.0),
        ("prices on", true, 1.0),
        ("on, electricity x 2 in 2040-41", true, 2.0),
    ] {
        let e = cfg.economy2.as_mut().ok_or("rules")?;
        let model = e.model.clone().ok_or("no model")?;
        let mut rules = model.rules.clone();
        rules.couplings.prices.value = on;
        e.model = Some(std::sync::Arc::new(Model::new(
            &rules,
            &e.country,
            model.tables.clone(),
        )?));
        let (mut firms, mut inflation, mut rate, mut hit, mut level, mut named) =
            (vec![], vec![], vec![], vec![], vec![], vec![]);
        for seed in 0..20 {
            let mut st = CountryState::new(cfg, seed);
            st.season = (start - st.start_year) as u32 * 4;
            let calm = SeasonSummary::calm(st.population);
            let mut failed = 0.0;
            while st.year() < 2100 {
                let dear = if (2040..2042).contains(&st.year()) {
                    factor
                } else {
                    1.0
                };
                let r = economy2::step(cfg, &mut st, &calm, &[], dear).ok_or("not running")?;
                firms.push(100.0 * r.firm_effect);
                let p = r.prices.ok_or("no prices.csv in the package")?;
                inflation.push(p.inflation);
                level.push(p.consumer);
                rate.push(
                    r.insolvencies.iter().map(|x| x.1).sum::<f64>() / r.insolvencies.len() as f64,
                );
                if (2040..2043).contains(&st.year()) {
                    hit.push(*rate.last().unwrap_or(&0.0));
                }
                failed += r.failed.len() as f64;
                st.season += 1;
            }
            named.push(failed);
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let (rate, hit) = (mean(&rate), mean(&hit));
        let q = |v: Vec<f64>| {
            let (a, b, c) = quantiles(v);
            format!("{a:.2} ({b:.2} to {c:.2})")
        };
        println!(
            "{name}: failures and entry in GDP {} %; inflation against normal {} points; price level {} %; insolvencies {rate:.2} % a year, 2040-42 {hit:.2}; named firms failed {}",
            q(firms),
            q(inflation),
            q(level),
            q(named)
        );
    }
    cfg.economy2 = old;
    Ok(())
}

/// 20 campaigns from the start of the projection to 2100 with calm summaries: size of the parts of the GDP factor.
fn projection(cfg: &Config) -> Result<(), Failure> {
    let (mut gap, mut firms, mut water, mut power, mut named, mut middle) =
        (vec![], vec![], vec![], vec![], vec![], vec![]);
    let start = cfg.gdp.as_ref().map_or(2028, |g| g.projection_start_year());
    for seed in 0..20 {
        let mut st = CountryState::new(cfg, seed);
        st.season = (start - st.start_year) as u32 * 4;
        let calm = SeasonSummary::calm(st.population);
        let mut failed = 0.0;
        while st.year() < 2100 {
            let r = economy2::step(cfg, &mut st, &calm, &[], 1.0).ok_or("not running")?;
            gap.push(100.0 * ((r.gap / 100.0).exp() - 1.0));
            firms.push(100.0 * r.firm_effect);
            power.push(100.0 * (r.electricity_factor - 1.0));
            failed += r.failed.len() as f64;
            if st.year() == 2050 && st.season_of_year() == 0 {
                middle.push(r.water_factor);
            }
            st.season += 1;
        }
        water.push(st.economy2.as_ref().map_or(1.0, |s| s.water_factor));
        named.push(failed);
    }
    println!("## Projection, 20 seeds to 2100, median (5 to 95 %)");
    for (name, v) in [
        ("cycle in GDP, %", gap),
        ("failures and entry in GDP, %", firms),
        ("electricity against the trend, %", power),
        ("industrial water in 2050 over the start", middle),
        ("industrial water in 2099 over the start", water),
        ("failures of named firms per campaign", named),
    ] {
        let (a, b, c) = quantiles(v);
        println!("{name}: {a:.2} ({b:.2} to {c:.2})");
    }
    Ok(())
}

fn fan(model: &Model) {
    let years = 80;
    let paths: Vec<Vec<f64>> = {
        let mut out = Vec::new();
        for p in 0..200u64 {
            let mut s = cycle::CycleState::default();
            let mut seed = p + 1;
            out.push(
                (0..years * 4)
                    .map(|_| {
                        model.cycle.step(&mut s, &mut seed, &[0.0; 9]);
                        s.now[GAP]
                    })
                    .collect(),
            );
        }
        out
    };
    let (mut mean, mut sd, mut ac, mut worst, mut falling, mut level) =
        (vec![], vec![], vec![], vec![], vec![], vec![]);
    for p in &paths {
        // Yearly averages of the level, trend growth of the outlook on top.
        let y: Vec<f64> = p
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| c.iter().sum::<f64>() / 4.0)
            .collect();
        let g: Vec<f64> = y
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                w[1] - w[0] + model.tables.trend[(i + 2).min(model.tables.trend.len() - 1)].1
            })
            .collect();
        let (m, s) = mean_sd(&g);
        mean.push(m);
        sd.push(s);
        ac.push(
            g.windows(2).map(|w| (w[0] - m) * (w[1] - m)).sum::<f64>()
                / (s * s * (g.len() as f64 - 1.0)),
        );
        worst.push(g.iter().copied().fold(f64::INFINITY, f64::min));
        falling.push(g.iter().filter(|x| **x < 0.0).count() as f64 / g.len() as f64);
        level.push((y[years - 1] / 100.0).exp());
    }
    println!("## Fan of 200 paths over {years} years, median (5 to 95 %)");
    for (name, v) in [
        ("mean growth", mean),
        ("standard deviation", sd),
        ("autocorrelation", ac),
        ("worst year", worst),
        ("share of falling years", falling),
        ("level over trend at the end", level),
    ] {
        let (a, b, c) = quantiles(v);
        println!("{name}: {a:.2} ({b:.2} to {c:.2})");
    }
}

/// Electricity or water missing in the whole country for a day, two days and a week, loss over four seasons.
fn outages(model: &Model) {
    println!("## Nationwide outage, million EUR of value added over four seasons");
    let m = model.tables.states.len();
    let none = Disturbance::flood(vec![0.0; model.weight.len()]);
    let day = model.baseline.season_value_added() / (7 * WEEKS) as f64;
    println!("value added of a day: {day:.0}");
    for (name, water) in [("electricity", false), ("water", true)] {
        for days in [1.0, 2.0, 7.0] {
            let served: Vec<f64> = (0..m * WEEKS)
                .map(|k| {
                    if k % WEEKS == 0 {
                        1.0 - days / 7.0
                    } else {
                        1.0
                    }
                })
                .collect();
            let mut outage = Outage::default();
            *(if water {
                &mut outage.water
            } else {
                &mut outage.electricity
            }) = served;
            let hit = Disturbance {
                outage: Some(outage),
                ..none.clone()
            };
            let (mut s, mut total, mut direct) = (None, 0.0, 0.0);
            let mut causes = [0.0; 6];
            for season in 0..4 {
                let l = model.baseline.season(
                    &mut s,
                    if season == 0 { &hit } else { &none },
                    &model.rules.shocks,
                );
                (total, direct) = (total + l.total_meur, direct + l.direct_meur);
                l.parts
                    .iter()
                    .for_each(|p| causes.iter_mut().zip(p).for_each(|(c, x)| *c += x));
            }
            println!(
                "{name}, {days} days: direct {direct:.0}, total {total:.0} ({:.2} x, {:.2} days of value added), inputs {:.0}, orders {:.0}",
                total / direct,
                total / day,
                causes[4],
                causes[5]
            );
        }
    }
}

/// Without a cap: larger closures of the manufacturing of the largest industrial state.
fn extremes(model: &Model) {
    println!("## All or half of the manufacturing of one state closed for 13 weeks, four seasons");
    let n = model.tables.products.len();
    for (k, state) in model.tables.states.iter().enumerate() {
        for share in [0.5, 1.0] {
            let closed: Vec<f64> = (0..model.weight.len())
                .map(|c| {
                    let hit = c / n == k && model.tables.products[c % n].starts_with('C');
                    if hit { share } else { 0.0 }
                })
                .collect();
            let none = vec![0.0; closed.len()];
            let (mut s, mut total, mut direct) = (None, 0.0, 0.0);
            for season in 0..4 {
                let input = if season == 0 { &closed } else { &none };
                let l = model.baseline.season(
                    &mut s,
                    &Disturbance::flood(input.clone()),
                    &model.rules.shocks,
                );
                total += l.total_meur;
                direct += l.direct_meur;
            }
            println!(
                "{}, {share}: direct {direct:.0} MEUR, total {:.2} x",
                state.name,
                total / direct
            );
        }
    }
}

/// 20 % of manufacturing in one state closed for a season, losses over a year, with the variants of the prototype.
fn flood(model: &Model) {
    println!("## Flood: 20 % of manufacturing closed for 13 weeks, four seasons");
    let n = model.tables.products.len();
    let c = &model.tables.cells;
    for (name, change) in [
        ("rules", 0),
        ("prototype: energy and water storable", 1),
        ("no spare capacity", 2),
    ] {
        let mut rules = model.rules.shocks.clone();
        if change > 0 {
            rules.not_storable.value.clear();
        }
        if change == 2 {
            rules.spare_capacity.value = 0.0;
        }
        let base = upstream_game::economy2::shock::Baseline::new(&model.tables, &rules);
        for (k, state) in model.tables.states.iter().enumerate() {
            let closed: Vec<f64> = (0..c.output.len())
                .map(|cell| {
                    let hit = cell / n == k && model.tables.products[cell % n].starts_with('C');
                    if hit { 0.2 } else { 0.0 }
                })
                .collect();
            let none = vec![0.0; closed.len()];
            let mut s = None;
            let mut total = 0.0;
            let mut direct = 0.0;
            for season in 0..4 {
                let l = base.season(
                    &mut s,
                    &Disturbance::flood(if season == 0 {
                        closed.clone()
                    } else {
                        none.clone()
                    }),
                    &rules,
                );
                total += l.total_meur;
                direct += l.direct_meur;
            }
            println!(
                "{name}, {}: direct {direct:.0} MEUR, total {:.2} x",
                state.name,
                total / direct
            );
        }
    }
}

/// Mean insolvency rate over 10 years against that of calm times, for the same random numbers.
fn insolvencies(model: &Model) {
    println!("## Insolvency rates, percent of the firms a year; change against calm times");
    let run = |c: Conditions, from: usize, to: usize| -> Vec<(char, f64)> {
        let mut by: Vec<(char, f64, f64)> = Vec::new();
        for seed in 0..20 {
            let mut s = model.firms.start(seed, &model.rules.firms);
            for q in 0..40 {
                let now = if (from..to).contains(&q) {
                    c
                } else {
                    Conditions::default()
                };
                let cond = vec![now; model.firms.groups.len()];
                let r = model.firms.step(&mut s, &cond, true, &model.rules.firms);
                if q < 20 {
                    continue;
                }
                for (g, rate) in model.firms.groups.iter().zip(&r.rate) {
                    match by.iter_mut().find(|e| e.0 == g.section) {
                        Some(e) => {
                            e.1 += rate;
                            e.2 += 1.0;
                        }
                        None => by.push((g.section, *rate, 1.0)),
                    }
                }
            }
        }
        by.into_iter().map(|e| (e.0, e.1 / e.2)).collect()
    };
    let calm = run(Conditions::default(), 0, 0);
    let rate = run(
        Conditions {
            interest: 1.0,
            ..Conditions::default()
        },
        20,
        40,
    );
    let slump = run(
        Conditions {
            demand: -0.03,
            ..Conditions::default()
        },
        20,
        28,
    );
    let power = run(
        Conditions {
            electricity: 1.0,
            ..Conditions::default()
        },
        20,
        28,
    );
    let normal = |s: char| {
        (0..model.firms.groups.len())
            .find(|g| model.firms.groups[*g].section == s)
            .map_or(0.0, |g| model.firms.normal_insolvency(g))
    };
    for (i, (s, x)) in calm.iter().enumerate() {
        println!(
            "{s}: normal {:.1}, simulated {x:.2}; interest +1 point {:+.0} %, demand -3 % for two years {:+.0} %, electricity twice as dear for two years {:+.0} %",
            normal(*s),
            100.0 * (rate[i].1 / x - 1.0),
            100.0 * (slump[i].1 / x - 1.0),
            100.0 * (power[i].1 / x - 1.0)
        );
    }
}
