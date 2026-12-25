# Simulated news of the campaign

Status (2026-12-25): core, texts and API built, **off by default** (`enabled = false` in `regions/austria/news.toml`). With the switch off no output and no saved state of the game changes.

What happens in a campaign becomes news: floods, shortages, outages, insolvencies, elections, laws, crises, jumps of prices and shares. The newspaper prints the strongest items of a season beside
the historic events (`events.md`), and an API gives all items with the attention to them. News report and change nothing. Research: `docs/research/market-model.md`, sections 3 and 4.

Code: `sim/upstream-game/src/news/` (`mod.rs`, `rules.rs`), `sim/upstream-godot/src/news_items_api.rs`, and the front page in `actions/news.rs`. Rules and texts: `regions/common/news.toml`. Tests: `news/tests.rs`.

## 1. Items

At the end of a season `news::step` reads the events of the turn, the water summary and the reports of the economic model and the share market.

| Kind | From | Size |
|---|---|---|
| `flood` | all floods of the season, one item | damage, million EUR |
| `shortage`, `drought` | unmet household demand; use restrictions | percent |
| `outage` | capacity closed by large outages | percent of the output |
| `failure`, `entry` | largest failed firm and its successor | percent of its industry and state |
| `election_won`, `election_lost`, `law`, `repeal` | events of the turn | approval; number of laws |
| `crisis`, `prices` | economic model | output gap; inflation above normal |
| `food`, `epidemic` | events of the turn | price above normal; deaths per 100,000 |
| `crash`, `high` | share market | change of the index, percent |

Each kind has a threshold, a pause and a size for full attention (game design). Without the economic model only the kinds on water, politics, food and health appear; outages need it too.
In the years of the record the economic model is a shadow, so it gives no news.

**Texts** are templates written for the game, in English and German. No real medium, journalist or quotation appears. Names of firms follow the switch to generated names (`market.md`, section 3), and the texts on firms and shares say that they are part of the simulation.

## 2. Attention

An item peaks on a random day of its season and falls as two exponentials: half-life 2.2 days for 93 % of it and 17 days for the rest (**measured**: median of 17 events, page views and press reports). About 5 % of an event in the
middle of a season reaches the next one. When the items of a week ask for more than all attention, they share it (game design), so that a flood pushes other topics aside.

The **index** of a season is the attention to bad news less that to good news, mean of 13 weeks. `unusual` compares it with the usual index of the past seasons.

## 3. Coupling

`couplings.confidence`, off: the unusual part moves the confidence of the households by -0.078 (tens of balance points) per standard deviation, from the next season on. The size is that of German policy uncertainty in the same quarter; it does not survive the correction for the number of tests, and
what counts as a standard deviation of the game's own news is design. Floods and outages already lower the output; the coupling is no second loss of output, it acts on confidence only.

## 4. Newspaper and API

`Campaign::add_front_page` puts the printed items (at most three a season) on the front page with ids `item:<number>`. `news.gd` needs no change: it shows them as stories without a picture, with the line that the report itself changes nothing.
`news_items()` gives `index`, `unusual` and `items` (label, headline, deck, story, weight, seasons ago, day, printed, 13 weekly values of attention).

Printed items stay in the save for the archive of the newspaper; others leave after eight seasons. Items do not yet link to the page Why.

## 5. Limits

- The attention is measured on Wikipedia page views and press reports on 17 events, not on newspapers in Austria. The slow part is badly determined.
- Which event is news, and how large, is design.
- The day of an item is drawn and has nothing to do with the day of the flood in the simulation.
- An item is one sentence of a template. Seasons with the same event read alike.
