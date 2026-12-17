//! Floodplains, retention polders, storm water and soil care: placement checks, prices, the
//! effect of the working projects on the basin every season, the compaction path of the fields
//! and the approval of the interest groups (roadmap item 14 and the compaction lever;
//! `docs/modules/floodplains.md`, `docs/modules/stormwater.md`, `docs/modules/soil.md`).
//!
//! Rules: `[floodplain]`, `[polder]`, `[storm_water]`, `[soil_care]` and `[compaction]` of
//! `regions/common/landscape.toml`; costs and delays: the projects `floodplain_restoration`,
//! `retention_polder`, `storm_retention`, `storm_unsealing`, `sewer_separation` and `soil_care`
//! of `regions/common/projects.toml` (kind `landscape`).
//!
//! Effects are recomputed every season from the working projects, scaled by their condition, so
//! a neglected polder holds less and a retired programme stops:
//!
//! - floodplain: `Basin::set_floodplain` with the reconnected area, 1 m depth and the bankfull
//!   flow of the unit's flood statistics as threshold; polder: `Basin::set_polder` with the
//!   opening flow of the 10-year flood. Lower peaks lower the flood repair of the water fund
//!   without any further hook (`costs.rs` reads the simulated peaks);
//! - storm water: the retention basins of the served sealed area (`Basin::set_storm_basin`), the
//!   disconnected share of the impervious surface (`Basin::set_disconnected`), and the overflow
//!   factor of the combined sewers in the quality chain;
//! - compaction: the compacted share of the fields follows a target, the path of the rules times
//!   the soil-protection law and the soil-care cut, with a build-up and a recovery time constant.
//!   Only units with the layered soil respond (`Basin::has_layered_soil`).

use upstream_game::groups::Shock;
use upstream_game::policy::SimInputs;
use upstream_game::state::ProjectPhase;
use upstream_sim::basin::Basin;
use upstream_sim::floodplain::FloodplainParams;

use super::{Action, Campaign};
use crate::game::Game;
use crate::landscape_actions::WetlandApproval;

/// Storm-water measures: id and name.
pub const MEASURES: [(&str, &str); 3] = [
    ("retention", "Retention basins"),
    ("unsealing", "Unsealing and roof disconnection"),
    ("separation", "Separate sewers"),
];

/// Display name of a storm-water measure.
pub fn measure_name(id: &str) -> &'static str {
    MEASURES
        .iter()
        .find(|m| m.0 == id)
        .map_or("Storm-water measure", |m| m.1)
}

/// What the projects give one unit (condition-weighted for the working ones).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitWorks {
    /// Reconnected floodplain and polder area, ha.
    pub floodplain_ha: f64,
    pub polder_ha: f64,
    /// Shares of the sealed area served by retention basins, disconnected, separated.
    pub retention: f64,
    pub unsealing: f64,
    pub separation: f64,
    /// Soil-care programme (0 to 1, its condition).
    pub soil_care: f64,
    /// Share of the field banks of the unit's streams with a riparian strip (0 to 1).
    pub buffer: f64,
}

/// State of the land and town works of a campaign.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct FloodLand {
    /// Compacted share of the field surface of every unit (follows its target with a lag);
    /// empty without a land-cover layer (then no compaction is applied).
    pub compaction: Vec<f64>,
}

impl FloodLand {
    /// Whether the compaction path is applied (the package has a land-cover layer).
    pub fn active(&self) -> bool {
        !self.compaction.is_empty()
    }
}

/// Seasons per year of the compaction lag.
const SEASON_YEARS: f64 = 0.25;

