# 2026-11-24: served-units aquifer rule, donors recalibrated with the velocity rule, HYRAS matched to SPARTACUS (country model, round 3)


Round 3 of the country calibration; decisions of 2026-11-24 (coordinator, under the goal of predictions as accurate as
possible): (1) the served-units aquifer rule with the unmapped-unit bug fixed as the default, the own-catchment rule of
round 2 selectable; (2) the twelve Austrian donors recalibrated with the river-velocity rule in place, parallel DDS with a
fixed batch of 4, three seeds each, at most 8 threads, then the zones once and the country validation once; (3) HYRAS-DE
corrected to SPARTACUS along the border. Code and methods: `docs/modules/country.md` (1.3, 1.4). Runs in
`data/processed/austria/`: `validation-r2-final` (round 2), `validation-r3-match` (aquifer rule and border matching,
round-2 donors and zones), `validation-r3-donors` (new donors, zones' units on their donors), `validation-r3-hr` and
`validation-r3-pt` (new donors and zones calibrated on the first round-3 forcing; with and without HYRAS humidity and
radiation), `validation-r3-final`; donor runs in `donor-calibration/<catchment>/seed-<n>/` (`params-source.txt` names the
kept seed), zone runs in `zone-calibration/`, the superseded ones in `zone-calibration-r2/` and `zone-calibration-r3hr/`.

### 1. What changed

- **Aquifer rule** (decision 1): `--aquifer-level units` (default) moves every set's lithology pattern to its calibrated
  values by the mean over the units it serves; units without mapped lithology take the calibrated values and stay out of
  the mean. The own-catchment level of round 2 is `--aquifer-level catchment`. Reason: the Krems coupling it was meant to
  remove came from the false pattern value 0 of the unmapped units; with that bug fixed the served-units rule has no such
  coupling (zones take foreign units, which do not enter a donor's mean), and it does not carry calibrations made on
  crystalline rock into sediments (Burgenland 0.26 -> 0.53, Pinka at Oberwart 0.12 -> 0.69 in 1993-2023).
- **Velocity rule inside the donors** (decision 2): within a donor's own catchment the round-2 rule (reference = the gauge
  catchment) never acted, so a recalibration would not have seen it. The donors are now calibrated with the rule from a
  reference of 25 km2 (the 5 km units of the donor calibrations; `upstream-cli basin --velocity-reference-km2`, recorded
  as `velocity_reference_km2` in the parameter file), so the calibrated velocity and `v (A / 25 km2)^0.1` hold from the
  smallest reach to the Danube; the zones use 25 km2 as well. The country model reads the reference from each donor
  file, the game from the parameter files and `zones.csv`.
- **Border matching** (decision 3): HYRAS-DE and SPARTACUS never cover the same cells. The 33 units on the border (at
  least 10 % of their area in each) give daily means of both over 1961-1990; every HYRAS unit takes the monthly linear
  scaling (precipitation ratio, temperature shift) fitted on the pooled border units within 50 km
  (`climate::border_scaling`, `--gridded-2-match-km 50`). Mean precipitation factor 1.045 (0.88 to 1.15 per unit; SPARTACUS
  is wetter along most of the border), maximum temperature -0.49 C. In addition the German units take humidity,
  radiation and wind from ERA5-Land, as the Austrian units and the donor calibrations do
  (`second_gridded_humidity_radiation = false`).
- **Zone calibration rejects perennial snow.** The Bavarian zone of round 2 (kept seed: degree-day factor 0.04 at its
  bound, snow correction 1.50 at its bound) let snow pile up without limit in the foreland, about 370 mm a year in the
  units at 730 to 800 m: a water sink that the calibration used to fit the Danube's volume. Its spin-up converged in round
  2 only because the shrinking aquifer of the catchment rule offset the snow; with the served-units rule it did not
  converge in 40 cycles. A parameter set under which a zone unit keeps snow on 30 September in at least half of the
  calibration years is now rejected (`country_zone.rs`, `perennial_snow`). The round-2 scores of the Bavarian zone were
  partly bought with that sink.

### 2. Donors

Recalibrated with the layered soil, the velocity rule from 25 km2, each donor's objective and years (Greimpersdorf
1979-2000 / 2001-2023, the Oetztal 1500 runs with the glacier balance term and Hargreaves PET), DDS batch 4 on one thread
per seed, three seeds, the best calibration objective kept. Round 1: the files of the entry "layered soil and new donors"
(and the Bregenzerach of round 1).

