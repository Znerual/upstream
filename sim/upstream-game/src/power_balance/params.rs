//! Tables of the hourly balance: `regions/common/power_balance.toml` ([`BalanceParams`]) and the
//! country's `regions/<region>/power_balance.toml` ([`CountryPower`]).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::prices::YearPrices;

use super::ThermalPlant;
use crate::data::Status;

/// A value of a table with its status and source.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sourced<T> {
    pub value: T,
    pub status: Status,
    pub source: String,
}

/// Cost of a fuel.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelCost {
    /// Fuel and operating cost of the cheapest plant without a carbon price, EUR/MWh, and the rise
    /// to the dearest one.
    pub cost_eur_mwh: f64,
    pub spread_eur_mwh: f64,
    pub emission_t_mwh: f64,
    /// Efficiency of the best and of the poorest plant and the operating cost (EUR/MWh): with a
    /// fuel price of the year ([`super::prices`]) they give the cost and the spread in place of
    /// the two constants. 0: the fuel keeps the constants.
    #[serde(default)]
    pub efficiency_best: f64,
    #[serde(default)]
    pub efficiency_poorest: f64,
    #[serde(default)]
    pub operation_eur_mwh: f64,
}

impl FuelCost {
    /// Cost of the cheapest plant without a carbon price and rise to the dearest one, EUR/MWh, at
    /// the fuel price of the year (EUR per MWh of lower heating value), if there is one.
    pub fn at(&self, fuel_price: Option<f64>) -> (f64, f64) {
        match fuel_price {
            Some(p) if self.efficiency_best > 0.0 => (
                self.operation_eur_mwh + p / self.efficiency_best,
                p / self.efficiency_poorest - p / self.efficiency_best,
            ),
            _ => (self.cost_eur_mwh, self.spread_eur_mwh),
        }
    }
}

/// Shape of the load ([`super::profile::hourly_load`]).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoadShape {
    /// Load of a Saturday and of a Sunday or holiday against a working day.
    pub saturday: f64,
    pub sunday: f64,
    /// Rise of the daily load per heating and per cooling degree (K), as a share of the load of a
    /// working day without heating or cooling.
    pub heating_per_k: f64,
    pub cooling_per_k: f64,
    /// Load by clock hour over the mean of the day: season (winter first), then working day,
    /// Saturday, Sunday or holiday, then 24 hours.
    pub hours: Vec<Vec<Vec<f64>>>,
}

/// Response of the neighbours' price to the hour, relative to the season's mean
/// ([`super::profile::foreign_price`]).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceShape {
    pub load: f64,
    pub wind: f64,
    pub pv: f64,
    /// Bounds of the factor.
    pub min: f64,
    pub max: f64,
}

/// `regions/common/power_balance.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BalanceParams {
    pub lost_load_eur_mwh: Sourced<f64>,
    pub foreign_price_eur_mwh: Sourced<f64>,
    pub exchange_price_rise: Sourced<f64>,
    pub exchange_cost_eur_mwh: Sourced<f64>,
    pub foreign_price_shape: Sourced<PriceShape>,
    pub pump_efficiency: Sourced<f64>,
    pub turbine_efficiency: Sourced<f64>,
    pub heat_led_base_share: Sourced<f64>,
    pub fuel: BTreeMap<String, Sourced<FuelCost>>,
    pub load_shape: Sourced<LoadShape>,
}

fn sourced<T>(name: &str, s: &Sourced<T>, ok: bool) -> Result<(), String> {
    if !ok {
        return Err(format!("power_balance.toml: bad value of {name}"));
    }
    if s.source.trim().is_empty() {
        return Err(format!("power_balance.toml: {name} without a source"));
    }
    Ok(())
}

