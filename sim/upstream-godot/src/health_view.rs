//! Map view "Health": cholera per unit under the fog of knowledge, the epidemic markers and the
//! inspector rows of public health (`docs/modules/views.md`, `docs/modules/quality.md`, Severe
//! epidemics).
//!
//! What the player sees follows the rules of the epidemic declaration
//! (`upstream_game::epidemic::track`):
//!
//! - level 1, death registry (always): cholera deaths per 100,000 per unit, one season late
//!   (the deaths of the season before the last one); cases are not known;
//! - level 2, health surveillance (knowledge node `health_surveillance`): cholera cases per
//!   100,000 per unit of the last season, with the deaths of that season.
//!
//! A unit gets an epidemic marker when the figure the player sees reaches the declaration
//! threshold of the rules (`regions/common/rules.toml [cholera]`: `epidemic_cases_per_100k`
//! with surveillance, `notice_deaths_per_100k` without). The values come from the season
//! reports of the drinking-water chain (`Landscape::last_nodes` and `prev_nodes`, one demand
//! node per unit) and the people of the nodes.

use upstream_sim::quality::supply::NodeSeason;

use crate::{
    game::Game,
    package::NO_UNIT,
    views::{
        DisplayGrid, Frame,
        appearance::{Kind, normalise, parse_hex, texel},
        frame::Legend,
        table::{Resolution, Scale, Source, View},
    },
};

const RULES: &str = include_str!("../../../regions/common/rules.toml");

/// Id of the view built here.
pub const VIEW: &str = "health";

/// Declaration thresholds of the rules: cases per 100,000 (with surveillance) and deaths per
/// 100,000 (without).
fn thresholds() -> (f64, f64) {
    let v: toml::Value = toml::from_str(RULES).unwrap_or(toml::Value::Integer(0));
    let num = |k: &str, d: f64| {
        v.get("cholera")
            .and_then(|c| c.get(k))
            .and_then(toml::Value::as_float)
            .unwrap_or(d)
    };
    (
        num("epidemic_cases_per_100k", 5.0),
        num("notice_deaths_per_100k", 0.3),
    )
}

/// People per unit (demand node) of the drinking-water chain.
fn people(game: &Game) -> Vec<f64> {
    game.basin()
        .quality
        .as_ref()
        .and_then(|q| q.supply.as_ref())
        .map_or(Vec::new(), |s| {
            s.people.iter().map(|p| p.public + p.private).collect()
        })
}

/// What the player knows of a unit: (cases per 100,000 if known, deaths per 100,000 if known).
pub fn known(game: &Game, level: u8, unit: usize) -> (Option<f64>, Option<f64>) {
    let Some(ls) = game.landscape.as_ref() else {
        return (None, None);
    };
    let n = people(game).get(unit).copied().unwrap_or(0.0);
    if n <= 0.0 {
        return (None, None);
    }
    let rate = |nodes: &[NodeSeason], deaths: bool| {
        nodes.get(unit).filter(|s| s.days > 0).map(|s| {
            let x = if deaths {
                s.cholera_deaths
            } else {
                s.cholera_cases
            };
            x / n * 1.0e5
        })
    };
    if level >= 2 {
        (rate(&ls.last_nodes, false), rate(&ls.last_nodes, true))
    } else {
        (None, rate(&ls.prev_nodes, true))
    }
}

/// Units with an epidemic marker at `level`.
pub fn markers(game: &Game, level: u8) -> Vec<usize> {
    let (cases_at, deaths_at) = thresholds();
    (0..game.package().units())
        .filter(|&u| match known(game, level, u) {
            (Some(c), _) if level >= 2 => c >= cases_at,
            (_, Some(d)) if level < 2 => d >= deaths_at,
            _ => false,
        })
        .collect()
}

