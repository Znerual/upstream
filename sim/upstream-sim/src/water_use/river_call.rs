//! River-aware prior appropriation: water rights along a river and the "call".
//!
//! [`allocate`](super::allocate::allocate) treats every river source as an independent stock.
//! Under prior appropriation that is wrong along one river: water taken upstream is missing
//! downstream, and a senior right downstream can force junior users upstream to stop
//! diverting (the "call"). [`allocate_on_river`] runs the same allocation with the reach
//! graph, for [`Model::Seniority`]; the other models are passed through unchanged.
//!
//! Method (priority sweep, the standard algorithm of priority-based river-basin allocation
//! codes such as StateMod, Colorado Division of Water Resources, and WEAP, Yates et al. 2005,
//! Water International 30(4), 487-500): rights are served in order of seniority; a right at
//! reach `r` may divert at most the water left at `r` and, so that every senior right
//! already served stays served, at most the water left at every reach downstream of `r`,
//! that is the minimum of the remaining flow along the path from `r` to the outlet. With
//! `F_p` the flow that would arrive at reach `p` with no withdrawal today (the `available_m3d`
//! of its river sources), `R_p` the reserve and environmental flow that must remain there,
//! and `D_q` the water already diverted at reach `q` by more senior rights, the slack at `p`
//! is `F_p - R_p - sum of D_q over all q upstream of p or equal to p`, and a diversion at `r`
//! is limited by `min over p on the path r -> outlet of slack_p`. This is one pass in priority
//! order and is equivalent to a first pass on natural flow to find the calls followed by a
//! second pass with the upstream withdrawals curtailed: the first pass is implicit in the
//! slacks, which are computed from natural flow. Where the minimum sits at a reach other than
//! `r`, the junior right is curtailed by a call from that reach.
//!
//! Notes.
//! - `available_m3d` of a river source is the *natural* flow arriving at the reach, before
//!   today's withdrawals upstream (the basin adds yesterday's upstream withdrawals back to
//!   the routed outflow to get it).
//! - River sources of one reach share one pool: two intakes at the same reach cannot both
//!   take the whole flow. Each keeps its own `capacity_m3d`.
//! - Reaches without a river source carry no constraint; flow is assumed not to decrease
//!   downstream.
//! - Claims of equal seniority share by progressive filling as before; where several equally
//!   senior users compete for one downstream constraint, the one with the lower claim index
//!   is served first (documented, deterministic).
//! - A "futile call" (a call that curtailing the junior cannot help) cannot occur here
//!   because the reach graph conserves water; losses along the river are not modelled.
//! - Return flows reach the river on the next day (basin coupling), so the sweep treats them
//!   as part of the natural flow of that day.
//! - Ungoverned nodes ([`Node::governed`] false, units abroad): the call is the player's law and
//!   acts only between governed reaches (a reach is governed when a governed node draws on its
//!   river source). A governed right is limited by the slack of the governed reaches on its path
//!   (a stretch abroad in between does not call it); an ungoverned user is limited by the slack
//!   of its own reach only and is never called. Its diversions still lower the slack downstream,
//!   since that water is physically gone. Without ungoverned nodes nothing changes.

use super::allocate::{self, Allocation, Law, Model, Node, Source, SourceKind};

/// Volumes below this, m3/day, count as zero.
const EPS: f64 = 1e-9;

/// Downstream links of the reaches (the reach graph). Region independent: indices only.
#[derive(Clone, Debug, PartialEq)]
pub struct RiverGraph {
    downstream: Vec<Option<usize>>,
}

impl RiverGraph {
    /// Builds the graph; panics when a link leaves the network or the graph has a cycle.
    pub fn new(downstream: Vec<Option<usize>>) -> Self {
        let n = downstream.len();
        for (i, d) in downstream.iter().enumerate() {
            if let Some(d) = d {
                assert!(*d < n, "reach {i} drains to missing reach {d}");
            }
        }
        let graph = Self { downstream };
        for start in 0..n {
            // A walk longer than n steps revisits a reach.
            let (mut at, mut steps) = (Some(start), 0);
            while let Some(r) = at {
                steps += 1;
                assert!(steps <= n, "river graph contains a cycle");
                at = graph.downstream[r];
            }
        }
        graph
    }

