# Frozen ground

Code: `sim/upstream-sim/src/land.rs` (`FrostParams`, `update_frost`, `frozen_fraction`,
`soil_and_response`), `landcover/tile.rs` and `basin.rs` (call sites), switch in
`sim/upstream-cli/src/main.rs` (`--soil-frost 1`) and `sim/upstream-godot/src/package.rs`
(`soil_frost = 1` in `params.txt`). Pipeline: `[calibration] soil_frost = true` in the catchment
configuration, `build_region.py --variant NAME --soil-frost 0|1 --evaluations N`.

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
- Not checked: the Austrian soil moisture and temperature networks of research institutes (for example
  Hydrographischer Dienst or BFW sites) and the ISMN stations, which may hold soil temperature but are
  not open in the same way or were not looked at.

The frost index is therefore unvalidated against observations; it is a literature formulation, parameterless
here, and only its discharge effect is tested.

