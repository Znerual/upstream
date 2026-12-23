//! Joins the hourly balance with the seasonal energy system (`energy.rs`): the season's consumption,
//! wind, solar and hydropower by hour, balanced once with the player's levers and once without.
//! Off unless `regions/<region>/power_balance.toml` says `enabled = true`.
//!
//! - Consumption: the season's consumption of `energy.rs` (with its degree-day response) less the
//!   share that is losses of pumped storage, spread over the hours by day type and temperature.
//! - Wind and solar: the hourly generation of the adapter. The renewables programme adds plants with
//!   the same hours: the series grow by the programme over the year's wind and solar generation.
//! - Hydropower: run of river by day; the release of the storage plants by day is the inflow of the
//!   store of the balance, which moves it between the hours and ends the season on its start level.
//!   The peak energy that the peaking limit moves runs flat through the day.
//! - Must run: biomass and the generation that the record's balance does not name (coke-oven and
//!   blast-furnace gas), constant over the year.
//! - Thermal plants: capacity by year and fuel, at the higher of the market's carbon price of the
//!   record and the player's.
//! - Prices: fuel, carbon and the neighbours' electricity by year (`prices.rs`) with
//!   `prices_by_year = true`, else the constants of `power_balance.toml`. They count in both runs, so the
//!   price index shows the player's levers only.
//!
//! Years before the first thermal capacity of the country's table keep the seasonal balance.

use serde::{Deserialize, Serialize};

use super::prices::Prices;
use super::profile::{foreign_price, heat_factor, hourly_load, load_days};
use super::{
    BalanceInput, BalanceParams, BalanceResult, CountryPower, PumpedStorage, Reservoirs, balance,
};

const HOURS: usize = 24;

/// Parameters of the hourly balance of a country.
#[derive(Clone, Debug)]
pub struct HourlyConfig {
    pub params: BalanceParams,
    pub country: CountryPower,
    /// Prices by year; `None`: the constants of the tables.
    pub prices: Option<Prices>,
}

impl HourlyConfig {
    /// `None` without a table or while the country's table does not enable the balance.
    pub fn parse(common: &str, region: &str, prices: &str) -> Result<Option<Self>, String> {
        if common.trim().is_empty() || region.trim().is_empty() {
            return Ok(None);
        }
        let country = CountryPower::parse(region)?;
        let by_year = country.prices_by_year;
        if !country.enabled {
            return Ok(None);
        }
        Ok(Some(Self {
            params: BalanceParams::parse(common)?,
            country,
            prices: if by_year {
                Prices::parse(prices)?
            } else {
                None
            },
        }))
    }

    /// First year with known thermal capacities of every fuel.
    pub fn first_year(&self) -> f64 {
        self.country
            .thermal
            .values()
            .map(|t| t.value.points[0].0)
            .fold(f64::NEG_INFINITY, f64::max)
    }
}

/// Weather-driven part of a season, by the adapter. Days from `first_day`, hours in winter time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SeasonHours {
    /// Days since 1970-01-01.
    pub first_day: i64,
    /// Mean temperature of every day, weighted by the population, degrees C.
    pub temperatures_c: Vec<f64>,
    /// Generation of the plants of the year without the programme, MW by hour.
    pub wind_mw: Vec<f64>,
    pub pv_mw: Vec<f64>,
    /// After the last year of the energy record: that generation over the one the plants of the
    /// record's last year would give in the same weather; 1 in the record.
    #[serde(default = "one")]
    pub fleet_growth: f64,
    /// Generation of the player's parks, MW by hour (empty: none).
    #[serde(default)]
    pub park_wind_mw: Vec<f64>,
    #[serde(default)]
    pub park_pv_mw: Vec<f64>,
    /// Run of river (with small plants and the rest of the country) and release of the storage
    /// plants by day, MWh: with the player's levers and without.
    pub river_mwh: Vec<f64>,
    pub river_ref_mwh: Vec<f64>,
    pub storage_mwh: Vec<f64>,
    pub storage_ref_mwh: Vec<f64>,
}

