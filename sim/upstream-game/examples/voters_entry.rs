//! Third round of the voter model (`docs/modules/politics-voters.md`, section 15): entry, exit and wider ranges.
//!
//! `cargo run --release -p upstream-game --example voters_entry -- <regions/common> <panel folder> choose|spent|states|test|refit|fourth|next`
//!
//! `choose` estimates the rule on the choice set, each country left out, and prints the table `voters_entry.toml`; `spent` reports the
//! hold-outs of the second round, which decide nothing any more; `states` the state elections of Austria, spent as well. `test` judges the
//! frozen rule on the elections after 2023-11-04 in `test.csv`, made from the release of ParlGov by `pipeline/politics_panel.py
//! --release`, and must be run once. `refit` prints the third fan of Upper Austria and Tyrol 2027. `fourth` chooses and fits the fourth
//! round (section 15.9) on `test.csv` and prints K5 and the table `voters_fourth.toml`; `next` judges it on the elections of `next.csv` that
//! are not in `test.csv`, once.

use std::path::Path;

use upstream_game::data::Config;
use upstream_game::economy2::estimate::quantile;
use upstream_game::rng;
use upstream_game::voters::entry::{self, Camp, Chances, Free, Rule};
use upstream_game::voters::fifth::{self, Back, Fifth};
use upstream_game::voters::fourth::{self, Extra, Fourth};
use upstream_game::voters::model::{CAMPS, JUDGED, N, Shares};
use upstream_game::voters::panel::{self, Case, Form, Frozen, SIX, Spread};
use upstream_game::voters::regions;
use upstream_game::voters::rules::Voters;
use upstream_game::voters::{seventh, sixth};

/// The elections that count.
type Pick<'a> = &'a dyn Fn(&Case) -> bool;
type Failure = Box<dyn std::error::Error>;
const DRAWS: usize = 2000;
const TEST_DRAWS: usize = 10_000;
const SAMPLES: usize = 10_000;
/// 2023-11-04, the end of the copy of ParlGov on which the model was chosen.
const CUT: f64 = 2023.0 + 10.0 / 12.0 + 3.0 / 365.0;
/// Least elections, countries and counted values of a judgement.
const LEAST: (usize, usize, usize) = (20, 15, 80);

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [common, folder, what] = args.as_slice() else {
        return Err(
            "voters_entry <common> <panel> choose|spent|states|test|refit|fourth|next|long|fifth|sixth|seventh"
                .into(),
        );
    };
    let common = Path::new(common);
    let austria = || -> Result<Voters, Failure> {
        let cfg = Config::load(common, &common.with_file_name("austria"))?;
        Ok(cfg.voters.ok_or("no voters.toml")?)
    };
    let m: Frozen = toml::from_str(&std::fs::read_to_string(common.join("voters_panel.toml"))?)?;
    let rule = || -> Result<Rule, Failure> {
        let text = std::fs::read_to_string(common.join("voters_entry.toml"))?;
        Ok(toml::from_str(&text)?)
    };
    let table = |name: &str| -> Result<Vec<Case>, Failure> {
        let text = std::fs::read_to_string(Path::new(folder).join(name))?;
        Ok(panel::read(&text)?)
    };
    match what.as_str() {
        "choose" => {
            let cases = table("choice.csv")?;
            choose(
                panel::left_out(&m.form, &cases),
                m.volatility,
                Rule::default(),
                &cases,
            );
        }
        "fourth" => fourth(&m.form, &table("test.csv")?),
        "next" => {
            let text = std::fs::read_to_string(common.join("voters_fourth.toml"))?;
            let known = table("test.csv")?;
            next(&toml::from_str(&text)?, &known, &table("next.csv")?);
        }
        "spent" => {
            let (r, plain) = (rule()?, rates(&table("choice.csv")?));
            for group in ["A", "B"] {
                let mut cases = table("holdout.csv")?;
                cases.retain(|c| c.group == group);
                println!("\n== Hold-out {group} (spent, decides nothing)");
                judge(third(&m, &cases), m.volatility, &r, plain, &cases, &|_| {
                    true
                });
            }
        }
        "test" => {
            let (r, plain) = (rule()?, rates(&table("choice.csv")?));
            let mut cases = table("test.csv")?;
            let mut own = cases.clone();
            own.retain(|c| c.country == "AUT");
            cases.retain(|c| c.country != "AUT");
            println!("== Test on the elections after 2023-11-04, without Austria");
            judge(third(&m, &cases), m.volatility, &r, plain, &cases, &|c| {
                c.year > CUT
            });
            println!("\n== Austria (reported only)");
            judge(third(&m, &own), m.volatility, &r, plain, &own, &|c| {
                c.year > CUT
            });
        }
        "seventh" => {
            let text = std::fs::read_to_string(common.join("voters_fourth.toml"))?;
            let spread = toml::from_str::<Fourth>(&text)?.rule.spread;
            let text = std::fs::read_to_string(Path::new(folder).join("test.csv"))?;
            seventh_round(&m.form, spread, &text, Path::new(folder))?;
        }
        "sixth" => {
            let text = std::fs::read_to_string(common.join("voters_fourth.toml"))?;
            let spread = toml::from_str::<Fourth>(&text)?.rule.spread;
            sixth_round(&m.form, spread, &table("test.csv")?, Path::new(folder))?;
        }
        "fifth" => fifth_round(&m.form, &table("test.csv")?),
        "long" => {
            let cases = table("test.csv")?;
            let text = std::fs::read_to_string(common.join("voters_fourth.toml"))?;
            let fourth: Fourth = toml::from_str(&text)?;
            // The third model in the frame of the fourth round: the same form without additions.
            let mut effects = [0.0; fourth::ALL];
            effects[..m.effects.len()].copy_from_slice(&m.effects);
            let third = Fourth {
                volatility: m.volatility,
                effects,
                form: m.form,
                extra: fourth::Extra::default(),
                rule: rule()?,
            };
            for (name, m) in [("third", &third), ("fourth", &fourth)] {
                all_countries(name, m, &cases);
            }
        }
        "states" => states(&m, &rule()?, &austria()?),
        "refit" => {
            let mut cases = table("choice.csv")?;
            cases.retain(|c| c.country != "AUT");
            cases.extend(table("austria.csv")?);
            refit(&m, &rule()?, &austria()?, &cases)?;
        }
        _ => {
            return Err(
                "choose|spent|states|test|refit|fourth|next|long|fifth|sixth|seventh".into(),
            );
        }
    }
    Ok(())
}

