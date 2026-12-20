# 2026-12-18: Moving storm field of the rain cascade

Branch `sim/storms-1` (from `sim/peaks-3`). The shared storms of the hourly rain cascade (`storm_km2`: one random stream
for all units of a headwater catchment up to 500 km2, independent draws otherwise) are replaced by a moving storm field
(`upstream_sim::storm_field`, `docs/modules/subdaily.md`, section 1): every branching draw of every unit is `Phi(Z)` of a
smooth Gaussian field at the unit's centroid, frozen and moving east during the day, plus a nugget of the unit; the number
gives branch and Beta share together through the tabulated quantile function of the box's branching distribution. Each
level and (since the review, section 6) each day has its own field. The tables without `[storm_field]` keep the shared storms; the country run with the old table and the new binary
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

Fitted (first version, one field per level for all days): `L` = 110 km (summer), 135 km (winter); `n` = 0.10 and 0.15.
The refit with a field per day (section 6) gives 110 km and 0.10 in both seasons. Independent draws give 0.04 (summer) and 0.12
(winter) in every class; the shared storms give about 1 inside a headwater catchment of up to 500 km2 and the independent
values between catchments.

Lag. For the 31 west-east station pairs at least 40 km apart (40 to 112 km), the lag of the peak of the mean
cross-correlation of the hours within the day (the eastern day shifted by -6 to +6 hours against the western one, the
overlap only; parabola through the peak) grows with the distance. Slope through the origin 0.0149 h/km in summer
(67 km/h) and 0.0076 h/km in winter (132 km/h); these are the speeds in the table. A first version of the statistic took the 24 hours of the eastern station from the day before to the day after;
independent draws then gave the observed slope as well (0.0147 against 0.0154 h/km), because the shift moves the daily
totals of the neighbouring days into the window. Within the day independent draws give -0.002 (summer) and -0.004 h/km (winter).

The cascade does not reproduce the lag. Its boxes are fixed in the day and its finest split takes two hours, so a unit
67 km east of another cannot draw its burst one hour later; the field only correlates its two-hour box with the western
unit's box two hours before (at 134 km of motion, 1.2 cells of the summer field: about 0.2). A grid over `v` from 0 to
150 km/h left the simulated slope below 0.003 h/km (fit with `L` = 100 km), with the fitted values it is -0.0006 (summer)
and -0.0001 h/km (winter).

### 2. CPU and GPU

`cargo test --release -p upstream-gpu --test land`, NVIDIA RTX PRO 2000 Blackwell and Intel Arc (Vulkan). The field's keys
and the lattice coordinate `x - v t` are 64-bit integers on both (fixed point, 1/65536 of a cell), the normal numbers a table
of 1,025 quantiles, weights, sum and `Phi` f32 on the GPU. With the field per day the one (NVIDIA) and two (Intel) unit-days
outside the tolerance have the same wet hours and branches; their Beta shares differ by 1.1e-4 and 1.6e-4 of the day's total
(the f32 `Phi` on a steep part of the Beta quantile function).

