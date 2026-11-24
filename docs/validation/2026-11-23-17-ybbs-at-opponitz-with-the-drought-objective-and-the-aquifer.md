# 2026-11-23: Ybbs at Opponitz with the drought objective and the aquifer table

Rebuilt and recalibrated with `pipeline/build_region.py --steps calibrate,display` (5 km
units, aquifer with lithology pattern, karst, Penman-Monteith from 1950, degree-day snow,
objective KGE + KGE(log) + MAM7, 3000 DDS runs):

| Period | KGE | NSE | NSE(log) | MAM7 sim/obs |
|---|---|---|---|---|
| Calibration 1963-1992 | 0.823 | 0.70 | 0.71 | 5.60 / 5.60 |
| Validation 1993-2023 | 0.852 | 0.73 | 0.70 | 6.09 / 6.03 |

Best validation so far for this gauge (before 0.839); drought low flows within 1 %.
Springs 0.69 and 0.67. The game package in data/export/ybbs-opponitz uses these
parameters.
