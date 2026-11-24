# 2026-11-24: Oetztaler Ache at Tumpen, glacier albedo from Landsat and Sentinel-2

Task: derive the glacier surface albedo from satellite imagery and test whether observed albedo improves the glacier
model (HEF calibration balance -695 against -380 mm w.e., retreat too fast before 1998 and too slow after 2006).
Method and equations: `docs/modules/snow-glacier.md`, "Glacier albedo from satellite imagery"; licences:
`docs/verification.md`, section 11. Outputs: `data/processed/oetztaler-ache-tumpen/albedo/` (tables) and
`albedo/runs/<variant>/` (parameters and logs of the calibrations).

### Data

Planetary Computer, anonymous: 1296 Landsat acquisitions (May to October 1984 to 2025, scene cloud cover below 80 %)
and 329 Sentinel-2 datatakes (June to September 2015 to 2025, below 60 %) searched; 202 Landsat and 241 Sentinel-2
scenes have at least a quarter of the glacier mask clear and were kept (2.5 GB of clipped windows, 415,069 cells of 25 m).
Many Landsat acquisitions of paths 192 and 194 cover only the edge of the window. In-situ albedo: only off-glacier
stations are open (Vernagtbach 2640 m, 2002 to 2012; Hintereis 3026 m on rock, 2010 to 2012; PANGAEA, CC BY 3.0); the
on-glacier stations of the University of Innsbruck and the Bavarian Academy are available on request only. MODIS was
skipped (500 m, no licence stated on the Planetary Computer).

### Albedo validation

| Check | Result |
| --- | --- |
| Satellite (3 x 3 cells) against station, Vernagtbach | bias +0.011, RMSE 0.044, r 0.52, n 32 days (all snow-free, station albedo 0.12 to 0.16) |
| Satellite against station, Hintereis | bias +0.003, RMSE 0.024, n 4 days (snow-free) |
| Sentinel-2 (Li et al. 2018) minus Landsat (Liang 2001), same glacier and year, 2015 to 2025 | bias +0.026, RMSE 0.053, n 271 glacier-years |
| End-of-summer snowline minus WGMS ELA, Vernagtferner | +45 m, RMSE 136 m, r 0.41, n 14 years |
| same, Hintereisferner | +53 m, RMSE 253 m, r -0.01, n 16 |
| same, Kesselwandferner | +70 m, RMSE 118 m, r 0.64, n 4 |
| Modelled snow albedo on the glacier (final model, Oerlemans and Knap 1998, t* 21.9 days) minus satellite snow albedo, scene dates, 29 glaciers | bias +0.044, RMSE 0.087, r 0.40, n 2375; May -0.054, July +0.064, August +0.070 |
| same with t* 10 days | bias +0.005, RMSE 0.077, r 0.41 |
| same with t* 40 days | bias +0.066, RMSE 0.100 |
| same with Brock et al. 2000 (accumulated daily mean temperature) | bias -0.033, RMSE 0.087, r 0.47 |

No snow-covered station day survived the cloud and illumination masks, so the snow and ice albedo itself has no
ground truth here; the station check covers dark surfaces only. The snowline matches the level of the ELA (with the
snow/ice threshold 0.4; with 0.5 it lies 130 to 240 m too high, and the bare-ice albedo becomes 0.250 instead of 0.228) but follows its year-to-year variations only on
Vernagtferner and Kesselwandferner: in most years one to three late-summer scenes are clear, so the highest snowline
seen is often not the end-of-summer line, and in the very negative years (2003, 2015 to 2018, 2022, 2023) the snow is
gone from Hintereisferner altogether (WGMS reports the glacier top as ELA).

Satellite snow albedo through the melt season (all glaciers, Sentinel-2): 0.67 in mid-May, 0.65 in June, 0.57 to 0.56
from mid-July to mid-August, 0.62 to 0.64 in September (fresh snow). Landsat OLI gives 0.81 in May and about 0.49 to 0.55 in
August.

### Bare-ice albedo and its trend

Late-summer (1 August to 30 September) bare-ice albedo, all glaciers: mean 0.228 over 28 years 1985 to 2025, trend
-0.002 per decade; decade means 0.235 (1980s, 4 years), 0.220 (1990s), 0.240 (2000s), 0.232 (2010s), 0.218 (2020s).
Hintereisferner 0.230 (29 years, -0.001 per decade), Vernagtferner 0.220 (26 years, -0.004 per decade); of the 29
glaciers above 1 km2 the trends lie between -0.020 and +0.008 per decade. The year-to-year spread (single scenes before
2015: 0.17 to 0.36 on Hintereisferner) is much larger than any trend. Result: no detectable darkening of the bare ice in
the catchment since 1985, in line with Naegeli et al. (2019, no significant glacier-wide trend in the Swiss Alps,
darkening only on about 12 % of the bare-ice area at the lowest margins). The observed bare ice (0.22 to 0.23) is darker
than the 0.34 of Oerlemans and Knap (1998) that the model used.

### Model test

Configuration of the final model (`regions/austria/catchments/oetztaler-ache-tumpen.toml`, objective
`kge-logkge-mam7-balance-var`, 1500 DDS runs, seed 2 unless stated), run with `build_region.py ... --steps calibrate
--variant-root albedo/runs --variant <name> --set ...`. All rows are evaluations of the stored parameter files with the
final albedo table.

