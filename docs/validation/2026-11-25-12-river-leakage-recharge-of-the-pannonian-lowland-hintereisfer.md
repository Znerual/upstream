# 2026-11-25: River leakage, recharge of the Pannonian lowland, Hintereisferner start surface and sediment trapping in run-of-river chains


Branch `sim/accuracy-water`. Three accuracy gaps of round 8: groundwater nitrate of the dry east (Seewinkel,
Weinviertel at the Danube, Tullnerfeld 1.6 to 2.4 times the GZUEV means, Leibnitzer Feld 0.27), the Hintereisferner
(HEF) balance of the calibration period (-596 against -380 mm w.e.), and the suspended sediment of the Steyr (9 times)
and the Drau at Lavamuend (6 times). Every decision was taken on one half of the bodies or gauges and is reported on the
other. Data: the country package of main (`data/export/austria-main`, round 8), the calibrated country set and the
Oetztal catchment data of main; new raw data in `data/raw/geosphere-inspire-200k/` and
`data/raw/pangaea-rofental-totalizers/` (`pipeline/raw_sources.toml`).

## 1. Why the recharge of the Pannonian lowland is low

Diagnostic `real_unit_water_balance` (ignored test, `sim/upstream-godot/src/actions/tests.rs`): a copy of the spun-up
country basin of the package, stepped with the package forcing; means per unit in mm/yr.

| Unit (body) | Period | P | PET | ET | Land runoff | Recharge | Drain | Published recharge |
|---|---|---:|---:|---:|---:|---:|---:|---|
| 390 (Marchfeld) | 1950 | 441 | 929 | 423 | 34 | 31 | 0 | |
| | 1993-2019 | 575 | 891 | 531 | 38 | 33 | 0 | 48 (100 with the Danube) |
| 649 (Seewinkel) | 1950 | 516 | 954 | 459 | 65 | 35 | 15 | |
| | 1993-2019 | 639 | 870 | 559 | 65 | 41 | 21 | 52 to 75 |
| 561 (Parndorfer Platte) | 1993-2019 | 564 | 906 | 511 | 23 | 32 | 31 | 55 |
| 260 (Weinviertel, March) | 1993-2019 | 542 | 809 | 512 | 27 | 33 | 40 | about 30 |
| 300 (Weinviertel, Danube) | 1993-2019 | 582 | 841 | 545 | 29 | 33 | 35 | about 30 |
| 386 (Tullnerfeld) | 1993-2019 | 638 | 835 | 578 | 47 | 39 | 0 | |
| 478 (Suedliches Wiener Becken) | 1993-2019 | 652 | 854 | 577 | 58 | 38 | 119 | 92 |
| 1133 (Leibnitzer Feld) | 1950 | 770 | 774 | 545 | 79 | 183 | 236 | |
| | 1993-2019 | 930 | 735 | 583 | 154 | 232 | 284 | 318 to 381 |

Findings:

1. **The round-8 comparison used the spin-up year.** The recharge of round 8 was the mean of the spin-up cycle, which
   is the first package year, 1950: 15 to 30 % drier than 1993-2019 in the east (P 413 to 523 against 540 to 650 mm).
   Over 1993-2019 the Leibnitzer Feld recharges 232 mm (0.7 of the published 318 to 381, not 0.6); the Pannonian units
   change little (31 to 41 mm). The leaching rule of round 8 takes its precipitation surplus from the same year (open
   point: a longer mean would change the factor of four of the fifteen bodies, two for the better, two for the worse).
