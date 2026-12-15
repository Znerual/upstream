//! Historic world events as the newspaper of the front end (`frontend/scripts/news.gd`): the
//! front pages of the seasons with news and the stories with their effects in words. The events,
//! their firing and their effects are in the game crate (`upstream_game::world_events`,
//! `docs/modules/events.md`); this module chooses the events of a season from its calendar
//! dates and keeps the archive.

use upstream_game::world_events::{self, Ymd};

use super::Campaign;
use crate::calendar::{Date, Season};
use crate::game::Game;

/// The front page of one season: the events of the season, the lead story first.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FrontPage {
    /// Season label year (`Date::season_year`).
    pub year: i32,
    pub season: Season,
    /// Event ids, highest weight first, then by date.
    pub ids: Vec<String>,
}

/// One story of a front page.
#[derive(Clone, Debug, PartialEq)]
pub struct NewsStory {
    pub id: String,
    pub label: String,
    pub headline: String,
    pub deck: String,
    pub story: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    /// 3 lead story, 2 story, 1 short item.
    pub weight: u32,
    /// What the event does in the game, one line per effect ("No direct effect on the game."
    /// when it has none).
    pub effects: Vec<String>,
    pub source: String,
}

/// Calendar window `[start, end)` of the season that starts on `date` (the first day of a
/// meteorological season); a date inside a season gives the rest of that season.
pub(super) fn season_window(date: Date) -> (Ymd, Ymd) {
    let first = date.season().first_month();
    let start_year = if first == 12 && date.month != 12 {
        date.year - 1
    } else {
        date.year
    };
    let (mut y, mut m) = (start_year, first + 3);
    if m > 12 {
        m -= 12;
        y += 1;
    }
    ((date.year, date.month, date.day), (y, m, 1))
}

impl Campaign {
    /// Front pages of the seasons played so far, oldest first.
    pub fn news_pages(&self) -> &[FrontPage] {
        &self.news
    }

    /// The story `id` with its effects in words.
    pub fn news_story(&self, game: &Game, id: &str) -> Option<NewsStory> {
        let ev = self.cfg.world_events.get(id)?;
        let tree = &game.knowledge.tree;
        let name = |n: &str| tree.node(n).map_or(n.to_string(), |x| x.name.clone());
        let mut effects = world_events::effect_lines(&self.cfg, ev, &name);
        if effects.is_empty() {
            effects.push("No direct effect on the game.".into());
        }
        Some(NewsStory {
            id: ev.id.clone(),
            label: ev.label.clone(),
            headline: ev.headline.clone(),
            deck: ev.deck.clone(),
            story: ev.story.clone(),
            date: ev.date.clone(),
            weight: ev.weight,
            effects,
            source: ev.source.clone(),
        })
    }

    /// Ids of the events dated in the season that starts on `date` and have not happened yet.
    pub(super) fn news_due(&self, date: Date) -> Vec<String> {
        let (start, end) = season_window(date);
        world_events::due(&self.cfg, start, end)
            .into_iter()
            .filter(|id| !self.state.world_events.iter().any(|f| &f.id == id))
            .collect()
    }

    /// Adds the front page of a season from the events the turn fired.
    pub(super) fn add_front_page(&mut self, date: Date, fired: Vec<String>) {
        if fired.is_empty() {
            return;
        }
        let mut ids = fired;
        let key = |id: &String| {
            self.cfg
                .world_events
                .get(id)
                .map_or((0, (0, 0, 0)), |e| (e.weight, e.ymd()))
        };
        ids.sort_by(|a, b| {
            let (wa, da) = key(a);
            let (wb, db) = key(b);
            wb.cmp(&wa).then(da.cmp(&db))
        });
        self.news.push(FrontPage {
            year: date.season_year(),
            season: date.season(),
            ids,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(year: i32, month: u32, day: u32) -> Date {
        Date { year, month, day }
    }

    #[test]
    fn season_windows_cover_the_calendar() {
        assert_eq!(season_window(d(1957, 9, 1)), ((1957, 9, 1), (1957, 12, 1)));
        assert_eq!(season_window(d(1978, 12, 1)), ((1978, 12, 1), (1979, 3, 1)));
        assert_eq!(season_window(d(1950, 3, 1)), ((1950, 3, 1), (1950, 6, 1)));
        // A start inside a season (the first season after the spin-up) runs to its end.
        assert_eq!(season_window(d(1950, 1, 2)), ((1950, 1, 2), (1950, 3, 1)));
    }
}
