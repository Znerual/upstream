//! Automatic answers for the scripted runs (`examples/modes_run.rs`): the partner whose demands cost
//! least, a place in the government when it is offered, compromises for the own laws, and the promised
//! laws in time. Nothing in the game itself calls this.

use super::agenda::{check_compromise, compromise_chance};
use super::coalition::{Offer, Promise, open_demands, undoes_a_law};
use super::{PoliticsAction, Role, office};
use crate::data::Config;
use crate::policy;
use crate::state::CountryState;

/// What a promise is worth avoiding, in political capital: its own cost, and more when it takes a
/// law in force back. A veto costs little: the scripts skip the law.
fn burden(cfg: &Config, st: &CountryState, p: &Promise) -> f64 {
    const OWN_LAW: f64 = 40.0;
    const VETO: f64 = 5.0;
    if p.veto {
        return VETO;
    }
    let Some(def) = cfg.policy(&p.law) else {
        return 0.0;
    };
    let cost = policy::enact_capital_cost(cfg, st, def, p.level, p.choice.as_deref());
    cost + if undoes_a_law(cfg, st, p) {
        OWN_LAW
    } else {
        0.0
    }
}

/// Sum over the conditions of an offer.
pub fn offer_burden(cfg: &Config, st: &CountryState, o: &Offer) -> f64 {
    o.promises.iter().map(|p| burden(cfg, st, p)).sum()
}

/// Orders for the window Politics: an answer to the offers, and a compromise for every bill against
/// a law of the player while another bill can be traded for it.
pub fn orders(cfg: &Config, st: &CountryState) -> Vec<PoliticsAction> {
    /// Above this burden a government without a majority is the better choice.
    const MOST: f64 = 60.0;
    let p = &st.politics;
    if !p.enabled {
        return Vec::new();
    }
    if !p.offers.is_empty() {
        let best = p
            .offers
            .iter()
            .map(|o| {
                (
                    if o.junior {
                        0.0
                    } else {
                        offer_burden(cfg, st, o)
                    },
                    o,
                )
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        return best
            .filter(|b| b.0 < MOST)
            .map(|b| PoliticsAction::Accept {
                camp: b.1.camp.clone(),
            })
            .into_iter()
            .collect();
    }
    let mut out = Vec::new();
    // Before an election, with capital to spare.
    if office::check_campaign(cfg, st).is_ok_and(|c| 3.0 * c <= st.political_capital) {
        out.push(PoliticsAction::ElectionCampaign);
    }
    if p.role != Role::Opposition {
        return out;
    }
    let mine = |law: &String| !p.government_laws.contains(law);
    let campaign = out.len();
    for drop in p.bills.iter().filter(|b| b.kind.cuts() && mine(&b.law)) {
        let trade = p
            .bills
            .iter()
            .filter(|s| !(s.kind.cuts() && mine(&s.law)))
            .filter(|s| {
                check_compromise(cfg, st, drop.id, s.id).is_ok_and(|c| c <= st.political_capital)
            })
            .map(|s| (compromise_chance(cfg, st, drop, s), s.id))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, support)) = trade {
            out.push(PoliticsAction::Compromise {
                drop: drop.id,
                support,
            });
        }
    }
    // One at a time: the capital of the others is checked again next season.
    out.truncate(campaign + 1);
    out
}

/// The promised law to pass next, when the political capital is there.
pub fn promised_law(cfg: &Config, st: &CountryState) -> Option<Promise> {
    open_demands(st)
        .filter(|p| !st.policy(&p.law).is_some_and(|x| x.pending.is_some()))
        .find(|p| {
            cfg.policy(&p.law).is_some_and(|def| {
                st.political_capital
                    >= policy::enact_capital_cost(cfg, st, def, p.level, p.choice.as_deref())
            })
        })
        .cloned()
}

/// Whether passing a law breaks a promise to the partner.
pub fn vetoed(st: &CountryState, law: &str) -> bool {
    st.politics.role == Role::Coalition
        && st.politics.promises.iter().any(|p| p.veto && p.law == law)
}
