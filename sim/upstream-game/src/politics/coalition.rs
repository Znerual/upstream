//! Seats, the government after an election, offers, and the promises of a coalition.

use serde::{Deserialize, Serialize};

use super::agenda::{self, BillKind};
use super::tables::PoliticsTables;
use super::{Grudge, PLAYER, Role, decided, is_default};
use crate::data::{Config, PolicyKind};
use crate::policy::norm;
use crate::rng;
use crate::state::CountryState;
use crate::turn::Event;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PromiseState {
    #[default]
    Open,
    Kept,
    Broken,
}

/// What a partner asks for: a change of a law within a time, or no new or stricter law (`veto`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Promise {
    pub camp: String,
    pub veto: bool,
    pub law: String,
    pub kind: BillKind,
    pub level: f64,
    pub choice: Option<String>,
    /// Last season to keep it (demands).
    pub deadline: u32,
    pub state: PromiseState,
}

impl Promise {
    /// Whether the law at `level`/`choice` keeps this demand.
    pub fn met_by(&self, level: f64, choice: Option<&str>) -> bool {
        if self.choice.is_some() {
            return choice == self.choice.as_deref();
        }
        if self.kind.cuts() {
            level <= self.level + 1e-9
        } else {
            level >= self.level - 1e-9
        }
    }
}

/// An offer after an election: a camp that would govern with the player, or the leading camp that
/// takes the player into its government (`junior`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offer {
    pub camp: String,
    pub junior: bool,
    /// Further camps of the same government, where one partner is not enough (real parties only).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// Seats of all together.
    pub seats: u32,
    /// Demands and vetoes (empty for a junior offer).
    pub promises: Vec<Promise>,
}

/// Approval of the election day: the mean approval with the luck of the draw `u`, so that it lies
/// above the centre of `[election]` exactly when the election is won.
pub fn day_approval(cfg: &Config, approval: f64, u: f64) -> f64 {
    let u = u.clamp(1e-9, 1.0 - 1e-9);
    approval - cfg.rules.election.spread * (u / (1.0 - u)).ln()
}

/// Vote share of the player's camp at an approval on the day.
pub fn own_share(cfg: &Config, t: &PoliticsTables, day: f64) -> f64 {
    let p = &t.parliament;
    (p.win_share + p.share_per_point * (day - cfg.rules.election.centre))
        .clamp(p.share_min, p.share_max)
}

/// Seats of all camps when the player's camp gets the votes of `day`: the other votes by the size,
/// influence and discontent of the groups, camps under the entry share left out, largest remainders.
pub fn seats(cfg: &Config, t: &PoliticsTables, st: &CountryState, day: f64) -> Vec<(String, u32)> {
    let p = &t.parliament;
    let own = own_share(cfg, t, day);
    let votes: Vec<(String, f64)> = t
        .camp
        .iter()
        .map(|c| {
            let of = |x: &super::tables::CampGroup| {
                let Some(g) = st.group(&x.group) else {
                    return 0.0;
                };
                let w = g.share * cfg.group(&g.id).map_or(1.0, |d| d.influence);
                let mood = 1.0 + p.discontent_weight * (50.0 - g.approval) / 50.0;
                x.share * w * mood.max(p.discontent_min)
            };
            (c.id.clone(), c.groups.iter().map(of).sum())
        })
        .collect();
    let all: f64 = votes.iter().map(|v| v.1).sum::<f64>().max(1e-12);
    let mut share: Vec<(String, f64)> = std::iter::once((PLAYER.to_string(), own))
        .chain(votes.into_iter().map(|(id, v)| (id, (1.0 - own) * v / all)))
        .filter(|(_, s)| *s >= p.entry_share)
        .collect();
    // The votes of the camps left out go to the other camps, not to the player's: its seats stay a
    // function of the election result alone.
    let rest: f64 = share.iter().skip(1).map(|s| s.1).sum::<f64>().max(1e-12);
    for s in share.iter_mut().skip(1) {
        s.1 *= (1.0 - own) / rest;
    }
    let n = f64::from(p.seats);
    let mut out: Vec<(String, u32, f64)> = share
        .into_iter()
        .map(|(id, s)| (id, (s * n).floor() as u32, (s * n).fract()))
        .collect();
    let mut left = p.seats - out.iter().map(|x| x.1).sum::<u32>();
    let mut order: Vec<usize> = (0..out.len()).collect();
    order.sort_by(|a, b| out[*b].2.total_cmp(&out[*a].2));
    for i in order {
        if left > 0 {
            out[i].1 += 1;
            left -= 1;
        }
    }
    out.into_iter().map(|(id, s, _)| (id, s)).collect()
}

