//! What the camps want, and the programme of a government without the player.
//!
//! The support of a camp for a change of a law is the change of the target approval of the people it
//! stands for ([`camp_support`]); that of a government is the mean over its camps by seats. A
//! **programme** holds the 2 to 4 changes with the highest score (support of the government and, with
//! less weight, of the country), each with the season of its vote. A law that any camp of the
//! government wants is never cut back; a partner that loses too much blocks a new law; a law that was
//! voted on rests for years. So no law goes back and forth with every election.
//!
//! A bill passes with the chance of [`chance`]. The player lowers it with a motion against it and with
//! campaigns in groups that lose by it, or buys a bill off with the support for another one
//! ([`compromise_chance`]). After an event the government changes its programme ([`react`]).

use serde::{Deserialize, Serialize};

use super::tables::{CampDef, IntroduceLaw, PoliticsTables};
use super::{Fallen, PLAYER, Role, decided, is_default};
use crate::data::{Config, PolicyDef, PolicyKind};
use crate::opposition::public_support;
use crate::policy::{self, stance_points};
use crate::rng;
use crate::state::{CountryState, Pending};
use crate::turn::Event;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BillKind {
    #[default]
    Introduce,
    Tighten,
    Weaken,
    Repeal,
    /// Another choice of a law with choices.
    Change,
}

impl BillKind {
    /// Whether it takes something away from a law in force.
    pub fn cuts(self) -> bool {
        matches!(self, Self::Weaken | Self::Repeal)
    }
}

/// A bill of the programme.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bill {
    pub id: u32,
    pub law: String,
    pub kind: BillKind,
    pub level: f64,
    pub choice: Option<String>,
    /// Season at the end of which parliament votes on it.
    pub vote_season: u32,
    /// Event that brought it into the programme, empty for the first programme.
    pub reason: String,
    /// What the player has set against it.
    pub pressure: f64,
    pub countered: bool,
    pub campaigned: Vec<String>,
    /// The player votes for it (compromise).
    pub agreed: bool,
    /// The government has refused to give it up.
    pub refused: bool,
}

/// A change of a law that a set of camps wants.
#[derive(Clone, Debug, PartialEq)]
pub struct Wish {
    pub law: String,
    pub kind: BillKind,
    pub level: f64,
    pub choice: Option<String>,
    /// Support of the camps and of the country, points.
    pub support: f64,
    pub public: f64,
}

fn logistic(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// Change of the target approval of the people `camp` stands for when the law moves from `from` to
/// `to`, points.
pub fn camp_support(
    cfg: &Config,
    st: &CountryState,
    camp: &CampDef,
    def: &PolicyDef,
    from: (f64, Option<&str>),
    to: (f64, Option<&str>),
) -> f64 {
    let now = stance_points(def, from.0, from.1);
    let next = stance_points(def, to.0, to.1);
    let of = |v: &[(String, f64)], id: &str| -> f64 {
        v.iter().filter(|s| s.0 == id).map(|s| s.1).sum()
    };
    let (mut sum, mut weight) = (0.0, 0.0);
    for part in &camp.groups {
        let Some(g) = st.group(&part.group) else {
            continue;
        };
        let w = part.share * g.share * cfg.group(&g.id).map_or(1.0, |d| d.influence);
        sum += w * (of(&next, &g.id) - of(&now, &g.id));
        weight += w;
    }
    if weight > 0.0 { sum / weight } else { 0.0 }
}

/// Camps of a government with their seats as weights.
fn weights<'a>(
    t: &'a PoliticsTables,
    st: &CountryState,
    camps: &[String],
) -> Vec<(&'a CampDef, f64)> {
    camps
        .iter()
        .filter_map(|id| Some((t.camp(id)?, f64::from(st.politics.seats_of(id)).max(1.0))))
        .collect()
}

