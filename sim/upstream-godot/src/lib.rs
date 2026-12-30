//! Godot 4 GDExtension of Upstream.
//!
//! A thin adapter: the plain-Rust modules ([`calendar`], [`package`], [`export`], [`game`],
//! [`terrain`])
//! hold all logic and contain no Godot types; this file only exposes them to GDScript as
//! the classes `UpstreamSim` (season loop) and `UpstreamTerrain` (map meshes). All
//! hydrology stays in the `upstream-sim` crate.

pub mod actions;
pub mod actions_api;
mod analysis_api;
pub mod avalanche_game;
mod avalanche_outlines;
mod avalanche_view_api;
pub mod borders;
pub mod calendar;
pub mod climate_api;
pub mod climate_export;
pub mod climate_game;
pub mod compute;
mod ecology_api;
pub mod ecology_game;
pub mod ecology_views;
mod economy2_api;
mod economy2_trade_api;
mod economy2_view_api;
mod elections_api;
mod energy_api;
pub mod explain;
mod explain_api;
pub mod export;
pub mod feature_classes;
pub mod flood_cache;
pub mod floodplain_views;
mod food_api;
pub mod game;
pub mod geology;
mod hazard_api;
mod health_api;
pub mod health_view;
pub mod hydro;
pub mod hydro_views;
pub mod knowledge_state;
pub mod land_levers_view;
pub mod landscape;
pub mod landscape_actions;
mod landscape_api;
pub mod landscape_export;
pub mod landscape_views;
mod language_api;
mod levers_api;
pub mod licence;
mod licence_api;
pub mod load_progress;
mod load_thread;
mod market_api;
mod market_news_api;
mod modes_api;
mod news_api;
mod news_items_api;
pub mod outages;
pub mod ownership;
pub mod package;
mod package_api;
pub mod package_manifest;
mod politics_api;
pub mod population_path;
pub mod power;
pub mod power_parks;
pub mod power_regions;
pub mod preview_base;
pub mod preview_weather;
pub mod recharge_view;
pub mod research_info;
pub mod save;
mod save_api;
pub mod sediment_view;
pub mod sites;
mod sites_api;
pub mod sites_export;
pub mod sites_history;
pub mod small_supply;
pub mod start;
pub mod subdaily_game;
pub mod supply_quality;
pub mod terrain;
mod ticket_api;
mod ticket_history_api;
pub mod time;
mod transport_api;
mod travel_api;
mod trial_api;
pub mod views;
mod views_godot;
mod voters_api;
pub mod water;
mod weather_api;
pub mod weather_links;
pub mod weather_map;
mod wetland_api;
pub mod wetland_views;
pub mod works_water;

use std::path::Path;

use godot::classes::{ArrayMesh, mesh::ArrayType, mesh::PrimitiveType};
use godot::prelude::*;

use crate::{
    game::{Game, SeasonReport},
    terrain::{MeshData, Terrain},
};

struct UpstreamExtension;

#[gdextension]
unsafe impl ExtensionLibrary for UpstreamExtension {}

fn floats(values: impl IntoIterator<Item = f64>) -> PackedFloat32Array {
    values.into_iter().map(|v| v as f32).collect()
}

/// The season loop of the distributed basin.
#[derive(GodotClass)]
#[class(base=RefCounted, init)]
struct UpstreamSim {
    game: Option<Game>,
    last: Option<SeasonReport>,
    params_source: String,
    /// Map views and display grid of the loaded package (see `views_godot`).
    views: Option<views_godot::Runtime>,
    /// A load running on a worker thread (`start_load`).
    job: Option<load_thread::LoadJob>,
    base: Base<RefCounted>,
}