fn add(works: &mut [UnitWorks], action: &Action, weight: f64) {
    match action {
        Action::Floodplain {
            unit,
            hectares,
            polder,
        } => {
            if *polder {
                works[*unit].polder_ha += weight * hectares;
            } else {
                works[*unit].floodplain_ha += weight * hectares;
            }
        }
        Action::StormWater {
            unit,
            measure,
            share,
            ..
        } => {
            let w = &mut works[*unit];
            let slot = match measure.as_str() {
                "retention" => &mut w.retention,
                "unsealing" => &mut w.unsealing,
                _ => &mut w.separation,
            };
            *slot = (*slot + weight * share).min(1.0);
        }
        Action::SoilCare { unit, .. } => {
            works[*unit].soil_care = (works[*unit].soil_care + weight).min(1.0);
        }
        Action::BufferStrip { unit, .. } => {
            works[*unit].buffer = (works[*unit].buffer + weight).min(1.0);
        }
        _ => {}
    }
}

/// Length of river in a unit along which the floodplain strip runs, km: the unit's reach, but at
/// least the radius of a circle of the unit's area. The water of a unit of area `A` travels at
/// least about `sqrt(A / pi)` to its outlet; the reach of a unit at the edge of the domain or at a
/// confluence just inside it is one or two grid cells long (0.2 km for some units of 100 to
/// 400 km2 in the country package), which would leave such a unit almost no floodplain.
pub fn floodplain_length_km(reach: &upstream_sim::river::Reach) -> f64 {
    reach
        .length_km
        .max((reach.area_km2.max(0.0) / std::f64::consts::PI).sqrt())
}

/// Restorable floodplain of a unit, ha: a strip along its river ([`floodplain_length_km`]) as
/// wide as `width_per_sqrt_flow * sqrt(mean annual flood)`, at most `max_unit_share` of the unit.
pub fn restorable_floodplain_ha(
    rules: &crate::landscape_actions::FloodplainRules,
    flood: &upstream_game::summary::FloodFrequency,
    reach: &upstream_sim::river::Reach,
) -> f64 {
    let width_m =
        rules.width_per_sqrt_flow * super::costs::mean_annual_maximum(flood).max(0.0).sqrt();
    let strip_ha = floodplain_length_km(reach) * 1000.0 * width_m / 1.0e4;
    strip_ha.min(rules.max_unit_share * reach.area_km2 * 100.0)
}

/// Restorable floodplain of every unit for a game without player actions (the Floodplains view
/// of a landscape-only package): the flood statistics of the campaign (`[flood]` of
/// `actions.toml`, `costs::unit_flood_statistics`, cached in `cache_dir`) and the strip of
/// [`restorable_floodplain_ha`]; 0 for a unit without flood statistics.
pub fn restorable_floodplain_all(
    game: &Game,
    flood: &crate::water::FloodStatRules,
    rules: &crate::landscape_actions::FloodplainRules,
    cache_dir: Option<&std::path::Path>,
    progress: &crate::load_progress::Progress,
) -> Vec<f64> {
    super::costs::unit_flood_statistics(game, flood, cache_dir, progress)
        .iter()
        .zip(&game.package().reaches)
        .map(|(g, r)| {
            g.as_ref()
                .map_or(0.0, |g| restorable_floodplain_ha(rules, g, r))
        })
        .collect()
}

impl Campaign {
    /// What the working projects give every unit, condition included, plus `extra` as if it
    /// were finished.
    pub fn works(&self, extra: Option<&Action>) -> Vec<UnitWorks> {
        let mut works = vec![UnitWorks::default(); self.units];
        for p in &self.state.projects {
            if let (Some(meta), ProjectPhase::Operating) = (self.meta.get(&p.uid), &p.phase) {
                add(&mut works, &meta.action, p.condition);
            }
        }
        if let Some(a) = extra {
            add(&mut works, a, 1.0);
        }
        works
    }

    /// Works built, being built or ordered (at full size): the placement limits count them.
    fn committed_works(&self, committed: &[Action]) -> Vec<UnitWorks> {
        let mut works = vec![UnitWorks::default(); self.units];
        for a in committed {
            add(&mut works, a, 1.0);
        }
        works
    }

