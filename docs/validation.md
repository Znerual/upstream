# Validation log

Results of the simulation against observations, newest first. Scores are daily KGE and NSE
(Kling-Gupta and Nash-Sutcliffe efficiency, 1 = perfect). Calibration by DDS on 1963-1992,
validation on 1993-2023, unless stated. Gauge: Ybbs at Opponitz (eHYD HZB 207654,
506.9 km2).

## 2026-11-23: land cover, interception and CO2 (Ybbs at Greimpersdorf)

Eight land-cover tiles per unit (`docs/modules/landcover.md`), class shares per year from
WorldCover 2021, CORINE 1990-2018 and HILDA+ 1950-1990, observed CO2 from `co2_observed.csv`.
Same set-up as the baseline below (5 km units, aquifer, karst, Penman-Monteith, objective KGE +
KGE(log) + MAM7, calibration 1979-2000, validation 2001-2023); results in
`data/processed/ybbs-greimpersdorf/landcover/run/`, the baseline files are untouched.

| Set-up | Cal. KGE / NSE / NSE(log) | Val. KGE / NSE / NSE(log) | MAM7 cal. | MAM7 val. (obs 9.65) |
|---|---|---|---|---|
| Baseline (one column per unit), params-basin-karst.txt | 0.854 / 0.729 / 0.773 | 0.887 / 0.772 / 0.760 | 9.28 / 9.28 | 9.05 |
| Land cover, baseline parameters, levels at 1 | 0.838 / 0.714 / 0.776 | 0.877 / 0.758 / 0.775 | 9.47 | 9.51 |
| Land cover, calibrated (3000 DDS runs from the baseline, 1012 s) | 0.845 / 0.720 / 0.775 | 0.881 / 0.769 / 0.775 | 9.28 | 9.17 |

Discharge scores stay within 0.01 KGE of the baseline: the tiles add structure (class
pattern, interception, imperviousness) without a discharge signal that the gauge could reward,
and calibration finds no better optimum than the one-column model (it moves `lp_ratio` to
0.12 and field capacity to 582 mm, near their bounds, with `landcover_kc_scale` 1.06 and
`landcover_interception_scale` 0.31). NSE of log flow rises from 0.760 to 0.775 in validation;
the dry-year minima (MAM7 9.17 against 9.05) move towards the observed 9.65. A second run (4000 runs, seed 2, started from the first result) ends at the same scores
(0.845 / 0.881), so the plateau is not a search artefact. The purpose of the
layer is the response to land-use change, not a better fit of the present record.

Evapotranspiration against an independent product, 1991-2020, basin mean of 5 km box
(47.65 to 48.2 N, 14.6 to 15.3 E), ERA5-Land monthly `total_evaporation` (a land-surface model
with its own vegetation and forcing, Copernicus licence; `pipeline/landcover_era5land_et.py`):

| | Annual ET, mm | Monthly r | Monthly RMSE, mm |
|---|---|---|---|
| ERA5-Land | 612 | | |
| Baseline | 677 | 0.980 | 9.5 |
| Land cover, calibrated | 656 | 0.987 | 7.3 |

The winter months are the main difference (January ET 6 mm in ERA5-Land, 13 mm in the
baseline, 11 mm with land cover); the long-term water balance (P corrected 1609 mm, observed
discharge 896 mm per year at the gauge) leaves 713 mm for ET plus storage and model-area
differences, so both models lie between the two estimates. GLEAM (registration needed) and
MODIS MOD16 (Earthdata login) were not used; the USGS SSEBop monthly product is open but its
server delivered 120 MB per month too slowly for 20 years, so it was dropped.

CO2: with the observed series instead of a constant 300 ppm, ET 1991-2020 is 5 mm per year
lower (656 against 661), runoff 4 mm higher; KGE unchanged. Land-cover change alone (shares of
1950 against 2023 under the same weather) changes ET by +6 mm and runoff by -7 mm per year
(forest from 49 % to 64 % of the area, grass from 40 % to 24 %).

