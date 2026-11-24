//! Map views of the landscape: land cover and glaciers, and the extra inspector rows of the
//! landscape (lake data, wastewater plants, drinking water, land use).
//!
//! The water-quality views (nitrate, faecal bacteria, river temperature, dissolved solids) are
//! ordinary measurand views of `regions/common/views.toml`: the observation model gives
//! measured values where a laboratory stands and estimates elsewhere. The two views here show
//! region data, not measurements, so they are built directly:
//!
//! - **Land cover** (`landcover`): the class shares of every unit from the land-cover layer
//!   (the history of satellite maps plus the player's changes). The map places the classes
//!   inside a unit by elevation (town, farmland and grass low, forest above, shrub and bare
//!   rock high) with a little noise; the shares are data, the placement is an illustration and
//!   the statement says so.
//! - **Glaciers** (`glaciers`): the glacier area as a share of the unit; at level 2 the
//!   inspector adds the ice volume. Level 3 (glacier darkening, with satellite mapping) colours
//!   the glacier units by their observed late-summer bare-ice albedo (Landsat and Sentinel-2,
//!   `upstream-cli glacier albedo`, package file `glaciers/ice-albedo.csv`), the latest value
//!   observed up to the current year; packages without the table keep the area map.

use crate::geology::class_color;
use crate::{
    game::Game,
    package::NO_UNIT,
    sites::Sites,
    views::{
        DisplayGrid, Frame,
        appearance::{Kind, normalise, texel},
        frame::Legend,
        table::{Resolution, Scale, Source, View},
    },
};

/// Ids of the views built here.
pub fn builds(id: &str) -> bool {
    matches!(id, "landcover" | "glaciers" | "water_use")
}

/// Colour of a land-cover class.
pub fn class_colour(name: &str, index: usize) -> [f32; 3] {
    match name {
        "forest_conifer" => [0.10, 0.34, 0.20],
        "forest_broadleaf" => [0.32, 0.56, 0.22],
        "shrub" => [0.56, 0.60, 0.30],
        "grass" => [0.66, 0.82, 0.42],
        "crop" => [0.92, 0.80, 0.36],
        "wetland" => [0.28, 0.64, 0.66],
        "built" => [0.78, 0.28, 0.28],
        "bare" => [0.68, 0.64, 0.60],
        "water" => [0.26, 0.46, 0.82],
        "ice" => [0.95, 0.97, 1.0],
        _ => class_color(name, index as u8),
    }
}

/// Altitude order of the classes inside a unit, low to high; classes not named come last.
const ALTITUDE_ORDER: [&str; 10] = [
    "water",
    "built",
    "crop",
    "wetland",
    "grass",
    "forest_broadleaf",
    "forest_conifer",
    "shrub",
    "bare",
    "ice",
];

fn jitter(cell: usize) -> f32 {
    let mut h = (cell as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x1234_5678;
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    (h & 0xFFFF) as f32 / 65_536.0
}

/// Builds the frame of a landscape view; `None` for other views.
pub fn build(
    view: &View,
    level: u8,
    game: &Game,
    grid: &DisplayGrid,
    sites: Option<&Sites>,
) -> Option<Frame> {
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
        palette: Vec::new(),
        legend: Legend {
            title: view.name.clone(),
            ..Legend::default()
        },
        statement: String::new(),
        counts: [0; 3],
    };
    match view.id.as_str() {
        "landcover" => landcover(&mut frame, game, grid),
        "water_use" => water_use(&mut frame, view, game, grid, sites),
        _ if level >= 3
            && game
                .landscape
                .as_ref()
                .is_some_and(|l| l.has_glacier_albedo()) =>
        {
            glacier_albedo(&mut frame, game, grid)
        }
        _ => glaciers(&mut frame, view, game, grid),
    }
    Some(frame)
}

