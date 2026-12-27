# 2026-12-27: Tickets and railway travel, fifth model: holders follow the record, fares abroad fail, unseen tests lack cases; stays off

Command: `economy2_passengers tickets|history|counterfactual|next` and `economy2_state_tickets` on the branch `game/ticket-travel-5`. Protocol `1d2fc48e`, amendment 1 `5ee591ff`, constants and predictions `2469e9af`, all before the unseen outcomes were read. Method and all numbers: `docs/research/klimaticket.md`, section 16.

| Test | Model | Record | Result |
|---|---|---|---|
| (a) holders within half to twice (unseen) | Berlin, pupils, free from August 2019: 176,900 | 360,186 | **open**, 1 case of 5; that case is a miss (2.04 times) |
| (b) smaller price changes (unseen) | GA -2.25 %, Nuremberg -0.5 %, Dresden -0.1 % | +0.8, +1.1, -5.0 % less the trend | **open**, 3 cases of 5; 1 of 3 signs |
| (c) railway abroad over five years (unseen) | United Kingdom +1.64, North Macedonia -1.90 % a year | +2.11, -12.39 | **open**, 2 countries of 3; mean error 5.5 points (0.7 allowed) |
| (d) railway 2026 against 2025 | +0.9 % | none yet | prediction |
| (a0) five spent cases of round 4 | | | 5 of 5 within a factor of two |
| R1 railway 2025 against 2024 (spent) | +1.8 % | +0.9 % | passed |
| R2 railway 2015 to 2019; 2008 to 2015 (known) | +8.7 %; +13.2 % | +9.5 %; +16.8 % | passed (-0.18 and -0.44 points a year) |
| R3 railway 2019 to 2023; to 2024 (known) | +6.6 %; +12.6 % | +8.9 %; +12.0 % | passed |
| R4 effect of the national ticket (known) | +7.5 % | at most 8.0 | passed |
| R5 14 events abroad (known) | slope 1 | 1.21 [0.05, 2.26], 10 of 14 signs | **failed** (11 needed) |
| R6 T2c and S8, no dependence on the calendar | | | **failed as written**: holders that follow counts depend on it |

The record of the railway used before (`rail_pa_typepas`) has a break in 2016, when some 0.2 bn person-km entered it; `rail_pa_total` replaces it for every year. The model had passed R5 in round 4 with the elasticity fitted to the old record.

`passengers`, `tickets.enabled` and `state_tickets.enabled` stay off, so the standard campaigns do not change. The growth of commuting now follows the jobs at both ends (an error of the switched-off model of main).
