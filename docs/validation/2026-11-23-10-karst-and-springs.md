# 2026-11-23: karst and springs

5 km units with aquifer and karst. Karst share per unit from the GeoSphere Austria
geological base map 1:500,000 and `regions/austria/lithology_karst.csv`: the upper Ybbs is
98.9 % carbonate rock. Calibration on river discharge only (3000 DDS runs, 166 s); the two
karst springs inside the catchment (eHYD Reithbachquelle 395590, 1996-2022, and
Steinbachquelle 395608, 1999-2022) are an independent check. Spring series are compared
after dividing by their means, because the springs' catchment areas are unknown.

| Karst input | River cal. KGE | River val. KGE | Reithbach KGE (r) | Steinbach KGE (r) |
|---|---|---|---|---|
| Percolation only | 0.84 | 0.80 | 0.07 (0.42) | -0.08 (0.31) |
| All soil outflow (fast runoff, interflow, percolation) | 0.85 | 0.78 | 0.67 (0.75) | 0.71 (0.77) |

With percolation capped at a few mm per day the simulated springs were far too smooth
(variability ratio 0.17 to 0.27). Routing everything that leaves the soil into the karst,
as karst has hardly any surface runoff, fixes the spring dynamics without using spring
data in the calibration. Calibrated karst: conduit fraction 0.78, conduit time constant
1.0 day, matrix time constant 931 days (near the upper bound of 1000). Implied spring
catchments: 6 km2 (Reithbach) and 13 km2 (Steinbach).
