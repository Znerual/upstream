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

/// The texts of an item, with the ids of the products as names.
fn told(cfg: &Config, item: &Item) -> Story {
    story(cfg, item, &str::to_string).expect("story")
}

fn item_of(size: f64) -> Item {
    Item {
        id: 0,
        kind: "flood".into(),
        season: 4,
        day: 0,
        peak: 1.0,
        size,
        count: 2,
        unit: Some(3),
        name: None,
        firm: None,
        cause: None,
        run: 1,
        text: 0,
        printed: true,
    }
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

/// The market shows the printed items that report its moves or reach it through the output, and their decay over two seasons.
#[test]
fn the_market_gets_the_news_of_its_moves() {
    let r = rules();
    let of = |kind: &str, season, peak, printed| Item {
        kind: kind.into(),
        season,
        peak,
        printed,
        ..item_of(700.0)
    };
    let items = [
        of("flood", 9, 0.9, true),
        of("crash", 9, 0.5, true),
        of("law", 12, 0.2, true),
        of("flood", 12, 0.3, true),
        of("crash", 12, 0.6, true),
        of("failure", 12, 0.1, false),
        of("high", 14, 0.4, true),
    ];
    let news = market_view::MarketNews {
        rules: &r,
        items: &items,
        first: 8,
        active: 10,
        last: 14,
    };
    assert_eq!(news.seasons(), [14, 12, 9]);
    let kinds = |s| {
        let list = news.of(s);
        list.iter().map(|x| x.0.kind.clone()).collect::<Vec<_>>()
    };
    // Before the economic model acts, a flood does not reach the index.
    assert_eq!(kinds(9), ["crash"]);
    assert_eq!(kinds(12), ["crash", "flood"]);
    assert!(kinds(13).is_empty() && kinds(7).is_empty());
    for (_, w) in news.of(12) {
        assert_eq!(w.len(), 2 * WEEKS);
        assert!(w[0] > w[1] && w[12] > w[13] && w[25] > 0.0 && w[25] < 0.05 * w[0]);
    }
    // The season after the last one is not known yet.
    assert_eq!(news.of(14)[0].1.len(), WEEKS);
    assert_eq!(market_view::season_of(2028 * 4 + 1, 2027), 5);
}

#[test]
fn items_share_the_attention_of_a_week() {
    let r = rules();
    let item = item_of(700.0);
    let one = r.weekly(std::slice::from_ref(&item), 4)[0];
    let many = r.weekly(&vec![item.clone(); 5], 4);
    assert!(one[0] > one[1] && one[12] < 0.05);
    assert!((many.iter().map(|w| w[0]).sum::<f64>() - 1.0).abs() < 1e-9);
    // Something is left in the next season, nothing after three.
    assert!(r.weekly(std::slice::from_ref(&item), 5)[0][0] > 0.0);
    assert_eq!(r.weekly(std::slice::from_ref(&item), 7)[0], [0.0; WEEKS]);
    let s = told(&with_news(test_config()), &item);
    assert_eq!(s.headline, "Flood hits <u3>");
    assert!(format!("{s:?}").contains("700 million") && !s.story.contains('{'));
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
            let text = told(&on, i);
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
        kind: "failure".into(),
        firm: Some((0, 0)),
        ..item_of(5.0)
    };
    let headline = |names| {
        let cfg = with_news(config(|r| r.firms.names.value = names));
        let real = economy2::model(&cfg).expect("model").tables.firms[0]
            .name
            .clone();
        (told(&cfg, &item).headline, real)
    };
    let (shown, real) = headline(FirmNames::Real);
    assert!(shown.contains(&format!("{real} (simulated)")));
    let (shown, real) = headline(FirmNames::Generated);
    assert!(!shown.contains(&real) && !shown.contains('{') && !shown.contains("(simulated)"));
}

