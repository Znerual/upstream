# Share market: index, sectors and listed firms

Status (2026-12-27): core, API and tab built, **off by default** (`enabled = false` in `regions/austria/market.toml`). It needs the economic model
(`economy.md`). With the switch off no output and no saved state of the game changes. The Economy window shows it in the tab "Market" (section 5).

The share market is a mirror of the simulated economy. A real price index of the listed shares follows the profits, and its valuation moves with the surprises of the
business cycle. Research, prototype and the decisions behind it: `docs/research/market-model.md`; data and licences: `docs/research/market-data.md`.

**What it is not.** It is no forecast and no advice: a campaign shows one path of many. The index is **not an official one** and has a name of its own. Every value after the
record is simulated, and so is the share of every named firm, its past included. The player cannot buy shares. The market has no effect on the game.

Code: `sim/upstream-game/src/market/` (`mod.rs` season, history, fan, coupling; `process.rs` index; `listed.rs` firms; `rules.rs`), `sim/upstream-godot/src/market_api.rs`,
`pipeline/market_tables.py`. Rules: `regions/common/market.toml`, with status and source per value. Tests: `market/tests.rs`, `pipeline/tests/test_market_tables.py`.
Checks: `examples/market_check.rs`, `frontend/scripts/market_checks.gd` (accessors in Godot, and the tab filled from them), `economy_window_checks.gd` (the tab in the game).

## 1. Switching it on

1. The economic model runs (`economy.md`, section 1).
2. `enabled = true` in `regions/austria/market.toml`. No package has to be built again: the record is a table of the region.

`regions/austria/market_record.csv` comes from Eurostat (CC BY 4.0): `uv run --project pipeline python -I pipeline/market_tables.py austria AT`.

## 2. The index

**Record, 1999-Q2 to 2025-Q4.** Change of the stock of listed shares less the net issues of the quarter, over the consumer prices. It is computed from the financial
accounts. Known shortfall: it holds all listed shares and takes a change of the group (a company leaves the exchange or its sector) for a change of prices; it shows about two thirds
of the total rise of the World Bank index. The interface must call it "computed from accounts". Before 1999 there is no index.

**After the record**, one step a season, in log points (100 x natural logarithm):

    return = profits + change of the valuation m
    profits = growth of potential output + 0.61 x change of output against its trend + 0.90 x the change of the quarter before
    m = 0.94 x m of the quarter before + 7.4 x surprise in euro-area growth + 18.8 x surprise in industry confidence + size x u

- The *surprises* are the shocks that the business cycle drew in the quarter. The market sees no future season.
- *u* is the part of the record's return that the surprises do not explain, **of the same quarter of the record that the cycle drew**. Shares and economy keep their connection, and a
  replayed crisis brings its crash. Mean zero over normal quarters and crises, so that crises change the distribution and not the trend.
- *Size* is that of a calm or a stressed regime (mean square 1); 1 in a crisis, whose quarters hold their own size. Falls have no cap.
- Output is that of the cycle with the losses of supply shocks and the failures of firms.

The drawn quarter is read back from the state of the cycle before and after its step (`process::drawn`), so `economy2/` hands over nothing.
Its random numbers come from streams of its own, seeded from the campaign; no existing stream moves.

**Sectors.** Financial shares move 0.33 % more than the others per percent of the index, plus their own part of the same quarter of the record. The two sectors always add up to the index
(weight of the financial shares 0.45).

**Dividend yield** = 3.9 % at the mean valuation, lower when shares are dear. It is estimated from the distributed income of *all* corporations, because no open data give that of the listed ones.

**Fan** (`Market::fan`): 200 paths that go on from the state of the campaign and draw nothing from it.

**Weeks**: 13 points between two quarters, a random bridge for the display. They are no result of the model.

## 3. Listed firms

The named firms of the economic model whose ids stand in `market.toml` (13 in Austria, from Wikidata). The index of each starts at 100 with the simulated years; there is no price in euro and no value for years that
are known. It follows

- its sector,
- the output of its industry and state against the economy (loading 1.51), and its simulated equity (0.5; not for banks and insurers, which have no balance sheet in the model),
- a part of its own, normal, 8 log points a season.

