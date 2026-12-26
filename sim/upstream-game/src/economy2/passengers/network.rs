//! Lines of the passenger travel, their use, and routes on them.
//!
//! The tables bring the load of the base year: counted where a station stands, else from the matrix. The model changes it.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use super::super::csv::Csv;
use super::super::transport::graph::Graph;
use super::rules::SupplyRules;

pub const ROAD: usize = 0;
pub const RAIL: usize = 1;

/// Class for condition and cost: railway, motorway and expressway, other road.
pub const CLASS_RAIL: usize = 0;
pub const CLASS_MAIN: usize = 1;
pub const CLASS_OTHER: usize = 2;

/// Shares of the train paths above which the delay no longer grows.
const MOST_USE: f64 = 0.95;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: String,
    /// [`ROAD`] or [`RAIL`].
    pub mode: usize,
    pub a: usize,
    pub b: usize,
    pub km: f64,
    /// Time in the base year, with its load.
    pub hours: f64,
    /// Light vehicles a day in both directions, or passenger trains a day and direction.
    pub own: f64,
    /// Lorries a day, or goods trains a day and direction.
    pub heavy: f64,
    /// `heavy` and, for roads, `own` come from a count.
    pub counted: bool,
    /// Cars a day in both directions, or train paths a day and direction.
    pub capacity: f64,
    pub class: usize,
    pub abroad: bool,
    pub tunnel_km: f64,
    /// Year and season (0 winter) from which it is open; `None`: always.
    pub opens: Option<(i32, u32)>,
    /// The link of the freight graph, if it has one.
    pub link: Option<usize>,
}

impl Line {
    pub fn open(&self, year: i32, season: u32) -> bool {
        self.opens.is_none_or(|o| o <= (year, season))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    pub nodes: usize,
    pub lines: Vec<Line>,
    /// By node: the other end and the line, for each mode.
    next: [Vec<Vec<(usize, usize)>>; 2],
}

/// Fastest ways from one node.
struct Tree {
    hours: Vec<f64>,
    last: Vec<usize>,
}

/// Ways of the pairs in one mode.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ways {
    /// Hours and km by pair; infinite without a way.
    pub hours: Vec<f64>,
    pub km: Vec<f64>,
    /// Lines of pair `p`: `lines[start[p]..start[p + 1]]`.
    start: Vec<usize>,
    lines: Vec<u16>,
}

impl Ways {
    pub fn lines(&self, pair: usize) -> &[u16] {
        &self.lines[self.start[pair]..self.start[pair + 1]]
    }

    /// Hours of the same ways with other times of the lines.
    pub fn timed(&self, pair: usize, hours: &[f64]) -> f64 {
        if self.hours[pair].is_finite() {
            self.lines(pair)
                .iter()
                .map(|l| hours[usize::from(*l)])
                .sum()
        } else {
            f64::INFINITY
        }
    }
}

impl Network {
    pub fn parse(graph: &Graph, links: &str, openings: &str) -> Result<Self, String> {
        let t = Csv::parse("passengers/links.csv", links)?;
        let (id, mode, from, to, kind) = (
            t.column("link")?,
            t.column("mode")?,
            t.column("from")?,
            t.column("to")?,
            t.column("kind")?,
        );
        let [km, hours, own, heavy, capacity, abroad, tunnel, main] = [
            "km",
            "hours",
            "own",
            "heavy",
            "capacity",
            "abroad",
            "tunnel_km",
            "main",
        ]
        .map(|c| t.numbers(c));
        let (km, hours, own, heavy) = (km?, hours?, own?, heavy?);
        let (capacity, abroad, tunnel, main) = (capacity?, abroad?, tunnel?, main?);
        let mut lines = Vec::with_capacity(t.len());
        for r in 0..t.len() {
            let mode = match t.text(r, mode) {
                "road" => ROAD,
                "rail" => RAIL,
                other => return Err(format!("passengers/links.csv: unknown mode {other:?}")),
            };
            lines.push(Line {
                id: t.text(r, id).into(),
                mode,
                a: graph.node(t.text(r, from))?,
                b: graph.node(t.text(r, to))?,
                km: km[r],
                hours: hours[r],
                own: own[r],
                heavy: heavy[r],
                counted: t.text(r, kind) == "count",
                capacity: capacity[r],
                class: match (mode, main[r] > 0.0) {
                    (RAIL, _) => CLASS_RAIL,
                    (_, true) => CLASS_MAIN,
                    _ => CLASS_OTHER,
                },
                abroad: abroad[r] > 0.0,
                tunnel_km: tunnel[r],
                opens: None,
                link: Some(graph.link(t.text(r, id))?),
            });
        }
        let t = Csv::parse("passengers/openings.csv", openings)?;
        let (id, from, to) = (t.column("link")?, t.column("from")?, t.column("to")?);
        let [km, hours, trains, capacity, tunnel, year, season] = [
            "km",
            "hours",
            "trains",
            "capacity",
            "tunnel_km",
            "year",
            "season",
        ]
        .map(|c| t.column(c));
        let (km, hours, trains, capacity) = (km?, hours?, trains?, capacity?);
        let (tunnel, year, season) = (tunnel?, year?, season?);
        for r in 0..t.len() {
            let opens = Some((t.number(r, year)? as i32, t.number(r, season)? as u32));
            if let Some(l) = lines.iter_mut().find(|l| l.id == t.text(r, id)) {
                l.opens = opens;
                continue;
            }
            lines.push(Line {
                id: t.text(r, id).into(),
                mode: RAIL,
                a: graph.node(t.text(r, from))?,
                b: graph.node(t.text(r, to))?,
                km: t.number(r, km)?,
                hours: t.number(r, hours)?,
                own: t.number(r, trains)?,
                heavy: 0.0,
                counted: false,
                capacity: t.number(r, capacity)?,
                class: CLASS_RAIL,
                abroad: false,
                tunnel_km: t.number(r, tunnel)?,
                opens,
                link: None,
            });
        }
        Self::new(graph.nodes.len(), lines)
    }

