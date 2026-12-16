//! Desalination plants: fresh water from the sea or a brackish aquifer, for regions whose package
//! names units with a source of salt water (`saline.csv`, [`crate::package::Saline`]). The water comes from
//! outside the simulated hydrology (`SourceKind::Desalination`), so a drought does not touch it;
//! it is the last source a town draws on, because it costs the most to run (reverse osmosis,
//! `regions/common/projects.toml`, `desalination`). Regions without salt water do not offer the tool.

use super::{Action, Campaign};
use crate::{game::Game, package::Saline, water::DemandRow};

impl Campaign {
    /// Whether any unit of the player has a source of salt water: the tool exists only then.
    pub fn desalination_possible(&self, game: &Game) -> bool {
        game.package()
            .saline
            .iter()
            .enumerate()
            .any(|(u, s)| s.is_some() && self.owners.is_own(u))
    }

    /// Checks an order of desalination and returns the sentence of its effect.
    pub(super) fn quote_desalination(
        &self,
        game: &Game,
        unit: usize,
        capacity_m3d: f64,
        committed: &[Action],
    ) -> Result<String, String> {
        let source = game.package().saline.get(unit).copied().flatten().ok_or(
            "a desalination plant needs sea water or a brackish aquifer; this unit has neither",
        )?;
        if !(capacity_m3d > 0.0 && capacity_m3d.is_finite()) {
            return Err("capacity must be positive".into());
        }
        let existing: f64 = committed
            .iter()
            .map(|a| match a {
                Action::Desalination {
                    unit: u,
                    capacity_m3d,
                } if *u == unit => *capacity_m3d,
                _ => 0.0,
            })
            .sum();
        let town = self
            .demand_now(game)
            .get(unit)
            .map_or(0.0, DemandRow::public_withdrawal);
        let covered = if town > 0.0 {
            format!(
                "{:.0} % of what the towns of the unit use now",
                100.0 * (existing + capacity_m3d) / town
            )
        } else {
            "no town of this unit needs it now".into()
        };
        Ok(format!(
            "Makes up to {capacity_m3d:.0} m3/day of drinking water from {} in any weather ({covered}); used when the other sources fall short, and it costs money in wet years too",
            match source {
                Saline::Sea => "sea water",
                Saline::Brackish => "brackish groundwater",
            }
        ))
    }
}
