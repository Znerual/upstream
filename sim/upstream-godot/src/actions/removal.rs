//! Removing works: giving up a finished work of the player or stopping one under construction
//! (`Decisions::decommission`). The order is carried out when the season ends; the money already
//! spent is lost (`upstream_game::projects::decommission`).
//!
//! Most works act through the project list: reservoirs, wells, pipelines, treatment plants, levees,
//! floodplains, storm-water measures, soil care, buffer strips, recharge works and pumped storage
//! are put into the basin every season from the works that exist ([`Campaign::infrastructure`] and
//! the `sync` functions), so a removed work is gone from the next season on. What an earlier season
//! left in another model is taken back here ([`Campaign::dismantle`]): power plants, fish passes,
//! protection works, stations. Land use, wetlands and sewage plants change the land or the plant of
//! the municipality for good; a finished order of that kind cannot be removed, only followed by
//! another one.

use super::*;

/// What removing a work means, before the order.
#[derive(Clone, Debug, PartialEq)]
pub struct RemovalQuote {
    pub label: String,
    /// Still under construction: the order stops the work.
    pub building: bool,
    /// Money spent so far, lost; and money no longer to be spent on construction, million EUR.
    pub spent_meur: f64,
    pub saved_meur: f64,
    /// Operation and maintenance no longer to be paid, million EUR a year.
    pub running_meur_year: f64,
    /// What changes, one line each.
    pub consequences: Vec<String>,
}

impl Campaign {
    /// Price and consequences of removing the work `uid`, or why it cannot be removed.
    pub fn removal_quote(&self, game: &Game, uid: u32) -> Result<RemovalQuote, String> {
        let p = self
            .state
            .projects
            .iter()
            .find(|p| p.uid == uid)
            .ok_or("no such work")?;
        let action = &self.meta.get(&uid).ok_or("this work is not yours")?.action;
        let def = self.cfg.project(&p.def).ok_or("no such project")?;
        let base = projects::capex_meur(def, p.units, p.length_km);
        let price = self.work_price(&def.id);
        // At the prices of today, also for what is already built.
        let capex = base * price.building;
        let (building, spent) = match p.phase {
            ProjectPhase::Building { seasons_left } => {
                let left = f64::from(seasons_left) / f64::from(def.build_seasons.max(1));
                (true, capex * (1.0 - left).clamp(0.0, 1.0))
            }
            ProjectPhase::Operating => (false, capex),
        };
        if !building {
            match action {
                Action::LandUse { .. } | Action::Wetland { .. } => {
                    return Err(
                        "the land has changed for good; order another land use instead".into(),
                    );
                }
                Action::Wastewater { .. } => {
                    return Err("the sewage plants belong to the towns now and keep working".into());
                }
                _ => {}
            }
        }
        Ok(RemovalQuote {
            label: action.label(),
            building,
            spent_meur: spent,
            saved_meur: capex - spent,
            running_meur_year: if building {
                0.0
            } else {
                super::running_meur_year(
                    def,
                    base,
                    price,
                    self.state.maintenance_level.clamp(0.0, 1.0),
                )
            },
            consequences: if building {
                vec!["The building site is closed; nothing of the work remains.".into()]
            } else {
                self.removal_consequences(game, action, p.condition)
            },
        })
    }