| Variant | Cal. KGE | Val. KGE | Val. NSE(log) | Jul-Sep val. KGE | MAM7 val. (obs 3.78) | VF cal. / val. | HEF cal. / val. | Area 1998 / 2006 / 2015, km2 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Final model, seed 2 (temperature index, firn) | 0.922 | 0.927 | 0.932 | 0.822 | 4.24 | -145 / -843 | -695 / -940 | 97 / 86 / 74 |
| Final model, seed 1 (in-run values, earlier round) | 0.892 | 0.898 | 0.895 | 0.729 | 4.68 | -149 / -784 | -666 / -914 | n/a |
| A: ice degree-day factor x (1 - alpha_obs) / 0.66, first value before 1985 | 0.927 | 0.927 | 0.929 | 0.806 | 4.61 | -153 / -829 | -620 / -857 | 97 / 87 / 74 |
| A, seed 1 | 0.947 | 0.929 | 0.947 | 0.881 | 3.77 | -156 / -735 | -598 / -841 | 100 / 90 / 79 |
| A with the fitted trend before 1985 | 0.953 | 0.944 | 0.872 | 0.866 | 2.05 | -160 / -832 | -602 / -903 | 97 / 87 / 72 |
| B: radiation model (Pellicciotti 2005) with observed ice albedo | 0.938 | 0.921 | 0.926 | 0.789 | 3.29 | -148 / -860 | -623 / -882 | 96 / 86 / 73 |
| B, seed 1 | 0.938 | 0.937 | 0.944 | 0.872 | 3.46 | -163 / -829 | -607 / -881 | 97 / 85 / 73 |
| Control: radiation model, constant ice albedo 0.34 | 0.929 | 0.880 | 0.920 | 0.723 | 3.34 | -149 / -830 | -627 / -851 | 97 / 87 / 75 |
| C: albedo-dependent snow degree-day factor (reference 0.53), t* 21.9 days | 0.940 | 0.936 | 0.870 | 0.825 | 2.26 | -151 / -903 | -680 / -961 | 95 / 84 / 71 |
| C with t* 10 days (best fit to the satellite snow albedo) | 0.933 | 0.905 | 0.893 | 0.800 | 3.70 | -154 / -953 | -702 / -971 | 94 / 82 / 69 |
| Observed | | | | | 3.78 | -149 / -875 | -380 / -1137 | 114 / 102 / 82 |

Balances in mm w.e. per year (WGMS), calibration 1963-1992, validation 1993-2023. Calibrated glacier parameters: A ice
factor 6.9 (seed 1: 4.4), trend 5.0; B temperature factor 2.8 and shortwave factor 2.4 (seed 1: 5.2 and 0.8); control
3.6 and 2.7; C ice factor 8.1, t* 10: 9.1. `glacier_precip_gradient` went to its lower bound 0 in every seed-2 fit and
in B seed 1 (0.0003 in the final model and A seed 1). `snow_correction` left its upper bound in the trend variant (1.28),
C (1.28, 1.31) and the radiation control (1.01), but stays at 1.49 in A.

Reading. (i) Every recalibration brings the Hintereisferner calibration balance from -695 to -600 to -630, the
radiation control without observed albedo included (-627): the gain comes from the recalibration (precipitation
gradient 0), not from the observed albedo, and it costs validation balance on Hintereisferner (-840 to -900 against
-940 before; observed -1137). (ii) The retreat timing does not change: from the 1969 outline (134 km2) to 1998 all variants lose 34 to
40 km2 (observed 20), between 2006 and 2015 11 to 15 km2 (observed 20). With no trend in the observed bare-ice albedo
the albedo cannot shift melt from the early to the late period; the year-to-year albedo variations add noise. (iii) The
observed albedo replaces a constant (0.34) by a darker one (0.23); the calibrated factors absorb the level (the
ablation of A seed 1 with the albedo switched off gives VF -69 / -634 and HEF -497 / -776). (iv) Discharge: the
variants scatter around the final model as much as the two seeds do (validation KGE 0.905 to 0.944, MAM7 2.05 to 4.61);
the trend variant has the best KGE but the worst low flows. (v) The albedo-dependent snow melt (C) moves the snow
correction off its bound but loses the low flows (MAM7 2.26 with t* 21.9 days) or the validation KGE (0.905 with 10 days),
and leaves the HEF balances where they were (-680 to -702 / -961 to -971).

Decision: no variant becomes the catchment default. None improves the HEF calibration balance beyond what the
recalibration without albedo gives, none changes the retreat timing, and each loses either validation balance
(HEF), low flows (A trend, C) or validation KGE (B seed 2, C t* 10). The observed albedo stays an option
(`glacier_albedo` and `glacier_snow_albedo` in `[calibration]`, off by default); the game shows the observed bare-ice
albedo in the glacier view (level 3) without using it in the simulation.

Open issues. (1) No on-glacier albedo ground truth (the Innsbruck stations need a data request). (2) One to three clear
late-summer Landsat scenes per year before 2015 make the yearly ice albedo and the end-of-summer snowline noisy. (3)
Topographic correction without anisotropy and terrain reflection, diffuse fraction assumed; Italian ridges cast no
shadow (Austrian terrain model only). (4) TM/ETM+ saturation over fresh snow is not detected (no QA_RADSAT). (5) The
Li et al. (2018) Sentinel-2 coefficients were checked in secondary sources only; Sentinel-2 reads 0.026 brighter than
Landsat. (6) The Oetztal package cannot be exported at the moment: `export_package` rejects `glacier_firn` in the
parameter file (a check of main, not of this work), so the glacier view level 3 is tested with a fixture only.
