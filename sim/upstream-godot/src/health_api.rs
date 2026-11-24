//! Health window of the front end (`frontend/scripts/health.gd`): the epidemic as the player
//! knows it, the health measures and the border health checks. Data from
//! `actions::health` (`Campaign::health_status`).

use godot::prelude::*;

use crate::actions_api::UpstreamActions;

fn g(s: &str) -> GString {
    GString::from(s)
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Health as the player knows it: `declared`, `seasons`, `deaths_seen_per_100k`,
    /// `surveillance`, `rehydration`, `care_level`, `cases_per_100k` and `deaths_per_100k`
    /// (-1 when not known), `law_id`, `law_level`, `exposure_multiplier`, the thresholds
    /// `epidemic_cases_per_100k` and `notice_deaths_per_100k`, `nodes` (research node ids),
    /// `treaty` (treaty id, "" without one) and `neighbours` (array of `id`, `name`, `risk`,
    /// `outbreak_seasons`, `screening`, `proposed`). Empty when no campaign is loaded.
    #[func]
    fn health_status(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return d;
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return d;
        };
        let h = c.health_status(game);
        d.set("declared", h.declared);
        d.set("seasons", i64::from(h.seasons));
        d.set("deaths_seen_per_100k", h.deaths_seen_per_100k);
        d.set("surveillance", h.surveillance);
        d.set("rehydration", h.rehydration);
        d.set("care_level", h.care_level);
        d.set("cases_per_100k", h.cases_per_100k.unwrap_or(-1.0));
        d.set("deaths_per_100k", h.deaths_per_100k.unwrap_or(-1.0));
        d.set("law_id", &g(&h.law_id));
        d.set("law_level", h.law_level);
        d.set("exposure_multiplier", h.exposure_multiplier);
        d.set("epidemic_cases_per_100k", h.epidemic_cases_per_100k);
        d.set("notice_deaths_per_100k", h.notice_deaths_per_100k);
        let nodes: PackedStringArray = h.nodes.iter().map(|n| g(n)).collect();
        d.set("nodes", &nodes);
        d.set("treaty", &g(h.treaty.as_deref().unwrap_or("")));
        let neighbours: VarArray = h
            .neighbours
            .iter()
            .map(|n| {
                let mut e = VarDictionary::new();
                e.set("id", &g(&n.id));
                e.set("name", &g(&n.name));
                e.set("risk", n.risk);
                e.set("outbreak_seasons", i64::from(n.outbreak_seasons));
                e.set("screening", n.screening);
                e.set("proposed", n.proposed);
                e.to_variant()
            })
            .collect();
        d.set("neighbours", &neighbours);
        d
    }

    /// Queues a proposal of border health checks to the neighbour `id` for the end of the
    /// turn; "" or the reason it cannot be proposed.
    #[func]
    fn plan_health_checks(&mut self, id: GString) -> GString {
        match self.campaign.as_mut() {
            Some(c) => match c.plan_health_checks(&id.to_string()) {
                Ok(()) => GString::new(),
                Err(e) => g(&e),
            },
            None => g("not loaded"),
        }
    }

    /// Cancels a queued proposal of border health checks.
    #[func]
    fn unplan_health_checks(&mut self, id: GString) -> bool {
        self.campaign
            .as_mut()
            .is_some_and(|c| c.unplan_health_checks(&id.to_string()))
    }
}
