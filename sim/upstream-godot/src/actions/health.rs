//! Public health as the player sees it: the cholera epidemic under the fog of knowledge, the
//! healthcare level, the public-health law, the health research nodes and the border health
//! checks with the neighbours (`docs/modules/quality.md`, Severe epidemics;
//! `docs/modules/society.md`, Cholera). Read by the Health window of the front end; the rules
//! stay in the game crate (`upstream_game::epidemic`).

use upstream_game::data::{PolicyKind, TreatyKind};
use upstream_game::diplomacy::DiplomacyAction;

use super::Campaign;
use crate::game::Game;

/// Id of the border health-checks treaty kind in the treaty table.
fn health_treaty(c: &Campaign) -> Option<String> {
    c.cfg
        .treaties
        .iter()
        .find(|t| t.kind == TreatyKind::HealthChecks)
        .map(|t| t.id.clone())
}

/// One neighbour in the Health window.
#[derive(Clone, Debug, PartialEq)]
pub struct NeighbourHealth {
    pub id: String,
    pub name: String,
    /// Cholera risk of the neighbour (0 to 1, game estimate).
    pub risk: f64,
    /// Seasons left of a cholera outbreak there (public news; 0 = none).
    pub outbreak_seasons: u32,
    /// Share of the imported cases caught by a treaty in force (0 = no treaty).
    pub screening: f64,
    /// A proposal is queued for the end of the turn.
    pub proposed: bool,
}

/// What the player knows about public health.
#[derive(Clone, Debug, PartialEq)]
pub struct HealthStatus {
    /// An epidemic is declared, for how many seasons, and the deaths seen since, per 100,000.
    pub declared: bool,
    pub seasons: u32,
    pub deaths_seen_per_100k: f64,
    /// Health surveillance owned (case counts known in the season they happen).
    pub surveillance: bool,
    /// Oral rehydration owned and the healthcare level in force (0 to 1).
    pub rehydration: bool,
    pub care_level: f64,
    /// Cases and deaths per 100,000 of the last season as the player knows them: cases only
    /// with surveillance (else `None`); deaths of the last season with surveillance, else
    /// those of the season before (the registry is one season late).
    pub cases_per_100k: Option<f64>,
    pub deaths_per_100k: Option<f64>,
    /// Public-health law: id, level in force and the exposure multiplier it gives.
    pub law_id: String,
    pub law_level: f64,
    pub exposure_multiplier: f64,
    /// Declaration thresholds of the rules: cases (with surveillance) and deaths (without).
    pub epidemic_cases_per_100k: f64,
    pub notice_deaths_per_100k: f64,
    /// Research nodes of the health chain (surveillance, rehydration).
    pub nodes: Vec<String>,
    pub treaty: Option<String>,
    pub neighbours: Vec<NeighbourHealth>,
}

