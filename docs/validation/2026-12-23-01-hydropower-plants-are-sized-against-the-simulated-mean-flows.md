# 2026-12-23: Hydropower plants are sized against the simulated mean flows of their units

Question: a played campaign generates too much hydropower. A diagnosis of 2026-12-22 pointed at the mean flows: the game
sized the plants against the observed mean at the outlet of the package scaled by upstream area
(`climatological_outflow`). A storage plant with a volume of full-load hours takes the share `volume / mean` of its
unit's simulated outflow, so where the simulated mean is larger than the area-scaled one, the plant gets more than its
volume. The design flow and head of plants that the sources give neither for follow the same mean.

## Change

The fleet is sized against the mean outflow of every unit in the game's own run over the record: the season normals of
1961-1990, which the flood cache already holds (`Normals::mean_outflow_m3s`). This covers the package's plants, plants
the player builds and their quote; a save keeps the values. Without the record (a resumed save without the cache) the
area-scaled values remain. No package table changed. Other uses of a unit's mean flow (reservoir sizing, ecology,
hazards) are unchanged.

## Measurement

Austria package (own copy), seed 1, no player action, `example hydro_years PACKAGE austria 2000 2023`, years 2005-2023,
against the generation of the Statistik Austria energy balances (`energy_history.csv`):

| | Before | After | Record |
|---|---:|---:|---:|
| Mean generation 2005-2023, TWh/yr | 44.69 | 37.60 | 38.87 |
| Bias | +15.0 % | -3.2 % | |
| RMSE of the years, TWh | 5.96 | 1.70 | |
| Year-to-year correlation r | 0.879 | 0.894 | |
| Mean 2015-2019 (bias) | 44.86 (+15.7 %) | 37.69 (-2.8 %) | 38.78 |

Against `hydropower_national.csv` (the validation run of the country model, not a measurement): +23.0 to +3.5 %.

| Part of the package's plants, TWh/yr | Before | After |
|---|---:|---:|
| Run of river | 24.90 | 23.37 |
| Storage | 8.24 | 5.44 |
| Pumped storage (natural inflow only) | 5.15 | 2.39 |

Against the reported generation of the single plants (`reported_gwh` of the package table; median ratio, mean absolute
log ratio): run of river 43 plants 1.05 / 0.29 to 1.03 / 0.27; storage 17 plants 1.00 / 0.46 to 0.93 / 0.40; pumped
storage 10 plants 0.55 / 1.95 to 0.35 / 1.91. The reported generation of the pumped-storage plants includes the pumped
part, which the fleet does not generate.

Run-of-river plants change too: those without a head or design flow in the sources take both from the mean flow (the
Danube at Jochenstein: 1,009 to 1,517 m3/s; its gauged mean is about 1,400).

**Ybbs at Greimpersdorf**: identical (the package has no plants; the national figure is the national series).

**Campaign score** (Austria, passive, seed 1, to 2100, the same tables): 48.4 to 48.5 points (to 2000 46.7 both, to 2050
48.6 both), safe water 0.955 both, ecology index 0.526 to 0.527, approval 59.5 to 58.6. The score hardly depends on the
change.

## Limits

- The record of 1961-1990 is run with the land and dams of the campaign start; the operating years lie later.
- Storage plants without a head still get one from `design_factor` times the unit's mean flow, so their design flow and
  peaking are not those of the real plants.
- The reference campaigns and scenario targets were not measured again.

Logs: `data/logs/water-tune/` (`h-at-*.csv`, `p-at-*.csv`, `cmp.py`, `kinds.py`, `rep.py`, `mr-*.log`).