/// Forecasts of the model of section 12.
fn third(m: &Frozen, cases: &[Case]) -> Vec<Shares> {
    let one = |c: &Case| panel::predict(&m.form, &m.effects, m.volatility, c);
    cases.iter().map(one).collect()
}

/// Choice, fit and long runs of the fourth round.
fn fourth(form: &Form, cases: &[Case]) {
    let last: Vec<Shares> = cases.iter().map(|c| c.last).collect();
    let naive = panel::mean_error(&last, cases);
    let error = |e: &Extra| panel::mean_error(&fourth::left_out(form, e, cases), cases);
    let mut extra = Extra::default();
    let mut best = error(&extra);
    println!(
        "{} elections; last result {naive:.4}, start {best:.4}, {:.4} of it",
        cases.len(),
        best / naive
    );
    loop {
        let more = [
            Extra {
                small: true,
                ..extra
            },
            Extra { new: true, ..extra },
            Extra {
                third: true,
                ..extra
            },
            Extra {
                years: Some(40.0),
                ..extra
            },
            Extra {
                years: Some(20.0),
                ..extra
            },
        ];
        let mut round: Vec<(f64, Extra)> = Vec::new();
        for e in more.into_iter().filter(|e| *e != extra) {
            round.push((error(&e), e));
            println!("  {:.4} {e:?}", round[round.len() - 1].0);
        }
        let Some((e, f)) = round.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) else {
            break;
        };
        if best - e < 0.003 * naive {
            println!("stop: gain {:.4}, asked {:.4}", best - e, 0.003 * naive);
            break;
        }
        (best, extra) = (e, f);
        println!("added: {extra:?}");
    }
    let all: Vec<&Case> = cases.iter().collect();
    let usual = panel::volatility(&all);
    let a = fourth::fit(form, &extra, usual, &all);
    println!("volatility = {usual:.4}\neffects = {a:.4?}\n{form:?}\n{extra:?}");
    let start = Rule {
        centred: true,
        ..Rule::default()
    };
    let rule = choose(fourth::left_out(form, &extra, cases), usual, start, cases);
    let mut effects = [0.0; fourth::ALL];
    effects.copy_from_slice(&a);
    let m = Fourth {
        volatility: usual,
        effects,
        form: *form,
        extra,
        rule,
    };
    long_runs(&m, cases);
}

/// Bands of K6 (section 22.1), percent.
const BAND: [[f64; 2]; SIX] = [
    [24.7, 33.9],
    [30.5, 42.4],
    [3.0, 8.2],
    [1.5, 3.6],
    [8.1, 18.2],
    [3.7, 9.5],
];

/// K6 of section 22.1: mean shares of the camps over the elections 20 to 38 in a row, all countries.
fn k6(name: &str, model: &dyn Fn(&Case) -> Shares, r: &Rule, usual: f64, cases: &[Case]) -> bool {
    let runs: Vec<Shares> = (20..=38)
        .map(|k| fourth::long_by(model, r, usual, cases, k, 200))
        .collect();
    let mean =
        |i: usize, r: &[Shares]| 100.0 * r.iter().map(|x| x[i]).sum::<f64>() / r.len() as f64;
    println!("\nK6 {name}: mean share, first and last of the elections 20 to 38, band");
    let mut passed = true;
    for (i, [low, high]) in BAND.into_iter().enumerate() {
        let x = mean(i, &runs);
        let fine = (low..=high).contains(&x);
        passed &= fine;
        println!(
            "  {}: {x:.1}, {:.1}, {:.1}, {low:.1} to {high:.1}{}",
            CAMPS[i],
            mean(i, &runs[..1]),
            mean(i, &runs[runs.len() - 1..]),
            if fine { "" } else { ", outside" }
        );
    }
    println!("K6 {name}: {}", if passed { "PASSED" } else { "FAILED" });
    passed
}

fn all_countries(name: &str, m: &Fourth, cases: &[Case]) {
    let model = |c: &Case| fourth::predict(&m.form, &m.extra, &m.effects, m.volatility, c);
    k6(name, &model, &m.rule, m.volatility, cases);
}

