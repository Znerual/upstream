//! Political camps, governments with a programme, and coalitions.
//!
//! The camps are fictional; each stands for parts of the interest groups (`politics.toml`) and
//! wants what their stances in `policies.toml` say. Three parts:
//!
//! - [`agenda`]: what a camp wants, the programme of a government without the player, its votes,
//!   the player's means against a bill, and the changes of the programme after an event;
//! - [`coalition`]: seats after an election, offers of partners, promises and what breaking one
//!   costs, the junior partner;
//! - [`text`]: the sentences for the player.
//!
//! **Elections do not change.** The chance to win stays `logistic((approval - centre) / spread)` with
//! one draw `u` of the main generator (`turn.rs`). The same draw gives the approval of the day,
//! `e = approval - spread * logit(u)`, which lies above the centre exactly when `u` is below the
//! chance. The vote share of the player's camp is a line in `e` through `win_share` at the centre, so
//! a lost election always gives fewer seats than a won one and the result follows from one number.
//! All other draws of this module come from a generator of its own ([`Politics::rng`]), so they do not
//! shift the draws of elections, treaties and epidemics.
//!
//! The module acts only when [`Politics::enabled`] is set ([`start`]): never in the sandbox, in free
//! play, in a run without elections, with "simple elections", or in a save made before it existed.

pub mod agenda;
pub mod auto;
pub mod coalition;
pub mod formation;
pub mod office;
pub mod tables;
pub mod text;

use serde::{Deserialize, Serialize};

use crate::data::{Config, PolicyDef, PolicyKind};
use crate::state::CountryState;

pub use agenda::{Bill, BillKind};
pub use coalition::{Offer, Promise, PromiseState};
pub use tables::PoliticsTables;

/// Id of the player's camp in the list of seats.
pub const PLAYER: &str = "player";

/// Who governs, from the player's side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    /// The player's camp has a majority.
    #[default]
    Alone,
    /// The player leads a government with a partner.
    Coalition,
    /// The player governs without a majority.
    Minority,
    /// Junior partner of another camp: laws in the own field only.
    Junior,
    /// Others govern.
    Opposition,
}

impl Role {
    /// Whether the player leads the government.
    pub fn leads(self) -> bool {
        matches!(self, Self::Alone | Self::Coalition | Self::Minority)
    }
}

/// A government in the history of the run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Term {
    /// First season it governed.
    pub from: u32,
    pub role: Role,
    /// Camps in it beside the player's.
    pub camps: Vec<String>,
    /// Seats of the player's camp.
    pub own_seats: u32,
}

/// A law that a government without the player weakened or repealed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fallen {
    pub season: u32,
    pub law: String,
    pub repealed: bool,
    /// The player had passed it.
    pub yours: bool,
    pub camps: Vec<String>,
}

/// A law that is left alone until a season.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rest {
    pub law: String,
    pub until: u32,
}

/// A shift of the target approval that lasts some seasons.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grudge {
    pub group: String,
    pub points: f64,
    pub seasons_left: u32,
}

/// State of parliament and government; part of `CountryState`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Politics {
    pub enabled: bool,
    /// Generator of the draws of this module.
    pub rng: u64,
    /// Seats by camp, the player's as [`PLAYER`]; camps without a seat are left out.
    pub seats: Vec<(String, u32)>,
    pub role: Role,
    /// Camps in the government beside the player's.
    pub camps: Vec<String>,
    /// Programme of a government without the player, or of the one the player joined.
    pub bills: Vec<Bill>,
    pub next_bill: u32,
    /// Offers of the last election, to be answered in the coming season.
    pub offers: Vec<Offer>,
    /// Political capital lost at the defeat before an offer to join the government.
    pub capital_lost: f64,
    /// Promises to the partner of the present coalition.
    pub promises: Vec<Promise>,
    pub broken: u32,
    /// Events the government has answered in this term.
    pub reacted: Vec<String>,
    pub rest: Vec<Rest>,
    pub grudges: Vec<Grudge>,
    pub history: Vec<Term>,
    pub fallen: Vec<Fallen>,
    /// Laws in force that a government without the player passed.
    pub government_laws: Vec<String>,
}

