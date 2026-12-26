# 2026-12-26: Avalanche danger level after storms and a law for level 4; correction for the northern rim and common trigger of damages not confirmed

Command: `avalanche_hindcast PACKAGE TABLES --from 1960 --dump FILE` and `avalanche_campaign PACKAGE REGIONS 2101 SEED OUT.csv` (examples of `upstream-godot`); the ratings of the services stay outside the repository. Protocols, all tables and limits: `docs/research/avalanche.md`, sections 21 to 23; the protocols were committed in 66db20d2 and b8fc088b, before the tests.

**Danger level.** Three steps, fitted on Tyrol 1994 to 2020, tested once on 37,371 region days of all states from November 2021 to December 2023:

| | Before | Rim (failed) | Storm | Storm and own law for level 4, **adopted** | Bulletin |
|---|---|---|---|---|---|
| Same level | 0.559 | 0.554 | 0.560 | 0.562 | |
| Region days at level 4 | 3.6 % | 3.6 % | 3.3 % | 3.1 % | 2.5 % |
| Level 4 found; false alarms | 70; 51 % | 72; 49 % | 69; 48 % | 71; 43 % | |
| Regions still at 4 on the first day on which the bulletin leaves it | 43 % | 35 % | 25 % | 18 % | |
| Upper and Lower Austria, region days at level 4 | 7.1 % | 4.6 % | 6.8 % | 5.7 % | 2.1 % |
| Tyrol, level 4 found | 59 % | 64 % | 56 % | 60 % | |

- **After storms:** corrected in good part, by the snowfall of each of the last three days and a law of its own for level 4.
- **Upper and Lower Austria:** not solved. Part of the cause is a drift far larger than where the law was fitted, and a law that does not know what snowfall a region is used to; little release terrain is not a cause. The correction halves the excess, but costs 0.5 points of the same level over all regions, slightly more than the protocol allows (Styria).
- **Tyrol's lost days at level 4:** not recovered (60 %; 68 % before validation 2026-12-25-58). The false alarms there fall from 36 to 29 %.
- The test winters have been used before, so the test is not blind.

**Common trigger of damages** (50 mm of snowfall in three days, level 3 or more, at least 2 km2 of release terrain; switch `damage`, off). On 985 dated unit days of the winters 1961/62 to 1991/92, not used to choose the rule, it finds 39.3 against 36.9 % of the events, but triggers 18 % more often from November to April where 10 % were allowed: **not confirmed**. In campaigns to 2100 (seeds 1 to 3) 6 % more triggers, 321 against 291 damages, 129 against 117 million EUR.

**Correction of 2026-12-25-58.** The research page said that the common rule triggers as often as the present one. That compared winter days of one with whole years of the other; from November to April it triggers 16 % more often.

**Decision.** The new law is in the region table, for display. The switch `damage` stays off. Two Austrian campaigns (1950 to 1954, 2023 to 2030) differ from main only in the levels and reasons of the last season and in the message that counts the regions at level 4.
