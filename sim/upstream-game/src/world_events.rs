//! Historic world events: dated news that the game shows as newspaper front pages and that act
//! modestly on the game (research, economy, approval, laws, diplomacy, disease imports).
//!
//! Data: `regions/common/world_events.toml` (events of global reach) and
//! `regions/<region>/world_events.toml` (events of one country), loaded by
//! [`crate::Config::load`]; both are optional. Every event has a date, the newspaper texts, the
//! effects, a `reason` (why the effect and its size), a `source` and a `status`. The list and the
//! sources are in `docs/modules/events.md`.
//!
//! Firing. The adapter knows the calendar dates of the simulated season; it passes the ids of
//! the events dated inside the season ([`due`]) in `Decisions::world_events`, and
//! [`crate::resolve_turn`] fires them ([`fire`]): they are recorded with the season index, one-off
//! effects apply at once, and a `turn::Event::WorldEvent` is reported. Events dated before the
//! first season of a campaign are recorded as past ([`record_past`]): only their lasting research
//! and law effects count, nothing else. Events after the table's `known_until` date do not exist
//! unless they are marked `scheduled` (a fact already fixed, such as a launch date); the game
//! never invents future events.
//!
//! Durations. An effect with `seasons = n` (0 = lasting) acts in two ways:
//! - on the turn itself (approval, output, running cost, cholera imports): in the season of the
//!   news and the `n - 1` following seasons ([`turn_active`]);
//! - on decisions taken after reading the news (research cost and time, the capital cost of a
//!   law): in the `n` planning rounds after the season of the news ([`plan_active`]).
//!
//! Units: money factors are dimensionless multipliers, approval in target points (0 to 100
//! scale, see `groups.rs`), reputation and relation in points of their 0 to 100 and -100 to 100
//! scales, time in seasons.

use serde::Deserialize;

use crate::data::{Config, Status};
use crate::groups::Shock;
use crate::state::CountryState;

/// A calendar date `(year, month, day)`; tuples compare in calendar order.
pub type Ymd = (i32, u32, u32);

/// Parse `YYYY-MM-DD`.
pub fn parse_date(text: &str) -> Result<Ymd, String> {
    let bad = || format!("date '{text}' is not YYYY-MM-DD");
    let mut it = text.split('-');
    let y: i32 = it.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
    let m: u32 = it.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
    let d: u32 = it.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
    if it.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return Err(bad());
    }
    Ok((y, m, d))
}

/// One effect of an event on the game.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Effect {
    /// Shift of the approval target of one group (`group`) or of all (no group), target points.
    Approval {
        #[serde(default)]
        group: Option<String>,
        points: f64,
        seasons: u32,
    },
    /// Factor on economic output (below 1: a recession) while active; output recovers through
    /// the gap smoothing of `economy.rs` afterwards.
    Output { factor: f64, seasons: u32 },
    /// Lasting factor on potential output (applied once when the event fires).
    Potential { factor: f64 },
    /// Factor on the running cost of the water network and the operation of projects (energy and
    /// material prices).
    RunningCost { factor: f64, seasons: u32 },
    /// One-off change of the international reputation (0 to 100).
    Reputation { points: f64 },
    /// One-off change of the relation with the listed neighbours (empty: all).
    Relation {
        #[serde(default)]
        neighbours: Vec<String>,
        points: f64,
    },
    /// Factor on the political capital needed to enact the listed laws (policy ids).
    LawCapital {
        policies: Vec<String>,
        factor: f64,
        seasons: u32,
    },
    /// Factor on the cost of the listed research nodes (knowledge tree ids).
    ResearchCost {
        nodes: Vec<String>,
        factor: f64,
        seasons: u32,
    },
    /// Factor on the research time of the listed nodes (seasons, rounded, at least 1).
    ResearchTime {
        nodes: Vec<String>,
        factor: f64,
        seasons: u32,
    },
    /// The node can be researched from this event on (the technology exists from this news;
    /// the node's `earliest_year` stays the lower bound).
    ResearchOpen { node: String },
    /// Factor on the expected cholera imports (`epidemic.rs`).
    CholeraImports { factor: f64, seasons: u32 },
}

/// A dated historic event.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldEvent {
    pub id: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    /// Importance on the front page: 3 lead story, 2 story, 1 short item.
    pub weight: u32,
    /// Short label for the "why" panel and the archive.
    pub label: String,
    pub headline: String,
    /// Subheadline.
    #[serde(default)]
    pub deck: String,
    pub story: String,
    #[serde(default)]
    pub effect: Vec<Effect>,
    /// Why the effects and their size.
    pub reason: String,
    pub source: String,
    pub status: Status,
    /// A fact fixed before `known_until` for a later date (for example a launch date).
    #[serde(default)]
    pub scheduled: bool,
}

