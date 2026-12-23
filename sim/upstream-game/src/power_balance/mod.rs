//! Hourly electricity balance of a country over one season (opt-in; the seasonal balance of
//! `energy.rs` stays the default). Pure function [`balance`] from hourly load and generation to the
//! dispatch of storage, thermal plants and exchange with the neighbours.
//!
//! Power in MW, energy in MWh, prices in EUR per MWh, emissions in t CO2. An hour is one step, so MW
//! and MWh per hour are the same number. Hours are those of the local winter time, 24 per day.
//!
//! # The hour
//!
//! The residual load is `x = load - must run - run of river - wind - PV - heat-led thermal`. It is
//! met by the net output of the storages and by the supply curve `G(p)`, the power offered at a
//! price of at most `p`:
//!
//! - thermal plant of a fuel: the marginal cost rises linearly by its `cost_spread_eur_mwh` over
//!   the flexible capacity (plants of different efficiency), carbon price included;
//! - imports: price `f (1 + r q / Q_i) + e` for the import `q`, with the neighbours' price `f` of
//!   the hour, the rise `r` at the full capacity `Q_i` and a trading cost `e`;
//! - exports: the neighbours pay `f (1 - r q / Q_e) - e`;
//! - a surplus beyond the export capacity is curtailed at the price 0; a need beyond all capacities
//!   is unserved at the price of lost load.
//!
//! The price of the hour is the lowest `p` with `G(p) >= x - storage`, so the order of the sources
//! follows the cost by construction (merit order).
//!
//! # Storage
//!
//! A store with a level between 0 and its size earns most when the value `v` of its stored energy
//! stays constant between the hours in which it is full or empty: it generates where the price is
//! above `v / eta_t` and pumps where the price is below `v eta_p` (the co-state of the storage
//! problem; for hydropower the water value). For one store and separable convex hourly costs this
//! is a resource allocation problem with nested bounds, solved exactly by decomposition: find the
//! `v` that meets the final level, take the hour in which the level leaves its bounds most, pin the
//! level there to the bound and solve both sides (van der Klauw, Gerards and Hurink 2017,
//! "Resource allocation problems in decentralized energy management", OR Spectrum 39, 749-773;
//! Vidal, Gribel and Jaillet 2019, "Separable convex optimization with nested lower and upper
//! constraints", INFORMS Journal on Optimization 1(1), 71-90; bibliographic data and abstracts
//! checked, full texts not opened). The gap to a linear programme is measured: at most 0.006 % on
//! ten seasons (`examples/power_balance_check.rs`, mode `dump`, and
//! `data/logs/energy/balance_lp.py`, 2026-12-22).
//!
//! The reservoirs and the pumped storage are two stores; each is solved in turn with the other one
//! fixed ([`ROUNDS`] rounds). The dispatch knows the weather of the whole season in advance, so
//! it is a lower bound of the cost of a real operator.

pub mod params;
pub mod prices;
pub mod profile;
pub mod season;
mod store;

#[cfg(test)]
mod tests;

pub use params::{BalanceParams, CountryPower};

use store::Store;

/// Rounds over the two stores. Thirty rounds lower the cost of the test seasons by at most 0.012 %.
pub const ROUNDS: usize = 3;

/// Reservoirs of the storage hydropower as one store; energy counts as electricity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reservoirs {
    pub power_mw: f64,
    pub energy_mwh: f64,
    pub start_mwh: f64,
    /// Level aimed at for the end of the season; `None`: the start level.
    pub end_mwh: Option<f64>,
}

/// Pumped storage as one store. The level is the energy in the upper basin: pumping `c` adds
/// `pump_efficiency c`, generating `d` takes `d / turbine_efficiency`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PumpedStorage {
    pub turbine_mw: f64,
    pub pump_mw: f64,
    pub energy_mwh: f64,
    pub start_mwh: f64,
    /// Level aimed at for the end of the season; `None`: the start level.
    pub end_mwh: Option<f64>,
    pub pump_efficiency: f64,
    pub turbine_efficiency: f64,
}

