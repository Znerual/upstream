//! Tables of the economic model: the inputs of a country (written by `pipeline/economy_tables.py`), the tables made from them
//! (`upstream-cli economy build`) and those of a package (`<package>/economy/`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use super::csv::{Csv, quote};
use super::cycle::{self, Coefficient, Quarter, SHOCKS, Shock, VARIABLES};
use super::estimate::{self, Record};
use super::foreign::Foreign;
use super::partners::{self, Groups, WorldCompany};
use super::price_fit::{PriceData, PriceRecord, Shares, consumer_weights};
use super::prices::{self, Costs};
use super::regional::StateRecord;
use super::rules::Rules;
use super::split::{COMPONENTS, National, Regions, Split, SplitSettings, component, split_with};

/// A state of the country.
#[derive(Clone, Debug, PartialEq)]
pub struct StateInfo {
    /// Code of the state in the municipality codes.
    pub code: u32,
    pub name: String,
}

/// Quartiles of the balance-sheet ratios of a section, percent of the balance sheet (material: percent of the turnover).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ratios {
    pub equity: [f64; 3],
    pub cash: [f64; 3],
    pub operating_result: [f64; 3],
    pub bank_debt: [f64; 3],
    /// Turnover of a year over the balance sheet.
    pub turnover: [f64; 3],
    pub material: [f64; 3],
}

/// A named firm of the country.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedFirm {
    pub id: String,
    pub name: String,
    pub product: usize,
    pub state: usize,
    /// Share of the national turnover of the product.
    pub share: f64,
    /// How the size is known: `revenue`, `employees` or `foreign_mean`.
    pub basis: String,
    pub flag: String,
    pub revenue_meur: Option<f64>,
    pub year: Option<i32>,
    pub parent: String,
    pub source: String,
}

/// The tables of a package.
#[derive(Clone, Debug)]
pub struct Tables {
    pub products: Vec<String>,
    pub states: Vec<StateInfo>,
    pub coefficients: Vec<f64>,
    pub cells: Split,
    /// Employed persons by cell.
    pub persons: Vec<f64>,
    /// Coefficients of the equations of the cycle, GDP weights, residuals by quarter and the record as deviations.
    pub equations: Vec<(usize, Vec<Coefficient>)>,
    pub weights: [f64; 4],
    pub residuals: Vec<(i32, Shock)>,
    pub record: Vec<(i32, Quarter)>,
    /// Mean growth of GDP in the record, percent a quarter.
    pub mean_growth: f64,
    /// Growth of potential output and of the population by year, percent.
    pub trend: Vec<(i32, f64, f64)>,
    pub ratios: Vec<(char, Ratios)>,
    pub firms: Vec<NamedFirm>,
    /// Cost structure for the prices, `None` in a package made without it.
    pub prices: Option<Costs>,
    /// Growth of the states that their structure does not explain, by year of the record, points; empty in a package made without it.
    pub state_shocks: Vec<(i32, Vec<f64>)>,
    /// Growth of the groups of foreign trade partners against the euro area; empty in a package made without it.
    pub partners: Groups,
    /// Large companies abroad and at home, largest first.
    pub world: Vec<WorldCompany>,
    /// Companies that build the works of the player, with their weight (awards in the public procurement data); may be empty.
    pub builders: Vec<(String, f64)>,
    /// Workplaces of every unit by state: `(unit, state, workplaces)`.
    pub units: Vec<(usize, usize, f64)>,
    /// Foreign links by partner and product; `None` in a package made without them.
    pub foreign: Option<Foreign>,
    /// Large firms by product: `(product, number, share of the turnover)`; empty in a package without `firm_sizes.csv`.
    pub sizes: Vec<(usize, f64, f64)>,
}

/// Files of a package, in the order of [`Tables::parse`].
pub const FILES: [&str; 12] = [
    "states.csv",
    "coefficients.csv",
    "cells.csv",
    "trade.csv",
    "cycle.csv",
    "residuals.csv",
    "record.csv",
    "trend.csv",
    "firm_ratios.csv",
    "firms.csv",
    "unit_states.csv",
    "world_companies.csv",
];

