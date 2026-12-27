//! Routes of the freight without closures, and the detours when links are closed.
//!
//! The routes without closures are computed once, when the package is loaded. A closed link changes only the routes that use it: for every
//! origin and draw the links of the routes to its destinations are known, and only the origins and draws that meet a closed link are routed
//! again. This gives the same numbers as a new computation of all routes (tested). Results are kept by set of closed links; the
//! store is no part of a save.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use super::graph::{Flow, Graph, Heap, Layer, LinkSet, Tree};

/// Two nodes with freight between them in one layer, in either direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub layer: Layer,
    pub source: usize,
    pub target: usize,
    /// Thousand t a year of all groups in both directions.
    pub kt: f64,
    /// Mean cost without closures, EUR per t; infinite without a route.
    pub cost: f64,
}

/// Routes of a draw to the targets of an origin.
#[derive(Clone, Debug)]
struct Base {
    tree: Tree,
    used: LinkSet,
}

#[derive(Clone, Debug)]
struct Origin {
    layer: Layer,
    source: usize,
    /// Range in `Routes::pairs`.
    pairs: std::ops::Range<usize>,
    /// By draw.
    base: Vec<Base>,
}

/// What a set of closed links does to every pair.
#[derive(Clone, Debug, PartialEq)]
pub struct Detours {
    /// Extra cost, EUR per t; 0 for a pair without a route left.
    pub extra: Vec<f64>,
    /// No route is left.
    pub cut: Vec<bool>,
    /// Origins and draws that were routed again.
    pub routed: usize,
}

impl Detours {
    /// Extra cost of a year of closure, million EUR, and the tonnes without a route, thousand t a year.
    pub fn total(&self, pairs: &[Pair]) -> (f64, f64) {
        let sum = |f: &dyn Fn(usize) -> f64| (0..pairs.len()).map(f).sum::<f64>();
        (
            sum(&|p| pairs[p].kt * self.extra[p]) / 1e3,
            sum(&|p| if self.cut[p] { pairs[p].kt } else { 0.0 }),
        )
    }
}

/// Results by set of closed links. Not part of what the routes are.
#[derive(Default)]
struct Store(Mutex<BTreeMap<LinkSet, Arc<Detours>>>);

impl std::fmt::Debug for Store {
    fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Ok(())
    }
}

/// Sets of closed links that are kept.
const KEPT: usize = 512;

#[derive(Debug)]
pub struct Routes {
    pub pairs: Vec<Pair>,
    /// Pair of every flow.
    pub pair_of: Vec<usize>,
    origins: Vec<Origin>,
    store: Store,
}

impl Routes {
    pub fn new(graph: &Graph, flows: &[Flow]) -> Self {
        // The same route serves both directions; a node at home is the origin of the trade over the border, which keeps the origins few.
        let key = |f: &Flow| {
            let foreign = |n: usize| graph.nodes[n].state == 0;
            let (a, b) = (f.from.min(f.to), f.from.max(f.to));
            if foreign(a) && !foreign(b) {
                (f.layer, b, a)
            } else {
                (f.layer, a, b)
            }
        };
        let mut sums: BTreeMap<(Layer, usize, usize), f64> = BTreeMap::new();
        for f in flows {
            *sums.entry(key(f)).or_default() += f.kt;
        }
        let mut pairs: Vec<Pair> = sums
            .iter()
            .map(|((layer, source, target), kt)| Pair {
                layer: *layer,
                source: *source,
                target: *target,
                kt: *kt,
                cost: 0.0,
            })
            .collect();
        let at: BTreeMap<_, _> = sums.keys().enumerate().map(|(i, k)| (*k, i)).collect();
        let pair_of = flows.iter().map(|f| at[&key(f)]).collect();
        let mut origins = Vec::new();
        let mut heap = Heap::default();
        let mut start = 0;
        while start < pairs.len() {
            let (layer, source) = (pairs[start].layer, pairs[start].source);
            let len = pairs[start..]
                .iter()
                .take_while(|p| (p.layer, p.source) == (layer, source))
                .count();
            let range = start..start + len;
            let base: Vec<Base> = (0..graph.draws)
                .map(|k| {
                    let tree = graph.tree(layer, k, source, &LinkSet::default(), &mut heap);
                    let mut used = LinkSet::default();
                    for p in &pairs[range.clone()] {
                        graph.route(&tree, p.target).for_each(|l| used.insert(l));
                    }
                    Base { tree, used }
                })
                .collect();
            for p in &mut pairs[range.clone()] {
                p.cost =
                    base.iter().map(|b| b.tree.cost[p.target]).sum::<f64>() / graph.draws as f64;
            }
            origins.push(Origin {
                layer,
                source,
                pairs: range,
                base,
            });
            start += len;
        }
        Self {
            pairs,
            pair_of,
            origins,
            store: Store::default(),
        }
    }

