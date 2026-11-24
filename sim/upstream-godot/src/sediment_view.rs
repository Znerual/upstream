//! Map view "Sediment and turbidity" (`docs/modules/sediment.md`, `docs/modules/views.md`): the
//! inspector rows of a unit and the history of its chart.
//!
//! The map value is the season mean suspended sediment of the reach, a measurand of the water
//! quality laboratory (`regions/common/views.toml`, `observe::stations::Measurand::SuspendedSediment`).
//! The inspector adds what the soil-loss equation estimates for the land of the unit (soil eroded
//! and washed into the river last season, the mean over the seasons played), the soil-care
//! programme on its fields, the capacity its reservoir has lost, and the turbidity of the raw
//! water its supply draws, the latter only where a laboratory samples the unit (as the tap water of
//! the quality views).

use upstream_sim::lakes::Waterbody;
use upstream_sim::observe::stations::{Location, Measurand};

use crate::game::Game;

/// Id of the view.
pub const VIEW: &str = "sediment";

/// Whether the game has the sediment layer.
pub fn available(game: &Game) -> bool {
    game.basin().sediment.is_some()
}

/// Land area of a unit, ha.
fn land_ha(game: &Game, unit: usize) -> f64 {
    let basin = game.basin();
    basin.river.reaches[unit].area_km2 * 100.0 * basin.land_fraction(unit)
}

/// Whether a working station that measures suspended sediment stands in `unit`.
fn lab_in(game: &Game, unit: usize) -> bool {
    let k = &game.knowledge;
    k.network.stations.iter().any(|s| {
        !s.failed
            && s.location == Location::Unit(unit)
            && k.network.types.get(&s.type_id).is_some_and(|t| {
                t.channels
                    .iter()
                    .any(|c| c.measurand == Measurand::SuspendedSediment)
            })
    })
}

/// Inspector rows of `unit` in the sediment view (empty in other views or without the layer).
pub fn extra_rows(game: &Game, view_id: &str, unit: usize) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if view_id != VIEW {
        return rows;
    }
    let (Some(layer), Some(ls)) = (game.basin().sediment.as_ref(), game.landscape.as_ref()) else {
        return rows;
    };
    let history = &ls.sediment_history;
    let ha = land_ha(game, unit).max(1e-9);
    if let Some(last) = history.last() {
        let eroded = last.eroded_t.get(unit).copied().unwrap_or(0.0);
        let delivered = last.delivered_t.get(unit).copied().unwrap_or(0.0);
        let seasons = history.len() as f64;
        let mean_year = 4.0
            * history
                .iter()
                .map(|h| h.eroded_t.get(unit).copied().unwrap_or(0.0))
                .sum::<f64>()
            / seasons
            / ha;
        rows.push((
            "Soil loss".into(),
            format!(
                "{:.2} t/ha last season, {mean_year:.1} t/ha a year over the {} seasons played (estimate of the soil-loss equation; fields in Austria lose about 6 t/ha a year, meadows about 1)",
                eroded / ha,
                history.len()
            ),
        ));
        let total_eroded: f64 = history
            .iter()
            .map(|h| h.eroded_t.get(unit).copied().unwrap_or(0.0))
            .sum();
        let total_delivered: f64 = history
            .iter()
            .map(|h| h.delivered_t.get(unit).copied().unwrap_or(0.0))
            .sum();
        let share = if total_eroded > 0.0 {
            format!(
                ", {:.0} % of the soil eroded",
                100.0 * (total_delivered / total_eroded).min(1.0)
            )
        } else {
            String::new()
        };
        rows.push((
            "Into the river".into(),
            format!(
                "{delivered:.0} t of soil and glacial flour last season, {:.0} t a year over the seasons played{share}; the rest settles on the slopes, in the karst or in wetlands",
                4.0 * total_delivered / seasons
            ),
        ));
    } else {
        rows.push((
            "Soil loss".into(),
            "known after the first season (estimate of the soil-loss equation)".into(),
        ));
    }
    let care = layer.soil_care.get(unit).copied().unwrap_or(0.0);
    if care > 0.0 {
        rows.push((
            "Soil care".into(),
            format!(
                "cover crops on {:.0} % of the fields lower their soil loss by {:.0} %",
                100.0 * care,
                100.0 * care * (1.0 - layer.params.care_cover_factor)
            ),
        ));
    }
    if let Some(Waterbody::Reservoir(r)) = game
        .basin()
        .river
        .waterbodies
        .get(unit)
        .and_then(Option::as_ref)
    {
        let lost = 1.0 - r.capacity_m3() / r.params.capacity_m3.max(1.0);
        let last_m3 = history
            .last()
            .and_then(|h| {
                let a = h.capacity_share.get(unit).copied().flatten()?;
                let b = history
                    .len()
                    .checked_sub(2)
                    .and_then(|k| history[k].capacity_share.get(unit).copied().flatten())
                    .unwrap_or(1.0);
                Some((b - a).max(0.0) * r.params.capacity_m3)
            })
            .unwrap_or(0.0);
        rows.push((
            "Reservoir".into(),
            format!(
                "{:.1} of {:.1} Mm3 left, {:.2} % lost to sediment since it was built ({:.0} m3 last season; dredging restores it)",
                r.capacity_m3() / 1e6,
                r.params.capacity_m3 / 1e6,
                100.0 * lost,
                last_m3
            ),
        ));
    }
    if let Some(n) = ls
        .last_nodes
        .get(unit)
        .filter(|n| n.days > 0 && n.raw_turbidity_max > 0.0)
    {
        rows.push((
            "Raw water".into(),
            if lab_in(game, unit) {
                format!(
                    "turbidity {:.1} NTU on average, {:.0} NTU at most; the tap water was above 1 NTU on {} of {} days",
                    n.raw_turbidity_mean, n.raw_turbidity_max, n.days_turbid, n.days
                )
            } else {
                "turbidity not measured: no laboratory samples this unit".into()
            },
        ));
    }
    rows
}

