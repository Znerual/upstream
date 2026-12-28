//! Tests of the explanations on the four-unit campaign of `actions/tests.rs`.

use std::collections::{BTreeMap, BTreeSet};

use upstream_sim::{observe::stations::Location, snapshot::Snapshot, water_balance::UnitWater};

use super::{
    Ctx, Explain, SavedExplain, Words,
    advisors::{self, Condition, Fact, Facts, NAMES, Table},
    balance::{self, ROUNDING, Scope},
    causes::{self, Page, cause},
    fog::Source,
    normals::Normals,
};
use crate::{
    actions::{
        Campaign,
        tests::{campaign_with, campaign_with_fixed_intakes},
    },
    game::Game,
};

const PAGES: [&str; 17] = [
    "approval",
    "shortage",
    "disease",
    "flood",
    "shortage",
    "river",
    "reservoir",
    "wells",
    "spring",
    "flow",
    "use",
    "rain",
    "snow",
    "evap",
    "ground",
    "warming",
    "disease",
];

/// Puts a station of `kind` at `unit`, whatever the research.
fn station(g: &mut Game, kind: &str, unit: usize) {
    g.knowledge
        .network
        .add(kind, Location::Unit(unit), None)
        .unwrap();
}

/// A campaign whose demand outgrows its intakes, after `seasons` seasons.
fn dry(seasons: usize) -> (Campaign, Game) {
    let (mut c, mut g) = campaign_with_fixed_intakes(10.0);
    for _ in 0..seasons {
        c.advance(&mut g).unwrap();
    }
    (c, g)
}

fn all_pages(ctx: &Ctx) -> Vec<Page> {
    let mut ids: BTreeSet<String> = PAGES.iter().map(|s| s.to_string()).collect();
    for u in 0..ctx.campaign.units() {
        ids.extend(PAGES.iter().map(|k| format!("{k}:{u}")));
    }
    ids.iter().filter_map(|id| cause(ctx, id)).collect()
}

fn texts(p: &Page) -> Vec<String> {
    let mut v = vec![
        p.kicker.clone(),
        p.title.clone(),
        p.text.clone(),
        p.rest.clone(),
    ];
    for f in &p.figures {
        v.extend([f.label.clone(), f.value.clone()]);
    }
    for l in &p.links {
        v.extend([l.text.clone(), l.value.clone()]);
    }
    v.extend(p.needs.iter().chain(&p.act).map(|n| n.text.clone()));
    v
}

#[test]
fn every_text_is_in_the_table_and_filled() {
    let (c, mut g) = dry(6);
    for model in [false, true] {
        if model {
            g.knowledge.grant_node("hydrological_model").unwrap();
            station(&mut g, "stream_gauge", 3);
            station(&mut g, "rain_gauge", 0);
        }
        let ctx = Ctx::new(&c, &g).unwrap();
        let pages = all_pages(&ctx);
        assert!(pages.len() > 30, "{} pages", pages.len());
        for p in &pages {
            for t in texts(p) {
                assert!(!t.contains(['{', '}', '[', ']']), "{}: {t}", p.id);
            }
        }
        for year in [false, true] {
            for scope in [Scope::Country, Scope::Above(3), Scope::Unit(2)] {
                let d = balance::diagram(&c, &g, scope, year).unwrap();
                for t in d
                    .water
                    .nodes
                    .iter()
                    .chain(&d.uses.nodes)
                    .map(|n| &n.label)
                    .chain([&d.title, &d.text, &d.missing])
                {
                    assert!(!t.contains(['{', '}', '[', ']']), "{t}");
                }
            }
        }
    }
}

/// Every key written in the sources of the explanations is in the table.
#[test]
fn every_key_of_the_code_is_in_the_table() {
    let keys: BTreeSet<&String> = Words::table().keys().collect();
    let code = [
        include_str!("causes.rs"),
        include_str!("causes/outage.rs"),
        include_str!("causes/prices.rs"),
        include_str!("causes/transport.rs"),
        include_str!("causes/travel.rs"),
        include_str!("balance.rs"),
        include_str!("fog.rs"),
        include_str!("mod.rs"),
    ]
    .concat();
    let mut seen = 0;
    for literal in code.split('"').skip(1).step_by(2) {
        let group = literal.split('.').next().unwrap_or("");
        if ![
            "need",
            "act",
            "figure",
            "link",
            "why",
            "term",
            "usual",
            "source",
            "balance",
            "outage",
            "limit",
            "origin",
            "transport",
            "travel",
            "avalanche",
            "evidence",
        ]
        .contains(&group)
            || literal.split('.').count() != 2
            || literal.contains(['{', ' ', '('])
        {
            continue;
        }
        seen += 1;
        assert!(keys.contains(&literal.to_string()), "{literal}");
    }
    assert!(seen > 60, "{seen}");
}

