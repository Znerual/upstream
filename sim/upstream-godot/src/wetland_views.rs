//! The Wetlands map view and the wetland rows of the inspector.
//!
//! The view (`wetlands` in `regions/common/views.toml`) shows the wetland layer of the basin
//! (`upstream_sim::wetland`, docs/modules/wetlands.md), with the detail the player's knowledge
//! allows:
//!
//! - level 1 (always): the wetlands of the land-cover map (the package's present extent, CORINE
//!   classes 411 and 412 for Austria) and what the player's orders changed (restored, drained);
//! - level 2 (a wetland survey: the national hydromet service's archive or satellite
//!   surface-water mapping): the restoration potential, the former wetland and peat soils that
//!   could be re-wetted (GLWD v2 without the cells of modelled lakes);
//! - level 3 (plus an operational hydrological model): the storage state of the wetlands, a model
//!   estimate whose uncertainty follows the storage band width of the knowledge tree.
//!
//! The shares are data; inside a unit the wetland cells are placed in the lowest cells (valley
//! floors), which is an illustration, as in the land-cover view.

use std::collections::BTreeSet;

use upstream_sim::observe::Quantity;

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
pub const VIEW_ID: &str = "wetlands";

/// Relative 1-sigma uncertainty of the model estimate of the stored water without knowledge;
/// scaled by the storage band width of the owned nodes (game value, like the view priors).
const STORAGE_PRIOR_REL_SIGMA: f64 = 0.3;

/// Classes of the map, in palette order: name and colour.
const CLASSES: [(&str, [f32; 3]); 7] = [
    ("Wetland", [0.16, 0.55, 0.58]),
    ("Restored wetland", [0.20, 0.72, 0.48]),
    ("Drained, now farmland", [0.92, 0.56, 0.20]),
    // Lavender, so that the former wetland along the valley floors is not read as a river.
    ("Restorable (former wetland, peat soil)", [0.80, 0.68, 0.92]),
    ("Wetland, low water", [0.64, 0.58, 0.30]),
    ("Wetland, normal water", [0.16, 0.55, 0.58]),
    ("Wetland, full and releasing", [0.08, 0.32, 0.50]),
];
const WETLAND: usize = 0;
const RESTORED: usize = 1;
const DRAINED: usize = 2;
const RESTORABLE: usize = 3;
const LOW: usize = 4;
const NORMAL: usize = 5;
const FULL: usize = 6;

/// Whether `id` is the view built here.
pub fn builds(id: &str) -> bool {
    id == VIEW_ID
}

/// Wetland state of one unit (shares of the unit area, depths in mm over the wetland).
#[derive(Clone, Debug, PartialEq)]
pub struct UnitWetland {
    pub area_km2: f64,
    /// Share at the start of the game (the package's present extent).
    pub start: f64,
    pub now: f64,
    /// Restoration potential (upper bound of the restore order), if the package has one.
    pub potential: Option<f64>,
    /// Stored water over the wetland area and the store's normal and maximum depth.
    pub depth_mm: f64,
    pub normal_mm: f64,
    pub max_mm: f64,
}

impl UnitWetland {
    /// Water stored in the unit's wetlands, m3.
    pub fn storage_m3(&self) -> f64 {
        self.depth_mm * self.now * self.area_km2 * 1000.0
    }
}

/// Wetland state of `unit`; `None` without a wetland layer.
pub fn unit_wetland(game: &Game, unit: usize) -> Option<UnitWetland> {
    let layer = game.basin().wetlands.as_ref()?;
    let ls = game.landscape.as_ref()?;
    Some(UnitWetland {
        area_km2: game.package().reaches.get(unit)?.area_km2,
        start: ls.wetland_start(unit),
        now: *layer.share.get(unit)?,
        potential: ls.wetland_potential(unit),
        depth_mm: layer.stores[unit].depth_mm,
        normal_mm: layer.params.normal_depth_mm,
        max_mm: layer.params.max_depth_mm,
    })
}