    /// Restorable floodplain of a unit, ha ([`restorable_floodplain_ha`]); `None` without flood
    /// statistics.
    pub fn floodplain_potential_ha(&self, game: &Game, unit: usize) -> Option<f64> {
        let g = self.flood_statistics(unit)?;
        Some(restorable_floodplain_ha(
            &self.scape.rules.floodplain,
            &g,
            &game.package().reaches[unit],
        ))
    }

    /// Sealed (impervious) area of a unit's land cover, ha (0 without the layer).
    pub fn sealed_ha(&self, game: &Game, unit: usize) -> f64 {
        game.basin().landcover.as_ref().map_or(0.0, |c| {
            c.impervious_share(unit) * game.package().reaches[unit].area_km2 * 100.0
        })
    }

    /// Sealed area of every unit, ha.
    fn sealed_all(&self, game: &Game) -> Vec<f64> {
        (0..self.units).map(|u| self.sealed_ha(game, u)).collect()
    }

    /// Farmland (crop and grass) of a unit, ha (0 without the land-cover layer).
    pub fn farmland_ha(&self, game: &Game, unit: usize) -> f64 {
        game.basin().landcover.as_ref().map_or(0.0, |c| {
            (c.group_share(unit, "crop") + c.group_share(unit, "grass"))
                * game.package().reaches[unit].area_km2
                * 100.0
        })
    }

    /// One line for the inspector on the soil and the land works of a unit: compaction of the
    /// fields and whether the soil responds to it, floodplain and storm-water works.
    pub fn soil_text(&self, game: &Game, unit: usize) -> String {
        let mut parts = Vec::new();
        match self.flood_land.compaction.get(unit) {
            Some(c) if game.basin().has_layered_soil(unit) => parts.push(format!(
                "Fields {:.0} percent compacted (reference of the calibration {:.0} percent)",
                100.0 * c,
                100.0 * self.scape.rules.compaction.reference()
            )),
            Some(c) => parts.push(format!(
                "Fields {:.0} percent compacted; no effect on the water here: this package simulates the soil as one store",
                100.0 * c
            )),
            None => parts.push("No land-cover data: compaction not simulated".into()),
        }
        let w = self.works(None)[unit];
        if w.floodplain_ha + w.polder_ha > 0.0 {
            parts.push(format!(
                "{:.0} ha floodplain reconnected, {:.0} ha polder",
                w.floodplain_ha, w.polder_ha
            ));
        }
        if w.retention + w.unsealing + w.separation > 0.0 {
            parts.push(format!(
                "sealed area with retention {:.0} percent, disconnected {:.0} percent, separate sewers {:.0} percent",
                100.0 * w.retention,
                100.0 * w.unsealing,
                100.0 * w.separation
            ));
        }
        if w.soil_care > 0.0 {
            parts.push("soil-care programme".into());
        }
        parts.join("; ")
    }

    /// Bankfull flow and polder opening flow of a unit, m3/s.
    fn thresholds(&self, unit: usize) -> Option<(f64, f64)> {
        let g = self.flood_statistics(unit)?;
        let r = &self.scape.rules;
        Some((
            g.quantile(r.floodplain.bankfull_return_years),
            g.quantile(r.polder.open_return_years),
        ))
    }

    /// Compacted share of the fields of every unit now (empty without land cover).
    pub fn field_compaction(&self) -> &[f64] {
        &self.flood_land.compaction
    }

    /// Area of the player's units, km2.
    fn own_area_km2(&self, game: &Game) -> f64 {
        game.package()
            .reaches
            .iter()
            .enumerate()
            .filter(|(u, _)| self.owners.is_own(*u))
            .map(|(_, r)| r.area_km2)
            .sum()
    }

