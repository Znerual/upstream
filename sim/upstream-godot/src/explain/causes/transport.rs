//! Page of the closed and slow roads, railways and river sections (`upstream_game::economy2::transport`): which lines the simulated weather
//! closed, for how long, which it only slowed, what it cost the economy, and what kind of evidence every rule behind it has. The text says that the closures are drawn by chance from a rule: which line a storm closes
//! is not known. Tonnes of single lines are not shown.

use upstream_game::economy2::{
    self,
    rules::{Sourced, Status},
    shock::TRANSPORT,
    transport::{
        closures::Cause,
        effect::{SlowedLink, TransportReport},
        graph::Mode,
        rules::{DayClass, TransportRules},
        view::{ClosureView, LinkView},
    },
};

use super::{Builder, Link, MOST, Page, cause_exists, has_structure, meur};
use crate::actions::{closure_word, slow_word};
use crate::explain::Ctx;
use crate::explain::fog::Source;

/// Slow lines named on the page.
const SLOW: usize = 3;

/// A line was closed for more than some hours.
pub(super) fn has_closed(ctx: &Ctx) -> bool {
    let report = ctx.outcome.turn.economy2.as_ref();
    let closed = report.and_then(|r| r.transport.as_ref()).map(|t| &t.closed);
    closed.is_some_and(|c| c.iter().any(|c| !c.is_brief()))
}

/// The page `transport`; `None` without a closed, blocked or slow line in the season.
pub(super) fn page(b: &Builder) -> Option<Page> {
    let model = economy2::model(b.ctx.campaign.config())?;
    if !has_structure(b.ctx)? {
        return None;
    }
    let report = b.ctx.outcome.turn.economy2.as_ref()?;
    let lost = report
        .losses
        .as_ref()
        .map_or(0.0, |l| l.causes()[TRANSPORT]);
    let view = TransportView {
        links: model.transport_links(report),
        report: report.transport.as_ref()?,
        lost,
        active: report.active,
        rules: model.transport.as_ref().map(|t| &t.transport.rules),
    };
    b.transport(&view)
}

/// What the page needs of the closed lines.
pub(in crate::explain) struct TransportView<'a> {
    pub links: Vec<LinkView<'a>>,
    pub report: &'a TransportReport,
    /// Lost value added by closed and slow lines, million EUR.
    pub lost: f64,
    /// False: a year of the record, whose output does not change.
    pub active: bool,
    pub rules: Option<&'a TransportRules>,
}

/// The cost of the slow lines by what slowed them: the parts of the country follow those with the transit.
fn slow_figures(links: &[LinkView], slow: f64) -> Vec<(&'static str, f64)> {
    let mut sums = [
        ("figure.slow_road_snow", 0.0),
        ("figure.slow_rail_snow", 0.0),
        ("figure.slow_rail_heat", 0.0),
        ("figure.slow_rail_cold", 0.0),
    ];
    for l in links {
        for s in &l.slowed {
            let k = match (s.cause, l.mode) {
                (Cause::Heat, _) => 2,
                (Cause::Cold, _) => 3,
                (_, Mode::Rail) => 1,
                _ => 0,
            };
            sums[k].1 += s.extra_meur;
        }
    }
    let all: f64 = sums.iter().map(|s| s.1).sum();
    sums.iter()
        .filter(|s| s.1 > 0.0)
        .map(|s| (s.0, slow * s.1 / all))
        .collect()
}

