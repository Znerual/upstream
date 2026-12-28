//! Transport links in the season loop (`upstream_game::economy2::transport`, `docs/research/transport.md`, section 13): what the simulated
//! weather and rivers may close goes into the summary of the season; the economic model decides what closes, for how long and what
//! it costs. Without the links in the game nothing here does anything.

use std::collections::BTreeMap;

use upstream_game::economy2::transport::closures::{Cause, LinkTrigger, Triggers};
use upstream_game::economy2::transport::effect::Effect;
use upstream_game::economy2::transport::graph::{Graph, Mode};
use upstream_game::economy2::{self, Report};
use upstream_sim::hazards::HazardKind;

use super::{Campaign, Message};
use crate::game::{Game, SeasonReport};

/// Least cost of closed links that the season report tells, million EUR.
const LEAST_COST_MEUR: f64 = 0.5;

impl Campaign {
    fn transport(&self) -> Option<&Effect> {
        economy2::model(&self.cfg)?.transport.as_ref()
    }

    /// Before the season: the game adds up the snowfall that can close a link.
    pub(super) fn watch_snow(&self, game: &mut Game) {
        game.watch_snow(self.transport().map(|t| &t.transport));
    }

    /// Floods with their return period, debris flows and heavy snowfall of the season, on all units of the country.
    pub(super) fn transport_triggers(&self, game: &mut Game, report: &SeasonReport) -> Triggers {
        let weather = game.take_line_weather();
        let Some(t) = self.transport() else {
            return Triggers::default();
        };
        let mut floods = BTreeMap::new();
        for unit in t.transport.exposure.units() {
            let u = unit as usize;
            let Some(stats) = self.flood_statistics(u) else {
                continue;
            };
            let flows = report.daily_unit_outflow_m3s.iter().enumerate();
            let peak = flows
                .filter_map(|(day, q)| Some((day, *q.get(u)?)))
                .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
            if let Some((day, q)) = peak {
                floods.insert(unit, (stats.return_period(q), day as f64));
            }
        }
        let dates = &game.package().dates;
        let index = |d| dates.partition_point(|x| *x < d) as i32;
        let start = index(report.start);
        let debris = report
            .hazards
            .iter()
            .filter(|(_, e)| e.kind == HazardKind::DebrisFlow)
            .map(|(date, e)| (index(*date) - start, e.unit as u32))
            .collect();
        // With the release of avalanches on, its closures stand in for the rule of the avalanche danger on all links; snow on the lines stays (docs/research/transport.md, section 13).
        // Without it, or without its tables, the snow rule stays.
        let links = report
            .avalanches
            .as_ref()
            .filter(|_| game.has_avalanche_release())
            .map(|a| avalanche_triggers(&t.transport.graph, &a.closures));
        Triggers {
            floods,
            debris,
            snow: if links.is_some() {
                Vec::new()
            } else {
                weather.snow
            },
            links: links.unwrap_or_default(),
            winter: weather.winter,
            restrictions: weather.restrictions,
        }
    }

    /// One line of the season report: how many lines were closed, the costliest of them, and the cost.
    pub(super) fn transport_message(&self, report: Option<&Report>) -> Option<Message> {
        // A year of the record: its output holds the closures that really happened, not those of the simulation.
        let r = report.filter(|r| r.active)?;
        let t = r.transport.as_ref()?;
        let effect = self.transport()?;
        let lost = r
            .losses
            .as_ref()
            .map_or(0.0, |l| l.causes()[economy2::shock::TRANSPORT])
            - t.delay_meur
            - t.works_meur;
        // Lines that snow blocked for hours only are not closed ones.
        let mut closed = t.closed.iter().filter(|c| !c.is_brief()).peekable();
        let first = *closed.peek()?;
        if lost < LEAST_COST_MEUR {
            return None;
        }
        let (from, to) = effect.ends(usize::from(first.link))?;
        let mode = effect.transport.graph.links[usize::from(first.link)].mode;
        let (from, to, days) = (from.name, to.name, first.days_now.ceil());
        let cause = closure_word(first.cause);
        let what = match mode {
            Mode::Road => {
                format!("Road between {from} and {to} closed (days: {days:.0}, cause: {cause}).")
            }
            Mode::Rail => {
                format!("Railway between {from} and {to} closed (days: {days:.0}, cause: {cause}).")
            }
            Mode::Water => format!(
                "River between {from} and {to} closed to ships (days: {days:.0}, cause: {cause})."
            ),
        };
        let mut lines: Vec<u16> = closed.map(|c| c.link).collect();
        lines.sort_unstable();
        lines.dedup();
        let cost = format!(
            "Closed lines in the simulation this season: {}. Cost to the economy: about {lost:.1} million EUR.",
            lines.len()
        );
        Some(Message {
            kind: "transport".into(),
            text: format!("{what} {cost}"),
        })
    }
}

/// Closures by avalanches for the transport model, which draws how long they last. Links that snow cannot close (protected motorways) stay open.
fn avalanche_triggers(graph: &Graph, closures: &[(u32, String)]) -> Vec<LinkTrigger> {
    closures
        .iter()
        .filter_map(|(day, id)| {
            let link = graph.link(id).ok()?;
            graph.links[link].avalanche.then_some(LinkTrigger {
                day: *day as i32,
                link: link as u16,
                cause: Cause::Avalanche,
                days: None,
            })
        })
        .collect()
}

/// Word for what slows an open line: a little snow is no heavy snowfall.
pub(crate) fn slow_word(cause: Cause) -> &'static str {
    match cause {
        Cause::Snow => "snow",
        other => closure_word(other),
    }
}

/// Word for a cause in a message; every word has a German entry.
pub(crate) fn closure_word(cause: Cause) -> &'static str {
    match cause {
        Cause::Flood => "flood",
        Cause::DebrisFlow => "debris flow",
        Cause::Snow => "heavy snowfall",
        Cause::Avalanche => "avalanche",
        Cause::Heat => "extreme heat",
        Cause::Cold => "severe cold",
        Cause::Wear => "worn line",
        Cause::AvalancheDanger => "avalanche danger",
    }
}