fn read(dir: &Path, name: &str) -> Result<String, String> {
    let p = dir.join(name);
    std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
}

/// National tables of `io.csv` and `io_totals.csv` by year, products in the order of the totals.
pub fn national(io: &str, totals: &str) -> Result<BTreeMap<i32, National>, String> {
    let t = Csv::parse("io_totals.csv", totals)?;
    let (y, p) = (t.column("year")?, t.column("product")?);
    let (x, v) = (t.numbers("output_meur")?, t.numbers("value_added_meur")?);
    let mut out: BTreeMap<i32, National> = BTreeMap::new();
    for r in 0..t.len() {
        let e = out
            .entry(t.number(r, y)? as i32)
            .or_insert_with(|| National {
                products: Vec::new(),
                flows: Vec::new(),
                demand: std::array::from_fn(|_| Vec::new()),
                output: Vec::new(),
                value_added: Vec::new(),
            });
        e.products.push(t.text(r, p).to_string());
        e.output.push(x[r]);
        e.value_added.push(v[r]);
    }
    for e in out.values_mut() {
        let n = e.products.len();
        e.flows = vec![0.0; n * n];
        e.demand = std::array::from_fn(|_| vec![0.0; n]);
    }
    let t = Csv::parse("io.csv", io)?;
    let (y, p, u, m) = (
        t.column("year")?,
        t.column("product")?,
        t.column("use")?,
        t.column("meur")?,
    );
    for r in 0..t.len() {
        let year = t.number(r, y)? as i32;
        let e = out
            .get_mut(&year)
            .ok_or(format!("io.csv: no totals of {year}"))?;
        let n = e.products.len();
        let i = index(&e.products, t.text(r, p), "io.csv")?;
        let value = t.number(r, m)?;
        match component(t.text(r, u)) {
            Some(k) => e.demand[k][i] += value,
            None => {
                let j = index(&e.products, t.text(r, u), "io.csv")?;
                e.flows[i * n + j] += value;
            }
        }
    }
    Ok(out)
}

fn index(products: &[String], name: &str, file: &str) -> Result<usize, String> {
    products
        .iter()
        .position(|p| p == name)
        .ok_or(format!("{file}: unknown product {name}"))
}

/// Local employment by product: suppressed cells of a division get the rest of its national number by `fallback` (value added
/// of the group of sections). `None` where no division has a number.
fn local_persons(
    t: &Csv,
    products: &[String],
    codes: &[u32],
    regions: &[(String, Vec<f64>)],
) -> Result<Vec<Option<Vec<f64>>>, String> {
    let (p, d, s, v, all) = (
        t.column("product")?,
        t.column("division")?,
        t.column("state")?,
        t.column("persons")?,
        t.column("country_persons")?,
    );
    // By product and division: the states' numbers and that of the country.
    type Division = (Vec<Option<f64>>, f64);
    let mut by: BTreeMap<(usize, String), Division> = BTreeMap::new();
    for r in 0..t.len() {
        let i = index(products, t.text(r, p), "state_persons.csv")?;
        let code = t.number(r, s)? as u32;
        let st = codes
            .iter()
            .position(|c| *c == code)
            .ok_or("state_persons.csv: unknown state")?;
        let e = by
            .entry((i, t.text(r, d).to_string()))
            .or_insert_with(|| (vec![None; codes.len()], 0.0));
        e.0[st] = t.maybe(r, v)?;
        e.1 = t.maybe(r, all)?.unwrap_or(0.0);
    }
    let mut out: Vec<Option<Vec<f64>>> = vec![None; products.len()];
    for ((i, _), (values, total)) in by {
        // Agriculture, government, associations and households are outside the structural statistics.
        if values.iter().all(Option::is_none) {
            continue;
        }
        let known: f64 = values.iter().flatten().sum();
        let rest = (total - known).max(0.0);
        let by_sector = regions
            .iter()
            .find(|(l, _)| products[i].chars().next().is_some_and(|c| l.contains(c)))
            .map(|(_, v)| v)
            .ok_or("state_sectors.csv: section missing")?;
        let open: f64 = values
            .iter()
            .zip(by_sector)
            .filter(|(v, _)| v.is_none())
            .map(|(_, s)| s)
            .sum();
        let row = out[i].get_or_insert_with(|| vec![0.0; codes.len()]);
        for (st, v) in values.iter().enumerate() {
            row[st] += v.unwrap_or_else(|| rest * by_sector[st] / open.max(1e-12));
        }
    }
    Ok(out)
}

