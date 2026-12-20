//! The Floodplains map view and its inspector rows.
//!
//! The view (`floodplains` in `regions/common/views.toml`) shows the floodplain beside the
//! rivers of every unit (`docs/modules/floodplains.md`):
//!
//! - level 1 (always: the player's own works and the river survey of the game): the floodplain
//!   the player reconnected, the retention polders, and the restorable floodplain that is still
//!   diked (the strip of `Campaign::floodplain_potential_ha` less the works);
//! - level 2 (satellite flood mapping or an operational hydrological model): how often the
//!   reconnected floodplain floods, as flooded days a year since it was reconnected
//!   (`upstream_sim::floodplain::Floodplain::flooded_days_per_year`), and the habitat indicator.
//!
//! **Habitat indicator** (a game indicator, not a habitat model): reconnected hectares times
//! flooded days a year, in hectare-days of flooding a year. It grows with the area that floods
//! and with how often it floods, which are the two things the simulation computes; it says
//! nothing about species, vegetation, the duration or timing of single floods, or water quality.
//! Polders are left out: they flood only in large floods (about once a decade) and are farmed in
//! between.
//!
//! There is no floodplain map in the package: inside a unit the floodplain cells are drawn on the
//! lowest display cells (the valley floor next to the river), as in the Wetlands view; the areas
//! are those of the model.

use crate::{
    game::Game,
    package::NO_UNIT,
    views::{
        DisplayGrid, Frame,
        appearance::{Kind, texel},
        frame::Legend,
        table::{Resolution, Source, View},
    },
};

/// Id of the view built here.
pub const VIEW_ID: &str = "floodplains";

/// Flooded days a year that separate the frequency classes of level 2 (display classes).
pub const RARE_DAYS: f64 = 5.0;
pub const OFTEN_DAYS: f64 = 30.0;

/// Classes of the map, in palette order: name and colour.
const CLASSES: [(&str, [f32; 3]); 7] = [
    // Saturated cyan and teal, so that the floodplain stands out from the green and brown
    // terrain and from the light blue river lines.
    ("Reconnected floodplain", [0.05, 0.72, 0.78]),
    (
        "Retention polder (floods only in large floods)",
        [0.62, 0.42, 0.80],
    ),
    ("Restorable floodplain (still diked)", [0.98, 0.70, 0.25]),
    ("Reconnected, flooding not counted yet", [0.62, 0.78, 0.80]),
    (
        "Reconnected, flooded under 5 days a year",
        [0.55, 0.92, 0.90],
    ),
    (
        "Reconnected, flooded 5 to 30 days a year",
        [0.05, 0.72, 0.78],
    ),
    (
        "Reconnected, flooded over 30 days a year",
        [0.02, 0.38, 0.62],
    ),
];
const RECONNECTED: usize = 0;
const POLDER: usize = 1;
const RESTORABLE: usize = 2;
const NOT_COUNTED: usize = 3;
const RARE: usize = 4;
const SOME: usize = 5;
const OFTEN: usize = 6;

/// Whether `id` is the view built here.
pub fn builds(id: &str) -> bool {
    id == VIEW_ID
}

/// Floodplain of one unit (areas in ha).
#[derive(Clone, Debug, PartialEq)]
pub struct UnitFloodplain {
    pub area_km2: f64,
    pub reconnected_ha: f64,
    pub polder_ha: f64,
    /// Restorable floodplain of the unit in all (the strip along its river; 0 abroad, where the
    /// player cannot reconnect it).
    pub potential_ha: f64,
    /// Whether the player governs the unit (false abroad).
    pub governed: bool,
    /// Days with water on the reconnected floodplain and days since it was reconnected.
    pub flooded_days: u32,
    pub days: u32,
    /// Mean flooded days a year since it was reconnected; `None` before a season has passed.
    pub flooded_per_year: Option<f64>,
}

impl UnitFloodplain {
    /// Restorable floodplain that is still diked (neither reconnected nor a polder), ha.
    pub fn restorable_ha(&self) -> f64 {
        (self.potential_ha - self.reconnected_ha - self.polder_ha).max(0.0)
    }

    /// Habitat indicator: reconnected hectares times flooded days a year (ha-days a year);
    /// `None` while the flooding is not yet counted.
    pub fn habitat_ha_days(&self) -> Option<f64> {
        if self.reconnected_ha <= 0.0 {
            return Some(0.0);
        }
        self.flooded_per_year.map(|d| d * self.reconnected_ha)
    }
}

