# 2026-11-23: GLHYMPS 2.0 as aquifer source (Ybbs at Greimpersdorf)

Same set-up as the drought fix below, but the spatial aquifer pattern comes from GLHYMPS 2.0
(permeability converted to conductivity per cell, porosity as specific-yield pattern;
`--aquifer-raster`) instead of the Austrian lithology table; 3000 DDS runs:

| Aquifer source | Cal. KGE | Val. KGE | Val. NSE | Val. NSE(log) | MAM7 val. sim/obs |
|---|---|---|---|---|---|
| Lithology table (Austria) | 0.854 | 0.887 | 0.77 | 0.76 | 9.05 / 9.65 |
| GLHYMPS 2.0 (global) | 0.853 | 0.887 | 0.77 | 0.76 | 8.89 / 9.65 |

The global dataset is as good as the regional table here, so regions without a national
geology table can start from GLHYMPS (`aquifer = "glhymps"` in the country file).