/// Deterministic standard normal draw for the model error of a unit in a season.
fn normal_draw(seed: u64, season: u64, unit: usize) -> f64 {
    let mut h = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(season.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add((unit as u64).wrapping_mul(0x94D0_49BB_1331_11EB))
        ^ 0x5745_544C_414E_4453;
    let mut next = || {
        h ^= h >> 30;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 27;
        h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
        ((h >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    };
    let (a, b) = (next(), next());
    (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
}

/// Relative 1-sigma uncertainty of the stored water the player sees.
pub fn storage_sigma_rel(game: &Game, owned: &BTreeSet<String>) -> f64 {
    STORAGE_PRIOR_REL_SIGMA
        * game
            .knowledge
            .tree
            .band_width(Quantity::Storage, owned, game.package().area_km2())
}

/// Model estimate of the stored depth of a unit (mm over the wetland) and its 1-sigma.
pub fn storage_estimate(game: &Game, unit: usize, depth_mm: f64) -> (f64, f64) {
    let k = &game.knowledge;
    let rel = storage_sigma_rel(game, k.owned());
    let e = normal_draw(k.seed, k.season, unit);
    ((depth_mm * (1.0 + rel * e)).max(0.0), rel * depth_mm)
}

/// Storage class of an estimated depth.
fn storage_class(depth_mm: f64, normal_mm: f64) -> usize {
    if depth_mm < 0.5 * normal_mm {
        LOW
    } else if depth_mm <= normal_mm * 1.02 {
        NORMAL
    } else {
        FULL
    }
}

/// Number of display cells for a share of a unit with `n` cells; a share above zero gets at
/// least one cell so that small wetlands stay visible.
fn cells_for(share: f64, n: usize) -> usize {
    if share <= 0.0 || n == 0 {
        0
    } else {
        ((share * n as f64).round() as usize).clamp(1, n)
    }
}

/// Builds the frame of the Wetlands view; `None` for other views or level 0.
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
    if game.basin().wetlands.is_none() {
        frame.statement = "This package has no wetland data.".into();
        return Some(frame);
    }
    let mut cells_of: Vec<Vec<usize>> = vec![Vec::new(); units];
    for (i, &u) in grid.unit.iter().enumerate() {
        if u != NO_UNIT && usize::from(u) < units {
            cells_of[usize::from(u)].push(i);
        }
    }
    let storage_rel = storage_sigma_rel(game, game.knowledge.owned());
    let amount = crate::views::appearance::uncertainty_amount(storage_rel);
    let mut present = [false; CLASSES.len()];
    let (mut now_km2, mut potential_km2, mut storage_m3, mut total_km2) = (0.0, 0.0, 0.0, 0.0);
    for (u, cells) in cells_of.iter_mut().enumerate() {
        let Some(w) = unit_wetland(game, u) else {
            continue;
        };
        total_km2 += w.area_km2;
        now_km2 += w.now * w.area_km2;
        storage_m3 += w.storage_m3();
        let potential = w.potential.unwrap_or(0.0).max(w.now).max(w.start);
        potential_km2 += potential * w.area_km2;
        frame.unit_value[u] = 100.0 * w.now;
        frame.unit_kind[u] = Kind::Static;
        if cells.is_empty() {
            continue;
        }
        // Lowest cells first: wetlands lie on valley floors.
        cells.sort_by(|&a, &b| grid.elevation_m[a].total_cmp(&grid.elevation_m[b]));
        let n = cells.len();
        let kept = cells_for(w.now.min(w.start), n);
        let restored = cells_for((w.now - w.start).max(0.0), n);
        let drained = cells_for((w.start - w.now).max(0.0), n);
        let restorable = if level >= 2 {
            cells_for((potential - w.now.max(w.start)).max(0.0), n)
        } else {
            0
        };
        let state = (level >= 3 && w.now > 0.0).then(|| {
            let (depth, _) = storage_estimate(game, u, w.depth_mm);
            storage_class(depth, w.normal_mm)
        });
        let mut k = 0;
        for (count, class) in [
            (kept, WETLAND),
            (restored, RESTORED),
            (drained, DRAINED),
            (restorable, RESTORABLE),
        ] {
            let (class, kind, amt) = match (class, state) {
                (WETLAND | RESTORED, Some(s)) => (s, Kind::Model, amount),
                _ => (class, Kind::Static, 0.0),
            };
            for &i in cells.iter().skip(k).take(count) {
                frame.cells[i] = [class as f32, amt, kind.code(), 1.0];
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
    let pct = |km2: f64| {
        if total_km2 > 0.0 {
            100.0 * km2 / total_km2
        } else {
            0.0
        }
    };
    let mut text = format!(
        "Wetlands cover {now_km2:.2} km2 ({:.2} % of the basin; land-cover map and your orders).",
        pct(now_km2)
    );
    if level >= 2 {
        text.push_str(&format!(
            " The survey finds {potential_km2:.1} km2 ({:.1} %) of former wetland and peat soil that could be wet.",
            pct(potential_km2)
        ));
    }
    if level >= 3 {
        text.push_str(&format!(
            " They hold about {:.2} Mm3 of water (model estimate, +-{:.0} %).",
            storage_m3 / 1e6,
            100.0 * storage_rel
        ));
    }
    text.push_str(" Inside a unit the wetlands are drawn on the valley floor for illustration.");
    frame.statement = text;
    frame.counts = [0, units, 0];
    Some(frame)
}

/// The rows of the common inspector that the view keeps: for the Wetlands and Floodplains views
/// only the unit line (the class-map rows of the geology are not about them), for other views
/// all.
pub fn base_rows<'a>(view_id: &str, rows: &'a [(String, String)]) -> &'a [(String, String)] {
    if builds(view_id) || crate::floodplain_views::builds(view_id) {
        &rows[..rows.len().min(1)]
    } else {
        rows
    }
}

/// Inspector rows of a unit in the Wetlands view (label, text).
pub fn extra_rows(game: &Game, view_id: &str, level: u8, unit: usize) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if !builds(view_id) {
        return rows;
    }
    let Some(w) = unit_wetland(game, unit) else {
        return rows;
    };
    let ha = |s: f64| s * w.area_km2 * 100.0;
    rows.push((
        "Wetland now".into(),
        format!("{:.0} ha, {:.2} % of the unit", ha(w.now), 100.0 * w.now),
    ));
    rows.push((
        "At the start".into(),
        format!("{:.0} ha (land-cover map)", ha(w.start)),
    ));
    if (w.now - w.start).abs() > 1e-9 {
        rows.push((
            if w.now > w.start {
                "Restored by you"
            } else {
                "Drained by you"
            }
            .into(),
            format!("{:.0} ha", ha((w.now - w.start).abs())),
        ));
    }
    if level >= 2 {
        match w.potential {
            Some(p) => rows.push((
                "Restorable".into(),
                format!(
                    "up to {:.0} ha, {:.2} % of the unit (former wetland and peat soil)",
                    ha(p.max(w.now)),
                    100.0 * p.max(w.now)
                ),
            )),
            None => rows.push(("Restorable".into(), "not surveyed in this package".into())),
        }
    }
    if level >= 3 && w.now > 0.0 {
        let (depth, sigma) = storage_estimate(game, unit, w.depth_mm);
        let state = match storage_class(depth, w.normal_mm) {
            LOW => "low water: it takes up runoff",
            NORMAL => "at its normal level",
            _ => "full: it releases water slowly",
        };
        rows.push((
            "Stored water".into(),
            format!(
                "about {:.0} mm (+-{:.0}), {:.3} Mm3; {state} (normal {:.0} mm, full {:.0} mm; model estimate)",
                depth,
                sigma,
                depth * w.now * w.area_km2 / 1000.0,
                w.normal_mm,
                w.max_mm
            ),
        ));
    }
    rows
}
