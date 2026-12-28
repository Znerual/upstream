//! Electricity mix of the country: hydropower from the simulation, wind and solar, biomass,
//! thermal plants and net imports, with their emissions, the electricity price and the budget
//! lines of the water fund (roadmap item 15, `docs/modules/hydropower.md`, "Energy system").
//!
//! Money in million EUR at 2020 prices, energy in GWh per season (4 seasons a year), emissions
//! in Mt CO2 per season, prices in EUR per MWh, carbon price in EUR per t CO2.
//!
//! # The season's mix
//!
//! The record of the country (`regions/<region>/energy_history.csv`, Statistik Austria energy
//! balances 1970 to the last year, CC BY 4.0) gives per year the domestic consumption `D`, wind and
//! solar `W`, biomass and waste `B`, the fossil generation by fuel and the net imports `M`. The
//! simulation gives the season's hydropower `H` and the reference `H_ref` that the historic plants
//! would have given under the same weather without the player's levers (no new plants, no
//! residual-flow or peaking law). The baseline of the season (season shares `d_s`, `w_s`):
//!
//! - residual `R_b = d_s D - H_ref - w_s W - B / 4`, thermal `T_b = theta R_b` with the record's
//!   thermal share of its residual `theta = T / (D - H - W - B)` of the year (so the baseline
//!   gives the recorded thermal generation when the simulated hydropower is the recorded one;
//!   at most 1),
//!   net imports `M_b = R_b - T_b` (they also take the pumping losses and the other sources);
//! - the player's levers change the supply by `dS = (H - H_ref) + w_s W_add` (hydropower and the
//!   renewables programme `W_add`), so `R = R_b - dS`; thermal takes `theta_m` of the change
//!   (`thermal_share_of_change`), imports the rest: `T = max(0, T_b - theta_m dS)`;
//! - a carbon price `c` moves a share `f(c) = f_max (1 - exp(-c / c_imp))` of the thermal
//!   generation to imports and switches the fuels: coal and lignite shares times
//!   `exp(-c / c_coal)`, oil times `exp(-c / c_oil)`, gas takes the rest;
//! - emissions `P = T sum_f share_f EF_f` (direct emission factors of the fuels), `P_b` likewise
//!   for the baseline without levers; the price index `p = 1 + pass EF_th c / p_ref`.
//!
//! The season's consumption is `d_s D + D (h dHDD / HDD_n + c dCDD / CDD_n)` (degree-day method):
//! the heating share `h` of the annual consumption follows the heating degree days, the cooling
//! share `c` the cooling degree days (Eurostat definition: `18 - T` on days with a mean
//! temperature `T` at most 15 C, `T - 21` on days of at least 24 C), with `dHDD`, `dCDD` the
//! degree days of the season against the weather the consumption belongs to (the observed weather
//! of the same days while the season lies in the weather record, so the record stays the record;
//! the normal of the record after it) and `HDD_n`, `CDD_n` the normal annual sums (`[weather]` of
//! `energy.toml`; the adapter measures the degree days).
//!
//! Years after the record continue from the last record year: consumption grows by
//! `projection.demand_growth`, wind and solar by `projection.wind_solar_gwh_per_year`, the fuel
//! shares and `theta` stay. Years before the record start from the first record year: consumption
//! scaled by GDP with the elasticity `early.gdp_elasticity` (`gdp.rs`), wind and solar zero, the
//! fuel shares of `early`.
//!
//! # Emissions in the climate layer
//!
//! The country's greenhouse-gas path of the climate layer (`bau`, PRIMAP-hist to the record) holds
//! the power sector of the baseline. The game replaces it by the mix: the annual emissions are
//! `bau + (P - P_b) - e(c) (bau - P_b)`, with the effect of the carbon price on the rest of the
//! economy `e(c) = e_max (1 - exp(-c / c_np))` ([`EnergyEmissions::multiplier`]). Imports count
//! abroad (national inventory rule).

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::data::{Config, PolicyKind, Status};
use crate::power_balance::season::{
    HourlyConfig, HourlyMix, LeverRun, SeasonDrivers, SeasonHours, park_generation, season_balance,
};
use crate::state::CountryState;
use crate::summary::SeasonSummary;

/// Seasons per year.
const Q: f64 = 4.0;

/// Direct emission factors of the fuels, t CO2 per MWh of electricity.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmissionFactors {
    pub hard_coal: f64,
    pub lignite: f64,
    pub oil: f64,
    pub gas: f64,
}

/// Shares of the fossil generation by fuel (sum 1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct FuelShares {
    pub hard_coal: f64,
    pub lignite: f64,
    pub oil: f64,
    pub gas: f64,
}

impl FuelShares {
    fn normalized(self) -> Self {
        let s = self.hard_coal + self.lignite + self.oil + self.gas;
        if s <= 0.0 {
            return Self {
                gas: 1.0,
                ..Self::default()
            };
        }
        Self {
            hard_coal: self.hard_coal / s,
            lignite: self.lignite / s,
            oil: self.oil / s,
            gas: self.gas / s,
        }
    }

    /// Mean emission factor, t CO2 per MWh.
    pub fn factor(&self, ef: &EmissionFactors) -> f64 {
        self.hard_coal * ef.hard_coal
            + self.lignite * ef.lignite
            + self.oil * ef.oil
            + self.gas * ef.gas
    }
}

/// Carbon-price responses (game design, `regions/common/energy.toml`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarbonParams {
    /// Price scale of the switch away from coal and lignite, and from oil, EUR/t.
    pub coal_switch_eur_t: f64,
    pub oil_switch_eur_t: f64,
    /// Largest share of the thermal generation moved to imports, and its price scale.
    pub import_shift_max: f64,
    pub import_shift_eur_t: f64,
    /// Largest cut of the emissions outside the power sector, and its price scale.
    pub nonpower_cut_max: f64,
    pub nonpower_cut_eur_t: f64,
    /// Share of the carbon cost of the thermal plants passed into the price.
    pub pass_through: f64,
}

/// Parameters of the energy system (`regions/common/energy.toml`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnergyParams {
    /// Shares of the year's consumption and of wind and solar by season (winter, spring, summer,
    /// autumn).
    pub demand_season_share: [f64; 4],
    pub wind_solar_season_share: [f64; 4],
    pub emission_factors: EmissionFactors,
    /// Emission factor of the imports (shown, not counted), t CO2 per MWh.
    pub import_emission_factor: f64,
    /// Share of a change of the supply that thermal plants take (the rest is imports).
    pub thermal_share_of_change: f64,
    pub carbon: CarbonParams,
    /// Reference wholesale price, EUR/MWh.
    pub reference_price_eur_mwh: f64,
    /// Share of the per-m3 running cost of the water network that is electricity.
    pub network_energy_share: f64,
    /// After the record: growth of the consumption per year (share) and of wind and solar, GWh
    /// per year.
    pub demand_growth: f64,
    pub wind_solar_gwh_per_year: f64,
    /// Before the record: GDP elasticity of the consumption and the fuel shares.
    pub early_gdp_elasticity: f64,
    pub early_fuels: FuelShares,
    /// Renewables programme: wind and solar added per year at full level, GWh; the market
    /// premium the fund pays per MWh of the programme's generation in 2020 and its yearly decline
    /// (share); the fund's share of it.
    pub renewables_gwh_per_year: f64,
    pub renewables_premium_eur_mwh: f64,
    pub renewables_premium_decline: f64,
    pub renewables_fund_share: f64,
    /// Plants the player built: share of their sales the fund keeps, operating cost per MWh.
    pub sales_fund_share: f64,
    pub sales_opex_eur_mwh: f64,
    /// Peak plants that replace lost peak hydropower: emission factor, t CO2 per MWh.
    pub peak_emission_factor: f64,
    /// Pumped storage the player built: full-load hours of turbine operation a year and the
    /// round-trip efficiency (pumping energy comes from imports and base load).
    pub pumped_full_load_hours: f64,
    pub pumped_round_trip: f64,
    /// Response of the consumption to the degree days of the season (`[weather]`; none without).
    #[serde(default)]
    pub weather: Option<WeatherParams>,
    pub status: Status,
    pub source: String,
}

