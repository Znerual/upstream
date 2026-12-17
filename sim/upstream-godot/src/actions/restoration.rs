//! River restoration (`Action::RiverRestoration`, `docs/modules/river-restoration.md`): where it can be built and what
//! it costs, how far the river has followed the works, what the survey of a reach looks like with
//! them, and the status to expect from an order (also for fish passes, floodplains and strips).
//!
//! Rules and sources: `[restoration]` of `regions/common/landscape.toml`; the change of the
//! pressures: `upstream_sim::ecology::restoration`. The state of a work is its project in the
//! society crate (age and condition), so saves and removals need nothing of their own.

use upstream_game::{groups::Shock, state::ProjectPhase};
use upstream_sim::ecology::{Class, Element, RestorationParams, Survey};

use super::{Action, Campaign};
use crate::game::Game;

/// What the player's works give the rivers of one unit, each scaled by its condition and by how
/// far the animals and plants have followed ([`RestorationParams::grown`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RiverWorks {
    /// Restored river, km, and the land it took, ha.
    pub restored_km: f64,
    pub land_ha: f64,
    /// Reconnected floodplain, ha.
    pub floodplain_ha: f64,
    /// Share of the field banks with a strip.
    pub strips: f64,
}

/// A checked and priced restoration order.
#[derive(Clone, Debug, PartialEq)]
pub struct RestorationOrder {
    pub km: f64,
    /// Units of the project (km at its central price).
    pub units: f64,
    pub effect: String,
}

/// Status of a reach to expect from the surveyed pressures, the other elements as they are.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Outlook {
    class: Class,
    /// Share of the rivers with these pressures that miss good status, 0 to 1.
    misses: f64,
}

impl Campaign {
    /// Works on the rivers of every unit as the animals and plants have followed them.
    pub(super) fn river_works(&self) -> Vec<RiverWorks> {
        let rules = &self.scape.rules.restoration;
        let params = rules.params(rules.response_share);
        let mut out = vec![RiverWorks::default(); self.units];
        for p in &self.state.projects {
            if let (Some(m), ProjectPhase::Operating) = (self.meta.get(&p.uid), &p.phase) {
                let weight = p.condition * params.grown(p.age_seasons);
                if let Some(w) = m.action.site_unit().and_then(|u| out.get_mut(u)) {
                    self.add_river_work(w, &m.action, weight);
                }
            }
        }
        out
    }

    /// Adds `action` to the works of its unit.
    fn add_river_work(&self, out: &mut RiverWorks, action: &Action, weight: f64) {
        match action {
            Action::RiverRestoration { unit, km, .. } => {
                out.restored_km += weight * km;
                out.land_ha += weight * self.restoration_land_ha(*unit, *km);
            }
            Action::Floodplain {
                hectares,
                polder: false,
                ..
            } => out.floodplain_ha += weight * hectares,
            Action::BufferStrip { .. } => {
                out.strips = (out.strips + weight).min(1.0);
            }
            _ => {}
        }
    }

    /// Land a restoration of `km` takes outside the towns, ha.
    fn restoration_land_ha(&self, unit: usize, km: f64) -> f64 {
        self.survey_of(unit).map_or(0.0, |s| {
            let size = self.scape.rules.restoration.size_of(s.fish_region);
            km * (1.0 - s.town_part()) * size.land_ha_per_km
        })
    }

    /// Puts the works into the survey of a reach.
    pub(super) fn apply_river_works(&self, s: &mut Survey, w: &RiverWorks, p: &RestorationParams) {
        s.restore_river(w.restored_km, p);
        let strip = w.strips * 2.0 * self.scape.levers.buffer_width_m / p.corridor_width_m;
        s.return_land(w.floodplain_ha + w.land_ha, strip, p);
    }

    /// River of `unit` restored (working works, at full length) and restorable in all, km.
    pub fn restoration_km(&self, unit: usize) -> (f64, f64) {
        let rules = &self.scape.rules.restoration;
        let done = self
            .state
            .projects
            .iter()
            .filter(|p| p.phase == ProjectPhase::Operating)
            .filter_map(|p| match self.meta.get(&p.uid).map(|m| &m.action) {
                Some(Action::RiverRestoration { unit: u, km, .. }) if *u == unit => Some(*km),
                _ => None,
            })
            .fold(0.0, |sum, km| sum + km);
        let all = self.survey_of(unit).map_or(0.0, |s| {
            s.restorable_km(&rules.params(rules.response_share))
        });
        (done, all)
    }

