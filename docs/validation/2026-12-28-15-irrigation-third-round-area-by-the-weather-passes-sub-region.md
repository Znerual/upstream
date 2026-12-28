# 2026-12-28: Irrigation, third round: area by the weather, passes, sub-regions, permits that bind, wells of the towns; scenarios and references


Evidence and 12 new criteria, written before any change: `docs/research/irrigation-record.md`, sections 9 to 11 (commit 0f1531b6); all 35 criteria with their values in section 12. Base: main 05fe0271 (round 2). Passive campaign from 2002, seed 1, `irrigation_trace`, the same values again after the merge of main fe1e727f; groundwater nitrate from `river_quality`, campaign from 1961.

**Finding.** Of the 23 old criteria 19 pass (round 2: 18), of the 12 new ones 6. The irrigated area follows the weather now, and the years 2010 and 2022 come inside their bounds. **The restriction of the Seewinkel is not better, nobody runs short of water in a drought, and the nitrate of the Seewinkel and the Heideboden is still 2.6 and 3.5 times too high.**

**Rules changed.** (a) The irrigated land of every crop lies on three soils (120, 160, 200 mm per metre), and an irrigation runs as passes of 16 to 40 mm. A field that never reaches the start of irrigation stays dry. (b) Vegetables for processing are a crop with a short season and 50 mm. The permit volume (133 mm) binds without a quota.
(c) 18 sub-regions of the Seewinkel (17 with wells of their own) close one by one. (d) Town wells hold 1.2 times the demand (0.8 before), the river intake 0.1 (0.5); river and reservoir water pays its treatment. (e) No change to nitrate. (f) Old saves keep their rules.

**Criteria that fail**

| No. | Criterion | Bound | Round 2 | Round 3 |
|---|---|---|---:|---:|
| 12 | Marchfeld, largest over smallest year | 3.1 to 6.9 | 1.83 | 1.89 |
| 16 | People of Lower Austria short of water, summer 2015 | 1 to 9 % | 2.5 % | 0 |
| 19 | Seewinkel restricted, 1 September 2022 | 11 to 44 % | 58 % | 76 % |
| 20 | The same in 2018, 2019, 2020 | at most 5 % | 0, 0, 18 % | 4, 1, 21 % |
| 26 | Irrigated area 2022 over 2010 | 1.7 to 3.8 | 1.0 | 1.62 |
| 28 | Depth on the irrigated area in 2022 | 53 to 120 mm | 128 mm | 133 mm |
| 30 | Seewinkel closed, fourth quarter of 2022 | 15 to 58 % | 58 % | 82 % |
| 32 | Sub-regions closed: recorded, others | at least 4 of 6, at most 4 of 12 | | 4 of 6, 11 of 12 |
| 33 | Nitrate, mg/l: Seewinkel, Heideboden | 22 to 50, 14 to 32 | 85, 74 | 85, 74 |
| 35 | People short, dry over wet summers | at least 1.5 | equal shares | nobody short |

- **Repaired:** 2 (2022: 83.8 to 71.8 million m3) and 11 (2010: 37.8 to 30.4). Two decisions behind them were taken after an offline run had shown the volumes: the crop of (b) and the binding permits. No number was fitted, but these criteria are not blind.
- **Seewinkel** (19, 20, 30, 32): the limits of the authority are not published. The rule from the gauges closes 70 % of the area on the observed wells themselves in the third quarter of 2022, against 18 % by the authority. Limits taken from the audit would pass and prove nothing.
- **Nitrate, tested and withdrawn:** denitrification with the recorded reduced share of the Seewinkel (0.46) and the common half-life (2.5 years) brings the body from 85 to 12 mg/l (measured 33) and the Parndorfer Platte from 70 to 59, out of its bound. In one mixed box the reaction eats the nitrate of the oxic part too. Next: a store with an oxic and a reduced part.

**What the river water did to the scores.** The gain of round 2 on Austria is gone, and it was not earned. Rivers give 0.001 % of the public water now, close to the record (at most about 1 %). The share of people with safe water, mean of the passive campaign to 2100, falls from 96.7 to 95.5 %, and the score to 2100 by 4.0 points (3.4 after the merge of the works).
Checked by a run with the old sizes (wells 0.8, river 0.5) and everything else new, seed 1 to 2000: passive 49.6 points against 48.0 with the new sizes (round 2: 49.8), scripted 53.8 against 51.8 (53.4). So the sizing of the town works moves the scores, not the irrigation. The price of river water is charged but almost never due.