/// Candidates of the fifth round (section 23), K6 as a constraint, and K6 across the two halves of the countries.
fn fifth_round(form: &Form, cases: &[Case]) {
    let last: Vec<Shares> = cases.iter().map(|c| c.last).collect();
    let naive = panel::mean_error(&last, cases);
    let start = Rule {
        centred: true,
        ..Rule::default()
    };
    let mut table = Vec::new();
    let fixed = [0.0, 0.05, 0.10, 0.15, 0.20, 0.25, 0.30].map(Back::Fixed);
    for back in fixed.into_iter().chain([Back::Fitted]) {
        println!("\n==== {back:?}");
        let p = fifth::left_out(form, back, cases);
        let error = panel::mean_error(&p, cases);
        let all: Vec<&Case> = cases.iter().collect();
        let m = Fifth::fit(form, back, &all);
        let r = choose(p, m.volatility, start, cases);
        println!("{m:?}\n{r:?}");
        let passed = k6(
            &format!("{back:?}"),
            &|c| m.predict(form, c),
            &r,
            m.volatility,
            cases,
        );
        table.push((back, error, m.back, passed));

        // Reported: the levels, the effects and the rule of one half of the countries on the other.
        let names = countries(cases);
        for half in 0..2 {
            let mine = |c: &Case| names.iter().position(|n| *n == c.country).unwrap() % 2 == half;
            let (test, fit): (Vec<Case>, Vec<Case>) = cases.iter().cloned().partition(mine);
            let of: Vec<&Case> = fit.iter().collect();
            let m = Fifth::fit(form, back, &of);
            let free = Free::default();
            let h = Rule {
                decade: r.decade,
                young: r.young,
                threshold: r.threshold,
                spread: r.spread,
                ..entry::fit(&start, free, m.volatility, &of)
            };
            k6(
                &format!("{back:?}, half {half} by the other"),
                &|c| m.predict(form, c),
                &h,
                m.volatility,
                &test,
            );
        }
    }
    println!("\nlast result {naive:.4}, allowance {:.4}", 0.003 * naive);
    let limit = table[0].1 + 0.003 * naive;
    for (back, error, b, passed) in table {
        println!(
            "{back:?}: b {b:.3}, error {error:.4} ({:.4} of the last result), K6 {}, {}",
            error / naive,
            if passed { "passed" } else { "failed" },
            if passed && error <= limit {
                "allowed"
            } else {
                "not allowed"
            }
        );
    }
}

/// Candidates of the sixth round (section 24.1): the choice by CRPS, K6 as a report, and the runs of K8 of every candidate in the folder
/// `sixth` beside the table.
fn sixth_round(form: &Form, spread: Spread, cases: &[Case], folder: &Path) -> Result<(), Failure> {
    let folder = folder.join("sixth");
    std::fs::create_dir_all(&folder)?;
    let mut table = Vec::new();
    for (k, q) in sixth::candidates().into_iter().enumerate() {
        let (m, p, rules, usual) = sixth::fit(q, form, spread, cases);
        let score = sixth::crps(&p, &rules, &usual, cases, 400);
        let mean = score.iter().sum::<f64>() / score.len() as f64;
        println!("\n==== {k}: {q:?}\n{m:?}");
        println!("CRPS {mean:.4}, error {:.4}", panel::mean_error(&p, cases));
        let model = |c: &Case| m.causes.predict(form, c);
        k6(&k.to_string(), &model, &m.rule, m.causes.volatility, cases);
        let mut text = String::from("country,draw,horizon,camp,start,end\n");
        for (country, draw, horizon, i, start, end) in sixth::change(&m, form, cases, 200) {
            text += &format!(
                "{country},{draw},{horizon},{},{},{}\n",
                CAMPS[i],
                100.0 * start,
                100.0 * end
            );
        }
        std::fs::write(folder.join(format!("{k}.csv")), text)?;
        table.push((k, format!("{q:?}"), mean, score));
    }
    by_score(table, cases);
    Ok(())
}

/// Candidates of the seventh round (section 25.1): a level of the families that moves. As [`sixth_round`], in the folder `seventh`; the
/// model of round six comes last and is only compared.
fn seventh_round(form: &Form, spread: Spread, text: &str, folder: &Path) -> Result<(), Failure> {
    let folder = folder.join("seventh");
    std::fs::create_dir_all(&folder)?;
    let cases = &panel::read(text)?[..];
    let all = seventh::elections(text)?;
    let end = seventh::end(&all);
    let mut table = Vec::new();
    let moving = seventh::candidates().into_iter().map(|(l, b)| (Some(l), b));
    for (k, (level, back)) in moving.chain([(None, 0.10)]).enumerate() {
        let q = seventh::form(back);
        let of = |c: &Case, leave: &str| {
            let l = level.expect("a moving level");
            seventh::or_last(&l.at(&all, c.year, [&c.country, leave]), c)
        };
        let (m, p, rules, usual) =
            sixth::fit_with(q, form, spread, cases, level.is_some().then_some(&of as _));
        let last: std::collections::HashMap<&str, _> = level
            .iter()
            .flat_map(|l| {
                countries(cases)
                    .into_iter()
                    .map(|n| (n, l.at(&all, end, [n, ""])))
            })
            .collect();
        let model = |c: &Case, after: bool| match last.get(c.country.as_str()) {
            None => m.causes.predict(form, c),
            Some(l) if after => m.causes.predict_at(form, c, &seventh::or_last(l, c)),
            Some(_) => m.causes.predict_at(form, c, &of(c, "")),
        };
        let score = sixth::crps(&p, &rules, &usual, cases, 400);
        let mean = score.iter().sum::<f64>() / score.len() as f64;
        println!("\n==== {k}: {level:?} back {back}\n{m:?}");
        println!("CRPS {mean:.4}, error {:.4}", panel::mean_error(&p, cases));
        k6(
            &k.to_string(),
            &|c| model(c, true),
            &m.rule,
            m.causes.volatility,
            cases,
        );
        let mut out = String::from("country,draw,horizon,camp,start,end\n");
        for (country, draw, horizon, i, start, end) in sixth::change_by(&m, &model, cases, 200) {
            out += &format!(
                "{country},{draw},{horizon},{},{},{}\n",
                CAMPS[i],
                100.0 * start,
                100.0 * end
            );
        }
        std::fs::write(folder.join(format!("{k}.csv")), out)?;
        table.push((k, format!("{level:?} back {back}"), mean, score));
    }
    by_score(table, cases);
    Ok(())
}

