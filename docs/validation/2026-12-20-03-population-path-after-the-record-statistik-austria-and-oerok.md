# 2026-12-20: Population path after the record: Statistik Austria and OeROK projections

Task: after the record (1950-2023) the people of the demand tables held their 2023 values, so a zoning law passed after
2023 had no growth to act on, and water demand, sewer loads and flood exposure froze. The people of every unit now follow
the official projection of its municipality's district and Bundesland (`docs/modules/population-path.md`).

Branch `game/population-1`, rebased on main fce20cd (flood-peak round, storm field, integration). Packages:
`data/export/austria` (a copy of main's package), `austria-5km`, `ybbs-opponitz` and `ybbs-greimpersdorf` of main, with
the demand step re-exported (adds `demand/unit-zones-2023.csv`). Binary: the branch's `modes_run` and `zoning_run`. Arms:

- **main**: the region tables of fce20cd (no population path, household sizes of the edition before);
- **pop**: the region tables of the branch (population path, main scenario; household sizes of the Haushaltsprognose
  2026).

Logs: `data/logs/pop/meas/` of the worktree (`run.sh`, `zoning.sh`, `zoning2.sh`, `compare.py`, `compare.txt`).

### 1. Record years

- **Demand tables.** `upstream-cli demand --year 2023` rebuilt on the four packages writes `demand-2023.csv` and
  `population-zones-2023.csv` byte for byte as before; only `unit-zones-2023.csv` is new.
- **Unit tests.** `DemandTable::at` gives the same rows for every year up to the last table year with and without a path;
  a campaign plays the same seasons (outflows, summaries, people) up to that year
  (`actions::population_path_tests::the_record_years_replay_with_the_population_path`).
- **Scripted runs.** Reference campaigns and scenarios, seeds 1 to 3 (the layout of main's r9 and r11), 96 runs per
  arm, `UPSTREAM_RUNS_EVERY=4`:
  - in all 96 pairs the season lines up to 2023 are identical; the first differing line is in 2024 or 2025 for the
    Austria runs and 2027 to 2035 for the Ybbs runs;
  - the 72 scenario runs that end before 2023 are identical in every number;
  - the main arm equals the coordinator's r11 (`archive-1220-peaks/r11`, main's binary) in every score, mean and target
    of all 96 runs, so the branch without the path is main.

### 2. Population totals against Statistik Austria

Main scenario. The model's people of the Austrian municipalities (sum over the units of the people by municipality,
`unit-zones-2023.csv`, times the factors) and the national people of the game (the units owned by Austria, scale 1,
`zoning_run` column `people`):

| Year | Statistik Austria (annual mean) | Model, Austrian municipalities | Game, Austrian units |
|---|---|---|---|
| 2023 | 9,130,736 | 9,126,074 | 9,345,888 |
| 2030 | 9,282,972 | 9,279,000 | 9,496,870 |
| 2050 | 9,330,849 | 9,327,900 | 9,544,917 |
| 2080 | 9,037,219 | 9,034,200 | 9,255,771 |

- The municipalities follow the national projection within 0.05 % (the 2023 base of the population grid is 4,700 people
  short of the register mean).
- The game's national people are 2.3 to 2.5 % higher in every year, as before the change (9.35 million in 2023): units owned by
  Austria hold 338,000 people of Bavarian and Czech municipalities on the border (held at 2023), and units owned by the
  neighbours hold 118,000 Austrians.
- Growth and ageing scenarios (switch `scenario`, not measured in campaigns): the municipalities reach 11.37 and 7.44
  million in 2080 (Statistik Austria 11.38 and 7.45).

### 3. Scores and key columns after 2023

Means over seeds 1 to 3, main -> pop (`compare.txt`; unchanged values once):

| Run | Points | Safe share | Debt/GDP | Approval |
|---|---|---|---|---|
| Austria campaign, passive | 49.30 -> 49.33 | 0.956 | -0.0059 -> -0.0058 | 61.1 -> 61.2 |
| Austria campaign, steady | 60.60 -> 60.43 | 0.9689 -> 0.9688 | 0.00077 -> 0.00114 | 53.1 -> 53.4 |
| Austria last-ice, passive | 42.9 -> 41.9 | 0.9396 -> 0.9368 | -0.0049 -> -0.0047 | 58.9 |
| Austria last-ice, laws, rivers, health, supply, climate | 55.17 -> 54.50 | 0.9543 -> 0.9526 | -0.00037 -> -0.00024 | 50.7 -> 50.3 |
| Greimpersdorf campaign, passive | 62.97 -> 63.03 | 0.9768 -> 0.9767 | | 70.0 |
| Greimpersdorf campaign, steady | 73.60 -> 73.80 | 0.9835 | | 62.9 -> 63.0 |
| Opponitz campaign, passive | 68.70 -> 68.80 | 0.9836 | | 71.6 |
| Opponitz campaign, steady | 78.33 | 0.9836 | | 64.0 |

