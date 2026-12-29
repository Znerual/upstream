//! Tests of the elections of the game by the voter model, with the tables of the repository.

use super::coupling::{self, Held, National, OWN};
use super::founding::{self, Choice};
use super::persons::{self, ALLOWED, INVENTED, Office, Part};
use super::*;
use crate::data::test_config;
use crate::politics::{self, Offer, PLAYER, Role, chamber, formation, office};
use crate::summary::SeasonSummary;
use crate::turn::{Decisions, Event, TurnResult, resolve_turn};

fn config() -> Config {
    let mut cfg = test_config();
    let v = cfg.voters.as_mut().expect("voters.toml");
    v.country.coupling.elections = true;
    cfg
}

/// A campaign from the spring of `year` with the approval of every group at `approval`.
fn campaign(cfg: &Config, year: i32, approval: f64, seed: u64, choice: &Choice) -> CountryState {
    let mut st = CountryState::new(cfg, seed);
    st.season = (year - st.start_year) as u32 * SEASONS_PER_YEAR;
    st.political_capital = 100.0;
    st.groups.iter_mut().for_each(|g| g.approval = approval);
    politics::start(cfg, &mut st, seed);
    coupling::begin(cfg, &mut st, seed, choice).expect("a start");
    st
}

/// The next `n` national elections without the rest of the game: approval and output stay.
fn elections(
    cfg: &Config,
    st: &mut CountryState,
    n: usize,
    approval: f64,
) -> Vec<(National, Held)> {
    let mut out = Vec::new();
    while out.len() < n {
        let ended = st.season;
        let mut r = coupling::step(cfg, st, ended, None).expect("the coupling");
        st.season += 1;
        if st.season >= st.next_election_season {
            let x = coupling::national(cfg, st, ended, approval, &mut r).expect("an election");
            st.next_election_season = st.season + 20;
            formation::after(cfg, st, &x, 0.0, &mut Vec::new());
            out.push((x, r.held.last().expect("the result").clone()));
        }
    }
    out
}

fn play(cfg: &Config, st: &CountryState, seasons: u32) -> Vec<TurnResult> {
    let mut out: Vec<TurnResult> = Vec::new();
    for _ in 0..seasons {
        let now = out.last().map_or(st, |r| &r.state);
        let s = SeasonSummary::calm(9.0e6);
        out.push(resolve_turn(cfg, now, &s, &Decisions::default()));
    }
    out
}

const CHOICES: usize = 4;
fn choice(k: usize) -> Choice {
    match k % CHOICES {
        0 => Choice::Government,
        1 => Choice::Party("nat".into()),
        2 => Choice::Split {
            origin: "eco".into(),
            name: "Klares Wasser".into(),
        },
        _ => Choice::Outside {
            name: "Klares Wasser".into(),
        },
    }
}

/// Off by default, and a campaign without the state keeps the draw whatever the switch says.
#[test]
fn a_state_without_the_field_keeps_the_draw_whatever_the_switch_says() {
    // Off in the tables of Austria by decision of the owner (section 21).
    assert!(!coupling::offered(&test_config()));
    let (mut off, on) = (test_config(), config());
    off.voters.as_mut().unwrap().country.coupling.elections = false;
    assert!(!coupling::offered(&off) && coupling::offered(&on));
    let mut st = CountryState::new(&off, 5);
    politics::start(&off, &mut st, 5);
    let (a, b) = (play(&off, &st, 40), play(&on, &st, 40));
    for (a, b) in a.iter().zip(&b) {
        assert!(a.elections.is_none() && b.elections.is_none());
        assert!(a.state.elections.is_none());
        assert_eq!((&a.state, &a.events), (&b.state, &b.events));
    }
    let bytes = rmp_serde::to_vec_named(&a[3].state).expect("save");
    let name = |n: &[u8]| bytes.windows(n.len()).any(|w| w == n);
    assert!(!name(b"elections"), "the field is not in the save");
}

/// The weather and the other events of a campaign stay the same: the main stream gives the same numbers.
#[test]
fn the_main_stream_is_not_shifted() {
    let cfg = config();
    let with = campaign(&cfg, 1990, 50.0, 3, &Choice::Government);
    let mut without = with.clone();
    without.elections = None;
    let (a, b) = (play(&cfg, &with, 24), play(&cfg, &without, 24));
    assert!(
        a.iter()
            .any(|r| r.elections.as_ref().is_some_and(|e| !e.held.is_empty()))
    );
    for (a, b) in a.iter().zip(&b).take(3) {
        assert_eq!(a.state.rng, b.state.rng);
    }
}

#[test]
fn a_resumed_campaign_is_the_same() {
    let cfg = config();
    for k in 0..CHOICES {
        let st = campaign(&cfg, 2023, 50.0, 11, &choice(k));
        let long = play(&cfg, &st, 40);
        let bytes = rmp_serde::to_vec_named(&long[9].state).expect("save");
        let loaded: CountryState = rmp_serde::from_slice(&bytes).expect("load");
        assert_eq!(loaded, long[9].state);
        for (a, b) in play(&cfg, &loaded, 30).iter().zip(&long[10..]) {
            assert_eq!(
                (&a.state, &a.elections, &a.events),
                (&b.state, &b.elections, &b.events)
            );
        }
    }
}

/// Shares add up to one, seats to the chamber, and only lists above the threshold have any.
#[test]
fn shares_and_seats_follow_the_rules() {
    let cfg = config();
    let v = cfg.voters.as_ref().unwrap();
    for seed in 0..40 {
        for (k, year) in [(0, 1962), (1, 1995), (2, 2023), (3, 2023)] {
            let mut st = campaign(&cfg, year, 50.0, seed, &choice(k));
            let all: u32 = st.politics.seats.iter().map(|s| s.1).sum();
            assert_eq!(all, chamber(cfg.politics.as_ref().unwrap(), &st).0);
            elections(&cfg, &mut st, 6, 50.0);
            let s = st.elections.as_ref().unwrap();
            for h in &s.held {
                assert!((h.result.iter().sum::<f64>() - 1.0).abs() < 1e-9);
                assert!((h.expected.iter().sum::<f64>() - 1.0).abs() < 0.05);
                let a = &v.areas[h.area];
                let total: u32 = h.seats.iter().sum();
                assert_eq!(total, a.seats_in(h.at.div_euclid(4)), "seed {seed} {h:?}");
                assert_eq!(h.seats[model::N - 1], 0);
                for (seats, share) in h.seats.iter().zip(&h.result) {
                    assert!(*seats == 0 || share * 100.0 >= a.threshold - 1e-9);
                }
            }
            let seats: u32 = st.politics.seats.iter().map(|s| s.1).sum();
            assert_eq!(seats, s.chamber);
        }
    }
}

