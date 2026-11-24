# 2026-11-24: radiation glacier model in the game and the country model (Oetztaler Ache at Tumpen)

Task: make the radiation glacier model of the albedo work (variant B) available where the game and the country model run, calibrate
it on the Oetztal with the layered soil and the WGMS balances of Vernagtferner (VF) and Hintereisferner (HEF), and try to fix its
lost validation balance and the retreat timing. Implementation: `docs/modules/snow-glacier.md`, sections "One glacier model in every
driver", "Terrain factor of the radiation" and "Initial thickness shaped by the slope". Data written to
`data/processed/glacier-radiation/` (band tables with terrain columns, all runs, packages and campaign tables; see the end).

### The model in every driver

The calibration, the country model (`upstream-cli country run`) and the game (`landscape.rs`) now build their glacier layer from one
`GlacierConfig` read from the parameter file. The temperature-index layer is unchanged bit for bit (the Oetztal runs of the donor and
of variant B give byte-identical simulated series and glacier series before and after; test
`temperature_index_config_builds_the_layer_the_game_built_before`). The game and the country model hand the day's forcing-package
weather to the glacier layer only (the other layers see the same inputs as before), the game's spin-up and previews use the mean
weather of the calendar day. Tests: basin water balance with the radiation model, snow radiation melt, terrain factors and slope
thickness over 25 warm years within 1e-6 mm; handing the weather to the layer equals passing it to the basin (bit for bit); the
climatology keeps the radiation model on days without weather; the terrain factor of an equator-facing 30 degree slope matches the
daily `R_b` of Klein (1977) within 1 %; a ridge shades a cell in winter and not in summer; the game's season loop with a radiation
`params.txt` closes the balance and uses the weather of every day.

### Calibrations (Oetztal, layered soil)

Set-up as the donor: `kge-logkge-mam7-balance-var`, 1500 DDS runs, Hargreaves, 1963-1992 / 1993-2023, start 1961 from the 1969
inventory, firn on, `--soil-layers 1`. The radiation variants use the band table with terrain columns
(`upstream-cli glaciers --latitude`), the terrain factor on and a constant bare-ice albedo of 0.23 (the late-summer satellite mean of
the albedo work, 1985-2025, no trend), so that the parameters transfer to the country and to the years after the record without an
albedo series. All rows are evaluations of the stored parameter files with the final code; balances in mm w.e. per year (WGMS), glacier
area inside the catchment in km2 on 1 October (Austrian Glacier Inventories 1998, 2006, 2015: 114, 102, 82). The calibration objective
of the current model is that of a re-run from its file (the file itself, 1 extra DDS step); B's files were fitted with the earlier code
(before the aquifer fix of the layered-soil entry), hence its low MAM7 now.

