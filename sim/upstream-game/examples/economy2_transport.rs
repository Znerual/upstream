//! Transport links against the record and the prototype (`docs/research/transport.md`, sections 10 and 11), and their run time.
//!
//! ```text
//! cargo run --release -p upstream-game --example economy2_transport -- loads INPUTS CELLS RECORDS [REFERENCE]
//! cargo run --release -p upstream-game --example economy2_transport -- draws INPUTS CELLS
//! cargo run --release -p upstream-game --example economy2_transport -- time PACKAGE_TRANSPORT
//! cargo run --release -p upstream-game --example economy2_transport -- closures PACKAGE PACKAGE_TRANSPORT [PACKAGE_WITH_TABLES]
//! cargo run --release -p upstream-game --example economy2_transport -- works PACKAGE PACKAGE_TRANSPORT
//! ```
//! INPUTS: output of `pipeline/transport_tables.py`. CELLS: `economy/cells.csv`. RECORDS: a table `kind,name,links,value` of published tonnes
//! (`road_kt`, `rail_kt`) and counts (`lorries_day`); the counts are not shipped. REFERENCE: a folder with the random numbers of the prototype
//! (`draws.csv`) and its tonnes by link (`base.csv` and one file per closure); with it Rust must give the same tonnes.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use upstream_game::economy2;
use upstream_game::economy2::csv::Csv;
use upstream_game::economy2::transport::build::{Settings, Statistics, freight};
use upstream_game::economy2::transport::closures::{
    Cause, ClosureState, Restriction, SnowSum, Triggers,
};
use upstream_game::economy2::transport::graph::{Flow, Graph, Heap, Layer, LinkSet, Mode};
use upstream_game::economy2::transport::routes::Routes;
use upstream_game::economy2::transport::rules::{self, TransportRules};
use upstream_game::economy2::transport::winter::{Lines, SnowDay};
use upstream_game::economy2::transport::{Transport, parse_flows, write_flows};
use upstream_game::state::CountryState;
use upstream_game::summary::{FloodFrequency, SeasonSummary, gev_shape_from_t3, l_moments};

type Result<T> = std::result::Result<T, String>;

const LORRY_T: f64 = 12.0;
/// Years from which the closures are counted by event: the reports that they are compared with begin with them.
const COUNTED_FROM: [i32; 2] = [2002, 2012];

fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn rules_and_region() -> Result<(TransportRules, Settings)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    Ok((
        rules::parse(&read(&root.join("common/transport.toml"))?)?,
        Settings::parse(&read(&root.join("austria/transport.toml"))?)?,
    ))
}

struct Setup {
    rules: TransportRules,
    settings: Settings,
    nodes: String,
    links: String,
    statistics: Statistics,
}

impl Setup {
    fn new(inputs: &Path, cells: &Path) -> Result<Self> {
        let (rules, settings) = rules_and_region()?;
        let input = |name: &str| read(&inputs.join(name));
        Ok(Self {
            nodes: input("nodes.csv")?,
            links: input("links.csv")?,
            statistics: Statistics::parse(input, &read(cells)?)?,
            rules,
            settings,
        })
    }

    fn graph(&self, settings: &Settings, draws: Option<&Csv>) -> Result<Graph> {
        let links = settings.links(&self.links, &self.rules)?;
        let mut g = Graph::parse(&self.nodes, &links, &self.rules)?;
        if let Some(t) = draws {
            // The prototype has no waterways; their factor is one.
            let mut z = vec![0.0; t.len() * g.links.len()];
            for name in t.header() {
                let l = g.link(name)?;
                for (k, x) in t.numbers(name)?.into_iter().enumerate() {
                    z[k * g.links.len() + l] = x;
                }
            }
            g.set_draws(&z, self.rules.routes.spread.value);
        }
        Ok(g)
    }
}

struct Record {
    kind: String,
    name: String,
    links: Vec<usize>,
    value: f64,
}

fn records(g: &Graph, path: &Path) -> Result<Vec<Record>> {
    let t = Csv::parse("records", &read(path)?)?;
    let (kind, name, links, value) = (
        t.column("kind")?,
        t.column("name")?,
        t.column("links")?,
        t.numbers("value")?,
    );
    (0..t.len())
        .map(|r| {
            Ok(Record {
                kind: t.text(r, kind).into(),
                name: t.text(r, name).into(),
                links: t
                    .text(r, links)
                    .split('+')
                    .map(|l| g.link(l))
                    .collect::<Result<_>>()?,
                value: value[r],
            })
        })
        .collect()
}

fn median(mut x: Vec<f64>) -> f64 {
    x.sort_by(f64::total_cmp);
    let n = x.len();
    (x[(n - 1) / 2] + x[n / 2]) / 2.0
}

fn against_records(load: &[f64], records: &[Record]) {
    let of = |r: &Record| r.links.iter().map(|l| load[*l]).sum::<f64>();
    println!("published tonnes, Mt a year: name, record, model, ratio");
    for r in records.iter().filter(|r| r.kind != "lorries_day") {
        println!(
            "  {:<8} {:<13} {:>6.2} {:>6.2} {:>5.2}",
            r.kind,
            r.name,
            r.value / 1e3,
            of(r) / 1e3,
            of(r) / r.value
        );
    }
    let ratio: Vec<f64> = records
        .iter()
        .filter(|r| r.kind == "lorries_day")
        .map(|r| of(r) * 1e3 / 366.0 / LORRY_T / r.value)
        .collect();
    let within = |f: &dyn Fn(f64) -> bool| {
        100.0 * ratio.iter().filter(|x| f(**x)).count() as f64 / ratio.len().max(1) as f64
    };
    println!(
        "counts on {} roads: median ratio {:.2}, median deviation factor {:.2}, within 30 % {:.0} %, within a factor of 2 {:.0} %",
        ratio.len(),
        median(ratio.clone()),
        median(ratio.iter().map(|x| x.max(1.0 / x)).collect()),
        within(&|x| (x - 1.0).abs() < 0.3),
        within(&|x| x.max(1.0 / x) < 2.0)
    );
}

