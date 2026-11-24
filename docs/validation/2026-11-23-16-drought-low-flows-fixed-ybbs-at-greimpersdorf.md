# 2026-11-23: drought low flows fixed (Ybbs at Greimpersdorf)

Two changes against the too-low drought flows:

1. Geology: polygons without lithology (a third of the catchment: Quaternary alluvium,
   Molasse, Flysch) now keep their legend class, and `regions/austria/lithology_aquifer.csv`
   gives every class a conductivity and specific yield (textbook midpoints, estimated);
   `build_aquifer_spatial` keeps that pattern and calibrates one level.
2. Objective `kge-logkge-mam7`: mean of KGE, KGE(log) and 1 - |MAM7 sim/obs - 1|.

| Set-up | Val. KGE | Val. NSE | Val. NSE(log) | MAM7 cal. sim/obs | MAM7 val. sim/obs |
|---|---|---|---|---|---|
| Uniform aquifer, KGE + KGE(log) | 0.890 | 0.78 | 0.75 | 7.84 / 9.28 | 7.35 / 9.65 |
| Spatial aquifer, KGE + KGE(log) | 0.892 | 0.78 | 0.76 | 7.88 / 9.28 | 7.41 / 9.65 |
| Spatial aquifer, KGE + KGE(log) + MAM7 | 0.887 | 0.77 | 0.76 | 9.28 / 9.28 | 9.05 / 9.65 |

The spatial aquifer alone does not raise the drought flows; the objective does, at a cost
of 0.005 KGE: the calibration moves to a slow karst matrix (660 days instead of 92) and a
longer aquifer drain time (111 days). Validation MAM7 is now 6 % low instead of 24 %.
Springs: 0.68 and 0.68. The catchment configurations now use this objective and the
aquifer table.
