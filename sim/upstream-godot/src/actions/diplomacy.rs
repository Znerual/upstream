//! Diplomacy as the player sees and orders it: relation and trust of every neighbour, the treaties
//! in force with what can be known about them, proposals with their chance before the order, side
//! payments, complaints, sanctions and withdrawal. The rules are in `upstream_game::diplomacy`, what
//! the treaties measure and move in the simulation in [`super::borders`].
//!
//! Fog of knowledge: whether a neighbour keeps a treaty is told only where a station of the player
//! at the border or shared data shows it; else the status is [`Known::Unknown`] with what would
//! show it, and nothing hints at a hidden breach (the debrief tells it after the run).

use upstream_game::{
    data::{Dependency, NeighbourDef, TreatyDef, TreatyKind},
    diplomacy::{self, ComplianceStatus, DiplomacyAction, Motive, Party},
    state::SEASONS_PER_YEAR,
};

use super::{borders::Borders, *};

/// Seasons a sanction lasts.
pub const SANCTION_SEASONS: u32 = 4;

/// Whether a side keeps a treaty, as far as the player can tell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Known {
    /// The treaty asks nothing of this side.
    NoDuty,
    /// Signed since the last season: nothing to judge yet.
    New,
    Keeps,
    /// Breaks it, by this share of the agreed value.
    Breaks(f64),
    Unknown,
}

/// A treaty in force.
#[derive(Clone, Debug, PartialEq)]
pub struct TreatyView {
    pub id: String,
    pub name: String,
    pub explain: String,
    /// Last year of the treaty.
    pub until_year: i32,
    pub neighbour: Known,
    pub player: Known,
    /// What would show whether the neighbour keeps it, when the player cannot tell.
    pub to_know: String,
    /// The player has ordered to leave it.
    pub leaving: bool,
}

/// A treaty that can be proposed.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub explain: String,
    /// Who owes what on this border.
    pub duty: String,
    /// The player would break it as things stand: what the last season showed ("" otherwise).
    pub warning: String,
    /// Chance that the neighbour accepts, 0 to 1, with the side payment of the order.
    pub chance: f64,
    /// Reasons for and against, strongest first: text and points (above zero in favour).
    pub reasons: Vec<(String, f64)>,
    pub planned: bool,
    pub payment_meur: f64,
}

/// Change of the figures a step costs or brings at once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Consequence {
    pub relation: f64,
    pub trust: f64,
    pub credibility: f64,
    pub standing: f64,
    /// Change of the country's output, share of the GDP, while a sanction lasts.
    pub gdp: f64,
}

/// One neighbour in the Diplomacy window.
#[derive(Clone, Debug, PartialEq)]
pub struct NeighbourView {
    pub id: String,
    pub name: String,
    /// -100 to 100.
    pub relation: f64,
    /// 0 to 100.
    pub trust: f64,
    pub position: String,
    pub treaties: Vec<TreatyView>,
    pub offers: Vec<Offer>,
    /// Treaties that cannot act here, with the reason.
    pub not_here: Vec<(String, String)>,
    /// Seasons left of the player's and of the neighbour's sanction (0 = none).
    pub our_sanction: u32,
    pub their_sanction: u32,
    /// A proven breach the player could complain about.
    pub breach_known: bool,
    pub complaint: Consequence,
    /// Chance that a proven breach stops after the complaint.
    pub complaint_stops: f64,
    pub sanction: Consequence,
    pub withdrawal: Consequence,
    pub complaint_planned: bool,
    pub sanction_planned: bool,
    /// Side payment ordered this season, million EUR.
    pub payment_meur: f64,
}

fn kind_is(t: &TreatyDef, k: TreatyKind) -> bool {
    t.kind == k
}

impl Campaign {
    /// The state the neighbours decide on: this season's side payments come before the proposals.
    fn after_payments(&self) -> CountryState {
        let mut st = self.state.clone();
        for a in &self.plan_diplomacy {
            if let DiplomacyAction::SidePayment { neighbour, meur } = a {
                let _ = diplomacy::side_payment(&self.cfg, &mut st, neighbour, *meur);
            }
        }
        st
    }

