//! Water ledger of every unit: where the water of a day or a season came from and went, and what
//! the stores of the unit gained or lost.
//!
//! The daily result of the basin ([`crate::basin::BasinDay`]) holds basin totals. A diagram of the
//! water of one unit, of the catchment above a town or of a country, and the question why a river
//! carries less than usual, need the same terms per unit. With [`crate::basin::Basin::record_units`]
//! set, every day also returns one [`UnitWater`] per unit; [`UnitLedger`] adds them up over a season
//! and keeps the stores at its start and end.
//!
//! The ledger only reads what the day computed: switching it on changes no result.
//!
//! Balance of a set of units `S` (all terms m3, [`AreaBalance`]):
//!
//! ```text
//! storage change = rain + snowfall - evapotranspiration - evaporation
//!                + inflow from abroad + river inflow from units outside S - river outflow of S
//!                + groundwater in - groundwater out + tunnels in - tunnels out
//!                - withdrawals + return flows + water added by data
//! ```
//!
//! It closes for every set of units up to rounding, because the flows between two units enter both
//! with the same number. Decided return flows count when they arrive (the day after), so the water
//! that waits for its arrival is in no store of the ledger; [`crate::basin::Basin::storage_mm`]
//! counts it, which shifts the two by one day of return flow.
//!
//! "Water added by data" is the water the record puts into the model or takes out of it: the first
//! filling of a dam of the record and the ice that is put back while the glacier geometry is held at
//! its survey year ([`crate::glacier_layer::GlacierYearEnd::withheld_water_m3`]).

use std::ops::AddAssign;

use crate::{basin::Basin, river::Reach};

/// Water of one unit over a day or a season, m3 (temperature: degrees C times days).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(from = "Vec<f64>", into = "Vec<f64>")]
pub struct UnitWater {
    /// Rain and snowfall on land, glaciers, wetlands and lakes, after the gauge-catch correction.
    pub rain: f64,
    pub snowfall: f64,
    /// Evapotranspiration of land, wetlands and glaciers.
    pub evapotranspiration: f64,
    /// Evaporation from lakes, reservoirs and flooded floodplains.
    pub evaporation: f64,
    /// River water that entered from outside the modelled network ([`crate::boundary`]).
    pub boundary: f64,
    /// Outflow of the unit's reach to the next unit or out of the model.
    pub outflow: f64,
    /// Groundwater that flowed in from and out to the neighbouring units.
    pub groundwater_in: f64,
    pub groundwater_out: f64,
    /// Water of transfer tunnels that arrived in the unit and that was taken from it.
    pub tunnel_in: f64,
    pub tunnel_out: f64,
    /// Withdrawals for water use: from the river or its reservoir, from springs, from wells.
    /// Managed recharge and river leakage stay inside the unit and are not in them.
    pub from_river: f64,
    pub from_springs: f64,
    pub from_wells: f64,
    /// Return flows of water use that arrived in the river and in the groundwater.
    pub returned: f64,
    /// Water the record added to the unit's stores (negative: taken out).
    pub added: f64,
    // --- inside the unit: no terms of the balance ---
    /// Melt of snow on land and glaciers, and of glacier ice.
    pub snow_melt: f64,
    pub ice_melt: f64,
    /// Water that reached the groundwater (aquifer or lower zone, karst included), from percolation,
    /// recharge works, rivers and floodplains.
    pub recharge: f64,
    /// Water the groundwater and the karst springs gave to the river (before spring intakes).
    pub baseflow: f64,
    /// Sum of the daily mean air temperatures, degrees C.
    pub temperature: f64,
    /// Part of `returned` that went into the groundwater.
    pub returned_ground: f64,
}

/// Values of a struct of `f64` fields as a list in a fixed order: sums, scaling and the compact form
/// in files (a list, not a name per value; a shorter list of an older file leaves the rest at 0).
macro_rules! as_list {
    ($t:ident, $n:literal, [$($f:ident),+ $(,)?]) => {
        impl $t {
            /// Number of values of [`Self::to_list`].
            pub const LEN: usize = $n;

            pub fn to_list(&self) -> [f64; $n] {
                [$(self.$f),+]
            }

            pub fn from_list(v: &[f64]) -> Self {
                let mut it = v.iter().copied();
                Self { $($f: it.next().unwrap_or(0.0)),+ }
            }

            /// Every value times `factor`.
            pub fn times(&self, factor: f64) -> Self {
                Self { $($f: self.$f * factor),+ }
            }

            /// `self - other`, value by value.
            pub fn minus(&self, other: &Self) -> Self {
                Self { $($f: self.$f - other.$f),+ }
            }
        }

        impl AddAssign for $t {
            fn add_assign(&mut self, o: Self) {
                $(self.$f += o.$f;)+
            }
        }

        impl From<Vec<f64>> for $t {
            fn from(v: Vec<f64>) -> Self {
                Self::from_list(&v)
            }
        }

        impl From<$t> for Vec<f64> {
            fn from(v: $t) -> Self {
                v.to_list().to_vec()
            }
        }
    };
}