/// Candidates in the order of their CRPS.
fn by_score(mut table: Vec<(usize, String, f64, Vec<f64>)>, cases: &[Case]) {
    table.sort_by(|a, b| a.2.total_cmp(&b.2));
    println!("\nBy CRPS, difference from the best and its sampling error over the countries:");
    let names = countries(cases);
    for (k, q, mean, score) in &table {
        let by: Vec<f64> = names
            .iter()
            .map(|n| {
                let mine = (0..cases.len()).filter(|j| cases[*j].country == **n);
                mine.map(|j| score[j] - table[0].3[j]).sum::<f64>()
            })
            .collect();
        let error = by.iter().map(|x| x * x).sum::<f64>().sqrt() / cases.len() as f64;
        println!(
            "{k}: {q} {mean:.4} +{:.4} +/- {error:.4}",
            mean - table[0].2
        );
    }
}

/// K5 of section 15.9.
fn long_runs(m: &Fourth, cases: &[Case]) {
    let end = fourth::long(m, cases, 25, 200);
    let mut passed = true;
    println!("\nK5, mean shares after 25 elections, and lowest and highest mean of a decade:");
    for (i, [low, high]) in fourth::decades(cases).into_iter().enumerate() {
        let fine = (low - 0.02..=high + 0.02).contains(&end[i]);
        passed &= fine;
        println!(
            "  {}: {:.1}, {:.1} to {:.1}{}",
            CAMPS[i],
            100.0 * end[i],
            100.0 * low,
            100.0 * high,
            if fine { "" } else { ", outside" }
        );
    }
    println!("K5 long runs: {}", if passed { "PASSED" } else { "FAILED" });
}

/// The test of the fourth round.
fn next(m: &Fourth, known: &[Case], cases: &[Case]) {
    let new = |c: &Case| {
        let same = |k: &Case| k.country == c.country && (k.year - c.year).abs() < 0.02;
        !known.iter().any(same)
    };
    // Too few elections must not be spent: nothing about them is printed but their number.
    let judged: Vec<Case> = cases
        .iter()
        .filter(|c| c.country != "AUT" && new(c))
        .cloned()
        .collect();
    let values: usize = judged.iter().map(|c| panel::counted(c).count()).sum();
    let found = (judged.len(), countries(&judged).len(), values);
    if found.0 < LEAST.0 || found.1 < LEAST.1 || found.2 < LEAST.2 {
        println!("NOT RUN: {found:?} elections, countries and values, needs {LEAST:?}");
        return;
    }
    for (name, austria) in [
        ("without Austria", false),
        ("Austria (reported only)", true),
    ] {
        let mut mine = cases.to_vec();
        mine.retain(|c| (c.country == "AUT") == austria);
        println!("== Fourth round, elections not in the fitting set, {name}");
        let one = |c: &Case| fourth::predict(&m.form, &m.extra, &m.effects, m.volatility, c);
        let p = mine.iter().map(one).collect();
        judge(p, m.volatility, &m.rule, rates(known), &mine, &new);
    }
}

fn countries(cases: &[Case]) -> Vec<&str> {
    let mut out: Vec<&str> = cases.iter().map(|c| c.country.as_str()).collect();
    out.dedup();
    out
}

/// Plain chances to enter and to vanish.
fn rates(cases: &[Case]) -> [f64; 2] {
    let mut n = [[0.0; 2]; 2];
    for c in cases {
        for i in 0..SIX {
            let stands = usize::from(c.last[i] > 0.0);
            n[stands][0] += 1.0;
            n[stands][1] += f64::from(u8::from((c.result[i] > 0.0) != (stands == 1)));
        }
    }
    n.map(|n| n[1] / n[0])
}

/// Entries, exits and sizes of every case by the rule fitted on the other countries.
fn left_out(start: &Rule, free: Free, usual: f64, cases: &[Case]) -> (Vec<Rule>, Vec<Chances>) {
    let mut rules = Vec::new();
    for country in countries(cases) {
        let others: Vec<&Case> = cases.iter().filter(|c| c.country != country).collect();
        let r = entry::fit(start, free, usual, &others);
        rules.extend(cases.iter().filter(|c| c.country == country).map(|_| r));
    }
    let chances = rules
        .iter()
        .zip(cases)
        .map(|(r, c)| entry::chances(r, usual, c))
        .collect();
    (rules, chances)
}