Land-use experiments (calibrated parameters, shares of 2023 held fixed, weather and CO2 of
1991-2020; baseline: P 1609, ET 655, runoff 965 mm per year, outlet 32.46 m3/s, MAM7 9.45 m3/s):

| Experiment | Land changed | dET | dRunoff | dQ | dMAM7 |
|---|---|---|---|---|---|
| Forest +20 % (from crop, grass, shrub) | 11.3 % | +9.6 mm | -9.6 mm | -0.99 % | -0.01 % |
| Forest -20 % (to crop, grass, shrub) | 12.7 % | -10.9 mm | +10.9 mm | +1.13 % | -0.10 % |
| City +5 points in the 5 most built-up units | 0.5 % | -2.1 mm | +2.1 mm | +0.22 % | +0.14 % |
| Farms to forest (+10 points of forest from crop) | 2.5 % | +0.4 mm | -0.4 mm | -0.05 % | +0.03 % |

Per hectare converted, forest evapotranspires about 85 mm per year more than the grass and
cropland it replaces (calibrated levels). Low flows hardly react because the karst and aquifer
stores smooth the response; a town releases its extra runoff quickly and raises mean flow,
the low-flow gain is the reduced ET.

Downwind precipitation (UTrack footprints, 1 degree, three cells hold the catchment, central
response 0.5, band 0 to 1): the +20 % forest case adds 4.9e6 m3 per year to the precipitation
tracked from the extra evapotranspiration; 3 % of it falls in the three cells that contain the
catchment (regional change +0.01 mm per year, band 0 to +0.01), 88 % in cells downwind, each
below 0.01 mm per year (largest: 47.5 N 16.5 E, 6.5e4 m3 per year). With the change applied to the
forcing, discharge changes by the same -0.99 % as without it. The feedback is far inside the
uncertainty of the precipitation record at this scale, as the research reports suggest. The
CORINE series itself contains a legend artefact: cropland rises from 5.8 % to 9.4 % of the area
between 1990 and 2000 (classes 211 and 242 exchange), so the crop and grass shares of 1950-2000
carry about 3 points of uncertainty.

## 2026-11-23: water-quality chain (Ybbs at Opponitz and Greimpersdorf)

`upstream-cli quality` (docs/modules/quality.md section 11) on the calibrated 5 km networks
(23 and 38 units), 2000-2023 scored after a three-year spin-up, hydrology parameters
`params-basin-karst.txt` unchanged. Inputs: HydroWASTE plants (4 inside the Opponitz network, 7
inside Greimpersdorf), WorldCover land use (Opponitz: 85 % forest, 14 % grassland, 0.1 % cropland;
Greimpersdorf 83 % and 16 %, 0.1 %), Eurostat national nutrient balance, deposition 12 kg N/ha/yr,
road salt from a built-up-area proxy (the OSM table could not be built: the disk was full), all
coefficients estimated (`regions/*/quality.toml`).

**River temperature** against the eHYD monthly means (`WT-Monatsmittel`), months with at least
25 simulated days. Two parameters were fitted on the Opponitz-catchment gauges (seasonal damping
of the local inflow temperature 0.35 and equilibrium-temperature offset 3 K, scanned over 0 to 5);
Ybbsitz and Greimpersdorf were not used for the fit.

| Gauge (river) | Months | Obs mean C | Sim mean C | Bias K | Monthly RMSE K | r |
|---|---|---|---|---|---|---|
| Lunz am See (Ois), fitted | 280 | 7.43 | 7.78 | 0.35 | 0.96 | 0.967 |
| Opponitz (Ybbs), fitted | 277 | 8.53 | 8.33 | -0.20 | 0.95 | 0.979 |
| Ybbsitz (Kleine Ybbs), independent | 212 | 8.90 | 9.17 | 0.27 | 1.20 | 0.962 |
| Greimpersdorf (Ybbs), independent | 288 | 10.36 | 9.12 | -1.24 | 2.49 | 0.976 |

