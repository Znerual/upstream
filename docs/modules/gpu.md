# GPU compute core

User decision of 2026-11-25: move the compute-heavy, parallel parts of the model to the GPU to allow more accuracy
(larger preview ensembles, the hourly step everywhere, later a finer resolution and an hourly glacier energy balance),
and keep the CPU path as the fallback for weaker machines and machines without a GPU. The earlier study and the `wgpu`
decisions (f32 with compensated sums, deterministic reductions, CPU fallback, Vulkan on NVIDIA, AMD and Intel) are in
`docs/research/gpu-compute.md`.

Code: `sim/upstream-sim/src/land_batch.rs` (the land phase as flat batches, the engine traits, one basin on an
engine, members in lockstep), `glacier_batch.rs` (the temperature-index glaciers as flat batches), `glacier_hourly_batch.rs` (the hourly glacier
energy balance), the day split in
`basin.rs` (`Basin::begin_day`, the land phase, `Basin::finish_day`), `observe/ensemble.rs` (`run_batched`);
`sim/upstream-gpu/src/land.rs` with `shaders/land.wgsl`, `cascade.wgsl`, `glacier.wgsl`; the game side in
`sim/upstream-godot/src/compute.rs` (path and members of the previews), `preview_weather.rs`, `preview_base.rs`. Tests: `sim/upstream-gpu/tests/land.rs`. Tools: the examples `season_bench`,
`ensemble_bench`, `path_compare` and `flood_peaks` of `upstream-godot`. Validation: `docs/validation/` (entries "GPU
core" and "Hourly step everywhere").

## 1. What runs where

Since 2026-12-16 the GPU runs the **preview ensembles** only. The seasons, the spin-up, the flood record and the natural
reference of the ecology run on the CPU on every machine (section 7 gives the reason), so a campaign has the same bits
with and without an adapter.

A basin day has three parts:

1. `Basin::begin_day`: the glacier year end on its day, the hourly rain of the nested units (`DayStart`);
2. the **land phase**: the land column of every unit with its land-cover tiles (degree-day snow, frost index,
   interception, crop coefficient and CO2 factor, impervious runoff and soakaways, single-store or layered soil with
   infiltration excess from daily or hourly rain and compensated root uptake, response routine) and the
   temperature-index glaciers. The units do not interact here;
3. `Basin::finish_day`: drains, storm-water basins, karst, water use, aquifer, wetlands, routing, lakes, sediment,
   quality, the record of the day, on the CPU.

On the **GPU path** of the previews part 2 runs on the graphics adapter, part 3 stays on the CPU and receives the land
fluxes and the glaciers' day as arrays. Without an engine the basin runs the CPU code of part 2 unchanged.

| Part of a preview | GPU path | CPU path |
|---|---|---|
| Land columns and tiles, layered soil | GPU (`land.wgsl`) | CPU |
| Hourly rain (cascade), every unit | GPU (`cascade.wgsl`) | CPU |
| Hourly infiltration excess | GPU | CPU |
| Temperature-index glaciers | GPU (`glacier.wgsl`) | CPU |
| Hourly glacier energy balance (off by default) | GPU (`glacier_hourly.wgsl`) in the calibration runs of `upstream-cli basin --glacier-gpu`; CPU in the game and the country model | CPU |
| Glacier year end, radiation model, energy-balance snow with weather | CPU | CPU |
| Karst, water use, aquifer, routing, lakes, wetlands, sediment, quality | CPU | CPU |
| Preview ensembles | land phase of all members as one batch, CPU part per member | every member on the CPU |

## 2. The seam: flat batches (`land_batch.rs`)

A batch holds *lanes* (the land column of one unit of one basin; lane `m * units + u` for member `m`) and *tiles*
(one per stepped land-cover class of the unit, or one neutral tile without land cover: crop coefficient 1, no
canopy, no CO2 factor, which gives the plain column). `LandPack` holds every parameter per lane and tile; what does
not change during a run is derived on the host in f64 with the CPU's own expressions (tile field capacity and
`LandCover::tile_params`, topsoil and subsoil capacities, topsoil root share, the infiltration capacity before
repellency with the compaction factor `10^(-d (c - c_ref))` for a day without and with hours, drained fractions
`1 - exp(-1/k)`). The state is six values per tile (snow, soil, subsoil, upper, lower, frost). A day's input is
precipitation, temperature, reference evapotranspiration and a mode per lane (hourly shares from the CPU,
synchronise to the column, draw the hours on the engine); the output per lane is the eleven fluxes (among them the
surface runoff and the infiltration excess for the hourly quick-flow paths, `docs/modules/subdaily.md`), the aggregated
column and the sealed runoff; per tile the evapotranspiration.

