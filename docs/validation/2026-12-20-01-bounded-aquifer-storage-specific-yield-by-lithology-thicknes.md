# 2026-12-20: Bounded aquifer storage: specific yield by lithology, thickness 5 to 40 m, donors and zones again

Question: the recalibration of the flood-peak round (entry 2026-12-19-02) moved the aquifer storage of the donors freely,
because discharge does not identify it, and the nitrate chain fitted on the hydrology of main (entry 2026-12-17-02) gave
the foreland groundwater 54 to 90 mg NO3/L and the passive Austria campaign a safe-water share of 0.870 instead of 0.904
in 1951. Do physical bounds on the storage keep the gains of the round and bring the groundwater back?

Rule (`docs/modules/groundwater.md`, 1.2): every unit's specific yield within the published field range of its lithology
(`regions/austria/lithology_aquifer.csv`, `specific_yield_min` and `specific_yield_max`), whatever set it takes; the
calibrated level within the mean range of the catchment or zone; the thickness within 5 to 40 m (before 5 to 200 m).
Decided by the user before the runs; the bounds were not changed after them.

Runs: the twelve donors (`kge-logkge-mam7-peak`, Oetztal `kge-logkge-mam7-peak-balance-var`, three seeds, batch 4,
`data/processed/<catchment>/hourly/store-s<seed>`) and the five zones again, then seeds, sets, precipitation factors
(1963-1992) and validation on both maps. Logs: `data/logs/donors-store/`, `data/logs/country-store/`; the sets of the
flood-peak round are kept in `data/processed/austria/{donor,zone}-calibration-peaks3/`.

**Catchment fits.** The best calibration objective of each donor moved by -0.012 to +0.009 (Kamp 0.914 to 0.902,
Lafnitz 0.878 to 0.877, Ybbs at Opponitz 0.891 to 0.899). The chosen sets now store 0.15 to 2 m of water below the
drain at their level (before up to 37 m); several sit at the low end of the ranges (Grosse Rodl 0.029 x 5 m,
Goellersbach 0.025 x 9.5 m, Traun 0.009 x 7 m). The zones score as before (calibration objectives within 0.02).
With the stored game sets the ranges change no held-out KGE (Ybbs at Opponitz 0.857, Greimpersdorf 0.855 to 0.856,
Oetztaler Ache 0.949).

**Country discharge** (pipeline step validate, gauges with 10 years or more, the same 187 and 235 gauges as in entry
2026-12-19-02):

| Median KGE | main (before the round) | flood-peak round | bounded storage |
|---|---:|---:|---:|
| 10 km, 1963-1992 | 0.776 | 0.794 | 0.771 |
| 10 km, 1993-2023 | 0.742 | 0.759 | 0.730 |
| 5 km, 1963-1992 (258 gauges) | 0.765 | 0.796 | 0.780 |
| 5 km, 1993-2023 (315 gauges) | 0.737 | 0.760 | 0.739 |

The loss is in the variability: on the 10 km runs with the hourly step (`data/logs/fp/store`, 211 and 240 gauges with
both periods) the median alpha rises to 1.061 / 1.022 (flood-peak round 1.029 / 0.991, main 1.040 / 1.013) and its
median distance from 1 to 0.115 / 0.132 (0.088 / 0.110), while r (0.844 / 0.822 against 0.843 / 0.818), log-flow KGE
(0.804 / 0.771 against 0.804 / 0.769) and bias stay. The bound per unit is not the cause: the new sets with the table
without ranges score 0.767 / 0.728 against 0.765 / 0.728 (`fp/store-oldtable`); the bounded calibrations are.

**Peaks**, mean annual hourly maximum over eHYD by catchment size, median of the gauges (`peaks-scripts/diag.py`):

