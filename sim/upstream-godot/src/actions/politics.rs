//! The window Politics of the front end: camps and seats, the government and its programme, the
//! offers and promises of a coalition, the laws that fell, and the player's orders. The rules are in
//! `upstream_game::politics`; this module names seasons, keeps the open orders and writes the
//! texts of the record.

use upstream_game::{
    modes::{DecisionRecord, Mode},
    politics::{
        self, Bill, BillKind, PLAYER, PoliticsAction, PoliticsTables, Promise, PromiseState, Role,
        agenda, coalition, text,
    },
    state::SEASONS_PER_YEAR,
};

use super::*;

/// Whether an event is one of camps and governments (told in the messages and the log of the run).
pub(super) fn is_event(e: &Event) -> bool {
    matches!(
        e,
        Event::Government { .. }
            | Event::CoalitionOffer { .. }
            | Event::GovernmentBill { .. }
            | Event::ProgrammeChanged { .. }
            | Event::Compromise { .. }
            | Event::PromiseKept { .. }
            | Event::PromiseBroken { .. }
            | Event::Administration { .. }
            | Event::GovernmentFalls { .. }
            | Event::CoalitionEnded { .. }
    )
}

/// A camp with its seats.
#[derive(Clone, Debug, PartialEq)]
pub struct CampView {
    pub id: String,
    pub name: String,
    /// Whom it stands for.
    pub about: String,
    pub seats: u32,
    pub governs: bool,
}