#[test]
fn the_seats_of_1970_and_1971() {
    let a = &config().voters.unwrap().areas[0];
    assert_eq!(
        (a.seats_in(1970), a.seats_in(1971), a.seats_in(2030)),
        (165, 183, 183)
    );
}

/// The start is that of the record, and every role is consistent with it.
#[test]
fn the_start_continues_the_record() {
    let cfg = config();
    let of = |year, c: Choice| campaign(&cfg, year, 50.0, 1, &c);
    let st = of(2023, Choice::Government);
    assert_eq!(
        (st.politics.role, &st.politics.camps[..]),
        (Role::Coalition, &["eco".to_string()][..])
    );
    assert!(st.opposition_since.is_none());
    let seats = |st: &CountryState, id: &str| st.politics.seats_of(id);
    // 2019: 71 seats of the OeVP, 40, 31, 26, 15.
    assert_eq!(
        [PLAYER, "soc", "nat", "eco", "lib"].map(|c| seats(&st, c)),
        [71, 40, 31, 26, 15]
    );
    let green = of(2023, Choice::Party("eco".into()));
    assert_eq!(
        (green.politics.role, green.politics.seats_of("chr")),
        (Role::Junior, 71)
    );
    let blue = of(2023, Choice::Party("nat".into()));
    assert_eq!(blue.politics.role, Role::Opposition);
    assert!(blue.in_opposition() && !blue.politics.bills.is_empty());
    // Autumn 2024, five years after 2019.
    let next = coupling::at(&st, st.next_election_season);
    assert_eq!(next, quarter((2024, 9)));
    // 1970: the SPOe governs alone without a majority.
    let st = of(1971, Choice::Government);
    assert_eq!(
        (st.elections.as_ref().unwrap().party, st.politics.role),
        (0, Role::Minority)
    );
}

#[test]
fn a_new_party_needs_a_name_of_its_own_and_an_origin_with_seats() {
    let cfg = config();
    let mut st = CountryState::new(&cfg, 1);
    st.season = 73 * 4;
    politics::start(&cfg, &mut st, 1);
    let mut no = |c: Choice| coupling::begin(&cfg, &mut st, 1, &c).unwrap_err();
    let outside = |name: &str| Choice::Outside { name: name.into() };
    assert!(no(outside("  ")).contains("needs a name"));
    assert!(no(outside("neos")).contains("real party"));
    assert!(no(outside(&"x".repeat(31))).contains("letters"));
    assert!(no(Choice::Party("com".into())).contains("no seats"));
}

/// The rule for splits is that of the table, and the player's split has no bonus.
#[test]
fn the_split_rule_fits_the_record() {
    let cfg = config();
    let t = cfg.voters.as_ref().unwrap().coupling.as_ref().unwrap();
    assert!(t.splits.len() >= 10);
    let r = founding::fit(&t.splits);
    assert_eq!(r, t.split);
    // The line goes through the means: the residuals add up to zero, also weighted by the deputies.
    let e: Vec<(f64, f64)> = t
        .splits
        .iter()
        .map(|s| (s.deputies, s.ratio.ln() - r.constant - r.slope * s.deputies))
        .collect();
    assert!(e.iter().map(|e| e.1).sum::<f64>().abs() < 1e-9);
    assert!(e.iter().map(|e| e.0 * e.1).sum::<f64>().abs() < 1e-9);
    assert!(r.slope > 0.0 && r.deputies.iter().all(|d| *d < 0.5));
}

/// Shares of first results above 4 percent: a party from outside almost never, a split of the largest party sometimes.
#[test]
fn founding_a_party_is_very_hard() {
    let cfg = config();
    let n = 400;
    let entered = |c: &Choice| {
        let hits = (0..n).filter(|seed| {
            let mut st = campaign(&cfg, 2023, 50.0, *seed, c);
            assert_eq!(st.politics.role, Role::Opposition);
            let r = elections(&cfg, &mut st, 1, 50.0).remove(0).1;
            r.seats[OWN] > 0
        });
        hits.count() as f64 / n as f64
    };
    let outside = entered(&choice(3));
    assert!((0.0..0.05).contains(&outside), "{outside}");
    let split = entered(&Choice::Split {
        origin: "chr".into(),
        name: "Klares Wasser".into(),
    });
    assert!(
        (0.1..0.6).contains(&split) && split > 4.0 * outside,
        "{split}"
    );
}

/// A split takes deputies from its origin at once and voters at the election, more than from the others.
#[test]
fn a_split_costs_its_origin() {
    let cfg = config();
    let split = |origin: &str| Choice::Split {
        origin: origin.into(),
        name: "Klares Wasser".into(),
    };
    let (mut origin, mut other) = (0.0, 0.0);
    for seed in 0..150 {
        let mut a = campaign(&cfg, 2023, 50.0, seed, &split("chr"));
        assert_eq!(a.politics.seats_of("chr") + a.politics.seats_of(PLAYER), 71);
        assert!(a.politics.seats_of(PLAYER) >= 1);
        let r = elections(&cfg, &mut a, 1, 50.0).remove(0).1;
        let loss = |i: usize| 1.0 - r.result[i] / r.before[i];
        origin += loss(1) / 150.0;
        other += loss(0) / 150.0;
    }
    assert!(origin > other + 0.02, "{origin} {other}");
}

/// The water policy explains little: at an approval of 0 or 100 at most 2.5 points of a party with 30 percent, nothing at 50.
#[test]
fn the_water_policy_is_a_small_cause() {
    let cfg = config();
    let t = cfg.voters.as_ref().unwrap().coupling.as_ref().unwrap();
    assert_eq!(coupling::water(t, 50.0), 0.0);
    for (approval, sign) in [(0.0, -1.0), (100.0, 1.0), (50.0, 0.0)] {
        for seed in 0..20 {
            let mut st = campaign(&cfg, 2023, approval, seed, &Choice::Government);
            let h = elections(&cfg, &mut st, 1, approval).remove(0).1;
            assert!(h.water.abs() <= 2.6, "{}", h.water);
            assert!(h.water * sign >= 0.0 && (sign != 0.0 || h.water.abs() < 1e-9));
        }
    }
}

