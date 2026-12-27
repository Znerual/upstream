//! Second round of the voter model on the parliaments of 37 countries (`docs/modules/politics-voters.md`, section 12):
//!
//! `cargo run --release -p upstream-game --example voters_panel -- <regions/common> <data/politics/panel> choose|states|test|austria`
//!
//! `choose` finds the causes, the form and the range on the countries of the choice set, each left out in turn, and prints the table
//! `voters_panel.toml`; `states` fits the state elections of Austria from 1986 to 2012; `test` judges the frozen table on the countries
//! held out and must be run once; `austria` reports the spent elections of Austria from 2013 on.

use std::path::Path;

use upstream_game::data::Config;
use upstream_game::rng;
use upstream_game::voters::model::{CAMPS, JUDGED, Shares};
use upstream_game::voters::panel::{
    self, Case, EFFECTS, Form, Frozen, GROUPS, HALVES, NAMES, Spread,
};
use upstream_game::voters::regions;
use upstream_game::voters::rules::Voters;

type Failure = Box<dyn std::error::Error>;
/// Smallest gain of a group of causes, part of the error of the last result.
const GAIN: f64 = 0.003;
const DRAWS: usize = 2000;
const TEST_DRAWS: usize = 10_000;
const SAMPLES: usize = 10_000;

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [common, folder, what] = args.as_slice() else {
        return Err("voters_panel <common> <panel> choose|states|test|austria".into());
    };
    let austria = || -> Result<Voters, Failure> {
        let region = Path::new(common).with_file_name("austria");
        let cfg = Config::load(Path::new(common), &region)?;
        Ok(cfg.voters.ok_or("no voters.toml")?)
    };
    let frozen = || -> Result<Frozen, Failure> {
        let text = std::fs::read_to_string(Path::new(common).join("voters_panel.toml"))?;
        Ok(toml::from_str(&text)?)
    };
    let table = |name: &str| -> Result<Vec<Case>, Failure> {
        Ok(panel::read(&std::fs::read_to_string(
            Path::new(folder).join(name),
        )?)?)
    };
    match what.as_str() {
        "choose" => {
            choose(&table("choice.csv")?);
            Ok(())
        }
        "test" => {
            let frozen = frozen()?;
            for group in ["A", "B"] {
                let mut cases = table("holdout.csv")?;
                cases.retain(|c| c.group == group);
                judge(&frozen, group, &cases);
            }
            Ok(())
        }
        "states" => {
            let m = frozen()?;
            states(&austria()?, m.form.half);
            Ok(())
        }
        "austria" => {
            let mut cases = table("austria.csv")?;
            cases.retain(|c| c.year >= 2013.0);
            report(&austria()?, &frozen()?, &cases);
            Ok(())
        }
        _ => Err("choose|states|test|austria".into()),
    }
}

/// The forms with one more group of causes.
fn more(form: &Form, group: usize) -> Vec<Form> {
    let mut next = *form;
    next.groups[group] = true;
    match group {
        0 => (0..HALVES.len())
            .flat_map(|half| {
                [false, true].map(|pull_in_points| Form {
                    half,
                    pull_in_points,
                    ..next
                })
            })
            .collect(),
        1 => vec![
            next,
            Form {
                scaled: true,
                ..next
            },
        ],
        3 => vec![
            next,
            Form {
                tide_in_points: true,
                ..next
            },
        ],
        _ => vec![next],
    }
}