/// Floodplain of `unit`; `None` without player actions (no restorable floodplain known) and
/// without any floodplain store in the basin.
pub fn unit_floodplain(game: &Game, unit: usize) -> Option<UnitFloodplain> {
    let river = &game.basin().river;
    let plain = river.floodplain(unit);
    let polder = river.polder(unit);
    let governed = game.facts.governed.get(unit).copied().unwrap_or(true);
    let potential = game
        .facts
        .floodplain_potential_ha
        .get(unit)
        .map(|h| if governed { *h } else { 0.0 });
    if potential.is_none() && plain.is_none() && polder.is_none() {
        return None;
    }
    let ha = |f: Option<&upstream_sim::floodplain::Floodplain>| {
        f.map_or(0.0, |f| f.params.area_m2 / 1e4)
    };
    Some(UnitFloodplain {
        area_km2: game.package().reaches.get(unit)?.area_km2,
        reconnected_ha: ha(plain),
        polder_ha: ha(polder),
        potential_ha: potential.unwrap_or(0.0),
        governed,
        flooded_days: plain.map_or(0, |f| f.flooded_days),
        days: plain.map_or(0, |f| f.days),
        flooded_per_year: plain.and_then(|f| f.flooded_days_per_year()),
    })
}

/// Whether the package has a floodplain layer: player actions (the restorable floodplain is
/// known) or a floodplain store in the basin.
pub fn available(game: &Game) -> bool {
    game.facts.floodplain_potential_ha.iter().any(|h| *h > 0.0)
        || (0..game.package().units()).any(|u| {
            game.basin().river.floodplain(u).is_some() || game.basin().river.polder(u).is_some()
        })
}

/// Frequency class of a reconnected floodplain.
fn frequency_class(per_year: Option<f64>) -> usize {
    match per_year {
        None => NOT_COUNTED,
        Some(d) if d < RARE_DAYS => RARE,
        Some(d) if d <= OFTEN_DAYS => SOME,
        Some(_) => OFTEN,
    }
}

/// Number of display cells for `ha` in a unit of `unit_ha` with `n` cells (the cell size follows
/// the grid of the package); any area above zero gets at least one cell so that small
/// floodplains stay visible.
fn cells_for(ha: f64, unit_ha: f64, n: usize) -> usize {
    if ha <= 0.0 || n == 0 || unit_ha <= 0.0 {
        0
    } else {
        ((ha / unit_ha * n as f64).round() as usize).clamp(1, n)
    }
}