/// Every link leads to a page, or is an end.
#[test]
fn every_link_leads_to_a_page() {
    let (c, g) = dry(6);
    let ctx = Ctx::new(&c, &g).unwrap();
    for p in all_pages(&ctx) {
        for l in p.links.iter().filter(|l| !l.id.is_empty()) {
            assert!(cause(&ctx, &l.id).is_some(), "{} -> {}", p.id, l.id);
        }
    }
    for id in ["", "flow", "flow:99", "flow:x", "nothing:1"] {
        assert!(cause(&ctx, id).is_none(), "{id}");
    }
}

#[test]
fn a_dry_tap_leads_to_its_source_and_to_the_river_balance() {
    let (c, mut g) = dry(6);
    station(&mut g, "rain_gauge", 0);
    let ctx = Ctx::new(&c, &g).unwrap();
    let root = cause(&ctx, "shortage").expect("demand outgrew the intakes");
    let town = &root.links[0];
    let page = cause(&ctx, &town.id).unwrap();
    // The missing water is split completely.
    let shares: f64 = page.links.iter().filter_map(|l| l.share).sum();
    assert!(
        (shares - 1.0).abs() < 0.03 || !page.rest.is_empty(),
        "{shares}"
    );
    // The books of the supply window give the same shortage.
    let unit: usize = town.id.split_once(':').unwrap().1.parse().unwrap();
    let supply = ctx.outcome.supply.unit(unit).unwrap();
    let claimed: f64 = ctx
        .water
        .uses
        .claims
        .iter()
        .filter(|k| k.unit == unit)
        .map(|k| k.short_m3())
        .sum();
    let books = supply.requested_m3 - supply.delivered_m3;
    assert!(
        (claimed - books).abs() < 1e-6 * supply.requested_m3,
        "{claimed} {books}"
    );
    let source = page
        .links
        .iter()
        .find(|l| !l.id.is_empty())
        .expect("a source");
    let source = cause(&ctx, &source.id).unwrap();
    assert!(!source.links.is_empty());
}

/// The differences of the terms add up to the difference of the flow, for every catchment.
#[test]
fn the_parts_of_the_river_flow_add_up() {
    let (c, g) = dry(5);
    let ctx = Ctx::new(&c, &g).unwrap();
    let usual = ctx.usual.as_ref().expect("normals of the record");
    let reaches = &g.package().reaches;
    for u in 0..4 {
        let mask = ctx.above(u);
        let now = ctx.water.ledger.area(reaches, &mask);
        let then = usual.area(reaches, &mask);
        assert!(now.residual().abs() < ROUNDING * now.inputs());
        assert!(
            then.residual().abs() < ROUNDING * then.inputs(),
            "{}",
            then.residual()
        );
        let sum: f64 = causes::terms_for_test(&now, &then)
            .iter()
            .map(|t| t.2)
            .sum();
        let difference = now.river_out - then.river_out;
        assert!(
            (sum - difference).abs() < 1e-5 * now.inputs(),
            "unit {u}: {sum} {difference}"
        );
    }
}

/// Without stations and research nothing of the hidden state is told.
#[test]
fn what_nobody_measures_is_named_as_unknown() {
    let (c, g) = dry(5);
    let ctx = Ctx::new(&c, &g).unwrap();
    let flow = cause(&ctx, "flow:3").unwrap();
    assert!(!flow.figures[0].source.known(), "{:?}", flow.figures[0]);
    assert!(!flow.needs.is_empty());
    assert!(flow.rest.contains("rain and snow") && flow.rest.contains("evaporation"));
    // Only the records of the water use have a number.
    assert!(flow.links.iter().all(|l| l.source == Source::Books));
    for id in ["rain:3", "snow:3", "evap:3", "ground:3"] {
        let p = cause(&ctx, id).unwrap();
        assert!(p.figures.iter().all(|f| !f.source.known()), "{id}");
        assert!(p.figures.iter().all(|f| f.value == "not known"), "{id}");
        assert!(!p.needs.is_empty(), "{id}");
    }
    let d = balance::diagram(&c, &g, Scope::Above(3), false).unwrap();
    assert!(!d.complete && !d.missing.is_empty() && !d.needs.is_empty());
    assert!(d.water.streams.is_empty() && !d.uses.streams.is_empty());
}

/// With the model and a gauge the page explains the measured flow up to the error of the gauge.
#[test]
fn a_measured_river_is_explained_up_to_the_error_of_its_gauge() {
    let (mut c, mut g) = dry(4);
    g.knowledge.grant_node("hydrological_model").unwrap();
    station(&mut g, "stream_gauge", 3);
    station(&mut g, "rain_gauge", 3);
    c.advance(&mut g).unwrap();
    let ctx = Ctx::new(&c, &g).unwrap();
    let p = cause(&ctx, "flow:3").unwrap();
    assert_eq!(p.figures[0].source, Source::Measured);
    assert!(p.links.len() >= 2);
    assert!(p.needs.is_empty(), "{:?}", p.needs);
    let (q, _) = ctx.fog.flow(3);
    let truth = g.last_truth().unwrap().discharge_m3s[3];
    assert!((q.unwrap() - truth).abs() < 0.3 * truth);
}

