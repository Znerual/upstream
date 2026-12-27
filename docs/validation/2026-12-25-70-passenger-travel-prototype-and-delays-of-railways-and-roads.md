# 2026-12-25: Passenger travel prototype and delays of railways and roads in snow, cold and heat

Offline study, nothing in the game changed. Scripts in `data/logs/mobility/` (not versioned): `scripts/evaluate.py`, `scripts/exper.py`, `scripts/heatcold.py`, `scripts/nodes.py`, `weather_delay/analyse.py`, `german_eval.py`, `fi_analyse.py`, `austria_monthly.py`. Research, protocols and all numbers: `docs/research/mobility.md`.

**Passenger prototype**, 2,114 zones, fitted to national trips and lengths and to the modes of Vienna and the large cities. Two variants (A: time in proportion, B: long times count less).

| Held-out test | Required | A | B | Outcome |
|---|---|---|---|---|
| Car km per person, eight states | within 20 % | 2 of 8 | 3 of 8 | **failed** |
| Share of public transport, eight states | within 5 points | 8 of 8 | 8 of 8 | passed |
| Commuters between states, correlation of logarithms | above 0.9 | 0.54 | 0.54 | **failed** |
| Light vehicles at 141 stations, median ratio; within 30 % of it | 0.7 to 1.0; half | 0.75; 47 % | 0.59; 50 % | **each fails one part** |
| New line Vienna to St. Pölten 2012, change less the controls (record +32 points) | half to twice | +40 | +31 | passed |
| Railway passenger-km (record 14.8 bn) | none set | 5.9 | 6.6 | less than half |
| Season step on 59 nodes, numpy | none set | 1.7 ms | | without new routes |

**Weather and delays**, split fixed before.

| Test | Fit | Test years | Outcome |
|---|---|---|---|
| Swiss trains, 5 to 15 cm of new snow, delay | 0.55 min [0.20, 0.95] | 0.40 | repeated |
| the same, 15 to 30 cm | 1.07 [0.52, 1.43] | 0.45 | **not repeated** |
| the same, 30 to 50 cm | 2.83 [1.13, 3.05] | 3.12 | repeated, 8 weeks |
| Finnish freight trains, 5 to 15 cm, share of speed | 0.980 [0.971, 0.989] | 0.980 | repeated |
| Finnish lorries on main roads, 5 to 15 cm, share of speed | 0.988 [0.981, 0.994] | 0.987 | repeated |
| Swiss trains, gusts over 90 km/h, delay | 0.42 [0.25, 0.55] | 0.12 | **not repeated** |
| Broken rails and buckles in Austria 2020 to 2023, year by year | level of 2016 to 2019 | correlation 0.06 and 0.31 | **not predicted** |

**Reading.** Snow slows a line and seldom blocks it: no excess of blocked railway sections on the day of a snowfall, 1.2 points on the day after 15 to 30 cm. The passenger model carries changes, not levels: long trips and commuters between states are missing.

**Decision.** No default changes. The freight model gets the table of section 5.5. Phase 1 needs two markets (daily and long-distance trips) and starts from the recorded base year.
