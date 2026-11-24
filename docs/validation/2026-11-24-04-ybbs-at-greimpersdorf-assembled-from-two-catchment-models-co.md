# 2026-11-24: Ybbs at Greimpersdorf assembled from two catchment models (country model, stage 2)

Test of the assembly mechanism of the country model (`docs/modules/country.md`): the Ybbs at Greimpersdorf
(HZB 207688) as one network joined from the catchment models `ybbs-opponitz` (23 units, 506.8 km2) and
`ybbs-greimpersdorf-below-opponitz` (19 units, 554.2 km2) at the Opponitz gauge, against the monolithic
`ybbs-greimpersdorf` model (38 units, 1061.0 km2; the same 1061.0 km2 in total). The connection replaces the
lower model's boundary inflow: the Opponitz outlet reach drains into the reach that received the boundary
water. Every unit keeps its member's land parameters, flow velocity, karst parameters and aquifer cell; no
aquifer links across the join (the members lie on different terrain grids). All runs through the same code
path (`upstream-cli assemble`, specs in `regions/austria/assembly/`), forcing packages of the catchments,
1950-2023, no water bodies, no recalibration. Outputs: `data/processed/austria/assembly/<variant>/simulated.csv`.

| Model at Greimpersdorf | Cal. KGE 1979-2000 | Val. KGE 2001-2023 | Val. NSE | Val. KGE(log) | Val. MAM7 sim/obs m3/s | Val. mean m3/s |
|---|---|---|---|---|---|---|
| Monolithic Greimpersdorf model | 0.854 | 0.886 | 0.772 | 0.881 | 9.06 / 9.65 | 30.82 |
| Assembled, both members with the Greimpersdorf parameters | 0.854 | 0.886 | 0.769 | 0.880 | 9.08 / 9.65 | 30.83 |
| Assembled, Opponitz member with its own calibrated parameters | 0.842 | 0.883 | 0.785 | 0.890 | 9.00 / 9.65 | 30.46 |
| Lower member alone with the observed Opponitz inflow | 0.886 | 0.893 | 0.909 | 0.966 | 9.11 / 9.65 | 29.54 |

Agreement of the daily series, 1979-2023:

| Assembled variant | against | r | NSE | means m3/s | largest daily difference m3/s |
|---|---|---|---|---|---|
| same parameters | monolithic | 0.9995 | 0.9990 | 31.27 / 31.26 | 14.5 |
| own Opponitz parameters | monolithic | 0.9960 | 0.9903 | 30.90 / 31.26 | 37.7 |
| own Opponitz parameters | same parameters | 0.9962 | 0.9902 | 30.90 / 31.27 | 30.3 |

Findings:

1. **The join itself changes almost nothing.** With one parameter set the assembled model reproduces the
   monolithic one to NSE 0.999 and the mean to 0.03 %; the scores agree to the third decimal (validation KGE
   0.886 both). The remaining daily differences (at most 14.5 m3/s, at flood peaks of several hundred) come from
   the different unit shapes of the two grids (42 against 38 units, forcing and karst shares averaged over other
   areas) and the missing aquifer links across the join.
2. **The donor parameters matter more than the partition.** Giving the upper member its own Opponitz
   calibration moves the series as much as the earlier lock-step run with the stored Opponitz output did
   (`boundary inflow` entry below: r 0.996, NSE 0.990): the mean falls by 1.2 % (the Opponitz set evaporates more),
   low flows and the log score improve slightly, the KGE falls by 0.003 to 0.012. Neither set is better at
   Greimpersdorf; the regionalisation of stage 3 has to live with differences of this size between donors.
3. The mechanism equals two basins run in lock step with a live boundary coupling exactly (test
   `assembled_equals_lock_step`, 500 days, members with different land, velocity, aquifer and karst parameters,
   agreement to 1e-9); the assembled balance closes with an aquifer link across members
   (`assembled_balance_closes`), and one member assembled alone is bit-identical to its own basin.