#[test]
fn the_diagram_closes_in_every_box() {
    let (c, mut g) = dry(6);
    g.knowledge.grant_node("hydrological_model").unwrap();
    for year in [false, true] {
        for scope in [
            Scope::Country,
            Scope::Above(3),
            Scope::Above(0),
            Scope::Unit(3),
            Scope::Unit(2),
        ] {
            let d = balance::diagram(&c, &g, scope, year).unwrap();
            assert!(d.complete && d.closed, "{scope:?}: {}", d.residual_m3);
            let (inputs, _) = ["rain", "snowfall", "upstream", "abroad"]
                .iter()
                .map(|n| d.water.through(n))
                .fold((0.0, 0.0), |a, b| (a.0 + b.1, a.1));
            for node in ["land", "ground", "rivers"] {
                let (i, o) = d.water.through(node);
                assert!(
                    (i - o).abs() < 1e-5 * inputs,
                    "{scope:?} {year} {node}: {i} {o}"
                );
            }
            for s in &d.water.streams {
                assert!(s.m3 >= 0.0);
                assert!(s.usual_m3.is_some(), "{} {}", s.from, s.to);
            }
            // The uses close as well.
            for n in &d.uses.nodes {
                let (i, o) = d.uses.through(&n.id);
                if i > 0.0 && o > 0.0 {
                    assert!((i - o).abs() < 1e-6 * i.max(o), "{}: {i} {o}", n.id);
                }
            }
            let (into, _) = d.water.through("use");
            let (_, out): (f64, f64) = ["rivers", "wells", "springs"]
                .iter()
                .map(|n| d.uses.through(n))
                .fold((0.0, 0.0), |a, b| (a.0, a.1 + b.1));
            assert!((into - out).abs() < 1e-6 * into.max(1.0), "{into} {out}");
        }
    }
    // A year holds the last four seasons.
    let season = balance::diagram(&c, &g, Scope::Country, false).unwrap();
    let year = balance::diagram(&c, &g, Scope::Country, true).unwrap();
    assert_eq!((season.seasons, year.seasons), (1, 4));
    assert!(year.days > 3 * season.days);
}

/// Rain and outflow measured: their difference closes the one box of the simple diagram.
#[test]
fn rain_and_outflow_alone_give_the_unmeasured_rest() {
    let (mut c, mut g) = dry(3);
    station(&mut g, "stream_gauge", 3);
    station(&mut g, "rain_gauge", 3);
    c.advance(&mut g).unwrap();
    let d = balance::diagram(&c, &g, Scope::Above(3), false).unwrap();
    assert!(!d.complete);
    let (i, o) = d.water.through("land");
    assert!((i - o).abs() < 1e-6 * i, "{i} {o}");
    let hidden: Vec<_> = d
        .water
        .streams
        .iter()
        .filter(|s| !s.source.known())
        .collect();
    assert_eq!(hidden.len(), 1);
    assert!(hidden[0].to == "unmeasured" || hidden[0].from == "unmeasured_in");
}

#[test]
fn the_normals_survive_their_file() {
    let (c, _) = campaign_with(1.0, true);
    let n = &c.explain.normals;
    assert!(n.complete(4));
    assert_eq!(Normals::from_rows(&n.to_rows(), 4).as_ref(), Some(n));
    assert_eq!(Normals::from_rows(&n.to_rows(), 5), None);
    let none = Normals::default();
    assert!(!Normals::from_rows(&none.to_rows(), 4).unwrap().complete(4));
}

#[test]
fn the_explanations_survive_a_save_and_older_saves_load() {
    let (c, g) = dry(5);
    let bytes = rmp_serde::to_vec_named(&c.explain.capture()).unwrap();
    let mut back = Explain::default();
    back.restore(rmp_serde::from_slice::<SavedExplain>(&bytes).unwrap())
        .unwrap();
    assert_eq!(back, c.explain);
    // A save from before: the normals found beside the flood record stay.
    let mut old = Explain::new(c.explain.normals.clone());
    old.restore(SavedExplain::default()).unwrap();
    assert_eq!(old.normals, c.explain.normals);
    assert!(old.advisors.enabled);
    assert!(old.last().is_none());
    drop(g);
}

// ----- advisors -----------------------------------------------------------------------------

fn fact(value: f64, unit: Option<usize>) -> Fact {
    Fact {
        value,
        text: format!("{value}"),
        unit,
    }
}

