//! Plays a package without player action and prints the large outages of every season, their pages, what
//! the economic model makes of them when it runs, and the time the seasons take.
//!
//! Usage: `UPSTREAM_DEV_KEEP_OFFICE=1 outage_seasons PACKAGE REGIONS REGION FROM TO [pages]`
//! The regions directory must enable the outages and the hourly balance; without them the output shows the
//! times only.

use std::path::Path;

use upstream_game::economy2::shock;
use upstream_game::modes::RunSetup;
use upstream_game::turn::TurnResult;
use upstream_godot::explain::{Ctx, causes::cause};
use upstream_godot::{actions::Campaign, load_progress::Progress};

/// Direct and total loss of the season in the economic model, million EUR, and the share whose cause is closed by missing electricity.
fn losses(t: &TurnResult) -> String {
    let Some(l) = t.economy2.as_ref().and_then(|r| r.losses.as_ref()) else {
        return ",,".into();
    };
    let sum = |k: usize| l.rest[k] + l.cells.iter().map(|c| c.1[k]).sum::<f64>();
    let all: f64 = (0..shock::CAUSES).map(sum).sum();
    format!(
        "{:.2},{:.2},{:.2}",
        l.direct_meur,
        l.total_meur,
        sum(shock::ELECTRICITY) / all
    )
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, package, regions, region, from, to, rest @ ..] = args.as_slice() else {
        panic!("usage: outage_seasons PACKAGE REGIONS REGION FROM TO [pages]");
    };
    let year = |s: &String| s.parse::<i32>().expect("a year");
    let setup = RunSetup {
        start_year: Some(year(from)),
        end_year: year(to) + 1,
        ..RunSetup::default()
    };
    let (mut c, mut g) = Campaign::load_run(
        Path::new(package),
        Path::new(regions),
        region,
        1,
        &setup,
        &Progress::none(),
    )
    .expect("the package loads");
    println!(
        "year,season,seconds,events,missing_mwh,cost_meur,household_delivered,gdp_direct_meur,gdp_loss_meur,from_electricity,largest"
    );
    loop {
        let t = std::time::Instant::now();
        let o = c.advance(&mut g).expect("the season plays");
        let seconds = t.elapsed().as_secs_f64();
        if o.year > year(to) {
            break;
        }
        let e = &o.turn.outages;
        let largest = e
            .iter()
            .max_by(|a, b| a.unserved_mwh.total_cmp(&b.unserved_mwh));
        println!(
            "{},{},{seconds:.3},{},{:.0},{:.1},{:.6},{},{}",
            o.year,
            o.season.code(),
            e.len(),
            e.iter().map(|x| x.unserved_mwh).sum::<f64>(),
            e.iter().map(|x| x.cost_meur).sum::<f64>(),
            o.summary.delivered_m3[0] / o.summary.requested_m3[0],
            losses(&o.turn),
            largest.map_or(String::new(), |x| format!("{:?}", x.trigger)),
        );
        for m in o.messages.iter().filter(|m| m.kind == "blackout") {
            println!("  {}", m.text);
        }
        if rest.is_empty() || e.is_empty() {
            continue;
        }
        let ctx = Ctx::new(&c, &g).expect("a season was played");
        let mut open = vec!["outage".to_string()];
        while let Some(id) = open.pop() {
            let p = cause(&ctx, &id).expect("every link leads to a page");
            println!("  [{id}] {} | {}", p.title, p.text);
            for f in &p.figures {
                println!("    {}: {}", f.label, f.value);
            }
            for l in &p.links {
                let share = l
                    .share
                    .map_or(String::new(), |s| format!(" {:.0} %", 100.0 * s));
                println!("    - {} {}{share}", l.text, l.value);
            }
            if !p.rest.is_empty() {
                println!("    {}", p.rest);
            }
            // The largest event of the season, with everything behind it.
            let links = p.links.iter().filter(|l| !l.id.is_empty());
            if id == "outage" {
                open.extend(links.take(1).map(|l| l.id.clone()));
            } else {
                open.extend(links.map(|l| l.id.clone()));
            }
        }
    }
}
