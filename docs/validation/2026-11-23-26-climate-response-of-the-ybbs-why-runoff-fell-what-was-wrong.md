# 2026-11-23: climate response of the Ybbs (why runoff fell, what was wrong, what changed)

Question: under +1/+2/+3 K the model gave falling annual runoff (-7 % at +2 K) and falling MAM7 (-6.6 %), while
Austrian studies find annual runoff and low flows in pre-Alpine catchments stable to rising. Set-up as in the
climate-layer entry below (calibrated `mam7/params.txt`, record 1951-2023 warmed day by day), now through
`pipeline/climresp_experiments.py` (outputs in `data/processed/ybbs-greimpersdorf/climresp/<set>/`, nothing existing
is overwritten). All changes are against the unwarmed record; "CO2" runs hold 500/600/700 ppm for +1/+2/+3 K
(SSP2-4.5 of the RCMIP extract reaches 507 ppm in 2050 and 603 ppm in 2100) and compare with the baseline run
under the observed CO2 series (`baseline_co2obs`, 0.4 % higher runoff than the CO2-free baseline).

### Findings (evidence first)

1. **The model's response to warming is not the problem.** Observed-forcing trends 1951-2023 (Opponitz gauge, its
   own calibrated model, `params-basin-karst.txt`; Theil-Sen, % per decade): annual Q obs -0.3 / sim +1.5; DJF +4.4 /
   +8.9; MAM -1.5 / -3.2; JJA -4.7 / -1.1; SON +2.8 / +5.8; MAM7 obs **+3.6** (p 0.00) / sim **+2.5**; winter 7-day
   minimum +4.9 / +3.9; Jul-Nov minimum +0.3 / +1.2. Greimpersdorf 1978-2023: annual Q -1.5 / -1.2, MAM7 +2.2 / -0.1,
   winter minimum +3.6 / +4.2 (not significant, 46 years). The forcing record itself warmed by 2.7 K (local mean
   temperature, +0.38 K per decade), precipitation rose 14 % (+1.9 % per decade), solar radiation +5.8 %, vapour
   pressure +12 %; modelled ET rose 16 % (+103 mm) and runoff 7 %. So the model reproduces the observed rise of low
   flows and winter flows with the observed climate change; it overshoots the winter increase (+8.9 against +4.4 %
   per decade) and the spring decrease, which points to the snow routine and to the precipitation trend of the
   forcing, not to the karst stores.
2. **Reference ET sensitivity is at the upper edge of the literature, not above it.** Penman-Monteith reference ET
   (`upstream-cli climate pet`, area-weighted, 1951-2023, annual 647.5 mm): +9.1 % at +2 K with constant relative
   humidity (local mean temperature +2.6 K, so 3.5 % per local K, 4.5 % per global K; literature range for PM ET0 about
   2-4 % per K), +11.5 % with the pattern's relative humidity change (-0.1 to -4.4 % per K), +19.9 % with vapour
   pressure held fixed (the upper bound), +2.7 % from the pattern's solar radiation (+1.9 % per K) and wind (-1 % per K)
   change, +14.3 % for everything; the CO2 effect at 600 ppm takes off another 2.7 %. Actual ET equals reference ET
   (647.3 against 647.5 mm baseline): with `field_capacity` 451 mm and `lp_ratio` 0.42 the soil never limits
   evaporation in this wet catchment. Relative humidity is held constant
   correctly (test `relative_humidity_is_preserved`, FAO-56 eq. 19 with the mean of `e_s(T_min)`, `e_s(T_max)`).
3. **Two bookkeeping errors of the experiment chain, now fixed (both lowered precipitation or raised the share of
   it that the pattern did not intend):**
   a. *Precipitation closure.* The light-day sensitivity is fitted by closure with the heavy-day share of the
      climate models (precipitation in the models falls on many light days), but applied to the record, whose
      heavy-day share (P above the model threshold 15.3 mm) is 0.66-0.80. Applying the fitted pattern to the record
      changed the annual forcing precipitation by +2.6 % at +2 K where the pattern's total change was +0.3 %/K
      (+1.3 % per K against 0.15 % per K once the share of the record is used). The closure is now done on the record
      (`ClimatePattern::with_closure`, `heavy_share_of_record`; `climate perturb --closure record`, default), which
      makes the monthly totals reproduce the fitted totals exactly (test) and removes a spurious +2.5 % of
      precipitation at +2 K. The old closure partly masked the second error.
   b. *Phase-dependent gauge correction.* The calibrated land column multiplies measured precipitation by
      `snow_correction` (1.47) on snow days and `rain_correction` (1.14) on rain days, so a day that turns from snow to rain
      through warming loses 22 % of its water although the true precipitation is unchanged: snowfall falls 44 % at
      +2 K, which removed 30 mm (1.9 % of precipitation, 3.3 % of runoff) with no climatic reason. The perturbation now
      conserves the true precipitation (`Undercatch`, `climate perturb --params <calibrated params>`; test
      `undercatch_conserves_true_precipitation_when_snow_turns_to_rain`).
