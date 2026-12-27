//! Hours of the electricity balance of a campaign without decisions, for the test of the regional grid
//! (`docs/modules/power.md`, section 6.3, rule g). Nothing of it is part of the game.
//!
//! Usage: `UPSTREAM_DEV_KEEP_OFFICE=1 power_hours PACKAGE REGIONS REGION FIRST LAST > HOURS.csv`; the regions directory
//! must enable the hourly balance. Hours in the standard time of the region.

use std::io::Write;
use std::path::Path;

use upstream_game::energy::balance_hours;
use upstream_game::modes::RunSetup;
use upstream_godot::{actions::Campaign, load_progress::Progress};
use upstream_sim::weather::calendar::civil_from_days;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    assert_eq!(args.len(), 5, "PACKAGE REGIONS REGION FIRST LAST");
    let (first, last): (i32, i32) = (
        args[3].parse().expect("a year"),
        args[4].parse().expect("a year"),
    );
    let setup = RunSetup {
        start_year: Some(first),
        end_year: last + 1,
        ..RunSetup::default()
    };
    let (mut c, mut g) = Campaign::load_run(
        Path::new(&args[0]),
        Path::new(&args[1]),
        &args[2],
        1,
        &setup,
        &Progress::none(),
    )
    .expect("the package loads");
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    writeln!(
        out,
        "date,hour,load,wind,pv,ror,must_run,thermal,storage,pumped_out,pumped_in,import,export"
    )
    .expect("stdout");
    loop {
        let o = c.advance(&mut g).expect("the season plays");
        if o.year > last {
            return;
        }
        let energy = o.summary.energy.clone();
        let run = balance_hours(c.config(), c.state(), &energy)
            .expect("a balance")
            .expect("the hourly balance");
        let h = run.result.hours.as_ref().expect("the hours");
        let i = &run.input;
        let day = energy.hours.as_ref().expect("hours").first_day;
        for t in 0..i.load_mw.len() {
            let (y, m, d) = civil_from_days(day + (t / 24) as i64);
            write!(out, "{y}-{m:02}-{d:02},{}", t % 24).expect("stdout");
            for v in [
                i.load_mw[t],
                i.wind_mw[t],
                i.pv_mw[t],
                i.run_of_river_mw[t],
                i.must_run_mw[t],
                h.thermal_mw[t],
                h.storage_mw[t],
                h.pumped_out_mw[t],
                h.pumped_in_mw[t],
                h.import_mw[t],
                h.export_mw[t],
            ] {
                write!(out, ",{v:.1}").expect("stdout");
            }
            writeln!(out).expect("stdout");
        }
    }
}
