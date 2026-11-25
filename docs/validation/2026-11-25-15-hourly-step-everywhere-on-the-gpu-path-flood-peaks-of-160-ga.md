# 2026-11-25: Hourly step everywhere on the GPU path: flood peaks of 162 gauges against eHYD instantaneous maxima

Branch `sim/gpu-core` (`docs/modules/gpu.md`). On the GPU path every unit runs the hourly step of
`docs/modules/subdaily.md` (hourly rain from the cascade, hourly infiltration excess, the local quick flow through the
hourly reservoir); the CPU path keeps it for the units up to 150 km2 of upstream area and the towns with storm-water
basins. Before, the peaks were checked on two Ybbs gauges.

### Method

`upstream-godot` example `flood_peaks`: the country package (`data/export/austria`, 1,216 units) played passively
from 1950 to 2019 on each path (`UPSTREAM_COMPUTE=gpu|cpu`), annual maxima 2006-2019 of the daily outflow and of the
season's highest hourly peak of the gauge units (a unit without the hourly step has its daily maximum as its peak).
Gauges: the validation table of the country runs (`data/processed/austria/validation-r8-final/validation.csv`, gauge
on its unit outlet, unit upstream area equal to the table's) with at least ten years of both eHYD series (monthly
maxima of the instantaneous discharge, daily means; CC BY 4.0) in 2006-2019: 162 gauges. Per gauge: mean annual
maxima and the median of the yearly ratios of the hourly (instantaneous) to the daily maximum. Nothing was tuned.
Outputs: `data/processed/gpu-core/peaks_gpu.csv`, `peaks_cpu.csv` (one row per gauge).

### Result by upstream area (medians over the gauges)

| Upstream area | Gauges | Peak / observed instantaneous: CPU path | GPU path | Daily max / observed daily: CPU | GPU | Peak-to-daily ratio: observed | CPU | GPU |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| up to 150 km2 | 19 | 3.67 | 3.67 | 1.29 | 1.29 | 1.69 | 5.29 | 5.79 |
| 150 to 1,000 km2 | 110 | 0.60 | 1.25 | 0.93 | 1.00 | 1.56 | 1.00 | 1.88 |
| 1,000 to 10,000 km2 | 33 | 0.64 | 0.69 | 0.80 | 0.84 | 1.26 | 1.00 | 1.01 |

Median absolute log error of the peak, `|ln(simulated / observed instantaneous)|` (gauge classes by gauge area):
up to 150 km2 1.29 on both paths; 150 to 1,000 km2 0.64 (CPU) and 0.43 (GPU path, closer at 67 of 107 gauges);
above 1,000 km2 0.44 and 0.35 (closer at all 34).

Examples of the middle class (mean annual maxima, m3/s):

| Gauge, upstream km2 | Observed instantaneous | Observed daily | CPU path peak | GPU path peak | Daily (GPU) | Observed ratio | GPU ratio |
|---|---:|---:|---:|---:|---:|---:|---:|
| Kolming (Schwemmbach), 152 | 7.8 | 6.2 | 44.3 | 201.3 | 46.6 | 1.09 | 4.10 |
| Mitterdorf an der Raab (Raab), 184 | 29.2 | 8.2 | 9.9 | 54.4 | 10.2 | 3.49 | 5.53 |
| Scharnitz (Isar), 204 | 50.3 | 32.1 | 95.3 | 436.6 | 97.3 | 1.41 | 4.57 |
| Bad Ischl (Ischl), 252 | 138.4 | 89.8 | 54.0 | 210.7 | 54.3 | 1.46 | 3.78 |
| Matzleinsdorf (Melk), 285 | 118.0 | 57.2 | 34.9 | 45.8 | 37.0 | 2.29 | 1.11 |
| Hansenhütte (Thörlbach), 324 | 36.5 | 23.3 | 37.7 | 127.5 | 37.9 | 1.60 | 3.31 |
| Obergäu (Lammer), 394 | 291.8 | 168.2 | 115.0 | 346.2 | 116.0 | 1.71 | 2.78 |
| Opponitz (Ybbs), 507 | 341.0 | 234.2 | 182.3 | 221.3 | 181.2 | 1.45 | 1.22 |
| Feldbach (Raab), 689 | 90.4 | 49.7 | 20.6 | 29.9 | 25.7 | 1.86 | 1.11 |
| Kennelbach (Bregenzerach), 824 | 577.3 | 363.1 | 236.5 | 416.5 | 236.5 | 1.56 | 1.73 |

### Reading

- **Medium catchments (150 to 1,000 km2)**: the daily model has no peak above the daily mean (ratio 1.00 against the
  observed 1.56) and gives 0.60 of the observed instantaneous maxima; with the hourly step the median peak is 1.25
  times the observed, the error of the peak falls from 0.64 to 0.43 (log) and 67 of 107 gauges come closer. The
  spread is large: units whose daily runoff is mostly quick flow overshoot (Kolming, Scharnitz, Bad Ischl: ratios 3.8
  to 4.6 against 1.1 to 1.5), larger units with slow flow stay below (Melk, Raab).
- **Small catchments (up to 150 km2)**: the same on both paths (both nest them) and too high on the country package:
  peaks 3.7 times the observed, ratio 5.3 to 5.8 against 1.7, and the daily maxima 1.3 times. On the two Ybbs gauges of
  the earlier check (Ybbs package, its own calibration) the ratio was within 7 and 16 % of the observed. The
  country's zone parameters (calibrated on daily flow of larger gauges) give small headwater units more quick flow,
  which the hourly reservoir with Kirpich's lag of 1 to 3 hours concentrates into one or two hours. This is a
  property of the sub-daily layer on the country package, not of the GPU path; the flash-flood messages and the
  flood record follow it on both paths.
- **Large rivers (above 1,000 km2)**: the hourly step adds little (ratio 1.01 against 1.26): the instantaneous peak of a
  large river is the flood wave of its upstream units, which the layer does not route by the hour
  (`docs/modules/subdaily.md`, limits).

### Consequences

The hourly step on every unit is the better default for the medium catchments, where most gauges and most towns are;
it needs, on both paths, a check of the quick flow of the small and steep units on the country package (the
Lyne-Hollick split of the local runoff and the lag) and an hourly routing of the upstream waves for large rivers. The
flood statistics of the player actions (annual maxima of the daily outflow) are fitted on the record of the same model
on each path (the GPU path's record is cached separately), so the damages and the statistics agree.
