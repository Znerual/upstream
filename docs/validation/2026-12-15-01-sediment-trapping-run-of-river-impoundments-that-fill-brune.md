# 2026-12-15: Sediment trapping: run-of-river impoundments that fill, Brune on the long-term load, main-channel gradient

Branch `sim/sediment-ecology`. The suspended load of the Steyr was 8.7 times and that of the Drau at Lavamuend 5.7 times
too high. Country runs on the calibrated set with the hourly parameter sets of 2026-12-15 (discharge KGE median 0.619,
1993-2023, the same in both runs), eHYD suspended loads 2008-2023 of 30 gauges, `country run --sediment
--sediment-gauges`; runs in `data/processed/austria/limits/` (`before`, `after`, scans `i*` to `n*`).

### Diagnosis

- **Steyr: channel erosion and a missing reservoir.** 98 % of the simulated load is channel erosion; the hillslopes deliver
  almost nothing. Half of it came from unit 630, whose gradient of 3.7 % was an artefact: the drop between unit outlets
  over the reach length of `units.csv`, which runs from the outlet down to the next one (2.7 km) and not through the unit
  (15.4 km, 0.6 %). The Klaus reservoir (1975, 12.6 million m3) is in that unit and in none of the reservoir tables.
- **Drau: excess from upstream, too little trapping.** Isel, Dellach and Amlach already carry twice the observed load. The
  observed balance (Amlach 654 and Gail 274 kt a year in, Lavamuend 261 out) puts at least 0.67 Mt a year into the
  chain. The model applied Brune's trap efficiency to the mean flow, although the curve describes the load of years and the
  load passes in floods.
- **A defect found on the way.** With the hourly parameter sets a reach can keep 1e-310 m3 of water; the concentration
  overflowed and 180 units, three gauges and the outlet had no load (NaN). Such a reach now counts as dry.

### Changes

1. The channel erosion takes the gradient of the unit's main channel.
2. Reservoirs keep Brune's share of the long-term load: the settling rate follows the outflow weighted by the suspended
   mass, and the residence time the simulated mean storage instead of 0.67 of the capacity.
3. Run-of-river impoundments of the NGP 2021 survey trap by Churchill's index in the volume their deposits have left, and
   pass the load once the pool is full (equilibrium bed). Klaus takes its published volume.
4. Calibration on set A as before (`c_sp` 0.001 to 0.005, channel erodibility 0.03 to 0.25, glacial flour 1200 to 2500 mg/L,
   critical flow ratio 1.7 to 3, bed share 0 to 1; 25 sets): `c_sp` 0.0015, channel 0.15, flour
   2000 mg/L. The former structure at about the new constants reaches 0.40 on A and 0.63 on B, so the gain is not from the
   constants alone.

No factor belongs to a single gauge.

### Result

| Set | Mean abs ln ratio before | after | Median ratio before | after | Within a factor 2 before | after |
|---|---:|---:|---:|---:|---:|---:|
| A (calibration, 15) | 0.405 | 0.377 | 1.10 | 0.99 | 13 | 13 |
| B (validation, 15) | 0.662 | 0.615 | 1.01 | 0.96 | 9 | 9 |
| All (30) | 0.533 | 0.496 | 1.07 | 0.98 | 22 | 22 |

20 of the 30 gauges move closer to the observation. The Traun at Wels gets worse (1.45 to 1.89), as do the Lech (0.35 to
0.30), the Oetztaler Ache (0.81 to 0.67) and the Enns at Jaegerberg (0.68 to 0.61). "Before" is the former model with the
NaN defect repaired.