4. **Missing physics added:** the CO2 effect on stomatal resistance (Yang et al. 2019, as printed in HESS Discussions
   hess-2019-701 eq. 2) was only in the land-cover layer; `pet::co2_resistance_ratio` now serves both and `basin
   --pet-co2 FILE|--pet-co2-ppm X` applies it to runs without land cover. Solar radiation and wind sensitivities are
   part of the pattern (`solar_radiation`, `wind` quantities, from the monthly ensemble; zero for old tables).
   Not added: leaf-area growth under CO2 (works against the stomatal effect), a vapour-pressure-dependent stomatal
   response, and radiation changes beyond the raw CMIP6 models. The 2025 HESS paper (hess-29-5645-2025) argues that
   the Yang coefficient 2.4e-4 per ppm, derived from CMIP5-era models, may exaggerate the ET reduction at high CO2;
   it is kept as the published reference value.
5. **Pattern ensemble:** the four daily CMIP6 models are replaced for totals, temperatures, humidity, radiation and
   wind by 15 CMIP6 models (monthly output of table Amon from the Pangeo archive, one member per model family,
   ACCESS-CM2, CNRM-CM6-1, CanESM5, EC-Earth3, FGOALS-g3, FIO-ESM-2-0, GFDL-ESM4, GISS-E2-1-G, INM-CM5-0,
   IPSL-CM6A-LR, KACE-1-0-G, MIROC6, MPI-ESM1-2-HR, MRI-ESM2-0, UKESM1-0-LL; historical, SSP2-4.5, SSP5-8.5; box
   46.4-49.4 N, 13.45-16.45 E widened by 1 degree; `pipeline/cmip6_pangeo_monthly.py`, `upstream-cli climate
   patterns-monthly`). The heavy/light split keeps the daily models' difference between heavy and light days
   (`PatternEnsemble::with_monthly`). Result, per K of global warming (sd across 15 models in brackets):

   | | 4 daily models | 15 monthly models | ÖKS15 (13 EURO-CORDEX, earlier log entry, not re-checked) |
   |---|---|---|---|
   | Precipitation DJF | +2.2 %/K | **+5.9 %/K** (sd 4-6) | winter +11 % (RCP4.5 2021-2050), +23 % (RCP8.5 2071-2100): 6-8 %/K |
   | Precipitation JJA | -2.7 %/K | **-3.8 %/K** (14 of 15 models negative) | +0.5 % and -0.7 %: about 0 |
   | Precipitation annual (month mean) | +0.5 %/K | **+1.4 %/K** (model range -0.9 to +7.7) | about +2 to +3 %/K |
   | Temperature annual | 1.30 K/K | 1.40 K/K | |
   | Solar radiation, wind | not in the table | +1.9 %/K, -1.0 %/K | |

   The winter signal now agrees with ÖKS15; the summer drying (JJA -3.8 %/K, July -4.5 %/K) is a feature of the raw
   CMIP6 ensemble over central Europe and stays well below the EURO-CORDEX median. The ISIMIP3b download was retried:
   2 of 100 jobs finished after about 5 hours in the public queue, so the Pangeo ensemble (CC BY 4.0 per the WCRP-CMIP
   licence table, verified per model) is used instead; `build_region.py` keeps the ISIMIP source for later.

### Attribution at +2 K (15-model pattern; changes against the baseline, in % unless noted; CO2 runs against the observed-CO2 baseline)

Each row changes the driver listed, nothing else (components selected with `climate perturb --components`).