/// Progress of a threaded load for the loading screen: `stage` (id), `stage_index` and
/// `stage_count`, `label` (words for the stage), `detail`, `fraction` (0 to 1, never falling),
/// `elapsed_s`, `finished` (the thread has ended: call `finish_load`), and `stage_seconds`
/// (label to seconds of every finished stage).
pub(crate) fn progress_dict(
    snapshot: Option<load_progress::Snapshot>,
    finished: bool,
) -> VarDictionary {
    let mut d = VarDictionary::new();
    let s = snapshot.unwrap_or(load_progress::Snapshot {
        stage: load_progress::Stage::Reading,
        detail: String::new(),
        fraction: 0.0,
        elapsed_s: 0.0,
        stage_seconds: Vec::new(),
    });
    d.set("stage", format!("{:?}", s.stage).to_lowercase().as_str());
    d.set("stage_index", s.stage.index() as i64);
    d.set("stage_count", load_progress::Stage::ALL.len() as i64);
    d.set("label", s.stage.label());
    d.set("detail", s.detail.as_str());
    d.set("fraction", s.fraction);
    d.set("elapsed_s", s.elapsed_s);
    d.set("finished", finished);
    let mut secs = VarDictionary::new();
    for (stage, t) in &s.stage_seconds {
        secs.set(stage.label(), *t);
    }
    d.set("stage_seconds", &secs);
    let labels: PackedStringArray = load_progress::Stage::ALL
        .iter()
        .map(|s| GString::from(s.label()))
        .collect();
    d.set("labels", &labels);
    // The path the load chose (`compute::Compute::label`), "" before.
    d.set("compute", compute::current_label().as_str());
    d
}

impl UpstreamSim {
    /// Installs a loaded package (the game part; the campaign goes to `UpstreamActions`).
    fn install(&mut self, result: Result<load_thread::Loaded, String>) -> GString {
        match result {
            Ok(loaded) => {
                self.params_source = loaded.params_source;
                self.views = Some(loaded.views);
                self.game = Some(loaded.game);
                self.last = None;
                GString::new()
            }
            Err(message) => GString::from(&message),
        }
    }

    /// Area-weighted mean of a per-unit quantity.
    fn weighted(&self, value: impl Fn(usize) -> f64) -> f64 {
        let Some(g) = &self.game else { return 0.0 };
        let reaches = &g.package().reaches;
        let area: f64 = reaches.iter().map(|r| r.area_km2).sum();
        reaches
            .iter()
            .enumerate()
            .map(|(u, r)| r.area_km2 * value(u))
            .sum::<f64>()
            / area
    }
}

#[godot_api]
impl UpstreamSim {
    /// Fingerprint of the Rust sources this library was built from (see `build.rs`); the
    /// front end compares it with the checkout to detect a stale `frontend/bin/` library.
    #[func]
    fn source_fingerprint(&self) -> GString {
        env!("UPSTREAM_SOURCE_FINGERPRINT").into()
    }

    /// Loads the package in `dir` and runs the spin-up. Returns an empty string on
    /// success, else the error.
    #[func]
    fn load(&mut self, dir: GString) -> GString {
        let spec = load_thread::LoadSpec {
            dir: dir.to_string().into(),
            campaign: None,
            regions_dir: None,
            save: None,
        };
        let result = load_thread::load(&spec, &load_progress::Progress::none());
        self.install(result)
    }

    /// Starts loading the package in `dir` on a worker thread (as `load`); poll
    /// `load_progress()` every frame and call `finish_load()` once it reports `finished`.
    /// `regions_dir` ("" for none) gives the flood rules of the Floodplains view. Returns an empty
    /// string, or why the thread could not start.
    #[func]
    fn start_load(&mut self, dir: GString, regions_dir: GString) -> GString {
        let regions = regions_dir.to_string();
        let spec = load_thread::LoadSpec {
            dir: dir.to_string().into(),
            campaign: None,
            regions_dir: (!regions.is_empty()).then(|| regions.into()),
            save: None,
        };
        match load_thread::LoadJob::start(spec) {
            Ok(job) => {
                self.job = Some(job);
                GString::new()
            }
            Err(e) => GString::from(&e),
        }
    }

    /// Progress of the load started with `start_load` (see `progress_dict`).
    #[func]
    fn load_progress(&self) -> VarDictionary {
        match &self.job {
            Some(job) => progress_dict(job.snapshot(), job.is_finished()),
            None => progress_dict(None, true),
        }
    }

