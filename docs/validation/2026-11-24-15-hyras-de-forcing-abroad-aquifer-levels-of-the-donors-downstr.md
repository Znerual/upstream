# 2026-11-24: HYRAS-DE forcing abroad, aquifer levels of the donors, downstream velocity and recalibrated zones (country model)


Decisions of 2026-11-24 (round 2 of the country calibration): (1) DWD HYRAS-DE for the German units instead of scaled
ERA5-Land; (2) the aquifer level of a donor from its own calibration catchment, not from the units it serves; (3) a flow
velocity that grows with river size; then one recalibration of the zones (a third zone only if the Bavarian Alpine rim
stays too wet), with the calibration's missing aquifer links handled, and one country validation. Code and methods:
`docs/modules/country.md` (1.3, 1.4). Runs in `data/processed/austria/`: `validation-zones-merged` (round 1, the entry
"steady-state spin-up, twelve donors and parameter zones"), `validation-r2a` (aquifer), `validation-r2b` (+ velocity),
`validation-r2c` (+ HYRAS, zones of round 1), `validation-r2-final` (+ recalibrated zones), `validation-r2b-units` (the
served-units aquifer rule, comparison); zone runs in `zone-calibration/`, the round-1 runs in `zone-calibration-r1/`, the
Alpine trial in `zone-calibration-trials/`.

### 1. What changed

- **Bug found: units without lithology.** The GeoSphere map ends at the border; the per-unit pattern gave units without a
  mapped cell a log10 conductivity and porosity of 0, so every foreign unit had a conductivity about 10^5 times its set's
  level and a specific yield of 0.001 (the "very permeable map cells" that the steady solver of round 1 had to cope with
  were these units; a zone of foreign units had a specific yield of 0.001 whatever it calibrated). They now take their
  set's calibrated values. The spin-up's steady solves need 11 to 18 steps instead of 60 to 320.
- **Aquifer level of a donor (decision 2).** The level is the pattern mean over the donor's own gauge catchment; a unit's
  pattern value is held within the range of the 5 km block means of that catchment (the unit size of the donor
  calibrations). Without that range the Lafnitz set (crystalline catchment, table mean log10 K -7.68, calibrated -4.06)
  gave the Burgenland sediments (table -4 to -3) about 0.4 m/s and groundwater flowed between neighbouring valleys (Strem
  beta 12, Pinka 0.1).
- **Velocity (decision 3):** `v = v_set (A / A_ref)^0.1` above the set's reference area (Leopold and Maddock 1953).
- **HYRAS-DE (decision 1):** 288 units take HYRAS (precipitation, temperature, humidity, radiation), 153 remain on scaled
  ERA5-Land (441 before). Over the zone units HYRAS gives 883 mm a year against 956 mm of scaled ERA5-Land (-8 %); over
  the other German units (Alpine rim) 1,342 against 1,336 mm. Download 7.5 GB of cut-outs (`data/raw/dwd-hyras/`).
- **Zones:** conductivity bounded at 1e-4 m/s (the calibration part has no aquifer links across its edge).

### 2. Stages (twelve donors, zones of round 1 until the last row)

Median KGE over the gauges with 10 years or more (170 / 219); mean r of the Austrian Danube gauges (Achleiten, Aschach,
Melk, Kienstock, Hainburg) and of the Bavarian ones (Donauwoerth, Kelheim, Schwabelweis, Hofkirchen) in 1993-2023; KGE
1963-1992 / 1993-2023 (beta 1993-2023) of the named gauges.

| Run | Median | r Danube AT / BY | Isar at Munich | Krems at Imbach | Inn at Schaerding | Danube at Kienstock | Danube at Hainburg | Danube at Hofkirchen |
|---|---|---|---|---|---|---|---|---|
| round 1 | 0.651 / 0.618 | 0.77 / 0.89 | -0.43 / -0.05 (1.52) | 0.38 / 0.36 (0.51) | 0.59 / 0.67 (1.19) | 0.78 / 0.81 (1.07) | 0.70 / 0.69 (1.08) | 0.79 / 0.84 (0.91) |
| a: aquifer | 0.638 / 0.605 | 0.77 / 0.89 | -0.43 / -0.05 (1.54) | 0.40 / 0.38 (0.53) | 0.66 / 0.73 (1.04) | 0.79 / 0.81 (1.06) | 0.71 / 0.69 (1.07) | 0.80 / 0.84 (1.09) |
| b: + velocity | 0.639 / 0.606 | 0.85 / 0.90 | -0.45 / -0.07 (1.54) | 0.40 / 0.38 (0.53) | 0.66 / 0.75 (1.05) | 0.79 / 0.84 (1.06) | 0.78 / 0.79 (1.07) | 0.78 / 0.84 (1.09) |
| c: + HYRAS-DE | 0.631 / 0.599 | 0.86 / 0.93 | -0.22 / 0.07 (1.46) | 0.40 / 0.38 (0.53) | 0.58 / 0.67 (1.07) | 0.78 / 0.81 (1.07) | 0.77 / 0.77 (1.07) | 0.85 / 0.89 (1.05) |
| **final: + zones recalibrated** | **0.627 / 0.598** | **0.84 / 0.92** | -0.37 / -0.09 (1.75) | 0.40 / 0.38 (0.53) | 0.58 / 0.67 (1.08) | 0.78 / 0.81 (1.06) | 0.77 / 0.77 (1.07) | 0.87 / 0.90 (1.04) |
| b with the served-units aquifer rule | 0.649 / 0.609 | 0.85 / 0.90 | -0.45 / -0.07 (1.54) | 0.39 / 0.37 (0.52) | 0.66 / 0.75 (1.05) | 0.79 / 0.84 (1.06) | 0.78 / 0.79 (1.07) | 0.78 / 0.84 (1.09) |

