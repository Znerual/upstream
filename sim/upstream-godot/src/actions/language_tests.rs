//! Every message of an event is translated in full, in every form the season report shows it in
//! (docs/modules/language.md, "Checks"). A rare event does not happen in the checks that walk the game.

use upstream_game::{
    policy_text::TextContext,
    politics::{Role, agenda::BillKind, text},
    state::LoseReason,
    turn::BillText,
};

use super::tests::regions;
use super::*;
use upstream_language::german::german_catalogue;

/// Number of variants of [`Event`].
const VARIANTS: usize = 45;

/// The number of a variant. No wildcard: a new event does not compile here until it has a number, and the test
/// fails until [`samples`] has it.
fn number(e: &Event) -> usize {
    match e {
        Event::WorldEvent { .. } => 0,
        Event::Hazard { .. } => 1,
        Event::FoodPriceSpike { .. } => 2,
        Event::UseRestrictions { .. } => 3,
        Event::CapitalLost { .. } => 4,
        Event::Rejected { .. } => 5,
        Event::PolicyInForce { .. } => 6,
        Event::PolicyRepealed { .. } => 7,
        Event::ProjectCompleted { .. } => 8,
        Event::ProjectRetired { .. } => 9,
        Event::ConstructionStalled => 10,
        Event::Protest { .. } => 11,
        Event::Outbreak { .. } => 12,
        Event::NeighbourOutbreak { .. } => 13,
        Event::EpidemicStart { .. } => 14,
        Event::EpidemicEnd { .. } => 15,
        Event::DayZeroCountdown { .. } => 16,
        Event::Flood { .. } => 17,
        Event::DayZero => 18,
        Event::Election { .. } => 19,
        Event::Motion { .. } => 20,
        Event::Government { .. } => 21,
        Event::CoalitionOffer { .. } => 22,
        Event::GovernmentBill { .. } => 23,
        Event::ProgrammeChanged { .. } => 24,
        Event::Compromise { .. } => 25,
        Event::PromiseKept { .. } => 26,
        Event::PromiseBroken { .. } => 27,
        Event::CoalitionEnded { .. } => 28,
        Event::TreatySigned { .. } => 29,
        Event::TreatyRefused { .. } => 30,
        Event::TreatyExpired { .. } => 31,
        Event::ViolationByNeighbourSeen { .. } => 32,
        Event::ViolationByPlayerNoticed { .. } => 33,
        Event::ComplaintResult { .. } => 34,
        Event::SanctionByNeighbour { .. } => 35,
        Event::ComplaintByNeighbour { .. } => 36,
        Event::Summit { .. } => 37,
        Event::PledgeEvaluated { .. } => 38,
        Event::FiscalStress { .. } => 39,
        Event::Unrest => 40,
        Event::GameLost { .. } => 41,
        Event::RunCompleted { .. } => 42,
        // Only with real parties: `elections_tests.rs` translates their sentences.
        Event::Administration { .. } => 43,
        Event::GovernmentFalls { .. } => 44,
    }
}

