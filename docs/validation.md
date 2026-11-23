# Validation log

Results of the simulation against observations, newest first. Scores are daily KGE and NSE
(Kling-Gupta and Nash-Sutcliffe efficiency, 1 = perfect). Calibration by DDS on 1963-1992,
validation on 1993-2023, unless stated. Gauge: Ybbs at Opponitz (eHYD HZB 207654,
506.9 km2).

## 2026-11-23: Ybbs at Opponitz with the drought objective and the aquifer table

Rebuilt and recalibrated with `pipeline/build_region.py --steps calibrate,display` (5 km
units, aquifer with lithology pattern, karst, Penman-Monteith from 1950, degree-day snow,
objective KGE + KGE(log) + MAM7, 3000 DDS runs):

| Period | KGE | NSE | NSE(log) | MAM7 sim/obs |
|---|---|---|---|---|
| Calibration 1963-1992 | 0.823 | 0.70 | 0.71 | 5.60 / 5.60 |
| Validation 1993-2023 | 0.852 | 0.73 | 0.70 | 6.09 / 6.03 |

Best validation so far for this gauge (before 0.839); drought low flows within 1 %.
Springs 0.69 and 0.67. The game package in data/export/ybbs-opponitz uses these
parameters.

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

## 2026-11-23: why the snow layer scored below the degree-day routine (Ybbs at Opponitz)

Question: with calibrated melt factors the snow layer (Pellicciotti, KGE 0.775 calibration,
0.804 validation) stayed clearly below the degree-day routine (0.834 / 0.839) although it has
more free parameters. Same set-up as below (units-200, aquifer, karst, objective KGE +
KGE(log), 5000 DDS runs, runs in `data/processed/ybbs-opponitz/snowdiag/`).

Findings, ranked by effect:

1. **Bug: the calibrated melt factors were never used.** `simulate_basin` built the snow layer
   from the undecoded base parameters; `decode_snow` was called only for the spring series.
   All earlier `--snow` calibrations therefore simulated the published hourly constants
   converted to daily units (Pellicciotti TF 1.2, SRF 2.6, TT 1 C) while DDS moved only the
   land parameters; the "calibrated" melt factors in `params-basin-karst-snow.txt` were
   random-walk values that influenced only the spring comparison. Fixed (test:
   `snow_melt_parameters_in_the_vector_reach_the_simulation`). This explains the whole gap
   to the degree-day run and also the earlier statement that the radiation models "need
   calibrated melt factors": they were calibrated only on paper.
2. **Bug: precipitation correction before the partition.** The layer multiplied precipitation by
   a rain-fraction-weighted correction and then split the result into rain and snow again,
   so the rain fraction entered twice inside the transition band (-3 to 1.9 C). `SnowParams`
   now has `rain_correction` and `snow_correction`, applied after the partition (as in the
   land routine); `Basin::with_snow` copies them with the thresholds. Effect on its own is
   small; it is needed for the equivalence below.
3. **Liquid holding and refreezing are not neutral.** The layer defaults to holding 5 % of the
   solid water and refreeze factor 0.05, uncalibrated. Degree-day melt in the layer
   (`--snow degree-day-layer`, factor and threshold from the land vector) with holding and
   refreezing zero reproduces the land routine exactly (calibration KGE 0.834, validation
   0.838, identical to the land path; basin test
   `degree_day_snow_layer_reproduces_the_land_routine`). With the defaults, the same
   parameters score 0.826 / 0.827 and, recalibrated, 0.828 / 0.836: holding costs about 0.007
   calibration KGE and 0.025 NSE(log). A daily lumped model with a soil store does not
   benefit from a pack holding water.
4. **The data do not support a radiation term here.** After the fix and with holding and
   refreezing off, the calibrated Pellicciotti shortwave factor is 0.002 to 0.005 mm per MJ
   (published daily conversion 2.6, bound 0 to 4), the Hock radiation factor 0.0002 (bound
   0 to 0.05), threshold 0.01 to 0.03 C: the optimum is temperature-index melt with
   TF 1.7 mm per K and day (land degree-day factor 1.87, threshold 0.35). Parameters are
   interior, not at bounds; more DDS evaluations do not change this (15,000 runs: degree-day
   0.836 / 0.832, Pellicciotti 0.837 / 0.829 calibration / validation KGE). Plausible
   reasons: units are 20 to 30 km2 at one mean elevation with ERA5-Land radiation (9 km, no
   slope, aspect, shading or forest canopy; terrain factor 1), and daily discharge of a
   karst catchment smooths melt timing.