/// Thermal plants of one fuel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThermalPlant {
    pub fuel: String,
    pub capacity_mw: f64,
    /// Marginal cost of the cheapest plant with the carbon price, and the rise to the dearest one
    /// (must be positive).
    pub marginal_cost_eur_mwh: f64,
    pub cost_spread_eur_mwh: f64,
    pub emission_t_mwh: f64,
    /// Generation that runs for heat or a process whatever the price, MW per day; empty: none.
    pub heat_led_mw: Vec<f64>,
}

/// One season of a country.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BalanceInput {
    pub load_mw: Vec<f64>,
    pub run_of_river_mw: Vec<f64>,
    pub wind_mw: Vec<f64>,
    pub pv_mw: Vec<f64>,
    /// Biomass, waste and other generation without a price response.
    pub must_run_mw: Vec<f64>,
    /// Natural inflow of the reservoirs as electricity, MWh per day.
    pub storage_inflow_mwh: Vec<f64>,
    pub storage: Reservoirs,
    pub pumped: PumpedStorage,
    pub thermal: Vec<ThermalPlant>,
    pub import_capacity_mw: f64,
    pub export_capacity_mw: f64,
    /// Price of the neighbours by hour; empty: the constant price of the parameters
    /// ([`profile::foreign_price`] gives one that follows load, wind and sun).
    pub foreign_price_eur_mwh: Vec<f64>,
    /// Return the hourly series too.
    pub keep_hours: bool,
}

impl BalanceInput {
    /// Lengths, signs and finite values.
    pub fn check(&self) -> Result<(), String> {
        let n = self.load_mw.len();
        if n == 0 || !n.is_multiple_of(24) {
            return Err(format!("{n} hours are not whole days"));
        }
        for (name, v) in [
            ("load", &self.load_mw),
            ("run of river", &self.run_of_river_mw),
            ("wind", &self.wind_mw),
            ("PV", &self.pv_mw),
            ("must run", &self.must_run_mw),
        ] {
            if v.len() != n {
                return Err(format!("{name}: {} hours, expected {n}", v.len()));
            }
            non_negative(name, v)?;
        }
        if self.storage_inflow_mwh.len() != n / 24 {
            return Err("storage inflow: one value per day expected".into());
        }
        non_negative("storage inflow", &self.storage_inflow_mwh)?;
        let f = &self.foreign_price_eur_mwh;
        if !(f.is_empty() || f.len() == n) || f.iter().any(|p| !p.is_finite() || *p <= 0.0) {
            return Err("neighbours' price: one positive value per hour expected".into());
        }
        for t in &self.thermal {
            if !(t.heat_led_mw.is_empty() || t.heat_led_mw.len() == n / 24) {
                return Err(format!("{}: heat-led power per day expected", t.fuel));
            }
            non_negative(&t.fuel, &t.heat_led_mw)?;
            non_negative(&t.fuel, &[t.capacity_mw, t.marginal_cost_eur_mwh])?;
            if t.cost_spread_eur_mwh.is_nan() || t.cost_spread_eur_mwh <= 0.0 {
                return Err(format!("{}: the cost spread must be positive", t.fuel));
            }
        }
        let (s, p) = (&self.storage, &self.pumped);
        non_negative(
            "storage and exchange",
            &[
                s.power_mw,
                s.energy_mwh,
                s.start_mwh,
                p.turbine_mw,
                p.pump_mw,
                p.energy_mwh,
                p.start_mwh,
                self.import_capacity_mw,
                self.export_capacity_mw,
            ],
        )?;
        if s.start_mwh > s.energy_mwh || p.start_mwh > p.energy_mwh {
            return Err("a store starts above its size".into());
        }
        let ok = |e: f64| e > 0.0 && e <= 1.0;
        if p.energy_mwh > 0.0 && !(ok(p.pump_efficiency) && ok(p.turbine_efficiency)) {
            return Err("pumped storage: efficiencies must be in (0, 1]".into());
        }
        Ok(())
    }
}

fn non_negative(name: &str, v: &[f64]) -> Result<(), String> {
    match v.iter().find(|x| !x.is_finite() || **x < 0.0) {
        Some(x) => Err(format!("{name}: bad value {x}")),
        None => Ok(()),
    }
}

