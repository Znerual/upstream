//! GDScript interface of the map views and of the player's knowledge: a second `#[godot_api]`
//! block of `UpstreamSim` (the class and its fields live in `lib.rs`).
//!
//! Everything here is a thin adapter over [`crate::views`] and [`crate::knowledge_state`]:
//! the front end asks for the views, the frame of the selected view (a float texture of the
//! display grid plus a legend), the inspector text of a unit and the stations to draw, and
//! for the development setup that grants nodes and places stations without the
//! player-actions UI.
//!
//! Environment variables (development, read when the package is loaded):
//!
//! - `UPSTREAM_SEED=N`: run seed of the observation (default 1);
//! - `UPSTREAM_DEV_PRESET=a,b`: presets of `regions/common/views.toml` (`[dev.preset.*]`);
//! - `UPSTREAM_DEV_NODES=id,id`: further knowledge nodes to grant;
//! - `UPSTREAM_DEV_STATIONS=type@unit,type@outlet,type@basin`: further stations.

use std::path::Path;

use godot::prelude::*;
use upstream_sim::observe::stations::Location;

use crate::{
    UpstreamSim,
    game::Game,
    geology::Geology,
    knowledge_state::{self, DEFAULT_SEED},
    sites::Sites,
    terrain::Terrain,
    views::{
        self, DisplayGrid, Frame, FrameInput, ViewTable,
        frame::cells_flat,
        lakes,
        table::{Scale, View},
    },
};

/// View state that belongs to the loaded package.
pub(crate) struct Runtime {
    table: ViewTable,
    terrain: Terrain,
    grid: DisplayGrid,
    geology: Option<Geology>,
    sites: Option<Sites>,
}