    /// Waits for the load of `start_load` and installs it; returns "" or the error.
    #[func]
    fn finish_load(&mut self) -> GString {
        match self.job.take() {
            Some(job) => {
                let result = job.join();
                self.install(result)
            }
            None => GString::from("no load was started"),
        }
    }

    #[func]
    fn is_loaded(&self) -> bool {
        self.game.is_some()
    }

    /// Where the parameters came from.
    #[func]
    fn params_source(&self) -> GString {
        GString::from(&self.params_source)
    }

    /// Name of the PET method (the same for every unit).
    #[func]
    fn pet_method(&self) -> GString {
        GString::from("Penman-Monteith")
    }

    /// Whether the model has karst springs (the spring layer has data).
    #[func]
    fn has_karst(&self) -> bool {
        self.game
            .as_ref()
            .is_some_and(|g| g.basin().karst.is_some())
    }

    /// Whether the model has an aquifer (groundwater head available).
    #[func]
    fn has_groundwater(&self) -> bool {
        self.game
            .as_ref()
            .is_some_and(|g| g.basin().aquifer.is_some())
    }

    /// Number of unit catchments.
    #[func]
    fn unit_count(&self) -> i64 {
        self.game.as_ref().map_or(0, |g| g.package().units() as i64)
    }

    /// Neighbour id of every unit from the package's `owners.csv` ("" for the player's units;
    /// empty array without the file). `UpstreamActions.unit_owners` gives the display names.
    #[func]
    fn unit_owner_ids(&self) -> PackedStringArray {
        self.game
            .as_ref()
            .and_then(|g| g.package().owners.as_ref())
            .map_or_else(PackedStringArray::new, |o| {
                o.neighbour
                    .iter()
                    .map(|n| GString::from(n.as_deref().unwrap_or("")))
                    .collect()
            })
    }

    /// Area of the player's own units, km2 (the whole basin without `owners.csv`).
    #[func]
    fn own_area_km2(&self) -> f64 {
        self.game.as_ref().map_or(0.0, |g| {
            let p = g.package();
            p.reaches
                .iter()
                .enumerate()
                .filter(|(u, _)| {
                    p.owners
                        .as_ref()
                        .is_none_or(|o| o.neighbour.get(*u).is_none_or(Option::is_none))
                })
                .map(|(_, r)| r.area_km2)
                .sum()
        })
    }

    /// Index of the unit at the outlet (the gauge).
    #[func]
    fn outlet_unit(&self) -> i64 {
        self.game.as_ref().map_or(-1, |g| g.package().outlet as i64)
    }

    /// Total basin area, km2.
    #[func]
    fn area_km2(&self) -> f64 {
        self.game.as_ref().map_or(0.0, |g| g.package().area_km2())
    }

    /// Area of each unit, km2.
    #[func]
    fn unit_area_km2(&self) -> PackedFloat32Array {
        floats(
            self.game
                .iter()
                .flat_map(|g| g.package().reaches.iter().map(|r| r.area_km2)),
        )
    }

    /// Result of the spin-up: `cycles`, `converged`, `storage` (active storage at the
    /// campaign start, mm), `last_change` (change of the active storage over the last
    /// compared cycle, mm), `steady_starts` (times the aquifer heads were set to a steady
    /// state).
    #[func]
    fn spinup(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        if let Some(g) = &self.game {
            let s = g.spinup();
            d.set("cycles", s.cycles as i64);
            d.set("converged", s.converged);
            d.set("storage", s.storage_mm);
            d.set("last_change", s.last_change_mm);
            d.set("steady_starts", s.steady_starts as i64);
        }
        d
    }

