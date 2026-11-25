//! Tests of managed aquifer recharge in the game (`actions/recharge.rs`).

use super::recharge::RechargeKind;
use super::tests::campaign;
use super::*;

fn basin_order(unit: usize, capacity_m3d: f64) -> Action {
    Action::Recharge {
        unit,
        kind: RechargeKind::Basin,
        capacity_m3d,
    }
}

#[test]
fn recharge_orders_are_checked_and_priced_by_the_project_table() {
    let (c, g) = campaign();
    let mean_m3d = c.mean_outflow_m3s(3) * 86_400.0;
    let q = c.quote(&g, &basin_order(3, 1000.0)).unwrap();
    // 100 EUR per m3/day (Ross and Hasnain 2018 with Bouwer's loading).
    assert!((q.capex_meur - 0.1).abs() < 1e-9, "{}", q.capex_meur);
    assert!(q.effect.contains("Basins"), "{}", q.effect);
    // At most a fifth of the mean flow.
    let e = c.quote(&g, &basin_order(3, 0.5 * mean_m3d)).unwrap_err();
    assert!(e.contains("at most"), "{e}");
    // Injection needs a wastewater plant (this package has no quality chain).
    let inj = Action::Recharge {
        unit: 3,
        kind: RechargeKind::Injection,
        capacity_m3d: 200.0,
    };
    assert!(c.quote(&g, &inj).unwrap_err().contains("wastewater plant"));
    let bank = Action::Recharge {
        unit: 3,
        kind: RechargeKind::Bank,
        capacity_m3d: 1000.0,
    };
    let q = c.quote(&g, &bank).unwrap();
    assert!((q.capex_meur - 0.28).abs() < 1e-9, "{}", q.capex_meur);
}

#[test]
fn basins_and_bank_wells_fill_the_aquifer_and_keep_the_water_balance() {
    let play = |orders: &[Action]| {
        let (mut c, mut g) = campaign();
        for a in orders {
            c.plan(&g, a.clone()).unwrap();
        }
        let mut worst: f64 = 0.0;
        for _ in 0..16 {
            let out = c.advance(&mut g).unwrap();
            worst = worst.max(out.report.balance_error_mm().abs());
            c.state.status = GameStatus::Running;
        }
        assert!(worst < 1e-3, "balance error {worst} mm");
        let head = g.basin().aquifer.as_ref().unwrap().head[3];
        (c, g, head)
    };
    let (_, g0, head0) = play(&[]);
    assert!(g0.basin().managed_recharge.is_none());
    let mean_m3d = {
        let (c, _) = campaign();
        c.mean_outflow_m3s(3) * 86_400.0
    };
    let cap = (0.15 * mean_m3d).round();
    let bank = Action::Recharge {
        unit: 3,
        kind: RechargeKind::Bank,
        capacity_m3d: 2000.0,
    };
    let (c, g, head) = play(&[basin_order(3, cap), bank]);
    let layer = g.basin().managed_recharge.as_ref().unwrap();
    assert!(layer.sites[3].basin_m3d > 0.9 * cap);
    assert!(layer.recharged_m3[3].basin > 0.0);
    assert!(head > head0, "{head} {head0}");
    // The bank wells pump for the supply.
    assert!(c.infrastructure().wells_m3d[3] >= 2000.0 * 0.9);
    // Inspector rows and the season history.
    let rows = crate::recharge_view::extra_rows(&g, "groundwater", 3);
    assert!(
        rows.iter().any(|r| r.0 == "Infiltration basins"),
        "{rows:?}"
    );
    assert!(rows.iter().any(|r| r.0 == "Bank filtration"), "{rows:?}");
    let h = c.recharge_history(3);
    assert!(h.len() >= 4 && h.iter().any(|x| x.1[0] > 0.0), "{h:?}");
    assert!(crate::recharge_view::history(&g, 3).len() >= 4);
}