| Variant | Cal. objective | Cal. KGE / NSE | Val. KGE / NSE | Jul-Sep val. KGE | Val. MAM7 (obs 3.78) | VF cal. / val. (obs -149 / -875) | HEF cal. / val. (obs -380 / -1137) | Area 1998 / 2006 / 2015 (obs 114 / 102 / 82) |
|---|---|---|---|---|---|---|---|---|
| Current model, temperature index, seed 1 (donor) | 0.9307 | 0.926 / 0.878 | 0.902 / 0.877 | 0.814 | 3.97 | -144 / -895 | -652 / -974 | 94 / 83 / 70 |
| Current model, seed 2 | 0.9165 | 0.887 / 0.811 | 0.867 / 0.764 | 0.667 | 3.94 | -150 / -905 | -630 / -955 | 93 / 82 / 68 |
| B of the albedo work (observed albedo series, no terrain), seed 1 |  | 0.935 / 0.903 | 0.928 / 0.901 | 0.890 | 2.90 | -150 / -826 | -645 / -887 | 98 / 88 / 75 |
| B, seed 2 |  | 0.916 / 0.903 | 0.939 / 0.904 | 0.877 | 1.61 | -154 / -789 | -547 / -820 | 98 / 88 / 74 |
| R1: radiation ice, degree-day snow, seed 1 | 0.8995 | 0.877 / 0.805 | 0.869 / 0.778 | 0.689 | 4.18 | -154 / -754 | -456 / -794 | 103 / 92 / 80 |
| R2: radiation ice and snow, seed 1 | 0.9319 | 0.947 / 0.899 | 0.919 / 0.889 | 0.845 | 3.31 | -151 / -692 | -452 / -719 | 114 / 105 / 93 |
| R2, seed 2 | 0.9168 | 0.912 / 0.884 | 0.888 / 0.871 | 0.777 | 4.48 | -155 / -690 | -382 / -676 | 117 / 110 / 100 |
| R2, seed 3 | 0.9207 | 0.936 / 0.892 | 0.882 / 0.866 | 0.845 | 3.71 | -143 / -601 | -374 / -657 | 113 / 105 / 93 |
| R3: R2 with temperature factor at least 3, seed 1 | 0.9303 | 0.933 / 0.882 | 0.929 / 0.864 | 0.820 | 3.65 | -155 / -708 | -489 / -787 | 103 / 93 / 81 |
| R3, seed 2 | 0.9130 | 0.949 / 0.899 | 0.946 / 0.908 | 0.855 | 1.70 | -152 / -672 | -494 / -768 | 105 / 95 / 83 |
| R3, seed 3 | 0.9338 | 0.955 / 0.911 | 0.922 / 0.901 | 0.872 | 3.85 | -143 / -653 | -485 / -770 | 103 / 93 / 81 |
| R4: R2 with slope thickness, seed 1 | 0.9269 | 0.914 / 0.872 | 0.906 / 0.856 | 0.791 | 3.80 | -156 / -772 | -379 / -810 | 124 / 117 / 104 |
| R4, seed 2 | 0.9188 | 0.907 / 0.871 | 0.904 / 0.852 | 0.787 | 4.54 | -157 / -749 | -381 / -796 | 125 / 118 / 105 |
| R5: R2 with the change term, seed 1 | 0.8538 | 0.874 / 0.830 | 0.914 / 0.831 | 0.709 | 4.79 | -142 / -684 | -445 / -712 | 115 / 106 / 94 |
| T1: temperature index with slope thickness, seed 1 | 0.9087 | 0.931 / 0.871 | 0.926 / 0.867 | 0.851 | 4.24 | -140 / -847 | -770 / -1126 | 105 / 92 / 78 |
| T2: temperature index with the change term, seed 1 | 0.8923 | 0.922 / 0.871 | 0.892 / 0.856 | 0.723 | 4.48 | -156 / -776 | -555 / -876 | 97 / 86 / 74 |

Mean balance by part of the period, mm w.e. per year:

| Glacier, years | Observed | Current model s1 | R2 s1 | R3 s1 | T1 s1 |
|---|---|---|---|---|---|
| HEF 1963-1977 | -169 | -664 | -518 | -486 | -723 |
| HEF 1978-1992 | -591 | -639 | -385 | -493 | -816 |
| HEF 1993-2007 | -924 | -789 | -611 | -655 | -931 |
| HEF 2008-2023 | -1337 | -1148 | -820 | -911 | -1308 |
| VF 1963-1977 | 99 | -34 | -146 | -87 | -66 |
| VF 1978-1992 | -365 | -240 | -155 | -213 | -203 |
| VF 1993-2007 | -640 | -631 | -491 | -506 | -575 |
| VF 2008-2023 | -1096 | -1141 | -881 | -897 | -1102 |

Glacier area per size class of the 1969 outlines in 1998 (observed / current model / R2 s1, km2): below 1 km2 30 / 22 / 31, 1 to 5 km2
37 / 31 / 37, 5 to 10 km2 36 / 34 / 35, above 10 km2 9 / 8 / 10.

Findings:

1. **Snow on the glacier melting by the radiation model (R2) is the structure that pays off.** With degree-day snow (R1, the structure of
   B) the calibration objective drops to 0.90; with the same temperature and shortwave factor for snow and ice and the snow albedo scheme
   (R2) it is 0.917 to 0.932 over three seeds, the same as the current model (0.917 and 0.931), and the discharge is better in every
   seed: calibration KGE 0.91 to 0.95 against 0.89 to 0.93, July to September validation KGE up to 0.85 against 0.67 to 0.81.