/// Builds the frame of the health view; `None` for other views.
pub fn build(view: &View, level: u8, game: &Game, grid: &DisplayGrid) -> Option<Frame> {
    if view.id != VIEW || level == 0 {
        return None;
    }
    let units = game.package().units();
    let surveillance = level >= 2;
    let (lo, hi) = if surveillance {
        (1.0, 10_000.0)
    } else {
        (0.1, 1_000.0)
    };
    let ramp: Vec<[f32; 3]> = view.ramp.iter().filter_map(|c| parse_hex(c)).collect();
    let mut frame = Frame {
        view: view.id.clone(),
        level,
        source: Source::Static,
        resolution: Resolution::Unit,
        unit_value: vec![f64::NAN; units],
        unit_sigma: vec![f64::NAN; units],
        unit_kind: vec![Kind::Unknown; units],
        unit_station: vec![None; units],
        cells: vec![[0.0; 4]; grid.width * grid.height],
        palette: Vec::new(),
        legend: Legend {
            title: if surveillance {
                "Cholera cases per 100,000 (last season, surveillance)".into()
            } else {
                "Cholera deaths per 100,000 (registry, one season late)".into()
            },
            low: format!("{lo}"),
            high: format!("{hi:.0}"),
            ramp: if ramp.len() == 3 { ramp } else { Vec::new() },
            ..Legend::default()
        },
        statement: String::new(),
        counts: [0; 3],
    };
    let mut known_units = 0;
    for u in 0..units {
        let (cases, deaths) = known(game, level, u);
        let v = if surveillance { cases } else { deaths };
        if let Some(v) = v {
            frame.unit_value[u] = v;
            frame.unit_sigma[u] = 0.0;
            frame.unit_kind[u] = Kind::Measured;
            known_units += 1;
        }
    }
    for (c, &u) in frame.cells.iter_mut().zip(&grid.unit) {
        *c = if u == NO_UNIT {
            [0.0; 4]
        } else {
            let u = usize::from(u);
            match frame.unit_kind[u] {
                // Below the legend range (no cholera): plain terrain, so that the units with
                // cases stand out.
                Kind::Measured if frame.unit_value[u] < lo => texel(0.0, 0.0, Kind::NotApplicable),
                Kind::Measured => texel(
                    normalise(frame.unit_value[u], lo, hi, Scale::Log),
                    0.0,
                    Kind::Measured,
                ),
                _ => texel(0.0, 1.0, Kind::Unknown),
            }
        };
    }
    let marked = markers(game, level).len();
    frame.counts = [known_units, 0, units - known_units];
    frame.statement = if known_units == 0 {
        if surveillance {
            "No season has been reported yet.".into()
        } else {
            "The death registry reports one season late; nothing is reported yet.".into()
        }
    } else if marked == 0 {
        if surveillance {
            "No cholera above the declaration threshold in any unit last season.".into()
        } else {
            "The registry reports no cholera deaths above the notice threshold; cases are not known without health surveillance.".into()
        }
    } else if surveillance {
        format!("Cholera above the declaration threshold in {marked} units last season (marked).")
    } else {
        format!(
            "Cholera deaths reported in {marked} units for the season before last (marked); cases are not known without health surveillance."
        )
    };
    Some(frame)
}

/// Inspector rows of public health for a unit: in the health view the cholera figures the
/// player knows; in every other view a one-line summary.
pub fn extra_rows(game: &Game, view_id: &str, level: u8, unit: usize) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    let Some(ls) = game.landscape.as_ref() else {
        return rows;
    };
    if ls.last_nodes.is_empty() {
        return rows;
    }
    let n = people(game).get(unit).copied().unwrap_or(0.0);
    if n <= 0.0 {
        return rows;
    }
    // In other views: the level the knowledge allows (surveillance owned or not).
    let level = if view_id == VIEW {
        level
    } else if game.knowledge.owns("health_surveillance") {
        2
    } else {
        1
    };
    let (cases, deaths) = known(game, level, unit);
    let fmt =
        |v: Option<f64>| v.map_or("not reported yet".into(), |v| format!("{v:.1} per 100,000"));
    if view_id != VIEW {
        let text = match (level >= 2, cases, deaths) {
            (true, Some(c), Some(d)) => {
                format!("cholera {c:.1} cases, {d:.1} deaths per 100,000 last season")
            }
            (false, _, Some(d)) => {
                format!("cholera deaths {d:.1} per 100,000 (season before last)")
            }
            _ => "nothing reported yet".into(),
        };
        rows.push(("Health".into(), text));
        return rows;
    }
    if level >= 2 {
        rows.push(("Cholera cases, last season".into(), fmt(cases)));
        rows.push(("Cholera deaths, last season".into(), fmt(deaths)));
    } else {
        rows.push(("Cholera deaths, season before last".into(), fmt(deaths)));
        rows.push((
            "Cholera cases".into(),
            "not known without health surveillance".into(),
        ));
    }
    if let Some(s) = ls.last_nodes.get(unit).filter(|s| s.days > 0) {
        let other = (s.deaths - s.cholera_deaths).max(0.0) / n * 1.0e5;
        rows.push((
            "Other diarrhoeal deaths".into(),
            format!("{other:.2} per 100,000 last season (death registry)"),
        ));
    }
    let (cases_at, deaths_at) = thresholds();
    let marked = if level >= 2 {
        cases.is_some_and(|c| c >= cases_at)
    } else {
        deaths.is_some_and(|d| d >= deaths_at)
    };
    if marked {
        rows.push((
            "Epidemic".into(),
            "above the declaration threshold: treat or chlorinate the supply, order boil-water notices".into(),
        ));
    }
    rows.push(("Residents".into(), format!("{n:.0}")));
    rows
}
