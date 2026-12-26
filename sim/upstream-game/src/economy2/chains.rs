//! Links between firms (`docs/modules/economy.md`, section 6b): a synthetic network of the large firms inside the regional table,
//! and the failure of one firm in the weekly loop of `shock.rs`.
//!
//! **Nodes.** The named firms of the package, and synthetic large firms: for every product the enterprises with 250 and more
//! persons that the named ones leave (`firm_sizes.csv`, structural business statistics), with sizes that fall with the rank
//! (`chains.size_exponent`) and a state drawn by the output of the product. All other firms of a cell are its rest; they have no
//! links of their own and behave as the cell.
//!
//! **Links.** Every node buys the share `chains.supplier_share` of each critical input that can be stored from one main supplier, drawn among the nodes
//! that make the product: by the trade share of the supplier's state in the purchases of the buyer's state, and by the size of the
//! supplier within its cell to the power `chains.degree_on_size`. The choice of the rest of a cell means no link. A supplier sells
//! to its customers no more than its share of the sales of its cell to that state. Nodes and links are drawn from the seed of the
//! campaign; they are synthetic, and no open source names the suppliers of Austrian firms.
//!
//! **A failure.** The failed firm is taken out of its cell as a state of its own, its customers out of theirs (`Network::expand`).
//! The customers buy the share of the link from the failed firm; all other buyers buy what is left of its sales, evenly. Every row
//! and column sum of the regional table stays as it is, so nothing changes while nobody is closed. The loop of `shock.rs` then runs
//! on the larger table, and the result is added up to the cells (`Expansion::collapse`): the loss of the firm itself has the cause
//! `FIRM`, the missing deliveries of its customers are named by firm (`Loss::firms`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use super::rules::{ShockRules, Sourced};
use super::shock::{
    Baseline, CAUSES, Disturbance, FIRM, FLOOD, INPUT, Loss, Outage, ShockState, WEEKS,
};
use crate::rng;

/// Rules of the firm network (`[chains]` of `economy2.toml`).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChainRules {
    /// Failures of named firms pass through the network in the campaign.
    pub enabled: Sourced<bool>,
    /// Share of a critical input that a firm buys from its main supplier.
    pub supplier_share: Sourced<f64>,
    /// The size of the synthetic firm of rank `k` of a product is in proportion to `k` to the power minus this.
    pub size_exponent: Sourced<f64>,
    /// Power of the size of a supplier in the chance to be chosen: the number of customers on the size.
    pub degree_on_size: Sourced<f64>,
    /// Most synthetic firms of one product.
    pub firms_per_product: Sourced<usize>,
    /// Largest share of all nodes in the output of a cell.
    pub cell_cap: Sourced<f64>,
    /// Failed firms followed at once; the largest come first, one per product.
    pub firms_at_once: Sourced<usize>,
    /// A failed firm is followed while this share of it is closed.
    pub least_closure: Sourced<f64>,
    /// The customers of a failed firm leave it at `link_change_per_week` and not at the speed of the states.
    pub slow_links: Sourced<bool>,
    /// Share of a link to a supplier that does not deliver that its customer moves to other suppliers in a week.
    pub link_change_per_week: Sourced<f64>,
    /// Every link has a share of its own, drawn from a beta distribution, in place of `supplier_share`.
    pub share_by_link: Sourced<bool>,
    /// The two parameters of that distribution; both at most one.
    pub share_alpha: Sourced<f64>,
    pub share_beta: Sourced<f64>,
    /// The customers of a failed firm in a state are followed in this many groups by the share of their link.
    pub share_classes: Sourced<usize>,
    /// A failed firm is continued (`firms.takeover_share` of the failures) or closed as a whole in the solver, where its
    /// competitors take over what their spare capacity allows ([`liquidated`]); the firm layer books the same case
    /// (`Firms::step_with`). Off: every failed firm closes by `1 - firms.takeover_share`.
    pub capacity_bound: Sourced<bool>,
}

/// A firm of the network.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    /// `state * products + product`.
    pub cell: usize,
    /// Share of the output of its cell.
    pub share: f64,
    /// Index in the named firms of the package; `None`: a synthetic firm.
    pub named: Option<usize>,
}

/// A main supplier of a buyer for one product.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub buyer: u32,
    pub supplier: u32,
    /// Million EUR a year.
    pub meur: f64,
    /// Share of the input that the buyer gets from this supplier.
    pub share: f64,
}

