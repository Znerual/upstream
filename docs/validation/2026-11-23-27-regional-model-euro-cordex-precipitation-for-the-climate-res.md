# 2026-11-23: regional-model (EURO-CORDEX) precipitation for the climate response of the Ybbs

Question: the 15-model CMIP6 pattern dries the summer (-3.8 %/K, 14 of 15 models negative) and with it the runoff
(-5.9 % at +2 K with CO2), where regional models (ÖKS15) show no summer change. Do EURO-CORDEX models agree with ÖKS15 for
the Ybbs box, and what does the climate response of the Ybbs look like with their precipitation?

### Runs and licences

Source: ESGF (the Copernicus CDS needs a licence accepted in the web account, which the agent did not do; see
`docs/verification.md` 7.4), EUR-11 (0.11 degree), monthly `pr` and, for HIRHAM5 only, `tas`; historical and RCP8.5
(RCP4.5 was not fetched: the data nodes of DKRZ and CEDA deliver whole files at 2 to 3 MB/s and their OPeNDAP services
were down, 0.9 GB of precipitation per run and experiment; only the DMI node subsets). The mean of the 71 model cells
within 0.25 degree of the catchment box (47.65-48.2 N, 14.6-15.3 E) is used. Global warming `x` is the driving CMIP5
model's own global mean `tas` (ESGF CMIP5, area weighted, same ensemble member as the RCM run), baseline 1985-2014, 21-year
smoothing, slope through the origin on 1960-2090: exactly the definition of the CMIP6 fit (`climate patterns-monthly`).
15 of the 16 requested GCM-RCM pairs (5 RCMs, 5 driving models) are usable; run table (P and the seasons per K of global
warming; all runs "unrestricted" on the evidence of the CDS catalogue, see the verification entry; data in
`data/raw/euro-cordex/`, converted tables in `data/processed/ybbs-greimpersdorf/cordex/`):

| Driving model | RCM, member | Node, file version | tas K/K | P annual %/K | P DJF %/K | P JJA %/K |
|---|---|---|---|---|---|---|
| CNRM-CM5 | CCLM4-8-17 (CLMcom) r1i1p1 | DKRZ v20140515 | n/a | +2.6 | +4.0 | +1.5 |
| CNRM-CM5 | HIRHAM5 (DMI) r1i1p1 | DMI v20190208 | 0.97 | +1.7 | +3.7 | -0.9 |
| CNRM-CM5 | RACMO22E (KNMI) r1i1p1 | DKRZ v20181212 | n/a | +4.0 | +1.6 | +5.1 |
| CNRM-CM5 | REMO2015 (GERICS) r1i1p1 | DKRZ v20200713 | n/a | +1.6 | -1.1 | +0.3 |
| HadGEM2-ES | HIRHAM5 r1i1p1 | DMI v20190512 | 1.02 | +2.2 | +5.7 | -0.3 |
| HadGEM2-ES | HadREM3-GA7-05 (MOHC) r1i1p1 | CEDA v20200330 | n/a | +1.8 | +7.0 | -3.9 |
| HadGEM2-ES | RACMO22E r1i1p1 | DKRZ v20160620 | n/a | +3.3 | +4.8 | +2.6 |
| IPSL-CM5A-MR | HIRHAM5 r1i1p1 | DMI v20201101 | 0.98 | +2.4 | +3.2 | +2.9 |
| MPI-ESM-LR | CCLM4-8-17 r1i1p1 | DKRZ v20140515 | n/a | +0.8 | +4.1 | -3.8 |
| MPI-ESM-LR | HIRHAM5 r1i1p1 | DMI v20200113 | 0.99 | +3.2 | +5.1 | +0.6 |
| MPI-ESM-LR | RACMO22E r1i1p1 | DKRZ v20190619 | n/a | +4.4 | +5.3 | +2.4 |
| MPI-ESM-LR | REMO2015 r3i1p1 | DKRZ v20190925 | n/a | +2.9 | +5.5 | -1.1 |
| NorESM1-M | HIRHAM5 r1i1p1 | DMI v20190522 | 1.09 | +3.3 | +2.7 | +2.3 |
| NorESM1-M | RACMO22E r1i1p1 | DKRZ v20190415 | n/a | +2.7 | 0.0 | +1.5 |
| NorESM1-M | REMO2015 r1i1p1 | DKRZ v20181107 | n/a | +2.9 | +1.5 | +0.1 |