| Donor | Objective seeds 1 / 2 / 3 | Kept | Cal. KGE / NSE / NSE(log) | Val. KGE / NSE / NSE(log) | Val. MAM7 sim/obs m3/s | Round 1 cal. / val. KGE | Velocity at 25 km2, m/s |
|---|---|---|---|---|---|---|---|
| bregenzerach-au | 0.9284 / 0.9170 / 0.9292 | 3 | 0.886 / 0.772 / 0.810 | 0.850 / 0.698 / 0.760 | 1.25 / 1.30 | 0.889 / 0.860 | 0.16 |
| goellersbach-obermallebarn | 0.7797 / 0.7697 / 0.7404 | 1 | 0.646 / 0.273 / 0.353 | 0.607 / 0.195 / 0.316 | 0.20 / 0.18 | 0.609 / 0.569 | 0.60 |
| grosse-rodl-rottenegg | 0.8776 / 0.8778 / 0.8837 | 3 | 0.790 / 0.589 / 0.726 | 0.598 / 0.497 / 0.705 | 0.86 / 0.87 | 0.796 / 0.623 | 0.31 |
| gurk-gnesau | 0.9081 / 0.8962 / 0.9069 | 1 | 0.845 / 0.690 / 0.766 | 0.811 / 0.634 / 0.645 | 1.31 / 1.10 | 0.867 / 0.834 | 0.19 |
| kainach-voitsberg | 0.8426 / 0.8406 / 0.8446 | 3 | 0.729 / 0.504 / 0.608 | 0.774 / 0.550 / 0.627 | 0.80 / 0.86 | 0.738 / 0.778 | 0.17 |
| kamp-zwettl | 0.8712 / 0.8767 / 0.8832 | 3 | 0.814 / 0.623 / 0.669 | 0.718 / 0.706 / 0.680 | 1.36 / 1.44 | 0.815 / 0.796 | 0.58 |
| lafnitz-rohrbach | 0.8524 / 0.8353 / 0.8580 | 3 | 0.755 / 0.510 / 0.632 | 0.672 / 0.387 / 0.531 | 1.21 / 1.22 | 0.763 / 0.666 | 0.64 |
| liesing-kammern | 0.9098 / 0.8790 / 0.9110 | 3 | 0.849 / 0.695 / 0.769 | 0.670 / 0.305 / 0.584 | 2.85 / 2.69 | 0.859 / 0.675 | 0.16 |
| oetztaler-ache-tumpen | 0.9007 / 0.9232 / 0.9121 | 2 | 0.907 / 0.858 / 0.900 | 0.893 / 0.835 / 0.909 | 4.52 / 3.78 | 0.926 / 0.902 | 0.26 |
| traun-steeg | 0.9403 / 0.9382 / 0.9397 | 1 | 0.903 / 0.815 / 0.837 | 0.885 / 0.778 / 0.814 | 6.56 / 7.22 | 0.906 / 0.881 | 0.37 |
| ybbs-greimpersdorf | 0.9098 / 0.8972 / 0.9017 | 1 | 0.854 / 0.720 / 0.751 | 0.873 / 0.749 / 0.718 | 8.91 / 9.65 | 0.853 / 0.882 | 1.91 |
| ybbs-opponitz | 0.8912 / 0.8868 / 0.8854 | 1 | 0.818 / 0.694 / 0.711 | 0.854 / 0.722 / 0.673 | 5.15 / 6.03 | 0.816 / 0.770 | 2.97 |

The donors fit their own gauges about as well as in round 1 (calibration KGE within 0.02 except Gurk -0.02, Oetztal
-0.02 and Goellersbach +0.04; validation better at Opponitz, 0.854 against 0.770, and Goellersbach, worse at the Kamp,
0.718 against 0.796, where the seed with the best calibration objective is the weakest of three in validation, 0.789 /
0.698 / 0.718). The Greimpersdorf set ends at the upper conductivity bound (log10 K -2.0, 49 m), which under the
served-units pattern gives its gravel units conductivities near 1 m/s: the steady start then stops at 400 steps with a
storage error of about 1 mm (76 mm before the zones were recalibrated), and the spin-up cycles remove the rest.

### 3. Zones

Recalibrated on the final round-3 forcing with the recalibrated donors around them (DDS batch 4, one thread per seed,
three seeds, perennial snow rejected; no selected or other seed has a zone unit with perennial snow):

