//! Two well fields in one aquifer cell: the wells of the town and the wells of the farms.
//!
//! A cell gives a volume a day (drawable storage times the daily share that wells can lift). Each
//! well field is a [`Source`] of its own with its own pumps, so neither can use the capacity of the
//! other; what they share is the water of the cell, and through it the falling level. Where the cell
//! has enough for both, neither notices the other. Where it has not, the water is split by what
//! their users ask for today: in proportion under a proportional law, and to the better-ranked
//! field first under a law that ranks its users. Nothing is created: the parts of a cell never sum
//! to more than the cell gives.

use super::allocate::{Model, Node, Sector, Source, SourceKind};

/// Rank of a demand under `model`; smaller is served first.
fn rank(model: &Model, sector: Sector, seniority: u32) -> u32 {
    match model {
        Model::Proportional => 0,
        Model::Seniority => seniority,
        Model::SectorPriority(order) => order
            .iter()
            .position(|s| *s == sector)
            .unwrap_or(order.len() + sector as usize)
            as u32,
    }
}

/// Splits `available_m3d` of every cell in `pairs` (indices of two aquifer sources of one cell, both
/// holding the full volume of the cell) between the two. `pairs[u]` belongs to node `u`.
pub fn share_cells(
    pairs: &[Option<(usize, usize)>],
    sources: &mut [Source],
    nodes: &[Node],
    model: &Model,
) {
    for (node, pair) in nodes.iter().zip(pairs) {
        let Some((a, b)) = *pair else { continue };
        debug_assert!(matches!(sources[a].kind, SourceKind::Aquifer { .. }));
        let reserve = sources[a]
            .reserved_m3d
            .max(sources[b].reserved_m3d)
            .max(0.0);
        let cell = (sources[a].available_m3d - reserve).max(0.0);
        if sources[a].capacity_m3d + sources[b].capacity_m3d <= cell {
            continue;
        }
        // What the users of each field ask for today, and the best rank among them.
        let wish = |s: usize| {
            let link = node.links.iter().position(|l| l.source == s);
            let (mut sum, mut best) = (0.0, u32::MAX);
            for d in &node.demands {
                if d.demand_m3d > 0.0 && link.is_some_and(|k| node.may_use(k, d.sector, d.public)) {
                    let gross = if d.public {
                        1.0 / ((1.0 - node.treatment_loss_fraction.clamp(0.0, 0.99))
                            * (1.0 - node.network_loss_fraction.clamp(0.0, 0.99)))
                    } else {
                        1.0
                    };
                    sum += d.demand_m3d * gross;
                    // The law ranks the claims of the governed nodes only.
                    let r = if node.governed {
                        rank(model, d.sector, d.seniority)
                    } else {
                        0
                    };
                    best = best.min(r);
                }
            }
            (sum.min(sources[s].capacity_m3d.max(0.0)), best)
        };
        let ((wa, ra), (wb, rb)) = (wish(a), wish(b));
        let part_a = if wa + wb <= cell {
            // Enough for both today; the rest stays open to the first field (as reserve of the day).
            cell - wb
        } else {
            match ra.cmp(&rb) {
                std::cmp::Ordering::Less => wa,
                std::cmp::Ordering::Greater => cell - wb,
                std::cmp::Ordering::Equal => cell * wa / (wa + wb),
            }
            .clamp(0.0, cell)
        };
        sources[a].available_m3d = part_a + sources[a].reserved_m3d.max(0.0);
        sources[b].available_m3d = cell - part_a + sources[b].reserved_m3d.max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::water_use::allocate::{EnvFlow, Law, Link, NodeDemand, ShortageReason, allocate};

    fn well(capacity: f64, available: f64) -> Source {
        Source {
            kind: SourceKind::Aquifer { cell: 0 },
            available_m3d: available,
            capacity_m3d: capacity,
            reserved_m3d: 0.0,
            mean_flow_m3d: 0.0,
        }
    }

    /// A town of 100 m3/day and fields of 300 m3/day over one cell.
    fn setting(cell: f64, town_wells: f64, farm_wells: f64) -> (Vec<Source>, Vec<Node>) {
        let demand = |sector, m3d, seniority| NodeDemand {
            sector,
            demand_m3d: m3d,
            consumptive_fraction: 0.5,
            public: false,
            permit_m3d: None,
            seniority,
        };
        let mut node = Node::new(
            vec![
                demand(Sector::Household, 100.0, 0),
                demand(Sector::Agriculture, 300.0, 5),
            ],
            vec![
                Link {
                    source: 0,
                    max_m3d: 1e9,
                },
                Link {
                    source: 1,
                    max_m3d: 1e9,
                },
            ],
        );
        let farm = 1 << Sector::Agriculture as u8;
        node.link_sectors = vec![!farm, farm];
        (
            vec![well(town_wells, cell), well(farm_wells, cell)],
            vec![node],
        )
    }

    fn deliver(cell: f64, town: f64, farm: f64, model: Model) -> [f64; 2] {
        let (mut s, n) = setting(cell, town, farm);
        share_cells(&[Some((0, 1))], &mut s, &n, &model);
        assert!(s[0].available_m3d >= 0.0 && s[1].available_m3d >= 0.0);
        let law = Law {
            model,
            enforce_permits: false,
            env_flow: EnvFlow::Off,
        };
        let a = allocate(&s, &n, &law);
        let taken: f64 = a.source_withdrawal_m3d.iter().sum();
        assert!(taken <= cell + 1e-9, "more than the cell gives");
        assert!(a.balance_residual_m3d().abs() < 1e-9);
        [a.claims[0].delivered_m3d, a.claims[1].delivered_m3d]
    }

    #[test]
    fn pumps_are_separate_and_the_water_of_the_cell_is_shared() {
        // Plenty of water: each field is held by its own pumps only.
        assert_eq!(
            deliver(1e6, 100.0, 300.0, Model::Proportional),
            [100.0, 300.0]
        );
        assert_eq!(
            deliver(1e6, 60.0, 5000.0, Model::Proportional),
            [60.0, 300.0]
        );
        assert_eq!(
            deliver(1e6, 5000.0, 50.0, Model::Proportional),
            [100.0, 50.0]
        );
        // Half the water of the demand: both at one half, or the better rank first.
        let half = deliver(200.0, 1e4, 1e4, Model::Proportional);
        assert!((half[0] - 50.0).abs() < 1e-9 && (half[1] - 150.0).abs() < 1e-9);
        let ranked = Model::SectorPriority(vec![Sector::Household, Sector::Agriculture]);
        assert_eq!(deliver(200.0, 1e4, 1e4, ranked), [100.0, 100.0]);
        assert_eq!(deliver(200.0, 1e4, 1e4, Model::Seniority), [100.0, 100.0]);
        assert_eq!(deliver(0.0, 1e4, 1e4, Model::Proportional), [0.0, 0.0]);
    }

    #[test]
    fn a_town_without_wells_never_drinks_from_the_wells_of_the_farms() {
        let (s, n) = setting(1e6, 0.0, 1e6);
        let law = Law {
            model: Model::Proportional,
            enforce_permits: false,
            env_flow: EnvFlow::Off,
        };
        let a = allocate(&s, &n, &law);
        assert_eq!(a.claims[0].delivered_m3d, 0.0);
        // The reasons name the town's own wells only.
        assert_eq!(
            a.claims[0].reasons,
            vec![ShortageReason::SourceDry { source: 0 }]
        );
    }
}
