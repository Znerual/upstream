# Simulated news of the campaign

Status (2026-12-27): core, texts, API and the list in the tab Market built, **off by default** (`enabled = false` in `regions/austria/news.toml`). With the switch off no output and no saved state of the game changes.

What happens in a campaign becomes news: floods, shortages, outages, insolvencies, elections, laws, crises, jumps of prices and shares. The newspaper prints the strongest items of a season beside
the historic events (`events.md`), and an API gives all items with the attention to them. News report and change nothing. Research: `docs/research/market-model.md`, sections 3 and 4.

Code: `sim/upstream-game/src/news/` (`mod.rs`, `rules.rs`), `sim/upstream-godot/src/news_items_api.rs`, and the front page in `actions/news.rs`. Rules and texts: `regions/common/news.toml`. Tests: `news/tests.rs`.

## 1. Items

At the end of a season `news::step` reads the events of the turn, the water summary and the reports of the economic model and the share market.

| Kind | From | Size |
|---|---|---|
| `flood` | all floods of the season, one item | damage, million EUR |
| `shortage`, `drought` | unmet household demand; use restrictions | percent |
| `shortage_end` | a season with enough water after a shortage | its seasons |
| `outage` | capacity closed by large outages | percent of the output |
| `failure`, `entry` | largest failed firm and its successor | percent of its industry and state |
| `election_won`, `election_lost`, `law`, `repeal` | events of the turn | approval; number of laws |
| `crisis`, `crisis_end`, `prices` | economic model | output gap; none; inflation above normal |
| `food`, `epidemic` | events of the turn | price above normal; deaths per 100,000 |
| `crash`, `high` | share market | change of the index, percent |

Each kind has a threshold, a pause and a size for full attention (game design). Without the economic model only the kinds on water, politics, food and health appear; outages need it too.
In the years of the record the economic model is a shadow, so it gives no news.

**Texts** are templates written for the game, in English and German, several for most kinds (`kind.text`). They can depend on the size (`from`, `below`) and on whether an event goes on (`goes_on`); of
those that fit, the one that the newspaper used longest ago is chosen. A place stands as `<u12>`; the newspaper writes its town, or "the area of" the closest one. A real firm always has "(simulated)" behind its name. With the firm network of the economic model on (`economy.md`, section 6b), the story of an insolvency ends with one more sentence when a supplier or a customer of the firm had failed in an earlier season, is still closed, and cost the firm at least 1 % of its output in deliveries of the season or in orders ("It had lost deliveries after its supplier X failed.", `kind.after_supplier`, `after_customer`; `Item::cause` from `Model::failed_counterpart`, `Losses::customers` and `Model::lost_orders`); the link of the item leads to the page Why of the industry, which names the failed firm. Without the firm network no item has a cause. No real medium, journalist or quotation appears. Names of firms follow the switch to generated names (`market.md`, section 3), and the texts on firms and shares say that they are part of the simulation.

## 2. Attention

An item peaks on a random day of its season and falls as two exponentials: half-life 2.2 days for 93 % of it and 17 days for the rest (**measured**: median of 17 events, page views and press reports). About 5 % of an event in the
middle of a season reaches the next one. When the items of a week ask for more than all attention, they share it (game design), so that a flood pushes other topics aside.

The **index** of a season is the attention to bad news less that to good news, mean of 13 weeks. `unusual` compares it with the usual index of the past seasons.

## 3. Coupling

`couplings.confidence`, off: the unusual part moves the confidence of the households by -0.078 (tens of balance points) per standard deviation, from the next season on. The size is that of German policy uncertainty in the same quarter; it does not survive the correction for the number of tests, and
what counts as a standard deviation of the game's own news is design. Floods and outages already lower the output; the coupling is no second loss of output, it acts on confidence only.

## 4. Newspaper and API

`Campaign::add_front_page` puts the printed items (at most three a season) on the front page with ids `item:<number>`. `news.gd` shows them as stories without a picture, with the line that the report itself changes nothing.

**What is printed.** Every item counts for the attention, but not every one is worth a line in the paper (`print_from`, `prints`, `repeat`, `display.worse`, all game design):

- An event that goes on (shortage, limits on water use, dear food) is printed when it is new, when it is 1.25 times worse than all that was printed of it, or four seasons after the last report. The end of a shortage of three seasons and more is news of its own.
- Floods are printed from 20 million EUR of damage on, insolvencies from 2 % of the output of the industry in the state, limits on water use from 2 %.
- An insolvency names its successor, so the item `entry` is never printed.

Before this selection, 80 seasons from 2022 on (seed 1, a law every six seasons and nothing built) had the headline "Households run short of water" 49 times in a row.

**Links.** A story of the last season has a `link` to what explains it, shown when the page exists: `flood`, `shortage`, `outage`, `disease`, `prices`, `approval` and, for an insolvency, `loss:<cell>` of its industry and state. The
page Why has no answer for a crisis, a crash or a record high, which come from the cycle abroad and not from the losses of the season; they open the Economy window (`economy:overview`, `economy:market`). Laws and food open their windows.

`news_items()` gives `index`, `unusual` and `items` (label, headline, deck, story, weight, seasons ago, day, printed, 13 weekly values of attention).

`market_news(ago)` gives the printed items of one season that belong to the moves of the share market, with their attention over that season and the next one. The tab "Market" of the Economy window shows them (`market.md`, section 5; `news/market_view.rs`).

Printed items stay in the save for the archive of the newspaper; others leave after eight seasons. 

## 5. Limits

- The attention is measured on Wikipedia page views and press reports on 17 events, not on newspapers in Austria. The slow part is badly determined.
- Which event is news, and how large, is design.
- The day of an item is drawn and has nothing to do with the day of the flood in the simulation.
- An item is a template of two or three sentences. With two to seven texts a kind, the same words come back after some years.
- The link of an insolvency exists only when its industry lost output to floods, missing water or outages. Most firms fail for reasons of their own, and no page explains those.