impl BalanceParams {
    pub fn parse(text: &str) -> Result<Self, String> {
        let p: Self = toml::from_str(text).map_err(|e| format!("power_balance.toml: {e}"))?;
        let positive = |x: f64| x.is_finite() && x > 0.0;
        for (name, s, ok) in [
            (
                "lost_load_eur_mwh",
                &p.lost_load_eur_mwh,
                positive(p.lost_load_eur_mwh.value),
            ),
            (
                "foreign_price_eur_mwh",
                &p.foreign_price_eur_mwh,
                positive(p.foreign_price_eur_mwh.value),
            ),
            (
                "exchange_price_rise",
                &p.exchange_price_rise,
                positive(p.exchange_price_rise.value) && p.exchange_price_rise.value < 1.0,
            ),
            (
                "exchange_cost_eur_mwh",
                &p.exchange_cost_eur_mwh,
                p.exchange_cost_eur_mwh.value >= 0.0,
            ),
            (
                "pump_efficiency",
                &p.pump_efficiency,
                positive(p.pump_efficiency.value) && p.pump_efficiency.value <= 1.0,
            ),
            (
                "turbine_efficiency",
                &p.turbine_efficiency,
                positive(p.turbine_efficiency.value) && p.turbine_efficiency.value <= 1.0,
            ),
            (
                "heat_led_base_share",
                &p.heat_led_base_share,
                (0.0..=1.0).contains(&p.heat_led_base_share.value),
            ),
        ] {
            sourced(name, s, ok)?;
        }
        let f = &p.foreign_price_shape;
        sourced(
            "foreign_price_shape",
            f,
            positive(f.value.min) && f.value.min <= 1.0 && f.value.max >= 1.0,
        )?;
        for (name, c) in &p.fuel {
            let v = &c.value;
            sourced(
                name,
                c,
                v.cost_eur_mwh >= 0.0
                    && positive(v.spread_eur_mwh)
                    && v.emission_t_mwh >= 0.0
                    && v.operation_eur_mwh >= 0.0
                    && (v.efficiency_best == 0.0
                        || (positive(v.efficiency_poorest)
                            && v.efficiency_poorest < v.efficiency_best
                            && v.efficiency_best <= 1.0)),
            )?;
        }
        let l = &p.load_shape;
        let shape_ok = l.value.hours.len() == 4
            && l.value.hours.iter().all(|s| {
                s.len() == 3
                    && s.iter()
                        .all(|d| d.len() == 24 && d.iter().all(|x| positive(*x)))
            });
        sourced(
            "load_shape",
            l,
            shape_ok && positive(l.value.saturday) && positive(l.value.sunday),
        )?;
        Ok(p)
    }

    /// Thermal plants from the capacity by fuel, the prices of the year (none: the constant fuel
    /// costs of the table), the carbon price (EUR/t) and the heat-led part:
    /// `heat_share` of the capacity on the mean of the year, shaped by the daily `heat` factor
    /// ([`super::profile::heat_factor`]).
    pub fn plants(
        &self,
        fleet: &[Fleet],
        prices: Option<&YearPrices>,
        carbon_price_eur_t: f64,
        heat: &[f64],
    ) -> Result<Vec<ThermalPlant>, String> {
        fleet
            .iter()
            .map(|f| {
                let c = self
                    .fuel
                    .get(&f.fuel)
                    .ok_or(format!("power_balance.toml: no cost of {}", f.fuel))?
                    .value;
                let (cost, spread) = c.at(prices.and_then(|p| p.fuel.get(&f.fuel).copied()));
                Ok(ThermalPlant {
                    fuel: f.fuel.clone(),
                    capacity_mw: f.capacity_mw,
                    marginal_cost_eur_mwh: cost + c.emission_t_mwh * carbon_price_eur_t,
                    cost_spread_eur_mwh: spread,
                    emission_t_mwh: c.emission_t_mwh,
                    heat_led_mw: heat
                        .iter()
                        .map(|h| (f.capacity_mw * f.heat_led_share * h).min(f.capacity_mw))
                        .collect(),
                })
            })
            .collect()
    }
}

/// Capacity of one fuel in one year.
#[derive(Clone, Debug, PartialEq)]
pub struct Fleet {
    pub fuel: String,
    pub capacity_mw: f64,
    pub heat_led_share: f64,
}

/// Capacity of one fuel by year (linear between the points, constant outside).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelCapacity {
    pub points: Vec<(f64, f64)>,
    /// Generation for heat or a process, mean of the year as a share of the capacity.
    pub heat_led_share: f64,
}

/// Holidays of the country, each on a Sunday's load; `half_days` on a Saturday's.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Holidays {
    /// (month, day).
    pub fixed: Vec<(i64, i64)>,
    /// Days after Easter Sunday.
    pub easter: Vec<i64>,
    pub half_days: Vec<(i64, i64)>,
    /// First year with summer time (last Sunday of March to last Sunday of October).
    pub summer_time_from: i64,
}