fn one() -> f64 {
    1.0
}

impl SeasonHours {
    /// Checks the lengths and values of the series.
    pub fn check(&self) -> Result<(), String> {
        let n = self.temperatures_c.len();
        let hourly = [&self.wind_mw, &self.pv_mw];
        let parks = [&self.park_wind_mw, &self.park_pv_mw];
        let daily = [
            &self.river_mwh,
            &self.river_ref_mwh,
            &self.storage_mwh,
            &self.storage_ref_mwh,
        ];
        let good = |v: &Vec<f64>, len: usize| {
            v.len() == len && v.iter().all(|x| x.is_finite() && *x >= 0.0)
        };
        if n == 0
            || !(self.fleet_growth.is_finite() && self.fleet_growth > 0.0)
            || !self.temperatures_c.iter().all(|t| t.is_finite())
            || !hourly.iter().all(|v| good(v, n * HOURS))
            || !parks.iter().all(|v| v.is_empty() || good(v, n * HOURS))
            || !daily.iter().all(|v| good(v, n))
        {
            return Err("hourly balance: a series of the season is short or not a number".into());
        }
        Ok(())
    }
}

/// What the seasonal energy system adds to the hours.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeasonDrivers {
    pub year: i32,
    /// Consumption with the losses of pumped storage, GWh.
    pub demand_gwh: f64,
    /// Biomass and generation the record does not name, GWh.
    pub must_run_gwh: f64,
    /// Programme over the year's wind and solar generation.
    pub programme_ratio: f64,
    /// Player's pumped storage, MW, and carbon price, EUR/t.
    pub pumped_mw: f64,
    pub carbon_price_eur_t: f64,
    /// Peak energy of the storage plants that the peaking limit moved, GWh.
    pub peak_shift_gwh: f64,
}

impl SeasonDrivers {
    /// The same season without the player's levers.
    pub fn baseline(&self) -> Self {
        Self {
            programme_ratio: 0.0,
            pumped_mw: 0.0,
            carbon_price_eur_t: 0.0,
            peak_shift_gwh: 0.0,
            ..*self
        }
    }
}