/// The synthetic network of a seed.
#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    pub nodes: Vec<Node>,
    /// By buyer.
    pub links: Vec<Link>,
    /// Links of every supplier.
    sold: Vec<Vec<u32>>,
    share: f64,
    /// Speed at which the customers of a failed firm change suppliers; `None`: that of the states.
    change: Option<f64>,
    /// Groups of customers by the share of their link; one while all links have the same share.
    classes: usize,
    n: usize,
}

/// Failed firms of a campaign: `(node, closed share)`, and the nodes the state of the solver is laid out for.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChainState {
    pub closed: Vec<(usize, f64)>,
    pub key: Vec<usize>,
}

/// The network of the last seed asked for. It is no part of what a model is: it shows nothing when the model is printed or
/// compared, so that filling it does not look like a change of the rules.
#[derive(Default)]
pub struct Cache(Mutex<Option<(u64, Arc<Network>)>>);

impl std::fmt::Debug for Cache {
    fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Ok(())
    }
}

const STREAM: u64 = 0x6368_6169_6e73_3031;

impl Cache {
    pub fn get(&self, seed: u64, make: impl FnOnce() -> Network) -> Arc<Network> {
        let mut slot = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((s, net)) = slot.as_ref()
            && *s == seed
        {
            return net.clone();
        }
        let net = Arc::new(make());
        *slot = Some((seed, net.clone()));
        net
    }
}

/// A failed node in a larger table: its state, its product, and by state of customers `(state, their share, share of the others)`.
type Change = (usize, usize, Vec<(usize, f64, f64)>);

/// Need of every state for every product in a week: inputs of its industries and its final demand, `state * n + product`.
pub(super) fn needs(base: &Baseline) -> Vec<f64> {
    let (n, m) = (base.n, base.m);
    let mut need = base.home.clone();
    for s in 0..m {
        for (j, list) in base.inputs.iter().enumerate() {
            for (i, a, _) in list {
                need[s * n + i] += a * base.output[s * n + j];
            }
        }
    }
    need
}