fn choose(p: Vec<Shares>, usual: f64, start: Rule, cases: &[Case]) -> Rule {
    let plain = rates(cases);
    println!(
        "{} elections; plain chance to enter {:.4}, to vanish {:.4}",
        cases.len(),
        plain[0],
        plain[1]
    );
    let entropy = |q: f64| -(q * q.ln() + (1.0 - q) * (1.0 - q).ln());
    println!(
        "log score of the plain rates: entry {:.4}, exit {:.4}",
        entropy(plain[0]),
        entropy(plain[1])
    );
    let score = |free: Free| {
        let (_, x) = left_out(&start, free, usual, cases);
        [false, true].map(|stands| entry::log_score(&x, cases, stands))
    };
    let without = score(Free::default());
    let with = score(Free {
        enter_volatility: true,
        exit_volatility: true,
        ..Free::default()
    });
    println!(
        "log score, countries left out: entry {:.4}, with volatility {:.4}; exit {:.4}, with volatility {:.4}",
        without[0], with[0], without[1], with[1]
    );
    let mut free = Free {
        enter_volatility: with[0] < without[0],
        exit_volatility: with[1] < without[1],
        ..Free::default()
    };
    let (rules, chances) = left_out(&start, free, usual, cases);
    println!(
        "expected entries {:.1}, exits {:.1}",
        chances.iter().flat_map(|c| &c.enter).sum::<f64>(),
        chances.iter().flat_map(|c| &c.exit).sum::<f64>()
    );

    let bent: Vec<Shares> = (0..cases.len())
        .map(|k| {
            let r = Rule {
                threshold: true,
                ..rules[k]
            };
            r.forecast(&p[k], &chances[k])
        })
        .collect();
    let e = [&p, &bent].map(|x| panel::mean_error(x, cases));
    println!(
        "error: nobody enters or vanishes {:.4}, with the threshold {:.4}",
        e[0], e[1]
    );
    let threshold = e[1] < e[0];

    // The range.
    let mut best: Option<(f64, Free, Rule)> = None;
    for (decade, young) in [(false, false), (true, false), (true, true)] {
        free = Free {
            decade,
            young,
            ..free
        };
        let grown: Vec<[f64; 3]> = countries(cases)
            .iter()
            .flat_map(|country| {
                let g = entry::fit_growth(free, &p, cases, country);
                cases
                    .iter()
                    .filter(move |c| c.country == *country)
                    .map(move |_| g)
            })
            .collect();
        let g = entry::fit_growth(free, &p, cases, "");
        println!(
            "deviation of 1990 {:.4}, growth per decade {:.4}, young {:.4}",
            g[0], g[1], g[2]
        );
        let mut found: Option<(f64, Rule, Inside)> = None;
        for weight in [5.0, 10.0, 20.0, 40.0] {
            for half in [2.0, 4.0, 8.0, f64::INFINITY] {
                for freedom in [3.0, 5.0, 10.0, f64::INFINITY] {
                    let of = |r: &Rule, g: [f64; 3]| Rule {
                        decade: g[1],
                        young: g[2],
                        threshold,
                        spread: Spread {
                            deviation: g[0],
                            weight,
                            half,
                            freedom,
                        },
                        ..*r
                    };
                    let mine: Vec<Rule> =
                        rules.iter().zip(&grown).map(|(r, g)| of(r, *g)).collect();
                    let (score, inside) = ranges(&mine, &p, &chances, cases, &|_| true, DRAWS);
                    if found.as_ref().is_none_or(|f| score < f.0) {
                        found = Some((score, of(&start, g), inside));
                    }
                }
            }
        }
        let (score, r, inside) = found.expect("a grid");
        println!("  interval score {score:.4}, {:?}", r.spread);
        inside.print();
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, free, r));
        }
    }
    let (_, free, r) = best.expect("three forms");
    let all: Vec<&Case> = cases.iter().collect();
    let r = entry::fit(&r, free, usual, &all);
    print_rule(&r);
    r
}

fn print_rule(r: &Rule) {
    let list = |x: &[f64]| {
        let x: Vec<String> = x.iter().map(|v| format!("{v:.4}")).collect();
        x.join(", ")
    };
    println!("\nenter = [{}]", list(&r.enter));
    println!("size = [{}]", list(&r.size));
    println!("size_deviation = {:.4}", r.size_deviation);
    println!("exit = [{}]", list(&r.exit));
    println!("decade = {:.4}\nyoung = {:.4}", r.decade, r.young);
    println!("threshold = {}\n\n[spread]", r.threshold);
    println!(
        "deviation = {:.4}\nweight = {:?}\nhalf = {:?}\nfreedom = {:?}",
        r.spread.deviation, r.spread.weight, r.spread.half, r.spread.freedom
    );
}

/// Results within the 80 percent range by kind (stays away, enters, vanishes, stands), and within the 50 percent range.
#[derive(Clone, Copy, Debug, Default)]
struct Inside {
    kinds: [(usize, usize); 4],
    narrow: usize,
}