/// Input of [`balance`] for the season; `levers` selects the hydropower with the player's levers.
pub fn season_input(
    cfg: &HourlyConfig,
    s: &SeasonHours,
    d: &SeasonDrivers,
    levers: bool,
) -> Result<BalanceInput, String> {
    s.check()?;
    let (p, c) = (&cfg.params, &cfg.country);
    let days = s.temperatures_c.len();
    let n = days * HOURS;
    let load_mw = hourly_load(
        &p.load_shape.value,
        d.demand_gwh.max(0.0) * 1000.0 * (1.0 - c.pumping_loss_share.value),
        &load_days(s.first_day, &s.temperatures_c, &c.holidays.value),
    );
    // The programme grows the fleet of the country, the parks stand at their own sites.
    let grown = |v: &[f64], parks: &[f64]| -> Vec<f64> {
        let mut out: Vec<f64> = v.iter().map(|x| x * (1.0 + d.programme_ratio)).collect();
        if levers {
            out.iter_mut().zip(parks).for_each(|(o, p)| *o += p);
        }
        out
    };
    let (wind_mw, pv_mw) = (
        grown(&s.wind_mw, &s.park_wind_mw),
        grown(&s.pv_mw, &s.park_pv_mw),
    );
    let (river, storage) = if levers {
        (&s.river_mwh, &s.storage_mwh)
    } else {
        (&s.river_ref_mwh, &s.storage_ref_mwh)
    };
    // The energy the peaking limit moved runs through the day like run of river.
    let total: f64 = storage.iter().sum();
    let flat = if total > 0.0 {
        (d.peak_shift_gwh.max(0.0) * 1000.0 / total).min(1.0)
    } else {
        0.0
    };
    let heat = heat_factor(
        &s.temperatures_c,
        p.heat_led_base_share.value,
        c.normal_heating_degree_days.value,
    );
    let prices = cfg.prices.as_ref().map(|t| t.at(d.year));
    let market_carbon = match prices {
        Some(_) => c.market_carbon_price(f64::from(d.year)),
        None => c.market_carbon_price_eur_t.value,
    };
    let carbon = market_carbon.max(d.carbon_price_eur_t);
    let pumped_mw = d.pumped_mw.max(0.0);
    // The player's pumped storage has the hours of storage of the country's.
    let turbine = c.pumped_turbine_mw.value;
    let pumped_mwh = c.pumped_energy_mwh.value
        * if turbine > 0.0 {
            1.0 + pumped_mw / turbine
        } else {
            1.0
        };
    let input = BalanceInput {
        // The neighbours do not follow the player's programme and parks.
        foreign_price_eur_mwh: foreign_price(
            &p.foreign_price_shape.value,
            prices.map_or(p.foreign_price_eur_mwh.value, |y| y.foreign),
            &load_mw,
            &s.wind_mw,
            &s.pv_mw,
        ),
        load_mw,
        run_of_river_mw: river
            .iter()
            .zip(storage)
            .flat_map(|(r, q)| [(r + flat * q) / HOURS as f64; HOURS])
            .collect(),
        wind_mw,
        pv_mw,
        must_run_mw: vec![d.must_run_gwh.max(0.0) * 1000.0 / n as f64; n],
        storage_inflow_mwh: storage.iter().map(|q| (1.0 - flat) * q).collect(),
        storage: Reservoirs {
            power_mw: c.storage_power_mw.value,
            energy_mwh: c.storage_energy_mwh.value,
            start_mwh: 0.5 * c.storage_energy_mwh.value,
            end_mwh: None,
        },
        pumped: PumpedStorage {
            turbine_mw: turbine + pumped_mw,
            pump_mw: c.pumped_pump_mw.value + pumped_mw,
            energy_mwh: pumped_mwh,
            start_mwh: 0.5 * pumped_mwh,
            end_mwh: None,
            pump_efficiency: p.pump_efficiency.value,
            turbine_efficiency: p.turbine_efficiency.value,
        },
        thermal: p.plants(&c.fleet(f64::from(d.year)), prices, carbon, &heat)?,
        import_capacity_mw: c.import_capacity_mw.value,
        export_capacity_mw: c.export_capacity_mw.value,
        // The value of the parks' power needs the price of every hour.
        keep_hours: levers && (!s.park_wind_mw.is_empty() || !s.park_pv_mw.is_empty()),
    };
    input.check()?;
    Ok(input)
}

/// The balance of a season with the player's levers and with its hours, computed ahead of the turn (the outage
/// model needs the hours) and handed to [`season_balance`], which then does not compute it again. Lives for
/// one turn and is in no save.
#[derive(Clone, Debug)]
pub struct LeverRun {
    pub input: BalanceInput,
    pub result: BalanceResult,
}

impl LeverRun {
    pub fn new(cfg: &HourlyConfig, s: &SeasonHours, d: &SeasonDrivers) -> Result<Self, String> {
        let mut input = season_input(cfg, s, d, true)?;
        input.keep_hours = true;
        let result = balance(&cfg.params, &input);
        Ok(Self { input, result })
    }

    /// The result for `input`, as `balance` would give it, when this run had the same input. A law or a world
    /// event of the turn may have changed the input since; then `None`. `keep_hours` changes no other value.
    fn result_for(self, input: &BalanceInput) -> Option<BalanceResult> {
        let Self {
            input: mut own,
            mut result,
        } = self;
        own.keep_hours = input.keep_hours;
        if own != *input {
            return None;
        }
        if !input.keep_hours {
            result.hours = None;
        }
        Some(result)
    }
}