/// Largest deviation from the tonnes of the prototype on links with at least 100 thousand t, and the deviation of all tonnes.
fn against_prototype(g: &Graph, load: &[f64], file: &Path, columns: &[&str]) -> Result<f64> {
    let t = Csv::parse("reference", &read(file)?)?;
    let link = t.column("link")?;
    let mut worst = (0.0, String::new());
    let (mut off, mut all) = (0.0, 0.0);
    let columns: Vec<Vec<f64>> = columns
        .iter()
        .map(|c| t.numbers(c))
        .collect::<Result<_>>()?;
    let road_only = columns.len() == 1;
    for r in 0..t.len() {
        let l = g.link(t.text(r, link))?;
        // Transit that never enters the country is not on the links abroad of the prototype.
        if g.links[l].abroad || road_only && g.links[l].mode != Mode::Road {
            continue;
        }
        let want: f64 = columns.iter().map(|c| c[r]).sum();
        off += (load[l] - want).abs();
        all += want;
        let e = (load[l] / want - 1.0).abs();
        if want > 100.0 && e > worst.0 {
            worst = (e, g.links[l].id.clone());
        }
    }
    println!(
        "against the prototype: largest deviation on a link {:.2} % ({}), all links {:.2} %",
        100.0 * worst.0,
        worst.1,
        100.0 * off / all
    );
    Ok(worst.0)
}

/// Flows whose transit has the share through the country of another graph (other tolls).
fn with_transit_of(flows: &[Flow], old: &Graph, new: &Graph) -> Vec<Flow> {
    let n = old.nodes.len();
    let (_, a) = old.pairs(Layer::RoadTransit);
    let (_, b) = new.pairs(Layer::RoadTransit);
    let scale = |f: &Flow| {
        let p = f.from * n + f.to;
        if b[p] > 0.02 { a[p] / b[p] } else { 0.0 }
    };
    flows
        .iter()
        .filter(|f| f.layer.mode() == Mode::Road)
        .map(|f| Flow {
            kt: if f.layer == Layer::RoadTransit {
                f.kt * scale(f)
            } else {
                f.kt
            },
            ..*f
        })
        .collect()
}

fn closed(g: &Graph, title: &str, link: &str, days: f64, flows: &[Flow]) -> Result<Vec<f64>> {
    let r = Routes::new(g, flows);
    let l = g.link(link)?;
    let set = LinkSet::of(&[l]);
    let (before, after) = (r.loads(g, &LinkSet::default()), r.loads(g, &set));
    let (meur, cut) = r.detours(g, &set).total(&r.pairs);
    println!(
        "\n{title}: {:.2} Mt a year, extra cost EUR {:.1} per t diverted, EUR {:.1} M in {days:.0} days, without a route {:.0} kt a year",
        before[l] / 1e3,
        meur * 1e3 / before[l],
        meur * days / 365.0,
        cut
    );
    let mut change: Vec<(f64, usize)> = (0..g.links.len())
        .filter(|i| *i != l && g.links[*i].mode == g.links[l].mode)
        .map(|i| (after[i] - before[i], i))
        .collect();
    change.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    for (kt, i) in change.iter().take(10) {
        println!(
            "  {:<13} {:>+7.2} Mt {:>+4.0} % {:>+6.0} lorries a day",
            g.links[*i].id,
            kt / 1e3,
            100.0 * kt / before[l],
            kt * 1e3 / 366.0 / LORRY_T
        );
    }
    Ok(after)
}

fn loads(args: &[String]) -> Result<()> {
    let [inputs, cells, table, rest @ ..] = args else {
        return Err("loads INPUTS CELLS RECORDS [REFERENCE]".into());
    };
    let mut s = Setup::new(Path::new(inputs), Path::new(cells))?;
    let reference = rest.first().map(Path::new);
    if reference.is_some() {
        // The prototype keeps the smallest flows.
        s.rules.freight.least_kt.value = 0.0;
    }
    let draws = match reference {
        Some(d) => Some(Csv::parse("draws.csv", &read(&d.join("draws.csv"))?)?),
        None => None,
    };
    let g = s.graph(&s.settings, draws.as_ref())?;
    let (flows, fit) = freight(&g, &s.settings, &s.statistics, &s.rules)?;
    println!("{fit:?}");
    let load = Routes::new(&g, &flows).loads(&g, &LinkSet::default());
    against_records(&load, &records(&g, Path::new(table))?);
    let water: f64 = g
        .links
        .iter()
        .zip(&load)
        .filter(|(l, _)| l.mode == Mode::Water && !l.abroad)
        .map(|(l, kt)| l.km * kt / 1e3)
        .sum();
    println!("Danube at home: {water:.0} million tkm");
    let mut worst: f64 = 0.0;
    if let Some(d) = reference {
        worst = against_prototype(&g, &load, &d.join("base.csv"), &["road", "rail"])?;
    }
    let mut old = s.settings.clone();
    old.tolls.motorway_eur_km = 0.0;
    old.tolls.higher_eur_km = 0.0;
    old.tolls.abroad_eur_km.values_mut().for_each(|x| *x = 0.0);
    let free = s.graph(&old, draws.as_ref())?;
    let before = with_transit_of(&flows, &g, &free);
    let cases = [
        (
            "Gleinalm tunnel, June 2024",
            "road:LEO-GRZ",
            30.0,
            "Gleinalm_tunnel.csv",
            &g,
            &flows,
        ),
        (
            "Arlberg road tunnel 2024",
            "road:LAN-BLU",
            221.0,
            "Arlberg_road_tunnel_2024.csv",
            &g,
            &flows,
        ),
        (
            "Tauern motorway 1999, no toll per km then",
            "road:BHF-MUR",
            92.0,
            "Tauern_motorway_1999.csv",
            &free,
            &before,
        ),
        (
            "Felbertauern 2013",
            "road:MIT-LIE",
            77.0,
            "Felbertauern_2013.csv",
            &g,
            &flows,
        ),
    ];
    for (title, link, days, file, g, flows) in cases {
        let after = closed(g, title, link, days, flows)?;
        if let Some(d) = reference {
            worst = worst.max(against_prototype(g, &after, &d.join(file), &["after"])?);
        }
    }
    if worst > 0.01 {
        return Err(format!("{:.1} % from the prototype", 100.0 * worst));
    }
    Ok(())
}