2. **The donor of the gravel plains is a loess-hill catchment.** Marchfeld, Seewinkel, Parndorfer Platte and the
   Weinviertel carry the parameters of the Goellersbach at Obermallebarn (Weinviertel loess hills): percolation at most
   0.17 mm/day (62 mm/yr), so the water that leaves the soil goes 40 to 60 % to interflow and fast runoff (land runoff
   23 to 65 mm). On the flat gravel plains there is almost no surface runoff; their recharge in the published balances
   is the whole surplus. Recharge plus land runoff is 71 (Marchfeld, published 48 to 100), 106 (Seewinkel, 52 to 75),
   55 (Parndorf, 55), 96 (Suedliches Wiener Becken, 92) and 386 mm (Leibnitzer Feld, 318 to 381): the water is about
   right, its split is not. A fix needs percolation regionalised by the vadose-zone material, not done here (it changes
   the discharge the donors were fitted to).
3. **Evapotranspiration** of the land-cover tiles is 0.88 to 0.93 of the precipitation in the east, within the range of
   the published balances; not a cause.
4. **No river leakage.** The cells of the Danube near Vienna lie 2 to 23 m below their drain levels (units 338, 341,
   389, 432; mean 2010-2019), the Marchfeld cell 6 m, the Tullnerfeld cell 0.5 m: the model drains them laterally, while
   the real gravel aquifers take Danube water through the banks.
5. **Cell size.** The Leibnitzer Feld body is the gravel floor of a 517 km2 unit whose hills (forest 42 %, grassland
   30 %, cropland 24 %) recharge with less nitrate than the maize fields of the valley; the model's 2.0 mg/L is the mean of
   the unit, not of the floor. Not changed.

## 2. River leakage, chosen on half of the GZUEV bodies

Implemented: the losing side of the MODFLOW river package (`docs/modules/groundwater.md`, section 5). Passive campaign to
2019 on the package as in round 8 (`UPSTREAM_DEV_KEEP_OFFICE=1`, model = mean nitrate-N of the unit's aquifer cell
2015-2019), the same split and score (mean absolute log ratio, model floored at 0.1 mg/L). Variants: riverbed
conductivity `K_b` (bed 1 m) and the smallest leaking river (mean flow); the first two columns without the cap of the
request at half the reach flow.

| Body (unit) | Half | Observed | Off | 1e-6, all | 1e-5, all | 1e-5, all, capped | 1e-5, from 50 m3/s | 1e-6, from 50 m3/s |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Marchfeld (390) | decide | 11.0 | 15.6 | 12.9 | 9.9 | 11.9 | 15.1 | 15.1 |
| Weinviertel March (260) | decide | 11.3 | 15.3 | 15.2 | 15.2 | 15.2 | 15.2 | 15.3 |
| Wulkatal (601) | decide | 14.3 | 18.4 | 18.3 | 18.1 | 18.1 | 18.5 | 18.5 |
| Suedl. Wiener Becken (478) | decide | 5.9 | 10.8 | 9.4 | 6.3 | 5.9 | 10.9 | 10.9 |
| Traun-Enns-Platte (506) | decide | 8.5 | 7.0 | 3.5 | 1.7 | 2.2 | 6.3 | 7.0 |
| Leibnitzer Feld (1133) | decide | 7.5 | 2.0 | 2.0 | 2.0 | 2.0 | 2.0 | 2.0 |
| Inntal (891) | decide | 2.2 | 1.0 | 0.9 | 0.7 | 0.7 | 1.0 | 1.0 |
| Zentralzone (1070) | decide | 0.7 | 1.7 | 1.7 | 1.7 | 1.7 | 1.7 | 1.7 |
| Parndorfer Platte (561) | report | 20.6 | 21.4 | 20.9 | 20.5 | 21.1 | 21.4 | 21.4 |
| Weinviertel Danube (300) | report | 7.1 | 11.4 | 11.3 | 11.3 | 11.4 | 11.4 | 11.4 |
| Seewinkel (649) | report | 7.5 | 17.9 | 17.6 | 16.6 | 17.3 | 18.0 | 18.0 |
| Tullnerfeld (386) | report | 4.9 | 11.4 | 8.4 | 7.3 | 7.3 | 11.3 | 11.5 |
| Grazer Feld (1056) | report | 6.2 | 3.4 | 3.3 | 3.3 | 3.3 | 3.3 | 3.4 |
| Klagenfurter Becken (1184) | report | 3.3 | 3.2 | 3.1 | 2.8 | 2.8 | 3.2 | 3.2 |
| Rheintal (878) | report | 1.1 | 2.4 | 2.1 | 2.0 | 2.0 | 2.4 | 2.4 |
| Score, decision half | | | 0.59 (1.01) | 0.64 (0.88) | 0.71 (0.71) | 0.66 (0.75) | 0.60 (1.00) | 0.59 (1.01) |
| Score, reported half | | | 0.52 (1.40) | 0.46 (1.30) | 0.44 (1.23) | 0.45 (1.25) | 0.52 (1.40) | 0.52 (1.41) |

