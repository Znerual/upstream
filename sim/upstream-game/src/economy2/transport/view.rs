//! Read-only views of the transport links for a map layer and for the window "Economy" (`docs/research/transport.md`, section 13). Nothing
//! here changes a state or draws a random number.
//!
//! **What may be shown.** Costs and capacities of corridors are usable, tonnes on small passes are not: [`LinkView::kt_year`] and
//! [`ClosureView::kt`] are `None` below `effect.shown_kt` of `transport.toml`. A text must say that the closures are simulated and must not
//! claim that a given storm closes a given line.

use super::closures::Cause;
use super::effect::{ClosedLink, Effect, SEASON_DAYS, SlowedLink, TransportReport};
use super::graph::Mode;
use super::works::WorkSite;
use crate::economy2::{Model, Report};

/// A place of the graph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaceView<'a> {
    pub id: &'a str,
    /// Proper name; the id in a package without names.
    pub name: &'a str,
    pub lon: f64,
    pub lat: f64,
}

/// Closure of a link in the last season.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClosureView {
    pub cause: Cause,
    /// Days that the closure lasts in all, and in the last season.
    pub days: f64,
    pub days_now: f64,
    /// Days that the link stays closed after the end of the season; 0: open again.
    pub days_left: f64,
    /// Thousand t that took another way or did not arrive.
    pub kt: Option<f64>,
    /// Part of the extra cost of the season, million EUR.
    pub extra_meur: f64,
}

/// A link of the map.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkView<'a> {
    pub id: &'a str,
    pub mode: Mode,
    pub from: PlaceView<'a>,
    pub to: PlaceView<'a>,
    pub km: f64,
    /// Outside the country: never closed by the simulation.
    pub abroad: bool,
    /// Avalanche danger can close it.
    pub snow: bool,
    /// Thousand t a year without closures.
    pub kt_year: Option<f64>,
    /// Closures of the last season, the first one first, without those of some hours.
    pub closures: Vec<ClosureView>,
    /// Closures by snow for some hours: stuck lorries, fallen trees.
    pub blocked: Vec<ClosureView>,
    /// Times of the last season in which the line was open and slower, by cause.
    pub slowed: Vec<SlowedLink>,
    /// Renewal works of the last season, the largest first.
    pub works: Vec<WorkSite>,
}

impl LinkView<'_> {
    /// Closed at the end of the season, and not only for hours.
    pub fn is_closed(&self) -> bool {
        self.closures.iter().any(|c| c.days_left > 0.0)
    }
}

impl ClosedLink {
    /// Blocked by snow for some hours. The freight waits; a view calls the line slow, not closed. Older saves hold closures by snow that last days.
    pub fn is_brief(&self) -> bool {
        self.cause == Cause::Snow && self.days <= 1.0
    }

    /// Days that the link stays closed after the end of the season.
    pub fn days_left(&self) -> f64 {
        (self.from + self.days - f64::from(SEASON_DAYS)).max(0.0)
    }
}

impl Effect {
    /// Names of the ends of a link.
    pub fn ends(&self, link: usize) -> Option<(PlaceView<'_>, PlaceView<'_>)> {
        let g = &self.transport.graph;
        let l = g.links.get(link)?;
        let place = |n: usize| {
            let n = &g.nodes[n];
            PlaceView {
                id: &n.id,
                name: &n.name,
                lon: n.lon,
                lat: n.lat,
            }
        };
        Some((place(l.a), place(l.b)))
    }

    /// Tonnes on a link that agree well enough with the record to be shown.
    pub(super) fn shown(&self, link: usize, kt: f64) -> Option<f64> {
        (self.load[link] >= self.transport.rules.effect.shown_kt.value).then_some(kt)
    }
}

impl Model {
    /// Who pays for the works of a site: the name of the body, or of the state in which the site lies.
    pub fn payer(&self, w: &WorkSite) -> Option<&str> {
        let t = self.transport.as_ref()?;
        let main = t.transport.rules.protection.main_years.value;
        let link = usize::from(w.work.link);
        let body = t.works.as_ref()?.body(&t.transport.graph, link, main)?;
        if !body.payer.value.is_empty() {
            return Some(&body.payer.value);
        }
        let states = self.tables.states.iter();
        let own = states.into_iter().find(|s| s.code == w.work.state);
        own.map(|s| s.name.as_str())
    }

    /// All links with their closures in the season of the report; empty without the transport links.
    pub fn transport_links(&self, r: &Report) -> Vec<LinkView<'_>> {
        let Some(t) = &self.transport else {
            return Vec::new();
        };
        let none = TransportReport::default();
        let report = r.transport.as_ref().unwrap_or(&none);
        let closed = &report.closed;
        let links = &t.transport.graph.links;
        (0..links.len())
            .filter_map(|l| {
                let (from, to) = t.ends(l)?;
                let mut now: Vec<&ClosedLink> =
                    closed.iter().filter(|c| usize::from(c.link) == l).collect();
                now.sort_by(|a, b| a.from.total_cmp(&b.from));
                let view = |brief: bool| {
                    now.iter()
                        .filter(|c| c.is_brief() == brief)
                        .map(|c| ClosureView {
                            cause: c.cause,
                            days: c.days,
                            days_now: c.days_now,
                            days_left: c.days_left(),
                            kt: t.shown(l, c.kt),
                            extra_meur: c.extra_meur,
                        })
                        .collect()
                };
                let slowed = report.slowed.iter().filter(|x| usize::from(x.link) == l);
                let works = report.works.iter();
                Some(LinkView {
                    works: works
                        .filter(|w| usize::from(w.work.link) == l)
                        .copied()
                        .collect(),
                    slowed: slowed.copied().collect(),
                    id: &links[l].id,
                    mode: links[l].mode,
                    from,
                    to,
                    km: links[l].km,
                    abroad: links[l].abroad,
                    snow: links[l].avalanche,
                    kt_year: t.shown(l, t.load[l]),
                    closures: view(false),
                    blocked: view(true),
                })
            })
            .collect()
    }
}
