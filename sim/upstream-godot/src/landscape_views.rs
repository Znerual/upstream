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
        appearance::{Kind, normalise, normalised_sigma, texel, uncertainty_amount},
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

/// Water use per unit: what the settlements of the unit use in the current year, public
/// supply plus household wells (`Settlement::water_at`). Population, connection and public
/// supply are census and supply statistics, which the player knows; the wells are not metered,
/// so their volume is an estimate with `SELF_SUPPLY_REL_SIGMA`. A unit without wells is region
/// data (solid); a unit with wells is drawn as estimated, hatched in proportion to the
/// uncertainty the wells add. The towns themselves are drawn by the front end (`sites.gd`).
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
    frame.legend.title = format!("{} (m3/day): public supply and household wells", view.name);
    frame.legend.low = format!("{lo:.0}");
    frame.legend.high = format!("{hi:.0}");
    frame.legend.key = vec![
        ("public supply only (supply statistics)".into(), 0.0),
        (
            "with household wells, estimated (hatching grows with their share)".into(),
            0.6,
        ),
    ];
    let year = game.current_date().map_or(2000, |d| d.year);
    let (mut public, mut own) = (0.0, 0.0);
    let mut towns = 0;
    // Towns in units abroad (owners.csv) are drawn but not counted in the country's statement.
    let owners = game.package().owners.as_ref();
    let abroad = |u: usize| owners.is_some_and(|o| o.neighbour.get(u).is_some_and(Option::is_some));
    let (mut abroad_towns, mut abroad_m3d) = (0, 0.0);
    let units = frame.unit_value.len();
    let mut unit_own = vec![0.0; units];
    if let Some(sites) = sites {
        for s in &sites.settlements {
            let w = s.water_at(&sites.years, year);
            if s.unit < units {
                let v = &mut frame.unit_value[s.unit];
                *v = if v.is_nan() {
                    w.total_m3d()
                } else {
                    *v + w.total_m3d()
                };
                unit_own[s.unit] += w.self_m3d;
                frame.unit_kind[s.unit] = Kind::Static;
                if abroad(s.unit) {
                    abroad_towns += 1;
                    abroad_m3d += w.total_m3d();
                    continue;
                }
                public += w.public_m3d;
                own += w.self_m3d;
                towns += 1;
            }
        }
    }
    let mut amount = vec![0.0f32; units];
    for u in 0..units {
        if frame.unit_kind[u] != Kind::Static {
            continue;
        }
        frame.unit_sigma[u] = crate::sites::SELF_SUPPLY_REL_SIGMA * unit_own[u];
        if unit_own[u] > 0.0 {
            frame.unit_kind[u] = Kind::Estimated;
            amount[u] = uncertainty_amount(normalised_sigma(
                frame.unit_value[u],
                frame.unit_sigma[u],
                lo,
                hi,
                Scale::Log,
            ));
        }
    }
    for (c, &u) in frame.cells.iter_mut().zip(&grid.unit) {
        let k = usize::from(u);
        *c = if u == NO_UNIT {
            [0.0; 4]
        } else if matches!(frame.unit_kind[k], Kind::Static | Kind::Estimated) {
            texel(
                normalise(frame.unit_value[k], lo, hi, Scale::Log),
                amount[k],
                frame.unit_kind[k],
            )
        } else {
            texel(0.0, 0.0, Kind::NotApplicable)
        };
    }
    frame.statement = if towns == 0 && abroad_towns == 0 {
        "The package has no settlement table.".into()
    } else if own > 0.0 {
        format!(
            "{towns} settlements use about {} m3/day in {year}: {} from the public supply (supply statistics), about {} from household wells (estimate).",
            grouped(public + own),
            grouped(public),
            grouped(own)
        )
    } else {
        format!(
            "{towns} settlements use {} m3/day of public water in {year}.",
            grouped(public)
        )
    };
    if abroad_towns > 0 {
        frame.statement.push_str(&format!(
            " Abroad (not counted): {abroad_towns} towns, about {} m3/day (model estimate).",
            grouped(abroad_m3d)
        ));
    }
    if let Some(text) = crate::works_water::view_statement(game, |u| !abroad(u)) {
        frame.statement.push_str(&text);
    }
    let estimated = frame
        .unit_kind
        .iter()
        .filter(|k| **k == Kind::Estimated)
        .count();
    frame.counts = [0, estimated, 0];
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

