//! Where the freight of the season went instead: more tonnes on the links that stayed open, for the map layer "Transport". Read-only, like
//! [`super::view`], and computed when the layer asks for it: a season of the campaign does not need it.

use super::closures::{Closure, ClosureState};
use super::effect::{Effect, SEASON_DAYS, TransportReport};
use crate::economy2::{Model, Report};

/// Least extra freight of a link in a season that counts as a detour, thousand t (about 50 lorries a day): below it nearly every link of the
/// graph would carry some.
const LEAST_KT: f64 = 5.0;

/// A link that carried detours in the last season.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetourView {
    /// Place of the link in the list of [`Model::transport_links`].
    pub link: usize,
    /// Thousand t more than without the closures; `None` on a link whose tonnes are not shown.
    pub kt: Option<f64>,
}

impl Effect {
    /// Thousand t of the season that every link carried more than without the closures of the report.
    pub(super) fn detoured(&self, report: &TransportReport) -> Vec<f64> {
        let mut state = ClosureState::new(0);
        state.closures = report
            .closed
            .iter()
            .map(|c| Closure {
                link: c.link,
                cause: c.cause,
                from: c.from,
                until: c.from + c.days,
            })
            .collect();
        let t = &self.transport;
        let mut more = vec![0.0; t.graph.links.len()];
        for set in state.sets(0.0, t.rules.closures.most_sets.value) {
            debug_assert!(set.days() <= f64::from(SEASON_DAYS) + 1e-6);
            let shift = t.routes.shift(&t.graph, &set.links);
            for (m, kt) in more.iter_mut().zip(shift) {
                *m += kt.max(0.0) * set.days() / 365.0;
            }
        }
        more
    }
}

impl Model {
    /// The links with detours in the season of the report; empty without closures or without the transport links.
    pub fn transport_detours(&self, r: &Report) -> Vec<DetourView> {
        let (Some(t), Some(report)) = (&self.transport, &r.transport) else {
            return Vec::new();
        };
        let more = t.detoured(report).into_iter().enumerate();
        more.filter(|(_, kt)| *kt >= LEAST_KT)
            .map(|(link, kt)| DetourView {
                link,
                kt: t.shown(link, kt),
            })
            .collect()
    }
}