    /// Number of reaches.
    pub fn len(&self) -> usize {
        self.downstream.len()
    }

    /// True for a graph without reaches.
    pub fn is_empty(&self) -> bool {
        self.downstream.is_empty()
    }

    /// Downstream reach of `reach`.
    pub fn downstream(&self, reach: usize) -> Option<usize> {
        self.downstream[reach]
    }

    /// Reaches from `reach` to the outlet, `reach` first.
    pub fn path(&self, reach: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(reach), |&r| self.downstream[r])
    }

    /// For every reach the sum of `value` over the reach and all reaches upstream of it.
    pub fn accumulate_upstream(&self, value: &[f64]) -> Vec<f64> {
        assert_eq!(value.len(), self.len(), "one value per reach");
        let mut total = value.to_vec();
        // Add every reach's own value along its whole path; O(n * depth) but n is small.
        for (r, v) in value.iter().enumerate() {
            let mut at = self.downstream[r];
            while let Some(d) = at {
                total[d] += v;
                at = self.downstream[d];
            }
        }
        total
    }
}

/// Mutable state of the sweep, owned by one allocation call.
#[derive(Clone, Debug)]
pub(crate) struct CallState {
    graph: RiverGraph,
    /// Reach of each source (`None` for non-river sources).
    reach_of: Vec<Option<usize>>,
    /// Per source: under the law (drawn on by a governed node).
    governed_source: Vec<bool>,
    /// Per reach: its slack can call governed users upstream (a governed source sits there, or
    /// no river source at all).
    governed_reach: Vec<bool>,
    /// Slack per reach, m3/day; infinite where no river source constrains the reach.
    slack: Vec<f64>,
    /// Remaining intake capacity per source, m3/day.
    cap_left: Vec<f64>,
}

impl CallState {
    /// `env[k]` is the environmental flow reserved at source `k` (0 for non-river sources),
    /// `governed[k]` whether source `k` is under the law (see the module documentation).
    pub(crate) fn new(
        sources: &[Source],
        env: &[f64],
        graph: &RiverGraph,
        governed: &[bool],
    ) -> Self {
        let n = graph.len();
        let mut flow = vec![f64::NEG_INFINITY; n];
        let mut keep = vec![0.0_f64; n];
        let mut reach_of = Vec::with_capacity(sources.len());
        let mut river_here = vec![false; n];
        let mut governed_reach = vec![false; n];
        let governed_source: Vec<bool> = (0..sources.len())
            .map(|k| governed.get(k).copied().unwrap_or(true))
            .collect();
        for (k, s) in sources.iter().enumerate() {
            match s.kind {
                SourceKind::River { reach } => {
                    assert!(reach < n, "river source on reach {reach} outside the graph");
                    flow[reach] = flow[reach].max(s.available_m3d);
                    keep[reach] = keep[reach].max(s.reserved_m3d.max(0.0) + env[k]);
                    reach_of.push(Some(reach));
                    river_here[reach] = true;
                    governed_reach[reach] |= governed_source[k];
                }
                _ => reach_of.push(None),
            }
        }
        for (g, here) in governed_reach.iter_mut().zip(&river_here) {
            *g |= !here;
        }
        let slack = (0..n)
            .map(|p| {
                if flow[p].is_finite() {
                    (flow[p] - keep[p]).max(0.0)
                } else {
                    f64::INFINITY
                }
            })
            .collect();
        Self {
            graph: graph.clone(),
            reach_of,
            governed_source,
            governed_reach,
            slack,
            cap_left: sources.iter().map(|s| s.capacity_m3d.max(0.0)).collect(),
        }
    }

