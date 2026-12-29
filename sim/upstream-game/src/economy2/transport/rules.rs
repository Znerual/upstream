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
    pub winter: WinterRules,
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
    /// Largest mapped avalanche path that counts, km2.
    pub avalanche_path_km2: f64,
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
    /// EUR per tonne and hour.
    pub fn per_hour(&self) -> f64 {
        self.eur_h / self.load_t + self.cargo_eur_t_h
    }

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
    /// Hits of a debris flow for a km in the open, weighted by the slopes above.
    pub debris_per_km: Sourced<Drawn>,
    pub snow_3d_mm: Sourced<f64>,
    pub snow_min_elevation_m: Sourced<f64>,
    pub snow_base_mm: Sourced<f64>,
    pub least_open_km: Sourced<f64>,
    pub snow_days: Sourced<Vec<f64>>,
    /// Short closures by stuck lorries or fallen trees, road and railway: factor on the chances in [`WinterRules`], and hours. The
    /// hours of a road are recorded ones, those of a railway lie between two limits.
    pub stuck_road: Sourced<Drawn>,
    pub stuck_rail: Sourced<Drawn>,
    pub stuck_hours_road: Sourced<Vec<f64>>,
    pub stuck_hours_rail: Sourced<[f64; 2]>,
    /// Recorded durations, each with the same chance.
    pub debris_days_road: Sourced<Vec<f64>>,
    pub debris_days_rail: Sourced<Vec<f64>>,
    pub flood_days_road: Sourced<Vec<f64>>,
    pub flood_days_rail: Sourced<Days>,
    pub flood_days_water: Sourced<Days>,
    pub most_sets: Sourced<usize>,
}

/// Snow, heat and cold on the lines and the winter service (`winter.rs`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WinterRules {
    /// Rounds against those of the standard; more is better.
    pub service: Sourced<f64>,
    pub cm_per_mm: Sourced<f64>,
    pub lapse_c_km: Sourced<f64>,
    /// Least snow of a day that counts, cm.
    pub least_cm: Sourced<f64>,
    /// Roads without a record: hours between two rounds, and hours over which the snow of a day falls.
    pub cycle_hours: Sourced<f64>,
    pub fall_hours: Sourced<f64>,
    /// Upper limits of the classes of the snowfall, cm per hour, and shares of speed and capacity in each on a treated road.
    pub rate_cm_h: Sourced<Vec<f64>>,
    pub road_speed: Sourced<Vec<f64>>,
    pub road_capacity: Sourced<Vec<f64>>,
    /// Snow between two rounds that covers the road, cm, and the shares of speed and capacity then.
    pub cover_cm: Sourced<f64>,
    pub covered: Sourced<[f64; 2]>,
    /// Snow of a day beyond what the winter service clears on these roads, cm, and the chance of a short closure for a day and km with it.
    pub deep_cm: Sourced<f64>,
    pub stuck_per_km: Sourced<f64>,
    /// Classes of the snow of a day, cm, on main roads and railways.
    pub main_road: Vec<DayClass>,
    pub rail: Vec<DayClass>,
    /// Classes of the daily mean temperature at the line, on railways: from the limit up, and from the limit down.
    pub heat: Vec<DayClass>,
    pub cold: Vec<DayClass>,
}

/// What a day of weather does to a line, by a record of whole days.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayClass {
    /// Limit of the class; the last one that is reached counts.
    pub from: f64,
    /// Shares of the usual speed and capacity, for the hours from the start of the day.
    pub speed: f64,
    pub capacity: f64,
    pub hours: f64,
    /// Chance of a short closure for a km in the open.
    #[serde(default)]
    pub stuck_per_km: f64,
    /// Kind of evidence for the speed.
    pub status: Status,
    /// The record behind a measured speed, for the page Why: `evidence.record_<record>` of `explain.toml`.
    #[serde(default)]
    pub record: Option<String>,
    pub source: String,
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

