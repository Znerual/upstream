# 2026-12-25: Simulated avalanche danger on the map

The layer "Avalanche danger", the bulletin of a region, the page Why of a season with level 4 and the way there from the season report (`docs/modules/views.md`, "Avalanche danger"; `docs/modules/explain.md`). The views read the accessors of the avalanche model (`docs/modules/avalanche.md`, section 5) and change nothing. No rule, score or default changed.

**Levels of the model.** Austria, start 2022, seed 1, first four seasons:

| Season | Regions with level 4 on some day, of 140 |
|---|---:|
| Spring 2022 | 9 |
| Summer 2022 | none, no levels |
| Autumn 2022 | 18 |
| Winter 2022/23 | 121 |

In that winter 29 days had level 4 in at least one region; the most were 99 regions on 4 February 2023. The strip, the numbers on the map, the page Why and the line of the season report agree on these figures.

**Run time**, Austria, 140 regions, 23 lines below avalanche paths, map drawn in software on a loaded machine:

| | ms |
|---|---:|
| `avalanche_season`, `avalanche_links`, `avalanche_why` | below 0.1 each |
| `avalanche_regions` | 0.6 |
| Layer switched on, with all levels of the season | 52 |
| Another day | 13 |

**Checks.** `danger_window_checks.gd` runs inside the economy step in English and German with made-up levels, because the small packages have no release terrain: days with and without a level, the highest day, a click on the map, the statements on what the level is not (in every state), saves without a snow history, a season without levels, the turn between the layers "Transport" and "Avalanche danger", another reading that takes the colours of the map, and the design rules. The page Why has a test in Rust (`explain/tests.rs`).

**Weak parts of the model.** The likely problem and the likely slope direction stand small, with their skill beside them (`docs/modules/avalanche.md`, section 5); there is no compass rose, and the page Why names neither.

**Saves from before the model.** A new entry `short_history` of the season report marks a season whose slopes began with the snow store of their unit. It is written only then, so other saves keep their bytes. The panel says that the levels of the first weeks are too low, and in the season played before the save was made that the snow history is missing.

**Limits.** The skill is that of the model: the level matches the official bulletins on 57 to 58 % of days, no better than simple rules on snowfall, and level 4 has more false alarms than hits. A unit takes the level of the region that holds most of its release terrain, so the borders on the map are those of the units, not those of the warning regions. When the numbers of regions would cover each other, the highest level stays.
