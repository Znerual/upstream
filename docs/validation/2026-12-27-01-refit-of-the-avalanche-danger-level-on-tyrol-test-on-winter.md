# 2026-12-27: Refit of the avalanche danger level on Tyrol, test on winter 2024/25: both steps failed

Command: `uv run --project pipeline python -I pipeline/avalanche_blind.py weather --to 2026`, then `test`, run once after the freeze in commit ff63c698. Protocol, frozen laws and all tables: `docs/research/avalanche.md`, section 25. **No change of the game.**

Question: level 3 is too frequent and level 4 falls on the wrong days. Does a refit on Tyrol, with the winters 2021/22 to 2023/24 added, correct it? Fitted on Tyrol only (licence); variants chosen by leaving out each of the three winters in turn; tested on the ratings of all seven services, 1 November 2024 to 30 April 2025.

**Checks before the test.** New weather against the package in December 2023: no difference in 446 units on 29 days. Levels of that month: 38 of 4,200 change, by the units abroad. Present law against the model: no difference on 786,660 region days from 1993 to April 2024, nor on 25,340 of the test winter.

**Choice in Tyrol**, 15,800 region days: A3 (weights and limits of levels 1 to 3) has the same level on 56.11 % against 56.08 %; B2 (law of level 4 with the snowfall of the next day) finds 59.1 % against 57.9 % of the days at level 4, false alarms 30.3 % against 30.4 %. Both gains are about five region days.

**Test**, 18,108 region days, 87 of them at level 4 in the bulletins on 8 days:

| Step A (A3) against the present law | Present | A3 | Asked for | Result |
|---|---|---|---|---|
| A1 Share at level 3 or 4, distance from the bulletins (10.7 %) | 10.2 points | 9.8 points | at most 6.8 | **failed** |
| A2 Distance smaller in the samples | | 98 % | at least 90 % | met |
| A3 Same level | 57.8 % (10,472) | 58.2 % (10,544) | at least 1 point more | **failed** (0.4) |
| A4 Days at level 3 or 4 found | 69.4 % (1,349 of 1,944) | 68.7 % (1,335) | at most 5 points fewer | met |
| A5 Same level by state, worst | | Vorarlberg, 0.9 points lower | at most 1 point lower | met |

| Step B (B2) against the present law | Present | B2 | Asked for | Result |
|---|---|---|---|---|
| B1 Days at level 4 found | 47 % (41 of 87) | 56 % (49 of 87) | at least 5 points more | met |
| B2 More of them in the samples | | 86 % | at least 80 % | met |
| B3 False alarms at level 4 | 59.4 % (60 of 101) | 59.8 % (73 of 122) | not higher | **failed** (0.4 points) |
| B4 Regions kept at 4 on the first day on which the bulletin leaves it (60) | 1.7 % | 1.7 % | at most 3 points more | met |
| B5 Same level | 57.8 % | 57.8 % | at most 0.5 points lower | met |

**Verdict: both steps failed.** Step A takes away 4 % of the excess instead of a third. Step B finds 8 more days at level 4 with 13 more false alarms, nearly all in the storm of 28 and 29 January 2025; it misses its criterion for false alarms by two region days.

**Reading.** On a winter never seen the present law has the same level on 57.8 % of the region days and finds 41 of 87 days at level 4. It gives level 3 or 4 on 21.0 %, the bulletins on 10.7 %.

**Decision.** The present law stays, by the protocol. The winter 2024/25 is spent; the ratings of 2025/26 were not downloaded and stay unseen.
