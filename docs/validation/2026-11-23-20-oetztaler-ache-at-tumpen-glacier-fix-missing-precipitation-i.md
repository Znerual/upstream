# 2026-11-23: Oetztaler Ache at Tumpen, glacier fix (missing precipitation in border units)

Problem: the coupled model matched the Vernagtferner balance in calibration (-149 mm w.e. per year) but not in
validation (-182 against -671), validation MAM7 was 2.12 against 3.78 m3/s, and the ice degree-day factor and
`rain_correction` sat at their bounds. Hypotheses, tested in this order of evidence:

1. **Cause found: nine of 30 units had zero precipitation on every day** (`forcing::aggregate`, 65 of 134 km2 of the
   glacier area, mostly the high units along the border). SPARTACUS covers Austria only; 523 of its 2964 cells in the
   export are NaN in precipitation, and 1 to 21 % of the cells of those units lie on them. The weighted mean became
   NaN for the whole unit and every model reads NaN precipitation as 0 (`precipitation.max(0.0)`). Half of the ice
   therefore got no snowfall, and the calibration compensated: low ice melt factor, `rain_correction` and
   `snow_correction` at the bounds, glacier precipitation gradient at its bound. The forcing package built from the
   same data had NaN precipitation in the same units. Fix (Rust, test `aggregate_skips_missing_cells_and_renormalises`):
   missing forcing cells are skipped and the weights renormalised; a unit without any valid cell is now an error in
   `basin` and `forcing` instead of silent zero precipitation. With the old parameters and the fix the glaciers gain
   mass (+425 mm w.e. per year) and discharge is 23 % too high: the old fit hid the bug.
2. Start geometry (contributing). The run starts in 1961 but the RGI 7.0 outlines are from about 2000: 98.6 km2 against
   133.9 km2 in the 1969 inventory (GI 1), 113.7 (GI 2, 1998), 101.6 (GI 3, 2006), 81.5 (GI 4, 2015), all inside the
   catchment. Starting from GI 1 (`[calibration] glacier_start_inventory`) removes the early too-small ice. Modelled
   area in 1998/2006/2015 (km2): RGI start 85/79/72; GI 1 start 117/109/98 (inventories 114/102/82, so the retreat after
   2006 is still too slow, in line with the missing mass loss).
3. Calibration objective (contributing). The balance term (bias plus correlation) lets a model with half of the
   observed climate sensitivity score as well as a right one. The objective `...-balance-var` adds the variability
   ratio of the KGE and takes several series (`--glacier-balance A.csv,B.csv`, mean of the terms), here Vernagtferner
   and Hintereisferner. `--balance-years` can set other years for the term. In a balance-only fit (no discharge)
   before the fix, ice factor 7.1 and snow factor 5.8 appeared with the precipitation gradient, `snow_correction` and
   `t_rain` at their bounds: still a precipitation shortage, the symptom of cause 1.
4. Forcing temperature trend: rejected. Glacier-weighted unit mean temperature, 1961-1990 to 1991-2023: SPARTACUS
   +1.38 K (July-September +1.4, June-August +1.8), ERA5-Land +1.24 (+1.7 June-August). The warming at glacier
   elevations is reproduced; absolute levels differ by 1.3 K (grid elevation), not used.
5. Radiation melt (not adopted): the Pellicciotti model with the Penman-Monteith package needs the corrected package
   and a recalibration; the degree-day model is sufficient once cause 1 is removed. The temperature-index sensitivity
   after the fix is about right (ice factor 4.4 to 7.2, in the published 5 to 10 range when both glaciers are used).
   Not tested: albedo feedback, darkening, separate snow and ice refreezing.

Results, 1500 DDS runs each (seed 1), objective base `kge-logkge-mam7`, calibration 1963-1992, validation 1993-2023,
Vernagtferner (VF) and Hintereisferner (HEF) balance in mm w.e. per year (observed: VF -149 / -671, HEF -382 / -980):

| Set-up | Cal. KGE | Val. KGE | Val. NSE | Val. NSE(log) | Jul-Sep cal. KGE | Jul-Sep val. KGE | Jul-Sep val. NSE | MAM7 val. (obs 3.78) | VF cal./val. | HEF cal./val. | Ice DDF |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Before (missing precipitation, RGI start, VF) | 0.942 | 0.928 | 0.864 | 0.870 | 0.849 | 0.788 | 0.571 | 2.12 | -149 / -182 | -170 / -193 | 3.0 (bound) |
| Precipitation fix, RGI start, VF | 0.920 | 0.875 | 0.850 | 0.928 | 0.811 | 0.811 | 0.640 | 3.18 | -149 / -468 | -186 / -480 | 6.3 |
| + GI 1 (1969) start | 0.926 | 0.844 | 0.831 | 0.934 | 0.815 | 0.789 | 0.571 | 3.65 | -151 / -441 | -175 / -447 | 4.4 |
| + VF and HEF, variability term (final) | 0.942 | 0.874 | 0.864 | 0.916 | 0.871 | 0.828 | 0.655 | 2.87 | -149 / -425 | -190 / -443 | 7.2 |
| Final set-up with Penman-Monteith package | 0.887 | 0.852 | 0.764 | 0.908 | 0.732 | 0.732 | 0.442 | 3.42 | -150 / -475 | -191 / -488 | 6.6 |

Findings.
- The fix lifts validation MAM7 from 2.12 to 2.9-3.7 m3/s (observed 3.78), the validation balance from -182 to
  -425/-475 (observed -671) and removes the bounds on `rain_correction` (1.20 to 1.22 now, was 1.30). The decadal trend
  of the balance is now present (final run, Vernagtferner decade means: 1990s -323, 2000s -611, 2010s -672; observed -641, -749, -672).
- Discharge skill drops slightly in validation KGE (0.93 to 0.85-0.88: alpha 1.10, summer discharge about 10 % too
  high) and rises in NSE(log) (0.87 to 0.92-0.93). The earlier values were obtained with a forcing that was wrong in
  nine units and are not comparable; the new ones are the honest baseline.
- Penman-Monteith with ERA5-Land radiation is worse here than Hargreaves on SPARTACUS (Jul-Sep validation NSE 0.44 against
  0.66), with several parameters at bounds (`velocity_ms`, `conduit_k_days`, `field_capacity`); not investigated further.
- Open: the validation balance is still 35 to 55 % short of the observed loss (VF -425 against -671, HEF -443
  against -980); the modelled area after 2006 retreats too slowly (98 against 82 km2 in 2015). The basin mean over
  all glaciers is compared with two single glaciers, HEF loses more than the Ötztal average. Candidates: albedo and
  darkening feedback, separate refreezing, delta-h class per unit. `glacier_precip_gradient` and `degree_day_factor` sit
  at bounds in the final run (0.001, 5).
- Outputs: `data/processed/oetztaler-ache-tumpen/glacierfix/` (parameter files `params-c0..c3.txt`, logs, series).