/// Error of the results by number of draws, against many draws.
fn draws(args: &[String]) -> Result<()> {
    let [inputs, cells] = args else {
        return Err("draws INPUTS CELLS".into());
    };
    let s = Setup::new(Path::new(inputs), Path::new(cells))?;
    let g = s.graph(&s.settings, None)?;
    // The tonnes are fixed: only the routes change with the draws.
    let (flows, _) = freight(&g, &s.settings, &s.statistics, &s.rules)?;
    let run = |draws: usize, seed: u64| -> Result<Vec<Vec<f64>>> {
        let mut rules = s.rules.clone();
        rules.routes.draws.value = draws;
        rules.routes.seed.value = seed;
        let g = Graph::parse(&s.nodes, &s.settings.links(&s.links, &rules)?, &rules)?;
        let r = Routes::new(&g, &flows);
        let mut out = vec![r.loads(&g, &LinkSet::default())];
        let mut cost = Vec::new();
        for (l, link) in g.links.iter().enumerate() {
            if !link.abroad && link.mode != Mode::Water {
                cost.push(r.compute(&g, &LinkSet::of(&[l])).total(&r.pairs).0);
            }
        }
        out.push(cost);
        Ok(out)
    };
    let truth = run(4000, 1)?;
    println!(
        "draws: median and 90 % error of the tonnes of links from 1 Mt a year, and of the cost of closing one link (from EUR 10 M a year), %"
    );
    for n in [10, 20, 30, 50, 100, 200] {
        let mut errors = [Vec::new(), Vec::new()];
        for seed in 0..5 {
            let x = run(n, 1000 + seed)?;
            for k in 0..2 {
                let least = [1000.0, 10.0][k];
                errors[k].extend(
                    x[k].iter()
                        .zip(&truth[k])
                        .filter(|(_, t)| **t > least)
                        .map(|(x, t)| 100.0 * (x / t - 1.0).abs()),
                );
            }
        }
        let q = |v: &mut Vec<f64>, p: f64| {
            v.sort_by(f64::total_cmp);
            v[(p * (v.len() - 1) as f64) as usize]
        };
        let [a, b] = &mut errors;
        println!(
            "{n:>4}: {:>5.1} {:>5.1} | {:>5.1} {:>5.1}",
            q(a, 0.5),
            q(a, 0.9),
            q(b, 0.5),
            q(b, 0.9)
        );
    }
    Ok(())
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// Run time on one thread.
fn time(args: &[String]) -> Result<()> {
    let [dir] = args else {
        return Err("time PACKAGE_TRANSPORT".into());
    };
    let (rules, _) = rules_and_region()?;
    let t0 = Instant::now();
    let t = Transport::load(Path::new(dir), rules)?;
    println!(
        "load with the routes without closures: {:.1} ms; {} draws, {} pairs",
        ms(t0),
        t.graph.draws,
        t.routes.pairs.len()
    );
    let origins: std::collections::BTreeSet<(Layer, usize)> =
        t.routes.pairs.iter().map(|p| (p.layer, p.source)).collect();
    let mut heap = Heap::default();
    let t0 = Instant::now();
    for k in 0..t.graph.draws {
        for (layer, s) in &origins {
            std::hint::black_box(t.graph.tree(*layer, k, *s, &LinkSet::default(), &mut heap));
        }
    }
    println!(
        "{} origins and layers: {:.3} ms per draw for all",
        origins.len(),
        ms(t0) / t.graph.draws as f64
    );
    let home: Vec<usize> = (0..t.graph.links.len())
        .filter(|l| !t.graph.links[*l].abroad)
        .collect();
    let mut one: Vec<(f64, usize, usize)> = home
        .iter()
        .map(|l| {
            let t0 = Instant::now();
            let d = t.routes.compute(&t.graph, &LinkSet::of(&[*l]));
            (ms(t0), d.routed, *l)
        })
        .collect();
    one.sort_by(|a, b| a.0.total_cmp(&b.0));
    let last = one[one.len() - 1];
    println!(
        "one closed link: median {:.2} ms, 90 % {:.2} ms, longest {:.2} ms ({}, {} trees)",
        one[one.len() / 2].0,
        one[one.len() * 9 / 10].0,
        last.0,
        t.graph.links[last.2].id,
        last.1
    );
    // Sets of links in a fixed mixed order.
    for size in [3, 10, 30] {
        let sets: Vec<LinkSet> = (0..20)
            .map(|k| {
                let pick: Vec<usize> = (0..size)
                    .map(|i| home[(k * 7919 + i * 104_729 + k * i * 31) % home.len()])
                    .collect();
                LinkSet::of(&pick)
            })
            .collect();
        let t0 = Instant::now();
        for s in &sets {
            std::hint::black_box(t.routes.compute(&t.graph, s));
        }
        println!(
            "{size} closed links: mean {:.2} ms",
            ms(t0) / sets.len() as f64
        );
    }
    let set = LinkSet::of(&home[..3]);
    t.routes.detours(&t.graph, &set);
    let t0 = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(t.routes.detours(&t.graph, &set));
    }
    println!("a set from the store: {:.5} ms", ms(t0) / 1000.0);
    let again = parse_flows(&t.graph, &write_flows(&t.graph, &t.flows))?;
    if again.len() != t.flows.len() {
        return Err("flows are lost in writing".into());
    }
    Ok(())
}

/// Annual maxima by unit from the record of floods of the package.
fn flood_record(path: &Path) -> Result<Vec<Vec<f64>>> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let short = "flood_record.bin: too short";
    let mut at = 0;
    for _ in 0..2 {
        at += b[at..].iter().position(|x| *x == b'\n').ok_or(short)? + 1;
    }
    let mut take = |n: usize| {
        at += n;
        b.get(at - n..at).ok_or(short)
    };
    let word = |x: &[u8]| x.iter().rev().fold(0usize, |s, b| s << 8 | usize::from(*b));
    let units = word(take(4)?);
    (0..units)
        .map(|_| {
            let n = word(take(4)?);
            Ok(take(8 * n)?
                .as_chunks::<8>()
                .0
                .iter()
                .map(|c| f64::from_le_bytes(*c))
                .collect())
        })
        .collect()
}

