//! Transfer tunnels (diversions) that carry river water from one unit into the water body of
//! another, such as the collector tunnels that feed Alpine storage reservoirs from neighbouring
//! valleys.
//!
//! A diversion takes, every day, at most its capacity from the routed outflow of its source
//! reach, and at most the share of that outflow that drains to its intakes (the intakes' catchment
//! over the area at the unit outlet: an intake high in a valley sees only part of the unit's
//! water). The water reaches the target on the next day (a tunnel of a few kilometres; the daily
//! routing order does not let a source downstream of the target deliver on the same day) and
//! enters the target's water body directly, without its side-stream share; without a body it
//! enters the target reach. The water in transit counts in
//! [`crate::river::RiverNetwork::total_storage`], so the balance closes.
//!
//! Table (`diversions.csv`, written by `pipeline/supply_transfers.py` from the region's
//! `supply.toml`): `id,name,year,from_unit,to_unit,capacity_m3s,share`.

use std::collections::BTreeMap;

/// One transfer tunnel.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Diversion {
    pub id: String,
    pub name: String,
    /// First year in service.
    pub year: i32,
    /// Unit whose outflow the intakes draw on.
    pub from: usize,
    /// Unit whose water body (or reach) receives the water.
    pub to: usize,
    /// Greatest flow of the tunnel, m3/s.
    pub capacity_m3s: f64,
    /// Share of the source unit's outflow that drains to the intakes, 0 to 1.
    pub share: f64,
}

impl Diversion {
    /// Volume taken on a day with `outflow_m3` leaving the source reach, m3.
    pub fn take_m3(&self, outflow_m3: f64) -> f64 {
        (self.share.clamp(0.0, 1.0) * outflow_m3.max(0.0))
            .min(self.capacity_m3s.max(0.0) * 86_400.0)
    }

    /// Parses `diversions.csv`; every unit must be below `units`.
    pub fn parse_table(text: &str, units: usize) -> Result<Vec<Diversion>, String> {
        let mut lines = text.lines().filter(|l| !l.trim().is_empty());
        let header: Vec<&str> = lines
            .next()
            .ok_or("diversions.csv: empty")?
            .split(',')
            .map(str::trim)
            .collect();
        let mut out = Vec::new();
        for (n, line) in lines.enumerate() {
            let cells: Vec<&str> = line.split(',').map(str::trim).collect();
            if cells.len() != header.len() {
                return Err(format!(
                    "diversions.csv row {}: {} fields",
                    n + 2,
                    cells.len()
                ));
            }
            let row: BTreeMap<&str, &str> = header.iter().copied().zip(cells).collect();
            let get = |k: &str| {
                row.get(k)
                    .copied()
                    .ok_or(format!("diversions.csv: no column {k}"))
            };
            let bad = |k: &str| format!("diversions.csv row {}: bad {k}", n + 2);
            let d = Diversion {
                id: get("id")?.to_string(),
                name: get("name")?.to_string(),
                year: get("year")?.parse().map_err(|_| bad("year"))?,
                from: get("from_unit")?.parse().map_err(|_| bad("from_unit"))?,
                to: get("to_unit")?.parse().map_err(|_| bad("to_unit"))?,
                capacity_m3s: get("capacity_m3s")?
                    .parse()
                    .map_err(|_| bad("capacity_m3s"))?,
                share: get("share")?.parse().map_err(|_| bad("share"))?,
            };
            if d.from >= units || d.to >= units {
                return Err(format!(
                    "diversions.csv: {} names a unit outside the network",
                    d.id
                ));
            }
            if !(d.capacity_m3s >= 0.0 && (0.0..=1.0).contains(&d.share)) {
                return Err(format!(
                    "diversions.csv: {} has a bad capacity or share",
                    d.id
                ));
            }
            out.push(d);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn take_is_limited_by_share_and_capacity() {
        let d = Diversion {
            id: "t".into(),
            name: "T".into(),
            year: 1960,
            from: 0,
            to: 1,
            capacity_m3s: 2.0,
            share: 0.5,
        };
        assert_eq!(d.take_m3(100_000.0), 50_000.0);
        assert_eq!(d.take_m3(1.0e7), 2.0 * 86_400.0);
        assert_eq!(d.take_m3(-5.0), 0.0);
    }

    #[test]
    fn table_is_parsed_and_checked() {
        let text =
            "id,name,year,from_unit,to_unit,capacity_m3s,share\na,Tunnel A,1964,2,0,6.5,0.3\n";
        let t = Diversion::parse_table(text, 3).unwrap();
        assert_eq!((t[0].from, t[0].to, t[0].year), (2, 0, 1964));
        assert!(Diversion::parse_table(text, 2).is_err());
        assert!(Diversion::parse_table(&text.replace("0.3", "1.3"), 3).is_err());
    }
}