impl Network {
    /// `named`: cell and share of its cell of every named firm. `sizes`: number of large firms and their share of the turnover
    /// by product.
    pub fn new(
        base: &Baseline,
        named: &[(usize, f64)],
        sizes: &[(usize, f64, f64)],
        rules: &ChainRules,
        seed: u64,
    ) -> Self {
        let (n, m) = (base.n, base.m);
        let mut rng = seed ^ STREAM;
        rng::next_u64(&mut rng);
        let cap = rules.cell_cap.get();
        let mut nodes: Vec<Node> = named
            .iter()
            .enumerate()
            .map(|(k, (cell, share))| Node {
                cell: *cell,
                share: *share,
                named: Some(k),
            })
            .collect();
        let mut held = vec![0.0; n * m];
        nodes.iter().for_each(|x| held[x.cell] += x.share);
        // Synthetic large firms.
        for (product, count, share) in sizes {
            let all: f64 = (0..m).map(|s| base.output[s * n + product]).sum();
            if all <= 0.0 {
                continue;
            }
            let own: Vec<Node> = nodes
                .iter()
                .filter(|x| x.cell % n == *product)
                .copied()
                .collect();
            let own_count = own.len();
            let known: f64 = own
                .iter()
                .map(|x| x.share * base.output[x.cell])
                .sum::<f64>()
                / all;
            let left = (*count as usize)
                .saturating_sub(own.len())
                .min(rules.firms_per_product.get());
            let rest = share - known;
            if left == 0 || rest <= 0.0 {
                continue;
            }
            let rank = |q: usize| ((own_count + q + 1) as f64).powf(-rules.size_exponent.get());
            let total: f64 = (0..left).map(rank).sum();
            for q in 0..left {
                let size = rest * rank(q) / total * all;
                // The state by the output of the product; a full cell passes the firm on to the next.
                let mut at = rng::next_f64(&mut rng) * all;
                let first = (0..m)
                    .position(|s| {
                        at -= base.output[s * n + product];
                        at < 0.0
                    })
                    .unwrap_or(m - 1);
                let place = (0..m).map(|d| (first + d) % m).find(|s| {
                    let x = base.output[s * n + product];
                    x > 0.0 && held[s * n + product] + size / x <= cap
                });
                if let Some(s) = place {
                    let cell = s * n + product;
                    let part = size / base.output[cell];
                    held[cell] += part;
                    nodes.push(Node {
                        cell,
                        share: part,
                        named: None,
                    });
                }
            }
        }
        // Main suppliers.
        let need = needs(base);
        let mut makers: Vec<Vec<u32>> = vec![Vec::new(); n];
        for (k, x) in nodes.iter().enumerate() {
            makers[x.cell % n].push(k as u32);
        }
        let power = rules.degree_on_size.get();
        let weight: Vec<f64> = nodes.iter().map(|x| x.share.powf(power)).collect();
        let mut cell_weight = vec![0.0; n * m];
        for (x, w) in nodes.iter().zip(&weight) {
            cell_weight[x.cell] += w;
        }
        for (c, w) in cell_weight.iter_mut().enumerate() {
            *w += (1.0 - held[c]).max(0.0).powf(power);
        }
        let share = rules.supplier_share.get();
        let by_link = rules.share_by_link.get();
        let shape = (rules.share_alpha.get(), rules.share_beta.get());
        // The shares have a stream of their own: the links of a seed do not depend on the order of the draws.
        let mut draw = seed ^ STREAM.rotate_left(17);
        rng::next_u64(&mut draw);
        // What a supplier can still sell to the buyers of a state, a week.
        let mut free: Vec<f64> = Vec::with_capacity(nodes.len() * m);
        for x in &nodes {
            let (i, r) = (x.cell % n, x.cell / n);
            for s in 0..m {
                free.push(x.share * base.trade[(i * m + r) * m + s] * need[s * n + i]);
            }
        }
        let mut links = Vec::new();
        for (b, buyer) in nodes.iter().enumerate() {
            let (j, s) = (buyer.cell % n, buyer.cell / n);
            for (i, a, critical) in &base.inputs[j] {
                // Electricity and water come over the grid, whoever sells them.
                if !critical || !base.storable[*i] {
                    continue;
                }
                let part = if by_link {
                    beta(&mut draw, shape)
                } else {
                    share
                };
                let want = part * a * buyer.share * base.output[buyer.cell];
                let mut at = rng::next_f64(&mut rng);
                let chosen = makers[*i].iter().find(|k| {
                    let x = &nodes[**k as usize];
                    let t = base.trade[(i * m + x.cell / n) * m + s];
                    at -= t * weight[**k as usize] / cell_weight[x.cell];
                    at < 0.0
                });
                if let Some(k) = chosen
                    && *k as usize != b
                    && want > 0.0
                    && free[*k as usize * m + s] >= want
                {
                    free[*k as usize * m + s] -= want;
                    links.push(Link {
                        buyer: b as u32,
                        supplier: *k,
                        meur: 52.0 * want,
                        share: part,
                    });
                }
            }
        }
        let mut sold = vec![Vec::new(); nodes.len()];
        for (l, link) in links.iter().enumerate() {
            sold[link.supplier as usize].push(l as u32);
        }
        Self {
            nodes,
            links,
            sold,
            share,
            change: rules
                .slow_links
                .get()
                .then(|| rules.link_change_per_week.get()),
            classes: if by_link {
                rules.share_classes.get().max(1)
            } else {
                1
            },
            n,
        }
    }

    /// Customers of a node with a link: `(buyer, million EUR a year)`.
    pub fn sales(&self, node: usize) -> Vec<(usize, f64)> {
        self.sold[node]
            .iter()
            .map(|l| &self.links[*l as usize])
            .map(|l| (l.buyer as usize, l.meur))
            .collect()
    }

    /// Main suppliers of a node: `(supplier, million EUR a year)`.
    pub fn purchases(&self, node: usize) -> Vec<(usize, f64)> {
        let first = self.links.partition_point(|l| (l.buyer as usize) < node);
        self.links[first..]
            .iter()
            .take_while(|l| l.buyer as usize == node)
            .map(|l| (l.supplier as usize, l.meur))
            .collect()
    }

    /// Bytes of the nodes and links.
    pub fn bytes(&self) -> usize {
        self.nodes.len() * size_of::<Node>()
            + self.links.len() * (size_of::<Link>() + size_of::<u32>())
    }