Without the damping (local inflow at a constant temperature) the seasonal amplitude was too small
(Opponitz January 6.0 C against 3.5 C observed, July 10.7 against 13.9 C; monthly RMSE 2.2 K). The
lowland gauge Greimpersdorf is 1.2 K too cold: its reach and the lowland heating are not
represented (a single mixed box per 5 km unit, no shading or urban inflow). Karst spring
temperature: the local inflow of the unit holding the springs is 8.0 and 8.3 C against 7.1 and 7.4 C
observed at Reithbachquelle and Steinbachquelle (recharge area higher than the unit mean).

**Nitrate and other constituents.** No open station time series was found (EEA Waterbase
discodata returned gateway errors on 2026-11-23; the Austrian GZUEV chemistry is published in
reports). Comparison with published values:

| Quantity | Simulated | Published | Note |
|---|---|---|---|
| Greimpersdorf outlet, total N, mean 2015-2019 | 3.2 mg NO3/L (0.73 mg N/L) | Ybbs at Amstetten 8.28 mg NO3/L (winter 9.02, max 21.7), BML Nitratbericht 2024 | station 20 km below the outlet, in the intensively farmed Mostviertel, where WorldCover shows more cropland than in the catchment above; factor 2.6 low, as expected for the upstream point |
| Opponitz outlet, mean 2000-2023 | 1.8 mg NO3/L | no station value retrieved | Alpine karst rivers typically 1 to 3 mg/L (magnitude only) |
| Karst store nitrate, area weighted | 1.0 to 1.4 mg NO3/L | southern Flysch zone groundwater body 0.8 mg/L; karst springs typically 1 to 4 mg/L | magnitude |
| Aquifer cells (Greimpersdorf, area weighted over non-karst area) | 6.6 mg NO3/L | Ybbstal / Ybbser Scheibe 26.9 mg/L (valley fill below the catchment) | magnitude, lower than a lowland aquifer as there is almost no cropland |
| Dissolved solids at the outlet | 194 mg/L (Opponitz) | spring conductivity 292 uS/cm times 0.65 = 190 mg/L | recharge TDS is derived from the same springs, so this is not independent; road salt adds 130 to 230 t per year |
| Domestic load share of N at the outlet (Opponitz) | 7 % (14 to 19 t N/yr of 250), groundwater (leaching) 83 %, surface delivery 10 % | none | assumption-dependent |

Annual budget, Opponitz network 2015: domestic N 15.4 t, domestic P 1.7 t, diffuse surface N 23 t,
groundwater N 182 t (deposition leaching dominates, 12 kg N/ha/yr), outlet N 216 t, outlet P 3.8 t.
Faecal coliforms at the outlet 72 (Opponitz) and 400 (Greimpersdorf) per 100 mL on average, TP 9.5 and
17 ug/L (no observations compared).

**Drinking-water chain** (Greimpersdorf, demand year 2023, 38 nodes, last season 2023 SON): 6119
cases, treatment cost 13.5 thousand USD, worst tap nitrate 31.8 mg NO3/L (below 50), no day failing
the microbial guideline after UV or chlorination of spring and river water; Opponitz: 630 cases,
worst nitrate 4.6 mg/L. These are model outputs without a reference (the baseline incidence is a
placeholder), shown to demonstrate the chain.

Tests: conservation (lake budgets for BOD, FC, TDS, N, P; groundwater N budget closing leaching,
river mass, denitrification and storage change; TDS through the basin with a lake), analytical
(lake retention equals 1 / (1 + 1/sqrt(tau)) of Vollenweider; conservative lake steady state;
spun-up store in steady state), behaviour (road salt only below the threshold, treatment level
lowers loads, bypass raises FC, nitrate delay of 2 years then fall after 80, heavy rain degrades
spring water and raises cases, high nitrate fails the guideline, mixing by allocation share).

## 2026-11-23: GLHYMPS 2.0 as aquifer source (Ybbs at Greimpersdorf)

Same set-up as the drought fix below, but the spatial aquifer pattern comes from GLHYMPS 2.0
(permeability converted to conductivity per cell, porosity as specific-yield pattern;
`--aquifer-raster`) instead of the Austrian lithology table; 3000 DDS runs:

| Aquifer source | Cal. KGE | Val. KGE | Val. NSE | Val. NSE(log) | MAM7 val. sim/obs |
|---|---|---|---|---|---|
| Lithology table (Austria) | 0.854 | 0.887 | 0.77 | 0.76 | 9.05 / 9.65 |
| GLHYMPS 2.0 (global) | 0.853 | 0.887 | 0.77 | 0.76 | 8.89 / 9.65 |

The global dataset is as good as the regional table here, so regions without a national
geology table can start from GLHYMPS (`aquifer = "glhymps"` in the country file).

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

## 2026-11-23: irrigation demand and river-aware prior appropriation

### Irrigation demand, Marchfeld magnitude check

Setup: one irrigation district. Forcing: SPARTACUS v2 daily precipitation and temperature at
48.33 N, 16.72 E (`pipeline/spartacus_point.py`, 1961-2023, used 1991-2020), Hargreaves ET0.
Areas: INVEKOS Schlaege 2024 (collection 2024_2), bounding box 48.2-48.4 N, 16.4-17.0 E, 35,805
parcels, 60,031 ha, class areas by `pipeline/invekos_class_areas.py`; 49,307 ha fall in classes
of `regions/austria/irrigation.toml`. Crop model: FAO-56 dual coefficient, loam, sprinkler 75 %,
`upstream-cli irrigation point ... --from 1991 --to 2020`. The class shares were set so that about
18,000 ha are irrigated (17,072 ha result), against about 20,000 ha reported; the depth per
hectare is not tuned except through the season cap below.

| Case | Mean annual gross irrigation | Per irrigated ha (gross) | Highest / lowest year |
|---|---|---|---|
| Agronomic requirement (no cap), refill at RAW | 69.7 Mm3 | 408 mm (net about 300 mm) | 91.8 / 47.5 Mm3 |
| With `season_limit_mm = 100` (shipped) | 22.6 Mm3 | 132 mm (net 100 mm) | 22.7 / 19.2 Mm3 |
| Reported | about 25 Mm3 (Deissenberger 2021, 20,000 ha); 26 Mm3 (Neudorfer 2018, 1992-2005, 65,000 ha at 40 mm); Austria 69 Mm3/year (BMLRT 2021b) | about 125 mm gross on irrigated land; 100-120 mm per irrigated field, 200 mm in dry years for field vegetables | 15 to 69 mm over the area (Neudorfer 2018) |

Findings.
- The unconstrained crop model asks for about three times the reported use: farmers irrigate
  below the agronomic requirement (deficit irrigation, pump and quota limits). The cap of 100 mm
  net per season is taken from the reported 100-120 mm and gives 22.6 Mm3, 10 % below the
  reported 25 Mm3. It is a practice parameter, not a validated model result; open issue 8 in
  `docs/modules/water-use.md`.
- With the cap the use is nearly constant between years (19.2 to 22.7 Mm3) because the cap
  binds almost every year; the reported range is 15 to 69 mm over the area, a factor 4.6. Only the
  uncapped run follows the weather (factor 1.9), and still less than the data. A behavioural rule
  is needed for realistic year-to-year variation.
- Yield response: rainfed relative yields in the model are low (winter wheat 0.78, maize 0.63,
  potatoes 0.50) and irrigated at the cap 0.57 to 0.93 (field vegetables 0.58). Hargreaves ET0
  (probably high for the Marchfeld), one loam soil and a 130 mm/m available-water capacity favour
  stress; the yield loss is not validated against Austrian yield statistics and should be read as
  a relative indicator.
- Supplying 50 % of the demand changes nothing with the cap in place (the cap binds first).
- Outputs: `data/processed/marchfeld/irrigation/` (`irrigation-daily.csv`, `irrigation-seasons.csv`,
  summaries).

### Irrigation on the Ybbs units

