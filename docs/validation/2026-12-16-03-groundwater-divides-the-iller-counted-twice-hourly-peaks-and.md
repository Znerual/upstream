# 2026-12-16: Groundwater divides, the Iller counted twice, zones for Bavaria, the upper Mur and the upper Enns, hourly peaks

Branch `sim/peaks-2`, finished on 2026-12-17. Country runs on own copies of the data; medians of KGE in 1963-1992 / 1993-2023.
Every choice was made on 1963-1992 (daily flow) or 1976-1992 (peaks). The last run of each map uses the code of
`integrate/round5` with its new glacier tables; they move the country medians by less than 0.001.

| | Gauges | Before | After |
|---|---|---|---|
| 10 km map, all gauges | 170 / 219 | 0.664 / 0.619 | **0.678 / 0.659** |
| 10 km map, quartiles 1993-2023 | 219 | 0.425, 0.757 | 0.467, 0.772 |
| 5 km map, all gauges | 240 / 296 | 0.667 / 0.644 | **0.686 / 0.666** |
| 5 km map, quartiles 1993-2023 | 296 | 0.470, 0.782 | 0.478, 0.788 |

More than 0.02 better / worse in 1993-2023: 57 / 58 gauges at 10 km, 78 / 82 at 5 km. The gain in the median comes from the zones
(mean KGE 0.474 to 0.492 and 0.525 to 0.534), and many gauges elsewhere lose a little.

**1. Groundwater through ridges.** The Gurk, Liesing and Traun sets lost water in the country model against their own calibration
(Gurk at Gnesau 1.01 to 0.76 of the observed volume, Liesing at Kammern 1.02 to 0.78) through aquifer links across mountain
ridges. Links whose boundary lies more than 25 m above both rivers are closed now (`docs/modules/groundwater.md`, 1.1).
Mean KGE 1963-1992 by threshold: none 0.541, 5 m 0.549, 25 m 0.549, 50 m 0.548, 100 m 0.545, 200 m 0.544.

**2. The Iller counted twice.** The Danube record at Neu-Ulm includes the Iller, which the model simulates as well (54 m3/s too much).
The cut takes Neu-Ulm minus Wiblingen now, and Donauwoerth is compared without the Woernitz on both maps. Points 1 and 2 alone
gave 0.674 / 0.622 (10 km) and 0.670 / 0.654 (5 km).

**3. Bavarian zone.** It had been calibrated with the surplus. Three new seeds of 1,200 evaluations reach 0.834, 0.825 and 0.831
(before 0.796); seed 1 is stored. Its correction of the rain is 0.75 (the other seeds 0.87 and 0.71), before 0.60 to 0.63.

| KGE 1993-2023 | 10 km before | 10 km after | 5 km before | 5 km after |
|---|---:|---:|---:|---:|
| Median of the zone's gauges | 0.864 | 0.910 | 0.838 | 0.841 |
| Danube at Donauwoerth without the Woernitz | 0.85 (volume 1.32) | 0.83 (0.99) | 0.78 (1.18) | 0.83 (0.98) |
| Danube at Kelheim | 0.86 | 0.91 | 0.92 | 0.85 |
| Danube at Schwabelweis | 0.90 | 0.91 | 0.92 | 0.88 |
| Danube at Hofkirchen | 0.90 | 0.92 | 0.90 | 0.89 |
| Isar at Plattling | 0.58 | 0.62 | 0.71 | 0.74 |

On the 5 km map, whose units the zone was not calibrated on, Kelheim and Schwabelweis are worse than before. The volumes in
brackets (simulated over observed) are scaled to the catchment area. Donauwoerth before at 5 km was compared with the Woernitz.

**4. Upper Mur and upper Enns.** The grid's precipitation is too low for the corrections of the donor sets that served them:
the gauges ran 9 to 40 % too dry. At the Enns the precipitation less the observed runoff leaves 208 to 371 mm a year for
evapotranspiration at 1,410 to 1,500 m. Both valleys are zones now, with three seeds of 3,000 evaluations each inside the part
model (Mur 0.888, 0.877, 0.890; Enns 0.866, 0.867, 0.867; seed 1 stored for both, chosen by the seeds step).

| Gauge, 10 km map | KGE before | KGE after | Volume before | Volume after |
|---|---|---|---|---|
| Mur at St. Michael | 0.66 / 0.57 | 0.76 / 0.74 | 0.76 / 0.70 | 0.99 / 0.87 |
| Mur at Moertelsdorf | 0.60 / 0.52 | 0.84 / 0.76 | 0.69 / 0.66 | 0.94 / 0.87 |
| Mur at Gestuethof | 0.68 / 0.54 | 0.90 / 0.80 | 0.75 / 0.71 | 1.00 / 0.93 |
| Mur at St. Georgen | 0.70 / 0.50 | 0.89 / 0.76 | 0.80 / 0.73 | 1.06 / 0.95 |
| Mur at Bruck | 0.78 / 0.74 | 0.88 / 0.86 | 0.88 / 0.85 | 1.05 / 1.00 |
| Mur at Graz | 0.84 / 0.79 | 0.84 / 0.84 | 0.96 / 0.94 | 1.14 / 1.10 |
| Poels at Poels | 0.63 / 0.58 | 0.84 / 0.75 | 0.77 / 0.82 | 0.98 / 1.02 |
| Enns at Schladming | 0.67 / 0.50 | 0.85 / 0.79 | 0.64 / 0.60 | 0.92 / 0.91 |
| Enns at Liezen | 0.69 / 0.46 | 0.85 / 0.75 | 0.75 / 0.69 | 1.00 / 0.95 |
| Enns at Admont | 0.49 / 0.33 | 0.73 / 0.65 | 0.75 / 0.69 | 1.02 / 0.97 |
| Enns at Steyr | 0.78 / 0.79 | 0.88 / 0.84 | 0.86 / 0.88 | 0.96 / 0.99 |
| Gulling at Aigen | 0.65 / 0.48 | 0.83 / 0.70 | 0.91 / 0.85 | 1.09 / 1.05 |

