//! The allocation of [`super::allocate`] for the members of an ensemble: the totals the water
//! balance needs, without the record of every claim.
//!
//! [`allocate`](super::allocate::allocate) builds a [`ClaimResult`](super::ClaimResult) with its
//! list of withdrawals and reasons for every claim of every day (7,296 claims on the country
//! package), which the "why" panel of the game reads and an ensemble throws away. Over the days of
//! an ensemble the nodes and the law do not change, so [`AllocationPlan`] flattens them once
//! and [`AllocationPlan::run`] does only the arithmetic of the day, in the order of
//! `allocate` and with the same expressions: every total has the same bits (test
//! `totals_equal_the_full_allocation_bit_for_bit`).

use super::allocate::{EPS, EnvFlow, Law, Node, Sector, Source, SourceKind, groups_of};

/// What an allocation gives without its claims.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AllocationTotals {
    /// Total withdrawal per source, m3/day.
    pub source_withdrawal_m3d: Vec<f64>,
    /// Demand and shortage of every claim, m3/day, in the order of [`super::Allocation::claims`].
    pub claims_m3d: Vec<(f64, f64)>,
    /// Return flow into each river reach and each aquifer cell, m3/day.
    pub return_to_reaches_m3d: Vec<f64>,
    pub return_to_cells_m3d: Vec<f64>,
}

/// One demand of one node.
#[derive(Clone, Debug)]
struct Claim {
    node: u32,
    public: bool,
    requested: f64,
    /// Demand after the permit, m3/day.
    need: f64,
    gross: f64,
    /// Shares of the withdrawal lost as treatment residual and in the network.
    residual: f64,
    passed: f64,
    network: f64,
    consumptive: f64,
    /// Share of the return flow that percolates.
    percolating: f64,
    first_link: u32,
    links: u32,
    /// Bit `k` set: the claim may use link `k` of its node ([`Node::may_use`]).
    allowed: u64,
}

#[derive(Clone, Debug)]
struct PlanNode {
    treatment_m3d: f64,
    leak_aquifer_share: f64,
    reach: Option<usize>,
    cell: Option<usize>,
}

/// The nodes and the law of a water system, flattened (see the module documentation). Valid as
/// long as neither changes and the sources change only in what they have available.
#[derive(Clone, Debug)]
pub struct AllocationPlan {
    nodes: Vec<PlanNode>,
    claims: Vec<Claim>,
    groups: Vec<Vec<usize>>,
    /// Links of all nodes: source and capacity.
    links: Vec<(u32, f64)>,
    /// Reserve with the environmental flow, and capacity of every source, m3/day.
    reserved_m3d: Vec<(f64, f64, f64)>,
    buffers: Buffers,
}

#[derive(Clone, Debug, Default)]
struct Buffers {
    src_left: Vec<f64>,
    link_left: Vec<f64>,
    treat_left: Vec<f64>,
    src_ask: Vec<f64>,
    link_ask: Vec<f64>,
    treat_ask: Vec<f64>,
    /// Per claim: demand still to deliver and delivery.
    need: Vec<f64>,
    delivered: Vec<f64>,
    /// Withdrawals of every claim, one place per link of its node (from `taken_at`).
    taken: Vec<f64>,
    active: Vec<usize>,
    asks: Vec<Ask>,
}

/// One ask of a round (see `allocate::fill_group`).
#[derive(Clone, Copy, Debug)]
struct Ask {
    claim: u32,
    /// Flat index of the link.
    link: u32,
    want: f64,
    src0: f64,
    link0: f64,
    treat0: f64,
}

