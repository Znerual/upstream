# 2026-12-16: Groundwater divides, the Iller counted twice, hourly peaks and a zone for the upper Mur (work in progress)

State when the work was stopped. Country runs on own copies of the data, branch `sim/peaks-2`; medians of KGE in 1963-1992 /
1993-2023. Choices were made on 1963-1992 (daily flow) and 1976-1992 (peaks).

**1. Groundwater through ridges.** The Gurk, Liesing and Traun sets lost water in the country model against their own calibration
(Gurk at Gnesau 1.01 to 0.76 of the observed volume, Liesing at Kammern 1.02 to 0.78) through aquifer links across mountain
ridges. Links whose boundary lies more than 25 m above both rivers are closed now (`docs/modules/groundwater.md`, 1.1).
Mean KGE 1963-1992 by threshold: none 0.541, 5 m 0.549, 25 m 0.549, 50 m 0.548, 100 m 0.545, 200 m 0.544.

**2. The Iller counted twice.** The Danube record at Neu-Ulm includes the Iller, which the model simulates as well (54 m3/s too much).
The cut takes Neu-Ulm minus Wiblingen now, and Donauwoerth is compared without the Woernitz on both maps.

| | 10 km before | 10 km after 1 and 2 | 5 km before | 5 km after 1 and 2 |
|---|---|---|---|---|
| All gauges | 0.664 / 0.619 | 0.674 / 0.622 | 0.667 / 0.644 | 0.670 / 0.654 |
| Liesing at Kammern | 0.65 / 0.47 | 0.82 / 0.61 | 0.84 / 0.62 | 0.83 / 0.62 |
| Gurk at Gnesau | 0.67 / 0.67 | 0.75 / 0.76 | 0.73 / 0.74 | 0.80 / 0.80 |
| Traun at Steeg | 0.85 / 0.81 | 0.82 / 0.78 | 0.82 / 0.80 | 0.83 / 0.81 |
| Danube at Kienstock | 0.80 / 0.85 | 0.84 / 0.87 | 0.83 / 0.86 | 0.87 / 0.88 |
| Bavarian zone, its gauges | 0.825 / 0.864 | 0.830 / 0.787 | 0.815 / 0.838 | 0.775 / 0.727 |

The Bavarian gauges are worse in 1993-2023 and now 6 to 10 % too dry at 10 km: the zone was calibrated with the surplus (rain correction
0.63). It has to be calibrated again.

**3. Hourly peaks.** The hourly upper zone delayed its water more than the daily one; its coefficient is corrected
(`even_input_k`). Median ratio of the annual peak to the annual daily maximum, country runs with 1 and 3 (10 km) and 1 to 3 (5 km),
without the land-cover layer of the game and without the areal reduction:

| Upstream area | Period | Observed, 10 km | Before (1 only) | After | Observed, 5 km | After, 5 km |
|---|---|---:|---:|---:|---:|---:|
| up to 150 km2 | 1976-1992 | 1.36 | 1.41 | 1.54 | 1.44 | 1.50 |
| 150 to 1,000 km2 | 1976-1992 | 1.46 | 1.36 | 1.48 | 1.46 | 1.53 |
| 1,000 to 10,000 km2 | 1976-1992 | 1.27 | 1.11 | 1.20 | 1.27 | 1.20 |
| up to 150 km2 | 2006-2019 | 1.69 | 1.90 | 1.96 | 1.70 | 1.70 |
| 150 to 1,000 km2 | 2006-2019 | 1.58 | 1.49 | 1.59 | 1.59 | 1.59 |
| 1,000 to 10,000 km2 | 2006-2019 | 1.26 | 1.18 | 1.27 | 1.25 | 1.26 |

In the game (`flood_peaks`, old package with the new coefficient, 2006-2019) the ratios are 2.57, 1.69 and 1.32 (observed 1.69, 1.56,
1.26): **the overshoot of the small gauges is not solved**, it was 2.35. The game exceeds the country run mostly at Alpine gauges; the 20 %
of bare ground that sheds rain straight to the river (`landcover.toml`, an estimate) is suspected, not tested.
The areal reduction of the hourly rain (Flood Studies Report) is in the code and passes its unit tests; its effect on the
peaks was not measured. A prototype that moved 15 % of each hour to either neighbour gave 1.45 and 1.80 for the small gauges.
Not adopted: damping the hours by the reach store of the daily model. Estimated for the game it brings the small gauges to 1.36 and
1.83, but it lowers the peaks, which are too low above 150 km2, and the sum of the ratio and peak errors in 1976-1992
is not better (0.643 against 0.620).

**4. Upper Mur.** The grid's precipitation is too low there for the corrections of the Gurk, Kainach and Liesing sets (0.61 to 0.82 of
the observed volume at every gauge). New zone `upper-mur`, calibrated on five gauges inside the part model (before: whole 10 km
model after 1 and 2):

| Gauge | Before | Zone, seed 1 | Zone, seed 2 |
|---|---|---|---|
| St. Michael | 0.67 / 0.58 | 0.76 / 0.74 | 0.78 / 0.72 |
| Moertelsdorf | 0.61 / 0.53 | 0.83 / 0.76 | 0.81 / 0.75 |
| Gestuethof | 0.71 / 0.56 | 0.90 / 0.80 | 0.87 / 0.79 |
| St. Georgen | 0.71 / 0.51 | 0.89 / 0.76 | 0.85 / 0.77 |
| Poels | 0.63 / 0.58 | 0.84 / 0.75 | 0.80 / 0.64 |

Seed 1 is stored (objective 0.888 against 0.877). Seed 3 was stopped, and the zone has not run in the whole country model or at 5 km.

**Open.** Bavarian zone (three seeds, 1,200 evaluations, about 5 s of CPU time each); seed 3 of the upper Mur and the seeds step;
regionalise and validate on both maps with the zones; peaks with the areal reduction; a test of the bare-ground share; more seeds for
the Goellersbach; the north-east zone with the new infiltration bound; the Enns above Admont, as dry as the Mur was.
