# 2026-12-20: Bounded aquifer storage: specific yield by lithology, thickness 5 to 40 m, donors and zones again

Question: the recalibration of the flood-peak round (entry 2026-12-19-02) moved the aquifer storage of the donors freely,
because discharge does not identify it, and the nitrate chain fitted on the hydrology of main (entry 2026-12-17-02) gave
the foreland groundwater 54 to 90 mg NO3/L and the passive Austria campaign a safe-water share of 0.870 instead of 0.904
in 1951. Do physical bounds on the storage keep the gains of the round and bring the groundwater back, and which sets do
the maps keep?

Rule of the storage (`docs/modules/groundwater.md`, 1.2): every unit's specific yield within the published field range
of its lithology (`regions/austria/lithology_aquifer.csv`, `specific_yield_min` and `specific_yield_max`), whatever set
it takes; the calibrated level within the mean range of the catchment or zone. Variants of the thickness bound in the
calibration: "bounded", 5 to 40 m; "clamp-200", 5 to 200 m as before the round (the clamp alone was expected to stop the
collapse of the foreland storage). Both decided before their runs and not changed after them.

Runs: for each variant the twelve donors (`kge-logkge-mam7-peak`, Oetztal `kge-logkge-mam7-peak-balance-var`, three
seeds, batch 4, `data/processed/<catchment>/hourly/{store,clamp200}-s<seed>`) and the five zones again, then seeds, sets,
precipitation factors (1963-1992) and validation on both maps. Logs: `data/logs/donors-{store,clamp200}/`,
`data/logs/country-{store,clamp200,mainsets,final}/`. Sets kept in
`data/processed/austria/{donor,zone}-calibration-{peaks3,bounded,clamp200}/` and `regional-{peaks3,bounded,clamp200}/`.

Decision rule, fixed by the user before the clamp-200 results: among the flood-peak, bounded and clamp-200 sets take the
one with the highest 10 km median KGE 1993-2023 among those whose GZUEV nitrate error is not above main's in both
halves (0.46 / 0.50) and whose passive campaign keeps at least 0.904 safe water in 1960. If none qualifies, the maps keep
main's donor, zone and regional sets with the new routing, rain day and specific-yield clamp ("main sets, new code").

**Results.** KGE: pipeline step validate, median of the same gauges with 10 years or more (10 km 187 and 235, 5 km 258
and 315). Peaks: mean annual hourly maximum over eHYD, 1993-2023, median by catchment size 0-150 / 150-400 /
400-1,000 / 1,000-10,000 / above 10,000 km2 (`peaks-scripts/diag.py` on the 10 km hourly runs `data/logs/fp/<variant>`).
Nitrate: mean absolute log ratio over the GZUEV bodies with a cover of at least a quarter, halves 0 / 1 (38 / 36 bodies;
method of entry 2026-12-17-02, 10 km package, passive from 2013, means 2015-2019). Safe water: `modes_run
campaign:1960 passive 1`, `UPSTREAM_RUNS_EVERY=4`, rebuilt 10 km package, DJF 1951 / 1960.

| Variant | KGE 10 km | KGE 5 km | Peaks 1993-2023 | Nitrate | Safe water | Rule |
|---|---|---|---|---|---|---|
| main (old routing) | 0.776 / 0.742 | 0.765 / 0.737 | 1.02 0.77 0.83 0.79 0.99 | 0.46 / 0.50 | 0.904 / 0.914 | reference |
| flood-peak sets | 0.794 / 0.759 | 0.796 / 0.760 | 0.89 0.94 0.83 0.88 0.96 | 0.51 / 0.48 | 0.870 / 0.869 | fails both |
| bounded, 5-40 m | 0.771 / 0.730 | 0.780 / 0.739 | 0.99 0.99 0.88 0.90 1.00 | 0.48 / 0.42 | 0.884 / 0.890 | fails both |
| clamp-200 | 0.782 / 0.745 | 0.787 / 0.745 | 0.88 0.96 0.81 0.90 0.97 | 0.48 / 0.44 | 0.887 / 0.906 | fails nitrate |
| main sets, new code | 0.773 / 0.751 | 0.780 / 0.752 | 0.88 0.77 0.82 0.84 1.06 | 0.49 / 0.50 | 0.912 / 0.923 | adopted |

