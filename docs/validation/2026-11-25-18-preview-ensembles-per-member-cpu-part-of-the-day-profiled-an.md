# 2026-11-25: Preview ensembles: per-member CPU part of the day profiled and reduced, results bit-identical

Branch `sim/gpu-ensemble` (from main `a43512e`). The preview ensembles of the country package were
bounded by the part of the day that runs per member on the CPU (`Basin::finish_day`). A timer
profile of one country member-day (temporary instrumentation of `basin.rs`, not committed;
`ensemble_bench`, 24 members, one season, one thread on a performance core) gave, before this
change:

| Part of the member-day | CPU path, ms | GPU path, ms |
|---|---:|---:|
| Land phase (CPU path only) | 0.80 | on the GPU |
| Hourly rain and day start (CPU path only) | 0.46 | on the GPU |
| Water allocation (`allocate`: 2,894 sources, 7,296 claims, proportional) | 1.05 to 1.19 | same |
| Sediment | 0.52 to 0.58 | same |
| Routing (of it: lakes 0.20, Muskingum-Cunge 0.07) | 0.32 to 0.36 | same |
| Glaciers (CPU path only) | 0.22 | 0.02 |
| Aquifer step (conjugate gradients) | 0.14 to 0.17 | same |
| Rest of the day | about 0.3 | about 0.2 |

The aquifer solve is 4 to 6 % of a member-day, not 36 % as `docs/modules/gpu.md` stated; the
water allocation and the sediment step were the largest parts. Both now do less work for the same
bits (commit "Water allocation and sediment: less work per day, same results"):
`fill_group` reuses its per-round sums and drops claims that can no longer draw; the per-claim
link flags are one flat vector and the results take the withdrawals instead of cloning them;
`soil_loss_t_ha` returns zero at once on days without erosive rain. After it: allocation 0.40 to
0.45 ms, sediment 0.10 to 0.12 ms.

**Equality** (`season_bench`, base binary against the new one, same cache): the hash of the daily
outflow of every unit of every season and the hash of the preview bands are identical on the CPU
path (country: seasons and preview of 24 members; Greimpersdorf, Opponitz: seasons and previews)
and on the GPU path where the member count is the same (country seasons; Opponitz preview of 200
members). The GPU core's tolerances against the CPU path therefore hold unchanged.

**Timings** (Intel Core Ultra 7 265H, NVIDIA RTX PRO 2000 Blackwell laptop GPU, release build;
the machine was shared with two calibrations, so wall times vary by 20 % or more):

| Measure | Before | After |
|---|---:|---:|
| Country, CPU path, one thread, ms per member-day | 3.26 | 2.81 |
| Country, GPU path, one thread, ms per member-day | 2.76 | 1.66 |
| Country, CPU path preview (24 members, 6 threads) | 18.8 s | 16.4 s |
| Country, GPU path preview members (benchmark, 6 threads) and time | 24, 22.5 s | 33, 22.5 to 27.8 s (estimated 15.8 s) |
| Greimpersdorf, GPU path preview members and time | 121, 3.6 s | 191, 3.9 s |
| Opponitz, GPU path preview members and time | 200, 4.4 s | 200, 2.8 s |

**Preview benchmark** (commit after this entry's first two): the member counts above came from the
benchmark of the game's basin at load, before the campaign attaches the rest of its water system;
on the country package it estimated 33 members at 15.8 s, measured 22.5 to 28 s. A second benchmark
(`compute::fit_members`) now times one ensemble of the preview as it runs, once the game is complete:

| Package (GPU path, 6 threads) | Members | Estimated | Measured |
|---|---:|---:|---:|
| Country | 24 (the minimum; about 17 fit) | 12.9 s | 13.0 s, 13.6 s |
| Opponitz | 198 | 3.0 s | 3.0 s |
| Greimpersdorf | 128 | 3.0 s | 2.5 s |

CPU path previews (24 members) at the same time: country 14.3 s (estimated 9.8 s), Opponitz 0.35 s
(0.3 s), Greimpersdorf 0.51 s (0.4 s). The GPU path of the country, with every unit hourly, is thus
about as fast as the CPU path. The preview benchmark costs about 12 s at the first start of the
country on six threads (well under 1 s on the Ybbs packages).
| Greimpersdorf / Opponitz, CPU path preview (24 members) | 0.72 s / 0.43 s | 0.92 s / 0.35 s |

Gates: `cargo fmt`, `clippy -D warnings`, `cargo test --workspace`, `frontend/check.sh` green;
`smoke.gd` on `data/export/austria-main`; `check_package.gd` on that package reports it older than
`climate_export.rs` (changed on main in `a8667f2` after the package was exported; not touched here).
