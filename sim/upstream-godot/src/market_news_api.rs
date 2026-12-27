//! The news beside the share market (`upstream_game::news::market_view`, `docs/modules/market.md`, section 5) for the tab "Market"
//! of the Economy window (`frontend/scripts/market_news.gd`).

use godot::prelude::*;

use upstream_game::news::market_view::{MarketNews, season_of};
use upstream_game::state::SEASONS_PER_YEAR;

use crate::actions::news::{item_link, item_story};
use crate::actions_api::UpstreamActions;
use crate::calendar::Date;

/// First day of the season `ago` seasons before the one that starts on `start`.
fn season_start(start: Date, ago: u32) -> Date {
    let months = start.year * 12 + start.month as i32 - 1 - 3 * ago as i32;
    Date {
        year: months.div_euclid(12),
        month: months.rem_euclid(12) as u32 + 1,
        day: 1,
    }
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// The printed news of the season `ago` seasons before the last one that belong to the moves of the share market: `items`, the
    /// one with the highest attention first, with `id`, `kind`, `label`, `headline`, `deck`, `day` of the season, `link` (last season
    /// only, as in `news_page`) and `attention`, weekly values from 0 to 1 of this season and the next one as far as it is played;
    /// `season`, `year` and `start` of the season as in the season report;
    /// `earliest`, how many seasons ago the simulated market began; `seasons`, how many seasons ago there was such news, newest first.
    /// Empty when the game does not run the market or the news, and before the simulated years.
    #[func]
    fn market_news(&self, ago: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((_, _, st, r)) = self.share_market() else {
            return d;
        };
        let Some(cfg) = self.campaign.as_ref().map(|c| c.config()) else {
            return d;
        };
        let own = st.market.as_ref().and_then(|m| m.history.first());
        let (Some(rules), Some(state), Some(own)) = (&cfg.news, &st.news, own) else {
            return d;
        };
        if !r.simulated {
            return d;
        }
        let last = st.season.saturating_sub(1);
        let acts = cfg.gdp.as_ref().map_or(0, |g| g.projection_start_year());
        let news = MarketNews {
            rules,
            items: &state.items,
            first: season_of(own.quarter, st.start_year),
            active: season_of(acts * SEASONS_PER_YEAR as i32, st.start_year),
            last,
        };
        let earliest = last.saturating_sub(news.first);
        let ago = ago.clamp(0, i64::from(earliest)) as u32;
        let seasons: Vec<i32> = news.seasons().iter().map(|s| (last - s) as i32).collect();
        let mut items: Array<VarDictionary> = Array::new();
        for (i, weeks) in news.of(last - ago) {
            let Some(t) = item_story(cfg, i) else {
                continue;
            };
            let mut x = VarDictionary::new();
            x.set("id", i64::from(i.id));
            x.set("kind", &GString::from(&i.kind));
            x.set("label", &GString::from(&t.label));
            x.set("headline", &GString::from(&t.headline));
            x.set("deck", &GString::from(&t.deck));
            x.set("day", i64::from(i.day));
            let link = if ago == 0 {
                item_link(cfg, i)
            } else {
                String::new()
            };
            x.set("link", &GString::from(&link));
            x.set("attention", &PackedFloat64Array::from(weeks.as_slice()));
            items.push(&x);
        }
        if let Some(o) = self.campaign.as_ref().and_then(|c| c.last()) {
            let start = season_start(o.report.start, ago);
            d.set("season", &GString::from(start.season().name()));
            d.set("year", i64::from(start.season_year()));
            let date = format!("{:04}-{:02}-{:02}", start.year, start.month, start.day);
            d.set("start", &GString::from(&date));
        }
        d.set("items", &items);
        d.set("earliest", i64::from(earliest));
        d.set("seasons", &PackedInt32Array::from(seasons.as_slice()));
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seasons_go_back_over_the_turn_of_the_year() {
        let d = |year, month| Date {
            year,
            month,
            day: 1,
        };
        assert_eq!(season_start(d(2030, 6), 0), d(2030, 6));
        assert_eq!(season_start(d(2030, 6), 2), d(2029, 12));
        assert_eq!(season_start(d(2030, 6), 5), d(2029, 3));
        let winter = season_start(d(2030, 6), 2);
        assert_eq!(
            (winter.season().name(), winter.season_year()),
            ("Winter", 2030)
        );
    }
}
