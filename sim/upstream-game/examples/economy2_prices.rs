//! Estimates of the price model and its test on the years 2021 to 2023, which no estimate sees (docs/modules/economy.md, section 5a).
//!
//!     cargo run --release -p upstream-game --example economy2_prices -- regions/austria regions/common data/processed/austria/economy/inputs

use std::path::Path;

use upstream_game::economy2::{
    Economy2, cycle,
    estimate::Record,
    price_fit::{
        Fit, GROUPS, MACRO, PriceData, PriceRecord, Row, Shares, consumer_weights, macro_rows,
    },
    prices::Prices,
    tables,
};

fn quarter(text: &str) -> i32 {
    cycle::quarter_index(text).expect("quarter")
}

fn show(name: &str, rows: &dyn Fn(i32, i32) -> Vec<Row>) -> Option<Fit> {
    let start = quarter("2002Q1");
    let fit = Fit::new(&rows(start, quarter("2020Q4")))?;
    let line = |f: &Fit, years: &str| {
        let b: Vec<String> =
            f.b.iter()
                .zip(&f.error)
                .map(|(b, e)| format!("{b:.3} ({e:.3})"))
                .collect();
        println!(
            "{name}, {years}: {} | sum {:.2} ({:.2}), n {}, R2 {:.2}",
            b.join(", "),
            f.sum(),
            f.sum_error,
            f.rows,
            f.r2
        );
    };
    line(&fit, "2002-2020");
    for (a, b) in [("2021Q1", "2023Q4"), ("2024Q1", "2026Q3")] {
        let (model, mean, n) = fit.outside(&rows(quarter(a), quarter(b)));
        println!("    held out {a}-{b}: error {model:.2}, mean of the past {mean:.2} ({n} rows)");
    }
    if let Some(f) = Fit::new(&rows(start, quarter("2026Q3"))) {
        line(&f, "2002-2026");
    }
    Some(fit)
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [region, common, inputs] = a.as_slice() else {
        return Err("usage: economy2_prices REGION COMMON INPUTS".into());
    };
    let text = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let read = |name: &str| text(&Path::new(inputs).join(name));
    let e = Economy2::parse(
        &text(&Path::new(common).join("economy2.toml"))?,
        &text(&Path::new(region).join("economy2.toml"))?,
    )?
    .ok_or("no rules")?;
    let r = &e.rules.prices;
    let national = tables::national(&read("io.csv")?, &read("io_totals.csv")?)?;
    let costs = read("io_costs.csv")?;
    // The table of 2015: known before the years held out.
    let old = Shares::new(&national[&2015], &costs, 2015)?;
    let record = PriceRecord::parse(&read("prices.csv")?)?;
    let data = PriceData {
        record: &record,
        shares: &old,
    };
    println!("## Producer prices on unit costs, lags 0 to 2");
    let mut fits: Vec<(&[&str], Vec<f64>)> = Vec::new();
    for (name, products) in GROUPS {
        let f = show(name, &|a, b| data.rows(products, a, b)).ok_or("not identified")?;
        fits.push((products, f.b.clone()));
    }
    let est = (quarter("2002Q1"), quarter("2020Q4"));
    let full: Vec<(&[&str], Vec<f64>)> = fits
        .iter()
        .map(|(l, b)| (*l, b.iter().map(|x| x / b.iter().sum::<f64>()).collect()))
        .collect();
    println!(
        "Simulated from import prices, wages, services and energy; error of the price level, percent:"
    );
    for (from, to) in [("2021Q1", "2023Q4"), ("2024Q1", "2026Q3")] {
        let own = data.simulate(&fits, est, quarter(from), quarter(to));
        let one = data.simulate(&full, est, quarter(from), quarter(to));
        println!(
            "  {from}-{to}: estimated {:.1}, full pass-through {:.1}, mean of the past {:.1}, autoregression {:.1}",
            own[0], one[0], own[1], own[2]
        );
    }
    println!("## Consumer prices and wages");
    for what in ["food", "energy", "goods", "services", "wage"] {
        show(what, &|a, b| {
            data.consumer_rows(what, a, b, r.food_import_share.get())
        });
    }
    println!(
        "## Import prices: level before, then energy: change before; goods: energy at lags 0 to 2"
    );
    show("energy", &|a, b| data.driver_rows(true, a, b));
    show("goods", &|a, b| data.driver_rows(false, a, b));
    println!(
        "## Interest rate (own lag, confidence of the area, inflation) and confidence (own lag, GDP, inflation)"
    );
    let quarterly = Record::parse(&read("quarterly.csv")?, e.rules.excluded())?;
    for v in MACRO {
        show(cycle::NAMES[v], &|a, b| {
            macro_rows(&quarterly, &record, v, a, b)
        });
        show("  without inflation", &|a, b| {
            let mut rows = macro_rows(&quarterly, &record, v, a, b);
            rows.iter_mut().for_each(|r| r.2.truncate(2));
            rows
        });
    }
    println!("## The model of the game from 2021Q1 on, given import prices and electricity prices");
    let model = Prices::new(
        &old.products,
        &old.domestic,
        old.costs(
            consumer_weights(&read("consumer_weights.csv")?)?,
            Vec::new(),
        ),
        r,
    );
    let (from, to) = (quarter("2021Q1"), quarter("2026Q3"));
    let mean = |f: &dyn Fn(i32) -> f64| {
        let v: Vec<f64> = (est.0..=est.1).map(f).filter(|x| x.is_finite()).collect();
        v.iter().sum::<f64>() / v.len() as f64
    };
    let series: [Box<dyn Fn(i32) -> f64>; 5] = [
        Box::new(|q| data.imports(true, q)),
        Box::new(|q| data.imports(false, q)),
        Box::new(|q| record.change("price:D", q, 1)),
        Box::new(|q| record.change("hicp:all", q, 1)),
        Box::new(|q| record.change("wage", q, 1)),
    ];
    let means: Vec<f64> = series.iter().map(|f| mean(f.as_ref())).collect();
    let changes: Vec<[f64; 3]> = (from..=to)
        .map(|q| std::array::from_fn(|k| series[k](q) - means[k]))
        .collect();
    let path = model.path(&changes, r);
    let (mut cpi, mut wage) = (0.0, 0.0);
    println!("quarter, consumer prices against their trend: record, model; wages: record, model");
    for (q, s) in (from..=to).zip(&path) {
        cpi += series[3](q) - means[3];
        wage += series[4](q) - means[4];
        if (q + 1).rem_euclid(2) == 0 {
            println!(
                "{}: {cpi:.1}, {:.1}; {wage:.1}, {:.1}",
                cycle::quarter_name(q),
                s.consumer,
                s.wage
            );
        }
    }
    Ok(())
}
