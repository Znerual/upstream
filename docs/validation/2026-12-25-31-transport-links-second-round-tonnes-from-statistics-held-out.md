# 2026-12-25: Transport links: second round, tonnes from statistics, held-out passes and closures

Command: Python prototype in the working copy (`data/logs/transport/scripts/`: `graph2.py`, `flows2.py`, `check2.py`, `snow.py`, `hazard2.py`, `debris2.py`; not versioned, no code of the game changed). Method, sources and all results: `docs/research/transport.md`, sections 9 to 11.

**Question.** Can the corridor graph meet the road tonnes of the five main passes within 30 %, choose the right detours and close links with a realistic frequency, with fitted and held-out records kept apart?

**Set-up.** 40 nodes in Austria, tonnes from Eurostat and Statistik Austria instead of the trade table, tolls, climb and lorry bans in the route cost. The split between fitted and held-out records was committed before the comparison (960a86f). Six changes followed after the first look, listed in section 10; one of them moved the Semmering from held out to fitted.

**Results.**

| Test | Before (2026-12-25-30) | Now | Record | Outcome |
|---|---|---|---|---|
| Brenner, Schoberpass, Semmering, road, million t (fitted) | 30.7, 23.1, 16.4 | 29.4, 16.3, 6.0 | 38.3, 19.5, 6.4 | within 30 % |
| Tauern, Wechsel (held out) | 25.1, 9.8 | 11.2, 17.7 | 15.8, 21.3 | within 30 %, Tauern at the edge (0.71) |
| Reschen, Felbertauern (held out) | 0.5, 1.1 | 2.4, 2.2 | 0.6, 0.8 | **failed**, 3.9 and 2.6 times |
| Rail: Brenner, Tauern, Schoberpass, Semmering (held out) | 11.8, 9.7, 7.4, 9.5 | 12.1, 4.4, 6.7, 8.0 | 13.9, 6.9, 5.8, 9.3 | Tauern too low (0.64) |
| Lorry counts, 38 sections (one used for a correction) | none | median ratio 1.02, 76 % within 30 % | | good |
| Trade between states, 13 goods groups, million t | 135.7 from the trade table | 74.6 from distances | none | 53 of the 61 million t too much are stone, gravel, glass and cement |
| Tauern 1999: Schoberpass, Brenner | 15 %, 68 % | 32 %, 38 % | 38 %, no growth | half |
| Gleinalm, June 2024 (held out) | none | 93 % over Bruck | nearly all | right |
| Arlberg road tunnel 2024 (held out) | none | four of five sections | | Pfänder has the wrong sign |
| Felbertauern 2013, EUR million | 0.4 | 4.8 | 0.76 to 1.41 | **failed**, too much traffic |
| Snow rule on the Arlberg, 95 mm in three days, fitted on 2017/18 to 2020/21 | 8.8 days a year | 1.9 days, 0.67 closures a year | about 2 days, 0.7 closures (lower bound) | frequency right |
| Snow rule, winters 1998/99 and 2011/12 (held out) | 1999 found | 1 of 1; **0 of 3** and one false alarm | | **failed** for 2011/12 |
| Flood August 2005 on the Arlberg railway | missed | missed; debris rule at 0.96 of its threshold | closed 102 days | **miss**, not repaired |

**Reading.** The size and the cost of the main flows are now usable. The time and place of single historic closures are not predicted, because daily weather on units of about 100 km2 smooths the storms; the game can have realistic frequencies only. No records of closure durations exist for floods and debris flows, so these stay estimates; for snow there are eight dated closures (mean 2.9 days).

**Decision.** The prototype is good enough to build cost and capacity on corridors in the economic model. Tonnes on small passes must not be shown as facts. Section 11 of the research page holds the plan. It also corrects an error of the first round: saves with eight causes of a loss are refused when a ninth is added, so a reader for them is part of the work. Nothing is switched on by this entry.