/// Hourly series of the balance, MW (levels in MWh at the end of the hour).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HourlyBalance {
    pub storage_mw: Vec<f64>,
    pub pumped_out_mw: Vec<f64>,
    pub pumped_in_mw: Vec<f64>,
    pub thermal_mw: Vec<f64>,
    pub import_mw: Vec<f64>,
    pub export_mw: Vec<f64>,
    pub curtailed_mw: Vec<f64>,
    pub unserved_mw: Vec<f64>,
    pub price_eur_mwh: Vec<f64>,
    pub storage_level_mwh: Vec<f64>,
    pub pumped_level_mwh: Vec<f64>,
}

/// Sums of the season, MWh unless stated.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BalanceResult {
    pub load_mwh: f64,
    pub must_run_mwh: f64,
    pub run_of_river_mwh: f64,
    pub wind_mwh: f64,
    pub pv_mwh: f64,
    pub storage_mwh: f64,
    /// Water of the reservoirs that no turbine could use.
    pub spilled_mwh: f64,
    pub pumped_out_mwh: f64,
    pub pumped_in_mwh: f64,
    /// By plant, in the order of the input; heat-led generation included.
    pub thermal_mwh: Vec<f64>,
    pub import_mwh: f64,
    pub export_mwh: f64,
    /// Surplus that no one could take. It counts against wind, PV and run of river together.
    pub curtailed_mwh: f64,
    pub unserved_mwh: f64,
    pub unserved_hours: usize,
    pub peak_import_mw: f64,
    /// Mean price of the season weighted with the load.
    pub mean_price_eur_mwh: f64,
    /// Thermal and import cost less the export revenue plus the cost of lost load, EUR (areas
    /// under the supply curves; the quantity the dispatch minimises).
    pub cost_eur: f64,
    pub emissions_t: f64,
    pub storage_end_mwh: f64,
    pub pumped_end_mwh: f64,
    pub hours: Option<HourlyBalance>,
}

impl BalanceResult {
    pub fn thermal_total_mwh(&self) -> f64 {
        self.thermal_mwh.iter().sum()
    }

    pub fn net_import_mwh(&self) -> f64 {
        self.import_mwh - self.export_mwh
    }
}

/// Flexible part of the plants of one fuel on one day.
#[derive(Clone, Copy)]
struct Step {
    from: f64,
    per_eur: f64,
    capacity: f64,
}

/// Supply curve of the season without storage: `G(p)` by hour.
pub(crate) struct Supply {
    /// Per day, `plants` entries each.
    steps: Vec<Step>,
    plants: usize,
    foreign: Vec<f64>,
    rise: f64,
    fee: f64,
    import: f64,
    export: f64,
    /// Price of lost load, and a price above every offer of the season.
    pub(crate) lost_load: f64,
    pub(crate) top: f64,
}

impl Supply {
    fn new(p: &BalanceParams, input: &BalanceInput) -> Self {
        let n = input.load_mw.len();
        let days = n / 24;
        let plants = input.thermal.len();
        let mut steps = Vec::with_capacity(days * plants);
        for d in 0..days {
            for t in &input.thermal {
                let capacity = (t.capacity_mw - heat_led(t, d)).max(0.0);
                steps.push(Step {
                    from: t.marginal_cost_eur_mwh,
                    per_eur: capacity / t.cost_spread_eur_mwh,
                    capacity,
                });
            }
        }
        let foreign = if input.foreign_price_eur_mwh.is_empty() {
            vec![p.foreign_price_eur_mwh.value; n]
        } else {
            input.foreign_price_eur_mwh.clone()
        };
        let rise = p.exchange_price_rise.value;
        let fee = p.exchange_cost_eur_mwh.value;
        let dearest_import = foreign.iter().fold(0.0, |a: f64, &f| a.max(f)) * (1.0 + rise) + fee;
        let top = input
            .thermal
            .iter()
            .map(|t| t.marginal_cost_eur_mwh + t.cost_spread_eur_mwh)
            .fold(dearest_import, f64::max)
            + 1.0;
        Self {
            steps,
            plants,
            foreign,
            rise,
            fee,
            import: input.import_capacity_mw,
            export: input.export_capacity_mw,
            // Lost load is dearer than every offer, whatever the tables say.
            lost_load: p.lost_load_eur_mwh.value.max(2.0 * top),
            top,
        }
    }