| HZB | Set | River, gauge | Area km2 | Observed t/km2/yr | Ratio before | Ratio after |
|---|---|---|---:|---:|---:|---:|
| 200147 | A | Ill, Gisingen | 1278 | 231 | 0.61 | 0.72 |
| 200196 | B | Rhein, Lustenau (Höchster Brücke) | 6301 | 343 | 1.28 | 1.23 |
| 200329 | A | Bregenzerach, Kennelbach | 824 | 434 | 0.69 | 0.77 |
| 201087 | B | Lech, Lechaschau | 1012 | 418 | 0.35 | 0.30 |
| 201350 | A | Rofenache, Vent (oberh. Niedertalbach) | 98 | 3058 | 0.96 | 0.85 |
| 201434 | B | Ötztaler Ache, Tumpen | 786 | 1042 | 0.81 | 0.67 |
| 201525 | A | Inn, Innsbruck (oberh. Sill) | 5772 | 342 | 1.10 | 1.01 |
| 201780 | B | Ziller, Hart im Zillertal | 1095 | 255 | 1.58 | 1.54 |
| 201814 | A | Inn, Rattenberg | 8509 | 341 | 1.05 | 0.99 |
| 201863 | B | Brixentaler Ache, Bruckhäusl | 322 | 511 | 0.42 | 0.39 |
| 202382 | A | Großache, Kössen-Hütte | 701 | 362 | 0.31 | 0.36 |
| 203323 | B | Salzach, Golling | 3556 | 192 | 1.39 | 1.36 |
| 205757 | A | Enns, Jägerberg | 4998 | 66 | 0.68 | 0.61 |
| 205914 | B | Steyr, Pergern | 898 | 25 | 8.69 | 6.17 |
| 205922 | A | Enns, Steyr (Ortskai) | 5919 | 61 | 1.28 | 1.06 |
| 206201 | B | Inn, Schärding (Schreibpegel) | 25520 | 182 | 1.01 | 0.96 |
| 206391 | A | Traun, Wels-Lichtenegg | 3387 | 30 | 1.45 | 1.89 |
| 206847 | B | Salzach, Ach | 6690 | 232 | 0.70 | 0.68 |
| 207480 | A | Donau, Hainburg Straßenbrücke | 104178 | 48 | 1.85 | 1.67 |
| 210740 | B | Enns, Trautenfels | 1517 | 96 | 0.31 | 0.38 |
| 211086 | A | Mur, Gestüthof | 1700 | 34 | 1.69 | 1.67 |
| 211490 | B | Mur, Mureck (Schreibpegel) | 9770 | 35 | 1.22 | 1.17 |
| 212167 | A | Isel, Lienz | 1199 | 361 | 1.98 | 1.89 |
| 212787 | B | Gail, Federaun | 1305 | 210 | 0.80 | 0.90 |
| 213090 | A | Lavant, Krottendorf | 954 | 51 | 1.10 | 0.97 |
| 213173 | B | Drau, Lavamünd Ort | 11043 | 24 | 5.74 | 3.57 |
| 213215 | A | Drau, Amlach | 4785 | 137 | 2.37 | 2.26 |
| 213660 | B | Drau, Dellach | 2195 | 237 | 2.12 | 2.02 |
| 230102 | A | Inn, Oberaudorf | 9712 | 352 | 0.94 | 0.87 |
| 231092 | B | Drau, Lienz-Falkensteinsteg | 668 | 272 | 0.86 | 0.76 |

The Steyr and Lavamuend stay outside the factor 2.

### Reservoir filling against surveys

Lakes and reservoirs keep 3.17 Mt a year (2.34 before), the impoundments 1.01 Mt. Surveyed filling of storage reservoirs:
Habersack 1996 (IAHS Publ. 236, 565-573, table 1, after Arbeitsausschuss Wasserkraftnutzung im Gebirge 1991).

| Reservoir | Surveyed, 1000 m3 a year | Simulated 2008-2023 | Ratio |
|---|---:|---:|---:|
| Schlegeis | 14.4 | 49.0 | 3.4 |
| Gepatsch | 20.0 | 35.0 | 1.8 |
| Mooserboden | 8.7 | 6.3 | 0.72 |
| Durlassboden | 54.0 | 19.2 | 0.36 |
| Tauernmoos | 30.8 | 7.7 | 0.25 |

The geometric mean of the ratios is 0.83. The surveys cover other decades and the transfers from neighbouring catchments;
the model sees the natural catchment. The four large reservoirs of the middle Drau in the table (Feistritz, Ferlach,
Annabruecke, Edling) keep 1.28 Mt a year, about twice the observed balance, as their inflow is twice too high. The lower
Inn reservoirs (Ering-Frauenstein: 2.7 million m3 a year after commissioning, 0.25 after a decade, in equilibrium after about 20
years; Schmalfuss, TU Muenchen) cannot be compared: their pools are wider than the hydraulic geometry gives, and the run starts
decades after they filled.

### Not adopted

- Vegetation coefficients of the bank shear stress (SWAT 2009, Table 7:2-1) by the land cover of the channel cells: set A 0.66
  to 1.07. They lower the rivers that are already too low as much as the Steyr.
- No channel erosion on the impounded share of the main channel: set A 0.44 and 0.42 against 0.41 and 0.39 at the same
  constants; the tributaries in the unit erode on.
- Ageing of the pools from the commissioning years to the start of the run: no change at any gauge (largest 0.06); one of 297
  pools was full at the end.
- Drawdown flushing (bed share 0.5 and 1): set A 0.378 and 0.383 against 0.377, set B 0.624 and 0.648 against 0.615.