    fn removal_consequences(&self, game: &Game, action: &Action, condition: f64) -> Vec<String> {
        let mut v = Vec::new();
        match action {
            Action::Reservoir { unit, capacity_m3 } => {
                let stored = game
                    .basin()
                    .river
                    .waterbodies
                    .get(*unit)
                    .and_then(Option::as_ref)
                    .map_or(0.0, |w| w.storage_m3());
                v.push(format!(
                    "The catchment loses {:.1} Mm3 of storage. The dam is opened and the {:.1} Mm3 behind it run off down the river.",
                    capacity_m3 / 1e6,
                    stored / 1e6
                ));
                v.push(format!(
                    "The valley of unit {unit} becomes river and land again: floods and low flows pass as they come, and fish no longer meet the dam."
                ));
            }
            Action::Wells { unit, capacity_m3d } => v.push(format!(
                "Unit {unit} loses {:.0} m3/day of well water; the groundwater there is no longer drawn down by it.",
                capacity_m3d * condition
            )),
            Action::Pipeline {
                from,
                to,
                capacity_m3d,
            } => v.push(format!(
                "Unit {to} no longer receives up to {:.0} m3/day from unit {from}.",
                capacity_m3d * condition
            )),
            Action::Treatment {
                unit, capacity_m3d, ..
            } => {
                let rows = self.demand_now(game);
                let left = self.infrastructure().treatment_m3d[*unit] - capacity_m3d * condition;
                let level = TreatmentLevel::of(
                    left.max(0.0),
                    rows[*unit].public_withdrawal(),
                    &self.params.treatment,
                );
                v.push(format!(
                    "Unit {unit} loses {:.0} m3/day of treatment.",
                    capacity_m3d * condition
                ));
                if level == TreatmentLevel::None {
                    v.push(format!(
                        "{:.0} people there drink untreated water again.",
                        rows[*unit].connected_population
                    ));
                }
            }
            Action::Station { .. } => v.push(
                "Its measurements end: the map views and the outlook fall back to estimates there."
                    .into(),
            ),
            Action::FloodProtection { unit, persons } => v.push(format!(
                "{:.0} people in the flood zone of unit {unit} lose their protection.",
                persons * condition
            )),
            Action::Floodplain { unit, polder, .. } => v.push(if *polder {
                format!("The polder of unit {unit} no longer takes the top off the floods.")
            } else {
                format!(
                    "The floodplain of unit {unit} is cut off from the river again; floods run off faster."
                )
            }),
            Action::StormWater { unit, .. } => v.push(format!(
                "Rain on the towns of unit {unit} runs off as before the work."
            )),
            Action::SoilCare { unit, .. } => v.push(format!(
                "The fields of unit {unit} are farmed as before: their soil compacts again."
            )),
            Action::BufferStrip { unit, .. } => v.push(format!(
                "The banks of unit {unit} are ploughed again; more soil and nutrients reach the streams."
            )),
            Action::Hydropower {
                unit,
                capacity_mw,
                upgrade,
            } => v.push(if *upgrade {
                format!(
                    "The plant of unit {unit} returns to its old turbines and loses {capacity_mw:.0} MW."
                )
            } else {
                format!(
                    "{capacity_mw:.0} MW of power and their sales are lost. The weir of unit {unit} is taken out: the river keeps its water and fish pass."
                )
            }),
            Action::PumpedStorage { capacity_mw, .. } => v.push(format!(
                "{capacity_mw:.0} MW of storage for wind and solar power are lost."
            )),
            Action::PowerPark { capacity_mw, .. } => v.push(format!(
                "{capacity_mw:.0} MW of wind and solar power and their sales are lost."
            )),
            Action::FishPass { unit, .. } => v.push(format!(
                "Fish are stopped again at the barriers of unit {unit}."
            )),
            Action::RiverRestoration { unit, km, .. } => v.push(format!(
                "The banks of {km:.1} km of river in unit {unit} are fixed and straightened again; the animals that came back leave."
            )),
            Action::HazardProtection { unit } => v.push(format!(
                "Debris flows and avalanches hit the supply works of unit {unit} as often as before."
            )),
            Action::EmergencyPower { unit, .. } => v.push(format!(
                "The waterworks of unit {unit} stand still again when the electricity fails."
            )),
            Action::ElevatedStorage { unit, capacity_m3 } => v.push(format!(
                "Unit {unit} loses {capacity_m3:.0} m3 of water that flows without pumps."
            )),
            Action::Recharge {
                unit,
                kind,
                capacity_m3d,
            } => {
                v.push(format!(
                    "Unit {unit} loses {:.0} m3/day of {}; the groundwater it stored stays and drains away slowly.",
                    capacity_m3d * condition,
                    kind.name().to_lowercase()
                ));
            }
            Action::Desalination { unit, capacity_m3d } => v.push(format!(
                "Unit {unit} loses {:.0} m3/day that no drought could touch.",
                capacity_m3d * condition
            )),
            Action::LandUse { .. } | Action::Wetland { .. } | Action::Wastewater { .. } => {}
        }
        v
    }

    /// Queues the removal of the work `uid` for the end of the season.
    pub fn plan_removal(&mut self, game: &Game, uid: u32) -> Result<(), String> {
        self.need_office()?;
        self.removal_quote(game, uid)?;
        if !self.plan_removals.contains(&uid) {
            self.plan_removals.push(uid);
        }
        Ok(())
    }

    pub fn unplan_removal(&mut self, uid: u32) -> bool {
        let n = self.plan_removals.len();
        self.plan_removals.retain(|u| *u != uid);
        n != self.plan_removals.len()
    }

    /// The works whose removal is queued.
    pub fn planned_removals(&self) -> &[u32] {
        &self.plan_removals
    }

    /// Takes back what the removed works left outside the project list. Call after the turn, with
    /// the works as they were ordered.
    pub(super) fn dismantle(&mut self, game: &mut Game, removed: &[(u32, Action, bool)]) {
        for (uid, action, operating) in removed {
            if !operating {
                continue;
            }
            match action {
                Action::Hydropower {
                    capacity_mw,
                    upgrade,
                    ..
                } => {
                    if let Some(h) = self.hydro.as_mut() {
                        h.remove_player_plant(*uid, *capacity_mw, *upgrade);
                    }
                }
                Action::FishPass { unit, .. } => {
                    if !self.works_at(*unit, "fish_pass")
                        && let Some(f) = self
                            .ecology
                            .as_mut()
                            .and_then(|e| e.fish_passes.get_mut(*unit))
                    {
                        *f = 0;
                    }
                }
                Action::HazardProtection { unit } => {
                    if !self.works_at(*unit, "hazard_protection")
                        && let Some(p) = self
                            .hazards
                            .as_mut()
                            .and_then(|h| h.protected.get_mut(*unit))
                    {
                        *p = false;
                    }
                }
                Action::Station { type_id, unit } => {
                    let at = unit.map_or(Location::Basin, Location::Unit);
                    let net = &mut game.knowledge.network;
                    let id = net
                        .open()
                        .find(|s| !s.shared && s.type_id == *type_id && s.location == at)
                        .map(|s| s.id);
                    if let Some(id) = id {
                        net.close(id);
                    }
                }
                _ => {}
            }
        }
    }

    /// Whether a finished work of the kind still stands in `unit`.
    fn works_at(&self, unit: usize, project: &str) -> bool {
        self.state.projects.iter().any(|p| {
            p.phase == ProjectPhase::Operating
                && self.meta.get(&p.uid).is_some_and(|m| {
                    m.action.project_id() == project && m.action.site_unit() == Some(unit)
                })
        })
    }

    /// The works to remove with their orders, before the turn forgets them.
    pub(super) fn works_to_remove(&self, uids: &[u32]) -> Vec<(u32, Action, bool)> {
        uids.iter()
            .filter_map(|uid| {
                let p = self.state.projects.iter().find(|p| p.uid == *uid)?;
                let m = self.meta.get(uid)?;
                Some((*uid, m.action.clone(), p.phase == ProjectPhase::Operating))
            })
            .collect()
    }
}
