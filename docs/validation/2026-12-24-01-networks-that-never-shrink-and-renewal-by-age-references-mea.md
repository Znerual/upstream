# 2026-12-24: Networks that never shrink and renewal by age: references measured again


The water and sewer networks no longer shrink when the population falls, people who return are no new connections, and the renewal
follows the age of the pipes with 1.3 % a year as the lower bound (commits 7f04f74 and 3214e86, merged as bbdb5de). The change also acts
with the economic model off, so the references of the grades and the scenarios were measured again: campaigns to 2100 and every scenario
of the three packages, passive and scripted, seeds 1 to 3, elections held (96 runs, all with return code 0, merge commit bbdb5de, the
economic model, the hourly balance and the outages off). "Before" is entry 2026-12-23-06.

**Almost nothing moves.** Points, means of the seeds:

| Package | Year | Passive before | Passive now | Scripted before | Scripted now |
|---|---|---:|---:|---:|---:|
| Ybbs at Greimpersdorf | 2000 / 2050 / 2100 | 62.0 / 64.5 / 63.0 | the same | 70.3 / 73.4 / 73.8 | the same |
| Ybbs at Opponitz | 2000 / 2050 / 2100 | 66.3 / 69.4 / 68.8 | the same | 74.6 / 78.5 / 78.3 | the same |
| Austria | 2000 | 47.8 | 47.8 | 51.7 | 51.7 |
| | 2050 | 49.5 | 49.5 | 57.4 | 57.4 |
| | 2100 | 49.1 | 49.1 | 58.5 (58.47) | 58.4 (58.43) |

The only score that differs is the scripted campaign of Austria to 2100, seed 3: 58.7 before, 58.6 now. The mean falls from 58.47 to
58.43 and crosses the rounding; the reference in `regions/austria/scenarios.toml` and `docs/modules/modes.md` is 58.4 now. The change is
far below the spread of the seeds (0.4 points).

**Scenarios**: every objective of every scenario has the same value as before in all digits that were printed in entry 2026-12-23-06,
all 13 scripted scenarios are won in all three seeds and no passive one is won. The debt objectives are read in 2020 or earlier, and the
networks differ only from autumn 2020. The thin margins are the ones of entry 2026-12-23-06 and are unchanged: "The rivers come back"
on Austria, seed 2 (0.5488 against 0.548), and the flood damage (5,281 and 5,285 against 5,300).

**Not measured**: the fund, grants and network costs themselves were not compared here; one passive campaign of Austria (seed 1) before and after
the change gave mandatory costs in the 2090s of 353 and 364 million EUR a year and a reserve in 2099 of 11,260 and 10,911 million EUR
(run of the branch, not repeated here).
Campaigns with the economic model, the hourly balance or the outages on were not part of this measurement.

Logs: `data/logs/integ-1224/` (`summary.txt`, `meas/`).
