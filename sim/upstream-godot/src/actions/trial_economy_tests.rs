//! What the preview shows of the economic model (`docs/research/work-economy.md`): nothing for a law without a way into it, the size
//! that the rules give for the two ways a work has, and the figures of two campaigns that differ by the work alone.

use upstream_game::economy2::effect::Parts;

use super::save_tests::{economy_package, on_economy, pack};
use super::tests::{campaign, campaign_with_fixed_intakes};
use super::trial::{Outcome, Place, Quantity, SEASONS, Subject, Watch};
use super::*;

const LEVEES: Action = Action::FloodProtection {
    unit: 2,
    persons: 0.0,
};
const WELLS: Action = Action::Wells {
    unit: 2,
    capacity_m3d: 2000.0,
};

/// A campaign whose economic model acts on the game from the first season: without a series of the GDP there are no recorded years.
fn acting(name: &str, dry: bool) -> (Campaign, Game) {
    let base = if dry {
        campaign_with_fixed_intakes(10.0)
    } else {
        campaign()
    };
    let package = economy_package(name);
    let (mut c, g) = on_economy(base, &package);
    std::fs::remove_dir_all(&package).unwrap();
    c.cfg.gdp = None;
    // The tables give the capital no return of its own; here it has one, because the preview has to follow the rule.
    c.cfg.rules.water_capital.elasticity = 0.1;
    // A river far below its floods: levees can be built and are never tried.
    c.flood_stats[2] = Some(upstream_game::summary::FloodFrequency {
        loc: 1e4,
        scale: 1.0,
        shape: 0.0,
    });
    (c, g)
}

fn played(c: &mut Campaign, g: &mut Game, seasons: usize) {
    for _ in 0..seasons {
        c.advance(g).unwrap();
    }
}

fn law(id: &str, level: f64) -> Subject {
    Subject::Law {
        id: id.into(),
        level,
        choice: None,
    }
}

fn run(c: &Campaign, g: &Game, subject: &Subject, ordered: bool) -> Outcome {
    let t = c.trial_of(g, subject, 3).unwrap();
    let t = if ordered { t.as_ordered() } else { t };
    t.play(&Watch::default(), |_| ()).unwrap()
}

/// (a) A law on the salt of the roads has no way into the economy: every figure of it is the same to the last bit.
#[test]
fn a_law_without_a_way_into_the_economy_changes_nothing_in_it() {
    let (mut c, mut g) = acting("effect-none", false);
    played(&mut c, &mut g, 4);
    let o = run(&c, &g, &law("road_salt_limit", 1.0), false);
    assert!(o.rows.iter().all(|r| r.place == Place::Country));
    for q in [Quantity::Gdp, Quantity::LostOutput] {
        let r = o.rows.iter().find(|r| r.quantity == q).unwrap();
        assert_eq!(r.without, r.with, "{q:?}");
    }
    assert_eq!(o.gdp_parts, vec![vec![Parts::default(); SEASONS]; 3]);
}

/// (a) In the years of the record the model is a shadow, so a work changes no output there.
#[test]
fn a_work_in_the_recorded_years_changes_no_output() {
    let (mut c, mut g) = acting("effect-shadow", false);
    c.cfg.gdp = campaign().0.cfg.gdp;
    played(&mut c, &mut g, 2);
    assert!(c.cfg.gdp.as_ref().unwrap().projection_start_year() > c.state.year() + 2);
    let o = run(&c, &g, &Subject::Work(LEVEES), false);
    assert_eq!(o.gdp_parts, vec![vec![Parts::default(); SEASONS]; 3]);
}

/// (b) Levees without a flood act through what they are worth: `GDP (((K + c) / K) ^ e - 1)`, and through nothing else.
#[test]
fn a_finished_work_is_worth_its_capital() {
    let (mut c, mut g) = acting("effect-capital", false);
    played(&mut c, &mut g, 4);
    let o = run(&c, &g, &Subject::Work(LEVEES), false);
    let (k, e) = (
        c.state.economy.water_capital_meur,
        c.cfg.rules.water_capital.elasticity,
    );
    let share = ((k + o.capex_meur) / k).powf(e) - 1.0;
    assert!(share > 0.0);
    let gdp = o
        .rows
        .iter()
        .find(|r| (r.quantity, r.place) == (Quantity::Gdp, Place::Country))
        .unwrap();
    for (course, without) in o.gdp_parts.iter().zip(&gdp.without) {
        let p = Parts::mean(course);
        assert!((p.capital / (share * without) - 1.0).abs() < 0.05, "{p:?}");
        assert_eq!((p.season, p.aftermath), (0.0, 0.0), "{p:?}");
        assert!(p.other.abs() < 1e-6 * p.total, "{p:?}");
    }
}

/// (b) Wells in a dry country: less is lost in the season and less of it lasts; the lasting part is that of the rule on shortages.
#[test]
fn water_that_is_no_longer_missing_raises_the_output() {
    let (mut c, mut g) = acting("effect-water", true);
    played(&mut c, &mut g, 8);
    let o = run(&c, &g, &Subject::Work(WELLS), false);
    let country = |q| {
        let r = o
            .rows
            .iter()
            .find(|r| (r.quantity, r.place) == (q, Place::Country));
        r.unwrap()
    };
    let (missing, lost) = (country(Quantity::Missing), country(Quantity::LostOutput));
    for (k, course) in o.gdp_parts.iter().enumerate() {
        assert!(missing.with[k] < missing.without[k]);
        assert!(lost.with[k] < lost.without[k], "{lost:?}");
        let p = Parts::mean(course);
        assert!(p.season > 0.0 && p.aftermath > 0.0, "{p:?}");
        assert!((p.season + p.aftermath + p.capital + p.other - p.total).abs() < 1e-6);
    }
}

/// (c) The preview of the order, with its borrowed weather and its own chance, beside two campaigns that differ by the order alone:
/// the first season within 5 %. The campaigns afterwards are those that never saw a preview.
#[test]
fn the_preview_is_the_difference_of_two_campaigns() {
    let make = || {
        let (mut c, mut g) = acting("effect-campaigns", false);
        played(&mut c, &mut g, 4);
        (c, g)
    };
    let (mut without, mut g0) = make();
    let (mut with, mut g1) = make();
    let (mut asked, mut g2) = make();
    let before = pack(&asked, &g2).state().to_vec();
    let o = run(&asked, &g2, &Subject::Work(LEVEES), true);
    run(&asked, &g2, &law("water_tax", 0.001), false);
    assert!(before == pack(&asked, &g2).state().to_vec(), "the save");
    with.plan(&g1, LEVEES).unwrap();
    without.advance(&mut g0).unwrap();
    with.advance(&mut g1).unwrap();
    let real = with.state.gdp_meur_year - without.state.gdp_meur_year;
    assert!(real > 0.0);
    for course in &o.gdp_parts {
        let shown = course[0].total;
        assert!((shown / real - 1.0).abs() < 0.05, "{shown} {real}");
    }
    played(&mut asked, &mut g2, 1);
    played(&mut asked, &mut g2, 2);
    played(&mut without, &mut g0, 2);
    assert!(
        pack(&asked, &g2).state() == pack(&without, &g0).state(),
        "the chance of the campaign is untouched"
    );
}
