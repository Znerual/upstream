//! Hydropower plants: daily power output from the simulated river flow, residual flow at
//! diversions, storage operation, sub-daily peaking (hydropeaking) and pumped storage.
//!
//! Units: flows in m3/s, heads and depths in m, power in MW, energy in MWh, volumes in m3,
//! days. A plant sits on one unit of the river network; it reads the unit's daily outflow
//! (scaled by `inflow_share` to its intake) and does not change the routed flow: run-of-river
//! and diversion plants return the water within the unit, storage plants either take the
//! release of a reservoir of the water-body table (`lakes.rs`, the unit's outflow then *is* the
//! release) or keep their own store (see [`PlantStore`]).
//!
//! # Equations
//!
//! - Hydraulic power (e.g. Giesecke, Heimerl and Mosonyi 2014, Wasserkraftanlagen, 6th ed.,
//!   ch. 1; ESHA 2004, Guide on How to Develop a Small Hydropower Plant, ch. 1 and 6):
//!   `P = rho g Q H eta`, with `rho` 1000 kg/m3, `g` 9.81 m/s2, turbine flow `Q`, net head `H`
//!   and overall efficiency `eta` (turbine, generator, transformer). `P` is capped at the
//!   installed capacity; daily energy is `24 P` MWh.
//! - Turbine flow of a run-of-river or diversion plant:
//!   `Q_t = min(Q_d, Q - Q_r)` when `Q - Q_r >= m Q_d`, else 0, with the design flow `Q_d`, the
//!   residual flow `Q_r` that must stay in the river at the intake and the minimum part load
//!   `m` of the turbines (Kaplan about 0.1 to 0.2 of the design flow). The water above `Q_d`
//!   spills over the weir.
//! - Residual flow ([`ResidualFlow`]): `Q_r = min(Q, Q_b + s max(0, Q - Q_b))`, a base flow
//!   `Q_b` plus a dynamic share `s` of the flow above it; the law ([`ResidualRule`]) sets `Q_b` as
//!   the larger of a share of the mean flow and a share of the mean annual low flow (MJNQ_T), the
//!   form of the Austrian rule (QZV Oekologie OG 2010, section 13: a base flow tied to the low
//!   flow and a dynamic part proportional to the natural flow). Barrage plants in the river
//!   (`diversion == false`) leave no reach dry and pay no residual flow.
//! - Net head at high flow: the weir holds the head water, the tailwater rises with the flow.
//!   At-a-station hydraulic geometry gives the depth `d ~ Q^f` (Leopold and Maddock 1953, USGS
//!   Professional Paper 252: mean exponent `f` = 0.40), so above the design flow
//!   `H = H_d - d_d ((Q / Q_d)^f - 1)`, with the tailwater depth at the design flow `d_d`; the
//!   head never falls below zero. High-head plants lose a negligible share, low-head barrages a
//!   third of their head or more in a flood, as observed on the Danube.
//! - Storage operation ([`PlantStore`]): a reservoir (`lakes::Reservoir`) with a hydropower rule
//!   curve (target share of the live storage by month: drawn down in winter, filled with the
//!   snowmelt in summer), a base release at the mean inflow hedged below the curve, and the
//!   water above the curve released over `flood_release_days`; the turbines take the release up
//!   to the design flow, the rest spills. The balance of the store closes exactly (`lakes.rs`).
//! - Peaking ([`peak_operation`]): a storage plant turbines its daily volume at full flow in the
//!   `h` peak hours of the day and the rest as base load; the river below sees `Q_o + Q_p` for
//!   `h` hours and `Q_o + Q_b` otherwise, with `Q_o` the flow that does not pass the turbines.
//!   The flow ratio `(Q_o + Q_p) / (Q_o + Q_b)` is the peak-to-base (Schwall-Sunk) ratio of the
//!   day, the usual hydropeaking indicator (for example Meile et al. 2011, River Research and
//!   Applications 27, 85: HP1 = (Q_max - Q_min) / Q_mean of a day; Greimel et al. 2016,
//!   Hydrological Processes 30, 2063). A peaking limit `r` caps the ratio; the operator then
//!   lowers the peak flow and raises the base flow with the same daily volume:
//!   `Q_p = (24 Q_m + (24 - h) Q_o (1 - 1/r)) / (h + (24 - h)/r)`. The daily model has no hours:
//!   the sub-daily pattern is *constructed* from the daily volume, the design flow and the
//!   peak hours, so the ratio is a daily stress index, not a simulated hydrograph.
//! - Pumped storage ([`EnergyStore`]): an energy store with charge and discharge power limits,
//!   a capacity in MWh and the pumping and generating efficiencies (round trip about 0.75 to
//!   0.80); the energy system decides when it charges and discharges.
//!
//! The design values of a plant come from the region table ([`Plant`]); missing ones are
//! derived at run time from the simulated mean flow ([`Plant::resolve`]): the design flow is
//! `design_factor` times the mean flow at the intake and the head follows from the installed
//! capacity, `H = P / (rho g Q_d eta)`.

use std::collections::BTreeMap;

use crate::lakes::{Bathymetry, Forcing, Reservoir, ReservoirParams, RuleCurve};
use crate::waterbodies::{Defaults, csv_rows, num, opt};

/// Density of water, kg/m3.
pub const RHO_WATER: f64 = 1000.0;
/// Gravitational acceleration, m/s2.
pub const G: f64 = 9.81;
const DAY_S: f64 = 86_400.0;
/// Largest share of a unit's outflow a plant may read (a plant on a tributary below the outlet of
/// the tributary's unit reads its outflow scaled by the area between, at most twice).
pub const MAX_INFLOW_SHARE: f64 = 2.0;
const HOURS: f64 = 24.0;

/// Hydraulic power in MW of the flow `flow_m3s` over the net head `head_m` with the overall
/// efficiency `efficiency`: `P = rho g Q H eta`.
pub fn hydraulic_power_mw(flow_m3s: f64, head_m: f64, efficiency: f64) -> f64 {
    RHO_WATER * G * flow_m3s.max(0.0) * head_m.max(0.0) * efficiency.max(0.0) * 1e-6
}

/// Flow in m3/s that gives `power_mw` over `head_m` at `efficiency` (inverse of
/// [`hydraulic_power_mw`]); 0 for a head or efficiency that is not positive.
pub fn flow_for_power_m3s(power_mw: f64, head_m: f64, efficiency: f64) -> f64 {
    let d = RHO_WATER * G * head_m * efficiency * 1e-6;
    if d > 0.0 { power_mw.max(0.0) / d } else { 0.0 }
}

/// Kind of a plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlantKind {
    /// Run-of-river plant: a barrage in the river or a diversion with a weir; turbines the flow
    /// of the day up to the design flow.
    RunOfRiver,
    /// Storage plant: turbines the release of a reservoir, seasonally shifted and concentrated
    /// in the peak hours.
    Storage,
    /// Pumped-storage plant: a storage plant that can also pump (an energy store); its natural
    /// inflow is turbined like a storage plant.
    PumpedStorage,
}

impl PlantKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::RunOfRiver => "run_of_river",
            Self::Storage => "storage",
            Self::PumpedStorage => "pumped_storage",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "run_of_river" => Ok(Self::RunOfRiver),
            "storage" => Ok(Self::Storage),
            "pumped_storage" => Ok(Self::PumpedStorage),
            _ => Err(format!("unknown plant kind {s:?}")),
        }
    }

    /// Storage and pumped storage both operate a store and peak.
    pub fn stores(self) -> bool {
        self != Self::RunOfRiver
    }
}

/// Residual flow that must stay in the river at an intake, m3/s: `min(Q, base + share max(0,
/// Q - base))`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResidualFlow {
    /// Base flow, m3/s.
    pub base_m3s: f64,
    /// Dynamic share of the flow above the base, 0 to 1.
    pub dynamic_share: f64,
}

impl ResidualFlow {
    /// No residual flow.
    pub const NONE: Self = Self {
        base_m3s: 0.0,
        dynamic_share: 0.0,
    };

    /// Residual flow at the river flow `q_m3s`, never more than the river carries.
    pub fn at(&self, q_m3s: f64) -> f64 {
        let q = q_m3s.max(0.0);
        let base = self.base_m3s.max(0.0);
        (base + self.dynamic_share.clamp(0.0, 1.0) * (q - base).max(0.0)).min(q)
    }
}