fn landcover(frame: &mut Frame, game: &Game, grid: &DisplayGrid) {
    let units = frame.unit_kind.len();
    let Some(lc) = game.basin().landcover.as_ref() else {
        for (c, &u) in frame.cells.iter_mut().zip(&grid.unit) {
            *c = if u == NO_UNIT {
                [0.0; 4]
            } else {
                texel(0.0, 1.0, Kind::Unknown)
            };
        }
        frame.statement = "This package has no land-cover data.".into();
        return;
    };
    let classes = lc.classes();
    frame.palette = vec![[0.5; 3]; 256];
    for (k, c) in classes.iter().enumerate() {
        frame.palette[k] = class_colour(&c.name, k);
    }
    // Classes of a unit in altitude order.
    let mut order: Vec<usize> = (0..classes.len()).collect();
    order.sort_by_key(|&k| {
        ALTITUDE_ORDER
            .iter()
            .position(|n| *n == classes[k].name)
            .unwrap_or(ALTITUDE_ORDER.len())
    });
    // Cells of every unit by elevation.
    let mut cells_of: Vec<Vec<usize>> = vec![Vec::new(); units];
    for (i, &u) in grid.unit.iter().enumerate() {
        if u != NO_UNIT && usize::from(u) < units {
            cells_of[usize::from(u)].push(i);
        }
    }
    let mut present = vec![false; classes.len()];
    for (u, cells) in cells_of.iter_mut().enumerate() {
        if cells.is_empty() {
            continue;
        }
        cells.sort_by(|&a, &b| grid.elevation_m[a].total_cmp(&grid.elevation_m[b]));
        let n = cells.len() as f32;
        // Cumulative upper bounds of the classes along the elevation rank.
        let mut bounds = Vec::with_capacity(order.len());
        let mut sum = 0.0f32;
        for &k in &order {
            sum += lc.shares(u)[k] as f32;
            bounds.push((sum, k));
        }
        for (rank, &i) in cells.iter().enumerate() {
            let t = ((rank as f32 + 0.5) / n + (jitter(i) - 0.5) * 0.08).clamp(0.0, 0.9999);
            let class = bounds
                .iter()
                .find(|(b, _)| t < *b)
                .map_or(order[order.len() - 1], |(_, k)| *k);
            present[class] = true;
            frame.cells[i] = [class as f32, 0.0, Kind::Static.code(), 1.0];
        }
        frame.unit_kind[u] = Kind::Static;
        let dominant = (0..classes.len())
            .max_by(|&a, &b| lc.shares(u)[a].total_cmp(&lc.shares(u)[b]))
            .unwrap_or(0);
        frame.unit_value[u] = dominant as f64;
    }
    frame.legend.classes = (0..classes.len())
        .filter(|&k| present[k])
        .map(|k| {
            (
                display_name(&classes[k].name),
                class_colour(&classes[k].name, k),
            )
        })
        .collect();
    frame.statement = "Class shares of every unit from land-cover maps and your land-use orders; inside a unit the classes are placed by elevation for illustration.".into();
    frame.counts = [0, units, 0];
}

/// Name of a land-use group for the panels.
pub fn group_label(group: &str) -> String {
    match group {
        "forest" => "Forest".into(),
        "shrub" => "Shrub".into(),
        "grass" => "Grass and meadow".into(),
        "crop" => "Farmland".into(),
        "wetland" => "Wetland".into(),
        "built" => "Town".into(),
        "bare" => "Bare rock".into(),
        "water" => "Water".into(),
        "ice" => "Ice".into(),
        other => other.to_string(),
    }
}

/// Name of a class for the legend.
pub fn display_name(name: &str) -> String {
    match name {
        "forest_conifer" => "Conifer forest".into(),
        "forest_broadleaf" => "Broadleaf forest".into(),
        "shrub" => "Shrub".into(),
        "grass" => "Grass and meadow".into(),
        "crop" => "Farmland".into(),
        "wetland" => "Wetland".into(),
        "built" => "Town".into(),
        "bare" => "Bare rock".into(),
        other => other.to_string(),
    }
}