/// Everything `upstream-cli economy build` makes from the inputs of a country.
pub struct Built {
    pub national: National,
    pub states: Vec<StateInfo>,
    pub regions: Regions,
    pub cells: Split,
    pub persons: Vec<f64>,
    pub record: Record,
    pub prices: Costs,
    pub state_shocks: Vec<(i32, Vec<f64>)>,
    pub partners: Option<Groups>,
    /// Foreign links by partner and product; `None` without their inputs.
    pub foreign: Option<Foreign>,
}

/// Reads the inputs in `dir`, splits the table of `year` over the states.
pub fn build(dir: &Path, year: i32, s: &SplitSettings, rules: &Rules) -> Result<Built, String> {
    let mut tables = national(&read(dir, "io.csv")?, &read(dir, "io_totals.csv")?)?;
    let national = tables
        .remove(&year)
        .ok_or(format!("io.csv: no table of {year}"))?;
    let t = Csv::parse("states.csv", &read(dir, "states.csv")?)?;
    let (code, name) = (t.numbers("code")?, t.column("name")?);
    let states: Vec<StateInfo> = (0..t.len())
        .map(|r| StateInfo {
            code: code[r] as u32,
            name: t.text(r, name).to_string(),
        })
        .collect();
    let codes: Vec<u32> = states.iter().map(|s| s.code).collect();
    let position = t
        .numbers("lat")?
        .into_iter()
        .zip(t.numbers("lon")?)
        .collect();
    let (income, investment) = (t.numbers("income_meur")?, t.numbers("investment_meur")?);
    let t = Csv::parse("state_sectors.csv", &read(dir, "state_sectors.csv")?)?;
    let (l, st) = (t.column("sections")?, t.numbers("state")?);
    let (gva, jobs) = (t.numbers("value_added_meur")?, t.numbers("persons")?);
    let mut sectors: Vec<(String, Vec<f64>)> = Vec::new();
    let mut sector_jobs: Vec<Vec<f64>> = Vec::new();
    for r in 0..t.len() {
        let k = sectors
            .iter()
            .position(|(x, _)| x == t.text(r, l))
            .unwrap_or_else(|| {
                sectors.push((t.text(r, l).to_string(), vec![0.0; codes.len()]));
                sector_jobs.push(vec![0.0; codes.len()]);
                sectors.len() - 1
            });
        let s = codes
            .iter()
            .position(|c| *c == st[r] as u32)
            .ok_or("state_sectors.csv: unknown state")?;
        sectors[k].1[s] = gva[r];
        sector_jobs[k][s] = jobs[r];
    }
    let t = Csv::parse("state_persons.csv", &read(dir, "state_persons.csv")?)?;
    let persons = local_persons(&t, &national.products, &codes, &sectors)?;
    let regions = Regions {
        position,
        income,
        investment,
        sectors,
        persons,
    };
    let mut prior = rules.split.prior(|| read(dir, "state_trade.csv"), &codes)?;
    if !rules.split.freight.value.is_empty() {
        // Without the statistics of freight the gravity prior stays.
        if dir.join("state_road.csv").exists() {
            prior.freight = super::trade::tonnes(
                &read(dir, "state_road.csv")?,
                &codes,
                &rules.split.freight.value,
            )?;
        } else {
            println!("economy: no state_road.csv, the trade between the states has no tonnes");
        }
    }
    let cells = split_with(&national, &regions, s, &prior)?;
    // Employment of the regional accounts by group of sections and state, spread by local employment or value added.
    let (n, m) = (national.n(), regions.m());
    let mut people = vec![0.0; n * m];
    for (k, jobs) in sector_jobs.iter().enumerate() {
        let members: Vec<usize> = (0..n)
            .filter(|i| regions.sector_of(&national.products[*i]) == Some(k))
            .collect();
        for st in 0..m {
            let local: Vec<f64> = members
                .iter()
                .map(|i| regions.persons[*i].as_ref().map_or(0.0, |p| p[st]))
                .collect();
            let value: Vec<f64> = members
                .iter()
                .map(|i| cells.value_added[st * n + i])
                .collect();
            let all_local = members.iter().all(|i| regions.persons[*i].is_some());
            let key = if all_local { &local } else { &value };
            let sum: f64 = key.iter().sum();
            for (i, w) in members.iter().zip(key) {
                people[st * n + i] = if sum > 0.0 { jobs[st] * w / sum } else { 0.0 };
            }
        }
    }
    let record = Record::parse(&read(dir, "quarterly.csv")?, rules.excluded())?;
    let shares = Shares::new(&national, &read(dir, "io_costs.csv")?, year)?;
    let series = PriceRecord::parse(&read(dir, "prices.csv")?)?;
    let data = PriceData {
        record: &series,
        shares: &shares,
    };
    let prices = shares.costs(
        consumer_weights(&read(dir, "consumer_weights.csv")?)?,
        data.shocks(&rules.prices, record.first, record.last()),
    );
    let growth = StateRecord::parse(
        &read(dir, "state_growth.csv")?,
        &read(dir, "state_nights.csv")?,
    )?;
    if growth.states != codes {
        return Err("state_growth.csv: states not those of states.csv in rising order".into());
    }
    let years: Vec<i32> = (growth.years.0..=growth.years.1)
        .filter(|y| (0..4).all(|q| !record.is_excluded(4 * y + q)))
        .collect();
    // A country without the imported flows and the imports by partner has no foreign links.
    let foreign = match (
        read(dir, "io_imports.csv"),
        read(dir, "partner_imports.csv"),
        read(dir, "partner_exports.csv"),
    ) {
        (Ok(io), Ok(imports), Ok(exports)) => Some(Foreign::build(
            &national,
            &io,
            &imports,
            &exports,
            rules.foreign.share_years.get(),
        )?),
        _ => None,
    };
    Ok(Built {
        foreign,
        prices,
        state_shocks: growth.rests(&years),
        // A country without partner data keeps the euro area as the only foreign demand.
        partners: match read(dir, "partner_growth.csv") {
            Ok(text) => Some(Groups::new(&partners::growth(&text)?, (i32::MIN, i32::MAX))),
            Err(_) => None,
        },
        national,
        states,
        regions,
        cells,
        persons: people,
        record,
    })
}