- The scores to 2050 move by at most 0.05 points; the scores to 2100 by at most 0.2 points, except last-ice, where the
  safe share falls by about 0.002 to 0.003 (more people in the sewage chain and on the same works) and the points by
  0.7 to 1.0. The last-ice targets: summers 0.868 -> 0.869 (passive) and 0.987 -> 0.985 (with the strategy), standing
  unchanged within 0.1.
- Household water requested (Austria, passive, seed 1, national, million m3 a year): 383.6 -> 389.8 in 2030 (+1.6 %),
  385.9 -> 394.1 in 2050 (+2.1 %), 389.4 -> 385.7 in 2080 (-1.0 %). The Ybbs packages scale their national figures to
  the fixed people of `society.toml`, so their national household water does not change; their units' demand does.
- GDP and electricity demand do not depend on the people: the output differs only through the budget (below 0.05 %),
  the electricity demand is equal.
- Scores and targets in `modes.toml` and `scenarios.toml` are not changed; the coordinator measures them again.

### 4. Zoning laws after the record

Austria package, seed 1, laws ordered from 2025 (`zoning_run data/export/austria LAW LEVEL 2025 2100 1`).

**Building ban in the HQ100 zone** (level 100, passive enforcement):

| | 2024 | 2030 | 2050 | 2080 and 2100 |
|---|---|---|---|---|
| main: HQ100 people, no law and ban | 1,190,854 | 1,190,854 | 1,190,854 | 1,190,854 |
| pop: HQ100 people, no law | 1,197,762 | 1,215,717 | 1,233,053 | 1,201,019 |
| pop: HQ100 people, ban | 1,197,762 | 1,209,898 | 1,206,368 | 1,170,031 |
| pop: kept out of the zone | 0 | 5,819 | 26,685 | 30,988 |
| pop: expected annual damage, no law / ban (million EUR a year) | 229.8 | 232.3 / 231.5 | 233.4 / 229.9 | 226.6 / 222.4 |

- Before the change a ban passed after 2023 did nothing. With the path it keeps 2.2 % of the HQ100 people out by 2050 and
  2.6 % by 2100, and lowers the expected damage by 1.5 % (2050) and 1.9 % (2080).
- The HQ30 zone falls from 844,969 to 828,411 in 2050 and the HQ300 zone from 1,483,665 to 1,459,097.
- The main scenario grows Austria by only 2 % to 2050 and shrinks it after, so the effect stays small; the growth
  scenario would give about six times the growth to 2050 (+1.23 million against +0.20 million).

**Land take** (UBA definition, ha a day), campaign without a law:

| Year | main (no path, household size 2.04 in 2050) | pop |
|---|---|---|
| 2024 | 3.5 | 15.1 |
| 2030 | 7.1 | 9.5 |
| 2040 | | 7.2 |
| 2050 | 8.0 | 2.3 |
| after 2051 | 0 | 0 |
| built-up area 2050 (CORINE, km2) | 2,640.9 | 2,638.2 |

The path moves the land take forward (the people grow most in the 2020s and 2030s) and ends it in 2051, when the
households of the Haushaltsprognose 2026 stop growing; the built-up area of 2050 is nearly the same.

**Land-take cap** (level 0.9167, the federal target of 2.5 ha a day):

- At the passive enforcement floor the cap is about 14.8 ha a day, above the land take of every year after 2025: it
  changes no land, only the approval of the camps.
- At full enforcement (`UPSTREAM_RUNS_ENFORCEMENT=1`, compliance about 0.92) the cap is 4.70 ha a day. It binds from 2028
  to 2041 (land take 4.70 against 10.0 in 2028, 9.5 in 2030 and 7.2 in 2040) and keeps 30.6 km2 of CORINE built-up land
  free by 2051 (2,607.6 against 2,638.2 km2). Rural communities lose about 11 points of approval, environmental groups
  gain about 19.

### 5. Assessment

The population path works as intended: the record replays exactly, the totals follow Statistik Austria, and the zoning
laws act after the record. The effects on the scores are small because the main scenario changes Austria's population
by +2 % to 2050 and -1 % to 2080. Open: the map of the settlements holds the towns of 2023; foreign headwaters hold their
people. OeROK terms: resolved 2026-12-21, written consent obtained (CREDITS.md row 51).
