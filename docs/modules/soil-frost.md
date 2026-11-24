# Frozen ground

Code: `sim/upstream-sim/src/land.rs` (`FrostParams`, `update_frost`, `frozen_fraction`,
`soil_and_response`), `landcover/tile.rs` and `basin.rs` (call sites), switch in
`sim/upstream-cli/src/main.rs` (`--soil-frost 1`) and `sim/upstream-godot/src/package.rs`
(`soil_frost = 1` in `params.txt`). Pipeline: `[calibration] soil_frost = true` and optionally
`soil_frost_band = [16.5, 43.5]` in the catchment configuration, `build_region.py --variant NAME --soil-frost 0|1
--frost-band LO,HI --evaluations N --seed S`. Validation:
`sim/upstream-sim/src/frost_validation.rs` (metrics), `sim/upstream-cli/src/frost_cmd.rs`
(`upstream-cli frost validate dwd|era5`), data scripts `pipeline/era5land_soil_points.py`,
`export_soil_temperature.py`, `dwd_soil_download.py`. Game view: section "Soil frost view" below.

## Why

Under a cold spell with thin snow the soil freezes; rain or snowmelt on frozen ground then runs
off at the surface instead of infiltrating, and recharge is delayed. This is one ingredient of
rain-on-snow floods; the importance of it in Austrian catchments is not established here.

## Formulation

The continuous frozen-ground index (CFGI) of Molnau and Bissell (1983, "A continuous frozen
ground index for flood forecasting", Proc. 51st Western Snow Conference; used in the US National
Weather Service river forecasting). The original paper was not available to the author; the
equation, the constants and the thresholds are taken from its use in Follum, Niemann, Parno and
Downer (2018, Hydrology and Earth System Sciences 22, 2669-2688, eq. 10 and section 2):

    F(t) = A F(t-1) - T(t) exp(-0.4 K D(t)),     F >= 0

| Symbol | Meaning | Value |
|---|---|---|
| F | frozen-ground index, degrees C days | state per land column and per land-cover tile |
| T | mean daily air temperature, degrees C | forcing |
| A | daily decay | 0.97 |
| K | snow insulation, per cm of snow depth | 0.08 if T < 0, 0.5 if T >= 0 |
| D | snow depth, cm | snow water equivalent over a bulk density of 250 kg/m3 |

Cold days (T < 0) raise F, damped by snow cover; warm days lower it, and warm days under a deep
snowpack lower it little (K is larger when T >= 0, so the term is small and the ground keeps its
frost under snow in a thaw). Molnau and Bissell found the ground frozen above 83 and thawed below 56
degrees C days; this model turns the uncertain band into a frozen fraction

    phi = clamp((F - 56) / (83 - 56), 0, 1).

Effect on the soil routine, no new parameter:

- the share `phi` of the liquid input (rain plus snowmelt reaching the ground) does not enter the
  soil and runs off at the surface (added to `fast_runoff`);
- the percolation capacity is multiplied by `1 - phi`.

Everything else (the soil nonlinearity, the response zones) is unchanged. With `phi = 0` the
arithmetic is exactly that of the column without the routine (tests: `land::tests::frost_off_is_bit_identical`,
`basin::tests::frozen_ground_in_a_basin`; and `upstream-cli basin` with the same parameters from `main` gives
the same simulated series to the last digit). Snow depth uses a fixed bulk density (250 kg/m3, a
typical seasonal-snow value, assumed) because the model carries water equivalent only. All
constants are literature values and are not calibrated; the calibration vector is unchanged.

Not chosen: the Stefan-equation frost depth and the soil frost model added to HBV by Lindstroem,
Bishop and Loefvenius (2002, Hydrological Processes 16, soil frost and runoff at Svartberget; only
the abstract was read) need calibrated parameters (frost depth, snow and soil thermal constants). The CFGI has none and runs on the forcing
the model already has.

Known simplifications: the index does not depend on soil moisture or soil type, frozen ground is
not a store (no ice content, no thaw delay of the water held back), and in karst units the surface
runoff of a frozen day still sinks into the karst (the basin routes all land runoff of karst
units through the karst stores), so the effect in strongly karstic catchments is small.

