# Sub-daily hydrology: hourly rain, flash floods, storm-water throttles

Roadmap item 18 (`docs/design.md`, section 9). Code: `sim/upstream-sim/src/rain_cascade.rs` (daily-to-hourly rain
cascade, its fit and statistics), `storm_field.rs` (the moving storm field of its draws), `subdaily.rs` (the nested layer), `soil.rs` (`SoilLayers::rain_hours`,
`hourly_infiltration_excess`), `stormwater.rs` (`DetentionBasin::step_hours`), the nesting in `basin.rs`
(`Basin::subdaily`, `BasinDay::subdaily`), `quickflow.rs` (quick flow by its paths, section 2.1); CLI `sim/upstream-cli/src/rain_cmd.rs`; game
`sim/upstream-godot/src/subdaily_game.rs` (attach, season peaks, messages, inspector rows), `views.gd flash_chart`.
Tables: `regions/austria/rain_cascade.toml` (fitted), `regions/common/subdaily.toml` (nesting, flash-flood thresholds).
Validation: `docs/validation/` (entries "Sub-daily hydrology: rain cascade and flash-flood peaks" and "Flood peaks:
surface runoff and upper-zone quick flow with their own time constants").

## 1. Hourly rain

A microcanonical multiplicative random cascade (Olsson 1998, HESS 2, 19-30; classes after Guentner et al. 2001, HESS
5, 145-164, and Mueller and Haberlandt 2018, Journal of Hydrology 556, 847-864) splits the day into 8 + 16 hours,
16 into 8 + 8, then halves down to hours. A wet box goes all to the first child (`P(1/0)`), all to the second
(`P(0/1)`) or splits with a Beta-distributed share. The probabilities and Beta parameters depend on the level, the
season (April to September or October to March), the position of the box (isolated, starting, enclosed, ending, from
its wet or dry neighbours) and its volume (quartile class of the wet boxes of the level); classes with fewer than 10
boxes take the pooled statistics of the neighbouring volume classes, the level, or the season. The day's volume is kept
exactly; draws are deterministic per seed, unit and day (in the field mode below per seed, unit and hour of the box).

Fit (`upstream-cli rain cascade-fit`) on six GeoSphere Austria hourly stations (Stationsdaten-v2 1 h, CC BY 4.0,
https://doi.org/10.60669/9bdm-yq93; 2008-2023): Lunz am See, Weyer, Lilienfeld-Tarschberg, Kremsmuenster,
Windischgarsten, St. Poelten. Check (`rain cascade-check`) on six others: Waidhofen an der Ybbs, Amstetten, Mariazell,
Oberndorf an der Melk, Wachtberg bei Steyr, Melk. On the held-out stations the share of the wettest hour of a wet day
is 3.6 % high, the 99th percentile of wet hours 7.4 % high, the mean annual maximum hour 15 % high, the wet hours per
wet day 9.7 % high (validation entries). The Beta splits draw their gamma variates by Marsaglia and Tsang (2000); until
2026-11-25 the acceptance test had `- d ln v` instead of `+ d ln v` (gamma draws at about 0.6 times their mean, Beta
splits up to 11 % too narrow), which gave 1.4, 5.0, 12.8 and 10.8 % on the same check.

Moving storms (`[storm_field]` of the cascade table, `upstream_sim::storm_field`, since 2026-12-18). Every branching
draw of the cascade takes one uniform number `U = Phi(Z)` (a Gaussian copula) with `Z = sqrt(1 - n) G(x - v t, y) +
sqrt(n) E`: `G` a smooth standard Gaussian field of the day, frozen and moving east with the speed `v` during the day
(Taylor's hypothesis: the field a unit sees for a box centred at hour `t` of the day is the field at `x - v t`), `E` a
normal number of the unit alone (the nugget, share `n` of the variance), `(x, y)` the unit's centroid in the projected
coordinates of the region. `G` is white noise on a square lattice of spacing `L` smoothed with the quadratic B-spline (nine
nodes) and divided by the root of the sum of the squared weights; its correlation along an axis is 0.90 at `L / 3`, 0.39
at `L`, 0.015 at `2 L` and none beyond `3 L` (the autocorrelation of the quintic B-spline; test
`storm_field::tests::correlation_falls_with_distance`). Every day and every level of the cascade has its own field, so the
draws of one unit at different levels stay independent as in the fit, and a slow or standing field (any speed down to 0
is valid) does not put a unit's bursts into the same hours day after day (test `a_standing_field_changes_from_day_to_day`).
The number gives the branch and the Beta share together through the quantile function of the box's branching
distribution: all to the second child below `P(0/1)`, a Beta split up to `P(0/1) + P(x/(1-x))`, all to the first child
above (`SplitTables`, the Beta quantiles tabulated at 257 points per class from the regularised incomplete beta function,
DLMF 8.17.22). For independent uniform numbers this is the fitted distribution of every split (test
`the_field_mode_keeps_the_cascade_statistics`: share of the wettest hour, wet hours and 99th percentile within 2 to 5 % of
the sequential draws); two units with close numbers split their boxes alike. The draws are counter-based: the field's
nodes and the nugget are hashes (SplitMix64 output function) of the seed, season, level, day, node or unit and hour, so a
unit's hours do not depend on the other units or on the order of evaluation, and the GPU draws the same numbers.

The boxes of one level within a day are not independent for a unit: each sees the field where it has moved to, so two
boxes `dt` hours apart draw with the correlation of the field at `v dt` (times `1 - n`). In summer (`v / L` = 0.61 cells
an hour) two consecutive two-hour boxes of the finest level draw with a correlation of about 0.2, four-hour boxes with
almost none; in winter (1.2 cells an hour) the boxes are about independent. The fit assumes independent splits. With the
real field draws (test `the_field_draws_keep_the_statistics_of_a_unit`, one unit, 12 seeds of 30,000 days, field /
sequential) the share of dry hours on wet days is 0.6374 / 0.6375 in summer and 0.4853 / 0.4850 in winter, the mean share
of the wettest hour 0.4645 / 0.4655 and 0.3210 / 0.3208, the lag-1 autocorrelation of the hourly shares 0.1926 / 0.1964
and 0.3585 / 0.3583. The summer autocorrelation is 0.004 lower, less than the sampling error of that statistic over the 16
summers of one station (about 0.005), so the design keeps the motion.

Fit (`upstream-cli rain coherence --params TOML --fit 1`) on the twelve stations above, 2008-2023, days with at least
10 mm at both stations of a pair, six realisations of the cascade from the observed daily totals: grid search of `L` and
`n` per season on the mean correlation of the hours in five distance classes, `v` from the lag of the peak of the
cross-correlation of the hours within the day between 31 west-east pairs 40 to 112 km apart (0.0149 h/km in summer,
0.0076 h/km in winter; the fit refuses a speed the field cannot take, a slope of zero or below gives a standing field and
one hour over more than 200 km 200 km/h, each with a note). Values: `L` = 110 km, `n` = 0.10 in both seasons, `v` = 67
(summer) and 132 km/h (winter). The misfit is flat around the optimum: a fit with the field of before the daily keys gave
135 km and 0.15 for the winter.

| Distance (pairs) | Summer, stations | Summer, cascade | Winter, stations | Winter, cascade |
|---|---:|---:|---:|---:|
| 18 km (5) | 0.64 | 0.63 | 0.72 | 0.72 |
| 26 km (11) | 0.57 | 0.59 | 0.70 | 0.70 |
| 34 km (10) | 0.49 | 0.53 | 0.58 | 0.64 |
| 50 km (20) | 0.40 | 0.44 | 0.55 | 0.57 |
| 78 km (17) | 0.31 | 0.30 | 0.46 | 0.42 |

Independent draws give 0.04 (summer) and 0.12 (winter) at every distance. The lag is not reproduced: the boxes of the
cascade are fixed in the day and its finest split takes two hours, so a unit 67 km east of another does not draw its burst
an hour later; the simulated lag stays below 0.003 h/km for any speed from 0 to 150 km/h. The speed changes only the
correlation of a unit's consecutive boxes (above) and that of a unit with a unit `v dt` east of it `dt` hours later.

Shared storms (`storm_km2`, the mode before the field, used when a table has no `[storm_field]`, and as the fallback
when the units of a layer have no positions, for example a package without `origin_x` and `origin_y` in `terrain.json`,
with a warning on stderr; tables and saves of before load unchanged). All units of a headwater catchment up to this size draw from one random stream
(`subdaily::storm_streams`), so a burst falls on them in the same hours; other units draw independently. That gives a
correlation near 1 inside a catchment of 500 km2 (mean distance between two points about 11 km) and about 0 between
neighbouring catchments, against the stations' 0.64 at 18 km and 0.31 at 78 km.

## 2. Nesting

`Basin::subdaily` (`SubdailyLayer`): a list of nested units, the lag of each, a seed. Every day:

1. The day's precipitation of each nested unit is disaggregated; the hourly shares go to the land step.
2. **Infiltration excess** of the layered soil: with the shares, `sum_h (P s_h - F / 24)+` instead of the daily
   expectation `P exp(-F / P)` (Eagleson 1978; the daily formula is the expectation of the hourly one for exponential
   intensities over 24 hours, test in `soil.rs`). Convective bursts shed more water at the surface; the rest of the
   land step is unchanged.
3. **Storm-water basins** of a nested unit step by the hour (`DetentionBasin::step_hours`): the town runoff of the day
   in the rain's hourly shares, the throttle releasing `1 - exp(-1 / (24 T))` of the store each hour, spilling above the
   volume within the hour. The throttle now cuts the hourly urban peak (test
   `the_hourly_throttle_cuts_the_urban_peak`).
4. **Flash flood**, with `quick_paths` off (section 2.1 describes the paths): the quick part of the unit's local runoff (Lyne and Hollick 1979 digital filter, `a = 0.925`,
   Nathan and McMahon 1990) passes a linear reservoir with the unit's lag. The rise of the quick flow over its recession
   from the days before, at most the day's precipitation over the unit, enters in the rain's hourly shares; the
   recession and the rest (snowmelt) enter evenly over the day; the storm-water basins' outflow keeps its own hours. The
   lag is 0.6 times Giandotti's (1934) time of concentration `t_c = (4 sqrt(A) + 1.5 L) / (0.8 sqrt(H))` hours, at least
   one hour (`A` the area in km2, `L` the main stream length in km after Hack's (1957) law `1.4 A^0.6`, miles and square
   miles, `H` the unit's mean height above its outlet in m) plus 24 times the storage coefficient `k0` (days) of the unit's upper zone, from which the daily model
   releases its quick flow (mean residence times of reservoirs in series add). The instantaneous peak is the daily
   outflow of the unit plus the hourly deviation of the local quick flow from its daily mean. A flash flood (message)
   further needs at least `flash_rain_mm_h` (2 mm) in the wettest hour and the peak not before the first such hour.

   Until 2026-11-25 the whole quick flow followed the rain hours and the lag was the time of concentration alone. Most donors have `k0`
   near 2 days, so the daily model's quick flow was concentrated into 1 to 3 hours: peaks of the small units 3.7 times
   the eHYD instantaneous maxima on the country package, and flash floods after a trace of rain on days of snowmelt
   (validation entry "Hourly step: faults of the cascade, ...").

### 2.1 Quick flow by its paths

`quick_paths` in `subdaily.toml` replaces the single reservoir of point 4 (`upstream_sim::quickflow`). The land phase
returns surface runoff (infiltration excess, saturation excess, rain on frozen ground, runoff of sealed areas) and
the infiltration excess in it as separate fluxes (`Fluxes::surface_runoff`, `infiltration_excess`; outputs 16 and 17 of
the GPU land kernel). Every component is a linear reservoir `S' = I - S / K`, solved exactly per hour (Chow, Maidment and
Mays 1988, Applied Hydrology, section 8.5):

0. **Areal rain** (2026-12-16, `upstream_sim::areal_rain`). The cascade is fitted on stations, so its hours are those of a
   point; over a unit a burst is less concentrated. The hours that shape the quick flow are reduced by the areal
   reduction factor of the Flood Studies Report (NERC 1975; as `1 - 0.048 A^(0.36 - 0.01 ln A) / d^0.35`, Koutsoyiannis and
   Xanthopoulos 1999, checked against the values in Bell 1976, Institute of Hydrology Report 35) for one hour over that
   for a day, because the daily rain is an areal mean already: 0.85 on 100 km2, 0.90 on 25 km2. The water taken from an hour
   moves to the two hours beside it. The land phase (infiltration excess) keeps the point hours it is calibrated with, so
   the daily model does not change and the CPU and the GPU path stay one model.
1. **Surface runoff** passes one reservoir with 0.6 times Giandotti's time of concentration of the unit's own area
   (median 3.6 hours on the 10 km units, 2.0 hours on the 5 km units). Until 2026-12-17 it was Kirpich's (1940), fitted to
   fields of less than a square kilometre, which gives 1.7 and 1 hour; Giandotti's comes from catchments of 170 km2 and more. The
   infiltration excess falls in the hours above one effective capacity `f` with `sum (P_h - f)+` equal to the day's
   excess; the rest follows the hours of the rain, melt is even over the day.
2. **Upper-zone quick flow** passes a store with the calibrated `k0`, then the reservoir of point 1. The input of the
   store is the water that entered the daily store, recovered from its outflow. The scheme of point 4 sends the outflow
   of the daily store through `24 k0` hours once more, which delays it twice. The coefficient of the hourly store is not
   `k0` itself (2026-12-16): the daily store takes the day's input at once and releases `1 - exp(-1/k0)` of it on the same
   day, an hourly store fed over the day releases less. `quickflow::even_input_k` gives the coefficient `K` with the same
   release for an even input, `1 - K (1 - exp(-1/K)) = 1 - exp(-1/k0)` (`k0` = 2 days: `K` = 0.9 days); both stores then hold
   the same water at the end of such a day.
3. **Karst**: in the karst share of a unit both components pass the conduits with the calibrated conduit coefficient.
4. **Network**: the hourly quick flow of the units upstream passes each reach by Muskingum-Cunge with the channel
   geometry of `upstream_sim::channel` (celerity `(5/3) v` at the mean discharge of the run so far, renewed once a year;
   slope from the outlet elevations); the unit's own quick flow joins at the outlet, since the lag of point 1 covers
   its way. The velocity of the daily routing is not used: fitted at a daily step it also stands for hillslope and
   small-channel storage (0.10 to 0.20 m/s in seven of the twelve country donors, near the lower bound 0.1), so a
   10 km reach would hold a flood wave for a day. A water body passes only the share of the flow that bypasses it.

The hours of a unit are its daily outflow plus the deviation of the quick flow from its mean of the day, reduced as a
whole where an hour would fall below zero. The daily outflow of every unit is therefore that of the daily model bit for
bit (test `quick_flow_paths_keep_the_daily_model`). The paths add no calibrated parameter.

Reaches that do not feed each other are routed four at a time (`channel.rs`, `RouteBatch`), here and in the daily network
(`river.rs`): the steps of one reach wait for each other, those of different reaches do not. The results have the bits of the
single routing (test `a_batch_routes_every_reach_bit_for_bit_as_alone`).

The river network itself stays daily. Units without nesting, and basins without the layer, run the daily
model unchanged (test `nested_units_shed_more_storm_runoff_and_keep_the_balance`: water balance closed, an unnested
unit identical).

## 3. In the game

- `regions/common/subdaily.toml`: every unit is nested on both computing paths since 2026-11-25 (before: the units up
  to 150 km2 and the towns with storm-water basins on the CPU path, every unit on the GPU path), so both paths run one
  model and one parameter set, calibrated with the hourly step (`docs/modules/calibration.md`, "Hourly step"). In
  previews on the GPU the cascade runs on the GPU (same hours as the CPU). On the country package the passive run 1950-2019 on the
  CPU path takes 318 s with every unit nested and 317 s with the small units only; on the Ybbs at Greimpersdorf the run
  to 2019 took 5.6 s instead of 4.6 s against no nesting.
- Flash floods: rain of at least `flash_rain_mm_h` in the wettest hour (section 2).
- Season message "Flash flood" (an hourly peak of at least 0.5 m3/s per km2 of upstream area and 1.5 times the day's
  mean), inspector rows of the Rivers view (the season's highest hourly peak; for towns with basins the hourly inflow
  and the throttled outflow), and the chart "Highest hourly peak of the season" (the day's flow hour by hour against its
  daily mean, the basins' inflow and outflow).

## 4. Validation

Mean annual maxima 2006-2019 (`actions::subdaily_tests::measure_flash_flood_peaks_against_ehyd`, ignored) against
eHYD (monthly maxima of the instantaneous flow and daily means, CC BY 4.0):

| Gauge (unit) | Hourly peak m3/s | Observed instantaneous | Daily, simulated | Daily, observed | Median ratio, simulated | Observed |
|---|---:|---:|---:|---:|---:|---:|
| Ois at Lunz am See, 117.9 km2 (unit 21, 114.1 km2) | 76.0 | 96.2 | 48.9 | 61.5 | 1.51 | 1.62 |
| Kleine Ybbs at Ybbsitz, 98.5 km2 (unit 15, 107.6 km2) | 74.5 | 67.5 | 34.2 | 34.2 | 2.22 | 1.92 |

Nothing of the peaks was tuned (the lag from Giandotti and Hack, the filter constant from the literature). The ratio of the
peak to the daily maximum is within 7 % (Ois) and 16 % (Kleine Ybbs) of the observed; the level follows the daily
model (Ois 20 % low in both). The outlet runoff changes by 0.1 %.

This table is the state before the parameters were calibrated with the hourly step (2026-11-24); those parameters flattened
the peaks (ratio 1.03 to 1.06). With the quick-flow paths and the shared storms (2026-12-15, section 2.1) the Greimpersdorf
package gives 1.31 at Lunz and 1.25 at Ybbsitz in 2001-2019, observed 1.47 and 2.03. In the country the median ratio of
110 gauges with 150 to 1,000 km2 is 1.64 in 2006-2019 (observed 1.56, before 1.02); 19 smaller gauges overshoot (2.35,
observed 1.69). With the areal reduction and the lag of Giandotti (2026-12-17) the ratios are 2.02, 1.54 and, above 1,000 km2, 1.19
(observed 1.69, 1.56 and 1.26); the annual daily maxima above 150 km2 stay 10 to 20 % low, and the peaks with them. Tables by
period and size: validation entry of 2026-12-16 "Groundwater divides, ..." and "Flood peaks: surface runoff and upper-zone quick flow with
their own time constants". The moving storm field (2026-12-18) leaves the daily model and the median KGE unchanged and the
ratios within the spread of the random seeds below 1,000 km2 (validation entry "Moving storm field of the rain cascade").
On the adopted country sets (2026-12-20: main's sets with channel routing, local stores and the 07:00 rain day) the field
raises the mean annual hourly maxima of 400 to 10,000 km2 in 1976-1992 from 0.84 and 0.87 of the observed to 0.90 and 0.90 and
lowers the hourly-to-daily ratio below 150 km2 from 1.86 to 1.65 (observed 1.52); it is adopted. 150 to 400 km2 stay at 0.80.

## 5. Limits

- The storm field correlates the units' hours by distance, but its pattern moves only between the boxes of the cascade,
  which are fixed in the day: a storm does not reach the eastern units later within the day (observed about an hour per
  67 km in summer, section 1). The areal reduction (section 2.1) is that of the single unit, not of the catchment above a
  gauge.
- On the flood peaks the field changes little against the shared storms (validation entry "Moving storm field of the rain
  cascade"): on the adopted sets the peaks of 400 to 10,000 km2 rise by 0.03 to 0.06 of the observed towards it; the rivers of
  150 to 400 km2 stay at 0.75 to 0.81 of the observed peaks.
- With `quick_paths` off the instantaneous peak adds only the local quick flow: peaks arriving from units upstream
  within the same day are not routed by the hour.
- With `quick_paths` on, the rain runoff of glaciers is not in the hourly paths, karst units are damped by the conduit
  coefficient, whose lower bound is 0.5 days, and a donor with little water above the upper-zone threshold (`k0` and
  the threshold at their upper bounds) has little quick flow to shape: its flood leaves as interflow, even over the
  day.
- Snowmelt keeps its daily rate; the hourly shares act on rain.
- The storm-water basins of 1950s towns are tiny (almost no sealed area), so the throttle shows only in later decades.