/// Builds the frame of the Floodplains view; `None` for other views or level 0.
pub fn build(view: &View, level: u8, game: &Game, grid: &DisplayGrid) -> Option<Frame> {
    if !builds(&view.id) || level == 0 {
        return None;
    }
    let units = game.package().units();
    let mut frame = Frame {
        view: view.id.clone(),
        level,
        source: Source::Static,
        resolution: Resolution::Display,
        unit_value: vec![f64::NAN; units],
        unit_sigma: vec![f64::NAN; units],
        unit_kind: vec![Kind::NotApplicable; units],
        unit_station: vec![None; units],
        cells: vec![[0.0; 4]; grid.width * grid.height],
        palette: vec![[0.5; 3]; 256],
        legend: Legend {
            title: view.name.clone(),
            ..Legend::default()
        },
        statement: String::new(),
        counts: [0; 3],
    };
    for (k, (_, c)) in CLASSES.iter().enumerate() {
        frame.palette[k] = *c;
    }
    for (c, &u) in frame.cells.iter_mut().zip(&grid.unit) {
        *c = if u == NO_UNIT {
            [0.0; 4]
        } else {
            texel(0.0, 0.0, Kind::NotApplicable)
        };
    }
    let mut cells_of: Vec<Vec<usize>> = vec![Vec::new(); units];
    for (i, &u) in grid.unit.iter().enumerate() {
        if u != NO_UNIT && usize::from(u) < units {
            cells_of[usize::from(u)].push(i);
        }
    }
    let mut present = [false; CLASSES.len()];
    let (mut reconnected, mut polder, mut restorable, mut habitat) = (0.0, 0.0, 0.0, 0.0);
    let mut counted = 0usize;
    let mut any = false;
    for (u, cells) in cells_of.iter_mut().enumerate() {
        let Some(f) = unit_floodplain(game, u) else {
            continue;
        };
        any = true;
        reconnected += f.reconnected_ha;
        polder += f.polder_ha;
        restorable += f.restorable_ha();
        let h = f.habitat_ha_days();
        if f.reconnected_ha > 0.0 && h.is_some() {
            counted += 1;
        }
        habitat += h.unwrap_or(0.0);
        frame.unit_value[u] = if level >= 2 {
            h.unwrap_or(f64::NAN)
        } else {
            f.reconnected_ha
        };
        frame.unit_kind[u] = Kind::Static;
        if cells.is_empty() {
            continue;
        }
        // Lowest cells first: the floodplain lies on the valley floor beside the river.
        cells.sort_by(|&a, &b| grid.elevation_m[a].total_cmp(&grid.elevation_m[b]));
        let n = cells.len();
        let plain_class = if level >= 2 {
            frequency_class(f.flooded_per_year)
        } else {
            RECONNECTED
        };
        let mut k = 0;
        for (ha, class) in [
            (f.reconnected_ha, plain_class),
            (f.polder_ha, POLDER),
            (f.restorable_ha(), RESTORABLE),
        ] {
            let count = cells_for(ha, f.area_km2 * 100.0, n).min(n.saturating_sub(k));
            for &i in cells.iter().skip(k).take(count) {
                frame.cells[i] = [class as f32, 0.0, Kind::Static.code(), 1.0];
                present[class] = true;
            }
            k += count;
        }
    }
    frame.legend.classes = CLASSES
        .iter()
        .enumerate()
        .filter(|(k, _)| present[*k])
        .map(|(_, (n, c))| ((*n).to_string(), *c))
        .collect();
    frame.statement = if !any {
        "This package has no floodplain data: the restorable floodplain needs the flood statistics of the player actions.".into()
    } else {
        let mut text = format!(
            "Reconnected floodplain {reconnected:.0} ha, retention polders {polder:.0} ha; {restorable:.0} ha along the rivers are still diked and could be reconnected (a strip by river size, not a floodplain map)."
        );
        // The ecological effect of the floodplain is its element in the ecological status
        // (Ecology view, `ecology_views.rs`); the habitat indicator of before is gone.
        if level >= 2 && game.facts.ecology.is_empty() && reconnected > 0.0 {
            text.push_str(&format!(
                " Habitat indicator {habitat:.0} ha-days a year (reconnected hectares times flooded days a year{}); a game indicator, not a habitat model.",
                if counted == 0 {
                    "; flooding is counted once a season has passed"
                } else {
                    ""
                }
            ));
        }
        if !game.facts.ecology.is_empty() {
            text.push_str(" What reconnection does for the river shows in the floodplain element of the Ecology view.");
        }
        text.push_str(
            " Inside a unit the floodplain is drawn on the valley floor for illustration.",
        );
        text
    };
    frame.counts = [0, units, 0];
    Some(frame)
}

/// Inspector row of the building ban in flood zones (`actions/zoning.rs`): the people in the
/// banned zone now and without the ban, and the people that moved; empty without a ban.
pub fn flood_ban_rows(game: &Game, unit: usize) -> Vec<(String, String)> {
    let z = &game.facts.zoning;
    let (Some(now), Some(record)) = (z.zone_now.get(unit), z.zone_record.get(unit)) else {
        return Vec::new();
    };
    if !game.facts.governed.get(unit).copied().unwrap_or(true) {
        return vec![(
            "Building ban".into(),
            "not under your laws (unit abroad)".into(),
        )];
    }
    let mut text = if z.ban_years > 0.0 {
        format!(
            "in force for the {:.0}-year flood zone, kept by {:.0} % of the builders",
            z.ban_years,
            100.0 * z.ban_compliance
        )
    } else {
        "repealed; the buildings it kept out stay out".to_string()
    };
    text.push_str(&format!(
        "; {:.0} people live in the zone, {:.0} without the ban",
        now, record
    ));
    let (left, received) = (
        z.left.get(unit).copied().unwrap_or(0.0),
        z.received.get(unit).copied().unwrap_or(0.0),
    );
    if left >= 0.5 {
        text.push_str(&format!(
            "; {left:.0} people built in the neighbouring units for lack of room"
        ));
    }
    if received >= 0.5 {
        text.push_str(&format!(
            "; {received:.0} people came from neighbouring units without room"
        ));
    }
    vec![("Building ban".into(), text)]
}