/// Support of every camp and the mean by seats for a change against the law as decided.
fn support_of(
    cfg: &Config,
    st: &CountryState,
    camps: &[(&CampDef, f64)],
    def: &PolicyDef,
    to: (f64, Option<&str>),
) -> (f64, f64) {
    let Some(ps) = st.policy(&def.id) else {
        return (0.0, 0.0);
    };
    let (level, choice) = decided(ps);
    let (mut least, mut sum, mut weight) = (f64::INFINITY, 0.0, 0.0);
    for (camp, w) in camps {
        let s = camp_support(cfg, st, camp, def, (level, choice.as_deref()), to);
        least = least.min(s);
        sum += w * s;
        weight += w;
    }
    (least, if weight > 0.0 { sum / weight } else { 0.0 })
}

/// Support of the government in office for `level`/`choice` of a law, points.
pub fn government_support(
    cfg: &Config,
    st: &CountryState,
    def: &PolicyDef,
    level: f64,
    choice: Option<&str>,
) -> f64 {
    let Some(t) = &cfg.politics else {
        return 0.0;
    };
    let camps = weights(t, st, &st.politics.camps);
    support_of(cfg, st, &camps, def, (level, choice)).1
}

/// The level of `def` at `share` of the way from "not in force" to the strictest setting.
fn at_share(def: &PolicyDef, share: f64) -> f64 {
    def.default + share * (def.max - def.default)
}

/// Whether a government may propose `l` now: its time has come and the fund can pay it.
fn in_reach(cfg: &Config, t: &PoliticsTables, st: &CountryState, l: &IntroduceLaw) -> bool {
    let def = cfg.policy(&l.law);
    st.year() >= l.from_year
        && def.is_some()
        && (!l.needs_reserve || st.debt_meur < -t.introduce.min_reserve_gdp * st.gdp_meur_year)
}

/// The cut of a law in force: repealed when the camps gain much by it and the country bears it,
/// else weakened. `None` when a camp would lose by it or nobody gains.
fn cut(
    cfg: &Config,
    t: &PoliticsTables,
    st: &CountryState,
    camps: &[(&CampDef, f64)],
    def: &PolicyDef,
    (tolerance, least_gain): (f64, f64),
) -> Option<Wish> {
    let a = &t.agenda;
    let (level, choice) = decided(st.policy(&def.id)?);
    let wish = |kind, level: f64, choice: Option<String>| {
        let (least, support) = support_of(cfg, st, camps, def, (level, choice.as_deref()));
        let public = public_support(cfg, st, def, level, choice.as_deref());
        (least >= -tolerance && support >= least_gain).then(|| Wish {
            law: def.id.clone(),
            kind,
            level,
            choice,
            support,
            public,
        })
    };
    if def.kind == PolicyKind::Allocation {
        if choice == def.default_choice {
            return None;
        }
        return wish(BillKind::Repeal, 0.0, def.default_choice.clone());
    }
    if level <= def.default + 1e-9 {
        return None;
    }
    let all = wish(BillKind::Repeal, def.default, None)?;
    // A law that is weak already goes altogether.
    let weak = level - def.default <= 0.3 * (def.max - def.default);
    if weak || (all.support >= a.repeal_from && all.public >= -a.repeal_public_loss) {
        return Some(all);
    }
    let left = def.default + (1.0 - a.weaken_share) * (level - def.default);
    wish(BillKind::Weaken, left, None)
}

/// A new or stricter law that the camps want, or at least bear.
fn raise(
    cfg: &Config,
    st: &CountryState,
    camps: &[(&CampDef, f64)],
    l: &IntroduceLaw,
    (tolerance, least_gain): (f64, f64),
) -> Option<Wish> {
    let def = cfg.policy(&l.law)?;
    let (level, choice) = decided(st.policy(&l.law)?);
    let wish = |kind, level: f64, choice: Option<String>| {
        let (least, support) = support_of(cfg, st, camps, def, (level, choice.as_deref()));
        (least >= -tolerance && support >= least_gain).then(|| Wish {
            law: def.id.clone(),
            kind,
            level,
            public: public_support(cfg, st, def, level, choice.as_deref()),
            choice,
            support,
        })
    };
    if def.kind == PolicyKind::Allocation {
        let kind = if choice == def.default_choice {
            BillKind::Introduce
        } else {
            BillKind::Change
        };
        return def
            .choices
            .iter()
            .filter(|c| {
                Some(&c.id) != choice.as_ref() && Some(&c.id) != def.default_choice.as_ref()
            })
            .filter_map(|c| wish(kind, 0.0, Some(c.id.clone())))
            .max_by(|a, b| a.support.total_cmp(&b.support));
    }
    let (first, strict) = (at_share(def, l.level), at_share(def, l.strict));
    if level <= def.default + 1e-9 {
        wish(BillKind::Introduce, first, None)
    } else if level < first - 1e-9 {
        wish(BillKind::Tighten, first, None)
    } else if level < strict - 1e-9 {
        wish(BillKind::Tighten, strict, None)
    } else {
        None
    }
}