Medians of the gauges in the zones 1993-2023: Mur 0.54 to 0.75 (10 km) and 0.53 to 0.74 (5 km), Enns 0.46 to 0.70 and 0.49 to 0.72. Worse: the
Taurach at Mauterndorf (5 km, 102 km2) falls from 0.45 to 0.25.

**5. Seeds.** The seeds step ran again over all sets. Four donors change by margins of 0.0001 to 0.007 in the score: Grosse Rodl 3 to 2,
Kamp 2 to 3, Traun 3 to 1, Ybbs at Opponitz 3 to 2. The gauges of the Kamp set lose at 10 km (0.748 to 0.650 in 1993-2023) and
gain at 5 km (0.744 to 0.769): differences of this size between seeds are noise of the calibration. Three more seeds of the
Goellersbach (objectives 0.765, 0.756, 0.720; the stored one 0.741) were tried and not adopted: seed 4 wins the score on
the 10 km map (0.687 against 0.668), but the country median of 1963-1992 falls on both maps (0.678 to 0.677 and 0.686 to 0.684).

**6. Hourly peaks.** Three changes that leave the daily flows as they are (`docs/modules/subdaily.md`, 2.1): the coefficient of the hourly
upper zone (`even_input_k`), the areal reduction of the hourly rain, and the lag of the surface runoff after Giandotti (1934)
instead of Kirpich (1940). Median ratio of the annual peak to the annual daily maximum in the game (`flood_peaks`, 10 km map), and
the mean absolute logarithm of simulated over observed for this ratio and for the peak itself:

| Period | Upstream area | Observed | 2026-12-15 | 1st change | With 2nd, zones, divides | All |
|---|---|---:|---:|---:|---:|---:|
| 1976-1992 | up to 150 km2 (11) | 1.36 | 1.77 | 2.09 | 2.01 | **1.63** |
| 1976-1992 | 150 to 1,000 km2 (89) | 1.46 | | 1.55 | 1.52 | 1.42 |
| 1976-1992 | 1,000 to 10,000 km2 (25) | 1.25 | | 1.19 | 1.20 | 1.19 |
| 2006-2019 | up to 150 km2 (19) | 1.69 | 2.35 | 2.57 | 2.53 | **2.02** |
| 2006-2019 | 150 to 1,000 km2 (110) | 1.56 | 1.64 | 1.69 | 1.66 | 1.54 |
| 2006-2019 | 1,000 to 10,000 km2 (33) | 1.26 | | 1.32 | 1.21 | 1.19 |
| 1976-1992 | error of the ratio, 125 gauges | | | 0.176 | 0.169 | 0.148 |
| 1976-1992 | error of the peak | | | 0.444 | 0.431 | 0.437 |
| 2006-2019 | error of the ratio, 162 gauges | | | 0.199 | 0.180 | 0.164 |
| 2006-2019 | error of the peak | | | 0.445 | 0.444 | 0.451 |

- The areal reduction alone (old package, 1976-1992): small gauges 2.09 to 1.99, error of the ratio 0.176 to 0.172, of the peak
  unchanged. Small, but in the right direction everywhere: kept.
- The lag: Kirpich's formula comes from fields of less than a square kilometre, the units have 25 to 110 km2. In the country runs the
  error of the ratio falls from 0.162 to 0.151 (10 km) and from 0.160 to 0.155 (5 km), that of the peak rises from 0.431 to 0.439
  and from 0.446 to 0.457, because the daily maxima above 150 km2 are 8 to 19 % too low already.
- Country runs after all changes, up to 150 / 150 to 1,000 / above 1,000 km2, 2006-2019: 10 km 1.61 / 1.51 / 1.22 (observed 1.69 /
  1.58 / 1.26), 5 km 1.57 / 1.55 / 1.24 (1.70 / 1.59 / 1.25).
- The game on the 5 km map after all changes (no run before them), up to 150 / 150 to 1,000 / above 1,000 km2: 1976-1992 1.57 / 1.50 /
  1.20 (observed 1.50 / 1.46 / 1.25), 2006-2019 1.67 / 1.62 / 1.25 (1.72 / 1.59 / 1.24; 48, 150 and 39 gauges).
- Ybbs at Greimpersdorf, 2006-2019 (observed 1.62 and 1.92): Ois at Lunz 1.39 with both lags, Kleine Ybbs at Ybbsitz 1.44 to 1.45.
- Not adopted: damping the hours by the reach store of the daily model (the sum of both errors 0.643 against 0.620), and
  less bare ground in the game's land cover (no relation between the overshoot and the bare share).

**7. What it moves in the game.** Passive scenarios on the 10 km map, seed 1, against `integrate/round5`: damage of the floods of 2002 to 2013
5,875 to 5,676, with the flood laws 5,214 to 4,583; river index of "recovery" 0.525 to 0.530 and of "clean rivers" 0.528 to 0.532; safe
water within 0.002; points within 0.3. The targets of `scenarios.toml` were not changed.

**Open.** The Danube below the Enns carries 8 to 10 % too much (Kienstock 1.06 to 1.10 at 10 km, KGE 0.85 to 0.82 in 1993-2023; 0.86 to 0.84 at
5 km): the dry Mur and Enns had hidden part of a surplus that comes with the Inn (Achleiten 1.10). Graz has 1.10 to 1.14. The
Bavarian zone should be calibrated on the 5 km units as well. The north-east zone still has the old infiltration bound.
