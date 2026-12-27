//! Governments of real parties, when the voter model holds the elections (`voters::coupling`). The seats and the party that forms the
//! government come from the model; partners, offers and promises follow the rules of [`super::coalition`].

use super::coalition::{self, Offer, Promise, agreement, by_size, conditions, government_event};
use super::tables::PoliticsTables;
use super::{PLAYER, Role, agenda, chamber};
use crate::data::Config;
use crate::state::CountryState;
use crate::turn::Event;
use crate::voters::coupling::{self, National};
use crate::voters::model::{CAMPS, Government};

/// Id of a camp or party in the tables: the player's party under its own id, a new party under none.
fn real<'a>(st: &'a CountryState, id: &'a str) -> &'a str {
    if id == PLAYER {
        st.elections
            .as_ref()
            .and_then(|e| e.party_id())
            .unwrap_or(PLAYER)
    } else {
        id
    }
}

/// How much `lead` wants `other` as a partner: the agreement on laws, and more when both have governed together in the record.
fn wish(cfg: &Config, st: &CountryState, lead: &str, other: &str) -> f64 {
    let (a, b) = (real(st, lead), real(st, other));
    let Some(v) = &cfg.voters else {
        return 0.0;
    };
    let index = |id: &str| CAMPS.iter().position(|c| *c == id);
    let together = |a: usize, b: usize| {
        let all = |g: &Government, x: usize| g.head == x || g.partners.contains(&x);
        let mut nation = v.governments.iter().filter(|g| g.1 == 0);
        nation.any(|g| all(&g.2, a) && all(&g.2, b))
    };
    let before = index(a).zip(index(b)).is_some_and(|(a, b)| together(a, b));
    let bonus = v
        .coupling
        .as_ref()
        .map_or(0.0, |t| t.rules.partners_before.get());
    agreement(cfg, st, a, b) + if before { bonus } else { 0.0 }
}

/// The partners that `lead` takes among `others`: one that gives a majority, else the most wanted first until there is one.
fn partners(
    cfg: &Config,
    st: &CountryState,
    lead: &str,
    others: &[(String, u32)],
    majority: u32,
) -> Vec<String> {
    let mut have = st.politics.seats_of(lead);
    let mut rest: Vec<(f64, &(String, u32))> = others
        .iter()
        .filter(|o| o.1 > 0)
        .map(|o| (wish(cfg, st, lead, &o.0), o))
        .collect();
    let mut out = Vec::new();
    while have < majority && !rest.is_empty() {
        let any = rest.iter().any(|r| have + r.1.1 >= majority);
        let best = (0..rest.len())
            .filter(|i| !any || have + rest[*i].1.1 >= majority)
            .max_by(|a, b| rest[*a].0.total_cmp(&rest[*b].0).then(b.cmp(a)))
            .expect("not empty");
        let (_, (id, seats)) = rest.remove(best);
        out.push(id.clone());
        have += seats;
    }
    out
}

/// The government of the start of a campaign, as the record has it.
pub fn in_office(cfg: &Config, st: &mut CountryState, seats: Vec<(String, u32)>, g: &Government) {
    let Some((t, party)) = cfg
        .politics
        .as_ref()
        .zip(st.elections.as_ref().map(|e| e.party))
    else {
        return;
    };
    let name = |i: &usize| CAMPS[*i].to_string();
    let all = std::iter::once(&g.head).chain(&g.partners);
    let camps: Vec<String> = all.filter(|i| **i != party).map(name).collect();
    st.politics.seats = seats;
    st.politics.camps = camps;
    let (_, majority) = chamber(t, st);
    st.politics.role = if g.head == party {
        match (
            g.partners.is_empty(),
            st.politics.seats_of(PLAYER) >= majority,
        ) {
            (false, _) => Role::Coalition,
            (true, true) => Role::Alone,
            (true, false) => Role::Minority,
        }
    } else if g.partners.contains(&party) {
        Role::Junior
    } else {
        Role::Opposition
    };
    st.opposition_since = (st.politics.role == Role::Opposition).then_some(st.season);
    if !st.politics.role.leads() {
        agenda::write_programme(cfg, st);
    }
    if st.politics.role == Role::Junior && super::office::administers(cfg, st) {
        let field = &t.junior.field;
        st.politics.bills.retain(|b| !field.contains(&b.law));
    }
    st.politics.history.clear();
    st.politics.note_term(st.season);
}