impl Runtime {
    /// Loads the display grid and the geology of the package in `dir` and applies the
    /// development environment to the game.
    pub(crate) fn new(dir: &Path, game: &mut Game) -> Result<Self, String> {
        let runtime = Self::resumed(dir, game)?;
        game.knowledge.seed = std::env::var("UPSTREAM_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(DEFAULT_SEED);
        runtime.dev_setup(game)?;
        Ok(runtime)
    }

    /// [`Runtime::new`] for the game of a save: its seed and knowledge stay as they were saved.
    pub(crate) fn resumed(dir: &Path, game: &Game) -> Result<Self, String> {
        let table = ViewTable::default_table();
        table.validate(&game.knowledge.tree, &game.knowledge.network.types)?;
        let terrain = Terrain::load(dir)?;
        let units = game.package().units();
        let grid = DisplayGrid::new(
            terrain.width,
            terrain.height,
            terrain.unit.clone(),
            terrain.elevation.clone(),
            units,
        );
        let geology = Geology::load(dir, terrain.width * terrain.height, units)?;
        let sites = Sites::load(dir)?;
        Ok(Self {
            table,
            terrain,
            grid,
            geology,
            sites: (!sites.settlements.is_empty()).then_some(sites),
        })
    }

    /// Display grid of the package (unit of every display cell, unit centres).
    pub(crate) fn grid(&self) -> &DisplayGrid {
        &self.grid
    }

    /// Edge length of a display cell, m.
    pub(crate) fn cell_m(&self) -> f64 {
        f64::from(self.terrain.cell_m)
    }

    /// Whether the package has the layer a view shows: the water use view needs settlements, the
    /// land-cover, wetland and glacier views their landscape layer (glaciers: at least one glacier
    /// unit), the health view a drinking-water supply with people. Other views always have data.
    fn has_layer(&self, view: &str, game: &Game) -> bool {
        let landscape = game.landscape.as_ref();
        match view {
            "water_use" => self.sites.is_some(),
            "landcover" => landscape.is_some_and(|l| l.has_landcover()),
            "wetlands" => landscape.is_some_and(|l| l.has_wetlands()),
            crate::floodplain_views::VIEW_ID => crate::floodplain_views::available(game),
            crate::sediment_view::VIEW => crate::sediment_view::available(game),
            crate::hydro_views::VIEW_ID => crate::hydro_views::available(game),
            crate::ecology_views::VIEW_ID => crate::ecology_views::available(game),
            "glaciers" => landscape.is_some_and(|l| !l.glacier_units(game.basin()).is_empty()),
            crate::health_view::VIEW => game
                .basin()
                .quality
                .as_ref()
                .is_some_and(|q| q.supply.is_some()),
            _ => true,
        }
    }

    /// Presets, nodes and stations of the development environment variables.
    fn dev_setup(&self, game: &mut Game) -> Result<(), String> {
        let (units, outlet) = (game.package().units(), game.package().outlet);
        let list = |name: &str| -> Vec<String> {
            std::env::var(name)
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        };
        for name in list("UPSTREAM_DEV_PRESET") {
            let preset = self
                .table
                .preset(&name)
                .ok_or_else(|| format!("unknown development preset '{name}'"))?;
            game.knowledge.apply_preset(preset, units, outlet)?;
        }
        for node in list("UPSTREAM_DEV_NODES") {
            game.knowledge.grant_node(&node)?;
        }
        for spec in list("UPSTREAM_DEV_STATIONS") {
            let (type_id, at) = spec
                .split_once('@')
                .ok_or_else(|| format!("bad station '{spec}', expected type@unit"))?;
            let wide = game
                .knowledge
                .network
                .types
                .get(type_id)
                .is_some_and(|t| t.wide_area);
            let locations = if wide {
                vec![Location::Basin]
            } else if let Ok(u) = at.parse::<usize>() {
                vec![Location::Unit(u)]
            } else {
                knowledge_state::placement(at, units, outlet)?
                    .into_iter()
                    .map(Location::Unit)
                    .collect()
            };
            for l in locations {
                game.knowledge.add_station(type_id, l, None)?;
            }
        }
        Ok(())
    }

    fn lake_units(game: &Game) -> Vec<usize> {
        game.basin()
            .river
            .waterbodies
            .iter()
            .enumerate()
            .filter_map(|(i, b)| b.as_ref().map(|_| i))
            .collect()
    }

    /// Resolves a view and builds its frame; `f` gets the input and the frame.
    fn with_frame<R>(
        &self,
        game: &Game,
        id: &str,
        f: impl FnOnce(&FrameInput, &View, &Frame) -> R,
    ) -> Option<R> {
        let view = self.table.view(id)?;
        let k = &game.knowledge;
        let status = view.resolve(
            k.owned(),
            &k.station_types_present(),
            &k.tree,
            &k.network.types,
        );
        let p = game.package();
        let area: Vec<f64> = p.reaches.iter().map(|r| r.area_km2).collect();
        let lake_units = Self::lake_units(game);
        let input = FrameInput {
            view,
            level: status.level,
            tree: &k.tree,
            owned: k.owned(),
            network: &k.network,
            observation: k.observation.as_ref(),
            truth: game.last_truth(),
            geology: self.geology.as_ref(),
            grid: &self.grid,
            unit_elevation_m: &p.elevation_m,
            unit_area_km2: &area,
            karst_share: &p.karst_share,
            lake_units: &lake_units,
            seed: k.seed,
            season: k.season.saturating_sub(1),
            basin_area_km2: p.area_km2(),
        };
        let frame = crate::landscape_views::build(
            view,
            status.level,
            game,
            &self.grid,
            self.sites.as_ref(),
        )
        .or_else(|| crate::wetland_views::build(view, status.level, game, &self.grid))
        .or_else(|| crate::floodplain_views::build(view, status.level, game, &self.grid))
        .or_else(|| crate::hydro_views::build(view, status.level, game, &self.grid))
        .or_else(|| crate::ecology_views::build(view, status.level, game, &self.grid))
        .or_else(|| crate::health_view::build(view, status.level, game, &self.grid))
        .unwrap_or_else(|| views::build_frame(&input));
        Some(f(&input, view, &frame))
    }
}

fn game_runtime(sim: &UpstreamSim) -> Option<(&Game, &Runtime)> {
    Some((sim.game.as_ref()?, sim.views.as_ref()?))
}

fn color(c: [f32; 3]) -> Color {
    Color::from_rgb(c[0], c[1], c[2])
}

/// What a view still needs before it shows values per unit ("" when it shows them, the text of
/// `View::resolve` else); `None` when the package lacks the view's layer. For the search "Find
/// regions" (`analysis_api.rs`).
pub(crate) fn view_gap(sim: &UpstreamSim, id: &str) -> Option<String> {
    let (game, rt) = game_runtime(sim)?;
    let view = rt.table.view(id)?;
    if !rt.has_layer(id, game) {
        return None;
    }
    let k = &game.knowledge;
    let s = view.resolve(
        k.owned(),
        &k.station_types_present(),
        &k.tree,
        &k.network.types,
    );
    let values = view.level_def(s.level).is_some_and(|l| {
        matches!(
            l.source,
            crate::views::Source::Stations
                | crate::views::Source::Model
                | crate::views::Source::Static
        )
    });
    Some(if values { String::new() } else { s.needs })
}

/// The unit values of a view with the code of their kind (`Kind`), as the map shows them.
pub(crate) fn unit_values(sim: &UpstreamSim, id: &str) -> Option<(Vec<f64>, Vec<i32>)> {
    let (game, rt) = game_runtime(sim)?;
    rt.with_frame(game, id, |_, _, f| {
        (
            f.unit_value.clone(),
            f.unit_kind.iter().map(|k| *k as i32).collect(),
        )
    })
}

#[godot_api(secondary)]
impl UpstreamSim {
    /// Ids of the map views in display order.
    #[func]
    fn view_ids(&self) -> PackedStringArray {
        game_runtime(self)
            .map(|(_, r)| r.table.views.iter().map(|v| GString::from(&v.id)).collect())
            .unwrap_or_default()
    }