impl Inside {
    fn counted(&self) -> (usize, usize) {
        let k = &self.kinds[1..];
        (
            k.iter().map(|k| k.0).sum(),
            k.iter().map(|k| k.1).sum::<usize>(),
        )
    }

    /// Percent within the 80 percent range over the camps that had or have votes.
    fn strict(&self) -> f64 {
        let (n, hit) = self.counted();
        100.0 * hit as f64 / n as f64
    }

    fn print(&self) {
        let (n, _) = self.counted();
        let away = self.kinds[0];
        println!(
            "  80 % range: {:.1} % of {n} counted values, {:.1} % of all six camps; 50 % range {:.1} %",
            self.strict(),
            100.0 * (self.counted().1 + away.1) as f64 / (n + away.0) as f64,
            100.0 * self.narrow as f64 / n as f64
        );
        for (name, (n, hit)) in ["stay away", "enter", "vanish", "stand"]
            .iter()
            .zip(self.kinds)
        {
            println!("    {name}: {hit} of {n}");
        }
    }
}

/// Mean interval score over the six camps and the results inside, for the cases after the year `from`.
fn ranges(
    r: &[Rule],
    p: &[Shares],
    x: &[Chances],
    cases: &[Case],
    pick: Pick,
    draws: usize,
) -> (f64, Inside) {
    let (mut score, mut n) = (0.0, 0.0);
    let mut inside = Inside::default();
    let mut first = 0;
    let mut deviations = Vec::with_capacity(cases.len());
    while first < cases.len() {
        let next = (first..cases.len())
            .find(|k| cases[*k].country != cases[first].country)
            .unwrap_or(cases.len());
        deviations.extend(entry::deviations(
            &r[first],
            &p[first..next],
            &cases[first..next],
        ));
        first = next;
    }
    for (k, c) in cases.iter().enumerate().filter(|(_, c)| pick(c)) {
        let all = entry::draws(&p[k], &x[k], &r[k], deviations[k], draws, 900 + k as u64);
        for (i, all) in all.iter().enumerate().take(SIX) {
            let [low, a, b, high] = [0.1, 0.25, 0.75, 0.9].map(|q| quantile(all, q));
            let v = c.result[i];
            score += 100.0 * (high - low + 10.0 * ((low - v).max(0.0) + (v - high).max(0.0)));
            n += 1.0;
            let kind = match (c.last[i] > 0.0, v > 0.0) {
                (false, false) => 0,
                (false, true) => 1,
                (true, false) => 2,
                (true, true) => 3,
            };
            inside.kinds[kind].0 += 1;
            inside.kinds[kind].1 += usize::from((low..=high).contains(&v));
            inside.narrow += usize::from(kind > 0 && (a..=b).contains(&v));
        }
    }
    (score / n, inside)
}

