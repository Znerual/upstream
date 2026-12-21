//! Plays a campaign twice, without and with a zoning law, and prints what the law changes once a
//! year: the people in the flood zones of 30, 100 and 300 years, the expected annual flood damage
//! (flood maps and power law), the nitrogen leaching and the nitrate at the taps, and the
//! approval of the camps the law touches, the built-up area and the land take. The scripted check
//! of `docs/modules/zoning.md`.
//!
//! Usage: `zoning_run PACKAGE LAW LEVEL FROM_YEAR TO_YEAR [SEED]`
//!
//! The law is ordered in the first season of `FROM_YEAR` and again every season until it is in
//! force (political capital, motions). Both runs keep office (`UPSTREAM_DEV_KEEP_OFFICE` is set),
//! so that an election does not end them. `UPSTREAM_RUNS_REGIONS=DIR` reads the region tables
//! from `DIR`. With `LAW` = `none` both runs are the same: the check that nothing moves.
//! `UPSTREAM_RUNS_ENFORCEMENT=E` orders the enforcement `E` (0 to 1) of the law every season once
//! it is in force (default: none ordered, the passive floor).

use std::path::{Path, PathBuf};

use upstream_game::mandatory;
use upstream_godot::actions::Campaign;
use upstream_godot::game::Game;

/// Return periods of the expected annual damage, years (the integral over the exceedance
/// probability runs from the first to the last).
const PERIODS: [f64; 8] = [10.0, 20.0, 30.0, 50.0, 100.0, 200.0, 300.0, 1000.0];

/// One run: the campaign, its game and the flooded people and damage of its seasons.
struct Run {
    c: Campaign,
    g: Game,
    flooded_people: f64,
    damage_meur: f64,
}

/// Expected annual damage of the player's units, million EUR a year, from the flood statistics
/// of every unit: (flood maps where they cover a unit, power law).
fn expected_damage(c: &Campaign, g: &Game) -> (f64, f64) {
    let rows = c.demand_now(g);
    let k = c.scale(&rows);
    let year = g.current_date().map_or(2000, |d| d.year);
    let cfg = c.config();
    let gdp = cfg
        .gdp
        .as_ref()
        .map_or(cfg.country.country.gdp_meur_year, |s| s.year_value(year));
    let damage = |years: f64| -> (f64, f64) {
        let peaks: Vec<f64> = (0..c.units())
            .map(|u| c.flood_statistics(u).map_or(0.0, |f| f.quantile(years)))
            .collect();
        let sites = c.flood_sites(&rows, &peaks, k, year);
        let law = c.power_law_sites(&sites, &rows);
        let sum = |s: &[upstream_game::summary::FloodSite]| -> f64 {
            s.iter()
                .map(|x| mandatory::flood_damage(cfg, x, gdp).damage_meur)
                .sum()
        };
        (sum(&sites), sum(&law))
    };
    let mut out = (0.0, 0.0);
    for w in PERIODS.windows(2) {
        let (a, b) = (damage(w[0]), damage(w[1]));
        let dp = 1.0 / w[0] - 1.0 / w[1];
        out.0 += 0.5 * (a.0 + b.0) * dp;
        out.1 += 0.5 * (a.1 + b.1) * dp;
    }
    out
}

/// People of the player's units in the flood zone of `years` (country scale).
fn zone_people(c: &Campaign, g: &Game, years: f64) -> f64 {
    let rows = c.demand_now(g);
    let k = c.scale(&rows);
    (0..c.units())
        .filter(|u| c.ownership().is_own(*u))
        .map(|u| rows[u].population * c.flood_zone_share(u, years) * k)
        .sum()
}

/// Nitrogen leaching of all units, t N a year, and the nitrate at the taps of the public supply
/// (people-weighted mean of the season, mg/L).
fn nitrate(c: &Campaign, g: &Game) -> (f64, f64) {
    let leach = g
        .basin()
        .quality
        .as_ref()
        .and_then(|q| q.groundwater.as_ref())
        .map_or(0.0, |gw| {
            gw.leaching_n_g_day.iter().sum::<f64>() * 365.25 / 1.0e6
        });
    let rows = c.demand_now(g);
    let (mut sum, mut w) = (0.0, 0.0);
    if let Some(ls) = g.landscape.as_ref() {
        for (u, s) in ls.last_nodes.iter().enumerate() {
            let people = rows.get(u).map_or(0.0, |r| r.connected_population);
            if s.days > 0 && people > 0.0 {
                sum += s.nitrate_mean * people;
                w += people;
            }
        }
    }
    (leach, if w > 0.0 { sum / w } else { f64::NAN })
}

/// Built-up area of the player's units, km2 (land cover of the running year).
fn built_km2(c: &Campaign, g: &Game) -> f64 {
    let (Some(lc), Some(ls)) = (g.basin().landcover.as_ref(), g.landscape.as_ref()) else {
        return f64::NAN;
    };
    let Some(b) = ls.class_names.iter().position(|n| n == "built") else {
        return f64::NAN;
    };
    (0..c.units())
        .filter(|u| c.ownership().is_own(*u))
        .map(|u| lc.shares(u)[b] * lc.unit_area_km2(u))
        .sum()
}

