//! Who governs each unit: the player's country or a neighbour.
//!
//! A country package covers the country plus stretches abroad that drain into it or that its
//! rivers cross (`docs/modules/country.md`). Those foreign units are simulated, not governed:
//! their hydrology, water demand, towns and water quality run like any other unit, but the
//! player has no actions there (build tools, projects, stations, land use, wetlands refuse them),
//! no law or rule of the player applies to them (allocation rule, permits, environmental flow,
//! demand multipliers, fertiliser, road-salt and public-health laws, connection programme:
//! `docs/modules/society.md`, "Rules stop at the border"), while physical effects such as
//! pollution and water carried by the rivers cross the border, and the national
//! figures that feed the budget, approval and the reports (population, supply, safe water,
//! health, ecology) count only the player's units. Their figures belong to the neighbour of the
//! society configuration (`regions/<region>/society.toml`, `[[neighbour]]`), shown per
//! neighbour by [`Ownership::neighbour_shares`].
//!
//! The owner of every unit comes from the package (`owners.csv`, [`crate::package::Owners`],
//! written by the pipeline's country mask); without the file every unit is the player's and
//! nothing changes. No country or neighbour is named in code: ids and display names come from
//! the package and the society configuration.

use upstream_game::Config;

use crate::package::Owners;
use crate::water::DemandRow;

/// Owner of every unit with the display names of the neighbours.
#[derive(Clone, Debug, PartialEq)]
pub struct Ownership {
    /// Per unit: index into `ids` and `names` of the neighbour that owns it; `None`: the player.
    owner: Vec<Option<usize>>,
    /// ISO 3166 alpha-3 code of the country of every unit (empty when unknown).
    country: Vec<String>,
    /// Neighbour ids that own at least one unit, in the order of the society configuration.
    ids: Vec<String>,
    /// Display names of `ids` (`[[neighbour]] name`).
    names: Vec<String>,
}

/// Figures of the units of one neighbour (simulated, not governed), for the reports and the
/// diplomacy side.
#[derive(Clone, Debug, PartialEq)]
pub struct NeighbourShare {
    pub id: String,
    pub name: String,
    pub units: usize,
    /// Area of its units in the model, km2.
    pub area_km2: f64,
    /// People living in its units, persons.
    pub population: f64,
    /// Water demand of its units (all sectors), m3/day.
    pub demand_m3d: f64,
}

impl Ownership {
    /// Every one of `units` units belongs to the player.
    pub fn all_own(units: usize) -> Self {
        Self {
            owner: vec![None; units],
            country: vec![String::new(); units],
            ids: Vec::new(),
            names: Vec::new(),
        }
    }

    /// Ownership from the package's owner table (`None`: all units are the player's). Every
    /// neighbour id must be a `[[neighbour]]` of the society configuration `cfg`.
    pub fn new(owners: Option<&Owners>, units: usize, cfg: &Config) -> Result<Self, String> {
        let Some(o) = owners else {
            return Ok(Self::all_own(units));
        };
        if o.neighbour.len() != units || o.country.len() != units {
            return Err(format!(
                "owners.csv covers {} units, the package has {units}",
                o.neighbour.len()
            ));
        }
        for (u, n) in o.neighbour.iter().enumerate() {
            if let Some(id) = n
                && cfg.neighbour(id).is_none()
            {
                let known: Vec<&str> = cfg
                    .country
                    .neighbour
                    .iter()
                    .map(|d| d.id.as_str())
                    .collect();
                return Err(format!(
                    "owners.csv: unit {u} belongs to the neighbour {id:?}, which the society configuration does not have (neighbours: {})",
                    known.join(", ")
                ));
            }
        }
        let (mut ids, mut names) = (Vec::new(), Vec::new());
        for d in &cfg.country.neighbour {
            if o.neighbour
                .iter()
                .any(|n| n.as_deref() == Some(d.id.as_str()))
            {
                ids.push(d.id.clone());
                names.push(d.name.clone());
            }
        }
        let owner = o
            .neighbour
            .iter()
            .map(|n| n.as_ref().and_then(|id| ids.iter().position(|x| x == id)))
            .collect();
        Ok(Self {
            owner,
            country: o.country.clone(),
            ids,
            names,
        })
    }

    pub fn units(&self) -> usize {
        self.owner.len()
    }

    /// Whether unit `u` belongs to the player (units out of range count as the player's, so a
    /// range check elsewhere gives the error).
    pub fn is_own(&self, u: usize) -> bool {
        self.owner.get(u).is_none_or(Option::is_none)
    }

    /// Whether any unit belongs to a neighbour.
    pub fn has_foreign(&self) -> bool {
        !self.ids.is_empty()
    }

    /// Per unit: true for the player's units.
    pub fn own_mask(&self) -> Vec<bool> {
        self.owner.iter().map(Option::is_none).collect()
    }