// New values go to the end of the lists: their order is the order in the files.
as_list!(
    UnitWater,
    21,
    [
        rain,
        snowfall,
        evapotranspiration,
        evaporation,
        boundary,
        outflow,
        groundwater_in,
        groundwater_out,
        tunnel_in,
        tunnel_out,
        from_river,
        from_springs,
        from_wells,
        returned,
        added,
        snow_melt,
        ice_melt,
        recharge,
        baseflow,
        temperature,
        returned_ground,
    ]
);
as_list!(UnitStores, 6, [snow, ice, soil, groundwater, rivers, lakes]);

impl UnitWater {
    /// Precipitation, m3.
    pub fn precipitation(&self) -> f64 {
        self.rain + self.snowfall
    }

    /// All water that went back to the air, m3.
    pub fn to_air(&self) -> f64 {
        self.evapotranspiration + self.evaporation
    }

    /// Withdrawals for water use from all sources, m3.
    pub fn withdrawn(&self) -> f64 {
        self.from_river + self.from_springs + self.from_wells
    }
}

/// Water in the stores of one unit, m3.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(from = "Vec<f64>", into = "Vec<f64>")]
pub struct UnitStores {
    /// Snow on land and on glaciers (water equivalent).
    pub snow: f64,
    /// Glacier ice, net of this year's melt (water equivalent).
    pub ice: f64,
    /// Soil and the fast response zone below it.
    pub soil: f64,
    /// Lower zone or aquifer (above its base), karst, and water on its way into them.
    pub groundwater: f64,
    /// Rivers, floodplains, transfer tunnels and storm-water basins.
    pub rivers: f64,
    /// Lakes, reservoirs and wetlands.
    pub lakes: f64,
}

impl UnitStores {
    pub fn total(&self) -> f64 {
        self.snow + self.ice + self.soil + self.groundwater + self.rivers + self.lakes
    }
}

impl Basin {
    /// Water in the stores of every unit, m3. Their sum is [`Basin::storage_mm`] without the
    /// return flows that are decided but have not arrived.
    pub fn unit_stores(&self) -> Vec<UnitStores> {
        let n = self.columns.len();
        let at = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(0.0);
        let fractions = self.land_fractions();
        (0..n)
            .map(|i| {
                let m3_per_mm = self.river.reaches[i].area_km2 * 1000.0;
                let open = self.glaciers.as_ref().map_or(1.0, |g| 1.0 - g.share[i]);
                let dry = self.wetlands.as_ref().map_or(1.0, |w| 1.0 - w.share[i]);
                let land = fractions[i] * open * dry * m3_per_mm;
                let c = &self.columns[i];
                let (ice_and_snow, glacier_snow) = self
                    .glaciers
                    .as_ref()
                    .and_then(|g| g.glaciers[i].as_ref().map(|x| (g, x)))
                    .map_or((0.0, 0.0), |(g, x)| {
                        let snow = g.mean_snow_mm(i) * x.area_km2() * 1000.0;
                        (x.water_storage_km2_mm() * 1000.0, snow)
                    });
                let aquifer = self.aquifer.as_ref().map_or(0.0, |a| {
                    let cell = &a.cells[i];
                    cell.specific_yield * cell.area_m2 * (a.head[i] - cell.bottom_m).max(0.0)
                });
                let karst = self
                    .karst
                    .as_ref()
                    .map_or(0.0, |k| k.states[i].total() * k.fraction[i] * m3_per_mm);
                let waiting = self
                    .managed_recharge
                    .as_ref()
                    .map_or(0.0, |m| at(&m.pending_m3, i))
                    + self
                        .river_leakage
                        .as_ref()
                        .map_or(0.0, |l| at(&l.pending_m3, i));
                let plains: f64 = [self.river.floodplain(i), self.river.polder(i)]
                    .into_iter()
                    .flatten()
                    .map(crate::floodplain::Floodplain::water_m3)
                    .sum();
                let storm = self
                    .storm_basins
                    .get(i)
                    .and_then(Option::as_ref)
                    .map_or(0.0, |b| b.storage_m3);
                UnitStores {
                    snow: c.snow * land + glacier_snow,
                    ice: ice_and_snow - glacier_snow,
                    soil: (c.soil + c.subsoil + c.upper) * land,
                    groundwater: c.lower * land + aquifer + karst + waiting,
                    rivers: self.river.storage[i]
                        + self.river.local_store(i)
                        + plains
                        + at(&self.river.diverted_pending_m3, i)
                        + storm,
                    lakes: self.river.waterbodies[i]
                        .as_ref()
                        .map_or(0.0, crate::lakes::Waterbody::storage_m3)
                        + self
                            .wetlands
                            .as_ref()
                            .map_or(0.0, |w| w.storage_unit_mm(i) * m3_per_mm),
                }
            })
            .collect()
    }
}

