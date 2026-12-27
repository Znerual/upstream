# 2026-12-27: Avalanches: release passed under an amended protocol, closures failed by one alarm, damages and level failed in South Tyrol

Command: `uv run --project pipeline python -I pipeline/avalanche_forest.py test release|damage|closures|level`. Protocol 69fd011b (before any fit), amendment 55088f96 (before any unseen record was compared), freeze da519fe7. All tables: `docs/research/avalanche.md`, sections 28 to 31. Each test was run once.

| Part | Result | Asked for | |
|---|---|---|---|
| **Release**, register of South Tyrol, 19 winters, 734 days and squares | | | **passed, amended protocol** |
| R1 great winters within a factor of 2 (reported, does not decide) | 1 of 7 | 5 | not met |
| R1b great winters in the 90 % interval; width; more likely than the rivals | 6 of 7; 14.8; -75.0 against -83.9 | 5; 20; yes | met |
| R2 winters in the 90 % spread | 16 of 19 | 16 | met |
| R3 area under the curve, days | 0.898 | 0.812 and 0.817 (snowfall) | met |
| R4 rank correlation of the winters | 0.913 | 0.817 (snowfall) | met |
| **Closures**, Sustenstrasse, 50 closures in 21 winters | | | **failed** |
| C1 found; C2 false alarms; C3 rank | 32; 19; 0.867 | above 28; at most 18; at least 0.825 | C2 not met |
| **Damages**, register of South Tyrol | 19.9 % found | above 21.9 % | **failed** |
| **Level**, South Tyrol, 35,081 region days | 47.4 % the same | 51.5 % (present law 50.5) | **failed**, all four criteria |

**The amendment decides the result of the release.** With the protocol as first written it would have failed by R1. In a dry run on 500 invented records a right law met R1 in 7 % of the cases, so R1 cannot tell right from wrong. R1b is met by the right law in 87 %, by snowfall in 0 to 8 %.

**In the game.** Switch `events`, on: avalanches by unit and day in the panel "Avalanche danger", for information. No line closes and nothing is damaged by them. Closures, damages and the danger level are unchanged. The rates of Rust equal those of the frozen script (99.6 % of 4.8 million unit days within 1 %, 0.06 % in the sum).

**Limits.** In six of the seven greatest winters the median is 0.19 to 0.47 of the record. The register covers one province south of the main ridge. The law of the level gained 8 points in Tyrol with winters left out and lost 3 in South Tyrol. The winter 2026/27 stays closed.
