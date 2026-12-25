//! Trade between the states against published tables (`docs/modules/economy.md`, section 2a):
//!
//! `cargo run --release -p upstream-game --example economy2_trade -- <regions/x> <regions/common> <inputs> [year] [package dir]`
//!
//! Candidates: the location quotient with a gravity prior as in the rules, the same with exponents fitted to the trade between
//! the regions of 2013 (`state_trade.csv`, PBL), that table as the prior, and the radiation model. Tests: purchases of states that
//! the fit has not seen, and the regional tables of the states (`offline/state_tables.csv`), which no candidate has seen. A last
//! check compares the surplus of supply over use of the cells with the tonnes loaded and unloaded (`state_freight.csv`).

use std::collections::BTreeMap;
use std::path::Path;

use upstream_game::economy2::csv::Csv;
use upstream_game::economy2::rules;
use upstream_game::economy2::shock::{Baseline, Disturbance};
use upstream_game::economy2::split::{National, Prior, Split, SplitSettings, split_with};
use upstream_game::economy2::tables::{self, Built};
use upstream_game::economy2::trade::{self, Table};

type Failure = Box<dyn std::error::Error>;

/// Flows of a split added up over the groups of the table: `[group][r * m + s]`.
fn by_group(split: &Split, t: &National, table: &Table, m: usize) -> Vec<Vec<f64>> {
    let mut out = vec![vec![0.0; m * m]; table.groups.len()];
    for (i, p) in t.products.iter().enumerate() {
        if let Some(g) = table.group(p) {
            let f = split.flows(t, i);
            out[g].iter_mut().zip(f).for_each(|(o, x)| *o += x);
        }
    }
    out
}

fn share(f: &[f64], m: usize, r: usize, s: usize) -> f64 {
    let sum: f64 = (0..m).map(|o| f[o * m + s]).sum();
    if sum > 0.0 { f[r * m + s] / sum } else { 0.0 }
}

/// Share of the purchases of the states `to` that a model gives to another origin than the table, percent, weighted by the purchases
/// in the table; and the mean absolute error of the self-supply share, points.
fn errors(model: &[f64], table: &[f64], m: usize, to: &[usize]) -> (f64, f64) {
    let (mut wrong, mut own, mut all) = (0.0, 0.0, 0.0);
    for s in to {
        let w: f64 = (0..m).map(|r| table[r * m + s]).sum();
        let d: f64 = (0..m)
            .map(|r| (share(model, m, r, *s) - share(table, m, r, *s)).abs())
            .sum();
        wrong += w * d / 2.0;
        own += w * (share(model, m, *s, *s) - share(table, m, *s, *s)).abs();
        all += w;
    }
    (100.0 * wrong / all, 100.0 * own / all)
}

struct Offline {
    /// `(state, products, sold to other states over domestic sales, domestic sales)`.
    sold: Vec<(usize, Vec<String>, f64, f64)>,
    /// `(state, products, inputs from other states over domestic inputs, domestic inputs)` by user.
    bought: Vec<(usize, Vec<String>, f64, f64)>,
}

fn offline(text: &str, codes: &[u32]) -> Result<Offline, String> {
    let t = Csv::parse("state_tables.csv", text)?;
    let (st, p, item, v) = (
        t.numbers("state")?,
        t.column("product")?,
        t.column("item")?,
        t.numbers("meur")?,
    );
    let mut rows: BTreeMap<(usize, String), BTreeMap<String, f64>> = BTreeMap::new();
    for r in 0..t.len() {
        let s = codes
            .iter()
            .position(|c| f64::from(*c) == st[r])
            .ok_or("state_tables.csv: unknown state")?;
        rows.entry((s, t.text(r, p).to_string()))
            .or_default()
            .insert(t.text(r, item).to_string(), v[r]);
    }
    let mut out = Offline {
        sold: Vec::new(),
        bought: Vec::new(),
    };
    for ((s, p), x) in rows {
        let get = |k: &str| x.get(k).copied().unwrap_or(0.0);
        let products: Vec<String> = p.split('+').map(str::to_string).collect();
        let home = get("output") - get("sold_abroad");
        if home > 1.0 {
            out.sold.push((
                s,
                products.clone(),
                (get("sold_states") / home).clamp(0.0, 1.0),
                home,
            ));
        }
        let inputs = get("inputs_own") + get("inputs_states");
        if inputs > 1.0 {
            out.bought
                .push((s, products, get("inputs_states") / inputs, inputs));
        }
    }
    Ok(out)
}

