//! Sentences of the camps, governments and coalitions for the player, from `[text]` of `politics.toml`.

use super::agenda::{Bill, BillKind};
use super::coalition::Promise;
use super::tables::PoliticsTables;
use super::{PLAYER, Role};
use crate::data::{Config, PolicyKind};
use crate::policy_text::{TextContext, level_text};
use crate::turn::{BillText, Event};

/// The small lists together, at elections of real parties.
const OTHER: &str = "other";

/// Every key the code asks for; the table must have them all.
pub const KEYS: &[&str] = &[
    "camp.player",
    "camp.other",
    "and",
    "bill.introduce",
    "bill.tighten",
    "bill.weaken",
    "bill.repeal",
    "bill.change",
    "veto",
    "reason.drought",
    "reason.flood",
    "reason.outbreak",
    "reason.debt",
    "event.govern.alone",
    "event.govern.coalition",
    "event.govern.minority",
    "event.govern.junior",
    "event.govern.opposition",
    "event.govern.opposition_minority",
    "event.offer.coalition",
    "event.offer.junior",
    "event.bill.passed",
    "event.bill.failed",
    "event.bill.yours",
    "event.bill.agreed",
    "event.programme.new",
    "event.programme.withdrawn",
    "event.compromise.yes",
    "event.compromise.no",
    "event.promise.kept",
    "event.promise.broken",
    "event.coalition.ended",
    "shock.broken",
    "who.alone",
    "who.coalition",
    "who.minority",
    "who.junior",
    "who.opposition",
    "fallen.repealed",
    "fallen.repealed.yours",
    "fallen.weakened",
    "fallen.weakened.yours",
    "order.partner",
    "order.join",
    "order.counter",
    "order.campaign",
    "order.compromise",
];

/// The sentence `key` with its placeholders filled.
pub fn fill(t: &PoliticsTables, key: &str, values: &[(&str, &str)]) -> String {
    let mut s = t.text.get(key).cloned().unwrap_or_else(|| key.to_string());
    for (name, value) in values {
        s = s.replace(&format!("{{{name}}}"), value);
    }
    s
}

pub fn plain(t: &PoliticsTables, key: &str) -> String {
    fill(t, key, &[])
}

/// Name of a camp.
pub fn camp(t: &PoliticsTables, id: &str) -> String {
    if id == PLAYER {
        return plain(t, "camp.player");
    }
    if id == OTHER {
        return plain(t, "camp.other");
    }
    t.camp(id)
        .map_or_else(|| id.to_string(), |c| c.name.clone())
}

/// "Town camp, Industry camp and River camp".
pub fn camps(t: &PoliticsTables, ids: &[String]) -> String {
    list(t, &ids.iter().map(|id| camp(t, id)).collect::<Vec<_>>())
}

/// Names as one list.
pub fn list(t: &PoliticsTables, names: &[String]) -> String {
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => fill(t, "and", &[("a", &rest.join(", ")), ("b", last)]),
    }
}

/// A change of a law: "make stricter: Fertiliser limit (Strict: ...)".
pub fn change(
    cfg: &Config,
    t: &PoliticsTables,
    ctx: &TextContext,
    law: &str,
    kind: BillKind,
    level: f64,
    choice: Option<&str>,
) -> String {
    let Some(def) = cfg.policy(law) else {
        return law.to_string();
    };
    let setting = if def.kind == PolicyKind::Allocation {
        let c = def.choices.iter().find(|c| Some(c.id.as_str()) == choice);
        c.map_or_else(String::new, |c| c.name.clone())
    } else {
        level_text(def, level, ctx)
    };
    let key = match kind {
        BillKind::Introduce => "bill.introduce",
        BillKind::Tighten => "bill.tighten",
        BillKind::Weaken => "bill.weaken",
        BillKind::Repeal => "bill.repeal",
        BillKind::Change => "bill.change",
    };
    fill(
        t,
        key,
        &[("law", &def.name), ("level", setting.trim_end_matches('.'))],
    )
}

pub fn bill(cfg: &Config, t: &PoliticsTables, ctx: &TextContext, b: &Bill) -> String {
    change(cfg, t, ctx, &b.law, b.kind, b.level, b.choice.as_deref())
}