impl Campaign {
    /// Health of the country under the fog of knowledge.
    pub fn health_status(&self, game: &Game) -> HealthStatus {
        let r = &self.cfg.rules.cholera;
        let surveillance = self.has_feature(game, &r.surveillance_feature);
        let rehydration = self.has_feature(game, &r.rehydration_feature);
        let feature_node = |feature: &str| {
            game.knowledge
                .tree
                .nodes
                .iter()
                .find(|n| n.unlocks.iter().any(|u| u == feature))
                .map(|n| n.id.clone())
        };
        let nodes = [&r.surveillance_feature, &r.rehydration_feature]
            .iter()
            .filter_map(|f| feature_node(f))
            .collect();
        // Season figures of the drinking-water chain, scaled to the country as the summary is;
        // the player's units only (foreign units are simulated, not governed).
        let own = |u: &usize| self.owners.is_own(*u);
        let per_100k = |nodes: &[upstream_sim::quality::supply::NodeSeason], deaths: bool| {
            let people: f64 = game
                .basin()
                .quality
                .as_ref()
                .and_then(|q| q.supply.as_ref())
                .map_or(0.0, |s| {
                    s.people
                        .iter()
                        .enumerate()
                        .filter(|(u, _)| own(u))
                        .map(|(_, p)| p.public + p.private)
                        .sum()
                });
            if nodes.is_empty() || people <= 0.0 {
                return None;
            }
            let x: f64 = nodes
                .iter()
                .enumerate()
                .filter(|(u, _)| own(u))
                .map(|(_, n)| {
                    if deaths {
                        n.cholera_deaths
                    } else {
                        n.cholera_cases
                    }
                })
                .sum();
            Some(x / people * 1.0e5)
        };
        let (last, prev) = game.landscape.as_ref().map_or((&[][..], &[][..]), |l| {
            (l.last_nodes.as_slice(), l.prev_nodes.as_slice())
        });
        let law = self
            .cfg
            .policies
            .iter()
            .find(|p| p.kind == PolicyKind::PublicHealth);
        let law_id = law.map_or(String::new(), |p| p.id.clone());
        let law_level = self
            .state
            .policies
            .iter()
            .find(|p| p.id == law_id)
            .map_or(0.0, |p| p.level);
        let treaty = health_treaty(self);
        let neighbours = self
            .state
            .neighbours
            .iter()
            .map(|n| {
                let def = self.cfg.neighbour(&n.id);
                NeighbourHealth {
                    id: n.id.clone(),
                    name: def.map_or(n.id.clone(), |d| d.name.clone()),
                    risk: def.map_or(0.0, |d| d.health_risk),
                    outbreak_seasons: n.outbreak_seasons,
                    screening: upstream_game::epidemic::screening(&self.cfg, &self.state, &n.id),
                    proposed: self.plan_diplomacy.iter().any(|a| {
                        matches!(a, DiplomacyAction::Propose { neighbour, treaty: t, .. }
                            if *neighbour == n.id && Some(t) == treaty.as_ref())
                    }),
                }
            })
            .collect();
        HealthStatus {
            declared: self.state.epidemic.declared,
            seasons: self.state.epidemic.seasons,
            deaths_seen_per_100k: self.state.epidemic.deaths_seen_per_100k,
            surveillance,
            rehydration,
            care_level: if rehydration {
                r.care_rehydration
            } else {
                r.care_base
            },
            cases_per_100k: if surveillance {
                per_100k(last, false)
            } else {
                None
            },
            deaths_per_100k: if surveillance {
                per_100k(last, true)
            } else {
                per_100k(prev, true)
            },
            law_id,
            law_level,
            exposure_multiplier: self.inputs.public_health_multiplier,
            epidemic_cases_per_100k: r.epidemic_cases_per_100k,
            notice_deaths_per_100k: r.notice_deaths_per_100k,
            nodes,
            treaty,
            neighbours,
        }
    }

    /// Queues a proposal of border health checks to `neighbour` for the end of the turn.
    pub fn plan_health_checks(&mut self, neighbour: &str) -> Result<(), String> {
        self.need_office()?;
        let treaty = health_treaty(self).ok_or("no health-checks treaty in the rules")?;
        if self.cfg.neighbour(neighbour).is_none() {
            return Err(format!("unknown neighbour {neighbour}"));
        }
        if upstream_game::epidemic::screening(&self.cfg, &self.state, neighbour) > 0.0 {
            return Err("the treaty is already in force".into());
        }
        if self
            .plan_diplomacy
            .iter()
            .any(|a| matches!(a, DiplomacyAction::Propose { neighbour: n, treaty: t, .. } if n == neighbour && *t == treaty))
        {
            return Err("already proposed".into());
        }
        self.plan_diplomacy.push(DiplomacyAction::Propose {
            neighbour: neighbour.to_string(),
            treaty,
            side_payment_meur: 0.0,
        });
        Ok(())
    }

    /// Cancels a queued proposal to `neighbour`.
    pub fn unplan_health_checks(&mut self, neighbour: &str) -> bool {
        health_treaty(self).is_some_and(|treaty| {
            self.unplan_diplomacy(&DiplomacyAction::Propose {
                neighbour: neighbour.to_string(),
                treaty,
                side_payment_meur: 0.0,
            })
        })
    }
}
