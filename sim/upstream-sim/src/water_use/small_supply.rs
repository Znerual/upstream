//! Small supplies: house wells and the springs of hamlets, with a store of their own.
//!
//! A unit of the map has one aquifer cell of ten or more square kilometres, which hardly falls in a dry
//! summer. A house well or a hamlet's spring taps the first metres below the ground, and its yield follows
//! the recharge of the last weeks to months. Each unit gets one shallow linear store, fed by the unit's
//! recharge: `dS/dt = R - k S`, yield index `k S` in mm a day, with `k = ln 2 / half-life` of the base flow
//! of the rock. The store holds no water of the balance; it is an index of how well the springs run. The
//! water itself is drawn from the unit's aquifer cell.
//!
//! The supplies differ in size. A supply is built so that it gives its people enough in a usual year, that
//! is at the usual lowest yield of a year (`reference`), and has a reserve `x` on top, exponentially
//! distributed over the supplies with the mean `reserve`. At the relative yield `y = k S / reference` the
//! supplies with `y (1 + x) < 1` run short: with `a = 1/y - 1` that is the share `1 - exp(-a / reserve)`,
//! and all supplies together deliver `1 - E[max(0, 1 - y (1 + x))]` of their demand.

use super::allocate::{Node, Sector, Source};

/// Share of the supplies that run short, and share of the demand of all that is served, at the relative
/// yield `y` with the mean reserve `reserve`.
pub fn shortage(y: f64, reserve: f64) -> (f64, f64) {
    if !y.is_finite() || y >= 1.0 {
        return (0.0, 1.0);
    }
    if y <= 0.0 {
        return (1.0, 0.0);
    }
    if reserve <= 0.0 {
        return (1.0, y);
    }
    let short = -(-(1.0 / y - 1.0) / reserve).exp_m1();
    (short, (y + y * reserve * short).clamp(0.0, 1.0))
}

/// The small supplies of one unit.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SmallUnit {
    /// Source of the small supplies and of the town's wells on the same aquifer cell (indices into the sources).
    pub source: usize,
    pub town: usize,
    pub half_life_days: f64,
    /// Yield index of the usual lowest day of a year, mm a day (0: not known, nobody runs short).
    pub reference_mm: f64,
    /// Water in the shallow store, mm.
    pub store_mm: f64,
    /// Lowest yield index and largest share of the supplies that ran short since [`SmallSupplies::open`].
    pub low_mm: f64,
    pub short: f64,
}

/// The small supplies of a basin.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SmallSupplies {
    /// Per unit; `None` without small supplies.
    pub units: Vec<Option<SmallUnit>>,
    /// Mean reserve of the supplies above the usual lowest yield.
    pub reserve: f64,
}

impl SmallSupplies {
    /// Starts a new period for `low_mm` and `short`.
    pub fn open(&mut self) {
        for u in self.units.iter_mut().flatten() {
            (u.low_mm, u.short) = (f64::INFINITY, 0.0);
        }
    }

