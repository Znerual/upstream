# 2026-12-17: Nitrogen surplus of the regions, interflow share and leaching share

Question: rivers of Upper Austria had too little nitrate, alpine rivers and groundwater too much. Is the one national nitrogen
surplus per hectare the cause?

**Split.** Rivers by name as on 2026-12-16 (crc32 & 1), groundwater bodies by the code of the body in the same way, fixed before
the first comparison. Decided on half 0. Half 1 was printed once by mistake for the first four runs (national surplus, livestock
share 0, 0.5 and 1), before any decision; for all others it was read after the choice. Groundwater: means 2015-2019 of 74 bodies
that cover at least a quarter of their units (BML Nitratbericht 2024, table 4; polygons of the Umweltbundesamt, CC BY 4.0).

**Check before building.** On half 0 the ratio of measured to simulated nitrate of the rivers rises with the manure nitrogen per
hectare of farmland (Spearman 0.70) and falls with the share of alpine grassland (-0.48). Groundwater of the Zentralzone was 3 to 5
times too high: all leached nitrogen entered the groundwater, although most water of the mountains never does.

**Stations.** Gailitz now stands on its river (210 km2); the Krems at Ansfelden has the catchment of the Krems (the plan lists that of
the Traun) and shares a unit with a larger area, so it no longer counts as resolved. 95 resolved stations instead of 96.

Passive runs from 2013, means 2015-2019. Mean absolute logarithm of simulated over measured, and share within a factor 2.

| 10 km map, one change after the other | Rivers half 0 (55) | Rivers half 1 (40) | Groundwater half 0 (38) | Groundwater half 1 (36) |
|---|---:|---:|---:|---:|
| before | 0.35, 0.87 | 0.48, 0.85 | 0.68, 0.55 | 0.68, 0.58 |
| surplus follows the livestock: grassland fully, cropland by half | 0.29, 0.89 | 0.35, 0.93 | 0.66, 0.63 | 0.64, 0.61 |
| leaching share 0.45 instead of 0.30 | 0.25, 0.93 | 0.27, 0.95 | 0.62, 0.61 | 0.62, 0.64 |
| leached nitrogen of sloping land leaves with the interflow | 0.30, 0.93 | 0.27, 0.95 | 0.43, 0.76 | 0.49, 0.78 |
| denitrification tuned again on two bodies (final) | 0.31, 0.93 | 0.29, 0.95 | 0.46, 0.79 | 0.51, 0.75 |

Median ratio of all 95 rivers 0.75 before, 0.95 after. The rank correlation of the groundwater bodies rises from 0.62 to 0.91
(half 0) and from 0.44 to 0.81 (half 1). The two bodies that tune the denitrification lie in half 1; without them it goes from 0.69
to 0.53. The interflow costs the rivers of half 0 a little (0.25 to 0.30) and was kept for the groundwater; the
criterion was the mean of both.

The state before is worse than the 0.30 and 0.35 of 2026-12-16 although the quality table is the same: the package was rebuilt since
(flows and parameters), and the cause was not looked for.

**Tried and not taken (half 0, rivers / groundwater).** Livestock share 1 on cropland too: 0.27 / 0.74, the arable east loses its
nitrate. Share 0 on cropland, with the other changes: 0.33 / 0.42 against 0.30 / 0.43, no clear difference. Interflow without the
slope: 0.34 / 0.67, the dry plains lose their nitrate (Parndorfer Platte 0.18 of the measurement); the weight of the slope was added
after this result, and thresholds of 8, 15 and 25 % score alike. Leaching share 0.30 with the other changes: 0.31 / 0.49.

