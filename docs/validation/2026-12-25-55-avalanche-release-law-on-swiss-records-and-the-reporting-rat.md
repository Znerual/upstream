# 2026-12-25: Avalanche release law on Swiss records and the reporting rate of the Austrian cadastre

Protocol: `docs/research/avalanche.md`, section 16, committed before the comparisons (S3 before its file was opened); full tables, sources and licences in section 17. No change of code or of the law. Scripts and downloads are offline under `data/logs/avalanche/`.

**Question.** Does the release law agree with a record that it was not fitted to, and why does it miss five great winters in Austria?

| Test | Required | Result | Outcome |
|---|---|---|---|
| S1: snowfall part of the law with measured new snow at 119 Swiss stations, great winters against fatal avalanches onto buildings and roads | two thirds within a factor of 2 | 4 of 9 | **failed** |
| The same against avalanches with damage | two thirds | 3 of 4 | passed, few winters |
| S1: rank correlation of the winters, law against three-day sum | higher | 0.41 against 0.44 (75 winters), 0.62 against 0.61 (20 winters) | **failed**, no better than snowfall |
| S2: shipped law with its layers at Davos, 21 winters | above the three-day sum (0.30) | 0.12 with station snow, -0.17 with reanalysis | **failed**; the record also grows more complete with time |
| S3: event cadastre of the canton of Bern | as S1 | the server did not answer | **not made** |

| Great winter | Law with station snow over law with the snow of the game | Swiss law over record | Cause |
|---|---|---|---|
| 1950/51 | 2.4 | 0.5 | forcing (reanalysis before 1961) and record |
| 1953/54 | 1.5 | 0.18 | law (short storm on little snow), partly forcing |
| 1983/84 | 1.0 | 0.28 | law (short storm) |
| 1987/88 | 1.1 | 1.0 | law or record, not decided |
| 2008/09 | 1.1 | 1.6 | probably record |

**Record.** In ordinary winters the Austrian cadastre holds 16 % (1990s) to 77 % (2000s) of what the law gives at the level of its best recorded winters. In 1998/99, 469 of 812 avalanches have no day and were never counted, so the agreement in that winter is weaker than entry 2026-12-25-53 says.
Counted as completely recorded, all eleven great winters lie in the spread of the law; that assumption uses the result and does not pass the gate.

**Decision.** The gate stays and is not met. The model stays switched off.