/// The criteria K1 to K4 on the cases after the year `from`; the earlier ones give the past errors.
fn judge(p: Vec<Shares>, usual: f64, r: &Rule, plain: [f64; 2], cases: &[Case], pick: Pick) {
    let mine: Vec<usize> = (0..cases.len()).filter(|k| pick(&cases[*k])).collect();
    if mine.is_empty() {
        println!("no election: not judged");
        return;
    }
    let x: Vec<Chances> = cases.iter().map(|c| entry::chances(r, usual, c)).collect();
    let forecast: Vec<Shares> = p.iter().zip(&x).map(|(p, x)| r.forecast(p, x)).collect();
    let mean = |f: &dyn Fn(usize) -> Shares| {
        let sum: f64 = mine.iter().map(|k| panel::error(&f(*k), &cases[*k])).sum();
        sum / mine.len() as f64
    };
    let e = [
        mean(&|k| forecast[k]),
        mean(&|k| cases[k].last),
        mean(&|k| panel::abroad(&cases[k])),
    ];
    let naive = |k: usize| {
        if e[1] <= e[2] {
            cases[k].last
        } else {
            panel::abroad(&cases[k])
        }
    };
    let ratio = e[0] / e[1].min(e[2]);
    println!(
        "{} elections: model {:.3}, last result {:.3}, families abroad {:.3}, ratio {ratio:.4}",
        mine.len(),
        e[0],
        e[1],
        e[2]
    );
    let rules = vec![*r; cases.len()];
    let (_, inside) = ranges(&rules, &p, &x, cases, pick, TEST_DRAWS);
    inside.print();

    // Number of entries and exits against the distribution that the chances give.
    let mut within = [false; 2];
    for (kind, name) in ["entries", "exits"].iter().enumerate() {
        let q: Vec<f64> = mine
            .iter()
            .flat_map(|k| if kind == 0 { &x[*k].enter } else { &x[*k].exit })
            .copied()
            .filter(|q| *q > 0.0)
            .collect();
        let seen = inside.kinds[kind + 1].0;
        let (low, high) = central(&q);
        within[kind] = (low..=high).contains(&seen);
        let happened = |k: usize, i: usize| (cases[k].result[i] > 0.0) == (kind == 0);
        let score = |plain: Option<f64>| {
            let mut s = 0.0;
            for k in &mine {
                for i in (0..SIX).filter(|i| (cases[*k].last[*i] > 0.0) == (kind == 1)) {
                    let c = plain.unwrap_or(if kind == 0 {
                        x[*k].enter[i]
                    } else {
                        x[*k].exit[i]
                    });
                    s -= if happened(*k, i) { c } else { 1.0 - c }.ln();
                }
            }
            s / q.len() as f64
        };
        println!(
            "  {name}: {seen} of {}, expected {:.1}, central 95 % {low} to {high}; log score {:.4}, plain rate {:.4}",
            q.len(),
            q.iter().sum::<f64>(),
            score(None),
            score(Some(plain[kind]))
        );
    }

    let sums: Vec<(f64, f64)> = countries(cases)
        .iter()
        .map(|c| {
            let of = mine.iter().filter(|k| cases[**k].country == *c);
            of.fold((0.0, 0.0), |(a, b), k| {
                (
                    a + panel::error(&forecast[*k], &cases[*k]),
                    b + panel::error(&naive(*k), &cases[*k]),
                )
            })
        })
        .filter(|s| s.1 > 0.0)
        .collect();
    let mut rng = 2028;
    let wins = (0..SAMPLES)
        .filter(|_| {
            let d: f64 = (0..sums.len())
                .map(|_| {
                    let s = sums[(rng::next_f64(&mut rng) * sums.len() as f64) as usize];
                    s.0 - s.1
                })
                .sum();
            d < 0.0
        })
        .count();
    let (mut right, mut moves) = (0, 0);
    for k in &mine {
        let c = &cases[*k];
        for i in (0..SIX).filter(|i| c.last[*i] > 0.0) {
            let real = c.result[i] - c.last[i];
            if real.abs() >= 0.01 {
                moves += 1;
                right += usize::from(real * (forecast[*k][i] - c.last[i]) > 0.0);
            }
        }
    }
    println!(
        "  reported: better in {:.1} % of the samples of {} countries; right sign {right} of {moves}",
        100.0 * wins as f64 / SAMPLES as f64,
        sums.len()
    );
    let values = inside.counted().0;
    if mine.len() < LEAST.0 || sums.len() < LEAST.1 || values < LEAST.2 {
        println!(
            "NOT JUDGED: needs {} elections, {} countries and {} values",
            LEAST.0, LEAST.1, LEAST.2
        );
        return;
    }
    let verdict = |name: &str, passed: bool| {
        println!("{name}: {}", if passed { "PASSED" } else { "FAILED" });
    };
    verdict(
        "K1 error at most 0.97 of the better naive rule",
        ratio <= 0.97,
    );
    verdict(
        "K2 70 to 90 % of the counted values in the range",
        (70.0..=90.0).contains(&inside.strict()),
    );
    verdict("K3 number of entries", within[0]);
    verdict("K4 number of exits", within[1]);
}

/// Central 95 percent of the number of events with the chances `q`.
fn central(q: &[f64]) -> (usize, usize) {
    let mut p = vec![1.0];
    for q in q {
        let mut next = vec![0.0; p.len() + 1];
        for (k, v) in p.iter().enumerate() {
            next[k] += v * (1.0 - q);
            next[k + 1] += v * q;
        }
        p = next;
    }
    let mut sum = 0.0;
    let (mut low, mut high) = (p.len(), p.len());
    for (k, v) in p.iter().enumerate() {
        sum += v;
        if low == p.len() && sum > 0.025 {
            low = k;
        }
        if high == p.len() && sum >= 0.975 {
            high = k;
        }
    }
    (low, high)
}

/// Camps of a state election: the share in the nation stands for the family abroad.
fn state_camps(
    v: &Voters,
    all: &[regions::Case],
    k: Option<usize>,
    c: &regions::Case,
) -> Vec<Camp> {
    let nation = v.elections.iter().rfind(|e| e.area == 0 && e.date < c.date);
    let nation = nation.map_or([0.0; N], |e| e.shares);
    let past: Vec<Shares> = std::iter::once(all.iter().find(|b| b.area == c.area).map(|b| b.last))
        .flatten()
        .chain(
            all.iter()
                .enumerate()
                .filter(|(j, b)| b.area == c.area && k.is_none_or(|k| *j < k))
                .map(|(_, b)| b.result),
        )
        .collect();
    (0..N)
        .map(|i| Camp {
            last: c.last[i],
            family: nation[i],
            returning: past.iter().any(|p| p[i] > 0.0),
            stood: past.iter().rev().take_while(|p| p[i] > 0.0).count() as u32,
        })
        .collect()
}

fn state_year(c: &regions::Case) -> f64 {
    f64::from(c.date.0) + f64::from(c.date.1) / 12.0
}

/// Deviation of the chance in a state election after the earlier errors of the state from 1986 on.
fn state_deviation(
    r: &Rule,
    base: f64,
    a: &[f64],
    past: &[&regions::Case],
    c: &regions::Case,
) -> f64 {
    let s = Spread {
        deviation: base,
        ..r.spread
    };
    let mut sum = (0.0, 0.0);
    for b in past {
        let p = regions::predict(a, b);
        entry::gather(
            &s,
            r.growth(state_year(b), 0.0),
            &mut sum,
            state_errors(&p, b),
        );
    }
    entry::deviation(&s, r.growth(state_year(c), 0.0), sum)
}