fn approval(c: &Campaign, id: &str) -> f64 {
    c.state()
        .groups
        .iter()
        .find(|g| g.id == id)
        .map_or(f64::NAN, |g| g.approval)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("usage: zoning_run PACKAGE LAW LEVEL FROM_YEAR TO_YEAR [SEED]");
        std::process::exit(2);
    }
    let dir = Path::new(&args[1]);
    let law = args[2].clone();
    let level: f64 = args[3].parse().expect("level");
    let from: i32 = args[4].parse().expect("from year");
    let to: i32 = args[5].parse().expect("to year");
    let seed: u64 = args.get(6).map_or(1, |s| s.parse().expect("seed"));
    // SAFETY: set before any thread of the run starts.
    unsafe { std::env::set_var("UPSTREAM_DEV_KEEP_OFFICE", "1") };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let regions = std::env::var("UPSTREAM_RUNS_REGIONS")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("regions"));
    let load = || {
        let (c, g) = Campaign::load(dir, &regions, "austria", seed).expect("loads");
        Run {
            c,
            g,
            flooded_people: 0.0,
            damage_meur: 0.0,
        }
    };
    let enforcement: Option<f64> = std::env::var("UPSTREAM_RUNS_ENFORCEMENT")
        .ok()
        .and_then(|v| v.parse().ok());
    let mut runs = [load(), load()];
    println!(
        "year,people,zone30_free,zone30_law,zone100_free,zone100_law,zone300_free,zone300_law,\
ead_maps_free,ead_maps_law,ead_power_free,ead_power_law,flooded_free,flooded_law,damage_free,damage_law,\
leach_t_free,leach_t_law,tap_no3_free,tap_no3_law,level_law,built_km2_free,built_km2_law,\
take_ha_day_free,take_ha_day_law,{}",
        [
            "farmers",
            "rural",
            "households",
            "environmentalists",
            "utilities",
            "industry"
        ]
        .iter()
        .flat_map(|g| [format!("{g}_free"), format!("{g}_law")])
        .collect::<Vec<_>>()
        .join(",")
    );
    let mut last_year = i32::MIN;
    loop {
        let year = runs[0].g.current_date().map_or(i32::MAX, |d| d.year);
        if year > to {
            break;
        }
        if law != "none" && year >= from {
            let r = &mut runs[1];
            let level_now =
                r.c.state()
                    .policy(&law)
                    .map_or(0.0, |p| p.pending.as_ref().map_or(p.level, |n| n.level));
            let ordered = if (level_now - level).abs() > 1e-9 {
                r.c.plan_policy(&law, level, None)
            } else {
                Ok(())
            };
            match ordered {
                Err(e) if year != last_year => eprintln!("{year}: {law} not ordered: {e}"),
                _ => {}
            }
            if let Some(e) = enforcement
                && r.c.state().policy(&law).is_some_and(|p| p.level > 0.0)
            {
                // Not yet in force or already at the level: nothing to order.
                let _ = r.c.plan_enforcement(&law, e);
            }
        }
        if year != last_year && year >= from - 1 {
            let [a, b] = &runs;
            let (fa, fb) = (expected_damage(&a.c, &a.g), expected_damage(&b.c, &b.g));
            let (na, nb) = (nitrate(&a.c, &a.g), nitrate(&b.c, &b.g));
            let rows = a.c.demand_now(&a.g);
            let k = a.c.scale(&rows);
            let people: f64 = (0..a.c.units())
                .filter(|u| a.c.ownership().is_own(*u))
                .map(|u| rows[u].population * k)
                .sum();
            let level_law = b.c.state().policy(&law).map_or(f64::NAN, |p| p.level);
            let mut line = format!(
                "{year},{people:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.2},{:.2},{:.2},{:.2},{:.0},{:.0},{:.1},{:.1},{:.1},{:.1},{:.2},{:.2},{level_law:.2},{:.1},{:.1},{:.2},{:.2}",
                zone_people(&a.c, &a.g, 30.0),
                zone_people(&b.c, &b.g, 30.0),
                zone_people(&a.c, &a.g, 100.0),
                zone_people(&b.c, &b.g, 100.0),
                zone_people(&a.c, &a.g, 300.0),
                zone_people(&b.c, &b.g, 300.0),
                fa.0,
                fb.0,
                fa.1,
                fb.1,
                a.flooded_people,
                b.flooded_people,
                a.damage_meur,
                b.damage_meur,
                na.0,
                nb.0,
                na.1,
                nb.1,
                built_km2(&a.c, &a.g),
                built_km2(&b.c, &b.g),
                a.c.zoning_state().land_take_ha_day.1,
                b.c.zoning_state().land_take_ha_day.1,
            );
            for g in [
                "farmers",
                "rural",
                "households",
                "environmentalists",
                "utilities",
                "industry",
            ] {
                line.push_str(&format!(
                    ",{:.1},{:.1}",
                    approval(&a.c, g),
                    approval(&b.c, g)
                ));
            }
            println!("{line}");
            last_year = year;
        }
        for r in &mut runs {
            let out = match r.c.advance(&mut r.g) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("{year}: {e}");
                    return;
                }
            };
            for d in &out.turn.floods {
                r.flooded_people += d.people;
                r.damage_meur += d.damage_meur;
            }
        }
    }
}