/// The largest of the other camps after the first `skip`.
pub fn largest(seats: &[(String, u32)], skip: usize) -> Option<String> {
    by_size(seats).into_iter().nth(skip).map(|s| s.0)
}

/// The other camps, the largest first.
pub(super) fn by_size(seats: &[(String, u32)]) -> Vec<(String, u32)> {
    let mut v: Vec<(String, u32)> = seats.iter().filter(|s| s.0 != PLAYER).cloned().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

/// Whether the largest camps of the region still govern together.
pub fn grand_coalition(cfg: &Config, st: &CountryState) -> bool {
    cfg.country
        .grand_coalition
        .as_ref()
        .is_some_and(|g| st.year() < g.until_year)
}

/// How much two camps want the same laws: the cosine of their support over all laws at the
/// strictest setting, -1 to 1.
pub fn agreement(cfg: &Config, st: &CountryState, a: &str, b: &str) -> f64 {
    let Some((a, b)) = cfg
        .politics
        .as_ref()
        .and_then(|t| Some((t.camp(a)?, t.camp(b)?)))
    else {
        return 0.0;
    };
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for def in cfg
        .policies
        .iter()
        .filter(|d| d.kind != PolicyKind::Allocation)
    {
        let of = |c| agenda::camp_support(cfg, st, c, def, (def.default, None), (def.max, None));
        let (x, y) = (of(a), of(b));
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    ab / (aa * bb).sqrt().max(1e-9)
}

/// The camps that govern without the player: the largest leads; the fewest partners that give a
/// majority join it, among equal numbers the one that agrees most.
pub fn others_government(cfg: &Config, t: &PoliticsTables, st: &CountryState) -> Vec<String> {
    let all = by_size(&st.politics.seats);
    let Some((lead, mut have)) = all.first().cloned() else {
        return Vec::new();
    };
    let mut camps = vec![lead.clone()];
    let mut rest: Vec<(String, u32)> = all[1..].to_vec();
    while have < t.parliament.majority && !rest.is_empty() {
        let enough = |s: u32| have + s >= t.parliament.majority;
        let any = rest.iter().any(|r| enough(r.1));
        let best = (0..rest.len())
            .filter(|i| !any || enough(rest[*i].1))
            .max_by(|a, b| {
                let of = |i: usize| agreement(cfg, st, &lead, &rest[i].0);
                of(*a).total_cmp(&of(*b))
            })
            .expect("not empty");
        let (id, s) = rest.remove(best);
        camps.push(id);
        have += s;
    }
    camps
}

/// What `camp` asks for when it joins the player: one or two changes of laws and one or two laws it
/// does not bear. In the time of the grand coalition one of each at most.
pub fn conditions(cfg: &Config, t: &PoliticsTables, st: &CountryState, camp: &str) -> Vec<Promise> {
    let c = &t.coalition;
    let most = if grand_coalition(cfg, st) { 1 } else { 2 };
    let id = [camp.to_string()];
    let mut wishes = agenda::wishes(cfg, st, &id, t.agenda.min_support);
    wishes.sort_by(|a, b| b.support.total_cmp(&a.support));
    let mut out: Vec<Promise> = wishes
        .into_iter()
        .enumerate()
        .take_while(|(i, w)| *i == 0 || w.support >= c.second_demand_from)
        .take(most)
        .map(|(_, w)| Promise {
            camp: camp.to_string(),
            veto: false,
            law: w.law,
            kind: w.kind,
            level: w.level,
            choice: w.choice,
            deadline: st.season + c.deadline,
            state: PromiseState::Open,
        })
        .collect();
    let Some(def) = t.camp(camp) else {
        return out;
    };
    // Laws of the time that the camp would lose most by.
    let mut losses: Vec<(f64, String)> = cfg
        .policies
        .iter()
        .filter(|p| p.kind != PolicyKind::Allocation && !out.iter().any(|d| d.law == p.id))
        .filter(|p| {
            let l = t.introduce.law.iter().find(|l| l.law == p.id);
            l.is_some_and(|l| l.from_year <= st.year())
        })
        .filter_map(|p| {
            let (level, _) = decided(st.policy(&p.id)?);
            if level >= p.max - 1e-9 {
                return None;
            }
            let s = agenda::camp_support(cfg, st, def, p, (p.default, None), (p.max, None));
            Some((s, p.id.clone()))
        })
        .collect();
    losses.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (i, (loss, law)) in losses.into_iter().enumerate().take(most) {
        // Every partner has one law it does not bear, however mild it is.
        let from = if i == 0 { 0.0 } else { c.second_veto_from };
        if -loss <= from {
            break;
        }
        out.push(Promise {
            camp: camp.to_string(),
            veto: true,
            law,
            ..Promise::default()
        });
    }
    out
}

/// The government after an election that the player won or lost on the draw `u`.
pub fn after_election(
    cfg: &Config,
    st: &mut CountryState,
    approval: f64,
    u: f64,
    won: bool,
    capital_lost: f64,
    events: &mut Vec<Event>,
) {
    let Some(t) = &cfg.politics else {
        return;
    };
    if !st.politics.enabled {
        return;
    }
    let mut day = day_approval(cfg, approval, u);
    // Rounding at the very edge must not turn the result around.
    let centre = cfg.rules.election.centre;
    day = if won {
        day.max(centre)
    } else {
        day.min(centre)
    };
    st.politics.seats = seats(cfg, t, st, day);
    let own = st.politics.seats_of(PLAYER);
    let majority = t.parliament.majority;
    let p = &mut st.politics;
    p.bills.clear();
    p.offers.clear();
    p.promises.clear();
    p.camps.clear();
    p.reacted.clear();
    p.broken = 0;
    p.capital_lost = capital_lost;
    if won {
        if own >= majority {
            st.politics.role = Role::Alone;
            events.push(government_event(st, t));
        } else {
            st.politics.role = Role::Minority;
            let partners = by_size(&st.politics.seats);
            let offers = partners
                .into_iter()
                .filter(|(_, s)| own + s >= majority)
                .map(|(camp, s)| Offer {
                    promises: conditions(cfg, t, st, &camp),
                    camp,
                    junior: false,
                    also: Vec::new(),
                    seats: own + s,
                })
                .collect();
            st.politics.offers = offers;
            if st.politics.offers.is_empty() {
                events.push(government_event(st, t));
            } else {
                events.push(Event::CoalitionOffer {
                    junior: false,
                    camps: st.politics.offers.iter().map(|o| o.camp.clone()).collect(),
                    own,
                    all: t.parliament.seats,
                });
            }
        }
    } else {
        st.politics.role = Role::Opposition;
        st.politics.camps = others_government(cfg, t, st);
        agenda::write_programme(cfg, st);
        events.push(government_event(st, t));
        let lead = st.politics.camps.first().cloned().unwrap_or_default();
        let together = own + st.politics.seats_of(&lead);
        let near = own >= t.junior.min_seats || grand_coalition(cfg, st);
        if near && together >= majority {
            st.politics.offers.push(Offer {
                camp: lead.clone(),
                junior: true,
                also: Vec::new(),
                seats: together,
                promises: Vec::new(),
            });
            events.push(Event::CoalitionOffer {
                junior: true,
                camps: vec![lead],
                own,
                all: t.parliament.seats,
            });
        }
    }
    let season = st.season;
    st.politics.note_term(season);
}

/// Gives the country a government without the player outside an election (development lever
/// `UPSTREAM_DEV_OPPOSITION`).
pub fn lose_office(cfg: &Config, st: &mut CountryState) {
    let approval = st.mean_approval(cfg);
    let mut events = Vec::new();
    // A narrow defeat: a draw just beyond the chance to win.
    let centre = cfg.rules.election.centre;
    after_election(cfg, st, approval.min(centre), 0.6, false, 0.0, &mut events);
}

/// The event that names the government in office.
pub fn government_event(st: &CountryState, t: &PoliticsTables) -> Event {
    let (all, majority) = super::chamber(t, st);
    Event::Government {
        role: st.politics.role,
        camps: st.politics.camps.clone(),
        own: if st.politics.role == Role::Alone {
            st.politics.seats_of(PLAYER)
        } else {
            st.politics.government_seats()
        },
        all,
        majority: st.politics.government_seats() >= majority,
    }
}

/// Takes an offer of the last election.
pub fn accept(cfg: &Config, st: &mut CountryState, camp: &str) -> Result<Event, String> {
    let t = cfg.politics.as_ref().ok_or("no politics")?;
    let offer = st
        .politics
        .offers
        .iter()
        .find(|o| o.camp == camp)
        .cloned()
        .ok_or("no offer of this camp")?;
    st.politics.offers.clear();
    st.politics.camps = std::iter::once(camp.to_string())
        .chain(offer.also)
        .collect();
    if offer.junior {
        st.politics.role = Role::Junior;
        st.opposition_since = None;
        st.political_capital = (st.political_capital
            + t.junior.capital_returned * st.politics.capital_lost)
            .min(cfg.rules.capital.cap);
        // The leading camp keeps its programme, but the player's field is the player's.
        if super::office::administers(cfg, st) {
            let field = &t.junior.field;
            st.politics.bills.retain(|b| !field.contains(&b.law));
        }
    } else {
        st.politics.role = Role::Coalition;
        st.politics.promises = offer.promises;
    }
    let season = st.season;
    st.politics.note_term(season);
    Ok(government_event(st, t))
}

/// Breaks the promise `i`: political capital, approval of the partner's groups, and perhaps the end
/// of the coalition with an early election.
fn break_promise(t: &PoliticsTables, st: &mut CountryState, i: usize, events: &mut Vec<Event>) {
    let c = &t.coalition;
    let camp = st.politics.promises[i].camp.clone();
    st.politics.promises[i].state = PromiseState::Broken;
    let lost = c.broken_capital.min(st.political_capital);
    st.political_capital -= lost;
    for g in t.camp(&camp).iter().flat_map(|d| &d.groups) {
        if g.share >= 0.5 {
            st.politics.grudges.push(Grudge {
                group: g.group.clone(),
                points: c.broken_points,
                seasons_left: c.broken_seasons,
            });
        }
    }
    events.push(Event::PromiseBroken {
        camp: camp.clone(),
        law: st.politics.promises[i].law.clone(),
        capital: lost,
    });
    st.politics.broken += 1;
    let leaves = rng::next_f64(&mut st.politics.rng) < leave_chance(t, st.politics.broken);
    if !leaves {
        return;
    }
    st.politics.role = Role::Minority;
    st.politics.camps.clear();
    st.politics.promises.clear();
    let early = st.season + 1 + c.early_election;
    st.next_election_season = st.next_election_season.min(early);
    let seasons = st.next_election_season.saturating_sub(st.season + 1);
    let next = st.season + 1;
    st.politics.note_term(next);
    events.push(Event::CoalitionEnded { camp, seasons });
}

/// Chance that the partner leaves at the `n`th broken promise.
pub fn leave_chance(t: &PoliticsTables, n: u32) -> f64 {
    if n >= 2 {
        1.0
    } else {
        t.coalition.leave_chance
    }
}

/// Index of the promise that changing the law `id` to `level`/`choice` would break.
pub fn breaks(cfg: &Config, st: &CountryState, id: &str, level: f64) -> Option<usize> {
    if !st.politics.enabled || st.politics.role != Role::Coalition {
        return None;
    }
    let def = cfg.policy(id)?;
    let (now, _) = decided(st.policy(id)?);
    st.politics.promises.iter().position(|p| {
        p.veto
            && p.state == PromiseState::Open
            && p.law == id
            && norm(def, level) > norm(def, now).max(0.0) + 1e-9
    })
}

/// A law of the player was changed: breaks the veto `i` found by [`breaks`] before the change.
pub fn broke(cfg: &Config, st: &mut CountryState, i: usize, events: &mut Vec<Event>) {
    if let Some(t) = cfg
        .politics
        .as_ref()
        .filter(|_| i < st.politics.promises.len())
    {
        break_promise(t, st, i, events);
    }
}

/// Demands that are met or out of time at the end of the season.
pub fn check_promises(cfg: &Config, st: &mut CountryState, events: &mut Vec<Event>) {
    let Some(t) = &cfg.politics else {
        return;
    };
    let mut i = 0;
    while i < st.politics.promises.len() {
        let p = st.politics.promises[i].clone();
        i += 1;
        if p.veto || p.state != PromiseState::Open {
            continue;
        }
        let Some((level, choice)) = st.policy(&p.law).map(decided) else {
            continue;
        };
        if p.met_by(level, choice.as_deref()) {
            st.politics.promises[i - 1].state = PromiseState::Kept;
            st.political_capital =
                (st.political_capital + t.coalition.kept_capital).min(cfg.rules.capital.cap);
            events.push(Event::PromiseKept {
                camp: p.camp,
                law: p.law,
                capital: t.coalition.kept_capital,
            });
        } else if st.season >= p.deadline {
            break_promise(t, st, i - 1, events);
            // A partner that left takes the other promises with it.
        }
    }
}

/// What the player promised and still has to do: open demands.
pub fn open_demands(st: &CountryState) -> impl Iterator<Item = &Promise> {
    st.politics
        .promises
        .iter()
        .filter(|p| !p.veto && p.state == PromiseState::Open)
}

/// Whether a demand takes back a law in force (for the choice of the scripted runs).
pub fn undoes_a_law(cfg: &Config, st: &CountryState, p: &Promise) -> bool {
    let (Some(def), Some(ps)) = (cfg.policy(&p.law), st.policy(&p.law)) else {
        return false;
    };
    let (level, choice) = decided(ps);
    p.kind.cuts() && !is_default(def, level, choice.as_deref())
}