/// With a water policy that nobody minds the results of many campaigns lie in the fan as often as they should.
#[test]
fn a_passive_campaign_follows_the_fan() {
    let cfg = config();
    let n = 200;
    let fan = coupling::outlook(&cfg, &campaign(&cfg, 2023, 50.0, 0, &Choice::Government)).unwrap();
    let (mut inside, mut all, mut leads) = (0, 0, 0);
    for seed in 0..n {
        let mut st = campaign(&cfg, 2023, 50.0, 1000 + seed, &Choice::Government);
        let (x, h) = elections(&cfg, &mut st, 1, 50.0).remove(0);
        leads += usize::from(x.leads);
        for r in fan.lists.iter().filter(|r| r.camp < model::JUDGED) {
            all += 1;
            inside += usize::from((r.p10..=r.p90).contains(&h.result[r.camp]));
        }
    }
    let share = inside as f64 / all as f64;
    assert!((0.72..0.88).contains(&share), "{share}");
    let lead = leads as f64 / n as f64;
    assert!((lead - fan.lead).abs() < 0.12, "{lead} {}", fan.lead);
}

/// A government of real parties has a majority where the seats allow one, names no party twice, and an offer can be taken.
#[test]
fn governments_and_offers_are_consistent() {
    let cfg = config();
    let t = cfg.politics.as_ref().unwrap();
    let (mut pairs, mut junior) = (0, 0);
    for seed in 0..60 {
        let mut st = campaign(&cfg, 2023, 50.0, seed, &choice(seed as usize % 2));
        for _ in 0..4 {
            elections(&cfg, &mut st, 1, 50.0);
            let (_, majority) = chamber(t, &st);
            let p = st.politics.clone();
            let own = p.seats_of(PLAYER);
            if p.role == Role::Opposition {
                assert!(p.government_seats() >= majority || own > 0);
            }
            for o in &p.offers {
                let all = formation::members(o);
                let sum: u32 = all.iter().map(|c| p.seats_of(c)).sum();
                assert_eq!(o.seats, own + sum);
                assert!(o.junior || o.seats >= majority);
                pairs += usize::from(!o.junior && all.len() == 2);
                junior += usize::from(o.junior);
                for d in o.promises.iter().filter(|d| !d.veto && !d.kind.cuts()) {
                    assert!(!o.promises.iter().any(|v| v.veto && v.law == d.law));
                }
            }
            if let Some(Offer { camp, junior, .. }) = p.offers.first().cloned() {
                politics::coalition::accept(&cfg, &mut st, &camp).expect("an offer");
                let wanted = if junior {
                    Role::Junior
                } else {
                    Role::Coalition
                };
                assert_eq!(st.politics.role, wanted);
                let g = coupling::government(&st, st.elections.as_ref().unwrap());
                assert_eq!(g.head == st.elections.as_ref().unwrap().party, !junior);
            }
        }
    }
    assert!(pairs > 0 && junior > 0, "{pairs} {junior}");
}

/// The first round is a distribution, a second round exists only without a majority in the first, and nobody has more than two terms.
#[test]
fn the_president_is_elected_in_two_rounds() {
    let cfg = config();
    let mut second = 0;
    for seed in 0..60 {
        let mut st = campaign(&cfg, 2023, 50.0, seed, &Choice::Government);
        let s = st.elections.as_ref().unwrap().president.clone().unwrap();
        let now = s.sitting.unwrap();
        assert_eq!((now.camp, now.terms, now.name.is_some()), (3, 2, true));
        elections(&cfg, &mut st, 8, 50.0);
        let all = &st.elections.as_ref().unwrap().presidents;
        assert!(all.len() >= 5 && all[0].at == 2028 * 4 + 1);
        assert!(
            all[0].entries.iter().all(|e| !e.sitting),
            "two terms at most"
        );
        let mut row = 0;
        for h in all {
            assert!((h.entries.iter().map(|e| e.first).sum::<f64>() - 1.0).abs() < 1e-9);
            let w = &h.entries[0];
            match w.second {
                Some(x) => {
                    assert!(x >= 0.5 && (x + h.entries[1].second.unwrap() - 1.0).abs() < 1e-9)
                }
                None => assert!(w.first > 0.5),
            }
            second += usize::from(w.second.is_some());
            row = if w.sitting { row + 1 } else { 1 };
            assert!(
                row <= 2 && h.name.is_none(),
                "the record has no candidate after 2022"
            );
        }
    }
    assert!(second > 0);
}

/// A person is named for the years of the record and up to the next regular election after it.
/// Section 14: no term that the game invents, and none after the end of the record, carries the name of a real person.
#[test]
fn a_president_has_a_name_only_for_a_term_of_the_record() {
    let cfg = config();
    let v = cfg.voters.as_ref().unwrap();
    let (mut named, mut nameless) = (0, 0);
    for seed in 0..40 {
        let mut st = campaign(&cfg, 1950, 50.0, seed, &Choice::Government);
        elections(&cfg, &mut st, 24, 50.0);
        for h in &st.elections.as_ref().unwrap().presidents {
            let year = h.at.div_euclid(4);
            let Some(name) = &h.name else {
                nameless += 1;
                continue;
            };
            named += 1;
            assert!(year <= 2022);
            let mut of = v
                .candidates
                .iter()
                .filter(|c| c.year == year)
                .collect::<Vec<_>>();
            of.sort_by(|a, b| {
                (b.second, b.first)
                    .partial_cmp(&(a.second, a.first))
                    .unwrap()
            });
            assert_eq!(&of[0].name, name, "{year}");
        }
    }
    assert!(named > 0 && nameless > 0);
}

/// The causes of a result add up to the change of every list, also with a new party and with a campaign out of office.
#[test]
fn the_causes_add_up_to_the_result() {
    let cfg = config();
    for k in 0..4 {
        let mut st = campaign(&cfg, 1995, 70.0, k, &choice(k as usize));
        elections(&cfg, &mut st, 4, 70.0);
        let s = st.elections.as_ref().unwrap();
        for h in s.held.iter().filter(|h| h.area == 0) {
            assert_eq!(h.causes.len(), coupling::CAUSES);
            for i in 0..coupling::LISTS {
                let sum: f64 = h.causes.iter().map(|c| c[i]).sum();
                assert!((sum - (h.result[i] - h.before[i])).abs() < 1e-12);
            }
            assert!((100.0 * h.causes[4][s.party] - h.water).abs() < 1e-9);
        }
        assert!(s.held.iter().any(|h| h.area > 0 && h.causes.is_empty()));
    }
}

