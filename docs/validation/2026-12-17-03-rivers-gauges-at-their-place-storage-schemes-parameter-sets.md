# 2026-12-17: Rivers: gauges at their place, storage schemes, parameter sets and precipitation by the gauges

Question: the Danube below the Enns ran 7 to 9 % too wet, the March 16 to 18 %, Graz 10 to 14 %, and the rivers below the large storage
schemes carried up to eight times their water. Where does the error sit, and what helps where no gauge is?

Everything was chosen on 1963-1992; 1993-2023 was read for comparison only. Medians of the daily KGE of all gauges with ten years.

| Gauges scored before and after | Number | 1963-1992 | Number | 1993-2023 |
|---|---:|---:|---:|---:|
| 10 km map, median | 169 | 0.677 to **0.752** | 217 | 0.659 to **0.735** |
| 10 km map, lower quartile | | 0.505 to 0.669 | | 0.465 to 0.577 |
| 10 km map, KGE of the logarithms | | 0.639 to 0.789 | | 0.652 to 0.756 |
| 10 km map, median error of the mean flow | | 8.4 to 4.9 % | | 9.2 to 7.1 % |
| 5 km map, median | 239 | 0.686 to **0.758** | 295 | 0.665 to **0.731** |
| 5 km map, lower quartile | | 0.538 to 0.653 | | 0.477 to 0.582 |

With the 19 new Bavarian gauges: 0.776 / 0.742 (10 km, 187 and 235 gauges). More than 0.02 better / worse in 1993-2023: 138 / 35 gauges at
10 km, 170 / 64 at 5 km.

**1. Gauges at the wrong place.** A gauge below a cut river has a published catchment larger than the one on the grid, so it was set on
a unit further down. The Rhine at Lustenau, the March at Hohenau and Angern now have their area on the grid: Lustenau from 1.24 to
1.00 of the observed volume (1963-1992). The surplus of the Mur at Graz was the mill canal, which the sum gauge counts. The zone north-east had been
calibrated with the March on the wrong unit and was calibrated again.

**2. Storage schemes and canals.** The model was right until the dams were built (Zemm 1.02 until 1968) and far too wet afterwards. Ten
transfer lines (`docs/modules/lakes.md`): the share each takes comes from the break in the gauge record up to 1992, and the same
ratio in 1993-2023 differs by at most 0.08. KGE 1993-2023, before and after all changes: Sausteinaste -6.95 to 0.32, Klaushof -6.46 to 0.21,
Pflueglhof -5.34 to -0.16, Loruens -2.17 to 0.51.

**3. Parameter set and precipitation of every unit by the gauges** (`docs/modules/country.md`, 1.3). 53 sets on the whole country, each unit
takes what fits the gauges around it, then a field of precipitation factors (90 % of the units between 0.93 and 1.05)
closes the water balance.

| 1993-2023 (10 km) | KGE before | KGE after | Volume before | Volume after |
|---|---:|---:|---:|---:|
| Danube at Hainburg | 0.80 | 0.83 | 1.07 | 1.04 |
| Danube at Aschach | 0.76 | 0.88 | 1.09 | 1.03 |
| Inn at Schaerding | 0.71 | 0.88 | 1.09 | 0.99 |
| March at Angern | 0.77 | 0.92 | 1.16 | 1.08 |
| Drau at Lavamuend | 0.74 | 0.85 | 1.01 | 1.06 |
| Isar at Plattling | 0.62 | 0.89 | 1.03 | 0.93 |
| Inn at Innsbruck | 0.89 | 0.92 | 1.03 | 0.95 |
| Mur at Graz | 0.87 | 0.85 | 1.00 | 0.97 |

**Where no gauge is.** 199 gauges below 3,000 km2 in 82 river systems, a fifth of the systems left out of both fits at a time (with the
transfer lines and gauges of points 1 and 2 on both sides):

| Gauges left out | 1963-1992 (144) | 1993-2023 (176) |
|---|---:|---:|
| KGE, median | 0.655 to 0.684 | 0.627 to 0.654 |
| KGE, mean (from -1) | 0.583 to 0.630 | 0.542 to 0.587 |
| KGE of the logarithms, median | 0.634 to 0.723 | 0.634 to 0.694 |
| mean absolute logarithm of the annual maxima | 0.370 to 0.319 | 0.402 to 0.356 |
| mean error of the mean flow | 0.123 to 0.116 | 0.132 to 0.141 |

So most of the gain belongs to rivers with a gauge; elsewhere the low flow and the floods get better, the daily flow a little, and the
volume not at all in the later years.

**How the score was found.** The first version scored timing, variability and low flow. Its KGE was as good, but the annual maxima of the
medium rivers fell from 0.91 to 0.78 of the observed, so the maxima entered the score. With little weight on the mean flow, sets with a third
too much water won in the dry east and failed after 1993 (Goellersbach at Obermallebarn -1.03). With the full weight of a large gauge on
every unit above it, the gauges left out became worse than by similarity (0.590). These two faults were first seen in 1993-2023 or in the
left-out gauges; the weights that replaced them were then chosen inside 1963-1992 (sets from 1963-1977, scores of 1978-1992).

| Flood peaks, simulated over observed (hourly maximum) | 1976-1992 before | after | 2006-2019 before | after |
|---|---:|---:|---:|---:|
| below 150 km2 (13 and 21 gauges) | 1.03 | 1.02 | 1.20 | 1.04 |
| 150 to 1,000 km2 (106 and 129) | 0.91 | 0.85 | 0.87 | 0.79 |
| 1,000 to 10,000 km2 (38 and 49) | 0.86 | 0.84 | 0.78 | 0.80 |

The peaks of the medium rivers are lower than before. The scatter between the gauges is smaller.

**Worse.** Pinka at Pinkafeld (0.61 to -0.43; only six years before 1993, so it has no vote), Pinka at Oberwart, Feistritz at Anger, Raab at
Mitterdorf, Muerz at Kindtal: the dry east and the edge of the Alps vary too much after 1993.

**Not solved.** Mattig and Schwemmbach (groundwater leaves below the gauge), the Schwarza, Piesting and Leitha (losses to the gravel), the
Traisen at Herzogenburg (mill channels without published flows), the Malta and the Lieser (too dry), small Bavarian tributaries.

**Effects elsewhere.** Nitrate was tuned on the rivers before this change (`2026-12-17-02-nitrogen-surplus-of-the-regions-interflow-share-and-leaching.md`)
and needs no new tuning: with the new rivers the error of all gauges stays at 0.30 with a correlation of 0.95 (0.94 before), the median
ratio goes from 0.95 to 1.09; groundwater 0.48 and 0.76 (0.49 and 0.77). The hydropower of the fleet rises from 26,915 to 27,164 GWh a year
(1950 to 2023). The new transfers first took the water past the plants they feed (Haeusling 53 GWh a year); Haeusling, Mayrhofen and the
Walgauwerk now take it at the end of the transfer: 192, 698 and 241 GWh against 192, 700 and 333 published (natural inflow).
The plant table of the 10 km package was older than the scheme table and was built again.
A campaign on the 10 km map without any decision gets more points, because more people have safe water (mean share to 2023 of 0.936
after 0.911, seed 1). The references and the scenarios were measured again (`docs/modules/modes.md`).

Reproduce: `build_country.py regions/austria/country.toml --steps gauges,supply,sets,validate` without the tables in
`regions/austria/params/regional/`, then `country-5km.toml`.
