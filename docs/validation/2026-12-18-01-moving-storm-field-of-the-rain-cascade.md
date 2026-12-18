# 2026-12-18: Moving storm field of the rain cascade

Branch `sim/storms-1` (from `sim/peaks-3`). The shared storms of the hourly rain cascade (`storm_km2`: one random stream
for all units of a headwater catchment up to 500 km2, independent draws otherwise) are replaced by a moving storm field
(`upstream_sim::storm_field`, `docs/modules/subdaily.md`, section 1): every branching draw of every unit is `Phi(Z)` of a
smooth Gaussian field at the unit's centroid, frozen and moving east, plus a nugget of the unit; the number gives branch and
Beta share together through the tabulated quantile function of the box's branching distribution. Each level has its own
field. The tables without `[storm_field]` keep the shared storms; the country run with the old table and the new binary
gives the same peaks and validation files byte for byte.

### 1. Fit on the rain stations

`upstream-cli rain coherence --dir data/raw/geosphere-hourly --stations <12 stations as ID:LAT:LON>
--params regions/austria/rain_cascade.toml --realisations 6 --fit 1`. The twelve GeoSphere hourly stations of the cascade
(2008-2023), days with at least 10 mm at both stations of a pair; the cascade disaggregates the observed daily totals six
times. Grid search per season of the lattice spacing `L` (40 to 200 km) and the nugget `n` (0 to 0.3) on the mean
correlation of the hours in five distance classes; the speed `v` from the observed lag (below).

| Distance (pairs) | Summer, stations | Summer, cascade | Winter, stations | Winter, cascade |
|---|---:|---:|---:|---:|
| 18 km (5) | 0.64 | 0.63 | 0.72 | 0.68 |
| 26 km (11) | 0.57 | 0.59 | 0.70 | 0.67 |
| 34 km (10) | 0.49 | 0.52 | 0.58 | 0.63 |
| 50 km (20) | 0.40 | 0.44 | 0.55 | 0.57 |
| 78 km (17) | 0.31 | 0.28 | 0.46 | 0.46 |

Fitted: `L` = 110 km (summer), 135 km (winter); `n` = 0.10 and 0.15. Independent draws give 0.04 (summer) and 0.12
(winter) in every class; the shared storms give about 1 inside a headwater catchment of up to 500 km2 and the independent
values between catchments.

Lag. For the 31 west-east station pairs at least 40 km apart (40 to 112 km), the lag of the peak of the mean
cross-correlation of the hours within the day (the eastern day shifted by -6 to +6 hours against the western one, the
overlap only; parabola through the peak) grows with the distance. Slope through the origin 0.0149 h/km in summer
(67 km/h) and 0.0076 h/km in winter (132 km/h); these are the speeds in the table. A first version of the statistic took the 24 hours of the eastern station from the day before to the day after;
independent draws then gave the observed slope as well (0.0147 against 0.0154 h/km), because the shift moves the daily
totals of the neighbouring days into the window. Within the day independent draws give -0.002 (summer) and -0.004 h/km (winter).

The cascade does not reproduce the lag. Its boxes are fixed in the day and its finest split takes two hours; a unit 67 km
east of another sees the field of an earlier box only at the level of the two-hour boxes, and there the boxes before and
after lie 134 km apart in the field, more than `L`. A grid over `v` from 0 to 150 km/h left the simulated slope below
0.003 h/km (fit with `L` = 100 km), with the fitted values it is -0.0006 (summer) and -0.0001 h/km (winter).

### 2. CPU and GPU

`cargo test --release -p upstream-gpu --test land`, NVIDIA RTX PRO 2000 Blackwell and Intel Arc (Vulkan). The field's keys
and the lattice coordinate `x - v t` are 64-bit integers on both (fixed point, 1/65536 of a cell), the normal numbers a table
of 1,025 quantiles, weights, sum and `Phi` f32 on the GPU.

| Test | NVIDIA | Intel |
|---|---|---|
| Storm field, four years, 12 units 5 to 7 km apart: same hours as the CPU | 7,957 of 7,957 wet unit-days | 7,957 of 7,957 |
| Correlation of the hours of two units 7 km apart (every wet day, CPU / GPU) | 0.4890 / 0.4890 | 0.4890 / 0.4890 |
| Batched preview ensemble with the field, hours drawn on the GPU: largest member difference | 2.4e-7 of the target's scale | 2.3e-7 |
| Shared-storm cascade (unchanged) | 7,954 of 7,957 | 7,954 of 7,957 |

### 3. Flood peaks and daily flow (10 km country map)

`data/logs/storms/run.sh` (country run with the hourly step and `--peaks-out`), the parameter sets of `sim/peaks-3`. The
random hours alone move the ratio of the small class by 0.3 from one seed to the next, so each variant ran with three
seeds of the hourly rain (`--hourly-seed`, new option of `country run`): shared storms (base), the fitted field (storms) and
the field without motion (`v` = 0, static). Per gauge the mean annual maxima are averaged over the three runs; medians over
the gauges with eHYD instantaneous maxima and daily means and a unit area within 20 %; in brackets the range of the medians of
the single runs. Ratio: mean annual hourly peak over mean annual daily maximum.

