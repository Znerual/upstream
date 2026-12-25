//! Corridor graph and the choice of routes.
//!
//! **Cost.** A link costs per tonne: km, hours, climb and toll of the vehicle over its load, and the time of the goods ([`Vehicle`]).
//!
//! **Choice.** Multinomial probit by simulation (Sheffi 1985, Urban Transportation Networks, chapter 11): in each of `draws` draws
//! the cost of every link is multiplied by `exp(s z - s^2 / 2)` with a standard normal `z` of the link and the draw, and every pair takes
//! its cheapest route (Dijkstra 1959). A pair spreads over the draws in equal parts. The draws belong to the links and not to the pairs, so overlapping
//! routes are correlated, and they stay the same when a link closes.
//!
//! Links are used in both directions at the same cost.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use upstream_sim::weather::numeric::norm_inv;

use super::super::csv::Csv;
use super::rules::{TransportRules, Vehicle};
use crate::rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    Road,
    Rail,
    Water,
}

/// A mode and who uses it: lorries in transit are kept off some roads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    Road,
    RoadTransit,
    Rail,
    Water,
}

impl Layer {
    pub const ALL: [Self; 4] = [Self::Road, Self::RoadTransit, Self::Rail, Self::Water];

    pub fn id(self) -> &'static str {
        match self {
            Self::Road => "road",
            Self::RoadTransit => "road_transit",
            Self::Rail => "rail",
            Self::Water => "water",
        }
    }

    pub fn parse(id: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|l| l.id() == id)
            .ok_or(format!("unknown layer {id:?}"))
    }

    pub fn mode(self) -> Mode {
        match self {
            Self::Road | Self::RoadTransit => Mode::Road,
            Self::Rail => Mode::Rail,
            Self::Water => Mode::Water,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    /// Proper name for the player; the id where the table has none.
    pub name: String,
    /// Code of the state; 0 for a junction, a border point or a place abroad.
    pub state: u32,
    pub country: String,
    pub lon: f64,
    pub lat: f64,
}

/// Who may use a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    All,
    /// Not open to lorries in transit.
    NoTransit,
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub id: String,
    pub mode: Mode,
    pub a: usize,
    pub b: usize,
    pub km: f64,
    /// EUR per tonne.
    pub cost: f64,
    /// Part of the cost that grows with the hours on the way, EUR per tonne.
    pub time_cost: f64,
    pub abroad: bool,
    pub access: Access,
    /// Return period of the flood that the line withstands, years.
    pub protection_years: f64,
    /// Snow can close it.
    pub avalanche: bool,
}

/// Tonnes between two nodes. For transit the whole trade of the pair on this mode, also the part that goes around the country.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flow {
    pub layer: Layer,
    /// Group of goods (NST 2007); 0: not known.
    pub group: u8,
    pub from: usize,
    pub to: usize,
    /// Thousand t a year.
    pub kt: f64,
}

/// Set of links.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkSet([u64; LinkSet::WORDS]);

impl LinkSet {
    const WORDS: usize = 8;
    /// Links that a set can hold.
    pub const MOST: usize = 64 * Self::WORDS;

    pub fn of(links: &[usize]) -> Self {
        let mut s = Self::default();
        links.iter().for_each(|l| s.insert(*l));
        s
    }

    pub fn insert(&mut self, link: usize) {
        self.0[link / 64] |= 1 << (link % 64);
    }

    pub fn contains(&self, link: usize) -> bool {
        self.0[link / 64] >> (link % 64) & 1 == 1
    }

    pub fn meets(&self, other: &Self) -> bool {
        self.0.iter().zip(&other.0).any(|(a, b)| a & b != 0)
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|w| *w == 0)
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        (0..Self::MOST).filter(|l| self.contains(*l))
    }

    /// Number of links in one of the sets and not in the other.
    pub fn difference(&self, other: &Self) -> u32 {
        self.0
            .iter()
            .zip(&other.0)
            .map(|(a, b)| (a ^ b).count_ones())
            .sum()
    }
}

/// Neighbours of the nodes in one layer: `(node, link)` from `start[n]` to `start[n + 1]`.
#[derive(Clone, Debug, Default)]
struct Neighbours {
    start: Vec<u32>,
    list: Vec<(u16, u16)>,
}

#[derive(Clone, Debug)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub draws: usize,
    /// Factor on the cost of every link by draw, `draw * links + link`.
    factor: Vec<f64>,
    neighbours: [Neighbours; 4],
}

/// No link: the origin itself, or a node that is not reached.
pub const NONE: u16 = u16::MAX;

