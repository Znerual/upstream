# 2026-12-28: Avalanches: days with damages and the danger level passed on unseen data and are on, closures failed again

Commands: `uv run --project pipeline python -I pipeline/avalanche_roads.py test closed|damage|columbia`, `pipeline/avalanche_level.py test no|at`. Protocols 5f8e09c8 and c0621484 (each before its unseen records were opened), freezes 1a1d151b and 94d67919. All tables: `docs/research/avalanche.md`, sections 34 to 39. Each test was run once.

**Why the older tests failed.** The criteria K1 to K3 for closures could not have been met by the true law (power 0 %), C1 to C3 in 64 to 90 % of tries. The failure of the damages was genuine (power 98 and 100 %). The new criteria had a power of 88 % (closures, Norway), 99 % (damages) and 91 % (closures, British Columbia).

| Part | Result | Asked for | |
|---|---|---|---|
| **Damages**, Norwegian roads from July 2018 on, 227 days | | | **passed** |
| order of the days and valleys, area | 0.876 | above 0.822 and 0.830 (snowfall) | met |
| found with 8,755 alarms each | 37.0 % | above 27.8 % (snowfall) | met |
| rank of the valleys; seasons in the spread | 0.571; 8 of 8 | 0.55; 6 | met |
| **Closures**, the same roads, 377 days | | | **failed** |
| order; found | 0.877; 5.8 % | above 0.804; above 2.7 % | met |
| rank of the valleys | 0.653 | 0.80 | not met |
| **Closures**, British Columbia, winters 2019/20 to 2023/24, 306 closures | | | **failed** |
| order; found; rank of the lines | 0.829; 4.6 %; 0.473 | above 0.725; above 2.6 %; 0.35 | met |
| winters in the spread | 3 of 5 | 4 | not met |
| **Level**, Austria, 1 November to 22 December 2026, 2,975 region days | | | **passed** |
| same level as the bulletin | 62.5 % | 59.6 % (one point above the law before) | met |
| level 3 or 4 (bulletins 33.3 %) | 37.8 % | at most 2 points further away than the law before (42.0 %) | met |
| level 3 or 4 given and shown, of given or shown | 0.657 | 0.584 (law before 0.604) | met |
| **Level**, Norway, winters 2020/21 to 2025/26, 20,672 region days | | | **passed** |
| same level | 61.8 % | 55.3 % (5 points above the most frequent level of region and month) | met |
| level 3 or more: share (bulletins 28.2 %); found | 29.6 %; 64.6 % | within 10 points; 55 % | met |
| level 4: right; found | 42.6 %; 27.0 % | 10 % (five times its share); 10 % | met |

**Weak points.** Level 4 is not found reliably: 27 of 106 region days in November and December 2026, where the law before found 79 with 178 wrong ones (the new one has 64). On days with damaged buildings and railways in Norway, all seen before, the law of the damages is no better than the snowfall rule. The laws were explored on development data before the first protocol was committed.

**In the game.** The switches `level` and `damage` are on, `release` stays off. The Rust model gives the frozen levels on all 7,280 region days of the Austrian test. The limit of the damages gives as many days as the snowfall rule from 1961/62 to 2022/23 (25,565 against 25,562 unit days).

**Effects, switches `level` and `damage` on against off** (`scripts/campaign_cache.sh`, program and package the same in each pair, package `53bbad6c…`, processor path):

| Run, Austria | Points off | Points on |
|---|---|---|
| to 2100, passive, seeds 1; 2; 3 | 50.3; 50.3; no change | 50.3; 50.0; no change |
| to 2100, scripted, seeds 1; 2; 3 | 57.4; 57.8; 58.2 | 58.0; 57.8; 58.1 |
| to 2050, passive; steady | 51.2; 56.6 | 51.2; 56.7 |
| to 2000, passive; steady | 48.7; 52.5 | 48.7; 52.5 |

- **Scenarios:** 78 runs of all packages. No objective changes between met and not met; the points move by at most 0.2 (`last-ice` and `recovery`, scripted). The packages of the Ybbs have no avalanche tables and stay the same. No target or reference was changed.
- **Damages, passive campaign 1950 to 2100, seed 1:** 292 damages for 116.8 million EUR against 279 for 111.6. Trigger days 52,596 against 57,001: more before 2000, fewer after.
- **Time, model alone, winter season, 3 threads, load below 9, means of three runs:** 0.29 s; without the forests of the level 0.24 s; without forests and events 0.17 s. **The budget of 0.2 s is exceeded.**
- **Old saves:** two saves written by main 77dd5310, before a winter and before a summer, load and play on; in the one before the winter the river flow and the points of the fourth season after it equal those of main (the only one that main prints).
