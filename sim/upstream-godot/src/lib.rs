//! Godot 4 GDExtension of Upstream.
//!
//! A thin adapter: the plain-Rust modules ([`calendar`], [`input`], [`game`], [`terrain`])
//! hold all logic and contain no Godot types; this file only exposes them to GDScript as
//! the classes `UpstreamSim` (season loop) and `UpstreamTerrain` (map meshes). All
//! hydrology stays in the `upstream-sim` crate.

pub mod calendar;
pub mod game;
pub mod input;
pub mod terrain;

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

/// The season loop of one catchment.
#[derive(GodotClass)]
#[class(base=RefCounted, init)]
struct UpstreamSim {
    game: Option<Game>,
    last: Option<SeasonReport>,
    params_source: String,
    base: Base<RefCounted>,
}

#[godot_api]
impl UpstreamSim {
    /// Loads the input package in `dir` and runs the silent warm-up. `latitude_deg` is
    /// the catchment latitude for PET. Returns an empty string on success, else the error.
    #[func]
    fn load(&mut self, dir: GString, latitude_deg: f64) -> GString {
        let result = input::load(Path::new(&dir.to_string())).and_then(|input| {
            let source = input.params_source.clone();
            Game::new(input, latitude_deg, game::DEFAULT_WARMUP_YEARS).map(|g| (g, source))
        });
        match result {
            Ok((game, source)) => {
                self.params_source = source.unwrap_or_else(|| "default parameters".into());
                self.game = Some(game);
                self.last = None;
                GString::new()
            }
            Err(message) => GString::from(&message),
        }
    }

    #[func]
    fn is_loaded(&self) -> bool {
        self.game.is_some()
    }

    /// Where the land parameters came from.
    #[func]
    fn params_source(&self) -> GString {
        GString::from(&self.params_source)
    }

    /// Name of the PET method.
    #[func]
    fn pet_method(&self) -> GString {
        match self.game.as_ref().map(Game::pet_method) {
            Some(game::PetMethod::Hargreaves) => "Hargreaves-Samani".into(),
            None => GString::new(),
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

    /// Totals of the last simulated season (mm unless noted), or an empty dictionary.
    ///
    /// Keys: `season`, `code`, `year`, `start`, `end`, `days`, `precipitation`, `rain`,
    /// `snowfall`, `melt`, `evapotranspiration`, `runoff`, `observed_runoff` (scaled to
    /// the full season, NaN if no observation), `observed_days`.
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
        d.set("evapotranspiration", r.evapotranspiration_mm);
        d.set("runoff", r.runoff_mm);
        d.set("observed_runoff", r.observed_runoff_complete_mm());
        d.set("observed_days", r.observed_days as i64);
        d
    }

    /// Daily simulated runoff of the last season, mm per day.
    #[func]
    fn daily_runoff(&self) -> PackedFloat32Array {
        floats(
            self.last
                .iter()
                .flat_map(|r| r.daily_runoff_mm.iter().copied()),
        )
    }

    /// Daily observed runoff of the last season, mm per day (NaN where missing).
    #[func]
    fn daily_observed(&self) -> PackedFloat32Array {
        floats(
            self.last
                .iter()
                .flat_map(|r| r.daily_observed_mm.iter().copied()),
        )
    }

    /// Number of elevation bands.
    #[func]
    fn band_count(&self) -> i64 {
        self.game
            .as_ref()
            .map_or(0, |g| g.catchment().bands.len() as i64)
    }

    /// Area share of each band, 0 to 1.
    #[func]
    fn band_fraction(&self) -> PackedFloat32Array {
        floats(
            self.game
                .iter()
                .flat_map(|g| g.catchment().bands.iter().map(|b| b.fraction)),
        )
    }

    /// Snow water equivalent of each band, mm.
    #[func]
    fn band_snow(&self) -> PackedFloat32Array {
        floats(
            self.game
                .iter()
                .flat_map(|g| g.catchment().states.iter().map(|s| s.snow)),
        )
    }

    /// Soil moisture of each band, mm.
    #[func]
    fn band_soil(&self) -> PackedFloat32Array {
        floats(
            self.game
                .iter()
                .flat_map(|g| g.catchment().states.iter().map(|s| s.soil)),
        )
    }

    /// Field capacity of the soil store, mm.
    #[func]
    fn field_capacity(&self) -> f64 {
        self.game
            .as_ref()
            .map_or(0.0, |g| g.catchment().params.field_capacity)
    }

    /// Area-weighted snow water equivalent, mm.
    #[func]
    fn catchment_snow(&self) -> f64 {
        self.game.as_ref().map_or(0.0, |g| g.catchment().snow())
    }

    /// Area-weighted soil moisture, mm.
    #[func]
    fn catchment_soil(&self) -> f64 {
        self.game.as_ref().map_or(0.0, |g| {
            let c = g.catchment();
            c.bands
                .iter()
                .zip(&c.states)
                .map(|(b, s)| b.fraction * s.soil)
                .sum()
        })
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
    arrays
}

fn mesh_of(data: &MeshData) -> Gd<ArrayMesh> {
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
    /// index (-1 outside the catchment) and `UV.y` is 1 inside, 0 outside.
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
    /// (-1 or 1) and `UV.y` the upstream area in km2.
    #[func]
    fn river_mesh(&self, lift: f64) -> Option<Gd<ArrayMesh>> {
        self.terrain
            .as_ref()
            .map(|t| mesh_of(&t.river_mesh(lift as f32)))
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