    /// Percent of the player's area covered by reconnected floodplain and by polders, and percent
    /// of the player's farmland in a soil-care programme, for `works`.
    fn approval_percents(&self, game: &Game, works: &[UnitWorks]) -> (f64, f64, f64) {
        let area_ha = self.own_area_km2(game) * 100.0;
        let own = |u: &usize| self.owners.is_own(*u);
        let sum = |f: &dyn Fn(usize) -> f64| (0..self.units).filter(own).map(f).sum::<f64>();
        let plain = sum(&|u| works[u].floodplain_ha);
        let polder = sum(&|u| works[u].polder_ha);
        let farm = sum(&|u| self.farmland_ha(game, u));
        let cared = sum(&|u| works[u].soil_care * self.farmland_ha(game, u));
        let pct = |x: f64, of: f64| if of > 0.0 { 100.0 * x / of } else { 0.0 };
        (pct(plain, area_ha), pct(polder, area_ha), pct(cared, farm))
    }

    /// Percent of the strip area of the player's units planted, for `works`.
    fn buffer_percent(&self, game: &Game, works: &[UnitWorks]) -> f64 {
        let own = |u: &usize| self.owners.is_own(*u);
        let all: f64 = (0..self.units)
            .filter(own)
            .map(|u| self.strip_ha(game, u))
            .sum();
        let done: f64 = (0..self.units)
            .filter(own)
            .map(|u| works[u].buffer * self.strip_ha(game, u))
            .sum();
        if all > 0.0 { 100.0 * done / all } else { 0.0 }
    }

    /// Target shifts of the interest groups from the floodplains, polders and soil-care
    /// programmes that work now (`[[floodplain.approval]]` and the like); sent every season.
    pub fn flood_land_shocks(&self, game: &Game) -> Vec<Shock> {
        let works = self.works(None);
        let (plain, polder, care) = self.approval_percents(game, &works);
        let r = &self.scape.rules;
        let mut out = Vec::new();
        let mut push = |label: &str, list: &[WetlandApproval], pct: f64| {
            if pct.abs() > 1e-9 {
                for a in list {
                    out.push(Shock {
                        label: label.into(),
                        group: Some(a.group.clone()),
                        points: a.points_per_percent * pct,
                    });
                }
            }
        };
        push("floodplains reconnected", &r.floodplain.approval, plain);
        push("retention polders", &r.polder.approval, polder);
        push("soil-care payments", &r.soil_care.approval, care);
        let buffers = self.buffer_percent(game, &works);
        push("buffer strips", &r.buffer_strip.approval, buffers);
        out
    }

    /// One sentence on the standing approval shift with `extra` finished.
    fn flood_land_approval_text(&self, game: &Game, extra: &Action) -> String {
        let works = self.works(Some(extra));
        let (plain, polder, care) = self.approval_percents(game, &works);
        let r = &self.scape.rules;
        let (list, pct, what) = match extra {
            Action::Floodplain { polder: false, .. } => (
                &r.floodplain.approval,
                plain,
                format!("reconnected floodplain then {plain:.2} percent of the country's area"),
            ),
            Action::Floodplain { .. } => (
                &r.polder.approval,
                polder,
                format!("polders then {polder:.2} percent of the country's area"),
            ),
            Action::SoilCare { .. } => (
                &r.soil_care.approval,
                care,
                format!("{care:.1} percent of the farmland then in soil-care programmes"),
            ),
            Action::BufferStrip { .. } => {
                let pct = self.buffer_percent(game, &works);
                (
                    &r.buffer_strip.approval,
                    pct,
                    format!("{pct:.1} percent of the field banks then with strips"),
                )
            }
            _ => return String::new(),
        };
        let parts: Vec<String> = list
            .iter()
            .map(|a| {
                let name = self
                    .cfg
                    .group(&a.group)
                    .map_or_else(|| a.group.clone(), |d| d.name.clone());
                format!("{name} {:+.1}", a.points_per_percent * pct)
            })
            .collect();
        if parts.is_empty() {
            return String::new();
        }
        format!(
            " With all such works, {what}; target approval while they work: {}.",
            parts.join(", ")
        )
    }

