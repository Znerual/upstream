//! Plays a passive campaign and prints the passenger travel of every year (`docs/research/mobility-model.md`).
//!
//! Usage: passenger_run PACKAGE REGIONS START_YEAR SEASONS SEED
//!
//! REGIONS is a copy of `regions/` with `common/economy2:couplings.passengers=true` (`scripts/region_switches.py`), PACKAGE one with the
//! folder `transport/passengers/`. The laws of elections are kept out with `UPSTREAM_DEV_KEEP_OFFICE=1`.

use std::path::Path;

use upstream_game::economy2::transport::closures::Cause;
use upstream_game::modes::RunSetup;
use upstream_godot::actions::Campaign;
use upstream_godot::load_progress::Progress;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, package, regions, start, seasons, seed] = &args[..] else {
        panic!("usage: passenger_run PACKAGE REGIONS START_YEAR SEASONS SEED");
    };
    let setup = RunSetup {
        start_year: Some(start.parse().expect("START_YEAR")),
        ..RunSetup::default()
    };
    let (mut c, mut g) = Campaign::load_run(
        Path::new(package),
        Path::new(regions),
        "austria",
        seed.parse().expect("SEED"),
        &setup,
        &Progress::none(),
    )
    .expect("load");
    println!(
        "year sim people_M gdp_factor car rail other cars_bn congestion_Mh closure_Mh slow_Mh fault_Mh lost_k switched_k cost_MEUR \
         repair_flood repair_debris repair_faults breaks buckles flood_days debris_days fullest_road fullest_rail no_path productivity"
    );
    let mut sum = [0.0; 19];
    let (mut n, mut simulated, mut last) = (0, false, String::new());
    for _ in 0..seasons.parse::<usize>().expect("SEASONS") {
        let Some(date) = g.current_date() else { break };
        c.advance(&mut g).expect("season");
        let year = date.season_year();
        let turn = &c.last().expect("a season").turn;
        let e = turn.economy2.as_ref().expect("the economic model");
        let r = e.passengers.as_ref().expect("the passenger travel");
        let days = |cause| {
            let closed = e.transport.iter().flat_map(|t| &t.closed);
            let of = closed.filter(|c| c.cause == cause);
            of.map(|c| c.days_now).sum::<f64>()
        };
        let m = &r.money;
        let values = [
            r.km[0],
            r.km[1],
            r.km[2],
            r.vehicle_km,
            r.congestion_hours,
            r.closure_hours,
            r.slow_hours,
            r.fault_hours,
            r.lost,
            r.switched,
            r.cost_meur,
            m.repair_flood,
            m.repair_debris,
            m.repair_faults,
            f64::from(r.faults[0]),
            f64::from(r.faults[1]),
            days(Cause::Flood),
            days(Cause::DebrisFlow),
            r.freight_without_path / 4.0,
        ];
        sum.iter_mut().zip(values).for_each(|(s, v)| *s += v);
        n += 1;
        simulated |= e.active;
        if n % 4 == 0 {
            let [road, rail] = &r.fullest;
            let list: Vec<String> = sum[..18].iter().map(|x| format!("{x:.2}")).collect();
            println!(
                "{year} {} {:.3} {:.3} {} {}:{:.2} {}:{:.2} {:.1} {:.6}",
                u8::from(e.active),
                c.state().population / 1e6,
                e.gdp_factor,
                list.join(" "),
                road.0,
                road.1,
                rail.0,
                rail.1,
                sum[18],
                r.productivity
            );
            sum = [0.0; 19];
        }
        last = format!("{:?}\n{:?}", r.reach, r.trouble);
    }
    println!("reached the simulated years: {simulated}\n{last}");
}
