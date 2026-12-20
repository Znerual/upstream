# Calibration

Code: `sim/upstream-sim/src/calibrate.rs` (`dds`, `dds_parallel`, `Parallel`, `Rng`), the objectives in
`sim/upstream-cli/src/main.rs` (`upstream-cli basin --calibrate N`) and `sim/upstream-cli/src/country_zone.rs`
(`upstream-cli country calibrate`, parameter zones of the country model). Pipeline: `build_region.py --steps calibrate`
(`--seed`, `--seeds`, `--threads`, `--batch`, `--variant`) and `build_country.py --steps zones` (`--threads`, `--batch`).
Validation: the entry "parallel calibration" of 2026-11-24 in `docs/validation/`.

## Search

Dynamically Dimensioned Search (Tolson and Shoemaker 2007, Water Resources Research 43, W01413, section 2.1): one
current best solution; each candidate perturbs a random subset of the parameters by a normal step of 0.2 times the
parameter range, reflected at the bounds; the probability of perturbing a parameter falls from 1 to 0 with the
logarithm of the evaluation count, so the search narrows from global to local within the fixed budget. A candidate
replaces the best when it is at least as good. The objective is maximised (KGE or its combinations with log-flow KGE,
low flows and the glacier balance, see `upstream-cli basin --objective`). Every random draw comes from SplitMix64 seeded
by `--seed`, so a calibration is reproducible.

Conventions of the donors and zones (validation entries of 2026-11-24): 3000 runs per seed (1500 for the Oetztal),
three seeds, the seed with the best calibration objective kept.

## Where a model run spends its time

Profile of 2026-11-24 (timers around the phases of `Basin::step_weather`, removed again; release build). A calibration
run simulates from 1950 to the end of the calibration years (about 15,700 days); inputs are read once per process.

| Phase | Ybbs at Opponitz, units-200 (23 units, Lunzer See) | North-east zone (141 units) | Bavarian molasse zone (226 units) |
|---|---|---|---|
| One model run | 0.12 s | 0.45 s | 1.4 s |
| Land columns (soil, snow, layered soil) | 23 % | 47 % | 40 % |
| Aquifer solve | 24 % | 35 % | 43 % |
| River routing | 7 % | 8 % | 7 % |
| Lake outflow (one natural lake) | 34 % | - | - |
| Karst stores | 6 % | 4 % | 4 % |
| Water use, boundary inflows, seepage, the day's record | 5 % | 3 % | 3 % |
| Of which spin-up (steady aquifer start, cycles of the first year) | - | 7 % | 49 % |
| Objective, building the model, input I/O | < 1 % | < 1 % | < 1 % |

The glacier layer and the wetlands take under 0.5 % in both zones. The lake outflow was a bisection of 80 halvings per
day; it now stops once the bracket no longer changes, which gives the same storage to the last bit (`lakes.rs`,
`Lake::solve_storage`).

## Parallel search

Three ways to use the cores were weighed against the profile:

1. **Units of one model run in parallel.** The land columns of a day are independent, but the aquifer solve and the
   routing couple the units every day, so the threads would meet at a barrier about 15,700 times per run. The land
   phase is 23 to 47 % of a run: with 8 threads the run could at best become 1.25 times (Opponitz) to 1.7 times (north-
   east zone) faster, before the barrier cost of a few microseconds on days of 7 to 40 microseconds. Not done; it would
   also need the per-unit state of `Basin` split from its shared layers.
2. **Several DDS candidates at once** (`dds_parallel`). The runs of a calibration are independent once their
   candidates are drawn, so a batch of runs keeps every thread busy for the whole run.
3. **Several seeds or catchments at once** in the drivers, within a thread budget. No effect on any result.

Implemented: 2 and 3.

`dds_parallel` keeps up to `batch` candidates in flight. Candidate `k` is drawn right after evaluation `k - batch` has
been applied, from the best of the evaluations `0..=k - batch`; results are applied in the order of `k` with the
sequential acceptance rule. The search therefore depends on the seed and the batch only: not on the number of threads,
not on which run finishes first. With batch 1 it is `dds` with the same draws and the same result. Unlike a synchronous
batch, which waits for the slowest run of each batch (zone runs vary from 1.3 to 3 s with the number of spin-up
cycles), a thread takes the next candidate as soon as the run `batch` places earlier is applied; a batch larger than the
thread count keeps the threads busy when run times differ, at the price of older information in each candidate.