/// Writes the package tables made from `b` into `out` and copies the tables that only pass through from `inputs`.
pub fn write(b: &Built, inputs: &Path, out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let save = |name: &str, text: &str| {
        let p = out.join(name);
        std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))
    };
    let fail = |e: std::fmt::Error| e.to_string();
    let (n, m) = (b.national.n(), b.states.len());
    let mut t = String::from("code,name\n");
    for s in &b.states {
        writeln!(t, "{},{}", s.code, quote(&s.name)).map_err(fail)?;
    }
    save("states.csv", &t)?;
    let a = b.national.coefficients();
    let mut t = String::from("supplier,buyer,coefficient\n");
    for i in 0..n {
        for j in 0..n {
            if a[i * n + j] > 0.0 {
                let p = &b.national.products;
                writeln!(t, "{},{},{:.9}", p[i], p[j], a[i * n + j]).map_err(fail)?;
            }
        }
    }
    save("coefficients.csv", &t)?;
    let mut t = format!(
        "state,product,output_meur,value_added_meur,persons,{}\n",
        COMPONENTS.join(",")
    );
    for st in 0..m {
        for i in 0..n {
            let c = st * n + i;
            write!(
                t,
                "{},{},{:.4},{:.4},{:.1}",
                b.states[st].code,
                b.national.products[i],
                b.cells.output[c],
                b.cells.value_added[c],
                b.persons[c]
            )
            .map_err(fail)?;
            for d in &b.cells.demand {
                write!(t, ",{:.4}", d[c]).map_err(fail)?;
            }
            t.push('\n');
        }
    }
    save("cells.csv", &t)?;
    let mut t = String::from("product,from,to,share\n");
    for i in 0..n {
        for r in 0..m {
            for s in 0..m {
                writeln!(
                    t,
                    "{},{},{},{:.7}",
                    b.national.products[i],
                    b.states[r].code,
                    b.states[s].code,
                    b.cells.trade[(i * m + r) * m + s]
                )
                .map_err(fail)?;
            }
        }
    }
    save("trade.csv", &t)?;
    let last = b.record.last();
    let e = estimate::estimate(&b.record, last, true)?;
    let w = b.national.weights();
    let mut t = String::from("equation,regressor,lag,coefficient\n");
    for (y, terms) in &e.equations {
        for c in terms {
            writeln!(
                t,
                "{},{},{},{:.6}",
                cycle::NAMES[*y],
                cycle::NAMES[c.variable],
                c.lag,
                c.value
            )
            .map_err(fail)?;
        }
    }
    for (k, w) in w.iter().enumerate() {
        writeln!(t, "gdp,{},0,{w:.6}", COMPONENTS[k]).map_err(fail)?;
    }
    save("cycle.csv", &t)?;
    let mut t = format!("quarter,{}\n", cycle::NAMES[..SHOCKS].join(","));
    for (q, r) in estimate::with_identity(&b.record, &e, &w) {
        let row: Vec<String> = r.iter().map(|x| format!("{x:.5}")).collect();
        writeln!(t, "{},{}", cycle::quarter_name(q), row.join(",")).map_err(fail)?;
    }
    save("residuals.csv", &t)?;
    let mean = b.record.means(last);
    let mut t = format!("quarter,{}\n", cycle::NAMES.join(","));
    let row: Vec<String> = mean.iter().map(|x| format!("{x:.5}")).collect();
    writeln!(t, "mean,{}", row.join(",")).map_err(fail)?;
    for q in b.record.first..=last {
        let Some(mut r) = b.record.at(q).copied() else {
            continue;
        };
        // The first quarters have no trend yet and therefore no gap.
        if r[cycle::GAP].is_nan() {
            r[cycle::GAP] = 0.0;
        }
        if !r.iter().all(|x| x.is_finite()) {
            continue;
        }
        // The gap is a deviation by definition.
        let row: Vec<String> = (0..VARIABLES)
            .map(|k| {
                format!(
                    "{:.5}",
                    if k == cycle::GAP {
                        r[k]
                    } else {
                        r[k] - mean[k]
                    }
                )
            })
            .collect();
        writeln!(t, "{},{}", cycle::quarter_name(q), row.join(",")).map_err(fail)?;
    }
    save("record.csv", &t)?;
    let codes: Vec<String> = b.states.iter().map(|s| s.code.to_string()).collect();
    let mut t = format!("year,{}\n", codes.join(","));
    for (y, v) in &b.state_shocks {
        let row: Vec<String> = v.iter().map(|x| format!("{x:.4}")).collect();
        writeln!(t, "{y},{}", row.join(",")).map_err(fail)?;
    }
    save("state_shocks.csv", &t)?;
    save(
        "prices.csv",
        &prices::write(&b.prices, &b.national.products),
    )?;
    for name in [
        "trend.csv",
        "firm_ratios.csv",
        "firms.csv",
        "world_companies.csv",
    ] {
        save(name, &read(inputs, name)?)?;
    }
    if let Some(p) = &b.partners {
        save("partner_growth.csv", &p.write())?;
        save("country_groups.csv", &read(inputs, "country_groups.csv")?)?;
    }
    if let Some(f) = &b.foreign {
        let (coefficients, shares) = f.write(&b.national.products);
        save("import_coefficients.csv", &coefficients)?;
        save("partner_shares.csv", &shares)?;
    }
    if inputs.join("firm_sizes.csv").exists() {
        save("firm_sizes.csv", &read(inputs, "firm_sizes.csv")?)?;
    }
    // A region without open award data has no builders.
    if inputs.join("builders.csv").exists() {
        save("builders.csv", &read(inputs, "builders.csv")?)?;
    }
    Ok(())
}

