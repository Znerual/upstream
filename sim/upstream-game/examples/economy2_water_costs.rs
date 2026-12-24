//! Do the prices of what water utilities buy explain the price of water better than a constant real price or the growth of GDP
//! (docs/modules/economy.md, section 5b)?
//!
//!     cargo run --release -p upstream-game --example economy2_water_costs -- regions/austria regions/common data/processed/austria/economy/inputs
//!
//! All prices are over the price of GDP, 2010 = 1. Estimates use the years to 2010; the years after it are the test.

use std::collections::BTreeMap;
use std::path::Path;

use upstream_game::economy2::{
    Economy2,
    costs::{renewal_need, running_level},
    csv::Csv,
};

const FIRST: i32 = 1996;
const SPLIT: i32 = 2010;
const LAST: i32 = 2025;
type Series = BTreeMap<i32, f64>;

/// Slope of the logarithm of `y` on `x` through the values of the year `SPLIT`, over `years`.
fn slope(x: &dyn Fn(i32) -> f64, y: &Series, years: std::ops::RangeInclusive<i32>) -> f64 {
    let (mut a, mut b) = (0.0, 0.0);
    for t in years {
        let (dx, dy) = (x(t) - x(SPLIT), (y[&t] / y[&SPLIT]).ln());
        a += dx * dy;
        b += dx * dx;
    }
    a / b
}