/// What the camps want to change now, at most one change per law, in the order of the laws.
pub fn wishes(cfg: &Config, st: &CountryState, camps: &[String], least_gain: f64) -> Vec<Wish> {
    let Some(t) = &cfg.politics else {
        return Vec::new();
    };
    let camps = weights(t, st, camps);
    if camps.is_empty() {
        return Vec::new();
    }
    let free = |id: &str| !st.politics.rests(id, st.season);
    cfg.policies
        .iter()
        .filter(|d| free(&d.id))
        .filter_map(|def| {
            let up = t
                .introduce
                .law
                .iter()
                .find(|l| l.law == def.id && !l.only_after && in_reach(cfg, t, st, l))
                .and_then(|l| raise(cfg, st, &camps, l, (t.agenda.tolerance, least_gain)));
            let down = cut(cfg, t, st, &camps, def, (0.0, least_gain));
            match (up, down) {
                (Some(u), Some(d)) => Some(if u.support > d.support { u } else { d }),
                (u, d) => u.or(d),
            }
        })
        .collect()
}

fn new_bill(st: &mut CountryState, w: Wish, vote_season: u32, reason: &str) -> Bill {
    st.politics.next_bill += 1;
    Bill {
        id: st.politics.next_bill,
        law: w.law,
        kind: w.kind,
        level: w.level,
        choice: w.choice,
        vote_season,
        reason: reason.to_string(),
        ..Bill::default()
    }
}

/// Gives the government of the camps in `Politics::camps` its programme for the term.
pub fn write_programme(cfg: &Config, st: &mut CountryState) {
    st.politics.bills.clear();
    let Some(t) = &cfg.politics else {
        return;
    };
    let a = &t.agenda;
    let camps = st.politics.camps.clone();
    let mut list = wishes(cfg, st, &camps, a.min_support);
    if list.len() < a.items_min {
        list = wishes(cfg, st, &camps, 1e-6);
        list.sort_by(|x, y| y.support.total_cmp(&x.support));
        list.truncate(a.items_min);
    }
    let mut scored: Vec<(f64, Wish)> = list
        .into_iter()
        .map(|w| {
            let luck = a.jitter * (2.0 * rng::next_f64(&mut st.politics.rng) - 1.0);
            (w.support + a.public_weight * w.public + luck, w)
        })
        .collect();
    scored.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut at = st.season + a.first_vote;
    for (_, w) in scored.into_iter().take(a.items_max) {
        // The last season of the term votes too: the election follows at its end.
        if at >= st.next_election_season {
            break;
        }
        let bill = new_bill(st, w, at, "");
        st.politics.bills.push(bill);
        at += a.spacing;
    }
}

/// Chance that parliament passes a bill.
pub fn chance(cfg: &Config, st: &CountryState, bill: &Bill) -> f64 {
    let (Some(t), Some(def)) = (&cfg.politics, cfg.policy(&bill.law)) else {
        return 0.0;
    };
    let v = &t.vote;
    if bill.agreed {
        return 1.0;
    }
    if st.politics.role == Role::Junior {
        // The player's seats vote with the government.
        return v.max_chance;
    }
    let public = public_support(cfg, st, def, bill.level, bill.choice.as_deref());
    v.max_chance * logistic((v.base + v.public_weight * public - bill.pressure) / v.spread)
}