    /// Checks and prices a restoration of `km` (0: all that is left) in `unit`.
    pub(super) fn quote_restoration(
        &self,
        game: &Game,
        unit: usize,
        km: f64,
        committed: &[Action],
    ) -> Result<RestorationOrder, String> {
        let rules = &self.scape.rules.restoration;
        let s = self
            .survey_of(unit)
            .ok_or("this package has no river survey (banks, bed, barriers)")?;
        let all = s.restorable_km(&rules.params(rules.response_share));
        let used: f64 = committed
            .iter()
            .filter_map(|a| match a {
                Action::RiverRestoration { unit: u, km, .. } if *u == unit => Some(*km),
                _ => None,
            })
            .sum();
        let free = (all - used).max(0.0);
        if all < 0.05 {
            return Err(format!(
                "the rivers of unit {unit} have almost no straightened or built reaches with room to restore"
            ));
        }
        if free < 0.05 {
            return Err(format!(
                "the {all:.1} km of river in unit {unit} that have room are restored or ordered"
            ));
        }
        let km = if km <= 0.0 { free } else { km };
        if !km.is_finite() || km < rules.min_km.min(free) - 1e-9 {
            return Err(format!(
                "an order covers at least {:.1} km; shorter reaches help few animals",
                rules.min_km
            ));
        }
        if km > free + 1e-6 {
            return Err(format!(
                "at most {free:.1} km of river in unit {unit} are left to restore: {:.1} km are straightened, built or in towns, {all:.1} km of them have room and lie outside the reservoirs of weirs",
                s.altered_km()
            ));
        }
        let size = rules.size_of(s.fish_region);
        let town = s.town_part();
        let cost = km * (town * size.town_meur_per_km + (1.0 - town) * size.open_meur_per_km);
        let def = self
            .cfg
            .project(&rules.project)
            .ok_or("river_restoration missing in projects.toml")?;
        let effect = format!(
            "Restores {km:.1} km of river in unit {unit}: {:.1} km in open country get a wider bed without bank protection, with gravel bars and side arms, on {:.0} ha of land; {:.1} km in towns get groynes, dead wood and stones inside the old walls. Weirs and the still water above them stay, and so do pipes. The fish take about {:.0} years to follow, and in a third of such projects they did not.",
            km * (1.0 - town),
            self.restoration_land_ha(unit, km),
            km * town,
            rules.response_years
        );
        let order = Action::RiverRestoration {
            unit,
            km,
            units: 0.0,
        };
        let effect =
            effect + &self.outlook_text(game, &order) + &self.restoration_approval_text(unit, km);
        Ok(RestorationOrder {
            km,
            units: cost / def.capex_meur_per_unit,
            effect,
        })
    }

    /// Percent of the player's altered river length that is restored, with `extra` km more.
    fn restored_percent(&self, extra: f64) -> f64 {
        let own = |u: &usize| self.owners.is_own(*u);
        let all: f64 = (0..self.units)
            .filter(own)
            .filter_map(|u| self.survey_of(u))
            .map(Survey::altered_km)
            .sum();
        let done: f64 = self
            .state
            .projects
            .iter()
            .filter(|p| p.phase == ProjectPhase::Operating)
            .filter_map(|p| match self.meta.get(&p.uid).map(|m| &m.action) {
                Some(Action::RiverRestoration { km, .. }) => Some(km * p.condition),
                _ => None,
            })
            .sum();
        if all > 0.0 {
            100.0 * (done + extra) / all
        } else {
            0.0
        }
    }

    /// Target shifts of the interest groups from the restored rivers; sent every season.
    pub(super) fn restoration_shocks(&self) -> Vec<Shock> {
        let percent = self.restored_percent(0.0);
        if percent <= 1e-9 {
            return Vec::new();
        }
        self.scape
            .rules
            .restoration
            .approval
            .iter()
            .map(|a| Shock {
                label: "rivers restored".into(),
                group: Some(a.group.clone()),
                points: a.points_per_percent * percent,
            })
            .collect()
    }

    fn restoration_approval_text(&self, unit: usize, km: f64) -> String {
        let percent = self.restored_percent(if self.owners.is_own(unit) { km } else { 0.0 });
        let parts: Vec<String> = self
            .scape
            .rules
            .restoration
            .approval
            .iter()
            .map(|a| {
                let name = self
                    .cfg
                    .group(&a.group)
                    .map_or_else(|| a.group.clone(), |d| d.name.clone());
                format!("{name} {:+.1}", a.points_per_percent * percent)
            })
            .collect();
        format!(
            " With all such works, {percent:.1} percent of the country's straightened and built rivers then restored; target approval while they work: {}.",
            parts.join(", ")
        )
    }