| Test | NVIDIA | Intel |
|---|---|---|
| Storm field, four years, 12 units 5 to 7 km apart: same hours as the CPU (within 1e-4 of the day's total) | 7,957 of 7,957 wet unit-days; with the field per day (section 6) 7,956 | 7,957 of 7,957; per day 7,955 |
| Correlation of the hours of two units 7 km apart (every wet day, CPU / GPU) | 0.4890 / 0.4890; per day 0.5372 / 0.5372 | the same |
| Batched preview ensemble with the field, hours drawn on the GPU: largest member difference | 2.4e-7 of the target's scale | 2.3e-7 |
| Shared-storm cascade (unchanged) | 7,954 of 7,957 | 7,954 of 7,957 |

### 3. Flood peaks and daily flow (10 km country map)

First version of the field (one field per level for all days, winter 135 km and 0.15); the reduced check of the final
version is in section 6. `data/logs/storms/run.sh` (country run with the hourly step and `--peaks-out`), the parameter sets of `sim/peaks-3`. The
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
seeds: the eastward speed has no effect on the peaks, consistent with section 1 (in this first version the standing field
was the same every day, section 6). The median KGE is unchanged (within 0.001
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
other drew); a standing field changes from day to day (section 6). `rain_cascade`: the incomplete beta function against its closed forms and the inversion; the split tables give
the branching probabilities and the Beta moments; the field mode keeps the hourly statistics of the sequential draws (within 2
to 5 %) and the day's volume; the `[storm_field]` table round-trips and refuses a nugget out of 0..1. `subdaily`: neighbouring
units correlate (above 0.6 at 6 km), distant ones not; a unit draws the same hours whether its neighbours are drawn or not;
without positions the layer draws as before, and with the field in the table it keeps the shared storms (section 6). The
real field draws keep the statistics of a unit (section 6). GPU: section 2.

### 6. Review fixes

An independent review of the first commit found four risks; all are fixed.

Field per day. With one field per level for all days, a standing or slow field gave a unit the same number for a level and
box hour on every day, so its bursts fell into the same hours day after day (day-to-day correlation above 0 below about
`L / 8` km/h). The key of the field now holds the day count (`storm_field::field_key`), the motion acts within the day only
(`t` the centre hour of the box, 0 to 24), and any finite speed down to 0 is valid (test
`a_standing_field_changes_from_day_to_day`: correlation of a unit's draws on consecutive days below 0.05, of two units 5 km
apart above 0.95). The same keys on the GPU (`cascade.wgsl`).

Draws of a unit within the day. The boxes of one level within a day see the field where it has moved to, so a unit's
consecutive two-hour boxes of the finest level draw with a correlation of about 0.2 in summer (`v / L` = 0.61 cells an hour,
test bound 0.1 to 0.35), where the fit assumes independent splits; four-hour boxes and the winter field (1.2 cells an hour)
are about independent. Test `the_field_draws_keep_the_statistics_of_a_unit` (the real field draws of one unit with the
Austrian table, 30,000 days per seed; numbers of 12 seeds, field / sequential):

| Statistic of the wet days | Summer | Winter |
|---|---|---|
| Share of dry hours | 0.6374 / 0.6375 (sd of one seed 0.0010) | 0.4853 / 0.4850 (0.0017) |
| Mean share of the wettest hour | 0.4645 / 0.4655 (0.0009) | 0.3210 / 0.3208 (0.0012) |
| Lag-1 autocorrelation of the hourly shares | 0.1926 / 0.1964 (0.0016) | 0.3585 / 0.3583 (0.0020) |

The summer autocorrelation is 0.004 (2 %) lower; that is detectable with 360,000 days but less than the sampling error of
the statistic over the 16 summers of one station (about 0.005, from the spread of the seeds scaled to 1,750 wet days). The
design keeps the motion; the docs no longer claim that the boxes of a level are independent.

Fallback. With `[storm_field]` in the table `subdaily::network_streams` returned no shared-storm streams, so a layer whose
units got no positions (a package without `origin_x` and `origin_y` in `terrain.json`) drew every unit on its own. The
streams of `storm_km2` are now always built; the layer uses them unless the field is on, and `set_positions` warns on stderr
when the table has the field and the number of positions does not match (test
`without_positions_the_storm_field_falls_back_to_shared_storms`).

Fitted speed. `rain coherence --fit 1` validates the speed before the grid search: a slope of zero, below zero or undefined
gives a standing field, one hour over more than 200 km gives 200 km/h, each with a printed note; a speed the lattice cannot
take is an error (test `the_speed_of_the_field_from_the_observed_lag`).

Refit and coherence with the field per day (`data/logs/storms/fit3.log`, six realisations): summer `L` = 110 km, `n` = 0.10,
unchanged; winter 110 km and 0.10 (before 135 km and 0.15, misfit 0.0055; the misfit is flat around the optimum). Observed /
cascade at 18, 26, 34, 50, 78 km: summer 0.64 / 0.63, 0.57 / 0.59, 0.49 / 0.53, 0.40 / 0.44, 0.31 / 0.30; winter 0.72 /
0.72, 0.70 / 0.70, 0.58 / 0.64, 0.55 / 0.57, 0.46 / 0.42.

Reduced peak check, one seed per variant: base and storms with the default seed of `country run`, static (the field with
`v` = 0) with the seed 1508834328 of the first static run of section 3; the first versions from section 3. Ratio of the mean annual hourly peak to the mean annual daily
maximum:

| Period, upstream area | Observed | Base | Storms, first | Storms, per day | Static, first | Static, per day |
|---|---:|---:|---:|---:|---:|---:|
| 1976-1992, below 150 km2 | 1.52 | 1.72 | 2.08 | 1.68 | 1.53 | 1.81 |
| 1976-1992, 150-400 km2 | 1.57 | 1.51 | 1.64 | 1.59 | 1.45 | 1.58 |
| 1976-1992, 400-1,000 km2 | 1.41 | 1.48 | 1.46 | 1.45 | 1.37 | 1.44 |
| 1976-1992, 1,000-10,000 km2 | 1.28 | 1.23 | 1.23 | 1.23 | 1.21 | 1.23 |
| 2006-2019, below 150 km2 | 1.73 | 2.10 | 1.69 | 1.72 | 1.56 | 1.80 |
| 2006-2019, 150-400 km2 | 1.61 | 1.60 | 1.59 | 1.66 | 1.57 | 1.72 |
| 2006-2019, 400-1,000 km2 | 1.51 | 1.50 | 1.52 | 1.58 | 1.41 | 1.59 |
| 2006-2019, 1,000-10,000 km2 | 1.29 | 1.24 | 1.27 | 1.27 | 1.22 | 1.29 |

Median KGE 1963-1992 / 1993-2023: storms per day 0.776 / 0.742, static per day 0.776 / 0.744 (base 0.776 / 0.742). The
event-day peaks and volumes of `ev.py` are unchanged to 0.02. The changes from the first version lie within the spread of
the seeds of section 3 (up to 0.1 in the classes of 150 to 1,000 km2) except 2006-2019, 400-1,000 km2 (1.58 against 1.50 to
1.53 over the seeds of the first version), a single seed; the reading of section 3 stands. The first static variant was the
flawed one: its standing field repeated the hours every day.

### Open points

- The lag of storms across the country within a day needs a cascade whose boxes move with the storm (for example the day of
  a unit shifted by its distance east over `v`, with the daily totals of the shifted day); not attempted.
- The flood records shipped in the game packages were computed with the shared storms; the fingerprint of the region's tables
  now differs, so a package recomputes its record at the first load until the record is generated again.

## On the parameter sets of the flood-peak round (2026-12-19)

The same comparison on the branch merged with `sim/peaks-3` (channel routing with local stores, 07:00 rain day, donors and
zones calibrated with the peak objective), 10 km map, rain seeds 1 to 3 with the field; the shared storms with the game's seed
(the shared storms take no `--hourly-seed`). Median KGE unchanged: 0.794 / 0.759 with the shared storms, 0.794 to 0.795 /
0.758 to 0.759 with the field. Mean annual hourly maximum over eHYD by catchment size, shared storms / field (in brackets the
simulated ratio of the hourly to the daily maximum, observed after the slash):

| Size class | 1976-1992 | 1993-2023 |
|---|---|---|
| 0-150 km2 | 0.95 / 0.94 (1.86 / 2.16; 1.52) | 0.89 / 0.92 (1.77 / 1.94; 1.71) |
| 150-400 km2 | 0.89 / 0.91 (1.55 / 1.59; 1.57) | 0.94 / 0.89 (1.60 / 1.70; 1.62) |
| 400-1,000 km2 | 0.84 / 0.88 (1.36 / 1.35; 1.41) | 0.83 / 0.85 (1.38 / 1.44; 1.48) |
| 1,000-10,000 km2 | 0.87 / 0.89 (1.19 / 1.22; 1.28) | 0.88 / 0.92 (1.22 / 1.27; 1.29) |
| above 10,000 km2 | 1.01 / 1.01 (1.04 / 1.04; 1.08) | 0.96 / 0.97 (1.04 / 1.04; 1.08) |

Judged on 1976-1992, as decided before the round: the peaks of 150 to 10,000 km2 come closer to the observed (0.89, 0.84,
0.87 to 0.91, 0.88, 0.89), the largest rivers are unchanged, and the small catchments (15 gauges) keep their peak level
while their hourly-to-daily ratio rises further above the observed (1.86 to 2.16 against 1.52; per-seed medians 1.66 to
2.15). The field is adopted. Open: the overshoot of the small catchments within the day, and in 1993-2023 the ratio of
150 to 400 km2 (1.70 against 1.62).

## On the adopted sets (2026-12-20)

The flood-peak sets were not adopted (validation entry 2026-12-20-01): the maps keep main's donor, zone and regional sets with
the new routing, local stores, 07:00 rain day and the specific-yield clamp. The same comparison on those sets, rain seeds 1 to 3
for both modes: median KGE 0.775 / 0.749 (shared storms) and 0.774 / 0.752 (field). Mean annual hourly maximum over eHYD,
shared storms / field (ratio of hourly to daily maximum in brackets, observed after the semicolon):

| Size class | 1976-1992 | 1993-2023 |
|---|---|---|
| 0-150 km2 | 0.90 / 0.93 (1.86 / 1.65; 1.52) | 0.80 / 0.81 (1.70 / 1.67; 1.71) |
| 150-400 km2 | 0.81 / 0.80 (1.44 / 1.47; 1.57) | 0.75 / 0.76 (1.56 / 1.57; 1.62) |
| 400-1,000 km2 | 0.84 / 0.90 (1.39 / 1.38; 1.41) | 0.85 / 0.89 (1.44 / 1.50; 1.48) |
| 1,000-10,000 km2 | 0.87 / 0.90 (1.15 / 1.18; 1.28) | 0.84 / 0.87 (1.20 / 1.21; 1.29) |
| above 10,000 km2 | 1.14 / 1.14 (1.07 / 1.07; 1.08) | 1.06 / 1.06 (1.06 / 1.06; 1.08) |

The field stays adopted: on 1976-1992 it raises the peaks of 400 to 10,000 km2 towards the observed and brings the hourly-to-
daily ratio of the small catchments closer (1.65 against 1.86). The peaks of 150 to 400 km2 stay at 0.75 to 0.81 of the
observed with these sets.