    /// Neighbour id of a foreign unit.
    pub fn neighbour(&self, u: usize) -> Option<&str> {
        self.owner.get(u)?.map(|k| self.ids[k].as_str())
    }

    /// Display name of the neighbour that owns a foreign unit.
    pub fn owner_name(&self, u: usize) -> Option<&str> {
        self.owner.get(u)?.map(|k| self.names[k].as_str())
    }

    /// ISO 3166 alpha-3 code of the country of unit `u` (empty when unknown).
    pub fn country_code(&self, u: usize) -> &str {
        self.country.get(u).map_or("", String::as_str)
    }

    /// Refuses an action of the player on a foreign unit, with the reason.
    pub fn guard(&self, u: usize) -> Result<(), String> {
        match self.owner_name(u) {
            Some(name) => Err(format!(
                "unit {u} belongs to {name}: foreign units are simulated, not governed"
            )),
            None => Ok(()),
        }
    }

    /// Units, area, population and demand per neighbour that owns units, in the order of the
    /// society configuration; `rows` are the demand rows and `area_km2` the areas of all units.
    pub fn neighbour_shares(&self, rows: &[DemandRow], area_km2: &[f64]) -> Vec<NeighbourShare> {
        let mut out: Vec<NeighbourShare> = self
            .ids
            .iter()
            .zip(&self.names)
            .map(|(id, name)| NeighbourShare {
                id: id.clone(),
                name: name.clone(),
                units: 0,
                area_km2: 0.0,
                population: 0.0,
                demand_m3d: 0.0,
            })
            .collect();
        for (u, o) in self.owner.iter().enumerate() {
            let Some(k) = *o else { continue };
            let s = &mut out[k];
            s.units += 1;
            s.area_km2 += area_km2.get(u).copied().unwrap_or(0.0);
            if let Some(r) = rows.get(u) {
                s.population += r.population;
                s.demand_m3d += r.total();
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Config {
        let regions = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
        Config::load(&regions.join("common"), &regions.join("austria")).unwrap()
    }

    /// Owners of three units: 0 and 2 the player's, 1 the first neighbour of the configuration.
    fn owners(cfg: &Config) -> Owners {
        let id = cfg.country.neighbour[0].id.clone();
        Owners {
            country: vec!["A".into(), "B".into(), "A".into()],
            neighbour: vec![None, Some(id), None],
        }
    }

    #[test]
    fn foreign_units_are_refused_with_the_neighbour_name() {
        let cfg = cfg();
        let o = Ownership::new(Some(&owners(&cfg)), 3, &cfg).unwrap();
        let name = &cfg.country.neighbour[0].name;
        assert!(o.has_foreign());
        assert!(o.is_own(0) && !o.is_own(1) && o.is_own(2));
        assert_eq!(o.own_mask(), vec![true, false, true]);
        assert_eq!(o.owner_name(1), Some(name.as_str()));
        assert_eq!(o.country_code(1), "B");
        assert!(o.guard(0).is_ok());
        let err = o.guard(1).unwrap_err();
        assert_eq!(
            err,
            format!("unit 1 belongs to {name}: foreign units are simulated, not governed")
        );
    }

    #[test]
    fn unknown_neighbour_and_wrong_length_are_errors() {
        let cfg = cfg();
        let mut o = owners(&cfg);
        o.neighbour[1] = Some("nowhere".into());
        let err = Ownership::new(Some(&o), 3, &cfg).unwrap_err();
        assert!(
            err.contains("\"nowhere\"") && err.contains("unit 1"),
            "{err}"
        );
        assert!(Ownership::new(Some(&owners(&cfg)), 4, &cfg).is_err());
    }

    #[test]
    fn without_owners_every_unit_is_the_players() {
        let cfg = cfg();
        let o = Ownership::new(None, 3, &cfg).unwrap();
        assert!(!o.has_foreign());
        assert!((0..3).all(|u| o.is_own(u) && o.guard(u).is_ok()));
        assert!(o.neighbour_shares(&[], &[1.0; 3]).is_empty());
    }

    #[test]
    fn neighbour_shares_sum_the_foreign_units() {
        let cfg = cfg();
        let mut own = owners(&cfg);
        own.neighbour[2] = own.neighbour[1].clone();
        let o = Ownership::new(Some(&own), 3, &cfg).unwrap();
        let row = |p: f64| DemandRow {
            population: p,
            household_public: 0.1 * p,
            ..DemandRow::default()
        };
        let shares = o.neighbour_shares(&[row(100.0), row(20.0), row(30.0)], &[1.0, 2.0, 4.0]);
        assert_eq!(shares.len(), 1);
        let s = &shares[0];
        assert_eq!((s.units, s.area_km2, s.population), (2, 6.0, 50.0));
        assert!(s.demand_m3d > 0.0);
    }
}