#[test]
fn the_rules_name_only_facts_that_exist() {
    let t = Table::shared();
    let mut people: BTreeMap<&str, usize> = BTreeMap::new();
    let mut ids = BTreeSet::new();
    let all: Facts = NAMES.iter().map(|n| (*n, fact(1.0, Some(0)))).collect();
    for r in &t.rule {
        assert!(ids.insert(&r.id), "{} twice", r.id);
        *people.entry(&r.who).or_default() += 1;
        for name in r
            .when
            .iter()
            .map(Condition::fact)
            .chain([r.score.fact.as_str()])
            .chain((!r.at.is_empty()).then_some(r.at.as_str()))
        {
            assert!(NAMES.contains(&name), "{}: {name}", r.id);
        }
        // A number in every sentence about a number: each rule names at least one fact.
        assert!(
            r.text.contains('{') || r.id == "hydrologist_blind" || r.id == "hydrologist_model",
            "{}",
            r.id
        );
        let text = super::fill(
            &r.text,
            all.iter()
                .map(|(k, f)| (*k, f.text.as_str()))
                .chain([("place", "here")]),
        );
        assert!(!text.contains('{'), "{}: {text}", r.id);
    }
    assert_eq!(people.len(), 5);
    assert!(people.values().all(|n| *n >= 4), "{people:?}");
    // Every stance on a topic is contradicted by somebody else, except where one person stands alone.
    for topic in [
        "shortage", "rivers", "health", "flood", "money", "reserve", "fields",
    ] {
        let stances: BTreeSet<_> = t
            .rule
            .iter()
            .filter(|r| r.topic == topic)
            .map(|r| (&r.who, &r.stance))
            .collect();
        assert!(stances.len() >= 2, "{topic}");
    }
}

#[test]
fn two_voices_at_most_and_they_contradict() {
    let t = Table::shared();
    let mut facts = Facts::new();
    facts.insert("flood_damage_meur", fact(50.0, Some(2)));
    let mut heard = BTreeMap::new();
    let said = t.unasked(&facts, &heard, 10);
    assert_eq!(said.len(), 2);
    assert_eq!(said[0].topic, said[1].topic);
    assert_ne!(said[0].who, said[1].who);
    assert_eq!(said[0].units, vec![2]);
    assert!(said[0].text.contains("<u2>"));
    // The same rule rests for some seasons.
    for a in &said {
        heard.insert(a.rule.clone(), 10);
    }
    let next = t.unasked(&facts, &heard, 11);
    assert!(next.first().is_none_or(|a| a.rule != said[0].rule));
    let later = t.unasked(&facts, &heard, 10 + t.settings.cooldown_seasons);
    assert_eq!(later[0].rule, said[0].rule);
    // Calm: nobody speaks unasked, and everybody answers when asked.
    assert!(t.unasked(&Facts::new(), &BTreeMap::new(), 1).is_empty());
    let all = t.all(&Facts::new());
    assert_eq!(all.len(), 5);
    assert!(all.iter().all(|a| a.rule.is_empty() && !a.text.is_empty()));
}

/// A river that nobody measures gives no fact, whatever the simulation knows.
#[test]
fn advice_never_uses_the_hidden_state() {
    let (mut c, mut g) = dry(4);
    let names = |c: &Campaign, g: &Game| -> BTreeSet<&'static str> {
        advisors::facts(&Ctx::new(c, g).unwrap())
            .into_keys()
            .collect()
    };
    let before = names(&c, &g);
    for hidden in [
        "river_ratio",
        "river_deficit",
        "rain_ratio",
        "ground_loss_mm",
    ] {
        assert!(!before.contains(hidden), "{hidden}");
    }
    assert!(before.contains("short_share") && before.contains("debt_meur"));
    station(&mut g, "stream_gauge", 3);
    station(&mut g, "rain_gauge", 3);
    g.knowledge.grant_node("hydrological_model").unwrap();
    c.advance(&mut g).unwrap();
    let after = names(&c, &g);
    for known in ["river_ratio", "rain_ratio", "ground_loss_mm"] {
        assert!(after.contains(known), "{known}");
    }
}

#[test]
fn the_advisors_can_be_switched_off() {
    let (mut c, mut g) = dry(0);
    c.explain.advisors.enabled = false;
    for _ in 0..4 {
        c.advance(&mut g).unwrap();
        assert!(c.explain.advisors.said.is_empty());
    }
    assert_eq!(advisors::council(&c, &g).len(), 5);
    c.explain.advisors.enabled = true;
    let mut voices = 0;
    for _ in 0..4 {
        c.advance(&mut g).unwrap();
        assert!(c.explain.advisors.said.len() <= 2);
        voices += c.explain.advisors.said.len();
    }
    assert!(voices > 0);
}

/// The ledger of the game agrees with the report of the season.
#[test]
fn the_ledger_of_the_season_is_the_one_of_the_report() {
    let (mut c, mut g) = dry(3);
    let out = c.advance(&mut g).unwrap();
    let precipitation = out.report.precipitation_mm;
    let w = c.explain.last().unwrap();
    let area: f64 = g.package().reaches.iter().map(|r| r.area_km2).sum();
    let sum: f64 = w.ledger.flows.iter().map(UnitWater::precipitation).sum();
    assert!((sum / (area * 1000.0) - precipitation).abs() < 1e-6 * precipitation);
}

