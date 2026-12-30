//! Where the irrigation water of a campaign comes from and where a shortage of it arises
//! (`docs/research/irrigation-record.md`).
//!
//! Usage: irrigation_trace PACKAGE REGIONS.csv SEASONS [START]
//!
//! Plays a passive campaign and prints one CSV line per season and region (`unit,region` of REGIONS.csv): the irrigation asked
//! for, summed over the days as the supply report counts it, the volume delivered, the water
//! withdrawn from wells, rivers and springs, the shortage by its cause and the mean head of the aquifer, m3 and m.
//! `LAWS=id=level,...` plans these laws at the start with full enforcement and unlimited political capital.
//! `ZONES=FILE` writes the sub-regions of the rule by groundwater level that are closed at the end of every season.
//! `FLOWS=FILE` writes the mean outflow and the lowest 7-day mean of every unit and season, m3/s.
use std::collections::BTreeMap;
use std::path::Path;
use upstream_game::modes::RunSetup;
use upstream_godot::{actions::Campaign, load_progress::Progress};
use upstream_sim::water_use::allocate::{Sector, ShortageReason, SourceKind};

#[derive(Default, Clone)]
struct Sum {
    requested: f64,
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
        "year,season,region,irrigated_ha,requested,delivered,wells,river,other,short_capacity,short_dry,short_ranked,short_rest,head_m,restricted_ha,people,people_short,hh_requested,hh_delivered,watered_ha,public_m3,public_river_m3"
    );
    let mut zones = String::from("year,season,zone,unit,share\n");
    let mut flows = String::from("year,season,unit,mean_m3s,low7_m3s\n");
    let mut small = String::from("year,season,unit,people_own,low_mm,short\n");
    let laws: Vec<(String, f64)> = std::env::var("LAWS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|l| l.split_once('='))
        .map(|(id, v)| (id.to_string(), v.parse().unwrap()))
        .collect();
    for s in 0..seasons {
        // Again every year: a government may change a law.
        if s % 4 == 0 {
            for (id, level) in &laws {
                c.force_law(id, *level);
            }
        }
        c.advance(&mut g).unwrap();
        let last = c.last().unwrap();
        if let Some(t) = g.basin().water.as_ref().and_then(|w| w.small.as_ref()) {
            let rows = c.demand_now(&g);
            for (u, (s, r)) in t.units.iter().zip(&rows).enumerate() {
                if let Some(s) = s {
                    small.push_str(&format!(
                        "{},{:?},{u},{:.0},{:.5},{:.4}\n",
                        last.year,
                        last.season,
                        r.population - r.connected_population,
                        s.low_mm,
                        s.short
                    ));
                }
            }
        }
        let daily = &last.report.daily_unit_outflow_m3s;
        for u in 0..region_of.len() {
            let q: Vec<f64> = daily.iter().map(|d| d[u]).collect();
            let low = q
                .windows(7)
                .map(|w| w.iter().sum::<f64>() / 7.0)
                .fold(f64::INFINITY, f64::min);
            flows.push_str(&format!(
                "{},{:?},{u},{:.4},{low:.4}\n",
                last.year,
                last.season,
                q.iter().sum::<f64>() / q.len() as f64
            ));
        }
        let mut sums: BTreeMap<&str, Sum> = BTreeMap::new();
        for a in &last.report.allocations {
            for k in a.claims.iter().filter(|k| k.sector == Sector::Agriculture) {
                let s = sums.entry(&region_of[k.node]).or_default();
                s.requested += k.requested_m3d;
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
        let scape = g.landscape.as_ref().unwrap();
        let ha = scape.irrigated_ha_by_unit();
        let share = scape.closed_share_by_unit();
        let closed: Vec<f64> = ha.iter().zip(&share).map(|(a, s)| a * s).collect();
        let watered = scape.watered_ha_by_unit();
        for z in scape.level_zones().iter().filter(|z| z.since.is_some()) {
            zones.push_str(&format!(
                "{},{:?},{},{},{:.4}\n",
                last.year, last.season, z.name, z.unit, z.share
            ));
        }
        // Water of the public supply, all of it and the part from rivers.
        let mut public = vec![0.0; ha.len()];
        let mut from_river = vec![0.0; ha.len()];
        for a in &last.report.allocations {
            // The claims of a node come in the order of its demands: public households first, public trade third.
            for k in a.claims.iter().enumerate().filter(|(i, k)| {
                let first = a.claims.partition_point(|c| c.node < k.node);
                [0, 2].contains(&(i - first))
            }) {
                let k = k.1;
                for (src, m3) in &k.withdrawals {
                    public[k.node] += m3;
                    if matches!(a.source_kind[*src], SourceKind::River { .. }) {
                        from_river[k.node] += m3;
                    }
                }
            }
        }
        // Households: people of the units, and of those whose households lack more than 1 % of the season's water.
        let mut home = vec![(0.0, 0.0); ha.len()];
        for a in &last.report.allocations {
            for k in a.claims.iter().filter(|k| k.sector == Sector::Household) {
                home[k.node].0 += k.requested_m3d;
                home[k.node].1 += k.delivered_m3d;
            }
        }
        let people: Vec<f64> = c.demand_now(&g).iter().map(|r| r.population).collect();
        let lacking: Vec<f64> = (people.iter().zip(&home))
            .map(|(p, (r, d))| if *d < 0.99 * r { *p } else { 0.0 })
            .collect();
        let asked: Vec<f64> = home.iter().map(|h| h.0).collect();
        let given: Vec<f64> = home.iter().map(|h| h.1).collect();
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
                "{},{:?},{r},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{h:.3},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0}",
                last.year,
                last.season,
                of(&ha).0,
                s.requested,
                s.delivered,
                s.wells,
                s.river,
                s.other,
                s.capacity,
                s.dry,
                s.ranked,
                s.rest,
                of(&closed).0,
                of(&people).0,
                of(&lacking).0,
                of(&asked).0,
                of(&given).0,
                of(&watered).0,
                of(&public).0,
                of(&from_river).0
            );
        }
    }
    if let Ok(path) = std::env::var("ZONES") {
        std::fs::write(path, zones).unwrap();
    }
    if let Ok(path) = std::env::var("SMALL") {
        std::fs::write(path, small).unwrap();
    }
    if let Ok(path) = std::env::var("FLOWS") {
        std::fs::write(path, flows).unwrap();
    }
}