fn choose(cases: &[Case]) {
    let last: Vec<Shares> = cases.iter().map(|c| c.last).collect();
    let abroad: Vec<Shares> = cases.iter().map(panel::abroad).collect();
    let naive = panel::mean_error(&last, cases);
    println!(
        "{} elections; last result {naive:.4}, family abroad {:.4}",
        cases.len(),
        panel::mean_error(&abroad, cases)
    );
    let mut form = Form {
        groups: [false; 7],
        half: 0,
        pull_in_points: false,
        tide_in_points: false,
        scaled: false,
    };
    let mut best = naive;
    loop {
        let mut round: Vec<(f64, usize, Form)> = Vec::new();
        for g in (0..GROUPS.len()).filter(|g| !form.groups[*g]) {
            for f in more(&form, g) {
                let e = panel::mean_error(&panel::left_out(&f, cases), cases);
                round.push((e, g, f));
            }
            let b = round
                .iter()
                .filter(|r| r.1 == g)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((e, _, f)) = b {
                println!("  with {}: {e:.4} {f:?}", GROUPS[g].0);
            }
        }
        let Some((e, g, f)) = round.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) else {
            break;
        };
        if best - e < GAIN * naive {
            println!("stop: {} would gain {:.4}", GROUPS[g].0, best - e);
            break;
        }
        println!("added {}: {best:.4} to {e:.4}", GROUPS[g].0);
        (best, form) = (e, f);
    }
    println!("error {best:.4}, {:.4} of the last result", best / naive);

    let p = panel::left_out(&form, cases);
    let deviation = panel::deviation(&p, cases);
    let mut found: Option<(f64, f64, Spread)> = None;
    for weight in [5.0, 10.0, 20.0, 40.0] {
        for half in [2.0, 4.0, 8.0, f64::INFINITY] {
            for freedom in [3.0, 5.0, 10.0, f64::INFINITY] {
                let s = Spread {
                    deviation,
                    weight,
                    half,
                    freedom,
                };
                let (score, inside, _) = ranges(&s, &p, cases, DRAWS);
                if found.is_none_or(|f| score < f.0) {
                    found = Some((score, inside, s));
                }
            }
        }
    }
    let (score, inside, s) = found.expect("a grid");
    println!("range: interval score {score:.3}, {inside:.1} % inside");
    let all: Vec<&Case> = cases.iter().collect();
    let usual = panel::volatility(&all);
    let a = panel::fit(&form, usual, &all);
    println!("\nvolatility = {usual:.4}");
    println!("effects = [");
    for k in 0..EFFECTS {
        println!("  {:.4}, # {}", a[k], NAMES[k]);
    }
    println!(
        "]\n[form]\ngroups = {:?}\nhalf = {}",
        form.groups, form.half
    );
    println!(
        "pull_in_points = {}\ntide_in_points = {}\nscaled = {}",
        form.pull_in_points, form.tide_in_points, form.scaled
    );
    println!(
        "\n[spread]\ndeviation = {:.4}\nweight = {:?}\nhalf = {:?}\nfreedom = {:?}",
        s.deviation, s.weight, s.half, s.freedom
    );
}

/// Mean interval score of the 80 percent range and share of the counted results within the 80 and the 50 percent range.
fn ranges(s: &Spread, p: &[Shares], cases: &[Case], draws: usize) -> (f64, f64, f64) {
    let d = panel::deviations(s, p, cases);
    let (mut score, mut wide, mut narrow, mut n) = (0.0, 0.0, 0.0, 0.0);
    for (k, c) in cases.iter().enumerate() {
        let q = panel::range(
            &p[k],
            d[k],
            s.freedom,
            &[0.1, 0.25, 0.75, 0.9],
            draws,
            900 + k as u64,
        );
        for i in panel::counted(c) {
            let (low, high, r) = (q[i][0], q[i][3], c.result[i]);
            let miss = (low - r).max(0.0) + (r - high).max(0.0);
            score += 100.0 * (high - low + 10.0 * miss);
            wide += f64::from(u8::from((low..=high).contains(&r)));
            narrow += f64::from(u8::from((q[i][1]..=q[i][2]).contains(&r)));
            n += 1.0;
        }
    }
    (score / n, 100.0 * wide / n, 100.0 * narrow / n)
}

