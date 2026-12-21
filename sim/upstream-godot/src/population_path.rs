//! The population path of a campaign after the last demand table (`docs/modules/population-path.md`):
//! reads the people of every unit by municipality of the package's last demand year
//! (`demand/unit-zones-<year>.csv`, written by `upstream-cli demand` and copied by `export_demand`)
//! and hands the yearly people factors of `upstream_game::population_path` to the demand table.
//! Without the file or without the region's projection the people of the last table hold, as before.

use std::path::Path;

use upstream_game::population_path::{PopulationPath, UnitZone};

use crate::package::Table;
use crate::water::DemandTable;

/// File stem of the people by unit and municipality (`<stem>-<year>.csv`).
pub const UNIT_ZONES: &str = "unit-zones";

/// Saved state of the dynamic population path (`docs/modules/population-path.md`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PopulationState {
    /// Economic factor applied to the net migration of each flow year from the base year on:
    /// `migration_factors[k]` is the factor for the year `base + k`. Missing entries are 1.
    #[serde(default)]
    pub migration_factors: Vec<f64>,
}

/// Parses `unit,zone,country,persons`; an empty `country` is a municipality at home.
pub fn parse_unit_zones(text: &str) -> Result<Vec<UnitZone>, String> {
    let t = Table::parse(text, UNIT_ZONES)?;
    let (cu, cz, cc) = (t.column("unit")?, t.column("zone")?, t.column("country")?);
    (0..t.len())
        .map(|r| {
            let bad = |what: &str| format!("{UNIT_ZONES} row {}: bad {what}", r + 2);
            Ok(UnitZone {
                unit: t.cell(r, cu).parse().map_err(|_| bad("unit"))?,
                zone: t.cell(r, cz).parse().map_err(|_| bad("zone"))?,
                home: t.cell(r, cc).trim().is_empty(),
                persons: t.number(r, "persons")?,
            })
        })
        .collect()
}

/// Sets the people path of `demand` from the package's `demand/unit-zones-<last year>.csv` and
/// the region's projection; returns the zones when a path was set.
pub fn attach(
    demand: &mut DemandTable,
    package_dir: &Path,
    path: Option<&PopulationPath>,
) -> Result<Option<Vec<UnitZone>>, String> {
    let (Some(path), Some(&last)) = (path, demand.years().last()) else {
        return Ok(None);
    };
    let file = package_dir.join(format!("demand/{UNIT_ZONES}-{last}.csv"));
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Ok(None);
    };
    let zones = parse_unit_zones(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    if zones.iter().any(|z| z.unit >= demand.units()) {
        return Err(format!("{}: unit outside the network", file.display()));
    }
    demand.set_people_path(path.yearly_factors(&zones, demand.units(), last))?;
    Ok(Some(zones))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::water::DemandRow;

    fn row(pop: f64) -> DemandRow {
        DemandRow {
            population: pop,
            connected_population: 0.9 * pop,
            household_public: 0.12 * pop,
            household_peak: 0.14 * pop,
            household_self: 0.01 * pop,
            service: 0.03 * pop,
            industry_public: 0.02 * pop,
            agriculture_public: 0.003 * pop,
            industry_self: 7.0,
            livestock: 3.0,
            network_loss: 0.025 * pop,
            household_consumptive: 0.14,
        }
    }

    fn table() -> DemandTable {
        DemandTable::from_years(vec![
            (2011, vec![row(80.0), row(40.0)]),
            (2023, vec![row(100.0), row(50.0)]),
        ])
        .unwrap()
    }

    /// The record years are those of the table, with or without a path; after the last year the
    /// people follow the factors, the demands derived from them scale, industry with its own
    /// supply and livestock stay.
    #[test]
    fn the_path_leaves_the_record_and_scales_the_people_after_it() {
        let plain = table();
        let mut path = table();
        path.set_people_path(vec![vec![1.0, 1.0], vec![1.1, 0.9], vec![1.2, 0.8]])
            .unwrap();
        for y in [1950.0, 2011.0, 2017.3, 2022.0, 2023.0] {
            assert_eq!(plain.at(y), path.at(y), "{y}");
        }
        assert_eq!(plain.at(2030.0)[0], row(100.0));
        let r = path.at(2024.0)[0];
        assert!((r.population - 110.0).abs() < 1e-9);
        assert!((r.household_public - 0.12 * 110.0).abs() < 1e-9);
        assert!((r.network_loss - 0.025 * 110.0).abs() < 1e-9);
        assert_eq!((r.industry_self, r.livestock), (7.0, 3.0));
        assert_eq!(r.household_consumptive, 0.14);
        // Linear between the years, the last factor held.
        assert!((path.at(2024.5)[1].population - 50.0 * 0.85).abs() < 1e-9);
        assert!((path.at(2100.0)[1].population - 50.0 * 0.8).abs() < 1e-9);
        assert!(path.set_people_path(vec![vec![1.0]]).is_err());
    }

    #[test]
    fn unit_zones_parse_and_attach() {
        let zones = parse_unit_zones(
            "unit,zone,country,persons\n0,30501,,90.0\n0,9162000,DEU,10.0\n1,0,none,5.0\n",
        )
        .unwrap();
        assert_eq!(zones.len(), 3);
        assert!(zones[0].home && !zones[1].home && !zones[2].home);
        let dir = std::env::temp_dir().join(format!("upstream-pop-path-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("demand")).unwrap();
        let mut demand = table();
        let regions = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions/austria");
        let projection = PopulationPath::parse(
            &std::fs::read_to_string(regions.join("population_projection.toml")).unwrap(),
            &std::fs::read_to_string(regions.join("population_projection.csv")).unwrap(),
        )
        .unwrap()
        .unwrap();
        // Without the file the people hold.
        assert!(
            attach(&mut demand, &dir, Some(&projection))
                .unwrap()
                .is_none()
        );
        std::fs::write(
            dir.join("demand/unit-zones-2023.csv"),
            "unit,zone,country,persons\n0,30501,,90.0\n0,9162000,DEU,10.0\n1,0,none,5.0\n",
        )
        .unwrap();
        assert!(attach(&mut demand, &dir, None).unwrap().is_none());
        let zones = attach(&mut demand, &dir, Some(&projection))
            .unwrap()
            .unwrap();
        assert_eq!(zones.len(), 3);
        let f = demand.people_path().unwrap();
        assert!(f[0].iter().all(|x| *x == 1.0));
        // Amstetten moves, the unit abroad holds.
        let k = 2050 - 2023;
        let amstetten = projection.zone_index(30501, 2023.5, 2050.5);
        assert!((f[k][0] - (0.9 * amstetten + 0.1)).abs() < 1e-12);
        assert_eq!(f[k][1], 1.0);
        std::fs::remove_file(dir.join("demand/unit-zones-2023.csv")).unwrap();
    }
}