    /// Status of the reach of `unit` for `works` and `passes`: the habitat and pollution classes and
    /// the floodplain anew, the other elements as in the last year.
    fn outlook(
        &self,
        game: &Game,
        unit: usize,
        works: &RiverWorks,
        passes: usize,
        fields: f64,
        response: f64,
    ) -> Option<Outlook> {
        let eco = self.ecology.as_ref()?;
        let t = &eco.thresholds;
        let combined = t.combined.as_ref()?;
        let weirs = self.player_weirs(game)[unit];
        let params = self.scape.rules.restoration.params(response);
        let s = self.season_survey(unit, weirs, fields, works, &params)?;
        let renewed = [Element::Combined, Element::Pollution, Element::Floodplain];
        let rest = eco.status[unit]
            .deciding()
            .filter(|e| !renewed.contains(&e.0))
            .map(|e| e.2);
        let plain = self
            .floodplain_share(game, unit, works)
            .map(|x| Class::from_eqr(t.floodplain_base + (1.0 - t.floodplain_base) * x, &t.eqr));
        let class = rest
            .chain(combined.habitat(&s, passes, t).map(|h| h.0))
            .chain(combined.pollution(&s, t).map(|h| h.0))
            .chain(plain)
            .max()?;
        let p = combined.probabilities(&s, passes, t)?;
        Some(Outlook {
            class,
            misses: p[2..].iter().sum(),
        })
    }

    /// Share of the restorable floodplain of `unit` that is reconnected and grown in; `None` where
    /// the reach has none.
    pub(super) fn floodplain_share(
        &self,
        game: &Game,
        unit: usize,
        works: &RiverWorks,
    ) -> Option<f64> {
        self.floodplain_potential_ha(game, unit)
            .filter(|p| *p > 0.0)
            .map(|p| (works.floodplain_ha / p).clamp(0.0, 1.0))
    }

    /// Status of the reach of `unit` once everything built, ordered and in `extra` has grown in.
    fn settled(
        &self,
        game: &Game,
        unit: usize,
        extra: &[Action],
        response: f64,
    ) -> Option<Outlook> {
        let eco = self.ecology.as_ref()?;
        eco.classes.get(unit).copied().flatten()?;
        let barriers = self.barriers(game)[unit];
        let mut passes = eco.fish_passes[unit].min(barriers);
        let mut works = RiverWorks::default();
        let projects = self.state.projects.iter();
        let built = projects.filter_map(|p| self.meta.get(&p.uid).map(|m| &m.action));
        let here = built.chain(&self.plan_builds).chain(extra);
        for a in here.filter(|a| a.site_unit() == Some(unit)) {
            if matches!(a, Action::FishPass { .. }) {
                passes = barriers;
            }
            self.add_river_work(&mut works, a, 1.0);
        }
        let fields = self.field_pressure(game)[unit];
        self.outlook(game, unit, &works, passes, fields, response)
    }

    /// Class of the reach of `unit` (1 high to 5 bad) to expect once all that is built or ordered has
    /// grown in, and with `extra` too: the numbers behind the sentence of a quote.
    pub fn class_outlook(
        &self,
        game: &Game,
        unit: usize,
        extra: &[Action],
    ) -> Option<(usize, usize)> {
        let response = self.scape.rules.restoration.response_share;
        let now = self.settled(game, unit, &[], response)?;
        let then = self.settled(game, unit, extra, response)?;
        Some((now.class as usize + 1, then.class as usize + 1))
    }

    /// What `action` does to the status of its reach, one sentence with its uncertainty (empty without
    /// a survey, the combined index or a first season).
    pub(super) fn outlook_text(&self, game: &Game, action: &Action) -> String {
        let Some(unit) = action.site_unit() else {
            return String::new();
        };
        let rules = &self.scape.rules.restoration;
        let with = |response: f64| self.settled(game, unit, std::slice::from_ref(action), response);
        let [low, high] = rules.response_range;
        let (Some(now), Some(then), Some(worst), Some(best)) = (
            self.settled(game, unit, &[], rules.response_share),
            with(rules.response_share),
            with(low),
            with(high),
        ) else {
            return String::new();
        };
        let class = if worst.class == best.class {
            then.class.name().to_string()
        } else {
            format!("{} or {}", worst.class.name(), best.class.name())
        };
        format!(
            " Status of the main river with the works built or ordered so far: {}; with this one, once the animals have followed and if nothing else changes: {class}. Of rivers with such pressures {:.0} % miss good status, then {:.0} %.",
            now.class.name(),
            100.0 * now.misses,
            100.0 * then.misses
        )
    }
}