## Where it is used

`land::Params::frost: Option<FrostParams>` (default `None`: off). The state `State::frost` is kept
per column and per land-cover tile, the unit value is the share-weighted mean. `BasinDay::frozen_fraction`
gives the frozen share of the ground per unit (empty when off), for views and the season report of
the game; the CLI `--water-series` file has the unit mean as column `frozen`. A package enables the
routine with `soil_frost = 1` in `params.txt`, which `upstream-cli basin --calibrate` writes
when the routine is on.

Frozen band setting. The band (`thawed_below`, `frozen_above`, degrees C days) defaults to 56 / 83 and is the only
frost constant that can be changed. Four places set it, all region independent: `[calibration] soil_frost_band = [LO, HI]` in
a catchment configuration (read by `build_region.py`, passed on as `--frost-thresholds LO,HI`; `build_region.py --frost-band
LO,HI` overrides it), `--frost-thresholds LO,HI` of `upstream-cli basin`, and the two lines `soil_frost_band_lo = LO` and
`soil_frost_band_hi = HI` in `params.txt`, which the CLI and the game package loader (`upstream-godot` `package.rs`, requires
LO < HI) read next to `soil_frost = 1`. The calibration writes the two lines only when the band differs from 56 / 83, so a
params file of the default band is byte-identical to one written before the setting existed; tests:
`package::tests::soil_frost_switch_in_the_params_file` (default band without the lines, band with them, bad order rejected) and
the existing `land::tests::frost_off_is_bit_identical`.

Which catchments use it: none. `soil_frost` and `soil_frost_band` are unset in every catchment configuration (see below).

## Evaluation

Set-up: the catchment configurations as they are (5 km units, aquifer with lithology table, karst, water
bodies, Penman-Monteith, degree-day snow, objective `kge-logkge-mam7`), 1500 DDS runs, seed 1, off and on
(the on run recalibrates all parameters; the vector is the same, since the routine has no parameter).
Periods: Opponitz and Traun 1963-1992 / 1993-2023; Greimpersdorf 1979-2000 / 2001-2023 (its own
configuration; the discharge record is shorter). "DJF max bias" is the mean over winter years (December of the
previous year to February) of the annual maximum of the daily simulated flow against the observed one,
in percent. Outputs: `data/processed/<catchment>/frost/{off,on}/` (parameters, simulated series, log).

| Catchment | Frost | Cal KGE | Val KGE | Val NSE | Val NSE(log) | Val MAM7 sim/obs | DJF max bias cal / val |
|---|---|---|---|---|---|---|---|
| ybbs-opponitz | off | 0.820 | 0.849 | 0.720 | 0.691 | 5.98 / 6.03 | -30.4 / -22.0 % |
| ybbs-opponitz | on | 0.820 | 0.849 | 0.720 | 0.691 | 5.98 / 6.03 | -29.5 / -22.1 % |
| ybbs-greimpersdorf | off | 0.854 | 0.875 | 0.762 | 0.714 | 9.14 / 9.65 | -17.3 / -22.1 % |
| ybbs-greimpersdorf | on | 0.834 | 0.872 | 0.744 | 0.668 | 8.91 / 9.65 | -22.2 / -29.1 % |
| traun-steeg | off | 0.904 | 0.882 | 0.786 | 0.806 | 6.45 / 7.22 | -42.2 / -25.7 % |
| traun-steeg | on | 0.904 | 0.882 | 0.786 | 0.806 | 6.45 / 7.22 | -42.2 / -25.7 % |

The effect of the routine alone, with the parameters of the off calibration (no recalibration), is
smaller than the difference between two DDS runs:

| Catchment | Frost | Cal KGE | Val KGE | Val NSE(log) | DJF max bias cal / val |
|---|---|---|---|---|---|
| ybbs-opponitz | off | 0.820 | 0.849 | 0.691 | -30.6 / -21.3 % |
| ybbs-opponitz | on | 0.820 | 0.849 | 0.691 | -29.8 / -21.3 % |
| ybbs-greimpersdorf | off | 0.854 | 0.875 | 0.714 | -17.5 / -22.1 % |
| ybbs-greimpersdorf | on | 0.853 | 0.875 | 0.711 | -17.2 / -22.4 % |

