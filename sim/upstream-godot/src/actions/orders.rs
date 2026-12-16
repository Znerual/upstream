//! The open plan beyond the building orders: laws, enforcement, research, diplomacy, removals, the
//! climate pledge and the maintenance level, as one list the player can read and cancel, and their
//! entries in the decision record of the run (`super::run`).

use upstream_game::{diplomacy::DiplomacyAction, modes::DecisionRecord};

use super::*;

/// An order of the open plan that is not a building order ([`Campaign::projects`] lists those).
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    /// `politics`, `law`, `enforcement`, `research`, `diplomacy`, `removal`, `pledge` or `maintenance`.
    pub kind: &'static str,
    /// What [`Campaign::cancel_order`] needs to find it: the law, the node, the index of the step,
    /// the uid of the work; empty for the pledge and the maintenance level.
    pub key: String,
    pub text: String,
}

impl Campaign {
    /// The orders of the open plan beside the building orders, in the order they were given per
    /// kind.
    pub fn other_orders(&self, game: &Game) -> Vec<Order> {
        let order = |kind, key: &str, text: String| Order {
            kind,
            key: key.to_string(),
            text,
        };
        let mut v = Vec::new();
        for (i, a) in self.plan_politics.iter().enumerate() {
            v.push(order(
                "politics",
                &i.to_string(),
                self.politics_order_text(a),
            ));
        }
        for a in &self.plan_policies {
            let kind = match a {
                PolicyAction::SetEnforcement { .. } => "enforcement",
                _ => "law",
            };
            let (PolicyAction::Enact { id, .. }
            | PolicyAction::Repeal { id }
            | PolicyAction::SetEnforcement { id, .. }) = a;
            v.push(order(kind, id, self.policy_order_text(a)));
        }
        for id in &self.plan_research {
            let name = game
                .knowledge
                .tree
                .node(id)
                .map_or(id.as_str(), |n| n.name.as_str());
            v.push(order("research", id, format!("Research: {name}")));
        }
        for (i, a) in self.plan_diplomacy.iter().enumerate() {
            v.push(order(
                "diplomacy",
                &i.to_string(),
                self.diplomacy_order_text(a),
            ));
        }
        for uid in &self.plan_removals {
            v.push(order(
                "removal",
                &uid.to_string(),
                self.removal_order_text(*uid),
            ));
        }
        if let Some(c) = game.climate.as_ref().filter(|c| c.summit_open())
            && let Some(cut) = c.plan()
        {
            v.push(order("pledge", "", pledge_text(cut)));
        }
        if let Some(m) = self.plan_maintenance {
            v.push(order("maintenance", "", maintenance_text(m)));
        }
        v
    }

    /// Maintenance level ordered for the next season, else the one in force (0 to 1).
    pub fn maintenance_level(&self) -> f64 {
        self.plan_maintenance
            .unwrap_or(self.state.maintenance_level)
    }

    /// Cancels an order of [`Campaign::other_orders`].
    pub fn cancel_order(&mut self, game: &mut Game, kind: &str, key: &str) -> bool {
        match kind {
            "politics" => key
                .parse()
                .ok()
                .filter(|i: &usize| *i < self.plan_politics.len())
                .map(|i| self.plan_politics.remove(i))
                .is_some(),
            "law" => self.unplan_policy(key),
            "enforcement" => self.unplan_enforcement(key),
            "research" => self.unplan_research(key),
            "diplomacy" => key
                .parse()
                .ok()
                .filter(|i: &usize| *i < self.plan_diplomacy.len())
                .map(|i| self.plan_diplomacy.remove(i))
                .is_some(),
            "removal" => key.parse().is_ok_and(|uid| self.unplan_removal(uid)),
            "pledge" => game.climate.as_mut().is_some_and(|c| {
                let had = c.plan().is_some();
                c.set_pledge(None);
                had
            }),
            "maintenance" => self.plan_maintenance.take().is_some(),
            _ => false,
        }
    }

    fn policy_order_text(&self, a: &PolicyAction) -> String {
        let name = |id: &str| {
            self.cfg
                .policy(id)
                .map_or_else(|| id.to_string(), |d| d.name.clone())
        };
        let (PolicyAction::Enact { id: law, .. }
        | PolicyAction::Repeal { id: law }
        | PolicyAction::SetEnforcement { id: law, .. }) = a;
        let what = match a {
            PolicyAction::Enact { id, level, choice } => {
                let detail = choice.as_ref().map_or_else(
                    || self.policy_level_text(id, *level).unwrap_or_default(),
                    |c| {
                        self.cfg
                            .policy(id)
                            .and_then(|d| d.choices.iter().find(|x| x.id == *c))
                            .map_or_else(|| c.replace('_', " "), |x| x.name.clone())
                    },
                );
                format!("{}: {detail}", name(id))
            }
            PolicyAction::Repeal { id } => format!("{}: repeal", name(id)),
            PolicyAction::SetEnforcement { id, level } => {
                return self.enforcement_text(id, *level);
            }
        };
        if upstream_game::politics::by_motion(&self.cfg, &self.politics_scratch(), law) {
            format!("Motion, {what}")
        } else {
            what
        }
    }