(In brackets: the geometric mean ratio model/observed.) With every reach leaking, the Danube-side bodies of the
reported half improve (Tullnerfeld 11.4 to 7.3, observed 4.9) and so do the Marchfeld (15.6 to 9.9 or 11.9, observed
11.0) and the Suedliches Wiener Becken (10.8 to 5.9, observed 5.9) of the decision half, but the Traun-Enns-Platte
falls from 7.0 to 1.7 to 2.2 (observed 8.5): its cell lies 28 m below the drain level of its plateau stream (4.7 m3/s),
which in every variant pours river water into it, and the Inntal falls further below the observation. With only the
rivers from 50 m3/s leaking, every body stays within 0.5 mg/L of the run without leakage. **Decision: off**
(`regions/common/groundwater.toml`, `enabled = false`); no variant beats the model without leakage on the decision half
(0.59), although the reported half gains (0.52 to 0.44). With leakage on, several reaches report season nitrate of
several hundred mg/L (unit 747, 68 m3/s; units 579, 707, 712, 720), against 17 to 54 mg/L without; that fault is not
found yet and must be resolved before the leakage can be used. Country discharge validation with leakage (`country run
--river-leakage`, all reaches): KGE median 0.664 / 0.631 at 1e-7 and 1e-6, 0.670 / 0.624 at 1e-5 (off 0.664 / 0.631).

## 3. Sediment: limestone against dolomite, run-of-river impoundments

Country run 1993-2023 of the calibrated set with the sediment layer (`upstream-cli country run --sediment`), loads
compared from 2008 on (the 30 placed eHYD suspended-sediment gauges, gauge table of
`pipeline/sediment_gauges_ehyd.py`), the split of the entry "Sediment on the calibrated country set": decided on set A,
reported on set B; score the mean absolute log of the ratio simulated/observed of the mean annual loads. The present
model reproduces that entry (set A 0.39, set B 0.69; Steyr 8.3, Lavamünd 5.3).