/// The residual-flow law: the base flow is the larger of `mean_fraction` of the mean flow and
/// `low_fraction` of the mean annual low flow at the intake, plus `dynamic_share` of the flow
/// above it. All zero means no residual flow.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResidualRule {
    pub mean_fraction: f64,
    pub low_fraction: f64,
    pub dynamic_share: f64,
}

impl ResidualRule {
    /// The residual flow of an intake with the mean flow `mean_m3s` and the mean annual low
    /// flow `low_m3s`.
    pub fn for_intake(&self, mean_m3s: f64, low_m3s: f64) -> ResidualFlow {
        ResidualFlow {
            base_m3s: (self.mean_fraction.max(0.0) * mean_m3s.max(0.0))
                .max(self.low_fraction.max(0.0) * low_m3s.max(0.0)),
            dynamic_share: self.dynamic_share.clamp(0.0, 1.0),
        }
    }

    /// Linear blend between two rules (`t` = 0 gives `self`, 1 gives `other`); a law level
    /// between "none" and "strict" maps to a blend.
    pub fn blend(&self, other: &Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: f64, b: f64| a + t * (b - a);
        Self {
            mean_fraction: mix(self.mean_fraction, other.mean_fraction),
            low_fraction: mix(self.low_fraction, other.low_fraction),
            dynamic_share: mix(self.dynamic_share, other.dynamic_share),
        }
    }
}

/// Operating rules that the law sets for every plant of the country.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Operation {
    /// Residual flow at diversions.
    pub residual: ResidualRule,
    /// Largest allowed peak-to-base flow ratio below storage plants; `None` = no limit.
    pub peaking_limit: Option<f64>,
}

/// One row of the region table of plants (`hydropower/plants.csv`). Values that the sources
/// do not give are `None` and are derived by [`Plant::resolve`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Plant {
    pub id: String,
    pub name: String,
    pub kind: PlantKind,
    pub river: String,
    pub source: String,
    /// Unit of the river network the plant sits on.
    pub unit: usize,
    /// Share of the unit's outflow that reaches the intake (upstream area at the plant over the
    /// upstream area at the unit outlet), 0 to [`MAX_INFLOW_SHARE`]; above 1 for a plant below the
    /// outlet of the unit it reads (on a tributary near its mouth, inside the next unit).
    pub inflow_share: f64,
    /// First year of operation; `None` = operating at the start of every run.
    pub year: Option<i32>,
    /// Installed turbine capacity, MW.
    pub capacity_mw: f64,
    /// Net head at the design flow, m.
    pub head_m: Option<f64>,
    /// Design (turbine) flow, m3/s.
    pub design_flow_m3s: Option<f64>,
    /// Overall efficiency; `None` = the default of the kind.
    pub efficiency: Option<f64>,
    /// Diversion plant (a reach between weir and powerhouse that keeps only the residual flow).
    pub diversion: bool,
    /// Operated by a reservoir of the water-body table: the plant turbines the reservoir's
    /// outflow (release and spill) at `intake_unit`; the reservoir's own operating rule decides the
    /// release.
    pub waterbody: bool,
    /// Unit whose outflow reaches the intake when it is not the plant's own unit (the reservoir of
    /// an Alpine storage scheme lies upstream of the powerhouse); `None` = the plant's unit.
    pub intake_unit: Option<usize>,
    /// Live storage of the plant's own store, m3 (storage plants without a water body); 0 = none.
    pub storage_m3: f64,
    /// Pumping capacity, MW (pumped storage).
    pub pump_mw: f64,
    /// Energy capacity of the upper reservoir, MWh (pumped storage), 0 if not known.
    pub storage_mwh: f64,
    /// Mean annual generation reported by the source, GWh (for validation only).
    pub reported_gwh: Option<f64>,
    /// Full-load hours of a storage plant per year at its natural inflow; sets the mean inflow
    /// of a store whose catchment the network does not resolve (`None` = the default of the
    /// kind).
    pub full_load_hours: Option<f64>,
    /// Share of the output that counts for the country (border plants split their output with
    /// the neighbour), 0 to 1.
    pub national_share: f64,
    /// Published catchment of the water the plant turbines (its reservoir's own catchment and the
    /// intakes of its collector tunnels), km2, from the scheme table: the plant then takes
    /// `inflow_share` (that catchment over the area at the outlet of the intake unit) of the
    /// intake unit's outflow, the volume the simulated runoff gives, instead of the volume of
    /// its full-load hours. `None` without one.
    pub catchment_km2: Option<f64>,
}

const COLUMNS: &str = "id,name,kind,river,source,unit,inflow_share,year,capacity_mw,head_m,design_flow_m3s,\
efficiency,diversion,waterbody,storage_m3,pump_mw,storage_mwh,reported_gwh,full_load_hours,national_share,intake_unit,\
catchment_km2";

fn opt_text(v: Option<f64>, decimals: usize) -> String {
    v.map_or(String::new(), |x| format!("{x:.decimals$}"))
}