Median KGE 1963-1992 / 1993-2023 of the three seeds: base 0.776 / 0.742, 0.776 / 0.744, 0.777 / 0.744; storms
0.775 / 0.744, 0.777 / 0.744, 0.776 / 0.743; static 0.776 / 0.743, 0.776 / 0.744, 0.775 / 0.743.

1976-1992:

| Upstream area | Gauges | Ratio, observed | Base | Storms | Static | Peak sim/obs, base | Storms |
|---|---:|---:|---:|---:|---:|---:|---:|
| below 150 km2 | 15 | 1.52 | 1.85 [1.72-1.96] | 1.96 [1.72-2.08] | 1.92 [1.53-2.05] | 0.95 | 0.96 |
| 150-400 km2 | 65 | 1.57 | 1.55 [1.48-1.57] | 1.60 [1.57-1.64] | 1.53 [1.45-1.58] | 0.82 | 0.85 |
| 400-1,000 km2 | 38 | 1.41 | 1.46 [1.44-1.48] | 1.49 [1.46-1.50] | 1.43 [1.37-1.47] | 0.86 | 0.89 |
| 1,000-10,000 km2 | 39 | 1.28 | 1.22 [1.22-1.23] | 1.25 [1.23-1.25] | 1.23 [1.21-1.23] | 0.86 | 0.87 |

2006-2019:

| Upstream area | Gauges | Ratio, observed | Base | Storms | Static | Peak sim/obs, base | Storms |
|---|---:|---:|---:|---:|---:|---:|---:|
| below 150 km2 | 23 | 1.73 | 1.94 [1.87-2.10] | 1.76 [1.69-1.72] | 1.74 [1.56-1.90] | 0.96 | 0.91 |
| 150-400 km2 | 76 | 1.61 | 1.60 [1.59-1.64] | 1.64 [1.59-1.71] | 1.67 [1.57-1.68] | 0.77 | 0.82 |
| 400-1,000 km2 | 50 | 1.51 | 1.52 [1.50-1.54] | 1.50 [1.50-1.53] | 1.48 [1.41-1.55] | 0.84 | 0.83 |
| 1,000-10,000 km2 | 50 | 1.29 | 1.25 [1.24-1.25] | 1.27 [1.26-1.30] | 1.25 [1.22-1.29] | 0.82 | 0.82 |

The daily maxima do not change (sim/obs within 0.01 in every class); above 10,000 km2 (6 and 11 gauges) the ratio is 1.06
(base) and 1.07 (storms) against 1.08 and 1.09 observed. The event-day peaks and volumes of `ev.py` and the timing of the
daily peaks of `lag.py` (first seed) are unchanged to 0.01.

Reading. The moving storm field does not improve the peaks of 150 to 1,000 km2. Their ratios change by -0.02 to +0.05 and
stay within the spread of the seeds of either mode; base and storms match the observed ratios equally well there. Above
1,000 km2 the ratio rises by 0.02 to 0.03 towards the observed in both periods, as expected from rain that is now correlated
between neighbouring headwaters. Below 150 km2 the medians of 15 and 23 gauges move by up to 0.4 between seeds; the field
is worse in one period and better in the other, which says nothing. Without motion the field gives the same values within the
seeds: the eastward speed has no effect on the peaks, consistent with section 1. The median KGE is unchanged (within 0.001
in the mean over the seeds).

The field stays in the table because it reproduces the measured coherence of the hours over all distances (the shared
storms give about 1 inside a catchment and 0 between catchments), at no cost in KGE.

### 4. Cost

The cascade of 1,216 units over 2,000 days (half of them wet) takes 2.25 s with the field and 2.19 s with the shared storms on
one core (release build); the split tables take 0.07 s once. The country runs took 80 to 82 s with the field and 72 to 79 s
with the shared storms; they ran two at a time beside a calibration on the shared machine, so the difference is mostly load.
On the GPU (land kernel with the hours drawn on the engine, 24,000 lanes of the test basin, blocks of 91 days, outputs read
back) a block takes 0.128 s with and without the field on the NVIDIA card and 1.60 s against 1.48 s (+8 %) on the Intel Arc.

### 5. Tests

`storm_field`: the normal distribution function against Abramowitz and Stegun, Table 26.1; normal numbers from hashes with mean
0, variance 1 and the 2.5 % tail; uniform draws and determinism; correlation by distance (0.90 at `L/3`, 0.39 at `L`, 0.02 at
`2 L`, none beyond `3 L`, times `1 - n`); the field moves east (a unit 100 km east draws two hours later at 50 km/h what the
other drew). `rain_cascade`: the incomplete beta function against its closed forms and the inversion; the split tables give
the branching probabilities and the Beta moments; the field mode keeps the hourly statistics of the sequential draws (within 2
to 5 %) and the day's volume; the `[storm_field]` table round-trips and refuses a nugget out of 0..1. `subdaily`: neighbouring
units correlate (above 0.6 at 6 km), distant ones not; a unit draws the same hours whether its neighbours are drawn or not;
without positions the layer draws as before. GPU: section 2.

### Open points

- The lag of storms across the country within a day needs a cascade whose boxes move with the storm (for example the day of
  a unit shifted by its distance east over `v`, with the daily totals of the shifted day); not attempted.
- The flood records shipped in the game packages were computed with the shared storms; the fingerprint of the region's tables
  now differs, so a package recomputes its record at the first load until the record is generated again.