| Zone | Objective seeds 1 / 2 / 3 | Kept | Round 2 |
|---|---|---|---|
| bavarian-molasse | 0.786 / 0.783 / 0.784 | 1 | 0.821 (with the snow sink) |
| north-east | 0.780 / 0.746 / 0.772 | 1 | 0.769 |

### 4. Country model

Median KGE over the gauges with 10 years or more (170 / 219), mean r of the Austrian and Bavarian Danube gauges in
1993-2023, KGE 1963-1992 / 1993-2023 (beta 1993-2023):

| Run | Median | r Danube AT / BY | Isar at Munich | Krems at Imbach | Inn at Schaerding | Danube at Kienstock | Danube at Hainburg | Danube at Hofkirchen |
|---|---|---|---|---|---|---|---|---|
| round 2 | 0.627 / 0.598 | 0.84 / 0.92 | -0.37 / -0.09 (1.75) | 0.40 / 0.38 (0.53) | 0.58 / 0.67 (1.08) | 0.78 / 0.81 (1.06) | 0.77 / 0.77 (1.07) | 0.87 / 0.90 (1.04) |
| aquifer rule and border matching | 0.644 / 0.603 | 0.84 / 0.91 | -0.58 / -0.25 (1.77) | 0.39 / 0.37 (0.52) | 0.54 / 0.65 (1.09) | 0.75 / 0.79 (1.08) | 0.74 / 0.75 (1.09) | 0.81 / 0.85 (1.09) |
| + new donors (zones' units on donors) | 0.621 / 0.571 | 0.79 / 0.83 | -0.97 / -0.64 (2.09) | -0.29 / -0.13 (0.20) | 0.53 / 0.65 (1.10) | 0.62 / 0.65 (1.16) | 0.63 / 0.65 (1.16) | 0.29 / 0.34 (1.33) |
| **round 3 (+ zones)** | **0.644 / 0.608** | **0.82 / 0.89** | -0.50 / -0.19 (1.72) | -0.24 / -0.12 (0.21) | 0.55 / 0.66 (1.09) | 0.75 / 0.79 (1.06) | 0.76 / 0.77 (1.07) | 0.82 / 0.86 (1.06) |

| Region (same gauges) | Period | n | round 2 | round 3 | KGE > 0.5 round 2 / 3 |
|---|---|---|---|---|---|
| Burgenland | 1963-1992 | 8 | 0.16 | 0.57 | 38 / 62 % |
| Burgenland | 1993-2023 | 13 | 0.26 | 0.47 | 23 / 38 % |
| Carinthia | 1963-1992 | 20 | 0.65 | 0.64 | 75 / 65 % |
| Carinthia | 1993-2023 | 26 | 0.60 | 0.63 | 58 / 65 % |
| Lower Austria | 1963-1992 | 30 | 0.48 | 0.49 | 47 / 47 % |
| Lower Austria | 1993-2023 | 39 | 0.54 | 0.50 | 51 / 51 % |
| Upper Austria | 1963-1992 | 29 | 0.61 | 0.61 | 76 / 79 % |
| Upper Austria | 1993-2023 | 32 | 0.56 | 0.56 | 62 / 66 % |
| Salzburg | 1963-1992 | 13 | 0.66 | 0.67 | 85 / 77 % |
| Salzburg | 1993-2023 | 16 | 0.60 | 0.61 | 75 / 75 % |
| Styria | 1963-1992 | 29 | 0.73 | 0.72 | 83 / 83 % |
| Styria | 1993-2023 | 37 | 0.64 | 0.61 | 81 / 84 % |
| Tyrol | 1963-1992 | 26 | 0.59 | 0.52 | 54 / 50 % |
| Tyrol | 1993-2023 | 34 | 0.62 | 0.62 | 56 / 56 % |
| Vorarlberg | 1963-1992 | 4 | 0.78 | 0.77 | 100 / 100 % |
| Vorarlberg | 1993-2023 | 7 | 0.67 | 0.64 | 71 / 71 % |
| Danube (viadonau) | 1963-1992 | 5 | 0.77 | 0.75 | 100 / 100 % |
| Danube (viadonau) | 1993-2023 | 9 | 0.76 | 0.77 | 100 / 100 % |
| Bavaria (GKD) | 1963-1992 | 6 | 0.84 | 0.79 | 67 / 67 % |
| Bavaria (GKD) | 1993-2023 | 6 | 0.86 | 0.82 | 83 / 67 % |
| all (Austrian services) | 1963-1992 | 164 | 0.63 | 0.64 | 68 / 68 % |
| all (Austrian services) | 1993-2023 | 213 | 0.60 | 0.59 | 62 / 65 % |

Selected gauges, round 2 -> round 3, KGE 1963-1992 / 1993-2023 (beta 1993-2023): Danube at Achleiten - / 0.73 -> - / 0.70,
Aschach 0.62 / 0.70 -> 0.58 / 0.67, Melk 0.76 / 0.81 -> 0.74 / 0.79, Donauwoerth 0.84 / 0.84 -> 0.82 / 0.82, Kelheim 0.85 /
0.88 -> 0.77 / 0.82, Schwabelweis 0.93 / 0.90 -> 0.90 / 0.87; Isar at Plattling 0.42 / 0.52 -> 0.32 / 0.44; Thaya at Raabs
0.58 / 0.64 -> 0.50 / 0.53 (0.77), Moravian Thaya at Alberndorf 0.80 / 0.60 -> 0.89 / 0.65, Thaya at Hardegg 0.61 / 0.71 ->
0.55 / 0.62 (0.80), March at Hohenau 0.74 / 0.61 -> 0.83 / 0.69; Grosse Muehl at Vorderanger 0.37 / 0.13 -> 0.47 / 0.29
(1.20; round 1 on scaled ERA5-Land 0.72 / 0.73), at Furtmuehle 0.61 / 0.44 -> 0.67 / 0.52; Brandenberger Ache 0.21 / 0.35 ->
0.18 / 0.29 (1.35; round 1 0.42 / 0.64); Pinka at Oberwart 0.11 / 0.12 -> 0.70 / 0.68.

### 5. Findings

1. **The served-units rule restores Burgenland** (0.16 / 0.26 -> 0.57 / 0.47; Pinka at Oberwart 0.12 -> 0.68) without the
   coupling it was once blamed for, and lifts the median to 0.644 / 0.608 (round 2: 0.627 / 0.598).
2. **Recalibrating the donors with the velocity rule does not tame the Danube's flashiness.** Alpha of the Austrian Danube
   stays at 1.10 to 1.23 and the mean r falls slightly (0.84 -> 0.82): the donors' own gauges are small catchments that
   barely feel the rule, and the new sets move the country's gauges both ways (better at the Gurk, Piesting, Traisen and
   the Opponitz region; worse at the Ziller, the Moell, the Krems and the Deutsche Thaya). The Kamp set kept by the rule
   (best calibration objective, weakest validation of its three seeds) dries the Krems (beta 0.21) and the Austrian Thaya
   (Raabs 0.64 -> 0.53). Without the zones the new donors are clearly worse in Bavaria (Hofkirchen 0.34): the Bavarian
   units on donors need the zone.
