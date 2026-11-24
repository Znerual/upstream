# 2026-11-23: second catchment (Ybbs at Greimpersdorf) and snow models

Ybbs at Greimpersdorf (eHYD 207688, 1117 km2), built from
`regions/austria/catchments/ybbs-greimpersdorf.toml` with `pipeline/build_region.py`:
5 km units, aquifer, karst (65.6 % carbonate by area), Penman-Monteith forcing package from
1950, objective KGE + KGE(log), 3000 DDS runs (200 s). The record starts in 1977.

| Period | KGE | NSE | NSE(log) | KGE(log) |
|---|---|---|---|---|
| Calibration 1979-2000 | 0.86 | 0.75 | 0.78 | 0.89 |
| Validation 2001-2023 | 0.89 | 0.78 | 0.76 | 0.87 |

Springs (independent): Reithbachquelle 0.65, Steinbachquelle 0.69 (normalised KGE). The
set-up carries over from the karst headwater to the larger mixed catchment without changes
to the code.

Snow layer on Opponitz, published Pellicciotti et al. (2005) constants (hourly values
converted to daily, snow parameters not calibrated), land and karst parameters
recalibrated: validation KGE 0.82, NSE 0.68, NSE(log) 0.65; worse than the calibrated
degree-day snow (0.84 / 0.72 / 0.71). The radiation-aware models need their melt factors
calibrated for daily steps before they can replace the degree-day routine.
