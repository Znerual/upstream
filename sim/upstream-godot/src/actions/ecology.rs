//! The ecology model in the season loop (`crate::ecology_game`, `docs/modules/ecology.md`): the
//! reach inputs of a season, the barriers and fish passes, the approval response to the change
//! of the status.

use upstream_game::groups::Shock;
use upstream_sim::ecology::{ReachInput, RestorationParams, Survey};
use upstream_sim::hydropower::PlantKind;

use super::restoration::RiverWorks;
use super::{Action, Campaign};
use crate::calendar::Date;
use crate::game::{Game, SeasonReport};
use crate::hydro::HydroSeason;

impl Campaign {
    /// Impassable barriers of every unit before the player's fish passes. With the survey of the
    /// package (the NGP transverse structures) its impassable barriers in the fish regions plus
    /// the weirs of the plants the player built; without it the weirs of the run-of-river plants
    /// and the dams of the reservoirs in the river (lakes are natural, storage powerhouses no
    /// barrier).
    pub fn barriers(&self, game: &Game) -> Vec<usize> {
        let mut out = self.player_weirs(game);
        let survey = self.ecology.as_ref().map(|e| &e.survey);
        let surveyed = |u: usize| survey.is_some_and(|s| s.get(u).is_some_and(Option::is_some));
        let year = game.current_date().map_or(i32::MIN, |d| d.season_year());
        if let Some(h) = self.hydro.as_ref() {
            for (i, p) in h.plants().iter().enumerate() {
                let built = h.player.iter().any(|(_, k)| *k == i);
                if p.plant.kind == PlantKind::RunOfRiver
                    && p.plant.operating(year)
                    && !built
                    && !surveyed(p.plant.unit)
                    && let Some(b) = out.get_mut(p.plant.unit)
                {
                    *b += 1;
                }
            }
        }
        for (u, w) in game.basin().river.waterbodies.iter().enumerate() {
            if matches!(w, Some(upstream_sim::lakes::Waterbody::Reservoir(_)))
                && !surveyed(u)
                && let Some(b) = out.get_mut(u)
            {
                *b += 1;
            }
        }
        if let Some(s) = survey {
            for (b, row) in out.iter_mut().zip(s) {
                if let Some(row) = row {
                    *b += row.fish_barriers().0;
                }
            }
        }
        out
    }

    /// Weirs of the run-of-river plants the player built, per unit.
    pub(super) fn player_weirs(&self, game: &Game) -> Vec<usize> {
        let mut out = vec![0usize; self.units];
        let year = game.current_date().map_or(i32::MIN, |d| d.season_year());
        if let Some(h) = self.hydro.as_ref() {
            for (i, p) in h.plants().iter().enumerate() {
                let built = h.player.iter().any(|(_, k)| *k == i);
                if built
                    && p.plant.kind == PlantKind::RunOfRiver
                    && p.plant.operating(year)
                    && let Some(b) = out.get_mut(p.plant.unit)
                {
                    *b += 1;
                }
            }
        }
        out
    }

    /// The survey of a unit (none without one).
    pub(super) fn survey_of(&self, unit: usize) -> Option<&Survey> {
        self.ecology
            .as_ref()
            .and_then(|e| e.survey.get(unit))
            .and_then(Option::as_ref)
    }

    /// The survey of a unit as the season sees it: the weirs of the player's plants as barriers
    /// of the unit's fish region, and on the player's units the residual-flow and peaking laws
    /// in force (their level moves that share of the surveyed reaches below good to good: the
    /// laws make the existing plants meet the QZV values).
    /// `fields`: what is left of the pressure of the fields upstream ([`Self::field_pressure`]).
    /// `works`: the restored river and the land given back to it (`actions/restoration.rs`).
    pub(super) fn season_survey(
        &self,
        unit: usize,
        weirs: usize,
        fields: f64,
        works: &RiverWorks,
        response: &RestorationParams,
    ) -> Option<Survey> {
        let mut s = self.survey_of(unit)?.clone();
        self.apply_river_works(&mut s, works, response);
        if weirs > 0 {
            s.barriers.push((s.fish_region, weirs, 0));
        }
        s.cropland_upstream_km *= fields;
        if self.owners.is_own(unit) {
            let r = self.inputs.residual_flow_level.clamp(0.0, 1.0);
            for i in 1..4 {
                let moved = r * s.residual_km[i];
                s.residual_km[i] -= moved;
                s.residual_km[0] += moved;
            }
            let p = self.inputs.peaking_limit_level.clamp(0.0, 1.0);
            for i in 1..3 {
                let moved = p * s.peaking_km[i];
                s.peaking_km[i] -= moved;
                s.peaking_km[0] += moved;
            }
        }
        Some(s)
    }