    /// Where the game computes (`compute.rs`): `label` ("Computing on the CPU", with the previews on
    /// a GPU "Computing on the CPU, previews on <adapter>"), `gpu` (bool: the previews),
    /// `adapter`, `members` (of the preview ensembles), `reason`,
    /// `setting` (in force: auto, cpu, gpu) and `saved` (the setting for the next start).
    #[func]
    fn compute_info(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let c = self
            .game
            .as_ref()
            .map(|g| g.compute.clone())
            .unwrap_or_default();
        d.set("label", c.label().as_str());
        d.set("gpu", c.is_gpu());
        d.set("adapter", c.adapter.as_str());
        d.set("members", c.members as i64);
        d.set("reason", c.reason.as_str());
        d.set("setting", c.setting.id());
        d.set("saved", compute::saved_setting().id());
        d.set(
            "environment",
            std::env::var("UPSTREAM_COMPUTE")
                .unwrap_or_default()
                .as_str(),
        );
        d
    }

    /// Saves the computing path for the next start: "auto", "cpu" or "gpu"; false for another
    /// word.
    #[func]
    fn set_compute_setting(&self, setting: GString) -> bool {
        match compute::Setting::parse(&setting.to_string()) {
            Some(s) => {
                compute::save_setting(s);
                true
            }
            None => false,
        }
    }

    /// Advances one meteorological season. Returns false when the data end.
    #[func]
    fn advance_season(&mut self) -> bool {
        let Some(game) = self.game.as_mut() else {
            return false;
        };
        match game.advance_season() {
            Some(report) => {
                self.last = Some(report);
                true
            }
            None => false,
        }
    }

    /// Whether another full season can be simulated.
    #[func]
    fn can_advance(&self) -> bool {
        self.game.as_ref().is_some_and(Game::has_full_season)
    }

    /// Date of the first day of the next season, `YYYY-MM-DD`.
    #[func]
    fn current_date(&self) -> GString {
        self.game
            .as_ref()
            .and_then(Game::current_date)
            .map(|d| GString::from(&d.to_string()))
            .unwrap_or_default()
    }

    /// Name of the upcoming season, e.g. `Spring`.
    #[func]
    fn current_season(&self) -> GString {
        self.game
            .as_ref()
            .and_then(Game::current_date)
            .map(|d| GString::from(d.season().name()))
            .unwrap_or_default()
    }

    /// Label year of the upcoming season.
    #[func]
    fn current_year(&self) -> i64 {
        self.game
            .as_ref()
            .and_then(Game::current_date)
            .map_or(0, |d| i64::from(d.season_year()))
    }

    /// Whether a season has been simulated since loading.
    #[func]
    fn has_report(&self) -> bool {
        self.last.is_some()
    }

    /// Totals of the last simulated season (mm over the basin unless noted), or an empty
    /// dictionary.
    ///
    /// Keys: `season`, `code`, `year`, `start`, `end`, `days`, `precipitation`, `rain`,
    /// `snowfall`, `melt`, `recharge` (percolation to the groundwater and karst),
    /// `evapotranspiration`, `generated_runoff` (before routing), `discharge` (outlet,
    /// as depth), `observed_discharge` (as depth, scaled to the full season, NaN if no
    /// observation), `observed_days`, `storage_start`, `storage_end`, `balance_error`,
    /// `mean_discharge` and `mean_observed` (m3/s).
    #[func]
    fn last_season(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(r) = &self.last else {
            return d;
        };
        d.set("season", r.season.name());
        d.set("code", r.season.code());
        d.set("year", i64::from(r.year));
        d.set("start", r.start.to_string());
        d.set("end", r.end.to_string());
        d.set("days", r.days as i64);
        d.set("precipitation", r.precipitation_mm);
        d.set("rain", r.rain_mm);
        d.set("snowfall", r.snowfall_mm);
        d.set("melt", r.melt_mm);
        d.set("recharge", r.recharge_mm);
        d.set("evapotranspiration", r.evapotranspiration_mm);
        d.set("generated_runoff", r.generated_runoff_mm);
        d.set("discharge", r.discharge_mm);
        d.set("observed_discharge", r.observed_complete_mm());
        d.set("observed_days", r.observed_days as i64);
        d.set("storage_start", r.storage_start_mm);
        d.set("storage_end", r.storage_end_mm);
        d.set("balance_error", r.balance_error_mm());
        d.set("mean_discharge", r.mean_discharge_m3s());
        d.set("mean_observed", r.mean_observed_m3s());
        d
    }

