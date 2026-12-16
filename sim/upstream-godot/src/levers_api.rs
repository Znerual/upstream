//! Levers of the player beside the building orders and the laws, for the front end: enforcement of
//! laws, removal of works, diplomacy, the climate pledge and the list of all orders of the open
//! plan. Data from `actions::{enforcement, removal, diplomacy, orders}`.
//!
//! Every `plan_*` function returns "" or the reason the order is not possible.

use godot::prelude::*;
use upstream_game::diplomacy::DiplomacyAction;

use crate::{
    actions::{
        Campaign,
        diplomacy::{Consequence, Known, SANCTION_SEASONS},
    },
    actions_api::UpstreamActions,
    game::Game,
};

fn g(s: &str) -> GString {
    GString::from(s)
}

fn answer(r: Result<(), String>) -> GString {
    r.map_or_else(|e| g(&e), |()| GString::new())
}

fn consequence(c: Consequence) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("relation", c.relation);
    d.set("trust", c.trust);
    d.set("credibility", c.credibility);
    d.set("standing", c.standing);
    d.set("gdp", c.gdp);
    d
}

/// State of a duty (`none`, `new`, `keeps`, `breaks`, `unknown`) and the share broken.
fn known(k: Known) -> (&'static str, f64) {
    match k {
        Known::NoDuty => ("none", 0.0),
        Known::New => ("new", 0.0),
        Known::Keeps => ("keeps", 0.0),
        Known::Breaks(s) => ("breaks", s),
        Known::Unknown => ("unknown", 0.0),
    }
}

impl UpstreamActions {
    fn read<R>(&self, f: impl FnOnce(&Campaign, &Game) -> R) -> Option<R> {
        let (c, sim) = (self.campaign.as_ref()?, self.sim.as_ref()?);
        let sim = sim.bind();
        Some(f(c, sim.game.as_ref()?))
    }

    fn order(
        &mut self,
        f: impl FnOnce(&mut Campaign, &Game) -> Result<(), String>,
    ) -> Result<(), String> {
        let (Some(c), Some(sim)) = (self.campaign.as_mut(), self.sim.as_ref()) else {
            return Err("not loaded".into());
        };
        let sim = sim.bind();
        f(c, sim.game.as_ref().ok_or("not loaded")?)
    }
}

#[godot_api(secondary)]
impl UpstreamActions {
    // ----- enforcement -------------------------------------------------------------------

    /// How strictly the law `id` is enforced now and would be at `level` (0 to 1): `now` and
    /// `then`, each `level`, `compliance`, `effect`, `cost_meur_year`; `planned` (the level ordered,
    /// -1 without an order). `{error}` when enforcement changes nothing for this law.
    #[func]
    fn quote_enforcement(&self, id: GString, level: f64) -> VarDictionary {
        let id = id.to_string();
        let mut d = VarDictionary::new();
        let Some(c) = self.campaign.as_ref() else {
            d.set("error", "not loaded");
            return d;
        };
        match c.quote_enforcement(&id, level) {
            Ok((now, then)) => {
                for (key, e) in [("now", now), ("then", then)] {
                    let mut x = VarDictionary::new();
                    x.set("level", e.level);
                    x.set("compliance", e.compliance);
                    x.set("effect", &g(&e.effect));
                    x.set("cost_meur_year", e.cost_meur_year);
                    d.set(key, &x);
                }
                d.set("planned", c.planned_enforcement(&id).unwrap_or(-1.0));
            }
            Err(e) => d.set("error", &g(&e)),
        }
        d
    }

    /// Orders the enforcement of a law for the next season; the level in force takes the order back.
    #[func]
    fn plan_enforcement(&mut self, id: GString, level: f64) -> GString {
        let id = id.to_string();
        answer(self.order(|c, _| c.plan_enforcement(&id, level)))
    }

    #[func]
    fn unplan_enforcement(&mut self, id: GString) -> bool {
        self.campaign
            .as_mut()
            .is_some_and(|c| c.unplan_enforcement(&id.to_string()))
    }

    // ----- removal -----------------------------------------------------------------------

    /// What removing the work `uid` means: `label`, `building`, `spent_meur` (lost),
    /// `saved_meur` (no longer to be built), `running_meur_year` (no longer to be paid),
    /// `consequences` (texts), `planned`; or `{error}`.
    #[func]
    fn quote_removal(&self, uid: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let uid = u32::try_from(uid).unwrap_or(0);
        match self
            .read(|c, game| {
                c.removal_quote(game, uid)
                    .map(|q| (q, c.planned_removals().contains(&uid)))
            })
            .unwrap_or_else(|| Err("not loaded".into()))
        {
            Ok((q, planned)) => {
                d.set("label", &g(&q.label));
                d.set("building", q.building);
                d.set("spent_meur", q.spent_meur);
                d.set("saved_meur", q.saved_meur);
                d.set("running_meur_year", q.running_meur_year);
                let lines: PackedStringArray = q.consequences.iter().map(|s| g(s)).collect();
                d.set("consequences", &lines);
                d.set("planned", planned);
            }
            Err(e) => d.set("error", &g(&e)),
        }
        d
    }