/// Cheapest routes from one node in one draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// EUR per tonne to every node; infinite where no route leads.
    pub cost: Vec<f64>,
    /// Last link of the route to every node.
    pub last: Vec<u16>,
    /// The nodes that are reached with the nodes before them, nearest first and without the origin.
    order: Vec<(u16, u16)>,
}

/// Work space of [`Graph::tree`] and [`Graph::repair`], kept between calls.
#[derive(Default)]
pub struct Heap {
    queue: BinaryHeap<Reverse<(u64, u16)>>,
    /// Nodes whose route in the tree uses a closed link.
    lost: Vec<bool>,
    /// New costs of these nodes.
    cost: Vec<f64>,
}

impl Heap {
    /// After [`Graph::repair`]: the cost of the new route to a node, if its old one was lost; infinite without a route.
    pub fn new_cost(&self, node: usize) -> Option<f64> {
        self.lost[node].then(|| self.cost[node])
    }
}

/// Standard normal numbers of a link by draw, from the seed and the name: a new link changes no other. One number falls into each of
/// `draws` parts of equal chance, in a random order (Latin hypercube, McKay, Beckman and Conover 1979, Technometrics 21), which
/// needs fewer draws than independent numbers.
fn normals(seed: u64, link: &str, draws: usize) -> Vec<f64> {
    // FNV-1a.
    let hash = link.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
    });
    let mut state = seed ^ hash;
    let mut order: Vec<(u64, usize)> = (0..draws).map(|k| (rng::next_u64(&mut state), k)).collect();
    order.sort_unstable();
    order
        .iter()
        .map(|(_, part)| norm_inv((*part as f64 + rng::next_f64(&mut state)) / draws as f64))
        .collect()
}

impl Graph {
    pub fn new(nodes: Vec<Node>, links: Vec<Link>, rules: &TransportRules) -> Result<Self, String> {
        if links.len() > LinkSet::MOST || nodes.len() >= usize::from(NONE) {
            return Err(format!(
                "transport: {} links and {} nodes are too many",
                links.len(),
                nodes.len()
            ));
        }
        if let Some(l) = links.iter().find(|l| !(l.cost > 0.0 && l.cost.is_finite())) {
            return Err(format!("transport: link {} has the cost {}", l.id, l.cost));
        }
        let draws = rules.routes.draws.value;
        let mut z = vec![0.0; draws * links.len()];
        for (i, l) in links.iter().enumerate() {
            for (k, x) in normals(rules.routes.seed.value, &l.id, draws)
                .into_iter()
                .enumerate()
            {
                z[k * links.len() + i] = x;
            }
        }
        let neighbours = Layer::ALL.map(|layer| {
            let open = |l: &Link| {
                l.mode == layer.mode()
                    && match l.access {
                        Access::All => true,
                        Access::NoTransit => layer != Layer::RoadTransit,
                        Access::None => false,
                    }
            };
            let mut n = Neighbours::default();
            for node in 0..nodes.len() {
                n.start.push(n.list.len() as u32);
                for (i, l) in links.iter().enumerate().filter(|(_, l)| open(l)) {
                    if l.a == node {
                        n.list.push((l.b as u16, i as u16));
                    } else if l.b == node {
                        n.list.push((l.a as u16, i as u16));
                    }
                }
            }
            n.start.push(n.list.len() as u32);
            n
        });
        let mut graph = Self {
            nodes,
            links,
            draws: 0,
            factor: Vec::new(),
            neighbours,
        };
        graph.set_draws(&z, rules.routes.spread.value);
        Ok(graph)
    }

    /// Replaces the random numbers: `z[draw * links + link]`, standard normal.
    pub fn set_draws(&mut self, z: &[f64], spread: f64) {
        self.draws = z.len() / self.links.len().max(1);
        self.factor = z
            .iter()
            .map(|z| (spread * z - spread * spread / 2.0).exp())
            .collect();
    }

    /// Makes the random term of all links smaller: spread `part * spread` with the same random numbers.
    pub(super) fn narrow(&mut self, part: f64, spread: f64) {
        for f in &mut self.factor {
            let z = (f.ln() + spread * spread / 2.0) / spread;
            let s = part * spread;
            *f = (s * z - s * s / 2.0).exp();
        }
    }

