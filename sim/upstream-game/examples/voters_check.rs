//! Estimation and test of the voter model (`docs/modules/politics-voters.md`, section 7):
//!
//! `cargo run --release -p upstream-game --example voters_check -- <regions/common> <regions/x> fit|test|fan|season`
//!
//! `fit` prints the values for `voters.toml` from the elections to 2012; `test` compares the frozen values of the table with the later
//! elections; `fan` prints the range of the next elections of the states; `season` measures the time.

use std::path::Path;
use std::time::Instant;

use upstream_game::data::Config;
use upstream_game::economy2::estimate::quantile;
use upstream_game::rng;
use upstream_game::state::CountryState;
use upstream_game::voters;
use upstream_game::voters::fit::{self, Case};
use upstream_game::voters::lists;
use upstream_game::voters::model::{self, CAMPS, JUDGED, N, Params, Shares, chance_deviation};
use upstream_game::voters::rules::{Fitted, Voters};

type Failure = Box<dyn std::error::Error>;
/// Last year of the fit.
const CUT: i32 = 2012;
const DRAWS: usize = 4000;
/// Seasons of the measurement of the time.
const SEASONS: u32 = 200;

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [common, region, what] = args.as_slice() else {
        return Err("voters_check <common> <region> fit|test|fan|season".into());
    };
    let mut cfg = Config::load(Path::new(common), Path::new(region))?;
    if what == "season" {
        return season(&mut cfg);
    }
    let v = cfg.voters.as_ref().ok_or("no voters.toml")?;
    match what.as_str() {
        "fit" => estimate(v),
        "test" => test(v),
        "fan" => fan(v),
        _ => Err("fit|test|fan|season".into()),
    }
}

fn split(cases: Vec<Case>) -> (Vec<Case>, Vec<Case>) {
    cases.into_iter().partition(|c| c.date.0 <= CUT)
}

fn estimate(v: &Voters) -> Result<(), Failure> {
    let error = v.rules.error_points.get();
    for (name, states, prior) in [
        ("nation", false, &v.rules.priors.nation.value),
        ("states", true, &v.rules.priors.states.value),
    ] {
        let (cases, _) = split(fit::cases(v, states));
        let p = fit::fit(&cases, prior, error);
        let sigma = fit::sigma(&cases, prior, error);
        let (change, deviation) = fit::turnout(&cases);
        let names = "head partner federal growth unemployment inflation asylum tide nation back";
        println!("[{name}] {} elections", cases.len());
        for (n, x) in names.split(' ').zip(p.to_array()) {
            print!("{n} = {x:.4}, ");
        }
        println!(
            "\nsigma = {sigma:.4}\nturnout_change = {change:.4}\nturnout_deviation = {deviation:.4}"
        );
        let mean = |f: &dyn Fn(&Case) -> Shares| {
            let sum: f64 = cases.iter().map(|c| fit::error(&f(c), &c.result)).sum();
            sum / cases.len() as f64
        };
        println!(
            "error in the fit: model {:.2}, last result {:.2}, family abroad {:.2}",
            mean(&|c| fit::predict(&p, c)),
            mean(&|c| c.last),
            mean(&|c| fit::naive_abroad(c))
        );
    }
    let old: Vec<_> = v.lists.iter().filter(|l| l.year <= CUT).collect();
    println!("[lists] {:?}", lists::fit_lists(&old));
    let rounds: Vec<_> = lists::rounds(v)
        .into_iter()
        .filter(|r| r.year <= CUT)
        .collect();
    let fitted = lists::fit_president(&rounds, &v.rules.priors.president.value, error);
    println!("[president] {} elections {fitted:?}", rounds.len());

    let asylum: Vec<f64> = v
        .drivers
        .range(..=CUT)
        .filter_map(|d| d.1.asylum.map(f64::ln))
        .collect();
    let mean = asylum.iter().sum::<f64>() / asylum.len() as f64;
    let (mut a, mut b) = (0.0, 0.0);
    for w in asylum.windows(2) {
        a += (w[0] - mean) * (w[1] - mean);
        b += (w[0] - mean).powi(2);
    }
    let rho = a / b;
    let left: f64 = asylum
        .windows(2)
        .map(|w| (w[1] - mean - rho * (w[0] - mean)).powi(2))
        .sum();
    let deviation = (left / (asylum.len() - 2) as f64).sqrt();
    println!("asylum: mean {mean:.4}, persistence {rho:.4}, deviation {deviation:.4}");
    let tide: Vec<_> = v
        .tide
        .iter()
        .filter(|t| (1985..=CUT).contains(&t.0.0))
        .collect();
    for (i, camp) in CAMPS[..N - 1].iter().enumerate() {
        let s: f64 = tide
            .windows(2)
            .map(|w| (model::ln(w[1].1[i]) - model::ln(w[0].1[i])).powi(2))
            .sum();
        print!(
            "tide {} {:.4}  ",
            camp,
            (s / (tide.len() - 1) as f64).sqrt()
        );
    }
    println!();
    Ok(())
}

