//! Previews and the modes of a run: what a preview keeps for the next one (the ensemble without the
//! action, `preview_base.rs`; its weather, `climate_game.rs`) must never outlive what it was
//! computed from. Every preview here is compared with the same one computed from nothing kept.

use super::save_tests::pack;
use super::tests::{WATER_USE, campaign, regions, row};
use super::*;
use crate::calendar::Date;
use crate::climate_game::tests as climate;
use crate::start::StartAt;
use upstream_game::modes::{Mode, RunSetup, RunState, SandboxLevers};

const ACTION: Action = Action::Reservoir {
    unit: 0,
    capacity_m3: 2.0e6,
};

/// The preview the game shows; checked against the one of a campaign that has kept nothing.
fn preview(c: &mut Campaign, g: &Game, what: &str) -> Preview {
    let shown = c.preview(g, &ACTION).unwrap();
    c.preview_base = PreviewBase::default();
    c.history = None;
    if let Some(climate) = g.climate.as_ref() {
        climate.forget_preview_weather();
    }
    let fresh = c.preview(g, &ACTION).unwrap();
    assert!(shown == fresh, "{what}: the preview shown is stale");
    // The next call of this function finds the bands and the weather kept again.
    assert!(c.preview(g, &ACTION).unwrap() == fresh, "{what}: repeated");
    shown
}

/// A sandbox on the synthetic package with a climate (record 1990 to 2001, then generated
/// weather), started in `start` or in its first spring.
pub(super) fn climate_sandbox(start: Option<i32>) -> (Campaign, Game) {
    let mut p = climate::package();
    if let Some(year) = start {
        p.set_start(StartAt {
            year,
            lead_years: 3,
        })
        .unwrap();
    }
    let cfg = Config::load(&regions().join("common"), &regions().join("austria")).unwrap();
    let params =
        ActionParams::from_toml(include_str!("../../../../regions/common/actions.toml")).unwrap();
    let rows: Vec<DemandRow> = [300.0, 200.0, 5000.0].map(row).to_vec();
    let demand = DemandTable::from_years(vec![(1990, rows.clone()), (2004, rows)]).unwrap();
    let centroids = vec![(0.0, 0.0), (6.0, 0.0), (3.0, 4.0)];
    let (mut c, mut g) = Campaign::new(p, cfg, params, demand, WATER_USE, centroids, 11).unwrap();
    climate::attach_synthetic(&mut g);
    sandbox(&mut c);
    c.state.next_election_season = 10_000;
    (c, g)
}

pub(super) fn sandbox(c: &mut Campaign) {
    c.set_run_state(RunState::new(RunSetup {
        mode: Mode::Sandbox,
        ..RunSetup::default()
    }));
}

/// `g` after its state went through a save, in the campaign `new` of the same package.
fn reload(c: &Campaign, g: &Game, new: (Campaign, Game)) -> (Campaign, Game) {
    let (mut c2, mut g2) = new;
    let (_, saved) = crate::save::decode(&pack(c, g).encode().unwrap()).unwrap();
    saved.restore(&mut c2, &mut g2).unwrap();
    (c2, g2)
}

#[test]
fn a_moved_lever_gives_the_preview_of_a_fresh_computation() {
    let (mut c, mut g) = campaign();
    sandbox(&mut c);
    c.advance(&mut g).unwrap();
    let before = preview(&mut c, &g, "no lever");
    let thirsty = SandboxLevers {
        demand_factor: 8.0,
        ..SandboxLevers::default()
    };
    assert!(c.set_levers(&mut g, &thirsty));
    let more = preview(&mut c, &g, "demand");
    assert!(
        more.series != before.series,
        "the demand reaches the preview"
    );
    // Money and political capital are no part of the hydrology.
    let rich = SandboxLevers {
        free_money: true,
        free_capital: true,
        ..thirsty
    };
    assert!(c.set_levers(&mut g, &rich));
    assert!(preview(&mut c, &g, "free money and capital").series == more.series);
    c.advance(&mut g).unwrap();
    preview(&mut c, &g, "a season later");
    assert!(c.set_levers(&mut g, &SandboxLevers::default()));
    preview(&mut c, &g, "levers back");
}

#[test]
fn extra_warming_gives_the_preview_of_a_fresh_computation() {
    let warm = |k: f64| SandboxLevers {
        warming_k: k,
        ..SandboxLevers::default()
    };
    // In the record, in a campaign that starts in another year, and past the record.
    for (start, seasons) in [(None, 1), (Some(1996), 1), (Some(2000), 8)] {
        let (mut c, mut g) = climate_sandbox(start);
        let what = |s: &str| format!("start {start:?}, {s}");
        for _ in 0..seasons {
            c.advance(&mut g).unwrap();
        }
        let before = preview(&mut c, &g, &what("no lever"));
        assert!(c.set_levers(&mut g, &warm(3.0)));
        let warmer = preview(&mut c, &g, &what("+3 K"));
        assert!(warmer.series != before.series, "{}", what("+3 K acts"));
        // The season writes the offset into the record days of the package.
        c.advance(&mut g).unwrap();
        preview(&mut c, &g, &what("+3 K, a season later"));
        assert!(c.set_levers(&mut g, &warm(-1.0)));
        c.advance(&mut g).unwrap();
        let shown = preview(&mut c, &g, &what("-1 K, a season later"));
        // A loaded save reads the record from the files and puts the offsets back.
        let (mut c2, mut g2) = reload(&c, &g, climate_sandbox(start));
        assert!(
            preview(&mut c2, &g2, &what("loaded")) == shown,
            "{}",
            what("the loaded campaign shows another preview")
        );
        c.advance(&mut g).unwrap();
        c2.advance(&mut g2).unwrap();
        assert!(preview(&mut c, &g, &what("on")) == preview(&mut c2, &g2, &what("loaded, on")));
    }
}

