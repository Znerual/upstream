# 2026-11-23: Oetztaler Ache at Tumpen with glaciers and a glacier balance objective (superseded: forcing bug, see above)

Catchment 893 km2 (30 units of 200 m grid, SPARTACUS forcing 1961-2023, aquifer with karst), RGI 7.0
glaciers (degree-day glacier model, `--glacier-model degree-day`), Vernagtferner annual balance 1965-2014
as the balance series, 3000 DDS runs (seed 1), calibration 1963-1992, validation 1993-2023. Objective
base `kge-logkge-mam7` in all rows; the suffix `-balance` adds the glacier term (docs/modules/snow-glacier.md,
"Calibration with glaciers"). Runs on one seed: differences of a few hundredths are within the
spread between seeds and are not claimed.

| Set-up | Cal. KGE | Val. KGE | Val. NSE | Val. NSE(log) | Jul-Sep cal. KGE | Jul-Sep val. KGE | Jul-Sep val. NSE | MAM7 cal. | MAM7 val. | Balance cal. | Balance val. |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| No glaciers | 0.906 | 0.881 | 0.772 | 0.819 | 0.749 | 0.628 | 0.180 | 3.35 | 1.74 | n/a | n/a |
| Glaciers, no balance term | 0.949 | 0.888 | 0.878 | 0.829 | 0.863 | 0.789 | 0.592 | 3.35 | 1.61 | -868 | -894 |
| Glaciers, balance term (final) | 0.942 | 0.928 | 0.864 | 0.870 | 0.849 | 0.788 | 0.571 | 3.35 | 2.12 | -149 | -182 |
| Glaciers, balance term, snow factor of the land column | 0.876 | 0.875 | 0.752 | 0.899 | 0.731 | 0.619 | 0.197 | 3.35 | 3.52 | -149 | -74 |

MAM7 in m3/s (observed 3.35 in calibration, 3.78 in validation); balance in mm w.e. per year (observed
-149 in calibration, -671 in validation).

Findings.
- Glaciers lift the summer discharge most: July-September validation KGE 0.63 to 0.79 and NSE 0.18 to
  0.57. The all-year KGE gain is small. The comparison is influenced by parameters of the no-glacier
  run that sit at bounds (snow and rain correction), which compensate for the missing glacier water.
- Without the balance term the fit to discharge hides a wrong glacier: -868 mm w.e. per year against
  -149 observed. With it the calibration-period balance is matched and the discharge skill is the same.
- The snow degree-day factor of its own (commit 9181a21) is justified: with the land column's factor
  the July-September validation KGE falls from 0.79 to 0.62 and the validation NSE from 0.86 to 0.75.
- Limits. Validation balance is -182 against -671 mm w.e.: the model does not reproduce the stronger
  mass loss after 1993. Validation MAM7 is still 44 % low (2.12 against 3.78 m3/s) while the
  calibration value is matched. Parameters at a bound in the final run: `ice_degree_day_factor` at its
  lower bound 3.0 (equal to the snow factor 3.09, physically ice should melt faster: published
  ice factors are 5 to 10, Hock 2003), `rain_correction` at its upper bound 1.3, `lp_ratio` at 1,
  `k0` at 2, `field_capacity` and `percolation` at lower bounds. So the discharge and balance are
  fitted partly through compensation by the precipitation correction; the ice melt factor is not
  identified by these data. Without the balance term `glacier_snow_degree_day_factor` (5.98 of 6) and
  `glacier_precip_gradient` (0.001 of 0.001) sit at their upper bounds, the previous 1500-run
  result (snow factor 5.84, gradient 0.0010) was the same.