fn glaciers(frame: &mut Frame, view: &View, game: &Game, grid: &DisplayGrid) {
    let units = frame.unit_kind.len();
    let (lo, hi) = view.range.map_or((0.0, 20.0), |r| (r[0], r[1]));
    let ramp: Vec<[f32; 3]> = view
        .ramp
        .iter()
        .filter_map(|c| crate::views::appearance::parse_hex(c))
        .collect();
    if ramp.len() == 3 {
        frame.legend.ramp = ramp;
    }
    frame.legend.title = format!("{} (% of the unit)", view.name);
    frame.legend.low = format!("{lo:.0}");
    frame.legend.high = format!("{hi:.0}");
    let glaciers = game
        .landscape
        .as_ref()
        .map(|l| l.glacier_units(game.basin()))
        .unwrap_or_default();
    let area = |u: usize| game.package().reaches[u].area_km2;
    for &(u, km2, _) in &glaciers {
        frame.unit_value[u] = 100.0 * km2 / area(u);
        frame.unit_kind[u] = Kind::Static;
    }
    for (c, &u) in frame.cells.iter_mut().zip(&grid.unit) {
        *c = if u == NO_UNIT {
            [0.0; 4]
        } else if frame.unit_kind[usize::from(u)] == Kind::Static {
            texel(
                normalise(frame.unit_value[usize::from(u)], lo, hi, Scale::Linear),
                0.0,
                Kind::Static,
            )
        } else {
            texel(0.0, 0.0, Kind::NotApplicable)
        };
    }
    frame.statement = if glaciers.is_empty() {
        "There are no glaciers in this basin.".into()
    } else {
        let total: f64 = glaciers.iter().map(|g| g.1).sum();
        format!(
            "{} units hold glaciers, {total:.2} km2 of ice in all.",
            glaciers.len()
        )
    };
    frame.counts = [0, glaciers.len(), 0];
    let _ = units;
}

/// Water use per unit: the public water use of the settlements of the unit in the current
/// year (census population times the supply per head of the demand tables), a static view
/// of region data. The towns themselves are drawn by the front end (`sites.gd`).
fn water_use(
    frame: &mut Frame,
    view: &View,
    game: &Game,
    grid: &DisplayGrid,
    sites: Option<&Sites>,
) {
    let (lo, hi) = view.range.map_or((1.0, 1000.0), |r| (r[0], r[1]));
    let ramp: Vec<[f32; 3]> = view
        .ramp
        .iter()
        .filter_map(|c| crate::views::appearance::parse_hex(c))
        .collect();
    if ramp.len() == 3 {
        frame.legend.ramp = ramp;
    }
    frame.legend.title = format!("{} (m3/day, public supply)", view.name);
    frame.legend.low = format!("{lo:.0}");
    frame.legend.high = format!("{hi:.0}");
    let year = game.current_date().map_or(2000, |d| d.year);
    let mut total = 0.0;
    let mut towns = 0;
    if let Some(sites) = sites {
        for s in &sites.settlements {
            let (_, demand) = s.at_year(&sites.years, year);
            if s.unit < frame.unit_value.len() {
                let v = &mut frame.unit_value[s.unit];
                *v = if v.is_nan() { demand } else { *v + demand };
                frame.unit_kind[s.unit] = Kind::Static;
                total += demand;
                towns += 1;
            }
        }
    }
    for (c, &u) in frame.cells.iter_mut().zip(&grid.unit) {
        *c = if u != NO_UNIT && frame.unit_kind[usize::from(u)] == Kind::Static {
            texel(
                normalise(frame.unit_value[usize::from(u)], lo, hi, Scale::Log),
                0.0,
                Kind::Static,
            )
        } else if u == NO_UNIT {
            [0.0; 4]
        } else {
            texel(0.0, 0.0, Kind::NotApplicable)
        };
    }
    frame.statement = if towns == 0 {
        "The package has no settlement table.".into()
    } else {
        format!("{towns} settlements use {total:.0} m3/day of public water in {year}.")
    };
    frame.counts = [0, towns, 0];
}

/// Bare-ice albedo of the glacier units (level 3 of the glacier view): dark ice melts faster.
fn glacier_albedo(frame: &mut Frame, game: &Game, grid: &DisplayGrid) {
    let (lo, hi) = (0.1, 0.5);
    frame.legend.ramp = vec![[0.25, 0.22, 0.2], [0.62, 0.66, 0.7], [0.95, 0.97, 1.0]];
    frame.legend.title = "Bare-ice albedo, late summer".into();
    frame.legend.low = format!("{lo:.1} dark");
    frame.legend.high = format!("{hi:.1} bright");
    let year = game.current_date().map_or(2000, |d| d.year);
    let Some(ls) = game.landscape.as_ref() else {
        return;
    };
    let basin = game.basin();
    let mut seen = Vec::new();
    for (u, km2, _) in ls.glacier_units(basin) {
        if let Some(a) = ls.glacier_albedo(basin, u, year) {
            frame.unit_value[u] = a;
            frame.unit_kind[u] = Kind::Static;
            seen.push((a, km2));
        }
    }
    for (c, &u) in frame.cells.iter_mut().zip(&grid.unit) {
        *c = if u == NO_UNIT {
            [0.0; 4]
        } else if frame.unit_kind[usize::from(u)] == Kind::Static {
            texel(
                normalise(frame.unit_value[usize::from(u)], lo, hi, Scale::Linear),
                0.0,
                Kind::Static,
            )
        } else {
            texel(0.0, 0.0, Kind::NotApplicable)
        };
    }
    let area: f64 = seen.iter().map(|s| s.1).sum();
    frame.statement = if area > 0.0 {
        let mean = seen.iter().map(|s| s.0 * s.1).sum::<f64>() / area;
        format!(
            "Satellite albedo of the bare ice in late summer: {mean:.2} on average. Dust, \
             algae and debris darken the ice, and dark ice melts faster."
        )
    } else {
        "No satellite albedo for these glaciers.".into()
    };
    frame.counts = [0, seen.len(), 0];
}