| Variant | Set A | Set B | Median ratio | Within x2 (of 30) |
|---|---:|---:|---:|---:|
| Present (c_sp 0.004, channel 0.04) | 0.39 | 0.69 | 0.98 | 23 |
| Limestone 1, dolomite 1.5 | 0.39 | 0.70 | 0.98 | 23 |
| Limestone 0.75, dolomite 1.5 | 0.39 | 0.69 | 0.98 | 23 |
| Limestone 0.5, dolomite 1.5 | 0.39 | 0.69 | 0.98 | 23 |
| Limestone 0.5, dolomite 2 | 0.39 | 0.70 | 0.98 | 23 |
| Impoundments, c_sp 0.004, channel 0.04 | 0.46 | 0.68 | 0.83 | 20 |
| Impoundments, c_sp 0.003, channel 0.07 | 0.42 | 0.64 | 0.97 | 21 |
| Impoundments, c_sp 0.004, channel 0.05 | 0.42 | 0.63 | 0.96 | 21 |
| Impoundments, c_sp 0.004, channel 0.06 | 0.42 | 0.62 | 1.09 | 21 |
| Impoundments, c_sp 0.004, channel 0.08 | 0.49 | 0.64 | 1.29 | 19 |
| Impoundments, c_sp 0.005, channel 0.04 | 0.43 | 0.63 | 0.98 | 21 |
| Impoundments, c_sp 0.005, channel 0.05 | 0.44 | 0.62 | 1.14 | 21 |
| Impoundments, c_sp 0.006, channel 0.04 | 0.44 | 0.62 | 1.12 | 21 |
| Impoundments, c_sp 0.006, channel 0.06 | 0.56 | 0.70 | 1.46 | 21 |
| Impoundments, c_sp 0.008, channel 0.04 | 0.52 | 0.67 | 1.39 | 20 |
| Impoundments, c_sp 0.004, channel 0.04, bed share 0.5 | 0.42 | 0.67 | 0.89 | 22 |
| Impoundments, c_sp 0.004, channel 0.04, bed share 1.0 | 0.39 | 0.69 | 0.98 | 23 |
| Impoundments, c_sp 0.004, channel 0.06, bed share 0.5 | 0.42 | 0.64 | 1.14 | 21 |
| Impoundments, c_sp 0.004, channel 0.06, bed share 1.0 | 0.41 | 0.69 | 1.17 | 20 |

Per gauge (ratio simulated/observed):

| HZB | Set | River, gauge | Present | Limestone 0.5, dolomite 2 | Impoundments | Impoundments, refit (0.004, 0.06) |
|---|---|---|---:|---:|---:|---:|
| 200147 | A | Ill, Gisingen | 0.61 | 0.63 | 0.57 | 0.76 |
| 200196 | B | Rhein, Lustenau (Höchster Brücke) | 1.25 | 1.24 | 1.24 | 1.36 |
| 200329 | A | Bregenzerach, Kennelbach | 0.62 | 0.58 | 0.60 | 0.86 |
| 201087 | B | Lech, Lechaschau | 0.43 | 0.44 | 0.43 | 0.62 |
| 201350 | A | Rofenache, Vent (oberh. Niedertalbach) | 0.96 | 0.96 | 0.96 | 1.13 |
| 201434 | B | Ötztaler Ache, Tumpen | 0.78 | 0.78 | 0.78 | 0.95 |
| 201525 | A | Inn, Innsbruck (oberh. Sill) | 1.07 | 1.07 | 0.98 | 1.13 |
| 201780 | B | Ziller, Hart im Zillertal | 1.45 | 1.45 | 1.45 | 1.85 |
| 201814 | A | Inn, Rattenberg | 1.01 | 1.01 | 0.94 | 1.12 |
| 201863 | B | Brixentaler Ache, Bruckhäusl | 0.26 | 0.26 | 0.26 | 0.36 |
| 202382 | A | Großache, Kössen-Hütte | 0.27 | 0.29 | 0.27 | 0.38 |
| 203323 | B | Salzach, Golling | 1.20 | 1.19 | 0.89 | 1.16 |
| 205757 | A | Enns, Jägerberg | 0.72 | 0.77 | 0.38 | 0.55 |
| 205914 | B | Steyr, Pergern | 8.30 | 9.30 | 4.21 | 6.16 |
| 205922 | A | Enns, Steyr (Ortskai) | 1.30 | 1.41 | 0.72 | 1.05 |
| 206201 | B | Inn, Schärding (Schreibpegel) | 0.95 | 0.95 | 0.60 | 0.77 |
| 206391 | A | Traun, Wels-Lichtenegg | 1.45 | 1.54 | 1.45 | 2.11 |
| 206847 | B | Salzach, Ach | 0.63 | 0.62 | 0.48 | 0.64 |
| 207480 | A | Donau, Hainburg Straßenbrücke | 1.82 | 1.83 | 1.38 | 1.74 |
| 210740 | B | Enns, Trautenfels | 0.26 | 0.26 | 0.23 | 0.28 |
| 211086 | A | Mur, Gestüthof | 1.12 | 1.11 | 0.96 | 1.28 |
| 211490 | B | Mur, Mureck (Schreibpegel) | 1.04 | 1.01 | 0.88 | 1.19 |
| 212167 | A | Isel, Lienz | 1.80 | 1.80 | 1.80 | 2.28 |
| 212787 | B | Gail, Federaun | 0.64 | 0.64 | 0.64 | 0.87 |
| 213090 | A | Lavant, Krottendorf | 0.76 | 0.76 | 0.76 | 1.03 |
| 213173 | B | Drau, Lavamünd Ort | 5.27 | 5.27 | 3.60 | 5.11 |
| 213215 | A | Drau, Amlach | 2.13 | 2.13 | 2.13 | 2.71 |
| 213660 | B | Drau, Dellach | 1.89 | 1.89 | 1.89 | 2.42 |
| 230102 | A | Inn, Oberaudorf | 0.89 | 0.89 | 0.47 | 0.57 |
| 231092 | B | Drau, Lienz-Falkensteinsteg | 0.66 | 0.66 | 0.66 | 0.89 |

