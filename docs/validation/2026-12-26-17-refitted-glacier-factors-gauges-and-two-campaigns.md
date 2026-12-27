# 2026-12-26: Refitted glacier factors: runoff gauges and two campaigns to 2100

Question: entry 2026-12-26-14 asks for new precipitation factors of the glaciers. What do they move in the country runs and in the game?

**Method.** Two packages that differ in the glacier band table and the flood record computed from it: the one in use (mean factor by area 1.35) and the refitted one (1.26). Run on 2026-12-27, seed 1, 1950 to 2100, one thread each. Program of commit 938fae1c (main 2b6a896e), region tables of a1165324 (main e76f7961, firm network on).

| Campaign | Points, in use | Points, refitted |
|---|---:|---:|
| Passive, to 2000 / 2050 / 2100 | 46.8 / 48.7 / 48.6 | 46.8 / 48.7 / 48.5 |
| Steady, to 2000 / 2050 / 2100 | 52.0 / 58.2 / 59.7 | 52.0 / 58.2 / 59.9 |

- The sum of the GDP moves by 0.000 % (passive) and 0.012 % (steady). In the steady campaign single decisions and elections differ (36 laws against 46), so its 0.2 points are one seed and no effect of the glaciers that could be told from chance.
- The program prints "poor" for the steady run on the test package, because the references of the grades belong to the package name `austria`. By that reference (58.4 to 2100) both steady runs are "excellent".
- The scores of 2026-12-26 (48.5 and 59.3) are of an older main and not comparable run by run.

**Runoff gauges.** The median KGE stays at 0.775 (1963-1992) and 0.746 (1993-2023). Nine gauges move by more than 0.01 in 1993-2023, both ways: Oetztaler Ache at Tumpen 0.81 to 0.84 and at Huben 0.85 to 0.87, Ruetz at Kroessbach 0.82 to 0.84; Salzach at Bruck 0.70 to 0.68, Zemmbach at Sausteinaste 0.30 to 0.28. The sediment gauges within a factor of 2 stay at 21 of 30, their median ratio goes from 0.87 to 0.84.

**Decision.** Use the refitted factors: the held-out glacier areas are closer to the surveys (entry 2026-12-26-14) at no cost for the runoff.