/// The chain of a loss: the season, an industry with a missing delivery, the supplier that stood still.
#[test]
fn a_loss_of_the_economy_names_the_supplier_that_failed() {
    use upstream_game::economy2::{Losses, shock};
    let (c, g) = dry(2);
    let ctx = Ctx::new(&c, &g).unwrap();
    let products: Vec<String> = ["C17", "C18", "G47"].map(String::from).to_vec();
    // Paper of the second state is flooded; the printers of the first miss it.
    let loss = shock::Loss {
        cells: vec![0.0; 6],
        direct_meur: 40.0,
        total_meur: 52.0,
        parts: vec![
            [0.0, 0.0, 0.0, 0.0, 0.0, -3.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, 14.0, 0.0, 0.0, 0.0, 0.0],
            [0.0; shock::CAUSES],
            [40.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 6.0, 0.0, 0.0],
            [0.0; shock::CAUSES],
        ],
        links: [((1, 3), 13.0), ((1, 0), 1.0)].into(),
        imports: [((4, 0), 6.0)].into(),
        ..shock::Loss::default()
    };
    let losses = Losses::new(&loss, 1.0).unwrap();
    let view = |active| causes::LossView {
        products: &products,
        states: vec!["West", "East"],
        losses: &losses,
        active,
        firms: vec![(1, "Papier AG".into(), 9.0)],
    };
    let b = |id| causes::Builder { ctx: &ctx, id };
    let page = b("loss").loss(&view(true)).unwrap();
    assert!(page.text.contains("52") && page.text.contains("40"));
    assert_eq!(page.links[0].id, "loss:3");
    assert_eq!(page.links[0].text, "Paper and cardboard, East");
    assert_eq!(page.links[1].id, "loss:1");
    assert!(b("loss").loss(&view(false)).unwrap().text.len() > page.text.len());
    let printers = b("loss:1").loss_of(&view(true), 1).unwrap();
    assert_eq!(printers.title, "Printing in West");
    assert_eq!(printers.figures.len(), 1);
    assert_eq!(printers.links[0].id, "loss:3");
    assert!(printers.links[0].text.contains("Paper and cardboard, East"));
    // A failed firm among the suppliers is named.
    assert!(printers.links.iter().any(|l| l.text.contains("Papier AG")));
    // Missing imports name their product.
    let shops = b("loss:4").loss_of(&view(true), 4).unwrap();
    let link = shops
        .links
        .iter()
        .find(|l| l.text.starts_with("No imports of: "));
    let link = link.expect("the product of the missing imports");
    assert_eq!(link.text, "No imports of: Paper and cardboard");
    assert!(link.id.is_empty() && link.value.contains("6.0"));
    assert!(
        printers
            .links
            .iter()
            .all(|l| !l.text.starts_with("No imports"))
    );
    let gain = b("loss:0").loss_of(&view(true), 0).unwrap();
    assert!(gain.text.contains("3.0") && gain.links.is_empty());
    assert!(b("loss:5").loss_of(&view(true), 5).is_none());
    for p in [&page, &printers, &gain] {
        let shown = format!("{p:?}");
        assert!(
            !shown.contains(['{', '[']) || !shown.contains("[industry"),
            "{shown}"
        );
    }
    // Without the economic model there is no page.
    assert!(cause(&ctx, "loss").is_none() && cause(&ctx, "loss:1").is_none());
}

