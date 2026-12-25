//! What closed links do to the economy in a season: deliveries that do not arrive ([`Carriage`]) and the cost of the detours.
//!
//! - **Deliveries.** Between two states a share of the tonnes of a product has no route left on its mode while the links are closed. This share does
//!   not arrive in these weeks (`shock.rs`). The same holds for imports. The mode of a product is not known: the tonnes of a pair of states
//!   whose goods are not known (railway, ships, the border) count for every product in proportion to its share on the road.
//! - **Detours.** The extra cost per tonne times the tonnes of these days is a loss of value added of those who buy the goods: the industries
//!   by their use of the products, and the retail trade for the households. For exports the industries that make the goods pay.
//!
//! **Left out.** Freight within a state always arrives (the graph holds the way between its towns, but no local roads). Goods for export wait at
//! the factory and leave after the closure. Transit pays its detour itself: [`Season::transit_meur`] is only reported. Goods do not change from
//! the railway or the ship to the lorry, so a stop of these is too large when it lasts long. The trade table does not change.

use serde::{Deserialize, Serialize};

use super::Transport;
use super::closures::{Cause, ClosureState, Triggers, WEEKS};
use super::graph::LinkSet;
use crate::economy2::shock::{Baseline, Carriage, Open};

/// Days of a season in the time of the closures: weeks of the loss model, whatever the calendar says.
pub const SEASON_DAYS: i32 = 7 * WEEKS as i32;

/// Groups of goods of the statistics (NST 2007), 0 for goods that are not known.
const GROUPS: usize = 20;

/// Transport with what joins it to the industries and states of the model.
#[derive(Debug)]
pub struct Effect {
    pub transport: Transport,
    products: usize,
    states: usize,
    /// Group of goods of every product; `None`: a service, or electricity and water, which use no road.
    group: Vec<Option<usize>>,
    flows: Vec<Freight>,
    /// Tonnes of every group, `[group][from * (states + 1) + to]`; the last state is abroad.
    all: Vec<Vec<f64>>,
    /// Who pays for a group in a state, `[group * states + state]`: cells and their shares, for goods bought and for goods sold abroad.
    buyers: Vec<Vec<(usize, f64)>>,
    sellers: Vec<Vec<(usize, f64)>>,
    /// Thousand t a year on every link without closures.
    pub load: Vec<f64>,
}

#[derive(Clone, Copy, Debug)]
struct Freight {
    pair: usize,
    group: usize,
    /// Index of the state, or the number of states for a place abroad.
    from: usize,
    to: usize,
    kt: f64,
}

/// A link that is closed for a part of the season.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClosedLink {
    pub link: u16,
    pub cause: Cause,
    /// First day of the closure from the start of the season (negative: closed since an earlier one), and days that it lasts in all.
    pub from: f64,
    pub days: f64,
    /// Days within the season.
    pub days_now: f64,
    /// Thousand t that use the link in this time without the closure.
    pub kt: f64,
    /// Its part of the extra cost, million EUR in the size of the economy of the season; links that are closed together share it by tonnes.
    pub extra_meur: f64,
}

/// Transport in a season with closed links.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TransportReport {
    /// By falling extra cost.
    pub closed: Vec<ClosedLink>,
    /// Extra cost of the detours, million EUR in the size of the economy of the season: paid at home, and by the transit.
    pub extra_meur: f64,
    pub transit_meur: f64,
    /// Thousand t with a detour, and without a route, at home and over the border; without the transit.
    pub detour_kt: f64,
    pub stopped_kt: f64,
}

impl TransportReport {
    /// Lines that snowfall closed for a part of the season, and the snowfalls behind them: closures that begin at most two days after one
    /// another belong to one.
    pub fn snowfalls(&self) -> (usize, usize) {
        let snow = || self.closed.iter().filter(|c| c.cause == Cause::Snow);
        let links: std::collections::BTreeSet<u16> = snow().map(|c| c.link).collect();
        let mut starts: Vec<f64> = snow().map(|c| c.from).collect();
        starts.sort_by(f64::total_cmp);
        let gaps = starts.windows(2).filter(|w| w[1] - w[0] > 2.0).count();
        (links.len(), gaps + usize::from(!starts.is_empty()))
    }
}

/// Result of [`Effect::season`]; EUR of the table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Season {
    /// `None` when everything arrives.
    pub carriage: Option<Carriage>,
    /// Extra cost by paying cell, million EUR.
    pub extra: Vec<f64>,
    pub report: Option<TransportReport>,
}

/// Shares of a list of weights by cell; empty without a sum.
fn shares(list: Vec<(usize, f64)>) -> Vec<(usize, f64)> {
    let sum: f64 = list.iter().map(|x| x.1).sum();
    list.into_iter()
        .filter(|x| x.1 > 0.0 && sum > 0.0)
        .map(|(c, x)| (c, x / sum))
        .collect()
}

