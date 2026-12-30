# 2026-12-30: Flood peaks, third round: number 94 passes all fourteen criteria and is on; the restrictions in the Seewinkel get worse

Branch `game/flood-peaks-3`. Protocol, diagnosis, all forms and effects: `docs/research/flood-peaks.md`, sections 15 to 21. Protocol commit fa9871db, freeze 1bc92822, then one test. **All fourteen criteria hold; the form is on by default on the 10 km map of Austria** (`[peaks]` in `regions/austria/country.toml`). The 5 km map and the packages of the Ybbs keep their form.

### Form (number 94)

Rain corrected by the eHYD rain gauges; local stores that run faster with more water; five height bands for snow and rain in every unit; every calibrated parameter set in two faster versions, chosen by unit with a score that weighs floods and low flow. The low flow of the lowland, lost in round 2, came from a choice without a term for low flow.

### Test

| Part | Gauges | Result | Limit |
|---|---|---|---|
| B, blind: hit rate at HQ10 | 79 never used, 327 floods | 0.367 to 0.502 | gain of 0.05 |
| B: false alarm ratio | the same | 0.635 to 0.520 | fall of 0.04 |
| B: change of the KGE | 109 never used | +0.033 | >= -0.022 |
| B: change of the low flow error; below 600 m | 109; 47 | -0.013; +0.039 | <= +0.030; +0.047 |
| A, not blind: hit rate, false alarm ratio | 273 known, left out by river system | 0.532, 0.450 | >= 0.530, <= 0.475 |
| G, not blind: Q95 error at water works and irrigation; below 600 m | 195; 91 known, left out | -0.010; +0.033 | <= +0.023; +0.035 |

Four criteria hold by little (A1, the lower quartile of A3, G4, B6). The low flow of the lowland is probably a little worse than before. Against the absolute limits of rounds 1 and 2 the unseen gauges, most of them smaller than a unit, miss three: false alarm ratio 0.520 (0.50), mean annual maximum 0.84 (0.90) and the return period of 2005, 3.5 times (3).

### What else moved

| | Main | Now |
|---|---|---|
| Groundwater level 2003 to 2019, correlation with the wells: Marchfeld, Seewinkel, Weinviertel | 0.60, 0.68, 0.62 | 0.80, 0.83, 0.77 |
| its error, m | 0.246, 0.210, 0.336 | 0.191, 0.157, 0.317 |
| **Seewinkel restricted, summer and autumn 2022** (record 11 to 44 %, 15 to 58 %) | 76 %, 82 %, fails | **85 %, 85 %, fails by more** |
| Seewinkel restricted, summer 2012 (no statement of the authority; 3 % of the wells below their lowest month of 1970 to 1997) | 18 % | **73 %, against the wells** |
| Marchfeld irrigation, largest over smallest year (record 3.1 to 6.9) | 1.89, fails | 1.91, fails |
| Irrigation, mean 2002 to 2023, million m3 | 56.0 | 57.7 |
| Hydropower 2005 to 2022, TWh a year | 37.46 | 37.77 |

**Two failures examined, not repaired** (section 21). The closure of the Seewinkel in 2012 is an error of the model: the summer level is 0.4 m too low in both forms, and sub-regions near their limit turn 0.05 m more into 55 points of area. The spread of the Marchfeld is
capped from above by the permit volume of the Seewinkel (133 mm, 29.8 million m3; record up to 44.9) and from below by crops that irrigate in every year (15.6; record down to 9.8).

**Weather after 2023.** The generator was fitted again on the corrected rain (peak memory 9.0 GB). It keeps annual rain, summer rain and wet days within 2 %; its largest one- and three-day rains lie 3 to 7 % above the record (old generator 0 to 3 %), and the years differ too much, as before (1.13 times; 1.15). One seed.

**References** (means of seeds 1 to 3, passive / scripted): Austria 51.1 / 54.2 to 2000, 53.2 / 58.4 to 2050, 52.1 / 59.5 to 2100 (before 48.9 / 52.1, 51.3 / 56.5, 50.3 / 57.8). Both packages of the Ybbs as before.

The references were played before main 8cb698ff (cooling water, response to heat) was merged. Seed 1 of Austria on the merged state: passive 51.1, 53.2 and 52.1 as before; scripted 54.0, 58.1 and 59.7 (before 54.0, 58.0, 59.4). The references stay; the scenarios were not played again.
The country run with a program built after the merge gives the flows of the frozen form at all gauges, byte for byte.

**Scenarios.** 78 runs: a passive run wins none, the scripted run meets every target with every seed. One target changed: the debt of "Water for the recovery" from 0.32 to 0.25 % of the GDP, because the passive run now ends at 0.31 to 0.34 % and the old limit no longer separated the runs (scripted 0.18 to 0.19 %).

**Old saves** go on without height bands on the rain of the new package (`docs/modules/save.md`).
