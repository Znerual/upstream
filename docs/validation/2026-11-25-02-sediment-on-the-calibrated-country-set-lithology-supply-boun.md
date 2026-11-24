# 2026-11-25: Sediment on the calibrated country set: lithology supply, boundary sediment, split-sample calibration

Branch `sim/erosion-sediment` after merging main (calibration rounds 4 and 5, Muskingum-Cunge routing, the water bodies
of the country runs placed before the spin-up, hydropower). Follow-up of the entry "Soil erosion and suspended sediment"
(2026-11-25-01), which ran on the older four-donor country data (discharge KGE median 0.37). Changes
(`docs/modules/sediment.md`): the channel supply scales with the BQART lithology factor of the unit's rocks
(`regions/austria/lithology_sediment.csv`), the boundary inflows carry sediment by ratings
(`regions/austria/sediment_boundaries.csv`), glacial flour on the glacier runoff of the glacier units, event turbidity of
karst springs, the transport capacity from the hydraulic-geometry velocity (Moody and Troutman 2002) instead of the
donors' routing velocity, and water bodies that take only their catchment's share let the rest of the sediment bypass.

**Data.** `data/processed/austria` of this worktree links read-only to the calibrated set of
`upstream-calib` (twelve donors, the zones, 189 lakes and reservoirs placed as in the game). Discharge of the runs:
KGE median 0.664 (1963-1992) and 0.609 (1993-2023), 71 % of the gauges above 0.5 (the round-5 figures). Sediment factors
`data/processed/austria/sediment/units-50/` (with lithology factors and `boundaries.csv`), runs in
`data/processed/austria/sediment/scan/` (`c0`: earlier constants on the new data; `x_*`: scan with the routing
velocity; `y_*`: scan with the hydraulic-geometry velocity; `final3`, `final3-low`: adopted).

### 1. Boundary-inflow ratings

`upstream-cli sediment rating`, 2008-2023, least squares of ln C on ln(Q / Q_mean) with Duan's smearing:

| Cut | Rating from | a (mg/L at Q_mean) | b | Days | Rating load against observed |
|---|---|---:|---:|---:|---|
| Rhine at Bangs | Lustenau (200196) minus Gisingen (Ill, 200147) loads against the cut discharge | 166.8 | 1.82 | 5013 | 28.3 against 27.2 Mt |
| Inn at Martina | Inn at Innsbruck (201525) and its discharge, at the cut's mean flow (59.0 m3/s) | 110.3 | 2.19 | 5844 | 34.7 against 31.6 Mt |
| German and Czech cuts (14) | Danube at Hainburg (207480) with the discharge of Wildungsmauer (207373), at each cut's mean flow | 39.5 | 2.22 | 5843 | 72.8 against 79.4 Mt |

The Bavarian GKD publishes suspended-sediment stations (daily values, CC BY 4.0, gkd.bayern.de); the German cuts should
take their own ratings once these are read (the site rejects scripted downloads).

### 2. Split-sample calibration

The 30 placed gauges sorted by HZB number and split alternately into set A (200147, 200329, 201350, 201525, 201814,
202382, 205757, 205922, 206391, 207480, 211086, 212167, 213090, 213215, 230102) and set B (200196, 201087, 201434,
201780, 201863, 203323, 205914, 206201, 206847, 210740, 211490, 212787, 213173, 213660, 231092). Objective: the mean
absolute logarithm of the ratio simulated/observed of the mean annual loads. Calibrated on A: `c_sp`, the channel
erodibility (at 1 % gradient) and the glacial flour concentration, over `c_sp` 0.002 to 0.016, channel erodibility 0.02
to 0.08 and glacial flour 1000 to 5000 mg/L (24 sets). The fourth constant, the grassland C (0.008), is calibrated on the
national grassland soil loss (section 4), not on the gauges, and unchanged.

| Calibrated on | Adopted set | Calibration set: mean abs ln ratio, median ratio (quartiles), within x2 | Validation set: the same |
|---|---|---|---|
| A | c_sp 0.004, channel 0.04, flour 1500 mg/L (1000 equal on A) | 0.39, 1.12 (0.92 / 1.35), 13 of 15 | B: 0.71, 1.05 (0.66 / 1.25), 9 of 15 |
| B (check) | c_sp 0.004, channel 0.04, flour 1000 mg/L | 0.70, 1.01 (0.66 / 1.25), 10 of 15 | A: 0.39, 1.07 (0.82 / 1.35), 13 of 15 |

Both halves pick the same transport constants; the validation half is about twice as far off as the calibration half
on set B because B holds most of the outliers (Steyr, Lavamünd, Brixentaler Ache, Enns at Trautenfels). With the routing
velocity of the donors (scan `x_*`) the best set on A reached 0.88 and on B 1.12: the donors' effective velocities
differ by a factor of three between neighbouring catchments, which the capacity (v^1.5) amplified.

### 3. Adopted set on all gauges

Median ratio 1.07, quartiles 0.66 / 1.55, 22 of 30 within a factor 2 (before the follow-ups, on the same data: 0.30,
0.19 / 0.76, 8 of 30); median daily log correlation 0.64.