/// Inspector rows of the soil and of the works on floodplains and in towns of a unit
/// (`actions/flood_land.rs`): compaction of the fields and whether the soil responds to it,
/// reconnected floodplain and polder with their water, storm-water basin and disconnected roofs.
pub fn works_rows(basin: &upstream_sim::basin::Basin, unit: usize) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if !basin.compaction.is_empty() {
        let c = basin.compaction(unit);
        let text = if basin.has_layered_soil(unit) {
            format!(
                "fields {:.0} % compacted (calibrated at {:.0} %): heavy rain runs off {} than at calibration",
                100.0 * c,
                100.0 * basin.compaction_reference,
                if c > basin.compaction_reference {
                    "more"
                } else {
                    "less"
                }
            )
        } else {
            format!(
                "fields {:.0} % compacted; no effect on the water: this package simulates the soil as one store",
                100.0 * c
            )
        };
        rows.push(("Soil".into(), text));
    }
    for (label, store) in [
        ("Floodplain", basin.river.floodplain(unit)),
        ("Polder", basin.river.polder(unit)),
    ] {
        if let Some(f) = store {
            rows.push((
                label.into(),
                format!(
                    "{:.0} ha connected, {:.2} Mm3 of {:.2} Mm3 filled; flooded on {} days so far",
                    f.params.area_m2 / 1e4,
                    f.storage_m3 / 1e6,
                    f.params.capacity_m3() / 1e6,
                    f.flooded_days
                ),
            ));
        }
    }
    let basin_m3 = basin
        .storm_basins
        .get(unit)
        .and_then(Option::as_ref)
        .map_or(0.0, |b| b.capacity_m3);
    let disconnected = basin
        .landcover
        .as_ref()
        .map_or(0.0, |c| c.disconnected(unit));
    if basin_m3 > 0.0 || disconnected > 0.0 {
        rows.push((
            "Storm water".into(),
            format!(
                "retention basins {basin_m3:.0} m3; {:.0} % of the sealed area drains to soakaways",
                100.0 * disconnected
            ),
        ));
    }
    rows
}

/// Inspector rows on the laws that act on a unit's loads: the fertiliser limit in the nitrate
/// view (nitrogen surplus of the unit's fields), the road-salt limit in the water-quality view
/// (salted roads and the salt of a winter day). Empty without the quality chain.
pub fn law_rows(game: &Game, view_id: &str, unit: usize) -> Vec<(String, String)> {
    let Some(q) = game.landscape.as_ref().and_then(|l| l.quality.as_ref()) else {
        return Vec::new();
    };
    let (Some(u), p) = (q.unit_sources(unit), q.source_params()) else {
        return Vec::new();
    };
    // Laws are the player's rules and skip units abroad (`docs/modules/society.md`).
    let neighbour = game
        .package()
        .owners
        .as_ref()
        .and_then(|o| o.neighbour.get(unit).cloned().flatten());
    let (fert, salt) = if neighbour.is_some() {
        (1.0, 1.0)
    } else {
        let (_, salt) = q.law_multipliers();
        (u.n_surplus_multiplier, salt)
    };
    let cut = |m: f64| {
        if neighbour.is_some() {
            "not under your laws (unit abroad)".to_string()
        } else if m < 1.0 - 1e-9 {
            format!(
                "cut by {:.0} % by the law in force (compliance included)",
                100.0 * (1.0 - m)
            )
        } else {
            "no law in force".to_string()
        }
    };
    match view_id {
        "bacteria" | "watertemp" => Vec::new(),
        "nitrate" => {
            let [crop_n, grass_n] = u.n_surplus_kg_ha(p);
            let kg = crop_n * u.cropland_ha + grass_n * u.grassland_ha;
            let zones = protection_row(game, unit, neighbour.is_some());
            let mut rows = vec![(
                "Fertiliser limit".into(),
                format!(
                    "nitrogen surplus of the fields {:.0} t N a year ({:.0} ha cropland at {:.0} kg/ha, {:.0} ha grassland at {:.0} kg/ha), {}; {:.0} % leaches to the groundwater and arrives there over years",
                    kg / 1000.0,
                    u.cropland_ha,
                    crop_n,
                    u.grassland_ha,
                    grass_n,
                    cut(fert),
                    100.0 * p.n_leaching
                ),
            )];
            rows.extend(zones);
            rows
        }
        _ => {
            // Salt of one salting day: dose g/m2 times width times length.
            let t_day = p.salt_dose_g_m2 * p.road_width_m * u.salted_road_km * 1000.0 / 1.0e6;
            vec![(
                "Road-salt limit".into(),
                format!(
                    "{:.0} km of roads salted on frost days, {:.1} t of salt a day ({}); the chloride raises the dissolved solids of the river in winter",
                    u.salted_road_km,
                    t_day,
                    cut(salt)
                ),
            )]
        }
    }
}