2. **The terrain factor fixes the early retreat.** The small glaciers, mostly north-facing cirques, now survive to 1998 as observed
   (31 against 30 km2 below 1 km2; the current model 22), and the catchment area in 1998 is 113 to 117 km2 (observed 114, current
   93 to 94). The HEF calibration balance comes close (-374 to -452 against -380; current -630 to -652).
3. **The validation balance is still lost, in every radiation variant and seed:** VF -601 to -772 (observed -875, current -895 to
   -905), HEF -657 to -810 (observed -1137, current -955 to -974). The radiation model does not respond enough to the warming: from
   1963-1977 to 2008-2023 HEF changes by -302 mm (R2) against -1168 observed (current -484), VF by -735 against -1195 (current -1107).
   With it the retreat after 1998 is too slow (2015: 93 to 100 km2 against 82).
4. **Attempts to restore the sensitivity:** a temperature factor of at least 3 mm K-1 day-1 (R3, my choice; it ends at 3.1 to 3.9 with a
   shortwave factor of 0.0 to 0.5, so in effect a degree-day model for snow and ice) gives the best calibration objective (0.913 to
   0.934) and the best areas (103 to 105 / 93 to 95 / 81 to 83), but the validation balance stays at VF -653 to -708, HEF -768 to -787.
   A change term in the objective (R5 and T2, change of the mean balance between the halves of the calibration years) costs discharge
   and helps neither. The slope-shaped thickness keeps the tongues longer: with the temperature index (T1) it brings the validation
   balances to the observed level (VF -847, HEF -1126) and the areas closer (105 / 92 / 78), but the HEF calibration balance gets worse
   (-770) and the objective drops to 0.909; with the radiation model (R4) the glaciers retreat too slowly (124 / 117 / 104).
5. **Why:** the calibration years contain too little warming and their HEF balance is matched only by small melt factors. Every model
   that meets the HEF calibration balance (-380) has a weak temperature response; the current model keeps a large degree-day factor
   (6.8) and with it the right response, at the price of HEF -652 in the calibration years. All models are too negative on HEF in
   1963-1977 (-486 to -723 against -169), which points at the forcing of the 1960s (sparse high stations in SPARTACUS, undercatch of
   snow at high elevation) rather than at the melt model.

### Country model and game

`upstream-cli country run` on main's 909-unit country model (four donors, the regionalisation and gauges of the layered-soil entry),
only the Oetztal donor file and the glacier band table changed (median KGE over the gauges with 10 years or more):

| Glacier donor | 1963-1992 | 1993-2023 | Oetztal-zone gauges 1963-1992 / 1993-2023 | Inn at Innsbruck, 1993-2023 | Oetztaler Ache at Tumpen, 1993-2023 | Isel at Lienz, 1993-2023 | Salzach at Mittersill, 1993-2023 |
|---|---|---|---|---|---|---|---|
| current model | 0.338 | 0.301 | 0.448 / 0.404 | 0.839 | 0.842 | 0.578 | 0.750 |
| R2 s1 | 0.348 | 0.297 | 0.459 / 0.417 | 0.910 | 0.921 | 0.610 | 0.695 |
| R3 s1 | 0.348 | 0.310 | 0.402 / 0.473 | 0.878 | 0.858 | 0.641 | 0.717 |

The country model runs the radiation model (27 s instead of 21 s for 1950 to 2023). In the game the country package (main's export,
909 units, record years only: it has no weather generator) runs it too; glacier area and ice volume of Austria (observed: 542 km2 in
1969, 471 in 1998, 415 in 2006; volume about 21 km3 in 1969, Patzelt, and 15.9 km3 in 2006, Helfricht et al. 2019, Front. Earth Sci.
7, 68):