    pub fn parse(nodes: &str, links: &str, rules: &TransportRules) -> Result<Self, String> {
        let t = Csv::parse("nodes.csv", nodes)?;
        let (id, country) = (t.column("node")?, t.column("country")?);
        let (lon, lat, state) = (t.numbers("lon")?, t.numbers("lat")?, t.numbers("state")?);
        let name = t.column("name").unwrap_or(id);
        let nodes: Vec<Node> = (0..t.len())
            .map(|r| Node {
                id: t.text(r, id).into(),
                name: t.text(r, name).into(),
                state: state[r] as u32,
                country: t.text(r, country).into(),
                lon: lon[r],
                lat: lat[r],
            })
            .collect();
        let t = Csv::parse("links.csv", links)?;
        let (id, mode, from, to, access) = (
            t.column("link")?,
            t.column("mode")?,
            t.column("from")?,
            t.column("to")?,
            t.column("access")?,
        );
        let [km, hours, toll, climb, extra, abroad, years, avalanche] = [
            "km",
            "hours",
            "toll_eur",
            "climb_m",
            "extra_eur_t",
            "abroad",
            "protection_years",
            "avalanche",
        ]
        .map(|c| t.numbers(c));
        let (km, hours, toll, climb, extra) = (km?, hours?, toll?, climb?, extra?);
        let (abroad, years, avalanche) = (abroad?, years?, avalanche?);
        let node = |name: &str| {
            nodes
                .iter()
                .position(|n| n.id == name)
                .ok_or(format!("links.csv: unknown node {name}"))
        };
        let links = (0..t.len())
            .map(|r| {
                let (mode, vehicle): (Mode, &Vehicle) = match t.text(r, mode) {
                    "road" => (Mode::Road, &rules.cost.road),
                    "rail" => (Mode::Rail, &rules.cost.rail),
                    "water" => (Mode::Water, &rules.cost.water),
                    other => return Err(format!("links.csv: unknown mode {other}")),
                };
                Ok(Link {
                    id: t.text(r, id).into(),
                    mode,
                    a: node(t.text(r, from))?,
                    b: node(t.text(r, to))?,
                    km: km[r],
                    time_cost: vehicle.per_tonne(0.0, hours[r], 0.0, 0.0),
                    cost: vehicle.per_tonne(km[r], hours[r], climb[r], toll[r]) + extra[r],
                    abroad: abroad[r] > 0.0,
                    access: match t.text(r, access) {
                        "all" => Access::All,
                        "no_transit" => Access::NoTransit,
                        "none" => Access::None,
                        other => return Err(format!("links.csv: unknown access {other}")),
                    },
                    protection_years: years[r],
                    avalanche: avalanche[r] > 0.0,
                })
            })
            .collect::<Result<Vec<Link>, String>>()?;
        Self::new(nodes, links, rules)
    }

    pub fn node(&self, id: &str) -> Result<usize, String> {
        self.nodes
            .iter()
            .position(|n| n.id == id)
            .ok_or(format!("unknown node {id}"))
    }

    pub fn link(&self, id: &str) -> Result<usize, String> {
        self.links
            .iter()
            .position(|l| l.id == id)
            .ok_or(format!("unknown link {id}"))
    }

    /// The end of a link that is not `node`.
    pub fn other_end(&self, link: usize, node: usize) -> usize {
        let l = &self.links[link];
        if l.a == node { l.b } else { l.a }
    }

    /// Cheapest routes from `source` in a draw, without the links in `closed`.
    pub fn tree(
        &self,
        layer: Layer,
        draw: usize,
        source: usize,
        closed: &LinkSet,
        heap: &mut Heap,
    ) -> Tree {
        let n = self.nodes.len();
        let factor = &self.factor[draw * self.links.len()..][..self.links.len()];
        let near = &self.neighbours[layer as usize];
        let mut t = Tree {
            cost: vec![f64::INFINITY; n],
            last: vec![NONE; n],
            order: Vec::with_capacity(n),
        };
        t.cost[source] = 0.0;
        heap.queue.clear();
        // Costs are positive and finite, so the order of their bits is that of the numbers.
        heap.queue.push(Reverse((0, source as u16)));
        while let Some(Reverse((bits, node))) = heap.queue.pop() {
            let (at, cost) = (usize::from(node), f64::from_bits(bits));
            if cost > t.cost[at] {
                continue;
            }
            if at != source {
                let before = self.other_end(usize::from(t.last[at]), at);
                t.order.push((node, before as u16));
            }
            for (to, link) in &near.list[near.start[at] as usize..near.start[at + 1] as usize] {
                let l = usize::from(*link);
                let x = cost + self.links[l].cost * factor[l];
                if x < t.cost[usize::from(*to)] && !closed.contains(l) {
                    t.cost[usize::from(*to)] = x;
                    t.last[usize::from(*to)] = *link;
                    heap.queue.push(Reverse((x.to_bits(), *to)));
                }
            }
        }
        t
    }