/// Degree-day response of the consumption (`[weather]` of `energy.toml`, module documentation).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherParams {
    /// Share of the annual consumption that follows the heating degree days, and the one that
    /// follows the cooling degree days.
    pub heating_share: f64,
    pub cooling_share: f64,
    /// Heat pumps after the record (none: the heating share stays).
    #[serde(default)]
    pub heat_pumps: Option<HeatPumps>,
    /// Devices for cooling grow with the climate (none: the cooling share stays).
    #[serde(default)]
    pub cooling_growth: Option<CoolingGrowth>,
    pub status: Status,
    pub source: String,
}

/// Stock of heating heat pumps after the record (`docs/research/food-spikes-heat-pumps.md`): their electricity joins the
/// part of the consumption that follows the heating degree days. The growth of the consumption itself holds them already.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeatPumps {
    /// Year and stock, thousands; linear between the years, constant outside.
    pub stock_thousands: Vec<(i32, f64)>,
    /// Electricity for room heating of a heat pump added, MWh a year.
    pub mwh_each: f64,
    pub status: Status,
    pub source: String,
}

impl HeatPumps {
    fn stock(&self, year: i32) -> f64 {
        let t = &self.stock_thousands;
        let i = t.partition_point(|p| p.0 <= year);
        match (i.checked_sub(1).map(|i| t[i]), t.get(i)) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * f64::from(year - a.0) / f64::from(b.0 - a.0),
            (Some(a), None) => a.1,
            (None, b) => b.map_or(0.0, |b| b.1),
        }
    }

    /// Electricity a year of the heat pumps added since the year `since`, GWh.
    pub fn added_gwh(&self, since: i32, year: i32) -> f64 {
        if year <= since {
            return 0.0;
        }
        (self.stock(year) - self.stock(since)) * self.mwh_each
    }
}

/// Response of the consumption to a cooling degree day, which grows with the climate of the last years because more people
/// own devices (`docs/research/water-demand-round-2.md`, part C). It takes the place of the cooling share.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoolingGrowth {
    /// Share of a mean day's consumption for each cooling degree day: `base + per_degree_day C`, with `C` the mean yearly degree
    /// days of the last `years` years, at most `most_degree_days`.
    pub base: f64,
    pub per_degree_day: f64,
    pub most_degree_days: f64,
    pub years: i32,
    pub status: Status,
    pub source: String,
}

impl CoolingGrowth {
    pub fn response(&self, climate: f64) -> f64 {
        self.base + self.per_degree_day * climate.clamp(0.0, self.most_degree_days)
    }
}

/// One year of the record.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryYear {
    pub year: i32,
    pub demand_gwh: f64,
    pub hydro_gwh: f64,
    pub wind_solar_gwh: f64,
    pub biomass_gwh: f64,
    pub fuels_gwh: FuelShares,
    pub net_imports_gwh: f64,
}

impl HistoryYear {
    fn thermal_gwh(&self) -> f64 {
        let f = &self.fuels_gwh;
        f.hard_coal + f.lignite + f.oil + f.gas
    }
}

/// The energy tables of a country.
#[derive(Clone, Debug)]
pub struct EnergyConfig {
    pub params: EnergyParams,
    pub history: Vec<HistoryYear>,
    /// Hourly balance in place of the seasonal one (`power_balance::season`), when enabled.
    pub hourly: Option<HourlyConfig>,
}

impl EnergyConfig {
    /// Parses `energy.toml` and the record (`year,demand_gwh,hydro_gwh,wind_solar_gwh,
    /// biomass_gwh,hard_coal_gwh,lignite_gwh,oil_gwh,gas_gwh,net_imports_gwh,source`).
    pub fn parse(toml_text: &str, history_csv: &str) -> Result<Self, String> {
        let params: EnergyParams =
            toml::from_str(toml_text).map_err(|e| format!("energy.toml: {e}"))?;
        let mut lines = history_csv.lines().filter(|l| !l.trim().is_empty());
        let header: Vec<&str> = lines
            .next()
            .ok_or("energy history: empty")?
            .split(',')
            .collect();
        let col = |name: &str| {
            header
                .iter()
                .position(|h| h.trim() == name)
                .ok_or(format!("energy history: no column {name}"))
        };
        let idx = [
            col("year")?,
            col("demand_gwh")?,
            col("hydro_gwh")?,
            col("wind_solar_gwh")?,
            col("biomass_gwh")?,
            col("hard_coal_gwh")?,
            col("lignite_gwh")?,
            col("oil_gwh")?,
            col("gas_gwh")?,
            col("net_imports_gwh")?,
        ];
        let mut history = Vec::new();
        for l in lines {
            let f: Vec<&str> = l.split(',').collect();
            let v = |k: usize| -> Result<f64, String> {
                f.get(idx[k])
                    .and_then(|x| x.trim().parse::<f64>().ok())
                    .ok_or(format!("energy history: bad value in {l:?}"))
            };
            history.push(HistoryYear {
                year: v(0)? as i32,
                demand_gwh: v(1)?,
                hydro_gwh: v(2)?,
                wind_solar_gwh: v(3)?,
                biomass_gwh: v(4)?,
                fuels_gwh: FuelShares {
                    hard_coal: v(5)?,
                    lignite: v(6)?,
                    oil: v(7)?,
                    gas: v(8)?,
                },
                net_imports_gwh: v(9)?,
            });
        }
        history.sort_by_key(|h| h.year);
        if history.is_empty() {
            return Err("energy history: no years".into());
        }
        let p = &params;
        for s in [p.demand_season_share, p.wind_solar_season_share] {
            if (s.iter().sum::<f64>() - 1.0).abs() > 1e-6 {
                return Err("energy.toml: season shares must add up to 1".into());
            }
        }
        if p.source.trim().is_empty() {
            return Err("energy.toml: empty source".into());
        }
        Ok(Self {
            params,
            history,
            hourly: None,
        })
    }

    /// Thermal generation of the last year of the record by fuel, GWh.
    pub fn last_record_fuels(&self) -> FuelShares {
        self.history.last().expect("not empty").fuels_gwh
    }