| Size class | 1976-1992 main / round / bounded | 1993-2023 main / round / bounded |
|---|---:|---:|
| 0-150 km2 | 0.93 / 0.95 / 0.99 | 1.02 / 0.89 / 0.99 |
| 150-400 km2 | 0.82 / 0.89 / 0.94 | 0.77 / 0.94 / 0.99 |
| 400-1,000 km2 | 0.86 / 0.84 / 0.99 | 0.83 / 0.83 / 0.88 |
| 1,000-10,000 km2 | 0.84 / 0.87 / 0.93 | 0.79 / 0.88 / 0.90 |
| above 10,000 km2 | 1.05 / 1.01 / 1.05 | 0.99 / 0.96 / 1.00 |

The ratio of hourly to daily maximum overshoots again on the small rivers (2.30 and 1.80 against an observed 1.71 and
1.62 in 1993-2023).

**Groundwater nitrate** (method and halves of entry 2026-12-17-02; 10 km package, passive from 2013, means 2015-2019,
74 GZUEV bodies with a cover of at least a quarter): mean absolute log ratio, share within a factor 2, median ratio.

| | main | flood-peak round | bounded storage |
|---|---:|---:|---:|
| half 0 (38) | 0.46, 0.76, 0.99 | 0.51, 0.68, 1.14 | 0.48, 0.76, 1.22 |
| half 1 (36) | 0.50, 0.75, 0.94 | 0.48, 0.81, 1.18 | 0.42, 0.89, 1.08 |
| resolved rivers, half 0 (55) | 0.32, 0.93, 1.11 | 0.35, 0.89, 1.15 | 0.34, 0.93, 1.19 |

| Body (mg NO3/L) | GZUEV | main | round | bounded |
|---|---:|---:|---:|---:|
| Boehmische Masse [MAR] | 29.7 | 33.1 | 123.8 | 35.5 |
| Schlierhuegelland [DUJ], [DBJ] | 15.9, 21.3 | 13.1, 15.6 | 50.6, 58.0 | 21.4, 31.4 |
| Ybbstal / Ybbser Scheibe | 26.9 | 22.4 | 48.3 | 27.3 |
| NOe Alpenvorland | 27.0 | 22.5 | 39.6 | 28.0 |
| Welser Heide, Unteres Ennstal | 26.9, 29.5 | 11.5, 6.7 | 36.2, 28.0 | 18.5, 18.3 |
| Huegelland Raab West, zwischen Mur und Raab | 4.8, 7.7 | 16.0, 19.3 | 16.5, 19.1 | 27.4, 32.3 |

The foreland is back at the measurements, the south-eastern hills (Lafnitz and Kainach sets, 0.005 x 39 m and
0.011 x 38 m) are now too high. Groundwater nitrate is not clearly worse than on main, so the nitrate chain was not
fitted again.

**Safe water**, passive Austria campaign of the rebuilt 10 km package (`modes_run campaign:1960 passive 1`,
`UPSTREAM_RUNS_EVERY=4`): 0.884 in 1951 and 0.890 in 1960 (main 0.904 / 0.914, flood-peak round 0.870).

**Result.** The bounds bring the groundwater back and keep (and raise) the peaks, but the country discharge loses the
gain of the round: below main on the 10 km map in both periods, at main's level on the 5 km map in 1993-2023. As
instructed, the bounds were not loosened. Open for the decision: keep the flood-peak sets (better discharge, implausible
storage, groundwater and safe water off), take the bounded sets (plausible storage and groundwater, discharge as before
the round), or look for the cause of the higher variability (for example the drain time, which alone sets the
recession, now has to carry what the thick aquifers held).

Reproduce: `data/logs/peaks-scripts/donors-store.sh`, `country-store.sh`, `run-aqt.sh store` with
`ROOT=<worktree> --channel-routing-km2 1 --local-store 1`, `diag.py`; nitrate as in entry 2026-12-17-02
(`river_quality PACKAGE 2013 2015 2019`, `pipeline/quality_groundwater_at.py`, `pipeline/quality_compare.py`).