impl WorldEvent {
    pub fn ymd(&self) -> Ymd {
        parse_date(&self.date).unwrap_or((0, 1, 1))
    }
    pub fn year(&self) -> i32 {
        self.ymd().0
    }

    /// Whether the size of an effect is an estimate of the game: all but the opening of a technology, which is a date, and the running
    /// cost, whose size follows recorded prices (`docs/modules/events.md`).
    pub fn assumes(&self) -> bool {
        let recorded =
            |e: &Effect| matches!(e, Effect::ResearchOpen { .. } | Effect::RunningCost { .. });
        !self.effect.iter().all(recorded)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EventsHead {
    known_until: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EventsFile {
    news: EventsHead,
    #[serde(default)]
    event: Vec<WorldEvent>,
}

/// The events of one game: the common table plus the region's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldEvents {
    /// Sorted by date.
    pub events: Vec<WorldEvent>,
}

impl WorldEvents {
    /// Parse the common and the region table (either may be empty text = no table).
    pub fn from_strs(common: &str, region: &str) -> Result<WorldEvents, String> {
        let mut events = Vec::new();
        for (name, text) in [("common", common), ("region", region)] {
            if text.trim().is_empty() {
                continue;
            }
            let f: EventsFile =
                toml::from_str(text).map_err(|e| format!("world_events.toml ({name}): {e}"))?;
            let until = parse_date(&f.news.known_until)
                .map_err(|e| format!("world_events.toml ({name}): known_until: {e}"))?;
            for ev in f.event {
                let d = parse_date(&ev.date).map_err(|e| format!("event {}: {e}", ev.id))?;
                if d > until && !ev.scheduled {
                    return Err(format!(
                        "event {}: dated after known_until {} and not scheduled",
                        ev.id, f.news.known_until
                    ));
                }
                events.push(ev);
            }
        }
        events.sort_by(|a, b| a.ymd().cmp(&b.ymd()).then(a.id.cmp(&b.id)));
        Ok(WorldEvents { events })
    }

    pub fn get(&self, id: &str) -> Option<&WorldEvent> {
        self.events.iter().find(|e| e.id == id)
    }

    /// Checks texts, provenance, references and that every effect stays modest.
    pub fn validate(&self, cfg: &Config) -> Vec<String> {
        let mut errs = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for ev in &self.events {
            let id = &ev.id;
            if !seen.insert(id.as_str()) {
                errs.push(format!("event {id}: duplicate id"));
            }
            for (what, text) in [
                ("label", &ev.label),
                ("headline", &ev.headline),
                ("story", &ev.story),
                ("reason", &ev.reason),
                ("source", &ev.source),
            ] {
                if text.trim().is_empty() {
                    errs.push(format!("event {id}: empty {what}"));
                }
            }
            if !(1..=3).contains(&ev.weight) {
                errs.push(format!("event {id}: weight must be 1 to 3"));
            }
            for e in &ev.effect {
                if let Err(m) = check_effect(cfg, e) {
                    errs.push(format!("event {id}: {m}"));
                }
            }
        }
        errs
    }

    /// Research nodes named by the effects (to check against the knowledge tree).
    pub fn research_nodes(&self) -> Vec<(&str, &str)> {
        let mut out = Vec::new();
        for ev in &self.events {
            for e in &ev.effect {
                match e {
                    Effect::ResearchCost { nodes, .. } | Effect::ResearchTime { nodes, .. } => {
                        out.extend(nodes.iter().map(|n| (ev.id.as_str(), n.as_str())));
                    }
                    Effect::ResearchOpen { node } => out.push((ev.id.as_str(), node.as_str())),
                    _ => {}
                }
            }
        }
        out
    }
}

/// Bounds that keep every effect modest (game design, docs/modules/events.md).
fn check_effect(cfg: &Config, e: &Effect) -> Result<(), String> {
    fn within(what: &str, v: f64, lo: f64, hi: f64) -> Result<(), String> {
        if (lo..=hi).contains(&v) {
            Ok(())
        } else {
            Err(format!("{what} {v} outside {lo} to {hi}"))
        }
    }
    fn seasons_ok(n: u32) -> Result<(), String> {
        if n <= 60 {
            Ok(())
        } else {
            Err(format!("{n} seasons is longer than 15 years"))
        }
    }
    match e {
        Effect::Approval {
            group,
            points,
            seasons,
        } => {
            if let Some(g) = group
                && cfg.group(g).is_none()
            {
                return Err(format!("unknown group {g}"));
            }
            within("approval points", *points, -8.0, 8.0)?;
            if *seasons == 0 {
                return Err("an approval shift needs a duration".into());
            }
            seasons_ok(*seasons)
        }
        Effect::Output { factor, seasons } => {
            within("output factor", *factor, 0.9, 1.03)?;
            if *seasons == 0 {
                return Err("an output change needs a duration (use potential)".into());
            }
            seasons_ok(*seasons)
        }
        Effect::Potential { factor } => within("potential factor", *factor, 0.97, 1.03),
        Effect::RunningCost { factor, seasons } => {
            within("running cost factor", *factor, 0.8, 1.3)?;
            seasons_ok(*seasons)
        }
        Effect::Reputation { points } => within("reputation points", *points, -10.0, 10.0),
        Effect::Relation { neighbours, points } => {
            for n in neighbours {
                if cfg.neighbour(n).is_none() {
                    return Err(format!("unknown neighbour {n}"));
                }
            }
            within("relation points", *points, -25.0, 25.0)
        }
        Effect::LawCapital {
            policies,
            factor,
            seasons,
        } => {
            for p in policies {
                if cfg.policy(p).is_none() {
                    return Err(format!("unknown policy {p}"));
                }
            }
            within("law capital factor", *factor, 0.6, 1.3)?;
            seasons_ok(*seasons)
        }
        Effect::ResearchCost {
            nodes,
            factor,
            seasons,
        }
        | Effect::ResearchTime {
            nodes,
            factor,
            seasons,
        } => {
            if nodes.is_empty() {
                return Err("research effect without nodes".into());
            }
            within("research factor", *factor, 0.5, 1.3)?;
            seasons_ok(*seasons)
        }
        Effect::ResearchOpen { node } => {
            if node.is_empty() {
                Err("research_open without node".into())
            } else {
                Ok(())
            }
        }
        Effect::CholeraImports { factor, seasons } => {
            within("cholera import factor", *factor, 0.5, 4.0)?;
            if *seasons == 0 {
                return Err("cholera imports need a duration".into());
            }
            seasons_ok(*seasons)
        }
    }
}

/// An event that has happened in the campaign.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Fired {
    pub id: String,
    /// Season index of the news; `None` for events before the campaign start.
    pub season: Option<u32>,
}

/// Whether an effect of `seasons` acts on the turn of season `now` (news in season `fired`).
pub fn turn_active(fired: Option<u32>, now: u32, seasons: u32) -> bool {
    match fired {
        None => false,
        Some(f) => now >= f && (seasons == 0 || now < f + seasons),
    }
}

/// Whether an effect of `seasons` acts on decisions made before the turn of season `now`,
/// that is after reading the news of season `fired` (past events: lasting effects only).
pub fn plan_active(fired: Option<u32>, now: u32, seasons: u32) -> bool {
    match fired {
        None => seasons == 0,
        Some(f) => now > f && (seasons == 0 || now <= f + seasons),
    }
}

/// Ids of the events dated in `[start, end)`, in date order.
pub fn due(cfg: &Config, start: Ymd, end: Ymd) -> Vec<String> {
    cfg.world_events
        .events
        .iter()
        .filter(|e| {
            let d = e.ymd();
            d >= start && d < end
        })
        .map(|e| e.id.clone())
        .collect()
}

/// Records the events dated before the campaign start (`start`): they have happened, so their
/// lasting research and law effects count; nothing else applies.
pub fn record_past(cfg: &Config, st: &mut CountryState, start: Ymd) {
    for e in cfg.world_events.events.iter().filter(|e| e.ymd() < start) {
        if !st.world_events.iter().any(|f| f.id == e.id) {
            st.world_events.push(Fired {
                id: e.id.clone(),
                season: None,
            });
        }
    }
}

/// Fires the events `ids` in the season `st.season`: records them and applies the one-off
/// effects (potential output, reputation, relations). Unknown or already fired ids are skipped.
/// Returns the ids fired.
pub fn fire(cfg: &Config, st: &mut CountryState, ids: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for id in ids {
        let Some(ev) = cfg.world_events.get(id) else {
            continue;
        };
        if st.world_events.iter().any(|f| &f.id == id) {
            continue;
        }
        st.world_events.push(Fired {
            id: id.clone(),
            season: Some(st.season),
        });
        for e in &ev.effect {
            match e {
                Effect::Potential { factor } if cfg.gdp.is_none() => {
                    st.potential_gdp_meur_year *= factor;
                }
                Effect::Reputation { points } => {
                    st.reputation = (st.reputation + points).clamp(0.0, 100.0);
                }
                Effect::Relation { neighbours, points } => {
                    for n in &mut st.neighbours {
                        if neighbours.is_empty() || neighbours.contains(&n.id) {
                            n.relation = (n.relation + points).clamp(-100.0, 100.0);
                        }
                    }
                }
                _ => {}
            }
        }
        out.push(id.clone());
    }
    out
}

/// The effects of the fired events with their firing season.
fn active<'a>(
    cfg: &'a Config,
    st: &'a CountryState,
) -> impl Iterator<Item = (Option<u32>, &'a WorldEvent, &'a Effect)> {
    st.world_events
        .iter()
        .filter_map(move |f| cfg.world_events.get(&f.id).map(|ev| (f.season, ev)))
        .flat_map(|(season, ev)| ev.effect.iter().map(move |e| (season, ev, e)))
}