`LandEngine` opens a `LandRun` for a pack; a run keeps the state between steps and steps one day or a block of days.

**One basin** (`LandHandle`; until 2026-12-16 the game's season, now the tool `path_compare`, which checks the engine over
decades of a package): the CPU state stays authoritative. Every day the tiles are synchronised to the columns on the CPU, the pack is rebuilt when
its inputs changed (`PackKey`: parameters, compaction, land use, soakaways, CO2, glacier geometry), the state goes to
the engine, the engine steps the day, and the state, the fluxes and the hours come back. Land-use change, the
glacier year end, spin-up scaling and any day the engine cannot run (energy-balance snow with weather, an engine
error) work on the CPU state as before.

**Many members** (`Lockstep`, the preview ensembles): the state stays on the engine. Where the coupling allows it
(every member has an aquifer, so the CPU part of a day never writes into the land columns, and the hours are drawn
on the engine) the land phase runs in blocks of up to 31 days. The engine works on a thread of its own, one block
ahead: while the members run the CPU part of one block, each one day after the other (which keeps its data in the
cache), the next block is formed and stepped, so the members wait for the first block only. Two blocks of outputs are in
memory. A block ends with a season, because the ice and snow of the glaciers come back at the end of a block and the
season's values read them, and before the glacier year end, which runs as a day of its own; after it the new glacier
geometry and state go to the engine. Without an aquifer every day is a step and the columns go to the engine, which
synchronises its tiles to them (`LandCover::sync_to_column`).

## 3. The kernels

- **`land.wgsl`**: one thread per lane, looping over the days of the block and the lane's tiles in class order, a
  line-by-line f32 port of `tile::step_with_sealed`, `land::soil_and_response`, `soil::step`,
  `LandCover::step_unit`, `aggregate` and `sync_to_column`. Units with storm-water basins return their hourly
  shares for every day of a block (hour slots).
- **`cascade.wgsl`**: the microcanonical cascade of `rain_cascade.rs` with the same branching classes and the same
  SplitMix64 stream per seed, day and unit (64-bit integers as two u32 words), uniforms from the top 24 bits, the
  same Marsaglia-Tsang gamma draws for the Beta splits. Measured (2026-12-19): 7,954 of 7,957 wet unit-days of a four-year
  test drew the same hours as the CPU, on NVIDIA and Intel; the other three lie within about 1e-7 of a branching
  boundary and take the other branch in f32. With the moving storm field (`storm_field.rs`,
  `docs/modules/subdaily.md`, section 1) every box takes its number from the field instead: the lattice coordinate
  `x - v t` and the node and unit keys in 64-bit integer arithmetic exactly as on the CPU, the normal numbers from the
  same table (1,025 quantiles), the B-spline weights, the sum and `Phi` (Abramowitz and Stegun 26.2.17) in f32, the
  branch and share through the same tabulated Beta quantiles. The cascade buffer holds the field's parameters and both
  tables after the branches (`upstream_gpu::cascade`, offsets `C_FIELD`, `C_NORMAL_TABLE`, `C_SPLIT_TABLE`); the units'
  lattice positions are lane parameters (`lane::STORM`, four i32 as 16-bit halves, exact in f32, and the flag
  `lane::STORM_ON`), the field's key holds the day count as on the CPU. Measured: 7,956 (NVIDIA) and 7,955 (Intel) of 7,957
wet unit-days the same hours as the CPU within 1e-4 of the day's total; the others take the same branches with Beta shares
1.1e-4 to 1.6e-4 apart (f32 `Phi`).
- **`glacier.wgsl`**: one thread per glacier lane (unit with ice), looping over its bands: band temperature and
  precipitation, `Snowpack::step` on the degree-day path (albedo scheme or Brock albedo, retention, refreezing), the
  ice melt of bare bands with the band's factor (firn and observed ice albedo resolved on the host), limited by the
  band's ice.

- **`glacier_hourly.wgsl`** (`glacier_hourly_batch.rs`, `upstream_gpu::glacier_hourly`): an f32 port of the hourly energy
  balance of a band (`docs/modules/snow-glacier.md`, "Hourly energy balance"). It is an engine of its own, not part of
  the land batch: glaciers take nothing back from the basin, so all days up to the next year end (or 1 January, when the
  observed ice albedo changes) run ahead of it in one block, and `Basin::begin_day` hands out their fluxes day by day
  (`GlacierLayer::prepared`). One thread per elevation band loops over the days and hours; a second pass sums the bands of
  a unit. The day inputs are twelve values per unit (daily weather and the sun of the day); the shader forms the 24
  hours itself. A dispatch holds 64 days. The day of the year end runs on the CPU. Inside a block the ice and snow of
  the storage diagnostics run ahead of the basin, so runs that show the storage every day step on the CPU. Not
  ported: the snow albedo of Brock et al. (2000).

