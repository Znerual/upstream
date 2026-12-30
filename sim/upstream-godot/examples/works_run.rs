//! Plays a package without player action and writes the own water of industry and power stations, with the flows and the
//! groundwater of their units: the measurement behind `docs/modules/water-use.md`, "Works".
//!
//! Usage: `[LAWS=id=level,...] works_run PACKAGE REGION START SEASONS OUT`
//! - `OUT-seasons.csv`: water asked and delivered by the works, their river and well water, the water of the towns, the link's
//!   shadow factors, the time of the season;
//! - `OUT-units.csv`: for every unit and season the works' water, the mean and the lowest 7-day flow (m3/s), the head (m)
//!   and the highest river temperature (degrees C).
//!
//! Without works in the package (`[works] enabled = false`) the works' columns are 0 and the other ones serve as the comparison.

use std::fmt::Write as _;
use std::path::Path;

use upstream_game::modes::RunSetup;
use upstream_godot::{actions::Campaign, load_progress::Progress, works_water::index};
use upstream_sim::water_use::allocate::Sector;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, package, region, start, seasons, out] = args.as_slice() else {
        panic!("usage: works_run PACKAGE REGION START SEASONS OUT");
    };
    let start: i32 = start.parse().expect("a year");
    let seasons: usize = seasons.parse().expect("a number of seasons");
    let regions = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let setup = RunSetup {
        start_year: Some(start),
        end_year: start + seasons as i32 / 4 + 2,
        ..RunSetup::default()
    };
    let (mut c, mut g) = Campaign::load_run(
        Path::new(package),
        &regions,
        region,
        1,
        &setup,
        &Progress::none(),
    )
    .expect("the package loads");
    let laws: Vec<(String, f64)> = std::env::var("LAWS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|l| l.split_once('='))
        .map(|(id, v)| (id.to_string(), v.parse().expect("a level")))
        .collect();
    let mut national = String::from(
        "year,season,industry_asked_mm3,industry_mm3,energy_asked_mm3,energy_mm3,river_mm3,wells_mm3,town_asked_mm3,town_mm3,farm_asked_mm3,farm_mm3,link_industry,link_energy,gdp_meur,ms\n",
    );
    let mut units = String::from(
        "year,season,unit,asked_m3,got_m3,wells_m3,mean_m3s,low_m3s,head_m,river_max_c\n",
    );
    for s in 0..seasons {
        if s % 4 == 0 {
            for (id, level) in &laws {
                c.force_law(id, *level);
            }
        }
        let clock = std::time::Instant::now();
        c.advance(&mut g).expect("the season plays");
        let ms = clock.elapsed().as_millis();
        let o = c.last().expect("a season");
        let (mut asked, mut got, mut river, mut wells) = ([0.0; 2], [0.0; 2], 0.0, 0.0);
        let days = o.report.daily_unit_outflow_m3s.len();
        let n = o.report.daily_unit_outflow_m3s[0].len();
        let mut by = vec![(0.0, 0.0, 0.0); n];
        for w in &o.works {
            asked[index(w.sector)] += w.requested_m3;
            got[index(w.sector)] += w.delivered_m3;
            river += w.river_m3;
            wells += w.wells_m3;
            by[w.unit].0 += w.requested_m3;
            by[w.unit].1 += w.delivered_m3;
            by[w.unit].2 += w.wells_m3;
        }
        let sum = |k: &[Sector], v: &[f64; 5]| k.iter().map(|s| v[*s as usize]).sum::<f64>();
        let (towns, farms) = (
            [Sector::Household, Sector::Industry],
            [Sector::Agriculture, Sector::Livestock],
        );
        let (r, d) = (&o.summary.requested_m3, &o.summary.delivered_m3);
        let link = (c.state().economy2.as_ref()).map_or([1.0; 2], |e| e.works_shadow);
        let _ = writeln!(
            national,
            "{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.4},{:.4},{:.1},{ms}",
            o.year,
            o.season.code(),
            asked[0] / 1e6,
            got[0] / 1e6,
            asked[1] / 1e6,
            got[1] / 1e6,
            river / 1e6,
            wells / 1e6,
            sum(&towns, r) / 1e6,
            sum(&towns, d) / 1e6,
            sum(&farms, r) / 1e6,
            sum(&farms, d) / 1e6,
            link[0],
            link[1],
            o.turn.economy.gdp_meur_year,
        );
        let heads = g.basin().aquifer.as_ref().map(|a| a.head.as_slice());
        for (u, w) in by.iter().enumerate() {
            let q: Vec<f64> = (0..days)
                .map(|t| o.report.daily_unit_outflow_m3s[t][u])
                .collect();
            let low = q
                .windows(7)
                .map(|w| w.iter().sum::<f64>() / 7.0)
                .fold(f64::INFINITY, f64::min);
            let _ = writeln!(
                units,
                "{},{},{u},{:.0},{:.0},{:.0},{:.4},{low:.4},{:.3},{:.2}",
                o.year,
                o.season.code(),
                w.0,
                w.1,
                w.2,
                q.iter().sum::<f64>() / days as f64,
                heads.and_then(|h| h.get(u)).copied().unwrap_or(f64::NAN),
                o.report.unit_temp_max_c.get(u).copied().unwrap_or(f64::NAN),
            );
        }
    }
    std::fs::write(format!("{out}-seasons.csv"), national).expect("written");
    std::fs::write(format!("{out}-units.csv"), units).expect("written");
}