/// Inspector row of the land-cover view on new building land (`actions/zoning.rs`): the built-up
/// area the land take after the record and the laws on building land added to the unit (or
/// kept off it), and the country's land take; empty without either.
fn building_land_row(
    game: &Game,
    ls: &crate::landscape::Landscape,
    unit: usize,
) -> Vec<(String, String)> {
    let Some(share) = ls.built_offsets().get(unit).copied() else {
        return Vec::new();
    };
    let area = game.package().reaches.get(unit).map_or(0.0, |r| r.area_km2);
    let ha = share * area * 100.0;
    let (take, capped) = game.facts.zoning.land_take_ha_day;
    let mut text = if ha.abs() < 0.05 {
        "no change against the land-cover record".to_string()
    } else if ha > 0.0 {
        format!("{ha:.1} ha more built-up land than in the land-cover record")
    } else {
        format!(
            "{:.1} ha less built-up land than in the land-cover record",
            -ha
        )
    };
    if take > 0.0 {
        if capped < take - 1e-6 {
            text.push_str(&format!(
                "; the country takes {capped:.1} ha a day under the cap instead of {take:.1} ha"
            ));
        } else {
            text.push_str(&format!("; the country takes {take:.1} ha a day"));
        }
    }
    vec![("New building land".into(), text)]
}

/// Inspector row of the nitrate view on the groundwater protection zones (`actions/zoning.rs`):
/// the share of the unit in the recharge area of its public intakes and the cut of the nitrogen
/// surplus of the unit's fields; empty without the law.
fn protection_row(game: &Game, unit: usize, abroad: bool) -> Vec<(String, String)> {
    let z = &game.facts.zoning;
    let Some(share) = z.protection_share.get(unit).copied() else {
        return Vec::new();
    };
    let text = if abroad {
        "not under your laws (unit abroad)".to_string()
    } else if share <= 0.0 {
        "no public wells or springs here, so no protection zone".to_string()
    } else {
        format!(
            "{:.0} % of the unit is recharge area of public wells and springs; its fields there spread less nitrogen, the unit's surplus falls by {:.0} %",
            100.0 * share,
            100.0 * z.protection_cut * share
        )
    };
    vec![("Protection zones".into(), text)]
}

/// Inspector row of the water use view on the water-saving building code: the law in force with
/// its cut at the present compliance, the household demand of the unit after the laws, a coming
/// change; abroad, that the law does not apply. Empty without player actions.
pub fn building_code_row(game: &Game, unit: usize) -> Vec<(String, String)> {
    let f = &game.facts;
    let (Some(code), Some(&table), Some(&now)) = (
        f.building_code.as_ref(),
        f.household_table_m3d.get(unit),
        f.household_now_m3d.get(unit),
    ) else {
        return Vec::new();
    };
    let label = "Building code".to_string();
    if !f.governed.get(unit).copied().unwrap_or(true) {
        return vec![(
            label,
            format!(
                "Your laws do not apply abroad: the households here use the demand of the table, {table:.0} m3/day."
            ),
        )];
    }
    let below = if table > 0.0 { 1.0 - now / table } else { 0.0 };
    let demand = format!(
        "Households of the unit use {now:.0} m3/day, {:.1} % {} the demand table (tariff, code and water-use restrictions after droughts together; the part of tariff and code closes {:.0} % of the gap to its target each season).",
        100.0 * below.abs(),
        if below >= 0.0 { "below" } else { "above" },
        100.0 * code.adjustment
    );
    let mut text = if code.in_force {
        format!(
            "In force: {}. Compliance {:.0} %: household use falls by {:.1} % once the buildings follow. {demand}",
            code.level_text,
            100.0 * code.compliance,
            100.0 * code.target_cut
        )
    } else {
        format!("{}. {demand}", code.level_text)
    };
    if let Some((coming, seasons)) = &code.pending {
        text.push_str(&format!(
            " Coming in {seasons} season{}: {coming}.",
            if *seasons == 1 { "" } else { "s" }
        ));
    }
    vec![(label, text)]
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
                let w = s.water_at(&sites.years, year);
                let wells = if w.self_m3d > 0.0 {
                    format!(
                        ", wells about {:.0} +- {:.0} m3/day (estimate)",
                        w.self_m3d, w.self_sigma_m3d
                    )
                } else {
                    String::new()
                };
                rows.push((
                    if s.main {
                        s.name.clone()
                    } else {
                        format!("{} (hamlet)", s.name)
                    },
                    format!(
                        "{:.0} people; public supply {:.0} m3/day{wells}",
                        w.population, w.public_m3d
                    ),
                ));
            }
        }
        rows.extend(crate::works_water::view_rows(game, unit));
        // The water-saving building code acts on the households of the unit.
        rows.extend(building_code_row(game, unit));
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
            rows.extend(building_land_row(game, ls, unit));
            // Weather effects of the player's land use in the last season (roadmap item 13).
            let w = ls.last_land_weather();
            if w.days > 0 {
                if let Some(t) = w.unit_temp_k.get(unit).filter(|t| t.abs() > 1e-6) {
                    rows.push((
                        "Local climate".into(),
                        format!(
                            "{:+.2} K mean temperature from your land use (night and day)",
                            t / w.days as f64
                        ),
                    ));
                }
                if let Some(p) = w.unit_precip_mm.get(unit).filter(|p| p.abs() > 1e-4) {
                    let ratio = |x: f64| {
                        if w.d_precip_m3.abs() > 0.0 {
                            x / w.d_precip_m3
                        } else {
                            0.0
                        }
                    };
                    rows.push((
                        "Rain from land use".into(),
                        format!(
                            "{p:+.2} mm last season (band {:+.2} to {:+.2} mm; moisture recycling)",
                            p * ratio(w.d_precip_low_m3),
                            p * ratio(w.d_precip_high_m3)
                        ),
                    ));
                }
            }
            if let Some(ppm) = ls.co2_ppm(game.current_date().map_or(2000, |d| d.year)) {
                rows.push(("CO2".into(), format!("{ppm:.0} ppm (vegetation response)")));
            }
            rows.extend(works_rows(basin, unit));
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
                rows.push(("Tap water".into(), tap_water(game, unit, n)));
            }
            // The laws on the unit's loads: fertiliser (nitrate), road salt (dissolved solids).
            rows.extend(law_rows(game, view_id, unit));
        }
        _ => {}
    }
    rows
}

