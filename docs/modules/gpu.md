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
  same Marsaglia-Tsang gamma draws for the Beta splits. Measured: 7,957 of 7,957 wet unit-days of a four-year test
  drew the same hours as the CPU, on NVIDIA and Intel.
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

**Tolerances** (tests and packages, section 6): daily outflow of every unit within 5e-5 of the unit's peak; water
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
- **Preview members** of the GPU path: as many as fit into `gpu_budget_s` (3 s per preview, both ensembles), at least
  the CPU path's 24, at most `gpu_members_max` (200) (`regions/common/actions.toml`, `[preview]`). On a large package,
  where 24 members take longer than the budget, a faster path shortens the wait; it does not add members.
- **Work shared between previews**, on both paths. The weather of the preview is formed when a member first reads a day
  and kept for the season (`preview_weather.rs`): 24 members read at most 96 of the about 300 seasons of the record. The
  ensemble without the action is the same for every action the player looks at within a season: its bands are kept under
  the SHA-256 of the whole serialised basin, the weather and the configuration (`preview_base.rs`), so every later
  preview of the same state runs one ensemble instead of two.
- **CPU path**: the members of both ensembles wait in one queue (`ensemble::run_set`), so that cores of different speed
  stay busy. On both paths the members allocate only the totals of the water use (`water_use/totals.rs`), not the record
  of every claim that the game shows, with the same bits.
- **Flood record**: one record serves every machine, the one the package ships (section 6).
- **Interface**: the loading screen shows "Computing on the CPU" or "Computing on the CPU, previews on <adapter>"; the About
  window has the row "Computing" (path, preview members, why) and the setting for the next start (Automatic, Graphics
  card, Processor). The preview note names the member count.

## 5. Measurements

Machine: Intel Core Ultra 7 265H (6 of 16 cores, `taskset`, shared with other jobs), NVIDIA RTX PRO 2000 Blackwell
laptop GPU (8 GB, Vulkan, driver 580), Intel Arc integrated GPU (Mesa). Release build. Wall times; the machine was
shared, so single numbers vary by 10 to 20 %.

**Season** (one game turn, passive player, `season_bench` and `path_compare`; the GPU path with the hourly step on
every unit):

| Package | Units | CPU path: first seasons, mean of 70 years | GPU path: first seasons, mean of 70 years |
|---|---:|---:|---:|
| Ybbs at Opponitz | 23 | 0.012 s, 0.014 s | 0.04 to 0.05 s, 0.038 s |
| Ybbs at Greimpersdorf | 38 | 0.02 s, 0.022 s | 0.046 s, 0.044 s |
| Country | 1,216 | 0.77 s, 1.16 s | 0.92 to 1.0 s, 1.55 s |

The season is a single basin stepped day by day with the CPU part between the days, so every day pays the round
trip of the state to the GPU (section 7).

**Preview** (both ensembles of four seasons, `season_bench`; the members of the GPU path chosen by the benchmark of
section 4):