/// Closed lines: the costliest first, the parts of the cost, and what is still closed.
#[test]
fn closed_lines_have_a_page_with_their_cost_and_days() {
    use upstream_game::economy2::transport::{
        closures::Cause,
        effect::{SlowedLink, TransportReport},
        graph::Mode,
        view::{ClosureView, LinkView, PlaceView},
    };
    let (c, g) = dry(2);
    let ctx = Ctx::new(&c, &g).unwrap();
    let place = |name| PlaceView {
        id: name,
        name,
        lon: 0.0,
        lat: 0.0,
    };
    let line = |id, mode, cause, days_left, extra_meur| LinkView {
        id,
        mode,
        from: place("West"),
        to: place("East"),
        km: 50.0,
        abroad: false,
        snow: true,
        kt_year: None,
        slowed: Vec::new(),
        works: Vec::new(),
        blocked: Vec::new(),
        closures: vec![ClosureView {
            cause,
            days: 2.4 + days_left,
            days_now: 2.4,
            days_left,
            kt: None,
            extra_meur,
        }],
    };
    let mut links = vec![
        line("a", Mode::Road, Cause::Snow, 0.0, 0.2),
        line("b", Mode::Rail, Cause::DebrisFlow, 9.0, 4.0),
    ];
    let report = TransportReport {
        extra_meur: 4.2,
        ..TransportReport::default()
    };
    let b = causes::Builder {
        ctx: &ctx,
        id: "transport",
    };
    let table = include_str!("../../../../regions/common/transport.toml");
    let rules = upstream_game::economy2::transport::rules::parse(table).unwrap();
    let show = |links: &[LinkView], active| {
        b.transport(&causes::transport::TransportView {
            links: links.to_vec(),
            report: &report,
            lost: 7.0,
            active,
            rules: Some(&rules),
        })
    };
    let page = show(&links, true).unwrap();
    assert!(page.text.contains('2') && page.text.contains("7.0"));
    assert_eq!(
        page.links[0].text,
        "Railway between West and East, cause: debris flow"
    );
    assert_eq!(page.links[0].value, "Days: 3, still closed");
    assert_eq!(page.links[1].value, "Days: 3");
    assert_eq!(page.figures.len(), 2);
    assert!(page.figures[1].value.contains("2.8"));
    assert!(show(&links, false).unwrap().text.len() > page.text.len());
    let first = links[0].clone();
    links.extend((0..8).map(|_| first.clone()));
    assert!(show(&links, true).unwrap().rest.contains('4'));
    assert!(show(&[], true).is_none());
    // Slow lines: a figure for each kind, which add up to their part of the loss.
    let slowed = |cause, extra_meur| SlowedLink {
        link: 0,
        cause,
        days: 2.0,
        speed: 0.9,
        capacity: 0.9,
        extra_meur,
    };
    links.truncate(2);
    links[0].slowed = vec![slowed(Cause::Snow, 3.0)];
    links[1].slowed = vec![slowed(Cause::Heat, 1.0)];
    let slow = TransportReport {
        extra_meur: 4.0,
        delay_meur: 2.0,
        ..TransportReport::default()
    };
    let page = b.transport(&causes::transport::TransportView {
        links: links.clone(),
        report: &slow,
        lost: 7.0,
        active: true,
        rules: None,
    });
    let page = page.unwrap();
    assert!(page.text.contains("5.0"));
    let values: Vec<&str> = page.figures.iter().map(|f| f.value.as_str()).collect();
    assert_eq!(values.len(), 4);
    assert!(values[2].contains("1.5") && values[3].contains("0.5"));
    // Snow that slows a line or blocks it for hours is no closure, and the page says what its rules rest on.
    let mut slow = line("c", Mode::Rail, Cause::Snow, 0.0, 0.1);
    slow.blocked = std::mem::take(&mut slow.closures);
    slow.slowed.push(SlowedLink {
        link: 0,
        cause: Cause::Snow,
        days: 11.2,
        speed: 0.94,
        capacity: 0.9,
        extra_meur: 0.3,
    });
    let page = show(&[slow], true).unwrap();
    assert!(page.text.starts_with("No line was closed") && page.text.contains("some hours"));
    assert_eq!(page.links.len(), 1);
    assert!(page.links[0].text.ends_with("cause: snow"));
    assert_eq!(page.links[0].value, "Days: 12, speed 94 %, capacity 90 %");
    let evidence: Vec<&str> = page.evidence.iter().map(|e| e.1.as_str()).collect();
    let trains = "measured on freight trains in Finland";
    assert_eq!(evidence, ["estimated", trains, "estimated"]);
    assert!(page.evidence[2].0.contains("15 cm"));
    // Without the links in the game there is no page.
    assert!(cause(&ctx, "transport").is_none());
}

/// The travel against a year ago: the largest cause first, parts with their sign, and what the rules rest on.
#[test]
fn the_travel_of_a_year_has_a_page_with_its_causes() {
    use upstream_game::economy2::passengers::{rules, view::Change};
    let (c, g) = dry(2);
    let ctx = Ctx::new(&c, &g).unwrap();
    let b = causes::Builder {
        ctx: &ctx,
        id: "travel",
    };
    let rules = rules::parse(include_str!("../../../../regions/common/passengers.toml")).unwrap();
    let change = Change {
        now: [22.0, 3.2, 3.0],
        before: [21.8, 3.3, 3.0],
        income: [0.3, 0.02, 0.01],
        prices: [-0.1, -0.12, -0.01],
        ..Change::default()
    };
    let page = b.travel(&change, &rules);
    assert!(page.text.contains("28.2") && page.text.contains("+0.4 %"));
    // Known failures of the model stand on the page.
    assert!(page.text.contains("8.7 %") && page.text.contains("9.5 %"));
    assert!(page.figures[1].value.contains("3.20") && page.figures[1].value.contains("3.30"));
    assert_eq!(page.links.len(), 5);
    assert_eq!(
        page.links[0].text,
        "Income: car +300, railway +20, other +10"
    );
    assert_eq!(page.links[0].value, "+330 million km");
    assert_eq!(page.links[0].share, Some(1.0));
    assert!(page.links[1].share.unwrap() < -0.6);
    let evidence: Vec<&str> = page.evidence.iter().map(|e| e.1.as_str()).collect();
    assert_eq!(
        evidence[..3],
        ["set for the game", "estimated", "estimated"]
    );
    // The national ticket is a cause only with its switch, and the page says that its effect is not proven.
    let mut on = rules;
    on.tickets.enabled = true;
    let page = b.travel(&change, &on);
    assert_eq!(
        (page.links.len(), page.evidence.len()),
        (6, evidence.len() + 1)
    );
    let texts = page.links.iter().map(|l| l.text.as_str());
    let not_proven = |t: &&str| t.contains("does not prove an effect");
    assert_eq!(texts.filter(not_proven).count(), 1);
    on.state_tickets.enabled = true;
    let page = b.travel(&change, &on);
    assert_eq!(
        (page.links.len(), page.evidence.len()),
        (7, evidence.len() + 2)
    );
    // Without the coupling there is no page.
    assert!(cause(&ctx, "travel").is_none());
}