Left out and why: MOHC-HadGEM2-ES driven CCLM4-8-17 (the published files, v20150320, hold precipitation of +-3e38; the
SHA-256 of the downloaded file equals the one of the ESGF index, so the data are broken at the source); all
EC-EARTH-driven runs (the CMIP5 global temperature of EC-EARTH is only on the ICHEC node, which was down) and
the MIROC5-driven runs (only RCP2.6 in EUR-11 monthly on the ESGF); runs with other RCMs for volume (COSMO-crCLIM, ALADIN, WRF, RegCM). The
December 2005 of the HadGEM2-driven HIRHAM5 and RACMO22E runs is missing between the historical and the scenario file and
was filled with the mean of December in the five years before and after (`filled_months` in `cordex/runs.csv`). With the
driving models as the unit (the regional runs of one driver averaged first) the ensemble has 5 members; averaging the 15
runs gives the same within 0.5 %/K (table below).

### Monthly precipitation sensitivities, %/K of global warming (mean, standard deviation across members in brackets)

| Month | CMIP6, 15 models | EURO-CORDEX, 5 drivers (15 runs) | EURO-CORDEX range of the driver means |
|---|---|---|---|
| Jan | +5.4 (5.3) | +3.4 (4.7) | +0.6 to +11.7 |
| Feb | +7.2 (6.2) | +3.7 (4.9) | -1.1 to +11.9 |
| Mar | +5.2 (4.8) | +1.3 (2.4) | -1.1 to +4.3 |
| Apr | +2.1 (4.3) | +2.3 (4.3) | -3.9 to +8.1 |
| May | +0.2 (5.0) | +2.9 (2.6) | -1.3 to +5.5 |
| Jun | -3.2 (5.3) | +0.9 (1.6) | -1.8 to +2.2 |
| Jul | -4.5 (5.6) | 0.0 (2.4) | -3.6 to +2.7 |
| Aug | -3.8 (3.7) | +1.9 (4.5) | -2.5 to +9.2 |
| Sep | -3.3 (4.1) | +2.3 (7.6) | -5.0 to +14.4 |
| Oct | +0.9 (3.7) | +3.8 (3.4) | +0.1 to +7.7 |
| Nov | +4.4 (3.9) | +5.5 (3.3) | +1.3 to +10.1 |
| Dec | +5.1 (3.9) | +3.3 (3.0) | +1.0 to +8.4 |
| DJF | +5.9 | +3.5 | |
| MAM | +2.5 | +2.2 | |
| JJA | **-3.8** | **+0.9** | |
| SON | +0.7 | +3.9 | |
| year (mean of the months) | +1.3 | **+2.6** | |

(CMIP6 column: `patterns-monthly.csv`; EURO-CORDEX: `patterns-cordex-regional.csv`, written by `upstream-cli climate
patterns-regional --regional-out`; unweighted over the 15 runs: DJF +3.5, JJA +0.6, year +2.7.) Temperature per K of
global warming in the box: CMIP6 1.42 (t_max) and 1.29 K/K (t_min), annual mean 1.36; EURO-CORDEX (HIRHAM5 only, 5 runs
with `tas`) 1.01 K/K (DJF 1.07, JJA 1.00): the CMIP5-driven regional runs warm the box less per K of global warming than
the CMIP6 models, in line with ÖKS15 (Austria +4.0 K for RCP8.5 2071-2100, which is 1.04 per K of the 3.85 K global warming of these drivers).

### Comparison in ÖKS15 terms (RCP8.5/SSP5-8.5 2071-2100 and 2021-2050 against 1971-2000, `pipeline/cordex_check.py`)