**Precision and determinism.** f32 throughout on the device; inputs rounded once on upload. Every output is formed
by one thread in a fixed order, without atomics: runs are identical to each other on one device and driver (checked
on both packages and in the tests). Sums over units and days are formed on the host in f64. Where an f32 rounding
remainder would change a discrete decision on the CPU, the host snaps it: a band whose ice the GPU melted completely
has melted all of it at the year end. Built-in `exp`, `pow` and `cos` are used: the results stay within the
tolerances below on NVIDIA and Intel.

**Tolerances** (tests and packages, section 6): daily outflow of every unit within 5e-5 of the unit's peak with the same
hours of rain (drawn in f32, a single storm of decades can take another branch of the cascade: one day of one unit of
Greimpersdorf in 70 years differs by 4e-2 of the peak); water
balance of a season closed within 1e-3 mm; discharge KGE within 1e-6; glacier melt and ice volume within 1e-5.

## 4. In the game (`compute.rs`)

- **Setting**: `UPSTREAM_COMPUTE=auto|cpu|gpu`, else the one saved from the About window
  (`<user cache>/compute.json`), else `auto`. `cpu` runs the previews on the CPU; `auto` and `gpu` take the first discrete
  adapter, else the first integrated one (software renderers are never used); without one the CPU path runs. The
  unit tests of the game run the CPU path unless `UPSTREAM_COMPUTE` asks otherwise.