Findings:

1. **Dolomite.** The GeoSphere 1:500,000 map (and its INSPIRE form) has one class of carbonate rock; the INSPIRE form of
   the provincial maps 1:200,000 (CC BY 4.0) gives each unit a representative lithology and separates 3,470 km2 of
   dolomite. The Steyr catchment is 33 % dolomite and 29 % limestone, the most dolomite of the gauged catchments; the Lech
   lies outside the map (14 % covered). 98 % of the Steyr's simulated load is channel erosion of its steep carbonate units
   (hillslope delivery 3,100 t/yr of 186,000), and there the capacity, not the rock factor, sets the pick-up: no pair of
   factors moves set A (0.39 in every pair), and a higher dolomite factor raises the Steyr. **Not adopted.**
2. **Impoundments.** Churchill's index on the impounded reaches traps 3.0 Mt a year (outlet 14.9 to 12.2 Mt) and brings
   the Drau at Lavamünd from 5.3 to 3.6 and the Steyr from 8.3 to 4.2 times, Hainburg from 1.82 to 1.38, but the
   impounded Enns and Inn fall below their observations (Jägerberg 0.72 to 0.38, Oberaudorf 0.89 to 0.47). Refitting the
   transport constants on set A does not recover the present model (best 0.41 to 0.42 against 0.39), although set B gains
   (0.69 to 0.62). Putting half of the deposit on the bed (drawdown flushing in floods) gives 0.42; all of it, the present
   model. **Not adopted**; the remaining overestimates of the Drau and the Steyr and the underestimates of the impounded
   Enns and Inn point to the operation of the chains (flushing above a design flow) and to a supply limit of karst
   channels, neither of which the model has.

## 4. Hintereisferner

Catchment model of the Oetztaler Ache at Tumpen (`units-200`, homogenised forcing, layered soil, degree-day glacier
model with firn, objective `kge-logkge-mam7-balance-var`, calibration 1963-1992). Balances per period in mm w.e. per
year; sensitivity: least-squares slope of the annual balance on the June-September forcing temperature over the
glacier's units (1969 band areas), the same temperature for observed and modelled, 1963-2023 (as in the entry "Oetztal
precipitation homogenised against Obergurgl").

**Checks.**

1. **Unit 21 represents the HEF.** HEF covers 9.5 of its 18.1 km2 (0.1 km2 in unit 22); the unit's mean elevation is
   2,980 m, the glacier's 2,969 m. Its forcing keeps a constant ratio to the HEF totalisers of the Rofental (PANGAEA,
   Strasser et al. 2018, table 4): 0.86, 0.74, 0.82, 0.83, 0.85, 0.80 of the Hintereis station (2,964 m) over 1963-1967,
   1968-1972, 1973-1979, 1980-1992, 1993-2007, 2008-2016 after the homogenisation (0.69 to 0.85 before); the June-September
   temperature of units 19 to 22 follows the lapse rate (sea-level equivalents 22.1 to 22.4 C). Not the cause.
