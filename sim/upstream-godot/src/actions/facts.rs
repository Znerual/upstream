//! What the campaign hands to the map views and the inspector ([`CampaignFacts`] on the
//! [`Game`]): the restorable floodplain of every unit (Floodplains view) and the household
//! demand with the water-saving building code (inspector of the water use view).

use upstream_game::data::PolicyKind;
use upstream_game::policy;
use upstream_sim::water_use::Sector;

use super::Campaign;
use crate::game::{BuildingCodeFacts, CampaignFacts, Game};

impl Campaign {
    /// Writes the facts of the coming season into `game.facts`.
    pub fn publish_facts(&self, game: &mut Game) {
        let rows = self.demand_now(game);
        let governed: Vec<bool> = (0..self.units).map(|u| self.owners.is_own(u)).collect();
        let hh = self.inputs.demand_multiplier[Sector::Household as usize];
        let table: Vec<f64> = rows
            .iter()
            .map(|r| r.household_public + r.household_self)
            .collect();
        let now = table
            .iter()
            .zip(&governed)
            .map(|(m3d, own)| if *own { m3d * hh } else { *m3d })
            .collect();
        let potential = (0..self.units)
            .map(|u| self.floodplain_potential_ha(game, u).unwrap_or(0.0))
            .collect();
        game.facts = CampaignFacts {
            floodplain_potential_ha: potential,
            household_table_m3d: table,
            household_now_m3d: now,
            governed,
            building_code: self.building_code_facts(hh),
            hydro: {
                let mut plants = self.plant_facts(game);
                plants.extend(self.park_facts());
                plants
            },
            hydro_tables: self.hydro.is_some(),
            ecology: self.reach_facts(game),
            ecology_agreement: self.ecology.as_ref().and_then(|e| e.thresholds.agreement),
            levers: self.levers_now.clone(),
            strip_ha: (0..self.units).map(|u| self.strip_ha(game, u)).collect(),
            drainage_ban: 1.0 - self.inputs.drainage_multiplier,
            recharge_history: self.recharge_history.clone(),
            zoning: self.zoning_facts(game),
        };
    }

    /// The status of every reach with its elements, the limiting one first.
    pub(super) fn reach_facts(&self, game: &Game) -> Vec<crate::game::ReachFact> {
        let Some(eco) = self.ecology.as_ref() else {
            return Vec::new();
        };
        let barriers = self.barriers(game);
        let weirs = self.player_weirs(game);
        let fields = self.field_pressure(game);
        let river = self.river_works();
        let rules = &self.scape.rules.restoration;
        let response = rules.params(rules.response_share);
        (0..self.units)
            .map(|u| {
                let s = &eco.status[u];
                let deciding: Vec<_> = s.deciding().map(|e| e.0).collect();
                let mut elements: Vec<(String, f64, u8)> = s
                    .elements
                    .iter()
                    .map(|e| {
                        let class = if deciding.contains(&e.0) {
                            e.2.number()
                        } else {
                            0
                        };
                        (e.0.name().to_string(), e.1, class)
                    })
                    .collect();
                elements.sort_by_key(|e| std::cmp::Reverse(e.2));
                // As the last season was scored: with the laws, the player's weirs and the works.
                let season = self.season_survey(u, weirs[u], fields[u], &river[u], &response);
                let survey = season.as_ref();
                let (restored_km, restorable_km) = self.restoration_km(u);
                let (region, limit) = eco.thresholds.reach_region(
                    survey.map(|s| s.fish_region).filter(|c| *c > 0),
                    game.package().geometry[u].mean_elevation_m,
                );
                crate::game::ReachFact {
                    class: eco.classes[u].map(|c| c.number()),
                    elements,
                    flow_limiting: s.flow.map(|f| {
                        let (n, v) = f.limiting();
                        (n.to_string(), v)
                    }),
                    fish_region: (region.to_string(), limit),
                    barriers: barriers[u],
                    fish_passes: eco.fish_passes[u].min(barriers[u]),
                    restored_km,
                    restorable_km,
                    followed_km: river[u].restored_km,
                    density_good: eco.thresholds.survey_density[0],
                    morph_min_share: eco.thresholds.morph_survey_min_share,
                    pressures: survey.map_or_else(Vec::new, |s| {
                        pressure_shares(s, eco.fish_passes[u], &eco.thresholds)
                    }),
                    probabilities: eco
                        .thresholds
                        .combined
                        .as_ref()
                        .zip(survey)
                        .and_then(|(c, s)| c.probabilities(s, eco.fish_passes[u], &eco.thresholds)),
                    survey: season,
                }
            })
            .collect()
    }