/// Inspector rows of a unit in the Floodplains view (label, text).
pub fn extra_rows(game: &Game, view_id: &str, level: u8, unit: usize) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if !builds(view_id) {
        return rows;
    }
    rows.extend(flood_ban_rows(game, unit));
    let f = game.facts.zoning.retention_cost_factor;
    if f > 0.0 && f < 1.0 && game.facts.governed.get(unit).copied().unwrap_or(true) {
        rows.push((
            "Retention areas".into(),
            format!(
                "kept free of building by the land-take law: reconnecting floodplain and building polders cost {:.0} % less",
                100.0 * (1.0 - f)
            ),
        ));
    }
    let Some(f) = unit_floodplain(game, unit) else {
        return rows;
    };
    let share = |ha: f64| 100.0 * ha / (f.area_km2 * 100.0).max(1e-9);
    rows.push((
        "Reconnected".into(),
        if f.reconnected_ha > 0.0 {
            format!(
                "{:.0} ha of floodplain, {:.2} % of the unit",
                f.reconnected_ha,
                share(f.reconnected_ha)
            )
        } else {
            "none: the river is diked here".into()
        },
    ));
    if f.polder_ha > 0.0 {
        rows.push((
            "Polder".into(),
            format!(
                "{:.0} ha; floods only in large floods and is farmed in between, so it does not count as habitat",
                f.polder_ha
            ),
        ));
    }
    rows.push((
        "Restorable".into(),
        if f.governed {
            format!(
                "{:.0} ha still diked, of {:.0} ha along the river (a strip by river size, not a floodplain map)",
                f.restorable_ha(),
                f.potential_ha
            )
        } else {
            "abroad: the neighbour's river, which you cannot reconnect".into()
        },
    ));
    if level >= 2 && f.reconnected_ha > 0.0 {
        rows.push((
            "Flooded".into(),
            match f.flooded_per_year {
                Some(d) => format!(
                    "{d:.0} days a year on average ({} of {} days since it was reconnected)",
                    f.flooded_days, f.days
                ),
                None => format!(
                    "not counted yet: {} days since it was reconnected, a season is needed",
                    f.days
                ),
            },
        ));
        // The floodplain element of the ecological status replaces the habitat indicator.
        if let Some(e) = game
            .facts
            .ecology
            .get(unit)
            .and_then(|e| e.elements.iter().find(|x| x.0 == "floodplain"))
        {
            let name =
                ["high", "good", "moderate", "poor", "bad"][usize::from(e.2.clamp(1, 5) - 1)];
            rows.push((
                "Ecological status".into(),
                format!("floodplain element {name} (index {:.2}; Ecology view)", e.1),
            ));
        } else if game.facts.ecology.is_empty() {
            rows.push((
                "Habitat indicator".into(),
                match f.habitat_ha_days() {
                    Some(h) => format!(
                        "{h:.0} ha-days a year (reconnected ha times flooded days a year; a game indicator, not a habitat model)"
                    ),
                    None => "not counted yet (a game indicator, not a habitat model)".into(),
                },
            ));
        }
    } else if f.reconnected_ha > 0.0 {
        rows.push((
            "Flooded".into(),
            "how often it floods needs satellite flood mapping or a hydrological model".into(),
        ));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(reconnected: f64, per_year: Option<f64>) -> UnitFloodplain {
        UnitFloodplain {
            area_km2: 50.0,
            reconnected_ha: reconnected,
            polder_ha: 20.0,
            potential_ha: 150.0,
            governed: true,
            flooded_days: 30,
            days: 365,
            flooded_per_year: per_year,
        }
    }

    #[test]
    fn habitat_indicator_is_area_times_flooded_days() {
        let f = unit(40.0, Some(12.0));
        assert_eq!(f.habitat_ha_days(), Some(480.0));
        assert_eq!(f.restorable_ha(), 90.0);
        assert_eq!(unit(40.0, None).habitat_ha_days(), None);
        assert_eq!(unit(0.0, None).habitat_ha_days(), Some(0.0));
        // Works beyond the strip leave nothing restorable, never a negative area.
        let mut big = unit(140.0, Some(1.0));
        big.potential_ha = 100.0;
        assert_eq!(big.restorable_ha(), 0.0);
    }

    #[test]
    fn frequency_classes_split_at_5_and_30_days() {
        assert_eq!(frequency_class(None), NOT_COUNTED);
        assert_eq!(frequency_class(Some(0.0)), RARE);
        assert_eq!(frequency_class(Some(4.9)), RARE);
        assert_eq!(frequency_class(Some(5.0)), SOME);
        assert_eq!(frequency_class(Some(30.0)), SOME);
        assert_eq!(frequency_class(Some(30.1)), OFTEN);
    }

    #[test]
    fn small_areas_get_one_cell_and_large_ones_their_share() {
        // A unit of 100 ha in 10 cells: 10 ha a cell.
        assert_eq!(cells_for(0.0, 100.0, 10), 0);
        assert_eq!(cells_for(0.5, 100.0, 10), 1);
        assert_eq!(cells_for(25.0, 100.0, 10), 3);
        assert_eq!(cells_for(1000.0, 100.0, 10), 10);
        assert_eq!(cells_for(5.0, 100.0, 0), 0);
    }
}
