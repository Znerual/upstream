//! Rules of the transport links: `regions/common/transport.toml`. Every value has a status and a source.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::super::rules::{Sourced, Status};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransportRules {
    pub paths: Paths,
    pub cost: Costs,
    pub routes: RouteRules,
    pub freight: FreightRules,
    pub protection: ProtectionRules,
    pub closures: ClosureRules,
    pub effect: EffectRules,
}

/// Settings of `pipeline/transport_tables.py`; the game reads only the return periods.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paths {
    pub return_periods: Vec<f64>,
    pub flood_depth_m: f64,
    pub road_kmh_limits: [f64; 2],
    pub rail_kmh: f64,
    pub water_kmh: f64,
    pub tunnel_grade: ByLand,
    pub tunnel_cover_m: f64,
    /// Radius of the ruggedness of the slopes above a line, m; upper limits of its classes and the factor of the debris flows in each.
    pub ruggedness_radius_m: f64,
    pub ruggedness_limits: Vec<f64>,
    pub ruggedness_factors: Vec<f64>,
    /// Factor of every km in a package without `debris_km`.
    pub ruggedness_mean: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByLand {
    pub road: f64,
    pub rail: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Costs {
    pub road: Vehicle,
    pub rail: Vehicle,
    pub water: Vehicle,
}

/// Cost of a lorry, a train or a ship.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vehicle {
    pub eur_km: f64,
    pub eur_h: f64,
    pub load_t: f64,
    /// Value of time of the goods, EUR per t and hour.
    pub cargo_eur_t_h: f64,
    pub eur_m_climb: f64,
    pub status: Status,
    pub source: String,
}

impl Vehicle {
    /// EUR per tonne for `km`, `hours`, `climb_m` and `toll` EUR per vehicle.
    pub fn per_tonne(&self, km: f64, hours: f64, climb_m: f64, toll: f64) -> f64 {
        (km * self.eur_km + hours * self.eur_h + climb_m * self.eur_m_climb + toll) / self.load_t
            + hours * self.cargo_eur_t_h
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteRules {
    pub spread: Sourced<f64>,
    pub draws: Sourced<usize>,
    pub seed: Sourced<u64>,
    pub other_kmh: Sourced<f64>,
    pub motorway_kmh: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreightRules {
    pub road_decay_km: Sourced<Vec<f64>>,
    pub rail_decay_km: Sourced<Vec<f64>>,
    pub border_decay_km: Sourced<Vec<f64>>,
    pub distance_spread: Sourced<f64>,
    /// Trip length within a node by road and by railway, km.
    pub inside_km: Sourced<[f64; 2]>,
    pub least_kt: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProtectionRules {
    pub main_years: Sourced<f64>,
    pub other_years: Sourced<f64>,
    pub water_years: Sourced<f64>,
    pub motorway_share: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClosureRules {
    pub flood_km: Sourced<f64>,
    pub debris_per_km: Sourced<f64>,
    pub snow_3d_mm: Sourced<f64>,
    pub snow_min_elevation_m: Sourced<f64>,
    pub snow_base_mm: Sourced<f64>,
    pub least_open_km: Sourced<f64>,
    pub snow_days: Sourced<Vec<f64>>,
    pub debris_days: Sourced<Days>,
    pub flood_days_road: Sourced<Days>,
    pub flood_days_rail: Sourced<Days>,
    pub flood_days_water: Sourced<Days>,
    pub most_sets: Sourced<usize>,
}

/// How the freight is joined to the industries (`effect.rs`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectRules {
    /// Group of goods (NST 2007) of every product that is carried.
    pub groups: Sourced<BTreeMap<String, u8>>,
    /// Product of the industry that pays the detours of the goods for final demand.
    pub households: Sourced<String>,
    /// Least tonnes a year on a link, thousand t, from which its tonnes may be shown.
    pub shown_kt: Sourced<f64>,
}

/// Duration of a closure: log-uniform between the limits of `short`, or with the chance `long` between those of `long_days`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Days {
    pub short: [f64; 2],
    pub long: f64,
    pub long_days: [f64; 2],
}

/// Reads the rules table and checks what the code relies on.
pub fn parse(text: &str) -> Result<TransportRules, String> {
    let r: TransportRules = toml::from_str(text).map_err(|e| format!("transport.toml: {e}"))?;
    let c = &r.closures;
    let limits = [
        &c.debris_days,
        &c.flood_days_road,
        &c.flood_days_rail,
        &c.flood_days_water,
    ];
    let checks = [
        (
            r.routes.draws.value > 0,
            "routes.draws must be at least one",
        ),
        (
            r.routes.spread.value >= 0.0,
            "routes.spread must not be negative",
        ),
        (
            r.paths.return_periods.windows(2).all(|w| w[0] < w[1])
                && r.paths.return_periods.first().is_some_and(|x| *x > 0.0),
            "paths.return_periods must rise",
        ),
        (
            r.paths.ruggedness_factors.len() == r.paths.ruggedness_limits.len() + 1,
            "paths.ruggedness_factors must have one value more than the limits",
        ),
        (
            !c.snow_days.value.is_empty(),
            "closures.snow_days must not be empty",
        ),
        (
            limits.iter().all(|d| {
                let d = &d.value;
                0.0 < d.short[0]
                    && d.short[0] <= d.short[1]
                    && (d.long == 0.0 || 0.0 < d.long_days[0] && d.long_days[0] <= d.long_days[1])
                    && (0.0..=1.0).contains(&d.long)
            }),
            "closures: days must be positive and rise",
        ),
        (
            c.most_sets.value > 0,
            "closures.most_sets must be at least one",
        ),
        (
            [&r.cost.road, &r.cost.rail, &r.cost.water]
                .iter()
                .all(|v| v.load_t > 0.0 && v.eur_km > 0.0),
            "cost: load_t and eur_km must be positive",
        ),
    ];
    match checks.iter().find(|c| !c.0) {
        Some((_, text)) => Err(format!("transport.toml: {text}")),
        None => Ok(r),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const TEXT: &str = include_str!("../../../../../regions/common/transport.toml");

    #[test]
    fn the_rules_read_and_bad_ones_are_refused() {
        let r = parse(TEXT).unwrap();
        // LowCarb-RFC table 16: a lorry with 15 t costs EUR 0.87 per km.
        assert!((r.cost.road.per_tonne(15.0, 0.0, 0.0, 0.0) - 0.87).abs() < 1e-12);
        assert!(
            (r.cost.road.per_tonne(0.0, 1.0, 0.0, 15.0) - (35.4 / 15.0 + 1.0 + 1.0)).abs() < 1e-12
        );
        let bad = TEXT.replace("short = [0.6, 9.5]", "short = [9.9, 9.5]");
        assert!(parse(&bad).unwrap_err().contains("days"));
        assert!(parse(&TEXT.replace("most_sets", "most_set")).is_err());
    }
}