/// Approval shocks of the season `st.season`, labelled with the event's label.
pub fn shocks(cfg: &Config, st: &CountryState) -> Vec<Shock> {
    active(cfg, st)
        .filter_map(|(f, ev, e)| match e {
            Effect::Approval {
                group,
                points,
                seasons,
            } if turn_active(f, st.season, *seasons) => Some(Shock {
                label: ev.label.clone(),
                group: group.clone(),
                points: *points,
            }),
            _ => None,
        })
        .collect()
}

/// Share of output lost to the events of the season (0 to 0.1; negative for a boom).
///
/// Zero in the years a historic GDP series observes (`gdp.rs`): the recessions and booms of the
/// events are already in the series and must not count twice.
pub fn output_loss(cfg: &Config, st: &CountryState) -> f64 {
    if cfg.gdp.as_ref().is_some_and(|g| g.is_observed(st.year())) {
        return 0.0;
    }
    active(cfg, st)
        .filter_map(|(f, _, e)| match e {
            Effect::Output { factor, seasons } if turn_active(f, st.season, *seasons) => {
                Some(1.0 - factor)
            }
            _ => None,
        })
        .sum()
}

fn product(it: impl Iterator<Item = f64>) -> f64 {
    it.fold(1.0, |a, b| a * b)
}

