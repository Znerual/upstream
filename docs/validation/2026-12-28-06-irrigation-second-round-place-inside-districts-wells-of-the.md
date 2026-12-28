# 2026-12-28: Irrigation, second round: place inside districts, wells of the farms, start by crop, limits by groundwater level; scenarios and references

Further record and 14 new criteria, written before any change: `docs/research/irrigation-record.md`, sections 6 and 7 (commit 5f0169b6). Base: main dde7f138. Passive campaign from 2002, seed 1, `irrigation_trace`.

**Finding.** 18 of 23 criteria pass. The place inside the districts, the start by crop and the separate wells work: the irrigation of the Weinviertel falls from 11.2 to 3.7 million m3 a year (bound 6.8), and the fields of the district Gänserndorf outside the Marchfeld from 26 to 5 %.
**The spread between dry and wet years is still too small** (criteria 2, 11, 12), and the new limits by groundwater level close too much of the Seewinkel (19, 20).

**Rules changed.** (a) Irrigated land inside a district weighted by the water its groundwater body gives for irrigation (`irrigation_bodies.csv`). (b) Farms have a source of their own on the aquifer cell of the unit, which towns cannot use; both compete through the level. (c) Irrigation starts at 30 % (field crops) or 45 % (vegetables, potatoes) of the usable water, LBEG (2018).
(d) Limits by groundwater level, from 1998 in the district Neusiedl am See, and as the law `well_level_rule` in the whole country. (e) A pumping quota cuts the yearly volume of the farms' permits (133 mm). (f) The irrigation programme stops at the irrigable area (155,084 ha). (g) Old saves keep their fields.

**Criteria.** All 23 with bounds and values of both rounds are in section 8 of the note. The five that fail:

| No. | Criterion | Bound | Round 1 | Round 2 |
|---|---|---|---:|---:|
| 2 | Withdrawn in 2022, million m3 | 36 to 82 | 77.3 | 83.8 |
| 11 | Withdrawn in 2010 | 9 to 36 | 53.1 | 37.8 |
| 12 | Marchfeld, largest over smallest year | 3.1 to 6.9 | 1.21 | 1.83 |
| 19 | Seewinkel restricted on 1 September 2022 | 11 to 44 % | no rule | 58 % |
| 20 | The same in 2018, 2019, 2020 | at most 5 % | no rule | 0, 0, 18 % |

- **Not all criteria were a blind test.** An interim run printed 1 to 5, 10 to 12 and 14 while the start of irrigation was still open. The start then came from the source, not from a fit. The quota was changed after its first run failed criterion 22 (-2 to -3 %; now -55 %).
- **Cause of 2, 11 and 12:** vegetables and potatoes reach the season limit in almost every year, and the irrigated area is the same in every year. In the record the area swings by 2.6 times.
- **Cause of 19 and 20:** one limit level for a unit, taken from the model's own campaign from 1970 to 1997. The authority closes sub-regions by their gauges.
- **Criterion 16** (people short of water in Lower Austria in the summer of 2015, 2.5 %) passes, but the same units are short in wet years too. It shows weak wells, not villages that run dry in a drought.

**What else moved** (main dde7f138 against this branch).

| | Before | After |
|---|---|---|
| Household water not delivered, passive to 2100, seeds 1 to 3 | 0.000 % | 0.006, 0.018, 0.015 % |
| Wells and reservoirs that the steady strategy builds to 2100, seeds 1 to 3 | 6, 5, 2 wells; 1 reservoir each | 79, 90, 85 wells; 5, 6, 5 reservoirs |
| Groundwater level, mean 2002 to 2023, m | | Marchfeld -0.05, Seewinkel +0.01, Parndorfer Platte and Heideboden +0.37, Weinviertel +0.14 |
| Lowest 7-day flow of summer, mean 2002 to 2023, m3/s | March at its mouth 70.4, two streams of the Marchfeld 0.44 and 0.45 | 69.9, 0.34, 0.36 |
| Groundwater nitrate, mg N/L (measured) | Marchfeld 14.20 (10.97), Seewinkel 19.12 (7.50), Heideboden 16.72 (4.83) | 14.04, 19.10, 16.73 |
| Losses of the solver, mean 2002 to 2023, million EUR a year | 6 | 9 |
| GDP, mean to 2100, six campaigns | | -0.02 to 0.00 %, worst season -0.32 % |
| Play time of a season | | +1.7 % (1950 to 1965, three runs each), no difference 2012 to 2020 |