    /// Checks and prices a floodplain, storm-water or soil-care order: the effect sentence and
    /// the project units (`None`: the build order's own capacity).
    pub(super) fn quote_flood_land(
        &self,
        game: &Game,
        action: &Action,
        committed: &[Action],
        warnings: &mut Vec<String>,
    ) -> Result<(String, Option<f64>), String> {
        let built = self.committed_works(committed);
        let rules = &self.scape.rules;
        match action {
            Action::Floodplain {
                unit,
                hectares,
                polder,
            } => {
                let unit = *unit;
                let potential = self
                    .floodplain_potential_ha(game, unit)
                    .ok_or("this package has no flood record for the river")?;
                let (bankfull, open) = self.thresholds(unit).ok_or("no flood statistics")?;
                let min = if *polder {
                    rules.polder.min_hectares
                } else {
                    rules.floodplain.min_hectares
                };
                if !hectares.is_finite() || *hectares < min {
                    return Err(format!("an order covers at least {min:.0} ha"));
                }
                let used = built[unit].floodplain_ha + built[unit].polder_ha;
                let free = (potential - used).max(0.0);
                if *hectares > free + 1e-6 {
                    return Err(format!(
                        "unit {unit} has {potential:.0} ha of restorable floodplain along its river; {used:.0} ha are reconnected, diked as polders or ordered, so at most {free:.0} ha are left"
                    ));
                }
                let effect = if *polder {
                    let volume = hectares * 1.0e4 * rules.polder.depth_m;
                    format!(
                        "Dikes {hectares:.0} ha of floodplain at unit {unit} as a controlled retention polder of {:.1} Mm3: its inlet opens when the river passes the {:.0}-year flood ({open:.0} m3/s) and takes the flood peak until full, then the polder is emptied over a few days. Peaks of the unit and the units below fall, so the water fund repairs less; the fields inside are flooded about once a decade and recharge the groundwater when they are.",
                        volume / 1.0e6,
                        rules.polder.open_return_years
                    )
                } else {
                    format!(
                        "Reconnects {hectares:.0} ha of former floodplain along the river of unit {unit} (levees removed or set back; {potential:.0} ha restorable): above the bankfull flow ({bankfull:.0} m3/s, about the {:.1}-year flood) part of the overbank water spreads over it, up to {:.1} Mm3, and drains back over days. Flood peaks of the unit and below fall, the flooded land recharges the groundwater and floodplain habitat returns; the land leaves farming.",
                        rules.floodplain.bankfull_return_years,
                        hectares * 1.0e4 * rules.floodplain.depth_m / 1.0e6
                    )
                };
                let outlook = if *polder {
                    String::new()
                } else {
                    self.outlook_text(game, action)
                };
                Ok((
                    effect + &outlook + &self.flood_land_approval_text(game, action),
                    None,
                ))
            }
            Action::StormWater {
                unit,
                measure,
                share,
                ..
            } => {
                let unit = *unit;
                if game.basin().landcover.is_none() {
                    return Err("this package has no land-cover data (no sealed area)".into());
                }
                let sealed = self.sealed_ha(game, unit);
                if sealed < 1.0 {
                    return Err(format!(
                        "unit {unit} has almost no sealed area ({sealed:.1} ha)"
                    ));
                }
                let sw = &rules.storm_water;
                let (have, max) = match measure.as_str() {
                    "retention" => (built[unit].retention, sw.retention_max_share),
                    "unsealing" => (built[unit].unsealing, sw.unsealing_max_share),
                    "separation" => {
                        let plants = game
                            .landscape
                            .as_ref()
                            .and_then(|l| l.quality.as_ref())
                            .and_then(|q| q.plant_summary(unit));
                        if plants.is_none() {
                            return Err(format!(
                                "unit {unit} has no wastewater plant and so no combined sewers to separate"
                            ));
                        }
                        (built[unit].separation, sw.separation_max_share)
                    }
                    other => return Err(format!("unknown storm-water measure {other:?}")),
                };
                if !share.is_finite() || *share < 0.01 {
                    return Err("set a share of at least 1 percent of the sealed area".into());
                }
                if *share > sw.max_step + 1e-9 {
                    return Err(format!(
                        "an order may cover at most {:.0} percent of the sealed area",
                        100.0 * sw.max_step
                    ));
                }
                if have + share > max + 1e-9 {
                    return Err(format!(
                        "{} can cover at most {:.0} percent of the sealed area of unit {unit}; {:.0} percent are built or ordered",
                        measure_name(measure),
                        100.0 * max,
                        100.0 * have
                    ));
                }
                let ha = share * sealed;
                let def = self
                    .cfg
                    .project(action.project_id())
                    .ok_or("storm-water project missing in projects.toml")?;
                let (units, effect) = match measure.as_str() {
                    "retention" => {
                        let volume = ha * sw.retention_m3_per_ha;
                        (
                            volume / def.unit_size,
                            format!(
                                "Retention and infiltration basins of {volume:.0} m3 for {ha:.0} ha of the {sealed:.0} ha sealed in unit {unit} ({:.0} m3 per ha): they catch the runoff of roofs and streets, release it through a throttle and let part of it soak away. Urban fast runoff and combined-sewer overflows fall; a daily model shows the throttle only as a shift of part of a storm day's runoff to the next day.",
                                sw.retention_m3_per_ha
                            ),
                        )
                    }
                    "unsealing" => (
                        ha / def.unit_size,
                        format!(
                            "Disconnects {ha:.0} ha of the {sealed:.0} ha sealed in unit {unit} from the drains (soakaways, swales, green roofs, permeable paving): their rain soaks into the ground instead of running off, recharging the groundwater; urban fast runoff and combined-sewer overflows fall."
                        ),
                    ),
                    _ => (
                        ha / def.unit_size,
                        format!(
                            "Gives {ha:.0} ha of the {sealed:.0} ha sealed in unit {unit} a separate storm sewer: their rain no longer reaches the combined sewer, so overflows of untreated sewage into the river fall. The river gets the same storm water as before."
                        ),
                    ),
                };
                if measure != "separation" && !game.basin().has_layered_soil(unit) {
                    warnings.push(
                        "the soakaways recharge the response zone of the soil; the overflow and runoff effects apply"
                            .into(),
                    );
                }
                Ok((effect, Some(units)))
            }
            Action::SoilCare { unit, .. } => {
                let unit = *unit;
                if game.basin().landcover.is_none() || !self.flood_land.active() {
                    return Err("this package has no land-cover data (no farmland)".into());
                }
                let farm = self.farmland_ha(game, unit);
                if farm < 10.0 {
                    return Err(format!("unit {unit} has almost no farmland ({farm:.0} ha)"));
                }
                if built[unit].soil_care > 0.0 {
                    return Err("this unit already has a soil-care programme".into());
                }
                let def = self
                    .cfg
                    .project("soil_care")
                    .ok_or("soil_care missing in projects.toml")?;
                let cut = rules.soil_care.compaction_cut;
                let now = self.flood_land.compaction.get(unit).copied().unwrap_or(0.0);
                let mut effect = format!(
                    "Pays the farmers of unit {unit} to farm {farm:.0} ha with fixed wheel lanes, lighter machines and cover crops: the compacted share of the fields (now {:.0} percent) falls by {:.0} percent of its target over the coming years, so more of a heavy rain soaks in and less runs off.",
                    100.0 * now,
                    100.0 * cut
                );
                if !game.basin().has_layered_soil(unit) {
                    effect = format!(
                        "Pays the farmers of unit {unit} to farm {farm:.0} ha with fixed wheel lanes, lighter machines and cover crops. No effect on the water in this package: its soil is simulated as one store, which does not respond to compaction."
                    );
                    warnings.push(
                        "no hydrological effect: the soil of this package is a single store".into(),
                    );
                }
                Ok((
                    effect + &self.flood_land_approval_text(game, action),
                    Some(farm / def.unit_size),
                ))
            }
            Action::BufferStrip { unit, .. } => {
                let unit = *unit;
                if game.basin().sediment.is_none() {
                    return Err("this package has no stream map (sediment layer)".into());
                }
                let ha = self.strip_ha(game, unit);
                if ha < 0.5 {
                    return Err(format!(
                        "unit {unit} has almost no streams beside fields ({ha:.1} ha of strip)"
                    ));
                }
                if built[unit].buffer > 0.0 {
                    return Err("this unit already has buffer strips".into());
                }
                let p = &self.scape.levers;
                let w = p.buffer_width_m;
                let (s, n, ph) = p.buffer_retention(1.0);
                let effect = format!(
                    "Pays the farmers of unit {unit} to plant {w:.0} m wide strips of trees and grass on {ha:.0} ha along the streams beside their fields: the strips hold back about {:.0} percent of the soil, {:.0} percent of the nitrogen and {:.0} percent of the phosphorus the fields wash off (Zhang et al. 2010), and their shade keeps the stream up to {:.1} K cooler in summer.",
                    100.0 * s,
                    100.0 * n,
                    100.0 * ph,
                    p.shade_cooling_k
                );
                Ok((
                    effect
                        + &self.outlook_text(game, action)
                        + &self.flood_land_approval_text(game, action),
                    Some(ha),
                ))
            }
            _ => Err("not a floodplain, storm-water or soil order".into()),
        }
    }