/// History of a unit for the inspector chart: (middle of the season as a decimal year,
/// soil loss of the season in t/ha, season mean suspended sediment in mg/L, reservoir capacity
/// left as a share of the original).
pub fn history(game: &Game, unit: usize) -> Vec<(f64, f64, f64, Option<f64>)> {
    let Some(ls) = game.landscape.as_ref() else {
        return Vec::new();
    };
    let ha = land_ha(game, unit).max(1e-9);
    ls.sediment_history
        .iter()
        .map(|h| {
            (
                h.mid_year,
                h.eroded_t.get(unit).copied().unwrap_or(0.0) / ha,
                h.ssc_mean_mg_l.get(unit).copied().unwrap_or(0.0),
                h.capacity_share.get(unit).copied().flatten(),
            )
        })
        .collect()
}

/// Shares of the original reservoir capacity lost to sediment at which the season report tells.
const LOSS_STEPS: [f64; 5] = [0.05, 0.1, 0.25, 0.5, 0.75];

/// Messages of the last season (unit, text): a reservoir that passed a step of capacity lost to
/// sediment (5, 10, 25, 50 or 75 percent of its original capacity).
pub fn season_messages(game: &Game) -> Vec<(usize, String)> {
    let Some(ls) = game.landscape.as_ref() else {
        return Vec::new();
    };
    let h = &ls.sediment_history;
    match (h.last(), h.len().checked_sub(2).and_then(|k| h.get(k))) {
        (Some(now), Some(before)) => capacity_messages(&now.capacity_share, &before.capacity_share),
        _ => Vec::new(),
    }
}

/// The capacity steps passed between two seasons (shares of the original capacity left per unit).
fn capacity_messages(now: &[Option<f64>], before: &[Option<f64>]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (u, (a, b)) in now.iter().zip(before).enumerate() {
        let (Some(a), Some(b)) = (a, b) else { continue };
        let (lost_now, lost_before) = (1.0 - a, 1.0 - b);
        if let Some(step) = LOSS_STEPS
            .iter()
            .rev()
            .find(|&&s| lost_now >= s && lost_before < s)
        {
            out.push((
                u,
                format!(
                    "The reservoir of unit {u} has lost {:.0} % of its capacity to sediment from its catchment; less storage for dry seasons and floods. Dredging restores it, soil care and forest upstream slow it.",
                    100.0 * step
                ),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reservoir_messages_tell_each_capacity_step_once() {
        let before = [Some(0.96), None, Some(0.91), Some(0.80)];
        let now = [Some(0.94), None, Some(0.89), Some(0.79)];
        let m = capacity_messages(&now, &before);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].0, 0);
        assert!(m[0].1.contains("lost 5 %"));
        assert!(m[1].1.contains("lost 10 %"));
        // Nothing when no step is passed.
        assert!(capacity_messages(&now, &now).is_empty());
    }
}