**What else moved** (round 2 against this branch)

| | Before | After |
|---|---|---|
| Household water not delivered, passive to 2100, seeds 1 to 3 | 0.006, 0.018, 0.015 % | 0.000 % each |
| Wells and reservoirs of the steady strategy to 2100, seeds 1 to 3 | 79, 90, 85 wells; 5, 6, 5 reservoirs | 30, 46, 30 wells; 3, 11, 3 reservoirs |
| Groundwater level, mean 2002 to 2023, m | | Marchfeld +0.02, Seewinkel +0.05, Parndorfer Platte and Heideboden -0.03, Weinviertel -0.04, Tullnerfeld -0.08 |
| Lowest 7-day flow of summer, mean 2002 to 2023 | | rivers in Austria at most -0.7 %; largest fall abroad 0.17 m3/s (-6 %, two units on the Isar near Munich) |
| GDP 2002 to 2023, passive | | at most 0.04 % in any season |
| GDP to 2100, six campaigns | | mean -0.003 to +0.021 %, worst season -0.25 % |
| Play time of a season | | +2.0 % (1950 to 1965, median of six pairs side by side); an earlier test, one after the other under rising load, gave +7 % |

**Old saves.** A save of round 2 (summer of 2003) loads and plays on. After three more seasons (winter of 2004) the outflow, the score and the recorded facts are equal bit by bit to those of the old version. Its 6,402 fields get `pass_mm = 0`; the works keep 0.8, 1.2 and 0.5. A save of round 1 loads as well.

**Scenario targets.** Unchanged. 78 scenario runs, of them the two drought scenarios again after the merge: a passive run wins none, the scripted run meets every target in every seed. The rivers still decide the drought scenarios (Austria 0.539 against a target of 0.545 and 0.551 scripted).

**References of the scores** (passive / scripted, means of seeds 1 to 3; protocol of entry 2026-12-27-22, 96 runs on this branch with main 38a5afde. Main then gave works and power stations water of their own (fe1e727f), so the 18 campaigns and the two drought scenarios with seed 1 were played again on the merged state; these values count. All 122 runs ended with return code 0. The first set gave 0.4 to 1.0 points less on Austria and the same on the Ybbs):

| Package | To | Before | Now | Now: passive seeds 1, 2, 3 | Now: scripted seeds 1, 2, 3 |
|---|---|---|---|---|---|
| Ybbs at Greimpersdorf | 2000 | 62.2 / 70.4 | 62.0 / 70.4 | 61.9, 62.0, 62.0 | 70.4, 70.4, 70.3 |
| | 2050 | 64.9 / 73.4 | 64.4 / 73.4 | 64.4, 64.4, 64.4 | 73.4, 73.5, 73.3 |
| | 2100 | 63.7 / 73.5 | 63.0 / 73.5 | 63.0, 63.0, 63.0 | 73.7, 74.1, 72.6 |
| Ybbs at Opponitz | all | | unchanged | | |
| Austria | 2000 | 50.1 / 53.3 | 48.9 / 52.1 | 48.7, 48.8, 49.1 | 52.5, 51.6, 52.1 |
| | 2050 | 54.1 / 58.6 | 51.3 / 56.5 | 51.2, 51.3, 51.4 | 56.6, 56.2, 56.8 |
| | 2100 | 53.7 / 60.1 | 50.3 / 57.8 | 50.3, 50.3, 50.4 | 57.4, 57.8, 58.2 |

`regions/common/modes.toml` needs no change: its default reference (60 / 70) is for packages that were not measured.

**Package `austria-5km`.** **Not finished.** With `country-5km.toml` the step `irrigation` ran through, and the step `display` wrote every table (3.4 GB, with the economy, transport and avalanche tables that main's package of 2026-12-22 lacks) up to `export_well_limits`. That program plays a campaign to 1997 on 4,776 units and held 7.2 GB of memory; the limit for a session on this machine is 6 GB, so it was stopped after about 8 minutes.
The level limits (`level_limits.csv`) and the flood record are therefore missing, and no campaign was played on the 5 km map. The program did load the package and play on it. The step needs about 8 GB of free memory.

**Merge gate** (`scripts/gate.sh merge --changed-results`, commit e1903e29 on main bc81e05d): exit 0. Resumed and uninterrupted runs are equal in the three campaigns, and all three differ from main, as intended. A first gate had failed on packages older than the exporter code; they were rebuilt with the same content.