    /// The detours of a set of closed links, from the store when it was asked for before.
    pub fn detours(&self, graph: &Graph, closed: &LinkSet) -> Arc<Detours> {
        let lock = || self.store.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(d) = lock().get(closed) {
            return d.clone();
        }
        let d = Arc::new(self.compute(graph, closed));
        let mut store = lock();
        if store.len() >= KEPT {
            store.clear();
        }
        store.insert(*closed, d.clone());
        d
    }

    /// [`Self::detours`] without the store.
    pub fn compute(&self, graph: &Graph, closed: &LinkSet) -> Detours {
        let mut d = Detours {
            extra: vec![0.0; self.pairs.len()],
            cut: vec![false; self.pairs.len()],
            routed: 0,
        };
        let mut heap = Heap::default();
        let part = 1.0 / graph.draws as f64;
        for o in &self.origins {
            for (k, b) in o.base.iter().enumerate() {
                if !b.used.meets(closed) {
                    continue;
                }
                d.routed += 1;
                graph.repair(o.layer, k, &b.tree, closed, &mut heap);
                for p in o.pairs.clone() {
                    let target = self.pairs[p].target;
                    match heap.new_cost(target) {
                        None => {}
                        Some(x) if x.is_finite() => {
                            d.extra[p] += (x - b.tree.cost[target]) * part;
                        }
                        Some(_) => d.cut[p] = true,
                    }
                }
            }
        }
        for (x, cut) in d.extra.iter_mut().zip(&d.cut) {
            if *cut {
                *x = 0.0;
            }
        }
        d
    }

    /// Calls `f` with a pair, a link of its usual routes and the share of its freight there, by draw.
    pub fn walk(&self, graph: &Graph, mut f: impl FnMut(usize, usize, f64)) {
        let share = 1.0 / graph.draws as f64;
        for o in &self.origins {
            for b in &o.base {
                for p in o.pairs.clone() {
                    let target = self.pairs[p].target;
                    graph.route(&b.tree, target).for_each(|l| f(p, l, share));
                }
            }
        }
    }

    /// Thousand t a year on every link with a set of closed links; a pair without a route counts nowhere.
    pub fn loads(&self, graph: &Graph, closed: &LinkSet) -> Vec<f64> {
        let mut out = vec![0.0; graph.links.len()];
        let mut heap = Heap::default();
        for o in &self.origins {
            for (k, b) in o.base.iter().enumerate() {
                let new = b
                    .used
                    .meets(closed)
                    .then(|| graph.tree(o.layer, k, o.source, closed, &mut heap));
                let tree = new.as_ref().unwrap_or(&b.tree);
                for p in &self.pairs[o.pairs.clone()] {
                    for l in graph.route(tree, p.target) {
                        out[l] += p.kt / graph.draws as f64;
                    }
                }
            }
        }
        out
    }

