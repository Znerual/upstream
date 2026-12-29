//! Newspaper of the front end (`frontend/scripts/news.gd`): the front pages of the seasons with
//! historic world events and their stories. Data from `actions::news` (`Campaign::news_pages`,
//! `Campaign::news_story`); events and effects in `upstream_game::world_events`.

use godot::prelude::*;

use crate::actions::news::FrontPage;
use crate::actions_api::UpstreamActions;

fn g(s: &str) -> GString {
    GString::from(s)
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Number of front pages so far (seasons with historic news).
    #[func]
    fn news_count(&self) -> i64 {
        self.campaign
            .as_ref()
            .map_or(0, |c| c.news_pages().len() as i64)
    }

    /// Front page `index` (0 = oldest, -1 = newest): `index`, `year`, `season` (name), `code`
    /// (DJF ...) and `stories`, an array with the lead story first; each story has `id`, `label`,
    /// `headline`, `deck`, `story`, `date` (YYYY-MM-DD), `weight` (3 lead, 2 story, 1 short),
    /// `effects` (lines in words), `source` and `link` (what explains a simulated item of the last
    /// season: a page of the chain of causes, `window:<name>` or `economy:<tab>`; else empty) and `rule` (the entry of
    /// `feature_classes.toml` that marks what the story rests on, else empty).
    /// Places stand as `<u12>`. Empty when there is no such page.
    #[func]
    fn news_page(&self, index: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return d;
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return d;
        };
        let pages = c.news_pages();
        let i = if index < 0 {
            pages.len() as i64 + index
        } else {
            index
        };
        let Some(page) = usize::try_from(i).ok().and_then(|i| pages.get(i)) else {
            return d;
        };
        d.set("index", i);
        page_head(&mut d, page);
        let stories: VarArray = page
            .ids
            .iter()
            .filter_map(|id| c.news_story(game, id))
            .map(|s| {
                let mut e = VarDictionary::new();
                e.set("id", &g(&s.id));
                e.set("label", &g(&s.label));
                e.set("headline", &g(&s.headline));
                e.set("deck", &g(&s.deck));
                e.set("story", &g(&s.story));
                e.set("date", &g(&s.date));
                e.set("weight", i64::from(s.weight));
                let lines: PackedStringArray = s.effects.iter().map(|l| g(l)).collect();
                e.set("effects", &lines);
                e.set("source", &g(&s.source));
                e.set("link", &g(&s.link));
                e.set("rule", c.story_rule(&s.id));
                e.to_variant()
            })
            .collect();
        d.set("stories", &stories);
        d
    }

    /// All front pages for the archive, oldest first: `index`, `year`, `season`, `code` and
    /// `headlines` (the headlines, lead first).
    #[func]
    fn news_archive(&self) -> VarArray {
        let Some(c) = self.campaign.as_ref() else {
            return VarArray::new();
        };
        c.news_pages()
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let mut d = VarDictionary::new();
                d.set("index", i as i64);
                page_head(&mut d, p);
                let heads: PackedStringArray = p
                    .ids
                    .iter()
                    .filter_map(|id| c.news_headline(id))
                    .map(|h| g(&h))
                    .collect();
                d.set("headlines", &heads);
                d.to_variant()
            })
            .collect()
    }
}

fn page_head(d: &mut VarDictionary, p: &FrontPage) {
    d.set("year", i64::from(p.year));
    d.set("season", &g(p.season.name()));
    d.set("code", &g(p.season.code()));
}