Frozen ground in the simulation (unit mean of the frozen fraction, 1950-2023): ground with a
non-zero frozen fraction on 3.2 % of all days at Opponitz, 6.3 % at Greimpersdorf, 0.8 % at Traun; in
December to February 2.6 %, 5.1 % and 0.8 % of the unit-mean fraction, and fully frozen on 2.1 %, 3.3 %
and 0.8 % of the winter days.

Findings.
- The routine is nearly invisible in the discharge. The CFGI rarely reaches its thresholds in these
  catchments (mild winters at low elevation, deep and early snow cover above about 800 m, which
  insulates), the Opponitz and Traun units are largely karst (the surface runoff of a frozen day still
  sinks into the karst), and frozen days seldom coincide with rain or melt. Winter flood maxima stay
  about 20-40 % too low with and without the routine; frozen soil does not explain that bias.
- The Greimpersdorf recalibration with the routine is worse (KGE -0.02 in calibration, NSE(log)
  -0.05 in validation). With the parameters held fixed the change is -0.003 to -0.01 in NSE(log), so
  most of the gap is the DDS run finding another optimum (one seed; the search is not repeated).
  No evidence that the routine improves any score.
- Traun: the on and off calibrations return the same parameters; the series differ only by
  rounding-level amounts in a few winters.
- Default decision: the routine is off in every catchment configuration (`soil_frost` is not set).
  It is available per catchment with `[calibration] soil_frost = true`; a package turns it on with
  `soil_frost = 1` in `params.txt`. It gives the game a frozen fraction per unit under a cold,
  snow-poor spell (`BasinDay::frozen_fraction`) at no cost in parameters.

Bit-identity: with the routine off the simulated series of the Opponitz run with the existing parameters is identical
(file hash) between this branch and `main` (checked with `upstream-cli basin --params ... --simulated`).


## Data check against observations

Open data on soil frost in Austria that was checked: GeoSphere Austria Data Hub (dataset API,
`klima-v2-1d`, `klima-v1-1d`, `synop-v1-1h`, `tawes-v1-10min`).

- Soil temperature: only `tawes-v1-10min` has `TB1` to `TB3` (soil temperature at three depths), and the
  archive of that dataset starts on 2026-08-23. There is no historical daily or hourly soil temperature
  series in these datasets, so no multi-decade soil temperature record is open.
- Observed ground state (`erdb_i`, `erdb_ii`, `erdb_iii` in `klima-v2-1d`, three observation times a day,
  to about 2010 at many stations) has a code "frozen" (WMO code 4) with only 4 to 89 observations per
  station in 1961-2010 (Waidhofen/Ybbs 20, Weyer 15, Amstetten 10, Mariazell 6, Hieflau 4,
  Kremsmuenster 89, Irdning 27) and a code scheme whose other values do not match the WMO table
  (code 3 would be "flooded" but occurs at about 0 degrees C and below). A check of the CFGI, driven by the
  observed mean daily temperature and observed snow depth of the same station, against these codes (winter
  days, November to March) shows no skill: the modelled frozen fraction on days with an observed frozen code
  is 0.00 to 0.10, the same as on the other days (0.01 to 0.08). The CFGI exceeds 56 degrees C days on only 3 to 12 % of
  winter days at these stations. The check is therefore not evidence for or against the index; the
  observed codes are too few and too uncertain to calibrate or validate it.
- Not used: the ISMN stations in Austria (HOAL Petzenkirchen, 5 to 100 cm) and WegenerNet Feldbach. Both
  need a registered account for the download, no credentials exist here, and the HOAL network page states
  no licence (see `docs/verification.md`, section 9). The WegenerNet portal states CC BY 4.0 for its data.

The index was therefore unvalidated against soil temperature until the next section; the check there uses
Bavarian DWD stations and ERA5-Land, not Austrian measurements.

## Validation against soil temperature (2026-11-23)

### Data