impl Builder<'_, '_> {
    pub(in crate::explain) fn transport(&self, v: &TransportView) -> Option<Page> {
        let mut closed: Vec<(&LinkView, &ClosureView)> = v
            .links
            .iter()
            .flat_map(|l| l.closures.iter().map(move |c| (l, c)))
            .collect();
        let blocked: usize = v.links.iter().map(|l| l.blocked.len()).sum();
        let mut slowed: Vec<(&LinkView, &SlowedLink)> = v
            .links
            .iter()
            .flat_map(|l| l.slowed.iter().map(move |s| (l, s)))
            .collect();
        if closed.is_empty() && blocked == 0 && slowed.is_empty() && v.report.works_meur <= 0.0 {
            return None;
        }
        slowed.sort_by(|a, b| b.1.extra_meur.total_cmp(&a.1.extra_meur));
        // The costliest first, then the longest.
        closed.sort_by(|a, b| {
            let key = |c: &ClosureView| (c.extra_meur, c.days_now);
            let ((x, d), (y, e)) = (key(a.1), key(b.1));
            y.total_cmp(&x).then(e.total_cmp(&d))
        });
        let lines = v.links.iter().filter(|l| !l.closures.is_empty()).count();
        let slow = v.report.delay_meur.min(v.lost);
        let works = v.report.works_meur.min(v.lost - slow).max(0.0);
        let lost = v.lost - slow - works;
        let (n, total) = (lines.to_string(), meur(lost));
        let values = [("n", n.as_str()), ("total", total.as_str())];
        let mut page = self.page("transport", &values, Vec::new());
        if closed.is_empty() {
            page.text = self.ctx.text("transport.none", &[]);
        }
        let slow_lines = v.links.iter().filter(|l| !l.slowed.is_empty()).count();
        for (key, n) in [
            ("transport.blocked", blocked),
            ("transport.slow", slow_lines),
            ("transport.works", v.report.works.len()),
        ] {
            if n > 0 {
                let more = self.ctx.text(key, &[("n", &n.to_string())]);
                page.text = format!("{} {more}", page.text);
            }
        }
        if !v.active {
            page.text = format!("{} {}", page.text, self.ctx.text("loss.shadow", &[]));
        }
        let detours = (v.report.extra_meur - slow - works).clamp(0.0, lost);
        for (key, x) in [
            ("figure.detours", detours),
            ("figure.not_arrived", lost - detours),
            ("figure.works", works),
        ]
        .into_iter()
        .chain(slow_figures(&v.links, slow))
        {
            if x >= 0.05 {
                let value = self.ctx.text("meur", &[("n", &meur(x))]);
                page.figures
                    .push(self.figure(key, Some(value), Source::Estimated));
            }
        }
        for (l, c) in closed.iter().take(MOST) {
            let key = line_key(l.mode);
            let word = closure_word(c.cause);
            let values = [("from", l.from.name), ("to", l.to.name), ("cause", word)];
            let id = if word == "flood" && cause_exists(self.ctx, "flood") {
                "flood"
            } else {
                ""
            };
            let mut value = self.ctx.text(
                "transport.days",
                &[("n", &format!("{:.0}", c.days_now.ceil()))],
            );
            if c.days_left > 0.0 {
                value = format!("{value}, {}", self.ctx.text("transport.still", &[]));
            }
            page.links.push(Link {
                id: id.into(),
                text: self.ctx.text(key, &values),
                value,
                share: None,
                source: Source::Estimated,
                units: Vec::new(),
                open: format!("transport:{}", l.id),
            });
        }
        for (l, s) in slowed.iter().take(SLOW) {
            let word = slow_word(s.cause);
            let values = [("from", l.from.name), ("to", l.to.name), ("cause", word)];
            let percent = |x: f64| format!("{:.0}", 100.0 * x);
            page.links.push(Link {
                id: String::new(),
                text: self.ctx.text(line_key(l.mode), &values),
                value: self.ctx.text(
                    "transport.slow_value",
                    &[
                        ("n", &format!("{:.0}", s.days.ceil())),
                        ("speed", &percent(s.speed)),
                        ("capacity", &percent(s.capacity)),
                    ],
                ),
                share: None,
                source: Source::Estimated,
                units: Vec::new(),
                open: format!("transport:{}", l.id),
            });
        }
        if let Some(rules) = v.rules {
            page.evidence = self.evidence(v, rules);
        }
        let more = closed.len().saturating_sub(MOST);
        if more > 0 {
            page.rest = self
                .ctx
                .text("transport.others", &[("n", &more.to_string())]);
        }
        Some(page)
    }