fn judge(m: &Frozen, group: &str, cases: &[Case]) {
    let p: Vec<Shares> = cases
        .iter()
        .map(|c| panel::predict(&m.form, &m.effects, m.volatility, c))
        .collect();
    let last: Vec<Shares> = cases.iter().map(|c| c.last).collect();
    let abroad: Vec<Shares> = cases.iter().map(panel::abroad).collect();
    let e = [&p, &last, &abroad].map(|x| panel::mean_error(x, cases));
    let better = if e[1] <= e[2] { &last } else { &abroad };
    let naive = e[1].min(e[2]);
    let (_, wide, narrow) = ranges(&m.spread, &p, cases, TEST_DRAWS);
    println!(
        "\nHold-out {group}: {} elections, model {:.3}, last result {:.3}, family abroad {:.3}, ratio {:.4}",
        cases.len(),
        e[0],
        e[1],
        e[2],
        e[0] / naive
    );
    println!("  80 % range {wide:.1} %, 50 % range {narrow:.1} %");

    // Sum of the errors by country, for the samples.
    let mut countries: Vec<&str> = cases.iter().map(|c| c.country.as_str()).collect();
    countries.dedup();
    let sums: Vec<(f64, f64)> = countries
        .iter()
        .map(|country| {
            let mine = || (0..cases.len()).filter(|k| cases[*k].country == *country);
            let sum = |x: &[Shares]| mine().map(|k| panel::error(&x[k], &cases[k])).sum::<f64>();
            let (a, b) = (sum(&p), sum(better));
            let n = mine().count();
            println!(
                "  {country} {n:>3} elections, model {:.2}, naive {:.2}",
                a / n as f64,
                b / n as f64
            );
            (a, b)
        })
        .collect();
    let mut rng = 2027;
    let wins = (0..SAMPLES)
        .filter(|_| {
            let d: f64 = (0..sums.len())
                .map(|_| {
                    let k = (rng::next_f64(&mut rng) * sums.len() as f64) as usize;
                    sums[k].0 - sums[k].1
                })
                .sum();
            d < 0.0
        })
        .count();
    let wins = 100.0 * wins as f64 / SAMPLES as f64;
    let (mut right, mut moves) = (0, 0);
    let mut camps = [(0.0, 0.0); panel::SIX];
    for (k, c) in cases.iter().enumerate() {
        for i in panel::counted(c) {
            camps[i].0 += (p[k][i] - c.result[i]).abs();
            camps[i].1 += (better[k][i] - c.result[i]).abs();
            let real = c.result[i] - c.last[i];
            if c.last[i] > 0.0 && real.abs() >= 0.01 {
                moves += 1;
                right += usize::from(real * (p[k][i] - c.last[i]) > 0.0);
            }
        }
    }
    for (i, (a, b)) in camps.iter().enumerate() {
        println!(
            "  {}: error of the model {:.3} of the naive rule",
            CAMPS[i],
            a / b
        );
    }
    let verdict = |name: &str, passed: bool, text: String| {
        println!(
            "{name}: {} {text}",
            if passed { "PASSED" } else { "FAILED" }
        );
    };
    let inside = (70.0..=90.0).contains(&wide);
    if group == "A" {
        verdict(
            "H1",
            e[0] <= 0.97 * naive,
            format!("ratio {:.4}", e[0] / naive),
        );
        verdict("H2", wins >= 90.0, format!("{wins:.1} % of the samples"));
        verdict("H3", inside, format!("{wide:.1} %"));
    } else {
        verdict("H4", e[0] < naive, format!("ratio {:.4}", e[0] / naive));
        verdict("H5", inside, format!("{wide:.1} %"));
    }
    println!(
        "H6 (reported): right sign {right} of {moves} = {:.1} %",
        100.0 * right as f64 / moves as f64
    );
}

/// Years of the fit of the state elections.
const STATES: std::ops::RangeInclusive<i32> = 1986..=2012;

