//! The items of the newspaper that belong to the moves of the share market, by season, with the attention to them
//! (`docs/modules/market.md`, section 5). It reads and changes nothing.

use super::rules::Rules;
use super::{Item, WEEKS};
use crate::state::SEASONS_PER_YEAR;

/// Kinds that report a move of the market itself.
const MOVES: [&str; 2] = ["crash", "high"];
/// Kinds whose event reaches the index through the output of the economic model: losses, failed firms and the cycle.
const CAUSES: [&str; 6] = [
    "flood",
    "shortage",
    "outage",
    "failure",
    "crisis",
    "crisis_end",
];

/// The news of a campaign as the market sees them.
#[derive(Clone, Copy, Debug)]
pub struct MarketNews<'a> {
    pub rules: &'a Rules,
    pub items: &'a [Item],
    /// First simulated season of the market.
    pub first: u32,
    /// First season in which the economic model acts: before it no event of the game reaches the index.
    pub active: u32,
    /// The last season played.
    pub last: u32,
}

impl<'a> MarketNews<'a> {
    fn belongs(&self, i: &Item) -> bool {
        let kind = i.kind.as_str();
        i.printed
            && i.season >= self.first
            && i.season <= self.last
            && (MOVES.contains(&kind) || (CAUSES.contains(&kind) && i.season >= self.active))
    }

    /// Seasons with an item, newest first.
    pub fn seasons(&self) -> Vec<u32> {
        let mut out: Vec<u32> = self
            .items
            .iter()
            .filter(|i| self.belongs(i))
            .map(|i| i.season)
            .collect();
        out.sort_unstable_by(|a, b| b.cmp(a));
        out.dedup();
        out
    }

    /// The items of `season`, the one with the highest attention first, and the weekly attention to each in this season and the
    /// next one, as far as they are played. All kept items share the attention of a week ([`Rules::weekly`]).
    pub fn of(&self, season: u32) -> Vec<(&'a Item, Vec<f64>)> {
        let mut weeks = vec![Vec::with_capacity(2 * WEEKS); self.items.len()];
        for s in season..=self.last.min(season + 1) {
            for (all, w) in weeks.iter_mut().zip(self.rules.weekly(self.items, s)) {
                all.extend(w);
            }
        }
        let mut out: Vec<(&Item, Vec<f64>)> = self
            .items
            .iter()
            .zip(weeks)
            .filter(|(i, _)| i.season == season && self.belongs(i))
            .collect();
        let top = |w: &[f64]| w.iter().copied().fold(0.0, f64::max);
        out.sort_by(|a, b| top(&b.1).total_cmp(&top(&a.1)));
        out
    }
}

/// Season of a campaign that began in `start_year` for a quarter (year times 4 plus quarter); 0 for one before it.
pub fn season_of(quarter: i32, start_year: i32) -> u32 {
    (quarter - start_year * SEASONS_PER_YEAR as i32).max(0) as u32
}