/// Every event with every name and every branch of its sentence.
pub(super) fn samples(cfg: &Config) -> Vec<Event> {
    let mut out = vec![
        Event::Administration {
            player: true,
            holder: "soc".into(),
            camps: vec!["soc".into()],
            debt_meur: 12.0,
            building: 3,
        },
        Event::GovernmentFalls {
            camps: vec!["soc".into()],
            seasons: 4,
        },
        Event::WorldEvent { id: "x".into() },
        Event::FoodPriceSpike {
            year: 1973,
            price_index: 1.4,
            dependence: 0.31,
            drawn: None,
        },
        Event::FoodPriceSpike {
            year: 2031,
            price_index: 1.16,
            dependence: 0.31,
            drawn: Some(upstream_game::food::card::Drawn {
                episodes: 5,
                years: 64,
                not_seen: vec![2011, 2022],
            }),
        },
        Event::UseRestrictions { saving: 0.07 },
        Event::CapitalLost {
            meur: 1234.0,
            output_share: 0.0123,
        },
        Event::Rejected {
            action: "pledge".into(),
            reason: "no summit is open".into(),
        },
        Event::ConstructionStalled,
        Event::Outbreak {
            deaths_per_100k: 2.5,
        },
        Event::EpidemicStart {
            cases_per_100k: Some(120.0),
            deaths_per_100k: 2.5,
        },
        Event::EpidemicStart {
            cases_per_100k: None,
            deaths_per_100k: 2.5,
        },
        Event::DayZeroCountdown { days: 40.0 },
        Event::DayZero,
        Event::Summit { year: 2025 },
        Event::PledgeEvaluated {
            cut: 0.3,
            achieved_ratio: 0.8,
            reputation_delta: -4.0,
        },
        Event::FiscalStress {
            debt_years_revenue: 3.4,
        },
        Event::Unrest,
        Event::RunCompleted { year: 2100 },
    ];
    for kind in ["ice_jam", "debris_flow", "avalanche"] {
        out.push(Event::Hazard {
            kind: kind.into(),
            unit: 12,
            repair_meur: 3.4,
        });
    }
    for return_years in [61.0, f64::INFINITY] {
        out.push(Event::Flood {
            unit: 1713,
            return_years,
            damage_meur: 5.0,
            fund_meur: 1.0,
        });
    }
    for seasons in [1, 3] {
        out.push(Event::EpidemicEnd {
            seasons,
            deaths_per_100k: 2.5,
        });
    }
    for reason in [
        LoseReason::DayZero,
        LoseReason::Epidemic,
        LoseReason::Election,
        LoseReason::Unrest,
    ] {
        out.push(Event::GameLost { reason });
    }
    for (won, from_opposition) in [(true, false), (true, true), (false, false), (false, true)] {
        out.push(Event::Election {
            won,
            probability: 0.61,
            approval: 48.0,
            from_opposition,
        });
    }
    for p in &cfg.projects {
        out.push(Event::ProjectRetired {
            project: p.id.clone(),
        });
        out.push(Event::ProjectCompleted {
            project: p.id.clone(),
        });
    }
    for g in &cfg.groups {
        out.push(Event::Protest {
            group: g.id.clone(),
            approval: 21.0,
        });
    }
    let bills = bills(cfg);
    for bill in &bills {
        for (passed, agreed, yours) in [
            (true, false, false),
            (true, true, false),
            (false, false, true),
        ] {
            out.push(Event::GovernmentBill {
                bill: bill.clone(),
                passed,
                probability: 0.55,
                agreed,
                yours,
            });
        }
        out.push(Event::Compromise {
            accepted: bill.level > 0.5,
            probability: 0.4,
            dropped: bill.clone(),
            supported: bills[0].clone(),
        });
    }
    for reason in ["drought", "flood", "outbreak", "debt"] {
        for (withdrawn, seasons) in [(true, 1), (false, 1), (false, 6)] {
            out.push(Event::ProgrammeChanged {
                bill: bills[0].clone(),
                reason: reason.into(),
                withdrawn,
                seasons,
            });
        }
    }
    for p in &cfg.policies {
        let id = p.id.clone();
        out.push(Event::PolicyInForce { id: id.clone() });
        out.push(Event::PolicyRepealed {
            id: id.clone(),
            credibility_lost: 2.0,
        });
        for (adopted, delay_seasons, repeal) in [
            (false, 0, false),
            (false, 0, true),
            (true, 0, true),
            (true, 0, false),
            (true, 1, false),
            (true, 4, false),
        ] {
            out.push(Event::Motion {
                id: id.clone(),
                adopted,
                probability: 0.35,
                delay_seasons,
                repeal,
            });
        }
    }
    let camps: Vec<String> = cfg
        .politics
        .iter()
        .flat_map(|t| t.camp.iter().map(|c| c.id.clone()))
        .collect();
    for ids in [camps[..1].to_vec(), camps[..2].to_vec(), camps.clone()] {
        for role in [
            Role::Alone,
            Role::Coalition,
            Role::Minority,
            Role::Junior,
            Role::Opposition,
        ] {
            for majority in [true, false] {
                out.push(Event::Government {
                    role,
                    camps: ids.clone(),
                    own: 61,
                    all: 183,
                    majority,
                });
            }
        }
        for junior in [true, false] {
            out.push(Event::CoalitionOffer {
                junior,
                camps: ids.clone(),
                own: 61,
                all: 183,
            });
        }
    }
    for camp in &camps {
        let law = cfg.policies[0].id.clone();
        out.push(Event::PromiseKept {
            camp: camp.clone(),
            law: law.clone(),
            capital: 5.0,
        });
        out.push(Event::PromiseBroken {
            camp: camp.clone(),
            law,
            capital: 5.0,
        });
        for seasons in [1, 5] {
            out.push(Event::CoalitionEnded {
                camp: camp.clone(),
                seasons,
            });
        }
    }
    for n in &cfg.country.neighbour {
        let neighbour = n.id.clone();
        out.push(Event::NeighbourOutbreak {
            neighbour: neighbour.clone(),
        });
        out.push(Event::SanctionByNeighbour {
            neighbour: neighbour.clone(),
        });
        out.push(Event::ComplaintByNeighbour {
            neighbour: neighbour.clone(),
        });
        for upheld in [true, false] {
            out.push(Event::ComplaintResult {
                neighbour: neighbour.clone(),
                upheld,
            });
        }
        for t in &cfg.treaties {
            let (neighbour, treaty) = (neighbour.clone(), t.id.clone());
            out.push(Event::TreatySigned {
                neighbour: neighbour.clone(),
                treaty: treaty.clone(),
            });
            out.push(Event::TreatyRefused {
                neighbour: neighbour.clone(),
                treaty: treaty.clone(),
            });
            out.push(Event::TreatyExpired {
                neighbour: neighbour.clone(),
                treaty: treaty.clone(),
            });
            out.push(Event::ViolationByNeighbourSeen {
                neighbour: neighbour.clone(),
                treaty: treaty.clone(),
                severity: 0.2,
            });
            out.push(Event::ViolationByPlayerNoticed { neighbour, treaty });
        }
    }
    out
}