| Single places (simulated over measured) | Before | After |
|---|---:|---:|
| Feldaist at Hohensteg | 0.36 | 0.56 |
| Krems at Wartberg (two stations) | 0.45, 0.53 | 0.78, 0.94 |
| Traun at Wels | 0.40 | 0.43 |
| Tullnerfeld | 1.10 | 1.13 |
| Leibnitzer Feld | 0.27 | 0.34 |
| Zentralzone [DBJ], [DRA] | 3.3, 4.6 | 0.6, 2.1 |
| Seewinkel, Marchfeld | 0.78, 0.67 | 0.71, 0.58 |
| Parndorfer Platte, Suedl. Wiener Becken-Ostrand [DUJ] | 0.42, 0.26 | 0.32, 0.21 |

Leibnitzer Feld covers a fifth of its 10 km unit and half of its 5 km unit, and is too low on both (0.34 and 0.36). On 5 km only 41 %
of the unit is farmland, and its manure (102 kg N per hectare, mean of the country 62) raises the surplus of the cropland to no more
than 46 kg. The cell's leaching is spread over the water of the whole unit. Its cause is not settled. The arable east gets worse.

**Ybbs packages** (`measure_tap_water_nitrate_on_the_packages`). With the parameters of 2026-11-25 the Molasse units had fallen to 16.1
mg NO3/L (NOe Alpenvorland 27.0) and the test failed before this change. With the new sources and the reduced shares tuned again on the
same two bodies (Molasse 0.05, Flysch 0.18) it passes: Molasse 27.1, Flysch 8.2 (8.1). Not tuned: Quaternary 33.6 (26.9),
limestone 2.3 and 1.8 (4.5). The highest tap water of a unit rises from 16.7 to 40.4 mg NO3/L (guideline 50).

| 5 km map, resolved | Number | Before: mean abs. log | within x2 | ratio | After | within x2 | ratio |
|---|---:|---:|---:|---:|---:|---:|---:|
| rivers, half 0 | 69 | 0.39 | 0.88 | 0.76 | 0.29 | 0.90 | 0.94 |
| rivers, half 1 | 54 | 0.55 | 0.69 | 0.58 | 0.33 | 0.91 | 0.78 |
| all rivers, below 50 km2 | 12 | 0.59 | 0.83 | 0.56 | 0.21 | 1.00 | 0.82 |
| all rivers, 50 to 150 km2 | 20 | 0.63 | 0.70 | 0.56 | 0.38 | 0.85 | 0.80 |
| all rivers, 150 to 1000 km2 | 43 | 0.44 | 0.86 | 0.67 | 0.30 | 0.91 | 0.83 |
| all rivers, above 1000 km2 | 48 | 0.38 | 0.77 | 0.83 | 0.31 | 0.90 | 0.97 |
| groundwater, half 0 | 49 | 0.67 | 0.59 | 1.03 | 0.42 | 0.78 | 1.00 |
| groundwater, half 1 | 48 | 0.65 | 0.71 | 0.84 | 0.50 | 0.75 | 0.78 |

For memory the 5 km package was cut to the record from 2005 on, before and after alike, so its numbers do not compare with other
entries. Only the first and the final state were run on 5 km. Without the two tuning bodies groundwater half 1 goes from 0.65 to 0.51.
Feldaist at Hohensteg 0.36 to 0.56, Krems at Wartberg 0.30 and 0.35 to 0.54 and 0.62.

**Uncertain.** The leaching share rests on FracLEACH of Eder et al. 2015, read in summaries. The slope limits 8 and 30 % are assumed. The
livestock grid is a model of 2020, held constant over the years, and the manure of a cell stays on the farmland of the cell. The references and
scenarios were replayed with the rivers round of the same day (entry 2026-12-17-03). The interflow nitrogen of a day is limited at eight times the mean runoff like
the surface load; what lies above is lost (3 % of the runoff of the Ybbs at Opponitz lies above five times, 1 % above ten times the mean).

Reproduce: `river_quality PACKAGE 2013 2015 2019 OUT.csv` (example of upstream-godot), then `pipeline/quality_compare.py` and
`pipeline/quality_groundwater_at.py`.
