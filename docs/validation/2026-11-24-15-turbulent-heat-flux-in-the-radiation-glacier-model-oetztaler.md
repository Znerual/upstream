# 2026-11-24: turbulent heat flux in the radiation glacier model (Oetztaler Ache at Tumpen)


Task: give the radiation glacier model (R2 of the previous entry, "radiation glacier model in the game and the country model")
a stronger, physically based temperature response through a turbulent heat flux in the daily energy balance of the melting snow
and ice, recalibrate it on the Oetztal exactly as R2 and compare. Implementation and sources: `docs/modules/snow-glacier.md`,
section "Turbulent heat flux of the melting surface" (`upstream_sim::turbulent`). Branch `sim/glacier-turbulent-flux`; runs in
`data/processed/glacier-flux/` (see the end).

### Formulation

`M = TF T + SRF (1 - alpha) G + (H + LE) / L_f`, the first two terms Pellicciotti et al. (2005) eq. 3 as before, `H` and `LE` the
bulk aerodynamic fluxes of a melting surface (`T_s` = 0 C) of Hock and Holmgren (2005) eqs. 13 and 14 and Braithwaite (1995)
eqs. 6 and 7, `z0m` 2.24 mm on ice and 2 mm on snow (Brock et al. 2006), `z0T = z0q = z0m / 100` (Hock and Holmgren 2005),
stability by the bulk Richardson number (Braithwaite 1995 eqs. 10 and 12); the latent heat moves vapour. Only on days with a
daily mean band temperature above 0 C. The roughness is fixed, so the calibration can lower `TF` and `SRF` but not the new term.

Wind: the package has wind, but its ERA5-Land 2 m wind is 0.55 to 0.65 m s-1 in summer over the Oetztal units, about a fifth of
the station winds next to the glaciers (PANGAEA: Vernagtbach 2640 m 3.2 m s-1, Hintereis 3026 m 3.6 m s-1 on the same days, against
0.63 and 0.62 m s-1 of the package). The glacier band takes the package wind times 5.1 (`glacier_wind_factor`, the mean station
ratio after reducing the 4 m Hintereis sensor to 2 m). With the package wind as is (factor 1) the term is negligible: R2 s1 with it
changes no balance by more than 2 mm w.e. per year.

Without the term every layer is bit-identical to the code before (golden hashes recorded on that code, test
`layers_without_the_turbulent_flux_are_bit_identical_to_before`), and the CLI output (simulated series, glacier series, balances per
unit and outline, snow albedo) of the current model and of R2 s1 is byte-identical. Further tests: sensible heat against
Braithwaite (1995) fig. 1 and table 3, energy and mass closure (`docs/modules/snow-glacier.md`).

### Calibrations (Oetztal, layered soil)

Set-up as R2: `kge-logkge-mam7-balance-var`, 1500 DDS runs, Hargreaves, 1963-1992 / 1993-2023, start 1961 from the 1969 inventory,
firn on, `--soil-layers 1`, band table with terrain columns, terrain factor on, ice albedo 0.23, snow melting by the radiation model,
WGMS balances of Vernagtferner (VF) and Hintereisferner (HEF) with their outlines; F: plus `--glacier-turbulent richardson
--glacier-wind-factor 5.1`, three seeds; N: the same with neutral exchange (no stability correction), seed 1 only, to see whether
the stability correction limits the response. Rows of the earlier models from the previous entries' runs (unchanged code paths).
Balances mm w.e. per year, area of the catchment's glaciers in km2 on 1 October.

