//! Flood damage from flood maps: per unit, the inundated area, depth, people and damaged asset
//! area of mapped return periods, interpolated at the return period of a simulated peak.
//!
//! The table (`flood/exposure.csv` of a package, written by `upstream-cli flood exposure`,
//! `docs/modules/flood-maps.md`) holds, per unit and mapped return period `T_i` (the JRC
//! European river flood hazard maps: 10, 20, 50, 100, 200 and 500 years), the flooded area, its
//! mean water depth, the share of the unit's people living on it and, per damage class `c`
//! (residential, commercial, industrial, roads, agriculture), the damage-equivalent area
//! `A_c = sum over flooded cells of class c of cell area * f_c(depth)` with the depth-damage
//! function `f_c` of the class (Huizinga, de Moel and Szewczyk 2017). The maps are undefended:
//! protection removes the events below its design return period (`mandatory::flood_damage`),
//! as in the European flood risk assessments built on them (Alfieri et al. 2016, Dottori et al.
//! 2018).
//!
//! At a return period `T` every quantity is interpolated linearly in `ln T` between the mapped
//! points; below the first map it falls linearly in `ln T` to zero at `onset` years (bankfull,
//! `[flood] map_onset_years`), above the last map it stays at the last map's value. The damage
//! of the footprint is `sum_c max_damage_c * A_c` with the land-use based maximum damage of the
//! class (EUR per m2 of the class's land, `[flood_assets]` of `society.toml`), at the asset stock
//! of the reference year; [`wealth_factor`] scales it with real GDP.
//!
//! Units: km2, m, EUR, years. Engine-independent; the adapter reads the file and fills
//! [`crate::summary::MappedFlood`] per unit and season.

use serde::Deserialize;

use crate::data::{Config, Status};
use crate::summary::MappedFlood;

/// Asset values of the flood maps (`[flood_assets]` of `society.toml`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FloodAssets {
    /// Damage classes of the map table with their maximum damage.
    pub class: Vec<AssetClass>,
    /// Real GDP of the year whose asset stock the values describe, million EUR a year at 2020
    /// prices: the damage scales with `GDP / reference_gdp_meur` ([`wealth_factor`]).
    pub reference_gdp_meur: f64,
    pub status: Status,
    pub source: String,
}

/// One damage class: its column in the map table and its maximum damage.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetClass {
    /// Column `damage_m2_<id>` of the map table.
    pub id: String,
    /// Land-use based maximum damage (structure and content), EUR per m2 of the class's land at
    /// 2020 prices.
    pub max_damage_eur_m2: f64,
}

/// One mapped return period of one unit.
#[derive(Clone, Debug, PartialEq)]
pub struct MapPoint {
    /// Return period of the map, years.
    pub years: f64,
    /// Inundated area of the unit, km2.
    pub area_km2: f64,
    /// Mean water depth over the inundated area, m.
    pub depth_m: f64,
    /// Share of the unit's people that live on the inundated area (0..1).
    pub people_share: f64,
    /// Damage-equivalent area per class of [`FloodMaps::classes`], m2.
    pub damage_m2: Vec<f64>,
}

/// The flood maps of a package: per unit the mapped return periods in increasing order. A unit
/// without points has no mapped river (no flood damage).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FloodMaps {
    /// Damage classes, the order of [`MapPoint::damage_m2`].
    pub classes: Vec<String>,
    pub units: Vec<Vec<MapPoint>>,
    /// Protection standard per unit as `(from_year, years)` in increasing years
    /// (`flood/protection.csv`, [`FloodMaps::read_protection`]); empty: the country's base.
    pub protection: Vec<Vec<(i32, f64)>>,
}

/// Unprotected footprint of an event (catchment scale, damage-equivalent areas per class).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Footprint {
    pub area_km2: f64,
    pub depth_m: f64,
    pub people_share: f64,
    pub damage_m2: Vec<f64>,
}

const PREFIX: &str = "damage_m2_";

