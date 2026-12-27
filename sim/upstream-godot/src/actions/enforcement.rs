//! How strictly the water administration enforces a law: the player's lever between "on paper" and
//! "followed" (`upstream_game::policy::compliance`). It belongs to the administration, so it stays
//! with the player in opposition (`docs/modules/society.md`, Opposition).

use upstream_game::{
    data::{PolicyDef, PolicyKind},
    groups,
    state::SEASONS_PER_YEAR,
};

use super::*;

/// A law at one level of enforcement.
#[derive(Clone, Debug, PartialEq)]
pub struct Enforcement {
    /// Share of the full effort, 0 to 1.
    pub level: f64,
    /// Share of those bound by the law who keep it.
    pub compliance: f64,
    /// What the law achieves at that compliance, as a sentence for the player.
    pub effect: String,
    /// Cost, million EUR a year.
    pub cost_meur_year: f64,
}

impl Campaign {
    /// Whether enforcement changes anything for the law `def`: a price or a programme that everyone
    /// pays or receives needs none.
    fn enforceable(def: &PolicyDef) -> bool {
        def.compliance_floor < 1.0
    }

    /// Level of the law that enforcement acts on: the one in force, else the one to come, else the
    /// one ordered this season. `None` without any.
    fn enforced_level(&self, def: &PolicyDef) -> Option<(f64, Option<String>)> {
        let ps = self.state.policy(&def.id)?;
        if ps.in_force(def) {
            return Some((ps.level, ps.choice.clone()));
        }
        if let Some(p) = &ps.pending {
            return Some((p.level, p.choice.clone()));
        }
        self.plan_policies.iter().find_map(|a| match a {
            PolicyAction::Enact { id, level, choice } if *id == def.id => {
                Some((*level, choice.clone()))
            }
            _ => None,
        })
    }

    /// The law `id` as enforced now and as it would be at `level`.
    pub fn quote_enforcement(
        &self,
        id: &str,
        level: f64,
    ) -> Result<(Enforcement, Enforcement), String> {
        let def = self
            .cfg
            .policy(id)
            .ok_or_else(|| format!("unknown policy {id}"))?;
        if !Self::enforceable(def) {
            return Err("this law needs no enforcement: everyone it names takes part".into());
        }
        let (law, choice) = self.enforced_level(def).ok_or("the law is not in force")?;
        let now = self.state.policy(id).map_or(0.0, |p| p.enforcement);
        let corruption = self.cfg.country.country.corruption;
        let people = self.state.population / self.cfg.rules.budget.reference_population;
        let effort =
            groups::enforcement_cost_multiplier(&self.cfg, self.state.mean_approval(&self.cfg));
        let at = |level: f64| {
            let compliance = policy::compliance(def, level, corruption);
            let effect = if def.kind == PolicyKind::Allocation {
                let rule = def
                    .choices
                    .iter()
                    .find(|c| Some(&c.id) == choice.as_ref())
                    .map_or("the rule", |c| c.name.as_str());
                if compliance >= 0.5 {
                    format!("{rule} decides who gets water.")
                } else {
                    "Too few keep to it: in a shortage everyone takes the same share.".into()
                }
            } else {
                let acts = def.default + compliance * (law - def.default);
                policy_text::level_text(def, acts, &self.text_context())
            };
            Enforcement {
                level,
                compliance,
                effect,
                cost_meur_year: def.enforcement_cost_meur
                    * level
                    * people
                    * effort
                    * f64::from(SEASONS_PER_YEAR),
            }
        };
        Ok((at(now), at(level.clamp(0.0, 1.0))))
    }

    /// Enforcement queued for the law `id`.
    pub fn planned_enforcement(&self, id: &str) -> Option<f64> {
        self.plan_policies.iter().find_map(|a| match a {
            PolicyAction::SetEnforcement { id: x, level } if x == id => Some(*level),
            _ => None,
        })
    }

    /// Queues a new level of enforcement (replacing an earlier one of this season); the level now
    /// in force takes the order back.
    pub fn plan_enforcement(&mut self, id: &str, level: f64) -> Result<(), String> {
        self.need_office()?;
        let (now, then) = self.quote_enforcement(id, level)?;
        self.unplan_enforcement(id);
        if (now.level - then.level).abs() > 1e-9 {
            self.plan_policies.push(PolicyAction::SetEnforcement {
                id: id.to_string(),
                level: then.level,
            });
        }
        Ok(())
    }

    /// Drops the queued enforcement of a law.
    pub fn unplan_enforcement(&mut self, id: &str) -> bool {
        let n = self.plan_policies.len();
        self.plan_policies
            .retain(|a| !matches!(a, PolicyAction::SetEnforcement { id: x, .. } if x == id));
        n != self.plan_policies.len()
    }
}