/// Extra inspector rows of a unit in the view `view_id` (label, text).
pub fn extra_rows(
    game: &Game,
    view_id: &str,
    level: u8,
    unit: usize,
    sites: Option<&Sites>,
) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if view_id == "water_use" {
        let year = game.current_date().map_or(2000, |d| d.year);
        if let Some(sites) = sites {
            for s in sites.settlements.iter().filter(|s| s.unit == unit) {
                let (pop, demand) = s.at_year(&sites.years, year);
                rows.push((
                    s.name.clone(),
                    format!("{pop:.0} people, {demand:.0} m3/day public water use"),
                ));
            }
        }
        return rows;
    }
    let Some(ls) = game.landscape.as_ref() else {
        return rows;
    };
    let basin = game.basin();
    match view_id {
        "landcover" => {
            let mut groups = ls.unit_groups(basin, unit);
            groups.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (g, s) in groups.iter().filter(|g| g.1 >= 0.005) {
                rows.push((g.clone(), format!("{:.1} % of the unit's land", 100.0 * s)));
            }
            if ls.player_changed(unit) {
                rows.push(("Land use".into(), "changed by your orders".into()));
            }
            if let Some(ppm) = ls.co2_ppm(game.current_date().map_or(2000, |d| d.year)) {
                rows.push(("CO2".into(), format!("{ppm:.0} ppm (vegetation response)")));
            }
        }
        "glaciers" => {
            if let Some((_, km2, volume)) =
                ls.glacier_units(basin).into_iter().find(|g| g.0 == unit)
            {
                rows.push(("Glacier area".into(), format!("{km2:.2} km2")));
                if level >= 2 {
                    rows.push(("Ice volume".into(), format!("{:.3} km3 of ice", volume)));
                }
                let year = game.current_date().map_or(2000, |d| d.year);
                if level >= 3
                    && let Some(a) = ls.glacier_albedo(basin, unit, year)
                {
                    rows.push(("Bare-ice albedo".into(), format!("{a:.2} (late summer)")));
                }
            }
        }
        "lakes" => {
            if let Some(r) = ls.water_body_record(unit) {
                rows.push((
                    "Water body".into(),
                    format!(
                        "{} ({})",
                        if r.name.is_empty() { &r.id } else { &r.name },
                        r.kind.name()
                    ),
                ));
                rows.push((
                    "Surface and volume".into(),
                    format!(
                        "{:.2} km2, {:.1} Mm3 at full level",
                        r.area_m2 / 1e6,
                        r.volume_m3 / 1e6
                    ),
                ));
                rows.push(("Greatest depth".into(), format!("{:.1} m", r.max_depth_m)));
                if let Some(y) = r.year {
                    rows.push(("Built".into(), format!("{y}")));
                }
                rows.push(("Source".into(), r.source.clone()));
            }
        }
        "nitrate" | "bacteria" | "watertemp" | "quality" => {
            if let Some(q) = ls.quality.as_ref()
                && let Some((people, level)) = q.plant_summary(unit)
            {
                rows.push((
                    "Wastewater plants".into(),
                    format!(
                        "{people:.0} people served, {} treatment",
                        crate::landscape_actions::level_name(level)
                    ),
                ));
            }
            if let Some(n) = ls.last_nodes.get(unit).filter(|n| n.days > 0) {
                rows.push((
                    "Tap water".into(),
                    format!(
                        "nitrate {:.1} mg/L (limit 50), {} of {} days within the guidelines",
                        n.nitrate_mean, n.days_compliant, n.days
                    ),
                ));
            }
        }
        _ => {}
    }
    rows
}
