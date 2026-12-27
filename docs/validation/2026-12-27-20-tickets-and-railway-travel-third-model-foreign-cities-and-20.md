# 2026-12-27: Tickets and railway travel, third model: foreign cities and 2019 to 2024 pass, Deutschlandticket, 2015 to 2019 and effect fail; stays off

Command: `economy2_passengers tickets|history|counterfactual` and `economy2_state_tickets` on the branch `game/ticket-travel-3-model` (`2edbd850`). Protocol `786bc83f`, constants and predictions `944a10cb`, both before the unseen outcomes were read. **No change of the game.** Method and all numbers: `docs/research/klimaticket.md`, section 14.

| Test | Prediction or model | Record | Result |
|---|---|---|---|
| V1 Geneva, yearly passes after 700 to 500 CHF (unseen) | +34 % | +30 % | passed |
| V2 Prague, yearly coupons after 4,750 to 3,650 CZK (unseen) | +52 % | +66 % | passed |
| V3 Deutschlandticket, users 2025 against 2024 (unseen) | +19 % | +1 to +9 % | **failed** |
| V5 tickets by state 2023 and 2025, 16 values (known) | largest miss 13.9 % | 15 % allowed | passed, in sample |
| V7 railway travel after cheaper fares, 14 events abroad (unseen) | slope 1 | 1.22 [0.05, 2.26], right sign in 11 | passed, only just |
| V8 railway 2019 to 2024 | +12.9 % | +12.0 to +12.8 % | passed |
| V9 railway 2015 to 2019 | +7.5 % | +11.6 % | **failed** |
| V10 new part of the holders' travel | 25 % | 20 to 40 % | passed |
| V11 effect of the national ticket on the railway | +8.5 % | 3 to 6 %, at most 8.0 | **failed** |

After the protocol four more variants of the holders were tried on known data, and the price of Upper Austria was changed to the mean of its variants. Both are stated in section 14.7, and both were made before the unseen outcomes were read.

The coupling `passengers`, `tickets.enabled` and `state_tickets.enabled` stay off, with the second model.
