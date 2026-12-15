# 2026-12-15: Country glaciers from 1950: geometry held until the survey and a precipitation factor per glacier

Question: the country model placed the outlines of 1969 in 1950 and lost 92 km2 by 1969; in 2015 it had 252 km2 of ice
against 329 km2 in the inventory. Is that the start geometry, and what start state is defensible?

**Data.** Austrian Glacier Inventories, areas of the papers: Little Ice Age 941, GI 1 (1969) 564.9, GI 2 (1998) 470.7, GI 3 (2006)
415.1 km2 (Fischer et al. 2015, The Cryosphere 9, 753-766, table 2), GI 5 (2021 to 2023) 285 km2 (Hartl et al. 2026, The
Cryosphere 20, 5157-5180); GI 4 (2015) 329 km2 from its polygons. On the 200 m grid of the country: 544, 470, 413, 329
and 285 km2. Balances: WGMS, Fluctuations of Glaciers 2026-02-10 (annual balances of 15 glaciers, 34 geodetic periods of
seven glaciers between 1950 and 1999). Licences in `docs/verification.md`.

**Finding 1: the glaciers were near balance in 1950 to 1969.** Mean observed balances 1953-1969: Hintereisferner (HEF) -269,
Kesselwandferner (KWF) +21 mm w.e. per year; geodetic changes of the Ziller, Stubai and Kaunertal glaciers -2 to +7 m per decade.
The 92 km2 the model lost there are an error of its balance (-350 to -170 mm w.e. per year over all glaciers), not a missing
start extent.

**Variants.** All on `upstream-cli country glaciers`, which runs the glaciers alone (same areas and balances as `country run`).

1. Before: outlines of 1969 from January 1950.
2. Matched: the start from which the model reaches the 1969 survey (12 iterations, volume error 0.8 %).
3. Held: area and thickness as surveyed until the year end of 1969.
4. Held, with a precipitation factor per glacier (134 values: outlines of at least 1 km2, the smaller ones per mountain
   group), fitted to the area of 1998 only. Median factor 1.22, ten values at the upper bound 2.0 and
   thirteen at the lower bound 0.8.
5. As 4 with one factor per mountain group (19 values).

| Variant | 1950 | 1969 | 1998 | 2006 | 2015 | 2022 | Balance bias / mean absolute, 1951-1998 | 1999-2023 | Geodetic, mean absolute |
|---|---|---|---|---|---|---|---|---|---|
| Inventories | | 544 | 470 | 413 | 329 | 285 | | | |
| 1 Before | 538 | 450 | 338 | 297 | 252 | 215 | -169 / 271 | -65 / 247 | 355 |
| 2 Matched | 699 | 542 | 371 | 318 | 264 | 223 | -352 / 405 | -144 / 292 | 523 |
| 3 Held | 542 | 542 | 376 | 320 | 263 | 223 | -327 / 378 | -158 / 289 | 420 |
| 4 Held, factor per glacier | 542 | 542 | 450 | 400 | 339 | 291 | +10 / 225 | +78 / 190 | 222 |
| 5 Held, factor per group | 542 | 542 | 448 | 403 | 350 | 304 | +61 / 246 | +205 / 285 | 345 |

Areas in km2 on 1 October, balances in mm w.e. per year over the 12 (1951-1998) and 10 (1999-2023) glaciers with at least five
years. The fit of variants 4 and 5 uses the area of 1998 and nothing else: the areas of 2006, 2015 and 2022 and all balances are
independent of it. The target of the fit (448 km2) counts only the ice of 1998 inside the outlines of 1969.

**Finding 2: the start geometry alone explains 11 of the 77 km2 missing in 2015.** The matched start needs 700 km2 and
38.8 km3 in 1950 (542 km2 and 26.9 km3 at the survey), which the observations contradict, and is worse on every balance. The
held geometry (3) is the defensible start; the precipitation factor (4) closes the rest.

| Balance, mm w.e. per year | Observed | Before | Held | Held, factor per glacier |
|---|---|---|---|---|
| HEF 1953-1969 / 1970-1998 / 1999-2023 | -269 / -536 / -1218 | -391 / -600 / -1040 | -380 / -742 / -1125 | -78 / -507 / -970 |
| KWF 1953-1969 / 1970-1998 / 1999-2023 | +21 / -73 / -579 | +301 / -57 / -676 | +301 / -84 / -703 | +484 / +85 / -531 |
| Vernagtferner (VF) 1965-1969 / 1970-1998 / 1999-2023 | +292 / -325 / -934 | +492 / -98 / -795 | +486 / -110 / -816 | +206 / -368 / -1009 |

**Discharge** (`country run`, 1963-1992 / 1993-2023). Median KGE of all gauges 0.659 / 0.609 before, 0.659 / 0.609 held, 0.658 / 0.609 with
the factors.

| KGE | Before | Held | Held, factor per glacier |
|---|---|---|---|
| Tumpen | 0.887 / 0.915 | 0.856 / 0.907 | 0.834 / 0.855 |
| Huben | 0.801 / 0.816 | 0.824 / 0.830 | 0.829 / 0.851 |
| Brunau | 0.850 / 0.856 | 0.880 / 0.873 | 0.899 / 0.918 |
| Innsbruck | 0.872 / 0.925 | 0.858 / 0.921 | 0.850 / 0.905 |
| Mittersill | 0.843 / 0.760 | 0.859 / 0.773 | 0.867 / 0.823 |

The correlation rises at these glacier rivers (Tumpen 0.934 to 0.941 and 0.924 to 0.935, Brunau 0.933 to 0.942); the KGE falls
where the land parameters had been fitted with too little glacier water (Tumpen: mean flow +7 %, variability +11 % too high in
1993-2023). Of the 38 gauges with a positive KGE that change by more than 0.002 in 1993-2023 the mean change is -0.0005; in 1963-1992 it is
-0.008. A recalibration of the glacier donor with the new table was not done.

**What stays open.** The response to warming is too weak: in 2016-2023 nine of ten glaciers lose 75 to 655 mm w.e. per year less than
observed. The factor absorbs errors of temperature and melt as well as of precipitation, so its values are not a measurement of
the snowfall. The first partial year still starts without the snow of autumn 1949 (-1935 mm w.e. in January to September 1950), which
the held geometry makes harmless for the ice.

Adopted: variant 4 (`[glaciers] hold_until_survey`, `balance_inventory` in `regions/austria/country.toml`). The Oetztal catchment
package is unchanged. CPU and GPU agree with the factors (`sim/upstream-gpu/tests/land.rs`: melt within 2e-8 over four years).

Reproduce: `build_country.py regions/austria/country.toml --steps glaciers,glacier_balance,validate`.
