# 2026-11-24: Seed choice by calibration-period skill and Muskingum-Cunge routing of the large rivers (country model, round 4)


Round 4 of the country calibration (coordinator, 2026-11-24), aimed at the remaining accuracy gaps without using
validation-period data for any choice: (1) the seed of every donor and zone chosen by its calibration-period skill on the
country gauges it serves, from the seeds of round 3 (no new calibration); (2) the flashiness of the Austrian Danube (alpha
1.10 to 1.23 in 1993-2023) addressed in the routing of the large reaches; (3) one country validation with both. Methods:
`docs/modules/country.md` (1.3, "Seed choice" and "Routing of large rivers"), `sim/upstream-sim/src/channel.rs`. Runs in
`data/processed/austria/`: `validation-r3-final` (round 3), `validation-r4-mc` (routing, round-3 seeds),
`validation-r4-seeds` (seeds, linear-reservoir routing), `validation-r4-final` (both); the seed runs in `seed-selection/`.
Every choice below rests on 1963-1992; 1993-2023 is reported only.

### 1. Diagnosis of the Danube alpha

The daily flow of the main gauges in 1963-1992 split into its 31-day running mean ("slow") and the rest ("fast"), with
the Richards-Baker flashiness index (sum of day-to-day changes over the sum of flows) and the lag in days by which the
simulation must be shifted back for the best correlation, round 3:

| Gauge | alpha | alpha slow / fast | Richards-Baker sim / obs | Annual maxima sim/obs (median) | Lag, days | r / shifted |
|---|---|---|---|---|---|---|
| Danube at Hainburg | 1.16 | 1.25 / 0.91 | 0.037 / 0.075 | 0.94 | 3 | 0.83 / 0.89 |
| Danube at Aschach | 1.36 | 1.43 / 1.18 | 0.045 / 0.069 | 1.13 | 3 | 0.82 / 0.90 |
| Danube at Hofkirchen | 1.10 | 1.12 / 1.08 | 0.056 / 0.064 | 1.03 | 0 | 0.87 |
| Inn at Schaerding | 1.39 | 1.42 / 1.21 | 0.051 / 0.102 | 1.08 | 3 | 0.82 / 0.88 |
| Inn at Innsbruck | 1.18 | 1.17 / 1.18 | 0.058 / 0.108 | 1.11 | 2 | 0.93 / 0.96 |
| Enns at Steyr | 0.91 | 0.86 / 0.99 | 0.152 / 0.157 | 0.89 | 0 | 0.88 |
| Mur at Graz | 0.91 | 0.95 / 0.70 | 0.042 / 0.101 | 0.68 | 2 | 0.86 / 0.89 |
| Drau at Amlach | 1.36 | 1.39 / 1.04 | 0.046 / 0.107 | 1.04 | 3 | 0.88 / 0.92 |
| Salzach at Oberndorf | 1.24 | 1.26 / 1.11 | 0.096 / 0.128 | 1.03 | 0 | 0.90 |

The large rivers were not too flashy: their day-to-day changes were half the observed, the flood peaks of the Austrian
Danube were 6 % too low, and the waves arrived two to three days late wherever the units carry donors with slow
calibrated velocities (0.16 to 0.64 m/s at 25 km2 for ten of the twelve donors; 0.7 m/s on the Danube at Linz after the
downstream rule), but not on the Bavarian Danube (Bavarian zone, 1.8 m/s there), the Enns and the Salzach. The alpha
excess sits in the 30-day means. More attenuation (floodplain storage) would have deepened both errors; the routing was
too slow, not too fast. Of the two options named, Muskingum-Cunge with celerity and diffusion from the channel geometry
is the physically better one: it carries the waves at the celerity of the channel and gives them the hydraulic diffusion
of the diffusion wave, where the linear reservoirs gave a delay and an attenuation set by a small-catchment parameter.

### 2. Muskingum-Cunge routing of the large reaches