/// What a promise says.
pub fn promise(cfg: &Config, t: &PoliticsTables, ctx: &TextContext, p: &Promise) -> String {
    if p.veto {
        let name = cfg
            .policy(&p.law)
            .map_or(p.law.as_str(), |d| d.name.as_str());
        fill(t, "veto", &[("law", name)])
    } else {
        change(cfg, t, ctx, &p.law, p.kind, p.level, p.choice.as_deref())
    }
}

/// The message of an event of this module; `None` for the events of others.
pub fn message(cfg: &Config, ctx: &TextContext, e: &Event) -> Option<String> {
    let t = cfg.politics.as_ref()?;
    let of = |b: &BillText| change(cfg, t, ctx, &b.law, b.kind, b.level, b.choice.as_deref());
    let law = |id: &str| cfg.policy(id).map_or(id.to_string(), |d| d.name.clone());
    let percent = |p: f64| format!("{:.0}", 100.0 * p);
    Some(match e {
        Event::Government {
            role,
            camps: ids,
            own,
            all,
            majority,
        } => {
            let key = match role {
                Role::Alone => "event.govern.alone",
                Role::Coalition => "event.govern.coalition",
                Role::Minority => "event.govern.minority",
                Role::Junior => "event.govern.junior",
                Role::Opposition if *majority => "event.govern.opposition",
                Role::Opposition => "event.govern.opposition_minority",
            };
            fill(
                t,
                key,
                &[
                    ("camps", &camps(t, ids)),
                    ("own", &own.to_string()),
                    ("all", &all.to_string()),
                ],
            )
        }
        Event::CoalitionOffer {
            junior,
            camps: ids,
            own,
            all,
        } => fill(
            t,
            if *junior {
                "event.offer.junior"
            } else {
                "event.offer.coalition"
            },
            &[
                ("camps", &camps(t, ids)),
                ("own", &own.to_string()),
                ("all", &all.to_string()),
            ],
        ),
        Event::GovernmentBill {
            bill,
            passed,
            probability,
            agreed,
            yours,
        } => {
            let key = match (passed, agreed) {
                (true, true) => "event.bill.agreed",
                (true, false) => "event.bill.passed",
                (false, _) => "event.bill.failed",
            };
            let mut s = fill(
                t,
                key,
                &[("bill", &of(bill)), ("chance", &percent(*probability))],
            );
            if *yours {
                s += &plain(t, "event.bill.yours");
            }
            s
        }
        Event::ProgrammeChanged {
            bill,
            reason,
            withdrawn,
            seasons,
        } => fill(
            t,
            if *withdrawn {
                "event.programme.withdrawn"
            } else {
                "event.programme.new"
            },
            &[
                ("reason", &plain(t, &format!("reason.{reason}"))),
                ("bill", &of(bill)),
                ("seasons", &seasons.to_string()),
            ],
        ),
        Event::Compromise {
            accepted,
            probability,
            dropped,
            supported,
        } => fill(
            t,
            if *accepted {
                "event.compromise.yes"
            } else {
                "event.compromise.no"
            },
            &[
                ("chance", &percent(*probability)),
                ("dropped", &of(dropped)),
                ("supported", &of(supported)),
            ],
        ),
        Event::PromiseKept {
            camp: c,
            law: l,
            capital,
        } => fill(
            t,
            "event.promise.kept",
            &[
                ("camps", &camp(t, c)),
                ("law", &law(l)),
                ("capital", &format!("{capital:.0}")),
            ],
        ),
        Event::PromiseBroken {
            camp: c,
            law: l,
            capital,
        } => fill(
            t,
            "event.promise.broken",
            &[
                ("camps", &camp(t, c)),
                ("law", &law(l)),
                ("capital", &format!("{capital:.0}")),
            ],
        ),
        Event::CoalitionEnded { camp: c, seasons } => fill(
            t,
            "event.coalition.ended",
            &[("camps", &camp(t, c)), ("seasons", &seasons.to_string())],
        ),
        _ => return None,
    })
}