    /// Water source `k` may still take: capacity left and the smallest slack on its path (a
    /// governed source: the governed reaches of the path; an ungoverned one: its own reach).
    pub(crate) fn limit(&self, k: usize) -> f64 {
        match self.reach_of[k] {
            Some(r) => self
                .calling_path(k, r)
                .map(|p| self.slack[p])
                .fold(self.cap_left[k], f64::min),
            None => f64::INFINITY,
        }
    }

    /// Reaches whose slack limits source `k` at reach `r`: `r` itself and, for a governed
    /// source, the governed reaches downstream.
    fn calling_path(&self, k: usize, r: usize) -> impl Iterator<Item = usize> + '_ {
        let governed = self.governed_source[k];
        self.graph
            .path(r)
            .filter(move |&p| p == r || (governed && self.governed_reach[p]))
    }

    /// Records a diversion of `m3d` at source `k`.
    pub(crate) fn draw(&mut self, k: usize, m3d: f64) {
        if let Some(r) = self.reach_of[k] {
            self.cap_left[k] = (self.cap_left[k] - m3d).max(0.0);
            let path: Vec<usize> = self.graph.path(r).collect();
            for p in path {
                if self.slack[p].is_finite() {
                    self.slack[p] = (self.slack[p] - m3d).max(0.0);
                }
            }
        }
    }

    /// Writes the current limit of every river source into `src_left`.
    pub(crate) fn refresh(&self, src_left: &mut [f64]) {
        for k in 0..self.reach_of.len() {
            self.refresh_source(k, src_left);
        }
    }

    /// Writes the current limit of source `k` into `src_left` if it is a river source.
    pub(crate) fn refresh_source(&self, k: usize, src_left: &mut [f64]) {
        if self.reach_of[k].is_some() {
            src_left[k] = self.limit(k);
        }
    }

    /// The call on source `k`: the reach whose senior diversions limit it below what the
    /// source's own reach could still give, and the water withheld, m3/day.
    fn call(&self, k: usize) -> Option<(usize, f64)> {
        let r = self.reach_of[k]?;
        let own = self.slack[r].min(self.cap_left[k]);
        let (mut at, mut worst) = (r, self.slack[r]);
        for p in self.calling_path(k, r) {
            if self.slack[p] < worst - EPS {
                worst = self.slack[p];
                at = p;
            }
        }
        (at != r && own - worst > EPS).then_some((at, own - worst))
    }
}

/// A call by a downstream senior right that held a junior upstream source back today.
#[derive(Clone, Debug, PartialEq)]
pub struct RiverCall {
    /// Index of the curtailed river source.
    pub source: usize,
    /// Reach of that source.
    pub reach: usize,
    /// Downstream reach whose water is called.
    pub caller_reach: usize,
    /// Water the source's reach could have given but that had to pass downstream, m3/day.
    pub withheld_m3d: f64,
}

/// Result of [`allocate_on_river`].
#[derive(Clone, Debug, PartialEq)]
pub struct RiverAllocation {
    pub allocation: Allocation,
    /// Calls that curtailed a source which still had unmet demand behind it.
    pub calls: Vec<RiverCall>,
}

