# 2026-11-23: Oetztaler Ache at Tumpen, glacier physics (outlines, firn, WGMS) and the final parameters

Task: close the validation gap of the glacier fix (balance 35 to 55 % short) with published physics, then make the
pipeline reproduce the final parameters. Order of evidence: first what the comparison measured, then the physics.

### What the gap was

1. **The comparison, not only the model.** The modelled balance was the area-weighted mean of all 176 glaciers
   of the catchment, the observed series are two single glaciers. The two lie close together in unit 22 but the
   model gives them very different balances (own elevation range, own tongue): with the old final parameters and
   the outlines of the measured glaciers, Vernagtferner (VF, outline 2133 of GI 1) is +252 mm w.e. per year in
   the calibration years and Hintereisferner (HEF, 2125) -593, against -149 and -380 observed, while the basin mean is
   -99 / -143. The glacier layer now closes every outline on its own (`Glacier::end_of_year`, delta-h function and
   size class per outline, `Retreat::DeltaHBySize`) and reports the balance per outline; `--balance-outlines
   vernagtferner-balance=2133,hintereisferner-balance=2125` compares each series with its own glacier. The
   identifiers were checked against the inventory (GI 1: 2125 Hintereis Ferner, 2133 Vernagt Ferner, areas 9.6 km2 each).
2. **The validation series ended early.** The PANGAEA series stop in 2014 (VF) and 2011 (HEF), so the "validation"
   mean (-671 / -980) covered 22 and 19 years, while discharge is validated to 2023. WGMS Fluctuations of Glaciers
   (doi:10.5904/wgms-fog-2026-02-10, "Open access under the requirement of correct citation", wgms.ch 2026-11,
   `pipeline/wgms_balance.py`) is the same record to 2025: over the common years the mean difference to PANGAEA is 0
   (VF) and 13 mm w.e. (HEF), the calibration means are identical (-149, -380). Over the 31 validation years the
   observed means are -875 (VF) and -1137 (HEF): the old "gap" was partly a shorter, less negative observation window.
3. **At-bound parameters.** `glacier_precip_gradient` at its upper bound 0.001 and `degree_day_factor` at 5 were
   compensation for point 1 (and for the missing precipitation of the earlier fix): with outline comparison the
   gradient is 0.0003 and the land factor 3.1, inside their ranges. In the final fit none of the glacier parameters is at a bound
   (ice factor 6.8, snow factor 3.7, gradient 0.0003). Left at the bound of the land column: `snow_correction` 1.49 of
   [0.9, 1.5], see open issues.

### Physics tested (glacier-only fits, no discharge)

Objective `balance-var` alone (balance, correlation and variability of both series over 1963-1992), 1000 to 1200
DDS runs, seed 1, forcing package with Hargreaves PET (`--pet hargreaves --from-year 1961`; identical to the SPARTACUS
run of the glacier fix, checked), start geometry GI 1, outline comparison. Observed: VF -149 / -875, HEF -380 / -1137
(calibration 1963-1992 / validation 1993-2023, WGMS). Modelled, mm w.e. per year:

| Glacier model | Ice factor (mm K-1 day-1; radiation: temperature factor + shortwave factor) | VF cal. / val. | HEF cal. / val. | Val. error VF / HEF (loss against observed loss) |
| --- | --- | --- | --- | --- |
| Old fit (`params-c2`, basin-mean calibration), evaluated per outline | 7.2 | +252 / -452 | -593 / -791 | -48 % / -30 % |
| A temperature index, no firn | 4.9 | -150 / -695 | -519 / -783 | -21 % / -31 % |
| B radiation model (Pellicciotti 2005 eq. 3 with ERA5-Land shortwave, fixed ice albedo) | 2.9 + 3.2 SRF | -155 / -899 | -659 / -923 | +3 % / -19 % |
| C temperature index with firn surface type | 8.4 | -146 / -900 | -680 / -951 | +3 % / -16 % |
| D radiation model with firn surface type and firn albedo | 2.3 + 3.3 SRF | -157 / -910 | -658 / -946 | +4 % / -17 % |