fn normal(rng: &mut u64) -> f64 {
    let (a, b) = (rng::next_f64(rng), rng::next_f64(rng));
    (-2.0 * (1.0 - a).ln()).sqrt() * (2.0 * std::f64::consts::PI * b).cos()
}

/// Sorted draws of the share of every camp.
fn draws(now: &Shares, sigma: f64, seed: u64) -> Vec<Vec<f64>> {
    let mut rng = seed;
    let mut out: Vec<Vec<f64>> = vec![Vec::new(); N];
    for _ in 0..DRAWS {
        let mut p: Shares = std::array::from_fn(|i| {
            now[i] * (chance_deviation(sigma, now[i]) * normal(&mut rng)).exp()
        });
        let all: f64 = p.iter().sum();
        p.iter_mut().for_each(|x| *x /= all);
        for i in 0..N {
            out[i].push(p[i]);
        }
    }
    out.iter_mut().for_each(|x| x.sort_by(f64::total_cmp));
    out
}

fn judge(name: &str, passed: bool, text: String) {
    println!(
        "{name}: {} {text}",
        if passed { "PASSED" } else { "FAILED" }
    );
}

fn test(v: &Voters) -> Result<(), Failure> {
    let c = &v.country;
    let (nation, states) = (
        &c.nation.as_ref().ok_or("not estimated")?.value,
        &c.states.as_ref().ok_or("not estimated")?.value,
    );
    let (mut inside, mut judged) = (0, 0);
    let (mut right, mut moves) = (0, 0);
    let mut turnout = [Vec::new(), Vec::new()];
    for (is_state, f) in [(false, nation), (true, states)] {
        let (_, cases) = split(fit::cases(v, is_state));
        let mut errors = [0.0; 3];
        for (k, case) in cases.iter().enumerate() {
            let now = fit::predict(&f.effects, case);
            let e = [now, case.last, fit::naive_abroad(case)].map(|p| fit::error(&p, &case.result));
            let d = draws(&now, f.sigma, 1000 + k as u64);
            print!(
                "{:<17} {}-{:02}",
                v.areas[case.area].name, case.date.0, case.date.1
            );
            for i in 0..JUDGED {
                let (low, high) = (quantile(&d[i], 0.1), quantile(&d[i], 0.9));
                let r = case.result[i];
                judged += 1;
                inside += usize::from((low..=high).contains(&r));
                let real = r - case.last[i];
                if is_state && real.abs() >= 0.01 {
                    moves += 1;
                    right += usize::from(real * (now[i] - case.last[i]) > 0.0);
                }
                print!("  {} {:.1}/{:.1}", CAMPS[i], 100.0 * now[i], 100.0 * r);
            }
            println!("  error {:.2} last {:.2} abroad {:.2}", e[0], e[1], e[2]);
            (0..3).for_each(|j| errors[j] += e[j] / cases.len() as f64);
            if let Some((last, real)) = case.turnout {
                let x = fit::logit(last) + f.turnout_change;
                turnout[0].push(100.0 * (1.0 / (1.0 + (-x).exp()) - real).abs());
                turnout[1].push(100.0 * (last - real).abs());
            }
        }
        let naive = errors[1].min(errors[2]);
        let text = format!(
            "{} elections, model {:.2}, last result {:.2}, family abroad {:.2}",
            cases.len(),
            errors[0],
            errors[1],
            errors[2]
        );
        if is_state {
            judge("P2", errors[0] <= 0.97 * naive, text);
        } else {
            judge("P1", errors[0] < naive, text);
        }
    }
    let share = |a: usize, b: usize| 100.0 * a as f64 / b as f64;
    let p3 = share(inside, judged);
    judge(
        "P3",
        (65.0..=92.0).contains(&p3),
        format!("{inside} of {judged} = {p3:.1} %"),
    );
    let p4 = share(right, moves);
    judge("P4", p4 >= 60.0, format!("{right} of {moves} = {p4:.1} %"));
    let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len() as f64;
    judge(
        "P5",
        mean(&turnout[0]) < mean(&turnout[1]),
        format!(
            "{} elections, model {:.2}, last {:.2}",
            turnout[0].len(),
            mean(&turnout[0]),
            mean(&turnout[1])
        ),
    );
    println!("P6: test `seats_of_two_real_elections` of the crate");

    let l = &c.lists.as_ref().ok_or("not estimated")?.value;
    let old = v.lists.iter().filter(|x| x.year <= CUT);
    let rate = old.clone().filter(|x| x.share >= lists::ENTRY).count() as f64 / old.count() as f64;
    let new: Vec<_> = v.lists.iter().filter(|x| x.year > CUT).collect();
    let (mut own, mut plain, mut within) = (0.0, 0.0, 0);
    for x in &new {
        let entered = f64::from(u8::from(x.share >= lists::ENTRY));
        let p = l.chance(&x.kind, lists::ENTRY);
        let (low, high) = (l.at(&x.kind, -1.2816), l.at(&x.kind, 1.2816));
        own += (p - entered).powi(2) / new.len() as f64;
        plain += (rate - entered).powi(2) / new.len() as f64;
        within += usize::from((low..=high).contains(&x.share));
        println!(
            "{} {} {:<9} chance {p:.2}, range {low:.2} to {high:.2}, result {:.2}",
            x.year, x.name, x.kind, x.share
        );
    }
    judge(
        "P7",
        own < plain,
        format!("{} lists, model {own:.3}, plain rate {plain:.3}", new.len()),
    );
    let p8 = share(within, new.len());
    judge(
        "P8",
        (60.0..=95.0).contains(&p8),
        format!("{within} of {} = {p8:.1} %", new.len()),
    );

    let p = &c.president.as_ref().ok_or("not estimated")?.value;
    let (mut within, mut n) = (0, 0);
    for r in lists::rounds(v).iter().filter(|r| r.year > CUT) {
        let now = lists::first_round(&p.effects, &r.candidates, &r.nation);
        for (i, name) in r.names.iter().enumerate() {
            let d = 1.2816 * p.sigma * (now[i] * (1.0 - now[i])).sqrt();
            let hit = (r.shares[i] - now[i]).abs() <= d;
            within += usize::from(hit);
            n += 1;
            println!(
                "{} {name}: {:.1} +- {:.1}, result {:.1}",
                r.year,
                100.0 * now[i],
                100.0 * d,
                100.0 * r.shares[i]
            );
        }
    }
    println!("P9: not judged, {within} of {n} candidates within the range");
    Ok(())
}