/// A save put into a campaign that already showed previews: what it kept is not used for the
/// loaded state.
#[test]
fn a_restored_state_does_not_show_the_previews_kept_before() {
    let levers = SandboxLevers {
        warming_k: 2.0,
        ..SandboxLevers::default()
    };
    let (mut c, mut g) = climate_sandbox(None);
    assert!(c.set_levers(&mut g, &levers));
    c.advance(&mut g).unwrap();
    let shown = preview(&mut c, &g, "sandbox");
    let (mut other, h) = climate_sandbox(None);
    preview(&mut other, &h, "another campaign");
    let (mut c2, g2) = reload(&c, &g, (other, h));
    assert!(preview(&mut c2, &g2, "restored") == shown);
}

#[test]
fn free_play_previews_reach_2150() {
    let (_, mut g) = climate_sandbox(Some(2001));
    let mut climate = g.climate.take().unwrap();
    climate.extend_horizon(2150);
    let mut package = climate::package();
    climate
        .extend(&mut package, 7, Date::new(2149, 9, 1))
        .unwrap();
    let index = package.dates.len();
    let t_mean = |climate: &crate::climate_game::ClimateGame| {
        let h = climate.preview_history(&package, index, 7, 4).unwrap();
        let days = (0..upstream_sim::observe::ensemble::Weather::years(&h))
            .flat_map(|y| (0..365).map(move |d| (y, d)));
        let t: Vec<f64> = days
            .map(|(y, d)| upstream_sim::observe::ensemble::Weather::day(&h, y, d)[0].temperature)
            .collect();
        t.iter().sum::<f64>() / t.len() as f64
    };
    let before = t_mean(&climate);
    climate.set_warming_offset(2.0);
    let after = t_mean(&climate);
    // The pattern of the synthetic package: 1.3 K per K.
    assert!((after - before - 2.6).abs() < 0.05, "{before} {after}");
    g.climate = Some(climate);
}

/// A record day the sandbox warmed in the package is not warmed a second time for the preview.
#[test]
fn played_record_days_are_warmed_once() {
    use upstream_sim::observe::ensemble::Weather;
    let levers = SandboxLevers {
        warming_k: 3.0,
        ..SandboxLevers::default()
    };
    // The same game year and cursor, one campaign with the lever moved before its first season and
    // one after it: the stored spring differs by 3 K, the weather of the preview does not.
    let spring = |before: bool| -> Vec<f64> {
        let (mut c, mut g) = climate_sandbox(None);
        if before {
            assert!(c.set_levers(&mut g, &levers));
        }
        c.advance(&mut g).unwrap();
        assert!(c.set_levers(&mut g, &levers));
        let h = c.preview_history(&g).unwrap();
        (59..150).map(|d| h.day(0, d)[0].temperature).collect()
    };
    for (a, b) in spring(true).into_iter().zip(spring(false)) {
        assert!((a - b).abs() < 1.0e-4, "{a} {b}");
    }
}

/// The collapse of the Atlantic circulation reaches the previews as it reaches the weather: in the
/// record, past it, after a season that wrote it into the package, and after a save.
#[test]
fn a_collapse_gives_the_preview_of_a_fresh_computation() {
    let collapse = SandboxLevers {
        amoc: Some(upstream_sim::amoc::Collapse {
            onset_year: 1960,
            strength: 1.0,
        }),
        ..SandboxLevers::default()
    };
    for (start, seasons) in [(None, 6), (Some(2000), 20)] {
        let (mut c, mut g) = climate_sandbox(start);
        let what = |s: &str| format!("start {start:?}, {s}");
        let before = preview(&mut c, &g, &what("no lever"));
        assert!(c.set_levers(&mut g, &collapse));
        for _ in 0..seasons {
            c.advance(&mut g).unwrap();
        }
        let shown = preview(&mut c, &g, &what("collapse"));
        assert!(shown.series != before.series);
        let (mut c2, mut g2) = reload(&c, &g, climate_sandbox(start));
        assert!(g2.climate.as_ref().unwrap().collapse_begun());
        assert_eq!(c2.run().state.setup.levers, c.run().state.setup.levers);
        assert!(preview(&mut c2, &g2, &what("loaded")) == shown);
        c.advance(&mut g).unwrap();
        c2.advance(&mut g2).unwrap();
        // The season just played; older generated days come back from a save as gaps.
        let last = |g: &Game| {
            let f = &g.package().forcing;
            f[f.len() - 80 * 3 * crate::package::VARIABLES..].to_vec()
        };
        assert!(last(&g) == last(&g2), "{}", what("weather"));
        assert!(preview(&mut c, &g, &what("on")) == preview(&mut c2, &g2, &what("loaded, on")));
    }
}