    /// The cheapest costs from the origin of a tree without closed links, once those in `closed` are taken out. Only the nodes whose route uses
    /// one of them are searched again, from their neighbours that kept their route (the deletion case of Ramalingam and
    /// Reps 1996, "An incremental algorithm for a generalization of the shortest-path problem", Journal of Algorithms 21). `heap` holds
    /// the result ([`Heap::new_cost`]), equal to that of [`Self::tree`] with the same `closed`.
    pub fn repair(
        &self,
        layer: Layer,
        draw: usize,
        tree: &Tree,
        closed: &LinkSet,
        heap: &mut Heap,
    ) {
        let factor = &self.factor[draw * self.links.len()..][..self.links.len()];
        let near = &self.neighbours[layer as usize];
        let list = |n: usize| &near.list[near.start[n] as usize..near.start[n + 1] as usize];
        heap.lost.clear();
        heap.lost.resize(self.nodes.len(), false);
        heap.cost.clear();
        heap.cost.resize(self.nodes.len(), f64::INFINITY);
        heap.queue.clear();
        for (node, before) in &tree.order {
            let at = usize::from(*node);
            heap.lost[at] =
                heap.lost[usize::from(*before)] || closed.contains(usize::from(tree.last[at]));
        }
        for (node, _) in &tree.order {
            let at = usize::from(*node);
            if !heap.lost[at] {
                continue;
            }
            let mut best = f64::INFINITY;
            for (from, link) in list(at) {
                let (from, l) = (usize::from(*from), usize::from(*link));
                if !heap.lost[from] && !closed.contains(l) {
                    best = best.min(tree.cost[from] + self.links[l].cost * factor[l]);
                }
            }
            if best.is_finite() {
                heap.cost[at] = best;
                heap.queue.push(Reverse((best.to_bits(), *node)));
            }
        }
        while let Some(Reverse((bits, node))) = heap.queue.pop() {
            let (at, cost) = (usize::from(node), f64::from_bits(bits));
            if cost > heap.cost[at] {
                continue;
            }
            for (to, link) in list(at) {
                let (t, l) = (usize::from(*to), usize::from(*link));
                if heap.lost[t] {
                    let x = cost + self.links[l].cost * factor[l];
                    if x < heap.cost[t] && !closed.contains(l) {
                        heap.cost[t] = x;
                        heap.queue.push(Reverse((x.to_bits(), *to)));
                    }
                }
            }
        }
    }

    /// Links of the route of a tree to `node`, from its end to its origin.
    pub fn route<'a>(&'a self, tree: &'a Tree, node: usize) -> impl Iterator<Item = usize> + 'a {
        let mut at = node;
        std::iter::from_fn(move || {
            let link = tree.last[at];
            (link != NONE).then(|| {
                at = self.other_end(usize::from(link), at);
                usize::from(link)
            })
        })
    }

