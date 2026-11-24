# 2026-11-23: climate layer end to end, Ybbs at Greimpersdorf under warming

Pattern scaling coefficients (4 CMIP6 models, `docs/modules/climate-layer.md`), observed global
temperature as `T_hist`, and the calibrated Greimpersdorf model (units-200, `mam7/params.txt`,
KGE 0.854 calibration and 0.887 validation, reproduced by the baseline run) driven by the record
1950-2023 with every day warmed by `upstream-cli climate perturb`. Water balance 1951-2023 (the
degree-day routine of the land column; no glaciers; radiation, wind and land cover unchanged;
Penman-Monteith with the pattern's temperature and humidity). Reproduce:
`pipeline/climresp_experiments.py regions/austria/catchments/ybbs-greimpersdorf.toml --set table` (this first table was
made with the older `climate_experiments.py`, now removed; the table of the 2026-11-23 climate response entry replaces it).

Checks of the pieces:

| Check | Result | Reference |
|---|---|---|
| Pattern annual mean temperature sensitivity | 1.30 K per K (DJF 1.12, JJA 1.71) | ÖKS15: +1.3 K 2021-2050 and +2.3 K 2071-2100 (RCP4.5) for 1.0-1.7 K global warming |
| Precipitation closure: annual precipitation change at +1 K through `perturb` | +0.3 % | pattern annual mean of the monthly total sensitivities +0.3 to +0.5 %/K |
| Vapour pressure sensitivity | +6 to +9 % per K | Clausius-Clapeyron 6-7 % per K local, times 1.3 local warming |
| FaIR central run against HadCRUT5 | 2011-2020: 0.91 against 1.12 K; 1981-2010: 0.40 against 0.71 K | motivates the observed `T_hist` |
| Replay: record applied in its own year | `dT = 0` exactly (test) | |
| Game 2050 (SSP2-4.5 test extract) | `dT` 0.71 K (weather year 2023) to 1.55 K (1950s) | |

Changes against the baseline (means over 1951-2023; `+1K` etc. are constant global warming, `2050` is the SSP2-4.5
climate of 2050 applied to every year of the record):

| Quantity | baseline | +1 K | +2 K | +3 K | SSP2-4.5 2050 |
|---|---|---|---|---|---|
| Mean discharge (m3/s) | 30.5 | 29.4 (-3.6 %) | 28.4 (-6.9 %) | 27.4 (-10.0 %) | 29.1 (-4.7 %) |
| Winter (DJF) | 27.6 | +15.1 % | +24.5 % | +28.7 % | +19.1 % |
| Spring (MAM) | 40.4 | -13.7 % | -23.3 % | -28.9 % | -17.5 % |
| Summer (JJA) | 29.3 | -7.6 % | -14.3 % | -20.2 % | -9.8 % |
| Autumn (SON) | 24.7 | -2.7 % | -6.0 % | -9.6 % | -3.5 % |
| MAM7 drought flow (m3/s) | 8.65 | -2.3 % | -6.6 % | -11.8 % | -3.2 % |
| Q95 low flow (m3/s) | 9.14 | -5.3 % | -12.3 % | -19.5 % | -7.0 % |
| Mean annual maximum daily flow | 241 | +1.7 % | +4.3 % | +5.7 % | +2.8 % |
| Snow store, annual maximum (mm) | 163 | -31 % | -54 % | -68 % | -40 % |
| Snow store on 1 March (mm) | 124 | -43 % | -71 % | -85 % | -55 % |
| Days with snow store above 1 mm | 165 | -15 % | -35 % | -53 % | -21 % |
| Snowfall (mm per year) | 277 | -24 % | -44 % | -60 % | -31 % |
| Precipitation (mm per year) | 1557 | +0.3 % | +0.7 % | +1.3 % | +0.3 % |
| Evapotranspiration (mm per year) | 647 | +5.6 % | +11.3 % | +17.1 % | +7.3 % |

Comparison with published Austrian studies:

- Direction of the seasonal change agrees: winter discharge up, spring and summer down, snow store and snowfall
  strongly down. Hanus et al. (2021, Hydrology and Earth System Sciences 25, 3429-3453; six Eastern Alpine
  catchments, 14 EURO-CORDEX simulations, 2071-2100 against 1981-2010, +2-3 K under RCP4.5): winter runoff up in all
  catchments, summer monthly runoff -10 to -20 % (RCP4.5), annual melt -10 to -30 % (RCP4.5). Our summer -14 % at +2 K
  and snowfall -44 % are in this range, the winter increase has the same sign.
- Annual runoff: Hanus et al. find about +5 % (RCP4.5) with annual precipitation +4 to +9 %; the pattern has +0.5 %
  annual precipitation per K and ET rises 11 % at +2 K, so we get -7 %. The difference is the precipitation signal
  (4 raw CMIP6 models against 14 regional models; ÖKS15 has +10 to +23 % in winter) and the potential evapotranspiration
  response without a plant or CO2 effect (Penman-Monteith rises with the humidity deficit): treat the annual runoff
  sign as uncertain, the seasonal shift as robust.
- Low flows: Hanus et al. find annual minimum 7-day flows increasing (+12 to +50 % at high, up to +20 % at low
  elevation under RCP4.5) because winter minima move to wetter, warmer winters; here MAM7 falls 3-12 %. The
  catchment has a late-summer and autumn minimum controlled by the karst and aquifer stores and by the summer deficit, and
  the pattern's summer drying is strong; this is a sign difference with the literature and listed as an open issue.
  ÖKS15 (Chimani et al. 2016) shows no significant change of summer precipitation (RCP4.5: +0.5 % in 2021-2050, +3.5 % in
  2071-2100), the pattern's -2.7 %/K for summer is the main cause.
- Heavy flows: the mean annual maximum daily flow rises 2-6 %; Hanus et al. report +2 to +18 % (RCP4.5).

Limits: single resolution of the 4-model pattern, interannual variability of the models not separated, no glacier and no
change of the seasonality of radiation; the experiments are equilibrium-style (the same record at a warmer climate), not
transient scenario runs with a weather generator.