None of the three set families qualifies, so the maps keep main's sets with the new code (`regions/austria/params/`
equal to main's donor, zone and regional tables; the game catchments keep their own sets).

**Catchment fits.** Best calibration objective per donor against the flood-peak round: bounded -0.012 to +0.009,
clamp-200 -0.010 to +0.026 (Goellersbach 0.782 to 0.808); zones within 0.03 in both. Stored water below the drain at
the level of the chosen sets: bounded 0.15 to 2 m, clamp-200 0.3 to 9 m (Ybbs at Greimpersdorf 0.058 x 155 m, Liesing
0.049 x 153 m), flood-peak sets up to 37 m. With the stored game sets the ranges change no held-out KGE (Ybbs at
Opponitz 0.857, Greimpersdorf 0.855 to 0.856, Oetztaler Ache 0.949).

**Discharge.** The bounded sets lose the gain of the round through the variability: on the 10 km hourly runs (211 and
240 gauges) median alpha 1.061 / 1.022 (flood-peak sets 1.029 / 0.991), r and log-flow KGE unchanged. The per-unit
clamp is not the cause (the bounded sets with the table without ranges: 0.767 / 0.728 against 0.765 / 0.728). With
clamp-200 alpha comes back to 1.013 / 0.983 and the log-flow KGE rises (0.815 / 0.776), r falls a little (0.843 / 0.814).

**Groundwater nitrate**, bodies in mg NO3/L:

| Body | GZUEV | main | flood-peak | bounded | clamp-200 | main sets, new code |
|---|---:|---:|---:|---:|---:|---:|
| Boehmische Masse [MAR] | 29.7 | 33.1 | 123.8 | 35.5 | 31.5 | 32.8 |
| Schlierhuegelland [DUJ] | 15.9 | 13.1 | 50.6 | 21.4 | 28.1 | 13.0 |
| Schlierhuegelland [DBJ] | 21.3 | 15.6 | 58.0 | 31.4 | 32.9 | 15.6 |
| NOe Alpenvorland | 27.0 | 22.5 | 39.6 | 28.0 | 25.5 | 22.6 |
| Welser Heide | 26.9 | 11.5 | 36.2 | 18.5 | 26.1 | 11.5 |
| Unteres Ennstal | 29.5 | 6.7 | 28.0 | 18.3 | 21.2 | 7.4 |
| Huegelland Raab West | 4.8 | 16.0 | 16.5 | 27.4 | 16.1 | 16.3 |
| Huegelland zwischen Mur und Raab | 7.7 | 19.3 | 19.1 | 32.3 | 19.9 | 19.8 |
| Guenser Gebirge Umland | 4.4 | 9.3 | 10.3 | 17.6 | 10.6 | 9.4 |

The bounded sets raise the south-eastern hills (Lafnitz and Kainach sets near 40 m); clamp-200 leaves them as on main
and brings the Welser Heide and the Unteres Ennstal closer, but lifts the Schlierhuegelland. The nitrate chain was not
fitted again: the chosen state is within 0.03 of main on half 0 and equal on half 1.

**Result.** The maps run main's donor, zone and regional sets with the channel routing, local stores, 07:00 rain day and
specific-yield clamp: median KGE at or above main except 10 km 1963-1992 (0.773 against 0.776), safe water above main,
groundwater nitrate as on main. The peak gain of the flood-peak sets on the medium rivers is not kept (150-400 km2 0.77,
as on main). The thickness bound of future calibrations stays at 5 to 40 m (`AQUIFER_BOUNDS`).

Reproduce: `data/logs/peaks-scripts/donors-store.sh`, `donors-clamp200.sh`, `country-store.sh`, `country-clamp200.sh`,
`country-mainsets.sh`, `country-final.sh`, `measure-clamp200.sh`, `run.sh <variant>` with `ROOT=<worktree>
--channel-routing-km2 1 --local-store 1`, `diag.py`; nitrate as in entry 2026-12-17-02 (`river_quality PACKAGE 2013 2015
2019`, `pipeline/quality_groundwater_at.py`, `pipeline/quality_compare.py`).