/// The page of the national ticket: ranges for what the record leaves open, the failed and the passed test, and the mark of a very cheap ticket.
#[test]
fn the_national_ticket_has_a_page_with_ranges() {
    use upstream_game::economy2::passengers::{rules, tickets::TicketReport};
    let (c, g) = dry(2);
    let ctx = Ctx::new(&c, &g).unwrap();
    let b = causes::Builder {
        ctx: &ctx,
        id: "ticket",
    };
    let rules = rules::parse(include_str!("../../../../regions/common/passengers.toml")).unwrap();
    let mut t = TicketReport {
        price: Some(885.0),
        holders: [140.2, 101.0],
        km: [0.74, 0.1],
        rail_gained: [0.0, 0.5532],
        car_avoided: [0.0, 0.1874],
        ..TicketReport::default()
    };
    let page = b.ticket(&t, &rules, 885.0);
    assert_eq!(page.links[1].value, "0 to 550 million km");
    assert_eq!(page.links[2].value, "0 to 190 million km");
    assert!(page.figures[0].value.starts_with("885 EUR"));
    assert!(page.text.contains("not proven") && page.text.contains("abroad failed"));
    // What stands behind the holders.
    assert!(page.figures[3].value == "Counted" && page.figures.len() == 4);
    use upstream_game::economy2::passengers::holders::Basis;
    let mut own = t.clone();
    (own.basis, own.recorded) = (Basis::Response, 300.0);
    assert!(
        b.ticket(&own, &rules, 885.0).figures[4]
            .value
            .contains("300")
    );
    (own.basis, own.range) = (Basis::Range, Some([90.4, 361.6]));
    let drawn = b.ticket(&own, &rules, 885.0);
    assert!(drawn.figures[3].value.contains("90 to 362"));
    assert!(!page.text.contains("less than 885 EUR"));
    assert!(texts(&page).iter().all(|x| !x.contains(['{', '['])));
    (t.price, t.beyond_evidence) = (Some(200.0), true);
    assert!(
        b.ticket(&t, &rules, 885.0)
            .text
            .contains("less than 885 EUR")
    );
    t.price = None;
    assert!(
        b.ticket(&t, &rules, 885.0).figures[0]
            .value
            .contains("repealed")
    );
    // Without the model there is no page.
    assert!(cause(&ctx, "ticket").is_none());
    // The tickets of the states: the largest first, the test of the range and the mark of a cheap one.
    use upstream_game::economy2::passengers::state_tickets::StateTicketReport;
    let small = StateTicketReport {
        holders: 60.0,
        national: 10.0,
        price: Some(400.0),
        ..Default::default()
    };
    let large = StateTicketReport {
        holders: 800.0,
        ..small.clone()
    };
    let rows = || vec![("Small".to_string(), &small), ("Large".to_string(), &large)];
    let page = b.state_tickets(rows(), &rules, 284.8);
    assert_eq!(
        (page.links.len(), page.links[0].text.as_str()),
        (2, "Large")
    );
    assert!(page.figures[0].value.contains("860") && page.figures[1].value.contains("20"));
    assert!(page.text.contains("One case is too few") && page.text.contains("just outside"));
    assert!(!page.text.contains("below 285 EUR"));
    let cheap = StateTicketReport {
        beyond_evidence: true,
        ..small.clone()
    };
    let marked = b.state_tickets(vec![("Cheap".to_string(), &cheap)], &rules, 284.8);
    assert!(marked.text.contains("below 285 EUR"));
    assert!(cause(&ctx, "state_tickets").is_none());
}