- **The wells of the steady strategy follow a real need now.** Round 1 left 7 works at most; the 10,187 wells before it answered a false shortage. 0.02 % of the household water is a small need, and it lies in few units.
- **The scores rise by 3 points on Austria, and the reason is weak.** The share of people with safe water goes from 95.7 to 96.7 %. In a few units with groundwater just above the nitrate limit (50 mg/l) the town no longer has the spare wells of the farms, takes part of its water from the river, and the mixture falls just below the limit.
  Examples in 1964: a unit of the southern Vienna Basin from 55.9 to 47.7 mg/l, one in the Seewinkel from 53.5 to 48.5. Two units go the other way. This is a threshold on a nitrate level that is itself wrong in the Seewinkel, not better water management.

**Old saves.** A save of main after round 1 (summer of 2003) loads and plays on. Its 6,414 fields keep area, start and season limit exactly; the farms get their own wells and the town keeps its own part. Limits by groundwater level do not act in such a game, because its fields carry no standing under the rule.

**Nitrate, Seewinkel and Heideboden** (2.6 and 3.5 times too high): not caused by irrigation or recharge, not repaired. Diagnosis in section 8 of the note.

**Scenario targets.** With the towns served, a passive run won "The summer of 2003" (both packages) and "The dry years" (Austria). New targets, in the middle between the passive and the scripted runs of seeds 1 to 3:

| Scenario, package | Objective | Old | New | Passive | Scripted |
|---|---|---:|---:|---:|---:|
| drought-2003, Austria | ecology, autumn 2005 | none | 0.545 | 0.539 | 0.551 |
| drought-2003, Greimpersdorf | the same | none | 0.635 | 0.617 | 0.652 |
| dry-years, Austria | ecology, autumn 2020 | 0.538 | 0.547 | 0.540 | 0.554 |
| recovery, Austria | ecology, autumn 1970 | 0.534 | 0.553 | 0.541 | 0.564 to 0.574 |
| drought-2003, dry-years, both packages | delivered water | 0.75 to 0.92 | 0.99 | 0.998 to 1.000 | 0.999 to 1.000 |

In "The last of the ice" the passive run delivers 0.999 and loses on the standing abroad (37.9 against 45); its targets are unchanged, like those of the floods and "The rivers come back". The scripted run meets every new target in every seed.

**References of the scores** (passive / scripted, means of seeds 1 to 3; protocol of entry 2026-12-27-22, 96 runs, all ended with return code 0; the six Austrian campaigns of main were played again and gave the values of that entry):

| Package | To | Before | Now | Now: passive seeds 1, 2, 3 | Now: scripted seeds 1, 2, 3 |
|---|---|---|---|---|---|
| Ybbs at Greimpersdorf | 2000 | 62.0 / 70.4 | 62.2 / 70.4 | 62.2, 62.2, 62.2 | 70.4, 70.4, 70.4 |
| | 2050 | 64.5 / 73.4 | 64.9 / 73.4 | 64.9, 64.9, 64.9 | 73.4, 73.6, 73.3 |
| | 2100 | 63.1 / 73.5 | 63.7 / 73.5 | 63.7, 63.7, 63.7 | 73.8, 74.2, 72.6 |
| Ybbs at Opponitz | all | | unchanged | | |
| Austria | 2000 | 48.8 / 51.8 | 50.1 / 53.3 | 49.8, 49.5, 50.9 | 53.4, 52.8, 53.7 |
| | 2050 | 51.2 / 55.9 | 54.1 / 58.6 | 53.6, 53.9, 54.7 | 58.5, 58.4, 58.9 |
| | 2100 | 50.3 / 57.2 | 53.7 / 60.1 | 53.2, 53.6, 54.3 | 59.8, 60.3, 60.3 |

The delivered-water targets bind: with the environmental flow law at its highest level alone, the summer of 2003 delivers 0.938 and the dry years 0.964, against a target of 0.99. The old targets would have passed.

**Open.** (1) An irrigated area that answers the weather of the year. (2) Limit levels by sub-region. (3) Nitrate: denitrification in the reduced gravels of the Seewinkel. (4) A town that mixes river water into nitrate-rich groundwater should pay for its treatment. (5) `austria-5km` has not been rebuilt.

**Merge gate** (`scripts/gate.sh merge --changed-results`, commit bd678a80 on main 05956c14): exit 0. Resumed and uninterrupted runs are equal in the three campaigns (ybbs, austria, austria-2023), and all three differ from main, as intended. The references were measured on main 9e00a7ac plus this branch; main's later merges state that the default campaigns are unchanged, and the campaigns to 2100 were not played again.
