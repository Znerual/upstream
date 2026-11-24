//! GDScript access to the settlements and industrial sites (`UpstreamSites`): the tables, their
//! values by campaign year and the procedural meshes of `sites.rs`. The class holds its own
//! copy of the display terrain to put the models on the ground. It carries no game state:
//! what the player may see of a value is decided by the views (`views_godot.rs`).

use std::path::Path;

use godot::classes::ArrayMesh;
use godot::prelude::*;

use crate::{
    mesh_of,
    sites::{self, Kind, Sites},
    terrain::Terrain,
};

/// Settlements and industrial sites of the loaded package.
#[derive(GodotClass)]
#[class(base=RefCounted, init)]
struct UpstreamSites {
    terrain: Option<Terrain>,
    sites: Sites,
    base: Base<RefCounted>,
}

#[godot_api]
impl UpstreamSites {
    /// Loads the tables of the package in `dir`. Returns an empty string on success; a package
    /// without the tables gives empty layers.
    #[func]
    fn load(&mut self, dir: GString) -> GString {
        let dir = dir.to_string();
        let terrain = match Terrain::load(Path::new(&dir)) {
            Ok(t) => t,
            Err(e) => return GString::from(&e),
        };
        match Sites::load(Path::new(&dir)) {
            Ok(s) => {
                self.sites = s;
                self.terrain = Some(terrain);
                GString::new()
            }
            Err(e) => GString::from(&e),
        }
    }

    /// Number of settlements.
    #[func]
    fn settlement_count(&self) -> i64 {
        self.sites.settlements.len() as i64
    }

    /// Number of industrial sites (factories and wastewater plants).
    #[func]
    fn industry_count(&self) -> i64 {
        self.sites.industry.len() as i64
    }

    /// Campaign years of the population tables.
    #[func]
    fn years(&self) -> PackedInt32Array {
        self.sites.years.iter().copied().collect()
    }