/// Figures of one measurement run on a package.
#[derive(Debug, Default)]
struct RechargeRun {
    /// Shortage of the drought summers and autumns (2003, 2015, 2018), thousand m3.
    drought_shortage_km3: f64,
    /// Shortage of all seasons 1991-2019, thousand m3 a year, and in the units with works.
    shortage_km3_year: f64,
    site_shortage_km3_year: f64,
    /// Mean head of the cells with works, end of every summer 1991-2019, m.
    head_m: f64,
    /// Mean annual minimum daily flow at the outlet, 1991-2019, m3/s.
    low_flow_m3s: f64,
    /// Mean karst spring discharge of the package, 1991-2019, m3/s.
    spring_m3s: f64,
    /// Water the works put into the aquifer, 1991-2019, Mm3 a year (basins, injection, bank).
    recharged_mm3_year: [f64; 3],
}

/// Plays a package to 2019; `orders` are placed at the start of 1990 (they work from 1991, within
/// their service life of 30 years), `sites` are the units whose heads and shortage are measured.
fn recharge_run(
    dir: &std::path::Path,
    sites: &[usize],
    orders: &dyn Fn(&Campaign, &Game) -> Vec<Action>,
) -> RechargeRun {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut c, mut g) = Campaign::load(dir, &root.join("regions"), "austria", 1).unwrap();
    let mut ordered = false;
    let outlet = g.package().outlet;
    let mut run = RechargeRun::default();
    let (mut years, mut heads, mut seasons) = (0.0f64, 0.0, 0.0f64);
    let (mut year_min, mut year) = (f64::INFINITY, 0);
    let mut start_totals: Option<[f64; 3]> = None;
    loop {
        c.state.status = GameStatus::Running;
        if g.current_date().is_none() {
            break;
        }
        if !ordered && g.current_date().is_some_and(|d| d.year >= 1990) {
            c.state.political_capital = 100.0;
            for a in orders(&c, &g) {
                c.plan(&g, a).unwrap();
            }
            ordered = true;
        }
        let out = c.advance(&mut g).unwrap().clone();
        if out.year > 2019 {
            break;
        }
        if out.year < 1991 {
            continue;
        }
        let totals = |g: &Game| {
            g.basin().managed_recharge.as_ref().map_or([0.0; 3], |l| {
                l.recharged_m3.iter().fold([0.0; 3], |a, r| {
                    [a[0] + r.basin, a[1] + r.injection, a[2] + r.bank]
                })
            })
        };
        if start_totals.is_none() {
            start_totals = Some(totals(&g));
        }
        if out.year != year {
            if year != 0 {
                run.low_flow_m3s += year_min;
                years += 1.0;
            }
            year = out.year;
            year_min = f64::INFINITY;
        }
        for d in &out.report.daily_unit_outflow_m3s {
            year_min = year_min.min(d[outlet]);
        }
        let shortage: f64 = out
            .supply
            .units
            .iter()
            .map(|u| (u.requested_m3 - u.delivered_m3).max(0.0))
            .sum();
        run.shortage_km3_year += shortage / 1e3;
        run.site_shortage_km3_year += out
            .supply
            .units
            .iter()
            .filter(|u| sites.contains(&u.unit))
            .map(|u| (u.requested_m3 - u.delivered_m3).max(0.0))
            .sum::<f64>()
            / 1e3;
        let dry = matches!(out.year, 2003 | 2015 | 2018)
            && matches!(out.season, Season::Summer | Season::Autumn);
        if dry {
            run.drought_shortage_km3 += shortage / 1e3;
        }
        if out.season == Season::Summer && !sites.is_empty() {
            let a = g.basin().aquifer.as_ref().unwrap();
            heads += sites.iter().map(|&u| a.head[u]).sum::<f64>() / sites.len() as f64;
            seasons += 1.0;
        }
        run.spring_m3s += out.report.unit_spring_m3s.iter().sum::<f64>();
        run.recharged_mm3_year = {
            let t = totals(&g);
            let s = start_totals.unwrap_or([0.0; 3]);
            [t[0] - s[0], t[1] - s[1], t[2] - s[2]]
        };
    }
    let y = years.max(1.0);
    run.low_flow_m3s /= y;
    run.shortage_km3_year /= y;
    run.site_shortage_km3_year /= y;
    run.spring_m3s /= 4.0 * y;
    run.head_m = if seasons > 0.0 { heads / seasons } else { 0.0 };
    for v in &mut run.recharged_mm3_year {
        *v /= 1e6 * y;
    }
    run
}