3. **The Bavarian zone without its snow sink** fits the Danube slightly less well than in round 2 (Kelheim 0.88 -> 0.82,
   Hofkirchen 0.90 -> 0.86), which is the honest value: round 2's fit used snow that never melted in the foreland.
4. **The border matching recovers the Grosse Muehl only partly** (Vorderanger 0.13 -> 0.29, Furtmuehle 0.44 -> 0.52) and not
   the Brandenberger Ache (0.35 -> 0.29). The pooled monthly scaling is close to 1 there (0.95 and 1.01: the border as a
   whole is not drier in HYRAS), taking HYRAS humidity and radiation out changes little (Vorderanger 0.24 -> 0.29), and the
   remaining error is HYRAS precipitation over these single German headwater units, 20 to 35 % above what the Austrian
   donor sets expect and flashier (alpha 1.6). A local or quantile mapping would need a common reference these units lack.
5. **Spin-up:** the country run converges in 4 cycles (last change 0.12 mm); the steady start stops at 400 steps with a
   storage error of 1.3 mm because the Greimpersdorf set, at its upper conductivity bound, gives gravel units about 1 m/s.

Open points: the donor rule of keeping the best calibration objective (the Kamp); the Greimpersdorf set at its conductivity
bound; HYRAS precipitation over the German headwaters of Austrian rivers; the flashiness of the Austrian Danube (alpha
1.1 to 1.2), which the donors' small catchments cannot calibrate; the Isar at Munich (gauge in the city's canals); the
weather generator of the country package.