    /// The record year, or the year carried before or after the record (module documentation).
    pub fn year(&self, year: i32, cfg: &Config) -> HistoryYear {
        let first = &self.history[0];
        let last = self.history.last().expect("not empty");
        if year < first.year {
            let gdp = |y: i32| cfg.gdp.as_ref().map_or(1.0, |g| g.at(f64::from(y) + 0.5));
            let scale = (gdp(year) / gdp(first.year)).powf(self.params.early_gdp_elasticity);
            let thermal = first.thermal_gwh() * scale;
            let f = self.params.early_fuels.normalized();
            return HistoryYear {
                year,
                demand_gwh: first.demand_gwh * scale,
                hydro_gwh: first.hydro_gwh * scale,
                wind_solar_gwh: 0.0,
                biomass_gwh: first.biomass_gwh * scale,
                fuels_gwh: FuelShares {
                    hard_coal: f.hard_coal * thermal,
                    lignite: f.lignite * thermal,
                    oil: f.oil * thermal,
                    gas: f.gas * thermal,
                },
                net_imports_gwh: first.net_imports_gwh * scale,
            };
        }
        if year > last.year {
            let n = f64::from(year - last.year);
            let growth = (1.0 + self.params.demand_growth).powf(n);
            return HistoryYear {
                year,
                demand_gwh: last.demand_gwh * growth,
                hydro_gwh: last.hydro_gwh,
                wind_solar_gwh: last.wind_solar_gwh + n * self.params.wind_solar_gwh_per_year,
                biomass_gwh: last.biomass_gwh,
                fuels_gwh: last.fuels_gwh,
                net_imports_gwh: last.net_imports_gwh,
            };
        }
        self.history
            .iter()
            .find(|h| h.year == year)
            .cloned()
            .unwrap_or_else(|| last.clone())
    }
}

/// What the simulation tells the energy system about the season (`SeasonSummary::energy`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EnergySummary {
    /// Season of the year: 0 winter, 1 spring, 2 summer, 3 autumn.
    pub season_in_year: usize,
    /// Label year of the season (winter counts to the year of its January); 0 = the state's
    /// year.
    pub year: i32,
    /// National hydropower generation of the season with the player's levers, GWh.
    pub hydro_gwh: f64,
    /// The same without the levers (historic plants, no laws), GWh.
    pub hydro_ref_gwh: f64,
    /// Generation of the plants the player built, GWh (sold for the fund).
    pub player_plants_gwh: f64,
    /// Share of the hydropower-affected river days in poor state (residual flow below a tenth of
    /// the mean flow or a peak-to-base ratio above the poor threshold), 0 to 1.
    pub river_stress: f64,
    /// Share of the generation the residual-flow and peaking laws cost, 0 to 1.
    pub hydro_loss_share: f64,
    /// Pumped-storage capacity the player built, MW.
    pub pumped_mw: f64,
    /// Energy of the storage plants that the peaking limit moved out of the peak hours, GWh
    /// (peak gas plants take its place, the off-peak energy replaces imports).
    pub peak_shift_gwh: f64,
    /// Heating and cooling degree days of the season against the weather the consumption of the
    /// record belongs to (the observed weather of the same days in the record, the normal after
    /// it), K d; and the normal annual sums, K d (`degree_days`, module documentation).
    #[serde(default)]
    pub hdd_anomaly: f64,
    #[serde(default)]
    pub cdd_anomaly: f64,
    #[serde(default)]
    pub hdd_normal_year: f64,
    #[serde(default)]
    pub cdd_normal_year: f64,
    /// Electricity a year of the heat pumps added since the record, GWh; it follows the heating degree days.
    #[serde(default)]
    pub heat_pump_gwh: f64,
    /// Cooling degree days of the season itself and against their reference, K d, both over the units of the player's country alone.
    #[serde(default)]
    pub cdd_season: f64,
    #[serde(default)]
    pub cdd_home_anomaly: f64,
    /// Mean yearly cooling degree days of the last years, K d (`EnergyState::cooling_climate`); 0: the cooling share stays.
    #[serde(default)]
    pub cooling_climate: f64,
    /// Hourly wind and solar and daily hydropower for the hourly balance (only when enabled).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<SeasonHours>,
}

/// Change of the season's consumption by its degree days, GWh: `D (h dHDD / HDD_n + c dCDD /
/// CDD_n)` with the annual consumption `D` of the record year (module documentation), and the electricity of the heat
/// pumps added after the record times `dHDD / HDD_n`; zero without `[weather]` or without a normal. With a known climate the
/// cooling part is `D / 365.25 r(C) dCDD` ([`CoolingGrowth`]).
pub fn weather_demand_gwh(p: &EnergyParams, annual_gwh: f64, s: &EnergySummary) -> f64 {
    let Some(w) = &p.weather else {
        return 0.0;
    };
    let term = |share: f64, anomaly: f64, normal: f64| {
        if normal >= 1.0 {
            share * anomaly / normal
        } else {
            0.0
        }
    };
    let cooling = match &w.cooling_growth {
        Some(g) if s.cooling_climate > 0.0 => {
            g.response(s.cooling_climate) * s.cdd_home_anomaly / 365.25
        }
        _ => term(w.cooling_share, s.cdd_anomaly, s.cdd_normal_year),
    };
    annual_gwh * (term(w.heating_share, s.hdd_anomaly, s.hdd_normal_year) + cooling)
        + term(s.heat_pump_gwh, s.hdd_anomaly, s.hdd_normal_year)
}

/// The mix of one season.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SeasonMix {
    pub year: i32,
    pub season_in_year: usize,
    pub demand_gwh: f64,
    pub hydro_gwh: f64,
    pub hydro_ref_gwh: f64,
    pub wind_solar_gwh: f64,
    pub biomass_gwh: f64,
    pub thermal_gwh: f64,
    pub net_imports_gwh: f64,
    /// Turbine output of the player's pumped storage and its pumping losses, GWh.
    pub pumped_gwh: f64,
    pub pumped_loss_gwh: f64,
    /// Fuel shares of the thermal generation.
    pub fuels: FuelShares,
    /// Emissions of the power sector with the player's levers and of the baseline, Mt CO2.
    pub power_mt: f64,
    pub power_base_mt: f64,
    /// Emissions of the imports (abroad), Mt CO2.
    pub import_mt: f64,
    /// Carbon price in force, EUR/t.
    pub carbon_price: f64,
    /// Electricity price index (1 = the reference price without a carbon price).
    pub price_index: f64,
    /// Net imports over consumption (0 when the country exports).
    pub import_share: f64,
    /// Hydropower, wind, solar and biomass over consumption.
    pub renewable_share: f64,
    /// Money of the season: sales of the player's plants kept by the fund, premiums of the
    /// renewables programme, extra electricity cost of the water network, million EUR.
    pub sales_meur: f64,
    pub programme_meur: f64,
    /// Results of the hourly balance (only when enabled).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hourly: Option<HourlyMix>,
}

/// What persists between seasons.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EnergyState {
    /// Annual generation the renewables programme has added so far, GWh per year.
    pub programme_gwh_year: f64,
    /// The last four seasons (annual emissions for the climate layer).
    pub recent: Vec<SeasonMix>,
    /// Heat pumps added after the record follow the weather. Campaigns saved before this existed keep `false`.
    #[serde(default)]
    pub heat_pumps: bool,
    /// The response to heat grows with the climate. Campaigns saved before this existed keep `false`.
    #[serde(default)]
    pub cooling_growth: bool,
    /// Cooling degree days of the last years played, K d.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cooling_years: Vec<(i32, f64)>,
}

impl EnergyState {
    /// The state of a new campaign.
    pub fn new() -> Self {
        Self {
            heat_pumps: true,
            cooling_growth: true,
            ..Self::default()
        }
    }