impl Effect {
    /// `codes`: number of every state of the model in the tables.
    pub fn new(
        transport: Transport,
        base: &Baseline,
        products: &[String],
        codes: &[u32],
    ) -> Result<Self, String> {
        let rules = &transport.rules.effect;
        let (n, m) = (base.n, base.m);
        let group: Vec<Option<usize>> = products
            .iter()
            .map(|p| rules.groups.value.get(p).map(|g| usize::from(*g)))
            .collect();
        let retail = products
            .iter()
            .position(|p| *p == rules.households.value)
            .ok_or(format!(
                "transport.toml: unknown product {:?}",
                rules.households.value
            ))?;
        let state = |node: usize| -> Result<usize, String> {
            let node = &transport.graph.nodes[node];
            match codes.iter().position(|c| *c == node.state) {
                Some(s) => Ok(s),
                None if node.state == 0 => Ok(m),
                None => Err(format!("transport: unknown state {}", node.state)),
            }
        };
        let flows = transport
            .flows
            .iter()
            .zip(&transport.routes.pair_of)
            .map(|(f, pair)| {
                Ok(Freight {
                    pair: *pair,
                    group: usize::from(f.group).min(GROUPS - 1),
                    from: state(f.from)?,
                    to: state(f.to)?,
                    kt: f.kt,
                })
            })
            .collect::<Result<Vec<Freight>, String>>()?;
        // Groups that no product has (mail, mixed and unknown goods, empty containers) belong to all goods.
        let used: Vec<bool> = (0..GROUPS)
            .map(|g| g > 0 && group.contains(&Some(g)))
            .collect();
        let flows: Vec<Freight> = flows
            .into_iter()
            .map(|f| Freight {
                group: if used[f.group] { f.group } else { 0 },
                ..f
            })
            .collect();
        let fits = |g: usize, i: usize| group[i].is_some_and(|x| g == 0 || x == g);
        let imports = |j: usize| base.foreign.iter().flat_map(move |f| f.1[j].iter());
        let mut buyers = Vec::new();
        let mut sellers = Vec::new();
        for g in 0..GROUPS {
            for s in 0..m {
                let mut pay = vec![0.0; n];
                for (j, list) in base.inputs.iter().enumerate() {
                    let used: f64 = list
                        .iter()
                        .chain(imports(j))
                        .filter(|x| fits(g, x.0))
                        .map(|x| x.1)
                        .sum();
                    pay[j] = used * base.output[s * n + j];
                }
                pay[retail] += (0..n)
                    .filter(|i| fits(g, *i))
                    .map(|i| base.home[s * n + i].max(0.0))
                    .sum::<f64>();
                buyers.push(shares(
                    pay.iter()
                        .enumerate()
                        .map(|(j, x)| (s * n + j, *x))
                        .collect(),
                ));
                let made = (0..n).filter(|i| fits(g, *i));
                sellers.push(shares(
                    made.map(|i| (s * n + i, base.exports[s * n + i].max(0.0)))
                        .collect(),
                ));
            }
        }
        let mut all = vec![vec![0.0; (m + 1) * (m + 1)]; GROUPS];
        for f in &flows {
            all[f.group][f.from * (m + 1) + f.to] += f.kt;
        }
        Ok(Self {
            load: transport
                .routes
                .loads(&transport.graph, &LinkSet::default()),
            products: n,
            states: m,
            group,
            flows,
            all,
            buyers,
            sellers,
            transport,
        })
    }

    /// Share of every group between two states that has no route left, `[group][from * (states + 1) + to]`; `None` without any.
    fn stopped(&self, cut: &[bool]) -> Option<Vec<Vec<f64>>> {
        let k = (self.states + 1) * (self.states + 1);
        let mut out = vec![vec![0.0; k]; GROUPS];
        let mut some = false;
        let between = |f: &Freight| f.from != f.to && f.to < self.states;
        for f in self.flows.iter().filter(|f| cut[f.pair] && between(f)) {
            out[f.group][f.from * (self.states + 1) + f.to] += f.kt;
            some = true;
        }
        if !some {
            return None;
        }
        for at in 0..k {
            let known: f64 = self.all[1..].iter().map(|a| a[at]).sum();
            let (unknown, unknown_cut) = (self.all[0][at], out[0][at]);
            for (cut, all) in out[1..].iter_mut().zip(&self.all[1..]) {
                let part = if known > 0.0 { all[at] / known } else { 1.0 };
                let all = all[at] + part * unknown;
                cut[at] = if all > 0.0 {
                    ((cut[at] + part * unknown_cut) / all).min(1.0)
                } else {
                    0.0
                };
            }
        }
        Some(out)
    }

    /// Takes the shares of [`Self::stopped`] for a part of a week out of what arrives.
    fn close(&self, open: &mut Open, stopped: &[Vec<f64>], part: f64) {
        let m = self.states;
        for (i, g) in self.group.iter().enumerate() {
            let Some(g) = g else { continue };
            for s in 0..m {
                for r in 0..m {
                    open.home[(i * m + r) * m + s] -= part * stopped[*g][r * (m + 1) + s];
                }
                open.imports[s * self.products + i] -= part * stopped[*g][m * (m + 1) + s];
            }
        }
    }