/// Return period of the largest flow by year from 1961 on and unit, from the fit over the whole record.
fn return_periods(package: &Path, last_year: i32) -> Result<BTreeMap<i32, BTreeMap<u32, f64>>> {
    let mut out: BTreeMap<i32, BTreeMap<u32, f64>> = BTreeMap::new();
    let record = flood_record(&package.join("cache/flood_record.bin"))?;
    for (u, maxima) in record.iter().enumerate() {
        let fit = l_moments(maxima)
            .and_then(|m| FloodFrequency::fit_l_moments(maxima, gev_shape_from_t3(m.2)));
        let Some(fit) = fit else { continue };
        for (i, q) in maxima.iter().enumerate() {
            let year = last_year - (maxima.len() - 1 - i) as i32;
            if year >= 1961 {
                let units = out.entry(year).or_default();
                units.insert(u as u32, fit.return_period(*q));
            }
        }
    }
    Ok(out)
}

/// The dams of the March on the Northern Railway against its closures (`docs/research/transport.md`, section 22). The limits were
/// fixed before the first run.
fn works(args: &[String]) -> Result<()> {
    const LINE: &str = "rail:WIE-DRA";
    const SEEDS: u64 = 1000;
    let [package, dir] = args else {
        return Err("works PACKAGE PACKAGE_TRANSPORT".into());
    };
    let package = Path::new(package);
    let (rules, _) = rules_and_region()?;
    let t = Transport::load(Path::new(dir), rules)?;
    let r = &t.rules.closures;
    let line = t.graph.link(LINE)?;
    let dates = read(&package.join("dates.txt"))?;
    let last_year = dates.split_whitespace().last().and_then(|d| d.get(..4));
    let last_year = last_year
        .and_then(|y| y.parse().ok())
        .ok_or("dates.txt: no year")?;
    let floods = return_periods(package, last_year)?;
    // Mean days closed of a year at a protection level; 0 without a closure.
    let days = |year: i32, protection: f64| -> f64 {
        let mut graph = t.graph.clone();
        graph.links[line].protection_years = protection;
        let trigger = Triggers {
            floods: floods.get(&year).map_or_else(BTreeMap::new, |f| {
                f.iter().map(|(u, years)| (*u, (*years, 0.0))).collect()
            }),
            ..Triggers::default()
        };
        let mut sum = 0.0;
        for seed in 0..SEEDS {
            let mut s = ClosureState::new(seed);
            s.add(&graph, &t.exposure, &trigger, r);
            let on_line = s.closures.iter().filter(|c| usize::from(c.link) == line);
            sum += on_line.map(|c| c.until - c.from).sum::<f64>();
        }
        sum / SEEDS as f64
    };
    let (before, after) = (years_of(1997, 2012), years_of(2013, 2023));
    let mut table: BTreeMap<i32, [f64; 2]> = BTreeMap::new();
    println!("year, largest return period on the line, mean days closed at 30 and at 100 years");
    let on_line: Vec<u32> = t
        .exposure
        .in_the_open(0.0)
        .filter(|p| p.0 == line)
        .map(|p| p.1)
        .collect();
    for year in years_of(1961, 2023) {
        let row = [days(year, 30.0), days(year, 100.0)];
        let largest = floods.get(&year).map_or(0.0, |f| {
            let of_line = on_line.iter().filter_map(|u| f.get(u));
            of_line.copied().fold(0.0, f64::max)
        });
        if row[0] > 0.0 || year >= 1997 {
            println!("{year} {largest:8.1} {:6.1} {:6.1}", row[0], row[1]);
        }
        table.insert(year, row);
    }
    let closed = |years: &[i32], work: usize| -> Vec<i32> {
        let hit = years.iter().filter(|y| table[*y][work] > 0.0);
        hit.copied().collect()
    };
    let first = closed(&before, 0);
    let others = first.iter().filter(|y| ![1997, 2006].contains(*y)).count();
    let mean = before.iter().map(|y| table[y][0]).sum::<f64>() / before.len() as f64;
    let (with, without) = (closed(&after, 1), closed(&after, 0));
    let verdict = |ok: bool| if ok { "passed" } else { "FAILED" };
    let both = first.contains(&1997) && first.contains(&2006);
    println!("R1 closed {first:?}: {}", verdict(both && others <= 2));
    println!(
        "R2 {mean:.2} days a year: {}",
        verdict((1.75..=7.0).contains(&mean))
    );
    println!(
        "R3 with the work closed {with:?}: {}",
        verdict(with.is_empty())
    );
    println!(
        "R4 without the work closed {without:?}: {}",
        verdict(!without.is_empty())
    );
    Ok(())
}

fn years_of(from: i32, to: i32) -> Vec<i32> {
    (from..=to).collect()
}

