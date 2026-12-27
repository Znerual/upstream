# 2026-12-25: Share market and simulated news in Rust: facts, held-out fan, identical saves

Branch `game/market-1` on main 3bbaf31. Method and limits: `docs/modules/market.md`, `docs/modules/news.md`. Both are off by default.

**Facts.** `examples/market_check.rs` on the tables of Austria, 400 paths of 75 years, bands of the prototype (entry 2026-12-25-10): 14 of 21 inside, the Python prototype had 16. All parameters now come from data that may ship. The two more that fail are
narrow: 95th percentile of the price-dividend ratio 39.7 (band from 39.8), correlation with GDP of the same year 0.30 (band to 0.26). Both versions fail on excess kurtosis (5.0), the worst quarter (-52 log points), the autocorrelations after a quarter and a year, and **the lead of shares over GDP of the next year (0.10 against 0.31)**.

**Held-out fan**, estimated to 2012-Q4, 52 origins to 2025-Q3, CRPS in log points and share of outcomes in the 80 % band. The windows overlap; 20 quarters hold two or three independent periods. Nothing was changed after this test.

| Quarters ahead | Rust | Draws of past returns | Python |
|---|---|---|---|
| 1 | 4.84, 0.88 | 5.16, 0.94 | 4.87, 0.94 |
| 4 | 10.36, 0.82 | 11.10, 0.90 | 10.59, 0.84 |
| 8 | 11.90, 0.91 | 13.11, 0.98 | 12.02, 0.93 |
| 20 | 11.88, 1.00 | 17.00, 1.00 | 12.40, 1.00 |

**Saves.** `save_check compare` with the campaign to 2100: Ybbs (560 seasons and 30 after the save, 1950 to 2097) and Austria (12 and 4, 1950 to 1954).

| Case | Ybbs | Austria |
|---|---|---|
| models off against main 3bbaf31 | byte-identical | byte-identical |
| economy, market and news on: resumed against uninterrupted | byte-identical | byte-identical |
| the same against a game with the economy alone, without the fields of market and news and their items on the front pages | identical | identical |

The Austrian run ends before the record of the shares begins, so only the run of Ybbs tests the market.

**Cost** of a season to 2100: market 0.0003 ms (median), 0.005 (95 %), news 0.001 ms; largest value 0.010. Target 0.2 ms. A fan of 75 years takes 18 ms, on request.