/// Weighted mean absolute error (points), correlation, and the weighted means of model and table, percent.
fn compare(pairs: &[(f64, f64, f64)]) -> (f64, f64, f64, f64) {
    let w: f64 = pairs.iter().map(|p| p.2).sum();
    let mean = |k: usize| pairs.iter().map(|p| p.2 * [p.0, p.1][k]).sum::<f64>() / w;
    let (a, b) = (mean(0), mean(1));
    let cov: f64 = pairs.iter().map(|p| p.2 * (p.0 - a) * (p.1 - b)).sum();
    let va: f64 = pairs.iter().map(|p| p.2 * (p.0 - a).powi(2)).sum();
    let vb: f64 = pairs.iter().map(|p| p.2 * (p.1 - b).powi(2)).sum();
    let error = pairs.iter().map(|p| p.2 * (p.0 - p.1).abs()).sum::<f64>() / w;
    (100.0 * error, cov / (va * vb).sqrt(), 100.0 * a, 100.0 * b)
}

/// The split against the regional tables: sales to other states by product and state, inputs from other states by user and state,
/// and both by state.
fn against_tables(name: &str, split: &Split, t: &National, o: &Offline, m: usize) {
    let n = t.n();
    let a = t.coefficients();
    let index = |p: &String| t.products.iter().position(|x| x == p);
    let flows: Vec<Vec<f64>> = (0..n).map(|i| split.flows(t, i)).collect();
    let mut sold = Vec::new();
    let mut sold_state = vec![(0.0, 0.0, 0.0); m];
    for (s, products, value, weight) in &o.sold {
        let (mut out, mut all) = (0.0, 0.0);
        for i in products.iter().filter_map(index) {
            let row: f64 = (0..m).map(|d| flows[i][s * m + d]).sum();
            out += row - flows[i][s * m + s];
            all += row;
        }
        if all > 0.0 {
            sold.push((out / all, *value, *weight));
            let e = &mut sold_state[*s];
            *e = (e.0 + weight * out / all, e.1 + weight * value, e.2 + weight);
        }
    }
    let mut bought = Vec::new();
    let mut bought_state = vec![(0.0, 0.0, 0.0); m];
    for (s, products, value, weight) in &o.bought {
        let (mut other, mut all) = (0.0, 0.0);
        for j in products.iter().filter_map(index) {
            for i in 0..n {
                let x = a[i * n + j] * split.output[s * n + j];
                other += x * (1.0 - split.trade[(i * m + s) * m + s]);
                all += x;
            }
        }
        if all > 0.0 {
            bought.push((other / all, *value, *weight));
            let e = &mut bought_state[*s];
            *e = (
                e.0 + weight * other / all,
                e.1 + weight * value,
                e.2 + weight,
            );
        }
    }
    let states = |v: &[(f64, f64, f64)]| -> Vec<(f64, f64, f64)> {
        v.iter().map(|e| (e.0 / e.2, e.1 / e.2, e.2)).collect()
    };
    let (s, b) = (compare(&sold), compare(&bought));
    let (ss, bs) = (
        compare(&states(&sold_state)),
        compare(&states(&bought_state)),
    );
    println!(
        "{name:<26} sold to other states: error {:.1}, r {:.2}, mean {:.1} (tables {:.1}); by state {:.1}, r {:.2} | inputs from other states: error {:.1}, r {:.2}, mean {:.1} (tables {:.1}); by state {:.1}, r {:.2}",
        s.0, s.1, s.2, s.3, ss.0, ss.1, b.0, b.1, b.2, b.3, bs.0, bs.1
    );
}

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (region, common, inputs) = match args.as_slice() {
        [r, c, i, ..] => (Path::new(r), Path::new(c), Path::new(i)),
        _ => return Err("economy2_trade <region> <common> <inputs> [year]".into()),
    };
    let year: i32 = args.get(3).map_or(Ok(2022), |y| y.parse())?;
    let read = |dir: &Path, name: &str| std::fs::read_to_string(dir.join(name));
    let (r, _) = rules::parse(
        &read(common, "economy2.toml")?,
        &read(region, "economy2.toml")?,
    )?
    .ok_or("no economy2.toml")?;
    let s = SplitSettings {
        delta: r.split.location_quotient_exponent.get(),
        beta: r.split.distance_exponent.get(),
    };
    let b: Built = tables::build(inputs, year, &s, &r)?;
    let codes: Vec<u32> = b.states.iter().map(|x| x.code).collect();
    let m = codes.len();
    let table = Table::parse(&read(inputs, "state_trade.csv")?, &codes)?;
    let tables = offline(&read(&inputs.join("offline"), "state_tables.csv")?, &codes)?;
    let (t, regions) = (&b.national, &b.regions);
    let run = |s: &SplitSettings, p: &Prior| split_with(t, regions, s, p);
    let all: Vec<usize> = (0..m).collect();
    let none = Prior::default();
    let present = run(&s, &none)?;
    // Tonnes by road for the products of the rules.
    let heavy = Prior {
        freight: trade::tonnes(
            &read(inputs, "state_road.csv")?,
            &codes,
            &r.split.freight.value,
        )?,
        ..Prior::default()
    };
    let by_road = run(&s, &heavy)?;
    println!(
        "## Share of the domestic supply sold to other states, percent: gravity prior, tonnes by road"
    );
    for (i, product) in t.products.iter().enumerate() {
        let shares = [&present, &by_road].map(|x| {
            let f = x.flows(t, i);
            100.0 * (1.0 - (0..m).map(|k| f[k * m + k]).sum::<f64>() / f.iter().sum::<f64>())
        });
        if heavy.freight.contains_key(product) {
            println!("{product:<6} {:5.1} {:5.1}", shares[0], shares[1]);
        }
    }

    // 1. Exponents on a grid, by group; fitted on the purchases of half of the states, tested on the other half.
    let deltas: Vec<f64> = (0..=12).map(|k| 0.05 * f64::from(k)).collect();
    let betas: Vec<f64> = (1..=12).map(|k| 0.25 * f64::from(k)).collect();
    let mut grid = Vec::new();
    for d in &deltas {
        for be in &betas {
            let x = run(
                &SplitSettings {
                    delta: *d,
                    beta: *be,
                },
                &none,
            )?;
            grid.push((*d, *be, by_group(&x, t, &table, m)));
        }
    }
    let halves: [Vec<usize>; 2] = [
        (0..m).filter(|k| k % 2 == 0).collect(),
        (0..m).filter(|k| k % 2 == 1).collect(),
    ];
    let best = |g: usize, to: &[usize]| {
        grid.iter()
            .min_by(|a, b| {
                let e =
                    |x: &(f64, f64, Vec<Vec<f64>>)| errors(&x.2[g], &table.groups[g].1, m, to).0;
                e(a).total_cmp(&e(b))
            })
            .expect("grid")
    };
    let now = by_group(&present, t, &table, m);
    let radiation = run(
        &s,
        &Prior {
            radiation: true,
            ..Prior::default()
        },
    )?;
    let radiated = by_group(&radiation, t, &table, m);
    println!(
        "## Purchases given to another origin than in the table of 2013, percent (self-supply error, points)"
    );
    println!(
        "group   present        radiation      fitted, held out   fitted on all: delta, beta, error"
    );
    let mut fitted = BTreeMap::new();
    let mut sums = [(0.0, 0.0); 4];
    let mut weight = 0.0;
    for (g, (letters, flows)) in table.groups.iter().enumerate() {
        let p = errors(&now[g], flows, m, &all);
        let rad = errors(&radiated[g], flows, m, &all);
        // Held out: each half of the states judged with the exponents of the other half.
        let w = |to: &[usize]| -> f64 {
            to.iter()
                .map(|s| (0..m).map(|r| flows[r * m + s]).sum::<f64>())
                .sum()
        };
        let (mut held, mut held_own) = (0.0, 0.0);
        for k in 0..2 {
            let fit = best(g, &halves[k]);
            let e = errors(&fit.2[g], flows, m, &halves[1 - k]);
            held += e.0 * w(&halves[1 - k]) / w(&all);
            held_own += e.1 * w(&halves[1 - k]) / w(&all);
        }
        let fit = best(g, &all);
        let e = errors(&fit.2[g], flows, m, &all);
        println!(
            "{letters:<6} {:5.1} ({:4.1})   {:5.1} ({:4.1})   {held:5.1} ({held_own:4.1})       {:.2}, {:.2}, {:.1} ({:.1})",
            p.0, p.1, rad.0, rad.1, fit.0, fit.1, e.0, e.1
        );
        for letter in letters.chars() {
            fitted.insert(letter.to_string(), (fit.0, fit.1));
        }
        let size = w(&all);
        weight += size;
        for (sum, x) in sums.iter_mut().zip([p, rad, (held, held_own), e]) {
            *sum = (sum.0 + size * x.0, sum.1 + size * x.1);
        }
    }
    let mean: Vec<String> = sums
        .iter()
        .map(|x| format!("{:.1} ({:.1})", x.0 / weight, x.1 / weight))
        .collect();
    println!(
        "all: present {}, radiation {}, fitted held out {}, fitted on all {}",
        mean[0], mean[1], mean[2], mean[3]
    );
    // One pair of exponents for all groups: fitted on every other group, tested on the rest.
    let total = |x: &(f64, f64, Vec<Vec<f64>>), groups: &[usize]| -> f64 {
        groups
            .iter()
            .map(|g| errors(&x.2[*g], &table.groups[*g].1, m, &all).0)
            .sum::<f64>()
            / groups.len() as f64
    };
    let folds: [Vec<usize>; 2] = [
        (0..table.groups.len()).filter(|g| g % 2 == 0).collect(),
        (0..table.groups.len()).filter(|g| g % 2 == 1).collect(),
    ];
    for k in 0..2 {
        let fit = grid
            .iter()
            .min_by(|a, b| total(a, &folds[k]).total_cmp(&total(b, &folds[k])))
            .expect("grid");
        let p = (s.delta, s.beta, now.clone());
        println!(
            "one pair fitted on groups {:?}: delta {:.2}, beta {:.2}; other groups: error {:.1}, present {:.1} (unweighted means)",
            folds[k],
            fit.0,
            fit.1,
            total(fit, &folds[1 - k]),
            total(&p, &folds[1 - k])
        );
    }

    // 2. Differences by pair of states, all groups together.
    let prior_fit = Prior {
        exponents: fitted.clone(),
        ..Prior::default()
    };
    let with_fit = run(&s, &prior_fit)?;
    let with_table = run(
        &s,
        &Prior {
            table: Some(table.clone()),
            ..Prior::default()
        },
    )?;
    let sum =
        |f: &[Vec<f64>]| -> Vec<f64> { (0..m * m).map(|k| f.iter().map(|g| g[k]).sum()).collect() };
    let pbl: Vec<Vec<f64>> = table.groups.iter().map(|g| g.1.clone()).collect();
    let (target, model, fit) = (
        sum(&pbl),
        sum(&now),
        sum(&by_group(&with_fit, t, &table, m)),
    );
    println!(
        "## Share of the purchases of a state (column) from a state (row), all groups: present minus table, points; in brackets fitted minus table"
    );
    for (r, code) in codes.iter().enumerate() {
        let row: Vec<String> = (0..m)
            .map(|d| {
                format!(
                    "{:5.1} ({:5.1})",
                    100.0 * (share(&model, m, r, d) - share(&target, m, r, d)),
                    100.0 * (share(&fit, m, r, d) - share(&target, m, r, d))
                )
            })
            .collect();
        println!("{code:>2} {}", row.join(" "));
    }
    let e = |f: &[f64]| errors(f, &target, m, &all);
    println!(
        "all groups together: present {:.1} ({:.1}), fitted {:.1} ({:.1}), table as prior {:.1} ({:.1})",
        e(&model).0,
        e(&model).1,
        e(&fit).0,
        e(&fit).1,
        e(&sum(&by_group(&with_table, t, &table, m))).0,
        e(&sum(&by_group(&with_table, t, &table, m))).1
    );

    // 3. The regional tables of the states.
    println!(
        "## Against the regional tables of the states (percent of domestic sales and of domestic inputs; error in points, weighted)"
    );
    against_tables("present", &present, t, &tables, m);
    against_tables("tonnes by road", &by_road, t, &tables, m);
    against_tables("fitted exponents", &with_fit, t, &tables, m);
    against_tables("table of 2013 as prior", &with_table, t, &tables, m);
    against_tables("radiation", &radiation, t, &tables, m);
    for d in [0.0, 0.1, 0.2, 0.4, 0.6] {
        let x = run(
            &SplitSettings {
                delta: d,
                beta: s.beta,
            },
            &none,
        )?;
        against_tables(
            &format!("delta {d:.1}, beta {:.1}", s.beta),
            &x,
            t,
            &tables,
            m,
        );
    }
    for be in [0.5, 2.0, 3.0] {
        let x = run(
            &SplitSettings {
                delta: s.delta,
                beta: be,
            },
            &none,
        )?;
        against_tables(
            &format!("delta {:.1}, beta {be:.1}", s.delta),
            &x,
            t,
            &tables,
            m,
        );
    }
    println!("fitted exponents by section: {fitted:?}");

    // 3a. What the choice moves in the game.
    if let Some(package) = args.get(4) {
        println!(
            "## Loss over four seasons with each table of trade shares (direct loss in the first season)"
        );
        for (name, x) in [
            ("present", &present),
            ("tonnes by road", &by_road),
            ("fitted exponents", &with_fit),
            ("table of 2013 as prior", &with_table),
            ("radiation", &radiation),
        ] {
            game(name, x, Path::new(package), &r)?;
        }
    }

    // 4. Surplus of supply over use against the road freight.
    let f = Csv::parse("state_freight.csv", &read(inputs, "state_freight.csv")?)?;
    let (p, st) = (f.column("products")?, f.numbers("state")?);
    let (l, u) = (f.numbers("loaded_kt")?, f.numbers("unloaded_kt")?);
    let mut pairs = Vec::new();
    for row in 0..f.len() {
        let state = codes
            .iter()
            .position(|c| f64::from(*c) == st[row])
            .ok_or("state")?;
        let (mut supply, mut used) = (0.0, 0.0);
        for name in f.text(row, p).split('+') {
            let i = t.products.iter().position(|x| x == name).ok_or("product")?;
            let fl = present.flows(t, i);
            supply += (0..m).map(|d| fl[state * m + d]).sum::<f64>();
            used += (0..m).map(|o| fl[o * m + state]).sum::<f64>();
        }
        if l[row] + u[row] > 0.0 && supply + used > 0.0 {
            pairs.push((
                (supply - used) / (supply + used),
                (l[row] - u[row]) / (l[row] + u[row]),
                1.0,
            ));
        }
    }
    let c = compare(&pairs);
    println!(
        "## Surplus of a state by type of goods, (out - in) / (out + in): cells against road tonnes, {} pairs: r {:.2}, mean absolute difference {:.1} points",
        pairs.len(),
        c.1,
        c.0
    );
    Ok(())
}