/// Factor on the running cost of the network in the season `st.season`.
pub fn running_cost_factor(cfg: &Config, st: &CountryState) -> f64 {
    product(active(cfg, st).filter_map(|(f, _, e)| match e {
        Effect::RunningCost { factor, seasons } if turn_active(f, st.season, *seasons) => {
            Some(*factor)
        }
        _ => None,
    }))
}

/// Factor on the expected cholera imports of the season `st.season`.
pub fn cholera_import_factor(cfg: &Config, st: &CountryState) -> f64 {
    product(active(cfg, st).filter_map(|(f, _, e)| match e {
        Effect::CholeraImports { factor, seasons } if turn_active(f, st.season, *seasons) => {
            Some(*factor)
        }
        _ => None,
    }))
}

/// Factor on the political capital needed to enact the law `policy` (decided before the turn of
/// `st.season`).
pub fn law_capital_factor(cfg: &Config, st: &CountryState, policy: &str) -> f64 {
    product(active(cfg, st).filter_map(|(f, _, e)| match e {
        Effect::LawCapital {
            policies,
            factor,
            seasons,
        } if policies.iter().any(|p| p == policy) && plan_active(f, st.season, *seasons) => {
            Some(*factor)
        }
        _ => None,
    }))
}

/// Factor on the cost of the research node `node` (research started now).
pub fn research_cost_factor(cfg: &Config, st: &CountryState, node: &str) -> f64 {
    product(active(cfg, st).filter_map(|(f, _, e)| match e {
        Effect::ResearchCost {
            nodes,
            factor,
            seasons,
        } if nodes.iter().any(|n| n == node) && plan_active(f, st.season, *seasons) => {
            Some(*factor)
        }
        _ => None,
    }))
}

/// Research time of `node` in seasons for a base of `base` seasons (rounded, at least 1).
pub fn research_seasons(cfg: &Config, st: &CountryState, node: &str, base: u32) -> u32 {
    let f = product(active(cfg, st).filter_map(|(f, _, e)| match e {
        Effect::ResearchTime {
            nodes,
            factor,
            seasons,
        } if nodes.iter().any(|n| n == node) && plan_active(f, st.season, *seasons) => {
            Some(*factor)
        }
        _ => None,
    }));
    ((f64::from(base.max(1)) * f).round() as u32).max(1)
}

/// The event that opens the node `node`, if the table has one.
pub fn opening_event<'a>(cfg: &'a Config, node: &str) -> Option<&'a WorldEvent> {
    cfg.world_events.events.iter().find(|ev| {
        ev.effect
            .iter()
            .any(|e| matches!(e, Effect::ResearchOpen { node: n } if n == node))
    })
}