/// Ledger of a season (or of several, [`UnitLedger::then`]) for every unit.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct UnitLedger {
    pub days: usize,
    pub flows: Vec<UnitWater>,
    /// Change of the stores from the first to the last day.
    pub change: Vec<UnitStores>,
    /// Stores at the start, until [`UnitLedger::finish`].
    #[serde(skip)]
    start: Vec<UnitStores>,
}

impl UnitLedger {
    /// Opens a ledger with the stores of `basin` now.
    pub fn open(basin: &Basin) -> Self {
        let start = basin.unit_stores();
        Self {
            days: 0,
            flows: vec![UnitWater::default(); start.len()],
            change: vec![UnitStores::default(); start.len()],
            start,
        }
    }

    /// A closed ledger from its parts (a file).
    pub fn from_parts(days: usize, flows: Vec<UnitWater>, change: Vec<UnitStores>) -> Self {
        Self {
            days,
            flows,
            change,
            start: Vec::new(),
        }
    }

    /// Adds one day ([`crate::basin::BasinDay::units`]).
    pub fn add_day(&mut self, day: &[UnitWater]) {
        self.days += 1;
        for (a, b) in self.flows.iter_mut().zip(day) {
            *a += *b;
        }
    }

    /// Water the record put into the stores of a unit between two days, m3.
    pub fn add_water(&mut self, unit: usize, m3: f64) {
        self.flows[unit].added += m3;
    }

    /// Closes the ledger with the stores of `basin` now.
    pub fn finish(&mut self, basin: &Basin) {
        for ((c, now), then) in self
            .change
            .iter_mut()
            .zip(basin.unit_stores())
            .zip(&self.start)
        {
            *c = now.minus(then);
        }
        self.start = Vec::new();
    }

    pub fn units(&self) -> usize {
        self.flows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.flows.is_empty()
    }

    /// Adds another season. The stores may have changed between the two (the player's works); each
    /// season closes by itself, so their sum does.
    pub fn then(&mut self, next: &Self) {
        if self.is_empty() {
            *self = next.clone();
            return;
        }
        self.days += next.days;
        for (a, b) in self.flows.iter_mut().zip(&next.flows) {
            *a += *b;
        }
        for (a, b) in self.change.iter_mut().zip(&next.change) {
            *a += *b;
        }
    }

    /// The ledger of `days` days at the mean daily rates of this one.
    pub fn at_length(&self, days: usize) -> Self {
        let factor = days as f64 / self.days.max(1) as f64;
        Self {
            days,
            flows: self.flows.iter().map(|f| f.times(factor)).collect(),
            change: self.change.iter().map(|c| c.times(factor)).collect(),
            start: Vec::new(),
        }
    }