    /// Why `treaty` cannot act between the player and the neighbour `nb` on this map.
    fn treaty_blocked(
        &self,
        game: &Game,
        borders: &Borders,
        nb: &NeighbourDef,
        treaty: &TreatyDef,
    ) -> Option<String> {
        let (enters, leaves) = borders.with(&nb.id);
        let river = match nb.dependency {
            Dependency::Upstream => enters,
            Dependency::Downstream => leaves,
            Dependency::Shared => enters || leaves,
        };
        let no_river = || format!("no river crosses the border with {} on this map", nb.name);
        match treaty.kind {
            TreatyKind::HealthChecks => None,
            TreatyKind::JointDam => Some("no dam on this map is run by two countries".into()),
            TreatyKind::MinBorderFlow | TreatyKind::DataSharing if !river => Some(no_river()),
            TreatyKind::MinBorderFlow => (!game.has_natural_reference())
                .then(|| "this map does not know the natural flow to compare with".into()),
            TreatyKind::DataSharing => None,
            TreatyKind::PollutionLimit if !river => Some(no_river()),
            TreatyKind::PollutionLimit => game
                .landscape
                .as_ref()
                .is_none_or(|l| l.quality.is_none())
                .then(|| "this map does not simulate the water quality".into()),
        }
    }

    /// Price and chance of proposing `treaty` with a side payment of `meur`, or why not.
    pub fn quote_treaty(
        &self,
        game: &Game,
        neighbour: &str,
        treaty: &str,
        meur: f64,
    ) -> Result<Offer, String> {
        let nb = self
            .cfg
            .neighbour(neighbour)
            .ok_or_else(|| format!("unknown neighbour {neighbour}"))?;
        let def = self
            .cfg
            .treaty(treaty)
            .ok_or_else(|| format!("unknown treaty {treaty}"))?;
        if !(meur >= 0.0 && meur.is_finite()) {
            return Err("a side payment cannot be negative".into());
        }
        let borders = self.borders(game.package());
        if let Some(why) = self.treaty_blocked(game, &borders, nb, def) {
            return Err(why);
        }
        let in_force = self.state.treaties.iter().find(|t| {
            t.neighbour == nb.id && self.cfg.treaty(&t.def).is_some_and(|d| d.kind == def.kind)
        });
        if in_force
            .is_some_and(|t| !kind_is(def, TreatyKind::DataSharing) || def.threshold <= t.threshold)
        {
            return Err("a treaty of this kind is in force".into());
        }
        let st = self.after_payments();
        let utility = diplomacy::proposal_utility(&self.cfg, &st, nb, def, meur);
        let mut reasons: Vec<(String, f64)> =
            diplomacy::proposal_motives(&self.cfg, &st, nb, def, meur)
                .into_iter()
                .map(|m| (motive_text(m, &nb.name), m.points()))
                .collect();
        reasons.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        Ok(Offer {
            id: def.id.clone(),
            name: def.name.clone(),
            explain: def.explain.clone(),
            duty: duty_text(def.kind, nb),
            warning: self.own_breach(game, nb, def),
            chance: diplomacy::acceptance_chance(&self.cfg, utility),
            reasons,
            planned: self.planned_proposal(neighbour, treaty).is_some(),
            payment_meur: meur,
        })
    }

    /// Whether the player would break `treaty` with `nb` from the first season on, from its own rivers
    /// in the last season.
    fn own_breach(&self, game: &Game, nb: &NeighbourDef, treaty: &TreatyDef) -> String {
        let Some(last) = self.last.as_ref() else {
            return String::new();
        };
        if !duties(treaty.kind, nb.dependency).1 {
            return String::new();
        }
        let all = self.border_observations(game, &last.report);
        let Some(o) = all.iter().find(|o| o.neighbour == nb.id) else {
            return String::new();
        };
        if diplomacy::violations(treaty, treaty.threshold, nb.dependency, o)
            .1
            .is_none()
        {
            return String::new();
        }
        let what = if treaty.kind == TreatyKind::PollutionLimit {
            format!(
                "carried {:.1} times the limit",
                o.pollution_out / treaty.threshold
            )
        } else {
            format!(
                "passed {:.0} % of the natural flow",
                100.0 * o.flow_out_m3s / o.natural_out_m3s
            )
        };
        format!("Your rivers {what} across this border last season: you would break it at once.")
    }

    /// Side payment of the queued proposal of `treaty` to `neighbour`; `None` without one.
    fn planned_proposal(&self, neighbour: &str, treaty: &str) -> Option<f64> {
        self.plan_diplomacy.iter().find_map(|a| match a {
            DiplomacyAction::Propose {
                neighbour: n,
                treaty: t,
                side_payment_meur,
            } if n == neighbour && t == treaty => Some(*side_payment_meur),
            _ => None,
        })
    }