/// The next regular election of every state in 2027 and 2028 from the record alone.
fn fan(v: &Voters) -> Result<(), Failure> {
    let f: &Fitted = &v.country.states.as_ref().ok_or("not estimated")?.value;
    println!("area,date,camp,last,p10,p25,p50,p75,p90,expected");
    for (id, date) in [
        ("AT-4", (2027, 9)),
        ("AT-7", (2027, 10)),
        ("AT-3", (2028, 1)),
        ("AT-2", (2028, 3)),
        ("AT-5", (2028, 4)),
    ] {
        let area = v.areas.iter().position(|a| a.id == id).ok_or("area")?;
        let past: Vec<_> = v.elections.iter().filter(|e| e.area == area).collect();
        let case = fit::case(v, &past, date, None);
        let p: &Params = &f.effects;
        let now = fit::predict(p, &case);
        let d = draws(&now, f.sigma, 2027 + area as u64);
        for i in 0..JUDGED {
            let q = |x| 100.0 * quantile(&d[i], x);
            println!(
                "{id},{}-{:02},{},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1}",
                date.0,
                date.1,
                CAMPS[i],
                100.0 * case.last[i],
                q(0.1),
                q(0.25),
                q(0.5),
                q(0.75),
                q(0.9),
                100.0 * now[i]
            );
        }
        println!(
            "{id} first: chr {:.0} %, nat {:.0} %",
            100.0 * lead(&now, f.sigma, 1),
            100.0 * lead(&now, f.sigma, 2)
        );
    }
    Ok(())
}

/// Chance that camp `k` is the largest.
fn lead(now: &Shares, sigma: f64, k: usize) -> f64 {
    let mut rng = 77;
    let first = (0..DRAWS).filter(|_| {
        let p: Shares = std::array::from_fn(|i| {
            now[i] * (chance_deviation(sigma, now[i]) * normal(&mut rng)).exp()
        });
        (0..N).all(|i| p[i] <= p[k])
    });
    first.count() as f64 / DRAWS as f64
}

/// Time of a season of the model, and of a fan, in a campaign without the economic model.
fn season(cfg: &mut Config) -> Result<(), Failure> {
    cfg.voters.as_mut().ok_or("no voters.toml")?.country.enabled = true;
    let mut st = CountryState::new(cfg, 1);
    st.start_year = 2023;
    let start = Instant::now();
    let mut held = 0;
    for season in 0..SEASONS {
        st.season = season + 1;
        let r = voters::step(cfg, &mut st, season, None).ok_or("off")?;
        held += r.held.len();
    }
    let each = start.elapsed().as_secs_f64() / f64::from(SEASONS);
    let v = cfg.voters.as_ref().ok_or("off")?;
    let s = st.voters.as_ref().ok_or("off")?;
    let start = Instant::now();
    let fan = v.fan(s, 0, 2023 * 4 + SEASONS as i32);
    println!(
        "season {:.3} ms, fan {:.1} ms ({} camps), {held} elections in {SEASONS} seasons",
        1e3 * each,
        1e3 * start.elapsed().as_secs_f64(),
        fan.len()
    );
    Ok(())
}
