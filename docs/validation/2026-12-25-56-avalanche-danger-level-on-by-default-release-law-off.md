# 2026-12-25: Avalanche danger level on by default, release law off

Commands: `avalanche_campaign PACKAGE REGIONS 2101 1 OUT.csv [FROM]` and `avalanche_hindcast PACKAGE TABLES --from 2013` (examples of `upstream-godot`), `save_check compare`. Full tables: `docs/research/avalanche.md`, section 19. Decision of the owner; no new claim for the release law.

**Question.** What does a new campaign pay for the danger level, does anything else change, and what does the player see to 2100 and in an older save?

| Item | Result |
|---|---|
| State of the game without the avalanche part, on against off | same values in every field; one more line in the season report at level 4 |
| Saved and resumed against uninterrupted, danger on, and release on | same bytes (Ybbs, Austria) |
| Danger levels against the version before | same bytes (2018 to 2023) |
| Winter season, 8 threads | 0.11 to 0.13 s at load 13 to 19, 0.22 s at load 32; budget 0.2 s |
| Campaign to 2100, seed 1, passive | 3,064 s against 2,978 s (+2.9 %) |
| Save after a winter, Austria | 21.49 MB against 20.09 MB |
| Main problem against Tyrolean bulletins (6,252 region days not used for the limits) | among those listed 69 % (always "wind slab" 83 %), same first problem 48 % |
| Save without the model in a year of generated weather | level too low for two to three weeks: same level 47 % in week 1 and 83 % in week 4 after 1 December, 61 % and 79 % after 1 March |
| Days at level 3 or 4 per region and winter, 1991 to 2020 and 2081 to 2100 | 69 and 41 |
| Dry and wet problem days, same periods | 89 to 44; 35 to 39, moved from spring into winter |

**Against Mayer et al. 2024.** The fall of the dry days, the rise of the wet days in the high regions and their shift into the winter agree in direction. The rise in the high regions is too strong (73 % against 5 to 30 %), and below 2,000 m the model does not show the expected fall of the wet days.

**Decision.** `danger` on, `release` off. The levels are for display and are named as simulated.