    /// The balance of the units with `inside[unit]`.
    pub fn area(&self, reaches: &[Reach], inside: &[bool]) -> AreaBalance {
        let mut b = AreaBalance {
            days: self.days,
            ..AreaBalance::default()
        };
        for (u, flows) in self.flows.iter().enumerate() {
            let below = reaches[u].downstream;
            if !inside[u] {
                if below.is_some_and(|d| inside[d]) {
                    b.river_in += flows.outflow;
                }
                continue;
            }
            b.units += 1;
            b.area_km2 += reaches[u].area_km2;
            b.temperature_c += flows.temperature * reaches[u].area_km2;
            b.flows += *flows;
            b.change += self.change[u];
            if below.is_none_or(|d| !inside[d]) {
                b.river_out += flows.outflow;
            }
        }
        if b.area_km2 > 0.0 && b.days > 0 {
            b.temperature_c /= b.area_km2 * b.days as f64;
        }
        // Groundwater between two units of the set cancels: only the net crosses its border.
        let net = b.flows.groundwater_in - b.flows.groundwater_out;
        (b.groundwater_in, b.groundwater_out) = (net.max(0.0), (-net).max(0.0));
        let net = b.flows.tunnel_in - b.flows.tunnel_out;
        (b.tunnel_in, b.tunnel_out) = (net.max(0.0), (-net).max(0.0));
        b
    }
}

/// Water balance of a set of units, m3.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AreaBalance {
    pub days: usize,
    pub units: usize,
    pub area_km2: f64,
    /// Area-weighted mean air temperature, degrees C.
    pub temperature_c: f64,
    /// Sums over the units. The flows between units are counted in both; the fields below hold what
    /// crosses the border of the set.
    pub flows: UnitWater,
    pub change: UnitStores,
    /// River water that entered from modelled units outside the set, and that left the set.
    pub river_in: f64,
    pub river_out: f64,
    /// Net groundwater and net tunnel water across the border (one of each pair is zero).
    pub groundwater_in: f64,
    pub groundwater_out: f64,
    pub tunnel_in: f64,
    pub tunnel_out: f64,
}

impl AreaBalance {
    /// All water that entered the set, m3.
    pub fn inputs(&self) -> f64 {
        self.flows.precipitation()
            + self.flows.boundary
            + self.river_in
            + self.groundwater_in
            + self.tunnel_in
            + self.flows.returned
            + self.flows.added
    }

    /// All water that left the set, m3.
    pub fn outputs(&self) -> f64 {
        self.flows.to_air()
            + self.river_out
            + self.groundwater_out
            + self.tunnel_out
            + self.flows.withdrawn()
    }

    /// What the balance does not explain, m3: inputs - outputs - storage change. Zero up to
    /// rounding.
    pub fn residual(&self) -> f64 {
        self.inputs() - self.outputs() - self.change.total()
    }

    /// `m3` as a depth over the set, mm.
    pub fn mm(&self, m3: f64) -> f64 {
        if self.area_km2 > 0.0 {
            m3 / (self.area_km2 * 1000.0)
        } else {
            0.0
        }
    }

    /// `m3` as a mean flow over the period, m3/s.
    pub fn m3s(&self, m3: f64) -> f64 {
        m3 / (self.days.max(1) as f64 * 86_400.0)
    }
}