/// Allocates water along a river. Under [`Model::Seniority`] the river sources are linked by
/// `graph` (see the module documentation); every other model is allocated as by
/// [`allocate::allocate`] and reports no calls.
pub fn allocate_on_river(
    sources: &[Source],
    nodes: &[Node],
    law: &Law,
    graph: &RiverGraph,
) -> RiverAllocation {
    if law.model != Model::Seniority {
        return RiverAllocation {
            allocation: allocate::allocate(sources, nodes, law),
            calls: Vec::new(),
        };
    }
    let (allocation, state) = allocate::allocate_inner(sources, nodes, law, Some(graph));
    let state = state.expect("network state of a seniority allocation");
    let mut calls = Vec::new();
    for k in 0..sources.len() {
        let Some((caller_reach, withheld_m3d)) = state.call(k) else {
            continue;
        };
        // Only a call that left a claim unserved is reported.
        let short = allocation.claims.iter().any(|c| {
            let node = &nodes[c.node];
            c.shortage_m3d > EPS
                && (node.links.iter().enumerate())
                    .any(|(li, l)| l.source == k && node.may_use(li, c.sector, true))
        });
        if short && let Some(reach) = state.reach_of[k] {
            calls.push(RiverCall {
                source: k,
                reach,
                caller_reach,
                withheld_m3d,
            });
        }
    }
    RiverAllocation { allocation, calls }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::water_use::allocate::{EnvFlow, Link, NodeDemand, Sector, ShortageReason};

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    fn river(reach: usize, natural: f64) -> Source {
        Source {
            kind: SourceKind::River { reach },
            available_m3d: natural,
            capacity_m3d: f64::INFINITY,
            reserved_m3d: 0.0,
            mean_flow_m3d: natural,
        }
    }

    /// One user with a single water right at `source`.
    fn user(source: usize, demand: f64, seniority: u32) -> Node {
        Node::new(
            vec![NodeDemand {
                sector: Sector::Agriculture,
                demand_m3d: demand,
                consumptive_fraction: 1.0,
                public: false,
                permit_m3d: None,
                seniority,
            }],
            vec![Link {
                source,
                max_m3d: f64::INFINITY,
            }],
        )
    }

    fn law(model: Model, env: EnvFlow) -> Law {
        Law {
            model,
            enforce_permits: false,
            env_flow: env,
        }
    }

    /// Chain 0 -> 1 -> 2 (outlet).
    fn chain() -> RiverGraph {
        RiverGraph::new(vec![Some(1), Some(2), None])
    }

    #[test]
    fn senior_downstream_right_calls_the_junior_upstream_right() {
        // Textbook case: 100 m3/day arrive at the upstream reach and 120 at the downstream
        // one (20 enter between). The senior (1850) is downstream and needs 110; the junior
        // (1900) is upstream and needs 100.
        let sources = [river(0, 100.0), river(2, 120.0)];
        let nodes = [user(0, 100.0, 1900), user(1, 110.0, 1850)];
        let l = law(Model::Seniority, EnvFlow::Off);
        let out = allocate_on_river(&sources, &nodes, &l, &chain());
        let a = &out.allocation;
        close(a.claims[1].delivered_m3d, 110.0);
        // Only 10 m3/day may be diverted upstream; the rest must pass the senior intake.
        close(a.claims[0].delivered_m3d, 10.0);
        assert!(a.balance_residual_m3d().abs() < 1e-9);
        assert_eq!(out.calls.len(), 1);
        assert_eq!(out.calls[0].source, 0);
        assert_eq!(out.calls[0].caller_reach, 2);
        close(out.calls[0].withheld_m3d, 90.0);
        assert_eq!(
            a.claims[0].reasons,
            vec![ShortageReason::OutrankedAtSource { source: 0 }]
        );
        // Independent stocks (the plain allocator) would let the junior take everything and
        // leave the senior short in the river.
        let plain = allocate::allocate(&sources, &nodes, &l);
        close(plain.claims[0].delivered_m3d, 100.0);
    }

    #[test]
    fn junior_downstream_right_gets_what_the_senior_upstream_leaves() {
        let sources = [river(0, 100.0), river(2, 120.0)];
        let nodes = [user(0, 90.0, 1850), user(1, 60.0, 1900)];
        let l = law(Model::Seniority, EnvFlow::Off);
        let out = allocate_on_river(&sources, &nodes, &l, &chain());
        close(out.allocation.claims[0].delivered_m3d, 90.0);
        // 120 arrive at the lower reach with no withdrawal; 90 were taken above.
        close(out.allocation.claims[1].delivered_m3d, 30.0);
        assert!(out.calls.is_empty(), "no upstream user is curtailed");
    }

    #[test]
    fn no_call_when_the_senior_is_served_from_local_inflow() {
        // Plenty of water between the two users: the senior's need is met from the inflow
        // below the junior, so the junior is not curtailed.
        let sources = [river(0, 100.0), river(2, 400.0)];
        let nodes = [user(0, 100.0, 1900), user(1, 250.0, 1850)];
        let l = law(Model::Seniority, EnvFlow::Off);
        let out = allocate_on_river(&sources, &nodes, &l, &chain());
        close(out.allocation.claims[0].delivered_m3d, 100.0);
        close(out.allocation.claims[1].delivered_m3d, 250.0);
        assert!(out.calls.is_empty());
    }

    #[test]
    fn environmental_flow_stays_in_the_river_at_every_intake() {
        let sources = [river(0, 100.0), river(2, 120.0)];
        let nodes = [user(0, 100.0, 1900), user(1, 110.0, 1850)];
        let l = law(Model::Seniority, EnvFlow::Fixed(30.0));
        let out = allocate_on_river(&sources, &nodes, &l, &chain());
        let a = &out.allocation;
        // Downstream keeps 30 of 120, so the senior gets 90 and the junior 0.
        close(a.claims[1].delivered_m3d, 90.0);
        close(a.claims[0].delivered_m3d, 0.0);
        let at_outlet = 120.0 - a.source_withdrawal_m3d[0] - a.source_withdrawal_m3d[1];
        assert!(
            at_outlet >= 30.0 - 1e-9,
            "flow {at_outlet} below the minimum"
        );
    }

    #[test]
    fn tributaries_are_curtailed_in_order_of_seniority() {
        // Reaches 0 and 1 join in reach 2. The senior right at the outlet needs 150 of 160.
        let g = RiverGraph::new(vec![Some(2), Some(2), None]);
        let sources = [river(0, 50.0), river(1, 60.0), river(2, 160.0)];
        let nodes = [
            user(0, 50.0, 1920),
            user(1, 60.0, 1910),
            user(2, 150.0, 1850),
        ];
        let l = law(Model::Seniority, EnvFlow::Off);
        let out = allocate_on_river(&sources, &nodes, &l, &g);
        let d = |i: usize| out.allocation.claims[i].delivered_m3d;
        close(d(2), 150.0);
        // 10 m3/day remain for the two tributary users: the older right (1910) takes them.
        close(d(1), 10.0);
        close(d(0), 0.0);
        assert_eq!(out.calls.len(), 2);
    }

    #[test]
    fn two_intakes_on_one_reach_share_the_water() {
        let g = RiverGraph::new(vec![None]);
        let sources = [river(0, 100.0), river(0, 100.0)];
        let nodes = [user(0, 80.0, 1850), user(1, 80.0, 1900)];
        let l = law(Model::Seniority, EnvFlow::Off);
        let out = allocate_on_river(&sources, &nodes, &l, &g);
        close(out.allocation.claims[0].delivered_m3d, 80.0);
        close(out.allocation.claims[1].delivered_m3d, 20.0);
    }

    #[test]
    fn other_models_ignore_the_graph() {
        let sources = [river(0, 100.0), river(2, 120.0)];
        let nodes = [user(0, 100.0, 1900), user(1, 110.0, 1850)];
        for model in [
            Model::Proportional,
            Model::SectorPriority(vec![Sector::Agriculture]),
        ] {
            let l = law(model, EnvFlow::Off);
            let out = allocate_on_river(&sources, &nodes, &l, &chain());
            assert_eq!(out.allocation, allocate::allocate(&sources, &nodes, &l));
            assert!(out.calls.is_empty());
        }
    }

    #[test]
    fn graph_accumulates_upstream_and_rejects_cycles() {
        let g = RiverGraph::new(vec![Some(2), Some(2), Some(3), None]);
        let t = g.accumulate_upstream(&[1.0, 2.0, 4.0, 8.0]);
        assert_eq!(t, vec![1.0, 2.0, 7.0, 15.0]);
        let result = std::panic::catch_unwind(|| RiverGraph::new(vec![Some(1), Some(0)]));
        assert!(result.is_err());
    }

    /// Small deterministic generator for the property test.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 33) as f64) / (1u64 << 31) as f64
        }
    }

    /// Reference priority sweep on a chain (reach i drains to i + 1), written independently:
    /// rights are served in order, each limited by the minimum remaining flow downstream.
    fn chain_reference(natural: &[f64], rights: &[(usize, f64, u32)], env: f64) -> Vec<f64> {
        let n = natural.len();
        let mut rest: Vec<f64> = natural.iter().map(|q| (q - env).max(0.0)).collect();
        let mut order: Vec<usize> = (0..rights.len()).collect();
        order.sort_by_key(|&i| (rights[i].2, i));
        let mut got = vec![0.0; rights.len()];
        for i in order {
            let (at, need, _) = rights[i];
            let room = (at..n).map(|p| rest[p]).fold(f64::INFINITY, f64::min);
            let take = need.min(room);
            for r in rest.iter_mut().skip(at) {
                *r -= take;
            }
            got[i] = take;
        }
        got
    }

    #[test]
    fn matches_an_independent_sweep_and_conserves_flow_on_random_rivers() {
        let mut rng = Lcg(7);
        for _ in 0..200 {
            let n = 2 + (rng.next() * 5.0) as usize;
            // Natural flow grows downstream: each reach adds local inflow.
            let mut natural = Vec::new();
            let mut q = 0.0;
            for _ in 0..n {
                q += 10.0 + rng.next() * 100.0;
                natural.push(q);
            }
            let users = 1 + (rng.next() * 6.0) as usize;
            let rights: Vec<(usize, f64, u32)> = (0..users)
                .map(|_| {
                    (
                        (rng.next() * n as f64) as usize % n,
                        rng.next() * 200.0,
                        1800 + (rng.next() * 6.0) as u32 * 20,
                    )
                })
                .collect();
            // One intake per reach is the reference's model; give every user its own reach by
            // sharing the pool: sources at one reach are one pool in both implementations.
            let sources: Vec<Source> = (0..n).map(|r| river(r, natural[r])).collect();
            let nodes: Vec<Node> = rights
                .iter()
                .map(|&(at, need, rank)| user(at, need, rank))
                .collect();
            let env = if rng.next() < 0.5 { 0.0 } else { 15.0 };
            let l = law(Model::Seniority, EnvFlow::Fixed(env));
            let g = RiverGraph::new((0..n).map(|r| (r + 1 < n).then_some(r + 1)).collect());
            let out = allocate_on_river(&sources, &nodes, &l, &g);
            let a = &out.allocation;
            assert!(a.balance_residual_m3d().abs() < 1e-6);
            let withdrawn: Vec<f64> = a.source_withdrawal_m3d.clone();
            let mut cum = 0.0;
            for p in 0..n {
                cum += withdrawn[p];
                assert!(
                    natural[p] - cum >= env.min(natural[p]) - 1e-6,
                    "flow at reach {p} below the minimum"
                );
            }
            for c in &a.claims {
                close(c.delivered_m3d + c.shortage_m3d, c.requested_m3d);
            }
            // Ties in rank are served in index order by the reference and shared by the
            // implementation; compare only when all ranks differ.
            let mut ranks: Vec<u32> = rights.iter().map(|r| r.2).collect();
            ranks.sort_unstable();
            ranks.dedup();
            if ranks.len() == rights.len() {
                let reference = chain_reference(&natural, &rights, env);
                for (i, r) in reference.iter().enumerate() {
                    close(a.claims[i].delivered_m3d, *r);
                }
            }
        }
    }

    #[test]
    fn calls_are_deterministic() {
        let sources = [river(0, 100.0), river(2, 120.0)];
        let nodes = [user(0, 100.0, 1900), user(1, 110.0, 1850)];
        let l = law(Model::Seniority, EnvFlow::Off);
        let a = allocate_on_river(&sources, &nodes, &l, &chain());
        let b = allocate_on_river(&sources, &nodes, &l, &chain());
        assert_eq!(a, b);
    }

    /// `user` outside the law (a unit abroad).
    fn foreign(source: usize, demand: f64, seniority: u32) -> Node {
        let mut n = user(source, demand, seniority);
        n.governed = false;
        n
    }

    #[test]
    fn the_law_does_not_call_an_ungoverned_user_upstream() {
        // The textbook case with the junior user abroad: it is not curtailed; the senior right
        // downstream gets what physically arrives after the upstream diversion.
        let sources = [river(0, 100.0), river(2, 120.0)];
        let nodes = [foreign(0, 100.0, 1900), user(1, 110.0, 1850)];
        let l = law(Model::Seniority, EnvFlow::Off);
        let out = allocate_on_river(&sources, &nodes, &l, &chain());
        let a = &out.allocation;
        close(a.claims[0].delivered_m3d, 100.0);
        close(a.claims[1].delivered_m3d, 20.0);
        assert!(out.calls.is_empty());
        assert!(a.balance_residual_m3d().abs() < 1e-9);
    }

    #[test]
    fn an_ungoverned_senior_downstream_does_not_call_a_governed_user() {
        // The senior right abroad downstream has no say over the junior governed user upstream:
        // both take what their own reach offers.
        let sources = [river(0, 100.0), river(2, 120.0)];
        let nodes = [user(0, 100.0, 1900), foreign(1, 110.0, 1850)];
        let l = law(Model::Seniority, EnvFlow::Off);
        let out = allocate_on_river(&sources, &nodes, &l, &chain());
        close(out.allocation.claims[0].delivered_m3d, 100.0);
        close(out.allocation.claims[1].delivered_m3d, 110.0);
        assert!(out.calls.is_empty());
    }

    #[test]
    fn the_call_passes_through_a_stretch_abroad() {
        // Governed junior at reach 0, a user abroad at reach 1, governed senior at reach 2: the
        // senior right still calls the junior one through the foreign stretch, which is itself
        // neither called nor calling.
        let sources = [river(0, 100.0), river(1, 110.0), river(2, 120.0)];
        let nodes = [
            user(0, 100.0, 1900),
            foreign(1, 5.0, 1800),
            user(2, 110.0, 1850),
        ];
        let l = law(Model::Seniority, EnvFlow::Off);
        let out = allocate_on_river(&sources, &nodes, &l, &chain());
        let a = &out.allocation;
        close(a.claims[1].delivered_m3d, 5.0);
        close(a.claims[2].delivered_m3d, 110.0);
        // 120 arrive at reach 2, 5 were taken abroad, 110 go to the senior right: 5 are left.
        close(a.claims[0].delivered_m3d, 5.0);
        assert_eq!(out.calls.len(), 1);
        assert_eq!((out.calls[0].reach, out.calls[0].caller_reach), (0, 2));
    }

    #[test]
    fn without_ungoverned_nodes_nothing_changes() {
        let sources = [river(0, 100.0), river(2, 120.0)];
        let nodes = [user(0, 100.0, 1900), user(1, 110.0, 1850)];
        let l = law(Model::Seniority, EnvFlow::FractionOfMean(0.1));
        let a = allocate_on_river(&sources, &nodes, &l, &chain());
        // Hand computation: slack at reach 2 is 120 - 12 = 108 for the senior right, leaving 0.
        close(a.allocation.claims[1].delivered_m3d, 108.0);
        close(a.allocation.claims[0].delivered_m3d, 0.0);
    }
}