#[test]
fn persons_are_those_of_the_record() {
    let cfg = config();
    let v = cfg.voters.as_ref().unwrap();
    let name = |o, at| persons::holder(v, o, at).map(|p| p.name.as_str());
    assert_eq!(name(Office::Leader(0), (1975, 10)), Some("Bruno Kreisky"));
    assert_eq!(name(Office::Leader(3), (1983, 4)), None);
    assert_eq!(name(Office::Chancellor, (1985, 1)), Some("Fred Sinowatz"));
    assert_eq!(
        name(Office::President, (2023, 1)),
        Some("Alexander Van der Bellen")
    );
    assert_eq!(name(Office::Leader(1), (2060, 1)), None);
    assert_eq!(name(Office::Leader(6), (2020, 1)), None);
    let all = &v.coupling.as_ref().unwrap().persons;
    assert!(all.len() > 80);
    assert!(
        all.iter()
            .all(|p| !p.source.is_empty() && p.to.is_none_or(|t| t >= p.from))
    );
}

/// Rule 3 of section 14: no sentence of an invented event can take the name of a person.
#[test]
fn an_invented_event_never_names_a_person() {
    let cfg = config();
    let v = cfg.voters.as_ref().unwrap();
    for (key, text) in INVENTED {
        for part in text.split('{').skip(1) {
            let name = part.split('}').next().unwrap();
            assert!(ALLOWED.contains(&name), "{key} takes {name}");
        }
    }
    for word in [
        "leader",
        "chancellor",
        "president",
        "person",
        "candidate",
        "holder",
        "deputy",
    ] {
        assert!(!ALLOWED.contains(&word));
    }
    // Neither do the tables of the other texts of the game: the invented news, the camps, the world events of the rules.
    let table = &v.coupling.as_ref().unwrap().persons;
    let mut names: Vec<String> = table.iter().map(|p| p.name.clone()).collect();
    names.extend(v.candidates.iter().map(|c| c.name.clone()));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions/common");
    for file in ["news.toml", "politics.toml", "groups.toml", "policies.toml"] {
        let text = std::fs::read_to_string(root.join(file)).expect("a table");
        for n in &names {
            assert!(!text.contains(n.as_str()), "{file} names {n}");
        }
    }
    // Nor does the name of the new party.
    for (name, stands) in [
        ("Liste Kickl", false),
        ("KREISKY-Partei", false),
        ("fpö", false),
        ("Klimaliste", true),
        ("Klares Wasser", true),
    ] {
        let c = Choice::Outside { name: name.into() };
        assert_eq!(c.check(v).is_ok(), stands, "{name}");
    }
    let s = persons::invented(
        "split",
        &[
            ("count", Part::Count(5)),
            ("party", Part::Party("FPÖ")),
            ("list", Part::Party("X")),
        ],
    );
    assert_eq!(s, "5 deputies leave FPÖ and found a new party, X.");
}

/// The events of the turn tell the same story as the state.
#[test]
fn the_turn_reports_the_election() {
    let cfg = config();
    let st = campaign(&cfg, 2023, 50.0, 2, &Choice::Government);
    let r = play(&cfg, &st, 8);
    let hit = r.iter().find(|r| {
        let held = r.elections.as_ref().map(|e| &e.held);
        held.is_some_and(|h| h.iter().any(|h| h.area == 0))
    });
    let r = hit.expect("the election of 2024");
    let s = r.state.elections.as_ref().unwrap();
    let h = s.last_national().unwrap();
    let won = r.events.iter().find_map(|e| match e {
        Event::Election {
            won, probability, ..
        } => Some((*won, *probability)),
        _ => None,
    });
    let (won, p) = won.expect("the event");
    assert_eq!(won, h.head == s.party);
    assert!((0.0..=1.0).contains(&p));
    assert_eq!(r.state.politics.role.leads(), won);
}

#[test]
fn the_first_term_is_that_of_its_time() {
    let cfg = config();
    // Elections of October 1949 (four years) and September 2017 (five).
    for (year, next) in [(1950, 1953 * PER + 2), (2018, 2022 * PER + 2)] {
        let st = campaign(&cfg, year, 50.0, 1, &Choice::Government);
        let last = coupling::at(&st, st.next_election_season);
        assert!((last - next).abs() <= 1, "{year}: {last} for {next}");
    }
}

/// Part of the move of the player's party that the water policy explains, from the held elections: the root mean square of both in points
/// and the share of the squares.
#[test]
#[ignore = "report"]
fn report_share_of_water() {
    let cfg = config();
    for approval in [0.0, 30.0, 40.0, 45.0, 55.0, 60.0, 70.0, 100.0] {
        let (mut water, mut moved, mut n) = (0.0, 0.0, 0.0);
        for seed in 0..300 {
            let mut st = campaign(&cfg, 1995, approval, seed, &Choice::Government);
            let party = st.elections.as_ref().expect("on").party;
            for (_, h) in elections(&cfg, &mut st, 6, approval) {
                water += h.water.powi(2);
                moved += (100.0 * (h.result[party] - h.before[party])).powi(2);
                n += 1.0;
            }
        }
        println!(
            "approval {approval:3}: water {:.2}, move {:.2} points, {:.1} percent",
            f64::sqrt(water / n),
            f64::sqrt(moved / n),
            100.0 * water / moved
        );
    }
}

#[test]
#[ignore = "report"]
fn report_long_runs() {
    let cfg = config();
    for (year, n) in [(1961, 28), (2023, 15)] {
        let mut all = vec![vec![Vec::new(); OWN]; n];
        let (mut leads, mut office) = (0, 0);
        for seed in 0..300 {
            let mut st = campaign(&cfg, year, 50.0, seed, &Choice::Government);
            for (k, (x, h)) in elections(&cfg, &mut st, n, 50.0).iter().enumerate() {
                leads += usize::from(x.leads);
                (0..OWN).for_each(|i| all[k][i].push(100.0 * h.result[i]));
                office += 1;
            }
        }
        println!("{year}: leads {:.3}", leads as f64 / office as f64);
        for (k, e) in all.iter_mut().enumerate().step_by(3) {
            print!("{k:2}");
            for x in e.iter_mut() {
                x.sort_by(f64::total_cmp);
                print!(
                    " | {:4.1} {:4.1} {:4.1}",
                    quantile(x, 0.1),
                    quantile(x, 0.5),
                    quantile(x, 0.9)
                );
            }
            println!();
        }
    }
}

