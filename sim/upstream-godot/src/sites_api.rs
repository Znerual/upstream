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

    /// Settlement `i` in `year`: `index, id, name, unit, x, y (ground height), z, population,
    /// demand_m3d, per_head_l (litres per person and day), radius (cells), buildings`.
    #[func]
    fn settlement_info(&self, i: i64, year: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(s), Some(t)) = (
            self.sites.settlements.get(i as usize),
            self.terrain.as_ref(),
        ) else {
            return d;
        };
        let (pop, demand) = s.at_year(&self.sites.years, year as i32);
        d.set("index", i);
        d.set("id", s.id.as_str());
        d.set("name", s.name.as_str());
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
        d.set("buildings", sites::building_count(pop) as i64);
        d
    }

    /// Industrial site `i` in `year`: `index, id, kind (factory|plant), name, source, unit, x, y,
    /// z (model anchor), size (1 to 3), area_ha, load (persons served), active, has_outflow,
    /// out_x, out_y, out_z, out_unit`.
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
        d.set("active", s.active(year as i32));
        d.set("has_outflow", s.outflow.is_some());
        if let Some((p, u)) = s.outflow {
            d.set("out_x", f64::from(p[0]));
            d.set("out_z", f64::from(p[1]));
            d.set("out_y", f64::from(t.height_at(p[0], p[1])));
            d.set("out_unit", u as i64);
        }
        d
    }

    /// Mesh of settlement `i` in `year`; vertices are relative to its `x`, `z` (place the node
    /// at `(x, 0, z)`); `scale` multiplies the building sizes. Vertex alpha 0.5 marks the parts
    /// the views recolour.
    #[func]
    fn settlement_mesh(&self, i: i64, year: i64, scale: f64) -> Option<Gd<ArrayMesh>> {
        let s = self.sites.settlements.get(i as usize)?;
        let t = self.terrain.as_ref()?;
        let (pop, _) = s.at_year(&self.sites.years, year as i32);
        Some(mesh_of(&sites::settlement_mesh(
            s,
            pop,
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
}