    /// Daily simulated discharge at the outlet in the last season, m3/s.
    #[func]
    fn daily_discharge(&self) -> PackedFloat32Array {
        floats(
            self.last
                .iter()
                .flat_map(|r| r.daily_discharge_m3s.iter().copied()),
        )
    }

    /// Daily observed discharge at the outlet in the last season, m3/s (NaN where missing).
    #[func]
    fn daily_observed(&self) -> PackedFloat32Array {
        floats(
            self.last
                .iter()
                .flat_map(|r| r.daily_observed_m3s.iter().copied()),
        )
    }

    /// Season mean outflow of every unit's river reach in the last season, m3/s. Before
    /// the first season it is the outflow of the spun-up model on the last day before
    /// the campaign start.
    #[func]
    fn unit_outflow(&self) -> PackedFloat32Array {
        match (&self.last, &self.game) {
            (Some(r), _) => floats(r.unit_outflow_m3s.iter().copied()),
            (None, Some(g)) => floats(g.start_outflow_m3s().iter().copied()),
            (None, None) => PackedFloat32Array::new(),
        }
    }

    /// Season mean karst spring discharge of every unit in the last season, m3/s (zero
    /// without karst); before the first season the value of the last spin-up day.
    #[func]
    fn unit_spring(&self) -> PackedFloat32Array {
        match (&self.last, &self.game) {
            (Some(r), _) => floats(r.unit_spring_m3s.iter().copied()),
            (None, Some(g)) => floats(g.start_spring_m3s().iter().copied()),
            (None, None) => PackedFloat32Array::new(),
        }
    }

    /// Snow water equivalent of each unit, mm.
    #[func]
    fn unit_snow(&self) -> PackedFloat32Array {
        floats(
            self.game
                .iter()
                .flat_map(|g| g.basin().columns.iter().map(|s| s.snow)),
        )
    }

    /// Soil moisture of each unit (both layers of a layered soil), mm.
    #[func]
    fn unit_soil(&self) -> PackedFloat32Array {
        floats(
            self.game
                .iter()
                .flat_map(|g| g.basin().columns.iter().map(|s| s.soil_total())),
        )
    }

    /// Topsoil moisture of each unit, mm (the whole soil when the package has a single store).
    #[func]
    fn unit_topsoil(&self) -> PackedFloat32Array {
        floats(
            self.game
                .iter()
                .flat_map(|g| g.basin().columns.iter().map(|s| s.soil)),
        )
    }

    /// Subsoil moisture of each unit, mm (0 when the package has a single soil store).
    #[func]
    fn unit_subsoil(&self) -> PackedFloat32Array {
        floats(
            self.game
                .iter()
                .flat_map(|g| g.basin().columns.iter().map(|s| s.subsoil)),
        )
    }

    /// Groundwater head of each unit above its drain level, m (empty without aquifer).
    #[func]
    fn unit_head(&self) -> PackedFloat32Array {
        floats(self.game.iter().flat_map(|g| {
            g.basin()
                .aquifer
                .iter()
                .flat_map(|a| a.head.iter().zip(&a.cells).map(|(h, c)| h - c.drain_m))
        }))
    }

    /// Field capacity of the soil store, mm.
    #[func]
    fn field_capacity(&self) -> f64 {
        self.game
            .as_ref()
            .map_or(0.0, |g| g.basin().params.land.field_capacity)
    }

    /// Area-weighted snow water equivalent, mm.
    #[func]
    fn catchment_snow(&self) -> f64 {
        self.weighted(|u| {
            self.game
                .as_ref()
                .map_or(0.0, |g| g.basin().columns[u].snow)
        })
    }

    /// Area-weighted soil moisture, mm.
    #[func]
    fn catchment_soil(&self) -> f64 {
        self.weighted(|u| {
            self.game
                .as_ref()
                .map_or(0.0, |g| g.basin().columns[u].soil_total())
        })
    }