Reaches with at least 2500 km2 upstream (219 of the 1,216 units; 330 hold 1000 km2 or more, whose median reach is 12 km) route by
Muskingum-Cunge: width `7.2 Q^0.5` and depth `0.27 Q^0.39` at the mean discharge (Moody and Troutman 2002), celerity
`(5/3) v`, `K = L / c`, `X = (1 - q / (S0 c L)) / 2` (Cunge 1969; Ponce and Yevjevich 1978), slope over 20 km downstream,
24 steps a day, reference discharge from the spin-up; small reaches unchanged; water conserved exactly (tests in
`channel.rs`, `river.rs`, `basin.rs`). On the Danube at Hainburg the celerity is about 2 m/s (Q 1900 m3/s: 314 m wide, 5 m
deep), Passau to Hainburg in about two days.

Threshold, by the median 1963-1992 KGE over all gauges, then by r of the gauges above 5000 km2 (round-3 seeds):

| Threshold | Median 1963-1992 | Gauges 1000-5000 km2: KGE / r / alpha | Gauges above 5000 km2: KGE / r / alpha |
|---|---|---|---|
| none (round 3) | 0.644 | 0.644 / 0.857 / 1.16 | 0.773 / 0.876 / 1.16 |
| 500 km2 | 0.631 | 0.624 / 0.871 / 1.18 | 0.751 / 0.902 / 1.24 |
| 1000 km2 | 0.638 | 0.626 / 0.869 / 1.17 | 0.755 / 0.901 / 1.22 |
| **2500 km2** | **0.644** | 0.644 / 0.857 / 1.16 | 0.758 / 0.895 / 1.19 |
| 5000 km2 | 0.644 | 0.644 / 0.857 / 1.16 | 0.768 / 0.888 / 1.18 |

A natural floodplain store on the routed reaches (the store of `docs/modules/floodplains.md`, area 20 channel widths,
1.5 m deep, threshold twice the mean flow, half the overbank flow taken, 3 days release) raised the median to 0.652
but only as a seasonal store: it lowered alpha at Hainburg to 0.84 and r to 0.71 (the Danube at Hofkirchen 0.86 to
0.73). With a threshold near the bankfull flow (about the 1.5-year flood) it would act on a few days a year. Not
adopted.

### 3. Seed choice

`0.5 * (calibration objective + median 1963-1992 KGE of the served country gauges)`, every seed in the country model with
the routing of section 2 and the other sets as in round 3 (`build_country.py --steps seeds --threads 4`, 42 runs):

| Set | Objective seeds 1 / 2 / 3 | Served median 1963-1992 seeds 1 / 2 / 3 (gauges) | Round 3 | Round 4 |
|---|---|---|---|---|
| ybbs-opponitz | 0.891 / 0.887 / 0.885 | 0.625 / 0.642 / 0.642 (11) | 1 | **2** |
| ybbs-greimpersdorf | 0.910 / 0.897 / 0.902 | 0.605 / 0.614 / 0.584 (11) | 1 | 1 |
| traun-steeg | 0.940 / 0.938 / 0.940 | 0.566 / 0.543 / 0.544 (14) | 1 | 1 |
| oetztaler-ache-tumpen | 0.901 / 0.923 / 0.912 | 0.046 / 0.051 / -0.019 (11) | 2 | 2 |
| lafnitz-rohrbach | 0.852 / 0.835 / 0.858 | 0.613 / 0.572 / 0.611 (23) | 3 | 3 |
| gurk-gnesau | 0.908 / 0.896 / 0.907 | 0.593 / 0.604 / 0.601 (31) | 1 | **3** |
| liesing-kammern | 0.910 / 0.879 / 0.911 | 0.656 / 0.646 / 0.672 (10) | 3 | 3 |
| kainach-voitsberg | 0.843 / 0.841 / 0.845 | 0.666 / 0.701 / 0.694 (14) | 3 | **2** |
| grosse-rodl-rottenegg | 0.878 / 0.878 / 0.884 | 0.613 / 0.617 / 0.653 (14) | 3 | 3 |
| kamp-zwettl | 0.871 / 0.877 / 0.883 | 0.644 / 0.637 / 0.589 (12) | 3 | **1** |
| goellersbach-obermallebarn | 0.780 / 0.770 / 0.740 | 0.547 / 0.547 / 0.592 (7) | 1 | **3** |
| bregenzerach-au | 0.928 / 0.917 / 0.929 | 0.738 / 0.732 / 0.726 (5) | 3 | **1** |
| bavarian-molasse (zone) | 0.786 / 0.783 / 0.784 | 0.776 / 0.774 / 0.772 (6) | 1 | 1 |
| north-east (zone) | 0.780 / 0.746 / 0.772 | 0.837 / 0.904 / 0.808 (1) | 1 | **2** |