/// What the player can do against a bill: cost, the chance of the bill afterwards, and whether it
/// is ordered or done already.
#[derive(Clone, Debug, PartialEq)]
pub struct Means {
    /// Group of a campaign (id and name) or bill of a compromise (id and text).
    pub id: String,
    pub text: String,
    /// Points the group loses by the bill.
    pub loss: f64,
    pub capital: f64,
    /// Chance of the bill after it; for a compromise the chance that the government agrees.
    pub chance: f64,
    pub planned: bool,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BillView {
    pub id: u32,
    pub law: String,
    pub text: String,
    /// "autumn 1987" and the seasons until then.
    pub when: String,
    pub seasons: u32,
    /// Event that brought it up ("after the drought"), empty for the first programme.
    pub reason: String,
    /// Chance to pass with the open orders.
    pub chance: f64,
    /// It cuts a law of the player.
    pub yours: bool,
    pub agreed: bool,
    pub refused: bool,
    /// Motion against it; `None` when the player has no such means (junior partner, agreed).
    pub counter: Option<Means>,
    pub campaigns: Vec<Means>,
    pub compromises: Vec<Means>,
    /// Where the camps stand: name, points.
    pub camps: Vec<(String, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PromiseView {
    pub text: String,
    pub law: String,
    pub veto: bool,
    pub state: PromiseState,
    /// Last season to keep it, empty for a veto or before the choice.
    pub when: String,
    pub seasons: u32,
    /// Political capital the law costs when promised, 0 for a veto.
    pub capital: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OfferView {
    pub camp: String,
    pub name: String,
    pub junior: bool,
    pub seats: u32,
    pub promises: Vec<PromiseView>,
    pub planned: bool,
}

/// A line of the history: when, what.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub when: String,
    pub text: String,
}

/// A law that a government without the player weakened or repealed not long ago.
#[derive(Clone, Debug, PartialEq)]
pub struct Fell {
    pub law: String,
    pub camps: String,
    pub when: String,
    pub repealed: bool,
    /// 1 in the season after it fell, 0 after [`REMEMBERED`] seasons.
    pub fresh: f64,
}

/// Seasons for which the explanations name a law that fell.
const REMEMBERED: u32 = 20;

/// Everything the window Politics shows.
#[derive(Clone, Debug, PartialEq)]
pub struct PoliticsView {
    pub role: Role,
    pub camps: Vec<CampView>,
    pub seats: u32,
    pub majority: u32,
    /// Who governs, one sentence.
    pub government: String,
    pub bills: Vec<BillView>,
    pub offers: Vec<OfferView>,
    pub promises: Vec<PromiseView>,
    pub governments: Vec<Line>,
    pub fallen: Vec<Line>,
}

/// A hint on a law change: what it means for the coalition.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LawPolitics {
    /// Camps, their points for the change, and whether they govern.
    pub camps: Vec<(String, f64, bool)>,
    /// It breaks a promise to this camp (name), else empty.
    pub breaks: String,
    /// It keeps a promise to this camp (name), else empty.
    pub keeps: String,
    /// A government bill on this law is in the programme (its text), else empty.
    pub bill: String,
}

impl Campaign {
    fn tables_of_politics(&self) -> Option<&PoliticsTables> {
        self.cfg
            .politics
            .as_ref()
            .filter(|_| self.state.politics.enabled)
    }

    /// Switches camps and coalitions on for a run that can be lost and holds an election.
    pub(super) fn begin_politics(&mut self) {
        let setup = &self.run.state.setup;
        let keep_office = std::env::var_os("UPSTREAM_DEV_KEEP_OFFICE").is_some();
        if setup.simple_elections
            || setup.mode == Mode::Sandbox
            || keep_office
            || self.next_election_year().is_none()
        {
            return;
        }
        let seed = self.state.rng;
        politics::start(&self.cfg, &mut self.state, seed);
        if self.state.in_opposition() {
            coalition::lose_office(&self.cfg, &mut self.state);
        } else if std::env::var_os("UPSTREAM_DEV_OFFERS").is_some() {
            // Development lever: the run starts right after a narrow victory, with a partner to
            // choose.
            let centre = self.cfg.rules.election.centre;
            let mut events = Vec::new();
            coalition::after_election(
                &self.cfg,
                &mut self.state,
                centre,
                0.5,
                true,
                0.0,
                &mut events,
            );
        }
    }

    /// Whether an order for the law `id` would be a motion, with the open orders of the window
    /// Politics.
    pub fn law_by_motion(&self, id: &str) -> bool {
        politics::by_motion(&self.cfg, &self.politics_scratch(), id)
    }

    /// "autumn 1987" for a season index of the country.
    pub(super) fn season_label(&self, season: u32) -> String {
        let year = self.state.start_year + (season / SEASONS_PER_YEAR) as i32;
        // Season 0 is a spring; winter counts to the year of its January.
        match season % SEASONS_PER_YEAR {
            0 => debrief::when("MAM", year),
            1 => debrief::when("JJA", year),
            2 => debrief::when("SON", year),
            _ => debrief::when("DJF", year + 1),
        }
    }

    /// State with the open orders of the window Politics carried out as far as their result is
    /// known: a compromise only costs its capital.
    pub(super) fn politics_scratch(&self) -> CountryState {
        self.politics_scratch_of(&self.plan_politics)
    }

    pub(super) fn politics_scratch_of(&self, orders: &[PoliticsAction]) -> CountryState {
        let mut st = self.state.clone();
        for a in orders {
            let _ = self.try_politics(&mut st, a);
        }
        st
    }

    fn try_politics(&self, st: &mut CountryState, a: &PoliticsAction) -> Result<(), String> {
        if !st.politics.enabled {
            return Err("elections are simple in this run".into());
        }
        match a {
            PoliticsAction::Accept { camp } => coalition::accept(&self.cfg, st, camp).map(|_| ()),
            PoliticsAction::Counter { bill } => agenda::counter(&self.cfg, st, *bill),
            PoliticsAction::Campaign { bill, group } => {
                agenda::campaign(&self.cfg, st, *bill, group)
            }
            PoliticsAction::Compromise { drop, support } => {
                let capital = agenda::check_compromise(&self.cfg, st, *drop, *support)?;
                if st.political_capital < capital {
                    return Err(format!(
                        "not enough political capital ({capital:.1} needed, {:.1} available)",
                        st.political_capital
                    ));
                }
                st.political_capital -= capital;
                Ok(())
            }
            PoliticsAction::ElectionCampaign => politics::office::campaign(&self.cfg, st),
        }
    }

    /// Open orders of the window Politics.
    pub fn politics_orders(&self) -> &[PoliticsAction] {
        &self.plan_politics
    }

    /// Queues an order of the window Politics; a later one on the same matter replaces the earlier.
    pub fn plan_politics(&mut self, a: PoliticsAction) -> Result<(), String> {
        let mut orders = self.plan_politics.clone();
        orders.retain(|o| !o.same_matter(&a));
        // Votes promised for a bill and work against it exclude each other.
        let works_against = |o: &PoliticsAction, id: u32| matches!(o, PoliticsAction::Counter { bill } | PoliticsAction::Campaign { bill, .. } if *bill == id);
        let clash = match &a {
            PoliticsAction::Compromise { support, .. } => {
                orders.iter().any(|o| works_against(o, *support))
            }
            PoliticsAction::Counter { bill } | PoliticsAction::Campaign { bill, .. } => {
                orders.iter().any(
                    |o| matches!(o, PoliticsAction::Compromise { support, .. } if support == bill),
                )
            }
            PoliticsAction::Accept { .. } | PoliticsAction::ElectionCampaign => false,
        };
        if clash {
            return Err("you cannot support and fight the same bill".into());
        }
        let mut st = self.politics_scratch_of(&orders);
        // The laws of the open plan need their capital too.
        for p in &self.plan_policies {
            let _ = apply_policy(&self.cfg, &mut st, p);
        }
        self.try_politics(&mut st, &a)?;
        orders.push(a);
        self.plan_politics = orders;
        Ok(())
    }

    /// Drops an order of the window Politics.
    pub fn unplan_politics(&mut self, a: &PoliticsAction) -> bool {
        let n = self.plan_politics.len();
        self.plan_politics.retain(|o| o != a);
        if !self.in_office() {
            // The answer to an offer was taken back, and with it the administration.
            self.drop_office_orders();
        }
        self.plan_politics.len() != n
    }

    fn means(
        &self,
        st: &CountryState,
        b: &Bill,
        (id, text): (&str, String),
        (pressure, capital): (f64, f64),
        (loss, planned, done): (f64, bool, bool),
    ) -> Means {
        let mut after = b.clone();
        if !planned && !done {
            after.pressure += pressure;
        }
        Means {
            id: id.to_string(),
            text,
            loss,
            capital,
            chance: agenda::chance(&self.cfg, st, &after),
            planned,
            done,
        }
    }

    /// One bill of the programme; `st` is the country with the open orders.
    fn bill_view(&self, t: &PoliticsTables, st: &CountryState, b: &Bill) -> BillView {
        let cfg = &self.cfg;
        let ctx = self.text_context();
        let before = self.state.politics.bill(b.id).unwrap_or(b);
        let fights = st.politics.role == Role::Opposition && !b.agreed;
        let counter = fights.then(|| {
            self.means(
                st,
                b,
                ("", String::new()),
                agenda::counter_terms(cfg, &self.state, before),
                (0.0, b.countered && !before.countered, before.countered),
            )
        });
        let campaigns = agenda::losers(cfg, st, b)
            .into_iter()
            .filter(|_| fights)
            .map(|(id, points)| {
                let done = before.campaigned.contains(&id);
                let planned = !done && b.campaigned.contains(&id);
                let name = cfg
                    .group(&id)
                    .map_or_else(|| id.clone(), |g| g.name.clone());
                let terms = agenda::campaign_terms(cfg, &self.state, before, &id);
                self.means(st, b, (&id, name), terms, (-points, planned, done))
            })
            .collect();
        let compromises = st
            .politics
            .bills
            .iter()
            .filter(|s| s.id != b.id && !b.agreed && !b.refused && !s.agreed)
            .map(|s| Means {
                id: s.id.to_string(),
                text: text::bill(cfg, t, &ctx, s),
                loss: 0.0,
                capital: t.vote.compromise_capital,
                chance: agenda::compromise_chance(cfg, st, b, s),
                planned: self.plan_politics.contains(&PoliticsAction::Compromise {
                    drop: b.id,
                    support: s.id,
                }),
                done: false,
            })
            .collect();
        BillView {
            id: b.id,
            law: b.law.clone(),
            text: text::bill(cfg, t, &ctx, b),
            when: self.season_label(b.vote_season),
            seasons: b.vote_season.saturating_sub(st.season),
            reason: if b.reason.is_empty() {
                String::new()
            } else {
                text::plain(t, &format!("reason.{}", b.reason))
            },
            chance: agenda::chance(cfg, st, b),
            yours: b.kind.cuts() && !st.politics.government_laws.contains(&b.law),
            agreed: b.agreed,
            refused: b.refused,
            counter,
            campaigns,
            compromises,
            camps: cfg.policy(&b.law).map_or_else(Vec::new, |def| {
                agenda::stands(cfg, &self.state, def, b.level, b.choice.as_deref())
                    .into_iter()
                    .filter(|(id, _)| st.politics.seats_of(id) > 0)
                    .map(|(id, p)| (text::camp(t, &id), p))
                    .collect()
            }),
        }
    }

    fn promise_view(&self, t: &PoliticsTables, p: &Promise, agreed: bool) -> PromiseView {
        let capital = if p.veto {
            0.0
        } else {
            // What the law costs a coalition that promised it.
            let mut st = self.state.clone();
            st.politics.role = Role::Coalition;
            st.politics.promises = vec![p.clone()];
            self.cfg.policy(&p.law).map_or(0.0, |def| {
                if p.kind == BillKind::Repeal {
                    def.capital_cost
                        * self.cfg.rules.capital.repeal_capital_factor
                        * t.coalition.promised_law_factor
                } else {
                    policy::enact_capital_cost(&self.cfg, &st, def, p.level, p.choice.as_deref())
                }
            })
        };
        PromiseView {
            text: text::promise(&self.cfg, t, &self.text_context(), p),
            law: p.law.clone(),
            veto: p.veto,
            state: p.state,
            when: if p.veto || !agreed {
                String::new()
            } else {
                self.season_label(p.deadline)
            },
            seasons: p.deadline.saturating_sub(self.state.season),
            capital,
        }
    }

    /// The window Politics; `None` with simple elections.
    pub fn politics_view(&self) -> Option<PoliticsView> {
        let t = self.tables_of_politics()?;
        let st = self.politics_scratch();
        let now = &self.state.politics;
        let mut camps: Vec<CampView> = now
            .seats
            .iter()
            .map(|(id, seats)| CampView {
                id: id.clone(),
                name: self.party_name(t, id),
                about: self.about_party(t, id),
                seats: *seats,
                governs: if id == PLAYER {
                    now.role != Role::Opposition
                } else {
                    now.camps.contains(id)
                },
            })
            .collect();
        // Government first, then by seats.
        camps.sort_by(|a, b| b.governs.cmp(&a.governs).then(b.seats.cmp(&a.seats)));
        let government = |role: Role, camps: &[String], season: u32| {
            let names = self.camps_at(t, camps, season);
            let key = match role {
                Role::Alone => "who.alone",
                Role::Coalition => "who.coalition",
                Role::Minority => "who.minority",
                Role::Junior => "who.junior",
                Role::Opposition => "who.opposition",
            };
            text::fill(t, key, &[("camps", &names)])
        };
        Some(PoliticsView {
            role: now.role,
            camps,
            seats: politics::chamber(t, &self.state).0,
            majority: politics::chamber(t, &self.state).1,
            government: government(now.role, &now.camps, self.state.season),
            bills: st
                .politics
                .bills
                .iter()
                .map(|b| self.bill_view(t, &st, b))
                .collect(),
            offers: now
                .offers
                .iter()
                .map(|o| OfferView {
                    camp: o.camp.clone(),
                    name: text::camps(t, &politics::formation::members(o)),
                    junior: o.junior,
                    seats: o.seats,
                    promises: o
                        .promises
                        .iter()
                        .map(|p| self.promise_view(t, p, false))
                        .collect(),
                    planned: self.plan_politics.contains(&PoliticsAction::Accept {
                        camp: o.camp.clone(),
                    }),
                })
                .collect(),
            promises: now
                .promises
                .iter()
                .map(|p| self.promise_view(t, p, true))
                .collect(),
            governments: now
                .history
                .iter()
                .map(|h| Line {
                    when: self.season_label(h.from),
                    text: government(h.role, &h.camps, h.from),
                })
                .collect(),
            fallen: now
                .fallen
                .iter()
                .map(|f| {
                    let name = self.cfg.policy(&f.law).map_or(f.law.as_str(), |d| &d.name);
                    let key = match (f.repealed, f.yours) {
                        (true, true) => "fallen.repealed.yours",
                        (true, false) => "fallen.repealed",
                        (false, true) => "fallen.weakened.yours",
                        (false, false) => "fallen.weakened",
                    };
                    let names = self.camps_at(t, &f.camps, f.season);
                    Line {
                        when: self.season_label(f.season),
                        text: text::fill(t, key, &[("law", name), ("camps", &names)]),
                    }
                })
                .collect(),
        })
    }

    /// What a change of a law means for the camps and the promises; `None` with simple elections.
    pub fn law_politics(&self, id: &str, level: f64, choice: Option<&str>) -> Option<LawPolitics> {
        let t = self.tables_of_politics()?;
        let def = self.cfg.policy(id)?;
        let st = self.politics_scratch();
        let camp_of = |p: &Promise| text::camp(t, &p.camp);
        Some(LawPolitics {
            camps: agenda::stands(&self.cfg, &st, def, level, choice)
                .into_iter()
                .filter(|(c, _)| st.politics.seats_of(c) > 0)
                .map(|(c, p)| (text::camp(t, &c), p, st.politics.camps.contains(&c)))
                .collect(),
            breaks: coalition::breaks(&self.cfg, &st, id, level)
                .map_or_else(String::new, |i| camp_of(&st.politics.promises[i])),
            keeps: coalition::open_demands(&st)
                .find(|p| p.law == id && p.met_by(level, choice))
                .map_or_else(String::new, camp_of),
            bill: st
                .politics
                .bills
                .iter()
                .find(|b| b.law == id)
                .map_or_else(String::new, |b| {
                    text::bill(&self.cfg, t, &self.text_context(), b)
                }),
        })
    }

    /// The last law against `event` (`[react]` of `politics.toml`: `drought`, `flood`, `outbreak`)
    /// that fell in the last years, for the explanations.
    pub fn fell_against(&self, event: &str) -> Option<Fell> {
        let t = self.tables_of_politics()?;
        let laws = &t.react.event.iter().find(|e| e.id == event)?.stricter;
        self.fell(&laws.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// The last law of `laws` that fell in the last years and is still weaker than it was.
    pub fn fell(&self, laws: &[&str]) -> Option<Fell> {
        let t = self.tables_of_politics()?;
        let st = &self.state;
        let f = st.politics.fell_lately(laws, st.season, REMEMBERED)?;
        // Once the player has passed it again it explains nothing.
        let again = st
            .policy(&f.law)
            .zip(self.cfg.policy(&f.law))
            .is_some_and(|(p, d)| f.repealed && p.in_force(d));
        (!again).then(|| Fell {
            law: self
                .cfg
                .policy(&f.law)
                .map_or_else(|| f.law.clone(), |d| d.name.clone()),
            camps: self.camps_at(t, &f.camps, f.season),
            when: self.season_label(f.season),
            repealed: f.repealed,
            fresh: 1.0 - f64::from(st.season - f.season) / f64::from(REMEMBERED + 1),
        })
    }

    /// Message of an event of camps and governments.
    pub(super) fn politics_message(&self, e: &Event) -> Option<Message> {
        Some(Message {
            kind: "politics".into(),
            text: text::message(&self.cfg, &self.text_context(), e)?,
        })
    }

    pub(super) fn politics_order_text(&self, a: &PoliticsAction) -> String {
        let Some(t) = self.tables_of_politics() else {
            return String::new();
        };
        let ctx = self.text_context();
        let bill = |id: &u32| {
            self.state
                .politics
                .bill(*id)
                .map_or_else(String::new, |b| text::bill(&self.cfg, t, &ctx, b))
        };
        match a {
            PoliticsAction::Accept { camp } => {
                let junior = self.state.politics.offers.iter().any(|o| o.junior);
                let key = if junior {
                    "order.join"
                } else {
                    "order.partner"
                };
                text::fill(t, key, &[("camps", &text::camp(t, camp))])
            }
            PoliticsAction::Counter { bill: id } => {
                text::fill(t, "order.counter", &[("bill", &bill(id))])
            }
            PoliticsAction::Campaign { bill: id, group } => {
                let name = self.cfg.group(group).map_or(group.as_str(), |g| &g.name);
                text::fill(t, "order.campaign", &[("bill", &bill(id)), ("group", name)])
            }
            PoliticsAction::Compromise { drop, support } => text::fill(
                t,
                "order.compromise",
                &[("dropped", &bill(drop)), ("supported", &bill(support))],
            ),
            PoliticsAction::ElectionCampaign => "Election campaign of your party".into(),
        }
    }

    /// Records of the orders of the window Politics.
    pub(super) fn note_politics(
        &self,
        decisions: &Decisions,
        base: &dyn Fn(&str, &str, String, f64) -> DecisionRecord,
    ) -> Vec<DecisionRecord> {
        decisions
            .politics
            .iter()
            .map(|a| base("politics", "", self.politics_order_text(a), 0.0))
            .collect()
    }
}
