# 2026-11-25: Soil erosion and suspended sediment

Branch `sim/erosion-sediment`, roadmap item 16 (`docs/modules/sediment.md`). Three checks: the erosivity of the forcing
against the national erosivity, the soil loss per land-cover group against the national RUSLE assessment of farmland,
and the suspended loads of the country model against the 34 eHYD stations with daily suspended loads
(Schwebstoff-Tagesfracht). Runs in `data/processed/austria/sediment/`: factors `units-50/` (`upstream-cli sediment
prepare` on the 200 m country grid with WorldCover 2021 and SoilGrids 2.0), lakes and reservoirs `waterbodies/` (288
water bodies of HydroLAKES, GDW and GLOBathy snapped to the 1,216 units; `upstream-cli country run` places them by
year since this branch), observations `obs/` (eHYD files converted by `ehyd_series.py`, positions on the grid), the
calibration scan in `scan/` and the adopted set in `scan/final` and `scan/final-low`.

### 1. Erosivity

`upstream-cli sediment erosivity --forcing units-50/forcing --units units-50 --years 1995-2015 --owner AUT`: with the
Richardson scales of the US stations (0.41 / 0.18, b = 1.81) the unit rain of the 789 Austrian units gives a mean
annual R of 2704 and a May-October mean of 2436 MJ mm ha-1 h-1, against 1085 from 15-minute data at 159 Austrian
stations in 1995-2015 (Mitrovits et al. 2019, EGU2019-13410). Both scales are multiplied by 0.445 (0.182 / 0.080). With
the snow cover of the model the national annual mean in 2008-2023 is 1102 MJ mm ha-1 h-1; the Ybbs above Opponitz
(northern Limestone Alps) gets 1642. Swiss stations average 1330 (Meusburger et al. 2012, HESS 16, 167-177).

### 2. Soil loss per land-cover group

Austrian units, 2008-2023, adopted parameters (`scan/final` all units, `scan/final-low` units below 1000 m mean
elevation, where the farmland of the national figures lies):

| Group | Area below 1000 m (kha) | Soil loss below 1000 m (t/ha/yr) | All Austrian units (t/ha/yr) | Reference |
|---|---:|---:|---:|---|
| Cropland | 1206 | 4.1 | 4.8 | 5.8 on cropland (Schmaltz et al. 2020, EGU2020-21695, RUSLE at 10 m, 2016 and 2018) |
| Grassland | 986 | 1.15 | 3.7 | 1.1 on agricultural grassland (same); C calibrated to it |
| Forest | 2433 | 0.32 | 0.60 | |
| Bare and sparse | 7 | 44 | 64 | scree and rock in the Alps; C = 0.1 estimate |
| All land | | | 3.5 | 7.19 for Austria in the European assessment (Panagos et al. 2015 via JRC EUR 30090, secondary) |

Cropland is 30 % below the national figure with the published EU arable C (0.233) and EPIC K from SoilGrids (land mean
K 0.0147, lower than the nomograph values of European maps).

### 3. Suspended loads at the eHYD stations

Country model (1,216 units, the hydrology of `country run` as in round 3, with lakes and reservoirs placed by year),
sediment layer attached after the spin-up of 1950, compared on the days with observations from 2008 to 2023. Placed on
unit outlets within 30 % of the published area: 30 of 34 stations (Innsbruck-Reichenau
(Sill), Landeck-Bruggen (Sanna), Kapfenberg (Mürz), Leibnitz (Sulm) not placed). Observed and simulated mean annual
loads per km2 of the gauge's (unit's) area; "daily log r" is the correlation of the logarithms of the daily loads.

Calibration scan (median ratio simulated/observed, quartiles, stations within a factor 2):

| Set | c_sp | Channel erodibility (at 1 %) | Glacier flour (mg/L) | Water bodies | Median | Quartiles | Within x2 |
|---|---:|---:|---:|---|---:|---|---:|
| SWAT defaults, hillslopes only | 0.0001 | 0 | 0 | no | 0.15 | 0.09 / 0.39 | 4 |
| more capacity, glacier flour | 0.001 | 0 | 3000 | no | 0.35 | 0.25 / 0.47 | 6 |
| channel erosion by gradient | 0.001 | 0.003 (every day) | 3000 | no | 1.21 | 0.38 / 2.06 | 13 |
| with lakes and reservoirs | 0.001 | 0.003 (every day) | 3000 | yes | 0.92 | 0.34 / 1.87 | 13 |
| excess shear above twice the mean flow | 0.002 | 0.01 | 4000 | yes | 0.63 | 0.24 / 1.22 | 13 |
| (adopted) | 0.002 | 0.02 | 4000 | yes | 1.05 | 0.32 / 1.36 | 11 |
| | 0.002 | 0.03 | 4000 | yes | 1.17 | 0.41 / 1.95 | 13 |
| | 0.002 | 0.1 | 4000 | yes | 2.11 | 0.60 / 5.92 | 10 |

The scan used all 30 stations (no independent split): the adopted set is a calibration, and the spread and the daily
correlation are the check. The channel erosion acting every day gave turbid base flow (median 142 mg/L at Opponitz);
with the excess shear above the critical flow the median at Opponitz is 0.4 mg/L, the 90th percentile 145 mg/L and the
99th 1315 mg/L.

Adopted set:

| HZB | River, gauge | Area km2 | Observed t/km2/yr | Simulated t/km2/yr | Ratio | Daily log r |
|---|---|---:|---:|---:|---:|---:|
| 200147 | Ill, Gisingen | 1278 | 231 | 161 | 0.68 | 0.58 |
| 200196 | Rhein, Lustenau (Höchster Brücke) | 6301 | 343 | 53 | 0.15 | 0.64 |
| 200329 | Bregenzerach, Kennelbach | 824 | 434 | 133 | 0.31 | 0.36 |
| 201087 | Lech, Lechaschau | 1012 | 418 | 440 | 1.05 | 0.43 |
| 201350 | Rofenache, Vent (oberh. Niedertalbach) | 98 | 3058 | 2080 | 0.53 | 0.37 |
| 201434 | Ötztaler Ache, Tumpen | 786 | 1042 | 196 | 0.21 | 0.84 |
| 201525 | Inn, Innsbruck (oberh. Sill) | 5772 | 342 | 88 | 0.26 | 0.82 |
| 201780 | Ziller, Hart im Zillertal | 1095 | 255 | 122 | 0.49 | 0.59 |
| 201814 | Inn, Rattenberg | 8509 | 341 | 109 | 0.33 | 0.85 |
| 201863 | Brixentaler Ache, Bruckhäusl | 322 | 511 | 137 | 0.25 | 0.49 |
| 202382 | Großache, Kössen-Hütte | 701 | 362 | 136 | 0.36 | 0.43 |
| 203323 | Salzach, Golling | 3556 | 192 | 183 | 1.00 | 0.73 |
| 205757 | Enns, Jägerberg | 4998 | 66 | 198 | 2.92 | 0.63 |
| 205914 | Steyr, Pergern | 898 | 25 | 226 | 9.10 | 0.41 |
| 205922 | Enns, Steyr (Ortskai) | 5919 | 61 | 209 | 3.39 | 0.62 |
| 206201 | Inn, Schärding (Schreibpegel) | 25520 | 182 | 63 | 0.35 | 0.82 |
| 206391 | Traun, Wels-Lichtenegg | 3387 | 30 | 36 | 1.29 | 0.63 |
| 206847 | Salzach, Ach | 6690 | 232 | 71 | 0.30 | 0.67 |
| 207480 | Donau, Hainburg Straßenbrücke | 104178 | 48 | 51 | 1.05 | 0.81 |
| 210740 | Enns, Trautenfels | 1517 | 96 | 131 | 1.22 | 0.51 |
| 211086 | Mur, Gestüthof | 1700 | 34 | 75 | 2.29 | 0.54 |
| 211490 | Mur, Mureck (Schreibpegel) | 9770 | 35 | 173 | 4.89 | 0.60 |
| 212167 | Isel, Lienz | 1199 | 361 | 410 | 1.09 | 0.83 |
| 212787 | Gail, Federaun | 1305 | 210 | 298 | 1.36 | 0.64 |
| 213090 | Lavant, Krottendorf | 954 | 51 | 245 | 4.77 | 0.49 |
| 213173 | Drau, Lavamünd Ort | 11043 | 24 | 88 | 3.72 | 0.73 |
| 213215 | Drau, Amlach | 4785 | 137 | 180 | 1.33 | 0.83 |
| 213660 | Drau, Dellach | 2195 | 237 | 261 | 1.10 | 0.82 |
| 230102 | Inn, Oberaudorf | 9712 | 352 | 112 | 0.32 | 0.83 |
| 231092 | Drau, Lienz-Falkensteinsteg | 668 | 272 | 73 | 0.25 | 0.47 |

Median daily log correlation 0.63. Patterns:

- **Good** (ratio 0.7 to 1.4): Danube at Hainburg (1.05; observed 4.96 Mt/yr, 4.87 Mt/yr for 2008-2017 in the
  literature, secondary), Salzach at Golling, Lech, Isel, upper Drau, Traun (lakes), Gail.
- **Low**: rivers below a boundary inflow without sediment (Inn below the Engadin cut 0.26 to 0.35, Rhine at Lustenau
  below the Swiss cut 0.15), the glacial Ötztaler Ache (0.21) and Rofenache (0.53, capacity-limited), the flysch and
  greywacke catchments (Bregenzerach 0.31, Brixentaler Ache 0.25, Großache 0.36).
- **High**: crystalline, karst and forest catchments with reservoir chains (Steyr 9.1, Mur at Mureck 4.9, Lavant 4.8,
  Drau at Lavamünd 3.7, Enns 2.9 to 3.4): the channel supply does not depend on the rock yet.
- The specific yields of the 20 Alpine stations of the table (without the Danube, Traun, Mur, Lavant, Steyr and the
  Enns and the Drau below their reservoir chains) have a simulated median of 136 t/km2/yr against 342 observed; van
  Hamel et al. (2025, HESS 29, 2975-2995, table 2) give a median of 227 t/km2/yr for 38 Swiss and Austrian Alpine
  catchments.

### 4. Reservoirs

The 69 reservoirs of the country table (2455 Mm3) fill with 1.7 Mm3 a year in 2008-2023 (0.07 % of capacity a year),
below the 0.5 to 1 % of most reservoirs worldwide (Wisser et al. 2013): the large Austrian storage reservoirs have small
high catchments, and the flushing of run-of-river impoundments is not modelled.

### 5. Hydrology of the runs

The country run reproduces the discharge less well than the round-3 validation (KGE median 0.37 in 1993-2023 with the
inputs linked into this worktree, against 0.61 in round 3); the sediment comparison inherits that error. The daily
correlation of the loads (0.63) shows that the timing of the events is right.
