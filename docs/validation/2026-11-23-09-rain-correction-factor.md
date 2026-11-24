# 2026-11-23: rain correction factor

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