    /// [`Self::loads`] with the closed links less those without: only the routes that meet a closed link are walked.
    pub fn shift(&self, graph: &Graph, closed: &LinkSet) -> Vec<f64> {
        let mut out = vec![0.0; graph.links.len()];
        let mut heap = Heap::default();
        for o in &self.origins {
            for (k, b) in o.base.iter().enumerate() {
                if !b.used.meets(closed) {
                    continue;
                }
                let new = graph.tree(o.layer, k, o.source, closed, &mut heap);
                for p in &self.pairs[o.pairs.clone()] {
                    let kt = p.kt / graph.draws as f64;
                    graph.route(&b.tree, p.target).for_each(|l| out[l] -= kt);
                    graph.route(&new, p.target).for_each(|l| out[l] += kt);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::graph::tests::square;
    use super::*;

    fn flow(layer: Layer, from: usize, to: usize, kt: f64) -> Flow {
        Flow {
            layer,
            group: 1,
            from,
            to,
            kt,
        }
    }

    fn flows() -> Vec<Flow> {
        vec![
            flow(Layer::Road, 0, 3, 10.0),
            flow(Layer::Road, 3, 0, 5.0),
            flow(Layer::Road, 0, 4, 2.0),
            flow(Layer::RoadTransit, 0, 3, 4.0),
            flow(Layer::Rail, 0, 3, 8.0),
        ]
    }

    #[test]
    fn a_closure_costs_the_detour_and_a_cut_is_named() {
        let g = square(0.0, 1);
        let r = Routes::new(&g, &flows());
        // Both directions are one pair; the place abroad is no origin.
        assert_eq!(r.pairs.len(), 4);
        assert_eq!(r.pair_of[0], r.pair_of[1]);
        let d = r.detours(&g, &LinkSet::of(&[1]));
        let extra = |f: usize| d.extra[r.pair_of[f]];
        assert_eq!((extra(0), extra(2), extra(3)), (1.0, 1.0, 0.0));
        // 17 thousand t at EUR 1 per t.
        assert!((d.total(&r.pairs).0 - 0.017).abs() < 1e-12);
        let d = r.detours(&g, &LinkSet::of(&[5, 6]));
        assert!(d.cut[r.pair_of[2]] && d.cut[r.pair_of[4]] && !d.cut[r.pair_of[0]]);
        assert_eq!(d.total(&r.pairs), (0.0, 10.0));
    }

    #[test]
    fn tonnes_are_kept_on_every_cut_through_the_graph() {
        let g = square(0.3, 64);
        let r = Routes::new(&g, &flows());
        for closed in [vec![], vec![1], vec![0, 4]] {
            let x = r.loads(&g, &LinkSet::of(&closed));
            // Everything by road leaves node 0 over three links.
            assert!((x[0] + x[2] + x[4] - 21.0).abs() < 1e-9);
            assert!((x[5] - 2.0).abs() < 1e-9);
            let base = r.loads(&g, &LinkSet::default());
            let shift = r.shift(&g, &LinkSet::of(&closed));
            for (l, s) in shift.iter().enumerate() {
                assert!((base[l] + s - x[l]).abs() < 1e-9);
            }
            closed.iter().for_each(|l| assert_eq!(x[*l], 0.0));
        }
    }

    #[test]
    fn routing_only_what_changed_gives_the_same_as_routing_all() {
        let g = square(0.3, 64);
        let r = Routes::new(&g, &flows());
        let mut heap = Heap::default();
        for closed in [vec![0], vec![1, 2], vec![6], vec![3, 4, 7]] {
            let set = LinkSet::of(&closed);
            let d = r.compute(&g, &set);
            for (i, p) in r.pairs.iter().enumerate() {
                let mean = |set: &LinkSet, heap: &mut Heap| {
                    (0..g.draws)
                        .map(|k| g.tree(p.layer, k, p.source, set, heap).cost[p.target])
                        .sum::<f64>()
                        / g.draws as f64
                };
                let new = mean(&set, &mut heap);
                assert_eq!(d.cut[i], new.is_infinite());
                if new.is_finite() {
                    assert!((d.extra[i] - (new - p.cost)).abs() < 1e-9 && d.extra[i] >= -1e-12);
                }
            }
            assert_eq!(*r.detours(&g, &set), d);
        }
        assert_eq!(r.compute(&g, &LinkSet::default()).routed, 0);
    }
}