| Glacier model | 1969 | 1998 | 2006 | 2015 | 2023 |
|---|---|---|---|---|---|
| current model, area km2 / volume km3 | 454 / 23.4 | 372 / 21.3 | 334 / 19.6 | 290 / 17.4 | 242 / 14.9 |
| R2 s1 | 500 / 27.1 | 454 / 28.5 | 433 / 27.7 | 400 / 26.1 | 366 / 24.0 |

The radiation set of the Oetztal, carried to the wetter and lower glaciers of the Tauern, lets them gain ice until the 1990s (volume
26.1 km3 in 1950, 28.5 in 1998); the observed volume fell by about a quarter from 1969 to 2006.

Campaign to 2100 (Oetztal package with the stand-in climate of the country, patterns of `austria-main/climate`, weather generator
fitted on the Oetztal forcing, default scenario, no player action; test `glacier_campaign_to_2100`), glacier area in km2 and volume in
km3 after the year end:

| Glacier model | 1969 | 1998 | 2023 | 2050 | 2075 | 2100 |
|---|---|---|---|---|---|---|
| current model | 114 / 5.37 | 88 / 4.14 | 53 / 2.38 | 23 / 0.97 | 8 / 0.35 | 2 / 0.12 |
| R2 s1 | 122 / 5.66 | 106 / 4.86 | 75 / 3.33 | 39 / 1.64 | 17 / 0.72 | 7 / 0.29 |
| R3 s1 | 119 / 5.59 | 96 / 4.42 | 63 / 2.81 | 30 / 1.34 | 13 / 0.57 | 5 / 0.22 |

Glaciers retreat plausibly in every model (91 to 95 % of the 2023 volume gone by 2100 at about 2.7 K of global warming); the
radiation model keeps more ice because it reacts less to the warming.

### Decision

**Not adopted; the radiation model stays selectable.** It fits discharge better (Oetztal and the glacier rivers of the country model),
the HEF calibration balance and the retreat to 2006, but in every variant and seed its validation balance is 100 to 270 (VF) and 330
to 480 (HEF) mm w.e. per year less negative than observed (current model: 20 to 30 too negative and 160 to 180 too little), its
balance follows the warming of the last decades at a quarter (HEF) to three fifths (VF) of the observed change, and carried to the rest
of Austria it lets the glaciers grow until the 1990s. A game whose glaciers must follow the warming to 2100 needs the
temperature response more than the better discharge. The Oetztal donor, its package and the country's `[glaciers]` donor are unchanged.
To select it: `glacier_model = "radiation"`, `glacier_snow_model = "radiation"`, `glacier_terrain = true`, `glacier_ice_albedo = 0.23`
and `glacier_bands = "data/processed/glacier-radiation/oetztaler-ache-tumpen/inventory-1969/units-200/glacier-bands.csv"` in the
catchment's `[calibration]` (parameter file of R2 s1: `data/processed/glacier-radiation/runs/cal-radsnow-s1/params.txt`, for the package
`package_params`), and for the country `[glaciers] bands` with the country band table of the same folder.

Data (`data/processed/glacier-radiation/`): `oetztaler-ache-tumpen/inventory-1969/units-200/` and `austria/inventory-1969/units-50/` band
tables with `slope_deg` and `radiation_01..12`; `runs/cal-*` calibrations (`params.txt`, `log.txt`, `simulated.csv`), `runs/ev-*` and
`base-*` evaluations with glacier series; `country/` the country runs; `package-*` the package copies of the campaign runs and
`campaign-*.csv` their tables; `oetztal-climate/` the stand-in climate and weather generator of the Oetztal campaign; `eval.sh`,
`summary.py`, `table.py`, `areas.py` the scripts.

Open points: (1) the forcing of the 1960s on HEF (too negative in every model); a precipitation check against the HEF accumulation
measurements would separate forcing from melt; (2) the temperature response of the radiation model: an hourly or energy-balance
temperature term, or a temperature-dependent turbulent flux, rather than a bound on the factor; (3) the game starts in 1950 from the 1969
outlines (the Oetztal is at 114 to 122 km2 in 1969 instead of 134); (4) horizon of the Oetztal terrain model ends at the border
(Italian ridges cast no shadow); (5) the Oetztal package has no climate files of its own (stand-in patterns of the country here).
