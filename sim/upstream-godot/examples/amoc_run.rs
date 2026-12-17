//! Plays a sandbox with and without a collapse of the Atlantic circulation and prints the climate
//! of both by season: the measurement behind `docs/modules/climate-game.md`, section 3.
//!
//! Usage: `amoc_run PACKAGE ONSET STRENGTH FROM TO [SEEDS] [PATH]`
//! - `ONSET`, `STRENGTH`: first year of the decline and share of the circulation lost (0 to 1);
//! - `FROM`, `TO`: years whose mean is printed. Both runs of a seed have the same weather but for the
//!   collapse, so the differences are paired;
//! - `SEEDS`: comma list (default 1); `PATH`: emissions path (`ssp126`, ...; default the energy model).
//!
//! The player does nothing. Units: degrees C, mm a season over the basin, percent.

use std::collections::BTreeMap;
use std::path::Path;

use upstream_game::modes::{Mode, RunSetup, SandboxLevers};
use upstream_godot::{actions::Campaign, game::Game, load_progress::Progress, package::VARIABLES};
use upstream_sim::amoc::Collapse;

const NAMES: [&str; 12] = [
    "temperature",
    "precipitation",
    "snowfall",
    "snow_share",
    "melt",
    "evapotranspiration",
    "runoff",
    "low_flow_5pc",
    "high_flow_99pc",
    "delivered",
    "capital_short",
    "reserve_mio_m3",
];
const COUNT: usize = NAMES.len();

/// Area mean of the daily mean temperature over the season just played.
fn temperature(g: &Game, first: usize, days: usize) -> f64 {
    let p = g.package();
    let (units, mut sum, mut weight) = (p.units(), 0.0, 0.0);
    for d in first..first + days {
        for u in 0..units {
            let v = &p.forcing[(d * units + u) * VARIABLES..];
            let a = p.reaches[u].area_km2;
            sum += a * 0.5 * f64::from(v[1] + v[2]);
            weight += a;
        }
    }
    sum / weight
}

type Seasons = BTreeMap<String, ([f64; COUNT], f64)>;

fn play(
    dir: &Path,
    levers: &SandboxLevers,
    seed: u64,
    years: std::ops::RangeInclusive<i32>,
) -> Result<Seasons, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let setup = RunSetup {
        mode: Mode::Sandbox,
        levers: levers.clone(),
        ..RunSetup::default()
    };
    let (mut c, mut g) = Campaign::load_run(
        dir,
        &root.join("regions"),
        "austria",
        seed,
        &setup,
        &Progress::none(),
    )?;
    let mut out = Seasons::new();
    while g
        .current_date()
        .is_some_and(|d| d.season_year() <= *years.end())
    {
        let first = g.cursor();
        c.advance(&mut g)?;
        let o = c.last().ok_or("no outcome")?;
        if !years.contains(&o.year) {
            continue;
        }
        let r = &o.report;
        let mut flow = r.daily_discharge_m3s.clone();
        flow.sort_by(f64::total_cmp);
        let at = |q: f64| flow[(q * (flow.len() - 1) as f64).round() as usize];
        let s = c.run().state.samples.last().ok_or("no sample")?;
        let values = [
            temperature(&g, first, r.days),
            r.precipitation_mm,
            r.snowfall_mm,
            0.0,
            r.melt_mm,
            r.evapotranspiration_mm,
            r.discharge_mm + r.other_outlets_mm,
            at(0.05),
            at(0.99),
            100.0 * s.delivered_share,
            100.0 * s.capital_shortage,
            s.capital_reserve_m3 / 1.0e6,
        ];
        for key in [o.season.code(), "year"] {
            let (sum, n) = out.entry(key.to_string()).or_insert(([0.0; COUNT], 0.0));
            for (a, b) in sum.iter_mut().zip(values) {
                *a += b;
            }
            *n += 1.0;
        }
    }
    Ok(out)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        return Err("amoc_run PACKAGE ONSET STRENGTH FROM TO [SEEDS] [PATH]".into());
    }
    let number = |k: usize| {
        args[k]
            .parse::<f64>()
            .map_err(|e| format!("argument {k}: {e}"))
    };
    let base = SandboxLevers {
        free_money: true,
        emissions_path: args.get(7).cloned().unwrap_or_default(),
        ..SandboxLevers::default()
    };
    let collapse = SandboxLevers {
        amoc: Some(Collapse {
            onset_year: number(2)? as i32,
            strength: number(3)?,
        }),
        ..base.clone()
    };
    let years = number(4)? as i32..=number(5)? as i32;
    let seeds = args.get(6).map_or("1", String::as_str);
    let mut sums = [Seasons::new(), Seasons::new()];
    for seed in seeds.split(',').filter_map(|s| s.parse::<u64>().ok()) {
        for (sum, levers) in sums.iter_mut().zip([&base, &collapse]) {
            for (key, (values, n)) in play(Path::new(&args[1]), levers, seed, years.clone())? {
                let e = sum.entry(key).or_insert(([0.0; COUNT], 0.0));
                for (a, b) in e.0.iter_mut().zip(values) {
                    *a += b;
                }
                e.1 += n;
            }
        }
    }
    let mean = |s: &Seasons, key: &str| {
        let (values, n) = s[key];
        let mut m = values.map(|v| v / n);
        m[3] = 100.0 * m[2] / m[1].max(1e-9);
        m
    };
    println!("season,quantity,without,with,difference,percent");
    for key in ["DJF", "MAM", "JJA", "SON", "year"] {
        let (a, b) = (mean(&sums[0], key), mean(&sums[1], key));
        for (k, name) in NAMES.iter().enumerate() {
            println!(
                "{key},{name},{:.2},{:.2},{:+.2},{:+.1}",
                a[k],
                b[k],
                b[k] - a[k],
                100.0 * (b[k] / a[k] - 1.0)
            );
        }
    }
    Ok(())
}
