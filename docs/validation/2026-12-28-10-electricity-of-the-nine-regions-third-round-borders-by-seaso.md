# 2026-12-28: Electricity of the nine regions, third round: borders by season met, states after the record failed

Branch `game/power-grid-3`. Rules and power: `docs/modules/power.md`, section 7, committed before each freeze (49f0e3d6, 0e60c499). Freezes a1690491 and 667015d2, each tested once.

**Diagnosis of round 2.** The internal line had no usable target (APG names no element, its record is non-commercial and spent). The state balances gave every state its share of the country's hydropower and were tested on press figures. Lines, hours and redispatch are therefore
left out; redispatch against Germany from open data reached r 0.13 to 0.47 on development years with what the game simulates (limit 0.5) and was not tested.

**Tests on unseen years.**

| Rule | Limit | Test 1 (2013 to 2017, 2024; flows 2015 to 2017) | Test 2, second form (2018 to 2023, 2025) |
|---|---|---|---|
| H1 hydropower, largest error of a state | 12 % | 13.9 %, **failed** | 12.2 %, **failed** |
| H2 split of hydropower against constant shares | below | 287 / 324 GWh, met | 165 / 267 GWh, met |
| S1 balance: mean, largest state | 700, 1,500 GWh a year | 594, 1,602, **failed** | 635, 1,545, **failed** |
| S2 surplus or need right | 85 % | 78 %, **failed** | 89 %, met |
| S3 balance against the last three years | below | 594 / 1,027, met | 635 / 672, met |
| S4 consumption, largest state | 15 % | 10.1 %, met | 5.3 %, met |
| S5 last year: error, right | 1,000 GWh, 7 of 9 | 1,478, 9, **failed** | 805, 7, met |
| B1 border by season: error, direction | 350 GWh, 90 % | 289, 100 %, met | |
| B2 against a quarter of the year | below | 289 / 375, met | |
| B3 border by year from 2012: error, direction | 1,700 GWh, 80 % | 1,082, 100 %, met | |
| B4 against 2012 unchanged | below | 1,082 / 1,387, met | |

The years of test 2 had entered earlier rounds as inputs; they were not compared with this model before. The chance to pass all rules of test 2 was one in eight on hindcasts.

**On by default.** Net flow over the six borders by season from 1990 on; consumption, sources and balance of the nine states for 2005 to 2025, as data of the record applied to the mix of the game. **Off, not built:** states after 2025, single seasons of a state, lines, hours, redispatch.

**Effect on the game: none.** The figures are worked out from the saved seasons when the Energy window asks (27 microseconds a call on Austria; with `enabled = false` the section is gone). No result, reference, target or save format changes; the save identity of the gate compares three campaigns with main.
The six campaigns to 2100 were not played again, because no rule of the game reads the figures.

**Against the record** (Austria from 1988, no decisions): hydropower of a state 178 GWh a year off (2005 to 2025), its balance 169 GWh, the flow over a border 83 GWh a year (1990 to 2024).