| Variant | Cal. objective | Cal. KGE / NSE | Val. KGE / NSE | Jul-Sep val. KGE | Val. MAM7 (obs 3.78) | VF cal. / val. (obs -149 / -875) | HEF cal. / val. (obs -380 / -1137) | Area 1998 / 2006 / 2015 (obs 114 / 102 / 82) |
|---|---|---|---|---|---|---|---|---|
| Current model (temperature index) s1 | 0.9307 | 0.926 / 0.878 | 0.902 / 0.877 | 0.814 | 3.97 | -144 / -895 | -652 / -974 | 94 / 83 / 70 |
| Current model s2 | 0.9165 | 0.887 / 0.811 | 0.867 / 0.764 | 0.667 | 3.94 | -150 / -905 | -630 / -955 | 93 / 82 / 68 |
| R2 s1 | 0.9319 | 0.947 / 0.899 | 0.919 / 0.889 | 0.845 | 3.31 | -151 / -692 | -452 / -719 | 114 / 105 / 93 |
| R2 s2 | 0.9168 | 0.912 / 0.884 | 0.888 / 0.871 | 0.777 | 4.48 | -155 / -690 | -382 / -676 | 117 / 110 / 100 |
| R2 s3 | 0.9207 | 0.936 / 0.892 | 0.882 / 0.866 | 0.845 | 3.71 | -143 / -601 | -374 / -657 | 113 / 105 / 93 |
| R3 (TF at least 3) s1 | 0.9303 | 0.933 / 0.882 | 0.929 / 0.864 | 0.820 | 3.65 | -155 / -708 | -489 / -787 | 103 / 93 / 81 |
| R3 s2 | 0.9130 | 0.949 / 0.899 | 0.946 / 0.908 | 0.855 | 1.70 | -152 / -672 | -494 / -768 | 105 / 95 / 83 |
| R3 s3 | 0.9338 | 0.955 / 0.911 | 0.922 / 0.901 | 0.872 | 3.85 | -143 / -653 | -485 / -770 | 103 / 93 / 81 |
| **F s1** | 0.9317 | 0.951 / 0.903 | 0.920 / 0.886 | 0.856 | 4.51 | -151 / -727 | -499 / -810 | 100 / 89 / 76 |
| **F s2** | 0.9194 | 0.930 / 0.881 | 0.926 / 0.854 | 0.798 | 3.20 | -150 / -736 | -487 / -806 | 100 / 89 / 76 |
| **F s3** | 0.9121 | 0.934 / 0.897 | 0.902 / 0.866 | 0.816 | 4.27 | -157 / -691 | -651 / -859 | 99 / 89 / 78 |
| N (neutral) s1 | 0.9338 | 0.950 / 0.909 | 0.938 / 0.899 | 0.877 | 3.91 | -158 / -767 | -578 / -878 | 92 / 83 / 69 |

Fitted melt factors: F `TF` 0.68 / 0.54 / 1.30 mm K-1 day-1 and `SRF` 1.39 / 1.55 / 0.99 mm per MJ m-2 (R2 s1: 1.01 and 1.64), N 0.40
and 1.32. The precipitation gradient ends at its lower bound 0 in F s1 and s2.

Sensitivity of the annual balance to summer temperature: least-squares slope of the annual balance (hydrological years 1963 to 2023)
on the June to September mean temperature of the forcing package over the glacier's units (band-area weighted), the same temperature
for the observed and the modelled balance (`data/processed/glacier-flux/sensitivity.py`), mm w.e. per K:

| Glacier | Observed | Current model s1 / s2 | R2 s1 / s2 / s3 | R3 s1 | F s1 / s2 / s3 | N s1 |
|---|---|---|---|---|---|---|
| VF | -473 (r -0.79) | -524 / -527 | -364 / -356 / -307 | -384 | -373 / -386 / -352 | -401 |
| HEF | -506 (r -0.76) | -387 / -389 | -250 / -242 / -235 | -301 | -277 / -283 / -245 | -301 |

The observed values agree with Braithwaite and Hughes (2022, J. Glaciol. 68(271), 901-911, tables 3 and 4: HEF -550 to -620, VF -470
to -490 mm w.e. per K against May to September temperature at the median altitude).

Mean balance by part of the period (mm w.e. per year) and change from the first to the last part:

| Glacier, years | Observed | Current model s1 | R2 s1 | F s1 | F s2 | F s3 | F s1 without the term |
|---|---|---|---|---|---|---|---|
| HEF 1963-1977 | -169 | -664 | -518 | -559 | -541 | -703 | -100 |
| HEF 1978-1992 | -591 | -639 | -385 | -439 | -432 | -599 | 17 |
| HEF 1993-2007 | -924 | -789 | -611 | -680 | -680 | -752 | -274 |
| HEF 2008-2023 | -1337 | -1148 | -820 | -933 | -925 | -958 | -548 |
| HEF change | -1168 | -484 | -302 | -374 | -384 | -255 | -448 |
| VF 1963-1977 | 99 | -34 | -146 | -128 | -120 | -109 | 101 |
| VF 1978-1992 | -365 | -240 | -155 | -170 | -175 | -198 | 134 |
| VF 1993-2007 | -640 | -631 | -491 | -514 | -517 | -501 | -114 |
| VF 2008-2023 | -1096 | -1141 | -881 | -927 | -942 | -870 | -480 |
| VF change | -1196 | -1107 | -735 | -798 | -822 | -761 | -580 |

Findings:

1. **Discharge: the gain of the radiation model is kept.** Calibration objective 0.912 to 0.932 (R2 0.917 to 0.932), validation KGE
   0.90 to 0.93 (R2 0.88 to 0.92, current model 0.87 to 0.90), July to September validation KGE 0.80 to 0.86.
2. **The validation balance is still lost.** VF -691 to -736 (observed -875; R2 -601 to -692), HEF -806 to -859 (observed -1137; R2
   -657 to -719). Against the seed means of R2 the term closes about a quarter of the VF gap and a third of the HEF gap; F is on the level of R3.
3. **The warming response grows only a little.** HEF -245 to -283 mm w.e. per K (R2 -235 to -250, observed -506), VF -352 to -386 (R2
   -307 to -364, observed -473). From 1963-1977 to 2008-2023 HEF changes by -255 to -384 against -1168 observed.
4. **Why the daily term does not carry the warming.** With the fitted parameters of F s1 the term supplies 385 to 460 mm w.e. per year
   of the HEF melt in every 15-year part (difference to the same run without it); it does not grow with the 2 K summer warming of the
   forcing. Three reasons: (a) with the stability factor `H` is nearly flat in temperature above about 6 K at the glacier wind
   (`T (1 - 5 Ri)^2` with `Ri` about 0.007 T per K), which is where the tongue is; (b) the term melts the tongues faster (catchment
   glacier area 100 / 89 / 76 km2 in 1998 / 2006 / 2015 against 128 / 125 / 120 without it and 114 / 102 / 82 observed), and a glacier
   that has lost its tongue has a less negative balance later; (c) the calibration takes back melt elsewhere (`TF`, `SRF`, precipitation
   gradient at 0). Without the stability correction (N) the response is a little larger (HEF -301, VF -401 mm w.e. per K, validation
   VF -767 and HEF -878) and the discharge the best of all runs (validation KGE 0.938, NSE 0.899), but the balance gap stays (HEF 260 mm
   w.e. per year short) and the area falls below the observed one (92 / 83 / 69 km2), like the current model's.
5. All models stay too negative on HEF in 1963-1977 (-541 to -703 against -169), which again points at the forcing of the 1960s.

### Decision

**Not adopted, and the country model was not run.** The daily turbulent flux keeps the discharge gain of the radiation model but does
not fix the validation balance (HEF still 280 to 330 mm w.e. per year short) or the warming response (HEF at about half, VF at three
quarters to four fifths of the observed sensitivity), so by the task's condition the country run and the comparison of the country package's
ice volume were skipped. The term stays selectable (`--glacier-turbulent`, off by default); the temperature-index model stays the
default and the Oetztal donor is unchanged. An hourly step (diurnal cycle of the temperature and of the stability) was not started; it
needs a decision.

Data (`data/processed/glacier-flux/`, not in git): `runs/cal-flux-s{1,2,3}`, `runs/cal-flux-neutral-s1` (calibrations: `params.txt`,
`log.txt`, `simulated.csv`), `runs/ev-*` evaluations with glacier series, `runs/before-*` and `runs/after-*` (byte-identity check:
code before and after with the term off), `runs/x-*` experiments (the term on R2 s1 with three stability options and wind factors 1
and 5.4, F s1 without the term and with the other stability options); `eval.sh`, `table.py`, `sensitivity.py`, `periods.py`,
`stationwind.py` (station against package wind; run from the repository root), `bin/` the binaries used.