The cost of the batch is that a candidate does not know the last `batch - 1` results. On test functions in 25
dimensions with 3000 runs and 40 seeds (Rosenbrock, Griewank; Ackley with 20 seeds), batches of 2 to 8 stayed within
the seed noise of sequential DDS and batch 16 was clearly worse on the multimodal functions (Griewank mean -0.66 against
-0.50).

Measured on the model (validation entry of 2026-11-24, 3000 runs per seed): over nine seeds of the Kamp at Zwettl the
mean objective of batch 3 and batch 8 lies within 0.001 of sequential DDS (0.8717, 0.8721 against 0.8727), the
validation KGE within 0.005; batch 8 spreads more between seeds (standard deviation 0.011 against 0.007). Ybbs at
Opponitz (three seeds) and the north-east zone (three seeds, batch 8) agree within 0.003. Because every candidate draws
the same number of random numbers whatever point it perturbs, a batched search uses the same random stream as the
sequential one and departs from it only around improvements.

Speed: one calibration ran 3.1 to 3.6 times faster on 4 threads than on 1 (Opponitz, Kamp, north-east zone; the
Bavarian zone 4.2 times on 8). Beyond 4 threads the shared machine had no free cores during the measurement.

## Use

| Command | Options |
|---|---|
| `upstream-cli basin ... --calibrate N` | `--threads T` (default 1), `--batch B` (default T) |
| `upstream-cli country calibrate ... --calibrate N` | the same |
| `build_region.py --steps calibrate` | `--threads T` (budget of the step), `--batch B`, `--seeds 1,2,3` with `--variant V` (runs `V-s1`, `V-s2`, `V-s3` at once) |
| `build_country.py --steps zones` | `--threads T` (all seeds of the selected zones at once), `--batch B` |

The drivers deal the budget out over the runs (`build_region.thread_plan`: 8 threads over 3 seeds gives 3, 3 and 2) and
give every run the same batch (default the most threads any run gets, here 3), so the seeds of one call search alike.
The default batch still follows the budget: pass `--batch` to get the same parameters with another budget. With fewer threads than runs, the runs queue with one thread each. A zone run holds
about 1.7 GB (the country forcing) whatever its thread count; a catchment run under 0.1 GB.

Reproducing a parameter file needs its seed and batch: the batch is in the log line of the objective
(`objective ...: 0.8925 (DDS batch 3, 3 threads)`), the seed in the command line; the zone `log.txt` names both
(`(seed 1, batch 3, 3 threads)`). Runs
without `--threads` and `--batch` are sequential DDS as before.

## Hourly step (2026-11-25)

The game runs the hourly step of `docs/modules/subdaily.md` on every unit on both computing paths (the hourly rain of
the cascade and the hourly infiltration excess of the layered soil change the daily flows; the hours of the peaks do
not). The parameters are calibrated on that model: `hourly = "regions/austria/rain_cascade.toml"` in `[calibration]`
of the catchment tables and at the top of `regions/austria/country.toml` passes `--hourly` to `upstream-cli basin` and to
the country runs (zone calibration, seed choice, validation). The hourly rain uses the game's seed; a run costs about
twice the daily one (Ybbs at Opponitz: 1.0 s to 2.3 s for one scoring of the stored set, I/O included; a donor's three
seeds 5 to 30 minutes on 6 threads). One parameter set serves both paths, because the CPU path now nests every unit at
no measurable cost of the season (country, 1950-2019: 318 s against 317 s).

Recipes (seeds 1, 2, 3; batch 4; the seed rule as before):

- Game packages: `build_region.py <catchment> --steps calibrate --variant-root hourly --variant package --seeds 1,2,3
  --batch 4 --threads 6 --set soil_layers=1` (`pipeline/reproduce.py`, `CALIBRATION`); best calibration objective.
- Donors: the same with `--variant donor --set velocity_reference_km2=25 --set saturation_runoff_share=0.15`; the runs go to
  `donor-calibration/<set>/seed-<n>/` and the country's seed step chooses.