| Source | Content | Licence | Files |
|---|---|---|---|
| ERA5-Land (CDS dataset `reanalysis-era5-land-timeseries`) | `stl1` to `stl4` (soil temperature, layers 0-7, 7-28, 28-100, 100-289 cm) and `sde` (snow depth), hourly, 1950-2023, the 64 nodes of 0.1 degrees that cover the five Austrian catchments; daily means | CC-BY (CDS dataset page, 2026-11-23); attribution "Contains modified Copernicus Climate Change Service information" | `data/raw/soil-temperature/era5land/`, `data/processed/soil-temperature/era5land/<lat>_<lon>.csv` |
| DWD CDC daily soil temperature (`EB`) with daily station data (`kl`: mean air temperature `TMK`, snow depth `SHK_TAG`) | 5, 10, 20, 50 and 2 cm soil temperature (mean of the three daily terms), 13 Bavarian stations 358 to 977 m, 10 to 50 winters of record | CC BY 4.0, source note "Quelle: Deutscher Wetterdienst" (`opendata.dwd.de/climate_environment/CDC/Terms_of_use.txt`, https://www.dwd.de/copyright) | `data/raw/soil-temperature/dwd/`, `data/processed/soil-temperature/dwd/<id>.csv` |

DWD stations: Altenstadt 00125 (no snow depth record in the scored period, not scored), Amerang-Pfaffing 00154,
Chieming 00856, Garmisch-Partenkirchen 01550, Hohenpeissenberg 02290, Muehldorf 03366, Simbach/Inn 04706,
Fuerstenzell 05856, Piding 07424, Kaufbeuren-Oberbeuren 15555, Passau-Oberhaus 03879, Berchtesgaden 00361,
Weihenstephan-Duernast 05404 (all south or east Bavaria, within about 150 km of the Austrian catchments).
Python only downloads and converts (the daily means of ERA5-Land hours are format conversion); every metric
is Rust.

### Method

- ERA5-Land: a unit is frozen on a day when at least half of its area (node weights from the forcing package,
  `forcing::unit_weights`) has `stl1` below 0 degC (the 0-7 cm layer; `stl2`, 7-28 cm, is also given). The frost
  depth is the 0 degC isotherm found by linear interpolation between the layer mid-depths (3.5, 17.5, 64, 194.5 cm).
  The model side is the per-unit CFGI and frozen fraction of `basin --soil-frost 1 --frost-units PREFIX` with the
  parameters of each catchment's `frost/off/params.txt` (the calibration of the frost evaluation above; the
  validation scores reproduce that table). The model counts as frozen when the index exceeds 69.5 degrees C days
  (frozen fraction 0.5).
- DWD: the index is driven by the station's mean air temperature and measured snow depth (cm), with a reset at
  data gaps and a spin-up of 20 days; observed frozen = daily mean soil temperature below 0 degC at 5, 10 or 20 cm.
- Scored days: November to March, one pooled table per depth or layer. Hit rate = hits over observed frozen days,
  false alarm rate = false alarms over observed unfrozen days, false alarm ratio = false alarms over predicted frozen
  days, Heidke skill score (HSS, 1 perfect, 0 chance). Winter counts and onset and thaw (first and last day of a
  spell of 3 frozen days, 1 October to 30 April) in `frost_validation::winter_stats`. The ERA5-Land unit series are
  5 km units of 23 to 38 units per catchment, a coarse match for 0.1 degree nodes.
- Constants: a grid search over cut-off (5 to 200 in steps of 5, the single threshold that defines "frozen"),
  snow insulation scale (0.25 to 4 times the snow depth in the exponent, which for model snow is a bulk density of
  1000 to 62 kg/m3) and daily decay (0.94 to 0.99), maximising the HSS mean over the three depths (DWD) or on layer 1
  (ERA5-Land); for DWD also leave-one-station-out.
