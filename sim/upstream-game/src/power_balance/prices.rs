//! Fuel prices and the neighbours' electricity price by year
//! (`regions/<region>/energy_prices.csv`, written by `pipeline/energy_prices.py`).
//!
//! Columns `year`, `foreign_eur_mwh` (mean day-ahead price of the neighbouring market) and
//! `<fuel>_eur_mwh` per fuel of `power_balance.toml` (per MWh of lower heating value), nominal; the
//! column `source` is ignored. The years before the table take its first year, those after it its
//! last. Without the file the constant costs of `power_balance.toml` hold for every year.

use std::collections::BTreeMap;

/// Prices of one year, EUR/MWh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct YearPrices {
    pub year: i32,
    pub foreign: f64,
    /// Price by fuel, per MWh of lower heating value.
    pub fuel: BTreeMap<String, f64>,
}

/// The table, sorted by year; never empty.
#[derive(Clone, Debug, PartialEq)]
pub struct Prices(Vec<YearPrices>);

const UNIT: &str = "_eur_mwh";

impl Prices {
    /// `None` for an empty text.
    pub fn parse(text: &str) -> Result<Option<Self>, String> {
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        let Some(header) = lines.next() else {
            return Ok(None);
        };
        let names: Vec<&str> = header.split(',').map(str::trim).collect();
        for need in ["year", "foreign_eur_mwh"] {
            if !names.contains(&need) {
                return Err(format!("energy_prices.csv: no column {need}"));
            }
        }
        let mut rows = Vec::new();
        for line in lines {
            let mut row = YearPrices::default();
            let cells: Vec<&str> = line.split(',').map(str::trim).collect();
            for (k, name) in names.iter().enumerate().filter(|(_, n)| **n != "source") {
                let value = cells
                    .get(k)
                    .and_then(|c| c.parse::<f64>().ok())
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .ok_or(format!("energy_prices.csv: bad line {line:?}"))?;
                match (*name, name.strip_suffix(UNIT)) {
                    ("year", _) => row.year = value as i32,
                    (_, Some("foreign")) => row.foreign = value,
                    (_, Some(fuel)) => {
                        row.fuel.insert(fuel.into(), value);
                    }
                    _ => return Err(format!("energy_prices.csv: unknown column {name}")),
                }
            }
            rows.push(row);
        }
        if rows.is_empty() {
            return Err("energy_prices.csv: no years".into());
        }
        rows.sort_by_key(|r| r.year);
        Ok(Some(Self(rows)))
    }

    /// Prices of the year, or of the nearest year of the table.
    pub fn at(&self, year: i32) -> &YearPrices {
        let k = self.0.partition_point(|r| r.year <= year);
        &self.0[k.saturating_sub(1)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_year_outside_the_table_takes_the_nearest() {
        let t = "year,gas_eur_mwh,foreign_eur_mwh,source\n2016,15,29,a\n2015,23,32,a\n";
        let p = Prices::parse(t).unwrap().unwrap();
        assert_eq!(p.at(2015).fuel["gas"], 23.0);
        assert_eq!(p.at(1990).foreign, 32.0);
        assert_eq!(p.at(2080).foreign, 29.0);
        assert!(Prices::parse("").unwrap().is_none());
        assert!(Prices::parse("year,gas_eur_mwh\n2015,2\n").is_err());
        assert!(Prices::parse("year,foreign_eur_mwh\n2015,0\n").is_err());
        assert!(Prices::parse("year,foreign_eur_mwh\n").is_err());
    }
}
