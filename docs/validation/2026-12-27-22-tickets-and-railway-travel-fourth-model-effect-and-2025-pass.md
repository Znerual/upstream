# 2026-12-27: Tickets and railway travel, fourth model: effect and 2025 pass, unseen holders and 2015 to 2019 fail; stays off

Command: `economy2_passengers tickets|history|counterfactual|next` and `economy2_state_tickets` on the branch `game/ticket-travel-4-model` (`7bee83e8`). Protocol `5a739a82`, amendment 1 `498dfe32`, constants and predictions `17d4eca8`, all before the unseen outcomes were read. **No change of the game.** Method and all numbers: `docs/research/klimaticket.md`, section 15.

| Test | Model | Record | Result |
|---|---|---|---|
| H1 Linz, residents with a yearly pass, October 2017 (unseen) | +201 % | +114 % | passed (half to twice) |
| H2 Innsbruck, adults with a yearly pass, February 2016 (unseen) | +70 % | over +140 % | **failed** |
| H3 Salzburg, end of 2022 (unseen) | +43 % | no count of the same kind | open |
| H4 Carinthia, January 2023 (unseen) | +236 % | +400 % | passed |
| H5 Styria, September 2022 (unseen) | +235 % | +82 % | **failed** |
| H6 Berlin, social ticket 27.50 to 9 EUR, sales of 2023 (unseen) | +144 % | +84 % | passed |
| H7 mean error of the five, logarithm (unseen) | at most 0.35 | 0.67 | **failed** |
| R1 railway 2025 against 2024 (weak: the total was in the project's notes) | +1.5 % | +0.9 % | passed |
| R2 railway 2008 to 2015; 2015 to 2019 (known) | +12.9 %; +8.5 % | +18.0 %; +11.6 % | passed; **failed** (0.72 points a year, 0.7 allowed) |
| R3 railway 2019 to 2024 (known) | +12.3 % | +12.0 to +12.8 % | passed |
| R4 effect of the national ticket on the railway (known) | +7.5 % | 3 to 6 %, at most 8.0 | passed |
| R5 14 events abroad (known) | slope 1 | 1.23 [0.06, 2.27] | passed |
| H9 Deutschlandticket 2025 against 2024 (known) | +4.6 % | +1 to +9 % | passed |

Amendment 1 (a commuter for every job in place of half a one) was found because R2 missed. It is right by itself, but R2 is no evidence any more. Trains by line: a second error of the counting program was repaired; the rule still fails (54.4 % of the train-km, 4 of 54 lines miss; `docs/research/mobility-model.md`, section 16.2).

The coupling `passengers`, `tickets.enabled` and `state_tickets.enabled` stay off, with the second model.