- **Choice of the path** (`choose`): one benchmark at the first start of a package on an adapter, once the game is
  complete, cached per package, adapter and thread count in `compute.json`. It runs the ensemble of the preview itself
  (the scenario basin without an action, the preview's weather, targets and four seasons): on the CPU with one member per
  thread, on the GPU with 24 members and, where the budget allows more, with a larger batch. (Timing one season and
  counting it four times overestimated the CPU path by half: a spring costs more than the mean of the year.)
  With `auto` the GPU path is taken when its preview lasts no longer than the CPU path's, stays within
  `gpu_budget_s`, or has more members within it.
- **Height bands** (`docs/modules/snow-glacier.md`): the kernels have one snow store per unit, so `choose` gives the CPU path for a package with
  `height_bands.csv`, the 10 km country since 2026-12-29, whatever the setting; `Lockstep::new` refuses such a basin.
- **Preview members** of the GPU path: as many as fit into `gpu_budget_s` (3 s per preview, both ensembles), at least
  the CPU path's 24, at most `gpu_members_max` (200) (`regions/common/actions.toml`, `[preview]`). On a large package,
  where 24 members take longer than the budget, a faster path shortens the wait; it does not add members.
- **Work shared between previews**, on both paths. The weather of the preview is formed when a member first reads a day
  and kept for the season (`preview_weather.rs`): 24 members read at most 96 of the about 300 seasons of the record. The
  ensemble without the action is the same for every action the player looks at within a season: its bands are kept under
  the SHA-256 of the whole serialised basin, the weather and the configuration (`preview_base.rs`), so every later
  preview of the same state runs one ensemble instead of two. The sandbox levers (`docs/modules/modes.md`) need no rule of
  their own for the bands: more demand changes the basin, more warming the weather. The weather is dropped when the
  warming lever moves, when a season writes the extra warming into the record days of the package
  (`ClimateGame::warm_record_days`), and after a load; a record day the sandbox has already warmed gets only the
  difference. `actions/preview_tests.rs` compares the preview after every such change with one computed from nothing kept.
- **CPU path**: the members of both ensembles wait in one queue (`ensemble::run_set`), so that cores of different speed
  stay busy. On both paths the members allocate only the totals of the water use (`water_use/totals.rs`), not the record
  of every claim that the game shows, with the same bits.
- **Flood record**: one record serves every machine, the one the package ships (section 6), and every start year: a run that
  starts in another year loads the standard campaign first only when neither the package nor the user cache holds the
  record.
- **Interface**: the loading screen shows "Computing on the CPU" or "Computing on the CPU, previews on <adapter>"; the About
  window has the row "Computing" (path, preview members, why) and the setting for the next start (Automatic, Graphics
  card, Processor). The preview note names the member count.

## 5. Measurements

Machine: Intel Core Ultra 7 265H (6 performance cores of 16 cores, `taskset`, `nice`), NVIDIA RTX PRO 2000 Blackwell
laptop GPU (8 GB, Vulkan, driver 580), Intel Arc integrated GPU (Mesa). Release build, `season_bench` with the old
(9cd3b3a) and the new binary in turn, three rounds. The machine was shared (load 8 to 18 on 16 cores), so the ranges are
wide; with less load the country previews of the GPU path took 6.0 and 2.1 s.

**Preview** (both ensembles of four seasons). "First": the first preview of a season; "later": the next ones of the same
season, whatever the action.

| Package, units | Path | Members | First, before | First, now | Later, before | Later, now |
|---|---|---:|---:|---:|---:|---:|
| Country, 1,216 | CPU | 24 | 20.1 to 23.6 s | 9.2 to 11.3 s | 13.9 to 19.9 s | 4.6 to 7.3 s |
| Country | GPU | 24 | 14.7 to 17.0 s | 7.2 to 10.1 s | 10.3 to 13.4 s | 2.9 to 5.0 s |
| Ybbs at Greimpersdorf, 38 | CPU | 24 | 0.65 to 0.76 s | 0.31 to 0.44 s | 0.53 to 0.60 s | 0.14 to 0.22 s |
| Ybbs at Greimpersdorf | GPU | 178, now 200 | 1.8 to 3.2 s | 1.1 to 1.6 s | 2.0 to 3.0 s | 0.5 to 0.8 s |
| Ybbs at Opponitz, 23 | CPU | 24 | 0.41 to 0.46 s | 0.26 to 0.27 s | | |
| Ybbs at Opponitz | GPU | 200 | 1.4 to 2.4 s | 0.9 to 1.2 s | | |

After the record (2024 and later) the first preview of a season also generates 16 years of weather, about 3 s on six cores
for the country: first 10.1 s and later 4.0 s on the GPU path, 11.9 s and 4.9 to 5.4 s on the CPU path (before 20.8 s and
16.3 to 16.8 s).

`auto` takes the GPU path on all three packages here: on the country because it is faster, on the Ybbs packages because
200 members fit into the budget of 3 s. The benchmark estimated 9.4, 6.7 and 6.9 s for the first preview of the country on
the GPU path (measured 9.4, 7.2 and 7.2 s) and 19.2, 15.1 and 15.6 s on the CPU path (measured 15.2, 15.0 and 13.7 s).

**Season** (one game turn, passive player; the CPU on either path now):

| Package | CPU path before | GPU path before | Now |
|---|---:|---:|---:|
| Ybbs at Opponitz | 0.02 s | 0.04 to 0.12 s | 0.02 s |
| Ybbs at Greimpersdorf | 0.02 to 0.03 s | 0.05 to 0.13 s | 0.02 to 0.03 s |
| Country | 0.94 to 1.13 s | 1.06 to 1.56 s | 0.69 to 1.12 s |

The gain of the country season against the CPU path comes from the natural reference on a second thread and needs a free core.

**Peak memory** (resident set of the process with previews): country CPU path 3.3 GB before, 2.2 GB now; GPU path 4.9 to
5.0 GB before, 3.0 to 3.2 GB now. Greimpersdorf 101 and 62 MB (CPU), 650 and 500 MB (GPU); Opponitz 66 and 42 MB, 500 and
360 MB.

**Load of the country on the GPU path**: the first start computed a flood record of its own (156 s in all); now it reads the
shipped one (about 5 s) and runs the benchmark once (5 to 7 s; before 12 s or more).

**GPU kernel**: 91 days of the country preview (29,184 lanes of 24 members, up to 8 tiles each, hourly rain on every lane)
take 0.06 s to upload and 0.2 s for the kernels and the read-back of 170 MB.

## 6. Validation

Details in `docs/validation/` (entries "GPU core" and "Hourly step everywhere on the GPU path"). In short:

| Check | Result |
|---|---|
| CPU path against the base commit | bit-identical (Ybbs packages and country: daily outflow of every unit, preview bands; since the merge of the campaign modes also the country state, the score, the facts of the map and, on the Ybbs, the whole saved state) |
| GPU land phase, five synthetic configurations, four years, NVIDIA and Intel | daily outflow within 6e-7 of the peak, water balance error 9e-5 mm after four years |
| Rain cascade on the GPU | the same hours as the CPU on 7,954 of 7,957 wet unit-days; with the storm field 7,956 and 7,955 of 7,957 (NVIDIA, Intel; the rest the same branches, shares within 1.6e-4 of the total; 2026-12-18) |
| Glaciers on the GPU, four years with year ends | outflow within 3.5e-6 of the peak, melt within 1.5e-8, ice volume within 3.4e-8 |
| Hourly glacier energy balance, three years with year ends, NVIDIA, Intel and llvmpipe | sums of every flux within 2.2e-6 of the runoff, daily runoff within 5.4e-4 of its peak, ice volume within 1.9e-7 |
| Batched preview ensembles | every member within 4e-6 of the target's scale |
| Packages with the CPU path's model (Opponitz 20 years, Greimpersdorf 70, country 70) | daily outflow of every unit within 1.9e-5 of its peak (mean 1e-8), outlet KGE within 3e-8, season water balance within 1.2e-4 mm, GPU runs identical to each other |
| Hourly step everywhere (the GPU path's model) | outlet KGE -0.002 (Opponitz), -0.008 (Greimpersdorf), -0.009 (country) against the CPU path's model; peaks of 110 gauges of 150 to 1,000 km2: 1.25 times the observed instantaneous maxima (CPU path's daily model: 0.60), 67 of 107 gauges closer; small catchments 3.7 times too high on both paths |
| Country, flood record on the GPU against the shipped CPU record (2026-12-16) | 89,984 annual maxima: 9 differ by more than 0.1 %, all from three storms whose hourly rain takes another branch in f32; the flood of 10 and of 100 years differs by at most 1.5 % (unit 614, 41 km2), median 3e-5: one record serves both |

## 7. Why the paths are as they are, and open points

- **The CPU part bounds the previews of large packages.** A sampling profile of the country (2026-12-16) corrected the
  earlier picture, in which the daily waits between CPU and GPU were the cause: the first preview of every game year spent
  4 s on one thread forming weather that mostly nobody read, every preview computed the same reference ensemble again, and
  the waits for the GPU were 18 % of an ensemble. All three are gone. What is left of a member-day on the GPU path is the CPU
  part, spread evenly: allocation 20 %, routing with lakes 19 %, aquifer 16 %, sediment 14 %, handing the fluxes over and
  small parts for the rest.
- **The water system stays on the CPU.** A port of allocation, aquifer, routing and lakes would have to move all of them,
  because the allocation of a day depends on the outflow of the day before: one part alone needs a round trip per day.
  That means kernels for an allocation with rounds over ranked claims, conjugate gradients, routing by level of the river
  tree and implicit lakes, each with an f32 tolerance to validate (by estimate 2,000 to 3,000 lines). The land blocks alone
  take about 1.2 s of an ensemble, so a later country preview would go from about 3 s to 1.5 s at best. Not started.
- **The seasons run on the CPU.** In the season of one basin the land phase and the hourly rain are 27 % of the work, so even
  a free GPU could save no more; the round trips of the state cost more than that on every package (section 5, "GPU path
  before"). A campaign with the same bits on every machine is worth more than the rest of the gain.
- **The first preview of a season** still runs both ensembles. The one without the action could be computed in the background
  while the player reads the season's report: it would take the first country preview from about 7 s to about 3.5 s. It needs
  the package behind an `Arc` and a cancelled run at Next season; the key of `preview_base.rs` already tells whether the
  result fits.
- **The natural reference of the ecology** ran one calendar day ahead of the game's basin until 2026-12-16; both now step the
  same day. With the calendar aligned the flow EQR of a reach moves by at most 0.001 (Ybbs) and 0.02 (country, four years)
  (`docs/validation/`, 2026-12-16).
- **5 km resolution** (about 3,400 units for Austria, 5 to 10 tiles each): the land kernel scales with lanes and is
  far from its limits (91 days of 29,000 lanes take 0.2 s including the read-back of 170 MB); what it needs
  from this core is the CPU side: the aquifer and routing per unit grow with the unit count, and the per-day CPU
  work of a 3,400-unit member is the limit for ensembles and the season. The block outputs grow with the lanes
  (18 values per lane and day): read back only what the CPU part uses (runoff, recharge, sealed runoff) or reduce
  on the GPU.
- **Hourly glacier energy balance**: ported (section 3) and not used by default (docs/modules/snow-glacier.md). The kernel
  has only one thread per band (1,819 in the Oetztal), far below what a graphics card needs to be busy: a calibration
  with several candidates in flight would gain from one batch over all of them.
- **AMD** was not available for the tests (they select AMD by vendor ID when present).