    /// State of a view for the selector: `id`, `name`, `description`, `level` (0 locked),
    /// `max_level`, `locked`, `available` (false when the package lacks the view's layer, see
    /// `Runtime::has_layer`), `level_name`, `level_note`, `needs` (what the next level needs,
    /// "needs: ..."), `source`, `unit`, `categorical`.
    #[func]
    pub(crate) fn view_info(&self, id: GString) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((game, rt)) = game_runtime(self) else {
            return d;
        };
        let Some(view) = rt.table.view(&id.to_string()) else {
            return d;
        };
        let k = &game.knowledge;
        let s = view.resolve(
            k.owned(),
            &k.station_types_present(),
            &k.tree,
            &k.network.types,
        );
        d.set("id", view.id.as_str());
        d.set("name", view.name.as_str());
        d.set("description", view.description.as_str());
        d.set("level", i64::from(s.level));
        d.set("max_level", i64::from(s.max_level));
        d.set("locked", s.level == 0);
        d.set("available", rt.has_layer(&view.id, game));
        d.set("needs", s.needs.as_str());
        d.set("unit", view.unit.as_str());
        d.set("categorical", view.categorical);
        if let Some(r) = view.range {
            d.set("range_low", r[0]);
            d.set("range_high", r[1]);
            d.set("log_scale", view.scale == Scale::Log);
        }
        if let Some(def) = view.level_def(s.level) {
            d.set("level_name", def.name.as_str());
            d.set("level_note", def.note.as_str());
            d.set("source", format!("{:?}", def.source).to_lowercase());
        }
        d
    }