/// `regions/<region>/power_balance.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountryPower {
    /// Whether the game uses the hourly balance ([`super::season`]).
    #[serde(default)]
    pub enabled: bool,
    /// Prices of each year instead of the constants ([`super::prices`]).
    #[serde(default)]
    pub prices_by_year: bool,
    /// Standard time of the hourly series against UTC, h.
    pub utc_offset_h: Sourced<f64>,
    /// Carbon price of the emission trading in the years of the fuel costs, EUR/t.
    pub market_carbon_price_eur_t: Sourced<f64>,
    /// The same by year (linear between the points, constant outside), used with the prices of the
    /// year ([`super::prices`]).
    #[serde(default)]
    pub market_carbon_price_by_year: Option<Sourced<Vec<(f64, f64)>>>,
    pub import_capacity_mw: Sourced<f64>,
    pub export_capacity_mw: Sourced<f64>,
    pub storage_power_mw: Sourced<f64>,
    pub storage_energy_mwh: Sourced<f64>,
    pub pumped_turbine_mw: Sourced<f64>,
    pub pumped_pump_mw: Sourced<f64>,
    pub pumped_energy_mwh: Sourced<f64>,
    /// Share of the recorded consumption that is losses of pumped storage: the balance gives these
    /// losses itself, so they come off the load.
    pub pumping_loss_share: Sourced<f64>,
    /// Heating degree days of a normal year, K d.
    pub normal_heating_degree_days: Sourced<f64>,
    pub holidays: Sourced<Holidays>,
    pub thermal: BTreeMap<String, Sourced<FuelCapacity>>,
}

impl CountryPower {
    pub fn parse(text: &str) -> Result<Self, String> {
        let p: Self = toml::from_str(text).map_err(|e| format!("power_balance.toml: {e}"))?;
        for (name, s) in [
            ("market_carbon_price_eur_t", &p.market_carbon_price_eur_t),
            ("import_capacity_mw", &p.import_capacity_mw),
            ("export_capacity_mw", &p.export_capacity_mw),
            ("storage_power_mw", &p.storage_power_mw),
            ("storage_energy_mwh", &p.storage_energy_mwh),
            ("pumped_turbine_mw", &p.pumped_turbine_mw),
            ("pumped_pump_mw", &p.pumped_pump_mw),
            ("pumped_energy_mwh", &p.pumped_energy_mwh),
            ("pumping_loss_share", &p.pumping_loss_share),
            ("normal_heating_degree_days", &p.normal_heating_degree_days),
        ] {
            sourced(name, s, s.value.is_finite() && s.value >= 0.0)?;
        }
        sourced("holidays", &p.holidays, true)?;
        let offset = &p.utc_offset_h;
        sourced("utc_offset_h", offset, offset.value.abs() <= 14.0)?;
        if let Some(c) = &p.market_carbon_price_by_year {
            let ok = !c.value.is_empty()
                && c.value.iter().all(|q| q.1.is_finite() && q.1 >= 0.0)
                && c.value.windows(2).all(|w| w[0].0 < w[1].0);
            sourced("market_carbon_price_by_year", c, ok)?;
        }
        for (name, t) in &p.thermal {
            let ok = !t.value.points.is_empty()
                && t.value.points.iter().all(|q| q.1 >= 0.0)
                && t.value.points.windows(2).all(|w| w[0].0 < w[1].0)
                && (0.0..=1.0).contains(&t.value.heat_led_share);
            sourced(name, t, ok)?;
        }
        Ok(p)
    }

    /// Carbon price of the emission trading in a year with prices of its own, EUR/t.
    pub fn market_carbon_price(&self, year: f64) -> f64 {
        self.market_carbon_price_by_year
            .as_ref()
            .map_or(self.market_carbon_price_eur_t.value, |c| at(&c.value, year))
    }

    /// Thermal capacity of a year.
    pub fn fleet(&self, year: f64) -> Vec<Fleet> {
        self.thermal
            .iter()
            .map(|(fuel, t)| Fleet {
                fuel: fuel.clone(),
                capacity_mw: at(&t.value.points, year),
                heat_led_share: t.value.heat_led_share,
            })
            .collect()
    }
}

fn at(points: &[(f64, f64)], x: f64) -> f64 {
    let k = points.partition_point(|p| p.0 <= x);
    if k == 0 {
        return points[0].1;
    }
    let a = points[k - 1];
    points
        .get(k)
        .map_or(a.1, |b| a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0))
}
