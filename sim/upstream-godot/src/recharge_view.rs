//! Inspector rows of managed aquifer recharge (`docs/modules/managed-recharge.md`) in the
//! groundwater view, and the history of the water the works put into the aquifer for its chart.

use crate::game::Game;

/// Rows of `unit` in view `view_id` (empty without works in the unit).
pub fn extra_rows(game: &Game, view_id: &str, unit: usize) -> Vec<(String, String)> {
    if view_id != "groundwater" {
        return Vec::new();
    }
    let Some(layer) = game.basin().managed_recharge.as_ref() else {
        return Vec::new();
    };
    let (Some(site), Some(done)) = (layer.sites.get(unit), layer.recharged_m3.get(unit)) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    if site.basin_m3d > 0.0 {
        let f = layer.basin_factor(unit);
        rows.push((
            "Infiltration basins".into(),
            format!(
                "{:.0} m3/day when clean; {}; {:.0} thousand m3 of river surplus recharged so far",
                site.basin_m3d,
                if f <= 0.0 {
                    "drying and cleaning now".to_string()
                } else {
                    format!("clogging leaves {:.0} %", 100.0 * f)
                },
                done.basin / 1e3
            ),
        ));
    }
    if site.injection_m3d > 0.0 {
        rows.push((
            "Injection wells".into(),
            format!(
                "{:.0} m3/day of treated wastewater when redeveloped, {:.0} % now; {:.0} thousand m3 injected so far",
                site.injection_m3d,
                100.0 * layer.injection_factor(unit),
                done.injection / 1e3
            ),
        ));
    }
    if site.bank_m3d > 0.0 {
        rows.push((
            "Bank filtration".into(),
            format!(
                "wells for {:.0} m3/day; {:.0} % of their water comes through the riverbed now; {:.0} thousand m3 of river water so far",
                site.bank_m3d,
                100.0 * layer.bank_share(unit),
                done.bank / 1e3
            ),
        ));
    }
    rows
}

/// Water the works of a unit put into the aquifer per season played: (decimal year, thousand
/// m3 of the basins, of the injection wells and of bank filtrate).
pub fn history(game: &Game, unit: usize) -> Vec<(f64, [f64; 3])> {
    game.facts
        .recharge_history
        .iter()
        .filter_map(|(t, v)| {
            v.get(unit)
                .map(|x| (*t, [x[0] / 1e3, x[1] / 1e3, x[2] / 1e3]))
        })
        .collect()
}
