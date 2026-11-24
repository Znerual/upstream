# 2026-11-23: land cover, interception and CO2 (Ybbs at Greimpersdorf)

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