5. **Energy balance has too much melt and sublimation.** Uncalibrated, it melts early (March
   melt 133 mm versus 99 mm for degree-day, May 18 versus 45 mm; discharge bias May -26 %,
   January -11 %), sublimates about 34 mm per year (ET 635 versus 601 mm) and scored 0.798 /
   0.832 (calibration / validation KGE). With roughness length and fresh and aged albedo
   calibrated (`snow_roughness_m`, `snow_albedo_fresh`, `snow_albedo_aged`; new) it reaches
   0.828 / 0.839; the optimum wants an almost constant albedo of 0.82 to 0.85 (aged albedo at
   the upper bound 0.85), roughness 3.8 mm: it suppresses shortwave and turbulent melt, i.e.
   the same message as 4.
6. **No error in forcing or units.** ERA5-Land radiation is in MJ m-2 day-1 (mean 11.9, April to
   August 16.5 to 19.4), vapour pressure kPa, wind 1.3 m s-1, pressure from elevation, day
   of year and latitude per unit correct; temperature is the mean of tmin and tmax on both
   paths. Calibration setup: the land degree-day factor and threshold stay in the DDS vector
   on the snow path and are searched without effect (two wasted dimensions of 22 to 25).

Results, calibration 1963-1992 / validation 1993-2023 (KGE / NSE / NSE(log)); springs are the
normalised KGE of Reithbachquelle / Steinbachquelle:

| Snow model | Calibration | Validation | Springs |
|---|---|---|---|
| Degree-day, land routine | 0.835 / 0.70 / 0.73 | 0.836 / 0.72 / 0.71 | 0.71 / 0.67 |
| Degree-day layer, holding 0.05, refreezing 0.05 | 0.828 / 0.69 / 0.71 | 0.836 / 0.71 / 0.70 | 0.67 / 0.67 |
| Pellicciotti, holding 0.05, refreezing 0.05 | 0.827 / 0.69 / 0.70 | 0.833 / 0.71 / 0.69 | 0.71 / 0.66 |
| Pellicciotti, no holding or refreezing | 0.838 / 0.69 / 0.73 | 0.818 / 0.70 / 0.70 | 0.65 / 0.69 |
| Pellicciotti, no holding, 15,000 runs | 0.837 / 0.70 / 0.73 | 0.829 / 0.71 / 0.71 | 0.68 / 0.68 |
| Hock, no holding or refreezing | 0.837 / 0.69 / 0.72 | 0.829 / 0.71 / 0.71 | 0.66 / 0.69 |
| Energy balance, uncalibrated, holding 0.05 | 0.798 / 0.61 / 0.61 | 0.832 / 0.69 / 0.63 | 0.69 / 0.62 |
| Energy balance, calibrated albedo and roughness, no holding | 0.828 / 0.66 / 0.68 | 0.839 / 0.71 / 0.67 | 0.70 / 0.63 |

Seasonal bias of mean discharge, 1963-2023 (degree-day / Pellicciotti without holding):
March +10.8 / +8.8 %, April +5.7 / +3.6 %, May -12.6 / -13.0 %, September to November
+17 to +25 / +16 to +23 %: the May deficit and the autumn excess are common to every melt
model and come from the groundwater and soil side, not from snow.

Conclusion: with the bugs fixed, the radiation-aware snow layer matches the degree-day
routine in calibration and is about 0.01 below it in validation for Pellicciotti and Hock
(0.818 to 0.829 versus 0.836; the extra radiation term fits noise), and the calibrated energy
balance equals it in KGE (0.839) with lower NSE(log). Nothing in this catchment favours the
radiation models, so the land degree-day routine stays the default. Use the snow layer when a
process the degree-day routine lacks is needed (sublimation, albedo, climate-change
response to radiation) and then with `--snow-holding 0 --snow-refreeze 0` until those two are
calibrated or justified. Radiation melt needs slope, aspect and canopy corrections of the
forcing before it can pay off. New CLI options: `--snow degree-day-layer`, `--snow-holding`,
`--snow-refreeze`, `--water-series FILE` (basin-mean snow, rain, snowfall, melt, ET and runoff
per day).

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

## 2026-11-23: lake outflow, Traun at Steeg (Seeausfluss) below the Hallstaetter See

Catchment `traun-steeg` (eHYD HZB 205146, 615.2 km2, daily discharge 1951-2023, DEM catchment
615.2 km2, 25 units of 5 km). Water bodies (`waterbodies` step, HydroLAKES + GDW + GLOBathy), four
placed on the network: Hallstaetter See (unit 9 = outlet unit, source catchment 588 km2, snapped
593.3 km2, snapped 71 m), Grundlsee, Altausseer See and the Gosausee reservoir (1911, hydropower
rule curve; 25.5 Mm3). Wolfgangsee and two small lakes lie outside the catchment. Calibration
1963-1992, validation 1993-2023, 3000 DDS evaluations, objective KGE + log-KGE + MAM7, aquifer and
karst, Penman-Monteith:

