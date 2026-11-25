//! Inspector rows of the land levers (`docs/modules/land-levers.md`): buffer strips in the
//! nitrate, water-quality, sediment and river-temperature views, field drains in the nitrate
//! view, peat soils in the wetlands view, and the history of the peat emissions for its chart.

use crate::game::Game;

/// Rows of `unit` in view `view_id` (empty where the levers do not act or without them).
pub fn extra_rows(game: &Game, view_id: &str, unit: usize) -> Vec<(String, String)> {
    let f = &game.facts;
    let Some(l) = f.levers.get(unit) else {
        return Vec::new();
    };
    let strip_ha = f.strip_ha.get(unit).copied().unwrap_or(0.0);
    let mut rows = Vec::new();
    let strips = |what: &str, share: f64| -> (String, String) {
        (
            "Buffer strips".into(),
            if l.buffered > 0.0 {
                format!(
                    "on {:.0} % of the field banks ({:.0} ha): they hold back {:.0} % of the {what} the fields wash off",
                    100.0 * l.buffered,
                    strip_ha * l.buffered,
                    100.0 * share
                )
            } else if strip_ha >= 0.5 {
                format!("none; {strip_ha:.0} ha of strip would line the streams beside fields")
            } else {
                "no streams beside fields".into()
            },
        )
    };
    match view_id {
        "nitrate" | "quality" => {
            rows.push(strips("nitrogen", l.retention[1]));
            if l.drained > 0.0 {
                rows.push((
                    "Field drains".into(),
                    format!(
                        "{:.1} % of the farmland drained; the drains take their share of the rain and the nitrate straight to the river{}",
                        100.0 * l.drained,
                        if f.drainage_ban > 0.0 {
                            format!(
                                " (drainage ban at {:.0} %: old drains fail over decades)",
                                100.0 * f.drainage_ban
                            )
                        } else {
                            String::new()
                        }
                    ),
                ));
            }
            if l.peat_n_kg > 0.5 {
                rows.push((
                    "Peat soils".into(),
                    format!(
                        "release about {:.0} kg of nitrogen as nitrate a year",
                        l.peat_n_kg
                    ),
                ));
            }
        }
        "sediment" => rows.push(strips("soil", l.retention[0])),
        "watertemp" if l.buffered > 0.0 => rows.push((
            "Buffer strips".into(),
            format!(
                "their shade lowers the temperature the water warms towards by {:.1} K",
                l.shade_k
            ),
        )),
        "wetlands" => {
            let p = &l.peat;
            let drained = p.drained_grassland_ha + p.drained_cropland_ha;
            if drained + p.rewetted_ha > 0.5 {
                rows.push((
                    "Peat soils".into(),
                    format!(
                        "{drained:.0} ha drained ({:.0} ha meadow, {:.0} ha field), {:.0} ha rewetted by your orders; restoring wetland here rewets peat",
                        p.drained_grassland_ha, p.drained_cropland_ha, p.rewetted_ha
                    ),
                ));
                rows.push((
                    "Peat emissions".into(),
                    format!(
                        "{:.0} t CO2 equivalent a year and {:.0} kg of nitrogen as nitrate a year (IPCC 2013 Wetlands Supplement factors)",
                        l.peat_t_co2e, l.peat_n_kg
                    ),
                ));
            }
        }
        _ => {}
    }
    rows
}

/// Peat emissions of a unit per season played: (decimal year, t CO2e a year).
pub fn peat_history(game: &Game, unit: usize) -> Vec<(f64, f64)> {
    game.landscape.as_ref().map_or(Vec::new(), |l| {
        l.peat_history
            .iter()
            .filter_map(|(y, v)| v.get(unit).map(|e| (*y, *e)))
            .collect()
    })
}
