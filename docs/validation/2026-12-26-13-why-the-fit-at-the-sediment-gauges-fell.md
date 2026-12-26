# 2026-12-26: Why the fit at the sediment gauges fell from 24 to 21 of 30

Question: on 2026-12-16 24 of 30 suspended-load gauges lay within a factor of 2, now 21, and the sediment model did not change. Which commit did it, and is it a fault?

**Method.** The gauge check (`country run --sediment ... --sediment-gauges`, 2008-2023, score: mean absolute logarithm of simulated over observed load) on one fixed set of inputs (network and weather of 2026-12-18), with the parameter tables of each commit and each switch apart. The program of 2026-12-16 (585b3a2f) on the same inputs separates code from data. All rows but the first use today's program, with the canal repair of entry 2026-12-26-10.

| State | Score | Median | Within x2 | Runoff KGE, median 1993-2023 |
|---|---:|---:|---:|---:|
| Program and parameters of 12-16 (585b3a2f) | 0.433 | 0.96 | 25 | |
| Program of today, parameters of 12-16 | 0.427 | 0.96 | 25 | |
| Zones upper Mur, upper Enns, Bavaria (bf3c5253) | 0.434 | 0.94 | 25 | 0.669 |
| **Set and precipitation factor of every unit chosen by the gauges (f28e57fc)** | 0.516 | 0.90 | **23** | |
| The choice by modified KGE, low flow and maxima (6cab76f3, the tables of today) | 0.529 | 0.90 | 23 | 0.749 |
| **Channel routing with local stores (ae386d25, switched on by 17f0b9c2)** | 0.553 | 0.87 | **21** | 0.747 |
| Corrected weather (61845ef9) | 0.552 | 0.87 | 21 | 0.746 |

The first row gives 25 and not 24. The 24 of 12-16 cannot be reproduced: network and weather here are those of 12-18, and the inputs of 12-16 are no longer kept.

- **The code did nothing** (0.433 to 0.427, the canal repair). Two decisions about the hydrology did it, both on 2026-12-17 and -18.
- **Four gauges left the band**, two at each step: Lavant at Krottendorf (0.85 to 0.27, now 0.33) and Drau at Falkensteinsteg (0.67 to 0.50, now 0.34) with the sets; Ill at Gisingen (0.52 to 0.47) and Gail at Federaun (0.50 to 0.46) with the routing. The last two stood at the edge.
- Of the two parts of the first step it is the choice of the sets; without the precipitation factors the score is 0.546 and 21 stay within a factor of 2.

**Why less sediment.** The channels erode by stream power, which grows faster than the flow. The sets by similarity made the rivers too lively, and the sediment constants had been fitted on them. Standard deviation of the flow, simulated over observed, 1993-2023: Lavant 1.47 to 1.10, Lech 1.32 to 1.09, Steyr 1.50 to 1.23, Isel 1.21 to 1.07.

**A consequence, not a fault.** The choice by the gauges raised the median KGE of the runoff from 0.67 to 0.75 in the held-out years, and the routing the flood peaks from 0.86 to 0.91 of the observed. Part of the good fit of 12-16 was two errors that cancelled.

One exception: the Grossache at Koessen lost both (load 0.33 to 0.12; KGE 0.76 to 0.61, flood peak 0.76 to 0.49 of the observed). It has no record in the calibration years, so its unit took the set that suits its neighbours. Choosing by the years after 1993 would be tuning on the test period; it stays.

**Fitting the constants again does not help.** Transport constant `c_sp`, channel erodibility and channel supply, decided on set A of entry 2026-11-25-02, corrected weather:

| c_sp / erodibility / supply, t per km and year | Set A | Within x2 | Set B | Within x2 |
|---|---:|---:|---:|---:|
| **0.0015 / 0.15 / 450 (kept)** | 0.449 | 12 of 15 | 0.656 | 9 of 15 |
| 0.0015 / 0.15 / 900; 1500 | 0.451; 0.452 | 13; 13 | 0.665; 0.669 | 9; 9 |
| 0.003 / 0.15 / 450; 900 | 0.446; 0.511 | 13; 11 | 0.580; 0.609 | 10; 11 |
| 0.002 / 0.2 / 700 | 0.475 | 12 | 0.597 | 10 |
| 0.0015 / 0.3 / 900 | 0.478 | 12 | 0.601 | 10 |
| 0.003 / 0.3 / 900; 1500 | 0.655; 0.743 | 8; 7 | 0.648; 0.723 | 9; 9 |

The best value on A gains 0.003, which is nothing, for a doubled constant. Set B would gain more, but it is the set that must not decide. Small mountain rivers stay too low and the Steyr too high at once, and one constant for the country cannot mend both. No constant was changed; the band of a factor of 2 now holds 21 of 30.