/// Demands and vetoes of two partners at once: the first demand and the first veto of each, and no demand that the other rules out.
fn both(cfg: &Config, t: &PoliticsTables, st: &CountryState, camps: [&str; 2]) -> Vec<Promise> {
    let mut out: Vec<Promise> = Vec::new();
    for camp in camps {
        let all = conditions(cfg, t, st, camp);
        for veto in [false, true] {
            out.extend(all.iter().find(|p| p.veto == veto).cloned());
        }
    }
    let ruled: Vec<String> = out
        .iter()
        .filter(|p| p.veto)
        .map(|p| p.law.clone())
        .collect();
    out.retain(|p| p.veto || p.kind.cuts() || !ruled.contains(&p.law));
    let mut seen: Vec<(String, bool)> = Vec::new();
    out.retain(|p| {
        let key = (p.law.clone(), p.veto);
        let new = !seen.contains(&key);
        seen.push(key);
        new
    });
    out
}

/// Seats and government after a national election of the voter model.
pub fn after(
    cfg: &Config,
    st: &mut CountryState,
    n: &National,
    capital_lost: f64,
    events: &mut Vec<Event>,
) {
    let (Some(t), Some(s)) = (&cfg.politics, &st.elections) else {
        return;
    };
    let Some(held) = s.last_national() else {
        return;
    };
    let seats = coupling::seat_list(s, &held.seats);
    let lead = coupling::id(s, n.head);
    let p = &mut st.politics;
    p.seats = seats;
    p.bills.clear();
    p.offers.clear();
    p.promises.clear();
    p.camps.clear();
    p.reacted.clear();
    p.broken = 0;
    p.capital_lost = capital_lost;
    let (all, majority) = chamber(t, st);
    let own = st.politics.seats_of(PLAYER);
    let others = by_size(&st.politics.seats);
    if n.leads {
        if own >= majority {
            st.politics.role = Role::Alone;
            events.push(government_event(st, t));
        } else {
            st.politics.role = Role::Minority;
            st.politics.offers = offers(cfg, t, st, &others, majority);
            if st.politics.offers.is_empty() {
                events.push(government_event(st, t));
            } else {
                let offers = &st.politics.offers;
                events.push(Event::CoalitionOffer {
                    junior: false,
                    camps: offers.iter().map(|o| o.camp.clone()).collect(),
                    own,
                    all,
                });
            }
        }
    } else {
        st.politics.role = Role::Opposition;
        // Whom the leading party would take if it could choose among all, and whom it has when the player declines.
        let rest: Vec<(String, u32)> = others.iter().filter(|o| o.0 != lead).cloned().collect();
        let mut every = rest.clone();
        if own > 0 {
            every.push((PLAYER.into(), own));
        }
        let wanted = partners(cfg, st, &lead, &every, majority);
        let without = partners(cfg, st, &lead, &rest, majority);
        st.politics.camps = std::iter::once(lead.clone()).chain(without).collect();
        agenda::write_programme(cfg, st);
        events.push(government_event(st, t));
        if wanted.iter().any(|c| c == PLAYER) {
            let also: Vec<String> = wanted.into_iter().filter(|c| c != PLAYER).collect();
            let sum = |c: &String| st.politics.seats_of(c);
            let seats = own + sum(&lead) + also.iter().map(sum).sum::<u32>();
            st.politics.offers.push(Offer {
                camp: lead.clone(),
                junior: true,
                also,
                seats,
                promises: Vec::new(),
            });
            events.push(Event::CoalitionOffer {
                junior: true,
                camps: vec![lead],
                own,
                all,
            });
        }
    }
    let season = st.season;
    st.politics.note_term(season);
}

/// The partners with whom the player's party has a majority: single ones, or pairs when no single one is enough.
fn offers(
    cfg: &Config,
    t: &PoliticsTables,
    st: &CountryState,
    others: &[(String, u32)],
    majority: u32,
) -> Vec<Offer> {
    let own = st.politics.seats_of(PLAYER);
    let enough = |s: u32| own + s >= majority;
    let single: Vec<Offer> = others
        .iter()
        .filter(|(_, s)| enough(*s))
        .map(|(camp, s)| Offer {
            camp: camp.clone(),
            junior: false,
            also: Vec::new(),
            seats: own + s,
            promises: conditions(cfg, t, st, camp),
        })
        .collect();
    if !single.is_empty() {
        return single;
    }
    let mut out: Vec<Offer> = Vec::new();
    for (i, (a, sa)) in others.iter().enumerate() {
        // The partner that agrees most with the first one; each pair once.
        let second = others[i + 1..]
            .iter()
            .filter(|(_, s)| enough(sa + s))
            .max_by(|x, y| {
                let of = |b: &str| wish(cfg, st, a, b);
                of(&x.0).total_cmp(&of(&y.0))
            });
        if let Some((b, sb)) = second {
            out.push(Offer {
                camp: a.clone(),
                junior: false,
                also: vec![b.clone()],
                seats: own + sa + sb,
                promises: both(cfg, t, st, [a, b]),
            });
        }
    }
    out
}

/// The parties of an offer.
pub fn members(o: &coalition::Offer) -> Vec<String> {
    std::iter::once(o.camp.clone())
        .chain(o.also.iter().cloned())
        .collect()
}