/// Every national election of long runs as a table in the folder UPSTREAM_LONG_RUNS, for `data/logs` and section 22: the frozen model of
/// the game (`third.csv`) and, for this report only, the untested one of the fourth round (`fourth.csv`). The game reads the latter nowhere.
#[test]
#[ignore = "report"]
fn report_every_election_of_long_runs() {
    use std::fmt::Write;
    let folder = std::env::var("UPSTREAM_LONG_RUNS").expect("a folder");
    let third = config();
    let mut fourth = config();
    let m: fourth::Fourth = toml::from_str(include_str!(
        "../../../../regions/common/voters_fourth.toml"
    ))
    .expect("the table");
    // Without additions the form of the fourth round is that of the third with other values.
    assert_eq!(m.extra, fourth::Extra::default());
    let t = fourth.voters.as_mut().unwrap().coupling.as_mut().unwrap();
    (t.model.form, t.model.volatility) = (m.form, m.volatility);
    t.model.effects = std::array::from_fn(|k| m.effects[k]);
    t.rule = m.rule;
    // The causes of the drift, taken out one by one.
    type Change = fn(&mut Config);
    fn tables(c: &mut Config) -> &mut coupling::Tables {
        c.voters.as_mut().unwrap().coupling.as_mut().unwrap()
    }
    let changes: [(&str, Change); 7] = [
        ("", |_| {}),
        ("-still-abroad", |c| {
            let w = c.voters.as_mut().unwrap().country.world.as_mut();
            w.expect("the walk").value.tide_deviation = [0.0; panel::SIX];
        }),
        ("-centred", |c| tables(c).rule.centred = true),
        ("-no-entry", |c| {
            tables(c).rule.enter = [-99.0, 0.0, 0.0, 0.0]
        }),
        ("-no-exit", |c| tables(c).rule.exit = [-99.0, 0.0, 0.0, 0.0]),
        ("-no-wear", |c| {
            let e = &mut tables(c).model.effects;
            (e[1], e[2]) = (0.0, 0.0);
        }),
        ("-no-pull", |c| tables(c).model.effects[0] = 0.0),
    ];
    let mut runs = Vec::new();
    for (name, cfg) in [("third", &third), ("fourth", &fourth)] {
        // The player leads a new party from outside, so all large camps form governments by the rules of the game. In the other runs
        // the player holds the camp chr and answers no offer, so that camp never joins a government.
        let outside = Choice::Outside {
            name: "Klares Wasser".into(),
        };
        runs.push((format!("{name}-outside"), cfg.clone(), outside));
        for (what, change) in &changes {
            let mut cfg = cfg.clone();
            change(&mut cfg);
            runs.push((format!("{name}{what}"), cfg, Choice::Government));
        }
    }
    for (name, cfg, party) in &runs {
        let mut out =
            String::from("seed,quarter,soc,chr,nat,eco,lib,com,other,own,role,head,partners\n");
        for seed in 0..300 {
            let mut st = campaign(cfg, 1950, 50.0, seed, party);
            loop {
                let (x, h) = elections(cfg, &mut st, 1, 50.0).remove(0);
                let year = h.at.div_euclid(PER);
                if year >= 2101 {
                    break;
                }
                st.next_election_season =
                    st.season + cfg.election_interval(year) as u32 * SEASONS_PER_YEAR;
                write!(out, "{seed},{}", h.at).unwrap();
                h.result
                    .iter()
                    .for_each(|v| write!(out, ",{:.3}", 100.0 * v).unwrap());
                let p = &st.politics;
                writeln!(out, ",{:?},{},{}", p.role, x.head, p.camps.join("+")).unwrap();
            }
        }
        std::fs::write(format!("{folder}/{name}.csv"), out).expect("the file");
    }
}

/// Governments that break up between two elections, rule R1 of section 24.3 with the values of `pipeline/politics_governments.py`. The game
/// does not have it (section 25.8).
fn break_up(cfg: &Config, st: &mut CountryState, stream: &mut u64) {
    const NOTICE: u32 = 2;
    let last = st.elections.as_ref().expect("the coupling").tracks[0].last;
    let quarter = |season: u32| coupling::at(st, season) - 1 - last;
    let (vote, term) = (
        quarter(st.season + NOTICE),
        quarter(st.next_election_season),
    );
    if quarter(st.season) <= 0 || vote > term - 3 {
        return;
    }
    let (_, majority) = chamber(cfg.politics.as_ref().expect("politics"), st);
    let mine = st.politics.role != Role::Opposition;
    let own = mine.then(|| PLAYER.to_string());
    let members: Vec<String> = st.politics.camps.iter().cloned().chain(own).collect();
    let seats: u32 = members.iter().map(|c| st.politics.seats_of(c)).sum();
    if mine && members.len() == 1 && seats >= majority {
        return;
    }
    let x = -5.0967 + 0.3624 * f64::from(u8::from(seats < majority))
        - 0.2037 * (members.len().max(1) - 1) as f64
        + 3.4884 * f64::from(vote) / f64::from(term);
    if rng::next_f64(stream) < 1.0 / (1.0 + (-x).exp()) {
        st.next_election_season = st.season + NOTICE;
    }
}