    /// Electricity a year of the heat pumps added since the record, GWh; 0 in campaigns saved before they were counted.
    pub fn heat_pump_gwh(&self, energy: &EnergyConfig, year: i32) -> f64 {
        let pumps = (energy.params.weather.as_ref()).and_then(|w| w.heat_pumps.as_ref());
        match (pumps, energy.history.last()) {
            (Some(h), Some(last)) if self.heat_pumps => h.added_gwh(last.year, year),
            _ => 0.0,
        }
    }

    /// Mean yearly cooling degree days of the years before `year`, K d: the years played, else those of the `record`. 0 in
    /// campaigns saved before the response grew, without the rule, or without a known year.
    pub fn cooling_climate(
        &self,
        energy: &EnergyConfig,
        year: i32,
        record: impl Fn(i32) -> Option<f64>,
    ) -> f64 {
        let rule = (energy.params.weather.as_ref()).and_then(|w| w.cooling_growth.as_ref());
        let Some(g) = rule.filter(|_| self.cooling_growth) else {
            return 0.0;
        };
        let known: Vec<f64> = (year - g.years..year)
            .filter_map(|y| {
                let played = self.cooling_years.iter().find(|x| x.0 == y);
                // The first year played may have begun in the middle.
                let whole = played.filter(|_| self.cooling_years[0].0 != y);
                whole
                    .map(|x| x.1)
                    .or_else(|| record(y))
                    .or(played.map(|x| x.1))
            })
            .collect();
        if known.is_empty() {
            0.0
        } else {
            known.iter().sum::<f64>() / known.len() as f64
        }
    }

    /// Keeps the degree days of a season for [`Self::cooling_climate`].
    fn keep_cooling(&mut self, energy: &EnergyConfig, year: i32, cdd: f64) {
        let rule = (energy.params.weather.as_ref()).and_then(|w| w.cooling_growth.as_ref());
        let Some(g) = rule.filter(|_| self.cooling_growth) else {
            return;
        };
        match self.cooling_years.last_mut() {
            Some(last) if last.0 == year => last.1 += cdd,
            _ => self.cooling_years.push((year, cdd)),
        }
        self.cooling_years.retain(|x| x.0 >= year - g.years);
    }

    pub fn last(&self) -> Option<&SeasonMix> {
        self.recent.last()
    }

    /// The last `n` seasons, fewer when the campaign is younger.
    pub fn recent(&self, n: usize) -> &[SeasonMix] {
        &self.recent[self.recent.len().saturating_sub(n)..]
    }
}

/// The power-sector change the climate layer applies (module documentation).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EnergyEmissions {
    /// Annual power-sector emissions of the game against the baseline, Mt CO2 (negative = less).
    pub delta_power_mt: f64,
    /// Annual baseline power-sector emissions, Mt CO2.
    pub power_base_mt: f64,
    /// Cut of the emissions outside the power sector by the carbon price, share.
    pub nonpower_cut: f64,
}

impl Default for EnergyEmissions {
    fn default() -> Self {
        Self {
            delta_power_mt: 0.0,
            power_base_mt: 0.0,
            nonpower_cut: 0.0,
        }
    }
}

impl EnergyEmissions {
    /// Factor on the country's path `bau_mt` (Mt CO2e a year): `(bau + dP - e (bau - P_b)) /
    /// bau`, clamped to 0..2.
    pub fn multiplier(&self, bau_mt: f64) -> f64 {
        if bau_mt <= 0.0 {
            return 1.0;
        }
        let rest = (bau_mt - self.power_base_mt).max(0.0);
        ((bau_mt + self.delta_power_mt - self.nonpower_cut * rest) / bau_mt).clamp(0.0, 2.0)
    }
}

/// Carbon price in force, EUR/t (the effective level of the carbon-price law).
pub fn carbon_price(cfg: &Config, st: &CountryState) -> f64 {
    crate::policy::effective_by_kind(cfg, st, PolicyKind::CarbonPrice).max(0.0)
}

fn decay(x: f64, scale: f64) -> f64 {
    if scale > 0.0 { (-x / scale).exp() } else { 1.0 }
}

/// The mix of the season (module documentation). Pure: the programme state is read, not changed.
pub fn season_mix(
    cfg: &Config,
    e: &EnergyConfig,
    year: i32,
    s: &EnergySummary,
    carbon: f64,
    programme_gwh_year: f64,
) -> SeasonMix {
    let p = &e.params;
    let k = s.season_in_year.min(3);
    let h = e.year(year, cfg);
    let demand =
        (h.demand_gwh * p.demand_season_share[k] + weather_demand_gwh(p, h.demand_gwh, s)).max(0.0);
    let wind_base = h.wind_solar_gwh * p.wind_solar_season_share[k];
    let wind_add = programme_gwh_year * p.wind_solar_season_share[k];
    let biomass = h.biomass_gwh / Q;
    // Thermal share of the record's residual, so that the baseline gives the recorded thermal
    // generation when the simulated hydropower equals the recorded one.
    // Before the record the residual is all thermal (the record's hydropower is not known
    // there, the simulation's is used).
    let thermal_y = h.thermal_gwh();
    let residual_y = h.demand_gwh - h.hydro_gwh - h.wind_solar_gwh - h.biomass_gwh;
    let theta = if year < e.history[0].year || residual_y <= 1.0 {
        1.0
    } else {
        (thermal_y / residual_y).clamp(0.0, 1.0)
    };
    let residual_base = demand - s.hydro_ref_gwh - wind_base - biomass;
    let thermal_base = (theta * residual_base).max(0.0);
    let ds = (s.hydro_gwh - s.hydro_ref_gwh) + wind_add;
    let shift = p.carbon.import_shift_max * (1.0 - decay(carbon, p.carbon.import_shift_eur_t));
    let base_thermal = ((thermal_base - p.thermal_share_of_change * ds).max(0.0)) * (1.0 - shift);
    // Peak plants for the peak energy the limit moved; the player's pumped storage replaces peak
    // plants with stored base load (module documentation).
    let pumped = s.pumped_mw.max(0.0) * p.pumped_full_load_hours / Q / 1000.0;
    let pumped_loss = pumped * (1.0 / p.pumped_round_trip.clamp(0.1, 1.0) - 1.0);
    let peak_gas = (s.peak_shift_gwh.max(0.0) - pumped).max(-base_thermal);
    let thermal = (base_thermal + peak_gas).max(0.0);
    let residual = residual_base - ds + pumped_loss;
    let imports = residual - thermal;
    let base = h.fuels_gwh.normalized();
    let coal = decay(carbon, p.carbon.coal_switch_eur_t);
    let oil = decay(carbon, p.carbon.oil_switch_eur_t);
    let mut fuels = FuelShares {
        hard_coal: base.hard_coal * coal,
        lignite: base.lignite * coal,
        oil: base.oil * oil,
        gas: 0.0,
    };
    fuels.gas = (1.0 - fuels.hard_coal - fuels.lignite - fuels.oil).max(0.0);
    let ef = &p.emission_factors;
    // Mean factor of the thermal generation: the fuel mix on the base part, peak plants on the
    // peak part (a negative peak part is peak plants that pumped storage replaced).
    let ef_fuels = fuels.factor(ef);
    let ef_th = if thermal > 0.0 {
        ((base_thermal * ef_fuels + peak_gas * p.peak_emission_factor) / thermal).max(0.0)
    } else {
        ef_fuels
    };
    let renewable = s.hydro_gwh + wind_base + wind_add + biomass;
    let premium = p.renewables_premium_eur_mwh
        * (1.0 - p.renewables_premium_decline).powf(f64::from(year - 2020));
    SeasonMix {
        year,
        season_in_year: k,
        demand_gwh: demand,
        hydro_gwh: s.hydro_gwh,
        hydro_ref_gwh: s.hydro_ref_gwh,
        wind_solar_gwh: wind_base + wind_add,
        biomass_gwh: biomass,
        thermal_gwh: thermal,
        net_imports_gwh: imports,
        pumped_gwh: pumped,
        pumped_loss_gwh: pumped_loss,
        fuels,
        power_mt: thermal * ef_th / 1000.0,
        power_base_mt: thermal_base * base.factor(ef) / 1000.0,
        import_mt: imports.max(0.0) * p.import_emission_factor / 1000.0,
        carbon_price: carbon,
        price_index: 1.0 + p.carbon.pass_through * ef_th * carbon / p.reference_price_eur_mwh,
        import_share: if demand > 0.0 {
            (imports / demand).max(0.0)
        } else {
            0.0
        },
        renewable_share: if demand > 0.0 {
            (renewable / demand).clamp(0.0, 2.0)
        } else {
            0.0
        },
        sales_meur: s.player_plants_gwh
            * (p.reference_price_eur_mwh
                * (1.0 + p.carbon.pass_through * ef_th * carbon / p.reference_price_eur_mwh)
                - p.sales_opex_eur_mwh)
                .max(0.0)
            * p.sales_fund_share
            / 1000.0,
        programme_meur: wind_add * premium.max(0.0) * p.renewables_fund_share / 1000.0,
        hourly: None,
    }
}

