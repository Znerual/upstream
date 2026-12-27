# 2026-12-26: The 5 km map and the corrected weather: use, state and cost of a rebuild

Question: the 10 km package has the corrected unit temperatures (entry 2026-12-26-11), the 5 km map does not. Who uses it, must it be built again now, and what does that cost?

**Use.** The optional fine map of the country: `scripts/play.sh austria-5km`, `UPSTREAM_MAP_DETAIL=fine`, the choice "Map detail" in the game, and the step `country_5km` of `pipeline/reproduce.py`. The 10 km package takes nothing from it, and it is not the default.

**State: do not export it before it is built again.** The generator of `data/processed/austria-5km/weather` is a link to that of the 10 km map and has been the new one since this morning; `downscale.csv` and the forcing beside it are still those of the old weather. An export now would mix the two. The exported package of 2026-12-22 is consistent in itself, with the old weather and an old generator; it has no transport, economy or avalanche tables.

**Size of the fault there.** The new forcing was built in a separate worktree and compared with the old one, mean temperature 1991-2020:

| Units | All (4,776) | Austrian (3,085) |
|---|---:|---:|
| Changed by more than 0.25 K | 648 | 56 |
| Changed by more than 1 K | 66 | 14 |

The largest changes are -4.0 and +3.7 K. Precipitation is identical in every unit and on every day.

**Cost, measured** (one thread, beside other runs):

| Step | Time | Peak memory | Disk |
|---|---:|---:|---:|
| Forcing | 2 min 26 s | 11.9 GB | 3.1 GB, twice with the copy before the homogenisation |
| `downscale.csv` | 4 s | 6.1 GB | 5 MB |

The export was not measured: it computes the flood record on the fine network and needs about 12 GB of memory (7 minutes with 6 threads and 11.5 GB in `docs/modules/country.md`, 7.3). The forcing can read the SPARTACUS and HYRAS exports of the 10 km folder, whose cells are the same; the 22 and 15 GB need not be exported a second time.

**Recommendation.** Not urgent. Build it once, after the glacier factors and the Bavarian zone of the 10 km map are settled: forcing, `glacier_balance`, `weather` with a new `downscale.csv`, `irrigation`, then `display` with the layers it lacks. The step `climate` would find the old forcing out of date but stop: the yearly SPARTACUS and HYRAS exports of the 5 km folder were deleted after its first build. Call `upstream-cli forcing` with the exports of the 10 km folder instead, then the step `homogenise`. The old `forcing-raw.bin`, `downscale.csv` and irrigation table must be removed first, because the steps reuse files that exist, and `glacier_balance` needs `--force`.