    /// What the player's measures leave of the pollution from the cropland above every reach, 0 to 1:
    /// the nitrogen surplus the fertiliser law allows and the share the buffer strips let through,
    /// averaged over the cropland of the catchment. Without measures, and without the quality chain,
    /// the value is 1. That the biology follows the surplus in proportion is an assumption of the game: the index
    /// is fitted between rivers, not on rivers before and after a measure.
    pub(super) fn field_pressure(&self, game: &Game) -> Vec<f64> {
        let Some(quality) = game.landscape.as_ref().and_then(|l| l.quality.as_ref()) else {
            return vec![1.0; self.units];
        };
        let (mut fields, mut left) = (vec![0.0; self.units], vec![0.0; self.units]);
        let river = &game.basin().river;
        for &u in river.order() {
            if let Some(s) = quality.unit_sources(u) {
                fields[u] += s.cropland_ha;
                left[u] += s.cropland_ha * s.n_surplus_multiplier * (1.0 - s.buffer_n_retention);
            }
            if let Some(d) = river.reaches[u].downstream {
                fields[d] += fields[u];
                left[d] += left[u];
            }
        }
        fields
            .iter()
            .zip(&left)
            .map(|(f, l)| {
                if *f > 0.0 {
                    (l / f).clamp(0.0, 1.0)
                } else {
                    1.0
                }
            })
            .collect()
    }

    /// Scores the season's reaches; returns the ecology index (the length-weighted mean class
    /// score of the player's reaches) or `None` without the ecology model or the natural
    /// reference.
    pub(super) fn score_ecology(
        &mut self,
        game: &Game,
        report: &SeasonReport,
        hydro: Option<&HydroSeason>,
        date: Date,
    ) -> Option<f64> {
        if self.ecology.is_none() || report.daily_natural_outflow_m3s.len() != report.days {
            return None;
        }
        let units = self.units;
        let column = |rows: &[Vec<f64>], u: usize| -> Vec<f64> {
            rows.iter()
                .map(|d| d.get(u).copied().unwrap_or(0.0))
                .collect()
        };
        let barriers = self.barriers(game);
        let weirs = self.player_weirs(game);
        let fields = self.field_pressure(game);
        let river = self.river_works(None);
        let planted = self.works(None);
        let rules = &self.scape.rules.restoration;
        let response = rules.params(rules.response_share);
        let mut inputs: Vec<ReachInput> = (0..units)
            .map(|u| {
                let g = &game.package().geometry[u];
                let ssc = report
                    .unit_ssc_mg_l
                    .get(u)
                    .zip(report.natural_ssc_mg_l.get(u))
                    .map(|(a, n)| (a - n).max(0.0));
                ReachInput {
                    altered: column(&report.daily_unit_outflow_m3s, u),
                    natural: column(&report.daily_natural_outflow_m3s, u),
                    temp_max_c: report
                        .unit_temp_max_c
                        .get(u)
                        .copied()
                        .filter(|t| t.is_finite()),
                    elevation_m: g.mean_elevation_m,
                    nutrients: report
                        .unit_nitrate_n_mg_l
                        .get(u)
                        .copied()
                        .zip(report.unit_phosphorus_mg_l.get(u).copied()),
                    barriers: barriers[u],
                    survey: self.season_survey(u, weirs[u], fields[u], &river[u], &response),
                    ssc_excess_mg_l: ssc,
                    fish_passes: self
                        .ecology
                        .as_ref()
                        .map_or(0, |e| e.fish_passes[u])
                        .min(barriers[u]),
                    // The reconnected share as far as its animals and plants have followed.
                    floodplain_share: self.floodplain_share(game, u, &river[u]),
                    // Streams through fields with strips: the share of their banks planted (the
                    // element only where strips exist, `upstream_sim::ecology::score`).
                    riparian_share: game
                        .basin()
                        .sediment
                        .as_ref()
                        .and_then(|s| s.units.get(u))
                        .filter(|f| f.field_bank_share >= 0.2 && f.stream_km > 0.0)
                        .map(|_| planted[u].buffer)
                        .filter(|b| *b > 0.0),
                    ..ReachInput::default()
                }
            })
            .collect();
        if let (Some(h), Some(hs)) = (self.hydro.as_ref(), hydro) {
            for (i, (p, ps)) in h.plants().iter().zip(&hs.plants).enumerate() {
                let _ = i;
                let Some(input) = inputs.get_mut(p.plant.unit) else {
                    continue;
                };
                if ps.days == 0 {
                    continue;
                }
                if !ps.residual_daily.is_empty() {
                    let natural: Vec<f64> =
                        column(&report.daily_natural_outflow_m3s, p.plant.intake())
                            .iter()
                            .map(|q| q * p.inflow_share)
                            .collect();
                    input.diversions.push((ps.residual_daily.clone(), natural));
                }
                if p.plant.kind.stores() && ps.turbine_m3s > 0.0 {
                    // Below the powerhouse the turbine water joins the river of the unit: the
                    // ratio of the river with the peak flow to the river with the base flow.
                    let q = input.altered.iter().sum::<f64>() / input.altered.len().max(1) as f64;
                    let other = (q - ps.turbine_m3s).max(0.0);
                    let r = if other + ps.base_m3s > 1e-9 {
                        (other + ps.peak_m3s) / (other + ps.base_m3s)
                    } else {
                        f64::from(u16::MAX)
                    };
                    input.peak_ratio = Some(input.peak_ratio.unwrap_or(1.0).max(r));
                }
            }
        }
        let length: Vec<f64> = game.package().reaches.iter().map(|r| r.length_km).collect();
        let own: Vec<bool> = (0..units).map(|u| self.owners.is_own(u)).collect();
        let t = f64::from(date.season_year()) + date.season().index() as f64 / 4.0;
        let eco = self.ecology.as_mut()?;
        Some(eco.step(t, &inputs, &length, &own).mean_score)
    }