impl Plant {
    /// Table header line.
    pub fn header() -> &'static str {
        COLUMNS
    }

    /// One CSV line (commas in texts are replaced).
    pub fn to_csv(&self) -> String {
        format!(
            "{},{},{},{},{},{},{:.4},{},{:.3},{},{},{},{},{},{:.0},{:.3},{:.0},{},{},{:.2},{},{}",
            self.id,
            self.name.replace(',', " "),
            self.kind.name(),
            self.river.replace(',', " "),
            self.source.replace(',', ";"),
            self.unit,
            self.inflow_share,
            self.year.map_or(String::new(), |y| y.to_string()),
            self.capacity_mw,
            opt_text(self.head_m, 2),
            opt_text(self.design_flow_m3s, 3),
            opt_text(self.efficiency, 3),
            u8::from(self.diversion),
            u8::from(self.waterbody),
            self.storage_m3,
            self.pump_mw,
            self.storage_mwh,
            opt_text(self.reported_gwh, 1),
            opt_text(self.full_load_hours, 0),
            self.national_share,
            self.intake_unit.map_or(String::new(), |u| u.to_string()),
            opt_text(self.catchment_km2, 1),
        )
    }

    /// Parses the region table (header plus one line per plant).
    pub fn parse_table(text: &str) -> Result<Vec<Plant>, String> {
        csv_rows(text)?
            .iter()
            .map(|r| {
                let p = Plant {
                    id: r["id"].clone(),
                    name: r["name"].clone(),
                    kind: PlantKind::parse(&r["kind"])?,
                    river: r["river"].clone(),
                    source: r["source"].clone(),
                    unit: num(r, "unit")? as usize,
                    inflow_share: num(r, "inflow_share")?,
                    year: opt(r, "year").map(|y| y as i32),
                    capacity_mw: num(r, "capacity_mw")?,
                    head_m: opt(r, "head_m").filter(|h| *h > 0.0),
                    design_flow_m3s: opt(r, "design_flow_m3s").filter(|q| *q > 0.0),
                    efficiency: opt(r, "efficiency").filter(|e| *e > 0.0),
                    diversion: num(r, "diversion")? > 0.5,
                    waterbody: num(r, "waterbody")? > 0.5,
                    storage_m3: num(r, "storage_m3")?,
                    pump_mw: num(r, "pump_mw")?,
                    storage_mwh: num(r, "storage_mwh")?,
                    reported_gwh: opt(r, "reported_gwh"),
                    full_load_hours: opt(r, "full_load_hours").filter(|h| *h > 0.0),
                    national_share: opt(r, "national_share").unwrap_or(1.0).clamp(0.0, 1.0),
                    intake_unit: opt(r, "intake_unit").map(|u| u as usize),
                    catchment_km2: opt(r, "catchment_km2").filter(|a| *a > 0.0),
                };
                if p.capacity_mw.is_nan() || p.capacity_mw <= 0.0 {
                    return Err(format!("{}: capacity must be positive", p.id));
                }
                if !(0.0..=MAX_INFLOW_SHARE).contains(&p.inflow_share) {
                    return Err(format!(
                        "{}: inflow share outside 0..{MAX_INFLOW_SHARE}",
                        p.id
                    ));
                }
                Ok(p)
            })
            .collect()
    }

    /// Unit whose outflow reaches the intake.
    pub fn intake(&self) -> usize {
        self.intake_unit.unwrap_or(self.unit)
    }

    /// Operating in `year`.
    pub fn operating(&self, year: i32) -> bool {
        self.year.is_none_or(|y| y <= year)
    }

    /// The plant with every design value fixed: the design flow from the head and capacity, or
    /// `design_factor` times the mean flow at the intake, and the head from the capacity and the
    /// design flow (module documentation). `unit_mean_m3s` and `unit_low_m3s` are the mean flow
    /// and the mean annual low flow at the unit outlet.
    pub fn resolve(
        &self,
        unit_mean_m3s: f64,
        unit_low_m3s: f64,
        d: &PlantDefaults,
    ) -> ResolvedPlant {
        let eta = self.efficiency.unwrap_or(match self.kind {
            PlantKind::RunOfRiver => d.efficiency_run_of_river,
            _ => d.efficiency_storage,
        });
        let own_store = self.kind.stores() && !self.waterbody;
        let (head, q_d) = match (self.head_m, self.design_flow_m3s) {
            (Some(h), Some(q)) => (h, q),
            (Some(h), None) => (h, flow_for_power_m3s(self.capacity_mw, h, eta)),
            (None, Some(q)) => (self.capacity_mw / (RHO_WATER * G * q * eta * 1e-6), q),
            (None, None) if own_store => {
                let h = d.default_head_storage_m;
                (h, flow_for_power_m3s(self.capacity_mw, h, eta))
            }
            (None, None) => {
                let mean = (unit_mean_m3s * self.inflow_share).max(0.0);
                let q = (d.design_factor_run_of_river * mean).max(1e-6);
                (self.capacity_mw / (RHO_WATER * G * q * eta * 1e-6), q)
            }
        };
        // A store whose catchment the network does not resolve (the powerhouse lies in the
        // valley, the water comes through tunnels from high side valleys) takes the mean inflow
        // that the full-load hours give, `Q = P T / (8760 rho g H eta)`, with the flow pattern
        // of its unit (or of the reservoir's outflow).
        // A plant on a reservoir of the water-body table takes the same volume from the outflow of
        // the reservoir's unit (the reservoir regulates the whole unit; its own catchment and the
        // tunnels of the scheme are not resolved): the regulated pattern, the volume of the
        // full-load hours. A share of zero (a pump-turbine beside a larger plant) stays zero.
        // A plant with a published catchment (scheme table) takes the simulated water of that
        // catchment instead.
        let by_hours = self.catchment_km2.is_none()
            && self.kind.stores()
            && self.inflow_share > 0.0
            && (own_store || self.waterbody);
        let share = if by_hours {
            let hours = self.full_load_hours.unwrap_or(match self.kind {
                PlantKind::PumpedStorage => d.full_load_hours_pumped,
                _ => d.full_load_hours_storage,
            });
            let q_mean = flow_for_power_m3s(self.capacity_mw, head, eta) * hours / 8760.0;
            // The tunnels collect from side valleys, so the share is not bounded by the area at
            // the powerhouse; with the default hours it is bounded by the unit's whole outflow,
            // with published hours (the scheme table: the natural generation of a scheme that
            // collects from several units) not.
            if unit_mean_m3s <= 0.0 {
                0.0
            } else if self.full_load_hours.is_some() {
                q_mean / unit_mean_m3s
            } else {
                (q_mean / unit_mean_m3s).min(1.0)
            }
        } else {
            self.inflow_share
        };
        let mean = (unit_mean_m3s * share).max(0.0);
        let low = (unit_low_m3s * share).max(0.0);
        // Tailwater depth at the design flow from downstream hydraulic geometry d = c Q^f.
        let tailwater = d.tailwater_coefficient * q_d.max(0.0).powf(d.depth_exponent);
        let storage_m3 = if !own_store {
            0.0
        } else if self.storage_m3 > 0.0 {
            self.storage_m3
        } else if self.storage_mwh > 0.0 && head > 0.0 {
            // E = rho g V H eta: the volume that holds the energy of the upper reservoir.
            self.storage_mwh * 3.6e9 / (RHO_WATER * G * head * eta)
        } else {
            d.store_share_of_annual_inflow * mean * 365.0 * DAY_S
        };
        ResolvedPlant {
            plant: self.clone(),
            inflow_share: share,
            efficiency: eta,
            head_m: head.max(0.0),
            design_flow_m3s: q_d.max(0.0),
            mean_flow_m3s: mean,
            low_flow_m3s: low,
            tailwater_depth_m: tailwater,
            depth_exponent: d.depth_exponent,
            min_load: d.min_load,
            storage_m3,
        }
    }
}

/// Defaults of the plant derivation and operation (`regions/common/hydropower.toml`).
#[derive(Clone, Debug, PartialEq)]
pub struct PlantDefaults {
    pub efficiency_run_of_river: f64,
    pub efficiency_storage: f64,
    /// Design flow over the mean flow at the intake when the sources give neither head nor flow.
    pub design_factor_run_of_river: f64,
    /// Head of a storage plant whose source gives neither head nor flow, m.
    pub default_head_storage_m: f64,
    /// Full-load hours per year of the natural inflow of storage and pumped-storage plants.
    pub full_load_hours_storage: f64,
    pub full_load_hours_pumped: f64,
    /// Live storage of a plant's own store as a share of its annual inflow, when the source
    /// gives neither volume nor energy.
    pub store_share_of_annual_inflow: f64,
    /// Move the plants' own stores into the basin's water bodies (synthetic reservoirs at the
    /// plant unit) so that they shift the routed flow as well as the energy; default off.
    pub move_water: bool,
    /// Minimum part load of the turbines, share of the design flow.
    pub min_load: f64,
    /// Tailwater depth `d = c Q^f` (downstream hydraulic geometry), coefficient and exponent.
    pub tailwater_coefficient: f64,
    pub depth_exponent: f64,
    /// Peak hours per day of storage plants.
    pub peak_hours: f64,
    /// Peak-to-base ratios of good status and of failed status (stress index thresholds).
    pub ratio_good: f64,
    pub ratio_poor: f64,
    /// Rule curve of the plants' own stores (target share of the live storage by month).
    pub rule_curve: [f64; 12],
    pub flood_release_days: f64,
    pub hedging_exponent: f64,
    /// Share of the live storage at the start of a run.
    pub initial_fraction: f64,
    /// Run-of-river plants with at least this head are diversions when the source does not say.
    pub diversion_head_m: f64,
    /// Generating and pumping efficiency of pumped storage.
    pub pumped_generating_efficiency: f64,
    pub pumped_pumping_efficiency: f64,
    /// Hours of full turbine power the upper reservoir holds when the source gives no MWh.
    pub pumped_hours: f64,
}

impl PlantDefaults {
    /// Reads the defaults from TOML layers (`regions/common/hydropower.toml` and an optional
    /// region layer).
    pub fn from_layers(layers: &[&str]) -> Result<Self, String> {
        let d = Defaults::from_layers(layers)?;
        Ok(Self {
            efficiency_run_of_river: d.number("plant.efficiency_run_of_river")?,
            efficiency_storage: d.number("plant.efficiency_storage")?,
            design_factor_run_of_river: d.number("plant.design_factor_run_of_river")?,
            default_head_storage_m: d.number("plant.default_head_storage_m")?,
            full_load_hours_storage: d.number("plant.full_load_hours_storage")?,
            full_load_hours_pumped: d.number("plant.full_load_hours_pumped")?,
            store_share_of_annual_inflow: d.number("store.share_of_annual_inflow")?,
            move_water: d
                .value("store.move_water")
                .ok()
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            min_load: d.number("plant.min_load")?,
            tailwater_coefficient: d.number("plant.tailwater_coefficient")?,
            depth_exponent: d.number("plant.depth_exponent")?,
            peak_hours: d.number("operation.peak_hours")?,
            ratio_good: d.number("operation.ratio_good")?,
            ratio_poor: d.number("operation.ratio_poor")?,
            rule_curve: d.rule_curve("hydropower")?,
            flood_release_days: d.number("store.flood_release_days")?,
            hedging_exponent: d.number("store.hedging_exponent")?,
            initial_fraction: d.number("store.initial_fraction")?,
            diversion_head_m: d.number("plant.diversion_head_m")?,
            pumped_generating_efficiency: d.number("pumped.generating_efficiency")?,
            pumped_pumping_efficiency: d.number("pumped.pumping_efficiency")?,
            pumped_hours: d.number("pumped.hours")?,
        })
    }
}