    /// Change a step would make at once, from the rules run on a copy of the state.
    fn consequence(
        &self,
        neighbour: &str,
        step: impl FnOnce(&Config, &mut CountryState),
    ) -> Consequence {
        let mut st = self.state.clone();
        let of = |st: &CountryState| {
            st.neighbours
                .iter()
                .find(|n| n.id == neighbour)
                .map_or((0.0, 0.0), |n| (n.relation, n.trust))
        };
        let before = of(&st);
        step(&self.cfg, &mut st);
        let after = of(&st);
        let gdp: f64 = st
            .sanctions
            .iter()
            .skip(self.state.sanctions.len())
            .map(|s| s.gdp_hit)
            .sum();
        Consequence {
            relation: after.0 - before.0,
            trust: after.1 - before.1,
            credibility: st.credibility - self.state.credibility,
            standing: st.reputation - self.state.reputation,
            gdp: -gdp,
        }
    }

    /// Relation points a side payment of `meur` would buy.
    pub fn payment_effect(&self, neighbour: &str, meur: f64) -> f64 {
        self.consequence(neighbour, |cfg, st| {
            let _ = diplomacy::side_payment(cfg, st, neighbour, meur);
        })
        .relation
    }

    /// What would show the player whether the neighbour keeps the treaty.
    fn to_know(&self, borders: &Borders, nb: &NeighbourDef, kind: TreatyKind) -> String {
        let station = if kind == TreatyKind::PollutionLimit {
            "a water-quality laboratory"
        } else {
            "a stream gauge"
        };
        match borders.entries.iter().find(|e| e.neighbour == nb.id) {
            Some(e) => format!(
                "Build {station} at the border (unit {}) or share data to see it.",
                e.to
            ),
            None => "Share data to see it.".into(),
        }
    }

    /// Every neighbour with its treaties, offers and steps.
    pub fn diplomacy_views(&self, game: &Game) -> Vec<NeighbourView> {
        let borders = self.borders(game.package());
        let reports = self.last.as_ref().map(|o| o.turn.compliance.as_slice());
        self.state
            .neighbours
            .iter()
            .filter_map(|n| {
                let nb = self.cfg.neighbour(&n.id)?;
                let treaties: Vec<TreatyView> = self
                    .state
                    .treaties
                    .iter()
                    .filter(|t| t.neighbour == n.id)
                    .filter_map(|t| {
                        let def = self.cfg.treaty(&t.def)?;
                        let (they, we) = duties(def.kind, nb.dependency);
                        let of = |party: Party, owes: bool| {
                            if !owes {
                                return Known::NoDuty;
                            }
                            let r = reports.unwrap_or_default().iter().find(|r| {
                                r.neighbour == n.id && r.treaty == t.def && r.party == party
                            });
                            match r.map(|r| (r.status, r.severity)) {
                                None => Known::New,
                                Some((ComplianceStatus::Compliant, _)) => Known::Keeps,
                                Some((ComplianceStatus::Violated, s)) => Known::Breaks(s),
                                Some((ComplianceStatus::Unknown, _)) => Known::Unknown,
                            }
                        };
                        let neighbour = of(Party::Neighbour, they);
                        Some(TreatyView {
                            id: def.id.clone(),
                            name: def.name.clone(),
                            explain: def.explain.clone(),
                            until_year: self.state.start_year
                                + (t.expires_season.saturating_sub(1) / SEASONS_PER_YEAR) as i32,
                            to_know: if neighbour == Known::Unknown {
                                self.to_know(&borders, nb, def.kind)
                            } else {
                                String::new()
                            },
                            neighbour,
                            player: of(Party::Player, we),
                            leaving: self.plan_diplomacy.iter().any(|a| {
                                matches!(a, DiplomacyAction::Withdraw { neighbour, treaty }
                                    if *neighbour == n.id && *treaty == t.def)
                            }),
                        })
                    })
                    .collect();
                let mut offers = Vec::new();
                let mut not_here = Vec::new();
                for def in &self.cfg.treaties {
                    if let Some(why) = self.treaty_blocked(game, &borders, nb, def) {
                        not_here.push((def.name.clone(), why));
                        continue;
                    }
                    let meur = self.planned_proposal(&n.id, &def.id).unwrap_or(0.0);
                    if let Ok(o) = self.quote_treaty(game, &n.id, &def.id, meur) {
                        offers.push(o);
                    }
                }
                let sanction = |on_player: bool| {
                    self.state
                        .sanctions
                        .iter()
                        .filter(|s| s.neighbour == n.id && s.on_player == on_player)
                        .map(|s| s.seasons_left)
                        .max()
                        .unwrap_or(0)
                };
                let planned = |f: &dyn Fn(&DiplomacyAction) -> bool| {
                    self.plan_diplomacy.iter().any(f)
                };
                let leaves = self.state.treaties.iter().find(|t| t.neighbour == n.id);
                Some(NeighbourView {
                    id: n.id.clone(),
                    name: nb.name.clone(),
                    relation: n.relation,
                    trust: n.trust,
                    position: position_text(nb),
                    breach_known: self.state.treaties.iter().any(|t| {
                        t.neighbour == n.id && t.neighbour_known && t.neighbour_violating
                    }),
                    complaint: self.consequence(&n.id, |cfg, st| {
                        let _ = diplomacy::complaint(cfg, st, &n.id, &[]);
                    }),
                    complaint_stops: diplomacy::complaint_stops(n.trust),
                    sanction: self.consequence(&n.id, |cfg, st| {
                        let _ = diplomacy::sanction(cfg, st, &n.id, SANCTION_SEASONS);
                    }),
                    withdrawal: self.consequence(&n.id, |cfg, st| {
                        if let Some(t) = leaves {
                            let _ = diplomacy::withdraw(cfg, st, &n.id, &t.def);
                        }
                    }),
                    treaties,
                    offers,
                    not_here,
                    our_sanction: sanction(false),
                    their_sanction: sanction(true),
                    complaint_planned: planned(&|a| {
                        matches!(a, DiplomacyAction::Complaint { neighbour } if *neighbour == n.id)
                    }),
                    sanction_planned: planned(&|a| {
                        matches!(a, DiplomacyAction::Sanction { neighbour, .. } if *neighbour == n.id)
                    }),
                    payment_meur: self
                        .plan_diplomacy
                        .iter()
                        .map(|a| match a {
                            DiplomacyAction::SidePayment { neighbour, meur }
                                if *neighbour == n.id =>
                            {
                                *meur
                            }
                            _ => 0.0,
                        })
                        .sum(),
                })
            })
            .collect()
    }

