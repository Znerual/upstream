# 2026-12-15: Flood peaks: surface runoff and upper-zone quick flow with their own time constants

Branch `sim/surface-runoff` (`docs/modules/subdaily.md`, section 2.1; `soil.md`; `calibration.md`, "Hourly step").
Peaks: `flood_peaks`, mean annual maxima against eHYD instantaneous maxima and daily means (CC BY 4.0).

### 1. Why the peaks were flat

- **The network.** A unit's hourly peak held only its own quick flow. The units of the Ois (18 of 114 km2 of its own) and
  the Kleine Ybbs (32 of 108 km2) lie below others whose hours were never passed on.
- **Double delay.** The daily model's quick flow, already delayed by `k0`, passed a reservoir of `24 k0` hours again.
- **Routing velocity.** With the velocity of the daily routing (0.10 to 0.20 m/s in seven of twelve donors) a first version
  raised the ratio of the 150 to 1,000 km2 gauges only from 1.02 to 1.07. The channel celerity is used instead.
- **Surface runoff alone** does not explain the Ybbs packages: they shed almost no infiltration excess, and the karst
  conduits (0.6 to 1 day) hold the quick flow. The earlier conclusion holds for the country, not for these two gauges.

### 2. Ybbs packages (stored parameter sets, no recalibration)

Median ratio of the hourly peak to the daily maximum; periods are the package's calibration and validation years:

| Gauge (Greimpersdorf package) | 1979-2000 observed | before | now | 2001-2019 observed | before | now |
|---|---:|---:|---:|---:|---:|---:|
| Ois at Lunz | 1.55 | 1.02 | 1.24 | 1.47 | 1.03 | 1.31 |
| Kleine Ybbs at Ybbsitz | - | - | - | 2.03 | 1.04 | 1.25 |
| Ybbs at Opponitz | 1.45 | 1.00 | 1.20 | 1.46 | 1.01 | 1.22 |
| Ybbs at Greimpersdorf | 1.33 | 1.00 | 1.23 | 1.49 | 1.00 | 1.30 |

Daily KGE (calibration / validation): Opponitz 0.824 / 0.858 before, 0.823 / 0.857 now; Greimpersdorf 0.843 / 0.869
before and now. The paths leave the daily flows unchanged; the small change comes from the shared storms.

### 3. Goellersbach

`infiltration_capacity_mm` was bounded at 500 mm/day. The daily formula reads it as capacity times hours with rain
(about 7), the hourly step as 24 times the capacity: 71 against 21 mm/h. The old daily set (202 mm/day) gave -3.83 / -5.53
on the hourly step; with the same set and 1,800 mm/day 0.644 / 0.610. New bound 1,800 mm/day (75 mm/h, Leitinger et al.
2010). Recalibrated, share 0: 0.609 / 0.608, against 0.539 / 0.095 (hourly, old bound) and 0.646 / 0.607 (daily model). The
other two seeds reach 0.407 and -0.253 in validation. With the share of 0.15 that the donor uses (section 4) seed 3 gives
0.589 / 0.600 and the other two -0.533 and -0.023: the catchment remains weakly identified, and the fit rests on one seed. Raising the bound
alone, without recalibration, raised the validation KGE of seven of eight other donors.

### 4. Share of saturation excess

With the higher capacity the infiltration excess no longer makes the country's peaks (ratio at 150 to 1,000 km2, 1976-1992:
1.33 with the old sets, 1.15 with 1,500 mm/day, observed 1.46). `saturation_runoff_share` was chosen on 1976-1992 (125
gauges, provisional sets with 1,500 mm/day), by the mean absolute error of the log ratio and of the log peak:

| Share | 0 | 0.10 | 0.15 | 0.25 | 0.50 |
|---|---:|---:|---:|---:|---:|
| Ratio | 0.246 | 0.174 | **0.171** | 0.213 | 0.353 |
| Peak | 0.569 | 0.482 | 0.449 | 0.423 | 0.477 |

0.15 has the best ratio and the lowest sum. Nothing was fitted to 2006-2019, but the years were not unseen: they were
computed in every run, and the weak result of the first routing (section 1) was noticed on them.

### 5. Donors

Nine donors recalibrated (three seeds, batch 4, share 0.15, bound 1,800), chosen by the seed step. KGE calibration /
validation of the chosen seed against the stored hourly set on the same code:

| Donor | Seed | Stored | New |
|---|---:|---:|---:|
| Goellersbach | 3 | 0.539 / 0.095 | 0.589 / 0.600 |
| Lafnitz | 3 | 0.716 / 0.651 | 0.766 / 0.683 |
| Gurk | 1 | 0.853 / 0.801 | 0.855 / 0.815 |
| Liesing | 1 | 0.821 / 0.622 | 0.836 / 0.623 |
| Bregenzerach | 3 | 0.884 / 0.845 | 0.865 / 0.848 |
| Kamp | 2 | 0.800 / 0.832 | 0.793 / 0.850 |
| Grosse Rodl | 3 | 0.796 / 0.680 | 0.778 / 0.717 |
| Kainach | 3 | 0.742 / 0.758 | 0.723 / 0.772 |
| Traun | 3 | 0.893 / 0.874 | 0.903 / 0.883 |

The Oetztal donor keeps its daily recipe; its capacity was converted to the hourly reading (272 to 934 mm/day, share
0.15: 0.922 / 0.918 against 0.919 / 0.919). The Ybbs packages, recalibrated with the new bound, did not gain (best
objective 0.8882 against 0.8922 at Opponitz, 0.9058 against 0.9037 at Greimpersdorf with lower floods) and keep their sets.
The two foreign zones were not recalibrated and still sit at the old bound.

### 6. Country

`flood_peaks`, country package, CPU path (GPU path equal to three digits). Before: old scheme and sets; now: paths, shared
storms, new donors. Both before the merge of main `09e391f`:

| Period, upstream area | Gauges | Ratio observed | before | now | Peak / observed before | now | median ln error before | now |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1976-1992, up to 150 km2 | 11 | 1.36 | 1.03 | 1.77 | 0.69 | 1.19 | 0.54 | 0.29 |
| 150 to 1,000 km2 | 89 | 1.46 | 1.02 | 1.39 | 0.66 | 0.82 | 0.56 | 0.44 |
| 1,000 to 10,000 km2 | 25 | 1.25 | 1.00 | 1.13 | 0.60 | 0.71 | 0.51 | 0.34 |
| 2006-2019, up to 150 km2 | 19 | 1.69 | 1.09 | 2.35 | 0.90 | 1.22 | 0.52 | 0.39 |
| 150 to 1,000 km2 | 110 | 1.56 | 1.02 | 1.64 | 0.62 | 0.87 | 0.60 | 0.37 |
| 1,000 to 10,000 km2 | 33 | 1.26 | 1.00 | 1.22 | 0.61 | 0.72 | 0.50 | 0.33 |

The smallest gauges now overshoot the ratio. Units served by Goellersbach (2.9 against 1.8) and Liesing (2.9 against 1.5)
are the worst; areal reduction of the rain is missing.

Repeated on the merged code and the country package of that day (glacier balance table included), CPU path, the new state
gives the same figures within 0.02; the state before was not run again.

Daily KGE of the country on the merged code (median, gauges with ten years), old sets and hours against new:
1963-1992 0.658 and 0.665 (170 gauges), 1993-2023 0.619 and 0.619 (219); 132 of 219 gauges better in validation. Before the
merge: 0.659 and 0.666, 0.619 and 0.619. Not every region gains. Gauges served by the Liesing donor fall from 0.681 to
0.651 and from 0.532 to 0.485, those of the Traun from 0.636 to 0.603 and from 0.676 to 0.662, those of the Gurk from 0.583
to 0.564 in validation; Goellersbach (0.519 to 0.596), Bregenzerach (0.659 to 0.708) and Lafnitz (0.547 to 0.585) gain.

### 7. Run time

`season_bench`, before the merge, seconds per season, mean of alternating repeats on a quiet machine (the country: two
repeats each). Not repeated on the merged code.

| Package, path | Before | Now |
|---|---:|---:|
| Greimpersdorf, CPU | 0.0199 | 0.0205 |
| Greimpersdorf, GPU | 0.045 | 0.048 |
| Country, CPU | 1.31 (1.28, 1.34) | 1.32 (1.17, 1.47) |
| Country, GPU | 1.25 (1.23, 1.28) | 1.46 (1.58, 1.34) |
