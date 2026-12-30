//! Small supplies of a package: who drinks from house wells and springs of hamlets, and how those run.
//!
//! - `supply/small_supplies.csv` (`unit,people_share`, `pipeline/small_supplies.py`): share of the people of a unit on a
//!   supply of their own in the reference year `[supply.small] year` of the water-use table. In other years it follows the
//!   connection rate of the demand table.
//! - `supply/small_reference.csv` (`unit,reference_mm`, written by `export_well_limits` from a passive campaign): yield index
//!   of the usual lowest day of a year. Without it nobody runs short.
//! - `[supply.small]`: `reserve` and `half_life_days_<rock>` with the rocks of [`RedoxType`].
//!
//! The model is `upstream_sim::water_use::small_supply`.

use std::path::Path;

use crate::package::Table;
use crate::supply_quality::{RedoxType, rock_types};
use crate::water::{DemandRow, DemandTable};

pub const SHARES: &str = "small_supplies.csv";
pub const REFERENCE: &str = "small_reference.csv";
/// Most people of a unit that can be on a supply of their own.
const MOST: f64 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmallRow {
    pub people_share: f64,
    pub half_life_days: f64,
    pub reference_mm: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SmallTable {
    pub units: Vec<Option<SmallRow>>,
    pub reserve: f64,
    /// Share of the people on a supply of their own in the demand table in the reference year, by unit.
    pub(crate) own_share: Vec<f64>,
}

/// Column `name` of a table by unit.
fn by_unit(text: &str, file: &str, name: &str, units: usize) -> Result<Vec<Option<f64>>, String> {
    let t = Table::parse(text, file)?;
    let mut out = vec![None; units];
    for k in 0..t.len() {
        let (u, v) = (t.number(k, "unit")? as usize, t.number(k, name)?);
        if u >= units || !v.is_finite() || v < 0.0 {
            return Err(format!("{file}: bad row {}", k + 1));
        }
        out[u] = Some(v);
    }
    Ok(out)
}

impl SmallTable {
    /// `None` when the package has no table of the shares or the water-use table no `[supply.small]`.
    pub fn load(
        package: &Path,
        water_use_toml: &str,
        demand: &DemandTable,
    ) -> Result<Option<Self>, String> {
        let dir = package.join("supply");
        let table: toml::Value =
            toml::from_str(water_use_toml).map_err(|e| format!("water-use table: {e}"))?;
        let (Ok(shares), Some(small)) = (
            std::fs::read_to_string(dir.join(SHARES)),
            table.get("supply").and_then(|s| s.get("small")),
        ) else {
            return Ok(None);
        };
        let need = |key: &str| -> Result<f64, String> {
            let v = small.get(key).map(|v| v.get("value").unwrap_or(v));
            v.and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
                .filter(|v| *v > 0.0)
                .ok_or(format!(
                    "water-use table: supply.small.{key} missing or not above 0"
                ))
        };
        let units = demand.units();
        let people = by_unit(&shares, SHARES, "people_share", units)?;
        let reference = match std::fs::read_to_string(dir.join(REFERENCE)) {
            Ok(text) => by_unit(&text, REFERENCE, "reference_mm", units)?,
            Err(_) => vec![None; units],
        };
        let rocks = rock_types(package, units);
        let mut rows = Vec::with_capacity(units);
        for u in 0..units {
            let rock = rocks.get(u).copied().unwrap_or(RedoxType::Other);
            rows.push(match people[u].filter(|p| *p > 0.0) {
                Some(p) => Some(SmallRow {
                    people_share: p.min(MOST),
                    half_life_days: need(&format!("half_life_days_{}", rock.key()))?,
                    reference_mm: reference[u].unwrap_or(0.0),
                }),
                None => None,
            });
        }
        Ok(Some(Self {
            units: rows,
            reserve: need("reserve")?,
            own_share: own_shares(&demand.at(need("year")?)),
        }))
    }

    /// Puts the regional shares into the demand rows of a season: the share of the table times the change of the
    /// connection rate since the reference year. The household water of a unit stays the same.
    pub fn adjust(&self, rows: &mut [DemandRow]) {
        for ((row, small), then) in rows.iter_mut().zip(&self.units).zip(&self.own_share) {
            if let (Some(s), true) = (small, *then > 0.0) {
                let own = s.people_share * (1.0 - row.connected_share()) / then;
                *row = row.with_connection_share(1.0 - own.clamp(0.0, MOST));
            }
        }
    }
}

fn own_shares(rows: &[DemandRow]) -> Vec<f64> {
    rows.iter().map(|r| 1.0 - r.connected_share()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_regional_share_moves_with_the_connection_rate_and_keeps_the_water() {
        let row = |connected: f64| DemandRow {
            population: 1000.0,
            connected_population: 1000.0 * connected,
            household_public: 130.0 * connected,
            household_peak: 150.0 * connected,
            household_self: 130.0 * (1.0 - connected),
            ..DemandRow::default()
        };
        let t = SmallTable {
            units: vec![
                Some(SmallRow {
                    people_share: 0.2,
                    half_life_days: 30.0,
                    reference_mm: 0.1,
                }),
                None,
            ],
            reserve: 1.0,
            own_share: vec![0.1, 0.1],
        };
        let mut now = [row(0.9), row(0.9)];
        t.adjust(&mut now);
        assert!((now[0].connected_share() - 0.8).abs() < 1e-9);
        assert!((now[0].household_self - 26.0).abs() < 1e-9);
        assert!((now[0].household_public + now[0].household_self - 130.0).abs() < 1e-9);
        assert_eq!(now[1], row(0.9));
        // Twice as many without a connection in an earlier year: twice the regional share.
        let mut then = [row(0.8)];
        t.adjust(&mut then);
        assert!((then[0].connected_share() - 0.6).abs() < 1e-9);
    }
}