/// Units that drain through `unit`, itself included.
pub fn upstream_of(reaches: &[Reach], unit: usize) -> Vec<bool> {
    (0..reaches.len())
        .map(|start| {
            let mut at = Some(start);
            while let Some(u) = at {
                if u == unit {
                    return true;
                }
                at = reaches[u].downstream;
            }
            false
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::basin::{
        AquiferParams, BasinParams, Karst, UnitGeometry, WaterSystem, build_aquifer,
    };
    use crate::boundary::{BoundaryInflow, BoundaryInflows, BoundaryKind};
    use crate::diversion::Diversion;
    use crate::floodplain::FloodplainParams;
    use crate::groundwater::Link;
    use crate::karst::KarstParams;
    use crate::lakes::{
        Bathymetry, ReleasePolicy, Reservoir, ReservoirParams, RuleCurve, Waterbody,
    };
    use crate::land::{Forcing, Params, State};
    use crate::river_leakage::LeakageParams;
    use crate::water_use::allocate::{
        self, EnvFlow, Law, Model, Node, NodeDemand, Sector, Source, SourceKind,
    };
    use crate::wetland::{WetlandLayer, WetlandParams};

    const DAYS: usize = 1500;

    fn reaches() -> Vec<Reach> {
        [(Some(2), 12.0), (Some(2), 8.0), (Some(3), 5.0), (None, 9.0)]
            .into_iter()
            .map(|(downstream, area_km2)| Reach {
                downstream,
                area_km2,
                length_km: 3.0,
            })
            .collect()
    }

    /// Four units with every part that moves water: aquifer, karst, river leakage, wetlands, a
    /// reservoir, a floodplain, a tunnel, an inflow from abroad, and towns that take water from a
    /// river, a reservoir, a spring and wells.
    fn full_basin() -> Basin {
        let geometry: Vec<UnitGeometry> = [(900., 700.), (850., 650.), (700., 600.), (600., 500.)]
            .into_iter()
            .map(|(m, o)| UnitGeometry {
                mean_elevation_m: m,
                outlet_elevation_m: o,
            })
            .collect();
        let links = [(0, 2), (1, 2), (2, 3), (0, 1)]
            .into_iter()
            .map(|(a, b)| Link {
                a,
                b,
                width_m: 3000.0,
                distance_m: 4000.0,
            })
            .collect();
        let aquifer = build_aquifer(
            &reaches(),
            &geometry,
            links,
            &AquiferParams {
                conductivity_ms: 1e-4,
                specific_yield: 0.05,
                thickness_m: 50.0,
                drain_time_days: 60.0,
            },
        );
        let source = |kind, capacity_m3d| Source {
            kind,
            available_m3d: 0.0,
            capacity_m3d,
            reserved_m3d: 0.0,
            mean_flow_m3d: 0.0,
        };
        let sources = vec![
            source(SourceKind::River { reach: 2 }, 20_000.0),
            source(SourceKind::Reservoir(1), 5_000.0),
            // More than the cell holds in the long run: its pumping is cut, not its neighbours'.
            source(SourceKind::Aquifer { cell: 0 }, 60_000.0),
            source(SourceKind::Spring(1), 4_000.0),
        ];
        let demand = |sector, m3d, consumptive| NodeDemand {
            sector,
            demand_m3d: m3d,
            consumptive_fraction: consumptive,
            public: true,
            permit_m3d: None,
            seniority: 0,
        };
        let link = |source| allocate::Link {
            source,
            max_m3d: 90_000.0,
        };
        let mut node = Node::new(
            vec![
                demand(Sector::Household, 16_000.0, 0.2),
                demand(Sector::Agriculture, 70_000.0, 0.7),
            ],
            vec![link(3), link(1), link(0), link(2)],
        );
        node.return_reach = Some(2);
        node.return_cell = Some(3);
        let law = Law {
            model: Model::Proportional,
            enforce_permits: false,
            env_flow: EnvFlow::FractionOfMean(0.1),
        };
        let mut basin = Basin::new(
            reaches(),
            BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            },
            State {
                soil: 60.0,
                ..State::default()
            },
        )
        .with_aquifer(aquifer)
        .with_karst(Karst::new(KarstParams::default(), vec![0.0, 0.5, 0.0, 0.2]))
        .with_river_leakage(LeakageParams::default())
        .with_wetlands(WetlandLayer::new(
            WetlandParams::default(),
            vec![0.05, 0.0, 0.2, 0.0],
        ))
        .with_boundary(BoundaryInflows::new(vec![BoundaryInflow::from_series(
            "gauge",
            BoundaryKind::Observed,
            2,
            &(0..DAYS).map(|d| 0.5 + (d % 7) as f64).collect::<Vec<_>>(),
            &(0..DAYS).map(|d| d as u32 % 365 + 1).collect::<Vec<_>>(),
        )]))
        .with_water(WaterSystem::new(sources, vec![node], law));
        let params = ReservoirParams {
            capacity_m3: 3.0e6,
            dead_storage_m3: 2.0e5,
            bathymetry: Bathymetry::from_volume_area(3.0e6, 5.0e5, 1.5),
            min_release_m3s: 0.02,
            max_release_m3s: 3.0,
            sedimentation_per_year: 0.0,
            policy: ReleasePolicy::RuleCurve {
                curve: RuleCurve::constant(0.6),
                flood_release_days: 15.0,
                hedging_exponent: 1.0,
            },
        };
        basin.set_waterbody(1, Waterbody::Reservoir(Reservoir::new(params, 1.0e6)));
        basin.river.set_floodplain(
            3,
            Some(FloodplainParams {
                area_m2: 4.0e5,
                max_depth_m: 1.2,
                threshold_m3s: 6.0,
                inflow_share: 0.6,
                release_days: 4.0,
                seepage_mm_day: 8.0,
            }),
        );
        basin.river.add_diversion(Diversion {
            id: "t".into(),
            name: "tunnel".into(),
            year: 0,
            from: 0,
            to: 1,
            capacity_m3s: 0.3,
            share: 0.5,
        });
        basin
    }

    fn forcing(day: usize) -> Vec<Forcing> {
        let t = 5.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
        (0..4)
            .map(|u| Forcing {
                precipitation: ((day + u) % 4) as f64 * 3.0
                    + if day.is_multiple_of(45) { 45.0 } else { 0.0 },
                temperature: t - u as f64,
                pet: 1.8,
            })
            .collect()
    }

    fn masks() -> Vec<(&'static str, Vec<bool>)> {
        let mut out = vec![
            ("country", vec![true; 4]),
            ("catchment above unit 2", upstream_of(&reaches(), 2)),
            ("two units side by side", vec![true, true, false, false]),
        ];
        for u in 0..4 {
            out.push(("unit", (0..4).map(|i| i == u).collect()));
        }
        out
    }

    /// The balance closes for every unit, for a catchment and for the whole, over a season and over
    /// a year made of seasons.
    #[test]
    fn the_ledger_closes_for_units_catchments_and_the_country() {
        let mut basin = full_basin();
        basin.record_units = true;
        let mut year = UnitLedger::default();
        let mut seasons = Vec::new();
        for season in 0..16 {
            let mut ledger = UnitLedger::open(&basin);
            for day in season * 91..(season + 1) * 91 {
                ledger.add_day(&basin.step(&forcing(day)).units);
            }
            ledger.finish(&basin);
            if season >= 12 {
                year.then(&ledger);
            }
            seasons.push(ledger);
        }
        assert_eq!(year.days, 364);
        seasons.push(year.clone());
        for (k, ledger) in seasons.iter().enumerate() {
            for (name, inside) in masks() {
                let b = ledger.area(&reaches(), &inside);
                let error = b.mm(b.residual());
                assert!(error.abs() < 1e-6, "season {k}, {name}: {error} mm, {b:?}");
            }
        }
        // Every part took part, so the test covers every term.
        let all = year.area(&reaches(), &[true; 4]).flows;
        for (name, v) in [
            ("snowfall", all.snowfall),
            ("evaporation", all.evaporation),
            ("boundary", all.boundary),
            ("groundwater", all.groundwater_in),
            ("tunnel", all.tunnel_in),
            ("river intakes", all.from_river),
            ("springs", all.from_springs),
            ("wells", all.from_wells),
            ("returns", all.returned),
            ("recharge", all.recharge),
            ("baseflow", all.baseflow),
            ("snow melt", all.snow_melt),
        ] {
            assert!(v > 0.0, "{name} is {v}");
        }
        assert!((all.groundwater_in - all.groundwater_out).abs() < 1.0);
    }

    /// The ledger's sums are the basin's own totals, and recording changes no result.
    #[test]
    fn the_ledger_repeats_the_totals_of_the_basin_and_changes_nothing() {
        let (mut on, mut off) = (full_basin(), full_basin());
        on.record_units = true;
        for day in 0..400 {
            let (a, mut b) = (on.step(&forcing(day)), off.step(&forcing(day)));
            assert!(b.units.is_empty());
            let sum = a.units.iter().fold(UnitWater::default(), |mut s, u| {
                s += *u;
                s
            });
            let m3 = on.total_area_km2() * 1000.0;
            let close = |x: f64, y: f64| (x - y).abs() < 1e-6 * y.abs().max(1.0);
            assert!(close(
                sum.precipitation(),
                a.precipitation * m3 + a.waterbody_precipitation_m3
            ));
            assert!(close(
                sum.to_air(),
                a.evapotranspiration * m3 + a.waterbody_evaporation_m3
            ));
            assert!(close(sum.withdrawn(), a.withdrawn_m3), "day {day}");
            assert!(close(sum.returned, a.returned_m3));
            assert!(close(sum.boundary, a.boundary_inflow_m3));
            b.units.clone_from(&a.units);
            assert_eq!(a, b, "day {day}");
        }
        let stores: f64 = on.unit_stores().iter().map(UnitStores::total).sum();
        let waiting = on.water.as_ref().unwrap().pending_m3();
        let whole = on.storage_mm() * on.total_area_km2() * 1000.0;
        assert!((stores + waiting - whole).abs() < 1e-6 * whole);
        assert_eq!(on.storage_mm(), off.storage_mm());
    }
}
