//! The Ecology map view and its inspector rows.
//!
//! The view (`ecology` in `regions/common/views.toml`) washes every unit with the ecological
//! status class of its reach (`ecology_game.rs`, published as `Game::facts::ecology`): high to bad
//! after the EU Water Framework Directive, estimated from the pressures the simulation computes
//! (`upstream_sim::ecology`). The inspector names the element that sets the class (one out, all
//! out) and lists the others. The class is a model estimate of the status, not a biological
//! survey, which the statement and the inspector say.

use crate::{
    game::{Game, ReachFact},
    package::NO_UNIT,
    views::{
        DisplayGrid, Frame,
        appearance::{Kind, texel},
        frame::Legend,
        table::{Resolution, Source, View},
    },
};

/// Id of the view built here.
pub const VIEW_ID: &str = "ecology";

/// Colours of the classes high to bad: the water family for high and good, a pale paper tone for
/// moderate, the load family for poor and bad (the alert red stays reserved; the WFD map colours
/// blue, green, yellow, orange and red are replaced by the ink ramps of the design).
const CLASSES: [(&str, [f32; 3]); 5] = [
    ("High", [0.090, 0.247, 0.412]),
    ("Good", [0.424, 0.620, 0.761]),
    ("Moderate", [0.906, 0.871, 0.737]),
    ("Poor", [0.851, 0.596, 0.235]),
    ("Bad", [0.486, 0.184, 0.063]),
];

/// Whether `id` is the view built here.
pub fn builds(id: &str) -> bool {
    id == VIEW_ID
}

/// Whether the game scores the ecology (the campaign has the ecology model).
pub fn available(game: &Game) -> bool {
    !game.facts.ecology.is_empty()
}

fn class_name(n: u8) -> &'static str {
    match n {
        1 => "high",
        2 => "good",
        3 => "moderate",
        4 => "poor",
        _ => "bad",
    }
}

/// Name of an element in the inspector, in the player's words (the technical name of the
/// element stays in the tooltip of the row, views.gd).
fn element_label(name: &str) -> &str {
    match name {
        "continuity" => "fish passage",
        "hydropeaking" => "peaking flows",
        "impoundment" => "impounded river",
        "morphology" => "banks and bed",
        "combined pressures" => "pressures together",
        "catchment pollution" => "land upstream",
        "residual flow" => "water left below weirs",
        "flow regime" => "natural flow rhythm",
        "fine sediment" => "silt",
        "floodplain" => "floodplain",
        "water temperature" => "water temperature",
        "nutrients" => "nutrients",
        _ => name,
    }
}