    /// Mean km and the share of the draws with a link at home, for all pairs of nodes (`from * nodes + to`). Pairs without a route
    /// have an infinite distance.
    pub fn pairs(&self, layer: Layer) -> (Vec<f64>, Vec<f64>) {
        let n = self.nodes.len();
        let (mut km, mut home) = (vec![0.0; n * n], vec![0.0; n * n]);
        let mut heap = Heap::default();
        let part = 1.0 / self.draws as f64;
        for draw in 0..self.draws {
            for s in 0..n {
                let t = self.tree(layer, draw, s, &LinkSet::default(), &mut heap);
                for v in (0..n).filter(|v| *v != s) {
                    if t.last[v] == NONE {
                        km[s * n + v] = f64::INFINITY;
                        continue;
                    }
                    let mut at_home = false;
                    for l in self.route(&t, v) {
                        km[s * n + v] += self.links[l].km * part;
                        at_home |= !self.links[l].abroad;
                    }
                    home[s * n + v] += if at_home { part } else { 0.0 };
                }
            }
        }
        (km, home)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::rules;
    use super::*;

    /// A square with a diagonal by road and a railway along two sides; costs as given.
    ///
    /// `0 -1- 1 -1- 3`, `0 -1.5- 2 -1.5- 3`, diagonal `0 -5- 3`; `4` is reached by `3 -1- 4` alone. Railway `0 -1- 1 -1- 3`.
    pub(crate) fn square(spread: f64, draws: usize) -> Graph {
        let mut r = rules::parse(rules::tests::TEXT).unwrap();
        r.routes.spread.value = spread;
        r.routes.draws.value = draws;
        let nodes = (0..5)
            .map(|i| Node {
                id: format!("N{i}"),
                name: format!("Town {i}"),
                state: if i < 4 { i + 1 } else { 0 },
                country: "XX".into(),
                lon: 0.0,
                lat: 0.0,
            })
            .collect();
        let link = |id: &str, mode, a, b, cost, access| Link {
            id: id.into(),
            mode,
            a,
            b,
            km: 10.0 * cost,
            cost,
            time_cost: 0.5 * cost,
            abroad: false,
            access,
            protection_years: 100.0,
            avalanche: true,
        };
        let links = vec![
            link("road:N0-N1", Mode::Road, 0, 1, 1.0, Access::NoTransit),
            link("road:N1-N3", Mode::Road, 1, 3, 1.0, Access::All),
            link("road:N0-N2", Mode::Road, 0, 2, 1.5, Access::All),
            link("road:N2-N3", Mode::Road, 2, 3, 1.5, Access::All),
            link("road:N0-N3", Mode::Road, 0, 3, 5.0, Access::All),
            link("road:N3-N4", Mode::Road, 3, 4, 1.0, Access::All),
            link("rail:N0-N1", Mode::Rail, 0, 1, 1.0, Access::All),
            link("rail:N1-N3", Mode::Rail, 1, 3, 1.0, Access::All),
        ];
        Graph::new(nodes, links, &r).unwrap()
    }

    #[test]
    fn the_cheapest_route_avoids_closed_links_and_bans() {
        let g = square(0.0, 1);
        let mut heap = Heap::default();
        let mut cost = |layer, closed: &[usize]| {
            let t = g.tree(layer, 0, 0, &LinkSet::of(closed), &mut heap);
            (t.cost[4], g.route(&t, 4).collect::<Vec<_>>())
        };
        assert_eq!(cost(Layer::Road, &[]), (3.0, vec![5, 1, 0]));
        assert_eq!(cost(Layer::RoadTransit, &[]), (4.0, vec![5, 3, 2]));
        assert_eq!(cost(Layer::Road, &[1]), (4.0, vec![5, 3, 2]));
        assert_eq!(cost(Layer::Road, &[1, 3]), (6.0, vec![5, 4]));
        assert_eq!(cost(Layer::Road, &[5]).0, f64::INFINITY);
        assert_eq!(cost(Layer::Rail, &[]).0, f64::INFINITY);
    }

    #[test]
    fn the_random_term_has_mean_one_and_belongs_to_the_link() {
        let g = square(0.15, 4000);
        let links = g.links.len();
        for l in 0..links {
            let x: Vec<f64> = (0..g.draws).map(|k| g.factor[k * links + l]).collect();
            let mean = x.iter().sum::<f64>() / x.len() as f64;
            let var = x.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / x.len() as f64;
            assert!((mean - 1.0).abs() < 0.01, "{mean}");
            // Lognormal with mean one: variance exp(s^2) - 1.
            assert!(
                (var - (0.15_f64.powi(2).exp() - 1.0)).abs() < 0.002,
                "{var}"
            );
        }
        let mut names: Vec<f64> = (0..links).map(|l| g.factor[l]).collect();
        names.dedup();
        assert_eq!(names.len(), links);
    }

    #[test]
    fn more_spread_uses_more_routes() {
        let used = |spread| {
            let g = square(spread, 200);
            let mut heap = Heap::default();
            (0..200)
                .filter(|k| {
                    let t = g.tree(Layer::Road, *k, 0, &LinkSet::default(), &mut heap);
                    g.route(&t, 3).any(|l| l == 2)
                })
                .count()
        };
        assert_eq!(used(0.0), 0);
        assert!(used(0.3) > 0 && used(0.3) < used(0.9));
    }

    #[test]
    fn distances_are_symmetric() {
        let g = square(0.2, 50);
        let (km, home) = g.pairs(Layer::Road);
        let n = g.nodes.len();
        for a in 0..n {
            for b in 0..n {
                assert!((km[a * n + b] - km[b * n + a]).abs() < 1e-9);
                assert!(a == b || (home[a * n + b] - 1.0).abs() < 1e-9);
            }
        }
        assert!(g.pairs(Layer::Rail).0[4].is_infinite());
    }

    #[test]
    fn sets_of_links() {
        let (a, b) = (LinkSet::of(&[0, 63, 64, 500]), LinkSet::of(&[64]));
        assert_eq!(a.iter().collect::<Vec<_>>(), [0, 63, 64, 500]);
        assert!(a.meets(&b) && !b.meets(&LinkSet::of(&[1])) && LinkSet::default().is_empty());
        assert_eq!(a.difference(&b), 3);
    }
}