/// A plant with every design value fixed (see [`Plant::resolve`]).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ResolvedPlant {
    pub plant: Plant,
    /// Share of the unit's outflow that reaches the intake (for an own store from the
    /// full-load hours).
    pub inflow_share: f64,
    pub efficiency: f64,
    /// Net head at the design flow, m.
    pub head_m: f64,
    pub design_flow_m3s: f64,
    /// Mean flow and mean annual low flow at the intake, m3/s.
    pub mean_flow_m3s: f64,
    pub low_flow_m3s: f64,
    /// River depth below the plant at the design flow, m.
    pub tailwater_depth_m: f64,
    pub depth_exponent: f64,
    pub min_load: f64,
    /// Live storage of the plant's own store, m3 (0 without one).
    pub storage_m3: f64,
}

/// One day of one plant.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlantDay {
    /// Flow at the intake, m3/s.
    pub intake_m3s: f64,
    /// Flow through the turbines (daily mean), m3/s.
    pub turbine_m3s: f64,
    /// Flow left in the river at the intake (diversions: the residual-flow reach), m3/s.
    pub residual_m3s: f64,
    /// Flow over the weir or spillway beyond the turbines and the residual flow, m3/s.
    pub spill_m3s: f64,
    /// Net head, m.
    pub head_m: f64,
    /// Energy of the day, MWh.
    pub energy_mwh: f64,
    /// Peak-to-base flow ratio of the day below the plant (1 = no peaking).
    pub peak_ratio: f64,
    /// Share of the day's energy generated in the peak hours.
    pub peak_share: f64,
    /// Turbine flow in the peak hours and in the other hours (storage plants), m3/s.
    pub peak_m3s: f64,
    pub base_m3s: f64,
}

impl ResolvedPlant {
    /// Net head at the river flow `q_m3s` (tailwater rise above the design flow).
    pub fn net_head_m(&self, q_m3s: f64) -> f64 {
        if self.design_flow_m3s <= 0.0 || q_m3s <= self.design_flow_m3s {
            return self.head_m;
        }
        let rise = self.tailwater_depth_m
            * ((q_m3s / self.design_flow_m3s).powf(self.depth_exponent) - 1.0);
        (self.head_m - rise).max(0.0)
    }

    /// Power in MW of the turbine flow `q_t` at the river flow `q_river`, capped at the
    /// installed capacity.
    pub fn power_mw(&self, q_t: f64, q_river: f64) -> f64 {
        hydraulic_power_mw(q_t, self.net_head_m(q_river), self.efficiency)
            .min(self.plant.capacity_mw)
    }

    /// Residual flow of this intake under `rule`; barrage plants keep none.
    pub fn residual(&self, rule: &ResidualRule) -> ResidualFlow {
        if self.plant.diversion {
            rule.for_intake(self.mean_flow_m3s, self.low_flow_m3s)
        } else {
            ResidualFlow::NONE
        }
    }

    /// A day of a run-of-river or diversion plant at the intake flow `q_m3s` (module
    /// documentation). `turbine + residual + spill = intake`.
    pub fn run_of_river_day(&self, q_m3s: f64, residual: &ResidualFlow) -> PlantDay {
        let q = q_m3s.max(0.0);
        let r = residual.at(q);
        let usable = (q - r).max(0.0);
        let q_t = if usable >= self.min_load * self.design_flow_m3s && usable > 0.0 {
            usable.min(self.design_flow_m3s)
        } else {
            0.0
        };
        let p = self.power_mw(q_t, q);
        PlantDay {
            intake_m3s: q,
            turbine_m3s: q_t,
            residual_m3s: r,
            spill_m3s: (q - r - q_t).max(0.0),
            head_m: self.net_head_m(q),
            energy_mwh: p * HOURS,
            peak_ratio: 1.0,
            peak_share: 0.0,
            peak_m3s: q_t,
            base_m3s: q_t,
        }
    }

    /// A day of a storage plant that turbines `release_m3s` (daily mean) of the store or
    /// reservoir, with `other_m3s` passing the plant outside the turbines (residual flow,
    /// spill), the peak hours `peak_hours` and the peaking limit `limit`.
    pub fn storage_day(
        &self,
        release_m3s: f64,
        other_m3s: f64,
        peak_hours: f64,
        limit: Option<f64>,
    ) -> PlantDay {
        let rel = release_m3s.max(0.0);
        let q_t = rel.min(self.design_flow_m3s);
        let spill = rel - q_t;
        let other = other_m3s.max(0.0) + spill;
        let pk = peak_operation(q_t, self.design_flow_m3s, other, peak_hours, limit);
        // Energy at the hourly flows (the head is the design head: high-head plants).
        let p_peak = self.power_mw(pk.peak_m3s, pk.peak_m3s + other);
        let p_base = self.power_mw(pk.base_m3s, pk.base_m3s + other);
        let e = p_peak * pk.peak_hours + p_base * (HOURS - pk.peak_hours);
        let e_peak = p_peak * pk.peak_hours;
        PlantDay {
            intake_m3s: rel + other_m3s.max(0.0),
            turbine_m3s: q_t,
            residual_m3s: other_m3s.max(0.0),
            spill_m3s: spill,
            head_m: self.head_m,
            energy_mwh: e,
            peak_ratio: pk.ratio,
            peak_share: if e > 0.0 { e_peak / e } else { 0.0 },
            peak_m3s: pk.peak_m3s,
            base_m3s: pk.base_m3s,
        }
    }
}

/// Sub-daily operation of a storage plant (module documentation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peaking {
    /// Turbine flow in the peak hours and in the other hours, m3/s.
    pub peak_m3s: f64,
    pub base_m3s: f64,
    /// Hours at the peak flow.
    pub peak_hours: f64,
    /// Peak-to-base ratio of the river flow below the plant.
    pub ratio: f64,
}

/// Splits the daily mean turbine flow `mean_m3s` into peak and base flow: the turbines run at up
/// to `design_m3s` in the `peak_hours`, the rest of the volume is base load; with the flow
/// `other_m3s` passing outside the turbines the river below sees a ratio of `(other + peak) /
/// (other + base)`, which `limit` caps. The daily volume is kept exactly:
/// `peak h + base (24 - h) = 24 mean`.
pub fn peak_operation(
    mean_m3s: f64,
    design_m3s: f64,
    other_m3s: f64,
    peak_hours: f64,
    limit: Option<f64>,
) -> Peaking {
    let qm = mean_m3s.max(0.0);
    let qo = other_m3s.max(0.0);
    let h = peak_hours.clamp(1.0, HOURS);
    if qm <= 0.0 {
        return Peaking {
            peak_m3s: 0.0,
            base_m3s: 0.0,
            peak_hours: h,
            ratio: 1.0,
        };
    }
    let rest = HOURS - h;
    // Unconstrained: as much as possible in the peak hours.
    let mut qp = (HOURS * qm / h).min(design_m3s.max(qm));
    let mut qb = if rest > 0.0 {
        ((HOURS * qm - qp * h) / rest).max(0.0)
    } else {
        qp
    };
    let ratio = |p: f64, b: f64| {
        if qo + b > 1e-12 {
            (qo + p) / (qo + b)
        } else {
            f64::INFINITY
        }
    };
    if let Some(r) = limit.filter(|r| *r >= 1.0)
        && ratio(qp, qb) > r
        && rest > 0.0
    {
        qp = (HOURS * qm + rest * qo * (1.0 - 1.0 / r)) / (h + rest / r);
        qp = qp.max(qm);
        qb = ((HOURS * qm - qp * h) / rest).max(0.0);
    }
    let rt = ratio(qp, qb);
    Peaking {
        peak_m3s: qp,
        base_m3s: qb,
        peak_hours: h,
        ratio: if rt.is_finite() { rt } else { f64::MAX },
    }
}

/// The own store of a storage plant without a reservoir in the water-body table: a reservoir of
/// `storage_m3` live volume on the intake flow with the hydropower rule curve. It shifts the
/// energy of the plant through the year; the routed river flow is not changed (documented
/// simplification, `docs/modules/hydropower.md`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlantStore {
    pub reservoir: Reservoir,
    /// Base release (the mean inflow), m3 per day.
    pub base_m3: f64,
}

