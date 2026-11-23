//! GDScript face of the wetland tool: a further `#[godot_api]` block of `UpstreamActions`.
//!
//! The drain and restore order itself uses the common `quote` / `plan` / `preview` calls with
//! the kind `wetland` (`unit`, `share`: the wetland share of the unit area after the order).
//! This block gives the tool what it needs to set up its slider.

use godot::prelude::*;

use crate::actions_api::UpstreamActions;

#[godot_api(secondary)]
impl UpstreamActions {
    /// Wetland state and order limits of a unit for the wetland tool: `share` (now), `start`,
    /// `potential` (restoration potential, -1 when the package has none), `min_share` and
    /// `max_share` (what one order can reach: the change limit per order and the potential),
    /// `area_ha`, `depth_mm`, `normal_mm`, `max_mm`. Empty without a wetland layer or for a
    /// unit outside the basin.
    #[func]
    fn wetland_info(&self, unit: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(sim), Some(campaign)) = (self.sim.as_ref(), self.campaign.as_ref()) else {
            return d;
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return d;
        };
        if unit < 0 || unit as usize >= game.package().units() {
            return d;
        }
        let unit = unit as usize;
        let (Some(w), Some((now, upper))) = (
            crate::wetland_views::unit_wetland(game, unit),
            campaign.scape.wetland_bounds(game, unit),
        ) else {
            return d;
        };
        let step = campaign.scape.rules.wetland.max_change_share;
        d.set("unit", unit as i64);
        d.set("share", now);
        d.set("start", w.start);
        d.set("potential", w.potential.unwrap_or(-1.0));
        d.set("min_share", (now - step).max(0.0));
        d.set("max_share", (now + step).min(upper));
        d.set("area_ha", w.area_km2 * 100.0);
        d.set("depth_mm", w.depth_mm);
        d.set("normal_mm", w.normal_mm);
        d.set("max_mm", w.max_mm);
        d
    }
}