/// Generation that the record's balance does not name (coke-oven and blast-furnace gas), GWh a
/// year; after the record that of its last year.
fn other_gwh(e: &EnergyConfig, h: &HistoryYear) -> f64 {
    let last = e.history.last().expect("not empty");
    let h = if h.year > last.year { last } else { h };
    (h.demand_gwh
        - h.hydro_gwh
        - h.wind_solar_gwh
        - h.biomass_gwh
        - h.thermal_gwh()
        - h.net_imports_gwh)
        .max(0.0)
}

impl EnergyConfig {
    /// Generation of a season that the mix does not name (coke-oven and blast-furnace gas), GWh.
    pub fn unnamed_gwh(&self, cfg: &Config, year: i32) -> f64 {
        other_gwh(self, &self.year(year, cfg)) / Q
    }
}

/// What the seasonal mix `m` hands to the hourly balance.
fn drivers(
    cfg: &Config,
    e: &EnergyConfig,
    hours: &SeasonHours,
    s: &EnergySummary,
    programme_gwh_year: f64,
    m: &SeasonMix,
) -> SeasonDrivers {
    let h = e.year(m.year, cfg);
    // Annual generation of the plants without the programme. After the record the capacity is
    // known or held (`power.rs` of the adapter); the projection of the seasonal balance does not count.
    let last = e.history.last().expect("not empty");
    let fleet_gwh = if m.year > last.year {
        last.wind_solar_gwh * hours.fleet_growth
    } else {
        h.wind_solar_gwh
    };
    SeasonDrivers {
        year: m.year,
        demand_gwh: m.demand_gwh,
        must_run_gwh: m.biomass_gwh + other_gwh(e, &h) / Q,
        programme_ratio: if fleet_gwh > 0.0 {
            programme_gwh_year / fleet_gwh
        } else {
            0.0
        },
        pumped_mw: s.pumped_mw,
        carbon_price_eur_t: m.carbon_price,
        peak_shift_gwh: s.peak_shift_gwh,
    }
}

/// The hourly balance of the season ahead of the turn, with its hours, for the outage model (`crate::outage`);
/// laws and the economy of this very turn are not in it yet. Hand it to `turn::resolve_turn_with`: [`step`] uses it
/// if the turn changed nothing in its input. `None` without the hourly balance or before its first year.
pub fn balance_hours(
    cfg: &Config,
    st: &CountryState,
    s: &EnergySummary,
) -> Result<Option<LeverRun>, String> {
    let Some(e) = cfg.energy.as_ref() else {
        return Ok(None);
    };
    let (Some(hourly), Some(hours)) = (&e.hourly, &s.hours) else {
        return Ok(None);
    };
    let year = if s.year != 0 { s.year } else { st.year() };
    if f64::from(year) < hourly.first_year() {
        return Ok(None);
    }
    let programme = st.energy.programme_gwh_year + programme_step(cfg, e, st);
    let mut m = season_mix(cfg, e, year, s, carbon_price(cfg, st), programme);
    m.demand_gwh *= crate::economy2::electricity_factor(cfg, st);
    let d = drivers(cfg, e, hours, s, programme, &m);
    LeverRun::new(hourly, hours, &d).map(Some)
}