fn state_errors(p: &Shares, c: &regions::Case) -> (f64, f64) {
    let mine = (0..JUDGED).filter(|i| c.last[*i] > 0.0 && c.result[*i] > 0.0);
    mine.fold((0.0, 0.0), |(s, n), i| {
        (s + panel::unit(p[i] - c.result[i], p[i]), n + 1.0)
    })
}

/// Deviation of 1990 of the state elections with the growth of the parliaments.
fn state_base(r: &Rule, p: &[Shares], cases: &[regions::Case]) -> f64 {
    let (s, n) = p.iter().zip(cases).fold((0.0, 0.0), |(s, n), (p, c)| {
        let e = state_errors(p, c);
        let g = (2.0 * r.growth(state_year(c), 0.0)).exp();
        (s + e.0 / g, n + e.1)
    });
    (s / n).sqrt()
}

fn states(m: &Frozen, r: &Rule, v: &Voters) {
    let all = regions::cases(v, m.form.half);
    let mut fit = all.clone();
    fit.retain(|c| (1986..=2012).contains(&c.date.0));
    println!(
        "states_deviation = {:.4}, in the table {:.4}",
        state_base(r, &regions::left_out(&fit), &fit),
        r.states_deviation
    );
    let base = r.states_deviation;
    for (from, to) in [(1986, 2012), (2013, 2025)] {
        let mut kinds = [(0, 0); 4];
        let mut expected = [0.0; 2];
        for (k, c) in all.iter().enumerate() {
            if !(from..=to).contains(&c.date.0) {
                continue;
            }
            let x = r.chances(&state_camps(v, &all, Some(k), c), 0.0);
            let past: Vec<&regions::Case> = all[..k]
                .iter()
                .filter(|b| b.area == c.area && b.date.0 >= 1986)
                .collect();
            let d = state_deviation(r, base, &m.states, &past, c);
            let q = entry::draws(
                &regions::predict(&m.states, c),
                &x,
                r,
                d,
                TEST_DRAWS,
                k as u64,
            );
            for (i, q) in q.iter().enumerate().take(JUDGED) {
                expected[0] += x.enter[i];
                expected[1] += x.exit[i];
                let kind = match (c.last[i] > 0.0, c.result[i] > 0.0) {
                    (false, false) => 0,
                    (false, true) => 1,
                    (true, false) => 2,
                    (true, true) => 3,
                };
                kinds[kind].0 += 1;
                let hit = (quantile(q, 0.1)..=quantile(q, 0.9)).contains(&c.result[i]);
                kinds[kind].1 += usize::from(hit);
            }
        }
        let inside = Inside { kinds, narrow: 0 };
        println!(
            "{from} to {to}: {:.1} % of {} counted values in the 80 % range; {kinds:?} (stay away, enter, vanish, stand); expected entries {:.1}, exits {:.1}",
            inside.strict(),
            inside.counted().0,
            expected[0],
            expected[1]
        );
    }
}

/// The form fitted again with all elections of Austria, and the third fan.
fn refit(m: &Frozen, r: &Rule, v: &Voters, cases: &[Case]) -> Result<(), Failure> {
    let all: Vec<&Case> = cases.iter().collect();
    let usual = panel::volatility(&all);
    let free = Free {
        enter_volatility: r.enter[3] != 0.0,
        exit_volatility: r.exit[3] != 0.0,
        decade: r.decade != 0.0,
        young: r.young != 0.0,
    };
    let mut next = entry::fit(r, free, usual, &all);
    let p = panel::left_out(&m.form, cases);
    [next.spread.deviation, next.decade, next.young] = entry::fit_growth(free, &p, cases, "");
    print_rule(&next);

    let mut states = regions::cases(v, m.form.half);
    let every = states.clone();
    states.retain(|c| c.date.0 >= 1986);
    let a = regions::fit(&states.iter().collect::<Vec<_>>());
    let base = state_base(&next, &regions::left_out(&states), &states);
    println!("\nstates {a:.4?}, deviation of 1990 {base:.4}");
    println!("area,date,camp,last,p10,p25,p50,p75,p90,expected,chance to vanish or enter");
    for (id, date) in [("AT-4", (2027, 9)), ("AT-7", (2027, 10))] {
        let area = v.areas.iter().position(|x| x.id == id).ok_or("area")?;
        let past: Vec<_> = v.elections.iter().filter(|e| e.area == area).collect();
        let c = regions::case(v, &past, date, m.form.half, None);
        let x = next.chances(&state_camps(v, &every, None, &c), 0.0);
        let mine: Vec<&regions::Case> = states.iter().filter(|s| s.area == area).collect();
        let d = state_deviation(&next, base, &a, &mine, &c);
        let p = regions::predict(&a, &c);
        let q = entry::draws(&p, &x, &next, d, TEST_DRAWS, 2027 + area as u64);
        let f = next.forecast(&p, &x);
        println!("{id}: deviation {d:.4}");
        for i in 0..JUDGED {
            print!(
                "{id},{}-{:02},{},{:.1}",
                date.0,
                date.1,
                CAMPS[i],
                100.0 * c.last[i]
            );
            for q50 in [0.1, 0.25, 0.5, 0.75, 0.9] {
                print!(",{:.1}", 100.0 * quantile(&q[i], q50));
            }
            println!(",{:.1},{:.3}", 100.0 * f[i], x.exit[i].max(x.enter[i]));
        }
    }
    Ok(())
}