| Source | Global K | Local T K | P DJF | P JJA | P year |
|---|---|---|---|---|---|
| ÖKS15 (Chimani et al. 2016, 13 EURO-CORDEX runs, median, Austria), RCP8.5 2071-2100 | - | +4.0 | +23 % | -0.7 % | - |
| ÖKS15, RCP4.5 2021-2050 | - | +1.3 | +11 % | +0.5 % | - |
| This ensemble, EURO-CORDEX RCP8.5 2071-2100 (5 drivers) | 3.85 | 3.9 (HIRHAM5) | +13.4 % | +3.0 % | +9.4 % |
| This ensemble, RCP8.5 2021-2050 | 1.45 | 1.3 | +6.6 % | +4.2 % | +6.4 % |
| CMIP6 15 models, SSP5-8.5 2071-2100 | 4.23 | 5.7 | +22.1 % | **-18.2 %** | +1.9 % |
| CMIP6 15 models, SSP5-8.5 2021-2050 | 1.53 | 2.4 | +10.7 % | -1.9 % | +5.4 % |

Per K of global warming ÖKS15 gives about +6 %/K in winter (RCP8.5 late, dividing by the 3.85 K of our drivers) to
+8 to +9 %/K (RCP4.5 near, about 1.2 to 1.4 K assumed; the report states local temperature only), and about zero in
summer. The regional ensemble reproduces the **summer** (+0.9 %/K, range -3.9 to +5.1 across runs, ÖKS15 about 0)
and the annual precipitation, but its **winter** (+3.5 %/K, +13 % late in the century) is lower than ÖKS15 (+23 %); the
ÖKS15 median is over 13 runs with different drivers and the whole of Austria, this ensemble is 15 runs of 5 drivers and
a 1 degree box. The CMIP6 ensemble has the winter signal (+22 %) of ÖKS15 but not the summer one (-18 % against about 0):
the summer drying of the raw global models is not found in the regional models driven by CMIP5 models. The runs differ
more by RCM than by driver (JJA from -3.9 %/K for HadREM3 and -3.8 for CCLM driven by MPI-ESM-LR to +5.1 for
RACMO22E driven by CNRM-CM5); the five HIRHAM5 runs give -0.9 to +2.9.

### Climate-response experiment with the regional precipitation (`climresp_experiments.py --set table --precipitation-source euro-cordex`, `climresp/table-cordex/`)

Same set-up as the table below: calibrated `mam7/params.txt`, record 1951-2023 warmed day by day, CO2 held at 500/600/700 ppm
for +1/+2/+3 K and 507 ppm for SSP2-4.5 2050, changes of the CO2 runs against the observed-CO2 baseline. The
pattern is `patterns-monthly-cordex.csv`: temperature, humidity, radiation and wind from the 15 CMIP6 models, total
precipitation from EURO-CORDEX, the heavy/light split shifted as for the CMIP6 table. CMIP6-pattern column from
`climresp/table-ens15/`.

| Quantity | baseline (obs. CO2) | +1 K, 500 ppm | +2 K, 600 ppm | +3 K, 700 ppm | SSP2-4.5 2050, 507 ppm |
|---|---|---|---|---|---|
| Mean discharge, EURO-CORDEX P (m3/s) | 30.6 | 30.7 (+0.1 %) | 30.6 (-0.2 %) | 30.5 (-0.6 %) | 30.6 (-0.2 %) |
| Mean discharge, CMIP6 P | 30.6 | 29.8 (-2.8 %) | 28.8 (-5.9 %) | 27.8 (-9.2 %) | 29.4 (-3.9 %) |
| MAM7 (m3/s), EURO-CORDEX P | 8.69 | 8.82 (+1.5 %) | 8.62 (-0.9 %) | 8.37 (-3.7 %) | 8.79 (+1.1 %) |
| MAM7, CMIP6 P | 8.69 | 8.45 (-2.8 %) | 7.88 (-9.4 %) | 7.23 (-16.8 %) | 8.30 (-4.6 %) |
| Winter 7-day minimum, EURO-CORDEX P (m3/s) | 10.54 | 11.75 (+11.5 %) | 12.25 (+16.2 %) | 12.55 (+19.1 %) | 12.00 (+13.9 %) |
| Winter 7-day minimum, CMIP6 P | 10.54 | +8.8 % | +10.8 % | +10.3 % | +10.4 % |
| Jul-Nov 7-day minimum, EURO-CORDEX P (m3/s) | 10.39 | 9.93 (-4.4 %) | 9.45 (-9.1 %) | 9.01 (-13.2 %) | 9.74 (-6.2 %) |
| Jul-Nov 7-day minimum, CMIP6 P | 10.39 | -9.2 % | -18.4 % | -27.1 % | -12.3 % |
| Q DJF, EURO-CORDEX P | 27.65 | +22.9 % | +37.7 % | +45.7 % | +28.7 % |
| Q DJF, CMIP6 P | 27.65 | +23.2 % | +38.6 % | +47.1 % | +29.2 % |
| Q JJA, EURO-CORDEX P | 29.43 | -4.4 % | -8.6 % | -12.6 % | -6.1 % |
| Q JJA, CMIP6 P | 29.43 | -11.9 % | -22.9 % | -32.8 % | -15.7 % |
| Q SON, EURO-CORDEX P | 24.81 | +2.5 % | +3.7 % | +4.2 % | +2.7 % |
| Q SON, CMIP6 P | 24.81 | -4.3 % | -10.1 % | -16.7 % | -5.9 % |
| Evapotranspiration, EURO-CORDEX P (mm/yr) | 644 | +5.5 % | +11.7 % | +18.1 % | +7.5 % |
| Evapotranspiration, CMIP6 P | 644 | +5.5 % | +11.7 % | +17.9 % | +7.5 % |
| Precipitation, EURO-CORDEX P (mm/yr) | 1557 | +2.4 % | +4.8 % | +7.2 % | +3.0 % |
| Precipitation, CMIP6 P | 1557 | +0.7 % | +1.4 % | +2.1 % | +0.9 % |