/// Long runs of the seventh round (docs/modules/politics-voters.md, section 25.8): the candidate that the CRPS chose, fitted on
/// `UPSTREAM_PANEL/test.csv`, and the frozen model of the game, each with and without governments that break up. Columns as above.
#[test]
#[ignore = "report"]
fn report_long_runs_of_the_seventh_round() {
    use crate::voters::{seventh, sixth};
    use std::fmt::Write;
    let folder = std::env::var("UPSTREAM_LONG_RUNS").expect("a folder");
    let table = std::env::var("UPSTREAM_PANEL").expect("the folder of test.csv");
    let text = std::fs::read_to_string(format!("{table}/test.csv")).expect("test.csv");
    let cases = panel::read(&text).expect("the table");
    let fourth: fourth::Fourth = toml::from_str(include_str!(
        "../../../../regions/common/voters_fourth.toml"
    ))
    .expect("the table");
    let all = seventh::elections(&text).expect("the table");
    let chosen = seventh::Level {
        half: 10.0,
        standing: true,
    };
    let of = |c: &panel::Case, leave: &str| {
        seventh::or_last(&chosen.at(&all, c.year, [&c.country, leave]), c)
    };
    let third = config();
    let mut new = config();
    let t = new.voters.as_mut().unwrap().coupling.as_mut().unwrap();
    let (form, spread) = (seventh::form(0.10), fourth.rule.spread);
    let (m, ..) = sixth::fit_with(form, &t.model.form, spread, &cases, Some(&of));
    (t.model.volatility, t.model.effects) = (m.causes.volatility, m.causes.effects);
    // The states keep the deviation of the frozen rule.
    t.rule = entry::Rule {
        states_deviation: t.rule.states_deviation,
        ..m.rule
    };
    t.candidate = Some(seventh::Moving::new(m.causes, chosen, &all, "AUT"));
    let outside = Choice::Outside {
        name: "Klares Wasser".into(),
    };
    for (name, cfg, party, falls) in [
        ("third-outside", &third, &outside, false),
        ("third-outside-falls", &third, &outside, true),
        ("seventh", &new, &Choice::Government, false),
        ("seventh-outside", &new, &outside, false),
        ("seventh-outside-falls", &new, &outside, true),
    ] {
        let mut out =
            String::from("seed,quarter,soc,chr,nat,eco,lib,com,other,own,role,head,partners\n");
        for seed in 0..300 {
            let mut st = campaign(cfg, 1950, 50.0, seed, party);
            let mut stream = seed ^ 0x5EA7;
            loop {
                let ended = st.season;
                let mut r = coupling::step(cfg, &mut st, ended, None).expect("the coupling");
                st.season += 1;
                if st.season >= st.next_election_season {
                    let x = coupling::national(cfg, &mut st, ended, 50.0, &mut r).expect("one");
                    let h = r.held.last().expect("the result").clone();
                    let year = h.at.div_euclid(PER);
                    if year >= 2101 {
                        break;
                    }
                    st.next_election_season =
                        st.season + cfg.election_interval(st.year()) as u32 * SEASONS_PER_YEAR;
                    formation::after(cfg, &mut st, &x, 0.0, &mut Vec::new());
                    write!(out, "{seed},{}", h.at).unwrap();
                    h.result
                        .iter()
                        .for_each(|v| write!(out, ",{:.3}", 100.0 * v).unwrap());
                    let p = &st.politics;
                    writeln!(out, ",{:?},{},{}", p.role, x.head, p.camps.join("+")).unwrap();
                }
                if falls {
                    break_up(cfg, &mut st, &mut stream);
                }
            }
        }
        std::fs::write(format!("{folder}/{name}.csv"), out).expect("the file");
    }
}

/// What the start screen offers in some years, and the fitted rule for splits.
#[test]
#[ignore = "report"]
fn report_founding() {
    let cfg = config();
    let t = cfg.voters.as_ref().and_then(|v| v.coupling.as_ref());
    println!("{:?}", t.expect("tables").split);
    for year in [1950, 1975, 1992, 2010, 2025] {
        let (list, outside) = coupling::standings(&cfg, year * PER).expect("a start");
        for p in list {
            println!(
                "{year} camp {} {:.1} percent, {} seats, governs {}, {:?}, split {:.2}",
                p.camp,
                100.0 * p.share,
                p.seats,
                p.governs,
                p.leader,
                p.split
            );
        }
        println!("{year} outside {outside:.3}");
    }
}

#[test]
fn a_party_has_the_name_of_its_time() {
    let cfg = config();
    let v = cfg.voters.as_ref().unwrap();
    let camp = |id: &str| model::CAMPS.iter().position(|c| *c == id).unwrap();
    for (id, at, short, long) in [
        (
            "soc",
            (1990, 10),
            "SPÖ",
            "Sozialistische Partei Österreichs",
        ),
        (
            "soc",
            (1994, 10),
            "SPÖ",
            "Sozialdemokratische Partei Österreichs",
        ),
        ("nat", (1949, 10), "VdU", "Verband der Unabhängigen"),
        ("nat", (1953, 2), "VdU", "Verband der Unabhängigen"),
        ("nat", (1956, 5), "FPÖ", "Freiheitliche Partei Österreichs"),
        ("eco", (1961, 3), "Green list", "Green list"),
        ("eco", (1986, 11), "GA", "Die Grüne Alternative"),
        (
            "eco",
            (2023, 3),
            "GRÜNE",
            "Die Grünen – Die Grüne Alternative",
        ),
        ("lib", (1980, 3), "Liberal list", "Liberal list"),
        ("lib", (1994, 10), "LIF", "Liberales Forum"),
        ("lib", (2013, 9), "NEOS", "NEOS – Das Neue Österreich"),
        ("other", (2013, 9), "", ""),
    ] {
        assert_eq!(v.party_at(camp(id), at), (short, long), "{id} {at:?}");
    }
    // The names of today are those of the table of the voter model.
    for (i, id) in model::CAMPS.iter().enumerate().take(model::N - 1) {
        assert_eq!(
            v.party_at(i, (2100, 1)).0,
            v.party(i).unwrap().short,
            "{id}"
        );
    }
    let t = v.coupling.as_ref().unwrap();
    assert!(
        t.names
            .iter()
            .all(|n| n.source.len() > 5 && !n.short.is_empty())
    );
    // Every leader of the record led a party that has a name then; no name of a party that the game shows holds a person.
    for p in &t.persons {
        if let Office::Leader(c) = p.office {
            // A year alone counts from January: the party may be founded later in it.
            assert!(
                names::at(&t.names, c, (p.from.0, 12)).is_some(),
                "{}",
                p.name
            );
        }
        let last = p.name.split(' ').next_back().unwrap();
        for n in t.names.iter().filter(|n| n.kind == names::Kind::Party) {
            assert!(!n.name.contains(last), "{} holds {last}", n.name);
        }
    }
    assert!(
        names::parse("camp,kind,from,to,short,name,source\nsoc,party,1945-04,1991-07,A,A,x\n")
            .is_err()
    );
}