    /// Orders the removal of the work `uid` for the end of the season.
    #[func]
    fn plan_removal(&mut self, uid: i64) -> GString {
        let uid = u32::try_from(uid).unwrap_or(0);
        answer(self.order(|c, game| c.plan_removal(game, uid)))
    }

    #[func]
    fn unplan_removal(&mut self, uid: i64) -> bool {
        let uid = u32::try_from(uid).unwrap_or(0);
        self.campaign
            .as_mut()
            .is_some_and(|c| c.unplan_removal(uid))
    }

    // ----- desalination ------------------------------------------------------------------

    /// Whether the map has sea water or brackish groundwater in the player's country.
    #[func]
    fn desalination_available(&self) -> bool {
        self.read(|c, game| c.desalination_possible(game))
            .unwrap_or(false)
    }

    // ----- diplomacy ---------------------------------------------------------------------

    /// Every neighbour: `id`, `name`, `relation`, `trust`, `position`, `treaties` (`id`, `name`,
    /// `explain`, `until_year`, `neighbour` and `player` (`none`, `new`, `keeps`, `breaks`,
    /// `unknown`), `neighbour_breach`, `player_breach` (shares), `to_know`, `leaving`), `offers`
    /// (`id`, `name`, `explain`, `duty`, `warning`, `chance`, `reasons` (`text`, `points`), `planned`,
    /// `payment_meur`), `not_here` (`name`, `why`), `our_sanction`, `their_sanction` (seasons left),
    /// `breach_known`, `complaint`, `sanction`, `withdrawal` (changes `relation`, `trust`,
    /// `credibility`, `standing`, `gdp`), `complaint_stops`, `complaint_planned`,
    /// `sanction_planned`, `payment_meur`.
    #[func]
    fn diplomacy(&self) -> VarArray {
        let views = self
            .read(|c, game| c.diplomacy_views(game))
            .unwrap_or_default();
        views
            .iter()
            .map(|n| {
                let mut d = VarDictionary::new();
                d.set("id", &g(&n.id));
                d.set("name", &g(&n.name));
                d.set("relation", n.relation);
                d.set("trust", n.trust);
                d.set("position", &g(&n.position));
                let treaties: VarArray = n
                    .treaties
                    .iter()
                    .map(|t| {
                        let mut e = VarDictionary::new();
                        e.set("id", &g(&t.id));
                        e.set("name", &g(&t.name));
                        e.set("explain", &g(&t.explain));
                        e.set("until_year", i64::from(t.until_year));
                        let (they, by_them) = known(t.neighbour);
                        let (we, by_us) = known(t.player);
                        e.set("neighbour", they);
                        e.set("neighbour_breach", by_them);
                        e.set("player", we);
                        e.set("player_breach", by_us);
                        e.set("to_know", &g(&t.to_know));
                        e.set("leaving", t.leaving);
                        e.to_variant()
                    })
                    .collect();
                d.set("treaties", &treaties);
                let offers: VarArray = n
                    .offers
                    .iter()
                    .map(|o| {
                        let mut e = VarDictionary::new();
                        e.set("id", &g(&o.id));
                        e.set("name", &g(&o.name));
                        e.set("explain", &g(&o.explain));
                        e.set("duty", &g(&o.duty));
                        e.set("warning", &g(&o.warning));
                        e.set("chance", o.chance);
                        let reasons: VarArray = o
                            .reasons
                            .iter()
                            .map(|(text, points)| {
                                let mut r = VarDictionary::new();
                                r.set("text", &g(text));
                                r.set("points", *points);
                                r.to_variant()
                            })
                            .collect();
                        e.set("reasons", &reasons);
                        e.set("planned", o.planned);
                        e.set("payment_meur", o.payment_meur);
                        e.to_variant()
                    })
                    .collect();
                d.set("offers", &offers);
                let not_here: VarArray = n
                    .not_here
                    .iter()
                    .map(|(name, why)| {
                        let mut e = VarDictionary::new();
                        e.set("name", &g(name));
                        e.set("why", &g(why));
                        e.to_variant()
                    })
                    .collect();
                d.set("not_here", &not_here);
                d.set("our_sanction", i64::from(n.our_sanction));
                d.set("their_sanction", i64::from(n.their_sanction));
                d.set("breach_known", n.breach_known);
                d.set("complaint", &consequence(n.complaint));
                d.set("complaint_stops", n.complaint_stops);
                d.set("sanction", &consequence(n.sanction));
                d.set("withdrawal", &consequence(n.withdrawal));
                d.set("complaint_planned", n.complaint_planned);
                d.set("sanction_planned", n.sanction_planned);
                d.set("payment_meur", n.payment_meur);
                d.to_variant()
            })
            .collect()
    }