    /// The table with the nodes of `key` and their customers as states of their own. Of several nodes with one product only the
    /// first is taken.
    pub fn expand(&self, base: &Baseline, key: &[usize]) -> Expansion {
        let (n, m) = (base.n, base.m);
        let need = needs(base);
        // Fractions of the cells of the parent that a state holds; the real states keep what is left.
        let mut parent: Vec<usize> = (0..m).collect();
        let mut id: Vec<Option<(usize, Option<usize>)>> = vec![None; m];
        let mut part: Vec<Vec<f64>> = vec![vec![1.0; n]; m];
        let mut taken: BTreeSet<usize> = key.iter().copied().collect();
        let mut customers = Vec::new();
        // Per failed node: its state, product, and by state of the customers `(state of the customers, share, share of the others)`.
        let mut changes: Vec<Change> = Vec::new();
        let mut products = BTreeSet::new();
        let mut nodes = Vec::new();
        let mut change = Vec::new();
        for node in key {
            let x = self.nodes[*node];
            let (i, r) = (x.cell % n, x.cell / n);
            if !products.insert(i) {
                continue;
            }
            let sigma = x.share.min(0.98 * part[r][i]);
            if sigma <= 0.0 || base.output[x.cell] <= 0.0 {
                continue;
            }
            let own = parent.len();
            parent.push(r);
            id.push(Some((*node, None)));
            let mut fractions = vec![0.0; n];
            fractions[i] = sigma;
            part[r][i] -= sigma;
            part.push(fractions);
            let mut shares = Vec::new();
            let mut by_buyer: BTreeMap<usize, f64> = BTreeMap::new();
            for l in &self.sold[*node] {
                let link = &self.links[*l as usize];
                by_buyer.insert(link.buyer as usize, link.share);
            }
            for s in 0..m {
                let sold = sigma * base.trade[(i * m + r) * m + s] * need[s * n + i];
                // By group of the share of the link: fractions of the cells, customers, purchases of the input and the part
                // of them on the links.
                let mut groups: Vec<Group> = (0..self.classes).map(|c| Group::new(n, c)).collect();
                let mut used = vec![0.0; n];
                for (buyer, _) in self.sales(*node) {
                    let b = self.nodes[buyer];
                    if b.cell / n == s && !taken.contains(&buyer) {
                        let j = b.cell % n;
                        let f = b.share.min(0.98 * part[s][j] - used[j]);
                        let a = base.inputs[j]
                            .iter()
                            .find(|x| x.0 == i)
                            .map_or(0.0, |x| x.1);
                        if f > 0.0 {
                            let link = by_buyer.get(&buyer).copied().unwrap_or(self.share);
                            let class =
                                ((link * self.classes as f64) as usize).min(self.classes - 1);
                            let g = &mut groups[class];
                            used[j] += f;
                            g.fractions[j] += f;
                            g.found.push((buyer, j));
                            g.linked += link * a * f * base.output[s * n + j];
                        }
                    }
                }
                for g in &mut groups {
                    g.wanted = base.inputs.iter().enumerate().fold(0.0, |sum, (j, list)| {
                        let a = list.iter().find(|x| x.0 == i).map_or(0.0, |x| x.1);
                        sum + a * g.fractions[j] * base.output[s * n + j]
                    });
                }
                groups.retain(|g| g.wanted > 0.0);
                if groups.is_empty() || sold <= 0.0 {
                    continue;
                }
                // The customers buy the share of their links, or all the firm sells there; the others the rest of its sales.
                let single = groups.len() == 1;
                let all: f64 = groups.iter().map(|g| g.wanted).sum();
                let on_links: f64 = if self.classes == 1 {
                    self.share * all
                } else {
                    groups.iter().map(|g| g.linked).sum()
                };
                let mut bought = 0.0;
                for g in &mut groups {
                    let own = if self.classes == 1 {
                        self.share
                    } else {
                        g.linked / g.wanted
                    };
                    g.share = if single {
                        own.min(sold / g.wanted)
                    } else {
                        own * (sold / on_links).min(1.0)
                    };
                    bought += g.share * g.wanted;
                }
                let others = (sold - bought) / (need[s * n + i] - all).max(1e-12);
                for g in groups {
                    let state = parent.len();
                    parent.push(s);
                    // The first group has the number of the state, as when all links have one share.
                    id.push(Some((*node, Some(s + g.class * m))));
                    for (j, f) in g.fractions.iter().enumerate() {
                        part[s][j] -= f;
                    }
                    part.push(g.fractions);
                    for (buyer, j) in g.found {
                        taken.insert(buyer);
                        customers.push((buyer, state * n + j));
                    }
                    shares.push((state, g.share, others));
                    if let Some(c) = self.change {
                        change.push((i, state, c));
                    }
                }
            }
            changes.push((own, i, shares));
            nodes.push(*node);
        }
        let big = parent.len();
        let cell = |v: &[f64]| -> Vec<f64> {
            (0..big * n)
                .map(|c| part[c / n][c % n] * v[parent[c / n] * n + c % n])
                .collect()
        };
        // Final demand stays with the real states: the buyers of a firm with a link are firms.
        let home = (0..big * n)
            .map(|c| if c / n < m { base.home[c] } else { 0.0 })
            .collect();
        let mut trade = vec![0.0; n * big * big];
        for i in 0..n {
            for o in 0..big {
                for d in 0..big {
                    trade[(i * big + o) * big + d] =
                        base.trade[(i * m + parent[o]) * m + parent[d]] * part[o][i];
                }
            }
        }
        for (own, i, shares) in &changes {
            for d in 0..big {
                let Some((_, _, others)) = shares.iter().find(|x| parent[x.0] == parent[d]) else {
                    continue;
                };
                let old = trade[(i * big + own) * big + d];
                let new = shares.iter().find(|x| x.0 == d).map_or(*others, |x| x.1);
                let scale = (1.0 - new) / (1.0 - old).max(1e-12);
                for o in 0..big {
                    trade[(i * big + o) * big + d] *= scale;
                }
                trade[(i * big + own) * big + d] = new;
            }
        }
        Expansion {
            base: Baseline {
                m: big,
                output: cell(&base.output),
                exports: cell(&base.exports),
                value_added: cell(&base.value_added),
                home,
                trade,
                change,
                ..base.clone()
            },
            real: m,
            parent,
            id,
            nodes,
            customers,
            value_added: base.value_added.clone(),
        }
    }
}

