//! The synthetic firm network (`docs/modules/economy.md`, section 6b): what it holds, what the failure of one firm costs against
//! the same closure spread over its cell, and what a season costs.
//!
//! `cargo run --release -p upstream-game --example economy2_chains -- <regions/x> <regions/common> <package dir> [seed]`

use std::path::Path;
use std::time::Instant;

use upstream_game::data::Config;
use upstream_game::economy2::chains::{self, ChainState, Network};
use upstream_game::economy2::shock::{Disturbance, FIRM, INPUT, Loss};
use upstream_game::economy2::{self, Model};

type Failure = Box<dyn std::error::Error>;

/// Total loss over the seasons, million EUR, and the share of the loss outside `cell` that the five cells hit most carry.
fn summary(losses: &[Loss], cell: usize) -> (f64, f64, f64) {
    let total: f64 = losses.iter().map(|l| l.total_meur).sum();
    let n = losses[0].parts.len();
    let mut by: Vec<f64> = (0..n)
        .filter(|c| *c != cell)
        .map(|c| losses.iter().map(|l| l.parts[c].iter().sum::<f64>()).sum())
        .collect();
    let own: f64 = losses
        .iter()
        .map(|l| l.parts[cell].iter().sum::<f64>())
        .sum();
    by.sort_by(|a, b| b.total_cmp(a));
    let others: f64 = by.iter().filter(|x| **x > 0.0).sum();
    let top: f64 = by.iter().take(5).sum();
    (
        total,
        total - own,
        if others > 0.0 { top / others } else { 0.0 },
    )
}

/// A closure of the share `share` of a cell for one season and three calm ones.
fn cell_level(model: &Model, cell: usize, share: f64) -> Vec<Loss> {
    let mut closed = vec![0.0; model.weight.len()];
    let calm = Disturbance::flood(closed.clone());
    closed[cell] = share;
    let d = Disturbance::flood(closed);
    let mut state = None;
    (0..4)
        .map(|k| {
            model.baseline.season(
                &mut state,
                if k == 0 { &d } else { &calm },
                &model.rules.shocks,
            )
        })
        .collect()
}

fn quantile(v: &mut [f64], q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q).round() as usize]
}