/// The season with the player's levers and without them. `ready`: a run with the levers that was computed before
/// with the same `cfg`; it is used when its input is the one of this season.
pub fn season_balance(
    cfg: &HourlyConfig,
    s: &SeasonHours,
    d: &SeasonDrivers,
    ready: Option<LeverRun>,
) -> Result<[BalanceResult; 2], String> {
    let input = season_input(cfg, s, d, true)?;
    Ok([
        ready
            .and_then(|r| r.result_for(&input))
            .unwrap_or_else(|| balance(&cfg.params, &input)),
        balance(&cfg.params, &season_input(cfg, s, &d.baseline(), false)?),
    ])
}

/// Generation of the player's parks (wind, PV), MWh, and the price their power fetches over the mean
/// price of the season: the mean of the hourly prices weighted with their generation. 1 without parks.
pub fn park_generation(s: &SeasonHours, game: &BalanceResult) -> (f64, f64, f64) {
    let (wind, pv) = (
        s.park_wind_mw.iter().sum::<f64>(),
        s.park_pv_mw.iter().sum::<f64>(),
    );
    let Some(h) = &game.hours else {
        return (wind, pv, 1.0);
    };
    let value = |mw: &[f64]| -> f64 { mw.iter().zip(&h.price_eur_mwh).map(|(q, p)| q * p).sum() };
    let even = (wind + pv) * game.mean_price_eur_mwh;
    let ratio = if even > 0.0 {
        (value(&s.park_wind_mw) + value(&s.park_pv_mw)) / even
    } else {
        1.0
    };
    (wind, pv, ratio)
}

/// What the hours add to the mix of a season (`energy::SeasonMix`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HourlyMix {
    pub wind_gwh: f64,
    pub pv_gwh: f64,
    /// Generation the record's balance does not name, GWh.
    pub other_gwh: f64,
    pub import_gwh: f64,
    pub export_gwh: f64,
    pub curtailed_gwh: f64,
    pub unserved_gwh: f64,
    pub unserved_hours: usize,
    pub peak_import_mw: f64,
    /// Mean price of the season with the player's levers and without, EUR/MWh.
    pub price_eur_mwh: f64,
    pub price_base_eur_mwh: f64,
    /// Generation of the player's parks within the wind and PV above, GWh, and the price it
    /// fetched over the mean price.
    #[serde(default)]
    pub park_wind_gwh: f64,
    #[serde(default)]
    pub park_pv_gwh: f64,
    #[serde(default)]
    pub park_price_ratio: f64,
}

#[cfg(test)]
pub(crate) use tests::{config as test_hourly_config, season as test_hours};

#[cfg(test)]
mod tests {
    use super::*;

    const COMMON: &str = include_str!("../../../../regions/common/power_balance.toml");
    const REGION: &str = include_str!("../../../../regions/austria/power_balance.toml");

    const PRICES: &str = include_str!("../../../../regions/austria/energy_prices.csv");

    pub(crate) fn config() -> HourlyConfig {
        HourlyConfig {
            params: BalanceParams::parse(COMMON).unwrap(),
            country: CountryPower::parse(REGION).unwrap(),
            prices: None,
        }
    }

    /// Ninety winter days from 2017-12-01.
    pub(crate) fn season() -> SeasonHours {
        let days = 90;
        let river = vec![60_000.0; days];
        let storage = vec![25_000.0; days];
        SeasonHours {
            first_day: 17_501,
            temperatures_c: (0..days).map(|d| 2.0 - (d % 9) as f64).collect(),
            wind_mw: (0..days * 24).map(|h| (h % 131) as f64 * 15.0).collect(),
            pv_mw: (0..days * 24)
                .map(|h| {
                    if (9..16).contains(&(h % 24)) {
                        400.0
                    } else {
                        0.0
                    }
                })
                .collect(),
            fleet_growth: 1.0,
            park_wind_mw: Vec::new(),
            park_pv_mw: Vec::new(),
            river_mwh: river.clone(),
            river_ref_mwh: river,
            storage_mwh: storage.clone(),
            storage_ref_mwh: storage,
        }
    }