    /// Chance (0 to 1) that `neighbour` accepts `treaty` with a side payment of `meur`; below 0
    /// when it cannot be proposed.
    #[func]
    fn treaty_chance(&self, neighbour: GString, treaty: GString, meur: f64) -> f64 {
        self.read(|c, game| {
            c.quote_treaty(game, &neighbour.to_string(), &treaty.to_string(), meur)
                .map_or(-1.0, |o| o.chance)
        })
        .unwrap_or(-1.0)
    }

    /// Relation points a side payment of `meur` million EUR would buy.
    #[func]
    fn payment_effect(&self, neighbour: GString, meur: f64) -> f64 {
        self.campaign
            .as_ref()
            .map_or(0.0, |c| c.payment_effect(&neighbour.to_string(), meur))
    }

    /// Orders a diplomatic step for the end of the season. `step`: `kind` (`propose`, `pay`,
    /// `complain`, `sanction`, `withdraw`), `neighbour`, `treaty`, `meur`.
    #[func]
    fn plan_diplomacy(&mut self, step: VarDictionary) -> GString {
        let step = match step_of(&step) {
            Ok(s) => s,
            Err(e) => return g(&e),
        };
        answer(self.order(|c, game| c.plan_diplomacy(game, step)))
    }

    /// Takes a diplomatic step back (same keys as [`Self::plan_diplomacy`]).
    #[func]
    fn unplan_diplomacy(&mut self, step: VarDictionary) -> bool {
        let Ok(step) = step_of(&step) else {
            return false;
        };
        self.campaign
            .as_mut()
            .is_some_and(|c| c.unplan_diplomacy(&step))
    }

    // ----- climate pledge ----------------------------------------------------------------

    /// What a pledge of `cut` (share) would do to the standing in the world at the next summit:
    /// `kept`, `half` (half of it delivered), `missed`, `away` (no pledge), points; and `recent`,
    /// the change of the country's emissions over the last five years (share, below zero = less;
    /// absent before there are five years).
    #[func]
    fn pledge_outlook(&self, cut: f64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let _ = self.read(|c, game| {
            let (kept, away) = c.pledge_outlook(cut, 1.0);
            d.set("kept", kept);
            d.set("half", c.pledge_outlook(cut, 0.5).0);
            d.set("missed", c.pledge_outlook(cut, 0.0).0);
            d.set("away", away);
            if let Some(r) = game.climate.as_ref().and_then(|x| x.recent_change(5)) {
                d.set("recent", r);
            }
        });
        d
    }

    // ----- the open plan -----------------------------------------------------------------

    /// Orders of the open plan beside the building orders: `kind` (`law`, `enforcement`,
    /// `research`, `diplomacy`, `removal`, `pledge`, `maintenance`), `key`, `text`.
    #[func]
    fn other_orders(&self) -> VarArray {
        self.read(|c, game| c.other_orders(game))
            .unwrap_or_default()
            .iter()
            .map(|o| {
                let mut d = VarDictionary::new();
                d.set("kind", o.kind);
                d.set("key", &g(&o.key));
                d.set("text", &g(&o.text));
                d.to_variant()
            })
            .collect()
    }

    /// Cancels an order of [`Self::other_orders`].
    #[func]
    fn cancel_order(&mut self, kind: GString, key: GString) -> bool {
        let (Some(c), Some(sim)) = (self.campaign.as_mut(), self.sim.as_mut()) else {
            return false;
        };
        let mut sim = sim.bind_mut();
        sim.game
            .as_mut()
            .is_some_and(|game| c.cancel_order(game, &kind.to_string(), &key.to_string()))
    }
}

fn step_of(d: &VarDictionary) -> Result<DiplomacyAction, String> {
    let text = |k: &str| {
        d.get(k)
            .and_then(|v| v.try_to::<GString>().ok())
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    let meur = d
        .get("meur")
        .and_then(|v| {
            v.try_to::<f64>()
                .ok()
                .or_else(|| v.try_to::<i64>().ok().map(|i| i as f64))
        })
        .unwrap_or(0.0);
    let neighbour = text("neighbour");
    Ok(match text("kind").as_str() {
        "propose" => DiplomacyAction::Propose {
            neighbour,
            treaty: text("treaty"),
            side_payment_meur: meur,
        },
        "pay" => DiplomacyAction::SidePayment { neighbour, meur },
        "complain" => DiplomacyAction::Complaint { neighbour },
        "sanction" => DiplomacyAction::Sanction {
            neighbour,
            seasons: SANCTION_SEASONS,
        },
        "withdraw" => DiplomacyAction::Withdraw {
            neighbour,
            treaty: text("treaty"),
        },
        other => return Err(format!("unknown step {other:?}")),
    })
}