    /// Queues a diplomatic step for the end of the season, replacing an earlier one of the same
    /// kind (the same treaty, the payment, the complaint, the sanction to that neighbour).
    pub fn plan_diplomacy(&mut self, game: &Game, step: DiplomacyAction) -> Result<(), String> {
        self.need_office()?;
        let known = |id: &str| {
            self.cfg
                .neighbour(id)
                .map(|_| ())
                .ok_or_else(|| format!("unknown neighbour {id}"))
        };
        match &step {
            DiplomacyAction::Propose {
                neighbour,
                treaty,
                side_payment_meur,
            } => {
                self.quote_treaty(game, neighbour, treaty, *side_payment_meur)?;
            }
            DiplomacyAction::SidePayment { neighbour, meur } => {
                known(neighbour)?;
                if !(*meur > 0.0 && meur.is_finite()) {
                    return Err("choose a sum above zero".into());
                }
            }
            DiplomacyAction::Complaint { neighbour } => known(neighbour)?,
            DiplomacyAction::Sanction { neighbour, .. } => {
                known(neighbour)?;
                if self
                    .state
                    .sanctions
                    .iter()
                    .any(|s| s.neighbour == *neighbour && !s.on_player)
                {
                    return Err("a sanction is in force".into());
                }
            }
            DiplomacyAction::Withdraw { neighbour, treaty } => {
                if !self
                    .state
                    .treaties
                    .iter()
                    .any(|t| t.neighbour == *neighbour && t.def == *treaty)
                {
                    return Err("no such treaty is in force".into());
                }
            }
        }
        self.plan_diplomacy.retain(|a| !same_step(a, &step));
        // Payments first: the neighbour has the money when it answers the proposals.
        if matches!(step, DiplomacyAction::SidePayment { .. }) {
            self.plan_diplomacy.insert(0, step);
        } else {
            self.plan_diplomacy.push(step);
        }
        Ok(())
    }

    /// Takes a queued step back (the sum or the length in `step` does not matter).
    pub fn unplan_diplomacy(&mut self, step: &DiplomacyAction) -> bool {
        let n = self.plan_diplomacy.len();
        self.plan_diplomacy.retain(|a| !same_step(a, step));
        n != self.plan_diplomacy.len()
    }

    /// The queued steps, in the order they are carried out.
    pub fn planned_diplomacy(&self) -> &[DiplomacyAction] {
        &self.plan_diplomacy
    }

