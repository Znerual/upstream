# 2026-12-27: Electricity grid, second round: border met, internal lines and state balances failed, not built

The first round (2026-12-27-07) failed because transit, the lines to Germany and bottlenecks inside states were missing. This round adds them and tests once on 2023 to 2026. Protocol, model and rules:
`docs/modules/power.md`, section 6; sources: `docs/research/power-grid-data.md`; program: `pipeline/grid_congestion.py`. Commits: protocol `52e4c9e1`, amendment `1e024506`, freeze `402a1d59`.
The form of the model was chosen on 2019 to 2022 *before* the protocol was written; the record of 2023 to 2026 was sealed until the test, except for the items listed in section 6.2.

## Result: failed, nothing is built in the game

| Rule | Border (St. Peter - Germany) | Internal (Tauern/Pongau - Weissenbach) |
|---|---|---|
| (a) 2023, model / record, hours | 1,163 / 1,324 (-12 %) met | 42 / 363 (-88 %) **no** |
| (a) 2024 | 957 / 1,104 (-13 %) met | 127 / 295 (-57 %) **no** |
| (a) 2025 | 1,784 / 1,760 (+1 %) met | 103 / 68 (+51 %) **no** |
| (a) 2026 to 25 December | 2,414 / 2,185 (+10 %) met | 92 / 180 (-49 %) met |
| (b) months, r (limit 0.5) | 0.83 met | -0.27 **no** |
| (d) direction (80 %) | 94 % met | 58 % **no** |
| (f) area under the curve (0.7 and above month and hour) | 0.763, month and hour 0.673: met | 0.462, month and hour 0.552: **no** |
| (g) drivers of the game, January to November 2023 | 1,101 / 1,289, r 0.72: met | 42 / 349, r -0.43: **no** |

| Rule over both | Result | Met |
|---|---|---|
| (c) 70 state balances, 18 months from January 2024 to June 2026 | right sign 56 of 70 (80 %) | yes, exactly at the limit |
| (c) mean absolute error, limit 100 GWh a month | 126 GWh | **no** |
| (e) place, limit 0.7 | 0.716 (0.632 in the additional print for the game) | yes |

The same constant as in 2019 to 2022 (2,460 hours a year) would have missed 2023 and 2024 by 86 and 123 %, so the border element carries information about the years.

## Why (looked at after the test, no second test)

- **Internal.** Weissenbach was the cause of the internal hours up to 2021. After the new conductors the few hours that remain come from other places: no line of the network ranks the hours of 2023 to March 2025 better than 0.68, and free weights with one test
  year left out reach 0.43 to 0.76. The 906 hours lie on 171 days, with peaks in the morning and the evening. Line outages, special switching and transformers (APG names West Tyrol, Zell am Ziller, St. Peter, Zaya, Tauern) fit that
  picture, but the record names no element, so this cannot be shown.
- **State balances.** Vorarlberg has the wrong sign in six of eight cases (mean error 272 GWh); without it the error is still 107 GWh. Carinthia (172) and Salzburg (175) follow: the storage plants of the states do not run in parallel, but the model gives
  every state its share of the country's hours. Burgenland (16), Vienna (61) and Tyrol (92) are good.
- **Leak found on the way.** Actual generation less load less schedules contains the redispatch itself; as a predictor it gives an area of 0.88 to 0.96 and proves nothing. Such predictors were banned before the protocol.

## Defects

- 22 hours of 2025 carry the spelling `AT>DE (Tennet)`, which the frozen program does not count. The spelling was in the list printed before the freeze and was overlooked. With them the record of 2025 has at most 1,782 hours; no verdict changes.
- The state balances of January to March and June 2025 were unseen too, but the protocol had named 2024 and the months from September 2025 only; they were not used. In January, February and May 2025 APG names Carinthia both as feeder and as consumer.
- For September 2025 and for 2026 except February, May and June no balance was found in the text of the press releases, so these months are missing.

## What it would take

1. A record that names the element and the power of each measure (ENTSO-E Transparency 13.1.A) and the outages of lines (10.1.A/B): both need the token.
2. Hourly generation of the large plants (ENTSO-E 16.1.A), so that the storage of each state follows its own plants.
3. An unseen period: 2023 to 2026 is now spent for the border and the internal element. Open are 2027 onwards and, for a model of single elements, the ENTSO-E fields that nobody here has read.

Open data can already give the *power* of the cross-border measures (schedules less physical exchange, CC BY 4.0): about 590 GWh in 2023, 445 in 2024, 651 in 2025 and 940 in 2026 to 25 December, in the hours of `AT>DE Tennet` and above the mean of
the other hours. APG names 722 GWh for all redispatch of 2023 and 667 GWh for 2025.

Reproduce: `grid_congestion.py fetch`, `fit`, `test --open-the-seal`; hours of the game with the example `power_hours`. Logs, sealed files and the output `test-1.txt` of the only test: `data/logs/power-grid-2/` (not in git).