    /// Area-weighted groundwater head above the drain level, m (0 without aquifer).
    #[func]
    fn catchment_head(&self) -> f64 {
        self.weighted(|u| {
            self.game
                .as_ref()
                .and_then(|g| g.basin().aquifer.as_ref())
                .map_or(0.0, |a| a.head[u] - a.cells[u].drain_m)
        })
    }

    /// Total stored water (land, rivers, aquifer), mm over the basin.
    #[func]
    fn storage(&self) -> f64 {
        self.game.as_ref().map_or(0.0, Game::storage_mm)
    }
}

fn arrays_of(mesh: &MeshData) -> VarArray {
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    let positions: PackedVector3Array = mesh
        .positions
        .iter()
        .map(|p| Vector3::new(p[0], p[1], p[2]))
        .collect();
    let normals: PackedVector3Array = mesh
        .normals
        .iter()
        .map(|p| Vector3::new(p[0], p[1], p[2]))
        .collect();
    let colors: PackedColorArray = mesh
        .colors
        .iter()
        .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]))
        .collect();
    let uvs: PackedVector2Array = mesh.uvs.iter().map(|u| Vector2::new(u[0], u[1])).collect();
    arrays.set(ArrayType::VERTEX.ord() as usize, &positions.to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &normals.to_variant());
    arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
    arrays.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
    if mesh.uv2s.len() == mesh.positions.len() {
        let uv2s: PackedVector2Array = mesh.uv2s.iter().map(|u| Vector2::new(u[0], u[1])).collect();
        arrays.set(ArrayType::TEX_UV2.ord() as usize, &uv2s.to_variant());
    }
    arrays
}

pub(crate) fn mesh_of(data: &MeshData) -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    if !data.positions.is_empty() {
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays_of(data));
    }
    mesh
}

/// The terrain package and the meshes built from it.
#[derive(GodotClass)]
#[class(base=RefCounted, init)]
struct UpstreamTerrain {
    terrain: Option<Terrain>,
    base: Base<RefCounted>,
}

#[godot_api]
impl UpstreamTerrain {
    /// Loads the terrain package in `dir`. Returns an empty string on success.
    #[func]
    fn load(&mut self, dir: GString) -> GString {
        // A release build shows no map without a licence key (licence.rs).
        if let Err(message) = licence::gate(upstream_licence::today()) {
            return GString::from(&message);
        }
        match Terrain::load(Path::new(&dir.to_string())) {
            Ok(t) => {
                self.terrain = Some(t);
                GString::new()
            }
            Err(message) => GString::from(&message),
        }
    }

    /// Sets the vertical exaggeration (default 2) before building meshes.
    #[func]
    fn set_exaggeration(&mut self, exaggeration: f64) {
        if let Some(t) = self.terrain.as_mut() {
            t.set_exaggeration(exaggeration as f32);
        }
    }

    /// Flat-shaded terrain mesh. Vertex colour is the band colour; `UV.x` is the band
    /// index (-1 outside the catchment), `UV.y` is 1 inside, 0 outside, and `UV2.x` is the
    /// unit catchment (-1 outside).
    #[func]
    fn terrain_mesh(&self) -> Option<Gd<ArrayMesh>> {
        self.terrain.as_ref().map(|t| mesh_of(&t.terrain_mesh()))
    }

    /// Catchment outline ribbons.
    #[func]
    fn outline_mesh(&self, width: f64, lift: f64) -> Option<Gd<ArrayMesh>> {
        self.terrain
            .as_ref()
            .map(|t| mesh_of(&t.outline_mesh(width as f32, lift as f32)))
    }

    /// River ribbons: `NORMAL.xz` is the sideways unit direction, `UV.x` the side
    /// (-1 or 1), `UV.y` the upstream area in km2 and `UV2.x` the unit catchment.
    #[func]
    fn river_mesh(&self, lift: f64) -> Option<Gd<ArrayMesh>> {
        self.terrain
            .as_ref()
            .map(|t| mesh_of(&t.river_mesh(lift as f32)))
    }