- Zones: `build_country.py --steps zones --threads 12 --batch 4`, then `seeds`, `regionalise`, `validate`.
  The small inner zones (upper Mur, upper Enns) take 3,000 evaluations per seed, the Bavarian zone 1,200: a run of its
  large part model takes about 5 s. `scale_observed` compares a gauge whose catchment the 10 km units do not
  resolve by runoff per area (`docs/modules/country.md`, section 1.3).

Changes of 2026-12-15 (validation entry "Flood peaks: surface runoff and upper-zone quick flow with their own time
constants"):

- The bound of `infiltration_capacity_mm` is 10 to 1800 mm/day, not 500 (`docs/modules/soil.md`, section 2): the hourly
  step reads the value as 24 times the capacity per hour, the old bound was meant for the daily formula.
- `saturation_runoff_share` is 0.15 in the country donors, a fixed value and not part of the search: daily discharge
  does not identify it. One value for the country, chosen among 0, 0.1, 0.15, 0.25 and 0.5 by the peak-to-daily ratio of
  the 125 gauges with eHYD maxima in 1976-1992; the peaks of 2006-2019 did not enter the choice. The Ybbs packages keep 0:
  their stored set was calibrated without it, and adding it took recharge away and raised the foreland groundwater nitrate
  above the guideline (2026-12-20).
- `quick_paths`, `storm_km2` and the storm field (`docs/modules/subdaily.md`) need no calibration: the paths leave the
  daily flows as they are, the shared storms and the storm field change the random hours only (KGE of the Ybbs packages
  lower by at most 0.001 with the shared storms; country median with the storm field within 0.001 of the shared storms
  over three seeds each, 2026-12-18).

The Oetztal (glacier recipe) keeps its daily-step calibration; its infiltration capacity is converted to the hourly
reading (times 24 over 7, the mean number of hours with rain of a wet day at the stations of the cascade), in the country
donor and, since 2026-12-15, in the game package too (457 to 1,568 mm/day; the package had still carried the daily value).
The conversion reproduces the daily calibration on the hourly step: KGE 0.953 / 0.929 in 1963-1992 / 1993-2023 as with the
daily formula (unconverted 0.948 / 0.933), mean annual maximum of the calibration years +3.6 % against +3.5 % (unconverted
+10.1 %). Results and open steps: validation entry "Hourly step: faults of the cascade, the flood record and the peaks;
calibration with the hourly step". Adopted: the hourly sets of 2026-11-25 in the Ybbs
packages and the two foreign zones, the sets of 2026-12-15 in nine country donors. A recalibration of the Ybbs packages with
the new bound gained nothing and is stored only (`params/catchments/*/hourly/bound1800-s*`). The foreign zones still have the
old bound (486 and 498 mm/day) and no saturation share.

## Flood-peak round (2026-12-18 and 2026-12-19)

- Objective `kge-logkge-mam7-peak`: the mean of KGE, log-flow KGE, the MAM7 term and the flood term
  `1 - |ln(sim / obs)|` of the mean annual daily maxima of the calibration years (at least -1; `peak_term` in
  `upstream-cli`). The Oetztal donor uses `kge-logkge-mam7-peak-balance-var`; its glacier balance term weighs one fifth
  next to the four others (until commit 140bf30 it weighed one half by mistake).
- All runs with the routing of the round: Muskingum-Cunge on every reach with a local store per unit, saturation-excess
  share 0.15, velocity reference 25 km2 (`docs/modules/country.md`, 1.3, "Routing at channel speed with local stores"),
  and the 07:00 rain day of the gridded forcing (section 1.4 there).
- Twelve donors and five zones, three seeds each, 3000 evaluations (1,200 for the Bavarian zone). Every new donor seed
  scores higher under the new objective than the old set does, and the flood term of the calibration years comes out at
  0.0 % for most of them: the term fits those years' maxima exactly, a sign of tuning to them. The held-out KGE of the
  catchment fits is often lower than with the old sets (Ybbs at Opponitz 0.858 against 0.61 to 0.76, at Greimpersdorf
  0.858 against 0.79 to 0.83, Oetztal 0.954 against 0.83 to 0.93). On the country map the round still gains: median KGE
  0.776 / 0.742 to 0.794 / 0.759 (1963-1992 / 1993-2023) with better peaks in most size classes; the weight of the peak
  term was therefore kept.
- Game catchments: the three packages keep their stored parameter values with the new routing settings
  (`regions/austria/params/catchments/*/params-source.txt`), because their held-out KGE is higher than that of every new
  seed: 0.857, 0.855 and 0.949 without a saturation-excess share. Their annual maxima stay low (Opponitz -19.5 % in
  1993-2023, Greimpersdorf -11.4 % in 2001-2023, Oetztal -1.9 %).

### Bounded aquifer storage and the choice of sets (2026-12-20)

The free storage of the flood-peak sets (specific yield and thickness are not identified by discharge) was bounded:
each unit's specific yield within the published range of its lithology, the calibrated level within the catchment's or
zone's mean range (`docs/modules/groundwater.md`, 1.2; `set_bounds` in `upstream-cli`, `bounds` of the zones abroad in
`regions/austria/country.toml`), and the thickness within 5 to 40 m (`AQUIFER_BOUNDS`). Two variants were calibrated
with the same objectives, seeds and budgets as the flood-peak round: "bounded" (5 to 40 m, variant `store`,
`data/logs/peaks-scripts/donors-store.sh`, `country-store.sh`) and "clamp-200" (the same specific-yield clamp, thickness
5 to 200 m, variant `clamp200`, `donors-clamp200.sh`, `country-clamp200.sh`). The calibration objectives of both stay
within 0.03 of the flood-peak round.

