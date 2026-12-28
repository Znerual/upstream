//! Industry and power stations that take their own water, beside the public supply.
//!
//! Their volumes are of another order than those of the towns (in Austria about 1.5 to 3 billion m3 a year for
//! 0.75 billion of the public supply), they pay no water tariff, and most of the water returns to the river at the same
//! place within the day. They are therefore a system of their own: the towns and farms take their water first
//! ([`super::allocate`]), then the works share what the rivers and the wells still give, under the same law
//! (permits, environmental flow, ranks). See `docs/modules/water-use.md`, "Works".
//!
//! Every place has a wells source and a river source. The wells give the share they have in the record; the river
//! gives the rest, and stands in for wells that cannot give their part.

use super::allocate::{
    Allocation, Law, Link, Model, Node, NodeDemand, Sector, Source, SourceKind, allocate,
};

/// Demand of the works of one unit and sector in a season.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorksDemand {
    pub unit: usize,
    /// [`Sector::Industry`] or [`Sector::Energy`].
    pub sector: Sector,
    pub m3d: f64,
    /// Part that the wells give, m3/day.
    pub wells_m3d: f64,
    /// Part that evaporates or stays in the product.
    pub consumptive: f64,
    pub permit_m3d: Option<f64>,
    pub seniority: u32,
    /// Whether the law of the player applies.
    pub governed: bool,
    pub mean_flow_m3d: f64,
}

/// Water of the works of one unit and sector over the days since [`WorksSystem::open_season`], m3.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorksUse {
    pub unit: usize,
    pub sector: Sector,
    pub requested_m3: f64,
    pub delivered_m3: f64,
    pub river_m3: f64,
    pub wells_m3: f64,
}

/// The works of a basin; node `k` belongs to `season[k]`, with the sources `2 k` (wells) and `2 k + 1` (river).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WorksSystem {
    sources: Vec<Source>,
    nodes: Vec<Node>,
    season: Vec<WorksUse>,
    /// The account of the season before.
    #[serde(default)]
    last: Vec<WorksUse>,
    /// Largest share of yesterday's outflow of a reach that the works take in a day. The water comes back a day
    /// later, so that a works at a small river would otherwise dry it every other day.
    pub max_river_share: f64,
}

/// What the works did on a day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorksDay {
    /// Taken from the river of every unit and from its aquifer, m3.
    pub river_m3: Vec<f64>,
    pub wells_m3: Vec<f64>,
    /// Water that returns to the river of every unit tomorrow, m3.
    pub returns_m3: Vec<f64>,
}

impl WorksSystem {
    pub fn new(max_river_share: f64) -> Self {
        Self {
            sources: Vec::new(),
            nodes: Vec::new(),
            season: Vec::new(),
            last: Vec::new(),
            max_river_share: max_river_share.clamp(0.0, 1.0),
        }
    }

    /// Sets the demands of the coming season and starts its account.
    pub fn open_season(&mut self, demands: &[WorksDemand]) {
        self.sources.clear();
        self.nodes.clear();
        // Demands set again before a day has passed do not end the season before.
        let season = std::mem::take(&mut self.season);
        if season.iter().any(|u| u.requested_m3 > 0.0) {
            self.last = season;
        }
        for d in demands.iter().filter(|d| d.m3d > 0.0) {
            let k = self.sources.len();
            let source = |kind, capacity_m3d| Source {
                kind,
                available_m3d: 0.0,
                capacity_m3d,
                reserved_m3d: 0.0,
                mean_flow_m3d: d.mean_flow_m3d,
            };
            let wells = d.wells_m3d.clamp(0.0, d.m3d);
            self.sources
                .push(source(SourceKind::Aquifer { cell: d.unit }, wells));
            self.sources
                .push(source(SourceKind::River { reach: d.unit }, d.m3d));
            let mut node = Node::new(
                vec![NodeDemand {
                    sector: d.sector,
                    demand_m3d: d.m3d,
                    consumptive_fraction: d.consumptive.clamp(0.0, 1.0),
                    public: false,
                    permit_m3d: d.permit_m3d,
                    seniority: d.seniority,
                }],
                [k, k + 1]
                    .map(|source| Link {
                        source,
                        max_m3d: d.m3d,
                    })
                    .to_vec(),
            );
            node.return_reach = Some(d.unit);
            node.governed = d.governed;
            self.nodes.push(node);
            self.season.push(WorksUse {
                unit: d.unit,
                sector: d.sector,
                requested_m3: 0.0,
                delivered_m3: 0.0,
                river_m3: 0.0,
                wells_m3: 0.0,
            });
        }
    }

    /// The account since [`WorksSystem::open_season`].
    pub fn season(&self) -> &[WorksUse] {
        &self.season
    }