(Without CO2 the +2 K runs give Q -2.0 % with EURO-CORDEX against -7.8 % with CMIP6 precipitation; MAM7 -3.3 % against
-11.7 %; the other rows of the table, Q MAM -21.8 %, Q95 -6.6 %, annual maximum +13.0 %, snow store -59 %, are in
`climresp/table-cordex/report.md`.)

Reading: with the summer change of the regional models the annual runoff change at +2 K with CO2 goes from -5.9 % to
-0.2 % (+0.1 % at +1 K, -0.6 % at +3 K) and MAM7 from -9.4 % to -0.9 %, i.e. into the 0 to +1 % range that the
literature implied; the winter changes (Q DJF +38 %, winter minimum +16 %), the evapotranspiration (+11.7 %, driven by
temperature, radiation and CO2, not by precipitation) and the snow store are unchanged. The remaining negative values
are in the autumn minimum (Jul-Nov 7-day -9 % at +2 K) and summer discharge (-8.6 %): the precipitation of the regional
ensemble is +4.8 % at +2 K (+0.9 %/K in summer, +3.9 %/K in autumn), the extra precipitation of 75 mm per year is
matched by an extra evapotranspiration of 75 mm. The rising winter low flow in the literature is reproduced (+16 %).

### Caveats and open issues

- The winter signal of the regional ensemble (+3.5 %/K) is below ÖKS15 (about +6 %/K) and below CMIP6 (+5.9 %/K); the
  experiment table takes the regional value in every month. A blend that uses the regional precipitation only where
  it differs systematically from the global models (June to October) is an option; the file switch does not do it.
- 5 drivers, 15 runs: one run each, CMIP5-driven (RCP8.5, not RCP4.5), not the CMIP6-driven EURO-CORDEX runs; RCP8.5 is
  the high-warming end (fit range 3.1 to 4.4 K). Spread across drivers is as large as the signal in single months
  (standard deviations in the table); the seasonal means are the robust numbers.
- The regional models are not bias-adjusted (precipitation of the box 1090 to 1640 mm/yr in 1985-2005, the observed
  mean in the model record 1557 mm/yr); only relative changes enter, as for the CMIP6 patterns.
- Temperature of the regional runs was fetched for HIRHAM5 only; temperature, humidity, radiation and wind of the game
  stay with the CMIP6 patterns (1.36 K per K in the annual mean in the box, against 1.0 in the regional runs). The pair of
  CMIP6 temperature and regional precipitation is internally inconsistent in local warming (precipitation per K of global
  warming from CMIP5-driven models, temperature from CMIP6): it is the stated definition (per K of global warming) and
  the winter/summer comparison with ÖKS15 above is the check.
- `heavy_day_mm` and the number of models of the table are those of the CMIP6 daily ensemble (the `models` column of
  `patterns-monthly-cordex.csv` says 15, which is the CMIP6 count).