| Package | CPU path, 24 members | GPU path: members, time | GPU path at the CPU path's 24 members |
|---|---:|---:|---:|
| Ybbs at Opponitz | 0.5 to 0.7 s | 200 members, 3.0 s (measured 4.4 s with the benchmark of the game's basin); 198 members, estimated 3.0 s, measured 3.0 s with the preview benchmark | |
| Ybbs at Greimpersdorf | 0.8 to 0.9 s | 117 members, 2.4 s; 128 members, estimated 3.0 s, measured 2.5 s with the preview benchmark | 0.3 s (`ensemble_bench`, one ensemble 0.15 s) |
| Country | 20.6 to 22 s; 14.3 to 16.4 s after the allocation and sediment work (section 7) | 25 members, 23 s; after it and the preview benchmark 24 members (the minimum), estimated 12.9 s, measured 13.0 to 13.6 s | |

Cost per member-day of one ensemble (`ensemble_bench`, Greimpersdorf, 24 to 200 members): CPU path 0.027 ms, GPU
path 0.018 ms, constant over the member counts. On the country package a member-day costs 1.3 ms (CPU path) and
1.2 ms (GPU path) of wall time on six threads: the CPU part of the day dominates. On one thread, after the
allocation and sediment work: CPU path 2.8 ms (before 3.3), GPU path 1.7 ms (before 2.8); profile in section 7.

**GPU kernel**: a season block of the country preview (91 days, 29,184 lanes of 24 members, up to 8 tiles each,
hourly rain on every lane) takes 0.06 s to upload and 0.2 s for the kernels and the read-back of 170 MB; one day of
the country's single basin (1,216 lanes) about 1 ms, mostly latency.

**Peak memory** (resident set of the whole process with a preview): country CPU path 3.4 GB, GPU path 4.5 GB
(member copies of the larger GPU batches and the block outputs); Ybbs packages 65 to 100 MB (CPU) and 280 to 320 MB
(GPU, mostly the driver). GPU memory: under 0.5 GB.

**Load**: unchanged on the CPU path. The first start of a package on the GPU path computes the flood record of the
GPU model (Ybbs 5 s, country about 65 s) and the benchmark (Ybbs 2 to 4 s, country about 30 s); later starts read
both from the user cache.

## 6. Validation

Details in `docs/validation/` (entries "GPU core" and "Hourly step everywhere on the GPU path"). In short:

| Check | Result |
|---|---|
| CPU path against the base commit | bit-identical (Ybbs packages and country: daily outflow of every unit, preview bands) |
| GPU land phase, five synthetic configurations, four years, NVIDIA and Intel | daily outflow within 6e-7 of the peak, water balance error 9e-5 mm after four years |
| Rain cascade on the GPU | the same hours as the CPU on every wet unit-day |
| Glaciers on the GPU, four years with year ends | outflow within 3.5e-6 of the peak, melt within 1.5e-8, ice volume within 3.4e-8 |
| Hourly glacier energy balance, three years with year ends, NVIDIA, Intel and llvmpipe | sums of every flux within 2.2e-6 of the runoff, daily runoff within 5.4e-4 of its peak, ice volume within 1.9e-7 |
| Batched preview ensembles | every member within 4e-6 of the target's scale |
| Packages with the CPU path's model (Opponitz 20 years, Greimpersdorf 70, country 70) | daily outflow of every unit within 1.9e-5 of its peak (mean 1e-8), outlet KGE within 3e-8, season water balance within 1.2e-4 mm, GPU runs identical to each other |
| Hourly step everywhere (the GPU path's model) | outlet KGE -0.002 (Opponitz), -0.008 (Greimpersdorf), -0.009 (country) against the CPU path's model; peaks of 110 gauges of 150 to 1,000 km2: 1.25 times the observed instantaneous maxima (CPU path's daily model: 0.60), 67 of 107 gauges closer; small catchments 3.7 times too high on both paths |

## 7. Open points

- **The CPU part bounds the ensembles of large packages.** A timer profile of one country member-day (validation
  entry "Preview ensembles: per-member CPU part of the day profiled and reduced") corrects the shares given here
  before: the aquifer solve is 4 to 6 % of a member-day, not 36 %. Before the work of that entry the water
  allocation (1.1 ms of 3.3 ms on the CPU path, of 2.8 ms on the GPU path) and the sediment step (0.55 ms) were the
  largest parts; both now do less work for the same bits. The GPU path's CPU part of a country member-day is now
  about 1.2 ms on one thread: water allocation 0.40 to 0.45 ms, routing 0.30 ms (of it 0.20 ms the lakes'
  bisection of `Lake::solve_storage`, 55 weir evaluations with two `powf` each), aquifer 0.12 ms, sediment
  0.11 ms, the rest 0.25 ms; the GPU step of a block 0.075 ms per member-day, during which the CPU waits. Timed
  as the preview runs, the GPU path of the country (every unit hourly) is about as fast as the CPU path: it keeps
  the minimum of 24 members, and `auto` would better pick the CPU path there (the path is chosen before the flood
  record, from the first benchmark). Further steps, by size: the allocation's
  memory traffic (7,296 claims and their results built and dropped every day per member; a claim layout without
  per-claim vectors and results kept between days), the lake bisection (fewer weir evaluations with the same
  bits, under a margin argument), overlapping the GPU block with the CPU part of the previous season. A batched
  aquifer or routing on the GPU would gain at most the 0.4 ms of those parts and needs a round trip per day,
  since the allocation of the next day depends on the routed outflow.
- **The CPU path's preview estimate** is low on the country package (9.8 s estimated, 14.3 s measured): one round
  of six members per thread times less than the four rounds of a preview. It only sets the GPU path's target, so
  the GPU path gets fewer members than it could (about 17 by the estimate, 26 by the measurement; 24 either way).
- **The season of one basin is slower on the GPU path** (country 1.16 to 1.55 s over 70 years, Ybbs 0.014 to 0.04 s): every day
  sends the state to the GPU and back (about 1 ms of latency on the NVIDIA laptop GPU) for the game's basin and
  again for the natural reference of the ecology, and the hourly step of every unit costs CPU time in the rest of
  the day. Stepping both basins as one batch and keeping the tile state on the GPU between days (reading it back
  only when the CPU needs it: land-use change, views, the year end) would halve it.
- **First start of the country on the GPU path**: the flood record of the GPU model (the hydrology over the record,
  about 65 s) and the benchmark (about 30 s) are computed once and cached; the package ships only the CPU path's
  record. The pipeline's `export_flood_cache` could ship both.
- **5 km resolution** (about 3,400 units for Austria, 5 to 10 tiles each): the land kernel scales with lanes and is
  far from its limits (a season block of 29,000 lanes takes 0.2 s including the read-back of 170 MB); what it needs
  from this core is the CPU side: the aquifer and routing per unit grow with the unit count, and the per-day CPU
  work of a 3,400-unit member is the limit for ensembles and the season. The block outputs grow with the lanes
  (18 values per lane and day): read back only what the CPU part uses (runoff, recharge, sealed runoff) or reduce
  on the GPU.
- **Hourly glacier energy balance**: ported (section 3) and not used by default (docs/modules/snow-glacier.md). The kernel
  has only one thread per band (1,819 in the Oetztal), far below what a graphics card needs to be busy: a calibration
  with several candidates in flight would gain from one batch over all of them.
- **AMD** was not available for the tests (they select AMD by vendor ID when present).