    /// The rules that acted in this season, and what kind of evidence each has.
    fn evidence(&self, v: &TransportView, rules: &TransportRules) -> Vec<(String, String)> {
        let closed = |cause| {
            v.links
                .iter()
                .any(|l| l.closures.iter().any(|c| c.cause == cause))
        };
        let slow = |road, cause| {
            let mut lines = v.links.iter().filter(|l| (l.mode == Mode::Road) == road);
            lines.any(|l| l.slowed.iter().any(|s| s.cause == cause))
        };
        let (snow_road, snow_rail) = (slow(true, Cause::Snow), slow(false, Cause::Snow));
        let blocked = v.links.iter().any(|l| !l.blocked.is_empty());
        let (c, w) = (&rules.closures, &rules.winter);
        let mut out: Vec<(String, String)> = [
            (closed(Cause::Flood), "evidence.flood", kind(&c.flood_km)),
            (
                closed(Cause::DebrisFlow),
                "evidence.debris",
                kind(&c.debris_per_km),
            ),
            (
                closed(Cause::AvalancheDanger),
                "evidence.danger",
                kind(&c.snow_3d_mm),
            ),
            (
                closed(Cause::AvalancheDanger),
                "evidence.danger_days",
                kind(&c.snow_days),
            ),
            (blocked, "evidence.blocked", kind(&w.stuck_per_km)),
            (snow_road, "evidence.slow_road", kind(&w.road_speed)),
            (snow_road, "evidence.slow_covered", kind(&w.covered)),
        ]
        .into_iter()
        .filter(|x| x.0)
        .map(|(_, key, (status, provisional))| {
            let mut word = self.ctx.text(status, &[]);
            if provisional {
                word = self.ctx.text("evidence.provisional", &[("kind", &word)]);
            }
            (self.ctx.text(key, &[]), word)
        })
        .collect();
        for (acts, key, classes) in [
            (snow_road, "evidence.main_road", &w.main_road),
            (snow_rail, "evidence.rail_snow", &w.rail),
            (slow(false, Cause::Heat), "evidence.rail_heat", &w.heat),
            (slow(false, Cause::Cold), "evidence.rail_cold", &w.cold),
        ] {
            if acts {
                out.extend(self.class_evidence(key, classes));
            }
        }
        out
    }

    /// The evidence of the classes of a day: one line, or two when the harder days rest on something else. `KEY` names the first part, and
    /// `KEY_more` the days from the limit `n` on.
    fn class_evidence(&self, key: &str, classes: &[DayClass]) -> Vec<(String, String)> {
        let word = |c: &DayClass| match &c.record {
            Some(record) => self.ctx.text(&format!("evidence.record_{record}"), &[]),
            None => self.ctx.text(status_key(c.status), &[]),
        };
        let Some(first) = classes.first() else {
            return Vec::new();
        };
        let mut out = vec![(self.ctx.text(key, &[]), word(first))];
        if let Some(c) = classes.iter().find(|c| c.status != first.status) {
            let n = format!("{:.0}", c.from);
            out.push((self.ctx.text(&format!("{key}_more"), &[("n", &n)]), word(c)));
        }
        out
    }
}

fn line_key(mode: Mode) -> &'static str {
    match mode {
        Mode::Road => "link.closed_road",
        Mode::Rail => "link.closed_rail",
        Mode::Water => "link.closed_river",
    }
}

/// Key of the kind of evidence of a rule, and whether its source calls the value provisional.
pub(super) fn kind<T>(rule: &Sourced<T>) -> (&'static str, bool) {
    let provisional = rule.source.to_lowercase().contains("provisional");
    (status_key(rule.status), provisional)
}

fn status_key(status: Status) -> &'static str {
    match status {
        Status::Measured => "evidence.measured",
        Status::Published => "evidence.published",
        Status::Estimated => "evidence.estimated",
        Status::GameDesign => "evidence.design",
    }
}
