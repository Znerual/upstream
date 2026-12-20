//! Flood maps of the package (`flood/exposure.csv`, `upstream_game::flood_maps`): the flood
//! damage of a unit from the inundated area, depth, people and assets of its mapped return
//! periods instead of the power law. A package without the file keeps the power law
//! (`mandatory::flood_damage`). `docs/modules/flood-maps.md`.

use std::path::Path;
use std::sync::Arc;

use upstream_game::flood_maps::FloodMaps;
use upstream_game::mandatory;
use upstream_game::summary::{FloodSite, MappedFlood};

use super::Campaign;
use crate::water::DemandRow;

/// The table in the package.
pub const FILE: &str = "flood/exposure.csv";
/// The protection standards per unit (optional; without it the country's base return period).
pub const PROTECTION_FILE: &str = "flood/protection.csv";

/// Reads the flood maps of the package in `dir` (`None` without the file).
pub fn load(dir: &Path, units: usize) -> Result<Option<FloodMaps>, String> {
    let path = dir.join(FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let mut maps =
                FloodMaps::parse(&text, units).map_err(|e| format!("{}: {e}", path.display()))?;
            let file = dir.join(PROTECTION_FILE);
            match std::fs::read_to_string(&file) {
                Ok(t) => maps
                    .read_protection(&t)
                    .map_err(|e| format!("{}: {e}", file.display()))?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", file.display())),
            }
            Ok(Some(maps))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

impl Campaign {
    /// The flood maps of the package (`None`: the power law of `mandatory.rs`).
    pub fn flood_maps(&self) -> Option<&FloodMaps> {
        self.flood_maps.as_deref()
    }

    /// Puts flood maps on the campaign (the load; tests).
    pub fn set_flood_maps(&mut self, maps: Option<FloodMaps>) {
        if let Some(m) = &maps {
            let missing = m.unvalued_classes(&self.cfg);
            if !missing.is_empty() {
                eprintln!(
                    "flood maps: no asset value for the classes {missing:?} ([flood_assets] of society.toml); they count no damage"
                );
            }
        }
        self.flood_maps = maps.map(Arc::new);
    }

    /// The unprotected footprint of a peak with return period `years` at `unit` on the maps.
    pub(super) fn mapped_flood(&self, unit: usize, years: f64) -> Option<MappedFlood> {
        self.flood_maps()
            .filter(|m| self.cfg.rules.flood.map_damage && m.covers(unit))
            .map(|m| m.event(&self.cfg, unit, years))
    }

    /// Share of the people of `unit` in the flood zone of the return period `years`: the flood
    /// maps where they cover the unit, else the national exposure table of the power law, after
    /// the building bans (`actions/zoning.rs`; the record share without one).
    pub fn flood_zone_share(&self, unit: usize, years: f64) -> f64 {
        self.record_zone_share(unit, years) * self.zone_people_factor(unit, years)
    }

    /// Inundated area of `unit` at the return period `years` on the flood maps, km2 (`None`
    /// without maps).
    pub fn flood_zone_km2(&self, unit: usize, years: f64) -> Option<f64> {
        self.flood_maps().filter(|m| m.covers(unit)).map(|m| {
            m.footprint(unit, years, self.cfg.rules.flood.map_onset_years)
                .area_km2
        })
    }

    /// The flood sites of the player's units with flood statistics for the peaks `peaks`
    /// (highest daily outflow per unit, m3/s), the demand rows `rows` and the country scale `k`
    /// (the cost drivers of a season; the record replay of `examples/flood_record_damage.rs`).
    pub fn flood_sites(
        &self,
        rows: &[DemandRow],
        peaks: &[f64],
        k: f64,
        year: i32,
    ) -> Vec<FloodSite> {
        let protection = self.protection_m3s(rows);
        let cover = self.flood_protection_cover(rows);
        let country_base = self.cfg.country.country.flood_protection_years;
        let design_years = self.cfg.rules.flood.design_return_years;
        let fk = mandatory::flood_scale(&self.cfg, k);
        (0..self.units)
            .filter(|&u| self.owners.is_own(u))
            .filter_map(|u| {
                let g = self.flood_statistics(u)?;
                let peak = peaks.get(u).copied().unwrap_or(0.0);
                let years = g.return_period(peak);
                // Building bans: fewer people and assets of the record in the zone of the peak.
                let (people_f, assets_f) = (
                    self.zone_people_factor(u, years),
                    self.zone_factor(u, years),
                );
                let mapped = self.mapped_flood(u, years).map(|mut m| {
                    m.assets_meur *= assets_f;
                    m
                });
                // The unit's own standard on the maps (`flood/protection.csv`), else the country's.
                let base_years = self
                    .flood_maps()
                    .and_then(|m| m.protection_years(u, year))
                    .filter(|_| mapped.is_some())
                    .unwrap_or(country_base);
                // On the maps the unit floods above its lowest protection: the base return
                // period unless levees cover all of it.
                let protection_m3s = match mapped {
                    Some(_) if cover[u] < 1.0 => g.quantile(base_years),
                    Some(_) => g.quantile(design_years.max(base_years)),
                    None => protection[u],
                };
                Some(FloodSite {
                    unit: u,
                    peak_m3s: peak,
                    annual_max: g,
                    protection_m3s,
                    people: rows[u].population * fk * people_f,
                    base_years,
                    design_years,
                    cover: cover[u],
                    scale: fk,
                    mapped,
                })
            })
            .collect()
    }

    /// Demand rows of a calendar year (the historic tables, without the grants lead).
    pub fn demand_rows_of_year(&self, year: f64) -> Vec<DemandRow> {
        self.demand.at(year)
    }

    /// The same sites with the power law of `mandatory.rs` (the flood maps left out): the
    /// comparison of the record replay.
    pub fn power_law_sites(&self, sites: &[FloodSite], rows: &[DemandRow]) -> Vec<FloodSite> {
        let protection = self.protection_m3s(rows);
        sites
            .iter()
            .map(|s| FloodSite {
                mapped: None,
                protection_m3s: protection[s.unit],
                ..*s
            })
            .collect()
    }
}