Seven of fourteen sets change. The Kamp goes from seed 3 to seed 1: seed 3 had the best objective on the Kamp at Zwettl
but left the Krems at Imbach almost dry (beta 0.21); the Thaya at Raabs and the Deutsche Thaya are served by the Kamp set
as well, the Thaya at Hardegg by the Goellersbach set (seed 1 to 3), the Maehrische Thaya by the north-east zone (seed 1
to 2, chosen on its one gauge with ten years in 1963-1992). The Oetztal set's served median (0.05) is that of the high
Alpine gauges it serves; its seed stays.

### 4. Country model

| Run | Median 1963-1992 / 1993-2023 | Share above 0.5 | Austrian / Bavarian Danube mean r 1993-2023 | Krems at Imbach | Inn at Schaerding | Danube at Kienstock | Danube at Hainburg | Danube at Hofkirchen |
|---|---|---|---|---|---|---|---|---|
| round 3 | 0.644 / 0.609 | 68 / 65 % | 0.82 / 0.89 | -0.24 / -0.12 | 0.55 / 0.66 | 0.75 / 0.79 | 0.76 / 0.77 | 0.82 / 0.86 |
| routing only | 0.644 / 0.595 | 67 / 65 % | 0.88 / 0.89 | -0.24 / -0.12 | 0.47 / 0.61 | 0.68 / 0.73 | 0.68 / 0.71 | 0.80 / 0.84 |
| seeds only | 0.645 / 0.604 | 69 / 68 % | 0.82 / 0.90 | 0.25 / 0.29 | 0.55 / 0.66 | 0.77 / 0.81 | 0.74 / 0.75 | 0.83 / 0.87 |
| **round 4 (both)** | **0.645 / 0.602** | 69 / 68 % | **0.88 / 0.89** | 0.25 / 0.29 | 0.47 / 0.61 | 0.69 / 0.73 | 0.69 / 0.72 | 0.81 / 0.85 |

The spin-up converges in 4 cycles, as in round 3. Main gauges, round 3 -> round 4:

| Gauge | 1963-1992 KGE | r | alpha | 1993-2023 KGE | r | alpha |
|---|---|---|---|---|---|---|
| Danube at Schwabelweis (32825 km2) | 0.90 -> 0.90 | 0.92 -> 0.92 | 1.02 -> 1.03 | 0.87 -> 0.87 | 0.91 -> 0.91 | 0.99 -> 1.00 |
| Danube at Hofkirchen (45132 km2) | 0.82 -> 0.81 | 0.86 -> 0.87 | 1.10 -> 1.14 | 0.86 -> 0.85 | 0.87 -> 0.87 | 1.02 -> 1.06 |
| Danube at Achleiten (76653 km2) | - | - | - | 0.70 -> 0.65 | 0.82 -> 0.88 | 1.22 -> 1.32 |
| Danube at Aschach (78190 km2) | 0.58 -> 0.52 | 0.82 -> 0.88 | 1.36 -> 1.45 | 0.67 -> 0.63 | 0.79 -> 0.87 | 1.23 -> 1.33 |
| Danube at Melk (94813 km2) | 0.74 -> 0.66 | 0.85 -> 0.90 | 1.20 -> 1.32 | 0.79 -> 0.73 | 0.83 -> 0.88 | 1.11 -> 1.23 |
| Danube at Kienstock (95970 km2) | 0.75 -> 0.69 | 0.84 -> 0.89 | 1.18 -> 1.29 | 0.79 -> 0.73 | 0.83 -> 0.88 | 1.10 -> 1.23 |
| Danube at Hainburg (104727 km2) | 0.76 -> 0.69 | 0.83 -> 0.88 | 1.16 -> 1.28 | 0.77 -> 0.72 | 0.81 -> 0.86 | 1.10 -> 1.23 |
| Inn at Innsbruck (5772 km2) | 0.80 -> 0.79 | 0.93 -> 0.95 | 1.18 -> 1.19 | 0.84 -> 0.84 | 0.90 -> 0.92 | 1.12 -> 1.13 |
| Inn at Kirchbichl (9310 km2) | 0.73 -> 0.70 | 0.92 -> 0.94 | 1.26 -> 1.29 | 0.79 -> 0.77 | 0.88 -> 0.90 | 1.17 -> 1.21 |
| Inn at Schaerding (25520 km2) | 0.55 -> 0.47 | 0.82 -> 0.89 | 1.39 -> 1.50 | 0.66 -> 0.61 | 0.77 -> 0.86 | 1.24 -> 1.35 |
| Traun at Ebensee (1223 km2) | 0.53 -> 0.53 | 0.89 -> 0.89 | 1.44 -> 1.44 | 0.50 -> 0.50 | 0.86 -> 0.86 | 1.47 -> 1.47 |
| Enns at Steyr (5919 km2) | 0.77 -> 0.80 | 0.88 -> 0.90 | 0.91 -> 0.91 | 0.77 -> 0.80 | 0.82 -> 0.84 | 1.01 -> 0.99 |
| Mur at Graz (6993 km2) | 0.84 -> 0.88 | 0.86 -> 0.90 | 0.91 -> 0.94 | 0.76 -> 0.82 | 0.78 -> 0.83 | 0.93 -> 0.96 |
| Mur at Mureck (9770 km2) | 0.80 -> 0.85 | 0.83 -> 0.87 | 0.92 -> 0.95 | 0.76 -> 0.81 | 0.79 -> 0.84 | 0.91 -> 0.95 |
| Drau at Oberdrauburg (2108 km2) | 0.59 -> 0.59 | 0.90 -> 0.90 | 1.39 -> 1.38 | 0.63 -> 0.62 | 0.89 -> 0.88 | 1.34 -> 1.34 |
| Drau at Amlach (4785 km2) | 0.62 -> 0.63 | 0.88 -> 0.89 | 1.36 -> 1.36 | 0.65 -> 0.65 | 0.86 -> 0.88 | 1.32 -> 1.33 |
| Drau at Lavamuend (11043 km2) | - | - | - | 0.65 -> 0.58 | 0.79 -> 0.87 | 1.28 -> 1.39 |
| Salzach at Oberndorf (6120 km2) | 0.74 -> 0.72 | 0.90 -> 0.91 | 1.24 -> 1.26 | 0.82 -> 0.82 | 0.84 -> 0.85 | 1.06 -> 1.10 |
| Krems at Imbach (306 km2) | -0.24 -> 0.25 | 0.56 -> 0.60 | 0.21 -> 0.66 | -0.12 -> 0.29 | 0.78 -> 0.74 | 0.24 -> 0.65 |
| Thaya at Raabs (1406 km2) | 0.50 -> 0.55 | 0.75 -> 0.72 | 0.64 -> 0.70 | 0.53 -> 0.60 | 0.78 -> 0.79 | 0.66 -> 0.70 |
| Thaya at Hardegg (2382 km2) | 0.55 -> 0.59 | 0.77 -> 0.74 | 0.72 -> 0.75 | 0.62 -> 0.67 | 0.76 -> 0.77 | 0.80 -> 0.81 |
| Kamp at Zwettl (622 km2) | 0.69 -> 0.78 | 0.81 -> 0.79 | 1.24 -> 1.07 | 0.77 -> 0.81 | 0.85 -> 0.83 | 0.95 -> 0.96 |

