# 2026-12-25: Avalanche danger level: extent of the high levels against the bulletins of all states, new law

Command: `avalanche_hindcast PACKAGE TABLES --from 1993 --dump FILE` (example of `upstream-godot`); the ratings of the services stay outside the repository. Protocol, all tables and limits: `docs/research/avalanche.md`, section 20; the protocol was committed in bc97c4d2, before the test.

**Question.** The game showed level 4 in 99 of 140 regions on 4 February 2023, and 121 regions with it in the winter. Is that too much, above all in the east?

**Answer.** Not on that day: the bulletins had 90 regions at level 4, also in Styria (14 of 27), Carinthia (7 of 28) and Upper Austria (8 of 9), and 107 in the winter. But the law gave level 4 twice as often as the bulletins over all days, most of all in early winter.

**Cause.** Limits from the bulletins of 1994 to 2011, which gave the levels 3 and 4 more often than later ones, and no use of the depth of the old snow. The height and the amount of release terrain of a region are not the cause.

**Change.** One feature more, the logarithm of the snow depth three days before; weights from Tyrol 1994 to 2020, limits from Tyrol 2006 to 2020. Test on 37,371 region days, November 2021 to December 2023:

| | Before | New | Bulletin |
|---|---|---|---|
| Same level, all regions | 0.524 | 0.559 | |
| Same level, Tyrol | 0.537 | 0.575 | |
| Same level, the other states, never fitted | 0.518 | 0.553 | |
| Region days at level 4 | 5.2 % | 3.6 % | 2.5 % |
| Level 4 found; false alarms | 74 %; 64 % | 70 %; 51 % | |
| Regions that reach level 4, 2021/22; 2022/23; November and December 2023 | 96; 119; 136 | 89; 112; 105 | 93; 107; 89 |
| Regions at level 4 on 4 February 2023 | 99 | 105 | 90 |

**Not solved.** 4 February 2023 itself, Lower Austria (6 of 6 regions against 1) and Upper Austria stay too high; the level falls too slowly after a storm; in Tyrol fewer days at level 4 are found (59 against 68 %). The fault was seen in the test winters, so the test is not fully blind.

**Older trigger of damages.** The avalanche rule of `hazards.toml` fires at level 3 or 4 on 97 % of its winter days, but 43 % of the region days at level 4 have no trigger. A common rule is proposed and not built.

**To 2100** (seed 1, passive): days at level 3 or 4 per region and winter from 60 (1991 to 2020) to 35 (2081 to 2100), before 69 to 41.

**Units and regions.** The level uses the release terrain of the region itself, not the region that a unit is assigned to (which holds 70 % of the terrain). No figure of this entry depends on the assignment. The package step now writes the outlines of the regions (`avalanche/region_lines.json`, 174 KB); a package needs the step `avalanche` again to have them, the new law works without.

**Canton of Bern.** The download failed again (time out after 100 s), so the frozen test of 2026-12-25-57 is still open.

**Decision.** The three criteria of the protocol hold, the new law is in the region table. The levels stay for display only; two Austrian campaigns (1950 to 1954, 2023 to 2030) differ from main only in the levels and reasons of the last season, the depths in the memory of the regions and the wording of the hazard messages. The message on damaged supply works has a new wording, because it said "A avalanche".