/// Replaces the thermal generation, the exchange, wind and solar, the emissions and the price of
/// the seasonal mix `m` by those of the hourly balance (`power_balance::season`). The seasonal mix
/// stays when the balance is off, the season has no hours or lies before the first year of the
/// thermal capacities. `demand_factor` scales the consumption (`economy2::electricity_factor`; 1 without that model).
/// `ready`: the balance of [`balance_hours`].
fn hourly_mix(
    cfg: &Config,
    e: &EnergyConfig,
    s: &EnergySummary,
    programme_gwh_year: f64,
    demand_factor: f64,
    ready: Option<LeverRun>,
    mut m: SeasonMix,
) -> Result<SeasonMix, String> {
    let (Some(hourly), Some(hours)) = (&e.hourly, &s.hours) else {
        return Ok(m);
    };
    if f64::from(m.year) < hourly.first_year() {
        return Ok(m);
    }
    m.demand_gwh *= demand_factor;
    let p = &e.params;
    let d = drivers(cfg, e, hours, s, programme_gwh_year, &m);
    let other = other_gwh(e, &e.year(m.year, cfg)) / Q;
    let [game, base] = season_balance(hourly, hours, &d, ready)?;
    let fleet = hourly.country.fleet(f64::from(m.year));
    let of = |fuel: &str| -> f64 {
        fleet
            .iter()
            .zip(&game.thermal_mwh)
            .filter(|(f, _)| f.fuel == fuel)
            .map(|(_, x)| x)
            .sum()
    };
    let fuels = FuelShares {
        hard_coal: of("hard_coal"),
        lignite: of("lignite"),
        oil: of("oil"),
        gas: of("gas"),
    }
    .normalized();
    let gwh = |mwh: f64| mwh / 1000.0;
    let wind_solar = gwh(game.wind_mwh + game.pv_mwh);
    let net = gwh(game.net_import_mwh());
    let price_index = if base.mean_price_eur_mwh > 0.0 {
        game.mean_price_eur_mwh / base.mean_price_eur_mwh
    } else {
        1.0
    };
    let per_demand = |x: f64| {
        if m.demand_gwh > 0.0 {
            x / m.demand_gwh
        } else {
            0.0
        }
    };
    let (park_wind, park_pv, park_price_ratio) = park_generation(hours, &game);
    let parks = gwh(park_wind + park_pv);
    // The parks sell at the price of their hours, on the terms of the player's hydropower.
    let park_price = p.reference_price_eur_mwh * price_index * park_price_ratio;
    // Generation of the programme by its share in the grown series.
    let programme = (wind_solar - parks) * d.programme_ratio / (1.0 + d.programme_ratio);
    let premium = p.renewables_premium_eur_mwh
        * (1.0 - p.renewables_premium_decline).powf(f64::from(m.year - 2020));
    Ok(SeasonMix {
        wind_solar_gwh: wind_solar,
        thermal_gwh: gwh(game.thermal_total_mwh()),
        net_imports_gwh: net,
        pumped_gwh: gwh(game.pumped_out_mwh),
        pumped_loss_gwh: gwh(game.pumped_in_mwh - game.pumped_out_mwh),
        fuels,
        power_mt: game.emissions_t / 1.0e6,
        power_base_mt: base.emissions_t / 1.0e6,
        import_mt: net.max(0.0) * p.import_emission_factor / 1000.0,
        price_index,
        import_share: per_demand(net).max(0.0),
        renewable_share: per_demand(m.hydro_gwh + wind_solar + m.biomass_gwh).clamp(0.0, 2.0),
        sales_meur: (s.player_plants_gwh
            * (p.reference_price_eur_mwh * price_index - p.sales_opex_eur_mwh).max(0.0)
            + parks * (park_price - p.sales_opex_eur_mwh).max(0.0))
            * p.sales_fund_share
            / 1000.0,
        programme_meur: programme * premium.max(0.0) * p.renewables_fund_share / 1000.0,
        hourly: Some(HourlyMix {
            wind_gwh: gwh(game.wind_mwh),
            pv_gwh: gwh(game.pv_mwh),
            other_gwh: other,
            import_gwh: gwh(game.import_mwh),
            export_gwh: gwh(game.export_mwh),
            curtailed_gwh: gwh(game.curtailed_mwh),
            unserved_gwh: gwh(game.unserved_mwh),
            unserved_hours: game.unserved_hours,
            peak_import_mw: game.peak_import_mw,
            price_eur_mwh: game.mean_price_eur_mwh,
            price_base_eur_mwh: base.mean_price_eur_mwh,
            park_wind_gwh: gwh(park_wind),
            park_pv_gwh: gwh(park_pv),
            park_price_ratio,
        }),
        ..m
    })
}

/// Annual generation that the renewables programme adds in a season, GWh a year.
fn programme_step(cfg: &Config, e: &EnergyConfig, st: &CountryState) -> f64 {
    let level = crate::policy::effective_by_kind(cfg, st, PolicyKind::Renewables).clamp(0.0, 1.0);
    level * e.params.renewables_gwh_per_year / Q
}

/// Advances the energy system by one season: the renewables programme grows with the level of
/// its law, the season's mix is computed and kept. `None` without energy tables. `ready`: the hourly balance of
/// [`balance_hours`], if the caller has it; it saves a run and changes no result.
pub fn step(
    cfg: &Config,
    st: &mut CountryState,
    s: &SeasonSummary,
    ready: Option<LeverRun>,
) -> Option<SeasonMix> {
    let e = cfg.energy.as_ref()?;
    st.energy.programme_gwh_year += programme_step(cfg, e, st);
    let year = if s.energy.year != 0 {
        s.energy.year
    } else {
        st.year()
    };
    let mix = season_mix(
        cfg,
        e,
        year,
        &s.energy,
        carbon_price(cfg, st),
        st.energy.programme_gwh_year,
    );
    let seasonal = mix.clone();
    let factor = crate::economy2::electricity_factor(cfg, st);
    let mix = hourly_mix(
        cfg,
        e,
        &s.energy,
        st.energy.programme_gwh_year,
        factor,
        ready,
        mix,
    )
    .unwrap_or_else(|x| {
        eprintln!("energy: {x}; the season keeps the seasonal balance");
        seasonal
    });
    st.energy.keep_cooling(e, year, s.energy.cdd_season);
    st.energy.recent.push(mix.clone());
    if st.energy.recent.len() > 4 {
        st.energy.recent.remove(0);
    }
    Some(mix)
}

/// The power-sector change of the last four seasons as annual values, for the climate layer.
pub fn emissions(cfg: &Config, st: &CountryState) -> EnergyEmissions {
    let Some(e) = cfg.energy.as_ref() else {
        return EnergyEmissions::default();
    };
    let r = &st.energy.recent;
    if r.is_empty() {
        return EnergyEmissions::default();
    }
    let scale = Q / r.len() as f64;
    let power: f64 = r.iter().map(|m| m.power_mt).sum::<f64>() * scale;
    let base: f64 = r.iter().map(|m| m.power_base_mt).sum::<f64>() * scale;
    let c = &e.params.carbon;
    let price = carbon_price(cfg, st);
    EnergyEmissions {
        delta_power_mt: power - base,
        power_base_mt: base,
        nonpower_cut: c.nonpower_cut_max * (1.0 - decay(price, c.nonpower_cut_eur_t)),
    }
}

/// Extra running cost of the water network from the electricity price of the season, million
/// EUR: the electricity share of the per-m3 cost times the price index above 1.
pub fn network_energy_meur(cfg: &Config, st: &CountryState, s: &SeasonSummary) -> f64 {
    let (Some(e), Some(m)) = (cfg.energy.as_ref(), st.energy.last()) else {
        return 0.0;
    };
    s.billed_m3().max(0.0)
        * cfg.rules.network.eur_per_m3
        * e.params.network_energy_share
        * (m.price_index - 1.0)
        / 1.0e6
}