Decomposition after round 4 (1963-1992), as in section 1:

| Gauge | alpha slow / fast | Richards-Baker sim / obs | Annual maxima sim/obs | Lag, days | r |
|---|---|---|---|---|---|
| Danube at Hainburg | 1.27 / 1.28 | 0.066 / 0.075 | 1.17 | 1 | 0.88 |
| Danube at Aschach | 1.45 / 1.47 | 0.069 / 0.069 | 1.31 | 1 | 0.88 |
| Inn at Schaerding | 1.43 / 1.60 | 0.090 / 0.102 | 1.35 | 1 | 0.89 |
| Inn at Innsbruck | 1.17 / 1.26 | 0.070 / 0.108 | 1.16 | 1 | 0.95 |
| Mur at Graz | 0.96 / 0.81 | 0.051 / 0.101 | 0.77 | 0 | 0.90 |
| Drau at Amlach | 1.39 / 1.10 | 0.052 / 0.107 | 1.02 | 2 | 0.89 |

Median per region (eHYD office; same gauges), round 3 -> round 4:

| Region | 1963-1992 (n) | 1993-2023 (n) |
|---|---|---|
| Burgenland | 0.57 -> 0.56 (8) | 0.47 -> 0.50 (13) |
| Carinthia | 0.64 -> 0.64 (20) | 0.63 -> 0.59 (26) |
| Lower Austria | 0.49 -> 0.53 (30) | 0.50 -> 0.55 (39) |
| Upper Austria | 0.61 -> 0.63 (29) | 0.56 -> 0.57 (32) |
| Salzburg | 0.67 -> 0.68 (13) | 0.61 -> 0.61 (16) |
| Styria | 0.72 -> 0.73 (29) | 0.61 -> 0.63 (37) |
| Tyrol | 0.52 -> 0.53 (26) | 0.62 -> 0.63 (34) |
| Vorarlberg | 0.77 -> 0.77 (4) | 0.64 -> 0.64 (7) |
| Danube (viadonau) | 0.75 -> 0.69 (5) | 0.77 -> 0.73 (9) |
| Bavaria (GKD) | 0.79 -> 0.79 (6) | 0.82 -> 0.82 (6) |

### 5. Assessment

- The seed choice helps where the objective of the donor gauge did not see the transferred units: Lower Austria 0.50 to
  0.55 in 1993-2023, the Krems at Imbach from -0.12 to 0.29, the Thaya at Raabs 0.53 to 0.60, the Kamp at Zwettl itself
  0.77 to 0.81. The country median moves little (0.644 to 0.645 in 1963-1992).
- The routing fixes the timing: the mean r of the Austrian Danube rises from 0.82 to 0.88 in 1993-2023, the Inn at
  Schaerding from 0.77 to 0.86, the Drau at Lavamuend from 0.79 to 0.87; the Mur gains in KGE (0.76 to 0.82 at Graz).
  With the waves on time, the Danube, the Inn and the Drau show their alpha excess fully: the slow linear reservoirs had
  hidden part of it by spreading the waves, so alpha rises (Hainburg 1.10 to 1.23) and the KGE falls (0.77 to 0.72).
  The day-to-day variability now matches the observed on the Danube (Richards-Baker 0.066 against 0.075 at Hainburg).
- The remaining alpha excess is mostly seasonal (30-day means 1.27 at Hainburg, 1.43 at Schaerding, 1.39 at Amlach) and
  enters on the Inn, the Salzach and the Drau. The country model leaves out the seasonal storage there: the Alpine storage
  reservoirs that move summer melt into winter (Kaunertal, Zillertal, Kaprun, Malta and others) and the lakes (Chiemsee
  via the Alz, Traunsee, Attersee and the Salzkammergut lakes, the Bavarian lakes). Water bodies in the country model are
  the next step for the Danube; neither the routing nor a floodplain can supply seasonal storage.
- The median over 1993-2023 is 0.602 against 0.609 in round 3, the share above 0.5 rises from 65 to 68 %.