- Reproduce: `uv run --project pipeline python -I pipeline/era5land_soil_points.py data/raw/era5land/nodes data/raw/soil-temperature/era5land`,
  `export_soil_temperature.py`, `dwd_soil_download.py RAW OUT ids...`; `upstream-cli basin ... --soil-frost 1 --params frost/off/params.txt
  --frost-units data/processed/<c>/frost-validation/series`; `upstream-cli frost validate dwd --stations ...` and `frost validate era5
  --series ... --units ... --reanalysis ... --soil ... [--cutoff C --scale S --decay A]`. The reports are in
  `data/processed/soil-temperature/validation/dwd.md` and `data/processed/<c>/frost-validation/era5.md`.

### Results with the literature constants (cut-off 69.5)

| Source | Depth or layer | Days scored | Obs frozen | Hit rate | False alarm rate | False alarm ratio | HSS |
|---|---|---|---|---|---|---|---|
| DWD, 12 stations pooled | 5 cm | 51935 | 9321 | 0.18 | 0.006 | 0.13 | 0.25 |
| DWD | 10 cm | 51957 | 6884 | 0.24 | 0.007 | 0.16 | 0.33 |
| DWD | 20 cm | 51818 | 3736 | 0.33 | 0.014 | 0.35 | 0.41 |
| ERA5-Land ybbs-opponitz (23 units) | layer 1 | 257393 | 51363 | 0.06 | 0.003 | 0.14 | 0.09 |
| ERA5-Land ybbs-greimpersdorf (38 units) | layer 1 | 425258 | 98153 | 0.10 | 0.007 | 0.20 | 0.14 |
| ERA5-Land traun-steeg (24 units) | layer 1 | 268584 | 91974 | 0.01 | 0.000 | 0.00 | 0.02 |
| ERA5-Land ybbs-opponitz / greimpersdorf / traun-steeg | layer 2 (7-28 cm) | | | 0.10 / 0.16 / 0.02 | | | 0.15 / 0.23 / 0.04 |

Frozen days per winter (1 October to 30 April), 5 cm for DWD and basin mean for ERA5-Land layer 1, literature
constants: DWD stations 7.9 to 46 observed frozen days per winter against 0.5 to 10 modelled (hit rate per station 0.03 to 0.24 at 5 cm), correlation of winter counts 0.36 to 0.79 (0.14 negative at Kaufbeuren, 10
winters), onset 2 to 46 days too late, thaw 2 to 22 days too early at 10 of 12 stations. ERA5-Land: 29.6, 33.3 and 50.8 frozen days
against 1.9, 3.2 and 0.8 modelled at Opponitz, Greimpersdorf and Traun (correlation 0.33, 0.32, 0.23; onset 26 to 36 days
late, thaw 23 to 75 days early). Frost depth in ERA5-Land: mean 35, 31 and 53 cm on days with index above 69.5 against
4, 4 and 9 cm otherwise, correlation of index and frost depth 0.48, 0.55 and 0.26.

The literature constants underestimate frozen ground strongly in all three data sets: the index above 69.5
degrees C days (and even above 56) is reached on a small part of the days when the soil at 5 to 10 cm is already
below 0 degC. The false alarm rates are low because the cut-off is rarely exceeded. In Traun the snow of the model
is the other cause (see below).

### Constants

| Cut-off | DWD HSS 5 / 10 / 20 cm | ERA5-Land layer 1 HSS Opponitz / Greimpersdorf / Traun |
|---|---|---|
| 83 (full frozen fraction) | 0.14 / 0.20 / 0.28 | 0.05 / 0.08 / 0.01 |
| 69.5 (literature, fraction 0.5) | 0.25 / 0.33 / 0.41 | 0.09 / 0.14 / 0.02 |
| 56 (fraction above 0) | 0.37 / 0.46 / 0.50 | 0.16 / 0.24 / 0.02 |
| 40 | 0.46 / 0.51 / - | 0.29 / 0.37 / 0.04 |
| 35 | 0.47 / 0.50 / - | 0.31 / 0.38 / 0.06 |
| 30 | 0.48 / 0.49 / 0.37 | 0.32 / 0.39 / 0.08 |
| 25 | 0.47 / 0.46 / - | 0.31 / 0.37 / 0.11 |

