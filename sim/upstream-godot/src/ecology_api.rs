//! Ecology of the front end (`frontend/scripts/energy.gd`, `hud.gd`): the ecological status of
//! the player's rivers (`ecology_game.rs`) for the Rivers section of the Energy window, the
//! season-report briefs and the charts.

use godot::prelude::*;

use crate::actions_api::UpstreamActions;

#[godot_api(secondary)]
impl UpstreamActions {
    /// The status of the rivers: `available`; `class_share` (high to bad, share of the player's
    /// river length), `good_share`, `start_good_share` (-1 before the first year), `improved`
    /// and `declined` (units whose class changed in the last season); `history` with arrays `t`
    /// (year plus season / 4), `good` (high and good), `moderate`, `poor` (poor and bad).
    #[func]
    fn ecology_status(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(eco) = self.campaign.as_ref().and_then(|c| c.ecology.as_ref()) else {
            d.set("available", false);
            return d;
        };
        d.set("available", true);
        d.set("start_good_share", eco.start_good_share.unwrap_or(-1.0));
        if let Some((_, last)) = eco.history.last() {
            d.set(
                "class_share",
                &PackedFloat64Array::from(last.class_share.as_slice()),
            );
            d.set("good_share", last.good_share);
            d.set(
                "improved",
                &last
                    .improved
                    .iter()
                    .map(|u| *u as i64)
                    .collect::<PackedInt64Array>(),
            );
            d.set(
                "declined",
                &last
                    .declined
                    .iter()
                    .map(|u| *u as i64)
                    .collect::<PackedInt64Array>(),
            );
        }
        let col = |f: &dyn Fn(&crate::ecology_game::EcologySeason) -> f64| {
            eco.history
                .iter()
                .map(|(_, s)| f(s))
                .collect::<PackedFloat64Array>()
        };
        let mut h = VarDictionary::new();
        h.set(
            "t",
            &eco.history
                .iter()
                .map(|(t, _)| *t)
                .collect::<PackedFloat64Array>(),
        );
        h.set("good", &col(&|s| 100.0 * s.good_share));
        h.set("moderate", &col(&|s| 100.0 * s.class_share[2]));
        h.set(
            "poor",
            &col(&|s| 100.0 * (s.class_share[3] + s.class_share[4])),
        );
        d.set("history", &h);
        d
    }
}