/// What the player knows of the tap water of `unit` in the last season. The supply model
/// knows the true nitrate and the days within the guidelines, but the player sees them only
/// through a laboratory that samples in the unit (a station whose type measures nitrogen): then
/// the season mean is a measurement with the error model of that station type (the same
/// deterministic draw as the views, keyed by seed, season and unit) and the compliance is
/// counted over its samples (one per sampling interval). Without such a station, or with a
/// failed one, the tap water is not measured.
fn tap_water(game: &Game, unit: usize, n: &upstream_sim::quality::supply::NodeSeason) -> String {
    use upstream_sim::observe::stations::{Location, Measurand};
    let k = &game.knowledge;
    let lab = k.network.open().find_map(|s| {
        let t = k.network.types.get(&s.type_id)?;
        let c = t
            .channels
            .iter()
            .find(|c| c.measurand == Measurand::Nitrogen)?;
        (s.location == Location::Unit(unit)).then_some((s, t, c))
    });
    let Some((station, kind, channel)) = lab else {
        return "not measured: no laboratory samples the supply of this unit".into();
    };
    if station.failed {
        return format!(
            "not measured: the laboratory (station {}) is out of service",
            station.id
        );
    }
    let samples = (f64::from(n.days) / kind.interval_days.max(1.0))
        .round()
        .max(1.0);
    let decay = 1.0 + kind.decay_sigma_growth * f64::from(station.seasons_since_maintenance);
    let sigma = channel
        .error
        .total_sigma(n.nitrate_mean, samples, decay, None);
    let season = k.season.saturating_sub(1);
    let nitrate = (n.nitrate_mean
        + sigma * crate::views::frame::draw(k.seed, season, "tap_water", unit))
    .max(0.0);
    let within = (samples * f64::from(n.days_compliant) / f64::from(n.days.max(1))).round() as u32;
    format!(
        "nitrate {nitrate:.1} +- {sigma:.1} mg/L (limit 50), {within} of {} samples within the guidelines; measured by station {}",
        samples as u32, station.id
    )
}

/// A whole number with thousands separators (329,652), as the figures of the windows.
pub fn grouped(v: f64) -> String {
    let digits = format!("{:.0}", v.abs());
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if v <= -0.5 { format!("-{out}") } else { out }
}

#[cfg(test)]
mod tests {
    use super::grouped;

    #[test]
    fn large_figures_carry_thousands_separators() {
        assert_eq!(grouped(329_652.4), "329,652");
        assert_eq!(grouped(1000.0), "1,000");
        assert_eq!(grouped(999.0), "999");
        assert_eq!(grouped(12.0), "12");
        assert_eq!(grouped(-1_234_567.0), "-1,234,567");
    }
}