    /// Floodplain and polder of a unit for its works (`None` where there is none).
    fn plain_params(&self, unit: usize, w: &UnitWorks) -> [Option<FloodplainParams>; 2] {
        let Some((bankfull, open)) = self.thresholds(unit) else {
            return [None, None];
        };
        let f = &self.scape.rules.floodplain;
        let p = &self.scape.rules.polder;
        let plain = (w.floodplain_ha > 0.0).then_some(FloodplainParams {
            area_m2: w.floodplain_ha * 1.0e4,
            max_depth_m: f.depth_m,
            threshold_m3s: bankfull,
            inflow_share: f.inflow_share,
            release_days: f.release_days,
            seepage_mm_day: f.seepage_mm_day,
        });
        let polder = (w.polder_ha > 0.0).then_some(FloodplainParams {
            area_m2: w.polder_ha * 1.0e4,
            max_depth_m: p.depth_m,
            threshold_m3s: open,
            inflow_share: p.inflow_share,
            release_days: p.release_days,
            seepage_mm_day: p.seepage_mm_day,
        });
        [plain, polder]
    }

    /// Overflow factor of the combined sewers of a unit for its works.
    pub fn overflow_factor(&self, w: &UnitWorks) -> f64 {
        let cut = self.scape.rules.storm_water.retention_overflow_cut;
        ((1.0 - cut * w.retention) * (1.0 - w.unsealing) * (1.0 - w.separation)).clamp(0.0, 1.0)
    }