The last two groups of numbers are **game design**: no data on single shares may be used. A firm that fails goes to 0. Twenty seasons later its successor is listed at 100, always under a generated name.

**What moved a share.** The report of a season splits the change of every share that was listed before and after it into parts that add up (`Report::moves`, `listed::ShareMove`, log points): its sector, its business (output of its
industry and its equity), failed counterparts, and its own part. They are read off the step and change nothing of it.

**Names.** Every name comes from `Model::firm_name`, so the switch to generated names (`[firms] names` in `economy2.toml`) covers the market and the news. Real names stay subject to flag 26 of `CREDITS.md`.

**Links between firms.** `market::step` takes a list of `LinkLoss { firm, points }`: what the failure of a counterpart costs a listed firm. `turn.rs` fills it with `Model::link_losses` (`economy2/chain_view.rs`): for a named firm that is a customer of a failed firm, 100 times the logarithm of the share of its output of the
season that is left. The list is empty unless the firm network of the economic model is on (`firm_network = true` of the region, on for Austria since validation entry 2026-12-26-22; `docs/modules/economy.md`, section 6b). The market itself is off by default.

## 4. Coupling

| Switch | Default | Effect |
|---|---|---|
| `couplings.wealth` | off | consumption growth +0.0072 % per log point of the mean return of the last four seasons above potential growth |

The size is the estimate for Austria, 1999 to 2012 (error 0.0103): **not significant**, without gain in the held-out years. No effect on investment or on the equity of firms is offered, since none was found.

## 5. API and the tab "Market"

| Call | Content |
|---|---|
| `market_on()` | whether the game runs the market |
| `market_season()` | last season: index, sectors, change and its parts, valuation, dividend yield, stress, failed and new listed firms |
| `market_history()` | all quarters, `simulated_from`, weekly points of the last quarter |
| `market_firms()` | listed firms with `fictional`, `label`, index, history and `moves`, the parts of the last change |
| `market_news(ago)` | the printed news of the season `ago` seasons back that belong to the moves, with the attention by week; the seasons that have some |
| `market_fan(years)` | quantiles 5, 25, 50, 75, 95 % by year |
| `news_items()` | news with attention (`news.md`) |

`frontend/scripts/market.gd` fills the last tab of the Economy window (`economy.md`, section 8a). The tab exists from the first quarter of the record on (1999), only in a game that runs the market. From top to bottom:

1. The change of the season in one sentence, in simulated seasons with the largest part of it: surprises of the euro area, profits, the return of the valuation, or a mood without a known cause.
2. Two notes, one sentence each: the market follows the profits and the surprises of the economic model and does not move the economy, and shares cannot be bought; it is one path, drawn by the seed of the game, and not a forecast. (With `couplings.wealth` on, section 4, the first one would be wrong: change it with the switch.)
3. Index, change, valuation and dividend yield as figures.
4. The index on a logarithmic axis (`log_y` of `chart.gd`): the record in grey, simulated quarters in ink, the fan of 15 years behind them, crises as thin lines. Under it: computed from accounts, not an official index. A switch shows the two sectors instead, without the fan.
5. In simulated seasons the four parts of the change in percent of the index (they add up to the change) and the 13 weekly points as a small chart.
6. The news of a season (`frontend/scripts/market_news.gd`; below), only in a game that also runs the simulated news.
7. Valuation and dividend yield over all quarters.
8. The listed firms, the dearest first: name with "(simulated)" unless it is generated, as a link to its row in the tab Firms, industry, share price, change of the season, the part that did most in the direction of the change (its sector, its profits, a failed partner, chance; all parts in the tooltip), a small curve that a click enlarges. A failed firm stays, struck out and marked insolvent, until its successor is listed; the curve of the successor begins with its own listing.

**News of a season.** The last season is shown first; buttons lead to the season before and after and to the next one back with such news. A line in the chart of the index marks a chosen earlier season. The part shows