    fn steps(&self, h: usize) -> &[Step] {
        let d = h / 24 * self.plants;
        &self.steps[d..d + self.plants]
    }

    fn import_at(&self, h: usize, price: f64) -> f64 {
        self.import * (((price - self.fee) / self.foreign[h] - 1.0) / self.rise).clamp(0.0, 1.0)
    }

    fn export_at(&self, h: usize, price: f64) -> f64 {
        self.export * ((1.0 - (price + self.fee) / self.foreign[h]) / self.rise).clamp(0.0, 1.0)
    }

    /// `G(p)`: power offered at a price of at most `price`, exports negative.
    #[inline]
    pub(crate) fn at(&self, h: usize, price: f64) -> f64 {
        let mut g = self.import_at(h, price) - self.export_at(h, price);
        for s in self.steps(h) {
            g += ((price - s.from) * s.per_eur).clamp(0.0, s.capacity);
        }
        g
    }

    /// Lowest price between 0 and the price of lost load with `G(p) >= need`.
    fn price(&self, h: usize, need: f64) -> f64 {
        if need <= self.at(h, 0.0) {
            return 0.0;
        }
        if need > self.at(h, self.top) {
            return self.lost_load;
        }
        // G is linear between the kinks: bracket the need by the kinks, then interpolate.
        let f = self.foreign[h];
        let (mut lo, mut hi) = (0.0, self.top);
        let mut kink = |p: f64| {
            if p > lo && p < hi {
                if self.at(h, p) >= need {
                    hi = p;
                } else {
                    lo = p;
                }
            }
        };
        kink(f * (1.0 - self.rise) - self.fee);
        kink(f - self.fee);
        kink(f + self.fee);
        kink(f * (1.0 + self.rise) + self.fee);
        for s in self.steps(h) {
            kink(s.from);
            kink(s.from + s.capacity / s.per_eur.max(1e-12));
        }
        let (a, b) = (self.at(h, lo), self.at(h, hi));
        if b > a {
            lo + (hi - lo) * (need - a) / (b - a)
        } else {
            hi
        }
    }
}

fn heat_led(t: &ThermalPlant, day: usize) -> f64 {
    t.heat_led_mw
        .get(day)
        .map_or(0.0, |&q| q.min(t.capacity_mw))
}

/// Balance of one season (module documentation).
///
/// # Panics
/// When the input fails [`BalanceInput::check`].
pub fn balance(params: &BalanceParams, input: &BalanceInput) -> BalanceResult {
    if let Err(e) = input.check() {
        panic!("power balance: {e}");
    }
    let n = input.load_mw.len();
    let supply = Supply::new(params, input);
    let residual: Vec<f64> = (0..n)
        .map(|h| {
            let heat: f64 = input.thermal.iter().map(|t| heat_led(t, h / 24)).sum();
            input.load_mw[h]
                - input.must_run_mw[h]
                - input.run_of_river_mw[h]
                - input.wind_mw[h]
                - input.pv_mw[h]
                - heat
        })
        .collect();

    let s = &input.storage;
    let inflow = (0..n)
        .map(|h| input.storage_inflow_mwh[h / 24] / 24.0)
        .collect();
    let mut water = Store::reservoirs(s, inflow);
    let mut pumped = Store::pumped(&input.pumped, n);
    let mut open = vec![0.0; n];
    for round in 0..ROUNDS {
        for h in 0..n {
            open[h] = residual[h] - pumped.net(h);
        }
        water.solve(&supply, &open);
        if pumped.idle() {
            break;
        }
        for h in 0..n {
            open[h] = residual[h] - water.net(h);
        }
        let before = pumped.output.clone();
        pumped.solve(&supply, &open);
        if round > 0
            && before
                .iter()
                .zip(&pumped.output)
                .all(|(a, b)| (a - b).abs() < 0.5)
        {
            break;
        }
    }
    water.keep_bounds();
    pumped.keep_bounds();
    settle(&supply, input, &residual, &water, &pumped)
}

