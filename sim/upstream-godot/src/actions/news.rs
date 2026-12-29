//! Historic world events as the newspaper of the front end (`frontend/scripts/news.gd`): the
//! front pages of the seasons with news and the stories with their effects in words. The events,
//! their firing and their effects are in the game crate (`upstream_game::world_events`,
//! `docs/modules/events.md`); this module chooses the events of a season from its calendar
//! dates and keeps the archive. The strongest items of the simulated news (`upstream_game::news`,
//! off by default) go on the same page, with ids that start with `item:`, and so do large closures of transport links
//! (`transport_news.rs`, ids that start with `closure:`).

use upstream_game::news;
use upstream_game::world_events::{self, Ymd};

use super::Campaign;
use crate::calendar::{Date, Season};
use crate::explain::Words;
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
    /// Simulated stories of the last season: what explains it (see [`item_link`]; `transport:<link>` for a closed line), else empty.
    pub link: String,
}

/// The texts of a simulated item.
pub fn item_story(cfg: &upstream_game::Config, item: &news::Item) -> Option<news::Story> {
    news::story(cfg, item, &|product| {
        Words::table().text(&format!("industry.{product}"), &[])
    })
}

/// Where the player finds the cause of an item: a page of the chain of causes (`flood`, `loss:<cell>`), or a window where the
/// chain has none (`window:<name>`, a tab of the Economy window as `economy:<tab>`). Empty when nothing explains it. A page may be
/// missing in a season; the front end asks for it.
pub(crate) fn item_link(cfg: &upstream_game::Config, item: &news::Item) -> String {
    match item.kind.as_str() {
        "flood" => "flood".into(),
        "shortage" | "drought" => "shortage".into(),
        "outage" => "outage".into(),
        "epidemic" => "disease".into(),
        "prices" => "prices".into(),
        "election_won" | "election_lost" => "approval".into(),
        "election_held" => "window:politics".into(),
        "failure" => news::cell(cfg, item).map_or(String::new(), |c| format!("loss:{c}")),
        // The cycle comes from abroad: no loss of the season explains it.
        "crisis" | "crisis_end" => "economy:overview".into(),
        "crash" | "high" => "economy:market".into(),
        "law" | "repeal" => "window:law".into(),
        "food" => "window:food".into(),
        _ => String::new(),
    }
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

/// Start of the id of a simulated item on a front page.
const ITEM: &str = "item:";

/// Calendar date of a day of a season, `YYYY-MM-DD`; the winter starts in the December before.
pub(super) fn item_date(year: i32, season: Season, day: u32) -> String {
    let month = (season.first_month() + day.min(90) / 31 - 1) % 12 + 1;
    let year = if month == 12 { year - 1 } else { year };
    format!("{year:04}-{month:02}-{:02}", day.min(90) % 31 % 28 + 1)
}

impl Campaign {
    /// The simulated item behind the id of a story, and its texts.
    fn news_item(&self, id: &str) -> Option<(&news::Item, news::Story)> {
        let id: u32 = id.strip_prefix(ITEM)?.parse().ok()?;
        let item = self.state.news.as_ref()?.items.iter().find(|i| i.id == id);
        item.and_then(|i| Some((i, item_story(&self.cfg, i)?)))
    }

    /// Headline of a story for the archive.
    pub fn news_headline(&self, id: &str) -> Option<String> {
        match self.cfg.world_events.get(id) {
            Some(e) => Some(e.headline.clone()),
            None => (self.news_item(id).map(|(_, s)| s.headline))
                .or_else(|| self.closure_headline(id))
                .or_else(|| self.opening_headline(id))
                .or_else(|| self.office_headline(id)),
        }
    }

    /// Front pages of the seasons played so far, oldest first.
    pub fn news_pages(&self) -> &[FrontPage] {
        &self.news
    }

    /// The story `id` with its effects in words.
    pub fn news_story(&self, game: &Game, id: &str) -> Option<NewsStory> {
        if let Some((item, s)) = self.news_item(id) {
            // The page has the calendar of the campaign.
            let page = self.news.iter().find(|p| p.ids.iter().any(|x| x == id))?;
            return Some(NewsStory {
                id: id.into(),
                label: s.label,
                headline: s.headline,
                deck: s.deck,
                story: s.story,
                date: item_date(page.year, page.season, item.day),
                weight: s.weight,
                effects: vec![
                    "The report itself changes nothing; what happened is already counted.".into(),
                ],
                source: "events of this campaign, simulated".into(),
                // The pages explain the last season only.
                link: if item.season + 1 == self.state.season {
                    item_link(&self.cfg, item)
                } else {
                    String::new()
                },
            });
        }
        let Some(ev) = self.cfg.world_events.get(id) else {
            let holds = |p: &FrontPage| p.ids.iter().any(|x| x == id);
            let page = self.news.iter().rfind(|p| holds(p))?;
            let last = self.last().map(|o| o.report.start);
            let latest =
                last.is_some_and(|d| (d.season_year(), d.season()) == (page.year, page.season));
            return self
                .closure_story(id, page, latest)
                .or_else(|| self.opening_story(id, page, latest))
                .or_else(|| self.office_story(id, page));
        };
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
            link: String::new(),
        })
    }

    /// The entry of `feature_classes.toml` that marks what a story rests on: the sizes of the effects of a world event, or the rule that
    /// closed a line; "" where there is nothing to mark.
    pub fn story_rule(&self, id: &str) -> &'static str {
        match self.cfg.world_events.get(id) {
            Some(e) if e.assumes() => "event_effects",
            Some(_) => "",
            None => super::transport_news::closure_rule(id),
        }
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
    pub(super) fn add_front_page(&mut self, date: Date, mut fired: Vec<String>) {
        if let Some(n) = &self.state.news {
            let now = self.state.season.saturating_sub(1);
            let printed = n.items.iter().filter(|i| i.printed && i.season == now);
            fired.extend(printed.map(|i| format!("{ITEM}{}", i.id)));
        }
        if fired.is_empty() {
            return;
        }
        let mut ids = fired;
        let key = |id: &String| match self.cfg.world_events.get(id) {
            Some(e) => (e.weight, e.ymd()),
            // After the historic events of the same weight, the strongest first.
            None => match self.news_item(id) {
                Some((i, s)) => (s.weight, (i32::MAX, 0, (100.0 * (1.0 - i.peak)) as u32)),
                None => (super::transport_news::WEIGHT, (i32::MAX, 0, 0)),
            },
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
    fn items_get_a_day_of_their_season() {
        assert_eq!(item_date(2030, Season::Winter, 0), "2029-12-01");
        assert_eq!(item_date(2030, Season::Winter, 90), "2030-02-01");
        assert_eq!(item_date(2030, Season::Autumn, 40), "2030-10-10");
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