    /// Advances the stores by a day with the recharge of the units and opens the sources: each gives what its
    /// supplies can serve of the demand of the people with their own supply, at most the water of the cell,
    /// and takes it from the town's and the farms' wells of the same cell. Call after the availability of
    /// the day is set and before the wells of a cell share it.
    pub fn day(
        &mut self,
        recharge_mm: &[f64],
        sources: &mut [Source],
        nodes: &[Node],
        farms: &[Option<(usize, usize)>],
    ) {
        for (i, slot) in self.units.iter_mut().enumerate() {
            let Some(u) = slot.as_mut() else { continue };
            let gone = -(-std::f64::consts::LN_2 / u.half_life_days.max(1.0)).exp_m1();
            u.store_mm += recharge_mm.get(i).copied().unwrap_or(0.0).max(0.0);
            let flow = u.store_mm * gone;
            u.store_mm -= flow;
            u.low_mm = u.low_mm.min(flow);
            let y = if u.reference_mm > 0.0 {
                flow / u.reference_mm
            } else {
                1.0
            };
            let (short, served) = shortage(y, self.reserve);
            u.short = u.short.max(short);
            let demand: f64 = nodes.get(i).map_or(0.0, |n| {
                (n.demands.iter())
                    .filter(|d| d.sector == Sector::Household && !d.public)
                    .map(|d| d.demand_m3d)
                    .sum()
            });
            let cell = sources[u.source].available_m3d.max(0.0);
            let take = (demand * served).clamp(0.0, cell);
            sources[u.source].available_m3d = take;
            let farm = farms.get(i).copied().flatten().map(|p| p.1);
            for s in [Some(u.town), farm].into_iter().flatten() {
                sources[s].available_m3d = (sources[s].available_m3d - take).max(0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::water_use::allocate::{
        EnvFlow, Law, Link, Model, NodeDemand, OWN_SUPPLY, SourceKind, allocate,
    };

    #[test]
    fn shortage_agrees_with_a_count_of_supplies() {
        for (y, reserve) in [(0.9, 0.5), (0.5, 0.5), (0.2, 1.5), (0.05, 0.2)] {
            let n = 200_000;
            let (mut short, mut served) = (0.0, 0.0);
            for k in 0..n {
                let x = -reserve * (1.0 - (f64::from(k) + 0.5) / f64::from(n)).ln();
                let s = (y * (1.0 + x)).min(1.0);
                short += f64::from(u8::from(s < 1.0));
                served += s;
            }
            let (a, b) = shortage(y, reserve);
            assert!((a - short / f64::from(n)).abs() < 1e-3, "{y} {reserve}");
            assert!((b - served / f64::from(n)).abs() < 1e-3, "{y} {reserve}");
        }
        assert_eq!(shortage(1.2, 0.5), (0.0, 1.0));
        assert_eq!(shortage(0.0, 0.5), (1.0, 0.0));
        assert_eq!(shortage(f64::NAN, 0.5), (0.0, 1.0));
    }

    /// Town 100 m3/day, own supplies 10, over a cell that gives `cell` m3 a day.
    fn run(cell: f64, days_dry: u32) -> (Vec<f64>, SmallSupplies) {
        let well = |capacity| Source {
            kind: SourceKind::Aquifer { cell: 0 },
            available_m3d: cell,
            capacity_m3d: capacity,
            reserved_m3d: 0.0,
            mean_flow_m3d: 0.0,
        };
        let mut sources = vec![well(1e9), well(1e9)];
        let demand = |m3d, public| NodeDemand {
            sector: Sector::Household,
            demand_m3d: m3d,
            consumptive_fraction: 0.1,
            public,
            permit_m3d: None,
            seniority: 0,
        };
        let link = |source| Link {
            source,
            max_m3d: 1e9,
        };
        let mut node = Node::new(
            vec![demand(100.0, true), demand(10.0, false)],
            vec![link(0), link(1)],
        );
        node.link_sectors = vec![!OWN_SUPPLY, OWN_SUPPLY];
        let nodes = [node];
        let mut small = SmallSupplies {
            units: vec![Some(SmallUnit {
                source: 1,
                town: 0,
                half_life_days: 20.0,
                reference_mm: 0.5,
                store_mm: 30.0,
                low_mm: f64::INFINITY,
                short: 0.0,
            })],
            reserve: 0.5,
        };
        for _ in 0..=days_dry {
            sources.iter_mut().for_each(|s| s.available_m3d = cell);
            small.day(&[0.0], &mut sources, &nodes, &[]);
        }
        let law = Law {
            model: Model::Proportional,
            enforce_permits: false,
            env_flow: EnvFlow::Off,
        };
        let a = allocate(&sources, &nodes, &law);
        assert!(a.source_withdrawal_m3d.iter().sum::<f64>() <= cell + 1e-9);
        assert!(a.balance_residual_m3d().abs() < 1e-9);
        (a.claims.iter().map(|c| c.delivered_m3d).collect(), small)
    }

    #[test]
    fn a_drought_hits_the_small_supplies_and_not_the_town() {
        let (wet, s) = run(1e6, 0);
        assert_eq!(wet, [100.0, 10.0]);
        assert_eq!(s.units[0].unwrap().short, 0.0);
        let (dry, s) = run(1e6, 60);
        assert_eq!(dry[0], 100.0);
        assert!(dry[1] < 8.0 && dry[1] > 0.0, "{dry:?}");
        let u = s.units[0].unwrap();
        assert!(u.short > 0.3 && u.short <= 1.0 && u.store_mm > 0.0);
        // A cell with little water: the parts never sum to more than the cell gives (checked in `run`).
        run(50.0, 0);
        run(0.0, 0);
    }
}