/// A bill of every kind on every law it fits, with every choice.
fn bills(cfg: &Config) -> Vec<BillText> {
    let mut out = Vec::new();
    for p in &cfg.policies {
        for kind in [
            BillKind::Introduce,
            BillKind::Tighten,
            BillKind::Weaken,
            BillKind::Repeal,
            BillKind::Change,
        ] {
            let choices: Vec<Option<String>> = if p.choices.is_empty() {
                vec![None]
            } else {
                p.choices.iter().map(|c| Some(c.id.clone())).collect()
            };
            for choice in choices {
                out.push(BillText {
                    law: p.id.clone(),
                    kind,
                    level: if kind == BillKind::Weaken { 0.4 } else { 1.0 },
                    choice,
                });
            }
        }
    }
    out
}

#[test]
fn every_message_of_an_event_is_german() {
    let cfg = Config::load(&regions().join("common"), &regions().join("austria")).unwrap();
    let mut german = german_catalogue();
    let ctx = TextContext::new(&cfg, 300_000.0);
    let mut seen = [false; VARIANTS];
    let mut kinds = std::collections::BTreeSet::new();
    let mut faults = std::collections::BTreeMap::new();
    for e in samples(&cfg) {
        seen[number(&e)] = true;
        let message = describe_event(&e, &cfg).or_else(|| {
            Some(Message {
                kind: "politics".into(),
                text: text::message(&cfg, &ctx, &e)?,
            })
        });
        let Some(m) = message else { continue };
        kinds.insert(m.kind.clone());
        let bare = m.text.trim_end_matches('.');
        // As a message, as a headline, and as the first of many in the season report (hud.gd).
        for shown in [
            m.text.clone(),
            bare.to_string(),
            format!("{bare}; and 12 more in All messages below."),
        ] {
            // Without the parts that an earlier text left behind: in the game it may be the first.
            german.add_names([]);
            german.translate(&shown);
            for (part, out) in german.take_misses() {
                faults.entry(part).or_insert(out);
            }
        }
    }
    assert!(
        seen.iter().all(|s| *s),
        "an event without a sample: {seen:?}"
    );
    // Kinds of the messages that other modules write.
    for kind in [
        "avalanche",
        "blackout",
        "climate",
        "finished",
        "flash_flood",
        "research",
        "sediment",
        "shortage",
        "transport",
        "turbidity",
        "wetland",
        "world",
    ] {
        kinds.insert(kind.into());
    }
    for kind in kinds {
        let name = kind.replace('_', " ");
        german.translate(&capitalized(&name));
        german.translate(&format!("12 {name} messages this season"));
        for (part, out) in german.take_misses() {
            faults.entry(part).or_insert(out);
        }
    }
    let list: Vec<String> = faults
        .iter()
        .map(|(part, out)| format!("{part}  =>  {out}"))
        .collect();
    assert!(
        list.is_empty(),
        "{} texts stay English:\n{}",
        list.len(),
        list.join("\n")
    );
}