/// Customers of a failed firm in one state with links of about the same share.
#[derive(Clone)]
struct Group {
    class: usize,
    fractions: Vec<f64>,
    found: Vec<(usize, usize)>,
    /// Purchases of the input a week, and the part of them on the links.
    wanted: f64,
    linked: f64,
    share: f64,
}

impl Group {
    fn new(n: usize, class: usize) -> Self {
        Self {
            class,
            fractions: vec![0.0; n],
            found: Vec::new(),
            wanted: 0.0,
            linked: 0.0,
            share: 0.0,
        }
    }
}

/// A draw from the beta distribution with the parameters `shape`, both at most one (Jöhnk 1964).
pub(super) fn beta(rng: &mut u64, shape: (f64, f64)) -> f64 {
    loop {
        let x = rng::next_f64(rng).powf(1.0 / shape.0);
        let y = rng::next_f64(rng).powf(1.0 / shape.1);
        if x + y <= 1.0 && x + y > 0.0 {
            return x / (x + y);
        }
    }
}

/// A regional table with failed firms and their customers as states of their own.
#[derive(Clone, Debug)]
pub struct Expansion {
    pub base: Baseline,
    real: usize,
    parent: Vec<usize>,
    /// `None`: a real state; the failed node, and the state of its customers (plus the states times their group) or `None` for
    /// the firm itself.
    id: Vec<Option<(usize, Option<usize>)>>,
    /// The failed nodes that are states.
    pub nodes: Vec<usize>,
    /// Customers with a link to a failed node, and their cell in the larger table.
    pub customers: Vec<(usize, usize)>,
    value_added: Vec<f64>,
}

impl Expansion {
    fn own(&self, node: usize) -> Option<usize> {
        self.id.iter().position(|x| *x == Some((node, None)))
    }

    /// The disturbance on the larger table; `closed`: `(node, closed share)`.
    pub fn disturb(&self, d: &Disturbance, closed: &[(usize, f64)]) -> Disturbance {
        let n = self.base.n;
        let cells = |v: &[f64]| -> Vec<f64> {
            (0..self.parent.len() * n)
                .map(|c| v[self.parent[c / n] * n + c % n])
                .collect()
        };
        let weeks = |v: &[f64]| -> Vec<f64> {
            if v.is_empty() {
                return Vec::new();
            }
            (0..self.parent.len() * WEEKS)
                .map(|k| {
                    let at = self.parent[k / WEEKS] * WEEKS + k % WEEKS;
                    v.get(at).copied().unwrap_or(1.0)
                })
                .collect()
        };
        let mut flood = cells(&d.flood);
        for (node, share) in closed {
            if let Some(state) = self.own(*node) {
                let c = &mut flood[state * n + self.cell_product(state)];
                *c = 1.0 - (1.0 - *c) * (1.0 - share.clamp(0.0, 1.0));
            }
        }
        Disturbance {
            flood,
            shortage: cells(&d.shortage),
            outage: d.outage.as_ref().map(|o| Outage {
                electricity: weeks(&o.electricity),
                water: weeks(&o.water),
                closed: o.closed.as_ref().map(|c| cells(c)),
            }),
            foreign: d.foreign.clone(),
            transport: d
                .transport
                .as_ref()
                .map(|t| t.split(&self.parent, n, self.real)),
        }
    }