    /// Standing approval shift from the change of the share of the river length in good or
    /// better status since the first scored year (`[ecology] approval_per_point` of
    /// `actions.toml`: target points per percentage point).
    pub(super) fn ecology_shocks(&self) -> Vec<Shock> {
        let Some(eco) = self.ecology.as_ref() else {
            return Vec::new();
        };
        let (Some(start), Some((_, now))) = (eco.start_good_share, eco.history.last()) else {
            return Vec::new();
        };
        let points: f64 = 100.0 * (now.good_share - start);
        if points.abs() < 1e-6 {
            return Vec::new();
        }
        self.params
            .ecology
            .approval_per_point
            .iter()
            .map(|(group, w)| Shock {
                label: "river status".into(),
                group: Some(group.clone()),
                points: w * points,
            })
            .collect()
    }

    /// Barriers of `unit` without a fish pass (finished or ordered).
    pub(super) fn open_barriers(&self, game: &Game, unit: usize) -> usize {
        let b = self.barriers(game).get(unit).copied().unwrap_or(0);
        let built = self.ecology.as_ref().map_or(0, |e| e.fish_passes[unit]);
        let ordered = self
            .committed()
            .iter()
            .any(|a| matches!(a, Action::FishPass { unit: u, .. } if *u == unit));
        if ordered { 0 } else { b.saturating_sub(built) }
    }

    /// Puts the finished fish passes into the ecology model (every barrier of the unit gets one).
    pub(super) fn sync_fish_passes(&mut self, game: &Game) {
        let barriers = self.barriers(game);
        let done: Vec<usize> = self
            .state
            .projects
            .iter()
            .filter(|p| p.phase == upstream_game::state::ProjectPhase::Operating)
            .filter_map(|p| match self.meta.get(&p.uid).map(|m| &m.action) {
                Some(Action::FishPass { unit, .. }) => Some(*unit),
                _ => None,
            })
            .collect();
        if let Some(eco) = self.ecology.as_mut() {
            for u in done {
                if let Some(f) = eco.fish_passes.get_mut(u) {
                    *f = barriers.get(u).copied().unwrap_or(0).max(*f);
                }
            }
        }
    }
}