/// A season with danger level 4: the day with most regions at it, the reasons, and that it is no official bulletin.
#[test]
fn a_level_4_day_says_what_stands_behind_it() {
    use crate::avalanche_game::SeasonDanger;
    let (c, mut g) = dry(2);
    let ctx = Ctx::new(&c, &g).unwrap();
    let names: Vec<String> = (0..9).map(|r| format!("Region {r}")).collect();
    // Packed: problem 1 (new snow), band, aspect, then snowfall of one and three days in tenths of a mm.
    let reason = |snow: i16| [1, 2, 0, 50, 10 * snow, 0, 0, 0, 0, 0, 0];
    let mut danger = SeasonDanger {
        start: Some(crate::calendar::Date::new(2030, 12, 1)),
        levels: vec![vec![3; 9]; 40],
        reasons: vec![(0..9).map(|r| reason(20 + r)).collect(); 40],
        ..SeasonDanger::default()
    };
    let b = causes::Builder {
        ctx: &ctx,
        id: "avalanche",
    };
    assert!(b.avalanche(&danger, &names).is_none(), "no level 4");
    danger.levels[10][1] = 4;
    danger.levels[20] = vec![4, 4, 4, 4, 4, 4, 4, 4, 2];
    danger.levels[21] = vec![4, 4, 4, 4, 4, 4, 4, 4, 2];
    let page = b.avalanche(&danger, &names).unwrap();
    assert!(page.text.contains("2030-12-21") && page.text.contains("8 of 9"));
    assert!(page.text.contains("not an official") && page.text.contains("56 %"));
    assert!(page.text.contains("closes no road") && !page.text.contains("snow model"));
    assert_eq!(page.figures[0].value, "3");
    // Most new snow first.
    assert_eq!(page.links.len(), 6);
    assert_eq!(page.links[0].text, "Region 7");
    assert!(page.links[0].value.contains("27 mm"));
    assert_eq!(page.links[0].open, "danger:7:20");
    assert!(page.rest.contains('2'));
    // Without the model there is no page.
    assert!(cause(&ctx, "avalanche").is_none());
    // With the switch `release` avalanches close lines, and the page no longer says that nothing does.
    g.avalanche_release = Some(crate::game::tests::avalanche_release());
    let ctx = Ctx::new(&c, &g).unwrap();
    let b = causes::Builder {
        ctx: &ctx,
        id: "avalanche",
    };
    let page = b.avalanche(&danger, &names).unwrap();
    assert!(
        page.text
            .contains("avalanches of the same snow model can close roads")
    );
    assert!(page.text.contains("not an official") && page.text.contains("56 %"));
    assert!(!page.text.contains("closes no road"));
    // With the switch `damage` avalanches damage works from level 3 on, with or without closures.
    g.avalanche_damage = Some(crate::game::tests::avalanche_damage());
    let rule = include_str!("../../../../regions/common/avalanche.toml");
    assert!(rule.contains("least_level = 3"));
    for release in [true, false] {
        if !release {
            g.avalanche_release = None;
        }
        let ctx = Ctx::new(&c, &g).unwrap();
        let b = causes::Builder {
            ctx: &ctx,
            id: "avalanche",
        };
        let text = b.avalanche(&danger, &names).unwrap().text;
        assert!(text.contains("From level 3 on") && text.contains("56 %"));
        assert!(!text.contains("causes no damage") && !text.contains("rules of its own"));
        assert_eq!(text.contains("closes no road"), !release);
        assert_eq!(text.contains("same snow model can close"), release);
    }
}

/// Why a work costs more than at the prices of 2020: its parts, then the wages behind them, with the level of earlier years.
#[test]
fn the_price_of_a_work_leads_to_the_wages() {
    use upstream_game::economy2::{
        costs::{CostYear, WaterCosts},
        work_costs::WorkPrices,
    };
    let (c, g) = dry(2);
    let ctx = Ctx::new(&c, &g).unwrap();
    let cfg = c.config();
    let find = |id: &str| cfg.projects.iter().position(|p| p.id == id).unwrap();
    let k = find("treatment_plant");
    let years = [2028, 2030, 2040].map(|year| CostYear {
        year,
        building: 1.0 + f64::from(year - 2028) / 100.0,
        operation: 1.0,
    });
    let view = causes::prices::PriceView {
        prices: WorkPrices {
            rules: &cfg.economy2.as_ref().unwrap().rules.work_costs,
            now: WaterCosts {
                labour: 1.3,
                construction: 1.2,
                materials: 0.9,
                operation: 1.1,
                offices: 1.2,
            },
            electricity: 1.5,
        },
        works: vec![(k, &cfg.projects[k])],
        trend: 1.25,
        years: &years,
    };
    let b = |id| causes::Builder { ctx: &ctx, id };
    let all = b("prices").prices(&view);
    let values: Vec<_> = all.figures.iter().map(|f| f.value.as_str()).collect();
    assert_eq!(
        values,
        ["+30 %", "+20 %", "-10 %", "+50 %", "+10 %", "+2 %", "+12 %"]
    );
    assert_eq!(all.links[2].id, format!("price:{k}"));
    // Productivity raised the building price, the swing of the prices took a part back.
    assert!(all.links[0].share > Some(0.5) && all.links[1].share < Some(0.0));
    let plant = b("price").price_of(&view, &cfg.projects[k]);
    assert!(plant.title.contains("treatment plant"));
    // Half building work, half machines; electricity is 15 % of the operation, 5 of 8 % of the running cost.
    assert_eq!(plant.figures[0].value, "+5 %");
    assert_eq!(plant.figures[1].value, "+14 %");
    let values: Vec<_> = plant.links.iter().map(|l| l.value.as_str()).collect();
    assert_eq!(values, ["+20 %", "-10 %", "+10 %", "+50 %"]);
    assert_eq!(plant.links[0].id, "prices");
    assert_eq!(plant.links[3].open, "window:energy");
    for page in [&all, &plant] {
        for t in texts(page) {
            assert!(!t.is_empty() || page.rest.is_empty());
            assert!(!t.contains(['{', '}', '[', ']']), "{t}");
        }
    }
    // Without the model a work costs what the table says.
    assert!(cause(&ctx, "prices").is_none() && cause(&ctx, "price:0").is_none());
}
