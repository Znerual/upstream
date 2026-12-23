//! The Hydropower map view, its plant symbols and its inspector rows.
//!
//! The view (`hydropower` in `regions/common/views.toml`) shows the hydropower plants of the game
//! (`hydro.rs`, published as `Game::facts::hydro` by the campaign): the units with a plant are
//! washed by the state of the river at the plant in the last season, and every plant stands as
//! an ink symbol sized by its capacity ([`markers`], drawn by `frontend/scripts/power.gd`).
//!
//! Classes of a unit (the plant of the unit in the worst state counts): a run-of-river plant or a
//! storage plant whose river was in good state, a diversion whose residual flow fell below a
//! tenth of the mean flow on at least a fifth of the days, a storage plant whose peak-to-base
//! ratio below it was above the poor threshold on at least a fifth of the days, a plant not yet
//! in operation (being built or before its commissioning year). The plant table is data of the
//! region (operator facts and open plant databases), so the level is always 1.

use crate::{
    game::{Game, PlantFact},
    package::NO_UNIT,
    views::{
        DisplayGrid, Frame,
        appearance::{Kind, texel},
        frame::Legend,
        table::{Resolution, Source, View},
    },
};

/// Id of the view built here.
pub const VIEW_ID: &str = "hydropower";

/// Share of the days in poor state above which a plant's river counts as stressed.
pub const STRESS_SHARE: f64 = 0.2;

const CLASSES: [(&str, [f32; 3]); 7] = [
    // Water-family blues for working plants, load-family ochre and brown for stressed rivers
    // (the alert red stays reserved), a pale wash for plants not yet running.
    ("Run-of-river plant", [0.424, 0.620, 0.761]),
    ("Storage or pumped-storage plant", [0.090, 0.247, 0.412]),
    (
        "Residual flow below a tenth of the mean flow",
        [0.851, 0.596, 0.235],
    ),
    ("Peaking above the poor threshold", [0.486, 0.184, 0.063]),
    ("Not yet in operation", [0.890, 0.925, 0.933]),
    // The player's parks (hourly electricity balance): a grey green and a pale straw.
    ("Wind park", [0.478, 0.604, 0.545]),
    ("Solar park", [0.910, 0.847, 0.604]),
];
const RUN: usize = 0;
const STORE: usize = 1;
const DRY: usize = 2;
const PEAK: usize = 3;
const NOT_YET: usize = 4;
const WIND: usize = 5;
const SUN: usize = 6;

/// Whether `id` is the view built here.
pub fn builds(id: &str) -> bool {
    id == VIEW_ID
}

/// Whether the game has hydropower: plants or tables (a package without plants still shows the
/// view, where the player can build).
pub fn available(game: &Game) -> bool {
    !game.facts.hydro.is_empty() || game.facts.hydro_tables
}

/// Class of a plant (module documentation).
pub fn class_of(p: &PlantFact) -> usize {
    if !p.operating {
        NOT_YET
    } else if p.kind == "wind_park" {
        WIND
    } else if p.kind == "solar_park" {
        SUN
    } else if p.has_season && p.poor_share >= STRESS_SHARE {
        if p.kind == "run_of_river" { DRY } else { PEAK }
    } else if p.kind == "run_of_river" {
        RUN
    } else {
        STORE
    }
}

/// Severity order of the classes for a unit with several plants.
fn severity(class: usize) -> u8 {
    match class {
        PEAK | DRY => 3,
        STORE => 2,
        RUN | WIND | SUN => 1,
        _ => 0,
    }
}

/// Builds the frame of the Hydropower view; `None` for other views or level 0.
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
    let mut unit_class: Vec<Option<usize>> = vec![None; units];
    let (mut cap, mut gwh, mut stressed, mut running) = (0.0, 0.0, 0, 0);
    let mut parks = 0.0;
    for p in &game.facts.hydro {
        if p.unit >= units {
            continue;
        }
        let c = class_of(p);
        if unit_class[p.unit].is_none_or(|old| severity(c) > severity(old)) {
            unit_class[p.unit] = Some(c);
        }
        let v = &mut frame.unit_value[p.unit];
        *v = if v.is_nan() { 0.0 } else { *v } + if p.operating { p.capacity_mw } else { 0.0 };
        frame.unit_kind[p.unit] = Kind::Static;
        if p.operating && matches!(c, WIND | SUN) {
            parks += p.capacity_mw;
        } else if p.operating {
            running += 1;
            cap += p.capacity_mw;
            gwh += p.season_gwh;
            if matches!(c, DRY | PEAK) {
                stressed += 1;
            }
        }
    }
    let mut present = [false; CLASSES.len()];
    for (c, &u) in frame.cells.iter_mut().zip(&grid.unit) {
        *c = if u == NO_UNIT {
            [0.0; 4]
        } else {
            match unit_class.get(usize::from(u)).copied().flatten() {
                Some(k) => {
                    present[k] = true;
                    [k as f32, 0.0, Kind::Static.code(), 1.0]
                }
                None => texel(0.0, 0.0, Kind::NotApplicable),
            }
        };
    }
    frame.legend.classes = CLASSES
        .iter()
        .enumerate()
        .filter(|(k, _)| present[*k])
        .map(|(_, (n, c))| ((*n).to_string(), *c))
        .collect();
    frame.statement = if game.facts.hydro.is_empty() {
        "No hydropower plant stands in this map. Build one with the Hydropower tool: a weir and a powerhouse on a river with enough flow.".into()
    } else {
        format!(
            "{running} plants with {cap:.0} MW run here and gave {gwh:.0} GWh last season; {stressed} of them left their river in poor state on at least a fifth of the days (residual flow below a tenth of the mean flow, or peaking above the poor threshold). Symbols are sized by capacity."
        )
    };
    if parks > 0.0 {
        frame
            .statement
            .push_str(&format!(" Your wind and solar parks have {parks:.0} MW."));
    }
    frame.counts = [0, units, 0];
    Some(frame)
}