/// Triggers and closures of the record of weather, by season.
fn closures(args: &[String]) -> Result<()> {
    let (package, dir, tables) = match args {
        [package, dir] => (package, dir, None),
        [package, dir, tables] => (package, dir, Some(tables)),
        _ => return Err("closures PACKAGE PACKAGE_TRANSPORT [PACKAGE_WITH_TABLES]".into()),
    };
    let package = Path::new(package);
    let (rules, _) = rules_and_region()?;
    let t = Transport::load(Path::new(dir), rules)?;
    let r = &t.rules.closures;
    let units = Csv::parse("units.csv", &read(&package.join("units.csv"))?)?;
    let (elevation, area) = (
        units.numbers("mean_elevation_m")?,
        units.numbers("area_km2")?,
    );
    let n = units.len();
    let hazards = upstream_sim::hazards::HazardParams::from_toml(&read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions/common/hazards.toml"),
    )?)?;
    let dates = read(&package.join("dates.txt"))?;
    let dates: Vec<(i32, u32, u32)> = dates
        .split_whitespace()
        .map(|d| {
            let p: Vec<i32> = d.split('-').map(|x| x.parse().unwrap_or(0)).collect();
            (p[0], p[1] as u32, p[2] as u32)
        })
        .collect();
    let forcing = std::fs::read(package.join("forcing.f32")).map_err(|e| e.to_string())?;
    let columns = forcing.len() / 4 / dates.len() / n;
    let value = |day: usize, u: usize, c: usize| {
        let i = 4 * ((day * n + u) * columns + c);
        f64::from(f32::from_le_bytes(std::array::from_fn(|k| forcing[i + k])))
    };
    let first = dates
        .iter()
        .position(|d| *d == (1960, 12, 1) || d.0 >= 1961)
        .ok_or("no days from 1961 on")?;
    let years = (dates.len() - first) as f64 / 365.25;
    let mut counted: BTreeMap<(i32, Cause, String), Vec<(u64, i32)>> = BTreeMap::new();
    let (mut snow, mut rain) = (SnowSum::default(), vec![[0.0; 3]; n]);
    let mut all = Triggers::default();
    let lines_open = Lines::new(&t);
    // Snow on the ground by degree-days (4 mm per degree and day), in place of the snow model of the game.
    let mut ground = vec![0.0_f64; n];
    for (day, date) in dates.iter().enumerate() {
        let mut fall = vec![0.0; n];
        for u in 0..n {
            let (mm, air) = (
                value(day, u, 0),
                (value(day, u, 1) + value(day, u, 2)) / 2.0,
            );
            let frozen = air < hazards.snow_below_c;
            fall[u] = if frozen { mm } else { 0.0 };
            ground[u] = (ground[u] + fall[u] - 4.0 * air.max(0.0)).max(0.0);
            rain[u].rotate_left(1);
            rain[u][2] = if frozen { 0.0 } else { mm };
            if day >= first
                && !frozen
                && mm > 0.0
                && hazards.debris_months.contains(&date.1)
                && elevation[u] >= hazards.debris_min_elevation_m
                && upstream_sim::hazards::debris_rain(&rain[u], area[u], &hazards).is_some()
            {
                all.debris.push((day as i32, u as u32));
            }
        }
        if day >= first {
            let (mut precip, mut air) = (vec![0.0; n], vec![0.0; n]);
            for u in 0..n {
                precip[u] = value(day, u, 0);
                air[u] = (value(day, u, 1) + value(day, u, 2)) / 2.0;
            }
            let slow = lines_open.snow(day as i32, &precip, &air, &elevation, hazards.snow_below_c);
            all.winter.extend(slow);
            all.restrictions
                .extend(lines_open.temperature(day as i32, &air, &elevation));
        }
        for u in snow.step(&fall, &elevation, &ground, r) {
            if day >= first {
                all.snow.push((day as i32, u));
            }
        }
    }
    let links: Vec<usize> = (0..t.graph.links.len())
        .filter(|l| !t.graph.links[*l].abroad && t.graph.links[*l].mode != Mode::Water)
        .collect();
    // Open km that the debris flows of June 2013 met: every unit once.
    let of_june: std::collections::BTreeSet<u32> = all
        .debris
        .iter()
        .filter(|(d, _)| {
            let (y, m, k) = dates[*d as usize];
            y == 2013 && (m == 5 && k == 31 || m == 6 && k <= 4)
        })
        .map(|x| x.1)
        .collect();
    let mut open = [0.0; 2];
    let table = Csv::parse(
        "link_units.csv",
        &read(&Path::new(dir).join("link_units.csv"))?,
    )?;
    let (unit, km, weighted, link) = (
        table.numbers("unit")?,
        table.numbers("open_km")?,
        table.numbers("debris_km")?,
        table.column("link")?,
    );
    for row in 0..table.len() {
        if of_june.contains(&(unit[row] as u32)) && km[row] > r.least_open_km.value {
            match t.graph.links[t.graph.link(table.text(row, link))?].mode {
                Mode::Road => open[0] += km[row],
                Mode::Rail => open[1] += km[row],
                Mode::Water => {}
            }
        }
    }
    let sum: f64 = (0..table.len())
        .filter(|r_| of_june.contains(&(unit[*r_] as u32)) && km[*r_] > r.least_open_km.value)
        .filter(|r_| !table.text(*r_, link).starts_with("water"))
        .map(|r_| weighted[r_])
        .sum();
    println!(
        "June 2013: {sum:.0} km weighted by the slopes above, {:.4} hits per weighted km",
        5.0 / sum
    );
    println!(
        "June 2013: debris-flow rule met in {} units with {:.0} km of road and {:.0} km of railway in the open; the five lines known to be \
         hit give {:.3} hits per km",
        of_june.len(),
        open[0],
        open[1],
        5.0 / (open[0] + open[1])
    );
    // Railways hit by debris flows that a report or the press dates, from 2012 to 2021 without June 2013 (section 13): does the rule fire there on
    // the day or the two before, and how many hits does it expect in these years on all railways?
    let mut met: BTreeMap<usize, Vec<(i32, f64)>> = BTreeMap::new();
    for row in 0..table.len() {
        let l = t.graph.link(table.text(row, link))?;
        if t.graph.links[l].mode == Mode::Rail && km[row] > r.least_open_km.value {
            for (day, _) in all.debris.iter().filter(|x| x.1 == unit[row] as u32) {
                met.entry(l).or_default().push((*day, weighted[row]));
            }
        }
    }
    for (name, date) in [
        ("rail:LEO-SEL", (2012, 6, 17)),
        ("rail:BRU-WRN", (2016, 7, 2)),
        ("rail:GRZ-LEI", (2018, 4, 17)),
        ("rail:LAN-BLU", (2018, 8, 1)),
        ("rail:BHF-SPI", (2020, 7, 3)),
    ] {
        let day = dates.iter().position(|d| *d == date).ok_or("no such day")? as i32;
        let near = met.get(&t.graph.link(name)?).into_iter().flatten();
        let km: f64 = near
            .filter(|x| (day - 2..=day).contains(&x.0))
            .map(|x| x.1)
            .fold(0.0, |a, b| a + b);
        println!("  {name} hit on {date:?}: the rule was met on {km:.1} weighted km of it");
    }
    let expected = |from: i32, to: i32| -> f64 {
        met.values()
            .flatten()
            .filter(|x| {
                let (y, m, _) = dates[x.0 as usize];
                (from..=to).contains(&y) && (y, m) != (2013, 6)
            })
            .map(|x| 1.0 - (-r.debris_per_km.value.middle() * x.1).exp())
            .sum()
    };
    println!(
        "  hits expected on railways 2012 to 2021 without June 2013: {:.1}",
        expected(2012, 2021)
    );
    // Floods: the largest flow of the year, on 1 July.
    let last_year = dates[dates.len() - 1].0;
    let mut floods: BTreeMap<i32, BTreeMap<u32, (f64, f64)>> = BTreeMap::new();
    for (year, units) in return_periods(package, last_year)? {
        if let Some(day) = dates.iter().position(|d| *d == (year, 7, 1)) {
            let of_year = units.into_iter().map(|(u, years)| (u, (years, day as f64)));
            floods.insert(year, of_year.collect());
        }
    }
    let seeds = 20;
    let mut by_cause: BTreeMap<Cause, (f64, f64)> = BTreeMap::new();
    let mut arlberg = (0.0, 0.0);
    let mut danube = 0.0;
    // Closed lines of every season by its time of the year (winter first) and cause; storms: last day and lines.
    let mut lines: [BTreeMap<Cause, Vec<usize>>; 4] = Default::default();
    let mut storms: Vec<(i32, usize)> = Vec::new();
    let mut seasons: Vec<(f64, usize, f64)> = Vec::new();
    let mut record_seasons: Vec<(usize, Triggers)> = Vec::new();
    for seed in 0..seeds {
        let mut s = ClosureState::new(seed);
        let mut day = first;
        // Calendar seasons.
        while let Some(next) =
            (day + 80..dates.len()).find(|d| dates[*d].2 == 1 && dates[*d].1.is_multiple_of(3))
        {
            let inside = |d: &i32| (day..next).contains(&(*d as usize));
            let trigger = Triggers {
                debris: all
                    .debris
                    .iter()
                    .copied()
                    .filter(|x| inside(&x.0))
                    .collect(),
                snow: all.snow.iter().copied().filter(|x| inside(&x.0)).collect(),
                winter: all
                    .winter
                    .iter()
                    .copied()
                    .filter(|x| inside(&x.day))
                    .collect(),
                restrictions: all
                    .restrictions
                    .iter()
                    .copied()
                    .filter(|x| inside(&(x.from as i32)))
                    .collect(),
                floods: floods
                    .get(&dates[day].0)
                    .into_iter()
                    .chain(floods.get(&dates[next - 1].0))
                    .flatten()
                    .filter(|(_, (_, d))| inside(&(*d as i32)))
                    .map(|(u, x)| (*u, *x))
                    .collect(),
                ..Triggers::default()
            };
            if seed == 0 {
                record_seasons.push((day, trigger.clone()));
            }
            let old = s.closures.len();
            s.add(&t.graph, &t.exposure, &trigger, r);
            let mut kinds: BTreeMap<Cause, std::collections::BTreeSet<u16>> = BTreeMap::new();
            for c in &s.closures[old..] {
                kinds.entry(c.cause).or_default().insert(c.link);
            }
            let quarter = (dates[day].1 % 12 / 3) as usize;
            for cause in [
                Cause::Flood,
                Cause::DebrisFlow,
                Cause::AvalancheDanger,
                Cause::Snow,
            ] {
                lines[quarter]
                    .entry(cause)
                    .or_default()
                    .push(kinds.get(&cause).map_or(0, |k| k.len()));
            }
            let mut starts: Vec<i32> = s.closures[old..]
                .iter()
                .filter(|c| c.cause == Cause::AvalancheDanger)
                .map(|c| c.from as i32)
                .collect();
            starts.sort_unstable();
            for d in starts {
                match storms.last_mut() {
                    Some((last, k)) if d >= *last && d - *last <= 2 => (*last, *k) = (d, *k + 1),
                    _ => storms.push((d, 1)),
                }
            }
            for c in &s.closures[old..] {
                let mode = t.graph.links[usize::from(c.link)].mode;
                let year = dates[(c.from as usize).min(dates.len() - 1)].0;
                for from in COUNTED_FROM.into_iter().filter(|y| year >= *y) {
                    let key = (from, c.cause, format!("{mode:?}"));
                    counted.entry(key).or_default().push((seed, c.from as i32));
                }
            }
            for c in &s.closures[old..] {
                let l = usize::from(c.link);
                if t.graph.links[l].mode == Mode::Water {
                    danube += 1.0;
                    continue;
                }
                let e = by_cause.entry(c.cause).or_default();
                e.0 += 1.0;
                e.1 += c.until - c.from;
                if t.graph.links[l].id == "rail:LAN-BLU" && c.cause == Cause::AvalancheDanger {
                    arlberg.0 += 1.0;
                    arlberg.1 += c.until - c.from;
                }
            }
            let sets = s.sets(day as f64, r.most_sets.value);
            let t0 = Instant::now();
            let mut meur = 0.0;
            for set in &sets {
                meur += t
                    .routes
                    .compute(&t.graph, &set.links)
                    .total(&t.routes.pairs)
                    .0
                    * set.days()
                    / 365.0;
            }
            seasons.push((ms(t0), sets.len(), meur));
            day = next;
            s.forget(day as f64);
        }
    }
    let part = seeds as f64 * years;
    println!(
        "closures {:.0} years, {seeds} seeds, {} links by road and rail",
        years,
        links.len()
    );
    for (cause, (count, days)) in &by_cause {
        println!(
            "  {cause:?}: {:.4} a year and link, {:.2} in the country, mean {:.1} days",
            count / part / links.len() as f64,
            count / part,
            days / count
        );
    }
    for ((from, cause, mode), list) in &mut counted {
        let since = dates[first..].iter().filter(|d| d.0 >= *from).count() as f64 / 365.25;
        list.sort_unstable();
        let next = |w: &&[(_, i32)]| w[0].0 != w[1].0 || w[1].1 - w[0].1 > 3;
        println!(
            "  {mode} closed by {cause:?} since {from}: {:.2} closures and {:.2} events a year (closures within 3 days: one event)",
            list.len() as f64 / seeds as f64 / since,
            (1 + list.windows(2).filter(next).count()) as f64 / seeds as f64 / since
        );
    }
    println!(
        "  Arlberg railway for avalanche danger: {:.2} closures and {:.1} days a year; Danube sections by flood {:.2} a year",
        arlberg.0 / part,
        arlberg.1 / part,
        danube / part
    );
    for (name, by) in ["winter", "spring", "summer", "autumn"].iter().zip(&lines) {
        for (cause, count) in by {
            let mut v = count.clone();
            v.sort_unstable();
            let at = |p: f64| v[(p * (v.len() - 1) as f64) as usize];
            println!(
                "  {name} {cause:?}: closed lines mean {:.2}, median {}, 95 % {}, most {}",
                v.iter().sum::<usize>() as f64 / v.len() as f64,
                at(0.5),
                at(0.95),
                at(1.0)
            );
        }
    }
    let mut size: Vec<usize> = storms.iter().map(|x| x.1).collect();
    size.sort_unstable();
    println!(
        "  snowfalls with closures for avalanche danger: {:.2} a year; lines in one: mean {:.1}, median {}, 95 % {}, most {}",
        size.len() as f64 / part,
        size.iter().sum::<usize>() as f64 / size.len() as f64,
        size[size.len() / 2],
        size[size.len() * 95 / 100],
        size[size.len() - 1]
    );
    let load = t.routes.loads(&t.graph, &LinkSet::default());
    for (name, mode) in [("roads", Mode::Road), ("railways", Mode::Rail)] {
        let of = |x: &&SnowDay| t.graph.links[usize::from(x.link)].mode == mode;
        let list: Vec<&SnowDay> = all.winter.iter().filter(of).collect();
        let k = links
            .iter()
            .filter(|l| t.graph.links[**l].mode == mode)
            .count() as f64;
        let days: f64 = list.iter().map(|x| x.hours / 24.0).sum();
        let mut speed: Vec<f64> = list.iter().map(|x| x.speed).collect();
        speed.sort_by(f64::total_cmp);
        let cost: f64 = list
            .iter()
            .map(|x| {
                let l = usize::from(x.link);
                load[l] / 365.0 * x.hours / 24.0
                    * t.graph.links[l].time_cost
                    * (1.0 / x.speed - 1.0)
                    / 1e3
            })
            .sum();
        let stuck: f64 = list.iter().map(|x| x.stuck).sum();
        println!(
            "  {name} slowed by snow: {:.1} snow days and {:.1} days a year and line, speed median {:.2}, 5 % {:.2}, least {:.2}; capacity above 0.85 on {:.0} % of them; EUR {:.2} M a year; {:.2} short closures expected a year, day by day, on {:.1} line-days",
            list.len() as f64 / years / k,
            days / years / k,
            speed[speed.len() / 2],
            speed[speed.len() / 20],
            speed[0],
            100.0 * list.iter().filter(|x| x.capacity > 0.85).count() as f64 / list.len() as f64,
            cost / years,
            stuck / years,
            list.iter().filter(|x| x.stuck > 0.0).count() as f64 / years
        );
        // Days with snow by year: the spread.
        let mut by: BTreeMap<i32, f64> = BTreeMap::new();
        for x in &list {
            *by.entry(dates[x.day as usize].0).or_default() += 1.0 / k;
        }
        let mut v: Vec<f64> = by.values().copied().collect();
        v.sort_by(f64::total_cmp);
        println!(
            "    snow days by year and line: least {:.1}, median {:.1}, most {:.1}",
            v[0],
            v[v.len() / 2],
            v[v.len() - 1]
        );
        let mut top: Vec<(f64, &str)> = links
            .iter()
            .filter(|l| t.graph.links[**l].mode == mode)
            .map(|l| {
                let n = list.iter().filter(|x| usize::from(x.link) == *l).count();
                (n as f64 / years, t.graph.links[*l].id.as_str())
            })
            .collect();
        top.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!(
            "    most: {:?}; least: {:?}",
            &top[..4],
            &top[top.len() - 3..]
        );
    }
    // Heat and cold on the railways, by class of the speed and by period.
    let rails = links
        .iter()
        .filter(|l| t.graph.links[**l].mode == Mode::Rail)
        .count() as f64;
    for cause in [Cause::Heat, Cause::Cold] {
        for (name, from, to) in [
            ("1961 to 1990", 1961, 1990),
            ("1991 to 2023", 1991, 2023),
            ("2014 to 2023", 2014, 2023),
        ] {
            let of = |x: &&Restriction| {
                x.cause == cause && (from..=to).contains(&dates[x.from as usize].0)
            };
            let list: Vec<&Restriction> = all.restrictions.iter().filter(of).collect();
            let span = f64::from(to - from + 1);
            let mut by_line: BTreeMap<u16, usize> = BTreeMap::new();
            let mut by_capacity: BTreeMap<u32, usize> = BTreeMap::new();
            let mut cost = 0.0;
            // Days by the share of the way that is hot or cold, at the lost time of the first class.
            let first = match cause {
                Cause::Heat => &t.rules.winter.heat[0],
                _ => &t.rules.winter.cold[0],
            };
            let mut whole = 0.0;
            for x in &list {
                whole += (1.0 / x.speed - 1.0) / (1.0 / first.speed - 1.0);
                *by_line.entry(x.link).or_default() += 1;
                *by_capacity
                    .entry((100.0 * x.capacity).round() as u32)
                    .or_default() += 1;
                let l = usize::from(x.link);
                cost += load[l] / 365.0
                    * (x.until - x.from)
                    * t.graph.links[l].time_cost
                    * (1.0 / x.speed - 1.0)
                    / 1e3;
            }
            let most = by_line.iter().max_by_key(|x| x.1);
            println!(
                "  railways {cause:?} {name}: {:.2} days a year and line ({:.2} by share of the way), {} lines ever, EUR {:.3} M a year; days by capacity left {:?}; most {:?}",
                list.len() as f64 / span / rails,
                whole / span / rails,
                by_line.len(),
                cost / span,
                by_capacity
                    .iter()
                    .map(|(c, n)| (*c, (100.0 * *n as f64 / span / rails).round() / 100.0))
                    .collect::<Vec<_>>(),
                most.map(|(l, n)| (t.graph.links[usize::from(*l)].id.as_str(), *n as f64 / span))
            );
        }
    }
    let with = seasons.iter().filter(|s| s.1 > 0).count();
    let mut time: Vec<f64> = seasons.iter().filter(|s| s.1 > 0).map(|s| s.0).collect();
    time.sort_by(f64::total_cmp);
    let mut cost: Vec<f64> = seasons.iter().map(|s| s.2).collect();
    cost.sort_by(f64::total_cmp);
    let q = |v: &[f64], p: f64| v[(p * (v.len() - 1) as f64) as usize];
    println!(
        "seasons with closures {:.0} %; routing in these: median {:.1} ms, 95 % {:.1} ms, longest {:.1} ms",
        100.0 * with as f64 / seasons.len() as f64,
        q(&time, 0.5),
        q(&time, 0.95),
        q(&time, 1.0)
    );
    println!(
        "extra cost of a season: mean EUR {:.2} M, median {:.2}, 95 % {:.1}, 99 % {:.1}, largest {:.1}",
        cost.iter().sum::<f64>() / cost.len() as f64,
        q(&cost, 0.5),
        q(&cost, 0.95),
        q(&cost, 0.99),
        q(&cost, 1.0)
    );
    if let Some(tables) = tables {
        whole_season(Path::new(tables), &record_seasons)?;
    }
    Ok(())
}