#[test]
fn an_insolvency_names_the_failed_supplier() {
    use crate::economy2::rules::FirmNames;
    let item = |cause| Item {
        kind: "failure".into(),
        firm: Some((0, 0)),
        cause,
        ..item_of(5.0)
    };
    let supplier = Some(Cause {
        supplier: true,
        firm: (1, 0),
    });
    let customer = Some(Cause {
        supplier: false,
        firm: (1, 0),
    });
    let cfg = with_news(config(|r| r.firms.names.value = FirmNames::Real));
    let real = economy2::model(&cfg).expect("model").tables.firms[1]
        .name
        .clone();
    // Without a cause the story is as before; with one it ends with the sentence, and a real name is marked.
    let plain = told(&cfg, &item(None)).story;
    let after = told(&cfg, &item(supplier)).story;
    assert!(after.starts_with(&plain) && after.len() > plain.len());
    assert!(after.ends_with(&format!("after its supplier {real} (simulated) failed.")));
    let lost = told(&cfg, &item(customer)).story;
    assert!(lost.ends_with(&format!("after its customer {real} (simulated) failed.")));
    assert_eq!(
        told(&cfg, &item(supplier)).headline,
        told(&cfg, &item(None)).headline
    );
    // Generated names: no real name, no mark.
    let cfg = with_news(config(|r| r.firms.names.value = FirmNames::Generated));
    let after = told(&cfg, &item(supplier)).story;
    assert!(after.contains("after its supplier ") && !after.contains(&real));
    assert!(!after.contains("(simulated)") && !after.contains('{'));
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

/// Seasons with the household shortages of `list`, percent: the shortage items, and those the newspaper printed.
fn shortages(list: &[f64]) -> Vec<(u32, Item)> {
    let cfg = with_news(test_config());
    let mut st = CountryState::new(&cfg, 3);
    for (t, short) in list.iter().enumerate() {
        let mut summary = SeasonSummary::calm(8.0e6);
        summary.delivered_m3[Sector::Household as usize] *= 1.0 - short / 100.0;
        step(&cfg, &mut st, t as u32, &summary, &[], None, None).expect("report");
    }
    let items = &st.news.as_ref().expect("state").items;
    items.iter().map(|i| (i.season, i.clone())).collect()
}

#[test]
fn an_event_that_goes_on_is_not_printed_every_season() {
    let items = shortages(&[12.0, 12.0, 20.0, 21.0, 12.0, 12.0, 12.0, 12.0, 0.0]);
    let printed: Vec<_> = items
        .iter()
        .filter(|i| i.1.printed)
        .map(|i| (i.0, i.1.kind.as_str(), i.1.run))
        .collect();
    // New, worse, a year later, and the end; the seasons between them count for the attention only.
    let shortage = [(0, 1), (2, 3), (6, 7)].map(|(t, run)| (t, "shortage", run));
    assert_eq!(printed[..3], shortage);
    assert_eq!(printed[3..], [(8, "shortage_end", 1)]);
    assert_eq!(items.len(), 9);
    assert_eq!(items[8].1.count, 8);
}

#[test]
fn texts_take_turns() {
    let r = rules();
    for k in &r.kind {
        for (size, goes_on) in [(1.0, false), (50.0, false), (5000.0, false), (50.0, true)] {
            let fits = k.text.iter().filter(|t| t.fits(size, goes_on)).count();
            let mut items: Vec<Item> = Vec::new();
            for _ in 0..2 * fits {
                let text = choose(k, &items, size, goes_on);
                let seen = items.iter().rev().take(fits - 1);
                assert!(k.text[text as usize].fits(size, goes_on));
                assert!(seen.into_iter().all(|i| i.text != text), "{}", k.id);
                items.push(Item {
                    kind: k.id.clone(),
                    text,
                    printed: true,
                    ..item_of(size)
                });
            }
        }
    }
}

/// An insolvency tells its successor, so the newspaper does not print both; a small one is not printed.
#[test]
fn a_failure_names_its_successor() {
    let cfg = with_news(config(|_| ()));
    let failure = rules().kind("failure").cloned().expect("kind");
    assert!(failure.print_from > 0.0 && !rules().kind("entry").expect("kind").prints);
    let next = economy2::model(&cfg).expect("model").firm_name(0, 1).0;
    for text in 0..failure.text.len() {
        let mut item = item_of(30.0);
        (item.kind, item.firm, item.text) = ("failure".into(), Some((0, 0)), text as u32);
        let s = told(&cfg, &item);
        assert!(s.story.contains(&next) && !(s.headline + &s.deck + &s.story).contains('{'));
        assert!(cell(&cfg, &item).is_some());
    }
}