    /// The frame of a view for the last observed season: `width`, `height`, `cells`
    /// (RGBA float32 per display cell: value, uncertainty amount, source kind, inside),
    /// `palette` (RGB per class, empty unless categorical), `legend` (`title`, `low`,
    /// `high`, `ramp`, `classes`, `key`: label and hatch of a view-specific key),
    /// `statement`, `level`, `counts` (measured, estimated or model, unknown units),
    /// `unit_value` and `unit_kind` per unit.
    #[func]
    fn view_frame(&self, id: GString) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((game, rt)) = game_runtime(self) else {
            return d;
        };
        rt.with_frame(game, &id.to_string(), |_, _, f| {
            d.set("width", rt.grid.width as i64);
            d.set("height", rt.grid.height as i64);
            let cells: PackedFloat32Array = cells_flat(f).into_iter().collect();
            d.set("cells", &cells.to_variant());
            let palette: PackedFloat32Array = f.palette.iter().flatten().copied().collect();
            d.set("palette", &palette.to_variant());
            let mut legend = VarDictionary::new();
            legend.set("title", f.legend.title.as_str());
            legend.set("low", f.legend.low.as_str());
            legend.set("high", f.legend.high.as_str());
            let ramp: PackedColorArray = f.legend.ramp.iter().map(|c| color(*c)).collect();
            legend.set("ramp", &ramp.to_variant());
            let mut classes = VarArray::new();
            for (name, c) in &f.legend.classes {
                let mut e = VarDictionary::new();
                e.set("name", name.as_str());
                e.set("color", color(*c));
                classes.push(&e.to_variant());
            }
            legend.set("classes", &classes.to_variant());
            let mut key = VarArray::new();
            for (label, hatch) in &f.legend.key {
                let mut e = VarDictionary::new();
                e.set("label", label.as_str());
                e.set("hatch", *hatch);
                key.push(&e.to_variant());
            }
            legend.set("key", &key.to_variant());
            d.set("legend", &legend.to_variant());
            d.set("statement", f.statement.as_str());
            d.set("level", i64::from(f.level));
            let counts: PackedInt64Array = f.counts.iter().map(|c| *c as i64).collect();
            d.set("counts", &counts.to_variant());
            let values: PackedFloat32Array = f.unit_value.iter().map(|v| *v as f32).collect();
            d.set("unit_value", &values.to_variant());
            let kinds: PackedInt64Array = f.unit_kind.iter().map(|k| *k as i64).collect();
            d.set("unit_kind", &kinds.to_variant());
        });
        d
    }

    /// Inspector content of a unit in a view: `title`, `rows` (array of `[label, text]`),
    /// `source` (measured by station X, estimated from neighbours, not known, ...) and
    /// `kind`.
    #[func]
    fn view_inspect(&self, id: GString, unit: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((game, rt)) = game_runtime(self) else {
            return d;
        };
        rt.with_frame(game, &id.to_string(), |input, _, frame| {
            let ins = views::inspect(input, frame, unit.max(0) as usize);
            d.set("title", ins.title.as_str());
            let mut rows = VarArray::new();
            let extra = crate::landscape_views::extra_rows(
                game,
                &id.to_string(),
                frame.level,
                unit.max(0) as usize,
                rt.sites.as_ref(),
            );
            let wetland = crate::wetland_views::extra_rows(
                game,
                &id.to_string(),
                frame.level,
                unit.max(0) as usize,
            );
            let floodplain = crate::floodplain_views::extra_rows(
                game,
                &id.to_string(),
                frame.level,
                unit.max(0) as usize,
            );
            let hydro = crate::hydro_views::extra_rows(game, &id.to_string(), unit.max(0) as usize);
            let ecology =
                crate::ecology_views::extra_rows(game, &id.to_string(), unit.max(0) as usize);
            let health = crate::health_view::extra_rows(
                game,
                &id.to_string(),
                frame.level,
                unit.max(0) as usize,
            );
            let sediment =
                crate::sediment_view::extra_rows(game, &id.to_string(), unit.max(0) as usize);
            let levers =
                crate::land_levers_view::extra_rows(game, &id.to_string(), unit.max(0) as usize);
            let recharge =
                crate::recharge_view::extra_rows(game, &id.to_string(), unit.max(0) as usize);
            let subdaily =
                crate::subdaily_game::extra_rows(game, &id.to_string(), unit.max(0) as usize);
            // Order of the rows (docs/ui-design.md, Inspector): the unit line, the view's own value
            // (it leads as the figure), the view's own rows, then the rows of other layers that
            // matter for this view. The wetland view has its own rows after the unit line (no
            // geology rows); the health view has no measurand, so of the generic rows only the
            // unit line.
            let base = crate::wetland_views::base_rows(&id.to_string(), &ins.rows);
            let generic: Vec<(String, String)> = base
                .iter()
                .filter(|r| id != crate::health_view::VIEW || r.0 == "Unit")
                .cloned()
                .collect();
            let (unit_line, value): (Vec<_>, Vec<_>) =
                generic.into_iter().partition(|r| r.0 == "Unit");
            // Health rows lead in the health view and accompany the views of what makes people
            // ill (quality, faecal bacteria); elsewhere they are noise.
            let health_here = id == crate::health_view::VIEW || id == "quality" || id == "bacteria";
            let own: Vec<(String, String)> = extra
                .into_iter()
                .chain(wetland)
                .chain(floodplain)
                .chain(hydro)
                .chain(ecology)
                .chain(health.into_iter().filter(|_| health_here))
                .chain(sediment)
                .chain(recharge)
                .chain(subdaily)
                .collect();
            let mut ordered: Vec<(String, String)> = unit_line;
            if value.is_empty() && own.is_empty() && id != "terrain" {
                // The view knows nothing on this unit: say so as its lead.
                ordered.push((ins.title.clone(), "nothing on this unit".into()));
            }
            ordered.extend(value);
            ordered.extend(own);
            ordered.extend(levers);
            for (a, b) in &ordered {
                let mut pair = VarArray::new();
                pair.push(&a.to_variant());
                pair.push(&b.to_variant());
                rows.push(&pair.to_variant());
            }
            d.set("rows", &rows.to_variant());
            d.set("source", ins.source.as_str());
            d.set("kind", ins.kind.label());
        });
        d
    }

    /// Terrain height in world units at the grid position `(x, z)` (cells).
    #[func]
    fn ground_height(&self, x: f64, z: f64) -> f64 {
        game_runtime(self).map_or(0.0, |(_, rt)| {
            f64::from(rt.terrain.height_at(x as f32, z as f32))
        })
    }

    /// Unit catchment at the display cell `(x, z)` (world coordinates floored), -1 outside.
    #[func]
    fn unit_at_cell(&self, x: i64, z: i64) -> i64 {
        let Some((_, rt)) = game_runtime(self) else {
            return -1;
        };
        let g = &rt.grid;
        if x < 0 || z < 0 || x as usize >= g.width || z as usize >= g.height {
            return -1;
        }
        match g.unit[z as usize * g.width + x as usize] {
            crate::package::NO_UNIT => -1,
            u => i64::from(u),
        }
    }

    /// Sediment history of a unit for the inspector chart (`sediment_view::history`): `years`
    /// (decimal year of each season), `soil_loss_t_ha` (per season), `ssc_mg_l` (season mean of the
    /// reach) and `capacity` (share of the reservoir capacity left, empty without a reservoir).
    #[func]
    fn sediment_history(&self, unit: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((game, _)) = game_runtime(self) else {
            return d;
        };
        if unit < 0 || unit as usize >= game.package().units() {
            return d;
        }
        let h = crate::sediment_view::history(game, unit as usize);
        let years: PackedFloat64Array = h.iter().map(|x| x.0).collect();
        let loss: PackedFloat64Array = h.iter().map(|x| x.1).collect();
        let ssc: PackedFloat64Array = h.iter().map(|x| x.2).collect();
        let capacity: PackedFloat64Array = h.iter().filter_map(|x| x.3).collect();
        d.set("years", &years);
        d.set("soil_loss_t_ha", &loss);
        d.set("ssc_mg_l", &ssc);
        d.set("capacity", &capacity);
        d
    }

    /// Peat emissions of a unit per season for the inspector chart: `years`, `t_co2e` (a year).
    #[func]
    fn peat_history(&self, unit: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((game, _)) = game_runtime(self) else {
            return d;
        };
        if unit < 0 || unit as usize >= game.package().units() {
            return d;
        }
        let h = crate::land_levers_view::peat_history(game, unit as usize);
        let years: PackedFloat64Array = h.iter().map(|x| x.0).collect();
        let t: PackedFloat64Array = h.iter().map(|x| x.1).collect();
        d.set("years", &years);
        d.set("t_co2e", &t);
        d
    }

    /// The day of the season's highest hourly peak of a nested unit for the inspector chart:
    /// `date`, `hours` (0 to 23), `flow` (m3/s), `rain` (mm per hour), `daily` (m3/s),
    /// `storm_in` and `storm_out` (m3/s, zeros without storm-water basins). Empty for units
    /// without the hourly step.
    #[func]
    fn flash_day(&self, unit: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((game, _)) = game_runtime(self) else {
            return d;
        };
        let Some(Some(p)) = game.subdaily.season.get(unit.max(0) as usize) else {
            return d;
        };
        let arr = |a: &[f64; 24]| -> PackedFloat64Array { a.iter().copied().collect() };
        d.set("date", p.date.to_string().as_str());
        d.set(
            "hours",
            &(0..24).map(f64::from).collect::<PackedFloat64Array>(),
        );
        d.set("flow", &arr(&p.hours_m3s));
        d.set("rain", &arr(&p.rain_mm));
        d.set("daily", p.daily_m3s);
        d.set("storm_in", &arr(&p.storm_in_m3s));
        d.set("storm_out", &arr(&p.storm_out_m3s));
        d
    }

    /// Water the managed-recharge works of a unit put into the aquifer per season for the
    /// inspector chart: `years`, `basin`, `injection`, `bank` (thousand m3 a season).
    #[func]
    fn recharge_history(&self, unit: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((game, _)) = game_runtime(self) else {
            return d;
        };
        if unit < 0 || unit as usize >= game.package().units() {
            return d;
        }
        let h = crate::recharge_view::history(game, unit as usize);
        let col = |k: usize| -> PackedFloat64Array { h.iter().map(|x| x.1[k]).collect() };
        let years: PackedFloat64Array = h.iter().map(|x| x.0).collect();
        d.set("years", &years);
        d.set("basin", &col(0));
        d.set("injection", &col(1));
        d.set("bank", &col(2));
        d
    }

    /// Water surfaces: array of `{unit, x, z, y (world height), radius (cells)}`.
    #[func]
    fn lake_surfaces(&self) -> VarArray {
        let mut out = VarArray::new();
        let Some((game, rt)) = game_runtime(self) else {
            return out;
        };
        let cell_m = f64::from(rt.terrain.cell_m);
        for (unit, body) in game.basin().river.waterbodies.iter().enumerate() {
            let Some(body) = body else { continue };
            if let Some(s) = lakes::surface(&rt.grid, unit, body.reference_area_m2(), cell_m) {
                let mut e = VarDictionary::new();
                e.set("unit", unit as i64);
                e.set("x", f64::from(s.centre[0]));
                e.set("z", f64::from(s.centre[1]));
                e.set("y", f64::from(rt.terrain.world_height(s.elevation_m)));
                e.set("radius", f64::from(s.radius_cells));
                out.push(&e.to_variant());
            }
        }
        out
    }

    /// Glacier ice per display cell (0 to 1, row-major like the view frame), from the ice area of
    /// every unit in the current model state (`views::ice`); empty without glaciers.
    #[func]
    fn ice_cover(&self) -> PackedFloat32Array {
        let Some((game, rt)) = game_runtime(self) else {
            return PackedFloat32Array::new();
        };
        let glaciers = game
            .landscape
            .as_ref()
            .map(|l| l.glacier_units(game.basin()))
            .unwrap_or_default();
        if glaciers.is_empty() {
            return PackedFloat32Array::new();
        }
        let reaches = &game.package().reaches;
        let mut ice = vec![0.0; reaches.len()];
        for (u, km2, _) in glaciers {
            if u < ice.len() {
                ice[u] = km2;
            }
        }
        let area: Vec<f64> = reaches.iter().map(|r| r.area_km2).collect();
        views::ice::ice_cover(&rt.grid, &ice, &area)
            .into_iter()
            .collect()
    }

    /// What every knowledge node gives the player (`research_info.rs`): dictionary by node id of
    /// `{tier_name, unlocks: [{kind (station, view, feature, band), text, subject, level}], prereq,
    /// prereq_any}`
    /// (prerequisite node ids).
    #[func]
    fn research_info(&self) -> VarDictionary {
        let mut out = VarDictionary::new();
        let Some((game, rt)) = game_runtime(self) else {
            return out;
        };
        let k = &game.knowledge;
        for info in crate::research_info::node_infos(&k.tree, &k.network.types, &rt.table) {
            let Some(node) = k.tree.node(&info.id) else {
                continue;
            };
            let mut d = VarDictionary::new();
            d.set("tier_name", info.tier_name.as_str());
            let unlocks: VarArray = info
                .unlocks
                .iter()
                .map(|u| {
                    let mut e = VarDictionary::new();
                    e.set("kind", u.kind);
                    e.set("text", u.text.as_str());
                    e.set("subject", u.subject.as_str());
                    e.set("level", i64::from(u.level));
                    e.to_variant()
                })
                .collect();
            d.set("unlocks", &unlocks);
            let ids = |v: &[String]| v.iter().map(GString::from).collect::<PackedStringArray>();
            d.set("prereq", &ids(&node.prereq));
            d.set("prereq_any", &ids(&node.prereq_any));
            out.set(info.id.as_str(), &d);
        }
        out
    }

    /// Stations of the monitoring network: array of `{id, type, name, unit (-1 for the
    /// basin), failed, x, y, z (world position, zero for wide-area stations)}`.
    #[func]
    fn stations(&self) -> VarArray {
        let mut out = VarArray::new();
        let Some((game, rt)) = game_runtime(self) else {
            return out;
        };
        let k = &game.knowledge;
        for s in k.network.open() {
            let mut e = VarDictionary::new();
            e.set("id", s.id as i64);
            e.set("type", s.type_id.as_str());
            e.set(
                "name",
                k.network
                    .types
                    .get(&s.type_id)
                    .map_or("", |t| t.name.as_str()),
            );
            e.set("failed", s.failed);
            match s.location {
                Location::Unit(u) => {
                    let c = rt.grid.centroid(u);
                    let ground = rt.terrain.height_at(c[0], c[1]);
                    e.set("unit", u as i64);
                    e.set("x", f64::from(c[0]));
                    e.set("y", f64::from(ground));
                    e.set("z", f64::from(c[1]));
                }
                Location::Basin => {
                    e.set("unit", -1);
                    e.set("x", 0.0);
                    e.set("y", 0.0);
                    e.set("z", 0.0);
                }
            }
            out.push(&e.to_variant());
        }
        out
    }

    /// Epidemic markers of the health view: `{unit, x, y, z}` (world position of the unit
    /// centre) for every unit whose known cholera figure reaches the declaration threshold
    /// (`health_view::markers`, fog of knowledge). Empty while the view is locked.
    #[func]
    fn health_markers(&self) -> VarArray {
        let mut out = VarArray::new();
        let Some((game, rt)) = game_runtime(self) else {
            return out;
        };
        let Some(view) = rt.table.view(crate::health_view::VIEW) else {
            return out;
        };
        let k = &game.knowledge;
        let level = view
            .resolve(
                k.owned(),
                &k.station_types_present(),
                &k.tree,
                &k.network.types,
            )
            .level;
        if level == 0 {
            return out;
        }
        for u in crate::health_view::markers(game, level) {
            let c = rt.grid.centroid(u);
            if !c[0].is_finite() {
                continue;
            }
            let mut e = VarDictionary::new();
            e.set("unit", u as i64);
            e.set("x", f64::from(c[0]));
            e.set("y", f64::from(rt.terrain.height_at(c[0], c[1])));
            e.set("z", f64::from(c[1]));
            out.push(&e.to_variant());
        }
        out
    }

    /// Symbols of the Hydropower view: per plant the unit, the position on the map (the lowest
    /// display cell of the unit, where its river leaves it), the capacity in MW, the class of
    /// `hydro_views::class_of` (0 run of river, 1 storage, 2 residual flow low, 3 peaking poor, 4
    /// not yet running, 5 wind park, 6 solar park) and the name. Empty outside the view's data.
    #[func]
    fn hydro_markers(&self) -> VarArray {
        let mut out = VarArray::new();
        let Some((game, rt)) = game_runtime(self) else {
            return out;
        };
        let mut lowest: std::collections::BTreeMap<usize, (f32, usize)> = Default::default();
        for (i, &u) in rt.grid.unit.iter().enumerate() {
            if u == crate::package::NO_UNIT {
                continue;
            }
            let e = rt.grid.elevation_m[i];
            let entry = lowest.entry(usize::from(u)).or_insert((f32::INFINITY, i));
            if e < entry.0 {
                *entry = (e, i);
            }
        }
        for (unit, mw, class, name) in crate::hydro_views::markers(game) {
            let Some(&(_, cell)) = lowest.get(&unit) else {
                continue;
            };
            let (x, z) = (
                (cell % rt.grid.width) as f32 + 0.5,
                (cell / rt.grid.width) as f32 + 0.5,
            );
            let mut e = VarDictionary::new();
            e.set("unit", unit as i64);
            e.set("x", f64::from(x));
            e.set("y", f64::from(rt.terrain.height_at(x, z)));
            e.set("z", f64::from(z));
            e.set("mw", mw);
            e.set("class", class as i64);
            e.set("name", name.as_str());
            out.push(&e.to_variant());
        }
        out
    }

    /// Ids of the owned knowledge nodes.
    #[func]
    fn owned_nodes(&self) -> PackedStringArray {
        self.game
            .as_ref()
            .map(|g| {
                g.knowledge
                    .owned_nodes()
                    .iter()
                    .map(GString::from)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Grants a knowledge node (no prerequisite or cost check). Returns an error text or
    /// an empty string.
    #[func]
    fn grant_node(&mut self, id: GString) -> GString {
        let Some(g) = self.game.as_mut() else {
            return "no game loaded".into();
        };
        match g.knowledge.grant_node(&id.to_string()) {
            Ok(()) => GString::new(),
            Err(e) => GString::from(&e),
        }
    }

    /// Places a station of `type_id` at `unit` (-1 for wide-area types at the basin).
    /// Returns an error text or an empty string.
    #[func]
    fn add_station(&mut self, type_id: GString, unit: i64) -> GString {
        let Some(g) = self.game.as_mut() else {
            return "no game loaded".into();
        };
        let location = if unit < 0 {
            Location::Basin
        } else {
            Location::Unit(unit as usize)
        };
        match g
            .knowledge
            .add_station(&type_id.to_string(), location, None)
        {
            Ok(_) => GString::new(),
            Err(e) => GString::from(&e),
        }
    }
}