    fn drivers() -> SeasonDrivers {
        SeasonDrivers {
            year: 2018,
            demand_gwh: 20_000.0,
            must_run_gwh: 1_900.0,
            ..SeasonDrivers::default()
        }
    }

    #[test]
    fn the_shipped_table_leaves_the_balance_off() {
        assert!(
            HourlyConfig::parse(COMMON, REGION, PRICES)
                .unwrap()
                .is_none()
        );
        assert!(HourlyConfig::parse(COMMON, "", "").unwrap().is_none());
        let on = REGION.replacen("enabled = false", "enabled = true", 1);
        let cfg = HourlyConfig::parse(COMMON, &on, PRICES).unwrap().unwrap();
        assert_eq!(cfg.first_year(), 2015.0);
    }

    #[test]
    fn a_season_without_levers_equals_its_baseline_and_closes() {
        let (cfg, s, d) = (config(), season(), drivers());
        let [a, b] = season_balance(&cfg, &s, &d, None).unwrap();
        assert_eq!(a, b);
        let supply = a.must_run_mwh
            + a.run_of_river_mwh
            + a.wind_mwh
            + a.pv_mwh
            + a.storage_mwh
            + a.pumped_out_mwh
            - a.pumped_in_mwh
            + a.thermal_total_mwh()
            + a.net_import_mwh()
            - a.curtailed_mwh
            + a.unserved_mwh;
        assert!(
            (supply - a.load_mwh).abs() < 1e-6 * a.load_mwh,
            "{supply} {}",
            a.load_mwh
        );
        assert!((a.load_mwh - 20.0e6 * (1.0 - 0.021)).abs() < 1.0);
    }

    /// A run handed over gives the same bits as a new one, with and without parks (which need the hours), and
    /// only for its own input.
    #[test]
    fn a_run_handed_over_equals_a_new_one() {
        let (cfg, d) = (config(), drivers());
        let mut parks = season();
        parks.park_wind_mw = vec![120.0; parks.wind_mw.len()];
        parks.park_pv_mw = parks.pv_mw.clone();
        let other = SeasonDrivers {
            carbon_price_eur_t: 150.0,
            programme_ratio: 0.2,
            ..d
        };
        // `Debug` writes the shortest digits that give the number back, and the sign of zero.
        let bits = |r: &[BalanceResult; 2]| format!("{r:?}");
        for s in [season(), parks] {
            let ready = LeverRun::new(&cfg, &s, &d).unwrap();
            assert!(ready.result.hours.is_some());
            for now in [d, other] {
                let new = season_balance(&cfg, &s, &now, None).unwrap();
                let handed = season_balance(&cfg, &s, &now, Some(ready.clone())).unwrap();
                assert_eq!(bits(&new), bits(&handed));
                let input = season_input(&cfg, &s, &now, true).unwrap();
                assert_eq!(ready.clone().result_for(&input).is_some(), now == d);
            }
        }
    }

    #[test]
    fn levers_move_the_balance_the_right_way() {
        let (cfg, s, d) = (config(), season(), drivers());
        let run = |d: SeasonDrivers| season_balance(&cfg, &s, &d, None).unwrap();
        let [_, base] = run(d);
        let [wind, still] = run(SeasonDrivers {
            programme_ratio: 1.0,
            ..d
        });
        assert_eq!(still, base);
        assert!(wind.emissions_t < base.emissions_t);
        assert!(wind.net_import_mwh() < base.net_import_mwh());
        assert!(wind.mean_price_eur_mwh < base.mean_price_eur_mwh);
        let [carbon, _] = run(SeasonDrivers {
            carbon_price_eur_t: 100.0,
            ..d
        });
        assert!(carbon.emissions_t < base.emissions_t);
        assert!(carbon.net_import_mwh() > base.net_import_mwh());
        assert!(carbon.mean_price_eur_mwh > base.mean_price_eur_mwh);
        // Below the market's carbon price of the record the law changes nothing.
        let [low, _] = run(SeasonDrivers {
            carbon_price_eur_t: 5.0,
            ..d
        });
        assert_eq!(low, base);
        let [flat, _] = run(SeasonDrivers {
            peak_shift_gwh: 1_000.0,
            ..d
        });
        assert!(flat.cost_eur > base.cost_eur);
        let [pumped, _] = run(SeasonDrivers {
            pumped_mw: 1_000.0,
            ..d
        });
        assert!(pumped.cost_eur < base.cost_eur);
    }