    /// Settlement `i` in `year`: `index, id, name` (of the municipality), `main` (the largest
    /// settlement of its municipality; the others are its hamlets), `unit, x, y (ground height),
    /// z, population, demand_m3d` (public supply), `per_head_l` (public supply in litres per
    /// resident and day), `self_m3d` and `self_sigma_m3d` (household wells, an estimate),
    /// `total_m3d`, `self_share` (wells over the total), `connected_share` (NaN unknown),
    /// `household_l` (household use per person and day, NaN unknown), `radius` (cells), the
    /// footprint ellipse `major`, `minor` (semi-axes, cells) and `angle_deg`, `buildings`.
    #[func]
    fn settlement_info(&self, i: i64, year: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(s), Some(t)) = (
            self.sites.settlements.get(i as usize),
            self.terrain.as_ref(),
        ) else {
            return d;
        };
        let w = s.water_at(&self.sites.years, year as i32);
        let (pop, demand) = (w.population, w.public_m3d);
        d.set("index", i);
        d.set("id", s.id.as_str());
        d.set("name", s.name.as_str());
        d.set("municipality", s.municipality.as_str());
        d.set("main", s.main);
        d.set("self_m3d", w.self_m3d);
        d.set("self_sigma_m3d", w.self_sigma_m3d);
        d.set("total_m3d", w.total_m3d());
        d.set(
            "self_share",
            if w.total_m3d() > 0.0 {
                w.self_m3d / w.total_m3d()
            } else {
                0.0
            },
        );
        d.set("connected_share", w.connected_share);
        d.set("household_l", w.household_l_day);
        d.set("unit", s.unit as i64);
        d.set("x", f64::from(s.x));
        d.set("z", f64::from(s.z));
        d.set("y", f64::from(t.height_at(s.x, s.z)));
        d.set("population", pop);
        d.set("demand_m3d", demand);
        d.set(
            "per_head_l",
            if pop > 0.0 {
                demand * 1000.0 / pop
            } else {
                0.0
            },
        );
        d.set("radius", f64::from(s.major.max(s.minor).max(1.0)));
        d.set("major", f64::from(s.major));
        d.set("minor", f64::from(s.minor));
        d.set("angle_deg", f64::from(s.angle_deg));
        let extent = s.extent_at(&self.sites.years, year as i32);
        d.set("extent", extent);
        d.set(
            "buildings",
            sites::settlement_buildings(s, pop, extent).0 as i64,
        );
        d
    }

    /// Population of settlement `i` at the table years (`years()`), for the history sparkline.
    #[func]
    fn settlement_history(&self, i: i64) -> PackedFloat64Array {
        self.sites
            .settlements
            .get(i as usize)
            .map(|s| s.population.iter().copied().collect())
            .unwrap_or_default()
    }

    /// Industrial site `i` in `year`: `index, id, kind (factory|plant), name, source, unit, x, y,
    /// z (model anchor), size (1 to 3, the largest), size_now (in the year), area_ha, load (persons served; population equivalent of the reported releases of a factory), has_report, report_bod_kg, report_n_kg, report_p_kg, report_cl_kg (kg per year of report_year), report_year, report_estimated, active, state (planned|active|derelict|brownfield|gone), year_from, year_to (0: none), dates (record|survey|estimated|empty), sector, sizes (year:size steps), reference, radius (of the
    /// yard at scale 1, cells), has_outflow, out_x, out_y, out_z, out_unit`.
    #[func]
    fn industry_info(&self, i: i64, year: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(s), Some(t)) = (self.sites.industry.get(i as usize), self.terrain.as_ref())
        else {
            return d;
        };
        let (x, z) = sites::industry_anchor(s);
        d.set("index", i);
        d.set("id", s.id.as_str());
        d.set(
            "kind",
            match s.kind {
                Kind::Factory => "factory",
                Kind::Plant => "plant",
            },
        );
        d.set("name", s.name.as_str());
        d.set("source", s.source.as_str());
        d.set("unit", s.unit as i64);
        d.set("x", f64::from(x));
        d.set("z", f64::from(z));
        d.set("y", f64::from(t.height_at(x, z)));
        d.set("size", i64::from(s.size));
        d.set("area_ha", s.area_ha);
        d.set("load", s.load);
        d.set("has_report", s.reported_kg.is_some());
        let kg = s.reported_kg.unwrap_or_default();
        d.set("report_bod_kg", kg[0]);
        d.set("report_n_kg", kg[1]);
        d.set("report_p_kg", kg[2]);
        d.set("report_cl_kg", kg[3]);
        d.set("report_year", i64::from(s.reported_year));
        d.set("report_estimated", s.reported_estimated);
        d.set("active", s.active(year as i32));
        let state = s.state(year as i32);
        d.set("state", state.name());
        d.set("size_now", i64::from(s.size_at(year as i32)));
        d.set("year_from", i64::from(s.year_from));
        d.set("year_to", i64::from(s.year_to));
        d.set("sector", s.sector.as_str());
        d.set(
            "sizes",
            crate::sites_history::format_sizes(&s.sizes).as_str(),
        );
        d.set("reference", s.reference.as_str());
        d.set("dates", s.dates.as_str());
        d.set("radius", f64::from(sites::yard_radius(s)));
        d.set("has_outflow", s.outflow.is_some());
        if let Some((p, u)) = s.outflow {
            d.set("out_x", f64::from(p[0]));
            d.set("out_z", f64::from(p[1]));
            d.set("out_y", f64::from(t.height_at(p[0], p[1])));
            d.set("out_unit", u as i64);
        }
        d
    }

    /// Mesh of settlement `i` in `year` (population and drawn extent of the year); vertices are
    /// relative to its `x`, `z` (place the node at `(x, 0, z)`); `scale` multiplies the building
    /// sizes. Vertex alpha 0.5 marks the parts the views recolour; `UV.x` is the index of the
    /// building (those at or above the `buildings` of an earlier year are new), `UV.y` its ground
    /// height.
    #[func]
    fn settlement_mesh(&self, i: i64, year: i64, scale: f64) -> Option<Gd<ArrayMesh>> {
        let s = self.sites.settlements.get(i as usize)?;
        let t = self.terrain.as_ref()?;
        let (pop, _) = s.at_year(&self.sites.years, year as i32);
        let extent = s.extent_at(&self.sites.years, year as i32);
        Some(mesh_of(&sites::settlement_mesh_at(
            s,
            pop,
            extent,
            scale as f32,
            t,
            &self.sites.industry_disks(),
        )))
    }

    /// Mesh of industrial site `i`; vertices are relative to its anchor (`x`, `z` of
    /// `industry_info`).
    #[func]
    fn industry_mesh(&self, i: i64, scale: f64) -> Option<Gd<ArrayMesh>> {
        let s = self.sites.industry.get(i as usize)?;
        let t = self.terrain.as_ref()?;
        Some(mesh_of(&sites::industry_mesh(s, scale as f32, t)))
    }

    /// Mesh of industrial site `i` in `year`: its size class and state then (`state` of
    /// `industry_info`: active with smoke, derelict, brownfield; empty when planned or gone).
    #[func]
    fn industry_mesh_at(&self, i: i64, year: i64, scale: f64) -> Option<Gd<ArrayMesh>> {
        let s = self.sites.industry.get(i as usize)?;
        let t = self.terrain.as_ref()?;
        Some(mesh_of(&sites::industry_mesh_at(
            s,
            year as i32,
            scale as f32,
            t,
        )))
    }
}