Fixed-parameter ablations (parameters of C, only the named setting changed; val. VF / HEF):
firn off -913 / -952, firn on -900 / -951 (parameters of A: -695 / -783 off, -693 / -783 on): the surface type
feedback moves the balance by at most 20 mm w.e. per year. Glacier snowpack liquid holding 0 / 0.05 / 0.10 and
refreezing factor 0 / 0.05 / 0.20 (the temperature-index refreezing of the snow layer): calibration VF -191 / -146 / -128 and
-85, validation VF -930 / -900 / -893 and -868, i.e. 30 to 60 mm per year, and the effect shrinks under warming only slightly
(calibration +61, validation +32 mm for the largest factor). Refreezing is a small term here, as in GloGEM (3.6 % of the global budget,
Huss and Hock 2015).

Reading. (i) The physics variants differ less than the fits of one variant differ: A and C have the same structure
(firn changes 20 mm) but ice factors of 4.9 and 8.4, and the validation balance differs by 200 mm. The calibration-period
balance does not identify the ice factor (ridge between ice factor, snow factor and `snow_correction`); the sensitivity to
the later warming follows from it. An ice factor in the published range (5 to 10, Hock 2003; here 6.8 to 8.4) reproduces
the stronger loss after 1993 without further physics. (ii) The radiation model gets the same validation balance
as the temperature index with an ice factor of 8; the shortwave brightening in ERA5-Land adds no skill that a
sufficiently high ice factor does not already give, so the temperature-index model (also the one the game
runs, `use_weather = false`) is kept. (iii) Decadal VF balance, observed / modelled in the final run: 1963-72
+119 / -80, 1973-82 -8 / +19, 1983-92 -504 / -361, 1993-2002 -469 / -360, 2003-11 -928 / -986: the trend is reproduced
(model change -906, observed -1047). HEF: -188 / -866, -193 / -465, -759 / -754, -708 / -571, -1269 / -1092:
the early HEF decades are 300 to 700 mm too negative (a tongue that is too strong in the 1960s and 1970s; the observed
HEF and VF differ by 230 mm, the model by 400 to 800), the trend is too weak (-226 modelled, -1081 observed).

Not implemented: ice albedo decay with exposure or darkening (Brock et al. 2000, J. Glaciol. 46(155), 675-688; Oerlemans et
al. 2009; Naegeli and Huss 2017, Ann. Glaciol. 58(75pt2), 119-129) because no albedo series is in the repo and the
parameterisations are site fits (the equations could not be checked against the papers in this session);
heat-conduction refreezing (Huss and Hock 2015, eqs. 4 and 5) because the refreezing the layer has is a small term
(above). Added from published equations: Huss and Hock 2015 section 3.1.4 (surface type, firn factor = mean of snow and ice
factors, eq. 3), Oerlemans and Knap 1998 albedos (firn 0.53, ice 0.34), delta-h size classes per outline (Huss et al. 2010).
Details in `docs/modules/snow-glacier.md`.

### Final calibration (pipeline)

`regions/austria/catchments/oetztaler-ache-tumpen.toml`: forcing package rebuilt without NaN (`forcing.json` carries
`"aggregation": "skip-missing-cells"`, older packages are rebuilt by the pipeline), `pet = "hargreaves"`, `start_year = 1961`,
`glacier_model = "degree-day"`, `glacier_firn = true`, start geometry GI 1, WGMS series with their outlines,
objective `kge-logkge-mam7-balance-var`, 1500 DDS runs, calibration 1963-1992, validation 1993-2023. The results below are
evaluations of the stored parameter file (`units-200/params-basin-karst-glacier.txt`, four decimals).