| Run | Q mean | Q DJF | Q JJA | MAM7 | winter 7-d min | Jul-Nov 7-d min | P | ET (mm) |
|---|---|---|---|---|---|---|---|---|
| Temperature only, relative humidity constant | -6.5 | +27.1 | -10.2 | -3.3 | +12.0 | -10.1 | 0 | +58 |
| + relative humidity change of the pattern | -8.2 | +25.6 | -12.8 | -5.8 | +10.1 | -12.6 | 0 | +74 |
| Temperature only, vapour pressure fixed (bound) | -14.1 | +16.8 | -17.9 | -13.0 | +1.9 | -18.8 | 0 | +127 |
| Precipitation only (seasonal pattern) | +2.4 | +8.6 | -9.6 | -2.8 | +0.6 | -5.5 | +1.4 | 0 |
| Precipitation only, annual mean (no seasonal shift) | +4.6 | +2.8 | +7.8 | +2.6 | +2.3 | +2.6 | +2.7 | 0 |
| Radiation and wind only (+1.9 %/K, -1 %/K) | -1.9 | -0.9 | -3.6 | -2.9 | -1.6 | -3.1 | 0 | +17 |
| CO2 only, 600 ppm | +1.8 | +1.4 | +2.4 | +2.3 | +1.6 | +2.3 | 0 | -16 |
| All drivers (pattern) | -7.8 | +36.8 | -25.1 | -11.7 | +8.8 | -20.6 | +1.4 | +92 |
| All drivers, flat precipitation | -5.6 | +27.9 | -9.0 | -6.1 | +10.1 | -12.8 | +2.7 | +92 |
| All drivers + CO2 600 ppm | **-5.9** | +38.6 | -22.9 | **-9.4** | +10.8 | -18.4 | +1.4 | +75 |
| All drivers, flat precipitation + CO2 | -3.8 | +29.5 | -6.6 | -3.7 | +12.0 | -10.5 | +2.7 | +75 |
| Before the fixes (model closure, no phase conservation) | -7.8 | +31.9 | -21.6 | -9.4 | +9.2 | -17.7 | +1.4 | +92 |
| Closure on the record, no phase conservation | -11.8 | +27.2 | -26.0 | -14.8 | +4.6 | -22.8 | -1.0 | +92 |

(Last two rows: the two bookkeeping errors partly cancelled in the 15-model pattern, and did not in the 4-model one;
with the 4-model pattern the old chain gave Q -6.9 %, MAM7 -6.6 %, the corrected chain -7.5 % and -9.5 %, CO2 included -5.7 % and -7.1 %.)

Attribution of runoff (mm of 907 mm per year; ET is nearly one for one): warming at constant relative humidity
-59, relative humidity decline -15, radiation and wind -17, seasonal precipitation +22, CO2 +16; the sum is -53 mm
and the run with all drivers and CO2 gives -54 mm (-5.9 %), so the drivers add up. Without CO2 the all-driver run is
-71 mm (-7.8 %). For MAM7: the annual minimum of the 7-day mean falls in July to November in most years (the 7-day
minima of both seasons are 10.3 and 10.5 m3/s in the baseline), and warming moves the two in opposite directions:
winter minima rise 9-12 % (less snow storage, rain and melt in winter, more winter precipitation), the late summer
and autumn minima fall 18-21 % (ET +92 mm, summer precipitation -3.8 %/K), so MAM7 follows the latter. This is the
shift of the annual minimum from winter to autumn that Hanus et al. (2021, HESS 25, 3429; confirmed on the
journal page) describe for low-elevation catchments, with a decrease of its value in our case.

### Experiment table (the new chain: 15-model pattern, CO2 at the SSP2-4.5 relation, `pipeline/climresp_experiments.py --set table`)

| Quantity | baseline (obs. CO2) | +1 K (500 ppm) | +2 K (600 ppm) | +3 K (700 ppm) | SSP2-4.5 2050 (507 ppm) |
|---|---|---|---|---|---|
| Mean discharge (m3/s) | 30.6 | 29.8 (-2.8 %) | 28.8 (-5.9 %) | 27.8 (-9.2 %) | 29.4 (-3.9 %) |
| Winter (DJF) | 27.7 | +23.2 % | +38.6 % | +47.1 % | +29.2 % |
| Spring (MAM) | 40.5 | -12.5 % | -20.9 % | -25.1 % | -16.2 % |
| Summer (JJA) | 29.4 | -11.9 % | -22.9 % | -32.8 % | -15.7 % |
| Autumn (SON) | 24.8 | -4.3 % | -10.1 % | -16.7 % | -5.9 % |
| MAM7 (m3/s) | 8.69 | 8.45 (-2.8 %) | 7.88 (-9.4 %) | 7.23 (-16.8 %) | 8.30 (-4.6 %) |
| Winter 7-day minimum | 10.54 | +8.8 % | +10.8 % | +10.3 % | +10.4 % |
| Jul-Nov 7-day minimum | 10.39 | -9.2 % | -18.4 % | -27.1 % | -12.3 % |
| Q95 | 9.20 | -7.6 % | -17.7 % | -27.7 % | -9.8 % |
| Mean annual maximum daily flow | 242 | +3.7 % | +8.3 % | +12.6 % | +5.1 % |
| Snow store, annual maximum (mm) | 163 | -33 % | -57 % | -72 % | -42 % |
| Precipitation (mm per year) | 1557 | +0.7 % | +1.4 % | +2.1 % | +0.9 % |
| Evapotranspiration (mm per year) | 644 | +5.5 % | +11.7 % | +17.9 % | +7.5 % |

