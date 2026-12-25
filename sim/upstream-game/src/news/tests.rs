//! Tests of the simulated news, with the rules of the repository.

use super::*;
use crate::data::test_config;
use crate::economy2::tests::{config, play, projection};
use crate::turn::{Decisions, PolicyAction, resolve_turn};

const COMMON: &str = include_str!("../../../../regions/common/news.toml");

fn rules() -> Rules {
    rules::parse(COMMON, "enabled = true")
        .expect("news.toml")
        .expect("enabled")
}

fn with_news(mut cfg: Config) -> Config {
    cfg.news = Some(rules());
    cfg
}

#[test]
fn off_by_default() {
    let cfg = test_config();
    assert!(cfg.news.is_none());
    let r = play(&cfg, &CountryState::new(&cfg, 3), 1).remove(0);
    assert!(r.news.is_none() && r.state.news.is_none());
}

#[test]
fn attention_falls_at_the_measured_rate() {
    let r = rules().attention;
    assert!((attention(&r, 0.0) - 1.0).abs() < 1e-12);
    let half = (0..100).find(|d| attention(&r, f64::from(*d) / 10.0) <= 0.5);
    assert!((22..30).contains(&half.expect("half")));
    assert!(attention(&r, 30.0) < 0.05 && attention(&r, -1.0) == 0.0);
    // The closed form is the mean of the curve.
    let n = 7000;
    let sum: f64 = (0..n)
        .map(|k| attention(&r, 3.0 + 7.0 * (f64::from(k) + 0.5) / f64::from(n)))
        .sum();
    assert!((sum / f64::from(n) - mean_attention(&r, 3.0, 10.0)).abs() < 1e-6);
}

#[test]
fn items_share_the_attention_of_a_week() {
    let r = rules();
    let item = Item {
        id: 0,
        kind: "flood".into(),
        season: 4,
        day: 0,
        peak: 1.0,
        size: 700.0,
        count: 2,
        unit: Some(3),
        name: None,
        firm: None,
        printed: true,
    };
    let one = r.weekly(std::slice::from_ref(&item), 4)[0];
    let many = r.weekly(&vec![item.clone(); 5], 4);
    assert!(one[0] > one[1] && one[12] < 0.05);
    assert!((many.iter().map(|w| w[0]).sum::<f64>() - 1.0).abs() < 1e-9);
    // Something is left in the next season, nothing after three.
    assert!(r.weekly(std::slice::from_ref(&item), 5)[0][0] > 0.0);
    assert_eq!(r.weekly(std::slice::from_ref(&item), 7)[0], [0.0; WEEKS]);
    let s = story(&with_news(test_config()), &item).expect("story");
    assert_eq!(s.headline, "Flood hits unit 3");
    assert!(s.deck.contains("700 million") && !s.story.contains('{'));
}

/// News of laws and shortages; without the coupling nothing else of the turn changes, with or without the economic model.
#[test]
fn news_report_and_change_nothing() {
    for (off, start) in [(test_config(), false), (config(|_| ()), true)] {
        let on = with_news(off.clone());
        let mut st = if start {
            projection(&off, 5)
        } else {
            CountryState::new(&off, 5)
        };
        st.political_capital = 100.0;
        let mut other = st.clone();
        let mut dry = SeasonSummary::calm(8.0e6);
        dry.delivered_m3[Sector::Household as usize] *= 0.8;
        let law = off.policies.iter().find(|p| p.max > p.min).expect("law");
        for t in 0..16 {
            let summary = if t == 6 {
                dry.clone()
            } else {
                SeasonSummary::calm(8.0e6)
            };
            let mut d = Decisions::default();
            if t == 1 {
                d.policies.push(PolicyAction::Enact {
                    id: law.id.clone(),
                    level: law.max,
                    choice: None,
                });
            }
            let a = resolve_turn(&on, &st, &summary, &d);
            let b = resolve_turn(&off, &other, &summary, &d);
            if t == 6 {
                assert!(a.news.expect("report").index > 0.0);
            }
            let mut plain = a.state.clone();
            plain.news = None;
            assert_eq!(plain, b.state);
            assert_eq!(a.events, b.events);
            (st, other) = (a.state, b.state);
        }
        let s = st.news.as_ref().expect("state");
        assert!(s.items.iter().any(|i| i.kind == "shortage" && i.printed));
        for i in &s.items {
            let text = story(&on, i).expect("story");
            assert!(!format!("{text:?}").contains("{size}"));
        }
    }
}

#[test]
fn a_saved_state_continues_the_news() {
    let cfg = with_news(config(|_| ()));
    let long = play(&cfg, &projection(&cfg, 7), 40);
    for (a, b) in play(&cfg, &long[19].state, 20).iter().zip(&long[20..]) {
        assert_eq!((&a.state, &a.news), (&b.state, &b.news));
    }
}

/// The switch to generated names covers items that are already in a save.
#[test]
fn names_of_firms_follow_the_switch() {
    use crate::economy2::rules::FirmNames;
    let item = Item {
        id: 0,
        kind: "failure".into(),
        season: 0,
        day: 0,
        peak: 1.0,
        size: 5.0,
        count: 1,
        unit: None,
        name: None,
        firm: Some((0, 0)),
        printed: true,
    };
    let headline = |names| {
        let cfg = with_news(config(|r| r.firms.names.value = names));
        let real = economy2::model(&cfg).expect("model").tables.firms[0]
            .name
            .clone();
        (story(&cfg, &item).expect("story").headline, real)
    };
    let (shown, real) = headline(FirmNames::Real);
    assert!(shown.contains(&real));
    let (shown, real) = headline(FirmNames::Generated);
    assert!(!shown.contains(&real) && !shown.contains('{'));
}

#[test]
fn the_effect_on_confidence_is_a_switch() {
    let mut cfg = with_news(config(|_| ()));
    let mut st = play(&cfg, &projection(&cfg, 7), 1).remove(0).state;
    let before = st.economy2.clone().expect("economy").cycle.now[cycle::CONSUMERS];
    let bad = Report {
        unusual: 2.0,
        ..Report::default()
    };
    feedback(&cfg, &mut st, Some(&bad));
    let now =
        |st: &CountryState| st.economy2.as_ref().expect("economy").cycle.now[cycle::CONSUMERS];
    assert_eq!(now(&st), before);
    let r = cfg.news.as_mut().expect("rules");
    r.couplings.confidence.value = true;
    feedback(&cfg, &mut st, Some(&bad));
    assert!((now(&st) - before + 0.156).abs() < 1e-12);
}

#[test]
fn incomplete_tables_are_refused() {
    let without = COMMON.replace("id = \"flood\"", "id = \"rain\"");
    assert!(rules::parse(&without, "enabled = true").is_err());
    assert!(
        rules::parse(COMMON, "enabled = false")
            .expect("off")
            .is_none()
    );
    assert!(rules::parse(COMMON, "").expect("none").is_none());
}