fn factors(
    model: &Model,
    net: &Network,
    nodes: &[usize],
    closed: f64,
) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
    let (mut total, mut indirect, mut top_net, mut top_cell) = (vec![], vec![], vec![], vec![]);
    for node in nodes {
        let x = net.nodes[*node];
        let (firm, _) =
            chains::failure(net, &model.baseline, &model.rules.shocks, *node, closed, 4);
        let a = summary(&firm, x.cell);
        let b = summary(&cell_level(model, x.cell, closed * x.share), x.cell);
        total.push(a.0 / b.0);
        if b.1 > 0.0 {
            indirect.push(a.1 / b.1);
        }
        top_net.push(a.2);
        top_cell.push(b.2);
    }
    (total, indirect, top_net, top_cell)
}

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [region, common, package, rest @ ..] = args.as_slice() else {
        return Err("economy2_chains <region> <common> <package dir> [seed]".into());
    };
    let seed: u64 = rest.first().map_or(Ok(1), |s| s.parse())?;
    let mut cfg = Config::load(Path::new(common), Path::new(region))?;
    let eco = cfg.economy2.as_mut().ok_or("no economy2.toml")?;
    eco.country.enabled = true;
    eco.attach(Path::new(package))?;
    let model = economy2::model(&cfg).ok_or("no folder economy/")?.clone();
    let (n, base, rules) = (
        model.tables.products.len(),
        &model.baseline,
        &model.rules.shocks,
    );
    let t = Instant::now();
    let net = model.network(seed);
    let built = t.elapsed().as_secs_f64() * 1e3;

    // 1. What the network holds.
    let named = net.nodes.iter().filter(|x| x.named.is_some()).count();
    let (_, output) = base.goods_and_output();
    let year = |node: usize| {
        let x = net.nodes[node];
        52.0 * x.share * model.tables.cells.output[x.cell] / 52.0
    };
    let all_output: f64 = 52.0 * output.iter().sum::<f64>();
    let held: f64 = (0..net.nodes.len()).map(year).sum();
    println!("## Network of seed {seed}");
    println!(
        "{} nodes ({named} named, {} synthetic), {} links, {:.0} kB, built in {built:.1} ms; the nodes hold {:.1} % of the output",
        net.nodes.len(),
        net.nodes.len() - named,
        net.links.len(),
        net.bytes() as f64 / 1e3,
        100.0 * held / all_output
    );
    let out: Vec<usize> = (0..net.nodes.len()).map(|k| net.sales(k).len()).collect();
    let inn: Vec<usize> = (0..net.nodes.len())
        .map(|k| net.purchases(k).len())
        .collect();
    let linked: f64 = net.links.iter().map(|l| l.meur).sum();
    let with = out.iter().filter(|k| **k > 0).count();
    println!(
        "links carry {linked:.0} million EUR a year; suppliers per node: mean {:.1}, most {}; customers per node: mean {:.1}, most {}, {with} nodes with some",
        inn.iter().sum::<usize>() as f64 / inn.len() as f64,
        inn.iter().max().copied().unwrap_or(0),
        out.iter().sum::<usize>() as f64 / out.len() as f64,
        out.iter().max().copied().unwrap_or(0),
    );
    // Slope of the logarithm of the number of customers on that of the size.
    let pairs: Vec<(f64, f64)> = (0..net.nodes.len())
        .filter(|k| out[*k] > 0)
        .map(|k| (year(k).ln(), (out[k] as f64).ln()))
        .collect();
    let mean =
        |f: &dyn Fn(&(f64, f64)) -> f64| pairs.iter().map(f).sum::<f64>() / pairs.len() as f64;
    let (mx, my) = (mean(&|p| p.0), mean(&|p| p.1));
    let slope = mean(&|p| (p.0 - mx) * (p.1 - my)) / mean(&|p| (p.0 - mx).powi(2));
    println!(
        "number of customers on size, slope of the logarithms: {slope:.2} (published 0.31 to 0.36)"
    );
    let mut degrees: Vec<f64> = out.iter().filter(|k| **k > 0).map(|k| *k as f64).collect();
    degrees.sort_by(|a, b| b.total_cmp(a));
    let tail = &degrees[..(degrees.len() / 10).max(2)];
    let least = tail[tail.len() - 1];
    let hill = tail.len() as f64 / tail.iter().map(|k| (k / least).ln()).sum::<f64>().max(1e-9);
    println!(
        "tail exponent of the number of customers (Hill, top tenth): {hill:.2} (published 1.4 to 1.6 for whole economies)"
    );

    // 2. Nothing closed: the larger table is the table.
    let mut order: Vec<usize> = (0..named).collect();
    order.sort_by(|a, b| year(*b).total_cmp(&year(*a)));
    let big = order[0];
    let e = net.expand(base, &[big]);
    let calm = Disturbance::flood(vec![0.0; model.weight.len()]);
    let still = e.base.season(&mut None, &e.disturb(&calm, &[]), rules);
    let worst = still
        .parts
        .iter()
        .flatten()
        .fold(0.0f64, |a, b| a.max(b.abs()));
    println!(
        "## Nothing closed on the table with the largest firm taken out: largest loss of a cell and cause {worst:.2e} million EUR"
    );

    // 3. A firm without customers of its own against its cell.
    let lone: Vec<usize> = (0..net.nodes.len())
        .filter(|k| out[*k] == 0 && net.nodes[*k].share > 0.0 && net.nodes[*k].share < 0.05)
        .take(60)
        .collect();
    let (mut total, ..) = factors(&model, &net, &lone, 1.0);
    if !total.is_empty() {
        println!(
            "## Firms without links and below 5 % of their cell ({}): loss over that of the same closure of the cell: median {:.3}, least {:.3}, most {:.3}",
            total.len(),
            quantile(&mut total, 0.5),
            quantile(&mut total, 0.0),
            quantile(&mut total, 1.0)
        );
    }

    if std::env::var("CHAINS_DEBUG").is_ok() {
        for node in lone.iter().take(12) {
            let x = net.nodes[*node];
            let (firm, _) = chains::failure(&net, base, rules, *node, 1.0, 4);
            let cell = cell_level(&model, x.cell, x.share);
            let causes = |l: &[Loss]| -> Vec<String> {
                (0..8)
                    .map(|k| {
                        format!(
                            "{:.2}",
                            l.iter()
                                .flat_map(|l| l.parts.iter().map(move |p| p[k]))
                                .sum::<f64>()
                        )
                    })
                    .collect()
            };
            println!(
                "{} share {:.4}: network {:?} cell {:?}",
                model.tables.products[x.cell % n],
                x.share,
                causes(&firm),
                causes(&cell)
            );
        }
    }

    // 4. One large firm closed for a season.
    let top: Vec<usize> = order
        .iter()
        .copied()
        .filter(|k| out[*k] > 0)
        .take(40)
        .collect();
    let line = |label: &str, model: &Model, net: &Network, closed: f64| {
        let (mut t, mut i, mut a, mut b) = factors(model, net, &top, closed);
        let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        println!(
            "{label}: total loss over the cell level: mean {:.2}, median {:.2}, {:.2} to {:.2}; indirect loss: mean {:.2}, most {:.2}; share of the five cells hit most in the loss of the others: {:.2} against {:.2}",
            avg(&t),
            quantile(&mut t, 0.5),
            quantile(&mut t, 0.0),
            quantile(&mut t, 1.0),
            avg(&i),
            quantile(&mut i, 1.0),
            avg(&mut a),
            avg(&mut b)
        );
    };
    println!(
        "## The 40 largest named firms with customers, each closed for one season, four seasons counted"
    );
    line("network", &model, &net, 1.0);
    let lost = 1.0 - model.rules.firms.takeover_share.get();
    line(
        "network, closed as a failure of the firm layer",
        &model,
        &net,
        lost,
    );
    for share in [0.25, 0.75, 0.8, 0.85, 0.9, 1.0] {
        let mut r = model.rules.clone();
        r.chains.supplier_share.value = share;
        let other = Model::new(&r, &eco_country(&cfg)?, model.tables.clone())?;
        let net = other.network(seed);
        line(&format!("supplier share {share}"), &other, &net, 1.0);
    }
    // 4b. The customers of the failed firm change suppliers at a speed of their own (`chains.slow_links`).
    println!(
        "## The same with the speed of the links (share of a link moved in a week; none: the speed of the states, {}): mean of the total loss over the cell level, median, least to most",
        model.rules.shocks.supplier_change_per_week.get()
    );
    let speeds = [
        None,
        Some(0.28),
        Some(0.1),
        Some(0.05),
        Some(0.0154),
        Some(0.0122),
        Some(0.0048),
        Some(0.0),
    ];
    for share in [0.25, 0.5, 0.6, 0.65, 0.7, 0.75, 0.8, 0.85, 0.9, 0.95, 1.0] {
        for speed in speeds {
            let mut r = model.rules.clone();
            r.chains.supplier_share.value = share;
            if let Some(c) = speed {
                r.chains.slow_links.value = true;
                r.chains.link_change_per_week.value = c;
            }
            let other = Model::new(&r, &eco_country(&cfg)?, model.tables.clone())?;
            let net = other.network(seed);
            let (mut t, ..) = factors(&other, &net, &top, 1.0);
            println!(
                "supplier share {share}, speed {}: {:.2}, {:.2}, {:.2} to {:.2}",
                speed.map_or("none".into(), |c| format!("{c}")),
                t.iter().sum::<f64>() / t.len() as f64,
                quantile(&mut t, 0.5),
                quantile(&mut t, 0.0),
                quantile(&mut t, 1.0)
            );
        }
    }
    // 4c. Every link with a share of its own (`chains.share_by_link`) and stocks by product (`shocks.stock_by_product`).
    println!(
        "## Shares by link and stocks by product: total loss over the cell level of the 40 largest named firms with customers: mean, median, 10th and 90th percentile, least to most"
    );
    let variant = |by_link: bool, stocks: bool, slow: bool, mean: Option<f64>| {
        let mut r = model.rules.clone();
        r.chains.share_by_link.value = by_link;
        r.shocks.stock_by_product.value = stocks;
        r.chains.slow_links.value = slow;
        if let Some(mean) = mean {
            let sum = r.chains.share_alpha.value + r.chains.share_beta.value;
            r.chains.share_alpha.value = mean * sum;
            r.chains.share_beta.value = (1.0 - mean) * sum;
        }
        r
    };
    let report = |label: &str, r: &economy2::rules::Rules| -> Result<(), Failure> {
        let other = Model::new(r, &eco_country(&cfg)?, model.tables.clone())?;
        let net = other.network(seed);
        let top: Vec<usize> = order
            .iter()
            .copied()
            .filter(|k| !net.sales(*k).is_empty())
            .take(40)
            .collect();
        let (mut t, ..) = factors(&other, &net, &top, 1.0);
        // The losses themselves, million EUR over the four seasons, summed over the firms.
        let (mut on_net, mut on_cells) = (0.0, 0.0);
        for node in &top {
            let x = net.nodes[*node];
            let (firm, _) =
                chains::failure(&net, &other.baseline, &other.rules.shocks, *node, 1.0, 4);
            on_net += summary(&firm, x.cell).0;
            on_cells += summary(&cell_level(&other, x.cell, x.share), x.cell).0;
        }
        let mut shares: Vec<f64> = net.links.iter().map(|l| l.share).collect();
        let weighted = net.links.iter().map(|l| l.share * l.meur).sum::<f64>()
            / net.links.iter().map(|l| l.meur).sum::<f64>();
        println!(
            "{label}: {:.3}, {:.3}, {:.3}, {:.3}, {:.3} to {:.3}; sum of the losses {on_net:.0} over {on_cells:.0} million EUR = {:.3}; {} links, share of a link: mean {:.3}, median {:.3}, by value {:.3}, above 0.7: {:.3}",
            t.iter().sum::<f64>() / t.len() as f64,
            quantile(&mut t, 0.5),
            quantile(&mut t, 0.1),
            quantile(&mut t, 0.9),
            quantile(&mut t, 0.0),
            quantile(&mut t, 1.0),
            on_net / on_cells,
            shares.len(),
            shares.iter().sum::<f64>() / shares.len() as f64,
            quantile(&mut shares, 0.5),
            weighted,
            shares.iter().filter(|x| **x > 0.7).count() as f64 / shares.len() as f64
        );
        Ok(())
    };
    for (by_link, stocks) in [(false, false), (true, false), (false, true), (true, true)] {
        for slow in [false, true] {
            report(
                &format!("links {by_link}, stocks {stocks}, slow {slow}"),
                &variant(by_link, stocks, slow, None),
            )?;
        }
    }
    // 4e. Which inputs stop an industry (`shocks.critical_by_rating`) and the stocks of materials of manufacturing
    // (`shocks.stock_by_materials`), alone and with the stocks by product; shares by link and slow links on.
    println!(
        "## Rated inputs and materials stocks, shares by link and slow links: the same columns; the sum of the losses in million EUR shows what the rules do to every loss"
    );
    for (stocks, materials, rating) in [
        (false, false, None),
        (false, false, Some(1.0)),
        (false, true, None),
        (false, true, Some(1.0)),
        (true, false, None),
        (true, false, Some(1.0)),
        (true, true, None),
        (true, true, Some(1.0)),
        (true, true, Some(0.5)),
    ] {
        let mut r = variant(true, stocks, true, None);
        r.shocks.stock_by_materials.value = materials;
        r.shocks.critical_by_rating.value = rating.is_some();
        r.shocks.critical_rating.value = rating.unwrap_or(1.0);
        report(
            &format!("stocks by product {stocks}, materials {materials}, rating {rating:?}"),
            &r,
        )?;
    }
    // 4f. Where the loss of the cells sits under these rules: by cause and by losing industry, summed over the same firms
    // (closure of the share of the firm in its cell, no network).
    println!(
        "## Loss of the cells by cause and losing industry, million EUR over four seasons and the firms; only stops: every stock of the rule (30 days) but the industries named"
    );
    let n = model.tables.products.len();
    let breakdown = |label: &str, r: &economy2::rules::Rules| -> Result<(), Failure> {
        let other = Model::new(r, &eco_country(&cfg)?, model.tables.clone())?;
        let net = other.network(seed);
        let (mut causes, mut by) = ([0.0; economy2::shock::CAUSES], vec![0.0; n]);
        for node in order.iter().filter(|k| !net.sales(**k).is_empty()).take(40) {
            let x = net.nodes[*node];
            for l in cell_level(&other, x.cell, x.share) {
                for (cell, parts) in l.parts.iter().enumerate() {
                    for (c, v) in parts.iter().enumerate() {
                        causes[c] += v;
                        by[cell % n] += v;
                    }
                }
            }
        }
        let mut top: Vec<usize> = (0..n).collect();
        top.sort_by(|a, b| by[*b].total_cmp(&by[*a]));
        let list: Vec<String> = top
            .iter()
            .take(8)
            .map(|k| format!("{} {:.0}", model.tables.products[*k], by[*k]))
            .collect();
        println!(
            "{label}: total {:.0}; causes {}; industries {}",
            by.iter().sum::<f64>(),
            causes
                .iter()
                .map(|v| format!("{v:.0}"))
                .collect::<Vec<_>>()
                .join(" "),
            list.join(", ")
        );
        Ok(())
    };
    let days = model.rules.shocks.stock_days_by_product.value.clone();
    for (label, stocks, rating, keep) in [
        ("rule", false, None, ""),
        ("stocks by product", true, None, ""),
        ("stocks by product, rated", true, Some(1.0), ""),
        (
            "stocks by product, rated, important too",
            true,
            Some(0.5),
            "",
        ),
        (
            "stocks by product of goods and energy only (B to F)",
            true,
            None,
            "BCDEF",
        ),
        (
            "stocks by product of goods only (B, C, F)",
            true,
            None,
            "BCF",
        ),
        (
            "stocks by product of services only (G to T)",
            true,
            None,
            "GHIJKLMNOPQRST",
        ),
        (
            "stocks by product of services only, rated",
            true,
            Some(1.0),
            "GHIJKLMNOPQRST",
        ),
        ("stocks by product of D and E only", true, None, "DE"),
        (
            "stocks by product of D and E only, rated",
            true,
            Some(1.0),
            "DE",
        ),
    ] {
        let mut r = variant(true, stocks, true, None);
        r.shocks.critical_by_rating.value = rating.is_some();
        r.shocks.critical_rating.value = rating.unwrap_or(1.0);
        if !keep.is_empty() {
            r.shocks.stock_days_by_product.value = days
                .iter()
                .filter(|(k, _)| keep.contains(&k[..1]))
                .map(|(k, v)| (k.clone(), *v))
                .collect();
        }
        breakdown(label, &r)?;
    }
    for stocks in [false, true] {
        for mean in [0.05, 0.1, 0.22, 0.35, 0.5, 0.65, 0.8, 0.9] {
            report(
                &format!("mean share {mean}, stocks {stocks}, slow true"),
                &variant(true, stocks, true, Some(mean)),
            )?;
        }
    }
    println!(
        "Diem et al. (2024, PNAS Nexus 3): the same shock costs 11.9 % of output on the firm network and 9.6 % on the sectors (factor 1.24); single shocks up to 37 % more."
    );
    // 4d. A failure as the campaign follows it: closed in the solver by what no competitor takes over at once, or fully with
    // `chains.capacity_bound`, and open again at the rate of the firm layer. The firm layer counts the share
    // `1 - firms.takeover_share` of the firm itself; the solver counts the rest of what it closes.
    println!(
        "## A failure followed for twelve seasons, the opt-in set (shares by link, slow links). Over the value added of the firm in one season: loss of the country with the firm itself (mean, median, most), of it outside the firm (mean, most); share of the national value added of a year lost in the first year (mean, most); cell hit most in a season, share of its value added (mean, most); seasons with a loss by missing deliveries; firms with any"
    );
    {
        let r = variant(true, false, true, None);
        let other = Model::new(&r, &eco_country(&cfg)?, model.tables.clone())?;
        let net = other.network(seed);
        let (base, rules) = (&other.baseline, &other.rules.shocks);
        let top: Vec<usize> = order
            .iter()
            .copied()
            .filter(|k| !net.sales(*k).is_empty())
            .take(40)
            .collect();
        let calm = Disturbance::flood(vec![0.0; other.weight.len()]);
        let recovery = other.rules.firms.recovery_per_quarter.get();
        let least = other.rules.chains.least_closure.get();
        let first = 1.0 - other.rules.firms.takeover_share.get();
        for lost in [first, 0.5, 0.75, 1.0] {
            let (mut whole, mut others, mut national, mut hit) = (vec![], vec![], vec![], vec![]);
            let (mut seasons, mut firms) = (0, 0);
            for node in &top {
                let x = net.nodes[*node];
                let (once, _) = chains::failure(&net, base, rules, *node, 1.0, 1);
                let own: f64 = once[0].parts.iter().map(|p| p[FIRM]).sum();
                let country = own / (x.share * other.weight[x.cell]);
                let mut chain = ChainState::default();
                chain.step(&[*node], lost, recovery, least);
                let mut state = None;
                let (mut all, mut outside, mut year, mut most, mut any) =
                    (0.0, 0.0, 0.0, 0.0f64, false);
                for k in 0..12 {
                    let l = chain.season_with(
                        &net,
                        base,
                        &mut state,
                        &calm,
                        rules,
                        2,
                        1.0 - first / lost,
                    );
                    chain.step(&[], lost, recovery, least);
                    // The part of the firm layer: the same in every row.
                    let layer = first * (1.0 - recovery).powi(k) * own;
                    let firm: f64 = l.parts.iter().map(|p| p[FIRM]).sum();
                    all += l.total_meur + layer;
                    outside += l.total_meur - firm;
                    if k < 4 {
                        year += l.total_meur + layer;
                    }
                    most = l.cells.iter().fold(most, |m, v| m.max(*v));
                    if l.parts.iter().any(|p| p[INPUT] > 1e-9 * own) {
                        seasons += 1;
                        any = true;
                    }
                }
                firms += usize::from(any);
                whole.push(all / own);
                others.push(outside / own);
                national.push(year / (4.0 * country));
                hit.push(most);
            }
            let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
            println!(
                "closed {lost:.2}: with the firm {:.3}, {:.3}, {:.3}; outside {:.3}, {:.3}; of a year {:.4} %, {:.4} %; cell hit most {:.2} %, {:.2} %; {seasons} of {} seasons; {firms} of {} firms",
                avg(&whole),
                quantile(&mut whole.clone(), 0.5),
                quantile(&mut whole.clone(), 1.0),
                avg(&others),
                quantile(&mut others.clone(), 1.0),
                100.0 * avg(&national),
                100.0 * quantile(&mut national.clone(), 1.0),
                100.0 * avg(&hit),
                100.0 * quantile(&mut hit.clone(), 1.0),
                12 * top.len(),
                top.len()
            );
        }
    }
    println!("## The ten largest");
    for node in top.iter().take(10) {
        let x = net.nodes[*node];
        let (losses, customers) = chains::failure(&net, base, rules, *node, 1.0, 4);
        let a = summary(&losses, x.cell);
        let b = summary(&cell_level(&model, x.cell, x.share), x.cell);
        let firm: f64 = losses
            .iter()
            .flat_map(|l| l.parts.iter().map(|p| p[FIRM]))
            .sum();
        let named: f64 = losses.iter().flat_map(|l| l.firms.values()).sum();
        let input: f64 = losses
            .iter()
            .flat_map(|l| l.parts.iter().map(|p| p[INPUT]))
            .sum();
        let hit = customers.values().fold(0.0f64, |m, v| m.max(*v));
        println!(
            "{:<28} {:<7} share of cell {:.2}: own {firm:7.1}, total {:8.1} (cell level {:8.1}), missing deliveries {input:7.1} of which named to the firm {named:7.1}; {} customers, hit most: {:.0} % of a season",
            model
                .node_name(&net, *node)
                .0
                .chars()
                .take(28)
                .collect::<String>(),
            model.tables.products[x.cell % n],
            x.share,
            a.0,
            b.0,
            customers.len(),
            100.0 * hit
        );
    }

    // 5. What the stock market asks: counterparts of a firm and what the failure of one costs it.
    let big = top
        .iter()
        .copied()
        .find(|k| !net.purchases(*k).is_empty())
        .unwrap_or(big);
    let (name, _) = model.node_name(&net, big);
    println!("## Counterparts of {name}");
    let show = |list: Vec<(usize, f64)>| -> String {
        let mut list = list;
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        list.iter()
            .take(6)
            .map(|(k, x)| format!("{} {x:.0}", model.node_name(&net, *k).0))
            .collect::<Vec<_>>()
            .join("; ")
    };
    println!("sells to: {}", show(net.sales(big)));
    println!("buys from: {}", show(net.purchases(big)));
    if let Some((supplier, _)) = net.purchases(big).iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
        let (_, customers) = chains::failure(&net, base, rules, *supplier, 1.0, 1);
        println!(
            "a season without {}: {name} loses {:.1} % of the output of the season",
            model.node_name(&net, *supplier).0,
            100.0 * customers.get(&big).copied().unwrap_or(0.0)
        );
    }

    // 6. Cost.
    println!("## Cost of a season");
    let time = |f: &mut dyn FnMut()| {
        let t = Instant::now();
        (0..20).for_each(|_| f());
        t.elapsed().as_secs_f64() * 1e3 / 20.0
    };
    let mut flood = vec![0.0; model.weight.len()];
    flood[top[0] % model.weight.len()] = 0.2;
    let d = Disturbance::flood(flood);
    println!(
        "a loss season on the cells: {:.2} ms",
        time(&mut || {
            base.season(&mut None, &d, rules);
        })
    );
    for count in [1, 2, 4] {
        let mut chain = ChainState::default();
        let failed: Vec<usize> = top.iter().take(count).copied().collect();
        chain.step(&failed, 1.0, 0.0, 0.05);
        let states = net.expand(base, &failed).base.goods_and_output().1.len();
        let _ = states;
        println!(
            "a loss season with {count} failed firms followed: {:.2} ms",
            time(&mut || {
                let mut c = chain.clone();
                c.season(&net, base, &mut None, &d, rules, count);
            })
        );
    }
    // With every switch of the chains on.
    let all = Model::new(
        &variant(true, true, true, None),
        &eco_country(&cfg)?,
        model.tables.clone(),
    )?;
    let net = all.network(seed);
    let top: Vec<usize> = order
        .iter()
        .copied()
        .filter(|k| !net.sales(*k).is_empty())
        .take(40)
        .collect();
    println!(
        "all switches on, a loss season on the cells: {:.2} ms",
        time(&mut || {
            all.baseline.season(&mut None, &d, &all.rules.shocks);
        })
    );
    for count in [1, 2] {
        let mut worst = (0.0f64, 0);
        let mut sum = 0.0;
        for first in 0..10 {
            let mut chain = ChainState::default();
            let failed: Vec<usize> = top.iter().skip(first).take(count).copied().collect();
            chain.step(&failed, 1.0, 0.0, 0.05);
            let states = net.expand(&all.baseline, &failed).customers.len();
            let ms = time(&mut || {
                let mut c = chain.clone();
                c.season(&net, &all.baseline, &mut None, &d, &all.rules.shocks, count);
            });
            sum += ms;
            if ms > worst.0 {
                worst = (ms, states);
            }
        }
        println!(
            "all switches on, a loss season with {count} failed firms followed (ten sets of the largest): mean {:.2} ms, most {:.2} ms ({} customers with a link)",
            sum / 10.0,
            worst.0,
            worst.1
        );
    }
    Ok(())
}

fn eco_country(cfg: &Config) -> Result<economy2::rules::CountryRules, Failure> {
    Ok(cfg.economy2.as_ref().ok_or("rules")?.country.clone())
}