/// Groups that lose by the bill: id and points, the largest loss for the country first.
pub fn losers(cfg: &Config, st: &CountryState, bill: &Bill) -> Vec<(String, f64)> {
    let (Some(def), Some(ps)) = (cfg.policy(&bill.law), st.policy(&bill.law)) else {
        return Vec::new();
    };
    let now = stance_points(def, ps.level, ps.choice.as_deref());
    let next = stance_points(def, bill.level, bill.choice.as_deref());
    let of = |v: &[(String, f64)], id: &str| -> f64 {
        v.iter().filter(|s| s.0 == id).map(|s| s.1).sum()
    };
    let mut out: Vec<(String, f64)> = st
        .groups
        .iter()
        .map(|g| (g.id.clone(), of(&next, &g.id) - of(&now, &g.id)))
        .filter(|x| x.1 < -0.5)
        .collect();
    out.sort_by(|a, b| {
        (group_weight(cfg, st, &a.0) * a.1).total_cmp(&(group_weight(cfg, st, &b.0) * b.1))
    });
    out
}

/// Share of a group in the country by size and influence.
fn group_weight(cfg: &Config, st: &CountryState, id: &str) -> f64 {
    let w = |g: &crate::state::GroupState| g.share * cfg.group(&g.id).map_or(1.0, |d| d.influence);
    let all: f64 = st.groups.iter().map(w).sum();
    st.group(id).map_or(0.0, |g| w(g) / all.max(1e-9))
}

/// Pressure and political capital of a motion against the bill.
pub fn counter_terms(cfg: &Config, st: &CountryState, bill: &Bill) -> (f64, f64) {
    let (Some(t), Some(def)) = (&cfg.politics, cfg.policy(&bill.law)) else {
        return (0.0, 0.0);
    };
    let v = &t.vote;
    (
        v.counter_pressure * st.mean_approval(cfg) / 50.0,
        v.counter_capital * def.capital_cost,
    )
}

/// Pressure and political capital of a campaign against the bill in a group.
pub fn campaign_terms(cfg: &Config, st: &CountryState, bill: &Bill, group: &str) -> (f64, f64) {
    let Some(t) = &cfg.politics else {
        return (0.0, 0.0);
    };
    let v = &t.vote;
    let loss = losers(cfg, st, bill)
        .iter()
        .find(|x| x.0 == group)
        .map_or(0.0, |x| -x.1);
    (
        v.campaign_base + v.campaign_share * loss * group_weight(cfg, st, group),
        v.campaign_capital,
    )
}

/// Chance that the government gives up `drop` for the player's votes for `support`.
pub fn compromise_chance(cfg: &Config, st: &CountryState, drop: &Bill, support: &Bill) -> f64 {
    let Some(t) = &cfg.politics else {
        return 0.0;
    };
    let v = &t.vote;
    let gain = |b: &Bill| {
        cfg.policy(&b.law).map_or(0.0, |d| {
            government_support(cfg, st, d, b.level, b.choice.as_deref())
        })
    };
    // Votes are worth more for a bill that could fail.
    let worth = gain(support) * (2.0 - chance(cfg, st, support));
    v.compromise_max * logistic((v.compromise_base + worth - gain(drop)) / v.compromise_spread)
}

fn pay(st: &mut CountryState, capital: f64) -> Result<(), String> {
    if st.political_capital < capital {
        return Err(format!(
            "not enough political capital ({capital:.1} needed, {:.1} available)",
            st.political_capital
        ));
    }
    st.political_capital -= capital;
    Ok(())
}

fn open_bill(st: &CountryState, id: u32) -> Result<usize, String> {
    let i = st.politics.bills.iter().position(|b| b.id == id);
    let i = i.ok_or("no such bill in the programme")?;
    if st.politics.bills[i].agreed {
        return Err("you have agreed to vote for this bill".into());
    }
    Ok(i)
}