/// A value of a range of class C (`docs/design/feature-classes.md`): drawn once for a campaign, every value between the ends with the same
/// chance.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drawn {
    pub range: [f64; 2],
    pub draw: Draw,
}

/// How a campaign takes its value of a range. All but `Campaign` are switches: the middle case without a draw, and the ends for the
/// comparison of campaigns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Draw {
    Campaign,
    Low,
    Middle,
    High,
}

impl Drawn {
    /// The value for the random number `u` of the campaign, 0 to 1.
    pub fn at(&self, u: f64) -> f64 {
        let [low, high] = self.range;
        let share = match self.draw {
            Draw::Campaign => u,
            Draw::Low => 0.0,
            Draw::Middle => 0.5,
            Draw::High => 1.0,
        };
        low + share * (high - low)
    }

    pub fn middle(&self) -> f64 {
        (self.range[0] + self.range[1]) / 2.0
    }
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
    let limits = [&c.flood_days_rail, &c.flood_days_water];
    let recorded = [
        &c.snow_days,
        &c.stuck_hours_road,
        &c.debris_days_road,
        &c.debris_days_rail,
        &c.flood_days_road,
    ];
    let drawn = [&c.debris_per_km, &c.stuck_road, &c.stuck_rail];
    let w = &r.winter;
    let share = |v: &[f64]| v.iter().all(|x| 0.0 < *x && *x <= 1.0);
    let rises = |v: &[f64]| v.windows(2).all(|x| x[0] < x[1]);
    let ordered = |v: &[DayClass], sign: f64| {
        v.windows(2).all(|x| sign * x[0].from < sign * x[1].from)
            && v.iter()
                .all(|c| share(&[c.speed, c.capacity]) && c.hours > 0.0 && c.stuck_per_km >= 0.0)
    };
    let checks = [
        (
            [&w.road_speed, &w.road_capacity]
                .iter()
                .all(|v| v.value.len() == w.rate_cm_h.value.len() + 1 && share(&v.value))
                && share(&w.covered.value)
                && rises(&w.rate_cm_h.value),
            "winter: every class needs a share between 0 and 1",
        ),
        (
            w.service.value > 0.0 && w.fall_hours.value > 0.0 && w.cycle_hours.value > 0.0,
            "winter: hours and service must be positive",
        ),
        (
            [&w.main_road, &w.rail, &w.heat]
                .iter()
                .all(|v| ordered(v, 1.0))
                && ordered(&w.cold, -1.0),
            "winter: classes must go to more extreme days, with shares between 0 and 1",
        ),
        (
            0.0 < c.stuck_hours_rail.value[0]
                && c.stuck_hours_rail.value[0] <= c.stuck_hours_rail.value[1],
            "closures: hours must be positive and rise",
        ),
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
            recorded
                .iter()
                .all(|d| d.value.len() >= 5 && d.value.iter().all(|x| *x > 0.0)),
            "closures: recorded lengths need five cases or more, all positive",
        ),
        (
            drawn.iter().all(|d| {
                let [low, high] = d.value.range;
                0.0 < low && low < high
            }),
            "closures: a range must be positive and rise",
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
        let short = TEXT.replace("[0.6, 1.1, 2.0, 2.5, 3.2, 4.5, 4.5, 5.0]", "[0.6, 1.1]");
        assert!(parse(&short).unwrap_err().contains("five cases"));
        let d = &r.closures.debris_per_km.value;
        assert_eq!(d.draw, Draw::Campaign);
        assert_eq!([d.at(0.0), d.at(1.0)], d.range);
        assert!((d.at(0.5) - d.middle()).abs() < 1e-15);
        let fixed = |draw| Drawn { draw, ..*d }.at(0.9);
        assert_eq!([fixed(Draw::Low), fixed(Draw::High)], d.range);
        assert!((fixed(Draw::Middle) - d.middle()).abs() < 1e-15);
        assert!(parse(&TEXT.replace("most_sets", "most_set")).is_err());
    }
}