2. **The precipitation gradient.** The twelve totalisers of the Rofental (1,900 to 3,080 m) give 0.44 to 0.52 mm per m,
   4.9 % per 100 m of the mean (1966-2016, r 0.82; the same within 0.5 % per 100 m in each sub-period). Fixed at that value
   (`--glacier-gradient 0.00049`, new) on the adopted parameters: HEF -628 / -918 (from -619 / -977), Vernagtferner (VF)
   0 / -783 (from -155 / -929). HEF lies centred on its unit's mean elevation, VF 233 m above it: the gradient adds
   accumulation to VF only and widens the gap the calibration has to close, which is why it sits at its bound 0. Not
   adopted; the bound stays.
3. **The 1969 start geometry.** The inventory outline is right (GI 1: 9.6 km2 in the model, WGMS 9.7), but its bands take
   their elevations from the terrain model of the 2010s: 1.18 km2 of the 1969 HEF lie below 2,700 m against 0.35 km2 in the
   WGMS band areas of 1965-1975, at balances of -4 to -5 m w.e. there. The model's HEF area then falls too fast at first
   (8.06 km2 in 1998 against 8.53 measured in 1997) and later about right (7.27 in 2006 against 7.38; 6.49 in 2015 against
   6.66 in 2013). Fix: the 1969 bands raised to the surface of 1969 (`upstream-cli glaciers --surface-later`,
   `docs/modules/snow-glacier.md`, "Start geometry"): by 23 m on average, the HEF tongue by 150 m, the VF tongue by 118 m;
   HEF below 2,700 m 0.52 km2.

**Recalibration** (once, on the raised bands: DDS 1,500, batch 4, seeds 1-3, 4 threads, `glacier-acc/surface-s<n>`;
recorded rule of the catchment: the seed with the best calibration-period objective). Seed 3 is adopted
(`regions/austria/params/catchments/oetztaler-ache-tumpen/params-basin-karst-glacier.txt`).

| Run | Objective | KGE cal / val | MAM7 val (obs 3.78) | VF cal / val (obs -149 / -875) | HEF cal / val (obs -380 / -1137) |
|---|---:|---:|---:|---:|---:|
| Before (layered-hom-s2, terrain-model surface) | 0.9349 | 0.927 / 0.929 | 4.40 | -155 / -929 | -619 / -977 |
| Before, on the raised bands, not recalibrated | - | 0.926 / - | - | -37 / -836 | -478 / -943 |
| Seed 1 | 0.9272 | 0.943 / 0.920 | 2.40 | -140 / -1009 | -637 / -1089 |
| Seed 2 | 0.9366 | 0.929 / 0.929 | 4.58 | 81 / -832 | -418 / -947 |
| **Seed 3 (adopted)** | **0.9479** | **0.953 / 0.927** | **3.69** | **-142 / -995** | **-621 / -1049** |

| Glacier, years | Observed | Before | Seed 1 | Seed 2 | **Seed 3** |
|---|---:|---:|---:|---:|---:|
| HEF 1963-1977 | -169 | -558 | -507 | -277 | **-526** |
| HEF 1978-1992 | -591 | -680 | -767 | -560 | **-716** |
| HEF 1993-2007 | -924 | -820 | -923 | -780 | **-873** |
| HEF 2008-2023 | -1337 | -1124 | -1251 | -1104 | **-1205** |
| HEF change | -1168 | -566 | -744 | -827 | **-679** |
| **HEF sensitivity, mm w.e. per K** | **-506** | -360 | -426 | -446 | **-399** |
| VF 1963-1977 | 99 | 31 | 75 | 276 | **76** |
| VF 1978-1992 | -365 | -317 | -339 | -88 | **-302** |
| VF 1993-2007 | -640 | -694 | -759 | -500 | **-718** |
| VF 2008-2023 | -1096 | -1149 | -1252 | -1143 | **-1229** |
| **VF sensitivity, mm w.e. per K** | **-473** | -493 | -550 | -575 | **-541** |