/// A motion against a bill: takes the capital and adds the pressure.
pub fn counter(cfg: &Config, st: &mut CountryState, id: u32) -> Result<(), String> {
    let i = open_bill(st, id)?;
    if st.politics.role != Role::Opposition {
        return Err("a partner does not vote against its own government".into());
    }
    if st.politics.bills[i].countered {
        return Err("your motion against this bill is tabled already".into());
    }
    let (pressure, capital) = counter_terms(cfg, st, &st.politics.bills[i]);
    pay(st, capital)?;
    let b = &mut st.politics.bills[i];
    b.pressure += pressure;
    b.countered = true;
    Ok(())
}

/// A campaign against a bill in a group that loses by it, once per group.
pub fn campaign(cfg: &Config, st: &mut CountryState, id: u32, group: &str) -> Result<(), String> {
    let i = open_bill(st, id)?;
    if st.politics.role != Role::Opposition {
        return Err("a partner does not campaign against its own government".into());
    }
    let b = &st.politics.bills[i];
    if b.campaigned.iter().any(|g| g == group) {
        return Err("you have campaigned in this group already".into());
    }
    if !losers(cfg, st, b).iter().any(|x| x.0 == group) {
        return Err("this group does not lose by the bill".into());
    }
    let (pressure, capital) = campaign_terms(cfg, st, b, group);
    pay(st, capital)?;
    let b = &mut st.politics.bills[i];
    b.pressure += pressure;
    b.campaigned.push(group.to_string());
    Ok(())
}

/// Whether the two bills can be traded, and what the offer costs.
pub fn check_compromise(
    cfg: &Config,
    st: &CountryState,
    drop: u32,
    support: u32,
) -> Result<f64, String> {
    let t = cfg.politics.as_ref().ok_or("no politics")?;
    let (a, b) = (open_bill(st, drop)?, open_bill(st, support)?);
    if a == b {
        return Err("a compromise needs two bills".into());
    }
    if st.politics.bills[a].refused {
        return Err("the government has refused to give this bill up".into());
    }
    Ok(t.vote.compromise_capital)
}

/// Offers the player's votes for `support` in exchange for `drop`.
pub fn compromise(
    cfg: &Config,
    st: &mut CountryState,
    drop: u32,
    support: u32,
) -> Result<Event, String> {
    let capital = check_compromise(cfg, st, drop, support)?;
    let find = |st: &CountryState, id| st.politics.bill(id).cloned().expect("checked");
    let (dropped, supported) = (find(st, drop), find(st, support));
    let p = compromise_chance(cfg, st, &dropped, &supported);
    pay(st, capital)?;
    let accepted = rng::next_f64(&mut st.politics.rng) < p;
    if accepted {
        let rest = cfg.politics.as_ref().map_or(0, |t| t.agenda.rest_failed);
        st.politics.bills.retain(|b| b.id != drop);
        let until = st.season + rest;
        st.politics.lay_to_rest(&dropped.law, until);
    }
    for b in &mut st.politics.bills {
        if b.id == support {
            b.agreed |= accepted;
        } else if b.id == drop {
            b.refused = true;
        }
    }
    Ok(Event::Compromise {
        accepted,
        probability: p,
        dropped: (&dropped).into(),
        supported: (&supported).into(),
    })
}

/// Whether the bill still changes the law as it stands now in the way it says.
fn still_makes_sense(cfg: &Config, st: &CountryState, b: &Bill) -> bool {
    let (Some(def), Some(ps)) = (cfg.policy(&b.law), st.policy(&b.law)) else {
        return false;
    };
    let (level, choice) = decided(ps);
    if def.kind == PolicyKind::Allocation {
        return choice != b.choice;
    }
    if b.kind.cuts() {
        level > b.level + 1e-9
    } else {
        level < b.level - 1e-9
    }
}