/// Plant symbols: unit, capacity, class and name of every plant (positions are added by the
/// caller from the display grid).
pub fn markers(game: &Game) -> Vec<(usize, f64, usize, String)> {
    game.facts
        .hydro
        .iter()
        .map(|p| (p.unit, p.capacity_mw, class_of(p), p.name.clone()))
        .collect()
}

fn kind_name(kind: &str) -> &'static str {
    match kind {
        "storage" => "storage plant",
        "pumped_storage" => "pumped-storage plant",
        _ => "run-of-river plant",
    }
}

/// Inspector rows of a unit in the Hydropower view (label, text).
pub fn extra_rows(game: &Game, view_id: &str, unit: usize) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if !builds(view_id) {
        return rows;
    }
    let plants: Vec<&PlantFact> = game.facts.hydro.iter().filter(|p| p.unit == unit).collect();
    if plants.is_empty() {
        rows.push(("Hydropower".into(), "no plant on this unit".into()));
        return rows;
    }
    for p in plants {
        if matches!(p.kind.as_str(), "wind_park" | "solar_park") {
            rows.push((
                "Park".into(),
                format!("{}, {:.0} MW, built by you", p.name, p.capacity_mw),
            ));
            rows.push(if p.operating {
                (
                    "Output".into(),
                    format!("about {:.0} GWh in an average year", p.year_gwh),
                )
            } else {
                ("Status".into(), "being built".into())
            });
            continue;
        }
        let river = if p.river.is_empty() {
            String::new()
        } else {
            format!(" on the {}", p.river)
        };
        rows.push((
            "Plant".into(),
            format!(
                "{}{river}: {}, {:.0} MW, head {:.0} m, design flow {:.0} m3/s{}",
                p.name,
                kind_name(&p.kind),
                p.capacity_mw,
                p.head_m,
                p.design_flow_m3s,
                if p.player { ", built by you" } else { "" }
            ),
        ));
        if !p.operating {
            rows.push((
                "Status".into(),
                p.year.map_or_else(
                    || "being built".to_string(),
                    |y| format!("in operation from {y}"),
                ),
            ));
            continue;
        }
        if !p.has_season {
            rows.push(("Output".into(), "counted once a season has passed".into()));
            continue;
        }
        rows.push((
            "Output".into(),
            format!(
                "{:.0} GWh last season, {:.0} % of its capacity",
                p.season_gwh,
                100.0 * p.season_gwh * 1000.0 / (p.capacity_mw * 24.0 * 91.0).max(1e-9)
            ),
        ));
        if p.kind == "run_of_river" && p.diversion {
            rows.push((
                "Residual flow".into(),
                format!(
                    "{:.1} m3/s left in the river below the weir on average (mean flow {:.1} m3/s); below a tenth of the mean flow on {:.0} % of the days",
                    p.residual_m3s,
                    p.mean_flow_m3s,
                    100.0 * p.poor_share
                ),
            ));
        } else if p.kind != "run_of_river" {
            rows.push((
                "Peaking".into(),
                format!(
                    "peak to base flow 1:{:.1} below the plant on average; above the poor threshold on {:.0} % of the days (a daily index built from the turbine volume, not an hourly record)",
                    p.peak_ratio,
                    100.0 * p.poor_share
                ),
            ));
        } else {
            rows.push((
                "River".into(),
                "a barrage in the river: no residual-flow reach".into(),
            ));
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(kind: &str, operating: bool, poor: f64) -> PlantFact {
        PlantFact {
            name: "Test".into(),
            kind: kind.into(),
            operating,
            has_season: true,
            capacity_mw: 50.0,
            poor_share: poor,
            diversion: true,
            ..PlantFact::default()
        }
    }

    #[test]
    fn classes_follow_the_state_of_the_river() {
        assert_eq!(class_of(&fact("run_of_river", true, 0.0)), RUN);
        assert_eq!(class_of(&fact("run_of_river", true, 0.5)), DRY);
        assert_eq!(class_of(&fact("storage", true, 0.1)), STORE);
        assert_eq!(class_of(&fact("pumped_storage", true, 0.9)), PEAK);
        assert_eq!(class_of(&fact("storage", false, 0.9)), NOT_YET);
        assert_eq!(class_of(&fact("wind_park", true, 0.0)), WIND);
        assert_eq!(class_of(&fact("solar_park", true, 0.0)), SUN);
        assert_eq!(class_of(&fact("solar_park", false, 0.0)), NOT_YET);
        assert!(severity(PEAK) > severity(STORE) && severity(STORE) > severity(RUN));
    }
}