/// Losses with the trade shares of `split` in the tables of a package: the manufacturing of every state closed for 13 weeks, and a
/// flood that closes a fifth of everything in one state.
fn game(name: &str, split: &Split, package: &Path, r: &rules::Rules) -> Result<(), Failure> {
    let mut tables = tables::Tables::load(&package.join("economy"))?;
    tables.cells.trade.clone_from(&split.trade);
    let base = Baseline::new(&tables, &r.shocks);
    let (n, m) = (tables.products.len(), tables.states.len());
    let va = &tables.cells.value_added;
    let run = |closed: &[f64], state: usize| -> (f64, f64, f64) {
        let none = vec![0.0; closed.len()];
        let (mut s, mut total, mut direct, mut others) = (None, 0.0, 0.0, 0.0);
        for season in 0..4 {
            let input = if season == 0 { closed } else { &none };
            let l = base.season(&mut s, &Disturbance::flood(input.to_vec()), &r.shocks);
            total += l.total_meur;
            direct += l.direct_meur;
            others += (0..n * m)
                .filter(|c| c / n != state)
                .map(|c| l.cells[c] * va[c] / 4.0)
                .sum::<f64>();
        }
        (direct, total / direct, others / direct)
    };
    let mut row = Vec::new();
    let mut flood = Vec::new();
    for k in 0..m {
        let closed: Vec<f64> = (0..n * m)
            .map(|c| {
                let hit = c / n == k && tables.products[c % n].starts_with('C');
                if hit { 1.0 } else { 0.0 }
            })
            .collect();
        let x = run(&closed, k);
        row.push(format!("{:.2} ({:.2})", x.1, x.2));
        let closed: Vec<f64> = (0..n * m)
            .map(|c| if c / n == k { 0.2 } else { 0.0 })
            .collect();
        let x = run(&closed, k);
        flood.push(format!("{:.2} ({:.2})", x.1, x.2));
    }
    println!(
        "{name:<24} manufacturing closed, total over direct (of it in other states): {}",
        row.join(" ")
    );
    println!(
        "{name:<24} flood, a fifth of a state closed:                             {}",
        flood.join(" ")
    );
    Ok(())
}