/// An order of the player in the window Politics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PoliticsAction {
    /// Take the offer of a camp: a partner, or the place in its government.
    Accept { camp: String },
    /// A motion against a bill.
    Counter { bill: u32 },
    /// A campaign against a bill in a group that loses by it.
    Campaign { bill: u32, group: String },
    /// Vote for `support` when the government gives up `drop`.
    Compromise { drop: u32, support: u32 },
    /// The election campaign of the player's party (real parties only).
    ElectionCampaign,
}

impl PoliticsAction {
    /// Whether `other` is an order on the same matter, so that the later one replaces the earlier.
    pub fn same_matter(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Accept { .. }, Self::Accept { .. }) => true,
            (Self::Compromise { drop: a, .. }, Self::Compromise { drop: b, .. }) => a == b,
            _ => self == other,
        }
    }
}

/// The law of `ps` as decided: a pending change counts as made.
pub(crate) fn decided(ps: &crate::state::PolicyState) -> (f64, Option<String>) {
    match &ps.pending {
        Some(p) => (p.level, p.choice.clone().or_else(|| ps.choice.clone())),
        None => (ps.level, ps.choice.clone()),
    }
}

impl Politics {
    pub fn seats_of(&self, camp: &str) -> u32 {
        self.seats.iter().find(|s| s.0 == camp).map_or(0, |s| s.1)
    }

    /// Seats of the government (the player's included when the player is in it).
    pub fn government_seats(&self) -> u32 {
        let own = if self.role == Role::Opposition {
            0
        } else {
            self.seats_of(PLAYER)
        };
        own + self.camps.iter().map(|c| self.seats_of(c)).sum::<u32>()
    }

    /// Whether a government without the player's lead works through a programme.
    pub fn others_lead(&self) -> bool {
        self.enabled && !self.role.leads()
    }

    pub fn bill(&self, id: u32) -> Option<&Bill> {
        self.bills.iter().find(|b| b.id == id)
    }

    /// The last law of `laws` that fell within `seasons` before `now`.
    pub fn fell_lately(&self, laws: &[&str], now: u32, seasons: u32) -> Option<&Fallen> {
        self.fallen
            .iter()
            .rev()
            .find(|f| laws.contains(&f.law.as_str()) && f.season + seasons >= now)
    }

    fn rests(&self, law: &str, now: u32) -> bool {
        self.rest.iter().any(|r| r.law == law && r.until > now)
    }

    fn lay_to_rest(&mut self, law: &str, until: u32) {
        self.rest.retain(|r| r.law != law);
        self.rest.push(Rest {
            law: law.to_string(),
            until,
        });
    }

    /// Notes who governs from `from` on; a change within the same season replaces the entry.
    fn note_term(&mut self, from: u32) {
        let term = Term {
            from,
            role: self.role,
            camps: self.camps.clone(),
            own_seats: self.seats_of(PLAYER),
        };
        match self.history.last_mut() {
            Some(last) if last.from == from => *last = term,
            Some(last) if last.role == term.role && last.camps == term.camps => {}
            _ => self.history.push(term),
        }
    }
}

/// Switches camps, agendas and coalitions on for a new run: seats after the approval of the
/// start, and the government in office without any promise: the grand coalition of the region while
/// it lasts, else the player with a partner where the seats need one.
pub fn start(cfg: &Config, st: &mut CountryState, seed: u64) {
    let Some(t) = &cfg.politics else {
        return;
    };
    let approval = st.mean_approval(cfg);
    st.politics = Politics {
        enabled: true,
        // Another stream than the main generator, which starts from the same seed.
        rng: seed ^ 0x706F_6C69_7469_6373,
        seats: coalition::seats(cfg, t, st, approval),
        ..Politics::default()
    };
    let own = st.politics.seats_of(PLAYER);
    let grand = coalition::grand_coalition(cfg, st);
    if grand || own < t.parliament.majority {
        let partner = coalition::largest(&st.politics.seats, 0);
        st.politics.role = Role::Coalition;
        st.politics.camps = partner.into_iter().collect();
    }
    st.politics.note_term(st.season);
}

