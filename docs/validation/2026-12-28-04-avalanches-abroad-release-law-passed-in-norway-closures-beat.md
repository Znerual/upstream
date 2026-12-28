# 2026-12-28: Avalanches abroad: release law passed in Norway, closures beat the snowfall but miss the figures asked for, damages failed

Command: `uv run --project pipeline python -I pipeline/avalanche_abroad_judge.py test release|damage|closures`. Protocol 5da6a444 (before any unseen record was read), freeze 3bc15831. All tables: `docs/research/avalanche.md`, sections 32 and 33. Each test was run once; the laws are those of the entry 2026-12-27-23, unchanged.

| Part | Result | Asked for | |
|---|---|---|---|
| **Release**, register of Norway, 33 winters, 4,275 days and squares | | | **passed** |
| R1 great winters within a factor of 2 (does not decide) | 5 of 7 | 5 | met |
| R1b great winters in the 90 % interval; width; more likely than the rivals | 6 of 7; 12.5; -177.2 against -178.9 | 5; 20; yes | met |
| R2 winters in the 90 % spread | 28 of 33 | 28 | met |
| R3 area under the curve, days | 0.866 | 0.805 (snowfall) | met |
| R4 rank correlation of the winters | 0.664 | 0.612 (snowfall) | met |
| **Closures**, 7 road lines of British Columbia, 247 closures in 12 winters | | | **failed** |
| C1 to C3 against the snowfall: found; false; rank | 131; 128; 0.714 | above 88; at most 157; at least 0.394 | met |
| K1 to K3: share found; share false; rank | 53.0 %; 51.8 %; 0.714 | above 56 %; at most 36 %; 0.825 | not met |
| **Damages**, Norway, 99 days and squares (100 needed), 41,213 triggers each | 15.2 % found | above 20.2 % (present rule) | **failed** |

**Great winters.** The low median (0.19 to 0.47 of the record in South Tyrol) is mostly no fault of the form: with winters chosen by their record a right law has sorted medians of 0.31 to 0.86. Fifteen repairs were tried on Austria; with winters left out none is better than no repair. The law was left as it is.

**In the game.** No number changes. Closures keep the snow rule, damages the rule of `hazards.toml`, the danger level its law. The text on the avalanches in the panel "Avalanche danger" names both registers.

**Limits.** The weather abroad is that of grids and of a reanalysis; at the Sustenstrasse this alone costs 7 of 32 closures found. The Norwegian register nearly stops in 2018. Half of the avalanches with damage there fell with less than 17 mm of snowfall in three days, which the law hardly knows. The winter 2026/27 stays closed.
