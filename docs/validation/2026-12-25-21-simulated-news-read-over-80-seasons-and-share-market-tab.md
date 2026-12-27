# 2026-12-25: Simulated news read over 80 seasons and share market tab

The model is in `docs/modules/news.md` and `docs/modules/market.md`. Economic model, share market and news on; Austria from 2022 to 2041, seed 1, a law every six seasons, nothing built, elections on. Same campaign before and after; only texts and selection for print changed.

| | Before | After |
|---|---:|---:|
| Seasons with a front page, of 80 | 64 | 42 |
| Simulated stories in print | 125 | 55 |
| Different headlines (names and places left out) | 9 | 22 |
| Most frequent headline | 49 times, in a row | 6 times |
| Stories on a shortage of 49 seasons | 49 | 14 |

What read like a log: the same lead story for twelve years; "unit 1130" in headlines; an insolvency and its successor as two stories; firms with 0.1 % of their industry on the front page; real firms without "(simulated)" in the headline. The measured attention (2.2 and 17 days, 93 %) is unchanged, and every item still counts for it.

**Date of an item.** In a run that starts in another season than winter the date of a story lay one or more seasons before the season of its page. It now follows the page.

**Cost** of a season on the Austrian package: `market_season` 0.01 ms, `market_history` 0.05, `market_firms` 0.04, `market_fan(15)` 3.8, `news_items` 0.16; the whole tab fills in 10 ms, once. A save of the campaign before and after opening the tab (summer 2032) is the same byte for byte.

**Limits.** One seed and a passive player; a player who builds has fewer shortages and so fewer pages. How the sequence reads is a judgement of one reader.

Checks: `news::tests`, `economy_window_checks.gd` (`UPSTREAM_MARKET_CHECK=on`), `market_checks.gd`.