/// Seats of the parliament and those a government needs: of the real chamber when the voter model holds the elections.
pub fn chamber(t: &PoliticsTables, st: &CountryState) -> (u32, u32) {
    match &st.elections {
        Some(e) => (e.chamber, e.chamber / 2 + 1),
        None => (t.parliament.seats, t.parliament.majority),
    }
}

/// Whether an order for the law `id` is a motion that others vote on.
pub fn by_motion(cfg: &Config, st: &CountryState, id: &str) -> bool {
    st.in_opposition()
        || (st.politics.enabled && st.politics.role == Role::Junior && !own_field(cfg, st, id))
}

/// Whether a junior partner passes the law `id` itself: a law of the field that comes with the water administration.
pub(crate) fn own_field(cfg: &Config, st: &CountryState, id: &str) -> bool {
    let field = cfg.politics.as_ref().map(|t| &t.junior.field);
    field.is_some_and(|f| f.iter().any(|f| f == id)) && office::administers(cfg, st)
}

/// Factor on the political capital that changing the law `id` to `level`/`choice` costs in
/// government: without a majority more, for a promised law less.
pub fn law_capital_factor(
    cfg: &Config,
    st: &CountryState,
    id: &str,
    level: f64,
    choice: Option<&str>,
) -> f64 {
    let Some(t) = cfg.politics.as_ref().filter(|_| st.politics.enabled) else {
        return 1.0;
    };
    match st.politics.role {
        Role::Alone | Role::Opposition => 1.0,
        Role::Minority => t.coalition.minority_factor,
        Role::Junior if own_field(cfg, st, id) => t.junior.law_factor,
        Role::Junior => 1.0,
        Role::Coalition => {
            let asked = st.politics.promises.iter().any(|p| {
                !p.veto && p.state == PromiseState::Open && p.law == id && p.met_by(level, choice)
            });
            if asked {
                t.coalition.promised_law_factor
            } else {
                1.0
            }
        }
    }
}

/// Factor on the gain of political capital per season.
pub fn capital_gain_factor(cfg: &Config, st: &CountryState) -> f64 {
    match &cfg.politics {
        Some(t) if st.politics.enabled && st.politics.role == Role::Junior => {
            t.junior.capital_gain_factor
        }
        _ => 1.0,
    }
}

/// Whether `level`/`choice` is the law not in force.
pub(crate) fn is_default(def: &PolicyDef, level: f64, choice: Option<&str>) -> bool {
    if def.kind == PolicyKind::Allocation {
        choice == def.default_choice.as_deref()
    } else {
        (level - def.default).abs() < 1e-9
    }
}

/// Notes that the player's own order changed the law `id`: it is no longer the government's.
pub fn own_law(st: &mut CountryState, id: &str) {
    st.politics.government_laws.retain(|l| l != id);
}

/// What the groups still hold against the player, for the approval of this season.
pub fn shocks(cfg: &Config, st: &mut CountryState) -> Vec<crate::groups::Shock> {
    let Some(t) = cfg.politics.as_ref() else {
        return Vec::new();
    };
    let out = st
        .politics
        .grudges
        .iter()
        .map(|g| crate::groups::Shock {
            label: text::plain(t, "shock.broken"),
            group: Some(g.group.clone()),
            points: g.points,
        })
        .collect();
    for g in &mut st.politics.grudges {
        g.seasons_left = g.seasons_left.saturating_sub(1);
    }
    st.politics.grudges.retain(|g| g.seasons_left > 0);
    out
}

#[cfg(test)]
mod tests;