With the land-cover layer (calibrated `landcover/run` parameters, observed CO2 in every run so the CO2 columns of the
CO2-free runs are the same) the 4-model pattern gives Q -7.4 % and MAM7 -8.8 % at +2 K, -5.9 % and -6.6 % with CO2 at
600 ppm, close to the same pattern without land cover (-7.5 %, -9.5 % and -5.3 %, -6.6 %); the land-cover files are
`climresp/table-p4-lc/`. The earlier table of the climate-layer entry (Q -6.9 %, MAM7 -6.6 % at +2 K) came from the
old chain.

### Comparison with the literature, and what remains different

- Winter discharge up (+39 % at +2 K, ÖKS15-consistent precipitation), spring and summer down, snow store and
  snowfall strongly down, annual maximum flow +4 to +13 %: the seasonal shift agrees with Hanus et al. (2021).
- **Annual runoff stays negative (-3 % at 1 K, -6 % at 2 K with CO2) where the literature quoted in the earlier entry has about +5 %
  (RCP4.5, with annual precipitation +4 to +9 %; not re-checked here).** The difference is explained by the drivers
  above, not by an error that remains: (i) annual precipitation +1.4 %/K of the raw CMIP6 ensemble (about +3 % at +2 K, +1.4
  % in the run because of the summer weighting) against +4 to +9 % in the EURO-CORDEX studies, i.e. summer drying
  (-3.8 %/K) that EURO-CORDEX does not show; (ii) the evaporative demand: Penman-Monteith with a fixed grass surface
  rises 3.5 % per local K at constant humidity, 14 % at +2 K in total including the CMIP6 brightening and drying
  of the air, while the hydrological studies of the region mostly use temperature-index PET with a smaller trend
  (not verified in this round); (iii) an equilibrium experiment on a 1951-2023 weather record, not a transient scenario.
  Replacing the seasonal precipitation by its annual mean gives -3.8 % (CO2 included) and runoff changes about 1.7 % per 1 % of
  annual precipitation (flat-precipitation run), so +5 % annual precipitation at +2 K would give runoff
  about 0 to +1 %: the literature value follows from its precipitation signal.
- Low flows: winter minima rise 9-11 % in all runs (literature: increasing winter low flows, confirmed qualitatively by
  the Hanus et al. abstract). MAM7 falls 9 % at +2 K (4.6 % at SSP2-4.5 2050, 2.8 % at +1 K) because the annual
  minimum moves to autumn and the autumn minima fall 18 %; with the EURO-CORDEX-like annual precipitation signal
  (flat, +1.4 %/K) it falls 3.7 %. A rising MAM7 as in the observed 1952-2023 record of the Ybbs (+3.6 % per
  decade) needs the observed combination of +14 % precipitation and +2.7 K that the pattern does not give.

### Open issues

- Raw CMIP6 are not bias-adjusted and have more summer drying than EURO-CORDEX; the regional-model test was done in the
  entry above (summer +0.9 %/K instead of -3.8 %/K, annual runoff -0.2 % instead of -5.9 % at +2 K with CO2). The
  ISIMIP3b queue was too slow.
- No leaf-area change, no vapour-pressure dependent stomata, no vegetation-specific ET demand: actual ET is the
  reference ET of grass in all runs; the soil never limits it in this catchment.
- The solar radiation change (+1.9 %/K) is that of raw models; it adds 17 mm of ET and is the least constrained driver.
- The model's winter increase and spring decrease exceed the observed trends (finding 1), so the seasonal shift is
  probably somewhat too strong.
- Precipitation closure uses one heavy-day threshold for the whole catchment and the share of the record: the game
  needs the share per unit and month stored with the pattern (region data), see `with_closure`.
- `pipeline/climate_experiments.py` (older table, which did not conserve the true precipitation or use CO2) and its
  report script were removed; `climresp_experiments.py` is the experiment chain. The game uses the same chain
  (`docs/modules/climate-game.md`).