    /// Every plant of the game with its last season.
    fn plant_facts(&self, game: &Game) -> Vec<crate::game::PlantFact> {
        let Some(h) = self.hydro.as_ref() else {
            return Vec::new();
        };
        let year = game.current_date().map_or(i32::MIN, |d| d.season_year());
        let last = h.last.as_ref();
        h.plants()
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let p = &r.plant;
                let s = last.and_then(|l| l.plants.get(i)).filter(|s| s.days > 0);
                crate::game::PlantFact {
                    name: p.name.clone(),
                    river: p.river.clone(),
                    kind: p.kind.name().into(),
                    unit: p.unit,
                    year: p.year,
                    operating: p.operating(year),
                    player: h.player.iter().any(|(_, k)| *k == i),
                    capacity_mw: p.capacity_mw,
                    head_m: r.head_m,
                    design_flow_m3s: r.design_flow_m3s,
                    mean_flow_m3s: r.mean_flow_m3s,
                    diversion: p.diversion,
                    season_gwh: s.map_or(0.0, |s| s.energy_mwh / 1000.0),
                    turbine_m3s: s.map_or(0.0, |s| s.turbine_m3s),
                    residual_m3s: s.map_or(0.0, |s| s.residual_m3s),
                    peak_ratio: s.map_or(1.0, |s| s.peak_ratio),
                    poor_share: s.map_or(0.0, |s| s.poor_days as f64 / s.days.max(1) as f64),
                    has_season: s.is_some(),
                    year_gwh: 0.0,
                }
            })
            .collect()
    }

    /// The building code in force, its compliance and cut, and a pending change.
    fn building_code_facts(&self, household_multiplier: f64) -> Option<BuildingCodeFacts> {
        let def = self
            .cfg
            .policies
            .iter()
            .find(|d| d.kind == PolicyKind::BuildingCode)?;
        let ps = self.state.policy(&def.id)?;
        let corruption = self.cfg.country.country.corruption;
        let effective = policy::effective_level(def, ps, corruption);
        let pending = ps.pending.as_ref().map(|p| {
            (
                self.policy_level_text(&def.id, p.level).unwrap_or_default(),
                p.seasons_left,
            )
        });
        Some(BuildingCodeFacts {
            name: def.name.clone(),
            level_text: self
                .policy_level_text(&def.id, ps.level)
                .unwrap_or_default(),
            in_force: ps.in_force(def),
            compliance: policy::compliance(def, ps.enforcement, corruption),
            target_cut: (def.effect_scale * (effective - def.default)).clamp(0.0, 1.0),
            pending,
            household_multiplier,
            adjustment: self.cfg.rules.elasticity.adjustment,
        })
    }
}

/// Shares of the surveyed pressures in the combined pressure index, the largest first.
fn pressure_shares(
    survey: &upstream_sim::ecology::Survey,
    fish_passes: usize,
    t: &upstream_sim::ecology::Thresholds,
) -> Vec<(String, f64)> {
    let Some(combined) = t.combined.as_ref() else {
        return Vec::new();
    };
    let parts = combined.parts(survey, fish_passes, t);
    let total: f64 = parts.iter().sum();
    let mut shares: Vec<(String, f64)> = upstream_sim::ecology::combined::TERMS
        .iter()
        .zip(parts)
        .filter(|(_, p)| *p > 0.0)
        .map(|(n, p)| (n.to_string(), p / total))
        .collect();
    shares.sort_by(|a, b| b.1.total_cmp(&a.1));
    shares
}