fn states(v: &Voters, half: usize) {
    let mut cases = regions::cases(v, half);
    cases.retain(|c| STATES.contains(&c.date.0));
    let p = regions::left_out(&cases);
    let error = |f: &dyn Fn(usize) -> Shares| {
        let sum: f64 = (0..cases.len())
            .map(|k| five(&f(k), &cases[k].result))
            .sum();
        sum / cases.len() as f64
    };
    println!(
        "{} state elections, each state left out: model {:.3}, last result {:.3}",
        cases.len(),
        error(&|k| p[k]),
        error(&|k| cases[k].last)
    );
    let a = regions::fit(&cases.iter().collect::<Vec<_>>());
    println!("states = [");
    for (x, n) in a.iter().zip(regions::NAMES) {
        println!("  {x:.4}, # {n}");
    }
    println!(
        "]\nstates_deviation = {:.4}",
        regions::deviation(&p, &cases)
    );
}

/// Mean absolute error of the five judged camps, points.
fn five(p: &Shares, r: &Shares) -> f64 {
    100.0 * (0..JUDGED).map(|i| (p[i] - r[i]).abs()).sum::<f64>() / JUDGED as f64
}

/// The spent elections from 2013 on, by the error of the first round (P1 to P4).
fn report(v: &Voters, m: &Frozen, nation: &[Case]) {
    let (mut inside, mut counted) = (0, 0);
    let mut sums = [0.0; 2];
    println!("National Council: model / result");
    for (k, c) in nation.iter().enumerate() {
        let p = panel::predict(&m.form, &m.effects, m.volatility, c);
        let e = [five(&p, &c.result), five(&c.last, &c.result)];
        (0..2).for_each(|j| sums[j] += e[j] / nation.len() as f64);
        // The errors before 2013 are in the fit and give the deviation at the start; here the usual one.
        let q = panel::range(
            &p,
            m.spread.deviation,
            m.spread.freedom,
            &[0.1, 0.9],
            TEST_DRAWS,
            k as u64,
        );
        for i in 0..JUDGED {
            counted += 1;
            inside += usize::from((q[i][0]..=q[i][1]).contains(&c.result[i]));
            print!(
                "{} {:.1}/{:.1}  ",
                CAMPS[i],
                100.0 * p[i],
                100.0 * c.result[i]
            );
        }
        println!("error {:.2}, last {:.2}", e[0], e[1]);
    }
    println!("nation: model {:.3}, last result {:.3}", sums[0], sums[1]);
    let spread = Spread {
        deviation: m.states_deviation,
        ..m.spread
    };
    let all = regions::cases(v, m.form.half);
    let (mut sums, mut n, mut right, mut moves) = ([0.0; 2], 0.0, 0, 0);
    for (k, c) in all.iter().enumerate().filter(|(_, c)| c.date.0 >= 2013) {
        let p = regions::predict(&m.states, c);
        let past: Vec<_> = all[..k]
            .iter()
            .filter(|b| b.area == c.area && b.date.0 >= *STATES.start())
            .map(|b| (regions::predict(&m.states, b), b))
            .collect();
        let d = regions::chance(&spread, &past);
        let q = panel::range(
            &p,
            d,
            spread.freedom,
            &[0.1, 0.9],
            TEST_DRAWS,
            50 + k as u64,
        );
        sums[0] += five(&p, &c.result);
        sums[1] += five(&c.last, &c.result);
        n += 1.0;
        for i in 0..JUDGED {
            counted += 1;
            inside += usize::from((q[i][0]..=q[i][1]).contains(&c.result[i]));
            let real = c.result[i] - c.last[i];
            if real.abs() >= 0.01 {
                moves += 1;
                right += usize::from(real * (p[i] - c.last[i]) > 0.0);
            }
        }
    }
    println!(
        "states: {n} elections, model {:.3}, last result {:.3}",
        sums[0] / n,
        sums[1] / n
    );
    println!(
        "right sign {right} of {moves}; inside the 80 % range {inside} of {counted} (nation and states)"
    );
}