/// The story of an insolvency with the failed supplier or customer behind it (news of the firm network).
#[test]
fn the_cause_of_an_insolvency_is_german() {
    let common = std::fs::read_to_string(regions().join("common/news.toml")).unwrap();
    let rules = upstream_game::news::rules::parse(&common, "enabled = true")
        .unwrap()
        .unwrap();
    let k = rules.kind("failure").unwrap();
    let mut german = german_catalogue();
    german.add_names(["Musterwerk GmbH", "Beispiel AG", "Neuwerk GmbH"]);
    let fill = |t: &str| {
        t.replace("{size}", "12")
            .replace("{next}", "Neuwerk GmbH")
            .replace("{industry}", "Chemicals")
            .replace("{state}", "Tirol")
            .replace("{name}", "Musterwerk GmbH (simulated)")
    };
    let mut after = Vec::new();
    for sentence in [&k.after_supplier, &k.after_customer] {
        let sentence = sentence.as_ref().expect("the sentence of the kind");
        for name in ["Beispiel AG (simulated)", "Beispiel AG"] {
            after.push(sentence.replace("{cause}", name));
        }
    }
    let mut faults = Vec::new();
    for t in &k.text {
        for a in &after {
            let out = german.translate(&format!("{} {a}", fill(&t.story)));
            assert!(
                out.contains("Beispiel AG") && !out.contains("failed"),
                "{out}"
            );
            faults.extend(german.take_misses());
        }
    }
    assert!(faults.is_empty(), "texts stay English: {faults:?}");
    // The link of the page Why to the missing imports of a product.
    let out = german.translate("No imports of: Chemicals");
    assert!(out.starts_with("Keine Importe von: "), "{out}");
}

/// The line of the season report on avalanche danger, and what the accessors of the views give.
#[test]
fn the_avalanche_danger_is_german() {
    use crate::avalanche_game::{Missing, NOT_OFFICIAL, SeasonDanger};
    use crate::avalanche_view_api::{ASPECTS, LEVELS, problem_text};
    use upstream_sim::avalanche::problem::Problem;
    let names = ["Westliche Lechtaler Alpen", "Ötscher"].map(String::from);
    let season = SeasonDanger {
        start: Some(crate::calendar::Date::new(2030, 12, 1)),
        levels: vec![vec![3, 3], vec![1, 4]],
        ..SeasonDanger::default()
    };
    let line = season.message(&names).unwrap();
    assert_eq!(
        line,
        format!(
            "Avalanche danger reached level 4 in 1 of 2 warning regions, first on 2030-12-02 (Ötscher). {NOT_OFFICIAL}"
        )
    );
    let mut german = german_catalogue();
    german.add_names(names.iter().map(String::as_str));
    let out = german.translate(&line);
    assert!(
        out.contains("kein amtlicher Lawinenlagebericht") && out.contains("(Ötscher)"),
        "{out}"
    );
    let problems = Problem::ALL.iter().flat_map(|p| problem_text(*p));
    let notes = [Missing::NoTables, Missing::Unreadable].map(Missing::text);
    for text in LEVELS
        .into_iter()
        .chain(ASPECTS)
        .chain(notes)
        .chain(problems)
    {
        // "West" is the same word.
        assert!(german.translate(text) != text || text == "West", "{text}");
    }
    let left = german.take_misses();
    assert!(left.is_empty(), "texts stay English: {left:?}");
}

/// Where an objective of a scenario stands (run_panel.gd), with every quantity and every word for it, and the motions in the
/// record of a run (`run.rs`).
#[test]
fn objectives_and_motions_are_german() {
    use upstream_game::modes::{Quantity, target_text};
    let mut german = german_catalogue();
    let mut texts = Vec::new();
    for q in [
        Quantity::SafeShare,
        Quantity::ServedShare,
        Quantity::DeliveredShare,
        Quantity::DebtPerGdp,
        Quantity::DebtMeur,
        Quantity::Ecology,
        Quantity::FloodDamageMeur,
        Quantity::Standing,
        Quantity::Approval,
        Quantity::DeathsPer100k,
        Quantity::GlacierKm2,
    ] {
        for v in [0.892, -0.2] {
            let value = target_text(q, v);
            for word in ["on track", "behind"] {
                texts.push(format!("Now {value}: {word}"));
            }
            for word in ["met", "missed"] {
                texts.push(format!("Reached {value}: {word}"));
            }
        }
    }
    for vote in [
        "adopted as a compromise",
        "adopted",
        "voted down",
        "not tabled",
    ] {
        for what in ["Water tariff: repeal", "Water tariff repealed"] {
            texts.push(format!("Motion {vote}, {what}"));
        }
    }
    let mut faults = Vec::new();
    for text in texts {
        german.add_names([]);
        german.translate(&text);
        faults.extend(german.take_misses());
    }
    assert!(faults.is_empty(), "texts stay English: {faults:#?}");
}

/// `String.capitalize` of the scripts: every word with a capital.
fn capitalized(s: &str) -> String {
    s.split(' ')
        .map(|w| w[..1].to_uppercase() + &w[1..])
        .collect::<Vec<_>>()
        .join(" ")
}