impl Tables {
    /// Loads the folder `economy/` of a package.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let t = Csv::parse("states.csv", &read(dir, "states.csv")?)?;
        let (codes, name) = (t.numbers("code")?, t.column("name")?);
        let states: Vec<StateInfo> = (0..t.len())
            .map(|r| StateInfo {
                code: codes[r] as u32,
                name: t.text(r, name).to_string(),
            })
            .collect();
        let state = |code: f64, file: &str| {
            states
                .iter()
                .position(|s| f64::from(s.code) == code)
                .ok_or(format!("{file}: unknown state {code}"))
        };
        let m = states.len();
        let t = Csv::parse("cells.csv", &read(dir, "cells.csv")?)?;
        let (st, p) = (t.numbers("state")?, t.column("product")?);
        if m == 0 || !t.len().is_multiple_of(m) || t.is_empty() {
            return Err("cells.csv: not products times states".into());
        }
        let n = t.len() / m;
        let products: Vec<String> = (0..n).map(|r| t.text(r, p).to_string()).collect();
        for (r, code) in st.iter().enumerate() {
            if state(*code, "cells.csv")? != r / n || t.text(r, p) != products[r % n] {
                return Err(format!("cells.csv row {}: order of the cells", r + 2));
            }
        }
        let mut demand: [Vec<f64>; 5] = std::array::from_fn(|_| Vec::new());
        for (k, d) in demand.iter_mut().enumerate() {
            *d = t.numbers(COMPONENTS[k])?;
        }
        let (output, value_added, persons) = (
            t.numbers("output_meur")?,
            t.numbers("value_added_meur")?,
            t.numbers("persons")?,
        );
        let mut coefficients = vec![0.0; n * n];
        let t = Csv::parse("coefficients.csv", &read(dir, "coefficients.csv")?)?;
        let (i, j, v) = (
            t.column("supplier")?,
            t.column("buyer")?,
            t.numbers("coefficient")?,
        );
        for (r, v) in v.iter().enumerate() {
            let i = index(&products, t.text(r, i), "coefficients.csv")?;
            let j = index(&products, t.text(r, j), "coefficients.csv")?;
            coefficients[i * n + j] = *v;
        }
        let mut trade = vec![0.0; n * m * m];
        let t = Csv::parse("trade.csv", &read(dir, "trade.csv")?)?;
        let (i, from, to, v) = (
            t.column("product")?,
            t.numbers("from")?,
            t.numbers("to")?,
            t.numbers("share")?,
        );
        for (r, v) in v.iter().enumerate() {
            let i = index(&products, t.text(r, i), "trade.csv")?;
            let (a, b) = (state(from[r], "trade.csv")?, state(to[r], "trade.csv")?);
            trade[(i * m + a) * m + b] = *v;
        }
        for i in 0..n {
            for s in 0..m {
                let sum: f64 = (0..m).map(|r| trade[(i * m + r) * m + s]).sum();
                if (sum - 1.0).abs() > 1e-4 {
                    return Err(format!("trade.csv: {} into state {s}: {sum}", products[i]));
                }
                (0..m).for_each(|r| trade[(i * m + r) * m + s] /= sum);
            }
        }
        let (equations, weights) = parse_cycle(&read(dir, "cycle.csv")?)?;
        let residuals = quarters(&read(dir, "residuals.csv")?, "residuals.csv")?;
        let residuals = residuals
            .into_iter()
            .map(|(q, v)| {
                let row: Shock = v
                    .try_into()
                    .map_err(|_| "residuals.csv: columns".to_string())?;
                Ok((q.ok_or("residuals.csv: quarter")?, row))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let (mut record, mut mean_growth) = (Vec::new(), 0.0);
        for (q, v) in quarters(&read(dir, "record.csv")?, "record.csv")? {
            let row: Quarter = v
                .try_into()
                .map_err(|_| "record.csv: columns".to_string())?;
            match q {
                Some(q) => record.push((q, row)),
                None => mean_growth = row[cycle::GDP],
            }
        }
        let t = Csv::parse("trend.csv", &read(dir, "trend.csv")?)?;
        let (y, g, p) = (
            t.numbers("year")?,
            t.numbers("potential_growth")?,
            t.numbers("population_growth")?,
        );
        let trend = (0..t.len()).map(|r| (y[r] as i32, g[r], p[r])).collect();
        let t = Csv::parse("unit_states.csv", &read(dir, "unit_states.csv")?)?;
        let (u, s, w) = (
            t.numbers("unit")?,
            t.numbers("state")?,
            t.numbers("workplaces")?,
        );
        let units = (0..t.len())
            .map(|r| Ok((u[r] as usize, state(s[r], "unit_states.csv")?, w[r])))
            .collect::<Result<Vec<_>, String>>()?;
        let t = Csv::parse("firms.csv", &read(dir, "firms.csv")?)?;
        let c = |name: &str| t.column(name);
        let (id, name, product, st, share) = (
            c("id")?,
            c("name")?,
            c("product")?,
            c("state")?,
            c("share")?,
        );
        let (basis, flag, revenue, year, parent, source) = (
            c("basis")?,
            c("flag")?,
            c("revenue_meur")?,
            c("year")?,
            c("parent")?,
            c("source")?,
        );
        let firms = (0..t.len())
            .map(|r| {
                Ok(NamedFirm {
                    id: t.text(r, id).into(),
                    name: t.text(r, name).into(),
                    product: index(&products, t.text(r, product), "firms.csv")?,
                    state: state(t.number(r, st)?, "firms.csv")?,
                    share: t.number(r, share)?,
                    basis: t.text(r, basis).into(),
                    flag: t.text(r, flag).into(),
                    revenue_meur: t.maybe(r, revenue)?,
                    year: t.maybe(r, year)?.map(|y| y as i32),
                    parent: t.text(r, parent).into(),
                    source: t.text(r, source).into(),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self {
            coefficients,
            cells: Split {
                output,
                value_added,
                demand,
                trade,
            },
            persons,
            equations,
            weights,
            residuals,
            record,
            mean_growth,
            trend,
            ratios: parse_ratios(&read(dir, "firm_ratios.csv")?)?,
            firms,
            prices: match read(dir, "prices.csv") {
                Ok(text) => Some(prices::read(&text, &products)?),
                Err(_) => None,
            },
            builders: match read(dir, "builders.csv") {
                Ok(text) => {
                    let t = Csv::parse("builders.csv", &text)?;
                    let (name, awards) = (t.column("name")?, t.numbers("awards")?);
                    (0..t.len())
                        .map(|r| (t.text(r, name).to_string(), awards[r]))
                        .collect()
                }
                Err(_) => Vec::new(),
            },
            state_shocks: match read(dir, "state_shocks.csv") {
                Ok(text) => state_shocks(&text, &states)?,
                Err(_) => Vec::new(),
            },
            partners: match read(dir, "partner_growth.csv") {
                Ok(text) => Groups::parse(&text)?,
                Err(_) => Groups::default(),
            },
            sizes: match read(dir, "firm_sizes.csv") {
                Ok(text) => {
                    let t = Csv::parse("firm_sizes.csv", &text)?;
                    let p = t.column("product")?;
                    let (count, share) = (t.numbers("large_firms")?, t.numbers("large_share")?);
                    (0..t.len())
                        .filter_map(|r| {
                            let i = products.iter().position(|x| x == t.text(r, p))?;
                            Some((i, count[r], share[r]))
                        })
                        .collect()
                }
                Err(_) => Vec::new(),
            },
            foreign: match (
                read(dir, "import_coefficients.csv"),
                read(dir, "partner_shares.csv"),
            ) {
                (Ok(a), Ok(b)) => Some(Foreign::parse(&a, &b, &products)?),
                _ => None,
            },
            world: partners::companies(
                &read(dir, "world_companies.csv")?,
                &read(dir, "country_groups.csv").unwrap_or_default(),
            )?,
            products,
            states,
            units,
        })
    }
}

fn state_shocks(text: &str, states: &[StateInfo]) -> Result<Vec<(i32, Vec<f64>)>, String> {
    let t = Csv::parse("state_shocks.csv", text)?;
    let year = t.numbers("year")?;
    let columns = states
        .iter()
        .map(|s| t.numbers(&s.code.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((0..t.len())
        .map(|r| (year[r] as i32, columns.iter().map(|c| c[r]).collect()))
        .collect())
}

type Equations = Vec<(usize, Vec<Coefficient>)>;

fn parse_cycle(text: &str) -> Result<(Equations, [f64; 4]), String> {
    let t = Csv::parse("cycle.csv", text)?;
    let (y, x, lag, v) = (
        t.column("equation")?,
        t.column("regressor")?,
        t.numbers("lag")?,
        t.numbers("coefficient")?,
    );
    let variable = |name: &str| {
        cycle::NAMES
            .iter()
            .position(|n| *n == name)
            .ok_or(format!("cycle.csv: unknown variable {name}"))
    };
    let mut weights = [0.0; 4];
    let mut out: Vec<(usize, Vec<Coefficient>)> = cycle::EQUATIONS
        .iter()
        .map(|(y, _)| (*y, Vec::new()))
        .collect();
    for r in 0..t.len() {
        let dependent = variable(t.text(r, y))?;
        if dependent == cycle::GDP {
            let k = COMPONENTS[..4]
                .iter()
                .position(|c| *c == t.text(r, x))
                .ok_or("cycle.csv: unknown component")?;
            weights[k] = v[r];
            continue;
        }
        out.iter_mut()
            .find(|e| e.0 == dependent)
            .ok_or("cycle.csv: no such equation")?
            .1
            .push(Coefficient {
                variable: variable(t.text(r, x))?,
                lag: lag[r] as usize,
                value: v[r],
            });
    }
    for (k, (_, terms)) in out.iter().enumerate() {
        let want = cycle::EQUATIONS[k].1;
        if terms.len() != want.len()
            || terms
                .iter()
                .zip(want)
                .any(|(c, w)| (c.variable, c.lag) != *w)
        {
            return Err(format!(
                "cycle.csv: regressors of {}",
                cycle::NAMES[out[k].0]
            ));
        }
    }
    Ok((out, weights))
}

/// A row `quarter,value,...`; the quarter is `None` in the row `mean`.
type QuarterRow = (Option<i32>, Vec<f64>);

fn quarters(text: &str, file: &str) -> Result<Vec<QuarterRow>, String> {
    let t = Csv::parse(file, text)?;
    (0..t.len())
        .map(|r| {
            let name = t.text(r, 0);
            let q = cycle::quarter_index(name);
            if q.is_none() && name != "mean" {
                return Err(format!("{file}: bad quarter {name}"));
            }
            let row = (1..t.header().len())
                .map(|c| t.number(r, c))
                .collect::<Result<_, _>>()?;
            Ok((q, row))
        })
        .collect()
}

fn parse_ratios(text: &str) -> Result<Vec<(char, Ratios)>, String> {
    let t = Csv::parse("firm_ratios.csv", text)?;
    let (s, name) = (t.column("section")?, t.column("ratio")?);
    let q = [t.column("lower")?, t.column("median")?, t.column("upper")?];
    let mut by: BTreeMap<char, BTreeMap<String, [f64; 3]>> = BTreeMap::new();
    for r in 0..t.len() {
        let section = t
            .text(r, s)
            .chars()
            .next()
            .ok_or("firm_ratios.csv: section")?;
        by.entry(section).or_default().insert(
            t.text(r, name).into(),
            [t.number(r, q[0])?, t.number(r, q[1])?, t.number(r, q[2])?],
        );
    }
    by.into_iter()
        .map(|(section, v)| {
            let get = |name: &str| {
                v.get(name)
                    .copied()
                    .ok_or(format!("firm_ratios.csv: {section} without {name}"))
            };
            Ok((
                section,
                Ratios {
                    equity: get("equity")?,
                    cash: get("cash")?,
                    operating_result: get("operating_result")?,
                    bank_debt: get("bank_debt")?,
                    turnover: get("turnover")?,
                    material: get("material")?,
                },
            ))
        })
        .collect()
}