/// `Some(event)` when the node waits for its opening event, which has not happened yet.
pub fn research_waits_for<'a>(
    cfg: &'a Config,
    st: &CountryState,
    node: &str,
) -> Option<&'a WorldEvent> {
    opening_event(cfg, node).filter(|ev| !st.world_events.iter().any(|f| f.id == ev.id))
}

fn duration(seasons: u32) -> String {
    match seasons {
        0 => "lasting".into(),
        1 => "for 1 season".into(),
        n if n % 4 == 0 && n >= 8 => format!("for {} years", n / 4),
        n => format!("for {n} seasons"),
    }
}

/// Change in whole percent; a small one that is no whole number with a decimal.
fn percent(factor: f64) -> String {
    let p = (factor - 1.0) * 100.0;
    let digits = usize::from(p.abs() < 3.0 && (p - p.round()).abs() > 0.05);
    let sign = if p >= 0.0 { '+' } else { '-' };
    format!("{sign}{:.digits$} %", p.abs())
}

fn signed(points: f64) -> String {
    if points >= 0.0 {
        format!("+{points:.0}")
    } else {
        format!("-{:.0}", -points)
    }
}

/// Player-facing lines of the effects of `ev` ("what it means in the game"). `node_name` gives
/// the name of a research node.
pub fn effect_lines(
    cfg: &Config,
    ev: &WorldEvent,
    node_name: &dyn Fn(&str) -> String,
) -> Vec<String> {
    let names = |ids: &[String]| {
        ids.iter()
            .map(|i| node_name(i))
            .collect::<Vec<_>>()
            .join(", ")
    };
    ev.effect
        .iter()
        .map(|e| match e {
            Effect::Approval {
                group,
                points,
                seasons,
            } => {
                let who = group
                    .as_deref()
                    .and_then(|g| cfg.group(g))
                    .map_or("All groups".to_string(), |g| g.name.clone());
                format!(
                    "{who}: approval {} ({})",
                    signed(*points),
                    duration(*seasons)
                )
            }
            Effect::Output { .. } | Effect::Potential { .. } if cfg.gdp.is_some() => {
                "Economic output: already in the historic record".to_string()
            }
            Effect::Output { factor, seasons } => {
                format!(
                    "Economic output {} ({})",
                    percent(*factor),
                    duration(*seasons)
                )
            }
            Effect::Potential { factor } => {
                format!("Economic potential {} (lasting)", percent(*factor))
            }
            Effect::RunningCost { factor, seasons } => format!(
                "Running cost of the water network {} ({})",
                percent(*factor),
                duration(*seasons)
            ),
            Effect::Reputation { points } => {
                format!("International reputation {}", signed(*points))
            }
            Effect::Relation { neighbours, points } => {
                let who = if neighbours.is_empty() {
                    "all neighbours".to_string()
                } else {
                    neighbours
                        .iter()
                        .map(|n| cfg.neighbour(n).map_or(n.clone(), |d| d.name.clone()))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                format!("Relations with {who} {}", signed(*points))
            }
            Effect::LawCapital {
                policies,
                factor,
                seasons,
            } => {
                let laws = policies
                    .iter()
                    .map(|p| cfg.policy(p).map_or(p.clone(), |d| d.name.clone()))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "Political capital to pass {laws}: {} ({})",
                    percent(*factor),
                    duration(*seasons)
                )
            }
            Effect::ResearchCost {
                nodes,
                factor,
                seasons,
            } => format!(
                "Research cost {} ({}): {}",
                percent(*factor),
                duration(*seasons),
                names(nodes)
            ),
            Effect::ResearchTime {
                nodes,
                factor,
                seasons,
            } => format!(
                "Research time {} ({}): {}",
                percent(*factor),
                duration(*seasons),
                names(nodes)
            ),
            Effect::ResearchOpen { node } => format!("New research available: {}", node_name(node)),
            Effect::CholeraImports { factor, seasons } => format!(
                "Risk of imported cholera {} ({})",
                percent(*factor),
                duration(*seasons)
            ),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;
    use crate::turn::{Decisions, Event};
    use crate::{SeasonSummary, resolve_turn};
    use upstream_sim::observe::knowledge::KnowledgeTree;

    fn run_with(cfg: &Config, st: &CountryState, ids: &[&str]) -> crate::TurnResult {
        let d = Decisions {
            world_events: ids.iter().map(|s| s.to_string()).collect(),
            ..Decisions::default()
        };
        resolve_turn(cfg, st, &SeasonSummary::calm(7.0e6), &d)
    }

    #[test]
    fn shipped_tables_load_with_dated_sourced_events() {
        let cfg = test_config();
        let n = cfg.world_events.events.len();
        assert!((25..=45).contains(&n), "{n} events");
        let mut prev = (0, 0, 0);
        for ev in &cfg.world_events.events {
            let d = parse_date(&ev.date).unwrap();
            assert!(d >= prev, "sorted by date");
            prev = d;
            assert!((1950..=2025).contains(&d.0), "{} {}", ev.id, ev.date);
            assert!(
                ev.source.contains("http") || ev.source.contains("doi"),
                "{}",
                ev.id
            );
        }
        // Most events act on the game; at most a few are news only.
        let news_only = cfg
            .world_events
            .events
            .iter()
            .filter(|e| e.effect.is_empty())
            .count();
        assert!(news_only <= 2, "{news_only} events without effect");
    }

    #[test]
    fn research_effects_name_real_nodes_and_open_them_in_their_year() {
        let cfg = test_config();
        let tree = KnowledgeTree::default_tree();
        for (ev, node) in cfg.world_events.research_nodes() {
            assert!(tree.node(node).is_some(), "event {ev}: unknown node {node}");
        }
        for ev in &cfg.world_events.events {
            for e in &ev.effect {
                if let Effect::ResearchOpen { node } = e {
                    let n = tree.node(node).unwrap();
                    assert_eq!(ev.year(), n.earliest_year, "{} opens {node}", ev.id);
                    assert_eq!(
                        opening_event(&cfg, node).map(|x| x.id.as_str()),
                        Some(ev.id.as_str()),
                        "one opening event per node"
                    );
                }
            }
        }
    }

    #[test]
    fn effects_outside_the_modest_bounds_are_rejected() {
        let base = test_config();
        let head = "[news]\nknown_until = \"2025-12-31\"\n";
        let ev = |effect: &str| {
            format!(
                "{head}[[event]]\nid = \"x\"\ndate = \"1960-01-01\"\nweight = 2\nlabel = \"X\"\nheadline = \"H\"\nstory = \"S\"\nreason = \"R\"\nsource = \"https://example.org\"\nstatus = \"estimated\"\n[[event.effect]]\n{effect}\n"
            )
        };
        let ok = base
            .clone()
            .with_world_events(&ev("kind = \"output\"\nfactor = 0.97\nseasons = 4"), "");
        assert!(ok.is_ok(), "{:?}", ok.err());
        for bad in [
            "kind = \"output\"\nfactor = 0.5\nseasons = 4",
            "kind = \"approval\"\npoints = 30.0\nseasons = 4",
            "kind = \"approval\"\ngroup = \"nobody\"\npoints = 3.0\nseasons = 4",
            "kind = \"research_cost\"\nnodes = []\nfactor = 0.9\nseasons = 0",
            "kind = \"relation\"\nneighbours = [\"atlantis\"]\npoints = 5.0",
            "kind = \"law_capital\"\npolicies = [\"tariff\"]\nfactor = 0.1\nseasons = 4",
        ] {
            assert!(
                base.clone().with_world_events(&ev(bad), "").is_err(),
                "accepted: {bad}"
            );
        }
        // No invented future: an event after known_until needs `scheduled`.
        let future = ev("kind = \"reputation\"\npoints = 1.0").replace("1960-01-01", "2031-06-01");
        assert!(base.clone().with_world_events(&future, "").is_err());
        let scheduled = future.replace(
            "status = \"estimated\"",
            "status = \"estimated\"\nscheduled = true",
        );
        assert!(base.clone().with_world_events(&scheduled, "").is_ok());
    }

    #[test]
    fn due_takes_the_events_of_the_season_window() {
        let cfg = test_config();
        // Autumn 1957 (September to November): Sputnik, not the IGY (July).
        assert_eq!(due(&cfg, (1957, 9, 1), (1957, 12, 1)), vec!["sputnik"]);
        // Winter 1979 (December 1978 to February 1979): two events, in date order.
        assert_eq!(
            due(&cfg, (1978, 12, 1), (1979, 3, 1)),
            vec!["oil_crisis_1979", "climate_conference_1979"]
        );
        assert!(due(&cfg, (1951, 3, 1), (1951, 6, 1)).is_empty());
    }

    #[test]
    fn duration_semantics() {
        // Turn effects: the season of the news and the next n - 1.
        assert!(turn_active(Some(10), 10, 2));
        assert!(turn_active(Some(10), 11, 2));
        assert!(!turn_active(Some(10), 12, 2));
        assert!(!turn_active(Some(10), 9, 0));
        assert!(!turn_active(None, 5, 0));
        // Plan effects: the n planning rounds after the news.
        assert!(!plan_active(Some(10), 10, 2));
        assert!(plan_active(Some(10), 11, 2));
        assert!(plan_active(Some(10), 12, 2));
        assert!(!plan_active(Some(10), 13, 2));
        assert!(plan_active(Some(10), 500, 0));
        assert!(plan_active(None, 5, 0) && !plan_active(None, 5, 4));
    }

    #[test]
    fn firing_reports_once_and_applies_one_off_effects() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let r = run_with(&cfg, &st, &["state_treaty", "no_such_event"]);
        assert!(r.events.contains(&Event::WorldEvent {
            id: "state_treaty".into()
        }));
        assert_eq!(r.state.world_events.len(), 1);
        assert!((r.state.reputation - (st.reputation + 5.0)).abs() < 1e-9);
        // A second firing of the same id does nothing.
        let r2 = run_with(&cfg, &r.state, &["state_treaty"]);
        assert!(
            !r2.events
                .iter()
                .any(|e| matches!(e, Event::WorldEvent { .. }))
        );
        assert!((r2.state.reputation - r.state.reputation).abs() < 1e-9);
        // Relations: only the named neighbours.
        // (directly: the turn lets relations drift afterwards).
        let mut s3 = st.clone();
        fire(&cfg, &mut s3, &["iron_curtain".to_string()]);
        for (a, b) in st.neighbours.iter().zip(&s3.neighbours) {
            let want = if ["czechia", "slovakia", "hungary", "slovenia"].contains(&a.id.as_str()) {
                10.0
            } else {
                0.0
            };
            assert!((b.relation - a.relation - want).abs() < 1e-9, "{}", a.id);
        }
    }

    #[test]
    fn approval_shock_is_in_the_why_panel_while_it_lasts() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        let label = cfg.world_events.get("zwentendorf").unwrap().label.clone();
        let mut seen = Vec::new();
        for s in 0..10 {
            let ids: &[&str] = if s == 0 { &["zwentendorf"] } else { &[] };
            let r = run_with(&cfg, &st, ids);
            let env = r
                .why
                .groups
                .iter()
                .find(|g| g.id == "environmentalists")
                .unwrap();
            seen.push(
                env.contributions
                    .iter()
                    .any(|c| c.cause == crate::groups::Cause::Event(label.clone())),
            );
            st = r.state;
        }
        // 8 seasons for the environmentalists, then gone.
        assert_eq!(
            seen,
            [true, true, true, true, true, true, true, true, false, false]
        );
    }

    #[test]
    fn recession_lowers_output_and_it_recovers() {
        // Without a historic series the event cuts output.
        let mut cfg = test_config();
        cfg.gdp = None;
        let (mut a, mut b) = (CountryState::new(&cfg, 1), CountryState::new(&cfg, 1));
        let mut gaps = Vec::new();
        for s in 0..16 {
            let ids: &[&str] = if s == 0 { &["financial_crisis"] } else { &[] };
            a = run_with(&cfg, &a, ids).state;
            b = run_with(&cfg, &b, &[]).state;
            gaps.push(1.0 - a.gdp_meur_year / b.gdp_meur_year);
        }
        let worst = gaps.iter().cloned().fold(0.0, f64::max);
        assert!(worst > 0.01 && worst < 0.04, "worst gap {worst}");
        assert!(*gaps.last().unwrap() < 0.2 * worst, "recovery {gaps:?}");
    }

    #[test]
    fn events_do_not_cut_output_again_where_the_series_observes_it() {
        let cfg = test_config();
        assert!(cfg.gdp.is_some());
        let (mut a, mut b) = (CountryState::new(&cfg, 1), CountryState::new(&cfg, 1));
        for s in 0..16 {
            let ids: &[&str] = if s == 0 { &["financial_crisis"] } else { &[] };
            a = run_with(&cfg, &a, ids).state;
            b = run_with(&cfg, &b, &[]).state;
            assert!((a.gdp_meur_year / b.gdp_meur_year - 1.0).abs() < 1e-12);
        }
        assert_eq!(output_loss(&cfg, &a), 0.0);
        // Potential effects are skipped as well; the other effects still fire.
        let mut st = CountryState::new(&cfg, 1);
        let p0 = st.potential_gdp_meur_year;
        fire(&cfg, &mut st, &["eu_accession".to_string()]);
        assert_eq!(st.potential_gdp_meur_year, p0);
        assert!(!shocks(&cfg, &st).is_empty());
    }

    #[test]
    fn oil_crisis_raises_running_cost_for_its_duration() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let base = run_with(&cfg, &st, &[]).budget.network_opex;
        let r = run_with(&cfg, &st, &["oil_crisis_1973"]);
        assert!((r.budget.network_opex / base - 1.01).abs() < 1e-9);
        let mut s = r.state;
        for _ in 0..7 {
            s = run_with(&cfg, &s, &[]).state;
        }
        assert!((running_cost_factor(&cfg, &s) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn research_and_law_factors_apply_after_the_news() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        assert_eq!(research_cost_factor(&cfg, &st, "grace"), 1.0);
        assert_eq!(research_seasons(&cfg, &st, "grace", 5), 5);
        assert!(research_waits_for(&cfg, &st, "grace").is_some());
        let s = run_with(&cfg, &st, &["sputnik", "grace"]).state;
        assert!((research_cost_factor(&cfg, &s, "grace") - 0.9).abs() < 1e-12);
        assert_eq!(research_seasons(&cfg, &s, "grace", 5), 4);
        assert_eq!(research_seasons(&cfg, &s, "nmhs", 6), 6);
        assert!(research_waits_for(&cfg, &s, "grace").is_none());
        // Law capital: Earth Day lowers the env-flow cost for 8 planning rounds.
        let def = cfg.policy("env_flow").unwrap();
        let mut s = run_with(&cfg, &st, &["earth_day"]).state;
        let after = crate::policy::enact_capital_cost(&cfg, &s, def, def.max, None);
        let mut plain = s.clone();
        plain.world_events.clear();
        let before = crate::policy::enact_capital_cost(&cfg, &plain, def, def.max, None);
        assert!((after / before - 0.85).abs() < 1e-9);
        for _ in 0..8 {
            s = run_with(&cfg, &s, &[]).state;
        }
        assert_eq!(law_capital_factor(&cfg, &s, "env_flow"), 1.0);
    }

    #[test]
    fn past_events_keep_only_lasting_research_and_law_effects() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        record_past(&cfg, &mut st, (1966, 3, 1));
        assert!(st.world_events.iter().all(|f| f.season.is_none()));
        // Lasting: Sputnik's satellite discount; temporary: the IHD discount (1965) does not count.
        assert!((research_cost_factor(&cfg, &st, "swot") - 0.9).abs() < 1e-12);
        assert_eq!(research_cost_factor(&cfg, &st, "stream_gauges"), 1.0);
        assert!(research_waits_for(&cfg, &st, "wmo_exchange").is_none());
        assert!(shocks(&cfg, &st).is_empty());
        assert_eq!(output_loss(&cfg, &st), 0.0);
        let before = st.reputation;
        let r = run_with(&cfg, &st, &["state_treaty"]);
        assert_eq!(r.state.reputation, before, "past events do not fire again");
    }

    #[test]
    fn neighbour_cholera_outbreak_raises_imports_for_two_seasons() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let base = crate::epidemic::expected_imports(&cfg, &st);
        let mut s = st.clone();
        crate::world_events::fire(&cfg, &mut s, &["naples_cholera".to_string()]);
        let up = crate::epidemic::expected_imports(&cfg, &s);
        assert!((up / base - 3.0).abs() < 1e-9);
        s.season += 2;
        assert_eq!(cholera_import_factor(&cfg, &s), 1.0);
    }

    #[test]
    fn small_changes_show_a_decimal() {
        let texts = [1.013, 1.01, 0.98, 1.2, 1.006].map(percent);
        assert_eq!(texts, ["+1.3 %", "+1 %", "-2 %", "+20 %", "+0.6 %"]);
    }

    #[test]
    fn effect_lines_are_player_facing() {
        let mut cfg = test_config();
        // With a historic series the output lines say so instead of promising a cut.
        let tree = KnowledgeTree::default_tree();
        let nm = |id: &str| tree.node(id).map_or(id.to_string(), |n| n.name.clone());
        let l = effect_lines(&cfg, cfg.world_events.get("oil_crisis_1973").unwrap(), &nm);
        assert_eq!(l[1], "Economic output: already in the historic record");
        cfg.gdp = None;
        let tree = KnowledgeTree::default_tree();
        let name = |id: &str| tree.node(id).map_or(id.to_string(), |n| n.name.clone());
        let lines = effect_lines(
            &cfg,
            cfg.world_events.get("oil_crisis_1973").unwrap(),
            &name,
        );
        assert_eq!(
            lines,
            vec![
                "Running cost of the water network +1 % (for 2 years)",
                "Economic output -2 % (for 6 seasons)"
            ]
        );
        let l = effect_lines(&cfg, cfg.world_events.get("landsat1").unwrap(), &name);
        assert_eq!(
            l,
            vec![format!(
                "New research available: {}",
                name("surface_water_mapping")
            )]
        );
        for ev in &cfg.world_events.events {
            for line in effect_lines(&cfg, ev, &name) {
                assert!(!line.contains('_'), "raw id in '{line}'");
            }
        }
    }
}
