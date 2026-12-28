//! What closed links do to the economy in a season: deliveries that do not arrive ([`Carriage`]) and the cost of the detours.
//!
//! - **Deliveries.** Between two states a share of the tonnes of a product has no route left on its mode while the links are closed. This share does
//!   not arrive in these weeks (`shock.rs`). The same holds for imports. The mode of a product is not known: the tonnes of a pair of states
//!   whose goods are not known (railway, ships, the border) count for every product in proportion to its share on the road.
//! - **Detours.** The extra cost per tonne times the tonnes of these days is a loss of value added of those who buy the goods: the industries
//!   by their use of the products, and the retail trade for the households. For exports the industries that make the goods pay.
//!
//! - **Slow lines.** On a slowed link ([`super::closures::Restriction`]) the freight keeps its way and pays for the longer time, and it waits out a
//!   closure of some hours by snow. The same payers. No delivery is lost.
//!
//! - **Lower capacity.** It costs time only where cars and passenger trains fill the line. The capacity of the lines and the law of the time
//!   by load belong to the model of the passenger travel; it hands over a [`Crowding`]. Without one a lower capacity costs nothing.
//!
//! - **Works.** At a site of renewal works ([`super::works`]) the freight loses time as on a slow line, on top of the weather.
//!
//! **Left out.** Freight within a state always arrives (the graph holds the way between its towns, but no local roads). Goods for export wait at
//! the factory and leave after the closure. Transit pays its detour itself: [`Season::transit_meur`] is only reported. Goods do not change from
//! the railway or the ship to the lorry, so a stop of these is too large when it lasts long. The trade table does not change.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Transport;
use super::closures::{Cause, ClosureState, Restriction, Triggers, WEEKS};
use super::graph::{LinkSet, Mode};
use super::works::{WorkSite, WorksRules};
use crate::economy2::shock::{Baseline, Carriage, Open};

/// Days of a season in the time of the closures: weeks of the loss model, whatever the calendar says.
pub const SEASON_DAYS: i32 = 7 * WEEKS as i32;

/// Groups of goods of the statistics (NST 2007), 0 for goods that are not known.
const GROUPS: usize = 20;

/// Transport with what joins it to the industries and states of the model.
#[derive(Debug)]
pub struct Effect {
    pub transport: Transport,
    /// Renewal works; `None` without their switch.
    pub works: Option<WorksRules>,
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
    /// The same by who pays: `[link][group * states + state]`, buyers, then sellers, then the transit.
    load_of: Vec<Vec<f64>>,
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

/// A link that was open and slower for some days.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlowedLink {
    pub link: u16,
    pub cause: Cause,
    /// Days within the season, without those on which the link was closed.
    pub days: f64,
    /// Mean share of the usual speed on these days, and least share of the capacity.
    pub speed: f64,
    pub capacity: f64,
    /// Cost of the longer time, million EUR in the size of the economy of the season, with the transit.
    pub extra_meur: f64,
}

/// Transport in a season with closed links.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TransportReport {
    /// By falling extra cost.
    pub closed: Vec<ClosedLink>,
    /// Links that were slowed, by falling extra cost.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slowed: Vec<SlowedLink>,
    /// Part of `extra_meur` by slow lines.
    #[serde(default)]
    pub delay_meur: f64,
    /// Renewal works that ran in the season, the largest first, and the part of `extra_meur` by them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub works: Vec<WorkSite>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub works_meur: f64,
    /// Extra cost of the detours and delays, million EUR in the size of the economy of the season: paid at home, and by the transit.
    pub extra_meur: f64,
    pub transit_meur: f64,
    /// Thousand t with a detour, and without a route, at home and over the border; without the transit.
    pub detour_kt: f64,
    pub stopped_kt: f64,
}