The choice followed a rule fixed before the clamp-200 results: among the flood-peak, bounded and clamp-200 sets, the
highest 10 km median KGE 1993-2023 among those whose groundwater nitrate error (mean absolute log ratio over the GZUEV
bodies) is not above main's in both halves (0.46 / 0.50) and whose passive Austria campaign keeps at least 0.904 safe
water in 1960; if none qualifies, main's donor, zone and regional sets with the new code. None qualified (half 0: 0.51,
0.48 and 0.48; safe water in 1960: 0.869, 0.890 and 0.906), so `regions/austria/params/` holds main's donor, zone and
regional sets again, run with the channel routing, local stores, 07:00 rain day and specific-yield clamp of this branch.
The thickness bound of future calibrations is 5 to 200 m again (decided by the user on 2026-12-20): the adopted sets were
calibrated within it, and the specific-yield clamp alone keeps a unit's storage within the range of its lithology, while
the 5 to 40 m bound gave the lowest KGE of the variants. All variants and their numbers: validation entry
2026-12-20-01. The flood-peak, bounded and clamp-200 sets are kept in
`data/processed/austria/{donor,zone}-calibration-{peaks3,bounded,clamp200}/` and `regional-{peaks3,bounded,clamp200}/`
(the flood-peak and bounded ones also in the history of `regions/austria/params/`).

## Glacier donor

The country's glaciers carry one precipitation factor each, fitted to the inventory of 1998 (`docs/modules/snow-glacier.md`,
"Precipitation factor per glacier"). The fit depends on the donor's melt parameters and the donor on the water of the fitted
glaciers. To calibrate the Oetztal donor on that table:

1. Fit the factors with the current donor: `build_country.py regions/austria/country-5km.toml --steps glacier_balance --force`.
   The 5 km map, because the catchment is calibrated on units of that size and the factors depend on the elevation of the
   units (Hintereisferner 1.04 on 5 km units, 1.25 on 10 km units).
2. Copy the factors and the year of the survey to the catchment's bands: `pipeline/glacier_donor_bands.py
   <catchment>/glaciers/inventory-1969-surface/units-200/glacier-bands.csv <country table> <folder>`.
3. Calibrate with the donor recipe above and `--set glacier_bands=<folder>/glacier-bands.csv`.
4. Fit the factors again with the new set and repeat from 2 until they stay; then fit them on each map, because each map
   has its own table, and judge discharge, ice areas and balances of the years after 1992 together.

Two rounds of three seeds did not beat the stored donor on all three (validation entry 2026-12-16, "Glacier donor on the held
1969 bands ..."); the stored set was kept, and the factors are fitted to it.