/// The votes of the season: every bill that is due. Returns the administrative cost the fund pays,
/// million EUR.
pub fn votes(cfg: &Config, st: &mut CountryState, events: &mut Vec<Event>) -> f64 {
    let Some(t) = &cfg.politics else {
        return 0.0;
    };
    if !st.politics.others_lead() {
        return 0.0;
    }
    let mut money = 0.0;
    let now = st.season;
    // The player may have changed a law meanwhile: a bill without an object goes.
    let kept: Vec<Bill> = st.politics.bills.clone();
    let kept = kept.into_iter().filter(|b| still_makes_sense(cfg, st, b));
    st.politics.bills = kept.collect();
    let (due, open): (Vec<Bill>, Vec<Bill>) = std::mem::take(&mut st.politics.bills)
        .into_iter()
        .partition(|b| b.vote_season <= now);
    st.politics.bills = open;
    for b in due {
        let p = chance(cfg, st, &b);
        let passed = rng::next_f64(&mut st.politics.rng) < p;
        let yours = b.kind.cuts() && !st.politics.government_laws.contains(&b.law);
        events.push(Event::GovernmentBill {
            bill: (&b).into(),
            passed,
            probability: p,
            agreed: b.agreed,
            yours: passed && yours,
        });
        let a = &t.agenda;
        let rest = if passed { a.rest_passed } else { a.rest_failed };
        st.politics.lay_to_rest(&b.law, now + rest);
        if passed {
            money += pass(cfg, st, &b, yours);
        }
    }
    money
}

/// Makes a passed bill law and returns its administrative cost, million EUR.
fn pass(cfg: &Config, st: &mut CountryState, b: &Bill, yours: bool) -> f64 {
    let Some(def) = cfg.policy(&b.law) else {
        return 0.0;
    };
    let delay = policy::law_delay(cfg, st, def);
    let Some(ps) = st.policies.iter_mut().find(|p| p.id == b.law) else {
        return 0.0;
    };
    if b.kind == BillKind::Repeal {
        ps.level = def.default;
        ps.choice.clone_from(&def.default_choice);
        ps.pending = None;
    } else {
        ps.pending = Some(Pending {
            level: b.level,
            choice: b.choice.clone(),
            seasons_left: delay.max(1),
        });
    }
    let p = &mut st.politics;
    if b.kind.cuts() {
        p.fallen.push(Fallen {
            season: st.season,
            law: b.law.clone(),
            repealed: b.kind == BillKind::Repeal,
            yours,
            camps: p.camps.clone(),
        });
    } else if !p.government_laws.contains(&b.law) {
        p.government_laws.push(b.law.clone());
    }
    if b.kind == BillKind::Repeal {
        p.government_laws.retain(|l| *l != b.law);
        0.0
    } else {
        def.money_cost_meur
    }
}

/// What happened in a season, for [`react`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trouble {
    pub drought: bool,
    pub flood: bool,
    pub outbreak: bool,
    pub debt: bool,
}

/// The government answers the events of the season, each once per term: it withdraws a bill that
/// would weaken a law against the trouble, else it takes such a law up.
pub fn react(cfg: &Config, st: &mut CountryState, trouble: Trouble, events: &mut Vec<Event>) {
    let Some(t) = &cfg.politics else {
        return;
    };
    if st.politics.role != Role::Opposition || !st.politics.enabled {
        return;
    }
    let happened = |id: &str| match id {
        "drought" => trouble.drought,
        "flood" => trouble.flood,
        "outbreak" => trouble.outbreak,
        "debt" => trouble.debt,
        _ => false,
    };
    for e in t.react.event.iter().filter(|e| happened(&e.id)) {
        if st.politics.reacted.contains(&e.id) {
            continue;
        }
        let against = |b: &Bill| {
            !b.agreed
                && ((b.kind.cuts() && e.stricter.contains(&b.law))
                    || (!b.kind.cuts() && e.looser.contains(&b.law)))
        };
        if let Some(i) = st.politics.bills.iter().position(against) {
            let b = st.politics.bills.remove(i);
            st.politics.reacted.push(e.id.clone());
            // It does not come back with the next programme.
            let until = st.season + t.agenda.rest_failed;
            st.politics.lay_to_rest(&b.law, until);
            events.push(Event::ProgrammeChanged {
                bill: (&b).into(),
                reason: e.id.clone(),
                withdrawn: true,
                seasons: 0,
            });
            continue;
        }
        // The vote is at the end of a later season of the same term.
        let vote = st.season + t.react.vote_after;
        if vote >= st.next_election_season {
            continue;
        }
        let Some(wish) = answer(cfg, t, st, e) else {
            continue;
        };
        st.politics.reacted.push(e.id.clone());
        if st.politics.bills.len() >= t.agenda.items_max
            && let Some(i) = st.politics.bills.iter().rposition(|b| !b.agreed)
        {
            st.politics.bills.remove(i);
        }
        let bill = new_bill(st, wish, vote, &e.id);
        events.push(Event::ProgrammeChanged {
            bill: (&bill).into(),
            reason: e.id.clone(),
            withdrawn: false,
            seasons: t.react.vote_after,
        });
        st.politics.bills.push(bill);
        st.politics.bills.sort_by_key(|b| b.vote_season);
    }
}

