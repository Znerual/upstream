# 2026-12-27: Electricity grid between nine regions: tested against the redispatch record, not built

Stage 4 of the energy extension. The question was whether any line between the nine states is ever full, and whether nine regions give the
congestion that the grid operator recorded. Evidence, sources and the protocol are in `docs/modules/power.md`, section 5; they were committed before the first
result (`f8a4abb2`, count of the balances corrected in the next commit).

Program: `sim/upstream-godot/examples/power_regions.rs`. It plays Austria without decisions from March 2018 to November 2023 (seed 1, hourly balance with prices by
year), gives the hours of the one-node dispatch to the states and tests all 255 splits of the states against the lines between them. `f` is the usable share of the thermal ratings.

## Result

**Neither rule of the protocol is met, so nothing is built.**

One node is enough (`f = 0.7`: under 1 % of the hours congested, under 0.1 % of the consumption to move):

| Case | Congested hours | Share | Energy to move, share of consumption | Met |
|---|---|---|---|---|
| 2021 / 2022 / 2023 | 0 / 27 / 17 | 0 / 0.31 / 0.21 % | 0 / 0.003 / 0.002 % | yes |
| Fleet of the plan for 2030, weather of 2019 to 2023 | 872 to 1,212 a year | 10.0 to 15.1 % | 0.37 to 0.81 % | **no** |
| Fleet for 2040 (no rule) | 2,883 to 3,018 | 32.9 to 36.7 % | 2.3 to 3.4 % | |

The nine regions pass (`f` fitted on 2019 and 2020: 0.427, 1,269 and 940 hours against 1,241 and 968):

| Rule | Limit | Result | Met |
|---|---|---|---|
| (a) hours of 2021 | 406, within 50 % | 1,471 (+262 %) | **no** |
| (a) hours of 2022 | 54, within 50 % | 1,671 (+2,994 %) | **no** |
| (b) hours by month, 2021 and 2022 | r at least 0.5 | -0.28 | **no** |
| (c) state balances 2023, sign | 80 % | 19 of 20 | yes |
| (c) mean absolute error | 100 GWh a month | 104 | **no** |
| (d) west to east | most hours | 985 of 1,471, 1,180 of 1,671 | yes |

## Why

After the test (no rule, not a second test) the exchange with abroad was allowed over any border, up to its lines, instead of the share of each border in the lines:

| Largest use of a split over all hours, share of the thermal ratings | Exchange shared by the lines | Over any border |
|---|---|---|
| Record 2018 to 2023, grid before the Salzburg line | 0.77 | 0.32 |
| Fleet for 2030, all lines | 1.18 | 0.43 |
| Fleet for 2040, all lines | 1.27 | 0.60 |

- All congestion of the 2030 fleet is on one split, Vorarlberg against the rest: the sharing rule sends 17 % of the country's exports there. With a free choice of the border **no line
  between the states is full in any hour, not even with the fleet for 2040**. So the answer depends on where the exchange crosses the border, which the balance does not know.
- With a free choice the fit gives `f` = 0.20 and the same failure: 1,537 and 1,666 hours, r -0.09.
- The record fell from 1,241 to 54 hours in three years while wind and PV grew. The recorded causes are trade through Austria from west to south-east, two lines to Germany and
  transformers inside Tyrol; the gap of the 380 kV ring lay inside Salzburg. A balance of the country without transit has none of these, and nine states cannot show a bottleneck inside a state.

## Defects of the first run and what they changed

The first run (commit after the protocol) is kept as `data/logs/power-grid/regions-test-1.txt`. No verdict changed.

- December 2023 lies in a season after the last one played: its four state balances were counted as 0 GWh. They are left out (20 instead of 24; before, 19 of 24 and 125 GWh).
- The plan was scaled over all years together, so 2018 got too little of the fleet and 2023 too much (6.9 to 29.6 % of the hours of 2019 to 2023). Now every year gets the whole fleet.

## Limits

The states share the country's hours by annual shares (wind and sun of one state follow those of the country), consumption stays that of 2018 to 2023 in the plan cases, the transport model ignores
Kirchhoff's laws, 2023 counts without December, and the record of APG says nothing about the power of internal measures. The hours of the test years were known when the protocol was written.

## Time

Nothing entered the game, so the season costs what it did. Austria, 11 seasons 2021 to 2023, 3 threads, other jobs running: median 1.13 s with the balance off, 1.38 s with it on. The test
of all splits takes 1.0 ms a season (1.9 ms with the free exchange), so time was not the reason.

Reproduce: `pipeline/outage_tables.py years` for the states, a package with `energy/`, `scripts/region_switches.py` with `austria/power_balance:enabled=true,austria/power_balance:prices_by_year=true`, then
`power_regions PACKAGE REGIONS austria STATES.csv 7 4-5=983`. Logs: `data/logs/power-grid/`.