    #[test]
    fn parks_displace_plants_and_imports_and_count_in_the_run_with_levers_only() {
        let cfg = config();
        let mut s = season();
        let [none, base] = season_balance(&cfg, &s, &drivers(), None).unwrap();
        assert_eq!(none, base);
        s.park_wind_mw = s.wind_mw.iter().map(|x| 0.2 * x).collect();
        s.park_pv_mw = s.pv_mw.iter().map(|x| 0.5 * x).collect();
        let [game, again] = season_balance(&cfg, &s, &drivers(), None).unwrap();
        assert_eq!(again, base, "the reference has no parks");
        let (wind, pv, ratio) = park_generation(&s, &game);
        let more = game.wind_mwh + game.pv_mwh - base.wind_mwh - base.pv_mwh;
        assert!((wind + pv - more).abs() < 1e-6 * more);
        assert!(ratio > 0.5 && ratio < 1.5, "{ratio}");
        assert!(game.thermal_total_mwh() < base.thermal_total_mwh());
        assert!(game.mean_price_eur_mwh < base.mean_price_eur_mwh);
        // Energy: what the parks give, the other sources give less.
        let rest = |r: &BalanceResult| {
            r.thermal_total_mwh() + r.net_import_mwh() + r.storage_mwh + r.pumped_out_mwh
                - r.pumped_in_mwh
                - r.curtailed_mwh
        };
        assert!((rest(&base) - rest(&game) - more).abs() < 1e-3 * more);
        s.park_pv_mw.pop();
        assert!(season_balance(&cfg, &s, &drivers(), None).is_err());
    }

    #[test]
    fn the_prices_of_the_year_move_the_gas_plants() {
        let s = season();
        let cfg = HourlyConfig {
            prices: Prices::parse(PRICES).unwrap(),
            ..config()
        };
        let run = |year: i32| {
            let d = SeasonDrivers { year, ..drivers() };
            let [a, b] = season_balance(&cfg, &s, &d, None).unwrap();
            assert_eq!(a, b, "prices are no lever of the player");
            a
        };
        let input = |year: i32| {
            let d = SeasonDrivers { year, ..drivers() };
            season_input(&cfg, &s, &d, true).unwrap()
        };
        // Gas at 16.26 EUR/MWh in 2019: 2 + 16.26 / 0.55 + 0.37 x 24.65 EUR/t.
        let gas = |i: &BalanceInput| i.thermal.iter().find(|t| t.fuel == "gas").cloned().unwrap();
        let plant = gas(&input(2019));
        assert!(
            (plant.marginal_cost_eur_mwh - 40.68).abs() < 0.02,
            "{plant:?}"
        );
        // The years after the table keep its last prices.
        assert_eq!(
            gas(&input(2060)).marginal_cost_eur_mwh,
            gas(&input(2026)).marginal_cost_eur_mwh
        );
        assert!(run(2022).mean_price_eur_mwh > 3.0 * run(2019).mean_price_eur_mwh);
        // With the same capacity: gas was dear against imports in 2015 and cheap in 2019.
        assert!(run(2019).thermal_total_mwh() > run(2015).thermal_total_mwh());
    }

    #[test]
    fn a_short_series_is_an_error() {
        let mut s = season();
        s.wind_mw.pop();
        assert!(season_balance(&config(), &s, &drivers(), None).is_err());
        let mut s = season();
        s.river_mwh[3] = f64::NAN;
        assert!(season_balance(&config(), &s, &drivers(), None).is_err());
    }
}
