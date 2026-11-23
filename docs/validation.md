# Validation log

Results of the simulation against observations, newest first. Scores are daily KGE and NSE
(Kling-Gupta and Nash-Sutcliffe efficiency, 1 = perfect). Calibration by DDS on 1963-1992,
validation on 1993-2023, unless stated. Gauge: Ybbs at Opponitz (eHYD HZB 207654,
506.9 km2).

## 2026-11-23: rain correction factor

Elevation bands, 3000 DDS runs, new parameter `rain_correction` (bounds 1.0 to 1.3):

| PET | Calibration KGE / NSE | Validation KGE / NSE | Rain / snow correction | Field capacity |
|---|---|---|---|---|
| Penman-Monteith | 0.82 / 0.64 | 0.79 / 0.61 | 1.12 / 1.35 | 262 mm |
| Hargreaves | 0.82 / 0.64 | 0.76 / 0.59 | 1.20 / 1.37 | 163 mm |

The parameters leave their bounds and become physically plausible (snow correction below
its maximum, field capacity 262 mm instead of the 50 mm minimum). The fit barely changes:
calibration KGE rises by 0.01, validation falls by 0.02 because simulated variability is
too high in 1993-2023 (alpha 1.13). Hargreaves needs a 20 % rain correction to offset its
higher PET; Penman-Monteith with 12 % is the more consistent pair. Long-term
Penman-Monteith run: P 1590 mm (uncorrected), ET 610 mm, Q sim 1240 mm, Q obs 1233 mm.

## 2026-11-23: Penman-Monteith, 1950 start, groundwater coupling

| Model | PET | Calibration KGE / NSE | Validation KGE / NSE |
|---|---|---|---|
| Elevation bands | Hargreaves | 0.81 / 0.62 | 0.80 / 0.62 |
| Elevation bands | Penman-Monteith | 0.81 / 0.63 | 0.80 / 0.62 |
| 5 km units, lower zone | Hargreaves | 0.84 / 0.68 | 0.82 / 0.71 |
| 5 km units, aquifer | Hargreaves | 0.84 / 0.68 | 0.82 / 0.70 |
| 1 km units, lower zone | Hargreaves | 0.85 / 0.70 | 0.83 / 0.72 |
| 1 km units, band parameters, not recalibrated | Hargreaves | 0.82 / 0.68 | 0.87 / 0.74 |

Findings:

- Penman-Monteith gives a long-term PET of 611 mm and actual evapotranspiration of 520 mm a
  year, plausible for the Austrian pre-Alps, but the fit does not improve over Hargreaves.
  The observed balance leaves only P - Q = 357 mm for evapotranspiration, so the
  calibration raises the snow correction to its upper bound (1.49) to add water. The more
  likely cause is gauge undercatch in SPARTACUS precipitation, which is not corrected.
  Next step: a rain correction factor alongside the snow correction.
- Field capacity and the baseflow storage coefficient sit at their bounds in all runs. The
  uniform aquifer does not change this; spatial aquifer properties (karst versus valley
  fill) are the next step.
- 1953-1960, forced by ERA5-Land scaled to SPARTACUS per band and month (Penman-Monteith
  parameters): KGE 0.68, NSE 0.57, runoff 13 % low (beta 0.87). 1961-1970 with SPARTACUS:
  KGE 0.81. The early campaign years are usable but less accurate.
- ERA5-Land scaled to SPARTACUS, independent check 1991-2020: precipitation bias -1 to
  -6 % per band, monthly correlation 0.93, daily 0.75; temperature bias below 0.3 K,
  daily correlation 0.98.