| HZB | Set | River, gauge | Area km2 | Observed t/km2/yr | Simulated t/km2/yr | Ratio | Daily log r |
|---|---|---|---:|---:|---:|---:|---:|
| 200147 | A | Ill, Gisingen | 1278 | 231 | 159 | 0.67 | 0.61 |
| 200196 | B | Rhein, Lustenau (Höchster Brücke) | 6301 | 343 | 447 | 1.25 | 0.84 |
| 200329 | A | Bregenzerach, Kennelbach | 824 | 434 | 269 | 0.62 | 0.49 |
| 201087 | B | Lech, Lechaschau | 1012 | 418 | 192 | 0.46 | 0.45 |
| 201350 | A | Rofenache, Vent (oberh. Niedertalbach) | 98 | 3058 | 3969 | 1.00 | 0.49 |
| 201434 | B | Ötztaler Ache, Tumpen | 786 | 1042 | 794 | 0.85 | 0.84 |
| 201525 | A | Inn, Innsbruck (oberh. Sill) | 5772 | 342 | 404 | 1.18 | 0.89 |
| 201780 | B | Ziller, Hart im Zillertal | 1095 | 255 | 397 | 1.61 | 0.56 |
| 201814 | A | Inn, Rattenberg | 8509 | 341 | 371 | 1.12 | 0.89 |
| 201863 | B | Brixentaler Ache, Bruckhäusl | 322 | 511 | 144 | 0.26 | 0.46 |
| 202382 | A | Großache, Kössen-Hütte | 701 | 362 | 108 | 0.29 | 0.42 |
| 203323 | B | Salzach, Golling | 3556 | 192 | 220 | 1.21 | 0.71 |
| 205757 | A | Enns, Jägerberg | 4998 | 66 | 48 | 0.71 | 0.66 |
| 205914 | B | Steyr, Pergern | 898 | 25 | 229 | 9.24 | 0.44 |
| 205922 | A | Enns, Steyr (Ortskai) | 5919 | 61 | 83 | 1.35 | 0.64 |
| 206201 | B | Inn, Schärding (Schreibpegel) | 25520 | 182 | 188 | 1.05 | 0.87 |
| 206391 | A | Traun, Wels-Lichtenegg | 3387 | 30 | 44 | 1.55 | 0.63 |
| 206847 | B | Salzach, Ach | 6690 | 232 | 150 | 0.64 | 0.73 |
| 207480 | A | Donau, Hainburg Straßenbrücke | 104178 | 48 | 92 | 1.91 | 0.83 |
| 210740 | B | Enns, Trautenfels | 1517 | 96 | 27 | 0.26 | 0.38 |
| 211086 | A | Mur, Gestüthof | 1700 | 34 | 37 | 1.12 | 0.48 |
| 211490 | B | Mur, Mureck (Schreibpegel) | 9770 | 35 | 38 | 1.07 | 0.64 |
| 212167 | A | Isel, Lienz | 1199 | 361 | 754 | 2.00 | 0.71 |
| 212787 | B | Gail, Federaun | 1305 | 210 | 144 | 0.66 | 0.60 |
| 213090 | A | Lavant, Krottendorf | 954 | 51 | 47 | 0.92 | 0.52 |
| 213173 | B | Drau, Lavamünd Ort | 11043 | 24 | 142 | 5.98 | 0.69 |
| 213215 | A | Drau, Amlach | 4785 | 137 | 320 | 2.36 | 0.80 |
| 213660 | B | Drau, Dellach | 2195 | 237 | 487 | 2.06 | 0.67 |
| 230102 | A | Inn, Oberaudorf | 9712 | 352 | 351 | 1.00 | 0.88 |
| 231092 | B | Drau, Lienz-Falkensteinsteg | 668 | 272 | 195 | 0.66 | 0.44 |

- **Good now**: the Inn below the Engadin cut (0.86 to 1.18) and the Rhine at Lustenau (1.25) with the boundary sediment;
  the glacial Rofenache (1.00) and Ötztaler Ache (0.85); the crystalline Mur (1.07 to 1.12) and Lavant (0.92) with the
  low lithology factor.
- **Still low**: flysch and greywacke catchments Brixentaler Ache (0.26) and Großache (0.29), the Enns at Trautenfels
  (0.26), Lech (0.46).
- **Still high**: the Steyr (9.2: karst limestone, the BQART class 1 of carbonate does not separate the low supply of
  karst from the high supply of dolomite screes of the Lech) and the Drau at Lavamünd (6.0) and Amlach (2.4) below
  reservoir chains whose run-of-river impoundments trap more than the Brune curve gives for their residence time; the
  Danube at Hainburg 1.9.
- Specific yields of the 20 Alpine stations (without the Danube, Traun, Mur, Lavant, Steyr and the Enns and Drau below
  their chains): simulated median 295 t/km2/yr, observed 342; van Hamel et al. (2025) give 227 for 38 Alpine catchments.

### 4. Soil loss and reservoirs

Unchanged by the transport constants: the Austrian units below 1000 m lose 4.15 t/ha/yr on cropland (5.8 in the national
assessment) and 1.15 on grassland (1.1, calibrated), 0.32 in forest; national mean erosivity 1105 MJ mm ha-1 h-1 a year
(2008-2023). Budget of 2008-2023: 34.8 Mt eroded a year on the land of the domain, 1.4 Mt delivered to the reaches
(0.5 Mt kept in karst), 15.6 Mt leaving the domain (10.4 Mt down the Danube at the exit, 2.8 Mt into Lake Constance, 1.6
Mt down the Drau), 2.4 Mt settled in lakes and reservoirs. The 69 reservoirs (2534 Mm3) fill with 1.33 Mm3 a year
(0.05 % of their capacity a year).