    fn enforcement_text(&self, id: &str, level: f64) -> String {
        let name = self.cfg.policy(id).map_or(id, |d| d.name.as_str());
        let kept = self
            .quote_enforcement(id, level)
            .map_or(String::new(), |(_, q)| {
                format!(", {:.0} % keep the law", 100.0 * q.compliance)
            });
        format!("{name}: enforcement {:.0} %{kept}", 100.0 * level)
    }

    fn removal_order_text(&self, uid: u32) -> String {
        let label = self
            .meta
            .get(&uid)
            .map_or_else(|| format!("work {uid}"), |m| m.action.label());
        let building = self
            .state
            .projects
            .iter()
            .any(|p| p.uid == uid && matches!(p.phase, ProjectPhase::Building { .. }));
        if building {
            format!("Stopped: {label}")
        } else {
            format!("Removed: {label}")
        }
    }

    fn diplomacy_order_text(&self, a: &DiplomacyAction) -> String {
        let of = |n: &str| self.treaty_names(n, "").0;
        match a {
            DiplomacyAction::Propose {
                neighbour,
                treaty,
                side_payment_meur,
            } => {
                let (n, t) = self.treaty_names(neighbour, treaty);
                if *side_payment_meur > 0.0 {
                    format!("Treaty proposed to {n}: {t}, with {side_payment_meur:.1} million EUR")
                } else {
                    format!("Treaty proposed to {n}: {t}")
                }
            }
            DiplomacyAction::SidePayment { neighbour, meur } => {
                format!("Payment of {meur:.1} million EUR to {}", of(neighbour))
            }
            DiplomacyAction::Complaint { neighbour } => {
                format!("Complaint against {}", of(neighbour))
            }
            DiplomacyAction::Sanction { neighbour, seasons } => {
                format!("Sanction against {} for {seasons} seasons", of(neighbour))
            }
            DiplomacyAction::Withdraw { neighbour, treaty } => {
                let (n, t) = self.treaty_names(neighbour, treaty);
                format!("Treaty left: {t} with {n}")
            }
        }
    }

    /// Records of the orders that are no works, laws or research, from the decisions of the turn;
    /// `base` makes an empty record of the season.
    pub(super) fn note_other_decisions(
        &self,
        decisions: &Decisions,
        base: &dyn Fn(&str, &str, String, f64) -> DecisionRecord,
    ) -> Vec<DecisionRecord> {
        let mut out = Vec::new();
        for p in &decisions.policies {
            if let PolicyAction::SetEnforcement { id, level } = p {
                out.push(base(
                    "enforcement",
                    id,
                    self.enforcement_text(id, *level),
                    0.0,
                ));
            }
        }
        for uid in &decisions.decommission {
            out.push(base(
                "removal",
                &uid.to_string(),
                self.removal_order_text(*uid),
                0.0,
            ));
        }
        for a in &decisions.diplomacy {
            let (kind, id, cost) = match a {
                DiplomacyAction::Propose {
                    neighbour,
                    treaty,
                    side_payment_meur,
                } => (
                    "treaty",
                    format!("{neighbour} {treaty}"),
                    *side_payment_meur,
                ),
                DiplomacyAction::SidePayment { neighbour, meur } => {
                    ("payment", neighbour.clone(), *meur)
                }
                DiplomacyAction::Complaint { neighbour } => ("complaint", neighbour.clone(), 0.0),
                DiplomacyAction::Sanction { neighbour, .. } => ("sanction", neighbour.clone(), 0.0),
                DiplomacyAction::Withdraw { neighbour, .. } => {
                    ("withdrawal", neighbour.clone(), 0.0)
                }
            };
            out.push(base(kind, &id, self.diplomacy_order_text(a), cost));
        }
        if let Some(cut) = decisions.pledge {
            out.push(base("pledge", "", pledge_text(cut), 0.0));
        }
        if let Some(m) = decisions.maintenance_level {
            out.push(base("maintenance", "", maintenance_text(m), 0.0));
        }
        out
    }

    /// Writes the answer of the neighbours into the records of the treaties proposed this turn: a
    /// refused one costs nothing and never comes into effect.
    pub(super) fn settle_treaties(pending: &mut [DecisionRecord], turn: &TurnResult) {
        for d in pending.iter_mut().filter(|d| d.kind == "treaty") {
            let signed = turn.events.iter().any(|e| {
                matches!(e, Event::TreatySigned { neighbour, treaty }
                    if d.id == format!("{neighbour} {treaty}"))
            });
            if signed {
                d.text = d.text.replace("Treaty proposed to", "Treaty signed with");
            } else {
                d.kind = "refused".into();
                d.text.push_str(", refused");
                d.cost_meur = 0.0;
            }
        }
    }

    /// Change of the standing at the next summit for a pledge of `cut` with the share `ratio` of it
    /// delivered, and for staying away, points.
    pub fn pledge_outlook(&self, cut: f64, ratio: f64) -> (f64, f64) {
        (
            upstream_game::diplomacy::pledge_reputation_delta(&self.cfg, cut, ratio),
            self.cfg.rules.summit.reputation_free_rider,
        )
    }
}

fn pledge_text(cut: f64) -> String {
    format!("Climate pledge: emissions cut by {:.0} %", 100.0 * cut)
}

fn maintenance_text(level: f64) -> String {
    format!("Maintenance of the works: {:.0} %", 100.0 * level)
}