impl PlantStore {
    /// A store of `live_m3` with the defaults' rule curve, started at `initial_fraction`.
    pub fn new(
        live_m3: f64,
        mean_inflow_m3s: f64,
        max_release_m3s: f64,
        d: &PlantDefaults,
    ) -> Self {
        let cap = live_m3.max(1.0);
        let params = ReservoirParams {
            capacity_m3: cap,
            dead_storage_m3: 0.0,
            // Area does not matter (no evaporation on the store); a nominal shape.
            bathymetry: Bathymetry::from_volume_area(cap, cap / OWN_STORE_MEAN_DEPTH_M, 1.5),
            min_release_m3s: 0.0,
            max_release_m3s: max_release_m3s.max(mean_inflow_m3s).max(1e-6) * 4.0,
            sedimentation_per_year: 0.0,
            policy: crate::lakes::ReleasePolicy::RuleCurve {
                curve: RuleCurve::monthly(d.rule_curve),
                flood_release_days: d.flood_release_days,
                hedging_exponent: d.hedging_exponent,
            },
        };
        Self {
            reservoir: Reservoir::new(params, d.initial_fraction * cap),
            base_m3: mean_inflow_m3s.max(0.0) * DAY_S,
        }
    }

    /// One day: the intake flow `inflow_m3s` enters, the release (m3/s) leaves for the turbines.
    pub fn step(&mut self, inflow_m3s: f64, day_of_year: u32) -> f64 {
        let out = self.reservoir.step(
            &Forcing {
                inflow_m3: inflow_m3s.max(0.0) * DAY_S,
                precip_mm: 0.0,
                evaporation_mm: 0.0,
                withdrawal_m3: 0.0,
                demand_m3: self.base_m3,
            },
            day_of_year,
        );
        out.outflow_m3 / DAY_S
    }

    pub fn storage_m3(&self) -> f64 {
        self.reservoir.storage_m3
    }
}

/// Pumped storage as an energy store, MWh and MW.
#[derive(Clone, Debug, PartialEq)]
pub struct EnergyStore {
    pub capacity_mwh: f64,
    /// Largest pumping (charging) and turbine (discharging) power, MW.
    pub charge_mw: f64,
    pub discharge_mw: f64,
    /// Pumping efficiency (electricity to stored energy) and generating efficiency.
    pub charge_efficiency: f64,
    pub discharge_efficiency: f64,
    /// Energy stored (potential energy of the upper water at the generator), MWh.
    pub level_mwh: f64,
}

impl EnergyStore {
    /// Takes up to `offered_mwh` of electricity over `hours`; returns the electricity drawn.
    pub fn charge(&mut self, offered_mwh: f64, hours: f64) -> f64 {
        let room = (self.capacity_mwh - self.level_mwh).max(0.0) / self.charge_efficiency.max(1e-9);
        let drawn = offered_mwh
            .max(0.0)
            .min(self.charge_mw * hours.max(0.0))
            .min(room);
        self.level_mwh = (self.level_mwh + drawn * self.charge_efficiency).min(self.capacity_mwh);
        drawn
    }

    /// Delivers up to `wanted_mwh` of electricity over `hours`; returns the electricity
    /// delivered.
    pub fn discharge(&mut self, wanted_mwh: f64, hours: f64) -> f64 {
        let avail = self.level_mwh.max(0.0) * self.discharge_efficiency;
        let out = wanted_mwh
            .max(0.0)
            .min(self.discharge_mw * hours.max(0.0))
            .min(avail);
        self.level_mwh = (self.level_mwh - out / self.discharge_efficiency.max(1e-9)).max(0.0);
        out
    }

    /// Round-trip efficiency.
    pub fn round_trip(&self) -> f64 {
        self.charge_efficiency * self.discharge_efficiency
    }
}

/// Generation of the plants the region table does not list one by one (small hydropower), by
/// year: mean annual GWh at points `(year, GWh)`, linear between them and constant outside. The
/// generation of a season follows the simulated capacity factor of the listed small run-of-river
/// plants relative to its mean (the caller supplies that anomaly).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SmallHydro {
    pub points: Vec<(i32, f64)>,
}

impl SmallHydro {
    /// From the optional `[small_hydro] points = [[year, gwh], ...]` of the defaults layers.
    pub fn from_layers(layers: &[&str]) -> Result<Self, String> {
        let d = Defaults::from_layers(layers)?;
        let Ok(v) = d.value("small_hydro.points") else {
            return Ok(Self::default());
        };
        let toml::Value::Array(a) = v else {
            return Err("small_hydro.points must be an array of [year, gwh]".into());
        };
        let mut points = Vec::new();
        for p in a {
            let pair = p
                .as_array()
                .ok_or("small_hydro.points: [year, gwh] pairs")?;
            let n = |x: &toml::Value| x.as_float().or(x.as_integer().map(|i| i as f64));
            match pair.as_slice() {
                [y, g] => points.push((
                    n(y).ok_or("small_hydro year")? as i32,
                    n(g).ok_or("small_hydro gwh")?,
                )),
                _ => return Err("small_hydro.points: [year, gwh] pairs".into()),
            }
        }
        points.sort_by_key(|p| p.0);
        Ok(Self { points })
    }

    /// Mean annual generation in `year`, GWh.
    pub fn gwh(&self, year: i32) -> f64 {
        let p = &self.points;
        match p.iter().position(|q| q.0 >= year) {
            None => p.last().map_or(0.0, |q| q.1),
            Some(0) => p[0].1,
            Some(i) => {
                let (a, b) = (p[i - 1], p[i]);
                a.1 + (b.1 - a.1) * f64::from(year - a.0) / f64::from(b.0 - a.0)
            }
        }
    }
}

/// Mean depth of a plant's own store, whose sources give a volume but no area, m (assumed).
const OWN_STORE_MEAN_DEPTH_M: f64 = 20.0;

/// A synthetic reservoir built from the own stores of the plants on one unit: the basin
/// attaches it as the unit's water body (with `share` of the unit's outflow passing it), so
/// the storage shifts the routed flow as well as the energy.
#[derive(Clone, Debug)]
pub struct SyntheticStore {
    pub unit: usize,
    pub reservoir: Reservoir,
    /// Share of the unit's outflow that passes the store (sum of the plant inflow shares).
    pub share: f64,
}

/// Totals of one day of a fleet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FleetDay {
    pub plants: Vec<PlantDay>,
    /// Energy of the operating plants, MWh, by kind (run of river, storage, pumped storage).
    pub energy_mwh: [f64; 3],
}

impl FleetDay {
    pub fn total_mwh(&self) -> f64 {
        self.energy_mwh.iter().sum()
    }
}

/// The plants of a region with their stores; steps them day by day on the unit outflows.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Fleet {
    pub plants: Vec<ResolvedPlant>,
    stores: Vec<Option<PlantStore>>,
    pub peak_hours: f64,
}

impl Fleet {
    /// Resolves the plants against the mean and low flows of the units (indexed by unit, m3/s).
    pub fn new(
        plants: &[Plant],
        unit_mean_m3s: &[f64],
        unit_low_m3s: &[f64],
        d: &PlantDefaults,
    ) -> Self {
        let resolved: Vec<ResolvedPlant> = plants
            .iter()
            .map(|p| {
                let mean = unit_mean_m3s.get(p.intake()).copied().unwrap_or(0.0);
                let low = unit_low_m3s.get(p.intake()).copied().unwrap_or(0.0);
                p.resolve(mean, low, d)
            })
            .collect();
        let stores = resolved.iter().map(|r| Self::store_of(r, d)).collect();
        Self {
            plants: resolved,
            stores,
            peak_hours: d.peak_hours,
        }
    }

    fn store_of(r: &ResolvedPlant, d: &PlantDefaults) -> Option<PlantStore> {
        (r.storage_m3 > 0.0)
            .then(|| PlantStore::new(r.storage_m3, r.mean_flow_m3s, r.design_flow_m3s, d))
    }

    /// Adds a plant (built in the game) to the fleet.
    pub fn push(&mut self, plant: ResolvedPlant, d: &PlantDefaults) {
        self.stores.push(Self::store_of(&plant, d));
        self.plants.push(plant);
    }

    /// Water in the plants' own stores, m3.
    pub fn store_m3(&self) -> f64 {
        self.stores
            .iter()
            .flatten()
            .map(PlantStore::storage_m3)
            .sum()
    }