    /// One season: `number` counts the seasons of the campaign, the days of `triggers` count from its start. `scale` is the economy of the
    /// year over that of the table, for the report.
    pub fn season(
        &self,
        state: &mut ClosureState,
        number: i32,
        triggers: &Triggers,
        scale: f64,
    ) -> Season {
        let t = &self.transport;
        let rules = &t.rules.closures;
        let first = number * SEASON_DAYS;
        let start = f64::from(first);
        state.forget(start);
        state.add(&t.graph, &t.exposure, &triggers.after(first), rules);
        let sets = state.sets(start, rules.most_sets.value);
        if sets.is_empty() {
            return Season::default();
        }
        let (n, m) = (self.products, self.states);
        let mut extra = vec![0.0; n * m];
        let mut report = TransportReport {
            closed: self.closed(state, start),
            ..TransportReport::default()
        };
        // Extra cost by payer: group and state, buyers first; and tonnes that close with every link.
        let mut pay = [vec![0.0; GROUPS * m], vec![0.0; GROUPS * m]];
        let mut by_link = vec![0.0; t.graph.links.len()];
        let mut open: Vec<Option<Open>> = vec![None; WEEKS];
        for set in &sets {
            let d = t.routes.detours(&t.graph, &set.links);
            let years = set.days() / 365.0;
            let before = report.extra_meur + report.transit_meur;
            for f in &self.flows {
                let (kt, extra) = (f.kt * years, d.extra[f.pair]);
                let transit = f.from == m && f.to == m;
                if d.cut[f.pair] {
                    report.stopped_kt += if transit { 0.0 } else { kt };
                    continue;
                }
                if extra <= 0.0 {
                    continue;
                }
                let meur = kt * extra / 1e3;
                if transit {
                    report.transit_meur += meur;
                    continue;
                }
                report.detour_kt += kt;
                report.extra_meur += meur;
                if f.to < m {
                    pay[0][f.group * m + f.to] += meur;
                } else {
                    pay[1][f.group * m + f.from] += meur;
                }
            }
            let cost = report.extra_meur + report.transit_meur - before;
            let load: f64 = set.links.iter().map(|l| self.load[l]).sum();
            for l in set.links.iter().filter(|_| load > 0.0) {
                by_link[l] += cost * self.load[l] / load;
            }
            if let Some(stopped) = self.stopped(&d.cut) {
                for (o, part) in open.iter_mut().zip(set.weeks).filter(|x| x.1 > 0.0) {
                    let o = o.get_or_insert_with(|| Open {
                        home: vec![1.0; n * m * m],
                        imports: vec![1.0; n * m],
                    });
                    self.close(o, &stopped, part);
                }
            }
        }
        for (pay, who) in pay.iter().zip([&self.buyers, &self.sellers]) {
            for (meur, cells) in pay.iter().zip(who) {
                for (c, share) in cells {
                    extra[*c] += meur * share;
                }
            }
        }
        for c in &mut report.closed {
            // A link may be closed twice in a season: by days.
            let l = usize::from(c.link);
            let days: f64 = state
                .closures
                .iter()
                .filter(|x| x.link == c.link)
                .map(|x| (x.until.min(start + f64::from(SEASON_DAYS)) - x.from.max(start)).max(0.0))
                .sum();
            c.extra_meur = scale * by_link[l] * c.days_now / days.max(1e-9);
        }
        report.closed.sort_by(|a, b| {
            b.extra_meur
                .total_cmp(&a.extra_meur)
                .then(a.link.cmp(&b.link))
        });
        report.extra_meur *= scale;
        report.transit_meur *= scale;
        let mut carriage = Carriage::default();
        for (week, o) in open.into_iter().enumerate() {
            if let Some(mut o) = o {
                let list = o.home.iter_mut().chain(&mut o.imports);
                list.for_each(|x| *x = x.clamp(0.0, 1.0));
                carriage.weeks[week] = Some(carriage.open.len());
                carriage.open.push(o);
            }
        }
        Season {
            carriage: (!carriage.open.is_empty()).then_some(carriage),
            extra,
            report: Some(report),
        }
    }

    fn closed(&self, state: &ClosureState, start: f64) -> Vec<ClosedLink> {
        let end = start + f64::from(SEASON_DAYS);
        state
            .closures
            .iter()
            .filter(|c| c.from < end && c.until > start)
            .map(|c| {
                let days_now = c.until.min(end) - c.from.max(start);
                ClosedLink {
                    link: c.link,
                    cause: c.cause,
                    from: c.from - start,
                    days: c.until - c.from,
                    days_now,
                    kt: self.load[usize::from(c.link)] * days_now / 365.0,
                    extra_meur: 0.0,
                }
            })
            .collect()
    }
}
