//! Simulated news of the campaign for the front end (`upstream_game::news`, `docs/modules/news.md`). The newspaper prints the
//! strongest items of a season (`news_api.rs`); this is the full list with the attention to every item. Empty when the game does
//! not run the news.

use godot::prelude::*;

use crate::actions::news::item_story;
use crate::actions_api::UpstreamActions;

fn s(text: &str) -> GString {
    GString::from(text)
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// The news of the last season: `index` (attention to bad news less that to good news, -1 to 1), `unusual` (against the usual index,
    /// in standard deviations) and `items`, the kept items with the newest first: `id`, `kind`, `label`, `headline`, `deck`, `story`,
    /// `weight`, `seasons_ago`, `day` of its season, `printed` and `attention` (13 weekly values of the last season, 0 to 1; only
    /// items of the last three seasons have some).
    #[func]
    fn news_items(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(c) = self.campaign.as_ref() else {
            return d;
        };
        let (Some(rules), Some(state)) = (&c.config().news, &c.state().news) else {
            return d;
        };
        if let Some(r) = c.last().and_then(|o| o.turn.news) {
            d.set("index", r.index);
            d.set("unusual", r.unusual);
        }
        let season = c.state().season.saturating_sub(1);
        let weekly = rules.weekly(&state.items, season);
        let mut items: Array<VarDictionary> = Array::new();
        for (i, w) in state.items.iter().zip(&weekly).rev() {
            let Some(t) = item_story(c.config(), i) else {
                continue;
            };
            let mut x = VarDictionary::new();
            x.set("id", i64::from(i.id));
            x.set("kind", &s(&i.kind));
            x.set("label", &s(&t.label));
            x.set("headline", &s(&t.headline));
            x.set("deck", &s(&t.deck));
            x.set("story", &s(&t.story));
            x.set("weight", i64::from(t.weight));
            x.set("seasons_ago", i64::from(season.saturating_sub(i.season)));
            x.set("day", i64::from(i.day));
            x.set("printed", i.printed);
            x.set("attention", &PackedFloat64Array::from(w.as_slice()));
            items.push(&x);
        }
        d.set("items", &items);
        d
    }
}
