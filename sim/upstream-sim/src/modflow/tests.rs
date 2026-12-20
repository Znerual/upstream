//! Reference checks of the MODFLOW 6 writer and readers against analytical solutions and the
//! game's own single-layer aquifer. They need the MODFLOW 6 executable and are skipped with a
//! message when it is not installed.

use super::grid::Valley;
use super::input::{DAY_S, Period, RiverBc};
use super::model;
use super::run::find_mf6;
use super::settings::{COMMON_DEFAULTS, Settings};
use crate::groundwater::{Aquifer, Cell, Link};

fn settings() -> Settings {
    Settings::from_tables(&[COMMON_DEFAULTS]).unwrap()
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "upstream-modflow-test-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A strip of `n` cells in one row; both end cells are held at `fixed_head` by a river with a
/// very large conductance.
fn strip(n: usize, dx: f64, k_ms: f64, sy: f64, fixed_head: f64) -> (Valley, Vec<RiverBc>) {
    let mut v = Valley::rectangle(1, n, dx, fixed_head + 100.0, 0.0, k_ms, sy);
    for c in [0, n - 1] {
        v.river_length_m[c] = dx;
        v.river_level_m[c] = fixed_head;
    }
    let bc = RiverBc {
        stage_m: fixed_head,
        conductance_m2d: 1.0e8,
        bottom_m: 0.0,
    };
    (v, vec![bc, bc])
}

/// Steady Dupuit-Forchheimer mound of an unconfined strip between two fixed heads `h0` with
/// recharge R: h(x)^2 = h0^2 + R / K x (L - x) (Bear 1979, Hydraulics of Groundwater, eq. 5.4.8).
#[test]
fn steady_mound_matches_analytical_solution_in_mf6_and_in_the_fast_aquifer() {
    let Some(mf6) = find_mf6() else {
        eprintln!("MODFLOW 6 not installed: test skipped");
        return;
    };
    let (n, dx, k, h0) = (41usize, 100.0, 1.0e-5, 1000.0);
    let recharge_mm_d = 1.0;
    let (valley, bc) = strip(n, dx, k, 0.1, h0);
    let period = Period {
        days: 1.0,
        recharge_m_d: vec![recharge_mm_d / 1000.0; n],
        rivers: bc,
        wells: vec![],
    };
    let s = settings();
    let sim = model::simulate(
        &mf6,
        &scratch("mound"),
        &valley,
        &s,
        &vec![h0; n],
        true,
        &[period],
    )
    .unwrap();
    let length = (n - 1) as f64 * dx;
    let x = (n / 2) as f64 * dx;
    let k_md = k * DAY_S;
    let exact = (h0 * h0 + recharge_mm_d / 1000.0 / k_md * x * (length - x)).sqrt();
    let h_mf = sim.final_heads()[n / 2];
    let rise_exact = exact - h0;
    assert!(
        ((h_mf - h0) - rise_exact).abs() < 0.02 * rise_exact,
        "MODFLOW rise {} vs analytical {rise_exact}",
        h_mf - h0
    );

    // The game's single-layer aquifer on the same strip.
    let cells: Vec<Cell> = (0..n)
        .map(|i| Cell {
            area_m2: dx * dx,
            top_m: h0 + 100.0,
            bottom_m: 0.0,
            conductivity_ms: k,
            specific_yield: 0.1,
            drain_m: if i == 0 || i == n - 1 { h0 } else { 1e6 },
            drain_conductance_m2s: if i == 0 || i == n - 1 { 1e3 } else { 0.0 },
        })
        .collect();
    let links = (0..n - 1)
        .map(|i| Link {
            a: i,
            b: i + 1,
            width_m: dx,
            distance_m: dx,
        })
        .collect();
    let mut fast = Aquifer::new(cells, links, vec![h0; n]);
    for _ in 0..1200 {
        fast.step(&vec![recharge_mm_d * 30.0; n], &vec![0.0; n], 30.0 * DAY_S);
    }
    let h_fast = fast.head[n / 2];
    assert!(
        ((h_fast - h0) - rise_exact).abs() < 0.03 * rise_exact,
        "fast aquifer rise {} vs analytical {rise_exact}",
        h_fast - h0
    );
    assert!(
        (h_fast - h_mf).abs() < 0.05 * rise_exact,
        "fast {h_fast} and MODFLOW {h_mf} disagree"
    );
    assert!(sim.budget_error_percent < 0.01);
}

#[test]
fn budget_files_close_the_water_balance() {
    let Some(mf6) = find_mf6() else {
        eprintln!("MODFLOW 6 not installed: test skipped");
        return;
    };
    let (n, dx) = (30usize, 100.0);
    let (mut valley, mut bc) = strip(n, dx, 2.0e-5, 0.15, 500.0);
    valley.top_m = vec![520.0; n];
    valley.bottom_m = vec![480.0; n];
    for b in &mut bc {
        b.bottom_m = 490.0;
    }
    let periods: Vec<Period> = (0..6)
        .map(|k| Period {
            days: 30.0,
            recharge_m_d: vec![if k % 2 == 0 { 0.004 } else { 0.0005 }; n],
            rivers: bc.clone(),
            wells: vec![(10, 150.0)],
        })
        .collect();
    let s = settings();
    let sim = model::simulate(
        &mf6,
        &scratch("budget"),
        &valley,
        &s,
        &vec![500.0; n],
        false,
        &periods,
    )
    .unwrap();
    let recharge: f64 = sim.list_volume_m3("RCH", n).iter().sum();
    let river: f64 = sim.list_volume_m3("RIV", n).iter().sum();
    let wells: f64 = sim.list_volume_m3("WEL", n).iter().sum();
    let storage: f64 = sim.array_volume_m3("STO-SY", n).iter().sum::<f64>()
        + sim.array_volume_m3("STO-SS", n).iter().sum::<f64>();
    // Flows are positive into the aquifer; storage is positive when water leaves storage.
    let balance = recharge + river + wells + storage;
    assert!(
        recharge > 0.0 && wells < 0.0,
        "recharge {recharge} wells {wells}"
    );
    assert!(
        balance.abs() < 1e-4 * recharge,
        "budget closure {balance} m3 of {recharge} m3 recharge"
    );
    assert!(sim.budget_error_percent < 0.01);
    assert_eq!(sim.heads.len(), 12);
}

mod coupling {
    use super::*;
    use crate::modflow::couple::{Assimilator, Coupler, PeriodForcing, aggregate_periods};

    /// 5 x 20 valley, one unit, a river along the first column, edge drains at the far end.
    fn valley() -> Valley {
        let mut v = Valley::rectangle(5, 20, 100.0, 110.0, 80.0, 5.0e-5, 0.15);
        for r in 0..5 {
            v.river_length_m[r * 20] = 100.0;
            v.river_level_m[r * 20] = 100.0;
            v.base_level_m[r * 20 + 19] = 95.0;
            v.edge_faces[r * 20 + 19] = 1;
        }
        v.base_level_m = vec![95.0; 100];
        v
    }

    fn forcing(month: usize) -> PeriodForcing {
        let wet = [
            0.0035, 0.003, 0.002, 0.001, 0.0005, 0.0003, 0.0003, 0.0005, 0.001, 0.002, 0.003,
            0.0035,
        ];
        PeriodForcing {
            days: 30.0,
            recharge_mm_d: vec![wet[month % 12] * 1000.0],
            river_q_m3s: vec![8.0 + 4.0 * (month % 12) as f64 / 12.0],
            pumping_m3s: vec![0.0],
        }
    }

    fn coupler(name: &str) -> Option<Coupler> {
        let mf6 = find_mf6()?;
        Some(Coupler::new(
            valley(),
            settings(),
            mf6,
            scratch(name),
            1,
            vec![9.0],
        ))
    }

    #[test]
    fn consecutive_years_equal_one_long_run() {
        let (Some(mut a), Some(mut b)) = (coupler("chain-a"), coupler("chain-b")) else {
            eprintln!("MODFLOW 6 not installed: test skipped");
            return;
        };
        let mean = forcing(3);
        a.spin_up(&mean).unwrap();
        b.spin_up(&mean).unwrap();
        let months: Vec<PeriodForcing> = (0..24).map(forcing).collect();
        let long = a.run(&months).unwrap();
        let first = b.run(&months[..12]).unwrap();
        let second = b.run(&months[12..]).unwrap();
        let (l, s) = (&long.unit_head_m[23][0], &second.unit_head_m[11][0]);
        assert!((l - s).abs() < 1e-3, "long {l} vs chained {s}");
        assert!((long.unit_head_m[5][0] - first.unit_head_m[5][0]).abs() < 1e-9);
        // The seasonal forcing moves the head.
        let spread = long
            .unit_head_m
            .iter()
            .map(|h| h[0])
            .fold(f64::MIN, f64::max)
            - long
                .unit_head_m
                .iter()
                .map(|h| h[0])
                .fold(f64::MAX, f64::min);
        assert!(spread > 0.05, "head spread {spread}");
        assert!(long.budget_error_percent < 0.01);
    }

    #[test]
    fn mass_balance_of_a_coupled_year_closes_per_unit() {
        let Some(mut c) = coupler("balance") else {
            eprintln!("MODFLOW 6 not installed: test skipped");
            return;
        };
        c.spin_up(&forcing(3)).unwrap();
        let storage = |c: &Coupler| -> f64 {
            c.valley
                .active_cells()
                .iter()
                .map(|&i| {
                    c.valley.specific_yield[i]
                        * c.valley.cell_area_m2()
                        * (c.head[i] - c.valley.bottom_m[i])
                })
                .sum()
        };
        let before = storage(&c);
        let months: Vec<PeriodForcing> = (0..12).map(forcing).collect();
        let r = c.run(&months).unwrap();
        let recharge: f64 = r.recharge_m3.iter().flatten().sum();
        let out: f64 = r.river_discharge_m3.iter().flatten().sum::<f64>()
            + r.drain_discharge_m3.iter().flatten().sum::<f64>();
        let change = storage(&c) - before;
        // Specific yield only (the elastic term is below 0.1 % here).
        assert!(
            (recharge - out - change).abs() < 0.01 * recharge,
            "recharge {recharge} out {out} storage change {change}"
        );
        // Recharge from the forcing: monthly mean x area x days.
        let area = c.valley.cell_area_m2() * c.valley.n_active() as f64;
        let expected: f64 = months
            .iter()
            .map(|m| m.recharge_mm_d[0] / 1000.0 * area * m.days)
            .sum();
        assert!(
            (recharge / expected - 1.0).abs() < 1e-6,
            "{recharge} vs {expected}"
        );
    }

    #[test]
    fn pumping_lowers_heads_and_is_booked() {
        let (Some(mut a), Some(mut b)) = (coupler("pump-a"), coupler("pump-b")) else {
            eprintln!("MODFLOW 6 not installed: test skipped");
            return;
        };
        a.spin_up(&forcing(3)).unwrap();
        b.spin_up(&forcing(3)).unwrap();
        let free: Vec<PeriodForcing> = (0..6).map(forcing).collect();
        let pumped: Vec<PeriodForcing> = free
            .iter()
            .map(|f| PeriodForcing {
                pumping_m3s: vec![0.01],
                ..f.clone()
            })
            .collect();
        let ra = a.run(&free).unwrap();
        let rb = b.run(&pumped).unwrap();
        assert!(rb.unit_head_m[5][0] < ra.unit_head_m[5][0] - 0.01);
        let taken: f64 = rb.pumped_m3.iter().flatten().sum();
        let asked = 0.01 * 86_400.0 * 180.0;
        assert!(
            (taken / asked - 1.0).abs() < 0.02,
            "pumped {taken} of {asked} m3"
        );
    }

    #[test]
    fn aggregation_averages_days_into_periods() {
        let recharge = vec![vec![1.0], vec![3.0], vec![5.0]];
        let q = vec![vec![2.0], vec![2.0], vec![8.0]];
        let p = vec![vec![0.0]; 3];
        let out = aggregate_periods(&[2, 1], &recharge, &q, &p);
        assert_eq!(out[0].recharge_mm_d, vec![2.0]);
        assert_eq!(out[1].river_q_m3s, vec![8.0]);
        assert_eq!(out[0].days, 2.0);
    }

    #[test]
    fn assimilation_moves_the_fast_aquifer_toward_the_valley_model() {
        let cells = vec![Cell {
            area_m2: 1.0e7,
            top_m: 300.0,
            bottom_m: 280.0,
            conductivity_ms: 1e-4,
            specific_yield: 0.1,
            drain_m: 285.0,
            drain_conductance_m2s: 0.05,
        }];
        let mut fast = Aquifer::new(cells, vec![], vec![286.0]);
        let original = vec![0.05];
        let mut asm = Assimilator::new(settings(), vec![0.5], &[100.0], &[286.0]);
        // The valley model is 2 m above its reference, the fast aquifer at its reference; the
        // valley model drains twice what the valley share of the fast aquifer does.
        let c = asm.update(&[102.0], &[2.0e5], &[286.0], &[1.0e5 * 2.0]);
        // relax 0.5 x share 0.5 x 2 m = 0.5 m.
        assert!((c.head_delta_m[0] - 0.5).abs() < 1e-12, "{c:?}");
        // r = 2e5 / (0.5 x 2e5) = 2; factor 1 + 0.5 x 0.5 x (2 - 1) = 1.25.
        assert!((c.drain_factor[0] - 1.25).abs() < 1e-12);
        let before = fast.storage_m3();
        let change = c.apply(&mut fast, &original);
        assert!((fast.head[0] - 286.5).abs() < 1e-12);
        assert!((change - (fast.storage_m3() - before)).abs() < 1e-6);
        assert!((change - 0.1 * 1.0e7 * 0.5).abs() < 1e-6);
        assert!((fast.cells[0].drain_conductance_m2s - 0.0625).abs() < 1e-12);
        // The cumulative factor stays inside its bounds however often the same ratio recurs.
        for _ in 0..200 {
            let c = asm.update(&[102.0], &[1.0e9], &[286.0], &[1.0e5]);
            assert!(c.drain_factor[0] <= 4.0 + 1e-12);
        }
        // Units with a negligible valley share are left alone.
        let mut tiny = Assimilator::new(settings(), vec![0.001], &[100.0], &[286.0]);
        let c = tiny.update(&[110.0], &[1.0e9], &[286.0], &[1.0e5]);
        assert_eq!((c.head_delta_m[0], c.drain_factor[0]), (0.0, 1.0));
    }

    #[test]
    fn seasonal_updates_keep_the_reference_window_in_years() {
        // A constant anomaly of 2 m: after one year of updates the references have moved by the
        // same amount whether the slot runs yearly or every season.
        let years = settings().reference_years;
        let mut yearly = Assimilator::new(settings(), vec![0.5], &[100.0], &[286.0]);
        let mut seasonal =
            Assimilator::new(settings(), vec![0.5], &[100.0], &[286.0]).with_updates_per_year(4.0);
        let after_year = yearly.update(&[102.0], &[0.0], &[286.0], &[0.0]);
        let mut after_season = Vec::new();
        for _ in 0..4 {
            after_season.push(seasonal.update(&[102.0], &[0.0], &[286.0], &[0.0]));
        }
        // First update of both: relax 0.5 x share 0.5 x 2 m.
        assert!((after_year.head_delta_m[0] - 0.5).abs() < 1e-12);
        assert!((after_season[0].head_delta_m[0] - 0.5).abs() < 1e-12);
        // Next year: the yearly reference moved by 2 m / years, the seasonal one by
        // 2 m x (1 - (1 - 1 / (4 years))^4), which differs from it by less than 5 % for a window
        // of 10 years (with one update per season and a window of one year it would be 2 m).
        let next_year = yearly.update(&[102.0], &[0.0], &[286.0], &[0.0]);
        let next_season = seasonal.update(&[102.0], &[0.0], &[286.0], &[0.0]);
        let moved_year = 2.0 - next_year.head_delta_m[0] / 0.25;
        let moved_season = 2.0 - next_season.head_delta_m[0] / 0.25;
        assert!((moved_year - 2.0 / years).abs() < 1e-12);
        let expected = 2.0 * (1.0 - (1.0 - 1.0 / (4.0 * years)).powi(4));
        assert!(
            (moved_season - expected).abs() < 1e-12,
            "{moved_season} {expected}"
        );
        assert!((moved_season / moved_year - 1.0).abs() < 0.05);
    }
}

/// Theis (1935) drawdown s = Q / (4 pi T) W(u), u = r^2 S / (4 T t), for a well pumping at a
/// constant rate Q in a confined-like aquifer (the unconfined correction is below 0.1 % here:
/// drawdown 0.2 m in 1000 m of saturated thickness). W(u) from its power series (Abramowitz and
/// Stegun 5.1.11) for u < 3.
fn theis_drawdown(q_m3d: f64, t_m2d: f64, s: f64, r_m: f64, t_days: f64) -> f64 {
    let u = r_m * r_m * s / (4.0 * t_m2d * t_days);
    assert!(u < 3.0);
    let mut w = -std::f64::consts::EULER_GAMMA - u.ln();
    let mut term = 1.0;
    for n in 1..30 {
        term *= -u / n as f64;
        w -= term / n as f64;
    }
    q_m3d / (4.0 * std::f64::consts::PI * t_m2d) * w
}

#[test]
fn pumping_drawdown_follows_the_theis_solution() {
    let Some(mf6) = find_mf6() else {
        eprintln!("MODFLOW 6 not installed: test skipped");
        return;
    };
    let (n, dx, k, sy, h0) = (81usize, 100.0, 1.0e-5, 0.1, 1000.0);
    let mut valley = Valley::rectangle(n, n, dx, h0 + 100.0, 0.0, k, sy);
    // Fixed heads along the whole boundary (river cells with a huge conductance).
    for r in 0..n {
        for c in 0..n {
            if r == 0 || c == 0 || r == n - 1 || c == n - 1 {
                valley.river_length_m[r * n + c] = dx;
                valley.river_level_m[r * n + c] = h0;
            }
        }
    }
    let rivers = super::input::river_cells(&valley);
    let bc = RiverBc {
        stage_m: h0,
        conductance_m2d: 1.0e9,
        bottom_m: 0.0,
    };
    let centre = (n / 2) * n + n / 2;
    let q = 5000.0;
    let period = Period {
        days: 40.0,
        recharge_m_d: vec![0.0; n * n],
        rivers: vec![bc; rivers.len()],
        wells: vec![(centre, q)],
    };
    let mut s = settings();
    s.steps_per_period = 80;
    s.head_closure_m = 1.0e-7;
    s.flow_closure_m3d = 1.0e-4;
    let sim = model::simulate(
        &mf6,
        &scratch("theis"),
        &valley,
        &s,
        &vec![h0; n * n],
        false,
        &[period],
    )
    .unwrap();
    let t_m2d = k * DAY_S * h0;
    // Storage coefficient of the water table: specific yield plus elastic storage of the
    // saturated thickness.
    let storage = sy + s.specific_storage * h0;
    for cells in [6usize, 8, 12, 16] {
        let r_m = cells as f64 * dx;
        let drawdown = h0 - sim.final_heads()[centre + cells];
        let theis = theis_drawdown(q, t_m2d, storage, r_m, 40.0);
        assert!(
            (drawdown / theis - 1.0).abs() < 0.03,
            "r = {r_m} m: MODFLOW {drawdown:.4} m, Theis {theis:.4} m"
        );
    }
    assert!(sim.budget_error_percent < 0.01);
}