| Run | Cal. KGE | Val. KGE | Val. NSE | Val. NSE(log) | Jul-Sep val. KGE | MAM7 val. (obs 3.78) | VF cal. / val. | HEF cal. / val. | Area 1998 / 2006 / 2015, km2 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Glacier fix (final), old forcing set-up, basin-mean balance | 0.942 | 0.874 | 0.864 | 0.916 | 0.828 | 2.87 | -149 / -425 | -190 / -443 | 117 / 109 / 98 |
| Seed 1 (in-run values) | 0.892 | 0.898 | 0.835 | 0.895 | 0.729 | 4.68 | -149 / -784 | -666 / -914 | n/a |
| **Seed 2 (final)** | 0.922 | 0.927 | 0.868 | 0.932 | 0.822 | 4.24 | -145 / -843 | -695 / -940 | 97 / 86 / 74 |
| Observed | | | | | | 3.78 | -149 / -875 | -380 / -1137 | 114 / 102 / 82 |

Balances in mm w.e. per year against the WGMS series (the first row against the shorter PANGAEA series, observed
-671 / -980; with the new comparison its parameters give -452 / -791).

Goal check. Validation balance within 20 % of the observed: VF -4 %, HEF -17 % (yes). Validation KGE 0.927 (at least 0.85, yes;
NSE(log) 0.932). MAM7 4.24 against 3.78 m3/s: +12 % (before 2.87, -24 %); the seed-1 optimum has +24 %. Not reached:
the HEF balance in the calibration years (-695 against -380) and the modelled area, which now retreats too fast before 1998 (97
against 114 km2, loss 1969-1998 30 against 20 km2; the run starts in 1961 on the 1969 outline) and too slowly after
2006 (-12 against -20 km2 between 2006 and 2015). Seeds 1 and 2 reach different optima (cal. objective: KGE 0.892 against 0.922,
val. MAM7 4.68 against 4.24; both ice factors 5.1 and 6.8); the seed with the better calibration-period fit is kept, the
spread between seeds is a measure of the uncertainty of the discharge-related parameters.

Parameters at a bound (final): `snow_correction` 1.49 of [0.9, 1.5], `field_capacity` 55.9 of [50, 600], `beta` 19.99 of [0, 20],
`upper_threshold` 98.2 of [1, 100], `conduit_fraction` 0.008 of [0, 1], `matrix_k_days` 26.4 of [10, 1000]. None of the glacier
parameters. `snow_correction` at the bound has the same cause in every fit of this catchment: snowfall at glacier elevation is
under-recorded by the forcing (SPARTACUS, and the 1.5 bound of `land::PARAM_BOUNDS`, which is shared by all catchments and was not
changed). The precipitation gradient of the glacier layer cannot replace it for the land above the mean unit elevation.

Outputs: `units-200/params-basin-karst-glacier.txt` (final parameters, reproduced exactly by `build_region.py ... --steps calibrate`, seed 2, 1500 runs), `units-200/simulated-glacier.csv`,
`units-200/forcing` and `units-40/forcing` (NaN-free), `glaciers/inventory-<year>/`, `glaciers/validation/*-balance.csv` (WGMS; the PANGAEA copies are `*-balance-pangaea.csv`).

Open issues. (1) HEF in the early decades and the contrast between VF and HEF (a single unit-mean climate for both; a
glacier-specific accumulation or the measured area history are not modelled). (2) Area history (retreat too fast before 1998, too slow
afterwards): the thickness of the tongue comes from volume-area scaling, Farinotti et al. (2019) thickness is non-commercial and
only usable offline. (3) The valley-scale snow undercatch above the glaciers (bound of `snow_correction`). (4) The two DDS seeds differ
in discharge skill: one calibration is not a distribution. (5) `frontend/check.sh`: build, import and parse pass; the smoke
steps fail because `data/export/ybbs-opponitz/climate/scenario.csv` is missing in the shared data folder (stale export of
another work stream), not because of the glacier code.
