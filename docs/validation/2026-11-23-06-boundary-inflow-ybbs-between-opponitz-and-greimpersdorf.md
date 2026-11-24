# 2026-11-23: boundary inflow, Ybbs between Opponitz and Greimpersdorf

Catchment `ybbs-greimpersdorf-below-opponitz`: the Greimpersdorf network cut at the Opponitz gauge
(HZB 207654, snapped to 506.8 km2 against 506.9 published; 554.2 km2 remain, 19 units, the full
model snaps Greimpersdorf to 1061.0 km2 against 1116.6 published), parameters of the full
Greimpersdorf model taken unchanged (`params-basin-karst.txt`, no recalibration). The Opponitz
flow enters the unit below the gauge. Opponitz has 364 gap days (1950-2023), filled with the
day-of-year mean. Scores at Greimpersdorf:

| Model | Cal. KGE 1979-2000 | Val. KGE 2001-2023 | Val. NSE | MAM7 sim/obs (val.) |
|---|---|---|---|---|
| Full model (Greimpersdorf, 3000 DDS) | 0.862 | 0.893 | 0.784 | |
| Cut at Opponitz, observed gauge as boundary inflow | 0.886 | 0.893 | 0.909 | 9.11/9.65 |
| Cut at Opponitz, boundary = simulated Opponitz run (`ybbs-opponitz`) | 0.842 | 0.882 | 0.785 | 8.99/9.65 |
| Cut, constant 8.5 m3/s scenario | 0.264 | 0.258 | 0.356 | 11.0/9.65 |
| Cut, observed inflow times border factor 0.5 | 0.497 | 0.489 | 0.680 | 5.90/9.65 |
| Cut, no inflow | 0.088 | 0.075 | 0.138 | 2.50/9.65 |

Findings: the observed gauge as boundary inflow reproduces the Greimpersdorf record as well as
the full model (validation KGE 0.893 both, NSE 0.909 against 0.784 because the Opponitz flood
peaks are given, not simulated). With the simulated neighbour outflow the cut model equals the full
model: the series 1979-2023 correlate at r = 0.996 (NSE of the cut model against the full model
0.990, means 30.9 and 31.3 m3/s), the remaining difference comes from the groundwater links that
the cut removes and from the snapped area. The observed inflow lowers the mean outflow by 4 %
against the observation (29.7 against 30.95 m3/s): the DEM catchment is 5 % too small. Halving
the border flow (the society module's `border_flow_factor`) lowers the mean outflow by the
corresponding share of the inflow. Lock-step coupling of two basins gives the combined basin's
outflow exactly (unit test). Boundary water is part of the balance (test `boundary_water_enters_the_balance`).