impl FloodMaps {
    /// Parses the table: header `unit,return_years,area_km2,depth_m,people_share,damage_m2_<class>...`,
    /// one row per unit and mapped return period; lines starting with `#` are comments. Units
    /// outside `0..units` are an error.
    pub fn parse(text: &str, units: usize) -> Result<FloodMaps, String> {
        let mut lines = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        let header: Vec<&str> = lines
            .next()
            .ok_or("flood maps: empty table")?
            .split(',')
            .collect();
        let fixed = [
            "unit",
            "return_years",
            "area_km2",
            "depth_m",
            "people_share",
        ];
        if header.len() < fixed.len() || header[..fixed.len()] != fixed {
            return Err(format!(
                "flood maps: the header must start with {}",
                fixed.join(",")
            ));
        }
        let classes = header[fixed.len()..]
            .iter()
            .map(|h| {
                h.strip_prefix(PREFIX)
                    .map(str::to_string)
                    .ok_or_else(|| format!("flood maps: column {h} is not {PREFIX}<class>"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut maps = FloodMaps {
            classes,
            units: vec![Vec::new(); units],
            protection: Vec::new(),
        };
        for (i, line) in lines.enumerate() {
            let v = line
                .split(',')
                .map(|x| x.trim().parse::<f64>())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("flood maps row {}: {e}", i + 1))?;
            if v.len() != header.len() {
                return Err(format!("flood maps row {}: {} values", i + 1, v.len()));
            }
            let unit = v[0] as usize;
            if v[0] < 0.0 || unit >= units {
                return Err(format!(
                    "flood maps row {}: unit {} of {units}",
                    i + 1,
                    v[0]
                ));
            }
            if v[1] <= 1.0 || v[2..].iter().any(|x| !x.is_finite() || *x < 0.0) {
                return Err(format!(
                    "flood maps row {}: return period above 1 year and non-negative values needed",
                    i + 1
                ));
            }
            maps.units[unit].push(MapPoint {
                years: v[1],
                area_km2: v[2],
                depth_m: v[3],
                people_share: v[4].min(1.0),
                damage_m2: v[5..].to_vec(),
            });
        }
        for points in &mut maps.units {
            points.sort_by(|a, b| a.years.total_cmp(&b.years));
            if points.windows(2).any(|w| w[1].years == w[0].years) {
                return Err("flood maps: a return period twice for one unit".into());
            }
        }
        Ok(maps)
    }

    /// Unprotected footprint of `unit` at the return period `years` (see the module text);
    /// empty for a unit without a mapped river.
    pub fn footprint(&self, unit: usize, years: f64, onset_years: f64) -> Footprint {
        let none = Footprint {
            damage_m2: vec![0.0; self.classes.len()],
            ..Footprint::default()
        };
        let Some(points) = self.units.get(unit).filter(|p| !p.is_empty()) else {
            return none;
        };
        let first = &points[0];
        let onset = onset_years.max(1.0).min(first.years * 0.999);
        if years.is_nan() || years <= onset {
            return none;
        }
        let lerp = |a: &MapPoint, b: &MapPoint, t: f64| Footprint {
            area_km2: a.area_km2 + t * (b.area_km2 - a.area_km2),
            depth_m: a.depth_m + t * (b.depth_m - a.depth_m),
            people_share: a.people_share + t * (b.people_share - a.people_share),
            damage_m2: a
                .damage_m2
                .iter()
                .zip(&b.damage_m2)
                .map(|(x, y)| x + t * (y - x))
                .collect(),
        };
        if years < first.years {
            // Falls to zero at the onset; the depth of the water that is there is that of the
            // smallest map.
            let t = (years / onset).ln() / (first.years / onset).ln();
            let zero = MapPoint {
                years: onset,
                area_km2: 0.0,
                depth_m: first.depth_m,
                people_share: 0.0,
                damage_m2: vec![0.0; first.damage_m2.len()],
            };
            return lerp(&zero, first, t);
        }
        for w in points.windows(2) {
            if years <= w[1].years {
                let t = (years / w[0].years).ln() / (w[1].years / w[0].years).ln();
                return lerp(&w[0], &w[1], t);
            }
        }
        let last = &points[points.len() - 1];
        lerp(last, last, 0.0)
    }

    /// Share of the people of `unit` living in the flood zone of the return period `years`.
    pub fn people_share(&self, unit: usize, years: f64, onset_years: f64) -> f64 {
        self.footprint(unit, years, onset_years).people_share
    }

    /// Reads the protection table `unit,from_year,years,source` (one row per unit and year from
    /// which a standard holds; `upstream-cli flood protection`).
    pub fn read_protection(&mut self, text: &str) -> Result<(), String> {
        let units = self.units.len();
        let mut out: Vec<Vec<(i32, f64)>> = vec![Vec::new(); units];
        for (i, line) in text.lines().enumerate().skip(1) {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut f = line.splitn(4, ',');
            let (Some(u), Some(from), Some(years)) = (f.next(), f.next(), f.next()) else {
                return Err(format!(
                    "flood protection row {}: unit,from_year,years,source",
                    i + 1
                ));
            };
            let u: usize = u
                .trim()
                .parse()
                .map_err(|e| format!("flood protection row {}: {e}", i + 1))?;
            let from: i32 = from
                .trim()
                .parse()
                .map_err(|e| format!("flood protection row {}: {e}", i + 1))?;
            let years: f64 = years
                .trim()
                .parse()
                .map_err(|e| format!("flood protection row {}: {e}", i + 1))?;
            if u >= units || years.is_nan() || years < 1.0 {
                return Err(format!(
                    "flood protection row {}: unit {u} of {units}, years at least 1",
                    i + 1
                ));
            }
            out[u].push((from, years));
        }
        for p in &mut out {
            p.sort_by_key(|(from, _)| *from);
        }
        self.protection = out;
        Ok(())
    }

    /// Protection standard of `unit` in `year` (the last row from that year or before; `None`
    /// without rows: the country's base).
    pub fn protection_years(&self, unit: usize, year: i32) -> Option<f64> {
        self.protection
            .get(unit)?
            .iter()
            .take_while(|(from, _)| *from <= year)
            .last()
            .map(|(_, y)| *y)
    }

    /// Whether the maps cover `unit`: it has rows in the table (some water at some mapped return
    /// period). A unit without rows lies on streams below the mapped size; the game values its
    /// floods with the power law (`mandatory::flood_damage`).
    pub fn covers(&self, unit: usize) -> bool {
        self.units.get(unit).is_some_and(|p| !p.is_empty())
    }

    /// The event of [`crate::summary::FloodSite::mapped`]: the footprint at `years` with its
    /// damage at the reference asset stock, million EUR at 2020 prices (catchment scale).
    pub fn event(&self, cfg: &Config, unit: usize, years: f64) -> MappedFlood {
        let f = self.footprint(unit, years, cfg.rules.flood.map_onset_years);
        MappedFlood {
            area_km2: f.area_km2,
            depth_m: f.depth_m,
            people_share: f.people_share,
            assets_meur: assets_damage_meur(cfg, &self.classes, &f.damage_m2),
        }
    }

    /// Classes of the table without an asset value in `cfg` (they count no damage).
    pub fn unvalued_classes(&self, cfg: &Config) -> Vec<String> {
        self.classes
            .iter()
            .filter(|c| max_damage_eur_m2(cfg, c).is_none())
            .cloned()
            .collect()
    }
}

/// Maximum damage of a class, EUR per m2 at 2020 prices (`None` without `[flood_assets]` or the
/// class).
pub fn max_damage_eur_m2(cfg: &Config, class: &str) -> Option<f64> {
    cfg.country
        .flood_assets
        .as_ref()?
        .class
        .iter()
        .find(|c| c.id == class)
        .map(|c| c.max_damage_eur_m2)
}

/// Damage of damage-equivalent areas per class, million EUR at 2020 prices and the reference
/// asset stock.
pub fn assets_damage_meur(cfg: &Config, classes: &[String], damage_m2: &[f64]) -> f64 {
    classes
        .iter()
        .zip(damage_m2)
        .map(|(c, m2)| max_damage_eur_m2(cfg, c).unwrap_or(0.0) * m2.max(0.0))
        .sum::<f64>()
        / 1.0e6
}

/// Factor on the damage of the reference asset stock in a year of real GDP `gdp_meur_year`:
/// the stock of homes, firms and roads grows with output (a constant capital-output ratio, as
/// in the lasting losses of `links.rs`; normalisation of flood losses by wealth, Barredo 2009,
/// Natural Hazards and Earth System Sciences 9, 97-104). 1 without `[flood_assets]`.
pub fn wealth_factor(cfg: &Config, gdp_meur_year: f64) -> f64 {
    match &cfg.country.flood_assets {
        Some(a) if a.reference_gdp_meur > 0.0 && gdp_meur_year > 0.0 => {
            gdp_meur_year / a.reference_gdp_meur
        }
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "# test\nunit,return_years,area_km2,depth_m,people_share,damage_m2_residential,damage_m2_agriculture\n\
        1,100,2.0,1.0,0.10,2000,50000\n1,10,0.5,0.5,0.02,200,10000\n1,500,3.0,1.5,0.20,4000,80000\n";

    fn maps() -> FloodMaps {
        FloodMaps::parse(TABLE, 3).unwrap()
    }

    #[test]
    fn parse_sorts_points_and_keeps_units_without_rows_empty() {
        let m = maps();
        assert_eq!(m.classes, vec!["residential", "agriculture"]);
        assert!(m.units[0].is_empty() && m.units[2].is_empty());
        let years: Vec<f64> = m.units[1].iter().map(|p| p.years).collect();
        assert_eq!(years, vec![10.0, 100.0, 500.0]);
        assert!(FloodMaps::parse(TABLE, 1).is_err(), "unit 1 of 1");
        assert!(FloodMaps::parse("unit,years\n", 3).is_err());
        assert!(
            FloodMaps::parse(
                "unit,return_years,area_km2,depth_m,people_share,x\n0,10,1,1,0,1\n",
                1
            )
            .is_err()
        );
        let neg = TABLE.replace("2000", "-1");
        assert!(FloodMaps::parse(&neg, 3).is_err());
    }

    #[test]
    fn footprint_matches_the_maps_and_interpolates_in_log_years() {
        let m = maps();
        for p in &m.units[1] {
            let f = m.footprint(1, p.years, 1.5);
            assert!((f.area_km2 - p.area_km2).abs() < 1e-12);
            assert!((f.people_share - p.people_share).abs() < 1e-12);
            assert_eq!(f.damage_m2, p.damage_m2);
        }
        // Halfway in ln T between 10 and 100 years.
        let f = m.footprint(1, 10f64.powf(1.5), 1.5);
        assert!((f.area_km2 - 1.25).abs() < 1e-9);
        assert!((f.damage_m2[0] - 1100.0).abs() < 1e-9);
        // Beyond the last map: constant.
        assert_eq!(m.footprint(1, 5000.0, 1.5), m.footprint(1, 500.0, 1.5));
        // Below the first map down to the onset, then nothing.
        let low = m.footprint(1, 4.0, 1.5);
        assert!(low.area_km2 > 0.0 && low.area_km2 < 0.5);
        assert_eq!(low.depth_m, 0.5);
        assert_eq!(m.footprint(1, 1.5, 1.5).area_km2, 0.0);
        assert_eq!(m.footprint(1, 1.2, 1.5).damage_m2, vec![0.0, 0.0]);
        // A unit without a mapped river.
        assert_eq!(m.footprint(0, 300.0, 1.5).area_km2, 0.0);
        assert_eq!(m.footprint(7, 300.0, 1.5).damage_m2, vec![0.0, 0.0]);
    }

    #[test]
    fn the_footprint_never_shrinks_with_the_return_period() {
        let m = maps();
        let mut last = Footprint::default();
        for t in [1.0, 1.6, 2.0, 5.0, 10.0, 30.0, 100.0, 300.0, 500.0, 1e4] {
            let f = m.footprint(1, t, 1.5);
            assert!(f.area_km2 >= last.area_km2 && f.people_share >= last.people_share);
            last = f;
        }
    }

    #[test]
    fn protection_follows_the_years_of_its_rows() {
        let mut m = maps();
        assert_eq!(m.protection_years(1, 2000), None);
        m.read_protection(
            "unit,from_year,years,source\n1,2012,100,dam\n1,0,1.5,none\n2,0,300,state\n",
        )
        .unwrap();
        assert_eq!(m.protection_years(1, 1954), Some(1.5));
        assert_eq!(m.protection_years(1, 2012), Some(100.0));
        assert_eq!(m.protection_years(2, 2013), Some(300.0));
        assert_eq!(m.protection_years(0, 2013), None);
        assert!(
            m.read_protection("unit,from_year,years,source\n3,0,100,x\n")
                .is_err()
        );
        assert!(
            m.read_protection("unit,from_year,years,source\n1,0,0.5,x\n")
                .is_err()
        );
    }
}