`upstream-cli irrigation units` on `ybbs-greimpersdorf` (38 units of 5 km, forcing package with
Penman-Monteith ET0, 1991-2020), INVEKOS Schlaege 2024_2 for the bounding box (104,882 parcels,
rasterised on the 25 m grid by `rasterize_crops.py`: 141 classes, 68.9 % of cells without parcel,
mostly forest). 30,984 ha fall in classes of the table (22,200 ha grassland, 4,250 ha maize, 3,560 ha
winter cereals, 590 ha soybeans); 104 raster classes have no table entry.

| Quantity | Value |
|---|---|
| Irrigated area (national `default_unit_scale` 0.07) | 172 ha |
| Mean annual gross irrigation | 0.155 Mm3 (90 mm per irrigated ha), 0.023 to 0.230 Mm3 between years |
| Rainfed relative yield: grassland / winter wheat / maize / soybean | 0.95 / 0.96 / 0.91 / 0.90 |

Findings.
- Irrigation is negligible, as expected for the humid pre-Alps; the demand varies by a factor of 10
  between years (the 100 mm cap rarely binds here, unlike the Marchfeld), so this catchment shows
  the weather sensitivity that the Marchfeld run hides.
- Rainfed yields are plausible here (0.90-0.96), unlike the Marchfeld values: the stress there
  comes from the dry climate, not from a systematic bias of the model alone. Still not validated
  against yield statistics.
- Outputs: `data/processed/ybbs-greimpersdorf/irrigation/` (`irrigation-daily.csv`,
  `irrigation-units.csv`, `irrigation-seasons.csv`, `summary.txt`).

### River-aware prior appropriation demo (Ybbs at Greimpersdorf)

`upstream-cli irrigation call-demo data/processed/ybbs-greimpersdorf/units-200 .../units-200/forcing
.../discharge.csv 47.9 --params .../units-200/params-basin-karst.txt --out .../irrigation/call-demo.csv`.
Basin of 38 units without groundwater coupling (the land parameters and velocity of the calibrated
karst run, lower-zone mode: a stylised model, not the calibrated one). Senior right (rank 1850)
at the outlet unit 2, junior right (1950) at unit 30 upstream; demands are 90 % of the flow
available above the environmental minimum (2 % of the previous year's mean flow) at the 25th
percentile of the baseline flows of the dry window. Drought: precipitation times 0.4 from
2003-04-01 for 120 days (after two years of warm-up).

| Law | Senior delivered | Junior delivered | Call days | Days below env. minimum caused by withdrawals | Lowest flow at senior intake |
|---|---|---|---|---|---|
| Proportional sharing | 81 % | 85 % | 0 | 17 | 0.000 m3/s |
| Seniority, independent stocks (before) | 81 % | 85 % | 0 | 17 | 0.000 m3/s |
| Seniority, river-aware (call) | 98 % | 83 % | 27 | 28 | 0.709 m3/s |

Findings.
- With independent stocks each user sees its own reach's flow, so the senior downstream right is
  not protected: the river runs dry at its intake (0 m3/s) and it receives 81 %. River-aware, the
  junior upstream user is curtailed on 27 days (called by the senior at the outlet reach) and the
  senior receives 98 %. Taken together the river-aware run delivers more (about 165,000 against 146,000 m3/day on average):
  in the independent run a source sees yesterday's outflow, which is already reduced by its own
  diversion, so it under-uses the river and oscillates; the natural-flow reconstruction removes that.
- Proportional and independent seniority coincide here because no single reach is short when
  looked at alone.
- The environmental minimum is breached on 28 days in the river-aware run (17 in the independent
  run, which has other days at zero flow): the allocation of a day uses the previous day's natural
  flow, and on the falling limb of the drought hydrograph the flow is lower than assumed. Counted
  are days on which the flow at the senior intake fell below the minimum or below the baseline flow.
  A forecast or a safety margin on the slack would remove it (open issue 1).
- Conservation: the basin water balance closes with and without the sweep
  (`basin::tests::river_aware_seniority_conserves_water_and_reduces_undelivered_water`).
