# 2026-11-25: Ecological status of the rivers against the NGP 2021 classification

Roadmap item 17, branch `sim/river-ecology`; model in `docs/modules/ecology.md`. Superseded by the comparison per
water body (entry 2026-11-25-03); `pipeline/barriers_units.py` is replaced by `pipeline/ecology_reaches.py`.

### Setup

- Simulation: the country game package of the 1,216 units (`data/export/austria-1216`, an overlay of the package of the
  foreign-population branch with the hydropower plants resolved by the calibrated validation run and the barrier
  survey), played passively from spring 1950 to the end of 2019 (the monitoring years behind the third river basin
  management plan) with the ecology model on: water use and towns, hydropower (169 plants), no quality chain and no water
  bodies in that package, so the temperature and nutrient elements and the reservoir dams are absent. The status is the
  class of the last four seasons. Test `real_country_ecology_against_the_reported_status` (ignored; about two minutes).
- Reported: the ecological status of the 8,116 river water bodies of the NGP 2021 (status 1 to 5; the potential of
  heavily modified and artificial water bodies, 22 good or better and 33 moderate or worse, counted as good and moderate),
  from the BMLUK water body tables (FG-Zustand.pdf, parsed as text; no licence stated, the Impressum allows reprint except
  for commercial purposes: used offline for this validation only, not shipped) joined to the water body geometry
  (Umweltbundesamt, data.gv.at, CC BY 4.0; all 8,116 join). `pipeline/ecostatus_units.py` puts points every 200 m of every
  water body on the unit labels and takes per unit the length-weighted median class (813 units, 32,097 km).
- Compared: the river length of the player's units in each pair of reported and simulated class.

### Two settings of the continuity element

1. **Barriers from the plants only** (no survey: the weirs of the 169 plants): the floodplain element (good where the
   restorable floodplain is diked) dominates.
2. **Barrier survey** (default): the 71,118 transverse structures of the NGP 2021 (CC BY 4.0) less the natural obstacles,
   33,180 impassable and 31,190 passable, on 32,007 km (`pipeline/barriers_units.py`); classes by the density of
   impassable barriers: good up to 0.3 per km, moderate up to 1, poor up to 3, bad above (estimates set after a first
   comparison: the strict QZV rule, any impassable barrier fails good, left 1.5 % of the length good).

Reported (rows) against simulated (columns), river km, setting 2:

| Reported \ simulated | high | good | moderate | poor | bad |
|---|---|---|---|---|---|
| high | 0 | 1,116 | 995 | 373 | 106 |
| good | 0 | 1,848 | 4,562 | 3,140 | 779 |
| moderate | 0 | 1,553 | 7,073 | 5,600 | 2,058 |
| poor | 0 | 93 | 529 | 229 | 501 |
| bad | 0 | 29 | 85 | 71 | 186 |

Setting 1 (plants only):

| Reported \ simulated | high | good | moderate | poor | bad |
|---|---|---|---|---|---|
| high | 0 | 2,383 | 10 | 0 | 196 |
| good | 4 | 8,617 | 1,156 | 264 | 287 |
| moderate | 17 | 11,973 | 1,803 | 929 | 1,562 |
| poor | 0 | 865 | 74 | 0 | 413 |
| bad | 0 | 194 | 0 | 0 | 177 |

| Measure | Setting 1 | Setting 2 |
|---|---|---|
| Same class (share of the length) | 34.3 % | 30.2 % |
| Within one class | 89.0 % | 75.2 % |
| Good or better: reported / simulated | 41.8 % / 77.8 % | 41.8 % / 15.0 % |
| Objective met or missed in both (good or better against moderate or worse) | 51.6 % | 62.4 % |

Limiting elements (setting 2, km of the length): continuity 27,779 (moderate 13,006, poor 9,008, bad 1,427, good 4,338), flow
regime 2,428 (bad 1,801: small units of the Weinviertel and Waldviertel whose water use takes the rivers dry in the model),
hydropeaking 457, residual flow 90, floodplain 173.

### Reading

The pressure-based estimate does not reproduce the reported classes reach by reach. Without the barrier survey the
model has too few pressures and calls most of the country good; with it, barriers dominate and it calls most of it
moderate or poor. The reported status is assessed on the biology of the water body (fish index, invertebrates, algae) over
the main stem, and the many barriers on small streams count less there. The model has no morphology (bank and bed
works, impoundments), which the NGP names as the main pressure together with barriers, no nutrients or temperature in this
package, and no biology. High status never appears in the simulation: every reach with restorable floodplain is capped at
good, and units of 10 km hold mixed water bodies (the unit takes the length-weighted median).

### Open points

- Morphology and impoundment from the NGP pressure layers (`stau.gpkg`, CC BY 4.0) and the fish region from the typology
  layer instead of the elevation estimate.
- Barriers weighted by their position (main stem against small streams) instead of the density over all streams.
- The country package with the quality chain and the water bodies (temperature, nutrients, dams).
- Comparison at the scale of the water bodies instead of the 10 km units.