    pub fn new(nodes: usize, lines: Vec<Line>) -> Result<Self, String> {
        if lines.len() >= usize::from(u16::MAX) {
            return Err("passengers: too many lines".into());
        }
        let bad = |l: &&Line| !(l.hours > 0.0 && l.km > 0.0 && l.capacity > 0.0 && l.own >= 0.0);
        if let Some(l) = lines.iter().find(bad) {
            return Err(format!("passengers: line {} has bad numbers", l.id));
        }
        let mut next = [vec![Vec::new(); nodes], vec![Vec::new(); nodes]];
        for (i, l) in lines.iter().enumerate() {
            next[l.mode][l.a].push((l.b, i));
            next[l.mode][l.b].push((l.a, i));
        }
        Ok(Self { nodes, lines, next })
    }

    fn tree(&self, mode: usize, source: usize, hours: &[f64], open: &[bool]) -> Tree {
        let mut t = Tree {
            hours: vec![f64::INFINITY; self.nodes],
            last: vec![usize::MAX; self.nodes],
        };
        t.hours[source] = 0.0;
        // Positive numbers have the order of their bits.
        let mut queue = BinaryHeap::from([Reverse((0u64, source))]);
        while let Some(Reverse((h, n))) = queue.pop() {
            let h = f64::from_bits(h);
            if h > t.hours[n] {
                continue;
            }
            for (m, l) in self.next[mode][n].iter().filter(|x| open[x.1]) {
                let new = h + hours[*l];
                if new < t.hours[*m] {
                    t.hours[*m] = new;
                    t.last[*m] = *l;
                    queue.push(Reverse((new.to_bits(), *m)));
                }
            }
        }
        t
    }

    /// Fastest way between two nodes; infinite without one.
    pub fn between(&self, mode: usize, a: usize, b: usize, hours: &[f64], open: &[bool]) -> f64 {
        self.tree(mode, a, hours, open).hours[b]
    }

    /// Fastest ways of the pairs, which are sorted by their first node. Pairs inside a node have an empty way.
    pub fn ways(
        &self,
        mode: usize,
        pairs: &[(usize, usize)],
        hours: &[f64],
        open: &[bool],
    ) -> Ways {
        let mut out = Ways {
            start: vec![0],
            ..Ways::default()
        };
        let mut tree: Option<(usize, Tree)> = None;
        for (a, b) in pairs {
            if tree.as_ref().is_none_or(|t| t.0 != *a) {
                tree = Some((*a, self.tree(mode, *a, hours, open)));
            }
            let t = &tree.as_ref().unwrap().1;
            let mut km = if t.hours[*b].is_finite() {
                0.0
            } else {
                f64::INFINITY
            };
            let mut n = *b;
            while n != *a && t.last[n] != usize::MAX {
                let l = t.last[n];
                out.lines.push(l as u16);
                km += self.lines[l].km;
                n = if self.lines[l].a == n {
                    self.lines[l].b
                } else {
                    self.lines[l].a
                };
            }
            out.hours.push(t.hours[*b]);
            out.km.push(km);
            out.start.push(out.lines.len());
        }
        out
    }
}

/// Traffic on a line on a mean day: light vehicles and lorries, or passenger trains and goods trains; and persons.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Use {
    pub own: f64,
    pub heavy: f64,
    pub persons: f64,
}

/// Share of the capacity in use.
pub fn taken(line: &Line, u: Use, r: &SupplyRules) -> f64 {
    let lorry = if line.mode == ROAD {
        r.heavy_as_cars.get()
    } else {
        1.0
    };
    (u.own + lorry * u.heavy) / line.capacity
}

/// Longer time on a line by its load, 1 on an empty one. `share`: capacity that is left.
pub fn load_factor(line: &Line, u: Use, share: f64, r: &SupplyRules) -> f64 {
    let x = taken(line, u, r) / share.max(0.05);
    if line.mode == ROAD {
        1.0 + r.bpr.value[0] * x.powf(r.bpr.value[1])
    } else {
        let x = x.min(MOST_USE);
        1.0 + r.rail_delay.get() * x / (1.0 - x)
    }
}

/// How much longer the time in a full train feels.
pub fn crowding(line: &Line, u: Use, r: &SupplyRules) -> f64 {
    if line.mode == ROAD || u.own <= 0.0 {
        return 1.0;
    }
    let [from, most] = r.crowding.value;
    let taken = u.persons / 2.0 / (u.own * r.seats.get());
    1.0 + most * ((taken - from) / (1.0 - from)).clamp(0.0, 2.0)
}

/// Days of the season by set of lines that are closed at the same time; the sets with the most days, at most `most`.
pub fn sets(closed: &[(usize, f64, f64)], most: usize) -> Vec<(Vec<usize>, f64)> {
    let mut cuts: Vec<f64> = closed.iter().flat_map(|c| [c.1, c.2]).collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let mut out: BTreeMap<Vec<usize>, f64> = BTreeMap::new();
    for w in cuts.windows(2) {
        let at = (w[0] + w[1]) / 2.0;
        let mut now: Vec<usize> = closed
            .iter()
            .filter(|c| c.1 <= at && at < c.2)
            .map(|c| c.0)
            .collect();
        now.sort_unstable();
        now.dedup();
        if !now.is_empty() {
            *out.entry(now).or_default() += w[1] - w[0];
        }
    }
    let mut list: Vec<_> = out.into_iter().collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list.truncate(most);
    list
}