    /// National borders of the package (`borders.json`, `borders.rs`): one dictionary per line
    /// with `kind` ("national" for the player's border, "foreign" between two neighbours),
    /// `countries` (ISO 3166 alpha-3) and `points` (display-grid cells, x east, y south). Empty
    /// for a package without borders or a catchment map that no border crosses.
    #[func]
    fn border_lines(&self) -> VarArray {
        let Some(t) = &self.terrain else {
            return VarArray::new();
        };
        t.borders
            .lines
            .iter()
            .map(|line| {
                let mut d = VarDictionary::new();
                let kind = match line.kind {
                    borders::BorderKind::National => "national",
                    borders::BorderKind::Foreign => "foreign",
                };
                d.set("kind", kind);
                let countries: PackedStringArray =
                    line.countries.iter().map(GString::from).collect();
                d.set("countries", &countries);
                let points: PackedVector2Array = line
                    .points
                    .iter()
                    .map(|p| Vector2::new(p[0], p[1]))
                    .collect();
                d.set("points", &points);
                d.to_variant()
            })
            .collect()
    }

    /// Sources and licences of the borders (for the About window).
    #[func]
    fn border_sources(&self) -> PackedStringArray {
        self.terrain
            .as_ref()
            .map_or_else(PackedStringArray::new, |t| {
                t.borders.sources.iter().map(GString::from).collect()
            })
    }

    /// Distance field of the borders for the terrain shader (`Borders::distance_field`):
    /// `width` and `height` in texels (`texels_per_cell` per display cell along each axis) and
    /// `data`, little-endian float32 pairs per texel, row by row from the north (the layout of
    /// `Image.FORMAT_RGF`): distance in cells to the nearest national and foreign border, at
    /// most `max_cells`. Empty for a package without borders.
    #[func]
    fn border_field(&self, texels_per_cell: i64, max_cells: f64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(t) = &self.terrain else {
            return d;
        };
        if t.borders.lines.is_empty() {
            return d;
        }
        let k = texels_per_cell.clamp(1, 16) as usize;
        let field = t
            .borders
            .distance_field(t.width, t.height, k, max_cells as f32);
        let bytes: PackedByteArray = field
            .iter()
            .flat_map(|texel| {
                let [a, b] = texel.map(f32::to_le_bytes);
                a.into_iter().chain(b)
            })
            .collect();
        d.set("width", (t.width * k) as i64);
        d.set("height", (t.height * k) as i64);
        d.set("data", &bytes);
        d
    }

    /// Where the grid lies on the ground: `crs` ("EPSG:3035", "" when unknown), `x` and `y` of its upper-left corner
    /// in km and `level`, the lowest height of the map in world units.
    #[func]
    fn georeference(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        if let Some(t) = &self.terrain {
            d.set("crs", &GString::from(&t.crs));
            d.set("x", t.origin[0] / 1000.0);
            d.set("y", t.origin[1] / 1000.0);
            d.set("level", t.lowest());
        }
        d
    }

    /// Height of the land in world units at a grid position (cells), as the mesh draws it.
    #[func]
    fn height_at(&self, x: f64, z: f64) -> f64 {
        self.terrain
            .as_ref()
            .map_or(0.0, |t| f64::from(t.height_at(x as f32, z as f32)))
    }

    /// The player's country (ISO 3166 alpha-3) of `borders.json`, "" when the package names none.
    #[func]
    fn border_player(&self) -> GString {
        self.terrain
            .as_ref()
            .map_or_else(GString::new, |t| GString::from(&t.borders.player))
    }

    /// Share to which the land outside the catchment has dissolved into the sheet around the map, one float per
    /// cell corner ((width + 1) x (height + 1), from the north row; `Terrain::margin_fade`).
    #[func]
    fn margin_fade(&self) -> PackedFloat32Array {
        self.terrain
            .as_ref()
            .map_or_else(PackedFloat32Array::new, |t| {
                t.margin_fade().into_iter().collect()
            })
    }

    /// Grid size in cells.
    #[func]
    fn grid_size(&self) -> Vector2i {
        self.terrain.as_ref().map_or(Vector2i::ZERO, |t| {
            Vector2i::new(t.width as i32, t.height as i32)
        })
    }