/// Units of the player outside the karst whose supply draws most on the aquifer (well capacity
/// of the baseline), at most `n`.
fn aquifer_units(c: &Campaign, g: &Game, n: usize) -> Vec<usize> {
    let karst = |u: usize| g.basin().karst.as_ref().map_or(0.0, |k| k.fraction[u]);
    let mut units: Vec<usize> = (0..c.units)
        .filter(|&u| c.owners.is_own(u) && karst(u) < 0.5)
        .collect();
    units.sort_by(|a, b| c.model.baseline_well_m3d[*b].total_cmp(&c.model.baseline_well_m3d[*a]));
    units.truncate(n);
    units
}

#[test]
#[ignore = "plays both Ybbs packages to 2019 four times (minutes)"]
fn measure_managed_recharge_on_the_packages() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in ["ybbs-greimpersdorf", "ybbs-opponitz"] {
        let dir = root.join("data/export").join(name);
        if !dir.exists() {
            continue;
        }
        let (c, g) = Campaign::load(&dir, &root.join("regions"), "austria", 1).unwrap();
        let sites = aquifer_units(&c, &g, 6);
        println!("{name}: units {sites:?}");
        if sites.is_empty() {
            println!("  no unit outside the karst: managed recharge is refused");
            continue;
        }
        let basin = |c: &Campaign, u: usize| Action::Recharge {
            unit: u,
            kind: RechargeKind::Basin,
            capacity_m3d: (0.05 * c.mean_outflow_m3s(u) * 86_400.0).round(),
        };
        let bank = |c: &Campaign, u: usize| Action::Recharge {
            unit: u,
            kind: RechargeKind::Bank,
            capacity_m3d: (0.5 * c.model.baseline_well_m3d[u])
                .min(0.1 * c.mean_outflow_m3s(u) * 86_400.0)
                .round(),
        };
        let s = sites.clone();
        let base = recharge_run(&dir, &sites, &|_, _| Vec::new());
        let basins = recharge_run(&dir, &sites, &|c, _| {
            s.iter().map(|&u| basin(c, u)).collect()
        });
        let banks = recharge_run(&dir, &sites, &|c, _| {
            s.iter().map(|&u| bank(c, u)).collect()
        });
        let both = recharge_run(&dir, &sites, &|c, _| {
            s.iter().flat_map(|&u| [basin(c, u), bank(c, u)]).collect()
        });
        for (label, r) in [
            ("baseline", &base),
            ("basins of 5 % of the mean flow", &basins),
            ("bank wells of half the baseline wells", &banks),
            ("basins and bank wells", &both),
        ] {
            println!(
                "  {label}: drought shortage {:.1} thousand m3, shortage {:.1} (units with works {:.1}) thousand m3/yr, head {:.2} m, low flow {:.3} m3/s, springs {:.3} m3/s, recharged {:.2}/{:.2}/{:.2} Mm3/yr",
                r.drought_shortage_km3,
                r.shortage_km3_year,
                r.site_shortage_km3_year,
                r.head_m,
                r.low_flow_m3s,
                r.spring_m3s,
                r.recharged_mm3_year[0],
                r.recharged_mm3_year[1],
                r.recharged_mm3_year[2],
            );
        }
        assert!(basins.recharged_mm3_year[0] > 0.0);
        assert!(basins.head_m > base.head_m);
        assert!(both.site_shortage_km3_year <= base.site_shortage_km3_year + 1e-6);
    }
}