/// Builds the frame of the Ecology view; `None` for other views or level 0.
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
    let facts = &game.facts.ecology;
    let mut present = [false; 5];
    let mut length = [0.0f64; 5];
    for (u, f) in facts.iter().enumerate().take(units) {
        if let Some(c) = f.class {
            frame.unit_value[u] = f64::from(c);
            frame.unit_kind[u] = Kind::Static;
            if game.facts.governed.get(u).copied().unwrap_or(true) {
                length[usize::from(c - 1)] += game.package().reaches[u].length_km;
            }
        }
    }
    for (c, &u) in frame.cells.iter_mut().zip(&grid.unit) {
        *c = if u == NO_UNIT {
            [0.0; 4]
        } else {
            match facts.get(usize::from(u)).and_then(|f| f.class) {
                Some(n) => {
                    let k = usize::from(n - 1).min(4);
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
    let total: f64 = length.iter().sum();
    frame.statement = if total <= 0.0 {
        "The status of the rivers is scored once a season has passed.".into()
    } else {
        format!(
            "{:.0} % of your river length is in good or better ecological status, {:.0} % moderate, {:.0} % poor or bad. The worst pressure sets the class of a reach: water taken or held back, warm or polluted water, silt, weirs without fish passes, straightened or built rivers, diked banks. A model estimate, not a survey of the fish; the inspector names what limits each reach.",
            100.0 * (length[0] + length[1]) / total,
            100.0 * length[2] / total,
            100.0 * (length[3] + length[4]) / total
        ) + &agreement_text(game.facts.ecology_agreement)
    };
    frame.counts = [0, units, 0];
    Some(frame)
}

/// What the validation says about the map as a whole (empty without the figures).
fn agreement_text(a: Option<upstream_sim::ecology::Agreement>) -> String {
    a.map_or_else(String::new, |a| {
        format!(
            " Checked against the national river plan on rivers the model had not seen: the same class on {:.0} % of the river length, at most one class off on {:.0} %. Where fish, insects and algae were sampled, it named the right class for {:.0} of 100 rivers; chance would give {:.0}. Trust the pattern more than a single river.",
            100.0 * a.same_class,
            100.0 * a.within_one,
            100.0 * a.measured_same_class,
            100.0 * a.measured_by_chance
        )
    })
}

/// How sure the class of one reach is: the two likeliest classes and the chance of failing good,
/// from the surveyed pressures alone.
fn certainty_text(p: &[f64; 5]) -> String {
    let mut order = [1u8, 2, 3, 4, 5];
    order.sort_by(|a, b| p[usize::from(b - 1)].total_cmp(&p[usize::from(a - 1)]));
    let percent = |n: u8| 100.0 * p[usize::from(n - 1)];
    format!(
        "rivers with these surveyed pressures are most often {} ({:.0} %) or {} ({:.0} %); {:.0} % of them miss good status",
        class_name(order[0]),
        percent(order[0]),
        class_name(order[1]),
        percent(order[1]),
        100.0 * p[2..].iter().sum::<f64>()
    )
}

/// Text of the morphology element: the surveyed mean class or the parts of the corridor index.
fn morphology_text(s: &upstream_sim::ecology::Survey, v: f64, min_share: f64) -> String {
    let surveyed: f64 = s.morph_km.iter().sum();
    let share = |a: f64, b: f64| if b > 0.0 { 100.0 * a / b } else { 0.0 };
    if surveyed > 0.0 && surveyed >= min_share * s.river_km {
        let built: f64 = s.morph_km[2..].iter().sum();
        format!(
            "surveyed banks and bed: mean class {v:.1} of 5 (1 natural), {:.0} % of {surveyed:.0} km built or worse",
            share(built, surveyed)
        )
    } else {
        format!(
            "banks and bed estimated from the land beside the river: {:.0} % built-up, {:.0} % fields, {:.0} % of the river straightened",
            share(s.urban_km, s.corridor_km),
            share(s.arable_km, s.corridor_km),
            share(s.straight_km, s.sinuosity_km)
        )
    }
}

/// Plain name of a term of the combined pressure index.
fn pressure_name(term: &str) -> &str {
    match term {
        "barriers" => "barriers fish cannot pass",
        "impounded" => "impounded river",
        "residual_good" | "residual_moderate" | "residual_bad" => "water taken out at weirs",
        "peaking" => "peaking flows",
        "urban" => "built-up land beside the river",
        "arable" => "fields beside the river",
        "straight" => "straightened river",
        "built" => "built banks and bed",
        "cropland_upstream" => "fields upstream",
        "built_upstream" => "towns and roads upstream",
        _ => term,
    }
}

/// Text of the combined pressure index: the pressures that make up most of it.
fn combined_text(f: &ReachFact) -> String {
    let mut shares: Vec<(&str, f64)> = Vec::new();
    for (term, share) in &f.pressures {
        let name = pressure_name(term);
        match shares.iter_mut().find(|s| s.0 == name) {
            Some(s) => s.1 += share,
            None => shares.push((name, *share)),
        }
    }
    shares.sort_by(|a, b| b.1.total_cmp(&a.1));
    if shares.is_empty() {
        return "no surveyed pressure".into();
    }
    let parts: Vec<String> = shares
        .iter()
        .take(3)
        .map(|(name, share)| format!("{name} {:.0} %", 100.0 * share))
        .collect();
    format!("what the pressures add up to: {}", parts.join(", "))
}

/// Text of an element value.
fn element_value(name: &str, v: f64, f: &ReachFact) -> String {
    let survey = f.survey.as_ref();
    match name {
        "hydropeaking" => {
            let mut t = format!("peak to base flow 1:{v:.1}");
            if let Some(s) = survey.filter(|s| s.peaking_km[1] + s.peaking_km[2] > 0.0) {
                t.push_str(&format!(
                    " ({:.1} km of surveyed peaking reaches above 1:3)",
                    s.peaking_km[1] + s.peaking_km[2]
                ));
            }
            t
        }
        "water temperature" => format!(
            "warmest day {v:.1} degrees C; the fish of this stretch ({}) do well up to {} degrees C",
            fish_zone(&f.fish_region.0),
            f.fish_region.1
        ),
        "nutrients" => format!("nitrate {v:.2} mg/L, counted as nitrogen"),
        "fine sediment" => format!("{v:.0} mg/L above the reference with the fields under grass"),
        "continuity" => {
            let head = format!(
                "{} impassable barrier{}, {} with a fish pass",
                f.barriers,
                if f.barriers == 1 { "" } else { "s" },
                f.fish_passes
            );
            match survey {
                Some(s) => format!(
                    "{head}; {v:.2} barriers fish cannot pass per km on {:.0} km of fish river (weirs in the lower zones count more), good up to {}",
                    s.fish_km, f.density_good
                ),
                None => format!("{head} (weirs and dams of the plants)"),
            }
        }
        "impoundment" => match survey {
            Some(s) => format!(
                "{:.1} km impounded, {:.0} % of the fish river",
                s.impounded_km,
                100.0 * v
            ),
            None => format!("{:.0} % of the fish river impounded", 100.0 * v),
        },
        "morphology" => match survey {
            Some(s) => morphology_text(s, v, f.morph_min_share),
            None => format!("bank and bed index {v:.2}"),
        },
        "combined pressures" => combined_text(f),
        "catchment pollution" => match survey.filter(|s| s.catchment_km > 0.0) {
            Some(s) => format!(
                "what the land sends into the river: {:.0} % of the catchment is cropland, {:.0} % built-up",
                100.0 * s.cropland_upstream_km / s.catchment_km,
                100.0 * s.built_upstream_km / s.catchment_km
            ),
            None => "what the land of the catchment sends into the river".into(),
        },
        "floodplain" => {
            // The index runs from 0.60 (every bank diked) to 1 (every floodplain reconnected).
            let share = ((v - 0.6) / 0.4).clamp(0.0, 1.0);
            if share < 0.005 {
                "the banks are diked; no floodplain reconnected".into()
            } else if share > 0.995 {
                "all floodplains reconnected and grown in".into()
            } else {
                format!(
                    "{:.0} % of the diked floodplain reconnected and grown in",
                    100.0 * share
                )
            }
        }
        "residual flow" => match survey.filter(|s| s.residual_km.iter().sum::<f64>() > 0.0) {
            Some(s) => format!(
                "{:.1} km below diversions keep less than the legal minimum flow, {:.1} km keep enough",
                s.residual_km[1] + s.residual_km[2] + s.residual_km[3],
                s.residual_km[0]
            ),
            None => format!(
                "the diversion keeps {:.0} % of the natural lowest flow below its weir",
                100.0 * v
            ),
        },
        _ => format!("the flow keeps {:.0} % of its natural rhythm", 100.0 * v),
    }
}

/// How much of the river is restored and how far the animals have followed.
fn restoration_text(f: &ReachFact) -> String {
    if f.restored_km < 0.05 {
        format!(
            "{:.1} km of straightened or built river could be restored",
            f.restorable_km
        )
    } else {
        format!(
            "{:.1} of {:.1} km of straightened or built river restored; the animals have followed on {:.1} km",
            f.restored_km, f.restorable_km, f.followed_km
        )
    }
}

/// Plain name of a fish region of the Austrian typology (QZV Oekologie OG): the zones are named
/// after their leading fish; the technical name stays in the inspector tooltip (views.gd).
fn fish_zone(region: &str) -> String {
    let zone = match region.split(' ').next().unwrap_or("") {
        "epirhithral" => "upper trout zone",
        "metarhithral" => "lower trout zone",
        "hyporhithral" => "grayling zone",
        "epipotamal" => "barbel zone",
        "metapotamal" => "bream zone",
        _ => return region.to_string(),
    };
    match region.split_once(' ') {
        Some((_, size)) => format!("{zone}, {size} river"),
        None => zone.to_string(),
    }
}

/// Inspector rows of a unit in the Ecology view (label, text).
pub fn extra_rows(game: &Game, view_id: &str, unit: usize) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if !builds(view_id) {
        return rows;
    }
    let Some(f) = game.facts.ecology.get(unit) else {
        return rows;
    };
    let Some(class) = f.class else {
        rows.push(("Status".into(), "scored once a season has passed".into()));
        return rows;
    };
    rows.push((
        "Status".into(),
        format!(
            "{} (a model estimate of the river's ecological status; its weakest part sets it)",
            class_name(class)
        ),
    ));
    if let Some((name, v, c)) = f.elements.first().filter(|e| e.2 == class) {
        let mut why = element_value(name, *v, f);
        if name == "flow regime"
            && let Some((n, x)) = &f.flow_limiting
        {
            why.push_str(&format!(
                "; furthest from natural: the {n} ({:.0} % of natural)",
                100.0 * x
            ));
        }
        rows.push((
            "Limited by".into(),
            format!("{}: {} ({why})", element_label(name), class_name(*c)),
        ));
    }
    if let Some(p) = &f.probabilities {
        rows.push(("How sure".into(), certainty_text(p)));
    }
    if f.restorable_km >= 0.05 {
        rows.push(("Restoration".into(), restoration_text(f)));
    }
    for (name, v, c) in f.elements.iter().skip(1) {
        let label = element_label(name);
        let value = element_value(name, *v, f);
        rows.push((
            label[..1].to_uppercase() + &label[1..],
            if *c == 0 {
                value
            } else {
                format!("{}: {value}", class_name(*c))
            },
        ));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_says_how_sure_it_is() {
        assert_eq!(
            certainty_text(&[0.05, 0.25, 0.5, 0.15, 0.05]),
            "rivers with these surveyed pressures are most often moderate (50 %) or good (25 %); 70 % of them miss good status"
        );
        assert_eq!(agreement_text(None), "");
        let text = agreement_text(Some(upstream_sim::ecology::Agreement {
            same_class: 0.54,
            within_one: 0.94,
            measured_same_class: 0.53,
            measured_by_chance: 0.45,
        }));
        assert!(text.contains("53 of 100 rivers; chance would give 45"));
    }

    #[test]
    fn element_texts_name_their_units() {
        let f = ReachFact {
            class: Some(3),
            fish_region: ("hyporhithral".into(), 20.0),
            barriers: 2,
            fish_passes: 1,
            ..ReachFact::default()
        };
        assert!(element_value("hydropeaking", 4.0, &f).contains("1:4.0"));
        assert!(element_value("water temperature", 21.5, &f).contains("(grayling zone)"));
        assert_eq!(
            fish_zone("hyporhithral large"),
            "grayling zone, large river"
        );
        assert_eq!(fish_zone("loach brook"), "loach brook");
        assert!(
            element_value("continuity", 1.0, &f)
                .contains("2 impassable barriers, 1 with a fish pass (weirs")
        );
        let pressed = ReachFact {
            pressures: vec![
                ("arable".into(), 0.5),
                ("residual_bad".into(), 0.2),
                ("barriers".into(), 0.2),
                ("residual_good".into(), 0.1),
            ],
            ..ReachFact::default()
        };
        assert_eq!(
            element_value("combined pressures", 2.0, &pressed),
            "what the pressures add up to: fields beside the river 50 %, water taken out at weirs 30 %, barriers fish cannot pass 20 %"
        );
        let surveyed = ReachFact {
            survey: Some(upstream_sim::ecology::Survey {
                fish_km: 12.0,
                impounded_km: 3.0,
                residual_km: [1.0, 2.0, 0.0, 0.0],
                ..Default::default()
            }),
            density_good: 0.3,
            ..f.clone()
        };
        let corridor = ReachFact {
            survey: Some(upstream_sim::ecology::Survey {
                river_km: 20.0,
                corridor_km: 20.0,
                urban_km: 5.0,
                arable_km: 2.0,
                sinuosity_km: 10.0,
                straight_km: 4.0,
                ..Default::default()
            }),
            morph_min_share: 0.5,
            ..f.clone()
        };
        assert!(
            element_value("morphology", 0.75, &corridor)
                .contains("25 % built-up, 10 % fields, 40 % of the river straightened")
        );
        assert!(
            element_value("continuity", 0.42, &surveyed)
                .contains("0.42 barriers fish cannot pass per km on 12 km of fish river")
        );
        assert!(element_value("impoundment", 0.25, &surveyed).contains("3.0 km impounded, 25 %"));
        assert!(element_value("residual flow", 0.5, &surveyed).contains("2.0 km below diversions"));
        assert!(element_value("floodplain", 0.8, &f).contains("50 % of the diked floodplain"));
        assert!(element_value("floodplain", 0.6, &f).contains("no floodplain reconnected"));
        assert!(
            element_value("water temperature", 21.0, &surveyed)
                .contains("do well up to 20 degrees")
        );
        let works = ReachFact {
            restored_km: 3.0,
            restorable_km: 7.5,
            followed_km: 1.5,
            ..f.clone()
        };
        assert_eq!(
            restoration_text(&works),
            "3.0 of 7.5 km of straightened or built river restored; the animals have followed on 1.5 km"
        );
        assert_eq!(class_name(1), "high");
        assert_eq!(class_name(5), "bad");
    }
}
