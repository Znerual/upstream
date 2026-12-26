//! Page of a season with danger level 4 (`crate::avalanche_game`): where, on which day, and what stands behind it. The page says what every view
//! of a level says: simulated, no official bulletin, and what the level does in the game, by the
//! switches `release` and `damage`. It names no main problem and no slope direction, which the
//! model hardly knows (`docs/modules/avalanche.md`, section 5).

use super::{Builder, Figure, Link, MOST, Page};
use crate::avalanche_game::{NOT_OFFICIAL, SeasonDanger};
use crate::explain::fog::Source;

/// The level that the page explains; it stands for the levels 4 and 5 of the European scale.
const HIGH: u8 = 4;

/// The page `avalanche`; `None` in a season without level 4 and without the model.
pub(super) fn page(b: &Builder) -> Option<Page> {
    let danger = b.ctx.outcome.report.avalanches.as_ref()?;
    b.avalanche(danger, &b.ctx.game.avalanche_facts.names)
}

impl Builder<'_, '_> {
    pub(in crate::explain) fn avalanche(
        &self,
        danger: &SeasonDanger,
        names: &[String],
    ) -> Option<Page> {
        let high = |day: &Vec<u8>| day.iter().filter(|l| **l == HIGH).count();
        let days = danger.levels.iter().filter(|d| high(d) > 0).count();
        // The day with most regions at the level, the first of them.
        let (day, levels) = danger
            .levels
            .iter()
            .enumerate()
            .rev()
            .max_by_key(|(_, d)| high(d))
            .filter(|(_, d)| high(d) > 0)?;
        let date = (0..day)
            .fold(danger.start?, |d, _| d.next_day())
            .to_string();
        let (n, all) = (high(levels).to_string(), names.len().to_string());
        let values = [
            ("n", n.as_str()),
            ("all", all.as_str()),
            ("date", date.as_str()),
        ];
        let game = self.ctx.game;
        let limits = match (game.has_avalanche_release(), game.has_avalanche_damage()) {
            (false, false) => "avalanche.limits",
            (true, false) => "avalanche.limits_release",
            (false, true) => "avalanche.limits_damage",
            (true, true) => "avalanche.limits_both",
        };
        let mut page = self.page("avalanche", &values, Vec::new());
        page.text = format!(
            "{} {NOT_OFFICIAL} {}",
            page.text,
            self.ctx.text(limits, &[])
        );
        page.figures.push(Figure {
            label: self.ctx.text("figure.avalanche_days", &[]),
            value: days.to_string(),
            source: Source::Estimated,
        });
        let mut regions: Vec<(usize, _)> = levels
            .iter()
            .enumerate()
            .filter(|(_, l)| **l == HIGH)
            .filter_map(|(r, _)| Some((r, danger.reason(r, day)?)))
            .collect();
        // Most new snow first.
        regions.sort_by(|a, b| b.1.snow_3d.total_cmp(&a.1.snow_3d));
        for (r, why) in regions.iter().take(MOST) {
            let snow = format!("{:.0}", why.snow_3d);
            let region = names.get(*r)?;
            page.links.push(Link {
                id: String::new(),
                text: region.clone(),
                value: self.ctx.text("avalanche.snow", &[("n", &snow)]),
                share: None,
                source: Source::Estimated,
                units: Vec::new(),
                open: format!("danger:{r}:{day}"),
            });
        }
        let more = regions.len().saturating_sub(MOST);
        if more > 0 {
            page.rest = self
                .ctx
                .text("avalanche.others", &[("n", &more.to_string())]);
        }
        Some(page)
    }
}