    /// Puts floodplains, polders, storm-water basins and disconnected roofs of `works` into
    /// `basin` (units without works and without a store are left alone); `sealed` is the sealed
    /// area of every unit, ha.
    fn apply_works(&self, sealed: &[f64], basin: &mut Basin, works: &[UnitWorks]) {
        let sw = &self.scape.rules.storm_water;
        for (u, w) in works.iter().enumerate() {
            let [plain, polder] = self.plain_params(u, w);
            if plain.is_some() || basin.river.floodplain(u).is_some() {
                basin.set_floodplain(u, plain);
            }
            if polder.is_some() || basin.river.polder(u).is_some() {
                basin.set_polder(u, polder);
            }
            let volume = w.retention * sealed[u] * sw.retention_m3_per_ha;
            if volume > 0.0 || basin.storm_basins.get(u).is_some_and(Option::is_some) {
                basin.set_storm_basin(
                    u,
                    volume,
                    volume / sw.retention_depth_m.max(0.1),
                    sw.retention_release_days,
                    sw.retention_seepage_mm_day,
                );
            }
            // Cover crops of the soil-care programme lower the cover factor of the fields
            // (sediment layer; no effect without it).
            basin.set_soil_care(u, w.soil_care);
            if w.unsealing > 0.0
                || basin
                    .landcover
                    .as_ref()
                    .is_some_and(|c| c.disconnected(u) > 0.0)
            {
                basin.set_disconnected(u, w.unsealing);
            }
        }
    }