/// The first law that answers the event and that every camp of the government bears.
fn answer(
    cfg: &Config,
    t: &PoliticsTables,
    st: &CountryState,
    e: &super::tables::EventLaws,
) -> Option<Wish> {
    let camps = weights(t, st, &st.politics.camps);
    let limits = (t.react.tolerance, -t.react.tolerance);
    let free = |id: &String| {
        !st.politics.rests(id, st.season) && !st.politics.bills.iter().any(|b| b.law == *id)
    };
    let looser = e
        .looser
        .iter()
        .filter(|id| free(id))
        .filter_map(|id| cut(cfg, t, st, &camps, cfg.policy(id)?, limits));
    let stricter = e.stricter.iter().filter(|id| free(id)).filter_map(|id| {
        let l = t.introduce.law.iter().find(|l| l.law == *id)?;
        let wish = raise(cfg, st, &camps, l, limits)?;
        in_reach(cfg, t, st, l).then_some(wish)
    });
    looser.chain(stricter).next()
}

/// The events of the season that a government answers.
pub fn trouble(
    cfg: &Config,
    st: &CountryState,
    summary: &crate::summary::SeasonSummary,
    flood_damage_meur: f64,
    outbreak: bool,
    debt_years: f64,
) -> Trouble {
    use upstream_sim::water_use::allocate::Sector;
    let Some(t) = &cfg.politics else {
        return Trouble::default();
    };
    let r = &t.react;
    let short = summary
        .shortage_frac(Sector::Household)
        .max(summary.shortage_frac_of(&[Sector::Agriculture, Sector::Livestock]));
    Trouble {
        drought: short > r.drought_shortage,
        flood: flood_damage_meur > r.flood_damage_gdp * st.gdp_meur_year,
        outbreak,
        debt: debt_years > r.debt_years,
    }
}

/// Where every camp stands on `level`/`choice` of a law against the law as decided: camp, points.
pub fn stands(
    cfg: &Config,
    st: &CountryState,
    def: &PolicyDef,
    level: f64,
    choice: Option<&str>,
) -> Vec<(String, f64)> {
    let (Some(t), Some(ps)) = (&cfg.politics, st.policy(&def.id)) else {
        return Vec::new();
    };
    let (now, now_choice) = decided(ps);
    let same = if def.kind == PolicyKind::Allocation {
        now_choice.as_deref() == choice
    } else {
        (now - level).abs() < 1e-9
    };
    // Without a change: the law in force against none, or the strictest one when none is in force.
    let (from, to) = if !same {
        ((now, now_choice.as_deref()), (level, choice))
    } else if is_default(def, now, now_choice.as_deref()) {
        (
            (def.default, def.default_choice.as_deref()),
            (def.max, None),
        )
    } else {
        (
            (def.default, def.default_choice.as_deref()),
            (now, now_choice.as_deref()),
        )
    };
    // With real parties the player's own one is not among the others.
    let own = st.elections.as_ref().and_then(|e| e.party_id());
    t.sitting(st)
        .iter()
        .filter(|c| c.id != PLAYER && Some(c.id.as_str()) != own)
        .map(|c| (c.id.clone(), camp_support(cfg, st, c, def, from, to)))
        .collect()
}
