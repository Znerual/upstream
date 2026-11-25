# 2026-11-25: GPU core: land phase, glaciers and preview ensembles on the GPU against the CPU path

Branch `sim/gpu-core` (`docs/modules/gpu.md`). The land phase of the basin day (land columns with land-cover tiles,
layered soil, frost index, hourly rain and infiltration excess) and the temperature-index glaciers run on the GPU in
f32 (`sim/upstream-gpu/shaders/land.wgsl`, `cascade.wgsl`, `glacier.wgsl`); the rest of the day stays on the CPU.
Adapters: NVIDIA RTX PRO 2000 Blackwell laptop GPU (Vulkan, driver 580) and Intel Arc integrated GPU (Mesa); AMD
not available.

### CPU path unchanged

With no engine attached the basin runs the old code. The outflow of every unit and day and the preview bands, hashed,
are identical to the base commit on both Ybbs packages (six seasons and a preview) and on the country package (two
seasons and a preview, both runs with the same flood-record cache). `cargo test -p upstream-sim`: 657 tests pass
unchanged.

### Synthetic basins (`sim/upstream-gpu/tests/land.rs`, both adapters)

| Test | Largest difference GPU against CPU |
|---|---|
| Five 12-unit configurations, four years (plain column; layered soil with frost; land cover; land cover, layers, frost, compaction, soakaways, hours; the same with an aquifer) | daily outflow 3e-7 to 6e-7 of the peak, storage 3e-5 to 4e-5 mm, water balance error after four years 4e-5 to 9e-5 mm (CPU 1e-12) |
| Rain cascade, all units nested, four years | 7,957 of 7,957 wet unit-days draw the same hours |
| Preview ensembles, 16 members, four seasons, with and without an aquifer, hours from the CPU and drawn on the GPU (`run_batched` against `run`) | every member's season value within 3e-7 (aquifer) and 4e-6 (lower zone) of the target's scale |
| Glaciers in three units, four years with year ends, degree-day albedo reference and Brock albedo | outlet flow 3.5e-6 of the peak, glacier melt over four years 1.5e-8, ice volume 3.4e-8; batched ensemble 1.7e-7 |

Repeated GPU runs are identical in every test.

### Packages: the GPU path with the CPU path's model

`upstream-godot` example `path_compare` with `UPSTREAM_GPU_MODEL=cpu`: the GPU land phase with the CPU path's nesting
and the hours from the CPU, so the difference is the precision of the GPU alone. Passive play from the first season.

| Package, period | Daily outflow, every unit: largest / mean difference (of the unit's peak) | Outlet KGE against the gauge: CPU, GPU | Season water balance, largest error: CPU, GPU | Run to run |
|---|---|---|---|---|
| Ybbs at Opponitz, 20 years | 1.4e-6 / 2.0e-8 | 0.79473, 0.79473 (difference -2.4e-8) | 2.1e-10 mm, 9.7e-5 mm | identical |
| Ybbs at Greimpersdorf, 20 years | 1.8e-6 / 2.0e-8 | no gauge data before 1977 | 1.5e-12 mm, 1.1e-4 mm | identical |
| Ybbs at Greimpersdorf, 70 years | 1.5e-6 / 1.1e-8 | 0.86227, 0.86227 (difference -2.4e-8) | 1.5e-12 mm, 1.1e-4 mm | |
| Country, 5 years | 5.1e-6 / 1.4e-8 | no gauge data before 1999 | 2.7e-12 mm, 3.0e-6 mm | identical |
| Country, 70 years (outlet gauge from 1999) | 1.9e-5 / 6.6e-9 | 0.75668, 0.75668 (difference -3.0e-8) | 4.9e-12 mm, 7.9e-6 mm | |

Largest season water balance error of the GPU path by season (spring, summer, autumn, winter), mean season
precipitation in brackets: Opponitz 9.7e-5, 9.5e-5, 4.2e-5, 5.9e-5 mm (457 mm); Greimpersdorf 1.1e-4, 9.2e-5, 4.4e-5,
7.3e-5 mm (372 mm); country 2.9e-6, 2.3e-6, 1.2e-6, 2.1e-6 mm (240 mm). The season outlet discharge differs by at
most 3.5e-7 (relative); the largest daily difference of any unit on the country package is 1.9e-5 of its peak (unit
1137).

### The GPU path's own model (hourly step on every unit)

`UPSTREAM_GPU_MODEL=gpu`, 70 years: the model change, not precision. Outlet KGE: Opponitz 0.82934 (CPU path) and
0.82753 (GPU path), Greimpersdorf 0.86227 and 0.85418, country 0.75668 and 0.74727. The season outlet discharge differs by up to
7 % (Opponitz), 17 % (Greimpersdorf) and 4 % (country) in single seasons (more fast runoff from intense hours); the parameters were
calibrated with the daily infiltration excess on the larger units. Flood peaks: entry "Hourly step everywhere on the
GPU path".

### Timings

See `docs/modules/gpu.md`, section 5 (season, preview, kernel, memory, load).