fn growth(y: &Series, from: i32, to: i32) -> f64 {
    100.0 * (y[&to] / y[&from]).ln() / f64::from(to - from)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let [_, region, common, inputs] = args.as_slice() else {
        return Err("usage: economy2_water_costs REGION COMMON INPUTS".into());
    };
    let read = |dir: &str, name: &str| {
        std::fs::read_to_string(Path::new(dir).join(name)).map_err(|e| format!("{name}: {e}"))
    };
    let e = Economy2::parse(
        &read(common, "economy2.toml")?,
        &read(region, "economy2.toml")?,
    )?
    .ok_or("the region has no economy2.toml")?;
    let r = &e.rules.water_costs;
    let t = Csv::parse("water_prices.csv", &read(inputs, "water_prices.csv")?)?;
    let years = t.numbers("year")?;
    let series = |name: &str| -> Result<Series, String> {
        Ok(years
            .iter()
            .map(|y| *y as i32)
            .zip(t.numbers(name)?)
            .collect())
    };
    let [
        wage,
        construction,
        materials,
        electricity,
        supply,
        water,
        sewage,
        gdp,
        hour,
        capital,
    ] = [
        "wage",
        "construction",
        "materials",
        "electricity",
        "supply",
        "fee_water",
        "fee_sewage",
        "gdp",
        "gdp_hour",
        "capital_share",
    ]
    .map(series);
    let (wage, construction, materials, electricity) =
        (wage?, construction?, materials?, electricity?);
    let (supply, water, sewage, gdp, hour, capital) =
        (supply?, water?, sewage?, gdp?, hour?, capital?);

    println!("## Growth of real prices, percent a year: {FIRST}-{SPLIT}, {SPLIT}-{LAST}, all");
    for (name, s) in [
        ("GDP per hour", &hour),
        ("wage per hour", &wage),
        ("construction", &construction),
        ("manufactured goods", &materials),
        ("electricity (households)", &electricity),
        ("price of water supply (E36)", &supply),
        ("fee for water", &water),
        ("fee for sewage", &sewage),
    ] {
        println!(
            "{name}: {:.2} {:.2} {:.2}",
            growth(s, FIRST, SPLIT),
            growth(s, SPLIT, LAST),
            growth(s, FIRST, LAST)
        );
    }
    let log = |s: &Series| {
        let s = s.clone();
        move |t: i32| s[&t].ln()
    };
    let calendar = |t: i32| f64::from(t);
    println!("## Relations: to {SPLIT}, after {SPLIT}, all");
    let show = |name: &str, x: &dyn Fn(i32) -> f64, y: &Series, scale: f64| {
        let [a, b, c] = [FIRST..=SPLIT, SPLIT..=LAST, FIRST..=LAST].map(|w| scale * slope(x, y, w));
        println!("{name}: {a:.2} {b:.2} {c:.2}");
        a
    };
    show("wage on GDP per hour", &log(&hour), &wage, 1.0);
    let k = show("construction on wage", &log(&wage), &construction, 1.0);
    let goods = show(
        "trend of goods, percent a year",
        &calendar,
        &materials,
        100.0,
    );

    // Price of water supply from its costs: running cost and capital (at the price of construction).
    let shares = &r.running_shares.value;
    let power = 1.0 - shares.staff - shares.contractors - shares.materials;
    let years_to_split = f64::from(SPLIT - FIRST + 1);
    let held = capital.range(..=SPLIT).map(|x| x.1).sum::<f64>() / years_to_split;
    let cost = |wage: f64, building: f64, goods: f64, electricity: f64| {
        let own = running_level(
            [shares.staff, shares.contractors, shares.materials],
            [wage, building, goods],
        );
        (1.0 - held) * ((1.0 - power) * own + power * electricity) + held * building
    };
    let drivers: Series = (FIRST..=LAST)
        .map(|t| {
            (
                t,
                cost(wage[&t], construction[&t], materials[&t], electricity[&t]),
            )
        })
        .collect();
    println!(
        "## Prices of water over their cost drivers (capital {:.0} %, electricity {:.0} % of the running cost): trend, percent a year",
        100.0 * held,
        100.0 * power
    );
    let targets = [
        ("price of water supply (E36)", &supply),
        ("fee for water", &water),
        ("fee for sewage", &sewage),
    ];
    let gains = targets.map(|(name, y)| {
        let rest: Series = drivers.iter().map(|(t, x)| (*t, y[t] / x)).collect();
        -show(name, &calendar, &rest, 100.0)
    });
    // Efficiency belongs to the running cost without electricity only.
    let own_part = (1.0 - held) * (1.0 - power);
    let pooled = gains.iter().sum::<f64>() / 3.0;
    println!(
        "efficiency of the running cost, estimated to {SPLIT}, percent a year: {:.2} on the price of water supply alone, {:.2} on all three records",
        gains[0] / own_part,
        pooled / own_part
    );
    let gain = |per_cost: f64, t: i32| (-per_cost / 100.0 * f64::from(t - SPLIT)).exp();
    let with = |g: f64| -> Series { drivers.iter().map(|(t, x)| (*t, x * gain(g, *t))).collect() };
    let (known, alone) = (with(pooled), with(gains[0]));
    // As in the game: only the growth of output per hour is known.
    let game: Series = (FIRST..=LAST)
        .map(|t| {
            let w = r.wage_on_productivity.get() * hour[&t].ln();
            let g = (goods / 100.0 * f64::from(t - SPLIT)).exp();
            (t, cost(w.exp(), (k * w).exp(), g, 1.0) * gain(pooled, t))
        })
        .collect();
    let constant: Series = drivers.keys().map(|t| (*t, 1.0)).collect();
    println!(
        "## Error of the level {}-{LAST}, percent (and of the last year): each path set to 1 in {SPLIT}",
        SPLIT + 1
    );
    println!(
        "target: constant | GDP | GDP per hour | trend of the past | drivers without efficiency | drivers | drivers, efficiency of E36 alone | as in the game"
    );
    let mean: Series = water
        .iter()
        .map(|(t, x)| (*t, (x * sewage[t]).sqrt()))
        .collect();
    for (name, y) in [
        ("price of water supply (E36)", &supply),
        ("fee for water", &water),
        ("fee for sewage", &sewage),
        ("both fees", &mean),
    ] {
        let b = growth(y, FIRST, SPLIT) / 100.0;
        let past: Series = y
            .keys()
            .map(|t| (*t, (b * f64::from(t - SPLIT)).exp()))
            .collect();
        let cells: Vec<String> = [
            &constant, &gdp, &hour, &past, &drivers, &known, &alone, &game,
        ]
        .iter()
        .map(|m| {
            let error = |t: i32| 100.0 * ((m[&t] / m[&SPLIT]) / y[&t] - 1.0);
            let mse =
                (SPLIT + 1..=LAST).map(|t| error(t).powi(2)).sum::<f64>() / f64::from(LAST - SPLIT);
            format!("{:.1} ({:+.1})", mse.sqrt(), error(LAST))
        })
        .collect();
        println!("{name}: {}", cells.join(" | "));
    }

    if let Some(n) = &e.country.networks {
        println!("## Share of the networks due for renewal, percent a year (supply, sewers)");
        let spread = r.life_spread.get();
        let need = |k: usize, life: f64| renewal_need(&n.value, k, life, spread, 2100);
        for (a, b) in [
            (r.supply_life_years.get(), r.sewer_life_years.get()),
            (50.0, 65.0),
            (80.0, 100.0),
        ] {
            let (s, w) = (need(0, a), need(1, b));
            let least = 0.013;
            let above = |v: &[(i32, f64)]| v.iter().find(|r| r.1 > least).map_or(0, |r| r.0);
            println!(
                "first year above 1.3 %: supply {}, sewers {}",
                above(&s),
                above(&w)
            );
            let mean = |v: &[(i32, f64)], from: i32, to: i32| {
                let x: Vec<f64> = v
                    .iter()
                    .filter(|r| (from..=to).contains(&r.0))
                    .map(|r| r.1)
                    .collect();
                100.0 * x.iter().sum::<f64>() / x.len() as f64
            };
            let cells: Vec<String> = [
                (2012, 2021),
                (2027, 2027),
                (2028, 2050),
                (2051, 2075),
                (2076, 2099),
            ]
            .iter()
            .map(|(f, t)| format!("{f}-{t} {:.2} {:.2}", mean(&s, *f, *t), mean(&w, *f, *t)))
            .collect();
            println!("life {a:.0} and {b:.0} years: {}", cells.join(" | "));
        }
    }
    Ok(())
}