/// Step of the economic model over the seasons of the record, with and without what the weather may close: the difference is the full cost of
/// the transport links, with the closures, the routes, the effect and the loss solver.
fn whole_season(package: &Path, seasons: &[(usize, Triggers)]) -> Result<()> {
    let regions = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let common = regions.join("common");
    let config = |on: bool| -> Result<upstream_game::Config> {
        let text = read(&common.join("economy2.toml"))?;
        let lines = text.lines().map(|l| match l.starts_with("transport = ") {
            true => l.replacen(&format!("value = {}", !on), &format!("value = {on}"), 1),
            false => l.to_string(),
        });
        let text = lines.collect::<Vec<_>>().join("\n");
        let mut cfg = upstream_game::Config::load(&common, &regions.join("austria"))?
            .with_economy2(&text, &read(&regions.join("austria/economy2.toml"))?)?
            .with_transport(&read(&common.join("transport.toml"))?)?;
        let rules = cfg.economy2.as_mut().ok_or("no economy2.toml")?;
        match rules.attach(package)? {
            Some(m) => Err(m.text().into()),
            None => Ok(cfg),
        }
    };
    let (cfg, off) = (config(true)?, config(false)?);
    let calm = SeasonSummary::calm(9.0e6);
    let (mut plain, mut with, mut quiet) = (Vec::new(), Vec::new(), Vec::new());
    let (mut lost, mut largest) = (Vec::new(), (0.0, String::new()));
    let mut parts = [0.0; 4];
    for seed in 0..5 {
        let mut st = CountryState::new(&cfg, seed);
        // The seasons of the record are played from 2030 on, when the losses act.
        while st.year() < 2030 {
            economy2::step(&off, &mut st, &calm, &[], 1.0).ok_or("the model does not run")?;
            st.season += 1;
        }
        // The economy in the size of the tables (2022); the step alone does not move it.
        let base = &economy2::model(&cfg).ok_or("no model")?.baseline;
        st.gdp_meur_year = base.season_value_added() * 52.0 / economy2::shock::WEEKS as f64;
        let mut without = st.clone();
        for (k, (day, trigger)) in seasons.iter().enumerate() {
            let t0 = Instant::now();
            economy2::step(&off, &mut without, &calm, &[], 1.0);
            let before = ms(t0);
            let summary = SeasonSummary {
                transport: trigger.after(-(*day as i32)),
                ..calm.clone()
            };
            let t0 = Instant::now();
            let report = economy2::step(&cfg, &mut st, &summary, &[], 1.0).ok_or("no report")?;
            let after = ms(t0) - before;
            st.season += 1;
            without.season += 1;
            let x = report
                .losses
                .as_ref()
                .map_or(0.0, |l| l.causes()[economy2::shock::TRANSPORT]);
            let closed = report.transport.as_ref().map_or(0, |t| t.closed.len());
            if let Some(t) = &report.transport {
                for (sum, x) in
                    parts
                        .iter_mut()
                        .zip([t.extra_meur, t.transit_meur, t.detour_kt, t.stopped_kt])
                {
                    *sum += x;
                }
            }
            if closed > 0 {
                with.push(after);
            } else {
                quiet.push(after);
            }
            plain.push(before);
            lost.push(x);
            if x > largest.0 {
                largest = (x, format!("season {k} of the record, {closed} closures"));
            }
        }
    }
    let sorted = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v
    };
    let show = |name: &str, v: Vec<f64>| {
        let v = sorted(v);
        let q = |p: f64| v[(p * (v.len() - 1) as f64) as usize];
        println!(
            "  {name}: {} seasons, median {:.2}, 95 % {:.2}, 99 % {:.2}, longest {:.2}",
            v.len(),
            q(0.5),
            q(0.95),
            q(0.99),
            q(1.0)
        );
    };
    println!("step of the economic model, ms");
    show("without closures", plain);
    show("more in a season without a closed line", quiet);
    show("more in a season with closed lines", with);
    println!(
        "lost by closed lines, million EUR a season, mean {:.2}",
        lost.iter().sum::<f64>() / lost.len() as f64
    );
    let part = |k: usize| parts[k] / lost.len() as f64;
    println!(
        "  detours at home {:.2} and of the transit {:.2} million EUR, {:.1} thousand t with a detour and {:.2} thousand t without a way",
        part(0),
        part(1),
        part(2),
        part(3)
    );
    show("lost", lost);
    println!("  largest {:.1}: {}", largest.0, largest.1);
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((a, rest)) if a == "loads" => loads(rest),
        Some((a, rest)) if a == "draws" => draws(rest),
        Some((a, rest)) if a == "time" => time(rest),
        Some((a, rest)) if a == "closures" => closures(rest),
        Some((a, rest)) if a == "works" => works(rest),
        _ => Err("loads, draws, time, closures or works".into()),
    }
}