Median KGE by region (same gauges), round 1 against final:

| Region | Period | n | round 1 | final | KGE > 0.5 round 1 / final |
|---|---|---|---|---|---|
| Burgenland | 1963-1992 | 8 | 0.58 | 0.16 | 62 / 38 % |
| Burgenland | 1993-2023 | 13 | 0.53 | 0.26 | 54 / 23 % |
| Carinthia | 1963-1992 | 20 | 0.65 | 0.65 | 75 / 75 % |
| Carinthia | 1993-2023 | 26 | 0.60 | 0.60 | 62 / 58 % |
| Lower Austria | 1963-1992 | 30 | 0.53 | 0.48 | 53 / 47 % |
| Lower Austria | 1993-2023 | 39 | 0.55 | 0.54 | 59 / 51 % |
| Upper Austria | 1963-1992 | 29 | 0.63 | 0.61 | 79 / 76 % |
| Upper Austria | 1993-2023 | 32 | 0.62 | 0.56 | 72 / 62 % |
| Salzburg | 1963-1992 | 13 | 0.66 | 0.66 | 85 / 85 % |
| Salzburg | 1993-2023 | 16 | 0.60 | 0.60 | 75 / 75 % |
| Styria | 1963-1992 | 29 | 0.73 | 0.73 | 90 / 83 % |
| Styria | 1993-2023 | 37 | 0.64 | 0.64 | 84 / 81 % |
| Tyrol | 1963-1992 | 26 | 0.56 | 0.59 | 54 / 54 % |
| Tyrol | 1993-2023 | 34 | 0.63 | 0.62 | 56 / 56 % |
| Vorarlberg | 1963-1992 | 4 | 0.76 | 0.78 | 100 / 100 % |
| Vorarlberg | 1993-2023 | 7 | 0.66 | 0.67 | 71 / 71 % |
| Danube (viadonau) | 1963-1992 | 5 | 0.77 | 0.77 | 100 / 100 % |
| Danube (viadonau) | 1993-2023 | 9 | 0.72 | 0.76 | 100 / 100 % |
| Bavaria (GKD) | 1963-1992 | 6 | 0.80 | 0.84 | 67 / 67 % |
| Bavaria (GKD) | 1993-2023 | 6 | 0.84 | 0.86 | 67 / 83 % |
| all (Austrian services) | 1963-1992 | 164 | 0.65 | 0.63 | 73 / 68 % |
| all (Austrian services) | 1993-2023 | 213 | 0.61 | 0.60 | 68 / 62 % |

The Danube and the returning rivers with the final model, KGE 1963-1992 / 1993-2023 (r, alpha, beta of 1993-2023): Danube at
Donauwoerth 0.84 / 0.84 (0.92, 0.99, 1.14), Kelheim 0.85 / 0.88 (0.91, 1.04, 1.06), Schwabelweis 0.93 / 0.90 (0.93, 0.96,
1.06), Hofkirchen 0.87 / 0.90 (0.91, 1.00, 1.04), Achleiten - / 0.73 (0.85, 1.21, 1.07), Aschach 0.62 / 0.70 (0.81, 1.21,
1.09), Melk 0.76 / 0.81 (0.87, 1.13, 1.07), Kienstock 0.78 / 0.81 (0.87, 1.12, 1.06), Hainburg 0.77 / 0.77 (0.81, 1.11,
1.07); Isar at Plattling 0.42 / 0.52; Thaya at Raabs 0.58 / 0.64, Moravian Thaya at Alberndorf 0.80 / 0.60, Thaya at
Hardegg 0.61 / 0.71, March at Hohenau 0.74 / 0.61, Angern 0.78 / 0.65.

### 3. Zones

Three DDS seeds each (3000 runs, `kge-logkge-mam7`, 1963-1992 / 1993-2023), the best calibration objective kept:

| Zone | Seeds 1 / 2 / 3 | Kept | Gauges, KGE calibration / validation | Selected values |
|---|---|---|---|---|
| bavarian-molasse (182 units) | 0.821 / 0.820 / 0.818 (round 1: 0.799) | 1 | Donauwoerth 0.84 / 0.84, Kelheim 0.85 / 0.88, Schwabelweis 0.93 / 0.90, Hofkirchen 0.87 / 0.90, Isar at Plattling 0.42 / 0.52 | rain correction 0.89, snow 1.50 (bound), field capacity 599 mm, velocity 1.04 m/s, log10 K -4.50, specific yield 0.033, thickness 178 m, drain time 999 days (bound) |
| north-east (114 units) | 0.769 / 0.730 / 0.757 (round 1: 0.813) | 1 | Raabs 0.60 / 0.65, Alberndorf 0.80 / 0.60, Hardegg 0.65 / 0.73, Hohenau 0.74 / 0.62 | rain correction 1.18, snow 1.45, field capacity 196 mm, velocity 0.45 m/s, log10 K -4.02 (bound), specific yield 0.125, thickness 120 m, drain time 35 days |
| bavarian-alps (trial, 24 units) | 0.676 / 0.672 / 0.671 | not adopted | Isar at Munich 0.30 / 0.53 (beta 1.45 / 1.37) | rain and snow correction 0.60 (both at the bound) |

- With HYRAS-DE the Bavarian zone needs no large precipitation cut any more (rain correction 0.89 against 0.72 on scaled
  ERA5-Land; the seeds trade the snow against the rain correction as before: 1.50 / 0.89, 0.65 / 1.02, 0.72 / 0.91).
- The north-east objective is lower than in round 1 (0.769 against 0.813). The round-1 zone ran with a specific yield of
  0.001 (the bug above), the neighbouring donors' aquifers changed (decision 2) and the velocity rule acts on the Thaya; the
  objective was helped by the bug, not by the zone.
- **Third zone not adopted.** With HYRAS-DE the Isar at Munich stayed 46 % too wet (stage c). A zone for the German units
  above 800 m, calibrated on that gauge, ended at the lower bound of both precipitation corrections (0.6) with the gauge
  still 37 to 45 % too wet, while the Danube at Donauwoerth, which collects the Alpine Iller and Lech, is unbiased with
  HYRAS. HYRAS is not corrected for undercatch, so a 40 % cut is not plausible: the excess is the gauge's (it measures the
  Isar channel in Munich, not the canals that carry part of the river through the city). Munich is worse in the final run
  (beta 1.75) because the recalibrated molasse zone takes the foreland units above Munich wetter (snow correction 1.50).

### 4. Findings

1. **The Danube's timing is fixed by the velocity rule**: mean r of the Austrian Danube 0.77 -> 0.85 (Hainburg r 0.70 ->
   0.82, KGE 0.69 -> 0.79), without retuning; the Bavarian Danube reaches 0.84 to 0.90 with HYRAS and the recalibrated zone.
   The flashiness it uncovers stays on the Austrian Danube (alpha 1.11 to 1.21 against 1.02 to 1.13 in round 1): the zones
   absorb it in Bavaria (alpha 0.96 to 1.04), but the Austrian donors were not recalibrated.
2. **The Krems at Imbach coupling was the unmapped-unit bug.** Under both aquifer rules, with the bug fixed, the Krems scores
   0.37 to 0.38 in 1993-2023 and no longer depends on the zones: the Czech units that the north-east zone took from the Kamp
   set had entered its mean with the false pattern value 0. The 0.56 of the round-1 twelve-donor run was that artefact.
3. **The decided aquifer rule costs Burgenland and parts of Lower Austria.** Even within the calibrated range, the donor
   catchment's level moves the Lafnitz set's units in Burgenland to higher conductivities than the served-units mean did, and
   groundwater flows between neighbouring valleys (Pinka at Oberwart 0.68 -> 0.12, beta 0.25; Strem 2.4; Rabnitz, Guens,
   Zoebernbach); the Deutsche Thaya (Kamp set) and the Schwechat (Greimpersdorf set) lose 0.26 to 0.31. With the bug fixed,
   the served-units rule (`--aquifer-level units`) keeps Burgenland at 0.59 / 0.52 and the median at 0.649 / 0.609 with no
   remaining zone coupling (zones take foreign units, which do not enter a donor's mean). The decided rule is the default;
   the comparison is for the user's decision.
4. **HYRAS at the border**: the Grosse Muehl (Vorderanger 0.73 -> 0.13, beta 0.97 -> 1.26) and the Brandenberger Ache (0.64
   -> 0.35) have German headwaters that now run on HYRAS with Austrian donor sets whose precipitation corrections were
   calibrated on SPARTACUS; HYRAS gives more water there than the scaled reanalysis did.
5. **Spin-up**: the country run and the game package converge in 9 cycles (last change 3.85 mm of 655 mm active storage,
   identical in both: the game now builds the same aquifer and velocities as the country run); the slow drain of the molasse
   zone (999 days) needs more cycles than before.

Open points: the choice of the aquifer rule (finding 3); recalibrating the Austrian donors against the faster large rivers
(finding 1) or giving the donor velocities of the large reaches a calibrated coefficient; the precipitation corrections of
donors on HYRAS units at the border (finding 4); the weather generator of the extended package.