impl AllocationPlan {
    /// The plan of a water system; `None` where the plain allocation has to run (a node linked
    /// twice to one source, whose withdrawals `allocate` merges, or with more than 64 links).
    pub fn new(sources: &[Source], nodes: &[Node], law: &Law) -> Option<Self> {
        let governed = super::allocate::governed_sources(sources.len(), nodes);
        let reserved_m3d = sources
            .iter()
            .zip(&governed)
            .map(|(s, &governed)| {
                let env = match (s.kind, law.env_flow) {
                    _ if !governed => 0.0,
                    (SourceKind::River { .. }, EnvFlow::Fixed(q)) => q.max(0.0),
                    (SourceKind::River { .. }, EnvFlow::FractionOfMean(f)) => {
                        f.clamp(0.0, 1.0) * s.mean_flow_m3d.max(0.0)
                    }
                    _ => 0.0,
                };
                (s.reserved_m3d.max(0.0), env, s.capacity_m3d.max(0.0))
            })
            .collect();
        let mut plan = Self {
            nodes: Vec::with_capacity(nodes.len()),
            claims: Vec::new(),
            groups: Vec::new(),
            links: Vec::new(),
            reserved_m3d,
            buffers: Buffers::default(),
        };
        for (ni, n) in nodes.iter().enumerate() {
            let first_link = plan.links.len() as u32;
            if n.links.len() > 64 {
                return None;
            }
            for (k, l) in n.links.iter().enumerate() {
                if l.source >= sources.len() || n.links[..k].iter().any(|o| o.source == l.source) {
                    return None;
                }
                plan.links.push((l.source as u32, l.max_m3d.max(0.0)));
            }
            plan.nodes.push(PlanNode {
                treatment_m3d: n.treatment_capacity_m3d.max(0.0),
                leak_aquifer_share: n.leak_aquifer_share.clamp(0.0, 1.0),
                reach: n.return_reach,
                cell: n.return_cell,
            });
            let t = n.treatment_loss_fraction.clamp(0.0, 0.99);
            let l = n.network_loss_fraction.clamp(0.0, 0.99);
            for d in &n.demands {
                let requested = d.demand_m3d.max(0.0);
                let need = match d.permit_m3d {
                    Some(p)
                        if law.enforce_permits && n.governed && requested > p.max(0.0) + EPS =>
                    {
                        p.max(0.0)
                    }
                    _ => requested,
                };
                plan.claims.push(Claim {
                    node: ni as u32,
                    public: d.public,
                    requested,
                    need,
                    gross: if d.public {
                        1.0 / ((1.0 - t) * (1.0 - l))
                    } else {
                        1.0
                    },
                    residual: t,
                    passed: 1.0 - t,
                    network: l,
                    consumptive: d.consumptive_fraction.clamp(0.0, 1.0),
                    percolating: match d.sector {
                        Sector::Agriculture | Sector::Livestock => {
                            n.agri_aquifer_share.clamp(0.0, 1.0)
                        }
                        _ => 0.0,
                    },
                    first_link,
                    links: n.links.len() as u32,
                    allowed: (0..n.links.len())
                        .filter(|&k| n.may_use(k, d.sector, d.public))
                        .fold(0, |m, k| m | 1 << k),
                });
            }
        }
        plan.groups = groups_of(
            &law.model,
            &nodes
                .iter()
                .flat_map(|n| {
                    n.demands
                        .iter()
                        .map(|d| (n.governed, d.sector, d.seniority))
                })
                .collect::<Vec<_>>(),
        );
        let b = &mut plan.buffers;
        b.src_ask = vec![0.0; sources.len()];
        b.link_ask = vec![0.0; plan.links.len()];
        b.treat_ask = vec![0.0; nodes.len()];
        Some(plan)
    }

    /// The allocation of one day with what `sources` have available, for a network of `reaches`
    /// reaches (and as many cells).
    pub fn run(&mut self, sources: &[Source], reaches: usize) -> AllocationTotals {
        let b = &mut self.buffers;
        b.src_left.clear();
        b.src_left
            .extend(sources.iter().zip(&self.reserved_m3d).map(
                |(s, (reserved, env, capacity))| {
                    (s.available_m3d - reserved - env).max(0.0).min(*capacity)
                },
            ));
        b.link_left.clear();
        b.link_left.extend(self.links.iter().map(|l| l.1));
        b.treat_left.clear();
        b.treat_left
            .extend(self.nodes.iter().map(|n| n.treatment_m3d));
        b.need.clear();
        b.need.extend(self.claims.iter().map(|c| c.need));
        b.delivered.clear();
        b.delivered.resize(self.claims.len(), 0.0);
        // Every claim has a place for each of its links.
        let places: usize = self.claims.iter().map(|c| c.links as usize).sum();
        b.taken.clear();
        b.taken.resize(places, 0.0);
        let mut taken_at = Vec::with_capacity(self.claims.len());
        let mut at = 0;
        for c in &self.claims {
            taken_at.push(at);
            at += c.links as usize;
        }
        for g in &self.groups {
            fill(&self.claims, &self.links, g, b, &taken_at);
        }

        let mut out = AllocationTotals {
            source_withdrawal_m3d: vec![0.0; sources.len()],
            claims_m3d: Vec::with_capacity(self.claims.len()),
            return_to_reaches_m3d: vec![0.0; reaches],
            return_to_cells_m3d: vec![0.0; reaches],
        };
        for (i, c) in self.claims.iter().enumerate() {
            let n = &self.nodes[c.node as usize];
            let delivered = b.delivered[i];
            out.claims_m3d
                .push((c.requested, (c.requested - delivered).max(0.0)));
            let mut withdrawn = 0.0;
            for k in 0..c.links as usize {
                let v = b.taken[taken_at[i] + k];
                withdrawn += v;
                out.source_withdrawal_m3d[self.links[c.first_link as usize + k].0 as usize] += v;
            }
            if c.public {
                let residual = withdrawn * c.residual;
                if residual > 0.0 {
                    route(&mut out, n, residual, 0.0);
                }
                let leakage = withdrawn * c.passed * c.network;
                if leakage > 0.0
                    && n.leak_aquifer_share > 0.0
                    && let Some(cell) = n.cell
                {
                    out.return_to_cells_m3d[cell] += leakage * n.leak_aquifer_share;
                }
            }
            let back = delivered - delivered * c.consumptive;
            if back > 0.0 {
                route(&mut out, n, back, c.percolating);
            }
        }
        out
    }
}