Findings: the start surface moves both glaciers up by 120 to 140 mm w.e. per year, and the recalibration takes most of it
back through the shared snow correction (VF must stay near -149). The HEF keeps its calibration-period bias (-621
against -380); its trend and warming sensitivity come closer (change -679 against -566, observed -1168; -399 against
-360 mm w.e. per K, observed -506), its validation balance too (-1049 against -977, observed -1137), and discharge
improves in the calibration period (KGE 0.953) and in the low flows of the validation (3.69 against 4.40, observed 3.78).
The VF validation balance and sensitivity overshoot more than before (-995 against -929, observed -875; -541 against
-473). Seed 2 shows the trade-off: HEF -418 in 1963-1992 only with VF at +81. The remaining HEF bias of the 1960s is
specific to the glacier and not in its forcing, geometry or precipitation gradient; candidates are the shading of the
deep tongue (the radiation model with the terrain factor moved the HEF calibration balance closer in earlier rounds) and
the debris-free degree-day melt of a tongue that the WGMS band areas show to have still been 0.17 km2 smaller below
2,600 m. The country model keeps its glacier donor and the uncorrected 1969 bands (open point).

## 5. What changed in the model

- Adopted: the Oetztal catchment starts from the 1969 bands on the surface of 1969 (`glacier_start_surface`, region
  `[glaciers] surface_inventory = 2015`) with the recalibrated seed 3. The country model, its glacier donor and the
  packages are unchanged (the Oetztal catchment package was not re-exported).
- Built and tested, off by the split decisions: river leakage (`regions/common/groundwater.toml`, `enabled = false`),
  the dolomite and limestone factors (`--lithology-detail`), the run-of-river impoundments (`--impoundments`,
  `impoundment_bed_share`), the fixed precipitation gradient of the glacier bands (`--glacier-gradient`).
- The steady state of the aquifer moves no head by more than 25 m per pseudo-time step (needed by the river leakage;
  without it the country run is unchanged: KGE median 0.664 / 0.631, the lower quartile of 1963-1992 0.480 to 0.490).
- The Ybbs packages were re-exported (`--steps display`) for the changed region table.

Reproduce: `real_unit_water_balance` and `real_campaign_report_of_a_passive_player` (`UPSTREAM_GW_UNITS`,
`UPSTREAM_CAMPAIGN_YEARS=70`, `UPSTREAM_DEV_KEEP_OFFICE=1`) on `data/export/austria-main`, with the `[river_leakage]`
table of each variant; `upstream-cli country run ... --river-leakage TABLE`; the sediment runs `upstream-cli sediment
prepare ... [--lithology-detail data/processed/austria/sediment-acc/lithology-200k --lithology-detail-table CSV]
[--impoundments data/processed/austria/sediment-acc/impoundments.csv]` and `country run ... --sediment DIR
--sediment-params TOML --sediment-gauges data/processed/austria/sediment-acc/gauges/sediment-gauges.csv
--sediment-owner AUT --periods 1993-2023` (runs in `data/processed/austria/sediment-acc/`); the Oetztal bands with
`build_region.py regions/austria/catchments/oetztaler-ache-tumpen.toml --steps glaciers` and the calibration with
`--steps calibrate --variant-root glacier-acc --variant surface --seeds 1,2,3 --batch 4 --threads 4 --set
soil_layers=1`.

Gates: `cargo fmt --check`, clippy `-D warnings`, `cargo test --workspace`, the pipeline tests and ruff (pinned 0.17.6,
new scripts), `frontend/check.sh` pass.
