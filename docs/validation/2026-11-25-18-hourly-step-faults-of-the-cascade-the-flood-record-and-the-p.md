# 2026-11-25: Hourly step: faults of the cascade, the flood record and the peaks; calibration with the hourly step


Branch `sim/flood-hourly` (`docs/modules/subdaily.md`, `gpu.md`, `calibration.md`).

### 1. Gamma sampler of the rain cascade

`rain_cascade::Rng::gamma` and `cascade.wgsl` accepted with `- d ln v`; Marsaglia and Tsang (2000) have `+ d ln v`.
Fixed on both paths; the GPU and CPU still draw identical hours (`cascade_on_the_gpu_draws_the_cpu_hours`); new test
on the mean and variance of the draws. `rain cascade-check`, 20 realisations, mean relative error:

| Stations | Wettest-hour share | Wet hours | Annual maximum hour | p99 of wet hours |
|---|---:|---:|---:|---:|
| Held out, before / after | +1.4 / +3.6 % | +10.8 / +9.7 % | +12.8 / +15.1 % | +5.0 / +7.4 % |
| Fitting, before / after | +0.5 / +3.1 % | +10.3 / +9.2 % | +20.0 / +22.8 % | +9.0 / +12.8 % |

### 2. Shipped flood record

A fresh CPU-path computation with the code of main `a53d1ac` equals `data/export/austria/cache/flood_record.bin` bit
for bit (same key), also after `auto` fell back from the GPU to the CPU path; two GPU-path computations agree bit for
bit. Causes of differing seasons: (a) `export_flood_cache` followed the machine's setting; with a graphics card `auto`
computed the GPU record into the user cache and shipped nothing (exit 1), while the game on the GPU path plays its own
model; (b) the key missed the region tables read before the record (`actions.toml` shapes the warm-up). Fixed: the
exporter forces the CPU path; the key includes the SHA-256 of `regions/common` and `regions/<region>`
(`flood_cache::tables_fingerprint`). Since every unit is nested on both paths (section 4) the paths run one model.

### 3. Flash floods and small-catchment peaks

Opponitz showed about 11 flash floods a season, some after 0.0 to 0.1 mm of rain: the whole day's Lyne-Hollick quick
flow (recession of earlier days and snowmelt included) followed the rain hours. Now only the rise over the carried
recession, at most the day's precipitation, follows them; a flash flood needs at least 2 mm in the wettest hour and the
peak not before it. The 3.7-fold peaks of the small units came from routing the daily model's quick flow through
Kirpich's lag of 1 to 3 hours, while the daily model releases it from the upper zone with `k0` (1.5 to 2 days for most
donors): the hourly reservoir now has lag + 24 k0 hours.

`flood_peaks`, country package, CPU path, 2006-2019 (medians; peak / eHYD instantaneous, |ln error|):

| Upstream area | Gauges | Before | Rain-made quick flow only | + k0 in the lag | Every unit nested |
|---|---:|---:|---:|---:|---:|
| up to 150 km2 | 19 | 3.67, 1.29 | 3.12, 1.10 | 0.89, 0.56 | 0.89 |
| 150 to 1,000 km2 | 110 | 0.60, 0.64 | 0.60, 0.64 | 0.60, 0.64 | 0.68 |
| 1,000 to 10,000 km2 | 33 | 0.64, 0.44 | 0.64, 0.44 | 0.64, 0.44 | 0.68 |

The peak-to-daily ratio of the small units is now 1.13 (observed 1.69); on the Ybbs package (hourly set) Ois 1.03 and
Kleine Ybbs 1.06 against 1.62 and 1.92. The fast surface runoff needs its own short reservoir (open point).

### 4. Calibration with the hourly step

Every unit is nested on both paths (country, CPU path, 1950-2019: 318 s against 317 s). Stored sets scored on the
hourly model (country validation, all gauges with ten years): median KGE 1963-1992 0.665 -> 0.651, 1993-2023 0.631 ->
0.601; Danube at Hainburg 0.783 / 0.807 -> 0.770 / 0.809. Recalibrated (three seeds, batch 4; KGE calibration /
validation half):

| Set | Daily set, daily model | Daily set, hourly model | Hourly set (best objective) |
|---|---|---|---|
| Opponitz package | 0.811 / 0.729 | 0.789 / 0.727 | 0.824 / 0.858 (adopted) |
| Greimpersdorf package | 0.853 / 0.882 | 0.840 / 0.862 | 0.843 / 0.869 (adopted) |
| Donor Traun | 0.899 / 0.884 | 0.895 / 0.882 | 0.909 / 0.884 |
| Donor Kamp | 0.791 / 0.789 | 0.761 / 0.749 | 0.800 / 0.832 |
| Donor Kainach | 0.729 / 0.774 | 0.691 / 0.671 | 0.742 / 0.758 |
| Donor Grosse Rodl | 0.790 / 0.598 | 0.766 / 0.524 | 0.796 / 0.680 |
| Donor Gurk | 0.851 / 0.811 | 0.829 / 0.748 | 0.853 / 0.801 |
| Donor Lafnitz | 0.755 / 0.671 | 0.695 / 0.574 | 0.723 / 0.597 |
| Donor Liesing | 0.849 / 0.670 | 0.826 / 0.651 | 0.839 / 0.651 |
| Donor Bregenzerach | 0.882 / 0.846 | 0.879 / 0.836 | 0.884 / 0.845 |
| Donor Goellersbach | 0.646 / 0.607 | -1.605 / -3.093 | 0.539 / 0.095 |

The donor and north-east zone sets are stored as candidates (`params/*/hourly/`); the Bavarian zone, the seed choice,
the regionalisation, the country validation and the country package are still to run (open). Goellersbach (Weinviertel
loess) cannot be fitted with the hourly infiltration excess within the present bounds.