    /// Every place with its demand of the season that runs, m3/day.
    pub fn demands(&self) -> impl Iterator<Item = (usize, Sector, f64)> + '_ {
        let m3d = self.nodes.iter().map(|n| n.demands[0].demand_m3d);
        self.season
            .iter()
            .zip(m3d)
            .map(|(u, q)| (u.unit, u.sector, q))
    }

    /// The last account with days in it: of the season that runs, else of the season before.
    pub fn latest(&self) -> &[WorksUse] {
        if self.season.iter().any(|u| u.requested_m3 > 0.0) {
            &self.season
        } else {
            &self.last
        }
    }

    /// One day: `river_m3` is what the river of every unit still gives after the towns and farms, `wells_m3` the
    /// same for its aquifer cell.
    pub fn day(&mut self, river_m3: &[f64], wells_m3: &[f64], law: &Law) -> WorksDay {
        let units = river_m3.len();
        let mut out = WorksDay {
            river_m3: vec![0.0; units],
            wells_m3: vec![0.0; units],
            returns_m3: vec![0.0; units],
        };
        if self.nodes.is_empty() {
            return out;
        }
        // Two sectors at one place share its river and its cell in proportion to what they ask for.
        let mut asked = vec![0.0; units];
        for (node, u) in self.nodes.iter().zip(&self.season) {
            asked[u.unit] += node.demands[0].demand_m3d;
        }
        for (k, u) in self.season.iter().enumerate() {
            let part = self.nodes[k].demands[0].demand_m3d / asked[u.unit];
            self.sources[2 * k].available_m3d = part * wells_m3[u.unit].max(0.0);
            self.sources[2 * k + 1].available_m3d =
                part * self.max_river_share * river_m3[u.unit].max(0.0);
        }
        // Every place has its own sources, so ranks along the river would change nothing here.
        let law = Law {
            model: match &law.model {
                Model::Seniority => Model::Proportional,
                other => other.clone(),
            },
            ..law.clone()
        };
        // The flow that the law keeps is one for the reach: every place sees its part of the river and of that flow.
        let mut sources = self.sources.clone();
        for (k, u) in self.season.iter().enumerate() {
            let part = self.nodes[k].demands[0].demand_m3d / asked[u.unit];
            sources[2 * k + 1].mean_flow_m3d *= part * self.max_river_share;
        }
        let a: Allocation = allocate(&sources, &self.nodes, &law);
        for (k, (c, u)) in a.claims.iter().zip(&mut self.season).enumerate() {
            let (wells, river) = (
                a.source_withdrawal_m3d[2 * k],
                a.source_withdrawal_m3d[2 * k + 1],
            );
            u.requested_m3 += c.requested_m3d;
            u.delivered_m3 += c.delivered_m3d;
            u.wells_m3 += wells;
            u.river_m3 += river;
            out.wells_m3[u.unit] += wells;
            out.river_m3[u.unit] += river;
        }
        out.returns_m3 = a.return_to_reaches_m3d(units);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::water_use::allocate::EnvFlow;

    fn law(env_flow: EnvFlow, enforce_permits: bool) -> Law {
        Law {
            model: Model::Proportional,
            enforce_permits,
            env_flow,
        }
    }

    fn demand(sector: Sector, m3d: f64, wells: f64) -> WorksDemand {
        WorksDemand {
            unit: 1,
            sector,
            m3d,
            wells_m3d: wells,
            consumptive: 0.05,
            permit_m3d: Some(m3d),
            seniority: 3,
            governed: true,
            mean_flow_m3d: 1000.0,
        }
    }

    #[test]
    fn wells_give_their_part_and_the_river_the_rest() {
        let mut w = WorksSystem::new(0.5);
        w.open_season(&[demand(Sector::Industry, 100.0, 30.0)]);
        let d = w.day(&[0.0, 1000.0], &[0.0, 500.0], &law(EnvFlow::Off, false));
        assert_eq!((d.wells_m3[1], d.river_m3[1]), (30.0, 70.0));
        assert!((d.returns_m3[1] - 95.0).abs() < 1e-9);
        // Dry wells: the river stands in.
        let d = w.day(&[0.0, 1000.0], &[0.0, 10.0], &law(EnvFlow::Off, false));
        assert_eq!((d.wells_m3[1], d.river_m3[1]), (10.0, 90.0));
        let u = w.season()[0];
        assert_eq!((u.requested_m3, u.delivered_m3), (200.0, 200.0));
        assert_eq!((u.wells_m3, u.river_m3), (40.0, 160.0));
    }

    #[test]
    fn works_leave_a_share_of_the_river_and_the_flow_of_the_law() {
        let mut w = WorksSystem::new(0.5);
        w.open_season(&[
            demand(Sector::Industry, 300.0, 0.0),
            demand(Sector::Energy, 100.0, 0.0),
        ]);
        let d = w.day(&[0.0, 200.0], &[0.0, 0.0], &law(EnvFlow::Off, false));
        assert!((d.river_m3[1] - 100.0).abs() < 1e-9);
        assert!((w.season()[1].delivered_m3 - 25.0).abs() < 1e-9);
        // 15 % of the mean flow of 1000 stays: half of what lies above it can be taken.
        let env = law(EnvFlow::FractionOfMean(0.15), false);
        let d = w.day(&[0.0, 200.0], &[0.0, 0.0], &env);
        assert!((d.river_m3[1] - 25.0).abs() < 1e-9, "{:?}", d.river_m3);
    }

    #[test]
    fn a_cut_permit_cuts_the_water_and_no_demand_costs_nothing() {
        let mut w = WorksSystem::new(0.5);
        w.open_season(&[
            WorksDemand {
                permit_m3d: Some(60.0),
                ..demand(Sector::Industry, 100.0, 0.0)
            },
            demand(Sector::Energy, 0.0, 0.0),
        ]);
        assert_eq!(w.season().len(), 1);
        let d = w.day(&[0.0, 1e4], &[0.0, 0.0], &law(EnvFlow::Off, true));
        assert!((d.river_m3[1] - 60.0).abs() < 1e-9);
        assert_eq!(w.demands().next(), Some((1, Sector::Industry, 100.0)));
        w.open_season(&[]);
        assert_eq!(
            w.day(&[1.0, 1.0], &[0.0, 0.0], &law(EnvFlow::Off, true))
                .river_m3,
            [0.0, 0.0]
        );
        assert_eq!(w.latest()[0].delivered_m3, 60.0);
    }
}