impl TransportReport {
    /// Lines that were closed for avalanche danger, and the snowfalls behind them: closures that begin at most two days after one
    /// another belong to one.
    pub fn snowfalls(&self) -> (usize, usize) {
        let snow = || {
            self.closed
                .iter()
                .filter(|c| c.cause == Cause::AvalancheDanger)
        };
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

/// Time on a link with this share of its capacity, over that with all of it (1 or more), at the traffic of the season.
pub type Crowding<'a> = &'a dyn Fn(usize, f64) -> f64;

/// Least speed that a restriction can leave, share of the usual one.
const LEAST_SPEED: f64 = 0.05;

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

/// Freight that takes its usual way and needs longer.
struct Delay {
    link: usize,
    /// Million EUR for every thousand t a year.
    meur_kt: f64,
    why: Why,
}

enum Why {
    /// Cause, days, mean speed and least capacity of a slow link.
    Slow(Cause, f64, f64, f64),
    /// Waiting for the end of a closure.
    Wait,
    /// A site of works: place in the list of the report.
    Works(usize),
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
        let mut of_pair: Vec<Vec<(usize, f64)>> = vec![Vec::new(); transport.routes.pairs.len()];
        for f in &flows {
            let payer = match (f.from < m, f.to < m) {
                (_, true) => f.group * m + f.to,
                (true, false) => (GROUPS + f.group) * m + f.from,
                (false, false) => 2 * GROUPS * m,
            };
            of_pair[f.pair].push((payer, f.kt));
        }
        let mut load_of = vec![vec![0.0; 2 * GROUPS * m + 1]; transport.graph.links.len()];
        transport
            .routes
            .walk(&transport.graph, |pair, link, share| {
                for (payer, kt) in &of_pair[pair] {
                    load_of[link][*payer] += kt * share;
                }
            });
        Ok(Self {
            load_of,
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
            works: None,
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

    /// One season: `number` counts the seasons of the campaign, `of_year` is 0 winter to 3 autumn, the days of `triggers` count from its start. `scale` is the economy of the
    /// year over that of the table, for the report. `crowding`: what a lower capacity does to the time; `None`: nothing.
    pub fn season(
        &self,
        state: &mut ClosureState,
        number: i32,
        of_year: usize,
        triggers: &Triggers,
        scale: f64,
        crowding: Option<Crowding>,
    ) -> Season {
        let t = &self.transport;
        let rules = &t.rules.closures;
        let first = number * SEASON_DAYS;
        let start = f64::from(first);
        state.forget(start);
        state.add(&t.graph, &t.exposure, &triggers.after(first), rules);
        let sets = state.sets(start, rules.most_sets.value);
        let mut delays = self.delays(state, start, crowding);
        let mut works = self.sites(state, number, of_year, &mut delays);
        // The next season needs only what lasts into it.
        let end = start + f64::from(SEASON_DAYS);
        state.restrictions.retain(|r| r.until > end);
        let closed = self.closed(state, start);
        if closed.is_empty() && delays.is_empty() && works.is_empty() {
            return Season::default();
        }
        let (n, m) = (self.products, self.states);
        let mut extra = vec![0.0; n * m];
        let mut report = TransportReport {
            closed,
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
        let mut waits = BTreeMap::new();
        for d in &delays {
            let load = &self.load_of[d.link];
            let transit = 2 * GROUPS * m;
            let all: f64 = load.iter().sum();
            for (payer, kt) in load[..transit].iter().enumerate() {
                pay[payer / (GROUPS * m)][payer % (GROUPS * m)] += kt * d.meur_kt;
            }
            let home = (all - load[transit]) * d.meur_kt;
            report.extra_meur += home;
            report.transit_meur += load[transit] * d.meur_kt;
            let extra_meur = scale * all * d.meur_kt;
            match d.why {
                Why::Slow(cause, days, speed, capacity) => {
                    report.delay_meur += home;
                    report.slowed.push(SlowedLink {
                        link: d.link as u16,
                        cause,
                        days,
                        speed,
                        capacity,
                        extra_meur,
                    })
                }
                Why::Wait => *waits.entry(d.link).or_insert(0.0) += extra_meur,
                Why::Works(i) => {
                    report.works_meur += home;
                    works[i].extra_meur = extra_meur;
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
            if c.cause == Cause::Snow {
                let n = state.closures.iter().filter(|x| {
                    x.link == c.link && x.cause == Cause::Snow && x.from < end && x.until > start
                });
                let wait = waits.get(&usize::from(c.link)).copied().unwrap_or(0.0);
                c.extra_meur = wait / n.count().max(1) as f64;
                continue;
            }
            // A link may be closed twice in a season: by days.
            let l = usize::from(c.link);
            let days: f64 = state
                .closures
                .iter()
                .filter(|x| x.link == c.link && x.cause != Cause::Snow)
                .map(|x| (x.until.min(start + f64::from(SEASON_DAYS)) - x.from.max(start)).max(0.0))
                .sum();
            c.extra_meur = scale * by_link[l] * c.days_now / days.max(1e-9);
        }
        report.closed.sort_by(|a, b| {
            b.extra_meur
                .total_cmp(&a.extra_meur)
                .then(a.link.cmp(&b.link))
        });
        report.slowed.sort_by(|a, b| {
            b.extra_meur
                .total_cmp(&a.extra_meur)
                .then((a.link, a.cause).cmp(&(b.link, b.cause)))
        });
        works.sort_by(|a, b| b.work.meur.total_cmp(&a.work.meur));
        report.works = works;
        report.works_meur *= scale;
        report.delay_meur *= scale;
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

    /// Slow links by cause, and links that are closed for hours, in the season from `start`. Of two restrictions at one time the slower one counts.
    fn delays(&self, state: &ClosureState, start: f64, crowding: Option<Crowding>) -> Vec<Delay> {
        let end = start + f64::from(SEASON_DAYS);
        let g = &self.transport.graph;
        let mut out = Vec::new();
        let mut slow: BTreeMap<u16, Vec<&Restriction>> = BTreeMap::new();
        for r in &state.restrictions {
            if r.from < end && r.until > start {
                slow.entry(r.link).or_default().push(r);
            }
        }
        for (link, list) in slow {
            let shut: Vec<_> = state.closures.iter().filter(|c| c.link == link).collect();
            let mut cuts = vec![start, end];
            cuts.extend(list.iter().flat_map(|r| [r.from, r.until]));
            cuts.extend(shut.iter().flat_map(|c| [c.from, c.until]));
            cuts.retain(|d| (start..=end).contains(d));
            cuts.sort_by(f64::total_cmp);
            // By cause: days, days times 1 / speed - 1, least capacity.
            let mut sums: BTreeMap<Cause, (f64, f64, f64)> = BTreeMap::new();
            for w in cuts.windows(2).filter(|w| w[1] > w[0]) {
                let (at, days) = ((w[0] + w[1]) / 2.0, w[1] - w[0]);
                if shut.iter().any(|c| c.from <= at && at < c.until) {
                    continue;
                }
                let now = list.iter().filter(|r| r.from <= at && at < r.until);
                let Some(r) = now.min_by(|a, b| a.speed.total_cmp(&b.speed)) else {
                    continue;
                };
                let full = crowding.map_or(1.0, |c| c(usize::from(link), r.capacity).max(1.0));
                let e = sums.entry(r.cause).or_insert((0.0, 0.0, 1.0));
                e.0 += days;
                e.1 += days * (full / r.speed.clamp(LEAST_SPEED, 1.0) - 1.0);
                e.2 = e.2.min(r.capacity);
            }
            let l = usize::from(link);
            for (cause, (days, more, capacity)) in sums {
                out.push(Delay {
                    link: l,
                    meur_kt: more / 365.0 * g.links[l].time_cost / 1e3,
                    why: Why::Slow(cause, days, days / (days + more), capacity),
                });
            }
        }
        let cost = &self.transport.rules.cost;
        for c in &state.closures {
            if c.cause != Cause::Snow || c.from >= end || c.until <= start {
                continue;
            }
            let l = usize::from(c.link);
            let hour = match g.links[l].mode {
                Mode::Road => &cost.road,
                Mode::Rail => &cost.rail,
                Mode::Water => &cost.water,
            }
            .per_hour();
            // Who comes during the closure waits half of it in the mean.
            let days = c.until.min(end) - c.from.max(start);
            out.push(Delay {
                link: l,
                meur_kt: days / 365.0 * (c.until - c.from) * 24.0 / 2.0 * hour / 1e3,
                why: Why::Wait,
            });
        }
        out
    }

    /// Lets the works of the season and adds the time that their sites cost.
    fn sites(
        &self,
        state: &mut ClosureState,
        number: i32,
        of_year: usize,
        delays: &mut Vec<Delay>,
    ) -> Vec<WorkSite> {
        let Some(rules) = &self.works else {
            state.works = None;
            return Vec::new();
        };
        let (g, main) = (
            &self.transport.graph,
            self.transport.rules.protection.main_years.value,
        );
        rules.step(g, main, &mut state.works, state.seed, number, of_year);
        let start = f64::from(number * SEASON_DAYS);
        let list = state.works.iter().flatten();
        list.enumerate()
            .map(|(i, w)| {
                let l = &g.links[usize::from(w.link)];
                let (days, km) = rules.slows(g, main, w, start, of_year);
                delays.push(Delay {
                    link: usize::from(w.link),
                    meur_kt: days / 365.0 * l.time_cost * km / l.km.max(1e-9) / 1e3,
                    why: Why::Works(i),
                });
                WorkSite {
                    work: *w,
                    new: w.from >= start,
                    days_left: (w.until - start - f64::from(SEASON_DAYS)).max(0.0),
                    extra_meur: 0.0,
                }
            })
            .collect()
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