(`-` not tabulated; the grid search covers every cut-off.) The HSS is flat between cut-offs of 25 and 40 and
about 0.15 to 0.25 above the literature value on DWD and 0.2 to 0.3 on ERA5-Land. With the cut-off at 30 the DWD
pooled hit rate is 0.63, 0.73 and 0.85 at 5, 10 and 20 cm at false alarm rates 0.12, 0.13 and 0.16, and the frozen
days per winter are 27.0 and 35.4 (modelled) against 29.6 and 33.3 (ERA5-Land) at Opponitz and Greimpersdorf,
with correlations of winter counts 0.52 and 0.64 and onset and thaw errors of +6 and -12 days and +9 and -1 days.
At the DWD stations the winter counts are 28 against 24 frozen days at Amerang, 39 against 36 at Muehldorf, 52
against 46 at Berchtesgaden, with onset -1 to 20 days late and thaw 0 to 17 days late. Traun stays poor (HSS 0.08,
9 against 51 frozen days per winter).

Free grid search (cut-off, insulation scale, decay), DWD pooled over 5/10/20 cm: best HSS 0.487 at cut-off 30,
scale 1 and decay 0.95 against 0.325 for the literature constants and 0.474 for the best cut-off alone (40) with
the decay and insulation kept. Leave-one-station-out (fit on the other 11 stations): 0.428 against 0.312 for the
literature constants, better at 11 of 12 stations (worse at Chieming, a station with only 76 frozen days at 10 cm).
The snow insulation scale 1 (the literature K and 250 kg/m3) is the best on DWD, where the depth is measured:
the exponent of the literature does not need a change. On ERA5-Land with the snow water equivalent of the model,
the best scale is 0.25 to 4 depending on the catchment (flat optimum: HSS 0.32 / 0.35 / 0.32 / 0.30 / 0.28 for
densities 1000 / 500 / 250 / 125 / 62 kg/m3 at Opponitz) and the implied bulk density of the model snow over the
ERA5-Land depth is 408, 298 and 965 kg/m3 at Opponitz, Greimpersdorf and Traun. These ratios do not measure the
density: the model's snow store is bias-corrected by `snow_correction` (about 1.4 here) and has no density
limit, and at Traun unit snow water equivalents are far higher than ERA5-Land depths imply. The data do not support a
change of the 250 kg/m3. The decay 0.95 gain on DWD (0.487 against 0.474) is small and is not confirmed on ERA5-Land
(best decays 0.98 to 0.99).

Proposal (documented, not applied): keep decay 0.97, K 0.08 / 0.5 and the density 250 kg/m3, and move the frozen
band from 56 / 83 to 16.5 / 43.5 degrees C days (middle 30, same width 27), region independent. On DWD this raises
the pooled HSS at 5 / 10 / 20 cm from 0.25 / 0.33 / 0.41 to 0.48 / 0.49 / 0.37 (20 cm falls behind because the
index then also flags days when only the top soil is frozen); on ERA5-Land it raises layer 1 HSS from 0.09 / 0.14 /
0.02 to 0.32 / 0.39 / 0.08. The two data sets agree on the cut-off, and the stations come from another region than
the ERA5-Land units, but both are not Austrian measurements and ERA5-Land is itself a model.

Effect on discharge with fixed parameters of the off calibration (validation period; `basin --soil-frost 1
--frost-thresholds 16.5,43.5`): Opponitz KGE 0.849 and NSE(log) 0.691 with the literature band and with the proposal
(0.690); Greimpersdorf 0.875 / 0.711 against 0.863 / 0.677 (the mean annual flood maximum goes from -11.3 % to -8.8 %,
the calibration period from -20.7 % to -18.0 %); Traun 0.882 / 0.806 unchanged. Without recalibration only the
direction can be read; the three catchments were then recalibrated with the new
band (section "Recalibration with the frozen band" below); the default stays off and 56 / 83.

Limits. DWD stations are in Bavaria, flat and hilly (358 to 977 m), not Austrian alpine soils or karst; the soil
temperature measured under grass at 5, 10 and 20 cm is a point value, the model a unit mean; the 20 cm score
shows that the index follows the surface frost better than the deeper frost. ERA5-Land soil temperature is a
land-surface model at 9 km and has its own snow insulation and bias; hit rates above 0.5 are the order of what
a temperature-index model can reach against it. The model's Traun snow does not match ERA5-Land snow depth and
the ground there is frozen below the snow for a large share of winter days in ERA5-Land (34 % of the unit days),
which a snow-insulated index cannot reproduce. No Austrian soil temperature record could be used (section above).