| Run | Cal. KGE | Val. KGE | Val. NSE | MAM7 sim/obs (val.) | velocity | log10 K (m/s) |
|---|---|---|---|---|---|---|
| With water bodies, calibrated | 0.905 | 0.885 | 0.781 | 6.72/7.22 | 2.93 m/s | -5.37 |
| Without water bodies, same parameters | 0.794 | 0.734 | 0.520 | 5.49/7.22 | | |
| Without water bodies, recalibrated | 0.903 | 0.883 | 0.775 | 6.54/7.22 | 0.46 m/s | -2.49 |

Outflow dynamics 1963-2023 (same parameters, with and without the lakes; observed in the first
row): mean annual maximum 202 m3/s (observed), 185 (with), 249 (without); day-to-day
autocorrelation 0.917, 0.962, 0.891; coefficient of variation 0.93, 0.91, 1.07. The lakes cut the
mean annual flood peak by 26 % and bring the variability back to the observed value; the water
body is the only change between the two runs, and without it the KGE drops by 0.11 to 0.15.
Findings:

- A recalibration without the lake reaches the same KGE, but only by moving two river and aquifer
  parameters to implausible values: the flow velocity falls from 2.9 to 0.46 m/s and the
  hydraulic conductivity of the aquifer rises by three orders of magnitude, so the calibration
  imitates the lake's damping with the river and the aquifer. With the lake the parameters stay
  where the Ybbs catchments put them (karst conduit and matrix constants of the same order).
- Lake level (eHYD water level at the Seeausfluss gauge, 1977-2016 with 14,426 days; compared as
  levels above the lowest point against the gauge in cm, no level was calibrated): correlation of
  daily levels 0.91; standard deviation 0.41 m simulated against 0.35 m observed; 5-95 % range
  1.26 against 1.06 m (regression slope 0.76); monthly mean anomalies follow the observed seasonal
  cycle to within 0.07 m (lowest in winter -0.35 against -0.28 m, highest in May +0.43 against
  +0.45 m). The weir is derived from the HydroLAKES mean outflow and a 0.5 m design head, with no
  data of the real outlet.
- HydroLAKES volume of the Hallstaetter See (263 Mm3, mean depth 34 m) is much lower than lake
  surveys give; the flattest allowed storage-area shape is used because GLOBathy's maximum depth
  is below that mean depth. The level amplitude depends on the area (7.8 km2), not the volume.
- Reservoir path: the Gosausee follows its rule curve (hydropower: full in autumn, drawn down in
  winter) and the dams of other regions use the same code (tests for balance, placement in the
  construction year, run-of-river detection). The Ybbs catchments hold no dam of the data sets
  (only the Danube dam at the mouth).

## 2026-11-23: boundary inflow, Ybbs between Opponitz and Greimpersdorf

Catchment `ybbs-greimpersdorf-below-opponitz`: the Greimpersdorf network cut at the Opponitz gauge
(HZB 207654, snapped to 506.8 km2 against 506.9 published; 554.2 km2 remain, 19 units, the full
model snaps Greimpersdorf to 1061.0 km2 against 1116.6 published), parameters of the full
Greimpersdorf model taken unchanged (`params-basin-karst.txt`, no recalibration). The Opponitz
flow enters the unit below the gauge. Opponitz has 364 gap days (1950-2023), filled with the
day-of-year mean. Scores at Greimpersdorf:

| Model | Cal. KGE 1979-2000 | Val. KGE 2001-2023 | Val. NSE | MAM7 sim/obs (val.) |
|---|---|---|---|---|
| Full model (Greimpersdorf, 3000 DDS) | 0.862 | 0.893 | 0.784 | |
| Cut at Opponitz, observed gauge as boundary inflow | 0.886 | 0.893 | 0.909 | 9.11/9.65 |
| Cut at Opponitz, boundary = simulated Opponitz run (`ybbs-opponitz`) | 0.842 | 0.882 | 0.785 | 8.99/9.65 |
| Cut, constant 8.5 m3/s scenario | 0.264 | 0.258 | 0.356 | 11.0/9.65 |
| Cut, observed inflow times border factor 0.5 | 0.497 | 0.489 | 0.680 | 5.90/9.65 |
| Cut, no inflow | 0.088 | 0.075 | 0.138 | 2.50/9.65 |

Findings: the observed gauge as boundary inflow reproduces the Greimpersdorf record as well as
the full model (validation KGE 0.893 both, NSE 0.909 against 0.784 because the Opponitz flood
peaks are given, not simulated). With the simulated neighbour outflow the cut model equals the full
model: the series 1979-2023 correlate at r = 0.996 (NSE of the cut model against the full model
0.990, means 30.9 and 31.3 m3/s), the remaining difference comes from the groundwater links that
the cut removes and from the snapped area. The observed inflow lowers the mean outflow by 4 %
against the observation (29.7 against 30.95 m3/s): the DEM catchment is 5 % too small. Halving
the border flow (the society module's `border_flow_factor`) lowers the mean outflow by the
corresponding share of the inflow. Lock-step coupling of two basins gives the combined basin's
outflow exactly (unit test). Boundary water is part of the balance (test `boundary_water_enters_the_balance`).