    /// Target compaction of the fields of every unit: the path of the year, the soil-protection
    /// law (player's units) and the soil-care programmes.
    fn compaction_targets(&self, game: &Game, inputs: &SimInputs, works: &[UnitWorks]) -> Vec<f64> {
        let year = f64::from(self.game_year(game)) + 0.5;
        let base = self.scape.rules.compaction.at(year);
        let cut = self.scape.rules.soil_care.compaction_cut;
        (0..self.units)
            .map(|u| {
                let law = if self.owners.is_own(u) {
                    inputs.compaction_multiplier
                } else {
                    1.0
                };
                base * law * (1.0 - cut * works[u].soil_care)
            })
            .collect()
    }

    /// After the spin-up: the compaction reference of the calibration and the compaction of the
    /// first year (only with a land-cover layer, which knows the fields).
    pub(super) fn init_flood_land(&mut self, game: &mut Game) {
        if game.basin().landcover.is_none() {
            return;
        }
        let rules = &self.scape.rules.compaction;
        let year = f64::from(self.game_year(game)) + 0.5;
        let start = rules.at(year);
        let reference = rules.reference();
        self.flood_land.compaction = vec![start; self.units];
        let basin = game.basin_mut();
        basin.compaction_reference = reference;
        for u in 0..self.units {
            basin.set_compaction(u, start);
        }
    }

    /// Every season before the simulation: works into the basin, overflow factors into the
    /// quality chain, the compaction one season further towards its target.
    pub(super) fn apply_flood_land(&mut self, game: &mut Game) {
        let works = self.works(None);
        let sealed = self.sealed_all(game);
        self.apply_works(&sealed, game.basin_mut(), &works);
        let factors: Vec<f64> = works.iter().map(|w| self.overflow_factor(w)).collect();
        if let Some(q) = game.landscape.as_mut().and_then(|l| l.quality.as_mut()) {
            q.set_overflow_factors(&factors);
        }
        if !self.flood_land.active() {
            return;
        }
        let targets = self.compaction_targets(game, &self.inputs, &works);
        let rules = &self.scape.rules.compaction;
        let basin = game.basin_mut();
        for (u, (c, t)) in self
            .flood_land
            .compaction
            .iter_mut()
            .zip(&targets)
            .enumerate()
        {
            let tau = if *t > *c {
                rules.build_up_years
            } else {
                rules.recovery_years
            };
            *c += (t - *c) * (1.0 - (-SEASON_YEARS / tau.max(1e-3)).exp());
            basin.set_compaction(u, *c);
        }
    }

    /// Preview: the works of `extra` as if finished, and the compaction scaled by the change of
    /// its target that `extra` or `inputs` (a soil law) brings.
    pub(super) fn scenario_flood_land(
        &self,
        game: &Game,
        basin: &mut Basin,
        extra: Option<&Action>,
        inputs: &SimInputs,
    ) {
        let ours = matches!(
            extra,
            Some(Action::Floodplain { .. } | Action::StormWater { .. } | Action::SoilCare { .. })
        );
        let works = self.works(if ours { extra } else { None });
        if ours {
            self.apply_works(&self.sealed_all(game), basin, &works);
        }
        if !self.flood_land.active() {
            return;
        }
        let now = self.compaction_targets(game, &self.inputs, &self.works(None));
        let with = self.compaction_targets(game, inputs, &works);
        for (u, (a, b)) in now.iter().zip(&with).enumerate() {
            if *a > 0.0 && (a - b).abs() > 1e-12 {
                basin.set_compaction(u, self.flood_land.compaction[u] * b / a);
            }
        }
    }
}