    /// Product of the state of a failed firm.
    fn cell_product(&self, state: usize) -> usize {
        let n = self.base.n;
        (0..n)
            .find(|j| self.base.output[state * n + j] > 0.0)
            .unwrap_or(0)
    }

    /// The loss on the cells of the real states. `d`: the disturbance of the real states, `closed` as in [`Self::disturb`].
    /// `own`: the share of the closed capacity of the failed firms themselves that counts here; the firm layer counts the rest.
    pub fn collapse(
        &self,
        loss: &Loss,
        d: &Disturbance,
        closed: &[(usize, f64)],
        own: f64,
    ) -> Loss {
        let n = self.base.n;
        let mut out = Loss {
            cells: vec![0.0; self.real * n],
            parts: vec![[0.0; CAUSES]; self.real * n],
            ..Loss::default()
        };
        let real = |c: usize| self.parent[c / n] * n + c % n;
        for (c, p) in loss.parts.iter().enumerate() {
            let mut p = *p;
            // The closed capacity of a failed firm: its part beside a flood of its cell.
            if let Some(Some((node, None))) = self.id.get(c / n)
                && let Some((_, share)) = closed.iter().find(|x| x.0 == *node)
            {
                let flood = d.flood[real(c)];
                let firm = p[FLOOD] * share / (share + flood).max(1e-12);
                p[FLOOD] -= firm;
                p[FIRM] += own * firm;
            }
            out.parts[real(c)]
                .iter_mut()
                .zip(p)
                .for_each(|(a, b)| *a += b);
        }
        for ((c, s), x) in &loss.links {
            *out.links.entry((real(*c), real(*s))).or_default() += x;
            if let Some(Some((node, None))) = self.id.get(s / n) {
                *out.firms.entry((real(*c), *node)).or_default() += x;
            }
        }
        for ((c, i), x) in &loss.imports {
            *out.imports.entry((real(*c), *i)).or_default() += x;
        }
        for (buyer, cell) in &self.customers {
            out.customers.insert(*buyer, loss.cells[*cell]);
        }
        for (c, p) in out.parts.iter().enumerate() {
            let season = self.value_added[c] * WEEKS as f64;
            let sum: f64 = p.iter().sum();
            out.cells[c] = if season > 0.0 { sum / season } else { 0.0 };
            out.total_meur += sum;
            out.direct_meur += p[..INPUT].iter().sum::<f64>() + p[FIRM];
        }
        out
    }

    /// The state of the solver of another layout (`old`; `None`: the real states alone) on this one: stocks and activity of a new
    /// state are those of its parent; the trade shares start from the table.
    pub fn remap(&self, old: Option<&Expansion>, s: &ShockState, rules: &ShockRules) -> ShockState {
        let mut out = self.base.undisturbed(rules);
        let (n, new) = (self.base.n, self.parent.len());
        let from: Vec<usize> = (0..new)
            .map(|k| {
                old.and_then(|o| self.id[k].and_then(|x| o.id.iter().position(|y| *y == Some(x))))
                    .unwrap_or(self.parent[k])
            })
            .collect();
        let was = old.map_or(self.real, |o| o.parent.len());
        let copy = |to: &mut Vec<f64>, v: &[f64]| {
            let block = v.len() / was;
            *to = from
                .iter()
                .flat_map(|k| v[k * block..(k + 1) * block].iter().copied())
                .collect();
        };
        copy(&mut out.store, &s.store);
        copy(&mut out.activity, &s.activity);
        if !s.imported.is_empty() {
            copy(&mut out.imported, &s.imported);
        }
        debug_assert_eq!(out.activity.len(), new * n);
        out.direct_meur = s.direct_meur;
        out.total_meur = s.total_meur;
        out
    }
}