- the stories that the newspaper printed (`news.md`, section 4) on the market itself (`crash`, `high`) and on events that reach the index through the output of the economic model: `flood`, `shortage`, `outage`, `failure`, `crisis`, `crisis_end`. The second group begins
  with the first season in which the economic model acts (2028 in Austria); before it no event of the game reaches the index. Laws, elections, food, epidemics, consumer prices and limits on water use do not drive it and stay out (`news/market_view.rs`);
- for each story its largest weekly attention and that of four weeks later, and a chart of the attention by week over the season and the next one, as far as it is played (`Rules::weekly`). In the last season a story has "Why?" where the chain of causes has a page.

A story stands beside a move because both come from the same event; nothing measures how much of the move it explains, and the text says that the stories move nothing. Items that were not printed leave the state after eight seasons, so in older seasons the attention is shared among
fewer items and can be a little higher than it was.

It differs from the first proposal in three points. The note on shares stands at the top, where a player would look for a lever, and not in the last line. The chart marks no news but the season chosen below it: crashes and record highs show in the line itself. The weekly points do not move, because a season is played in one step.

The extension is read once a season for the tab (six calls, and one more for every earlier season whose news are chosen).

## 6. Checks

`cargo run --release -p upstream-game --example market_check -- <region> <common> <inputs> <package> <regimes to 2012> [targets.csv]`, 400 paths of 75 years on the real tables. The bands of the prototype were
fixed before; the yearly ones rest on data that may not ship and stay outside the repository.

| Fact | Record | Python | Rust |
|---|---|---|---|
| deviation, % a year | 23.0 | 23.3 | 23.2 |
| excess kurtosis, quarters | 2.9 | 4.2* | 5.0* |
| worst quarter, log points | -43 | -51* | -52* |
| correlation with GDP growth, same quarter | 0.17 | 0.22 | 0.25 |
| deepest fall, % | -71 | -72 | -72 |
| longest time below a peak, years | 32 | 32 | 32 |
| falls of 40 % and more in 100 years | 2.8 | 4.0 | 4.0 |
| price over dividends, 5th and 95th percentile | 16 to 61 | 18 to 45 | 16 to 40* |
| correlation with GDP growth, same year | 0.06 | 0.25 | 0.30* |
| correlation with GDP growth of the next year | 0.31 | 0.08* | 0.10* |
| **inside the band, of 21** | | **16** | **14** |

\* outside the band. Rust misses two more, both narrowly: the upper price-dividend ratio (39.7 against 39.8; the prototype used the yield of a source that may not ship) and the correlation with GDP of the same year (0.30 against 0.26).

Held out, everything estimated to 2012-Q4, 52 origins; error of the distribution (CRPS, log points, lower is better), share of outcomes in the 80 % band:

| Quarters ahead | Rust | Draws of past returns | Python |
|---|---|---|---|
| 1 | 4.84, 0.88 | 5.16, 0.94 | 4.87, 0.94 |
| 4 | 10.36, 0.82 | 11.10, 0.90 | 10.59, 0.84 |
| 8 | 11.90, 0.91 | 13.11, 0.98 | 12.02, 0.93 |
| 20 | 11.88, 1.00 | 17.00, 1.00 | 12.40, 1.00 |

**What shippable data cost.** The prototype took the regimes and the dividend yield from sources that are blocked. With Eurostat alone the regimes come out rarer and stronger (stress in 15 % of the quarters, 2.6 times the calm deviation, against 26 % and
2.4 times), which makes the tails a little too fat. The held-out error is not worse.

**Cost**: 0.004 ms a season for the market, 0.001 for the news, 18 ms for a fan of 75 years.

## 7. Limits

- Shares do not run ahead of the economy. In the record they do (0.31 with GDP of the next year).
- The loading on confidence is not stable over time (22 to 2012, 10 after), and the persistence of the valuation is known only to about 0.92 to 0.98.
- One quarter, 2008-Q4, makes most of the tails.
- The own part of a firm is invented. Two listed firms of one sector differ by design, not by measurement.
- Prices are real; there is no nominal index and no interest rate among the drivers, because it explained nothing.
- The list of the listed firms was not checked against the exchange. New listings happen only after a failure.