    /// Moves the plants' own stores out of the fleet into one synthetic reservoir per unit
    /// (for a basin to route the water): returns the reservoirs and clears the stores. Empty
    /// unless `defaults.move_water` is on. The plants then turbine the regulated outflow of
    /// their unit, like plants linked to a reservoir.
    pub fn take_own_stores(
        &mut self,
        d: &PlantDefaults,
        keep: impl Fn(usize) -> bool,
    ) -> Vec<SyntheticStore> {
        if !d.move_water {
            return Vec::new();
        }
        let mut by_unit: BTreeMap<usize, (f64, f64, f64, f64)> = BTreeMap::new();
        for (i, p) in self.plants.iter().enumerate() {
            if !keep(p.plant.unit) {
                continue;
            }
            let Some(store) = self.stores[i].take() else {
                continue;
            };
            let e = by_unit.entry(p.plant.unit).or_insert((0.0, 0.0, 0.0, 0.0));
            e.0 += store.reservoir.params.capacity_m3;
            e.1 += store.reservoir.storage_m3;
            e.2 += p.inflow_share;
            e.3 = e.3.max(store.reservoir.params.max_release_m3s);
        }
        by_unit
            .into_iter()
            .map(|(unit, (cap, live, share, max_release))| {
                let cap = cap.max(1.0);
                let params = ReservoirParams {
                    capacity_m3: cap,
                    dead_storage_m3: 0.0,
                    bathymetry: Bathymetry::from_volume_area(
                        cap,
                        cap / OWN_STORE_MEAN_DEPTH_M,
                        1.5,
                    ),
                    min_release_m3s: 0.0,
                    max_release_m3s: max_release.max(1e-6),
                    sedimentation_per_year: 0.0,
                    policy: crate::lakes::ReleasePolicy::RuleCurve {
                        curve: RuleCurve::monthly(d.rule_curve),
                        flood_release_days: d.flood_release_days,
                        hedging_exponent: d.hedging_exponent,
                    },
                };
                SyntheticStore {
                    unit,
                    reservoir: Reservoir::new(params, live.min(cap)),
                    share: share.clamp(0.0, 1.0),
                }
            })
            .collect()
    }

