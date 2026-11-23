# Validation log

Results of the simulation against observations, newest first. Scores are daily KGE and NSE
(Kling-Gupta and Nash-Sutcliffe efficiency, 1 = perfect). Calibration by DDS on 1963-1992,
validation on 1993-2023, unless stated. Gauge: Ybbs at Opponitz (eHYD HZB 207654,
506.9 km2).

## 2026-11-23: drought low flows fixed (Ybbs at Greimpersdorf)

Two changes against the too-low drought flows:

1. Geology: polygons without lithology (a third of the catchment: Quaternary alluvium,
   Molasse, Flysch) now keep their legend class, and `regions/austria/lithology_aquifer.csv`
   gives every class a conductivity and specific yield (textbook midpoints, estimated);
   `build_aquifer_spatial` keeps that pattern and calibrates one level.
2. Objective `kge-logkge-mam7`: mean of KGE, KGE(log) and 1 - |MAM7 sim/obs - 1|.

| Set-up | Val. KGE | Val. NSE | Val. NSE(log) | MAM7 cal. sim/obs | MAM7 val. sim/obs |
|---|---|---|---|---|---|
| Uniform aquifer, KGE + KGE(log) | 0.890 | 0.78 | 0.75 | 7.84 / 9.28 | 7.35 / 9.65 |
| Spatial aquifer, KGE + KGE(log) | 0.892 | 0.78 | 0.76 | 7.88 / 9.28 | 7.41 / 9.65 |
| Spatial aquifer, KGE + KGE(log) + MAM7 | 0.887 | 0.77 | 0.76 | 9.28 / 9.28 | 9.05 / 9.65 |

The spatial aquifer alone does not raise the drought flows; the objective does, at a cost
of 0.005 KGE: the calibration moves to a slow karst matrix (660 days instead of 92) and a
longer aquifer drain time (111 days). Validation MAM7 is now 6 % low instead of 24 %.
Springs: 0.68 and 0.68. The catchment configurations now use this objective and the
aquifer table.

## 2026-11-23: water use and drought low flows (Ybbs at Greimpersdorf)

Population 2023 (71,174 people, GHS-POP scaled to Statistik Austria municipal totals) and
the Austrian water-use parameters (`regions/austria/water_use.toml`) give a demand of
12,875 m3/day at the points of use and 14,833 m3/day of withdrawals including network
losses, supplied from springs, then wells, then rivers, without shortage. Effect at the
outlet, 1979-2023: mean 31.36 m3/s instead of 31.40, lowest 7-day mean 3.90 instead of
3.92 m3/s.

Open issue: drought low flows are too low. Lowest 7-day means, observed versus simulated:
2003 6.7 / 4.6, 2015 7.4 / 4.7, 2018 6.5 / 4.4 m3/s; over 1979-2023 6.3 / 3.9 m3/s. The
5 % exceedance flow is close (9.3 / 8.5 m3/s). The slow groundwater of the valley gravels
is the likely missing store; spatial aquifer properties (GLHYMPS) are the next step.

## 2026-11-23: second catchment (Ybbs at Greimpersdorf) and snow models

Ybbs at Greimpersdorf (eHYD 207688, 1117 km2), built from
`regions/austria/catchments/ybbs-greimpersdorf.toml` with `pipeline/build_region.py`:
5 km units, aquifer, karst (65.6 % carbonate by area), Penman-Monteith forcing package from
1950, objective KGE + KGE(log), 3000 DDS runs (200 s). The record starts in 1977.

| Period | KGE | NSE | NSE(log) | KGE(log) |
|---|---|---|---|---|
| Calibration 1979-2000 | 0.86 | 0.75 | 0.78 | 0.89 |
| Validation 2001-2023 | 0.89 | 0.78 | 0.76 | 0.87 |

Springs (independent): Reithbachquelle 0.65, Steinbachquelle 0.69 (normalised KGE). The
set-up carries over from the karst headwater to the larger mixed catchment without changes
to the code.

Snow layer on Opponitz, published Pellicciotti et al. (2005) constants (hourly values
converted to daily, snow parameters not calibrated), land and karst parameters
recalibrated: validation KGE 0.82, NSE 0.68, NSE(log) 0.65; worse than the calibrated
degree-day snow (0.84 / 0.72 / 0.71). The radiation-aware models need their melt factors
calibrated for daily steps before they can replace the degree-day routine.

## 2026-11-23: combined objective for low flows

Same set-up as below (5 km, aquifer, karst, Penman-Monteith from 1950), calibrated on the
mean of KGE(Q) and KGE(log Q) instead of KGE(Q):

| Objective | Val. KGE | Val. NSE | Val. NSE(log) | Springs KGE |
|---|---|---|---|---|
| KGE | 0.836 | 0.72 | 0.52 | 0.65 / 0.71 |
| KGE + KGE(log) | 0.839 | 0.72 | 0.71 | 0.71 / 0.67 |

Low flows improve strongly without losing the flood fit. Use `--objective kge-logkge`.

## 2026-11-23: forcing package in Rust, Penman-Monteith per unit

`upstream-cli forcing` builds the daily forcing per unit in Rust: SPARTACUS precipitation
and temperature from 1961, ERA5-Land scaled per unit and month (overlap 1961-1990) before,
ERA5-Land vapour pressure, radiation and wind throughout. Independent check 1991-2020,
catchment mean: precipitation bias -3.7 %, daily r 0.76, 30-day r 0.92, t_max bias 0.00 C
(same as the earlier Python merge per band).

5 km units with aquifer and karst, 3000 DDS runs (227 s), simulation from 1950-01-02:

| PET and forcing | Cal. KGE / NSE / NSE(log) | Val. KGE / NSE / NSE(log) | Springs KGE |
|---|---|---|---|
| Hargreaves, SPARTACUS from 1961 | 0.85 / 0.70 / 0.59 | 0.78 / 0.68 / 0.60 | 0.67 / 0.71 |
| Penman-Monteith per unit, package from 1950 | 0.85 / 0.70 / 0.45 | 0.81 / 0.71 / 0.50 | 0.65 / 0.72 |

Penman-Monteith improves the validation KGE (0.81 versus 0.78) and keeps the springs, but
low flows get worse (NSE of log flow 0.50 versus 0.60): the calibration moved to a fast
matrix (50 days instead of 931) and a large field capacity (542 mm). Calibrating on KGE
alone underweights low flows; a combined objective (KGE plus KGE of log flow) is the next
check. Rain and snow correction 1.13 and 1.29.

## 2026-11-23: karst and springs

5 km units with aquifer and karst. Karst share per unit from the GeoSphere Austria
geological base map 1:500,000 and `regions/austria/lithology_karst.csv`: the upper Ybbs is
98.9 % carbonate rock. Calibration on river discharge only (3000 DDS runs, 166 s); the two
karst springs inside the catchment (eHYD Reithbachquelle 395590, 1996-2022, and
Steinbachquelle 395608, 1999-2022) are an independent check. Spring series are compared
after dividing by their means, because the springs' catchment areas are unknown.

| Karst input | River cal. KGE | River val. KGE | Reithbach KGE (r) | Steinbach KGE (r) |
|---|---|---|---|---|
| Percolation only | 0.84 | 0.80 | 0.07 (0.42) | -0.08 (0.31) |
| All soil outflow (fast runoff, interflow, percolation) | 0.85 | 0.78 | 0.67 (0.75) | 0.71 (0.77) |

With percolation capped at a few mm per day the simulated springs were far too smooth
(variability ratio 0.17 to 0.27). Routing everything that leaves the soil into the karst,
as karst has hardly any surface runoff, fixes the spring dynamics without using spring
data in the calibration. Calibrated karst: conduit fraction 0.78, conduit time constant
1.0 day, matrix time constant 931 days (near the upper bound of 1000). Implied spring
catchments: 6 km2 (Reithbach) and 13 km2 (Steinbach).

## 2026-11-23: rain correction factor

Elevation bands, 3000 DDS runs, new parameter `rain_correction` (bounds 1.0 to 1.3):

| PET | Calibration KGE / NSE | Validation KGE / NSE | Rain / snow correction | Field capacity |
|---|---|---|---|---|
| Penman-Monteith | 0.82 / 0.64 | 0.79 / 0.61 | 1.12 / 1.35 | 262 mm |
| Hargreaves | 0.82 / 0.64 | 0.76 / 0.59 | 1.20 / 1.37 | 163 mm |

The parameters leave their bounds and become physically plausible (snow correction below
its maximum, field capacity 262 mm instead of the 50 mm minimum). The fit barely changes:
calibration KGE rises by 0.01, validation falls by 0.02 because simulated variability is
too high in 1993-2023 (alpha 1.13). Hargreaves needs a 20 % rain correction to offset its
higher PET; Penman-Monteith with 12 % is the more consistent pair. Long-term
Penman-Monteith run: P 1590 mm (uncorrected), ET 610 mm, Q sim 1240 mm, Q obs 1233 mm.

## 2026-11-23: Penman-Monteith, 1950 start, groundwater coupling

| Model | PET | Calibration KGE / NSE | Validation KGE / NSE |
|---|---|---|---|
| Elevation bands | Hargreaves | 0.81 / 0.62 | 0.80 / 0.62 |
| Elevation bands | Penman-Monteith | 0.81 / 0.63 | 0.80 / 0.62 |
| 5 km units, lower zone | Hargreaves | 0.84 / 0.68 | 0.82 / 0.71 |
| 5 km units, aquifer | Hargreaves | 0.84 / 0.68 | 0.82 / 0.70 |
| 1 km units, lower zone | Hargreaves | 0.85 / 0.70 | 0.83 / 0.72 |
| 1 km units, band parameters, not recalibrated | Hargreaves | 0.82 / 0.68 | 0.87 / 0.74 |

Findings:

- Penman-Monteith gives a long-term PET of 611 mm and actual evapotranspiration of 520 mm a
  year, plausible for the Austrian pre-Alps, but the fit does not improve over Hargreaves.
  The observed balance leaves only P - Q = 357 mm for evapotranspiration, so the
  calibration raises the snow correction to its upper bound (1.49) to add water. The more
  likely cause is gauge undercatch in SPARTACUS precipitation, which is not corrected.
  Next step: a rain correction factor alongside the snow correction.
- Field capacity and the baseflow storage coefficient sit at their bounds in all runs. The
  uniform aquifer does not change this; spatial aquifer properties (karst versus valley
  fill) are the next step.
- 1953-1960, forced by ERA5-Land scaled to SPARTACUS per band and month (Penman-Monteith
  parameters): KGE 0.68, NSE 0.57, runoff 13 % low (beta 0.87). 1961-1970 with SPARTACUS:
  KGE 0.81. The early campaign years are usable but less accurate.
- ERA5-Land scaled to SPARTACUS, independent check 1991-2020: precipitation bias -1 to
  -6 % per band, monthly correlation 0.93, daily 0.75; temperature bias below 0.3 K,
  daily correlation 0.98.
