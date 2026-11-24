# 2026-11-23: MODFLOW 6 valley aquifer against eHYD groundwater wells (Ybbs, Greimpersdorf)

Set-up: `upstream-cli modflow data/processed/ybbs-greimpersdorf validate` (docs/modules/modflow.md).
Basin model as calibrated for the 200-unit network (aquifer, karst, Penman-Monteith, 1950-2023); valley
grid 100 m, 7660 active cells (76.6 km2), 935 river cells, from the DEM alone; MODFLOW 6.8.2 run year by
year in monthly stress periods from the basin's recharge and river discharge. Wells: 14 of the 18 eHYD
wells within 3 km of the catchment fall inside the grid (Ybbs valley aquifer near Amstetten, Url valley);
monthly means from 1980. Calibration of 5 valley parameters (conductivity, specific yield, recharge
factor, edge-drain and riverbed conductance), 40 DDS evaluations in 685 s, objective (mean of anomaly
correlation, minus half |ln amplitude ratio|, minus 0.01 per m level bias) -0.398 to -0.031 on 1980-2000.
Skill = anomalies from the mean seasonal cycle, mean over the 14 wells:

| Source | r 1980-2000 | r 2001-2023 | mean abs ln(amplitude ratio) 1980-2000 / 2001-2023 | mean abs level bias, m |
|---|---|---|---|---|
| Fast unit aquifer (basin model) | 0.45 | 0.42 | 2.29 / 1.95 | 12.1 |
| MODFLOW 6 valley model | 0.45 | 0.41 | 0.82 / 1.08 | 8.2 / 8.0 |
| Fast aquifer after yearly MODFLOW correction | 0.28 | 0.23 | 1.86 / 1.09 | 12.2 |

Findings: the fast aquifer reproduces the timing of the head anomalies at some wells (r 0.5-0.8 near
the Schindau and Mauer wells) but its amplitude is about 10 times too small (a unit-wide mean head).
MODFLOW has realistic amplitudes (ratio near 1 at the best wells, e.g. Mauer Bl 364: r 0.67, ratio 0.30
to 0.38 of range) but no better anomaly correlation: r about 0.4 in validation, with large errors at the
wells with very damped observed heads (Kematen, Schoenbichl) where the model overshoots. Levels are
uncalibrated (bias 8 m is the mean absolute offset). The yearly correction improves the amplitude of the
fast aquifer but lowers its correlation (0.42 to 0.23): the corrections are applied as yearly steps and
transfer the valley model's anomaly only weighted by the valley share; this scheme needs rework before it
is used in the game. Gauge discharge KGE (1980-2023) is unchanged by the correction (0.876 both).

Reference checks (cargo test): Dupuit mound against the analytical solution, MODFLOW and fast aquifer
within 2 to 3 %; Theis drawdown within 3 % at 600 to 1600 m; budget closure and year chaining equal to one
long run to 1e-3 m; MODFLOW listing budget error below 0.01 % in all runs.

Runtimes (one core, 7660 cells): MODFLOW year by year with 2 steps per month, median 0.96 s per simulated
year (max 1.39 s, including writing and reading files), 47 years 46.5 s; the coupled pass adds the
basin run; basin run 0.1 s for 74 years; calibration evaluation about 17 s for 24 years. This fits the
background slot (a year of four seasons takes a player far longer).
