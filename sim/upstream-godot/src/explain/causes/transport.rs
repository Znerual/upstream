//! Page of the closed roads, railways and river sections (`upstream_game::economy2::transport`): which lines the simulated weather closed,
//! for how long, and what it cost the economy. The text says that the closures are drawn by chance from a rule: which line a storm closes
//! is not known. Tonnes of single lines are not shown.

use upstream_game::economy2::{
    self,
    shock::TRANSPORT,
    transport::{
        closures::Cause,
        effect::TransportReport,
        graph::Mode,
        view::{ClosureView, LinkView},
    },
};

use super::{Builder, Link, MOST, Page, cause_exists, has_structure, meur};
use crate::actions::closure_word;
use crate::explain::fog::Source;

/// The page `transport`; `None` without a closed line in the season.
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
        if closed.is_empty() {
            return None;
        }
        // The costliest first, then the longest.
        closed.sort_by(|a, b| {
            let key = |c: &ClosureView| (c.extra_meur, c.days_now);
            let ((x, d), (y, e)) = (key(a.1), key(b.1));
            y.total_cmp(&x).then(e.total_cmp(&d))
        });
        let lines = v.links.iter().filter(|l| !l.closures.is_empty()).count();
        let slow = v.report.delay_meur.min(v.lost);
        let lost = v.lost - slow;
        let (n, total) = (lines.to_string(), meur(lost));
        let values = [("n", n.as_str()), ("total", total.as_str())];
        let mut page = self.page("transport", &values, Vec::new());
        if !v.active {
            page.text = format!("{} {}", page.text, self.ctx.text("loss.shadow", &[]));
        }
        let detours = (v.report.extra_meur - slow).clamp(0.0, lost);
        for (key, x) in [
            ("figure.detours", detours),
            ("figure.not_arrived", lost - detours),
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
            let key = match l.mode {
                Mode::Road => "link.closed_road",
                Mode::Rail => "link.closed_rail",
                Mode::Water => "link.closed_river",
            };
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
        let more = closed.len().saturating_sub(MOST);
        if more > 0 {
            page.rest = self
                .ctx
                .text("transport.others", &[("n", &more.to_string())]);
        }
        Some(page)
    }
}