#[test]
fn the_view_of_the_states_moves_nothing() {
    let cfg = config();
    let mut st = campaign(&cfg, 1995, 50.0, 3, &Choice::Government);
    let before = st.clone();
    let all = coupling::state_outlooks(&cfg, &st);
    assert_eq!(st, before);
    assert_eq!(all.len(), 9);
    let now = coupling::at(&st, st.season);
    for o in &all {
        assert!(o.last < now && o.next >= now && o.seats.is_none());
        assert!((o.result.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        for r in &o.lists {
            assert!(r.p10 <= r.p50 && r.p50 <= r.p90 && r.p90 < 0.8);
        }
    }
    elections(&cfg, &mut st, 2, 50.0);
    let all = coupling::state_outlooks(&cfg, &st);
    assert!(all.iter().all(|o| o.seats.is_some()));
}

fn regions_file(name: &str) -> String {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions/austria/politics");
    std::fs::read_to_string(path.join(name)).expect(name)
}

/// The rule of the portfolio names the party of every minister of agriculture and water of the record.
#[test]
fn the_party_of_the_farmers_holds_the_water() {
    let cfg = config();
    let mut st = campaign(&cfg, 1990, 50.0, 1, &Choice::Government);
    st.elections.as_mut().unwrap().party = OWN;
    st.politics.role = Role::Opposition;
    let ministers = regions_file("water_ministers.csv");
    let ministers: Vec<Vec<&str>> = ministers
        .lines()
        .skip(1)
        .map(|l| l.splitn(4, ',').collect())
        .collect();
    let governments = regions_file("governments.csv");
    let mut checked = 0;
    for g in governments.lines().filter(|l| l.contains(",AT,")) {
        let c: Vec<&str> = g.split(',').collect();
        st.politics.camps = [c[2]]
            .into_iter()
            .chain(c[3].split(' '))
            .filter(|x| !x.is_empty())
            .map(String::from)
            .collect();
        // The minister at the end of the first year.
        let at = format!("{}{}", c[0][..4].parse::<i32>().unwrap() + 1, &c[0][4..]);
        let of = |m: &&Vec<&str>| *m[0] <= *at && (m[1].is_empty() || *at <= *m[1]);
        let Some(m) = ministers.iter().find(of) else {
            panic!("no minister on {at}")
        };
        assert_eq!(office::portfolio(&cfg, &st).as_deref(), Some(m[2]), "{g}");
        checked += 1;
    }
    assert!(checked >= 10, "{checked}");
}

#[test]
fn the_player_runs_the_water_only_in_government() {
    let cfg = config();
    let mut st = campaign(&cfg, 1990, 50.0, 1, &Choice::Party("chr".into()));
    for role in [Role::Alone, Role::Coalition, Role::Minority] {
        st.politics.role = role;
        assert!(office::administers(&cfg, &st));
        assert_eq!(office::portfolio(&cfg, &st).as_deref(), Some(PLAYER));
    }
    st.politics.role = Role::Opposition;
    st.politics.camps = vec!["soc".into()];
    assert!(!office::administers(&cfg, &st));
    // The party of the farmers has the portfolio as junior partner, another one has not.
    st.politics.role = Role::Junior;
    assert!(office::administers(&cfg, &st));
    assert!(
        !politics::by_motion(&cfg, &st, "water_tax")
            || !cfg
                .politics
                .as_ref()
                .unwrap()
                .junior
                .field
                .contains(&"water_tax".into())
    );
    st.elections.as_mut().unwrap().party = 0;
    st.politics.camps = vec!["chr".into()];
    assert!(!office::administers(&cfg, &st));
    for law in &cfg.politics.as_ref().unwrap().junior.field {
        assert!(politics::by_motion(&cfg, &st, law), "{law}");
    }
    let off = test_config();
    let draw = CountryState::new(&off, 1);
    assert!(office::administers(&off, &draw));
}

#[test]
fn a_proposal_needs_the_seats() {
    let cfg = config();
    let mut st = campaign(&cfg, 1990, 50.0, 1, &Choice::Party("nat".into()));
    st.politics.role = Role::Opposition;
    st.politics.camps = vec!["soc".into(), "chr".into()];
    let def = cfg.policy("env_flow").unwrap();
    let v = office::vote(&cfg, &st, def, def.max, None).unwrap();
    let others: u32 = v.blocks.iter().map(|b| b.seats).sum();
    let (all, majority) = chamber(cfg.politics.as_ref().unwrap(), &st);
    assert_eq!(others + v.own, all);
    assert!(!v.petition && v.blocks[0].governs && (0.0..=1.0).contains(&v.chance));
    if v.blocks[0].veto.is_some() {
        assert_eq!(v.blocks[0].chance, 0.0);
    }
    // A block that has the majority alone decides, whatever the others do.
    let rest = all - v.own - v.blocks[0].seats;
    if v.own + rest < majority && v.blocks[0].seats >= majority {
        assert!((v.chance - v.blocks[0].chance).abs() < 1e-12);
    }
    // Members a motion needs.
    assert_eq!(
        (
            office::members_needed(&cfg, 1987),
            office::members_needed(&cfg, 1988)
        ),
        (8, 5)
    );
    let own = st
        .politics
        .seats
        .iter_mut()
        .find(|x| x.0 == PLAYER)
        .unwrap();
    own.1 = 4;
    let v = office::vote(&cfg, &st, def, def.max, None).unwrap();
    assert!(v.petition && v.own == 0);
    let ask = || crate::opposition::Ask::Change {
        level: def.max,
        choice: None,
    };
    let few = crate::opposition::motion(&cfg, &st, "env_flow", ask()).unwrap();
    st.politics
        .seats
        .iter_mut()
        .find(|x| x.0 == PLAYER)
        .unwrap()
        .1 = 5;
    let enough = crate::opposition::motion(&cfg, &st, "env_flow", ask()).unwrap();
    assert!((few.capital - 2.0 * enough.capital).abs() < 1e-9);
}

#[test]
fn a_campaign_is_dear_small_and_forgotten() {
    let cfg = config();
    let mut st = campaign(&cfg, 1990, 50.0, 1, &Choice::Party("nat".into()));
    st.next_election_season = st.season + 5;
    assert!(office::campaign(&cfg, &mut st).is_err(), "too early");
    st.next_election_season = st.season + 4;
    let before = st.political_capital;
    office::campaign(&cfg, &mut st).unwrap();
    assert_eq!(before - st.political_capital, 10.0);
    assert!(office::campaign(&cfg, &mut st).is_err(), "once a season");
    for _ in 0..3 {
        office::fade(&cfg, &mut st);
        st.season += 1;
        office::campaign(&cfg, &mut st).unwrap();
        assert!(st.elections.as_ref().unwrap().office.campaign <= 10.0);
    }
    // At most what 10 points of approval are worth: 2 percent of the share.
    let push = office::pushes(&cfg, &st, 50.0);
    assert!(push.own > 0.0 && push.own <= 0.0201, "{push:?}");
    for _ in 0..8 {
        office::fade(&cfg, &mut st);
    }
    assert_eq!(st.elections.as_ref().unwrap().office.campaign, 0.0);
}

/// Voters judge the party that ran the water, not the player's when it was out of office.
#[test]
fn the_water_counts_for_who_ran_it() {
    let cfg = config();
    let mut st = campaign(&cfg, 1990, 50.0, 1, &Choice::Party("nat".into()));
    st.politics.role = Role::Coalition;
    let own = office::pushes(&cfg, &st, 90.0);
    assert!(own.own > 0.0 && own.other.is_none());
    st.politics.role = Role::Opposition;
    st.politics.camps = vec!["soc".into(), "chr".into()];
    let away = office::pushes(&cfg, &st, 90.0);
    assert_eq!(away.own, 0.0);
    assert_eq!(away.other, Some((1, own.own)));
}

/// A disaster under another government ends that government and not the run.
#[test]
fn another_government_falls_and_the_run_goes_on() {
    let cfg = config();
    let mut st = campaign(&cfg, 1990, 50.0, 1, &Choice::Party("nat".into()));
    st.politics.role = Role::Opposition;
    st.politics.camps = vec!["soc".into(), "chr".into()];
    st.next_election_season = st.season + 14;
    st.unrest_streak = 1;
    let mut own = st.clone();
    own.politics.role = Role::Coalition;
    own.politics.camps = vec!["soc".into()];
    let mut s = SeasonSummary::calm(9.0e6);
    s.capital.requested_m3 = 100.0;
    s.capital.water_shortage_m3 = 90.0;
    s.capital.reserve_m3 = 0.0;
    let turn = |st: &CountryState| resolve_turn(&cfg, st, &s, &Decisions::default());
    let lost = |r: &TurnResult| r.events.iter().any(|e| matches!(e, Event::GameLost { .. }));
    let a = turn(&own);
    assert!(lost(&a), "{:?}", a.events);
    let b = turn(&st);
    assert!(!lost(&b));
    assert!(
        b.events
            .iter()
            .any(|e| matches!(e, Event::GovernmentFalls { .. }))
    );
    assert!(b.state.next_election_season <= st.season + 1 + SEASONS_PER_YEAR);
    assert_eq!(b.state.unrest_streak, 0);
}

/// A government in debt beyond its own limit changes its programme: it brings a levy or drops the repeal of one.
#[test]
fn a_government_in_debt_changes_its_programme() {
    let cfg = config();
    let start = campaign(&cfg, 1990, 50.0, 1, &Choice::Party("nat".into()));
    let turn = |st: &CountryState| {
        let s = SeasonSummary::calm(9.0e6);
        resolve_turn(&cfg, st, &s, &Decisions::default())
    };
    // After a turn the output is that of the year.
    let mut st = turn(&start).state;
    st.next_election_season = st.season + 14;
    let limit = office::government_rules(&cfg).unwrap().debt_limit * st.gdp_meur_year;
    // Answers within ten seasons while the debt stays.
    let answers = |debt: f64| {
        let mut st = st.clone();
        let mut n = 0;
        for _ in 0..10 {
            st.debt_meur = debt;
            let r = turn(&st);
            let debt = |e: &&Event| matches!(e, Event::ProgrammeChanged { reason, .. } if reason == "debt");
            n += r.events.iter().filter(debt).count();
            st = r.state;
        }
        n
    };
    assert_eq!(answers(0.1 * limit), 0);
    assert!(answers(1.5 * limit) > 1, "{}", answers(1.5 * limit));
}

/// A save of round 3 has no office: it loads, and who runs the water is noted at the next turn.
#[test]
fn a_save_without_the_office_loads() {
    let cfg = config();
    let st = campaign(&cfg, 1990, 50.0, 1, &Choice::Party("nat".into()));
    // The field under a name that nothing reads is the same as a save without it.
    let mut bytes = rmp_serde::to_vec_named(&st).unwrap();
    let key = b"\xa6office";
    let at = bytes
        .windows(key.len())
        .position(|w| w == key)
        .expect("the field");
    bytes[at + 1..at + key.len()].copy_from_slice(b"unread");
    let old: CountryState = rmp_serde::from_slice(&bytes).unwrap();
    assert!(old.elections.as_ref().unwrap().office.changes.is_empty());
    let r = resolve_turn(
        &cfg,
        &old,
        &SeasonSummary::calm(9.0e6),
        &Decisions::default(),
    );
    assert_eq!(r.state.elections.unwrap().office.changes.len(), 1);
}

/// What a party out of office can expect from its proposals at an approval of 50: `cargo test -- --ignored --nocapture report_proposals`.
#[test]
#[ignore = "report"]
fn report_proposals() {
    let cfg = config();
    for year in [1950, 1971, 1990, 2001, 2010, 2021, 2024] {
        for party in ["soc", "chr", "nat", "eco", "lib"] {
            let choice = Choice::Party(party.into());
            let Ok(st) = std::panic::catch_unwind(|| campaign(&cfg, year, 50.0, 1, &choice)) else {
                continue;
            };
            if office::administers(&cfg, &st) || st.politics.seats_of(PLAYER) == 0 {
                continue;
            }
            let mut list = Vec::new();
            for def in cfg.policies.iter().filter(|d| d.choices.is_empty()) {
                for level in [def.min, def.max] {
                    let ask = crate::opposition::Ask::Change {
                        level,
                        choice: None,
                    };
                    if let Ok(m) = crate::opposition::motion(&cfg, &st, &def.id, ask) {
                        list.push((m.probability, format!("{} {level}", def.id)));
                    }
                }
            }
            list.sort_by(|a, b| b.0.total_cmp(&a.0));
            let over = |x: f64| list.iter().filter(|l| l.0 > x).count();
            println!(
                "{year} {party}: {} seats against {:?}, {} changes, over 10 %: {}, over 30 %: {}, best {:?}",
                st.politics.seats_of(PLAYER),
                st.politics.camps,
                list.len(),
                over(0.1),
                over(0.3),
                &list[..list.len().min(3)]
            );
        }
    }
}