    /// Cell edge length, m (one world unit).
    #[func]
    fn cell_m(&self) -> f64 {
        self.terrain.as_ref().map_or(0.0, |t| f64::from(t.cell_m))
    }

    /// Number of elevation bands in the table.
    #[func]
    fn band_count(&self) -> i64 {
        self.terrain.as_ref().map_or(0, |t| t.band_count() as i64)
    }

    /// Catchment area, km2.
    #[func]
    fn area_km2(&self) -> f64 {
        self.terrain
            .as_ref()
            .map_or(0.0, |t| t.bands.iter().map(|b| b.area_km2).sum())
    }

    /// Lower and upper limit of each band, m, as `[lower0, upper0, lower1, ...]`.
    #[func]
    fn band_limits(&self) -> PackedFloat32Array {
        let Some(t) = &self.terrain else {
            return PackedFloat32Array::new();
        };
        let mut out = vec![0.0_f32; t.band_count() * 2];
        for b in &t.bands {
            out[b.index as usize * 2] = b.lower_m as f32;
            out[b.index as usize * 2 + 1] = b.upper_m as f32;
        }
        out.into_iter().collect()
    }

    /// Display colour of band `index`, as used by the terrain mesh.
    #[func]
    fn band_color(&self, index: i64) -> Color {
        let Some(t) = &self.terrain else {
            return Color::WHITE;
        };
        let c = terrain::band_color(t.band_t(index.clamp(0, 254) as u8));
        Color::from_rgb(c[0], c[1], c[2])
    }

    /// Largest river upstream area, km2.
    #[func]
    fn max_river_area_km2(&self) -> f64 {
        self.terrain
            .as_ref()
            .map_or(0.0, |t| f64::from(t.max_river_area_km2()))
    }

    /// World position of the catchment outlet.
    #[func]
    fn outlet_position(&self) -> Vector3 {
        self.terrain.as_ref().map_or(Vector3::ZERO, |t| {
            let p = t.outlet_world();
            Vector3::new(p[0], p[1], p[2])
        })
    }

    /// World position of the map centre at the mean catchment height.
    #[func]
    fn centre_position(&self) -> Vector3 {
        self.terrain.as_ref().map_or(Vector3::ZERO, |t| {
            let p = t.centre_world();
            Vector3::new(p[0], p[1], p[2])
        })
    }
}

#[cfg(test)]
mod fingerprint_tests {
    /// `build.rs` and `native.gd` leave `tests.rs` and `*_tests.rs` out of the fingerprint of the library, so every such
    /// file must belong to a module that only tests compile.
    #[test]
    fn test_files_are_left_out_of_the_library() {
        let sim = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap();
        let mut files = Vec::new();
        for name in [
            "upstream-godot",
            "upstream-sim",
            "upstream-game",
            "upstream-language",
        ] {
            let mut folders = vec![sim.join(name).join("src")];
            while let Some(folder) = folders.pop() {
                for entry in std::fs::read_dir(folder).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        folders.push(path);
                    } else if path.extension().is_some_and(|e| e == "rs") {
                        files.push(path);
                    }
                }
            }
        }
        let texts: Vec<String> = files
            .iter()
            .map(|f| std::fs::read_to_string(f).unwrap())
            .collect();
        let mut checked = 0;
        for file in &files {
            let stem = file.file_stem().unwrap().to_str().unwrap();
            if stem != "tests" && !stem.ends_with("_tests") {
                continue;
            }
            checked += 1;
            for text in &texts {
                let lines: Vec<&str> = text.lines().map(str::trim).collect();
                for (i, line) in lines.iter().enumerate() {
                    let name = line
                        .trim_start_matches("pub(crate) ")
                        .trim_start_matches("pub ");
                    if name != format!("mod {stem};") {
                        continue;
                    }
                    let above = lines[..i].iter().rev().take_while(|l| l.starts_with("#["));
                    assert!(
                        above.clone().any(|l| *l == "#[cfg(test)]"),
                        "mod {stem} without #[cfg(test)]"
                    );
                }
            }
        }
        assert!(checked > 30, "{checked} files");
    }
}