    /// Opens the gauges and laboratories the neighbours share at the border and closes those of
    /// treaties that ended.
    pub(super) fn sync_shared_data(&self, game: &mut Game) {
        if !self.owners.has_foreign() {
            return;
        }
        let borders = self.borders(game.package());
        let year = game.current_date().map_or(i32::MAX, |d| d.year);
        // A laboratory exists from the year of its technology on.
        let lab = game.knowledge.tree.nodes.iter().any(|n| {
            n.earliest_year <= year && n.unlocks.iter().any(|u| u == "station:water_quality_lab")
        });
        let mut wanted: Vec<(&str, usize)> = Vec::new();
        for e in &borders.entries {
            let level = diplomacy::data_level(&self.cfg, &self.state, &e.neighbour);
            if level >= 1 {
                wanted.push(("stream_gauge", e.from));
            }
            if level >= 2 && lab {
                wanted.push(("water_quality_lab", e.from));
            }
        }
        let net = &mut game.knowledge.network;
        for s in &mut net.stations {
            if s.shared && !s.closed {
                let at = wanted
                    .iter()
                    .position(|(t, u)| s.type_id == *t && s.location == Location::Unit(*u));
                match at {
                    Some(i) => {
                        wanted.swap_remove(i);
                        // The neighbour keeps its stations in order.
                        s.failed = false;
                        s.seasons_since_maintenance = 0;
                    }
                    None => s.closed = true,
                }
            }
        }
        for (type_id, unit) in wanted {
            let reference = self.mean_outflow_m3s.get(unit).copied();
            if let Ok(id) = net.add(type_id, Location::Unit(unit), reference) {
                net.stations[id].shared = true;
            }
        }
    }

    /// Factor on the width of the flow outlook from the data the neighbours share: each neighbour
    /// counts with its part of the mean flow that enters the country, and the country's inflow with
    /// its part of the flow that leaves it.
    pub(super) fn shared_outlook(&self, package: &crate::package::Package) -> f64 {
        let borders = self.borders(package);
        let r = &self.cfg.rules.border;
        let flow = |u: usize| self.mean_outflow_m3s.get(u).copied().unwrap_or(0.0);
        let leaving: f64 = borders.exits.iter().map(|x| flow(x.unit)).sum();
        if leaving <= 0.0 {
            return 1.0;
        }
        let gain: f64 = borders
            .entries
            .iter()
            .map(|e| {
                let f = match diplomacy::data_level(&self.cfg, &self.state, &e.neighbour) {
                    0 => 1.0,
                    1 => r.outlook_partial,
                    _ => r.outlook_full,
                };
                (1.0 - f) * flow(e.from)
            })
            .sum();
        1.0 - (gain / leaving).clamp(0.0, 1.0 - r.outlook_full)
    }

    /// Names of the neighbour and the treaty for texts.
    pub(super) fn treaty_names(&self, neighbour: &str, treaty: &str) -> (String, String) {
        names(&self.cfg, neighbour, treaty)
    }
}

fn names(cfg: &Config, neighbour: &str, treaty: &str) -> (String, String) {
    (
        cfg.neighbour(neighbour)
            .map_or_else(|| neighbour.to_string(), |n| n.name.clone()),
        cfg.treaty(treaty)
            .map_or_else(|| treaty.to_string(), |t| t.name.clone()),
    )
}

fn same_step(a: &DiplomacyAction, b: &DiplomacyAction) -> bool {
    use DiplomacyAction as D;
    match (a, b) {
        (
            D::Propose {
                neighbour: n,
                treaty: t,
                ..
            },
            D::Propose {
                neighbour: m,
                treaty: u,
                ..
            },
        )
        | (
            D::Withdraw {
                neighbour: n,
                treaty: t,
            },
            D::Withdraw {
                neighbour: m,
                treaty: u,
            },
        ) => n == m && t == u,
        (D::SidePayment { neighbour: n, .. }, D::SidePayment { neighbour: m, .. })
        | (D::Complaint { neighbour: n }, D::Complaint { neighbour: m })
        | (D::Sanction { neighbour: n, .. }, D::Sanction { neighbour: m, .. }) => n == m,
        _ => false,
    }
}