/// Mean annual mix of the last seasons by source, GWh per year (for the views), keyed by name.
pub fn annual_mix(st: &CountryState) -> BTreeMap<&'static str, f64> {
    let r = &st.energy.recent;
    let scale = if r.is_empty() {
        0.0
    } else {
        Q / r.len() as f64
    };
    let mut m = BTreeMap::new();
    for (k, f) in [
        (
            "hydro",
            (|x: &SeasonMix| x.hydro_gwh) as fn(&SeasonMix) -> f64,
        ),
        ("wind_solar", |x| x.wind_solar_gwh),
        ("biomass", |x| x.biomass_gwh),
        ("thermal", |x| x.thermal_gwh),
        ("net_imports", |x| x.net_imports_gwh),
        ("demand", |x| x.demand_gwh),
    ] {
        m.insert(k, r.iter().map(f).sum::<f64>() * scale);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;
    use crate::state::CountryState;

    fn summary(season: usize, hydro: f64, reference: f64) -> EnergySummary {
        EnergySummary {
            season_in_year: season,
            hydro_gwh: hydro,
            hydro_ref_gwh: reference,
            ..EnergySummary::default()
        }
    }

    /// The balance computed ahead of the turn changes no bit of the turn: neither as it is, nor when the turn has
    /// another input (here: the balance of a state with a larger renewables programme).
    #[test]
    fn a_balance_ahead_of_the_turn_changes_nothing() {
        use crate::power_balance::season::{test_hourly_config, test_hours};
        use crate::{Decisions, resolve_turn, resolve_turn_with};
        let mut cfg = test_config();
        cfg.energy.as_mut().expect("energy").hourly = Some(test_hourly_config());
        let mut st = CountryState::new(&cfg, 7);
        st.season = (2030 - st.start_year) as u32 * crate::state::SEASONS_PER_YEAR;
        let mut s = SeasonSummary::calm(8.0e6);
        s.energy = summary(0, 9_000.0, 9_000.0);
        s.energy.hours = Some(test_hours());
        let mut larger = st.clone();
        larger.energy.programme_gwh_year += 5_000.0;
        let d = Decisions::default();
        let plain = resolve_turn(&cfg, &st, &s, &d);
        assert!(plain.state.energy.last().expect("mix").hourly.is_some());
        let mix = |from: &CountryState| {
            let ready = balance_hours(&cfg, from, &s.energy).unwrap();
            assert!(ready.is_some());
            format!("{:?}", resolve_turn_with(&cfg, &st, &s, &d, ready))
        };
        assert_eq!(mix(&st), format!("{plain:?}"));
        assert_eq!(mix(&larger), format!("{plain:?}"));
    }

    /// Heat pumps count from the end of the record, follow the heating degree days, and stay out of campaigns saved before.
    #[test]
    fn heat_pumps_added_after_the_record_follow_the_weather() {
        let cfg = test_config();
        let e = cfg.energy.as_ref().expect("energy tables of Austria");
        let new = EnergyState::new();
        assert_eq!(new.heat_pump_gwh(e, 2015), 0.0);
        let at = |y| new.heat_pump_gwh(e, y);
        assert!(at(2030) > 1000.0 && at(2050) > at(2030) && at(2100) == at(2060));
        let old: EnergyState = toml::from_str("programme_gwh_year = 0.0\nrecent = []")
            .expect("a state saved before the heat pumps");
        assert_eq!(old.heat_pump_gwh(e, 2050), 0.0);
        let cold = EnergySummary {
            hdd_anomaly: 340.0,
            hdd_normal_year: 3400.0,
            ..summary(0, 0.0, 0.0)
        };
        let warm = EnergySummary {
            heat_pump_gwh: at(2050),
            ..cold.clone()
        };
        let more =
            weather_demand_gwh(&e.params, 1e5, &warm) - weather_demand_gwh(&e.params, 1e5, &cold);
        assert!((more - 0.1 * at(2050)).abs() < 1e-9);
    }

    /// The response to heat grows with the last ten years, stops at the bound, and stays out of campaigns saved before.
    #[test]
    fn the_response_to_heat_grows_with_the_climate() {
        let cfg = test_config();
        let e = cfg.energy.as_ref().expect("energy tables of Austria");
        let w = e.params.weather.as_ref().expect("[weather]");
        let g = w.cooling_growth.as_ref().expect("[weather.cooling_growth]");
        let mut new = EnergyState::new();
        let record = |y: i32| (y <= 2023).then_some(50.0);
        assert_eq!(new.cooling_climate(e, 2020, record), 50.0);
        for y in 2024..=2040 {
            for cdd in [0.0, 20.0, 80.0, 0.0] {
                new.keep_cooling(e, y, cdd);
            }
        }
        assert_eq!(new.cooling_climate(e, 2041, record), 100.0);
        assert!(new.cooling_years.len() <= 11);
        let old: EnergyState = toml::from_str("programme_gwh_year = 0.0\nrecent = []").unwrap();
        assert_eq!(old.cooling_climate(e, 2041, record), 0.0);
        let hot = |climate: f64| EnergySummary {
            cdd_anomaly: 30.0,
            cdd_home_anomaly: 30.0,
            cdd_normal_year: 33.3,
            cooling_climate: climate,
            ..summary(2, 0.0, 0.0)
        };
        let gwh = |c: f64| weather_demand_gwh(&e.params, 365.25, &hot(c));
        assert!(gwh(100.0) > gwh(50.0) && gwh(1e4) == gwh(g.most_degree_days));
        // Today's climate gives about the response that the cooling share stood for.
        assert!((gwh(51.0) / gwh(0.0) - 1.0).abs() < 0.1);
    }

    /// A winter colder than the weather of the record raises the consumption by the heating share
    /// of the annual consumption times the relative excess of the degree days; the record's weather
    /// (anomaly zero) leaves the record; a hot summer adds a little through the cooling share.
    #[test]
    fn degree_days_move_the_consumption_and_the_record_stays() {
        let cfg = test_config();
        let e = cfg.energy.as_ref().expect("energy tables of Austria");
        let w = e.params.weather.as_ref().expect("[weather]");
        let h = e.year(2010, &cfg);
        let base = summary(0, 0.0, 0.0);
        let record = season_mix(&cfg, e, 2010, &base, 0.0, 0.0);
        assert!((record.demand_gwh - h.demand_gwh * e.params.demand_season_share[0]).abs() < 1e-9);
        let cold = EnergySummary {
            hdd_anomaly: 340.0,
            hdd_normal_year: 3400.0,
            cdd_normal_year: 20.0,
            ..base.clone()
        };
        let m = season_mix(&cfg, e, 2010, &cold, 0.0, 0.0);
        let want = h.demand_gwh * w.heating_share * 0.1;
        assert!((m.demand_gwh - record.demand_gwh - want).abs() < 1e-9);
        // About 0.8 % of the annual consumption for a tenth more heating degree days.
        assert!(want / h.demand_gwh > 0.005 && want / h.demand_gwh < 0.012);
        // More consumption with the same hydropower: more thermal generation or imports.
        assert!(m.thermal_gwh + m.net_imports_gwh > record.thermal_gwh + record.net_imports_gwh);
        let hot = EnergySummary {
            season_in_year: 2,
            cdd_anomaly: 20.0,
            cdd_normal_year: 20.0,
            hdd_normal_year: 3400.0,
            ..base.clone()
        };
        let summer = season_mix(&cfg, e, 2010, &summary(2, 0.0, 0.0), 0.0, 0.0);
        let m = season_mix(&cfg, e, 2010, &hot, 0.0, 0.0);
        let rise = m.demand_gwh - summer.demand_gwh;
        assert!(rise > 0.0 && rise < 0.002 * h.demand_gwh, "{rise}");
        // Without a normal (a package too cold for cooling days) the term is off.
        let none = EnergySummary {
            cdd_anomaly: 5.0,
            cdd_normal_year: 0.0,
            ..base
        };
        assert_eq!(weather_demand_gwh(&e.params, h.demand_gwh, &none), 0.0);
    }

    #[test]
    fn the_record_year_balances_and_the_baseline_has_no_change() {
        let cfg = test_config();
        let e = cfg.energy.as_ref().expect("energy tables of Austria");
        let h = e.year(2010, &cfg);
        // With the recorded hydropower the four seasons give back the recorded thermal
        // generation and imports of the year (the season shares add up to one).
        let (mut thermal, mut imports, mut demand) = (0.0, 0.0, 0.0);
        for s in 0..4 {
            let q = e.params.demand_season_share[s];
            let m = season_mix(
                &cfg,
                e,
                2010,
                &summary(s, h.hydro_gwh * q, h.hydro_gwh * q),
                0.0,
                0.0,
            );
            thermal += m.thermal_gwh;
            imports += m.net_imports_gwh;
            demand += m.demand_gwh;
            // Supply equals demand every season.
            let supply =
                m.hydro_gwh + m.wind_solar_gwh + m.biomass_gwh + m.thermal_gwh + m.net_imports_gwh;
            assert!((supply - m.demand_gwh - m.pumped_loss_gwh).abs() < 1e-6);
            assert!((m.power_mt - m.power_base_mt).abs() < 1e-9);
        }
        assert!((demand - h.demand_gwh).abs() < 1e-6);
        let residual = h.demand_gwh - h.hydro_gwh - h.wind_solar_gwh - h.biomass_gwh;
        assert!((thermal + imports - residual).abs() < 1e-6);
        assert!((thermal - h.thermal_gwh()).abs() < 1e-6 * h.thermal_gwh());
    }

    #[test]
    fn more_hydropower_cuts_thermal_emissions_and_imports() {
        let cfg = test_config();
        let e = cfg.energy.as_ref().unwrap();
        let base = season_mix(&cfg, e, 2000, &summary(0, 8000.0, 8000.0), 0.0, 0.0);
        let more = season_mix(&cfg, e, 2000, &summary(0, 9000.0, 8000.0), 0.0, 0.0);
        let th = e.params.thermal_share_of_change;
        assert!((base.thermal_gwh - more.thermal_gwh - th * 1000.0).abs() < 1e-6);
        assert!((base.net_imports_gwh - more.net_imports_gwh - (1.0 - th) * 1000.0).abs() < 1e-6);
        assert!(more.power_mt < base.power_mt);
        assert_eq!(more.power_base_mt, base.power_base_mt);
    }

    #[test]
    fn a_carbon_price_switches_fuels_raises_the_price_and_cuts_the_rest_of_the_economy() {
        let cfg = test_config();
        let e = cfg.energy.as_ref().unwrap();
        let s = summary(0, 8000.0, 8000.0);
        let none = season_mix(&cfg, e, 1990, &s, 0.0, 0.0);
        let high = season_mix(&cfg, e, 1990, &s, 150.0, 0.0);
        let ef = &e.params.emission_factors;
        assert!(high.fuels.factor(ef) < none.fuels.factor(ef));
        assert!(high.power_mt < none.power_mt);
        assert!(high.price_index > 1.0 && none.price_index == 1.0);
        let sum = high.fuels.hard_coal + high.fuels.lignite + high.fuels.oil + high.fuels.gas;
        assert!((sum - 1.0).abs() < 1e-9);
        let em = EnergyEmissions {
            delta_power_mt: high.power_mt * 4.0 - none.power_mt * 4.0,
            power_base_mt: none.power_mt * 4.0,
            nonpower_cut: 0.2,
        };
        let m = em.multiplier(70.0);
        assert!(m < 1.0 && m > 0.5);
        assert_eq!(EnergyEmissions::default().multiplier(70.0), 1.0);
    }

    #[test]
    fn the_renewables_programme_adds_generation_and_costs_the_fund() {
        let cfg = test_config();
        let e = cfg.energy.as_ref().unwrap();
        let s = summary(2, 9000.0, 9000.0);
        let off = season_mix(&cfg, e, 2030, &s, 0.0, 0.0);
        let on = season_mix(&cfg, e, 2030, &s, 0.0, 4000.0);
        let add = 4000.0 * e.params.wind_solar_season_share[2];
        assert!((on.wind_solar_gwh - off.wind_solar_gwh - add).abs() < 1e-9);
        assert!(on.programme_meur > 0.0 && off.programme_meur == 0.0);
        assert!(on.power_mt <= off.power_mt);
    }

    #[test]
    fn years_outside_the_record_continue_it() {
        let cfg = test_config();
        let e = cfg.energy.as_ref().unwrap();
        let first = e.history[0].clone();
        let early = e.year(first.year - 15, &cfg);
        assert!(early.demand_gwh < first.demand_gwh && early.demand_gwh > 0.0);
        assert_eq!(early.wind_solar_gwh, 0.0);
        let last = e.history.last().unwrap().clone();
        let late = e.year(last.year + 10, &cfg);
        assert!(late.demand_gwh > last.demand_gwh);
        assert!(late.wind_solar_gwh > last.wind_solar_gwh);
    }

    #[test]
    fn a_turn_keeps_the_mix_and_the_groups_react_to_river_stress_and_lost_hydropower() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let mut calm = SeasonSummary::calm(7e6);
        calm.energy = summary(1, 1500.0, 1500.0);
        let base = crate::turn::resolve_turn(&cfg, &st, &calm, &crate::turn::Decisions::default());
        assert_eq!(base.state.energy.recent.len(), 1);
        let mut hurt = calm.clone();
        hurt.energy.river_stress = 0.6;
        hurt.energy.hydro_loss_share = 0.1;
        let r = crate::turn::resolve_turn(&cfg, &st, &hurt, &crate::turn::Decisions::default());
        let after = |t: &crate::turn::TurnResult, g: &str| {
            t.why.groups.iter().find(|x| x.id == g).unwrap().after
        };
        assert!(after(&r, "environmentalists") < after(&base, "environmentalists"));
        assert!(after(&r, "rural") < after(&base, "rural"));
        assert!(after(&r, "industry") < after(&base, "industry"));
        assert_eq!(after(&r, "households"), after(&base, "households"));
        // The emissions the climate layer receives follow the mix.
        let em = emissions(&cfg, &r.state);
        assert!(em.delta_power_mt.abs() < 1e-9 && em.nonpower_cut == 0.0);
    }

    #[test]
    fn plants_the_player_built_earn_sales_for_the_fund() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let mut s = SeasonSummary::calm(7e6);
        s.energy = summary(2, 2000.0, 1900.0);
        s.energy.player_plants_gwh = 100.0;
        let r = crate::turn::resolve_turn(&cfg, &st, &s, &crate::turn::Decisions::default());
        let p = &cfg.energy.as_ref().unwrap().params;
        let expect =
            100.0 * (p.reference_price_eur_mwh - p.sales_opex_eur_mwh) * p.sales_fund_share
                / 1000.0;
        assert!((r.budget.electricity_sales - expect).abs() < 1e-9);
        assert!(r.budget.revenue() > r.budget.tax_revenue + r.budget.tariff_revenue);
    }

    #[test]
    fn a_peaking_limit_needs_peak_plants_and_pumped_storage_replaces_them() {
        let cfg = test_config();
        let e = cfg.energy.as_ref().unwrap();
        let free = season_mix(&cfg, e, 2015, &summary(0, 8000.0, 8000.0), 0.0, 0.0);
        let mut s = summary(0, 8000.0, 8000.0);
        s.peak_shift_gwh = 300.0;
        let limited = season_mix(&cfg, e, 2015, &s, 0.0, 0.0);
        assert!((limited.thermal_gwh - free.thermal_gwh - 300.0).abs() < 1e-6);
        assert!(limited.power_mt > free.power_mt);
        s.pumped_mw = 1000.0;
        let stored = season_mix(&cfg, e, 2015, &s, 0.0, 0.0);
        assert!(stored.power_mt < limited.power_mt);
        assert!(stored.pumped_loss_gwh > 0.0);
        let supply = stored.hydro_gwh
            + stored.wind_solar_gwh
            + stored.biomass_gwh
            + stored.thermal_gwh
            + stored.net_imports_gwh;
        assert!((supply - stored.demand_gwh - stored.pumped_loss_gwh).abs() < 1e-6);
    }
}