/// `allocate::Route::emit`: `v` split between the aquifer (share `aquifer`) and the river.
fn route(out: &mut AllocationTotals, n: &PlanNode, v: f64, aquifer: f64) {
    let to_aquifer = v * aquifer;
    let to_river = v - to_aquifer;
    if to_aquifer > 0.0
        && let Some(cell) = n.cell
    {
        out.return_to_cells_m3d[cell] += to_aquifer;
    }
    if to_river > 0.0
        && let Some(reach) = n.reach
    {
        out.return_to_reaches_m3d[reach] += to_river;
    }
}

/// `allocate::fill_group` on the flat plan.
fn fill(
    claims: &[Claim],
    links: &[(u32, f64)],
    group: &[usize],
    b: &mut Buffers,
    taken_at: &[usize],
) {
    let Buffers {
        src_left,
        link_left,
        treat_left,
        src_ask,
        link_ask,
        treat_ask,
        need,
        delivered,
        taken,
        active,
        asks,
    } = b;
    active.clear();
    active.extend_from_slice(group);
    // Every round exhausts a constraint or satisfies a claim; the bound is a safety net.
    let max_rounds = 4 * (group.len() + src_left.len() + claims.len() + 4);
    for _ in 0..max_rounds {
        asks.clear();
        active.retain(|&ci| {
            let c = &claims[ci];
            let n = c.node as usize;
            if need[ci] <= EPS || (c.public && treat_left[n] <= EPS) {
                return false;
            }
            let own = c.first_link as usize..(c.first_link + c.links) as usize;
            let Some(li) = own.into_iter().find(|&li| {
                c.allowed >> (li - c.first_link as usize) & 1 == 1
                    && link_left[li] > EPS
                    && src_left[links[li].0 as usize] > EPS
            }) else {
                return false;
            };
            let s = links[li].0 as usize;
            let want = need[ci] * c.gross;
            asks.push(Ask {
                claim: ci as u32,
                link: li as u32,
                want,
                src0: src_left[s],
                link0: link_left[li],
                treat0: treat_left[n],
            });
            src_ask[s] += want;
            link_ask[li] += want;
            if c.public {
                treat_ask[n] += want;
            }
            true
        });
        if asks.is_empty() {
            return;
        }
        for a in asks.iter() {
            let c = &claims[a.claim as usize];
            let (ci, li, n) = (a.claim as usize, a.link as usize, c.node as usize);
            let s = links[li].0 as usize;
            let mut f = (a.src0 / src_ask[s]).min(a.link0 / link_ask[li]).min(1.0);
            if c.public {
                f = f.min(a.treat0 / treat_ask[n]);
            }
            let mut take = (a.want * f).min(src_left[s]).min(link_left[li]);
            if c.public {
                take = take.min(treat_left[n]);
                treat_left[n] -= take;
            }
            src_left[s] -= take;
            link_left[li] -= take;
            delivered[ci] += take / c.gross;
            need[ci] = (need[ci] - take / c.gross).max(0.0);
            taken[taken_at[ci] + li - c.first_link as usize] += take;
        }
        for a in asks.iter() {
            let li = a.link as usize;
            src_ask[links[li].0 as usize] = 0.0;
            link_ask[li] = 0.0;
            treat_ask[claims[a.claim as usize].node as usize] = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::allocate::{Link, Model, NodeDemand, allocate};
    use super::*;
    use crate::calibrate::Rng;

    #[test]
    fn totals_equal_the_full_allocation_bit_for_bit() {
        let mut rng = Rng::new(5);
        for case in 0..400 {
            let n = 12;
            let mut pick = |hi: f64| hi * rng.uniform();
            let sources: Vec<Source> = (0..2 * n)
                .map(|i| Source {
                    kind: match i % 4 {
                        0 | 1 => SourceKind::River { reach: i / 2 },
                        2 => SourceKind::Aquifer { cell: i / 2 },
                        _ => SourceKind::Spring(i / 2),
                    },
                    available_m3d: pick(900.0),
                    capacity_m3d: if i % 5 == 0 { pick(400.0) } else { 1e9 },
                    reserved_m3d: pick(40.0),
                    mean_flow_m3d: pick(600.0),
                })
                .collect();
            let nodes: Vec<Node> = (0..n)
                .map(|i| {
                    let demands = Sector::ALL
                        .iter()
                        .enumerate()
                        .map(|(k, &sector)| NodeDemand {
                            sector,
                            demand_m3d: pick(150.0),
                            consumptive_fraction: pick(1.0),
                            public: k < 2,
                            permit_m3d: (k == 4).then(|| pick(150.0)),
                            seniority: pick(4.0) as u32,
                        })
                        .collect();
                    let first = pick(2.0 * n as f64) as usize % (2 * n);
                    let links = (0..i % 4)
                        .map(|k| Link {
                            source: (first + 5 * k) % (2 * n),
                            max_m3d: if k == 0 { pick(300.0) } else { 1e6 },
                        })
                        .collect();
                    let link_sectors = (0..i % 3).map(|_| pick(32.0) as u8).collect();
                    Node {
                        link_sectors,
                        treatment_capacity_m3d: if i % 3 == 0 { pick(150.0) } else { 1e9 },
                        treatment_loss_fraction: pick(0.1),
                        network_loss_fraction: pick(0.3),
                        return_reach: (i % 5 != 0).then_some(i),
                        return_cell: (i % 4 != 0).then_some(i),
                        agri_aquifer_share: pick(1.0),
                        leak_aquifer_share: pick(1.0),
                        governed: i % 6 != 0,
                        ..Node::new(demands, links)
                    }
                })
                .collect();
            let law = Law {
                model: match case % 3 {
                    0 => Model::Proportional,
                    1 => Model::SectorPriority(vec![Sector::Energy, Sector::Household]),
                    _ => Model::Seniority,
                },
                enforce_permits: case % 2 == 0,
                env_flow: match case % 4 {
                    0 => EnvFlow::Off,
                    1 => EnvFlow::Fixed(60.0),
                    _ => EnvFlow::FractionOfMean(0.2),
                },
            };
            let mut plan = AllocationPlan::new(&sources, &nodes, &law).expect("plain links");
            // Twice: the second run reads what the first left in the buffers.
            for _ in 0..2 {
                let full = allocate(&sources, &nodes, &law);
                let lean = plan.run(&sources, n);
                let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                assert_eq!(
                    bits(&full.source_withdrawal_m3d),
                    bits(&lean.source_withdrawal_m3d)
                );
                assert_eq!(
                    bits(&full.return_to_reaches_m3d(n)),
                    bits(&lean.return_to_reaches_m3d)
                );
                assert_eq!(
                    bits(&full.return_to_cells_m3d(n)),
                    bits(&lean.return_to_cells_m3d)
                );
                let claims: Vec<_> = full
                    .claims
                    .iter()
                    .map(|c| (c.requested_m3d, c.shortage_m3d))
                    .collect();
                assert_eq!(claims, lean.claims_m3d);
            }
        }
    }

    #[test]
    fn a_node_linked_twice_to_a_source_has_no_plan() {
        let source = Source {
            kind: SourceKind::River { reach: 0 },
            available_m3d: 1.0,
            capacity_m3d: 1.0,
            reserved_m3d: 0.0,
            mean_flow_m3d: 1.0,
        };
        let link = Link {
            source: 0,
            max_m3d: 1.0,
        };
        let node = Node::new(Vec::new(), vec![link.clone(), link]);
        let law = Law {
            model: Model::Proportional,
            enforce_permits: false,
            env_flow: EnvFlow::Off,
        };
        assert!(AllocationPlan::new(&[source], &[node], &law).is_none());
    }
}