/// Whether the neighbour and the player owe something under a treaty of `kind`.
fn duties(kind: TreatyKind, d: Dependency) -> (bool, bool) {
    match kind {
        TreatyKind::DataSharing | TreatyKind::HealthChecks => (false, false),
        TreatyKind::JointDam => (d == Dependency::Upstream, d != Dependency::Upstream),
        TreatyKind::MinBorderFlow | TreatyKind::PollutionLimit => {
            (d != Dependency::Downstream, d != Dependency::Upstream)
        }
    }
}

fn duty_text(kind: TreatyKind, nb: &NeighbourDef) -> String {
    match duties(kind, nb.dependency) {
        (false, false) => "Both sides take part; nobody can break it.".into(),
        (true, false) => format!("{} has to keep it.", nb.name),
        (false, true) => "You have to keep it.".into(),
        (true, true) => format!("You and {} both have to keep it.", nb.name),
    }
}

fn position_text(nb: &NeighbourDef) -> String {
    let rivers = nb.rivers.join(", ");
    match nb.dependency {
        Dependency::Upstream => {
            format!("Upstream: its water reaches you ({rivers}). It decides what arrives.")
        }
        Dependency::Downstream => {
            format!("Downstream: your water reaches it ({rivers}). It depends on you.")
        }
        Dependency::Shared => {
            format!("Rivers run both ways ({rivers}): each side depends on the other.")
        }
    }
}

fn motive_text(m: Motive, name: &str) -> String {
    match m {
        Motive::Relation(v) if v >= 0.0 => "good relations".into(),
        Motive::Relation(_) => "bad relations".into(),
        Motive::Trust(v) if v >= 0.0 => format!("{name} trusts you"),
        Motive::Trust(_) => "little trust in you".into(),
        Motive::Standing(v) if v >= 0.0 => "your good standing in the world".into(),
        Motive::Standing(_) => "your poor standing in the world".into(),
        Motive::Payment(_) => "the side payment".into(),
        Motive::Cost(_) => format!("what the treaty costs {name}"),
        Motive::Gain(_) => format!("what the treaty gives {name}"),
    }
}

/// Message of a diplomatic event; `None` for other events.
pub(super) fn describe(e: &Event, cfg: &Config) -> Option<Message> {
    let text = match e {
        Event::TreatySigned { neighbour, treaty } => {
            let (n, t) = names(cfg, neighbour, treaty);
            format!("{n} signed the treaty \"{t}\".")
        }
        Event::TreatyRefused { neighbour, treaty } => {
            let (n, t) = names(cfg, neighbour, treaty);
            format!("{n} refused the treaty \"{t}\"; better relations or a side payment may help.")
        }
        Event::TreatyExpired { neighbour, treaty } => {
            let (n, t) = names(cfg, neighbour, treaty);
            format!("The treaty \"{t}\" with {n} has run out. It can be proposed again.")
        }
        Event::ViolationByNeighbourSeen {
            neighbour,
            treaty,
            severity,
        } => {
            let (n, t) = names(cfg, neighbour, treaty);
            format!(
                "{n} breaks the treaty \"{t}\" by {:.0} %. You can prove it: complain in the Diplomacy window.",
                100.0 * severity
            )
        }
        Event::ViolationByPlayerNoticed { neighbour, treaty } => {
            let (n, t) = names(cfg, neighbour, treaty);
            format!("{n} noticed that you break the treaty \"{t}\": its trust in you falls.")
        }
        Event::ComplaintResult { neighbour, upheld } => {
            let (n, _) = names(cfg, neighbour, "");
            if *upheld {
                format!("Your complaint against {n} was upheld.")
            } else {
                format!("Your complaint against {n} was dismissed: you could not prove a breach.")
            }
        }
        Event::SanctionByNeighbour { neighbour } => {
            let (n, _) = names(cfg, neighbour, "");
            format!("{n} imposes trade sanctions on you for breaking a treaty.")
        }
        _ => return None,
    };
    Some(Message {
        kind: "diplomacy".into(),
        text,
    })
}

/// Whether the same standing breach was already told after the last season.
pub(super) fn already_told(e: &Event, before: Option<&TurnResult>) -> bool {
    let same = |x: &Event| match (e, x) {
        (
            Event::ViolationByNeighbourSeen {
                neighbour, treaty, ..
            },
            Event::ViolationByNeighbourSeen {
                neighbour: n,
                treaty: t,
                ..
            },
        )
        | (
            Event::ViolationByPlayerNoticed { neighbour, treaty },
            Event::ViolationByPlayerNoticed {
                neighbour: n,
                treaty: t,
            },
        ) => neighbour == n && treaty == t,
        _ => false,
    };
    before.is_some_and(|b| b.events.iter().any(same))
}
