//! Rules of the passenger travel: `regions/common/passengers.toml`. Every value has a status and a source.

use serde::Deserialize;

use super::super::rules::Sourced;
use super::state_tickets::StateTicketRules;
use super::tickets::TicketRules;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassengerRules {
    pub demand: DemandRules,
    pub supply: SupplyRules,
    pub condition: ConditionRules,
    pub weather: WeatherRules,
    pub faults: FaultRules,
    pub repair: RepairRules,
    pub productivity: ProductivityRules,
    pub tickets: TicketRules,
    pub state_tickets: StateTicketRules,
    pub holders: HoldersRules,
}

/// The tickets without the travel ([`super::holders_only`]).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldersRules {
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandRules {
    pub base_year: Sourced<i32>,
    pub base_people: Sourced<f64>,
    pub elasticity: Sourced<f64>,
    pub new_trips: Sourced<f64>,
    /// By market.
    pub income: Sourced<[f64; 3]>,
    pub income_most: Sourced<f64>,
    pub value_of_time: Sourced<[f64; 3]>,
    pub occupants: Sourced<[f64; 3]>,
    pub car_eur_km: Sourced<f64>,
    pub fare_eur_km: Sourced<f64>,
    pub service: Sourced<f64>,
    pub usable: Sourced<f64>,
    pub elsewhere: Sourced<f64>,
    pub adjust_per_year: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyRules {
    pub bpr: Sourced<[f64; 2]>,
    pub heavy_as_cars: Sourced<f64>,
    pub heavy_with_gdp: Sourced<f64>,
    pub rail_delay: Sourced<f64>,
    pub seats: Sourced<f64>,
    /// Share of the seats from which it is crowded, and how much longer a full train feels.
    pub crowding: Sourced<[f64; 2]>,
    pub rounds: Sourced<usize>,
    pub most_sets: Sourced<usize>,
}

/// Values by class: railway, motorway and expressway, other road.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionRules {
    pub start: Sourced<[f64; 3]>,
    pub life_years: Sourced<[f64; 3]>,
    pub need_meur: Sourced<[f64; 3]>,
    pub paid: Sourced<[f64; 3]>,
    pub value_meur: Sourced<[f64; 3]>,
    pub faults: Sourced<f64>,
}

/// Passenger trains on the slow lines of the freight model.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherRules {
    /// Lost time of a passenger train against the one of the freight model, by snow and by heat.
    pub snow: Sourced<f64>,
    pub heat: Sourced<f64>,
    /// Least share of the capacity in the freight model down to which the record of passenger trains has the weather.
    pub tested: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaultRules {
    /// For a km in each season, winter first.
    pub breaks: Sourced<[f64; 4]>,
    pub buckles: Sourced<[f64; 4]>,
    pub buckles_per_k: Sourced<f64>,
    pub breaks_per_k: Sourced<f64>,
    /// Least, shares of 10, 25, 50, 75 and 90 % of the closures that are shorter, and longest.
    pub hours: Sourced<[f64; 7]>,
    pub wait_most: Sourced<f64>,
    pub cost_eur: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepairRules {
    pub rail_flood_meur_day: Sourced<f64>,
    pub debris_meur_day: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductivityRules {
    pub enabled: bool,
    pub elasticity: Sourced<f64>,
}

/// Reads the rules table and checks what the code relies on.
pub fn parse(text: &str) -> Result<PassengerRules, String> {
    let r: PassengerRules = toml::from_str(text).map_err(|e| format!("passengers.toml: {e}"))?;
    let (d, s, c) = (&r.demand, &r.supply, &r.condition);
    let positive = |v: &[f64]| v.iter().all(|x| *x > 0.0);
    let checks = [
        (
            r.weather.snow.get() >= 0.0 && r.weather.heat.get() >= 0.0,
            "weather: a factor must not be negative",
        ),
        (
            positive(&d.value_of_time.value) && positive(&d.occupants.value),
            "demand: value_of_time and occupants must be positive",
        ),
        (
            d.base_people.get() > 0.0,
            "demand.base_people must be positive",
        ),
        (
            (0.0..1.0).contains(&d.adjust_per_year.get()),
            "demand.adjust_per_year must be from 0 to below 1",
        ),
        (
            0.0 < d.usable.get() && d.usable.get() <= d.elsewhere.get(),
            "demand: elsewhere must not lie below usable",
        ),
        (
            s.seats.get() > 0.0 && (0.0..1.0).contains(&s.crowding.value[0]),
            "supply: seats and crowding",
        ),
        (s.rounds.get() > 0, "supply.rounds must be at least one"),
        (
            positive(&c.life_years.value) && c.start.value.iter().all(|x| (0.0..=1.0).contains(x)),
            "condition: life_years must be positive and start a share",
        ),
        (
            0.0 < r.faults.hours.value[0] && r.faults.hours.value.is_sorted(),
            "faults.hours must be positive and rise",
        ),
    ];
    let fault = checks.iter().find(|c| !c.0).map(|c| c.1);
    match fault
        .or(r.tickets.fault())
        .or(r.state_tickets.fault(r.tickets.enabled))
    {
        Some(text) => Err(format!("passengers.toml: {text}")),
        None => Ok(r),
    }
}
