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

The table compares main of 2026-12-29 with and without the form. On the final state (main 3b5cab9f, which holds the fourth round of the irrigation) the Seewinkel is restricted on 62 % in summer and autumn 2022 (that main 59 and 67 %), on 3 % in 2020 (15 %) and on 66 % in 2012 (59 %); the
Marchfeld has a ratio of 2.47 (2.33); the groundwater correlations are 0.79, 0.83 and 0.77 (0.58, 0.68 and 0.62).

**Two failures examined, not repaired** (section 21). The closure of the Seewinkel in 2012 is an error of the model, with and without the form: 3 % of the wells fell below their lowest month of 1970 to 1997, and the summer level of the model is 0.4 m too low. The spread of the Marchfeld is
too small mostly at the wet end (15.0 million m3 in 2010; record down to 9.8).

**Weather after 2023.** The generator was fitted again on the corrected rain (peak memory 9.0 GB). It keeps annual rain, summer rain and wet days within 2 %; its largest one- and three-day rains lie 3 to 7 % above the record (old generator 0 to 3 %), and the years differ too much, as before (1.13 times; 1.15). One seed.

**References**, final state (means of seeds 1 to 3, passive / scripted): Austria 50.2 / 53.4 to 2000, 52.8 / 58.2 to 2050, 51.9 / 59.2 to 2100. Main's references were 48.3 / 51.5, 51.1 / 56.2 and 50.2 / 57.5, measured before its ranges of class C (entries 2026-12-29-06 to -09), which moved them by at most 0.2. Both packages of the Ybbs, played again on the final state, as before.

**Scenarios**, final state. 78 runs: a passive run wins none, the scripted run meets every target with every seed. One target changed: the debt of "Water for the recovery" from 0.32 to 0.25 % of the GDP. It was set when the passive run ended at 0.31 to 0.34 %; now it ends at 0.33 to 0.35 %, close to the old limit, and the scripted run at 0.11 %.

**A fault found on the way.** The avalanche tables of the package (`release_units.csv`, `event_units.csv`) are computed from its rain, and the first package of this branch carried those of the old rain. Played again with the right tables, closures, freight and flood repair of the six campaigns of Austria did not change in any digit printed.

**Steps for main after the merge**, in this order, from the repository root:

1. `cargo build --release -p upstream-cli` (the pipeline calls the program and does not build it).
2. `rm data/processed/austria/irrigation/irrigation-units.csv` (the step keeps an existing file, and it depends on the rain).
3. `mv data/processed/austria/weather data/processed/austria/weather-before-peaks` and put the generator of the branch (`generator.bin`, `fit.json`, digest `b5de25099dd2c2cc`) into a new `weather/`; or run the step `weather` (peak memory 9 GB, 20 minutes on three threads).
4. The rain bundle to `data/raw/ehyd/nlv.zip`, else `homogenise` downloads it (540 MB).
5. `uv run --project pipeline python -I pipeline/build_country.py regions/austria/country.toml --steps homogenise,regionalise,validate,loads,irrigation,supply,display` (the display step writes the avalanche tables, the well limits and, last, the flood record).
6. For `ybbs-opponitz`, `ybbs-greimpersdorf` and `oetztaler-ache-tumpen`: `uv run --project pipeline python -I pipeline/build_region.py regions/austria/catchments/<c>.toml --steps loads,display` (the exporter changed).
7. If the 5 km package is kept: its generator is a link to that of step 3, its change factors were fitted to the old one. `rm data/processed/austria-5km/weather/downscale.csv` and `data/processed/austria-5km/irrigation/irrigation-units.csv`, then `build_country.py regions/austria/country-5km.toml --steps weather,irrigation,display`. Not tried on this branch.
8. `frontend/build.sh`, then `scripts/gate.sh warm`.

**Old saves** go on without height bands on the rain of the new package (`docs/modules/save.md`).