impl ChainState {
    /// The nodes to follow: the largest closures, one per product.
    fn wanted(&self, net: &Network, base: &Baseline, most: usize) -> Vec<usize> {
        let mut list: Vec<(f64, usize)> = self
            .closed
            .iter()
            .map(|(node, share)| {
                let x = net.nodes[*node];
                (share * x.share * base.output[x.cell], *node)
            })
            .collect();
        list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut products = BTreeSet::new();
        let mut key: Vec<usize> = list
            .iter()
            .filter(|(_, node)| products.insert(net.nodes[*node].cell % net.n))
            .take(most)
            .map(|x| x.1)
            .collect();
        key.sort_unstable();
        key
    }

    /// One season of the solver with the failed firms of the campaign. Without any it is `Baseline::season`. The firm layer
    /// counts the closed capacity of the firms themselves.
    pub fn season(
        &mut self,
        net: &Network,
        base: &Baseline,
        state: &mut Option<ShockState>,
        d: &Disturbance,
        rules: &ShockRules,
        most: usize,
    ) -> Loss {
        self.season_with(net, base, state, d, rules, most, 0.0)
    }

    /// [`Self::season`] with the share `own` of the closed capacity of the failed firms counted here, for a measurement of
    /// what a failure costs the country with the firm itself (example `economy2_chains`).
    #[allow(clippy::too_many_arguments)]
    pub fn season_with(
        &mut self,
        net: &Network,
        base: &Baseline,
        state: &mut Option<ShockState>,
        d: &Disturbance,
        rules: &ShockRules,
        most: usize,
        own: f64,
    ) -> Loss {
        let key = self.wanted(net, base, most);
        if key.is_empty() && self.key.is_empty() {
            return base.season(state, d, rules);
        }
        let now = net.expand(base, &key);
        if key != self.key {
            let old = net.expand(base, &self.key);
            *state = state.as_ref().map(|s| now.remap(Some(&old), s, rules));
            self.key.clone_from(&key);
        }
        if key.is_empty() {
            return base.season(state, d, rules);
        }
        let closed: Vec<(usize, f64)> = self
            .closed
            .iter()
            .filter(|x| key.contains(&x.0))
            .copied()
            .collect();
        let loss = now.base.season(state, &now.disturb(d, &closed), rules);
        now.collapse(&loss, d, &closed, own)
    }

    /// After the firm layer of the season: new failures close `lost` of a firm, and what is closed opens by `recovery`.
    pub fn step(&mut self, failed: &[usize], lost: f64, recovery: f64, least: f64) {
        for x in &mut self.closed {
            x.1 *= 1.0 - recovery;
        }
        for node in failed {
            match self.closed.iter_mut().find(|x| x.0 == *node) {
                Some(x) => x.1 = x.1.max(lost),
                None => self.closed.push((*node, lost)),
            }
        }
        self.closed.retain(|x| x.1 >= least);
    }
}

/// With `chains.capacity_bound`: whether the failed firm `node` of `generation` is closed as a whole (`share` of the failures)
/// or continued. The same for the whole campaign, and no stream of the state moves.
pub fn liquidated(seed: u64, node: usize, generation: u16, share: f64) -> bool {
    let mut draw =
        seed ^ STREAM.rotate_left(41) ^ (node as u64).rotate_left(24) ^ u64::from(generation);
    rng::next_u64(&mut draw);
    rng::next_f64(&mut draw) < share
}

/// What the closure of the share `share` of one firm for a season costs, over `seasons`: the loss by season on the real cells with the firm's own
/// closed capacity, and the share of its output that every customer with a link loses in the first season.
pub fn failure(
    net: &Network,
    base: &Baseline,
    rules: &ShockRules,
    node: usize,
    share: f64,
    seasons: usize,
) -> (Vec<Loss>, BTreeMap<usize, f64>) {
    let e = net.expand(base, &[node]);
    let calm = Disturbance::flood(vec![0.0; base.n * base.m]);
    let mut state = None;
    let mut customers = BTreeMap::new();
    let losses = (0..seasons)
        .map(|k| {
            let closed = [(node, if k == 0 { share } else { 0.0 })];
            let loss = e.base.season(&mut state, &e.disturb(&calm, &closed), rules);
            if k == 0 {
                for (buyer, cell) in &e.customers {
                    customers.insert(*buyer, loss.cells[*cell]);
                }
            }
            e.collapse(&loss, &calm, &closed, 1.0)
        })
        .collect();
    (losses, customers)
}