    /// One day: `unit_outflow_m3s` is the daily outflow of every unit, `year` and `day_of_year`
    /// the date. Plants that are not operating in `year` give an empty day.
    pub fn step(
        &mut self,
        year: i32,
        day_of_year: u32,
        unit_outflow_m3s: &[f64],
        op: &Operation,
    ) -> FleetDay {
        let mut out = FleetDay {
            plants: Vec::with_capacity(self.plants.len()),
            energy_mwh: [0.0; 3],
        };
        for (p, store) in self.plants.iter().zip(self.stores.iter_mut()) {
            if !p.plant.operating(year) {
                out.plants.push(PlantDay {
                    peak_ratio: 1.0,
                    ..PlantDay::default()
                });
                continue;
            }
            let q = unit_outflow_m3s
                .get(p.plant.intake())
                .copied()
                .unwrap_or(0.0)
                .max(0.0)
                * p.inflow_share;
            let residual = p.residual(&op.residual);
            let day = if p.plant.kind.stores() {
                // The residual flow stays in the river at the intake, the rest reaches the store
                // (or is the reservoir's release when a water body regulates the unit).
                let r = residual.at(q);
                let available = q - r;
                let release = match store.as_mut() {
                    Some(s) => s.step(available, day_of_year),
                    None => available,
                };
                p.storage_day(release, r, self.peak_hours, op.peaking_limit)
            } else {
                p.run_of_river_day(q, &residual)
            };
            let k = match p.plant.kind {
                PlantKind::RunOfRiver => 0,
                PlantKind::Storage => 1,
                PlantKind::PumpedStorage => 2,
            };
            out.energy_mwh[k] += day.energy_mwh;
            out.plants.push(day);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> PlantDefaults {
        PlantDefaults {
            efficiency_run_of_river: 0.88,
            efficiency_storage: 0.85,
            design_factor_run_of_river: 1.4,
            default_head_storage_m: 500.0,
            full_load_hours_storage: 1800.0,
            full_load_hours_pumped: 600.0,
            store_share_of_annual_inflow: 0.3,
            move_water: false,
            min_load: 0.15,
            tailwater_coefficient: 0.27,
            depth_exponent: 0.4,
            peak_hours: 6.0,
            ratio_good: 3.0,
            ratio_poor: 5.0,
            rule_curve: [
                0.45, 0.35, 0.25, 0.25, 0.45, 0.75, 0.95, 1.0, 1.0, 0.95, 0.8, 0.6,
            ],
            flood_release_days: 10.0,
            hedging_exponent: 1.0,
            initial_fraction: 0.7,
            diversion_head_m: 25.0,
            pumped_generating_efficiency: 0.9,
            pumped_pumping_efficiency: 0.87,
            pumped_hours: 8.0,
        }
    }

    fn plant(kind: PlantKind) -> Plant {
        Plant {
            id: "p".into(),
            name: "Test".into(),
            kind,
            river: "River".into(),
            source: "test".into(),
            unit: 0,
            inflow_share: 1.0,
            year: None,
            capacity_mw: 10.0,
            head_m: Some(10.0),
            design_flow_m3s: None,
            efficiency: Some(0.9),
            diversion: true,
            waterbody: false,
            storage_m3: 0.0,
            pump_mw: 0.0,
            storage_mwh: 0.0,
            reported_gwh: None,
            full_load_hours: None,
            national_share: 1.0,
            intake_unit: None,
            catchment_km2: None,
        }
    }

    /// Deterministic pseudo-random numbers in [0, 1).
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    #[test]
    fn hydraulic_power_matches_the_reference_value() {
        // rho g Q H: 1 m3/s falling 100 m carries 981 kW (ESHA 2004: P [kW] = 9.81 Q H eta).
        assert!((hydraulic_power_mw(1.0, 100.0, 1.0) - 0.981).abs() < 1e-12);
        assert!((hydraulic_power_mw(10.0, 10.0, 0.9) - 0.8829).abs() < 1e-12);
        let q = flow_for_power_m3s(0.8829, 10.0, 0.9);
        assert!((q - 10.0).abs() < 1e-9);
        assert_eq!(flow_for_power_m3s(1.0, 0.0, 0.9), 0.0);
        assert_eq!(hydraulic_power_mw(-1.0, 10.0, 0.9), 0.0);
    }

    #[test]
    fn residual_flow_rule() {
        let r = ResidualFlow {
            base_m3s: 2.0,
            dynamic_share: 0.2,
        };
        assert_eq!(r.at(1.0), 1.0); // never more than the river
        assert!((r.at(2.0) - 2.0).abs() < 1e-12);
        assert!((r.at(12.0) - 4.0).abs() < 1e-12); // 2 + 0.2 * 10
        let rule = ResidualRule {
            mean_fraction: 0.1,
            low_fraction: 1.0,
            dynamic_share: 0.0,
        };
        // The larger of 10 % of the mean flow (3) and the low flow (2).
        assert!((rule.for_intake(30.0, 2.0).base_m3s - 3.0).abs() < 1e-12);
        assert!((rule.for_intake(30.0, 5.0).base_m3s - 5.0).abs() < 1e-12);
        let none = ResidualRule::default();
        let half = none.blend(&rule, 0.5);
        assert!(
            (half.mean_fraction - 0.05).abs() < 1e-12 && (half.low_fraction - 0.5).abs() < 1e-12
        );
    }

    #[test]
    fn run_of_river_conserves_water_and_keeps_the_residual_flow() {
        let d = defaults();
        let p = plant(PlantKind::RunOfRiver).resolve(20.0, 3.0, &d);
        // Design flow from capacity and head: 10 MW / (9.81 kW/m4 * 10 m * 0.9) = 113.3 m3/s.
        assert!((p.design_flow_m3s - 10.0 / (0.00981 * 10.0 * 0.9)).abs() < 1e-9);
        let rule = ResidualRule {
            mean_fraction: 0.1,
            low_fraction: 0.0,
            dynamic_share: 0.2,
        };
        let res = p.residual(&rule);
        let mut rng = Lcg(7);
        for _ in 0..20_000 {
            let q = 400.0 * rng.next().powi(3);
            let day = p.run_of_river_day(q, &res);
            let sum = day.turbine_m3s + day.residual_m3s + day.spill_m3s;
            assert!((sum - q).abs() < 1e-9 * q.max(1.0), "{q} {day:?}");
            assert!(day.turbine_m3s >= 0.0 && day.residual_m3s >= 0.0 && day.spill_m3s >= 0.0);
            assert!(day.residual_m3s >= res.at(q) - 1e-12);
            assert!(day.turbine_m3s <= p.design_flow_m3s + 1e-12);
            assert!(day.energy_mwh >= 0.0 && day.energy_mwh <= 24.0 * 10.0 + 1e-9);
        }
        // At the design flow the plant runs at its capacity.
        let full = p.run_of_river_day(p.design_flow_m3s, &ResidualFlow::NONE);
        assert!((full.energy_mwh - 240.0).abs() < 1e-6);
        // Below the minimum part load the turbines stop.
        let low = p.run_of_river_day(0.1 * p.design_flow_m3s, &ResidualFlow::NONE);
        assert_eq!(low.energy_mwh, 0.0);
        assert!((low.spill_m3s - 0.1 * p.design_flow_m3s).abs() < 1e-9);
    }

    #[test]
    fn a_barrage_keeps_no_residual_flow() {
        let d = defaults();
        let mut pl = plant(PlantKind::RunOfRiver);
        pl.diversion = false;
        let p = pl.resolve(100.0, 30.0, &d);
        let rule = ResidualRule {
            mean_fraction: 0.2,
            low_fraction: 1.0,
            dynamic_share: 0.2,
        };
        assert_eq!(p.residual(&rule), ResidualFlow::NONE);
    }

    #[test]
    fn the_head_falls_with_the_tailwater_in_a_flood() {
        let d = defaults();
        let mut pl = plant(PlantKind::RunOfRiver);
        pl.capacity_mw = 200.0;
        pl.head_m = Some(10.0);
        let p = pl.resolve(1500.0, 600.0, &d);
        assert_eq!(p.net_head_m(0.5 * p.design_flow_m3s), 10.0);
        // Tailwater depth d = 0.27 Q^0.4 at the design flow; at twice the design flow the
        // tailwater rises by d (2^0.4 - 1).
        let dd = 0.27 * p.design_flow_m3s.powf(0.4);
        let h2 = p.net_head_m(2.0 * p.design_flow_m3s);
        assert!((h2 - (10.0 - dd * (2f64.powf(0.4) - 1.0))).abs() < 1e-9);
        assert!(h2 < 10.0 && h2 > 0.0);
        assert_eq!(p.net_head_m(1e9), 0.0);
        // A high-head plant loses a negligible share.
        let mut hi = plant(PlantKind::RunOfRiver);
        hi.head_m = Some(400.0);
        let ph = hi.resolve(5.0, 1.0, &d);
        assert!(ph.net_head_m(2.0 * ph.design_flow_m3s) > 0.99 * 400.0);
    }

    #[test]
    fn design_values_follow_from_the_mean_flow_when_the_source_has_none() {
        let d = defaults();
        let mut pl = plant(PlantKind::RunOfRiver);
        pl.head_m = None;
        pl.inflow_share = 0.5;
        let p = pl.resolve(40.0, 8.0, &d);
        assert!((p.mean_flow_m3s - 20.0).abs() < 1e-12);
        assert!((p.design_flow_m3s - 28.0).abs() < 1e-9); // 1.4 x 20
        // The head gives the capacity at the design flow.
        let cap = hydraulic_power_mw(p.design_flow_m3s, p.head_m, p.efficiency);
        assert!((cap - 10.0).abs() < 1e-9);
    }

    #[test]
    fn peaking_keeps_the_daily_volume_and_respects_the_limit() {
        let mut rng = Lcg(3);
        for _ in 0..5_000 {
            let qm = 50.0 * rng.next();
            let qd = 20.0 + 80.0 * rng.next();
            let qo = 10.0 * rng.next();
            let h = 2.0 + 20.0 * rng.next();
            let limit = if rng.next() < 0.5 {
                None
            } else {
                Some(1.0 + 6.0 * rng.next())
            };
            let pk = peak_operation(qm.min(qd), qd, qo, h, limit);
            let vol = pk.peak_m3s * pk.peak_hours + pk.base_m3s * (24.0 - pk.peak_hours);
            assert!(
                (vol - 24.0 * qm.min(qd)).abs() < 1e-6 * (1.0 + qm),
                "{pk:?}"
            );
            assert!(pk.peak_m3s >= pk.base_m3s - 1e-9);
            assert!(pk.base_m3s >= 0.0);
            if let Some(r) = limit
                && qm > 0.0
            {
                assert!(pk.ratio <= r + 1e-6, "{pk:?} {r}");
            }
        }
        // Without a limit the plant runs its design flow in the peak hours and nothing else.
        let pk = peak_operation(5.0, 12.0, 1.0, 10.0, None);
        assert!((pk.peak_m3s - 12.0).abs() < 1e-12 && pk.base_m3s.abs() < 1e-12);
        assert!((pk.ratio - 13.0).abs() < 1e-12);
        // A ratio limit of 3 spreads the volume: (1 + p) / (1 + b) = 3.
        let lim = peak_operation(5.0, 12.0, 1.0, 10.0, Some(3.0));
        assert!(((1.0 + lim.peak_m3s) / (1.0 + lim.base_m3s) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_peaking_limit_lowers_the_peak_share_but_not_the_energy() {
        let d = defaults();
        let mut pl = plant(PlantKind::Storage);
        pl.capacity_mw = 100.0;
        pl.head_m = Some(500.0);
        pl.diversion = true;
        let p = pl.resolve(5.0, 1.0, &d);
        let free = p.storage_day(4.0, 0.5, 10.0, None);
        let lim = p.storage_day(4.0, 0.5, 10.0, Some(3.0));
        assert!(lim.peak_share < free.peak_share);
        assert!(lim.peak_ratio <= 3.0 + 1e-9 && free.peak_ratio > 3.0);
        // Same volume at the same head: the energy differs only by the capacity cap.
        assert!((lim.energy_mwh - free.energy_mwh).abs() < 1e-6 * free.energy_mwh);
    }

    #[test]
    fn the_store_shifts_energy_to_winter_and_conserves_water() {
        let d = defaults();
        let mut pl = plant(PlantKind::Storage);
        pl.capacity_mw = 100.0;
        pl.head_m = Some(800.0);
        pl.storage_m3 = 0.4 * 5.0 * 365.0 * DAY_S; // 40 % of the annual inflow
        let mut fleet = Fleet::new(&[pl], &[5.0], &[1.0], &d);
        let s0 = fleet.store_m3();
        let (mut inflow, mut release) = (0.0, 0.0);
        let (mut winter, mut summer) = (0.0, 0.0);
        let op = Operation::default();
        for year in 0..4 {
            for doy in 1..=365u32 {
                // Snowmelt regime: high flow in June, low flow in winter.
                let q = 5.0
                    * (1.0 + 0.9 * ((doy as f64 - 172.0) / 365.0 * std::f64::consts::TAU).cos());
                let day = fleet.step(2000 + year, doy, &[q], &op);
                inflow += q * fleet.plants[0].inflow_share * DAY_S;
                release += (day.plants[0].turbine_m3s + day.plants[0].spill_m3s) * DAY_S;
                if year == 3 {
                    if !(91..=304).contains(&doy) {
                        winter += day.total_mwh();
                    } else {
                        summer += day.total_mwh();
                    }
                }
            }
        }
        let s1 = fleet.store_m3();
        assert!((s0 + inflow - release - s1).abs() < 1e-6 * inflow);
        // Winter (November to March, 151 days) holds a larger share of the energy than its
        // share of the natural inflow (about 13 %).
        assert!(winter / (winter + summer) > 0.3, "{winter} {summer}");
    }

    #[test]
    fn move_water_takes_own_stores_into_synthetic_reservoirs() {
        let mut d = defaults();
        let mut pl = plant(PlantKind::Storage);
        pl.capacity_mw = 100.0;
        pl.head_m = Some(800.0);
        pl.storage_m3 = 0.4 * 5.0 * 365.0 * DAY_S;
        let mut fleet = Fleet::new(&[pl], &[5.0], &[1.0], &d);
        assert!(fleet.store_m3() > 0.0);
        assert!(fleet.take_own_stores(&d, |_| true).is_empty());
        assert!(fleet.store_m3() > 0.0);
        d.move_water = true;
        let specs = fleet.take_own_stores(&d, |_| true);
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].unit, 0);
        assert!(specs[0].reservoir.storage_m3 > 0.0);
        let p = &specs[0].reservoir.params;
        assert!(p.capacity_m3 > 0.0);
        let Bathymetry::PowerLaw { area_m2, .. } = p.bathymetry else {
            panic!("power law")
        };
        assert!((p.capacity_m3 / area_m2 - OWN_STORE_MEAN_DEPTH_M).abs() < 1e-9);
        assert!(specs[0].share > 0.0 && specs[0].share <= 1.0);
        assert_eq!(fleet.store_m3(), 0.0);
        // A unit with an existing water body keeps its store.
        let mut f2 = Fleet::new(
            &[{
                let mut p = plant(PlantKind::Storage);
                p.capacity_mw = 100.0;
                p.head_m = Some(800.0);
                p.storage_m3 = 1.0e6;
                p
            }],
            &[5.0],
            &[1.0],
            &d,
        );
        assert!(f2.take_own_stores(&d, |_| false).is_empty());
        assert!(f2.store_m3() > 0.0);
    }

    #[test]
    fn a_plant_on_a_reservoir_takes_its_outflow_with_the_volume_of_its_full_load_hours() {
        let d = defaults();
        let mut pl = plant(PlantKind::Storage);
        pl.capacity_mw = 100.0;
        pl.head_m = Some(800.0);
        pl.waterbody = true;
        pl.intake_unit = Some(1);
        pl.unit = 0;
        let mut fleet = Fleet::new(&[pl.clone()], &[200.0, 20.0], &[50.0, 5.0], &d);
        let r = &fleet.plants[0];
        // Mean intake of 1,800 full-load hours, read from the reservoir unit (unit 1).
        let q = flow_for_power_m3s(100.0, 800.0, r.efficiency) * 1800.0 / 8760.0;
        assert!((r.mean_flow_m3s - q).abs() < 1e-9 && (r.inflow_share - q / 20.0).abs() < 1e-12);
        assert_eq!(r.storage_m3, 0.0);
        // The plant follows the reservoir unit's outflow, not its own unit's.
        let op = Operation::default();
        let dry = fleet.step(2000, 10, &[200.0, 0.0], &op).total_mwh();
        let wet = fleet.step(2000, 11, &[0.0, 40.0], &op).total_mwh();
        assert_eq!(dry, 0.0);
        assert!(wet > 0.0);
        // A pump-turbine with no share of the natural inflow stays dry.
        pl.inflow_share = 0.0;
        let mut f2 = Fleet::new(&[pl], &[200.0, 20.0], &[50.0, 5.0], &d);
        assert_eq!(f2.step(2000, 11, &[0.0, 40.0], &op).total_mwh(), 0.0);
    }

    #[test]
    fn a_plant_with_a_published_catchment_takes_the_water_of_that_catchment() {
        // Scheme table: 30 km2 of collector catchment on a reservoir unit of 60 km2 (share 0.5):
        // the plant takes half the unit's outflow, whatever its full-load hours would give.
        let d = defaults();
        let mut pl = plant(PlantKind::Storage);
        pl.capacity_mw = 100.0;
        pl.head_m = Some(800.0);
        pl.waterbody = true;
        pl.intake_unit = Some(1);
        pl.unit = 0;
        pl.inflow_share = 0.5;
        pl.catchment_km2 = Some(30.0);
        pl.full_load_hours = Some(5000.0);
        let mut fleet = Fleet::new(&[pl.clone()], &[200.0, 4.0], &[50.0, 1.0], &d);
        let r = &fleet.plants[0];
        assert!((r.inflow_share - 0.5).abs() < 1e-12 && (r.mean_flow_m3s - 2.0).abs() < 1e-12);
        // The energy follows the unit's water: twice the outflow, twice the energy.
        let op = Operation::default();
        let e1 = fleet.step(2000, 200, &[0.0, 4.0], &op).total_mwh();
        let e2 = fleet.step(2000, 201, &[0.0, 8.0], &op).total_mwh();
        assert!(e1 > 0.0 && (e2 - 2.0 * e1).abs() < 1e-6 * e2, "{e1} {e2}");
        // The table round trip keeps the catchment.
        let back = Plant::parse_table(&format!("{}\n{}\n", Plant::header(), pl.to_csv())).unwrap();
        assert_eq!(back[0].catchment_km2, Some(30.0));
    }

    #[test]
    fn plants_start_in_their_year() {
        let d = defaults();
        let mut pl = plant(PlantKind::RunOfRiver);
        pl.year = Some(1960);
        let mut fleet = Fleet::new(&[pl], &[100.0], &[20.0], &d);
        let op = Operation::default();
        assert_eq!(fleet.step(1959, 100, &[100.0], &op).total_mwh(), 0.0);
        assert!(fleet.step(1960, 100, &[100.0], &op).total_mwh() > 0.0);
    }

    #[test]
    fn energy_store_conserves_energy_with_its_losses() {
        let mut s = EnergyStore {
            capacity_mwh: 1000.0,
            charge_mw: 100.0,
            discharge_mw: 120.0,
            charge_efficiency: 0.87,
            discharge_efficiency: 0.9,
            level_mwh: 0.0,
        };
        let mut rng = Lcg(11);
        let (mut drawn, mut delivered) = (0.0, 0.0);
        for _ in 0..10_000 {
            if rng.next() < 0.5 {
                drawn += s.charge(500.0 * rng.next(), 6.0);
            } else {
                delivered += s.discharge(500.0 * rng.next(), 6.0);
            }
            assert!(s.level_mwh >= -1e-9 && s.level_mwh <= s.capacity_mwh + 1e-9);
        }
        // Energy balance: what went in, less the losses, is delivered or still stored.
        let stored = drawn * 0.87 - delivered / 0.9;
        assert!((stored - s.level_mwh).abs() < 1e-6 * drawn.max(1.0));
        assert!((s.round_trip() - 0.783).abs() < 1e-12);
        // Power limits.
        let mut t = s.clone();
        t.level_mwh = 0.0;
        assert!((t.charge(10_000.0, 1.0) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn the_common_defaults_parse() {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../regions/common/hydropower.toml"
        ));
        let d = PlantDefaults::from_layers(&[text]).unwrap();
        assert!(d.efficiency_storage > 0.8 && d.efficiency_storage < 0.95);
        assert!(d.pumped_pumping_efficiency * d.pumped_generating_efficiency > 0.7);
        assert_eq!(d.rule_curve.len(), 12);
        // A region layer overrides single keys.
        let d2 = PlantDefaults::from_layers(&[text, "[operation]\npeak_hours = 6.0\n"]).unwrap();
        assert_eq!(d2.peak_hours, 6.0);
        assert_eq!(d2.min_load, d.min_load);
    }

    #[test]
    fn small_hydro_interpolates_between_points() {
        let s = SmallHydro::from_layers(&[
            "[small_hydro]\npoints = [[1990, 4000.0], [1950, 2000], [2020, 7000.0]]\n",
        ])
        .unwrap();
        assert_eq!(s.gwh(1900), 2000.0);
        assert_eq!(s.gwh(1970), 3000.0);
        assert_eq!(s.gwh(2005), 5500.0);
        assert_eq!(s.gwh(2100), 7000.0);
        assert_eq!(
            SmallHydro::from_layers(&["[plant]\nmin_load = 0.1\n"])
                .unwrap()
                .gwh(2000),
            0.0
        );
    }

    #[test]
    fn table_round_trip() {
        let mut p = plant(PlantKind::PumpedStorage);
        p.year = Some(1979);
        p.design_flow_m3s = Some(12.5);
        p.storage_m3 = 2.0e8;
        p.pump_mw = 400.0;
        p.reported_gwh = Some(520.0);
        let text = format!("{}\n{}\n", Plant::header(), p.to_csv());
        let back = Plant::parse_table(&text).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].kind, PlantKind::PumpedStorage);
        assert_eq!(back[0].year, Some(1979));
        assert_eq!(back[0].design_flow_m3s, Some(12.5));
        assert_eq!(back[0].pump_mw, 400.0);
        assert_eq!(back[0].reported_gwh, Some(520.0));
        assert!(Plant::parse_table(&text.replace("10.000", "0.000")).is_err());
    }
}
