//! Where the irrigation water of a campaign comes from and where a shortage of it arises (`docs/modules/water-use.md`,
//! "Irrigation in the record and in the game").
//!
//! Usage: irrigation_trace PACKAGE REGIONS.csv SEASONS [START]
//!
//! Plays a passive campaign and prints one CSV line per season and region (`unit,region` of REGIONS.csv): the irrigation asked
//! for, summed over the days as the supply report counts it, the volume the fields newly need, the volume delivered, the water
//! withdrawn from wells, rivers and springs, the shortage by its cause and the mean head of the aquifer, m3 and m.
//! A field that gets a part of its refill asks for the rest again on the next day; `need` counts each volume once: the request of a day
//! less what was left open the day before.
use std::collections::BTreeMap;
use std::path::Path;
use upstream_game::modes::RunSetup;
use upstream_godot::{actions::Campaign, load_progress::Progress};
use upstream_sim::water_use::allocate::{Sector, ShortageReason, SourceKind};

#[derive(Default, Clone)]
struct Sum {
    requested: f64,
    need: f64,
    delivered: f64,
    wells: f64,
    river: f64,
    other: f64,
    capacity: f64,
    dry: f64,
    ranked: f64,
    rest: f64,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seasons: usize = args[3].parse().unwrap();
    let start: i32 = args.get(4).map_or(2002, |s| s.parse().unwrap());
    let region_of: Vec<String> = std::fs::read_to_string(&args[2])
        .unwrap()
        .lines()
        .skip(1)
        .map(|l| l.split(',').nth(1).unwrap().to_string())
        .collect();
    let setup = RunSetup {
        start_year: Some(start),
        end_year: 2100,
        seed: 1,
        ..RunSetup::default()
    };
    let regions = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let (mut c, mut g) = Campaign::load_run(
        Path::new(&args[1]),
        &regions,
        "austria",
        1,
        &setup,
        &Progress::none(),
    )
    .unwrap();
    println!(
        "year,season,region,irrigated_ha,requested,need,delivered,wells,river,other,short_capacity,short_dry,short_ranked,short_rest,head_m"
    );
    // Demand of the day before that stayed open, by unit.
    let mut open = vec![0.0f64; region_of.len()];
    for _ in 0..seasons {
        c.advance(&mut g).unwrap();
        let last = c.last().unwrap();
        let mut sums: BTreeMap<&str, Sum> = BTreeMap::new();
        for a in &last.report.allocations {
            for k in a.claims.iter().filter(|k| k.sector == Sector::Agriculture) {
                let s = sums.entry(&region_of[k.node]).or_default();
                s.requested += k.requested_m3d;
                s.need += (k.requested_m3d - open[k.node]).max(0.0);
                open[k.node] = k.requested_m3d - k.delivered_m3d;
                s.delivered += k.delivered_m3d;
                for (src, m3) in &k.withdrawals {
                    match a.source_kind[*src] {
                        SourceKind::Aquifer { .. } => s.wells += m3,
                        SourceKind::River { .. } => s.river += m3,
                        _ => s.other += m3,
                    }
                }
                let part = k.shortage_m3d / k.reasons.len().max(1) as f64;
                for r in &k.reasons {
                    match r {
                        ShortageReason::SourceCapacity { .. } => s.capacity += part,
                        ShortageReason::SourceDry { .. } => s.dry += part,
                        ShortageReason::OutrankedAtSource { .. } => s.ranked += part,
                        _ => s.rest += part,
                    }
                }
            }
        }
        let ha = g.landscape.as_ref().unwrap().irrigated_ha_by_unit();
        let head = g.basin().aquifer.as_ref().map(|a| a.head.clone());
        for (r, s) in &sums {
            let of = |v: &[f64]| -> (f64, f64) {
                let x: Vec<f64> = (0..v.len())
                    .filter(|u| region_of[*u] == **r)
                    .map(|u| v[u])
                    .collect();
                (x.iter().sum(), x.len() as f64)
            };
            let h = head.as_ref().map_or(0.0, |h| {
                let (s, n) = of(h);
                s / n
            });
            println!(
                "{},{:?},{r},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{h:.3}",
                last.year,
                last.season,
                of(&ha).0,
                s.requested,
                s.need,
                s.delivered,
                s.wells,
                s.river,
                s.other,
                s.capacity,
                s.dry,
                s.ranked,
                s.rest
            );
        }
    }
}