## Recalibration with the frozen band (2026-11-23)

Ybbs at Opponitz, Ybbs at Greimpersdorf and Traun at Steeg were recalibrated with soil frost on and the band 16.5 / 43.5 (variant
`band30`, 1500 DDS runs, seeds 1 and 2, configured objective and periods) and compared with the off calibrations of the same seeds and
with the current parameter files; Opponitz also with 3000 runs. Results table and decision: `docs/validation.md`, section
"Recalibration with the frozen band 16.5 / 43.5". In short: the frozen days per winter match ERA5-Land (Opponitz 32 against 29.6,
Greimpersdorf 29-39 against 33.3; the Traun gets 12-14 against 51) and the onset error falls from about +30 days to +5 to +9 days, but the
validation scores do not improve: Opponitz NSE(log) is lower in every seed pair (-0.01 to -0.05), Greimpersdorf KGE is lower in both
seeds (mean -0.028), Traun loses 0.01 KGE and 0.02 NSE(log) in the mean, and the winter flood bias changes sign with the seed. The
cost is small against the DDS seed spread of a single score (up to 0.05 KGE), but no catchment meets the adoption rule, so no catchment
uses frozen soil and the band stays a setting. Output folders: `data/processed/<catchment>/frost/{off,off-s2,band30,band30-s2}`
(Opponitz also `off-e3000-s2`, `band30-e3000`, `band30-e3000-s2`; Traun and Greimpersdorf without the 3000-run folders).

Retest with the layered soil (2026-11-24, `docs/validation.md`, "layered soil and new donors"): the same band in ten donors,
two seeds each (`data/processed/<catchment>/soil/frost-s{1,2}`). The three old donors stay within the seed noise (validation
KGE -0.005 to +0.002 in the mean); the seven new crystalline, Bohemian Massif and Weinviertel donors lose 0.03 to 0.16 in the
calibration objective and 0.04 to 0.18 in validation KGE. Frozen soil stays off everywhere.

## Soil frost view (game)

View `frost` ("Soil frost", `regions/common/views.toml`): share of the season's days with frozen ground per unit
(0 to 1). The season value is the mean of the daily frozen fraction (`SeasonTruth::frozen_fraction`, `observe::truth`).
When the catchment's routine is on, the fraction is the one that drives the hydrology. When it is off, the game
computes the index diagnostically (`Basin::with_frost_diagnostic`, set in `Game::new`): the same recursion from
air temperature and the unit's snow water equivalent, never fed back; test
`game::tests::season_truth_carries_a_diagnostic_frozen_fraction` shows identical discharge with and without it.
The diagnostic uses the literature constants (the proposal above is not applied). Levels:

| Level | Source | Requirement | Uncertainty |
|---|---|---|---|
| 0 | locked | | |
| 1 Soil probes, interpolated | stations (measurand `frozen_fraction`) | station `soil_temperature_station` | 0.03 random, 0.10 persistent, estimated elsewhere from the probes |
| 2 Frost index from weather and snow | model | nodes `weather_stations`, `hydrological_model` | `prior_abs_sigma` 0.3 times the temperature band (0.7 with weather stations) |
| 3 Probes and index | model | level 2 plus a probe | level 2 uncertainty times 0.6 |

The station type `soil_temperature_station` (`regions/common/stations.toml`) is unlocked by the weather-station
node (`unlocks`); its error sizes are game values. The quantity of the view is `temperature` for the band width.
The prior sigma 0.3 reflects the HSS of 0.3 to 0.5 found above; it is a game value. Development preset
`UPSTREAM_DEV_PRESET=frost`, `UPSTREAM_VIEW=frost`; front-end smoke test in `frontend/scripts/smoke.gd`. Test
package: `data/export/ybbs-opponitz-frost` (copy of `ybbs-opponitz`).