/// Dispatches the sources of every hour for the given storage output and adds up the season.
fn settle(
    supply: &Supply,
    input: &BalanceInput,
    residual: &[f64],
    water: &Store,
    pumped: &Store,
) -> BalanceResult {
    let sum = |v: &[f64]| v.iter().sum::<f64>();
    let mut r = BalanceResult {
        load_mwh: sum(&input.load_mw),
        must_run_mwh: sum(&input.must_run_mw),
        run_of_river_mwh: sum(&input.run_of_river_mw),
        wind_mwh: sum(&input.wind_mw),
        pv_mwh: sum(&input.pv_mw),
        storage_mwh: sum(&water.output),
        spilled_mwh: water.spilled,
        pumped_out_mwh: sum(&pumped.output),
        pumped_in_mwh: sum(&pumped.intake),
        thermal_mwh: vec![0.0; input.thermal.len()],
        storage_end_mwh: water.level.last().copied().unwrap_or(water.start),
        pumped_end_mwh: pumped.level.last().copied().unwrap_or(pumped.start),
        ..BalanceResult::default()
    };
    let mut hours = HourlyBalance::default();
    let mut paid = 0.0;
    for (h, open) in residual.iter().enumerate() {
        let need = open - water.net(h) - pumped.net(h);
        let price = supply.price(h, need);
        let (import, export) = (supply.import_at(h, price), supply.export_at(h, price));
        let mut offered = import - export;
        let mut thermal = 0.0;
        for (k, (t, s)) in input.thermal.iter().zip(supply.steps(h)).enumerate() {
            let q = ((price - s.from) * s.per_eur).clamp(0.0, s.capacity);
            let heat = heat_led(t, h / 24);
            offered += q;
            thermal += q + heat;
            r.thermal_mwh[k] += q + heat;
            r.emissions_t += (q + heat) * t.emission_t_mwh;
            r.cost_eur += (q + heat) * s.from;
            if s.capacity > 0.0 {
                r.cost_eur += 0.5 * q * q / s.per_eur;
            }
        }
        let f = supply.foreign[h];
        r.cost_eur += import * (f + supply.fee) - export * (f - supply.fee);
        if import > 0.0 {
            r.cost_eur += 0.5 * f * supply.rise * import * import / supply.import;
        }
        if export > 0.0 {
            r.cost_eur += 0.5 * f * supply.rise * export * export / supply.export;
        }
        let gap = need - offered;
        // Rounding of the interpolated price, not a shortage or a surplus.
        let (unserved, curtailed) = if gap.abs() < 1e-6 {
            (0.0, 0.0)
        } else {
            (gap.max(0.0), (-gap).max(0.0))
        };
        r.import_mwh += import;
        r.export_mwh += export;
        r.curtailed_mwh += curtailed;
        r.unserved_mwh += unserved;
        r.unserved_hours += usize::from(unserved > 0.0);
        r.cost_eur += unserved * supply.lost_load;
        r.peak_import_mw = r.peak_import_mw.max(import);
        paid += price * input.load_mw[h];
        if input.keep_hours {
            hours.thermal_mw.push(thermal);
            hours.import_mw.push(import);
            hours.export_mw.push(export);
            hours.curtailed_mw.push(curtailed);
            hours.unserved_mw.push(unserved);
            hours.price_eur_mwh.push(price);
        }
    }
    if r.load_mwh > 0.0 {
        r.mean_price_eur_mwh = paid / r.load_mwh;
    }
    if input.keep_hours {
        hours.storage_mw.clone_from(&water.output);
        hours.pumped_out_mw.clone_from(&pumped.output);
        hours.pumped_in_mw.clone_from(&pumped.intake);
        hours.storage_level_mwh.clone_from(&water.level);
        hours.pumped_level_mwh.clone_from(&pumped.level);
        r.hours = Some(hours);
    }
    r
}
